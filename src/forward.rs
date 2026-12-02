use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde::Serialize;
use ssh2::Channel;

use crate::models::{Connection, ForwardRule, ForwardType};
use crate::ssh_client::open_session;
use crate::state::AppState;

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
    *status.write().unwrap() = ForwardStatus {
        state: state.to_string(),
        detail,
    };
}

pub fn rule_key(conn_id: &str, rule_id: &str) -> String {
    format!("{conn_id}/{rule_id}")
}

pub fn start_forward(state: &Arc<AppState>, conn: &Connection, rule_id: &str) -> Result<()> {
    let key = rule_key(&conn.id, rule_id);
    {
        let map = state.forwards.lock().unwrap();
        if let Some(h) = map.get(&key) {
            if h.status.read().unwrap().state == "running"
                || h.status.read().unwrap().state == "starting"
            {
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
    thread::spawn(move || run_forward(data_dir, conn, rule, handle));
    Ok(())
}

pub fn stop_forward(state: &Arc<AppState>, conn_id: &str, rule_id: &str) -> Result<()> {
    let key = rule_key(conn_id, rule_id);
    let map = state.forwards.lock().unwrap();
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
    let map = state.forwards.lock().unwrap();
    for (k, h) in map.iter() {
        if k.starts_with(&prefix) {
            h.stop.store(true, Ordering::SeqCst);
        }
    }
}

pub fn statuses(state: &Arc<AppState>) -> serde_json::Value {
    let map = state.forwards.lock().unwrap();
    let mut out = serde_json::Map::new();
    for (k, h) in map.iter() {
        out.insert(
            k.clone(),
            serde_json::to_value(&*h.status.read().unwrap()).unwrap_or_default(),
        );
    }
    serde_json::Value::Object(out)
}

/// Startet alle als "enabled" markierten Weiterleitungen (beim App-Start).
/// Vault-gebundene Verbindungen werden übersprungen (erst nach Login/Unlock startbar).
pub fn autostart(state: &Arc<AppState>) {
    let conns: Vec<Connection> = {
        let store = state.store.read().unwrap();
        store
            .connections
            .iter()
            .filter(|c| c.owner.is_none())
            .cloned()
            .collect()
    };
    autostart_conns(state, conns);
}

/// Startet die aktivierten Weiterleitungen aller Verbindungen eines Benutzers
/// (nach Login/Unlock, wenn die Vault entsperrt ist).
pub fn autostart_for_user(state: &Arc<AppState>, username: &str, token: &str) {
    let conns: Vec<Connection> = {
        let store = state.store.read().unwrap();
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
                c
            })
            .collect()
    };
    autostart_conns(state, conns);
}

/// Stoppt alle Weiterleitungen der Verbindungen eines Benutzers (bei Logout).
pub fn stop_all_for_user(state: &Arc<AppState>, username: &str) {
    let ids: Vec<String> = {
        let store = state.store.read().unwrap();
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
    let map = state.forwards.lock().unwrap();
    for (k, h) in map.iter() {
        if ids.iter().any(|id| k.starts_with(&format!("{id}/"))) {
            h.stop.store(true, Ordering::SeqCst);
        }
    }
}

fn autostart_conns(state: &Arc<AppState>, conns: Vec<Connection>) {
    for conn in conns {
        for rule in conn.forwards.iter().filter(|r| r.enabled) {
            if let Err(e) = start_forward(state, &conn, &rule.id) {
                tracing::warn!("Autostart Weiterleitung {}/{}: {e}", conn.id, rule.id);
            }
        }
    }
}

fn run_forward(data_dir: PathBuf, conn: Connection, rule: ForwardRule, handle: Arc<ForwardHandle>) {
    let result = match rule.ftype {
        ForwardType::Local | ForwardType::Dynamic => run_listener(&data_dir, &conn, &rule, &handle),
        ForwardType::Remote => run_remote(&data_dir, &conn, &rule, &handle),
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
    data_dir: &PathBuf,
    conn: &Connection,
    rule: &ForwardRule,
    handle: &Arc<ForwardHandle>,
) -> Result<()> {
    let listener = TcpListener::bind((rule.bind_addr.as_str(), rule.bind_port))
        .with_context(|| format!("Bind an {}:{} fehlgeschlagen", rule.bind_addr, rule.bind_port))?;
    listener.set_nonblocking(true)?;
    let desc = match rule.ftype {
        ForwardType::Dynamic => format!("SOCKS5 auf {}:{}", rule.bind_addr, rule.bind_port),
        _ => format!(
            "{}:{} → {}:{}",
            rule.bind_addr, rule.bind_port, rule.target_host, rule.target_port
        ),
    };
    set_status(&handle.status, "running", desc);

    while !handle.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((sock, _)) => {
                let dd = data_dir.clone();
                let c = conn.clone();
                let r = rule.clone();
                thread::spawn(move || {
                    if r.ftype == ForwardType::Dynamic {
                        if let Err(e) = socks5_tunnel(&dd, &c, sock) {
                            tracing::debug!("SOCKS5-Tunnel beendet: {e:#}");
                        }
                    } else if let Err(e) = direct_tunnel(&dd, &c, &r.target_host, r.target_port, sock) {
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

/// Öffnet eine neue SSH-Session und einen direct-tcpip-Kanal, dann Pump-Loop.
fn direct_tunnel(
    data_dir: &PathBuf,
    conn: &Connection,
    target_host: &str,
    target_port: u16,
    sock: TcpStream,
) -> Result<()> {
    let sess = open_session(conn, data_dir)?;
    let chan = sess
        .channel_direct_tcpip(target_host, target_port, None)
        .with_context(|| format!("Kanal zu {target_host}:{target_port} fehlgeschlagen"))?;
    sess.set_blocking(false);
    sock.set_nonblocking(true)?;
    pump(chan, sock);
    Ok(())
}

// ---------------------------------------------------------------------------
// SOCKS5 (nur CONNECT, keine Auth) – dynamische Weiterleitung wie ssh -D
// ---------------------------------------------------------------------------

fn socks5_tunnel(data_dir: &PathBuf, conn: &Connection, mut sock: TcpStream) -> Result<()> {
    sock.set_read_timeout(Some(Duration::from_secs(15)))?;
    sock.set_write_timeout(Some(Duration::from_secs(15)))?;

    // Greeting
    let mut hdr = [0u8; 2];
    sock.read_exact(&mut hdr)?;
    if hdr[0] != 0x05 {
        bail!("Kein SOCKS5-Client");
    }
    let mut methods = vec![0u8; hdr[1] as usize];
    sock.read_exact(&mut methods)?;
    sock.write_all(&[0x05, 0x00])?; // keine Authentifizierung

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
    let ssh_result = open_session(conn, data_dir).and_then(|sess| {
        let chan = sess.channel_direct_tcpip(&host, port, None)?;
        sess.set_blocking(false);
        Ok((sess, chan))
    });
    let (_sess, chan) = match ssh_result {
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
    pump(chan, sock);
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
    data_dir: &PathBuf,
    conn: &Connection,
    rule: &ForwardRule,
    handle: &Arc<ForwardHandle>,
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
    let mut ticks: u32 = 0;
    let mut accept_errors: u32 = 0;

    while !handle.stop.load(Ordering::SeqCst) {
        // Neue eingehende Verbindungen annehmen
        loop {
            match listener.accept() {
                Ok(chan) => match (rule.target_host.as_str(), rule.target_port)
                    .to_socket_addrs()
                    .ok()
                    .and_then(|mut a| a.next())
                    .map(|addr| crate::ssh_client::tcp_connect(addr, conn.bind_device.as_deref()))
                {
                    Some(Ok(sock)) => {
                        sock.set_nonblocking(true).ok();
                        conns.push(RemoteConn {
                            chan,
                            sock,
                            to_chan: VecDeque::new(),
                            to_sock: VecDeque::new(),
                            sock_eof: false,
                        });
                    }
                    Some(Err(e)) => {
                        tracing::warn!("Remote-Forward: Ziel {}:{} nicht erreichbar: {e}", rule.target_host, rule.target_port);
                    }
                    None => {
                        tracing::warn!("Remote-Forward: Ziel {} kann nicht aufgelöst werden", rule.target_host);
                    }
                },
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

        // Bestehende Verbindungen pumpen
        conns.retain_mut(|c| pump_step(&mut c.chan, &mut c.sock, &mut c.to_chan, &mut c.to_sock, &mut c.sock_eof));

        // Keepalive ~ alle 15 s prüfen, ob die Session noch lebt
        ticks += 1;
        if ticks % 1800 == 0 {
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

fn pump(chan: Channel, mut sock: TcpStream) {
    let mut chan = chan;
    let mut to_chan: VecDeque<u8> = VecDeque::new();
    let mut to_sock: VecDeque<u8> = VecDeque::new();
    let mut sock_eof = false;
    while pump_step(&mut chan, &mut sock, &mut to_chan, &mut to_sock, &mut sock_eof) {
        thread::sleep(Duration::from_millis(5));
    }
}

/// Ein Pump-Schritt; Rückgabe false = Verbindung beenden.
fn pump_step(
    chan: &mut Channel,
    sock: &mut TcpStream,
    to_chan: &mut VecDeque<u8>,
    to_sock: &mut VecDeque<u8>,
    sock_eof: &mut bool,
) -> bool {
    // Socket -> SSH
    if !*sock_eof && to_chan.is_empty() {
        let mut buf = [0u8; 16384];
        match sock.read(&mut buf) {
            Ok(0) => {
                *sock_eof = true;
                let _ = chan.send_eof();
            }
            Ok(n) => to_chan.extend(&buf[..n]),
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return false,
        }
    }
    if !to_chan.is_empty() {
        match chan.write(to_chan.make_contiguous()) {
            Ok(0) => {}
            Ok(n) => {
                to_chan.drain(..n);
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return false,
        }
    }
    // SSH -> Socket
    if to_sock.is_empty() && !chan.eof() {
        let mut buf = [0u8; 16384];
        match chan.read(&mut buf) {
            Ok(0) => {}
            Ok(n) => to_sock.extend(&buf[..n]),
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return false,
        }
    }
    if !to_sock.is_empty() {
        match sock.write(to_sock.make_contiguous()) {
            Ok(0) => {}
            Ok(n) => {
                to_sock.drain(..n);
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(_) => return false,
        }
    }
    if chan.eof() && to_sock.is_empty() {
        return false;
    }
    true
}
