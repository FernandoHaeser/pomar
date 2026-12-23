use crate::apps::{PinnedApp, resolve_pinned, window_matches};
use crate::config::{self, BarSettings, Config, DesktopSettings, DockSettings, GlassSettings, LauncherSettings};
use crate::icons::icon_data_uri;
use crate::running;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tao::event_loop::EventLoopProxy;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Dock,
    Bar,
    Popover,
    Settings,
    Launcher,
    Menu,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sections {
    pub dock: DockSettings,
    pub glass: GlassSettings,
    pub bar: BarSettings,
    pub launcher: LauncherSettings,
    pub desktop: DesktopSettings,
    pub hide_windows_taskbar: bool,
    pub show_running_unpinned: bool,
}

impl Sections {
    pub fn of(config: &Config) -> Sections {
        Sections {
            dock: config.dock.clone(),
            glass: config.glass.clone(),
            bar: config.bar.clone(),
            launcher: config.launcher.clone(),
            desktop: config.desktop.clone(),
            hide_windows_taskbar: config.hide_windows_taskbar,
            show_running_unpinned: config.show_running_unpinned,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrayAction {
    Settings,
    ToggleDock,
    ToggleAutostart,
}

pub enum UserEvent {
    Push(String),
    Settings(Sections),
    Tray(TrayAction),
    Relayout,
    Quit,
    ShellRestarted,
    DockDropHint(bool),
    DockDrop(Vec<PathBuf>),
    SaveConfig,
    FinishSettingsHide,
    GlassMode(Surface, bool),
    Ipc(Surface, serde_json::Value),
    System(String, Option<isize>),
    Lists(String, String),
    HidePopover(u32),
    DismissPopover,
    LauncherToggle,
    LauncherResults(String),
    FinishLauncherHide(u32),
    OpenMenu(crate::menu::MenuKind, (i32, i32)),
}

#[derive(Clone, Debug)]
pub struct Target {
    pub launch_path: String,
    pub args: Option<String>,
    pub hwnd: Option<isize>,
    pub name: String,
    pub aumid: Option<String>,
    pub pinned: bool,
}

impl Target {
    pub fn launch_target(&self) -> String {
        match &self.aumid {
            Some(aumid) => crate::pins::app_folder_path(aumid),
            None => self.launch_path.clone(),
        }
    }
}

#[derive(Default)]
pub struct Shared {
    pub targets: Mutex<HashMap<String, Target>>,
    pub latest_json: Mutex<String>,
    pub reload: AtomicBool,
    pub open_order: Mutex<Vec<String>>,
}

#[derive(Serialize, PartialEq, Clone)]
struct ItemView {
    id: String,
    name: String,
    icon: Option<String>,
    running: bool,
    pinned: bool,
}

#[derive(Serialize)]
pub struct SettingsView {
    pub icon_size: u32,
    pub max_scale: f32,
    pub magnify_radius: f32,
    pub shelf_height: u32,
    pub headroom: u32,
    pub side_margin: u32,
    pub max_length: f64,
    pub magnify: bool,
    pub show_indicators: bool,
    pub launch_animation: bool,
    pub position: String,
    pub language: String,
}

#[derive(Serialize)]
struct Payload<'a> {
    items: &'a [ItemView],
}

pub fn spawn(config_path: PathBuf, proxy: EventLoopProxy<UserEvent>, shared: Arc<Shared>) {
    std::thread::spawn(move || run(config_path, proxy, shared));
}

fn modified(path: &PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn run(config_path: PathBuf, proxy: EventLoopProxy<UserEvent>, shared: Arc<Shared>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let own_pid = std::process::id();
    let mut config = config::load_or_recover(&config_path).0;
    let mut pinned = resolve_pinned(&config);
    let mut config_time = modified(&config_path);
    let mut icon_cache: HashMap<String, Option<String>> = HashMap::new();
    let mut last_settings: Option<Sections> = None;
    let mut last_json = String::new();
    *shared.open_order.lock().unwrap() = crate::apps::sanitize_order(config.open_order.clone());
    let mut persisted_order = config.open_order.clone();
    let mut failed_save: Option<(Vec<String>, std::time::Instant)> = None;

    loop {
        let changed = modified(&config_path) != config_time;
        if changed || shared.reload.swap(false, Ordering::Relaxed) {
            config_time = modified(&config_path);
            match config::load(&config_path) {
                Ok(new_config) => {
                    config = new_config;
                    pinned = resolve_pinned(&config);
                }
                Err(e) => crate::log::write(&e),
            }
        }

        let current_settings = Sections::of(&config);
        if last_settings.as_ref() != Some(&current_settings) {
            last_settings = Some(current_settings.clone());
            let _ = proxy.send_event(UserEvent::Settings(current_settings));
        }

        let windows = running::list(own_pid);
        let present = open_keys(&config, &pinned, &windows);
        let order = {
            let mut guard = shared.open_order.lock().unwrap();
            crate::open_order::reconcile(&mut guard, &present);
            guard.clone()
        };
        if order != persisted_order && should_retry_save(&order, &failed_save, std::time::Instant::now()) {
            match config::save_open_order(&config_path, &order) {
                Ok(()) => {
                    persisted_order = order.clone();
                    failed_save = None;
                    config_time = modified(&config_path);
                }
                Err(e) => {
                    crate::log::write(&format!("could not save open apps order: {e}"));
                    failed_save = Some((order.clone(), std::time::Instant::now()));
                }
            }
        }
        let (items, targets) = build_items(&config, &pinned, &windows, &mut icon_cache, &order);
        *shared.targets.lock().unwrap() = targets;

        let payload = Payload { items: &items };
        let json = serde_json::to_string(&payload).unwrap_or_default();
        if json != last_json {
            last_json = json.clone();
            *shared.latest_json.lock().unwrap() = json.clone();
            if proxy.send_event(UserEvent::Push(json)).is_err() {
                return;
            }
        }
        let waited = std::time::Instant::now();
        while waited.elapsed() < Duration::from_millis(700) && !shared.reload.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

pub fn settings_view(dock: &DockSettings, max_length: f64, language: &str) -> SettingsView {
    SettingsView {
        language: language.to_string(),
        position: dock.position.clone(),
        icon_size: dock.icon_size,
        max_scale: if dock.magnify { dock.max_scale } else { 1.0 },
        magnify_radius: dock.magnify_radius,
        shelf_height: dock.shelf_height(),
        headroom: dock.headroom(),
        side_margin: dock.side_margin(),
        max_length,
        magnify: dock.magnify,
        show_indicators: dock.show_indicators,
        launch_animation: dock.launch_animation,
    }
}

fn cached_icon(cache: &mut HashMap<String, Option<String>>, path: &str) -> Option<String> {
    if let Some(hit) = cache.get(path) {
        return hit.clone();
    }
    let icon = crate::builtin_icons::builtin_icon(path).or_else(|| icon_data_uri(path));
    cache.insert(path.to_string(), icon.clone());
    icon
}

fn item_icon(cache: &mut HashMap<String, Option<String>>, aumid: Option<&str>, path: &str) -> Option<String> {
    aumid.and_then(|id| cached_icon(cache, &crate::pins::app_folder_path(id))).or_else(|| cached_icon(cache, path))
}

fn build_items(
    config: &Config,
    pinned: &[PinnedApp],
    windows: &[running::RunningWindow],
    icon_cache: &mut HashMap<String, Option<String>>,
    order: &[String],
) -> (Vec<ItemView>, HashMap<String, Target>) {
    let mut items = Vec::new();
    let mut targets = HashMap::new();

    for app in pinned {
        let window = windows.iter().find(|w| window_matches(app, w.aumid.as_deref(), &w.exe_key));
        items.push(ItemView {
            id: app.exe_key.clone(),
            name: app.name.clone(),
            icon: item_icon(icon_cache, app.aumid.as_deref(), &app.launch_path),
            running: window.is_some(),
            pinned: true,
        });
        targets.insert(
            app.exe_key.clone(),
            Target {
                launch_path: app.launch_path.clone(),
                args: app.args.clone(),
                hwnd: window.map(|w| w.hwnd),
                name: app.name.clone(),
                aumid: app.aumid.clone(),
                pinned: true,
            },
        );
    }

    if config.show_running_unpinned {
        let unpinned = unpinned_windows(pinned, windows);
        for key in order.iter() {
            let Some(window) = unpinned.iter().find(|u| &u.exe_key == key) else {
                continue;
            };
            items.push(ItemView {
                id: window.exe_key.clone(),
                name: unpinned_name(window),
                icon: item_icon(icon_cache, window.aumid.as_deref(), &window.exe_path),
                running: true,
                pinned: false,
            });
            targets.insert(
                window.exe_key.clone(),
                Target {
                    launch_path: window.exe_path.clone(),
                    args: None,
                    hwnd: Some(window.hwnd),
                    name: unpinned_name(window),
                    aumid: window.aumid.clone(),
                    pinned: false,
                },
            );
        }
    }
    (items, targets)
}

fn unpinned_windows<'a>(
    pinned: &[PinnedApp],
    windows: &'a [running::RunningWindow],
) -> Vec<&'a running::RunningWindow> {
    let mut unpinned: Vec<&running::RunningWindow> = Vec::new();
    for window in windows {
        let is_pinned = pinned.iter().any(|p| window_matches(p, window.aumid.as_deref(), &window.exe_key));
        let seen = unpinned.iter().any(|u| u.exe_key == window.exe_key);
        if !is_pinned && !seen {
            unpinned.push(window);
        }
    }
    unpinned
}

fn open_keys(config: &Config, pinned: &[PinnedApp], windows: &[running::RunningWindow]) -> Vec<String> {
    if !config.show_running_unpinned {
        return Vec::new();
    }
    unpinned_windows(pinned, windows).iter().map(|w| w.exe_key.clone()).collect()
}

fn unpinned_name(window: &running::RunningWindow) -> String {
    if window.exe_key.starts_with(crate::pins::AUMID_PREFIX) && !window.title.is_empty() {
        return window.title.clone();
    }
    display_name(&window.exe_path)
}

fn display_name(exe_path: &str) -> String {
    let stem = std::path::Path::new(exe_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "App".into());
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => stem,
    }
}
const SAVE_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(30);

fn should_retry_save(
    order: &[String],
    failed: &Option<(Vec<String>, std::time::Instant)>,
    now: std::time::Instant,
) -> bool {
    match failed {
        Some((previous, at)) if previous.as_slice() == order => now.duration_since(*at) >= SAVE_RETRY_AFTER,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_order_save_is_not_retried_every_cycle() {
        let now = std::time::Instant::now();
        let order = vec!["a".to_string()];
        assert!(should_retry_save(&order, &None, now));
        let failed = Some((order.clone(), now));
        assert!(!should_retry_save(&order, &failed, now + std::time::Duration::from_secs(1)));
        assert!(should_retry_save(&order, &failed, now + SAVE_RETRY_AFTER));
        assert!(should_retry_save(&["b".to_string()], &failed, now));
    }
}
