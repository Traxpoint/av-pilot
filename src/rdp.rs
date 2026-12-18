//! RDP-Client auf Basis von IronRDP (Devolutions) – WebSocket-Bridge.
//!
//! Verbindung mit NLA (CredSSP) und/oder TLS; Grafik-Updates werden als
//! JPEG-Kacheln an den Browser gesendet, Eingaben als Fast-Path-Events zurück.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use ironrdp_async::FramedWrite as _;
use ironrdp_connector::sspi::NetworkRequest;
use ironrdp_connector::{
    ClientConnector, Config, ConnectionOutcome, Credentials, DesktopSize, ServerName,
};
use ironrdp_graphics::image_processing::PixelFormat;
use ironrdp_input::{Database, MouseButton, MousePosition, Operation, Scancode, WheelRotations};
use ironrdp_pdu::geometry::InclusiveRectangle;
use ironrdp_pdu::{gcc, rdp};
use ironrdp_session::image::DecodedImage;
use ironrdp_session::{ActiveStageBuilder, ActiveStageOutput};

use crate::desktop::{
    send_resize, send_status, send_tile, DesktopIn, DesktopInRx, DesktopOut, DirtyRegion,
    FLUSH_INTERVAL_MS,
};
use crate::models::Connection;
use crate::state::AppState;

const JPEG_QUALITY: u8 = 80;
/// Zeitlimits für den Aufbau: Namensauflösung/TCP, Aushandlung/TLS, Anmeldung.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(30);

pub async fn run(
    state: Arc<AppState>,
    conn: Connection,
    (width, height, keyboard_layout): (u16, u16, u32),
    in_rx: DesktopInRx,
    out: DesktopOut,
) {
    if let Err(e) = run_inner(state, conn, (width, height, keyboard_layout), in_rx, &out).await {
        send_status(&out, "error", format!("RDP getrennt: {e:#}"));
    }
}

/// Kein Kerberos-Netzwerkclient (nur NTLM/CredSSP mit Passwort).
struct NoopNetworkClient;

impl ironrdp_async::NetworkClient for NoopNetworkClient {
    fn send(
        &mut self,
        _request: &NetworkRequest,
    ) -> impl std::future::Future<Output = ironrdp_connector::ConnectorResult<Vec<u8>>> {
        std::future::ready(Err(ironrdp_connector::reason_err!(
            "NetworkClient",
            "Kerberos-Netzwerkclient nicht verfügbar"
        )))
    }
}

/// StreamWrapper-Implementierung für beliebige Tokio-Streams (TCP und TLS).
pub struct TokioStream<T>(pub T);

impl<T> ironrdp_async::StreamWrapper for TokioStream<T> {
    type InnerStream = T;

    fn from_inner(stream: T) -> Self {
        Self(stream)
    }
    fn into_inner(self) -> T {
        self.0
    }
    fn get_inner(&self) -> &T {
        &self.0
    }
    fn get_inner_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T> ironrdp_async::FramedRead for TokioStream<T>
where
    T: Unpin + tokio::io::AsyncRead + Send,
{
    type ReadFut<'a>
        = std::pin::Pin<Box<dyn std::future::Future<Output = std::io::Result<usize>> + Send + 'a>>
    where
        Self: 'a;

    fn read<'a>(&'a mut self, buf: &'a mut ironrdp_async::bytes::BytesMut) -> Self::ReadFut<'a> {
        Box::pin(async move {
            use tokio::io::AsyncReadExt;
            let mut tmp = [0u8; 8192];
            let n = self.0.read(&mut tmp).await?;
            buf.extend_from_slice(&tmp[..n]);
            Ok(n)
        })
    }
}

impl<T> ironrdp_async::FramedWrite for TokioStream<T>
where
    T: Unpin + tokio::io::AsyncWrite + Send,
{
    type WriteAllFut<'write>
        = std::pin::Pin<Box<dyn std::future::Future<Output = std::io::Result<()>> + Send + 'write>>
    where
        Self: 'write;

    fn write_all<'a>(&'a mut self, buf: &'a [u8]) -> Self::WriteAllFut<'a> {
        Box::pin(async move {
            use tokio::io::AsyncWriteExt;
            self.0.write_all(buf).await
        })
    }
}

type RdpFramed = ironrdp_async::Framed<TokioStream<ironrdp_tls::TlsStream<tokio::net::TcpStream>>>;

async fn run_inner(
    state: Arc<AppState>,
    conn: Connection,
    (req_width, req_height, keyboard_layout): (u16, u16, u32),
    mut in_rx: DesktopInRx,
    out: &DesktopOut,
) -> Result<()> {
    let width = conn.desktop_width.unwrap_or(req_width).max(200);
    let height = conn.desktop_height.unwrap_or(req_height).max(200);

    // Multi-LAN: optional an eine Schnittstelle binden (SO_BINDTODEVICE)
    let addr = tokio::time::timeout(
        CONNECT_TIMEOUT,
        tokio::net::lookup_host((conn.host.as_str(), conn.port)),
    )
    .await
    .context("Zeitlimit bei der Namensauflösung")??
    .next()
    .context("Hostname kann nicht aufgelöst werden")?;
    // IPv4 oder IPv6, je nach aufgelöster Adresse
    let socket = if addr.is_ipv6() {
        tokio::net::TcpSocket::new_v6()?
    } else {
        tokio::net::TcpSocket::new_v4()?
    };
    if let Some(dev) = &conn.bind_device {
        crate::netif::bind_tcp(&socket, dev, addr.is_ipv6())?;
    }
    let stream = tokio::time::timeout(CONNECT_TIMEOUT, socket.connect(addr))
        .await
        .with_context(|| {
            format!(
                "Zeitlimit beim Verbindungsaufbau zu {}:{}",
                conn.host, conn.port
            )
        })?
        .with_context(|| {
            format!(
                "TCP-Verbindung zu {}:{} fehlgeschlagen",
                conn.host, conn.port
            )
        })?;
    let _ = stream.set_nodelay(true);
    let client_addr = stream.local_addr()?;

    // enable_audio_playback ist ab ironrdp-connector 0.13 veraltet, muss im Literal aber stehen
    #[allow(deprecated)]
    let config = Config {
        desktop_size: DesktopSize { width, height },
        monitor_layout: None,
        desktop_scale_factor: 0,
        desktop_physical_size: None,
        desktop_orientation: None,
        device_scale_factor: None,
        monitor_extended_layout: None,
        relative_mouse_input: false,
        enable_tls: true,
        enable_credssp: true,
        // ironrdp-connector 0.13: kein Ton (wie bisher), RDP-Version wie bisher (5+)
        audio_playback_mode: Some(ironrdp_connector::AudioPlaybackMode::Disabled),
        rdp_version: gcc::RdpVersion::V5_PLUS,
        enable_standard_rdp_security: false,
        credentials: Credentials::UsernamePassword {
            username: conn.username.clone(),
            password: conn.password.clone().unwrap_or_default(),
        },
        domain: conn.domain.clone().filter(|d| !d.is_empty()),
        client_build: 3790,
        client_name: "av-pilot".to_string(),
        keyboard_type: gcc::KeyboardType::IBM_ENHANCED,
        keyboard_subtype: 0,
        keyboard_functional_keys_count: 12,
        keyboard_layout, // nach Sprache der Oberfläche (desktop::keyboard_layout)
        connection_type: gcc::ConnectionType::Lan,
        ime_file_name: String::new(),
        bitmap: None,
        dig_product_id: String::new(),
        client_dir: "C:\\avpilot".to_string(),
        alternate_shell: String::new(),
        work_dir: String::new(),
        remote_application_mode: false,
        rail_support_level: rdp::capability_sets::RailSupportLevel::empty(),
        platform: rdp::capability_sets::MajorPlatformType::UNSPECIFIED,
        hardware_id: None,
        request_data: None,
        autologon: false,
        enable_audio_playback: false,
        enable_audio_capture: false,
        performance_flags: rdp::client_info::PerformanceFlags::empty(),
        license_cache: None,
        timezone_info: rdp::client_info::TimezoneInfo::default(),
        compression_type: None,
        enable_server_pointer: true, // Server zeichnet den Mauszeiger ins Bild
        pointer_software_rendering: false,
        multitransport_flags: None,
        support_dyn_vc_gfx_protocol: false,
    };

    let mut framed: ironrdp_async::Framed<TokioStream<tokio::net::TcpStream>> =
        ironrdp_async::Framed::new(stream);
    let mut connector = ClientConnector::new(config, client_addr);

    // 1) Verbindungsaufbau bis zur Sicherheits-Aushandlung
    let should_upgrade = tokio::time::timeout(
        HANDSHAKE_TIMEOUT,
        ironrdp_async::connect_begin(&mut framed, &mut connector),
    )
    .await
    .context("Zeitlimit beim RDP-Verbindungsaufbau – der Server antwortet nicht")?
    .map_err(|e| anyhow!("RDP-Verbindungsaufbau: {e}"))?;

    // 2) TLS-Upgrade. RDP-Server nutzen fast immer selbstsignierte Zertifikate,
    //    eine CA-Prüfung scheitert daher praktisch immer. Stattdessen
    //    Trust-On-First-Use wie bei SSH: Schlüssel beim ersten Kontakt merken,
    //    danach muss er übereinstimmen – geprüft VOR CredSSP, damit ein
    //    Man-in-the-Middle das Passwort nie zu sehen bekommt.
    let (tls_stream, cert) = tokio::time::timeout(
        HANDSHAKE_TIMEOUT,
        ironrdp_tls::upgrade(framed.into_inner_no_leftover(), &conn.host),
    )
    .await
    .context("Zeitlimit beim RDP-TLS-Handshake")?
    .context("RDP-TLS-Handshake fehlgeschlagen")?;
    let server_public_key = ironrdp_tls::extract_tls_server_public_key(&cert)
        .ok_or_else(|| anyhow!("Server-Zertifikat ohne Public Key"))?
        .to_vec();
    match crate::hostkeys::check_rdp(&state.data_dir, &conn.host, conn.port, &server_public_key)? {
        crate::hostkeys::RdpCheck::Match => {}
        crate::hostkeys::RdpCheck::Learned(fp) => {
            tracing::info!(
                "RDP {}:{}: neuer Server-Schlüssel gespeichert ({fp})",
                conn.host,
                conn.port
            );
            send_status(
                out,
                "info",
                format!("Neuer Server-Schlüssel gespeichert: {fp}"),
            );
        }
    }
    let mut framed: RdpFramed = ironrdp_async::Framed::new(tls_stream);
    let upgraded = ironrdp_async::mark_as_upgraded(should_upgrade, &mut connector);

    // 3) NLA/CredSSP + Rest der Sequenz
    let outcome = tokio::time::timeout(
        LOGIN_TIMEOUT,
        ironrdp_async::connect_finalize(
            upgraded,
            connector,
            &mut framed,
            &mut NoopNetworkClient,
            ServerName::new(conn.host.clone()),
            server_public_key,
            None,
        ),
    )
    .await
    .context("Zeitlimit bei der RDP-Anmeldung")?
    .map_err(|e| anyhow!("RDP-Anmeldung fehlgeschlagen: {e}"))?;

    let result = match outcome {
        ConnectionOutcome::Connected(r) => r,
        ConnectionOutcome::Redirected(_) => bail!("Server-Redirect wird nicht unterstützt"),
    };

    let mut stage = ActiveStageBuilder {
        static_channels: result.static_channels,
        user_channel_id: result.user_channel_id,
        io_channel_id: result.io_channel_id,
        message_channel_id: result.message_channel_id,
        share_id: result.share_id,
        compression_type: result.compression_type,
        enable_server_pointer: true,
        pointer_software_rendering: false,
    }
    .build();

    let (w, h) = (result.desktop_size.width, result.desktop_size.height);
    // Vor dem Anlegen des Bildpuffers prüfen: 65535 × 65535 wären rund 17 GB
    crate::desktop::check_fb_size("RDP", w, h)?;
    let mut image = DecodedImage::new(PixelFormat::RgbA32, w, h);
    send_status(
        out,
        "info",
        format!("Verbunden mit {}:{}", conn.host, conn.port),
    );
    send_resize(out, w, h);

    let mut dirty = DirtyRegion::default();
    dirty.add(0, 0, w, h);
    let mut input_db = Database::new();
    let mut ticker = tokio::time::interval(Duration::from_millis(FLUSH_INTERVAL_MS));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            pdu = framed.read_pdu() => {
                let (action, frame) = pdu.context("RDP-Verbindung verloren")?;
                let outputs = stage
                    .process(&mut image, action, &frame, None)
                    .map_err(|e| anyhow!("RDP-Verarbeitung: {e}"))?;
                handle_outputs(&outputs, &mut framed, &mut dirty).await?;
            }
            msg = in_rx.recv() => {
                match msg {
                    Some(DesktopIn::Close) | None => {
                        if let Ok(outputs) = stage.graceful_shutdown() {
                            let _ = handle_outputs(&outputs, &mut framed, &mut dirty).await;
                        }
                        return Ok(());
                    }
                    Some(other) => {
                        let ops = to_operations(other);
                        if !ops.is_empty() {
                            let events = input_db.apply(ops);
                            let outputs = stage
                                .process_fastpath_input(&mut image, &events)
                                .map_err(|e| anyhow!("RDP-Eingabe: {e}"))?;
                            handle_outputs(&outputs, &mut framed, &mut dirty).await?;
                        }
                    }
                }
            }
            _ = ticker.tick() => {
                // Nur wenn der Browser mitkommt; sonst sammeln sich die
                // Änderungen und gehen später als eine Kachel hinaus.
                if !out.tile_room() {
                    continue;
                }
                if let Some((x, y, tw, th)) = dirty.take() {
                    let rect = InclusiveRectangle {
                        left: x,
                        top: y,
                        right: x.saturating_add(tw - 1),
                        bottom: y.saturating_add(th - 1),
                    };
                    let data = image.data_for_rect(&rect);
                    // Bereich kopieren (schnell) und die JPEG-Kodierung
                    // (langsam bei großen Flächen) in einen Blocking-Thread
                    // geben: der Tokio-Worker bleibt für Überwachung und
                    // Web-API frei.
                    if let Ok(packed) = crate::desktop::pack_rect(data, image.stride(), tw, th) {
                        let jpeg = tokio::task::spawn_blocking(move || {
                            crate::desktop::encode_jpeg_packed(&packed, tw, th, JPEG_QUALITY)
                        })
                        .await;
                        if let Ok(Ok(jpeg)) = jpeg {
                            send_tile(out, x, y, tw, th, &jpeg);
                        }
                    }
                }
            }
        }
    }
}

async fn handle_outputs(
    outputs: &[ActiveStageOutput],
    framed: &mut RdpFramed,
    dirty: &mut DirtyRegion,
) -> Result<()> {
    for output in outputs {
        match output {
            ActiveStageOutput::ResponseFrame(frame) => {
                framed.write_all(frame).await?;
            }
            ActiveStageOutput::GraphicsUpdate(rect) => {
                let rw = rect.right.saturating_sub(rect.left) + 1;
                let rh = rect.bottom.saturating_sub(rect.top) + 1;
                dirty.add(rect.left, rect.top, rw, rh);
            }
            _ => {} // Pointer-Updates etc. – Server zeichnet den Zeiger selbst
        }
    }
    Ok(())
}

fn to_operations(msg: DesktopIn) -> Vec<Operation> {
    match msg {
        DesktopIn::MouseMove { x, y } => vec![Operation::MouseMove(MousePosition { x, y })],
        DesktopIn::MouseButton { button, down, x, y } => {
            let mut ops = vec![Operation::MouseMove(MousePosition { x, y })];
            if let Some(b) = MouseButton::from_web_button(button) {
                ops.push(if down {
                    Operation::MouseButtonPressed(b)
                } else {
                    Operation::MouseButtonReleased(b)
                });
            }
            ops
        }
        DesktopIn::Wheel { x, y, delta } => vec![
            Operation::MouseMove(MousePosition { x, y }),
            Operation::WheelRotations(WheelRotations {
                is_vertical: true,
                rotation_units: (delta / 120).clamp(-9, 9) as i16,
            }),
        ],
        DesktopIn::Key { code, down } => match scancode_for_code(&code) {
            Some(sc) => vec![if down {
                Operation::KeyPressed(sc)
            } else {
                Operation::KeyReleased(sc)
            }],
            None => vec![],
        },
        DesktopIn::Text { text } => text
            .chars()
            .flat_map(|c| {
                [
                    Operation::UnicodeKeyPressed(c),
                    Operation::UnicodeKeyReleased(c),
                ]
            })
            .collect(),
        DesktopIn::Clipboard { .. } | DesktopIn::Close => vec![],
    }
}

/// Browser `KeyboardEvent.code` → Windows-Scancode (Set 1, 0xE000 = extended).
fn scancode_for_code(code: &str) -> Option<Scancode> {
    let sc: u16 = match code {
        "Escape" => 0x01,
        "Backspace" => 0x0E,
        "Tab" => 0x0F,
        "Enter" => 0x1C,
        "NumpadEnter" => 0xE01C,
        "Space" => 0x39,
        "ShiftLeft" => 0x2A,
        "ShiftRight" => 0x36,
        "ControlLeft" => 0x1D,
        "ControlRight" => 0xE01D,
        "AltLeft" => 0x38,
        "AltRight" => 0xE038,
        "MetaLeft" => 0xE05B,
        "MetaRight" => 0xE05C,
        "CapsLock" => 0x3A,
        "NumLock" => 0x45,
        "ScrollLock" => 0x46,
        "ArrowUp" => 0xE048,
        "ArrowDown" => 0xE050,
        "ArrowLeft" => 0xE04B,
        "ArrowRight" => 0xE04D,
        "Insert" => 0xE052,
        "Delete" => 0xE053,
        "Home" => 0xE047,
        "End" => 0xE04F,
        "PageUp" => 0xE049,
        "PageDown" => 0xE051,
        "Minus" => 0x0C,
        "Equal" => 0x0D,
        "BracketLeft" => 0x1A,
        "BracketRight" => 0x1B,
        "Semicolon" => 0x27,
        "Quote" => 0x28,
        "Backquote" => 0x29,
        "Backslash" => 0x2B,
        "Comma" => 0x33,
        "Period" => 0x34,
        "Slash" => 0x35,
        "IntlBackslash" => 0x56,
        "NumpadDivide" => 0xE035,
        "NumpadMultiply" => 0x37,
        "NumpadSubtract" => 0x4A,
        "NumpadAdd" => 0x4E,
        "NumpadDecimal" => 0x53,
        "F1" => 0x3B,
        "F2" => 0x3C,
        "F3" => 0x3D,
        "F4" => 0x3E,
        "F5" => 0x3F,
        "F6" => 0x40,
        "F7" => 0x41,
        "F8" => 0x42,
        "F9" => 0x43,
        "F10" => 0x44,
        "F11" => 0x57,
        "F12" => 0x58,
        c if c.starts_with("Key") && c.len() == 4 => {
            const LETTERS: &[(&str, u16)] = &[
                ("Q", 0x10),
                ("W", 0x11),
                ("E", 0x12),
                ("R", 0x13),
                ("T", 0x14),
                ("Y", 0x15),
                ("U", 0x16),
                ("I", 0x17),
                ("O", 0x18),
                ("P", 0x19),
                ("A", 0x1E),
                ("S", 0x1F),
                ("D", 0x20),
                ("F", 0x21),
                ("G", 0x22),
                ("H", 0x23),
                ("J", 0x24),
                ("K", 0x25),
                ("L", 0x26),
                ("Z", 0x2C),
                ("X", 0x2D),
                ("C", 0x2E),
                ("V", 0x2F),
                ("B", 0x30),
                ("N", 0x31),
                ("M", 0x32),
            ];
            LETTERS
                .iter()
                .find(|(l, _)| c[3..] == **l)
                .map(|(_, sc)| *sc)?
        }
        c if c.starts_with("Digit") && c.len() == 6 => {
            const DIGITS: &[u16] = &[0x0B, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A];
            *DIGITS.get(c.as_bytes()[5].wrapping_sub(b'0') as usize)?
        }
        c if c.starts_with("Numpad") && c.len() == 7 => {
            const PAD: &[u16] = &[0x52, 0x4F, 0x50, 0x51, 0x4B, 0x4C, 0x4D, 0x47, 0x48, 0x49];
            *PAD.get(c.as_bytes()[6].wrapping_sub(b'0') as usize)?
        }
        _ => return None,
    };
    Some(Scancode::from_u16(sc))
}
