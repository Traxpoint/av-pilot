//! Firmware-Download-Dienste (TFTP/SFTP) zur Laufzeit ein- und ausschalten.
//!
//! - `TFTP_SERVER=on` / `SFTP_SERVER=on`: Dienst läuft immer (in der Oberfläche
//!   nicht abschaltbar), wie bisher.
//! - Sonst entscheidet der Administrator in der Firmware-Ablage: beim Hochladen
//!   einer Firmware wählt er, welche Dienste sie bereitstellen; ein Schalter bei den
//!   Download-Adressen startet/stoppt sie direkt. Die Wahl wird in
//!   `data/firmware_services.json` gespeichert und beim Start wiederhergestellt.
//! - Wird die letzte Firmware gelöscht, stoppen die in der Oberfläche gestarteten
//!   Dienste wieder (nichts mehr zu verteilen).
//! - Port/Adressen/Allowlist kommen weiter aus TFTP_SERVER_PORT, TFTP_LISTEN_ADDR,
//!   TFTP_ALLOW, SFTP_SERVER_PORT, SFTP_LISTEN_ADDR.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::sync::{Arc, LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::JoinHandle;

use crate::state::AppState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Svc {
    Tftp,
    Sftp,
}

impl Svc {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "tftp" => Some(Self::Tftp),
            "sftp" => Some(Self::Sftp),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Tftp => "TFTP",
            Self::Sftp => "SFTP",
        }
    }
    fn env_var(self) -> &'static str {
        match self {
            Self::Tftp => "TFTP_SERVER",
            Self::Sftp => "SFTP_SERVER",
        }
    }
    fn listen_var(self) -> &'static str {
        match self {
            Self::Tftp => "TFTP_LISTEN_ADDR",
            Self::Sftp => "SFTP_LISTEN_ADDR",
        }
    }
    pub fn port(self) -> u16 {
        let (var, default) = match self {
            Self::Tftp => ("TFTP_SERVER_PORT", 1069),
            Self::Sftp => ("SFTP_SERVER_PORT", 2222),
        };
        std::env::var(var)
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(default)
    }
    /// Per Umgebungsvariable fest eingeschaltet ("on"/"1")?
    pub fn forced(self) -> bool {
        std::env::var(self.env_var())
            .map(|v| v.eq_ignore_ascii_case("on") || v == "1")
            .unwrap_or(false)
    }
}

/// Gespeicherte Wahl aus der Oberfläche (data/firmware_services.json).
#[derive(Default, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug)]
pub struct Choice {
    #[serde(default)]
    pub tftp: bool,
    #[serde(default)]
    pub sftp: bool,
}

impl Choice {
    fn get(&self, svc: Svc) -> bool {
        match svc {
            Svc::Tftp => self.tftp,
            Svc::Sftp => self.sftp,
        }
    }
    fn set(&mut self, svc: Svc, on: bool) {
        match svc {
            Svc::Tftp => self.tftp = on,
            Svc::Sftp => self.sftp = on,
        }
    }
}

#[derive(Default)]
struct Running {
    tasks: Vec<JoinHandle<()>>,
    /// Adressen, auf denen der Dienst lauscht
    addrs: Vec<String>,
    /// Letzter Fehler beim Binden (z. B. Port belegt)
    error: Option<String>,
}

#[derive(Default)]
struct Inner {
    choice: Choice,
    tftp: Running,
    sftp: Running,
}

impl Inner {
    fn running(&mut self, svc: Svc) -> &mut Running {
        match svc {
            Svc::Tftp => &mut self.tftp,
            Svc::Sftp => &mut self.sftp,
        }
    }
}

static INNER: LazyLock<Mutex<Inner>> = LazyLock::new(|| Mutex::new(Inner::default()));
/// Ein-/Ausschalten nacheinander (Binden ist async, der Mutex oben nicht).
static SWITCH: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(|| tokio::sync::Mutex::new(()));

fn choice_path(state: &AppState) -> std::path::PathBuf {
    state.data_dir.join("firmware_services.json")
}

fn load_choice(state: &AppState) -> Choice {
    match crate::fsutil::load_json(&choice_path(state), |t| {
        serde_json::from_str::<Choice>(t).map_err(|e| e.to_string())
    }) {
        Ok(crate::fsutil::Loaded::Ok(c)) => c,
        _ => Choice::default(),
    }
}

fn save_choice(state: &AppState, c: Choice) -> std::io::Result<()> {
    let data = serde_json::to_vec_pretty(&c).unwrap_or_default();
    crate::fsutil::atomic_write(&choice_path(state), &data)
}

/// Soll der Dienst laufen? (Umgebungsvariable oder Wahl in der Oberfläche)
pub fn wanted(svc: Svc) -> bool {
    svc.forced() || INNER.lk().choice.get(svc)
}

/// Läuft der Dienst gerade (auf mindestens einer Adresse)?
pub fn is_running(svc: Svc) -> bool {
    let mut g = INNER.lk();
    let r = g.running(svc);
    r.tasks.retain(|t| !t.is_finished());
    !r.tasks.is_empty()
}

/// Beim Programmstart: gespeicherte Wahl laden und gewünschte Dienste starten.
pub async fn init(state: Arc<AppState>) {
    let c = load_choice(&state);
    INNER.lk().choice = c;
    for svc in [Svc::Tftp, Svc::Sftp] {
        if wanted(svc) {
            let _guard = SWITCH.lock().await;
            if let Err(e) = start(&state, svc).await {
                tracing::error!("{}-Server: {e}", svc.name());
            }
        }
    }
}

/// Dienst ein-/ausschalten und die Wahl speichern. Fehler: Umgebungsvariable
/// erzwingt "an" (Ausschalten nicht möglich) oder Port nicht bindbar.
pub async fn set(state: &Arc<AppState>, svc: Svc, on: bool) -> Result<(), String> {
    if !on && svc.forced() {
        return Err(format!(
            "{} ist per Umgebungsvariable {}=on fest eingeschaltet",
            svc.name(),
            svc.env_var()
        ));
    }
    let _guard = SWITCH.lock().await;
    let changed = {
        let mut g = INNER.lk();
        let before = g.choice;
        g.choice.set(svc, on);
        (g.choice != before).then_some(g.choice)
    };
    if let Some(c) = changed {
        if let Err(e) = save_choice(state, c) {
            tracing::warn!("firmware_services.json nicht gespeichert: {e}");
        }
    }
    if on {
        if is_running(svc) {
            return Ok(());
        }
        let r = start(state, svc).await;
        if r.is_err() {
            // Nicht als "gewünscht" merken, wenn er gar nicht starten konnte
            let mut g = INNER.lk();
            g.choice.set(svc, false);
            let c = g.choice;
            drop(g);
            let _ = save_choice(state, c);
        }
        r
    } else {
        stop(svc);
        Ok(())
    }
}

/// Nach dem Löschen: ist die Ablage leer, die in der Oberfläche gestarteten
/// Dienste stoppen. Liefert die gestoppten Dienste.
pub async fn stop_if_repository_empty(state: &Arc<AppState>) -> Vec<Svc> {
    if !state.store.rd().firmware.is_empty() {
        return Vec::new();
    }
    let mut stopped = Vec::new();
    for svc in [Svc::Tftp, Svc::Sftp] {
        if !svc.forced() && (INNER.lk().choice.get(svc) || is_running(svc)) {
            let _ = set(state, svc, false).await;
            stopped.push(svc);
        }
    }
    stopped
}

/// Auf allen konfigurierten Adressen binden und die Server-Tasks starten.
/// Gelingt es auf keiner Adresse, wird der Fehler gemeldet.
async fn start(state: &Arc<AppState>, svc: Svc) -> Result<(), String> {
    let port = svc.port();
    let mut tasks = Vec::new();
    let mut addrs = Vec::new();
    let mut errors = Vec::new();
    let sftp_cfg = match svc {
        Svc::Sftp => match crate::sftp_server::config(state) {
            Ok(c) => Some(c),
            Err(e) => return Err(format!("SFTP-Host-Key: {e}")),
        },
        Svc::Tftp => None,
    };
    for ip in crate::listen_addrs(svc.listen_var()) {
        let addr = std::net::SocketAddr::from((ip, port));
        let st = state.clone();
        match svc {
            Svc::Tftp => match tokio::net::UdpSocket::bind(addr).await {
                Ok(sock) => tasks.push(tokio::spawn(async move {
                    if let Err(e) = crate::tftp::run(st, sock).await {
                        tracing::error!("TFTP-Server {addr}: {e}");
                    }
                })),
                Err(e) => {
                    errors.push(format!("udp/{addr}: {e}"));
                    continue;
                }
            },
            Svc::Sftp => match tokio::net::TcpListener::bind(addr).await {
                Ok(listener) => {
                    let cfg = sftp_cfg.clone().expect("SFTP-Konfiguration");
                    tasks.push(tokio::spawn(async move {
                        if let Err(e) = crate::sftp_server::run(st, listener, cfg).await {
                            tracing::error!("SFTP-Server {addr}: {e}");
                        }
                    }))
                }
                Err(e) => {
                    errors.push(format!("tcp/{addr}: {e}"));
                    continue;
                }
            },
        }
        addrs.push(addr.to_string());
    }
    let error = (!errors.is_empty()).then(|| errors.join("; "));
    let ok = !tasks.is_empty();
    {
        let mut g = INNER.lk();
        let r = g.running(svc);
        for t in r.tasks.drain(..) {
            t.abort();
        }
        *r = Running {
            tasks,
            addrs: addrs.clone(),
            error: error.clone(),
        };
    }
    if ok {
        crate::applog::app(
            crate::applog::Level::Info,
            "firmware",
            "service.start",
            &format!("{}-Server gestartet: {}", svc.name(), addrs.join(", ")),
            None,
        );
        Ok(())
    } else {
        Err(format!(
            "{}-Server konnte nicht starten: {}",
            svc.name(),
            error.unwrap_or_default()
        ))
    }
}

fn stop(svc: Svc) {
    let had = {
        let mut g = INNER.lk();
        let r = g.running(svc);
        let had = !r.tasks.is_empty();
        for t in r.tasks.drain(..) {
            t.abort();
        }
        r.addrs.clear();
        r.error = None;
        had
    };
    if had {
        crate::applog::app(
            crate::applog::Level::Info,
            "firmware",
            "service.stop",
            &format!("{}-Server gestoppt", svc.name()),
            None,
        );
    }
}

/// Zustand für die Oberfläche: läuft, per Env erzwungen, gewählt, Port, Fehler.
pub fn status_json(svc: Svc) -> serde_json::Value {
    let running = is_running(svc);
    let mut g = INNER.lk();
    let chosen = g.choice.get(svc);
    let r = g.running(svc);
    json!({
        "enabled": running,
        "running": running,
        "forced": svc.forced(),
        "chosen": chosen,
        "port": svc.port(),
        "listen": r.addrs.clone(),
        "error": r.error.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svc_parse() {
        assert_eq!(Svc::parse("TFTP"), Some(Svc::Tftp));
        assert_eq!(Svc::parse("sftp"), Some(Svc::Sftp));
        assert_eq!(Svc::parse("ftp"), None);
    }

    #[test]
    fn choice_roundtrip() {
        let mut c = Choice::default();
        c.set(Svc::Sftp, true);
        assert!(c.get(Svc::Sftp) && !c.get(Svc::Tftp));
        let back: Choice = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        // Ältere/leere Datei: alles aus
        let empty: Choice = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, Choice::default());
    }
}
