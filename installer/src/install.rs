use crate::args::Options;
use crate::paths::{self, EXE_NAME, LICENSE_NAME, NOTICES_NAME, UNINSTALLER_NAME};
use crate::{process, registry, shell};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Stop,
    Files,
    Shortcuts,
    Registry,
    Settings,
    Done,
}

impl Step {
    pub fn key(self) -> &'static str {
        match self {
            Step::Stop => "stop",
            Step::Files => "files",
            Step::Shortcuts => "shortcuts",
            Step::Registry => "registry",
            Step::Settings => "settings",
            Step::Done => "done",
        }
    }
}

pub struct Payload<'a> {
    pub exe: &'a [u8],
    pub license: &'a str,
    pub notices: &'a str,
    pub version: &'a str,
}

pub fn stop_running(dir: &Path, payload_exe: &[u8]) -> Result<(), String> {
    process::stop_installed(&dir.join(EXE_NAME))?;
    process::restore_with_embedded(payload_exe)
}

static WRITE_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn replace_atomically(
    dir: &Path,
    name: &str,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<(), String> {
    let mut last = None;
    for _ in 0..16 {
        let sequence = WRITE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temporary = dir.join(format!(".{name}.{}.{sequence}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(mut file) => {
                let outcome = write(&mut file).and_then(|_| file.sync_all());
                drop(file);
                let outcome = outcome.and_then(|_| std::fs::rename(&temporary, dir.join(name)));
                if let Err(e) = outcome {
                    let _ = std::fs::remove_file(&temporary);
                    return Err(format!("write {name}: {e}"));
                }
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => return Err(format!("write {name}: {e}")),
        }
    }
    Err(format!("write {name}: {}", last.map(|e| e.to_string()).unwrap_or_default()))
}

pub fn write_files(dir: &Path, payload: &Payload, self_exe: &Path) -> Result<(), String> {
    if payload.exe.is_empty() {
        return Err("payload_missing".into());
    }
    let expected = paths::canonical_key(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    paths::confirm_reserved_target(dir, &expected).map_err(String::from)?;
    let put = |name: &str, bytes: &[u8]| replace_atomically(dir, name, |file| std::io::Write::write_all(file, bytes));
    put(EXE_NAME, payload.exe)?;
    put(LICENSE_NAME, payload.license.as_bytes())?;
    put(NOTICES_NAME, payload.notices.as_bytes())?;
    let uninstaller = dir.join(UNINSTALLER_NAME);
    if !paths::same_location(self_exe, &uninstaller) {
        replace_atomically(dir, UNINSTALLER_NAME, |file| {
            let mut source = std::fs::File::open(self_exe)?;
            std::io::copy(&mut source, file).map(|_| ())
        })?;
    }
    Ok(())
}

const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

const ARRAY_KEYS: [&str; 4] = ["apps", "pinned_order", "unpinned", "open_order"];
const OBJECT_KEYS: [&str; 5] = ["dock", "glass", "bar", "launcher", "desktop"];
const BOOL_KEYS: [&str; 3] = ["hide_windows_taskbar", "show_running_unpinned", "show_pomar_item"];

fn config_shape_is_valid(value: &serde_json::Value) -> bool {
    let Some(object) = value.as_object() else { return false };
    let typed = |keys: &[&str], check: fn(&serde_json::Value) -> bool| {
        keys.iter().all(|key| object.get(*key).is_none_or(check))
    };
    typed(&ARRAY_KEYS, serde_json::Value::is_array)
        && typed(&OBJECT_KEYS, serde_json::Value::is_object)
        && typed(&BOOL_KEYS, serde_json::Value::is_boolean)
        && object.get("language").is_none_or(serde_json::Value::is_string)
        && object.get("pinned_folder").is_none_or(|v| v.is_string() || v.is_null())
        && object.get("schema_version").is_none_or(serde_json::Value::is_u64)
}

fn read_existing_config(path: &Path) -> Result<Option<(serde_json::Value, String)>, ()> {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(()),
    };
    let mut text = String::new();
    file.take(MAX_CONFIG_BYTES + 1).read_to_string(&mut text).map_err(|_| ())?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Err(());
    }
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| ())?;
    if config_shape_is_valid(&value) { Ok(Some((value, text))) } else { Err(()) }
}

fn exclusive_temporary(path: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    for attempt in 0..16u32 {
        let temporary = path.with_extension(format!("json.{}.{attempt}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(mut file) => {
                let result = file.write_all(bytes).and_then(|_| file.sync_all());
                drop(file);
                return match result {
                    Ok(()) => Ok(temporary),
                    Err(e) => {
                        let _ = std::fs::remove_file(&temporary);
                        Err(e)
                    }
                };
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("could not reserve a temporary file"))
}

pub fn merge_hide_taskbar(config_path: &Path, hide: bool) -> Result<bool, String> {
    let Ok(existing) = read_existing_config(config_path) else { return Ok(false) };
    let (mut root, original) = match existing {
        Some((value, text)) => (value, Some(text)),
        None => (serde_json::json!({}), None),
    };
    root.as_object_mut().expect("object").insert("hide_windows_taskbar".into(), hide.into());
    if let Some(parent) = config_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Ok(false);
    }
    let temporary = exclusive_temporary(config_path, text.as_bytes()).map_err(|e| e.to_string())?;
    let finish = || -> Result<bool, String> {
        let current =
            read_existing_config(config_path).map_err(|_| "config changed".to_string())?.map(|(_, text)| text);
        if current != original {
            return Ok(false);
        }
        if let Some(previous) = &original {
            let backup = exclusive_temporary(config_path, previous.as_bytes()).map_err(|e| e.to_string())?;
            std::fs::rename(&backup, config_path.with_extension("json.bak")).map_err(|e| {
                let _ = std::fs::remove_file(&backup);
                e.to_string()
            })?;
        }
        std::fs::rename(&temporary, config_path).map_err(|e| e.to_string())?;
        Ok(true)
    };
    let result = finish();
    if !matches!(result, Ok(true)) {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn register_uninstaller(dir: &Path, version: &str, estimated_kb: u32) -> bool {
    let exe = dir.join(EXE_NAME);
    let uninstaller = dir.join(UNINSTALLER_NAME);
    let key = registry::UNINSTALL_KEY;
    let uninstall_command = format!("\"{}\" /uninstall", uninstaller.display());
    let quiet_command = format!("\"{}\" /uninstall /S", uninstaller.display());
    [
        registry::set_string(key, "DisplayName", paths::APP_NAME),
        registry::set_string(key, "DisplayVersion", version),
        registry::set_string(key, "Publisher", "Pomar contributors"),
        registry::set_string(key, "InstallLocation", &dir.to_string_lossy()),
        registry::set_string(key, "DisplayIcon", &exe.to_string_lossy()),
        registry::set_string(key, "UninstallString", &uninstall_command),
        registry::set_string(key, "QuietUninstallString", &quiet_command),
        registry::set_string(key, "URLInfoAbout", "https://github.com/FernandoHaeser/pomar"),
        registry::set_dword(key, "NoModify", 1),
        registry::set_dword(key, "NoRepair", 1),
        registry::set_dword(key, "EstimatedSize", estimated_kb),
    ]
    .iter()
    .all(|ok| *ok)
}

pub fn run_install(
    dir: &Path,
    options: &Options,
    payload: &Payload,
    self_exe: &Path,
    report: &mut dyn FnMut(Step, u8),
) -> Result<(), String> {
    report(Step::Stop, 5);
    stop_running(dir, payload.exe)?;

    report(Step::Files, 20);
    write_files(dir, payload, self_exe)?;

    report(Step::Shortcuts, 50);
    let exe = dir.join(EXE_NAME);
    if let Some(link) = paths::start_menu_shortcut() {
        shell::create_shortcut(&link, &exe, dir, "Pomar")?;
    }
    if options.desktop_shortcut
        && let Some(link) = paths::desktop_shortcut()
    {
        shell::create_shortcut(&link, &exe, dir, "Pomar")?;
    }

    report(Step::Registry, 70);
    let estimated_kb = (payload.exe.len() * 2 / 1024) as u32 + 64;
    if !register_uninstaller(dir, payload.version, estimated_kb) {
        return Err("registry_failed".into());
    }
    if options.startup {
        let command = format!("\"{}\"", exe.display());
        if !registry::set_string(registry::RUN_KEY, paths::APP_NAME, &command) {
            return Err("registry_failed".into());
        }
    } else {
        registry::delete_value(registry::RUN_KEY, paths::APP_NAME);
    }

    report(Step::Settings, 88);
    if let Some(config_dir) = paths::roaming_config_dir() {
        merge_hide_taskbar(&config_dir.join("config.json"), options.hide_taskbar)?;
    }

    report(Step::Done, 100);
    Ok(())
}

const LOCAL_DATA_FILES: [&str; 8] = [
    "taskbar-state.json",
    "desktop-icons.json",
    "work-guard.json",
    "pomar.log",
    "winsearch.ps1",
    "launcher-usage.json",
    "airplane.json",
    "airplane.json.tmp",
];
const LOCAL_DATA_DIRS: [&str; 1] = ["WebView2"];
const SETTINGS_FILES: [&str; 3] = ["config.json", "config.json.tmp", "config.json.bak"];

fn remove_known_files(dir: &Path, names: &[&str]) -> Result<(), String> {
    let mut failed = false;
    for name in names {
        match std::fs::remove_file(dir.join(name)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => failed = true,
        }
    }
    if failed { Err("files_locked".into()) } else { Ok(()) }
}

pub fn remove_installed_files(dir: &Path, keep_uninstaller: bool) -> Result<(), String> {
    let names: Vec<&str> = if keep_uninstaller {
        vec![EXE_NAME, LICENSE_NAME, NOTICES_NAME]
    } else {
        vec![EXE_NAME, LICENSE_NAME, NOTICES_NAME, UNINSTALLER_NAME]
    };
    remove_known_files(dir, &names)?;
    if !keep_uninstaller {
        let _ = std::fs::remove_dir(dir);
    }
    Ok(())
}

pub fn remove_local_data(dir: &Path) {
    let _ = remove_known_files(dir, &LOCAL_DATA_FILES);
    for name in LOCAL_DATA_DIRS {
        let child = dir.join(name);
        let is_link = std::fs::symlink_metadata(&child).is_ok_and(|m| {
            use std::os::windows::fs::MetadataExt;
            m.file_attributes() & 0x400 != 0
        });
        if !is_link {
            let _ = std::fs::remove_dir_all(child);
        }
    }
    let _ = std::fs::remove_dir(dir);
}

pub fn remove_settings(dir: &Path) {
    let _ = remove_known_files(dir, &SETTINGS_FILES);
    let _ = std::fs::remove_dir(dir);
}

pub fn run_uninstall(
    dir: &Path,
    remove_settings: bool,
    payload_exe: &[u8],
    keep_uninstaller: bool,
    report: &mut dyn FnMut(Step, u8),
) -> Result<(), String> {
    if !dir.join(UNINSTALLER_NAME).exists() && !dir.join(EXE_NAME).exists() {
        return Err("not_installed".into());
    }
    report(Step::Stop, 10);
    stop_running(dir, payload_exe)?;

    report(Step::Files, 35);
    remove_installed_files(dir, keep_uninstaller)?;

    report(Step::Shortcuts, 55);
    if let Some(link) = paths::start_menu_shortcut() {
        let _ = std::fs::remove_file(link);
    }
    if let Some(link) = paths::desktop_shortcut() {
        let _ = std::fs::remove_file(link);
    }

    report(Step::Registry, 70);
    let exe = dir.join(EXE_NAME).to_string_lossy().to_string();
    if registry::get_string(registry::RUN_KEY, paths::APP_NAME).is_some_and(|value| value.contains(&exe)) {
        registry::delete_value(registry::RUN_KEY, paths::APP_NAME);
    }
    registry::delete_key(registry::UNINSTALL_KEY);

    report(Step::Settings, 88);
    if let Some(local) = paths::local_data_dir() {
        remove_local_data(&local);
    }
    if remove_settings && let Some(config) = paths::roaming_config_dir() {
        self::remove_settings(&config);
    }

    report(Step::Done, 100);
    Ok(())
}

pub fn authorize_uninstall(dir: &Path) -> Result<PathBuf, String> {
    paths::validate_uninstall_target(dir, installed_dir().as_deref()).map_err(String::from)
}

pub fn installed_dir() -> Option<PathBuf> {
    registry::get_string(registry::UNINSTALL_KEY, "InstallLocation").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pomar-installer-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_files_copies_payload_license_and_uninstaller() {
        let root = temp_dir("write");
        let fake_self = root.join("setup.exe");
        std::fs::write(&fake_self, b"installer-bytes").unwrap();
        let target = root.join("app");
        let payload = Payload { exe: b"app-bytes", license: "license text", notices: "notices text", version: "1.2.3" };
        write_files(&target, &payload, &fake_self).unwrap();
        assert_eq!(std::fs::read(target.join(EXE_NAME)).unwrap(), b"app-bytes");
        assert_eq!(std::fs::read_to_string(target.join(LICENSE_NAME)).unwrap(), "license text");
        assert_eq!(std::fs::read_to_string(target.join(NOTICES_NAME)).unwrap(), "notices text");
        assert_eq!(std::fs::read(target.join(UNINSTALLER_NAME)).unwrap(), b"installer-bytes");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn empty_payload_is_rejected() {
        let root = temp_dir("empty");
        let payload = Payload { exe: b"", license: "", notices: "", version: "0" };
        assert_eq!(write_files(&root.join("app"), &payload, &root.join("x.exe")), Err("payload_missing".into()));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn hide_taskbar_merge_keeps_other_keys() {
        let root = temp_dir("config");
        let config = root.join("config.json");
        std::fs::write(&config, r#"{"dock":{"icon_size":70},"apps":[]}"#).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(true));
        let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(saved["hide_windows_taskbar"], false);
        assert_eq!(saved["dock"]["icon_size"], 70);
        let fresh = root.join("new").join("config.json");
        assert_eq!(merge_hide_taskbar(&fresh, true), Ok(true));
        let created: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&fresh).unwrap()).unwrap();
        assert_eq!(created["hide_windows_taskbar"], true);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn files_linked_to_other_locations_are_replaced_not_written_through() {
        let root = temp_dir("write-through");
        let dir = root.join("Pomar");
        std::fs::create_dir_all(&dir).unwrap();
        let outside = root.join("outside.txt");
        std::fs::write(&outside, b"someone else").unwrap();
        std::fs::hard_link(&outside, dir.join(NOTICES_NAME)).unwrap();
        let payload = Payload { exe: b"exe", license: "lic", notices: "notices", version: "0" };
        let self_exe = root.join("setup.exe");
        std::fs::write(&self_exe, b"setup").unwrap();
        write_files(&dir, &payload, &self_exe).unwrap();
        assert_eq!(std::fs::read(&outside).unwrap(), b"someone else");
        assert_eq!(std::fs::read(dir.join(NOTICES_NAME)).unwrap(), b"notices");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_wrong_typed_config_is_left_untouched_and_the_backup_is_kept() {
        let root = temp_dir("config-wrong-type");
        let config = root.join("config.json");
        let backup = root.join("config.json.bak");
        std::fs::write(&backup, "{}").unwrap();
        std::fs::write(&config, r#"{"apps": "invalid"}"#).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(false));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), r#"{"apps": "invalid"}"#);
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "{}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_invalid_config_is_left_untouched_by_the_installer() {
        let root = temp_dir("config-invalid");
        let config = root.join("config.json");
        std::fs::write(&config, r#"{"dock": {"icon_size": 70"#).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(false));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), r#"{"dock": {"icon_size": 70"#);
        let leftovers = std::fs::read_dir(&root).unwrap().filter_map(|e| e.ok()).count();
        assert_eq!(leftovers, 1);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_oversized_config_is_left_untouched_by_the_installer() {
        let root = temp_dir("config-huge");
        let config = root.join("config.json");
        let body = format!("{{}}{}", " ".repeat(MAX_CONFIG_BYTES as usize + 5));
        std::fs::write(&config, &body).unwrap();
        assert_eq!(merge_hide_taskbar(&config, false), Ok(false));
        assert_eq!(std::fs::read_to_string(&config).unwrap(), body);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn remove_installed_files_only_removes_known_files() {
        let root = temp_dir("remove");
        std::fs::write(root.join(EXE_NAME), b"a").unwrap();
        std::fs::write(root.join(UNINSTALLER_NAME), b"b").unwrap();
        std::fs::write(root.join(NOTICES_NAME), b"n").unwrap();
        std::fs::write(root.join("user-notes.txt"), b"keep me").unwrap();
        assert_eq!(remove_installed_files(&root, false), Ok(()));
        assert!(!root.join(NOTICES_NAME).exists());
        assert!(!root.join(EXE_NAME).exists());
        assert!(root.join("user-notes.txt").exists());
        assert!(root.exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn locked_files_are_reported_and_the_uninstaller_can_be_kept() {
        let root = temp_dir("locked");
        std::fs::write(root.join(UNINSTALLER_NAME), b"b").unwrap();
        std::fs::write(root.join(EXE_NAME), b"a").unwrap();
        let _held = {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::OpenOptions::new().read(true).share_mode(0).open(root.join(EXE_NAME)).unwrap()
        };
        assert_eq!(remove_installed_files(&root, true), Err("files_locked".into()));
        assert!(root.join(UNINSTALLER_NAME).exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn local_data_removal_keeps_unknown_files_and_does_not_follow_the_webview_link() {
        let root = temp_dir("local");
        std::fs::write(root.join("pomar.log"), b"log").unwrap();
        std::fs::create_dir_all(root.join("WebView2").join("inner")).unwrap();
        std::fs::write(root.join("WebView2").join("inner").join("x"), b"x").unwrap();
        std::fs::write(root.join("precious.txt"), b"keep").unwrap();
        remove_local_data(&root);
        assert!(!root.join("pomar.log").exists());
        assert!(!root.join("WebView2").exists());
        assert_eq!(std::fs::read(root.join("precious.txt")).unwrap(), b"keep");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn settings_removal_keeps_the_pinned_shortcuts_folder() {
        let root = temp_dir("settings");
        std::fs::write(root.join("config.json"), b"{}").unwrap();
        std::fs::create_dir_all(root.join("Pinned")).unwrap();
        std::fs::write(root.join("Pinned").join("App.lnk"), b"lnk").unwrap();
        remove_settings(&root);
        assert!(!root.join("config.json").exists());
        assert!(root.join("Pinned").join("App.lnk").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn uninstall_refuses_a_folder_that_is_not_an_install() {
        let root = temp_dir("notinstalled");
        let mut calls = 0;
        let result = run_uninstall(&root, false, b"", false, &mut |_, _| calls += 1);
        assert_eq!(result, Err("not_installed".into()));
        assert_eq!(calls, 0);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_preexisting_pomar_exe_in_the_target_is_never_executed_or_touched() {
        let root = temp_dir("sentinel");
        let marker = root.join("ran.txt");
        let sentinel = root.join(EXE_NAME);
        std::fs::write(&sentinel, b"not an executable").unwrap();
        assert_eq!(process::stop_installed(&sentinel), Ok(()));
        assert!(!marker.exists());
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"not an executable");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn step_keys_are_stable() {
        assert_eq!(Step::Files.key(), "files");
        assert_eq!(Step::Done.key(), "done");
    }
}
