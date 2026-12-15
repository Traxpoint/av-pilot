//! Wartebetrieb beim Start, solange eine vorgemerkte Wiederherstellung oder die
//! automatische Sicherung vor einem Update läuft.
//!
//! Beides muss vor dem Laden der Daten geschehen und kann bei großen Datenbeständen
//! Minuten dauern. Damit Plattformen mit Lebendprüfung (Docker-HEALTHCHECK,
//! Container-Orchestrierung) die App in dieser Zeit nicht als tot neu starten – und
//! die Sicherung dabei jedes Mal von vorn beginnt –, lauscht sofort ein kleiner
//! Webserver auf dem Port der Oberfläche:
//!
//! - `/health` antwortet `200 {"status":"ok","phase":…}`,
//! - `/healthz` antwortet `503 {"status":"preparing"}`,
//! - `/api/…` antwortet `503` (keine Anmeldung, keine Änderung: die Sicherung
//!   bekommt einen konsistenten Stand),
//! - alles andere zeigt eine Hinweisseite, die sich selbst neu lädt.
//!
//! Danach endet der Wartebetrieb, und der normale Start lädt die Daten. Schlägt die
//! Sicherung fehl, bleibt die App im Wartebetrieb und zeigt den Fehler an, statt mit
//! ungesichertem Stand weiterzumachen oder neu zu starten.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};

use crate::backup::{self, StartupReport};

/// Was der Wartebetrieb gerade anzeigt.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// Vorgemerkte Wiederherstellung wird eingespielt.
    Restore,
    /// Sicherung vor dem Update läuft.
    Backup,
    /// Sicherung fehlgeschlagen (Meldung); die App bleibt im Wartebetrieb.
    Failed(String),
}

impl Phase {
    fn key(&self) -> &'static str {
        match self {
            Phase::Restore => "restore",
            Phase::Backup => "backup",
            Phase::Failed(_) => "backup-failed",
        }
    }
}

type Shared = Arc<Mutex<Phase>>;

/// Ersetzt `backup::on_startup` im Programmstart: ohne anstehende Arbeit direkt,
/// sonst mit Wartebetrieb auf dem Port der Oberfläche.
pub async fn run(data_dir: &Path) -> StartupReport {
    let Some(first) = backup::startup_work(data_dir) else {
        let dd = data_dir.to_path_buf();
        return tokio::task::spawn_blocking(move || backup::on_startup(&dd))
            .await
            .unwrap_or_default();
    };
    let phase: Shared = Arc::new(Mutex::new(if first == backup::StartupWork::Restore {
        Phase::Restore
    } else {
        Phase::Backup
    }));
    let servers = start_servers(data_dir, phase.clone()).await;
    tracing::info!(
        "Wartebetrieb: {} – /health antwortet, Oberfläche zeigt einen Hinweis",
        match first {
            backup::StartupWork::Restore => "Wiederherstellung wird eingespielt",
            backup::StartupWork::Backup => "Sicherung vor dem Update läuft",
        }
    );
    let dd = data_dir.to_path_buf();
    let ph = phase.clone();
    let report = tokio::task::spawn_blocking(move || {
        backup::on_startup_with(&dd, &mut |w| {
            if let Ok(mut p) = ph.lock() {
                *p = match w {
                    backup::StartupWork::Restore => Phase::Restore,
                    backup::StartupWork::Backup => Phase::Backup,
                };
            }
        })
    })
    .await
    .unwrap_or_default();
    if let Some(err) = &report.backup_failed {
        tracing::error!("{err} – App bleibt im Wartebetrieb");
        crate::applog::init(data_dir);
        crate::applog::app(
            crate::applog::Level::Error,
            "system",
            "backup.startup",
            &format!("{err} – App bleibt im Wartebetrieb"),
            None,
        );
        if let Ok(mut p) = phase.lock() {
            *p = Phase::Failed(err.clone());
        }
        // Nur ein Signal (docker stop, Neustart des Containers) beendet den Wartebetrieb
        crate::health::wait_for_signal().await;
        servers.stop().await;
        std::process::exit(0);
    }
    servers.stop().await;
    report
}

/// Laufende Wartebetriebs-Server.
struct Servers {
    tasks: Vec<tokio::task::JoinHandle<()>>,
    stop_tx: tokio::sync::watch::Sender<bool>,
    tls_handles: Vec<axum_server::Handle<std::net::SocketAddr>>,
}

impl Servers {
    /// Beenden und den Port freigeben, bevor der normale Server bindet.
    async fn stop(self) {
        let _ = self.stop_tx.send(true);
        for h in &self.tls_handles {
            h.graceful_shutdown(Some(Duration::from_secs(1)));
        }
        for t in self.tasks {
            let abort = t.abort_handle();
            if tokio::time::timeout(Duration::from_secs(3), t)
                .await
                .is_err()
            {
                abort.abort();
            }
        }
    }
}

async fn start_servers(data_dir: &Path, phase: Shared) -> Servers {
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let mut servers = Servers {
        tasks: Vec::new(),
        stop_tx,
        tls_handles: Vec::new(),
    };
    let app = router(phase);
    let port: u16 = crate::appcfg::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let mode = crate::appcfg::var("TLS_MODE")
        .unwrap_or_else(|_| "https".to_string())
        .to_ascii_lowercase();
    let addrs = crate::listen_addrs("WEB_LISTEN_ADDRS");
    if mode == "off" || mode == "both" {
        // Ohne TLS bzw. „both“: HTTP auf PORT (den TLS-Port braucht der Wartebetrieb nicht)
        for ip in addrs {
            match tokio::net::TcpListener::bind((ip, port)).await {
                Ok(listener) => {
                    let app = app.clone();
                    let mut rx = stop_rx.clone();
                    servers.tasks.push(tokio::spawn(async move {
                        let _ = axum::serve(listener, app)
                            .with_graceful_shutdown(async move {
                                let _ = rx.wait_for(|s| *s).await;
                            })
                            .await;
                    }));
                }
                Err(e) => tracing::warn!("Wartebetrieb: {ip}:{port} nicht gebunden: {e}"),
            }
        }
        return servers;
    }
    let config = match maintenance_tls(data_dir).await {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("Wartebetrieb ohne Webserver (kein TLS-Zertifikat): {e:#}");
            return servers;
        }
    };
    for ip in addrs {
        let addr = std::net::SocketAddr::new(ip, port);
        let handle = axum_server::Handle::new();
        servers.tls_handles.push(handle.clone());
        let app = app.clone();
        let cfg = config.clone();
        servers.tasks.push(tokio::spawn(async move {
            let _ = crate::tls_server(addr, cfg)
                .handle(handle)
                .serve(app.into_make_service())
                .await;
        }));
    }
    servers
}

/// Zertifikat für den Wartebetrieb, ohne in DATA_DIR zu schreiben (die Daten werden
/// gerade gesichert oder ersetzt): TLS_CERT/TLS_KEY, sonst das vorhandene
/// selbstsignierte Zertifikat, sonst ein nur im Speicher erzeugtes.
async fn maintenance_tls(data_dir: &Path) -> anyhow::Result<axum_server::tls_rustls::RustlsConfig> {
    let cert_env = crate::appcfg::var("TLS_CERT")
        .ok()
        .filter(|s| !s.is_empty());
    let key_env = crate::appcfg::var("TLS_KEY").ok().filter(|s| !s.is_empty());
    let (cert, key) = if let (Some(c), Some(k)) = (cert_env, key_env) {
        (tokio::fs::read(c).await?, tokio::fs::read(k).await?)
    } else {
        let dir = data_dir.join("tls");
        match (
            tokio::fs::read(dir.join("selfsigned.crt")).await,
            tokio::fs::read(dir.join("selfsigned.key")).await,
        ) {
            (Ok(c), Ok(k)) => (c, k),
            _ => {
                let ck = rcgen::generate_simple_self_signed(vec![
                    "av-pilot".to_string(),
                    "localhost".to_string(),
                ])?;
                (
                    ck.cert.pem().into_bytes(),
                    ck.signing_key.serialize_pem().into_bytes(),
                )
            }
        }
    };
    Ok(axum_server::tls_rustls::RustlsConfig::from_pem(cert, key).await?)
}

fn router(phase: Shared) -> Router {
    Router::new().fallback(handle).with_state(phase)
}

/// Eine Antwort für alle Pfade, auch unter einem Basis-Pfad (`/apps/<name>/health`).
async fn handle(State(phase): State<Shared>, req: Request) -> Response {
    let p = phase.lock().map(|p| p.clone()).unwrap_or(Phase::Backup);
    let path = req.uri().path().trim_end_matches('/');
    let last = path.rsplit('/').next().unwrap_or("");
    let mut resp = if last == "health" {
        Json(serde_json::json!({"status": "ok", "phase": p.key()})).into_response()
    } else if last == "healthz" {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({"status": "preparing", "phase": p.key()})),
        )
            .into_response()
    } else if path.contains("/api/") || path.ends_with("/api") {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::RETRY_AFTER, HeaderValue::from_static("10"))],
            Json(serde_json::json!({
                "error": text_de(&p),
                "phase": p.key(),
            })),
        )
            .into_response()
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            [
                (header::RETRY_AFTER, HeaderValue::from_static("10")),
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("text/html; charset=utf-8"),
                ),
            ],
            page(&p),
        )
            .into_response()
    };
    let h = resp.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    // Keine Keep-Alive-Verbindung über das Ende des Wartebetriebs hinaus
    h.insert(header::CONNECTION, HeaderValue::from_static("close"));
    resp
}

fn text_de(p: &Phase) -> String {
    match p {
        Phase::Restore => "Wiederherstellung wird eingespielt …".into(),
        Phase::Backup => "Update wird vorbereitet, Sicherung läuft …".into(),
        Phase::Failed(e) => format!("Sicherung vor dem Update fehlgeschlagen: {e}"),
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Hinweisseite (de/en), lädt sich alle 5 s neu, solange es weitergeht.
fn page(p: &Phase) -> String {
    let (de, en, refresh) = match p {
        Phase::Restore => (
            "Wiederherstellung wird eingespielt …".to_string(),
            "Restoring backup …".to_string(),
            true,
        ),
        Phase::Backup => (
            "Update wird vorbereitet, Sicherung läuft …".to_string(),
            "Preparing update, backup in progress …".to_string(),
            true,
        ),
        Phase::Failed(e) => (
            format!(
                "Die Sicherung vor dem Update ist fehlgeschlagen: {}. AV Pilot hat die Daten \
                 nicht verändert und wartet. Speicherplatz freigeben und die App neu starten \
                 oder die automatische Sicherung mit BACKUP_AUTO=off abschalten.",
                esc(e)
            ),
            format!(
                "The backup before the update failed: {}. AV Pilot has not changed any data \
                 and is waiting. Free up storage and restart the app, or turn off the \
                 automatic backup with BACKUP_AUTO=off.",
                esc(e)
            ),
            false,
        ),
    };
    let meta = if refresh {
        "<meta http-equiv=\"refresh\" content=\"5\">"
    } else {
        ""
    };
    format!(
        "<!DOCTYPE html><html lang=\"de\"><head><meta charset=\"utf-8\">{meta}\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>AV Pilot</title><style>body{{font-family:system-ui,sans-serif;background:#0f172a;\
         color:#e2e8f0;display:flex;min-height:100vh;align-items:center;justify-content:center;\
         margin:0}}main{{max-width:36rem;padding:2rem}}h1{{font-size:1.4rem}}p{{line-height:1.5}}\
         .en{{color:#94a3b8}}</style></head><body><main id=\"avp-startgate\" data-phase=\"{key}\">\
         <h1>AV Pilot {ver}</h1><p>{de}</p><p class=\"en\">{en}</p></main></body></html>",
        key = p.key(),
        ver = env!("CARGO_PKG_VERSION"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn call(phase: Phase, path: &str) -> (StatusCode, String, Option<String>) {
        let req = Request::builder()
            .uri(path)
            .body(axum::body::Body::empty())
            .unwrap();
        let r = handle(State(Arc::new(Mutex::new(phase))), req).await;
        let st = r.status();
        let conn = r
            .headers()
            .get(header::CONNECTION)
            .map(|v| v.to_str().unwrap().to_string());
        let b = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
        (st, String::from_utf8_lossy(&b).to_string(), conn)
    }

    #[tokio::test]
    async fn health_ok_everything_else_blocked() {
        let (s, b, c) = call(Phase::Backup, "/health").await;
        assert_eq!(s, StatusCode::OK);
        assert!(b.contains("\"backup\""), "{b}");
        assert_eq!(c.as_deref(), Some("close"));
        let (s, _, _) = call(Phase::Backup, "/apps/av-pilot/health").await;
        assert_eq!(s, StatusCode::OK);
        let (s, b, _) = call(Phase::Backup, "/healthz").await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        assert!(b.contains("preparing"));
        let (s, b, _) = call(Phase::Backup, "/api/auth/login").await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        assert!(b.contains("Sicherung läuft"), "{b}");
        let (s, b, _) = call(Phase::Restore, "/").await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        assert!(
            b.contains("Wiederherstellung") && b.contains("refresh"),
            "{b}"
        );
    }

    #[tokio::test]
    async fn failure_shown_escaped_without_refresh() {
        let (s, b, _) = call(Phase::Failed("kein <Platz>".into()), "/").await;
        assert_eq!(s, StatusCode::SERVICE_UNAVAILABLE);
        assert!(
            b.contains("kein &lt;Platz&gt;") && !b.contains("<Platz>"),
            "{b}"
        );
        assert!(!b.contains("http-equiv=\"refresh\""));
        let (s, b, _) = call(Phase::Failed("x".into()), "/health").await;
        assert_eq!(s, StatusCode::OK, "Lebendprüfung bleibt ok, kein Neustart");
        assert!(b.contains("backup-failed"));
    }
}
