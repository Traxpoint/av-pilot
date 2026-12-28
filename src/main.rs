mod alerts;
mod api;
mod appcfg;
mod apphub;
mod applog;
mod audit;
mod auth;
mod av;
mod avmore;
mod avvar;
mod backup;
mod ca;
mod customstd;
mod demo;
mod desktop;
mod devapi;
mod devices;
mod discovery;
mod forward;
mod fsutil;
mod fwjobs;
mod fwsvc;
mod health;
mod healthcheck;
mod hostkeys;
mod https_redirect;
mod inventory;
mod macros;
mod manuals;
mod metrics;
mod models;
mod monitoring;
mod netif;
mod notify;
mod oidc;
mod pace;
mod peer;
mod platforms;
mod ports;
mod rdp;
mod rng;
mod setup;
mod sftp_ops;
mod sftp_server;
mod siem;
mod snmp;
mod ssh_client;
mod sshca;
mod startgate;
mod state;
mod statusboard;
mod statuswidgets;
mod streams;
mod sync;
mod telnet;
mod terminal;
mod tftp;
mod trapmail;
mod vault;
mod vnc;
mod ws_desktop;

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use include_dir::{include_dir, Dir};
use tracing_subscriber::EnvFilter;

use crate::state::AppState;

// Statisches musl-Binary (Container-Image): mimalloc statt des musl-Allokators
#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

static STATIC_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/static");

/// Legt den rustls-Krypto-Provider prozessweit fest. Ohne diesen Aufruf
/// bricht jeder TLS-Aufbau ab, der den Standard-Provider nutzt (u. a. RDP über
/// ironrdp-tls): Seit dem SFTP-Server (russh) sind sowohl `aws-lc-rs` als auch
/// `ring` einkompiliert, und rustls kann dann nicht selbst wählen.
// rustls ≥ 0.23.48 markiert den ring-Provider als veraltet (keine Post-Quanten-Verfahren).
// Bewusst weiter ring: aws-lc-rs bräuchte cmake/NASM im Build und lief mit IronRDP schon
// einmal doppelt installiert (v1.27.6).
#[allow(deprecated)]
fn install_crypto_provider() {
    // Fehler heißt nur: ist bereits installiert.
    let _ = rustls::crypto::ring::default_provider().install_default();
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    install_crypto_provider();
    fsutil::private_umask();
    // `av-pilot healthcheck`: Lebendprüfung für den Docker-HEALTHCHECK (ohne curl/Shell im Image)
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        std::process::exit(healthcheck::run().await);
    }
    // Windows-Neustart (backup::restart_now) startet einen neuen Prozess, bevor der
    // alte beendet ist: kurz warten, bis dieser Ports und Dateien freigegeben hat
    // (die Variable bleibt gesetzt: Umgebungsvariablen ändert man nicht, während
    // andere Threads laufen; sie wird nur hier gelesen)
    if std::env::var_os("AVPILOT_RESTARTED").is_some() {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
    let data_dir = std::env::var("DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data"));
    // Admin-Menü-Werte (app-settings.json) vor allem anderen laden: Sie haben Vorrang
    // vor den Umgebungsvariablen, alle Module lesen über appcfg::var
    appcfg::init(&data_dir);
    {
        use tracing_subscriber::layer::SubscriberExt;
        use tracing_subscriber::util::SubscriberInitExt;
        use tracing_subscriber::Layer;
        // Konsole wie bisher (RUST_LOG); zusätzlich App-Log (eigener Filter:
        // App-Module ab debug, Bibliotheken ab warn – Feinfilter im Layer)
        let console = appcfg::var("RUST_LOG")
            .ok()
            .and_then(|f| EnvFilter::try_new(f).ok())
            .unwrap_or_else(|| EnvFilter::new("info"));
        tracing_subscriber::registry()
            .with(tracing_subscriber::fmt::layer().with_filter(console))
            .with(applog::TracingLayer.with_filter(EnvFilter::new("warn,av_pilot=debug")))
            .init();
    }

    health::install_panic_hook();
    // Vorgemerkte Wiederherstellung einspielen und bei einem Versionswechsel den alten
    // Stand sichern – vor allem anderen, damit noch kein Modul Daten gelesen/migriert hat
    // Dauert das länger, antwortet solange ein Wartebetrieb auf dem Port (/health = ok)
    // Freie Ports prüfen, bevor irgendein Dienst bindet (auch der Wartebetrieb)
    ports::init(&data_dir);
    let backup_report = startgate::run(&data_dir).await;
    // Nach einer eingespielten Wiederherstellung gelten deren Admin-Menü-Werte
    appcfg::init(&data_dir);
    let guard_msg = appcfg::arm_guard(&data_dir);
    // … und deren Ports (nach einer Rücknahme durch den Guard); der Wartebetrieb hat
    // seine Ports wieder freigegeben
    ports::init(&data_dir);
    // App-Log vor allem anderen starten, damit auch Startmeldungen erfasst werden
    applog::init(&data_dir);
    applog::app(
        applog::Level::Info,
        "system",
        "app.start",
        &format!("AV Pilot {} gestartet", env!("CARGO_PKG_VERSION")),
        None,
    );
    for m in &backup_report.infos {
        tracing::info!("{m}");
        applog::app(applog::Level::Info, "system", "backup.startup", m, None);
    }
    for m in &backup_report.warnings {
        tracing::warn!("{m}");
        applog::app(applog::Level::Warn, "system", "backup.startup", m, None);
    }
    if let Some(m) = &guard_msg {
        tracing::warn!("{m}");
        applog::app(applog::Level::Warn, "system", "appconfig.guard", m, None);
    }
    applog::spawn_maintenance();
    let state = AppState::load(data_dir)?;
    tracing::info!("Datenverzeichnis: {}", state.data_dir.display());
    if state.auth.open_access() {
        tracing::warn!("Kein Benutzer konfiguriert – offener Zugriff (nur zur Ersteinrichtung; Standardnutzer admin/password wird angelegt)");
    } else {
        tracing::info!(
            "Anmeldung erforderlich (Standardnutzer admin/password oder eingerichtete Benutzer)"
        );
    }

    // Legacy-Verbindungen (Klartext, ohne Besitzer) absichern
    api::migrate_legacy_connections(&state);
    // Daten sind geladen und migriert: Datenstand = laufende Version
    backup::mark_version(&state.data_dir);
    forward::autostart(&state);

    // DSGVO-Speicherbegrenzung: Audit-Retention (Default 90 Tage, 0 = deaktiviert)
    let retention_days: i64 = crate::appcfg::var("AUDIT_RETENTION_DAYS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(90);
    if retention_days > 0 {
        let st = state.clone();
        audit::purge_older_than(&st.data_dir, retention_days);
        health::supervise("audit-retention", None, move || {
            let st = st.clone();
            async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                    let dir = st.data_dir.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        audit::purge_older_than(&dir, retention_days)
                    })
                    .await;
                }
            }
        });
    }

    // Firmware-Download-Dienste (TFTP/SFTP, read-only): per TFTP_SERVER/SFTP_SERVER=on
    // fest an, sonst wie zuletzt in der Firmware-Ablage gewählt (data/firmware_services.json)
    fwsvc::init(state.clone()).await;
    // Firmware-Installationen (Aufträge, Planer)
    fwjobs::init(state.clone());
    statusboard::init(&state.data_dir);

    // SNMP: Hintergrund-Abfrage der Geräte + Trap-Empfänger (Default an, udp/1162,
    // da der Container ohne Root läuft; SNMP_TRAP=off schaltet ab)
    devices::spawn_db_flush(state.clone());
    devices::spawn_poller(state.clone());
    devices::spawn_maintenance(state.clone());
    if !crate::appcfg::var("SNMP_TRAP")
        .map(|v| v.eq_ignore_ascii_case("off") || v == "0")
        .unwrap_or(false)
    {
        let trap_port = ports::get(ports::Svc::Trap);
        let addrs = listen_addrs("SNMP_TRAP_LISTEN_ADDR");
        health::set_traps_expected(addrs.len());
        for ip in addrs {
            let st = state.clone();
            // Supervisor: Neustart nach Panic; serve_traps versucht ein gescheitertes
            // Binden selbst alle 30 s erneut (z. B. Schnittstelle nach dem Booten noch nicht da)
            health::supervise("trap-receiver", None, move || {
                devices::serve_traps(st.clone(), (ip, trap_port).into())
            });
        }
    }
    health::spawn(state.clone());
    ca::spawn_renewal(state.clone());
    notify::spawn(state.clone());
    // Handbücher: ein Download zur Zeit, bandbreitenbegrenzt, niedrige Priorität
    manuals::spawn(state.clone());
    peer::init(&state);
    peer::spawn(state.clone());

    // Geänderte Netzwerk-Einstellungen: ohne Bestätigung nach Frist zurück
    appcfg::spawn_guard(state.clone());

    // Info-Datei align-app.json (ALIGN_HOST_DIR)
    apphub::write_align_info(state.auth.default_login_user());
    let base = apphub::base_path();
    if !base.is_empty() {
        tracing::info!("Basis-Pfad der Oberfläche: {base}/");
    }
    if apphub::bridge_mode() {
        tracing::warn!(
            "Container ohne Host-Netz erkannt (NETWORK_MODE=auto): Multicast-Erkennung und \
             Dienste je Netzwerkkarte sind eingeschränkt"
        );
    }

    let app = build_router(state.clone());
    let port = ports::get(ports::Svc::Web);
    let mode = crate::appcfg::var("TLS_MODE")
        .unwrap_or_else(|_| "https".to_string())
        .to_ascii_lowercase();

    // Multi-LAN: optionale Adressliste (WEB_LISTEN_ADDRS, leer = 0.0.0.0)
    let addrs = listen_addrs("WEB_LISTEN_ADDRS");
    // Adresse für den Menüeintrag der Linux-Pakete (AVPILOT_URL_FILE)
    {
        let tls_port = ports::get(ports::Svc::Tls);
        apphub::write_url_file(&apphub::local_url(&mode, port, tls_port, &addrs));
    }
    // Server bis zum Signal (SIGTERM bei docker stop/Update, SIGINT); dann geordnet beenden
    let serve = async {
        match mode.as_str() {
            "off" => {
                let mut handles = Vec::new();
                for ip in addrs {
                    match tokio::net::TcpListener::bind((ip, port)).await {
                        Ok(listener) => {
                            tracing::info!(
                                "AV Pilot läuft auf http://{ip}:{port} (TLS deaktiviert)"
                            );
                            let app_http = app.clone();
                            let addr = std::net::SocketAddr::new(ip, port);
                            handles.push(tokio::spawn(async move {
                                server_result(
                                    addr,
                                    axum::serve(
                                        listener,
                                        app_http.into_make_service_with_connect_info::<std::net::SocketAddr>(),
                                    )
                                    .await,
                                )
                            }));
                        }
                        Err(e) => {
                            let _ = server_result(std::net::SocketAddr::new(ip, port), Err(e));
                        }
                    }
                }
                if handles.is_empty() {
                    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
                    tracing::warn!(
                        "Keine konfigurierte Adresse nutzbar – Fallback auf 0.0.0.0:{port}"
                    );
                    axum::serve(
                        listener,
                        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
                    )
                    .await?;
                } else {
                    wait_servers(handles).await?;
                }
            }
            "both" => {
                for ip in addrs.clone() {
                    match tokio::net::TcpListener::bind((ip, port)).await {
                        Ok(listener) => {
                            tracing::info!("AV Pilot läuft auf http://{ip}:{port} (HTTP)");
                            let app_http = app.clone();
                            let addr = std::net::SocketAddr::new(ip, port);
                            tokio::spawn(async move {
                                let _ = server_result(
                                    addr,
                                    axum::serve(
                                        listener,
                                        app_http.into_make_service_with_connect_info::<std::net::SocketAddr>(),
                                    )
                                    .await,
                                );
                            });
                        }
                        Err(e) => {
                            let _ = server_result(std::net::SocketAddr::new(ip, port), Err(e));
                        }
                    }
                }
                let config = tls_config(&state).await?;
                let tls_port = ports::get(ports::Svc::Tls);
                let mut handles = Vec::new();
                for ip in addrs {
                    let addr = std::net::SocketAddr::new(ip, tls_port);
                    tracing::info!("AV Pilot läuft auf https://{addr} (HTTPS)");
                    let app_https = app.clone();
                    let cfg = config.clone();
                    handles.push(tokio::spawn(async move {
                        server_result(
                            addr,
                            tls_server(addr, cfg)
                                .serve(
                                    app_https
                                        .into_make_service_with_connect_info::<std::net::SocketAddr>(),
                                )
                                .await,
                        )
                    }));
                }
                wait_servers(handles).await?;
            }
            _ => {
                // Standard: HTTPS auf PORT
                let config = tls_config(&state).await?;
                let mut handles = Vec::new();
                for ip in addrs {
                    let addr = std::net::SocketAddr::new(ip, port);
                    let app_https = app.clone();
                    let cfg = config.clone();
                    handles.push(tokio::spawn(async move {
                        server_result(
                            addr,
                            tls_server(addr, cfg)
                                .serve(
                                    app_https
                                        .into_make_service_with_connect_info::<std::net::SocketAddr>(),
                                )
                                .await,
                        )
                    }));
                }
                if handles.is_empty() {
                    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
                    tracing::warn!("Keine konfigurierte Adresse nutzbar – Fallback auf {addr}");
                    tls_server(addr, config)
                        .serve(app.into_make_service_with_connect_info::<std::net::SocketAddr>())
                        .await?;
                } else {
                    wait_servers(handles).await?;
                }
            }
        }
        anyhow::Ok(())
    };
    tokio::select! {
        r = serve => {
            // Webserver läuft mit geänderten Netzwerk-Einstellungen nicht: alte Werte
            // zurückholen und sofort neu starten, statt ausgesperrt zu bleiben
            if let Err(e) = &r {
                tracing::error!("Webserver: {e:#}");
            }
            if appcfg::revert_on_start_failure(&state.data_dir) {
                health::shutdown(&state);
                backup::restart_now();
            }
            r?
        }
        _ = health::wait_for_signal() => {
            // Partner zuerst informieren, damit er sofort alle Benachrichtigungen übernimmt
            peer::leave(&state).await;
            health::shutdown(&state)
        }
    }
    Ok(())
}

/// Ergebnis eines Webserver-Tasks: Fehler sofort ins Log (auch wenn andere Adressen
/// weiterlaufen), mit Hinweis bei belegtem Port.
fn server_result(addr: std::net::SocketAddr, r: std::io::Result<()>) -> Result<(), String> {
    let msg = match r {
        Ok(()) => format!("Webserver {addr} unerwartet beendet"),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => format!(
            "Webserver {addr}: Port {} ist von einem anderen Programm belegt ({e}). \
             Anderen Port einstellen (PORT/TLS_PORT) oder die automatische Portwahl \
             einschalten (PORT_AUTO=on)",
            addr.port()
        ),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => format!(
            "Webserver {addr}: Port {} braucht Administratorrechte ({e}). Port ab 1024 \
             einstellen oder die automatische Portwahl einschalten (PORT_AUTO=on)",
            addr.port()
        ),
        Err(e) => format!("Webserver {addr}: {e}"),
    };
    tracing::error!("{msg}");
    applog::app(applog::Level::Error, "system", "web.fail", &msg, None);
    Err(msg)
}

/// Auf alle Webserver-Tasks warten. Sie enden nur bei einem Fehler: Endet der letzte,
/// ist die Oberfläche nicht mehr erreichbar – dann mit Fehler beenden (Exit-Code ≠ 0),
/// damit systemd/Docker das sehen und die Meldung im Log steht.
async fn wait_servers(
    handles: Vec<tokio::task::JoinHandle<Result<(), String>>>,
) -> anyhow::Result<()> {
    let mut errors = Vec::new();
    for r in futures_util::future::join_all(handles).await {
        match r {
            Ok(Ok(())) => {}
            Ok(Err(e)) => errors.push(e),
            Err(e) => errors.push(format!("Webserver-Task: {e}")),
        }
    }
    if errors.is_empty() {
        errors.push("Webserver beendet".into());
    }
    anyhow::bail!("{}", errors.join("; "))
}

/// HTTPS-Server mit HTTP→HTTPS-Umleitung auf demselben Port: Klartext-HTTP
/// wird vor dem TLS-Handshake erkannt und per 301 auf https:// umgeleitet.
fn tls_server(
    addr: std::net::SocketAddr,
    config: axum_server::tls_rustls::RustlsConfig,
) -> axum_server::Server<
    std::net::SocketAddr,
    axum_server::tls_rustls::RustlsAcceptor<https_redirect::RedirectAcceptor>,
> {
    let acceptor = axum_server::tls_rustls::RustlsAcceptor::new(config)
        .acceptor(https_redirect::RedirectAcceptor);
    axum_server::bind(addr).acceptor(acceptor)
}

/// Adressliste aus Env (kommagetrennte IPs; leer = 0.0.0.0).
pub(crate) fn listen_addrs(var: &str) -> Vec<std::net::IpAddr> {
    let addrs: Vec<std::net::IpAddr> = crate::appcfg::var(var)
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    if addrs.is_empty() {
        vec![std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)]
    } else {
        addrs
    }
}

/// Gültigkeit des selbstsignierten Zertifikats in Tagen (10 Jahre).
const SELF_SIGNED_VALID_DAYS: i64 = 3650;
/// Alter in Tagen, ab dem es beim Start erneuert wird (9 Jahre).
const SELF_SIGNED_RENEW_DAYS: u64 = 3285;

/// Zertifikat laden (TLS_CERT/TLS_KEY) oder selbstsigniertes erzeugen. Die Konfiguration
/// wird gemerkt, damit ein Zertifikat der eigenen CA ohne Neustart nachgeladen werden kann.
async fn tls_config(state: &AppState) -> anyhow::Result<axum_server::tls_rustls::RustlsConfig> {
    let (cert, key) = tls_material(state).await?;
    let cfg = axum_server::tls_rustls::RustlsConfig::from_pem(cert, key).await?;
    ca::remember_tls(cfg.clone());
    Ok(cfg)
}

/// Zertifikat + Schlüssel der Weboberfläche: TLS_CERT/TLS_KEY, sonst eigene CA (wenn
/// eingeschaltet), sonst selbstsigniert.
pub(crate) async fn tls_material(state: &AppState) -> anyhow::Result<(Vec<u8>, Vec<u8>)> {
    let cert_env = crate::appcfg::var("TLS_CERT")
        .ok()
        .filter(|s| !s.is_empty());
    let key_env = crate::appcfg::var("TLS_KEY").ok().filter(|s| !s.is_empty());
    if let (Some(c), Some(k)) = (cert_env, key_env) {
        return Ok((tokio::fs::read(c).await?, tokio::fs::read(k).await?));
    }
    let dd = state.data_dir.clone();
    let from_ca =
        tokio::task::spawn_blocking(move || ca::app_material(&dd, &self_signed_names())).await?;
    match from_ca {
        Ok(Some(m)) => return Ok(m),
        Ok(None) => {}
        Err(e) => tracing::warn!(
            "Zertifikat der eigenen CA nicht verfügbar, nutze selbstsigniertes: {e:#}"
        ),
    }
    self_signed(state).await
}

/// Namen für das selbstsignierte Zertifikat (sortiert, ohne Doppelte).
fn self_signed_names() -> Vec<String> {
    let mut v: Vec<String> = vec![
        "av-pilot".into(),
        "localhost".into(),
        "127.0.0.1".into(),
        "::1".into(),
    ];
    if let Ok(h) = std::fs::read_to_string("/etc/hostname") {
        v.push(h.trim().to_string());
    }
    for n in netif::list() {
        if let Ok(ip) = n.addr.parse::<std::net::IpAddr>() {
            let link_local =
                matches!(ip, std::net::IpAddr::V6(v6) if (v6.segments()[0] & 0xffc0) == 0xfe80);
            if !ip.is_loopback() && !ip.is_unspecified() && !link_local {
                v.push(ip.to_string());
            }
        }
    }
    v.extend(
        crate::appcfg::var("PUBLIC_HOSTS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string()),
    );
    // IP-Adressen oder Hostnamen (PUBLIC_HOSTS mit Port, z. B. host:8080, nur ohne Port)
    let v: Vec<String> = v
        .into_iter()
        .map(|s| {
            if s.parse::<std::net::IpAddr>().is_err() {
                s.split(':').next().unwrap_or("").to_string()
            } else {
                s
            }
        })
        .collect();
    let mut v: Vec<String> = v
        .into_iter()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 253
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Erzeugt ein selbstsigniertes Zertifikat in DATA_DIR/tls/ (neu, wenn sich die Namen ändern).
async fn self_signed(state: &AppState) -> anyhow::Result<(Vec<u8>, Vec<u8>)> {
    let dir = state.data_dir.join("tls");
    tokio::fs::create_dir_all(&dir).await?;
    let crt_path = dir.join("selfsigned.crt");
    let key_path = dir.join("selfsigned.key");
    let sans_path = dir.join("selfsigned.sans");
    // Namen/Adressen, unter denen die Oberfläche erreichbar ist: neben localhost auch die
    // LAN-Adressen der Schnittstellen und PUBLIC_HOSTS (sonst meldet der Browser zusätzlich
    // „falscher Name“). Ändern sie sich (DHCP, neue Schnittstelle), wird neu erzeugt.
    let sans = self_signed_names();
    let sans_text = sans.join("\n");
    let stale = std::fs::read_to_string(&sans_path)
        .map(|t| t != sans_text)
        .unwrap_or(true);
    // Laufzeit begrenzt (10 Jahre); nach 9 Jahren wird beim Start neu erzeugt
    let aged = std::fs::metadata(&crt_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|d| d.as_secs() > SELF_SIGNED_RENEW_DAYS * 86_400)
        .unwrap_or(false);
    if !crt_path.exists() || !key_path.exists() || stale || aged {
        tracing::info!(
            "Erzeuge selbstsigniertes TLS-Zertifikat in {} für {}",
            dir.display(),
            sans.join(", ")
        );
        let mut params = rcgen::CertificateParams::new(Vec::<String>::new())?;
        for n in &sans {
            match n.parse::<std::net::IpAddr>() {
                Ok(ip) => params.subject_alt_names.push(rcgen::SanType::IpAddress(ip)),
                Err(_) => match n.as_str().try_into() {
                    Ok(dns) => params.subject_alt_names.push(rcgen::SanType::DnsName(dns)),
                    Err(e) => tracing::warn!("Name {n} nicht ins Zertifikat übernommen: {e}"),
                },
            }
        }
        // Gültigkeit ab gestern für 10 Jahre. Steht die Uhr offensichtlich falsch
        // (Gerät ohne Zeitquelle), bleibt der weite Vorgabe-Zeitraum der Bibliothek,
        // damit das Zertifikat nach dem Stellen der Uhr nicht als abgelaufen gilt.
        let now = time::OffsetDateTime::now_utc();
        if now.year() >= 2026 {
            params.not_before = now - time::Duration::days(1);
            params.not_after = now + time::Duration::days(SELF_SIGNED_VALID_DAYS);
        }
        let key_pair = rcgen::KeyPair::generate()?;
        let cert = params.self_signed(&key_pair)?;
        crate::fsutil::atomic_write(&key_path, key_pair.serialize_pem().as_bytes())?;
        crate::fsutil::atomic_write(&crt_path, cert.pem().as_bytes())?;
        crate::fsutil::atomic_write(&sans_path, sans_text.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600));
        }
    }
    Ok((
        tokio::fs::read(crt_path).await?,
        tokio::fs::read(key_path).await?,
    ))
}

/// Standard-Body-Limit für alle Routen (JSON-API, auch der öffentliche Login):
/// ohne Anmeldung soll niemand große Bodies in den Speicher schieben können.
const DEFAULT_BODY_LIMIT: usize = 1024 * 1024;
/// Limit für SFTP- und Firmware-Uploads (nur angemeldet; Firmware nur Admins).
const UPLOAD_BODY_LIMIT: usize = 512 * 1024 * 1024;
/// Obergrenze für gestreamte Uploads (Firmware, SFTP); DefaultBodyLimit greift dort nicht.
pub const FIRMWARE_MAX_BYTES: u64 = UPLOAD_BODY_LIMIT as u64;

fn build_router(state: Arc<AppState>) -> Router {
    // Basis-Pfad (BASE_PATH / X-Forwarded-Prefix) vor dem Routing
    // abschneiden: die eigentlichen Routen kennen nur Pfade ab „/“
    Router::new()
        .fallback_service(app_routes(state))
        .layer(middleware::from_fn(apphub::strip_prefix_mw))
}

fn app_routes(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/auth/status", get(api::auth_status))
        .route("/api/auth/login", post(api::auth_login))
        .route("/api/auth/logout", post(api::auth_logout))
        .route("/api/auth/unlock", post(api::auth_unlock))
        .route("/api/auth/password", post(api::auth_change_password))
        .route("/api/auth/prefs", put(api::auth_set_prefs))
        .route("/api/auth/totp/begin", post(api::totp_begin))
        .route("/api/auth/totp/enable", post(api::totp_enable))
        .route("/api/auth/totp/disable", post(api::totp_disable))
        .route("/api/users", get(api::list_users).post(api::create_user))
        .route(
            "/api/users/{id}",
            put(api::update_user).delete(api::delete_user),
        )
        .route("/api/users/{id}/password", post(api::admin_set_password))
        .route(
            "/api/users/{id}/password/delete",
            post(api::admin_delete_password),
        )
        .route(
            "/api/users/{id}/totp/disable",
            post(api::admin_disable_totp),
        )
        .route(
            "/api/user-groups",
            get(api::list_user_groups).post(api::create_user_group),
        )
        .route(
            "/api/user-groups/{id}",
            put(api::update_user_group).delete(api::delete_user_group),
        )
        .route(
            "/api/ldap/config",
            get(api::get_ldap_config).put(api::put_ldap_config),
        )
        .route("/api/ldap/test", post(api::test_ldap_config))
        .route("/api/state", get(api::get_state))
        .route("/api/forwards", get(api::get_forwards))
        .route("/api/groups", post(api::create_group))
        .route(
            "/api/groups/{id}",
            put(api::update_group).delete(api::delete_group),
        )
        .route("/api/connections", post(api::create_connection))
        .route(
            "/api/connections/{id}",
            get(api::get_connection)
                .put(api::update_connection)
                .delete(api::delete_connection),
        )
        .route("/api/connections/{id}/test", post(api::test_connection))
        .route("/api/connections/{id}/install-key", post(api::install_key))
        .route(
            "/api/connections/{id}/hostkey",
            get(api::get_hostkey).delete(api::forget_hostkey),
        )
        .route(
            "/api/connections/{cid}/forwards/{fid}/start",
            post(api::start_forward),
        )
        .route(
            "/api/connections/{cid}/forwards/{fid}/stop",
            post(api::stop_forward),
        )
        .route("/api/keys/generate", post(api::generate_key))
        // Import-Endpunkte mit eigenem, kleinem Body-Limit am MethodRouter
        // (größer als das globale 1-MB-Limit, kleiner als Uploads).
        .route(
            "/api/keys/import",
            post(api::import_key).layer(DefaultBodyLimit::max(1024 * 1024)),
        )
        .route("/api/keys/{id}", delete(api::delete_key))
        .route(
            "/api/ca",
            get(ca::api_status)
                .post(ca::api_create)
                .delete(ca::api_delete),
        )
        .route("/api/ca/intermediate", post(ca::api_renew))
        .route("/api/ca/issued/{serial}/revoke", post(ca::api_revoke))
        .route("/api/ca/revoke-ca", post(ca::api_revoke_ca))
        .route("/api/ca/root-crl", post(ca::api_root_crl))
        .route("/api/ca/import/csr", post(ca::api_import_csr))
        .route("/api/ca/import", post(ca::api_import))
        .route("/api/ca/backup", post(ca::api_backup))
        .route("/api/ca/restore", post(ca::api_restore))
        .route("/api/ca/partner", post(ca::api_partner))
        .route("/api/ca/settings", put(ca::api_settings))
        .route("/api/ca/issue", post(ca::api_issue))
        .route("/api/ca/sign", post(ca::api_sign))
        .route(
            "/api/ca/issued/{serial}",
            get(ca::api_issued_download).delete(ca::api_issued_remove),
        )
        .route(
            "/api/sshca",
            get(sshca::api_status)
                .post(sshca::api_create)
                .delete(sshca::api_delete),
        )
        .route("/api/sshca/settings", put(sshca::api_settings))
        .route("/api/sshca/user-cert", post(sshca::api_user_cert))
        .route("/api/sshca/setup", post(sshca::api_setup))
        .route("/api/sshca/issued/{serial}/revoke", post(sshca::api_revoke))
        .route("/ssh-ca/{name}", get(sshca::public_file))
        // Lizenz- und Urheberhinweise der enthaltenen Fremdkomponenten (öffentlich, wie LICENSE)
        .route("/third-party-licenses.txt", get(third_party_licenses))
        .route("/ca.crt", get(ca::public_root))
        .route("/ca.der", get(ca::public_root))
        .route("/ca.crl", get(ca::public_crl))
        .route("/ca/crl/{name}", get(ca::public_crl_named))
        .route("/api/export", get(api::export_connections))
        .route(
            "/api/import/archive",
            post(api::import_archive).layer(DefaultBodyLimit::max(10 * 1024 * 1024)),
        )
        .route(
            "/api/archives",
            get(api::list_archives).post(api::create_archive),
        )
        .route(
            "/api/archives/{name}",
            get(api::download_archive).delete(api::delete_archive),
        )
        .route("/api/archives/{name}/restore", post(api::restore_archive))
        .route(
            "/api/backups",
            get(backup::api_list).post(backup::api_create),
        )
        .route(
            "/api/backups/upload",
            axum::routing::put(backup::api_upload).layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/backups/{name}",
            get(backup::api_download).delete(backup::api_delete),
        )
        .route("/api/backups/{name}/copy", post(backup::api_copy))
        .route("/api/backups/{name}/restore", post(backup::api_restore))
        // Einrichtungsassistent für Admins (seit v1.82)
        .route("/api/setup", get(setup::api_get).put(setup::api_put))
        // Admin-Menü „Einstellungen“ (seit v1.59)
        .route("/api/appconfig", get(appcfg::api_get).put(appcfg::api_put))
        .route("/api/appconfig/restart", post(appcfg::api_restart))
        .route("/api/appconfig/confirm", post(appcfg::api_confirm))
        .route("/api/appconfig/revert", post(appcfg::api_revert))
        // Handbücher & Datenblätter (seit v1.58)
        .route(
            "/api/manuals",
            get(manuals::api_list).post(manuals::api_add),
        )
        .route(
            "/api/manuals/upload",
            axum::routing::put(manuals::api_upload).layer(DefaultBodyLimit::disable()),
        )
        .route(
            "/api/manuals/settings",
            get(manuals::api_get_settings).put(manuals::api_put_settings),
        )
        .route("/api/manuals/retry", post(manuals::api_retry_all))
        .route(
            "/api/manuals/{id}",
            axum::routing::delete(manuals::api_delete),
        )
        .route("/api/manuals/{id}/retry", post(manuals::api_retry))
        .route("/api/manuals/{id}/file", get(manuals::api_file))
        .route("/api/sftp/{id}/list", get(sftp_ops::sftp_list))
        .route("/api/sftp/{id}/download", get(sftp_ops::sftp_download))
        // Große Uploads nur hier (SFTP, Firmware); global gilt ein kleines Limit
        .route(
            "/api/sftp/{id}/upload",
            put(sftp_ops::sftp_upload).layer(DefaultBodyLimit::max(UPLOAD_BODY_LIMIT)),
        )
        .route("/api/sftp/{id}/mkdir", post(sftp_ops::sftp_mkdir))
        .route("/api/sftp/{id}/rename", post(sftp_ops::sftp_rename))
        .route("/api/sftp/{id}/delete", delete(sftp_ops::sftp_delete))
        .route(
            "/api/snippets",
            get(api::list_snippets).post(api::create_snippet),
        )
        .route(
            "/api/snippets/{id}",
            put(api::update_snippet).delete(api::delete_snippet),
        )
        .route("/api/snippets/import", post(api::import_snippets))
        .route("/api/snippets/export", post(api::export_snippets))
        .route("/api/snippets/folders", post(api::snippet_folders))
        .route("/api/user-export", get(api::user_export))
        .route(
            "/api/firmware",
            get(api::list_firmware)
                .put(api::upload_firmware)
                .layer(DefaultBodyLimit::max(UPLOAD_BODY_LIMIT)),
        )
        .route("/api/firmware/servers", get(api::firmware_servers))
        .route("/api/firmware/services", post(api::set_firmware_service))
        .route("/api/firmware/{id}/download", get(api::download_firmware))
        .route(
            "/api/firmware/{id}/current",
            post(api::set_firmware_current),
        )
        .route("/api/firmware/{id}", delete(api::delete_firmware))
        .route(
            "/api/firmware/install",
            get(fwjobs::api_overview).post(fwjobs::api_plan),
        )
        .route("/api/firmware/install/export", get(fwjobs::api_export))
        .route("/api/firmware/install/{id}", get(fwjobs::api_job))
        .route("/api/firmware/install/{id}/log", get(fwjobs::api_job_log))
        .route(
            "/api/firmware/install/{id}/cancel",
            post(fwjobs::api_cancel),
        )
        .route("/api/firmware/install/{id}/retry", post(fwjobs::api_retry))
        .route("/api/firmware/templates", post(fwjobs::api_save_template))
        .route(
            "/api/firmware/templates/{id}",
            delete(fwjobs::api_delete_template),
        )
        .route("/fwdl/{token}/{file}", get(fwjobs::public_download))
        .route("/api/multiexec", post(api::multiexec))
        .route("/api/netifs", get(api::list_netifs))
        .route("/api/discovery/scan", post(api::discovery_scan))
        .route(
            "/api/devices",
            get(devices::list_devices).post(devices::create_device),
        )
        .route(
            "/api/av/custom",
            get(devices::list_custom_standards).post(devices::create_custom_standard),
        )
        .route("/api/av/custom/test", post(devices::test_custom_standard))
        .route(
            "/api/av/custom/{id}",
            put(devices::update_custom_standard).delete(devices::delete_custom_standard),
        )
        .route("/api/devices/import", post(devices::import_devices))
        .route("/api/devapi/targets", get(devapi::list_targets))
        .route("/api/devapi/exec", post(devapi::exec))
        .route("/api/devapi/{id}", put(devapi::update))
        .route("/api/devapi/{id}/test", post(devapi::test))
        .route("/api/devapi/{id}/setup", post(devapi::setup))
        .route("/api/devapi/{id}/cert", delete(devapi::forget_cert))
        .route("/api/devapi/{id}/device-setup", post(devapi::device_setup))
        .route("/api/demo", get(demo::list))
        .route("/api/demo/{id}/load", post(demo::load))
        .route("/api/demo/{id}/remove", post(demo::remove_api))
        .route(
            "/api/devices/{id}",
            get(devices::get_device)
                .put(devices::update_device)
                .delete(devices::delete_device),
        )
        .route("/api/devices/{id}/poll", post(devices::poll_device_now))
        .route(
            "/api/devices/{id}/streams",
            get(streams::api_list).post(streams::api_add),
        )
        .route("/api/devices/{id}/streams/scan", post(streams::api_scan))
        .route(
            "/api/devices/{id}/streams/{sid}",
            delete(streams::api_delete),
        )
        .route(
            "/api/devices/{id}/streams/{sid}/file",
            get(streams::api_file),
        )
        .route("/api/player-helper/{os}", get(streams::api_helper))
        .route("/api/devices/{id}/history", get(devices::device_history))
        .route(
            "/api/devices/{id}/availability",
            get(devices::device_availability),
        )
        .route("/api/monitoring", get(devices::monitoring_stats))
        .route(
            "/api/monitoring/maintain",
            post(devices::monitoring_maintain),
        )
        .route(
            "/api/snmp/traps",
            get(devices::list_traps).delete(devices::clear_traps),
        )
        .route("/api/snmp/settings", put(devices::update_settings))
        .route("/api/snmp/mail/test", post(devices::test_mail))
        .route("/api/alerts", get(alerts::list_alerts))
        .route("/api/alerts/summary", get(alerts::alert_summary))
        .route("/api/status/overview", get(statusboard::overview))
        .route(
            "/api/status/displays",
            get(statusboard::list_displays).post(statusboard::create_display),
        )
        .route(
            "/api/status/displays/{id}",
            put(statusboard::update_display).delete(statusboard::delete_display),
        )
        .route(
            "/api/status/displays/{id}/renew",
            post(statusboard::renew_display),
        )
        .route(
            "/api/status/networks/{iface}",
            put(statusboard::set_network),
        )
        .route(
            "/api/alerts/config",
            get(alerts::get_config).put(alerts::put_config),
        )
        .route("/api/alerts/{id}/ack", post(alerts::ack_alert))
        .route("/api/devices/{id}/metrics", get(alerts::device_metrics))
        .route(
            "/api/mail/smtp",
            get(devices::get_smtp).put(devices::update_smtp),
        )
        .route("/api/mail/test", post(devices::test_mail))
        .route(
            "/api/notify",
            get(notify::get_settings).put(notify::put_settings),
        )
        .route("/api/notify/test", post(notify::test))
        .route("/api/notify/outbox", get(notify::outbox))
        // Active-Active-Partner: ohne Sitzung, Handler prüfen die HMAC-Signatur selbst
        .route("/api/peer/heartbeat", post(peer::api_heartbeat))
        .route("/api/peer/config", get(peer::api_config))
        .route("/api/peer/ack", post(peer::api_ack))
        .route("/api/peer/trap", post(peer::api_trap))
        .route("/api/peer/ca", get(peer::api_ca_state))
        .route("/api/peer/ca/csr", post(peer::api_ca_csr))
        .route("/api/peer/ca/install", post(peer::api_ca_install))
        .route("/api/peer/ca/revoke", post(peer::api_ca_revoke))
        .route("/api/auth/oidc/login", get(api::oidc_login_start))
        .route("/api/auth/oidc/callback", get(api::oidc_callback))
        .route("/api/auth/oidc/exchange", post(api::oidc_exchange))
        .route(
            "/api/oidc",
            get(api::get_oidc_config).put(api::set_oidc_config),
        )
        .route("/api/audit", get(api::audit_list))
        .route("/api/logs", get(applog::api_list))
        .route("/api/logs/status", get(applog::api_status))
        .route("/api/logs/settings", put(applog::api_settings))
        .route("/api/logs/maintain", post(applog::api_maintain))
        .route("/api/logs/archive", post(applog::api_archive))
        .route("/api/logs/export", get(applog::api_export))
        .route(
            "/api/logs/archives",
            get(applog::api_archives).delete(applog::api_archive_delete),
        )
        .route(
            "/api/logs/archives/download",
            get(applog::api_archive_download),
        )
        .route("/api/ws/ticket", post(api::ws_ticket))
        .route("/ws/terminal", get(terminal::ws_terminal))
        .route("/ws/telnet", get(telnet::ws_telnet))
        .route("/ws/desktop", get(ws_desktop::ws_desktop))
        .route("/healthz", get(health::healthz))
        // Einfache Lebendprüfung (Liveness): 200, sobald der
        // Webserver antwortet – ohne die ausführlichen Prüfungen von /healthz
        .route("/health", get(health_live))
        .route("/api/health", get(health::api_health))
        .route("/", get(index))
        .route("/status", get(status_page))
        .route("/{*path}", get(serve_static))
        .layer(DefaultBodyLimit::max(DEFAULT_BODY_LIMIT))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ))
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}

/// CIDR-Allowlist für die Web-UI (env WEB_ALLOW, leer = alle erlaubt).
fn web_allowlist() -> Vec<(std::net::IpAddr, u8)> {
    // Nackte IPv4 = /32, IPv6 = /128 (vorher /128 auch für IPv4 → passte nie)
    forward::parse_cidr_list(&crate::appcfg::var("WEB_ALLOW").unwrap_or_default())
}

/// Sicherheits-Header für alle Antworten (UI, API, Fehlerseiten).
/// HSTS nur, wenn HTTPS aktiv ist (TLS_MODE != off).
async fn security_headers(req: Request, next: Next) -> Response {
    let hsts = crate::appcfg::var("TLS_MODE")
        .map(|m| !m.eq_ignore_ascii_case("off"))
        .unwrap_or(true);
    // WebSockets nur zum eigenen Host (vorher ws:/wss: zu beliebigen Zielen erlaubt)
    let ws_src = req
        .headers()
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
        .filter(|h| {
            !h.is_empty()
                && h.len() <= 255
                && h.chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
        })
        .map(|h| format!("ws://{h} wss://{h}"))
        .unwrap_or_default();
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    let csp = format!(
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; connect-src 'self' {ws_src}; font-src 'self' data:; \
         frame-src 'self' avpilot-play:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'; form-action 'self'"
    );
    if let Ok(v) = HeaderValue::from_str(&csp) {
        h.insert("content-security-policy", v);
    }
    if hsts {
        h.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    resp
}

/// Zugriffsschutz: Session-Token (Login mit Passwort und/oder TOTP).
/// /api/auth/status und /api/auth/login bleiben öffentlich, ebenso statische Dateien.
async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    mut req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    // Optionale IP-Allowlist für die gesamte Web-UI (WEB_ALLOW, CIDR-Liste).
    if let Some(peer) = req
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
    {
        let list = web_allowlist();
        // Docker-HEALTHCHECK aus dem Container selbst nie an WEB_ALLOW scheitern lassen
        // /health verrät nichts und muss für Proxys immer erreichbar sein
        let local_health = (path == "/healthz" && peer.0.ip().is_loopback()) || path == "/health";
        if !list.is_empty() && !local_health {
            let ip = api::client_ip(req.headers(), &peer.0);
            // Eine nicht lesbare Client-Adresse wird abgewiesen, nicht durchgelassen
            let allowed = ip
                .parse::<std::net::IpAddr>()
                .is_ok_and(|a| forward::source_allowed(a, &list));
            if !allowed {
                if path.starts_with("/fwdl/") {
                    // sonst scheitert die Firmware-Installation ohne erkennbaren Grund
                    tracing::warn!(
                        "Firmware-Download von {ip} abgewiesen: Adresse steht nicht in WEB_ALLOW"
                    );
                }
                return (
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({"error": "ip_not_allowed"})),
                )
                    .into_response();
            }
        }
    }
    let protected = (path.starts_with("/api") || path.starts_with("/ws"))
        && path != "/api/auth/status"
        && path != "/api/auth/login"
        && path != "/api/auth/oidc/login"
        && path != "/api/auth/oidc/callback"
        && path != "/api/auth/oidc/exchange"
        // Statusanzeige: Anzeige-Link ODER Sitzung – prüft der Handler selbst
        && path != "/api/status/overview"
        && !path.starts_with("/api/peer/");
    if protected && !state.auth.open_access() {
        let header_token = req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|s| s.trim().to_string());
        // Einmal-Ticket (60 s, wird konsumiert) für WebSockets und Downloads.
        // Session-Tokens in der URL (?token=) werden seit 1.28.0 nicht mehr
        // angenommen: sie landeten in Verlauf, Download-Listen und Proxy-Logs.
        let ticket_token = req.uri().query().and_then(|q| {
            q.split('&')
                .find_map(|p| p.strip_prefix("ticket=").map(|t| t.to_string()))
        });
        let ticket_session = ticket_token.and_then(|t| state.auth.consume_ws_ticket(&t));
        let token = header_token.or(ticket_session);
        let Some(au) = state.auth.is_authenticated(token.as_deref()) else {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "Authentifizierung erforderlich"})),
            )
                .into_response();
        };
        // Standardpasswort o. Ä.: bis zum Passwortwechsel nur Status/Passwort/Logout
        if au.must_change_password && !auth::allowed_while_password_change_required(path) {
            return (
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({"error": "password_change_required"})),
            )
                .into_response();
        }
        // Ticket-Session (WebSockets/Downloads können keine Header setzen) als
        // Authorization-Header injizieren, damit visible_conn()/conn_secrets() die Vault
        // benutzerbezogen auflösen können.
        if let Some(t) = token {
            if let Ok(v) = axum::http::HeaderValue::from_str(&format!("Bearer {t}")) {
                req.headers_mut()
                    .insert(axum::http::header::AUTHORIZATION, v);
            }
        }
    }
    next.run(req).await
}

/// Lizenztexte der Fremdkomponenten (THIRD-PARTY-LICENSES.txt, erzeugt von
/// scripts/third-party-licenses.py) – fest eingebaut, damit sie jedes ausgelieferte
/// Programm begleiten (auch das Image ohne Shell).
async fn third_party_licenses() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        include_str!("../THIRD-PARTY-LICENSES.txt"),
    )
        .into_response()
}

async fn health_live() -> Response {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(serde_json::json!({"status": "ok"})),
    )
        .into_response()
}

async fn index(headers: axum::http::HeaderMap) -> Response {
    serve_embedded("index.html", &apphub::request_base(&headers))
}

/// Statusanzeige (Wand-/Leitstellenbildschirm), siehe statusboard.rs
async fn status_page(headers: axum::http::HeaderMap) -> Response {
    serve_embedded("status.html", &apphub::request_base(&headers))
}

async fn serve_static(Path(path): Path<String>, headers: axum::http::HeaderMap) -> Response {
    serve_embedded(&path, &apphub::request_base(&headers))
}

fn serve_embedded(path: &str, base: &str) -> Response {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match STATIC_DIR.get_file(path) {
        Some(f) => {
            // Frontend-Dateien nicht cachen: verhindert veraltete app.js nach Updates
            let no_cache = matches!(
                path.rsplit('.').next(),
                Some("html") | Some("js") | Some("css") | Some("mjs")
            );
            let mime: &'static str = match path.rsplit('.').next().unwrap_or("") {
                "html" => "text/html; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "js" => "application/javascript; charset=utf-8",
                "mjs" => "application/javascript; charset=utf-8",
                "json" => "application/json",
                "map" => "application/json",
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "svg" => "image/svg+xml",
                "ico" => "image/x-icon",
                "woff" => "font/woff",
                "woff2" => "font/woff2",
                "txt" => "text/plain; charset=utf-8",
                _ => "application/octet-stream",
            };
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, mime)
                .header(
                    header::CACHE_CONTROL,
                    if no_cache {
                        "no-cache, no-store, must-revalidate"
                    } else {
                        "public, max-age=3600"
                    },
                )
                .body(if path.ends_with(".html") && !base.is_empty() {
                    // Basis-Pfad für die Oberfläche (<meta name="avp-base">)
                    Body::from(apphub::inject_base(
                        &String::from_utf8_lossy(f.contents()),
                        base,
                    ))
                } else {
                    Body::from(f.contents())
                })
                .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        None => (StatusCode::NOT_FOUND, "Nicht gefunden").into_response(),
    }
}

#[cfg(test)]
mod crypto_tests {
    #[test]
    #[allow(deprecated)]
    fn default_provider_is_available_for_tls_clients() {
        super::install_crypto_provider();
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
        // Würde ohne installierten Provider paniken (wie beim RDP-Aufbau)
        let _ = rustls::ClientConfig::builder()
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth();
    }
}
