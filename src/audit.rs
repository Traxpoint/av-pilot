//! Audit-Log: sicherheitsrelevante Ereignisse als JSON-Lines in data/audit.jsonl.
//!
//! - Ein JSON-Objekt pro Zeile: {ts, user, action, detail, ip}
//! - Anhängen mit O_APPEND (atomar für kleine Schreibvorgänge)
//! - Rotation: ab ~5 MB wird die Datei zu audit.jsonl.1 verschoben, ältere
//!   Stände wandern weiter bis audit.jsonl.5 (5 Sicherungen)
//! - Felder werden gekürzt (Benutzer 128, Aktion 64, Detail 1024 Zeichen), damit
//!   niemand mit riesigen Werten die Historie aus der Rotation drängen kann
//! - Lesen nur für Admins über GET /api/audit (neueste zuerst)

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::models::now_epoch;
use sha2::Digest;

const MAX_BYTES: u64 = 5 * 1024 * 1024;
/// Anzahl Sicherungen (audit.jsonl.1 … audit.jsonl.N).
const BACKUPS: u32 = 5;
const MAX_USER_CHARS: usize = 128;
const MAX_ACTION_CHARS: usize = 64;
const MAX_DETAIL_CHARS: usize = 1024;

/// Auf `max` Zeichen kürzen (UTF-8-sicher), mit "…" als Kennzeichen.
fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}

/// Pfad der n-ten Sicherung (n ≥ 1).
fn backup_path(data_dir: &Path, n: u32) -> PathBuf {
    log_path(data_dir).with_extension(format!("jsonl.{n}"))
}

/// Aktuelle Datei plus alle Sicherungen (für Aufbewahrung/Pseudonymisierung).
fn all_paths(data_dir: &Path) -> Vec<PathBuf> {
    let mut v = vec![log_path(data_dir)];
    v.extend((1..=BACKUPS).map(|n| backup_path(data_dir, n)));
    v
}

/// Rotation: .N-1 → .N, …, .1 → .2, aktuelle Datei → .1.
fn rotate(data_dir: &Path) {
    for n in (1..BACKUPS).rev() {
        let from = backup_path(data_dir, n);
        if from.exists() {
            let _ = fs::rename(&from, backup_path(data_dir, n + 1));
        }
    }
    let _ = fs::rename(log_path(data_dir), backup_path(data_dir, 1));
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AuditEvent {
    pub ts: i64,
    pub user: String,
    pub action: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
}

fn log_path(data_dir: &Path) -> PathBuf {
    data_dir.join("audit.jsonl")
}

/// Ereignis anhängen; Fehler werden nur protokolliert (Audit darf die
/// eigentliche Aktion niemals verhindern).
pub fn log(data_dir: &Path, user: &str, action: &str, detail: &str, ip: Option<&str>) {
    let ev = AuditEvent {
        ts: now_epoch(),
        user: clip(user, MAX_USER_CHARS),
        action: clip(action, MAX_ACTION_CHARS),
        detail: clip(detail, MAX_DETAIL_CHARS),
        ip: ip.map(|s| clip(s, 64)),
    };
    let path = log_path(data_dir);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    // Rotation, bevor die Datei zu groß wird
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            rotate(data_dir);
        }
    }
    let line = match serde_json::to_string(&ev) {
        Ok(l) => l + "\n",
        Err(_) => return,
    };
    let res = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
    if let Err(e) = res {
        tracing::warn!("Audit-Log schreiben fehlgeschlagen: {e}");
    }
    // Auch ins App-Log (Viewer „Logging“), dort mit Kategorie/Level
    crate::applog::from_audit(&ev.user, &ev.action, &ev.detail, ev.ip.as_deref());
    // SIEM-Export (Wazuh/Syslog/Webhook), best effort, niemals blockierend
    crate::siem::emit(data_dir, &ev);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
}

/// Letzte `limit` Ereignisse lesen (neueste zuerst).
pub fn read_recent(data_dir: &Path, limit: usize) -> Vec<AuditEvent> {
    let mut events = Vec::new();
    for path in [log_path(data_dir)] {
        if let Ok(content) = fs::read_to_string(path) {
            for line in content.lines() {
                if let Ok(ev) = serde_json::from_str::<AuditEvent>(line) {
                    events.push(ev);
                }
            }
        }
    }
    // Datei ist chronologisch (Append): Umkehren liefert neueste zuerst –
    // auch bei identischen Sekunden-Zeitstempeln stabil.
    events.reverse();
    events.truncate(limit);
    events
}

/// Aufbewahrung: Ereignisse älter als `days` Tage entfernen (DSGVO-
/// Speicherbegrenzung) – in der aktuellen Datei und allen Sicherungen.
/// Atomares Umschreiben je Datei; leere Sicherungen werden gelöscht.
pub fn purge_older_than(data_dir: &Path, days: i64) {
    if days <= 0 {
        return;
    }
    let cutoff = now_epoch() - days * 86400;
    for (i, path) in all_paths(data_dir).into_iter().enumerate() {
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let kept: String = content
            .lines()
            .filter(|line| {
                serde_json::from_str::<AuditEvent>(line)
                    .map(|ev| ev.ts >= cutoff)
                    .unwrap_or(true) // unlesbare Zeilen bleiben erhalten
            })
            .collect::<Vec<_>>()
            .join("\n");
        if kept.is_empty() && i > 0 {
            let _ = fs::remove_file(&path);
        } else {
            let _ = fs::write(
                &path,
                if kept.is_empty() {
                    String::new()
                } else {
                    kept + "\n"
                },
            );
        }
    }
}

/// Betroffenenrecht (Art. 17): Benutzerbezogene Audit-Einträge pseudonymisieren.
/// Benutzername wird durch einen SHA-256-Pseudonym-Hash ersetzt, die IP gelöscht.
pub fn anonymize_user(data_dir: &Path, username: &str) {
    for path in all_paths(data_dir) {
        anonymize_file(&path, username);
    }
}

fn anonymize_file(path: &Path, username: &str) {
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    let pseudo = format!(
        "anon-{}",
        sha2::Sha256::digest(username.to_lowercase().as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            .chars()
            .take(16)
            .collect::<String>()
    );
    let mut changed = false;
    let mut out = String::new();
    for line in content.lines() {
        match serde_json::from_str::<AuditEvent>(line) {
            Ok(mut ev) if ev.user.eq_ignore_ascii_case(username) => {
                ev.user = pseudo.clone();
                ev.ip = None;
                out.push_str(&serde_json::to_string(&ev).unwrap_or_default());
                out.push('\n');
                changed = true;
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    if changed {
        let _ = fs::write(path, out);
    }
}

/// Benutzerspezifische Ereignisse für den Datenexport (Auskunft, Art. 15).
pub fn events_for_user(data_dir: &Path, username: &str, limit: usize) -> Vec<AuditEvent> {
    read_recent(data_dir, usize::MAX)
        .into_iter()
        .filter(|ev| ev.user.eq_ignore_ascii_case(username))
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_roundtrip() {
        let dir = std::env::temp_dir().join(format!("audit-test-{}", uuid::Uuid::new_v4()));
        log(&dir, "admin", "login.ok", "von Test", Some("127.0.0.1"));
        log(&dir, "bob", "conn.create", "Server A", None);
        let ev = read_recent(&dir, 10);
        assert_eq!(ev.len(), 2);
        // Neueste zuerst
        assert_eq!(ev[0].action, "conn.create");
        assert_eq!(ev[1].action, "login.ok");
        assert_eq!(ev[1].ip.as_deref(), Some("127.0.0.1"));
        // Limit greift
        assert_eq!(read_recent(&dir, 1).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn purge_and_anonymize() {
        let dir = std::env::temp_dir().join(format!("audit-test-{}", uuid::Uuid::new_v4()));
        // 100 Tage altes Ereignis direkt in die Datei schreiben
        let old = AuditEvent {
            ts: now_epoch() - 100 * 86400,
            user: "alice".to_string(),
            action: "old".to_string(),
            detail: String::new(),
            ip: Some("192.0.2.1".to_string()),
        };
        fs::create_dir_all(&dir).unwrap();
        fs::write(log_path(&dir), serde_json::to_string(&old).unwrap() + "\n").unwrap();
        log(&dir, "bob", "new", "neu", None);

        purge_older_than(&dir, 90);
        let ev = read_recent(&dir, 10);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "new");

        anonymize_user(&dir, "bob");
        let ev = read_recent(&dir, 10);
        assert!(ev[0].user.starts_with("anon-"));
        assert!(ev[0].ip.is_none());
        assert_eq!(events_for_user(&dir, "alice", 10).len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn long_fields_are_clipped() {
        let dir = std::env::temp_dir().join(format!("audit-test-{}", uuid::Uuid::new_v4()));
        let huge = "x".repeat(MAX_BYTES as usize);
        log(&dir, &huge, "login.fail", &huge, Some("192.0.2.1"));
        let size = fs::metadata(log_path(&dir)).unwrap().len();
        assert!(size < 4096, "Zeile zu groß: {size}");
        let ev = read_recent(&dir, 1);
        assert_eq!(ev[0].user.chars().count(), MAX_USER_CHARS + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotation_keeps_several_backups() {
        let dir = std::env::temp_dir().join(format!("audit-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        for round in 0..(BACKUPS + 2) {
            // Aktuelle Datei über das Limit bringen, dann rotiert der nächste Eintrag
            let mut f = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path(&dir))
                .unwrap();
            f.write_all(&vec![b'x'; (MAX_BYTES + 1) as usize]).unwrap();
            drop(f);
            log(&dir, "admin", "test", &format!("Runde {round}"), None);
        }
        for n in 1..=BACKUPS {
            assert!(backup_path(&dir, n).exists(), "Sicherung {n} fehlt");
        }
        assert!(!backup_path(&dir, BACKUPS + 1).exists());
        // Sicherung 1 enthält die vorherige Runde
        let b1 = fs::read_to_string(backup_path(&dir, 1)).unwrap();
        assert!(b1.contains(&format!("Runde {}", BACKUPS)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotation_keeps_single_backup() {
        let dir = std::env::temp_dir().join(format!("audit-test-{}", uuid::Uuid::new_v4()));
        // Datei künstlich über das Limit bringen
        fs::create_dir_all(&dir).unwrap();
        fs::write(log_path(&dir), vec![b'x'; (MAX_BYTES + 1) as usize]).unwrap();
        log(&dir, "admin", "test", "nach Rotation", None);
        assert!(log_path(&dir).with_extension("jsonl.1").exists());
        let ev = read_recent(&dir, 10);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "test");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
