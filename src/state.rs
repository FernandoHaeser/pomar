use crate::apps::{PinnedApp, resolve_pinned, window_matches};
use crate::config::{self, BarSettings, Config, DesktopSettings, DockSettings, GlassSettings, LauncherSettings};
use crate::icon_choice::{self, Chosen, Extracted, GlyphStore, IconMode, IconSources};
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
    #[serde(skip_serializing_if = "IconMode::is_raw")]
    icon_mode: IconMode,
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
    glyphs: GlyphStore,
    warned: HashMap<String, String>,
    backoff: HashMap<String, (String, std::time::Instant)>,
    log_lines: u32,
}

impl IconCache {
    fn prune(&mut self) {
        if self.entries.len() > MAX_CACHED_ICONS {
            self.entries.clear();
            self.glyphs.clear();
        }
        self.glyphs.prune(MAX_CACHED_ICONS);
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

fn extracted_entry(cache: &mut IconCache, aumid: Option<&str>, path: &str) -> Option<Extracted> {
    if let Some(id) = aumid {
        let folder = crate::pins::app_folder_path(id);
        if let Some(uri) = cached_icon(cache, &folder) {
            return Some(Extracted { key: folder, uri });
        }
    }
    cached_icon(cache, path).map(|uri| Extracted { key: path.to_string(), uri })
}

struct CacheSources<'a> {
    cache: &'a mut IconCache,
    config: &'a Config,
    exe_key: &'a str,
    aumid: Option<&'a str>,
    path: &'a str,
}

impl IconSources for CacheSources<'_> {
    fn override_icon(&mut self) -> Option<String> {
        let key = icon_source::override_key(self.exe_key);
        let applied = resolve_override(self.cache, self.config, self.exe_key, std::time::Instant::now())?;
        match cached_override(self.cache, &applied) {
            Ok(icon) => {
                self.cache.warned.remove(&key);
                Some(icon)
            }
            Err(problem) => {
                let raw = self.config.icon_overrides.get(&key).cloned().unwrap_or_default();
                warn_once(self.cache, &key, &raw, &problem);
                None
            }
        }
    }

    fn first_party_glyph(&mut self) -> Option<String> {
        crate::builtin_icons::builtin_glyph_for_item(self.path, self.exe_key, self.aumid)
    }

    fn extracted(&mut self) -> Option<Extracted> {
        extracted_entry(self.cache, self.aumid, self.path)
    }

    fn automatic_glyph(&mut self, extracted: &Extracted) -> Option<String> {
        let mut micros = None;
        let lookup = self.cache.glyphs.get_or_compute(&extracted.key, crate::icon_glyph::ALGO_VERSION, || {
            let started = std::time::Instant::now();
            let result = crate::glyph_image::glyph_data_uri(&extracted.uri);
            micros = Some(started.elapsed().as_micros());
            result
        });
        if let Some(reason) = &lookup.rejection {
            crate::log::write(&format!(
                "glass glyph skipped for {} ({reason}); showing the original icon",
                extracted.key
            ));
            self.cache.log_lines += 1;
        }
        if let Some(elapsed) = micros
            && crate::glass::debug().stats
        {
            crate::log::write(&format!(
                "glass glyph for {}: {elapsed} us ({} computed, {} fell back)",
                extracted.key, self.cache.glyphs.computed, self.cache.glyphs.rejected
            ));
        }
        lookup.glyph
    }

    fn generic_glyph(&mut self) -> String {
        crate::builtin_icons::generic_glyph()
    }
}

fn item_icon(cache: &mut IconCache, config: &Config, exe_key: &str, aumid: Option<&str>, path: &str) -> Chosen {
    let glass = config.dock.glass_icons();
    icon_choice::choose(glass, &mut CacheSources { cache, config, exe_key, aumid, path })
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
        let Chosen { icon, mode: icon_mode } =
            item_icon(icons, config, &app.exe_key, app.aumid.as_deref(), &app.launch_path);
        items.push(ItemView {
            id: app.exe_key.clone(),
            name: app.name.clone(),
            icon,
            icon_mode,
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
            let Chosen { icon, mode: icon_mode } =
                item_icon(icons, config, &window.exe_key, window.aumid.as_deref(), &window.exe_path);
            items.push(ItemView {
                id: window.exe_key.clone(),
                name: unpinned_name(window),
                icon,
                icon_mode,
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
            item_icon(&mut cache, &config_with(MISSING_APP, &first.to_string_lossy()), MISSING_APP, None, MISSING_APP)
                .icon;
        let two =
            item_icon(&mut cache, &config_with(MISSING_APP, &second.to_string_lossy()), MISSING_APP, None, MISSING_APP)
                .icon;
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
        let first = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP).icon;
        let second = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP).icon;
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
        assert_eq!(item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP).icon, None);
        assert_eq!(item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP).icon, None);
        assert_eq!(cache.log_lines, 1);
        assert!(cache.warned.values().all(|line| line.contains("SVG is not supported")));
        let png = scratch_file("svg-then-png", "icon.png", &real_png(1));
        let config = config_with(MISSING_APP, &png.to_string_lossy());
        let uri = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP).icon.unwrap();
        assert!(uri.starts_with("data:image/png;base64,"));
    }

    fn glass_config() -> Config {
        let mut config = Config::default();
        config.dock.icon_style = "glass".into();
        config
    }

    #[test]
    fn original_style_items_serialize_without_an_icon_mode() {
        let view = ItemView {
            id: "a".into(),
            name: "A".into(),
            icon: Some("data:image/png;base64,AAAA".into()),
            icon_mode: IconMode::Raw,
            running: false,
            pinned: true,
        };
        let json = serde_json::to_string(&view).unwrap();
        assert!(!json.contains("icon_mode"));
        let glyph = ItemView { icon_mode: IconMode::Glyph, ..view };
        assert!(serde_json::to_string(&glyph).unwrap().contains("\"icon_mode\":\"glyph\""));
    }

    #[test]
    fn glass_style_without_any_icon_shows_the_generic_glyph() {
        let mut cache = IconCache::default();
        let chosen = item_icon(&mut cache, &glass_config(), MISSING_APP, None, MISSING_APP);
        assert_eq!(chosen.mode, IconMode::Glyph);
        assert_eq!(chosen.icon, Some(crate::builtin_icons::generic_glyph()));
    }

    #[test]
    fn glass_style_first_party_glyph_wins_over_extraction() {
        let mut cache = IconCache::default();
        let chosen = item_icon(
            &mut cache,
            &glass_config(),
            "c:\\windows\\system32\\cmd.exe",
            None,
            "C:\\Windows\\System32\\cmd.exe",
        );
        assert_eq!(chosen.mode, IconMode::Glyph);
        assert!(chosen.icon.is_some_and(|uri| uri.starts_with("data:image/svg+xml;base64,")));
        assert!(cache.entries.is_empty());
        assert_eq!(cache.glyphs.len(), 0);
    }

    #[test]
    fn glass_style_override_is_raw_and_an_invalid_one_falls_into_the_glass_chain() {
        let good = scratch_file("glass-override", "icon.png", &real_png(1));
        let mut config = glass_config();
        config.icon_overrides.insert(icon_source::override_key(MISSING_APP), good.to_string_lossy().to_string());
        let mut cache = IconCache::default();
        let chosen = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP);
        assert_eq!(chosen.mode, IconMode::Raw);
        assert!(chosen.icon.is_some_and(|uri| uri.starts_with("data:image/png;base64,")));

        let bad = scratch_file("glass-bad-override", "icon.png", b"not a png");
        let mut config = glass_config();
        config.icon_overrides.insert(icon_source::override_key(MISSING_APP), bad.to_string_lossy().to_string());
        let mut cache = IconCache::default();
        let chosen = item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP);
        assert_eq!(chosen.mode, IconMode::Glyph);
        assert_eq!(cache.log_lines, 1);
        item_icon(&mut cache, &config, MISSING_APP, None, MISSING_APP);
        assert_eq!(cache.log_lines, 1);
    }

    #[test]
    fn prune_drops_computed_glyphs_together_with_the_extracted_entries() {
        let mut cache = IconCache::default();
        for index in 0..=MAX_CACHED_ICONS {
            cache.entries.insert(format!("app{index}"), None);
        }
        cache.glyphs.get_or_compute("app0", 1, || Ok("glyph".into()));
        cache.prune();
        assert!(cache.entries.is_empty());
        assert_eq!(cache.glyphs.len(), 0);
    }

    #[test]
    fn glass_style_pinned_shortcut_to_a_system_app_gets_its_glyph() {
        let mut cache = IconCache::default();
        let chosen = item_icon(
            &mut cache,
            &glass_config(),
            "c:\\windows\\system32\\calc.exe",
            None,
            "C:\\Users\\me\\Pinned\\Calculadora.lnk",
        );
        assert_eq!(chosen.mode, IconMode::Glyph);
        assert_eq!(chosen.icon, crate::builtin_icons::builtin_glyph("calc.exe", None));
        assert!(cache.entries.is_empty());
    }
}
