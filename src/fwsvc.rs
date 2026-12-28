//! Firmware-Download-Dienste (TFTP/SFTP) zur Laufzeit ein- und ausschalten,
//! je Netzwerkschnittstelle eine eigene Instanz.
//!
//! - `TFTP_SERVER=on` / `SFTP_SERVER=on`: Dienst läuft immer auf
//!   `TFTP_LISTEN_ADDR`/`SFTP_LISTEN_ADDR` (Default 0.0.0.0 = alle Schnittstellen),
//!   in der Oberfläche nicht abschaltbar – wie bisher.
//! - Sonst schaltet der Administrator in der Firmware-Ablage TFTP und SFTP pro
//!   Schnittstelle (eth0 … eth5 des Align Controllers, auch WLAN/VLAN) ein und aus.
//!   Jede Instanz bindet an die IPv4-Adresse(n) ihrer Schnittstelle und – soweit
//!   erlaubt – per SO_BINDTODEVICE an die Schnittstelle selbst; so bleiben
//!   getrennte LANs getrennt, auch bei gleichen Subnetzen.
//! - Bis zu `FW_SERVICE_MAX_IFACES` (Default 6) Instanzen je Dienst.
//! - DHCP: Ein Wächter prüft alle 10 s die Adressen; ändert sich eine oder fehlt
//!   sie (Kabel ab, DHCP noch nicht da), wird die Instanz neu gebunden bzw. wartet.
//! - Die Wahl steht in `data/firmware_services.json` und wird beim Start
//!   wiederhergestellt. Ältere Dateien (`{"tftp": true}`) gelten als "auf allen
//!   LAN-/WLAN-Schnittstellen".
//! - Wird die letzte Firmware gelöscht, stoppen alle in der Oberfläche
//!   gestarteten Instanzen (nichts mehr zu verteilen).
//! - Ports und TFTP_ALLOW kommen weiter aus der Umgebung (gleich für alle Instanzen).

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::JoinHandle;

use crate::netif::IfKind;
use crate::state::AppState;

/// Standard-Obergrenze der Instanzen je Dienst (Align Controller: 6 NICs).
pub const DEFAULT_MAX_IFACES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
        // tatsächlicher Port (bei Konflikt automatisch gewählt, siehe ports.rs)
        crate::ports::get(self.ports_svc())
    }
    pub fn ports_svc(self) -> crate::ports::Svc {
        match self {
            Self::Tftp => crate::ports::Svc::Tftp,
            Self::Sftp => crate::ports::Svc::Sftp,
        }
    }
    /// Per Umgebungsvariable fest eingeschaltet ("on"/"1")?
    pub fn forced(self) -> bool {
        crate::appcfg::var(self.env_var())
            .map(|v| v.eq_ignore_ascii_case("on") || v == "1")
            .unwrap_or(false)
    }
}

/// Höchstzahl der Instanzen je Dienst (`FW_SERVICE_MAX_IFACES`, 1–64, Default 6).
pub fn max_ifaces() -> usize {
    crate::appcfg::var("FW_SERVICE_MAX_IFACES")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| (1..=64).contains(n))
        .unwrap_or(DEFAULT_MAX_IFACES)
}

/// Gespeicherte Wahl aus der Oberfläche: Schnittstellen je Dienst.
#[derive(Default, Clone, Serialize, PartialEq, Eq, Debug)]
pub struct Choice {
    pub tftp: Vec<String>,
    pub sftp: Vec<String>,
}

/// Dateiformat: Liste (neu) oder bool (bis v1.51.x: "auf allen Schnittstellen").
#[derive(Deserialize)]
#[serde(untagged)]
enum Sel {
    Flag(bool),
    Ifaces(Vec<String>),
}

#[derive(Deserialize, Default)]
struct RawChoice {
    #[serde(default)]
    tftp: Option<Sel>,
    #[serde(default)]
    sftp: Option<Sel>,
}

impl Choice {
    pub fn get(&self, svc: Svc) -> &Vec<String> {
        match svc {
            Svc::Tftp => &self.tftp,
            Svc::Sftp => &self.sftp,
        }
    }
    fn get_mut(&mut self, svc: Svc) -> &mut Vec<String> {
        match svc {
            Svc::Tftp => &mut self.tftp,
            Svc::Sftp => &mut self.sftp,
        }
    }
    /// Datei lesen; `true` aus älteren Versionen wird zu `all` (LAN/WLAN-Schnittstellen).
    fn parse(text: &str, all: &[String]) -> Result<Self, String> {
        let raw: RawChoice = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let conv = |s: Option<Sel>| -> Vec<String> {
            match s {
                None | Some(Sel::Flag(false)) => Vec::new(),
                Some(Sel::Flag(true)) => all.to_vec(),
                Some(Sel::Ifaces(v)) => {
                    let mut out: Vec<String> = Vec::new();
                    for n in v {
                        if valid_iface_name(&n) && !out.contains(&n) {
                            out.push(n);
                        }
                    }
                    out
                }
            }
        };
        let max = max_ifaces();
        let mut c = Choice {
            tftp: conv(raw.tftp),
            sftp: conv(raw.sftp),
        };
        c.tftp.truncate(max);
        c.sftp.truncate(max);
        Ok(c)
    }
}

/// Schnittstellenname plausibel (Linux: max. 15 Zeichen, keine Pfadteile)?
pub fn valid_iface_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 15
        && n != "."
        && n != ".."
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@' | ':'))
}

/// Eine laufende (oder wartende) Instanz auf einer Schnittstelle.
#[derive(Default)]
struct Instance {
    tasks: Vec<JoinHandle<()>>,
    /// Gebundene IPv4-Adressen (für die Änderungserkennung bei DHCP)
    ips: Vec<Ipv4Addr>,
    /// Adressen mit Port, auf denen die Instanz lauscht
    listen: Vec<String>,
    /// Letzter Fehler beim Binden (z. B. Port belegt)
    error: Option<String>,
}

impl Instance {
    fn running(&mut self) -> bool {
        self.tasks.retain(|t| !t.is_finished());
        !self.tasks.is_empty()
    }
    fn abort(&mut self) {
        for t in self.tasks.drain(..) {
            t.abort();
        }
    }
}

#[derive(Default)]
struct Inner {
    choice: Choice,
    /// Instanzen je (Dienst, Schnittstelle)
    inst: BTreeMap<(Svc, String), Instance>,
    /// Per Umgebungsvariable erzwungene Dienste (Bindung wie bisher über *_LISTEN_ADDR)
    forced_tftp: Instance,
    forced_sftp: Instance,
}

impl Inner {
    fn forced_inst(&mut self, svc: Svc) -> &mut Instance {
        match svc {
            Svc::Tftp => &mut self.forced_tftp,
            Svc::Sftp => &mut self.forced_sftp,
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
    let all = default_ifaces();
    match crate::fsutil::load_json(&choice_path(state), |t| Choice::parse(t, &all)) {
        Ok(crate::fsutil::Loaded::Ok(c)) => c,
        _ => Choice::default(),
    }
}

fn save_choice(state: &AppState, c: &Choice) {
    let data = serde_json::to_vec_pretty(c).unwrap_or_default();
    if let Err(e) = crate::fsutil::atomic_write(&choice_path(state), &data) {
        tracing::warn!("firmware_services.json nicht gespeichert: {e}");
    }
}

// ---------------------------------------------------------------------------
// Schnittstellen
// ---------------------------------------------------------------------------

/// Schnittstelle für die Firmware-Dienste (Anzeige in der Oberfläche).
#[derive(Clone, Debug, Serialize)]
pub struct Iface {
    pub name: String,
    pub kind: IfKind,
    pub ipv4: Vec<Ipv4Addr>,
}

/// Nur für automatische Tests: Loopback (lo) als Schnittstelle anbieten
/// (`FW_SERVICE_ALLOW_LO=on`), damit TFTP/SFTP je Schnittstelle ohne zweite
/// Netzwerkkarte prüfbar sind.
fn allow_lo() -> bool {
    crate::appcfg::var("FW_SERVICE_ALLOW_LO")
        .map(|v| v.eq_ignore_ascii_case("on") || v == "1")
        .unwrap_or(false)
}

/// Für Geräte uninteressante Schnittstellen (Container-/VM-Brücken).
fn hidden_iface(name: &str) -> bool {
    ["docker", "veth", "br-", "virbr", "cni", "flannel", "vmnet"]
        .iter()
        .any(|p| name.starts_with(p))
}

/// Schnittstellen mit IPv4-Adresse(n), ohne Loopback und Container-Brücken,
/// LAN zuerst, dann WLAN, dann sonstige (VLAN, Bridge, VPN …).
pub fn interfaces() -> Vec<Iface> {
    let mut map: BTreeMap<String, Iface> = BTreeMap::new();
    for n in crate::netif::list() {
        let lo = allow_lo();
        if (n.kind == IfKind::Loopback && !lo) || hidden_iface(&n.name) {
            continue;
        }
        let Ok(IpAddr::V4(ip)) = n.addr.parse::<IpAddr>() else {
            continue;
        };
        if ip.is_loopback() && !lo {
            continue;
        }
        map.entry(n.name.clone())
            .or_insert_with(|| Iface {
                name: n.name.clone(),
                kind: n.kind,
                ipv4: Vec::new(),
            })
            .ipv4
            .push(ip);
    }
    // Schnittstellen ohne IPv4 (Kabel ab, DHCP ausstehend) aus sysfs ergänzen, damit
    // sie schon vorab eingeschaltet werden können
    if let Ok(rd) = std::fs::read_dir("/sys/class/net") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if map.contains_key(&name) || !valid_iface_name(&name) || hidden_iface(&name) {
                continue;
            }
            let kind = crate::netif::kind_of(&name);
            if kind == IfKind::Loopback || name == "lo" {
                continue;
            }
            // Nur LAN/WLAN ohne Adresse anzeigen (keine Tunnel, Bonds-Slaves o. Ä.)
            if !matches!(kind, IfKind::Wired | IfKind::Wireless) {
                continue;
            }
            map.insert(
                name.clone(),
                Iface {
                    name,
                    kind,
                    ipv4: Vec::new(),
                },
            );
        }
    }
    let rank = |k: IfKind| match k {
        IfKind::Wired => 0,
        IfKind::Wireless => 1,
        _ => 2,
    };
    let mut v: Vec<Iface> = map.into_values().collect();
    v.sort_by(|a, b| rank(a.kind).cmp(&rank(b.kind)).then(a.name.cmp(&b.name)));
    v
}

/// Aktuelle IPv4-Adressen einer Schnittstelle (leer: keine/noch keine Adresse).
fn iface_ips(name: &str) -> Vec<Ipv4Addr> {
    let mut v: Vec<Ipv4Addr> = crate::netif::list()
        .into_iter()
        .filter(|n| n.name == name)
        .filter_map(|n| match n.addr.parse::<IpAddr>() {
            Ok(IpAddr::V4(ip)) if !ip.is_loopback() || allow_lo() => Some(ip),
            _ => None,
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

/// "Alle": LAN- und WLAN-Schnittstellen (bis zur Obergrenze), für ältere
/// Einstellungen und für "Beim Hochladen bereitstellen" ohne gewählte Schnittstelle.
fn default_ifaces() -> Vec<String> {
    interfaces()
        .into_iter()
        .filter(|i| {
            matches!(i.kind, IfKind::Wired | IfKind::Wireless)
                || (i.kind == IfKind::Loopback && allow_lo())
        })
        .map(|i| i.name)
        .take(max_ifaces())
        .collect()
}

// ---------------------------------------------------------------------------
// Zustand
// ---------------------------------------------------------------------------

/// Läuft der Dienst gerade (erzwungen oder auf mindestens einer Schnittstelle)?
pub fn is_running(svc: Svc) -> bool {
    let mut g = INNER.lk();
    if g.forced_inst(svc).running() {
        return true;
    }
    g.inst
        .iter_mut()
        .any(|((s, _), i)| *s == svc && i.running())
}

/// Schnittstellen, auf denen der Dienst eingeschaltet ist.
pub fn chosen(svc: Svc) -> Vec<String> {
    INNER.lk().choice.get(svc).clone()
}

/// Beim Programmstart: gespeicherte Wahl laden, gewünschte Instanzen starten und
/// den DHCP-Wächter starten.
pub async fn init(state: Arc<AppState>) {
    let c = load_choice(&state);
    INNER.lk().choice = c.clone();
    {
        let _guard = SWITCH.lock().await;
        for svc in [Svc::Tftp, Svc::Sftp] {
            if svc.forced() {
                if let Err(e) = start_forced(&state, svc).await {
                    tracing::error!("{}-Server: {e}", svc.name());
                }
                continue;
            }
            for iface in c.get(svc) {
                if let Err(e) = start_instance(&state, svc, iface).await {
                    tracing::error!("{}-Server {iface}: {e}", svc.name());
                }
            }
        }
    }
    let st = state.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(10));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            watch(&st).await;
        }
    });
}

/// DHCP-Wächter: Instanzen neu binden, wenn sich die Adressen ihrer Schnittstelle
/// geändert haben, eine Adresse (wieder) da ist oder der Server-Task beendet ist.
async fn watch(state: &Arc<AppState>) {
    let _guard = SWITCH.lock().await;
    let wanted: Vec<(Svc, String)> = {
        let g = INNER.lk();
        [Svc::Tftp, Svc::Sftp]
            .into_iter()
            .filter(|s| !s.forced())
            .flat_map(|s| g.choice.get(s).iter().map(move |i| (s, i.clone())))
            .collect()
    };
    for (svc, iface) in wanted {
        let now = iface_ips(&iface);
        let (bound, running) = {
            let mut g = INNER.lk();
            match g.inst.get_mut(&(svc, iface.clone())) {
                Some(i) => (i.ips.clone(), i.running()),
                None => (Vec::new(), false),
            }
        };
        // Läuft auf genau den aktuellen Adressen: nichts zu tun. Keine Adresse und
        // nichts gebunden: weiter warten.
        if (running && bound == now) || (now.is_empty() && bound.is_empty() && !running) {
            continue;
        }
        let what = if now.is_empty() {
            format!(
                "{}-Server {iface}: Adresse weg, wartet auf DHCP",
                svc.name()
            )
        } else {
            format!(
                "{}-Server {iface}: neu gebunden ({} → {})",
                svc.name(),
                fmt_ips(&bound),
                fmt_ips(&now)
            )
        };
        let _ = start_instance(state, svc, &iface).await;
        crate::applog::app(
            crate::applog::Level::Info,
            "firmware",
            "service.rebind",
            &what,
            None,
        );
    }
}

fn fmt_ips(v: &[Ipv4Addr]) -> String {
    if v.is_empty() {
        "–".into()
    } else {
        v.iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Dienst auf einer Schnittstelle ein-/ausschalten und die Wahl speichern.
/// Fehler: Umgebungsvariable erzwingt den Dienst, unbekannte Schnittstelle,
/// Obergrenze erreicht oder Port nicht bindbar.
pub async fn set_iface(
    state: &Arc<AppState>,
    svc: Svc,
    iface: &str,
    on: bool,
) -> Result<(), String> {
    if svc.forced() {
        return Err(format!(
            "{} ist per Umgebungsvariable {}=on fest eingeschaltet (auf {})",
            svc.name(),
            svc.env_var(),
            svc.listen_var()
        ));
    }
    if !valid_iface_name(iface) {
        return Err("Ungültiger Schnittstellenname".into());
    }
    let _guard = SWITCH.lock().await;
    if !on {
        let changed = {
            let mut g = INNER.lk();
            let list = g.choice.get_mut(svc);
            let before = list.len();
            list.retain(|n| n != iface);
            (list.len() != before).then(|| g.choice.clone())
        };
        if let Some(c) = changed {
            save_choice(state, &c);
        }
        stop_instance(svc, iface);
        return Ok(());
    }
    let known = interfaces().iter().any(|i| i.name == iface);
    let (already, count) = {
        let g = INNER.lk();
        let l = g.choice.get(svc);
        (l.iter().any(|n| n == iface), l.len())
    };
    if already {
        return Ok(());
    }
    if !known {
        return Err(format!("Schnittstelle {iface} nicht gefunden"));
    }
    let max = max_ifaces();
    if count >= max {
        return Err(format!(
            "{} läuft bereits auf {max} Schnittstellen (Obergrenze FW_SERVICE_MAX_IFACES={max})",
            svc.name()
        ));
    }
    start_instance(state, svc, iface).await?;
    let c = {
        let mut g = INNER.lk();
        g.choice.get_mut(svc).push(iface.to_string());
        g.choice.clone()
    };
    save_choice(state, &c);
    Ok(())
}

/// Dienst ohne Schnittstellenangabe einschalten (Upload "Bereitstellen über",
/// ältere API-Aufrufe): auf allen LAN-/WLAN-Schnittstellen. Liefert die
/// Schnittstellen, auf denen er neu gestartet wurde.
pub async fn enable_default(state: &Arc<AppState>, svc: Svc) -> Result<Vec<String>, String> {
    if svc.forced() {
        return Ok(Vec::new());
    }
    let targets = default_ifaces();
    if targets.is_empty() {
        return Err(format!(
            "{}: keine LAN-/WLAN-Schnittstelle mit IPv4-Adresse gefunden",
            svc.name()
        ));
    }
    let mut started = Vec::new();
    let mut errors = Vec::new();
    for iface in targets {
        match set_iface(state, svc, &iface, true).await {
            Ok(()) => started.push(iface),
            Err(e) => errors.push(format!("{iface}: {e}")),
        }
    }
    if started.is_empty() {
        Err(errors.join("; "))
    } else {
        Ok(started)
    }
}

/// Dienst auf allen Schnittstellen ausschalten. Liefert die gestoppten Schnittstellen.
pub async fn disable_all(state: &Arc<AppState>, svc: Svc) -> Result<Vec<String>, String> {
    if svc.forced() {
        return Err(format!(
            "{} ist per Umgebungsvariable {}=on fest eingeschaltet",
            svc.name(),
            svc.env_var()
        ));
    }
    let list = chosen(svc);
    for iface in &list {
        set_iface(state, svc, iface, false).await?;
    }
    Ok(list)
}

/// Nach dem Löschen: ist die Ablage leer, die in der Oberfläche gestarteten
/// Instanzen stoppen. Liefert "TFTP@eth0"-artige Bezeichnungen der gestoppten.
pub async fn stop_if_repository_empty(state: &Arc<AppState>) -> Vec<String> {
    if !state.store.rd().firmware.is_empty() {
        return Vec::new();
    }
    let mut stopped = Vec::new();
    for svc in [Svc::Tftp, Svc::Sftp] {
        if svc.forced() {
            continue;
        }
        if let Ok(list) = disable_all(state, svc).await {
            stopped.extend(list.into_iter().map(|i| format!("{}@{i}", svc.name())));
        }
    }
    stopped
}

// ---------------------------------------------------------------------------
// Binden und Starten
// ---------------------------------------------------------------------------

/// UDP-Socket binden, optional an eine Schnittstelle (SO_BINDTODEVICE, nur
/// Linux; ohne Berechtigung bleibt es bei der Bindung an die Adresse).
pub fn bind_udp(addr: SocketAddr, device: Option<&str>) -> std::io::Result<tokio::net::UdpSocket> {
    let sock = socket2::Socket::new(
        socket2::Domain::for_address(addr),
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )?;
    bind_device(&sock, device);
    sock.bind(&addr.into())?;
    sock.set_nonblocking(true)?;
    tokio::net::UdpSocket::from_std(sock.into())
}

/// TCP-Listener binden, optional an eine Schnittstelle (wie `bind_udp`).
pub fn bind_tcp(
    addr: SocketAddr,
    device: Option<&str>,
) -> std::io::Result<tokio::net::TcpListener> {
    let sock = socket2::Socket::new(
        socket2::Domain::for_address(addr),
        socket2::Type::STREAM,
        Some(socket2::Protocol::TCP),
    )?;
    // Schneller Neustart nach Stopp/Rebind (TIME_WAIT)
    sock.set_reuse_address(true)?;
    bind_device(&sock, device);
    sock.bind(&addr.into())?;
    sock.listen(128)?;
    sock.set_nonblocking(true)?;
    tokio::net::TcpListener::from_std(sock.into())
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn bind_device(sock: &socket2::Socket, device: Option<&str>) {
    if let Some(d) = device {
        if let Err(e) = sock.bind_device(Some(d.as_bytes())) {
            // Ältere Kernel ohne CAP_NET_RAW: Bindung an die Adresse genügt meist
            tracing::debug!("SO_BINDTODEVICE {d}: {e}");
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn bind_device(_sock: &socket2::Socket, _device: Option<&str>) {}

/// Binden mit kurzer Wiederholung, solange der Port noch belegt ist: Beim
/// Neubinden (DHCP) gibt der gerade abgebrochene Task seinen Socket erst frei,
/// wenn die Laufzeit ihn verworfen hat (max. ~1 s).
async fn retry_in_use<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut tries = 0;
    loop {
        match f() {
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse && tries < 10 => {
                tries += 1;
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            r => return r,
        }
    }
}

/// Fehler beim Binden: Text + ob der Port belegt bzw. ohne Rechte nicht nutzbar ist
/// (dann darf ports.rs einen anderen Port wählen).
#[derive(Debug)]
struct BindErr {
    msg: String,
    port: Option<crate::ports::Reason>,
}

impl BindErr {
    fn io(msg: String, e: &std::io::Error) -> Self {
        let port = match e.kind() {
            std::io::ErrorKind::AddrInUse => Some(crate::ports::Reason::InUse),
            std::io::ErrorKind::PermissionDenied => Some(crate::ports::Reason::NoPermission),
            _ => None,
        };
        Self { msg, port }
    }
    fn other(msg: &str) -> Self {
        Self {
            msg: msg.to_string(),
            port: None,
        }
    }
}

/// Server-Task für eine gebundene Adresse starten.
async fn spawn_server(
    state: &Arc<AppState>,
    svc: Svc,
    addr: SocketAddr,
    device: Option<String>,
    sftp_cfg: Option<&Arc<russh::server::Config>>,
) -> Result<JoinHandle<()>, BindErr> {
    let st = state.clone();
    match svc {
        Svc::Tftp => {
            let sock = retry_in_use(|| bind_udp(addr, device.as_deref()))
                .await
                .map_err(|e| BindErr::io(format!("udp/{addr}: {e}"), &e))?;
            Ok(tokio::spawn(async move {
                if let Err(e) = crate::tftp::run(st, sock, device).await {
                    tracing::error!("TFTP-Server {addr}: {e}");
                }
            }))
        }
        Svc::Sftp => {
            let listener = retry_in_use(|| bind_tcp(addr, device.as_deref()))
                .await
                .map_err(|e| BindErr::io(format!("tcp/{addr}: {e}"), &e))?;
            let cfg = sftp_cfg
                .cloned()
                .ok_or_else(|| BindErr::other("SFTP-Konfiguration fehlt"))?;
            Ok(tokio::spawn(async move {
                if let Err(e) = crate::sftp_server::run(st, listener, cfg).await {
                    tracing::error!("SFTP-Server {addr}: {e}");
                }
            }))
        }
    }
}

fn sftp_cfg(state: &Arc<AppState>, svc: Svc) -> Result<Option<Arc<russh::server::Config>>, String> {
    match svc {
        Svc::Sftp => crate::sftp_server::config(state)
            .map(Some)
            .map_err(|e| format!("SFTP-Host-Key: {e}")),
        Svc::Tftp => Ok(None),
    }
}

/// Instanz auf einer Schnittstelle (neu) starten. Hat die Schnittstelle (noch)
/// keine IPv4-Adresse, wartet die Instanz (Ok); der Wächter bindet sie später.
async fn start_instance(state: &Arc<AppState>, svc: Svc, iface: &str) -> Result<(), String> {
    match start_instance_at(state, svc, iface).await {
        Err((e, Some(reason))) => {
            // Port inzwischen von einem anderen Programm belegt: freien Port wählen und
            // alle Instanzen des Dienstes auf ihn umziehen (gleicher Port auf allen NICs)
            let Some(new) = crate::ports::reassign(svc.ports_svc(), reason) else {
                return Err(e);
            };
            let others: Vec<String> = {
                let mut g = INNER.lk();
                g.inst
                    .iter_mut()
                    .filter_map(|((s, n), i)| {
                        (*s == svc && n != iface && i.running()).then(|| n.clone())
                    })
                    .collect()
            };
            for n in others {
                if let Err((e, _)) = start_instance_at(state, svc, &n).await {
                    tracing::warn!("{}-Server {n} auf Port {new}: {e}", svc.name());
                }
            }
            start_instance_at(state, svc, iface)
                .await
                .map_err(|(e, _)| e)
        }
        r => r.map_err(|(e, _)| e),
    }
}

/// Wie [`start_instance`], ohne Ausweichen; im Fehlerfall mit Grund, wenn der Port
/// auf allen Adressen belegt bzw. nicht erlaubt war.
async fn start_instance_at(
    state: &Arc<AppState>,
    svc: Svc,
    iface: &str,
) -> Result<(), (String, Option<crate::ports::Reason>)> {
    let port = svc.port();
    let ips = iface_ips(iface);
    let cfg = sftp_cfg(state, svc).map_err(|e| (e, None))?;
    let mut tasks = Vec::new();
    let mut listen = Vec::new();
    let mut errors = Vec::new();
    let mut reasons = Vec::new();
    // Alte Instanz zuerst freigeben (gleicher Port, gleiche Adresse)
    if let Some(mut old) = INNER.lk().inst.remove(&(svc, iface.to_string())) {
        old.abort();
    }
    for ip in &ips {
        let addr = SocketAddr::from((*ip, port));
        match spawn_server(state, svc, addr, Some(iface.to_string()), cfg.as_ref()).await {
            Ok(t) => {
                tasks.push(t);
                listen.push(addr.to_string());
            }
            Err(e) => {
                errors.push(e.msg);
                reasons.push(e.port);
            }
        }
    }
    let error = (!errors.is_empty()).then(|| errors.join("; "));
    let ok = !tasks.is_empty();
    // Nur wenn der Port auf jeder Adresse am Port scheiterte, ist er das Problem
    let port_reason = if !ok && !reasons.is_empty() && reasons.iter().all(|r| r.is_some()) {
        reasons[0]
    } else {
        None
    };
    INNER.lk().inst.insert(
        (svc, iface.to_string()),
        Instance {
            tasks,
            ips: if ok { ips.clone() } else { Vec::new() },
            listen: listen.clone(),
            error: error.clone(),
        },
    );
    if ok {
        crate::applog::app(
            crate::applog::Level::Info,
            "firmware",
            "service.start",
            &format!(
                "{}-Server auf {iface} gestartet: {}",
                svc.name(),
                listen.join(", ")
            ),
            None,
        );
        Ok(())
    } else if ips.is_empty() {
        Ok(())
    } else {
        Err((
            format!(
                "{}-Server auf {iface} konnte nicht starten: {}",
                svc.name(),
                error.unwrap_or_default()
            ),
            port_reason,
        ))
    }
}

fn stop_instance(svc: Svc, iface: &str) {
    let had = INNER
        .lk()
        .inst
        .remove(&(svc, iface.to_string()))
        .map(|mut i| {
            let r = i.running();
            i.abort();
            r
        })
        .unwrap_or(false);
    if had {
        crate::applog::app(
            crate::applog::Level::Info,
            "firmware",
            "service.stop",
            &format!("{}-Server auf {iface} gestoppt", svc.name()),
            None,
        );
    }
}

/// Erzwungener Dienst (TFTP_SERVER/SFTP_SERVER=on): wie bisher auf allen
/// konfigurierten Adressen (*_LISTEN_ADDR, Default 0.0.0.0).
async fn start_forced(state: &Arc<AppState>, svc: Svc) -> Result<(), String> {
    let port = svc.port();
    let cfg = sftp_cfg(state, svc)?;
    let mut tasks = Vec::new();
    let mut listen = Vec::new();
    let mut errors = Vec::new();
    for ip in crate::listen_addrs(svc.listen_var()) {
        let addr = SocketAddr::from((ip, port));
        match spawn_server(state, svc, addr, None, cfg.as_ref()).await {
            Ok(t) => {
                tasks.push(t);
                listen.push(addr.to_string());
            }
            Err(e) => errors.push(e.msg),
        }
    }
    let error = (!errors.is_empty()).then(|| errors.join("; "));
    let ok = !tasks.is_empty();
    *INNER.lk().forced_inst(svc) = Instance {
        tasks,
        ips: Vec::new(),
        listen: listen.clone(),
        error: error.clone(),
    };
    if ok {
        crate::applog::app(
            crate::applog::Level::Info,
            "firmware",
            "service.start",
            &format!("{}-Server gestartet: {}", svc.name(), listen.join(", ")),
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

// ---------------------------------------------------------------------------
// Anzeige
// ---------------------------------------------------------------------------

/// Zustand einer Instanz für die Oberfläche.
pub fn iface_status(svc: Svc, iface: &str) -> serde_json::Value {
    let mut g = INNER.lk();
    let on = g.choice.get(svc).iter().any(|n| n == iface);
    match g.inst.get_mut(&(svc, iface.to_string())) {
        Some(i) => {
            let running = i.running();
            json!({
                "on": on,
                "running": running,
                "waiting": on && !running && i.error.is_none(),
                "listen": i.listen.clone(),
                "error": i.error.clone(),
            })
        }
        None => json!({"on": on, "running": false, "waiting": on, "listen": [], "error": null}),
    }
}

/// Läuft der Dienst auf dieser Adresse (für die Download-Adressen)?
pub fn serves_addr(svc: Svc, iface: &str, ip: &str) -> bool {
    let mut g = INNER.lk();
    if svc.forced() {
        let i = g.forced_inst(svc);
        if !i.running() {
            return false;
        }
        let port = svc.port();
        return i
            .listen
            .iter()
            .any(|l| l == &format!("{ip}:{port}") || l == &format!("0.0.0.0:{port}"));
    }
    match g.inst.get_mut(&(svc, iface.to_string())) {
        Some(i) => i.running() && i.ips.iter().any(|a| a.to_string() == ip),
        None => false,
    }
}

/// Gesamtzustand eines Dienstes: läuft, erzwungen, Port, Obergrenze, Fehler.
pub fn status_json(svc: Svc) -> serde_json::Value {
    let running = is_running(svc);
    let mut g = INNER.lk();
    let forced = svc.forced();
    let chosen = g.choice.get(svc).clone();
    let (listen, errors): (Vec<String>, Vec<String>) = if forced {
        let i = g.forced_inst(svc);
        (i.listen.clone(), i.error.clone().into_iter().collect())
    } else {
        let mut l = Vec::new();
        let mut e = Vec::new();
        for ((s, n), i) in g.inst.iter() {
            if *s != svc {
                continue;
            }
            l.extend(i.listen.iter().cloned());
            if let Some(err) = &i.error {
                e.push(format!("{n}: {err}"));
            }
        }
        (l, e)
    };
    json!({
        "enabled": running,
        "running": running,
        "forced": forced,
        "env": svc.env_var(),
        "chosen": !chosen.is_empty(),
        "ifaces": chosen,
        "max": max_ifaces(),
        "port": svc.port(),
        "listen": listen,
        "error": (!errors.is_empty()).then(|| errors.join("; ")),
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
        c.get_mut(Svc::Sftp).push("eth1".into());
        let text = serde_json::to_string(&c).unwrap();
        let back = Choice::parse(&text, &[]).unwrap();
        assert_eq!(back, c);
        // Leere Datei: alles aus
        assert_eq!(Choice::parse("{}", &[]).unwrap(), Choice::default());
    }

    #[test]
    fn choice_migrates_old_bools() {
        let all = vec!["eth0".to_string(), "eth1".to_string()];
        let c = Choice::parse(r#"{"tftp": true, "sftp": false}"#, &all).unwrap();
        assert_eq!(c.tftp, all);
        assert!(c.sftp.is_empty());
    }

    #[test]
    fn choice_drops_bad_names_and_duplicates() {
        let c = Choice::parse(r#"{"tftp": ["eth0", "eth0", "../x", ""]}"#, &[]).unwrap();
        assert_eq!(c.tftp, vec!["eth0".to_string()]);
    }

    #[test]
    fn iface_names() {
        assert!(valid_iface_name("eth0"));
        assert!(valid_iface_name("eth0.10"));
        assert!(valid_iface_name("enp3s0f1"));
        assert!(!valid_iface_name("../etc"));
        assert!(!valid_iface_name("a/b"));
        assert!(!valid_iface_name("abcdefghijklmnop"));
    }

    #[test]
    fn hidden_ifaces() {
        assert!(hidden_iface("docker0"));
        assert!(hidden_iface("veth12ab"));
        assert!(!hidden_iface("eth3"));
        assert!(!hidden_iface("wlan0"));
    }

    #[tokio::test]
    async fn two_instances_same_port_different_ips() {
        // Gleicher Port auf zwei Adressen (wie zwei NICs): beide binden
        let a = bind_udp("127.0.0.1:0".parse().unwrap(), None).unwrap();
        let port = a.local_addr().unwrap().port();
        let b = bind_udp(SocketAddr::from(([127, 0, 0, 2], port)), None);
        assert!(b.is_ok(), "zweite Adresse, gleicher Port: {b:?}");
        let t1 = bind_tcp("127.0.0.1:0".parse().unwrap(), None).unwrap();
        let tp = t1.local_addr().unwrap().port();
        assert!(bind_tcp(SocketAddr::from(([127, 0, 0, 2], tp)), None).is_ok());
    }
}
