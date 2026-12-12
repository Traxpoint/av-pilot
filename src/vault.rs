//! Pro-Benutzer verschlüsselter Credential-Tresor (AES-256-GCM).
//!
//! - Datei: data/vaults/<username>.json (0600)
//! - Schlüssel: PBKDF2-HMAC-SHA256 aus dem Benutzerpasswort (+ Salz pro Tresor)
//! - Pro Eintrag zufällige 96-Bit-Nonce; Format: {salt, entries: {conn_id: {nonce, ct}}}
//! - Der Schlüssel liegt NUR im RAM der aktiven Session (nie auf Platte).

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use ssh_key::rand_core::{OsRng, RngCore};

/// Zugangsdaten einer Verbindung im Klartext (nur im Speicher).
#[derive(Debug, Clone, Default)]
pub struct VaultEntry {
    pub password: Option<String>,
    pub key_passphrase: Option<String>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Default)]
struct VaultFile {
    #[serde(default)]
    salt: String,
    #[serde(default)]
    entries: HashMap<String, EntryEnc>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct EntryEnc {
    nonce: String,
    ct: String,
}

pub fn vault_path(data_dir: &Path, username: &str) -> PathBuf {
    let safe: String = username
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    data_dir.join("vaults").join(format!("{safe}.json"))
}

/// 12-Byte-Nonce aus einem (vorher auf Länge geprüften) Slice. `from_slice` ist in
/// aes-gcm 0.11 als veraltet markiert, aber korrekt; an einer Stelle gebündelt.
#[allow(deprecated)]
pub(crate) fn nonce_of(b: &[u8]) -> &Nonce<aes_gcm::aead::consts::U12> {
    Nonce::from_slice(b)
}

/// Serialisiert alle Lese-Ändere-Schreib-Vorgänge auf Tresordateien (sonst können
/// sich zwei gleichzeitige Änderungen gegenseitig überschreiben).
static WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn write_guard() -> std::sync::MutexGuard<'static, ()> {
    WRITE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn parse_file(path: &Path) -> io::Result<VaultFile> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(VaultFile::default()),
        Err(e) => Err(e),
        Ok(text) => {
            serde_json::from_str(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        }
    }
}

/// Nur zum Lesen: eine unlesbare Datei liefert keine Einträge (und wird gemeldet).
fn read_file(path: &Path) -> VaultFile {
    parse_file(path).unwrap_or_else(|e| {
        tracing::error!("Tresordatei {} nicht lesbar: {e}", path.display());
        VaultFile::default()
    })
}

/// Zum Ändern: eine kaputte Datei wird NIE mit dem Rest überschrieben, sondern
/// beiseitegelegt (`*.defekt-<Zeit>`) und der Vorgang abgebrochen.
fn read_file_for_update(path: &Path) -> io::Result<VaultFile> {
    match parse_file(path) {
        Ok(f) => Ok(f),
        Err(e) => {
            let moved = crate::fsutil::quarantine(path);
            let msg = format!(
                "Tresordatei {} beschädigt ({e}) – beiseitegelegt als {}; Zugangsdaten darin müssen neu eingegeben oder aus einem Archiv wiederhergestellt werden",
                path.display(),
                moved.map(|p| p.display().to_string()).unwrap_or_else(|| "(Verschieben fehlgeschlagen)".into())
            );
            tracing::error!("{msg}");
            crate::applog::app(
                crate::applog::Level::Error,
                "system",
                "file.corrupt",
                &msg,
                None,
            );
            Err(io::Error::new(io::ErrorKind::InvalidData, msg))
        }
    }
}

fn write_file(path: &Path, f: &VaultFile) -> io::Result<()> {
    let text = serde_json::to_string_pretty(f).map_err(io::Error::other)?;
    crate::fsutil::atomic_write(path, text.as_bytes())
}

/// Salz des Tresors (wird beim ersten Schreiben erzeugt).
pub fn salt(data_dir: &Path, username: &str) -> [u8; 16] {
    let _g = write_guard();
    salt_locked(data_dir, username)
}

fn salt_locked(data_dir: &Path, username: &str) -> [u8; 16] {
    let path = vault_path(data_dir, username);
    let mut f = read_file_for_update(&path).unwrap_or_default();
    if f.salt.len() == 32 {
        if let Some(s) = hex_decode(&f.salt) {
            if s.len() == 16 {
                let mut out = [0u8; 16];
                out.copy_from_slice(&s);
                return out;
            }
        }
    }
    // Kryptografischer Zufall (OsRng) für das Salz
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    f.salt = hex_encode(&salt);
    let _ = write_file(&path, &f);
    salt
}

/// Eintrag lesen und entschlüsseln.
pub fn get(data_dir: &Path, username: &str, key: &[u8; 32], conn_id: &str) -> Option<VaultEntry> {
    let f = read_file(&vault_path(data_dir, username));
    let enc = f.entries.get(conn_id)?;
    let nonce_bytes = hex_decode(&enc.nonce)?;
    let ct = hex_decode(&enc.ct)?;
    if nonce_bytes.len() != 12 {
        return None;
    }
    let cipher = Aes256Gcm::new(key.into());
    let plain = cipher
        .decrypt(
            nonce_of(&nonce_bytes),
            Payload {
                msg: &ct,
                aad: conn_id.as_bytes(),
            },
        )
        .ok()?;
    let text = String::from_utf8(plain).ok()?;
    let mut parts = text.splitn(2, '\u{1}');
    let password = parts.next().unwrap_or("").to_string();
    let key_passphrase = parts.next().unwrap_or("").to_string();
    Some(VaultEntry {
        password: if password.is_empty() {
            None
        } else {
            Some(password)
        },
        key_passphrase: if key_passphrase.is_empty() {
            None
        } else {
            Some(key_passphrase)
        },
    })
}

/// Eintrag verschlüsselt ablegen (leere Werte = Eintrag löschen).
pub fn set(
    data_dir: &Path,
    username: &str,
    key: &[u8; 32],
    conn_id: &str,
    entry: &VaultEntry,
) -> io::Result<()> {
    let _g = write_guard();
    let path = vault_path(data_dir, username);
    let mut f = read_file_for_update(&path)?;
    if f.salt.is_empty() {
        f.salt = hex_encode(&salt_locked(data_dir, username));
    }
    let empty = entry.password.is_none() && entry.key_passphrase.is_none();
    if empty {
        f.entries.remove(conn_id);
    } else {
        let plain = format!(
            "{}\u{1}{}",
            entry.password.as_deref().unwrap_or(""),
            entry.key_passphrase.as_deref().unwrap_or("")
        );
        // Frische 96-Bit-Nonce aus OsRng (GCM: Nonce-Reuse verboten)
        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let cipher = Aes256Gcm::new(key.into());
        let ct = cipher
            .encrypt(
                nonce_of(&nonce_bytes),
                Payload {
                    msg: plain.as_bytes(),
                    aad: conn_id.as_bytes(),
                },
            )
            .map_err(|e| io::Error::other(format!("{e}")))?;
        f.entries.insert(
            conn_id.to_string(),
            EntryEnc {
                nonce: hex_encode(&nonce_bytes),
                ct: hex_encode(&ct),
            },
        );
    }
    write_file(&path, &f)
}

pub fn delete(data_dir: &Path, username: &str, conn_id: &str) -> io::Result<()> {
    let _g = write_guard();
    let path = vault_path(data_dir, username);
    let mut f = read_file_for_update(&path)?;
    f.entries.remove(conn_id);
    write_file(&path, &f)
}

pub fn delete_vault(data_dir: &Path, username: &str) {
    let _ = fs::remove_file(vault_path(data_dir, username));
}

pub fn is_empty(data_dir: &Path, username: &str) -> bool {
    !vault_path(data_dir, username).exists()
        || read_file(&vault_path(data_dir, username))
            .entries
            .is_empty()
}

// ---------------------------------------------------------------------------
// Verschlüsselte Backups (DSGVO): AES-256-GCM mit Passphrase, Format
// "avpilot-enc-v1" (JSON mit salt/nonce/ct; AAD = Formatname). Backups aus
// Versionen vor 1.30 ("sshpilot-enc-v1") werden weiterhin entschlüsselt.
// ---------------------------------------------------------------------------

const ENC_FORMAT: &str = "avpilot-enc-v1";
/// Formatname bis v1.29 (SSH Pilot Web); nur noch zum Lesen.
const LEGACY_ENC_FORMAT: &str = "sshpilot-enc-v1";

fn is_enc_format(f: &str) -> bool {
    f == ENC_FORMAT || f == LEGACY_ENC_FORMAT
}

/// Export-JSON mit Passphrase verschlüsseln.
pub fn encrypt_export(plain: &str, passphrase: &str) -> serde_json::Value {
    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce_bytes);
    let key = crate::auth::pbkdf2_sha256(passphrase.as_bytes(), &salt, 100_000);
    let cipher = Aes256Gcm::new(&key.into());
    let ct = cipher
        .encrypt(
            nonce_of(&nonce_bytes),
            Payload {
                msg: plain.as_bytes(),
                aad: ENC_FORMAT.as_bytes(),
            },
        )
        .expect("AES-256-GCM");
    serde_json::json!({
        "format": ENC_FORMAT,
        "kdf": "pbkdf2-sha256-100000",
        "salt": hex_encode(&salt),
        "nonce": hex_encode(&nonce_bytes),
        "ct": hex_encode(&ct),
    })
}

/// Verschlüsselten Export entschlüsseln (falsche Passphrase → Fehler).
pub fn decrypt_export(v: &serde_json::Value, passphrase: &str) -> Result<String, String> {
    let get = |k: &str| v.get(k).and_then(|x| x.as_str()).map(|s| s.to_string());
    let format = get("format")
        .filter(|f| is_enc_format(f))
        .ok_or_else(|| "Kein verschlüsseltes Backup (avpilot-enc-v1)".to_string())?;
    let salt = hex_decode(&get("salt").ok_or("salt fehlt")?).ok_or("salt ungültig")?;
    let nonce_bytes = hex_decode(&get("nonce").ok_or("nonce fehlt")?).ok_or("nonce ungültig")?;
    let ct = hex_decode(&get("ct").ok_or("ct fehlt")?).ok_or("ct ungültig")?;
    if salt.len() != 16 || nonce_bytes.len() != 12 {
        return Err("Ungültige Parameter".to_string());
    }
    let key = crate::auth::pbkdf2_sha256(passphrase.as_bytes(), &salt, 100_000);
    let cipher = Aes256Gcm::new(&key.into());
    let plain = cipher
        .decrypt(
            nonce_of(&nonce_bytes),
            Payload {
                msg: &ct,
                aad: format.as_bytes(),
            },
        )
        .map_err(|_| "Falsche Passphrase oder beschädigte Datei".to_string())?;
    String::from_utf8(plain).map_err(|_| "Ungültiges Format".to_string())
}

/// Ist diese Datei ein verschlüsseltes Backup?
pub fn is_encrypted_export(content: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(content)
        .ok()
        .and_then(|v| v.get("format").and_then(|f| f.as_str()).map(is_enc_format))
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Team-Tresor: geteilte Zugangsdaten (Nutzung ohne Einsicht für Mitglieder).
// Verschlüsselung mit zufälligem Masterschlüssel in data/vaults/_team.key (0600);
// Einträge in data/vaults/_team.json, AES-256-GCM mit AAD = conn_id.
// Der Zugriff erfolgt ausschließlich serverseitig (visible_conn_for_use).
// ---------------------------------------------------------------------------

fn team_key(data_dir: &Path) -> io::Result<[u8; 32]> {
    let path = data_dir.join("vaults").join("_team.key");
    for _ in 0..3 {
        match fs::read(&path) {
            Ok(raw) if raw.len() == 32 => {
                let mut k = [0u8; 32];
                k.copy_from_slice(&raw);
                return Ok(k);
            }
            // Vorhandenen Schlüssel NIE ersetzen: sonst wären alle Team-Zugangsdaten und
            // Geräte-Geheimnisse dauerhaft unlesbar.
            Ok(raw) => {
                let msg = format!(
                    "Team-Schlüssel {} hat {} statt 32 Byte – beschädigt. Datei aus einem Archiv zurücklegen; sie wird nicht automatisch ersetzt.",
                    path.display(),
                    raw.len()
                );
                tracing::error!("{msg}");
                crate::applog::app(
                    crate::applog::Level::Error,
                    "system",
                    "file.corrupt",
                    &msg,
                    None,
                );
                return Err(io::Error::new(io::ErrorKind::InvalidData, msg));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        // Erstanlage: exklusiv anlegen (0600), damit zwei gleichzeitige Aufrufe nicht
        // zwei verschiedene Schlüssel erzeugen; erst vollständig, dann sichtbar.
        let mut k = [0u8; 32];
        OsRng.fill_bytes(&mut k);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("key.{}.tmp", uuid::Uuid::new_v4().simple()));
        crate::fsutil::atomic_write(&tmp, &k)?;
        match fs::hard_link(&tmp, &path) {
            Ok(()) => {
                let _ = fs::remove_file(&tmp);
                return Ok(k);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                // ein anderer Aufruf war schneller: dessen Schlüssel verwenden
                let _ = fs::remove_file(&tmp);
            }
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
    Err(io::Error::other(
        "Team-Schlüssel konnte nicht angelegt werden",
    ))
}

/// Team-Eintrag lesen (nur serverseitig verwenden, nie an die API ausliefern).
pub fn team_get(data_dir: &Path, conn_id: &str) -> Option<VaultEntry> {
    let key = team_key(data_dir).ok()?;
    get(data_dir, "_team", &key, conn_id)
}

/// Team-Eintrag schreiben (leere Werte = löschen).
pub fn team_set(data_dir: &Path, conn_id: &str, entry: &VaultEntry) -> io::Result<()> {
    let key = team_key(data_dir)?;
    set(data_dir, "_team", &key, conn_id, entry)
}

/// Team-Eintrag entfernen.
pub fn team_delete(data_dir: &Path, conn_id: &str) -> io::Result<()> {
    delete(data_dir, "_team", conn_id)
}

// ---------------------------------------------------------------------------
// Geräte-Geheimnisse (SNMP-Communities, v3-Passwörter, Geräte-Logins).
// Eigene Datei data/devices/secrets.json (0600, außerhalb von vaults/, damit kein
// Benutzername kollidieren kann), verschlüsselt mit dem Team-Masterschlüssel,
// AES-256-GCM mit AAD = "device:<id>". Nur serverseitig lesen (Polling/Traps laufen
// ohne angemeldeten Benutzer); die API liefert nur „gesetzt ja/nein“.
// ---------------------------------------------------------------------------

fn device_secrets_path(data_dir: &Path) -> PathBuf {
    data_dir.join("devices").join("secrets.json")
}

/// Zuletzt gelesene secrets.json (Pfad, Änderungszeit + Größe, Inhalt). Die Geräteliste
/// fragt die Geheimnisse jedes Geräts ab; ohne Zwischenspeicher würde die ganze Datei
/// bei 500 Geräten 500-mal gelesen und geparst.
type DevCache = Option<(
    PathBuf,
    Option<(std::time::SystemTime, u64)>,
    std::sync::Arc<VaultFile>,
)>;
static DEV_CACHE: std::sync::Mutex<DevCache> = std::sync::Mutex::new(None);

fn file_stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    fs::metadata(path)
        .ok()
        .and_then(|m| Some((m.modified().ok()?, m.len())))
}

fn device_file(path: &Path) -> std::sync::Arc<VaultFile> {
    let stamp = file_stamp(path);
    let mut c = DEV_CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((p, st, f)) = c.as_ref() {
        if p == path && *st == stamp && stamp.is_some() {
            return f.clone();
        }
    }
    let f = std::sync::Arc::new(read_file(path));
    *c = Some((path.to_path_buf(), stamp, f.clone()));
    f
}

fn device_cache_clear() {
    *DEV_CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// Geheimnis-Blob (JSON) eines Geräts lesen.
pub fn device_secret_get(data_dir: &Path, id: &str) -> Option<String> {
    let key = team_key(data_dir).ok()?;
    let f = device_file(&device_secrets_path(data_dir));
    let enc = f.entries.get(id)?;
    let nonce_bytes = hex_decode(&enc.nonce)?;
    let ct = hex_decode(&enc.ct)?;
    if nonce_bytes.len() != 12 {
        return None;
    }
    let aad = format!("device:{id}");
    let plain = Aes256Gcm::new((&key).into())
        .decrypt(
            nonce_of(&nonce_bytes),
            Payload {
                msg: &ct,
                aad: aad.as_bytes(),
            },
        )
        .ok()?;
    String::from_utf8(plain).ok()
}

/// Geheimnis-Blob eines Geräts schreiben (None = löschen).
pub fn device_secret_set(data_dir: &Path, id: &str, plain: Option<&str>) -> io::Result<()> {
    let _g = write_guard();
    let path = device_secrets_path(data_dir);
    let mut f = read_file_for_update(&path)?;
    match plain {
        None => {
            f.entries.remove(id);
        }
        Some(text) => {
            let key = team_key(data_dir)?;
            let mut nonce_bytes = [0u8; 12];
            OsRng.fill_bytes(&mut nonce_bytes);
            let aad = format!("device:{id}");
            let ct = Aes256Gcm::new((&key).into())
                .encrypt(
                    nonce_of(&nonce_bytes),
                    Payload {
                        msg: text.as_bytes(),
                        aad: aad.as_bytes(),
                    },
                )
                .map_err(|e| io::Error::other(format!("{e}")))?;
            f.entries.insert(
                id.to_string(),
                EntryEnc {
                    nonce: hex_encode(&nonce_bytes),
                    ct: hex_encode(&ct),
                },
            );
        }
    }
    let r = write_file(&path, &f);
    device_cache_clear();
    r
}

/// Gesamten Tresor mit neuem Schlüssel neu verschlüsseln (Passwortänderung).
pub fn reencrypt(
    data_dir: &Path,
    username: &str,
    old_key: &[u8; 32],
    new_key: &[u8; 32],
) -> io::Result<usize> {
    let path = vault_path(data_dir, username);
    let f = read_file(&path);
    let mut count = 0;
    for conn_id in f.entries.keys().cloned().collect::<Vec<_>>() {
        if let Some(entry) = get(data_dir, username, old_key, &conn_id) {
            set(data_dir, username, new_key, &conn_id, &entry)?;
            count += 1;
        }
    }
    Ok(count)
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_export_roundtrip_and_legacy_format() {
        let v = encrypt_export("{\"a\":1}", "pw");
        assert_eq!(v["format"], "avpilot-enc-v1");
        assert!(is_encrypted_export(&v.to_string()));
        assert_eq!(decrypt_export(&v, "pw").unwrap(), "{\"a\":1}");
        assert!(decrypt_export(&v, "falsch").is_err());

        // Backup aus Versionen vor 1.30: Formatname "sshpilot-enc-v1" ist zugleich AAD.
        let mut salt = [0u8; 16];
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut salt);
        OsRng.fill_bytes(&mut nonce);
        let key = crate::auth::pbkdf2_sha256(b"pw", &salt, 100_000);
        let ct = Aes256Gcm::new(&key.into())
            .encrypt(
                nonce_of(&nonce),
                Payload {
                    msg: b"alt",
                    aad: LEGACY_ENC_FORMAT.as_bytes(),
                },
            )
            .unwrap();
        let legacy = serde_json::json!({
            "format": LEGACY_ENC_FORMAT, "kdf": "pbkdf2-sha256-100000",
            "salt": hex_encode(&salt), "nonce": hex_encode(&nonce), "ct": hex_encode(&ct),
        });
        assert!(is_encrypted_export(&legacy.to_string()));
        assert_eq!(decrypt_export(&legacy, "pw").unwrap(), "alt");
    }

    #[test]
    fn device_secrets_encrypted() {
        let dir = std::env::temp_dir().join(format!("vault-dev-{}", uuid::Uuid::new_v4()));
        device_secret_set(&dir, "d1", Some("{\"community\":\"sehrgeheim\"}")).unwrap();
        assert!(device_secret_get(&dir, "d1")
            .unwrap()
            .contains("sehrgeheim"));
        let raw = std::fs::read_to_string(dir.join("devices").join("secrets.json")).unwrap();
        assert!(!raw.contains("sehrgeheim"));
        // AAD bindet an die ID: umkopierter Eintrag ist nicht lesbar
        let mut v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let e = v["entries"]["d1"].clone();
        v["entries"]["d2"] = e;
        std::fs::write(dir.join("devices").join("secrets.json"), v.to_string()).unwrap();
        assert!(device_secret_get(&dir, "d2").is_none());
        device_secret_set(&dir, "d1", None).unwrap();
        assert!(device_secret_get(&dir, "d1").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_files_are_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("vault-corrupt-{}", uuid::Uuid::new_v4()));
        device_secret_set(&dir, "d1", Some("eins")).unwrap();
        let key = team_key(&dir).unwrap();
        // Team-Schlüssel beschädigt → Fehler, kein neuer Schlüssel
        let kp = dir.join("vaults").join("_team.key");
        std::fs::write(&kp, b"kurz").unwrap();
        assert!(team_key(&dir).is_err());
        assert_eq!(std::fs::read(&kp).unwrap(), b"kurz");
        std::fs::write(&kp, key).unwrap();
        // Geheimnisdatei beschädigt → Schreiben bricht ab, Datei bleibt als .defekt erhalten
        let sp = dir.join("devices").join("secrets.json");
        std::fs::write(&sp, "{kaputt").unwrap();
        assert!(device_secret_get(&dir, "d1").is_none());
        assert!(device_secret_set(&dir, "d2", Some("zwei")).is_err());
        let kept = std::fs::read_dir(dir.join("devices"))
            .unwrap()
            .flatten()
            .any(|e| {
                let n = e.file_name().to_string_lossy().to_string();
                n.starts_with("secrets.json.defekt-")
                    && std::fs::read_to_string(e.path()).unwrap() == "{kaputt"
            });
        assert!(kept);
        // danach geht es mit neuer Datei weiter
        device_secret_set(&dir, "d2", Some("zwei")).unwrap();
        assert_eq!(device_secret_get(&dir, "d2").as_deref(), Some("zwei"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn team_key_is_created_once_under_contention() {
        let dir = std::env::temp_dir().join(format!("vault-key-{}", uuid::Uuid::new_v4()));
        let keys: Vec<[u8; 32]> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..8)
                .map(|_| s.spawn(|| team_key(&dir).unwrap()))
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert!(keys.iter().all(|k| *k == keys[0]));
        assert_eq!(
            std::fs::read(dir.join("vaults").join("_team.key")).unwrap(),
            keys[0]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("vault-test-{}", uuid::Uuid::new_v4()));
        let key = [7u8; 32];
        let entry = VaultEntry {
            password: Some("geheim123".to_string()),
            key_passphrase: Some("pp".to_string()),
        };
        set(&dir, "alice", &key, "c1", &entry).unwrap();
        let back = get(&dir, "alice", &key, "c1").unwrap();
        assert_eq!(back.password.as_deref(), Some("geheim123"));
        assert_eq!(back.key_passphrase.as_deref(), Some("pp"));
        // falscher Schlüssel → nichts lesbar
        let wrong = [9u8; 32];
        assert!(get(&dir, "alice", &wrong, "c1").is_none());
        // Rohdatei enthält kein Klartext-Passwort
        let raw = std::fs::read_to_string(vault_path(&dir, "alice")).unwrap();
        assert!(!raw.contains("geheim123"));
        // Re-Encrypt
        let new_key = [3u8; 32];
        let n = reencrypt(&dir, "alice", &key, &new_key).unwrap();
        assert_eq!(n, 1);
        assert_eq!(
            get(&dir, "alice", &new_key, "c1")
                .unwrap()
                .password
                .as_deref(),
            Some("geheim123")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
