//! SNMP v1/v2c/v3 – eigener, schlanker Client + Trap-Parser (RFC 1157, 3416, 3412, 3414,
//! 3826, 7860). Unterstützt GET/GETNEXT (Walk), USM mit Authentifizierung
//! (HMAC-MD5-96, HMAC-SHA-96, HMAC-SHA-224/256/384/512) und Verschlüsselung
//! (DES-CBC, AES-128-CFB) sowie das Dekodieren empfangener Traps/Informs.
//!
//! Sicherheit: Community-Strings und v3-Passwörter werden nie geloggt; sie existieren nur
//! im RAM während einer Abfrage (Persistenz verschlüsselt in `devices.rs`).

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use anyhow::{anyhow, bail, Result};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Digest;

// ---------------------------------------------------------------------------
// Bekannte OIDs (SNMPv2-MIB / IF-MIB)
// ---------------------------------------------------------------------------
pub const OID_SYS_DESCR: &str = "1.3.6.1.2.1.1.1.0";
pub const OID_SYS_OBJECT_ID: &str = "1.3.6.1.2.1.1.2.0";
pub const OID_SYS_UPTIME: &str = "1.3.6.1.2.1.1.3.0";
pub const OID_SYS_CONTACT: &str = "1.3.6.1.2.1.1.4.0";
pub const OID_SYS_NAME: &str = "1.3.6.1.2.1.1.5.0";
pub const OID_SYS_LOCATION: &str = "1.3.6.1.2.1.1.6.0";
pub const OID_IF_OPER_STATUS: &str = "1.3.6.1.2.1.2.2.1.8";
pub const OID_SNMP_TRAP_OID: &str = "1.3.6.1.6.3.1.1.4.1.0";
const OID_USM_UNKNOWN_ENGINE: &str = "1.3.6.1.6.3.15.1.1.4.0";
const OID_USM_NOT_IN_TIME: &str = "1.3.6.1.6.3.15.1.1.2.0";

const PDU_GET: u8 = 0xA0;
const PDU_GETNEXT: u8 = 0xA1;
const PDU_RESPONSE: u8 = 0xA2;
const PDU_GETBULK: u8 = 0xA5;
const PDU_TRAP_V1: u8 = 0xA4;
const PDU_INFORM: u8 = 0xA6;
const PDU_TRAP_V2: u8 = 0xA7;
const PDU_REPORT: u8 = 0xA8;

const MAX_MSG: usize = 65507;

// ---------------------------------------------------------------------------
// Werte
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Value {
    Int(i64),
    Str(String),
    Hex(String),
    Null,
    Oid(String),
    Ip(String),
    Counter32(u32),
    Gauge32(u32),
    TimeTicks(u32),
    Opaque(String),
    Counter64(u64),
    NoSuchObject,
    NoSuchInstance,
    EndOfMibView,
}

impl Value {
    /// Kurze Textdarstellung (UI, Trap-Liste).
    pub fn to_text(&self) -> String {
        match self {
            Value::Int(i) => i.to_string(),
            Value::Str(s) => s.clone(),
            Value::Hex(h) | Value::Opaque(h) => h.clone(),
            Value::Null => "null".into(),
            Value::Oid(o) => o.clone(),
            Value::Ip(i) => i.clone(),
            Value::Counter32(v) | Value::Gauge32(v) => v.to_string(),
            Value::TimeTicks(t) => format_ticks(*t),
            Value::Counter64(v) => v.to_string(),
            Value::NoSuchObject => "noSuchObject".into(),
            Value::NoSuchInstance => "noSuchInstance".into(),
            Value::EndOfMibView => "endOfMibView".into(),
        }
    }
    /// Zahlenwert (Integer, Zähler, Gauge, TimeTicks, numerischer Text)
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Counter32(v) | Value::Gauge32(v) | Value::TimeTicks(v) => Some(*v as f64),
            Value::Counter64(v) => Some(*v as f64),
            Value::Str(s) => {
                // z. B. "45 C", "3200 RPM", "12.5" → erste Zahl
                let t: String = s
                    .trim()
                    .chars()
                    .skip_while(|c| !(c.is_ascii_digit() || *c == '-'))
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                    .collect();
                t.parse().ok()
            }
            _ => None,
        }
    }
    pub fn is_exception(&self) -> bool {
        matches!(
            self,
            Value::NoSuchObject | Value::NoSuchInstance | Value::EndOfMibView
        )
    }
}

/// TimeTicks (1/100 s) → "3d 04:05:06".
pub fn format_ticks(t: u32) -> String {
    let s = t / 100;
    let (d, h, m, sec) = (s / 86400, (s / 3600) % 24, (s / 60) % 60, s % 60);
    if d > 0 {
        format!("{d}d {h:02}:{m:02}:{sec:02}")
    } else {
        format!("{h:02}:{m:02}:{sec:02}")
    }
}

pub type VarBind = (String, Value);

// ---------------------------------------------------------------------------
// Zugangsdaten
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AuthProto {
    #[default]
    None,
    Md5,
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
}

impl AuthProto {
    fn mac_len(self) -> usize {
        match self {
            AuthProto::None => 0,
            AuthProto::Md5 | AuthProto::Sha1 => 12,
            AuthProto::Sha224 => 16,
            AuthProto::Sha256 => 24,
            AuthProto::Sha384 => 32,
            AuthProto::Sha512 => 48,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PrivProto {
    #[default]
    None,
    Des,
    Aes,
}

#[derive(Clone, Default)]
pub struct V3Creds {
    pub user: String,
    pub auth: AuthProto,
    pub auth_pass: String,
    pub privp: PrivProto,
    pub priv_pass: String,
    pub context: String,
}

impl std::fmt::Debug for V3Creds {
    // Passwörter niemals in Debug-Ausgaben/Logs
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("V3Creds")
            .field("user", &self.user)
            .field("auth", &self.auth)
            .field("privp", &self.privp)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub enum Credentials {
    V1(String),
    V2c(String),
    V3(V3Creds),
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Credentials::V1(_) => write!(f, "V1(***)"),
            Credentials::V2c(_) => write!(f, "V2c(***)"),
            Credentials::V3(c) => write!(f, "V3({c:?})"),
        }
    }
}

impl Credentials {
    /// Plausibilitätsprüfung (RFC 3414: Passwörter mind. 8 Zeichen, Priv nur mit Auth).
    pub fn validate(&self) -> Result<()> {
        match self {
            Credentials::V1(c) | Credentials::V2c(c) => {
                if c.is_empty() || c.len() > 64 {
                    bail!("Community muss 1–64 Zeichen lang sein");
                }
            }
            Credentials::V3(c) => {
                if c.user.is_empty() || c.user.len() > 32 {
                    bail!("SNMPv3-Benutzername muss 1–32 Zeichen lang sein");
                }
                if c.auth != AuthProto::None && (c.auth_pass.len() < 8 || c.auth_pass.len() > 128) {
                    bail!("SNMPv3-Auth-Passwort muss 8–128 Zeichen lang sein");
                }
                if c.privp != PrivProto::None {
                    if c.auth == AuthProto::None {
                        bail!("SNMPv3-Verschlüsselung erfordert Authentifizierung");
                    }
                    if c.priv_pass.len() < 8 || c.priv_pass.len() > 128 {
                        bail!("SNMPv3-Priv-Passwort muss 8–128 Zeichen lang sein");
                    }
                }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// BER
// ---------------------------------------------------------------------------

fn enc_len(out: &mut Vec<u8>, len: usize) {
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes = len.to_be_bytes();
        let first = bytes
            .iter()
            .position(|b| *b != 0)
            .unwrap_or(bytes.len() - 1);
        out.push(0x80 | (bytes.len() - first) as u8);
        out.extend_from_slice(&bytes[first..]);
    }
}

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len() + 4);
    out.push(tag);
    enc_len(&mut out, content.len());
    out.extend_from_slice(content);
    out
}

fn enc_int(v: i64) -> Vec<u8> {
    let bytes = v.to_be_bytes();
    let mut start = 0;
    while start < 7 {
        let (b, next) = (bytes[start], bytes[start + 1]);
        if (b == 0 && next & 0x80 == 0) || (b == 0xFF && next & 0x80 != 0) {
            start += 1;
        } else {
            break;
        }
    }
    tlv(0x02, &bytes[start..])
}

fn enc_uint(tag: u8, v: u64) -> Vec<u8> {
    let bytes = v.to_be_bytes();
    let mut start = bytes.iter().position(|b| *b != 0).unwrap_or(7);
    let mut content = Vec::new();
    if bytes[start] & 0x80 != 0 {
        content.push(0);
    }
    if start > 7 {
        start = 7;
    }
    content.extend_from_slice(&bytes[start..]);
    tlv(tag, &content)
}

fn enc_str(s: &[u8]) -> Vec<u8> {
    tlv(0x04, s)
}

fn enc_oid(oid: &str) -> Result<Vec<u8>> {
    let parts: Vec<u64> = oid
        .trim_start_matches('.')
        .split('.')
        .map(|p| {
            p.parse::<u64>()
                .map_err(|_| anyhow!("Ungültige OID: {oid}"))
        })
        .collect::<Result<_>>()?;
    if parts.len() < 2 || parts[0] > 2 || (parts[0] < 2 && parts[1] >= 40) || parts.len() > 128 {
        bail!("Ungültige OID: {oid}");
    }
    let mut content = Vec::new();
    let mut push = |mut v: u64| {
        let mut tmp = vec![(v & 0x7F) as u8];
        v >>= 7;
        while v > 0 {
            tmp.push(0x80 | (v & 0x7F) as u8);
            v >>= 7;
        }
        tmp.reverse();
        content.extend_from_slice(&tmp);
    };
    push(parts[0] * 40 + parts[1]);
    for p in &parts[2..] {
        push(*p);
    }
    Ok(tlv(0x06, &content))
}

fn seq(tag: u8, parts: &[Vec<u8>]) -> Vec<u8> {
    let content: Vec<u8> = parts.concat();
    tlv(tag, &content)
}

/// Einfacher BER-Leser über einen Byte-Slice.
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn is_empty(&self) -> bool {
        self.pos >= self.buf.len()
    }
    /// Liest ein TLV; liefert (Tag, Inhalt, Start-Offset des Inhalts).
    fn tlv(&mut self) -> Result<(u8, &'a [u8], usize)> {
        let b = self.buf;
        if self.pos + 2 > b.len() {
            bail!("BER: unerwartetes Ende");
        }
        let tag = b[self.pos];
        let mut i = self.pos + 1;
        let first = b[i];
        i += 1;
        let len = if first & 0x80 == 0 {
            first as usize
        } else {
            let n = (first & 0x7F) as usize;
            if n == 0 || n > 4 || i + n > b.len() {
                bail!("BER: ungültige Länge");
            }
            let mut l = 0usize;
            for k in 0..n {
                l = (l << 8) | b[i + k] as usize;
            }
            i += n;
            l
        };
        if i + len > b.len() {
            bail!("BER: Länge überschreitet Paket");
        }
        self.pos = i + len;
        Ok((tag, &b[i..i + len], i))
    }
    fn expect(&mut self, tag: u8) -> Result<&'a [u8]> {
        let (t, c, _) = self.tlv()?;
        if t != tag {
            bail!("BER: Tag 0x{tag:02x} erwartet, 0x{t:02x} gefunden");
        }
        Ok(c)
    }
    fn int(&mut self) -> Result<i64> {
        dec_int(self.expect(0x02)?)
    }
    fn octets(&mut self) -> Result<&'a [u8]> {
        self.expect(0x04)
    }
}

fn dec_int(c: &[u8]) -> Result<i64> {
    if c.is_empty() || c.len() > 8 {
        bail!("BER: ungültige Ganzzahl");
    }
    let mut v: i64 = if c[0] & 0x80 != 0 { -1 } else { 0 };
    for b in c {
        v = (v << 8) | *b as i64;
    }
    Ok(v)
}

fn dec_uint(c: &[u8]) -> Result<u64> {
    if c.is_empty() || c.len() > 9 {
        bail!("BER: ungültige Ganzzahl");
    }
    let mut v: u64 = 0;
    for b in c {
        v = (v << 8) | *b as u64;
    }
    Ok(v)
}

fn dec_oid(c: &[u8]) -> Result<String> {
    if c.is_empty() {
        bail!("BER: leere OID");
    }
    let mut parts: Vec<u64> = Vec::new();
    let mut v: u64 = 0;
    for (i, b) in c.iter().enumerate() {
        v = (v << 7) | (*b & 0x7F) as u64;
        if b & 0x80 == 0 {
            if parts.is_empty() {
                let (a, bb) = if v < 40 {
                    (0, v)
                } else if v < 80 {
                    (1, v - 40)
                } else {
                    (2, v - 80)
                };
                parts.push(a);
                parts.push(bb);
            } else {
                parts.push(v);
            }
            v = 0;
        } else if i == c.len() - 1 || v > (u64::MAX >> 7) {
            bail!("BER: ungültige OID");
        }
    }
    Ok(parts
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join("."))
}

fn dec_value(tag: u8, c: &[u8]) -> Result<Value> {
    Ok(match tag {
        0x02 => Value::Int(dec_int(c)?),
        0x04 => {
            // Druckbarer Text → Str, sonst Hex (z. B. MAC-Adressen)
            match std::str::from_utf8(c) {
                Ok(s)
                    if s.chars()
                        .all(|ch| !ch.is_control() || ch == '\n' || ch == '\r' || ch == '\t') =>
                {
                    Value::Str(s.trim_end_matches('\0').chars().take(1024).collect())
                }
                _ => Value::Hex(hex(c, ":")),
            }
        }
        0x05 => Value::Null,
        0x06 => Value::Oid(dec_oid(c)?),
        0x40 if c.len() == 4 => Value::Ip(format!("{}.{}.{}.{}", c[0], c[1], c[2], c[3])),
        0x41 => Value::Counter32(dec_uint(c)? as u32),
        0x42 => Value::Gauge32(dec_uint(c)? as u32),
        0x43 => Value::TimeTicks(dec_uint(c)? as u32),
        0x44 => Value::Opaque(hex(c, "")),
        0x46 => Value::Counter64(dec_uint(c)?),
        0x80 => Value::NoSuchObject,
        0x81 => Value::NoSuchInstance,
        0x82 => Value::EndOfMibView,
        _ => Value::Hex(hex(c, ":")),
    })
}

pub fn hex(b: &[u8], sep: &str) -> String {
    b.iter()
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(sep)
}

// ---------------------------------------------------------------------------
// PDU
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Pdu {
    pub typ: u8,
    pub request_id: i32,
    pub error_status: i64,
    pub error_index: i64,
    pub varbinds: Vec<VarBind>,
    // nur Trap v1
    pub enterprise: Option<String>,
    pub agent_addr: Option<String>,
    pub generic_trap: Option<i64>,
    pub specific_trap: Option<i64>,
    pub timestamp: Option<u32>,
}

fn enc_pdu(typ: u8, request_id: i32, oids: &[String]) -> Result<Vec<u8>> {
    enc_pdu_ext(typ, request_id, oids, 0)
}

/// PDU mit Varbinds ohne Werte; bei GETBULK steht `max_rep` im Feld error-index
/// (non-repeaters = 0), sonst sind beide Felder 0.
fn enc_pdu_ext(typ: u8, request_id: i32, oids: &[String], max_rep: u32) -> Result<Vec<u8>> {
    let mut vbs = Vec::new();
    for o in oids {
        vbs.push(seq(0x30, &[enc_oid(o)?, tlv(0x05, &[])]));
    }
    let b = if typ == PDU_GETBULK {
        max_rep as i64
    } else {
        0
    };
    Ok(seq(
        typ,
        &[
            enc_int(request_id as i64),
            enc_int(0),
            enc_int(b),
            seq(0x30, &vbs),
        ],
    ))
}

fn enc_response_pdu(request_id: i32, varbinds: &[VarBind]) -> Result<Vec<u8>> {
    let mut vbs = Vec::new();
    for (o, v) in varbinds {
        let val = match v {
            Value::Int(i) => enc_int(*i),
            Value::Str(s) => enc_str(s.as_bytes()),
            Value::Oid(o) => enc_oid(o)?,
            Value::TimeTicks(t) => enc_uint(0x43, *t as u64),
            Value::Counter32(c) => enc_uint(0x41, *c as u64),
            Value::Gauge32(g) => enc_uint(0x42, *g as u64),
            Value::Counter64(c) => enc_uint(0x46, *c),
            _ => tlv(0x05, &[]),
        };
        vbs.push(seq(0x30, &[enc_oid(o)?, val]));
    }
    Ok(seq(
        PDU_RESPONSE,
        &[
            enc_int(request_id as i64),
            enc_int(0),
            enc_int(0),
            seq(0x30, &vbs),
        ],
    ))
}

fn dec_varbinds(c: &[u8]) -> Result<Vec<VarBind>> {
    let mut r = Reader::new(c);
    let mut out = Vec::new();
    while !r.is_empty() {
        let vb = r.expect(0x30)?;
        let mut vr = Reader::new(vb);
        let oid = dec_oid(vr.expect(0x06)?)?;
        let (t, vc, _) = vr.tlv()?;
        out.push((oid, dec_value(t, vc)?));
        if out.len() > 512 {
            bail!("Zu viele Varbinds");
        }
    }
    Ok(out)
}

fn dec_pdu(tag: u8, c: &[u8]) -> Result<Pdu> {
    let mut r = Reader::new(c);
    if tag == PDU_TRAP_V1 {
        let enterprise = dec_oid(r.expect(0x06)?)?;
        let (_, addr, _) = r.tlv()?;
        let agent = if addr.len() == 4 {
            format!("{}.{}.{}.{}", addr[0], addr[1], addr[2], addr[3])
        } else {
            String::new()
        };
        let generic = r.int()?;
        let specific = r.int()?;
        let ts = dec_uint(r.expect(0x43)?)? as u32;
        let varbinds = dec_varbinds(r.expect(0x30)?)?;
        return Ok(Pdu {
            typ: tag,
            enterprise: Some(enterprise),
            agent_addr: Some(agent),
            generic_trap: Some(generic),
            specific_trap: Some(specific),
            timestamp: Some(ts),
            varbinds,
            ..Default::default()
        });
    }
    let request_id = r.int()? as i32;
    let error_status = r.int()?;
    let error_index = r.int()?;
    let varbinds = dec_varbinds(r.expect(0x30)?)?;
    Ok(Pdu {
        typ: tag,
        request_id,
        error_status,
        error_index,
        varbinds,
        ..Default::default()
    })
}

// ---------------------------------------------------------------------------
// USM-Kryptografie
// ---------------------------------------------------------------------------

fn p2k<D: Digest>(pass: &[u8], engine: &[u8]) -> Vec<u8> {
    // RFC 3414 A.2.1: 1 MB aus wiederholtem Passwort hashen, dann lokalisieren
    let mut h = D::new();
    let mut buf = [0u8; 64];
    let mut idx = 0usize;
    for _ in 0..(1_048_576 / 64) {
        for b in buf.iter_mut() {
            *b = pass[idx % pass.len()];
            idx += 1;
        }
        h.update(buf);
    }
    let ku = h.finalize().to_vec();
    let mut h2 = D::new();
    h2.update(&ku);
    h2.update(engine);
    h2.update(&ku);
    h2.finalize().to_vec()
}

/// Bereits berechnete lokalisierte Schlüssel. Die Ableitung hasht 1 MB je Passwort;
/// ohne Zwischenspeicher passiert das bei jeder v3-Abfrage und jedem v3-Trap zweimal.
/// Schlüssel des Speichers: Verfahren, SHA-256 des Passworts (kein Klartext), Engine-ID.
type KeyCacheMap = std::collections::HashMap<(u8, [u8; 32], Vec<u8>), Vec<u8>>;
static KEY_CACHE: std::sync::Mutex<Option<KeyCacheMap>> = std::sync::Mutex::new(None);
const KEY_CACHE_MAX: usize = 4096;

/// Passwort → lokalisierter Schlüssel (RFC 3414 / RFC 7860).
pub fn localize_key(proto: AuthProto, pass: &str, engine: &[u8]) -> Vec<u8> {
    let p = pass.as_bytes();
    if p.is_empty() || proto == AuthProto::None {
        return Vec::new();
    }
    let ck = (
        proto as u8,
        <[u8; 32]>::from(sha2::Sha256::digest(p)),
        engine.to_vec(),
    );
    if let Some(k) = KEY_CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|m| m.get(&ck))
    {
        return k.clone();
    }
    let k = localize_key_uncached(proto, p, engine);
    let mut g = KEY_CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let m = g.get_or_insert_with(Default::default);
    if m.len() >= KEY_CACHE_MAX {
        m.clear();
    }
    m.insert(ck, k.clone());
    k
}

fn localize_key_uncached(proto: AuthProto, p: &[u8], engine: &[u8]) -> Vec<u8> {
    match proto {
        AuthProto::None => Vec::new(),
        AuthProto::Md5 => p2k::<md5::Md5>(p, engine),
        AuthProto::Sha1 => p2k::<sha1::Sha1>(p, engine),
        AuthProto::Sha224 => p2k::<sha2::Sha224>(p, engine),
        AuthProto::Sha256 => p2k::<sha2::Sha256>(p, engine),
        AuthProto::Sha384 => p2k::<sha2::Sha384>(p, engine),
        AuthProto::Sha512 => p2k::<sha2::Sha512>(p, engine),
    }
}

fn hmac_trunc(proto: AuthProto, key: &[u8], data: &[u8]) -> Vec<u8> {
    macro_rules! mac {
        ($d:ty) => {{
            let mut m = <Hmac<$d> as hmac::digest::KeyInit>::new_from_slice(key).expect("HMAC");
            m.update(data);
            m.finalize().into_bytes().to_vec()
        }};
    }
    let full = match proto {
        AuthProto::None => return Vec::new(),
        AuthProto::Md5 => mac!(md5::Md5),
        AuthProto::Sha1 => mac!(sha1::Sha1),
        AuthProto::Sha224 => mac!(sha2::Sha224),
        AuthProto::Sha256 => mac!(sha2::Sha256),
        AuthProto::Sha384 => mac!(sha2::Sha384),
        AuthProto::Sha512 => mac!(sha2::Sha512),
    };
    full[..proto.mac_len()].to_vec()
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

static SALT: AtomicU64 = AtomicU64::new(0);
static REQ_ID: AtomicU32 = AtomicU32::new(0);

fn next_salt() -> u64 {
    if SALT.load(Ordering::Relaxed) == 0 {
        let mut b = [0u8; 8];
        use ssh_key::rand_core::RngCore;
        ssh_key::rand_core::OsRng.fill_bytes(&mut b);
        let _ = SALT.compare_exchange(
            0,
            u64::from_be_bytes(b) | 1,
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }
    SALT.fetch_add(1, Ordering::Relaxed)
}

fn next_req_id() -> i32 {
    if REQ_ID.load(Ordering::Relaxed) == 0 {
        let mut b = [0u8; 4];
        use ssh_key::rand_core::RngCore;
        ssh_key::rand_core::OsRng.fill_bytes(&mut b);
        let _ = REQ_ID.compare_exchange(
            0,
            (u32::from_be_bytes(b) & 0x3FFF_FFFF) | 1,
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }
    (REQ_ID.fetch_add(1, Ordering::Relaxed) & 0x7FFF_FFFF) as i32
}

/// Verschlüsselt eine ScopedPDU. Liefert (Ciphertext, privParams).
fn encrypt(
    p: PrivProto,
    key: &[u8],
    boots: u32,
    time: u32,
    plain: &[u8],
) -> Result<(Vec<u8>, Vec<u8>)> {
    let salt = next_salt().to_be_bytes();
    match p {
        PrivProto::None => Ok((plain.to_vec(), Vec::new())),
        PrivProto::Des => {
            if key.len() < 16 {
                bail!("DES-Schlüssel zu kurz");
            }
            // RFC 3414 8.1.1.1: salt = boots ‖ Zähler, IV = preIV XOR salt
            let mut s = [0u8; 8];
            s[..4].copy_from_slice(&boots.to_be_bytes());
            s[4..].copy_from_slice(&salt[4..]);
            let mut iv = [0u8; 8];
            for i in 0..8 {
                iv[i] = key[8 + i] ^ s[i];
            }
            let cipher = des::Des::new(&des::cipher::Key::<des::Des>::from_fn(|i| key[i]));
            let mut data = plain.to_vec();
            while !data.len().is_multiple_of(8) {
                data.push(0);
            }
            let mut prev = iv;
            for chunk in data.chunks_mut(8) {
                let mut blk = des::cipher::Block::<des::Des>::from_fn(|i| chunk[i] ^ prev[i]);
                cipher.encrypt_block(&mut blk);
                chunk.copy_from_slice(&blk);
                prev.copy_from_slice(chunk);
            }
            Ok((data, s.to_vec()))
        }
        PrivProto::Aes => {
            if key.len() < 16 {
                bail!("AES-Schlüssel zu kurz");
            }
            let mut iv = [0u8; 16];
            iv[..4].copy_from_slice(&boots.to_be_bytes());
            iv[4..8].copy_from_slice(&time.to_be_bytes());
            iv[8..].copy_from_slice(&salt);
            Ok((aes_cfb(key, &iv, plain, true), salt.to_vec()))
        }
    }
}

fn decrypt(
    p: PrivProto,
    key: &[u8],
    boots: u32,
    time: u32,
    params: &[u8],
    ct: &[u8],
) -> Result<Vec<u8>> {
    if params.len() != 8 {
        bail!("Ungültige privParameters");
    }
    match p {
        PrivProto::None => Ok(ct.to_vec()),
        PrivProto::Des => {
            if key.len() < 16 || !ct.len().is_multiple_of(8) {
                bail!("Ungültiger DES-Ciphertext");
            }
            let mut iv = [0u8; 8];
            for i in 0..8 {
                iv[i] = key[8 + i] ^ params[i];
            }
            let cipher = des::Des::new(&des::cipher::Key::<des::Des>::from_fn(|i| key[i]));
            let mut out = Vec::with_capacity(ct.len());
            let mut prev = iv;
            for chunk in ct.chunks(8) {
                let mut blk = des::cipher::Block::<des::Des>::from_fn(|i| chunk[i]);
                cipher.decrypt_block(&mut blk);
                for i in 0..8 {
                    out.push(blk[i] ^ prev[i]);
                }
                prev.copy_from_slice(chunk);
            }
            Ok(out)
        }
        PrivProto::Aes => {
            if key.len() < 16 {
                bail!("AES-Schlüssel zu kurz");
            }
            let mut iv = [0u8; 16];
            iv[..4].copy_from_slice(&boots.to_be_bytes());
            iv[4..8].copy_from_slice(&time.to_be_bytes());
            iv[8..].copy_from_slice(params);
            Ok(aes_cfb(key, &iv, ct, false))
        }
    }
}

/// AES-128 im CFB-128-Modus (RFC 3826).
fn aes_cfb(key: &[u8], iv: &[u8; 16], data: &[u8], enc: bool) -> Vec<u8> {
    let cipher = aes::Aes128::new(&aes::cipher::Key::<aes::Aes128>::from_fn(|i| key[i]));
    let mut reg = *iv;
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(16) {
        let mut ks = aes::cipher::Block::<aes::Aes128>::from_fn(|i| reg[i]);
        cipher.encrypt_block(&mut ks);
        let mut c = [0u8; 16];
        for (i, b) in chunk.iter().enumerate() {
            let o = b ^ ks[i];
            out.push(o);
            c[i] = if enc { o } else { *b };
        }
        reg = c;
    }
    out
}

// ---------------------------------------------------------------------------
// Nachrichten
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Engine {
    id: Vec<u8>,
    boots: u32,
    time: u32,
}

struct V3Header {
    msg_id: i64,
    flags: u8,
    engine: Engine,
    user: Vec<u8>,
    auth_params: Vec<u8>,
    priv_params: Vec<u8>,
    /// Offset der authParameters im Gesamtpaket (zum Nullen bei der Prüfung)
    auth_offset: usize,
    data_tag: u8,
    data: Vec<u8>,
}

fn build_v3(
    creds: &V3Creds,
    engine: &Engine,
    msg_id: i32,
    pdu: &[u8],
    flags_extra: u8,
    keys: Option<(&[u8], &[u8])>,
) -> Result<Vec<u8>> {
    let auth = creds.auth != AuthProto::None && keys.is_some();
    let privp = auth && creds.privp != PrivProto::None;
    let flags = (if auth { 1 } else { 0 }) | (if privp { 2 } else { 0 }) | flags_extra;
    let scoped = seq(
        0x30,
        &[
            enc_str(&engine.id),
            enc_str(creds.context.as_bytes()),
            pdu.to_vec(),
        ],
    );
    let (data, priv_params) = if privp {
        let (_, pk) = keys.unwrap();
        let (ct, pp) = encrypt(creds.privp, pk, engine.boots, engine.time, &scoped)?;
        (enc_str(&ct), pp)
    } else {
        (scoped, Vec::new())
    };
    let mac_len = if auth { creds.auth.mac_len() } else { 0 };
    let user = if keys.is_some() || flags_extra != 0 {
        creds.user.as_bytes()
    } else {
        b""
    };
    let sec = seq(
        0x30,
        &[
            enc_str(&engine.id),
            enc_int(engine.boots as i64),
            enc_int(engine.time as i64),
            enc_str(user),
            enc_str(&vec![0u8; mac_len]),
            enc_str(&priv_params),
        ],
    );
    let global = seq(
        0x30,
        &[
            enc_int(msg_id as i64),
            enc_int(MAX_MSG as i64),
            enc_str(&[flags]),
            enc_int(3),
        ],
    );
    let mut msg = seq(0x30, &[enc_int(3), global, enc_str(&sec), data]);
    if auth {
        let (ak, _) = keys.unwrap();
        let mac = hmac_trunc(creds.auth, ak, &msg);
        // Platzhalter (mac_len Nullbytes) im fertigen Paket ersetzen
        let pos = find_auth_placeholder(&msg, &sec, mac_len)
            .ok_or_else(|| anyhow!("authParams nicht gefunden"))?;
        msg[pos..pos + mac_len].copy_from_slice(&mac);
    }
    Ok(msg)
}

fn find_auth_placeholder(msg: &[u8], _sec: &[u8], mac_len: usize) -> Option<usize> {
    // Zuverlässig: Nachricht neu parsen und Offset der authParameters ermitteln
    let h = parse_v3_header(msg).ok()?;
    if h.auth_params.len() == mac_len {
        Some(h.auth_offset)
    } else {
        None
    }
}

fn parse_v3_header(buf: &[u8]) -> Result<V3Header> {
    let mut top = Reader::new(buf);
    let (t, body, body_off) = top.tlv()?;
    if t != 0x30 {
        bail!("Kein SNMP-Paket");
    }
    let mut r = Reader::new(body);
    if r.int()? != 3 {
        bail!("Keine SNMPv3-Nachricht");
    }
    let g = r.expect(0x30)?;
    let mut gr = Reader::new(g);
    let msg_id = gr.int()?;
    let _max = gr.int()?;
    let flags = *gr.octets()?.first().unwrap_or(&0);
    let model = gr.int()?;
    if model != 3 {
        bail!("Nur USM (Security Model 3) unterstützt");
    }
    let (st, sec, sec_off) = r.tlv()?;
    if st != 0x04 {
        bail!("Ungültige Security-Parameter");
    }
    let mut sr = Reader::new(sec);
    let usm = sr.expect(0x30)?;
    // Offset von usm innerhalb sec bestimmen
    let usm_off = sec_off + (usm.as_ptr() as usize - sec.as_ptr() as usize);
    let mut ur = Reader::new(usm);
    let eid = ur.octets()?.to_vec();
    let boots = ur.int()? as u32;
    let time = ur.int()? as u32;
    let user = ur.octets()?.to_vec();
    let (at, ap, ap_off) = ur.tlv()?;
    if at != 0x04 {
        bail!("Ungültige authParameters");
    }
    let pp = ur.octets()?.to_vec();
    let (dt, dc, _) = r.tlv()?;
    Ok(V3Header {
        msg_id,
        flags,
        engine: Engine {
            id: eid,
            boots,
            time,
        },
        user,
        auth_params: ap.to_vec(),
        priv_params: pp,
        auth_offset: body_off + usm_off + ap_off,
        data_tag: dt,
        data: dc.to_vec(),
    })
}

/// ScopedPDU dekodieren (bei Bedarf vorher entschlüsseln).
fn v3_scoped_pdu(h: &V3Header, creds: Option<&V3Creds>, pk: &[u8]) -> Result<Pdu> {
    let plain;
    let scoped: &[u8] = if h.flags & 2 != 0 {
        let c = creds.ok_or_else(|| anyhow!("Verschlüsselte Nachricht ohne Zugangsdaten"))?;
        if h.data_tag != 0x04 {
            bail!("Verschlüsselte ScopedPDU erwartet");
        }
        plain = decrypt(
            c.privp,
            pk,
            h.engine.boots,
            h.engine.time,
            &h.priv_params,
            &h.data,
        )?;
        let mut r = Reader::new(&plain);
        let (t, c, _) = r.tlv()?;
        if t != 0x30 {
            bail!("Entschlüsselung fehlgeschlagen (falsches Priv-Passwort?)");
        }
        c
    } else {
        if h.data_tag != 0x30 {
            bail!("Ungültige ScopedPDU");
        }
        &h.data
    };
    let mut r = Reader::new(scoped);
    let _ctx_engine = r.octets()?;
    let _ctx_name = r.octets()?;
    let (pt, pc, _) = r.tlv()?;
    dec_pdu(pt, pc)
}

fn verify_auth(buf: &[u8], h: &V3Header, proto: AuthProto, ak: &[u8]) -> bool {
    if h.auth_params.len() != proto.mac_len() || proto == AuthProto::None {
        return false;
    }
    let mut copy = buf.to_vec();
    for b in &mut copy[h.auth_offset..h.auth_offset + h.auth_params.len()] {
        *b = 0;
    }
    ct_eq(&hmac_trunc(proto, ak, &copy), &h.auth_params)
}

/// v1/v2c-Nachricht dekodieren: (Version, Community, PDU).
fn parse_community_msg(buf: &[u8]) -> Result<(i64, Vec<u8>, Pdu)> {
    let mut top = Reader::new(buf);
    let body = top.expect(0x30)?;
    let mut r = Reader::new(body);
    let ver = r.int()?;
    if ver != 0 && ver != 1 {
        bail!("SNMP-Version {ver} nicht v1/v2c");
    }
    let community = r.octets()?.to_vec();
    let (pt, pc, _) = r.tlv()?;
    Ok((ver, community, dec_pdu(pt, pc)?))
}

fn peek_version(buf: &[u8]) -> Result<i64> {
    let mut top = Reader::new(buf);
    let body = top.expect(0x30)?;
    Reader::new(body).int()
}

// ---------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ClientOpts {
    pub timeout: Duration,
    pub retries: u32,
    pub iface: Option<String>,
}

impl Default for ClientOpts {
    fn default() -> Self {
        Self {
            timeout: Duration::from_millis(1500),
            retries: 1,
            iface: None,
        }
    }
}

fn udp_socket(target: &SocketAddr, iface: Option<&str>) -> Result<tokio::net::UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let domain = if target.is_ipv4() {
        Domain::IPV4
    } else {
        Domain::IPV6
    };
    let s = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;
    if let Some(dev) = iface {
        crate::netif::bind_socket(&s, dev, !target.is_ipv4(), false)
            .map_err(|e| anyhow!("Schnittstelle {dev} kann nicht gebunden werden: {e}"))?;
    }
    let any: SocketAddr = if target.is_ipv4() {
        "0.0.0.0:0".parse()?
    } else {
        "[::]:0".parse()?
    };
    s.bind(&any.into())?;
    s.set_nonblocking(true)?;
    let std_sock: std::net::UdpSocket = s.into();
    Ok(tokio::net::UdpSocket::from_std(std_sock)?)
}

/// Sendet und wartet auf eine Antwort, die `accept` akzeptiert (Wiederholungen bei Timeout).
async fn exchange(
    sock: &tokio::net::UdpSocket,
    target: SocketAddr,
    msg: &[u8],
    opts: &ClientOpts,
    accept: &(dyn Fn(&[u8]) -> bool + Sync),
) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; MAX_MSG];
    for _ in 0..=opts.retries {
        sock.send_to(msg, target).await?;
        let deadline = tokio::time::Instant::now() + opts.timeout;
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() {
                break;
            }
            match tokio::time::timeout(left, sock.recv_from(&mut buf)).await {
                Ok(Ok((n, from))) if from.ip() == target.ip() => {
                    if accept(&buf[..n]) {
                        return Ok(buf[..n].to_vec());
                    }
                }
                Ok(Ok(_)) => continue,
                Ok(Err(e)) => return Err(e.into()),
                Err(_) => break,
            }
        }
    }
    bail!("Zeitüberschreitung (keine SNMP-Antwort)")
}

/// Führt einen GET bzw. GETNEXT aus und liefert die Varbinds der Antwort.
pub async fn request(
    target: SocketAddr,
    creds: &Credentials,
    getnext: bool,
    oids: &[String],
    opts: &ClientOpts,
) -> Result<Vec<VarBind>> {
    let typ = if getnext { PDU_GETNEXT } else { PDU_GET };
    request_typ(target, creds, typ, oids, 0, opts).await
}

/// GETBULK (v2c/v3): bis zu `max_rep` Nachfolger je OID in einer Antwort.
pub async fn request_bulk(
    target: SocketAddr,
    creds: &Credentials,
    oids: &[String],
    max_rep: u32,
    opts: &ClientOpts,
) -> Result<Vec<VarBind>> {
    if matches!(creds, Credentials::V1(_)) {
        bail!("GETBULK gibt es erst ab SNMPv2c");
    }
    request_typ(target, creds, PDU_GETBULK, oids, max_rep, opts).await
}

async fn request_typ(
    target: SocketAddr,
    creds: &Credentials,
    typ: u8,
    oids: &[String],
    max_rep: u32,
    opts: &ClientOpts,
) -> Result<Vec<VarBind>> {
    let sock = udp_socket(&target, opts.iface.as_deref())?;
    match creds {
        Credentials::V1(c) | Credentials::V2c(c) => {
            let ver = if matches!(creds, Credentials::V1(_)) {
                0
            } else {
                1
            };
            let rid = next_req_id();
            let pdu = enc_pdu_ext(typ, rid, oids, max_rep)?;
            let msg = seq(0x30, &[enc_int(ver), enc_str(c.as_bytes()), pdu]);
            let resp = exchange(&sock, target, &msg, opts, &|b| {
                matches!(parse_community_msg(b), Ok((_, _, p)) if p.request_id == rid && p.typ == PDU_RESPONSE)
            })
            .await?;
            let (_, _, p) = parse_community_msg(&resp)?;
            check_pdu_error(&p)?;
            Ok(p.varbinds)
        }
        Credentials::V3(c) => v3_request(&sock, target, c, typ, oids, max_rep, opts).await,
    }
}

fn check_pdu_error(p: &Pdu) -> Result<()> {
    if p.error_status != 0 {
        let name = match p.error_status {
            1 => "tooBig",
            2 => "noSuchName",
            3 => "badValue",
            4 => "readOnly",
            5 => "genErr",
            6 => "noAccess",
            16 => "authorizationError",
            _ => "Fehler",
        };
        bail!(
            "SNMP-Fehler {name} ({}) bei Index {}",
            p.error_status,
            p.error_index
        );
    }
    Ok(())
}

async fn v3_request(
    sock: &tokio::net::UdpSocket,
    target: SocketAddr,
    c: &V3Creds,
    typ: u8,
    oids: &[String],
    max_rep: u32,
    opts: &ClientOpts,
) -> Result<Vec<VarBind>> {
    // 1) Engine-Discovery (RFC 3414 4): leere Anfrage, Report liefert EngineID/Boots/Time
    let disc_id = next_req_id();
    let disc_pdu = enc_pdu(PDU_GET, next_req_id(), &[])?;
    let disc = build_v3(c, &Engine::default(), disc_id, &disc_pdu, 0x04, None)?;
    let resp = exchange(
        sock,
        target,
        &disc,
        opts,
        &|b| matches!(parse_v3_header(b), Ok(h) if h.msg_id == disc_id as i64),
    )
    .await?;
    let h = parse_v3_header(&resp)?;
    if h.engine.id.is_empty() || h.engine.id.len() > 32 {
        bail!("SNMPv3: ungültige EngineID vom Agenten");
    }
    let mut engine = h.engine.clone();
    let ak = localize_key(c.auth, &c.auth_pass, &engine.id);
    let pk = if c.privp != PrivProto::None {
        localize_key(c.auth, &c.priv_pass, &engine.id)
    } else {
        Vec::new()
    };
    // 2) eigentliche Anfrage (bei notInTimeWindow einmal mit neuer Zeit wiederholen)
    for attempt in 0..2 {
        let rid = next_req_id();
        let mid = next_req_id();
        let pdu = enc_pdu_ext(typ, rid, oids, max_rep)?;
        let keys = if c.auth != AuthProto::None {
            Some((ak.as_slice(), pk.as_slice()))
        } else {
            None
        };
        let msg = build_v3(c, &engine, mid, &pdu, 0x04, keys)?;
        let resp = exchange(
            sock,
            target,
            &msg,
            opts,
            &|b| matches!(parse_v3_header(b), Ok(h) if h.msg_id == mid as i64),
        )
        .await?;
        let h = parse_v3_header(&resp)?;
        if h.flags & 1 != 0 && !verify_auth(&resp, &h, c.auth, &ak) {
            bail!("SNMPv3: Antwort-Authentifizierung fehlgeschlagen");
        }
        let p = v3_scoped_pdu(&h, Some(c), &pk)?;
        if p.typ == PDU_REPORT {
            let oid = p.varbinds.first().map(|v| v.0.clone()).unwrap_or_default();
            if oid == OID_USM_NOT_IN_TIME && attempt == 0 {
                engine.boots = h.engine.boots;
                engine.time = h.engine.time;
                continue;
            }
            bail!("SNMPv3: {}", report_text(&oid));
        }
        if c.auth != AuthProto::None && h.flags & 1 == 0 {
            bail!("SNMPv3: Antwort ohne Authentifizierung");
        }
        check_pdu_error(&p)?;
        return Ok(p.varbinds);
    }
    bail!("SNMPv3: Zeitfenster-Synchronisation fehlgeschlagen")
}

fn report_text(oid: &str) -> String {
    match oid {
        "1.3.6.1.6.3.15.1.1.1.0" => {
            "Sicherheitsstufe nicht unterstützt (usmStatsUnsupportedSecLevels)".into()
        }
        OID_USM_NOT_IN_TIME => "Zeitfenster abgelaufen (usmStatsNotInTimeWindows)".into(),
        "1.3.6.1.6.3.15.1.1.3.0" => "Unbekannter Benutzer (usmStatsUnknownUserNames)".into(),
        OID_USM_UNKNOWN_ENGINE => "Unbekannte EngineID (usmStatsUnknownEngineIDs)".into(),
        "1.3.6.1.6.3.15.1.1.5.0" => "Falsches Auth-Passwort (usmStatsWrongDigests)".into(),
        "1.3.6.1.6.3.15.1.1.6.0" => {
            "Entschlüsselung fehlgeschlagen (usmStatsDecryptionErrors)".into()
        }
        other => format!("Report {other}"),
    }
}

/// Walk eines Teilbaums per GETNEXT (max. `max` Einträge).
pub async fn walk(
    target: SocketAddr,
    creds: &Credentials,
    root: &str,
    max: usize,
    opts: &ClientOpts,
) -> Result<Vec<VarBind>> {
    let mut out = Vec::new();
    let mut cur = root.to_string();
    let prefix = format!("{root}.");
    while out.len() < max {
        let vbs = request(target, creds, true, &[cur.clone()], opts).await?;
        let Some((oid, val)) = vbs.into_iter().next() else {
            break;
        };
        if !oid.starts_with(&prefix) || val.is_exception() || oid == cur {
            break;
        }
        cur = oid.clone();
        out.push((oid, val));
    }
    Ok(out)
}

/// Walk eines Teilbaums; ab v2c per GETBULK (deutlich weniger Anfragen bei Tabellen),
/// bei v1 per GETNEXT. Liefert höchstens `max` Einträge.
pub async fn walk_bulk(
    target: SocketAddr,
    creds: &Credentials,
    root: &str,
    max: usize,
    opts: &ClientOpts,
) -> Result<Vec<VarBind>> {
    if matches!(creds, Credentials::V1(_)) {
        return walk(target, creds, root, max, opts).await;
    }
    let mut out: Vec<VarBind> = Vec::new();
    let mut cur = root.to_string();
    let prefix = format!("{root}.");
    'outer: while out.len() < max {
        let rep = (max - out.len()).clamp(1, 24) as u32;
        let vbs = request_bulk(target, creds, &[cur.clone()], rep, opts).await?;
        if vbs.is_empty() {
            break;
        }
        for (oid, val) in vbs {
            if !oid.starts_with(&prefix) || val.is_exception() || oid == cur || out.len() >= max {
                break 'outer;
            }
            cur = oid.clone();
            out.push((oid, val));
        }
    }
    Ok(out)
}

/// GET mehrerer OIDs; fehlende Objekte (noSuch*) werden ausgelassen.
pub async fn get_many(
    target: SocketAddr,
    creds: &Credentials,
    oids: &[&str],
    opts: &ClientOpts,
) -> Result<Vec<VarBind>> {
    let oids: Vec<String> = oids.iter().map(|s| s.to_string()).collect();
    let vbs = request(target, creds, false, &oids, opts).await?;
    Ok(vbs
        .into_iter()
        .filter(|(_, v)| !v.is_exception() && *v != Value::Null)
        .collect())
}

/// System-Gruppe eines Agenten.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SysInfo {
    pub descr: Option<String>,
    pub object_id: Option<String>,
    pub uptime: Option<u32>,
    pub contact: Option<String>,
    pub name: Option<String>,
    pub location: Option<String>,
}

pub async fn get_sysinfo(
    target: SocketAddr,
    creds: &Credentials,
    opts: &ClientOpts,
) -> Result<SysInfo> {
    let oids: Vec<String> = [
        OID_SYS_DESCR,
        OID_SYS_OBJECT_ID,
        OID_SYS_UPTIME,
        OID_SYS_CONTACT,
        OID_SYS_NAME,
        OID_SYS_LOCATION,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let vbs = request(target, creds, false, &oids, opts).await?;
    let mut si = SysInfo::default();
    for (oid, v) in vbs {
        let text = match &v {
            Value::Str(s) => Some(s.trim().to_string()),
            Value::Hex(h) => Some(h.clone()),
            Value::Oid(o) => Some(o.clone()),
            _ => None,
        };
        match oid.as_str() {
            OID_SYS_DESCR => si.descr = text,
            OID_SYS_OBJECT_ID => si.object_id = text,
            OID_SYS_UPTIME => {
                if let Value::TimeTicks(t) = v {
                    si.uptime = Some(t)
                }
            }
            OID_SYS_CONTACT => si.contact = text,
            OID_SYS_NAME => si.name = text,
            OID_SYS_LOCATION => si.location = text,
            _ => {}
        }
    }
    Ok(si)
}

// ---------------------------------------------------------------------------
// Traps / Informs
// ---------------------------------------------------------------------------

/// Dekodierter Trap (ohne Geheimnisse).
#[derive(Debug, Clone, Serialize)]
pub struct TrapInfo {
    pub version: &'static str,
    pub kind: &'static str,
    pub trap_oid: String,
    pub trap_name: Option<String>,
    pub uptime: Option<u32>,
    pub enterprise: Option<String>,
    pub agent_addr: Option<String>,
    pub user: Option<String>,
    pub varbinds: Vec<(String, String)>,
}

/// Ergebnis der Trap-Verarbeitung.
pub struct TrapParse {
    pub info: TrapInfo,
    /// v1/v2c: Community (nur zur Prüfung, wird nie gespeichert)
    pub community: Option<Vec<u8>>,
    /// v3: Authentifizierung erfolgreich geprüft
    pub v3_verified: bool,
    /// Antwortpaket (Inform-Bestätigung), falls zu senden
    pub response: Option<Vec<u8>>,
}

/// Bekannte Trap-OIDs (SNMPv2-MIB / IF-MIB) → Name.
pub fn trap_name(oid: &str) -> Option<&'static str> {
    Some(match oid {
        "1.3.6.1.6.3.1.1.5.1" => "coldStart",
        "1.3.6.1.6.3.1.1.5.2" => "warmStart",
        "1.3.6.1.6.3.1.1.5.3" => "linkDown",
        "1.3.6.1.6.3.1.1.5.4" => "linkUp",
        "1.3.6.1.6.3.1.1.5.5" => "authenticationFailure",
        "1.3.6.1.6.3.1.1.5.6" => "egpNeighborLoss",
        _ => return None,
    })
}

/// Trap/Inform dekodieren. `v3_lookup` liefert für v3-Traps die passenden
/// Zugangsdaten (Benutzername) des Absenders.
pub fn parse_trap(buf: &[u8], v3_lookup: &dyn Fn(&str) -> Option<V3Creds>) -> Result<TrapParse> {
    if buf.len() > MAX_MSG {
        bail!("Paket zu groß");
    }
    let ver = peek_version(buf)?;
    if ver == 3 {
        return parse_v3_trap(buf, v3_lookup);
    }
    let (ver, community, pdu) = parse_community_msg(buf)?;
    let version = if ver == 0 { "v1" } else { "v2c" };
    let mut response = None;
    let kind = match pdu.typ {
        PDU_TRAP_V1 => "trap",
        PDU_TRAP_V2 => "trap",
        PDU_INFORM => {
            let rp = enc_response_pdu(pdu.request_id, &pdu.varbinds)?;
            response = Some(seq(0x30, &[enc_int(ver), enc_str(&community), rp]));
            "inform"
        }
        _ => bail!("Keine Trap-PDU (0x{:02x})", pdu.typ),
    };
    Ok(TrapParse {
        info: trap_info(version, kind, &pdu, None),
        community: Some(community),
        v3_verified: false,
        response,
    })
}

fn parse_v3_trap(buf: &[u8], v3_lookup: &dyn Fn(&str) -> Option<V3Creds>) -> Result<TrapParse> {
    let h = parse_v3_header(buf)?;
    let user = String::from_utf8_lossy(&h.user).to_string();
    let creds = v3_lookup(&user);
    let mut verified = false;
    let mut pk = Vec::new();
    if h.flags & 1 != 0 {
        let c = creds
            .as_ref()
            .ok_or_else(|| anyhow!("Unbekannter SNMPv3-Benutzer"))?;
        // Bei Traps ist der Absender autoritativ: Schlüssel mit seiner EngineID lokalisieren
        let ak = localize_key(c.auth, &c.auth_pass, &h.engine.id);
        if !verify_auth(buf, &h, c.auth, &ak) {
            bail!("SNMPv3-Trap: Authentifizierung fehlgeschlagen");
        }
        verified = true;
        if h.flags & 2 != 0 {
            pk = localize_key(c.auth, &c.priv_pass, &h.engine.id);
        }
    }
    let pdu = v3_scoped_pdu(&h, creds.as_ref(), &pk)?;
    let kind = match pdu.typ {
        PDU_TRAP_V2 => "trap",
        // v3-Informs bräuchten eine eigene autoritative EngineID – werden angezeigt, nicht bestätigt
        PDU_INFORM => "inform",
        _ => bail!("Keine Trap-PDU (0x{:02x})", pdu.typ),
    };
    Ok(TrapParse {
        info: trap_info("v3", kind, &pdu, Some(user)),
        community: None,
        v3_verified: verified,
        response: None,
    })
}

fn trap_info(
    version: &'static str,
    kind: &'static str,
    pdu: &Pdu,
    user: Option<String>,
) -> TrapInfo {
    let mut trap_oid = String::new();
    let mut uptime = pdu.timestamp;
    let mut vbs = Vec::new();
    if pdu.typ == PDU_TRAP_V1 {
        // RFC 3584 3.1: v1-Trap → snmpTrapOID
        let g = pdu.generic_trap.unwrap_or(6);
        trap_oid = if g < 6 {
            format!("1.3.6.1.6.3.1.1.5.{}", g + 1)
        } else {
            format!(
                "{}.0.{}",
                pdu.enterprise.clone().unwrap_or_default(),
                pdu.specific_trap.unwrap_or(0)
            )
        };
    }
    for (oid, v) in &pdu.varbinds {
        match oid.as_str() {
            "1.3.6.1.2.1.1.3.0" => {
                if let Value::TimeTicks(t) = v {
                    uptime = Some(*t);
                }
            }
            OID_SNMP_TRAP_OID => {
                if let Value::Oid(o) = v {
                    trap_oid = o.clone();
                }
            }
            _ => vbs.push((oid.clone(), v.to_text().chars().take(512).collect())),
        }
    }
    vbs.truncate(64);
    TrapInfo {
        version,
        kind,
        trap_name: trap_name(&trap_oid).map(|s| s.to_string()),
        trap_oid,
        uptime,
        enterprise: pdu.enterprise.clone(),
        agent_addr: pdu.agent_addr.clone(),
        user,
        varbinds: vbs,
    }
}

/// Erzeugt einen Trap (nur für Tests / Selbsttest des Empfängers).
#[cfg(test)]
fn build_v2c_trap(community: &str, trap_oid: &str, inform: bool) -> Vec<u8> {
    let vbs = vec![
        seq(
            0x30,
            &[enc_oid("1.3.6.1.2.1.1.3.0").unwrap(), enc_uint(0x43, 4711)],
        ),
        seq(
            0x30,
            &[
                enc_oid(OID_SNMP_TRAP_OID).unwrap(),
                enc_oid(trap_oid).unwrap(),
            ],
        ),
        seq(
            0x30,
            &[enc_oid("1.3.6.1.2.1.2.2.1.1.3").unwrap(), enc_int(3)],
        ),
    ];
    let pdu = seq(
        if inform { PDU_INFORM } else { PDU_TRAP_V2 },
        &[enc_int(42), enc_int(0), enc_int(0), seq(0x30, &vbs)],
    );
    seq(0x30, &[enc_int(1), enc_str(community.as_bytes()), pdu])
}

/// Prüft, ob eine Adresse für Traps plausibel ist (keine Multicast-/Broadcast-Absender).
pub fn plausible_source(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !(v4.is_multicast() || v4.is_broadcast() || v4.is_unspecified()),
        IpAddr::V6(v6) => !(v6.is_multicast() || v6.is_unspecified()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ber_int_roundtrip() {
        for v in [
            0i64,
            1,
            127,
            128,
            255,
            256,
            -1,
            -128,
            -129,
            65535,
            i32::MAX as i64,
            i32::MIN as i64,
        ] {
            let e = enc_int(v);
            let mut r = Reader::new(&e);
            assert_eq!(r.int().unwrap(), v, "Wert {v}");
        }
    }

    #[test]
    fn ber_oid_roundtrip() {
        for o in [
            "1.3.6.1.2.1.1.1.0",
            "1.3.6.1.4.1.2680.1.2",
            "2.999.3",
            "1.3.6.1.4.1.4294967295",
        ] {
            let e = enc_oid(o).unwrap();
            let mut r = Reader::new(&e);
            assert_eq!(dec_oid(r.expect(0x06).unwrap()).unwrap(), o);
        }
        assert!(enc_oid("1.x.3").is_err());
    }

    #[test]
    fn key_localization_rfc3414_vectors() {
        // RFC 3414 A.3.1 / A.3.2: Passwort "maplesyrup", EngineID 000000000000000000000002
        let eid = [0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
        assert_eq!(
            hex(&localize_key(AuthProto::Md5, "maplesyrup", &eid), ""),
            "526f5eed9fcce26f8964c2930787d82b"
        );
        assert_eq!(
            hex(&localize_key(AuthProto::Sha1, "maplesyrup", &eid), ""),
            "6695febc9288e36282235fc7151f128497b38f3f"
        );
    }

    #[test]
    fn cipher_roundtrips() {
        let key: Vec<u8> = (0u8..32).collect();
        let data = b"scoped pdu payload with odd length!".to_vec();
        for p in [PrivProto::Des, PrivProto::Aes] {
            let (ct, params) = encrypt(p, &key, 5, 1234, &data).unwrap();
            assert_ne!(&ct[..data.len()], &data[..]);
            let back = decrypt(p, &key, 5, 1234, &params, &ct).unwrap();
            assert_eq!(&back[..data.len()], &data[..]);
        }
    }

    #[test]
    fn v3_message_auth_and_priv_roundtrip() {
        let creds = V3Creds {
            user: "monitor".into(),
            auth: AuthProto::Sha256,
            auth_pass: "authpass123".into(),
            privp: PrivProto::Aes,
            priv_pass: "privpass123".into(),
            context: String::new(),
        };
        let engine = Engine {
            id: vec![0x80, 0, 0x1f, 0x88, 4, 1, 2, 3],
            boots: 3,
            time: 99,
        };
        let ak = localize_key(creds.auth, &creds.auth_pass, &engine.id);
        let pk = localize_key(creds.auth, &creds.priv_pass, &engine.id);
        let pdu = enc_pdu(PDU_TRAP_V2, 7, &[OID_SYS_UPTIME.to_string()]).unwrap();
        let msg = build_v3(&creds, &engine, 11, &pdu, 0, Some((&ak, &pk))).unwrap();
        let h = parse_v3_header(&msg).unwrap();
        assert_eq!(h.flags & 3, 3);
        assert!(verify_auth(&msg, &h, creds.auth, &ak));
        // Manipulation wird erkannt
        let mut bad = msg.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(!verify_auth(
            &bad,
            &parse_v3_header(&bad).unwrap(),
            creds.auth,
            &ak
        ));
        // Trap-Pfad: Empfänger kennt Benutzer
        let c2 = creds.clone();
        let parsed = parse_trap(&msg, &move |u| {
            if u == "monitor" {
                Some(c2.clone())
            } else {
                None
            }
        })
        .unwrap();
        assert!(parsed.v3_verified);
        assert_eq!(parsed.info.version, "v3");
        // Unbekannter Benutzer → Fehler
        assert!(parse_trap(&msg, &|_| None).is_err());
    }

    #[test]
    fn v2c_trap_and_inform() {
        let t = build_v2c_trap("public", "1.3.6.1.6.3.1.1.5.3", false);
        let p = parse_trap(&t, &|_| None).unwrap();
        assert_eq!(p.info.trap_name.as_deref(), Some("linkDown"));
        assert_eq!(p.info.uptime, Some(4711));
        assert_eq!(p.community.as_deref(), Some(&b"public"[..]));
        assert!(p.response.is_none());
        let i = build_v2c_trap("public", "1.3.6.1.6.3.1.1.5.1", true);
        let p = parse_trap(&i, &|_| None).unwrap();
        assert_eq!(p.info.kind, "inform");
        let (_, _, resp) = parse_community_msg(p.response.as_ref().unwrap()).unwrap();
        assert_eq!(resp.typ, PDU_RESPONSE);
        assert_eq!(resp.request_id, 42);
    }

    #[test]
    fn v1_trap_generic_mapping() {
        let pdu = seq(
            PDU_TRAP_V1,
            &[
                enc_oid("1.3.6.1.4.1.9999").unwrap(),
                tlv(0x40, &[10, 0, 0, 5]),
                enc_int(2),
                enc_int(0),
                enc_uint(0x43, 100),
                seq(0x30, &[]),
            ],
        );
        let msg = seq(0x30, &[enc_int(0), enc_str(b"public"), pdu]);
        let p = parse_trap(&msg, &|_| None).unwrap();
        assert_eq!(p.info.trap_name.as_deref(), Some("linkDown"));
        assert_eq!(p.info.agent_addr.as_deref(), Some("10.0.0.5"));
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(parse_trap(&[0x30, 0x84, 0xff, 0xff, 0xff, 0xff], &|_| None).is_err());
        assert!(parse_trap(&[], &|_| None).is_err());
        assert!(parse_trap(&[0x30, 0x03, 0x02, 0x01, 0x05], &|_| None).is_err());
    }

    #[test]
    fn credentials_debug_hides_secrets() {
        let c = Credentials::V2c("topsecret".into());
        assert!(!format!("{c:?}").contains("topsecret"));
        let v3 = Credentials::V3(V3Creds {
            user: "u".into(),
            auth_pass: "geheimgeheim".into(),
            ..Default::default()
        });
        assert!(!format!("{v3:?}").contains("geheim"));
    }

    #[tokio::test]
    async fn v2c_get_against_fake_agent() {
        // Mini-Agent auf Loopback, beantwortet GET mit sysDescr
        let agent = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let addr = agent.local_addr().unwrap();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 2048];
            let (n, from) = agent.recv_from(&mut buf).await.unwrap();
            let (ver, comm, pdu) = parse_community_msg(&buf[..n]).unwrap();
            assert_eq!(comm, b"public");
            let rp = enc_response_pdu(
                pdu.request_id,
                &[(
                    OID_SYS_DESCR.to_string(),
                    Value::Str("Test-Gerät Dante".into()),
                )],
            )
            .unwrap();
            let msg = seq(0x30, &[enc_int(ver), enc_str(&comm), rp]);
            agent.send_to(&msg, from).await.unwrap();
        });
        let vbs = request(
            addr,
            &Credentials::V2c("public".into()),
            false,
            &[OID_SYS_DESCR.to_string()],
            &ClientOpts::default(),
        )
        .await
        .unwrap();
        assert_eq!(vbs[0].1, Value::Str("Test-Gerät Dante".into()));
    }

    /// Interop-Test gegen einen echten net-snmp-Agenten (manuell):
    /// `SNMP_IT_ADDR=127.0.0.1:16161 cargo test snmp::tests::interop -- --ignored`
    /// Erwartet: Community "public", v3-Benutzer u256 (SHA-256/AES), u512 (SHA-512/AES),
    /// umd5 (MD5/DES), usha (SHA/AES), uauth (SHA, ohne Priv); Passwörter authpass123/privpass123.
    #[tokio::test]
    #[ignore]
    async fn interop_net_snmp() {
        let addr: SocketAddr = crate::appcfg::var("SNMP_IT_ADDR")
            .unwrap_or("127.0.0.1:16161".into())
            .parse()
            .unwrap();
        let opts = ClientOpts::default();
        let si = get_sysinfo(addr, &Credentials::V2c("public".into()), &opts)
            .await
            .unwrap();
        assert!(si.descr.is_some());
        let si1 = get_sysinfo(addr, &Credentials::V1("public".into()), &opts)
            .await
            .unwrap();
        assert_eq!(si1.descr, si.descr);
        for (user, auth, privp) in [
            ("u256", AuthProto::Sha256, PrivProto::Aes),
            ("u512", AuthProto::Sha512, PrivProto::Aes),
            ("umd5", AuthProto::Md5, PrivProto::Des),
            ("usha", AuthProto::Sha1, PrivProto::Aes),
            ("uauth", AuthProto::Sha1, PrivProto::None),
        ] {
            let c = Credentials::V3(V3Creds {
                user: user.into(),
                auth,
                auth_pass: "authpass123".into(),
                privp,
                priv_pass: "privpass123".into(),
                context: String::new(),
            });
            let v3 = get_sysinfo(addr, &c, &opts)
                .await
                .unwrap_or_else(|e| panic!("{user}: {e:#}"));
            assert_eq!(v3.descr, si.descr, "{user}");
        }
        // falsches Passwort → Fehler (kein Hängen)
        let bad = Credentials::V3(V3Creds {
            user: "u256".into(),
            auth: AuthProto::Sha256,
            auth_pass: "falsch12345".into(),
            privp: PrivProto::Aes,
            priv_pass: "privpass123".into(),
            context: String::new(),
        });
        assert!(get_sysinfo(
            addr,
            &bad,
            &ClientOpts {
                timeout: Duration::from_millis(500),
                retries: 0,
                iface: None
            }
        )
        .await
        .is_err());
        let ifs = walk(
            addr,
            &Credentials::V2c("public".into()),
            OID_IF_OPER_STATUS,
            64,
            &opts,
        )
        .await
        .unwrap();
        assert!(!ifs.is_empty());
    }

    #[test]
    fn localize_key_cache_matches_direct_derivation() {
        let eid = [0x80, 0, 0x1f, 0x88, 0x80, 1, 2, 3, 4, 5, 6, 7];
        for proto in [AuthProto::Md5, AuthProto::Sha1, AuthProto::Sha256] {
            let direct = localize_key_uncached(proto, b"cache-pass-1", &eid);
            assert_eq!(localize_key(proto, "cache-pass-1", &eid), direct);
            // zweiter Aufruf aus dem Zwischenspeicher, identisches Ergebnis
            assert_eq!(localize_key(proto, "cache-pass-1", &eid), direct);
            // anderes Passwort / andere Engine-ID: anderer Schlüssel
            assert_ne!(localize_key(proto, "cache-pass-2", &eid), direct);
            assert_ne!(localize_key(proto, "cache-pass-1", &eid[..11]), direct);
        }
        assert!(localize_key(AuthProto::None, "x", &eid).is_empty());
    }

    /// Robustheit gegen beliebige Pakete (Trap-Port ist aus dem LAN erreichbar): gültige
    /// Traps werden zufällig verändert, gekürzt und verlängert; der Parser darf nie
    /// abstürzen oder hängen, nur Fehler liefern. Fester Startwert = reproduzierbar.
    #[test]
    fn parser_survives_mutated_packets() {
        let mut seed: u64 = 0x5eed_a1b2_c3d4_e5f6;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let v3 = V3Creds {
            user: "mon".into(),
            auth: AuthProto::Sha1,
            auth_pass: "authpass123".into(),
            privp: PrivProto::Aes,
            priv_pass: "privpass123".into(),
            context: String::new(),
        };
        let lookup = move |u: &str| (u == "mon").then(|| v3.clone());
        let seeds = [
            build_v2c_trap("public", "1.3.6.1.6.3.1.1.5.3", false),
            build_v2c_trap("public", "1.3.6.1.6.3.1.1.5.1", true),
        ];
        for base in &seeds {
            for i in 0..4000 {
                let mut p = base.clone();
                match i % 4 {
                    0 => {
                        let n = 1 + (rnd() % 4) as usize;
                        for _ in 0..n {
                            let at = (rnd() as usize) % p.len();
                            p[at] = rnd() as u8;
                        }
                    }
                    1 => {
                        let n = (rnd() as usize) % p.len();
                        p.truncate(n)
                    }
                    2 => {
                        let at = (rnd() as usize) % p.len();
                        p.insert(at, rnd() as u8);
                    }
                    _ => {
                        // Längenfeld aufblähen
                        let at = (rnd() as usize) % p.len();
                        p[at] = 0x84;
                        p.extend((0..(rnd() % 8)).map(|_| rnd() as u8));
                    }
                }
                let _ = parse_trap(&p, &lookup);
            }
        }
        for _ in 0..2000 {
            let len = (rnd() % 300) as usize;
            let p: Vec<u8> = (0..len).map(|_| rnd() as u8).collect();
            let _ = parse_trap(&p, &lookup);
        }
    }
}
