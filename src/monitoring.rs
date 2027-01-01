//! Monitoring-Datenbank: alle periodisch erfassten Daten (SNMP-/TCP-Abfragen der
//! Geräte, empfangene Traps) liegen in einer eingebetteten SQLite-Datenbank
//! `data/monitoring.db` (WAL-Modus, 0600). Kein zusätzlicher Dienst nötig.
//!
//! Tabellen:
//! - `samples`        Rohwerte jeder Abfrage (Status, SNMP/TCP ok, Schnittstellen, Antwortzeit)
//! - `samples_hourly` Stundenwerte (Verdichtung der Rohwerte)
//! - `traps`          empfangene SNMP-Traps/Informs (ohne Community)
//! - `metric_samples` Messwerte für Schwellwerte (je Gerät und Messgröße das Maximum
//!   bzw. die Summe über alle Instanzen, siehe `metrics.rs`)
//! - `metric_hourly`  Stundenwerte der Messwerte (Mittel, Maximum)
//! - `alerts`         Alarme (Schwellwertverletzungen) mit Beginn, Ende, Quittierung
//! - `meta`           Schema-Version und Verdichtungsstand
//!
//! Aufbewahrung (DSGVO-Speicherbegrenzung, stündlicher Wartungslauf):
//! - Rohwerte: `MONITORING_RAW_DAYS` (Default 7), danach nur noch Stundenwerte
//! - Stundenwerte: `MONITORING_RETENTION_DAYS` (Default 365)
//! - Traps: `TRAP_RETENTION_DAYS` (Default wie `AUDIT_RETENTION_DAYS`, sonst 90),
//!   da Traps Quelladressen und SNMPv3-Benutzernamen enthalten können
//! - beendete Alarme: `ALERT_RETENTION_DAYS` (Default 365); Messwerte wie Abfragen
//! - 0 = unbegrenzt
//!
//! Alte Trap-Logs (`data/devices/traps.jsonl`) werden beim ersten Start einmalig
//! übernommen und danach gelöscht.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::devices::{DeviceStatus, TrapRecord};

const SCHEMA_VERSION: i64 = 4;
/// Obergrenze gespeicherter Traps (Schutz vor Trap-Fluten)
pub const MAX_TRAP_ROWS: i64 = 100_000;
const HOUR: i64 = 3600;
const DAY: i64 = 86_400;

/// Aufbewahrungsfristen in Tagen (0 = unbegrenzt)
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Retention {
    pub raw_days: i64,
    pub hourly_days: i64,
    pub trap_days: i64,
    pub alert_days: i64,
    /// Größengrenze der belegten Datenbankseiten in MB (0 = keine); bei Überschreitung
    /// werden die ältesten Rohwerte, danach die ältesten Stundenwerte gelöscht
    pub max_mb: i64,
}

impl Default for Retention {
    fn default() -> Self {
        Self {
            raw_days: 7,
            hourly_days: 365,
            trap_days: 90,
            alert_days: 365,
            max_mb: 5120,
        }
    }
}

impl Retention {
    pub fn from_env() -> Self {
        let num = |k: &str| {
            crate::appcfg::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<i64>().ok())
                .filter(|v| *v >= 0)
        };
        let d = Self::default();
        Self {
            // Rohwerte mindestens 1 Tag, sonst gibt es nichts zu verdichten
            raw_days: num("MONITORING_RAW_DAYS")
                .map(|v| v.max(1))
                .unwrap_or(d.raw_days),
            hourly_days: num("MONITORING_RETENTION_DAYS").unwrap_or(d.hourly_days),
            trap_days: num("TRAP_RETENTION_DAYS")
                .or_else(|| num("AUDIT_RETENTION_DAYS"))
                .unwrap_or(d.trap_days),
            alert_days: num("ALERT_RETENTION_DAYS").unwrap_or(d.alert_days),
            // 0 = keine Grenze, sonst mindestens 100 MB
            max_mb: num("MONITORING_MAX_MB")
                .map(|v| if v == 0 { 0 } else { v.max(100) })
                .unwrap_or(d.max_mb),
        }
    }
}

/// Eintrag der Benachrichtigungs-Warteschlange
#[derive(Debug, Clone, Default)]
pub struct OutboxItem {
    pub id: i64,
    pub created: i64,
    pub channel: String,
    pub source: String,
    pub subject: String,
    pub body: String,
    pub target: String,
    pub attempts: i64,
    #[allow(dead_code)] // aus der Datenbank gelesen, für spätere Anzeige
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct OutboxStats {
    pub pending: i64,
    pub oldest_pending: Option<i64>,
    pub sent_24h: i64,
    pub failed_24h: i64,
    pub last_error: Option<String>,
}

fn now_ts() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Ein Punkt der Verlaufskurve (roh oder Stundenwert)
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HistoryPoint {
    pub ts: i64,
    /// Anzahl Abfragen / davon „up“ / „down“
    pub n: i64,
    pub up: i64,
    pub down: i64,
    pub ifs_up: Option<f64>,
    pub ifs_down: Option<f64>,
    pub rtt_ms: Option<f64>,
    pub rtt_max_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct History {
    /// "raw" | "hour"
    pub resolution: &'static str,
    pub from: i64,
    pub to: i64,
    pub points: Vec<HistoryPoint>,
    /// Verfügbarkeit in Prozent (up / (up + down)), None ohne Messwerte
    pub availability: Option<f64>,
}

/// Kennzahlen einer Tabelle für den Wartungs-Tab
#[derive(Debug, Clone, Default, Serialize)]
pub struct TableStats {
    pub name: &'static str,
    pub rows: i64,
    /// belegte Bytes inkl. Indizes (dbstat), None wenn nicht verfügbar
    pub bytes: Option<i64>,
    pub oldest: Option<i64>,
    pub newest: Option<i64>,
    pub devices: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DbStats {
    pub path: String,
    /// Datenbankdatei + WAL
    pub size_bytes: u64,
    pub file_bytes: u64,
    pub wal_bytes: u64,
    pub page_size: i64,
    pub page_count: i64,
    /// freie (wiederverwendbare) Seiten; per VACUUM freigebbar
    pub free_pages: i64,
    pub journal_mode: String,
    pub sqlite_version: String,
    pub schema_version: i64,
    pub samples: i64,
    pub hourly: i64,
    pub traps: i64,
    pub metrics: i64,
    pub alerts: i64,
    pub tables: Vec<TableStats>,
    /// bis hierher (Unix-Zeit) sind Rohwerte zu Stundenwerten verdichtet
    pub aggregated_until: Option<i64>,
    pub last_maintenance: Option<i64>,
    pub last_vacuum: Option<i64>,
    pub last_integrity_check: Option<i64>,
    pub last_integrity_ok: Option<bool>,
    /// freier/gesamter Speicher des Datenträgers mit dem Datenverzeichnis
    pub disk_free_bytes: Option<u64>,
    pub disk_total_bytes: Option<u64>,
    pub retention: Option<Retention>,
    /// Datenbank liegt nur im Arbeitsspeicher (Datei nicht nutzbar)
    pub in_memory: bool,
}

pub struct MonitorDb {
    /// Schreibverbindung: alle Änderungen laufen nacheinander hierüber
    conn: Mutex<Connection>,
    /// Leseverbindungen (WAL: Lesen läuft parallel zum Schreiben). Leer bei der
    /// In-Memory-Datenbank – dann liest `read` über die Schreibverbindung.
    readers: Vec<Mutex<Connection>>,
    /// reihum vergebene Leseverbindung, wenn alle belegt sind
    next_reader: std::sync::atomic::AtomicUsize,
    /// Puffer für Abfrage-Ergebnisse (Proben, Messwerte): wird gesammelt in einer
    /// Transaktion geschrieben (`flush`), statt je Gerät einzeln. Nur aktiv nach
    /// `enable_batching` (im Betrieb), sonst wird sofort geschrieben.
    pending: Mutex<Vec<PendingRow>>,
    batching: std::sync::atomic::AtomicBool,
    path: std::path::PathBuf,
    in_memory: bool,
    /// zuletzt gelesene Werte für Zustandsprüfungen, die nie auf die Datenbank warten
    /// dürfen (/healthz, Partner-Heartbeat), z. B. während VACUUM oder Wartung
    quick: Mutex<(OutboxStats, i64)>,
}

fn state_code(s: &str) -> i64 {
    match s {
        "up" => 1,
        "down" => 2,
        _ => 0,
    }
}

fn used_bytes_on(c: &Connection) -> rusqlite::Result<i64> {
    let ps: i64 = c.query_row("PRAGMA page_size", [], |r| r.get(0))?;
    let pc: i64 = c.query_row("PRAGMA page_count", [], |r| r.get(0))?;
    let fl: i64 = c.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
    Ok((pc - fl) * ps)
}

fn outbox_stats_on(c: &Connection) -> rusqlite::Result<OutboxStats> {
    let one = |q: &str| {
        c.query_row(q, [], |r| r.get::<_, Option<i64>>(0))
            .map(|v| v.unwrap_or(0))
    };
    Ok(OutboxStats {
        pending: one("SELECT COUNT(*) FROM outbox WHERE sent_at IS NULL AND failed_at IS NULL")?,
        oldest_pending: c.query_row("SELECT MIN(created) FROM outbox WHERE sent_at IS NULL AND failed_at IS NULL", [], |r| r.get(0))?,
        sent_24h: one(&format!("SELECT COUNT(*) FROM outbox WHERE sent_at > {}", now_ts() - DAY))?,
        failed_24h: one(&format!("SELECT COUNT(*) FROM outbox WHERE failed_at > {}", now_ts() - DAY))?,
        last_error: c
            .query_row("SELECT last_error FROM outbox WHERE last_error IS NOT NULL ORDER BY id DESC LIMIT 1", [], |r| r.get(0))
            .optional()?
            .flatten(),
    })
}

/// Zeilen je Transaktion beim Schreiben eines Demo-Verlaufs (`MonitorDb::demo_insert`).
const DEMO_CHUNK: usize = 2000;
/// Pause zwischen zwei Blöcken, damit andere Zugriffe die Sperre bekommen.
const DEMO_CHUNK_PAUSE_MS: u64 = 5;
/// Anzahl der Leseverbindungen (Oberfläche, Statusseite, Auswertungen).
const READERS: usize = 3;
/// Ab so vielen gepufferten Zeilen schreibt der Aufrufer selbst (sonst der Takt in `flush`).
const FLUSH_ROWS: usize = 500;

/// Gepuffertes Abfrage-Ergebnis (siehe `MonitorDb::flush`).
enum PendingRow {
    Sample(String, DeviceStatus, Option<u32>),
    Metrics(String, i64, Vec<(String, f64)>),
}

impl PendingRow {
    fn rows(&self) -> usize {
        match self {
            PendingRow::Sample(..) => 1,
            PendingRow::Metrics(_, _, v) => v.len(),
        }
    }
}

const INSERT_SAMPLE: &str = "INSERT INTO samples (device_id, ts, state, snmp_ok, tcp_ok, ifs_up, ifs_down, rtt_ms, uptime, error)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
const INSERT_METRIC: &str =
    "INSERT INTO metric_samples (device_id, ts, metric, value) VALUES (?1, ?2, ?3, ?4)";

/// Schreibt gepufferte Zeilen in einer Transaktion.
fn write_rows(c: &Connection, rows: &[PendingRow]) -> rusqlite::Result<()> {
    c.execute_batch("BEGIN")?;
    let res = (|| {
        for r in rows {
            match r {
                PendingRow::Sample(id, st, rtt) => {
                    c.prepare_cached(INSERT_SAMPLE)?.execute(params![
                        id,
                        st.checked_at,
                        state_code(&st.state),
                        st.snmp_ok,
                        st.tcp_ok,
                        st.ifs_up,
                        st.ifs_down,
                        rtt,
                        st.uptime,
                        st.error
                    ])?;
                }
                PendingRow::Metrics(id, ts, values) => {
                    let mut q = c.prepare_cached(INSERT_METRIC)?;
                    for (m, v) in values {
                        if v.is_finite() {
                            q.execute(params![id, ts, m, v])?;
                        }
                    }
                }
            }
        }
        Ok(())
    })();
    match res {
        Ok(()) => c.execute_batch("COMMIT"),
        Err(e) => {
            let _ = c.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

/// Öffnet eine Leseverbindung auf die Datenbankdatei. `query_only` verhindert
/// versehentliches Schreiben; die Schreibverbindung hat WAL bereits eingeschaltet.
fn open_reader(path: &Path) -> rusqlite::Result<Connection> {
    let c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.execute_batch("PRAGMA query_only = ON;")?;
    Ok(c)
}

impl MonitorDb {
    /// Öffnet (oder erzeugt) `data/monitoring.db`. Schlägt das fehl, wird eine
    /// In-Memory-Datenbank verwendet (die App bleibt nutzbar, Verlauf geht beim Neustart verloren).
    pub fn open(data_dir: &Path) -> Self {
        let path = data_dir.join("monitoring.db");
        let _ = std::fs::create_dir_all(data_dir);
        let mut in_memory = false;
        let conn = match Connection::open(&path).and_then(|c| init(&c).map(|_| c)) {
            Ok(c) => c,
            Err(e) => {
                in_memory = true;
                tracing::error!(
                    "Monitoring-Datenbank {} nicht nutzbar ({e}) – verwende In-Memory-Datenbank",
                    path.display()
                );
                let c = Connection::open_in_memory().expect("SQLite in-memory");
                init(&c).expect("SQLite-Schema");
                c
            }
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for p in [
                path.clone(),
                data_dir.join("monitoring.db-wal"),
                data_dir.join("monitoring.db-shm"),
            ] {
                if p.exists() {
                    let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
                }
            }
        }
        let readers = if in_memory {
            Vec::new()
        } else {
            (0..READERS)
                .filter_map(|_| {
                    open_reader(&path)
                        .map_err(|e| {
                            tracing::warn!(
                                "Leseverbindung zur Monitoring-Datenbank nicht möglich: {e}"
                            )
                        })
                        .ok()
                        .map(Mutex::new)
                })
                .collect()
        };
        let db = Self {
            conn: Mutex::new(conn),
            readers,
            next_reader: std::sync::atomic::AtomicUsize::new(0),
            pending: Mutex::new(Vec::new()),
            batching: std::sync::atomic::AtomicBool::new(false),
            path,
            in_memory,
            quick: Mutex::new((OutboxStats::default(), 0)),
        };
        db.migrate_trap_jsonl(&data_dir.join("devices").join("traps.jsonl"));
        db
    }

    /// Datenbank läuft nur im Arbeitsspeicher (Datei nicht nutzbar)
    pub fn is_in_memory(&self) -> bool {
        self.in_memory
    }

    /// WAL in die Datenbankdatei übernehmen (beim Herunterfahren)
    pub fn checkpoint(&self) {
        self.flush();
        let _ = self.with(|c| c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);"));
    }

    fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
        let c = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        f(&c)
    }

    /// Nur lesen: über eine freie Leseverbindung, damit Abfragen der Oberfläche nie auf
    /// Schreibvorgänge (Poller, Wartung, Demo-Laden) warten. Sind alle belegt, wird reihum
    /// gewartet; ohne Leseverbindungen (In-Memory) über die Schreibverbindung.
    fn read<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> rusqlite::Result<T> {
        if self.readers.is_empty() {
            return self.with(f);
        }
        for r in &self.readers {
            if let Ok(c) = r.try_lock() {
                return f(&c);
            }
        }
        let i = self
            .next_reader
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            % self.readers.len();
        let c = self.readers[i].lock().unwrap_or_else(|e| e.into_inner());
        f(&c)
    }

    /// Wie `read`, wartet aber nie: `None`, wenn gerade keine Verbindung frei ist.
    fn try_read<T>(&self, f: impl FnOnce(&Connection) -> T) -> Option<T> {
        if self.readers.is_empty() {
            return self.conn.try_lock().ok().map(|c| f(&c));
        }
        self.readers
            .iter()
            .find_map(|r| r.try_lock().ok())
            .map(|c| f(&c))
    }

    // ---------------------------------------------------------------- Abfragen

    /// Speichert das Ergebnis einer Geräteabfrage (im Betrieb gepuffert, siehe `flush`).
    pub fn insert_sample(&self, device_id: &str, st: &DeviceStatus, rtt_ms: Option<u32>) {
        self.push(PendingRow::Sample(
            device_id.to_string(),
            st.clone(),
            rtt_ms,
        ));
    }

    /// Ab jetzt Abfrage-Ergebnisse puffern; `flush` muss dann regelmäßig laufen.
    pub fn enable_batching(&self) {
        self.batching
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    fn push(&self, row: PendingRow) {
        if !self.batching.load(std::sync::atomic::Ordering::SeqCst) {
            if let Err(e) = self.with(|c| write_rows(c, std::slice::from_ref(&row))) {
                tracing::warn!("Monitoring-Wert speichern fehlgeschlagen: {e}");
            }
            return;
        }
        let full = {
            let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            p.push(row);
            p.iter().map(PendingRow::rows).sum::<usize>() >= FLUSH_ROWS
        };
        if full {
            self.flush();
        }
    }

    /// Schreibt alle gepufferten Abfrage-Ergebnisse in einer Transaktion. Läuft im
    /// Sekundentakt (devices::spawn_db_flush), vor der Wartung und beim Beenden.
    /// Schlägt das Schreiben fehl, bleiben die Zeilen für den nächsten Versuch im Puffer
    /// (höchstens 50 000, ältere werden dann verworfen).
    pub fn flush(&self) {
        let rows = std::mem::take(&mut *self.pending.lock().unwrap_or_else(|e| e.into_inner()));
        if rows.is_empty() {
            return;
        }
        if let Err(e) = self.with(|c| write_rows(c, &rows)) {
            tracing::warn!(
                "Monitoring-Werte speichern fehlgeschlagen ({} Einträge): {e}",
                rows.len()
            );
            let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            let mut back = rows;
            back.append(&mut p);
            let over = back.len().saturating_sub(50_000);
            back.drain(..over);
            *p = back;
        }
    }

    /// Letzter gespeicherter Status je Gerät (stellt die Anzeige nach einem Neustart wieder her).
    pub fn last_status(&self) -> Vec<(String, DeviceStatus)> {
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT s.device_id, s.ts, s.state, s.snmp_ok, s.tcp_ok, s.ifs_up, s.ifs_down, s.uptime, s.error
                 FROM samples s JOIN (SELECT device_id, MAX(ts) AS mts FROM samples GROUP BY device_id) m
                   ON s.device_id = m.device_id AND s.ts = m.mts",
            )?;
            let rows = stmt.query_map([], |r| {
                let state: i64 = r.get(2)?;
                Ok((
                    r.get::<_, String>(0)?,
                    DeviceStatus {
                        state: match state {
                            1 => "up",
                            2 => "down",
                            _ => "unknown",
                        }
                        .into(),
                        checked_at: r.get(1)?,
                        snmp_ok: r.get(3)?,
                        tcp_ok: r.get(4)?,
                        ifs_up: r.get(5)?,
                        ifs_down: r.get(6)?,
                        uptime: r.get(7)?,
                        error: r.get(8)?,
                        api_ok: None,
                        reach_ok: None,
                    },
                ))
            })?;
            rows.collect()
        })
        .unwrap_or_default()
    }

    /// Verlauf eines Geräts für die letzten `hours` Stunden. Innerhalb der
    /// Rohdaten-Frist (und bis 48 h) Rohwerte, sonst Stundenwerte.
    pub fn history(
        &self,
        device_id: &str,
        hours: i64,
        now: i64,
        raw_days: i64,
    ) -> rusqlite::Result<History> {
        let hours = hours.clamp(1, 24 * 366);
        let from = now - hours * HOUR;
        let use_raw = hours <= 48 && hours <= raw_days.max(1) * 24;
        self.read(|c| {
            let points: Vec<HistoryPoint> = if use_raw {
                let mut stmt = c.prepare(
                    "SELECT ts, state, ifs_up, ifs_down, rtt_ms FROM samples
                     WHERE device_id = ?1 AND ts >= ?2 ORDER BY ts",
                )?;
                let rows = stmt.query_map(params![device_id, from], |r| {
                    let st: i64 = r.get(1)?;
                    let rtt: Option<i64> = r.get(4)?;
                    Ok(HistoryPoint {
                        ts: r.get(0)?,
                        n: 1,
                        up: (st == 1) as i64,
                        down: (st == 2) as i64,
                        ifs_up: r.get::<_, Option<i64>>(2)?.map(|v| v as f64),
                        ifs_down: r.get::<_, Option<i64>>(3)?.map(|v| v as f64),
                        rtt_ms: rtt.map(|v| v as f64),
                        rtt_max_ms: rtt.map(|v| v as f64),
                    })
                })?;
                rows.collect::<rusqlite::Result<_>>()?
            } else {
                // Stundenwerte + noch nicht verdichtete Rohwerte (laufende Stunden)
                let mut stmt = c.prepare(
                    "SELECT hour, n, n_up, n_down, ifs_up_avg, ifs_down_avg, rtt_avg, rtt_max FROM samples_hourly
                     WHERE device_id = ?1 AND hour >= ?2
                     UNION ALL
                     SELECT (ts / 3600) * 3600 AS hour, COUNT(*), SUM(state = 1), SUM(state = 2),
                            AVG(ifs_up), AVG(ifs_down), AVG(rtt_ms), MAX(rtt_ms) FROM samples
                     WHERE device_id = ?1 AND ts >= MAX(?2, ?3)
                     GROUP BY hour
                     ORDER BY hour",
                )?;
                let agg_until = get_meta(c, "agg_until")?.unwrap_or(0);
                let rows = stmt.query_map(params![device_id, from - from.rem_euclid(HOUR), agg_until], |r| {
                    Ok(HistoryPoint {
                        ts: r.get(0)?,
                        n: r.get(1)?,
                        up: r.get(2)?,
                        down: r.get(3)?,
                        ifs_up: r.get(4)?,
                        ifs_down: r.get(5)?,
                        rtt_ms: r.get(6)?,
                        rtt_max_ms: r.get::<_, Option<f64>>(7)?,
                    })
                })?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            let (up, down) = points.iter().fold((0, 0), |(u, d), p| (u + p.up, d + p.down));
            let availability = if up + down > 0 { Some((up as f64) * 100.0 / ((up + down) as f64)) } else { None };
            Ok(History { resolution: if use_raw { "raw" } else { "hour" }, from, to: now, points, availability })
        })
    }

    /// Auswertung der Verfügbarkeit eines Geräts (Geräteansicht im Hauptfenster):
    /// Kennzahlen für 24 h / 7 / 30 / 90 Tage, Ausfälle mit Beginn/Ende/Dauer,
    /// Zustand seit. Innerhalb der Rohdaten-Frist minutengenau, davor aus Stundenwerten
    /// (Ausfälle dann stundengenau, `approx`).
    pub fn availability(&self, device_id: &str, now: i64) -> rusqlite::Result<Availability> {
        let from = now - AVAIL_DAYS * DAY;
        self.read(|c| {
            let mut stmt = c.prepare(
                // ohne Fehlertext: fehlgeschlagene Prüfung als Ursache nennen
                "SELECT ts, state, COALESCE(error, CASE WHEN state = 2 AND tcp_ok = 0 THEN 'TCP-Port antwortet nicht'
                                                     WHEN state = 2 AND snmp_ok = 0 THEN 'SNMP antwortet nicht' END)
                 FROM samples WHERE device_id = ?1 AND ts >= ?2 AND state IN (1, 2) ORDER BY ts",
            )?;
            let raw: Vec<RawState> = stmt
                .query_map(params![device_id, from], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? == 2, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            // Stundenwerte nur vor dem ersten Rohwert (sonst doppelt gezählt)
            let raw_start = raw.first().map(|r| r.0 - r.0.rem_euclid(HOUR)).unwrap_or(now + HOUR);
            let mut stmt = c.prepare(
                "SELECT hour, n_up, n_down FROM samples_hourly
                 WHERE device_id = ?1 AND hour >= ?2 AND hour < ?3 AND n_up + n_down > 0 ORDER BY hour",
            )?;
            let hourly: Vec<(i64, i64, i64)> = stmt
                .query_map(params![device_id, from - from.rem_euclid(HOUR), raw_start], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok(compute_availability(&raw, &hourly, now))
        })
    }

    /// Bis hierhin sind Rohwerte verdichtet (None = noch nie).
    pub fn agg_until(&self) -> Option<i64> {
        self.with(|c| get_meta(c, "agg_until")).ok().flatten()
    }

    /// Traps eines Geräts löschen (Demo-Szenarien entfernen).
    pub fn delete_traps_of(&self, device_id: &str) {
        let _ = self.with(|c| c.execute("DELETE FROM traps WHERE device_id = ?1", [device_id]));
    }

    /// Schreibt eine Zeilenliste in Blöcken zu je `DEMO_CHUNK` Zeilen, jeden Block in einer
    /// eigenen Transaktion. Zwischen den Blöcken wird die Sperre freigegeben, damit Poller,
    /// Oberfläche und Wartung weiterarbeiten können (auf langsamen Speichern wie dem Align
    /// Controller dauert eine einzige große Transaktion sonst minutenlang und blockiert alles).
    fn insert_chunked<T>(
        &self,
        sql: &str,
        rows: &[T],
        mut bind: impl FnMut(&mut rusqlite::CachedStatement<'_>, &T) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<()> {
        for chunk in rows.chunks(DEMO_CHUNK) {
            self.with(|c| {
                c.execute_batch("BEGIN")?;
                let res = (|| {
                    let mut q = c.prepare_cached(sql)?;
                    for r in chunk {
                        bind(&mut q, r)?;
                    }
                    Ok(())
                })();
                match res {
                    Ok(()) => c.execute_batch("COMMIT"),
                    Err(e) => {
                        let _ = c.execute_batch("ROLLBACK");
                        Err(e)
                    }
                }
            })?;
            // anderen Wartenden die Sperre überlassen (std::sync::Mutex ist nicht fair)
            std::thread::sleep(std::time::Duration::from_millis(DEMO_CHUNK_PAUSE_MS));
        }
        Ok(())
    }

    /// Schreibt den nachträglich erzeugten Verlauf eines Demo-Szenarios in Blöcken
    /// (siehe `insert_chunked`). Bei einem Fehler bleiben bereits geschriebene Blöcke stehen;
    /// der Aufrufer räumt das Szenario dann wieder ab.
    pub fn demo_insert(&self, b: &crate::demo::Backfill) -> rusqlite::Result<()> {
        self.flush();
        self.insert_chunked(
            "INSERT INTO samples (device_id, ts, state, snmp_ok, tcp_ok, ifs_up, ifs_down, rtt_ms, uptime, error)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            &b.samples,
            |q, (id, st, rtt)| {
                q.execute(params![id, st.checked_at, state_code(&st.state), st.snmp_ok, st.tcp_ok, st.ifs_up, st.ifs_down, rtt, st.uptime, st.error])
                    .map(|_| ())
            },
        )?;
        self.insert_chunked(
            "INSERT OR REPLACE INTO samples_hourly
               (device_id, hour, n, n_up, n_down, ifs_up_avg, ifs_down_avg, ifs_down_max, rtt_avg, rtt_max)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            &b.samples_hourly,
            |q, r| {
                q.execute(params![r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, r.8, r.9])
                    .map(|_| ())
            },
        )?;
        self.insert_chunked(
            "INSERT INTO metric_samples (device_id, ts, metric, value) VALUES (?1, ?2, ?3, ?4)",
            &b.metrics,
            |q, (id, ts, m, v)| {
                if v.is_finite() {
                    q.execute(params![id, ts, m, v])?;
                }
                Ok(())
            },
        )?;
        self.insert_chunked(
            "INSERT OR REPLACE INTO metric_hourly (device_id, hour, metric, n, avg, max) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            &b.metrics_hourly,
            |q, (id, h, m, n, avg, max)| q.execute(params![id, h, m, n, avg, max]).map(|_| ()),
        )?;
        self.insert_chunked(
            "INSERT INTO alerts (akey, device_id, device_name, rule_id, metric, instance, label, severity, peak, value, text, threshold, unit, started, updated, ended)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            &b.alerts,
            |q, a| {
                q.execute(params![a.akey, a.device_id, a.device_name, a.rule_id, a.metric, a.instance, a.label, a.severity, a.peak.max(a.severity), a.value, a.text, a.threshold, a.unit, a.started, a.updated, a.ended])
                    .map(|_| ())
            },
        )?;
        self.insert_chunked(
            "INSERT INTO traps (ts, source, device_id, device_name, verified, version, kind, trap_oid, trap_name, uptime, user, varbinds)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            &b.traps,
            |q, t| {
                q.execute(params![t.ts, t.source, t.device_id, t.device_name, t.verified, t.version, t.kind, t.trap_oid, t.trap_name, t.uptime, t.user, serde_json::to_string(&t.varbinds).unwrap_or_else(|_| "[]".into())])
                    .map(|_| ())
            },
        )
    }

    /// Löscht alle Monitoring-Daten eines Geräts (beim Entfernen aus dem Inventar).
    pub fn delete_device(&self, device_id: &str) {
        self.flush();
        let _ = self.with(|c| {
            c.execute("DELETE FROM samples WHERE device_id = ?1", [device_id])?;
            c.execute(
                "DELETE FROM samples_hourly WHERE device_id = ?1",
                [device_id],
            )?;
            c.execute(
                "DELETE FROM metric_samples WHERE device_id = ?1",
                [device_id],
            )?;
            c.execute(
                "DELETE FROM metric_hourly WHERE device_id = ?1",
                [device_id],
            )?;
            c.execute("DELETE FROM alerts WHERE device_id = ?1", [device_id])?;
            Ok(())
        });
    }

    // ---------------------------------------------------------------- Traps

    /// Speichert einen Trap und liefert die vergebene ID.
    pub fn insert_trap(&self, rec: &TrapRecord) -> Option<u64> {
        let r = self.with(|c| {
            c.execute(
                "INSERT INTO traps (ts, source, device_id, device_name, verified, version, kind, trap_oid, trap_name, uptime, user, varbinds)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    rec.ts,
                    rec.source,
                    rec.device_id,
                    rec.device_name,
                    rec.verified,
                    rec.version,
                    rec.kind,
                    rec.trap_oid,
                    rec.trap_name,
                    rec.uptime,
                    rec.user,
                    serde_json::to_string(&rec.varbinds).unwrap_or_else(|_| "[]".into()),
                ],
            )?;
            let id = c.last_insert_rowid();
            // Obergrenze: älteste Einträge verwerfen (gelegentlich prüfen)
            if id % 500 == 0 {
                c.execute("DELETE FROM traps WHERE id <= ?1", [id - MAX_TRAP_ROWS])?;
            }
            Ok(id as u64)
        });
        match r {
            Ok(id) => Some(id),
            Err(e) => {
                tracing::warn!("Trap speichern fehlgeschlagen: {e}");
                None
            }
        }
    }

    /// Neueste Traps zuerst, optional nur für ein Gerät.
    pub fn list_traps(&self, device: Option<&str>, limit: usize) -> Vec<TrapRecord> {
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT id, ts, source, device_id, device_name, verified, version, kind, trap_oid, trap_name, uptime, user, varbinds
                 FROM traps WHERE (?1 IS NULL OR device_id = ?1) ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![device, limit as i64], |r| {
                let vb: String = r.get(12)?;
                Ok(TrapRecord {
                    id: r.get::<_, i64>(0)? as u64,
                    ts: r.get(1)?,
                    source: r.get(2)?,
                    device_id: r.get(3)?,
                    device_name: r.get(4)?,
                    verified: r.get(5)?,
                    version: r.get(6)?,
                    kind: r.get(7)?,
                    trap_oid: r.get(8)?,
                    trap_name: r.get(9)?,
                    uptime: r.get(10)?,
                    user: r.get(11)?,
                    varbinds: serde_json::from_str(&vb).unwrap_or_default(),
                })
            })?;
            rows.collect()
        })
        .unwrap_or_default()
    }

    pub fn clear_traps(&self) {
        let _ = self.with(|c| c.execute("DELETE FROM traps", []));
    }

    /// Einmalige Übernahme des alten Trap-Logs (JSON Lines) in die Datenbank.
    fn migrate_trap_jsonl(&self, path: &Path) {
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let recs: Vec<TrapRecord> = text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        let r = self.with(|c| {
            c.execute_batch("BEGIN")?;
            let res = (|| {
                for rec in &recs {
                    c.execute(
                        "INSERT INTO traps (ts, source, device_id, device_name, verified, version, kind, trap_oid, trap_name, uptime, user, varbinds)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![
                            rec.ts,
                            rec.source,
                            rec.device_id,
                            rec.device_name,
                            rec.verified,
                            rec.version,
                            rec.kind,
                            rec.trap_oid,
                            rec.trap_name,
                            rec.uptime,
                            rec.user,
                            serde_json::to_string(&rec.varbinds).unwrap_or_else(|_| "[]".into()),
                        ],
                    )?;
                }
                Ok(())
            })();
            match res {
                Ok(()) => c.execute_batch("COMMIT"),
                Err(e) => {
                    let _ = c.execute_batch("ROLLBACK");
                    Err(e)
                }
            }
        });
        match r {
            Ok(()) => {
                let _ = std::fs::remove_file(path);
                tracing::info!(
                    "{} Traps aus {} in die Monitoring-Datenbank übernommen",
                    recs.len(),
                    path.display()
                );
            }
            Err(e) => tracing::error!("Übernahme von {} fehlgeschlagen: {e}", path.display()),
        }
    }

    // ---------------------------------------------------------------- Messwerte

    /// Speichert die Messwerte einer Abfrage (je Messgröße ein Wert).
    pub fn insert_metrics(&self, device_id: &str, ts: i64, values: &[(String, f64)]) {
        if values.is_empty() {
            return;
        }
        self.push(PendingRow::Metrics(
            device_id.to_string(),
            ts,
            values.to_vec(),
        ));
    }

    /// Verlauf der Messwerte eines Geräts: (metric → [(ts, wert)]); Rohwerte bis 48 h
    /// (innerhalb der Rohdaten-Frist), sonst Stundenmaxima.
    pub fn metric_series(
        &self,
        device_id: &str,
        hours: i64,
        now: i64,
        raw_days: i64,
    ) -> rusqlite::Result<std::collections::BTreeMap<String, Vec<(i64, f64)>>> {
        let hours = hours.clamp(1, 24 * 366);
        let from = now - hours * HOUR;
        let use_raw = hours <= 48 && hours <= raw_days.max(1) * 24;
        self.read(|c| {
            let mut out: std::collections::BTreeMap<String, Vec<(i64, f64)>> = Default::default();
            let q = if use_raw {
                "SELECT metric, ts, value FROM metric_samples WHERE device_id = ?1 AND ts >= ?2 ORDER BY ts"
            } else {
                "SELECT metric, hour, max FROM metric_hourly WHERE device_id = ?1 AND hour >= ?2
                 UNION ALL
                 SELECT metric, (ts / 3600) * 3600 AS h, MAX(value) FROM metric_samples
                 WHERE device_id = ?1 AND ts >= MAX(?2, ?3) GROUP BY metric, h
                 ORDER BY 2"
            };
            let agg_until = get_meta(c, "agg_until")?.unwrap_or(0);
            let mut stmt = c.prepare(q)?;
            let map = |r: &rusqlite::Row| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<f64>>(2)?));
            let rows: Vec<(String, i64, Option<f64>)> = if use_raw {
                stmt.query_map(params![device_id, from], map)?.collect::<rusqlite::Result<_>>()?
            } else {
                stmt.query_map(params![device_id, from - from.rem_euclid(HOUR), agg_until], map)?.collect::<rusqlite::Result<_>>()?
            };
            for (m, ts, v) in rows {
                if let Some(v) = v {
                    out.entry(m).or_default().push((ts, v));
                }
            }
            Ok(out)
        })
    }

    // ---------------------------------------------------------------- Alarme

    pub fn alert_open(&self, a: &crate::alerts::Alert) -> Option<i64> {
        let r = self.with(|c| {
            c.execute(
                "INSERT INTO alerts (akey, device_id, device_name, rule_id, metric, instance, label, severity, peak, value, text, threshold, unit, started, updated)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9, ?10, ?11, ?12, ?13, ?13)",
                params![a.akey, a.device_id, a.device_name, a.rule_id, a.metric, a.instance, a.label, a.severity, a.value, a.text, a.threshold, a.unit, a.started],
            )?;
            Ok(c.last_insert_rowid())
        });
        r.map_err(|e| tracing::warn!("Alarm speichern fehlgeschlagen: {e}"))
            .ok()
    }

    /// Schweregrad/Wert eines offenen Alarms aktualisieren. Steigt der
    /// Schweregrad (Warnung → kritisch), gilt das als neuer Alarm: eine
    /// frühere Quittierung wird aufgehoben, damit er wieder gezählt wird.
    pub fn alert_update(
        &self,
        akey: &str,
        severity: u8,
        value: Option<f64>,
        text: Option<&str>,
        threshold: Option<f64>,
        ts: i64,
    ) {
        let _ = self.with(|c| {
            c.execute(
                "UPDATE alerts SET severity = ?2, peak = MAX(peak, ?2), value = ?3, text = ?4, threshold = ?5, updated = ?6,
                   acked_by = CASE WHEN ?2 > severity THEN NULL ELSE acked_by END,
                   acked_at = CASE WHEN ?2 > severity THEN NULL ELSE acked_at END,
                   ack_note = CASE WHEN ?2 > severity THEN NULL ELSE ack_note END
                 WHERE akey = ?1 AND ended IS NULL",
                params![akey, severity, value, text, threshold, ts],
            )
        });
    }

    pub fn alert_close(&self, akey: &str, value: Option<f64>, ts: i64) {
        let _ = self.with(|c| {
            c.execute(
                "UPDATE alerts SET ended = ?3, updated = ?3, value = COALESCE(?2, value) WHERE akey = ?1 AND ended IS NULL",
                params![akey, value, ts],
            )
        });
    }

    /// Quittiert einen Alarm; false, wenn er nicht existiert.
    pub fn alert_ack(&self, id: i64, user: &str, ts: i64, note: Option<&str>) -> bool {
        self.with(|c| {
            c.execute(
                "UPDATE alerts SET acked_by = ?2, acked_at = ?3, ack_note = ?4 WHERE id = ?1 AND acked_at IS NULL",
                params![id, user, ts, note],
            )
        })
        .map(|n| n > 0)
        .unwrap_or(false)
    }

    /// Schlüssel (Gerät|Regel|Instanz) eines Alarms.
    pub fn alert_akey(&self, id: i64) -> Option<String> {
        self.read(|c| {
            c.query_row("SELECT akey FROM alerts WHERE id = ?1", [id], |r| {
                r.get::<_, String>(0)
            })
        })
        .ok()
    }

    /// Gerät eines Alarms (für die erneute Prüfung nach dem Quittieren).
    pub fn alert_device(&self, id: i64) -> Option<String> {
        self.read(|c| {
            c.query_row("SELECT device_id FROM alerts WHERE id = ?1", [id], |r| {
                r.get::<_, String>(0)
            })
        })
        .ok()
    }

    /// Offene Alarme je Gerät per SQL zusammengefasst (Gerätebaum, Inventar, Geräteansicht).
    pub fn open_alarms_by_device(
        &self,
    ) -> std::collections::HashMap<String, crate::alerts::AlarmSum> {
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT device_id, COALESCE(SUM(severity = 2), 0), COALESCE(SUM(severity = 1), 0),
                        COALESCE(SUM(severity = 2 AND acked_at IS NULL), 0),
                        COALESCE(SUM(severity = 1 AND acked_at IS NULL), 0),
                        COALESCE(SUM(metric = 'down' AND acked_at IS NOT NULL), 0)
                 FROM alerts WHERE ended IS NULL GROUP BY device_id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    crate::alerts::AlarmSum {
                        crit: r.get(1)?,
                        warn: r.get(2)?,
                        crit_unacked: r.get(3)?,
                        warn_unacked: r.get(4)?,
                        down_acked: r.get::<_, i64>(5)? > 0,
                    },
                ))
            })?;
            rows.collect()
        })
        .unwrap_or_default()
    }

    /// Quittiert den offenen Alarm mit diesem Schlüssel (vom Partner weitergegeben).
    pub fn alert_ack_key(&self, akey: &str, user: &str, ts: i64) -> bool {
        self.with(|c| c.execute("UPDATE alerts SET acked_by = ?2, acked_at = ?3 WHERE akey = ?1 AND ended IS NULL AND acked_at IS NULL", params![akey, user, ts]))
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    /// Alarme, neueste zuerst; `active` = nur offene.
    /// Zahlen offener Alarme direkt per SQL (statt bis zu 2000 Zeilen zu laden):
    /// (kritisch, Warnung, unquittiert, kritisch unquittiert, Warnung unquittiert, neueste Änderung).
    pub fn open_alert_counts(&self) -> (i64, i64, i64, i64, i64, Option<i64>) {
        self.read(|c| {
            c.query_row(
                "SELECT COALESCE(SUM(severity = 2), 0), COALESCE(SUM(severity = 1), 0),
                        COALESCE(SUM(acked_at IS NULL), 0),
                        COALESCE(SUM(severity = 2 AND acked_at IS NULL), 0),
                        COALESCE(SUM(severity = 1 AND acked_at IS NULL), 0),
                        MAX(updated)
                 FROM alerts WHERE ended IS NULL",
                [],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
        })
        .unwrap_or((0, 0, 0, 0, 0, None))
    }

    pub fn list_alerts(
        &self,
        active: bool,
        device: Option<&str>,
        limit: usize,
    ) -> Vec<crate::alerts::Alert> {
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT id, akey, device_id, device_name, rule_id, metric, instance, label, severity, peak, value, text, threshold, unit,
                        started, updated, ended, acked_by, acked_at, ack_note
                 FROM alerts WHERE (?1 = 0 OR ended IS NULL) AND (?2 IS NULL OR device_id = ?2)
                 ORDER BY (ended IS NULL) DESC, severity DESC, id DESC LIMIT ?3",
            )?;
            let rows = stmt.query_map(params![active as i64, device, limit as i64], |r| {
                Ok(crate::alerts::Alert {
                    id: r.get(0)?,
                    akey: r.get(1)?,
                    device_id: r.get(2)?,
                    device_name: r.get(3)?,
                    rule_id: r.get(4)?,
                    metric: r.get(5)?,
                    instance: r.get(6)?,
                    label: r.get(7)?,
                    severity: r.get(8)?,
                    peak: r.get(9)?,
                    value: r.get(10)?,
                    text: r.get(11)?,
                    threshold: r.get(12)?,
                    unit: r.get(13)?,
                    started: r.get(14)?,
                    updated: r.get(15)?,
                    ended: r.get(16)?,
                    acked_by: r.get(17)?,
                    acked_at: r.get(18)?,
                    ack_note: r.get(19)?,
                })
            })?;
            rows.collect()
        })
        .unwrap_or_default()
    }

    /// Alarme, die seit `from` begonnen haben oder beendet wurden (Widgets der Statusanzeige).
    pub fn alerts_since(&self, from: i64, limit: usize) -> Vec<crate::alerts::Alert> {
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT id, akey, device_id, device_name, rule_id, metric, instance, label, severity, peak, value, text, threshold, unit,
                        started, updated, ended, acked_by, acked_at, ack_note
                 FROM alerts WHERE started >= ?1 OR ended >= ?1 OR ended IS NULL
                 ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![from, limit as i64], |r| {
                Ok(crate::alerts::Alert {
                    id: r.get(0)?,
                    akey: r.get(1)?,
                    device_id: r.get(2)?,
                    device_name: r.get(3)?,
                    rule_id: r.get(4)?,
                    metric: r.get(5)?,
                    instance: r.get(6)?,
                    label: r.get(7)?,
                    severity: r.get(8)?,
                    peak: r.get(9)?,
                    value: r.get(10)?,
                    text: r.get(11)?,
                    threshold: r.get(12)?,
                    unit: r.get(13)?,
                    started: r.get(14)?,
                    updated: r.get(15)?,
                    ended: r.get(16)?,
                    acked_by: r.get(17)?,
                    acked_at: r.get(18)?,
                    ack_note: r.get(19)?,
                })
            })?;
            rows.collect()
        })
        .unwrap_or_default()
    }

    /// Erreichbarkeit je Gerät seit `from`: (Proben „up“, Proben „down“). Stundenwerte
    /// bis zur Verdichtung, danach Rohwerte (wie `history`).
    pub fn avail_counts(&self, from: i64) -> HashMap<String, (i64, i64)> {
        self.read(|c| {
            let agg_until = get_meta(c, "agg_until")?.unwrap_or(0);
            let mut out: HashMap<String, (i64, i64)> = HashMap::new();
            let mut stmt = c.prepare(
                "SELECT device_id, SUM(n_up), SUM(n_down) FROM samples_hourly
                 WHERE hour >= ?1 AND hour < ?2 GROUP BY device_id",
            )?;
            let rows = stmt.query_map(params![from - from.rem_euclid(HOUR), agg_until], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                ))
            })?;
            for row in rows {
                let (d, u, n) = row?;
                let e = out.entry(d).or_default();
                e.0 += u;
                e.1 += n;
            }
            let mut stmt = c.prepare(
                "SELECT device_id, SUM(state = 1), SUM(state = 2) FROM samples
                 WHERE ts >= MAX(?1, ?2) GROUP BY device_id",
            )?;
            let rows = stmt.query_map(params![from, agg_until], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                ))
            })?;
            for row in rows {
                let (d, u, n) = row?;
                let e = out.entry(d).or_default();
                e.0 += u;
                e.1 += n;
            }
            Ok(out)
        })
        .unwrap_or_default()
    }

    /// Zeitleiste der Erreichbarkeit seit `from` in Abschnitten zu `width` Sekunden, nur
    /// für Geräte mit mindestens einer „down“-Probe: (Gerät, Abschnitt, up, down).
    pub fn down_buckets(&self, from: i64, width: i64) -> Vec<(String, i64, i64, i64)> {
        let width = width.max(60);
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT device_id, (ts - ?1) / ?2 AS b, SUM(state = 1), SUM(state = 2) FROM samples
                 WHERE ts >= ?1 AND device_id IN (SELECT DISTINCT device_id FROM samples WHERE ts >= ?1 AND state = 2)
                 GROUP BY device_id, b ORDER BY device_id, b",
            )?;
            let rows = stmt.query_map(params![from, width], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get::<_, Option<i64>>(2)?.unwrap_or(0), r.get::<_, Option<i64>>(3)?.unwrap_or(0)))
            })?;
            rows.collect()
        })
        .unwrap_or_default()
    }

    /// Schließt alle offenen Alarme (z. B. Gerät gelöscht, Alarme abgeschaltet).
    pub fn alert_close_where(&self, device_id: Option<&str>, ts: i64) {
        let _ = self.with(|c| {
            c.execute("UPDATE alerts SET ended = ?2, updated = ?2 WHERE ended IS NULL AND (?1 IS NULL OR device_id = ?1)", params![device_id, ts])
        });
    }

    // ---------------------------------------------------------------- Wartung

    /// Verdichtet abgeschlossene Stunden zu Stundenwerten und löscht Daten
    /// außerhalb der Aufbewahrungsfristen.
    pub fn maintain(&self, now: i64, ret: &Retention) -> rusqlite::Result<()> {
        self.flush();
        let cur_hour = now - now.rem_euclid(HOUR);
        self.with(|c| {
            let agg_from = match get_meta(c, "agg_until")? {
                Some(v) => v,
                None => c
                    .query_row("SELECT MIN(ts) FROM samples", [], |r| r.get::<_, Option<i64>>(0))?
                    .map(|t| t - t.rem_euclid(HOUR))
                    .unwrap_or(cur_hour),
            };
            if agg_from < cur_hour {
                c.execute_batch("BEGIN")?;
                let res = (|| {
                    c.execute(
                        "INSERT OR REPLACE INTO samples_hourly
                           (device_id, hour, n, n_up, n_down, ifs_up_avg, ifs_down_avg, ifs_down_max, rtt_avg, rtt_max)
                         SELECT device_id, (ts / 3600) * 3600, COUNT(*), SUM(state = 1), SUM(state = 2),
                                AVG(ifs_up), AVG(ifs_down), MAX(ifs_down), AVG(rtt_ms), MAX(rtt_ms)
                         FROM samples WHERE ts >= ?1 AND ts < ?2
                         GROUP BY device_id, (ts / 3600) * 3600",
                        params![agg_from, cur_hour],
                    )?;
                    c.execute(
                        "INSERT OR REPLACE INTO metric_hourly (device_id, hour, metric, n, avg, max)
                         SELECT device_id, (ts / 3600) * 3600, metric, COUNT(*), AVG(value), MAX(value)
                         FROM metric_samples WHERE ts >= ?1 AND ts < ?2
                         GROUP BY device_id, (ts / 3600) * 3600, metric",
                        params![agg_from, cur_hour],
                    )?;
                    set_meta(c, "agg_until", cur_hour)
                })();
                match res {
                    Ok(()) => c.execute_batch("COMMIT")?,
                    Err(e) => {
                        let _ = c.execute_batch("ROLLBACK");
                        return Err(e);
                    }
                }
            }
            // Rohwerte nur löschen, wenn sie bereits verdichtet sind
            let raw_cut = (now - ret.raw_days.max(1) * DAY).min(cur_hour);
            c.execute("DELETE FROM samples WHERE ts < ?1", [raw_cut])?;
            c.execute("DELETE FROM metric_samples WHERE ts < ?1", [raw_cut])?;
            if ret.hourly_days > 0 {
                c.execute("DELETE FROM samples_hourly WHERE hour < ?1", [now - ret.hourly_days * DAY])?;
                c.execute("DELETE FROM metric_hourly WHERE hour < ?1", [now - ret.hourly_days * DAY])?;
            }
            if ret.alert_days > 0 {
                c.execute("DELETE FROM alerts WHERE ended IS NOT NULL AND ended < ?1", [now - ret.alert_days * DAY])?;
            }
            if ret.trap_days > 0 {
                c.execute("DELETE FROM traps WHERE ts < ?1", [now - ret.trap_days * DAY])?;
            }
            // Benachrichtigungs-Warteschlange: zugestellte nach 7, endgültig gescheiterte nach 30 Tagen
            c.execute("DELETE FROM outbox WHERE (sent_at IS NOT NULL AND sent_at < ?1) OR (failed_at IS NOT NULL AND failed_at < ?2)", params![now - 7 * DAY, now - 30 * DAY])?;
            set_meta(c, "last_maintenance", now)?;
            c.execute_batch("PRAGMA optimize; PRAGMA wal_checkpoint(TRUNCATE);")?;
            Ok(())
        })?;
        if ret.max_mb > 0 {
            self.enforce_size(ret.max_mb, now)?;
        }
        Ok(())
    }

    /// Belegte Bytes (Seiten ohne freie Seiten)
    pub fn used_bytes(&self) -> i64 {
        self.with(used_bytes_on).unwrap_or(0)
    }

    /// Größengrenze durchsetzen: solange die belegten Seiten über `max_mb` liegen, wird
    /// tageweise gelöscht – zuerst die ältesten Rohwerte (der jüngste Tag bleibt), dann
    /// die ältesten Stundenwerte, zuletzt alte Traps. Ziel sind 90 % der Grenze, damit
    /// nicht jede Stunde erneut gelöscht wird. Freie Seiten werden wiederverwendet;
    /// „Komprimieren“ gibt sie an den Datenträger zurück.
    pub fn enforce_size(&self, max_mb: i64, now: i64) -> rusqlite::Result<i64> {
        let limit = max_mb * 1_048_576;
        if self.used_bytes() <= limit {
            return Ok(0);
        }
        let target = limit * 9 / 10;
        let mut deleted: i64 = 0;
        // (Tabelle, Zeitspalte, jüngste Grenze, die nie unterschritten wird)
        let steps: [(&str, &str, i64); 5] = [
            ("metric_samples", "ts", now - DAY),
            ("samples", "ts", now - DAY),
            ("metric_hourly", "hour", now - 7 * DAY),
            ("samples_hourly", "hour", now - 7 * DAY),
            ("traps", "ts", now - 7 * DAY),
        ];
        for (table, col, floor) in steps {
            loop {
                if self.used_bytes() <= target {
                    break;
                }
                let oldest: Option<i64> = self.with(|c| {
                    c.query_row(&format!("SELECT MIN({col}) FROM {table}"), [], |r| r.get(0))
                })?;
                let Some(oldest) = oldest else { break };
                let cut = (oldest - oldest.rem_euclid(DAY) + DAY).min(floor);
                if cut <= oldest {
                    break;
                }
                let n = self
                    .with(|c| c.execute(&format!("DELETE FROM {table} WHERE {col} < ?1"), [cut]))?
                    as i64;
                deleted += n;
                if n == 0 {
                    break;
                }
            }
        }
        if deleted > 0 {
            self.with(|c| {
                set_meta(c, "last_size_trim", now)?;
                set_meta(c, "last_size_trim_rows", deleted)
            })?;
            let msg = format!("Größengrenze der Monitoring-Datenbank ({max_mb} MB) erreicht: {deleted} alte Einträge gelöscht");
            tracing::warn!("{msg}");
            crate::applog::app(
                crate::applog::Level::Warn,
                "monitoring",
                "monitoring.size_trim",
                &msg,
                None,
            );
        }
        Ok(deleted)
    }

    // -----------------------------------------------------------------------
    // Benachrichtigungs-Warteschlange (Mail, Webhook, Syslog) – siehe notify.rs
    // -----------------------------------------------------------------------

    pub fn outbox_add(&self, item: &OutboxItem, now: i64) -> rusqlite::Result<i64> {
        self.with(|c| {
            c.execute(
                "INSERT INTO outbox (created, channel, source, subject, body, target, attempts, next_try) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?1)",
                params![now, item.channel, item.source, item.subject, item.body, item.target],
            )?;
            Ok(c.last_insert_rowid())
        })
    }

    /// Fällige, noch offene Einträge (älteste zuerst)
    pub fn outbox_due(&self, now: i64, limit: usize) -> rusqlite::Result<Vec<OutboxItem>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT id, created, channel, source, subject, body, target, attempts, last_error FROM outbox
                 WHERE sent_at IS NULL AND failed_at IS NULL AND next_try <= ?1 ORDER BY id LIMIT ?2",
            )?;
            let rows = st.query_map(params![now, limit as i64], |r| {
                Ok(OutboxItem {
                    id: r.get(0)?,
                    created: r.get(1)?,
                    channel: r.get(2)?,
                    source: r.get(3)?,
                    subject: r.get(4)?,
                    body: r.get(5)?,
                    target: r.get(6)?,
                    attempts: r.get(7)?,
                    last_error: r.get(8)?,
                })
            })?;
            rows.collect()
        })
    }

    /// Ergebnis eines Zustellversuchs: zugestellt, neuer Versuch ab `next_try` oder endgültig gescheitert.
    pub fn outbox_result(
        &self,
        id: i64,
        now: i64,
        result: Result<(), (&str, Option<i64>)>,
    ) -> rusqlite::Result<()> {
        self.with(|c| {
            match result {
                Ok(()) => c.execute("UPDATE outbox SET attempts = attempts + 1, sent_at = ?2, last_error = NULL WHERE id = ?1", params![id, now])?,
                Err((err, Some(next))) => c.execute("UPDATE outbox SET attempts = attempts + 1, next_try = ?2, last_error = ?3 WHERE id = ?1", params![id, next, err])?,
                Err((err, None)) => c.execute("UPDATE outbox SET attempts = attempts + 1, failed_at = ?2, last_error = ?3 WHERE id = ?1", params![id, now, err])?,
            };
            Ok(())
        })
    }

    pub fn outbox_stats(&self) -> OutboxStats {
        let s = self.read(outbox_stats_on).unwrap_or_default();
        self.quick.lock().unwrap_or_else(|e| e.into_inner()).0 = s.clone();
        s
    }

    /// Wie `outbox_stats` + `used_bytes`, aber ohne zu warten: Ist die Datenbank gerade
    /// belegt (VACUUM, Wartung, große Abfrage), kommen die zuletzt gelesenen Werte.
    pub fn quick_stats(&self) -> (OutboxStats, i64) {
        if let Some(fresh) = self.try_read(|c| {
            (
                outbox_stats_on(c).unwrap_or_default(),
                used_bytes_on(c).unwrap_or(0),
            )
        }) {
            *self.quick.lock().unwrap_or_else(|e| e.into_inner()) = fresh.clone();
            return fresh;
        }
        self.quick.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Letzte Einträge der Warteschlange (für die Anzeige)
    pub fn outbox_list(&self, limit: usize) -> rusqlite::Result<Vec<serde_json::Value>> {
        self.read(|c| {
            let mut st = c.prepare(
                "SELECT id, created, channel, source, subject, attempts, next_try, sent_at, failed_at, last_error FROM outbox ORDER BY id DESC LIMIT ?1",
            )?;
            let rows = st.query_map([limit as i64], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?, "created": r.get::<_, i64>(1)?, "channel": r.get::<_, String>(2)?,
                    "source": r.get::<_, String>(3)?, "subject": r.get::<_, String>(4)?, "attempts": r.get::<_, i64>(5)?,
                    "next_try": r.get::<_, i64>(6)?, "sent_at": r.get::<_, Option<i64>>(7)?, "failed_at": r.get::<_, Option<i64>>(8)?,
                    "last_error": r.get::<_, Option<String>>(9)?,
                }))
            })?;
            rows.collect()
        })
    }

    /// Gibt freie Seiten an das Dateisystem zurück (VACUUM) und kürzt das WAL.
    pub fn vacuum(&self, now: i64) -> rusqlite::Result<()> {
        self.with(|c| {
            c.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
            set_meta(c, "last_vacuum", now)
        })
    }

    /// PRAGMA integrity_check; liefert (ok, Meldungen).
    pub fn integrity_check(&self, now: i64) -> rusqlite::Result<(bool, Vec<String>)> {
        self.with(|c| {
            let mut stmt = c.prepare("PRAGMA integrity_check(50)")?;
            let msgs: Vec<String> = stmt
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let ok = msgs.len() == 1 && msgs[0] == "ok";
            set_meta(c, "last_integrity_check", now)?;
            set_meta(c, "last_integrity_ok", ok as i64)?;
            Ok((ok, msgs))
        })
    }

    /// Löscht den gesamten Abfrageverlauf (Roh- und Stundenwerte); Traps bleiben.
    pub fn purge_history(&self) -> rusqlite::Result<()> {
        self.flush();
        self.with(|c| {
            c.execute_batch(
                "DELETE FROM samples; DELETE FROM samples_hourly; DELETE FROM metric_samples; DELETE FROM metric_hourly;
                 DELETE FROM meta WHERE key = 'agg_until';",
            )
        })
    }

    pub fn stats(&self) -> DbStats {
        let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let mut s = self
            .read(|c| {
                let one = |q: &str| c.query_row(q, [], |r| r.get::<_, i64>(0));
                // belegte Bytes je Tabelle inkl. ihrer Indizes (dbstat ist im gebündelten SQLite aktiv)
                let bytes = |t: &str| -> Option<i64> {
                    c.query_row(
                        "SELECT SUM(pgsize) FROM dbstat WHERE name = ?1 OR name IN (SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = ?1)",
                        [t],
                        |r| r.get::<_, Option<i64>>(0),
                    )
                    .ok()
                    .flatten()
                };
                let range = |q: &str| c.query_row(q, [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<i64>>(3)?)));
                let mut tables = Vec::new();
                for (name, q) in [
                    ("samples", "SELECT COUNT(*), MIN(ts), MAX(ts), COUNT(DISTINCT device_id) FROM samples"),
                    ("samples_hourly", "SELECT COUNT(*), MIN(hour), MAX(hour), COUNT(DISTINCT device_id) FROM samples_hourly"),
                    ("traps", "SELECT COUNT(*), MIN(ts), MAX(ts), COUNT(DISTINCT device_id) FROM traps"),
                    ("metric_samples", "SELECT COUNT(*), MIN(ts), MAX(ts), COUNT(DISTINCT device_id) FROM metric_samples"),
                    ("metric_hourly", "SELECT COUNT(*), MIN(hour), MAX(hour), COUNT(DISTINCT device_id) FROM metric_hourly"),
                    ("alerts", "SELECT COUNT(*), MIN(started), MAX(started), COUNT(DISTINCT device_id) FROM alerts"),
                ] {
                    let (rows, oldest, newest, devices) = range(q)?;
                    tables.push(TableStats { name, rows, bytes: bytes(name), oldest, newest, devices });
                }
                Ok(DbStats {
                    page_size: one("PRAGMA page_size")?,
                    page_count: one("PRAGMA page_count")?,
                    free_pages: one("PRAGMA freelist_count")?,
                    journal_mode: c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?,
                    sqlite_version: rusqlite::version().to_string(),
                    schema_version: get_meta(c, "schema")?.unwrap_or(0),
                    samples: tables[0].rows,
                    hourly: tables[1].rows,
                    traps: tables[2].rows,
                    metrics: tables[3].rows + tables[4].rows,
                    alerts: tables[5].rows,
                    tables,
                    aggregated_until: get_meta(c, "agg_until")?,
                    last_maintenance: get_meta(c, "last_maintenance")?,
                    last_vacuum: get_meta(c, "last_vacuum")?,
                    last_integrity_check: get_meta(c, "last_integrity_check")?,
                    last_integrity_ok: get_meta(c, "last_integrity_ok")?.map(|v| v != 0),
                    ..Default::default()
                })
            })
            .unwrap_or_default();
        s.path = self.path.display().to_string();
        s.in_memory = self.in_memory;
        if !self.in_memory {
            s.file_bytes = size(&self.path);
            s.wal_bytes = size(&self.path.with_extension("db-wal"));
        }
        s.size_bytes = s.file_bytes + s.wal_bytes;
        if let Some((free, total)) = self.path.parent().and_then(disk_space) {
            s.disk_free_bytes = Some(free);
            s.disk_total_bytes = Some(total);
        }
        s
    }
}

/// Freier und gesamter Speicher des Dateisystems (statvfs).
#[cfg(unix)]
pub(crate) fn disk_space(dir: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: gültiger, nullterminierter Pfad und beschreibbarer Puffer
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let f = st.f_frsize as u64;
    Some((st.f_bavail as u64 * f, st.f_blocks as u64 * f))
}

/// Freier und gesamter Speicher des Laufwerks (Windows: GetDiskFreeSpaceExW).
#[cfg(windows)]
pub(crate) fn disk_space(dir: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
    // SAFETY: nullterminierter UTF-16-Pfad und gültige Ausgabezeiger
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) };
    (ok != 0).then_some((avail, total))
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn disk_space(_dir: &Path) -> Option<(u64, u64)> {
    None
}

fn get_meta(c: &Connection, key: &str) -> rusqlite::Result<Option<i64>> {
    c.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| {
        r.get::<_, i64>(0)
    })
    .optional()
}

fn set_meta(c: &Connection, key: &str, value: i64) -> rusqlite::Result<()> {
    c.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
        params![key, value],
    )
    .map(|_| ())
}

fn init(c: &Connection) -> rusqlite::Result<()> {
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    // WAL: Lesen blockiert Schreiben nicht; NORMAL reicht mit WAL (crash-sicher, schneller)
    let _: String = c.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    c.execute_batch(
        "PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS samples (
           device_id TEXT NOT NULL,
           ts        INTEGER NOT NULL,
           state     INTEGER NOT NULL,   -- 0 unknown, 1 up, 2 down
           snmp_ok   INTEGER,
           tcp_ok    INTEGER,
           ifs_up    INTEGER,
           ifs_down  INTEGER,
           rtt_ms    INTEGER,
           uptime    TEXT,
           error     TEXT
         );
         CREATE INDEX IF NOT EXISTS samples_dev_ts ON samples (device_id, ts);
         CREATE INDEX IF NOT EXISTS samples_ts ON samples (ts);
         CREATE TABLE IF NOT EXISTS samples_hourly (
           device_id    TEXT NOT NULL,
           hour         INTEGER NOT NULL,
           n            INTEGER NOT NULL,
           n_up         INTEGER NOT NULL,
           n_down       INTEGER NOT NULL,
           ifs_up_avg   REAL,
           ifs_down_avg REAL,
           ifs_down_max INTEGER,
           rtt_avg      REAL,
           rtt_max      INTEGER,
           PRIMARY KEY (device_id, hour)
         ) WITHOUT ROWID;
         CREATE INDEX IF NOT EXISTS hourly_hour ON samples_hourly (hour);
         CREATE TABLE IF NOT EXISTS traps (
           id          INTEGER PRIMARY KEY AUTOINCREMENT,
           ts          INTEGER NOT NULL,
           source      TEXT NOT NULL,
           device_id   TEXT,
           device_name TEXT,
           verified    INTEGER NOT NULL,
           version     TEXT NOT NULL,
           kind        TEXT NOT NULL,
           trap_oid    TEXT NOT NULL,
           trap_name   TEXT,
           uptime      TEXT,
           user        TEXT,
           varbinds    TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS traps_ts ON traps (ts);
         CREATE INDEX IF NOT EXISTS traps_dev ON traps (device_id, id);
         CREATE TABLE IF NOT EXISTS metric_samples (
           device_id TEXT NOT NULL,
           ts        INTEGER NOT NULL,
           metric    TEXT NOT NULL,
           value     REAL NOT NULL
         );
         CREATE INDEX IF NOT EXISTS metric_dev ON metric_samples (device_id, metric, ts);
         CREATE INDEX IF NOT EXISTS metric_ts ON metric_samples (ts);
         CREATE TABLE IF NOT EXISTS metric_hourly (
           device_id TEXT NOT NULL,
           hour      INTEGER NOT NULL,
           metric    TEXT NOT NULL,
           n         INTEGER NOT NULL,
           avg       REAL,
           max       REAL,
           PRIMARY KEY (device_id, metric, hour)
         ) WITHOUT ROWID;
         CREATE INDEX IF NOT EXISTS metric_hourly_hour ON metric_hourly (hour);
         CREATE TABLE IF NOT EXISTS alerts (
           id          INTEGER PRIMARY KEY AUTOINCREMENT,
           akey        TEXT NOT NULL,       -- Gerät|Regel|Instanz
           device_id   TEXT NOT NULL,
           device_name TEXT NOT NULL,
           rule_id     TEXT NOT NULL,
           metric      TEXT NOT NULL,
           instance    TEXT NOT NULL,
           label       TEXT NOT NULL,
           severity    INTEGER NOT NULL,    -- 1 Warnung, 2 kritisch
           peak        INTEGER NOT NULL,
           value       REAL,
           text        TEXT,
           threshold   REAL,
           unit        TEXT NOT NULL,
           started     INTEGER NOT NULL,
           updated     INTEGER NOT NULL,
           ended       INTEGER,
           acked_by    TEXT,
           acked_at    INTEGER,
           ack_note    TEXT
         );
         CREATE INDEX IF NOT EXISTS alerts_open ON alerts (ended, akey);
         CREATE INDEX IF NOT EXISTS alerts_dev ON alerts (device_id, id);
         CREATE TABLE IF NOT EXISTS outbox (
           id         INTEGER PRIMARY KEY AUTOINCREMENT,
           created    INTEGER NOT NULL,
           channel    TEXT NOT NULL,       -- mail | webhook | syslog
           source     TEXT NOT NULL,       -- alert | trap | health | test
           subject    TEXT NOT NULL,
           body       TEXT NOT NULL,
           target     TEXT NOT NULL,       -- Mail: Empfänger (JSON), sonst leer (Ziel aus den Einstellungen)
           attempts   INTEGER NOT NULL,
           next_try   INTEGER NOT NULL,
           sent_at    INTEGER,
           failed_at  INTEGER,
           last_error TEXT
         );
         CREATE INDEX IF NOT EXISTS outbox_open ON outbox (sent_at, failed_at, next_try);",
    )?;
    // Schema 4 (v1.93): Vermerk beim Quittieren. Bestehende Datenbanken bekommen die Spalte nachträglich.
    let has_note: bool = c
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('alerts') WHERE name = 'ack_note'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)?;
    if !has_note {
        c.execute_batch("ALTER TABLE alerts ADD COLUMN ack_note TEXT;")?;
    }
    if get_meta(c, "schema")?.unwrap_or(0) < SCHEMA_VERSION {
        set_meta(c, "schema", SCHEMA_VERSION)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- Verfügbarkeit

/// Betrachteter Zeitraum der Verfügbarkeitsauswertung in Tagen
pub const AVAIL_DAYS: i64 = 90;
/// Höchstzahl gelieferter Ausfälle (neueste zuerst)
const MAX_OUTAGES: usize = 200;

/// Rohwert für die Auswertung: (Zeitpunkt, nicht erreichbar, Fehlertext)
pub type RawState = (i64, bool, Option<String>);

/// Ein Ausfall (zusammenhängende „down“-Abfragen)
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Outage {
    /// erste Abfrage mit „nicht erreichbar“
    pub start: i64,
    /// erste Abfrage danach mit „erreichbar“ (None = dauert an)
    pub end: Option<i64>,
    /// Dauer in Sekunden (bei andauerndem Ausfall bis jetzt)
    pub secs: i64,
    /// Fehlertext der ersten Abfrage des Ausfalls
    pub error: Option<String>,
    /// nur aus Stundenwerten ermittelt (stundengenau, Dauer geschätzt)
    pub approx: bool,
}

/// Kennzahlen eines Zeitraums
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AvailPeriod {
    pub days: i64,
    /// Verfügbarkeit in Prozent (None ohne Abfragen)
    pub availability: Option<f64>,
    pub polls: i64,
    pub polls_down: i64,
    /// Ausfälle, die im Zeitraum (teilweise) liegen
    pub outages: i64,
    /// Ausfallzeit in Sekunden (auf den Zeitraum begrenzt)
    pub downtime: i64,
    /// längster Ausfall in Sekunden
    pub longest: i64,
    /// mittlere Dauer bis zur Wiederherstellung (abgeschlossene Ausfälle), Sekunden
    pub mttr: Option<i64>,
    /// mittlere Zeit zwischen Ausfällen (erfasste Zeit / Anzahl Ausfälle), Sekunden
    pub mtbf: Option<i64>,
    /// Beginn der Aufzeichnung, falls später als der Beginn des Zeitraums
    pub covered_from: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Availability {
    pub now: i64,
    /// "up" | "down" | "unknown" laut letzter gespeicherter Abfrage
    pub state: &'static str,
    /// seit wann dieser Zustand besteht (bzw. mindestens seit, siehe since_exact)
    pub since: Option<i64>,
    /// false = Zustand besteht seit Beginn der Aufzeichnung (also mindestens so lange)
    pub since_exact: bool,
    /// erste erfasste Abfrage im betrachteten Zeitraum
    pub first: Option<i64>,
    pub periods: Vec<AvailPeriod>,
    /// neueste zuerst
    pub outages: Vec<Outage>,
    pub outages_total: usize,
}

/// Reine Berechnung (testbar): `raw` aufsteigend, `hourly` = (Stunde, n_up, n_down) aufsteigend
/// und vollständig vor dem ersten Rohwert.
pub fn compute_availability(
    raw: &[RawState],
    hourly: &[(i64, i64, i64)],
    now: i64,
) -> Availability {
    let mut outages: Vec<Outage> = Vec::new();
    // 1) Stundenwerte: zusammenhängende Stunden mit „down“ → ein Ausfall (geschätzte Dauer)
    let mut cur: Option<Outage> = None;
    for &(hour, up, down) in hourly {
        let est = if up + down > 0 {
            down * HOUR / (up + down)
        } else {
            0
        };
        if down > 0 {
            match cur.as_mut() {
                Some(o) if o.end == Some(hour) => {
                    o.end = Some(hour + HOUR);
                    o.secs += est;
                }
                _ => {
                    if let Some(o) = cur.take() {
                        outages.push(o);
                    }
                    cur = Some(Outage {
                        start: hour,
                        end: Some(hour + HOUR),
                        secs: est.max(1),
                        error: None,
                        approx: true,
                    });
                }
            }
        } else if let Some(o) = cur.take() {
            outages.push(o);
        }
    }
    // 2) Rohwerte: Ausfall von der ersten „down“- bis zur nächsten „up“-Abfrage
    let mut open: Option<Outage> = None;
    // Ende des Stundenanteils, wenn ein Rohwert-Ausfall an einen Stunden-Ausfall anschließt
    let mut merge_end = 0i64;
    for (ts, down, err) in raw {
        if *down {
            if open.is_none() {
                // nahtlos an einen Stunden-Ausfall anschließen
                match cur.take() {
                    Some(mut o) if o.end.is_some_and(|e| *ts - e <= HOUR) => {
                        merge_end = o.end.take().unwrap_or(*ts);
                        open = Some(o);
                    }
                    other => {
                        if let Some(o) = other {
                            outages.push(o);
                        }
                        open = Some(Outage {
                            start: *ts,
                            end: None,
                            secs: 0,
                            error: err.clone(),
                            approx: false,
                        });
                    }
                }
            }
        } else {
            if let Some(o) = cur.take() {
                outages.push(o);
            }
            if let Some(mut o) = open.take() {
                o.end = Some(*ts);
                o.secs = if o.approx {
                    o.secs + (*ts - merge_end).max(0)
                } else {
                    *ts - o.start
                };
                outages.push(o);
            }
        }
    }
    if let Some(o) = cur.take() {
        outages.push(o);
    }
    if let Some(mut o) = open.take() {
        o.secs = if o.approx {
            o.secs + (now - merge_end).max(0)
        } else {
            (now - o.start).max(0)
        };
        outages.push(o);
    }

    let first = match (hourly.first(), raw.first()) {
        (Some(h), _) => Some(h.0),
        (None, Some(r)) => Some(r.0),
        _ => None,
    };
    let state = match raw.last() {
        Some((_, true, _)) => "down",
        Some(_) => "up",
        None => match hourly.last() {
            Some(&(_, u, d)) if d > 0 && u == 0 => "down",
            Some(_) => "up",
            None => "unknown",
        },
    };
    let (since, since_exact) = match state {
        "down" => (outages.last().map(|o| o.start), true),
        "up" => match outages.last().and_then(|o| o.end) {
            Some(e) => (Some(e), true),
            None => (first, false),
        },
        _ => (None, false),
    };

    let periods = [1, 7, 30, AVAIL_DAYS]
        .iter()
        .map(|&days| {
            let from = now - days * DAY;
            let (mut up, mut down) = (0i64, 0i64);
            for &(hour, u, d) in hourly {
                if hour >= from - from.rem_euclid(HOUR) {
                    up += u;
                    down += d;
                }
            }
            for (ts, d, _) in raw {
                if *ts >= from {
                    if *d {
                        down += 1
                    } else {
                        up += 1
                    }
                }
            }
            let mut n = 0i64;
            let mut downtime = 0i64;
            let mut longest = 0i64;
            let (mut closed, mut closed_secs) = (0i64, 0i64);
            for o in &outages {
                let end = o.end.unwrap_or(now);
                if end <= from {
                    continue;
                }
                n += 1;
                // Anteil im Zeitraum (geschätzte Dauern proportional kürzen)
                let span = (end - o.start).max(1);
                let inside = end - o.start.max(from);
                downtime += if o.approx {
                    o.secs * inside / span
                } else {
                    inside
                };
                longest = longest.max(o.secs);
                if o.end.is_some() {
                    closed += 1;
                    closed_secs += o.secs;
                }
            }
            let covered = first.map(|f| f.max(from)).unwrap_or(now);
            let observed = (now - covered).max(0);
            AvailPeriod {
                days,
                availability: if up + down > 0 {
                    Some(up as f64 * 100.0 / (up + down) as f64)
                } else {
                    None
                },
                polls: up + down,
                polls_down: down,
                outages: n,
                downtime,
                longest,
                mttr: if closed > 0 {
                    Some(closed_secs / closed)
                } else {
                    None
                },
                mtbf: if n > 0 {
                    Some((observed - downtime).max(0) / n)
                } else {
                    None
                },
                covered_from: first.filter(|f| *f > from),
            }
        })
        .collect();

    let outages_total = outages.len();
    outages.reverse();
    outages.truncate(MAX_OUTAGES);
    Availability {
        now,
        state,
        since,
        since_exact,
        first,
        periods,
        outages,
        outages_total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("mondb-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn availability_outages_and_periods() {
        let now = 100 * DAY;
        // Rohwerte: jede Minute der letzten 2 Stunden, Ausfall 30 min (Minute 40..70)
        let raw: Vec<RawState> = (0..120)
            .map(|m| {
                let ts = now - 2 * HOUR + m * 60;
                let down = (40..70).contains(&m);
                (ts, down, down.then(|| "Keine Antwort".to_string()))
            })
            .collect();
        // Stundenwerte davor: 3 Tage alles erreichbar, eine Stunde mit 30 von 60 Abfragen „down“
        let start = now - 2 * HOUR - 3 * DAY;
        let hourly: Vec<(i64, i64, i64)> = (0..72)
            .map(|h| {
                (
                    start + h * HOUR,
                    if h == 10 { 30 } else { 60 },
                    if h == 10 { 30 } else { 0 },
                )
            })
            .collect();
        let a = compute_availability(&raw, &hourly, now);
        assert_eq!(a.state, "up");
        assert_eq!(a.outages_total, 2);
        // neueste zuerst: minutengenauer Ausfall von 30 min mit Fehlertext
        let o = &a.outages[0];
        assert!(!o.approx);
        assert_eq!(o.start, now - 2 * HOUR + 40 * 60);
        assert_eq!(o.end, Some(now - 2 * HOUR + 70 * 60));
        assert_eq!(o.secs, 30 * 60);
        assert_eq!(o.error.as_deref(), Some("Keine Antwort"));
        // älterer Ausfall aus Stundenwerten: geschätzt 30 min
        assert!(a.outages[1].approx);
        assert_eq!(a.outages[1].secs, 30 * 60);
        assert_eq!(a.since, Some(now - 2 * HOUR + 70 * 60));
        assert!(a.since_exact);
        let p1 = &a.periods[0];
        assert_eq!(p1.days, 1);
        assert_eq!(p1.outages, 1);
        assert_eq!(p1.downtime, 30 * 60);
        assert_eq!(p1.polls, 22 * 60 + 120);
        assert_eq!(p1.polls_down, 30);
        let p7 = &a.periods[1];
        assert_eq!(p7.outages, 2);
        assert_eq!(p7.longest, 30 * 60);
        assert_eq!(p7.mttr, Some(30 * 60));
        assert!(p7.covered_from.is_some());
        assert!(
            (p7.availability.unwrap()
                - 100.0 * (72.0 * 60.0 - 30.0 + 90.0) / (72.0 * 60.0 + 120.0))
                .abs()
                < 1e-9
        );
    }

    #[test]
    fn alert_ack_and_escalation_resets_ack() {
        let d = tmp();
        let db = MonitorDb::open(&d);
        let a = crate::alerts::Alert {
            akey: "g1|temp|".into(),
            device_id: "g1".into(),
            device_name: "Gerät 1".into(),
            metric: "temp".into(),
            severity: 1,
            peak: 1,
            value: Some(70.0),
            started: 1000,
            updated: 1000,
            ..Default::default()
        };
        let id = db.alert_open(&a).unwrap();
        assert!(db.alert_ack(id, "admin", 1100, Some("Techniker unterwegs")));
        assert_eq!(
            db.list_alerts(true, None, 10)[0].ack_note.as_deref(),
            Some("Techniker unterwegs")
        );
        // gleicher Schweregrad: Quittierung bleibt
        db.alert_update(&a.akey, 1, Some(72.0), None, None, 1200);
        let l = db.list_alerts(true, None, 10);
        assert_eq!(l[0].acked_at, Some(1100));
        // Eskalation auf kritisch: Quittierung wird aufgehoben (neuer Alarm)
        db.alert_update(&a.akey, 2, Some(90.0), None, None, 1300);
        let l = db.list_alerts(true, None, 10);
        assert_eq!(l[0].severity, 2);
        assert_eq!(l[0].acked_at, None);
        assert_eq!(l[0].acked_by, None);
        // erneut quittiert, Rückgang auf Warnung: bleibt quittiert
        assert!(db.alert_ack(id, "admin", 1400, None));
        db.alert_update(&a.akey, 1, Some(75.0), None, None, 1500);
        let l = db.list_alerts(true, None, 10);
        assert_eq!(l[0].acked_at, Some(1400));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn availability_ongoing_outage_and_db() {
        let d = tmp();
        let db = MonitorDb::open(&d);
        let now = 50 * DAY;
        let st = |state: &str, ts: i64| DeviceStatus {
            state: state.into(),
            checked_at: ts,
            error: (state == "down").then(|| "weg".into()),
            ..Default::default()
        };
        db.insert_sample("g1", &st("up", now - 600), Some(3));
        db.insert_sample("g1", &st("down", now - 300), None);
        db.insert_sample("g1", &st("down", now - 60), None);
        db.insert_sample("g2", &st("up", now - 60), None);
        let a = db.availability("g1", now).unwrap();
        assert_eq!(a.state, "down");
        assert_eq!(a.since, Some(now - 300));
        assert_eq!(a.outages.len(), 1);
        assert_eq!(a.outages[0].end, None);
        assert_eq!(a.outages[0].secs, 300);
        assert_eq!(a.outages[0].error.as_deref(), Some("weg"));
        assert_eq!(a.periods[0].downtime, 300);
        // ohne Ausfall: Zustand seit Beginn der Aufzeichnung (mindestens)
        let b = db.availability("g2", now).unwrap();
        assert_eq!(b.state, "up");
        assert!(!b.since_exact);
        assert_eq!(b.periods[0].availability, Some(100.0));
        assert_eq!(db.availability("fehlt", now).unwrap().state, "unknown");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn outbox_retry_and_delivery() {
        let d = tmp();
        let db = MonitorDb::open(&d);
        let item = OutboxItem {
            channel: "mail".into(),
            source: "alert".into(),
            subject: "S".into(),
            body: "B".into(),
            target: "[\"a@b.c\"]".into(),
            ..Default::default()
        };
        let id = db.outbox_add(&item, 1000).unwrap();
        assert_eq!(db.outbox_due(1000, 10).unwrap().len(), 1);
        db.outbox_result(id, 1000, Err(("SMTP weg", Some(1030))))
            .unwrap();
        assert!(db.outbox_due(1010, 10).unwrap().is_empty());
        let due = db.outbox_due(1030, 10).unwrap();
        assert_eq!(due[0].attempts, 1);
        assert_eq!(due[0].last_error.as_deref(), Some("SMTP weg"));
        db.outbox_result(id, 1030, Ok(())).unwrap();
        assert!(db.outbox_due(9999, 10).unwrap().is_empty());
        let id2 = db.outbox_add(&item, 2000).unwrap();
        db.outbox_result(id2, 2000, Err(("endgültig", None)))
            .unwrap();
        assert!(db.outbox_due(99999, 10).unwrap().is_empty());
        assert_eq!(db.outbox_list(10).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn size_limit_deletes_oldest_raw_values_first() {
        let d = tmp();
        let db = MonitorDb::open(&d);
        let now = 100 * DAY;
        // 20 Tage Messwerte, je Tag viele Zeilen (~ einige MB insgesamt)
        let vals: Vec<(String, f64)> = (0..50)
            .map(|i| (format!("metric_{i:02}_mit_langem_namen"), i as f64))
            .collect();
        for day in 0..20 {
            for k in 0..60 {
                db.insert_metrics(&format!("geraet-{k}"), now - (20 - day) * DAY + k, &vals);
            }
        }
        let before = db.used_bytes();
        assert!(before > 1_048_576, "{before}");
        let limit_mb = (before / 1_048_576 / 2).max(1);
        let n = db.enforce_size(limit_mb, now).unwrap();
        assert!(n > 0);
        assert!(db.used_bytes() <= limit_mb * 1_048_576);
        // die jüngsten Werte bleiben
        let newest: i64 = db
            .with(|c| c.query_row("SELECT MAX(ts) FROM metric_samples", [], |r| r.get(0)))
            .unwrap();
        assert!(newest >= now - DAY);
        let oldest: i64 = db
            .with(|c| c.query_row("SELECT MIN(ts) FROM metric_samples", [], |r| r.get(0)))
            .unwrap();
        assert!(oldest > now - 20 * DAY);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn st(state: &str, ts: i64) -> DeviceStatus {
        DeviceStatus {
            state: state.into(),
            checked_at: ts,
            ifs_up: Some(4),
            ifs_down: Some(1),
            snmp_ok: Some(state == "up"),
            ..Default::default()
        }
    }

    #[test]
    fn wal_samples_downsampling_and_retention() {
        let dir = tmp();
        let db = MonitorDb::open(&dir);
        let mode: String = db
            .with(|c| c.query_row("PRAGMA journal_mode", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(mode, "wal");
        let base = 1_000_000 * HOUR; // volle Stunde
                                     // 3 Stunden à 6 Werte, jeweils 1 x down
        for h in 0..3 {
            for i in 0..6 {
                let ts = base + h * HOUR + i * 600;
                db.insert_sample(
                    "d1",
                    &st(if i == 0 { "down" } else { "up" }, ts),
                    Some(10 + i as u32),
                );
            }
        }
        let now = base + 3 * HOUR + 60;
        let ret = Retention {
            raw_days: 1,
            hourly_days: 30,
            trap_days: 7,
            alert_days: 30,
            max_mb: 0,
        };
        db.maintain(now, &ret).unwrap();
        let s = db.stats();
        assert_eq!(s.hourly, 3);
        assert_eq!(s.samples, 18, "Rohwerte innerhalb der Frist bleiben");
        // Rohverlauf
        let h = db.history("d1", 24, now, 1).unwrap();
        assert_eq!(h.resolution, "raw");
        assert_eq!(h.points.len(), 18);
        assert!((h.availability.unwrap() - 15.0 * 100.0 / 18.0).abs() < 1e-9);
        // Stundenverlauf (Rohfrist 1 Tag < 72 h)
        let h = db.history("d1", 72, now, 1).unwrap();
        assert_eq!(h.resolution, "hour");
        assert_eq!(h.points.len(), 3);
        assert_eq!((h.points[0].n, h.points[0].up, h.points[0].down), (6, 5, 1));
        assert_eq!(h.points[0].rtt_max_ms, Some(15.0));
        // neue Werte in der laufenden Stunde erscheinen auch im Stundenverlauf
        db.insert_sample("d1", &st("up", now), None);
        assert_eq!(db.history("d1", 72, now + 1, 1).unwrap().points.len(), 4);
        // zweiter Lauf verdichtet nichts doppelt
        db.maintain(now, &ret).unwrap();
        assert_eq!(db.stats().hourly, 3);
        // zwei Tage später: Rohwerte weg, Stundenwerte bleiben
        let later = now + 2 * DAY;
        db.maintain(later, &ret).unwrap();
        let s = db.stats();
        assert_eq!(s.samples, 0);
        assert_eq!(s.hourly, 4);
        // nach Ablauf der Stunden-Frist alles weg
        db.maintain(now + 31 * DAY, &ret).unwrap();
        assert_eq!(db.stats().hourly, 0);
        // letzter Status / Löschen
        db.insert_sample("d2", &st("down", later), Some(5));
        let ls = db.last_status();
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0].1.state, "down");
        db.delete_device("d2");
        assert!(db.last_status().is_empty());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn trap(ts: i64, dev: Option<&str>) -> TrapRecord {
        TrapRecord {
            id: 0,
            ts,
            source: "10.0.0.1".into(),
            device_id: dev.map(String::from),
            device_name: None,
            verified: true,
            version: "v2c".into(),
            kind: "trap".into(),
            trap_oid: "1.3.6.1.6.3.1.1.5.4".into(),
            trap_name: Some("linkUp".into()),
            uptime: None,
            user: None,
            varbinds: vec![("1.3.6.1.2.1.2.2.1.1.1".into(), "1".into())],
        }
    }

    #[test]
    fn traps_migration_query_and_retention() {
        let dir = tmp();
        std::fs::create_dir_all(dir.join("devices")).unwrap();
        let old: String = (1..=3)
            .map(|i| {
                serde_json::to_string(&TrapRecord {
                    id: i,
                    ..trap(1000 + i as i64, Some("a"))
                })
                .unwrap()
                    + "\n"
            })
            .collect();
        std::fs::write(dir.join("devices").join("traps.jsonl"), old).unwrap();
        let db = MonitorDb::open(&dir);
        assert!(
            !dir.join("devices").join("traps.jsonl").exists(),
            "altes Log wird nach Übernahme gelöscht"
        );
        assert_eq!(db.list_traps(None, 100).len(), 3);
        let id = db.insert_trap(&trap(5 * DAY, Some("b"))).unwrap();
        assert_eq!(id, 4);
        let l = db.list_traps(None, 2);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].id, 4, "neueste zuerst");
        assert_eq!(l[0].varbinds.len(), 1);
        assert_eq!(db.list_traps(Some("b"), 100).len(), 1);
        db.maintain(
            5 * DAY + 10,
            &Retention {
                raw_days: 1,
                hourly_days: 0,
                trap_days: 1,
                alert_days: 0,
                max_mb: 0,
            },
        )
        .unwrap();
        assert_eq!(db.list_traps(None, 100).len(), 1, "alte Traps gelöscht");
        db.clear_traps();
        assert!(db.list_traps(None, 100).is_empty());
        drop(db);
        // Daten überleben das erneute Öffnen
        let db = MonitorDb::open(&dir);
        db.insert_trap(&trap(1, None));
        drop(db);
        assert_eq!(MonitorDb::open(&dir).list_traps(None, 10).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stats_vacuum_integrity_purge() {
        let dir = tmp();
        let db = MonitorDb::open(&dir);
        for i in 0..2000 {
            db.insert_sample(
                if i % 2 == 0 { "a" } else { "b" },
                &st("up", 1000 + i),
                Some(3),
            );
        }
        let s = db.stats();
        assert_eq!(s.journal_mode, "wal");
        assert_eq!(s.tables.len(), 6);
        assert_eq!(s.tables[0].rows, 2000);
        assert_eq!(s.tables[0].devices, Some(2));
        assert_eq!(
            (s.tables[0].oldest, s.tables[0].newest),
            (Some(1000), Some(2999))
        );
        assert!(
            s.tables[0].bytes.unwrap_or(0) > 0,
            "dbstat liefert Belegung"
        );
        assert!(s.page_count > 0 && s.page_size > 0);
        assert!(s.size_bytes > 0);
        let (ok, msgs) = db.integrity_check(5).unwrap();
        assert!(ok, "{msgs:?}");
        db.purge_history().unwrap();
        assert!(
            db.stats().free_pages > 0,
            "gelöschte Zeilen hinterlassen freie Seiten"
        );
        db.vacuum(6).unwrap();
        let s = db.stats();
        assert_eq!(s.free_pages, 0);
        assert_eq!(s.samples, 0);
        assert_eq!(
            (s.last_vacuum, s.last_integrity_check, s.last_integrity_ok),
            (Some(6), Some(5), Some(true))
        );
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retention_env_defaults() {
        assert_eq!(
            Retention::default(),
            Retention {
                raw_days: 7,
                hourly_days: 365,
                trap_days: 90,
                alert_days: 365,
                max_mb: 5120
            }
        );
    }

    #[test]
    fn quick_stats_never_wait_for_a_busy_db() {
        let d = tmp();
        let db = MonitorDb::open(&d);
        let first = db.quick_stats();
        assert!(first.1 > 0);
        // Datenbank belegt (z. B. VACUUM): sofort die letzten Werte statt zu warten
        let guard = db.conn.lock().unwrap();
        let t = std::time::Instant::now();
        let busy = db.quick_stats();
        assert!(t.elapsed() < std::time::Duration::from_millis(100));
        assert_eq!(busy.1, first.1);
        drop(guard);
        let _ = std::fs::remove_dir_all(&d);
    }
}
