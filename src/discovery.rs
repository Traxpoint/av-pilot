//! Netzwerk-Discovery: findet SSH-/Telnet-/RDP-/VNC-Dienste im Subnetz.
//! Nur für Admins (Netzwerkscans sind eine privilegierte Aktion).

use std::net::IpAddr;
use std::time::Duration;

use anyhow::{bail, Result};
use serde::Serialize;
use std::sync::Arc;
use tokio::net::TcpSocket;
use tokio::sync::Semaphore;

const MAX_HOSTS: usize = 1024;
const CONNECT_TIMEOUT_MS: u64 = 400;
const BANNER_TIMEOUT_MS: u64 = 600;
/// WLAN: Energiesparmodus und Funkzugriff kosten oft 100–500 ms je Paket
const CONNECT_TIMEOUT_WLAN_MS: u64 = 1500;
const BANNER_TIMEOUT_WLAN_MS: u64 = 1200;
const CONCURRENCY: usize = 128;

#[derive(Debug, Clone, Serialize)]
pub struct DiscoveryHit {
    pub host: String,
    pub port: u16,
    pub banner: Option<String>,
}

/// Ziel-Angabe parsen: CIDR (a.b.c.d/24), einzelne IP/Host, Bereich
/// (a.b.c.d-a.b.c.e oder a.b.c.d-e mit Suffix). Mehrere Angaben (z. B. LAN-
/// und WLAN-Subnetz) durch Komma, Semikolon oder Leerzeichen getrennt.
/// Max. MAX_HOSTS Adressen insgesamt, doppelte Adressen nur einmal.
pub fn parse_targets(input: &str) -> Result<Vec<IpAddr>> {
    // Leerzeichen um Bereichs-Bindestriche entfernen ("a - b" ist ein Bereich)
    let mut norm = input.trim().to_string();
    while norm.contains(" -") || norm.contains("- ") {
        norm = norm.replace(" -", "-").replace("- ", "-");
    }
    let parts: Vec<&str> = norm
        .split([',', ';', ' ', '\n', '\t'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() <= 1 {
        return parse_one(input);
    }
    if parts.len() > 16 {
        bail!("Zu viele Zielangaben (max. 16)");
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for p in parts {
        for ip in parse_one(p)? {
            if seen.insert(ip) {
                out.push(ip);
            }
        }
        if out.len() > MAX_HOSTS {
            bail!("Zu viele Adressen (max. {MAX_HOSTS} insgesamt)");
        }
    }
    Ok(out)
}

/// Eine einzelne Zielangabe (CIDR, Bereich oder Adresse).
fn parse_one(input: &str) -> Result<Vec<IpAddr>> {
    let input = input.trim();
    if input.is_empty() {
        bail!("Ziel darf nicht leer sein");
    }
    // CIDR
    if let Some((base, prefix)) = input.split_once('/') {
        let base: IpAddr = base.parse().map_err(|_| anyhow_ip(base))?;
        let prefix: u8 = prefix.parse().map_err(|_| anyhow_ip(prefix))?;
        let addrs = cidr_hosts(base, prefix)?;
        if addrs.len() > MAX_HOSTS {
            bail!("Zu viele Adressen (max. {MAX_HOSTS}, CIDR zu groß)");
        }
        return Ok(addrs);
    }
    // Bereich mit '-'
    if let Some((start, end)) = input.split_once('-') {
        let start_ip: IpAddr = start.trim().parse().map_err(|_| anyhow_ip(start))?;
        let end_ip: IpAddr = if end.contains('.') || end.contains(':') {
            end.trim().parse().map_err(|_| anyhow_ip(end))?
        } else {
            // Suffix-Form: 192.168.1.10-50 → letztes Oktett ersetzen
            match start_ip {
                IpAddr::V4(v4) => {
                    let suffix: u8 = end.trim().parse().map_err(|_| anyhow_ip(end))?;
                    IpAddr::V4(std::net::Ipv4Addr::new(
                        v4.octets()[0],
                        v4.octets()[1],
                        v4.octets()[2],
                        suffix,
                    ))
                }
                _ => bail!("Suffix-Bereiche nur bei IPv4"),
            }
        };
        let addrs = range_hosts(start_ip, end_ip)?;
        if addrs.len() > MAX_HOSTS {
            bail!("Zu viele Adressen (max. {MAX_HOSTS})");
        }
        return Ok(addrs);
    }
    // Einzelne Adresse
    let ip: IpAddr = input.parse().map_err(|_| anyhow_ip(input))?;
    Ok(vec![ip])
}

fn anyhow_ip(s: &str) -> anyhow::Error {
    anyhow::anyhow!("Ungültige Adresse: {s}")
}

fn cidr_hosts(base: IpAddr, prefix: u8) -> Result<Vec<IpAddr>> {
    match base {
        IpAddr::V4(base) => {
            if prefix > 32 {
                bail!("Ungültige Präfix-Länge");
            }
            let host_bits = 32 - prefix;
            let count = 1u64 << host_bits;
            let base_u = u32::from(base);
            let mask = if prefix == 0 {
                0
            } else {
                u32::MAX << host_bits
            };
            let network = base_u & mask;
            let mut out = Vec::new();
            // Netz- und Broadcast-Adresse überspringen (außer /31, /32)
            let skip = if host_bits >= 2 { 1 } else { 0 };
            for i in skip..(count - skip).min(1 << 16) {
                out.push(IpAddr::V4((network + i as u32).into()));
                if out.len() > MAX_HOSTS {
                    bail!("Zu viele Adressen (max. {MAX_HOSTS})");
                }
            }
            Ok(out)
        }
        IpAddr::V6(_) => bail!("IPv6-Subnets werden nicht unterstützt"),
    }
}

fn range_hosts(start: IpAddr, end: IpAddr) -> Result<Vec<IpAddr>> {
    match (start, end) {
        (IpAddr::V4(s), IpAddr::V4(e)) => {
            let (s, e) = (u32::from(s), u32::from(e));
            if e < s {
                bail!("Bereichsende liegt vor dem Anfang");
            }
            if (e - s) as usize >= MAX_HOSTS {
                bail!("Zu viele Adressen (max. {MAX_HOSTS})");
            }
            Ok((s..=e).map(|i| IpAddr::V4(i.into())).collect())
        }
        _ => bail!("Bereiche nur bei IPv4"),
    }
}

/// Erzeugt einen TCP-Socket passend zur Adressfamilie, optional per
/// an eine Schnittstelle gebunden (Multi-LAN, siehe netif::bind_tcp).
fn new_socket(ip: IpAddr, iface: Option<&str>) -> std::io::Result<TcpSocket> {
    let sock = match ip {
        IpAddr::V4(_) => TcpSocket::new_v4()?,
        IpAddr::V6(_) => TcpSocket::new_v6()?,
    };
    if let Some(dev) = iface {
        crate::netif::bind_tcp(&sock, dev, ip.is_ipv6())?;
    }
    Ok(sock)
}

/// Prüft vor dem Scan, ob die Bindung an die Schnittstelle überhaupt klappt
/// (sonst würde jeder Probe still scheitern und der Scan „0 Treffer“ melden).
pub fn check_interface(iface: &str, sample: IpAddr) -> Result<()> {
    new_socket(sample, Some(iface))
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!("Schnittstelle {iface} kann nicht gebunden werden: {e}"))
}

/// Scannt alle Ziele parallel (Semaphore) mit kurzen Timeouts; liest optional
/// ein Banner (z. B. SSH-Versionszeile) zur Identifikation. Mit `iface`
/// laufen alle Proben über diese Schnittstelle.
pub async fn scan(
    targets: Vec<IpAddr>,
    ports: Vec<u16>,
    iface: Option<String>,
) -> Vec<DiscoveryHit> {
    let sem = Arc::new(Semaphore::new(CONCURRENCY));
    let nets = crate::netif::v4_nets();
    let iface: Option<Arc<str>> = iface.map(Arc::from);
    let mut tasks = Vec::new();
    for ip in targets {
        // Ziele hinter einer WLAN-Schnittstelle bekommen längere Timeouts
        let wlan = crate::netif::via_wireless(ip, iface.as_deref(), &nets);
        for port in ports.clone() {
            let sem = sem.clone();
            let iface = iface.clone();
            tasks.push(tokio::spawn(async move {
                let _permit = sem.acquire().await.ok()?;
                probe(ip, port, iface.as_deref(), wlan).await
            }));
        }
    }
    let mut hits = Vec::new();
    for t in tasks {
        if let Ok(Some(hit)) = t.await {
            hits.push(hit);
        }
    }
    hits.sort_by(|a, b| a.host.cmp(&b.host).then(a.port.cmp(&b.port)));
    hits
}

async fn probe(ip: IpAddr, port: u16, iface: Option<&str>, wlan: bool) -> Option<DiscoveryHit> {
    let addr = std::net::SocketAddr::new(ip, port);
    let sock = new_socket(ip, iface).ok()?;
    let (connect_ms, banner_ms) = if wlan {
        (CONNECT_TIMEOUT_WLAN_MS, BANNER_TIMEOUT_WLAN_MS)
    } else {
        (CONNECT_TIMEOUT_MS, BANNER_TIMEOUT_MS)
    };
    let mut stream = tokio::time::timeout(Duration::from_millis(connect_ms), sock.connect(addr))
        .await
        .ok()?
        .ok()?;
    // Banner (optional): SSH-Server senden sofort eine Versionszeile
    let mut buf = vec![0u8; 128];
    let banner = match tokio::time::timeout(
        Duration::from_millis(banner_ms),
        tokio::io::AsyncReadExt::read(&mut stream, &mut buf),
    )
    .await
    {
        Ok(Ok(n)) if n > 0 => {
            let text = String::from_utf8_lossy(&buf[..n]).trim().to_string();
            // Steuerzeichen entfernen, kurz halten
            let clean: String = text
                .chars()
                .filter(|c| !c.is_control() || *c == ' ')
                .take(120)
                .collect();
            if clean.is_empty() {
                None
            } else {
                Some(clean)
            }
        }
        _ => None,
    };
    Some(DiscoveryHit {
        host: ip.to_string(),
        port,
        banner,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_and_cidr() {
        assert_eq!(parse_targets("192.168.1.5").unwrap().len(), 1);
        let net = parse_targets("192.168.1.0/30").unwrap();
        assert_eq!(net.len(), 2); // .1 und .2 (Netz/Broadcast ausgenommen)
        assert_eq!(net[0].to_string(), "192.168.1.1");
        assert_eq!(net[1].to_string(), "192.168.1.2");
        let host = parse_targets("10.0.0.7/32").unwrap();
        assert_eq!(host.len(), 1);
    }

    #[test]
    fn parse_ranges() {
        let r = parse_targets("192.168.1.10-192.168.1.12").unwrap();
        assert_eq!(r.len(), 3);
        let suffix = parse_targets("192.168.1.10-12").unwrap();
        assert_eq!(suffix.len(), 3);
        assert_eq!(suffix[2].to_string(), "192.168.1.12");
        assert!(parse_targets("192.168.1.12-10").is_err());
    }

    #[test]
    fn bind_unknown_interface_fails() {
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        assert!(check_interface("gibt-es-nicht0", ip).is_err());
    }

    #[tokio::test]
    async fn scan_bound_to_loopback_finds_listener() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let hits = scan(vec![ip], vec![port], Some("lo".into())).await;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].port, port);
    }

    #[test]
    fn parse_multiple_targets() {
        // LAN- und WLAN-Subnetz zusammen
        let both = parse_targets("192.168.1.0/30, 192.168.50.0/30").unwrap();
        assert_eq!(both.len(), 4);
        assert_eq!(both[2].to_string(), "192.168.50.1");
        // Duplikate nur einmal, Semikolon/Leerzeichen als Trenner
        let dup = parse_targets("10.0.0.1; 10.0.0.1 10.0.0.2").unwrap();
        assert_eq!(
            parse_targets("192.168.1.10 - 192.168.1.12").unwrap().len(),
            3
        );
        assert_eq!(dup.len(), 2);
        // Summe über 1024 Adressen wird abgelehnt
        assert!(parse_targets("10.0.0.0/23, 10.0.4.0/23, 10.0.8.0/24").is_err());
        assert!(parse_targets("10.0.0.1, keine-ip").is_err());
    }

    #[test]
    fn parse_rejects_invalid_and_too_large() {
        assert!(parse_targets("").is_err());
        assert!(parse_targets("keine-ip").is_err());
        assert!(parse_targets("10.0.0.0/16").is_err()); // > 1024 Hosts
        assert!(parse_targets("192.168.0.0-192.168.5.0").is_err()); // 1281 Hosts > 1024
        assert!(parse_targets("10.0.0.0/33").is_err());
    }
}
