//! E-Mail-Benachrichtigung bei eingehenden SNMP-Traps.
//!
//! - Konfiguration (nur Admins) in `GlobalSettings.mail` (devices.json): die
//!   Server-Verbindung (Host, Port, Absender …) unter Sicherheit → E-Mail-Server
//!   (`/api/mail/smtp`), Empfänger/Filter/Drosselung im Traps-Dialog; das
//!   SMTP-Passwort liegt verschlüsselt im Team-Tresor (`vault::device_secret_*`,
//!   ID `_smtp`) und wird nie ausgeliefert.
//! - Filter: nur verifizierte Traps (Standard), Geräteauswahl, Trap-Name/OID
//!   enthalten bzw. ausschließen.
//! - Drosselung: höchstens eine Mail pro Quelle + Trap-OID innerhalb von
//!   `throttle_minutes`, insgesamt höchstens `max_per_hour` Mails pro Stunde;
//!   unterdrückte Traps werden in der nächsten Mail mitgezählt.
//! - Versand asynchron (lettre, SMTP mit STARTTLS/TLS), blockiert den
//!   Trap-Empfang nicht; Fehler werden protokolliert und im UI angezeigt.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lettre::message::{header::ContentType, Mailbox};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde::{Deserialize, Serialize};

use crate::devices::TrapRecord;
use crate::state::AppState;

/// Tresor-ID des SMTP-Passworts
pub const SMTP_SECRET_ID: &str = "_smtp";
const MAX_RECIPIENTS: usize = 10;
const MAX_VARBINDS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SmtpSecurity {
    /// Klartext-Verbindung, Upgrade per STARTTLS (Pflicht), typ. Port 587
    #[default]
    Starttls,
    /// TLS von Anfang an (SMTPS), typ. Port 465
    Tls,
    /// unverschlüsselt (nur im abgeschotteten Netz), typ. Port 25
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MailSettings {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    /// Zertifikat des SMTP-Servers nicht prüfen (selbstsigniert)
    pub tls_insecure: bool,
    pub from: String,
    pub username: String,
    pub recipients: Vec<String>,
    /// nur verifizierte Traps melden
    pub only_verified: bool,
    /// nur diese Geräte (IDs); leer = alle, auch Traps unbekannter Absender
    pub devices: Vec<String>,
    /// kommagetrennt: Trap-Name oder OID muss einen Eintrag enthalten (leer = alle)
    pub match_traps: String,
    /// kommagetrennt: Traps mit diesem Namen/dieser OID nie melden
    pub exclude_traps: String,
    /// höchstens eine Mail pro Quelle + Trap innerhalb dieser Minuten (0 = aus)
    pub throttle_minutes: u32,
    /// höchstens so viele Mails pro Stunde insgesamt (0 = unbegrenzt)
    pub max_per_hour: u32,
}

impl Default for MailSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            host: String::new(),
            port: 587,
            security: SmtpSecurity::Starttls,
            tls_insecure: false,
            from: String::new(),
            username: String::new(),
            recipients: Vec::new(),
            only_verified: true,
            devices: Vec::new(),
            match_traps: String::new(),
            exclude_traps: String::new(),
            throttle_minutes: 5,
            max_per_hour: 20,
        }
    }
}

/// Laufzeitzustand (Drosselung, letzter Versand/Fehler)
#[derive(Default)]
pub struct MailState {
    last: HashMap<String, Instant>,
    suppressed: HashMap<String, u32>,
    hour_start: Option<Instant>,
    hour_count: u32,
    pub last_sent: Option<i64>,
    pub last_error: Option<(i64, String)>,
    pub sent_total: u64,
    pub suppressed_total: u64,
}

#[derive(Debug, Serialize)]
pub struct MailStatus {
    pub last_sent: Option<i64>,
    pub last_error: Option<String>,
    pub last_error_at: Option<i64>,
    pub sent_total: u64,
    pub suppressed_total: u64,
}

impl MailState {
    pub fn status(&self) -> MailStatus {
        MailStatus {
            last_sent: self.last_sent,
            last_error: self.last_error.as_ref().map(|e| e.1.clone()),
            last_error_at: self.last_error.as_ref().map(|e| e.0),
            sent_total: self.sent_total,
            suppressed_total: self.suppressed_total,
        }
    }
}

fn list(s: &str) -> Vec<String> {
    s.split(',')
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Passt der Trap zu den Filtern?
pub fn matches(cfg: &MailSettings, rec: &TrapRecord) -> bool {
    if cfg.only_verified && !rec.verified {
        return false;
    }
    if !cfg.devices.is_empty()
        && !rec
            .device_id
            .as_ref()
            .map(|d| cfg.devices.contains(d))
            .unwrap_or(false)
    {
        return false;
    }
    let hay = format!(
        "{} {}",
        rec.trap_name.as_deref().unwrap_or(""),
        rec.trap_oid
    )
    .to_lowercase();
    if list(&cfg.exclude_traps)
        .iter()
        .any(|p| hay.contains(p.as_str()))
    {
        return false;
    }
    let inc = list(&cfg.match_traps);
    inc.is_empty() || inc.iter().any(|p| hay.contains(p.as_str()))
}

/// Drosselung: Some(Anzahl zuvor unterdrückter Traps) = senden, None = unterdrücken.
pub fn admit(cfg: &MailSettings, st: &mut MailState, key: &str, now: Instant) -> Option<u32> {
    if st
        .hour_start
        .map(|h| now.duration_since(h) >= Duration::from_secs(3600))
        .unwrap_or(true)
    {
        st.hour_start = Some(now);
        st.hour_count = 0;
    }
    let throttled = cfg.throttle_minutes > 0
        && st
            .last
            .get(key)
            .map(|t| now.duration_since(*t) < Duration::from_secs(cfg.throttle_minutes as u64 * 60))
            .unwrap_or(false);
    let over = cfg.max_per_hour > 0 && st.hour_count >= cfg.max_per_hour;
    if throttled || over {
        *st.suppressed.entry(key.to_string()).or_insert(0) += 1;
        st.suppressed_total += 1;
        return None;
    }
    st.last.insert(key.to_string(), now);
    st.hour_count += 1;
    // alte Drosselungseinträge aufräumen
    if st.last.len() > 4096 {
        let keep = Duration::from_secs(cfg.throttle_minutes.max(1) as u64 * 60);
        st.last.retain(|_, t| now.duration_since(*t) < keep);
    }
    Some(st.suppressed.remove(key).unwrap_or(0))
}

fn clean_header(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect()
}

fn fmt_time(ts: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(ts)
        .ok()
        .and_then(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| ts.to_string())
}

/// Betreff und Text einer Trap-Mail
pub fn compose(rec: &TrapRecord, suppressed: u32) -> (String, String) {
    let name = rec
        .trap_name
        .clone()
        .unwrap_or_else(|| rec.trap_oid.clone());
    let who = match &rec.device_name {
        Some(n) => format!("{n} ({})", rec.source),
        None => rec.source.clone(),
    };
    let subject = clean_header(&format!("[AV Pilot] Trap {name} - {who}"), 200);
    let mut body = String::new();
    body.push_str("SNMP-Trap empfangen / SNMP trap received\n\n");
    body.push_str(&format!("Zeit / Time:        {}\n", fmt_time(rec.ts)));
    body.push_str(&format!(
        "Gerät / Device:     {}\n",
        rec.device_name.as_deref().unwrap_or("–")
    ));
    body.push_str(&format!("Quelle / Source:    {}\n", rec.source));
    body.push_str(&format!("Trap:               {name}\n"));
    body.push_str(&format!("OID:                {}\n", rec.trap_oid));
    body.push_str(&format!(
        "Version:            {} {}\n",
        rec.version, rec.kind
    ));
    body.push_str(&format!(
        "Verifiziert / Verified: {}\n",
        if rec.verified {
            "ja / yes"
        } else {
            "nein / no"
        }
    ));
    if let Some(u) = &rec.uptime {
        body.push_str(&format!("Uptime:             {u}\n"));
    }
    if !rec.varbinds.is_empty() {
        body.push_str("\nVarbinds:\n");
        for (o, v) in rec.varbinds.iter().take(MAX_VARBINDS) {
            body.push_str(&format!("  {o} = {}\n", clean_header(v, 300)));
        }
        if rec.varbinds.len() > MAX_VARBINDS {
            body.push_str(&format!("  … +{}\n", rec.varbinds.len() - MAX_VARBINDS));
        }
    }
    if suppressed > 0 {
        body.push_str(&format!(
            "\nSeit der letzten Mail wurden {suppressed} gleiche Traps dieser Quelle unterdrückt (Drosselung).\n\
             {suppressed} identical traps from this source were suppressed since the last mail (throttling).\n"
        ));
    }
    body.push_str("\n-- \nAV Pilot · Geräte & Überwachung → Traps\n");
    (subject, body)
}

/// Prüft die Einstellungen (beim Speichern).
pub fn validate(cfg: &MailSettings) -> Result<(), String> {
    if cfg.recipients.len() > MAX_RECIPIENTS {
        return Err(format!("Höchstens {MAX_RECIPIENTS} Empfänger"));
    }
    for r in &cfg.recipients {
        r.parse::<Mailbox>()
            .map_err(|_| format!("Ungültige Empfängeradresse: {r}"))?;
    }
    if !cfg.from.is_empty() {
        cfg.from
            .parse::<Mailbox>()
            .map_err(|_| "Ungültige Absenderadresse".to_string())?;
    }
    if cfg.host.len() > 253
        || cfg
            .host
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("Ungültiger SMTP-Server".into());
    }
    if cfg.username.len() > 256
        || cfg.match_traps.len() > 500
        || cfg.exclude_traps.len() > 500
        || cfg.devices.len() > 4096
    {
        return Err("Eingabe zu lang".into());
    }
    if cfg.enabled {
        if cfg.host.is_empty() || cfg.from.is_empty() || cfg.recipients.is_empty() {
            return Err("Für den Versand werden ein E-Mail-Server mit Absender (Sicherheit → E-Mail-Server) und mindestens ein Empfänger benötigt".into());
        }
        if cfg.port == 0 {
            return Err("Ungültiger Port".into());
        }
    }
    Ok(())
}

/// Versendet eine Mail an alle Empfänger.
pub async fn send(
    cfg: &MailSettings,
    password: Option<String>,
    subject: &str,
    body: String,
) -> anyhow::Result<()> {
    let from: Mailbox = cfg
        .from
        .parse()
        .map_err(|e| anyhow::anyhow!("Absender: {e}"))?;
    let mut b = Message::builder()
        .from(from)
        .subject(subject)
        .header(ContentType::TEXT_PLAIN);
    for r in &cfg.recipients {
        b = b.to(r
            .parse()
            .map_err(|e| anyhow::anyhow!("Empfänger {r}: {e}"))?);
    }
    let msg = b.body(body)?;
    let tls = TlsParameters::builder(cfg.host.clone())
        .dangerous_accept_invalid_certs(cfg.tls_insecure)
        .build()?;
    let mut t = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(cfg.host.as_str())
        .port(cfg.port)
        .timeout(Some(Duration::from_secs(20)))
        .tls(match cfg.security {
            SmtpSecurity::Starttls => Tls::Required(tls),
            SmtpSecurity::Tls => Tls::Wrapper(tls),
            SmtpSecurity::None => Tls::None,
        });
    if !cfg.username.is_empty() {
        t = t.credentials(Credentials::new(
            cfg.username.clone(),
            password.unwrap_or_default(),
        ));
    }
    t.build().send(msg).await?;
    Ok(())
}

/// Wird für jeden gespeicherten Trap aufgerufen.
/// Trap-Benachrichtigung: Filter und Drosselung wie bisher, Zustellung über die
/// Warteschlange (notify.rs, mit Wiederholung) per Mail und ggf. zusätzlichem Kanal.
pub fn on_trap(state: &Arc<AppState>, rec: &TrapRecord) {
    let cfg = state.devices.settings().mail;
    let channels = crate::notify::channels_wanted(state, "trap");
    if !(cfg.enabled || channels) || !matches(&cfg, rec) {
        return;
    }
    let key = format!("{}|{}", rec.source, rec.trap_oid);
    let Some(suppressed) = admit(&cfg, &mut state.devices.mail.lk(), &key, Instant::now()) else {
        return;
    };
    // Active-Active: bei PEER_TRAPS=both/relay benachrichtigt nur der zuständige Knoten
    if !crate::peer::trap_owner(&rec.source) {
        return;
    }
    let (subject, body) = compose(rec, suppressed);
    if cfg.enabled && crate::notify::mail(state, "trap", &cfg.recipients, &subject, &body) {
        let msg = format!(
            "Trap-Benachrichtigung an {} Empfänger eingereiht: {}",
            cfg.recipients.len(),
            clean_header(&subject, 200)
        );
        crate::applog::app(crate::applog::Level::Info, "snmp", "trap.mail", &msg, None);
    }
    if channels {
        crate::notify::event(state, "trap", &subject, &body);
    }
}

pub fn record_result(mail: &Mutex<MailState>, res: anyhow::Result<()>) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut m = mail.lk();
    match res {
        Ok(()) => {
            m.last_sent = Some(now);
            m.sent_total += 1;
        }
        Err(e) => {
            // Fehlertext ohne Zugangsdaten (lettre nennt keine Passwörter)
            let msg = clean_header(&format!("{e:#}"), 300);
            tracing::warn!("Trap-Mail fehlgeschlagen: {msg}");
            m.last_error = Some((now, msg));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec() -> TrapRecord {
        TrapRecord {
            id: 1,
            ts: 1_700_000_000,
            source: "10.0.0.7".into(),
            device_id: Some("d1".into()),
            device_name: Some("Stagebox".into()),
            verified: true,
            version: "v2c".into(),
            kind: "trap".into(),
            trap_oid: "1.3.6.1.6.3.1.1.5.3".into(),
            trap_name: Some("linkDown".into()),
            uptime: Some("1d 2h".into()),
            user: None,
            varbinds: vec![("1.3.6.1.2.1.2.2.1.1.3".into(), "3".into())],
        }
    }

    #[test]
    fn filters() {
        let mut c = MailSettings {
            enabled: true,
            ..Default::default()
        };
        assert!(matches(&c, &rec()));
        let mut r = rec();
        r.verified = false;
        assert!(!matches(&c, &r), "nur verifizierte per Default");
        c.devices = vec!["other".into()];
        assert!(!matches(&c, &rec()));
        c.devices = vec!["d1".into()];
        assert!(matches(&c, &rec()));
        c.match_traps = "linkup, coldStart".into();
        assert!(!matches(&c, &rec()));
        c.match_traps = "LINKDOWN".into();
        assert!(matches(&c, &rec()));
        c.match_traps = "1.3.6.1.6.3.1.1.5".into();
        assert!(matches(&c, &rec()));
        c.exclude_traps = "linkdown".into();
        assert!(!matches(&c, &rec()));
    }

    #[test]
    fn throttling() {
        let c = MailSettings {
            throttle_minutes: 5,
            max_per_hour: 3,
            ..Default::default()
        };
        let mut st = MailState::default();
        let t0 = Instant::now();
        assert_eq!(admit(&c, &mut st, "a", t0), Some(0));
        assert_eq!(admit(&c, &mut st, "a", t0 + Duration::from_secs(60)), None);
        assert_eq!(admit(&c, &mut st, "a", t0 + Duration::from_secs(120)), None);
        // nach Ablauf: senden und unterdrückte mitzählen
        assert_eq!(
            admit(&c, &mut st, "a", t0 + Duration::from_secs(301)),
            Some(2)
        );
        assert_eq!(
            admit(&c, &mut st, "b", t0 + Duration::from_secs(302)),
            Some(0)
        );
        // Stundenlimit (3) erreicht
        assert_eq!(admit(&c, &mut st, "c", t0 + Duration::from_secs(303)), None);
        // neue Stunde
        assert_eq!(
            admit(&c, &mut st, "c", t0 + Duration::from_secs(3700)),
            Some(1)
        );
        assert_eq!(st.suppressed_total, 3);
    }

    #[test]
    fn compose_and_validate() {
        let (s, b) = compose(&rec(), 4);
        assert!(s.contains("linkDown") && s.contains("Stagebox") && s.contains("10.0.0.7"));
        assert!(b.contains("1.3.6.1.6.3.1.1.5.3") && b.contains("4 gleiche Traps"));
        let mut r = rec();
        r.device_name = Some("Evil\r\nBcc: x@y".into());
        assert!(
            !compose(&r, 0).0.contains('\n'),
            "keine Header-Injection im Betreff"
        );
        let mut c = MailSettings {
            enabled: true,
            ..Default::default()
        };
        assert!(validate(&c).is_err());
        c.host = "smtp.example.org".into();
        c.from = "AV Pilot <avpilot@example.org>".into();
        c.recipients = vec!["technik@example.org".into()];
        assert!(validate(&c).is_ok());
        c.recipients.push("kein-mail".into());
        assert!(validate(&c).is_err());
    }

    /// Versand gegen einen minimalen SMTP-Server (ohne TLS) im Test.
    #[tokio::test]
    async fn send_plain_smtp() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let srv = tokio::spawn(async move {
            let (s, _) = l.accept().await.unwrap();
            let (r, mut w) = s.into_split();
            let mut r = BufReader::new(r);
            w.write_all(b"220 test ESMTP\r\n").await.unwrap();
            let mut data = String::new();
            let mut in_data = false;
            let mut line = String::new();
            loop {
                line.clear();
                if r.read_line(&mut line).await.unwrap() == 0 {
                    break;
                }
                if in_data {
                    if line == ".\r\n" {
                        in_data = false;
                        w.write_all(b"250 ok\r\n").await.unwrap();
                    } else {
                        data.push_str(&line);
                    }
                    continue;
                }
                let up = line.to_uppercase();
                if up.starts_with("EHLO") {
                    w.write_all(b"250-test\r\n250 AUTH PLAIN\r\n")
                        .await
                        .unwrap();
                } else if up.starts_with("AUTH PLAIN") {
                    data.push_str(&line);
                    w.write_all(b"235 ok\r\n").await.unwrap();
                } else if up.starts_with("DATA") {
                    in_data = true;
                    w.write_all(b"354 go\r\n").await.unwrap();
                } else if up.starts_with("QUIT") {
                    w.write_all(b"221 bye\r\n").await.unwrap();
                    break;
                } else {
                    w.write_all(b"250 ok\r\n").await.unwrap();
                }
            }
            data
        });
        let c = MailSettings {
            enabled: true,
            host: "127.0.0.1".into(),
            port,
            security: SmtpSecurity::None,
            from: "avpilot@example.org".into(),
            username: "u".into(),
            recipients: vec!["a@example.org".into(), "b@example.org".into()],
            ..Default::default()
        };
        let (s, b) = compose(&rec(), 0);
        send(&c, Some("pw".into()), &s, b).await.unwrap();
        let data = srv.await.unwrap();
        assert!(data.contains("AUTH PLAIN"));
        assert!(data.contains("linkDown"));
        assert!(data.contains("a@example.org") && data.contains("b@example.org"));
    }

    /// STARTTLS ist Pflicht: Server ohne STARTTLS → Fehler statt Klartext-Versand.
    #[tokio::test]
    async fn starttls_required() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (s, _) = l.accept().await.unwrap();
            let (r, mut w) = s.into_split();
            let mut r = BufReader::new(r);
            w.write_all(b"220 test ESMTP\r\n").await.unwrap();
            let mut line = String::new();
            while r.read_line(&mut line).await.unwrap_or(0) > 0 {
                let reply: &[u8] = if line.to_uppercase().starts_with("EHLO") {
                    b"250 test\r\n"
                } else {
                    b"250 ok\r\n"
                };
                let _ = w.write_all(reply).await;
                line.clear();
            }
        });
        let c = MailSettings {
            host: "127.0.0.1".into(),
            port,
            security: SmtpSecurity::Starttls,
            from: "avpilot@example.org".into(),
            recipients: vec!["a@example.org".into()],
            ..Default::default()
        };
        assert!(send(&c, None, "x", "y".into()).await.is_err());
    }
}
