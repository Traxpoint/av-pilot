/* AV Pilot – Statusanzeige (/status), siehe src/statusboard.rs.
 * Zugang: Anzeige-Link (#key=… → localStorage avpilot_display_key, Header X-Display-Key)
 * oder die Sitzung der Hauptoberfläche (localStorage avpilot_token).
 * Quittieren: mit Sitzung direkt (Recht „Alarme quittieren“), am Anzeige-Link nach kurzer
 * persönlicher Anmeldung – das Token bleibt nur im Speicher, Abmeldung nach 2 min ohne Aktivität.
 */
"use strict";

const SB = {
  key: "",
  token: localStorage.getItem("avpilot_token") || "",
  ackToken: "",
  ackUser: "",
  ackUntil: 0,
  data: null,
  lastOk: 0,
  failedSince: 0,
  paused: false,
  filter: localStorage.getItem("avpilot_sb_filter") || null,
  onlyProblems: localStorage.getItem("avpilot_sb_problems") === "1",
  scale: parseFloat(localStorage.getItem("avpilot_sb_scale") || "1") || 1,
  theme: localStorage.getItem("avpilot_sb_theme") || "dark",
  timer: null,
  knownCrit: null,
  pendingAck: null,
  layout: null,
  layoutSig: "",
  refetched: false,
};
const REFRESH_MS = 10000;
const ACK_IDLE_S = 120;
const THEMES = ["dark", "light", "contrast"];

const $ = (s) => document.querySelector(s);
function esc(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}
const nf = new Intl.NumberFormat(LANG);
const nowS = () => Math.floor(Date.now() / 1000);

function fmtDur(sec) {
  sec = Math.max(0, Math.floor(sec));
  if (sec < 60) return t("sb.dur.s", { n: sec });
  if (sec < 3600) return t("sb.dur.m", { n: Math.floor(sec / 60) });
  if (sec < 86400) return t("sb.dur.h", { h: Math.floor(sec / 3600), m: Math.floor((sec % 3600) / 60) });
  return t("sb.dur.d", { d: Math.floor(sec / 86400), h: Math.floor((sec % 86400) / 3600) });
}
function fmtTime(ts) {
  return new Date(ts * 1000).toLocaleString(LANG, { dateStyle: "short", timeStyle: "short" });
}
function fmtSpeed(mbit) {
  if (!mbit) return "";
  return mbit >= 1000 ? t("sb.speed.g", { n: nf.format(mbit / 1000) }) : t("sb.speed.m", { n: nf.format(mbit) });
}

// Zustand → Klasse, Symbol, Text (nie nur Farbe)
const LEVEL = {
  crit: ["lv-crit", "circle-x", "sb.lv.crit"],
  warn: ["lv-warn", "triangle-alert", "sb.lv.warn"],
  ok: ["lv-ok", "circle-check", "sb.lv.ok"],
  // alle offenen Alarme quittiert: blau, der Zustand des Geräts bleibt daneben sichtbar
  ack: ["lv-ack", "check-check", "sb.lv.ack"],
  idle: ["lv-idle", "minus", "sb.lv.idle"],
};
function devLevel(d) {
  if (d.level) return d.level; // Server: crit | warn | ack | ok
  if (d.state === "down" || d.crit > 0) return "crit";
  if (d.warn > 0 || d.state !== "up" || d.stale) return "warn";
  return "ok";
}
function devStateText(d) {
  if (d.state === "down") return ["circle-x", t("sb.dev.down")];
  if (d.state !== "up") return ["circle-help", t("sb.dev.unknown")];
  if (d.stale) return ["circle-help", t("sb.dev.stale")];
  return ["circle-check", t("sb.dev.up")];
}
// LAN-Name (vom Admin vergeben) statt Schnittstellenname; ohne Namen der Schnittstellenname
const ifLabel = (name) => {
  if (!name) return t("sb.if.none");
  const i = SB.data && SB.data.ifaces ? SB.data.ifaces.find((x) => x.name === name) : null;
  return i && i.label ? i.label : name;
};
// [10,20,21,22,30] → "10, 20–22, 30"
function fmtVlans(list) {
  const out = [];
  for (let k = 0; k < list.length; k++) {
    let j = k;
    while (j + 1 < list.length && list[j + 1] === list[j] + 1) j++;
    out.push(j - k >= 2 ? `${list[k]}–${list[j]}` : j > k ? `${list[k]}, ${list[j]}` : String(list[k]));
    k = j;
  }
  return out.join(", ");
}
const vlanText = (i) => (i.vlans && i.vlans.length ? t(i.vlans.length === 1 ? "sb.vlan.one" : "sb.vlan.many", { v: fmtVlans(i.vlans) }) : "");

// --- Einstellungen der Anzeige ------------------------------------------------
function applyLook() {
  document.documentElement.style.setProperty("--sb-scale", String(SB.scale));
  document.documentElement.dataset.sbTheme = SB.theme;
  $("#sb-theme-label").textContent = t("sb.theme." + SB.theme);
  $("#sb-theme").title = t("sb.theme.title");
  $("#sb-pause").setAttribute("aria-pressed", String(SB.paused));
  $("#sb-pause").querySelector("span").textContent = t(SB.paused ? "sb.resume" : "sb.pause");
  const op = $("#sb-only-problems");
  if (op) op.setAttribute("aria-pressed", String(SB.onlyProblems));
}

function setupControls() {
  $("#sb-smaller").onclick = () => { SB.scale = Math.max(0.75, +(SB.scale - 0.125).toFixed(3)); localStorage.setItem("avpilot_sb_scale", SB.scale); applyLook(); };
  $("#sb-larger").onclick = () => { SB.scale = Math.min(2.5, +(SB.scale + 0.125).toFixed(3)); localStorage.setItem("avpilot_sb_scale", SB.scale); applyLook(); };
  $("#sb-theme").onclick = () => {
    SB.theme = THEMES[(THEMES.indexOf(SB.theme) + 1) % THEMES.length];
    localStorage.setItem("avpilot_sb_theme", SB.theme);
    applyLook();
    announce(t("sb.theme.now", { name: t("sb.theme." + SB.theme) }));
  };
  $("#sb-pause").onclick = () => {
    SB.paused = !SB.paused;
    applyLook();
    if (!SB.paused) refresh();
    announce(t(SB.paused ? "sb.paused" : "sb.resumed"));
  };
  $("#sb-widgets").onclick = () => openWidgetManager();
  setupWidgetManager();
  $("#sb-full").onclick = () => {
    const d = document;
    if (d.fullscreenElement || d.webkitFullscreenElement) (d.exitFullscreen || d.webkitExitFullscreen).call(d);
    else { const e = d.documentElement; (e.requestFullscreen || e.webkitRequestFullscreen).call(e); }
  };
  $("#sb-login-btn").onclick = () => openLogin(null);
  $("#sb-login-cancel").onclick = () => { $("#sb-login").close(); SB.pendingAck = null; };
  $("#sb-login-form").onsubmit = (e) => { e.preventDefault(); doLogin(); };
  // Aktivität verlängert die Quittier-Anmeldung
  for (const ev of ["keydown", "pointerdown"]) document.addEventListener(ev, () => { if (SB.ackToken) SB.ackUntil = nowS() + ACK_IDLE_S; }, true);
}

function announce(msg) {
  const l = $("#sb-live");
  l.textContent = "";
  setTimeout(() => { l.textContent = msg; }, 50);
}

// --- Daten --------------------------------------------------------------------
function authHeaders() {
  if (SB.key) return { "X-Display-Key": SB.key };
  if (SB.token) return { Authorization: "Bearer " + SB.token };
  return {};
}

async function refresh() {
  clearTimeout(SB.timer);
  try {
    const want = (SB.layout || guessLayout()).map((w) => w.id).filter((id) => !BASE_WIDGETS.includes(id));
    const res = await fetch("/api/status/overview?w=" + encodeURIComponent(want.join(",")), { headers: authHeaders(), cache: "no-store" });
    const d = await res.json().catch(() => null);
    if (res.status === 401 || res.status === 403) {
      const code = (d && d.error) || "";
      showGate(code);
      return; // kein weiterer Abruf ohne gültigen Zugang
    }
    if (!res.ok || !d) throw new Error(srvText((d && d.error) || "HTTP " + res.status));
    SB.data = d;
    SB.lastOk = Date.now();
    SB.failedSince = 0;
    $("#sb-gate").classList.add("hidden");
    $("#sb-grid").classList.remove("hidden");
    SB.layout = layoutFor(d);
    try { localStorage.setItem("avpilot_sb_layout_last", JSON.stringify(SB.layout)); } catch (_) { /* voll */ }
    // Widgets, deren Daten noch fehlen (Layout erst jetzt bekannt): sofort nachladen
    const missing = SB.layout.some((w) => !BASE_WIDGETS.includes(w.id) && !(d.widgets && w.id in d.widgets));
    render();
    noteNewAlerts(d);
    if (missing && !SB.refetched) { SB.refetched = true; return refresh(); }
    SB.refetched = false;
  } catch (_) {
    if (!SB.failedSince) SB.failedSince = Date.now();
    renderConn();
  }
  if (!SB.paused) SB.timer = setTimeout(refresh, REFRESH_MS);
}

function showGate(code) {
  SB.data = null;
  $("#sb-grid").classList.add("hidden");
  const g = $("#sb-gate");
  g.classList.remove("hidden");
  let msg;
  if (code === "invalid_key") {
    localStorage.removeItem("avpilot_display_key");
    SB.key = "";
    msg = t("sb.gate.invalid_key");
  } else if (code === "ip_not_allowed") {
    msg = t("sb.gate.ip");
  } else if (code === "too_many_attempts") {
    msg = t("sb.gate.locked");
  } else {
    msg = t("sb.gate.login");
  }
  g.innerHTML = `<h2>${icon("lock", 22)} ${esc(t("sb.gate.title"))}</h2><p>${esc(msg)}</p><p><a href="${esc(u("/"))}">${esc(t("sb.gate.open_app"))}</a></p>`;
  $("#sb-name").textContent = "";
  $("#sb-overall").innerHTML = "";
  $("#sb-login-btn").classList.add("hidden");
  // Ungesperrte Fälle nach einer Minute erneut versuchen (z. B. Sitzung im anderen Tab erneuert)
  SB.token = localStorage.getItem("avpilot_token") || "";
  SB.timer = setTimeout(() => {
    $("#sb-grid").classList.remove("hidden");
    refresh();
  }, 60000);
}

function noteNewAlerts(d) {
  const crit = new Map(d.alerts.filter((a) => a.severity >= 2 && !a.acked_at).map((a) => [a.id, a]));
  if (SB.knownCrit) {
    const fresh = [...crit.values()].filter((a) => !SB.knownCrit.has(a.id));
    if (fresh.length === 1) announce(t("sb.live.new_one", { dev: fresh[0].device_name, what: alertWhat(fresh[0]) }));
    else if (fresh.length > 1) announce(t("sb.live.new_many", { n: fresh.length }));
  }
  SB.knownCrit = new Set(crit.keys());
  const n = d.totals.crit_unacked;
  document.title = (n ? `(${n}) ` : "") + t("sb.title") + " – " + t("app.title");
}

// --- Darstellung --------------------------------------------------------------
function render() {
  const d = SB.data;
  if (!d) return;
  // Fokus über das Neuzeichnen retten (Tastaturbedienung)
  const fk = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.fk : null;
  $("#sb-name").textContent = d.mode === "display" && d.title ? d.title : (d.user ? t("sb.as_user", { user: d.user }) : "");
  renderOverall(d);
  buildGrid(SB.layout || DEFAULT_LAYOUT);
  if ($("#sb-totals-body")) renderTotals(d);
  if ($("#sb-ifaces")) renderIfaces(d);
  if ($("#sb-devices")) renderDevices(d);
  if ($("#sb-alerts")) renderAlerts(d);
  renderWidgets(d);
  $("#sb-widgets").classList.toggle("hidden", d.mode !== "session");
  renderConn();
  renderAcker();
  if (fk) { const e = document.querySelector(`[data-fk="${CSS.escape(fk)}"]`); if (e) e.focus(); }
}

function renderOverall(d) {
  const tot = d.totals;
  const lv = tot.level === "idle" ? "ok" : tot.level;
  const [cls, ic] = LEVEL[lv];
  let txt;
  if (lv === "crit") txt = t("sb.overall.crit", { n: tot.down + tot.crit_unacked });
  else if (lv === "warn") txt = t("sb.overall.warn");
  else if (lv === "ack") txt = t("sb.overall.ack", { n: tot.acked || 0 });
  else txt = t("sb.overall.ok");
  const o = $("#sb-overall");
  o.className = "sb-overall " + cls;
  // Nur bei Änderung neu setzen, damit die Live-Region nicht alle 10 s vorliest
  const html = icon(ic, 24) + `<span>${esc(txt)}</span>`;
  if (o.dataset.txt !== txt) { o.innerHTML = html; o.dataset.txt = txt; }
}

function kpi(label, value, lv, ic) {
  return `<div class="sb-kpi"><div class="v ${lv ? "lv-" + lv : ""}">${ic ? icon(ic, 28) : ""}<span>${esc(nf.format(value))}</span></div><div class="l">${esc(label)}</div></div>`;
}

function renderTotals(d) {
  const s = d.totals;
  $("#sb-totals-body").innerHTML =
    kpi(t("sb.kpi.devices"), s.total, "", "server") +
    kpi(t("sb.kpi.up"), s.up, s.up ? "ok" : "", "circle-check") +
    kpi(t("sb.kpi.down"), s.down, s.down ? "crit" : "", "circle-x") +
    kpi(t("sb.kpi.unknown"), s.unknown, s.unknown ? "warn" : "", "circle-help") +
    kpi(t("sb.kpi.crit"), s.crit_unacked, s.crit_unacked ? "crit" : "", "bell-ring") +
    kpi(t("sb.kpi.warn"), s.warn_unacked, s.warn_unacked ? "warn" : "", "triangle-alert");
}

function renderIfaces(d) {
  const ul = $("#sb-ifaces");
  ul.innerHTML = "";
  if (SB.filter !== null && !d.ifaces.some((i) => i.name === SB.filter)) SB.filter = null;
  if (!d.ifaces.length) {
    ul.innerHTML = `<li class="sb-empty">${esc(t("sb.if.empty"))}</li>`;
    return;
  }
  for (const i of d.ifaces) {
    const li = document.createElement("li");
    const b = document.createElement("button");
    const [cls, ic, lvKey] = LEVEL[i.level];
    b.className = "sb-if " + cls;
    b.dataset.fk = "if:" + i.name;
    b.setAttribute("aria-pressed", String(SB.filter === i.name));
    const kindIc = i.kind === "wireless" ? "wifi" : i.kind === "other" || i.kind === "missing" ? "circle-help" : i.kind === "demo" ? "presentation" : "network-tree";
    const kindTxt = t("sb.kind." + i.kind);
    let link = "";
    if (i.kind !== "other" && i.kind !== "missing") {
      if (i.oper === "up") link = `${icon("link", 18)} ${esc(t("sb.link.up"))}${i.speed ? " · " + esc(fmtSpeed(i.speed)) : ""}`;
      else if (i.oper === "down") link = `<span class="lv-crit">${icon("x", 18)} ${esc(t("sb.link.down"))}</span>`;
      else link = `${icon("circle-help", 18)} ${esc(t("sb.link.unknown"))}`;
    }
    const c = i.devices;
    b.innerHTML =
      `<span class="sb-if-head">${icon(kindIc, 24)}<span>${esc(ifLabel(i.name))}</span></span>` +
      (vlanText(i) ? `<span class="sb-if-vlan">${icon("tag", 18)}<span>${esc(vlanText(i))}</span></span>` : "") +
      `<span class="sb-if-state ${cls}">${icon(ic, 20)}<span>${esc(t(lvKey))}</span></span>` +
      (link ? `<span class="sb-if-line">${link}</span>` : "") +
      `<span class="sb-if-line m">${esc(kindTxt)}${i.addrs && i.addrs.length ? " · " + esc(i.addrs.join(", ")) : ""}</span>` +
      `<span class="sb-if-counts">` +
      `<span>${icon("server", 16)}${esc(t("sb.n.devices", { n: c.total }))}</span>` +
      `<span class="${c.up ? "lv-ok" : ""}">${icon("circle-check", 16)}${esc(t("sb.n.up", { n: c.up }))}</span>` +
      `<span class="${c.down ? "lv-crit" : ""}">${icon("circle-x", 16)}${esc(t("sb.n.down", { n: c.down }))}</span>` +
      (c.unknown ? `<span class="lv-warn">${icon("circle-help", 16)}${esc(t("sb.n.unknown", { n: c.unknown }))}</span>` : "") +
      `</span>` +
      `<span class="sb-if-counts">` +
      // nur unquittierte Alarme rot/gelb; quittierte stehen blau daneben
      `<span class="${(c.crit_unacked ?? c.crit) ? "lv-crit" : ""}">${icon("bell-ring", 16)}${esc(t("sb.n.crit", { n: c.crit }))}</span>` +
      `<span class="${(c.warn_unacked ?? c.warn) ? "lv-warn" : ""}">${icon("triangle-alert", 16)}${esc(t("sb.n.warn", { n: c.warn }))}</span>` +
      (c.acked ? `<span class="lv-ack">${icon("check-check", 16)}${esc(t("sb.n.acked", { n: c.acked }))}</span>` : "") +
      `</span>`;
    if (i.name && i.label) b.title = t("sb.if.port", { name: i.name });
    b.setAttribute("aria-label", t("sb.if.aria", {
      name: ifLabel(i.name) + (vlanText(i) ? ", " + vlanText(i) : ""), state: t(lvKey), link: i.kind === "other" || i.kind === "missing" ? t("sb.kind." + i.kind) : t("sb.link." + i.oper),
      n: c.total, up: c.up, down: c.down, crit: c.crit, warn: c.warn,
    }));
    b.onclick = () => {
      SB.filter = SB.filter === i.name ? null : i.name;
      if (SB.filter === null) localStorage.removeItem("avpilot_sb_filter");
      else localStorage.setItem("avpilot_sb_filter", SB.filter);
      render();
      announce(SB.filter === null ? t("sb.filter.off") : t("sb.filter.on", { name: ifLabel(SB.filter) }));
    };
    li.appendChild(b);
    ul.appendChild(li);
  }
}

function renderDevices(d) {
  const ul = $("#sb-devices");
  let list = d.devices;
  if (SB.filter !== null) list = list.filter((x) => x.iface === SB.filter);
  if (SB.onlyProblems) list = list.filter((x) => devLevel(x) !== "ok");
  $("#sb-dev-scope").textContent = (SB.filter !== null ? "· " + ifLabel(SB.filter) + " " : "") + `(${nf.format(list.length)})`;
  if (!list.length) {
    ul.innerHTML = `<li class="sb-empty">${esc(t(SB.onlyProblems ? "sb.dev.none_problems" : "sb.dev.none"))}</li>`;
    return;
  }
  const parts = [];
  for (const x of list) {
    const lv = devLevel(x);
    const [ic, txt] = devStateText(x);
    let extra = "";
    if (x.crit) extra += ` · ${esc(t("sb.n.crit", { n: x.crit }))}`;
    if (x.warn) extra += ` · ${esc(t("sb.n.warn", { n: x.warn }))}`;
    // Quittiert: eigenes Zeichen, der Zustand (Symbol, Text, Farbe) bleibt unverändert
    const ack = lv === "ack" ? `<div class="sb-dev-ack lv-ack">${icon("check-check", 18)}<span>${esc(t("sb.dev.acked"))}</span></div>` : "";
    const stCls = x.state === "down" ? "lv-crit" : x.state !== "up" || x.stale ? "lv-warn" : "lv-ok";
    parts.push(
      `<li class="sb-dev lv-${lv}"><div class="sb-dev-name" title="${esc(x.name)}">${esc(x.name)}</div>` +
      `<div class="sb-dev-state ${stCls}">${icon(ic, 18)}<span>${esc(txt)}${extra}</span></div>` + ack +
      `<div class="sb-dev-meta" title="${esc(x.host)}">${esc(x.host)}${x.iface ? " · " + esc(ifLabel(x.iface)) : ""}${x.group ? " · " + esc(x.group) : ""}</div></li>`
    );
  }
  ul.innerHTML = parts.join("");
}

// Ausfall in Klartext („Nicht erreichbar“) statt „down · 1 (Schwelle 0)“ (seit v1.93)
const alertIsDown = (a) => (a.metric || "").split(":")[0] === "down";
function alertWhat(a) {
  if (alertIsDown(a)) return t("sb.dev.down");
  return a.label || a.metric || "";
}
function alertValue(a) {
  if (alertIsDown(a)) return "";
  if (a.text) return a.text;
  if (a.value === null || a.value === undefined) return "";
  let s = nf.format(Math.round(a.value * 100) / 100) + (a.unit ? " " + a.unit : "");
  if (a.threshold !== null && a.threshold !== undefined) s += " " + t("sb.alert.threshold", { v: nf.format(a.threshold) + (a.unit ? " " + a.unit : "") });
  return s;
}

function canAckNow(d) {
  return d.mode === "session" ? d.can_ack : true; // Anzeige-Link: Anmeldung beim Klick
}

function renderAlerts(d) {
  const wrap = $("#sb-alerts");
  let list = d.alerts;
  if (SB.filter !== null) list = list.filter((a) => a.iface === SB.filter);
  const unacked = list.filter((a) => !a.acked_at).length;
  $("#sb-alert-count").textContent = t("sb.alert.count", { n: list.length, u: unacked });
  if (!list.length) {
    wrap.innerHTML = `<p class="sb-empty lv-ok">${icon("circle-check", 20)} ${esc(t("sb.alert.none"))}</p>`;
    return;
  }
  const now = nowS();
  const rows = list.map((a) => {
    const lv = a.severity >= 2 ? "crit" : "warn";
    const sev = a.severity >= 2 ? ["circle-x", t("sb.sev.crit")] : ["triangle-alert", t("sb.sev.warn")];
    let ack;
    if (a.acked_at) ack = `<span class="sb-acked lv-ack">${icon("check-check", 18)}${esc(t("sb.alert.acked_by", { user: a.acked_by || "", time: fmtTime(a.acked_at) }))}</span>` + (a.ack_note ? `<div class="sb-alert-sub">${esc(a.ack_note)}</div>` : "");
    else if (canAckNow(d)) ack = `<button class="sb-btn small" data-ack="${a.id}" data-fk="ack:${a.id}" aria-label="${esc(t("sb.ack.aria", { dev: a.device_name, what: alertWhat(a) }))}">${icon("check", 18)}<span>${esc(t("sb.ack"))}</span></button>`;
    else ack = `<span class="sb-alert-sub">${esc(t("sb.alert.open"))}</span>`;
    const val = alertValue(a);
    return `<tr class="lv-${a.acked_at ? "ack" : lv}"><td><span class="sb-sev lv-${lv}">${icon(sev[0], 20)}${esc(sev[1])}</span></td>` +
      `<td><div class="sb-alert-dev">${esc(a.device_name)}</div><div class="sb-alert-what">${esc(alertWhat(a))}</div>${val ? `<div class="sb-alert-sub">${esc(val)}</div>` : ""}${a.iface ? `<div class="sb-alert-sub">${esc(ifLabel(a.iface))}</div>` : ""}</td>` +
      `<td><div>${esc(fmtDur(now - a.started))}</div><div class="sb-alert-sub">${esc(fmtTime(a.started))}</div></td>` +
      `<td>${ack}</td></tr>`;
  });
  wrap.innerHTML =
    `<table class="sb-alerts"><caption class="sb-vh">${esc(t("sb.alerts"))}</caption>` +
    `<thead><tr><th scope="col">${esc(t("sb.col.sev"))}</th><th scope="col">${esc(t("sb.col.what"))}</th><th scope="col">${esc(t("sb.col.since"))}</th><th scope="col">${esc(t("sb.col.ack"))}</th></tr></thead>` +
    `<tbody>${rows.join("")}</tbody></table>` +
    (d.alerts_more ? `<p class="sb-more">${esc(t("sb.alert.more", { n: d.alerts_more }))}</p>` : "");
  wrap.querySelectorAll("button[data-ack]").forEach((b) => { b.onclick = () => ackAlert(+b.dataset.ack, b); });
}

function renderConn() {
  const up = $("#sb-updated");
  const banner = $("#sb-banner");
  const main = $("#sb-main");
  if (SB.failedSince) {
    banner.innerHTML = icon("triangle-alert", 22) + `<span>${esc(t("sb.conn.lost", { time: new Date(SB.failedSince).toLocaleTimeString(LANG, { timeStyle: "short" }) }))}</span>`;
    banner.classList.remove("hidden");
    main.classList.add("stale");
  } else {
    banner.classList.add("hidden");
    main.classList.remove("stale");
  }
  up.textContent = SB.lastOk ? t(SB.paused ? "sb.updated.paused" : "sb.updated", { d: fmtDur((Date.now() - SB.lastOk) / 1000) }) : "";
  // Anmelde-Knopf nur am Anzeige-Link
  const d = SB.data;
  $("#sb-login-btn").classList.toggle("hidden", !(d && d.mode === "display" && !SB.ackToken));
}

function renderAcker() {
  const a = $("#sb-acker");
  if (!SB.ackToken) { a.classList.add("hidden"); return; }
  const left = Math.max(0, SB.ackUntil - nowS());
  a.classList.remove("hidden");
  a.innerHTML = `${icon("user", 18)}<span>${esc(t("sb.acker", { user: SB.ackUser, s: left }))}</span>`;
  const b = document.createElement("button");
  b.className = "sb-btn small";
  b.dataset.fk = "ack-logout";
  b.innerHTML = icon("log-out", 18) + `<span>${esc(t("sb.logout"))}</span>`;
  b.onclick = () => ackLogout(true);
  a.appendChild(b);
}

function tick() {
  const n = new Date();
  $("#sb-clock").textContent = n.toLocaleTimeString(LANG, { hour: "2-digit", minute: "2-digit" });
  if (SB.ackToken) {
    if (nowS() >= SB.ackUntil) ackLogout(false);
    else { const s = $("#sb-acker span"); if (s) s.textContent = t("sb.acker", { user: SB.ackUser, s: SB.ackUntil - nowS() }); }
  }
  if (SB.data) renderConn();
}

// --- Widgets ------------------------------------------------------------------
// Katalog wie src/statuswidgets.rs (Reihenfolge = Anzeige im Verwalten-Dialog)
const WIDGETS = [
  ["totals", "gauge"], ["ifaces", "network-tree"], ["alerts", "bell-ring"], ["devices", "server"],
  ["avail", "activity"], ["timeline", "history"], ["alert_hist", "bell"], ["resolved", "check-check"],
  ["traps", "radio-tower"], ["top_problems", "triangle-alert"],
  ["temp", "thermometer"], ["poe", "zap"], ["bandwidth", "gauge"], ["ptp", "clock"], ["igmp", "share-2"], ["resources", "cpu"],
  ["standards", "tag"], ["groups", "folder"], ["new_devices", "radar"], ["projectors", "presentation"],
  ["maintenance", "wrench"], ["firmware", "hard-drive-download"], ["health", "shield-check"], ["peer", "arrow-left-right"],
  ["outbox", "mail"], ["certs", "key-round"],
];
const WIDGET_ICON = Object.fromEntries(WIDGETS);
// bisherige Anzeige: Daten kommen aus der Übersicht selbst
const BASE_WIDGETS = ["totals", "ifaces", "alerts", "devices"];
// Standard = Anzeige bis v1.78 (wie statuswidgets::default_layout)
const DEFAULT_LAYOUT = [
  { id: "totals", size: "full" },
  { id: "ifaces", size: "wide" },
  { id: "alerts", size: "narrow", tall: true },
  { id: "devices", size: "wide" },
];
const SIZES = ["full", "wide", "narrow", "half", "third"];
const LOCAL_LAYOUT = "avpilot_sb_layout";

function cleanLayout(list, allowed) {
  if (!Array.isArray(list)) return null;
  const seen = new Set();
  const out = [];
  for (const w of list) {
    if (!w || !WIDGET_ICON[w.id] || seen.has(w.id) || (allowed && !allowed.includes(w.id))) continue;
    seen.add(w.id);
    out.push({ id: w.id, size: SIZES.includes(w.size) ? w.size : "narrow", tall: !!w.tall });
  }
  return out.length ? out : null;
}
function readLocalLayout() {
  try { return cleanLayout(JSON.parse(localStorage.getItem(LOCAL_LAYOUT) || "null")); } catch (_) { return null; }
}
// Vor der ersten Antwort: zuletzt genutztes Layout (spart einen zweiten Abruf)
function guessLayout() {
  try { return cleanLayout(JSON.parse(localStorage.getItem("avpilot_sb_layout_last") || "null")) || DEFAULT_LAYOUT; } catch (_) { return DEFAULT_LAYOUT; }
}
// Layout dieser Anzeige: Anzeige-Link → vom Admin gewählt; Benutzer → am Konto; ohne Konto → Browser
function layoutFor(d) {
  let l = d.layout;
  if (!l && d.mode === "session" && !d.user) l = readLocalLayout();
  return cleanLayout(l || DEFAULT_LAYOUT, d.allowed) || cleanLayout(DEFAULT_LAYOUT, d.allowed) || [];
}
const sameLayout = (a, b) => JSON.stringify(cleanLayout(a)) === JSON.stringify(cleanLayout(b));

const wTitle = (id) => t("sb.w." + id);

function shellInner(w) {
  const hid = `sb-w-${w.id}-h`;
  const head = (extra = "") => `<div class="sb-sec-head"><h2 id="${hid}">${icon(WIDGET_ICON[w.id], 22)}<span>${esc(wTitle(w.id))}</span> <span class="sb-scope" id="sb-w-${w.id}-scope"></span></h2>${extra}</div>`;
  switch (w.id) {
    case "totals":
      return `<h2 id="sb-totals-h" class="sb-vh">${esc(t("sb.totals"))}</h2><div id="sb-totals-body" class="sb-totals-body"></div>`;
    case "ifaces":
      return `<h2 id="sb-if-h">${esc(t("sb.ifaces"))}</h2><p class="sb-hint">${esc(t("sb.ifaces.hint"))}</p><ul class="sb-ifaces" id="sb-ifaces"></ul>`;
    case "devices":
      return `<div class="sb-sec-head"><h2 id="sb-dev-h"><span>${esc(t("sb.devices"))}</span> <span id="sb-dev-scope" class="sb-scope"></span></h2>` +
        `<button class="sb-btn small" id="sb-only-problems" aria-pressed="${SB.onlyProblems}">${icon("list-filter", 18)}<span>${esc(t("sb.only_problems"))}</span></button></div>` +
        `<ul class="sb-devices" id="sb-devices"></ul>`;
    case "alerts":
      return `<h2 id="sb-alerts-h" tabindex="-1"><span>${esc(t("sb.alerts"))}</span> <span id="sb-alert-count" class="sb-scope"></span></h2><div id="sb-alerts"></div>`;
    default:
      return head() + `<div class="sb-w-body" id="sb-w-${w.id}"></div>`;
  }
}

function buildGrid(layout) {
  const sig = JSON.stringify(layout) + "|" + LANG;
  if (sig === SB.layoutSig && $("#sb-grid").children.length) return;
  SB.layoutSig = sig;
  const g = $("#sb-grid");
  g.innerHTML = "";
  for (const w of layout) {
    const sec = document.createElement("section");
    const panel = !["totals", "ifaces", "devices"].includes(w.id);
    sec.className = `sb-w sz-${w.size}${w.tall ? " tall" : ""}${panel ? " sb-panel" : ""}`;
    sec.dataset.w = w.id;
    const hid = { totals: "sb-totals-h", ifaces: "sb-if-h", devices: "sb-dev-h", alerts: "sb-alerts-h" }[w.id] || `sb-w-${w.id}-h`;
    sec.setAttribute("aria-labelledby", hid);
    sec.innerHTML = shellInner(w);
    g.appendChild(sec);
  }
  const op = $("#sb-only-problems");
  if (op) op.onclick = () => {
    SB.onlyProblems = !SB.onlyProblems;
    localStorage.setItem("avpilot_sb_problems", SB.onlyProblems ? "1" : "0");
    applyLook();
    render();
  };
  // Sprunglink zu den Alarmen nur, wenn es das Widget gibt
  $(".sb-skip").classList.toggle("hidden", !$("#sb-alerts-h"));
}

// Hilfen für die Widget-Inhalte (Zustand immer als Symbol + Text, nie nur Farbe)
const fmtPct = (p, digits = 2) => (p === null || p === undefined ? "–" : new Intl.NumberFormat(LANG, { maximumFractionDigits: digits }).format(p) + " %");
const fmtNum = (v, digits = 1) => (v === null || v === undefined ? "–" : new Intl.NumberFormat(LANG, { maximumFractionDigits: digits }).format(v));
const sevLv = (n) => (n >= 2 ? "crit" : n >= 1 ? "warn" : "ok");
function lvTag(lv, text, size = 18) {
  const ic = { crit: "circle-x", warn: "triangle-alert", ok: "circle-check", ack: "check-check", idle: "minus" }[lv] || "circle-help";
  return `<span class="sb-lv lv-${lv}">${icon(ic, size)}<span>${esc(text)}</span></span>`;
}
function barHtml(pct, lv) {
  const p = Math.max(0, Math.min(100, pct || 0));
  return `<span class="sb-bar lv-${lv}" aria-hidden="true"><span style="width:${p.toFixed(1)}%"></span></span>`;
}
const emptyMsg = (key, lv = "") => `<p class="sb-empty ${lv ? "lv-" + lv : ""}">${lv === "ok" ? icon("circle-check", 20) + " " : ""}${esc(t(key))}</p>`;
function table(cols, rows, cap) {
  return `<table class="sb-tbl"><caption class="sb-vh">${esc(cap)}</caption><thead><tr>${cols.map((c) => `<th scope="col">${esc(c)}</th>`).join("")}</tr></thead><tbody>${rows.join("")}</tbody></table>`;
}
const scope = (id, txt) => { const e = $(`#sb-w-${id}-scope`); if (e) e.textContent = txt || ""; };

const WRENDER = {
  avail(v) {
    const per = v.periods || [];
    const lvOf = (p) => (p === null || p === undefined ? "idle" : p >= 99.9 ? "ok" : p >= 99 ? "warn" : "crit");
    let h = `<div class="sb-kpis3">` + per.map((p) => {
      const lv = lvOf(p.pct);
      return `<div class="sb-kpi"><div class="v lv-${lv}">${esc(fmtPct(p.pct, 2))}</div><div class="l">${esc(t("sb.w.avail.period", { n: p.days }))}</div>` +
        `<div class="sb-alert-sub">${esc(t("sb.w.avail.outages", { n: p.outages, d: fmtDur(p.down_s) }))}${p.mttr_s ? " · " + esc(t("sb.w.avail.mttr", { d: fmtDur(p.mttr_s) })) : ""}</div></div>`;
    }).join("") + `</div>`;
    const ifs = (v.ifaces || []).filter((i) => i.pct_1d !== null || i.pct_7d !== null);
    if (ifs.length > 1) {
      h += table([t("sb.w.col.lan"), t("sb.w.avail.period", { n: 1 }), t("sb.w.avail.period", { n: 7 })],
        ifs.map((i) => `<tr><td>${esc(ifLabel(i.iface))}</td><td>${lvTag(lvOf(i.pct_1d), fmtPct(i.pct_1d))}</td><td>${lvTag(lvOf(i.pct_7d), fmtPct(i.pct_7d))}</td></tr>`), wTitle("avail"));
    }
    return h;
  },
  timeline(v) {
    scope("timeline", t("sb.w.timeline.scope", { n: v.affected, total: v.total }));
    if (!v.rows.length) return emptyMsg("sb.w.timeline.none", "ok");
    const STATE = ["none", "up", "part", "down"];
    const startH = new Date(v.from * 1000);
    const lbl = (k) => new Date((v.from + k * v.width) * 1000).toLocaleTimeString(LANG, { hour: "2-digit", minute: "2-digit" });
    let h = `<div class="sb-tl-legend">` + ["up", "part", "down", "none"].map((s) => `<span><span class="sb-tl-c ${s}"></span>${esc(t("sb.w.timeline.s." + s))}</span>`).join("") + `</div>`;
    h += `<ul class="sb-tl">` + v.rows.map((r) => {
      const down = r.cells.filter((c) => c === 3).length, part = r.cells.filter((c) => c === 2).length;
      const sum = t("sb.w.timeline.row", { dev: r.name, d: fmtDur((down + part / 2) * v.width) });
      return `<li><div class="sb-tl-name" title="${esc(r.name)}">${esc(r.name)}</div>` +
        `<div class="sb-tl-cells" role="img" aria-label="${esc(sum)}">` + r.cells.map((c, k) => `<span class="sb-tl-c ${STATE[c]}" title="${esc(lbl(k) + " " + t("sb.w.timeline.s." + STATE[c]))}"></span>`).join("") + `</div></li>`;
    }).join("") + `</ul><div class="sb-tl-axis"><span>${esc(startH.toLocaleTimeString(LANG, { hour: "2-digit", minute: "2-digit" }))}</span><span>${esc(t("sb.w.timeline.now"))}</span></div>`;
    return h;
  },
  alert_hist(v) {
    scope("alert_hist", t("sb.w.hist.scope", { n: v.total, a: v.acked }));
    const max = Math.max(1, ...v.crit.map((c, k) => c + v.warn[k]));
    const sum = t("sb.w.hist.aria", { n: v.total, c: v.crit.reduce((a, b) => a + b, 0), w: v.warn.reduce((a, b) => a + b, 0) });
    const hour = (k) => new Date((v.start + k * 3600) * 1000).toLocaleTimeString(LANG, { hour: "2-digit" });
    let h = `<div class="sb-hist" role="img" aria-label="${esc(sum)}">` + v.crit.map((c, k) => {
      const w = v.warn[k];
      return `<div class="sb-hist-col" title="${esc(hour(k) + ": " + t("sb.n.crit", { n: c }) + ", " + t("sb.n.warn", { n: w }))}">` +
        `<span class="sb-hist-w" style="height:${(w / max) * 100}%"></span><span class="sb-hist-c" style="height:${(c / max) * 100}%"></span></div>`;
    }).join("") + `</div><div class="sb-tl-axis"><span>${esc(hour(0))}</span><span>${esc(t("sb.w.timeline.now"))}</span></div>`;
    h += `<div class="sb-tl-legend"><span><span class="sb-hist-key c"></span>${esc(t("sb.sev.crit"))}</span><span><span class="sb-hist-key w"></span>${esc(t("sb.sev.warn"))}</span><span>${esc(t("sb.w.hist.open", { n: v.open }))}</span></div>`;
    return h;
  },
  resolved(v) {
    if (!v.items.length) return emptyMsg("sb.w.none");
    return table([t("sb.col.what"), t("sb.w.col.dur"), t("sb.w.col.ended")], v.items.map((a) =>
      `<tr><td>${lvTag(sevLv(a.severity), a.device_name)}<div class="sb-alert-sub">${esc(alertWhat(a))}</div></td>` +
      `<td>${esc(fmtDur(a.ended - a.started))}</td><td>${esc(fmtTime(a.ended))}${a.acked_by ? `<div class="sb-alert-sub">${esc(t("sb.w.acked_by", { user: a.acked_by }))}</div>` : ""}</td></tr>`), wTitle("resolved"));
  },
  traps(v) {
    if (!v.items.length) return emptyMsg("sb.w.none");
    return table([t("sb.w.col.time"), t("sb.w.col.source"), t("sb.w.col.trap")], v.items.map((r) =>
      `<tr><td>${esc(fmtTime(r.ts))}</td><td>${esc(r.device_name || r.source)}${r.device_name ? `<div class="sb-alert-sub">${esc(r.source)}</div>` : ""}</td>` +
      `<td>${esc(r.name)}${r.verified ? "" : `<div class="sb-alert-sub lv-warn">${icon("triangle-alert", 14)} ${esc(t("sb.w.traps.unverified"))}</div>`}</td></tr>`), wTitle("traps"));
  },
  top_problems(v) {
    scope("top_problems", t("sb.w.days", { n: v.days }));
    if (!v.items.length) return emptyMsg("sb.w.top.none", "ok");
    return `<ol class="sb-rank">` + v.items.map((p) =>
      `<li>${lvTag(p.down_s || p.crit ? "crit" : "warn", p.name)}<div class="sb-alert-sub">${esc(t("sb.w.top.line", { a: p.alerts, c: p.crit, o: p.outages, d: fmtDur(p.down_s) }))}</div></li>`).join("") + `</ol>`;
  },
  temp(v) { return metricList(v, "temp", (x) => fmtNum(x.value) + " °C", (x) => Math.min(100, x.value)); },
  poe(v) { return metricList(v, "poe", (x) => fmtNum(x.value, 0) + " %", (x) => x.value, true); },
  bandwidth(v) { return metricList(v, "bandwidth", (x) => fmtNum(x.value, 1) + " %", (x) => x.value, true); },
  ptp(v) {
    scope("ptp", t("sb.n.devices", { n: v.count }));
    if (!v.count) return emptyMsg("sb.w.nodata");
    let h = `<p class="sb-w-sum">${v.masters.length ? lvTag("ok", t("sb.w.ptp.gm", { names: v.masters.join(", ") })) : lvTag("warn", t("sb.w.ptp.no_gm"))}` +
      (v.faults ? " " + lvTag("crit", t("sb.w.ptp.faults", { n: v.faults })) : "") + `</p>`;
    h += table([t("sb.w.col.device"), t("sb.w.ptp.state"), t("sb.w.ptp.offset")], v.items.map((p) =>
      `<tr><td>${esc(p.name)}</td><td>${lvTag(p.fault ? "crit" : "ok", p.states.join(", ") || (p.fault ? t("sb.lv.crit") : t("sb.lv.ok")))}</td><td>${p.offset_us === null ? "–" : esc(fmtNum(p.offset_us, 3) + " µs")}</td></tr>`), wTitle("ptp"));
    return h;
  },
  igmp(v) {
    scope("igmp", t("sb.n.devices", { n: v.count }));
    if (!v.count) return emptyMsg("sb.w.nodata");
    return table([t("sb.w.col.device"), t("sb.w.igmp.querier"), t("sb.w.igmp.groups")], v.items.map((x) =>
      `<tr><td>${esc(x.name)}</td><td>${x.no_querier.length ? lvTag("crit", t("sb.w.igmp.missing", { v: x.no_querier.join(", ") })) : x.vlans ? lvTag("ok", t("sb.w.igmp.ok", { n: x.vlans })) : "–"}</td><td>${esc(fmtNum(x.groups, 0))}</td></tr>`), wTitle("igmp"));
  },
  resources(v) {
    scope("resources", t("sb.n.devices", { n: v.count }));
    if (!v.count) return emptyMsg("sb.w.nodata");
    const cell = (x) => (x === null || x === undefined ? "–" : `${barHtml(x, x >= 90 ? "crit" : x >= 75 ? "warn" : "ok")}<span>${esc(fmtNum(x, 0))} %</span>`);
    return table([t("sb.w.col.device"), "CPU", t("sb.w.res.mem"), t("sb.w.res.disk")], v.items.map((x) =>
      `<tr><td>${x.level ? lvTag(sevLv(x.level), x.name) : esc(x.name)}</td><td class="sb-barcell">${cell(x.cpu)}</td><td class="sb-barcell">${cell(x.mem)}</td><td class="sb-barcell">${cell(x.disk)}</td></tr>`), wTitle("resources"));
  },
  standards(v) {
    if (!v.items.length) return emptyMsg("sb.w.nodata");
    return `<ul class="sb-tiles">` + v.items.map((s) => {
      const lv = s.level || (s.down ? "crit" : s.alerting ? "warn" : "ok");
      const ic = icon("av-" + s.key, 22).includes("<path") || icon("av-" + s.key, 22).includes("<rect") ? icon("av-" + s.key, 22) : icon("tag", 22);
      return `<li class="sb-tile lv-${lv}"><div class="sb-tile-h">${ic}<span>${esc(s.label)}</span></div>` +
        `<div>${lvTag(lv, lv === "crit" ? (s.down ? t("sb.n.down", { n: s.down }) : t("sb.w.std.alerting", { n: s.alerting })) : lv === "warn" ? (s.alerting ? t("sb.w.std.alerting", { n: s.alerting }) : t("sb.n.down", { n: s.down })) : lv === "ack" ? t("sb.n.acked", { n: s.acked }) : t("sb.lv.ok"), 16)}</div>` +
        `<div class="sb-alert-sub">${esc(t("sb.n.devices", { n: s.total }))} · ${esc(t("sb.n.up", { n: s.up }))}</div></li>`;
    }).join("") + `</ul>`;
  },
  groups(v) {
    scope("groups", v.count > v.items.length ? t("sb.w.more", { n: v.count - v.items.length }) : "");
    if (!v.items.length) return emptyMsg("sb.w.nodata");
    return `<ul class="sb-tiles">` + v.items.map((g) => {
      const lv = g.level ? g.level : g.down || g.crit ? "crit" : g.warn || g.unknown ? "warn" : "ok";
      let st = lv === "ok" ? t("sb.lv.ok") : [g.down ? t("sb.n.down", { n: g.down }) : "", g.crit ? t("sb.n.crit", { n: g.crit }) : "", g.warn ? t("sb.n.warn", { n: g.warn }) : "", g.unknown ? t("sb.n.unknown", { n: g.unknown }) : "", g.acked ? t("sb.n.acked", { n: g.acked }) : ""].filter(Boolean).join(" · ");
      const parts = (g.group || "").split("/").filter(Boolean);
      const leaf = parts.length ? parts[parts.length - 1] : t("sb.w.groups.none");
      const parent = parts.slice(0, -1).join(" / ");
      return `<li class="sb-tile lv-${lv}"><div class="sb-tile-h">${icon("folder", 20)}<span title="${esc(g.group)}">${esc(leaf)}</span></div>` +
        (parent ? `<div class="sb-alert-sub sb-ellip" title="${esc(parent)}">${esc(parent)}</div>` : "") +
        `<div>${lvTag(lv, st, 16)}</div><div class="sb-alert-sub">${esc(t("sb.n.devices", { n: g.total }))}</div></li>`;
    }).join("") + `</ul>`;
  },
  new_devices(v) {
    scope("new_devices", t("sb.w.days", { n: v.days }));
    let h = "";
    if (!v.items.length && !v.unknown.length) return emptyMsg("sb.w.new.none");
    if (v.items.length) h += table([t("sb.w.col.device"), t("sb.w.col.added"), t("sb.w.col.std")], v.items.map((d) =>
      `<tr><td>${esc(d.name)}<div class="sb-alert-sub">${esc(d.host)}</div></td><td>${esc(fmtTime(d.created))}</td><td>${esc(d.standards.join(", ") || "–")}</td></tr>`), wTitle("new_devices"));
    if (v.unknown.length) {
      h += `<h3 class="sb-w-h3">${esc(t("sb.w.new.unknown"))}</h3><ul class="sb-plain">` + v.unknown.map((u) =>
        `<li>${lvTag("warn", u.source, 16)} <span class="sb-alert-sub">${esc(t("sb.w.new.traps", { n: u.traps, time: fmtTime(u.last) }))}</span></li>`).join("") + `</ul>`;
    }
    return h;
  },
  projectors(v) {
    if (!v.items.length) return emptyMsg("sb.w.proj.none");
    const ERR = ["fan", "lamp", "temp", "cover", "filter", "other"];
    return `<ul class="sb-tiles">` + v.items.map((p) => {
      const s = p.status;
      let lv = "idle", st = t("sb.w.proj.pending");
      if (s) {
        if (s.reach === "offline") { lv = "crit"; st = t("sb.w.proj.offline"); }
        else if (s.reach === "auth") { lv = "idle"; st = t("sb.w.proj.auth"); }
        else if (s.reach === "error") { lv = "warn"; st = t("sb.w.proj.error"); }
        else { lv = "ok"; st = t("sb.w.proj.power" + (s.power ?? "x")); }
      }
      const errs = s && s.errors ? s.errors.map((e, k) => (e ? `${t("sb.w.proj.e." + ERR[k])}${e === 2 ? " (" + t("sb.lv.crit") + ")" : ""}` : "")).filter(Boolean) : [];
      if (errs.length) lv = s.errors.some((e) => e === 2) ? "crit" : "warn";
      return `<li class="sb-tile lv-${lv}"><div class="sb-tile-h">${icon("presentation", 20)}<span title="${esc(p.host)}">${esc(p.name)}</span></div>` +
        `<div>${lvTag(lv, st, 16)}</div>` +
        (errs.length ? `<div class="sb-alert-sub lv-${lv}">${esc(errs.join(", "))}</div>` : "") +
        (s && s.lamp_hours !== null && s.lamp_hours !== undefined ? `<div class="sb-alert-sub">${esc(t("sb.w.proj.lamp", { n: fmtNum(s.lamp_hours, 0) }))}</div>` : "") + `</li>`;
    }).join("") + `</ul>`;
  },
  maintenance(v) {
    if (!v.items.length) return emptyMsg("sb.w.maint.none");
    return `<ul class="sb-plain">` + v.items.map((m) =>
      `<li>${icon("wrench", 16)} <b>${esc(m.name)}</b> <span class="sb-alert-sub">${esc(m.host)} · ${esc(t("sb.w.maint.until", { time: fmtTime(m.until), d: fmtDur(m.until - nowS()) }))}</span></li>`).join("") + `</ul>`;
  },
  firmware(v) {
    if (!v.items.length) return emptyMsg("sb.w.fw.none");
    const lvOf = (s) => (s === "running" ? "warn" : s === "scheduled" ? "idle" : "crit");
    return table([t("sb.w.col.device"), t("sb.w.fw.fw"), t("sb.w.fw.when")], v.items.map((j) =>
      `<tr><td>${esc(j.device_name)}</td><td>${esc(j.fw_type)} ${esc(j.fw_version)}</td><td>${lvTag(lvOf(j.status), t("sb.w.fw.s." + j.status), 16)}<div class="sb-alert-sub">${esc(fmtTime(j.started || j.at))}</div></td></tr>`), wTitle("firmware"));
  },
  health(v) {
    const lv = (l) => (l === "fail" ? "crit" : l === "warn" ? "warn" : "ok");
    return `<p class="sb-w-sum">${lvTag(lv(v.overall), t("sb.w.health." + v.overall))}</p><ul class="sb-plain">` + v.items.map((c) =>
      `<li>${lvTag(lv(c.level), t("sb.w.health.c." + c.name) !== "sb.w.health.c." + c.name ? t("sb.w.health.c." + c.name) : c.name, 16)} <span class="sb-alert-sub">${esc(hcText(c))}</span></li>`).join("") + `</ul>`;
  },
  peer(v) {
    if (!v.enabled) return emptyMsg("sb.w.peer.off");
    const alive = v.age_s !== null && v.age_s !== undefined && v.age_s <= 90 && !v.leaving;
    let h = `<p class="sb-w-sum">${lvTag(alive ? "ok" : "crit", alive ? t("sb.w.peer.alive") : v.leaving ? t("sb.w.peer.leaving") : t("sb.w.peer.dead"))}</p><ul class="sb-plain">`;
    h += `<li>${esc(t("sb.w.peer.nodes", { a: v.node, b: v.peer_node || v.peer_host }))}</li>`;
    if (v.last_seen) h += `<li>${esc(t("sb.w.peer.seen", { d: fmtDur(v.age_s) }))}</li>`;
    if (v.peer_version) h += `<li>${esc(t("sb.w.peer.version", { v: v.peer_version }))}</li>`;
    if (v.clock_offset_s) h += `<li class="${Math.abs(v.clock_offset_s) > 5 ? "lv-warn" : ""}">${esc(t("sb.w.peer.clock", { n: v.clock_offset_s }))}</li>`;
    if (v.last_error) h += `<li class="sb-alert-sub">${esc(fmtTime(v.last_error.ts) + ": " + v.last_error.text)}</li>`;
    return h + `</ul>`;
  },
  outbox(v) {
    const lv = v.failed_24h ? "crit" : v.pending ? "warn" : "ok";
    let h = `<div class="sb-kpis3">` +
      `<div class="sb-kpi"><div class="v ${v.pending ? "lv-warn" : ""}">${esc(nf.format(v.pending))}</div><div class="l">${esc(t("sb.w.outbox.pending"))}</div></div>` +
      `<div class="sb-kpi"><div class="v">${esc(nf.format(v.sent_24h))}</div><div class="l">${esc(t("sb.w.outbox.sent"))}</div></div>` +
      `<div class="sb-kpi"><div class="v ${v.failed_24h ? "lv-crit" : ""}">${esc(nf.format(v.failed_24h))}</div><div class="l">${esc(t("sb.w.outbox.failed"))}</div></div></div>`;
    h += `<p class="sb-w-sum">${lvTag(lv, t("sb.w.outbox." + lv))}${v.oldest_pending ? ` <span class="sb-alert-sub">${esc(t("sb.w.outbox.oldest", { d: fmtDur(nowS() - v.oldest_pending) }))}</span>` : ""}</p>`;
    if (v.last_error) h += `<p class="sb-alert-sub">${esc(v.last_error)}</p>`;
    return h;
  },
  certs(v) {
    if (!v.ca) return emptyMsg("sb.w.certs.noca");
    scope("certs", t("sb.w.certs.valid", { n: v.valid }));
    const soon = v.items.filter((c) => c.days < 30);
    let h = `<p class="sb-w-sum">${soon.length ? lvTag(soon.some((c) => c.days < 7) ? "crit" : "warn", t("sb.w.certs.soon", { n: soon.length })) : lvTag("ok", t("sb.w.certs.ok"))}</p>`;
    h += table([t("sb.w.certs.name"), t("sb.w.certs.until")], v.items.map((c) => {
      const lv = c.days < 0 ? "crit" : c.days < 7 ? "crit" : c.days < 30 ? "warn" : "ok";
      return `<tr><td>${esc(c.name)}<div class="sb-alert-sub">${esc(t("sb.w.certs.k." + c.kind))}</div></td><td>${lvTag(lv, c.days < 0 ? t("sb.w.certs.expired") : t("sb.w.certs.days", { n: c.days }), 16)}<div class="sb-alert-sub">${esc(fmtTime(c.not_after))}</div></td></tr>`;
    }), wTitle("certs"));
    return h;
  },
};

function metricList(v, id, fmt, pctOf, pctScale) {
  scope(id, v.count ? t("sb.w.top", { n: Math.min(v.count, v.items.length), total: v.count }) : "");
  if (!v.items.length) return emptyMsg("sb.w.nodata");
  return `<ul class="sb-mlist">` + v.items.map((x) => {
    const lv = x.level >= 2 ? "crit" : x.level >= 1 ? "warn" : "ok";
    const label = x.label && x.label !== x.name ? x.label : "";
    return `<li><div class="sb-ml-name">${x.level ? lvTag(lv, x.name, 16) : esc(x.name)}${label ? `<span class="sb-alert-sub"> · ${esc(label)}</span>` : ""}</div>` +
      `<div class="sb-ml-val">${barHtml(pctScale ? pctOf(x) : pctOf(x), lv)}<span class="${x.level ? "lv-" + lv : ""}">${esc(fmt(x))}</span></div></li>`;
  }).join("") + `</ul>`;
}

function renderWidgets(d) {
  for (const w of SB.layout || []) {
    if (BASE_WIDGETS.includes(w.id)) continue;
    const body = $(`#sb-w-${w.id}`);
    if (!body) continue;
    const v = d.widgets ? d.widgets[w.id] : undefined;
    if (v === undefined) { if (!body.innerHTML) body.innerHTML = `<p class="sb-empty">${esc(t("sb.w.loading"))}</p>`; continue; }
    try { body.innerHTML = WRENDER[w.id](v); } catch (e) { body.innerHTML = `<p class="sb-empty lv-warn">${esc(e.message)}</p>`; }
  }
}

// --- Widgets verwalten --------------------------------------------------------
const WM = { rows: [], displays: null };

function setupWidgetManager() {
  $("#sb-wdlg-cancel").onclick = () => $("#sb-wdlg").close();
  $("#sb-wdlg-default").onclick = () => { fillWidgetRows(DEFAULT_LAYOUT); announce(t("sb.wm.default.done")); };
  $("#sb-wdlg-form").onsubmit = (e) => { e.preventDefault(); saveWidgets(); };
  $("#sb-wdisp-apply").onclick = () => saveDisplayWidgets(false);
  $("#sb-wdisp-reset").onclick = () => saveDisplayWidgets(true);
}

function managerLayout() {
  return WM.rows.filter((r) => r.on).map((r) => ({ id: r.id, size: r.size, tall: r.tall }));
}

function fillWidgetRows(layout) {
  const allowed = (SB.data && SB.data.allowed) || WIDGETS.map((w) => w[0]);
  const on = cleanLayout(layout, allowed) || [];
  WM.rows = on.map((w) => ({ ...w, on: true }));
  for (const [id] of WIDGETS) if (allowed.includes(id) && !on.some((w) => w.id === id)) {
    const def = DEFAULT_LAYOUT.find((x) => x.id === id);
    WM.rows.push({ id, size: def ? def.size : "narrow", tall: def ? !!def.tall : false, on: false });
  }
  drawWidgetRows();
}

function drawWidgetRows(focusKey) {
  const ul = $("#sb-wlist");
  ul.innerHTML = "";
  WM.rows.forEach((r, k) => {
    const li = document.createElement("li");
    li.className = "sb-wrow" + (r.on ? " on" : "");
    const cid = `sb-wr-${r.id}`;
    li.innerHTML =
      `<div class="sb-wrow-main"><input type="checkbox" id="${cid}" ${r.on ? "checked" : ""} data-fk="wm:on:${r.id}">` +
      `<label for="${cid}">${icon(WIDGET_ICON[r.id], 20)}<span><b>${esc(wTitle(r.id))}</b>${(SB.data && !SB.data.is_admin) || !["firmware", "health", "peer", "outbox", "certs"].includes(r.id) ? "" : ` <span class="sb-badge">${esc(t("sb.wm.admin"))}</span>`}` +
      `<span class="sb-wdesc">${esc(t("sb.w." + r.id + ".d"))}</span></span></label></div>` +
      `<div class="sb-wrow-opts">` +
      `<label class="sb-vh" for="${cid}-size">${esc(t("sb.wm.size", { name: wTitle(r.id) }))}</label>` +
      `<select id="${cid}-size" data-fk="wm:size:${r.id}" ${r.on ? "" : "disabled"}>${SIZES.map((s) => `<option value="${s}" ${r.size === s ? "selected" : ""}>${esc(t("sb.wm.size." + s))}</option>`).join("")}</select>` +
      `<label class="sb-wtall"><input type="checkbox" data-fk="wm:tall:${r.id}" ${r.tall ? "checked" : ""} ${r.on ? "" : "disabled"}> ${esc(t("sb.wm.tall"))}</label>` +
      `<button type="button" class="sb-btn small" data-fk="wm:up:${r.id}" ${k === 0 || !r.on ? "disabled" : ""} aria-label="${esc(t("sb.wm.up", { name: wTitle(r.id) }))}" title="${esc(t("sb.wm.up", { name: wTitle(r.id) }))}">${icon("arrow-up", 18)}</button>` +
      `<button type="button" class="sb-btn small" data-fk="wm:down:${r.id}" ${!r.on || !WM.rows[k + 1] || !WM.rows[k + 1].on ? "disabled" : ""} aria-label="${esc(t("sb.wm.down", { name: wTitle(r.id) }))}" title="${esc(t("sb.wm.down", { name: wTitle(r.id) }))}">${icon("arrow-down", 18)}</button>` +
      `</div>`;
    li.querySelector(`#${cid}`).onchange = (e) => {
      r.on = e.target.checked;
      // eingeschaltete Widgets stehen oben (ans Ende der aktiven), ausgeschaltete darunter
      WM.rows.splice(k, 1);
      const lastOn = WM.rows.reduce((a, x, i) => (x.on ? i : a), -1);
      WM.rows.splice(r.on ? lastOn + 1 : WM.rows.length, 0, r);
      drawWidgetRows(`wm:on:${r.id}`);
      announce(t(r.on ? "sb.wm.on" : "sb.wm.off", { name: wTitle(r.id) }));
    };
    li.querySelector("select").onchange = (e) => { r.size = e.target.value; };
    li.querySelector(".sb-wtall input").onchange = (e) => { r.tall = e.target.checked; };
    const move = (dir) => {
      const j = k + dir;
      if (j < 0 || j >= WM.rows.length || !WM.rows[j].on) return;
      [WM.rows[k], WM.rows[j]] = [WM.rows[j], WM.rows[k]];
      drawWidgetRows(`wm:${dir < 0 ? "up" : "down"}:${r.id}`);
      announce(t("sb.wm.moved", { name: wTitle(r.id), n: j + 1 }));
    };
    li.querySelector(`[data-fk="wm:up:${r.id}"]`).onclick = () => move(-1);
    li.querySelector(`[data-fk="wm:down:${r.id}"]`).onclick = () => move(1);
    ul.appendChild(li);
  });
  if (focusKey) {
    let e = ul.querySelector(`[data-fk="${CSS.escape(focusKey)}"]`);
    if (e && e.disabled) e = ul.querySelector(`[data-fk="${CSS.escape(focusKey.replace(/:(up|down):/, ":on:"))}"]`);
    if (e) e.focus();
  }
}

async function openWidgetManager() {
  const d = SB.data;
  if (!d || d.mode !== "session") return;
  $("#sb-wdlg-err").textContent = "";
  $("#sb-wdlg-hint").textContent = t(d.user ? "sb.wm.hint" : "sb.wm.hint.local");
  fillWidgetRows(SB.layout || DEFAULT_LAYOUT);
  const box = $("#sb-wdisp");
  box.classList.add("hidden");
  const dlg = $("#sb-wdlg");
  if (!dlg.open) dlg.showModal();
  const first = $("#sb-wlist input");
  if (first) first.focus();
  if (d.is_admin) {
    try {
      const r = await fetch("/api/status/displays", { headers: authHeaders() }).then((x) => (x.ok ? x.json() : null));
      const list = (r && r.displays) || [];
      if (list.length) {
        $("#sb-wdisp-sel").innerHTML = list.map((x) => `<option value="${esc(x.id)}">${esc(x.name)} – ${esc(x.widgets ? t("sb.wm.disp.own", { n: x.widgets.length }) : t("sb.wm.disp.std"))}</option>`).join("");
        box.classList.remove("hidden");
      }
    } catch (_) { /* ohne Liste kein Abschnitt */ }
  }
}

async function saveWidgets() {
  const d = SB.data;
  const layout = managerLayout();
  const err = $("#sb-wdlg-err");
  if (!layout.length) { err.textContent = t("sb.wm.empty"); return; }
  const isDefault = sameLayout(layout, DEFAULT_LAYOUT);
  const ok = $("#sb-wdlg-ok");
  ok.disabled = true;
  try {
    if (d.user) {
      const res = await fetch("/api/auth/prefs", {
        method: "PUT",
        headers: { ...authHeaders(), "Content-Type": "application/json" },
        body: JSON.stringify({ status_widgets: isDefault ? [] : layout }),
      });
      const r = await res.json().catch(() => null);
      if (!res.ok) throw new Error(srvText((r && r.error) || "HTTP " + res.status));
    } else if (isDefault) {
      localStorage.removeItem(LOCAL_LAYOUT);
    } else {
      localStorage.setItem(LOCAL_LAYOUT, JSON.stringify(layout));
    }
    SB.layout = layout;
    $("#sb-wdlg").close();
    announce(t("sb.wm.saved"));
    await refresh();
  } catch (e) {
    err.textContent = t("sb.wm.failed", { msg: e.message });
  } finally {
    ok.disabled = false;
  }
}

async function saveDisplayWidgets(reset) {
  const id = $("#sb-wdisp-sel").value;
  const err = $("#sb-wdlg-err");
  err.textContent = "";
  const layout = managerLayout();
  if (!reset && !layout.length) { err.textContent = t("sb.wm.empty"); return; }
  try {
    const res = await fetch(`/api/status/displays/${encodeURIComponent(id)}`, {
      method: "PUT",
      headers: { ...authHeaders(), "Content-Type": "application/json" },
      body: JSON.stringify({ widgets: reset || sameLayout(layout, DEFAULT_LAYOUT) ? [] : layout }),
    });
    const r = await res.json().catch(() => null);
    if (!res.ok) throw new Error(srvText((r && r.error) || "HTTP " + res.status));
    const opt = $("#sb-wdisp-sel").selectedOptions[0];
    if (opt) opt.textContent = `${r.display.name} – ${r.display.widgets ? t("sb.wm.disp.own", { n: r.display.widgets.length }) : t("sb.wm.disp.std")}`;
    announce(t(reset ? "sb.wm.disp.reset.done" : "sb.wm.disp.done", { name: r.display.name }));
    err.textContent = "";
    $("#sb-wdlg-err").classList.remove("lv-crit");
  } catch (e) {
    err.textContent = t("sb.wm.failed", { msg: e.message });
  }
}

// --- Quittieren ---------------------------------------------------------------
async function ackAlert(id, btn) {
  const d = SB.data;
  let token = d.mode === "session" ? SB.token : SB.ackToken;
  if (!token) { openLogin(id); return; }
  if (btn) {
    btn.disabled = true;
    btn.setAttribute("aria-busy", "true");
    const sp = btn.querySelector("span");
    if (sp) sp.textContent = t("sb.ack.checking");
  }
  try {
    const res = await fetch(`/api/alerts/${id}/ack`, { method: "POST", headers: { Authorization: "Bearer " + token } });
    const r = await res.json().catch(() => null);
    if (res.status === 401 && d.mode === "display") { ackLogout(false); openLogin(id); return; }
    if (!res.ok) throw new Error(srvText((r && r.error) || "HTTP " + res.status));
    if (SB.ackToken) SB.ackUntil = nowS() + ACK_IDLE_S;
    // Der Server prüft das Gerät nach dem Quittieren sofort erneut; die Anzeige zeigt danach den aktuellen Zustand
    announce(t(r && r.rechecked ? "sb.ack.rechecked" : "sb.ack.done"));
    await refresh();
    const h = $("#sb-alerts-h");
    if (document.activeElement === document.body && h) h.focus();
  } catch (e) {
    announce(t("sb.ack.failed", { msg: e.message }));
    if (btn) btn.disabled = false;
  }
}

function openLogin(pendingId) {
  SB.pendingAck = pendingId;
  $("#sb-login-err").textContent = "";
  $("#sb-pass").value = "";
  $("#sb-totp").value = "";
  const dlg = $("#sb-login");
  if (!dlg.open) dlg.showModal();
  $("#sb-user").focus();
}

async function doLogin() {
  const err = $("#sb-login-err");
  err.textContent = "";
  const ok = $("#sb-login-ok");
  ok.disabled = true;
  try {
    const res = await fetch("/api/auth/login", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ username: $("#sb-user").value.trim(), password: $("#sb-pass").value || null, totp_code: $("#sb-totp").value.trim() || null }),
    });
    const r = await res.json().catch(() => null);
    if (!res.ok || !r || !r.token) {
      const code = (r && r.error) || "";
      err.textContent = t("login.err." + code) !== "login.err." + code ? t("login.err." + code) : code || t("sb.login.failed");
      return;
    }
    if (r.must_change_password) {
      await fetch("/api/auth/logout", { method: "POST", headers: { Authorization: "Bearer " + r.token } }).catch(() => {});
      err.textContent = t("sb.login.pwchange");
      return;
    }
    const st = await fetch("/api/auth/status", { headers: { Authorization: "Bearer " + r.token } }).then((x) => x.json()).catch(() => ({}));
    if (!st.can_ack) {
      await fetch("/api/auth/logout", { method: "POST", headers: { Authorization: "Bearer " + r.token } }).catch(() => {});
      err.textContent = t("sb.login.no_right");
      return;
    }
    SB.ackToken = r.token;
    SB.ackUser = r.username || $("#sb-user").value.trim();
    SB.ackUntil = nowS() + ACK_IDLE_S;
    $("#sb-pass").value = "";
    $("#sb-totp").value = "";
    $("#sb-login").close();
    announce(t("sb.login.done", { user: SB.ackUser }));
    renderConn();
    renderAcker();
    const pid = SB.pendingAck;
    SB.pendingAck = null;
    if (pid) await ackAlert(pid, null);
  } finally {
    ok.disabled = false;
  }
}

async function ackLogout(manual) {
  const tok = SB.ackToken;
  SB.ackToken = "";
  SB.ackUser = "";
  if (tok) await fetch("/api/auth/logout", { method: "POST", headers: { Authorization: "Bearer " + tok } }).catch(() => {});
  renderAcker();
  renderConn();
  announce(t(manual ? "sb.logout.done" : "sb.logout.auto"));
}

// --- Start --------------------------------------------------------------------
function init() {
  // Anzeige-Link aus dem URL-Fragment übernehmen und aus der Adresszeile entfernen
  const m = /(?:^#|&)key=([0-9a-fA-F]{64})/.exec(location.hash);
  if (m) {
    localStorage.setItem("avpilot_display_key", m[1]);
    history.replaceState(null, "", location.pathname + location.search);
  }
  SB.key = localStorage.getItem("avpilot_display_key") || "";
  applyI18n();
  applyIcons();
  applyLook();
  setupControls();
  document.title = t("sb.title") + " – " + t("app.title");
  tick();
  setInterval(tick, 1000);
  refresh();
  window.addEventListener("pagehide", () => {
    if (SB.ackToken) fetch("/api/auth/logout", { method: "POST", keepalive: true, headers: { Authorization: "Bearer " + SB.ackToken } }).catch(() => {});
  });
}
init();
