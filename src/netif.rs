//! Netzwerkschnittstellen des Hosts auflisten (für Multi-LAN-Dropdowns).
//! Nutzt getifaddrs(3) via libc – liefert (Name, IPv4/IPv6-Adresse) pro Interface.

use std::net::IpAddr;

/// Interface-Name und Adresse (eine Zeile pro Adresse).
#[derive(Debug, Clone, serde::Serialize)]
pub struct NetIf {
    pub name: String,
    pub addr: String,
    /// Präfixlänge aus der Netzmaske (z. B. 24), falls bekannt.
    pub prefix: Option<u8>,
    /// Art der Schnittstelle: "wired" (LAN), "wireless" (WLAN), "virtual"
    /// (Bridge, Docker, VPN …) oder "loopback".
    pub kind: IfKind,
}

/// Art einer Netzwerkschnittstelle (für Anzeige und WLAN-taugliche Timeouts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IfKind {
    Wired,
    Wireless,
    Virtual,
    Loopback,
}

/// Ermittelt die Art einer Schnittstelle über sysfs (/sys/class/net/<name>):
/// `wireless`/`phy80211` = WLAN, fehlendes `device` = virtuell. Ohne sysfs
/// (z. B. eingeschränkter Container) entscheidet der Name (wl*, wlan*, ath* …).
/// `NETIF_KINDS` (z. B. `eth1=wireless,usb0=wired`) überschreibt die Erkennung,
/// falls ein Treiber sich nicht als WLAN zu erkennen gibt.
pub fn kind_of(name: &str) -> IfKind {
    if let Some(k) = crate::appcfg::var("NETIF_KINDS")
        .ok()
        .and_then(|v| kind_override(&v, name))
    {
        return k;
    }
    kind_from(name, std::path::Path::new("/sys/class/net"))
}

fn kind_override(spec: &str, name: &str) -> Option<IfKind> {
    spec.split(',').find_map(|e| {
        let (n, k) = e.split_once('=')?;
        if n.trim() != name {
            return None;
        }
        match k.trim().to_ascii_lowercase().as_str() {
            "wireless" | "wlan" | "wifi" => Some(IfKind::Wireless),
            "wired" | "lan" | "ethernet" => Some(IfKind::Wired),
            "virtual" => Some(IfKind::Virtual),
            _ => None,
        }
    })
}

fn kind_from(name: &str, sysfs: &std::path::Path) -> IfKind {
    if name == "lo" {
        return IfKind::Loopback;
    }
    // Name darf keine Pfadbestandteile enthalten (kommt aus getifaddrs, trotzdem prüfen)
    if name.is_empty() || name.contains('/') || name.contains("..") {
        return IfKind::Virtual;
    }
    let dir = sysfs.join(name);
    if dir.exists() {
        if dir.join("wireless").exists() || dir.join("phy80211").exists() {
            return IfKind::Wireless;
        }
        if !dir.join("device").exists() {
            // Bridges, veth, tun/tap, docker0, wg0 … (kein physisches Gerät);
            // typische WLAN-Namen (wlan0 …) gelten trotzdem als WLAN
            return if kind_by_name(name) == IfKind::Wireless {
                IfKind::Wireless
            } else {
                IfKind::Virtual
            };
        }
        return IfKind::Wired;
    }
    kind_by_name(name)
}

/// Rückfall ohne sysfs: typische Linux-Namen.
fn kind_by_name(name: &str) -> IfKind {
    const WIRELESS: [&str; 5] = ["wl", "ath", "ra", "wifi", "mlan"];
    const VIRTUAL: [&str; 11] = [
        "docker",
        "br-",
        "veth",
        "virbr",
        "tun",
        "tap",
        "wg",
        "vmnet",
        "zt",
        "tailscale",
        "cni",
    ];
    if WIRELESS.iter().any(|p| name.starts_with(p)) {
        IfKind::Wireless
    } else if VIRTUAL.iter().any(|p| name.starts_with(p)) {
        IfKind::Virtual
    } else {
        IfKind::Wired
    }
}

/// Alle Interfaces mit Adressen (lo eingeschlossen, für Tests/Dokumentation).
pub fn list() -> Vec<NetIf> {
    let mut out = Vec::new();
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return out;
        }
        let mut cur = head;
        while !cur.is_null() {
            let ifa = &*cur;
            if !ifa.ifa_addr.is_null() {
                let family = (*ifa.ifa_addr).sa_family as i32;
                let name = std::ffi::CStr::from_ptr(ifa.ifa_name)
                    .to_string_lossy()
                    .to_string();
                let ip = match family {
                    libc::AF_INET => {
                        let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                        // s_addr liegt in Network-Byteorder vor
                        Some(IpAddr::V4(u32::from_be(sa.sin_addr.s_addr).into()))
                    }
                    libc::AF_INET6 => {
                        let sa = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                        Some(IpAddr::V6(sa.sin6_addr.s6_addr.into()))
                    }
                    _ => None,
                };
                if let Some(ip) = ip {
                    let prefix = netmask_prefix(ifa.ifa_netmask, family);
                    let kind = if ip.is_loopback() {
                        IfKind::Loopback
                    } else {
                        kind_of(&name)
                    };
                    out.push(NetIf {
                        name,
                        addr: ip.to_string(),
                        prefix,
                        kind,
                    });
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(head);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.addr.cmp(&b.addr)));
    out
}

/// Präfixlänge aus einer sockaddr-Netzmaske (gezählte Einsen).
unsafe fn netmask_prefix(mask: *const libc::sockaddr, family: i32) -> Option<u8> {
    if mask.is_null() {
        return None;
    }
    match family {
        libc::AF_INET => {
            let sa = &*(mask as *const libc::sockaddr_in);
            Some(u32::from_be(sa.sin_addr.s_addr).count_ones() as u8)
        }
        libc::AF_INET6 => {
            let sa = &*(mask as *const libc::sockaddr_in6);
            Some(
                sa.sin6_addr
                    .s6_addr
                    .iter()
                    .map(|b| b.count_ones())
                    .sum::<u32>() as u8,
            )
        }
        _ => None,
    }
}

/// Lokale IPv4-Netze (ohne Loopback): (Schnittstelle, eigene Adresse, Präfix, Art).
pub fn v4_nets() -> Vec<(String, std::net::Ipv4Addr, u8, IfKind)> {
    list()
        .into_iter()
        .filter_map(|n| {
            let a: std::net::Ipv4Addr = n.addr.parse().ok()?;
            let p = n.prefix?;
            if a.is_loopback() || n.kind == IfKind::Loopback || p > 32 {
                return None;
            }
            Some((n.name, a, p, n.kind))
        })
        .collect()
}

/// Über welche lokale Schnittstelle liegt `ip` direkt erreichbar (gleiches
/// Subnetz)? Bei mehreren Treffern gewinnt das längste Präfix.
pub fn iface_for(
    ip: IpAddr,
    nets: &[(String, std::net::Ipv4Addr, u8, IfKind)],
) -> Option<(String, IfKind)> {
    let IpAddr::V4(v4) = ip else { return None };
    let a = u32::from(v4);
    nets.iter()
        .filter(|(_, own, p, _)| {
            let mask = if *p == 0 {
                0
            } else {
                u32::MAX << (32 - *p as u32)
            };
            a & mask == u32::from(*own) & mask
        })
        .max_by_key(|(_, _, p, _)| *p)
        .map(|(n, _, _, k)| (n.clone(), *k))
}

/// Läuft der Verkehr zu `ip` über WLAN? Mit gewählter Schnittstelle zählt
/// deren Art, sonst die Schnittstelle des passenden lokalen Subnetzes.
pub fn via_wireless(
    ip: IpAddr,
    iface: Option<&str>,
    nets: &[(String, std::net::Ipv4Addr, u8, IfKind)],
) -> bool {
    match iface {
        Some(name) => kind_of(name) == IfKind::Wireless,
        None => iface_for(ip, nets).is_some_and(|(_, k)| k == IfKind::Wireless),
    }
}

/// Gibt es eine Schnittstelle mit diesem Namen?
pub fn exists(name: &str) -> bool {
    list().iter().any(|i| i.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_loopback() {
        let list = list();
        assert!(list.iter().any(|i| i.name == "lo" && i.addr == "127.0.0.1"));
        let lo4 = list
            .iter()
            .find(|i| i.name == "lo" && i.addr == "127.0.0.1")
            .unwrap();
        assert_eq!(lo4.prefix, Some(8));
        assert!(exists("lo"));
        assert!(!exists("gibt-es-nicht0"));
        assert_eq!(lo4.kind, IfKind::Loopback);
    }

    #[test]
    fn kind_from_sysfs_and_names() {
        let dir = std::env::temp_dir().join(format!("netif-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("wlp2s0/wireless")).unwrap();
        std::fs::create_dir_all(dir.join("wlp2s0/device")).unwrap();
        std::fs::create_dir_all(dir.join("enp3s0/device")).unwrap();
        std::fs::create_dir_all(dir.join("docker0")).unwrap();
        std::fs::create_dir_all(dir.join("mywifi/phy80211")).unwrap();
        assert_eq!(kind_from("wlp2s0", &dir), IfKind::Wireless);
        assert_eq!(kind_from("mywifi", &dir), IfKind::Wireless);
        assert_eq!(kind_from("enp3s0", &dir), IfKind::Wired);
        assert_eq!(kind_from("docker0", &dir), IfKind::Virtual);
        assert_eq!(kind_from("lo", &dir), IfKind::Loopback);
        // ohne sysfs-Eintrag: Namensregeln
        assert_eq!(kind_from("wlan0", &dir), IfKind::Wireless);
        assert_eq!(kind_from("eth0", &dir), IfKind::Wired);
        assert_eq!(kind_from("br-1a2b", &dir), IfKind::Virtual);
        assert_eq!(kind_from("../x", &dir), IfKind::Virtual);
        assert_eq!(
            kind_override("eth1=wireless, usb0=LAN", "eth1"),
            Some(IfKind::Wireless)
        );
        assert_eq!(
            kind_override("eth1=wireless, usb0=LAN", "usb0"),
            Some(IfKind::Wired)
        );
        assert_eq!(kind_override("eth1=wireless", "eth2"), None);
        assert_eq!(kind_override("eth1=quatsch", "eth1"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn iface_for_picks_matching_subnet() {
        let nets = vec![
            (
                "eth0".to_string(),
                "192.168.1.10".parse().unwrap(),
                24,
                IfKind::Wired,
            ),
            (
                "wlan0".to_string(),
                "192.168.50.23".parse().unwrap(),
                24,
                IfKind::Wireless,
            ),
        ];
        let w: IpAddr = "192.168.50.99".parse().unwrap();
        let e: IpAddr = "192.168.1.200".parse().unwrap();
        let r: IpAddr = "10.9.9.9".parse().unwrap();
        assert_eq!(
            iface_for(w, &nets),
            Some(("wlan0".into(), IfKind::Wireless))
        );
        assert_eq!(iface_for(e, &nets), Some(("eth0".into(), IfKind::Wired)));
        assert_eq!(iface_for(r, &nets), None);
        assert!(via_wireless(w, None, &nets));
        assert!(!via_wireless(e, None, &nets));
    }
}
