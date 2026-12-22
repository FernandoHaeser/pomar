use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct DockSettings {
    pub icon_size: u32,
    pub max_scale: f32,
    pub magnify_radius: f32,
    pub bottom_margin: u32,
    pub reserve_work_area: bool,
    pub auto_hide: bool,
}

impl Default for DockSettings {
    fn default() -> Self {
        Self {
            icon_size: 48,
            max_scale: 1.5,
            magnify_radius: 130.0,
            bottom_margin: 8,
            reserve_work_area: true,
            auto_hide: false,
        }
    }
}

impl DockSettings {
    pub fn sanitized(mut self) -> Self {
        self.icon_size = self.icon_size.clamp(24, 128);
        self.max_scale = self.max_scale.clamp(1.0, 2.5);
        self.magnify_radius = self.magnify_radius.clamp(40.0, 400.0);
        self.bottom_margin = self.bottom_margin.min(200);
        self
    }

    pub fn shelf_height(&self) -> u32 {
        self.icon_size + 24
    }

    pub fn headroom(&self) -> u32 {
        (self.icon_size as f32 * (self.max_scale - 1.0)).ceil() as u32 + 36
    }

    pub fn side_margin(&self) -> u32 {
        (self.icon_size as f32 * (self.max_scale - 1.0) / 2.0).ceil() as u32 + 6
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct GlassSettings {
    pub quality: String,
    pub intensity: f32,
    pub blur: f32,
    pub mode: String,
    pub frame_budget_ms: f32,
}

impl Default for GlassSettings {
    fn default() -> Self {
        Self { quality: "auto".into(), intensity: 1.0, blur: 14.0, mode: "auto".into(), frame_budget_ms: 12.0 }
    }
}

impl GlassSettings {
    pub fn sanitized(mut self) -> Self {
        self.intensity = self.intensity.clamp(0.0, 1.5);
        self.blur = self.blur.clamp(0.0, 40.0);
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
    pub reserve_work_area: bool,
    pub auto_hide: bool,
    pub show_battery_percent: bool,
}

impl Default for BarSettings {
    fn default() -> Self {
        Self { enabled: true, height: 30, reserve_work_area: true, auto_hide: false, show_battery_percent: true }
    }
}

impl BarSettings {
    pub fn sanitized(mut self) -> Self {
        self.height = self.height.clamp(24, 48);
        self
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AppEntry {
    pub name: Option<String>,
    pub path: String,
    #[serde(default)]
    pub args: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Config {
    pub dock: DockSettings,
    pub glass: GlassSettings,
    pub bar: BarSettings,
    pub hide_windows_taskbar: bool,
    pub pinned_folder: Option<String>,
    pub apps: Vec<AppEntry>,
    pub show_running_unpinned: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dock: DockSettings::default(),
            glass: GlassSettings::default(),
            bar: BarSettings::default(),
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
        }
    }
}

fn entry(name: &str, path: &str) -> AppEntry {
    AppEntry {
        name: Some(name.into()),
        path: path.into(),
        args: None,
    }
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

pub fn ensure_default(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(&Config::default()).expect("default config serializes");
    std::fs::write(path, json)
}

pub fn load(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut config: Config =
        serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    config.dock = config.dock.sanitized();
    config.glass = config.glass.sanitized();
    config.bar = config.bar.sanitized();
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let glass = GlassSettings { quality: "ultra".into(), mode: "x".into(), intensity: 9.0, ..Default::default() }.sanitized();
        assert_eq!(glass.quality, "auto");
        assert_eq!(glass.mode, "auto");
        assert_eq!(glass.intensity, 1.5);
    }

    #[test]
    fn bar_height_is_clamped() {
        assert_eq!(BarSettings { height: 2, ..Default::default() }.sanitized().height, 24);
        assert_eq!(BarSettings { height: 900, ..Default::default() }.sanitized().height, 48);
    }

    #[test]
    fn sanitize_clamps_values() {
        let dock = DockSettings { icon_size: 1000, max_scale: 9.0, ..Default::default() }.sanitized();
        assert_eq!(dock.icon_size, 128);
        assert_eq!(dock.max_scale, 2.5);
    }
}
