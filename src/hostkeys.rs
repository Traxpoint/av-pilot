//! Gespeicherte Server-Schlüssel (Trust-On-First-Use).
//!
//! SSH: data/known_hosts (OpenSSH-Format, siehe ssh_client::check_host_key).
//! RDP: data/rdp_known_hosts.json – SHA-256 über den öffentlichen Schlüssel des
//! TLS-Zertifikats, pro "host:port". Beim ersten Kontakt wird der Schlüssel
//! gespeichert, danach muss er übereinstimmen; sonst wird die Verbindung VOR
//! der Anmeldung (CredSSP/NLA) abgebrochen, damit kein Man-in-the-Middle das
//! Passwort abgreifen kann.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use anyhow::{bail, Result};
use base64ct::{Base64Unpadded, Encoding};
use sha2::{Digest, Sha256};

const RDP_FILE: &str = "rdp_known_hosts.json";
/// Zertifikate der Geräte-APIs (HTTPS: Crestron REST, allgemeine HTTP-API), SHA-256
/// über das ganze Zertifikat, pro "adresse:port"
const API_FILE: &str = "api_known_hosts.json";

/// Serialisiert Lesen/Schreiben der Datei (mehrere RDP-Sitzungen parallel).
static LOCK: Mutex<()> = Mutex::new(());

/// Sperre für data/known_hosts und data/rdp_known_hosts.json, auch für
/// ssh_client::check_host_key (Lesen–Prüfen–Schreiben als ein Schritt).
pub fn lock() -> crate::sync::LockGuard<'static, ()> {
    LOCK.lk()
}

/// Fingerprint im OpenSSH-Stil: "SHA256:<base64 ohne Padding>".
pub fn fingerprint(public_key: &[u8]) -> String {
    let digest = Sha256::digest(public_key);
    format!("SHA256:{}", Base64Unpadded::encode_string(&digest))
}

fn host_key(host: &str, port: u16) -> String {
    format!("{}:{}", host.trim().to_ascii_lowercase(), port)
}

/// Bekannte RDP-Schlüssel. Eine unlesbare Datei führt zu einem Fehler (Verbindung wird
/// abgelehnt), statt alle bekannten Schlüssel zu vergessen und neu zu lernen (TOFU).
fn load(data_dir: &Path) -> Result<BTreeMap<String, String>> {
    load_file(data_dir, RDP_FILE, "RDP-Verbindungen")
}

fn load_file(data_dir: &Path, file: &str, what: &str) -> Result<BTreeMap<String, String>> {
    let path = data_dir.join(file);
    match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => bail!("{}: {e}", path.display()),
        Ok(b) => serde_json::from_slice(&b).map_err(|e| {
            let msg = format!(
                "{} beschädigt ({e}) – {what} werden abgelehnt, bis die Datei repariert oder gelöscht ist",
                path.display()
            );
            tracing::error!("{msg}");
            crate::applog::app(crate::applog::Level::Error, "system", "file.corrupt", &msg, None);
            anyhow::anyhow!(msg)
        }),
    }
}

fn save(data_dir: &Path, map: &BTreeMap<String, String>) -> Result<()> {
    save_file(data_dir, RDP_FILE, map)
}

fn save_file(data_dir: &Path, file: &str, map: &BTreeMap<String, String>) -> Result<()> {
    let json = serde_json::to_vec_pretty(map)?;
    crate::ssh_client::write_private_file(&data_dir.join(file), &json)?;
    Ok(())
}

/// Ergebnis der Zertifikatsprüfung einer Geräte-API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiCertCheck {
    /// bekannt und gleich
    Match,
    /// erster Kontakt: gemerkt
    Learned(String),
    /// anderes Zertifikat als gemerkt: Verbindung abbrechen
    Changed { known: String, now: String },
}

/// Prüft das TLS-Zertifikat einer Geräte-API gegen data/api_known_hosts.json (TOFU).
/// AV-Geräte haben fast immer selbstsignierte Zertifikate; statt jedes anzunehmen,
/// wird das erste gemerkt und jede Änderung gemeldet, bevor Zugangsdaten fließen.
pub fn check_api(data_dir: &Path, host: &str, port: u16, cert_der: &[u8]) -> Result<ApiCertCheck> {
    let fp = fingerprint(cert_der);
    let key = host_key(host, port);
    let _g = LOCK.lk();
    let mut map = load_file(data_dir, API_FILE, "HTTPS-Verbindungen zu Geräte-APIs")?;
    match map.get(&key) {
        Some(known) if *known == fp => Ok(ApiCertCheck::Match),
        Some(known) => Ok(ApiCertCheck::Changed {
            known: known.clone(),
            now: fp,
        }),
        None => {
            map.insert(key, fp.clone());
            save_file(data_dir, API_FILE, &map)?;
            Ok(ApiCertCheck::Learned(fp))
        }
    }
}

/// Gemerktes Zertifikat einer Geräte-API entfernen. true = es gab eines.
pub fn forget_api(data_dir: &Path, host: &str, port: u16) -> Result<bool> {
    let _g = LOCK.lk();
    let mut map = load_file(data_dir, API_FILE, "HTTPS-Verbindungen zu Geräte-APIs")?;
    let removed = map.remove(&host_key(host, port)).is_some();
    if removed {
        save_file(data_dir, API_FILE, &map)?;
    }
    Ok(removed)
}

/// Gemerkter Fingerprint einer Geräte-API, falls vorhanden.
pub fn api_fingerprint(data_dir: &Path, host: &str, port: u16) -> Option<String> {
    let _g = LOCK.lk();
    load_file(data_dir, API_FILE, "HTTPS-Verbindungen zu Geräte-APIs")
        .ok()?
        .get(&host_key(host, port))
        .cloned()
}

/// Ergebnis der Prüfung, damit der Aufrufer den Benutzer informieren kann.
#[derive(Debug, PartialEq, Eq)]
pub enum RdpCheck {
    /// Schlüssel bekannt und gleich
    Match,
    /// Erster Kontakt: Schlüssel wurde gespeichert
    Learned(String),
}

/// Prüft den RDP-Server-Schlüssel gegen data/rdp_known_hosts.json (TOFU).
pub fn check_rdp(data_dir: &Path, host: &str, port: u16, public_key: &[u8]) -> Result<RdpCheck> {
    let fp = fingerprint(public_key);
    let key = host_key(host, port);
    let _g = LOCK.lk();
    let mut map = load(data_dir)?;
    match map.get(&key) {
        Some(known) if *known == fp => Ok(RdpCheck::Match),
        Some(known) => bail!(
            "SERVER-ZERTIFIKAT HAT SICH GEÄNDERT für {host}:{port}! Möglicher \
             Man-in-the-Middle-Angriff, die Anmeldung wurde abgebrochen. \
             Bekannt: {known}, jetzt: {fp}. Falls die Änderung erwartet war \
             (z. B. neues Zertifikat), kann ein Admin den gespeicherten Schlüssel \
             in den Verbindungseinstellungen zurücksetzen."
        ),
        None => {
            map.insert(key, fp.clone());
            save(data_dir, &map)?;
            Ok(RdpCheck::Learned(fp))
        }
    }
}

/// Gespeicherten RDP-Schlüssel für host:port entfernen. true = es gab einen.
pub fn forget_rdp(data_dir: &Path, host: &str, port: u16) -> Result<bool> {
    let _g = LOCK.lk();
    let mut map = load(data_dir)?;
    let removed = map.remove(&host_key(host, port)).is_some();
    if removed {
        save(data_dir, &map)?;
    }
    Ok(removed)
}

/// Gespeicherte SSH-Host-Keys für host:port aus data/known_hosts entfernen.
pub fn forget_ssh(data_dir: &Path, host: &str, port: u16) -> Result<usize> {
    let path = data_dir.join("known_hosts");
    if !path.exists() {
        return Ok(0);
    }
    let _g = LOCK.lk();
    let content = std::fs::read_to_string(&path)?;
    let wanted = if port == 22 {
        host.trim().to_string()
    } else {
        format!("[{}]:{}", host.trim(), port)
    };
    let mut removed = 0;
    let kept: Vec<&str> = content
        .lines()
        .filter(|line| {
            let first = line.split_whitespace().next().unwrap_or("");
            let hit = !line.trim_start().starts_with('#')
                && first.split(',').any(|h| h.eq_ignore_ascii_case(&wanted));
            if hit {
                removed += 1;
            }
            !hit
        })
        .collect();
    if removed > 0 {
        let mut out = kept.join("\n");
        if !out.is_empty() {
            out.push('\n');
        }
        crate::ssh_client::write_private_file(&path, out.as_bytes())?;
    }
    Ok(removed)
}

/// Gespeicherten Fingerprint (RDP) anzeigen, falls vorhanden.
pub fn rdp_fingerprint(data_dir: &Path, host: &str, port: u16) -> Option<String> {
    let _g = LOCK.lk();
    load(data_dir).ok()?.get(&host_key(host, port)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("avpilot-hk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn rdp_tofu_learn_match_mismatch_forget() {
        let d = tmpdir("rdp");
        let k1 = b"server-key-1";
        let k2 = b"server-key-2";
        assert!(matches!(
            check_rdp(&d, "Win01", 3389, k1).unwrap(),
            RdpCheck::Learned(_)
        ));
        // Groß/Kleinschreibung des Hosts egal
        assert_eq!(check_rdp(&d, "win01", 3389, k1).unwrap(), RdpCheck::Match);
        // Anderer Schlüssel → Abbruch
        let err = check_rdp(&d, "win01", 3389, k2).unwrap_err().to_string();
        assert!(err.contains("GEÄNDERT"), "{err}");
        // Anderer Port = eigener Eintrag
        assert!(matches!(
            check_rdp(&d, "win01", 3390, k2).unwrap(),
            RdpCheck::Learned(_)
        ));
        assert_eq!(rdp_fingerprint(&d, "win01", 3389), Some(fingerprint(k1)));
        assert!(forget_rdp(&d, "win01", 3389).unwrap());
        assert!(!forget_rdp(&d, "win01", 3389).unwrap());
        assert!(matches!(
            check_rdp(&d, "win01", 3389, k2).unwrap(),
            RdpCheck::Learned(_)
        ));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn api_cert_tofu_learn_match_changed_forget() {
        let d = tmpdir("api");
        assert!(matches!(
            check_api(&d, "10.0.0.7", 443, b"cert-1").unwrap(),
            ApiCertCheck::Learned(_)
        ));
        assert_eq!(
            check_api(&d, "10.0.0.7", 443, b"cert-1").unwrap(),
            ApiCertCheck::Match
        );
        // anderes Zertifikat: gemeldet, das gemerkte bleibt
        let ch = check_api(&d, "10.0.0.7", 443, b"cert-2").unwrap();
        assert_eq!(
            ch,
            ApiCertCheck::Changed {
                known: fingerprint(b"cert-1"),
                now: fingerprint(b"cert-2")
            }
        );
        assert_eq!(
            api_fingerprint(&d, "10.0.0.7", 443),
            Some(fingerprint(b"cert-1"))
        );
        // eigener Speicher: RDP-Einträge bleiben unberührt
        assert_eq!(rdp_fingerprint(&d, "10.0.0.7", 443), None);
        assert!(forget_api(&d, "10.0.0.7", 443).unwrap());
        assert!(!forget_api(&d, "10.0.0.7", 443).unwrap());
        assert!(matches!(
            check_api(&d, "10.0.0.7", 443, b"cert-2").unwrap(),
            ApiCertCheck::Learned(_)
        ));
        // beschädigte Datei: Fehler statt neu lernen
        std::fs::write(d.join(API_FILE), b"{kaputt").unwrap();
        assert!(check_api(&d, "10.0.0.7", 443, b"cert-3").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn fingerprint_format() {
        let fp = fingerprint(b"abc");
        assert!(fp.starts_with("SHA256:"));
        assert!(!fp.ends_with('='));
        assert_eq!(fp.len(), 7 + 43);
    }

    #[test]
    fn ssh_forget_removes_only_matching_host() {
        let d = tmpdir("ssh");
        std::fs::write(
            d.join("known_hosts"),
            "10.0.0.5 ssh-ed25519 AAAA1\n[10.0.0.5]:2222 ssh-ed25519 AAAA2\n10.0.0.6 ssh-rsa AAAA3\n",
        )
        .unwrap();
        assert_eq!(forget_ssh(&d, "10.0.0.5", 22).unwrap(), 1);
        let rest = std::fs::read_to_string(d.join("known_hosts")).unwrap();
        assert!(!rest.contains("AAAA1"));
        assert!(rest.contains("AAAA2") && rest.contains("AAAA3"));
        assert_eq!(forget_ssh(&d, "10.0.0.5", 2222).unwrap(), 1);
        assert_eq!(forget_ssh(&d, "10.0.0.9", 22).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }
}
