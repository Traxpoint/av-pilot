//! Zuverlässige Benachrichtigungen (seit v1.39.0).
//!
//! Alle Alarm-, Trap- und Selbstüberwachungs-Meldungen laufen über eine persistente
//! Warteschlange (Tabelle `outbox` in `monitoring.db`) statt direkt verschickt zu werden:
//! - **Wiederholung:** Scheitert die Zustellung (Mailserver oder Netz weg), wird es mit
//!   wachsendem Abstand (30 s … 1 h) erneut versucht, bis `retry_hours` (Standard 24 h)
//!   vergangen sind. Die Warteschlange übersteht Neustarts. Verspätete Meldungen tragen
//!   einen Hinweis mit dem ursprünglichen Zeitpunkt.
//! - **Zweiter Kanal:** zusätzlich zur Mail optional ein **Webhook** (JSON mit `text`
//!   für Slack/Mattermost/Teams-Workflows/Rocket.Chat, reiner Text für ntfy/Gotify) und/oder
//!   **Syslog** (UDP/TCP, RFC 5424). Jeder Kanal hat seine eigenen Einträge, ein
//!   ausgefallener Mailserver hält den Webhook nicht auf.
//!
//! Die Webhook-URL gilt als Geheimnis (enthält oft ein Token) und liegt nur
//! verschlüsselt im Tresor (`_webhook`); die API liefert nur `has_webhook_url`.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::monitoring::OutboxItem;
use crate::state::AppState;

pub const WEBHOOK_SECRET_ID: &str = "_webhook";
/// Abstände der Wiederholungen (Sekunden), danach stündlich
const BACKOFF: [i64; 7] = [30, 60, 120, 300, 600, 900, 1800];
const MAX_BACKOFF: i64 = 3600;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn clip(s: &str, n: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(n)
        .collect()
}

/// Einstellungen der zusätzlichen Kanäle (in GlobalSettings.notify)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NotifySettings {
    pub webhook_enabled: bool,
    /// json | text
    pub webhook_format: String,
    pub syslog_enabled: bool,
    /// Host:Port
    pub syslog_target: String,
    /// udp | tcp
    pub syslog_proto: String,
    /// welche Meldungen über die zusätzlichen Kanäle gehen
    pub alerts: bool,
    pub traps: bool,
    pub health: bool,
    /// so lange wird eine Meldung wiederholt (Stunden, 1–168)
    pub retry_hours: u32,
}

impl Default for NotifySettings {
    fn default() -> Self {
        Self {
            webhook_enabled: false,
            webhook_format: "json".into(),
            syslog_enabled: false,
            syslog_target: String::new(),
            syslog_proto: "udp".into(),
            alerts: true,
            traps: false,
            health: true,
            retry_hours: 24,
        }
    }
}

impl NotifySettings {
    fn wants(&self, source: &str) -> bool {
        match source {
            "alert" => self.alerts,
            "trap" => self.traps,
            "health" => self.health,
            "test" => true,
            _ => false,
        }
    }
}

/// Gehen Meldungen dieser Quelle über einen zusätzlichen Kanal?
pub fn channels_wanted(state: &AppState, source: &str) -> bool {
    let n = state.devices.settings().notify;
    (n.webhook_enabled || n.syslog_enabled) && n.wants(source)
}

fn enqueue(state: &AppState, item: OutboxItem) {
    if let Err(e) = state.devices.db.outbox_add(&item, now()) {
        tracing::error!("Benachrichtigung konnte nicht eingereiht werden: {e}");
    }
}

/// Mail an `recipients` einreihen (nur wenn ein SMTP-Server eingerichtet ist).
pub fn mail(
    state: &AppState,
    source: &str,
    recipients: &[String],
    subject: &str,
    body: &str,
) -> bool {
    let cfg = state.devices.settings().mail;
    if cfg.host.is_empty() || cfg.from.is_empty() || recipients.is_empty() {
        return false;
    }
    enqueue(
        state,
        OutboxItem {
            channel: "mail".into(),
            source: source.into(),
            subject: subject.into(),
            body: body.into(),
            target: serde_json::to_string(recipients).unwrap_or_default(),
            ..Default::default()
        },
    );
    true
}

/// Meldung für die zusätzlichen Kanäle (Webhook, Syslog) einreihen.
pub fn event(state: &AppState, source: &str, subject: &str, body: &str) -> bool {
    let n = state.devices.settings().notify;
    if !n.wants(source) {
        return false;
    }
    let mut any = false;
    for (on, ch) in [
        (n.webhook_enabled, "webhook"),
        (n.syslog_enabled && !n.syslog_target.is_empty(), "syslog"),
    ] {
        if on {
            enqueue(
                state,
                OutboxItem {
                    channel: ch.into(),
                    source: source.into(),
                    subject: subject.into(),
                    body: body.into(),
                    ..Default::default()
                },
            );
            any = true;
        }
    }
    any
}

// ---------------------------------------------------------------------------
// Zustellung
// ---------------------------------------------------------------------------

/// Startet den Zusteller (unter dem Supervisor).
pub fn spawn(state: Arc<AppState>) {
    crate::health::supervise("notify", Some(Duration::from_secs(300)), move || {
        let state = state.clone();
        async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent(concat!("AV-Pilot/", env!("CARGO_PKG_VERSION")))
                .build()?;
            loop {
                crate::health::beat("notify");
                let st = state.clone();
                let due = tokio::task::spawn_blocking(move || st.devices.db.outbox_due(now(), 20))
                    .await??;
                // Kanäle parallel, innerhalb eines Kanals der Reihe nach: ein nicht
                // erreichbarer Mailserver hält Webhook und Syslog nicht mehr auf
                let mut by_channel: Vec<(String, Vec<OutboxItem>)> = Vec::new();
                for item in due {
                    match by_channel.iter_mut().find(|(c, _)| *c == item.channel) {
                        Some((_, v)) => v.push(item),
                        None => by_channel.push((item.channel.clone(), vec![item])),
                    }
                }
                let runs = by_channel.into_iter().map(|(_, items)| {
                    let (state, client) = (&state, &client);
                    async move {
                        for item in items {
                            let ok = deliver(state, client, item).await;
                            crate::health::beat("notify");
                            // Kanal gestört: Rest erst in der nächsten Runde (Wartezeit je Eintrag bleibt)
                            if !ok {
                                break;
                            }
                        }
                    }
                });
                futures_util::future::join_all(runs).await;
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    });
}

/// Stellt einen Eintrag zu; `true` = zugestellt.
async fn deliver(state: &Arc<AppState>, client: &reqwest::Client, item: OutboxItem) -> bool {
    let t = now();
    // verspätete Zustellung kennzeichnen
    let mut body = item.body.clone();
    if t - item.created > 120 {
        let when = time::OffsetDateTime::from_unix_timestamp(item.created)
            .map(|d| {
                format!(
                    "{:02}.{:02}.{} {:02}:{:02} UTC",
                    d.day(),
                    d.month() as u8,
                    d.year(),
                    d.hour(),
                    d.minute()
                )
            })
            .unwrap_or_else(|_| item.created.to_string());
        body = format!(
            "Hinweis: verspätet zugestellt – ausgelöst am {when}, Zustellversuch {}.\n\n{body}",
            item.attempts + 1
        );
    }
    let res: anyhow::Result<()> = match item.channel.as_str() {
        "mail" => send_mail(state, &item, &body).await,
        "webhook" => send_webhook(state, client, &item, &body).await,
        "syslog" => send_syslog(state, &item, &body).await,
        other => Err(anyhow::anyhow!("unbekannter Kanal {other}")),
    };
    let retry_hours = state.devices.settings().notify.retry_hours.clamp(1, 168) as i64;
    let outcome: Result<(), (String, Option<i64>)> = match &res {
        Ok(()) => Ok(()),
        Err(e) => {
            let msg = clip(&format!("{e:#}"), 300);
            let wait = BACKOFF
                .get(item.attempts as usize)
                .copied()
                .unwrap_or(MAX_BACKOFF);
            let next = t + wait;
            if next - item.created > retry_hours * 3600 {
                Err((msg, None))
            } else {
                Err((msg, Some(next)))
            }
        }
    };
    // Ergebnis an die bisherigen Zähler (Alarm-/Trap-Ansicht) melden
    if item.channel == "mail" {
        match item.source.as_str() {
            "alert" => {
                let mut eng = state.devices.alerts.lk();
                match &outcome {
                    Ok(()) => {
                        eng.last_mail = Some(t);
                        eng.mail_sent += 1;
                    }
                    Err((m, _)) => eng.last_error = Some((t, m.clone())),
                }
            }
            "trap" => crate::trapmail::record_result(
                &state.devices.mail,
                res.map_err(|e| anyhow::anyhow!("{e:#}")),
            ),
            _ => {}
        }
    }
    match &outcome {
        Ok(()) => {
            if item.attempts > 0 {
                let msg = format!(
                    "{} nach {} Versuchen zugestellt: {}",
                    channel_name(&item.channel),
                    item.attempts + 1,
                    clip(&item.subject, 150)
                );
                crate::applog::app(
                    crate::applog::Level::Info,
                    "monitoring",
                    "notify.delivered",
                    &msg,
                    None,
                );
            }
        }
        Err((m, Some(_))) if item.attempts == 0 => {
            let msg = format!(
                "{} fehlgeschlagen, wird wiederholt: {m} – {}",
                channel_name(&item.channel),
                clip(&item.subject, 150)
            );
            crate::applog::app(
                crate::applog::Level::Warn,
                "monitoring",
                "notify.retry",
                &msg,
                None,
            );
        }
        Err((m, None)) => {
            let msg = format!(
                "{} endgültig gescheitert nach {} Versuchen: {m} – {}",
                channel_name(&item.channel),
                item.attempts + 1,
                clip(&item.subject, 150)
            );
            crate::applog::app(
                crate::applog::Level::Error,
                "monitoring",
                "notify.failed",
                &msg,
                None,
            );
        }
        _ => {}
    }
    let st = state.clone();
    let id = item.id;
    let ok = outcome.is_ok();
    let _ = tokio::task::spawn_blocking(move || {
        let r = match &outcome {
            Ok(()) => Ok(()),
            Err((m, n)) => Err((m.as_str(), *n)),
        };
        st.devices.db.outbox_result(id, t, r)
    })
    .await;
    ok
}

fn channel_name(c: &str) -> &'static str {
    match c {
        "mail" => "E-Mail",
        "webhook" => "Webhook",
        "syslog" => "Syslog",
        _ => "Benachrichtigung",
    }
}

async fn send_mail(state: &AppState, item: &OutboxItem, body: &str) -> anyhow::Result<()> {
    let mut cfg = state.devices.settings().mail;
    if cfg.host.is_empty() || cfg.from.is_empty() {
        anyhow::bail!("kein E-Mail-Server eingerichtet");
    }
    cfg.recipients = serde_json::from_str(&item.target).unwrap_or_default();
    if cfg.recipients.is_empty() {
        anyhow::bail!("keine Empfänger");
    }
    let pw = crate::vault::device_secret_get(&state.data_dir, crate::trapmail::SMTP_SECRET_ID);
    crate::trapmail::send(&cfg, pw, &item.subject, body.to_string()).await
}

fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .and_then(|r| r.split(['/', '?']).next())
        .unwrap_or("")
        .to_string()
}

async fn send_webhook(
    state: &AppState,
    client: &reqwest::Client,
    item: &OutboxItem,
    body: &str,
) -> anyhow::Result<()> {
    let n = state.devices.settings().notify;
    let Some(url) = crate::vault::device_secret_get(&state.data_dir, WEBHOOK_SECRET_ID) else {
        anyhow::bail!("keine Webhook-URL gespeichert");
    };
    let req = if n.webhook_format == "text" {
        // ntfy/Gotify & Co.: Text im Body, Titel als Header (Nicht-ASCII ersetzt)
        let title: String = item
            .subject
            .chars()
            .map(|c| {
                if c.is_ascii() && !c.is_control() {
                    c
                } else {
                    '?'
                }
            })
            .collect();
        client
            .post(&url)
            .header("Title", title)
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(body.to_string())
    } else {
        client.post(&url).json(&json!({
            "text": format!("{}\n\n{}", item.subject, body),
            "subject": item.subject,
            "body": body,
            "source": item.source,
            "created": item.created,
            "app": "AV Pilot",
            "version": env!("CARGO_PKG_VERSION"),
        }))
    };
    let resp = req.send().await.map_err(|e| {
        let e = e.without_url();
        let mut text = e.to_string();
        let mut src = std::error::Error::source(&e);
        while let Some(c) = src {
            text.push_str(&format!(": {c}"));
            src = c.source();
        }
        anyhow::anyhow!("{}: {text}", host_of(&url))
    })?;
    if !resp.status().is_success() {
        anyhow::bail!("{} antwortet {}", host_of(&url), resp.status());
    }
    Ok(())
}

/// Syslog-Zeile nach RFC 5424 (Facility local0)
pub fn syslog_line(item: &OutboxItem, body: &str) -> String {
    let sev = if item.subject.contains("Entwarnung") || item.subject.contains("beendet") {
        5
    } else {
        4
    };
    let pri = 16 * 8 + sev;
    let ts = time::OffsetDateTime::from_unix_timestamp(now())
        .ok()
        .and_then(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| "-".into());
    let host = crate::appcfg::var("HOSTNAME")
        .ok()
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "av-pilot".into());
    let text: String = format!("{} | {}", item.subject, body)
        .replace(['\r', '\n'], " ")
        .chars()
        .take(1800)
        .collect();
    format!("<{pri}>1 {ts} {host} AV-Pilot - {} - {text}", item.source)
}

async fn send_syslog(state: &AppState, item: &OutboxItem, body: &str) -> anyhow::Result<()> {
    let n = state.devices.settings().notify;
    let target = n.syslog_target.trim().to_string();
    if target.is_empty() {
        anyhow::bail!("kein Syslog-Ziel");
    }
    let target = if target.contains(':') {
        target
    } else {
        format!("{target}:514")
    };
    let line = syslog_line(item, body);
    let addr = tokio::net::lookup_host(&target)
        .await?
        .next()
        .ok_or_else(|| anyhow::anyhow!("{target} nicht auflösbar"))?;
    if n.syslog_proto == "tcp" {
        use tokio::io::AsyncWriteExt;
        let mut s =
            tokio::time::timeout(Duration::from_secs(5), tokio::net::TcpStream::connect(addr))
                .await
                .map_err(|_| anyhow::anyhow!("{target}: Zeitüberschreitung"))??;
        s.write_all(format!("{line}\n").as_bytes()).await?;
        s.flush().await?;
    } else {
        let bind = if addr.is_ipv6() {
            "[::]:0"
        } else {
            "0.0.0.0:0"
        };
        let sock = tokio::net::UdpSocket::bind(bind).await?;
        sock.send_to(line.as_bytes(), addr).await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// API (nur Admins)
// ---------------------------------------------------------------------------

fn settings_json(state: &AppState) -> serde_json::Value {
    let n = state.devices.settings().notify;
    let mut v = json!(n);
    v["has_webhook_url"] =
        json!(crate::vault::device_secret_get(&state.data_dir, WEBHOOK_SECRET_ID).is_some());
    v["outbox"] = json!(state.devices.db.outbox_stats());
    v
}

/// `GET /api/notify`: Einstellungen der zusätzlichen Kanäle und Zustand der Warteschlange
pub async fn get_settings(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let st = state.clone();
    Ok(Json(
        tokio::task::spawn_blocking(move || settings_json(&st))
            .await
            .map_err(|e| ApiError::internal(e.into()))?,
    ))
}

#[derive(Deserialize)]
pub struct NotifyInput {
    #[serde(flatten)]
    pub settings: NotifySettings,
    /// None = unverändert, "" = löschen
    pub webhook_url: Option<String>,
}

/// `PUT /api/notify`
pub async fn put_settings(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<NotifyInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let mut n = inp.settings;
    n.retry_hours = n.retry_hours.clamp(1, 168);
    if n.webhook_format != "text" {
        n.webhook_format = "json".into();
    }
    if n.syslog_proto != "tcp" {
        n.syslog_proto = "udp".into();
    }
    n.syslog_target = n.syslog_target.trim().to_string();
    if n.syslog_target.len() > 255
        || n.syslog_target
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(ApiError::bad_request("Ungültiges Syslog-Ziel"));
    }
    if n.syslog_enabled && n.syslog_target.is_empty() {
        return Err(ApiError::bad_request("Syslog-Ziel fehlt (Host:Port)"));
    }
    if let Some(u) = &inp.webhook_url {
        let u = u.trim();
        if !u.is_empty()
            && (!(u.starts_with("https://") || u.starts_with("http://"))
                || u.len() > 2048
                || u.chars().any(|c| c.is_whitespace() || c.is_control()))
        {
            return Err(ApiError::bad_request(
                "Ungültige Webhook-URL (http:// oder https://)",
            ));
        }
        crate::vault::device_secret_set(
            &state.data_dir,
            WEBHOOK_SECRET_ID,
            if u.is_empty() { None } else { Some(u) },
        )
        .map_err(|e| ApiError::internal(e.into()))?;
    }
    if n.webhook_enabled
        && crate::vault::device_secret_get(&state.data_dir, WEBHOOK_SECRET_ID).is_none()
    {
        return Err(ApiError::bad_request("Webhook-URL fehlt"));
    }
    let detail = format!(
        "Kanäle: Webhook {} ({}), Syslog {} {}/{}; Quellen Alarme {} Traps {} System {}; Wiederholung {} h",
        n.webhook_enabled, n.webhook_format, n.syslog_enabled, n.syslog_proto, n.syslog_target, n.alerts, n.traps, n.health, n.retry_hours
    );
    state
        .devices
        .set_notify_settings(n)
        .map_err(|e| ApiError::internal(e.into()))?;
    crate::api::audit_pub(&state, &headers, "notify.config", &detail);
    let st = state.clone();
    Ok(Json(
        tokio::task::spawn_blocking(move || settings_json(&st))
            .await
            .map_err(|e| ApiError::internal(e.into()))?,
    ))
}

#[derive(Deserialize)]
pub struct TestInput {
    /// webhook | syslog
    pub channel: String,
}

/// `POST /api/notify/test`: sofortige Testmeldung über einen Kanal (ohne Warteschlange)
pub async fn test(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(inp): Json<TestInput>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let item = OutboxItem {
        channel: inp.channel.clone(),
        source: "test".into(),
        subject: "[AV Pilot] Testmeldung".into(),
        body: "Testmeldung von AV Pilot: Der zusätzliche Alarmkanal funktioniert.".into(),
        created: now(),
        ..Default::default()
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| ApiError::internal(e.into()))?;
    let res = match inp.channel.as_str() {
        "webhook" => send_webhook(&state, &client, &item, &item.body).await,
        "syslog" => send_syslog(&state, &item, &item.body).await,
        _ => return Err(ApiError::bad_request("Unbekannter Kanal")),
    };
    crate::api::audit_pub(
        &state,
        &headers,
        "notify.test",
        &format!(
            "{} {}",
            inp.channel,
            if res.is_ok() { "ok" } else { "Fehler" }
        ),
    );
    match res {
        Ok(()) => Ok(Json(json!({"ok": true}))),
        Err(e) => Err(ApiError::bad_request(clip(&format!("{e:#}"), 300))),
    }
}

/// `GET /api/notify/outbox`: letzte Einträge der Warteschlange
pub async fn outbox(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let st = state.clone();
    let (list, stats) = tokio::task::spawn_blocking(move || {
        (st.devices.db.outbox_list(100), st.devices.db.outbox_stats())
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(
        json!({"items": list.map_err(|e| ApiError::internal(e.into()))?, "stats": stats}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syslog_line_is_single_line() {
        let item = OutboxItem {
            source: "alert".into(),
            subject: "[AV Pilot] Alarm".into(),
            ..Default::default()
        };
        let l = syslog_line(&item, "Zeile 1\nZeile 2");
        assert!(l.starts_with("<132>1 "));
        assert!(!l.contains('\n'));
        assert!(l.contains("AV-Pilot - alert - [AV Pilot] Alarm | Zeile 1 Zeile 2"));
    }

    #[test]
    fn settings_defaults() {
        let n = NotifySettings::default();
        assert!(n.wants("alert") && n.wants("health") && !n.wants("trap"));
        assert_eq!(n.retry_hours, 24);
    }
}
