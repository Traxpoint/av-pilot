//! Pro-Benutzer verschlüsselter Credential-Tresor (AES-256-GCM).
//!
//! - Datei: data/vaults/<username>.json (0600)
//! - Schlüssel: PBKDF2-HMAC-SHA256 aus dem Benutzerpasswort (+ Salz pro Tresor)
//! - Pro Eintrag zufällige 96-Bit-Nonce; Format: {salt, entries: {conn_id: {nonce, ct}}}
//! - Der Schlüssel liegt NUR im RAM der aktiven Session (nie auf Platte).
//! - KDF-Runden stehen im Tresor (`iter`, fehlt = 100 000 aus Versionen bis 1.71);
//!   ältere Tresore werden bei der nächsten Anmeldung auf [`KDF_ITER`] umgeschlüsselt.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::rng::OsRng;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};

/// Zugangsdaten einer Verbindung im Klartext (nur im Speicher).
#[derive(Debug, Clone, Default)]
pub struct VaultEntry {
    pub password: Option<String>,
    pub key_passphrase: Option<String>,
}

/// PBKDF2-Runden für neue bzw. umgeschlüsselte Tresore (seit v1.72.0).
pub const KDF_ITER: u32 = 600_000;
/// Runden der Tresore bis v1.71 (Datei ohne `iter`).
pub const LEGACY_KDF_ITER: u32 = 100_000;

#[derive(Debug, serde::Serialize, serde::Deserialize, Default)]
struct VaultFile {
    #[serde(default)]
    salt: String,
    /// PBKDF2-Runden des Tresorschlüssels (0 = Altformat, 100 000)
    #[serde(default, skip_serializing_if = "is_zero")]
    iter: u32,
    #[serde(default)]
    entries: HashMap<String, EntryEnc>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct EntryEnc {
    nonce: String,
    ct: String,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

/// Dateiname des Tresors (ohne Endung), eindeutig je Benutzername (Audit N2).
///
/// Namen nur aus `A-Z a-z 0-9 - _ .`, die nicht mit `_` oder `.` beginnen, bleiben
/// wie bisher. Alle anderen werden hex-kodiert mit Präfix `_u_` – so kann weder ein
/// Benutzer „_team“ den Team-Tresor treffen noch „a b“ den Tresor von „a_b“.
fn vault_stem(username: &str) -> String {
    let plain = !username.is_empty()
        && !username.starts_with('_')
        && !username.starts_with('.')
        && username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if plain {
        username.to_string()
    } else {
        format!("_u_{}", hex_encode(username.as_bytes()))
    }
}

/// Dateiname nach dem Schema bis v1.71 (unsichere Zeichen → `_`).
fn legacy_stem(username: &str) -> String {
    username
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn vault_path(data_dir: &Path, username: &str) -> PathBuf {
    data_dir
        .join("vaults")
        .join(format!("{}.json", vault_stem(username)))
}

/// Tresore aus dem alten Namensschema umbenennen (einmalig beim Start).
///
/// Verschoben wird nur, wenn die alte Datei eindeutig diesem Benutzer gehört:
/// nicht der Team-Tresor (`_team`) und nicht der Tresor eines anderen Benutzers,
/// dessen Name unverändert so heißt (z. B. „a_b“ für den Benutzer „a b“).
pub fn migrate_file_names(data_dir: &Path, usernames: &[String]) -> usize {
    let _g = write_guard();
    let dir = data_dir.join("vaults");
    let mut moved = 0;
    for name in usernames {
        let old_stem = legacy_stem(name);
        let new_stem = vault_stem(name);
        if old_stem == new_stem || old_stem == "_team" {
            continue;
        }
        if usernames
            .iter()
            .any(|o| o != name && vault_stem(o) == old_stem)
        {
            continue; // gehört einem anderen Benutzer
        }
        // Mehrere Benutzer mit demselben alten Namen: nicht eindeutig zuzuordnen
        if usernames
            .iter()
            .filter(|o| legacy_stem(o) == old_stem)
            .count()
            > 1
        {
            continue;
        }
        let old = dir.join(format!("{old_stem}.json"));
        let new = dir.join(format!("{new_stem}.json"));
        if old.exists() && !new.exists() && fs::rename(&old, &new).is_ok() {
            tracing::info!("Tresor von {name} umbenannt: {old_stem}.json → {new_stem}.json");
            moved += 1;
        }
    }
    moved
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
    // Neuer Tresor (bzw. ohne Einträge): gleich mit aktuellen Runden
    if f.entries.is_empty() {
        f.iter = KDF_ITER;
    }
    let _ = write_file(&path, &f);
    salt
}

/// PBKDF2-Runden, mit denen der Tresorschlüssel abgeleitet wird.
pub fn kdf_iter(data_dir: &Path, username: &str) -> u32 {
    let f = read_file(&vault_path(data_dir, username));
    if f.iter > 0 {
        f.iter
    } else if f.entries.is_empty() {
        KDF_ITER
    } else {
        LEGACY_KDF_ITER
    }
}

/// Ganzen Tresor in einem Schritt mit neuem Schlüssel verschlüsseln und die
/// Runden vermerken. Lässt sich ein Eintrag mit dem alten Schlüssel nicht
/// entschlüsseln, wird NICHTS geändert (Err) – sonst ginge er verloren; mit
/// `keep_bad` bleibt so ein Eintrag stattdessen unverändert stehen (Passwortwechsel).
pub fn rekey(
    data_dir: &Path,
    username: &str,
    old_key: &[u8; 32],
    new_key: &[u8; 32],
    new_iter: u32,
    keep_bad: bool,
) -> io::Result<usize> {
    let _g = write_guard();
    let path = vault_path(data_dir, username);
    let mut f = read_file_for_update(&path)?;
    let mut out = HashMap::new();
    let mut n = 0;
    for (conn_id, enc) in &f.entries {
        match decrypt_entry(old_key, conn_id, enc) {
            Some(plain) => {
                out.insert(conn_id.clone(), encrypt_entry(new_key, conn_id, &plain)?);
                n += 1;
            }
            None if keep_bad => {
                out.insert(
                    conn_id.clone(),
                    EntryEnc {
                        nonce: enc.nonce.clone(),
                        ct: enc.ct.clone(),
                    },
                );
            }
            None => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Tresor-Eintrag nicht entschlüsselbar",
                ))
            }
        }
    }
    f.entries = out;
    f.iter = new_iter;
    if f.salt.is_empty() {
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        f.salt = hex_encode(&salt);
    }
    write_file(&path, &f)?;
    Ok(n)
}

fn decrypt_entry(key: &[u8; 32], conn_id: &str, enc: &EntryEnc) -> Option<Vec<u8>> {
    let nonce_bytes = hex_decode(&enc.nonce)?;
    let ct = hex_decode(&enc.ct)?;
    if nonce_bytes.len() != 12 {
        return None;
    }
    Aes256Gcm::new(key.into())
        .decrypt(
            nonce_of(&nonce_bytes),
            Payload {
                msg: &ct,
                aad: conn_id.as_bytes(),
            },
        )
        .ok()
}

fn encrypt_entry(key: &[u8; 32], conn_id: &str, plain: &[u8]) -> io::Result<EntryEnc> {
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let ct = Aes256Gcm::new(key.into())
        .encrypt(
            nonce_of(&nonce_bytes),
            Payload {
                msg: plain,
                aad: conn_id.as_bytes(),
            },
        )
        .map_err(|e| io::Error::other(format!("{e}")))?;
    Ok(EntryEnc {
        nonce: hex_encode(&nonce_bytes),
        ct: hex_encode(&ct),
    })
}

fn team_path(data_dir: &Path) -> PathBuf {
    data_dir.join("vaults").join("_team.json")
}

/// Eintrag lesen und entschlüsseln.
pub fn get(data_dir: &Path, username: &str, key: &[u8; 32], conn_id: &str) -> Option<VaultEntry> {
    get_at(&vault_path(data_dir, username), key, conn_id)
}

fn get_at(path: &Path, key: &[u8; 32], conn_id: &str) -> Option<VaultEntry> {
    let f = read_file(path);
    let enc = f.entries.get(conn_id)?;
    let plain = decrypt_entry(key, conn_id, enc)?;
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
    if read_file_for_update(&path)?.salt.is_empty() {
        salt_locked(data_dir, username);
    }
    set_at(&path, key, conn_id, entry)
}

/// Schreibt einen Eintrag in die Datei `path` (Aufrufer hält den Schreib-Guard).
fn set_at(path: &Path, key: &[u8; 32], conn_id: &str, entry: &VaultEntry) -> io::Result<()> {
    let mut f = read_file_for_update(path)?;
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
        f.entries.insert(
            conn_id.to_string(),
            encrypt_entry(key, conn_id, plain.as_bytes())?,
        );
    }
    write_file(path, &f)
}

pub fn delete(data_dir: &Path, username: &str, conn_id: &str) -> io::Result<()> {
    let _g = write_guard();
    delete_at(&vault_path(data_dir, username), conn_id)
}

fn delete_at(path: &Path, conn_id: &str) -> io::Result<()> {
    let mut f = read_file_for_update(path)?;
    f.entries.remove(conn_id);
    write_file(path, &f)
}

pub fn delete_vault(data_dir: &Path, username: &str) {
    let _ = fs::remove_file(vault_path(data_dir, username));
}

/// Tresor eines Namens ohne Konto beiseitelegen statt löschen (`*.verwaist-<Zeit>`).
/// Ein später angelegtes Konto gleichen Namens findet ihn so nicht vor; fehlt die
/// Benutzerliste aber nur vorübergehend (auth.json verloren oder aus einem älteren
/// Stand zurückgelegt), lässt sich die Datei von Hand zurückbenennen.
pub fn set_aside_vault(data_dir: &Path, username: &str) -> Option<PathBuf> {
    let _g = write_guard();
    let from = vault_path(data_dir, username);
    if !from.exists() {
        return None;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut name = from.file_name()?.to_os_string();
    name.push(format!(".verwaist-{ts}"));
    let to = from.with_file_name(name);
    fs::rename(&from, &to).ok().map(|_| to)
}

/// Frist, nach der beiseitegelegte Tresore endgültig gelöscht werden (Tage).
pub const SET_ASIDE_KEEP_DAYS: u64 = 30;

/// Beiseitegelegte Tresore (`*.verwaist-<Zeit>`) nach Ablauf der Frist löschen, damit
/// Zugangsdaten nicht mehr vorhandener Konten nicht unbegrenzt liegen bleiben.
/// `now` = Unix-Zeit; liefert die Anzahl gelöschter Dateien.
pub fn purge_set_aside(data_dir: &Path, now: u64) -> usize {
    let _g = write_guard();
    let Ok(rd) = fs::read_dir(data_dir.join("vaults")) else {
        return 0;
    };
    let mut n = 0;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((_, ts)) = name.rsplit_once(".verwaist-") else {
            continue;
        };
        let Ok(ts) = ts.parse::<u64>() else { continue };
        if now.saturating_sub(ts) > SET_ASIDE_KEEP_DAYS * 86_400
            && fs::remove_file(e.path()).is_ok()
        {
            n += 1;
        }
    }
    n
}

/// Persönlichen Tresor beim Umbenennen eines Benutzers mitnehmen. Eine fremde
/// Altdatei unter dem neuen Namen wird dabei ersetzt bzw. entfernt.
pub fn rename_vault(data_dir: &Path, old: &str, new: &str) {
    let _g = write_guard();
    let (from, to) = (vault_path(data_dir, old), vault_path(data_dir, new));
    if from == to {
        return;
    }
    if from.exists() {
        if let Err(e) = fs::rename(&from, &to) {
            tracing::warn!("Tresor von {old} nicht umbenannt: {e}");
        }
    } else {
        let _ = fs::remove_file(&to);
    }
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
    let key = crate::auth::pbkdf2_sha256(passphrase.as_bytes(), &salt, KDF_ITER);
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
        "kdf": format!("pbkdf2-sha256-{KDF_ITER}"),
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
    // Runden aus dem Feld "kdf" (bis v1.71: 100 000); nur sinnvolle Werte annehmen
    let iter = get("kdf")
        .and_then(|k| {
            k.strip_prefix("pbkdf2-sha256-")
                .and_then(|n| n.parse::<u32>().ok())
        })
        .unwrap_or(LEGACY_KDF_ITER);
    if !(LEGACY_KDF_ITER..=10_000_000).contains(&iter) {
        return Err("Ungültige Parameter".to_string());
    }
    let key = crate::auth::pbkdf2_sha256(passphrase.as_bytes(), &salt, iter);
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
    get_at(&team_path(data_dir), &key, conn_id)
}

/// Team-Eintrag schreiben (leere Werte = löschen).
pub fn team_set(data_dir: &Path, conn_id: &str, entry: &VaultEntry) -> io::Result<()> {
    let key = team_key(data_dir)?;
    let _g = write_guard();
    set_at(&team_path(data_dir), &key, conn_id, entry)
}

/// Team-Eintrag entfernen.
pub fn team_delete(data_dir: &Path, conn_id: &str) -> io::Result<()> {
    let _g = write_guard();
    delete_at(&team_path(data_dir), conn_id)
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

/// Gesamten Tresor mit neuem Schlüssel neu verschlüsseln (Passwortänderung);
/// der neue Schlüssel ist mit [`KDF_ITER`] Runden abgeleitet.
pub fn reencrypt(
    data_dir: &Path,
    username: &str,
    old_key: &[u8; 32],
    new_key: &[u8; 32],
) -> io::Result<usize> {
    rekey(data_dir, username, old_key, new_key, KDF_ITER, true)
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
    fn vault_names_unique_and_team_vault_separate() {
        assert_eq!(vault_stem("alice"), "alice");
        assert_eq!(vault_stem("a_b"), "a_b");
        assert_ne!(vault_stem("a b"), vault_stem("a_b"));
        assert_ne!(vault_stem("_team"), "_team");
        assert!(vault_stem("_team").starts_with("_u_"));
        assert_ne!(vault_stem(".."), "..");
        assert!(vault_stem("../x")
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_'));

        // Benutzer "_team" berührt den Team-Tresor nicht
        let dir = std::env::temp_dir().join(format!("vault-team-{}", uuid::Uuid::new_v4()));
        team_set(
            &dir,
            "c1",
            &VaultEntry {
                password: Some("team-pw".into()),
                key_passphrase: None,
            },
        )
        .unwrap();
        delete_vault(&dir, "_team");
        assert_eq!(
            team_get(&dir, "c1").unwrap().password.as_deref(),
            Some("team-pw")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_vault_file_names_migrated_only_when_unambiguous() {
        let dir = std::env::temp_dir().join(format!("vault-mig-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("vaults")).unwrap();
        for f in ["max_muster.json", "a_b.json", "_team.json"] {
            fs::write(dir.join("vaults").join(f), "{\"salt\":\"\",\"entries\":{}}").unwrap();
        }
        let users: Vec<String> = ["max muster", "a b", "a_b", "_team"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(migrate_file_names(&dir, &users), 1);
        // "max muster" eindeutig → umbenannt
        assert!(vault_path(&dir, "max muster").exists());
        assert!(!dir.join("vaults").join("max_muster.json").exists());
        // "a_b.json" gehört dem Benutzer "a_b", Team-Tresor bleibt
        assert!(vault_path(&dir, "a_b").exists());
        assert!(!vault_path(&dir, "a b").exists());
        assert!(dir.join("vaults").join("_team.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rekey_is_all_or_nothing() {
        let dir = std::env::temp_dir().join(format!("vault-rekey-{}", uuid::Uuid::new_v4()));
        let k1 = [1u8; 32];
        let k2 = [2u8; 32];
        let e = |p: &str| VaultEntry {
            password: Some(p.into()),
            key_passphrase: None,
        };
        set(&dir, "u", &k1, "a", &e("pa")).unwrap();
        set(&dir, "u", &k2, "b", &e("pb")).unwrap(); // mit anderem Schlüssel
        assert!(rekey(&dir, "u", &k1, &k2, KDF_ITER, false).is_err());
        assert!(get(&dir, "u", &k1, "a").is_some(), "darf nichts ändern");
        // Passwortwechsel: nicht lesbare Einträge bleiben unverändert stehen
        assert_eq!(rekey(&dir, "u", &k1, &k2, KDF_ITER, true).unwrap(), 1);
        assert_eq!(
            get(&dir, "u", &k2, "a").unwrap().password.as_deref(),
            Some("pa")
        );
        assert_eq!(
            get(&dir, "u", &k2, "b").unwrap().password.as_deref(),
            Some("pb")
        );
        assert_eq!(kdf_iter(&dir, "u"), KDF_ITER);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_uses_new_rounds_and_reads_old() {
        let v = encrypt_export("x", "pw");
        assert_eq!(v["kdf"], format!("pbkdf2-sha256-{KDF_ITER}"));
        let mut bad = v.clone();
        bad["kdf"] = "pbkdf2-sha256-5".into();
        assert!(decrypt_export(&bad, "pw").is_err());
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
