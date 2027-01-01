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

/// Warteschlange zum Browser: so viele Nachrichten (Kacheln und JSON).
pub const OUT_QUEUE: usize = 64;
/// Neue Kacheln nur, solange höchstens so viele Nachrichten warten. Liest der
/// Browser langsamer, als das Bild sich ändert, sammeln sich die Änderungen
/// im Änderungsbereich und gehen später als eine Kachel hinaus – statt als
/// wachsende Schlange veralteter Bilder im Speicher.
const TILE_BACKLOG: usize = 2;
/// Größte Bildschirmkante, die RDP/VNC annehmen (Schutz vor Riesen-Puffern).
pub const MAX_FB_DIM: u16 = 8192;

/// Ausgangskanal zum Browser (über den WebSocket-Sender-Task), begrenzt.
#[derive(Clone)]
pub struct DesktopOut(mpsc::Sender<Vec<u8>>);
pub type DesktopInRx = mpsc::UnboundedReceiver<DesktopIn>;

impl DesktopOut {
    /// Neuer Kanal samt Empfänger für den WebSocket-Sender-Task.
    pub fn channel() -> (Self, mpsc::Receiver<Vec<u8>>) {
        let (tx, rx) = mpsc::channel(OUT_QUEUE);
        (DesktopOut(tx), rx)
    }
    /// Stellt eine Nachricht ein; bei voller Schlange wird sie verworfen
    /// (Kacheln kommen wegen `tile_room` gar nicht erst so weit).
    pub fn send(&self, data: Vec<u8>) {
        let _ = self.0.try_send(data);
    }
    /// Schwacher Verweis: hält den Kanal nicht offen. Endet das Protokoll-Backend,
    /// schließt der Kanal und damit der WebSocket (der Browser bietet dann „Erneut verbinden“ an).
    pub fn downgrade(&self) -> mpsc::WeakSender<Vec<u8>> {
        self.0.downgrade()
    }
    /// Aus einem schwachen Verweis wieder einen Sender machen, solange der Kanal lebt.
    pub fn upgrade(weak: &mpsc::WeakSender<Vec<u8>>) -> Option<Self> {
        weak.upgrade().map(DesktopOut)
    }
    /// true = der Browser kommt mit, eine weitere Kachel lohnt sich.
    pub fn tile_room(&self) -> bool {
        self.0.max_capacity() - self.0.capacity() <= TILE_BACKLOG
    }
}

pub fn send_json(out: &DesktopOut, v: &serde_json::Value) {
    out.send(v.to_string().into_bytes());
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
    out.send(frame);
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

/// Prüft eine vom Server gemeldete Bildschirmgröße (vor dem Anlegen des Puffers).
pub fn check_fb_size(proto: &str, w: u16, h: u16) -> Result<()> {
    if w == 0 || h == 0 || w > MAX_FB_DIM || h > MAX_FB_DIM {
        anyhow::bail!(
            "{proto}-Server meldet ungültige Auflösung {w}x{h} (max. {MAX_FB_DIM}x{MAX_FB_DIM})"
        );
    }
    Ok(())
}

/// Windows-Tastaturlayout (LCID) zur Sprache der Oberfläche. RDP überträgt
/// Tastenpositionen; der Server braucht das Layout, um daraus Zeichen zu machen.
/// Unbekannt oder nicht angegeben: Deutsch (bisheriges Verhalten).
pub fn keyboard_layout(lang: Option<&str>) -> u32 {
    let lang = lang.unwrap_or("").trim().to_ascii_lowercase();
    match lang.split(['-', '_']).next().unwrap_or("") {
        "en" => match lang.as_str() {
            "en-gb" | "en_gb" => 0x0809,
            _ => 0x0409,
        },
        "fr" => 0x040C,
        "it" => 0x0410,
        "pl" => 0x0415,
        "es" => 0x040A,
        "cs" => 0x0405,
        "da" => 0x0406,
        "sv" => 0x041D,
        "fi" => 0x040B,
        "nl" => 0x0413,
        _ => 0x0407,
    }
}

/// Kopiert einen Bildbereich (mit Zeilen-Stride in Bytes) zusammenhängend heraus.
pub fn pack_rect(rgba: &[u8], stride: usize, w: u16, h: u16) -> Result<Vec<u8>> {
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
    Ok(packed)
}

/// Kodiert einen zusammenhängenden RGBA-Bereich als JPEG.
pub fn encode_jpeg_packed(packed: &[u8], w: u16, h: u16, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality)
        .encode(packed, w, h, jpeg_encoder::ColorType::Rgba)
        .context("JPEG-Kodierung fehlgeschlagen")?;
    Ok(out)
}

/// Kodiert einen RGBA-Bereich (mit Zeilen-Stride in Bytes) als JPEG.
pub fn encode_jpeg_strided(
    rgba: &[u8],
    stride: usize,
    w: u16,
    h: u16,
    quality: u8,
) -> Result<Vec<u8>> {
    let packed = pack_rect(rgba, stride, w, h)?;
    encode_jpeg_packed(&packed, w, h, quality)
}

#[cfg(test)]
mod queue_tests {
    use super::*;

    #[test]
    fn tiles_pause_when_browser_is_slow() {
        let (out, mut rx) = DesktopOut::channel();
        assert!(out.tile_room());
        // Niemand liest: nach wenigen Nachrichten keine weiteren Kacheln
        for _ in 0..=TILE_BACKLOG {
            send_tile(&out, 0, 0, 1, 1, &[1, 2, 3]);
        }
        assert!(!out.tile_room());
        // Statusmeldungen passen weiterhin hinein, die Schlange bleibt begrenzt
        for _ in 0..(OUT_QUEUE * 2) {
            send_status(&out, "info", "x");
        }
        let mut n = 0;
        while rx.try_recv().is_ok() {
            n += 1;
        }
        assert_eq!(n, OUT_QUEUE);
        // Browser hat aufgeholt: Kacheln fließen wieder
        assert!(out.tile_room());
    }

    #[test]
    fn framebuffer_size_limits() {
        assert!(check_fb_size("RDP", 1920, 1080).is_ok());
        assert!(check_fb_size("RDP", MAX_FB_DIM, MAX_FB_DIM).is_ok());
        assert!(check_fb_size("RDP", 0, 1080).is_err());
        assert!(check_fb_size("RDP", u16::MAX, u16::MAX).is_err());
        let msg = check_fb_size("RDP", 9000, 100).unwrap_err().to_string();
        assert!(msg.contains("RDP") && msg.contains("9000x100"), "{msg}");
    }

    #[test]
    fn keyboard_layout_follows_language() {
        assert_eq!(keyboard_layout(Some("de-DE")), 0x0407);
        assert_eq!(keyboard_layout(Some("en-US")), 0x0409);
        assert_eq!(keyboard_layout(Some("en-GB")), 0x0809);
        assert_eq!(keyboard_layout(Some("fr")), 0x040C);
        assert_eq!(keyboard_layout(Some("NL_nl")), 0x0413);
        // Unbekannt oder ohne Angabe: Deutsch wie bisher
        assert_eq!(keyboard_layout(Some("ja-JP")), 0x0407);
        assert_eq!(keyboard_layout(None), 0x0407);
    }

    #[test]
    fn pack_rect_respects_stride() {
        // 3×2 Pixel in einem Bild mit 5 Pixeln Zeilenbreite
        let stride = 5 * 4;
        let img: Vec<u8> = (0..(stride * 2) as u32).map(|i| i as u8).collect();
        let p = pack_rect(&img, stride, 3, 2).unwrap();
        assert_eq!(p.len(), 3 * 2 * 4);
        assert_eq!(&p[..12], &img[..12]);
        assert_eq!(&p[12..], &img[stride..stride + 12]);
        assert!(pack_rect(&img, stride, 3, 3).is_err());
    }
}
