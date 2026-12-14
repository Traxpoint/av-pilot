//! Messwerte per SNMP für Schwellwerte und Alarme (siehe `alerts.rs`).
//!
//! Bei jeder Geräteabfrage werden – zusätzlich zur Systemgruppe – Standard-MIBs
//! und einige Hersteller-MIBs abgefragt, die in AV-Netzen verbreitet sind:
//!
//! - HOST-RESOURCES-MIB: CPU-Last, RAM- und Datenträgerbelegung
//! - UCD-SNMP-MIB / LM-SENSORS-MIB (Linux-basierte AV-Geräte): CPU, RAM, Temperaturen
//! - ENTITY-SENSOR-MIB (RFC 3433): Temperaturen, Lüfter (RPM-Sensoren)
//! - IF-MIB: Auslastung je Schnittstelle, Fehler, Verwerfungen, Multicast-Pakete,
//!   unerwarteter Link-Verlust
//! - POWER-ETHERNET-MIB (RFC 3621): PoE-Budget und PoE-Portfehler (AV-Switches)
//! - IGMP-STD-MIB (RFC 2933): IGMP-Querier vorhanden, Anzahl Multicast-Gruppen
//! - PTPBASE-MIB (RFC 8173): PTP-Offset zum Master, PTP-Portstatus
//!   (AES67/ST 2110/RAVENNA, Boundary Clocks in Switches)
//! - NETGEAR-BOXSERVICES-PRIVATE-MIB (NETGEAR M4250/M4300/M4350): Temperatur,
//!   Lüfter, Netzteile
//! - CISCO-ENVMON-MIB / CISCO-PROCESS-MIB: Temperatur, Lüfter, Netzteile, CPU
//!
//! Nicht unterstützte MIB-Gruppen merkt sich der Collector je Gerät und fragt sie
//! erst nach einer Stunde wieder ab (weniger Last auf den Geräten). Zähler werden
//! zwischen zwei Abfragen in Raten umgerechnet (Überlauf/Neustart werden erkannt).

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::snmp::{self, ClientOpts, Credentials, Value, VarBind};

const MAX_ROWS: usize = 512;
const RETRY_UNSUPPORTED: Duration = Duration::from_secs(3600);
const NAMES_REFRESH: Duration = Duration::from_secs(1800);
/// Link-Verlust wird nur für Schnittstellen gemeldet, die in diesem Zeitraum „up“ waren
const LINK_MEMORY: Duration = Duration::from_secs(24 * 3600);

// IF-MIB
const IF_DESCR: &str = "1.3.6.1.2.1.2.2.1.2";
const IF_TYPE: &str = "1.3.6.1.2.1.2.2.1.3";
const IF_SPEED: &str = "1.3.6.1.2.1.2.2.1.5";
const IF_ADMIN: &str = "1.3.6.1.2.1.2.2.1.7";
const IF_OPER: &str = "1.3.6.1.2.1.2.2.1.8";
const IF_IN_OCT: &str = "1.3.6.1.2.1.2.2.1.10";
const IF_IN_DISC: &str = "1.3.6.1.2.1.2.2.1.13";
const IF_IN_ERR: &str = "1.3.6.1.2.1.2.2.1.14";
const IF_OUT_OCT: &str = "1.3.6.1.2.1.2.2.1.16";
const IF_OUT_DISC: &str = "1.3.6.1.2.1.2.2.1.19";
const IF_OUT_ERR: &str = "1.3.6.1.2.1.2.2.1.20";
const IF_NAME: &str = "1.3.6.1.2.1.31.1.1.1.1";
const IF_HC_IN_OCT: &str = "1.3.6.1.2.1.31.1.1.1.6";
const IF_HC_IN_MCAST: &str = "1.3.6.1.2.1.31.1.1.1.8";
const IF_HC_OUT_OCT: &str = "1.3.6.1.2.1.31.1.1.1.10";
const IF_HIGH_SPEED: &str = "1.3.6.1.2.1.31.1.1.1.15";
const IF_ALIAS: &str = "1.3.6.1.2.1.31.1.1.1.18";
// HOST-RESOURCES-MIB
const HR_PROC_LOAD: &str = "1.3.6.1.2.1.25.3.3.1.2";
const HR_ST_TYPE: &str = "1.3.6.1.2.1.25.2.3.1.2";
const HR_ST_DESCR: &str = "1.3.6.1.2.1.25.2.3.1.3";
const HR_ST_UNITS: &str = "1.3.6.1.2.1.25.2.3.1.4";
const HR_ST_SIZE: &str = "1.3.6.1.2.1.25.2.3.1.5";
const HR_ST_USED: &str = "1.3.6.1.2.1.25.2.3.1.6";
const HR_ST_RAM: &str = "1.3.6.1.2.1.25.2.1.2";
const HR_ST_DISK: &str = "1.3.6.1.2.1.25.2.1.4";
const HR_ST_FLASH: &str = "1.3.6.1.2.1.25.2.1.9";
// UCD-SNMP-MIB / LM-SENSORS-MIB
const UCD_CPU_IDLE: &str = "1.3.6.1.4.1.2021.11.11.0";
const UCD_MEM_TOTAL: &str = "1.3.6.1.4.1.2021.4.5.0";
const UCD_MEM_AVAIL: &str = "1.3.6.1.4.1.2021.4.6.0";
const UCD_MEM_BUFFER: &str = "1.3.6.1.4.1.2021.4.14.0";
const UCD_MEM_CACHED: &str = "1.3.6.1.4.1.2021.4.15.0";
const LM_TEMP_DEV: &str = "1.3.6.1.4.1.2021.13.16.2.1.2";
const LM_TEMP_VAL: &str = "1.3.6.1.4.1.2021.13.16.2.1.3";
// ENTITY-SENSOR-MIB / ENTITY-MIB
const ENT_SENS_TYPE: &str = "1.3.6.1.2.1.99.1.1.1.1";
const ENT_SENS_SCALE: &str = "1.3.6.1.2.1.99.1.1.1.2";
const ENT_SENS_PREC: &str = "1.3.6.1.2.1.99.1.1.1.3";
const ENT_SENS_VALUE: &str = "1.3.6.1.2.1.99.1.1.1.4";
const ENT_SENS_STATUS: &str = "1.3.6.1.2.1.99.1.1.1.5";
const ENT_PHYS_NAME: &str = "1.3.6.1.2.1.47.1.1.1.1.7";
// POWER-ETHERNET-MIB
const PETH_MAIN_POWER: &str = "1.3.6.1.2.1.105.1.3.1.1.2";
const PETH_MAIN_CONSUMPTION: &str = "1.3.6.1.2.1.105.1.3.1.1.4";
const PETH_PORT_DETECT: &str = "1.3.6.1.2.1.105.1.1.1.6";
// IGMP-STD-MIB
const IGMP_IF_STATUS: &str = "1.3.6.1.2.1.85.1.1.1.3";
const IGMP_IF_QUERIER: &str = "1.3.6.1.2.1.85.1.1.1.5";
const IGMP_CACHE_SELF: &str = "1.3.6.1.2.1.85.1.2.1.3";
// PTPBASE-MIB (RFC 8173)
const PTP_OFFSET: &str = "1.3.6.1.2.1.241.1.2.1.1.5";
const PTP_PORT_STATE: &str = "1.3.6.1.2.1.241.1.2.9.1.6";
// NETGEAR-BOXSERVICES-PRIVATE-MIB (FASTPATH: M4250/M4300/M4350 u. a.)
const NG_FAN_STATE: &str = "1.3.6.1.4.1.4526.10.43.1.6.1.3";
const NG_FAN_SPEED: &str = "1.3.6.1.4.1.4526.10.43.1.6.1.4";
const NG_PSU_STATE: &str = "1.3.6.1.4.1.4526.10.43.1.7.1.3";
const NG_TEMP: &str = "1.3.6.1.4.1.4526.10.43.1.8.1.5";
// CISCO-ENVMON-MIB / CISCO-PROCESS-MIB
const CS_TEMP_DESCR: &str = "1.3.6.1.4.1.9.9.13.1.3.1.2";
const CS_TEMP_VAL: &str = "1.3.6.1.4.1.9.9.13.1.3.1.3";
const CS_FAN_DESCR: &str = "1.3.6.1.4.1.9.9.13.1.4.1.2";
const CS_FAN_STATE: &str = "1.3.6.1.4.1.9.9.13.1.4.1.3";
const CS_PSU_DESCR: &str = "1.3.6.1.4.1.9.9.13.1.5.1.2";
const CS_PSU_STATE: &str = "1.3.6.1.4.1.9.9.13.1.5.1.3";
const CS_CPU_5MIN: &str = "1.3.6.1.4.1.9.9.109.1.1.1.1.8";

/// Ein Messwert. `instance` ist leer bei gerätebezogenen Werten, sonst z. B. der
/// ifIndex; `label` ist der Anzeigename (ifName/ifAlias, Sensorname, …).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MetricValue {
    pub metric: String,
    pub instance: String,
    pub label: String,
    pub value: Option<f64>,
    /// Textwert (eigene OIDs mit Text, PTP-Portstatus …)
    pub text: Option<String>,
}

impl MetricValue {
    pub fn new(
        metric: &str,
        instance: impl Into<String>,
        label: impl Into<String>,
        value: f64,
    ) -> Self {
        Self {
            metric: metric.into(),
            instance: instance.into(),
            label: label.into(),
            value: Some(value),
            text: None,
        }
    }
}

/// Beschreibung einer Messgröße (Katalog für UI und Vorlagen)
#[derive(Debug, Clone, Copy, Serialize)]
pub struct MetricInfo {
    pub key: &'static str,
    pub unit: &'static str,
    /// Standard-Hysterese (absolut, in `unit`)
    pub hysteresis: f64,
    /// „fault“-Größen: 1 = Fehler, 0 = ok (Schwellwert > 0)
    pub fault: bool,
    /// Herkunft (MIB) für die Anzeige
    pub source: &'static str,
    /// Aggregat über Instanzen für Verlauf: true = Maximum, false = Summe
    pub agg_max: bool,
}

pub const CATALOG: &[MetricInfo] = &[
    MetricInfo {
        key: "down",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "SNMP/TCP",
        agg_max: true,
    },
    MetricInfo {
        key: "rtt",
        unit: "ms",
        hysteresis: 20.0,
        fault: false,
        source: "SNMP/TCP",
        agg_max: true,
    },
    MetricInfo {
        key: "reboot",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "sysUpTime",
        agg_max: true,
    },
    MetricInfo {
        key: "cpu",
        unit: "%",
        hysteresis: 5.0,
        fault: false,
        source: "HOST-RESOURCES, UCD-SNMP, CISCO-PROCESS",
        agg_max: true,
    },
    MetricInfo {
        key: "mem",
        unit: "%",
        hysteresis: 3.0,
        fault: false,
        source: "HOST-RESOURCES, UCD-SNMP",
        agg_max: true,
    },
    MetricInfo {
        key: "disk",
        unit: "%",
        hysteresis: 2.0,
        fault: false,
        source: "HOST-RESOURCES",
        agg_max: true,
    },
    MetricInfo {
        key: "temp",
        unit: "°C",
        hysteresis: 3.0,
        fault: false,
        source: "ENTITY-SENSOR, LM-SENSORS, NETGEAR, CISCO-ENVMON, Lightware LW3",
        agg_max: true,
    },
    MetricInfo {
        key: "fan",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "ENTITY-SENSOR, NETGEAR, CISCO-ENVMON",
        agg_max: false,
    },
    MetricInfo {
        key: "psu",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "NETGEAR, CISCO-ENVMON",
        agg_max: false,
    },
    MetricInfo {
        key: "if_util",
        unit: "%",
        hysteresis: 5.0,
        fault: false,
        source: "IF-MIB",
        agg_max: true,
    },
    MetricInfo {
        key: "if_errors",
        unit: "/min",
        hysteresis: 2.0,
        fault: false,
        source: "IF-MIB",
        agg_max: false,
    },
    MetricInfo {
        key: "if_discards",
        unit: "/min",
        hysteresis: 5.0,
        fault: false,
        source: "IF-MIB",
        agg_max: false,
    },
    MetricInfo {
        key: "if_mcast",
        unit: "pps",
        hysteresis: 1000.0,
        fault: false,
        source: "IF-MIB",
        agg_max: true,
    },
    MetricInfo {
        key: "link_lost",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "IF-MIB",
        agg_max: false,
    },
    MetricInfo {
        key: "poe_budget",
        unit: "%",
        hysteresis: 3.0,
        fault: false,
        source: "POWER-ETHERNET",
        agg_max: true,
    },
    MetricInfo {
        key: "poe_fault",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "POWER-ETHERNET",
        agg_max: false,
    },
    MetricInfo {
        key: "igmp_querier",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "IGMP-STD",
        agg_max: false,
    },
    MetricInfo {
        key: "igmp_groups",
        unit: "",
        hysteresis: 2.0,
        fault: false,
        source: "IGMP-STD",
        agg_max: true,
    },
    MetricInfo {
        key: "ptp_offset",
        unit: "µs",
        hysteresis: 0.5,
        fault: false,
        source: "PTPBASE (RFC 8173)",
        agg_max: true,
    },
    MetricInfo {
        key: "ptp_fault",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "PTPBASE (RFC 8173)",
        agg_max: false,
    },
    MetricInfo {
        key: "api_down",
        unit: "",
        hysteresis: 0.0,
        fault: true,
        source: "Crestron CIP, SVSI-API, AMX ICSP, Lightware LW3",
        agg_max: true,
    },
    MetricInfo {
        key: "custom",
        unit: "",
        hysteresis: 0.0,
        fault: false,
        source: "OID",
        agg_max: true,
    },
];

pub fn info(key: &str) -> Option<&'static MetricInfo> {
    CATALOG.iter().find(|m| m.key == key)
}

#[derive(Default, Clone)]
struct IfCounters {
    in_oct: u64,
    out_oct: u64,
    hc: bool,
    errors: u64,
    discards: u64,
    mcast: Option<u64>,
}

/// Zustand des Collectors je Gerät (nur im Arbeitsspeicher)
#[derive(Default)]
pub struct DevState {
    last: Option<Instant>,
    uptime: Option<u32>,
    counters: HashMap<String, IfCounters>,
    /// Schnittstellen, die zuletzt „up“ waren (für Link-Verlust)
    seen_up: HashMap<String, Instant>,
    /// Anzeigenamen der Schnittstellen und Zeitpunkt der letzten Aktualisierung
    if_names: HashMap<String, String>,
    if_types: HashMap<String, i64>,
    names_at: Option<Instant>,
    unsupported: HashMap<&'static str, Instant>,
    /// letzte Messwerte (für die Anzeige)
    pub current: Vec<MetricValue>,
    pub current_at: i64,
    /// unterstützte MIB-Gruppen (Anzeige)
    pub groups: Vec<&'static str>,
}

impl DevState {
    fn supported(&self, g: &'static str) -> bool {
        self.unsupported
            .get(g)
            .map(|t| t.elapsed() >= RETRY_UNSUPPORTED)
            .unwrap_or(true)
    }
}

/// Spaltenindex hinter der Spalten-OID ("1.3…10.7" → "7").
fn idx<'a>(oid: &'a str, col: &str) -> Option<&'a str> {
    oid.strip_prefix(col)?.strip_prefix('.')
}

fn col_map(vbs: &[VarBind], col: &str) -> HashMap<String, Value> {
    vbs.iter()
        .filter_map(|(o, v)| idx(o, col).map(|i| (i.to_string(), v.clone())))
        .collect()
}

fn num(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_f64())
}

fn uint(v: Option<&Value>) -> Option<u64> {
    match v? {
        Value::Counter32(c) | Value::Gauge32(c) => Some(*c as u64),
        Value::Counter64(c) => Some(*c),
        Value::Int(i) if *i >= 0 => Some(*i as u64),
        _ => None,
    }
}

fn text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::Str(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        _ => None,
    }
}

/// Differenz zweier Zählerstände mit Überlauf (Counter32) bzw. None bei Reset.
fn delta(new: u64, old: u64, wrap32: bool) -> Option<u64> {
    if new >= old {
        Some(new - old)
    } else if wrap32 && old <= u32::MAX as u64 {
        Some(new + (1u64 << 32) - old)
    } else {
        None
    }
}

/// PtpClockTimeInterval (IEEE 1588: Integer64, Nanosekunden × 2^16) → µs.
pub fn ptp_interval_us(v: &Value) -> Option<f64> {
    let bytes: Vec<u8> = match v {
        Value::Hex(h) | Value::Opaque(h) => h
            .split(':')
            .flat_map(|p| {
                // "aa:bb" oder "aabb"
                (0..p.len() / 2)
                    .filter_map(move |i| u8::from_str_radix(&p[i * 2..i * 2 + 2], 16).ok())
            })
            .collect(),
        Value::Str(s) if s.len() == 8 => s.as_bytes().to_vec(),
        Value::Str(s) => return s.trim().parse::<f64>().ok().map(|ns| ns / 1000.0),
        Value::Int(i) => return Some(*i as f64 / 1000.0),
        _ => return None,
    };
    if bytes.is_empty() || bytes.len() > 8 {
        return None;
    }
    let mut x: i64 = if bytes[0] & 0x80 != 0 { -1 } else { 0 };
    for b in &bytes {
        x = (x << 8) | *b as i64;
    }
    Some(x as f64 / 65536.0 / 1000.0)
}

/// Fragt eine MIB-Gruppe ab; liefert None (und merkt sie als nicht unterstützt),
/// wenn das Gerät sie nicht kennt.
struct Ctx<'a> {
    addr: SocketAddr,
    creds: &'a Credentials,
    opts: &'a ClientOpts,
}

impl Ctx<'_> {
    async fn walk(&self, col: &str, max: usize) -> Vec<VarBind> {
        snmp::walk_bulk(self.addr, self.creds, col, max, self.opts)
            .await
            .unwrap_or_default()
    }
}

/// Wertet eine Geräteabfrage aus: `uptime` aus der Systemgruppe (Neustart-Erkennung).
pub async fn collect(
    addr: SocketAddr,
    creds: &Credentials,
    opts: &ClientOpts,
    st: &mut DevState,
    uptime: Option<u32>,
) -> Vec<MetricValue> {
    let c = Ctx { addr, creds, opts };
    let now = Instant::now();
    let dt = st
        .last
        .map(|t| now.duration_since(t).as_secs_f64())
        .filter(|d| *d >= 1.0);
    let mut out: Vec<MetricValue> = Vec::new();
    let mut groups: Vec<&'static str> = Vec::new();
    // Neustart: sysUpTime kleiner als zuvor → Zähler nicht vergleichbar
    let rebooted = matches!((st.uptime, uptime), (Some(old), Some(new)) if new < old);
    out.push(MetricValue::new(
        "reboot",
        "",
        "",
        if rebooted { 1.0 } else { 0.0 },
    ));
    if rebooted {
        st.counters.clear();
    }
    st.uptime = uptime.or(st.uptime);

    // --- HOST-RESOURCES: CPU, Speicher
    if st.supported("hr") {
        let load = c.walk(HR_PROC_LOAD, 256).await;
        let st_type = c.walk(HR_ST_TYPE, 128).await;
        if load.is_empty() && st_type.is_empty() {
            st.unsupported.insert("hr", now);
        } else {
            groups.push("HOST-RESOURCES-MIB");
            let loads: Vec<f64> = load.iter().filter_map(|(_, v)| v.as_f64()).collect();
            if !loads.is_empty() {
                out.push(MetricValue::new(
                    "cpu",
                    "",
                    "",
                    loads.iter().sum::<f64>() / loads.len() as f64,
                ));
            }
            if !st_type.is_empty() {
                let descr = col_map(&c.walk(HR_ST_DESCR, 128).await, HR_ST_DESCR);
                let units = col_map(&c.walk(HR_ST_UNITS, 128).await, HR_ST_UNITS);
                let size = col_map(&c.walk(HR_ST_SIZE, 128).await, HR_ST_SIZE);
                let used = col_map(&c.walk(HR_ST_USED, 128).await, HR_ST_USED);
                let mut ram_done = false;
                for (oid, v) in &st_type {
                    let Some(i) = idx(oid, HR_ST_TYPE) else {
                        continue;
                    };
                    let Value::Oid(t) = v else { continue };
                    let (Some(sz), Some(us)) = (num(size.get(i)), num(used.get(i))) else {
                        continue;
                    };
                    if sz <= 0.0 {
                        continue;
                    }
                    let _ = units.get(i); // Einheiten kürzen sich bei Prozent heraus
                    let pct = us * 100.0 / sz;
                    let label = text(descr.get(i)).unwrap_or_else(|| i.to_string());
                    if t == HR_ST_RAM && !ram_done {
                        out.push(MetricValue::new("mem", "", label, pct));
                        ram_done = true;
                    } else if (t == HR_ST_DISK || t == HR_ST_FLASH)
                        && !label.starts_with("/run")
                        && !label.starts_with("/dev")
                        && !label.starts_with("/sys")
                    {
                        out.push(MetricValue::new("disk", i, label, pct));
                    }
                }
            }
        }
    }
    // --- UCD-SNMP (Linux): CPU/RAM, falls HOST-RESOURCES nichts liefert
    let has = |out: &Vec<MetricValue>, m: &str| out.iter().any(|v| v.metric == m);
    if (!has(&out, "cpu") || !has(&out, "mem")) && st.supported("ucd") {
        match snmp::get_many(
            addr,
            creds,
            &[
                UCD_CPU_IDLE,
                UCD_MEM_TOTAL,
                UCD_MEM_AVAIL,
                UCD_MEM_BUFFER,
                UCD_MEM_CACHED,
            ],
            opts,
        )
        .await
        {
            Ok(vbs) if !vbs.is_empty() => {
                groups.push("UCD-SNMP-MIB");
                let m: HashMap<&str, f64> = vbs
                    .iter()
                    .filter_map(|(o, v)| v.as_f64().map(|x| (o.as_str(), x)))
                    .collect();
                if !has(&out, "cpu") {
                    if let Some(idle) = m.get(UCD_CPU_IDLE) {
                        out.push(MetricValue::new(
                            "cpu",
                            "",
                            "",
                            (100.0 - idle).clamp(0.0, 100.0),
                        ));
                    }
                }
                if !has(&out, "mem") {
                    if let (Some(total), Some(avail)) = (m.get(UCD_MEM_TOTAL), m.get(UCD_MEM_AVAIL))
                    {
                        if *total > 0.0 {
                            let free = avail
                                + m.get(UCD_MEM_BUFFER).unwrap_or(&0.0)
                                + m.get(UCD_MEM_CACHED).unwrap_or(&0.0);
                            out.push(MetricValue::new(
                                "mem",
                                "",
                                "",
                                ((total - free.min(*total)) * 100.0 / total).clamp(0.0, 100.0),
                            ));
                        }
                    }
                }
            }
            _ => {
                st.unsupported.insert("ucd", now);
            }
        }
    }
    // --- Cisco CPU
    if !has(&out, "cpu") && st.supported("cisco_cpu") {
        let v = c.walk(CS_CPU_5MIN, 16).await;
        if v.is_empty() {
            st.unsupported.insert("cisco_cpu", now);
        } else if let Some(x) = v.iter().filter_map(|(_, v)| v.as_f64()).reduce(f64::max) {
            groups.push("CISCO-PROCESS-MIB");
            out.push(MetricValue::new("cpu", "", "", x));
        }
    }

    // --- Sensoren: ENTITY-SENSOR-MIB
    if st.supported("entsensor") {
        let types = c.walk(ENT_SENS_TYPE, MAX_ROWS).await;
        if types.is_empty() {
            st.unsupported.insert("entsensor", now);
        } else {
            groups.push("ENTITY-SENSOR-MIB");
            let scale = col_map(&c.walk(ENT_SENS_SCALE, MAX_ROWS).await, ENT_SENS_SCALE);
            let prec = col_map(&c.walk(ENT_SENS_PREC, MAX_ROWS).await, ENT_SENS_PREC);
            let value = col_map(&c.walk(ENT_SENS_VALUE, MAX_ROWS).await, ENT_SENS_VALUE);
            let status = col_map(&c.walk(ENT_SENS_STATUS, MAX_ROWS).await, ENT_SENS_STATUS);
            let names = col_map(&c.walk(ENT_PHYS_NAME, MAX_ROWS * 2).await, ENT_PHYS_NAME);
            for (oid, t) in &types {
                let Some(i) = idx(oid, ENT_SENS_TYPE) else {
                    continue;
                };
                let label = text(names.get(i)).unwrap_or_else(|| format!("Sensor {i}"));
                let ok = num(status.get(i)).map(|s| s == 1.0).unwrap_or(true);
                match t.as_f64() {
                    // celsius(8)
                    Some(8.0) if ok => {
                        if let Some(raw) = num(value.get(i)) {
                            let sc = num(scale.get(i)).unwrap_or(9.0);
                            let p = num(prec.get(i)).unwrap_or(0.0);
                            let v = raw * 10f64.powi(3 * (sc as i32 - 9)) / 10f64.powi(p as i32);
                            if v > -60.0 && v < 200.0 {
                                out.push(MetricValue::new("temp", format!("ent.{i}"), label, v));
                            }
                        }
                    }
                    // rpm(10): Lüfter; nonoperational(3) = Fehler
                    Some(10.0) => {
                        let failed = num(status.get(i)) == Some(3.0);
                        let mut mv = MetricValue::new(
                            "fan",
                            format!("ent.{i}"),
                            label,
                            if failed { 1.0 } else { 0.0 },
                        );
                        mv.text = num(value.get(i)).map(|r| format!("{r:.0} RPM"));
                        out.push(mv);
                    }
                    _ => {}
                }
            }
        }
    }
    // --- LM-SENSORS (Linux, Milli-°C)
    if !has(&out, "temp") && st.supported("lmsensors") {
        let vals = c.walk(LM_TEMP_VAL, 64).await;
        if vals.is_empty() {
            st.unsupported.insert("lmsensors", now);
        } else {
            groups.push("LM-SENSORS-MIB");
            let names = col_map(&c.walk(LM_TEMP_DEV, 64).await, LM_TEMP_DEV);
            for (oid, v) in &vals {
                let Some(i) = idx(oid, LM_TEMP_VAL) else {
                    continue;
                };
                if let Some(x) = v.as_f64() {
                    let t = x / 1000.0;
                    if t > -60.0 && t < 200.0 {
                        out.push(MetricValue::new(
                            "temp",
                            format!("lm.{i}"),
                            text(names.get(i)).unwrap_or_else(|| format!("Sensor {i}")),
                            t,
                        ));
                    }
                }
            }
        }
    }
    // --- NETGEAR Box Services (Temperatur, Lüfter, Netzteile)
    if st.supported("netgear") {
        let temps = c.walk(NG_TEMP, 32).await;
        let fans = c.walk(NG_FAN_STATE, 32).await;
        let psus = c.walk(NG_PSU_STATE, 16).await;
        if temps.is_empty() && fans.is_empty() && psus.is_empty() {
            st.unsupported.insert("netgear", now);
        } else {
            groups.push("NETGEAR-BOXSERVICES-PRIVATE-MIB");
            for (oid, v) in &temps {
                if let (Some(i), Some(t)) = (idx(oid, NG_TEMP), v.as_f64()) {
                    if t > -60.0 && t < 200.0 && t != 0.0 {
                        out.push(MetricValue::new(
                            "temp",
                            format!("ng.{i}"),
                            format!("Temp {}", i.replace('.', "/")),
                            t,
                        ));
                    }
                }
            }
            let speeds = col_map(&c.walk(NG_FAN_SPEED, 32).await, NG_FAN_SPEED);
            // Zustände: notpresent(1), operational(2), failed(3), powering(4),
            // nopower(5), notpowering(6), incompatible(7)
            let bad = |s: f64| s == 3.0 || s >= 5.0;
            for (oid, v) in &fans {
                let Some(i) = idx(oid, NG_FAN_STATE) else {
                    continue;
                };
                let Some(s) = v.as_f64() else { continue };
                if s == 1.0 {
                    continue;
                }
                let mut mv = MetricValue::new(
                    "fan",
                    format!("ng.{i}"),
                    format!("Fan {}", i.replace('.', "/")),
                    if bad(s) { 1.0 } else { 0.0 },
                );
                mv.text = text(speeds.get(i)).map(|r| format!("{r} RPM"));
                out.push(mv);
            }
            for (oid, v) in &psus {
                let Some(i) = idx(oid, NG_PSU_STATE) else {
                    continue;
                };
                let Some(s) = v.as_f64() else { continue };
                if s == 1.0 {
                    continue;
                }
                out.push(MetricValue::new(
                    "psu",
                    format!("ng.{i}"),
                    format!("PSU {}", i.replace('.', "/")),
                    if bad(s) { 1.0 } else { 0.0 },
                ));
            }
        }
    }
    // --- Cisco Environment Monitor
    if st.supported("cisco_env") {
        let temps = c.walk(CS_TEMP_VAL, 32).await;
        let fans = c.walk(CS_FAN_STATE, 32).await;
        let psus = c.walk(CS_PSU_STATE, 16).await;
        if temps.is_empty() && fans.is_empty() && psus.is_empty() {
            st.unsupported.insert("cisco_env", now);
        } else {
            groups.push("CISCO-ENVMON-MIB");
            let td = col_map(&c.walk(CS_TEMP_DESCR, 32).await, CS_TEMP_DESCR);
            let fd = col_map(&c.walk(CS_FAN_DESCR, 32).await, CS_FAN_DESCR);
            let pd = col_map(&c.walk(CS_PSU_DESCR, 16).await, CS_PSU_DESCR);
            for (oid, v) in &temps {
                if let (Some(i), Some(t)) = (idx(oid, CS_TEMP_VAL), v.as_f64()) {
                    out.push(MetricValue::new(
                        "temp",
                        format!("cs.{i}"),
                        text(td.get(i)).unwrap_or_else(|| format!("Temp {i}")),
                        t,
                    ));
                }
            }
            // normal(1), warning(2), critical(3), shutdown(4), notPresent(5), notFunctioning(6)
            let bad = |s: f64| s == 3.0 || s == 4.0 || s == 6.0;
            for (list, col, names, metric) in [
                (&fans, CS_FAN_STATE, &fd, "fan"),
                (&psus, CS_PSU_STATE, &pd, "psu"),
            ] {
                for (oid, v) in list.iter() {
                    let (Some(i), Some(s)) = (idx(oid, col), v.as_f64()) else {
                        continue;
                    };
                    if s == 5.0 {
                        continue;
                    }
                    out.push(MetricValue::new(
                        metric,
                        format!("cs.{i}"),
                        text(names.get(i)).unwrap_or_else(|| format!("{metric} {i}")),
                        if bad(s) { 1.0 } else { 0.0 },
                    ));
                }
            }
        }
    }

    // --- IF-MIB: Auslastung, Fehler, Verwerfungen, Multicast, Link-Verlust
    let oper = c.walk(IF_OPER, MAX_ROWS).await;
    if !oper.is_empty() {
        groups.push("IF-MIB");
        if st
            .names_at
            .map(|t| t.elapsed() >= NAMES_REFRESH)
            .unwrap_or(true)
        {
            let names = col_map(&c.walk(IF_NAME, MAX_ROWS).await, IF_NAME);
            let descr = if names.is_empty() {
                col_map(&c.walk(IF_DESCR, MAX_ROWS).await, IF_DESCR)
            } else {
                HashMap::new()
            };
            let alias = col_map(&c.walk(IF_ALIAS, MAX_ROWS).await, IF_ALIAS);
            let types = col_map(&c.walk(IF_TYPE, MAX_ROWS).await, IF_TYPE);
            st.if_names.clear();
            for (oid, _) in &oper {
                let Some(i) = idx(oid, IF_OPER) else { continue };
                let base = text(names.get(i))
                    .or_else(|| text(descr.get(i)))
                    .unwrap_or_else(|| format!("if{i}"));
                let label = match text(alias.get(i)) {
                    Some(a) if a != base => format!("{base} ({a})"),
                    _ => base,
                };
                st.if_names.insert(i.to_string(), label);
            }
            st.if_types = types
                .iter()
                .filter_map(|(k, v)| v.as_f64().map(|t| (k.clone(), t as i64)))
                .collect();
            st.names_at = Some(now);
        }
        let admin = col_map(&c.walk(IF_ADMIN, MAX_ROWS).await, IF_ADMIN);
        let hc_in = col_map(&c.walk(IF_HC_IN_OCT, MAX_ROWS).await, IF_HC_IN_OCT);
        let hc = !hc_in.is_empty();
        let (in_oct, out_oct) = if hc {
            (
                hc_in,
                col_map(&c.walk(IF_HC_OUT_OCT, MAX_ROWS).await, IF_HC_OUT_OCT),
            )
        } else {
            (
                col_map(&c.walk(IF_IN_OCT, MAX_ROWS).await, IF_IN_OCT),
                col_map(&c.walk(IF_OUT_OCT, MAX_ROWS).await, IF_OUT_OCT),
            )
        };
        let high = col_map(&c.walk(IF_HIGH_SPEED, MAX_ROWS).await, IF_HIGH_SPEED);
        let speed = if high.is_empty() {
            col_map(&c.walk(IF_SPEED, MAX_ROWS).await, IF_SPEED)
        } else {
            HashMap::new()
        };
        let in_err = col_map(&c.walk(IF_IN_ERR, MAX_ROWS).await, IF_IN_ERR);
        let out_err = col_map(&c.walk(IF_OUT_ERR, MAX_ROWS).await, IF_OUT_ERR);
        let in_disc = col_map(&c.walk(IF_IN_DISC, MAX_ROWS).await, IF_IN_DISC);
        let out_disc = col_map(&c.walk(IF_OUT_DISC, MAX_ROWS).await, IF_OUT_DISC);
        let mcast = if hc {
            col_map(&c.walk(IF_HC_IN_MCAST, MAX_ROWS).await, IF_HC_IN_MCAST)
        } else {
            HashMap::new()
        };
        let mut counters = HashMap::new();
        for (oid, ov) in &oper {
            let Some(i) = idx(oid, IF_OPER) else { continue };
            // Loopback(24) und andere virtuelle Schnittstellen ohne Bedeutung auslassen
            if matches!(st.if_types.get(i), Some(24)) {
                continue;
            }
            let label = st
                .if_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("if{i}"));
            let up = ov.as_f64() == Some(1.0);
            let admin_up = num(admin.get(i)).map(|a| a == 1.0).unwrap_or(true);
            // Link-Verlust: war innerhalb von 24 h „up“, ist jetzt „down“ und administrativ an
            if up {
                st.seen_up.insert(i.to_string(), now);
            } else if let Some(t) = st.seen_up.get(i).copied() {
                if now.duration_since(t) > LINK_MEMORY || !admin_up {
                    st.seen_up.remove(i);
                }
            }
            if st.seen_up.contains_key(i) || !up {
                let lost = !up && admin_up && st.seen_up.contains_key(i);
                if lost || st.seen_up.contains_key(i) {
                    out.push(MetricValue::new(
                        "link_lost",
                        i,
                        label.clone(),
                        if lost { 1.0 } else { 0.0 },
                    ));
                }
            }
            let cur = IfCounters {
                in_oct: uint(in_oct.get(i)).unwrap_or(0),
                out_oct: uint(out_oct.get(i)).unwrap_or(0),
                hc,
                errors: uint(in_err.get(i)).unwrap_or(0) + uint(out_err.get(i)).unwrap_or(0),
                discards: uint(in_disc.get(i)).unwrap_or(0) + uint(out_disc.get(i)).unwrap_or(0),
                mcast: uint(mcast.get(i)),
            };
            if let (Some(dt), Some(prev)) = (dt, st.counters.get(i)) {
                let bps_speed = num(high.get(i))
                    .map(|m| m * 1e6)
                    .or_else(|| num(speed.get(i)))
                    .unwrap_or(0.0);
                let w = !cur.hc;
                if up && bps_speed > 0.0 {
                    if let (Some(di), Some(do_)) = (
                        delta(cur.in_oct, prev.in_oct, w),
                        delta(cur.out_oct, prev.out_oct, w),
                    ) {
                        let util = (di.max(do_) as f64 * 8.0 / dt) * 100.0 / bps_speed;
                        out.push(MetricValue::new(
                            "if_util",
                            i,
                            label.clone(),
                            util.min(100.0),
                        ));
                    }
                }
                if let Some(d) = delta(cur.errors, prev.errors, true) {
                    out.push(MetricValue::new(
                        "if_errors",
                        i,
                        label.clone(),
                        d as f64 * 60.0 / dt,
                    ));
                }
                if let Some(d) = delta(cur.discards, prev.discards, true) {
                    out.push(MetricValue::new(
                        "if_discards",
                        i,
                        label.clone(),
                        d as f64 * 60.0 / dt,
                    ));
                }
                if let (Some(n), Some(p)) = (cur.mcast, prev.mcast) {
                    if let Some(d) = delta(n, p, false) {
                        out.push(MetricValue::new(
                            "if_mcast",
                            i,
                            label.clone(),
                            d as f64 / dt,
                        ));
                    }
                }
            }
            counters.insert(i.to_string(), cur);
        }
        st.counters = counters;
    }

    // --- PoE (POWER-ETHERNET-MIB)
    if st.supported("poe") {
        let power = c.walk(PETH_MAIN_POWER, 16).await;
        if power.is_empty() {
            st.unsupported.insert("poe", now);
        } else {
            groups.push("POWER-ETHERNET-MIB");
            let cons = col_map(
                &c.walk(PETH_MAIN_CONSUMPTION, 16).await,
                PETH_MAIN_CONSUMPTION,
            );
            for (oid, v) in &power {
                let Some(i) = idx(oid, PETH_MAIN_POWER) else {
                    continue;
                };
                if let (Some(p), Some(u)) = (v.as_f64(), num(cons.get(i))) {
                    if p > 0.0 {
                        let mut mv =
                            MetricValue::new("poe_budget", i, format!("PSE {i}"), u * 100.0 / p);
                        mv.text = Some(format!("{u:.0} / {p:.0} W"));
                        out.push(mv);
                    }
                }
            }
            // fault(4), otherFault(6)
            for (oid, v) in &c.walk(PETH_PORT_DETECT, MAX_ROWS).await {
                let Some(i) = idx(oid, PETH_PORT_DETECT) else {
                    continue;
                };
                let s = v.as_f64().unwrap_or(0.0);
                if s == 4.0 || s == 6.0 {
                    out.push(MetricValue::new(
                        "poe_fault",
                        i,
                        format!("PoE-Port {}", i.replace('.', "/")),
                        1.0,
                    ));
                } else if s == 3.0 {
                    out.push(MetricValue::new(
                        "poe_fault",
                        i,
                        format!("PoE-Port {}", i.replace('.', "/")),
                        0.0,
                    ));
                }
            }
        }
    }
    // --- IGMP (Querier vorhanden? Anzahl Gruppen)
    if st.supported("igmp") {
        let status = c.walk(IGMP_IF_STATUS, 256).await;
        if status.is_empty() {
            st.unsupported.insert("igmp", now);
        } else {
            groups.push("IGMP-STD-MIB");
            let querier = col_map(&c.walk(IGMP_IF_QUERIER, 256).await, IGMP_IF_QUERIER);
            for (oid, v) in &status {
                let Some(i) = idx(oid, IGMP_IF_STATUS) else {
                    continue;
                };
                if v.as_f64() != Some(1.0) {
                    continue;
                }
                let q = match querier.get(i) {
                    Some(Value::Ip(ip)) => ip.clone(),
                    _ => String::new(),
                };
                let none = q.is_empty() || q == "0.0.0.0";
                let label = st
                    .if_names
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("if{i}"));
                let mut mv =
                    MetricValue::new("igmp_querier", i, label, if none { 1.0 } else { 0.0 });
                mv.text = Some(if none { "–".into() } else { q });
                out.push(mv);
            }
            let groups_n = c.walk(IGMP_CACHE_SELF, 2048).await.len();
            out.push(MetricValue::new("igmp_groups", "", "", groups_n as f64));
        }
    }
    // --- PTP (RFC 8173)
    if st.supported("ptp") {
        let offs = c.walk(PTP_OFFSET, 16).await;
        let ports = c.walk(PTP_PORT_STATE, 64).await;
        if offs.is_empty() && ports.is_empty() {
            st.unsupported.insert("ptp", now);
        } else {
            groups.push("PTPBASE-MIB");
            for (oid, v) in &offs {
                let Some(i) = idx(oid, PTP_OFFSET) else {
                    continue;
                };
                if let Some(us) = ptp_interval_us(v) {
                    let mut mv = MetricValue::new(
                        "ptp_offset",
                        i,
                        format!("PTP {}", ptp_label(i)),
                        us.abs(),
                    );
                    mv.text = Some(format!("{us:+.3} µs"));
                    out.push(mv);
                }
            }
            for (oid, v) in &ports {
                let Some(i) = idx(oid, PTP_PORT_STATE) else {
                    continue;
                };
                let s = v.as_f64().unwrap_or(0.0) as i64;
                // faulty(2), listening(4) = kein Master gefunden, uncalibrated(8)
                let fault = matches!(s, 2 | 4 | 8);
                let mut mv = MetricValue::new(
                    "ptp_fault",
                    i,
                    format!("PTP-Port {}", ptp_label(i)),
                    if fault { 1.0 } else { 0.0 },
                );
                mv.text = Some(ptp_state_name(s).into());
                out.push(mv);
            }
        }
    }
    st.last = Some(now);
    st.groups = groups;
    out
}

/// "domain.clocktype.instance[.port]" → "Domain 0 / Port 1"
fn ptp_label(i: &str) -> String {
    let p: Vec<&str> = i.split('.').collect();
    match p.as_slice() {
        [d, _, _, port] => format!("D{d}/P{port}"),
        [d, _, _] => format!("D{d}"),
        _ => i.to_string(),
    }
}

pub fn ptp_state_name(s: i64) -> &'static str {
    match s {
        1 => "initializing",
        2 => "faulty",
        3 => "disabled",
        4 => "listening",
        5 => "preMaster",
        6 => "master",
        7 => "passive",
        8 => "uncalibrated",
        9 => "slave",
        _ => "?",
    }
}

/// Eigene OID abfragen (Regeln vom Typ „custom“): Wert, Rate (Zähler/s) oder Text.
pub async fn collect_custom(
    addr: SocketAddr,
    creds: &Credentials,
    opts: &ClientOpts,
    oids: &HashSet<String>,
) -> HashMap<String, Value> {
    let mut res = HashMap::new();
    let list: Vec<&str> = oids.iter().map(|s| s.as_str()).collect();
    for chunk in list.chunks(16) {
        if let Ok(vbs) = snmp::get_many(addr, creds, chunk, opts).await {
            for (o, v) in vbs {
                res.insert(o, v);
            }
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_delta() {
        assert_eq!(delta(150, 100, true), Some(50));
        assert_eq!(
            delta(10, u32::MAX as u64 - 9, true),
            Some(20),
            "Counter32-Überlauf"
        );
        assert_eq!(delta(10, 1000, false), None, "Counter64-Reset");
    }

    #[test]
    fn ptp_time_interval() {
        // 1500 ns × 2^16 = 98 304 000 = 0x05DC0000
        let v = Value::Hex("00:00:00:00:05:dc:00:00".into());
        assert!((ptp_interval_us(&v).unwrap() - 1.5).abs() < 1e-9);
        // negativ: -2000 ns
        let n = (-2000i64 * 65536).to_be_bytes();
        let h = n
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(":");
        assert!((ptp_interval_us(&Value::Hex(h)).unwrap() + 2.0).abs() < 1e-9);
        assert_eq!(ptp_label("0.1.0.3"), "D0/P3");
    }

    /// Interop gegen net-snmp (manuell, wie snmp::tests::interop_net_snmp):
    /// `SNMP_IT_ADDR=127.0.0.1:16161 cargo test metrics::tests::interop -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn interop_collect() {
        let addr: SocketAddr = crate::appcfg::var("SNMP_IT_ADDR")
            .unwrap_or("127.0.0.1:16161".into())
            .parse()
            .unwrap();
        let opts = ClientOpts::default();
        for creds in [
            Credentials::V2c("public".into()),
            Credentials::V1("public".into()),
            Credentials::V3(crate::snmp::V3Creds {
                user: "u256".into(),
                auth: crate::snmp::AuthProto::Sha256,
                auth_pass: "authpass123".into(),
                privp: crate::snmp::PrivProto::Aes,
                priv_pass: "privpass123".into(),
                context: String::new(),
            }),
        ] {
            // GETBULK-Walk liefert dasselbe wie GETNEXT
            let a = snmp::walk(addr, &creds, IF_DESCR, 64, &opts).await.unwrap();
            let b = snmp::walk_bulk(addr, &creds, IF_DESCR, 64, &opts)
                .await
                .unwrap();
            assert_eq!(a, b);
            let mut st = DevState::default();
            let v1 = collect(addr, &creds, &opts, &mut st, Some(100)).await;
            // CPU fehlt bei Agenten ohne Prozessordaten (z. B. in Sandboxen) – nur RAM ist Pflicht
            assert!(v1.iter().any(|v| v.metric == "mem"), "{v1:?}");
            assert!(
                st.groups.contains(&"IF-MIB") && st.groups.contains(&"HOST-RESOURCES-MIB"),
                "{:?}",
                st.groups
            );
            tokio::time::sleep(Duration::from_millis(1100)).await;
            let v2 = collect(addr, &creds, &opts, &mut st, Some(200)).await;
            assert!(
                v2.iter().any(|v| v.metric == "if_errors"),
                "Raten ab der zweiten Abfrage: {v2:?}"
            );
            // Neustart erkannt (sysUpTime kleiner)
            let v3 = collect(addr, &creds, &opts, &mut st, Some(50)).await;
            assert!(v3
                .iter()
                .any(|v| v.metric == "reboot" && v.value == Some(1.0)));
            eprintln!("{} Werte, Gruppen {:?}", v2.len(), st.groups);
        }
    }

    #[test]
    fn value_parsing() {
        assert_eq!(Value::Str("3200 RPM".into()).as_f64(), Some(3200.0));
        assert_eq!(Value::Str("Temp: 45.5 C".into()).as_f64(), Some(45.5));
        assert_eq!(Value::Gauge32(7).as_f64(), Some(7.0));
        assert!(info("temp").is_some() && info("nope").is_none());
    }
}
