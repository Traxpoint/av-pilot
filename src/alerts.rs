//! Schwellwerte und Alarme für per SNMP erfasste Messwerte (siehe `metrics.rs`).
//!
//! - Regeln (nur Admins) liegen in `GlobalSettings.alerts` (devices.json): Messgröße,
//!   Vergleich (größer/kleiner/gleich/ungleich), Warn- und Kritisch-Schwelle,
//!   Hysterese, Anzahl aufeinanderfolgender Abfragen, Geltungsbereich (alle Geräte,
//!   Gerätetyp, AV-Standard, Gruppe, einzelnes Gerät) und optional eine eigene OID
//!   (Hersteller-MIBs).
//! - Überschreiben: Für jede Messgröße gelten nur die Regeln mit dem spezifischsten
//!   passenden Geltungsbereich (Gerät > Gruppe (tiefer vor flacher) > Typ/Standard >
//!   alle). Eine deaktivierte Geräte-Regel schaltet die Messgröße für das Gerät ab.
//! - Vorlagen je Gerätetyp (AV-Switch, Audio, Video, DSP/Steuerung, Server) mit
//!   praxisnahen Schwellen; beim ersten Start werden alle Vorlagen angelegt.
//! - Gegen Alarmfluten: Entprellung (N Abfragen in Folge), Hysterese, keine
//!   Folgealarme bei nicht erreichbarem Gerät, Wartungsmodus je Gerät, E-Mails je
//!   Gerät und Abfrage gebündelt, Drosselung je Alarm und Höchstzahl pro Stunde.
//! - Alarme stehen in der Monitoring-Datenbank (Tabelle `alerts`), offene Alarme
//!   überleben einen Neustart. E-Mail über den SMTP-Server der Trap-Mails.

#[allow(unused_imports)]
use crate::sync::{LockExt, RwLockExt};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{Path as AxPath, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::ApiError;
use crate::av::AvStandard;
use crate::devices::Device;
use crate::metrics::{self, MetricValue};
use crate::snmp::Value;
use crate::state::AppState;

const MAX_RULES: usize = 500;
const MAX_GROUP_INTERVALS: usize = 200;
pub const MIN_INTERVAL: u32 = 15;
const MAX_INTERVAL: u32 = 86_400;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Datenmodell
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    #[default]
    Ok,
    Warning,
    Critical,
}

impl Severity {
    pub fn code(self) -> u8 {
        self as u8
    }
    fn from_code(c: u8) -> Self {
        match c {
            1 => Severity::Warning,
            2 => Severity::Critical,
            _ => Severity::Ok,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    #[default]
    Gt,
    Lt,
    Eq,
    Ne,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OidMode {
    /// Wert direkt (Gauge, Integer, Zahl im Text)
    #[default]
    Gauge,
    /// Zähler → Rate pro Sekunde
    Rate,
    /// Textvergleich (gleich/ungleich)
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ScopeKind {
    #[default]
    All,
    /// Gerätetyp (switch, audio, video, dsp, server, other)
    Kind,
    Standard,
    Group,
    Device,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Scope {
    pub kind: ScopeKind,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AlertRule {
    pub id: String,
    /// optionaler Anzeigename (sonst Name der Messgröße)
    pub name: String,
    pub enabled: bool,
    pub metric: String,
    pub op: Op,
    pub warn: Option<f64>,
    pub crit: Option<f64>,
    /// None = Standard der Messgröße
    pub hysteresis: Option<f64>,
    /// so viele Abfragen in Folge, bevor ein Alarm ausgelöst/aufgehoben wird
    pub polls: u32,
    /// nur Instanzen, deren Name/Index diesen Text enthält (leer = alle)
    pub instance: String,
    pub scope: Scope,
    /// E-Mail für diese Regel
    pub mail: bool,
    // eigene OID (metric = "custom")
    pub oid: String,
    pub oid_mode: OidMode,
    pub text: String,
    pub unit: String,
    /// Schweregrad bei Textregeln
    pub severity: Severity,
    /// Herkunft (Vorlagen-Schlüssel), leer = eigene Regel
    pub template: String,
}

impl Default for AlertRule {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            enabled: true,
            metric: String::new(),
            op: Op::Gt,
            warn: None,
            crit: None,
            hysteresis: None,
            polls: 2,
            instance: String::new(),
            scope: Scope::default(),
            mail: true,
            oid: String::new(),
            oid_mode: OidMode::Gauge,
            text: String::new(),
            unit: String::new(),
            severity: Severity::Warning,
            template: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GroupInterval {
    pub group: String,
    /// Sekunden, 0 = keine automatische Abfrage
    pub interval: u32,
}

impl Default for GroupInterval {
    fn default() -> Self {
        Self {
            group: String::new(),
            interval: 300,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AlertSettings {
    pub enabled: bool,
    /// Standard-Abfrageintervall (Sekunden, 0 = aus) für Geräte mit „Standard“
    pub poll_default: u32,
    /// abweichende Intervalle je Gruppe (Pfad-Präfix, längster Treffer gewinnt)
    pub group_intervals: Vec<GroupInterval>,
    pub rules: Vec<AlertRule>,
    /// E-Mail bei Alarmen (SMTP-Server der Trap-Mails)
    pub mail: bool,
    /// Empfänger; leer = Empfänger der Trap-Mails
    pub recipients: Vec<String>,
    /// E-Mail ab diesem Schweregrad
    pub mail_min: Severity,
    /// E-Mail auch, wenn ein gemeldeter Alarm endet
    pub mail_clear: bool,
    /// höchstens eine E-Mail je Alarm innerhalb dieser Minuten
    pub throttle_minutes: u32,
    /// höchstens so viele E-Mails pro Stunde (0 = unbegrenzt)
    pub max_per_hour: u32,
    /// Vorlagen wurden angelegt (erster Start)
    pub initialized: bool,
    /// Vorlagen, die diese Installation schon kennt; neue Vorlagen späterer Versionen
    /// werden einmalig ergänzt (gelöschte bekannte Vorlagen bleiben gelöscht)
    pub known_templates: Vec<String>,
}

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            poll_default: 300,
            group_intervals: Vec::new(),
            rules: Vec::new(),
            mail: false,
            recipients: Vec::new(),
            mail_min: Severity::Warning,
            mail_clear: true,
            throttle_minutes: 15,
            max_per_hour: 30,
            initialized: false,
            known_templates: Vec::new(),
        }
    }
}

/// Ein Alarm (offen oder beendet)
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
pub struct Alert {
    pub id: i64,
    pub akey: String,
    pub device_id: String,
    pub device_name: String,
    pub rule_id: String,
    pub metric: String,
    pub instance: String,
    pub label: String,
    /// 1 Warnung, 2 kritisch
    pub severity: u8,
    pub peak: u8,
    pub value: Option<f64>,
    pub text: Option<String>,
    pub threshold: Option<f64>,
    pub unit: String,
    pub started: i64,
    pub updated: i64,
    pub ended: Option<i64>,
    pub acked_by: Option<String>,
    pub acked_at: Option<i64>,
    /// Vermerk beim Quittieren (seit v1.93, optional, höchstens ACK_NOTE_MAX Zeichen)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ack_note: Option<String>,
}

/// Offene Alarme eines Geräts, zusammengefasst (Gerätebaum, Inventar, Geräteansicht).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AlarmSum {
    pub crit: i64,
    pub warn: i64,
    pub crit_unacked: i64,
    pub warn_unacked: i64,
    /// ein offener Alarm „nicht erreichbar“ ist quittiert
    pub down_acked: bool,
}

impl AlarmSum {
    /// Alarmstufe: crit/warn = mindestens ein unquittierter Alarm dieser Stufe,
    /// ack = alle offenen Alarme quittiert, "" = kein offener Alarm.
    pub fn level(&self) -> &'static str {
        if self.crit_unacked > 0 {
            "crit"
        } else if self.warn_unacked > 0 {
            "warn"
        } else if self.crit + self.warn > 0 {
            "ack"
        } else {
            ""
        }
    }

    pub fn to_json(self) -> serde_json::Value {
        json!({
            "level": self.level(), "crit": self.crit, "warn": self.warn,
            "unacked": self.crit_unacked + self.warn_unacked,
        })
    }
}

// ---------------------------------------------------------------------------
// Gerätetyp und Vorlagen
// ---------------------------------------------------------------------------

pub const KINDS: &[&str] = &[
    "switch", "audio", "video", "dsp", "control", "lighting", "server", "other",
];

/// Vorlagen bis v1.40 (für die einmalige Ergänzung neuer Vorlagen bei Updates).
const TEMPLATES_V140: &[&str] = &[
    "base", "switch", "audio", "video", "dsp", "lighting", "server",
];

/// Gerätetyp: manuell gesetzt oder aus sysObjectID/sysDescr/AV-Standards erkannt.
pub fn device_kind(d: &Device) -> String {
    if KINDS.contains(&d.kind.as_str()) {
        return d.kind.clone();
    }
    auto_kind(d).to_string()
}

pub fn auto_kind(d: &Device) -> &'static str {
    let descr = d.sys_descr.as_deref().unwrap_or("").to_lowercase();
    let oid = d.sys_object_id.as_deref().unwrap_or("");
    let model = d.model.as_deref().unwrap_or("").to_lowercase();
    let switch_oid = [
        "1.3.6.1.4.1.4526.",
        "1.3.6.1.4.1.9.1.",
        "1.3.6.1.4.1.11.2.3.7.11.",
        "1.3.6.1.4.1.2636.",
        "1.3.6.1.4.1.30065.",
        "1.3.6.1.4.1.6486.",
    ];
    if switch_oid.iter().any(|p| oid.starts_with(p))
        || [
            "switch", "m4250", "m4300", "m4350", "m4500", "gsm4", "catalyst", "procurve", "aruba",
            "arista",
        ]
        .iter()
        .any(|k| descr.contains(k) || model.contains(k))
    {
        return "switch";
    }
    let st = d.standards();
    // Hersteller-Plattformen: Steuerungen → „control“, Codecs/Switcher → „video“
    if let Some(pl) = crate::platforms::platform_of(&st) {
        let role = d
            .platform
            .as_ref()
            .map(|p| p.role.clone())
            .filter(|r| !r.is_empty() && r != "other")
            .or_else(|| {
                [
                    d.model.as_deref(),
                    d.platform.as_ref().map(|p| p.model.as_str()),
                    d.sys_descr.as_deref(),
                    Some(d.name.as_str()),
                ]
                .into_iter()
                .flatten()
                .find_map(|t| crate::platforms::role_from_model(Some(pl), t))
                .map(|r| r.to_string())
            });
        match role.as_deref().map(crate::platforms::kind_of_role) {
            Some("control") => return "control",
            Some("video") => return "video",
            _ => {}
        }
    }
    // eigene Standards mit festgelegtem Gerätetyp
    if let Some(k) = crate::customstd::kind_of(&st) {
        return k;
    }
    if st.contains(&AvStandard::Qsys) {
        return "dsp";
    }
    if st.iter().any(|s| {
        matches!(
            s,
            AvStandard::Ipmx
                | AvStandard::Sdvoe
                | AvStandard::St2110
                | AvStandard::Ndi
                | AvStandard::Nmos
        ) || s.is_platform()
    }) {
        return "video";
    }
    if st.iter().any(|s| {
        matches!(
            s,
            AvStandard::Dante | AvStandard::Aes67 | AvStandard::Ravenna | AvStandard::Avb
        )
    }) {
        return "audio";
    }
    if st.iter().any(|s| s.is_lighting()) {
        return "lighting";
    }
    // weitere Standards (v1.78): Kameras/Projektoren/Streaming → „video“, Steuerung → „control“
    if st.iter().any(|s| {
        matches!(
            s,
            AvStandard::St2022
                | AvStandard::JpegXs
                | AvStandard::Srt
                | AvStandard::Onvif
                | AvStandard::Visca
                | AvStandard::Pjlink
        )
    }) {
        return "video";
    }
    if st.contains(&AvStandard::Aes70) {
        return "audio";
    }
    if st
        .iter()
        .any(|s| matches!(s, AvStandard::Knx | AvStandard::EmberPlus))
    {
        return "control";
    }
    if ["linux", "windows", "freebsd", "darwin"]
        .iter()
        .any(|k| descr.contains(k))
    {
        return "server";
    }
    "other"
}

#[derive(Debug, Clone, Serialize)]
pub struct Template {
    pub key: &'static str,
    pub scope: Scope,
    pub rules: Vec<AlertRule>,
}

fn r(
    tpl: &str,
    metric: &str,
    op: Op,
    warn: Option<f64>,
    crit: Option<f64>,
    polls: u32,
) -> AlertRule {
    AlertRule {
        id: format!("tpl-{tpl}-{metric}"),
        metric: metric.into(),
        op,
        warn,
        crit,
        polls,
        template: tpl.into(),
        ..Default::default()
    }
}

/// Vorlagen je Gerätetyp. Schwellen sind konservative Praxiswerte und gedacht als
/// Ausgangspunkt – Admins passen sie an.
pub fn templates() -> Vec<Template> {
    use Op::*;
    let all = |rules: Vec<AlertRule>| rules;
    let mut v = vec![
        Template {
            key: "base",
            scope: Scope::default(),
            rules: all(vec![
                r("base", "down", Gt, None, Some(0.0), 2),
                r("base", "rtt", Gt, Some(250.0), Some(1000.0), 3),
                AlertRule {
                    polls: 1,
                    ..r("base", "reboot", Gt, Some(0.0), None, 1)
                },
                r("base", "cpu", Gt, Some(85.0), Some(95.0), 3),
                r("base", "mem", Gt, Some(90.0), Some(97.0), 3),
                r("base", "disk", Gt, Some(85.0), Some(95.0), 2),
                r("base", "temp", Gt, Some(60.0), Some(70.0), 2),
                r("base", "fan", Gt, None, Some(0.0), 2),
                r("base", "psu", Gt, None, Some(0.0), 2),
                r("base", "if_errors", Gt, Some(10.0), Some(100.0), 2),
                r("base", "if_discards", Gt, Some(100.0), Some(1000.0), 2),
                r("base", "link_lost", Gt, Some(0.0), None, 2),
                r("base", "poe_budget", Gt, Some(80.0), Some(95.0), 2),
                r("base", "poe_fault", Gt, Some(0.0), None, 2),
                r("base", "ptp_offset", Gt, Some(10.0), Some(100.0), 3),
                r("base", "ptp_fault", Gt, Some(0.0), None, 3),
            ]),
        },
        Template {
            key: "switch",
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "switch".into(),
            },
            rules: vec![
                // Switches: Umgebungs-/Gehäusetemperatur, Uplinks, Multicast-Fluten
                r("switch", "temp", Gt, Some(55.0), Some(65.0), 2),
                r("switch", "if_util", Gt, Some(80.0), Some(95.0), 3),
                r("switch", "if_discards", Gt, Some(50.0), Some(500.0), 2),
                r("switch", "igmp_querier", Gt, Some(0.0), None, 3),
                AlertRule {
                    enabled: false,
                    ..r("switch", "igmp_groups", Lt, Some(1.0), None, 3)
                },
                r("switch", "poe_budget", Gt, Some(80.0), Some(92.0), 2),
                r("switch", "cpu", Gt, Some(80.0), Some(95.0), 3),
            ],
        },
        Template {
            key: "audio",
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "audio".into(),
            },
            rules: vec![
                // Audio-Netze (Dante/AES67/RAVENNA): Taktsynchronität und Paketverluste
                r("audio", "ptp_offset", Gt, Some(1.0), Some(10.0), 3),
                r("audio", "ptp_fault", Gt, None, Some(0.0), 2),
                r("audio", "if_errors", Gt, Some(1.0), Some(10.0), 2),
                r("audio", "if_discards", Gt, Some(1.0), Some(20.0), 2),
                r("audio", "rtt", Gt, Some(20.0), Some(100.0), 3),
                r("audio", "temp", Gt, Some(60.0), Some(70.0), 2),
            ],
        },
        Template {
            key: "video",
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "video".into(),
            },
            rules: vec![
                // Encoder/Decoder (IPMX, SDVoE, ST 2110, NDI): hohe Grundlast, warme Geräte
                r("video", "temp", Gt, Some(65.0), Some(75.0), 2),
                r("video", "if_util", Gt, Some(90.0), Some(98.0), 3),
                r("video", "if_errors", Gt, Some(5.0), Some(50.0), 2),
                r("video", "if_discards", Gt, Some(20.0), Some(200.0), 2),
                r("video", "ptp_offset", Gt, Some(1.0), Some(10.0), 3),
            ],
        },
        Template {
            key: "dsp",
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "dsp".into(),
            },
            rules: vec![
                // DSP-/Steuer-Cores (Q-SYS u. ä.): Prozessorlast, Temperatur, Lüfter
                r("dsp", "cpu", Gt, Some(75.0), Some(90.0), 3),
                r("dsp", "temp", Gt, Some(55.0), Some(65.0), 2),
                r("dsp", "fan", Gt, None, Some(0.0), 1),
                r("dsp", "if_errors", Gt, Some(1.0), Some(10.0), 2),
            ],
        },
        Template {
            key: "control",
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "control".into(),
            },
            rules: vec![
                // Mediensteuerungen (Crestron CP4/MC4/VC-4, AMX NetLinx): fallen sie aus,
                // reagieren Touchpanels und Raumautomatik nicht mehr
                r("control", "api_down", Gt, None, Some(0.0), 2),
                r("control", "rtt", Gt, Some(50.0), Some(200.0), 3),
                r("control", "cpu", Gt, Some(80.0), Some(95.0), 3),
                r("control", "mem", Gt, Some(85.0), Some(95.0), 3),
                r("control", "temp", Gt, Some(55.0), Some(65.0), 2),
            ],
        },
        Template {
            key: "platform",
            scope: Scope::default(),
            rules: vec![
                // Codecs/Switcher von Crestron, AMX SVSI, Lightware: Hersteller-API antwortet
                // nicht (Gerät hängt, obwohl es noch pingbar ist)
                r("platform", "api_down", Gt, Some(0.0), None, 2),
            ],
        },
        Template {
            key: "lighting",
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "lighting".into(),
            },
            rules: vec![
                // Licht-Nodes/Gateways (sACN, Art-Net): Erreichbarkeit, Paketverlust
                // (Flackern/Ausfälle), Multicast-Last durch viele sACN-Universen
                r("lighting", "rtt", Gt, Some(20.0), Some(100.0), 3),
                r("lighting", "if_errors", Gt, Some(1.0), Some(10.0), 2),
                r("lighting", "if_discards", Gt, Some(5.0), Some(50.0), 2),
                r("lighting", "temp", Gt, Some(60.0), Some(70.0), 2),
            ],
        },
        Template {
            key: "server",
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "server".into(),
            },
            rules: vec![
                r("server", "cpu", Gt, Some(90.0), Some(98.0), 5),
                r("server", "mem", Gt, Some(90.0), Some(97.0), 3),
                r("server", "disk", Gt, Some(85.0), Some(95.0), 2),
                r("server", "temp", Gt, Some(70.0), Some(80.0), 2),
            ],
        },
    ];
    for t in &mut v {
        for rule in &mut t.rules {
            rule.scope = t.scope.clone();
        }
    }
    v
}

/// Legt beim ersten Start alle Vorlagen an.
pub fn ensure_defaults(s: &mut AlertSettings) -> bool {
    if s.initialized {
        return false;
    }
    if s.rules.is_empty() {
        s.rules = templates().into_iter().flat_map(|t| t.rules).collect();
    }
    s.initialized = true;
    s.known_templates = templates().iter().map(|t| t.key.to_string()).collect();
    true
}

/// Ergänzt nach einem Update einmalig die Vorlagen, die diese Installation noch nicht
/// kannte (z. B. „control“ und „platform“ ab v1.41). Liefert true bei Änderungen.
pub fn add_new_templates(s: &mut AlertSettings) -> bool {
    if !s.initialized {
        return false;
    }
    if s.known_templates.is_empty() {
        s.known_templates = TEMPLATES_V140.iter().map(|k| k.to_string()).collect();
    }
    let mut changed = false;
    for t in templates() {
        if s.known_templates.iter().any(|k| k == t.key) {
            continue;
        }
        s.known_templates.push(t.key.to_string());
        if !s.rules.iter().any(|r| r.template == t.key) {
            s.rules.extend(t.rules);
        }
        changed = true;
    }
    changed
}

/// Effektives Abfrageintervall eines Geräts (Sekunden, 0 = aus).
pub fn effective_interval(d: &Device, s: &AlertSettings) -> u32 {
    if !d.snmp.poll_inherit {
        return d.snmp.poll_interval;
    }
    group_interval(&d.group, s).unwrap_or(s.poll_default)
}

/// Intervall der spezifischsten passenden Gruppe (längster Pfad-Präfix).
pub fn group_interval(group: &str, s: &AlertSettings) -> Option<u32> {
    s.group_intervals
        .iter()
        .filter(|g| {
            !g.group.is_empty() && (group == g.group || group.starts_with(&format!("{}/", g.group)))
        })
        .max_by_key(|g| g.group.len())
        .map(|g| g.interval)
}

// ---------------------------------------------------------------------------
// Regelauswahl und Auswertung
// ---------------------------------------------------------------------------

fn specificity(scope: &Scope, d: &Device, kind: &str) -> Option<usize> {
    let v = scope.value.as_str();
    match scope.kind {
        ScopeKind::All => Some(1),
        ScopeKind::Kind => (v == kind).then_some(2),
        ScopeKind::Standard => d
            .standards()
            .iter()
            .any(|s| {
                serde_json::to_value(s)
                    .ok()
                    .and_then(|x| x.as_str().map(|x| x == v))
                    .unwrap_or(false)
            })
            .then_some(3),
        ScopeKind::Group => (!v.is_empty()
            && (d.group == v || d.group.starts_with(&format!("{v}/"))))
        .then(|| 10 + v.split('/').count()),
        ScopeKind::Device => (d.id == v).then_some(100),
    }
}

/// Regeln, die für ein Gerät gelten (spezifischster Geltungsbereich je Messgröße).
pub fn applicable<'a>(rules: &'a [AlertRule], d: &Device, kind: &str) -> Vec<&'a AlertRule> {
    let mut best: HashMap<String, usize> = HashMap::new();
    let slot = |r: &AlertRule| {
        if r.metric == "custom" {
            format!("custom|{}", r.oid)
        } else {
            r.metric.clone()
        }
    };
    for r in rules {
        if let Some(sp) = specificity(&r.scope, d, kind) {
            let e = best.entry(slot(r)).or_insert(0);
            *e = (*e).max(sp);
        }
    }
    rules
        .iter()
        .filter(|r| {
            r.enabled
                && specificity(&r.scope, d, kind)
                    .map(|sp| best.get(&slot(r)) == Some(&sp))
                    .unwrap_or(false)
        })
        .collect()
}

fn hysteresis(rule: &AlertRule) -> f64 {
    rule.hysteresis
        .or_else(|| metrics::info(&rule.metric).map(|m| m.hysteresis))
        .unwrap_or(0.0)
        .max(0.0)
}

/// Schweregrad eines Werts; die Hysterese gilt nur für bereits erreichte Stufen.
pub fn level(rule: &AlertRule, v: &MetricValue, current: Severity) -> Severity {
    if rule.metric == "custom" && rule.oid_mode == OidMode::Text {
        let t = v
            .text
            .clone()
            .or_else(|| v.value.map(|x| x.to_string()))
            .unwrap_or_default();
        let hit = match rule.op {
            Op::Ne => t.trim() != rule.text.trim(),
            _ => t.trim() == rule.text.trim(),
        };
        return if hit {
            rule.severity.max(Severity::Warning)
        } else {
            Severity::Ok
        };
    }
    let Some(x) = v.value else {
        return Severity::Ok;
    };
    let h = hysteresis(rule);
    for (sev, thr) in [
        (Severity::Critical, rule.crit),
        (Severity::Warning, rule.warn),
    ] {
        let Some(t) = thr else { continue };
        let hh = if current >= sev { h } else { 0.0 };
        let hit = match rule.op {
            Op::Gt => x > t - hh,
            Op::Lt => x < t + hh,
            Op::Eq => (x - t).abs() < 1e-9,
            Op::Ne => (x - t).abs() >= 1e-9,
        };
        if hit {
            return sev;
        }
    }
    Severity::Ok
}

#[derive(Debug, Clone, Default)]
struct KeyState {
    level: Severity,
    pending: Option<(Severity, u32)>,
    started: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EventKind {
    Raise,
    Change,
    Clear,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub kind: EventKind,
    pub prev: Severity,
    pub alert: Alert,
    pub rule_mail: bool,
}

/// Laufzeitzustand: Entprellung je Gerät/Regel/Instanz, Mail-Drosselung, letzte
/// Zählerstände eigener OIDs.
#[derive(Default)]
pub struct Engine {
    states: HashMap<String, KeyState>,
    custom_prev: HashMap<String, (f64, Instant)>,
    mail_last: HashMap<String, Instant>,
    /// offene Alarme, die per E-Mail gemeldet wurden (für die Ende-Meldung)
    mailed_open: HashSet<String>,
    mail_suppressed: u32,
    hour_start: Option<Instant>,
    hour_count: u32,
    pub mail_sent: u64,
    pub mail_suppressed_total: u64,
    pub last_mail: Option<i64>,
    pub last_error: Option<(i64, String)>,
}

impl Engine {
    /// Offene Alarme aus der Datenbank übernehmen (nach einem Neustart).
    pub fn restore(&mut self, open: &[Alert]) {
        for a in open {
            self.states.insert(
                a.akey.clone(),
                KeyState {
                    level: Severity::from_code(a.severity),
                    pending: None,
                    started: a.started,
                },
            );
            self.mailed_open.insert(a.akey.clone());
        }
    }

    pub fn forget_device(&mut self, device_id: &str) {
        let p = format!("{device_id}|");
        self.states.retain(|k, _| !k.starts_with(&p));
        self.custom_prev.retain(|k, _| !k.starts_with(&p));
        self.mailed_open.retain(|k| !k.starts_with(&p));
    }

    /// Wandelt Rohwerte eigener OIDs in Messwerte (Rate aus Zählerdifferenz).
    pub fn custom_values(
        &mut self,
        device_id: &str,
        rules: &[&AlertRule],
        raw: &HashMap<String, Value>,
    ) -> Vec<MetricValue> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let now = Instant::now();
        for r in rules
            .iter()
            .filter(|r| r.metric == "custom" && !r.oid.is_empty())
        {
            if !seen.insert((r.oid.clone(), r.oid_mode)) {
                continue;
            }
            let Some(v) = raw.get(&r.oid) else { continue };
            let mut mv = MetricValue {
                metric: "custom".into(),
                instance: r.oid.clone(),
                label: r.oid.clone(),
                value: None,
                text: None,
            };
            match r.oid_mode {
                OidMode::Text => mv.text = Some(v.to_text()),
                OidMode::Gauge => mv.value = v.as_f64(),
                OidMode::Rate => {
                    let key = format!("{device_id}|{}", r.oid);
                    if let Some(x) = v.as_f64() {
                        if let Some((p, t)) = self.custom_prev.get(&key) {
                            let dt = now.duration_since(*t).as_secs_f64();
                            if dt >= 1.0 && x >= *p {
                                mv.value = Some((x - p) / dt);
                            }
                        }
                        self.custom_prev.insert(key, (x, now));
                    }
                }
            }
            if mv.value.is_some() || mv.text.is_some() {
                out.push(mv);
            }
        }
        out
    }

    /// Wertet die Messwerte eines Geräts aus. `reachable` = Abfrage erfolgreich
    /// (sonst werden nur Erreichbarkeitsregeln ausgewertet, alles andere bleibt).
    pub fn evaluate(
        &mut self,
        s: &AlertSettings,
        d: &Device,
        kind: &str,
        values: &[MetricValue],
        reachable: bool,
        ts: i64,
    ) -> Vec<Event> {
        let rules = applicable(&s.rules, d, kind);
        let mut events = Vec::new();
        let mut touched: HashSet<String> = HashSet::new();
        for rule in &rules {
            if !reachable && rule.metric != "down" {
                // bestehende Zustände dieser Regel unverändert lassen
                let p = format!("{}|{}|", d.id, rule.id);
                touched.extend(self.states.keys().filter(|k| k.starts_with(&p)).cloned());
                continue;
            }
            let inst_filter = rule.instance.trim().to_lowercase();
            let mut present: HashSet<String> = HashSet::new();
            let matching = values.iter().filter(|v| {
                v.metric == rule.metric
                    && (rule.metric != "custom" || v.instance == rule.oid)
                    && (inst_filter.is_empty()
                        || v.label.to_lowercase().contains(&inst_filter)
                        || v.instance.to_lowercase() == inst_filter)
            });
            for v in matching {
                let key = format!("{}|{}|{}", d.id, rule.id, v.instance);
                present.insert(key.clone());
                touched.insert(key.clone());
                if let Some(ev) = self.step(rule, d, &key, Some(v), ts) {
                    events.push(ev);
                }
            }
            // Instanzen ohne aktuellen Wert gelten als „ok“ (entprellt)
            let p = format!("{}|{}|", d.id, rule.id);
            let missing: Vec<String> = self
                .states
                .keys()
                .filter(|k| k.starts_with(&p) && !present.contains(*k))
                .cloned()
                .collect();
            for key in missing {
                touched.insert(key.clone());
                if let Some(ev) = self.step(rule, d, &key, None, ts) {
                    events.push(ev);
                }
            }
        }
        // Zustände von Regeln, die nicht mehr gelten (gelöscht, abgeschaltet, Bereich geändert)
        let p = format!("{}|", d.id);
        let stale: Vec<String> = self
            .states
            .keys()
            .filter(|k| k.starts_with(&p) && !touched.contains(*k))
            .cloned()
            .collect();
        for key in stale {
            if let Some(st) = self.states.remove(&key) {
                if st.level > Severity::Ok {
                    events.push(Event {
                        kind: EventKind::Clear,
                        prev: st.level,
                        rule_mail: false,
                        alert: Alert {
                            akey: key,
                            device_id: d.id.clone(),
                            device_name: d.name.clone(),
                            started: st.started,
                            updated: ts,
                            ended: Some(ts),
                            ..Default::default()
                        },
                    });
                }
            }
        }
        events
    }

    fn step(
        &mut self,
        rule: &AlertRule,
        d: &Device,
        key: &str,
        v: Option<&MetricValue>,
        ts: i64,
    ) -> Option<Event> {
        let st = self.states.entry(key.to_string()).or_default();
        let raw = v.map(|v| level(rule, v, st.level)).unwrap_or(Severity::Ok);
        if raw == st.level {
            st.pending = None;
            if raw == Severity::Ok {
                self.states.remove(key);
            }
            return None;
        }
        let n = match st.pending {
            Some((sev, n)) if sev == raw => n + 1,
            _ => 1,
        };
        if n < rule.polls.max(1) {
            st.pending = Some((raw, n));
            return None;
        }
        let prev = st.level;
        st.level = raw;
        st.pending = None;
        let kind = if prev == Severity::Ok {
            st.started = ts;
            EventKind::Raise
        } else if raw == Severity::Ok {
            EventKind::Clear
        } else {
            EventKind::Change
        };
        let started = st.started;
        let instance = key.rsplit('|').next().unwrap_or("").to_string();
        let unit = if rule.metric == "custom" {
            rule.unit.clone()
        } else {
            metrics::info(&rule.metric)
                .map(|m| m.unit.to_string())
                .unwrap_or_default()
        };
        let threshold = match raw.max(prev) {
            Severity::Critical => rule.crit,
            _ => rule.warn,
        }
        .or(rule.crit);
        let alert = Alert {
            akey: key.to_string(),
            device_id: d.id.clone(),
            device_name: d.name.clone(),
            rule_id: rule.id.clone(),
            metric: if rule.metric == "custom" && !rule.name.is_empty() {
                format!("custom:{}", rule.name)
            } else {
                rule.metric.clone()
            },
            label: v
                .map(|v| v.label.clone())
                .filter(|l| !l.is_empty())
                .unwrap_or(instance.clone()),
            instance,
            severity: raw.code(),
            peak: raw.max(prev).code(),
            value: v.and_then(|v| v.value),
            text: v.and_then(|v| v.text.clone()),
            threshold,
            unit,
            started,
            updated: ts,
            ended: (raw == Severity::Ok).then_some(ts),
            ..Default::default()
        };
        if raw == Severity::Ok {
            self.states.remove(key);
        }
        Some(Event {
            kind,
            prev,
            alert,
            rule_mail: rule.mail,
        })
    }

    /// Wählt die Ereignisse für eine E-Mail aus (Schweregrad, Drosselung, Stundenlimit).
    #[cfg(test)]
    pub fn mail_select(
        &mut self,
        s: &AlertSettings,
        events: &[Event],
        now: Instant,
    ) -> (Vec<Event>, u32) {
        self.mail_select_as(s, events, now, true)
    }

    /// Wie `mail_select`; `owner = false` (Active-Active, Partner ist zuständig): Zustand
    /// für eine spätere Übernahme mitführen (Drosselung, offene gemeldete Alarme), aber
    /// weder das Stundenkontingent verbrauchen noch Meldungen liefern.
    pub fn mail_select_as(
        &mut self,
        s: &AlertSettings,
        events: &[Event],
        now: Instant,
        owner: bool,
    ) -> (Vec<Event>, u32) {
        if self
            .hour_start
            .map(|h| now.duration_since(h) >= Duration::from_secs(3600))
            .unwrap_or(true)
        {
            self.hour_start = Some(now);
            self.hour_count = 0;
        }
        let mut picked = Vec::new();
        for ev in events {
            let sev = Severity::from_code(ev.alert.severity);
            let want = match ev.kind {
                EventKind::Raise => ev.rule_mail && sev >= s.mail_min,
                // nur Verschärfung melden
                EventKind::Change => ev.rule_mail && sev > ev.prev && sev >= s.mail_min,
                EventKind::Clear => s.mail_clear && self.mailed_open.contains(&ev.alert.akey),
            };
            if !want {
                continue;
            }
            let throttled = ev.kind != EventKind::Clear
                && s.throttle_minutes > 0
                && self
                    .mail_last
                    .get(&ev.alert.akey)
                    .map(|t| {
                        now.duration_since(*t) < Duration::from_secs(s.throttle_minutes as u64 * 60)
                    })
                    .unwrap_or(false);
            if throttled {
                self.mail_suppressed += 1;
                self.mail_suppressed_total += 1;
                continue;
            }
            picked.push(ev.clone());
        }
        // beendete Alarme vergessen (auch wenn keine Ende-Mail verschickt wird)
        let cleared: Vec<String> = events
            .iter()
            .filter(|e| e.kind == EventKind::Clear)
            .map(|e| e.alert.akey.clone())
            .collect();
        if picked.is_empty() {
            cleared.iter().for_each(|k| {
                self.mailed_open.remove(k);
            });
            return (picked, 0);
        }
        if owner && s.max_per_hour > 0 && self.hour_count >= s.max_per_hour {
            self.mail_suppressed += picked.len() as u32;
            self.mail_suppressed_total += picked.len() as u64;
            cleared.iter().for_each(|k| {
                self.mailed_open.remove(k);
            });
            return (Vec::new(), 0);
        }
        if owner {
            self.hour_count += 1;
        }
        for ev in &picked {
            if ev.kind != EventKind::Clear {
                self.mail_last.insert(ev.alert.akey.clone(), now);
                self.mailed_open.insert(ev.alert.akey.clone());
            }
        }
        cleared.iter().for_each(|k| {
            self.mailed_open.remove(k);
        });
        if self.mail_last.len() > 8192 {
            self.mail_last
                .retain(|_, t| now.duration_since(*t) < Duration::from_secs(24 * 3600));
        }
        if !owner {
            return (Vec::new(), 0);
        }
        let sup = std::mem::take(&mut self.mail_suppressed);
        (picked, sup)
    }

    /// Aktueller Zustand je Regel/Instanz eines Geräts (für die Anzeige).
    pub fn device_states(&self, device_id: &str) -> HashMap<String, Severity> {
        let p = format!("{device_id}|");
        self.states
            .iter()
            .filter(|(k, _)| k.starts_with(&p))
            .map(|(k, s)| (k[p.len()..].to_string(), s.level))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// E-Mail
// ---------------------------------------------------------------------------

pub fn metric_name(key: &str) -> (&'static str, &'static str) {
    match key {
        "down" => ("Gerät nicht erreichbar", "Device unreachable"),
        "rtt" => ("Antwortzeit", "Response time"),
        "reboot" => ("Neustart erkannt", "Reboot detected"),
        "cpu" => ("CPU-Last", "CPU load"),
        "mem" => ("RAM-Belegung", "Memory usage"),
        "disk" => ("Speicherbelegung", "Storage usage"),
        "temp" => ("Temperatur", "Temperature"),
        "fan" => ("Lüfterausfall", "Fan failure"),
        "psu" => ("Netzteilausfall", "Power supply failure"),
        "if_util" => ("Schnittstellen-Auslastung", "Interface utilisation"),
        "if_errors" => ("Schnittstellenfehler", "Interface errors"),
        "if_discards" => ("Verworfene Pakete", "Discarded packets"),
        "if_mcast" => ("Multicast-Pakete", "Multicast packets"),
        "link_lost" => ("Link verloren", "Link lost"),
        "poe_budget" => ("PoE-Budget", "PoE budget"),
        "poe_fault" => ("PoE-Fehler", "PoE fault"),
        "igmp_querier" => ("Kein IGMP-Querier", "No IGMP querier"),
        "igmp_groups" => ("IGMP-Gruppen", "IGMP groups"),
        "ptp_offset" => ("PTP-Offset", "PTP offset"),
        "ptp_fault" => ("PTP-Status", "PTP state"),
        _ => ("Eigene OID", "Custom OID"),
    }
}

fn fmt_val(a: &Alert) -> String {
    match (a.value, &a.text) {
        (_, Some(t)) if !t.is_empty() => t.clone(),
        (Some(v), _) => {
            let s = if v.abs() >= 100.0 || v.fract() == 0.0 {
                format!("{v:.0}")
            } else {
                format!("{v:.2}")
            };
            format!("{s} {}", a.unit).trim().to_string()
        }
        _ => "–".into(),
    }
}

fn sev_text(code: u8) -> &'static str {
    match code {
        2 => "KRITISCH / CRITICAL",
        1 => "WARNUNG / WARNING",
        _ => "OK",
    }
}

fn clean(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect()
}

/// Betreff und Text einer Alarm-Mail (alle Ereignisse eines Geräts aus einer Abfrage).
pub fn compose(dev: &Device, events: &[Event], suppressed: u32) -> (String, String) {
    let who = format!("{} ({})", dev.name, dev.host);
    let subject = if events.len() == 1 {
        let e = &events[0];
        let (de, _) = metric_name(e.alert.metric.split(':').next().unwrap_or(""));
        let state = if e.kind == EventKind::Clear {
            "OK".to_string()
        } else {
            sev_text(e.alert.severity)
                .split(" / ")
                .next()
                .unwrap_or("")
                .to_string()
        };
        format!("[AV Pilot] {state}: {de} {} - {who}", fmt_val(&e.alert))
    } else {
        let crit = events
            .iter()
            .filter(|e| e.kind != EventKind::Clear && e.alert.severity == 2)
            .count();
        format!(
            "[AV Pilot] {} Alarmmeldungen ({crit} kritisch) - {who}",
            events.len()
        )
    };
    let mut body = String::from("Schwellwert-Alarm / Threshold alert\n\n");
    body.push_str(&format!(
        "Gerät / Device:  {}\nAdresse / Host:  {}\n",
        dev.name, dev.host
    ));
    if !dev.group.is_empty() {
        body.push_str(&format!("Gruppe / Group:  {}\n", dev.group));
    }
    body.push('\n');
    for e in events {
        let base = e.alert.metric.split(':').next().unwrap_or("");
        let (de, en) = metric_name(base);
        let custom = e
            .alert
            .metric
            .strip_prefix("custom:")
            .map(|n| format!(" \"{n}\""))
            .unwrap_or_default();
        let what = match e.kind {
            EventKind::Clear => "BEENDET / CLEARED".to_string(),
            _ => sev_text(e.alert.severity).to_string(),
        };
        body.push_str(&format!("* {what}: {de} / {en}{custom}\n"));
        if !e.alert.label.is_empty() {
            body.push_str(&format!("  Instanz / Instance: {}\n", e.alert.label));
        }
        if e.kind != EventKind::Clear {
            body.push_str(&format!("  Wert / Value: {}", fmt_val(&e.alert)));
            if let Some(t) = e.alert.threshold {
                body.push_str(&format!("  (Schwelle / threshold {t} {})", e.alert.unit));
            }
            body.push('\n');
        }
        body.push_str(&format!("  Seit / Since: {}\n", fmt_time(e.alert.started)));
    }
    if suppressed > 0 {
        body.push_str(&format!(
            "\n{suppressed} weitere Meldungen wurden seit der letzten Mail unterdrückt (Drosselung).\n\
             {suppressed} further notifications were suppressed since the last mail (throttling).\n"
        ));
    }
    body.push_str("\n-- \nAV Pilot · Geräte & Überwachung → Alarme\n");
    (clean(&subject, 200), body)
}

fn fmt_time(ts: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(ts)
        .ok()
        .and_then(|t| {
            t.format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .unwrap_or_else(|| ts.to_string())
}

// ---------------------------------------------------------------------------
// Verarbeitung nach einer Abfrage (aus devices::poll_device)
// ---------------------------------------------------------------------------

/// Speichert Messwerte, wertet Regeln aus, schreibt Alarme und verschickt Mails.
pub async fn process(
    state: &Arc<AppState>,
    dev: &Device,
    values: Vec<MetricValue>,
    reachable: bool,
) {
    let ts = now();
    let settings = state.devices.settings();
    let s = settings.alerts.clone();
    // Verlauf: je Messgröße Maximum bzw. Summe über Instanzen
    let mut agg: Vec<(String, f64)> = Vec::new();
    for v in &values {
        let (Some(x), Some(info)) = (v.value, metrics::info(&v.metric)) else {
            continue;
        };
        if v.metric == "custom" {
            continue;
        }
        match agg.iter_mut().find(|(m, _)| *m == v.metric) {
            Some((_, a)) => *a = if info.agg_max { a.max(x) } else { *a + x },
            None => agg.push((v.metric.clone(), x)),
        }
    }
    {
        let (st, id) = (state.clone(), dev.id.clone());
        let _ =
            tokio::task::spawn_blocking(move || st.devices.db.insert_metrics(&id, ts, &agg)).await;
    }
    if !s.enabled || dev.monitor.mute_until.map(|m| m > ts).unwrap_or(false) {
        return;
    }
    let kind = device_kind(dev);
    let events = {
        let mut eng = state.devices.alerts.lk();
        eng.evaluate(&s, dev, &kind, &values, reachable, ts)
    };
    if events.is_empty() {
        return;
    }
    for e in &events {
        let (de, _) = metric_name(e.alert.metric.split(':').next().unwrap_or(""));
        // ins App-Log (Kategorie „monitoring“, Logviewer filterbar nach alert.*)
        let what = if e.alert.label.is_empty() {
            de.to_string()
        } else {
            format!("{de} {}", e.alert.label)
        };
        let (lvl, ev, msg) = match e.kind {
            EventKind::Clear => (
                crate::applog::Level::Info,
                "alert.clear",
                format!("Alarm beendet: {} ({}) – {what}", dev.name, dev.host),
            ),
            EventKind::Raise => (
                if e.alert.severity >= 2 {
                    crate::applog::Level::Error
                } else {
                    crate::applog::Level::Warn
                },
                "alert.raise",
                format!(
                    "Alarm {}: {} ({}) – {what} = {}",
                    sev_text(e.alert.severity),
                    dev.name,
                    dev.host,
                    fmt_val(&e.alert)
                ),
            ),
            EventKind::Change => (
                if e.alert.severity >= 2 {
                    crate::applog::Level::Error
                } else {
                    crate::applog::Level::Warn
                },
                "alert.change",
                format!(
                    "Alarm jetzt {}: {} ({}) – {what} = {}",
                    sev_text(e.alert.severity),
                    dev.name,
                    dev.host,
                    fmt_val(&e.alert)
                ),
            ),
        };
        crate::applog::app(lvl, "monitoring", ev, &msg, None);
    }
    {
        let (st, evs) = (state.clone(), events.clone());
        let _ = tokio::task::spawn_blocking(move || {
            let db = &st.devices.db;
            for e in &evs {
                match e.kind {
                    EventKind::Raise => {
                        db.alert_open(&e.alert);
                    }
                    EventKind::Change => db.alert_update(
                        &e.alert.akey,
                        e.alert.severity,
                        e.alert.value,
                        e.alert.text.as_deref(),
                        e.alert.threshold,
                        e.alert.updated,
                    ),
                    EventKind::Clear => {
                        db.alert_close(&e.alert.akey, e.alert.value, e.alert.updated)
                    }
                }
            }
        })
        .await;
    }
    // Demo-Geräte (demo.rs): Alarme ja, Benachrichtigungen nie
    if crate::demo::is_demo(&dev.id) {
        return;
    }
    // Zustellung über die Warteschlange (notify.rs): Mail und ggf. zusätzlicher Kanal,
    // mit Wiederholung bei Störungen; Drosselung wie bisher über mail_select
    let mail_cfg = settings.mail.clone();
    let recipients = if s.recipients.is_empty() {
        mail_cfg.recipients.clone()
    } else {
        s.recipients.clone()
    };
    let mail_on =
        s.mail && !mail_cfg.host.is_empty() && !mail_cfg.from.is_empty() && !recipients.is_empty();
    let channels = crate::notify::channels_wanted(state, "alert");
    if !mail_on && !channels {
        return;
    }
    // Active-Active: nur der zuständige Knoten benachrichtigt. Der andere führt den
    // Zustand mit (für eine nahtlose Übernahme), ohne sein Stundenkontingent zu verbrauchen.
    let owner = crate::peer::is_owner(&dev.id);
    let (picked, suppressed) =
        state
            .devices
            .alerts
            .lk()
            .mail_select_as(&s, &events, Instant::now(), owner);
    if picked.is_empty() {
        return;
    }
    let (subject, body) = compose(dev, &picked, suppressed);
    if mail_on {
        crate::notify::mail(state, "alert", &recipients, &subject, &body);
    }
    if channels {
        crate::notify::event(state, "alert", &subject, &body);
    }
}

// ---------------------------------------------------------------------------
// Validierung
// ---------------------------------------------------------------------------

fn clip(s: &str, n: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(n)
        .collect::<String>()
        .trim()
        .to_string()
}

fn valid_oid(o: &str) -> bool {
    let o = o.trim_start_matches('.');
    o.len() <= 128
        && o.split('.').count() >= 2
        && o.split('.')
            .all(|p| !p.is_empty() && p.len() <= 10 && p.chars().all(|c| c.is_ascii_digit()))
}

fn valid_interval(v: u32) -> bool {
    v == 0 || (MIN_INTERVAL..=MAX_INTERVAL).contains(&v)
}

pub fn normalize_group(g: &str) -> String {
    g.split('/')
        .map(|p| clip(p, 60))
        .filter(|p| !p.is_empty())
        .take(8)
        .collect::<Vec<_>>()
        .join("/")
}

/// Prüft und normalisiert die Einstellungen (beim Speichern).
pub fn validate(s: &mut AlertSettings) -> Result<(), String> {
    if s.rules.len() > MAX_RULES {
        return Err(format!("Höchstens {MAX_RULES} Regeln"));
    }
    if s.group_intervals.len() > MAX_GROUP_INTERVALS {
        return Err("Zu viele Gruppen-Intervalle".into());
    }
    if !valid_interval(s.poll_default) {
        return Err(format!(
            "Abfrageintervall: 0 (aus) oder {MIN_INTERVAL}–{MAX_INTERVAL} Sekunden"
        ));
    }
    for g in &mut s.group_intervals {
        g.group = normalize_group(&g.group);
        if g.group.is_empty() {
            return Err("Gruppen-Intervall ohne Gruppe".into());
        }
        if !valid_interval(g.interval) {
            return Err(format!(
                "Abfrageintervall für {}: 0 (aus) oder {MIN_INTERVAL}–{MAX_INTERVAL} Sekunden",
                g.group
            ));
        }
    }
    let mut ids = HashSet::new();
    for r in &mut s.rules {
        r.name = clip(&r.name, 80);
        r.instance = clip(&r.instance, 80);
        r.unit = clip(&r.unit, 16);
        r.text = clip(&r.text, 200);
        r.scope.value = clip(&r.scope.value, 200);
        r.template = clip(&r.template, 32);
        if r.scope.kind == ScopeKind::Group {
            r.scope.value = normalize_group(&r.scope.value);
        }
        if r.id.is_empty() {
            r.id = uuid::Uuid::new_v4().to_string();
        }
        r.id = clip(&r.id, 64);
        if !ids.insert(r.id.clone()) {
            return Err(format!("Doppelte Regel-ID {}", r.id));
        }
        if metrics::info(&r.metric).is_none() {
            return Err(format!("Unbekannte Messgröße: {}", r.metric));
        }
        if r.metric == "custom" {
            r.oid = r.oid.trim().trim_start_matches('.').to_string();
            if !valid_oid(&r.oid) {
                return Err(format!("Ungültige OID: {}", r.oid));
            }
        } else {
            r.oid.clear();
        }
        if r.scope.kind != ScopeKind::All && r.scope.value.is_empty() {
            return Err("Geltungsbereich ohne Auswahl".into());
        }
        if r.scope.kind == ScopeKind::Kind && !KINDS.contains(&r.scope.value.as_str()) {
            return Err(format!("Unbekannter Gerätetyp: {}", r.scope.value));
        }
        let text_rule = r.metric == "custom" && r.oid_mode == OidMode::Text;
        if text_rule {
            if !matches!(r.op, Op::Eq | Op::Ne) {
                r.op = Op::Eq;
            }
        } else {
            for t in [r.warn, r.crit, r.hysteresis].into_iter().flatten() {
                if !t.is_finite() || t.abs() > 1e15 {
                    return Err("Ungültiger Schwellwert".into());
                }
            }
            if r.warn.is_none() && r.crit.is_none() {
                return Err(format!(
                    "Regel {} ohne Schwellwert",
                    if r.name.is_empty() {
                        &r.metric
                    } else {
                        &r.name
                    }
                ));
            }
        }
        r.polls = r.polls.clamp(1, 20);
    }
    s.recipients = s
        .recipients
        .iter()
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
        .collect();
    if s.recipients.len() > 10 {
        return Err("Höchstens 10 Empfänger".into());
    }
    for r in &s.recipients {
        r.parse::<lettre::message::Mailbox>()
            .map_err(|_| format!("Ungültige Empfängeradresse: {r}"))?;
    }
    s.throttle_minutes = s.throttle_minutes.min(1440);
    s.max_per_hour = s.max_per_hour.min(1000);
    if s.mail_min == Severity::Ok {
        s.mail_min = Severity::Warning;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// API
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct AlertQuery {
    /// 1 = nur offene (Standard), 0 = auch beendete
    pub active: Option<u8>,
    pub device: Option<String>,
    pub limit: Option<usize>,
}

/// Quittier-Recht verlangen: Admins oder Mitglieder einer Gruppe mit
/// „Alarme quittieren“ (seit v1.62). Liefert den Benutzernamen.
pub(crate) fn require_ack(
    state: &AppState,
    headers: &axum::http::HeaderMap,
) -> Result<String, ApiError> {
    if state.auth.open_access() {
        return Ok(String::new());
    }
    let au = crate::api::auth_user(state, headers);
    let Some(name) = au.username.clone() else {
        return Err(ApiError::unauthorized("not_authorized"));
    };
    if au.is_admin || state.auth.user_can_ack(&name) {
        Ok(name)
    } else {
        Err(ApiError::forbidden(
            "Keine Berechtigung zum Quittieren von Alarmen",
        ))
    }
}

/// Darf der aktuelle Benutzer Alarme quittieren? (für read_only in den Listen)
pub(crate) fn can_ack(state: &AppState, headers: &axum::http::HeaderMap) -> bool {
    require_ack(state, headers).is_ok()
}

/// Alarme (jeder Angemeldete lesend, wie die Geräteverwaltung).
pub async fn list_alerts(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Query(q): Query<AlertQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::devices::require_viewer(&state, &headers)?;
    let ackable = can_ack(&state, &headers);
    let active = q.active.unwrap_or(1) != 0;
    let limit = q.limit.unwrap_or(300).min(2000);
    let st = state.clone();
    let alerts = tokio::task::spawn_blocking(move || {
        st.devices
            .db
            .list_alerts(active, q.device.as_deref(), limit)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?;
    let open: Vec<&Alert> = alerts.iter().filter(|a| a.ended.is_none()).collect();
    let crit = open.iter().filter(|a| a.severity == 2).count();
    let warn = open.iter().filter(|a| a.severity == 1).count();
    let unacked = open.iter().filter(|a| a.acked_at.is_none()).count();
    Ok(Json(
        json!({ "alerts": alerts, "critical": crit, "warning": warn, "unacked": unacked, "read_only": !ackable }),
    ))
}

/// Anzahl offener Alarme (für das Symbol in der Kopfzeile).
pub async fn alert_summary(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::devices::require_viewer(&state, &headers)?;
    let st = state.clone();
    // Zählen per SQL: auch bei sehr vielen offenen Alarmen schnell und vollständig
    let (crit, warn, unacked, crit_unacked, warn_unacked, newest) =
        tokio::task::spawn_blocking(move || st.devices.db.open_alert_counts())
            .await
            .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({
        "critical": crit,
        "warning": warn,
        "unacked": unacked,
        "critical_unacked": crit_unacked,
        "warning_unacked": warn_unacked,
        "newest": newest
    })))
}

pub async fn ack_alert(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<i64>,
    body: axum::body::Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = require_ack(&state, &headers)?;
    // Optionaler Vermerk {"note": "…"}; ältere Aufrufer senden keinen Inhalt
    let note = ack_note_from(&body);
    let st = state.clone();
    let u = user.clone();
    let n = note.clone();
    let ok =
        tokio::task::spawn_blocking(move || st.devices.db.alert_ack(id, &u, now(), n.as_deref()))
            .await
            .map_err(|e| ApiError::internal(e.into()))?;
    if !ok {
        return Err(ApiError::not_found(
            "Alarm nicht gefunden oder bereits quittiert",
        ));
    }
    let detail = match &note {
        Some(n) => format!("Alarm {id}: {n}"),
        None => format!("Alarm {id}"),
    };
    crate::api::audit_pub(&state, &headers, "alert.ack", &detail);
    if crate::peer::enabled() {
        let st = state.clone();
        if let Ok(Some(akey)) =
            tokio::task::spawn_blocking(move || st.devices.db.alert_akey(id)).await
        {
            crate::peer::forward_ack(akey, user.clone());
        }
    }
    // Quittieren heißt: Gerät sofort erneut prüfen und dann den aktuellen Zustand zeigen
    let st = state.clone();
    let dev = tokio::task::spawn_blocking(move || st.devices.db.alert_device(id))
        .await
        .ok()
        .flatten();
    let rechecked = match dev {
        Some(d) => crate::devices::recheck_after_ack(&state, &d).await,
        None => false,
    };
    Ok(Json(json!({"ok": true, "rechecked": rechecked})))
}

/// Längste erlaubte Notiz beim Quittieren (Zeichen)
pub const ACK_NOTE_MAX: usize = 200;

/// Vermerk aus dem Anfrage-Inhalt lesen: getrimmt, ohne Steuerzeichen, gekürzt; leer = keiner.
fn ack_note_from(body: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let raw = v.get("note")?.as_str()?;
    let clean: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(ACK_NOTE_MAX)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

/// Konfiguration (nur Admins): Einstellungen, Regeln, Katalog, Vorlagen.
pub async fn get_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    let gs = state.devices.settings();
    let groups: Vec<String> = {
        let mut g: Vec<String> = state.devices.list_groups();
        g.sort();
        g
    };
    let eng = state.devices.alerts.lk();
    Ok(Json(json!({
        "settings": gs.alerts,
        "catalog": metrics::CATALOG,
        "templates": templates(),
        "kinds": KINDS,
        "groups": groups,
        "min_interval": MIN_INTERVAL,
        "smtp_configured": !gs.mail.host.is_empty() && !gs.mail.from.is_empty(),
        "trap_recipients": gs.mail.recipients,
        "mail_status": {
            "sent": eng.mail_sent,
            "suppressed": eng.mail_suppressed_total,
            "last_sent": eng.last_mail,
            "last_error": eng.last_error.as_ref().map(|e| e.1.clone()),
            "last_error_at": eng.last_error.as_ref().map(|e| e.0),
        },
    })))
}

pub async fn put_config(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Json(mut inp): Json<AlertSettings>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::api::require_admin_pub(&state, &headers)?;
    inp.initialized = true;
    validate(&mut inp).map_err(ApiError::bad_request)?;
    let was_enabled = state.devices.settings().alerts.enabled;
    let detail = format!(
        "Alarme {} ({} Regeln, Intervall {} s, {} Gruppen-Intervalle, E-Mail {})",
        if inp.enabled { "aktiv" } else { "aus" },
        inp.rules.len(),
        inp.poll_default,
        inp.group_intervals.len(),
        if inp.mail { "an" } else { "aus" }
    );
    let enabled = inp.enabled;
    state
        .devices
        .set_alert_settings(inp)
        .map_err(|e| ApiError::internal(e.into()))?;
    if was_enabled && !enabled {
        // abgeschaltet: offene Alarme beenden
        state.devices.alerts.lk().states.clear();
        let st = state.clone();
        let _ =
            tokio::task::spawn_blocking(move || st.devices.db.alert_close_where(None, now())).await;
    }
    crate::api::audit_pub(&state, &headers, "alert.config", &detail);
    Ok(Json(
        json!({"ok": true, "settings": state.devices.settings().alerts}),
    ))
}

#[derive(Deserialize)]
pub struct MetricsQuery {
    pub hours: Option<i64>,
}

/// Aktuelle Messwerte eines Geräts mit Regelzustand und Verlauf (jeder Angemeldete).
pub async fn device_metrics(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    AxPath(id): AxPath<String>,
    Query(q): Query<MetricsQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    crate::devices::require_viewer(&state, &headers)?;
    let dev = state
        .devices
        .device(&id)
        .ok_or_else(|| ApiError::not_found("Gerät nicht gefunden"))?;
    let gs = state.devices.settings();
    let kind = device_kind(&dev);
    let rules: Vec<AlertRule> = applicable(&gs.alerts.rules, &dev, &kind)
        .into_iter()
        .cloned()
        .collect();
    let (current, at, groups) = state.devices.current_metrics(&id);
    let states = state.devices.alerts.lk().device_states(&id);
    // Zustand je Messwert: Regel + Stufe
    let values: Vec<serde_json::Value> = current
        .iter()
        .map(|v| {
            let rule = rules.iter().find(|r| r.metric == v.metric && (r.metric != "custom" || r.oid == v.instance));
            let sev = rule.and_then(|r| states.get(&format!("{}|{}", r.id, v.instance))).copied().unwrap_or_default();
            json!({ "metric": v.metric, "instance": v.instance, "label": v.label, "value": v.value, "text": v.text,
                    "rule": rule.map(|r| &r.id), "warn": rule.and_then(|r| r.warn), "crit": rule.and_then(|r| r.crit),
                    "op": rule.map(|r| r.op), "severity": sev })
        })
        .collect();
    let hours = q.hours.unwrap_or(24);
    let raw_days = state.devices.retention.raw_days;
    let st = state.clone();
    let series = tokio::task::spawn_blocking(move || {
        st.devices.db.metric_series(&id, hours, now(), raw_days)
    })
    .await
    .map_err(|e| ApiError::internal(e.into()))?
    .map_err(|e| ApiError::internal(e.into()))?;
    Ok(Json(json!({
        "kind": kind,
        "kind_auto": auto_kind(&dev),
        "interval": effective_interval(&dev, &gs.alerts),
        "muted_until": dev.monitor.mute_until,
        "at": at,
        "groups": groups,
        "values": values,
        "rules": rules,
        "series": series,
        "alerts_enabled": gs.alerts.enabled,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alarm_sum_level_ack_only_when_all_acked() {
        let mut a = AlarmSum::default();
        assert_eq!(a.level(), "");
        a.crit = 1;
        a.crit_unacked = 1;
        assert_eq!(a.level(), "crit");
        a.crit_unacked = 0;
        assert_eq!(a.level(), "ack");
        a.warn = 1;
        a.warn_unacked = 1;
        assert_eq!(a.level(), "warn");
        assert_eq!(a.to_json()["unacked"], 1);
    }

    fn dev() -> Device {
        Device {
            id: "d1".into(),
            name: "Switch FOH".into(),
            host: "10.0.0.2".into(),
            group: "Halle 1/FOH".into(),
            ..Default::default()
        }
    }

    fn mv(metric: &str, inst: &str, v: f64) -> MetricValue {
        MetricValue::new(metric, inst, format!("{metric}-{inst}"), v)
    }

    fn settings(rules: Vec<AlertRule>) -> AlertSettings {
        AlertSettings {
            rules,
            initialized: true,
            ..Default::default()
        }
    }

    #[test]
    fn hysteresis_and_debounce() {
        let rule = AlertRule {
            id: "t".into(),
            metric: "temp".into(),
            warn: Some(60.0),
            crit: Some(70.0),
            polls: 2,
            ..Default::default()
        };
        let s = settings(vec![rule]);
        let d = dev();
        let mut e = Engine::default();
        // 1 Abfrage über der Schwelle: noch kein Alarm (Entprellung)
        assert!(e
            .evaluate(&s, &d, "switch", &[mv("temp", "1", 65.0)], true, 1)
            .is_empty());
        let ev = e.evaluate(&s, &d, "switch", &[mv("temp", "1", 66.0)], true, 2);
        assert_eq!(ev.len(), 1);
        assert_eq!((ev[0].kind, ev[0].alert.severity), (EventKind::Raise, 1));
        // knapp unter der Schwelle (Hysterese 3 °C): bleibt Warnung
        assert!(e
            .evaluate(&s, &d, "switch", &[mv("temp", "1", 58.0)], true, 3)
            .is_empty());
        assert!(e
            .evaluate(&s, &d, "switch", &[mv("temp", "1", 58.0)], true, 4)
            .is_empty());
        // Verschärfung auf kritisch
        e.evaluate(&s, &d, "switch", &[mv("temp", "1", 75.0)], true, 5);
        let ev = e.evaluate(&s, &d, "switch", &[mv("temp", "1", 75.0)], true, 6);
        assert_eq!(
            (ev[0].kind, ev[0].alert.severity, ev[0].prev),
            (EventKind::Change, 2, Severity::Warning)
        );
        // ein einzelner Ausreißer nach unten hebt nichts auf
        assert!(e
            .evaluate(&s, &d, "switch", &[mv("temp", "1", 40.0)], true, 7)
            .is_empty());
        assert!(e
            .evaluate(&s, &d, "switch", &[mv("temp", "1", 75.0)], true, 8)
            .is_empty());
        // zweimal unter Schwelle − Hysterese → beendet
        e.evaluate(&s, &d, "switch", &[mv("temp", "1", 50.0)], true, 9);
        let ev = e.evaluate(&s, &d, "switch", &[mv("temp", "1", 50.0)], true, 10);
        assert_eq!(ev[0].kind, EventKind::Clear);
        assert_eq!(ev[0].alert.started, 2);
        assert!(e.device_states("d1").is_empty());
    }

    #[test]
    fn unreachable_device_keeps_other_alerts() {
        let s = settings(vec![
            AlertRule {
                id: "c".into(),
                metric: "cpu".into(),
                warn: Some(80.0),
                polls: 1,
                ..Default::default()
            },
            AlertRule {
                id: "dn".into(),
                metric: "down".into(),
                crit: Some(0.0),
                polls: 1,
                ..Default::default()
            },
        ]);
        let d = dev();
        let mut e = Engine::default();
        assert_eq!(
            e.evaluate(
                &s,
                &d,
                "other",
                &[mv("cpu", "", 90.0), mv("down", "", 0.0)],
                true,
                1
            )
            .len(),
            1
        );
        // nicht erreichbar: nur „down“ wird gemeldet, CPU-Alarm bleibt bestehen
        let ev = e.evaluate(&s, &d, "other", &[mv("down", "", 1.0)], false, 2);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].alert.metric, "down");
        assert_eq!(e.device_states("d1").len(), 2);
    }

    #[test]
    fn scope_override_and_disable() {
        let mut d = dev();
        d.kind = "switch".into();
        let all = AlertRule {
            id: "a".into(),
            metric: "temp".into(),
            warn: Some(60.0),
            ..Default::default()
        };
        let sw = AlertRule {
            id: "s".into(),
            metric: "temp".into(),
            warn: Some(55.0),
            scope: Scope {
                kind: ScopeKind::Kind,
                value: "switch".into(),
            },
            ..Default::default()
        };
        let grp = AlertRule {
            id: "g".into(),
            metric: "temp".into(),
            warn: Some(50.0),
            scope: Scope {
                kind: ScopeKind::Group,
                value: "Halle 1".into(),
            },
            ..Default::default()
        };
        let rules = vec![all.clone(), sw.clone(), grp.clone()];
        let ids = |v: Vec<&AlertRule>| v.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(applicable(&rules, &d, "switch")), vec!["g"]);
        assert_eq!(ids(applicable(&rules[..2], &d, "switch")), vec!["s"]);
        assert_eq!(ids(applicable(&rules[..2], &d, "audio")), vec!["a"]);
        // deaktivierte Geräte-Regel schaltet die Messgröße ab
        let off = AlertRule {
            id: "x".into(),
            enabled: false,
            metric: "temp".into(),
            warn: Some(1.0),
            scope: Scope {
                kind: ScopeKind::Device,
                value: "d1".into(),
            },
            ..Default::default()
        };
        let mut r2 = rules.clone();
        r2.push(off);
        assert!(applicable(&r2, &d, "switch").is_empty());
        // Regel gelöscht → offener Alarm wird beendet
        let mut e = Engine::default();
        let s = settings(vec![AlertRule { polls: 1, ..all }]);
        assert_eq!(
            e.evaluate(&s, &d, "switch", &[mv("temp", "1", 70.0)], true, 1)
                .len(),
            1
        );
        let ev = e.evaluate(
            &settings(vec![]),
            &d,
            "switch",
            &[mv("temp", "1", 70.0)],
            true,
            2,
        );
        assert_eq!(ev[0].kind, EventKind::Clear);
    }

    #[test]
    fn lower_bound_and_text_rules() {
        let lt = AlertRule {
            metric: "igmp_groups".into(),
            op: Op::Lt,
            warn: Some(1.0),
            hysteresis: Some(0.0),
            ..Default::default()
        };
        assert_eq!(
            level(&lt, &mv("igmp_groups", "", 0.0), Severity::Ok),
            Severity::Warning
        );
        assert_eq!(
            level(&lt, &mv("igmp_groups", "", 3.0), Severity::Ok),
            Severity::Ok
        );
        let txt = AlertRule {
            metric: "custom".into(),
            oid_mode: OidMode::Text,
            op: Op::Ne,
            text: "locked".into(),
            severity: Severity::Critical,
            ..Default::default()
        };
        let mut v = MetricValue {
            metric: "custom".into(),
            instance: "1.3.6.1.4.1.1".into(),
            label: String::new(),
            value: None,
            text: Some("locked".into()),
        };
        assert_eq!(level(&txt, &v, Severity::Ok), Severity::Ok);
        v.text = Some("unlocked".into());
        assert_eq!(level(&txt, &v, Severity::Ok), Severity::Critical);
    }

    #[test]
    fn mail_throttling_and_digest() {
        let s = AlertSettings {
            mail: true,
            throttle_minutes: 10,
            max_per_hour: 2,
            ..settings(vec![AlertRule {
                id: "t".into(),
                metric: "temp".into(),
                warn: Some(60.0),
                polls: 1,
                ..Default::default()
            }])
        };
        let d = dev();
        let mut e = Engine::default();
        let t0 = Instant::now();
        let ev = e.evaluate(
            &s,
            &d,
            "x",
            &[mv("temp", "1", 70.0), mv("temp", "2", 70.0)],
            true,
            1,
        );
        let (p, sup) = e.mail_select(&s, &ev, t0);
        assert_eq!((p.len(), sup), (2, 0), "beide Instanzen in einer Mail");
        let (subj, body) = compose(&d, &p, 0);
        assert!(
            subj.contains("2 Alarmmeldungen")
                && body.contains("temp-1")
                && body.contains("Temperatur")
        );
        // Ende wird gemeldet
        let ev = e.evaluate(
            &s,
            &d,
            "x",
            &[mv("temp", "1", 40.0), mv("temp", "2", 70.0)],
            true,
            2,
        );
        let (p, _) = e.mail_select(&s, &ev, t0 + Duration::from_secs(5));
        assert_eq!(p[0].kind, EventKind::Clear);
        // erneutes Auslösen innerhalb der Drosselzeit → unterdrückt
        let ev = e.evaluate(
            &s,
            &d,
            "x",
            &[mv("temp", "1", 70.0), mv("temp", "2", 70.0)],
            true,
            3,
        );
        assert_eq!(ev.len(), 1);
        let (p, _) = e.mail_select(&s, &ev, t0 + Duration::from_secs(60));
        assert!(p.is_empty());
        assert_eq!(e.mail_suppressed_total, 1);
    }

    #[test]
    fn non_owner_keeps_state_but_sends_nothing() {
        let s = AlertSettings {
            mail: true,
            throttle_minutes: 10,
            max_per_hour: 1,
            ..settings(vec![AlertRule {
                id: "t".into(),
                metric: "temp".into(),
                warn: Some(60.0),
                polls: 1,
                ..Default::default()
            }])
        };
        let d = dev();
        let mut e = Engine::default();
        let t0 = Instant::now();
        let ev = e.evaluate(&s, &d, "x", &[mv("temp", "1", 70.0)], true, 1);
        // Partner ist zuständig: keine Mail, kein Stundenkontingent verbraucht
        let (p, _) = e.mail_select_as(&s, &ev, t0, false);
        assert!(p.is_empty());
        assert_eq!(e.hour_count, 0);
        // Übernahme: das Ende des Alarms wird gemeldet, obwohl der Beginn beim Partner lag
        let ev = e.evaluate(&s, &d, "x", &[mv("temp", "1", 40.0)], true, 2);
        let (p, _) = e.mail_select_as(&s, &ev, t0 + Duration::from_secs(5), true);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].kind, EventKind::Clear);
    }

    #[test]
    fn templates_validate_and_kind() {
        let mut s = AlertSettings::default();
        assert!(ensure_defaults(&mut s));
        assert!(s.rules.len() > 30);
        assert!(validate(&mut s).is_ok(), "{:?}", validate(&mut s.clone()));
        assert!(!ensure_defaults(&mut s));
        let mut bad = s.clone();
        bad.rules.push(AlertRule {
            metric: "custom".into(),
            oid: "1.3.x".into(),
            warn: Some(1.0),
            ..Default::default()
        });
        assert!(validate(&mut bad).is_err());
        let mut bad = s.clone();
        bad.poll_default = 5;
        assert!(validate(&mut bad).is_err());
        let mut d = dev();
        d.sys_object_id = Some("1.3.6.1.4.1.4526.100.4.50".into());
        assert_eq!(auto_kind(&d), "switch");
        d.sys_object_id = None;
        d.standards_manual = vec![AvStandard::Dante];
        assert_eq!(auto_kind(&d), "audio");
        d.kind = "dsp".into();
        assert_eq!(device_kind(&d), "dsp");
        // Hersteller-Plattformen: Steuerung bzw. Codec
        let mut c = dev();
        c.standards_manual = vec![AvStandard::Crestron];
        c.model = Some("CP4-R".into());
        assert_eq!(auto_kind(&c), "control");
        c.model = Some("DM-NVX-D30".into());
        assert_eq!(auto_kind(&c), "video");
        c.model = None;
        c.platform = Some(crate::platforms::PlatformInfo {
            role: "control".into(),
            ..Default::default()
        });
        assert_eq!(auto_kind(&c), "control");
        let mut m = dev();
        m.standards_manual = vec![AvStandard::Matrox];
        assert_eq!(auto_kind(&m), "video");
    }

    #[test]
    fn new_templates_added_once() {
        // Installation von v1.40: Vorlagen ohne „control“/„platform“, „server“ gelöscht
        let mut s = AlertSettings {
            initialized: true,
            ..Default::default()
        };
        s.rules = templates()
            .into_iter()
            .filter(|t| !["control", "platform", "server"].contains(&t.key))
            .flat_map(|t| t.rules)
            .collect();
        assert!(add_new_templates(&mut s));
        assert!(s.rules.iter().any(|r| r.template == "control"));
        assert!(s.rules.iter().any(|r| r.template == "platform"));
        assert!(
            !s.rules.iter().any(|r| r.template == "server"),
            "gelöschte Vorlage bleibt gelöscht"
        );
        let n = s.rules.len();
        assert!(!add_new_templates(&mut s));
        assert_eq!(s.rules.len(), n);
        // frische Installation kennt alle Vorlagen schon
        let mut f = AlertSettings::default();
        ensure_defaults(&mut f);
        assert!(!add_new_templates(&mut f));
    }

    #[test]
    fn intervals() {
        let s = AlertSettings {
            poll_default: 300,
            group_intervals: vec![
                GroupInterval {
                    group: "Halle 1".into(),
                    interval: 60,
                },
                GroupInterval {
                    group: "Halle 1/FOH".into(),
                    interval: 30,
                },
            ],
            ..Default::default()
        };
        let mut d = dev();
        d.snmp.poll_inherit = true;
        assert_eq!(effective_interval(&d, &s), 30);
        d.group = "Halle 1/Bühne".into();
        assert_eq!(effective_interval(&d, &s), 60);
        d.group = "Halle 10".into();
        assert_eq!(effective_interval(&d, &s), 300);
        d.snmp.poll_inherit = false;
        d.snmp.poll_interval = 900;
        assert_eq!(effective_interval(&d, &s), 900);
    }
}
