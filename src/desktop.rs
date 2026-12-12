//! Gemeinsame Infrastruktur für Remote-Desktop-Protokolle (RDP/VNC).
//!
//! Protokoll zum Browser:
//! - Text-Frames (JSON): `{"type":"resize"|"status"|"clipboard", ...}`
//! - Binär-Frames (Kacheln): `[u16 x][u16 y][u16 w][u16 h][u8 fmt]payload`
//!   fmt 0 = JPEG (RGBA vorher)
//!
//! Vom Browser (JSON-Text): mouse_move, mouse_button, wheel, key, text, clipboard, close.

use anyhow::{Context, Result};
use serde::Deserialize;
use tokio::sync::mpsc;

pub const TILE_FMT_JPEG: u8 = 0;
/// Bildwiederholrate begrenzen (ms) – Frames werden zusammengefasst
pub const FLUSH_INTERVAL_MS: u64 = 66;

/// Eingabe-Ereignisse vom Browser an das Protokoll-Backend.
#[derive(Debug, Clone)]
pub enum DesktopIn {
    MouseMove {
        x: u16,
        y: u16,
    },
    MouseButton {
        button: u8,
        down: bool,
        x: u16,
        y: u16,
    },
    Wheel {
        x: u16,
        y: u16,
        delta: i32,
    },
    /// Hardware-Tastencode (Browser `KeyboardEvent.code`), z. B. "KeyA"
    Key {
        code: String,
        down: bool,
    },
    /// Unicode-Texteingabe (Fallback für Zeichen ohne Scancode)
    Text {
        text: String,
    },
    Clipboard {
        text: String,
    },
    Close,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum RawMsg {
    MouseMove {
        x: u16,
        y: u16,
    },
    MouseButton {
        button: u8,
        down: bool,
        x: u16,
        y: u16,
    },
    Wheel {
        x: u16,
        y: u16,
        delta: i32,
    },
    Key {
        code: String,
        down: bool,
    },
    Text {
        text: String,
    },
    Clipboard {
        text: String,
    },
    Close {},
}

pub fn parse_client_msg(text: &str) -> Option<DesktopIn> {
    match serde_json::from_str::<RawMsg>(text).ok()? {
        RawMsg::MouseMove { x, y } => Some(DesktopIn::MouseMove { x, y }),
        RawMsg::MouseButton { button, down, x, y } => {
            Some(DesktopIn::MouseButton { button, down, x, y })
        }
        RawMsg::Wheel { x, y, delta } => Some(DesktopIn::Wheel { x, y, delta }),
        RawMsg::Key { code, down } => Some(DesktopIn::Key { code, down }),
        RawMsg::Text { text } => Some(DesktopIn::Text { text }),
        RawMsg::Clipboard { text } => Some(DesktopIn::Clipboard { text }),
        RawMsg::Close {} => Some(DesktopIn::Close),
    }
}

/// Ausgangskanal zum Browser (über den WebSocket-Sender-Task).
pub type DesktopOut = mpsc::UnboundedSender<Vec<u8>>;
pub type DesktopInRx = mpsc::UnboundedReceiver<DesktopIn>;

pub fn send_json(out: &DesktopOut, v: &serde_json::Value) {
    let _ = out.send(v.to_string().into_bytes());
}

pub fn send_status(out: &DesktopOut, level: &str, text: impl Into<String>) {
    send_json(
        out,
        &serde_json::json!({"type": "status", "level": level, "text": text.into()}),
    );
}

pub fn send_resize(out: &DesktopOut, width: u16, height: u16) {
    send_json(
        out,
        &serde_json::json!({"type": "resize", "width": width, "height": height}),
    );
}

pub fn send_clipboard(out: &DesktopOut, text: impl Into<String>) {
    send_json(
        out,
        &serde_json::json!({"type": "clipboard", "text": text.into()}),
    );
}

/// Sendet eine Bildkachel (JPEG) an den Browser.
pub fn send_tile(out: &DesktopOut, x: u16, y: u16, w: u16, h: u16, jpeg: &[u8]) {
    let mut frame = Vec::with_capacity(9 + jpeg.len());
    frame.extend_from_slice(&x.to_be_bytes());
    frame.extend_from_slice(&y.to_be_bytes());
    frame.extend_from_slice(&w.to_be_bytes());
    frame.extend_from_slice(&h.to_be_bytes());
    frame.push(TILE_FMT_JPEG);
    frame.extend_from_slice(jpeg);
    let _ = out.send(frame);
}

/// Sammelt geänderte Bildbereiche als Bounding-Box.
#[derive(Debug, Clone, Copy)]
pub struct DirtyRegion {
    pub left: u16,
    pub top: u16,
    pub right: u16,
    pub bottom: u16,
    set: bool,
}

impl Default for DirtyRegion {
    fn default() -> Self {
        Self {
            left: u16::MAX,
            top: u16::MAX,
            right: 0,
            bottom: 0,
            set: false,
        }
    }
}

impl DirtyRegion {
    pub fn add(&mut self, x: u16, y: u16, w: u16, h: u16) {
        if w == 0 || h == 0 {
            return;
        }
        let r = x.saturating_add(w.saturating_sub(1));
        let b = y.saturating_add(h.saturating_sub(1));
        if !self.set {
            self.left = x;
            self.top = y;
            self.right = r;
            self.bottom = b;
            self.set = true;
        } else {
            self.left = self.left.min(x);
            self.top = self.top.min(y);
            self.right = self.right.max(r);
            self.bottom = self.bottom.max(b);
        }
    }

    /// Gibt (x, y, w, h) zurück und leert die Region.
    pub fn take(&mut self) -> Option<(u16, u16, u16, u16)> {
        if !self.set {
            return None;
        }
        self.set = false;
        let (x, y) = (self.left, self.top);
        let out = (x, y, self.right - x + 1, self.bottom - y + 1);
        *self = DirtyRegion::default();
        Some(out)
    }
}

/// Kodiert einen RGBA-Bereich (mit Zeilen-Stride in Bytes) als JPEG.
pub fn encode_jpeg_strided(
    rgba: &[u8],
    stride: usize,
    w: u16,
    h: u16,
    quality: u8,
) -> Result<Vec<u8>> {
    let w = w as usize;
    let h = h as usize;
    let mut packed = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        let start = row * stride;
        let end = start + w * 4;
        if end > rgba.len() {
            break;
        }
        packed.extend_from_slice(&rgba[start..end]);
    }
    if packed.len() != w * h * 4 {
        anyhow::bail!("unvollständiger Bildbereich");
    }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality)
        .encode(&packed, w as u16, h as u16, jpeg_encoder::ColorType::Rgba)
        .context("JPEG-Kodierung fehlgeschlagen")?;
    Ok(out)
}
