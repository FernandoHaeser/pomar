use serde::Serialize;
use std::ffi::c_void;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_AVAILABLE_NETWORK_CONNECTED, WLAN_AVAILABLE_NETWORK_HAS_PROFILE, WLAN_AVAILABLE_NETWORK_LIST,
    WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanConnect, WlanDisconnect,
    WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanOpenHandle, WlanScan,
    dot11_BSS_type_infrastructure, wlan_connection_mode_profile,
};
use windows::core::{GUID, HSTRING};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Network {
    pub ssid: String,
    pub signal: u32,
    pub secured: bool,
    pub connected: bool,
    pub known: bool,
    pub profile: String,
}

struct Session {
    handle: HANDLE,
}

impl Session {
    fn open() -> Option<Session> {
        unsafe {
            let mut negotiated = 0u32;
            let mut handle = HANDLE::default();
            if WlanOpenHandle(2, None, &mut negotiated, &mut handle) != 0 {
                return None;
            }
            Some(Session { handle })
        }
    }

    fn interface(&self) -> Option<GUID> {
        unsafe {
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if WlanEnumInterfaces(self.handle, None, &mut list) != 0 || list.is_null() {
                return None;
            }
            let first = if (*list).dwNumberOfItems > 0 { Some((*list).InterfaceInfo[0].InterfaceGuid) } else { None };
            WlanFreeMemory(list as *const c_void);
            first
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = WlanCloseHandle(self.handle, None);
        }
    }
}

pub fn scan() {
    if let Some(session) = Session::open()
        && let Some(guid) = session.interface()
    {
        unsafe {
            let _ = WlanScan(session.handle, &guid, None, None, None);
        }
    }
}

pub struct Scan {
    pub networks: Vec<Network>,
    pub unnamed: usize,
}

pub fn networks() -> Scan {
    let empty = || Scan { networks: Vec::new(), unnamed: 0 };
    let Some(session) = Session::open() else { return empty() };
    let Some(guid) = session.interface() else { return empty() };
    let mut out: Vec<Network> = Vec::new();
    unsafe {
        let mut list: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        if WlanGetAvailableNetworkList(session.handle, &guid, 0, None, &mut list) != 0 || list.is_null() {
            return empty();
        }
        let count = (*list).dwNumberOfItems as usize;
        let items = std::slice::from_raw_parts((*list).Network.as_ptr(), count);
        for item in items {
            let length = (item.dot11Ssid.uSSIDLength as usize).min(32);
            let ssid = String::from_utf8_lossy(&item.dot11Ssid.ucSSID[..length]).to_string();
            let profile_len = item.strProfileName.iter().position(|c| *c == 0).unwrap_or(0);
            let profile = String::from_utf16_lossy(&item.strProfileName[..profile_len]);
            out.push(Network {
                ssid,
                signal: item.wlanSignalQuality,
                secured: item.bSecurityEnabled.as_bool(),
                connected: item.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0,
                known: item.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0,
                profile,
            });
        }
        WlanFreeMemory(list as *const c_void);
    }
    let unnamed = out.iter().filter(|n| n.ssid.is_empty()).count();
    Scan { networks: merge(out), unnamed }
}

pub fn merge(mut networks: Vec<Network>) -> Vec<Network> {
    networks.sort_by(|a, b| b.connected.cmp(&a.connected).then(b.signal.cmp(&a.signal)));
    let mut merged: Vec<Network> = Vec::new();
    for network in networks {
        if network.ssid.is_empty() {
            continue;
        }
        if merged.iter().any(|m| m.ssid == network.ssid) {
            continue;
        }
        merged.push(network);
    }
    merged
}

pub fn connect(profile: &str) -> Result<(), String> {
    let session = Session::open().ok_or("wlan unavailable")?;
    let guid = session.interface().ok_or("no wifi interface")?;
    let profile = HSTRING::from(profile);
    let parameters = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: wlan_connection_mode_profile,
        strProfile: windows::core::PCWSTR(profile.as_ptr()),
        pDot11Ssid: std::ptr::null_mut(),
        pDesiredBssidList: std::ptr::null_mut(),
        dot11BssType: dot11_BSS_type_infrastructure,
        dwFlags: 0,
    };
    let status = unsafe { WlanConnect(session.handle, &guid, &parameters, None) };
    if status == 0 { Ok(()) } else { Err(format!("WlanConnect failed: {status}")) }
}

pub fn disconnect() -> Result<(), String> {
    let session = Session::open().ok_or("wlan unavailable")?;
    let guid = session.interface().ok_or("no wifi interface")?;
    let status = unsafe { WlanDisconnect(session.handle, &guid, None) };
    if status == 0 { Ok(()) } else { Err(format!("WlanDisconnect failed: {status}")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(ssid: &str, signal: u32, connected: bool) -> Network {
        Network { ssid: ssid.into(), signal, secured: true, connected, known: false, profile: String::new() }
    }

    #[test]
    fn merge_sorts_connected_first_and_dedupes() {
        let merged = merge(vec![
            net("a", 40, false),
            net("b", 80, false),
            net("a", 90, false),
            net("c", 10, true),
            net("", 99, false),
        ]);
        let names: Vec<&str> = merged.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, vec!["c", "a", "b"]);
        assert_eq!(merged[1].signal, 90);
    }
}
