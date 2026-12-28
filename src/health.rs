//! Selbstüberwachung für den 24/7-Betrieb (seit v1.38.0).
//!
//! Der NETGEAR Align Controller startet abgestürzte Container nicht zuverlässig neu,
//! deshalb muss sich die App selbst helfen:
//! - **Supervisor** ([`supervise`]): Hintergrund-Tasks (Poller, Trap-Empfänger, Wartung)
//!   werden nach einem Panic oder unerwartetem Ende protokolliert und neu gestartet;
//!   ein Task, der keinen Herzschlag ([`beat`]) mehr meldet, wird abgebrochen und neu gestartet.
//! - **Panic-Hook**: Panics landen im App-Log (nicht nur auf stderr), der Prozess läuft weiter.
//! - **Health-Prüfung** (`GET /healthz`, Docker-HEALTHCHECK; Details für Admins unter
//!   `GET /api/health`): Poller, Trap-Empfänger, Datenbanken, Speicherplatz, Uhr, Tasks, Heartbeat.
//! - **Selbst-Alarm**: Verschlechtert sich eine Prüfung, geht eine Mail an die
//!   Alarm-Empfänger (gedrosselt), bei Besserung eine Entwarnung.
//! - **Heartbeat nach außen** (HEARTBEAT_URL, z. B. Healthchecks.io oder Uptime Kuma Push):
//!   regelmäßiger Aufruf, solange keine Prüfung fehlschlägt. Bleibt er aus, meldet der
//!   externe Dienst den Ausfall – auch wenn App oder Controller ganz stehen.
//!   Optional tägliche Statusmail (HEARTBEAT_MAIL_HOUR).
//! - **Uhrprüfung**: Uhr vor dem Mindestdatum, Zeitsprünge (Wanduhr gegen monotone Uhr)
//!   und Abweichung gegen einen NTP-Server (CLOCK_NTP_SERVER) bzw. den `Date`-Header der
//!   Heartbeat-Gegenstelle. Bei Zeitsprüngen setzt die DB-Wartung einmal aus.
//! - **Herunterfahren** ([`shutdown`]): SIGTERM/SIGINT → App-Log leeren, Datenbanken checkpointen.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::json;

use crate::state::AppState;

/// Frühestes plausibles Datum (2026-12-01 UTC): eine Uhr davor ist sicher falsch.
pub const CLOCK_MIN: i64 = 1_796_083_200;
/// Abweichung zur Referenzzeit, ab der gewarnt wird (Sekunden)
const CLOCK_MAX_OFFSET: f64 = 120.0;
/// Zeitsprung (Wanduhr gegen monotone Uhr), der gemeldet wird (Sekunden)
const CLOCK_JUMP: i64 = 60;
/// Zeitsprung, bei dem die DB-Wartung einmal aussetzt (Sekunden)
const CLOCK_JUMP_MAINT: i64 = 3600;
/// Takt der Selbstüberwachung
const WATCH_TICK: Duration = Duration::from_secs(30);
/// Prüftakt des Supervisors für Tasks mit Herzschlag
const SUPERVISOR_TICK: Duration = Duration::from_secs(5);
/// Kommt der Prüftakt des Supervisors so viel zu spät, war der ganze Prozess angehalten
/// (Ruhezustand des Rechners, pausierte VM/Container, Runtime blockiert). Dann hatte auch
/// der Task keine Gelegenheit für einen Herzschlag – das ist kein Hänger des Tasks.
const STALL_GAP: Duration = Duration::from_secs(30);
/// Selbst-Alarm erst, wenn eine Prüfung so lange schlecht ist
const ALERT_AFTER: i64 = 60;
/// höchstens eine Erinnerung je Prüfung in diesem Abstand
const ALERT_REPEAT: i64 = 6 * 3600;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct TaskInfo {
    pub restarts: u32,
    pub last_restart: Option<i64>,
    pub last_reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ClockState {
    /// Referenzzeit − eigene Zeit (Sekunden), positiv = eigene Uhr geht nach
    pub offset_s: Option<f64>,
    pub source: Option<String>,
    pub checked_at: Option<i64>,
    pub error: Option<String>,
    /// letzter Zeitsprung (Zeitpunkt, Sprung in Sekunden)
    pub last_jump: Option<(i64, i64)>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct HeartbeatState {
    pub enabled: bool,
    pub interval_s: u64,
    pub last_ok: Option<i64>,
    pub last_error: Option<(i64, String)>,
    /// Ping ausgelassen, weil eine Prüfung fehlschlägt
    pub last_skipped: Option<i64>,
    pub daily_mail_hour: Option<u32>,
    pub last_daily_mail: Option<i64>,
}

#[derive(Default)]
struct AlertMem {
    /// seit wann schlecht
    since: i64,
    /// Mail verschickt (dann gibt es auch eine Entwarnung)
    mailed: bool,
    last_mail: i64,
}

pub struct Health {
    started: i64,
    beats: Mutex<HashMap<&'static str, Instant>>,
    tasks: Mutex<BTreeMap<&'static str, TaskInfo>>,
    panics: AtomicU64,
    last_panic: Mutex<Option<(i64, String)>>,
    shutting_down: AtomicBool,
    clock: Mutex<ClockState>,
    heartbeat: Mutex<HeartbeatState>,
    alerted: Mutex<HashMap<&'static str, AlertMem>>,
    /// größter Zeitsprung seit der letzten DB-Wartung (Sekunden, Betrag)
    pending_jump: AtomicI64,
    /// Anzahl erwarteter Trap-Empfänger (0 = abgeschaltet)
    traps_expected: AtomicUsize,
    /// letzte Unterbrechung des ganzen Prozesses (Zeitpunkt, Dauer in Sekunden)
    last_stall: Mutex<Option<(i64, u64)>>,
}

static H: OnceLock<Health> = OnceLock::new();

pub fn get() -> &'static Health {
    H.get_or_init(|| Health {
        started: now(),
        beats: Mutex::new(HashMap::new()),
        tasks: Mutex::new(BTreeMap::new()),
        panics: AtomicU64::new(0),
        last_panic: Mutex::new(None),
        shutting_down: AtomicBool::new(false),
        clock: Mutex::new(ClockState::default()),
        heartbeat: Mutex::new(HeartbeatState::default()),
        alerted: Mutex::new(HashMap::new()),
        pending_jump: AtomicI64::new(0),
        traps_expected: AtomicUsize::new(0),
        last_stall: Mutex::new(None),
    })
}

/// Herzschlag eines überwachten Tasks
pub fn beat(name: &'static str) {
    get().beats.lk().insert(name, Instant::now());
}

fn beat_age(name: &'static str) -> Option<Duration> {
    get().beats.lk().get(name).map(|t| t.elapsed())
}

/// Ergebnis einer Prüfung des Supervisors
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// Task lebt
    Alive,
    /// Prozess war angehalten (Prüftakt kam `gap` zu spät): Frist neu beginnen, kein Neustart
    Paused,
    /// Task meldet sich nicht, obwohl er laufen konnte: neu starten
    Stale,
}

/// `gap` = Abstand seit der letzten Prüfung, `age` = Alter des letzten Herzschlags.
fn judge(gap: Duration, age: Option<Duration>, max: Duration) -> Verdict {
    if gap >= STALL_GAP {
        Verdict::Paused
    } else if age.is_some_and(|a| a > max) {
        Verdict::Stale
    } else {
        Verdict::Alive
    }
}

/// Unterbrechung des ganzen Prozesses vermerken (einmal je Ereignis, auch wenn
/// mehrere überwachte Tasks sie gleichzeitig bemerken).
fn note_stall(gap: Duration) {
    let t = now();
    {
        let mut ls = get().last_stall.lk();
        if matches!(*ls, Some((at, _)) if t - at < 60) {
            return;
        }
        *ls = Some((t, gap.as_secs()));
    }
    let msg = format!(
        "Prozess war {} s angehalten (Ruhezustand, pausierte VM oder blockierte Laufzeit) – Überwachung der Hintergrund-Tasks neu angesetzt, kein Neustart",
        gap.as_secs()
    );
    tracing::warn!("{msg}");
    crate::applog::app(
        crate::applog::Level::Warn,
        "system",
        "process.stalled",
        &msg,
        None,
    );
}

pub fn set_traps_expected(n: usize) {
    get().traps_expected.store(n, Ordering::SeqCst);
}

pub fn shutting_down() -> bool {
    get().shutting_down.load(Ordering::SeqCst)
}

/// Soll die DB-Wartung aussetzen? (Uhr unplausibel oder großer Zeitsprung seit der
/// letzten Wartung; der Sprung wird dabei „verbraucht“, die nächste Wartung läuft wieder.)
pub fn maintenance_should_skip() -> Option<String> {
    let t = now();
    if t < CLOCK_MIN {
        return Some(format!("Systemuhr unplausibel ({t})"));
    }
    let j = get().pending_jump.swap(0, Ordering::SeqCst);
    if j >= CLOCK_JUMP_MAINT {
        return Some(format!("Zeitsprung von {j} s seit der letzten Wartung"));
    }
    None
}

// ---------------------------------------------------------------------------
// Supervisor
// ---------------------------------------------------------------------------

/// Startet einen Hintergrund-Task unter Aufsicht: endet er (Panic, Fehler oder
/// unerwartet), wird das protokolliert und der Task nach einer Pause (1 s … 60 s,
/// verdoppelt sich bei schnellen Wiederholungen) neu gestartet. Mit `stale_after`
/// wird der Task zusätzlich abgebrochen und neu gestartet, wenn er so lange keinen
/// [`beat`] unter seinem Namen gemeldet hat.
pub fn supervise<F, Fut>(name: &'static str, stale_after: Option<Duration>, make: F)
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
{
    get().tasks.lk().entry(name).or_default();
    tokio::spawn(async move {
        let mut backoff = Duration::from_secs(1);
        loop {
            let started = Instant::now();
            if stale_after.is_some() {
                beat(name);
            }
            let mut handle = tokio::spawn(make());
            let mut last_tick = Instant::now();
            let reason: String = loop {
                tokio::select! {
                    res = &mut handle => {
                        break match res {
                            Ok(Ok(())) => "beendet".to_string(),
                            Ok(Err(e)) => format!("Fehler: {e:#}"),
                            Err(e) if e.is_panic() => format!("Panic: {}", panic_text(e.into_panic())),
                            Err(e) => format!("abgebrochen: {e}"),
                        };
                    }
                    _ = tokio::time::sleep(SUPERVISOR_TICK), if stale_after.is_some() => {
                        let gap = last_tick.elapsed();
                        last_tick = Instant::now();
                        let Some(max) = stale_after else { continue };
                        let age = beat_age(name);
                        match judge(gap, age, max) {
                            Verdict::Alive => {}
                            Verdict::Paused => {
                                // Der Task konnte während der Pause genauso wenig laufen wie
                                // der Supervisor: Frist ab jetzt neu
                                note_stall(gap);
                                beat(name);
                            }
                            Verdict::Stale => {
                                handle.abort();
                                break format!("kein Lebenszeichen seit {} s – neu gestartet", age.unwrap_or_default().as_secs());
                            }
                        }
                    }
                }
            };
            if shutting_down() {
                return;
            }
            if started.elapsed() > Duration::from_secs(600) {
                backoff = Duration::from_secs(1);
            }
            {
                let mut t = get().tasks.lk();
                let ti = t.entry(name).or_default();
                ti.restarts += 1;
                ti.last_restart = Some(now());
                ti.last_reason = Some(clip(&reason, 300));
            }
            let msg = format!(
                "Hintergrund-Task „{name}“ {reason} – Neustart in {} s",
                backoff.as_secs()
            );
            tracing::error!("{msg}");
            crate::applog::app(
                crate::applog::Level::Error,
                "system",
                "task.restart",
                &msg,
                None,
            );
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(Duration::from_secs(60));
        }
    });
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "unbekannt".into()
    }
}

fn clip(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect()
}

/// Panics zusätzlich ins App-Log schreiben; der Prozess läuft weiter (Tokio fängt
/// Panics in Tasks ab, der Supervisor startet überwachte Tasks neu).
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = match (
            info.payload().downcast_ref::<&str>(),
            info.payload().downcast_ref::<String>(),
        ) {
            (Some(s), _) => s.to_string(),
            (_, Some(s)) => s.clone(),
            _ => "unbekannt".into(),
        };
        let loc = info
            .location()
            .map(|l| format!(" ({}:{})", l.file(), l.line()))
            .unwrap_or_default();
        let text = clip(&format!("Panic{loc}: {msg}"), 500);
        let h = get();
        h.panics.fetch_add(1, Ordering::SeqCst);
        *h.last_panic.lk() = Some((now(), text.clone()));
        crate::applog::app(
            crate::applog::Level::Error,
            "system",
            "app.panic",
            &text,
            None,
        );
        default(info);
    }));
}

// ---------------------------------------------------------------------------
// Prüfungen
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: &'static str,
    /// ok | warn | fail
    pub level: &'static str,
    /// Deutscher Text für Mails, Protokoll und ältere Oberflächen
    pub detail: String,
    /// Übersetzbare Bausteine (seit v1.92.0): die Oberfläche zeigt `hc.<code>` mit den
    /// Werten in der Sprache des Benutzers, mehrere Teile mit „; “ verbunden
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
}

/// Ein übersetzbarer Baustein eines Prüfergebnisses.
#[derive(Debug, Clone, Serialize)]
pub struct Part {
    pub code: &'static str,
    pub vars: serde_json::Value,
}

pub fn part(code: &'static str, vars: serde_json::Value) -> Part {
    Part { code, vars }
}

/// Fehlertext als Anhang „: …“ (leer, wenn keiner da ist)
fn err_suffix(e: Option<String>) -> String {
    e.map(|e| format!(": {e}")).unwrap_or_default()
}

fn check(
    name: &'static str,
    level: &'static str,
    code: &'static str,
    vars: serde_json::Value,
    detail: impl Into<String>,
) -> Check {
    Check {
        name,
        level,
        detail: detail.into(),
        parts: vec![part(code, vars)],
    }
}

/// Bewertet alle Prüfungen (schnell, ohne Netzwerk).
pub fn evaluate(state: &AppState) -> Vec<Check> {
    let h = get();
    let mut out = Vec::new();
    let up = now() - h.started;
    let none = || json!({});
    // Poller
    match beat_age("poller") {
        Some(a) if a.as_secs() <= 90 => out.push(check(
            "poller",
            "ok",
            "poller.ok",
            json!({"s": a.as_secs()}),
            format!("letzter Durchlauf vor {} s", a.as_secs()),
        )),
        Some(a) => out.push(check(
            "poller",
            "fail",
            "poller.stale",
            json!({"s": a.as_secs()}),
            format!("Geräteabfrage ohne Lebenszeichen seit {} s", a.as_secs()),
        )),
        None if up < 60 => out.push(check("poller", "ok", "starting", none(), "startet")),
        None => out.push(check(
            "poller",
            "fail",
            "poller.down",
            none(),
            "Geräteabfrage läuft nicht",
        )),
    }
    // Trap-Empfänger
    let expected = h.traps_expected.load(Ordering::SeqCst);
    if expected == 0 {
        out.push(check(
            "traps",
            "ok",
            "traps.off",
            none(),
            "abgeschaltet (SNMP_TRAP=off)",
        ));
    } else {
        let n = state.devices.trap_listeners.lk().len();
        let err = state.devices.trap_error.lk().clone();
        let e = err_suffix(err);
        if n >= expected {
            out.push(check(
                "traps",
                "ok",
                "traps.ok",
                json!({"n": n}),
                format!("{n} Empfänger aktiv"),
            ));
        } else if up < 60 {
            out.push(check("traps", "ok", "starting", none(), "startet"));
        } else if n == 0 {
            out.push(check(
                "traps",
                "fail",
                "traps.none",
                json!({"e": e}),
                format!("kein Trap-Empfänger aktiv{e}"),
            ));
        } else {
            out.push(check(
                "traps",
                "warn",
                "traps.partial",
                json!({"n": n, "expected": expected, "e": e}),
                format!("{n} von {expected} Empfängern aktiv{e}"),
            ));
        }
    }
    // Datenbanken
    if state.devices.inv.in_memory() {
        let err = state.devices.inv.error();
        out.push(check(
            "inventory_db",
            "fail",
            "inv.memory",
            json!({"e": err_suffix(err.clone())}),
            err.unwrap_or_else(|| "Inventar-Datenbank nur im Arbeitsspeicher".into()),
        ));
    } else {
        out.push(check(
            "inventory_db",
            "ok",
            "file",
            json!({"f": "inventory.db"}),
            "inventory.db",
        ));
    }
    if state.devices.db.is_in_memory() {
        out.push(check(
            "monitoring_db",
            "fail",
            "mon.memory",
            none(),
            "Monitoring-Datenbank nur im Arbeitsspeicher – Verlauf geht beim Neustart verloren",
        ));
    } else {
        out.push(check(
            "monitoring_db",
            "ok",
            "file",
            json!({"f": "monitoring.db"}),
            "monitoring.db",
        ));
    }
    // Speicherplatz
    match crate::monitoring::disk_space(&state.data_dir) {
        Some((free, total)) if total > 0 => {
            let pct = free as f64 * 100.0 / total as f64;
            let mb = free / 1_048_576;
            let pct_s = format!("{pct:.1}");
            let detail = format!("{mb} MB frei ({pct_s} %)");
            let level = if pct < 1.0 || mb < 100 {
                "fail"
            } else if pct < 5.0 || mb < 500 {
                "warn"
            } else {
                "ok"
            };
            out.push(check(
                "disk",
                level,
                "disk.free",
                json!({"mb": mb, "pct": pct_s}),
                detail,
            ));
        }
        _ => out.push(check("disk", "ok", "unknown", none(), "unbekannt")),
    }
    // Uhr
    let t = now();
    let c = h.clock.lk().clone();
    let src = c.source.clone().unwrap_or_default();
    if t < CLOCK_MIN {
        out.push(check(
            "clock",
            "fail",
            "clock.implausible",
            none(),
            "Systemuhr unplausibel (vor dem Mindestdatum) – NTP am Align Controller einschalten",
        ));
    } else if let Some(off) = c.offset_s.filter(|o| o.abs() > CLOCK_MAX_OFFSET) {
        out.push(check(
            "clock",
            "warn",
            "clock.off_warn",
            json!({"off": format!("{off:+.0}"), "src": src}),
            format!("Uhr weicht {off:+.0} s von {src} ab – NTP am Align Controller einschalten"),
        ));
    } else if let Some((_, j)) = c.last_jump.filter(|(at, _)| t - at < 3600) {
        out.push(check(
            "clock",
            "warn",
            "clock.jump",
            json!({"j": format!("{j:+}")}),
            format!("Zeitsprung von {j:+} s in der letzten Stunde"),
        ));
    } else if let Some(off) = c.offset_s {
        out.push(check(
            "clock",
            "ok",
            "clock.off_ok",
            json!({"off": format!("{off:+.1}"), "src": src}),
            format!("Abweichung {off:+.1} s ({src})"),
        ));
    } else if let Some(e) = c.error {
        out.push(check(
            "clock",
            "ok",
            "clock.unchecked_err",
            json!({"e": e}),
            format!("nicht geprüft: {e}"),
        ));
    } else {
        out.push(check(
            "clock",
            "ok",
            "clock.unchecked",
            none(),
            "nicht geprüft (CLOCK_NTP_SERVER oder HEARTBEAT_URL setzen)",
        ));
    }
    // Neustarts von Tasks
    let recent: Vec<String> = h
        .tasks
        .lk()
        .iter()
        .filter(|(_, ti)| ti.last_restart.map(|r| t - r < 900).unwrap_or(false))
        .map(|(n, ti)| format!("{n}: {}", ti.last_reason.clone().unwrap_or_default()))
        .collect();
    if recent.is_empty() {
        out.push(check(
            "tasks",
            "ok",
            "tasks.ok",
            none(),
            "alle Hintergrund-Tasks laufen",
        ));
    } else {
        let list = recent.join("; ");
        out.push(check(
            "tasks",
            "warn",
            "tasks.restarted",
            json!({"list": list}),
            format!("neu gestartet: {list}"),
        ));
    }
    // Benachrichtigungs-Warteschlange
    // ohne Warten auf die Datenbank (VACUUM/Wartung blockiert sonst /healthz und den Partner-Heartbeat)
    let (ob, used_bytes) = state.devices.db.quick_stats();
    match ob.oldest_pending {
        Some(oldest) if t - oldest > 900 => {
            let e = err_suffix(ob.last_error.clone());
            let min = (t - oldest) / 60;
            out.push(check(
                "notify",
                "warn",
                "notify.waiting",
                json!({"n": ob.pending, "min": min, "e": e}),
                format!(
                    "{} Benachrichtigung(en) warten seit {min} min{e}",
                    ob.pending
                ),
            ))
        }
        _ if ob.failed_24h > 0 => out.push(check(
            "notify",
            "warn",
            "notify.failed",
            json!({"n": ob.failed_24h}),
            format!(
                "{} Benachrichtigung(en) in 24 h endgültig gescheitert",
                ob.failed_24h
            ),
        )),
        _ => out.push(check(
            "notify",
            "ok",
            "notify.ok",
            json!({"sent": ob.sent_24h, "pending": ob.pending}),
            format!("{} zugestellt in 24 h, {} wartend", ob.sent_24h, ob.pending),
        )),
    }
    // Größengrenze der Monitoring-Datenbank
    let max_mb = state.devices.retention.max_mb;
    if max_mb > 0 {
        let used = used_bytes / 1_048_576;
        let level = if used * 100 >= max_mb * 95 {
            "warn"
        } else {
            "ok"
        };
        out.push(check(
            "db_size",
            level,
            "dbsize",
            json!({"used": used, "max": max_mb}),
            format!("{used} von {max_mb} MB belegt"),
        ));
    }
    // Eigene Zertifizierungsstelle: Ablauf (seit v1.50.0)
    let ssh_exp = crate::sshca::expiring_hosts(&state.data_dir);
    let ssh_part = || {
        part(
            "sshca.hosts_expiring",
            json!({"list": ssh_exp.join(", ")}),
        )
    };
    match crate::ca::health(&state.data_dir) {
        Some((level, detail, parts)) if ssh_exp.is_empty() => out.push(Check {
            name: "certs",
            level,
            detail,
            parts,
        }),
        Some((_, detail, mut parts)) => {
            parts.push(ssh_part());
            out.push(Check {
                name: "certs",
                level: "warn",
                detail: format!(
                    "{detail}; SSH-Host-Zertifikate laufen bald ab: {}",
                    ssh_exp.join(", ")
                ),
                parts,
            })
        }
        None if !ssh_exp.is_empty() => out.push(Check {
            name: "certs",
            level: "warn",
            detail: format!(
                "SSH-Host-Zertifikate laufen bald ab: {}",
                ssh_exp.join(", ")
            ),
            parts: vec![ssh_part()],
        }),
        None => {}
    }
    // Partner (Active-Active, seit v1.40.0)
    if let Some((level, detail, parts)) = crate::peer::health_check() {
        out.push(Check {
            name: "peer",
            level,
            detail,
            parts,
        });
    }
    // Heartbeat
    let hb = h.heartbeat.lk().clone();
    if hb.enabled {
        let stale = (hb.interval_s * 3) as i64;
        match (hb.last_ok, &hb.last_error) {
            (_, Some((at, e)))
                if hb.last_ok.map(|ok| ok < *at).unwrap_or(true)
                    && t - hb.last_ok.unwrap_or(h.started) > stale =>
            {
                out.push(check(
                    "heartbeat",
                    "warn",
                    "hb.fail",
                    json!({"e": e}),
                    format!("Heartbeat fehlgeschlagen: {e}"),
                ))
            }
            (Some(ok), _) => out.push(check(
                "heartbeat",
                "ok",
                "hb.ok",
                json!({"s": t - ok}),
                format!("letzter Heartbeat vor {} s", t - ok),
            )),
            _ => out.push(check(
                "heartbeat",
                "ok",
                "hb.none",
                none(),
                "noch kein Heartbeat",
            )),
        }
    }
    out
}

pub fn overall_pub(checks: &[Check]) -> &'static str {
    overall(checks)
}

fn overall(checks: &[Check]) -> &'static str {
    if checks.iter().any(|c| c.level == "fail") {
        "fail"
    } else if checks.iter().any(|c| c.level == "warn") {
        "warn"
    } else {
        "ok"
    }
}

/// `GET /healthz` (öffentlich, Docker-HEALTHCHECK): 200 bei ok/warn, 503 wenn eine
/// Prüfung fehlschlägt. Details nur für Aufrufe vom Container selbst (Loopback) oder
/// angemeldete Admins.
pub async fn healthz(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
) -> Response {
    let checks = evaluate(&state);
    let status = overall(&checks);
    let detail = peer.ip().is_loopback() || crate::api::require_admin_pub(&state, &headers).is_ok();
    let code = if status == "fail" {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::OK
    };
    (code, Json(body(&state, checks, detail))).into_response()
}

/// `GET /api/health` (nur Admins, Datenbank-Ansicht): immer 200 mit allen Details.
pub async fn api_health(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, crate::api::ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let checks = evaluate(&state);
    Ok(Json(body(&state, checks, true)))
}

fn body(state: &AppState, checks: Vec<Check>, detail: bool) -> serde_json::Value {
    let status = overall(&checks);
    if detail {
        let h = get();
        json!({
            "status": status,
            "version": env!("CARGO_PKG_VERSION"),
            "uptime_s": now() - h.started,
            "checks": checks,
            "tasks": *h.tasks.lk(),
            "panics": h.panics.load(Ordering::SeqCst),
            "last_panic": *h.last_panic.lk(),
            "last_stall": *h.last_stall.lk(),
            "clock": *h.clock.lk(),
            "heartbeat": *h.heartbeat.lk(),
            "inventory": state.devices.inv.stats(),
            "peer": crate::peer::status(),
        })
    } else {
        json!({
            "status": status,
            "checks": checks.iter().map(|c| json!({"name": c.name, "level": c.level})).collect::<Vec<_>>(),
        })
    }
}

// ---------------------------------------------------------------------------
// Selbstüberwachung (Takt, Selbst-Alarm, Zeitsprünge)
// ---------------------------------------------------------------------------

/// Startet die Selbstüberwachung, Uhrprüfung und den Heartbeat.
pub fn spawn(state: Arc<AppState>) {
    let st = state.clone();
    supervise("watchdog", None, move || {
        let st = st.clone();
        async move {
            watch_loop(st).await;
            Ok(())
        }
    });
    let st = state.clone();
    supervise("clock", None, move || {
        let st = st.clone();
        async move {
            clock_loop(st).await;
            Ok(())
        }
    });
    let cfg = HeartbeatCfg::from_env();
    {
        let mut hb = get().heartbeat.lk();
        hb.enabled = cfg.url.is_some();
        hb.interval_s = cfg.interval.as_secs();
        hb.daily_mail_hour = cfg.mail_hour;
    }
    if cfg.url.is_some() || cfg.mail_hour.is_some() {
        let st = state.clone();
        let cfg = Arc::new(cfg);
        supervise("heartbeat", None, move || {
            let st = st.clone();
            let cfg = cfg.clone();
            async move {
                heartbeat_loop(st, cfg).await;
                Ok(())
            }
        });
    }
}

async fn watch_loop(state: Arc<AppState>) {
    let mut last_wall = now();
    let mut last_mono = Instant::now();
    loop {
        tokio::time::sleep(WATCH_TICK).await;
        // Zeitsprung: Wanduhr gegen monotone Uhr
        let wall = now();
        let mono = last_mono.elapsed().as_secs() as i64;
        let jump = (wall - last_wall) - mono;
        last_wall = wall;
        last_mono = Instant::now();
        if jump.abs() >= CLOCK_JUMP {
            let h = get();
            h.clock.lk().last_jump = Some((wall, jump));
            h.pending_jump.fetch_max(jump.abs(), Ordering::SeqCst);
            let msg = format!("Zeitsprung der Systemuhr um {jump:+} s erkannt");
            tracing::warn!("{msg}");
            crate::applog::app(
                crate::applog::Level::Warn,
                "system",
                "clock.jump",
                &msg,
                None,
            );
        }
        let checks = evaluate(&state);
        self_alert(&state, &checks).await;
    }
}

/// Selbst-Alarm per Mail: Prüfung länger als ALERT_AFTER schlecht → Mail (Wiederholung
/// höchstens alle ALERT_REPEAT), wieder gut → Entwarnung (nur nach einer Mail).
async fn self_alert(state: &Arc<AppState>, checks: &[Check]) {
    let t = now();
    let mut mails: Vec<(String, String)> = Vec::new();
    {
        let mut mem = get().alerted.lk();
        for c in checks {
            if c.level == "ok" {
                if let Some(m) = mem.remove(c.name) {
                    let msg = format!("Selbstüberwachung: {} wieder in Ordnung", c.name);
                    crate::applog::app(
                        crate::applog::Level::Info,
                        "monitoring",
                        "health.ok",
                        &msg,
                        None,
                    );
                    if m.mailed {
                        mails.push((
                            format!("[AV Pilot] Entwarnung: {}", c.name),
                            format!("{msg}.\n\n{}\n", c.detail),
                        ));
                    }
                }
                continue;
            }
            let m = mem.entry(c.name).or_insert_with(|| {
                let msg = format!("Selbstüberwachung: {} – {}", c.name, c.detail);
                let lvl = if c.level == "fail" {
                    crate::applog::Level::Error
                } else {
                    crate::applog::Level::Warn
                };
                crate::applog::app(lvl, "monitoring", "health.problem", &msg, None);
                AlertMem {
                    since: t,
                    mailed: false,
                    last_mail: 0,
                }
            });
            if t - m.since >= ALERT_AFTER && (!m.mailed || t - m.last_mail >= ALERT_REPEAT) {
                m.mailed = true;
                m.last_mail = t;
                let word = if c.level == "fail" {
                    "Störung"
                } else {
                    "Warnung"
                };
                mails.push((
                    format!("[AV Pilot] {word}: {}", c.name),
                    format!("Die Selbstüberwachung von AV Pilot meldet: {}\n\nPrüfung: {}\nZustand: {}\nseit: {} (Unix-Zeit)\n", c.detail, c.name, c.level, m.since),
                ));
            }
        }
    }
    for (subject, body) in mails {
        send_mail(state, &subject, body).await;
    }
}

/// Meldung an die Alarm-Empfänger (sonst Trap-Empfänger) und die zusätzlichen Kanäle –
/// über die Warteschlange (notify.rs) mit Wiederholung. Liefert, ob etwas eingereiht wurde.
async fn send_mail(state: &Arc<AppState>, subject: &str, body: String) -> bool {
    let gs = state.devices.settings();
    let recipients = if gs.alerts.recipients.is_empty() {
        gs.mail.recipients.clone()
    } else {
        gs.alerts.recipients.clone()
    };
    let a = crate::notify::mail(state, "health", &recipients, subject, &body);
    let b = crate::notify::event(state, "health", subject, &body);
    a || b
}

// ---------------------------------------------------------------------------
// Uhrprüfung
// ---------------------------------------------------------------------------

/// Abweichung gegen einen NTP-Server (SNTP, RFC 4330): Referenz − eigene Zeit in Sekunden.
pub async fn sntp_offset(server: &str) -> anyhow::Result<f64> {
    // host, host:port, IPv4, IPv6 (auch ohne Klammern) und [IPv6]:port
    let target = if server.starts_with('[') {
        if server.contains("]:") {
            server.to_string()
        } else {
            format!("{server}:123")
        }
    } else if server.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{server}]:123")
    } else if server.contains(':') {
        server.to_string()
    } else {
        format!("{server}:123")
    };
    let addr = tokio::net::lookup_host(&target)
        .await?
        .next()
        .ok_or_else(|| anyhow::anyhow!("NTP-Server nicht auflösbar"))?;
    let bind: SocketAddr = if addr.is_ipv6() {
        "[::]:0".parse()?
    } else {
        "0.0.0.0:0".parse()?
    };
    let sock = tokio::net::UdpSocket::bind(bind).await?;
    let mut req = [0u8; 48];
    req[0] = 0x23; // LI 0, Version 4, Modus 3 (Client)
    let t0 = std::time::SystemTime::now();
    sock.send_to(&req, addr).await?;
    let mut buf = [0u8; 64];
    let (n, from) = tokio::time::timeout(Duration::from_secs(3), sock.recv_from(&mut buf))
        .await
        .map_err(|_| anyhow::anyhow!("NTP-Server antwortet nicht"))??;
    let t1 = std::time::SystemTime::now();
    if n < 48 || from.ip() != addr.ip() || buf[0] & 0x07 != 4 {
        anyhow::bail!("ungültige NTP-Antwort");
    }
    let secs = u32::from_be_bytes([buf[40], buf[41], buf[42], buf[43]]) as f64;
    let frac = u32::from_be_bytes([buf[44], buf[45], buf[46], buf[47]]) as f64 / 4_294_967_296.0;
    if secs == 0.0 {
        anyhow::bail!("NTP-Server nicht synchronisiert");
    }
    let server_unix = secs + frac - 2_208_988_800.0;
    let to_f = |t: std::time::SystemTime| {
        t.duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    };
    let mid = (to_f(t0) + to_f(t1)) / 2.0;
    Ok(server_unix - mid)
}

fn record_offset(offset: f64, source: String) {
    let mut c = get().clock.lk();
    let was_bad = c
        .offset_s
        .map(|o| o.abs() > CLOCK_MAX_OFFSET)
        .unwrap_or(false);
    c.offset_s = Some(offset);
    c.source = Some(source.clone());
    c.checked_at = Some(now());
    c.error = None;
    let bad = offset.abs() > CLOCK_MAX_OFFSET;
    if bad && !was_bad {
        let msg = format!("Systemuhr weicht {offset:+.0} s von {source} ab");
        tracing::warn!("{msg}");
        crate::applog::app(
            crate::applog::Level::Warn,
            "system",
            "clock.offset",
            &msg,
            None,
        );
    }
}

async fn clock_loop(_state: Arc<AppState>) {
    let server = crate::appcfg::var("CLOCK_NTP_SERVER")
        .unwrap_or_default()
        .trim()
        .to_string();
    if server.is_empty() {
        // ohne NTP-Server: Abweichung kommt ggf. aus dem Date-Header des Heartbeats
        std::future::pending::<()>().await;
    }
    tokio::time::sleep(Duration::from_secs(10)).await;
    loop {
        match sntp_offset(&server).await {
            Ok(off) => record_offset(off, format!("NTP {server}")),
            Err(e) => {
                let mut c = get().clock.lk();
                c.error = Some(clip(&format!("NTP {server}: {e:#}"), 200));
                c.checked_at = Some(now());
            }
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}

// ---------------------------------------------------------------------------
// Heartbeat nach außen
// ---------------------------------------------------------------------------

struct HeartbeatCfg {
    url: Option<String>,
    interval: Duration,
    mail_hour: Option<u32>,
}

impl HeartbeatCfg {
    fn from_env() -> Self {
        let url = crate::appcfg::var("HEARTBEAT_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s.starts_with("http://") || s.starts_with("https://"));
        let interval = crate::appcfg::var("HEARTBEAT_INTERVAL")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(60)
            .clamp(30, 3600);
        let mail_hour = crate::appcfg::var("HEARTBEAT_MAIL_HOUR")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|h| *h < 24);
        Self {
            url,
            interval: Duration::from_secs(interval),
            mail_hour,
        }
    }
}

/// URL ohne Pfad/Abfrage für Meldungen (Ping-URLs enthalten oft ein Geheimnis)
fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .and_then(|r| r.split(['/', '?']).next())
        .unwrap_or("")
        .to_string()
}

async fn heartbeat_loop(state: Arc<AppState>, cfg: Arc<HeartbeatCfg>) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(concat!("AV-Pilot/", env!("CARGO_PKG_VERSION")))
        .build();
    let client = match client {
        Ok(c) => c,
        Err(e) => {
            get().heartbeat.lk().last_error = Some((now(), clip(&format!("{e}"), 200)));
            std::future::pending::<()>().await;
            unreachable!()
        }
    };
    tokio::time::sleep(Duration::from_secs(20)).await;
    let mut last_mail_day: Option<i64> = None;
    loop {
        let checks = evaluate(&state);
        let status = overall(&checks);
        if let Some(url) = &cfg.url {
            if status == "fail" {
                // Ping auslassen: der externe Dienst meldet dann den Ausfall
                get().heartbeat.lk().last_skipped = Some(now());
            } else {
                match client.get(url).send().await {
                    Ok(resp) => {
                        // Date-Header als grobe Zeitreferenz, falls kein NTP-Server gesetzt ist
                        if crate::appcfg::var("CLOCK_NTP_SERVER")
                            .map(|s| s.trim().is_empty())
                            .unwrap_or(true)
                        {
                            if let Some(d) = resp
                                .headers()
                                .get("date")
                                .and_then(|v| v.to_str().ok())
                                .and_then(parse_http_date)
                            {
                                record_offset(
                                    (d - now()) as f64,
                                    format!("HTTP-Date {}", host_of(url)),
                                );
                            }
                        }
                        let mut hb = get().heartbeat.lk();
                        if resp.status().is_success() {
                            hb.last_ok = Some(now());
                        } else {
                            hb.last_error = Some((
                                now(),
                                format!("{} antwortet {}", host_of(url), resp.status()),
                            ));
                        }
                    }
                    Err(e) => {
                        // Ursachenkette ohne URL (Ping-URLs enthalten oft ein Geheimnis)
                        let e = e.without_url();
                        let mut text = e.to_string();
                        let mut src = std::error::Error::source(&e);
                        while let Some(c) = src {
                            text.push_str(&format!(": {c}"));
                            src = c.source();
                        }
                        let msg = clip(&format!("{}: {text}", host_of(url)), 200);
                        get().heartbeat.lk().last_error = Some((now(), msg));
                    }
                }
            }
        }
        // tägliche Statusmail (Stunde in UTC)
        if let Some(hour) = cfg.mail_hour {
            let t = now();
            let day = t / 86_400;
            if ((t % 86_400) / 3600) as u32 == hour && last_mail_day != Some(day) {
                last_mail_day = Some(day);
                let (subject, body) = daily_report(&state, &checks, status);
                if send_mail(&state, &subject, body).await {
                    get().heartbeat.lk().last_daily_mail = Some(t);
                }
            }
        }
        tokio::time::sleep(cfg.interval).await;
    }
}

fn daily_report(state: &AppState, checks: &[Check], status: &str) -> (String, String) {
    let h = get();
    let devices = state.devices.inv.stats().devices;
    let word = match status {
        "ok" => "läuft",
        "warn" => "läuft mit Warnungen",
        _ => "Störung",
    };
    let mut body = format!(
        "AV Pilot {} {word}.\n\nGeräte im Inventar: {devices}\nLaufzeit: {} h\nPanics seit dem Start: {}\n\nPrüfungen:\n",
        env!("CARGO_PKG_VERSION"),
        (now() - h.started) / 3600,
        h.panics.load(Ordering::SeqCst)
    );
    for c in checks {
        body.push_str(&format!("- {} [{}]: {}\n", c.name, c.level, c.detail));
    }
    (format!("[AV Pilot] Tagesstatus: {word}"), body)
}

/// RFC 7231 IMF-fixdate, z. B. "Sun, 06 Dec 2026 17:30:00 GMT" → Unix-Zeit
fn parse_http_date(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.split_whitespace().collect();
    if p.len() != 6 || p[5] != "GMT" {
        return None;
    }
    let day: i64 = p[1].parse().ok()?;
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|m| *m == p[2])? as i64
        + 1;
    let year: i64 = p[3].parse().ok()?;
    let hms: Vec<i64> = p[4]
        .split(':')
        .map(|x| x.parse().ok())
        .collect::<Option<Vec<_>>>()?;
    if hms.len() != 3 {
        return None;
    }
    // Tage seit 1970 (Algorithmus nach H. Hinnant)
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hms[0] * 3600 + hms[1] * 60 + hms[2])
}

// ---------------------------------------------------------------------------
// Herunterfahren
// ---------------------------------------------------------------------------

/// Wartet auf SIGTERM (docker stop, Update) oder SIGINT.
pub async fn wait_for_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = term.recv() => {}
                    _ = tokio::signal::ctrl_c() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Geordnetes Beenden: neue Neustarts unterbinden, Datenbanken sichern, App-Log leeren.
pub fn shutdown(state: &AppState) {
    get().shutting_down.store(true, Ordering::SeqCst);
    let msg = format!(
        "AV Pilot {} wird beendet (Signal)",
        env!("CARGO_PKG_VERSION")
    );
    tracing::info!("{msg}");
    crate::applog::app(crate::applog::Level::Info, "system", "app.stop", &msg, None);
    state.devices.inv.checkpoint();
    state.devices.db.checkpoint();
    crate::applog::flush(Duration::from_secs(3));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_date() {
        assert_eq!(parse_http_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(
            parse_http_date("Sun, 06 Dec 2026 17:30:00 GMT"),
            Some(1_796_578_200)
        );
        assert_eq!(
            parse_http_date("Tue, 29 Feb 2028 12:00:00 GMT"),
            Some(1_835_438_400)
        );
        assert_eq!(parse_http_date("kaputt"), None);
    }

    #[test]
    fn host_only() {
        assert_eq!(host_of("https://hc-ping.com/1234-geheim"), "hc-ping.com");
        assert_eq!(
            host_of("http://10.0.0.5:3001/api/push/abc?status=up"),
            "10.0.0.5:3001"
        );
    }

    #[tokio::test]
    async fn supervisor_restarts_after_panic() {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        supervise("test-panic", None, || async {
            let n = RUNS.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                panic!("Test-Panic im Task");
            }
            std::future::pending::<()>().await;
            Ok(())
        });
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert!(RUNS.load(Ordering::SeqCst) >= 2);
        let ti = get().tasks.lk().get("test-panic").cloned().unwrap();
        assert!(ti.restarts >= 1);
        assert!(ti.last_reason.unwrap().contains("Test-Panic"));
    }

    #[test]
    fn pause_of_whole_process_is_no_hang() {
        let max = Duration::from_secs(300);
        let tick = SUPERVISOR_TICK;
        // Fall aus dem Betrieb: Rechner/VM 8226 s angehalten, danach kommt der Prüftakt
        // mit derselben Verspätung wie der Herzschlag – kein Neustart
        assert_eq!(
            judge(
                Duration::from_secs(8226),
                Some(Duration::from_secs(8226)),
                max
            ),
            Verdict::Paused
        );
        assert_eq!(
            judge(Duration::from_secs(31), Some(Duration::from_secs(400)), max),
            Verdict::Paused
        );
        // echter Hänger: Supervisor läuft im Takt, Task meldet sich nicht
        assert_eq!(
            judge(tick, Some(Duration::from_secs(301)), max),
            Verdict::Stale
        );
        // normal
        assert_eq!(
            judge(tick, Some(Duration::from_secs(4)), max),
            Verdict::Alive
        );
        assert_eq!(judge(tick, None, max), Verdict::Alive);
    }

    #[test]
    fn stall_is_noted_once() {
        *get().last_stall.lk() = None;
        note_stall(Duration::from_secs(8226));
        let first = get().last_stall.lk().unwrap();
        assert_eq!(first.1, 8226);
        // zweiter Task bemerkt dieselbe Pause: kein zweiter Eintrag
        note_stall(Duration::from_secs(8227));
        assert_eq!(get().last_stall.lk().unwrap(), first);
    }

    #[tokio::test]
    async fn supervisor_does_not_restart_after_process_pause() {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        // Der Task steckt gerade in einem längeren await (z. B. Zustellung), als die
        // Pause beginnt; nach der Pause prüft der Supervisor, bevor der Task wieder dran ist.
        supervise("test-pause", Some(Duration::from_secs(33)), || async {
            RUNS.fetch_add(1, Ordering::SeqCst);
            loop {
                beat("test-pause");
                tokio::time::sleep(Duration::from_secs(120)).await;
            }
        });
        tokio::time::sleep(Duration::from_millis(300)).await;
        // ganze Laufzeit anhalten (wie Ruhezustand): der einzige Thread der Test-Runtime blockiert,
        // weder Task noch Supervisor kommen dran
        std::thread::sleep(Duration::from_secs(36));
        tokio::time::sleep(Duration::from_secs(6)).await;
        assert_eq!(
            RUNS.load(Ordering::SeqCst),
            1,
            "Task nach Pause neu gestartet"
        );
        assert_eq!(
            get().tasks.lk().get("test-pause").map(|t| t.restarts),
            Some(0)
        );
    }

    #[tokio::test]
    async fn supervisor_restarts_stale_task() {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        supervise("test-stale", Some(Duration::from_millis(100)), || async {
            RUNS.fetch_add(1, Ordering::SeqCst);
            // meldet nie einen Herzschlag
            std::future::pending::<()>().await;
            Ok(())
        });
        tokio::time::sleep(Duration::from_millis(6500)).await;
        assert!(RUNS.load(Ordering::SeqCst) >= 2);
    }
}
