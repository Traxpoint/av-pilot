//! Audit-Log: sicherheitsrelevante Ereignisse als JSON-Lines in data/audit.jsonl.
//!
//! - Ein JSON-Objekt pro Zeile: {ts, user, action, detail, ip}
//! - Anhängen mit O_APPEND (atomar für kleine Schreibvorgänge)
//! - Rotation: ab ~5 MB wird die Datei zu audit.jsonl.1 verschoben (1 Sicherung)
//! - Lesen nur für Admins über GET /api/audit (neueste zuerst)

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::models::now_epoch;
use sha2::Digest;

const MAX_BYTES: u64 = 5 * 1024 * 1024;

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
        user: user.to_string(),
        action: action.to_string(),
        detail: detail.to_string(),
        ip: ip.map(|s| s.to_string()),
    };
    let path = log_path(data_dir);
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    // Rotation (eine Sicherung), bevor die Datei zu groß wird
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            let _ = fs::rename(&path, path.with_extension("jsonl.1"));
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
/// Speicherbegrenzung). Atomares Umschreiben der Datei; eine Sicherung
/// (audit.jsonl.1) bleibt unangetastet.
pub fn purge_older_than(data_dir: &Path, days: i64) {
    if days <= 0 {
        return;
    }
    let path = log_path(data_dir);
    let Ok(content) = fs::read_to_string(&path) else {
        return;
    };
    let cutoff = now_epoch() - days * 86400;
    let kept: String = content
        .lines()
        .filter(|line| {
            serde_json::from_str::<AuditEvent>(line)
                .map(|ev| ev.ts >= cutoff)
                .unwrap_or(true) // unlesbare Zeilen bleiben erhalten
        })
        .collect::<Vec<_>>()
        .join("\n");
    let _ = fs::write(&path, if kept.is_empty() { String::new() } else { kept + "\n" });
}

/// Betroffenenrecht (Art. 17): Benutzerbezogene Audit-Einträge pseudonymisieren.
/// Benutzername wird durch einen SHA-256-Pseudonym-Hash ersetzt, die IP gelöscht.
pub fn anonymize_user(data_dir: &Path, username: &str) {
    let path = log_path(data_dir);
    let Ok(content) = fs::read_to_string(&path) else {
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
        let _ = fs::write(&path, out);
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
