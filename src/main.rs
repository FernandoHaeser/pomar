#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod appbar;
mod autohide;
mod bar;
mod config;
mod glass;
mod icons;
mod launch;
mod log;
mod menu;
mod placement;
mod popover;
mod running;
mod state;
mod system;
mod taskbar;
mod ui;

use appbar::{Appbar, Edge};
use autohide::{AutoHide, Target};
use bar::{BAR_PAD, Bar};
use config::{BarSettings, DockSettings, GlassSettings};
use glass::{GlassWindow, Shape};
use placement::Geometry;
use popover::{POPOVER_PAD, Pending, Popover};
use state::{Shared, Surface, UserEvent};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowExtWindows;
use windows::Win32::Foundation::HWND;

const REPO_URL: &str = "https://github.com/FernandoHaeser/pomar";
const DOCK_GLASS_PAD: f64 = 28.0;

fn cli_flag_value(name: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == name {
            return args.next();
        }
    }
    None
}

fn cli_has(name: &str) -> bool {
    std::env::args().skip(1).any(|arg| arg == name)
}

struct Layout {
    css_width: f64,
}

fn single_instance() -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    unsafe {
        let handle = CreateMutexW(None, true, windows::core::w!("Local\\PomarSingleInstance")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(handle)
    }
}

fn eval_json_arg(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

fn main() {
    if cli_has("--restore-taskbar") {
        taskbar::restore();
        println!("autohide={} tray_visible={}", taskbar::autohide_enabled(), taskbar::tray_visible());
        return;
    }
    if let Some(pid) = cli_flag_value("--taskbar-watchdog").and_then(|v| v.parse::<u32>().ok()) {
        taskbar::watchdog(pid);
        return;
    }
    if cli_has("--taskbar-state") {
        println!("autohide={} tray_visible={}", taskbar::autohide_enabled(), taskbar::tray_visible());
        return;
    }
    if cli_has("--probe") {
        println!("{}", system::probe(cli_flag_value("--do").as_deref()));
        return;
    }
    let _instance = match single_instance() {
        Some(handle) => handle,
        None => return,
    };
    let config_path = config::config_path(cli_flag_value("--config"));
    if let Err(e) = config::ensure_default(&config_path) {
        log::write(&format!("could not create default config: {e}"));
    }
    let initial = config::load(&config_path).unwrap_or_default();
    taskbar::install_panic_restore();
    if initial.hide_windows_taskbar && !cli_has("--keep-taskbar") {
        taskbar::hide();
    } else {
        taskbar::restore_if_stuck();
    }

    let monitor_at_start = placement::primary_monitor();
    let backdrop = cli_flag_value("--backdrop").and_then(|path| {
        glass::load_backdrop(
            &path,
            (monitor_at_start.full.left, monitor_at_start.full.top),
            (
                monitor_at_start.full.right - monitor_at_start.full.left,
                monitor_at_start.full.bottom - monitor_at_start.full.top,
            ),
        )
    });
    glass::init_debug(glass::DebugOptions {
        capturable: cli_has("--capturable"),
        backdrop: backdrop.map(Arc::new),
        dump_dir: cli_flag_value("--dump-glass").map(std::path::PathBuf::from),
        stats: cli_has("--stats"),
    });
    let bar_enabled = initial.bar.enabled && !cli_has("--no-bar");

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut web_context = ui::web_context();
    let dock_window = ui::make_face(&event_loop, "Pomar");
    let face_handle = dock_window.hwnd();
    let dock_webview = ui::make_webview(&mut web_context, &dock_window, Surface::Dock, "dock.html", proxy.clone());

    let glass_proxy = |surface: Surface| {
        let proxy = proxy.clone();
        move |dark: bool| {
            let _ = proxy.send_event(UserEvent::GlassMode(surface, dark));
        }
    };

    let shelf = GlassWindow::create(
        "dock",
        initial.glass.clone(),
        Shape { radius: 22.0, pad: DOCK_GLASS_PAD as i32, tint_strength: 0.7 },
        glass_proxy(Surface::Dock),
    )
    .expect("glass window");
    let shelf_handle = shelf.hwnd;

    let bar_window = ui::make_face(&event_loop, "Pomar Bar");
    let bar_webview = ui::make_webview(&mut web_context, &bar_window, Surface::Bar, "bar.html", proxy.clone());
    let bar_glass = GlassWindow::create(
        "bar",
        initial.glass.clone(),
        Shape { radius: 2.0, pad: BAR_PAD as i32, tint_strength: 0.4 },
        glass_proxy(Surface::Bar),
    )
    .expect("bar glass");
    let mut bar = Bar::new(bar_glass, bar_window.hwnd());

    let popover_window = ui::make_face(&event_loop, "Pomar Panel");
    let popover_webview = ui::make_webview(&mut web_context, &popover_window, Surface::Popover, "popover.html", proxy.clone());
    let popover_glass = GlassWindow::create(
        "popover",
        initial.glass.clone(),
        Shape { radius: 26.0, pad: POPOVER_PAD as i32, tint_strength: 1.0 },
        glass_proxy(Surface::Popover),
    )
    .expect("popover glass");
    let mut popover = Popover::new(popover_window, popover_webview, popover_glass);

    let system_handle = system::spawn(proxy.clone());

    let shared = Arc::new(Shared::default());
    state::spawn(config_path.clone(), proxy.clone(), shared.clone());

    let geometry = Arc::new(Mutex::new(Geometry::default()));
    let offset = Arc::new(AtomicI32::new(0));
    let dock_hold = Arc::new(AtomicBool::new(false));
    let mut settings: DockSettings = initial.dock.clone();
    let mut glass_settings: GlassSettings = initial.glass.clone();
    let mut bar_settings: BarSettings = initial.bar.clone();
    let mut layout = Layout { css_width: 0.0 };
    let mut appbar = Appbar::new(shelf.handle(), Edge::Bottom);
    let mut autohide: Option<AutoHide> = None;
    let mut system_json = String::new();
    let mut foreground: Option<isize> = None;
    let mut bar_dark = true;
    let mut popover_dark = true;

    let relayout = move |settings: &DockSettings,
                             glass_settings: &GlassSettings,
                             layout: &Layout,
                             appbar: &mut Appbar,
                             autohide: &mut Option<AutoHide>,
                             scale: f64| {
        if layout.css_width <= 0.0 {
            return;
        }
        let px = |v: f64| (v * scale).round() as i32;
        let shelf_width = px(layout.css_width);
        let shelf_height = px(settings.shelf_height() as f64);
        let margin = px(settings.bottom_margin as f64);
        let headroom = px(settings.headroom() as f64);
        let side = px(settings.side_margin() as f64);
        let monitor = placement::primary_monitor();

        let reserve = settings.reserve_work_area && !settings.auto_hide;
        let bottom_edge = if reserve {
            let rect = appbar.reserve(monitor.full, shelf_height + margin * 2);
            rect.bottom - margin
        } else {
            appbar.release();
            monitor.work.bottom - margin
        };

        let computed =
            placement::compute(&monitor, bottom_edge, shelf_width, shelf_height, headroom, side, px(DOCK_GLASS_PAD));
        *geometry.lock().unwrap() = computed;
        shelf.set_settings(glass_settings.clone());
        shelf.set_shape(Shape { radius: px(22.0) as f32, pad: px(DOCK_GLASS_PAD), tint_strength: 0.7 });

        if settings.auto_hide {
            if autohide.is_none() {
                *autohide = Some(AutoHide::start(Target {
                    face: face_handle,
                    shelf: shelf_handle,
                    geometry: geometry.clone(),
                    offset: offset.clone(),
                    edge: Edge::Bottom,
                    hold: dock_hold.clone(),
                }));
            }
        } else {
            *autohide = None;
            offset.store(0, Ordering::Relaxed);
        }
        placement::apply(face_handle, shelf_handle, &computed, offset.load(Ordering::Relaxed));
        shelf.nudge();
    };

    let sync_bar_rect = |bar: &Bar, popover: &Popover| {
        *popover.bar_rect.lock().unwrap() = bar.geometry.lock().unwrap().shelf;
    };

    if bar_enabled {
        bar.relayout(&bar_settings, &glass_settings, bar_window.scale_factor());
        sync_bar_rect(&bar, &popover);
    }

    let config_dir = config_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let menu_owner = HWND(face_handle as *mut c_void);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let scale = dock_window.scale_factor();
        match event {
            Event::UserEvent(UserEvent::Push(json)) => {
                let _ = dock_webview.evaluate_script(&format!("window.pomar && window.pomar.update({json})"));
            }
            Event::UserEvent(UserEvent::GlassMode(surface, dark)) => {
                let mode = if dark { "dark" } else { "light" };
                let script = format!("window.pomar && window.pomar.setMode('{mode}')");
                match surface {
                    Surface::Dock => {
                        let _ = dock_webview.evaluate_script(&script);
                    }
                    Surface::Bar => {
                        bar_dark = dark;
                        let _ = bar_webview.evaluate_script(&script);
                    }
                    Surface::Popover => {
                        popover_dark = dark;
                        let _ = popover.webview.evaluate_script(&script);
                    }
                }
            }
            Event::UserEvent(UserEvent::Settings(new_dock, new_glass, new_bar)) => {
                settings = new_dock;
                glass_settings = new_glass;
                bar_settings = new_bar;
                relayout(&settings, &glass_settings, &layout, &mut appbar, &mut autohide, scale);
                if bar_enabled {
                    bar.relayout(&bar_settings, &glass_settings, bar_window.scale_factor());
                    sync_bar_rect(&bar, &popover);
                }
            }
            Event::UserEvent(UserEvent::System(json, hwnd)) => {
                foreground = hwnd.or(foreground);
                system_json = json;
                let script = format!("window.pomar && window.pomar.system({system_json})");
                let _ = bar_webview.evaluate_script(&script);
                if popover.visible || popover.pending.is_some() {
                    let _ = popover.webview.evaluate_script(&script);
                }
            }
            Event::UserEvent(UserEvent::Lists(kind, json)) => {
                let script = format!("window.pomar && window.pomar.lists({}, {json})", eval_json_arg(&kind));
                let _ = popover.webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::HidePopover(generation)) => {
                if popover.finish_hide(generation) {
                    bar.hold.store(false, Ordering::Relaxed);
                    let _ = bar_webview.evaluate_script("window.pomar && window.pomar.setPopover('')");
                }
            }
            Event::UserEvent(UserEvent::DismissPopover) => {
                popover.pending = None;
                let _ = popover.webview.evaluate_script("window.pomar && window.pomar.close()");
                popover.begin_hide(proxy.clone());
            }
            Event::UserEvent(UserEvent::Ipc(Surface::Dock, value)) => {
                match value.get("type").and_then(|v| v.as_str()) {
                    Some("ready") => {
                        let json = shared.latest_json.lock().unwrap().clone();
                        if !json.is_empty() {
                            let _ = dock_webview.evaluate_script(&format!("window.pomar && window.pomar.update({json})"));
                        }
                    }
                    Some("layout") => {
                        if let Some(width) = value.get("width").and_then(|v| v.as_f64()) {
                            if width.is_finite() && width > 0.0 && (width - layout.css_width).abs() > 0.5 {
                                layout.css_width = width;
                                relayout(&settings, &glass_settings, &layout, &mut appbar, &mut autohide, scale);
                            }
                        }
                    }
                    Some("activate") => {
                        let id = value.get("id").and_then(|v| v.as_str()).map(String::from);
                        let target = id.and_then(|id| shared.targets.lock().unwrap().get(&id).cloned());
                        if let Some(target) = target {
                            match target.hwnd {
                                Some(hwnd) if launch::window_alive(hwnd) => launch::activate(hwnd),
                                _ => launch::open(&target.launch_path, target.args.as_deref()),
                            }
                        }
                    }
                    Some("contextmenu") => {
                        let id = value.get("id").and_then(|v| v.as_str()).map(String::from);
                        let target = id.and_then(|id| shared.targets.lock().unwrap().get(&id).cloned());
                        match menu::show(menu_owner, target.is_some()) {
                            Some(menu::MenuAction::Open) => {
                                if let Some(target) = target {
                                    launch::open(&target.launch_path, target.args.as_deref());
                                }
                            }
                            Some(menu::MenuAction::Reload) => shared.reload.store(true, Ordering::Relaxed),
                            Some(menu::MenuAction::OpenConfigFolder) => launch::open_folder(&config_dir),
                            Some(menu::MenuAction::Quit) => {
                                appbar.release();
                                bar.release();
                                taskbar::restore();
                                *control_flow = ControlFlow::Exit;
                            }
                            None => {}
                        }
                    }
                    _ => {}
                }
            }
            Event::UserEvent(UserEvent::Ipc(Surface::Bar, value)) => match value.get("type").and_then(|v| v.as_str()) {
                Some("ready") => {
                    if !system_json.is_empty() {
                        let _ = bar_webview.evaluate_script(&format!("window.pomar && window.pomar.system({system_json})"));
                    }
                    let _ = bar_webview.evaluate_script(&format!(
                        "window.pomar && window.pomar.setMode('{}')",
                        if bar_dark { "dark" } else { "light" }
                    ));
                    let _ = bar_webview.evaluate_script(&format!(
                        "window.pomar && window.pomar.config({})",
                        serde_json::json!({ "battery_percent": bar_settings.show_battery_percent })
                    ));
                }
                Some("open") => {
                    let view = value.get("view").and_then(|v| v.as_str()).unwrap_or("cc").to_string();
                    let right = value.get("align").and_then(|v| v.as_str()) != Some("left");
                    let x = value.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if popover.visible && popover.view == view {
                        popover.pending = None;
                        let _ = popover.webview.evaluate_script("window.pomar && window.pomar.close()");
                        popover.begin_hide(proxy.clone());
                    } else {
                        popover.anchor = (x, right);
                        popover.view = view.clone();
                        popover.pending = Some(Pending { view: view.clone(), align_right: right, x });
                        let mode = if popover_dark { "dark" } else { "light" };
                        let _ = popover.webview.evaluate_script(&format!("window.pomar && window.pomar.setMode('{mode}')"));
                        let system = if system_json.is_empty() { "null".to_string() } else { system_json.clone() };
                        let _ = popover.webview.evaluate_script(&format!(
                            "window.pomar && window.pomar.open({}, {system})",
                            eval_json_arg(&view)
                        ));
                        let _ = bar_webview.evaluate_script(&format!(
                            "window.pomar && window.pomar.setPopover({})",
                            eval_json_arg(&view)
                        ));
                        system_handle.send(system::Action::Refresh);
                    }
                }
                _ => {}
            },
            Event::UserEvent(UserEvent::Ipc(Surface::Popover, value)) => match value.get("type").and_then(|v| v.as_str()) {
                Some("size") => {
                    let width = value.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let height = value.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    if width > 0.0 && height > 0.0 && (popover.pending.is_some() || popover.visible) {
                        let (bar_bottom, origin_x) = if bar_enabled {
                            let shelf = bar.geometry.lock().unwrap().shelf;
                            (shelf.bottom, shelf.left)
                        } else {
                            (placement::primary_monitor().full.top, 0)
                        };
                        let scale = bar_window.scale_factor();
                        popover.place(width, height, scale, bar_bottom, origin_x, &glass_settings);
                        if !popover.visible {
                            popover.show(proxy.clone());
                            bar.hold.store(true, Ordering::Relaxed);
                            let _ = popover.webview.evaluate_script("window.pomar && window.pomar.shown()");
                        }
                        popover.pending = None;
                    }
                }
                Some("action") => {
                    if let Some(action) = system::parse_action(&value) {
                        system_handle.send(action);
                    }
                }
                Some("settings") => {
                    let page = value.get("page").and_then(|v| v.as_str()).unwrap_or("home");
                    if let Some(uri) = system::settings_uri(page) {
                        launch::open(uri, None);
                    }
                    let _ = popover.webview.evaluate_script("window.pomar && window.pomar.close()");
                    popover.begin_hide(proxy.clone());
                }
                Some("close") => {
                    let _ = popover.webview.evaluate_script("window.pomar && window.pomar.close()");
                    popover.begin_hide(proxy.clone());
                }
                Some("command") => {
                    let command = value.get("command").and_then(|v| v.as_str()).unwrap_or("");
                    let window_command = |c| {
                        if let Some(hwnd) = foreground {
                            system_handle.send(system::Action::Window(hwnd, c));
                        }
                    };
                    match command {
                        "window_minimize" => window_command(system::focus::WindowCommand::Minimize),
                        "window_maximize" => window_command(system::focus::WindowCommand::Maximize),
                        "window_restore" => window_command(system::focus::WindowCommand::Restore),
                        "window_close" => window_command(system::focus::WindowCommand::Close),
                        "reload" => shared.reload.store(true, Ordering::Relaxed),
                        "config_folder" => launch::open_folder(&config_dir),
                        "about" => launch::open(REPO_URL, None),
                        "quit" => {
                            appbar.release();
                            bar.release();
                            taskbar::restore();
                            *control_flow = ControlFlow::Exit;
                        }
                        _ => {}
                    }
                    let _ = popover.webview.evaluate_script("window.pomar && window.pomar.close()");
                    popover.begin_hide(proxy.clone());
                }
                Some("ready") => {}
                _ => {}
            },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                appbar.release();
                bar.release();
                taskbar::restore();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
