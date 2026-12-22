#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::Serialize;
use ssh2::Channel;

use crate::models::{Connection, ForwardRule, ForwardType};
use crate::ssh_client::open_session;
use crate::state::AppState;

/// Höchstzahl gleichzeitiger Verbindungen je Weiterleitung (-L/-D). Jede
/// Verbindung hält einen Thread und eine SSH-Anmeldung am Ziel.
const MAX_TUNNEL_CONNS: usize = 64;
/// So viele SSH-Anmeldungen einer Weiterleitung dürfen gleichzeitig im Aufbau
/// sein. Ein Browser über SOCKS öffnet Dutzende Verbindungen auf einmal; ohne
/// Bremse laufen die in die Grenzen des Zielgeräts (z. B. sshd MaxStartups).
const MAX_PARALLEL_LOGINS: usize = 4;
/// Eine Tunnel-Verbindung ohne Datenverkehr wird nach dieser Zeit beendet.
const TUNNEL_IDLE: Duration = Duration::from_secs(2 * 3600);
/// SOCKS5-Anmeldung: so viele Fehlversuche je Quell-IP …
const SOCKS_MAX_FAILS: u32 = 5;
/// … innerhalb dieses Fensters; danach wird die IP bis zum Ablauf abgewiesen.
const SOCKS_FAIL_WINDOW: Duration = Duration::from_secs(60);

/// Zählende Sperre (Semaphor) für gleichzeitige SSH-Anmeldungen.
struct Gate {
    free: Mutex<usize>,
    cv: std::sync::Condvar,
}

struct GatePermit<'a>(&'a Gate);

impl Gate {
    fn new(n: usize) -> Self {
        Gate {
            free: Mutex::new(n),
            cv: std::sync::Condvar::new(),
        }
    }
    /// Wartet auf einen freien Platz; None, wenn vorher gestoppt wird.
    fn acquire(&self, stop: &AtomicBool) -> Option<GatePermit<'_>> {
        // echte MutexGuard für die Condvar (nicht lk())
        let mut free = self
            .free
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if stop.load(Ordering::SeqCst) {
                return None;
            }
            if *free > 0 {
                *free -= 1;
                return Some(GatePermit(self));
            }
            free = self
                .cv
                .wait_timeout(free, Duration::from_millis(200))
                .map(|(g, _)| g)
                .unwrap_or_else(|e| e.into_inner().0);
        }
    }
}

impl Drop for GatePermit<'_> {
    fn drop(&mut self) {
        *self.0.free.lk() += 1;
        self.0.cv.notify_one();
    }
}

/// Zählt eine aktive Tunnel-Verbindung, solange der Wert lebt.
struct ActiveConn(Arc<AtomicUsize>);

impl Drop for ActiveConn {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Zustand der SOCKS5-Anmeldung einer Weiterleitung.
#[derive(Default)]
struct SocksAuth {
    /// SHA-256 der zuletzt erfolgreichen Kombination (spart PBKDF2 je Verbindung).
    cache: Mutex<Option<[u8; 32]>>,
    /// Nur eine Passwortprüfung (PBKDF2, 600 000 Runden) gleichzeitig.
    verify: Mutex<()>,
    /// Fehlversuche je Quell-IP: (Anzahl, Beginn des Fensters).
    fails: Mutex<HashMap<IpAddr, (u32, Instant)>>,
}

impl SocksAuth {
    /// true = diese Quell-IP hat zu viele Fehlversuche und wird abgewiesen.
    fn blocked(&self, peer: Option<IpAddr>) -> bool {
        let Some(ip) = peer else { return false };
        let mut f = self.fails.lk();
        match f.get(&ip) {
            Some((n, since)) if since.elapsed() < SOCKS_FAIL_WINDOW => *n >= SOCKS_MAX_FAILS,
            Some(_) => {
                f.remove(&ip);
                false
            }
            None => false,
        }
    }
    fn note_failure(&self, peer: Option<IpAddr>) {
        let Some(ip) = peer else { return };
        let mut f = self.fails.lk();
        if f.len() >= 1024 {
            f.retain(|_, (_, since)| since.elapsed() < SOCKS_FAIL_WINDOW);
            if f.len() >= 1024 {
                f.clear();
            }
        }
        let e = f.entry(ip).or_insert((0, Instant::now()));
        if e.1.elapsed() >= SOCKS_FAIL_WINDOW {
            *e = (0, Instant::now());
        }
        e.0 += 1;
    }
}

pub struct ForwardHandle {
    pub stop: Arc<AtomicBool>,
    pub status: Arc<RwLock<ForwardStatus>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ForwardStatus {
    pub state: String, // "starting" | "running" | "stopped" | "error"
    pub detail: String,
}

fn set_status(status: &RwLock<ForwardStatus>, state: &str, detail: String) {
    *status.wr() = ForwardStatus {
        state: state.to_string(),
        detail,
    };
}

pub fn rule_key(conn_id: &str, rule_id: &str) -> String {
    format!("{conn_id}/{rule_id}")
}

// ---------------------------------------------------------------------------
// Sicherheitsregeln für lokale Listener (Bind-Adresse, Quell-IPs, SOCKS5-Auth)
// ---------------------------------------------------------------------------

/// Wer darf Weiterleitungen auf Nicht-Loopback-Adressen (LAN, 0.0.0.0) anlegen
/// und starten? env FORWARD_PUBLIC = admin (Standard) | all | off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublicPolicy {
    Admin,
    All,
    Off,
}

pub fn public_policy() -> PublicPolicy {
    parse_public_policy(&crate::appcfg::var("FORWARD_PUBLIC").unwrap_or_default())
}

fn parse_public_policy(raw: &str) -> PublicPolicy {
    match raw.trim().to_ascii_lowercase().as_str() {
        "all" | "on" | "true" | "1" => PublicPolicy::All,
        "off" | "none" | "false" | "0" => PublicPolicy::Off,
        _ => PublicPolicy::Admin,
    }
}

/// Darf ein Benutzer (admin = Admin-Rechte) an diese Adresse binden?
pub fn public_bind_allowed(policy: PublicPolicy, is_admin: bool) -> bool {
    match policy {
        PublicPolicy::All => true,
        PublicPolicy::Admin => is_admin,
        PublicPolicy::Off => false,
    }
}

/// Bind-Adresse prüfen: nur "localhost" oder eine IP-Literal-Adresse
/// (keine Hostnamen, die später auf etwas anderes auflösen könnten).
pub fn parse_bind_addr(addr: &str) -> Result<IpAddr> {
    let a = addr.trim();
    if a.eq_ignore_ascii_case("localhost") {
        return Ok(IpAddr::from([127, 0, 0, 1]));
    }
    a.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .map_err(|_| {
            anyhow::anyhow!("Ungültige Bind-Adresse \"{a}\" (erlaubt: IP-Adresse oder localhost)")
        })
}

/// Lauscht der Listener nur lokal auf dem Gerät (127.0.0.0/8, ::1)?
pub fn is_loopback_bind(addr: &str) -> bool {
    parse_bind_addr(addr)
        .map(|ip| ip.is_loopback())
        .unwrap_or(false)
}

/// Braucht diese Regel einen lokalen Listener (L/D)? Remote (-R) lauscht auf dem Server.
pub fn has_local_listener(rule: &ForwardRule) -> bool {
    matches!(rule.ftype, ForwardType::Local | ForwardType::Dynamic)
}

/// CIDR-Liste parsen ("10.0.0.0/8, 192.168.1.5, fd00::/8"); nackte IPs = Host-Route.
pub fn parse_cidr_list(raw: &str) -> Vec<(IpAddr, u8)> {
    raw.split(',')
        .filter_map(|s| {
            let s = s.trim();
            if s.is_empty() {
                return None;
            }
            let (base, prefix) = match s.split_once('/') {
                Some((b, p)) => (
                    b.trim().parse::<IpAddr>().ok()?,
                    p.trim().parse::<u8>().ok()?,
                ),
                None => {
                    let ip = s.parse::<IpAddr>().ok()?;
                    (ip, if ip.is_ipv4() { 32 } else { 128 })
                }
            };
            Some((base, prefix))
        })
        .collect()
}

/// Standard-Quellnetze für Listener auf LAN-Adressen: Loopback + private Netze.
const DEFAULT_FORWARD_ALLOW: &str =
    "127.0.0.0/8,::1/128,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,fc00::/7,fe80::/10";

/// Erlaubte Quell-IPs für Listener auf Nicht-Loopback-Adressen (env FORWARD_ALLOW).
pub fn forward_allowlist() -> Vec<(IpAddr, u8)> {
    let raw = crate::appcfg::var("FORWARD_ALLOW").unwrap_or_default();
    if raw.trim().is_empty() {
        parse_cidr_list(DEFAULT_FORWARD_ALLOW)
    } else {
        parse_cidr_list(&raw)
    }
}

pub fn source_allowed(ip: IpAddr, list: &[(IpAddr, u8)]) -> bool {
    let ip = ip.to_canonical(); // ::ffff:192.168.1.5 → 192.168.1.5
    list.iter()
        .any(|(base, prefix)| crate::tftp::ip_in_cidr(ip, *base, *prefix))
}

/// Zielname zeigt auf dieses Gerät (Loopback, „alle Adressen“ oder localhost)?
pub fn target_is_local_name(host: &str) -> bool {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    let lower = h.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") || lower == "localhost.localdomain" {
        return true;
    }
    h.parse::<IpAddr>().map(target_is_local_ip).unwrap_or(false)
}

/// Aufgelöste Zieladresse liegt auf diesem Gerät (Loopback/unspezifiziert)?
pub fn target_is_local_ip(ip: IpAddr) -> bool {
    let ip = ip.to_canonical();
    ip.is_loopback() || ip.is_unspecified()
}

/// Prüft eine Regel vor dem Start/Speichern. `owner_admin` = Besitzer der
/// Verbindung bzw. handelnder Benutzer hat Admin-Rechte.
pub fn check_rule(rule: &ForwardRule, owner_admin: bool) -> Result<()> {
    check_rule_with(rule, owner_admin, public_policy())
}

fn check_rule_with(rule: &ForwardRule, owner_admin: bool, policy: PublicPolicy) -> Result<()> {
    if rule.bind_port == 0 {
        bail!("Ungültiger Port in Weiterleitungsregel");
    }
    // Remote (-R): Ziel ist ein Dienst, den AV Pilot selbst ansteuert. Loopback
    // (127.0.0.1, ::1, localhost, 0.0.0.0) wären die lokalen Dienste des
    // Controllers – das dürfen nur Admins zum SSH-Server freigeben (Audit N8).
    if rule.ftype == ForwardType::Remote && !owner_admin && target_is_local_name(&rule.target_host)
    {
        bail!(
            "Remote-Weiterleitung auf {} nicht erlaubt: Ziele auf diesem Gerät \
             (127.0.0.1/localhost) dürfen nur Admins freigeben",
            rule.target_host
        );
    }
    if !has_local_listener(rule) {
        return Ok(());
    }
    if rule.ftype == ForwardType::Local
        && (rule.target_host.trim().is_empty() || rule.target_port == 0)
    {
        bail!("Weiterleitung: Zielhost und Zielport angeben");
    }
    let ip = parse_bind_addr(&rule.bind_addr)?;
    let has_socks_auth = rule
        .socks_user
        .as_deref()
        .map(|u| !u.trim().is_empty())
        .unwrap_or(false)
        && rule.socks_pass_hash.is_some();
    if !ip.is_loopback() {
        if !public_bind_allowed(policy, owner_admin) {
            bail!(
                "Weiterleitung auf {} nicht erlaubt: Nur Admins dürfen an Netzwerk-Adressen \
                 binden (Normalbenutzer: 127.0.0.1; Einstellung FORWARD_PUBLIC)",
                rule.bind_addr
            );
        }
        if rule.ftype == ForwardType::Dynamic && !has_socks_auth {
            bail!(
                "SOCKS5-Proxy auf {} braucht Benutzername und Passwort \
                 (ohne Anmeldung nur auf 127.0.0.1)",
                rule.bind_addr
            );
        }
    }
    Ok(())
}

/// `actor_admin`: der startende Benutzer hat Admin-Rechte (beim Autostart:
/// der Besitzer der Verbindung bzw. true bei geteilten Legacy-Verbindungen).
pub fn start_forward(
    state: &Arc<AppState>,
    conn: &Connection,
    rule_id: &str,
    actor_admin: bool,
) -> Result<()> {
    let key = rule_key(&conn.id, rule_id);
    {
        let map = state.forwards.lk();
        if let Some(h) = map.get(&key) {
            if h.status.rd().state == "running" || h.status.rd().state == "starting" {
                bail!("Weiterleitung läuft bereits");
            }
        }
    }
    let rule = {
        if conn.protocol != crate::models::Protocol::Ssh {
            anyhow::bail!("Port-Weiterleitungen sind nur für SSH-Verbindungen verfügbar");
        }
        conn.forwards
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
            .context("Weiterleitungsregel nicht gefunden")?
    };
    // Bind-Adresse/SOCKS-Auth auch beim Start prüfen (Regeln aus älteren
    // Versionen oder von Hand bearbeitete store.json). Admin-Rechte von
    // handelndem Benutzer ODER Besitzer genügen.
    let owner_admin = match &conn.owner {
        None => true,
        Some(o) => state.auth.open_access() || state.auth.is_admin_user(o),
    };
    let may_local = actor_admin || owner_admin;
    check_rule(&rule, may_local)?;

    let handle = Arc::new(ForwardHandle {
        stop: Arc::new(AtomicBool::new(false)),
        status: Arc::new(RwLock::new(ForwardStatus {
            state: "starting".to_string(),
            detail: String::new(),
        })),
    });
    state
        .forwards
        .lock()
        .unwrap()
        .insert(key.clone(), handle.clone());

    let data_dir: PathBuf = state.data_dir.clone();
    let conn = conn.clone();
    thread::spawn(move || run_forward(data_dir, conn, rule, handle, may_local));
    Ok(())
}

pub fn stop_forward(state: &Arc<AppState>, conn_id: &str, rule_id: &str) -> Result<()> {
    let key = rule_key(conn_id, rule_id);
    let map = state.forwards.lk();
    match map.get(&key) {
        Some(h) => {
            h.stop.store(true, Ordering::SeqCst);
            Ok(())
        }
        None => bail!("Weiterleitung läuft nicht"),
    }
}

pub fn stop_all_for_connection(state: &Arc<AppState>, conn_id: &str) {
    let prefix = format!("{conn_id}/");
    let map = state.forwards.lk();
    for (k, h) in map.iter() {
        if k.starts_with(&prefix) {
            h.stop.store(true, Ordering::SeqCst);
        }
    }
}

pub fn statuses(state: &Arc<AppState>) -> serde_json::Value {
    let map = state.forwards.lk();
    let mut out = serde_json::Map::new();
    for (k, h) in map.iter() {
        out.insert(
            k.clone(),
            serde_json::to_value(&*h.status.rd()).unwrap_or_default(),
        );
    }
    serde_json::Value::Object(out)
}

/// Startet alle als "enabled" markierten Weiterleitungen (beim App-Start).
/// Vault-gebundene Verbindungen werden übersprungen (erst nach Login/Unlock startbar).
pub fn autostart(state: &Arc<AppState>) {
    // Legacy-Verbindungen und Team-Verbindungen von Admins (dazu werden
    // migrierte Legacy-Verbindungen): deren Zugangsdaten liegen im Team-Tresor
    // und sind ohne Benutzer-Login verfügbar.
    let conns: Vec<Connection> = {
        let store = state.store.rd();
        store
            .connections
            .iter()
            .filter(|c| match &c.owner {
                None => true,
                Some(o) => c.share_credentials && state.auth.is_admin_user(o),
            })
            .cloned()
            .map(|mut c| {
                if c.share_credentials {
                    if let Some(e) = crate::vault::team_get(state.auth.data_dir(), &c.id) {
                        c.password = e.password;
                        c.key_passphrase = e.key_passphrase;
                    }
                }
                c
            })
            .collect()
    };
    autostart_conns(state, conns);
}

/// Startet die aktivierten Weiterleitungen aller Verbindungen eines Benutzers
/// (nach Login/Unlock, wenn die Vault entsperrt ist).
pub fn autostart_for_user(state: &Arc<AppState>, username: &str, token: &str) {
    let conns: Vec<Connection> = {
        let store = state.store.rd();
        store
            .connections
            .iter()
            .filter(|c| {
                c.owner
                    .as_deref()
                    .map(|o| o.eq_ignore_ascii_case(username))
                    .unwrap_or(false)
            })
            .map(|c| {
                let mut c = c.clone();
                let (pw, kp) = crate::api::conn_secrets(state, Some(token), &c);
                c.password = pw;
                c.key_passphrase = kp;
                crate::sshca::attach(state, Some(username), &mut c);
                c
            })
            .collect()
    };
    autostart_conns(state, conns);
}

/// Stoppt alle Weiterleitungen der Verbindungen eines Benutzers (bei Logout).
pub fn stop_all_for_user(state: &Arc<AppState>, username: &str) {
    let ids: Vec<String> = {
        let store = state.store.rd();
        store
            .connections
            .iter()
            .filter(|c| {
                c.owner
                    .as_deref()
                    .map(|o| o.eq_ignore_ascii_case(username))
                    .unwrap_or(false)
            })
            .map(|c| c.id.clone())
            .collect()
    };
    let map = state.forwards.lk();
    for (k, h) in map.iter() {
        if ids.iter().any(|id| k.starts_with(&format!("{id}/"))) {
            h.stop.store(true, Ordering::SeqCst);
        }
    }
}

fn autostart_conns(state: &Arc<AppState>, conns: Vec<Connection>) {
    for conn in conns {
        for rule in conn.forwards.iter().filter(|r| r.enabled) {
            if let Err(e) = start_forward(state, &conn, &rule.id, false) {
                tracing::warn!("Autostart Weiterleitung {}/{}: {e}", conn.id, rule.id);
            }
        }
    }
}

fn run_forward(
    data_dir: PathBuf,
    conn: Connection,
    rule: ForwardRule,
    handle: Arc<ForwardHandle>,
    may_local: bool,
) {
    let result = match rule.ftype {
        ForwardType::Local | ForwardType::Dynamic => run_listener(&data_dir, &conn, &rule, &handle),
        ForwardType::Remote => run_remote(&data_dir, &conn, &rule, &handle, may_local),
    };
    if let Err(e) = result {
        set_status(&handle.status, "error", format!("{e:#}"));
    } else {
        set_status(&handle.status, "stopped", String::new());
    }
}

// ---------------------------------------------------------------------------
// Lokale (-L) und dynamische (-D, SOCKS5) Weiterleitung
// ---------------------------------------------------------------------------

fn run_listener(
    data_dir: &Path,
    conn: &Connection,
    rule: &ForwardRule,
    handle: &Arc<ForwardHandle>,
) -> Result<()> {
    let listener =
        TcpListener::bind((rule.bind_addr.as_str(), rule.bind_port)).with_context(|| {
            format!(
                "Bind an {}:{} fehlgeschlagen",
                rule.bind_addr, rule.bind_port
            )
        })?;
    listener.set_nonblocking(true)?;
    let desc = match rule.ftype {
        ForwardType::Dynamic => format!("SOCKS5 auf {}:{}", rule.bind_addr, rule.bind_port),
        _ => format!(
            "{}:{} → {}:{}",
            rule.bind_addr, rule.bind_port, rule.target_host, rule.target_port
        ),
    };
    set_status(&handle.status, "running", desc);

    // Listener auf LAN-Adressen: nur Quell-IPs aus FORWARD_ALLOW annehmen
    let allow = if is_loopback_bind(&rule.bind_addr) {
        None
    } else {
        Some(forward_allowlist())
    };
    let auth = Arc::new(SocksAuth::default());
    let logins = Arc::new(Gate::new(MAX_PARALLEL_LOGINS));
    let active = Arc::new(AtomicUsize::new(0));
    let mut last_full_warn: Option<Instant> = None;

    while !handle.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((sock, peer)) => {
                if let Some(list) = &allow {
                    if !source_allowed(peer.ip(), list) {
                        tracing::warn!(
                            "Weiterleitung {}:{}: Verbindung von {} abgelehnt (nicht in FORWARD_ALLOW)",
                            rule.bind_addr,
                            rule.bind_port,
                            peer.ip()
                        );
                        drop(sock);
                        continue;
                    }
                }
                if active.load(Ordering::SeqCst) >= MAX_TUNNEL_CONNS {
                    if last_full_warn.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
                        last_full_warn = Some(Instant::now());
                        tracing::warn!(
                            "Weiterleitung {}:{}: Obergrenze von {MAX_TUNNEL_CONNS} gleichzeitigen Verbindungen erreicht – weitere werden abgewiesen",
                            rule.bind_addr,
                            rule.bind_port
                        );
                    }
                    drop(sock);
                    continue;
                }
                active.fetch_add(1, Ordering::SeqCst);
                let counted = ActiveConn(active.clone());
                let dd = data_dir.to_path_buf();
                let c = conn.clone();
                let r = rule.clone();
                let auth = auth.clone();
                let logins = logins.clone();
                let stop = handle.stop.clone();
                thread::spawn(move || {
                    let _counted = counted;
                    let t = Tunnel {
                        data_dir: &dd,
                        conn: &c,
                        logins: &logins,
                        stop: &stop,
                    };
                    if r.ftype == ForwardType::Dynamic {
                        if let Err(e) = socks5_tunnel(&t, &r, &auth, sock, Some(peer.ip())) {
                            tracing::debug!("SOCKS5-Tunnel beendet: {e:#}");
                        }
                    } else if let Err(e) = direct_tunnel(&t, &r.target_host, r.target_port, sock) {
                        tracing::debug!("Tunnel beendet: {e:#}");
                    }
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => thread::sleep(Duration::from_millis(200)),
        }
    }
    Ok(())
}

/// Was jede Tunnel-Verbindung einer Weiterleitung braucht.
struct Tunnel<'a> {
    data_dir: &'a Path,
    conn: &'a Connection,
    logins: &'a Gate,
    stop: &'a AtomicBool,
}

impl Tunnel<'_> {
    /// SSH-Anmeldung und Kanal zum Ziel; höchstens `MAX_PARALLEL_LOGINS` zugleich.
    fn open_channel(&self, host: &str, port: u16) -> Result<(ssh2::Session, Channel)> {
        let _permit = self
            .logins
            .acquire(self.stop)
            .ok_or_else(|| anyhow::anyhow!("Weiterleitung wurde gestoppt"))?;
        let sess = open_session(self.conn, self.data_dir)?;
        let chan = sess
            .channel_direct_tcpip(host, port, None)
            .with_context(|| format!("Kanal zu {host}:{port} fehlgeschlagen"))?;
        sess.set_blocking(false);
        Ok((sess, chan))
    }
}

/// Öffnet eine neue SSH-Session und einen direct-tcpip-Kanal, dann Pump-Loop.
fn direct_tunnel(t: &Tunnel, target_host: &str, target_port: u16, sock: TcpStream) -> Result<()> {
    let (_sess, chan) = t.open_channel(target_host, target_port)?;
    sock.set_nonblocking(true)?;
    pump(chan, sock, t.stop);
    Ok(())
}

// ---------------------------------------------------------------------------
// SOCKS5 (nur CONNECT) – dynamische Weiterleitung wie ssh -D.
// Mit Benutzername/Passwort (RFC 1929), sobald in der Regel hinterlegt;
// auf Nicht-Loopback-Adressen ist das Pflicht (siehe check_rule).
// ---------------------------------------------------------------------------

/// Prüft RFC-1929-Zugangsdaten gegen die Regel. Erfolgreiche Kombinationen
/// werden als SHA-256 gecacht, damit nicht jede Browser-Verbindung PBKDF2
/// rechnen muss.
fn socks_credentials_ok(
    rule: &ForwardRule,
    auth: &SocksAuth,
    peer: Option<IpAddr>,
    user: &str,
    pass: &str,
) -> bool {
    let (Some(exp_user), Some(hash)) =
        (rule.socks_user.as_deref(), rule.socks_pass_hash.as_deref())
    else {
        return false;
    };
    if user != exp_user {
        return false;
    }
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(user.as_bytes());
    h.update([0u8]);
    h.update(pass.as_bytes());
    let digest: [u8; 32] = h.finalize().into();
    if auth.cache.lk().as_ref() == Some(&digest) {
        return true;
    }
    // Zu viele Fehlversuche von dieser Adresse: ohne Rechenarbeit abweisen.
    // Wer die richtigen Zugangsdaten schon einmal benutzt hat, kommt über den
    // Cache oben weiter hinein.
    if auth.blocked(peer) {
        return false;
    }
    // Eine Prüfung zur Zeit: PBKDF2 mit 600 000 Runden soll sich aus dem LAN
    // nicht beliebig oft parallel anstoßen lassen.
    let _one = auth.verify.lk();
    if auth.cache.lk().as_ref() == Some(&digest) {
        return true;
    }
    if crate::auth::verify_password(pass, hash) {
        *auth.cache.lk() = Some(digest);
        true
    } else {
        auth.note_failure(peer);
        false
    }
}

/// SOCKS5-Begrüßung + ggf. Anmeldung. Ok(()) = Client darf Requests senden.
fn socks5_handshake<S: Read + Write>(
    sock: &mut S,
    rule: &ForwardRule,
    auth: &SocksAuth,
    peer: Option<IpAddr>,
) -> Result<()> {
    let mut hdr = [0u8; 2];
    sock.read_exact(&mut hdr)?;
    if hdr[0] != 0x05 {
        bail!("Kein SOCKS5-Client");
    }
    let mut methods = vec![0u8; hdr[1] as usize];
    sock.read_exact(&mut methods)?;
    let need_auth = rule
        .socks_user
        .as_deref()
        .map(|u| !u.is_empty())
        .unwrap_or(false)
        || rule.socks_pass_hash.is_some()
        || !is_loopback_bind(&rule.bind_addr);
    if !need_auth {
        if !methods.contains(&0x00) {
            sock.write_all(&[0x05, 0xFF])?;
            bail!("SOCKS5-Client bietet keine passende Methode an");
        }
        sock.write_all(&[0x05, 0x00])?; // keine Authentifizierung (nur Loopback)
        return Ok(());
    }
    if !methods.contains(&0x02) {
        sock.write_all(&[0x05, 0xFF])?; // keine akzeptable Methode
        bail!("SOCKS5-Client unterstützt keine Anmeldung mit Benutzername/Passwort");
    }
    sock.write_all(&[0x05, 0x02])?;
    // RFC 1929: VER(1)=1, ULEN, UNAME, PLEN, PASSWD
    let mut ver = [0u8; 2];
    sock.read_exact(&mut ver)?;
    if ver[0] != 0x01 {
        sock.write_all(&[0x01, 0x01])?;
        bail!("Ungültige SOCKS5-Anmeldung");
    }
    let mut uname = vec![0u8; ver[1] as usize];
    sock.read_exact(&mut uname)?;
    let mut plen = [0u8; 1];
    sock.read_exact(&mut plen)?;
    let mut passwd = vec![0u8; plen[0] as usize];
    sock.read_exact(&mut passwd)?;
    let user = String::from_utf8_lossy(&uname);
    let pass = String::from_utf8_lossy(&passwd);
    if socks_credentials_ok(rule, auth, peer, &user, &pass) {
        sock.write_all(&[0x01, 0x00])?;
        Ok(())
    } else {
        thread::sleep(Duration::from_millis(500)); // Brute-Force bremsen
        sock.write_all(&[0x01, 0x01])?;
        bail!("SOCKS5-Anmeldung fehlgeschlagen (Benutzer \"{user}\")");
    }
}

fn socks5_tunnel(
    t: &Tunnel,
    rule: &ForwardRule,
    auth: &SocksAuth,
    mut sock: TcpStream,
    peer: Option<IpAddr>,
) -> Result<()> {
    sock.set_read_timeout(Some(Duration::from_secs(15)))?;
    sock.set_write_timeout(Some(Duration::from_secs(15)))?;

    // Greeting (+ Anmeldung)
    if let Err(e) = socks5_handshake(&mut sock, rule, auth, peer) {
        tracing::warn!("SOCKS5 {}:{}: {e:#}", rule.bind_addr, rule.bind_port);
        return Err(e);
    }

    // Request (nur CONNECT)
    let mut req = [0u8; 4];
    sock.read_exact(&mut req)?;
    if req[1] != 0x01 {
        sock.write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0])?; // Command not supported
        bail!("Nur CONNECT wird unterstützt");
    }
    let host = match req[3] {
        0x01 => {
            let mut a = [0u8; 4];
            sock.read_exact(&mut a)?;
            std::net::Ipv4Addr::from(a).to_string()
        }
        0x03 => {
            let mut l = [0u8; 1];
            sock.read_exact(&mut l)?;
            let mut d = vec![0u8; l[0] as usize];
            sock.read_exact(&mut d)?;
            String::from_utf8_lossy(&d).to_string()
        }
        0x04 => {
            let mut a = [0u8; 16];
            sock.read_exact(&mut a)?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => {
            sock.write_all(&[0x05, 0x08, 0x00, 0x01, 0, 0, 0, 0, 0, 0])?;
            bail!("Adresstyp nicht unterstützt");
        }
    };
    let mut pb = [0u8; 2];
    sock.read_exact(&mut pb)?;
    let port = u16::from_be_bytes(pb);

    // SSH-Kanal zum Ziel öffnen
    let (_sess, chan) = match t.open_channel(&host, port) {
        Ok(v) => {
            sock.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])?; // success
            v
        }
        Err(e) => {
            let _ = sock.write_all(&[0x05, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0]); // connection refused
            return Err(e);
        }
    };

    sock.set_read_timeout(None)?;
    sock.set_write_timeout(None)?;
    sock.set_nonblocking(true)?;
    pump(chan, sock, t.stop);
    Ok(())
}

// ---------------------------------------------------------------------------
// Remote-Weiterleitung (-R): Server lauscht, wir nehmen an und leiten weiter
// ---------------------------------------------------------------------------

struct RemoteConn {
    chan: Channel,
    sock: TcpStream,
    to_chan: VecDeque<u8>,
    to_sock: VecDeque<u8>,
    sock_eof: bool,
}

fn run_remote(
    data_dir: &Path,
    conn: &Connection,
    rule: &ForwardRule,
    handle: &Arc<ForwardHandle>,
    may_local: bool,
) -> Result<()> {
    let sess = open_session(conn, data_dir)?;
    let (mut listener, bound_port) = sess
        .channel_forward_listen(rule.bind_port, None, None)
        .with_context(|| {
            format!(
                "Remote-Listener auf Port {} konnte nicht geöffnet werden \
                 (sshd: AllowTcpForwarding/GatewayPorts prüfen)",
                rule.bind_port
            )
        })?;
    sess.set_blocking(false);
    set_status(
        &handle.status,
        "running",
        format!(
            "Remote-Port {} → {}:{}",
            bound_port, rule.target_host, rule.target_port
        ),
    );

    let mut conns: Vec<RemoteConn> = Vec::new();
    // Angenommene Kanäle, deren Zielverbindung noch aufgebaut wird
    type Connecting = std::sync::mpsc::Receiver<Option<std::io::Result<TcpStream>>>;
    let mut pending: Vec<(Channel, Connecting)> = Vec::new();
    let mut ticks: u32 = 0;
    let mut accept_errors: u32 = 0;

    while !handle.stop.load(Ordering::SeqCst) {
        // Neue eingehende Verbindungen annehmen
        loop {
            match listener.accept() {
                Ok(chan) => {
                    if conns.len() + pending.len() >= MAX_TUNNEL_CONNS {
                        tracing::warn!(
                            "Remote-Forward Port {bound_port}: Obergrenze von {MAX_TUNNEL_CONNS} gleichzeitigen Verbindungen erreicht"
                        );
                        drop(chan);
                        continue;
                    }
                    // Namensauflösung und TCP-Aufbau zum Ziel (bis 10 s) in
                    // einem eigenen Thread, damit die übrigen Verbindungen
                    // dieser Regel währenddessen weiterlaufen.
                    let (tx, rx) = std::sync::mpsc::channel();
                    let host = rule.target_host.clone();
                    let port = rule.target_port;
                    let dev = conn.bind_device.clone();
                    thread::spawn(move || {
                        let r = (host.as_str(), port)
                            .to_socket_addrs()
                            .ok()
                            .and_then(|mut a| a.next())
                            // Name, der auf Loopback auflöst (z. B. per DNS), wie ein
                            // Loopback-Ziel behandeln: nur mit Admin-Rechten (N8)
                            .filter(|addr| may_local || !target_is_local_ip(addr.ip()))
                            .map(|addr| crate::ssh_client::tcp_connect(addr, dev.as_deref()));
                        let _ = tx.send(r);
                    });
                    pending.push((chan, rx));
                }
                Err(e) => {
                    let kind = std::io::Error::from(e).kind();
                    if kind == std::io::ErrorKind::WouldBlock {
                        accept_errors = 0;
                    } else {
                        accept_errors += 1;
                        if accept_errors > 200 {
                            bail!("Remote-Listener verloren (Session getrennt?)");
                        }
                    }
                    break;
                }
            }
        }

        // Fertige Zielverbindungen übernehmen
        let mut k = 0;
        while k < pending.len() {
            match pending[k].1.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => k += 1,
                Ok(Some(Ok(sock))) => {
                    let (chan, _) = pending.swap_remove(k);
                    sock.set_nonblocking(true).ok();
                    conns.push(RemoteConn {
                        chan,
                        sock,
                        to_chan: VecDeque::new(),
                        to_sock: VecDeque::new(),
                        sock_eof: false,
                    });
                }
                Ok(Some(Err(e))) => {
                    pending.swap_remove(k);
                    tracing::warn!(
                        "Remote-Forward: Ziel {}:{} nicht erreichbar: {e}",
                        rule.target_host,
                        rule.target_port
                    );
                }
                Ok(None) => {
                    pending.swap_remove(k);
                    tracing::warn!(
                        "Remote-Forward: Ziel {} kann nicht aufgelöst werden oder liegt auf diesem Gerät (nur Admins)",
                        rule.target_host
                    );
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    pending.swap_remove(k);
                }
            }
        }

        // Bestehende Verbindungen pumpen
        conns.retain_mut(|c| {
            pump_step(
                &mut c.chan,
                &mut c.sock,
                &mut c.to_chan,
                &mut c.to_sock,
                &mut c.sock_eof,
            )
            .is_some()
        });

        // Keepalive ~ alle 15 s prüfen, ob die Session noch lebt
        ticks += 1;
        if ticks.is_multiple_of(1800) {
            let alive = sess.keepalive_send().is_ok();
            if !alive && conns.is_empty() {
                bail!("SSH-Session für Remote-Weiterleitung ist tot");
            }
        }
        thread::sleep(Duration::from_millis(8));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Bidirektionale Pump-Loops (nicht-blockierend)
// ---------------------------------------------------------------------------

/// Pumpt, bis eine Seite schließt, die Weiterleitung gestoppt wird (auch durch
/// Abmelden des Benutzers) oder `TUNNEL_IDLE` lang nichts übertragen wurde.
fn pump(chan: Channel, mut sock: TcpStream, stop: &AtomicBool) {
    let mut chan = chan;
    let mut to_chan: VecDeque<u8> = VecDeque::new();
    let mut to_sock: VecDeque<u8> = VecDeque::new();
    let mut sock_eof = false;
    let mut last_data = Instant::now();
    loop {
        match pump_step(
            &mut chan,
            &mut sock,
            &mut to_chan,
            &mut to_sock,
            &mut sock_eof,
        ) {
            None => break,
            Some(true) => last_data = Instant::now(),
            Some(false) => {
                if stop.load(Ordering::SeqCst) || last_data.elapsed() > TUNNEL_IDLE {
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
    let _ = chan.close();
    let _ = sock.shutdown(std::net::Shutdown::Both);
}

/// Ein Pump-Schritt; None = Verbindung beenden, Some(true) = es wurden Daten bewegt.
fn pump_step(
    chan: &mut Channel,
    sock: &mut TcpStream,
    to_chan: &mut VecDeque<u8>,
    to_sock: &mut VecDeque<u8>,
    sock_eof: &mut bool,
) -> Option<bool> {
    let mut moved = false;
    // Socket -> SSH
    if !*sock_eof && to_chan.is_empty() {
        let mut buf = [0u8; 16384];
        match sock.read(&mut buf) {
            Ok(0) => {
                *sock_eof = true;
                let _ = chan.send_eof();
            }
            Ok(n) => {
                to_chan.extend(&buf[..n]);
                moved = true;
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
    }
    if !to_chan.is_empty() {
        match chan.write(to_chan.make_contiguous()) {
            Ok(0) => {}
            Ok(n) => {
                to_chan.drain(..n);
                moved = true;
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
    }
    // SSH -> Socket
    if to_sock.is_empty() && !chan.eof() {
        let mut buf = [0u8; 16384];
        match chan.read(&mut buf) {
            Ok(0) => {}
            Ok(n) => {
                to_sock.extend(&buf[..n]);
                moved = true;
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
    }
    if !to_sock.is_empty() {
        match sock.write(to_sock.make_contiguous()) {
            Ok(0) => {}
            Ok(n) => {
                to_sock.drain(..n);
                moved = true;
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return None,
        }
    }
    if chan.eof() && to_sock.is_empty() {
        None
    } else {
        Some(moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn rule(ftype: ForwardType, bind: &str) -> ForwardRule {
        ForwardRule {
            id: "r1".into(),
            ftype,
            enabled: false,
            bind_addr: bind.into(),
            bind_port: 1080,
            target_host: "10.0.0.5".into(),
            target_port: 80,
            socks_user: None,
            socks_pass_hash: None,
            socks_pass: None,
            socks_pass_set: false,
        }
    }

    #[test]
    fn bind_addr_parsing() {
        assert!(is_loopback_bind("127.0.0.1"));
        assert!(is_loopback_bind("localhost"));
        assert!(is_loopback_bind("::1"));
        assert!(is_loopback_bind("[::1]"));
        assert!(!is_loopback_bind("0.0.0.0"));
        assert!(!is_loopback_bind("192.168.1.10"));
        assert!(parse_bind_addr("evil.example.com").is_err());
        assert!(!is_loopback_bind("evil.example.com"));
    }

    #[test]
    fn remote_target_loopback_admin_only() {
        for host in [
            "127.0.0.1",
            "localhost",
            "LOCALHOST",
            "::1",
            "[::1]",
            "0.0.0.0",
            "127.8.9.1",
            "db.localhost",
        ] {
            let mut r = rule(ForwardType::Remote, "");
            r.target_host = host.into();
            assert!(
                check_rule_with(&r, false, PublicPolicy::Admin).is_err(),
                "{host} muss für Normalbenutzer abgelehnt werden"
            );
            assert!(
                check_rule_with(&r, true, PublicPolicy::Admin).is_ok(),
                "{host} Admin"
            );
        }
        let r = rule(ForwardType::Remote, "");
        assert!(check_rule_with(&r, false, PublicPolicy::Admin).is_ok());
        assert!(target_is_local_ip("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!target_is_local_ip("192.168.1.10".parse().unwrap()));
    }

    #[test]
    fn policy_parsing() {
        assert_eq!(parse_public_policy(""), PublicPolicy::Admin);
        assert_eq!(parse_public_policy("ALL"), PublicPolicy::All);
        assert_eq!(parse_public_policy("off"), PublicPolicy::Off);
        assert!(public_bind_allowed(PublicPolicy::Admin, true));
        assert!(!public_bind_allowed(PublicPolicy::Admin, false));
        assert!(!public_bind_allowed(PublicPolicy::Off, true));
        assert!(public_bind_allowed(PublicPolicy::All, false));
    }

    #[test]
    fn rule_checks() {
        // Loopback geht immer, auch für Normalbenutzer, auch SOCKS ohne Auth
        assert!(check_rule_with(
            &rule(ForwardType::Local, "127.0.0.1"),
            false,
            PublicPolicy::Admin
        )
        .is_ok());
        assert!(check_rule_with(
            &rule(ForwardType::Dynamic, "127.0.0.1"),
            false,
            PublicPolicy::Off
        )
        .is_ok());
        // LAN-Adresse: nur Admin
        assert!(check_rule_with(
            &rule(ForwardType::Local, "0.0.0.0"),
            false,
            PublicPolicy::Admin
        )
        .is_err());
        assert!(check_rule_with(
            &rule(ForwardType::Local, "0.0.0.0"),
            true,
            PublicPolicy::Admin
        )
        .is_ok());
        assert!(check_rule_with(
            &rule(ForwardType::Local, "0.0.0.0"),
            true,
            PublicPolicy::Off
        )
        .is_err());
        // SOCKS auf LAN ohne Zugangsdaten: auch für Admin abgelehnt
        assert!(check_rule_with(
            &rule(ForwardType::Dynamic, "0.0.0.0"),
            true,
            PublicPolicy::All
        )
        .is_err());
        let mut r = rule(ForwardType::Dynamic, "0.0.0.0");
        r.socks_user = Some("u".into());
        r.socks_pass_hash = Some(crate::auth::hash_password("pw"));
        assert!(check_rule_with(&r, true, PublicPolicy::Admin).is_ok());
        // Hostname als Bind-Adresse abgelehnt
        assert!(check_rule_with(
            &rule(ForwardType::Local, "foo.local"),
            true,
            PublicPolicy::All
        )
        .is_err());
        // Remote (-R) hat keinen lokalen Listener
        assert!(check_rule_with(
            &rule(ForwardType::Remote, "0.0.0.0"),
            false,
            PublicPolicy::Off
        )
        .is_ok());
    }

    #[test]
    fn cidr_allowlist() {
        let list = parse_cidr_list("10.0.0.0/8, 192.168.1.5 ,fd00::/8, garbage");
        assert_eq!(list.len(), 3);
        assert!(source_allowed("10.1.2.3".parse().unwrap(), &list));
        assert!(source_allowed("192.168.1.5".parse().unwrap(), &list));
        assert!(!source_allowed("192.168.1.6".parse().unwrap(), &list));
        // IPv4-mapped IPv6 (Listener auf ::)
        assert!(source_allowed("::ffff:10.9.9.9".parse().unwrap(), &list));
        assert!(source_allowed("fd12::1".parse().unwrap(), &list));
        let def = parse_cidr_list(DEFAULT_FORWARD_ALLOW);
        assert!(source_allowed("192.168.178.20".parse().unwrap(), &def));
        assert!(!source_allowed("8.8.8.8".parse().unwrap(), &def));
    }

    /// In-Memory-Socket für den SOCKS5-Handshake.
    struct Mock {
        input: Cursor<Vec<u8>>,
        output: Vec<u8>,
    }
    impl Read for Mock {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(b)
        }
    }
    impl Write for Mock {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.output.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    fn mock(bytes: &[u8]) -> Mock {
        Mock {
            input: Cursor::new(bytes.to_vec()),
            output: Vec::new(),
        }
    }
    fn auth_msg(user: &str, pass: &str) -> Vec<u8> {
        let mut v = vec![0x05, 0x01, 0x02, 0x01, user.len() as u8];
        v.extend_from_slice(user.as_bytes());
        v.push(pass.len() as u8);
        v.extend_from_slice(pass.as_bytes());
        v
    }

    #[test]
    fn socks_handshake_auth() {
        let auth = SocksAuth::default();
        // Loopback ohne Zugangsdaten: keine Anmeldung
        let r = rule(ForwardType::Dynamic, "127.0.0.1");
        let mut m = mock(&[0x05, 0x01, 0x00]);
        assert!(socks5_handshake(&mut m, &r, &auth, None).is_ok());
        assert_eq!(m.output, vec![0x05, 0x00]);

        // LAN-Adresse: Client ohne Methode 0x02 wird abgewiesen
        let mut r = rule(ForwardType::Dynamic, "0.0.0.0");
        r.socks_user = Some("proxy".into());
        r.socks_pass_hash = Some(crate::auth::hash_password("geheim"));
        let mut m = mock(&[0x05, 0x01, 0x00]);
        assert!(socks5_handshake(&mut m, &r, &auth, None).is_err());
        assert_eq!(m.output, vec![0x05, 0xFF]);

        // Falsches Passwort
        let mut m = mock(&auth_msg("proxy", "falsch"));
        assert!(socks5_handshake(&mut m, &r, &auth, None).is_err());
        assert_eq!(m.output, vec![0x05, 0x02, 0x01, 0x01]);

        // Richtiges Passwort (zweimal: zweiter Durchlauf aus dem Cache)
        for _ in 0..2 {
            let mut m = mock(&auth_msg("proxy", "geheim"));
            assert!(socks5_handshake(&mut m, &r, &auth, None).is_ok());
            assert_eq!(m.output, vec![0x05, 0x02, 0x01, 0x00]);
        }
        // Cache gilt nicht für andere Zugangsdaten
        let mut m = mock(&auth_msg("other", "geheim"));
        assert!(socks5_handshake(&mut m, &r, &auth, None).is_err());

        // LAN-Adresse ohne hinterlegte Zugangsdaten: niemand kommt rein
        let r = rule(ForwardType::Dynamic, "0.0.0.0");
        let mut m = mock(&auth_msg("", ""));
        assert!(socks5_handshake(&mut m, &r, &SocksAuth::default(), None).is_err());
    }

    #[test]
    fn socks_failures_block_source_ip_but_not_known_good_logins() {
        let auth = SocksAuth::default();
        let mut r = rule(ForwardType::Dynamic, "0.0.0.0");
        r.socks_user = Some("proxy".into());
        r.socks_pass_hash = Some(crate::auth::hash_password("geheim"));
        let angreifer: IpAddr = "192.0.2.66".parse().unwrap();
        let nutzer: IpAddr = "192.0.2.10".parse().unwrap();
        // Der berechtigte Benutzer hat sich schon einmal angemeldet (Cache)
        assert!(socks_credentials_ok(
            &r,
            &auth,
            Some(nutzer),
            "proxy",
            "geheim"
        ));
        for _ in 0..SOCKS_MAX_FAILS {
            assert!(!auth.blocked(Some(angreifer)));
            assert!(!socks_credentials_ok(
                &r,
                &auth,
                Some(angreifer),
                "proxy",
                "falsch"
            ));
        }
        // Jetzt gesperrt: weitere Versuche werden ohne Passwortprüfung abgewiesen
        assert!(auth.blocked(Some(angreifer)));
        assert!(!socks_credentials_ok(
            &r,
            &auth,
            Some(angreifer),
            "proxy",
            "auch-falsch"
        ));
        // Andere Adressen sind nicht betroffen, bekannte Zugangsdaten gehen weiter
        assert!(!auth.blocked(Some(nutzer)));
        assert!(socks_credentials_ok(
            &r,
            &auth,
            Some(nutzer),
            "proxy",
            "geheim"
        ));
        // Nach Ablauf des Fensters ist die Adresse wieder frei
        auth.fails.lk().insert(
            angreifer,
            (
                SOCKS_MAX_FAILS,
                Instant::now() - SOCKS_FAIL_WINDOW - Duration::from_secs(1),
            ),
        );
        assert!(!auth.blocked(Some(angreifer)));
    }

    #[test]
    fn gate_limits_parallel_logins_and_honours_stop() {
        let gate = Gate::new(2);
        let stop = AtomicBool::new(false);
        let a = gate.acquire(&stop).expect("erster Platz");
        let _b = gate.acquire(&stop).expect("zweiter Platz");
        assert_eq!(*gate.free.lk(), 0);
        // Voll: ein dritter wartet, bis ein Platz frei wird
        thread::scope(|s| {
            let h = s.spawn(|| gate.acquire(&stop).is_some());
            thread::sleep(Duration::from_millis(100));
            assert!(!h.is_finished());
            drop(a);
            assert!(h.join().unwrap());
        });
        assert_eq!(*gate.free.lk(), 1);
        // Gestoppt: Wartende geben auf
        let _c = gate.acquire(&stop).expect("frei gewordener Platz");
        stop.store(true, Ordering::SeqCst);
        assert!(gate.acquire(&stop).is_none());
    }
}
