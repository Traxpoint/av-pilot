//! TFTP-Server (RFC 1350, read-only) für Firmware-Distribution an AV-Geräte.
//!
//! - Nur RRQ (Lesen): WRQ wird mit ERROR "write not allowed" abgelehnt
//! - Octet-Mode, blksize (8–1428) und tsize-Option (RFC 2348/2349)
//! - Dateien über 65535 Blöcke: Blocknummer läuft auf 0 über und zählt weiter
//! - Pro Session eigener UDP-Socket (eigene TID), Timeout + bis zu 5 Retransmits
//! - Subnet-Allowlist (CIDR), Audit-Eintrag pro Download
//! - Pfade: <typ>/<version>/<datei> oder <typ>/current/<datei> (current-Pointer)

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::net::UdpSocket;

use crate::models::FirmwareFile;
use crate::state::AppState;

/// Größte Datei: dieselbe Grenze wie beim Firmware-Upload (vorher 256 MB, Upload 512 MB).
const MAX_FILE_BYTES: usize = crate::FIRMWARE_MAX_BYTES as usize;
const TIMEOUT_MS: u64 = 700;
const MAX_RETRIES: u32 = 5;
/// Gleichzeitige Übertragungen gesamt / pro Client-IP. UDP-Absender lassen sich
/// fälschen; ohne Grenze könnte jeder im erlaubten Netz beliebig viele
/// Sessions starten (Speicher, Threads, Reflexion an fremde Adressen).
const MAX_SESSIONS: usize = 32;
const MAX_SESSIONS_PER_IP: usize = 4;

static SESSIONS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<IpAddr, usize>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Platz für eine Übertragung; wird beim Drop wieder freigegeben.
struct SessionSlot(IpAddr);

impl SessionSlot {
    fn acquire(ip: IpAddr) -> Option<Self> {
        let mut m = SESSIONS.lk();
        let total: usize = m.values().sum();
        let mine = m.get(&ip).copied().unwrap_or(0);
        if total >= MAX_SESSIONS || mine >= MAX_SESSIONS_PER_IP {
            return None;
        }
        m.insert(ip, mine + 1);
        Some(Self(ip))
    }
}

impl Drop for SessionSlot {
    fn drop(&mut self) {
        let mut m = SESSIONS.lk();
        if let Some(n) = m.get_mut(&self.0) {
            *n -= 1;
            if *n == 0 {
                m.remove(&self.0);
            }
        }
    }
}

/// CIDR-Match: liegt die IP innerhalb von base/prefix?
pub fn ip_in_cidr(ip: IpAddr, base: IpAddr, prefix: u8) -> bool {
    match (ip, base) {
        (IpAddr::V4(ip), IpAddr::V4(base)) => {
            if prefix > 32 {
                return false;
            }
            let host_bits = 32 - prefix;
            let mask = if prefix == 0 {
                0
            } else {
                u32::MAX << host_bits
            };
            (u32::from(ip) & mask) == (u32::from(base) & mask)
        }
        (IpAddr::V6(ip), IpAddr::V6(base)) => {
            if prefix > 128 {
                return false;
            }
            let host_bits = 128 - prefix;
            let mask = if prefix == 0 {
                0
            } else {
                u128::MAX << host_bits
            };
            (u128::from(ip) & mask) == (u128::from(base) & mask)
        }
        _ => false,
    }
}

/// Allowlist aus Umgebungsvariable TFTP_ALLOW (Default: private Netze).
fn allowlist() -> Vec<(IpAddr, u8)> {
    let raw = crate::appcfg::var("TFTP_ALLOW")
        .unwrap_or_else(|_| "192.168.0.0/16,10.0.0.0/8,172.16.0.0/12".to_string());
    raw.split(',')
        .filter_map(|s| {
            let (base, prefix) = s.trim().split_once('/')?;
            Some((base.parse().ok()?, prefix.parse().ok()?))
        })
        .collect()
}

fn allowed(ip: IpAddr, list: &[(IpAddr, u8)]) -> bool {
    list.iter()
        .any(|(base, prefix)| ip_in_cidr(ip, *base, *prefix))
}

/// Dateiname im RRQ validieren (gleiche Regeln wie im Repository).
fn valid_part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.() ".contains(c))
}

/// Repository-Pfad auflösen: <typ>/<version|current>/<datei>.
pub fn resolve_firmware(
    state: &AppState,
    path: &str,
) -> Option<(FirmwareFile, std::path::PathBuf)> {
    let mut parts = path.split('/');
    let (Some(typ), Some(version), Some(filename), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    if !valid_part(typ) || !valid_part(version) || !valid_part(filename) {
        return None;
    }
    let store = state.store.rd();
    let rec = if version == "current" {
        store
            .firmware
            .iter()
            .find(|f| f.device_type == typ && f.is_current && f.filename == filename)
    } else {
        store
            .firmware
            .iter()
            .find(|f| f.device_type == typ && f.version == version && f.filename == filename)
    }?;
    let path = state
        .data_dir
        .join("firmware")
        .join(&rec.device_type)
        .join(&rec.version)
        .join(&rec.filename);
    Some((rec.clone(), path))
}

/// RRQ-Paket zerlegen: Dateiname, Modus, Optionen (blksize, tsize).
/// Leseanfrage: Dateiname, Modus, Optionen (Name, Wert).
type Rrq = (String, String, Vec<(String, String)>);

pub fn parse_rrq(data: &[u8]) -> Option<Rrq> {
    if data.len() < 4 || data[0] != 0 || data[1] != 1 {
        return None;
    }
    let mut parts = data[2..].split(|b| *b == 0).filter(|p| !p.is_empty());
    let filename = String::from_utf8(parts.next()?.to_vec()).ok()?;
    let mode = String::from_utf8(parts.next()?.to_vec())
        .ok()?
        .to_lowercase();
    let mut options = Vec::new();
    while let (Some(k), Some(v)) = (parts.next(), parts.next()) {
        options.push((
            String::from_utf8_lossy(k).to_lowercase(),
            String::from_utf8_lossy(v).to_string(),
        ));
    }
    Some((filename, mode, options))
}

pub fn data_packet(block: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0, 3, (block >> 8) as u8, block as u8];
    out.extend_from_slice(payload);
    out
}

pub fn error_packet(code: u16, msg: &str) -> Vec<u8> {
    let mut out = vec![0, 5, (code >> 8) as u8, code as u8];
    out.extend_from_slice(msg.as_bytes());
    out.push(0);
    out
}

fn ack_block(data: &[u8]) -> Option<u16> {
    if data.len() == 4 && data[0] == 0 && data[1] == 4 {
        Some(((data[2] as u16) << 8) | data[3] as u16)
    } else {
        None
    }
}

/// TFTP-Server auf einem bereits gebundenen Socket betreiben (Task); läuft, bis
/// der Task abgebrochen wird (Dienst in der Firmware-Ablage ausgeschaltet, siehe
/// `fwsvc`). Laufende Übertragungen haben eigene Sockets und laufen zu Ende.
///
/// `device`: Schnittstelle der Instanz; Übertragungs-Sockets binden an dieselbe
/// Adresse und Schnittstelle, damit Antworten das richtige LAN verlassen.
pub async fn run(
    state: Arc<AppState>,
    sock: UdpSocket,
    device: Option<String>,
) -> anyhow::Result<()> {
    let local_ip = sock
        .local_addr()
        .map(|a| a.ip())
        .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    if let Ok(addr) = sock.local_addr() {
        match &device {
            Some(d) => tracing::info!("TFTP-Server (read-only) läuft auf udp://{addr} ({d})"),
            None => tracing::info!("TFTP-Server (read-only) läuft auf udp://{addr}"),
        }
    }
    let list = allowlist();
    let mut buf = vec![0u8; 2048];
    loop {
        let (n, peer) = match sock.recv_from(&mut buf).await {
            Ok(v) => v,
            Err(_) => {
                // dauerhafter Empfangsfehler: nicht ohne Pause kreisen
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        let data = &buf[..n];
        // WRQ und alles andere außer RRQ ablehnen
        if data.len() >= 2 && data[0] == 0 && data[1] == 2 {
            let _ = sock
                .send_to(&error_packet(4, "write not allowed"), peer)
                .await;
            continue;
        }
        let Some((filename, mode, options)) = parse_rrq(data) else {
            continue;
        };
        if !allowed(peer.ip(), &list) {
            let _ = sock.send_to(&error_packet(2, "not allowed"), peer).await;
            continue;
        }
        if mode != "octet" {
            let _ = sock
                .send_to(&error_packet(4, "only octet mode"), peer)
                .await;
            continue;
        }
        let Some(slot) = SessionSlot::acquire(peer.ip()) else {
            let _ = sock
                .send_to(&error_packet(0, "too many transfers"), peer)
                .await;
            continue;
        };
        let state = state.clone();
        let device = device.clone();
        tokio::spawn(async move {
            let _slot = slot;
            if let Err(e) = handle_rrq(state, peer, filename, options, local_ip, device).await {
                tracing::debug!("TFTP-Session {peer}: {e}");
            }
        });
    }
}

async fn handle_rrq(
    state: Arc<AppState>,
    peer: SocketAddr,
    filename: String,
    options: Vec<(String, String)>,
    local_ip: std::net::IpAddr,
    device: Option<String>,
) -> anyhow::Result<()> {
    // Eigener Socket je Übertragung (TFTP-TID), an Adresse/Schnittstelle der Instanz
    let sock = crate::fwsvc::bind_udp(SocketAddr::new(local_ip, 0), device.as_deref())?;
    let Some((rec, path)) = resolve_firmware(&state, &filename) else {
        sock.send_to(&error_packet(1, "file not found"), peer)
            .await?;
        return Ok(());
    };
    // Datei blockweise lesen statt komplett in den Speicher
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(_) => {
            sock.send_to(&error_packet(3, "file unreadable"), peer)
                .await?;
            return Ok(());
        }
    };
    let total = match file.metadata() {
        Ok(m) if m.len() as usize <= MAX_FILE_BYTES => m.len() as usize,
        _ => {
            sock.send_to(&error_packet(3, "file unreadable"), peer)
                .await?;
            return Ok(());
        }
    };
    // Optionen: blksize (8–1428) und tsize
    let mut blksize = 512usize;
    let mut oack = false;
    let mut oack_opts: Vec<(String, String)> = Vec::new();
    for (k, v) in &options {
        match k.as_str() {
            "blksize" => {
                if let Ok(n) = v.parse::<usize>() {
                    blksize = n.clamp(8, 1428);
                    oack = true;
                    oack_opts.push(("blksize".to_string(), blksize.to_string()));
                }
            }
            "tsize" => {
                oack = true;
                oack_opts.push(("tsize".to_string(), total.to_string()));
            }
            _ => {}
        }
    }
    crate::audit::log(
        &state.data_dir,
        "tftp",
        "tftp.download",
        &format!("{}/{}: {}", rec.device_type, rec.version, rec.filename),
        Some(&peer.ip().to_string()),
    );
    crate::fwjobs::note_download(peer.ip(), &rec, "TFTP", "start");
    let res = send_file(&sock, peer, &file, total, blksize, oack, &oack_opts).await;
    crate::fwjobs::note_download(
        peer.ip(),
        &rec,
        "TFTP",
        match &res {
            Ok(()) => "done",
            Err(_) => "abgebrochen (keine Bestätigung vom Gerät)",
        },
    );
    res
}

/// OACK (falls Optionen) und DATA-Blöcke senden, mit Retransmits.
async fn send_file(
    sock: &UdpSocket,
    peer: SocketAddr,
    file: &std::fs::File,
    total: usize,
    blksize: usize,
    oack: bool,
    oack_opts: &[(String, String)],
) -> anyhow::Result<()> {
    // OACK senden (falls Optionen), dann DATA-Blöcke; mit Retransmits
    if oack {
        let mut pkt = vec![0, 6];
        for (k, v) in oack_opts {
            pkt.extend_from_slice(k.as_bytes());
            pkt.push(0);
            pkt.extend_from_slice(v.as_bytes());
            pkt.push(0);
        }
        send_reliable(sock, peer, &pkt, 0).await?;
    }
    let mut offset = 0usize;
    let mut chunk = vec![0u8; blksize];
    let mut block: u16 = 1;
    loop {
        let len = blksize.min(total - offset);
        read_exact_at(file, &mut chunk[..len], offset as u64)?;
        let pkt = data_packet(block, &chunk[..len]);
        send_reliable(sock, peer, &pkt, block).await?;
        offset += len;
        // Letzter Block ist kürzer als blksize (ggf. 0 Byte bei exakt passender Größe)
        if len < blksize {
            break;
        }
        // Nach Block 65535 zählt die Blocknummer bei 0 weiter (übliche Erweiterung für
        // Dateien über 65535 Blöcke; vorher endete die Übertragung hier still mit „Erfolg“).
        block = block.wrapping_add(1);
    }
    Ok(())
}

/// `len` Bytes ab `offset` lesen (Unix: pread, ohne gemeinsamen Dateizeiger).
#[cfg(unix)]
fn read_exact_at(file: &std::fs::File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.read_exact_at(buf, offset)
}

/// Windows: seek_read liest ab `offset` (ändert nur den eigenen Dateizeiger).
#[cfg(windows)]
fn read_exact_at(file: &std::fs::File, mut buf: &mut [u8], mut offset: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        match file.seek_read(buf, offset) {
            Ok(0) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Dateiende erreicht",
                ))
            }
            Ok(n) => {
                buf = &mut buf[n..];
                offset += n as u64;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Paket senden und auf passende ACK warten (Timeout + Retransmits).
async fn send_reliable(
    sock: &UdpSocket,
    peer: SocketAddr,
    pkt: &[u8],
    expected_ack: u16,
) -> anyhow::Result<()> {
    for _ in 0..MAX_RETRIES {
        sock.send_to(pkt, peer).await?;
        // Bis zum Zeitlimit auf das passende ACK warten. Fremde Pakete und alte,
        // doppelte ACKs lösen kein erneutes Senden aus: Sonst verdoppelt sich ab
        // dem ersten Duplikat jedes Paket (Sorcerer's Apprentice Syndrome).
        let deadline = tokio::time::Instant::now() + Duration::from_millis(TIMEOUT_MS);
        loop {
            let mut buf = [0u8; 2048];
            match tokio::time::timeout_at(deadline, sock.recv_from(&mut buf)).await {
                Ok(Ok((n, from))) if from == peer => {
                    if n >= 4 && ack_block(&buf[..4]) == Some(expected_ack) {
                        return Ok(());
                    }
                    // ERROR vom Client (Opcode 5): Übertragung sofort beenden
                    if n >= 4 && buf[0] == 0 && buf[1] == 5 {
                        let msg = String::from_utf8_lossy(&buf[4..n]);
                        anyhow::bail!(
                            "Client hat abgebrochen: {}",
                            msg.trim_end_matches('\0').trim()
                        );
                    }
                }
                Ok(Ok(_)) => {}
                Ok(Err(e)) => return Err(e.into()),
                Err(_) => break,
            }
        }
    }
    anyhow::bail!("kein ACK für Block {expected_ack}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cidr_matching() {
        let base: IpAddr = "192.168.1.0".parse().unwrap();
        assert!(ip_in_cidr("192.168.1.77".parse().unwrap(), base, 24));
        assert!(!ip_in_cidr("192.168.2.1".parse().unwrap(), base, 24));
        assert!(ip_in_cidr(
            "10.9.8.7".parse().unwrap(),
            "10.0.0.0".parse().unwrap(),
            8
        ));
        assert!(!ip_in_cidr(
            "11.0.0.1".parse().unwrap(),
            "10.0.0.0".parse().unwrap(),
            8
        ));
    }

    /// Ein altes, doppeltes ACK löst kein erneutes Senden aus; ERROR bricht ab.
    #[tokio::test]
    async fn stale_ack_is_ignored_and_error_aborts() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let (saddr, caddr) = (server.local_addr().unwrap(), client.local_addr().unwrap());
        let task = tokio::spawn(async move {
            send_reliable(&server, caddr, &[0, 3, 0, 5, 1, 2, 3], 5)
                .await
                .map_err(|e| e.to_string())
        });
        let mut buf = [0u8; 64];
        let (n, _) = client.recv_from(&mut buf).await.unwrap();
        assert_eq!(&buf[..n], &[0, 3, 0, 5, 1, 2, 3]);
        client.send_to(&[0, 4, 0, 4], saddr).await.unwrap();
        let again =
            tokio::time::timeout(Duration::from_millis(300), client.recv_from(&mut buf)).await;
        assert!(again.is_err(), "kein erneutes Senden auf ein altes ACK");
        client
            .send_to(b"\x00\x05\x00\x03Disk full\x00", saddr)
            .await
            .unwrap();
        let err = task.await.unwrap().unwrap_err();
        assert!(
            err.contains("abgebrochen") && err.contains("Disk full"),
            "{err}"
        );
    }

    /// Datei mit mehr als 65535 Blöcken: Blocknummer läuft über, alle Bytes kommen an.
    #[tokio::test]
    async fn block_number_rolls_over() {
        let blk = 8usize;
        let total = blk * 65_540 + 3;
        let dir = std::env::temp_dir().join(format!("avp-tftp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fw.bin");
        let data: Vec<u8> = (0..total).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &data).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let peer = client.local_addr().unwrap();
        let recv = tokio::spawn(async move {
            let mut got: Vec<u8> = Vec::new();
            let mut expect: u16 = 1;
            let mut wrapped = false;
            let mut buf = [0u8; 64];
            loop {
                let (n, from) = client.recv_from(&mut buf).await.unwrap();
                assert_eq!(&buf[..2], &[0, 3]);
                let block = ((buf[2] as u16) << 8) | buf[3] as u16;
                if block == expect {
                    got.extend_from_slice(&buf[4..n]);
                    expect = expect.wrapping_add(1);
                    wrapped |= block == 0;
                }
                client.send_to(&[0, 4, buf[2], buf[3]], from).await.unwrap();
                if block.wrapping_add(1) == expect && n - 4 < 8 {
                    return (got, wrapped);
                }
            }
        });
        send_file(&server, peer, &file, total, blk, false, &[])
            .await
            .unwrap();
        let (got, wrapped) = recv.await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(wrapped, "Blocknummer 0 nach 65535 erwartet");
        assert_eq!(got.len(), total);
        assert!(got == data);
    }

    #[test]
    fn rrq_parsing() {
        let mut pkt = vec![0, 1];
        pkt.extend_from_slice(
            b"decoder-x100/current/decoder.bin\0octet\0blksize\x00512\x00tsize\x000\x00",
        );
        let (file, mode, opts) = parse_rrq(&pkt).unwrap();
        assert_eq!(file, "decoder-x100/current/decoder.bin");
        assert_eq!(mode, "octet");
        assert_eq!(opts.len(), 2);
        assert!(parse_rrq(&[0, 2, 1, 2]).is_none()); // WRQ ist kein RRQ
    }

    #[test]
    fn packet_encoding() {
        assert_eq!(data_packet(258, b"ab"), vec![0, 3, 1, 2, b'a', b'b']);
        let err = error_packet(1, "file not found");
        assert_eq!(&err[..4], &[0, 5, 0, 1]);
        assert_eq!(ack_block(&[0, 4, 1, 2]), Some(258));
    }

    #[test]
    fn part_validation() {
        assert!(valid_part("decoder-x100"));
        assert!(valid_part("1.4.2"));
        // Hersteller-Dateinamen mit Klammern (TP-Link "(UN)" etc.)
        assert!(valid_part("TL-SG116E(UN)"));
        assert!(valid_part(
            "TL-SG116E(UN) 2.20_20230220_up.bin"
                .replace(' ', "_")
                .as_str()
        ));
        assert!(!valid_part(".."));
        assert!(!valid_part(".hidden"));
        assert!(!valid_part("a/b"));
        assert!(!valid_part(""));
    }

    #[test]
    fn session_slots_are_limited_and_released() {
        let ip: IpAddr = "198.51.100.7".parse().unwrap();
        let slots: Vec<_> = (0..MAX_SESSIONS_PER_IP)
            .map(|_| SessionSlot::acquire(ip).unwrap())
            .collect();
        assert!(SessionSlot::acquire(ip).is_none());
        drop(slots);
        assert!(SessionSlot::acquire(ip).is_some());
    }
}
