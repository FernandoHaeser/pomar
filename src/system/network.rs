use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

const IF_TYPE_ETHERNET: u32 = 6;
const IF_TYPE_WIFI: u32 = 71;
const REFRESH_FALLBACK: Duration = Duration::from_secs(30);

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    Ethernet,
    Wifi,
    Vpn,
    Other,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Link {
    pub kind: LinkKind,
    pub name: String,
    pub ipv4: Option<String>,
    pub speed_mbps: u64,
    pub speed: String,
    pub metric: u32,
    pub has_gateway: bool,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Ethernet,
    Wifi,
    NoInternet,
    #[default]
    Disconnected,
}

#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct NetworkView {
    pub state: State,
    pub icon: String,
    pub text: String,
    pub primary: Option<Link>,
    pub others: Vec<Link>,
    pub vpn: Option<Link>,
}

pub fn kind_of(if_type: u32, name: &str, description: &str) -> LinkKind {
    let text = format!("{name} {description}").to_ascii_lowercase();
    let tunnel = ["tailscale", "wireguard", "vpn", "wintun", "openvpn", "tap-windows", "zerotier"];
    if tunnel.iter().any(|marker| text.contains(marker)) {
        return LinkKind::Vpn;
    }
    match if_type {
        IF_TYPE_ETHERNET => {
            let virtual_adapter = ["virtual", "vethernet", "hyper-v", "vmware", "virtualbox", "wsl", "loopback"];
            if virtual_adapter.iter().any(|marker| text.contains(marker)) {
                LinkKind::Other
            } else {
                LinkKind::Ethernet
            }
        }
        IF_TYPE_WIFI => LinkKind::Wifi,
        _ => LinkKind::Other,
    }
}

pub fn summarize(links: &[Link], internet: bool) -> NetworkView {
    let mut physical: Vec<Link> = links
        .iter()
        .filter(|l| matches!(l.kind, LinkKind::Ethernet | LinkKind::Wifi) && l.ipv4.is_some())
        .cloned()
        .collect();
    physical.sort_by_key(|l| (!l.has_gateway, l.metric));
    for link in &mut physical {
        link.speed = speed_label(link.speed_mbps);
    }
    let vpn = links.iter().find(|l| l.kind == LinkKind::Vpn && l.ipv4.is_some()).cloned();
    let Some(primary) = physical.first().cloned() else {
        return NetworkView {
            state: State::Disconnected,
            icon: "network-off".into(),
            text: "Not connected".into(),
            primary: None,
            others: Vec::new(),
            vpn,
        };
    };
    let others = physical.into_iter().skip(1).collect();
    let (state, icon, text) = if !internet {
        let kind = if primary.kind == LinkKind::Ethernet { "ethernet-alert" } else { "wifi-alert" };
        (State::NoInternet, kind, "Connected to the network, no internet".to_string())
    } else if primary.kind == LinkKind::Ethernet {
        (State::Ethernet, "ethernet", "Ethernet connected".to_string())
    } else {
        (State::Wifi, "wifi", "Wi-Fi connected".to_string())
    };
    NetworkView { state, icon: icon.into(), text, primary: Some(primary), others, vpn }
}

pub fn speed_label(mbps: u64) -> String {
    if mbps >= 1000 && mbps.is_multiple_of(1000) {
        format!("{} Gbps", mbps / 1000)
    } else if mbps >= 1000 {
        format!("{:.1} Gbps", mbps as f64 / 1000.0)
    } else {
        format!("{mbps} Mbps")
    }
}

static DIRTY: AtomicBool = AtomicBool::new(true);
static CACHE: Mutex<Option<(NetworkView, Instant)>> = Mutex::new(None);
static WATCH: Once = Once::new();

unsafe extern "system" fn interface_changed(
    _context: *const std::ffi::c_void,
    _row: *const windows::Win32::NetworkManagement::IpHelper::MIB_IPINTERFACE_ROW,
    _kind: windows::Win32::NetworkManagement::IpHelper::MIB_NOTIFICATION_TYPE,
) {
    DIRTY.store(true, Ordering::Relaxed);
}

fn watch() {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::IpHelper::NotifyIpInterfaceChange;
    WATCH.call_once(|| unsafe {
        let mut handle = HANDLE::default();
        let _ = NotifyIpInterfaceChange(
            windows::Win32::Networking::WinSock::AF_UNSPEC,
            Some(interface_changed),
            None,
            false,
            &mut handle,
        );
    });
}

pub fn current() -> NetworkView {
    watch();
    let mut cache = CACHE.lock().unwrap();
    let stale = cache.as_ref().is_none_or(|(_, at)| at.elapsed() > REFRESH_FALLBACK);
    if DIRTY.swap(false, Ordering::Relaxed) || stale {
        let view = summarize(&read_links(), has_internet());
        *cache = Some((view, Instant::now()));
    }
    cache.as_ref().map(|(view, _)| view.clone()).unwrap_or_default()
}

fn has_internet() -> bool {
    use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NetworkListManager};
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    unsafe {
        let Ok(manager) = CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL) else {
            return true;
        };
        manager.GetConnectivity().map(|flags| flags.0 & (0x40 | 0x400) != 0).unwrap_or(true)
    }
}

fn read_links() -> Vec<Link> {
    use windows::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, AF_UNSPEC, SOCKADDR_IN};
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 32 * 1024u32;
    let mut buffer: Vec<u8> = vec![0; size as usize];
    unsafe {
        let mut result = GetAdaptersAddresses(
            AF_UNSPEC.0 as u32,
            flags,
            None,
            Some(buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()),
            &mut size,
        );
        if result == 111 {
            buffer = vec![0; size as usize];
            result = GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                flags,
                None,
                Some(buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()),
                &mut size,
            );
        }
        if result != 0 {
            return Vec::new();
        }
        let mut links = Vec::new();
        let mut adapter = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while !adapter.is_null() {
            let a = &*adapter;
            if a.OperStatus == IfOperStatusUp {
                let name = a.FriendlyName.to_string().unwrap_or_default();
                let description = a.Description.to_string().unwrap_or_default();
                let mut ipv4 = None;
                let mut unicast = a.FirstUnicastAddress;
                while !unicast.is_null() {
                    let address = &*unicast;
                    let sockaddr = address.Address.lpSockaddr;
                    if !sockaddr.is_null() && (*sockaddr).sa_family == AF_INET {
                        let v4 = &*(sockaddr as *const SOCKADDR_IN);
                        let octets = v4.sin_addr.S_un.S_addr.to_ne_bytes();
                        if octets[0] != 169 && octets[0] != 127 {
                            ipv4 = Some(format!("{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3]));
                            break;
                        }
                    }
                    unicast = address.Next;
                }
                let speed = a.TransmitLinkSpeed.min(a.ReceiveLinkSpeed.max(a.TransmitLinkSpeed)) / 1_000_000;
                links.push(Link {
                    kind: kind_of(a.IfType, &name, &description),
                    name,
                    ipv4,
                    speed_mbps: if speed == u64::MAX / 1_000_000 { 0 } else { speed },
                    speed: String::new(),
                    metric: a.Ipv4Metric,
                    has_gateway: !a.FirstGatewayAddress.is_null(),
                });
            }
            adapter = a.Next;
        }
        links
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(kind: LinkKind, name: &str, metric: u32, gateway: bool) -> Link {
        Link {
            kind,
            name: name.into(),
            ipv4: Some("192.168.0.10".into()),
            speed_mbps: 1000,
            speed: String::new(),
            metric,
            has_gateway: gateway,
        }
    }

    #[test]
    fn ethernet_wins_over_wifi_by_lowest_metric() {
        let links = [link(LinkKind::Wifi, "Wi-Fi", 40, true), link(LinkKind::Ethernet, "Ethernet", 25, true)];
        let view = summarize(&links, true);
        assert_eq!(view.state, State::Ethernet);
        assert_eq!(view.icon, "ethernet");
        assert_eq!(view.primary.as_ref().unwrap().name, "Ethernet");
        assert_eq!(view.others.len(), 1);
        assert_eq!(view.others[0].name, "Wi-Fi");
        assert_eq!(view.primary.as_ref().map(|l| l.speed.as_str()), Some("1 Gbps"));
    }

    #[test]
    fn wifi_is_primary_when_it_has_the_lower_metric() {
        let links = [link(LinkKind::Wifi, "Wi-Fi", 20, true), link(LinkKind::Ethernet, "Ethernet", 25, true)];
        assert_eq!(summarize(&links, true).state, State::Wifi);
    }

    #[test]
    fn link_without_gateway_never_beats_one_with_gateway() {
        let links = [link(LinkKind::Ethernet, "Ethernet", 5, false), link(LinkKind::Wifi, "Wi-Fi", 40, true)];
        assert_eq!(summarize(&links, true).state, State::Wifi);
    }

    #[test]
    fn connected_without_internet_shows_a_warning() {
        let view = summarize(&[link(LinkKind::Ethernet, "Ethernet", 25, true)], false);
        assert_eq!(view.state, State::NoInternet);
        assert_eq!(view.icon, "ethernet-alert");
        assert!(view.text.contains("no internet"));
        let wifi = summarize(&[link(LinkKind::Wifi, "Wi-Fi", 25, true)], false);
        assert_eq!(wifi.icon, "wifi-alert");
    }

    #[test]
    fn no_physical_link_is_disconnected_and_keeps_vpn_indicator() {
        let view = summarize(&[link(LinkKind::Vpn, "Tailscale", 5, false)], true);
        assert_eq!(view.state, State::Disconnected);
        assert_eq!(view.icon, "network-off");
        assert!(view.vpn.is_some());
        assert!(summarize(&[], true).vpn.is_none());
    }

    #[test]
    fn vpn_is_reported_next_to_a_physical_primary() {
        let links = [link(LinkKind::Ethernet, "Ethernet", 25, true), link(LinkKind::Vpn, "Tailscale", 5, false)];
        let view = summarize(&links, true);
        assert_eq!(view.state, State::Ethernet);
        assert_eq!(view.vpn.unwrap().name, "Tailscale");
        assert!(view.others.is_empty());
    }

    #[test]
    fn adapter_kinds_are_classified_by_type_and_name() {
        assert_eq!(kind_of(6, "Ethernet", "Realtek PCIe GbE"), LinkKind::Ethernet);
        assert_eq!(kind_of(71, "Wi-Fi", "Intel Wi-Fi 6"), LinkKind::Wifi);
        assert_eq!(kind_of(6, "vEthernet (WSL)", "Hyper-V Virtual Ethernet Adapter"), LinkKind::Other);
        assert_eq!(kind_of(53, "Tailscale", "Tailscale Tunnel"), LinkKind::Vpn);
        assert_eq!(kind_of(24, "Loopback", "Software Loopback"), LinkKind::Other);
    }

    #[test]
    fn speed_is_formatted_for_humans() {
        assert_eq!(speed_label(100), "100 Mbps");
        assert_eq!(speed_label(1000), "1 Gbps");
        assert_eq!(speed_label(2500), "2.5 Gbps");
    }

    #[test]
    fn live_read_does_not_panic() {
        let view = current();
        assert!(!view.icon.is_empty());
    }
}
