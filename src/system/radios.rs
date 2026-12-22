use serde::Serialize;
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    WiFi,
    Bluetooth,
}

impl Kind {
    fn matches(self, radio_kind: RadioKind) -> bool {
        match self {
            Kind::WiFi => radio_kind == RadioKind::WiFi,
            Kind::Bluetooth => radio_kind == RadioKind::Bluetooth,
        }
    }
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct RadioView {
    pub available: bool,
    pub on: bool,
    pub denied: bool,
}

fn find(kind: Kind) -> Option<Radio> {
    let radios = Radio::GetRadiosAsync().ok()?.join().ok()?;
    radios.into_iter().find(|radio| radio.Kind().map(|k| kind.matches(k)).unwrap_or(false))
}

pub fn read(kind: Kind) -> RadioView {
    match find(kind) {
        Some(radio) => {
            let state = radio.State().unwrap_or(RadioState::Unknown);
            RadioView { available: state != RadioState::Disabled, on: state == RadioState::On, denied: false }
        }
        None => RadioView::default(),
    }
}

pub fn set(kind: Kind, on: bool) -> Result<(), String> {
    let access = Radio::RequestAccessAsync().map_err(|e| e.to_string())?.join().map_err(|e| e.to_string())?;
    if access != RadioAccessStatus::Allowed {
        return Err("radio access denied".into());
    }
    let radio = find(kind).ok_or("radio not found")?;
    let target = if on { RadioState::On } else { RadioState::Off };
    let status = radio
        .SetStateAsync(target)
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|e| e.to_string())?;
    if status == RadioAccessStatus::Allowed { Ok(()) } else { Err(format!("radio change refused: {status:?}")) }
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct BluetoothEntry {
    pub id: String,
    pub name: String,
    pub connected: bool,
}

pub fn bluetooth_devices() -> Vec<BluetoothEntry> {
    let mut entries: Vec<BluetoothEntry> = Vec::new();
    if let Ok(selector) = BluetoothDevice::GetDeviceSelectorFromPairingState(true) {
        if let Ok(found) = DeviceInformation::FindAllAsyncAqsFilter(&selector).and_then(|op| op.join()) {
            for info in found {
                let id = info.Id().map(|s| s.to_string()).unwrap_or_default();
                let name = info.Name().map(|s| s.to_string()).unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let connected = BluetoothDevice::FromIdAsync(&info.Id().unwrap_or_default())
                    .and_then(|op| op.join())
                    .and_then(|d| d.ConnectionStatus())
                    .map(|s| s == BluetoothConnectionStatus::Connected)
                    .unwrap_or(false);
                entries.push(BluetoothEntry { id, name, connected });
            }
        }
    }
    if let Ok(selector) = BluetoothLEDevice::GetDeviceSelectorFromPairingState(true) {
        if let Ok(found) = DeviceInformation::FindAllAsyncAqsFilter(&selector).and_then(|op| op.join()) {
            for info in found {
                let id = info.Id().map(|s| s.to_string()).unwrap_or_default();
                let name = info.Name().map(|s| s.to_string()).unwrap_or_default();
                if name.is_empty() || entries.iter().any(|e| e.name == name) {
                    continue;
                }
                let connected = BluetoothLEDevice::FromIdAsync(&info.Id().unwrap_or_default())
                    .and_then(|op| op.join())
                    .and_then(|d| d.ConnectionStatus())
                    .map(|s| s == BluetoothConnectionStatus::Connected)
                    .unwrap_or(false);
                entries.push(BluetoothEntry { id, name, connected });
            }
        }
    }
    entries.sort_by(|a, b| b.connected.cmp(&a.connected).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    entries
}
