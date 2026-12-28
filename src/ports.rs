//! Automatische Portwahl bei Portkonflikten (seit v1.89).
//!
//! Auf dem NETGEAR Align Controller (Host-Netz) oder einem anderen Linux-System können
//! andere Apps dieselben Ports belegen wie AV Pilot (Weboberfläche, TFTP, SFTP,
//! SNMP-Traps). Vor dem Binden prüft AV Pilot deshalb jeden Port und weicht – falls
//! nötig – auf den bestmöglichen freien Port aus:
//!
//! 1. eingestellter Port (Admin-Menü „Einstellungen“ > Umgebungsvariable > Standard),
//! 2. der beim letzten Start gewählte Ausweichport (damit Geräte, die schon darauf
//!    eingestellt sind, weiter funktionieren),
//! 3. die üblichen Ausweichports des Dienstes (z. B. 8081/8088 für die Weboberfläche,
//!    6969 für TFTP),
//! 4. ein kleiner Bereich dahinter.
//!
//! Gründe für eine Anpassung:
//! - `in_use`: ein anderes Programm nutzt den Port bereits,
//! - `no_permission`: Ports unter 1024 darf nur ein Programm mit Administratorrechten
//!   öffnen; AV Pilot läuft aus Sicherheitsgründen ohne diese Rechte,
//! - `collision`: zwei Dienste von AV Pilot sind auf denselben Port eingestellt,
//! - `browser_blocked`: Browser sperren bestimmte Ports aus Sicherheitsgründen
//!   (z. B. 6000, 6667, 10080) – die Oberfläche wäre dort nicht erreichbar.
//!
//! Ein von Hand eingestellter Port bleibt maßgeblich, solange er nutzbar ist.
//! `PORT_AUTO=off` schaltet das Ausweichen ganz ab (Port wird genau so verwendet wie
//! eingestellt, Konflikte werden nur angezeigt).
//!
//! Das Ergebnis steht in `DATA_DIR/ports.json` (auch für `av-pilot healthcheck`, der
//! als eigener Prozess den tatsächlichen Port der Weboberfläche braucht) und im
//! Einrichtungsassistenten (Schritt „Ports“).

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};

use serde::{Deserialize, Serialize};

use crate::sync::RwLockExt;

pub const FILE: &str = "ports.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Svc {
    Web,
    Tls,
    Sftp,
    Tftp,
    Trap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Proto {
    Tcp,
    Udp,
}

/// Reihenfolge der Prüfung: Weboberfläche zuerst (wichtigster Zugang).
pub const ALL: [Svc; 5] = [Svc::Web, Svc::Tls, Svc::Sftp, Svc::Tftp, Svc::Trap];

impl Svc {
    pub fn id(self) -> &'static str {
        match self {
            Svc::Web => "web",
            Svc::Tls => "tls",
            Svc::Sftp => "sftp",
            Svc::Tftp => "tftp",
            Svc::Trap => "trap",
        }
    }
    /// Einstellung im Admin-Menü bzw. Umgebungsvariable.
    pub fn key(self) -> &'static str {
        match self {
            Svc::Web => "PORT",
            Svc::Tls => "TLS_PORT",
            Svc::Sftp => "SFTP_SERVER_PORT",
            Svc::Tftp => "TFTP_SERVER_PORT",
            Svc::Trap => "SNMP_TRAP_PORT",
        }
    }
    /// Standardwert von AV Pilot.
    pub fn default_port(self) -> u16 {
        match self {
            Svc::Web => 8080,
            Svc::Tls => 8443,
            Svc::Sftp => 2222,
            Svc::Tftp => 1069,
            Svc::Trap => 1162,
        }
    }
    /// Üblicher Port des Protokolls (für die Erklärung im Assistenten).
    pub fn protocol_port(self) -> u16 {
        match self {
            Svc::Web => 443,
            Svc::Tls => 443,
            Svc::Sftp => 22,
            Svc::Tftp => 69,
            Svc::Trap => 162,
        }
    }
    pub fn proto(self) -> Proto {
        match self {
            Svc::Tftp | Svc::Trap => Proto::Udp,
            _ => Proto::Tcp,
        }
    }
    /// Bevorzugte Ausweichports (in dieser Reihenfolge), danach `scan`.
    fn alternates(self) -> &'static [u16] {
        match self {
            Svc::Web => &[8081, 8088, 8880, 8000, 8008, 18080],
            Svc::Tls => &[8444, 9443, 8843, 18443],
            Svc::Sftp => &[2223, 2022, 8022, 22222],
            Svc::Tftp => &[6969, 1070, 10069, 16969],
            Svc::Trap => &[10162, 11162, 1163, 16162],
        }
    }
    fn scan(self) -> std::ops::RangeInclusive<u16> {
        match self {
            Svc::Web => 8082..=8099,
            Svc::Tls => 8445..=8499,
            Svc::Sftp => 2224..=2299,
            Svc::Tftp => 10070..=10099,
            Svc::Trap => 10163..=10199,
        }
    }
    /// Adressliste, auf der der Dienst lauscht (zum Prüfen).
    fn listen_var(self) -> &'static str {
        match self {
            Svc::Web | Svc::Tls => "WEB_LISTEN_ADDRS",
            Svc::Sftp => "SFTP_LISTEN_ADDR",
            Svc::Tftp => "TFTP_LISTEN_ADDR",
            Svc::Trap => "SNMP_TRAP_LISTEN_ADDR",
        }
    }
    fn browser(self) -> bool {
        matches!(self, Svc::Web | Svc::Tls)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    InUse,
    NoPermission,
    Collision,
    BrowserBlocked,
}

impl Reason {
    fn text(self) -> &'static str {
        match self {
            Reason::InUse => "von einem anderen Programm belegt",
            Reason::NoPermission => "nur mit Administratorrechten nutzbar",
            Reason::Collision => "von einem anderen Dienst von AV Pilot genutzt",
            Reason::BrowserBlocked => "von Browsern aus Sicherheitsgründen gesperrt",
        }
    }
}

/// Ergebnis für einen Dienst.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub svc: Svc,
    pub proto: Proto,
    /// eingestellter Port (Admin-Menü > Umgebung > Standard)
    pub configured: u16,
    /// tatsächlich genutzter Port
    pub effective: u16,
    /// Standardwert von AV Pilot
    pub default: u16,
    /// üblicher Port des Protokolls
    pub protocol: u16,
    /// eingestellter Port weicht vom Standard ab (von Hand gesetzt)
    pub manual: bool,
    /// Warum der eingestellte Port nicht genutzt wird (bzw. bei PORT_AUTO=off: nicht
    /// nutzbar wäre)
    pub reason: Option<Reason>,
    /// kein freier Ausweichport gefunden oder Ausweichen abgeschaltet
    pub unresolved: bool,
    /// Dienst wird in dieser Konfiguration gar nicht gestartet (z. B. TLS_PORT außer
    /// im Modus both, Trap-Empfänger aus)
    pub inactive: bool,
    /// seit wann der Ausweichport gilt (Unix-Zeit)
    pub since: Option<i64>,
}

impl Entry {
    pub fn changed(&self) -> bool {
        self.effective != self.configured
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub auto: bool,
    pub updated_at: i64,
    pub entries: Vec<Entry>,
}

static CUR: LazyLock<RwLock<Option<Snapshot>>> = LazyLock::new(|| RwLock::new(None));
static DIR: LazyLock<RwLock<Option<PathBuf>>> = LazyLock::new(|| RwLock::new(None));

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Eingestellter Port eines Dienstes (ohne Prüfung).
pub fn configured(svc: Svc) -> u16 {
    crate::appcfg::var(svc.key())
        .ok()
        .and_then(|p| p.trim().parse().ok())
        .filter(|p: &u16| *p > 0)
        .unwrap_or(svc.default_port())
}

/// Ausweichen erlaubt (`PORT_AUTO`, Standard an)?
pub fn auto_enabled() -> bool {
    !crate::appcfg::var("PORT_AUTO")
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "off" | "0" | "false" | "no"
            )
        })
        .unwrap_or(false)
}

/// Tatsächlicher Port eines Dienstes. Vor [`init`] (oder im healthcheck-Prozess ohne
/// [`init`]) der eingestellte Port bzw. der zuletzt gespeicherte.
pub fn get(svc: Svc) -> u16 {
    if let Some(s) = CUR.rd().as_ref() {
        if let Some(e) = s.entries.iter().find(|e| e.svc == svc) {
            return e.effective;
        }
    }
    configured(svc)
}

/// Aktueller Stand (für Assistent/API).
pub fn snapshot() -> Snapshot {
    CUR.rd().clone().unwrap_or_else(|| Snapshot {
        auto: auto_enabled(),
        updated_at: 0,
        entries: ALL.iter().map(|s| plain_entry(*s)).collect(),
    })
}

fn plain_entry(svc: Svc) -> Entry {
    let c = configured(svc);
    Entry {
        svc,
        proto: svc.proto(),
        configured: c,
        effective: c,
        default: svc.default_port(),
        protocol: svc.protocol_port(),
        manual: c != svc.default_port(),
        reason: None,
        unresolved: false,
        inactive: !active(svc),
        since: None,
    }
}

/// Wird der Dienst in der aktuellen Konfiguration gestartet (bzw. kann er von der
/// Oberfläche gestartet werden)?
fn active(svc: Svc) -> bool {
    let mode = crate::appcfg::var("TLS_MODE")
        .unwrap_or_else(|_| "https".into())
        .to_ascii_lowercase();
    match svc {
        Svc::Tls => mode == "both",
        Svc::Trap => !crate::appcfg::var("SNMP_TRAP")
            .map(|v| v.eq_ignore_ascii_case("off") || v == "0")
            .unwrap_or(false),
        _ => true,
    }
}

/// Gespeicherter Stand des letzten Starts (healthcheck, Ausweichport merken).
pub fn load(dd: &Path) -> Option<Snapshot> {
    let t = std::fs::read_to_string(dd.join(FILE)).ok()?;
    serde_json::from_str(&t).ok()
}

/// Tatsächlicher Port aus `ports.json` (für den healthcheck-Prozess).
pub fn saved_port(dd: &Path, svc: Svc) -> Option<u16> {
    load(dd)?
        .entries
        .into_iter()
        .find(|e| e.svc == svc && e.configured == configured(svc))
        .map(|e| e.effective)
}

fn save(dd: &Path, s: &Snapshot) {
    match serde_json::to_vec_pretty(s) {
        Ok(b) => {
            if let Err(e) = crate::fsutil::atomic_write(&dd.join(FILE), &b) {
                tracing::warn!("{FILE}: {e}");
            }
        }
        Err(e) => tracing::warn!("{FILE}: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Prüfen
// ---------------------------------------------------------------------------

/// Von Chrome/Firefox gesperrte Ports (Fetch-Standard „bad ports“).
pub const BROWSER_BLOCKED: &[u16] = &[
    1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102,
    103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465,
    512, 513, 514, 515, 526, 530, 531, 532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993,
    995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666, 6667, 6668,
    6669, 6679, 6697, 10080,
];

/// Ports, die AV Pilot nie als Ausweichport wählt: verbreitete Dienste anderer
/// Programme (Datenbanken, Fernwartung, AV-Steuerprotokolle), damit ein Ausweichen
/// keinen neuen Konflikt schafft.
const AVOID: &[u16] = &[
    1433, 1521, 1710, 1883, 2000, 3306, 3389, 5000, 5353, 5432, 5900, 5901, 5960, 6379, 8000, 8883,
    9000, 9100, 9200, 11211, 27017,
];

/// Ergebnis einer Probebindung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Free,
    InUse,
    NoPermission,
}

/// Port auf einer Adresse probeweise binden (sofort wieder freigeben). Andere Fehler
/// (z. B. Adresse gerade nicht vorhanden) sind kein Portproblem: gilt als frei.
pub fn probe(proto: Proto, ip: IpAddr, port: u16) -> Probe {
    use socket2::{Domain, Protocol, Socket, Type};
    let addr = SocketAddr::new(ip, port);
    let dom = Domain::for_address(addr);
    let r = match proto {
        Proto::Tcp => Socket::new(dom, Type::STREAM, Some(Protocol::TCP)).and_then(|s| {
            // wie die echten Listener (tokio): TIME_WAIT des eigenen Vorgängers ist kein Konflikt
            s.set_reuse_address(true)?;
            if ip.is_ipv6() {
                let _ = s.set_only_v6(true);
            }
            s.bind(&addr.into())?;
            s.listen(1)
        }),
        Proto::Udp => Socket::new(dom, Type::DGRAM, Some(Protocol::UDP)).and_then(|s| {
            if ip.is_ipv6() {
                let _ = s.set_only_v6(true);
            }
            s.bind(&addr.into())
        }),
    };
    match r {
        Ok(()) => Probe::Free,
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => Probe::InUse,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Probe::NoPermission,
        Err(_) => Probe::Free,
    }
}

fn probe_all(proto: Proto, ips: &[IpAddr], port: u16) -> Probe {
    for ip in ips {
        match probe(proto, *ip, port) {
            Probe::Free => {}
            p => return p,
        }
    }
    Probe::Free
}

fn listen_ips(svc: Svc) -> Vec<IpAddr> {
    let v = crate::listen_addrs(svc.listen_var());
    if v.is_empty() {
        vec![IpAddr::V4(Ipv4Addr::UNSPECIFIED)]
    } else {
        v
    }
}

/// Bestmöglichen Port wählen. `taken` = bereits vergebene Ports anderer eigener
/// Dienste (gleiches Protokoll), `previous` = Ausweichport vom letzten Start.
/// `check` prüft einen Port (austauschbar für Tests).
pub fn choose(
    svc: Svc,
    configured: u16,
    previous: Option<u16>,
    taken: &[u16],
    auto: bool,
    check: &mut dyn FnMut(u16) -> Probe,
) -> (u16, Option<Reason>, bool) {
    let reason = if taken.contains(&configured) {
        Some(Reason::Collision)
    } else if svc.browser() && BROWSER_BLOCKED.contains(&configured) {
        Some(Reason::BrowserBlocked)
    } else {
        match check(configured) {
            Probe::Free => None,
            Probe::InUse => Some(Reason::InUse),
            Probe::NoPermission => Some(Reason::NoPermission),
        }
    };
    let Some(reason) = reason else {
        return (configured, None, false);
    };
    if !auto {
        return (configured, Some(reason), true);
    }
    let mut cands: Vec<u16> = Vec::new();
    if let Some(p) = previous {
        cands.push(p);
    }
    cands.push(svc.default_port());
    cands.extend_from_slice(svc.alternates());
    cands.extend(svc.scan());
    let mut seen = std::collections::HashSet::new();
    for p in cands {
        if p == configured || !seen.insert(p) || p < 1024 || taken.contains(&p) {
            continue;
        }
        if svc.browser() && BROWSER_BLOCKED.contains(&p) {
            continue;
        }
        // Vermeidungsliste gilt nicht für Port des letzten Starts/Standard
        if AVOID.contains(&p) && Some(p) != previous && p != svc.default_port() {
            continue;
        }
        if check(p) == Probe::Free {
            return (p, Some(reason), false);
        }
    }
    (configured, Some(reason), true)
}

fn log_entry(e: &Entry) {
    if e.inactive {
        return;
    }
    let Some(r) = e.reason else { return };
    let what = format!(
        "{} {}/{}: Port {} {}",
        name(e.svc),
        match e.proto {
            Proto::Tcp => "tcp",
            Proto::Udp => "udp",
        },
        e.configured,
        e.configured,
        r.text()
    );
    if e.unresolved {
        let msg = if auto_enabled() {
            format!("{what} – kein freier Ausweichport gefunden")
        } else {
            format!("{what} – automatische Portwahl ist aus (PORT_AUTO=off)")
        };
        tracing::warn!("{msg}");
        crate::applog::app(
            crate::applog::Level::Warn,
            "system",
            "ports.conflict",
            &msg,
            None,
        );
    } else {
        let msg = format!("{what} – nutzt stattdessen Port {}", e.effective);
        tracing::warn!("{msg}");
        crate::applog::app(
            crate::applog::Level::Warn,
            "system",
            "ports.changed",
            &msg,
            None,
        );
    }
}

pub fn name(svc: Svc) -> &'static str {
    match svc {
        Svc::Web => "Weboberfläche",
        Svc::Tls => "HTTPS (Modus both)",
        Svc::Sftp => "SFTP-Server",
        Svc::Tftp => "TFTP-Server",
        Svc::Trap => "SNMP-Trap-Empfänger",
    }
}

/// Beim Start (bevor irgendein Dienst bindet): alle Ports prüfen, Ausweichports
/// wählen, Ergebnis speichern. Mehrfacher Aufruf (nach einer Wiederherstellung) ist
/// erlaubt.
pub fn init(dd: &Path) {
    *DIR.wr() = Some(dd.to_path_buf());
    let prev = load(dd);
    // zweiter Aufruf beim Start (nach dem Wartebetrieb): nur Neues ins Log
    let logged = CUR.rd().clone();
    let auto = auto_enabled();
    let mut taken: BTreeMap<(u8, u16), Svc> = BTreeMap::new();
    let mut entries = Vec::new();
    for svc in ALL {
        let mut e = plain_entry(svc);
        let pk = |p: Proto| if p == Proto::Tcp { 0u8 } else { 1u8 };
        if !e.inactive {
            let old = prev
                .as_ref()
                .and_then(|s| s.entries.iter().find(|x| x.svc == svc).cloned());
            // Ausweichport vom letzten Start nur, wenn die Einstellung gleich geblieben ist
            let previous = old
                .as_ref()
                .filter(|o| o.configured == e.configured && o.changed())
                .map(|o| o.effective);
            let t: Vec<u16> = taken
                .keys()
                .filter(|(p, _)| *p == pk(svc.proto()))
                .map(|(_, port)| *port)
                .collect();
            let ips = listen_ips(svc);
            let proto = svc.proto();
            let (port, reason, unresolved) =
                choose(svc, e.configured, previous, &t, auto, &mut |p| {
                    probe_all(proto, &ips, p)
                });
            e.effective = port;
            e.reason = reason;
            e.unresolved = unresolved;
            if e.changed() {
                e.since = old
                    .filter(|o| o.effective == port && o.configured == e.configured)
                    .and_then(|o| o.since)
                    .or(Some(now()));
            }
            taken.insert((pk(proto), port), svc);
        }
        let same = logged
            .as_ref()
            .and_then(|l| l.entries.iter().find(|x| x.svc == svc))
            .is_some_and(|x| {
                x.effective == e.effective && x.reason == e.reason && x.configured == e.configured
            });
        if !same {
            log_entry(&e);
        }
        entries.push(e);
    }
    let snap = Snapshot {
        auto,
        updated_at: now(),
        entries,
    };
    save(dd, &snap);
    *CUR.wr() = Some(snap);
}

/// Zur Laufzeit (Firmware-Dienste werden erst bei Bedarf gestartet): Der Port ist
/// inzwischen von einem anderen Programm belegt. Neuen Port wählen (geprüft auf
/// allen Adressen), speichern und zurückgeben – `None`, wenn kein Ausweichen möglich.
pub fn reassign(svc: Svc, reason: Reason) -> Option<u16> {
    if !auto_enabled() {
        return None;
    }
    let cur = get(svc);
    let proto = svc.proto();
    let taken: Vec<u16> = {
        let g = CUR.rd();
        g.as_ref()
            .map(|s| {
                s.entries
                    .iter()
                    .filter(|e| e.svc != svc && e.proto == proto && !e.inactive)
                    .map(|e| e.effective)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut t = taken;
    t.push(cur);
    let ips = vec![IpAddr::V4(Ipv4Addr::UNSPECIFIED)];
    let configured = configured(svc);
    let mut check = |p: u16| probe_all(proto, &ips, p);
    // Eingestellter Port wieder frei? Dann zurück zu ihm.
    let port = if cur != configured
        && !t[..t.len() - 1].contains(&configured)
        && check(configured) == Probe::Free
    {
        configured
    } else {
        let (p, _, unresolved) = choose(svc, cur, None, &t, true, &mut check);
        if unresolved || p == cur {
            return None;
        }
        p
    };
    {
        let mut g = CUR.wr();
        let s = g.get_or_insert_with(snapshot_uninit);
        if let Some(e) = s.entries.iter_mut().find(|e| e.svc == svc) {
            e.effective = port;
            e.reason = (port != e.configured).then_some(reason);
            e.unresolved = false;
            e.since = (port != e.configured).then(now);
        }
        s.updated_at = now();
        if let Some(dd) = DIR.rd().as_ref() {
            save(dd, s);
        }
    }
    let msg = format!(
        "{}: Port {cur} {} – nutzt jetzt Port {port}",
        name(svc),
        reason.text()
    );
    tracing::warn!("{msg}");
    crate::applog::app(
        crate::applog::Level::Warn,
        "system",
        "ports.changed",
        &msg,
        None,
    );
    Some(port)
}

fn snapshot_uninit() -> Snapshot {
    Snapshot {
        auto: auto_enabled(),
        updated_at: now(),
        entries: ALL.iter().map(|s| plain_entry(*s)).collect(),
    }
}

/// Kennung der aktuellen Anpassungen (ändert sich, sobald ein anderer Port gilt):
/// für „gesehen und an den Geräten eingestellt“ im Einrichtungsassistenten.
pub fn fingerprint(s: &Snapshot) -> String {
    s.entries
        .iter()
        .filter(|e| !e.inactive && (e.changed() || e.unresolved))
        .map(|e| format!("{}:{}:{}", e.svc.id(), e.configured, e.effective))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(busy: &'static [u16], noperm_below: u16) -> impl FnMut(u16) -> Probe {
        move |p| {
            if p < noperm_below {
                Probe::NoPermission
            } else if busy.contains(&p) {
                Probe::InUse
            } else {
                Probe::Free
            }
        }
    }

    #[test]
    fn free_port_kept() {
        let mut c = fake(&[], 1024);
        assert_eq!(
            choose(Svc::Web, 8080, None, &[], true, &mut c),
            (8080, None, false)
        );
    }

    #[test]
    fn busy_port_moves_to_first_alternate() {
        let mut c = fake(&[8080], 1024);
        assert_eq!(
            choose(Svc::Web, 8080, None, &[], true, &mut c),
            (8081, Some(Reason::InUse), false)
        );
        let mut c = fake(&[1069], 1024);
        assert_eq!(
            choose(Svc::Tftp, 1069, None, &[], true, &mut c),
            (6969, Some(Reason::InUse), false)
        );
    }

    #[test]
    fn previous_alternate_preferred() {
        let mut c = fake(&[1162], 1024);
        assert_eq!(
            choose(Svc::Trap, 1162, Some(11162), &[], true, &mut c),
            (11162, Some(Reason::InUse), false)
        );
    }

    #[test]
    fn manual_privileged_port_falls_back_to_default() {
        // TFTP von Hand auf 69, ohne Rechte → Standard 1069
        let mut c = fake(&[], 1024);
        assert_eq!(
            choose(Svc::Tftp, 69, None, &[], true, &mut c),
            (1069, Some(Reason::NoPermission), false)
        );
    }

    #[test]
    fn manual_free_port_respected() {
        let mut c = fake(&[], 1024);
        assert_eq!(
            choose(Svc::Sftp, 4022, None, &[], true, &mut c),
            (4022, None, false)
        );
    }

    #[test]
    fn collision_between_own_services() {
        let mut c = fake(&[], 1024);
        // TFTP und Trap beide auf udp/1162
        assert_eq!(
            choose(Svc::Trap, 1162, None, &[1162], true, &mut c),
            (10162, Some(Reason::Collision), false)
        );
    }

    #[test]
    fn browser_blocked_web_port() {
        let mut c = fake(&[], 1024);
        assert_eq!(
            choose(Svc::Web, 6000, None, &[], true, &mut c),
            (8080, Some(Reason::BrowserBlocked), false)
        );
        // SFTP darf 6000 nutzen (kein Browser)
        assert_eq!(
            choose(Svc::Sftp, 6000, None, &[], true, &mut c),
            (6000, None, false)
        );
    }

    #[test]
    fn auto_off_keeps_port_and_reports() {
        let mut c = fake(&[8080], 1024);
        assert_eq!(
            choose(Svc::Web, 8080, None, &[], false, &mut c),
            (8080, Some(Reason::InUse), true)
        );
    }

    #[test]
    fn nothing_free_unresolved() {
        let mut c = |_p: u16| Probe::InUse;
        let (p, r, u) = choose(Svc::Tls, 8443, None, &[], true, &mut c);
        assert_eq!((p, r, u), (8443, Some(Reason::InUse), true));
    }

    #[test]
    fn alternates_skip_avoid_and_blocked() {
        // 8081/8088/8880 belegt, 8000 steht auf der Vermeidungsliste → 8008
        let mut c = fake(&[8080, 8081, 8088, 8880], 1024);
        assert_eq!(
            choose(Svc::Web, 8080, None, &[], true, &mut c),
            (8008, Some(Reason::InUse), false)
        );
    }

    #[test]
    fn real_probe_detects_busy_ports() {
        let lo = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let t = std::net::TcpListener::bind((lo, 0)).unwrap();
        let tp = t.local_addr().unwrap().port();
        assert_eq!(probe(Proto::Tcp, lo, tp), Probe::InUse);
        let u = std::net::UdpSocket::bind((lo, 0)).unwrap();
        let up = u.local_addr().unwrap().port();
        assert_eq!(probe(Proto::Udp, lo, up), Probe::InUse);
        drop(t);
        drop(u);
        assert_eq!(probe(Proto::Tcp, lo, tp), Probe::Free);
        assert_eq!(probe(Proto::Udp, lo, up), Probe::Free);
    }

    #[test]
    fn fingerprint_only_changed() {
        let mut s = snapshot_uninit();
        assert_eq!(fingerprint(&s), "");
        let e = s.entries.iter_mut().find(|e| e.svc == Svc::Tftp).unwrap();
        e.effective = 6969;
        assert_eq!(fingerprint(&s), "tftp:1069:6969");
    }
}
