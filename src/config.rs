use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct DockSettings {
    pub icon_size: u32,
    pub max_scale: f32,
    pub magnify_radius: f32,
    #[serde(alias = "bottom_margin")]
    pub margin: u32,
    pub position: String,
    pub reserve_work_area: bool,
    pub auto_hide: bool,
    pub auto_hide_delay_ms: u32,
    pub magnify: bool,
    pub show_indicators: bool,
    pub launch_animation: bool,
}

impl Default for DockSettings {
    fn default() -> Self {
        Self {
            icon_size: 56,
            max_scale: 1.5,
            magnify_radius: 140.0,
            margin: 10,
            position: "bottom".into(),
            reserve_work_area: false,
            auto_hide: false,
            auto_hide_delay_ms: 150,
            magnify: true,
            show_indicators: true,
            launch_animation: true,
        }
    }
}

impl DockSettings {
    pub fn sanitized(mut self) -> Self {
        self.icon_size = self.icon_size.clamp(24, 128);
        self.max_scale = self.max_scale.clamp(1.0, 2.5);
        self.magnify_radius = self.magnify_radius.clamp(40.0, 400.0);
        self.auto_hide_delay_ms = self.auto_hide_delay_ms.min(2000);
        self.margin = self.margin.min(200);
        if !["bottom", "left", "right"].contains(&self.position.as_str()) {
            self.position = "bottom".into();
        }
        self
    }

    pub fn shelf_height(&self) -> u32 {
        self.icon_size + 28
    }

    pub fn headroom(&self) -> u32 {
        (self.icon_size as f32 * (self.max_scale - 1.0)).ceil() as u32 + 36
    }

    pub fn side_margin(&self) -> u32 {
        (self.icon_size as f32 * (self.max_scale - 1.0) * 0.8).ceil() as u32 + 10
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct GlassSettings {
    pub quality: String,
    pub intensity: f32,
    pub blur: f32,
    pub mode: String,
    pub frost: f32,
    pub frame_budget_ms: f32,
}

impl Default for GlassSettings {
    fn default() -> Self {
        Self {
            quality: "auto".into(),
            intensity: 1.0,
            blur: 14.0,
            mode: "auto".into(),
            frost: 1.0,
            frame_budget_ms: 12.0,
        }
    }
}

impl GlassSettings {
    pub fn sanitized(mut self) -> Self {
        self.intensity = self.intensity.clamp(0.0, 1.5);
        self.blur = self.blur.clamp(0.0, 40.0);
        self.frost = self.frost.clamp(0.3, 1.8);
        self.frame_budget_ms = self.frame_budget_ms.clamp(2.0, 50.0);
        if !["auto", "high", "balanced", "simple", "flat"].contains(&self.quality.as_str()) {
            self.quality = "auto".into();
        }
        if !["auto", "light", "dark"].contains(&self.mode.as_str()) {
            self.mode = "auto".into();
        }
        self
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct BarSettings {
    pub enabled: bool,
    pub height: u32,
    pub opacity: f32,
    pub reserve_work_area: bool,
    pub auto_hide: bool,
    pub auto_hide_delay_ms: u32,
    pub show_battery_percent: bool,
    pub clock_24h: bool,
    pub show_date: bool,
}

impl Default for BarSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            height: 28,
            opacity: 0.55,
            reserve_work_area: true,
            auto_hide: false,
            auto_hide_delay_ms: 150,
            show_battery_percent: true,
            clock_24h: false,
            show_date: true,
        }
    }
}

impl BarSettings {
    pub fn sanitized(mut self) -> Self {
        self.height = self.height.clamp(22, 48);
        self.opacity = self.opacity.clamp(0.0, 1.0);
        self.auto_hide_delay_ms = self.auto_hide_delay_ms.min(2000);
        self
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct LauncherSettings {
    pub enabled: bool,
    pub hotkey: String,
    pub take_over_win_key: bool,
    pub search_files: bool,
    pub remember_history: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            hotkey: "alt+space".into(),
            take_over_win_key: true,
            search_files: true,
            remember_history: true,
        }
    }
}

impl LauncherSettings {
    pub fn sanitized(mut self) -> Self {
        if crate::hotkey::Hotkey::parse(&self.hotkey).is_none() {
            self.hotkey = "alt+space".into();
        }
        self
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct DesktopSettings {
    pub reserve_area: bool,
    pub preserve_icons: bool,
}

impl Default for DesktopSettings {
    fn default() -> Self {
        Self { reserve_area: true, preserve_icons: true }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AppEntry {
    pub name: Option<String>,
    pub path: String,
    #[serde(default)]
    pub args: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aumid: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub dock: DockSettings,
    pub glass: GlassSettings,
    pub bar: BarSettings,
    pub launcher: LauncherSettings,
    pub desktop: DesktopSettings,
    pub hide_windows_taskbar: bool,
    pub pinned_folder: Option<String>,
    pub apps: Vec<AppEntry>,
    pub show_running_unpinned: bool,
    pub show_pomar_item: bool,
    pub pinned_order: Vec<String>,
    pub unpinned: Vec<String>,
    pub open_order: Vec<String>,
    pub language: String,
    #[serde(default = "legacy_schema_version")]
    pub schema_version: u32,
}

pub const SCHEMA_VERSION: u32 = 2;

fn legacy_schema_version() -> u32 {
    0
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dock: DockSettings::default(),
            glass: GlassSettings::default(),
            bar: BarSettings::default(),
            launcher: LauncherSettings::default(),
            desktop: DesktopSettings::default(),
            hide_windows_taskbar: true,
            pinned_folder: Some("%APPDATA%\\Pomar\\Pinned".into()),
            apps: vec![
                entry("File Explorer", "%WINDIR%\\explorer.exe"),
                entry("Edge", "%ProgramFiles(x86)%\\Microsoft\\Edge\\Application\\msedge.exe"),
                entry("Notepad", "%WINDIR%\\notepad.exe"),
                entry("Calculator", "%WINDIR%\\System32\\calc.exe"),
                entry("Paint", "%WINDIR%\\System32\\mspaint.exe"),
                entry("Terminal", "%WINDIR%\\System32\\cmd.exe"),
            ],
            show_running_unpinned: true,
            show_pomar_item: true,
            pinned_order: Vec::new(),
            open_order: Vec::new(),
            unpinned: Vec::new(),
            language: "auto".into(),
            schema_version: SCHEMA_VERSION,
        }
    }
}

fn entry(name: &str, path: &str) -> AppEntry {
    AppEntry { name: Some(name.into()), path: path.into(), args: None, aumid: None }
}

pub fn expand_env(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(value) if !name.is_empty() => out.push_str(&value),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn config_path(cli_path: Option<String>) -> PathBuf {
    if let Some(path) = cli_path {
        return PathBuf::from(path);
    }
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pomar").join("config.json")
}

pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

fn read_limited(path: &Path) -> Result<Option<String>, String> {
    use std::io::Read;
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("read {}: {e}", path.display())),
    };
    let mut text = String::new();
    file.take(MAX_CONFIG_BYTES + 1).read_to_string(&mut text).map_err(|e| format!("read {}: {e}", path.display()))?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Err(format!("{} is larger than {} bytes", path.display(), MAX_CONFIG_BYTES));
    }
    Ok(Some(text))
}

fn validate_root(path: &Path, value: serde_json::Value) -> Result<serde_json::Value, String> {
    if !value.is_object() {
        return Err(format!("{} is not a JSON object", path.display()));
    }
    serde_json::from_value::<Config>(value.clone()).map_err(|e| format!("invalid {}: {e}", path.display()))?;
    Ok(value)
}

fn read_root_text(path: &Path) -> Result<(serde_json::Value, Option<String>), String> {
    let Some(text) = read_limited(path)? else { return Ok((serde_json::json!({}), None)) };
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    Ok((validate_root(path, value)?, Some(text)))
}

fn read_root(path: &Path) -> Result<serde_json::Value, String> {
    read_root_text(path).map(|(value, _)| value)
}

fn invalid(message: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message)
}

static WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static TEMPORARY_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn exclusive_temporary(path: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    for _ in 0..16 {
        let sequence = TEMPORARY_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temporary = path.with_extension(format!("json.{}.{sequence}.tmp", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(file) => return Ok((temporary, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("could not reserve a temporary file"))
}

fn write_new_file(path: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let (temporary, mut file) = exclusive_temporary(path)?;
    let result = std::io::Write::write_all(&mut file, bytes).and_then(|_| file.sync_all());
    drop(file);
    match result {
        Ok(()) => Ok(temporary),
        Err(e) => {
            let _ = std::fs::remove_file(&temporary);
            Err(e)
        }
    }
}

fn write_root(path: &Path, root: &serde_json::Value, original: Option<&str>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    validate_root(path, root.clone()).map_err(invalid)?;
    let text = serde_json::to_string_pretty(root).map_err(std::io::Error::other)?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Err(invalid(format!("{} would exceed {} bytes", path.display(), MAX_CONFIG_BYTES)));
    }
    let temporary = write_new_file(path, text.as_bytes())?;
    let finish = || -> std::io::Result<()> {
        let current = read_limited(path).map_err(invalid)?;
        if current.as_deref() != original {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "the file changed while it was being updated",
            ));
        }
        if let Some(previous) = current.as_deref() {
            let backup_temporary = write_new_file(path, previous.as_bytes())?;
            std::fs::rename(&backup_temporary, path.with_extension("json.bak")).inspect_err(|_| {
                let _ = std::fs::remove_file(&backup_temporary);
            })?;
        }
        std::fs::rename(&temporary, path)
    };
    finish().inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

fn update_root(
    path: &Path,
    change: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> std::io::Result<()> {
    let _guard = WRITE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (mut root, original) = read_root_text(path).map_err(invalid)?;
    change(root.as_object_mut().expect("validated object"));
    write_root(path, &root, original.as_deref())
}

pub fn ensure_default(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    let json = serde_json::to_value(Config::default()).expect("default config serializes");
    let _guard = WRITE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    write_root(path, &json, None)
}

pub fn load_or_recover(path: &Path) -> (Config, Option<String>) {
    match load(path) {
        Ok(config) => (config, None),
        Err(problem) => {
            let backup = path.with_extension("json.bak");
            if let Ok(config) = load_without_migration(&backup) {
                let config = Config { hide_windows_taskbar: false, ..config };
                return (
                    config,
                    Some(format!("{problem}; using the last valid copy without hiding the Windows taskbar")),
                );
            }
            let config = Config { hide_windows_taskbar: false, ..Config::default() };
            (config, Some(format!("{problem}; using defaults without hiding the Windows taskbar")))
        }
    }
}

pub fn save_sections(path: &Path, config: &Config) -> std::io::Result<()> {
    update_root(path, |object| {
        object.insert("dock".into(), serde_json::to_value(&config.dock).expect("dock serializes"));
        object.insert("glass".into(), serde_json::to_value(&config.glass).expect("glass serializes"));
        object.insert("bar".into(), serde_json::to_value(&config.bar).expect("bar serializes"));
        object.insert("launcher".into(), serde_json::to_value(&config.launcher).expect("launcher serializes"));
        object.insert("desktop".into(), serde_json::to_value(&config.desktop).expect("desktop serializes"));
        object.insert("hide_windows_taskbar".into(), config.hide_windows_taskbar.into());
        object.insert("show_running_unpinned".into(), config.show_running_unpinned.into());
        object.insert("show_pomar_item".into(), config.show_pomar_item.into());
        object.insert("pinned_order".into(), serde_json::to_value(&config.pinned_order).expect("order serializes"));
        object.insert("language".into(), config.language.clone().into());
        object.insert("schema_version".into(), config.schema_version.into());
    })
}

pub fn save_open_order(path: &Path, order: &[String]) -> std::io::Result<()> {
    update_root(path, |object| {
        object.insert("open_order".into(), serde_json::to_value(order).expect("order serializes"));
    })
}

pub fn load_pins(path: &Path) -> Result<crate::pins::PinList, String> {
    let root = read_root(path)?;
    let field = |name: &str| root.get(name).cloned().unwrap_or(serde_json::Value::Null);
    let apps = match field("apps") {
        serde_json::Value::Null => Config::default().apps,
        value => serde_json::from_value(value).unwrap_or_default(),
    };
    let mut list = crate::pins::PinList {
        apps,
        order: serde_json::from_value(field("pinned_order")).unwrap_or_default(),
        unpinned: serde_json::from_value(field("unpinned")).unwrap_or_default(),
    };
    clamp_lists(&mut list.apps, &mut list.order, &mut list.unpinned);
    Ok(list)
}

fn clamp_lists(apps: &mut Vec<AppEntry>, order: &mut Vec<String>, unpinned: &mut Vec<String>) {
    apps.truncate(crate::pins::MAX_PINS);
    order.truncate(crate::apps::MAX_ORDER_ENTRIES);
    unpinned.truncate(crate::pins::MAX_HIDDEN);
}

pub fn save_pins(path: &Path, pins: &crate::pins::PinList) -> std::io::Result<()> {
    update_root(path, |object| {
        object.insert("apps".into(), serde_json::to_value(&pins.apps).expect("apps serialize"));
        object.insert("pinned_order".into(), serde_json::to_value(&pins.order).expect("order serializes"));
        object.insert("unpinned".into(), serde_json::to_value(&pins.unpinned).expect("unpinned serialize"));
    })
}

pub fn apply_setting(config: &mut Config, key: &str, value: &serde_json::Value) -> bool {
    let number = value.as_f64();
    let flag = value.as_bool();
    let text = value.as_str();
    match key {
        "dock.icon_size" => number.map(|v| config.dock.icon_size = v.round().clamp(0.0, 4096.0) as u32).is_some(),
        "dock.max_scale" => number.map(|v| config.dock.max_scale = v as f32).is_some(),
        "dock.magnify_radius" => number.map(|v| config.dock.magnify_radius = v as f32).is_some(),
        "dock.margin" => number.map(|v| config.dock.margin = v.round().clamp(0.0, 4096.0) as u32).is_some(),
        "dock.position" => text.map(|v| config.dock.position = v.to_string()).is_some(),
        "dock.auto_hide" => flag.map(|v| config.dock.auto_hide = v).is_some(),
        "dock.auto_hide_delay_ms" => {
            number.map(|v| config.dock.auto_hide_delay_ms = v.round().clamp(0.0, 2000.0) as u32).is_some()
        }
        "bar.auto_hide_delay_ms" => {
            number.map(|v| config.bar.auto_hide_delay_ms = v.round().clamp(0.0, 2000.0) as u32).is_some()
        }
        "dock.magnify" => flag.map(|v| config.dock.magnify = v).is_some(),
        "dock.show_indicators" => flag.map(|v| config.dock.show_indicators = v).is_some(),
        "dock.launch_animation" => flag.map(|v| config.dock.launch_animation = v).is_some(),
        "bar.clock_24h" => flag.map(|v| config.bar.clock_24h = v).is_some(),
        "bar.show_date" => flag.map(|v| config.bar.show_date = v).is_some(),
        "dock.reserve_work_area" => flag.map(|v| config.dock.reserve_work_area = v).is_some(),
        "bar.enabled" => flag.map(|v| config.bar.enabled = v).is_some(),
        "bar.height" => number.map(|v| config.bar.height = v.round().clamp(0.0, 4096.0) as u32).is_some(),
        "bar.opacity" => number.map(|v| config.bar.opacity = v as f32).is_some(),
        "bar.auto_hide" => flag.map(|v| config.bar.auto_hide = v).is_some(),
        "bar.show_battery_percent" => flag.map(|v| config.bar.show_battery_percent = v).is_some(),
        "glass.blur" => number.map(|v| config.glass.blur = v as f32).is_some(),
        "glass.intensity" => number.map(|v| config.glass.intensity = v as f32).is_some(),
        "glass.quality" => text.map(|v| config.glass.quality = v.to_string()).is_some(),
        "glass.frost" => number.map(|v| config.glass.frost = v as f32).is_some(),
        "glass.mode" => text.map(|v| config.glass.mode = v.to_string()).is_some(),
        "desktop.reserve_area" => flag.map(|v| config.desktop.reserve_area = v).is_some(),
        "desktop.preserve_icons" => flag.map(|v| config.desktop.preserve_icons = v).is_some(),
        "launcher.enabled" => flag.map(|v| config.launcher.enabled = v).is_some(),
        "launcher.hotkey" => text
            .filter(|v| crate::hotkey::Hotkey::parse(v).is_some())
            .map(|v| config.launcher.hotkey = v.to_string())
            .is_some(),
        "launcher.take_over_win_key" => flag.map(|v| config.launcher.take_over_win_key = v).is_some(),
        "launcher.search_files" => flag.map(|v| config.launcher.search_files = v).is_some(),
        "launcher.remember_history" => flag.map(|v| config.launcher.remember_history = v).is_some(),
        "hide_windows_taskbar" => flag.map(|v| config.hide_windows_taskbar = v).is_some(),
        "show_running_unpinned" => flag.map(|v| config.show_running_unpinned = v).is_some(),
        "show_pomar_item" => flag.map(|v| config.show_pomar_item = v).is_some(),
        _ => return false,
    }
    .then(|| {
        config.dock = config.dock.clone().sanitized();
        config.glass = config.glass.clone().sanitized();
        config.bar = config.bar.clone().sanitized();
        config.launcher = config.launcher.clone().sanitized();
    })
    .is_some()
}

fn load_without_migration(path: &Path) -> Result<Config, String> {
    let text = read_limited(path)?.ok_or_else(|| format!("{} does not exist", path.display()))?;
    let mut config: Config = serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    clamp_lists(&mut config.apps, &mut config.pinned_order, &mut config.unpinned);
    config.open_order.truncate(crate::apps::MAX_ORDER_ENTRIES);
    config.dock = config.dock.sanitized();
    config.glass = config.glass.sanitized();
    config.bar = config.bar.sanitized();
    config.launcher = config.launcher.sanitized();
    Ok(config)
}

pub fn load(path: &Path) -> Result<Config, String> {
    let text = read_limited(path)?.ok_or_else(|| format!("read {}: file not found", path.display()))?;
    let mut config: Config = serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    clamp_lists(&mut config.apps, &mut config.pinned_order, &mut config.unpinned);
    config.open_order.truncate(crate::apps::MAX_ORDER_ENTRIES);
    config.dock = config.dock.sanitized();
    config.glass = config.glass.sanitized();
    config.bar = config.bar.sanitized();
    config.launcher = config.launcher.sanitized();
    if migrate(&mut config) {
        let _ = save_sections(path, &config);
    }
    Ok(config)
}

pub fn migrate(config: &mut Config) -> bool {
    if config.schema_version >= SCHEMA_VERSION {
        return false;
    }
    config.dock.reserve_work_area = false;
    config.schema_version = SCHEMA_VERSION;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_dock_and_bar_flags_round_trip_and_default_on() {
        let mut config = Config::default();
        assert!(config.dock.magnify && config.dock.show_indicators && config.dock.launch_animation);
        assert!(config.bar.show_date && !config.bar.clock_24h);
        assert!(apply_setting(&mut config, "dock.magnify", &serde_json::json!(false)));
        assert!(apply_setting(&mut config, "bar.clock_24h", &serde_json::json!(true)));
        assert!(apply_setting(&mut config, "dock.auto_hide_delay_ms", &serde_json::json!(99999)));
        assert!(!config.dock.magnify && config.bar.clock_24h);
        assert_eq!(config.dock.auto_hide_delay_ms, 2000);
    }

    #[test]
    fn legacy_config_migrates_dock_to_overlap_once() {
        let mut legacy: Config = serde_json::from_str(r#"{"dock":{"reserve_work_area":true}}"#).unwrap();
        assert_eq!(legacy.schema_version, 0);
        assert!(migrate(&mut legacy));
        assert!(!legacy.dock.reserve_work_area);
        legacy.dock.reserve_work_area = true;
        assert!(!migrate(&mut legacy));
        assert!(legacy.dock.reserve_work_area);
    }

    #[test]
    fn new_config_does_not_reserve_for_the_dock() {
        let fresh = Config::default();
        assert!(!fresh.dock.reserve_work_area);
        assert_eq!(fresh.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn env_vars_expand_and_unknown_stay() {
        unsafe { std::env::set_var("POMAR_TEST_VAR", "C:\\x") };
        assert_eq!(expand_env("%POMAR_TEST_VAR%\\a.exe"), "C:\\x\\a.exe");
        assert_eq!(expand_env("%POMAR_NOPE_123%\\a"), "%POMAR_NOPE_123%\\a");
        assert_eq!(expand_env("100%"), "100%");
    }

    #[test]
    fn partial_config_uses_defaults() {
        let config: Config = serde_json::from_str(r#"{"dock":{"icon_size":64}}"#).unwrap();
        assert_eq!(config.dock.icon_size, 64);
        assert_eq!(config.dock.max_scale, 1.5);
        assert!(config.show_running_unpinned);
    }

    #[test]
    fn glass_settings_reject_unknown_values() {
        let glass = GlassSettings { quality: "ultra".into(), mode: "x".into(), intensity: 9.0, ..Default::default() }
            .sanitized();
        assert_eq!(glass.quality, "auto");
        assert_eq!(glass.mode, "auto");
        assert_eq!(glass.intensity, 1.5);
    }

    #[test]
    fn bar_height_is_clamped() {
        assert_eq!(BarSettings { height: 2, ..Default::default() }.sanitized().height, 22);
        assert_eq!(BarSettings { height: 900, ..Default::default() }.sanitized().height, 48);
    }

    #[test]
    fn sanitize_clamps_values() {
        let dock = DockSettings { icon_size: 1000, max_scale: 9.0, ..Default::default() }.sanitized();
        assert_eq!(dock.icon_size, 128);
        assert_eq!(dock.max_scale, 2.5);
    }

    #[test]
    fn legacy_bottom_margin_key_still_loads() {
        let config: Config = serde_json::from_str(r#"{"dock":{"bottom_margin":33}}"#).unwrap();
        assert_eq!(config.dock.margin, 33);
    }

    #[test]
    fn unknown_dock_position_falls_back_to_bottom() {
        let dock = DockSettings { position: "top".into(), ..Default::default() }.sanitized();
        assert_eq!(dock.position, "bottom");
    }

    #[test]
    fn apply_setting_clamps_and_rejects_unknown_keys() {
        let mut config = Config::default();
        assert!(apply_setting(&mut config, "dock.icon_size", &serde_json::json!(500)));
        assert_eq!(config.dock.icon_size, 128);
        assert!(apply_setting(&mut config, "dock.position", &serde_json::json!("left")));
        assert_eq!(config.dock.position, "left");
        assert!(apply_setting(&mut config, "bar.opacity", &serde_json::json!(5.0)));
        assert_eq!(config.bar.opacity, 1.0);
        assert!(!apply_setting(&mut config, "dock.icon_size", &serde_json::json!("big")));
        assert!(!apply_setting(&mut config, "nope.key", &serde_json::json!(1)));
        assert!(!apply_setting(&mut config, "dock.__proto__", &serde_json::json!(1)));
    }

    #[test]
    fn pins_round_trip_through_the_file_and_keep_other_keys() {
        let dir = std::env::temp_dir().join(format!("pomar-pins-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, r#"{"custom":1,"apps":[{"path":"a.exe"}]}"#).unwrap();
        let mut pins = load_pins(&path).unwrap();
        assert_eq!(pins.apps.len(), 1);
        crate::pins::pin(
            &mut pins,
            AppEntry { name: Some("B".into()), path: "b.exe".into(), args: None, aumid: Some("V.B!App".into()) },
        );
        pins.unpinned.push("c.exe".into());
        save_pins(&path, &pins).unwrap();
        let again = load_pins(&path).unwrap();
        assert_eq!(again, pins);
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["custom"], 1);
        assert_eq!(raw["apps"][1]["aumid"], "V.B!App");
        assert!(raw["apps"][0].get("aumid").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn open_order_is_saved_without_touching_other_keys() {
        let dir = std::env::temp_dir().join(format!("pomar-open-order-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, r#"{"custom": 1, "pinned_order": ["x"]}"#).unwrap();
        save_open_order(&path, &["a".to_string(), "b".to_string()]).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.open_order, ["a", "b"]);
        assert_eq!(loaded.pinned_order, ["x"]);
        let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(raw["custom"], 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_apps_key_loads_the_default_pins() {
        let dir = std::env::temp_dir().join(format!("pomar-pins-default-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "{}").unwrap();
        assert_eq!(load_pins(&path).unwrap().apps, Config::default().apps);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn scratch(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("pomar-cfg-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        (dir, path)
    }

    #[test]
    fn invalid_json_is_never_overwritten_by_any_writer() {
        let (dir, path) = scratch("invalid");
        let broken = r#"{"dock": {"icon_size": 70"#;
        std::fs::write(&path, broken).unwrap();
        assert!(save_sections(&path, &Config::default()).is_err());
        assert!(save_pins(&path, &crate::pins::PinList::default()).is_err());
        assert!(save_open_order(&path, &["a".to_string()]).is_err());
        assert!(load_pins(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn wrong_typed_fields_are_invalid_and_never_overwrite_the_original_or_the_backup() {
        let (dir, path) = scratch("wrong-type");
        let good = serde_json::to_string_pretty(&Config::default()).unwrap();
        std::fs::write(path.with_extension("json.bak"), &good).unwrap();
        let bad = r#"{"apps": "invalid"}"#;
        std::fs::write(&path, bad).unwrap();
        assert!(load_pins(&path).is_err());
        assert!(save_open_order(&path, &["a".to_string()]).is_err());
        assert!(save_pins(&path, &crate::pins::PinList::default()).is_err());
        assert!(save_sections(&path, &Config::default()).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
        assert_eq!(std::fs::read_to_string(path.with_extension("json.bak")).unwrap(), good);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn recovery_from_the_backup_sanitizes_and_never_hides_the_taskbar() {
        let (dir, path) = scratch("recover-sanitize");
        let mut backup = Config { hide_windows_taskbar: true, ..Config::default() };
        backup.dock.icon_size = 100_000;
        std::fs::write(path.with_extension("json.bak"), serde_json::to_string(&backup).unwrap()).unwrap();
        std::fs::write(&path, r#"{"apps": 5}"#).unwrap();
        let (config, warning) = load_or_recover(&path);
        assert!(warning.is_some());
        assert!(!config.hide_windows_taskbar);
        assert!(config.dock.icon_size <= 4096);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn output_larger_than_the_limit_is_refused() {
        let (dir, path) = scratch("big-output");
        ensure_default(&path).unwrap();
        let before = std::fs::read_to_string(&path).unwrap();
        let order: Vec<String> = (0..4000).map(|i| format!("{i}{}", "x".repeat(400))).collect();
        let root = {
            let mut value = serde_json::to_value(Config::default()).unwrap();
            value["open_order"] = serde_json::to_value(order).unwrap();
            value
        };
        assert!(write_root(&path, &root, Some(&before)).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_external_edit_between_read_and_write_is_not_overwritten() {
        let (dir, path) = scratch("external-edit");
        ensure_default(&path).unwrap();
        let (root, original) = read_root_text(&path).unwrap();
        std::fs::write(&path, serde_json::to_string(&serde_json::json!({"language": "pt"})).unwrap()).unwrap();
        let error = write_root(&path, &root, original.as_deref()).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"pt\""));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn concurrent_writers_never_lose_fields_or_corrupt_the_file() {
        let (dir, path) = scratch("concurrent");
        ensure_default(&path).unwrap();
        let handles: Vec<_> = (0..8)
            .map(|n| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for i in 0..10 {
                        let _ = save_open_order(&path, &[format!("{n}-{i}")]);
                        let _ = save_sections(&path, &Config::default());
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        let config = load(&path).unwrap();
        assert!(!config.apps.is_empty());
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_non_object_root_is_rejected_as_invalid() {
        let (dir, path) = scratch("array");
        std::fs::write(&path, "[1,2]").unwrap();
        assert!(save_open_order(&path, &[]).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[1,2]");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_file_is_created_by_the_first_write() {
        let (dir, path) = scratch("missing");
        save_open_order(&path, &["a".to_string()]).unwrap();
        assert_eq!(load(&path).unwrap().open_order, ["a"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn oversized_files_are_refused_without_being_parsed() {
        let (dir, path) = scratch("huge");
        let filler = " ".repeat(MAX_CONFIG_BYTES as usize + 10);
        std::fs::write(&path, format!("{{}}{filler}")).unwrap();
        assert!(load(&path).unwrap_err().contains("larger than"));
        assert!(save_open_order(&path, &[]).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn oversized_lists_are_truncated_on_load() {
        let (dir, path) = scratch("lists");
        let apps: Vec<serde_json::Value> = (0..400).map(|i| serde_json::json!({"path": format!("a{i}.exe")})).collect();
        let order: Vec<String> = (0..1000).map(|i| format!("k{i}")).collect();
        std::fs::write(&path, serde_json::json!({"apps": apps, "pinned_order": order}).to_string()).unwrap();
        let config = load(&path).unwrap();
        assert_eq!(config.apps.len(), crate::pins::MAX_PINS);
        assert_eq!(config.pinned_order.len(), crate::apps::MAX_ORDER_ENTRIES);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn recovery_uses_the_last_valid_copy_or_safe_defaults() {
        let (dir, path) = scratch("recover");
        let mut good = Config::default();
        good.dock.icon_size = 77;
        save_sections(&path, &good).unwrap();
        good.dock.icon_size = 78;
        save_sections(&path, &good).unwrap();
        std::fs::write(&path, "{ broken").unwrap();
        let (recovered, warning) = load_or_recover(&path);
        assert_eq!(recovered.dock.icon_size, 77);
        assert!(warning.is_some());
        let _ = std::fs::remove_file(path.with_extension("json.bak"));
        let (fallback, warning) = load_or_recover(&path);
        assert!(!fallback.hide_windows_taskbar);
        assert!(warning.is_some());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ broken");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn writes_are_atomic_and_leave_no_temporary_files() {
        let (dir, path) = scratch("atomic");
        save_open_order(&path, &["a".to_string()]).unwrap();
        save_open_order(&path, &["b".to_string()]).unwrap();
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_sections_keeps_apps_and_unknown_keys() {
        let dir = std::env::temp_dir().join(format!("pomar-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, r#"{"apps":[{"path":"a.exe"}],"custom":1,"dock":{"icon_size":40}}"#).unwrap();
        let mut config = Config::default();
        config.dock.icon_size = 72;
        save_sections(&path, &config).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["custom"], 1);
        assert_eq!(saved["apps"][0]["path"], "a.exe");
        assert_eq!(saved["dock"]["icon_size"], 72);
        let _ = std::fs::remove_dir_all(dir);
    }
}
