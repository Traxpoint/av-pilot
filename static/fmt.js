/* AV Pilot – gemeinsame Zahlen-, Größen- und Zeitformate (seit v1.90)
 * Hauptoberfläche, Statusanzeige und Einzelfenster zeigen Werte gleich an: Dezimalzeichen und
 * Prozentschreibweise der gewählten Sprache (de „84,3 %“, en „84.3%“), Größen auf Basis 1024
 * mit den passenden Einheiten (KiB, MiB, GiB), Dauern mit den Einheiten aus i18n.js (sb.dur.*).
 * Braucht i18n.js (LANG, t, I18N_STRINGS).
 */
"use strict";

function fmtLang() {
  return typeof LANG === "string" && LANG ? LANG : "en";
}

// Zahl mit höchstens `digits` Nachkommastellen (z. B. 68.58 → „68,6“ auf Deutsch)
function numFmt(v, digits = 1, minDigits = 0) {
  if (v === null || v === undefined || Number.isNaN(Number(v))) return "–";
  return new Intl.NumberFormat(fmtLang(), { maximumFractionDigits: digits, minimumFractionDigits: Math.min(minDigits, digits) }).format(Number(v));
}

// Prozentwert 0–100 in der Schreibweise der Sprache; knapp unter 100 bleibt sichtbar (99,99 % statt 100 %)
function pctFmt(v, digits = 1) {
  if (v === null || v === undefined || Number.isNaN(Number(v))) return "–";
  let d = digits;
  if (v < 100 && v >= 99 && digits < 2) d = 2;
  return new Intl.NumberFormat(fmtLang(), { style: "percent", maximumFractionDigits: d }).format(Number(v) / 100);
}

// Größe in Byte; Basis 1024, daher KiB/MiB/GiB/TiB
function bytesFmt(n) {
  if (n === null || n === undefined || Number.isNaN(Number(n))) return "";
  const u = ["B", "KiB", "MiB", "GiB", "TiB"];
  let i = 0;
  let v = Number(n);
  while (Math.abs(v) >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return numFmt(v, i === 0 ? 0 : 1) + "\u00a0" + u[i];
}

// Größe in MiB (z. B. Einstellungen LOG_MAX_MB = 1024 → „1 GiB“)
function mibFmt(mb) {
  if (mb === null || mb === undefined || mb === "") return "";
  return bytesFmt(Number(mb) * 1024 * 1024);
}

function durTpl(key) {
  const l = fmtLang();
  const s = typeof I18N_STRINGS === "object" ? (I18N_STRINGS[l] && I18N_STRINGS[l][key]) || I18N_STRINGS.en[key] : null;
  return s || "";
}

// Dauer in Sekunden: „45 s“, „12 min“, „3 h 5 min“, „2 d 4 h“ (Einheiten je Sprache, Nullreste entfallen)
function durFmt(sec) {
  sec = Math.max(0, Math.floor(Number(sec) || 0));
  if (sec < 60) return t("sb.dur.s", { n: sec });
  if (sec < 3600) return t("sb.dur.m", { n: Math.floor(sec / 60) });
  const cut = (key, rest) => {
    const tpl = durTpl(key);
    const i = tpl.indexOf(" {", 1);
    return rest || i < 0 ? tpl : tpl.slice(0, i);
  };
  const fill = (tpl, vars) => tpl.replace(/\{(\w+)\}/g, (_, k) => (vars[k] !== undefined ? numFmt(vars[k], 0) : ""));
  if (sec < 86400) {
    const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60);
    return fill(cut("sb.dur.h", m), { h, m });
  }
  const d = Math.floor(sec / 86400), h = Math.floor((sec % 86400) / 3600);
  return fill(cut("sb.dur.d", h), { d, h });
}

// Laufzeit vom Gerät („45d 23:46:35“ aus SNMP sysUpTime) wie jede andere Dauer anzeigen
function uptimeFmt(s) {
  if (s === null || s === undefined || s === "") return "";
  if (typeof s === "number") return durFmt(s);
  const m = String(s).trim().match(/^(?:(\d+)d\s+)?(\d+):(\d{2}):(\d{2})$/);
  if (!m) return String(s);
  return durFmt((+(m[1] || 0)) * 86400 + (+m[2]) * 3600 + (+m[3]) * 60 + (+m[4]));
}

// Messwert mit Einheit: „68,6 °C“, „84,3 %“, „12 ms“
function metricFmt(v, unit) {
  if (v === null || v === undefined) return "–";
  if (unit === "%") return pctFmt(v, 1);
  const a = Math.abs(v);
  const n = a >= 100 || Number.isInteger(v) ? numFmt(v, 0) : numFmt(v, a < 1 ? 3 : 1);
  return n + (unit ? (unit.startsWith("/") ? "" : "\u00a0") + unit : "");
}
