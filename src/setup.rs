//! Einrichtungsassistent für Admins (seit v1.82).
//!
//! Nach der ersten Anmeldung (und dem Pflicht-Passwortwechsel) führt die Oberfläche
//! Admins durch die Rahmenbedingungen des Betriebs und die wichtigsten ersten
//! Einstellungen. Dieses Modul liefert dafür
//!
//! - **Rahmenbedingungen** (`facts`): Betrieb als App hinter dem Align Controller,
//!   Netzwerkmodus, Gerätelimit, freier Speicher, Sitzungsdauer, Trap-Port, …
//! - **Prüfungen je Schritt** (`steps`): erkennt aus dem tatsächlichen Zustand, ob ein
//!   Schritt erledigt ist (zweiter Admin, externe Sicherung, E-Mail-Server, Geräte,
//!   Überwachung, Traps). Schritte ohne erkennbaren Zustand hakt der Admin selbst ab.
//! - **Fortschritt** in `DATA_DIR/setup-wizard.json`: von Hand abgehakte Schritte, ob
//!   der Assistent nicht mehr von selbst erscheinen soll, wann eine Sicherung
//!   heruntergeladen oder auf ein Archivziel kopiert wurde.
//!
//! Nur Mitglieder einer Admin-Gruppe (nicht bei offenem Zugang ohne Benutzer).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::state::AppState;
use crate::sync::LockExt;

const FILE: &str = "setup-wizard.json";

/// Schritte in der Reihenfolge des Assistenten.
pub const STEPS: &[&str] = &[
    "welcome",
    "admins",
    "backup",
    "mail",
    "network",
    "ports",
    "devices",
    "monitoring",
    "traps",
    "extras",
];

/// Schritte, die der Admin selbst abhaken kann (die übrigen erkennt die App).
const MANUAL: &[&str] = &["welcome", "network", "ports", "extras"];

/// Obergrenze für `seen_by` (älteste Einträge fallen heraus).
const MAX_SEEN: usize = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Progress {
    /// Assistent nicht mehr automatisch nach der Anmeldung zeigen
    pub dismissed: bool,
    /// von Hand abgehakte Schritte
    pub done: Vec<String>,
    /// zuletzt eine Komplett-Sicherung heruntergeladen oder auf ein Archivziel kopiert
    pub backup_exported_at: Option<i64>,
    /// Assistent abgeschlossen (Schritt „Fertig“) – Zeitpunkt und Admin
    pub finished_at: Option<i64>,
    pub finished_by: Option<String>,
    /// Port-Anpassungen gesehen und an den Geräten eingestellt: Kennung der
    /// Anpassungen zu diesem Zeitpunkt (neue Anpassung = Schritt wieder offen)
    pub ports_ack: Option<String>,
    /// Admins, denen der Assistent schon einmal von selbst gezeigt wurde (am Konto,
    /// nicht im Browser gespeichert: ein neuer Browser öffnet ihn nicht erneut)
    pub seen_by: Vec<String>,
    pub updated_at: i64,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn path(dd: &Path) -> PathBuf {
    dd.join(FILE)
}

/// Fortschritt lesen (fehlt oder unbrauchbar = Anfangszustand; der Assistent ist
/// nur eine Hilfe, ein Lesefehler darf nichts blockieren).
pub fn load(dd: &Path) -> Progress {
    match crate::fsutil::load_json(&path(dd), |t| {
        serde_json::from_str::<Progress>(t).map_err(|e| e.to_string())
    }) {
        Ok(crate::fsutil::Loaded::Ok(p)) => p,
        _ => Progress::default(),
    }
}

fn save(dd: &Path, p: &Progress) -> std::io::Result<()> {
    let s = serde_json::to_vec_pretty(p).map_err(std::io::Error::other)?;
    crate::fsutil::atomic_write(&path(dd), &s)
}

/// Eine Sicherung hat den Controller verlassen (Download oder Kopie auf ein
/// Archivziel): für den Schritt „Sicherung“ vermerken.
pub fn note_backup_exported(dd: &Path) {
    let mut p = load(dd);
    p.backup_exported_at = Some(now());
    p.updated_at = now();
    if let Err(e) = save(dd, &p) {
        tracing::warn!("Einrichtungsassistent: Fortschritt nicht speicherbar: {e}");
    }
}

/// Änderung aus der Oberfläche anwenden (prüft Schritt-Namen).
pub fn apply(p: &mut Progress, body: &UpdateBody, user: &str) -> Result<(), String> {
    if let Some(d) = body.dismissed {
        p.dismissed = d;
    }
    if body.seen == Some(true) && !p.seen_by.iter().any(|u| u == user) {
        if p.seen_by.len() >= MAX_SEEN {
            p.seen_by.remove(0);
        }
        p.seen_by.push(user.to_string());
    }
    for (step, on) in &body.done {
        if !MANUAL.contains(&step.as_str()) {
            return Err(format!(
                "Schritt „{step}“ kann nicht von Hand abgehakt werden"
            ));
        }
        p.done.retain(|s| s != step);
        if *on {
            p.done.push(step.clone());
        }
        if step == "ports" {
            // gilt nur für die Anpassungen, die der Admin gerade gesehen hat
            p.ports_ack = on.then(|| crate::ports::fingerprint(&crate::ports::snapshot()));
        }
    }
    if body.finished == Some(true) {
        p.finished_at = Some(now());
        p.finished_by = Some(user.to_string());
        p.dismissed = true;
    }
    if body.reset == Some(true) {
        let exported = p.backup_exported_at;
        *p = Progress {
            backup_exported_at: exported,
            ..Progress::default()
        };
    }
    p.updated_at = now();
    Ok(())
}

// ---------------------------------------------------------------------------
// Zustand erkennen
// ---------------------------------------------------------------------------

/// Kennzahlen, aus denen sich der Status der Schritte ergibt (getrennt von der
/// Ermittlung, damit die Bewertung ohne laufende App testbar ist).
#[derive(Debug, Clone, Default, Serialize)]
pub struct Facts {
    pub version: String,
    pub apphub: bool,
    pub base_path: String,
    pub network_mode: String,
    pub tls_mode: String,
    pub device_limit: usize,
    pub devices: usize,
    pub monitored: usize,
    pub poll_default: u32,
    pub alerts_enabled: bool,
    pub admins: usize,
    pub admins_totp: usize,
    pub own_totp: bool,
    pub users: usize,
    pub ldap: bool,
    pub oidc: bool,
    pub manual_backups: usize,
    pub last_manual_backup: Option<i64>,
    pub backup_exported_at: Option<i64>,
    pub auto_backup: bool,
    pub smtp_host: bool,
    pub smtp_from: bool,
    pub mail_recipients: usize,
    pub alert_mail: bool,
    pub mail_sent_total: u64,
    pub mail_last_error: Option<String>,
    pub trap_enabled: bool,
    pub trap_port: u16,
    pub traps_received: usize,
    pub free_bytes: Option<u64>,
    pub data_bytes: u64,
    pub session_idle_hours: String,
    pub session_max_days: String,
    pub ntp: bool,
    pub heartbeat: bool,
    pub web_allow: bool,
    pub archive_targets: usize,
    pub peer: bool,
    /// Ports der Dienste: eingestellt, tatsächlich, Grund einer Anpassung
    pub ports: Vec<crate::ports::Entry>,
    /// automatische Portwahl an (PORT_AUTO)
    pub ports_auto: bool,
    /// Kennung der aktuellen Anpassungen (leer = keine)
    pub ports_fp: String,
}

/// Status eines Schritts: `ok` erledigt, `partial` begonnen, `open` offen,
/// `info` nur Hinweise (kein Haken nötig).
pub fn evaluate(f: &Facts, p: &Progress) -> Vec<serde_json::Value> {
    let manual = |id: &str| p.done.iter().any(|s| s == id);
    let mut out = Vec::new();
    for &id in STEPS {
        let status = match id {
            // Ports: ohne Anpassung erledigt; sonst, bis der Admin die aktuellen
            // Anpassungen bestätigt hat (an den Geräten eingestellt)
            "ports" => {
                if f.ports_fp.is_empty() || p.ports_ack.as_deref() == Some(f.ports_fp.as_str()) {
                    "ok"
                } else {
                    "open"
                }
            }
            "welcome" | "network" | "extras" => {
                if manual(id) {
                    "ok"
                } else {
                    "open"
                }
            }
            // Zweiter Zugang: mindestens zwei aktive Admins oder Anmeldung über
            // Verzeichnisdienst/SSO (dort verwaltet die IT die Admin-Konten)
            "admins" => {
                if f.admins >= 2 || f.ldap || f.oidc {
                    if f.own_totp || f.ldap || f.oidc {
                        "ok"
                    } else {
                        "partial"
                    }
                } else {
                    "open"
                }
            }
            "backup" => {
                if f.backup_exported_at.is_some() {
                    "ok"
                } else if f.manual_backups > 0 {
                    "partial"
                } else {
                    "open"
                }
            }
            "mail" => {
                let smtp = f.smtp_host && f.smtp_from;
                if smtp && f.mail_recipients > 0 && f.alert_mail {
                    "ok"
                } else if smtp || f.mail_recipients > 0 {
                    "partial"
                } else {
                    "open"
                }
            }
            "devices" => {
                if f.devices > 0 {
                    "ok"
                } else {
                    "open"
                }
            }
            "monitoring" => {
                if f.monitored > 0 && f.alerts_enabled {
                    "ok"
                } else if f.devices > 0 {
                    "partial"
                } else {
                    "open"
                }
            }
            "traps" => {
                if !f.trap_enabled {
                    "info"
                } else if f.traps_received > 0 {
                    "ok"
                } else {
                    "open"
                }
            }
            _ => "info",
        };
        out.push(json!({ "id": id, "status": status, "manual": MANUAL.contains(&id) }));
    }
    out
}

fn env_on(key: &str, default_on: bool) -> bool {
    match crate::appcfg::var(key) {
        Ok(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "off" | "0" | "false" | "no"
        ),
        Err(_) => default_on,
    }
}

fn env_set(key: &str) -> bool {
    crate::appcfg::var(key)
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

fn env_or(key: &str, default: &str) -> String {
    crate::appcfg::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Kennzahlen der laufenden App erheben (blockierend: liest Dateien und SQLite).
pub fn collect(state: &AppState, user: &str, p: &Progress) -> Facts {
    let dd = &state.data_dir;
    let devices = state.devices.all();
    let settings = state.devices.settings();
    let (admins, admins_totp, users) = state.auth.admin_counts();
    let backups = crate::backup::list(dd);
    let manual: Vec<_> = backups.iter().filter(|b| b.kind == "manual").collect();
    let alert_recipients = if !settings.alerts.recipients.is_empty() {
        settings.alerts.recipients.len()
    } else if settings.mail.enabled {
        settings.mail.recipients.len()
    } else {
        0
    };
    let status = state.devices.mail.lk().status();
    let ports = crate::ports::snapshot();
    Facts {
        version: crate::backup::version().to_string(),
        apphub: crate::apphub::apphub(),
        base_path: crate::apphub::base_path(),
        network_mode: crate::apphub::network_mode().to_string(),
        tls_mode: env_or("TLS_MODE", "https"),
        device_limit: crate::devices::MAX_DEVICES,
        monitored: devices
            .iter()
            .filter(|d| crate::devices::is_monitored(d))
            .count(),
        devices: devices.len(),
        poll_default: settings.alerts.poll_default,
        alerts_enabled: settings.alerts.enabled,
        admins,
        admins_totp,
        own_totp: state.auth.totp_enabled_for(user),
        users,
        ldap: state
            .auth
            .get_ldap_config()
            .map(|c| c.enabled)
            .unwrap_or(false),
        oidc: state
            .auth
            .get_oidc_config()
            .map(|c| c.enabled)
            .unwrap_or(false),
        manual_backups: manual.len(),
        last_manual_backup: manual.iter().map(|b| b.created_at).max(),
        backup_exported_at: p.backup_exported_at,
        auto_backup: crate::backup::auto_enabled(),
        smtp_host: !settings.mail.host.trim().is_empty(),
        smtp_from: !settings.mail.from.trim().is_empty(),
        mail_recipients: alert_recipients,
        alert_mail: settings.alerts.mail || settings.mail.enabled,
        mail_sent_total: status.sent_total,
        mail_last_error: status.last_error,
        trap_enabled: env_on("SNMP_TRAP", true),
        trap_port: crate::ports::get(crate::ports::Svc::Trap),
        traps_received: state.devices.db.list_traps(None, 1).len(),
        free_bytes: crate::backup::free_space(dd),
        data_bytes: crate::backup::estimate(
            dd,
            &crate::backup::Includes {
                history: true,
                firmware: true,
                logs: true,
                manuals: true,
            },
        ),
        session_idle_hours: env_or("SESSION_IDLE_HOURS", "8"),
        session_max_days: env_or("SESSION_MAX_DAYS", "7"),
        ntp: env_set("CLOCK_NTP_SERVER"),
        heartbeat: env_set("HEARTBEAT_URL"),
        web_allow: env_set("WEB_ALLOW"),
        archive_targets: crate::applog::targets_from_env()
            .iter()
            .filter(|p| p.is_dir())
            .count(),
        peer: env_set("PEER_URL"),
        ports_fp: crate::ports::fingerprint(&ports),
        ports_auto: ports.auto,
        ports: ports.entries,
    }
}

// ---------------------------------------------------------------------------
// HTTP-API
// ---------------------------------------------------------------------------

fn require_admin_member(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<String, ApiError> {
    if state.auth.open_access() {
        return Err(ApiError::forbidden("not_authorized"));
    }
    crate::api::require_admin_pub(state, headers)
}

fn view(state: &AppState, user: &str) -> serde_json::Value {
    let p = load(&state.data_dir);
    let f = collect(state, user, &p);
    let steps = evaluate(&f, &p);
    let open = steps
        .iter()
        .filter(|s| matches!(s["status"].as_str(), Some("open") | Some("partial")))
        .count();
    json!({ "progress": p, "facts": f, "steps": steps, "open": open })
}

/// GET /api/setup – Rahmenbedingungen, Status je Schritt, Fortschritt (Admins).
pub async fn api_get(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = require_admin_member(&state, &headers)?;
    let st = state.clone();
    let v = tokio::task::spawn_blocking(move || view(&st, &user))
        .await
        .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(v))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct UpdateBody {
    /// nicht mehr automatisch zeigen (true) bzw. wieder zeigen (false)
    pub dismissed: Option<bool>,
    /// Schritt → von Hand abgehakt
    pub done: std::collections::BTreeMap<String, bool>,
    /// Assistent abgeschlossen
    pub finished: Option<bool>,
    /// Fortschritt zurücksetzen (Assistent erscheint wieder)
    pub reset: Option<bool>,
    /// der Assistent wurde dem angemeldeten Admin von selbst gezeigt
    pub seen: Option<bool>,
}

/// PUT /api/setup – Fortschritt ändern (Admins).
pub async fn api_put(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(body): Json<UpdateBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = require_admin_member(&state, &headers)?;
    if body.done.len() > STEPS.len() {
        return Err(ApiError::bad_request("zu viele Schritte"));
    }
    let st = state.clone();
    let u = user.clone();
    let audit = body.finished == Some(true) || body.reset == Some(true) || body.dismissed.is_some();
    let detail = if body.finished == Some(true) {
        "abgeschlossen"
    } else if body.reset == Some(true) {
        "zurückgesetzt"
    } else if body.dismissed == Some(true) {
        "nicht mehr automatisch zeigen"
    } else {
        "wieder automatisch zeigen"
    };
    let v = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let mut p = load(&st.data_dir);
        apply(&mut p, &body, &u)?;
        save(&st.data_dir, &p).map_err(|e| e.to_string())?;
        Ok(view(&st, &u))
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(ApiError::bad_request)?;
    if audit {
        crate::api::audit_pub(&state, &headers, "setup.wizard", detail);
    }
    Ok(Json(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step<'a>(v: &'a [serde_json::Value], id: &str) -> &'a str {
        v.iter()
            .find(|s| s["id"] == id)
            .and_then(|s| s["status"].as_str())
            .unwrap()
    }

    #[test]
    fn fresh_install_everything_open() {
        let f = Facts {
            admins: 1,
            trap_enabled: true,
            ..Default::default()
        };
        let s = evaluate(&f, &Progress::default());
        assert_eq!(s.len(), STEPS.len());
        for id in [
            "welcome",
            "admins",
            "backup",
            "mail",
            "devices",
            "monitoring",
            "traps",
        ] {
            assert_eq!(step(&s, id), "open", "{id}");
        }
    }

    #[test]
    fn detected_states() {
        let mut f = Facts {
            admins: 2,
            own_totp: false,
            manual_backups: 1,
            smtp_host: true,
            smtp_from: true,
            devices: 3,
            trap_enabled: true,
            ..Default::default()
        };
        let p = Progress::default();
        let s = evaluate(&f, &p);
        assert_eq!(step(&s, "admins"), "partial", "zweiter Admin ohne 2FA");
        assert_eq!(
            step(&s, "backup"),
            "partial",
            "Sicherung nur auf dem Controller"
        );
        assert_eq!(step(&s, "mail"), "partial", "SMTP ohne Empfänger");
        assert_eq!(step(&s, "devices"), "ok");
        assert_eq!(step(&s, "monitoring"), "partial");
        f.own_totp = true;
        f.backup_exported_at = Some(1);
        f.mail_recipients = 2;
        f.alert_mail = true;
        f.monitored = 1;
        f.alerts_enabled = true;
        f.traps_received = 1;
        let s = evaluate(&f, &p);
        for id in ["admins", "backup", "mail", "monitoring", "traps"] {
            assert_eq!(step(&s, id), "ok", "{id}");
        }
        // LDAP/SSO zählt als zweiter Zugang
        let s = evaluate(
            &Facts {
                admins: 1,
                ldap: true,
                ..Default::default()
            },
            &p,
        );
        assert_eq!(step(&s, "admins"), "ok");
        // Trap-Empfänger aus: nur Hinweis
        let s = evaluate(&Facts::default(), &p);
        assert_eq!(step(&s, "traps"), "info");
    }

    #[test]
    fn ports_step_needs_ack_of_current_changes() {
        // keine Anpassung: erledigt
        let mut f = Facts::default();
        assert_eq!(step(&evaluate(&f, &Progress::default()), "ports"), "ok");
        // Anpassung: offen, bis genau diese Anpassung bestätigt ist
        f.ports_fp = "tftp:1069:6969".into();
        let mut p = Progress::default();
        assert_eq!(step(&evaluate(&f, &p), "ports"), "open");
        p.ports_ack = Some("tftp:1069:6969".into());
        assert_eq!(step(&evaluate(&f, &p), "ports"), "ok");
        // neue Anpassung → wieder offen
        f.ports_fp = "tftp:1069:1070".into();
        assert_eq!(step(&evaluate(&f, &p), "ports"), "open");
    }

    #[test]
    fn manual_steps_and_flags() {
        let mut p = Progress::default();
        let mut b = UpdateBody::default();
        b.done.insert("network".into(), true);
        b.dismissed = Some(true);
        apply(&mut p, &b, "admin").unwrap();
        assert!(p.dismissed);
        assert_eq!(p.done, vec!["network".to_string()]);
        let s = evaluate(&Facts::default(), &p);
        assert_eq!(step(&s, "network"), "ok");
        // erkannte Schritte lassen sich nicht von Hand abhaken
        let mut b = UpdateBody::default();
        b.done.insert("mail".into(), true);
        assert!(apply(&mut p, &b, "admin").is_err());
        let mut b = UpdateBody::default();
        b.done.insert("network".into(), false);
        apply(&mut p, &b, "admin").unwrap();
        assert!(p.done.is_empty());
        // Abschluss merkt Zeit und Admin, Zurücksetzen behält die Export-Zeit
        p.backup_exported_at = Some(42);
        apply(
            &mut p,
            &UpdateBody {
                finished: Some(true),
                ..Default::default()
            },
            "anna",
        )
        .unwrap();
        assert_eq!(p.finished_by.as_deref(), Some("anna"));
        assert!(p.dismissed);
        apply(
            &mut p,
            &UpdateBody {
                reset: Some(true),
                ..Default::default()
            },
            "anna",
        )
        .unwrap();
        assert!(!p.dismissed);
        assert!(p.finished_at.is_none());
        assert_eq!(p.backup_exported_at, Some(42));
    }

    #[test]
    fn seen_is_stored_per_account() {
        let mut p = Progress::default();
        let seen = UpdateBody {
            seen: Some(true),
            ..Default::default()
        };
        apply(&mut p, &seen, "anna").unwrap();
        apply(&mut p, &seen, "anna").unwrap();
        apply(&mut p, &seen, "ben").unwrap();
        assert_eq!(p.seen_by, vec!["anna".to_string(), "ben".to_string()]);
        // Zurücksetzen: Assistent erscheint allen wieder von selbst
        let reset = UpdateBody {
            reset: Some(true),
            ..Default::default()
        };
        apply(&mut p, &reset, "anna").unwrap();
        assert!(p.seen_by.is_empty());
        // alte Datei ohne Feld lädt weiter
        let old: Progress = serde_json::from_str(r#"{"dismissed":false,"done":[]}"#).unwrap();
        assert!(old.seen_by.is_empty());
    }

    #[test]
    fn progress_file_roundtrip_and_export_note() {
        let dir = std::env::temp_dir().join(format!("avp-setup-{}-{}", std::process::id(), now()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load(&dir), Progress::default());
        note_backup_exported(&dir);
        let p = load(&dir);
        assert!(p.backup_exported_at.is_some());
        // kaputte Datei blockiert nichts
        std::fs::write(path(&dir), b"{kaputt").unwrap();
        let _ = load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
