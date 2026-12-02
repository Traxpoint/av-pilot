//! Netzwerkschnittstellen des Hosts auflisten (für Multi-LAN-Dropdowns).
//! Nutzt getifaddrs(3) via libc – liefert (Name, IPv4/IPv6-Adresse) pro Interface.

use std::net::IpAddr;

/// Interface-Name und Adresse (eine Zeile pro Adresse).
#[derive(Debug, Clone, serde::Serialize)]
pub struct NetIf {
    pub name: String,
    pub addr: String,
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
                    out.push(NetIf { name, addr: ip.to_string() });
                }
            }
            cur = ifa.ifa_next;
        }
        libc::freeifaddrs(head);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.addr.cmp(&b.addr)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_loopback() {
        let list = list();
        assert!(list.iter().any(|i| i.name == "lo" && i.addr == "127.0.0.1"));
    }
}
