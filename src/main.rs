#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod appbar;
mod apps;
mod autohide;
mod autostart;
mod bar;
mod builtin_icons;
mod capture_probe;
mod config;
mod config_schema;
mod desktop_icons;
mod dock;
mod exit_name;
mod exit_request;
mod glass;
mod glyph_image;
mod hotkey;
mod icon_choice;
mod icon_decode;
mod icon_glyph;
mod icon_source;
mod icons;
mod launch;
mod launcher;
mod launcher_window;
mod local_file;
mod log;
mod menu;
mod menu_window;
mod open_order;
mod pins;
mod placement;
mod popover;
mod running;
mod settings_window;
mod state;
mod system;
mod taskbar;
mod theme_apply;
mod theme_resolve;
mod tray;
mod ui;

use bar::{BAR_PAD, Bar};
use config::Config;
use dock::{DOCK_GLASS_PAD, Dock};
use glass::{GlassWindow, Shape};
use hotkey::Hotkeys;
use launcher::{Act, Engine};
use launcher_window::LauncherWindow;
use menu_window::MenuWindow;
use popover::{POPOVER_PAD, Pending, Popover};
use settings_window::SettingsWindow;
use state::{Sections, Shared, Surface, TrayAction, UserEvent};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use wry::{WebContext, WebView};

const LAUNCHER_REOPEN_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(250);
const REPO_URL: &str = "https://github.com/FernandoHaeser/pomar";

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

fn instance_is_running() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, windows::core::w!("Local\\PomarSingleInstance")) {
            Ok(handle) => {
                let _ = CloseHandle(handle);
                true
            }
            Err(_) => false,
        }
    }
}

fn warn_invalid_config(path: &std::path::Path) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    use windows::core::HSTRING;
    let text = format!(
        "The settings file could not be read and was left untouched:\n{}\n\nPomar is using the last valid copy or the defaults, and will not change the file until it is fixed.",
        path.display()
    );
    std::thread::spawn(move || unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("Pomar"), MB_OK | MB_ICONWARNING);
    });
}

fn eval_json_arg(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

fn cursor_position() -> (i32, i32) {
    let mut point = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut point);
    }
    (point.x, point.y)
}

fn mode_name(dark: bool) -> &'static str {
    if dark { "dark" } else { "light" }
}

fn delayed(proxy: &EventLoopProxy<UserEvent>, millis: u64, event: fn() -> UserEvent) {
    let proxy = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(millis));
        let _ = proxy.send_event(event());
    });
}

fn watch_shell(proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        let mut known = taskbar::tray_handle();
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            let current = taskbar::tray_handle();
            if current != 0 && current != known {
                known = current;
                std::thread::sleep(Duration::from_millis(1500));
                let _ = proxy.send_event(UserEvent::ShellRestarted);
            }
        }
    });
}

fn watch_scale(proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        let mut known = placement::monitor_scale();
        loop {
            std::thread::sleep(Duration::from_millis(400));
            let current = placement::monitor_scale();
            if (current - known).abs() > f64::EPSILON {
                known = current;
                let _ = proxy.send_event(UserEvent::Relayout);
                std::thread::sleep(Duration::from_millis(700));
                let _ = proxy.send_event(UserEvent::Relayout);
            }
        }
    });
}

struct App {
    proxy: EventLoopProxy<UserEvent>,
    config_path: PathBuf,
    config_dir: PathBuf,
    config: Config,
    shared: Arc<Shared>,
    system_handle: system::Handle,
    web_context: WebContext,
    _dock_window: Window,
    dock_webview: WebView,
    dock: Dock,
    _bar_window: Window,
    bar_webview: WebView,
    bar: Bar,
    bar_enabled: bool,
    popover: Popover,
    settings: Option<SettingsWindow>,
    launcher: Option<LauncherWindow>,
    engine: Engine,
    hotkeys: Hotkeys,
    launcher_dark: bool,
    launcher_hidden_at: Option<std::time::Instant>,
    icons_enabled: Arc<std::sync::atomic::AtomicBool>,
    layout_length: f64,
    layout_icon: f64,
    system_json: String,
    foreground: Option<isize>,
    bar_dark: bool,
    popover_dark: bool,
    settings_dark: bool,
    save_pending: bool,
    last_written: Option<Sections>,
    taskbar_hidden: bool,
    menu: Option<MenuWindow>,
    menu_dark: bool,
}

impl App {
    fn sections(&self) -> Sections {
        Sections::of(&self.config)
    }

    fn scale(&self) -> f64 {
        placement::monitor_scale()
    }

    fn eval_dock(&self, script: &str) {
        let _ = self.dock_webview.evaluate_script(script);
    }

    fn hold_dock_label(&mut self, held: bool) {
        if held {
            self.dock.hide_label();
        }
        self.eval_dock(&format!("window.pomar && window.pomar.holdLabel({held})"));
    }

    fn push_dock_settings(&self) {
        let monitor = placement::primary_monitor();
        let edge = dock::edge_for(&self.config.dock);
        let max_length =
            dock::max_length_css(dock::work_length(monitor.work, edge), self.scale(), self.config.dock.side_margin());
        let language = match menu::resolve_language(&self.config.language) {
            menu::Language::Portuguese => "pt",
            menu::Language::English => "en",
        };
        let view = state::settings_view(&self.config.dock, max_length, language);
        if let Ok(json) = serde_json::to_string(&view) {
            self.eval_dock(&format!("window.pomar && window.pomar.settings({json})"));
        }
    }

    fn relayout_dock(&mut self) {
        let scale = self.scale();
        let mut dock = self.config.dock.clone();
        dock.reserve_work_area &= self.config.desktop.reserve_area;
        if self.layout_icon > 0.0 && (self.layout_icon as u32) < dock.icon_size {
            dock.icon_size = (self.layout_icon.round() as u32).max(16);
        }
        self.dock.relayout(&dock, &self.config.glass, self.layout_length, scale);
    }

    fn relayout_bar(&mut self) {
        if !self.bar_enabled {
            return;
        }
        let scale = self.scale();
        let mut bar = self.config.bar.clone();
        bar.reserve_work_area &= self.config.desktop.reserve_area;
        self.bar.relayout(&bar, &self.config.glass, scale);
        *self.popover.bar_rect.lock().unwrap() = self.bar.geometry.lock().unwrap().shelf;
        let _ = self.bar_webview.evaluate_script(&format!(
            "window.pomar && window.pomar.config({})",
            serde_json::json!({
                "battery_percent": self.config.bar.show_battery_percent,
                "clock_24h": self.config.bar.clock_24h,
                "show_date": self.config.bar.show_date,
            })
        ));
    }

    fn refresh_open_glass(&self) {
        let glass = &self.config.glass;
        self.popover.glass.set_settings(glass.clone());
        if let Some(settings) = self.settings.as_ref() {
            settings.glass.set_settings(glass.clone());
        }
        if let Some(launcher) = self.launcher.as_ref() {
            launcher.glass.set_settings(glass.clone());
        }
        if let Some(menu) = self.menu.as_ref() {
            menu.glass.set_settings(glass.clone());
        }
    }

    fn relayout_all(&mut self) {
        self.refresh_open_glass();
        self.push_dock_settings();
        self.relayout_dock();
        if self.config.bar.enabled {
            self.bar_enabled = true;
            self.relayout_bar();
        } else if self.bar_enabled {
            self.bar_enabled = false;
            self.bar.hide();
        }
        taskbar::reclaim_hidden_tray_area();
    }

    fn apply_taskbar_setting(&mut self) {
        let wanted = self.config.hide_windows_taskbar && !cli_has("--keep-taskbar");
        if wanted == self.taskbar_hidden {
            return;
        }
        if wanted {
            self.taskbar_hidden = taskbar::hide();
        } else {
            self.taskbar_hidden = false;
            taskbar::restore();
        }
        delayed(&self.proxy, 700, || UserEvent::Relayout);
    }

    fn apply_desktop_settings(&self) {
        let enabled = self.config.desktop.preserve_icons;
        self.icons_enabled.store(enabled, std::sync::atomic::Ordering::Relaxed);
        if !enabled {
            desktop_icons::discard();
        }
    }

    fn apply_launcher_settings(&mut self) {
        self.hotkeys.update(&self.config.launcher);
        self.engine.set_settings(&self.config.launcher);
    }

    fn toggle_launcher(&mut self) {
        let visible = self.launcher.as_ref().is_some_and(|l| l.visible);
        if visible {
            self.hide_launcher();
            return;
        }
        if !self.config.launcher.enabled {
            return;
        }
        if self.launcher_hidden_at.is_some_and(|at| at.elapsed() < LAUNCHER_REOPEN_DEBOUNCE) {
            return;
        }
        if self.popover.visible {
            self.popover.pending = None;
            self.close_popover();
        }
        let glass = self.config.glass.clone();
        let dark = self.launcher_dark;
        let scale = self.scale();
        if let Some(launcher) = self.launcher.as_mut() {
            let _ = launcher
                .webview
                .evaluate_script(&format!("window.pomar && window.pomar.setMode('{}')", mode_name(dark)));
            launcher.show(scale, &glass);
            hotkey::note_launcher_visible(true);
        }
    }

    fn hide_launcher(&mut self) {
        let proxy = self.proxy.clone();
        if let Some(launcher) = self.launcher.as_mut() {
            if launcher.visible {
                self.launcher_hidden_at = Some(std::time::Instant::now());
            }
            launcher.begin_hide(proxy);
            hotkey::note_launcher_visible(false);
        }
    }

    fn run_command(
        &mut self,
        command: launcher::catalog::Cmd,
        target: &EventLoopWindowTarget<UserEvent>,
        control_flow: &mut ControlFlow,
    ) {
        use launcher::catalog::Cmd;
        use system::radios::Kind;
        match command {
            Cmd::Quit => self.quit(control_flow),
            Cmd::PomarSettings => self.open_settings(target),
            Cmd::ToggleDock => self.handle_tray(TrayAction::ToggleDock, target),
            Cmd::ToggleTheme => {
                let dark = serde_json::from_str::<serde_json::Value>(&self.system_json)
                    .ok()
                    .and_then(|v| v.get("dark_theme").and_then(|d| d.as_bool()))
                    .unwrap_or(true);
                self.system_handle.send(system::Action::SetDark(!dark));
            }
            Cmd::WifiOn => self.system_handle.send(system::Action::SetRadio(Kind::WiFi, true)),
            Cmd::WifiOff => self.system_handle.send(system::Action::SetRadio(Kind::WiFi, false)),
            Cmd::BluetoothOn => self.system_handle.send(system::Action::SetRadio(Kind::Bluetooth, true)),
            Cmd::BluetoothOff => self.system_handle.send(system::Action::SetRadio(Kind::Bluetooth, false)),
            Cmd::ReloadConfig => self.shared.reload.store(true, Ordering::Relaxed),
            Cmd::ConfigFolder => launch::open_folder(&self.config_dir),
            Cmd::ClearHistory => self.engine.clear_history(),
        }
    }

    fn handle_launcher_ipc(
        &mut self,
        value: serde_json::Value,
        target: &EventLoopWindowTarget<UserEvent>,
        control_flow: &mut ControlFlow,
    ) {
        match value.get("type").and_then(|v| v.as_str()) {
            Some("query") => {
                let seq = value.get("seq").and_then(|v| v.as_u64()).unwrap_or(0);
                let text = value.get("text").and_then(|v| v.as_str()).unwrap_or("");
                self.engine.query(seq, text);
            }
            Some("size") => {
                let height = value.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if let Some(launcher) = self.launcher.as_mut() {
                    launcher.resize(height);
                }
            }
            Some("close") => self.hide_launcher(),
            Some("activate") => {
                let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let reveal = value.get("mode").and_then(|v| v.as_str()) == Some("folder");
                let Some(entry) = self.engine.entry(&id) else { return };
                self.hide_launcher();
                if entry.remember {
                    self.engine.record(&id);
                }
                if reveal {
                    if let Some(path) = entry.reveal {
                        launch::reveal(&path);
                    }
                    return;
                }
                match entry.act {
                    Act::Open(path) => launch::open(&path, None),
                    Act::Folder(path) => launch::open_directory(&path),
                    Act::Url(url) => launch::open(&url, None),
                    Act::Command(command) => self.run_command(command, target, control_flow),
                    Act::Copy => {}
                }
            }
            _ => {}
        }
    }

    fn schedule_save(&mut self) {
        if !self.save_pending {
            self.save_pending = true;
            delayed(&self.proxy, 350, || UserEvent::SaveConfig);
        }
    }

    fn settings_payload(&self) -> String {
        serde_json::json!({
            "config": {
                "dock": self.config.dock,
                "glass": self.config.glass,
                "bar": self.config.bar,
                "launcher": self.config.launcher,
                "desktop": self.config.desktop,
                "hide_windows_taskbar": self.config.hide_windows_taskbar,
                "show_running_unpinned": self.config.show_running_unpinned,
            },
            "autostart": autostart::is_enabled(),
            "minimize_animation": system::animations::minimize_enabled(),
        })
        .to_string()
    }

    fn open_settings(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        if self.settings.is_none() {
            self.settings =
                SettingsWindow::create(target, &mut self.web_context, self.proxy.clone(), &self.config.glass);
        }
        let scale = self.scale();
        let payload = self.settings_payload();
        let dark = self.settings_dark;
        let glass = self.config.glass.clone();
        if let Some(settings) = self.settings.as_mut() {
            let _ = settings
                .webview
                .evaluate_script(&format!("window.pomar && window.pomar.setMode('{}')", mode_name(dark)));
            let _ = settings.webview.evaluate_script(&format!("window.pomar && window.pomar.load({payload})"));
            settings.show(scale, &glass);
        }
    }

    fn quit(&mut self, control_flow: &mut ControlFlow) {
        self.dock.release();
        self.bar.release();
        self.icons_enabled.store(false, std::sync::atomic::Ordering::Relaxed);
        desktop_icons::stop_keeper();
        taskbar::finish();
        desktop_icons::finish();
        tray::remove();
        *control_flow = ControlFlow::Exit;
    }

    fn close_popover(&mut self) {
        let _ = self.popover.webview.evaluate_script("window.pomar && window.pomar.close()");
        self.popover.begin_hide(self.proxy.clone());
    }

    fn on_settings_from_file(&mut self, sections: Sections) {
        if sections == self.sections() || self.last_written.as_ref() == Some(&sections) {
            return;
        }
        self.last_written = None;
        self.config.dock = sections.dock;
        self.config.glass = sections.glass;
        self.config.bar = sections.bar;
        self.config.launcher = sections.launcher;
        self.config.desktop = sections.desktop;
        self.apply_desktop_settings();
        self.apply_launcher_settings();
        self.config.hide_windows_taskbar = sections.hide_windows_taskbar;
        self.config.show_running_unpinned = sections.show_running_unpinned;
        self.apply_taskbar_setting();
        self.relayout_all();
        if let Some(settings) = self.settings.as_ref().filter(|s| s.visible) {
            let payload = self.settings_payload();
            let _ = settings.webview.evaluate_script(&format!("window.pomar && window.pomar.load({payload})"));
        }
    }

    fn handle_tray(&mut self, action: TrayAction, target: &EventLoopWindowTarget<UserEvent>) {
        match action {
            TrayAction::Settings => self.open_settings(target),
            TrayAction::ToggleDock => {
                if self.dock.visible {
                    self.dock.hide();
                } else {
                    self.dock.visible = true;
                    self.relayout_dock();
                }
                tray::DOCK_VISIBLE.store(self.dock.visible, Ordering::Relaxed);
            }
            TrayAction::ToggleAutostart => {
                autostart::set_enabled(!autostart::is_enabled());
            }
        }
    }

    fn handle_dock_ipc(&mut self, value: serde_json::Value) {
        match value.get("type").and_then(|v| v.as_str()) {
            Some("ready") => {
                self.push_dock_settings();
                let json = self.shared.latest_json.lock().unwrap().clone();
                if !json.is_empty() {
                    self.eval_dock(&format!("window.pomar && window.pomar.update({json})"));
                }
            }
            Some("layout") => {
                if let Some(length) = value.get("length").and_then(|v| v.as_f64())
                    && length.is_finite()
                    && length > 0.0
                {
                    let icon = value.get("icon_size").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let icon = if icon.is_finite() { icon.clamp(0.0, 256.0) } else { 0.0 };
                    if (length - self.layout_length).abs() > 0.5 || (icon - self.layout_icon).abs() > 0.5 {
                        self.layout_length = length;
                        self.layout_icon = icon;
                        self.relayout_dock();
                    }
                }
            }
            Some("extent") => {
                let before = value.get("before").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let after = value.get("after").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let rise = value.get("rise").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if before.is_finite() && after.is_finite() && rise.is_finite() {
                    let scale = self.scale();
                    self.dock.set_extent(
                        before.clamp(0.0, 200.0),
                        after.clamp(0.0, 200.0),
                        rise.clamp(0.0, 200.0),
                        scale,
                    );
                }
            }
            Some("reorder") => {
                let order: Vec<String> = value
                    .get("order")
                    .and_then(|v| v.as_array())
                    .map(|list| list.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let order = apps::sanitize_order(order);
                if !order.is_empty() && order != self.config.pinned_order {
                    self.config.pinned_order = order;
                    if let Err(e) = config::save_sections(&self.config_path, &self.config) {
                        log::write(&format!("could not save dock order: {e}"));
                    }
                    self.shared.reload.store(true, Ordering::Relaxed);
                }
            }
            Some("reorder_open") => {
                let order: Vec<String> = value
                    .get("order")
                    .and_then(|v| v.as_array())
                    .map(|list| list.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let changed = open_order::apply_request(&mut self.shared.open_order.lock().unwrap(), order);
                if changed {
                    self.shared.reload.store(true, Ordering::Relaxed);
                }
            }
            Some("label") => {
                let scale = self.scale();
                let field = |name: &str| value.get(name).and_then(|v| v.as_f64()).filter(|v| v.is_finite());
                let visible = value.get("visible").and_then(|v| v.as_bool()).unwrap_or(false);
                let label = match (visible, field("left"), field("top"), field("width"), field("height")) {
                    (true, Some(left), Some(top), Some(width), Some(height)) if width > 0.0 && height > 0.0 => {
                        Some(dock::LabelBox { left, top, width: width.min(600.0), height: height.min(120.0) })
                    }
                    _ => None,
                };
                self.dock.set_label(label, scale);
            }
            Some("activate") => {
                let id = value.get("id").and_then(|v| v.as_str()).map(String::from);
                let target = id.and_then(|id| self.shared.targets.lock().unwrap().get(&id).cloned());
                if let Some(target) = target {
                    if apps::is_pomar_item(&target.launch_path) {
                        let _ = self.proxy.send_event(UserEvent::Tray(TrayAction::Settings));
                        return;
                    }
                    match target.hwnd {
                        Some(hwnd) if launch::window_alive(hwnd) => launch::activate(hwnd),
                        _ => launch::open(&target.launch_target(), target.args.as_deref()),
                    }
                }
            }
            Some("resize") => {
                let size = value.get("icon_size").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let length = value.get("length").and_then(|v| v.as_f64()).filter(|v| v.is_finite() && *v > 0.0);
                if let Some(length) = length {
                    let fit = value.get("fit_icon").and_then(|v| v.as_f64()).filter(|v| v.is_finite()).unwrap_or(0.0);
                    self.layout_length = length;
                    self.layout_icon = fit.clamp(0.0, 256.0);
                }
                if config::apply_setting(&mut self.config, "dock.icon_size", &serde_json::json!(size)) {
                    self.relayout_all();
                    self.schedule_save();
                }
            }
            Some("unpin") => {
                if let Some(id) = value.get("id").and_then(|v| v.as_str()) {
                    self.change_pin(id, false);
                }
            }
            Some("contextmenu") => {
                let grip = value.get("grip").and_then(|v| v.as_bool()) == Some(true);
                let kind = if grip {
                    menu::MenuKind::Dock
                } else {
                    let id = value.get("id").and_then(|v| v.as_str()).map(String::from);
                    let known = id.filter(|id| self.shared.targets.lock().unwrap().contains_key(id));
                    menu::MenuKind::Item(known)
                };
                let _ = self.proxy.send_event(UserEvent::OpenMenu(kind, cursor_position()));
            }
            _ => {}
        }
    }

    fn open_menu(&mut self, kind: menu::MenuKind, anchor: (i32, i32), target: &EventLoopWindowTarget<UserEvent>) {
        let items = match &kind {
            menu::MenuKind::Item(id) => {
                let known = id.as_ref().and_then(|id| self.shared.targets.lock().unwrap().get(id).cloned());
                let pinnable = known.as_ref().filter(|found| !apps::is_pomar_item(&found.launch_path));
                menu::item_menu(
                    id.is_some(),
                    pinnable.map(|found| found.pinned),
                    menu::resolve_language(&self.config.language),
                )
            }
            menu::MenuKind::Dock => menu::dock_menu(&menu::DockMenuState {
                auto_hide: self.config.dock.auto_hide,
                magnification: self.config.dock.magnify,
                position: self.config.dock.position.clone(),
            }),
            menu::MenuKind::Tray => {
                menu::tray_menu(tray::DOCK_VISIBLE.load(Ordering::Relaxed), autostart::is_enabled())
            }
        };
        if self.menu.is_none() {
            self.menu = MenuWindow::create(target, &mut self.web_context, self.proxy.clone(), &self.config.glass);
        }
        self.hold_dock_label(true);
        let scale = self.scale();
        let glass = self.config.glass.clone();
        if let Some(window) = self.menu.as_mut() {
            window.open(kind, &items, anchor, scale, &glass);
        }
    }

    fn handle_menu_ipc(
        &mut self,
        value: serde_json::Value,
        target: &EventLoopWindowTarget<UserEvent>,
        control_flow: &mut ControlFlow,
    ) {
        match value.get("type").and_then(|v| v.as_str()) {
            Some("ready") => {
                if let Some(window) = self.menu.as_mut() {
                    window.mark_ready();
                }
            }
            Some("size") => {
                let width = value.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let height = value.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if width > 0.0 && height > 0.0 {
                    let dark = self.menu_dark;
                    if let Some(window) = self.menu.as_mut() {
                        window.place(width.min(600.0), height.min(900.0));
                        let _ = window
                            .webview
                            .evaluate_script(&format!("window.pomar && window.pomar.setMode('{}')", mode_name(dark)));
                    }
                }
            }
            Some("dismiss") => {
                if let Some(window) = self.menu.as_mut() {
                    window.close();
                }
                self.hold_dock_label(false);
            }
            Some("pick") => {
                let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let kind = self.menu.as_mut().and_then(|window| window.close());
                self.hold_dock_label(false);
                if let (Some(choice), Some(kind)) = (menu::choice_for_id(&id), kind) {
                    self.run_menu_choice(choice, kind, target, control_flow);
                }
            }
            _ => {}
        }
    }

    fn pin_dropped(&mut self, paths: &[std::path::PathBuf]) {
        let mut pins = match config::load_pins(&self.config_path) {
            Ok(pins) => pins,
            Err(e) => {
                log::write(&format!("could not pin the dropped items: {e}"));
                return;
            }
        };
        let mut added = false;
        for path in paths.iter().take(16) {
            if let Some(entry) = apps::entry_from_dropped(path) {
                added |= pins::pin(&mut pins, entry) == pins::PinOutcome::Added;
            }
        }
        if !added {
            return;
        }
        if let Err(e) = config::save_pins(&self.config_path, &pins) {
            log::write(&format!("could not save pinned apps: {e}"));
            return;
        }
        self.config.apps = pins.apps;
        self.config.pinned_order = pins.order;
        self.config.unpinned = pins.unpinned;
        self.shared.reload.store(true, Ordering::Relaxed);
    }

    fn change_pin(&mut self, id: &str, pin: bool) {
        let target = self.shared.targets.lock().unwrap().get(id).cloned();
        let Some(target) = target else { return };
        if apps::is_pomar_item(&target.launch_path) {
            return;
        }
        let mut pins = match config::load_pins(&self.config_path) {
            Ok(pins) => pins,
            Err(e) => {
                log::write(&format!("could not change the pinned apps: {e}"));
                return;
            }
        };
        let changed = if pin {
            let entry = config::AppEntry {
                name: Some(target.name.clone()),
                path: target.launch_path.clone(),
                args: target.args.clone(),
                aumid: target.aumid.clone(),
            };
            pins::pin(&mut pins, entry) == pins::PinOutcome::Added
        } else {
            pins::unpin(&mut pins, id);
            true
        };
        if !changed {
            return;
        }
        if let Err(e) = config::save_pins(&self.config_path, &pins) {
            log::write(&format!("could not save pinned apps: {e}"));
            return;
        }
        self.config.apps = pins.apps;
        self.config.pinned_order = pins.order;
        self.config.unpinned = pins.unpinned;
        self.shared.reload.store(true, Ordering::Relaxed);
    }

    fn run_menu_choice(
        &mut self,
        choice: menu::MenuChoice,
        kind: menu::MenuKind,
        target: &EventLoopWindowTarget<UserEvent>,
        control_flow: &mut ControlFlow,
    ) {
        let applied = match choice {
            menu::MenuChoice::Open => {
                if let menu::MenuKind::Item(Some(id)) = &kind {
                    let found = self.shared.targets.lock().unwrap().get(id).cloned();
                    if let Some(found) = found {
                        if apps::is_pomar_item(&found.launch_path) {
                            self.open_settings(target);
                        } else {
                            launch::open(&found.launch_target(), found.args.as_deref());
                        }
                    }
                }
                false
            }
            menu::MenuChoice::Pin | menu::MenuChoice::Unpin => {
                if let menu::MenuKind::Item(Some(id)) = &kind {
                    self.change_pin(id, matches!(choice, menu::MenuChoice::Pin));
                }
                false
            }
            menu::MenuChoice::Reload => {
                self.shared.reload.store(true, Ordering::Relaxed);
                false
            }
            menu::MenuChoice::OpenConfigFolder => {
                launch::open_folder(&self.config_dir);
                false
            }
            menu::MenuChoice::Quit => {
                self.quit(control_flow);
                false
            }
            menu::MenuChoice::Settings => {
                self.open_settings(target);
                false
            }
            menu::MenuChoice::ToggleDock => {
                self.handle_tray(TrayAction::ToggleDock, target);
                false
            }
            menu::MenuChoice::ToggleAutostart => {
                self.handle_tray(TrayAction::ToggleAutostart, target);
                false
            }
            menu::MenuChoice::ToggleAutoHide => {
                let next = !self.config.dock.auto_hide;
                config::apply_setting(&mut self.config, "dock.auto_hide", &serde_json::json!(next))
            }
            menu::MenuChoice::ToggleMagnification => {
                let next = !self.config.dock.magnify;
                config::apply_setting(&mut self.config, "dock.magnify", &serde_json::json!(next))
            }
            menu::MenuChoice::Position(position) => {
                config::apply_setting(&mut self.config, "dock.position", &serde_json::json!(position))
            }
        };
        if applied {
            self.relayout_all();
            self.schedule_save();
        }
    }

    fn handle_bar_ipc(&mut self, value: serde_json::Value) {
        match value.get("type").and_then(|v| v.as_str()) {
            Some("ready") => {
                if !self.system_json.is_empty() {
                    let _ = self
                        .bar_webview
                        .evaluate_script(&format!("window.pomar && window.pomar.system({})", self.system_json));
                }
                let _ = self
                    .bar_webview
                    .evaluate_script(&format!("window.pomar && window.pomar.setMode('{}')", mode_name(self.bar_dark)));
                let _ = self.bar_webview.evaluate_script(&format!(
                    "window.pomar && window.pomar.config({})",
                    serde_json::json!({ "battery_percent": self.config.bar.show_battery_percent })
                ));
            }
            Some("launcher") => self.toggle_launcher(),
            Some("open") => {
                let view = value.get("view").and_then(|v| v.as_str()).unwrap_or("cc").to_string();
                let right = value.get("align").and_then(|v| v.as_str()) != Some("left");
                let x = value.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if self.popover.visible && self.popover.view == view {
                    self.popover.pending = None;
                    self.close_popover();
                } else {
                    self.popover.anchor = (x, right);
                    self.popover.view = view.clone();
                    self.popover.pending = Some(Pending { view: view.clone(), align_right: right, x });
                    let _ = self.popover.webview.evaluate_script(&format!(
                        "window.pomar && window.pomar.setMode('{}')",
                        mode_name(self.popover_dark)
                    ));
                    let system =
                        if self.system_json.is_empty() { "null".to_string() } else { self.system_json.clone() };
                    let _ = self.popover.webview.evaluate_script(&format!(
                        "window.pomar && window.pomar.open({}, {system})",
                        eval_json_arg(&view)
                    ));
                    let _ = self
                        .bar_webview
                        .evaluate_script(&format!("window.pomar && window.pomar.setPopover({})", eval_json_arg(&view)));
                    self.system_handle.send(system::Action::Refresh);
                }
            }
            _ => {}
        }
    }

    fn handle_popover_ipc(&mut self, value: serde_json::Value, control_flow: &mut ControlFlow) {
        match value.get("type").and_then(|v| v.as_str()) {
            Some("size") => {
                let width = value.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let height = value.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if width > 0.0 && height > 0.0 && (self.popover.pending.is_some() || self.popover.visible) {
                    let (bar_bottom, origin_x) = if self.bar_enabled {
                        let shelf = self.bar.geometry.lock().unwrap().shelf;
                        (shelf.bottom, shelf.left)
                    } else {
                        (placement::primary_monitor().full.top, 0)
                    };
                    let scale = self.scale();
                    self.popover.place(width, height, scale, bar_bottom, origin_x, &self.config.glass);
                    if !self.popover.visible {
                        self.popover.show(self.proxy.clone());
                        self.bar.hold.store(true, Ordering::Relaxed);
                        let _ = self.popover.webview.evaluate_script("window.pomar && window.pomar.shown()");
                    }
                    self.popover.pending = None;
                }
            }
            Some("action") => {
                if let Some(action) = system::parse_action(&value) {
                    self.system_handle.send(action);
                }
            }
            Some("settings") => {
                let page = value.get("page").and_then(|v| v.as_str()).unwrap_or("home");
                if let Some(uri) = system::settings_uri(page) {
                    launch::open(uri, None);
                }
                self.close_popover();
            }
            Some("close") => self.close_popover(),
            Some("command") => {
                let command = value.get("command").and_then(|v| v.as_str()).unwrap_or("");
                let foreground = self.foreground;
                let window_command = |c| {
                    if let Some(hwnd) = foreground {
                        self.system_handle.send(system::Action::Window(hwnd, c));
                    }
                };
                match command {
                    "window_minimize" => window_command(system::focus::WindowCommand::Minimize),
                    "window_maximize" => window_command(system::focus::WindowCommand::Maximize),
                    "window_restore" => window_command(system::focus::WindowCommand::Restore),
                    "window_close" => window_command(system::focus::WindowCommand::Close),
                    "reload" => self.shared.reload.store(true, Ordering::Relaxed),
                    "config_folder" => launch::open_folder(&self.config_dir),
                    "toggle_dock" => {
                        let _ = self.proxy.send_event(UserEvent::Tray(TrayAction::ToggleDock));
                    }
                    "pomar_settings" => {
                        let _ = self.proxy.send_event(UserEvent::Tray(TrayAction::Settings));
                    }
                    "about" => launch::open(REPO_URL, None),
                    "quit" => self.quit(control_flow),
                    _ => {}
                }
                self.close_popover();
            }
            _ => {}
        }
    }

    fn handle_settings_ipc(&mut self, value: serde_json::Value) {
        match value.get("type").and_then(|v| v.as_str()) {
            Some("ready") => {
                let payload = self.settings_payload();
                let dark = self.settings_dark;
                if let Some(settings) = self.settings.as_ref() {
                    let _ = settings
                        .webview
                        .evaluate_script(&format!("window.pomar && window.pomar.setMode('{}')", mode_name(dark)));
                    let _ = settings.webview.evaluate_script(&format!("window.pomar && window.pomar.load({payload})"));
                    if settings.visible {
                        let _ = settings.webview.evaluate_script("window.pomar && window.pomar.shown()");
                    }
                }
            }
            Some("set") => {
                let key = value.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let new_value = value.get("value").cloned().unwrap_or(serde_json::Value::Null);
                if config::apply_setting(&mut self.config, key, &new_value) {
                    self.apply_desktop_settings();
                    self.apply_launcher_settings();
                    self.apply_taskbar_setting();
                    self.relayout_all();
                    self.schedule_save();
                }
            }
            Some("action") => match value.get("name").and_then(|v| v.as_str()) {
                Some("autostart") => {
                    let wanted = value.get("value").and_then(|v| v.as_bool()).unwrap_or(false);
                    autostart::set_enabled(wanted);
                }
                Some("minimize_animation") => {
                    let wanted = value.get("value").and_then(|v| v.as_bool()).unwrap_or(true);
                    system::animations::set_minimize(wanted);
                }
                Some("config_folder") => launch::open_folder(&self.config_dir),
                _ => {}
            },
            Some("close") => {
                if let Some(settings) = self.settings.as_mut() {
                    settings.hide();
                }
                delayed(&self.proxy, 260, || UserEvent::FinishSettingsHide);
            }
            Some("drag") => {
                if let Some(settings) = self.settings.as_ref() {
                    let _ = settings.window.drag_window();
                }
            }
            _ => {}
        }
    }

    fn handle(
        &mut self,
        event: Event<UserEvent>,
        target: &EventLoopWindowTarget<UserEvent>,
        control_flow: &mut ControlFlow,
    ) {
        match event {
            Event::UserEvent(UserEvent::Push(json)) => {
                self.eval_dock(&format!("window.pomar && window.pomar.update({json})"));
            }
            Event::UserEvent(UserEvent::GlassMode(surface, dark)) => {
                let script = format!("window.pomar && window.pomar.setMode('{}')", mode_name(dark));
                match surface {
                    Surface::Dock => self.eval_dock(&script),
                    Surface::Bar => {
                        self.bar_dark = dark;
                        let _ = self.bar_webview.evaluate_script(&script);
                    }
                    Surface::Popover => {
                        self.popover_dark = dark;
                        let _ = self.popover.webview.evaluate_script(&script);
                    }
                    Surface::Launcher => {
                        self.launcher_dark = dark;
                        if let Some(launcher) = self.launcher.as_ref() {
                            let _ = launcher.webview.evaluate_script(&script);
                        }
                    }
                    Surface::Menu => {
                        self.menu_dark = dark;
                        if let Some(window) = self.menu.as_ref() {
                            let _ = window.webview.evaluate_script(&script);
                        }
                    }
                    Surface::Settings => {
                        self.settings_dark = dark;
                        if let Some(settings) = self.settings.as_ref() {
                            let _ = settings.webview.evaluate_script(&script);
                        }
                    }
                }
            }
            Event::UserEvent(UserEvent::Settings(sections)) => self.on_settings_from_file(sections),
            Event::UserEvent(UserEvent::Tray(action)) => self.handle_tray(action, target),
            Event::UserEvent(UserEvent::Relayout) => self.relayout_all(),
            Event::UserEvent(UserEvent::Quit) => self.quit(control_flow),
            Event::UserEvent(UserEvent::DockDropHint(active)) => {
                self.eval_dock(&format!("window.pomar && window.pomar.dropHint({active})"));
            }
            Event::UserEvent(UserEvent::DockDrop(paths)) => self.pin_dropped(&paths),
            Event::UserEvent(UserEvent::ShellRestarted) => {
                if self.config.hide_windows_taskbar && !cli_has("--keep-taskbar") {
                    self.taskbar_hidden = taskbar::reapply_hide();
                }
                self.dock.release();
                self.bar.release();
                self.relayout_all();
                delayed(&self.proxy, 800, || UserEvent::Relayout);
            }
            Event::UserEvent(UserEvent::SaveConfig) => {
                self.save_pending = false;
                self.last_written = Some(self.sections());
                if let Err(e) = config::save_sections(&self.config_path, &self.config) {
                    log::write(&format!("could not save config: {e}"));
                }
            }
            Event::UserEvent(UserEvent::FinishSettingsHide) => {
                if let Some(settings) = self.settings.as_mut() {
                    settings.finish_hide();
                }
            }
            Event::UserEvent(UserEvent::System(json, hwnd)) => {
                self.foreground = hwnd.or(self.foreground);
                self.system_json = json;
                let script = format!("window.pomar && window.pomar.system({})", self.system_json);
                let _ = self.bar_webview.evaluate_script(&script);
                if self.popover.visible || self.popover.pending.is_some() {
                    let _ = self.popover.webview.evaluate_script(&script);
                }
            }
            Event::UserEvent(UserEvent::Lists(kind, json)) => {
                let script = format!("window.pomar && window.pomar.lists({}, {json})", eval_json_arg(&kind));
                let _ = self.popover.webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::HidePopover(generation)) => {
                if self.popover.finish_hide(generation) {
                    self.bar.hold.store(false, Ordering::Relaxed);
                    let _ = self.bar_webview.evaluate_script("window.pomar && window.pomar.setPopover('')");
                }
            }
            Event::UserEvent(UserEvent::DismissPopover) => {
                self.popover.pending = None;
                self.close_popover();
            }
            Event::UserEvent(UserEvent::Ipc(Surface::Dock, value)) => self.handle_dock_ipc(value),
            Event::UserEvent(UserEvent::Ipc(Surface::Bar, value)) => self.handle_bar_ipc(value),
            Event::UserEvent(UserEvent::Ipc(Surface::Popover, value)) => self.handle_popover_ipc(value, control_flow),
            Event::UserEvent(UserEvent::Ipc(Surface::Settings, value)) => self.handle_settings_ipc(value),
            Event::UserEvent(UserEvent::Ipc(Surface::Menu, value)) => self.handle_menu_ipc(value, target, control_flow),
            Event::UserEvent(UserEvent::OpenMenu(kind, anchor)) => self.open_menu(kind, anchor, target),
            Event::UserEvent(UserEvent::Ipc(Surface::Launcher, value)) => {
                self.handle_launcher_ipc(value, target, control_flow)
            }
            Event::UserEvent(UserEvent::LauncherToggle) => self.toggle_launcher(),
            Event::UserEvent(UserEvent::LauncherResults(payload)) => {
                if let Some(launcher) = self.launcher.as_ref().filter(|l| l.visible) {
                    let _ =
                        launcher.webview.evaluate_script(&format!("window.pomar && window.pomar.results({payload})"));
                }
            }
            Event::UserEvent(UserEvent::FinishLauncherHide(generation)) => {
                if let Some(launcher) = self.launcher.as_mut() {
                    launcher.finish_hide(generation);
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::Focused(false), .. } => {
                let blurred =
                    self.launcher.as_ref().is_some_and(|l| l.window.id() == window_id && l.blur_should_close());
                if blurred {
                    self.hide_launcher();
                }
            }
            Event::WindowEvent { event: WindowEvent::ScaleFactorChanged { .. }, .. } => {
                self.relayout_all();
                delayed(&self.proxy, 500, || UserEvent::Relayout);
                delayed(&self.proxy, 1500, || UserEvent::Relayout);
            }
            Event::WindowEvent { window_id, event: WindowEvent::Moved(position), .. } => {
                if let Some(settings) = self.settings.as_ref().filter(|s| s.window.id() == window_id) {
                    settings.follow(position);
                }
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => {
                let is_settings = self.settings.as_ref().is_some_and(|s| s.window.id() == window_id);
                if is_settings {
                    if let Some(settings) = self.settings.as_mut() {
                        settings.hide();
                    }
                    delayed(&self.proxy, 260, || UserEvent::FinishSettingsHide);
                } else {
                    self.quit(control_flow);
                }
            }
            _ => {}
        }
    }
}

fn main() {
    if cli_has("--key-helper") {
        hotkey::run_helper();
        return;
    }
    if cli_has("--capture-probe") {
        let seconds = cli_flag_value("--seconds").and_then(|v| v.parse().ok()).unwrap_or(2.0);
        match capture_probe::run(seconds) {
            Ok(report) => println!("{}", report.summary()),
            Err(e) => println!("capture probe failed: {e}"),
        }
        return;
    }
    if cli_has("--list-area") {
        println!("{:?}", desktop_icons::get_list_area());
        return;
    }
    if cli_has("--dump-icons") {
        println!("{}", serde_json::to_string_pretty(&desktop_icons::capture()).unwrap_or_default());
        return;
    }
    if let Some(path) = cli_flag_value("--restore-icons") {
        let saved = std::fs::read_to_string(path).ok().and_then(|t| desktop_icons::layout_from_text(&t));
        let moved = saved.map(|layout| desktop_icons::restore(&layout)).unwrap_or(0);
        println!("moved={moved}");
        return;
    }
    if cli_has("--restore-taskbar") {
        if !cli_has("--force") && instance_is_running() {
            println!("another Pomar is running and owns the taskbar state; close it or pass --force");
            return;
        }
        taskbar::finish();
        let moved = desktop_icons::restore_any();
        println!(
            "autohide={} tray_visible={} icons_restored={moved}",
            taskbar::autohide_enabled(),
            taskbar::tray_visible()
        );
        return;
    }
    if let Some(pid) = cli_flag_value("--taskbar-watchdog").and_then(|v| v.parse::<u32>().ok()) {
        taskbar::watchdog(pid);
        desktop_icons::restore_after_crash(pid);
        return;
    }
    if cli_has("--taskbar-state") {
        println!("autohide={} tray_visible={}", taskbar::autohide_enabled(), taskbar::tray_visible());
        return;
    }
    let cli_args: Vec<String> = std::env::args().skip(1).collect();
    match pomar_core::cli::flag_arg(&cli_args, "--resolve-theme") {
        pomar_core::cli::FlagArg::Absent => {}
        pomar_core::cli::FlagArg::MissingValue => {
            eprintln!("usage: pomar --resolve-theme <folder>");
            std::process::exit(2);
        }
        pomar_core::cli::FlagArg::Value(folder) => {
            match theme_resolve::report(std::path::Path::new(&folder)) {
                Ok(text) => println!("{text}"),
                Err(message) => {
                    eprintln!("{message}");
                    std::process::exit(1);
                }
            }
            return;
        }
    }
    match pomar_core::cli::flag_arg(&cli_args, "--import-theme") {
        pomar_core::cli::FlagArg::Absent => {}
        pomar_core::cli::FlagArg::MissingValue => {
            eprintln!("usage: pomar --import-theme <folder> [--dry-run]");
            std::process::exit(2);
        }
        pomar_core::cli::FlagArg::Value(folder) => {
            let config_path = config::config_path(cli_flag_value("--config"));
            match theme_resolve::import(std::path::Path::new(&folder), &config_path, cli_has("--dry-run")) {
                Ok(text) => println!("{text}"),
                Err(message) => {
                    eprintln!("{message}");
                    std::process::exit(1);
                }
            }
            return;
        }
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
    let (initial, config_problem) = config::load_or_recover(&config_path);
    if let Some(problem) = config_problem {
        log::write(&format!("invalid config: {problem}"));
        warn_invalid_config(&config_path);
    }
    taskbar::install_panic_restore();
    taskbar::restore_if_stuck();
    let hide_taskbar = initial.hide_windows_taskbar && !cli_has("--keep-taskbar");
    let icons_enabled = Arc::new(std::sync::atomic::AtomicBool::new(initial.desktop.preserve_icons));
    if initial.desktop.preserve_icons && !desktop_icons::begin() {
        icons_enabled.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    desktop_icons::start_keeper(icons_enabled.clone());
    let hide_taskbar = hide_taskbar && taskbar::hide();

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
    exit_request::listen(proxy.clone());
    watch_scale(proxy.clone());
    watch_shell(proxy.clone());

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
        Shape { radius: 22.0, pad: DOCK_GLASS_PAD as i32, tint_strength: 0.55, veil: false },
        glass_proxy(Surface::Dock),
    )
    .expect("glass window");
    let label_glass = GlassWindow::create(
        "dock-label",
        initial.glass.clone(),
        Shape { radius: 11.0, pad: 14, tint_strength: 0.7, veil: false },
        |_dark: bool| {},
    )
    .expect("label glass");
    let dock = Dock::new(shelf, label_glass, face_handle);

    let bar_window = ui::make_face(&event_loop, "Pomar Bar");
    let bar_webview = ui::make_webview(&mut web_context, &bar_window, Surface::Bar, "bar.html", proxy.clone());
    let bar_glass = GlassWindow::create(
        "bar",
        initial.glass.clone(),
        Shape { radius: 0.0, pad: BAR_PAD as i32, tint_strength: 1.0, veil: true },
        glass_proxy(Surface::Bar),
    )
    .expect("bar glass");
    let bar = Bar::new(bar_glass, bar_window.hwnd());

    let popover_window = ui::make_face(&event_loop, "Pomar Panel");
    let popover_webview =
        ui::make_webview(&mut web_context, &popover_window, Surface::Popover, "popover.html", proxy.clone());
    let popover_glass = GlassWindow::create(
        "popover",
        initial.glass.clone(),
        Shape { radius: 26.0, pad: POPOVER_PAD as i32, tint_strength: 1.0, veil: false },
        glass_proxy(Surface::Popover),
    )
    .expect("popover glass");
    let popover = Popover::new(popover_window, popover_webview, popover_glass);

    let launcher = LauncherWindow::create(&event_loop, &mut web_context, proxy.clone(), &initial.glass);
    let engine = Engine::spawn(proxy.clone(), &initial.launcher);
    let hotkeys = Hotkeys::spawn(proxy.clone(), &initial.launcher);

    let system_handle = system::spawn(proxy.clone());
    let shared = Arc::new(Shared::default());
    state::spawn(config_path.clone(), proxy.clone(), shared.clone());
    tray::spawn(proxy.clone());

    let config_dir = config_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();

    let mut app = App {
        proxy: proxy.clone(),
        config_path,
        config_dir,
        config: initial,
        shared,
        system_handle,
        web_context,
        _dock_window: dock_window,
        dock_webview,
        dock,
        _bar_window: bar_window,
        bar_webview,
        bar,
        bar_enabled,
        popover,
        settings: None,
        launcher,
        engine,
        hotkeys,
        launcher_dark: true,
        launcher_hidden_at: None,
        layout_length: 0.0,
        layout_icon: 0.0,
        system_json: String::new(),
        foreground: None,
        bar_dark: true,
        popover_dark: true,
        settings_dark: true,
        save_pending: false,
        last_written: None,
        taskbar_hidden: hide_taskbar,
        icons_enabled,
        menu: None,
        menu_dark: true,
    };
    if app.bar_enabled {
        app.relayout_bar();
    }
    taskbar::reclaim_hidden_tray_area();
    if cli_has("--open-settings") {
        let _ = proxy.send_event(UserEvent::Tray(TrayAction::Settings));
    }

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        app.handle(event, target, control_flow);
    });
}
