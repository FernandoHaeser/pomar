pub mod animations;
pub mod audio;
pub mod brightness;
pub mod focus;
pub mod network;
pub mod power;
pub mod radios;
pub mod registry;
pub mod theme;
pub mod wifi;

use radios::Kind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use tao::event_loop::EventLoopProxy;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::state::UserEvent;

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct WifiView {
    pub available: bool,
    pub on: bool,
    pub ssid: Option<String>,
    pub signal: u32,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct BluetoothView {
    pub available: bool,
    pub on: bool,
    pub connected: usize,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct VolumeView {
    pub available: bool,
    pub level: f32,
    pub muted: bool,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct BrightnessView {
    pub available: bool,
    pub level: u8,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct BatteryView {
    pub present: bool,
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct AppView {
    pub name: String,
    pub focused: bool,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct SystemView {
    pub wifi: WifiView,
    pub bluetooth: BluetoothView,
    pub volume: VolumeView,
    pub brightness: BrightnessView,
    pub battery: BatteryView,
    pub dark_theme: bool,
    pub dnd: bool,
    pub airplane: bool,
    pub network: network::NetworkView,
    pub app: AppView,
    pub error: Option<String>,
}

pub fn airplane_from(wifi: &radios::RadioView, bluetooth: &radios::RadioView) -> bool {
    let any_radio = wifi.available || bluetooth.available;
    any_radio && !wifi.on && !bluetooth.on
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SetRadio(Kind, bool),
    SetVolume(f32),
    SetMute(bool),
    SetBrightness(u8),
    SetDark(bool),
    SetDnd(bool),
    SetAirplane(bool),
    ConnectWifi(String),
    DisconnectWifi,
    ListWifi,
    ListBluetooth,
    ListAudio,
    Window(isize, focus::WindowCommand),
    Refresh,
}

const SETTINGS_PAGES: [(&str, &str); 14] = [
    ("datetime", "ms-settings:dateandtime"),
    ("wifi", "ms-settings:network-wifi"),
    ("bluetooth", "ms-settings:bluetooth"),
    ("sound", "ms-settings:sound"),
    ("display", "ms-settings:display"),
    ("notifications", "ms-settings:notifications"),
    ("focus", "ms-settings:quietmomentshome"),
    ("colors", "ms-settings:colors"),
    ("power", "ms-settings:powersleep"),
    ("airplane", "ms-settings:network-airplanemode"),
    ("location", "ms-settings:privacy-location"),
    ("datetime", "ms-settings:dateandtime"),
    ("network", "ms-settings:network-status"),
    ("home", "ms-settings:"),
];

pub fn settings_uri(page: &str) -> Option<&'static str> {
    SETTINGS_PAGES.iter().find(|(name, _)| *name == page).map(|(_, uri)| *uri)
}

pub fn parse_action(value: &serde_json::Value) -> Option<Action> {
    let kind = value.get("action")?.as_str()?;
    let flag = value.get("value").and_then(|v| v.as_bool());
    let number = value.get("value").and_then(|v| v.as_f64());
    Some(match kind {
        "wifi" => Action::SetRadio(Kind::WiFi, flag?),
        "bluetooth" => Action::SetRadio(Kind::Bluetooth, flag?),
        "volume" => Action::SetVolume(number?.clamp(0.0, 1.0) as f32),
        "mute" => Action::SetMute(flag?),
        "brightness" => Action::SetBrightness(number?.clamp(0.0, 100.0).round() as u8),
        "dark" => Action::SetDark(flag?),
        "dnd" => Action::SetDnd(flag?),
        "airplane" => Action::SetAirplane(flag?),
        "wifi_connect" => Action::ConnectWifi(value.get("profile")?.as_str()?.to_string()),
        "wifi_disconnect" => Action::DisconnectWifi,
        "wifi_list" => Action::ListWifi,
        "bluetooth_list" => Action::ListBluetooth,
        "audio_list" => Action::ListAudio,
        "refresh" => Action::Refresh,
        "window" => {
            let hwnd = value.get("hwnd")?.as_i64()? as isize;
            let command = match value.get("command")?.as_str()? {
                "minimize" => focus::WindowCommand::Minimize,
                "maximize" => focus::WindowCommand::Maximize,
                "restore" => focus::WindowCommand::Restore,
                "close" => focus::WindowCommand::Close,
                _ => return None,
            };
            Action::Window(hwnd, command)
        }
        _ => return None,
    })
}

#[derive(Clone)]
pub struct Handle {
    sender: Sender<Action>,
}

impl Handle {
    pub fn send(&self, action: Action) {
        let _ = self.sender.send(action);
    }
}

#[derive(Serialize, Deserialize, Default)]
struct AirplaneMemory {
    wifi: bool,
    bluetooth: bool,
}

fn airplane_memory_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Pomar").join("airplane.json")
}

fn read_view(own_pid: u32, previous_brightness: &BrightnessView, refresh_brightness: bool) -> SystemView {
    let wifi_radio = radios::read(Kind::WiFi);
    let bluetooth_radio = radios::read(Kind::Bluetooth);
    let volume = audio::read();
    let battery = power::read();
    let foreground = focus::current(own_pid);

    let mut wifi = WifiView { available: wifi_radio.available, on: wifi_radio.on, ssid: None, signal: 0 };
    if wifi.on
        && let Some(connected) = wifi::networks().networks.into_iter().find(|n| n.connected)
    {
        wifi.ssid = Some(connected.ssid);
        wifi.signal = connected.signal;
    }
    let brightness = if refresh_brightness {
        match brightness::read() {
            Some(level) => BrightnessView { available: true, level },
            None => BrightnessView { available: false, level: 0 },
        }
    } else {
        previous_brightness.clone()
    };
    SystemView {
        wifi,
        bluetooth: BluetoothView { available: bluetooth_radio.available, on: bluetooth_radio.on, connected: 0 },
        volume: match volume {
            Some(v) => VolumeView { available: true, level: v.level, muted: v.muted },
            None => VolumeView::default(),
        },
        brightness,
        battery: match battery {
            Some(b) => BatteryView { present: true, percent: b.percent, charging: b.charging, plugged: b.plugged },
            None => BatteryView::default(),
        },
        dark_theme: theme::is_dark(),
        dnd: theme::notifications_muted(),
        airplane: airplane_from(&wifi_radio, &bluetooth_radio),
        network: network::current(),
        app: match foreground {
            Some(f) => AppView { name: f.name, focused: true },
            None => AppView { name: String::new(), focused: false },
        },
        error: None,
    }
}

pub fn probe(action_json: Option<&str>) -> String {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut lines = Vec::new();
    if let Some(text) = action_json {
        match serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| parse_action(&v)) {
            Some(action) => {
                let (proxy_less_error, _) = execute_without_proxy(&action);
                lines.push(format!("action {action:?} -> {}", proxy_less_error.unwrap_or_else(|| "ok".into())));
            }
            None => lines.push("action not recognized".into()),
        }
        std::thread::sleep(Duration::from_millis(800));
    }
    let view = read_view(0, &BrightnessView::default(), true);
    lines.push(serde_json::to_string_pretty(&view).unwrap_or_default());
    if let Some(Action::ListWifi) =
        action_json.and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()).and_then(|v| parse_action(&v))
    {
        wifi::scan();
        std::thread::sleep(Duration::from_millis(1500));
        let scan = wifi::networks();
        lines.push(format!("wifi networks: {}", serde_json::to_string(&scan.networks).unwrap_or_default()));
        lines.push(format!("unnamed: {}", scan.unnamed));
    }
    if let Some(Action::ListBluetooth) =
        action_json.and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok()).and_then(|v| parse_action(&v))
    {
        lines.push(format!(
            "bluetooth devices: {}",
            serde_json::to_string(&radios::bluetooth_devices()).unwrap_or_default()
        ));
    }
    lines.join("\n")
}

fn execute_without_proxy(action: &Action) -> (Option<String>, bool) {
    let result: Result<(), String> = match action {
        Action::SetRadio(kind, on) => radios::set(*kind, *on),
        Action::SetVolume(level) => {
            if audio::set_level(*level) {
                Ok(())
            } else {
                Err("volume unavailable".into())
            }
        }
        Action::SetMute(muted) => {
            if audio::set_muted(*muted) {
                Ok(())
            } else {
                Err("volume unavailable".into())
            }
        }
        Action::SetBrightness(level) => {
            if brightness::set(*level) {
                Ok(())
            } else {
                Err("brightness unavailable".into())
            }
        }
        Action::SetDark(dark) => {
            if theme::set_dark(*dark) {
                Ok(())
            } else {
                Err("theme failed".into())
            }
        }
        Action::SetDnd(on) => {
            if theme::set_notifications_muted(*on) {
                Ok(())
            } else {
                Err("notifications failed".into())
            }
        }
        Action::SetAirplane(on) => set_airplane(*on),
        Action::ConnectWifi(profile) => wifi::connect(profile),
        Action::DisconnectWifi => wifi::disconnect(),
        Action::Window(hwnd, command) => {
            focus::command(*hwnd, *command);
            Ok(())
        }
        _ => Ok(()),
    };
    (result.err(), false)
}

pub fn spawn(proxy: EventLoopProxy<UserEvent>) -> Handle {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || worker(proxy, receiver));
    Handle { sender }
}

fn worker(proxy: EventLoopProxy<UserEvent>, receiver: Receiver<Action>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let own_pid = std::process::id();
    let mut last_json = String::new();
    let mut brightness = BrightnessView::default();
    let mut tick = 0u32;
    let mut refresh_brightness = true;
    let mut last_error: Option<String> = None;
    let mut last_foreground: Option<focus::Foreground> = None;

    loop {
        let timeout = Duration::from_millis(400);
        match receiver.recv_timeout(timeout) {
            Ok(action) => {
                let (error, brightness_changed) = execute(&action, &proxy);
                last_error = error;
                refresh_brightness = brightness_changed;
                tick = 0;
            }
            Err(RecvTimeoutError::Timeout) => tick += 1,
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let foreground = focus::current(own_pid);
        if !tick.is_multiple_of(5) && foreground == last_foreground {
            continue;
        }
        last_foreground = foreground.clone();
        let mut view = read_view(own_pid, &brightness, refresh_brightness || tick.is_multiple_of(75));
        if view.app.name.is_empty()
            && let Some(f) = &foreground
        {
            view.app = AppView { name: f.name.clone(), focused: true };
        }
        brightness = view.brightness.clone();
        refresh_brightness = false;
        view.error = last_error.clone();
        if let Ok(json) = serde_json::to_string(&view)
            && json != last_json
        {
            last_json = json.clone();
            if proxy.send_event(UserEvent::System(json, foreground.map(|f| f.hwnd))).is_err() {
                return;
            }
        }
    }
}

fn execute(action: &Action, proxy: &EventLoopProxy<UserEvent>) -> (Option<String>, bool) {
    let result: Result<(), String> = match action {
        Action::SetRadio(kind, on) => radios::set(*kind, *on),
        Action::SetVolume(level) => {
            if audio::set_level(*level) {
                Ok(())
            } else {
                Err("volume unavailable".into())
            }
        }
        Action::SetMute(muted) => {
            if audio::set_muted(*muted) {
                Ok(())
            } else {
                Err("volume unavailable".into())
            }
        }
        Action::SetBrightness(level) => {
            if brightness::set(*level) {
                Ok(())
            } else {
                Err("brightness unavailable on this display".into())
            }
        }
        Action::SetDark(dark) => {
            if theme::set_dark(*dark) {
                Ok(())
            } else {
                Err("could not change theme".into())
            }
        }
        Action::SetDnd(on) => {
            if theme::set_notifications_muted(*on) {
                Ok(())
            } else {
                Err("could not change notifications".into())
            }
        }
        Action::SetAirplane(on) => set_airplane(*on),
        Action::ConnectWifi(profile) => wifi::connect(profile),
        Action::DisconnectWifi => wifi::disconnect(),
        Action::ListWifi => {
            wifi::scan();
            std::thread::sleep(Duration::from_millis(1200));
            let scan = wifi::networks();
            let payload = serde_json::json!({ "networks": scan.networks, "unnamed": scan.unnamed });
            let _ = proxy.send_event(UserEvent::Lists("wifi".into(), payload.to_string()));
            Ok(())
        }
        Action::ListAudio => {
            let payload = serde_json::json!({ "outputs": audio::outputs() });
            let _ = proxy.send_event(UserEvent::Lists("audio".into(), payload.to_string()));
            Ok(())
        }
        Action::ListBluetooth => {
            let payload = serde_json::json!({ "devices": radios::bluetooth_devices() });
            let _ = proxy.send_event(UserEvent::Lists("bluetooth".into(), payload.to_string()));
            Ok(())
        }
        Action::Window(hwnd, command) => {
            focus::command(*hwnd, *command);
            Ok(())
        }
        Action::Refresh => Ok(()),
    };
    let brightness_changed = matches!(action, Action::SetBrightness(_) | Action::Refresh);
    if let Err(message) = &result {
        crate::log::write(&format!("action {action:?} failed: {message}"));
    }
    (result.err(), brightness_changed)
}

fn set_airplane(on: bool) -> Result<(), String> {
    let path = airplane_memory_path();
    if on {
        let memory = AirplaneMemory { wifi: radios::read(Kind::WiFi).on, bluetooth: radios::read(Kind::Bluetooth).on };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if memory.wifi || memory.bluetooth {
            let _ = std::fs::write(&path, serde_json::to_string(&memory).unwrap_or_default());
        }
        let wifi = if radios::read(Kind::WiFi).available { radios::set(Kind::WiFi, false) } else { Ok(()) };
        let bluetooth =
            if radios::read(Kind::Bluetooth).available { radios::set(Kind::Bluetooth, false) } else { Ok(()) };
        wifi.and(bluetooth)
    } else {
        let memory: AirplaneMemory = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(AirplaneMemory { wifi: true, bluetooth: true });
        let wifi =
            if memory.wifi && radios::read(Kind::WiFi).available { radios::set(Kind::WiFi, true) } else { Ok(()) };
        let bluetooth = if memory.bluetooth && radios::read(Kind::Bluetooth).available {
            radios::set(Kind::Bluetooth, true)
        } else {
            Ok(())
        };
        let _ = std::fs::remove_file(&path);
        wifi.and(bluetooth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use radios::RadioView;
    use serde_json::json;

    fn radio(available: bool, on: bool) -> RadioView {
        RadioView { available, on, denied: false }
    }

    #[test]
    fn airplane_needs_all_present_radios_off() {
        assert!(airplane_from(&radio(true, false), &radio(true, false)));
        assert!(!airplane_from(&radio(true, true), &radio(true, false)));
        assert!(airplane_from(&radio(true, false), &radio(false, false)));
        assert!(!airplane_from(&radio(false, false), &radio(false, false)));
    }

    #[test]
    fn actions_parse_and_clamp() {
        assert_eq!(parse_action(&json!({"action": "wifi", "value": true})), Some(Action::SetRadio(Kind::WiFi, true)));
        assert_eq!(parse_action(&json!({"action": "volume", "value": 4.0})), Some(Action::SetVolume(1.0)));
        assert_eq!(parse_action(&json!({"action": "brightness", "value": -3})), Some(Action::SetBrightness(0)));
        assert_eq!(parse_action(&json!({"action": "wifi", "value": "x"})), None);
        assert_eq!(parse_action(&json!({"action": "rm -rf"})), None);
    }

    #[test]
    fn only_known_settings_pages_resolve() {
        assert_eq!(settings_uri("bluetooth"), Some("ms-settings:bluetooth"));
        assert_eq!(settings_uri("calc.exe"), None);
    }
}
