//! Widgets der Statusanzeige (seit v1.79): Katalog, Layout und Daten.
//!
//! - **Layout** = geordnete Liste von Widgets mit Breite (`full` | `wide` | `narrow`)
//!   und optional doppelter Höhe. Gespeichert pro Benutzer am Konto
//!   (`auth.json` → `UiPrefs.status_widgets`) und pro Anzeige-Link
//!   (`status-displays.json` → `Display.widgets`). Ohne eigenes Layout gilt
//!   [`default_layout`] = die bisherige Anzeige (Kennzahlen, Schnittstellen,
//!   Alarme, Geräte).
//! - **Daten**: `GET /api/status/overview?w=<id,id,…>` liefert neben der Übersicht
//!   unter `widgets` die Daten der angefragten Widgets. Teure Auswertungen werden
//!   kurz zwischengespeichert ([`ttl`]); PJLink-Projektoren werden nur abgefragt,
//!   solange jemand das Widget sieht (höchstens einmal pro Minute und Gerät).
//! - **Rechte**: Betriebs-Widgets (Firmware, Systemzustand, Partner, Benachrichtigungen,
//!   Zertifikate) nur für Admins; am Anzeige-Link nur die Widgets, die der Admin für
//!   diesen Link gewählt hat (ohne Wahl: Standard).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::IpAddr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::state::AppState;
use crate::sync::LockExt;

/// Katalog: (ID, nur für Admins)
pub const CATALOG: &[(&str, bool)] = &[
    // bisherige Anzeige
    ("totals", false),
    ("ifaces", false),
    ("alerts", false),
    ("devices", false),
    // Verfügbarkeit und Alarme
    ("avail", false),
    ("timeline", false),
    ("alert_hist", false),
    ("resolved", false),
    ("traps", false),
    ("top_problems", false),
    // Messwerte
    ("temp", false),
    ("poe", false),
    ("bandwidth", false),
    ("ptp", false),
    ("igmp", false),
    ("resources", false),
    // AV
    ("standards", false),
    ("groups", false),
    ("new_devices", false),
    ("projectors", false),
    // Betrieb
    ("maintenance", false),
    ("firmware", true),
    ("health", true),
    ("peer", true),
    ("outbox", true),
    ("certs", true),
];

/// Breiten: ganz, 3/5, 2/5, 1/2, 1/3
pub const SIZES: &[&str] = &["full", "wide", "narrow", "half", "third"];

/// Ein Widget im Layout
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetPref {
    pub id: String,
    #[serde(default = "default_size")]
    pub size: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub tall: bool,
}

fn default_size() -> String {
    "narrow".into()
}
fn is_false(b: &bool) -> bool {
    !*b
}

fn wp(id: &str, size: &str, tall: bool) -> WidgetPref {
    WidgetPref {
        id: id.into(),
        size: size.into(),
        tall,
    }
}

/// Standard = die Anzeige bis v1.78 (Kennzahlen oben, links Schnittstellen und Geräte,
/// rechts die Alarme über beide Zeilen).
pub fn default_layout() -> Vec<WidgetPref> {
    vec![
        wp("totals", "full", false),
        wp("ifaces", "wide", false),
        wp("alerts", "narrow", true),
        wp("devices", "wide", false),
    ]
}

pub fn is_known(id: &str) -> bool {
    CATALOG.iter().any(|(k, _)| *k == id)
}

pub fn is_admin_widget(id: &str) -> bool {
    CATALOG.iter().any(|(k, a)| *k == id && *a)
}

/// Layout prüfen: nur bekannte Widgets, jedes höchstens einmal, gültige Breite.
/// Eine leere Liste bedeutet „Standard“ (None).
pub fn normalize(list: &[WidgetPref]) -> Result<Option<Vec<WidgetPref>>, &'static str> {
    if list.is_empty() {
        return Ok(None);
    }
    if list.len() > CATALOG.len() {
        return Err("invalid_widgets");
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for w in list {
        let id = w.id.trim();
        if !is_known(id) {
            return Err("invalid_widgets");
        }
        if !seen.insert(id.to_string()) {
            continue;
        }
        let size = if SIZES.contains(&w.size.as_str()) {
            w.size.clone()
        } else {
            return Err("invalid_widgets");
        };
        out.push(WidgetPref {
            id: id.to_string(),
            size,
            tall: w.tall,
        });
    }
    Ok(Some(out))
}

// ---------------------------------------------------------------------------
// Zwischenspeicher
// ---------------------------------------------------------------------------

/// Gültigkeit der zwischengespeicherten Daten eines Widgets
fn ttl(id: &str) -> Duration {
    Duration::from_secs(match id {
        "avail" | "top_problems" | "certs" => 300,
        "timeline" | "alert_hist" | "resolved" | "new_devices" => 60,
        _ => 0,
    })
}

type CacheMap = HashMap<String, (Instant, Value)>;
fn cache() -> &'static Mutex<CacheMap> {
    static C: OnceLock<Mutex<CacheMap>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cached(key: &str, id: &str) -> Option<Value> {
    let ttl = ttl(id);
    if ttl.is_zero() {
        return None;
    }
    let c = cache().lk();
    c.get(key)
        .filter(|(t, _)| t.elapsed() < ttl)
        .map(|(_, v)| v.clone())
}

fn store(key: String, id: &str, v: &Value) {
    if ttl(id).is_zero() {
        return;
    }
    let mut c = cache().lk();
    if c.len() > 400 {
        c.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(300));
    }
    c.insert(key, (Instant::now(), v.clone()));
}

// ---------------------------------------------------------------------------
// Daten
// ---------------------------------------------------------------------------

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

const DAY: i64 = 86_400;

/// Sichtbare Geräte (nach dem Schnittstellen-Filter der Anzeige): ID → (Name, Schnittstelle, Zustand)
pub struct Visible {
    pub devs: HashMap<String, (String, String, String)>,
    /// alle Geräte sichtbar (kein Filter)
    pub all: bool,
    /// Stufe je Gerät aus der Übersicht: crit | warn | ack | ok
    pub levels: HashMap<String, String>,
}

impl Visible {
    pub fn from_overview(v: &Value, all: bool) -> Self {
        let mut devs = HashMap::new();
        let mut levels = HashMap::new();
        if let Some(list) = v["devices"].as_array() {
            for d in list {
                if let Some(id) = d["id"].as_str() {
                    levels.insert(
                        id.to_string(),
                        d["level"].as_str().unwrap_or("ok").to_string(),
                    );
                    devs.insert(
                        id.to_string(),
                        (
                            d["name"].as_str().unwrap_or("").to_string(),
                            d["iface"].as_str().unwrap_or("").to_string(),
                            d["state"].as_str().unwrap_or("unknown").to_string(),
                        ),
                    );
                }
            }
        }
        Self { devs, all, levels }
    }
    fn level(&self, id: &str) -> &str {
        self.levels.get(id).map(String::as_str).unwrap_or("ok")
    }
    fn has(&self, id: &str) -> bool {
        self.devs.contains_key(id)
    }
    fn name(&self, id: &str) -> String {
        self.devs.get(id).map(|d| d.0.clone()).unwrap_or_default()
    }
}

fn pct(up: i64, down: i64) -> Option<f64> {
    (up + down > 0).then(|| (up as f64) * 100.0 / ((up + down) as f64))
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

/// Bezeichnung eines AV-Standards (wie in der Hauptoberfläche)
fn std_label(key: &str) -> Option<&'static str> {
    const L: &[(&str, &str)] = &[
        ("ndi", "NDI"),
        ("dante", "Dante"),
        ("aes67", "AES67"),
        ("ravenna", "RAVENNA"),
        ("st2110", "ST 2110"),
        ("nmos", "NMOS"),
        ("ipmx", "IPMX"),
        ("sdvoe", "SDVoE"),
        ("avb", "AVB/Milan"),
        ("qsys", "Q-SYS"),
        ("airplay", "AirPlay"),
        ("sacn", "sACN"),
        ("artnet", "Art-Net"),
        ("rdm", "RDM/RDMnet"),
        ("osc", "OSC"),
        ("kinet", "KiNET"),
        ("manet", "MA-Net"),
        ("crestron", "Crestron"),
        ("amx", "AMX SVSI"),
        ("matrox", "Matrox"),
        ("lightware", "Lightware"),
        ("aes70", "AES70/OCA"),
        ("ptp", "PTP"),
        ("st2022", "ST 2022"),
        ("jpegxs", "JPEG XS"),
        ("srt", "SRT"),
        ("onvif", "ONVIF"),
        ("pjlink", "PJLink"),
        ("visca", "VISCA"),
        ("googlecast", "Google Cast"),
        ("ssdp", "UPnP/SSDP"),
        ("lldp", "LLDP"),
        ("psn", "PSN"),
        ("rtpmidi", "RTP-MIDI"),
        ("emberplus", "Ember+"),
        ("mvr", "MVR-xchange"),
        ("knx", "KNX"),
    ];
    L.iter().find(|(k, _)| *k == key).map(|(_, l)| *l)
}

/// Ausfallzeit aus „down“-Alarmen innerhalb [from, to] (Sekunden) und Anzahl Ausfälle
fn downtime(
    alerts: &[crate::alerts::Alert],
    vis: &Visible,
    from: i64,
    to: i64,
) -> (i64, i64, Vec<i64>) {
    let mut secs = 0;
    let mut n = 0;
    let mut durations = Vec::new();
    for a in alerts
        .iter()
        .filter(|a| a.metric == "down" && vis.has(&a.device_id))
    {
        let end = a.ended.unwrap_or(to);
        let s = a.started.max(from);
        let e = end.min(to);
        if e > s {
            secs += e - s;
            n += 1;
        }
        if let Some(ended) = a.ended {
            if ended >= from {
                durations.push(ended - a.started);
            }
        }
    }
    (secs, n, durations)
}

fn w_avail(state: &AppState, vis: &Visible, alerts30: &[crate::alerts::Alert]) -> Value {
    let t = now();
    let mut periods = Vec::new();
    let mut per_if: BTreeMap<String, [(i64, i64); 2]> = BTreeMap::new();
    for (k, days) in [1i64, 7, 30].iter().enumerate() {
        let counts = state.devices.db.avail_counts(t - days * DAY);
        let (mut up, mut down) = (0, 0);
        for (id, (u, d)) in &counts {
            let Some(dv) = vis.devs.get(id) else {
                continue;
            };
            up += u;
            down += d;
            if k < 2 {
                let e = per_if.entry(dv.1.clone()).or_default();
                e[k].0 += u;
                e[k].1 += d;
            }
        }
        let (secs, n, durs) = downtime(alerts30, vis, t - days * DAY, t);
        let mttr = if durs.is_empty() {
            None
        } else {
            Some(durs.iter().sum::<i64>() / durs.len() as i64)
        };
        periods.push(json!({
            "days": days,
            "pct": pct(up, down).map(|p| round(p, 3)),
            "down_s": secs,
            "outages": n,
            "mttr_s": mttr,
        }));
    }
    let ifs: Vec<Value> = per_if
        .into_iter()
        .map(|(name, c)| {
            json!({
                "iface": name,
                "pct_1d": pct(c[0].0, c[0].1).map(|p| round(p, 3)),
                "pct_7d": pct(c[1].0, c[1].1).map(|p| round(p, 3)),
            })
        })
        .collect();
    json!({ "periods": periods, "ifaces": ifs })
}

fn w_timeline(state: &AppState, vis: &Visible) -> Value {
    const WIDTH: i64 = 1800;
    const N: i64 = 48;
    let t = now();
    let from = t - N * WIDTH;
    let rows = state.devices.db.down_buckets(from, WIDTH);
    let mut per: HashMap<String, Vec<u8>> = HashMap::new();
    let mut down_n: HashMap<String, i64> = HashMap::new();
    for (dev, b, up, down) in rows {
        if !vis.has(&dev) || !(0..N).contains(&b) {
            continue;
        }
        let cells = per
            .entry(dev.clone())
            .or_insert_with(|| vec![0u8; N as usize]);
        // 0 keine Daten, 1 erreichbar, 2 teilweise, 3 nicht erreichbar
        cells[b as usize] = match (up, down) {
            (_, 0) if up > 0 => 1,
            (0, d) if d > 0 => 3,
            (u, d) if u > 0 && d > 0 => 2,
            _ => 0,
        };
        *down_n.entry(dev).or_default() += down;
    }
    let mut list: Vec<(String, Vec<u8>)> = per.into_iter().collect();
    list.sort_by(|a, b| {
        down_n.get(&b.0).cmp(&down_n.get(&a.0)).then_with(|| {
            vis.name(&a.0)
                .to_lowercase()
                .cmp(&vis.name(&b.0).to_lowercase())
        })
    });
    let affected = list.len();
    let rows: Vec<Value> = list
        .into_iter()
        .take(20)
        .map(|(id, cells)| json!({ "id": id, "name": vis.name(&id), "cells": cells }))
        .collect();
    json!({
        "from": from, "width": WIDTH, "buckets": N,
        "rows": rows, "affected": affected, "total": vis.devs.len(),
    })
}

fn w_alert_hist(alerts: &[crate::alerts::Alert], vis: &Visible) -> Value {
    let t = now();
    let from = t - 24 * 3600;
    let start = from - from.rem_euclid(3600) + 3600;
    let mut crit = vec![0i64; 24];
    let mut warn = vec![0i64; 24];
    let (mut n, mut acked, mut open) = (0, 0, 0);
    for a in alerts.iter().filter(|a| vis.has(&a.device_id)) {
        if a.ended.is_none() {
            open += 1;
        }
        if a.started < from {
            continue;
        }
        n += 1;
        if a.acked_at.is_some() {
            acked += 1;
        }
        let k = ((a.started - (start - 3600)) / 3600).clamp(0, 23) as usize;
        if a.severity >= 2 {
            crit[k] += 1;
        } else {
            warn[k] += 1;
        }
    }
    json!({
        "start": start - 3600, "crit": crit, "warn": warn,
        "total": n, "acked": acked, "open": open,
    })
}

fn alert_row(a: &crate::alerts::Alert) -> Value {
    json!({
        "id": a.id, "device_id": a.device_id, "device_name": a.device_name,
        "severity": a.severity.max(a.peak), "metric": a.metric, "label": a.label,
        "started": a.started, "ended": a.ended, "acked_by": a.acked_by,
    })
}

fn w_resolved(alerts: &[crate::alerts::Alert], vis: &Visible) -> Value {
    let mut list: Vec<&crate::alerts::Alert> = alerts
        .iter()
        .filter(|a| a.ended.is_some() && vis.has(&a.device_id))
        .collect();
    list.sort_by_key(|b| std::cmp::Reverse(b.ended));
    json!({ "items": list.iter().take(12).map(|a| alert_row(a)).collect::<Vec<_>>() })
}

fn w_top_problems(alerts: &[crate::alerts::Alert], vis: &Visible) -> Value {
    let t = now();
    let from = t - 7 * DAY;
    #[derive(Default)]
    struct P {
        alerts: i64,
        crit: i64,
        outages: i64,
        down_s: i64,
    }
    let mut per: HashMap<&str, P> = HashMap::new();
    for a in alerts.iter().filter(|a| vis.has(&a.device_id)) {
        let end = a.ended.unwrap_or(t);
        if end < from {
            continue;
        }
        let p = per.entry(a.device_id.as_str()).or_default();
        if a.started >= from {
            p.alerts += 1;
            if a.severity.max(a.peak) >= 2 {
                p.crit += 1;
            }
        }
        if a.metric == "down" {
            p.outages += 1;
            p.down_s += end - a.started.max(from);
        }
    }
    let mut list: Vec<(&str, P)> = per
        .into_iter()
        .filter(|(_, p)| p.alerts + p.outages > 0)
        .collect();
    list.sort_by(|a, b| {
        (b.1.down_s, b.1.crit, b.1.alerts).cmp(&(a.1.down_s, a.1.crit, a.1.alerts))
    });
    let items: Vec<Value> = list
        .iter()
        .take(5)
        .map(|(id, p)| {
            json!({
                "id": id, "name": vis.name(id), "alerts": p.alerts, "crit": p.crit,
                "outages": p.outages, "down_s": p.down_s,
            })
        })
        .collect();
    json!({ "items": items, "days": 7 })
}

fn w_traps(state: &AppState, vis: &Visible) -> Value {
    let list = state.devices.db.list_traps(None, 200);
    let items: Vec<Value> = list
        .iter()
        .filter(|r| match &r.device_id {
            Some(id) => vis.has(id),
            None => vis.all,
        })
        .take(12)
        .map(|r| {
            json!({
                "ts": r.ts, "source": r.source, "device_name": r.device_name,
                "name": r.trap_name.clone().unwrap_or_else(|| r.trap_oid.clone()),
                "verified": r.verified,
            })
        })
        .collect();
    json!({ "items": items })
}

/// aktuelle Messwerte der sichtbaren Geräte für eine Messgröße
fn current_values(
    state: &AppState,
    vis: &Visible,
    metric: &str,
) -> Vec<(String, crate::metrics::MetricValue)> {
    let mut out = Vec::new();
    for id in vis.devs.keys() {
        let (vals, _, _) = state.devices.current_metrics(id);
        for v in vals.into_iter().filter(|v| v.metric == metric) {
            out.push((id.clone(), v));
        }
    }
    out
}

/// offene Alarme (Gerät, Messgröße) → höchste Stufe
fn open_levels(open: &[crate::alerts::Alert]) -> HashMap<(String, String), u8> {
    let mut m: HashMap<(String, String), u8> = HashMap::new();
    for a in open.iter().filter(|a| a.ended.is_none()) {
        let e = m
            .entry((a.device_id.clone(), a.metric.clone()))
            .or_default();
        *e = (*e).max(a.severity);
    }
    m
}

fn metric_top(
    state: &AppState,
    vis: &Visible,
    open: &[crate::alerts::Alert],
    metric: &str,
    per_device_max: bool,
    limit: usize,
) -> Value {
    let lv = open_levels(open);
    let mut vals = current_values(state, vis, metric);
    if per_device_max {
        let mut best: HashMap<String, crate::metrics::MetricValue> = HashMap::new();
        for (id, v) in vals {
            let keep = best
                .get(&id)
                .map(|b| v.value.unwrap_or(f64::MIN) > b.value.unwrap_or(f64::MIN))
                .unwrap_or(true);
            if keep {
                best.insert(id, v);
            }
        }
        vals = best.into_iter().collect();
    }
    vals.retain(|(_, v)| v.value.is_some());
    vals.sort_by(|a, b| {
        b.1.value
            .partial_cmp(&a.1.value)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let count = vals.len();
    let items: Vec<Value> = vals
        .iter()
        .take(limit)
        .map(|(id, v)| {
            json!({
                "id": id, "name": vis.name(id), "label": v.label,
                "value": v.value.map(|x| round(x, 1)),
                "level": lv.get(&(id.clone(), metric.to_string())).copied().unwrap_or(0),
            })
        })
        .collect();
    let unit = crate::metrics::info(metric).map(|i| i.unit).unwrap_or("");
    json!({ "items": items, "count": count, "unit": unit })
}

fn w_ptp(state: &AppState, vis: &Visible) -> Value {
    let mut per: BTreeMap<String, Value> = BTreeMap::new();
    for id in vis.devs.keys() {
        let (vals, _, _) = state.devices.current_metrics(id);
        let offs: Vec<f64> = vals
            .iter()
            .filter(|v| v.metric == "ptp_offset")
            .filter_map(|v| v.value)
            .collect();
        let ports: Vec<(&str, bool)> = vals
            .iter()
            .filter(|v| v.metric == "ptp_fault")
            .map(|v| {
                (
                    v.text.as_deref().unwrap_or(""),
                    v.value.unwrap_or(0.0) > 0.0,
                )
            })
            .collect();
        if offs.is_empty() && ports.is_empty() {
            continue;
        }
        let master = ports.iter().any(|(s, _)| s.eq_ignore_ascii_case("master"));
        let fault = ports.iter().any(|(_, f)| *f);
        let states: Vec<&str> = ports
            .iter()
            .map(|(s, _)| *s)
            .filter(|s| !s.is_empty())
            .collect();
        let off = offs
            .iter()
            .cloned()
            .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
        per.insert(
            format!("{}\u{0}{id}", vis.name(id).to_lowercase()),
            json!({
                "id": id, "name": vis.name(id), "offset_us": off.map(|x| round(x, 3)),
                "master": master, "fault": fault, "states": states,
            }),
        );
    }
    let mut items: Vec<Value> = per.into_values().collect();
    items.sort_by_key(|v| {
        (
            !v["fault"].as_bool().unwrap_or(false),
            !v["master"].as_bool().unwrap_or(false),
        )
    });
    let faults = items
        .iter()
        .filter(|v| v["fault"].as_bool() == Some(true))
        .count();
    let masters: Vec<String> = items
        .iter()
        .filter(|v| v["master"].as_bool() == Some(true))
        .filter_map(|v| v["name"].as_str().map(str::to_string))
        .collect();
    let count = items.len();
    items.truncate(15);
    json!({ "items": items, "count": count, "faults": faults, "masters": masters })
}

fn w_igmp(state: &AppState, vis: &Visible) -> Value {
    let mut items = Vec::new();
    for id in vis.devs.keys() {
        let (vals, _, _) = state.devices.current_metrics(id);
        let q: Vec<&crate::metrics::MetricValue> =
            vals.iter().filter(|v| v.metric == "igmp_querier").collect();
        let groups = vals
            .iter()
            .find(|v| v.metric == "igmp_groups")
            .and_then(|v| v.value);
        if q.is_empty() && groups.is_none() {
            continue;
        }
        let missing: Vec<&str> = q
            .iter()
            .filter(|v| v.value.unwrap_or(0.0) > 0.0)
            .map(|v| v.label.as_str())
            .collect();
        items.push(json!({
            "id": id, "name": vis.name(id), "groups": groups.map(|g| g as i64),
            "vlans": q.len(), "no_querier": missing,
        }));
    }
    items.sort_by(|a, b| {
        let na = a["no_querier"].as_array().map(|x| x.len()).unwrap_or(0);
        let nb = b["no_querier"].as_array().map(|x| x.len()).unwrap_or(0);
        nb.cmp(&na)
            .then_with(|| a["name"].as_str().cmp(&b["name"].as_str()))
    });
    let count = items.len();
    items.truncate(15);
    json!({ "items": items, "count": count })
}

fn w_resources(state: &AppState, vis: &Visible, open: &[crate::alerts::Alert]) -> Value {
    let lv = open_levels(open);
    let mut items = Vec::new();
    for id in vis.devs.keys() {
        let (vals, _, _) = state.devices.current_metrics(id);
        let mx = |m: &str| {
            vals.iter()
                .filter(|v| v.metric == m)
                .filter_map(|v| v.value)
                .fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))))
        };
        let (cpu, mem, disk) = (mx("cpu"), mx("mem"), mx("disk"));
        if cpu.is_none() && mem.is_none() && disk.is_none() {
            continue;
        }
        let top = [cpu, mem, disk]
            .iter()
            .flatten()
            .cloned()
            .fold(0.0, f64::max);
        let level = ["cpu", "mem", "disk"]
            .iter()
            .filter_map(|m| lv.get(&(id.clone(), m.to_string())))
            .max()
            .copied()
            .unwrap_or(0);
        items.push((
            top,
            json!({
                "id": id, "name": vis.name(id),
                "cpu": cpu.map(|x| round(x, 0)), "mem": mem.map(|x| round(x, 0)),
                "disk": disk.map(|x| round(x, 0)), "level": level,
            }),
        ));
    }
    items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let count = items.len();
    json!({ "items": items.into_iter().take(10).map(|x| x.1).collect::<Vec<_>>(), "count": count })
}

fn w_standards(state: &AppState, vis: &Visible, open: &[crate::alerts::Alert]) -> Value {
    let custom: HashMap<String, String> = state
        .devices
        .settings()
        .custom_standards
        .iter()
        .map(|c| {
            (
                format!("{}{}", crate::av::CUSTOM_PREFIX, c.id),
                c.name.clone(),
            )
        })
        .collect();
    // Geräte mit unquittiertem Alarm; nur quittierte zählen gesondert
    let alerting: HashSet<&str> = open
        .iter()
        .filter(|a| a.ended.is_none() && a.acked_at.is_none())
        .map(|a| a.device_id.as_str())
        .collect();
    #[derive(Default)]
    struct C {
        label: String,
        total: i64,
        up: i64,
        down: i64,
        alerting: i64,
        acked: i64,
        rank: i64,
    }
    let mut per: BTreeMap<String, C> = BTreeMap::new();
    for d in state.devices.all().iter().filter(|d| vis.has(&d.id)) {
        let st = vis
            .devs
            .get(&d.id)
            .map(|x| x.2.as_str())
            .unwrap_or("unknown");
        for s in d.standards() {
            let key = s.key().to_string();
            let label = std_label(&key)
                .map(str::to_string)
                .or_else(|| custom.get(&key).cloned())
                .unwrap_or_else(|| key.clone());
            let e = per.entry(key).or_insert_with(|| C {
                label,
                ..Default::default()
            });
            e.total += 1;
            match st {
                "up" => e.up += 1,
                "down" => e.down += 1,
                _ => {}
            }
            if alerting.contains(d.id.as_str()) {
                e.alerting += 1;
            } else if vis.level(&d.id) == "ack" {
                e.acked += 1;
            }
            e.rank = e.rank.max(level_rank(vis.level(&d.id)));
        }
    }
    let mut items: Vec<Value> = per
        .into_iter()
        .map(|(k, c)| {
            json!({
                "key": k, "label": c.label, "total": c.total, "up": c.up, "down": c.down,
                "alerting": c.alerting, "acked": c.acked, "level": rank_level(c.rank),
            })
        })
        .collect();
    items.sort_by(|a, b| {
        b["down"]
            .as_i64()
            .cmp(&a["down"].as_i64())
            .then(b["total"].as_i64().cmp(&a["total"].as_i64()))
    });
    json!({ "items": items })
}

fn w_groups(state: &AppState, vis: &Visible, open: &[crate::alerts::Alert]) -> Value {
    // nur unquittierte Alarme zählen als kritisch/Warnung, quittierte gesondert
    let mut crit: HashMap<&str, i64> = HashMap::new();
    let mut warn: HashMap<&str, i64> = HashMap::new();
    let mut acked: HashMap<&str, i64> = HashMap::new();
    for a in open.iter().filter(|a| a.ended.is_none()) {
        let m = if a.acked_at.is_some() {
            &mut acked
        } else if a.severity >= 2 {
            &mut crit
        } else {
            &mut warn
        };
        *m.entry(a.device_id.as_str()).or_default() += 1;
    }
    // total, up, down, unknown, crit, warn, acked, Stufe (3 crit, 2 warn, 1 ack, 0 ok)
    let mut per: BTreeMap<String, [i64; 8]> = BTreeMap::new();
    for d in state.devices.all().iter().filter(|d| vis.has(&d.id)) {
        let st = vis
            .devs
            .get(&d.id)
            .map(|x| x.2.as_str())
            .unwrap_or("unknown");
        let e = per
            .entry(d.group.trim_matches('/').to_string())
            .or_default();
        e[0] += 1;
        match st {
            "up" => e[1] += 1,
            "down" => e[2] += 1,
            _ => e[3] += 1,
        }
        e[4] += crit.get(d.id.as_str()).copied().unwrap_or(0);
        e[5] += warn.get(d.id.as_str()).copied().unwrap_or(0);
        e[6] += acked.get(d.id.as_str()).copied().unwrap_or(0);
        e[7] = e[7].max(level_rank(vis.level(&d.id)));
    }
    let count = per.len();
    let items: Vec<Value> = per
        .into_iter()
        .take(80)
        .map(|(g, c)| {
            json!({
                "group": g, "total": c[0], "up": c[1], "down": c[2], "unknown": c[3],
                "crit": c[4], "warn": c[5], "acked": c[6], "level": rank_level(c[7]),
            })
        })
        .collect();
    json!({ "items": items, "count": count })
}

fn level_rank(lv: &str) -> i64 {
    match lv {
        "crit" => 3,
        "warn" => 2,
        "ack" => 1,
        _ => 0,
    }
}

fn rank_level(r: i64) -> &'static str {
    ["ok", "ack", "warn", "crit"][r.clamp(0, 3) as usize]
}

fn w_new_devices(state: &AppState, vis: &Visible) -> Value {
    let t = now();
    let mut list: Vec<crate::devices::Device> = state
        .devices
        .all()
        .into_iter()
        .filter(|d| vis.has(&d.id) && d.created >= t - 7 * DAY)
        .collect();
    list.sort_by_key(|b| std::cmp::Reverse(b.created));
    let count = list.len();
    let items: Vec<Value> = list
        .iter()
        .take(12)
        .map(|d| {
            let stds: Vec<String> = d
                .standards()
                .iter()
                .map(|s| std_label(&s.key()).map(str::to_string).unwrap_or_else(|| s.key().to_string()))
                .take(4)
                .collect();
            json!({ "id": d.id, "name": d.name, "host": d.host, "created": d.created, "standards": stds })
        })
        .collect();
    // Trap-Absender, die (noch) kein Gerät sind – nur ohne Schnittstellen-Filter
    let mut unknown: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    if vis.all {
        for r in state.devices.db.list_traps(None, 500) {
            if r.device_id.is_none() && r.ts >= t - DAY {
                let e = unknown.entry(r.source.clone()).or_insert((0, r.ts));
                e.0 += 1;
                e.1 = e.1.max(r.ts);
            }
        }
    }
    let unknown: Vec<Value> = unknown
        .into_iter()
        .take(10)
        .map(|(s, (n, last))| json!({ "source": s, "traps": n, "last": last }))
        .collect();
    json!({ "items": items, "count": count, "days": 7, "unknown": unknown })
}

fn w_maintenance(state: &AppState, vis: &Visible) -> Value {
    let t = now();
    let mut items: Vec<Value> = state
        .devices
        .all()
        .iter()
        .filter(|d| vis.has(&d.id))
        .filter_map(|d| {
            let until = d.monitor.mute_until.filter(|u| *u > t)?;
            Some(json!({ "id": d.id, "name": d.name, "host": d.host, "until": until }))
        })
        .collect();
    items.sort_by_key(|v| v["until"].as_i64());
    json!({ "items": items })
}

fn w_health(state: &AppState) -> Value {
    let checks = crate::health::evaluate(state);
    let items: Vec<Value> = checks
        .iter()
        .map(|c| json!({ "name": c.name, "level": c.level, "detail": c.detail }))
        .collect();
    json!({ "overall": crate::health::overall_pub(&checks), "items": items })
}

fn w_peer() -> Value {
    match crate::peer::status() {
        None => json!({ "enabled": false }),
        Some(p) => {
            let t = now();
            json!({
                "enabled": true, "node": p.node, "peer_host": p.peer_host, "peer_node": p.peer_node,
                "peer_version": p.peer_version, "peer_health": p.peer_health,
                "last_seen": p.last_seen, "age_s": p.last_seen.map(|s| t - s),
                "leaving": p.leaving_since.is_some(), "clock_offset_s": p.clock_offset_s,
                "last_error": p.last_error.map(|(ts, e)| json!({ "ts": ts, "text": e })),
                "last_sync": p.last_sync,
            })
        }
    }
}

fn w_outbox(state: &AppState) -> Value {
    let (o, _) = state.devices.db.quick_stats();
    json!(o)
}

fn w_certs(state: &AppState) -> Value {
    let t = now();
    let m = crate::ca::load(&state.data_dir);
    if !m.exists() {
        return json!({ "ca": false, "items": [] });
    }
    let mut items = Vec::new();
    for (what, c) in [("root", &m.root), ("intermediate", &m.intermediate)] {
        if let Some(c) = c {
            items.push(json!({ "kind": what, "name": c.subject, "not_after": c.not_after, "days": (c.not_after - t).div_euclid(DAY) }));
        }
    }
    let mut issued: Vec<&crate::ca::Issued> = m
        .issued
        .iter()
        .filter(|i| {
            i.revoked_at.is_none() && i.not_after - t < 60 * DAY && i.not_after > t - 30 * DAY
        })
        .collect();
    issued.sort_by_key(|i| i.not_after);
    for i in issued.iter().take(15) {
        items.push(json!({
            "kind": if i.source == "app" { "app" } else { "issued" },
            "name": i.common_name, "not_after": i.not_after, "days": (i.not_after - t).div_euclid(DAY),
        }));
    }
    let valid = m
        .issued
        .iter()
        .filter(|i| i.revoked_at.is_none() && i.not_after > t)
        .count();
    json!({ "ca": true, "items": items, "valid": valid })
}

fn w_firmware() -> Value {
    json!({ "items": crate::fwjobs::board_jobs(now(), 2 * DAY) })
}

// ---------------------------------------------------------------- PJLink

type PjCache = HashMap<String, (Instant, crate::avmore::PjStatus)>;
fn pj_cache() -> &'static Mutex<PjCache> {
    static C: OnceLock<Mutex<PjCache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
const PJ_EVERY: Duration = Duration::from_secs(60);
const PJ_MAX: usize = 64;

/// Simulierte Werte für Demo-Geräte (deterministisch aus der ID)
fn pj_demo(id: &str) -> crate::avmore::PjStatus {
    let h = id
        .bytes()
        .fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let mut errors = [0u8; 6];
    if h % 5 == 0 {
        errors[1] = 1;
    }
    crate::avmore::PjStatus {
        reach: "ok",
        power: Some(if h % 4 == 0 { 0 } else { 1 }),
        lamp_hours: Some(200 + h % 4000),
        errors: Some(errors),
        input: Some(if h % 2 == 0 { "31".into() } else { "32".into() }),
    }
}

async fn w_projectors(state: &AppState, vis: &Visible) -> Value {
    let devs: Vec<crate::devices::Device> = state
        .devices
        .all()
        .into_iter()
        .filter(|d| vis.has(&d.id) && d.standards().contains(&crate::av::AvStandard::Pjlink))
        .take(PJ_MAX)
        .collect();
    // fällige Abfragen parallel (nur echte Geräte)
    let due: Vec<(String, IpAddr)> = {
        let c = pj_cache().lk();
        devs.iter()
            .filter(|d| !crate::demo::is_demo(&d.id))
            .filter(|d| {
                c.get(&d.id)
                    .map(|(t, _)| t.elapsed() >= PJ_EVERY)
                    .unwrap_or(true)
            })
            .filter_map(|d| {
                d.host
                    .trim()
                    .parse::<IpAddr>()
                    .ok()
                    .map(|ip| (d.id.clone(), ip))
            })
            .collect()
    };
    if !due.is_empty() {
        let futs = due
            .into_iter()
            .map(|(id, ip)| async move { (id, crate::avmore::pjlink_status(ip).await) });
        let res = futures_util::future::join_all(futs).await;
        let mut c = pj_cache().lk();
        for (id, st) in res {
            c.insert(id, (Instant::now(), st));
        }
    }
    let c = pj_cache().lk();
    let mut items: Vec<Value> = devs
        .iter()
        .map(|d| {
            let st = if crate::demo::is_demo(&d.id) {
                Some(pj_demo(&d.id))
            } else {
                c.get(&d.id).map(|(_, s)| s.clone())
            };
            json!({
                "id": d.id, "name": d.name, "host": d.host,
                "status": st, "state": vis.devs.get(&d.id).map(|x| x.2.clone()),
            })
        })
        .collect();
    items.sort_by(|a, b| {
        a["name"]
            .as_str()
            .map(str::to_lowercase)
            .cmp(&b["name"].as_str().map(str::to_lowercase))
    });
    json!({ "items": items })
}

/// Daten der angefragten Widgets. `ids` ist bereits auf erlaubte Widgets beschränkt.
pub async fn build(
    state: std::sync::Arc<AppState>,
    ids: Vec<String>,
    vis: Visible,
    open: Vec<crate::alerts::Alert>,
    filter_key: String,
) -> Value {
    let mut out = serde_json::Map::new();
    let mut todo = Vec::new();
    for id in ids {
        match cached(&format!("{id}|{filter_key}"), &id) {
            Some(v) => {
                out.insert(id, v);
            }
            None => todo.push(id),
        }
    }
    let need_pj = todo.iter().any(|i| i == "projectors");
    let vis = std::sync::Arc::new(vis);
    let st = state.clone();
    let v2 = vis.clone();
    let fk = filter_key.clone();
    let todo2: Vec<String> = todo
        .iter()
        .filter(|i| *i != "projectors")
        .cloned()
        .collect();
    let computed = tokio::task::spawn_blocking(move || {
        let needs_hist = todo2.iter().any(|i| {
            matches!(
                i.as_str(),
                "avail" | "alert_hist" | "resolved" | "top_problems"
            )
        });
        let hist = if needs_hist {
            st.devices.db.alerts_since(now() - 30 * DAY, 20_000)
        } else {
            Vec::new()
        };
        let mut res = Vec::new();
        for id in todo2 {
            let v = match id.as_str() {
                "avail" => w_avail(&st, &v2, &hist),
                "timeline" => w_timeline(&st, &v2),
                "alert_hist" => w_alert_hist(&hist, &v2),
                "resolved" => w_resolved(&hist, &v2),
                "top_problems" => w_top_problems(&hist, &v2),
                "traps" => w_traps(&st, &v2),
                "temp" => metric_top(&st, &v2, &open, "temp", true, 12),
                "poe" => metric_top(&st, &v2, &open, "poe_budget", false, 12),
                "bandwidth" => metric_top(&st, &v2, &open, "if_util", false, 12),
                "ptp" => w_ptp(&st, &v2),
                "igmp" => w_igmp(&st, &v2),
                "resources" => w_resources(&st, &v2, &open),
                "standards" => w_standards(&st, &v2, &open),
                "groups" => w_groups(&st, &v2, &open),
                "new_devices" => w_new_devices(&st, &v2),
                "maintenance" => w_maintenance(&st, &v2),
                "firmware" => w_firmware(),
                "health" => w_health(&st),
                "peer" => w_peer(),
                "outbox" => w_outbox(&st),
                "certs" => w_certs(&st),
                // bisherige Anzeige: Daten stehen in der Übersicht
                _ => continue,
            };
            store(format!("{id}|{fk}"), &id, &v);
            res.push((id, v));
        }
        res
    })
    .await
    .unwrap_or_default();
    for (id, v) in computed {
        out.insert(id, v);
    }
    if need_pj {
        out.insert("projectors".into(), w_projectors(&state, &vis).await);
    }
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_is_valid_and_known() {
        let d = default_layout();
        assert_eq!(normalize(&d).unwrap(), Some(d.clone()));
        assert!(d.iter().all(|w| is_known(&w.id) && !is_admin_widget(&w.id)));
    }

    #[test]
    fn normalize_rejects_unknown_and_dedups() {
        assert_eq!(normalize(&[]).unwrap(), None);
        assert!(normalize(&[wp("nope", "full", false)]).is_err());
        assert!(normalize(&[wp("temp", "huge", false)]).is_err());
        let n = normalize(&[
            wp("temp", "wide", true),
            wp("temp", "full", false),
            wp("ptp", "narrow", false),
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            n,
            vec![wp("temp", "wide", true), wp("ptp", "narrow", false)]
        );
    }

    #[test]
    fn admin_widgets() {
        for id in ["firmware", "health", "peer", "outbox", "certs"] {
            assert!(is_admin_widget(id), "{id}");
        }
        assert!(!is_admin_widget("temp"));
    }

    #[test]
    fn pjlink_erst_parse() {
        assert_eq!(
            crate::avmore::parse_pjlink_erst("000120"),
            Some([0, 0, 0, 1, 2, 0])
        );
        assert_eq!(crate::avmore::parse_pjlink_erst("00x000"), None);
        assert_eq!(crate::avmore::parse_pjlink_erst("00"), None);
    }

    #[test]
    fn alert_hist_buckets() {
        let t = now();
        let mk = |started: i64, sev: u8, acked: bool| crate::alerts::Alert {
            device_id: "d1".into(),
            severity: sev,
            started,
            acked_at: acked.then_some(started),
            ack_note: None,
            ..Default::default()
        };
        let mut devs = HashMap::new();
        devs.insert(
            "d1".to_string(),
            ("A".to_string(), String::new(), "up".to_string()),
        );
        let vis = Visible {
            devs,
            all: true,
            levels: HashMap::new(),
        };
        let v = w_alert_hist(
            &[
                mk(t - 60, 2, false),
                mk(t - 3 * 3600, 1, true),
                mk(t - 3 * DAY, 2, false),
            ],
            &vis,
        );
        assert_eq!(v["total"], 2);
        assert_eq!(v["acked"], 1);
        assert_eq!(
            v["crit"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap())
                .sum::<i64>(),
            1
        );
        assert_eq!(
            v["warn"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_i64().unwrap())
                .sum::<i64>(),
            1
        );
        assert_eq!(v["crit"][23], 1);
    }
}
