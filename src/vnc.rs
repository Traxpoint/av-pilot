//! VNC-Client (RFB 3.8) – Remote-Framebuffer-Protokoll, WebSocket-Bridge.
//!
//! Unterstützt: Security None & VNC-Auth (DES), Encodings Raw/CopyRect/DesktopSize,
//! Tastatur/Maus, ClientCutText/ServerCutText (Clipboard).

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use des::cipher::{BlockCipherEncrypt, KeyInit};

use crate::desktop::{
    send_clipboard, send_resize, send_status, send_tile, DesktopIn, DesktopInRx, DesktopOut,
    DirtyRegion, FLUSH_INTERVAL_MS,
};
use crate::models::Connection;
use crate::state::AppState;

const JPEG_QUALITY: u8 = 80;

pub fn run(state: Arc<AppState>, conn: Connection, in_rx: DesktopInRx, out: DesktopOut) {
    if let Err(e) = run_inner(&state, &conn, in_rx, &out) {
        send_status(&out, "error", format!("VNC getrennt: {e:#}"));
    }
}

fn run_inner(
    _state: &Arc<AppState>,
    conn: &Connection,
    mut in_rx: DesktopInRx,
    out: &DesktopOut,
) -> Result<()> {
    let addr_str = format!("{}:{}", conn.host, conn.port);
    let mut addrs = addr_str
        .to_socket_addrs()
        .with_context(|| format!("Hostname '{}' kann nicht aufgelöst werden", conn.host))?;
    let addr = addrs.next().context("keine Adresse gefunden")?;
    let mut sock = crate::ssh_client::tcp_connect(addr, conn.bind_device.as_deref())
        .with_context(|| format!("TCP-Verbindung zu {addr_str} fehlgeschlagen"))?;
    let _ = sock.set_nodelay(true);
    sock.set_read_timeout(Some(Duration::from_secs(15)))?;
    // Auch Schreiben begrenzen: ein Server, der nichts mehr abnimmt, darf den
    // Thread nicht dauerhaft festhalten.
    sock.set_write_timeout(Some(Duration::from_secs(15)))?;

    // --- RFB-Handshake (Version + Sicherheit) -------------------------------
    let password = conn.password.clone().unwrap_or_default();
    rfb_handshake(&mut sock, &password)?;

    // ClientInit (shared = 1)
    sock.write_all(&[1])?;

    // ServerInit
    let mut si = [0u8; 24];
    sock.read_exact(&mut si)?;
    let mut fb_width = u16::from_be_bytes([si[0], si[1]]);
    let mut fb_height = u16::from_be_bytes([si[2], si[3]]);
    let name_len = u32::from_be_bytes([si[20], si[21], si[22], si[23]]) as usize;
    // Name vollständig abholen (sonst wäre der Datenstrom verschoben), aber
    // nur die ersten 1024 Byte behalten
    if name_len > 1024 * 1024 {
        bail!("VNC-Server meldet einen unplausibel langen Namen ({name_len} Byte)");
    }
    let mut name = vec![0u8; name_len.min(1024)];
    sock.read_exact(&mut name)?;
    skip_bytes(&mut sock, name_len - name.len())?;

    // SetPixelFormat: 32 bpp, Tiefe 24, TrueColor, Little-Endian,
    // max 255/255/255, Shifts R=16 G=8 B=0 → Wire-Bytes [B,G,R,X]
    let mut pf = [0u8; 20];
    pf[0] = 0; // Message-Type SetPixelFormat
    pf[4] = 32;
    pf[5] = 24;
    pf[6] = 0; // little-endian
    pf[7] = 1; // true-colour
    pf[8..10].copy_from_slice(&255u16.to_be_bytes());
    pf[10..12].copy_from_slice(&255u16.to_be_bytes());
    pf[12..14].copy_from_slice(&255u16.to_be_bytes());
    pf[14] = 16;
    pf[15] = 8;
    pf[16] = 0;
    sock.write_all(&pf)?;

    // SetEncodings: Raw(0), CopyRect(1), DesktopSize(-223)
    let mut se = Vec::with_capacity(4 + 12);
    se.extend_from_slice(&[2, 0, 0, 3]);
    se.extend_from_slice(&0i32.to_be_bytes());
    se.extend_from_slice(&1i32.to_be_bytes());
    se.extend_from_slice(&(-223i32).to_be_bytes());
    sock.write_all(&se)?;

    check_fb_size(fb_width, fb_height)?;
    let mut fb = vec![0u8; fb_width as usize * fb_height as usize * 4];
    send_status(
        out,
        "info",
        format!(
            "Verbunden mit {} ({})",
            conn.host,
            String::from_utf8_lossy(&name)
        ),
    );
    send_resize(out, fb_width, fb_height);

    let mut dirty = DirtyRegion::default();
    dirty.add(0, 0, fb_width, fb_height);
    send_update_request(&mut sock, false, 0, 0, fb_width, fb_height)?;
    tracing::debug!("VNC: Handshake abgeschlossen, {fb_width}x{fb_height}, Update angefordert");
    let mut update_outstanding = true;

    let mut last_activity = Instant::now();
    let mut poll = crate::pace::idle_wait(last_activity);
    sock.set_read_timeout(Some(poll))?;

    let mut mouse_buttons: u8 = 0;
    let mut last_flush = Instant::now();

    loop {
        // Im Leerlauf seltener nachsehen (siehe pace::idle_wait)
        poll = crate::pace::idle_wait(last_activity);
        sock.set_read_timeout(Some(poll))?;
        // --- Eingaben vom Browser ------------------------------------------
        loop {
            match in_rx.try_recv() {
                Ok(msg) => {
                    last_activity = Instant::now();
                    match msg {
                        DesktopIn::MouseMove { x, y } => {
                            send_pointer(&mut sock, mouse_buttons, x, y)?;
                        }
                        DesktopIn::MouseButton { button, down, x, y } => {
                            let bit = 1u8 << button.min(7);
                            if down {
                                mouse_buttons |= bit;
                            } else {
                                mouse_buttons &= !bit;
                            }
                            send_pointer(&mut sock, mouse_buttons, x, y)?;
                        }
                        DesktopIn::Wheel { x, y, delta } => {
                            // Button 4 = hoch, 5 = runter
                            let bit = if delta < 0 { 1u8 << 4 } else { 1u8 << 3 };
                            let steps = (delta.unsigned_abs() / 120).clamp(1, 10);
                            for _ in 0..steps {
                                send_pointer(&mut sock, mouse_buttons | bit, x, y)?;
                                send_pointer(&mut sock, mouse_buttons, x, y)?;
                            }
                        }
                        DesktopIn::Key { code, down } => {
                            if let Some(sym) = keysym_for_code(&code) {
                                send_key(&mut sock, down, sym)?;
                            }
                        }
                        DesktopIn::Text { text } => {
                            for ch in text.chars() {
                                let sym = char_to_keysym(ch);
                                send_key(&mut sock, true, sym)?;
                                send_key(&mut sock, false, sym)?;
                            }
                        }
                        DesktopIn::Clipboard { text } => {
                            let bytes = text.as_bytes();
                            let mut m = Vec::with_capacity(8 + bytes.len());
                            m.extend_from_slice(&[6, 0, 0, 0]);
                            m.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
                            m.extend_from_slice(bytes);
                            sock.write_all(&m)?;
                        }
                        DesktopIn::Close => return Ok(()),
                    }
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => return Ok(()),
            }
        }

        // --- Server-Nachrichten ---------------------------------------------
        // Wichtig: kurzes Timeout nur für das Warten auf den Nachrichten-Typ.
        // Sobald eine Nachricht begonnen wurde, großzügiges Timeout setzen,
        // damit read_exact keine Teil-Nachricht verwirft (Stream-Desync!).
        let mut t = [0u8; 1];
        match sock.read_exact(&mut t) {
            Ok(()) => {
                tracing::debug!("VNC: Server-Nachricht Typ {}", t[0]);
                last_activity = Instant::now();
                sock.set_read_timeout(Some(Duration::from_secs(10)))?;
                let r = handle_server_message(
                    &mut sock,
                    &mut fb,
                    &mut fb_width,
                    &mut fb_height,
                    &mut dirty,
                    t[0],
                    out,
                );
                sock.set_read_timeout(Some(poll))?;
                match r {
                    Ok(true) => update_outstanding = false,
                    Ok(false) => {}
                    Err(e) => return Err(e),
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) => return Err(e).context("VNC-Verbindung verloren"),
        }

        // --- Kachel-Flush (gedrosselt) --------------------------------------
        // Nur wenn der Browser mitkommt; sonst sammeln sich die Änderungen im
        // Änderungsbereich und gehen später als eine Kachel hinaus.
        if last_flush.elapsed() >= Duration::from_millis(FLUSH_INTERVAL_MS) && out.tile_room() {
            if let Some((x, y, w, h)) = dirty.take() {
                // Nach einem Auflösungswechsel kann ein älterer Bereich über das
                // (kleinere) Bild hinausragen: auf die aktuelle Größe beschneiden
                if x >= fb_width || y >= fb_height {
                    continue;
                }
                let (w, h) = (w.min(fb_width - x), h.min(fb_height - y));
                tracing::debug!("VNC: Flush Kachel {x},{y} {w}x{h}");
                let stride = fb_width as usize * 4;
                let offset = y as usize * stride + x as usize * 4;
                let jpeg =
                    crate::desktop::encode_jpeg_strided(&fb[offset..], stride, w, h, JPEG_QUALITY)?;
                send_tile(out, x, y, w, h, &jpeg);
                last_flush = Instant::now();
            }
        }

        if !update_outstanding {
            send_update_request(&mut sock, true, 0, 0, fb_width, fb_height)?;
            update_outstanding = true;
        }
    }
}

/// Vom Server gemeldete RFB-Version auf die drei veröffentlichten Stände abbilden:
/// 3 = RFB 3.3 (auch 3.5), 7 = RFB 3.7, 8 = RFB 3.8 und alles Neuere (z. B. 003.889
/// von macOS, 004.xxx). `None`, wenn die Zeile kein „RFB xxx.yyy\n“ ist.
fn rfb_version(line: &[u8; 12]) -> Option<u8> {
    if &line[..4] != b"RFB " || line[7] != b'.' {
        return None;
    }
    let num = |b: &[u8]| std::str::from_utf8(b).ok()?.parse::<u32>().ok();
    let (major, minor) = (num(&line[4..7])?, num(&line[8..11])?);
    Some(match (major, minor) {
        (0..=2, _) => return None,
        (3, 0..=6) => 3,
        (3, 7) => 7,
        _ => 8,
    })
}

/// Begründung des Servers lesen (u32 Länge + Text), höchstens 4 KiB.
fn read_reason<S: Read>(sock: &mut S) -> String {
    let mut l = [0u8; 4];
    if sock.read_exact(&mut l).is_err() {
        return String::new();
    }
    let len = (u32::from_be_bytes(l) as usize).min(4096);
    let mut msg = vec![0u8; len];
    if sock.read_exact(&mut msg).is_err() {
        return String::new();
    }
    String::from_utf8_lossy(&msg)
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

/// RFB-Handshake bis einschließlich Sicherheitsergebnis (RFC 6143, Abschnitt 7.1).
///
/// - RFB 3.3: der Server bestimmt den Sicherheitstyp (u32); bei „None“ folgt kein Ergebnis.
/// - RFB 3.7: Typenliste, der Client wählt; bei „None“ folgt kein Ergebnis.
/// - RFB 3.8: wie 3.7, das Ergebnis (SecurityResult) folgt immer, bei Fehler mit Begründung.
fn rfb_handshake<S: Read + Write>(sock: &mut S, password: &str) -> Result<()> {
    let mut ver = [0u8; 12];
    sock.read_exact(&mut ver)?;
    let Some(version) = rfb_version(&ver) else {
        bail!(
            "Kein VNC-Server (Antwort: {:?})",
            String::from_utf8_lossy(&ver)
        );
    };
    sock.write_all(match version {
        3 => b"RFB 003.003\n",
        7 => b"RFB 003.007\n",
        _ => b"RFB 003.008\n",
    })?;

    let sec_type: u8 = if version == 3 {
        let mut t = [0u8; 4];
        sock.read_exact(&mut t)?;
        match u32::from_be_bytes(t) {
            0 => bail!("VNC-Server lehnt ab: {}", read_reason(sock)),
            1 => 1,
            2 => 2,
            other => bail!("Kein unterstützter VNC-Sicherheitstyp (Server verlangt: {other})"),
        }
    } else {
        let mut n = [0u8; 1];
        sock.read_exact(&mut n)?;
        if n[0] == 0 {
            bail!("VNC-Server lehnt ab: {}", read_reason(sock));
        }
        let mut types = vec![0u8; n[0] as usize];
        sock.read_exact(&mut types)?;
        // ohne hinterlegtes Passwort „None“ bevorzugen, sonst VNC-Authentifizierung
        let choice = if types.contains(&1) && (password.is_empty() || !types.contains(&2)) {
            1
        } else if types.contains(&2) {
            2
        } else {
            bail!("Kein unterstützter VNC-Sicherheitstyp (Server bietet: {types:?})");
        };
        sock.write_all(&[choice])?;
        choice
    };

    if sec_type == 2 {
        // VNC-Authentifizierung (DES)
        let mut challenge = [0u8; 16];
        sock.read_exact(&mut challenge)?;
        sock.write_all(&vnc_des_response(password, &challenge))?;
    }
    // Ergebnis: nach VNC-Authentifizierung immer, bei „None“ erst ab RFB 3.8
    if sec_type == 2 || version == 8 {
        let mut r = [0u8; 4];
        sock.read_exact(&mut r)?;
        if u32::from_be_bytes(r) != 0 {
            let reason = if version == 8 {
                read_reason(sock)
            } else {
                String::new()
            };
            if sec_type == 2 {
                bail!(
                    "VNC-Authentifizierung fehlgeschlagen (falsches Passwort?){}{}",
                    if reason.is_empty() { "" } else { ": " },
                    reason
                );
            }
            bail!("VNC-Server lehnt die Verbindung ab: {reason}");
        }
    }
    Ok(())
}

/// Verarbeitet eine komplette Server-Nachricht (Nachrichtentyp-Byte bereits gelesen).
/// Rückgabe: Ok(true) = FramebufferUpdate abgeschlossen (neues Update anfordern).
fn handle_server_message(
    sock: &mut TcpStream,
    fb: &mut Vec<u8>,
    fb_width: &mut u16,
    fb_height: &mut u16,
    dirty: &mut DirtyRegion,
    msg_type: u8,
    out: &DesktopOut,
) -> Result<bool> {
    match msg_type {
        0 => {
            // FramebufferUpdate
            let mut hdr = [0u8; 3];
            sock.read_exact(&mut hdr)?;
            let nrects = u16::from_be_bytes([hdr[1], hdr[2]]);
            for _ in 0..nrects {
                let mut rh = [0u8; 12];
                sock.read_exact(&mut rh)?;
                let x = u16::from_be_bytes([rh[0], rh[1]]);
                let y = u16::from_be_bytes([rh[2], rh[3]]);
                let w = u16::from_be_bytes([rh[4], rh[5]]);
                let h = u16::from_be_bytes([rh[6], rh[7]]);
                let enc = i32::from_be_bytes([rh[8], rh[9], rh[10], rh[11]]);
                match enc {
                    0 => {
                        check_rect(*fb_width, *fb_height, x, y, w, h)?;
                        read_raw_rect(sock, fb, *fb_width, x, y, w, h)?;
                        dirty.add(x, y, w, h);
                    }
                    1 => {
                        let mut s = [0u8; 4];
                        sock.read_exact(&mut s)?;
                        let sx = u16::from_be_bytes([s[0], s[1]]);
                        let sy = u16::from_be_bytes([s[2], s[3]]);
                        check_rect(*fb_width, *fb_height, x, y, w, h)?;
                        check_rect(*fb_width, *fb_height, sx, sy, w, h)?;
                        copy_rect(fb, *fb_width, *fb_height, sx, sy, x, y, w, h);
                        dirty.add(x, y, w, h);
                    }
                    -223 => {
                        // DesktopSize: Server hat Auflösung geändert. Der bisher
                        // gesammelte Änderungsbereich gehört zum alten Bild.
                        check_fb_size(w, h)?;
                        *fb_width = w;
                        *fb_height = h;
                        *fb = vec![0u8; w as usize * h as usize * 4];
                        send_resize(out, w, h);
                        *dirty = DirtyRegion::default();
                        dirty.add(0, 0, w, h);
                    }
                    other => bail!("Nicht unterstütztes VNC-Encoding: {other}"),
                }
            }
            Ok(true)
        }
        1 => {
            // SetColourMapEntries – überspringen
            let mut hdr = [0u8; 5];
            sock.read_exact(&mut hdr)?;
            let ncolors = u16::from_be_bytes([hdr[3], hdr[4]]) as usize;
            let mut skip = vec![0u8; ncolors * 6];
            sock.read_exact(&mut skip)?;
            Ok(false)
        }
        2 => Ok(false), // Bell
        3 => {
            // ServerCutText
            let mut hdr = [0u8; 7];
            sock.read_exact(&mut hdr)?;
            let len = u32::from_be_bytes([hdr[3], hdr[4], hdr[5], hdr[6]]) as usize;
            if len <= 1_000_000 {
                let mut txt = vec![0u8; len];
                sock.read_exact(&mut txt)?;
                send_clipboard(out, String::from_utf8_lossy(&txt).to_string());
            } else {
                // Zu groß für die Zwischenablage: vollständig überlesen, damit
                // die nächste Nachricht wieder an der richtigen Stelle beginnt
                skip_bytes(sock, len)?;
            }
            Ok(false)
        }
        other => bail!("Unbekannte VNC-Server-Nachricht: {other}"),
    }
}

fn send_update_request(
    sock: &mut TcpStream,
    incremental: bool,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
) -> Result<()> {
    let mut m = Vec::with_capacity(10);
    m.push(3u8);
    m.push(u8::from(incremental));
    m.extend_from_slice(&x.to_be_bytes());
    m.extend_from_slice(&y.to_be_bytes());
    m.extend_from_slice(&w.to_be_bytes());
    m.extend_from_slice(&h.to_be_bytes());
    sock.write_all(&m)?;
    Ok(())
}

fn send_pointer(sock: &mut TcpStream, mask: u8, x: u16, y: u16) -> Result<()> {
    let mut m = Vec::with_capacity(6);
    m.push(5u8);
    m.push(mask);
    m.extend_from_slice(&x.to_be_bytes());
    m.extend_from_slice(&y.to_be_bytes());
    sock.write_all(&m)?;
    Ok(())
}

fn send_key(sock: &mut TcpStream, down: bool, keysym: u32) -> Result<()> {
    let mut m = Vec::with_capacity(8);
    m.push(4u8);
    m.push(u8::from(down));
    m.extend_from_slice(&[0, 0]);
    m.extend_from_slice(&keysym.to_be_bytes());
    sock.write_all(&m)?;
    Ok(())
}

/// Höchste akzeptierte Framebuffer-Größe. Ein böswilliger oder defekter
/// Server könnte sonst 65535×65535 melden (≈17 GB) – eine gescheiterte
/// Allokation beendet den ganzen Prozess.
fn check_fb_size(w: u16, h: u16) -> Result<()> {
    crate::desktop::check_fb_size("VNC", w, h)
}

/// Liest und verwirft `n` Bytes in kleinen Blöcken.
fn skip_bytes<S: Read>(sock: &mut S, mut n: usize) -> Result<()> {
    let mut buf = [0u8; 16384];
    while n > 0 {
        let k = n.min(buf.len());
        sock.read_exact(&mut buf[..k])?;
        n -= k;
    }
    Ok(())
}

/// Rechteck muss vollständig im Framebuffer liegen (sonst Panic/Überlauf).
fn check_rect(fb_w: u16, fb_h: u16, x: u16, y: u16, w: u16, h: u16) -> Result<()> {
    if x as u32 + w as u32 > fb_w as u32 || y as u32 + h as u32 > fb_h as u32 {
        bail!(
            "VNC-Server sendet Rechteck außerhalb des Bildes ({x},{y} {w}x{h} bei {fb_w}x{fb_h})"
        );
    }
    Ok(())
}

fn read_raw_rect(
    sock: &mut TcpStream,
    fb: &mut [u8],
    fb_width: u16,
    x: u16,
    y: u16,
    w: u16,
    h: u16,
) -> Result<()> {
    let fbw = fb_width as usize;
    let (x, y, w, h) = (x as usize, y as usize, w as usize, h as usize);
    let mut row = vec![0u8; w * 4];
    for r in 0..h {
        sock.read_exact(&mut row)?;
        let base = (y + r) * fbw * 4 + x * 4;
        for c in 0..w {
            let s = c * 4;
            // Wire [B,G,R,X] → RGBA
            fb[base + s] = row[s + 2];
            fb[base + s + 1] = row[s + 1];
            fb[base + s + 2] = row[s];
            fb[base + s + 3] = 255;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)] // CopyRect: Puffer, Größe, Quelle, Ziel, Ausmaß
fn copy_rect(
    fb: &mut [u8],
    fb_width: u16,
    fb_height: u16,
    sx: u16,
    sy: u16,
    dx: u16,
    dy: u16,
    w: u16,
    h: u16,
) {
    let fbw = fb_width as usize;
    let (sx, sy, dx, dy, w, h) = (
        sx as usize,
        sy as usize,
        dx as usize,
        dy as usize,
        w as usize,
        h as usize,
    );
    if sy + h > fb_height as usize || dy + h > fb_height as usize {
        return;
    }
    for r in 0..h {
        let srow = (sy + r) * fbw * 4 + sx * 4;
        let drow = (dy + r) * fbw * 4 + dx * 4;
        fb.copy_within(srow..srow + w * 4, drow);
    }
}

/// VNC-DES: Passwort-Bytes bit-reversed als DES-Schlüssel, Challenge verschlüsseln.
fn vnc_des_response(password: &str, challenge: &[u8; 16]) -> [u8; 16] {
    let mut key = [0u8; 8];
    for (i, b) in password.bytes().take(8).enumerate() {
        key[i] = b.reverse_bits();
    }
    let key_ga = des::cipher::Key::<des::Des>::from_fn(|i| key[i]);
    let cipher = des::Des::new(&key_ga);
    let mut out = *challenge;
    let mut b0 = des::cipher::Block::<des::Des>::from_fn(|i| out[i]);
    let mut b1 = des::cipher::Block::<des::Des>::from_fn(|i| out[8 + i]);
    cipher.encrypt_block(&mut b0);
    cipher.encrypt_block(&mut b1);
    out[0..8].copy_from_slice(&b0);
    out[8..16].copy_from_slice(&b1);
    out
}

/// Unicode-Zeichen → X11-Keysym (Latin-1 direkt, sonst UCS-Schema 0x01000000+cp).
fn char_to_keysym(ch: char) -> u32 {
    let cp = ch as u32;
    if (0x20..=0xFF).contains(&cp) {
        cp
    } else {
        0x0100_0000 + cp
    }
}

/// Browser `KeyboardEvent.code` → X11-Keysym.
fn keysym_for_code(code: &str) -> Option<u32> {
    Some(match code {
        "Backspace" => 0xFF08,
        "Tab" => 0xFF09,
        "Enter" => 0xFF0D,
        "ShiftLeft" => 0xFFE1,
        "ShiftRight" => 0xFFE2,
        "ControlLeft" => 0xFFE3,
        "ControlRight" => 0xFFE4,
        "AltLeft" => 0xFFE9,
        "AltRight" => 0xFFEA,
        "MetaLeft" => 0xFFEB,
        "MetaRight" => 0xFFEC,
        "Escape" => 0xFF1B,
        "Space" => 0x20,
        "Home" => 0xFF50,
        "ArrowLeft" => 0xFF51,
        "ArrowUp" => 0xFF52,
        "ArrowRight" => 0xFF53,
        "ArrowDown" => 0xFF54,
        "PageUp" => 0xFF55,
        "PageDown" => 0xFF56,
        "End" => 0xFF57,
        "Insert" => 0xFF63,
        "Delete" => 0xFFFF,
        "F1" => 0xFFBE,
        "F2" => 0xFFBF,
        "F3" => 0xFFC0,
        "F4" => 0xFFC1,
        "F5" => 0xFFC2,
        "F6" => 0xFFC3,
        "F7" => 0xFFC4,
        "F8" => 0xFFC5,
        "F9" => 0xFFC6,
        "F10" => 0xFFC7,
        "F11" => 0xFFC8,
        "F12" => 0xFFC9,
        "CapsLock" => 0xFFE5,
        "NumLock" => 0xFF7F,
        "ScrollLock" => 0xFF14,
        "Minus" => 0x2D,
        "Equal" => 0x3D,
        "BracketLeft" => 0x5B,
        "BracketRight" => 0x5D,
        "Semicolon" => 0x3B,
        "Quote" => 0x27,
        "Backquote" => 0x60,
        "Backslash" => 0x5C,
        "Comma" => 0x2C,
        "Period" => 0x2E,
        "Slash" => 0x2F,
        "NumpadAdd" => 0xFFAB,
        "NumpadSubtract" => 0xFFAD,
        "NumpadMultiply" => 0xFFAA,
        "NumpadDivide" => 0xFFAF,
        "NumpadDecimal" => 0xFFAE,
        "NumpadEnter" => 0xFF8D,
        c if c.starts_with("Key") && c.len() == 4 => c.as_bytes()[3].to_ascii_lowercase() as u32,
        c if c.starts_with("Digit") && c.len() == 6 => c.as_bytes()[5] as u32,
        c if c.starts_with("Numpad") && c.len() == 7 => 0xFFB0 + (c.as_bytes()[6] - b'0') as u32,
        _ => return None,
    })
}

#[cfg(test)]
mod handshake_tests {
    use super::*;
    use std::io::Cursor;

    /// Gegenstelle für Tests: liest vorbereitete Server-Bytes, sammelt die Client-Bytes.
    struct Peer {
        rx: Cursor<Vec<u8>>,
        tx: Vec<u8>,
    }
    impl Peer {
        fn new(server: &[&[u8]]) -> Self {
            Self {
                rx: Cursor::new(server.concat()),
                tx: Vec::new(),
            }
        }
        fn rest(&self) -> usize {
            self.rx.get_ref().len() - self.rx.position() as usize
        }
    }
    impl Read for Peer {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.rx.read(buf)
        }
    }
    impl Write for Peer {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.tx.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn version_mapping() {
        assert_eq!(rfb_version(b"RFB 003.003\n"), Some(3));
        assert_eq!(rfb_version(b"RFB 003.005\n"), Some(3));
        assert_eq!(rfb_version(b"RFB 003.007\n"), Some(7));
        assert_eq!(rfb_version(b"RFB 003.008\n"), Some(8));
        assert_eq!(rfb_version(b"RFB 003.889\n"), Some(8));
        assert_eq!(rfb_version(b"RFB 004.001\n"), Some(8));
        assert_eq!(rfb_version(b"SSH-2.0-Open"), None);
    }

    #[test]
    fn v38_none_reads_security_result() {
        // danach folgt ServerInit: es darf kein Byte davon verbraucht sein
        let mut p = Peer::new(&[b"RFB 003.008\n", &[1, 1], &[0, 0, 0, 0], b"INIT"]);
        rfb_handshake(&mut p, "").unwrap();
        assert_eq!(p.tx, b"RFB 003.008\n\x01");
        assert_eq!(p.rest(), 4);
    }

    #[test]
    fn v38_none_rejected_shows_reason() {
        let mut p = Peer::new(&[
            b"RFB 003.008\n",
            &[1, 1],
            &[0, 0, 0, 1],
            &[0, 0, 0, 4],
            b"voll",
        ]);
        let e = rfb_handshake(&mut p, "").unwrap_err().to_string();
        assert!(e.contains("voll"), "{e}");
    }

    #[test]
    fn v37_none_has_no_security_result() {
        let mut p = Peer::new(&[b"RFB 003.007\n", &[1, 1], b"INIT"]);
        rfb_handshake(&mut p, "").unwrap();
        assert_eq!(p.tx, b"RFB 003.007\n\x01");
        assert_eq!(p.rest(), 4);
    }

    #[test]
    fn v33_server_decides_type() {
        // None
        let mut p = Peer::new(&[b"RFB 003.003\n", &[0, 0, 0, 1], b"INIT"]);
        rfb_handshake(&mut p, "geheim").unwrap();
        assert_eq!(p.tx, b"RFB 003.003\n");
        assert_eq!(p.rest(), 4);
        // VNC-Authentifizierung: Challenge, Antwort (16 Byte), Ergebnis
        let mut p = Peer::new(&[
            b"RFB 003.003\n",
            &[0, 0, 0, 2],
            &[7u8; 16],
            &[0, 0, 0, 0],
            b"INIT",
        ]);
        rfb_handshake(&mut p, "geheim").unwrap();
        assert_eq!(p.tx.len(), 12 + 16);
        assert_eq!(&p.tx[12..], &vnc_des_response("geheim", &[7u8; 16]));
        assert_eq!(p.rest(), 4);
        // Ablehnung mit Begründung
        let mut p = Peer::new(&[b"RFB 003.003\n", &[0, 0, 0, 0], &[0, 0, 0, 3], b"nein"]);
        let e = rfb_handshake(&mut p, "").unwrap_err().to_string();
        assert!(e.contains("nei"), "{e}");
    }

    #[test]
    fn v38_vnc_auth_and_wrong_password() {
        let mut p = Peer::new(&[b"RFB 003.008\n", &[2, 1, 2], &[9u8; 16], &[0, 0, 0, 0]]);
        rfb_handshake(&mut p, "geheim").unwrap();
        assert_eq!(
            p.tx[12], 2,
            "mit Passwort wird VNC-Authentifizierung gewählt"
        );
        let mut p = Peer::new(&[b"RFB 003.008\n", &[2, 1, 2]]);
        let mut q = Peer::new(&[b"RFB 003.008\n", &[2, 1, 2], &[0, 0, 0, 0]]);
        assert!(rfb_handshake(&mut p, "").is_err(), "Ergebnis fehlt");
        rfb_handshake(&mut q, "").unwrap();
        assert_eq!(q.tx[12], 1, "ohne Passwort wird None gewählt");
        let mut p = Peer::new(&[
            b"RFB 003.008\n",
            &[1, 2],
            &[9u8; 16],
            &[0, 0, 0, 1],
            &[0, 0, 0, 6],
            b"falsch",
        ]);
        let e = rfb_handshake(&mut p, "x").unwrap_err().to_string();
        assert!(e.contains("fehlgeschlagen") && e.contains("falsch"), "{e}");
    }

    #[test]
    fn unsupported_type_and_no_vnc() {
        let mut p = Peer::new(&[b"RFB 003.008\n", &[1, 19]]);
        assert!(rfb_handshake(&mut p, "")
            .unwrap_err()
            .to_string()
            .contains("19"));
        let mut p = Peer::new(&[b"SSH-2.0-OpenSSH"]);
        assert!(rfb_handshake(&mut p, "")
            .unwrap_err()
            .to_string()
            .contains("Kein VNC-Server"));
    }
}

#[cfg(test)]
mod bounds_tests {
    use super::*;

    #[test]
    fn skip_bytes_consumes_exactly() {
        let data = vec![7u8; 40_000];
        let mut cur = std::io::Cursor::new(data);
        skip_bytes(&mut cur, 39_999).unwrap();
        assert_eq!(cur.position(), 39_999);
        assert!(skip_bytes(&mut cur, 2).is_err());
    }

    #[test]
    fn rejects_huge_or_empty_framebuffer() {
        assert!(check_fb_size(1920, 1080).is_ok());
        assert!(check_fb_size(8192, 8192).is_ok());
        assert!(check_fb_size(65535, 65535).is_err());
        assert!(check_fb_size(0, 600).is_err());
    }

    #[test]
    fn rejects_rect_outside_framebuffer() {
        assert!(check_rect(800, 600, 0, 0, 800, 600).is_ok());
        assert!(check_rect(800, 600, 799, 599, 1, 1).is_ok());
        assert!(check_rect(800, 600, 700, 0, 101, 10).is_err());
        assert!(check_rect(800, 600, 0, 590, 10, 11).is_err());
        assert!(check_rect(800, 600, 65535, 65535, 65535, 65535).is_err());
    }
}
