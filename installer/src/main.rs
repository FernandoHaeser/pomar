#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod args;
mod install;
mod locale;
mod paths;
mod payload;
mod process;
mod registry;
mod shell;
mod ui;
mod window;

use args::{Invocation, Mode, Options};
use install::{Payload, Step};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const STEP_PAUSE_MS: u64 = 380;

enum AppEvent {
    Ipc(serde_json::Value),
    Progress(&'static str, u8),
    Finished(Result<(), String>),
}

fn payload() -> Payload<'static> {
    Payload { exe: payload::POMAR_EXE, license: payload::LICENSE, notices: payload::NOTICES, version: payload::VERSION }
}

fn running_as_uninstaller(exe: &Path) -> bool {
    exe.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(paths::UNINSTALLER_NAME))
}

fn resolve_dir(options: &Options) -> Result<PathBuf, String> {
    let requested = options.dir.clone().unwrap_or_else(paths::default_install_dir);
    paths::validate_install_target(&requested, install::installed_dir().as_deref(), &paths::reserved_dirs())
        .map_err(|e| e.to_string())
}

const TEMP_COPY_NAME: &str = "pomar-uninstall-run.exe";
const RESULT_NAME: &str = "result.txt";
const TEMP_DIR_PREFIX: &str = "pomar-uninstall-";

struct TempRun {
    exe: PathBuf,
    result: PathBuf,
}

fn temp_copy_dir(exe: &Path) -> Option<PathBuf> {
    let named = exe.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(TEMP_COPY_NAME));
    let dir = exe.parent()?;
    let prefixed = dir.file_name().is_some_and(|name| name.to_string_lossy().starts_with(TEMP_DIR_PREFIX));
    let under_temp = dir.parent().is_some_and(|parent| paths::same_location(parent, &std::env::temp_dir()));
    (named && prefixed && under_temp).then(|| dir.to_path_buf())
}

fn prepare_temp_run(exe: &Path) -> Result<TempRun, String> {
    let base = std::env::temp_dir();
    for attempt in 0..16u32 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let dir = base.join(format!("{TEMP_DIR_PREFIX}{}-{nanos}-{attempt}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => {
                let temp_exe = dir.join(TEMP_COPY_NAME);
                let result = dir.join(RESULT_NAME);
                let prepared = std::fs::copy(exe, &temp_exe)
                    .and_then(|_| std::fs::OpenOptions::new().write(true).create_new(true).open(&result).map(|_| ()));
                return match prepared {
                    Ok(()) => Ok(TempRun { exe: temp_exe, result }),
                    Err(e) => {
                        let _ = std::fs::remove_dir_all(&dir);
                        Err(format!("prepare uninstaller: {e}"))
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("prepare uninstaller: {e}")),
        }
    }
    Err("prepare uninstaller: no free folder".into())
}

fn schedule_cleanup(exe: &Path) {
    let Some(dir) = temp_copy_dir(exe) else { return };
    let command = format!("/C ping -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display());
    let _ = Command::new(paths::system_tool("cmd.exe"))
        .current_dir(paths::system_tool(""))
        .raw_arg(command)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn report_result(exe: &Path, code: i32) {
    use std::io::Write;
    let Some(dir) = temp_copy_dir(exe) else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().write(true).open(dir.join(RESULT_NAME)) {
        let _ = file.set_len(0);
        let _ = file.write_all(code.to_string().as_bytes());
    }
}

fn relaunch_arguments(dir: &Path, invocation: &Invocation) -> Vec<std::ffi::OsString> {
    let mut arguments: Vec<std::ffi::OsString> = vec!["/uninstall".into(), "/from-temp".into(), dir.into()];
    arguments.push("/parent".into());
    arguments.push(std::process::id().to_string().into());
    if invocation.silent {
        arguments.push("/S".into());
    }
    if invocation.options.remove_settings {
        arguments.push("/REMOVESETTINGS".into());
    }
    if let Some(language) = &invocation.options.language {
        arguments.push(format!("/lang={language}").into());
    }
    arguments
}

fn relaunch_uninstaller_from_temp(
    exe: &Path,
    dir: &Path,
    invocation: &Invocation,
) -> Result<(std::process::Child, TempRun), String> {
    let run = prepare_temp_run(exe)?;
    let mut command = Command::new(&run.exe);
    command.args(relaunch_arguments(dir, invocation));
    match command.spawn() {
        Ok(child) => Ok((child, run)),
        Err(e) => {
            if let Some(folder) = run.exe.parent() {
                let _ = std::fs::remove_dir_all(folder);
            }
            Err(format!("start uninstaller: {e}"))
        }
    }
}

fn wait_for_uninstall_result(mut child: std::process::Child, result: &Path) -> i32 {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    let read = || std::fs::read_to_string(result).ok().and_then(|text| text.trim().parse::<i32>().ok());
    loop {
        if let Some(code) = read() {
            return code;
        }
        match child.try_wait() {
            Ok(Some(_)) => return read().unwrap_or(3),
            Err(_) => return 3,
            Ok(None) => {}
        }
        if std::time::Instant::now() > deadline {
            return 3;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn launch_app(dir: &Path) {
    let _ = Command::new(dir.join(paths::EXE_NAME)).current_dir(dir).spawn();
}

fn exit_code(result: &Result<(), String>) -> i32 {
    if result.is_ok() { 0 } else { 1 }
}

fn silent_install(options: &Options) -> i32 {
    shell::init_com();
    let dir = match resolve_dir(options) {
        Ok(dir) => dir,
        Err(_) => return 2,
    };
    let Ok(self_exe) = std::env::current_exe() else { return 3 };
    let result = install::run_install(&dir, options, &payload(), &self_exe, &mut |_, _| {});
    if result.is_ok() && options.launch {
        launch_app(&dir);
    }
    exit_code(&result)
}

fn silent_uninstall(dir: &Path, invocation: &Invocation) -> i32 {
    shell::init_com();
    let exe = std::env::current_exe().unwrap_or_default();
    let uninstaller = dir.join(paths::UNINSTALLER_NAME);
    let parent_holds_uninstaller = invocation
        .parent_pid
        .and_then(process::image_path)
        .is_some_and(|image| paths::same_location(Path::new(&image), &uninstaller));
    let result = install::authorize_uninstall(dir).and_then(|dir| {
        install::run_uninstall(
            &dir,
            invocation.options.remove_settings,
            payload::POMAR_EXE,
            parent_holds_uninstaller,
            &mut |_, _| {},
        )
    });
    let code = exit_code(&result);
    report_result(&exe, code);
    if parent_holds_uninstaller
        && result.is_ok()
        && let Some(parent) = invocation.parent_pid
    {
        process::wait_for_parent(parent, std::time::Duration::from_secs(15));
        let _ = install::finalize_uninstall(dir);
    }
    schedule_cleanup(&exe);
    code
}

fn gui(invocation: Invocation, uninstall_dir: Option<PathBuf>) {
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("Pomar Setup")
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_undecorated_shadow(true)
        .with_inner_size(LogicalSize::new(720.0, 500.0))
        .build(&event_loop)
        .expect("window");
    if let Some(monitor) = window.current_monitor() {
        let size = window.outer_size();
        let area = monitor.size();
        let origin = monitor.position();
        window.set_outer_position(tao::dpi::PhysicalPosition::new(
            origin.x + (area.width as i32 - size.width as i32) / 2,
            origin.y + (area.height as i32 - size.height as i32) / 2,
        ));
    }
    window::apply_glass(window.hwnd());

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_custom_protocol("setup".into(), |_id, request| ui::serve(request.uri().path()))
        .with_url("setup://localhost/index.html")
        .with_navigation_handler(|url| ui::is_app_origin(&url))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_drag_drop_handler(|_| true)
        .with_ipc_handler(move |request| {
            if !ui::is_app_origin(&request.uri().to_string()) {
                return;
            }
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(request.body()) {
                let _ = ipc_proxy.send_event(AppEvent::Ipc(value));
            }
        })
        .build(&window)
        .expect("webview");

    let uninstalling = matches!(invocation.mode, Mode::Uninstall { .. });
    let parent_pid = invocation.parent_pid;
    let language = locale::pick(invocation.options.language.as_deref(), &locale::system_locale());
    let default_dir =
        uninstall_dir.clone().or_else(|| invocation.options.dir.clone()).unwrap_or_else(paths::default_install_dir);
    let mut installed_to: Option<PathBuf> = None;
    let mut busy = false;
    let options = invocation.options.clone();
    let self_exe = std::env::current_exe().unwrap_or_default();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if busy {
                    return;
                }
                if uninstalling {
                    schedule_cleanup(&self_exe);
                }
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(AppEvent::Progress(step, percent)) => {
                let _ = webview.evaluate_script(&format!("window.setup.progress('{step}', {percent})"));
            }
            Event::UserEvent(AppEvent::Finished(result)) => {
                busy = false;
                let payload = match &result {
                    Ok(()) => serde_json::json!({ "ok": true }),
                    Err(error) => serde_json::json!({ "ok": false, "error": error }),
                };
                let _ = webview.evaluate_script(&format!("window.setup.finished({payload})"));
            }
            Event::UserEvent(AppEvent::Ipc(value)) => match value.get("type").and_then(|v| v.as_str()) {
                Some("ready") => {
                    let init = serde_json::json!({
                        "mode": if uninstalling { "uninstall" } else { "install" },
                        "language": language,
                        "version": payload::VERSION,
                        "defaultDir": default_dir.to_string_lossy(),
                        "license": payload::LICENSE,
                        "removeSettings": options.remove_settings,
                    });
                    let _ = webview.evaluate_script(&format!("window.setup.init({init})"));
                }
                Some("browse") => {
                    if let Some(path) = shell::pick_folder(window.hwnd()) {
                        let json = serde_json::to_string(&path).unwrap_or_else(|_| "\"\"".into());
                        let _ = webview.evaluate_script(&format!("window.setup.folder({json})"));
                    }
                }
                Some("install") => {
                    let mut chosen = options.clone();
                    chosen.dir = value.get("dir").and_then(|v| v.as_str()).map(PathBuf::from);
                    chosen.startup = value.get("startup").and_then(|v| v.as_bool()).unwrap_or(true);
                    chosen.desktop_shortcut = value.get("desktop").and_then(|v| v.as_bool()).unwrap_or(false);
                    chosen.hide_taskbar = value.get("hideTaskbar").and_then(|v| v.as_bool()).unwrap_or(true);
                    match resolve_dir(&chosen) {
                        Err(error) => {
                            let _ = proxy.send_event(AppEvent::Finished(Err(error)));
                        }
                        Ok(dir) => {
                            busy = true;
                            installed_to = Some(dir.clone());
                            spawn_install(proxy.clone(), dir, chosen, self_exe.clone());
                        }
                    }
                }
                Some("uninstall") => {
                    let remove_settings = value.get("removeSettings").and_then(|v| v.as_bool()).unwrap_or(false);
                    if let Some(dir) = uninstall_dir.clone() {
                        busy = true;
                        spawn_uninstall(proxy.clone(), dir, remove_settings, parent_pid);
                    }
                }
                Some("launch") => {
                    if let Some(dir) = installed_to.as_ref() {
                        launch_app(dir);
                    }
                }
                Some("close") => {
                    if busy {
                        return;
                    }
                    if uninstalling {
                        schedule_cleanup(&self_exe);
                    }
                    *control_flow = ControlFlow::Exit;
                }
                Some("minimize") => window.set_minimized(true),
                Some("drag") => {
                    let _ = window.drag_window();
                }
                _ => {}
            },
            _ => {}
        }
    });
}

fn spawn_install(proxy: EventLoopProxy<AppEvent>, dir: PathBuf, options: Options, self_exe: PathBuf) {
    std::thread::spawn(move || {
        shell::init_com();
        let mut report = |step: Step, percent: u8| {
            let _ = proxy.send_event(AppEvent::Progress(step.key(), percent));
            std::thread::sleep(std::time::Duration::from_millis(STEP_PAUSE_MS));
        };
        let result = install::run_install(&dir, &options, &payload(), &self_exe, &mut report);
        let _ = proxy.send_event(AppEvent::Finished(result));
    });
}

fn spawn_uninstall(proxy: EventLoopProxy<AppEvent>, dir: PathBuf, remove_settings: bool, parent_pid: Option<u32>) {
    std::thread::spawn(move || {
        shell::init_com();
        if let Some(parent) = parent_pid {
            process::wait_for_parent(parent, std::time::Duration::from_secs(15));
        }
        let mut report = |step: Step, percent: u8| {
            let _ = proxy.send_event(AppEvent::Progress(step.key(), percent));
            std::thread::sleep(std::time::Duration::from_millis(STEP_PAUSE_MS));
        };
        let result = install::authorize_uninstall(&dir)
            .and_then(|dir| install::run_uninstall(&dir, remove_settings, payload::POMAR_EXE, false, &mut report));
        let _ = proxy.send_event(AppEvent::Finished(result));
    });
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let exe = std::env::current_exe().unwrap_or_default();
    let invocation = args::parse(&arguments, running_as_uninstaller(&exe));

    match invocation.mode.clone() {
        Mode::Install => {
            if invocation.silent {
                std::process::exit(silent_install(&invocation.options));
            }
            gui(invocation, None);
        }
        Mode::Uninstall { from_temp: None } => {
            let dir = if running_as_uninstaller(&exe) {
                exe.parent().map(Path::to_path_buf)
            } else {
                install::installed_dir()
            };
            let Some(dir) = dir else { std::process::exit(2) };
            match relaunch_uninstaller_from_temp(&exe, &dir, &invocation) {
                Ok((child, run)) if invocation.silent => {
                    std::process::exit(wait_for_uninstall_result(child, &run.result))
                }
                Ok(_) => {}
                Err(_) => std::process::exit(3),
            }
        }
        Mode::Uninstall { from_temp: Some(dir) } => {
            if invocation.silent {
                std::process::exit(silent_uninstall(&dir, &invocation));
            }
            gui(invocation, Some(dir));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relaunched_uninstaller_keeps_the_requested_language() {
        let invocation = args::parse(&["/uninstall".to_string(), "/lang=pt".to_string()], false);
        let arguments = relaunch_arguments(Path::new("C:\\Apps\\Pomar"), &invocation);
        assert!(arguments.iter().any(|a| a == "/lang=pt"));
        assert_eq!(arguments[0], "/uninstall");
    }

    #[test]
    fn relaunched_uninstaller_omits_language_when_none_was_given() {
        let invocation = args::parse(&["/uninstall".to_string(), "/S".to_string()], false);
        let arguments = relaunch_arguments(Path::new("C:\\Apps\\Pomar"), &invocation);
        assert!(!arguments.iter().any(|a| a.to_string_lossy().starts_with("/lang=")));
        assert!(arguments.iter().any(|a| a == "/S"));
        assert!(!arguments.iter().any(|a| a == "/result"));
        assert!(arguments.iter().any(|a| a == "/parent"));
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pomar-main-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_original_setup_is_never_treated_as_a_disposable_temp_copy() {
        let root = scratch("original");
        let setup = root.join("pomar-setup.exe");
        std::fs::write(&setup, b"setup").unwrap();
        assert_eq!(temp_copy_dir(&setup), None);
        let named = root.join(TEMP_COPY_NAME);
        std::fs::write(&named, b"setup").unwrap();
        assert_eq!(temp_copy_dir(&named), None);
        schedule_cleanup(&setup);
        report_result(&setup, 0);
        assert!(setup.exists());
        assert!(!root.join(RESULT_NAME).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn each_relaunch_gets_its_own_folder_and_result_is_written_only_into_it() {
        let root = scratch("relaunch");
        let setup = root.join("pomar-setup.exe");
        std::fs::write(&setup, b"setup").unwrap();
        let first = prepare_temp_run(&setup).unwrap();
        let second = prepare_temp_run(&setup).unwrap();
        assert_ne!(first.exe.parent(), second.exe.parent());
        assert_eq!(std::fs::read_to_string(&first.result).unwrap(), "");
        assert!(temp_copy_dir(&first.exe).is_some());
        report_result(&first.exe, 7);
        assert_eq!(std::fs::read_to_string(&first.result).unwrap(), "7");
        assert_eq!(std::fs::read_to_string(&second.result).unwrap(), "");
        for run in [first, second] {
            let _ = std::fs::remove_dir_all(run.exe.parent().unwrap());
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_stale_result_from_a_reused_pid_cannot_be_returned() {
        let root = scratch("stale");
        let setup = root.join("pomar-setup.exe");
        std::fs::write(&setup, b"setup").unwrap();
        let old = std::env::temp_dir().join(format!("pomar-uninstall-{}.result", std::process::id()));
        std::fs::write(&old, "0").unwrap();
        let run = prepare_temp_run(&setup).unwrap();
        let child = Command::new(paths::system_tool("cmd.exe")).args(["/C", "exit", "0"]).spawn().unwrap();
        assert_eq!(wait_for_uninstall_result(child, &run.result), 3);
        let _ = std::fs::remove_file(old);
        let _ = std::fs::remove_dir_all(run.exe.parent().unwrap());
        let _ = std::fs::remove_dir_all(root);
    }
}
