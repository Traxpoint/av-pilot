//! Geräte-Inventar in SQLite (`data/devices/inventory.db`).
//!
//! Ersetzt seit v1.38.0 die Datei `devices.json`. Gründe (24/7-Betrieb):
//! - Schreiben in Transaktionen: ein Absturz, Stromausfall oder hartes Beenden des
//!   Containers hinterlässt nie eine halb geschriebene Geräteliste.
//! - Nur geänderte Geräte werden geschrieben (statt der ganzen Liste nach jeder
//!   Abfrage): schont die SSD des Align Controllers. `last_seen` allein wird höchstens
//!   alle [`LAST_SEEN_PERSIST`] Sekunden je Gerät gespeichert.
//! - Alle Schreibvorgänge laufen über eine Sperre, gleichzeitige Abfragen können sich
//!   nicht gegenseitig überschreiben.
//! - Eine nicht lesbare Zeile wird übersprungen und gemeldet, aber nie gelöscht.
//!
//! Eigene Datei (nicht `monitoring.db`), damit Wartung/VACUUM/Löschen des Verlaufs
//! und der In-Memory-Notbetrieb der Monitoring-Datenbank die Konfiguration nicht berühren.
//! Geheimnisse liegen weiterhin nur verschlüsselt in `secrets.json`.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};

use crate::devices::{Device, GlobalSettings};

/// `last_seen` ohne sonstige Änderung höchstens so oft je Gerät schreiben (Sekunden)
pub const LAST_SEEN_PERSIST: i64 = 600;
const SCHEMA_VERSION: i64 = 1;

/// Zuletzt geschriebener Stand eines Geräts (zum Erkennen echter Änderungen)
#[derive(Clone, Copy)]
struct Written {
    /// Hash des Geräts ohne `last_seen`
    core: u64,
    last_seen: Option<i64>,
}

struct Inner {
    conn: Connection,
    written: HashMap<String, Written>,
    settings: Option<u64>,
}

/// Ergebnis des Ladens
#[derive(Default)]
pub struct Loaded {
    pub devices: Vec<Device>,
    pub settings: Option<GlobalSettings>,
    /// Zeilen, die nicht gelesen werden konnten (bleiben unverändert in der Datenbank)
    pub skipped: Vec<String>,
}

/// Kennzahlen für die Datenbank-Ansicht und die Health-Prüfung
#[derive(Debug, Clone, serde::Serialize)]
pub struct InventoryStats {
    pub file: &'static str,
    pub size_bytes: u64,
    pub devices: i64,
    pub in_memory: bool,
    pub error: Option<String>,
    pub writes: u64,
    pub last_write: Option<i64>,
    pub migrated_at: Option<i64>,
}

pub struct InventoryDb {
    inner: Mutex<Inner>,
    path: PathBuf,
    in_memory: bool,
    error: Option<String>,
    writes: Mutex<(u64, Option<i64>)>,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// JSON des Geräts und Hash ohne `last_seen`
fn encode(d: &Device) -> serde_json::Result<(String, Written)> {
    let full = serde_json::to_string(d)?;
    let mut v = serde_json::to_value(d)?;
    if let Some(o) = v.as_object_mut() {
        o.remove("last_seen");
    }
    let core = hash_str(&v.to_string());
    Ok((
        full,
        Written {
            core,
            last_seen: d.last_seen,
        },
    ))
}

fn init(c: &Connection, durable: bool) -> rusqlite::Result<()> {
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    if durable {
        let _: String = c.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
        // Konfiguration: selten geschrieben, daher volle Dauerhaftigkeit
        c.execute_batch("PRAGMA synchronous = FULL;")?;
    }
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS devices (
           id      TEXT PRIMARY KEY,
           name    TEXT NOT NULL,
           host    TEXT NOT NULL,
           grp     TEXT NOT NULL,
           data    TEXT NOT NULL,   -- Gerät als JSON (ohne Geheimnisse)
           updated INTEGER NOT NULL
         ) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS settings (
           key     TEXT PRIMARY KEY,
           data    TEXT NOT NULL,
           updated INTEGER NOT NULL
         ) WITHOUT ROWID;",
    )?;
    c.execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES ('schema_version', ?1)",
        [SCHEMA_VERSION.to_string()],
    )?;
    Ok(())
}

impl InventoryDb {
    /// Öffnet (oder erzeugt) `<dir>/inventory.db`. Ist die Datei nicht nutzbar, läuft die
    /// App mit einer In-Memory-Datenbank weiter und meldet das (Health-Prüfung, DB-Ansicht).
    pub fn open(dir: &Path) -> Self {
        let _ = std::fs::create_dir_all(dir);
        let path = dir.join("inventory.db");
        let (conn, in_memory, error) = match Connection::open(&path)
            .and_then(|c| init(&c, true).map(|_| c))
        {
            Ok(c) => (c, false, None),
            Err(e) => {
                let msg = format!("Inventar-Datenbank {} nicht nutzbar: {e}", path.display());
                tracing::error!("{msg} – Notbetrieb im Arbeitsspeicher, Änderungen gehen beim Neustart verloren");
                let c = Connection::open_in_memory().expect("SQLite in-memory");
                init(&c, false).expect("SQLite-Schema");
                (c, true, Some(msg))
            }
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for p in [
                path.clone(),
                dir.join("inventory.db-wal"),
                dir.join("inventory.db-shm"),
            ] {
                if p.exists() {
                    let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
                }
            }
        }
        Self {
            inner: Mutex::new(Inner {
                conn,
                written: HashMap::new(),
                settings: None,
            }),
            path,
            in_memory,
            error,
            writes: Mutex::new((0, None)),
        }
    }

    pub fn in_memory(&self) -> bool {
        self.in_memory
    }

    pub fn error(&self) -> Option<String> {
        self.error.clone()
    }

    pub fn meta(&self, key: &str) -> Option<String> {
        let g = self.inner.lk();
        g.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| {
                r.get::<_, String>(0)
            })
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        let g = self.inner.lk();
        g.conn
            .execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                params![key, value],
            )
            .map(|_| ())
    }

    /// Lädt alle Geräte und Einstellungen und merkt sich den geschriebenen Stand.
    pub fn load(&self) -> Loaded {
        let mut g = self.inner.lk();
        let mut out = Loaded::default();
        let rows: Vec<(String, String)> = (|| -> rusqlite::Result<Vec<(String, String)>> {
            let mut st = g
                .conn
                .prepare("SELECT id, data FROM devices ORDER BY name COLLATE NOCASE, id")?;
            let it = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            it.collect()
        })()
        .unwrap_or_else(|e| {
            tracing::error!("Inventar lesen fehlgeschlagen: {e}");
            Vec::new()
        });
        let mut written = HashMap::new();
        for (id, data) in rows {
            match serde_json::from_str::<Device>(&data) {
                Ok(d) => {
                    if let Ok((_, w)) = encode(&d) {
                        written.insert(d.id.clone(), w);
                    }
                    out.devices.push(d);
                }
                Err(e) => {
                    tracing::error!(
                        "Inventar: Gerät {id} nicht lesbar ({e}) – bleibt unverändert gespeichert"
                    );
                    out.skipped.push(id);
                }
            }
        }
        let settings: Option<String> = g
            .conn
            .query_row("SELECT data FROM settings WHERE key = 'global'", [], |r| {
                r.get(0)
            })
            .optional()
            .ok()
            .flatten();
        if let Some(s) = settings {
            match serde_json::from_str::<GlobalSettings>(&s) {
                Ok(gs) => {
                    g.settings = serde_json::to_string(&gs).ok().map(|j| hash_str(&j));
                    out.settings = Some(gs);
                }
                Err(e) => {
                    tracing::error!("Inventar: Einstellungen nicht lesbar ({e}) – Standardwerte, gespeicherte Zeile bleibt bis zur nächsten Änderung");
                    // settings-Hash bleibt None → wird erst bei einer echten Änderung überschrieben
                    g.settings = serde_json::to_string(&GlobalSettings::default())
                        .ok()
                        .map(|j| hash_str(&j));
                }
            }
        }
        g.written = written;
        out
    }

    /// Schreibt alle Änderungen gegenüber dem zuletzt geschriebenen Stand in einer
    /// Transaktion. `snapshot` wird unter der Inventar-Sperre aufgerufen, damit zwei
    /// gleichzeitige Speichervorgänge nie einen älteren Stand über einen neueren legen.
    /// Der Snapshot darf auch nur einzelne Geräte enthalten (schneller Pfad nach einer
    /// Abfrage); gelöscht wird nur über [`InventoryDb::delete_missing`].
    pub fn save_with<F>(&self, snapshot: F) -> rusqlite::Result<usize>
    where
        F: FnOnce() -> (Vec<Device>, Option<GlobalSettings>),
    {
        let mut g = self.inner.lk();
        let (devices, settings) = snapshot();
        let ts = now();
        let mut upserts: Vec<(Device, String, Written)> = Vec::new();
        for d in devices {
            let (json, w) =
                encode(&d).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
            let changed = match g.written.get(&d.id) {
                None => true,
                Some(old) if old.core != w.core => true,
                Some(old) => match (old.last_seen, w.last_seen) {
                    (a, b) if a == b => false,
                    (Some(a), Some(b)) => b - a >= LAST_SEEN_PERSIST || b < a,
                    _ => true,
                },
            };
            if changed {
                upserts.push((d, json, w));
            }
        }
        let settings_json = match &settings {
            Some(s) => {
                let j = serde_json::to_string(s)
                    .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
                let h = hash_str(&j);
                if g.settings != Some(h) {
                    Some((j, h))
                } else {
                    None
                }
            }
            None => None,
        };
        if upserts.is_empty() && settings_json.is_none() {
            return Ok(0);
        }
        let n = upserts.len() + settings_json.is_some() as usize;
        let tx = g.conn.transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO devices (id, name, host, grp, data, updated) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, host = excluded.host, grp = excluded.grp,
                   data = excluded.data, updated = excluded.updated",
            )?;
            for (d, json, _) in &upserts {
                st.execute(params![d.id, d.name, d.host, d.group, json, ts])?;
            }
            if let Some((j, _)) = &settings_json {
                tx.execute(
                    "INSERT INTO settings (key, data, updated) VALUES ('global', ?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET data = excluded.data, updated = excluded.updated",
                    params![j, ts],
                )?;
            }
        }
        tx.commit()?;
        for (d, _, w) in upserts {
            g.written.insert(d.id, w);
        }
        if let Some((_, h)) = settings_json {
            g.settings = Some(h);
        }
        drop(g);
        let mut w = self.writes.lk();
        w.0 += 1;
        w.1 = Some(ts);
        Ok(n)
    }

    /// Entfernt Geräte, die nicht mehr in `keep` stehen (nur zuvor geladene/geschriebene;
    /// nicht lesbare Zeilen bleiben erhalten).
    pub fn delete_missing(&self, keep: &[String]) -> rusqlite::Result<usize> {
        let mut g = self.inner.lk();
        let keep: std::collections::HashSet<&str> = keep.iter().map(|s| s.as_str()).collect();
        let gone: Vec<String> = g
            .written
            .keys()
            .filter(|id| !keep.contains(id.as_str()))
            .cloned()
            .collect();
        if gone.is_empty() {
            return Ok(0);
        }
        let tx = g.conn.transaction()?;
        for id in &gone {
            tx.execute("DELETE FROM devices WHERE id = ?1", [id])?;
        }
        tx.commit()?;
        for id in &gone {
            g.written.remove(id);
        }
        Ok(gone.len())
    }

    /// Kurzer Checkpoint (beim Herunterfahren)
    pub fn checkpoint(&self) {
        let g = self.inner.lk();
        let _ = g.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }

    pub fn stats(&self) -> InventoryStats {
        let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let devices = {
            let g = self.inner.lk();
            g.conn
                .query_row("SELECT COUNT(*) FROM devices", [], |r| r.get::<_, i64>(0))
                .unwrap_or(0)
        };
        let (writes, last_write) = *self.writes.lk();
        let wal = self.path.with_file_name("inventory.db-wal");
        InventoryStats {
            file: "devices/inventory.db",
            size_bytes: if self.in_memory {
                0
            } else {
                size(&self.path) + size(&wal)
            },
            devices,
            in_memory: self.in_memory,
            error: self.error.clone(),
            writes,
            last_write,
            migrated_at: self.meta("migrated_json").and_then(|v| v.parse().ok()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str, name: &str) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            host: "10.0.0.1".into(),
            ..Default::default()
        }
    }

    #[test]
    fn writes_only_changes_and_throttles_last_seen() {
        let dir = std::env::temp_dir().join(format!("inv-test-{}", uuid::Uuid::new_v4()));
        let db = InventoryDb::open(&dir);
        assert!(!db.in_memory());
        let mut a = dev("a", "Encoder");
        let b = dev("b", "Decoder");
        assert_eq!(
            db.save_with(|| (vec![a.clone(), b.clone()], Some(GlobalSettings::default())))
                .unwrap(),
            3
        );
        // unverändert → kein Schreibvorgang
        assert_eq!(
            db.save_with(|| (vec![a.clone(), b.clone()], Some(GlobalSettings::default())))
                .unwrap(),
            0
        );
        // nur last_seen, knapp danach → gedrosselt
        a.last_seen = Some(1_000);
        assert_eq!(db.save_with(|| (vec![a.clone()], None)).unwrap(), 1); // None → Some
        a.last_seen = Some(1_100);
        assert_eq!(db.save_with(|| (vec![a.clone()], None)).unwrap(), 0);
        a.last_seen = Some(1_000 + LAST_SEEN_PERSIST);
        assert_eq!(db.save_with(|| (vec![a.clone()], None)).unwrap(), 1);
        // echte Änderung → sofort
        a.name = "Encoder FOH".into();
        assert_eq!(db.save_with(|| (vec![a.clone()], None)).unwrap(), 1);
        // Löschen
        assert_eq!(db.delete_missing(&["a".to_string()]).unwrap(), 1);
        drop(db);
        // Neu öffnen: Stand erhalten
        let db = InventoryDb::open(&dir);
        let l = db.load();
        assert_eq!(l.devices.len(), 1);
        assert_eq!(l.devices[0].name, "Encoder FOH");
        assert!(l.settings.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_rows_are_kept() {
        let dir = std::env::temp_dir().join(format!("inv-test-{}", uuid::Uuid::new_v4()));
        let db = InventoryDb::open(&dir);
        db.save_with(|| (vec![dev("a", "A")], None)).unwrap();
        {
            let g = db.inner.lk();
            g.conn.execute("INSERT INTO devices (id, name, host, grp, data, updated) VALUES ('x', 'X', '', '', '{kaputt', 0)", []).unwrap();
        }
        drop(db);
        let db = InventoryDb::open(&dir);
        let l = db.load();
        assert_eq!(l.devices.len(), 1);
        assert_eq!(l.skipped, vec!["x".to_string()]);
        // Löschen fehlender Geräte entfernt die unlesbare Zeile nicht
        db.delete_missing(&["a".to_string()]).unwrap();
        assert_eq!(db.stats().devices, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
