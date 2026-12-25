//! This computer's own network ports.

use netdev::interface::types::InterfaceType;
use serde::Serialize;
use workstation_link::discovery::Place;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// First, because it is preferred.
    Ethernet,
    Wifi,
}
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub index: u32,
    pub kind: Kind,
    pub name: String,
    pub hardware: String,
    /// A cable or network is connected.
    pub up: bool,
    #[serde(skip)]
    pub v4: Vec<std::net::Ipv4Addr>,
    #[serde(skip)]
    pub v6: bool,
}

/// Ports made by software, such as a VPN's or a virtual machine's, aren't searched.
fn is_virtual(hardware: &str) -> bool {
    let hardware = hardware.to_lowercase();
    ["virtual", "vpn", "hyper-v", "tap-", "wintun", "wireguard", "tunnel", "bluetooth", "loopback", "vmware", "npcap", "tailscale", "zerotier"].iter().any(|word| hardware.contains(word))
}

pub fn list() -> Vec<Port> {
    // Tests use the virtual cable to WSL.
    let all = std::env::var_os("WORKSTATION_VIRTUAL_PORTS").is_some();
    let mut ports: Vec<Port> = netdev::get_interfaces()
        .into_iter()
        .filter(|port| !port.is_loopback())
        .filter_map(|port| {
            let kind = match port.if_type {
                InterfaceType::Wireless80211 => Kind::Wifi,
                InterfaceType::Ethernet | InterfaceType::GigabitEthernet | InterfaceType::FastEthernetT => Kind::Ethernet,
                _ => return None,
            };
            let name = port.friendly_name.clone().unwrap_or_else(|| port.name.clone());
            let hardware = port.description.clone().unwrap_or_else(|| name.clone());
            let real = !is_virtual(&hardware) && !is_virtual(&name) && (cfg!(windows) || port.is_physical());
            (real || all).then(|| Port { index: port.index, kind, name, hardware, up: port.is_oper_up(), v4: port.ipv4_addrs(), v6: port.has_ipv6() })
        })
        .collect();
    ports.sort_by_key(|port| (port.kind, !port.up, port.index));
    ports
}

impl Port {
    pub fn place(&self) -> Place {
        Place { interface: self.index, v4: self.v4.clone(), v6: self.v6 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_ports_are_left_out() {
        for name in ["Hyper-V Virtual Ethernet Adapter", "TAP-Windows Adapter V9", "WireGuard Tunnel", "Bluetooth Device (Personal Area Network)"] {
            assert!(is_virtual(name), "{name}");
        }
        for name in ["Realtek PCIe 2.5GbE Family Controller", "Intel(R) Wi-Fi 7 BE200 320MHz", "ASIX USB to Gigabit Ethernet Family Adapter"] {
            assert!(!is_virtual(name), "{name}");
        }
        println!("{:#?}", list());
    }
}
