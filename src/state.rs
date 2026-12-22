use crate::apps::{PinnedApp, resolve_pinned, same_app};
use crate::config::{self, BarSettings, Config, DockSettings, GlassSettings};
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
}

pub enum UserEvent {
    Push(String),
    Settings(DockSettings, GlassSettings, BarSettings),
    GlassMode(Surface, bool),
    Ipc(Surface, serde_json::Value),
    System(String, Option<isize>),
    Lists(String, String),
    HidePopover(u32),
    DismissPopover,
}

#[derive(Clone, Debug)]
pub struct Target {
    pub launch_path: String,
    pub args: Option<String>,
    pub hwnd: Option<isize>,
}

#[derive(Default)]
pub struct Shared {
    pub targets: Mutex<HashMap<String, Target>>,
    pub latest_json: Mutex<String>,
    pub reload: AtomicBool,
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
struct SettingsView {
    icon_size: u32,
    max_scale: f32,
    magnify_radius: f32,
    shelf_height: u32,
    headroom: u32,
    side_margin: u32,
}

#[derive(Serialize)]
struct Payload<'a> {
    settings: SettingsView,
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
    let mut config = config::load(&config_path).unwrap_or_else(|e| {
        crate::log::write(&e);
        Config::default()
    });
    let mut pinned = resolve_pinned(&config);
    let mut config_time = modified(&config_path);
    let mut icon_cache: HashMap<String, Option<String>> = HashMap::new();
    let mut last_settings: Option<(DockSettings, GlassSettings, BarSettings)> = None;
    let mut last_json = String::new();
    let mut order: Vec<String> = Vec::new();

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

        let current_settings = (config.dock.clone(), config.glass.clone(), config.bar.clone());
        if last_settings.as_ref() != Some(&current_settings) {
            last_settings = Some(current_settings);
            let _ = proxy.send_event(UserEvent::Settings(config.dock.clone(), config.glass.clone(), config.bar.clone()));
        }

        let windows = running::list(own_pid);
        let (items, targets) = build_items(&config, &pinned, &windows, &mut icon_cache, &mut order);
        *shared.targets.lock().unwrap() = targets;

        let payload = Payload { settings: settings_view(&config.dock), items: &items };
        let json = serde_json::to_string(&payload).unwrap_or_default();
        if json != last_json {
            last_json = json.clone();
            *shared.latest_json.lock().unwrap() = json.clone();
            if proxy.send_event(UserEvent::Push(json)).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}

fn settings_view(dock: &DockSettings) -> SettingsView {
    SettingsView {
        icon_size: dock.icon_size,
        max_scale: dock.max_scale,
        magnify_radius: dock.magnify_radius,
        shelf_height: dock.shelf_height(),
        headroom: dock.headroom(),
        side_margin: dock.side_margin(),
    }
}

fn cached_icon(cache: &mut HashMap<String, Option<String>>, path: &str) -> Option<String> {
    if let Some(hit) = cache.get(path) {
        return hit.clone();
    }
    let icon = icon_data_uri(path);
    cache.insert(path.to_string(), icon.clone());
    icon
}

fn build_items(
    config: &Config,
    pinned: &[PinnedApp],
    windows: &[running::RunningWindow],
    icon_cache: &mut HashMap<String, Option<String>>,
    order: &mut Vec<String>,
) -> (Vec<ItemView>, HashMap<String, Target>) {
    let mut items = Vec::new();
    let mut targets = HashMap::new();

    for app in pinned {
        let window = windows.iter().find(|w| same_app(&app.exe_key, &w.exe_key));
        items.push(ItemView {
            id: app.exe_key.clone(),
            name: app.name.clone(),
            icon: cached_icon(icon_cache, &app.launch_path),
            running: window.is_some(),
            pinned: true,
        });
        targets.insert(
            app.exe_key.clone(),
            Target {
                launch_path: app.launch_path.clone(),
                args: app.args.clone(),
                hwnd: window.map(|w| w.hwnd),
            },
        );
    }

    if config.show_running_unpinned {
        let mut unpinned: Vec<&running::RunningWindow> = Vec::new();
        for window in windows {
            let is_pinned = pinned.iter().any(|p| same_app(&p.exe_key, &window.exe_key));
            let seen = unpinned.iter().any(|u| u.exe_key == window.exe_key);
            if !is_pinned && !seen {
                unpinned.push(window);
            }
        }
        order.retain(|key| unpinned.iter().any(|u| &u.exe_key == key));
        for window in &unpinned {
            if !order.contains(&window.exe_key) {
                order.push(window.exe_key.clone());
            }
        }
        for key in order.iter() {
            let Some(window) = unpinned.iter().find(|u| &u.exe_key == key) else {
                continue;
            };
            items.push(ItemView {
                id: window.exe_key.clone(),
                name: display_name(&window.exe_path),
                icon: cached_icon(icon_cache, &window.exe_path),
                running: true,
                pinned: false,
            });
            targets.insert(
                window.exe_key.clone(),
                Target {
                    launch_path: window.exe_path.clone(),
                    args: None,
                    hwnd: Some(window.hwnd),
                },
            );
        }
    }
    (items, targets)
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
