use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ICON_STYLE_ORIGINAL: &str = "original";
pub const ICON_STYLE_GLASS: &str = "glass";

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
    pub icon_style: String,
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
            icon_style: ICON_STYLE_ORIGINAL.into(),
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
        if ![ICON_STYLE_ORIGINAL, ICON_STYLE_GLASS].contains(&self.icon_style.as_str()) {
            self.icon_style = ICON_STYLE_ORIGINAL.into();
        }
        self
    }

    pub fn glass_icons(&self) -> bool {
        self.icon_style == ICON_STYLE_GLASS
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
    pub icon_overrides: BTreeMap<String, String>,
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
            icon_overrides: BTreeMap::new(),
            language: "auto".into(),
            schema_version: SCHEMA_VERSION,
        }
    }
}

fn entry(name: &str, path: &str) -> AppEntry {
    AppEntry { name: Some(name.into()), path: path.into(), args: None, aumid: None }
}
