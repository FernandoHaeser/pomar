use crate::apps::{PinnedApp, resolve_pinned, window_matches};
use crate::config::{self, BarSettings, Config, DesktopSettings, DockSettings, GlassSettings, LauncherSettings};
use crate::icon_source::{self, OverrideError, ResolvedOverride};
use crate::icons::{icon_data_uri, override_data_uri};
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
    let mut icon_cache = IconCache::default();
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
        icon_cache.prune();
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

const MAX_CACHED_ICONS: usize = 512;

#[derive(Default)]
struct IconCache {
    entries: HashMap<String, Option<String>>,
    overrides: HashMap<String, Result<String, OverrideError>>,
    warned: HashMap<String, String>,
    backoff: HashMap<String, (String, std::time::Instant)>,
    log_lines: u32,
}

impl IconCache {
    fn prune(&mut self) {
        if self.entries.len() > MAX_CACHED_ICONS {
            self.entries.clear();
        }
        if self.overrides.len() > MAX_CACHED_ICONS {
            self.overrides.clear();
        }
        if self.warned.len() > MAX_CACHED_ICONS {
            self.warned.clear();
        }
        if self.backoff.len() > MAX_CACHED_ICONS {
            self.backoff.clear();
        }
    }
}

fn cached_icon(cache: &mut IconCache, path: &str) -> Option<String> {
    if let Some(hit) = cache.entries.get(path) {
        return hit.clone();
    }
    let icon = crate::builtin_icons::builtin_icon(path).or_else(|| icon_data_uri(path));
    cache.entries.insert(path.to_string(), icon.clone());
    icon
}

fn cached_override(cache: &mut IconCache, applied: &ResolvedOverride) -> Result<String, OverrideError> {
    let key = icon_source::cache_key(&applied.path.to_string_lossy(), Some(applied));
    cache.overrides.entry(key).or_insert_with(|| override_data_uri(applied)).clone()
}

fn resolve_override(
    cache: &mut IconCache,
    config: &Config,
    exe_key: &str,
    now: std::time::Instant,
) -> Option<ResolvedOverride> {
    let key = icon_source::override_key(exe_key);
    let Some(raw) = config.icon_overrides.get(&key) else {
        cache.warned.remove(&key);
        cache.backoff.remove(&key);
        return None;
    };
    if cache.backoff.get(&key).is_some_and(|(blocked, until)| blocked == raw && now < *until) {
        return None;
    }
    match icon_source::resolve_override(raw, config::expand_env, crate::local_file::facts) {
        Ok(resolved) => {
            cache.backoff.remove(&key);
            Some(resolved)
        }
        Err(problem) => {
            cache.backoff.insert(key.clone(), (raw.clone(), now + icon_source::failure_backoff(&problem)));
            warn_once(cache, &key, raw, &problem);
            None
        }
    }
}

fn warn_once(cache: &mut IconCache, key: &str, raw: &str, problem: &OverrideError) {
    let message = format!("icon override for {key} ignored ({raw}): {problem}");
    if cache.warned.get(key) != Some(&message) {
        crate::log::write(&message);
        cache.log_lines += 1;
        cache.warned.insert(key.to_string(), message);
    }
}

fn extracted_icon(cache: &mut IconCache, aumid: Option<&str>, path: &str) -> Option<String> {
    aumid.and_then(|id| cached_icon(cache, &crate::pins::app_folder_path(id))).or_else(|| cached_icon(cache, path))
}

fn item_icon(cache: &mut IconCache, config: &Config, exe_key: &str, aumid: Option<&str>, path: &str) -> Option<String> {
    let key = icon_source::override_key(exe_key);
    if let Some(applied) = resolve_override(cache, config, exe_key, std::time::Instant::now()) {
        match cached_override(cache, &applied) {
            Ok(icon) => {
                cache.warned.remove(&key);
                return Some(icon);
            }
            Err(problem) => {
                let raw = config.icon_overrides.get(&key).cloned().unwrap_or_default();
                warn_once(cache, &key, &raw, &problem);
            }
        }
    }
    extracted_icon(cache, aumid, path)
}

fn build_items(
    config: &Config,
    pinned: &[PinnedApp],
    windows: &[running::RunningWindow],
    icons: &mut IconCache,
    order: &[String],
) -> (Vec<ItemView>, HashMap<String, Target>) {
    let mut items = Vec::new();
    let mut targets = HashMap::new();

    for app in pinned {
        let window = windows.iter().find(|w| window_matches(app, w.aumid.as_deref(), &w.exe_key));
        items.push(ItemView {
            id: app.exe_key.clone(),
            name: app.name.clone(),
            icon: item_icon(icons, config, &app.exe_key, app.aumid.as_deref(), &app.launch_path),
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
                icon: item_icon(icons, config, &window.exe_key, window.aumid.as_deref(), &window.exe_path),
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

    fn scratch_file(name: &str, file: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("pomar-state-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(file);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn real_png(shade: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, 4, 4);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&[shade; 64]).unwrap();
        out
    }

    fn config_with(key: &str, value: &str) -> Config {
        let mut config = Config::default();
        config.icon_overrides.insert(icon_source::override_key(key), value.to_string());
        config
    }

    const MISSING_APP: &str = "C:\\pomar-no-such-app\\tool.exe";

    #[test]
    fn an_override_is_resolved_by_normalized_key_and_absent_without_one() {
        let path = scratch_file("resolve", "icon.png", &real_png(1));
        let config = config_with("C:/Apps/Tool.EXE", &path.to_string_lossy());
        let mut cache = IconCache::default();
        let now = std::time::Instant::now();
        assert!(resolve_override(&mut cache, &config, "c:\\apps\\tool.exe", now).is_some());
        assert!(resolve_override(&mut cache, &config, "c:\\apps\\other.exe", now).is_none());
        assert!(resolve_override(&mut cache, &Config::default(), "c:\\apps\\tool.exe", now).is_none());
    }

    #[test]
    fn a_valid_override_is_served_and_a_different_file_does_not_reuse_the_old_icon() {
        let first = scratch_file("cache-a", "icon.png", &real_png(1));
        let second = scratch_file("cache-b", "icon.png", &real_png(2));
        let mut cache = IconCache::default();
        let one =
            item_icon(&mut cache, &config_with(MISSING_APP, &first.to_string_lossy()), MISSING_APP, None, MISSING_APP);
        let two =
            item_icon(&mut cache, &config_with(MISSING_APP, &second.to_string_lossy()), MISSING_APP, None, MISSING_APP);
        assert!(one.as_deref().is_some_and(|uri| uri.starts_with("data:image/png;base64,")));
        assert_ne!(one, two);
        assert_eq!(cache.log_lines, 0);
    }

    #[test]
    fn a_file_with_a_valid_signature_but_corrupt_data_falls_back_and_logs_once() {
        let mut truncated = real_png(1);
        truncated.truncate(30);
        let path = scratch_file("corrupt", "icon.png", &truncated);
        let config = config_with(MISSING_APP, &path.to_string_lossy());
        let mut cache = IconCache::default();
        let first = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP);
        let second = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP);
        assert_eq!(first, None);
        assert_eq!(second, None);
        assert_eq!(cache.log_lines, 1);
        let signature_only = scratch_file("signature", "icon.png", &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let config = config_with(MISSING_APP, &signature_only.to_string_lossy());
        item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP);
        assert_eq!(cache.log_lines, 2);
    }

    #[test]
    fn removing_the_override_clears_the_warning_and_returns_to_the_extracted_icon() {
        let path = scratch_file("remove", "icon.png", b"not a png");
        let config = config_with(MISSING_APP, &path.to_string_lossy());
        let mut cache = IconCache::default();
        item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP);
        assert_eq!(cache.log_lines, 1);
        item_icon(&mut cache, &Config::default(), MISSING_APP, None, MISSING_APP);
        assert!(cache.warned.is_empty());
    }

    #[test]
    fn a_failed_override_is_not_probed_again_until_the_backoff_ends_and_logs_once() {
        let dir = std::env::temp_dir().join(format!("pomar-state-{}-backoff", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("icon.png");
        let config = config_with(MISSING_APP, &path.to_string_lossy());
        let mut cache = IconCache::default();
        let start = std::time::Instant::now();
        assert!(resolve_override(&mut cache, &config, MISSING_APP, start).is_none());
        assert_eq!(cache.log_lines, 1);
        std::fs::write(&path, real_png(1)).unwrap();
        let soon = start + std::time::Duration::from_secs(1);
        assert!(resolve_override(&mut cache, &config, MISSING_APP, soon).is_none());
        assert_eq!(cache.log_lines, 1);
        let later = start + icon_source::failure_backoff(&OverrideError::Unreadable);
        assert!(resolve_override(&mut cache, &config, MISSING_APP, later).is_some());
        assert!(cache.backoff.is_empty());
        let other = config_with(MISSING_APP, "C:\\pomar-no-such-dir\\other.png");
        assert!(resolve_override(&mut cache, &other, MISSING_APP, soon).is_none());
        assert_eq!(cache.log_lines, 2);
    }

    #[test]
    fn an_svg_override_falls_back_to_the_extracted_icon_and_logs_once() {
        let path = scratch_file("svg", "icon.svg", b"<svg xmlns=\"http://www.w3.org/2000/svg\"><path/></svg>");
        let config = config_with(MISSING_APP, &path.to_string_lossy());
        let mut cache = IconCache::default();
        assert_eq!(item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP), None);
        assert_eq!(item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP), None);
        assert_eq!(cache.log_lines, 1);
        assert!(cache.warned.values().all(|line| line.contains("SVG is not supported")));
        let png = scratch_file("svg-then-png", "icon.png", &real_png(1));
        let config = config_with(MISSING_APP, &png.to_string_lossy());
        let uri = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP).unwrap();
        assert!(uri.starts_with("data:image/png;base64,"));
    }
}
