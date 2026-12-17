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
  idle: ["lv-idle", "minus", "sb.lv.idle"],
};
function devLevel(d) {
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
  $("#sb-only-problems").setAttribute("aria-pressed", String(SB.onlyProblems));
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
  $("#sb-only-problems").onclick = () => {
    SB.onlyProblems = !SB.onlyProblems;
    localStorage.setItem("avpilot_sb_problems", SB.onlyProblems ? "1" : "0");
    applyLook();
    render();
  };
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
    const res = await fetch("/api/status/overview", { headers: authHeaders(), cache: "no-store" });
    const d = await res.json().catch(() => null);
    if (res.status === 401 || res.status === 403) {
      const code = (d && d.error) || "";
      showGate(code);
      return; // kein weiterer Abruf ohne gültigen Zugang
    }
    if (!res.ok || !d) throw new Error((d && d.error) || "HTTP " + res.status);
    SB.data = d;
    SB.lastOk = Date.now();
    SB.failedSince = 0;
    $("#sb-gate").classList.add("hidden");
    render();
    noteNewAlerts(d);
  } catch (_) {
    if (!SB.failedSince) SB.failedSince = Date.now();
    renderConn();
  }
  if (!SB.paused) SB.timer = setTimeout(refresh, REFRESH_MS);
}

function showGate(code) {
  SB.data = null;
  for (const id of ["#sb-totals", ".sb-cols"]) $(id).classList.add("hidden");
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
    for (const id of ["#sb-totals", ".sb-cols"]) $(id).classList.remove("hidden");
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
  renderTotals(d);
  renderIfaces(d);
  renderDevices(d);
  renderAlerts(d);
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
      `<span class="${c.crit ? "lv-crit" : ""}">${icon("bell-ring", 16)}${esc(t("sb.n.crit", { n: c.crit }))}</span>` +
      `<span class="${c.warn ? "lv-warn" : ""}">${icon("triangle-alert", 16)}${esc(t("sb.n.warn", { n: c.warn }))}</span>` +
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
    const stCls = x.state === "down" ? "lv-crit" : x.state !== "up" || x.stale ? "lv-warn" : "lv-ok";
    parts.push(
      `<li class="sb-dev lv-${lv}"><div class="sb-dev-name" title="${esc(x.name)}">${esc(x.name)}</div>` +
      `<div class="sb-dev-state ${stCls}">${icon(ic, 18)}<span>${esc(txt)}${extra}</span></div>` +
      `<div class="sb-dev-meta" title="${esc(x.host)}">${esc(x.host)}${x.iface ? " · " + esc(ifLabel(x.iface)) : ""}${x.group ? " · " + esc(x.group) : ""}</div></li>`
    );
  }
  ul.innerHTML = parts.join("");
}

function alertWhat(a) {
  return a.label || a.metric || "";
}
function alertValue(a) {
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
    if (a.acked_at) ack = `<span class="sb-acked">${icon("check-check", 18)}${esc(t("sb.alert.acked_by", { user: a.acked_by || "", time: fmtTime(a.acked_at) }))}</span>`;
    else if (canAckNow(d)) ack = `<button class="sb-btn small" data-ack="${a.id}" data-fk="ack:${a.id}" aria-label="${esc(t("sb.ack.aria", { dev: a.device_name, what: alertWhat(a) }))}">${icon("check", 18)}<span>${esc(t("sb.ack"))}</span></button>`;
    else ack = `<span class="sb-alert-sub">${esc(t("sb.alert.open"))}</span>`;
    const val = alertValue(a);
    return `<tr class="lv-${lv}"><td><span class="sb-sev lv-${lv}">${icon(sev[0], 20)}${esc(sev[1])}</span></td>` +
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

// --- Quittieren ---------------------------------------------------------------
async function ackAlert(id, btn) {
  const d = SB.data;
  let token = d.mode === "session" ? SB.token : SB.ackToken;
  if (!token) { openLogin(id); return; }
  if (btn) btn.disabled = true;
  try {
    const res = await fetch(`/api/alerts/${id}/ack`, { method: "POST", headers: { Authorization: "Bearer " + token } });
    const r = await res.json().catch(() => null);
    if (res.status === 401 && d.mode === "display") { ackLogout(false); openLogin(id); return; }
    if (!res.ok) throw new Error((r && r.error) || "HTTP " + res.status);
    if (SB.ackToken) SB.ackUntil = nowS() + ACK_IDLE_S;
    announce(t("sb.ack.done"));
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
