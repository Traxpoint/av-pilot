/* AV Pilot – Frontend */
// Browser-Einstellungen aus Versionen vor 1.30 (Präfix "sshpilot_") übernehmen.
(function migrateStorage() {
  try {
    for (const k of Object.keys(localStorage)) {
      if (!k.startsWith("sshpilot_")) continue;
      const nk = "avpilot_" + k.slice(9);
      if (localStorage.getItem(nk) === null) localStorage.setItem(nk, localStorage.getItem(k));
      localStorage.removeItem(k);
    }
  } catch (_) { /* localStorage nicht verfügbar */ }
})();
"use strict";

const S = {
  groups: [],
  connections: [],
  keys: [],
  forwards: {},
  token: localStorage.getItem("avpilot_token") || "",
  openAccess: true,
  username: null,
  isAdmin: false,
  totpEnabled: false,
  awaitingLogin: false,
  users: [],
  userGroups: [],
  tabs: [],        // {id, type, title, pane, connId, fit?, onClose}
  activeTab: null,
  editingConn: null,
  editingGroup: null,
};

// ---------------------------------------------------------------------------
// Hilfsfunktionen
// ---------------------------------------------------------------------------
const $ = (sel) => document.querySelector(sel);
const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};
const esc = (s) =>
  String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

// Meldungen (seit v1.93): Fehler bleiben stehen, bis man sie schließt; alle Meldungen
// stehen zusätzlich in der Liste „Letzte Meldungen“ (static/ux.js).
function toast(msg, kind = "ok") { UX.toast(msg, kind); }

function authErrorText(msg) {
  const m = String(msg || "").trim();
  for (const prefix of ["login.err.", "err."]) {
    const key = prefix + m;
    if (I18N_STRINGS.en[key] !== undefined) return t(key);
  }
  // Übrige Server-Meldungen (deutsch) über static/srvmsg.js übersetzen (seit v1.90)
  return typeof srvText === "function" ? srvText(m) : m;
}

// ---------------------------------------------------------------------------
// Eigene Dialoge statt confirm()/prompt() des Browsers (seit v1.90): Knöpfe in der
// Sprache der App, gleiches Aussehen wie die übrigen Dialoge, Esc = Abbrechen,
// Enter = OK. Alle liefern ein Promise.
// ---------------------------------------------------------------------------
let uiDlgDepth = 0;
function uiDialog(o = {}) {
  return new Promise((resolve) => {
    const prevFocus = document.activeElement;
    const back = el("div", "modal-backdrop ui-dlg");
    back.style.zIndex = String(2100 + uiDlgDepth++);
    const box = el("div", "modal ui-dlg-box");
    box.setAttribute("role", o.input || o.choices || o.copy || o.content ? "dialog" : "alertdialog");
    box.setAttribute("aria-modal", "true");
    const titleId = "ui-dlg-t-" + Date.now();
    const title = el("div", "modal-title", o.title || t(o.danger ? "dlg.title.danger" : o.input ? "dlg.title.input" : "dlg.title.confirm"));
    title.id = titleId;
    box.setAttribute("aria-labelledby", titleId);
    const body = el("div", "modal-body");
    if (o.message) {
      const msg = el("p", "ui-dlg-msg", o.message);
      msg.id = titleId + "-m";
      box.setAttribute("aria-describedby", msg.id);
      body.appendChild(msg);
    }
    let inp = null;
    let pick = null;
    if (o.input || o.copy) {
      inp = el(o.multiline ? "textarea" : "input");
      if (!o.multiline) inp.type = o.inputType || "text";
      inp.value = o.value ?? "";
      if (o.placeholder) inp.placeholder = o.placeholder;
      if (o.inputMode) inp.inputMode = o.inputMode;
      if (o.maxLength) inp.maxLength = o.maxLength;
      if (o.copy) { inp.readOnly = true; inp.rows = 3; }
      inp.autocomplete = "off";
      inp.setAttribute("aria-label", o.message || title.textContent);
      body.appendChild(inp);
    }
    if (o.choices) {
      pick = el("div", "ui-dlg-choices");
      pick.setAttribute("role", "radiogroup");
      o.choices.forEach((c, i) => {
        const lab = el("label", "ui-dlg-choice");
        const r = el("input"); r.type = "radio"; r.name = titleId + "-c"; r.value = String(i);
        if (i === (o.selected ?? 0)) r.checked = true;
        const tx = el("span", "", c.label);
        lab.append(r, tx);
        if (c.hint) lab.appendChild(el("small", "muted", c.hint));
        pick.appendChild(lab);
      });
      body.appendChild(pick);
    }
    // Eigener Inhalt: content(body) baut Felder und liefert eine Funktion, die den Wert
    // zurückgibt (undefined = noch ungültig, Dialog bleibt offen)
    const getter = o.content ? o.content(body) : null;
    const foot = el("div", "modal-footer");
    const bCancel = el("button", "btn", o.cancelText || t(o.copy ? "common.close" : "common.cancel"));
    bCancel.type = "button";
    bCancel.setAttribute("data-close", "");
    foot.appendChild(bCancel);
    let bOk = null;
    if (o.copy) {
      bOk = el("button", "btn primary with-icon", t("dlg.copy"));
    } else {
      bOk = el("button", "btn " + (o.danger ? "danger-solid" : "primary"), o.okText || t("dlg.ok"));
    }
    bOk.type = "button";
    bOk.classList.add("ui-dlg-ok");
    if (!o.alertOnly) foot.appendChild(bOk);
    box.append(title, body, foot);
    back.appendChild(box);
    document.body.appendChild(back);
    const done = (val) => {
      uiDlgDepth = Math.max(0, uiDlgDepth - 1);
      back.remove();
      try { if (prevFocus && prevFocus.focus) prevFocus.focus(); } catch (_) { /* egal */ }
      resolve(val);
    };
    const ok = async () => {
      if (o.copy) {
        try { await navigator.clipboard.writeText(inp.value); toast(t("dlg.copied")); done(true); }
        catch (_) { inp.focus(); inp.select(); }
        return;
      }
      if (getter) { const v = getter(); if (v !== undefined) done(v); return; }
      if (pick) { const r = pick.querySelector("input:checked"); done(r ? parseInt(r.value, 10) : null); return; }
      if (inp) { done(inp.value); return; }
      done(true);
    };
    bOk.onclick = ok;
    bCancel.onclick = () => done(o.copy ? true : (inp || pick || getter) ? null : false);
    back.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); bCancel.click(); return; }
      if (e.key === "Enter" && !(o.multiline && e.target === inp) && e.target.tagName !== "BUTTON") { e.preventDefault(); e.stopPropagation(); ok(); return; }
      if (e.key === "Tab") {
        const f = [...box.querySelectorAll("button, input, textarea, select")].filter((x) => !x.disabled && x.offsetParent !== null);
        if (!f.length) return;
        const first = f[0], last = f[f.length - 1];
        if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
        else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
      }
    });
    // Schutz vor dem globalen Esc-Handler (schließt sonst den darunterliegenden Dialog)
    back.addEventListener("keyup", (e) => e.stopPropagation());
    setTimeout(() => {
      const first = getter ? body.querySelector("input, select, textarea") : null;
      if (first) { first.focus(); if (first.select) first.select(); }
      else if (inp) { inp.focus(); if (o.copy || o.selectAll) inp.select(); }
      else if (pick) { (pick.querySelector("input:checked") || pick.querySelector("input")).focus(); }
      else if (o.danger) bCancel.focus();
      else bOk.focus();
    }, 0);
  });
}
/** Ja/Nein-Rückfrage. danger: rote OK-Schaltfläche, Fokus auf Abbrechen. */
function uiConfirm(message, o = {}) { return uiDialog(Object.assign({ message }, o)); }
/** Texteingabe; liefert den Text oder null (Abbrechen). */
function uiPrompt(message, value = "", o = {}) { return uiDialog(Object.assign({ message, value, input: true, selectAll: true }, o)); }
/** Text zum Kopieren anzeigen (statt prompt() als Kopier-Ersatz). */
function uiCopy(message, text, o = {}) { return uiDialog(Object.assign({ message, value: text, copy: true, multiline: String(text).length > 80, title: t("dlg.title.copy") }, o)); }
/** Auswahl aus einer Liste (Radiobuttons); liefert den Index oder null. */
function uiPick(message, choices, o = {}) { return uiDialog(Object.assign({ message, choices }, o)); }
/** Nach außen: läuft gerade ein eigener Dialog? (globale Tastenkürzel ruhen dann) */
function uiDialogOpen() { return uiDlgDepth > 0; }

async function api(path, opts = {}) {
  const headers = Object.assign({}, opts.headers || {});
  if (S.token) headers["Authorization"] = "Bearer " + S.token;
  if (opts.json !== undefined) {
    headers["Content-Type"] = "application/json";
    opts.body = JSON.stringify(opts.json);
  }
  const res = await fetch(path, Object.assign({}, opts, { headers }));
  if (res.status === 403 && !path.startsWith("/api/auth/")) {
    // Server verlangt Passwortwechsel (z. B. Standardpasswort admin/password)
    const d = await res.clone().json().catch(() => null);
    if (d && d.error === "password_change_required") {
      S.mustChangePassword = true;
      showPasswordChange();
      throw new Error(t("pwchange.required"));
    }
  }
  if (res.status === 401 && !path.startsWith("/api/auth/")) {
    if (!S.awaitingLogin) {
      S.awaitingLogin = true;
      showLogin();
    }
    throw new Error(t("login.err.required"));
  }
  let data = null;
  const ct = res.headers.get("content-type") || "";
  if (ct.includes("application/json")) data = await res.json();
  // bekannte Fehlercodes (z. B. device_limit) in der Sprache des Benutzers anzeigen
  if (!res.ok) throw new Error(authErrorText((data && data.error) || `HTTP ${res.status}`));
  return data;
}

// Downloads: Einmal-Ticket (60 s) statt Session-Token in der URL – das Token
// landet so nicht in Browser-Verlauf, Download-Liste oder Proxy-Logs.
async function download(path, filename) {
  try {
    const url = await wsAuthedUrl(path);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename || "";
    document.body.appendChild(a);
    a.click();
    a.remove();
  } catch (e) {
    toast(e.message, "error");
  }
}

// WebSocket-URLs: kurzlebiges Einmal-Ticket (60 s) statt Session-Token in der URL.
// So bleibt das eigentliche Session-Token aus URLs, Logs und Browser-History heraus.
async function wsAuthedUrl(path) {
  path = u(path);
  if (!S.token) return path;
  const r = await fetch("/api/ws/ticket", {
    method: "POST",
    headers: { Authorization: "Bearer " + S.token },
  });
  if (!r.ok) throw new Error("ws_ticket_failed");
  const j = await r.json();
  return path + (path.includes("?") ? "&" : "?") + "ticket=" + encodeURIComponent(j.ticket);
}

// ---------------------------------------------------------------------------
// Login & Sicherheit
// ---------------------------------------------------------------------------
/** SSO-Rückkehr: Einmal-Code aus dem URL-Fragment (#oidc=…) gegen die Sitzung tauschen.
 *  Kein Inline-Skript nötig (CSP script-src 'self'); der Code ist 60 s gültig und einmalig. */
async function oidcExchange() {
  const m = /^#oidc=([0-9a-f]{16,128})$/.exec(location.hash || "");
  if (!m) return;
  history.replaceState(null, "", location.pathname + location.search);
  try {
    const r = await fetch("/api/auth/oidc/exchange", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ticket: m[1] }),
    });
    if (!r.ok) return;
    const j = await r.json();
    if (j.token) {
      S.token = j.token;
      localStorage.setItem("avpilot_token", S.token);
    }
  } catch (_) { /* Anmeldeseite bleibt stehen */ }
}

async function refreshAuthStatus() {
  await oidcExchange();
  try {
    const st = await fetch("/api/auth/status", {
      headers: S.token ? { Authorization: "Bearer " + S.token } : {},
    }).then((r) => r.json());
    S.openAccess = st.open_access;
    S.username = st.username || null;
    S.isAdmin = !!st.is_admin;
    S.totpEnabled = !!st.totp_enabled;
    if (st.authenticated && st.username) noteTotpUser(st.username, S.totpEnabled);
    S.vaultLocked = !!st.vault_locked;
    S.mustChangePassword = !!st.must_change_password;
    UX.sessionWatch(st.authenticated && !st.open_access ? st.session_expires_at : null);
    $("#btn-oidc-login").classList.toggle("hidden", !st.oidc_enabled);
    // Geräte & Überwachung: alle Angemeldeten (Nicht-Admins nur lesend; Backend prüft ebenfalls)
    $("#btn-devices").classList.toggle("hidden", !(st.authenticated || st.open_access));
    $("#btn-status").classList.toggle("hidden", !(st.authenticated || st.open_access));
    $("#btn-side-new-dev").classList.toggle("hidden", SIDE.tab !== "devs" || !S.isAdmin);
    if ((st.authenticated || st.open_access) && !st.must_change_password) startAlertPolling();
    // Logging: nur Admins (Logs enthalten Benutzernamen/IP-Adressen; Backend prüft ebenfalls)
    $("#btn-logs").classList.toggle("hidden", !(st.open_access || (st.authenticated && S.isAdmin)));
    // Einstellungen (Admin-Menü, rechts neben Hilfe): nur angemeldete Mitglieder
    // einer Admin-Gruppe – nicht bei offenem Zugang ohne Benutzer (Backend prüft ebenfalls)
    const appcfgAllowed = !st.open_access && st.authenticated && S.isAdmin;
    $("#btn-appcfg").classList.toggle("hidden", !appcfgAllowed);
    if (!appcfgAllowed) { $("#modal-appcfg").classList.add("hidden"); $("#acfg-guard").classList.add("hidden"); }
    if (appcfgAllowed && !st.must_change_password) checkAppcfgGuard();
    const showUser = !st.open_access && st.authenticated && S.username;
    $("#btn-logout").classList.toggle("hidden", !showUser);
    S.uiPrefs = { lang: st.ui_lang || "", theme: st.ui_theme || "", a11y: !!st.ui_a11y };
    UserMenu.render();
    if (showUser) applyAccountPrefs(S.uiPrefs);
    return st;
  } catch (_) {
    return { open_access: true, authenticated: true };
  }
}

function showLogin() {
  // Fokus nur beim ERSTEN Öffnen setzen – niemals einem Eingabefeld
  // (z. B. Passwort) den Fokus wieder entreißen.
  const wasHidden = $("#modal-login").classList.contains("hidden");
  $("#login-error").classList.add("hidden");
  $("#modal-login .login-head .modal-title").textContent = t("login.title");
  $("#login-username").readOnly = false;
  $("#login-username").value = "";
  $("#login-pw-wrap").classList.remove("hidden");
  loginTotpField(false);
  $("#btn-login").textContent = t("login.btn");
  $("#modal-login").classList.remove("hidden");
  if (wasHidden) $("#login-username").focus();
}

// Feld „Einmalcode“ nur zeigen, wenn es gebraucht wird (seit v1.90): für Konten, die in diesem
// Browser schon mit 2FA angemeldet waren, auf Klick, oder nachdem die Anmeldung ohne Code scheiterte.
// Der Server verrät weiterhin nicht, ob ein Konto 2FA nutzt (Fehler bleibt „Falsches Passwort“).
const TOTP_USERS_KEY = "avpilot_totp_users";
function totpUsers() {
  try { return new Set(JSON.parse(localStorage.getItem(TOTP_USERS_KEY) || "[]")); } catch { return new Set(); }
}
function noteTotpUser(name, on) {
  if (!name) return;
  const set = totpUsers();
  const k = String(name).toLowerCase();
  if (on) set.add(k); else set.delete(k);
  localStorage.setItem(TOTP_USERS_KEY, JSON.stringify([...set].slice(-20)));
}
function loginTotpField(show) {
  const known = totpUsers().has(($("#login-username").value || "").trim().toLowerCase());
  const on = show || known || !!$("#login-totp").value;
  $("#login-totp-wrap").classList.toggle("hidden", !on);
  $("#btn-login-totp-show").classList.toggle("hidden", on);
  return on;
}

// Tresor entsperren: nur Passwort erforderlich (Benutzer ist bereits angemeldet)
function showUnlock() {
  $("#login-error").classList.add("hidden");
  $("#modal-login .login-head .modal-title").textContent = t("login.unlock.title");
  $("#login-username").value = S.username || "";
  $("#login-username").readOnly = true;
  $("#login-pw-wrap").classList.remove("hidden");
  $("#login-totp-wrap").classList.add("hidden");
  $("#btn-login-totp-show").classList.add("hidden");
  $("#btn-login").textContent = t("login.unlock.btn");
  $("#modal-login").classList.remove("hidden");
  $("#login-password").focus();
}

async function doUnlock() {
  try {
    await api("/api/auth/unlock", {
      method: "POST",
      json: { password: $("#login-password").value || null },
    });
    $("#modal-login").classList.add("hidden");
    $("#login-password").value = "";
    $("#login-username").readOnly = false;
    await refreshAuthStatus();
    loadState().catch((e) => toast(e.message, "error"));
    toast(t("login.unlock.done"));
  } catch (err) {
    showLoginError(err.message);
  }
}

function showLoginError(msg) {
  const e = $("#login-error");
  e.textContent = authErrorText(msg);
  e.classList.remove("hidden");
}

async function doLogin() {
  try {
    const r = await api("/api/auth/login", {
      method: "POST",
      json: {
        username: $("#login-username").value.trim() || null,
        password: $("#login-password").value || null,
        totp_code: $("#login-totp").value || null,
      },
    });
    S.token = r.token;
    S.awaitingLogin = false;
    localStorage.setItem("avpilot_token", S.token);
    $("#modal-login").classList.add("hidden");
    // Erzwungener Passwortwechsel direkt nach der Anmeldung: das eben eingegebene
    // Passwort nicht noch einmal abfragen (Feld vorbelegen, bleibt verdeckt).
    if (r.must_change_password) $("#pwchange-cur").value = $("#login-password").value;
    $("#login-password").value = "";
    $("#login-totp").value = "";
    await refreshAuthStatus();
    if (S.mustChangePassword) { showPasswordChange(); return; }
    if (S.vaultLocked) { showUnlock(); return; }
    loadState().catch((e) => toast(e.message, "error"));
  } catch (err) {
    // Ohne Einmalcode gescheitert: das Feld einblenden, es könnte am fehlenden Code liegen
    const wasHidden = $("#login-totp-wrap").classList.contains("hidden");
    if (wasHidden && err.message === t("login.err.invalid_credentials") && !$("#login-username").readOnly) {
      loginTotpField(true);
      const e = $("#login-error");
      e.textContent = t("login.err.invalid_or_totp");
      e.classList.remove("hidden");
      return;
    }
    showLoginError(err.message);
  }
}

// Passwort-Augen in einem Bereich zurücksetzen: Felder wieder verdeckt, Icon/Tooltip "anzeigen"
const PW_EYE_SECONDS = 30;

function hidePwEye(b) {
  clearTimeout(b._pwEyeTimer);
  b._pwEyeTimer = null;
  const input = document.getElementById(b.dataset.pwEye);
  if (input) input.type = "password";
  b.innerHTML = icon("eye", 16);
  b.title = t("conn.password.show30");
  b.setAttribute("aria-label", b.title);
  b.setAttribute("aria-pressed", "false");
}

// Auge: Klartext für 30 Sekunden, danach automatisch wieder verdeckt
function togglePwEye(b) {
  const input = document.getElementById(b.dataset.pwEye);
  if (!input) return;
  if (input.type !== "password") { hidePwEye(b); return; }
  input.type = "text";
  b.innerHTML = icon("eye-off", 16);
  b.title = t("conn.password.hide");
  b.setAttribute("aria-label", b.title);
  b.setAttribute("aria-pressed", "true");
  clearTimeout(b._pwEyeTimer);
  b._pwEyeTimer = setTimeout(() => hidePwEye(b), PW_EYE_SECONDS * 1000);
}

function resetPwEyes(root = document) {
  root.querySelectorAll(".pw-eye").forEach(hidePwEye);
  root.querySelectorAll("[data-pw-match]").forEach(updatePwMatch);
}

// Wiederholungsfeld: zeigt live, ob beide neuen Passwörter übereinstimmen
function updatePwMatch(input) {
  const first = document.getElementById(input.dataset.pwMatch);
  const hint = document.getElementById(input.id + "-match");
  const a = first ? first.value : "", b = input.value;
  const state = !b ? "" : a === b ? "ok" : "bad";
  input.classList.toggle("invalid", state === "bad");
  if (!hint) return;
  hint.className = "pw-match" + (state ? " " + state : "");
  hint.textContent = state === "ok" ? t("pw.match.ok") : state === "bad" ? t("err.pw_mismatch") : "";
}

// Erzwungener Passwortwechsel: blockiert die App, bis ein neues Passwort gesetzt ist
function showPasswordChange() {
  const m = $("#modal-pwchange");
  const wasHidden = m.classList.contains("hidden");
  $("#modal-login").classList.add("hidden");
  $("#pwchange-error").classList.add("hidden");
  if (wasHidden) resetPwEyes(m);
  m.classList.remove("hidden");
  if (wasHidden) ($("#pwchange-cur").value ? $("#pwchange-new") : $("#pwchange-cur")).focus();
}

function showPasswordChangeError(msg) {
  const e = $("#pwchange-error");
  e.textContent = msg;
  e.classList.remove("hidden");
}

async function doForcedPasswordChange() {
  const pw1 = $("#pwchange-new").value;
  const pw2 = $("#pwchange-new2").value;
  if (pw1 !== pw2) {
    $("#pwchange-new2").classList.add("invalid");
    showPasswordChangeError(t("err.pw_mismatch"));
    $("#pwchange-new2").focus();
    return;
  }
  try {
    await api("/api/auth/password", {
      method: "POST",
      json: { current_password: $("#pwchange-cur").value || null, new_password: pw1 },
    });
    ["#pwchange-cur", "#pwchange-new", "#pwchange-new2"].forEach((id) => { $(id).value = ""; });
    $("#pwchange-new2").classList.remove("invalid");
    resetPwEyes($("#modal-pwchange"));
    $("#modal-pwchange").classList.add("hidden");
    await refreshAuthStatus();
    toast(t("sec.pw.changed"));
    if (S.vaultLocked) { showUnlock(); return; }
    loadState().catch((e) => toast(e.message, "error"));
  } catch (err) {
    showPasswordChangeError(authErrorText(err.message));
  }
}

async function doLogout() {
  // Löschungen mit Bedenkzeit jetzt ausführen, solange die Sitzung noch gilt
  await UX.flushDeletes();
  try { await api("/api/auth/logout", { method: "POST" }); } catch (_) {}
  S.token = "";
  localStorage.removeItem("avpilot_token");
  location.reload();
}

// --- Sicherheits-Modal (Konto, Benutzer, Gruppen) ---------------------------
async function openSecurityModal(section) {
  await refreshAuthStatus();
  $("#sec-account-info").textContent = S.openAccess
    ? t("sec.users.empty")
    : `${t("sec.account.loggedin")} ${S.username}${S.isAdmin ? " (Admin)" : ""}`;
  $("#sec-account-info").classList.toggle("muted", S.openAccess);
  document.querySelectorAll(".admin-only").forEach((n) => n.classList.toggle("hidden", !S.isAdmin));
  renderTotpStatus();
  $("#totp-setup").classList.add("hidden");
  if (S.isAdmin) {
    renderGroupPicker();
    renderUsers();
    renderUserGroups();
    renderLdap();
    renderOidc();
    renderSmtp();
    renderAudit();
  }
  resetPwEyes($("#modal-security"));
  $("#modal-security").classList.remove("hidden");
  if (section === "account") {
    // Aus dem Nutzermenü: „Mein Konto“ aufklappen und dorthin springen
    const det = $("#sec-account-info").closest("details");
    if (det) { det.open = true; det.scrollIntoView({ block: "start" }); }
    setTimeout(() => $("#sec-pw-cur").focus(), 0);
  }
}

// E-Mail-Server (SMTP, Admin) – genutzt von der Trap-Benachrichtigung
async function renderSmtp() {
  let c = {};
  try { c = await api("/api/mail/smtp"); } catch (_) {}
  $("#smtp-host").value = c.host || "";
  $("#smtp-port").value = c.port || 587;
  $("#smtp-sec").value = c.security || "starttls";
  $("#smtp-from").value = c.from || "";
  $("#smtp-user").value = c.username || "";
  $("#smtp-pass").value = "";
  $("#smtp-pass").placeholder = c.has_password ? t("dev.secret.saved") : "";
  $("#smtp-clearpass").checked = false;
  $("#smtp-clearpass").closest("label").classList.toggle("hidden", !c.has_password);
  $("#smtp-insecure").checked = !!c.tls_insecure;
  $("#smtp-test-to").placeholder = (c.recipients || []).length ? t("smtp.test.to.default", { r: c.recipients.join(", ") }) : t("smtp.test.to");
  const st = c.status || {};
  const parts = [];
  if (st.last_sent) parts.push(t("mail.last_sent", { t: fmtTime(st.last_sent) }));
  if (st.sent_total) parts.push(t("mail.sent_total", { n: st.sent_total }));
  if (st.last_error) parts.push(t("mail.last_error", { t: fmtTime(st.last_error_at), e: st.last_error }));
  $("#smtp-status").textContent = parts.join(" · ");
}

async function saveSmtp() {
  const body = {
    host: $("#smtp-host").value.trim(),
    port: Number($("#smtp-port").value) || 587,
    security: $("#smtp-sec").value,
    tls_insecure: $("#smtp-insecure").checked,
    from: $("#smtp-from").value.trim(),
    username: $("#smtp-user").value.trim(),
  };
  if ($("#smtp-clearpass").checked) body.password = "";
  else if ($("#smtp-pass").value) body.password = $("#smtp-pass").value;
  try {
    await api("/api/mail/smtp", { method: "PUT", json: body });
    toast(t("dev.saved"), "ok");
    await renderSmtp();
  } catch (e) {
    toast(e.message, "error");
  }
}

async function testSmtp() {
  const b = $("#btn-smtp-test");
  b.disabled = true;
  try {
    await api("/api/mail/test", { method: "POST", json: { to: $("#smtp-test-to").value.trim() } });
    toast(t("mail.test.ok"), "ok");
  } catch (e) {
    toast(e.message, "error");
  } finally {
    b.disabled = false;
    renderSmtp();
  }
}

// Sicherheit öffnen und zum Abschnitt E-Mail-Server springen
async function openSmtpSettings() {
  await openSecurityModal();
  const d = $("#sec-smtp-details");
  d.open = true;
  d.scrollIntoView({ block: "start" });
}

// OIDC/SSO-Konfiguration (Admin)
async function renderOidc() {
  let cfg = {};
  try { cfg = await api("/api/oidc"); } catch (_) {}
  S.oidcCfg = cfg;
  $("#oidc-enabled").checked = !!cfg.enabled;
  $("#oidc-issuer").value = cfg.issuer || "";
  $("#oidc-client-id").value = cfg.client_id || "";
  $("#oidc-client-secret").value = "";
  $("#oidc-client-secret").placeholder = cfg.has_secret ? "••••••••" : t("conn.optional");
  $("#oidc-scopes").value = cfg.scopes || "openid profile email";
  $("#oidc-group-claim").value = cfg.group_claim || "groups";
  $("#oidc-auto-provision").checked = !!cfg.auto_provision;
  let groups = [];
  try { groups = await api("/api/user-groups"); } catch (_) {}
  S.oidcGroups = groups;
  const byId = Object.fromEntries(groups.map((g) => [g.id, g.name]));
  // Alte Teilstring-Regeln tragen ein ~ am Zeilenanfang; alles andere wird genau verglichen
  const legacy = cfg.group_mapping || [];
  $("#oidc-group-mapping").value = [
    ...legacy.map(([needle, gid]) => `~${needle}=${byId[gid] || gid}`),
    ...(cfg.group_mapping_exact || []).map(([needle, gid]) => `${needle}=${byId[gid] || gid}`),
  ].join("\n");
  $("#oidc-map-legacy").hidden = legacy.length === 0;
}

async function saveOidc() {
  const byName = Object.fromEntries((S.oidcGroups || []).map((g) => [g.name.toLowerCase(), g.id]));
  const mapping = [], mappingExact = [];
  for (const raw of $("#oidc-group-mapping").value.split("\n")) {
    const line = raw.trim();
    if (!line) continue;
    const old = line.startsWith("~");
    // am LETZTEN "=" teilen: Gruppenwerte dürfen selbst "=" enthalten (z. B. ein DN)
    const cut = line.lastIndexOf("=");
    if (cut < 0) continue;
    const needle = line.slice(old ? 1 : 0, cut).trim();
    const gname = line.slice(cut + 1).trim();
    const gid = byName[gname.toLowerCase()] || gname;
    if (needle && gid) (old ? mapping : mappingExact).push([needle, gid]);
  }
  const body = {
    enabled: $("#oidc-enabled").checked,
    issuer: $("#oidc-issuer").value.trim(),
    client_id: $("#oidc-client-id").value.trim(),
    client_secret: $("#oidc-client-secret").value || null,
    scopes: $("#oidc-scopes").value.trim() || "openid profile email",
    group_claim: $("#oidc-group-claim").value.trim() || "groups",
    auto_provision: $("#oidc-auto-provision").checked,
    default_groups: (S.oidcCfg && S.oidcCfg.default_groups) || [],
    group_mapping: mapping,
    group_mapping_exact: mappingExact,
  };
  try {
    await api("/api/oidc", { method: "PUT", json: body });
    toast(t("toast.saved.conn"));
    // neu laden: der Server übernimmt ~-Zeilen nur, wenn es sie schon gab
    await renderOidc();
    await refreshAuthStatus();
  } catch (e) { toast(t("toast.error.prefix.save") + e.message, "error"); }
}

// Audit-Log (nur Admins): letzte Ereignisse, neueste zuerst
async function renderAudit() {
  const wrap = $("#audit-list");
  wrap.innerHTML = "";
  let events;
  try {
    events = await api("/api/audit?limit=200");
  } catch (e) {
    wrap.textContent = e.message;
    return;
  }
  if (!events.length) {
    wrap.textContent = t("audit.empty");
    return;
  }
  const table = el("table", "sftp-table audit-table");
  table.innerHTML = `<thead><tr><th>${esc(t("audit.col.time"))}</th><th>${esc(t("audit.col.user"))}</th><th>${esc(t("audit.col.action"))}</th><th>${esc(t("audit.col.detail"))}</th><th>${esc(t("audit.col.ip"))}</th></tr></thead>`;
  const tb = el("tbody");
  for (const ev of events) {
    const tr = el("tr");
    const date = new Date(ev.ts * 1000).toLocaleString(uiLocale());
    tr.innerHTML = `<td>${esc(date)}</td><td>${esc(ev.user)}</td><td><code>${esc(ev.action)}</code></td><td>${esc(ev.detail)}</td><td>${esc(ev.ip || "–")}</td>`;
    tb.appendChild(tr);
  }
  table.appendChild(tb);
  wrap.appendChild(table);
}

function renderTotpStatus() {
  const s = $("#totp-status");
  s.textContent = S.totpEnabled ? t("sec.totp.status.on") : t("sec.totp.status.off");
  s.className = "totp-status " + (S.totpEnabled ? "on" : "off");
  $("#btn-totp-disable").classList.toggle("hidden", !S.totpEnabled);
}

// --- Benutzer anlegen (eigener Dialog) ---------------------------------------
async function openUserModal() {
  $("#nu-name").value = "";
  $("#nu-pass").value = "";
  $("#nu-pass2").value = "";
  $("#nu-name").classList.remove("invalid");
  $("#nu-pass").classList.remove("invalid");
  $("#nu-pass2").classList.remove("invalid");
  resetPwEyes($("#modal-user"));
  const wrap = $("#nu-groups");
  wrap.innerHTML = "";
  let groups = [];
  try { groups = await api("/api/user-groups"); } catch (_) {}
  for (const g of groups) {
    const lbl = el("label", "radio group-check");
    const cb = el("input");
    cb.type = "checkbox"; cb.value = g.id;
    lbl.append(cb, document.createTextNode(" " + g.name + (g.admin ? " (Admin)" : "")));
    wrap.appendChild(lbl);
  }
  validateUserForm();
  $("#modal-user").classList.remove("hidden");
  $("#nu-name").focus();
}

function validateUserForm() {
  const name = $("#nu-name").value.trim();
  const pw = $("#nu-pass").value;
  const pw2 = $("#nu-pass2").value;
  const nameOk = name.length >= 2 && /^[A-Za-z0-9._-]+$/.test(name);
  const pwOk = pw.length >= 8 && pw === pw2;
  $("#btn-nu-create").disabled = !(nameOk && pwOk);
  $("#nu-name").classList.toggle("invalid", name.length > 0 && !nameOk);
  $("#nu-pass").classList.toggle("invalid", pw.length > 0 && pw.length < 8);
  $("#nu-pass2").classList.toggle("invalid", pw2.length > 0 && pw !== pw2);
}

async function createUser() {
  if ($("#nu-pass").value !== $("#nu-pass2").value) {
    toast(t("err.pw_mismatch"), "error");
    return;
  }
  const groups = [...document.querySelectorAll('#nu-groups input[type="checkbox"]:checked')].map((c) => c.value);
  const body = { username: $("#nu-name").value.trim(), password: $("#nu-pass").value, groups };
  try {
    await api("/api/users", { method: "POST", json: body });
    $("#modal-user").classList.add("hidden");
    toast(t("sec.users.created", { name: body.username }));
    renderUsers(); renderUserGroups(); refreshAuthStatus();
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

// --- Passwort eines Benutzers zurücksetzen (Admin, eigener Dialog) ----------
let resetPwUser = null;

function openResetPwModal(u) {
  resetPwUser = u;
  const m = $("#modal-resetpw");
  $("#rp-user").textContent = t("sec.users.resetpw.for", { name: u.username });
  $("#rp-pass").value = "";
  $("#rp-pass2").value = "";
  $("#rp-pass").classList.remove("invalid");
  resetPwEyes(m);
  validateResetPw();
  m.classList.remove("hidden");
  $("#rp-pass").focus();
}

function validateResetPw() {
  const pw = $("#rp-pass").value, pw2 = $("#rp-pass2").value;
  $("#rp-pass").classList.toggle("invalid", pw.length > 0 && pw.length < 8);
  $("#btn-rp-save").disabled = !(pw.length >= 8 && pw === pw2);
}

async function doResetPw() {
  const pw = $("#rp-pass").value;
  if (!resetPwUser) return;
  if (pw !== $("#rp-pass2").value) {
    updatePwMatch($("#rp-pass2"));
    $("#rp-pass2").focus();
    return;
  }
  try {
    await api(`/api/users/${resetPwUser.id}/password`, { method: "POST", json: { new_password: pw } });
    $("#rp-pass").value = "";
    $("#rp-pass2").value = "";
    resetPwEyes($("#modal-resetpw"));
    $("#modal-resetpw").classList.add("hidden");
    resetPwUser = null;
    toast(t("sec.users.pwreset"));
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

// --- Benutzerliste (Admin) ---------------------------------------------------
async function renderUsers() {
  const wrap = $("#users-list");
  wrap.innerHTML = "";
  try { S.users = await api("/api/users"); } catch (err) { toast(authErrorText(err.message), "error"); return; }
  if (S.users.length === 0) {
    wrap.appendChild(el("div", "empty-hint", t("sec.users.empty")));
    return;
  }
  for (const u of S.users) {
    const row = el("div", "key-row user-row");
    row.draggable = true;
    row.dataset.userId = u.id;
    // Deutlicher Drag-Griff
    const handle = iconEl("span", "drag-handle", "grip-vertical");
    handle.title = t("sec.users.draghint2");
    row.appendChild(handle);
    row.addEventListener("dragstart", (e) => {
      e.dataTransfer.setData("text/plain", u.id);
      e.dataTransfer.effectAllowed = "link";
      row.classList.add("dragging");
      $("#dnd-groups-panel").classList.add("dnd-active");
    });
    row.addEventListener("dragend", () => {
      row.classList.remove("dragging");
      $("#dnd-groups-panel").classList.remove("dnd-active");
    });
    // Aufbau: Kopf (Name, Abzeichen, Löschen) · Status · Gruppen-Chips · Aktionen.
    // Jede Zeile bricht für sich um, damit sich nichts überlappt (lange Namen,
    // viele Gruppen, schmale Fenster, längere Texte in en/fr).
    const meta = el("div", "kmeta ucard");
    const ldapBadge = u.ldap ? `<span class="badge-ldap">${t("sec.users.ldapbadge")}</span>` : "";
    const chips = (u.groups || []).map((gid, i) => {
      const name = (u.group_names || [])[i] || gid;
      const rm = t("sec.users.chip.remove", { name });
      return `<span class="group-chip" data-uid="${esc(u.id)}" data-gid="${esc(gid)}" title="${esc(name)}"><span class="chip-label">${esc(name)}</span><button class="chip-x" title="${esc(rm)}" aria-label="${esc(rm)}">${icon("x", 12)}</button></span>`;
    }).join("");
    meta.innerHTML = `<div class="ucard-head"><div class="kname ucard-name">${inlineIcon("user")}<span class="ucard-uname">${esc(u.username)}</span>${u.totp_enabled ? inlineIcon("lock") : ""}${ldapBadge}</div></div>
      <div class="kfp ucard-status">${t("sec.users.col.totp")}: ${u.totp_enabled ? inlineIcon("check") : "–"} · ${t("sec.users.col.status")}: ${u.enabled ? t("sec.users.enabled") : t("sec.users.disabled")}</div>
      <div class="ucard-groups"><span class="ucard-label">${esc(t("sec.users.groups"))}:</span>${chips || `<span class="muted ucard-none">${esc(t("sec.users.nogroups"))}</span>`}</div>`;
    row.appendChild(meta);
    // Gruppen-Chip entfernen
    meta.querySelectorAll(".chip-x").forEach((btn) => {
      btn.onclick = async (e) => {
        e.stopPropagation();
        const chip = btn.closest(".group-chip");
        const uid = chip.dataset.uid, gid = chip.dataset.gid;
        const user = S.users.find((x) => x.id === uid);
        if (!user) return;
        const groups = user.groups.filter((g) => g !== gid);
        try {
          await api(`/api/users/${uid}`, { method: "PUT", json: { groups } });
          renderUsers(); renderUserGroups();
        } catch (err) { toast(authErrorText(err.message), "error"); }
      };
    });
    const acts = el("div", "ucard-actions");
    const bEdit = iconButton("btn small", "pencil", t("sec.users.edit.title"), t("sec.users.edit"), 14);
    bEdit.onclick = () => editUserDialog(u);
    const bPw = iconButton("btn small", "key-round", t("sec.users.resetpw.title"), t("sec.users.resetpw"), 14);
    bPw.onclick = () => openResetPwModal(u);
    acts.append(bEdit, bPw);
    if (u.has_password && u.totp_enabled) {
      const bOnlyTotp = el("button", "btn small", t("sec.users.onlytotp"));
      bOnlyTotp.title = t("sec.users.onlytotp.title");
      bOnlyTotp.onclick = async () => {
        if (!(await uiConfirm(t("sec.users.onlytotp.confirm", { name: u.username }), { danger: true }))) return;
        try {
          await api(`/api/users/${u.id}/password/delete`, { method: "POST", json: {} });
          toast(t("sec.users.onlytotp.done", { name: u.username }));
          renderUsers();
        } catch (err) { toast(authErrorText(err.message), "error"); }
      };
      acts.appendChild(bOnlyTotp);
    }
    if (u.totp_enabled) {
      const bTotp = el("button", "btn small", t("sec.users.totpreset"));
      bTotp.title = t("sec.users.totpreset.title");
      bTotp.onclick = async () => {
        try {
          await api(`/api/users/${u.id}/totp/disable`, { method: "POST", json: {} });
          toast(t("sec.users.totpreset.done", { name: u.username }));
          renderUsers();
        } catch (err) { toast(authErrorText(err.message), "error"); }
      };
      acts.appendChild(bTotp);
    }
    meta.appendChild(acts);
    // Löschen bewusst abgesetzt oben rechts, weg von den häufigen Aktionen
    const bDel = iconEl("button", "btn small danger", "trash-2");
    bDel.title = t("sec.users.delete.title");
    bDel.setAttribute("aria-label", bDel.title);
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("sec.users.delete.confirm", { name: u.username }), { danger: true }))) return;
      // Sofort löschen, ohne Bedenkzeit: ein Konto darf nicht nur gelöscht aussehen
      try {
        await api(`/api/users/${u.id}`, { method: "DELETE" });
        toast(t("sec.users.deleted"));
        renderUsers(); renderUserGroups();
      } catch (err) { toast(authErrorText(err.message), "error"); }
    };
    meta.querySelector(".ucard-head").appendChild(bDel);
    wrap.appendChild(row);
  }
}

// Benutzer bearbeiten: Name und Status in einem Dialog (seit v1.90; vorher Browser-
// Rückfragen, bei denen „Abbrechen“ den Benutzer deaktivierte)
async function editUserDialog(u) {
  const body = await uiDialog({
    title: t("sec.users.edit.title"),
    okText: t("common.save"),
    content: (box) => {
      const lab = el("label");
      lab.appendChild(el("span", "", t("sec.users.username")));
      const name = el("input"); name.type = "text"; name.value = u.username; name.autocomplete = "off"; name.maxLength = 64;
      lab.appendChild(name);
      const sw = el("label", "switch");
      const cb = el("input"); cb.type = "checkbox"; cb.setAttribute("role", "switch"); cb.checked = u.enabled !== false;
      sw.append(cb, el("span", "switch-track"), el("span", "switch-text", t("sec.users.enabled.switch")));
      const hint = el("p", "form-hint", t("sec.users.enabled.hint"));
      box.append(lab, sw, hint);
      return () => {
        const n = name.value.trim();
        if (!n) { name.focus(); toast(t("sec.users.username.required"), "error"); return undefined; }
        return { username: n, enabled: cb.checked };
      };
    },
  });
  if (!body) return;
  if (body.username === u.username && body.enabled === (u.enabled !== false)) return;
  api(`/api/users/${u.id}`, { method: "PUT", json: body })
    .then(() => { toast(t("sec.users.updated")); renderUsers(); })
    .catch((err) => toast(authErrorText(err.message), "error"));
}

// --- Benutzergruppen (Admin) -------------------------------------------------
async function renderUserGroups() {
  const wrap = $("#user-groups-list");
  wrap.innerHTML = "";
  try { S.userGroups = await api("/api/user-groups"); } catch (err) { toast(authErrorText(err.message), "error"); return; }
  if (S.userGroups.length === 0) {
    wrap.appendChild(el("div", "empty-hint", t("sec.groups.empty")));
  }
  for (const g of S.userGroups) {
    const row = el("div", "key-row group-row");
    row.dataset.groupId = g.id;
    row.dataset.dropLabel = t("dnd.dropzone");
    // Drag & Drop-Ziel: Benutzer auf Gruppe ziehen fügt ihn hinzu
    row.addEventListener("dragover", (e) => {
      e.preventDefault();
      e.dataTransfer.dropEffect = "link";
      row.classList.add("drop-target");
    });
    row.addEventListener("dragleave", () => row.classList.remove("drop-target"));
    row.addEventListener("drop", async (e) => {
      e.preventDefault();
      row.classList.remove("drop-target");
      const uid = e.dataTransfer.getData("text/plain");
      const user = S.users.find((x) => x.id === uid);
      if (!user || user.groups.includes(g.id)) return; // bereits Mitglied: No-Op
      try {
        await api(`/api/users/${uid}`, { method: "PUT", json: { groups: [...user.groups, g.id] } });
        toast(t("sec.users.updated"));
        renderUsers(); renderUserGroups();
      } catch (err) { toast(authErrorText(err.message), "error"); }
    });
    const meta = el("div", "kmeta ucard");
    meta.innerHTML = `<div class="ucard-head"><div class="kname ucard-name"><span class="ucard-uname" title="${esc(g.name)}">${esc(g.name)}</span>${g.admin ? '<span class="badge-admin">Admin</span>' : ""}${g.ack_alerts && !g.admin ? `<span class="badge-ack">${esc(t("sec.groups.ack.badge"))}</span>` : ""}</div></div>
      <div class="kfp ucard-status">${t("sec.groups.col.members")}: ${g.members}</div>`;
    row.appendChild(meta);
    const acts = el("div", "ucard-actions");
    const bToggle = iconButton("btn small", g.admin ? "shield-off" : "shield-check",
      t(g.admin ? "sec.groups.admin.revoke.title" : "sec.groups.admin.grant.title"),
      t(g.admin ? "sec.groups.admin.revoke" : "sec.groups.admin.grant"), 14);
    bToggle.onclick = async () => {
      try { await api(`/api/user-groups/${g.id}`, { method: "PUT", json: { admin: !g.admin } }); renderUserGroups(); }
      catch (err) { toast(authErrorText(err.message), "error"); }
    };
    acts.appendChild(bToggle);
    // Recht „Alarme quittieren“ (Admins dürfen es immer)
    if (!g.admin) {
      const bAck = iconButton("btn small", g.ack_alerts ? "bell-off" : "check-check",
        t(g.ack_alerts ? "sec.groups.ack.revoke.title" : "sec.groups.ack.grant.title"),
        t(g.ack_alerts ? "sec.groups.ack.revoke" : "sec.groups.ack.grant"), 14);
      bAck.setAttribute("aria-pressed", String(!!g.ack_alerts));
      bAck.onclick = async () => {
        try { await api(`/api/user-groups/${g.id}`, { method: "PUT", json: { ack_alerts: !g.ack_alerts } }); renderUserGroups(); }
        catch (err) { toast(authErrorText(err.message), "error"); }
      };
      acts.appendChild(bAck);
    }
    meta.appendChild(acts);
    const bDel = iconEl("button", "btn small danger", "trash-2");
    bDel.title = t("sec.groups.delete.title");
    bDel.setAttribute("aria-label", bDel.title);
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("sec.groups.delete.confirm", { name: g.name }), { danger: true }))) return;
      try { await api(`/api/user-groups/${g.id}`, { method: "DELETE" }); toast(t("sec.groups.deleted")); renderUserGroups(); renderUsers(); }
      catch (err) { toast(authErrorText(err.message), "error"); }
    };
    meta.querySelector(".ucard-head").appendChild(bDel);
    wrap.appendChild(row);
  }
}

async function renderGroupPicker() {
  const wrap = $("#nu-groups");
  if (!wrap) return;
  wrap.innerHTML = "";
  let groups = [];
  try { groups = await api("/api/user-groups"); } catch (_) {}
  for (const g of groups) {
    const lbl = el("label", "radio group-check");
    const cb = el("input");
    cb.type = "checkbox"; cb.value = g.id;
    lbl.append(cb, document.createTextNode(" " + g.name + (g.admin ? " (Admin)" : "")));
    wrap.appendChild(lbl);
  }
}

async function createUserGroup() {
  const body = { name: $("#ug-name").value.trim(), admin: $("#ug-admin").checked, ack_alerts: $("#ug-ack").checked };
  if (!body.name) { toast(t("err.group_name_required"), "error"); return; }
  try {
    await api("/api/user-groups", { method: "POST", json: body });
    $("#ug-name").value = ""; $("#ug-admin").checked = false; $("#ug-ack").checked = false;
    toast(t("sec.groups.created", { name: body.name }));
    renderUserGroups(); renderGroupPicker(); renderLdapGroupPickers();
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

// --- LDAP / Active Directory (Admin) -----------------------------------------
let ldapMappingRows = [];

async function renderLdap() {
  if (!S.isAdmin) return;
  let cfg = null, hasPw = false;
  try {
    const r = await api("/api/ldap/config");
    cfg = r.config; hasPw = r.has_service_password;
  } catch (err) { toast(authErrorText(err.message), "error"); return; }
  cfg = cfg || {};
  $("#ldap-enabled").checked = !!cfg.enabled;
  $("#ldap-server").value = cfg.server || "";
  $("#ldap-port").value = cfg.port || 389;
  $("#ldap-ldaps").checked = !!cfg.ldaps;
  $("#ldap-autoprov").checked = cfg.auto_provision !== false;
  $("#ldap-bindtpl").value = cfg.bind_dn_template || "";
  $("#ldap-basedn").value = cfg.base_dn || "";
  $("#ldap-filter").value = cfg.user_filter || "(sAMAccountName={username})";
  $("#ldap-svdn").value = cfg.service_dn || "";
  $("#ldap-svpw").value = "";
  $("#ldap-svpw").placeholder = hasPw ? t("sec.ldap.svpw.ph") : "";
  $("#ldap-starttls").checked = !!cfg.starttls;
  $("#ldap-ca").value = cfg.ca_pem || "";
  // alte Teilstring-Regeln (legacy) zuerst, dann die genau verglichenen
  ldapMappingRows = [
    ...(cfg.group_mapping || []).map(([dn, gid]) => ({ dn, gid, legacy: true })),
    ...(cfg.group_mapping_exact || []).map(([dn, gid]) => ({ dn, gid, legacy: false })),
  ];
  await renderLdapGroupPickers(cfg.default_groups || []);
  drawLdapMapping();
}

async function renderLdapGroupPickers(defGroups) {
  let groups = [];
  try { groups = await api("/api/user-groups"); } catch (_) {}
  const wrap = $("#ldap-defgroups");
  wrap.innerHTML = "";
  for (const g of groups) {
    const lbl = el("label", "radio group-check");
    const cb = el("input");
    cb.type = "checkbox"; cb.value = g.id;
    cb.checked = (defGroups || []).includes(g.id);
    lbl.append(cb, document.createTextNode(" " + g.name));
    wrap.appendChild(lbl);
  }
}

async function drawLdapMapping() {
  let groups = [];
  try { groups = await api("/api/user-groups"); } catch (_) {}
  const wrap = $("#ldap-mapping-list");
  wrap.innerHTML = "";
  ldapMappingRows.forEach((row, i) => {
    const div = el("div", "ldap-map-row");
    const dn = el("input");
    dn.type = "text"; dn.value = row.dn || "";
    dn.placeholder = "cn=av-admins,ou=groups,dc=firma,dc=de";
    dn.oninput = () => (row.dn = dn.value);
    const sel = el("select");
    const none = el("option", "", "–"); none.value = "";
    sel.appendChild(none);
    for (const g of groups) {
      const o = el("option", "", g.name); o.value = g.id;
      if (g.id === row.gid) o.selected = true;
      sel.appendChild(o);
    }
    sel.onchange = () => (row.gid = sel.value);
    const del = iconEl("button", "btn icon danger", "trash-2");
    del.onclick = () => { ldapMappingRows.splice(i, 1); drawLdapMapping(); };
    div.append(dn, sel);
    if (row.legacy) {
      div.classList.add("legacy");
      const badge = el("span", "map-legacy-badge", t("sec.map.legacy"));
      badge.title = t("sec.map.legacywarn");
      const fix = el("button", "btn small", t("sec.map.makeexact"));
      fix.type = "button";
      fix.onclick = () => { row.legacy = false; drawLdapMapping(); };
      div.append(badge, fix);
    }
    div.append(del);
    wrap.appendChild(div);
  });
  $("#ldap-map-legacy").hidden = !ldapMappingRows.some((r) => r.legacy);
}

async function saveLdap() {
  const body = {
    enabled: $("#ldap-enabled").checked,
    server: $("#ldap-server").value.trim(),
    port: parseInt($("#ldap-port").value) || 389,
    ldaps: $("#ldap-ldaps").checked,
    auto_provision: $("#ldap-autoprov").checked,
    bind_dn_template: $("#ldap-bindtpl").value.trim(),
    base_dn: $("#ldap-basedn").value.trim(),
    user_filter: $("#ldap-filter").value.trim(),
    service_dn: $("#ldap-svdn").value.trim(),
    service_password: $("#ldap-svpw").value,
    default_groups: [...document.querySelectorAll('#ldap-defgroups input[type="checkbox"]:checked')].map((c) => c.value),
    starttls: $("#ldap-starttls").checked,
    ca_pem: $("#ldap-ca").value.trim(),
    group_mapping: ldapMappingRows.filter((r) => r.legacy && r.dn.trim() && r.gid).map((r) => [r.dn.trim(), r.gid]),
    group_mapping_exact: ldapMappingRows.filter((r) => !r.legacy && r.dn.trim() && r.gid).map((r) => [r.dn.trim(), r.gid]),
  };
  try {
    await api("/api/ldap/config", { method: "PUT", json: body });
    toast(t("sec.ldap.saved"));
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

async function testLdap() {
  await saveLdap();
  try {
    const r = await api("/api/ldap/test", {
      method: "POST",
      json: { username: $("#ldap-test-user").value.trim(), password: $("#ldap-test-pass").value },
    });
    toast(r.ok ? t("sec.ldap.testok", { msg: srvText(r.message) }) : t("sec.ldap.testfail", { msg: srvText(r.message) }), r.ok ? "ok" : "error");
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

async function changePassword() {
  const pw1 = $("#sec-pw-new").value;
  const pw2 = $("#sec-pw-new2").value;
  if (pw1 !== pw2) {
    $("#sec-pw-new2").classList.add("invalid");
    toast(t("err.pw_mismatch"), "error");
    $("#sec-pw-new2").focus();
    return;
  }
  try {
    await api("/api/auth/password", {
      method: "POST",
      json: {
        current_password: $("#sec-pw-cur").value || null,
        new_password: pw1,
      },
    });
    $("#sec-pw-cur").value = "";
    $("#sec-pw-new").value = "";
    $("#sec-pw-new2").value = "";
    $("#sec-pw-new2").classList.remove("invalid");
    resetPwEyes($("#sec-pw-cur").closest(".pw-stack"));
    toast(t("sec.pw.changed"));
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

async function totpBegin() {
  try {
    const r = await api("/api/auth/totp/begin", { method: "POST", json: {} });
    $("#totp-secret").textContent = r.secret;
    const qrEl = $("#totp-qr");
    qrEl.innerHTML = "";
    if (typeof qrcode !== "undefined") {
      const qr = qrcode(0, "M");
      qr.addData(r.url);
      qr.make();
      qrEl.innerHTML = qr.createSvgTag({ cellSize: 4, margin: 0, scalable: true });
    }
    $("#totp-code").value = "";
    $("#totp-setup").classList.remove("hidden");
  } catch (err) { toast(err.message, "error"); }
}

async function totpEnable() {
  try {
    await api("/api/auth/totp/enable", { method: "POST", json: { code: $("#totp-code").value.trim() } });
    $("#totp-setup").classList.add("hidden");
    await refreshAuthStatus();
    renderTotpStatus();
    toast(t("sec.totp.enabled"));
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

async function totpDisable() {
  const code = await uiPrompt(t("sec.totp.code"), "", { inputMode: "numeric", maxLength: 6, okText: t("sec.totp.disable") });
  if (!code) return;
  try {
    await api("/api/auth/totp/disable", { method: "POST", json: { code: code.trim() } });
    await refreshAuthStatus();
    renderTotpStatus();
    toast(t("sec.totp.disabled"));
  } catch (err) { toast(authErrorText(err.message), "error"); }
}

// ---------------------------------------------------------------------------
// Laden & Rendern
// ---------------------------------------------------------------------------
async function loadState() {
  const st = await api("/api/state");
  S.groups = st.groups;
  S.connections = st.connections;
  S.keys = st.keys;
  S.snippets = st.snippets || [];
  S.forwards = st.forwards || {};
  S.version = st.version || "";
  S.buildTime = st.build_time || "";
  S.networkMode = st.network_mode || "host";
  S.apphub = !!st.apphub;
  $("#disc-bridge-note")?.classList.toggle("hidden", S.networkMode !== "bridge");
  S.stateLoaded = true;
  renderTree();
  // Geräte-Reiter: Verbindungen haben sich evtl. geändert (Klick-Aktion je Gerät)
  // Geräte immer laden: die Startseite zeigt ihren Zustand (seit v1.93)
  loadSideDevices(SIDE.tab === "devs" && !SIDE.loaded);
  UX.renderHome();
  renderForwardsStatus();
  maybeAutoSetup();
}

function groupById(id) { return S.groups.find((g) => g.id === id); }
function connById(id) { return S.connections.find((c) => c.id === id); }

// ---------------------------------------------------------------------------
// Sidebar-Filter & Tastaturnavigation
// ---------------------------------------------------------------------------
function visibleSidebarRows() {
  const sel = SIDE.tab === "devs" ? "#side-dev-tree .dev-node, #side-dev-tree .dev-row" : ".tree-conn";
  return [...document.querySelectorAll(sel)].filter(
    (r) => r.style.display !== "none" && r.offsetParent !== null
  );
}

function focusSidebarRow(idx) {
  const rows = visibleSidebarRows();
  if (!rows.length) return;
  rows[Math.max(0, Math.min(rows.length - 1, idx))].focus();
}

function setupSidebarFilter() {
  const input = $("#sidebar-filter");
  input.addEventListener("input", () => {
    if (SIDE.tab === "devs") { renderSideDevTree(); return; }
    const q = input.value.trim().toLowerCase();
    document.querySelectorAll(".tree-conn").forEach((row) => {
      row.style.display = !q || row.textContent.toLowerCase().includes(q) ? "" : "none";
    });
    document.querySelectorAll(".tree-group").forEach((g) => {
      const headMatch = g.querySelector(".tree-group-head").textContent.toLowerCase().includes(q);
      const anyVisible = [...g.querySelectorAll(".tree-conn")].some((r) => r.style.display !== "none");
      g.style.display = !q || anyVisible || headMatch ? "" : "none";
    });
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      input.value = "";
      input.dispatchEvent(new Event("input"));
      input.blur();
    } else if (e.key === "ArrowDown" || e.key === "Enter") {
      e.preventDefault();
      focusSidebarRow(0);
    }
  });
}

function setupSidebarKeys() {
  $("#side-dev-tree").addEventListener("keydown", (e) => {
    const row = e.target.closest(".dev-node, .dev-row");
    if (!row) return;
    const rows = visibleSidebarRows();
    const i = rows.indexOf(row);
    if (e.key === "ArrowDown") { e.preventDefault(); focusSidebarRow(i + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); focusSidebarRow(i - 1); }
  });
  $("#conn-tree").addEventListener("keydown", async (e) => {
    const row = e.target.closest(".tree-conn");
    if (!row) return;
    const rows = visibleSidebarRows();
    const i = rows.indexOf(row);
    if (e.key === "ArrowDown") { e.preventDefault(); focusSidebarRow(i + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); focusSidebarRow(i - 1); }
    else if (e.key === "Enter") { e.preventDefault(); row.click(); }
    else if (e.key.toLowerCase() === "e" && e.ctrlKey) {
      e.preventDefault();
      const c = connById(row.dataset.id);
      if (c && c.can_edit !== false) openConnModal(c);
    } else if (e.key === "Delete") {
      e.preventDefault();
      const c = connById(row.dataset.id);
      if (c && c.can_edit !== false && (await uiConfirm(t("confirm.delete.conn", { name: c.name }), { danger: true }))) {
        UX.deferDelete(c.name, ["conn:" + c.id], () => api(`/api/connections/${c.id}`, { method: "DELETE", keepalive: true }), () => loadState());
      }
    }
  });
}

// ---------------------------------------------------------------------------
// Globale Tastenkürzel
// ---------------------------------------------------------------------------
function isTyping() {
  const a = document.activeElement;
  return (
    a &&
    (a.tagName === "INPUT" ||
      a.tagName === "TEXTAREA" ||
      a.tagName === "SELECT" ||
      a.isContentEditable ||
      (a.classList && a.classList.contains("xterm-helper-textarea")))
  );
}

function closeTopModal() {
  if (uiDialogOpen()) return;
  const open = [...document.querySelectorAll(".modal-backdrop")].filter(
    (m) => !m.classList.contains("hidden") && m.id !== "modal-login" && m.id !== "modal-pwchange" && !m.classList.contains("ui-dlg")
  );
  const top = open[open.length - 1];
  if (top) { guardedClose(top); return; }
  // Kein Dialog offen: Esc schließt das Fenster „Geräte & Überwachung“, wenn es den Fokus hat
  const win = $("#win-devices");
  if (win && !win.classList.contains("hidden") && win.contains(document.activeElement)) {
    const x = win.querySelector("[data-win-close]");
    if (x) x.click();
  }
}

// ---------------------------------------------------------------------------
// Ungesicherte Eingaben (seit v1.90): Dialoge mit Formular (data-guard) fragen beim
// Schließen per Esc, „Abbrechen“/„Schließen“ oder Fenster-X nach, wenn der Benutzer
// etwas eingegeben, aber nicht gespeichert hat. Speichern schließt direkt (ohne Rückfrage).
// ---------------------------------------------------------------------------
const GUARD_EXTRA = {
  // Einstellungen: eigene Änderungsliste statt Eingabe-Ereignissen
  "modal-appcfg": () => typeof ACFG !== "undefined" && ACFG.changes && Object.keys(ACFG.changes).length > 0,
};
function isGuardDirty(m) {
  if (!m) return false;
  const extra = GUARD_EXTRA[m.id];
  if (extra) return !!extra();
  return m.dataset.dirty === "1";
}
function markGuardClean(m) { if (m) delete m.dataset.dirty; }
async function confirmDiscard(m) {
  if (!isGuardDirty(m)) return true;
  const ok = await uiConfirm(t("dlg.discard"), { title: t("dlg.discard.title"), okText: t("dlg.discard.ok"), cancelText: t("dlg.discard.keep"), danger: true });
  if (ok) markGuardClean(m);
  return ok;
}
async function guardedClose(m) {
  if (!(await confirmDiscard(m))) return false;
  m.classList.add("hidden");
  return true;
}
function setupDirtyGuard() {
  const mark = (e) => {
    if (!e.isTrusted) return;
    const tg = e.target;
    if (!tg || tg.closest("[data-no-guard]") || tg.type === "search" || tg.type === "file") return;
    const m = tg.closest("[data-guard]");
    if (m) m.dataset.dirty = "1";
  };
  document.addEventListener("input", mark, true);
  document.addEventListener("change", mark, true);
  // Beim Öffnen sauber starten
  const obs = new MutationObserver((list) => {
    for (const r of list) {
      const m = r.target;
      if (m.dataset && m.dataset.guard !== undefined && !m.classList.contains("hidden") && r.oldValue && r.oldValue.split(/\s+/).includes("hidden")) markGuardClean(m);
    }
  });
  document.querySelectorAll("[data-guard]").forEach((m) => obs.observe(m, { attributes: true, attributeFilter: ["class"], attributeOldValue: true }));
}

function setupGlobalKeys() {
  window.addEventListener("keydown", (e) => {
    if (e.key === "F1") {
      e.preventDefault();
      UX.help();
      return;
    }
    if (e.key === "Escape") {
      if (!$("#help-lightbox").classList.contains("hidden")) { closeHelpLightbox(); return; }
      closeTopModal();
      return;
    }
    if (isTyping()) return;
    if (e.key === "/" && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      $("#sidebar-filter").focus();
      return;
    }
    if (e.altKey && !e.ctrlKey && !e.metaKey) {
      const k = e.key.toLowerCase();
      if (k === "n") { e.preventDefault(); openConnModal(null); return; }
      if (k === "g") { e.preventDefault(); openGroupModal(null); return; }
      const num = parseInt(k, 10);
      if (num >= 1 && num <= 9) {
        e.preventDefault();
        const tb = S.tabs[num - 1];
        if (tb) activateTab(tb.id);
        return;
      }
    }
    if (e.ctrlKey && !e.altKey && (e.key === "PageDown" || e.key === "PageUp")) {
      e.preventDefault();
      if (!S.tabs.length || !S.activeTab) return;
      const i = S.tabs.findIndex((tb) => tb.id === S.activeTab);
      const n =
        e.key === "PageDown"
          ? (i + 1) % S.tabs.length
          : (i - 1 + S.tabs.length) % S.tabs.length;
      activateTab(S.tabs[n].id);
    }
  });
}

const collapsed = new Set(JSON.parse(localStorage.getItem("avpilot_collapsed") || "[]"));

function renderTree() {
  const root = $("#conn-tree");
  root.innerHTML = "";

  const makeConnRow = (c) => {
    const row = el("div", "tree-conn");
    row.dataset.id = c.id;
    row.tabIndex = 0;
    const proto = c.protocol || "ssh";
    const hasFwd = c.forwards && c.forwards.length > 0;
    const anyRunning = hasFwd && c.forwards.some((r) => (S.forwards[`${c.id}/${r.id}`] || {}).state === "running");
    const name = el("div", "cname");
    const pIcon = inlineIcon(proto === "rdp" ? "monitor" : proto === "vnc" ? "screen-share" : "square-terminal");
    const lockIcon = c.owner && S.username && c.owner.toLowerCase() === S.username.toLowerCase() ? inlineIcon("lock") : "";
    const teamIcon = c.share_credentials ? inlineIcon("users") : "";
    const userHost = proto === "vnc" && !c.username ? `${esc(c.host)}:${c.port}` : `${esc(c.username)}@${esc(c.host)}:${c.port}`;
    name.innerHTML = `${pIcon}${lockIcon}${teamIcon}${esc(c.name)}<span class="chost">${userHost}</span>`;
    row.appendChild(name);
    if (anyRunning) row.appendChild(el("span", "fwd-dot"));
    const acts = el("div", "actions");
    if (proto === "ssh") {
      const bSftp = iconEl("button", "btn icon", "folder-open"); bSftp.title = t("sftp.title");
      bSftp.onclick = (e) => { e.stopPropagation(); openSftpTab(c); };
      acts.appendChild(bSftp);
    }
    const bEdit = iconEl("button", "btn icon", "pencil"); bEdit.title = t("conn.editbtn");
    bEdit.onclick = (e) => { e.stopPropagation(); openConnModal(c); };
    const bDel = iconEl("button", "btn icon danger", "trash-2"); bDel.title = t("common.delete");
    bDel.onclick = async (e) => {
      e.stopPropagation();
      if (!(await uiConfirm(t("confirm.delete.conn", { name: c.name }), { danger: true }))) return;
      UX.deferDelete(c.name, ["conn:" + c.id], () => api(`/api/connections/${c.id}`, { method: "DELETE", keepalive: true }), () => loadState());
    };
    // Nur anbieten, was der Server auch erlaubt (Besitzer oder Admin)
    if (c.can_edit !== false) acts.append(bEdit, bDel);
    row.appendChild(acts);
    row.onclick = () => openConnFor(c);
    return row;
  };

  const grouped = new Map();
  for (const g of S.groups) grouped.set(g.id, []);
  const ungrouped = [];
  for (const c of S.connections) {
    if (UX.gone.has("conn:" + c.id)) continue;
    if (c.group_id && grouped.has(c.group_id)) grouped.get(c.group_id).push(c);
    else ungrouped.push(c);
  }

  for (const g of S.groups) {
    const wrap = el("div", "tree-group");
    if (UX.gone.has("group:" + g.id)) wrap.classList.add("ux-going"); // Löschen läuft, „Rückgängig“ noch möglich
    const head = el("div", "tree-group-head");
    const arrow = iconEl("span", "arrow", collapsed.has(g.id) ? "chevron-right" : "chevron-down", 14);
    const grip = el("span", "grip");
    if (g.color) grip.style.background = g.color;
    head.append(arrow, grip, el("span", "", g.name));
    const spacer = el("span", "spacer");
    head.appendChild(spacer);
    const bEdit = iconEl("button", "btn icon", "pencil");
    bEdit.title = t("conn.editbtn");
    bEdit.onclick = (e) => { e.stopPropagation(); openGroupModal(g); };
    const bDel = iconEl("button", "btn icon danger", "trash-2");
    bDel.title = t("common.delete");
    bDel.onclick = async (e) => {
      e.stopPropagation();
      if (!(await uiConfirm(t("confirm.delete.group", { name: g.name }), { danger: true }))) return;
      UX.deferDelete(g.name, ["group:" + g.id], () => api(`/api/groups/${g.id}`, { method: "DELETE", keepalive: true }), () => loadState(), wrap);
    };
    // Wie bei Verbindungen: Stift und Papierkorb erst beim Überfahren oder mit Tastaturfokus
    if (g.can_manage !== false) { const gActs = el("span", "actions"); gActs.append(bEdit, bDel); head.appendChild(gActs); }
    const items = el("div", "tree-items");
    if (collapsed.has(g.id)) items.style.display = "none";
    for (const c of grouped.get(g.id)) items.appendChild(makeConnRow(c));
    head.onclick = () => {
      if (collapsed.has(g.id)) collapsed.delete(g.id); else collapsed.add(g.id);
      localStorage.setItem("avpilot_collapsed", JSON.stringify([...collapsed]));
      renderTree();
    };
    wrap.append(head, items);
    root.appendChild(wrap);
  }

  for (const c of ungrouped) root.appendChild(makeConnRow(c));

  if (S.connections.length === 0 && S.groups.length === 0) {
    root.appendChild(el("div", "empty-hint", t("side.empty")));
    root.appendChild(UX.emptyActions([["plus", "top.new_conn.title", () => openConnModal(null)]]));
  }
}

// ---------------------------------------------------------------------------
// Seitenleiste: Reiter „Verbindungen“ | „Geräte“ (Geräte-Baum aus Geräte & Überwachung)
// ---------------------------------------------------------------------------
const SIDE = {
  tab: localStorage.getItem("avpilot_sidebar_tab") === "devs" ? "devs" : "conns",
  devs: [],
  loaded: false,
  loading: false,
  timer: null,
  collapsed: new Set(JSON.parse(localStorage.getItem("avpilot_side_dev_collapsed") || "[]")),
};

function setupSideTabs() {
  document.querySelectorAll("#side-tabs .side-tab").forEach((b) => {
    b.onclick = () => setSideTab(b.dataset.sideTab);
  });
  const gb = $("#side-dev-groupby");
  gb.value = localStorage.getItem("avpilot_side_dev_groupby") || "group";
  gb.onchange = () => {
    localStorage.setItem("avpilot_side_dev_groupby", gb.value);
    renderSideDevTree();
  };
  $("#btn-side-dev-refresh").onclick = () => loadSideDevices(true);
  $("#btn-side-dev-open").onclick = () => openDevicesModal("devices");
  $("#btn-side-new-dev").onclick = async () => { await openDevicesModal("devices"); $("#btn-dev-new").click(); };
  setSideTab(SIDE.tab);
}

function setSideTab(tab) {
  SIDE.tab = tab === "devs" ? "devs" : "conns";
  localStorage.setItem("avpilot_sidebar_tab", SIDE.tab);
  const devs = SIDE.tab === "devs";
  document.querySelectorAll("#side-tabs .side-tab").forEach((b) => {
    const on = b.dataset.sideTab === SIDE.tab;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  $("#conn-tree").classList.toggle("hidden", devs);
  $("#side-devs").classList.toggle("hidden", !devs);
  $("#btn-side-new-group").classList.toggle("hidden", devs);
  // Kopf nennt den gewählten Reiter; im Reiter Geräte ersetzt „Gerät hinzufügen“ (Admins) den Gruppen-Knopf
  const title = $("#sidebar-title");
  title.dataset.i18n = devs ? "side.tab.devs" : "side.title";
  title.textContent = t(title.dataset.i18n);
  $("#btn-side-new-dev").classList.toggle("hidden", !devs || !S.isAdmin);
  const input = $("#sidebar-filter");
  input.title = t(devs ? "side.dev.filter.title" : "side.filter.title");
  // Filter gilt für den jeweils sichtbaren Reiter: neu anwenden
  input.dispatchEvent(new Event("input"));
  if (devs && S.stateLoaded) {
    loadSideDevices(!SIDE.loaded);
    if (!SIDE.timer) SIDE.timer = setInterval(() => { if (SIDE.tab === "devs" && !document.hidden) loadSideDevices(false); }, 30000);
  } else if (SIDE.timer) {
    clearInterval(SIDE.timer);
    SIDE.timer = null;
  }
}

async function loadSideDevices(showErrors) {
  if (SIDE.loading) return;
  SIDE.loading = true;
  try {
    const r = await api("/api/devices");
    SIDE.devs = r.devices || [];
    SIDE.loaded = true;
    applyCustomStds(r.custom_standards);
    renderSideDevTree();
    UX.renderHome();
  } catch (e) {
    if (showErrors) {
      const tree = $("#side-dev-tree");
      tree.innerHTML = "";
      tree.appendChild(el("div", "muted dev-empty", e.message));
    }
  } finally {
    SIDE.loading = false;
  }
}

// Wird auch aus dem Fenster „Geräte & Überwachung“ aufgerufen, wenn es neu geladen hat
function syncSideDevices(list) {
  SIDE.devs = list;
  SIDE.loaded = true;
  if (SIDE.tab === "devs") renderSideDevTree();
  UX.renderHome();
}

function renderSideDevTree() {
  const tree = $("#side-dev-tree");
  if (!SIDE.loaded) {
    tree.innerHTML = "";
    tree.appendChild(el("div", "muted dev-empty", t("common.loading")));
    return;
  }
  // Neuzeichnen (z. B. durch die Aktualisierung der Startseite) darf den Tastaturfokus nicht verlieren
  const keep = tree.contains(document.activeElement) ? document.activeElement.dataset.id : null;
  drawDevTree(tree, {
    list: SIDE.devs,
    q: $("#sidebar-filter").value.trim().toLowerCase(),
    groupBy: $("#side-dev-groupby").value,
    collapsed: SIDE.collapsed,
    onCollapse: () => localStorage.setItem("avpilot_side_dev_collapsed", JSON.stringify([...SIDE.collapsed])),
    rerender: renderSideDevTree,
    rowFor: sideDevRow,
  });
  if (keep) {
    const again = [...tree.querySelectorAll(".dev-row")].find((r) => r.dataset.id === keep);
    if (again) again.focus({ preventScroll: true });
  }
  setTimeout(markActiveSideDevice, 0); // connId wird erst nach addTab() gesetzt
}

const sameHost = (a, b) => !!a && !!b && a.trim().toLowerCase() === b.trim().toLowerCase();

// Gespeicherte Verbindungen zu diesem Gerät (gleiche Adresse); bevorzugtes Protokoll zuerst
function connsForDevice(d) {
  const pref = (d.access || {}).protocol;
  return S.connections
    .filter((c) => sameHost(c.host, d.host))
    .sort((a, b) => ((b.protocol || "ssh") === pref) - ((a.protocol || "ssh") === pref) || a.name.localeCompare(b.name));
}

function webUrlOf(d) {
  const ac = d.access || {};
  if (ac.web_url && /^https?:\/\//i.test(ac.web_url)) return ac.web_url;
  if (ac.protocol === "http" || ac.protocol === "https") {
    const host = d.host.includes(":") && !d.host.startsWith("[") ? `[${d.host}]` : d.host;
    return `${ac.protocol}://${host}${ac.port ? `:${ac.port}` : ""}/`;
  }
  return "";
}

function openConnFor(c) {
  UX.recentAdd(c.id);
  if ((c.protocol || "ssh") === "ssh" || c.protocol === "telnet") openTerminalTab(c);
  else openDesktopTab(c);
}

// Neue Verbindung mit den Zugangsdaten des Geräts vorbelegen (wie im Reiter „Zugang“)
function newConnForDevice(d) {
  const ac = d.access || {};
  const proto = ["ssh", "telnet", "rdp", "vnc"].includes(ac.protocol) ? ac.protocol : "ssh";
  openConnModal({ name: d.name, protocol: proto, host: d.host, port: ac.port || { ssh: 22, telnet: 23, rdp: 3389, vnc: 5900 }[proto], username: ac.username || "", bind_device: d.interface || null });
}

async function openDeviceDetails(d) {
  if (DEV.sel !== d.id && !(await devLeaveOk())) return;
  DEV.sel = d.id;
  DEV.view = "device";
  DEV.tab = "general";
  DEV.clear = new Set();
  openDevicesModal("devices");
}

// Standardaktion beim Klick: vorhandene Verbindung öffnen, sonst Weboberfläche,
// sonst neue Verbindung vorbelegen (falls ein Zugangsprotokoll eingetragen ist), sonst Details
function sideDevAction(d) {
  const conns = connsForDevice(d);
  if (conns.length) return { kind: "conn", conn: conns[0], title: t("side.dev.act.conn", { name: conns[0].name }) };
  const web = webUrlOf(d);
  if (web) return { kind: "web", url: web, title: t("side.dev.act.web") };
  if (["ssh", "telnet", "rdp", "vnc"].includes((d.access || {}).protocol)) return { kind: "new", title: t("side.dev.act.new") };
  return { kind: "view", title: t("side.dev.act.view") };
}

function runSideDevAction(d) {
  const a = sideDevAction(d);
  if (a.kind === "conn") openConnFor(a.conn);
  else if (a.kind === "web") window.open(a.url, "_blank", "noopener,noreferrer");
  else if (a.kind === "new") newConnForDevice(d);
  else openDeviceView(d);
}

function sideDevRow(d, depth) {
  const row = el("div", "dev-row side-dev-row");
  row.dataset.host = (d.host || "").toLowerCase();
  row.dataset.id = d.id;
  row.setAttribute("role", "treeitem");
  row.tabIndex = 0;
  row.style.paddingLeft = `${6 + depth * 12}px`;
  const act = sideDevAction(d);
  row.title = `${d.name} – ${d.host}\n${devStatusText(d)}${d.demo ? `\n${t("demo.badge.title")}` : ""}\n${t("side.dev.click")}: ${act.title}`;
  devRowContent(row, d);
  const acts = el("div", "actions");
  const conns = connsForDevice(d);
  for (const c of conns.slice(0, 2)) {
    const proto = c.protocol || "ssh";
    const b = iconEl("button", "btn icon", proto === "rdp" ? "monitor" : proto === "vnc" ? "screen-share" : "square-terminal");
    b.title = t("side.dev.act.conn", { name: `${c.name} (${proto.toUpperCase()})` });
    b.setAttribute("aria-label", b.title);
    b.onclick = (e) => { e.stopPropagation(); openConnFor(c); };
    acts.appendChild(b);
  }
  const web = webUrlOf(d);
  if (web) {
    const b = iconEl("button", "btn icon", "external-link");
    b.title = t("side.dev.act.web") + `\n${web}`;
    b.setAttribute("aria-label", t("side.dev.act.web"));
    b.onclick = (e) => { e.stopPropagation(); window.open(web, "_blank", "noopener,noreferrer"); };
    acts.appendChild(b);
  }
  const bNew = iconEl("button", "btn icon", "plus");
  bNew.title = t("side.dev.act.new");
  bNew.setAttribute("aria-label", bNew.title);
  bNew.onclick = (e) => { e.stopPropagation(); newConnForDevice(d); };
  const bInfo = iconEl("button", "btn icon", "activity");
  bInfo.title = t("side.dev.act.view.tip");
  bInfo.setAttribute("aria-label", t("side.dev.act.view"));
  bInfo.onclick = (e) => { e.stopPropagation(); openDeviceView(d); };
  acts.append(bNew, bInfo);
  row.appendChild(acts);
  row.onclick = () => runSideDevAction(d);
  row.onkeydown = (e) => {
    if (e.key === "Enter") { e.preventDefault(); runSideDevAction(d); }
    else if (e.key.toLowerCase() === "i" && e.ctrlKey) { e.preventDefault(); openDeviceView(d); }
  };
  return row;
}

// Gerät der aktiven Verbindung in der Seitenleiste hervorheben
function markActiveSideDevice() {
  const active = S.tabs.find((tb) => tb.id === S.activeTab);
  const c = active && active.connId ? connById(active.connId) : null;
  const host = c ? (c.host || "").toLowerCase() : "";
  const devId = active && active.devId;
  document.querySelectorAll("#side-dev-tree .side-dev-row").forEach((n) => n.classList.toggle("active", devId ? n.dataset.id === devId : !!host && n.dataset.host === host));
}

// ---------------------------------------------------------------------------
// Geräteansicht im Hauptfenster (Tab „dev“): Werte, Erreichbarkeit und Auswertung der
// Verfügbarkeit. Öffnet sich über den Aktivitäts-Knopf/Strg+I in der Seitenleiste (der Klick
// auf ein Gerät verbindet weiter). Das Fenster „Geräte & Überwachung“ bleibt unverändert.
// ---------------------------------------------------------------------------
const DEVVIEW_REFRESH_MS = 30000;

// Dauer kompakt: 45 s, 12 min, 3 h 5 min, 2 d 4 h
// Formate kommen seit v1.90 aus static/fmt.js (gleich in App, Statusanzeige und Einzelfenster)
function fmtDur(s) {
  return durFmt(s);
}

function fmtPct(v) {
  if (v == null) return "–";
  return v >= 99.995 ? pctFmt(100, 0) : pctFmt(v, v >= 99 ? 2 : 1);
}

function openDeviceView(d) {
  const open = S.tabs.find((tb) => tb.type === "dev" && tb.devId === d.id);
  if (open) {
    activateTab(open.id);
    open.reload();
    return open;
  }
  const pane = el("div", "pane devview-pane");
  const root = el("div", "devview");
  pane.appendChild(root);
  let timer = null;
  const entry = addTab("dev", d.name, pane, () => clearInterval(timer));
  entry.devId = d.id;
  entry.reload = () => renderDeviceView(entry, root);
  pane.dataset.devId = d.id;
  renderDeviceView(entry, root, d);
  // Live-Aktualisierung nur, solange der Tab sichtbar ist
  timer = setInterval(() => {
    if (S.activeTab === entry.id && !document.hidden) renderDeviceView(entry, root);
  }, DEVVIEW_REFRESH_MS);
  setTimeout(markActiveSideDevice, 0);
  return entry;
}

async function renderDeviceView(entry, root, initial) {
  if (entry.busy) return;
  entry.busy = true;
  try {
    if (!root.firstChild) {
      if (initial) drawDevViewHead(root, initial, true);
      root.appendChild(el("div", "muted small devview-loading", t("common.loading")));
    }
    const enc = encodeURIComponent(entry.devId);
    let r, a, h24, h30;
    try {
      [r, a, h24, h30] = await Promise.all([
        api(`/api/devices/${enc}`),
        api(`/api/devices/${enc}/availability`),
        api(`/api/devices/${enc}/history?hours=24`),
        api(`/api/devices/${enc}/history?hours=720`),
      ]);
    } catch (e) {
      root.innerHTML = "";
      root.appendChild(el("div", "err devview-err", e.message));
      return;
    }
    const d = r.device;
    entry.title = d.name;
    const lbl = entry.tabEl.querySelector(".tab-label");
    if (lbl && lbl.lastChild) lbl.lastChild.textContent = d.name;
    entry.tabEl.title = `${d.name} – ${d.host}`;
    const scroll = root.scrollTop;
    root.innerHTML = "";
    drawDevViewHead(root, d, false, r.read_only, entry);
    root.appendChild(devViewAvailability(a, h24, h30, d));
    root.appendChild(devViewValues(d));
    // Messwerte, Schwellen und Alarme wie im Überwachungs-Reiter (nur lesend für Nicht-Admins)
    const met = devMetricsBlock(d);
    met.classList.add("devview-card");
    root.appendChild(met);
    root.scrollTop = scroll;
  } finally {
    entry.busy = false;
  }
}

function drawDevViewHead(root, d, loading, ro, entry) {
  const head = el("div", "devview-head");
  const big = el("div", "devview-icon");
  const first = primaryStd(d.standards);
  big.innerHTML = first ? `<span class="av-dot ${avCls(first)}">${icon(AV_BY_KEY[first].icon, 22)}</span>` : icon("server", 26);
  head.appendChild(big);
  const txt = el("div", "devview-head-text");
  const name = el("div", "devview-name");
  const dot = el("span", devDotCls(d));
  dot.setAttribute("role", "img");
  dot.setAttribute("aria-label", t(`dev.status.${devStatus(d)}`));
  name.append(dot, document.createTextNode(d.name));
  const mark = devAlarmMark(d, 16);
  if (mark) name.appendChild(mark);
  if (d.demo) name.appendChild(el("span", "demo-badge", t("demo.badge")));
  txt.appendChild(name);
  txt.appendChild(el("div", "muted", [d.host, d.group, d.kind_effective ? t("kind." + d.kind_effective) : ""].filter(Boolean).join(" · ")));
  if ((d.standards || []).length) txt.appendChild(avBadges(d.standards, d.evidence, false, d.variants));
  head.appendChild(txt);
  if (!loading) {
    const acts = el("div", "devview-actions");
    // Gleiche Aktionen wie im Fenster „Geräte & Überwachung“ (devQuickActions)
    const quick = devQuickActions(d, "view");
    while (quick.firstChild) acts.appendChild(quick.firstChild);
    if (!ro) {
      const bPoll = iconButton("btn with-icon", "refresh-cw", t("dev.poll.title"), t("dev.poll"));
      bPoll.onclick = async () => {
        bPoll.disabled = true;
        try {
          const nd = await api(`/api/devices/${encodeURIComponent(d.id)}/poll`, { method: "POST" });
          const st = nd.status || {};
          toast(st.state === "up" ? t("dev.poll.ok") : (st.error || t("dev.status." + (st.state || "unknown"))), st.state === "up" ? "ok" : "error");
          if (entry) entry.reload();
          loadSideDevices(false);
        } catch (e) {
          toast(e.message, "error");
        } finally {
          bPoll.disabled = false;
        }
      };
      acts.appendChild(bPoll);
    }
    head.appendChild(acts);
  }
  root.appendChild(head);
}

// Abschnitt Verfügbarkeit: Zustand seit, Kennzahlen je Zeitraum, 24-h-Streifen, 30 Tage, Ausfälle
function devViewAvailability(a, h24, h30, d) {
  const card = el("section", "devview-card devview-avail");
  card.appendChild(el("h3", "devview-title", t("devview.avail.title")));
  // Zustand jetzt
  const now = el("div", `devview-state ${a.state}`);
  const since = a.since ? (a.since_exact ? t("devview.since", { t: fmtTime(a.since), d: fmtDur(a.now - a.since) }) : t("devview.since.min", { d: fmtDur(a.now - a.since) })) : "";
  const alv = devAlarm(d);
  now.innerHTML = `<span class="status-dot ${a.state}"></span><b>${esc(t("dev.status." + a.state))}</b>${since ? ` <span class="muted">${esc(since)}</span>` : ""}` +
    (alv ? `<span class="alarm-mark ${alv} devview-alarm">${icon(ALARM_ICON[alv], 15)} <b>${esc(devAlarmText(d))}</b></span>` : "");
  card.appendChild(now);
  if (!a.first) {
    card.appendChild(el("div", "muted dev-placeholder", t("devview.avail.empty")));
    return card;
  }
  // Kennzahlen je Zeitraum
  const grid = el("div", "avail-grid");
  for (const p of a.periods) {
    const tl = el("div", "avail-tile" + (p.availability == null ? " none" : p.availability < 99 ? " bad" : p.availability < 99.9 ? " warn" : " good"));
    tl.appendChild(el("div", "avail-range muted small", t("devview.range." + p.days)));
    tl.appendChild(el("div", "avail-pct", fmtPct(p.availability)));
    const lines = [
      t("devview.outages", { n: p.outages }),
      p.downtime ? t("devview.downtime", { d: fmtDur(p.downtime) }) : t("devview.nodowntime"),
    ];
    tl.appendChild(el("div", "muted small", lines.join(" · ")));
    if (p.covered_from) tl.appendChild(el("div", "muted small avail-cover", t("devview.covered", { t: fmtTime(p.covered_from) })));
    tl.title = [
      t("devview.tip.polls", { n: p.polls, d: p.polls_down }),
      p.longest ? t("devview.tip.longest", { d: fmtDur(p.longest) }) : "",
      p.mttr != null ? t("devview.tip.mttr", { d: fmtDur(p.mttr) }) : "",
      p.mtbf != null ? t("devview.tip.mtbf", { d: fmtDur(p.mtbf) }) : "",
    ].filter(Boolean).join("\n");
    grid.appendChild(tl);
  }
  card.appendChild(grid);
  // Kennzahlen 30 Tage als Zeile (MTTR/MTBF erklärt im Tooltip)
  const p30 = a.periods.find((p) => p.days === 30);
  if (p30 && p30.outages) {
    const kv = el("div", "avail-kpis small");
    const add = (label, val, tip) => {
      const s = el("span", "", "");
      s.innerHTML = `<span class="muted">${esc(label)}</span> <b>${esc(val)}</b>`;
      if (tip) s.title = tip;
      kv.appendChild(s);
    };
    add(t("devview.kpi.longest"), fmtDur(p30.longest));
    if (p30.mttr != null) add("MTTR", fmtDur(p30.mttr), t("devview.kpi.mttr.tip"));
    if (p30.mtbf != null) add("MTBF", fmtDur(p30.mtbf), t("devview.kpi.mtbf.tip"));
    card.appendChild(kv);
  }
  // 24 Stunden als Streifen (15-min-Fenster)
  card.appendChild(el("div", "devview-sub", t("devview.last24")));
  card.appendChild(availStrip(h24, 96));
  // 30 Tage je Kalendertag (lokale Zeit)
  card.appendChild(el("div", "devview-sub", t("devview.last30")));
  card.appendChild(availDays(h30, 30));
  const legend = el("div", "hist-legend muted small");
  legend.innerHTML = ["up", "mixed", "down", "none"].map((k) => `<span><i class="hist-cell ${k}"></i>${esc(t("hist.leg." + k))}</span>`).join("");
  card.appendChild(legend);
  // Ausfälle
  card.appendChild(el("div", "devview-sub", t("devview.outlist", { n: a.outages_total })));
  if (!a.outages.length) {
    card.appendChild(el("div", "muted small", t("devview.nooutages")));
  } else {
    const table = el("table", "sftp-table audit-table outage-table");
    table.innerHTML = `<thead><tr><th>${esc(t("devview.col.start"))}</th><th>${esc(t("devview.col.end"))}</th><th class="num">${esc(t("devview.col.dur"))}</th><th>${esc(t("devview.col.cause"))}</th></tr></thead>`;
    const tb = el("tbody");
    const LIMIT = 10;
    a.outages.forEach((o, i) => {
      const row = el("tr", (o.end ? "" : "outage-open") + (i >= LIMIT ? " out-more hidden" : ""));
      const end = o.end ? fmtTime(o.end) : t("devview.ongoing");
      row.innerHTML = `<td>${esc(fmtTime(o.start))}</td><td>${esc(end)}</td><td class="num">${o.approx ? "≈ " : ""}${esc(fmtDur(o.secs))}</td>` +
        `<td>${o.error ? esc(srvText(o.error)) : `<span class="muted">${esc(o.approx ? t("devview.approx") : "–")}</span>`}</td>`;
      if (o.approx) row.title = t("devview.approx.tip");
      tb.appendChild(row);
    });
    table.appendChild(tb);
    card.appendChild(table);
    if (a.outages.length > LIMIT) {
      const b = el("button", "btn small link", t("met.more", { n: a.outages.length - LIMIT }));
      b.title = t("devview.more.tip");
      b.onclick = () => {
        const open = b.dataset.open === "1";
        tb.querySelectorAll("tr.out-more").forEach((r) => r.classList.toggle("hidden", open));
        b.dataset.open = open ? "0" : "1";
        b.textContent = open ? t("met.more", { n: a.outages.length - LIMIT }) : t("met.less");
      };
      card.appendChild(b);
    }
  }
  return card;
}

function availCellCls(b) {
  return b.n === 0 ? "none" : b.down === 0 ? "up" : b.up === 0 ? "down" : "mixed";
}

function availStrip(h, n) {
  const box = el("div", "");
  const strip = el("div", "hist-strip");
  strip.setAttribute("role", "img");
  strip.setAttribute("aria-label", t("hist.strip.aria", { a: h.availability == null ? "–" : numFmt(h.availability, 2) }));
  for (const b of histBins(h, n)) {
    const cell = el("span", "hist-cell " + availCellCls(b));
    cell.title = `${fmtTime(Math.round(b.from))} – ${fmtTime(Math.round(b.to))}\n` + (b.n ? t("hist.cell", { u: b.up, d: b.down }) : t("hist.nodata"));
    strip.appendChild(cell);
  }
  box.appendChild(strip);
  const axis = el("div", "hist-axis muted small");
  axis.append(el("span", "", fmtTime(h.from)), el("span", "", fmtTime(h.to)));
  box.appendChild(axis);
  return box;
}

// Tagesbalken: Höhe = Verfügbarkeit des Tages, Farbe wie im Streifen
function availDays(h, days) {
  const box = el("div", "avail-days");
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const bins = [];
  for (let i = days - 1; i >= 0; i--) {
    const from = new Date(today);
    from.setDate(today.getDate() - i);
    const to = new Date(from);
    to.setDate(from.getDate() + 1);
    bins.push({ from: from.getTime() / 1000, to: to.getTime() / 1000, up: 0, down: 0, n: 0, day: from });
  }
  for (const p of h.points) {
    const b = bins.find((x) => p.ts >= x.from && p.ts < x.to);
    if (b) { b.up += p.up; b.down += p.down; b.n += p.n; }
  }
  for (const b of bins) {
    const pct = b.up + b.down ? (b.up * 100) / (b.up + b.down) : null;
    const col = el("div", "avail-day");
    const bar = el("span", "hist-cell " + availCellCls(b));
    // auch 90 % sollen sichtbar niedriger sein: Skala 90..100 %
    bar.style.height = pct == null ? "100%" : `${Math.max(8, Math.min(100, (pct - 90) * 10))}%`;
    col.appendChild(bar);
    col.title = `${b.day.toLocaleDateString(uiLocale())}\n` + (pct == null ? t("hist.nodata") : `${fmtPct(pct)} · ${t("hist.cell", { u: b.up, d: b.down })}`);
    box.appendChild(col);
  }
  const wrap = el("div", "");
  wrap.appendChild(box);
  const axis = el("div", "hist-axis muted small");
  axis.append(el("span", "", bins[0].day.toLocaleDateString(uiLocale())), el("span", "", t("devview.dayscale")), el("span", "", bins[bins.length - 1].day.toLocaleDateString(uiLocale())));
  wrap.appendChild(axis);
  return wrap;
}

// Abschnitt Werte: letzte Abfrage, Antwortzeit, Schnittstellen, Systemdaten
function devViewValues(d) {
  const card = el("section", "devview-card");
  card.appendChild(el("h3", "devview-title", t("devview.values.title")));
  const s = d.status || {};
  const rows = [];
  const add = (k, v) => { if (v != null && v !== "") rows.push([k, v]); };
  add(t("devview.v.checked"), s.checked_at ? `${fmtTime(s.checked_at)}${devStale(d) ? ` (${t("dev.status.stale")})` : ""}` : t("dev.status.unknown"));
  const how = [];
  if (s.snmp_ok != null) how.push(`SNMP ${s.snmp_ok ? "✓" : "✗"}`);
  if (s.tcp_ok != null) how.push(`TCP ${s.tcp_ok ? "✓" : "✗"}`);
  if (s.api_ok != null) how.push(`API ${s.api_ok ? "✓" : "✗"}`);
  if (s.reach_ok != null) how.push(`${t("dev.status.how.reach")} ${s.reach_ok ? "✓" : "✗"}`);
  add(t("devview.v.checks"), how.join(" · "));
  add(t("devview.v.interval"), d.check_interval ? ivLabel(d.check_interval) : d.demo ? "" : t("dev.status.off"));
  if (s.error && devStatus(d) !== "up") add(t("devview.v.error"), srvText(s.error));
  add(t("devview.v.uptime"), uptimeFmt(s.uptime));
  if (s.ifs_up != null || s.ifs_down != null) add(t("devview.v.ifs"), t("devview.v.ifs.val", { u: s.ifs_up ?? 0, d: s.ifs_down ?? 0 }));
  add(t("dev.f.vendor"), [d.vendor, d.model].filter(Boolean).join(" "));
  if (d.platform) add(t("devview.v.platform"), [d.platform.model, d.platform.firmware ? `FW ${d.platform.firmware}` : "", d.platform.role].filter(Boolean).join(" · "));
  add(t("dev.f.location"), d.location);
  add(t("dev.f.mac"), d.mac);
  add("sysName", d.sys_name);
  add("sysDescr", d.sys_descr);
  add(t("devview.v.monitored"), d.monitored ? t("devview.v.monitored.yes") : t("devview.v.monitored.no"));
  const dl = el("dl", "devview-kv");
  for (const [k, v] of rows) {
    dl.appendChild(el("dt", "muted", k));
    dl.appendChild(el("dd", "", String(v)));
  }
  card.appendChild(dl);
  return card;
}

// ---------------------------------------------------------------------------
// Tabs
// ---------------------------------------------------------------------------
function addTab(type, title, pane, onClose) {
  const id = "tab-" + Math.random().toString(36).slice(2);
  const tab = el("div", "tab");
  tab.id = id;
  tab.setAttribute("role", "tab");
  tab.setAttribute("aria-selected", "false");
  tab.tabIndex = -1;
  if (!pane.id) pane.id = id + "-panel";
  pane.setAttribute("role", "tabpanel");
  pane.setAttribute("aria-labelledby", id);
  tab.setAttribute("aria-controls", pane.id);
  const tabIcon = type === "term" ? "square-terminal" : type === "sftp" ? "folder" : type === "dev" ? "activity" : "monitor";
  const tabLabel = el("span", "tab-label");
  tabLabel.innerHTML = inlineIcon(tabIcon);
  tabLabel.appendChild(document.createTextNode(title));
  tab.append(tabLabel);
  const close = iconEl("button", "close", "x", 14);
  close.title = t("tab.close");
  // Schließen per Tastatur: Entf auf dem Reiter (ein Knopf im Reiter wäre verschachtelt)
  close.tabIndex = -1;
  close.setAttribute("aria-hidden", "true");
  tab.title = t("tab.keys.title", { name: title });
  tab.appendChild(close);
  $("#tabbar").appendChild(tab);
  $("#tabcontent").appendChild(pane);
  $("#welcome").style.display = "none";

  const entry = { id, type, title, pane, tabEl: tab, onClose };
  tab.onclick = () => activateTab(id);
  close.onclick = (e) => { e.stopPropagation(); closeTab(id); };
  S.tabs.push(entry);
  activateTab(id);
  return entry;
}

function activateTab(id) {
  S.activeTab = id;
  for (const tb of S.tabs) {
    const on = tb.id === id;
    tb.tabEl.classList.toggle("active", on);
    tb.tabEl.setAttribute("aria-selected", on ? "true" : "false");
    // Reiter per Tab erreichbar nur im Barrierefreiheits-Modus (sonst Alt+1…9)
    tb.tabEl.tabIndex = on && A11y.on ? 0 : -1;
    tb.pane.classList.toggle("active", on);
  }
  const active = S.tabs.find((tb) => tb.id === id);
  if (active && active.fit) setTimeout(() => active.fit(), 30);
  document.querySelectorAll(".tree-conn").forEach((n) =>
    n.classList.toggle("active", active && active.connId === n.dataset.id));
  setTimeout(markActiveSideDevice, 0); // connId wird erst nach addTab() gesetzt
}

function closeTab(id) {
  const i = S.tabs.findIndex((tb) => tb.id === id);
  if (i < 0) return;
  const tb = S.tabs[i];
  if (tb.onClose) tb.onClose();
  tb.tabEl.remove();
  tb.pane.remove();
  S.tabs.splice(i, 1);
  if (S.tabs.length === 0) {
    $("#welcome").style.display = "";
    S.activeTab = null;
  } else if (S.activeTab === id) {
    activateTab(S.tabs[Math.max(0, i - 1)].id);
  }
}

// Reiterleiste per Tastatur: ←/→/Pos1/Ende wechseln, Entf schließt
function setupTabbarKeys() {
  $("#tabbar").addEventListener("keydown", (e) => {
    const tabEl = e.target.closest(".tab");
    if (!tabEl) return;
    const i = S.tabs.findIndex((tb) => tb.tabEl === tabEl);
    if (i < 0) return;
    let n = -1;
    if (e.key === "ArrowRight") n = (i + 1) % S.tabs.length;
    else if (e.key === "ArrowLeft") n = (i - 1 + S.tabs.length) % S.tabs.length;
    else if (e.key === "Home") n = 0;
    else if (e.key === "End") n = S.tabs.length - 1;
    else if (e.key === "Delete") {
      e.preventDefault();
      closeTab(S.tabs[i].id);
      const cur = S.tabs.find((tb) => tb.id === S.activeTab);
      if (cur) cur.tabEl.focus();
      return;
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      // In die Sitzung springen (Terminal o. ä.)
      const f = S.tabs[i].pane.querySelector(".xterm-helper-textarea, canvas[tabindex], input, button");
      if (f) f.focus();
      return;
    }
    if (n < 0) return;
    e.preventDefault();
    activateTab(S.tabs[n].id);
    S.tabs[n].tabEl.focus();
  });
}

// ---------------------------------------------------------------------------
// Barrierefreiheits-Modus (pro Benutzer, wie Farbschema am Konto gespeichert)
// ---------------------------------------------------------------------------
const A11y = {
  saving: 0,
  on: (() => { try { return localStorage.getItem("avpilot_a11y") === "1"; } catch (_) { return false; } })(),
  apply() {
    document.documentElement.dataset.a11y = this.on ? "on" : "off";
    for (const tb of S.tabs) {
      tb.tabEl.tabIndex = this.on && tb.id === S.activeTab ? 0 : -1;
      for (const term of tb.terms || []) {
        term.options.screenReaderMode = this.on;
        term.options.cursorBlink = !this.on;
      }
    }
    for (const id of ["#umenu-a11y", "#prefs-a11y"]) {
      const cb = $(id);
      if (cb) cb.checked = this.on;
    }
  },
  // save=false: nur übernehmen (Vorgabe des Kontos beim Login)
  set(on, save = true) {
    const changed = this.on !== !!on;
    this.on = !!on;
    try {
      if (this.on) localStorage.setItem("avpilot_a11y", "1");
      else localStorage.removeItem("avpilot_a11y");
    } catch (_) { /* privat */ }
    this.apply();
    if (save) {
      if (changed) toast(t(this.on ? "a11y.now.on" : "a11y.now.off"));
      // Während des Speicherns darf ein gleichzeitiger Status-Abruf den alten Wert nicht zurückholen
      this.saving = (this.saving || 0) + 1;
      savePrefs({ a11y: this.on })
        .catch((e) => toast(e.message, "error"))
        .finally(() => { this.saving--; });
    }
  },
  init() { this.apply(); },
};

// ---------------------------------------------------------------------------
// Nutzermenü: Design (Hell/Dunkel/wie Betriebssystem) + Barrierefreiheit
// ---------------------------------------------------------------------------
const UserMenu = {
  isOpen() { return !$("#user-menu").classList.contains("hidden"); },
  render() {
    const named = prefsOnAccount();
    const chip = $("#user-chip");
    chip.innerHTML = inlineIcon("user", 16) +
      (named ? `<span class="user-chip-name">${esc(S.username)}${S.isAdmin ? " (Admin)" : ""}</span>` : "");
    const btn = $("#btn-user-menu");
    const label = named ? t("umenu.title.user", { name: S.username }) : t("umenu.title");
    btn.title = label;
    btn.setAttribute("aria-label", label);
    const head = $("#umenu-head");
    head.innerHTML = inlineIcon("user", 16);
    head.append(named ? S.username : t("umenu.personal"));
    if (named && S.isAdmin) head.append(el("span", "muted", "(Admin)"));
    $("#umenu-where").textContent = t(named ? "umenu.where.account" : "umenu.where.local");
    $("#umenu-account").classList.toggle("hidden", !named);
    fillLangSelect($("#umenu-lang"));
    A11y.apply();
    Theme.updateButtons();
  },
  open() {
    this.render();
    $("#user-menu").classList.remove("hidden");
    $("#btn-user-menu").setAttribute("aria-expanded", "true");
    const cur = $("#user-menu [data-umenu-theme][aria-checked='true']") || $("#user-menu [data-umenu-theme]");
    cur.focus();
  },
  close(refocus = true) {
    if (!this.isOpen()) return;
    $("#user-menu").classList.add("hidden");
    $("#btn-user-menu").setAttribute("aria-expanded", "false");
    if (refocus) $("#btn-user-menu").focus();
  },
  init() {
    const btn = $("#btn-user-menu");
    const menu = $("#user-menu");
    btn.onclick = () => (this.isOpen() ? this.close() : this.open());
    menu.querySelectorAll("[data-umenu-theme]").forEach((b) => {
      b.onclick = () => Theme.set(b.dataset.umenuTheme);
    });
    // Radiogruppe: Pfeiltasten wählen
    menu.querySelector(".umenu-theme").addEventListener("keydown", (e) => {
      if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) return;
      e.preventDefault();
      const bs = [...menu.querySelectorAll("[data-umenu-theme]")];
      const i = bs.indexOf(document.activeElement);
      const n = (i + (e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 1) + bs.length) % bs.length;
      Theme.set(bs[n].dataset.umenuTheme);
      bs[n].focus();
    });
    $("#umenu-a11y").onchange = (e) => A11y.set(e.target.checked);
    $("#umenu-lang").onchange = (e) => changeUiLang(e.target);
    $("#umenu-account").onclick = () => {
      this.close(false);
      openSecurityModal("account");
    };
    menu.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.stopPropagation(); this.close(); }
    });
    document.addEventListener("mousedown", (e) => {
      if (this.isOpen() && !e.target.closest(".user-menu-wrap")) this.close(false);
    });
    menu.addEventListener("focusout", (e) => {
      if (this.isOpen() && e.relatedTarget && !e.relatedTarget.closest(".user-menu-wrap")) this.close(false);
    });
    this.render();
  },
};

// ---------------------------------------------------------------------------
// Dialoge: Rolle und Titel immer (unsichtbar); Fokus hinein, festhalten und
// zurück nur im Barrierefreiheits-Modus
// ---------------------------------------------------------------------------
const Dialogs = {
  seq: 0,
  SEL: ".modal-backdrop, .help-lightbox, .app-window",
  FOCUSABLE: 'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
  isOpen(d) { return d.isConnected && !d.classList.contains("hidden") && d.getClientRects().length > 0; },
  modal(d) { return !d.classList.contains("app-window"); },
  box(d) { return d.classList.contains("modal-backdrop") ? d.querySelector(".modal") || d : d; },
  focusables(root) {
    // checkVisibility erkennt auch Inhalt geschlossener <details> (nicht fokussierbar)
    const vis = (e) => (e.checkVisibility ? e.checkVisibility({ visibilityProperty: true, contentVisibilityAuto: true }) : e.getClientRects().length > 0);
    return [...root.querySelectorAll(this.FOCUSABLE)].filter((e) => vis(e) && !e.closest(".hidden"));
  },
  prepare(d) {
    const box = this.box(d);
    if (this.modal(d)) {
      if (!box.getAttribute("role")) box.setAttribute("role", "dialog");
      box.setAttribute("aria-modal", "true");
    }
    if (!box.hasAttribute("aria-labelledby") && !box.hasAttribute("aria-label")) {
      const ttl = box.querySelector(".modal-title, .win-title, h2, h3");
      if (ttl) {
        if (!ttl.id) ttl.id = "dlg-title-" + ++this.seq;
        box.setAttribute("aria-labelledby", ttl.id);
      }
    }
    // Felder, die nur einen Tooltip haben: Name für Screenreader
    box.querySelectorAll("input[title], select[title], textarea[title]").forEach((f) => {
      if (f.hasAttribute("aria-label") || f.closest("label") || (f.id && box.querySelector(`label[for="${f.id}"]`))) return;
      f.setAttribute("aria-label", f.title);
    });
  },
  opened(d) {
    const active = document.activeElement;
    d._opener = active && active !== document.body && !d.contains(active) ? active : null;
    this.prepare(d);
    if (!A11y.on) return;
    setTimeout(() => {
      if (!this.isOpen(d) || d.contains(document.activeElement)) return; // Dialog setzt Fokus selbst
      const box = this.box(d);
      const list = this.focusables(box);
      const body = box.querySelector(".modal-body, .win-body") || box;
      const first =
        box.querySelector("[autofocus]") ||
        this.focusables(body).find((e) => /^(INPUT|SELECT|TEXTAREA)$/.test(e.tagName) && !e.readOnly) ||
        list.find((e) => !e.classList.contains("modal-close") && !e.classList.contains("win-btn")) ||
        list[0];
      if (first) first.focus();
      else { box.tabIndex = -1; box.focus(); }
    }, 60);
  },
  closed(d) {
    const op = d._opener;
    d._opener = null;
    if (!A11y.on) return;
    const a = document.activeElement;
    if (!a || a === document.body || d.contains(a)) {
      if (op && op.isConnected && op.getClientRects().length) op.focus();
    }
  },
  top() {
    const open = [...document.querySelectorAll(this.SEL)].filter((d) => this.modal(d) && this.isOpen(d));
    return open[open.length - 1] || null;
  },
  watch(d) {
    if (d._dlgWatched) return;
    d._dlgWatched = true;
    let was = this.isOpen(d);
    if (was) this.opened(d);
    new MutationObserver(() => {
      const now = !d.classList.contains("hidden");
      if (now === was) return;
      was = now;
      if (now) this.opened(d);
      else this.closed(d);
    }).observe(d, { attributes: true, attributeFilter: ["class"] });
  },
  init() {
    document.querySelectorAll(this.SEL).forEach((d) => this.watch(d));
    // Später erzeugte Dialoge (direkt an <body> gehängt)
    new MutationObserver((muts) => {
      for (const m of muts) {
        for (const n of m.addedNodes) {
          if (n.nodeType === 1 && n.matches(this.SEL)) this.watch(n);
        }
        for (const n of m.removedNodes) {
          if (n.nodeType === 1 && n._dlgWatched && n._opener) this.closed(n);
        }
      }
    }).observe(document.body, { childList: true });
    // Tab/Umschalt+Tab bleiben im obersten modalen Dialog
    document.addEventListener("keydown", (e) => {
      if (e.key !== "Tab" || !A11y.on) return;
      const d = this.top();
      if (!d) return;
      const list = this.focusables(this.box(d));
      if (!list.length) { e.preventDefault(); return; }
      const first = list[0];
      const last = list[list.length - 1];
      const a = document.activeElement;
      if (!this.box(d).contains(a)) { e.preventDefault(); (e.shiftKey ? last : first).focus(); }
      else if (e.shiftKey && a === first) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && a === last) { e.preventDefault(); first.focus(); }
    }, true);
  },
};

// ---------------------------------------------------------------------------
// Persönliche Einstellungen (Sprache, Farbschema) – am Konto gespeichert
// ---------------------------------------------------------------------------
// Auswählbare Sprachen: alle in i18n.js vorhandenen (Name in der jeweiligen Sprache)
const UI_LANG_NAMES = (() => {
  const known = typeof I18N_LANGS !== "undefined" ? Object.fromEntries(I18N_LANGS) : {};
  const fallback = { de: "Deutsch", en: "English", fr: "Français" };
  const out = {};
  for (const code of Object.keys(I18N_STRINGS)) out[code] = known[code] || fallback[code] || code;
  return out;
})();

// Sprache des Browsers (ohne feste Vorgabe des Benutzers)
function browserLang() {
  const nav = (navigator.language || navigator.userLanguage || "en").toLowerCase();
  const code = nav.split(/[-_]/)[0];
  return I18N_STRINGS[code] ? code : "en";
}

// Persönliche Einstellungen gelten nur mit Benutzerkonto (nicht bei offenem Zugang)
function prefsOnAccount() {
  return !S.openAccess && !!S.username;
}

// Einstellungen des Kontos übernehmen (beim Login/Seitenstart): Farbschema sofort,
// Sprache per Neuladen – aber nie, solange Verbindungen offen sind.
function applyAccountPrefs(p) {
  if (p.theme && p.theme !== Theme.mode) Theme.set(p.theme, false);
  if (!A11y.saving && !!p.a11y !== A11y.on) A11y.set(!!p.a11y, false);
  let cur = "";
  try { cur = localStorage.getItem("avpilot_lang") || ""; } catch (_) { /* privat */ }
  if ((p.lang || "") === cur) return;
  try {
    if (p.lang) localStorage.setItem("avpilot_lang", p.lang);
    else localStorage.removeItem("avpilot_lang");
  } catch (_) { return; }
  if ((p.lang || browserLang()) !== LANG && !S.tabs.length) location.reload();
}

// Einzelne Einstellung am Konto speichern (bei offenem Zugang nur im Browser)
async function savePrefs(change) {
  if (!prefsOnAccount()) return;
  const r = await api("/api/auth/prefs", { method: "PUT", json: change });
  S.uiPrefs = { lang: r.ui_lang || "", theme: r.ui_theme || "", a11y: !!r.ui_a11y };
}

// Sprache der Oberfläche (Nutzermenü; bis v1.89 auch Hilfe → „Persönlich“)
function fillLangSelect(sel) {
  let fixed = "";
  try { fixed = localStorage.getItem("avpilot_lang") || ""; } catch (_) { /* privat */ }
  sel.innerHTML = "";
  const optAuto = el("option", "", t("prefs.lang.auto", { lang: UI_LANG_NAMES[browserLang()] }));
  optAuto.value = "";
  sel.append(optAuto);
  for (const [code, name] of Object.entries(UI_LANG_NAMES)) {
    const o = el("option", "", name);
    o.value = code;
    o.lang = code;
    sel.append(o);
  }
  sel.value = fixed;
  sel.dataset.fixed = fixed;
}

async function changeUiLang(sel) {
  const lang = sel.value;
  const note = $("#umenu-lang-note");
  try {
    await savePrefs({ lang });
  } catch (e) {
    toast(e.message, "error");
    sel.value = sel.dataset.fixed || "";
    return;
  }
  sel.dataset.fixed = lang;
  try {
    if (lang) localStorage.setItem("avpilot_lang", lang);
    else localStorage.removeItem("avpilot_lang");
  } catch (_) { /* privat */ }
  const target = lang || browserLang();
  if (target === LANG) { note.classList.add("hidden"); toast(t("prefs.saved")); return; }
  const doReload = () => {
    try { sessionStorage.setItem("avpilot_open_umenu", "1"); } catch (_) { /* egal */ }
    location.reload();
  };
  if (!S.tabs.length) { doReload(); return; }
  // Offene Verbindungen nicht ungefragt trennen
  note.innerHTML = "";
  const btn = el("button", "btn primary small", t("prefs.reload.btn"));
  btn.type = "button";
  btn.title = t("prefs.reload.title");
  btn.onclick = doReload;
  note.append(el("span", "", t("prefs.reload.hint", { n: S.tabs.length })), btn);
  note.classList.remove("hidden");
}

// ---------------------------------------------------------------------------
// Farbschema (Auto = OS, Tageszeit, Hell, Dunkel)
// ---------------------------------------------------------------------------
const Theme = {
  mode: localStorage.getItem("avpilot_theme") || "auto",
  isDark: true,
  mq: window.matchMedia("(prefers-color-scheme: dark)"),
  computeDark() {
    if (this.mode === "dark") return true;
    if (this.mode === "light") return false;
    if (this.mode === "time") {
      const h = new Date().getHours();
      return h < 7 || h >= 19; // nachts dunkel, tagsüber hell
    }
    return this.mq.matches; // "auto": OS-Einstellung folgen
  },
  apply() {
    this.isDark = this.computeDark();
    document.documentElement.dataset.theme = this.isDark ? "dark" : "light";
    const termTheme = this.isDark ? TERM_THEME_DARK : TERM_THEME_LIGHT;
    for (const tb of S.tabs) {
      for (const term of tb.terms || []) {
        term.options.theme = termTheme;
      }
    }
    this.updateButtons();
  },
  // save=false: nur übernehmen (z. B. Vorgabe des Kontos beim Login)
  set(mode, save = true) {
    this.mode = mode;
    localStorage.setItem("avpilot_theme", mode);
    this.apply();
    if (save && ["auto", "light", "dark"].includes(mode)) {
      savePrefs({ theme: mode }).catch((e) => toast(e.message, "error"));
    }
  },
  updateButtons() {
    // Nutzermenü und Hilfe → Persönlich zeigen immer dasselbe
    document.querySelectorAll("[data-umenu-theme]").forEach((b) => {
      b.setAttribute("aria-checked", b.dataset.umenuTheme === this.mode ? "true" : "false");
      b.tabIndex = b.dataset.umenuTheme === this.mode || !["light", "dark", "auto"].includes(this.mode) ? 0 : -1;
    });
    document.querySelectorAll("[data-prefs-theme]").forEach((b) => {
      b.classList.toggle("active", b.dataset.prefsTheme === this.mode);
    });
  },
  init() {
    this.mq.addEventListener("change", () => {
      if (this.mode === "auto") this.apply();
    });
    // Tageszeit-Modus (falls gespeichert): minütlich neu bewerten
    setInterval(() => {
      if (this.mode === "time") this.apply();
    }, 60000);
    this.apply();
    this.updateButtons();
  },
};

// ---------------------------------------------------------------------------
// Terminal
// ---------------------------------------------------------------------------
const TERM_THEME_DARK = {
  background: "#14161b", foreground: "#e6e8ee", cursor: "#e6e8ee",
  selectionBackground: "#3b4252", black: "#3b4252", red: "#bf616a",
  green: "#a3be8c", yellow: "#ebcb8b", blue: "#81a1c1", magenta: "#b48ead",
  cyan: "#88c0d0", white: "#e5e9f0", brightBlack: "#4c566a",
  brightRed: "#bf616a", brightGreen: "#a3be8c", brightYellow: "#ebcb8b",
  brightBlue: "#81a1c1", brightMagenta: "#b48ead", brightCyan: "#8fbcbb", brightWhite: "#eceff4",
};

const TERM_THEME_LIGHT = {
  background: "#f8f9fb", foreground: "#1f2329", cursor: "#1f2329",
  selectionBackground: "#c9d7ee", black: "#3b4252", red: "#bf616a",
  green: "#4c7a3d", yellow: "#a06d00", blue: "#1c71d8", magenta: "#9141ac",
  cyan: "#2a7f8e", white: "#39404a", brightBlack: "#6b7280",
  brightRed: "#bf616a", brightGreen: "#4c7a3d", brightYellow: "#a06d00",
  brightBlue: "#1c71d8", brightMagenta: "#9141ac", brightCyan: "#2a7f8e", brightWhite: "#ffffff",
};

// Schriftgröße aller Terminals (global, persistiert)
const FONT_KEY = "avpilot_fontsize";
function currentFontSize() {
  return Math.min(28, Math.max(8, parseInt(localStorage.getItem(FONT_KEY)) || 14));
}

async function openTerminalTab(conn) {
  const isTelnet = (conn.protocol || "ssh") === "telnet";
  if (isTelnet && !(await uiConfirm(t("telnet.warn"), { danger: true, okText: t("dev.quick.connect", { p: "Telnet" }) }))) return;

  const pane = el("div", "pane");
  if (isTelnet) {
    const warn = el("div", "telnet-warn", t("telnet.banner"));
    pane.appendChild(warn);
  }
  // Toolbar: Split-Buttons (bis zu 4 Terminals im Raster)
  const toolbar = el("div", "term-tab-toolbar");
  const bSplitH = iconEl("button", "btn small", "columns-2"); bSplitH.title = t("term.split.h");
  const bSplitV = iconEl("button", "btn small", "rows-2"); bSplitV.title = t("term.split.v");
  const bBcast = iconEl("button", "btn small", "radio-tower"); bBcast.title = t("term.broadcast");
  toolbar.append(bSplitH, bSplitV, bBcast);
  const splitBox = el("div", "term-split split-1");
  pane.append(toolbar, splitBox);

  const state = { panes: [], dir: "h", broadcast: false };
  bBcast.onclick = () => {
    state.broadcast = !state.broadcast;
    bBcast.classList.toggle("active", state.broadcast);
    toast(t(state.broadcast ? "term.broadcast.on" : "term.broadcast.off"));
  };
  const entry = addTab("term", conn.name, pane, () => {
    state.panes.slice().forEach((p) => p.close());
  });
  entry.connId = conn.id;
  entry.terms = [];

  function updateLayout() {
    const n = Math.min(4, splitBox.childElementCount || 1);
    let cls = "term-split split-" + n;
    if ((n === 2 || n === 3) && state.dir === "v") cls += "v";
    splitBox.className = cls;
    bSplitH.disabled = bSplitV.disabled = state.panes.length >= 4;
  }

  // Verbindungswahl für einen neuen Bereich
  function chooseConnection(cb) {
    if (state.panes.length >= 4) return;
    const chooserEl = el("div", "term-pane chooser");
    const box = el("div", "term-chooser");
    box.appendChild(el("div", "term-chooser-title", t("term.split.choose")));
    const sel = el("select");
    const sshConns = S.connections.filter((x) => (x.protocol || "ssh") === "ssh");
    for (const cc of sshConns) {
      const o = el("option", "", cc.name);
      o.value = cc.id;
      if (cc.id === conn.id) o.selected = true;
      sel.appendChild(o);
    }
    const btns = el("div", "term-chooser-btns");
    const open = el("button", "btn primary small", t("term.split.open"));
    const cancel = iconEl("button", "btn small", "x");
    cancel.title = t("term.split.cancel");
    btns.append(open, cancel);
    box.append(sel, btns);
    chooserEl.appendChild(box);
    splitBox.appendChild(chooserEl);
    updateLayout();
    open.onclick = () => {
      const c = connById(sel.value) || conn;
      chooserEl.remove();
      updateLayout();
      cb(c);
    };
    cancel.onclick = () => {
      chooserEl.remove();
      updateLayout();
    };
  }

  function addPane(c) {
    const paneEl = el("div", "term-pane");
    const head = el("div", "term-pane-head");
    const nameEl = el("span", "term-pane-name", c.name);
    const closeB = iconEl("button", "btn icon", "x");
    closeB.title = t("term.pane.close");
    head.append(nameEl, el("span", "spacer"), closeB);
    const body = el("div", "term-pane-body");
    paneEl.append(head, body);
    splitBox.appendChild(paneEl);

    const term = new Terminal({
      theme: Theme.isDark ? TERM_THEME_DARK : TERM_THEME_LIGHT,
      fontSize: currentFontSize(), cursorBlink: !A11y.on, scrollback: 5000,
      screenReaderMode: A11y.on,
      fontFamily: '"Cascadia Code", "JetBrains Mono", ui-monospace, Menlo, Consolas, monospace',
    });
    const fit = new FitAddon.FitAddon();
    term.loadAddon(fit);
    const search = new SearchAddon.SearchAddon();
    term.loadAddon(search);
    term.open(body);
    entry.terms.push(term);

    const proto = location.protocol === "https:" ? "wss" : "ws";
    const wsPath = (c.protocol || "ssh") === "telnet" ? "/ws/telnet" : "/ws/terminal";
    let ws = null;
    // Ende oder Fehlschlag der Sitzung: Leiste mit Ursache, „Erneut verbinden“ und
    // „Verbindung bearbeiten“ statt nur einer Textzeile (seit v1.93, static/ux.js).
    const tail = UX.termTail();
    const connect = async () => {
      UX.paneEndClear(body);
      tail.reset();
      let url;
      try { url = await wsAuthedUrl(`${wsPath}?connection_id=${c.id}`); } catch (e) { toast(e.message, "error"); return; }
      const sock = new WebSocket(`${proto}://${location.host}${url}`);
      ws = sock;
      p.ws = sock;
      sock.binaryType = "arraybuffer";
      sock.onopen = () => p.fitAndNotify();
      sock.onmessage = (ev) => { const b = new Uint8Array(ev.data); tail.add(b); term.write(srvTermBytes(b)); };
      sock.onclose = () => {
        if (ws !== sock || p.closed) return;
        term.write("\r\n\x1b[2m" + t("term.wsclosed") + "\x1b[0m\r\n");
        UX.paneEnded(body, connById(c.id) || c, tail.text(), {
          reconnect: () => { term.write("\r\n"); connect(); },
          edit: (connById(c.id) || c).can_edit !== false ? () => openConnModal(connById(c.id) || c) : null,
        });
      };
      sock.onerror = () => term.write("\r\n\x1b[1;31m" + t("term.wserror") + "\x1b[0m\r\n");
    };
    connect();
    const sendResize = () => {
      if (ws && ws.readyState === 1) ws.send(JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }));
    };
    const p = {
      el: paneEl, term, fit, connId: c.id, ws,
      fitAndNotify() {
        try { fit.fit(); } catch (_) {}
        sendResize();
      },
      close() {
        p.closed = true;
        try { ws.close(); } catch (_) {}
        ro.disconnect();
        term.dispose();
        paneEl.remove();
        state.panes = state.panes.filter((x) => x !== p);
        entry.terms = entry.terms.filter((x) => x !== term);
        updateLayout();
      },
    };
    state.panes.push(p);
    // Text an dieses Pane senden – bei Broadcast an alle Panes des Tabs
    p.sendText = (text) => {
      const bytes = new TextEncoder().encode(text);
      const targets = state.broadcast ? state.panes : [p];
      for (const tp of targets) {
        if (tp.ws && tp.ws.readyState === 1) tp.ws.send(bytes);
      }
    };
    closeB.onclick = () => p.close();

    term.onData((d) => {
      const bytes = new TextEncoder().encode(d);
      // Broadcast: Eingabe an alle Panes des Tabs, sonst nur an dieses Terminal
      const targets = state.broadcast ? state.panes : [p];
      for (const tp of targets) {
        if (tp.ws && tp.ws.readyState === 1) tp.ws.send(bytes);
      }
    });
    const ro = new ResizeObserver(() => {
      if (pane.classList.contains("active")) p.fitAndNotify();
    });
    ro.observe(body);

    // Steuerung unten rechts: − + Schrift, ⛶ Vollbild, ↗ Pop-out (pro Bereich)
    const controls = el("div", "term-controls");
    const bDec = iconEl("button", "btn small", "a-arrow-down"); bDec.title = t("term.font.dec");
    const bInc = iconEl("button", "btn small", "a-arrow-up"); bInc.title = t("term.font.inc");
    const bFs = iconEl("button", "btn small", "maximize"); bFs.title = t("desk.fullscreen");
    const bPop = iconEl("a", "btn small", "external-link");
    bPop.title = t("term.popout");
    bPop.href = `solo.html?c=${encodeURIComponent(c.id)}`;
    bPop.target = "_blank";
    bPop.rel = "noopener";
    const bSnip = iconEl("button", "btn small", "square-code"); bSnip.title = t("snip.run");
    const bSearch = iconEl("button", "btn small", "search"); bSearch.title = t("term.search");
    const bLog = iconEl("button", "btn small", "file-down"); bLog.title = t("term.export");
    controls.append(bDec, bInc, bFs, bPop, bSnip, bSearch, bLog);
    body.appendChild(controls);
    bSnip.onclick = () => openSnippetPicker(c, p);

    // Suche im Terminal (xterm Search-Addon) + Scrollback-Export
    const searchBar = el("div", "term-searchbar hidden");
    const sInput = el("input");
    sInput.placeholder = t("term.search.ph");
    const bPrev = iconEl("button", "btn small", "chevron-up");
    bPrev.title = t("term.search.prev");
    const bNext = iconEl("button", "btn small", "chevron-down");
    bNext.title = t("term.search.next");
    const bSClose = iconEl("button", "btn small", "x");
    bSClose.title = t("term.search.close");
    searchBar.append(sInput, bPrev, bNext, bSClose);
    body.appendChild(searchBar);
    bSearch.onclick = () => {
      searchBar.classList.toggle("hidden");
      if (!searchBar.classList.contains("hidden")) sInput.focus();
    };
    sInput.addEventListener("input", () => {
      if (sInput.value) search.findNext(sInput.value);
      else search.clearDecorations();
    });
    sInput.addEventListener("keydown", (e) => {
      if (e.key === "Enter") search.findNext(sInput.value);
      if (e.key === "Escape") bSClose.onclick();
    });
    bPrev.onclick = () => search.findPrevious(sInput.value);
    bNext.onclick = () => search.findNext(sInput.value);
    bSClose.onclick = () => {
      search.clearDecorations();
      searchBar.classList.add("hidden");
    };
    bLog.onclick = () => {
      const buf = term.buffer.active;
      const lines = [];
      for (let i = 0; i < buf.length; i++) {
        const line = buf.getLine(i);
        lines.push(line ? line.translateToString(true) : "");
      }
      const blob = new Blob([lines.join("\n")], { type: "text/plain;charset=utf-8" });
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = `${c.name.replace(/[^\w.-]+/g, "_")}-terminal.txt`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
    };
    bDec.onclick = () => applyGlobalFont(-1);
    bInc.onclick = () => applyGlobalFont(1);
    bFs.onclick = () => {
      const doc = document;
      if (doc.fullscreenElement || doc.webkitFullscreenElement) {
        (doc.exitFullscreen || doc.webkitExitFullscreen).call(doc);
      } else {
        const req = paneEl.requestFullscreen || paneEl.webkitRequestFullscreen;
        if (req) req.call(paneEl);
      }
    };

    updateLayout();
    setTimeout(() => p.fitAndNotify(), 60);
  }

  bSplitH.onclick = () => { state.dir = "h"; chooseConnection(addPane); };
  bSplitV.onclick = () => { state.dir = "v"; chooseConnection(addPane); };

  entry.fit = () => state.panes.forEach((p) => p.fitAndNotify());
  addPane(conn);
}

// Schriftgröße global ändern (alle Terminal-Bereiche aller Tabs)
function applyGlobalFont(delta) {
  const size = Math.min(28, Math.max(8, currentFontSize() + delta));
  localStorage.setItem(FONT_KEY, String(size));
  for (const tb of S.tabs) {
    for (const term of tb.terms || []) {
      term.options.fontSize = size;
    }
    if (tb.fit) tb.fit();
  }
}

// ---------------------------------------------------------------------------
// Firmware-Repository: Upload (Admin), Versionen, Download, current-Pointer
// ---------------------------------------------------------------------------
// Download-Adressen (Schnittstellen-IPs + aktive Dienste) für die Geräte
async function loadFirmwareServers() {
  try { S.fwServers = await api("/api/firmware/servers"); }
  catch (_) { S.fwServers = null; }
  renderFirmwareServers();
}

function renderFirmwareServers() {
  const wrap = $("#fw-servers");
  wrap.innerHTML = "";
  const srv = S.fwServers;
  if (!srv) { wrap.textContent = t("fw.servers.error"); return; }
  syncFirmwareServeChoice();
  if (srv.bridge_suspected) wrap.appendChild(el("div", "telnet-warn", t("fw.servers.bridge")));
  const ifs = srv.interfaces || [];
  const anyOn = srv.tftp.enabled || srv.sftp.enabled;
  // Kopfzeile: Ports, Obergrenze, erzwungene Dienste
  wrap.appendChild(el("div", "form-hint", t(S.isAdmin ? "fw.nic.intro.admin" : "fw.nic.intro", {
    tftp: srv.tftp.port, sftp: srv.sftp.port, max: srv.tftp.max || 6 })));
  for (const [key, label] of [["tftp", "TFTP"], ["sftp", "SFTP"]]) {
    if (srv[key].forced) wrap.appendChild(el("div", "form-hint", t("fw.svc.forced.hint", { svc: label, env: srv[key].env || `${label}_SERVER`, listen: (srv[key].listen || []).join(", ") || "–" })));
  }
  if (!ifs.length) { wrap.appendChild(el("div", "form-hint", t("fw.servers.noaddr"))); return; }
  const table = el("table", "sftp-table audit-table fw-nic-table");
  table.innerHTML = `<thead><tr><th>${esc(t("fw.servers.iface"))}</th><th>${esc(t("fw.servers.ip"))}</th>` +
    `<th>TFTP <span class="muted">udp/${srv.tftp.port}</span></th><th>SFTP <span class="muted">tcp/${srv.sftp.port}</span></th></tr></thead>`;
  const tb = el("tbody");
  for (const nic of ifs) {
    const tr = el("tr");
    const tdName = el("td");
    tdName.appendChild(el("span", "fw-nic-name", nic.name));
    const kind = nic.kind === "wired" ? "LAN" : nic.kind === "wireless" ? t("fw.nic.wlan") : nic.kind === "virtual" ? t("fw.nic.virtual") : null;
    if (kind) tdName.appendChild(el("span", "fw-nic-kind", kind));
    const tdIp = el("td");
    if (nic.ipv4.length) tdIp.innerHTML = nic.ipv4.map((a) => `<code>${esc(a)}</code>`).join("<br>");
    else tdIp.appendChild(el("span", "muted", t("fw.nic.noaddr")));
    tr.append(tdName, tdIp);
    for (const [key, label] of [["tftp", "TFTP"], ["sftp", "SFTP"]]) {
      tr.appendChild(firmwareNicCell(srv, nic, key, label));
    }
    tb.appendChild(tr);
  }
  table.appendChild(tb);
  wrap.appendChild(table);
  if (!anyOn) wrap.appendChild(el("div", "form-hint", t(S.isAdmin ? "fw.servers.none.admin" : "fw.servers.none")));
}

// Eine Zelle "Dienst auf Schnittstelle": Admins Schiebeschalter + Zustand,
// sonst nur Häkchen. Erzwungene Dienste (TFTP_SERVER/SFTP_SERVER=on) sind gesperrt.
function firmwareNicCell(srv, nic, key, label) {
  const td = el("td", "fw-nic-cell");
  const info = srv[key];
  const st = nic[key] || {};
  const serving = info.forced
    ? (srv.addresses || []).some((a) => a.name === nic.name && a[key])
    : !!st.running;
  if (!S.isAdmin) {
    td.innerHTML = serving ? inlineIcon("circle-check") : "–";
    return td;
  }
  const on = info.forced ? serving : !!st.on;
  const full = !info.forced && !on && (info.ifaces || []).length >= (info.max || 6);
  const sw = makeSwitch(`fw-svc-${key}-${nic.name}`, on, "");
  sw.input.disabled = !!info.forced || full;
  sw.input.setAttribute("aria-label", `${label} ${nic.name}`);
  sw.label.title = info.forced
    ? t("fw.svc.forced", { svc: label, env: info.env || `${label}_SERVER` })
    : full ? t("fw.nic.full", { svc: label, max: info.max || 6 })
    : t(on ? "fw.nic.stop.tip" : "fw.nic.start.tip", { svc: label, nic: nic.name, port: info.port });
  sw.input.onchange = async () => {
    sw.input.disabled = true;
    const enabled = sw.input.checked;
    try {
      const r = await api("/api/firmware/services", { method: "POST", json: { service: key, iface: nic.name, enabled } });
      const waiting = r.iface && r.iface.waiting;
      toast(t(enabled ? (waiting ? "fw.nic.waiting.toast" : "fw.nic.started") : "fw.nic.stopped", { svc: label, nic: nic.name }));
    } catch (e) { toast(e.message, "error"); }
    loadFirmwareServers();
  };
  td.appendChild(sw.label);
  // Zustand neben dem Schalter: läuft / wartet auf Adresse / Fehler
  if (!info.forced && st.on) {
    if (st.error) {
      const e = el("span", "fw-nic-state err", "");
      e.innerHTML = inlineIcon("triangle-alert") + " " + esc(t("fw.nic.error"));
      e.title = srvText(st.error);
      td.appendChild(e);
    } else if (st.waiting) {
      const w = el("span", "fw-nic-state wait", t("fw.nic.waiting"));
      w.title = t("fw.nic.waiting.tip");
      td.appendChild(w);
    } else if (st.running) {
      td.appendChild(el("span", "fw-nic-state ok", t("fw.nic.running")));
    }
  }
  return td;
}

// Schiebeschalter (Checkbox mit role="switch"); liefert { label, input }.
function makeSwitch(id, checked, text) {
  const label = el("label", "switch");
  const input = el("input");
  input.type = "checkbox";
  input.setAttribute("role", "switch");
  if (id) input.id = id;
  input.checked = !!checked;
  label.append(input, el("span", "switch-track"));
  if (text) label.appendChild(el("span", "switch-text", text));
  return { label, input };
}

// Upload-Auswahl "Bereitstellen über": laufende Dienste sind vorausgewählt
// (per Umgebungsvariable erzwungene fest), sonst die zuletzt gewählten.
function syncFirmwareServeChoice() {
  const srv = S.fwServers;
  let last = {};
  try { last = JSON.parse(localStorage.getItem("avpilot_fw_serve") || "{}"); } catch (_) {}
  for (const key of ["tftp", "sftp"]) {
    const cb = $(`#fw-serve-${key}`);
    if (!cb) continue;
    const info = srv && srv[key];
    const lab = cb.closest("label");
    if (info && (info.running || info.forced)) {
      cb.checked = true;
      cb.disabled = true;
      if (lab) lab.title = t("fw.serve.running.nic", { svc: key.toUpperCase(), nic: (info.ifaces || []).join(", ") || info.listen.join(", ") });
    } else {
      cb.checked = !!last[key];
      cb.disabled = false;
      if (lab) lab.title = t(`fw.serve.${key}.tip`);
    }
  }
}

// Fertige URLs für eine Firmware-Datei pro Adresse (current oder feste Version)
function firmwareUrls(f, useCurrent) {
  const srv = S.fwServers;
  if (!srv) return [];
  const path = `${f.device_type}/${useCurrent ? "current" : f.version}/${f.filename}`;
  const out = [];
  for (const a of srv.addresses) {
    if (a.tftp) out.push({ label: `TFTP · ${a.name}`, url: `tftp://${a.addr}:${srv.tftp.port}/${encodeURI(path)}` });
    if (a.sftp) out.push({ label: `SFTP · ${a.name}`, url: `sftp -P ${srv.sftp.port} <user>@${a.addr}:"/${path}"` });
  }
  return out;
}

function toggleFirmwareUrls(row, f) {
  const existing = row.nextElementSibling;
  if (existing && existing.classList.contains("fw-urls")) { existing.remove(); return; }
  const box = el("div", "fw-urls");
  const urls = firmwareUrls(f, f.is_current);
  if (!urls.length) {
    box.textContent = t("fw.servers.none");
  } else {
    if (f.is_current) box.appendChild(el("div", "form-hint", t("fw.urls.current")));
    for (const u of urls) {
      const line = el("div", "fw-url-line");
      const code = el("code", "", u.url);
      const bCopy = iconEl("button", "btn small", "copy");
      bCopy.title = t("fw.urls.copy");
      bCopy.onclick = async () => {
        try { await navigator.clipboard.writeText(u.url); toast(t("fw.urls.copied")); }
        catch (_) { uiCopy(t("fw.urls.copy"), u.url); }
      };
      line.append(el("span", "fw-url-label", u.label), code, bCopy);
      box.appendChild(line);
    }
  }
  row.after(box);
}

function openFirmwareModal(tab) {
  loadFirmwareServers();
  renderFirmware();
  document.querySelectorAll("#modal-firmware .admin-only").forEach((n) => n.classList.toggle("hidden", !S.isAdmin));
  $("#fw-ro-note").classList.toggle("hidden", !!S.isAdmin);
  $("#modal-firmware").classList.remove("hidden");
  let last = "repo";
  try { last = localStorage.getItem("avpilot_fw_tab") || "repo"; } catch (_) {}
  showFwTab(typeof tab === "string" ? tab : last);
}

async function renderFirmware() {
  const wrap = $("#firmware-list");
  wrap.innerHTML = "";
  let files = [];
  try { files = await api("/api/firmware"); } catch (e) { wrap.textContent = e.message; return; }
  if (!files.length) { wrap.textContent = t("fw.empty"); return; }
  const byType = {};
  for (const f of files) (byType[f.device_type] = byType[f.device_type] || []).push(f);
  for (const [type, list] of Object.entries(byType)) {
    const det = el("details", "key-details");
    det.open = true;
    const sum = el("summary", "", type);
    const nVer = new Set(list.map((f) => f.version)).size;
    const cnt = el("span", `fw-vcount${nVer >= 5 ? " full" : ""}`, t("fw.versions", { n: nVer, max: 5 }));
    if (nVer >= 5) cnt.title = t("fw.versions.full", { type, max: 5 });
    sum.appendChild(cnt);
    det.appendChild(sum);
    for (const f of list) {
      const row = el("div", "key-row snippet-row");
      const meta = el("div", "kmeta");
      const sha = f.sha256.slice(0, 16) + "…";
      meta.innerHTML = `<div class="kname">${f.is_current ? inlineIcon("star") : ""}${esc(f.version)} <span class="kfp">${esc(f.filename)} · ${fmtSize(f.size)} · sha256 ${sha}</span></div>` +
        (f.notes ? `<div class="kfp">${esc(f.notes)}</div>` : "");
      const bDl = iconEl("button", "btn small", "download");
      bDl.title = t("fw.download");
      bDl.onclick = () => download(`/api/firmware/${f.id}/download`, f.filename);
      const bCur = iconEl("button", "btn small", "star");
      bCur.title = t("fw.current");
      bCur.onclick = async () => {
        try { await api(`/api/firmware/${f.id}/current`, { method: "POST" }); renderFirmware(); } catch (e) { toast(e.message, "error"); }
      };
      const bDel = iconEl("button", "btn small danger", "trash-2");
      bDel.title = t("fw.delete");
      bDel.onclick = async () => {
        if (!(await uiConfirm(t("fw.delete.confirm", { name: f.filename }), { danger: true }))) return;
        try {
          const r = await api(`/api/firmware/${f.id}`, { method: "DELETE" });
          if (r && r.services_stopped && r.services_stopped.length) toast(t("fw.svc.emptystop", { svc: r.services_stopped.join(", ") }));
          renderFirmware();
          loadFirmwareServers();
        } catch (e) { toast(e.message, "error"); }
      };
      const bUrls = iconEl("button", "btn small", "link");
      bUrls.title = t("fw.urls");
      bUrls.onclick = () => toggleFirmwareUrls(row, f);
      row.append(meta, bDl, bUrls);
      if (S.isAdmin && !f.is_current) row.appendChild(bCur);
      if (S.isAdmin) row.appendChild(bDel);
      det.appendChild(row);
    }
    wrap.appendChild(det);
  }
}

async function uploadFirmware() {
  const type = $("#fw-type").value.trim();
  const version = $("#fw-version").value.trim();
  const file = $("#fw-file").files[0];
  if (!type || !version || !file) { toast(t("fw.incomplete"), "error"); return; }
  const serve = { tftp: $("#fw-serve-tftp").checked, sftp: $("#fw-serve-sftp").checked };
  try { localStorage.setItem("avpilot_fw_serve", JSON.stringify(serve)); } catch (_) {}
  const q = new URLSearchParams({ device_type: type, version, filename: file.name, notes: $("#fw-notes").value,
    serve_tftp: serve.tftp, serve_sftp: serve.sftp });
  const btn = $("#btn-fw-upload");
  btn.disabled = true;
  $("#fw-upload-status").textContent = t("fw.uploading");
  try {
    const r = await fetch(`/api/firmware?${q}`, {
      method: "PUT",
      headers: { Authorization: "Bearer " + S.token, "Content-Type": "application/octet-stream" },
      body: file,
    });
    const j = await r.json();
    if (!r.ok) throw new Error(srvText(j.error) || `HTTP ${r.status}`);
    let status = t("fw.uploaded", { name: j.filename });
    if (j.services_started && j.services_started.length) status += " · " + t("fw.svc.started", { svc: j.services_started.join(" + ") });
    $("#fw-upload-status").textContent = status;
    for (const err of j.service_errors || []) toast(err, "error");
    resetFilePick($("#fw-file"));
    $("#fw-notes").value = "";
    renderFirmware();
    loadFirmwareServers();
  } catch (e) {
    $("#fw-upload-status").textContent = e.message;
  } finally {
    btn.disabled = false;
  }
}

// ---------------------------------------------------------------------------
// Firmware-Installation (seit v1.54): Reiter Installation + Installationsprotokoll
// ---------------------------------------------------------------------------
const FWI = { tab: "repo", data: null, files: [], devices: [], sel: null, timer: null };

// Beispiele als Ausgangspunkt – herstellerneutral, vor dem Einsatz am Handbuch prüfen
const FWI_EXAMPLES = [
  { key: "busybox", name: "Linux/BusyBox: TFTP holen + Update-Skript", method: "ssh", transfer: "tftp",
    command: "cd /tmp && tftp -g -r {path} -l {file} {server} {tftp_port} && echo \"{sha256}  /tmp/{file}\" | sha256sum -c - && /usr/sbin/firmware-update /tmp/{file}", ok_text: "", fail_text: "FAILED" },
  { key: "curl", name: "Linux: HTTP holen (curl) + Update-Skript", method: "ssh", transfer: "http",
    command: "curl -fsSk -o /tmp/{file} \"{url}\" && echo \"{sha256}  /tmp/{file}\" | sha256sum -c - && /usr/sbin/firmware-update /tmp/{file}", ok_text: "", fail_text: "FAILED" },
  { key: "cli", name: "Geräte-CLI: Update von URL", method: "ssh", transfer: "tftp",
    command: "firmware update url {url}", ok_text: "", fail_text: "error" },
  { key: "api", name: "Hersteller-API: Update-Auftrag mit URL (JSON)", method: "http", transfer: "http",
    http_method: "POST", http_url: "https://{host}/api/v1/firmware/update", http_content_type: "application/json",
    http_body: "{\"url\": \"{url}\", \"version\": \"{version}\", \"sha256\": \"{sha256}\"}", http_auth: true, insecure_tls: true },
];

function showFwTab(tab) {
  if (!S.isAdmin) tab = "repo";
  FWI.tab = tab;
  document.querySelectorAll("#modal-firmware [data-fw-tab]").forEach((b) => {
    const on = b.dataset.fwTab === tab;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  for (const p of ["repo", "install", "log"]) $(`#fw-pane-${p}`).classList.toggle("hidden", p !== tab);
  try { localStorage.setItem("avpilot_fw_tab", tab); } catch (_) {}
  clearInterval(FWI.timer);
  FWI.timer = null;
  if (tab === "install") loadFwInstall(true);
  if (tab === "log") loadFwInstall(false);
  if (tab !== "repo") FWI.timer = setInterval(() => {
    if ($("#modal-firmware").classList.contains("hidden")) { clearInterval(FWI.timer); FWI.timer = null; return; }
    const active = (FWI.data && FWI.data.jobs || []).some((j) => j.status === "running" || (j.status === "scheduled" && j.at <= Date.now() / 1000 + 10));
    if (active) loadFwInstall(false, true);
  }, 4000);
}

function fwiStatusText(s) { return t(`fwi.st.${s}`); }
function fwiStatusCls(s) { return { ok: "ok", failed: "err", missed: "err", cancelled: "muted", running: "run", scheduled: "plan" }[s] || ""; }
function fwiNet(j) {
  if (!j.server_iface && !j.iface) return t("fwi.iface.auto.short");
  const kind = j.server_kind === "WLAN" ? t("fw.nic.wlan") : j.server_kind || "";
  return `${j.server_iface || j.iface}${kind ? " · " + kind : ""}`;
}

async function loadFwInstall(withForm, quiet) {
  try {
    const reqs = [api("/api/firmware/install")];
    if (withForm) reqs.push(api("/api/firmware"), api("/api/devices"), api("/api/firmware/servers"));
    const [d, files, devs, srv] = await Promise.all(reqs);
    FWI.data = d;
    if (withForm) {
      FWI.files = files || [];
      FWI.devices = (devs && devs.devices) || [];
      S.fwServers = srv;
      renderFwiForm();
      renderFwTemplates();
    }
  } catch (e) { if (!quiet) toast(e.message, "error"); return; }
  if (FWI.tab === "install") renderFwiQueue();
  if (FWI.tab === "log") renderFwLog();
}

function renderFwiForm() {
  // Firmware: je Gerätetyp bis zu 5 Versionen, empfohlene (Stern) vorausgewählt
  const sel = $("#fwi-fw");
  const prev = sel.value;
  sel.innerHTML = "";
  const byType = {};
  for (const f of FWI.files) (byType[f.device_type] = byType[f.device_type] || []).push(f);
  if (!FWI.files.length) sel.appendChild(new Option(t("fw.empty"), ""));
  for (const [type, list] of Object.entries(byType)) {
    const og = document.createElement("optgroup");
    og.label = `${type} (${new Set(list.map((f) => f.version)).size}/${FWI.data.max_versions})`;
    for (const f of list) og.appendChild(new Option(`${f.is_current ? "★ " : ""}${type} ${f.version} – ${f.filename}`, f.id));
    sel.appendChild(og);
  }
  if (prev && FWI.files.some((f) => f.id === prev)) sel.value = prev;
  else { const cur = FWI.files.find((f) => f.is_current); if (cur) sel.value = cur.id; }
  updateFwiFwInfo();
  // Vorlagen
  const ts = $("#fwi-tpl");
  const prevT = ts.value;
  ts.innerHTML = "";
  const tpls = FWI.data.templates || [];
  if (!tpls.length) ts.appendChild(new Option(t("fwi.tpl.none"), ""));
  for (const tp of tpls) ts.appendChild(new Option(`${tp.name} (${tp.method === "http" ? "HTTP-API" : "SSH"} · ${tp.transfer.toUpperCase()})`, tp.id));
  if (prevT && tpls.some((x) => x.id === prevT)) ts.value = prevT;
  // Schnittstellen (LAN/WLAN klar benannt)
  const is = $("#fwi-iface");
  const prevI = is.value;
  is.innerHTML = "";
  is.appendChild(new Option(t("fwi.iface.auto"), ""));
  for (const nic of (S.fwServers && S.fwServers.interfaces) || []) {
    if (!nic.ipv4.length) continue;
    const kind = nic.kind === "wired" ? "LAN" : nic.kind === "wireless" ? t("fw.nic.wlan") : nic.kind === "virtual" ? t("fw.nic.virtual") : "";
    is.appendChild(new Option(`${nic.name}${kind ? " · " + kind : ""} · ${nic.ipv4.join(", ")}`, nic.name));
  }
  if (prevI) is.value = prevI;
  renderFwiDevices();
}

function updateFwiFwInfo() {
  const f = FWI.files.find((x) => x.id === $("#fwi-fw").value);
  $("#fwi-fw-info").textContent = f ? t("fwi.fw.info", { type: f.device_type, version: f.version, file: f.filename, size: fmtSize(f.size), sha: f.sha256.slice(0, 16) + "…" }) : "";
}

function renderFwiDevices() {
  const wrap = $("#fwi-devs");
  const checked = new Set([...wrap.querySelectorAll("input:checked")].map((c) => c.value));
  wrap.innerHTML = "";
  const devs = FWI.devices.filter((d) => !d.demo).sort((a, b) => (a.group || "").localeCompare(b.group || "") || a.name.localeCompare(b.name));
  if (!devs.length) { wrap.appendChild(el("div", "empty-hint", t("fwi.devs.empty"))); updateFwiCount(); return; }
  const groups = new Map();
  for (const d of devs) { const g = d.group || ""; if (!groups.has(g)) groups.set(g, []); groups.get(g).push(d); }
  for (const [g, list] of groups) {
    const sec = el("div", "dev-pick-group");
    const head = el("label", "dev-pick-head");
    const gcb = el("input"); gcb.type = "checkbox";
    head.append(gcb, el("span", "grip"), el("span", "dev-pick-gname", g || t("dev.nogroup")), el("span", "dev-pick-gcount", ""));
    gcb.onchange = () => { sec.querySelectorAll(".dev-pick-row:not(.hidden) input").forEach((c) => (c.checked = gcb.checked)); updateFwiCount(); };
    sec.appendChild(head);
    for (const d of list) {
      const row = el("label", "dev-pick-row");
      const ac = d.access || {};
      row.dataset.search = `${d.name} ${g} ${d.host} ${d.model || ""} ${d.vendor || ""} ${d.interface || ""}`.toLowerCase();
      const cb = el("input"); cb.type = "checkbox"; cb.value = d.id; cb.checked = checked.has(d.id);
      cb.onchange = updateFwiCount;
      const name = el("span", "dev-pick-name", d.name);
      if (!ac.username || !d.has_login_password) {
        const w = el("span", "fwi-noaccess");
        w.innerHTML = " " + inlineIcon("triangle-alert");
        w.title = t("fwi.noaccess");
        name.appendChild(w);
      }
      const via = d.interface ? ` · ${d.interface}` : "";
      const target = el("span", "dev-pick-target", `${ac.username ? ac.username + "@" : ""}${d.host}${via}`);
      row.append(cb, name, target);
      row.title = `${d.name} – ${d.host}${d.model ? " · " + d.model : ""}${d.platform && d.platform.firmware ? "\nFW " + d.platform.firmware : ""}`;
      sec.appendChild(row);
    }
    wrap.appendChild(sec);
  }
  filterFwiDevices();
}

function filterFwiDevices() {
  const words = $("#fwi-filter").value.trim().toLowerCase().split(/\s+/).filter(Boolean);
  document.querySelectorAll("#fwi-devs .dev-pick-group").forEach((sec) => {
    let n = 0;
    sec.querySelectorAll(".dev-pick-row").forEach((r) => {
      const hit = words.every((w) => r.dataset.search.includes(w));
      r.classList.toggle("hidden", !hit);
      if (hit) n++;
    });
    sec.classList.toggle("hidden", n === 0);
  });
  updateFwiCount();
}

function updateFwiCount() {
  const all = [...document.querySelectorAll("#fwi-devs .dev-pick-row input")];
  const n = all.filter((c) => c.checked).length;
  $("#fwi-count").textContent = t("multi.selected", { n, total: all.length });
  document.querySelectorAll("#fwi-devs .dev-pick-group").forEach((sec) => {
    const cbs = [...sec.querySelectorAll(".dev-pick-row input")];
    const k = cbs.filter((c) => c.checked).length;
    sec.querySelector(".dev-pick-gcount").textContent = `${k}/${cbs.length}`;
    const g = sec.querySelector(".dev-pick-head input");
    g.checked = k > 0 && k === cbs.length;
    g.indeterminate = k > 0 && k < cbs.length;
  });
}

async function planFwInstall() {
  const firmware_id = $("#fwi-fw").value;
  const template_id = $("#fwi-tpl").value;
  const device_ids = [...document.querySelectorAll("#fwi-devs .dev-pick-row input:checked")].map((c) => c.value);
  if (!firmware_id) { toast(t("fwi.err.fw"), "error"); return; }
  if (!template_id) { toast(t("fwi.err.tpl"), "error"); $("#fwi-tpl-details").open = true; return; }
  if (!device_ids.length) { toast(t("fwi.err.devs"), "error"); return; }
  let at = null;
  if ($("#fwi-when-mode").value === "at") {
    const v = $("#fwi-at").value;
    if (!v) { toast(t("fwi.err.at"), "error"); return; }
    at = Math.floor(new Date(v).getTime() / 1000);
    if (at <= Date.now() / 1000) { toast(t("fwi.err.past"), "error"); return; }
  }
  const f = FWI.files.find((x) => x.id === firmware_id);
  const when = at ? fmtTime(at) : t("fwi.when.now");
  if (!(await uiConfirm(t("fwi.plan.confirm", { n: device_ids.length, fw: `${f.device_type} ${f.version}`, when })))) return;
  const btn = $("#btn-fwi-plan");
  btn.disabled = true;
  try {
    const r = await api("/api/firmware/install", { method: "POST", json: { firmware_id, template_id, device_ids, iface: $("#fwi-iface").value || null, at } });
    $("#fwi-status").textContent = t("fwi.planned", { n: r.jobs.length, when });
    loadFwInstall(false);
  } catch (e) { toast(e.message, "error"); }
  finally { btn.disabled = false; }
}

function fwiJobTable(jobs, opts) {
  const table = el("table", "sftp fwi-table");
  table.innerHTML = `<thead><tr><th>${esc(t(opts.log ? "fwl.col.created" : "fwi.col.at"))}</th><th>${esc(t("fwi.col.dev"))}</th><th>${esc(t("fwi.col.fw"))}</th>` +
    `<th>${esc(t("fwi.col.tpl"))}</th><th>${esc(t("fwi.col.net"))}</th><th>${esc(t("fwi.col.status"))}</th><th></th></tr></thead>`;
  const tb = el("tbody");
  for (const j of jobs) {
    const tr = el("tr");
    if (opts.log) { tr.classList.add("clickable"); tr.classList.toggle("sel", FWI.sel === j.id); tr.onclick = () => showFwJob(j.id); }
    const dur = j.started ? fmtDur((j.finished || Date.now() / 1000) - j.started) : "";
    const tm = (ts) => { const d = new Date(ts * 1000); return `${esc(d.toLocaleDateString(uiLocale()))}<br>${esc(d.toLocaleTimeString(uiLocale()))}`; };
    tr.innerHTML = `<td class="fwi-time">${tm(opts.log ? j.created : j.at)}${!opts.log || j.at === j.created ? "" : `<div class="muted small">${esc(t("fwi.col.at"))}: ${esc(fmtTime(j.at))}</div>`}</td>` +
      `<td>${esc(j.device_name)}<div class="muted small">${esc(j.host)}</div></td>` +
      `<td>${esc(j.fw_type)} <b>${esc(j.fw_version)}</b><div class="muted small">${esc(j.fw_file)}</div></td>` +
      `<td>${esc(j.template_name)}<div class="muted small">${j.method === "http" ? "HTTP-API" : "SSH"} · ${esc(String(j.transfer).toUpperCase())}</div></td>` +
      `<td>${j.server_kind === "WLAN" ? inlineIcon("wifi") + " " : ""}${esc(fwiNet(j))}${j.server_addr ? `<div class="muted small">${esc(j.server_addr)}</div>` : ""}</td>` +
      `<td><span class="fwi-st ${fwiStatusCls(j.status)}">${esc(fwiStatusText(j.status))}</span>${dur ? `<div class="muted small">${esc(dur)}${j.downloads ? " · " + esc(t("fwi.downloads", { n: j.downloads })) : ""}</div>` : ""}</td>`;
    const td = el("td", "fwi-acts");
    if (j.status === "scheduled") {
      const b = iconEl("button", "btn small danger", "x");
      b.title = t("fwi.cancel");
      b.onclick = async (e) => {
        e.stopPropagation();
        if (!(await uiConfirm(t("fwi.cancel.confirm", { dev: j.device_name }), { danger: true }))) return;
        try { await api(`/api/firmware/install/${j.id}/cancel`, { method: "POST" }); loadFwInstall(false); } catch (err) { toast(err.message, "error"); }
      };
      td.appendChild(b);
    }
    const bl = iconEl("button", "btn small", "scroll-text");
    bl.title = t("fwi.showlog");
    bl.onclick = (e) => { e.stopPropagation(); FWI.sel = j.id; showFwTab("log"); };
    if (!opts.log) td.appendChild(bl);
    tr.appendChild(td);
    tb.appendChild(tr);
  }
  table.appendChild(tb);
  const scroll = el("div", "fwi-scroll");
  scroll.appendChild(table);
  return scroll;
}

function renderFwiQueue() {
  const wrap = $("#fwi-queue");
  wrap.innerHTML = "";
  const now = Date.now() / 1000;
  const jobs = (FWI.data.jobs || []).filter((j) => j.status === "scheduled" || j.status === "running" || (j.finished && now - j.finished < 3600))
    .sort((a, b) => a.at - b.at);
  if (!jobs.length) { wrap.appendChild(el("div", "form-hint", t("fwi.queue.empty"))); return; }
  wrap.appendChild(fwiJobTable(jobs, { log: false }));
}

function fwlFilter() {
  const range = Number($("#fwl-range").value);
  const p = new URLSearchParams();
  const st = $("#fwl-status").value;
  const q = $("#fwl-q").value.trim();
  if (st) p.set("status", st);
  if (q) p.set("q", q);
  if (range) p.set("from", String(Math.floor(Date.now() / 1000) - range));
  return p;
}

function renderFwLog() {
  const p = fwlFilter();
  const from = Number(p.get("from") || 0), st = p.get("status"), q = (p.get("q") || "").toLowerCase();
  const jobs = (FWI.data.jobs || []).filter((j) => (!from || j.created >= from) && (!st || j.status === st) &&
    (!q || `${j.device_name} ${j.host} ${j.fw_type} ${j.fw_version} ${j.fw_file} ${j.template_name} ${j.server_iface || ""}`.toLowerCase().includes(q)));
  const wrap = $("#fwl-list");
  wrap.innerHTML = "";
  if (!jobs.length) wrap.appendChild(el("div", "form-hint", t("fwl.empty")));
  else wrap.appendChild(fwiJobTable(jobs, { log: true }));
  if (FWI.sel && (FWI.data.jobs || []).some((j) => j.id === FWI.sel)) showFwJob(FWI.sel, true);
  else $("#fwl-detail").innerHTML = jobs.length ? `<div class="form-hint">${esc(t("fwl.pick"))}</div>` : "";
}

async function showFwJob(id, refresh) {
  FWI.sel = id;
  document.querySelectorAll("#fwl-list tr.clickable").forEach((r) => r.classList.remove("sel"));
  let j;
  try { j = await api(`/api/firmware/install/${id}`); } catch (e) { toast(e.message, "error"); return; }
  if (!refresh) renderFwLog();
  const box = $("#fwl-detail");
  const keepBottom = box.querySelector(".fwl-lines") && (() => { const l = box.querySelector(".fwl-lines"); return l.scrollTop + l.clientHeight >= l.scrollHeight - 8; })();
  box.innerHTML = "";
  const head = el("div", "fwl-head");
  head.innerHTML = `<span class="fwl-title"><b>${esc(j.device_name)}</b> (${esc(j.host)}) · ${esc(j.fw_type)} ${esc(j.fw_version)} · <span class="fwi-st ${fwiStatusCls(j.status)}">${esc(fwiStatusText(j.status))}</span></span>` +
    (j.error ? `<div class="fwl-err">${inlineIcon("triangle-alert")} ${esc(srvText(j.error))}</div>` : "");
  const acts = el("div", "fwl-acts");
  const bExp = iconEl("button", "btn small with-icon", "file-down");
  bExp.appendChild(el("span", "", t("fwl.export.one")));
  bExp.title = t("fwl.export.one.title");
  bExp.onclick = () => download(`/api/firmware/install/${j.id}/log`, "");
  acts.appendChild(bExp);
  if (!["scheduled", "running"].includes(j.status)) {
    const bRe = iconEl("button", "btn small with-icon", "rotate-ccw");
    bRe.appendChild(el("span", "", t("fwl.retry")));
    bRe.title = t("fwl.retry.title");
    bRe.onclick = async () => {
      if (!(await uiConfirm(t("fwl.retry.confirm", { dev: j.device_name, fw: `${j.fw_type} ${j.fw_version}` })))) return;
      try { const r = await api(`/api/firmware/install/${j.id}/retry`, { method: "POST" }); FWI.sel = r.id; loadFwInstall(false); } catch (e) { toast(e.message, "error"); }
    };
    acts.appendChild(bRe);
  }
  head.appendChild(acts);
  box.appendChild(head);
  const lines = el("div", "fwl-lines");
  for (const l of j.log || []) {
    const row = el("div", `fwl-line lvl-${l.lvl}`);
    row.append(el("span", "fwl-ts", fmtTimeMs(l.ts)), el("span", "fwl-lvl", l.lvl.toUpperCase()), el("span", "fwl-msg", l.msg));
    lines.appendChild(row);
  }
  box.appendChild(lines);
  if (keepBottom || j.status === "running") lines.scrollTop = lines.scrollHeight;
}

function exportFwLog(fmt) {
  const p = fwlFilter();
  p.set("format", fmt);
  download("/api/firmware/install/export?" + p.toString(), "");
}

// Befehlsvorlagen
function renderFwTemplates() {
  const wrap = $("#fwi-tpl-list");
  wrap.innerHTML = "";
  for (const tp of (FWI.data && FWI.data.templates) || []) {
    const row = el("div", "key-row snippet-row");
    const meta = el("div", "kmeta");
    const what = tp.method === "http" ? `${tp.http_method || "POST"} ${tp.http_url}` : tp.command.split("\n")[0];
    meta.innerHTML = `<div class="kname">${esc(tp.name)} <span class="kfp">${tp.method === "http" ? "HTTP-API" : "SSH"} · ${esc(tp.transfer.toUpperCase())} · ${tp.timeout_s} s</span></div><div class="kfp"><code>${esc(what)}</code></div>`;
    const bEd = iconEl("button", "btn small", "pencil");
    bEd.title = t("fwt.edit");
    bEd.onclick = () => fillFwTemplate(tp);
    const bDel = iconEl("button", "btn small danger", "trash-2");
    bDel.title = t("fwt.delete");
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("fwt.delete.confirm", { name: tp.name }), { danger: true }))) return;
      try { await api(`/api/firmware/templates/${tp.id}`, { method: "DELETE" }); await loadFwInstall(true); } catch (e) { toast(e.message, "error"); }
    };
    row.append(meta, bEd, bDel);
    wrap.appendChild(row);
  }
  if (!wrap.children.length) wrap.appendChild(el("div", "form-hint", t("fwi.tpl.none")));
  $("#fwt-ph").innerHTML = t("fwt.ph", { list: ((FWI.data && FWI.data.placeholders) || []).map((p) => `<code>{${esc(p)}}</code>`).join(" ") });
  const ex = $("#fwt-example");
  if (!ex.options.length) {
    ex.appendChild(new Option(t("fwt.example"), ""));
    for (const e of FWI_EXAMPLES) ex.appendChild(new Option(t(`fwt.ex.${e.key}`), e.key));
  }
}

function syncFwtMethod() {
  const http = $("#fwt-method").value === "http";
  document.querySelector("#fwi-tpl-form .fwt-ssh").classList.toggle("hidden", http);
  document.querySelector("#fwi-tpl-form .fwt-http").classList.toggle("hidden", !http);
}

function fillFwTemplate(tp) {
  tp = tp || {};
  $("#fwt-id").value = tp.id || "";
  $("#fwt-name").value = tp.name || "";
  $("#fwt-method").value = tp.method || "ssh";
  $("#fwt-transfer").value = tp.transfer || "tftp";
  $("#fwt-timeout").value = tp.timeout_s || 600;
  $("#fwt-command").value = tp.command || "";
  $("#fwt-http-method").value = tp.http_method || "POST";
  $("#fwt-http-url").value = tp.http_url || "";
  $("#fwt-http-body").value = tp.http_body || "";
  $("#fwt-http-ctype").value = tp.http_content_type || "";
  $("#fwt-http-auth").checked = !!tp.http_auth;
  $("#fwt-insecure").checked = !!tp.insecure_tls;
  $("#fwt-ok").value = tp.ok_text || "";
  $("#fwt-fail").value = tp.fail_text || "";
  $("#fwt-notes").value = tp.notes || "";
  syncFwtMethod();
  $("#fwi-tpl-details").open = true;
  $("#fwt-name").focus();
}

async function saveFwTemplate() {
  const body = {
    id: $("#fwt-id").value, name: $("#fwt-name").value, method: $("#fwt-method").value, transfer: $("#fwt-transfer").value,
    timeout_s: Number($("#fwt-timeout").value) || 600, command: $("#fwt-command").value,
    http_method: $("#fwt-http-method").value, http_url: $("#fwt-http-url").value, http_body: $("#fwt-http-body").value,
    http_content_type: $("#fwt-http-ctype").value, http_auth: $("#fwt-http-auth").checked, insecure_tls: $("#fwt-insecure").checked,
    ok_text: $("#fwt-ok").value, fail_text: $("#fwt-fail").value, notes: $("#fwt-notes").value,
  };
  try {
    const r = await api("/api/firmware/templates", { method: "POST", json: body });
    $("#fwt-id").value = r.id;
    toast(t("fwt.saved", { name: r.name }));
    await loadFwInstall(true);
    $("#fwi-tpl").value = r.id;
  } catch (e) { toast(e.message, "error"); }
}

function setupFwInstall() {
  document.querySelectorAll("#modal-firmware [data-fw-tab]").forEach((b) => { b.onclick = () => showFwTab(b.dataset.fwTab); });
  $("#fwi-fw").onchange = updateFwiFwInfo;
  $("#fwi-filter").oninput = filterFwiDevices;
  $("#btn-fwi-all").onclick = () => { document.querySelectorAll("#fwi-devs .dev-pick-row:not(.hidden) input").forEach((c) => (c.checked = true)); updateFwiCount(); };
  $("#btn-fwi-none").onclick = () => { document.querySelectorAll("#fwi-devs .dev-pick-row:not(.hidden) input").forEach((c) => (c.checked = false)); updateFwiCount(); };
  $("#fwi-when-mode").onchange = () => {
    const at = $("#fwi-when-mode").value === "at";
    $("#fwi-at").classList.toggle("hidden", !at);
    if (at && !$("#fwi-at").value) {
      // Vorschlag: heute 22:00 (bzw. morgen, wenn schon vorbei) in Ortszeit
      const d = new Date(); d.setHours(22, 0, 0, 0);
      if (d <= new Date()) d.setDate(d.getDate() + 1);
      const pad = (n) => String(n).padStart(2, "0");
      $("#fwi-at").value = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
    }
  };
  $("#btn-fwi-plan").onclick = planFwInstall;
  $("#fwt-method").onchange = () => {
    syncFwtMethod();
    if ($("#fwt-method").value === "http" && $("#fwt-transfer").value === "tftp") $("#fwt-transfer").value = "http";
  };
  $("#btn-fwt-save").onclick = saveFwTemplate;
  $("#btn-fwt-new").onclick = () => fillFwTemplate(null);
  $("#fwt-example").onchange = () => {
    const e = FWI_EXAMPLES.find((x) => x.key === $("#fwt-example").value);
    $("#fwt-example").value = "";
    if (!e) return;
    fillFwTemplate(Object.assign({}, e, { name: t(`fwt.ex.${e.key}`), id: "" }));
  };
  for (const id of ["#fwl-range", "#fwl-status"]) $(id).onchange = renderFwLog;
  $("#fwl-q").oninput = renderFwLog;
  $("#btn-fwl-refresh").onclick = () => loadFwInstall(false);
  $("#btn-fwl-reset").onclick = () => { $("#fwl-range").value = "2592000"; $("#fwl-status").value = ""; $("#fwl-q").value = ""; renderFwLog(); };
  $("#btn-fwl-csv").onclick = () => exportFwLog("csv");
  $("#btn-fwl-jsonl").onclick = () => exportFwLog("jsonl");
  $("#btn-fwl-log").onclick = () => exportFwLog("log");
}

// ---------------------------------------------------------------------------
// Multi-Exec: Befehle auf mehreren Geräten gleichzeitig ausführen
// ---------------------------------------------------------------------------
function openMultiExecModal() {
  $("#multi-filter").value = "";
  $("#mx-target").classList.toggle("hidden", !S.isAdmin);
  mxSetTarget(S.isAdmin ? DA.mode : "ssh");
  $("#multi-results").innerHTML = "";
  $("#multi-status").textContent = "";
  renderMacroLib($("#mx-lib"), { mode: "multi" });
  refreshMacroLibs();
  mxShowCurrent();
  mxRenderVars();
  $("#modal-multiexec").classList.remove("hidden");
  if (DA.mode === "ssh" && S.connections.length > 8) setTimeout(() => $("#multi-filter").focus(), 50);
}

// Liste der SSH-Verbindungen (nach Verbindungsgruppe)
function renderSshList() {
  const wrap = $("#multi-conn-list");
  wrap.innerHTML = "";
  const conns = S.connections.filter((x) => (x.protocol || "ssh") === "ssh");
  if (!conns.length) {
    wrap.appendChild(el("div", "empty-hint", t("multi.empty")));
  }
  // Nach Verbindungsgruppe (Standort) gruppieren, in der Reihenfolge der Seitenleiste;
  // Geräte ohne Gruppe zuletzt.
  const byGroup = new Map(S.groups.map((g) => [g.id, []]));
  const rest = [];
  for (const c of conns) (c.group_id && byGroup.has(c.group_id) ? byGroup.get(c.group_id) : rest).push(c);
  const sections = S.groups.filter((g) => byGroup.get(g.id).length).map((g) => ({ g, list: byGroup.get(g.id) }));
  if (rest.length) sections.push({ g: null, list: rest });
  for (const { g, list } of sections) {
    const sec = el("div", "dev-pick-group");
    const gname = g ? g.name : t("dev.nogroup");
    const head = el("label", "dev-pick-head");
    head.title = t("multi.group.title");
    const gcb = el("input");
    gcb.type = "checkbox";
    gcb.className = "dev-pick-gcb";
    const dot = el("span", "grip");
    if (g && g.color) dot.style.background = g.color;
    head.append(gcb, dot, el("span", "dev-pick-gname", gname), el("span", "dev-pick-gcount", ""));
    sec.appendChild(head);
    gcb.onchange = () => {
      sec.querySelectorAll(".dev-pick-row:not(.hidden) input").forEach((c) => (c.checked = gcb.checked));
      updateMultiCount();
    };
    for (const c of list) {
      const row = el("label", "dev-pick-row");
      row.dataset.search = `${c.name} ${gname} ${c.username}@${c.host}:${c.port}`.toLowerCase();
      const cb = el("input");
      cb.type = "checkbox";
      cb.value = c.id;
      cb.onchange = updateMultiCount;
      const target = el("span", "dev-pick-target", `${c.username}@${c.host}:${c.port}`);
      row.append(cb, el("span", "dev-pick-name", c.name), target);
      row.title = `${c.name} – ${c.username}@${c.host}:${c.port}`;
      sec.appendChild(row);
    }
    wrap.appendChild(sec);
  }
  updateMultiCount();
}

// Filter anwenden: blendet Zeilen und leere Gruppen aus.
function filterMultiExec() {
  const q = $("#multi-filter").value.trim().toLowerCase();
  const words = q.split(/\s+/).filter(Boolean);
  let shown = 0;
  document.querySelectorAll("#multi-conn-list .dev-pick-group").forEach((sec) => {
    let n = 0;
    sec.querySelectorAll(".dev-pick-row").forEach((r) => {
      const hit = words.every((w) => r.dataset.search.includes(w));
      r.classList.toggle("hidden", !hit);
      if (hit) n++;
    });
    sec.classList.toggle("hidden", n === 0);
    shown += n;
  });
  let none = $("#multi-conn-list .dev-pick-nomatch");
  if (!shown && words.length) {
    if (!none) { none = el("div", "empty-hint dev-pick-nomatch", t("multi.nomatch")); $("#multi-conn-list").appendChild(none); }
  } else if (none) none.remove();
  updateMultiCount();
}

// Zähler oben und Zustand der Gruppen-Checkboxen (alle/teilweise/keine) aktualisieren.
function updateMultiCount() {
  const all = [...document.querySelectorAll("#multi-conn-list .dev-pick-row input:not(:disabled)")];
  const sel = all.filter((c) => c.checked).length;
  $("#multi-count").textContent = all.length ? t("multi.selected", { n: sel, total: all.length }) : "";
  document.querySelectorAll("#multi-conn-list .dev-pick-group").forEach((sec) => {
    const cbs = [...sec.querySelectorAll(".dev-pick-row input:not(:disabled)")];
    const k = cbs.filter((c) => c.checked).length;
    const g = sec.querySelector(".dev-pick-gcb");
    g.disabled = !cbs.length;
    g.checked = k > 0 && k === cbs.length;
    g.indeterminate = k > 0 && k < cbs.length;
    sec.querySelector(".dev-pick-gcount").textContent = `${k}/${cbs.length}`;
  });
}

// Ergebnis einer Verbindung als Text: Ausgabe, Fehlerausgabe, Hinweise (Exit-Status, Zeitlimit, gekürzt)
function multiResultText(res) {
  if (res.error) return srvText(res.error);
  const parts = [];
  if (res.timed_out) parts.push(t("multi.timeout", { s: res.timeout_secs }));
  else if (res.exit_status !== undefined && res.exit_status !== 0) parts.push(t("multi.exit", { code: res.exit_status }));
  if (res.output) parts.push(res.output.replace(/\n+$/, ""));
  if (res.stderr) parts.push("--- " + t("multi.stderr") + " ---\n" + res.stderr.replace(/\n+$/, ""));
  if (res.truncated) parts.push(t("multi.truncated"));
  return parts.join("\n");
}

async function runMultiExec() {
  if (DA.mode === "api") return runApiExec();
  const ids = [...document.querySelectorAll("#multi-conn-list .dev-pick-row input:checked")].map((c) => c.value);
  const kind = $("#mx-kind").value;
  const raw = $("#multi-cmds").value;
  if (!ids.length) { toast(t("multi.noconns"), "error"); return; }
  if (!raw.trim()) { toast(t("multi.nocmds"), "error"); return; }
  // Eigene Variablen ersetzen ({NAME}); fehlende Werte vorher abfragen
  const missing = mxFindVars(raw).filter((n) => !String(MX.varVals[n] ?? "").length);
  if (missing.length) { toast(t("mx.err.vars", { vars: missing.map((n) => `{${n}}`).join(", ") }), "error"); mxRenderVars(); return; }
  const text = mxSubstitute(raw, MX.varVals);
  const commands = kind === "script" ? text.split("\n") : text.split("\n").map((s) => s.trim()).filter(Boolean);
  const btn = $("#btn-multi-run");
  btn.disabled = true;
  $("#multi-status").textContent = t("multi.running");
  $("#multi-results").innerHTML = "";
  try {
    const r = await api("/api/multiexec", { method: "POST", json: { connection_ids: ids, commands, kind } });
    const ok = r.results.filter((x) => x.ok).length;
    $("#multi-status").textContent = t("multi.done", { ok, n: r.results.length });
    const wrap = $("#multi-results");
    for (const res of r.results) {
      const det = el("details", "key-details");
      det.open = true;
      const sum = el("summary");
      sum.innerHTML = inlineIcon(res.ok ? "circle-check" : "circle-x") + esc(res.name);
      const pre = el("pre", "multi-output");
      pre.textContent = multiResultText(res);
      det.append(sum, pre);
      wrap.appendChild(det);
    }
  } catch (e) {
    $("#multi-status").textContent = e.message;
  } finally {
    btn.disabled = false;
  }
}

// ---------------------------------------------------------------------------
// Multi-Exec über Hersteller-APIs (LW3, SVSI, Crestron REST, HTTP, TCP) – nur Admins
// ---------------------------------------------------------------------------
const DA = { mode: "ssh", targets: [], cur: null };
const DA_KINDS = ["lw3", "svsi", "crestron", "http", "tcp"];

function daKindName(k) { return t("devapi.kind." + k); }

// Ziel umschalten: SSH-Verbindungen oder Geräte-APIs
function mxSetTarget(mode) {
  DA.mode = mode === "api" && S.isAdmin ? "api" : "ssh";
  const api = DA.mode === "api";
  $("#mx-target-ssh").classList.toggle("active", !api);
  $("#mx-target-api").classList.toggle("active", api);
  $("#mx-target-ssh").setAttribute("aria-selected", String(!api));
  $("#mx-target-api").setAttribute("aria-selected", String(api));
  document.querySelectorAll("#modal-multiexec .mx-api-only").forEach((n) => n.classList.toggle("hidden", !api));
  $("#mx-kind").classList.toggle("hidden", api);
  $("#mx-kind-hint").classList.toggle("hidden", api);
  $("#multi-conns-lbl").textContent = t(api ? "mx.api.devices" : "multi.conns");
  $("#mx-cmd-lbl").textContent = t(api ? "mx.api.messages" : "multi.commands");
  $("#btn-multi-run").textContent = t(api ? "mx.api.run" : "multi.run");
  $("#multi-cmds").placeholder = api ? "GET /.ProductName" : "uptime";
  $("#multi-results").innerHTML = "";
  $("#multi-status").textContent = "";
  $("#multi-filter").value = "";
  if (api) loadApiTargets();
  else renderSshList();
}

async function loadApiTargets() {
  const wrap = $("#multi-conn-list");
  wrap.innerHTML = "";
  wrap.appendChild(el("div", "empty-hint", t("common.loading")));
  try {
    const r = await api("/api/devapi/targets");
    DA.targets = r.devices || [];
  } catch (e) {
    wrap.innerHTML = "";
    wrap.appendChild(el("div", "empty-hint", e.message));
    return;
  }
  renderApiList();
}

// Checkbox-Zustand über Neuaufbau hinweg erhalten
function daChecked() {
  return new Set([...document.querySelectorAll("#multi-conn-list .dev-pick-row input:checked")].map((c) => c.value));
}

function renderApiList() {
  const keep = daChecked();
  const wrap = $("#multi-conn-list");
  wrap.innerHTML = "";
  const all = $("#mx-api-all").checked;
  const list = DA.targets.filter((d) => all || d.profile);
  if (!list.length) {
    wrap.appendChild(el("div", "empty-hint", t(DA.targets.length ? "mx.api.none" : "mx.api.nodevices")));
    updateMultiCount();
    mxApiSyntax();
    return;
  }
  const groups = new Map();
  for (const d of list) {
    const g = d.group || "";
    if (!groups.has(g)) groups.set(g, []);
    groups.get(g).push(d);
  }
  const names = [...groups.keys()].sort((a, b) => (a === "" ? 1 : b === "" ? -1 : a.localeCompare(b)));
  for (const g of names) {
    const sec = el("div", "dev-pick-group");
    const gname = g || t("dev.nogroup");
    const head = el("label", "dev-pick-head");
    head.title = t("multi.group.title");
    const gcb = el("input");
    gcb.type = "checkbox";
    gcb.className = "dev-pick-gcb";
    head.append(gcb, el("span", "grip"), el("span", "dev-pick-gname", gname), el("span", "dev-pick-gcount", ""));
    sec.appendChild(head);
    gcb.onchange = () => {
      sec.querySelectorAll(".dev-pick-row:not(.hidden) input:not(:disabled)").forEach((c) => (c.checked = gcb.checked));
      updateMultiCount();
      mxApiSyntax();
    };
    for (const d of groups.get(g).sort((a, b) => a.name.localeCompare(b.name))) {
      const p = d.profile;
      const row = el("label", "dev-pick-row da-row" + (p ? "" : " da-noapi"));
      row.dataset.search = `${d.name} ${gname} ${d.host} ${d.vendor || ""} ${d.model || ""} ${p ? p.kind : ""}`.toLowerCase();
      const cb = el("input");
      cb.type = "checkbox";
      cb.value = d.id;
      cb.disabled = !p;
      cb.checked = !!p && keep.has(d.id);
      cb.onchange = () => { updateMultiCount(); mxApiSyntax(); };
      const dot = el("span", "da-dot da-" + (d.online || "unknown"));
      dot.title = t("mx.api.state." + (d.online || "unknown"));
      const badge = el("span", "da-kind" + (p ? "" : " off"), p ? `${daKindName(p.kind)} · ${p.tls ? "TLS " : ""}${p.port}` : t("mx.api.noapi"));
      badge.title = p ? (p.auto ? t("mx.api.auto.title") : t("mx.api.manual.title")) : t("mx.api.noapi.title");
      const target = el("span", "dev-pick-target", d.host);
      const cfg = el("button", "btn tiny icon da-cfg");
      cfg.type = "button";
      cfg.innerHTML = inlineIcon("wrench", 14);
      cfg.title = t("mx.api.cfg.title");
      cfg.onclick = (e) => { e.preventDefault(); e.stopPropagation(); openDevApi(d.id); };
      row.append(cb, dot, el("span", "dev-pick-name", d.name), badge, target, cfg);
      row.title = `${d.name} – ${d.host}${d.model ? " – " + d.model : ""}`;
      sec.appendChild(row);
    }
    wrap.appendChild(sec);
  }
  filterMultiExec();
  mxApiSyntax();
}

// Syntax-Hinweis passend zu den gewählten Geräten
function mxApiSyntax() {
  const box = $("#mx-api-syntax");
  if (DA.mode !== "api") return;
  const ids = daChecked();
  const kinds = [...new Set(DA.targets.filter((d) => ids.has(d.id) && d.profile).map((d) => d.profile.kind))];
  const show = kinds.length ? kinds : [];
  box.innerHTML = show.length
    ? show.map((k) => `<div><b>${esc(daKindName(k))}:</b> <code>${esc(t("devapi.syntax." + k))}</code></div>`).join("")
    : esc(t("mx.api.syntax.none"));
}

async function runApiExec() {
  const ids = [...daChecked()];
  const raw = $("#multi-cmds").value;
  if (!ids.length) { toast(t("multi.noconns"), "error"); return; }
  if (!raw.trim()) { toast(t("multi.nocmds"), "error"); return; }
  const missing = mxFindVars(raw).filter((n) => !String(MX.varVals[n] ?? "").length);
  if (missing.length) { toast(t("mx.err.vars", { vars: missing.map((n) => `{${n}}`).join(", ") }), "error"); mxRenderVars(); return; }
  const messages = mxSubstitute(raw, MX.varVals).split("\n").filter((s) => s.trim());
  const btn = $("#btn-multi-run");
  btn.disabled = true;
  $("#multi-status").textContent = t("multi.running");
  $("#multi-results").innerHTML = "";
  try {
    const r = await api("/api/devapi/exec", { method: "POST", json: { device_ids: ids, messages } });
    const ok = r.results.filter((x) => x.ok).length;
    $("#multi-status").textContent = t("multi.done", { ok, n: r.results.length });
    const wrap = $("#multi-results");
    for (const res of r.results) wrap.appendChild(daResultBox(res));
  } catch (e) {
    $("#multi-status").textContent = e.message;
  } finally {
    btn.disabled = false;
  }
}

// Ergebnis eines Geräts: je Nachricht gesendet → empfangen
function daResultBox(res) {
  const det = el("details", "key-details da-result");
  det.open = true;
  const sum = el("summary");
  sum.innerHTML = inlineIcon(res.ok ? "circle-check" : "circle-x") + esc(res.name) +
    ` <span class="da-kind">${esc(daKindName(res.kind))} · ${esc(String(res.port))}</span>`;
  det.appendChild(sum);
  if (res.error) det.appendChild(daErrorBox(res.error, res.id));
  for (const x of res.exchanges || []) det.appendChild(daExchange(x));
  return det;
}

function daExchange(x) {
  const box = el("div", "da-ex" + (x.ok ? "" : " bad"));
  const s = el("div", "da-sent");
  s.innerHTML = `<span class="da-dir" title="${esc(t("mx.api.sent"))}">→</span>`;
  s.appendChild(el("code", "", x.sent));
  const r = el("pre", "multi-output da-recv");
  r.textContent = x.received;
  r.title = t("mx.api.received");
  box.append(s, r);
  return box;
}

function daErrorBox(err, id) {
  const box = el("div", "da-err");
  box.appendChild(el("div", "da-err-msg", srvText(err.message)));
  const hint = t("devapi.err." + err.code);
  if (hint && hint !== "devapi.err." + err.code) box.appendChild(el("div", "form-hint", hint));
  if (id) {
    const b = el("button", "btn tiny", t("mx.api.cfg"));
    b.type = "button";
    b.onclick = () => openDevApi(id);
    box.appendChild(b);
  } else if (err.code === "cert_changed" && DA.cur) {
    // im Einrichtungsdialog: gemerktes Zertifikat nach Rückfrage verwerfen
    box.appendChild(devApiForgetCertButton());
  }
  return box;
}

function devApiForgetCertButton() {
  const b = el("button", "btn tiny", t("devapi.cert.forget"));
  b.type = "button";
  b.id = "btn-devapi-cert-forget";
  b.onclick = async () => {
    const d = DA.cur;
    if (!(await uiConfirm(t("devapi.cert.confirm", { name: d.name, host: d.host })))) return;
    try {
      const r = await api(`/api/devapi/${encodeURIComponent(d.id)}/cert`, { method: "DELETE" });
      toast(t("devapi.cert.forgotten"));
      await devApiReloadCur(r.device);
      openDevApi(d.id);
    } catch (e) { toast(e.message, "error"); }
  };
  return b;
}

// --- Dialog „Geräte-API einrichten“ ----------------------------------------
function openDevApi(id) {
  const d = DA.targets.find((x) => x.id === id);
  if (!d) return;
  DA.cur = d;
  $("#devapi-title").textContent = t("devapi.title") + ": " + d.name;
  $("#devapi-dev").innerHTML = `${inlineIcon("plug", 14)} ${esc(d.host)}${d.vendor ? " · " + esc(d.vendor) : ""}${d.model ? " · " + esc(d.model) : ""}` +
    (d.api.configured ? ` · <span class="muted">${esc(t("devapi.configured", { when: new Date(d.api.configured * 1000).toLocaleString(uiLocale()) }))}</span>` : "");
  if (d.cert_fingerprint) {
    const c = el("div", "devapi-cert");
    c.appendChild(el("span", "muted", t("devapi.cert", { fp: d.cert_fingerprint })));
    c.appendChild(devApiForgetCertButton());
    $("#devapi-dev").appendChild(c);
  }
  const sel = $("#devapi-kind");
  sel.innerHTML = "";
  const autoLbl = d.auto_kind ? t("devapi.kind.auto", { kind: daKindName(d.auto_kind) }) : t("devapi.kind.auto.none");
  for (const [v, lbl] of [["", autoLbl], ...DA_KINDS.map((k) => [k, daKindName(k)]), ["off", t("devapi.kind.off")]]) {
    const o = el("option", "", lbl);
    o.value = v;
    sel.appendChild(o);
  }
  sel.value = d.api.kind || "";
  $("#devapi-port").value = d.api.port || "";
  $("#devapi-tls").checked = d.profile ? d.profile.tls : !!d.api.tls;
  $("#devapi-user").value = d.username || "";
  $("#devapi-pass").value = "";
  $("#devapi-pass").placeholder = d.has_password ? t("devapi.pass.keep") : "";
  $("#devapi-result").classList.add("hidden");
  devApiRender();
  $("#modal-devapi").classList.remove("hidden");
}

function devApiKind() {
  const v = $("#devapi-kind").value;
  if (v === "off") return "";
  return v || (DA.cur && DA.cur.auto_kind) || "";
}

// Hinweise zur Gerätekonfiguration je API-Art + Einrichtung am Gerät
function devApiRender() {
  const k = devApiKind();
  const tlsOk = k === "crestron" || k === "http";
  $("#devapi-tls").disabled = !tlsOk;
  const def = { lw3: 6107, svsi: 50002, crestron: $("#devapi-tls").checked ? 443 : 80, http: $("#devapi-tls").checked ? 443 : 80 }[k];
  $("#devapi-port").placeholder = def ? String(def) : (k === "tcp" ? t("devapi.port.needed") : "");
  const hint = $("#devapi-hint");
  hint.innerHTML = "";
  if (!k) { hint.appendChild(el("div", "form-hint", t("devapi.hint.none"))); }
  else {
    hint.appendChild(el("div", "devapi-hint-title", t("devapi.hint.title", { kind: daKindName(k) })));
    const ul = el("ul", "devapi-steps");
    for (let i = 1; i <= 4; i++) {
      const key = `devapi.hint.${k}.${i}`;
      const txt = t(key);
      if (txt && txt !== key) ul.appendChild(el("li", "", txt));
    }
    hint.appendChild(ul);
    const sx = el("div", "form-hint");
    sx.innerHTML = `${esc(t("devapi.syntax"))} <code>${esc(t("devapi.syntax." + k))}</code>`;
    hint.appendChild(sx);
  }
  // Einrichtung am Gerät: nur Crestron (Authentifizierung über die SSH-Konsole)
  if (k === "crestron") {
    const box = el("div", "devapi-devsetup");
    box.appendChild(el("div", "devapi-hint-title", t("devapi.dev.title")));
    box.appendChild(el("div", "form-hint", t("devapi.dev.text")));
    const conns = S.connections.filter((c) => (c.protocol || "ssh") === "ssh" && String(c.host).trim().toLowerCase() === DA.cur.host.trim().toLowerCase());
    const row = el("div", "devapi-dev-row");
    const sel = el("select");
    sel.id = "devapi-conn";
    sel.title = t("devapi.dev.conn.title");
    if (!conns.length) {
      const o = el("option", "", t("devapi.dev.noconn"));
      o.value = "";
      sel.appendChild(o);
      sel.disabled = true;
    }
    for (const c of conns) {
      const o = el("option", "", `${c.name} (${c.username}@${c.host}:${c.port})`);
      o.value = c.id;
      sel.appendChild(o);
    }
    const rb = el("label", "radio");
    rb.title = t("devapi.dev.reboot.title");
    const cb = el("input");
    cb.type = "checkbox";
    cb.id = "devapi-reboot";
    rb.append(cb, document.createTextNode(" " + t("devapi.dev.reboot")));
    const go = el("button", "btn");
    go.type = "button";
    go.id = "btn-devapi-macro";
    go.innerHTML = inlineIcon("square-code", 16) + `<span>${esc(t("devapi.macro"))}</span>`;
    go.title = t("devapi.macro.title");
    go.disabled = !conns.length;
    go.onclick = devApiDeviceSetup;
    row.append(sel, rb, go);
    box.appendChild(row);
    hint.appendChild(box);
  }
}

function devApiBody() {
  const port = parseInt($("#devapi-port").value, 10);
  const k = $("#devapi-kind").value;
  const body = {
    api: { kind: k, port: port > 0 ? port : null, tls: ($("#devapi-kind").value === "" && !$("#devapi-port").value) ? null : $("#devapi-tls").checked },
    username: $("#devapi-user").value.trim(),
  };
  const pw = $("#devapi-pass").value;
  if (pw) body.password = pw;
  return body;
}

function devApiShow(r) {
  const box = $("#devapi-result");
  box.classList.remove("hidden");
  box.innerHTML = "";
  box.classList.toggle("ok", !!r.ok);
  box.appendChild(el("div", "devapi-res-title", t(r.ok ? "devapi.res.ok" : "devapi.res.fail")));
  if (r.steps && r.steps.length) {
    const ul = el("ul", "devapi-steps");
    for (const s of r.steps) {
      const [a, b, c] = s.split(":");
      let txt = s;
      if (a === "port") txt = t(c === "open" ? "devapi.step.port.open" : "devapi.step.port.closed", { port: b });
      else if (a === "saved") txt = t("devapi.step.saved");
      else if (a === "insecure") txt = t("devapi.step.insecure");
      else if (a === "test") txt = t(b === "ok" ? "devapi.step.test.ok" : "devapi.step.test.fail");
      ul.appendChild(el("li", "", txt));
    }
    box.appendChild(ul);
  }
  if (r.error) box.appendChild(daErrorBox(r.error, null));
  for (const x of r.exchanges || []) box.appendChild(daExchange(x));
}

async function devApiReloadCur(device) {
  if (device) {
    const i = DA.targets.findIndex((x) => x.id === device.id);
    if (i >= 0) DA.targets[i] = device;
    DA.cur = device;
  } else {
    await loadApiTargets();
    DA.cur = DA.targets.find((x) => x.id === DA.cur.id) || DA.cur;
  }
  if (DA.mode === "api") renderApiList();
}

async function devApiSave() {
  try {
    const d = await api(`/api/devapi/${encodeURIComponent(DA.cur.id)}`, { method: "PUT", json: devApiBody() });
    toast(t("devapi.saved"));
    $("#devapi-pass").value = "";
    await devApiReloadCur(d);
    openDevApi(d.id);
  } catch (e) { toast(e.message, "error"); }
}

async function devApiAuto() {
  const btn = $("#btn-devapi-auto");
  btn.disabled = true;
  try {
    let r = await api(`/api/devapi/${encodeURIComponent(DA.cur.id)}/setup`, { method: "POST", json: devApiBody() });
    // nur ein unverschlüsselter Port: erst nach ausdrücklicher Bestätigung einrichten
    if (r.error && r.error.code === "insecure_http" && (await uiConfirm(t("devapi.http.confirm", { port: r.port })))) {
      r = await api(`/api/devapi/${encodeURIComponent(DA.cur.id)}/setup`, { method: "POST", json: { ...devApiBody(), allow_http: true } });
    }
    if (r.device) await devApiReloadCur(r.device);
    if (r.device) openDevApi(r.device.id);
    devApiShow(r);
  } catch (e) { toast(e.message, "error"); }
  finally { btn.disabled = false; }
}

async function devApiTest() {
  const btn = $("#btn-devapi-test");
  btn.disabled = true;
  try {
    const r = await api(`/api/devapi/${encodeURIComponent(DA.cur.id)}/test`, { method: "POST" });
    devApiShow(r);
  } catch (e) { toast(e.message, "error"); }
  finally { btn.disabled = false; }
}

// Einrichtung AM GERÄT (Crestron): ändert das Gerät, daher ausdrückliche Bestätigung
async function devApiDeviceSetup() {
  const d = DA.cur;
  const user = $("#devapi-user").value.trim();
  const pass = $("#devapi-pass").value;
  const conn = $("#devapi-conn") && $("#devapi-conn").value;
  if (!conn) { toast(t("devapi.dev.noconn"), "error"); return; }
  if (!user || pass.length < 6) { toast(t("devapi.dev.needcreds"), "error"); return; }
  const reboot = $("#devapi-reboot").checked;
  if (!(await uiConfirm(t("devapi.dev.confirm", { name: d.name, host: d.host, user }) + (reboot ? "\n\n" + t("devapi.dev.confirm.reboot") : "")))) return;
  const btn = $("#btn-devapi-macro");
  btn.disabled = true;
  try {
    const r = await api(`/api/devapi/${encodeURIComponent(d.id)}/device-setup`, { method: "POST", json: { connection_id: conn, username: user, password: pass, reboot } });
    const box = $("#devapi-result");
    box.classList.remove("hidden");
    box.classList.toggle("ok", !!r.ok);
    box.innerHTML = "";
    box.appendChild(el("div", "devapi-res-title", r.ok ? t(r.status === "already" ? "devapi.dev.already" : "devapi.dev.done") : t("devapi.dev.fail")));
    if (r.error) box.appendChild(el("div", "da-err-msg", srvText(r.error)));
    if (r.transcript) {
      const pre = el("pre", "multi-output");
      pre.textContent = r.transcript;
      box.appendChild(pre);
    }
    if (r.ok) await devApiReloadCur(null);
  } catch (e) { toast(e.message, "error"); }
  finally { btn.disabled = false; }
}

// ---------------------------------------------------------------------------
// Netzwerk-Discovery (Admins): Dienste im Subnetz finden und übernehmen
// ---------------------------------------------------------------------------
// Zuletzt automatisch eingetragenes Ziel (wird beim Schnittstellenwechsel ersetzt,
// eine eigene Eingabe des Benutzers dagegen nicht)
let discAutoTarget = "";

// IPv4-Netz einer Schnittstelle als CIDR, höchstens 1024 Adressen (/22).
function discSubnetFor(addr, prefix) {
  const parts = addr.split(".").map((x) => parseInt(x, 10));
  if (parts.length !== 4 || parts.some((x) => isNaN(x))) return "";
  const p = Math.min(30, Math.max(22, prefix || 24));
  const ip = ((parts[0] << 24) | (parts[1] << 16) | (parts[2] << 8) | parts[3]) >>> 0;
  const mask = p === 0 ? 0 : (0xffffffff << (32 - p)) >>> 0;
  const net = (ip & mask) >>> 0;
  return `${net >>> 24}.${(net >>> 16) & 255}.${(net >>> 8) & 255}.${net & 255}/${p}`;
}

// Art der Schnittstelle als kurzes Kennzeichen (LAN/WLAN/virtuell)
function ifKindTag(kind) {
  if (kind === "wireless") return t("netif.kind.wireless");
  if (kind === "wired") return t("netif.kind.wired");
  if (kind === "virtual") return t("netif.kind.virtual");
  return "";
}

function ifLabel(name, kind, extra) {
  const tag = ifKindTag(kind);
  return `${name}${tag ? " · " + tag : ""}${extra ? " (" + extra + ")" : ""}`;
}

async function fillDiscoveryInterfaces() {
  const sel = $("#disc-iface");
  const prev = sel.value;
  sel.innerHTML = "";
  const auto = el("option", "", t("disc.iface.auto"));
  auto.value = "";
  sel.appendChild(auto);
  let ifs = [];
  try {
    ifs = await api("/api/netifs");
  } catch (_) {}
  // Pro Schnittstelle eine Zeile, IPv4 zuerst (Loopback ausgelassen)
  const byName = new Map();
  for (const i of ifs) {
    if (i.name === "lo") continue;
    if (!byName.has(i.name)) byName.set(i.name, []);
    byName.get(i.name).push(i);
  }
  // Automatisch: alle LAN- und WLAN-Netze zusammen als Ziel vorschlagen
  const allNets = [];
  for (const [name, list] of byName) {
    const v4 = list.filter((i) => !i.addr.includes(":"));
    const shown = (v4.length ? v4 : list).map((i) => (i.prefix != null ? `${i.addr}/${i.prefix}` : i.addr));
    const kind = list[0].kind;
    const o = el("option", "", ifLabel(name, kind, shown.join(", ")));
    o.value = name;
    o.dataset.kind = kind || "";
    if (v4.length) {
      o.dataset.subnet = discSubnetFor(v4[0].addr, v4[0].prefix);
      if ((kind === "wired" || kind === "wireless") && o.dataset.subnet && !allNets.includes(o.dataset.subnet)) allNets.push(o.dataset.subnet);
    }
    sel.appendChild(o);
  }
  if (allNets.length) auto.dataset.subnet = allNets.slice(0, 4).join(", ");
  sel.value = [...sel.options].some((o) => o.value === prev) ? prev : "";
  onDiscoveryIfaceChange();
}

function onDiscoveryIfaceChange() {
  const opt = $("#disc-iface").selectedOptions[0];
  const subnet = opt && opt.dataset.subnet;
  const input = $("#disc-target");
  const cur = input.value.trim();
  if (subnet && (!cur || cur === discAutoTarget)) {
    input.value = subnet;
    discAutoTarget = subnet;
  }
}

// Reiter Discovery vorbereiten (beim ersten Öffnen; Ergebnisse bleiben stehen)
function prepareDiscovery() {
  if (!DEV.discReady) {
    DEV.discReady = true;
    $("#disc-results").innerHTML = "";
    $("#disc-status").textContent = "";
  }
  fillDiscoveryInterfaces();
  loadCustomStds();
  setTimeout(() => { if (!$("#dev-pane-disc").classList.contains("hidden")) $("#disc-target").focus(); }, 0);
}

// ---------------------------------------------------------------------------
// AV-Standards: eigene neutrale Icons, Farben (CSS .av-<key>) und Beschreibung
// ---------------------------------------------------------------------------
const AV_STANDARDS = [
  { key: "ndi", icon: "av-ndi", label: "NDI" },
  { key: "dante", icon: "av-dante", label: "Dante" },
  { key: "aes67", icon: "av-aes67", label: "AES67" },
  { key: "ravenna", icon: "av-ravenna", label: "RAVENNA" },
  { key: "st2110", icon: "av-st2110", label: "ST 2110" },
  { key: "nmos", icon: "av-nmos", label: "NMOS" },
  { key: "ipmx", icon: "av-ipmx", label: "IPMX" },
  { key: "sdvoe", icon: "av-sdvoe", label: "SDVoE" },
  { key: "avb", icon: "av-avb", label: "AVB/Milan" },
  { key: "qsys", icon: "av-qsys", label: "Q-SYS" },
  { key: "airplay", icon: "av-airplay", label: "AirPlay" },
  // Lichtsteuerung (Theater, Bühne, Event)
  { key: "sacn", icon: "av-sacn", label: "sACN" },
  { key: "artnet", icon: "av-artnet", label: "Art-Net" },
  { key: "rdm", icon: "av-rdm", label: "RDM/RDMnet" },
  { key: "osc", icon: "av-osc", label: "OSC" },
  { key: "kinet", icon: "av-kinet", label: "KiNET" },
  { key: "manet", icon: "av-manet", label: "MA-Net" },
  // Hersteller-Plattformen: AV-over-IP-Codecs und Mediensteuerungen
  { key: "crestron", icon: "av-crestron", label: "Crestron" },
  { key: "amx", icon: "av-amx", label: "AMX SVSI" },
  { key: "matrox", icon: "av-matrox", label: "Matrox" },
  { key: "lightware", icon: "av-lightware", label: "Lightware" },
  // weitere Standards (v1.78): Steuerung, Kameras, Takt, Streaming, Gebäude, Netz
  { key: "aes70", icon: "av-aes70", label: "AES70/OCA" },
  { key: "ptp", icon: "av-ptp", label: "PTP" },
  { key: "st2022", icon: "av-st2022", label: "ST 2022" },
  { key: "jpegxs", icon: "av-jpegxs", label: "JPEG XS" },
  { key: "srt", icon: "av-srt", label: "SRT" },
  { key: "onvif", icon: "av-onvif", label: "ONVIF" },
  { key: "pjlink", icon: "av-pjlink", label: "PJLink" },
  { key: "visca", icon: "av-visca", label: "VISCA" },
  { key: "googlecast", icon: "av-googlecast", label: "Google Cast" },
  { key: "ssdp", icon: "av-ssdp", label: "UPnP/SSDP" },
  { key: "lldp", icon: "av-lldp", label: "LLDP" },
  { key: "psn", icon: "av-psn", label: "PSN" },
  { key: "rtpmidi", icon: "av-rtpmidi", label: "RTP-MIDI" },
  { key: "emberplus", icon: "av-emberplus", label: "Ember+" },
  { key: "mvr", icon: "av-mvr", label: "MVR-xchange" },
  { key: "knx", icon: "av-knx", label: "KNX" },
];
// Allgemeine Netz-Standards: melden auch PCs/Router, wählen Discovery-Treffer nicht von selbst aus
const GENERIC_KEYS = ["ssdp", "lldp"];
const PLATFORM_KEYS = ["crestron", "amx", "matrox", "lightware"];
const AV_BY_KEY = Object.fromEntries(AV_STANDARDS.map((s) => [s.key, s]));
// Eigene Standards (vom Admin angelegt, Schlüssel „c_<id>“): werden an AV_STANDARDS angehängt
let CUSTOM_STDS = [];
function applyCustomStds(list) {
  CUSTOM_STDS = list || [];
  for (let i = AV_STANDARDS.length - 1; i >= 0; i--) if (AV_STANDARDS[i].custom) { delete AV_BY_KEY[AV_STANDARDS[i].key]; AV_STANDARDS.splice(i, 1); }
  for (const c of CUSTOM_STDS) {
    if (!c.enabled) continue;
    const s = { key: c.key, icon: c.icon || "radio-tower", label: c.name, desc: c.description || "", color: c.color || "slate", custom: true };
    AV_STANDARDS.push(s);
    AV_BY_KEY[s.key] = s;
  }
  const row = $("#disc-custom-row");
  if (row) row.classList.toggle("hidden", !CUSTOM_STDS.some((c) => c.enabled));
}
async function loadCustomStds() {
  try {
    const r = await api("/api/av/custom");
    applyCustomStds(r.standards);
    return r;
  } catch (e) {
    return null;
  }
}
// CSS-Klasse (Farbe) und Beschreibung eines Standards – eingebaut oder eigen
function avCls(key) {
  const s = AV_BY_KEY[key];
  return s && s.custom ? `av-col-${s.color}` : `av-${key}`;
}
function avDesc(key) {
  const s = AV_BY_KEY[key];
  if (!s) return "";
  return s.custom ? s.desc || t("cstd.nodesc") : t(`av.${key}.desc`);
}
// Haupt-Icon eines Geräts: der spezifischste Standard zuerst (IPMX vor ST 2110/NMOS)
const AV_PRIORITY = ["ipmx", "sdvoe", "crestron", "amx", "lightware", "matrox", "ndi", "dante", "qsys", "pjlink", "visca", "onvif", "knx", "emberplus", "manet", "kinet", "artnet", "sacn", "psn", "mvr", "ravenna", "aes70", "aes67", "jpegxs", "st2022", "st2110", "nmos", "rdm", "osc", "rtpmidi", "avb", "srt", "airplay", "googlecast", "ptp", "ssdp", "lldp"];
function primaryStd(list) {
  const l = (list || []).filter((k) => AV_BY_KEY[k]);
  // eigene Standards sind am spezifischsten (vom Admin gezielt angelegt)
  return l.find((k) => AV_BY_KEY[k].custom) || AV_PRIORITY.find((k) => l.includes(k)) || l[0];
}

// Badge: Icon + Kurzname, Tooltip mit Beschreibung (und optional Quelle)
function avBadge(key, opts = {}) {
  const s = AV_BY_KEY[key];
  if (!s) return el("span");
  const b = el("span", `av-badge ${avCls(key)}${opts.compact ? " compact" : ""}`);
  b.innerHTML = icon(s.icon, opts.compact ? 13 : 14) + (opts.compact ? "" : `<span>${esc(s.label)}</span>`);
  b.title = `${s.label}${s.custom ? ` (${t("cstd.own")})` : ""} – ${avDesc(key)}${opts.why ? `\n${t("av.why")}: ${opts.why}` : ""}`;
  return b;
}

// Versionen/Varianten eines Standards (NDI 5, NDI|HX3, Milan, IS-05 v1.1 …) als Text
function avVariants(key, variants) {
  return (variants || []).filter((v) => v.standard === key);
}

function avBadges(keys, evidence, compact, variants) {
  const wrap = el("span", "av-badges");
  for (const k of keys || []) {
    const why = (evidence || []).filter((e) => e.standard === k).map((e) => srvText(e.source)).join(", ");
    const b = avBadge(k, { compact, why });
    const vs = avVariants(k, variants);
    if (vs.length) {
      if (!compact) b.appendChild(el("span", "av-var", vs.map((v) => srvText(v.label)).join(" · ")));
      b.title += `\n${t("av.variant")}: ` + vs.map((v) => `${srvText(v.label)} (${srvText(v.source)})`).join(", ");
    }
    wrap.appendChild(b);
  }
  return wrap;
}

// ---------------------------------------------------------------------------
// Discovery-Ergebnis (pro Host): Dienste, SNMP, AV-Standards, Übernahme ins Inventar
// ---------------------------------------------------------------------------
let discLast = null;

function discSnmpBody() {
  if (!$("#disc-snmp").checked) return null;
  const version = $("#disc-snmp-ver").value;
  return {
    enabled: true,
    version,
    port: parseInt($("#disc-snmp-port").value, 10) || 161,
    communities: $("#disc-snmp-comm").value.split(",").map((s) => s.trim()).filter(Boolean).slice(0, 5),
    v3_user: $("#disc-snmp-user").value.trim(),
    auth: $("#disc-snmp-auth").value,
    auth_pass: $("#disc-snmp-authpass").value,
    privp: $("#disc-snmp-priv").value,
    priv_pass: $("#disc-snmp-privpass").value,
  };
}

function onDiscSnmpToggle() {
  $("#disc-snmp-box").classList.toggle("hidden", !$("#disc-snmp").checked);
  const v3 = $("#disc-snmp-ver").value === "v3";
  document.querySelectorAll(".disc-snmp-v3").forEach((n) => n.classList.toggle("hidden", !v3));
  document.querySelectorAll(".disc-snmp-comm").forEach((n) => n.classList.toggle("hidden", v3));
}

const PORT_PROTO = { 22: "ssh", 23: "telnet", 3389: "rdp", 5900: "vnc" };

// Lichtsteuerung (Discovery): sACN-Quelle/Universen und Art-Net-Knoten als Textzeilen
function universeRanges(list) {
  const u = [...(list || [])].sort((a, b) => a - b);
  const out = [];
  for (let i = 0; i < u.length; i++) {
    let j = i;
    while (j + 1 < u.length && u[j + 1] === u[j] + 1) j++;
    out.push(j > i ? `${u[i]}–${u[j]}` : String(u[i]));
    i = j;
  }
  return out.join(", ");
}
function portAddr(pa) { return `${(pa >> 8) & 0x7f}:${(pa >> 4) & 0x0f}:${pa & 0x0f}`; }
function lightLines(l) {
  const out = [];
  if (!l) return out;
  if (l.sacn_source || (l.sacn_universes || []).length) {
    const u = (l.sacn_universes || []).length ? `${t("light.universes")} ${universeRanges(l.sacn_universes)}` : "";
    out.push({ tag: "sACN", text: [l.sacn_source, u].filter(Boolean).join(" · ") });
  }
  const a = l.artnet;
  if (a) {
    const parts = [a.short_name, a.long_name && a.long_name !== a.short_name ? a.long_name : ""];
    if ((a.port_addresses || []).length) parts.push(`${t("light.ports")} ${a.port_addresses.slice(0, 8).map(portAddr).join(", ")}`);
    if (a.rdm) parts.push("RDM");
    out.push({ tag: "Art-Net", text: parts.filter(Boolean).join(" · ") });
  }
  const extra = [];
  if (l.artnet_controller) extra.push(t("light.controller"));
  if ((l.artnet_dmx || []).length) extra.push(`${t("light.dmx")} (${l.artnet_dmx.slice(0, 8).map(portAddr).join(", ")})`);
  if (extra.length) out.push({ tag: "Art-Net", text: extra.join(" · ") });
  return out;
}

// Herstellerdaten (Crestron/AMX/Matrox/Lightware) als eine Textzeile
function platformText(p) {
  if (!p) return "";
  const parts = [[p.make, p.model].filter(Boolean).join(" ")];
  if (p.role && p.role !== "other") parts.push(t("role." + p.role));
  if (p.name && p.name !== p.model) parts.push(p.name);
  if (p.firmware) parts.push(`${t("plat.fw")} ${p.firmware}`);
  if (p.serial) parts.push(`${t("plat.sn")} ${p.serial}`);
  for (const d of p.detail || []) parts.push(srvText(d));
  return parts.filter(Boolean).join(" · ");
}

async function runDiscoveryScan() {
  const target = $("#disc-target").value.trim();
  const iface = $("#disc-iface").value || null;
  const ports = $("#disc-ports").value.split(",").map((s) => parseInt(s.trim())).filter((n) => n > 0);
  const snmp = discSnmpBody();
  const btn = $("#btn-disc-start");
  btn.disabled = true;
  $("#disc-status").textContent = t("disc.scanning");
  $("#disc-results").innerHTML = "";
  $("#disc-import-bar").classList.add("hidden");
  try {
    const r = await api("/api/discovery/scan", {
      method: "POST",
      json: { target, ports, interface: iface, snmp, av: $("#disc-av").checked, light: $("#disc-light").checked, platforms: $("#disc-platforms").checked, more: $("#disc-more").checked, custom: $("#disc-custom").checked },
    });
    discLast = { r, snmp };
    const hosts = r.hosts || [];
    $("#disc-status").textContent = t("disc.done.hosts", { n: hosts.length, s: r.hits.length });
    const wrap = $("#disc-results");
    if (!hosts.length) {
      wrap.textContent = t("disc.empty");
      return;
    }
    const table = el("table", "sftp-table audit-table disc-table");
    table.innerHTML = `<thead><tr><th><input type="checkbox" id="disc-all" title="${esc(t("disc.selectall"))}"></th><th>${esc(t("disc.col.host"))}</th><th>${esc(t("disc.col.std"))}</th><th>${esc(t("disc.col.services"))}</th><th>${esc(t("disc.col.info"))}</th></tr></thead>`;
    const tb = el("tbody");
    hosts.forEach((h, idx) => {
      const tr = el("tr");
      const tdSel = el("td");
      const cb = el("input");
      cb.type = "checkbox";
      cb.className = "disc-sel";
      cb.dataset.idx = idx;
      cb.checked = !h.device_id && ((h.standards || []).some((k) => !GENERIC_KEYS.includes(k)) || !!h.snmp);
      tdSel.appendChild(cb);
      const tdHost = el("td");
      tdHost.innerHTML = `<b>${esc(h.host)}</b>` + (h.mac ? `<div class="muted small">${esc(h.mac)}${h.vendor ? " · " + esc(h.vendor) : ""}</div>` : "");
      if (h.via) {
        const v = el("div", "pill-via" + (h.via.kind === "wireless" ? " wlan" : ""), ifLabel(h.via.name, h.via.kind));
        v.title = t("disc.via.title", { i: h.via.name });
        tdHost.appendChild(v);
      }
      if (h.device_id) tdHost.appendChild(el("div", "pill-known", t("disc.known")));
      const tdStd = el("td");
      tdStd.appendChild(avBadges(h.standards, h.evidence, false, h.variants));
      const tdSvc = el("td", "disc-svcs");
      for (const s of h.services || []) {
        const proto = PORT_PROTO[s.port];
        const chip = el("span", "svc-chip", String(s.port));
        if (s.banner) chip.title = s.banner;
        if (proto) {
          const add = iconButton("btn small icon", "plus", t("disc.add.title", { p: proto.toUpperCase() }));
          add.onclick = () => {
            minimizeDevicesWindow();
            openConnModal({ name: `${(h.snmp && h.snmp.sys.name) || h.host} (${proto.toUpperCase()})`, protocol: proto, host: h.host, port: s.port, bind_device: r.interface || null });
          };
          chip.appendChild(add);
        }
        tdSvc.appendChild(chip);
      }
      const tdInfo = el("td", "disc-info");
      const lines = [];
      if (h.snmp && h.snmp.sys) {
        const sy = h.snmp.sys;
        lines.push(`<span class="tag">SNMP</span> ${esc(sy.name || "")} ${sy.descr ? `<span class="muted">${esc(sy.descr.slice(0, 90))}</span>` : ""}`);
      }
      if (h.mdns && (h.mdns.instances || []).length) lines.push(`<span class="tag">mDNS</span> ${esc(h.mdns.instances.slice(0, 3).join(", "))}`);
      if ((h.sap_sessions || []).length) lines.push(`<span class="tag">SAP</span> ${esc(h.sap_sessions.slice(0, 3).join(", "))}`);
      if (h.qdp && Object.keys(h.qdp).length) lines.push(`<span class="tag">QDP</span> ${esc(Object.values(h.qdp).join(" · "))}`);
      for (const l of lightLines(h.light)) lines.push(`<span class="tag">${esc(l.tag)}</span> ${esc(l.text)}`);
      // Gerätedaten ohne Plattform und ohne Hersteller (KNX, PSN …) stehen schon in den Infozeilen darunter
      const plainMore = h.platform && !h.platform.platform && !h.platform.make && (h.more || []).length;
      if (h.platform && !plainMore) lines.push(`<span class="tag">${esc(h.platform.make || "API")}</span> ${esc(platformText(h.platform))}`);
      for (const m of h.more || []) lines.push(`<span class="tag">${esc(m.tag)}</span> ${esc(m.text)}`);
      tdInfo.innerHTML = lines.join("<br>") || "–";
      [tdSel, tdHost, tdStd, tdSvc, tdInfo].forEach((td) => tr.appendChild(td));
      tb.appendChild(tr);
    });
    table.appendChild(tb);
    wrap.appendChild(table);
    $("#disc-all").onchange = (e) => document.querySelectorAll(".disc-sel").forEach((c) => (c.checked = e.target.checked));
    $("#disc-import-bar").classList.remove("hidden");
    $("#disc-import-status").textContent = "";
  } catch (e) {
    $("#disc-status").textContent = e.message;
  } finally {
    btn.disabled = false;
  }
}

// Ausgewählte Hosts ins Geräte-Inventar übernehmen (inkl. der SNMP-Zugangsdaten,
// mit denen der Host geantwortet hat – serverseitig verschlüsselt gespeichert)
async function importDiscovered() {
  if (!discLast) return;
  const { r, snmp } = discLast;
  const items = [];
  document.querySelectorAll(".disc-sel:checked").forEach((cb) => {
    const h = r.hosts[parseInt(cb.dataset.idx)];
    const it = {
      host: h.host,
      mac: h.mac || undefined,
      vendor: h.vendor || undefined,
      interface: r.interface || "",
      evidence: h.evidence,
      services: h.services,
      mdns_names: h.mdns ? h.mdns.instances : [],
      sap_sessions: h.sap_sessions || [],
      sap_sdp: h.sap_sdp || [],
      lighting: lightLines(h.light).map((l) => `${l.tag}: ${l.text}`).concat((h.more || []).map((m) => `${m.tag}: ${m.text}`)),
      platform: h.platform || undefined,
      variants: h.variants || [],
    };
    const pl = h.platform;
    if (pl) {
      if (pl.model) it.model = pl.model;
      if (!h.snmp) it.name = pl.name || pl.model || undefined;
      if (!it.vendor && pl.make) it.vendor = pl.make;
      if (!it.mac && pl.mac) it.mac = pl.mac;
    }
    const an = h.light && h.light.artnet;
    if (an && !h.snmp) it.name = an.short_name || undefined;
    else if (!h.snmp && h.light && h.light.sacn_source) it.name = h.light.sacn_source;
    if (an && an.long_name) it.model = an.long_name;
    if (h.mdns && h.mdns.txt && h.mdns.txt.model) it.model = h.mdns.txt.model;
    // Google Cast: TXT md = Modell, fn = Name
    if (h.mdns && h.mdns.txt && h.mdns.txt.md && !it.model) it.model = h.mdns.txt.md;
    if (h.mdns && h.mdns.txt && h.mdns.txt.fn && !h.snmp && !it.name) it.name = h.mdns.txt.fn;
    if (h.snmp && h.snmp.sys) {
      const sy = h.snmp.sys;
      it.sys_descr = sy.descr || undefined;
      it.sys_object_id = sy.object_id || undefined;
      it.sys_name = sy.name || undefined;
      it.location = sy.location || undefined;
      it.name = sy.name || undefined;
      if (snmp) {
        it.snmp = {
          enabled: true,
          version: snmp.version,
          port: snmp.port || 161,
          v3_user: snmp.v3_user,
          auth: snmp.auth,
          privp: snmp.privp,
          context: "",
          poll_interval: 300,
        };
        if (snmp.version === "v3") {
          it.auth_pass = snmp.auth_pass;
          it.priv_pass = snmp.priv_pass;
        } else {
          it.community = snmp.communities[h.snmp.cred_index] || "";
        }
      }
    }
    if (!it.name && h.mdns && (h.mdns.instances || []).length) it.name = h.mdns.instances[0];
    items.push(it);
  });
  if (!items.length) {
    $("#disc-import-status").textContent = t("disc.import.none");
    return;
  }
  try {
    const res = await api("/api/devices/import", { method: "POST", json: items });
    let msg = t("disc.import.done", { c: res.created, u: res.updated });
    if (res.skipped) msg += " · " + t("disc.import.skipped", { s: res.skipped, max: res.device_limit || 500 });
    $("#disc-import-status").textContent = msg;
    toast(msg, res.skipped ? "error" : "ok");
    loadDevices();
  } catch (e) {
    $("#disc-import-status").textContent = e.message;
  }
}

// ---------------------------------------------------------------------------
// Geräte & Überwachung: Baum (gruppiert) + Detailansicht mit Zugangsdaten
// ---------------------------------------------------------------------------
// ---------------------------------------------------------------------------
// Nicht-modale Fenster (zurzeit „Geräte & Überwachung“): verschieben (Titelleiste),
// Größe an allen Rändern/Ecken ändern, minimieren (Leiste unten links), maximieren/
// wiederherstellen (auch Doppelklick auf die Titelleiste), schließen. Position, Größe
// und Zustand bleiben in localStorage (avpilot_win_<name>). Die übrige App bleibt bedienbar.
// ---------------------------------------------------------------------------
const WIN_MIN_W = 360;
const WIN_MIN_H = 260;
const WIN_NARROW = 760; // darunter immer maximiert (Tablet/Telefon)

function makeAppWindow(name, opts) {
  const root = $(opts.root);
  const bar = root.querySelector(".win-titlebar");
  const task = $(opts.task);
  const key = `avpilot_win_${name}`;
  const w = { name, root, state: "closed", geo: null, max: false };
  try {
    const saved = JSON.parse(localStorage.getItem(key) || "null");
    if (saved && saved.geo) { w.geo = saved.geo; w.max = !!saved.max; }
  } catch (_) { /* ignorieren */ }
  const save = () => {
    try { localStorage.setItem(key, JSON.stringify({ geo: w.geo, max: w.max })); } catch (_) { /* voll/privat */ }
  };
  const area = () => {
    // Arbeitsfläche unter der Kopfleiste
    const top = $("#topbar") ? $("#topbar").getBoundingClientRect().bottom : 0;
    return { x: 0, y: Math.round(top), w: window.innerWidth, h: Math.max(200, window.innerHeight - Math.round(top)) };
  };
  // Erste Position: über dem Arbeitsbereich neben der Seitenleiste, damit diese bedienbar bleibt
  const defaultGeo = () => {
    const a = area();
    const m = $("#main") ? $("#main").getBoundingClientRect() : null;
    const box = m && m.width >= 700 ? { x: m.left, w: m.width } : { x: 0, w: a.w };
    const ww = Math.min(1180, box.w - 32);
    const hh = Math.min(780, a.h - 30);
    return { x: Math.round(box.x + (box.w - ww) / 2), y: a.y + Math.max(10, Math.round((a.h - hh) / 2)), w: ww, h: hh };
  };
  // Fenster sichtbar halten: Titelleiste muss erreichbar bleiben
  const clamp = (g) => {
    const a = area();
    const ww = Math.max(WIN_MIN_W, Math.min(g.w, a.w));
    const hh = Math.max(WIN_MIN_H, Math.min(g.h, a.h));
    const x = Math.min(Math.max(g.x, -ww + 120), a.w - 120);
    const y = Math.min(Math.max(g.y, a.y), a.y + a.h - 40);
    return { x: Math.round(x), y: Math.round(y), w: Math.round(ww), h: Math.round(hh) };
  };
  const isMax = () => w.max || window.innerWidth < WIN_NARROW;
  const apply = () => {
    const max = isMax();
    root.classList.toggle("maximized", max);
    if (max) {
      const a = area();
      Object.assign(root.style, { left: "0px", top: `${a.y}px`, width: `${a.w}px`, height: `${a.h}px` });
    } else {
      w.geo = clamp(w.geo || defaultGeo());
      Object.assign(root.style, { left: `${w.geo.x}px`, top: `${w.geo.y}px`, width: `${w.geo.w}px`, height: `${w.geo.h}px` });
    }
    const bMax = root.querySelector("[data-win-max]");
    if (bMax) {
      bMax.innerHTML = icon(max ? "copy" : "square", max ? 15 : 14);
      bMax.title = t(max ? "win.restore" : "win.max");
      bMax.setAttribute("aria-label", bMax.title);
    }
  };
  const syncChrome = () => {
    root.classList.toggle("hidden", w.state !== "open");
    task.classList.toggle("hidden", w.state !== "min");
    $("#win-taskbar").classList.toggle("hidden", !document.querySelector(".win-task:not(.hidden)"));
    if (opts.button) $(opts.button).classList.toggle("win-open", w.state !== "closed");
  };
  // Beim Öffnen und bei kleinerem Browserfenster ganz in die sichtbare Fläche holen
  // (Verschieben darf weiterhin teilweise hinausragen, die Fensterknöpfe aber nie verlieren).
  const fitIn = () => {
    if (!w.geo) return;
    const a = area();
    const g = clamp(w.geo);
    g.x = Math.max(0, Math.min(g.x, a.w - g.w));
    g.y = Math.max(a.y, Math.min(g.y, a.y + a.h - g.h));
    w.geo = g;
  };
  w.open = () => {
    const was = w.state;
    w.state = "open";
    fitIn();
    apply();
    syncChrome();
    w.front();
    if (opts.onShow) opts.onShow(was);
  };
  w.minimize = () => {
    if (w.state === "closed") return;
    w.state = "min";
    syncChrome();
    if (opts.onHide) opts.onHide();
  };
  w.close = () => {
    w.state = "closed";
    syncChrome();
    if (opts.onHide) opts.onHide();
  };
  w.toggleMax = () => {
    w.max = !w.max;
    save();
    apply();
  };
  w.visible = () => w.state === "open";
  w.front = () => {
    // Fenster über andere nicht-modale Fenster, Modals (z-index 100) bleiben darüber
    document.querySelectorAll(".app-window").forEach((x) => { x.style.zIndex = x === root ? "61" : "60"; });
  };
  root.addEventListener("pointerdown", w.front, true);

  // Verschieben über die Titelleiste
  bar.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || e.target.closest("button") || isMax()) return;
    e.preventDefault();
    const sx = e.clientX, sy = e.clientY;
    const g0 = { ...w.geo };
    root.classList.add("dragging");
    bar.setPointerCapture(e.pointerId);
    const move = (ev) => {
      w.geo = clamp({ ...g0, x: g0.x + ev.clientX - sx, y: g0.y + ev.clientY - sy });
      root.style.left = `${w.geo.x}px`;
      root.style.top = `${w.geo.y}px`;
    };
    const up = () => {
      root.classList.remove("dragging");
      bar.removeEventListener("pointermove", move);
      bar.removeEventListener("pointerup", up);
      bar.removeEventListener("pointercancel", up);
      save();
    };
    bar.addEventListener("pointermove", move);
    bar.addEventListener("pointerup", up);
    bar.addEventListener("pointercancel", up);
  });
  bar.addEventListener("dblclick", (e) => {
    if (e.target.closest("button") || window.innerWidth < WIN_NARROW) return;
    w.toggleMax();
  });
  // Tastatur in der Titelleiste: Pfeile verschieben (Umschalt: Größe), wie bei Desktop-Fenstern
  bar.tabIndex = 0;
  bar.addEventListener("keydown", (e) => {
    const d = { ArrowLeft: [-20, 0], ArrowRight: [20, 0], ArrowUp: [0, -20], ArrowDown: [0, 20] }[e.key];
    if (!d || isMax() || e.target !== bar) return;
    e.preventDefault();
    const g = { ...w.geo };
    if (e.shiftKey) { g.w += d[0]; g.h += d[1]; } else { g.x += d[0]; g.y += d[1]; }
    w.geo = clamp(g);
    apply();
    save();
  });

  // Größe ändern an Rändern und Ecken
  root.querySelectorAll(".win-rs").forEach((h) => {
    h.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || isMax()) return;
      e.preventDefault();
      e.stopPropagation();
      const dir = h.dataset.rs;
      const sx = e.clientX, sy = e.clientY;
      const g0 = { ...w.geo };
      const a = area();
      root.classList.add("resizing");
      h.setPointerCapture(e.pointerId);
      const move = (ev) => {
        const dx = ev.clientX - sx, dy = ev.clientY - sy;
        const g = { ...g0 };
        if (dir.includes("e")) g.w = Math.max(WIN_MIN_W, Math.min(g0.w + dx, a.w - g0.x));
        if (dir.includes("s")) g.h = Math.max(WIN_MIN_H, Math.min(g0.h + dy, a.y + a.h - g0.y));
        if (dir.includes("w")) {
          const nw = Math.max(WIN_MIN_W, g0.w - dx);
          g.x = g0.x + g0.w - nw;
          g.w = nw;
        }
        if (dir.includes("n")) {
          const nh = Math.max(WIN_MIN_H, Math.min(g0.h - dy, g0.y + g0.h - a.y));
          g.y = g0.y + g0.h - nh;
          g.h = nh;
        }
        w.geo = g;
        Object.assign(root.style, { left: `${g.x}px`, top: `${g.y}px`, width: `${g.w}px`, height: `${g.h}px` });
      };
      const up = () => {
        root.classList.remove("resizing");
        h.removeEventListener("pointermove", move);
        h.removeEventListener("pointerup", up);
        h.removeEventListener("pointercancel", up);
        w.geo = clamp(w.geo);
        apply();
        save();
      };
      h.addEventListener("pointermove", move);
      h.addEventListener("pointerup", up);
      h.addEventListener("pointercancel", up);
    });
  });
  root.querySelector("[data-win-min]").onclick = w.minimize;
  root.querySelector("[data-win-max]").onclick = w.toggleMax;
  root.querySelector("[data-win-close]").onclick = async () => {
    if (opts.beforeClose && !(await opts.beforeClose())) return;
    w.close();
  };
  task.onclick = w.open;
  window.addEventListener("resize", () => { if (w.state === "open") { fitIn(); apply(); } });
  return w;
}

// Fenster „Geräte & Überwachung“ mit den Reitern Geräte und Discovery
let DEVWIN = null;
const DEVWIN_TAB_KEY = "avpilot_win_devices_tab";

function devWin() {
  if (!DEVWIN) {
    DEVWIN = makeAppWindow("devices", {
      root: "#win-devices",
      task: "#win-dev-task",
      button: "#btn-devices",
      onShow: (was) => { if (was === "min") devLiveRefresh(); startDevLive(); },
      onHide: stopDevLive,
      beforeClose: devLeaveOk,
    });
  }
  return DEVWIN;
}

function setDevWinTab(tab) {
  if (tab === "disc" && !S.isAdmin) tab = "devices";
  DEV.winTab = tab;
  try { localStorage.setItem(DEVWIN_TAB_KEY, tab); } catch (_) { /* egal */ }
  document.querySelectorAll("#win-devices [data-win-tab]").forEach((b) => {
    const on = b.dataset.winTab === tab;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  $("#dev-pane-devices").classList.toggle("hidden", tab !== "devices");
  $("#dev-pane-disc").classList.toggle("hidden", tab !== "disc");
  if (tab === "disc") prepareDiscovery();
}

// Status der Geräte im offenen Fenster regelmäßig nachladen (nur Baum und Statuszeile,
// damit offene Formulare nicht verloren gehen)
const DEV_LIVE_MS = 15000;
function startDevLive() {
  if (DEV.liveTimer) return;
  DEV.liveTimer = setInterval(() => { if (devWin().visible() && !document.hidden) devLiveRefresh(); }, DEV_LIVE_MS);
}
function stopDevLive() {
  if (DEV.liveTimer) clearInterval(DEV.liveTimer);
  DEV.liveTimer = null;
}
async function devLiveRefresh() {
  if (DEV.liveBusy) return;
  DEV.liveBusy = true;
  try {
    const r = await api("/api/devices");
    DEV.list = r.devices || [];
    if (r.device_limit) DEV.limit = r.device_limit;
    syncSideDevices(DEV.list);
    renderDevLimit();
    renderDevTree();
    const d = DEV.view === "device" && DEV.list.find((x) => x.id === DEV.sel);
    const hs = $("#dev-head-status");
    if (d && hs) fillDevHeadStatus(hs, d);
  } catch (_) {
    /* offline: beim nächsten Mal */
  } finally {
    DEV.liveBusy = false;
  }
}

const DEV = { list: [], settings: {}, info: {}, sel: null, view: "device", tab: "general", collapsed: new Set(), clear: new Set(), winTab: "devices" };

async function openDevicesModal(tab) {
  // Nicht-Admins: nur lesen (Anlegen, Einstellungen, Datenbank-Wartung und Discovery ausgeblendet;
  // das Backend sperrt Schreibzugriffe und entfernt Zugangsdaten zusätzlich)
  DEV.ro = !S.isAdmin;
  for (const id of ["#btn-dev-new", "#btn-dev-db", "#btn-dev-thresholds", "#btn-dev-stds", "#btn-dev-demo", "#dev-tab-disc"]) $(id).classList.toggle("hidden", DEV.ro);
  $("#dev-ro-note").classList.toggle("hidden", !DEV.ro);
  if (DEV.ro && ["db", "settings", "new", "thresholds", "customstd", "demo"].includes(DEV.view)) DEV.view = "device";
  if (DEV.ro && DEV.tab === "snmp") DEV.tab = "general";
  const w = devWin();
  const wasOpen = w.state !== "closed";
  if (!tab) {
    let saved = null;
    try { saved = localStorage.getItem(DEVWIN_TAB_KEY); } catch (_) { /* egal */ }
    tab = wasOpen ? DEV.winTab : saved || "devices";
  }
  setDevWinTab(tab);
  w.open();
  renderLegend();
  await loadDevices();
}

// Discovery ist ein Reiter im Fenster „Geräte & Überwachung“
function openDiscoveryModal() {
  return openDevicesModal("disc");
}

// Fenster aus dem Weg räumen, wenn daraus eine Sitzung geöffnet wird
function minimizeDevicesWindow() {
  if (DEVWIN && DEVWIN.visible()) DEVWIN.minimize();
}

async function loadDevices(keepSel = true) {
  try {
    const r = await api("/api/devices");
    DEV.list = r.devices || [];
    DEV.settings = r.settings || {};
    DEV.info = r;
    if (r.device_limit) DEV.limit = r.device_limit;
    applyCustomStds(r.custom_standards);
    syncSideDevices(DEV.list);
    renderLegend();
    renderDevLimit();
    if (!keepSel || (DEV.sel && !DEV.list.some((d) => d.id === DEV.sel))) DEV.sel = null;
    renderDevTree();
    renderDevDetail();
  } catch (e) {
    toast(e.message, "error");
  }
}

// Legende der AV-Standards (seit v1.90): eingeklappt und nur mit den Standards, die im
// Bestand vorkommen, damit der Gerätebaum (der Zustand der Geräte) den Platz bekommt
const DEV_LEGEND_KEY = "avpilot_dev_legend_open";
function renderLegend() {
  const lg = $("#dev-legend");
  lg.innerHTML = "";
  const used = new Set();
  for (const d of DEV.list || []) for (const k of d.standards || []) used.add(k);
  const shown = AV_STANDARDS.filter((s) => used.has(s.key));
  if (!shown.length) { lg.classList.add("hidden"); return; }
  lg.classList.remove("hidden");
  const det = el("details", "dev-legend-det");
  try { det.open = localStorage.getItem(DEV_LEGEND_KEY) === "1"; } catch (_) { /* egal */ }
  det.appendChild(el("summary", "", t("dev.legend", { n: shown.length })));
  const chips = el("div", "dev-legend-chips");
  for (const s of shown) chips.appendChild(avBadge(s.key));
  det.appendChild(chips);
  det.addEventListener("toggle", () => { try { localStorage.setItem(DEV_LEGEND_KEY, det.open ? "1" : "0"); } catch (_) { /* egal */ } });
  lg.appendChild(det);
}

function devStatus(d) {
  return (d.status && d.status.state) || "unknown";
}

// Status gilt als veraltet, wenn die letzte Prüfung deutlich länger zurückliegt als das
// Abfrageintervall (z. B. Abfrage abgeschaltet, Poller hängt, App war angehalten)
function devStale(d) {
  const s = d.status;
  if (!s || !s.checked_at || s.state === "unknown") return false;
  const iv = d.check_interval ?? d.poll_effective ?? 0;
  const limit = iv ? Math.max(3 * iv, 180) + 30 : 900;
  return Date.now() / 1000 - s.checked_at > limit;
}

// Klasse für den Status-Punkt: grün = erreichbar, rot = nicht erreichbar, grau = nicht geprüft;
// nur Ring = letzte Prüfung veraltet
function devDotCls(d) {
  return `status-dot ${devStatus(d)}${devStale(d) ? " stale" : ""}`;
}

// Offene Alarme eines Geräts (GET /api/devices → alarm): crit/warn = mindestens ein
// unquittierter Alarm, ack = alle offenen Alarme quittiert, "" = kein offener Alarm.
// Steht immer NEBEN dem Status-Punkt: der Punkt zeigt weiter die Erreichbarkeit.
const ALARM_ICON = { crit: "bell-ring", warn: "triangle-alert", ack: "check-check" };
function devAlarm(d) {
  return (d && d.alarm && d.alarm.level) || "";
}
function devAlarmText(d) {
  const lv = devAlarm(d);
  if (!lv) return "";
  const a = d.alarm;
  return t(`alarm.lv.${lv}`) + (a.crit + a.warn > 1 ? ` (${t("alarm.n", { n: a.crit + a.warn })})` : "");
}
function devAlarmMark(d, size = 13) {
  const lv = devAlarm(d);
  if (!lv) return null;
  const m = el("span", `alarm-mark ${lv}`);
  m.setAttribute("role", "img");
  m.setAttribute("aria-label", devAlarmText(d));
  m.title = devAlarmText(d);
  m.innerHTML = icon(ALARM_ICON[lv], size);
  return m;
}

// Text für Tooltip/Statuszeile: Zustand, Art der Prüfung, Zeitpunkt der letzten Prüfung
function devStatusText(d) {
  const s = d.status;
  const st = devStatus(d);
  let txt = t(`dev.status.${st}`);
  if (s && s.checked_at) {
    const how = s.snmp_ok !== null && s.snmp_ok !== undefined ? "SNMP" : s.api_ok !== null && s.api_ok !== undefined ? "API" : s.tcp_ok !== null && s.tcp_ok !== undefined ? "TCP" : s.reach_ok !== null && s.reach_ok !== undefined ? t("dev.status.how.reach") : "";
    txt += ` · ${t("dev.status.checked", { t: fmtTime(s.checked_at) })}${how ? ` (${how})` : ""}`;
    if (devStale(d)) txt += ` · ${t("dev.status.stale")}`;
  } else if (st === "unknown" && !d.demo && d.check_interval === 0) {
    txt += ` · ${t("dev.status.off")}`;
  }
  if (devAlarm(d)) txt += `\n${devAlarmText(d)}`;
  return txt;
}

function fillDevHeadStatus(box, d) {
  box.className = `dev-head-status ${devStatus(d)}`;
  const lv = devAlarm(d);
  box.innerHTML = `<span class="${devDotCls(d)}"></span> ${esc(t(`dev.status.${devStatus(d)}`))}` +
    (lv ? ` <span class="alarm-mark ${lv}">${icon(ALARM_ICON[lv], 13)} ${esc(devAlarmText(d))}</span>` : "");
  box.title = devStatusText(d) + (d.status && d.status.error && devStatus(d) !== "up" ? `\n${srvText(d.status.error)}` : "");
}

function devMatches(d, q) {
  if (!q) return true;
  const hay = [d.name, d.host, d.group, d.vendor, d.model, d.mac, d.sys_descr, d.location, ...(d.standards || []).map((k) => (AV_BY_KEY[k] || {}).label)]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
  return hay.includes(q);
}

// Baumstruktur: { name, path, children: Map, devices: [] }
function buildDevTree(list, groupBy) {
  const root = { name: "", path: "", children: new Map(), devices: [] };
  const add = (path, d) => {
    let node = root;
    let acc = "";
    for (const part of path) {
      acc = acc ? `${acc}/${part}` : part;
      if (!node.children.has(part)) node.children.set(part, { name: part, path: `${groupBy}:${acc}`, children: new Map(), devices: [] });
      node = node.children.get(part);
    }
    node.devices.push(d);
  };
  for (const d of list) {
    if (groupBy === "group") add(d.group ? d.group.split("/") : [t("dev.nogroup")], d);
    else if (groupBy === "standard") {
      const st = d.standards || [];
      if (!st.length) add([t("dev.nostandard")], d);
      st.forEach((k) => add([(AV_BY_KEY[k] || {}).label || k], d));
    } else if (groupBy === "status") add([t(`dev.status.${devStatus(d)}`)], d);
    else add([d.vendor || t("dev.novendor")], d);
  }
  return root;
}

function countDevices(node) {
  let n = node.devices.length;
  for (const c of node.children.values()) n += countDevices(c);
  return n;
}

// Feste Geräte-Obergrenze (Server: devices::MAX_DEVICES, nicht einstellbar): Zähler „x / 500“,
// Hinweis bei erreichter/überschrittener Grenze, „Gerät“-Knopf dann gesperrt.
function renderDevLimit() {
  const box = $("#dev-limit");
  if (!box) return;
  const max = DEV.limit || 500;
  const n = DEV.list.length;
  const full = n >= max;
  box.classList.remove("hidden");
  box.classList.toggle("full", full);
  box.classList.toggle("near", !full && n >= Math.floor(max * 0.9));
  box.title = t("dev.count.title", { max });
  $("#dev-count").textContent = t("dev.count", { n, max });
  $("#dev-limit-msg").textContent = n > max ? t("dev.limit.over", { n, max }) : full ? t("dev.limit.full", { max }) : "";
  const btn = $("#btn-dev-new");
  if (btn) {
    btn.disabled = full;
    btn.title = full ? t("dev.limit.full", { max }) : t("dev.new.title");
  }
}

function renderDevTree() {
  const tree = $("#dev-tree");
  const q = $("#dev-filter").value.trim().toLowerCase();
  drawDevTree(tree, {
    list: DEV.list,
    q,
    groupBy: $("#dev-groupby").value,
    collapsed: DEV.collapsed,
    rerender: renderDevTree,
    rowFor: (d, depth) => devRow(d, depth),
  });
  UX.bulkBar();
}

// Gemeinsamer Geräte-Baum (Fenster „Geräte & Überwachung“ und Seitenleisten-Reiter „Geräte“):
// gruppiert nach opts.groupBy, Gruppen auf-/zuklappbar (opts.collapsed), Zeilen liefert opts.rowFor.
function drawDevTree(tree, opts) {
  tree.innerHTML = "";
  const { q, groupBy, collapsed } = opts;
  // Punkt 31: Störungen zuerst bzw. nur Störungen (Schalter über dem Baum, static/ux.js)
  const first = UX.treeFirst(), only = UX.treeOnly();
  const list = opts.list
    .filter((d) => !UX.gone.has("dev:" + d.id) && devMatches(d, q) && (!only || UX.devRank(d) < 3))
    .sort((a, b) => (first ? UX.devRank(a) - UX.devRank(b) : 0) || a.name.localeCompare(b.name));
  if (!opts.list.length) {
    tree.appendChild(el("div", "muted dev-empty", t("dev.empty")));
    if (S.isAdmin) tree.appendChild(UX.emptyActions([["radar", "ux.empty.discover", () => openDiscoveryModal()], ["plus", "dev.new.title", async () => { await openDevicesModal("devices"); $("#btn-dev-new").click(); }]]));
    return;
  }
  if (!list.length) {
    tree.appendChild(el("div", "muted dev-empty", t(only && !q ? "ux.tree.noproblems" : "dev.nomatch")));
    return;
  }
  const root = buildDevTree(list, groupBy);
  const sortedChildren = (n) => [...n.children.values()].sort((a, b) => (first ? UX.nodeRank(a) - UX.nodeRank(b) : 0) || a.name.localeCompare(b.name));
  const draw = (node, parent, depth) => {
    for (const c of sortedChildren(node)) {
      const head = el("div", "dev-node");
      head.setAttribute("role", "treeitem");
      head.tabIndex = 0;
      head.style.paddingLeft = `${6 + depth * 14}px`;
      const open = !collapsed.has(c.path) || !!q;
      head.setAttribute("aria-expanded", open ? "true" : "false");
      head.title = t(open ? "dev.node.collapse" : "dev.node.expand");
      const std = groupBy === "standard" ? AV_STANDARDS.find((s) => s.label === c.name) : null;
      head.innerHTML = icon(open ? "chevron-down" : "chevron-right", 14) + (std ? `<span class="av-dot ${avCls(std.key)}">${icon(std.icon, 14)}</span>` : icon(open ? "folder-open" : "folder", 15)) + `<span class="dev-node-name">${esc(c.name)}</span>${UX.rollBadge(c)}<span class="dev-count">${countDevices(c)}</span>`;
      const toggle = () => {
        if (collapsed.has(c.path)) collapsed.delete(c.path);
        else collapsed.add(c.path);
        if (opts.onCollapse) opts.onCollapse();
        opts.rerender();
      };
      head.onclick = toggle;
      head.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); toggle(); } };
      parent.appendChild(head);
      if (open) {
        draw(c, parent, depth + 1);
        for (const d of c.devices) parent.appendChild(opts.rowFor(d, depth + 1));
      }
    }
  };
  draw(root, tree, 0);
}

// Gemeinsamer Zeileninhalt: Status-Punkt, AV-Symbol, Name/Adresse, weitere Standards
function devRowContent(row, d) {
  const dot = el("span", devDotCls(d));
  dot.setAttribute("role", "img");
  dot.setAttribute("aria-label", t(`dev.status.${devStatus(d)}`));
  row.appendChild(dot);
  const mark = devAlarmMark(d);
  if (mark) row.appendChild(mark);
  const glyph = el("span", "dev-row-icon");
  const first = primaryStd(d.standards);
  glyph.innerHTML = first ? `<span class="av-dot ${avCls(first)}">${icon(AV_BY_KEY[first].icon, 14)}</span>` : icon("server", 15);
  row.appendChild(glyph);
  const main = el("span", "dev-row-main");
  main.appendChild(el("span", "dev-row-name", d.name));
  main.appendChild(el("span", "dev-row-host muted", d.host));
  row.appendChild(main);
  row.appendChild(avBadges((d.standards || []).filter((k) => k !== first), d.evidence, true, d.variants));
}

function devRow(d, depth) {
  const row = el("div", "dev-row" + (DEV.sel === d.id && DEV.view === "device" ? " active" : ""));
  row.setAttribute("role", "treeitem");
  row.tabIndex = 0;
  row.style.paddingLeft = `${10 + depth * 14}px`;
  row.title = `${d.name} – ${d.host}\n${devStatusText(d)}${d.demo ? `\n${t("demo.badge.title")}` : ""}`;
  devRowContent(row, d);
  if (UX.selMode && S.isAdmin) { UX.rowSelect(row, d); return row; }
  const select = async () => {
    if (DEV.sel === d.id && DEV.view === "device") return;
    if (!(await devLeaveOk())) return;
    DEV.sel = d.id;
    DEV.view = "device";
    DEV.clear = new Set();
    renderDevTree();
    renderDevDetail();
  };
  row.onclick = select;
  row.onkeydown = (e) => { if (e.key === "Enter") select(); };
  return row;
}

function renderDevDetail() {
  const pane = $("#dev-detail");
  pane.innerHTML = "";
  if (DEV.view === "traps") return renderTrapView(pane);
  if (DEV.view === "inventory") return renderInventoryView(pane);
  if (DEV.view === "settings") return renderTrapSettings(pane);
  if (DEV.view === "db") return renderDbView(pane);
  if (DEV.view === "alerts") return renderAlertView(pane);
  if (DEV.view === "thresholds") return renderThresholdView(pane);
  if (DEV.view === "customstd") return renderCustomStdView(pane);
  if (DEV.view === "demo") return renderDemoView(pane);
  if (DEV.view === "statusboard") return renderStatusboardView(pane);
  const d = DEV.view === "new" ? { id: null, name: "", host: "", group: "", standards: [], evidence: [], snmp: { enabled: false, version: "v2c", port: 161, auth: "sha256", privp: "aes", poll_interval: 300, poll_inherit: true, v3_user: "", context: "" }, access: {}, monitor: {}, standards_manual: [], standards_excluded: [] } : DEV.list.find((x) => x.id === DEV.sel);
  if (!d) {
    // Ohne Auswahl: Zustand aller Geräte statt einer leeren Fläche (Punkt 44)
    UX.overview(pane, DEV.list, { where: "window" });
    return;
  }
  // Kopf
  const head = el("div", "dev-head");
  const first = primaryStd(d.standards);
  const big = el("div", "dev-head-icon" + (first ? ` ${avCls(first)}` : ""));
  big.innerHTML = icon(first ? AV_BY_KEY[first].icon : "server", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", d.name || t("dev.new.title")));
  if (d.host) ht.appendChild(el("div", "muted", [d.host, d.vendor, d.model].filter(Boolean).join(" · ")));
  ht.appendChild(avBadges(d.standards, d.evidence, false, d.variants));
  if (d.demo) {
    const db = el("span", "demo-badge", t("demo.badge"));
    db.title = t("demo.badge.title");
    ht.appendChild(db);
  }
  head.appendChild(ht);
  if (d.id) {
    const s = el("div", "dev-head-status");
    s.id = "dev-head-status";
    fillDevHeadStatus(s, d);
    head.appendChild(s);
  }
  pane.appendChild(head);
  if (d.id) pane.appendChild(devQuickActions(d, "window"));
  // Standards-Beschreibung
  if ((d.standards || []).length) {
    const info = el("div", "dev-std-info");
    for (const k of d.standards) {
      const s = AV_BY_KEY[k];
      if (!s) continue;
      const why = (d.evidence || []).filter((e) => e.standard === k).map((e) => srvText(e.source));
      const manual = (d.standards_manual || []).includes(k) && !why.length;
      const p = el("div", "dev-std-line");
      p.innerHTML = `<span class="av-dot ${avCls(k)}">${icon(s.icon, 14)}</span><span><b>${esc(s.label)}</b>${s.custom ? ` <span class="muted small">(${esc(t("cstd.own"))})</span>` : ""} – ${esc(avDesc(k))} <span class="muted">(${esc(manual ? t("dev.std.manual") : why.join(", "))})</span></span>`;
      info.appendChild(p);
    }
    pane.appendChild(info);
  }
  // Tabs
  const tabs = el("div", "help-tabs dev-tabs");
  const TABS = ["general", "snmp", "access", "monitor", "traps", "streams", "manuals"];
  const NEEDS_ID = ["traps", "streams", "manuals"];
  if (!d.id && NEEDS_ID.includes(DEV.tab)) DEV.tab = "general";
  for (const tb of TABS) {
    if (NEEDS_ID.includes(tb) && !d.id) continue;
    if (tb === "snmp" && DEV.ro) continue;
    const b = el("button", "help-tab" + (DEV.tab === tb ? " active" : ""), t(`dev.tab.${tb}`));
    if (tb === "manuals") b.title = t("dev.tab.manuals.title");
    if (tb === "streams") {
      b.title = t("dev.tab.streams.title");
      if (d.stream_count) b.appendChild(el("span", "dev-tab-count", String(d.stream_count)));
    }
    b.onclick = async () => { if (DEV.tab === tb || !(await devLeaveOk(true))) return; DEV.tab = tb; renderDevDetail(); };
    tabs.appendChild(b);
  }
  pane.appendChild(tabs);
  const body = el("div", "dev-tab-body");
  pane.appendChild(body);
  if (DEV.tab === "traps" && d.id) {
    renderTrapList(body, d.id);
  } else if (DEV.tab === "manuals" && d.id) {
    renderManuals(body, d);
  } else if (DEV.tab === "streams" && d.id) {
    renderStreams(body, d);
  } else {
    body.appendChild(devForm(d));
    if (DEV.ro) makeReadOnly(body);
    else if (d.id && DEV.editing !== d.id) devViewMode(body, d);
    else if (d.id) markEditing(pane, d);
  }
}

// ---------------------------------------------------------------------------
// Ansehen und Bearbeiten (seit v1.90): Ein Klick auf ein Gerät zeigt es überall gleich an
// (Baum, Inventar, Alarme) – zuerst nur zum Ansehen. „Bearbeiten“ schaltet die Felder frei;
// Wechsel zu einem anderen Gerät/Reiter oder Schließen fragt bei ungesicherten Änderungen nach.
// ---------------------------------------------------------------------------
function devViewMode(body, d) {
  body.querySelectorAll("input, select, textarea").forEach((n) => {
    if (n.closest(".dev-hist, .dev-metrics, [data-ro-ok]")) return;
    n.disabled = true;
  });
  body.querySelectorAll(".dev-std-opt, .dev-form .btn.small").forEach((n) => { if (!n.dataset.roOk && !n.closest(".dev-hist, .dev-metrics")) n.classList.add("ro-hidden"); });
  body.classList.add("dev-viewing");
  const startEdit = () => { DEV.editing = d.id; DEV.clear = new Set(); renderDevDetail(); };
  // Oben ein Hinweis mit „Bearbeiten“, damit man nicht erst bis zur Knopfleiste scrollen muss
  const top = el("div", "dev-view-note");
  top.appendChild(el("span", "muted small", t("dev.view.note")));
  const bTop = iconButton("btn small primary with-icon", "pencil", t("dev.edit.title"), t("dev.edit"), 14);
  bTop.onclick = startEdit;
  top.appendChild(bTop);
  body.prepend(top);
  const bar = body.querySelector(".dev-actions");
  if (bar) {
    bar.querySelectorAll("button").forEach((b) => { if (!b.dataset.viewOk) b.classList.add("hidden"); });
    const bEdit = iconButton("btn primary with-icon", "pencil", t("dev.edit.title"), t("dev.edit"));
    bEdit.onclick = startEdit;
    bar.prepend(bEdit);
  }
  const pane = $("#dev-detail");
  delete pane.dataset.guard;
  markGuardClean(pane);
}
function markEditing(pane, d) {
  pane.dataset.guard = "";
  markGuardClean(pane);
  const bar = pane.querySelector(".dev-actions");
  if (bar) {
    const bDone = iconButton("btn with-icon", "x", t("dev.edit.end.title"), t("dev.edit.end"));
    bDone.onclick = async () => { if (!(await devLeaveOk(true))) return; DEV.editing = null; renderDevDetail(); };
    bar.appendChild(bDone);
  }
}
/** Darf die Gerätebearbeitung verlassen werden? keepEditing: im Bearbeitungsmodus bleiben (Reiterwechsel). */
async function devLeaveOk(keepEditing = false) {
  const pane = $("#dev-detail");
  if (!DEV.editing || !pane || pane.dataset.guard === undefined) { if (!keepEditing) DEV.editing = null; return true; }
  if (!(await confirmDiscard(pane))) return false;
  if (!keepEditing) DEV.editing = null;
  return true;
}
/** Gleiche Schnellaktionen für ein Gerät, wo immer es gezeigt wird (Seitenleiste, Fenster, Geräteansicht). */
function devQuickActions(d, where) {
  const box = el("div", "dev-quick");
  for (const c of connsForDevice(d).slice(0, 2)) {
    const proto = c.protocol || "ssh";
    const b = iconButton("btn small with-icon", proto === "rdp" ? "monitor" : proto === "vnc" ? "screen-share" : "square-terminal",
      t("side.dev.act.conn", { name: `${c.name} (${proto.toUpperCase()})` }), t("dev.quick.connect", { p: proto.toUpperCase() }), 14);
    b.dataset.roOk = "1";
    b.onclick = () => openConnFor(c);
    box.appendChild(b);
  }
  const web = webUrlOf(d);
  if (web) {
    const b = iconButton("btn small with-icon", "external-link", t("side.dev.act.web") + `\n${web}`, t("dev.quick.web"), 14);
    b.dataset.roOk = "1";
    b.onclick = () => window.open(web, "_blank", "noopener,noreferrer");
    box.appendChild(b);
  }
  if (where !== "view") {
    const b = iconButton("btn small with-icon", "activity", t("side.dev.act.view.tip"), t("dev.quick.view"), 14);
    b.dataset.roOk = "1";
    b.onclick = () => openDeviceView(d);
    box.appendChild(b);
  }
  if (where !== "window") {
    const b = iconButton("btn small with-icon", S.isAdmin ? "pencil" : "list", t("side.dev.act.details"), t(S.isAdmin ? "dev.quick.edit" : "dev.quick.details"), 14);
    b.dataset.roOk = "1";
    b.onclick = () => openDeviceDetails(d);
    box.appendChild(b);
  }
  return box;
}

// ---------------------------------------------------------------------------
// Handbücher & Datenblätter (Reiter in der Geräteansicht, seit v1.58)
// Die App sucht nicht selbst im Internet: Admins tragen Adressen ein (Download im
// Hintergrund, bandbreitenbegrenzt) oder laden Dateien hoch; vorgeschlagen werden nur
// die Support-Seite des Herstellers und eine Websuche im eigenen Browser.
// ---------------------------------------------------------------------------
const MAN = { timer: null };
const MAN_KIND_ICON = { datasheet: "file-text", manual: "book-open", quickstart: "play", install: "wrench", release_notes: "scroll-text", api: "square-code", other: "file" };
const MAN_INLINE = ["pdf", "png", "jpg", "jpeg", "txt", "md", "mib", "my", "csv"];
const MAN_RATES = [64, 128, 256, 512, 1024, 2048, 4096, 10240];

function manQuery(d) {
  return `vendor=${encodeURIComponent(d.vendor || "")}&model=${encodeURIComponent(d.model || "")}`;
}

function manRate(kib) {
  return kib >= 1024 ? `${(kib / 1024).toLocaleString(S.lang || undefined, { maximumFractionDigits: 1 })} MiB/s` : `${kib} KiB/s`;
}

async function manOpen(doc, forceDownload) {
  const dl = forceDownload || !MAN_INLINE.includes(doc.ext);
  // Fenster sofort öffnen (sonst blockiert der Popup-Blocker nach dem await)
  const w = dl ? null : window.open("", "_blank");
  try {
    const url = await wsAuthedUrl(`/api/manuals/${doc.id}/file${dl ? "?download=1" : ""}`);
    if (dl) {
      const a = document.createElement("a");
      a.href = url;
      a.download = "";
      document.body.appendChild(a);
      a.click();
      a.remove();
    } else if (w) {
      w.opener = null;
      w.location.href = url;
    } else {
      window.open(url, "_blank", "noopener");
    }
  } catch (err) {
    if (w) w.close();
    toast(err.message, "error");
  }
}

function manStatusChip(doc) {
  const st = doc.status;
  let txt = t(`man.st.${st}`);
  let cls = "man-st man-st-" + st;
  if (st === "ok") txt = doc.size ? fmtSize(doc.size) : txt;
  if (st === "downloading" && doc.progress) {
    const [done, total] = doc.progress;
    txt = total ? `${t("man.st.downloading")} ${Math.min(100, Math.floor((done * 100) / total))} %` : `${t("man.st.downloading")} ${fmtSize(done)}`;
  }
  if (st === "queued" && doc.error && doc.next_try > Date.now() / 1000) {
    txt = t("man.st.retry", { time: fmtTime(doc.next_try) });
    cls += " man-st-retry";
  }
  const chip = el("span", cls, txt);
  if (doc.error) chip.title = srvText(doc.error);
  else chip.title = t(`man.st.${st}.tip`);
  return chip;
}

function manDocRow(doc, r, d, refresh) {
  const row = el("div", "man-row man-row-" + doc.status);
  const ic = iconEl("span", "man-ic", doc.source === "link" ? "link" : (MAN_KIND_ICON[doc.kind] || "file"), 18);
  row.appendChild(ic);
  const meta = el("div", "man-meta");
  const title = el("div", "man-title", doc.title);
  meta.appendChild(title);
  const parts = [t(`man.kind.${doc.kind}`), doc.model ? t("man.scope.model.short", { model: doc.model }) : t("man.scope.vendor.short", { vendor: doc.vendor })];
  if (doc.filename && doc.source !== "link") parts.push(doc.filename);
  if (doc.source === "upload") parts.push(t("man.src.upload"));
  meta.appendChild(el("div", "man-sub", parts.join(" · ")));
  if (doc.error && (doc.status === "error" || doc.status === "queued")) meta.appendChild(el("div", "man-err", srvText(doc.error)));
  if (doc.status === "missing") meta.appendChild(el("div", "man-err", t(doc.source === "upload" ? "man.missing.upload" : "man.missing.url")));
  row.appendChild(meta);
  row.appendChild(manStatusChip(doc));
  const acts = el("div", "man-acts");
  if (doc.has_file) {
    const bo = iconButton("btn small with-icon", MAN_INLINE.includes(doc.ext) ? "external-link" : "download", t("man.open.tip"), t("man.open"));
    bo.dataset.roOk = "1";
    bo.onclick = () => manOpen(doc, false);
    acts.appendChild(bo);
    if (MAN_INLINE.includes(doc.ext)) {
      const bd = iconButton("btn small icon", "download", t("man.download.tip"));
      bd.dataset.roOk = "1";
      bd.onclick = () => manOpen(doc, true);
      acts.appendChild(bd);
    }
  }
  if (doc.url) {
    const a = el("a", "btn small icon");
    a.href = doc.url;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
    a.innerHTML = icon(doc.source === "link" ? "external-link" : "link", 16);
    a.title = (doc.source === "link" ? t("man.link.open") : t("man.source.tip")) + "\n" + doc.url;
    a.setAttribute("aria-label", a.title);
    acts.appendChild(a);
  }
  if (r.admin) {
    if (doc.source === "url" && (doc.status === "error" || doc.status === "missing" || (doc.status === "queued" && doc.error))) {
      const br = iconButton("btn small icon", "refresh-cw", t("man.retry.tip"));
      br.onclick = async () => {
        try { await api(`/api/manuals/${doc.id}/retry`, { method: "POST" }); refresh(); }
        catch (err) { toast(err.message, "error"); }
      };
      acts.appendChild(br);
    }
    const bx = iconButton("btn small icon danger", "trash-2", t("man.delete.tip"));
    bx.onclick = async () => {
      if (!(await uiConfirm(t("man.delete.confirm", { title: doc.title }), { danger: true }))) return;
      try { await api(`/api/manuals/${doc.id}`, { method: "DELETE" }); toast(t("man.deleted")); refresh(); }
      catch (err) { toast(err.message, "error"); }
    };
    acts.appendChild(bx);
  }
  row.appendChild(acts);
  return row;
}

function manStatusBar(box, st, refresh) {
  box.innerHTML = "";
  if (!st) return;
  const s = st.settings;
  const line = el("div", "man-status-line");
  line.appendChild(iconEl("span", "", "hard-drive", 15));
  line.appendChild(el("span", "", t("man.status.line", { used: fmtSize(st.used_bytes), max: fmtSize(st.max_total_bytes), n: st.count, q: st.queued, rate: manRate(s.rate_kib) })));
  if (s.paused) line.appendChild(el("span", "man-st man-st-paused", t("man.paused")));
  const sp = el("span", "man-spacer");
  line.appendChild(sp);
  const bp = iconButton("btn small with-icon", s.paused ? "play" : "pause", t(s.paused ? "man.resume.tip" : "man.pause.tip"), t(s.paused ? "man.resume" : "man.pause"));
  bp.onclick = async () => {
    try { await api("/api/manuals/settings", { method: "PUT", json: Object.assign({}, s, { paused: !s.paused }) }); refresh(); }
    catch (err) { toast(err.message, "error"); }
  };
  line.appendChild(bp);
  const bad = (st.errors || 0) + (st.missing || 0);
  if (bad) {
    const ba = iconButton("btn small with-icon", "refresh-cw", t("man.retryall.tip"), t("man.retryall", { n: bad }));
    ba.onclick = async () => {
      try { const r = await api("/api/manuals/retry", { method: "POST" }); toast(t("man.retryall.ok", { n: r.queued })); refresh(); }
      catch (err) { toast(err.message, "error"); }
    };
    line.appendChild(ba);
  }
  box.appendChild(line);
  if (st.current) {
    const c = st.current;
    const pct = c.total ? ` – ${Math.min(100, Math.floor((c.done * 100) / c.total))} %` : ` – ${fmtSize(c.done)}`;
    box.appendChild(el("div", "man-current muted", t("man.status.current", { title: c.title }) + pct));
  }
}

function manFindBox(r, d, refresh) {
  const box = el("div", "man-find");
  box.appendChild(el("div", "man-h", t("man.find.title")));
  const links = el("div", "man-find-links");
  if (r.vendor_link) {
    const a = el("a", "btn small with-icon");
    a.href = r.vendor_link.url;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
    a.innerHTML = icon("external-link", 15);
    a.appendChild(el("span", "", t("man.find.vendor", { name: r.vendor_link.name })));
    a.title = t("man.find.vendor.tip") + "\n" + r.vendor_link.url;
    links.appendChild(a);
    const known = r.docs.some((x) => x.url === r.vendor_link.url);
    if (r.admin && !known) {
      const bs = iconButton("btn small with-icon", "link", t("man.find.savelink.tip"), t("man.find.savelink"));
      bs.onclick = async () => {
        try {
          await api("/api/manuals", { method: "POST", json: { vendor: d.vendor, model: "", title: t("man.find.vendor", { name: r.vendor_link.name }), kind: "other", url: r.vendor_link.url, mode: "link" } });
          toast(t("man.add.linkok"));
          refresh();
        } catch (err) { toast(err.message, "error"); }
      };
      links.appendChild(bs);
    }
  }
  if (r.search_url) {
    const a = el("a", "btn small with-icon");
    a.href = r.search_url;
    a.target = "_blank";
    a.rel = "noopener noreferrer";
    a.innerHTML = icon("search", 15);
    a.appendChild(el("span", "", t("man.find.search")));
    a.title = t("man.find.search.tip");
    links.appendChild(a);
  }
  box.appendChild(links);
  box.appendChild(el("div", "form-hint", t(r.vendor_link ? "man.find.hint" : "man.find.hint.novendor")));
  return box;
}

function manAddForm(r, d, refresh) {
  const det = el("details", "man-add");
  det.open = !r.docs.length;
  const sum = el("summary");
  sum.innerHTML = icon("plus", 15);
  sum.appendChild(el("span", "", t("man.add.title")));
  det.appendChild(sum);
  const grid = el("div", "form-grid");
  const fTitle = inp("man-title", "", "text", { placeholder: t("man.add.title.ph"), maxLength: 160 });
  grid.appendChild(field(t("man.add.titlef"), fTitle, t("man.add.title.hint")));
  const fKind = sel("man-kind", (r.kinds || []).map((k) => [k, t(`man.kind.${k}`)]), "datasheet");
  grid.appendChild(field(t("man.add.kind"), fKind));
  const scopeOpts = [["model", t("man.scope.model", { model: d.model || "?" })], ["vendor", t("man.scope.vendor", { vendor: d.vendor })]];
  const fScope = sel("man-scope", scopeOpts, d.model ? "model" : "vendor");
  if (!d.model) fScope.disabled = true;
  grid.appendChild(field(t("man.add.scope"), fScope, t("man.add.scope.hint")));
  const fMode = sel("man-mode", [["download", t("man.add.mode.download")], ["link", t("man.add.mode.link")]], "download");
  grid.appendChild(field(t("man.add.mode"), fMode));
  const fUrl = inp("man-url", "", "url", { placeholder: t("man.add.url.ph"), maxLength: 2048 });
  const lUrl = field(t("man.add.url"), fUrl, t("man.add.url.hint"));
  lUrl.classList.add("full");
  grid.appendChild(lUrl);
  det.appendChild(grid);
  const meta = () => ({ vendor: d.vendor, model: fScope.value === "model" ? (d.model || "") : "", title: fTitle.value.trim(), kind: fKind.value });
  const acts = el("div", "archive-actions man-add-acts");
  const bAdd = iconButton("btn primary with-icon", "plus", t("man.add.btn.tip"), t("man.add.btn"));
  bAdd.onclick = async () => {
    if (!fUrl.value.trim()) { toast(t("man.add.url.missing"), "error"); fUrl.focus(); return; }
    bAdd.disabled = true;
    try {
      await api("/api/manuals", { method: "POST", json: Object.assign(meta(), { url: fUrl.value.trim(), mode: fMode.value }) });
      toast(t(fMode.value === "link" ? "man.add.linkok" : "man.add.ok"));
      fUrl.value = ""; fTitle.value = "";
      refresh();
    } catch (err) { toast(err.message, "error"); } finally { bAdd.disabled = false; }
  };
  acts.appendChild(bAdd);
  acts.appendChild(el("span", "muted man-or", t("man.upload.or")));
  const pick = el("span", "file-pick");
  const fFile = el("input", "file-input");
  fFile.type = "file";
  fFile.id = "man-file";
  fFile.accept = ".pdf,.zip,.txt,.md,.png,.jpg,.jpeg,.doc,.docx,.xls,.xlsx,.csv,.mib,.my,.chm,.epub,.xml,.json";
  const fBtn = el("span", "btn with-icon file-btn");
  fBtn.innerHTML = icon("upload", 15);
  fBtn.appendChild(el("span", "", t("file.choose")));
  fBtn.title = t("file.choose.tip");
  pick.append(fFile, fBtn, el("span", "file-name", t("file.none")));
  pick.onclick = (e) => { if (e.target !== fFile) fFile.click(); };
  acts.appendChild(pick);
  const bUp = iconButton("btn with-icon", "upload", t("man.upload.tip"), t("man.upload.btn"));
  bUp.onclick = async () => {
    const file = fFile.files[0];
    if (!file) { toast(t("man.upload.nofile"), "error"); return; }
    bUp.disabled = true;
    const m = meta();
    const q = `vendor=${encodeURIComponent(m.vendor)}&model=${encodeURIComponent(m.model)}&title=${encodeURIComponent(m.title)}&kind=${encodeURIComponent(m.kind)}&filename=${encodeURIComponent(file.name)}`;
    toast(t("man.uploading", { size: fmtSize(file.size) }));
    try {
      const res = await fetch(`/api/manuals/upload?${q}`, {
        method: "PUT",
        headers: { Authorization: "Bearer " + S.token, "Content-Type": "application/octet-stream" },
        body: file,
      });
      const j = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(srvText(j.error) || `HTTP ${res.status}`);
      toast(t("man.upload.ok"));
      resetFilePick(fFile);
      fTitle.value = "";
      refresh();
    } catch (err) { toast(err.message, "error"); } finally { bUp.disabled = false; }
  };
  acts.appendChild(bUp);
  det.appendChild(acts);
  initFilePicks(det);
  return det;
}

function manSettingsForm(st, refresh) {
  const s = st.settings;
  const det = el("details", "man-set");
  const sum = el("summary");
  sum.innerHTML = icon("sliders-horizontal", 15);
  sum.appendChild(el("span", "", t("man.set.title")));
  det.appendChild(sum);
  const grid = el("div", "form-grid");
  const rates = MAN_RATES.includes(s.rate_kib) ? MAN_RATES : [...MAN_RATES, s.rate_kib].sort((a, b) => a - b);
  const fRate = sel("man-rate", rates.map((k) => [String(k), manRate(k)]), String(s.rate_kib));
  grid.appendChild(field(t("man.set.rate"), fRate, t("man.set.rate.hint")));
  const fFile = inp("man-maxfile", s.max_file_mb, "number", { min: 1, max: 2048 });
  grid.appendChild(field(t("man.set.file"), fFile));
  const fTotal = inp("man-maxtotal", s.max_total_mb, "number", { min: 16, max: 32768 });
  const lTotal = field(t("man.set.total"), fTotal, t("man.set.total.hint", { free: st.free_bytes == null ? "?" : fmtSize(st.free_bytes) }));
  grid.appendChild(lTotal);
  det.appendChild(grid);
  const acts = el("div", "dev-actions");
  const bSave = iconButton("btn primary with-icon", "check", t("man.set.save.tip"), t("man.set.save"));
  bSave.onclick = async () => {
    try {
      await api("/api/manuals/settings", { method: "PUT", json: { paused: s.paused, rate_kib: Number(fRate.value), max_file_mb: Number(fFile.value) || 200, max_total_mb: Number(fTotal.value) || 2048 } });
      toast(t("man.set.saved"));
      refresh();
    } catch (err) { toast(err.message, "error"); }
  };
  acts.appendChild(bSave);
  det.appendChild(acts);
  return det;
}

async function renderManuals(body, d) {
  clearTimeout(MAN.timer);
  const wrap = el("div", "man-pane");
  body.appendChild(wrap);
  if (!(d.vendor || "").trim()) {
    const hint = el("div", "empty-hint man-novendor");
    hint.appendChild(iconEl("span", "", "book-open", 18));
    hint.appendChild(el("span", "", t("man.novendor")));
    wrap.appendChild(hint);
    return;
  }
  const intro = el("div", "man-intro");
  intro.appendChild(el("span", "", t("man.intro")));
  intro.appendChild(el("b", "", [d.vendor, d.model].filter(Boolean).join(" ")));
  wrap.appendChild(intro);
  const statusBox = el("div", "man-status");
  const listBox = el("div", "man-list");
  wrap.append(statusBox, listBox);
  let r;
  const visible = () => wrap.isConnected && DEV.tab === "manuals" && DEV.sel === d.id;
  const load = async () => {
    try { r = await api(`/api/manuals?${manQuery(d)}`); }
    catch (err) { listBox.innerHTML = ""; listBox.appendChild(el("div", "empty-hint", err.message)); return false; }
    return true;
  };
  const paint = () => {
    manStatusBar(statusBox, r.status, refresh);
    listBox.innerHTML = "";
    if (!r.docs.length) listBox.appendChild(el("div", "empty-hint", t(r.admin ? "man.empty" : "man.empty.viewer")));
    for (const doc of r.docs) listBox.appendChild(manDocRow(doc, r, d, refresh));
    clearTimeout(MAN.timer);
    const busy = r.docs.some((x) => x.status === "queued" || x.status === "downloading") || (r.status && r.status.current);
    if (busy) MAN.timer = setTimeout(async () => { if (visible() && await load() && visible()) paint(); }, 3000);
  };
  async function refresh() { if (await load() && visible()) paint(); }
  if (!(await load()) || !wrap.isConnected) return;
  paint();
  wrap.appendChild(manFindBox(r, d, refresh));
  if (r.admin && !DEV.ro) {
    wrap.appendChild(manAddForm(r, d, refresh));
    if (r.status) wrap.appendChild(manSettingsForm(r.status, refresh));
  }
}

// ---------------------------------------------------------------------------
// Streams ansehen (Reiter in der Geräteansicht, seit v1.84)
// Der Browser startet keinen Player selbst: „Mit VLC abspielen“ öffnet die Adresse
// avpilot-play:<Daten> (vom Server gebaut, streams::play_link), die der Player-Helfer
// auf dem Rechner des Benutzers übernimmt und an VLC weitergibt. Ohne Helfer bietet
// die App den passenden Helfer für das erkannte System als ZIP mit Installer an
// (GET /api/player-helper/<os>); als Ausweg geht immer „Als Datei öffnen“ (.sdp/.m3u).
// ---------------------------------------------------------------------------
const STREAM_OSES = ["windows", "macos", "linux"];
const STREAM_SRC_ICON = { manual: "pencil", sap: "radio-tower", nmos: "av-nmos", onvif: "av-onvif", ndi: "av-ndi" };
const PLAYER_OK_KEY = "avpilot_player_ok";

/** Betriebssystem des Browsers für den passenden Player-Helfer (null = Telefon/Tablet/unbekannt) */
function playerOs() {
  const ua = navigator.userAgent || "";
  const p = ((navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "").toLowerCase();
  if (/android|iphone|ipad|ipod/i.test(ua) || (p === "macintel" && navigator.maxTouchPoints > 1)) return null;
  if (p.startsWith("win") || /windows/i.test(ua)) return "windows";
  if (p.startsWith("mac") || /mac os x/i.test(ua)) return "macos";
  if (p.includes("linux") || p.includes("x11") || /linux|x11|cros/i.test(ua)) return "linux";
  return null;
}

function playerHelperDownload(os) {
  download(`/api/player-helper/${os}`, `AV-Pilot-Player-${os}.zip`);
}

/** Abspielen über den Player-Helfer. Verlässt der Browser kurz die Seite (Dialog
 *  „Anwendung öffnen?“ bzw. VLC startet), gilt der Helfer als eingerichtet; sonst
 *  erscheint das Angebot zum Herunterladen. */
function playStream(s, onMissing) {
  if (!s.play) return;
  let left = false;
  const onBlur = () => { left = true; };
  window.addEventListener("blur", onBlur, { once: true });
  document.addEventListener("visibilitychange", onBlur, { once: true });
  if (/firefox/i.test(navigator.userAgent)) {
    // Firefox zeigt bei unbekanntem Schema sonst eine Fehlerseite statt der App
    const f = document.createElement("iframe");
    f.style.display = "none";
    f.src = s.play;
    document.body.appendChild(f);
    setTimeout(() => f.remove(), 5000);
  } else {
    const a = document.createElement("a");
    a.href = s.play;
    a.rel = "noopener";
    document.body.appendChild(a);
    a.click();
    a.remove();
  }
  setTimeout(() => {
    window.removeEventListener("blur", onBlur);
    document.removeEventListener("visibilitychange", onBlur);
    if (left) {
      try { localStorage.setItem(PLAYER_OK_KEY, "1"); } catch (_) { /* privat */ }
    } else if (onMissing) {
      onMissing();
    }
  }, 2500);
}

/** Kasten „Player-Helfer“: passendes System zuerst, die anderen als Links */
function streamHelperBox(open) {
  const os = playerOs();
  const box = el("details", "stream-helper");
  box.open = !!open;
  const sum = el("summary");
  sum.innerHTML = icon("download", 15);
  let ok = false;
  try { ok = localStorage.getItem(PLAYER_OK_KEY) === "1"; } catch (_) { /* privat */ }
  sum.appendChild(el("span", "", t(ok ? "stream.helper.title.ok" : "stream.helper.title")));
  box.appendChild(sum);
  box.appendChild(el("p", "stream-helper-intro", t("stream.helper.intro")));
  const row = el("div", "stream-helper-dl");
  if (os) {
    const b = iconButton("btn primary with-icon", "download", t("stream.helper.dl.tip"), t("stream.helper.dl", { os: t(`stream.os.${os}`) }));
    b.onclick = () => playerHelperDownload(os);
    row.appendChild(b);
  } else {
    row.appendChild(el("span", "muted", t("stream.helper.noos")));
  }
  const others = el("span", "stream-helper-other");
  others.appendChild(el("span", "muted", t(os ? "stream.helper.other" : "stream.helper.all")));
  for (const o of STREAM_OSES.filter((x) => x !== os)) {
    const a = el("a", "", t(`stream.os.${o}`));
    a.href = "#";
    a.onclick = (e) => { e.preventDefault(); playerHelperDownload(o); };
    others.appendChild(a);
  }
  row.appendChild(others);
  box.appendChild(row);
  const steps = el("ol", "stream-helper-steps");
  for (const k of ["unzip", `run.${os || "linux"}`, "vlc", "play"]) steps.appendChild(el("li", "", t(`stream.helper.step.${k}`)));
  box.appendChild(steps);
  box.appendChild(el("p", "form-hint", t("stream.helper.net")));
  return box;
}

function streamRow(s, r, d, refresh, showHelper) {
  const row = el("div", "man-row stream-row");
  row.appendChild(iconEl("span", "man-ic", STREAM_SRC_ICON[s.source] || "tv-minimal-play", 18));
  const meta = el("div", "man-meta");
  meta.appendChild(el("div", "man-title", s.name));
  const sub = [t(`stream.src.${s.source}`)];
  if (s.playable && s.playable.format) sub.push(s.playable.format);
  if (s.url) sub.push(s.url);
  meta.appendChild(el("div", "man-sub", sub.join(" · ")));
  const pl = s.playable || { vlc: "no" };
  if (pl.why) meta.appendChild(el("div", "stream-why", t(`stream.why.${pl.why}`)));
  row.appendChild(meta);
  const chip = el("span", `man-st stream-vlc stream-vlc-${pl.vlc}`, t(`stream.vlc.${pl.vlc}`));
  chip.title = t(`stream.vlc.${pl.vlc}.tip`);
  row.appendChild(chip);
  const acts = el("div", "man-acts");
  if (s.play) {
    const bPlay = iconButton("btn small primary with-icon", "play", t("stream.play.tip"), t("stream.play"), 14);
    bPlay.dataset.roOk = "1";
    bPlay.onclick = () => playStream(s, showHelper);
    acts.appendChild(bPlay);
  }
  if (s.url || s.sdp) {
    const bFile = iconButton("btn small", "file-down", t(s.sdp ? "stream.file.sdp" : "stream.file.m3u"));
    bFile.dataset.roOk = "1";
    bFile.onclick = () => download(`/api/devices/${encodeURIComponent(d.id)}/streams/${encodeURIComponent(s.id)}/file`, "");
    acts.appendChild(bFile);
  }
  if (s.url) {
    const bCopy = iconButton("btn small", "copy", t("stream.copy"));
    bCopy.dataset.roOk = "1";
    bCopy.onclick = async () => {
      try { await navigator.clipboard.writeText(s.url); toast(t("stream.copied")); } catch (_) { uiCopy(t("stream.copy"), s.url); }
    };
    acts.appendChild(bCopy);
  }
  if (s.sdp) {
    const bSdp = iconButton("btn small", "file-text", t("stream.sdp.show"));
    bSdp.dataset.roOk = "1";
    bSdp.onclick = () => {
      const open = row.nextElementSibling && row.nextElementSibling.classList.contains("stream-sdp");
      if (open) { row.nextElementSibling.remove(); return; }
      const pre = el("pre", "stream-sdp", s.sdp);
      row.after(pre);
    };
    acts.appendChild(bSdp);
  }
  if (r.admin && !DEV.ro) {
    const bDel = iconButton("btn small danger", "trash-2", t("stream.delete"));
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("stream.delete.confirm", { name: s.name }), { danger: true }))) return;
      try { await api(`/api/devices/${encodeURIComponent(d.id)}/streams/${encodeURIComponent(s.id)}`, { method: "DELETE" }); toast(t("stream.deleted")); refresh(); }
      catch (err) { toast(err.message, "error"); }
    };
    acts.appendChild(bDel);
  }
  row.appendChild(acts);
  return row;
}

function streamAddForm(r, d, refresh) {
  const det = el("details", "man-add");
  det.open = !r.streams.length;
  const sum = el("summary");
  sum.innerHTML = icon("plus", 15);
  sum.appendChild(el("span", "", t("stream.add.title")));
  det.appendChild(sum);
  const grid = el("div", "form-grid");
  const fName = inp("stream-name", "", "text", { placeholder: t("stream.add.name.ph"), maxLength: 120 });
  grid.appendChild(field(t("stream.add.name"), fName));
  const fKind = sel("stream-kind", [["url", t("stream.add.kind.url")], ["sdp", t("stream.add.kind.sdp")]], "url");
  grid.appendChild(field(t("stream.add.kind"), fKind));
  const fUrl = inp("stream-url", "", "text", { placeholder: "rtsp://192.168.1.20:554/stream1", maxLength: 1024, spellcheck: false });
  const lUrl = field(t("stream.add.url"), fUrl, t("stream.add.url.hint", { schemes: (r.schemes || []).join(", ") }));
  lUrl.classList.add("full");
  grid.appendChild(lUrl);
  const fSdp = el("textarea", "stream-sdp-input");
  fSdp.id = "stream-sdp";
  fSdp.rows = 7;
  fSdp.spellcheck = false;
  fSdp.placeholder = "v=0\no=- 1 1 IN IP4 192.168.1.30\ns=Stage\nc=IN IP4 239.69.1.1/32\nt=0 0\nm=audio 5004 RTP/AVP 96\na=rtpmap:96 L24/48000/2";
  const lSdp = field(t("stream.add.sdp"), fSdp, t("stream.add.sdp.hint"));
  lSdp.classList.add("full");
  grid.appendChild(lSdp);
  const sync = () => { lUrl.style.display = fKind.value === "url" ? "" : "none"; lSdp.style.display = fKind.value === "sdp" ? "" : "none"; };
  fKind.onchange = sync;
  sync();
  det.appendChild(grid);
  const acts = el("div", "archive-actions");
  const bAdd = iconButton("btn primary with-icon", "plus", t("stream.add.btn"), t("stream.add.btn"));
  bAdd.onclick = async () => {
    const body = { name: fName.value.trim(), url: fKind.value === "url" ? fUrl.value.trim() : "", sdp: fKind.value === "sdp" ? fSdp.value : "" };
    if (!body.url && !body.sdp.trim()) { toast(t("stream.add.missing"), "error"); return; }
    bAdd.disabled = true;
    try {
      await api(`/api/devices/${encodeURIComponent(d.id)}/streams`, { method: "POST", json: body });
      toast(t("stream.add.ok"));
      fName.value = ""; fUrl.value = ""; fSdp.value = "";
      refresh();
    } catch (err) { toast(err.message, "error"); } finally { bAdd.disabled = false; }
  };
  acts.appendChild(bAdd);
  det.appendChild(acts);
  return det;
}

async function renderStreams(container, d) {
  const wrap = el("div", "man-pane stream-pane");
  container.appendChild(wrap);
  wrap.appendChild(el("div", "man-intro", t("stream.intro")));
  const helperSlot = el("div");
  const tools = el("div", "stream-tools");
  const listBox = el("div", "man-list");
  wrap.append(helperSlot, tools, listBox);
  let r;
  const showHelper = () => {
    helperSlot.innerHTML = "";
    const box = streamHelperBox(true);
    box.classList.add("stream-helper-missing");
    box.insertBefore(el("p", "stream-helper-warn", t("stream.helper.missing")), box.children[1]);
    helperSlot.appendChild(box);
    box.scrollIntoView({ behavior: "smooth", block: "nearest" });
  };
  const paint = () => {
    listBox.innerHTML = "";
    if (!r.streams.length) listBox.appendChild(el("div", "empty-hint", t(r.admin && !DEV.ro ? "stream.empty" : "stream.empty.viewer")));
    for (const s of r.streams) listBox.appendChild(streamRow(s, r, d, refresh, showHelper));
  };
  async function refresh() {
    try { r = await api(`/api/devices/${encodeURIComponent(d.id)}/streams`); }
    catch (err) { listBox.innerHTML = ""; listBox.appendChild(el("div", "empty-hint", err.message)); return; }
    if (wrap.isConnected) paint();
  }
  await refresh();
  if (!r || !wrap.isConnected) return;
  let ok = false;
  try { ok = localStorage.getItem(PLAYER_OK_KEY) === "1"; } catch (_) { /* privat */ }
  helperSlot.appendChild(streamHelperBox(!ok && r.streams.some((s) => s.play)));
  if (r.admin && !DEV.ro) {
    if (r.can_scan) {
      const bScan = iconButton("btn with-icon", "search", t("stream.scan.tip"), t("stream.scan"));
      bScan.onclick = async () => {
        bScan.disabled = true;
        const old = bScan.lastChild.textContent;
        bScan.lastChild.textContent = t("stream.scan.busy");
        try {
          const x = await api(`/api/devices/${encodeURIComponent(d.id)}/streams/scan`, { method: "POST" });
          const f = x.found || {};
          toast(t("stream.scan.done", { nmos: f.nmos || 0, onvif: f.onvif || 0, ndi: f.ndi || 0 }));
          r.streams = x.streams;
          paint();
        } catch (err) { toast(err.message, "error"); } finally { bScan.disabled = false; bScan.lastChild.textContent = old; }
      };
      tools.appendChild(bScan);
      tools.appendChild(el("span", "form-hint", t("stream.scan.hint")));
    }
    wrap.appendChild(streamAddForm(r, d, refresh));
  }
}

// Formular nur lesbar: Eingaben sperren, Aktionen entfernen (Ausnahmen: data-ro-ok)
function makeReadOnly(root) {
  root.querySelectorAll(".dev-actions").forEach((n) => n.remove());
  root.querySelectorAll("input, select, textarea").forEach((n) => { n.disabled = true; });
  root.querySelectorAll("button").forEach((n) => {
    if (!n.closest(".dev-hist") && !n.dataset.roOk) n.remove();
  });
}

function field(label, input, hint) {
  const l = el("label");
  l.appendChild(el("span", "", label));
  l.appendChild(input);
  if (hint) l.appendChild(el("span", "form-hint", hint));
  return l;
}

function inp(id, value, type = "text", attrs = {}) {
  const i = el("input");
  i.id = id;
  i.type = type;
  i.value = value == null ? "" : value;
  i.autocomplete = type === "password" ? "new-password" : "off";
  Object.assign(i, attrs);
  return i;
}

function sel(id, options, value) {
  const s = el("select");
  s.id = id;
  for (const [v, txt] of options) {
    const o = el("option", "", txt);
    o.value = v;
    if (v === value) o.selected = true;
    s.appendChild(o);
  }
  return s;
}

// Geheimnisfeld: write-only; zeigt nur „gespeichert“, × markiert zum Löschen
function secretField(id, label, has, hint) {
  const wrap = el("div", "secret-wrap");
  const i = inp(id, "", "password", { placeholder: has && !DEV.clear.has(id) ? t("dev.secret.saved") : "" });
  wrap.appendChild(i);
  if (has) {
    const x = iconButton("btn small icon", DEV.clear.has(id) ? "refresh-cw" : "trash-2", DEV.clear.has(id) ? t("dev.secret.keep") : t("dev.secret.clear"));
    x.type = "button";
    x.onclick = () => {
      if (DEV.clear.has(id)) DEV.clear.delete(id);
      else DEV.clear.add(id);
      i.placeholder = DEV.clear.has(id) ? t("dev.secret.willclear") : t("dev.secret.saved");
      x.innerHTML = icon(DEV.clear.has(id) ? "refresh-cw" : "trash-2", 16);
      x.title = DEV.clear.has(id) ? t("dev.secret.keep") : t("dev.secret.clear");
    };
    wrap.appendChild(x);
  }
  return field(label, wrap, hint);
}

function devForm(d) {
  const f = el("div", "dev-form");
  const tab = DEV.tab;
  const grid = el("div", "form-grid");
  f.appendChild(grid);
  const sn = d.snmp || {};
  const ac = d.access || {};
  const mo = d.monitor || {};
  // Alle Felder werden erzeugt (Werte bleiben beim Tab-Wechsel nicht erhalten → Speichern pro Tab)
  if (tab === "general") {
    grid.appendChild(field(t("dev.f.name"), inp("dv-name", d.name)));
    grid.appendChild(field(t("dev.f.host"), inp("dv-host", d.host, "text", { placeholder: "192.168.1.20" })));
    grid.appendChild(field(t("dev.f.group"), inp("dv-group", d.group, "text", { placeholder: t("dev.f.group.ph") }), t("dev.f.group.hint")));
    grid.appendChild(field(t("dev.f.location"), inp("dv-location", d.location)));
    grid.appendChild(field(t("dev.f.vendor"), inp("dv-vendor", d.vendor)));
    grid.appendChild(field(t("dev.f.model"), inp("dv-model", d.model)));
    grid.appendChild(field(t("dev.f.mac"), inp("dv-mac", d.mac, "text", { placeholder: "00:1d:c1:…" })));
    const ifSel = sel("dv-iface", [["", t("conn.bind_device.auto")]], d.interface || "");
    api("/api/netifs").then((ifs) => {
      const kinds = new Map((ifs || []).map((i) => [i.name, i.kind]));
      const names = [...new Set((ifs || []).map((i) => i.name).filter((n) => n !== "lo"))];
      for (const n of names) {
        const o = el("option", "", ifLabel(n, kinds.get(n)));
        o.value = n;
        if (n === d.interface) o.selected = true;
        ifSel.appendChild(o);
      }
    }).catch(() => {});
    grid.appendChild(field(t("disc.iface"), ifSel));
    // Standards manuell zuordnen/ausschließen
    const stdBox = el("div", "dev-std-pick full");
    stdBox.appendChild(el("span", "", t("dev.f.standards")));
    const auto = new Set((d.evidence || []).map((e) => e.standard));
    const cur = new Set(d.standards || []);
    const grid2 = el("div", "dev-std-grid");
    for (const s of AV_STANDARDS) {
      const l = el("label", "radio dev-std-opt");
      const c = el("input");
      c.type = "checkbox";
      c.dataset.std = s.key;
      c.dataset.auto = auto.has(s.key) ? "1" : "";
      c.checked = cur.has(s.key);
      l.appendChild(c);
      l.appendChild(avBadge(s.key));
      if (auto.has(s.key)) l.appendChild(el("span", "muted small", t("dev.std.auto")));
      grid2.appendChild(l);
    }
    stdBox.appendChild(grid2);
    stdBox.appendChild(el("span", "form-hint", t("dev.f.standards.hint")));
    f.appendChild(stdBox);
    const notes = el("textarea");
    notes.id = "dv-notes";
    notes.rows = 3;
    notes.value = d.notes || "";
    const nl = field(t("dev.f.notes"), notes);
    nl.classList.add("full");
    f.appendChild(nl);
    if (d.sys_descr || (d.services || []).length || (d.mdns_names || []).length || (d.lighting || []).length || d.platform || (d.variants || []).length) {
      const dl = el("dl", "about-list dev-facts");
      const add = (k, v) => { if (v) { dl.appendChild(el("dt", "", k)); dl.appendChild(el("dd", "", v)); } };
      add("sysName", d.sys_name);
      add("sysDescr", d.sys_descr);
      add("sysObjectID", d.sys_object_id);
      add(t("disc.col.services"), (d.services || []).map((s) => s.port + (s.banner ? ` (${s.banner.slice(0, 40)})` : "")).join(", "));
      add("mDNS", (d.mdns_names || []).join(", "));
      add("SAP", (d.sap_sessions || []).join(", "));
      add(t("dev.f.lighting"), (d.lighting || []).join(" | "));
      add(t("dev.f.platform"), platformText(d.platform));
      add(t("dev.f.variants"), (d.variants || []).map((v) => `${(AV_BY_KEY[v.standard] || {}).label || v.standard}: ${v.label}`).join(" | "));
      add(t("dev.f.lastseen"), d.last_seen ? new Date(d.last_seen * 1000).toLocaleString(uiLocale()) : "");
      f.appendChild(dl);
    }
  } else if (tab === "snmp") {
    const en = el("label", "radio full");
    const c = el("input");
    c.type = "checkbox";
    c.id = "dv-snmp-en";
    c.checked = !!sn.enabled;
    en.appendChild(c);
    en.appendChild(el("span", "", " " + t("dev.snmp.enabled")));
    f.insertBefore(en, grid);
    grid.appendChild(field(t("snmp.version"), sel("dv-snmp-ver", [["v1", "v1"], ["v2c", "v2c"], ["v3", "v3"]], sn.version || "v2c")));
    grid.appendChild(field(t("dev.snmp.port"), inp("dv-snmp-port", sn.port || 161, "number", { min: 1, max: 65535 })));
    grid.appendChild(secretField("dv-community", t("dev.snmp.community"), d.has_community, t("dev.secret.hint")));
    grid.appendChild(field(t("snmp.v3user"), inp("dv-snmp-user", sn.v3_user)));
    grid.appendChild(field(t("snmp.auth"), sel("dv-snmp-auth", [["none", "noAuth"], ["md5", "MD5"], ["sha1", "SHA-1"], ["sha224", "SHA-224"], ["sha256", "SHA-256"], ["sha384", "SHA-384"], ["sha512", "SHA-512"]], sn.auth || "sha256")));
    grid.appendChild(secretField("dv-authpass", t("snmp.authpass"), d.has_auth_pass));
    grid.appendChild(field(t("snmp.priv"), sel("dv-snmp-priv", [["none", "noPriv"], ["des", "DES"], ["aes", "AES-128"]], sn.privp || "aes"), t("dev.snmp.priv.hint")));
    grid.appendChild(secretField("dv-privpass", t("snmp.privpass"), d.has_priv_pass));
    grid.appendChild(field(t("dev.snmp.context"), inp("dv-snmp-ctx", sn.context)));
    grid.appendChild(field(t("dev.snmp.interval"), intervalSelect("dv-snmp-iv", sn, d.group), t("dev.iv.hint")));
    const upd = () => {
      const v3 = $("#dv-snmp-ver").value === "v3";
      ["dv-snmp-user", "dv-snmp-auth", "dv-authpass", "dv-snmp-priv", "dv-privpass", "dv-snmp-ctx"].forEach((id) => $("#" + id).closest("label").classList.toggle("hidden", !v3));
      $("#dv-community").closest("label").classList.toggle("hidden", v3);
    };
    setTimeout(() => { $("#dv-snmp-ver").onchange = upd; upd(); }, 0);
  } else if (tab === "access") {
    grid.appendChild(field(t("dev.acc.protocol"), sel("dv-acc-proto", [["", "–"], ["ssh", "SSH"], ["telnet", "Telnet"], ["rdp", "RDP"], ["vnc", "VNC"], ["http", "HTTP"], ["https", "HTTPS"]], ac.protocol || "")));
    grid.appendChild(field(t("dev.acc.port"), inp("dv-acc-port", ac.port || "", "number", { min: 1, max: 65535 })));
    grid.appendChild(field(t("dev.acc.user"), inp("dv-acc-user", ac.username)));
    grid.appendChild(secretField("dv-loginpass", t("dev.acc.password"), d.has_login_password, t("dev.secret.hint")));
    const wl = field(t("dev.acc.web"), inp("dv-acc-web", ac.web_url, "url", { placeholder: "https://192.168.1.20/" }));
    wl.classList.add("full");
    f.appendChild(wl);
    if (d.id) {
      const bar = el("div", "archive-actions");
      const bConn = iconButton("btn with-icon", "plus", t("dev.acc.conn.title"), t("dev.acc.conn"));
      bConn.dataset.roOk = "1";
      bConn.onclick = () => {
        const proto = ["ssh", "telnet", "rdp", "vnc"].includes(ac.protocol) ? ac.protocol : "ssh";
        minimizeDevicesWindow();
        openConnModal({ name: d.name, protocol: proto, host: d.host, port: ac.port || { ssh: 22, telnet: 23, rdp: 3389, vnc: 5900 }[proto], username: ac.username || "", bind_device: d.interface || null });
      };
      bar.appendChild(bConn);
      if (ac.web_url && /^https?:\/\//.test(ac.web_url)) {
        const a = el("a", "btn with-icon");
        a.href = ac.web_url;
        a.target = "_blank";
        a.rel = "noopener noreferrer";
        a.innerHTML = icon("external-link", 16) + `<span>${esc(t("dev.acc.openweb"))}</span>`;
        bar.appendChild(a);
      }
      f.appendChild(bar);
      f.appendChild(el("p", "form-hint", t("dev.acc.conn.hint")));
    }
  } else if (tab === "monitor") {
    grid.appendChild(field(t("dev.mon.tcp"), inp("dv-mon-tcp", mo.tcp_port || "", "number", { min: 1, max: 65535, placeholder: "80" }), t("dev.mon.tcp.hint")));
    grid.appendChild(field(t("dev.snmp.interval"), intervalSelect("dv-mon-iv", sn, d.group), t("dev.iv.hint")));
    const kindOpts = [["", t("dev.kind.auto", { k: t("kind." + (d.kind_auto || "other")) })], ...ALERT_KINDS.map((k) => [k, t("kind." + k)])];
    grid.appendChild(field(t("dev.kind"), sel("dv-kind", kindOpts, d.kind || ""), t("dev.kind.hint")));
    const muted = mo.mute_until && mo.mute_until * 1000 > Date.now();
    const muteOpts = [["keep", muted ? t("dev.mute.until", { t: fmtTime(mo.mute_until) }) : t("dev.mute.off")], ["0", t("dev.mute.off")], ["3600", "1 h"], ["14400", "4 h"], ["86400", "24 h"], ["604800", t("dev.mute.week")]];
    if (!muted) muteOpts.splice(1, 1);
    grid.appendChild(field(t("dev.mute"), sel("dv-mute", muteOpts, "keep"), t("dev.mute.hint")));
    // Hersteller-API (nur bei erkannter Plattform mit abfragbarer Schnittstelle)
    if ((d.standards || []).some((k) => PLATFORM_KEYS.includes(k) && k !== "matrox")) {
      const vl = el("label", "radio full");
      vl.title = t("dev.mon.vendor.hint");
      const vc = el("input");
      vc.type = "checkbox";
      vc.id = "dv-mon-vendor";
      vc.checked = mo.vendor_api !== false;
      vl.appendChild(vc);
      vl.appendChild(el("span", "", " " + t("dev.mon.vendor")));
      grid.appendChild(vl);
    }
    const st = d.status;
    const dl = el("dl", "about-list dev-facts");
    const add = (k, v) => { dl.appendChild(el("dt", "", k)); dl.appendChild(el("dd", "", v == null || v === "" ? "–" : String(v))); };
    add(t("dev.mon.state"), st ? t(`dev.status.${st.state}`) : t("dev.status.unknown"));
    add(t("dev.mon.checked"), st && st.checked_at ? new Date(st.checked_at * 1000).toLocaleString(uiLocale()) : "");
    add("sysUpTime", st && st.uptime ? uptimeFmt(st.uptime) : null);
    add(t("dev.mon.ifs"), st && st.ifs_up != null ? t("dev.mon.ifs.val", { u: st.ifs_up, d: st.ifs_down }) : "");
    add("SNMP", st && st.snmp_ok != null ? (st.snmp_ok ? "OK" : t("dev.mon.fail")) : "");
    add("TCP", st && st.tcp_ok != null ? (st.tcp_ok ? "OK" : t("dev.mon.fail")) : "");
    if (st && st.api_ok != null) add(t("dev.mon.api"), st.api_ok ? "OK" : t("dev.mon.fail"));
    if (st && st.error) add(t("dev.mon.error"), srvText(st.error));
    f.appendChild(dl);
    if (d.id) f.appendChild(devMetricsBlock(d));
    if (d.id) f.appendChild(devHistoryBlock(d.id));
  }
  // Aktionen
  const bar = el("div", "archive-actions dev-actions");
  const bSave = iconButton("btn primary with-icon", "check", t("dev.save.title"), t("common.save"));
  bSave.onclick = () => saveDevice(d);
  bar.appendChild(bSave);
  if (d.id) {
    const bPoll = iconButton("btn with-icon", "activity", t("dev.poll.title"), t("dev.poll"));
    bPoll.dataset.viewOk = "1";
    bPoll.onclick = async () => {
      bPoll.disabled = true;
      try {
        const nd = await api(`/api/devices/${encodeURIComponent(d.id)}/poll`, { method: "POST" });
        const i = DEV.list.findIndex((x) => x.id === d.id);
        if (i >= 0) DEV.list[i] = nd;
        const st = nd.status || {};
        toast(st.state === "up" ? t("dev.poll.ok") : (st.error || t("dev.status." + (st.state || "unknown"))), st.state === "up" ? "ok" : "error");
        renderDevTree();
        renderDevDetail();
      } catch (e) {
        toast(e.message, "error");
      } finally {
        bPoll.disabled = false;
      }
    };
    bar.appendChild(bPoll);
    const bDel = iconButton("btn danger with-icon", "trash-2", t("dev.delete.title"), t("common.delete"));
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("dev.delete.confirm", { n: d.name }), { danger: true }))) return;
      DEV.sel = null;
      DEV.view = "device";
      renderDevDetail();
      UX.deferDelete(d.name, ["dev:" + d.id], () => api(`/api/devices/${encodeURIComponent(d.id)}`, { method: "DELETE", keepalive: true }), () => loadDevices(false));
    };
    bar.appendChild(bDel);
  }
  f.appendChild(bar);
  UX.devFormEnhance(f, d, tab);
  return f;
}

function numOrNull(v) {
  const n = parseInt(v, 10);
  return n > 0 && n < 65536 ? n : null;
}

// Nur die Felder des aktiven Tabs senden (andere bleiben serverseitig unverändert)
async function saveDevice(d) {
  const body = {};
  const secret = (id, key) => {
    const e = $("#" + id);
    if (!e) return;
    if (DEV.clear.has(id)) body[key] = "";
    else if (e.value) body[key] = e.value;
  };
  const tab = DEV.tab;
  if (tab === "general") {
    Object.assign(body, {
      name: $("#dv-name").value,
      host: $("#dv-host").value,
      group: $("#dv-group").value,
      location: $("#dv-location").value,
      vendor: $("#dv-vendor").value,
      model: $("#dv-model").value,
      mac: $("#dv-mac").value,
      interface: $("#dv-iface").value,
      notes: $("#dv-notes").value,
    });
    const manual = [];
    const excluded = [];
    document.querySelectorAll(".dev-std-opt input").forEach((c) => {
      if (c.checked && !c.dataset.auto) manual.push(c.dataset.std);
      if (!c.checked && c.dataset.auto) excluded.push(c.dataset.std);
    });
    body.standards_manual = manual;
    body.standards_excluded = excluded;
  } else if (tab === "snmp") {
    body.snmp = {
      enabled: $("#dv-snmp-en").checked,
      version: $("#dv-snmp-ver").value,
      port: numOrNull($("#dv-snmp-port").value) || 161,
      v3_user: $("#dv-snmp-user").value,
      auth: $("#dv-snmp-auth").value,
      privp: $("#dv-snmp-priv").value,
      context: $("#dv-snmp-ctx").value,
      poll_interval: (d.snmp || {}).poll_interval ?? 300,
      ...readInterval("dv-snmp-iv"),
    };
    secret("dv-community", "community");
    secret("dv-authpass", "auth_pass");
    secret("dv-privpass", "priv_pass");
  } else if (tab === "access") {
    body.access = {
      protocol: $("#dv-acc-proto").value,
      port: numOrNull($("#dv-acc-port").value),
      username: $("#dv-acc-user").value,
      web_url: $("#dv-acc-web").value.trim(),
    };
    secret("dv-loginpass", "login_password");
  } else if (tab === "monitor") {
    const mute = $("#dv-mute").value;
    const mo = d.monitor || {};
    body.monitor = Object.assign({}, mo, {
      tcp_port: numOrNull($("#dv-mon-tcp").value),
      mute_until: mute === "keep" ? mo.mute_until ?? null : mute === "0" ? null : Math.floor(Date.now() / 1000) + parseInt(mute, 10),
    });
    if ($("#dv-mon-vendor")) body.monitor.vendor_api = $("#dv-mon-vendor").checked;
    body.snmp = Object.assign({}, d.snmp || {}, readInterval("dv-mon-iv"));
    body.kind = $("#dv-kind").value;
  }
  if (!d.id && tab === "general" && !UX.devNewValid()) return;
  try {
    let nd;
    if (d.id) {
      nd = await api(`/api/devices/${encodeURIComponent(d.id)}`, { method: "PUT", json: body });
    } else {
      if (tab !== "general") {
        toast(t("dev.new.firstgeneral"), "error");
        return;
      }
      nd = await api("/api/devices", { method: "POST", json: body });
    }
    DEV.sel = nd.id;
    DEV.view = "device";
    DEV.clear = new Set();
    toast(t(d.id ? "dev.saved" : "ux.dev.created"));
    await loadDevices();
  } catch (e) {
    toast(e.message, "error");
  }
}

// --- Traps ---------------------------------------------------------------
async function renderTrapList(container, deviceId) {
  container.innerHTML = "";
  container.appendChild(el("div", "muted", t("common.loading")));
  try {
    const q = deviceId ? `?limit=200&device=${encodeURIComponent(deviceId)}` : "?limit=500";
    const r = await api("/api/snmp/traps" + q);
    container.innerHTML = "";
    if (!deviceId) {
      const info = el("div", "dev-trap-info");
      const ls = (r.listeners || []).map((l) => "udp/" + l).join(", ");
      info.innerHTML = `<div class="trap-listen">${icon("bell", 14)} ${esc(ls ? t("trap.listening", { a: ls }) : t("trap.notlistening"))}</div>` +
        (r.error ? `<div class="err">${esc(srvText(r.error))}</div>` : "") +
        (r.dropped_unverified || r.rejected || r.dropped_rate
          ? `<div class="muted">${esc(t("trap.dropped", { u: r.dropped_unverified, r: r.rejected, l: r.dropped_rate }))}${r.last_dropped_source ? " · " + esc(t("trap.lastsrc", { s: r.last_dropped_source })) : ""}</div>`
          : "");
      container.appendChild(info);
    }
    if (!(r.traps || []).length) {
      container.appendChild(el("div", "muted dev-placeholder", t("trap.empty")));
      return;
    }
    const table = el("table", "sftp-table audit-table trap-table");
    table.innerHTML = `<thead><tr><th>${esc(t("trap.col.time"))}</th><th>${esc(t("trap.col.source"))}</th><th>${esc(t("trap.col.trap"))}</th><th>${esc(t("trap.col.data"))}</th></tr></thead>`;
    const tb = el("tbody");
    for (const tr of r.traps) {
      const row = el("tr");
      const ver = tr.verified ? `<span class="tag ok" title="${esc(t("trap.verified.title"))}">${esc(t("trap.verified"))}</span>` : `<span class="tag warn" title="${esc(t("trap.unverified.title"))}">${esc(t("trap.unverified"))}</span>`;
      row.innerHTML = `<td data-sort="${Number(tr.ts) || 0}">${esc(new Date(tr.ts * 1000).toLocaleString(uiLocale()))}</td>` +
        `<td>${esc(tr.device_name || tr.source)}${tr.device_name ? `<div class="muted small">${esc(tr.source)}</div>` : ""}</td>` +
        `<td><b>${esc(tr.trap_name || tr.trap_oid)}</b><div class="muted small">${esc(tr.version)} ${esc(tr.kind)}${tr.user ? " · " + esc(tr.user) : ""}${tr.uptime ? " · up " + esc(tr.uptime) : ""}</div>${ver}</td>` +
        `<td class="trap-vbs">${(tr.varbinds || []).slice(0, 8).map(([o, v]) => UX.varbindHtml(o, v)).join("") || "–"}</td>`;
      tb.appendChild(row);
    }
    table.appendChild(tb);
    if (r.traps.length > 5) container.appendChild(UX.tableFilter(table, "ux.trap.filter"));
    container.appendChild(table);
  } catch (e) {
    container.innerHTML = "";
    container.appendChild(el("div", "err", e.message));
  }
}

// ---------------------------------------------------------------------------
// Verlauf (Monitoring-Datenbank)
// ---------------------------------------------------------------------------
const HIST_RANGES = [[24, "24 h"], [168, "7 d"], [720, "30 d"], [2160, "90 d"]];

// Fasst Punkte in n gleich breite Zeitfenster zusammen (für den Verfügbarkeitsstreifen).
function histBins(h, n) {
  const span = Math.max(1, h.to - h.from);
  const bins = Array.from({ length: n }, (_, i) => ({ from: h.from + (span * i) / n, to: h.from + (span * (i + 1)) / n, up: 0, down: 0, n: 0, rtt: [] }));
  for (const p of h.points) {
    const i = Math.min(n - 1, Math.max(0, Math.floor(((p.ts - h.from) / span) * n)));
    const b = bins[i];
    b.up += p.up; b.down += p.down; b.n += p.n;
    if (p.rtt_ms != null) b.rtt.push(p.rtt_ms);
  }
  return bins;
}

function devHistoryBlock(id) {
  const box = el("div", "dev-hist");
  const head = el("div", "dev-hist-head");
  head.appendChild(el("div", "dev-hist-title", t("hist.title")));
  const seg = el("div", "seg");
  head.appendChild(seg);
  box.appendChild(head);
  const body = el("div", "dev-hist-body");
  box.appendChild(body);
  const load = async (hours) => {
    DEV.histHours = hours;
    seg.querySelectorAll("button").forEach((b) => b.classList.toggle("active", Number(b.dataset.h) === hours));
    body.innerHTML = "";
    body.appendChild(el("div", "muted small", t("common.loading")));
    try {
      const h = await api(`/api/devices/${encodeURIComponent(id)}/history?hours=${hours}`);
      body.innerHTML = "";
      if (!h.points.length) {
        body.appendChild(el("div", "muted small", t("hist.empty")));
        return;
      }
      // Kennzahlen
      const tiles = el("div", "hist-tiles");
      const tile = (label, value) => {
        const tl = el("div", "hist-tile");
        tl.appendChild(el("div", "hist-tile-val", value));
        tl.appendChild(el("div", "muted small", label));
        tiles.appendChild(tl);
      };
      const rtts = h.points.filter((p) => p.rtt_ms != null);
      const n = h.points.reduce((a, p) => a + p.n, 0);
      const down = h.points.reduce((a, p) => a + p.down, 0);
      tile(t("hist.avail"), fmtPct(h.availability));
      tile(t("hist.polls"), `${n}`);
      tile(t("hist.downs"), `${down}`);
      if (rtts.length) {
        const avg = rtts.reduce((a, p) => a + p.rtt_ms * p.n, 0) / rtts.reduce((a, p) => a + p.n, 0);
        tile(t("hist.rtt"), `${Math.round(avg)} ms`);
      }
      body.appendChild(tiles);
      // Verfügbarkeitsstreifen: je Zeitfenster grün (nur up), rot (nur down), gemischt (beides), leer (keine Werte)
      const bins = histBins(h, hours <= 24 ? 96 : hours <= 168 ? 84 : 90);
      const strip = el("div", "hist-strip");
      strip.setAttribute("role", "img");
      strip.setAttribute("aria-label", t("hist.strip.aria", { a: h.availability == null ? "–" : numFmt(h.availability, 2) }));
      for (const b of bins) {
        const cell = el("span", "hist-cell " + (b.n === 0 ? "none" : b.down === 0 ? "up" : b.up === 0 ? "down" : "mixed"));
        const rtt = b.rtt.length ? ` · ${Math.round(b.rtt.reduce((a, v) => a + v, 0) / b.rtt.length)} ms` : "";
        cell.title = `${fmtTime(Math.round(b.from))} – ${fmtTime(Math.round(b.to))}\n` +
          (b.n ? t("hist.cell", { u: b.up, d: b.down }) + rtt : t("hist.nodata"));
        strip.appendChild(cell);
      }
      body.appendChild(strip);
      const axis = el("div", "hist-axis muted small");
      axis.appendChild(el("span", "", fmtTime(h.from)));
      axis.appendChild(el("span", "", t("hist.res." + h.resolution)));
      axis.appendChild(el("span", "", fmtTime(h.to)));
      body.appendChild(axis);
      const legend = el("div", "hist-legend muted small");
      legend.innerHTML = ["up", "mixed", "down", "none"].map((k) => `<span><i class="hist-cell ${k}"></i>${esc(t("hist.leg." + k))}</span>`).join("");
      body.appendChild(legend);
    } catch (e) {
      body.innerHTML = "";
      body.appendChild(el("div", "err", e.message));
    }
  };
  for (const [hrs, label] of HIST_RANGES) {
    const b = el("button", "btn small", label);
    b.dataset.h = hrs;
    b.title = t("hist.range", { r: label });
    b.onclick = () => load(hrs);
    seg.appendChild(b);
  }
  load(DEV.histHours || 24);
  return box;
}

// ---------------------------------------------------------------------------
// Monitoring-Datenbank: Wartung
// ---------------------------------------------------------------------------
// Systemzustand der Selbstüberwachung (Prüfungen mit Stufe ok/warn/fail)
function renderHealthBox(h) {
  const box = el("div", "health-box health-" + h.status);
  const head = el("div", "health-head");
  head.innerHTML = icon(h.status === "ok" ? "shield-check" : h.status === "warn" ? "triangle-alert" : "circle-x", 18);
  head.appendChild(el("b", "", t("db.health." + h.status)));
  if (h.uptime_s != null) head.appendChild(el("span", "muted small", t("db.health.uptime", { h: Math.floor(h.uptime_s / 3600), v: h.version })));
  box.appendChild(head);
  const ul = el("ul", "health-checks");
  for (const c of h.checks || []) {
    const li = el("li", "lvl-" + c.level);
    li.appendChild(el("span", "health-dot"));
    li.appendChild(el("b", "", t("db.health.c." + c.name)));
    li.appendChild(el("span", "muted", hcText(c)));
    ul.appendChild(li);
  }
  box.appendChild(ul);
  const hint = el("div", "form-hint", "");
  hint.innerHTML = t("db.health.hint.html");
  box.appendChild(hint);
  return box;
}

// ---------------------------------------------------------------------------
// Eigene AV-Standards (Admins): Name, Beschreibung, Icon/Farbe und Erkennungsmerkmale
// ---------------------------------------------------------------------------
const splitList = (v) => String(v || "").split(/[,;\n]+/).map((x) => x.trim()).filter(Boolean);

// ---------------------------------------------------------------------------
// Demo-Szenarien (nur Admins): fertige Beispiel-Installationen laden/entfernen
// ---------------------------------------------------------------------------
async function renderDemoView(pane) {
  if (!S.isAdmin) return;
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("presentation", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("demo.title")));
  ht.appendChild(el("div", "muted", t("demo.subtitle")));
  head.appendChild(ht);
  pane.appendChild(head);
  const body = el("div", "dev-form demo-view");
  pane.appendChild(body);
  body.appendChild(el("div", "muted small", t("common.loading")));
  let r;
  try {
    r = await api("/api/demo");
  } catch (e) {
    body.innerHTML = "";
    body.appendChild(el("div", "err", e.message));
    return;
  }
  if (DEV.view !== "demo") return;
  body.innerHTML = "";
  const note = el("div", "demo-note");
  note.innerHTML = icon("triangle-alert", 16) + `<span>${esc(t("demo.note"))}</span>`;
  body.appendChild(note);
  const tr = (x) => (x && (x[LANG] || x.en || x.de)) || "";
  const bar = el("div", "demo-bar");
  const days = sel("demo-days", [["1", t("demo.days", { n: 1 })], ["7", t("demo.days", { n: 7 })], ["14", t("demo.days", { n: 14 })], ["31", t("demo.days", { n: 31 })]], String(DEV.demoDays || 7));
  days.onchange = () => (DEV.demoDays = Number(days.value));
  bar.appendChild(field(t("demo.history"), days, t("demo.history.hint")));
  const anyLoaded = (r.scenarios || []).some((s) => s.loaded_devices || s.loaded_connections);
  const bAll = iconButton("btn with-icon danger", "trash-2", t("demo.removeall.title"), t("demo.removeall"));
  bAll.disabled = !anyLoaded;
  bAll.onclick = () => demoAction("all", "remove", t("demo.removeall.confirm"));
  bar.appendChild(bAll);
  body.appendChild(bar);
  // Ergebnis des letzten Ladens: was zusätzlich angelegt wurde, Anzeige-Link (Schlüssel nur jetzt)
  const last = DEV.demoLast;
  if (last && (r.scenarios || []).some((x) => x.id === last.id && x.loaded_devices > 0)) {
    const sc0 = (r.scenarios || []).find((x) => x.id === last.id);
    const s = last.summary || {};
    const res = el("section", "demo-result");
    res.setAttribute("aria-label", t("demo.result.title", { name: tr(sc0.title) }));
    res.appendChild(el("div", "demo-result-title", t("demo.result.title", { name: tr(sc0.title) })));
    const ul = el("ul", "demo-result-list");
    const items = [
      t("demo.loaded.toast", { d: s.devices, c: s.connections, a: s.alerts, o: s.open_alerts }),
      s.devices_skipped ? t("demo.skipped", { s: s.devices_skipped, max: DEV.limit || 500 }) : "",
      t("demo.result.nets", { n: s.networks || 0, where: t("dev.title") + " → " + t("sbd.btn") }),
      s.ack_group ? t("demo.result.group", { name: s.ack_group }) : "",
      t("demo.result.macros", { n: s.macros || 0 }),
      t("demo.result.fw", { f: s.firmware || 0, j: s.installs || 0, lib: t("fw.title"), log: t("fwi.tab.log") }),
      t("demo.result.manuals", { n: s.manuals || 0, tab: t("dev.tab.manuals") }),
    ].filter(Boolean);
    for (const x of items) ul.appendChild(el("li", "", x));
    res.appendChild(ul);
    if (s.display && s.display.key) {
      const box = el("div", "sbd-link");
      res.appendChild(box);
      showDisplayLink(box, s.display.name, s.display.key);
    }
    const bHide = el("button", "btn small", t("common.close"));
    bHide.onclick = () => { DEV.demoLast = null; res.remove(); };
    res.appendChild(bHide);
    body.appendChild(res);
  }
  const grid = el("div", "demo-grid");
  for (const sc of r.scenarios || []) {
    const loaded = sc.loaded_devices > 0 || sc.loaded_connections > 0;
    const card = el("div", "demo-card" + (loaded ? " loaded" : ""));
    const top = el("div", "demo-card-head");
    const ic = el("span", "demo-card-icon");
    ic.innerHTML = icon(sc.icon || "star", 22);
    top.appendChild(ic);
    const tt = el("div", "");
    tt.appendChild(el("div", "demo-card-title", tr(sc.title)));
    tt.appendChild(el("div", "muted small", sc.group));
    top.appendChild(tt);
    if (loaded) top.appendChild(el("span", "demo-badge", t("demo.loaded")));
    card.appendChild(top);
    card.appendChild(el("div", "demo-card-text", tr(sc.summary)));
    const stds = el("div", "demo-card-stds");
    for (const k of sc.standards || []) stds.appendChild(avBadge(k, { compact: true }));
    card.appendChild(stds);
    card.appendChild(el("div", "muted small", t("demo.counts", { d: sc.devices, c: sc.connections }) + (loaded ? " · " + t("demo.loadedcounts", { d: sc.loaded_devices }) : "")));
    const acts = el("div", "demo-card-actions");
    const bLoad = iconButton("btn with-icon primary", loaded ? "refresh-cw" : "download", loaded ? t("demo.reload.title") : t("demo.load.title"), loaded ? t("demo.reload") : t("demo.load"));
    bLoad.onclick = () => demoAction(sc.id, "load", loaded ? t("demo.reload.confirm", { name: tr(sc.title) }) : null, bLoad);
    acts.appendChild(bLoad);
    if (loaded) {
      const bDel = iconButton("btn with-icon danger", "trash-2", t("demo.remove.title"), t("demo.remove"));
      bDel.onclick = () => demoAction(sc.id, "remove", t("demo.remove.confirm", { name: tr(sc.title) }));
      acts.appendChild(bDel);
    }
    card.appendChild(acts);
    grid.appendChild(card);
  }
  body.appendChild(grid);
}

async function demoAction(id, what, question, btn) {
  if (question && !(await uiConfirm(question))) return;
  if (btn) btn.disabled = true;
  try {
    if (what === "load") {
      const r = await api(`/api/demo/${encodeURIComponent(id)}/load`, { method: "POST", json: { days: DEV.demoDays || 7 } });
      const s = r.summary || {};
      DEV.demoLast = { id, summary: s };
      let msg = t("demo.loaded.toast", { d: s.devices, c: s.connections, a: s.alerts, o: s.open_alerts });
      if (s.devices_skipped) msg += " · " + t("demo.skipped", { s: s.devices_skipped, max: DEV.limit || 500 });
      toast(msg, s.devices_skipped ? "error" : "ok");
    } else {
      if (DEV.demoLast && (id === "all" || DEV.demoLast.id === id)) DEV.demoLast = null;
      const r = await api(`/api/demo/${encodeURIComponent(id)}/remove`, { method: "POST" });
      toast(t("demo.removed.toast", { d: r.devices }));
    }
    if (typeof loadState === "function") await loadState();
    await loadDevices();
  } catch (e) {
    toast(e.message, "error");
    if (btn) btn.disabled = false;
  }
}

async function renderCustomStdView(pane) {
  if (!S.isAdmin) return;
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("star", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("cstd.title")));
  ht.appendChild(el("div", "muted", t("cstd.subtitle")));
  head.appendChild(ht);
  pane.appendChild(head);
  const body = el("div", "dev-form cstd-view");
  pane.appendChild(body);
  body.appendChild(el("div", "muted small", t("common.loading")));
  const r = await loadCustomStds();
  if (DEV.view !== "customstd") return;
  body.innerHTML = "";
  if (!r) {
    body.appendChild(el("div", "err", t("cstd.loadfail")));
    return;
  }
  const list = r.standards || [];
  const tbl = el("div", "cstd-list");
  if (!list.length) tbl.appendChild(el("div", "muted", t("cstd.empty")));
  for (const c of list) {
    const row = el("div", "cstd-row" + (DEV.cstdSel === c.id ? " active" : "") + (c.enabled ? "" : " disabled"));
    const b = el("span", `av-badge av-col-${c.color}`);
    b.innerHTML = icon(c.icon, 14) + `<span>${esc(c.name)}</span>`;
    row.appendChild(b);
    row.appendChild(el("span", "muted small cstd-desc", c.description || ""));
    row.appendChild(el("span", "muted small", c.enabled ? t("cstd.devices", { n: c.devices }) : t("cstd.disabled")));
    const bEdit = iconButton("btn small icon", "pencil", t("cstd.edit"));
    bEdit.onclick = () => { DEV.cstdSel = c.id; renderDevDetail(); };
    row.appendChild(bEdit);
    const bDel = iconButton("btn small icon danger", "trash-2", t("cstd.delete"));
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("cstd.delete.confirm", { name: c.name, n: c.devices }), { danger: true }))) return;
      try {
        await api(`/api/av/custom/${encodeURIComponent(c.id)}`, { method: "DELETE" });
        toast(t("cstd.deleted", { name: c.name }));
        if (DEV.cstdSel === c.id) DEV.cstdSel = null;
        await loadDevices();
      } catch (e) {
        toast(e.message, "error");
      }
    };
    row.appendChild(bDel);
    tbl.appendChild(row);
  }
  body.appendChild(tbl);
  const bar = el("div", "archive-actions");
  const bNew = iconButton("btn with-icon", "plus", t("cstd.new.title"), t("cstd.new"));
  bNew.disabled = list.length >= ((r.limits || {}).standards || 32);
  bNew.onclick = () => { DEV.cstdSel = "new"; renderDevDetail(); };
  bar.appendChild(bNew);
  body.appendChild(bar);
  if (DEV.cstdSel) {
    const cur = DEV.cstdSel === "new"
      ? { id: "", name: "", description: "", icon: "radio-tower", color: "blue", kind: "", enabled: true, match_all: false, tcp_ports: [], mdns_services: [], mac_ouis: [], keywords: [], sys_object_ids: [], http: [] }
      : list.find((x) => x.id === DEV.cstdSel);
    if (cur) body.appendChild(customStdEditor(cur, r));
  }
}

function customStdEditor(c, r) {
  const f = el("div", "cstd-edit");
  f.appendChild(el("h4", "", c.id ? t("cstd.edit.head", { name: c.name }) : t("cstd.new.head")));
  const g = el("div", "form-grid");
  g.appendChild(field(t("cstd.f.name"), inp("cs-name", c.name, "text", { maxLength: 32, placeholder: t("cstd.f.name.ph") }), t("cstd.f.name.hint")));
  g.appendChild(field(t("cstd.f.desc"), inp("cs-desc", c.description, "text", { maxLength: 200 })));
  const preview = el("span", "cstd-preview");
  const icoSel = sel("cs-icon", (r.icons || []).map((i) => [i, i]), c.icon);
  const colSel = sel("cs-color", (r.colors || []).map((x) => [x, t(`cstd.color.${x}`)]), c.color);
  const upd = () => {
    preview.innerHTML = "";
    const b = el("span", `av-badge av-col-${colSel.value}`);
    b.innerHTML = icon(icoSel.value, 14) + `<span>${esc($("#cs-name") ? $("#cs-name").value || "…" : c.name)}</span>`;
    preview.appendChild(b);
  };
  icoSel.onchange = upd;
  colSel.onchange = upd;
  g.appendChild(field(t("cstd.f.icon"), icoSel));
  g.appendChild(field(t("cstd.f.color"), colSel));
  g.appendChild(field(t("cstd.f.kind"), sel("cs-kind", [["", t("cstd.f.kind.none")], ...(r.kinds || []).map((k) => [k, t(`kind.${k}`)])], c.kind), t("cstd.f.kind.hint")));
  g.appendChild(field(t("cstd.f.mode"), sel("cs-mode", [["any", t("cstd.mode.any")], ["all", t("cstd.mode.all")]], c.match_all ? "all" : "any"), t("cstd.f.mode.hint")));
  const en = el("label", "radio");
  const enc = el("input");
  enc.type = "checkbox";
  enc.id = "cs-enabled";
  enc.checked = c.enabled;
  en.appendChild(enc);
  en.appendChild(el("span", "", t("cstd.f.enabled")));
  g.appendChild(en);
  g.appendChild(field(t("cstd.f.preview"), preview));
  f.appendChild(g);
  // Erkennungsmerkmale
  f.appendChild(el("h4", "", t("cstd.features")));
  f.appendChild(el("div", "form-hint", t("cstd.features.hint")));
  const L = r.limits || {};
  const g2 = el("div", "form-grid");
  g2.appendChild(field(t("cstd.f.ports"), inp("cs-ports", (c.tcp_ports || []).join(", "), "text", { placeholder: "7000, 7001" }), t("cstd.f.ports.hint", { n: L.ports, t: L.ports_total })));
  g2.appendChild(field(t("cstd.f.mdns"), inp("cs-mdns", (c.mdns_services || []).map((x) => x.replace(/\.local$/, "")).join(", "), "text", { placeholder: "_meingeraet._tcp" }), t("cstd.f.mdns.hint", { n: L.mdns, t: L.mdns_total })));
  g2.appendChild(field(t("cstd.f.oui"), inp("cs-oui", (c.mac_ouis || []).join(", "), "text", { placeholder: "00:1d:c1" }), t("cstd.f.oui.hint", { n: L.ouis })));
  g2.appendChild(field(t("cstd.f.kw"), inp("cs-kw", (c.keywords || []).join(", "), "text", { placeholder: "videowall-x" }), t("cstd.f.kw.hint", { n: L.keywords })));
  g2.appendChild(field(t("cstd.f.oid"), inp("cs-oid", (c.sys_object_ids || []).join(", "), "text", { placeholder: "1.3.6.1.4.1.12345" }), t("cstd.f.oid.hint", { n: L.oids })));
  f.appendChild(g2);
  // HTTP-Abfragen (max. 2)
  f.appendChild(el("div", "cstd-sub", t("cstd.f.http")));
  f.appendChild(el("div", "form-hint", t("cstd.f.http.hint")));
  for (let i = 0; i < (L.http || 2); i++) {
    const h = (c.http || [])[i] || { port: "", tls: false, path: "", marker: "" };
    const row = el("div", "cstd-http");
    row.appendChild(field(t("cstd.f.http.port"), inp(`cs-h${i}-port`, h.port, "number", { min: 1, max: 65535, placeholder: i ? "" : "80" })));
    const tl = el("label", "radio");
    const tc = el("input");
    tc.type = "checkbox";
    tc.id = `cs-h${i}-tls`;
    tc.checked = !!h.tls;
    tl.appendChild(tc);
    tl.appendChild(el("span", "", "HTTPS"));
    row.appendChild(tl);
    row.appendChild(field(t("cstd.f.http.path"), inp(`cs-h${i}-path`, h.path, "text", { maxLength: 128, placeholder: i ? "" : "/api/info" })));
    row.appendChild(field(t("cstd.f.http.marker"), inp(`cs-h${i}-marker`, h.marker, "text", { maxLength: 64, placeholder: i ? "" : "VideoWall X" })));
    f.appendChild(row);
  }
  const read = () => {
    const http = [];
    for (let i = 0; i < (L.http || 2); i++) {
      const port = parseInt($(`#cs-h${i}-port`).value, 10);
      const marker = $(`#cs-h${i}-marker`).value.trim();
      if (!port && !marker) continue;
      http.push({ port: port || 0, tls: $(`#cs-h${i}-tls`).checked, path: $(`#cs-h${i}-path`).value.trim(), marker });
    }
    return {
      name: $("#cs-name").value.trim(),
      description: $("#cs-desc").value.trim(),
      icon: $("#cs-icon").value,
      color: $("#cs-color").value,
      kind: $("#cs-kind").value,
      enabled: $("#cs-enabled").checked,
      match_all: $("#cs-mode").value === "all",
      tcp_ports: splitList($("#cs-ports").value).map((x) => parseInt(x, 10)).map((n) => (n > 0 && n < 65536 ? n : 0)),
      mdns_services: splitList($("#cs-mdns").value),
      mac_ouis: splitList($("#cs-oui").value),
      keywords: splitList($("#cs-kw").value),
      sys_object_ids: splitList($("#cs-oid").value),
      http,
    };
  };
  // Test gegen eine Adresse
  f.appendChild(el("h4", "", t("cstd.test")));
  f.appendChild(el("div", "form-hint", t("cstd.test.hint")));
  const tg = el("div", "cstd-test");
  tg.appendChild(field(t("cstd.test.ip"), inp("cs-test-ip", "", "text", { placeholder: "192.168.1.50" })));
  const bTest = iconButton("btn with-icon", "radar", t("cstd.test.title"), t("cstd.test.run"));
  const out = el("div", "cstd-test-out muted small");
  bTest.onclick = async () => {
    const host = $("#cs-test-ip").value.trim();
    if (!host) return;
    bTest.disabled = true;
    out.textContent = t("cstd.test.running");
    try {
      const res = await api("/api/av/custom/test", { method: "POST", json: { standard: read(), host } });
      out.className = "cstd-test-out small " + (res.match ? "ok" : "err");
      out.textContent = (res.match ? t("cstd.test.yes") : t("cstd.test.no")) + (res.evidence.length ? ` – ${res.evidence.join(", ")}` : "");
    } catch (e) {
      out.className = "cstd-test-out small err";
      out.textContent = e.message;
    } finally {
      bTest.disabled = false;
    }
  };
  tg.appendChild(bTest);
  f.appendChild(tg);
  f.appendChild(out);
  const acts = el("div", "archive-actions dev-actions");
  const bSave = iconButton("btn primary with-icon", "check", t("cstd.save.title"), t("common.save"));
  const err = el("span", "err small");
  bSave.onclick = async () => {
    err.textContent = "";
    bSave.disabled = true;
    try {
      const body = read();
      const res = c.id
        ? await api(`/api/av/custom/${encodeURIComponent(c.id)}`, { method: "PUT", json: body })
        : await api("/api/av/custom", { method: "POST", json: body });
      toast(t("cstd.saved", { name: body.name }));
      DEV.cstdSel = c.id || res.id || null;
      await loadDevices();
    } catch (e) {
      err.textContent = e.message;
    } finally {
      bSave.disabled = false;
    }
  };
  acts.appendChild(bSave);
  const bCancel = iconButton("btn with-icon", "x", t("common.cancel"), t("common.cancel"));
  bCancel.onclick = () => { DEV.cstdSel = null; renderDevDetail(); };
  acts.appendChild(bCancel);
  acts.appendChild(err);
  f.appendChild(acts);
  setTimeout(() => { upd(); const n = $("#cs-name"); if (n) n.oninput = upd; }, 0);
  return f;
}

async function renderDbView(pane) {
  if (!S.isAdmin) return;
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("database", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("db.title")));
  const sub = el("div", "muted", t("db.subtitle"));
  ht.appendChild(sub);
  head.appendChild(ht);
  pane.appendChild(head);
  const body = el("div", "dev-form db-view");
  pane.appendChild(body);
  body.appendChild(el("div", "muted small", t("common.loading")));
  let s;
  try {
    s = await api("/api/monitoring");
  } catch (e) {
    body.innerHTML = "";
    body.appendChild(el("div", "err", e.message));
    return;
  }
  if (DEV.view !== "db") return;
  body.innerHTML = "";
  sub.textContent = `SQLite ${s.sqlite_version} · ${String(s.journal_mode).toUpperCase()} · ${s.path}`;
  if (s.in_memory) body.appendChild(el("div", "err", t("db.inmemory")));
  // Systemzustand (Selbstüberwachung, GET /api/health)
  try {
    const h = await api("/api/health");
    if (DEV.view !== "db") return;
    body.appendChild(renderHealthBox(h));
  } catch (_) { /* Systemzustand optional */ }
  // Belegung der Datei: belegte vs. freie Seiten
  const used = Math.max(0, s.page_count - s.free_pages);
  const pct = s.page_count ? (s.free_pages * 100) / s.page_count : 0;
  const meter = el("div", "db-meter");
  meter.appendChild(el("div", "db-meter-label", t("db.usage", { u: fmtSize(used * s.page_size), f: fmtSize(s.free_pages * s.page_size), p: numFmt(pct, 1) })));
  const bar = el("div", "db-bar");
  bar.setAttribute("role", "meter");
  bar.setAttribute("aria-valuemin", "0");
  bar.setAttribute("aria-valuemax", "100");
  bar.setAttribute("aria-valuenow", (100 - pct).toFixed(1));
  bar.setAttribute("aria-label", t("db.usage.aria"));
  const fill = el("div", "db-bar-fill");
  fill.style.width = `${s.page_count ? 100 - pct : 0}%`;
  fill.title = t("db.used") + ": " + fmtSize(used * s.page_size);
  bar.appendChild(fill);
  bar.title = t("db.free") + ": " + fmtSize(s.free_pages * s.page_size);
  meter.appendChild(bar);
  if (pct >= 20 && s.free_pages * s.page_size > 1024 * 1024) meter.appendChild(el("div", "form-hint", t("db.vacuum.suggest")));
  body.appendChild(meter);
  // Kennzahlen
  const dl = el("dl", "about-list dev-facts");
  const add = (k, v) => { dl.appendChild(el("dt", "", k)); dl.appendChild(el("dd", "", v == null || v === "" ? "–" : String(v))); };
  add(t("db.size"), `${fmtSize(s.size_bytes)} (${t("db.size.detail", { f: fmtSize(s.file_bytes), w: fmtSize(s.wal_bytes) })})`);
  add(t("db.pages"), t("db.pages.val", { n: s.page_count.toLocaleString(uiLocale()), s: fmtSize(s.page_size), f: s.free_pages.toLocaleString(uiLocale()) }));
  if (s.disk_total_bytes) add(t("db.disk"), t("db.disk.val", { f: fmtSize(s.disk_free_bytes), t: fmtSize(s.disk_total_bytes), p: numFmt((s.size_bytes * 100) / s.disk_total_bytes, 2) }));
  const r = s.retention || {};
  const days = (v) => (v ? t("db.days", { n: v }) : t("db.unlimited"));
  add(t("db.retention"), t("db.retention.val", { r: days(r.raw_days), h: days(r.hourly_days), t: days(r.trap_days) }));
  add(t("db.retention.alerts"), days(r.alert_days));
  add(t("db.maxsize"), r.max_mb ? t("db.maxsize.val", { u: fmtSize(Math.max(0, s.page_count - s.free_pages) * s.page_size), m: fmtSize(r.max_mb * 1048576) }) : t("db.maxsize.off"));
  add(t("db.aggregated"), fmtTime(s.aggregated_until));
  add(t("db.last.maint"), fmtTime(s.last_maintenance));
  add(t("db.last.vacuum"), fmtTime(s.last_vacuum) || t("db.never"));
  add(t("db.last.integrity"), s.last_integrity_check ? `${fmtTime(s.last_integrity_check)} · ${s.last_integrity_ok ? "OK" : t("db.integrity.bad")}` : t("db.never"));
  add(t("db.schema"), s.schema_version);
  if (s.inventory) {
    const inv = s.inventory;
    add(t("db.inventory"), inv.in_memory ? t("db.inventory.mem") : t("db.inventory.val", { n: inv.devices, s: fmtSize(inv.size_bytes), w: inv.writes, l: fmtTime(inv.last_write) || "–" }));
  }
  body.appendChild(dl);
  body.appendChild(UX.cfgLink("ux.db.cfg", "MONITORING_"));
  // Tabellen
  const table = el("table", "sftp-table audit-table db-table");
  table.innerHTML = `<thead><tr><th>${esc(t("db.col.table"))}</th><th class="num">${esc(t("db.col.rows"))}</th><th class="num">${esc(t("db.col.bytes"))}</th><th class="num">${esc(t("db.col.devices"))}</th><th>${esc(t("db.col.oldest"))}</th><th>${esc(t("db.col.newest"))}</th></tr></thead>`;
  const tb = el("tbody");
  for (const x of s.tables || []) {
    const row = el("tr");
    row.innerHTML = `<td><b>${esc(t("db.tbl." + x.name))}</b><div class="muted small"><code>${esc(x.name)}</code></div></td>` +
      `<td class="num">${x.rows.toLocaleString(uiLocale())}</td><td class="num">${x.bytes != null ? esc(fmtSize(x.bytes)) : "–"}</td>` +
      `<td class="num">${x.devices ?? "–"}</td><td>${esc(fmtTime(x.oldest) || "–")}</td><td>${esc(fmtTime(x.newest) || "–")}</td>`;
    tb.appendChild(row);
  }
  table.appendChild(tb);
  body.appendChild(table);
  // Aktionen
  const acts = el("div", "archive-actions dev-actions");
  const run = async (btn, action, confirmKey) => {
    if (confirmKey && !(await uiConfirm(t(confirmKey)))) return;
    btn.disabled = true;
    try {
      const res = await api("/api/monitoring/maintain", { method: "POST", json: { action } });
      if (action === "integrity") toast(res.integrity_ok ? t("db.integrity.ok") : t("db.integrity.fail", { m: (res.messages || []).slice(0, 3).join("; ") }), res.integrity_ok ? "ok" : "error");
      else toast(t("db.done", { b: fmtSize(res.size_before), a: fmtSize(res.size_after), ms: res.duration_ms }), "ok");
      pane.innerHTML = "";
      renderDbView(pane);
    } catch (e) {
      toast(e.message, "error");
      btn.disabled = false;
    }
  };
  const mk = (cls, ic, key, action, confirmKey) => {
    const b = iconButton(cls, ic, t(key + ".title"), t(key));
    b.onclick = () => run(b, action, confirmKey);
    acts.appendChild(b);
  };
  mk("btn with-icon", "activity", "db.act.maintain", "maintain");
  mk("btn with-icon", "shield-check", "db.act.integrity", "integrity");
  mk("btn with-icon", "minimize-2", "db.act.vacuum", "vacuum");
  mk("btn danger with-icon", "trash-2", "db.act.purge", "purge_history", "db.act.purge.confirm");
  const bRef = iconButton("btn with-icon", "refresh-cw", t("dev.refresh"), t("dev.refresh"));
  bRef.onclick = () => { pane.innerHTML = ""; renderDbView(pane); };
  acts.appendChild(bRef);
  body.appendChild(acts);
  const how = el("div", "dev-how");
  how.innerHTML = t("db.howto.html");
  body.appendChild(how);
}

// ---------------------------------------------------------------------------
// Schwellwerte & Alarme (Messwerte per SNMP, Regeln, Abfrageintervalle)
// ---------------------------------------------------------------------------
const IV_CHOICES = [15, 30, 60, 300, 900, 3600];
const ALERT_KINDS = ["switch", "audio", "video", "dsp", "control", "lighting", "server", "other"];

function ivLabel(s) {
  s = Number(s) || 0;
  if (!s) return t("dev.iv.off");
  if (s < 60) return `${s} s`;
  if (s < 3600) return `${+(s / 60).toFixed(1)} min`;
  return `${+(s / 3600).toFixed(1)} h`;
}

// Intervall aus Gruppe bzw. globalem Standard (wie alerts::effective_interval)
function inheritedInterval(group) {
  const iv = DEV.info.intervals || {};
  let best = null;
  for (const g of iv.groups || []) {
    if (g.group && (group === g.group || (group || "").startsWith(g.group + "/")) && (!best || g.group.length > best.group.length)) best = g;
  }
  return best ? best.interval : iv.default ?? 300;
}

// Auswahl: Standard (geerbt) / aus / feste Werte / bisheriger eigener Wert
function intervalSelect(id, sn, group, allowInherit = true) {
  const cur = allowInherit && sn.poll_inherit ? "inherit" : String(sn.poll_interval ?? 0);
  const opts = [];
  if (allowInherit) opts.push(["inherit", t("dev.iv.inherit", { v: ivLabel(inheritedInterval(group)) })]);
  opts.push(["0", t("dev.iv.off")]);
  for (const s of IV_CHOICES) opts.push([String(s), ivLabel(s)]);
  if (!opts.some((o) => o[0] === cur)) opts.push([cur, ivLabel(cur)]);
  return sel(id, opts, cur);
}

function readInterval(id) {
  const v = $("#" + id).value;
  return v === "inherit" ? { poll_inherit: true } : { poll_inherit: false, poll_interval: parseInt(v, 10) || 0 };
}

function metricName(key) {
  if (key && key.startsWith("custom:")) return key.slice(7);
  return t("metric." + key);
}

function metricUnit(key) {
  const c = (ALERTS.catalog || []).find((m) => m.key === key);
  return c ? c.unit : ({ rtt: "ms", cpu: "%", mem: "%", disk: "%", temp: "°C", if_util: "%", if_errors: "/min", if_discards: "/min", if_mcast: "pps", poe_budget: "%", ptp_offset: "µs" }[key] || "");
}

function fmtMetric(v, unit) {
  return metricFmt(v, unit);
}

function sevPill(sev) {
  const s = typeof sev === "number" ? ["ok", "warning", "critical"][sev] || "ok" : sev || "ok";
  return `<span class="sev-pill sev-${s}">${esc(t("alert.sev." + s))}</span>`;
}

function opText(op) {
  return { gt: ">", lt: "<", eq: "=", ne: "≠" }[op] || ">";
}

// --- Alarm-Symbol in der Kopfzeile -----------------------------------------
const ALERT_POLL = { timer: null, newest: 0, crit: 0 };

async function pollAlertSummary() {
  try {
    const s = await api("/api/alerts/summary");
    // Die Zahl zählt nur unquittierte Alarme: sind alle quittiert, verschwindet
    // das Symbol, bis ein neuer Alarm auftritt (oder einer eskaliert).
    const cu = s.critical_unacked ?? s.critical ?? 0;
    const wu = s.warning_unacked ?? s.warning ?? 0;
    UX.alertSum = { crit: cu, warn: wu };
    UX.renderHome();
    const n = cu + wu;
    for (const id of ["#btn-devices", "#btn-dev-alerts", "#side-tab-devs", "#win-dev-task"]) {
      const b = $(id);
      if (!b) continue;
      let badge = b.querySelector(".alert-badge");
      if (!n) {
        if (badge) badge.remove();
        continue;
      }
      if (!badge) {
        badge = el("span", "alert-badge");
        badge.setAttribute("role", "button");
        // Klick auf das Zeichen öffnet direkt die Alarmliste (statt der Aktion des Knopfs)
        badge.addEventListener("pointerdown", (e) => e.stopPropagation());
        badge.addEventListener("click", (e) => {
          e.preventDefault();
          e.stopPropagation();
          openAlertList();
        });
        b.appendChild(badge);
      }
      badge.textContent = n > 99 ? "99+" : String(n);
      badge.classList.toggle("crit", cu > 0);
      badge.title = t("alert.badge.title", { n });
    }
    $("#btn-devices").title = n ? t("alert.top.title", { c: cu, w: wu }) : t("top.devices");
    UX.alertTitle(cu, wu);
    if (cu > ALERT_POLL.crit && (s.newest || 0) > ALERT_POLL.newest && ALERT_POLL.newest) {
      toast(t("alert.toast.new", { n: cu }), "error");
      UX.alertNotify(t("alert.toast.new", { n: cu }));
    }
    ALERT_POLL.crit = cu;
    ALERT_POLL.newest = Math.max(ALERT_POLL.newest, s.newest || 0) || 1;
  } catch (_) {
    /* nicht angemeldet oder offline */
  }
}

// Alarmliste (offene Alarme) im Fenster „Geräte & Überwachung“ zeigen
async function openAlertList() {
  DEV.view = "alerts";
  DEV.alertMode = "active";
  await openDevicesModal("devices"); // lädt die Geräte und zeigt DEV.view an
}

function startAlertPolling() {
  if (ALERT_POLL.timer) return;
  pollAlertSummary();
  ALERT_POLL.timer = setInterval(pollAlertSummary, 60000);
}

// --- Messwerte eines Geräts (Überwachung-Tab) -------------------------------
function sparkline(points, warn, crit, op) {
  if (!points || points.length < 2) return "";
  const W = 120, H = 26;
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const x0 = Math.min(...xs), x1 = Math.max(...xs);
  let y0 = Math.min(...ys), y1 = Math.max(...ys);
  for (const thr of [warn, crit]) if (thr != null && op !== "lt") y1 = Math.max(y1, thr);
  if (y1 - y0 < 1e-9) { y1 += 1; y0 -= 1; }
  const X = (x) => ((x - x0) / Math.max(1, x1 - x0)) * W;
  const Y = (y) => H - 2 - ((y - y0) / (y1 - y0)) * (H - 4);
  const d = points.map((p, i) => `${i ? "L" : "M"}${X(p[0]).toFixed(1)},${Y(p[1]).toFixed(1)}`).join("");
  const line = (thr, cls) => (thr != null && thr >= y0 && thr <= y1 ? `<line x1="0" x2="${W}" y1="${Y(thr).toFixed(1)}" y2="${Y(thr).toFixed(1)}" class="${cls}"/>` : "");
  return `<svg class="spark" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" aria-hidden="true">${line(warn, "thr-warn")}${line(crit, "thr-crit")}<path d="${d}"/></svg>`;
}

function devMetricsBlock(d) {
  const box = el("div", "dev-metrics");
  const head = el("div", "dev-hist-head");
  head.appendChild(el("div", "dev-hist-title", t("met.title")));
  box.appendChild(head);
  const body = el("div", "");
  body.appendChild(el("div", "muted small", t("common.loading")));
  box.appendChild(body);
  (async () => {
    let m;
    try {
      m = await api(`/api/devices/${encodeURIComponent(d.id)}/metrics?hours=24`);
    } catch (e) {
      body.innerHTML = "";
      body.appendChild(el("div", "err", e.message));
      return;
    }
    body.innerHTML = "";
    const info = el("div", "muted small met-info");
    info.textContent = [
      t("met.kind", { k: t("kind." + m.kind) }),
      t("met.interval", { v: ivLabel(m.interval) }),
      m.at ? t("met.at", { t: fmtTime(m.at) }) : t("met.never"),
      (m.groups || []).length ? "MIB: " + m.groups.join(", ") : "",
    ].filter(Boolean).join(" · ");
    body.appendChild(info);
    if (!m.alerts_enabled) body.appendChild(el("div", "form-hint", t("met.alerts.off")));
    if (m.muted_until && m.muted_until * 1000 > Date.now()) body.appendChild(el("div", "dev-mute-note", t("met.muted", { t: fmtTime(m.muted_until) })));
    const vals = (m.values || []).filter((v) => v.metric !== "down" || v.value);
    if (!vals.length) {
      body.appendChild(el("div", "muted dev-placeholder", d.snmp && d.snmp.enabled ? t("met.empty") : t("met.nosnmp")));
    } else {
      // nach Messgröße gruppieren; je Gruppe die auffälligsten zuerst, Rest einklappbar
      const order = ["down", "reboot", "rtt", "cpu", "mem", "disk", "temp", "fan", "psu", "poe_budget", "poe_fault", "ptp_offset", "ptp_fault", "igmp_querier", "igmp_groups", "link_lost", "if_util", "if_errors", "if_discards", "if_mcast", "custom"];
      const groups = new Map();
      for (const v of vals) {
        if (!groups.has(v.metric)) groups.set(v.metric, []);
        groups.get(v.metric).push(v);
      }
      const table = el("table", "sftp-table audit-table met-table");
      table.innerHTML = `<thead><tr><th>${esc(t("met.col.metric"))}</th><th>${esc(t("met.col.instance"))}</th><th class="num">${esc(t("met.col.value"))}</th><th>${esc(t("met.col.threshold"))}</th><th>${esc(t("met.col.trend"))}</th><th>${esc(t("met.col.state"))}</th></tr></thead>`;
      const tb = el("tbody");
      const keys = [...groups.keys()].sort((a, b) => (order.indexOf(a) + 100) % 200 - (order.indexOf(b) + 100) % 200);
      for (const k of keys) {
        const list = groups.get(k).sort((a, b) => (b.severity === "critical") - (a.severity === "critical") || (b.severity === "warning") - (a.severity === "warning") || (b.value ?? 0) - (a.value ?? 0));
        const unit = metricUnit(k);
        const fault = (ALERTS.catalog || []).find((c) => c.key === k)?.fault ?? ["down", "reboot", "fan", "psu", "poe_fault", "ptp_fault", "igmp_querier", "link_lost"].includes(k);
        const LIMIT = 6;
        list.forEach((v, i) => {
          const row = el("tr", i >= LIMIT ? "met-more hidden" : "");
          row.dataset.metric = k;
          const sev = v.severity || "ok";
          const val = fault ? (v.value ? t("met.fault") : "OK") + (v.text ? ` · ${v.text}` : "") : v.text && k !== "custom" ? `${fmtMetric(v.value, unit)} (${v.text})` : v.text ?? fmtMetric(v.value, unit);
          const thr = v.rule ? (fault ? "" : [v.warn != null ? `${opText(v.op)} ${fmtMetric(v.warn, unit)}` : "", v.crit != null ? `${opText(v.op)} ${fmtMetric(v.crit, unit)}` : ""].map((x, j) => (x ? `<span class="thr-${j ? "crit" : "warn"}">${esc(x)}</span>` : "")).filter(Boolean).join(" / ")) : `<span class="muted">${esc(t("met.norule"))}</span>`;
          row.innerHTML = `<td>${i === 0 ? `<b>${esc(metricName(k))}</b>` : ""}</td><td>${esc(v.label || (k === "custom" ? v.instance : ""))}</td><td class="num">${esc(val)}</td><td>${thr}</td>` +
            `<td>${i === 0 && !fault ? sparkline((m.series || {})[k], v.warn, v.crit, v.op) : ""}</td><td>${v.rule ? sevPill(sev) : ""}</td>`;
          tb.appendChild(row);
        });
        if (list.length > LIMIT) {
          const more = el("tr", "met-toggle");
          const td = el("td");
          td.colSpan = 6;
          const b = el("button", "btn small link", t("met.more", { n: list.length - LIMIT }));
          b.dataset.roOk = "1";
          b.onclick = () => {
            tb.querySelectorAll(`tr.met-more[data-metric="${k}"]`).forEach((r) => r.classList.toggle("hidden"));
            b.textContent = b.textContent.startsWith("+") || b.dataset.open !== "1" ? t("met.less") : t("met.more", { n: list.length - LIMIT });
            b.dataset.open = b.dataset.open === "1" ? "0" : "1";
          };
          td.appendChild(b);
          more.appendChild(td);
          tb.appendChild(more);
        }
      }
      table.appendChild(tb);
      body.appendChild(table);
    }
    // Alarme dieses Geräts
    try {
      const r = await api(`/api/alerts?active=0&limit=20&device=${encodeURIComponent(d.id)}`);
      if ((r.alerts || []).length) {
        body.appendChild(el("div", "dev-hist-title met-sub", t("alert.device.title")));
        body.appendChild(alertTable(r.alerts, r.read_only, () => { const nb = devMetricsBlock(d); box.replaceWith(nb); }, false));
      }
    } catch (_) { /* ignorieren */ }
  })();
  return box;
}

// --- Alarmliste ---------------------------------------------------------------
function alertTable(alerts, ro, reload, showDevice = true) {
  const table = el("table", "sftp-table audit-table alert-table");
  table.innerHTML = `<thead><tr><th>${esc(t("alert.col.sev"))}</th>${showDevice ? `<th>${esc(t("alert.col.device"))}</th>` : ""}<th>${esc(t("alert.col.what"))}</th><th class="alert-val">${esc(t("alert.col.value"))}</th><th>${esc(t("alert.col.since"))}</th><th>${esc(t("alert.col.ack"))}</th></tr></thead>`;
  const tb = el("tbody");
  for (const a of alerts) {
    const row = el("tr", a.ended ? "alert-ended" : a.acked_at ? "alert-acked" : "");
    const base = (a.metric || "").split(":")[0];
    // Ausfall in Klartext statt „1“ (Punkt 35); Instanz nur zeigen, wenn sie etwas Neues sagt
    const val = base === "down" ? t("dev.status.down") : a.text || fmtMetric(a.value, a.unit);
    const sameLabel = a.label && a.label.trim().toLowerCase() === metricName(a.metric).trim().toLowerCase();
    const thr = a.threshold != null && !["down", "reboot", "fan", "psu", "poe_fault", "ptp_fault", "igmp_querier", "link_lost"].includes(base) ? ` <span class="muted small">(${esc(t("alert.thr"))} ${esc(fmtMetric(a.threshold, a.unit))})</span>` : "";
    const dur = (a.ended || Date.now() / 1000) - a.started;
    const durTxt = durFmt(Math.max(60, dur));
    row.innerHTML = `<td>${a.ended ? `<span class="sev-pill sev-ok">${esc(t("alert.ended"))}</span>` : sevPill(a.severity)}${a.peak > a.severity && !a.ended ? "" : ""}</td>` +
      (showDevice ? `<td><a href="#" class="alert-dev">${esc(a.device_name)}</a></td>` : "") +
      `<td class="alert-what"><b>${esc(metricName(a.metric))}</b>${a.label && !sameLabel ? `<div class="muted small">${esc(a.label)}</div>` : ""}</td>` +
      `<td class="alert-val">${esc(val)}${thr}</td>` +
      `<td class="alert-since" data-sort="${Number(a.started) || 0}">${esc(fmtTime(a.started))}<div class="muted small">${esc(a.ended ? t("alert.duration", { d: durTxt }) : t("alert.open_for", { d: durTxt }))}</div></td><td class="alert-ack"></td>`;
    const ackTd = row.querySelector(".alert-ack");
    if (a.acked_at) {
      ackTd.innerHTML = `<span class="alarm-mark ack">${inlineIcon("check-check", 14)} ${esc(a.acked_by || "")}</span><div class="muted small">${esc(fmtTime(a.acked_at))}</div>` +
        (a.ack_note ? `<div class="alert-note small">${esc(a.ack_note)}</div>` : "");
    } else if (!ro && !a.ended) {
      const b = iconButton("btn small with-icon", "check", t("alert.ack.title"), t("alert.ack"));
      b.onclick = async () => {
        b.disabled = true;
        // Der Server prüft das Gerät nach dem Quittieren sofort erneut (bis ca. 30 s)
        const lbl = b.querySelector("span:last-child");
        if (lbl) lbl.textContent = t("alert.ack.checking");
        try {
          const r = await api(`/api/alerts/${a.id}/ack`, { method: "POST", json: { note: UX.ackNote() } });
          toast(t(r && r.rechecked ? "alert.ack.rechecked" : "alert.ack.done"), "ok");
          reload();
          pollAlertSummary();
          devLiveRefresh();
          loadSideDevices(false);
        } catch (e) {
          toast(e.message, "error");
          b.disabled = false;
        }
      };
      ackTd.appendChild(b);
    } else if (!a.ended) {
      // Ohne Recht „Alarme quittieren“: sagen, warum es keinen Knopf gibt
      const sp = el("span", "muted small", t("alert.ack.noright"));
      sp.title = t("alert.ack.noright.title");
      ackTd.appendChild(sp);
    } else {
      ackTd.textContent = "–";
    }
    const link = row.querySelector(".alert-dev");
    if (link) link.onclick = (e) => {
      e.preventDefault();
      if (!DEV.list.some((x) => x.id === a.device_id)) return;
      DEV.sel = a.device_id;
      DEV.view = "device";
      DEV.tab = "monitor";
      renderDevTree();
      renderDevDetail();
    };
    tb.appendChild(row);
  }
  table.appendChild(tb);
  return table;
}

// --- Statusanzeige (/status) und Anzeige-Links (seit v1.62, statusboard.rs) ----------
function statusPageUrl(key) {
  return location.origin + u("/status") + (key ? "#key=" + key : "");
}

function showDisplayLink(box, name, key) {
  box.innerHTML = "";
  box.classList.remove("hidden");
  box.appendChild(el("div", "sbd-link-title", t("sbd.link.title", { name })));
  const row = el("div", "sbd-link-row");
  const inp = el("input");
  inp.type = "text"; inp.readOnly = true; inp.value = statusPageUrl(key);
  inp.setAttribute("aria-label", t("sbd.link.aria"));
  inp.onfocus = () => inp.select();
  const bCopy = iconButton("btn small with-icon", "copy", t("sbd.link.copy"), t("sbd.link.copy"), 14);
  bCopy.onclick = async () => {
    try { await navigator.clipboard.writeText(inp.value); toast(t("sbd.link.copied")); }
    catch (_) { inp.select(); uiCopy(t("sbd.link.copy"), inp.value); }
  };
  row.append(inp, bCopy);
  box.appendChild(row);
  box.appendChild(el("div", "muted small", t("sbd.link.once")));
  inp.focus();
}

async function renderStatusboardView(pane) {
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("monitor", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("sbd.title")));
  ht.appendChild(el("div", "muted", t("sbd.subtitle")));
  head.appendChild(ht);
  pane.appendChild(head);
  const body = el("div", "dev-form sbd-view");
  pane.appendChild(body);
  body.appendChild(el("p", "muted", t("sbd.intro")));
  const bar = el("div", "archive-actions");
  const bOpen = iconButton("btn primary with-icon", "external-link", t("sbd.open.title"), t("sbd.open"), 16);
  bOpen.onclick = () => window.open(u("/status"), "_blank", "noopener");
  bar.appendChild(bOpen);
  body.appendChild(bar);
  if (!S.isAdmin) {
    body.appendChild(el("p", "muted small", t("sbd.admin_only")));
    return;
  }
  const netBox = el("div", "sbd-nets");
  body.appendChild(netBox);
  body.appendChild(el("h3", "sbd-h", t("sbd.links")));
  body.appendChild(el("p", "muted small", t("sbd.links.hint")));
  const linkBox = el("div", "sbd-link hidden");
  linkBox.setAttribute("role", "status");
  body.appendChild(linkBox);
  const list = el("div", "sbd-list");
  body.appendChild(list);
  let r;
  try { r = await api("/api/status/displays"); } catch (e) { list.appendChild(el("div", "err", e.message)); return; }
  if (DEV.view !== "statusboard") return;
  renderSbNetworks(netBox, r.interfaces || []);
  const ifaceNames = (r.interfaces || []).map((i) => i.name);
  const ifaceText = (n) => { const x = (r.interfaces || []).find((i) => i.name === n); return x && x.label ? `${x.label} (${n})` : n; };
  const ifacePicker = (selected) => {
    const w = el("fieldset", "sbd-ifaces");
    const lg = el("legend", "", t("sbd.ifaces"));
    w.appendChild(lg);
    if (!ifaceNames.length) w.appendChild(el("span", "muted small", t("sbd.ifaces.none")));
    for (const n of ifaceNames) {
      const lbl = el("label", "radio");
      const cb = el("input");
      cb.type = "checkbox"; cb.value = n; cb.checked = selected.includes(n);
      lbl.append(cb, document.createTextNode(" " + ifaceText(n)));
      w.appendChild(lbl);
    }
    w.appendChild(el("div", "muted small", t("sbd.ifaces.hint")));
    return w;
  };
  const pickedIfaces = (w) => [...w.querySelectorAll("input:checked")].map((c) => c.value);
  const editForm = (d, onSave, onCancel) => {
    const f = el("div", "sbd-form");
    const lName = el("label", "", t("sbd.name"));
    const iName = el("input"); iName.type = "text"; iName.maxLength = 60; iName.value = d.name || "";
    iName.placeholder = t("sbd.name.ph");
    lName.appendChild(iName);
    const lAllow = el("label", "", t("sbd.allow"));
    const iAllow = el("textarea"); iAllow.rows = 2; iAllow.value = d.allow || "";
    iAllow.placeholder = t("sbd.allow.ph");
    lAllow.appendChild(iAllow);
    const ifs = ifacePicker(d.ifaces || []);
    const acts = el("div", "archive-actions");
    const bSave = el("button", "btn primary small", t(d.id ? "common.save" : "sbd.create"));
    bSave.onclick = () => onSave({ name: iName.value.trim(), allow: iAllow.value, ifaces: pickedIfaces(ifs) }, bSave);
    acts.appendChild(bSave);
    if (onCancel) { const bC = el("button", "btn small", t("common.cancel")); bC.onclick = onCancel; acts.appendChild(bC); }
    f.append(lName, lAllow, el("div", "muted small", t("sbd.allow.hint")), ifs, acts);
    return f;
  };
  const reload = () => { if (DEV.view === "statusboard") renderDevDetail(); };
  if (!r.displays.length) list.appendChild(el("div", "muted dev-placeholder", t("sbd.none")));
  for (const d of r.displays) {
    const card = el("div", "sbd-card");
    const h = el("div", "sbd-card-head");
    h.innerHTML = `${icon("monitor", 18)}<b>${esc(d.name)}</b>`;
    card.appendChild(h);
    const info = el("div", "muted small");
    info.innerHTML = [
      esc(t("sbd.allow.show", { v: d.allow || t("sbd.allow.all") })),
      esc(t("sbd.ifaces.show", { v: (d.ifaces || []).length ? d.ifaces.map(ifaceText).join(", ") : t("sbd.ifaces.all") })),
      esc(d.last_used ? t("sbd.last_used", { time: fmtTime(d.last_used), ip: d.last_ip || "?" }) : t("sbd.never_used")),
      esc(t("sbd.created", { time: fmtTime(d.created_at), user: d.created_by || "-" })),
    ].join("<br>");
    card.appendChild(info);
    const acts = el("div", "archive-actions");
    const bEdit = iconButton("btn small with-icon", "pencil", t("sbd.edit"), t("sbd.edit"), 14);
    bEdit.onclick = () => {
      const f = editForm(d, async (body, b) => {
        b.disabled = true;
        try { await api(`/api/status/displays/${d.id}`, { method: "PUT", json: body }); toast(t("sbd.saved")); reload(); }
        catch (e) { toast(e.message, "error"); b.disabled = false; }
      }, () => f.remove());
      card.appendChild(f);
      f.querySelector("input").focus();
    };
    const bRenew = iconButton("btn small with-icon", "refresh-cw", t("sbd.renew.title"), t("sbd.renew"), 14);
    bRenew.onclick = async () => {
      if (!(await uiConfirm(t("sbd.renew.confirm", { name: d.name }), { danger: true }))) return;
      try { const x = await api(`/api/status/displays/${d.id}/renew`, { method: "POST" }); showDisplayLink(linkBox, d.name, x.key); }
      catch (e) { toast(e.message, "error"); }
    };
    const bDel = iconButton("btn small danger with-icon", "trash-2", t("sbd.delete.title"), t("sbd.delete"), 14);
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("sbd.delete.confirm", { name: d.name }), { danger: true }))) return;
      try { await api(`/api/status/displays/${d.id}`, { method: "DELETE" }); toast(t("sbd.deleted")); reload(); }
      catch (e) { toast(e.message, "error"); }
    };
    acts.append(bEdit, bRenew, bDel);
    card.appendChild(acts);
    list.appendChild(card);
  }
  body.appendChild(el("h3", "sbd-h", t("sbd.new")));
  body.appendChild(editForm({}, async (b, btn) => {
    if (!b.name) { toast(t("sbd.name.required"), "error"); return; }
    btn.disabled = true;
    try {
      const x = await api("/api/status/displays", { method: "POST", json: b });
      await renderDevDetail();
      const box = document.querySelector(".sbd-link");
      if (box) showDisplayLink(box, x.display.name, x.key);
    } catch (e) { toast(e.message, "error"); btn.disabled = false; }
  }));
}

// LAN-Name und VLAN-IDs je Schnittstelle (Admins) – erscheinen in der Statusanzeige statt eth0 …
function renderSbNetworks(box, ifaces) {
  box.appendChild(el("h3", "sbd-h", t("sbd.nets")));
  box.appendChild(el("p", "muted small", t("sbd.nets.hint")));
  if (!ifaces.length) { box.appendChild(el("div", "muted small", t("sbd.ifaces.none"))); return; }
  const tbl = el("table", "sbd-nets-table");
  tbl.innerHTML = `<caption class="sr-only">${esc(t("sbd.nets"))}</caption><thead><tr><th scope="col">${esc(t("sbd.nets.iface"))}</th><th scope="col">${esc(t("sbd.nets.name"))}</th><th scope="col">${esc(t("sbd.nets.vlans"))}</th><th scope="col"><span class="sr-only">${esc(t("common.save"))}</span></th></tr></thead>`;
  const tb = el("tbody");
  for (const i of ifaces) {
    const tr = el("tr");
    const c0 = el("td");
    c0.innerHTML = `<b>${esc(i.name)}</b>` + (i.demo ? ` <span class="demo-badge" title="${esc(t("sbd.nets.demo"))}">${esc(t("demo.badge"))}</span>` : "") + `<div class="muted small">${esc([t("sb.kind." + i.kind), ...(i.addrs || [])].join(" · "))}</div>` +
      ((i.vlans_auto || []).length ? `<div class="muted small">${esc(t("sbd.nets.auto", { v: i.vlans_auto.join(", ") }))}</div>` : "");
    const iName = el("input"); iName.type = "text"; iName.maxLength = 60; iName.value = i.label || "";
    iName.placeholder = t("sbd.nets.name.ph");
    iName.setAttribute("aria-label", t("sbd.nets.name.aria", { iface: i.name }));
    const iVl = el("input"); iVl.type = "text"; iVl.maxLength = 300; iVl.value = (i.vlans || []).join(", ");
    iVl.placeholder = (i.vlans_auto || []).length ? i.vlans_auto.join(", ") : t("sbd.nets.vlans.ph");
    iVl.setAttribute("aria-label", t("sbd.nets.vlans.aria", { iface: i.name }));
    const bSave = el("button", "btn small", t("common.save"));
    bSave.setAttribute("aria-label", t("sbd.nets.save.aria", { iface: i.name }));
    bSave.onclick = async () => {
      bSave.disabled = true;
      try {
        const x = await api(`/api/status/networks/${encodeURIComponent(i.name)}`, { method: "PUT", json: { name: iName.value, vlans: iVl.value } });
        iName.value = x.label; iVl.value = (x.vlans || []).join(", ");
        toast(t("sbd.nets.saved", { iface: i.name }));
      } catch (e) { toast(e.message, "error"); }
      bSave.disabled = false;
    };
    for (const inp of [iName, iVl]) inp.addEventListener("keydown", (e) => { if (e.key === "Enter") bSave.click(); });
    const c1 = el("td"); c1.appendChild(iName);
    const c2 = el("td"); c2.appendChild(iVl);
    const c3 = el("td"); c3.appendChild(bSave);
    tr.append(c0, c1, c2, c3);
    tb.appendChild(tr);
  }
  tbl.appendChild(tb);
  box.appendChild(tbl);
}

function renderAlertView(pane) {
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("bell-ring", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("alert.title")));
  const sub = el("div", "muted", t("alert.subtitle"));
  ht.appendChild(sub);
  head.appendChild(ht);
  pane.appendChild(head);
  const bar = el("div", "archive-actions");
  const seg = el("div", "seg");
  DEV.alertMode = DEV.alertMode || "active";
  const list = el("div", "dev-tab-body");
  const load = async () => {
    seg.querySelectorAll("button").forEach((b) => b.classList.toggle("active", b.dataset.m === DEV.alertMode));
    list.innerHTML = "";
    list.appendChild(el("div", "muted", t("common.loading")));
    try {
      const r = await api(`/api/alerts?active=${DEV.alertMode === "active" ? 1 : 0}&limit=500`);
      list.innerHTML = "";
      sub.textContent = t("alert.counts", { c: r.critical, w: r.warning, u: r.unacked });
      pollAlertSummary();
      if (!(r.alerts || []).length) {
        list.appendChild(el("div", "muted dev-placeholder", t(DEV.alertMode === "active" ? "alert.none" : "alert.none.all")));
        return;
      }
      // Filter, Vermerk und Sammel-Quittieren (Punkt 36, static/ux.js)
      UX.alertTools(list, r.alerts, r.read_only || DEV.alertMode !== "active", load, (rows) => alertTable(rows, r.read_only, load));
    } catch (e) {
      list.innerHTML = "";
      list.appendChild(el("div", "err", e.message));
    }
  };
  for (const [m, key] of [["active", "alert.mode.active"], ["all", "alert.mode.all"]]) {
    const b = el("button", "btn small", t(key));
    b.dataset.m = m;
    b.onclick = () => { DEV.alertMode = m; load(); };
    seg.appendChild(b);
  }
  bar.appendChild(seg);
  const bRef = iconButton("btn small with-icon", "refresh-cw", t("dev.refresh"), t("dev.refresh"));
  bRef.onclick = load;
  bar.appendChild(bRef);
  if (!DEV.ro) {
    const bCfg = iconButton("btn small with-icon", "sliders-horizontal", t("thr.btn.title"), t("thr.btn"));
    bCfg.onclick = () => { DEV.view = "thresholds"; renderDevTree(); renderDevDetail(); };
    bar.appendChild(bCfg);
  }
  pane.appendChild(bar);
  pane.appendChild(list);
  load();
}

// --- Schwellwerte konfigurieren (nur Admins) ------------------------------------
const ALERTS = { cfg: null, catalog: [], dirty: false, edit: null };

async function renderThresholdView(pane) {
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("sliders-horizontal", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("thr.title")));
  ht.appendChild(el("div", "muted", t("thr.subtitle")));
  head.appendChild(ht);
  pane.appendChild(head);
  const body = el("div", "dev-form thr-view");
  pane.appendChild(body);
  if (!ALERTS.cfg || !ALERTS.dirty) {
    body.appendChild(el("div", "muted small", t("common.loading")));
    try {
      const r = await api("/api/alerts/config");
      ALERTS.cfg = r;
      ALERTS.catalog = r.catalog || [];
      ALERTS.dirty = false;
    } catch (e) {
      body.innerHTML = "";
      body.appendChild(el("div", "err", e.message));
      return;
    }
    if (DEV.view !== "thresholds") return;
    body.innerHTML = "";
  }
  drawThresholds(body);
}

function thrSection(parent, titleKey, hintKey) {
  const sec = el("div", "thr-section");
  sec.appendChild(el("div", "dev-hist-title", t(titleKey)));
  if (hintKey) sec.appendChild(el("p", "form-hint", t(hintKey)));
  parent.appendChild(sec);
  return sec;
}

function markDirty() {
  ALERTS.dirty = true;
  const n = $("#thr-dirty");
  if (n) n.classList.remove("hidden");
}

function scopeText(sc) {
  const v = sc.value;
  switch (sc.kind) {
    case "kind": return t("thr.scope.kind_v", { v: t("kind." + v) });
    case "standard": return t("thr.scope.standard_v", { v: (AV_BY_KEY[v] || {}).label || v });
    case "group": return t("thr.scope.group_v", { v });
    case "device": return t("thr.scope.device_v", { v: (DEV.list.find((d) => d.id === v) || {}).name || v });
    default: return t("thr.scope.all");
  }
}

// Zusätzliche Alarmkanäle + Zustell-Warteschlange (notify.rs)
async function drawNotifyChannels(box) {
  box.innerHTML = "";
  box.appendChild(el("div", "dev-hist-title", t("notify.title")));
  box.appendChild(el("p", "form-hint", t("notify.hint")));
  let c;
  try { c = await api("/api/notify"); } catch (e) { box.appendChild(el("div", "err", e.message)); return; }
  const ob = c.outbox || {};
  const q = el("div", "muted small notify-queue");
  q.textContent = t("notify.queue", { s: ob.sent_24h || 0, p: ob.pending || 0, f: ob.failed_24h || 0 }) + (ob.pending && ob.oldest_pending ? " · " + t("notify.queue.oldest", { t: fmtTime(ob.oldest_pending) }) : "") + (ob.last_error ? " · " + t("thr.mail.lasterr", { e: ob.last_error }) : "");
  box.appendChild(q);
  const check = (key, val) => {
    const l = el("label", "radio");
    const i = el("input");
    i.type = "checkbox";
    i.checked = !!val;
    l.appendChild(i);
    l.appendChild(el("span", "", " " + t(key)));
    return [l, i];
  };
  const g = el("div", "form-grid");
  const [lW, cW] = check("notify.webhook", c.webhook_enabled);
  lW.classList.add("full");
  g.appendChild(lW);
  const url = inp("ntf-url", "", "password", { placeholder: c.has_webhook_url ? t("notify.webhook.keep") : "https://hooks.example.org/…" });
  const fu = field(t("notify.webhook.url"), url, t("notify.webhook.url.hint"));
  fu.classList.add("full");
  g.appendChild(fu);
  const fmt = sel("ntf-fmt", [["json", t("notify.fmt.json")], ["text", t("notify.fmt.text")]], c.webhook_format || "json");
  g.appendChild(field(t("notify.webhook.fmt"), fmt));
  const [lS, cS] = check("notify.syslog", c.syslog_enabled);
  lS.classList.add("full");
  g.appendChild(lS);
  const tgt = inp("ntf-sys", c.syslog_target || "", "text", { placeholder: "192.168.1.10:514" });
  g.appendChild(field(t("notify.syslog.target"), tgt));
  const proto = sel("ntf-proto", [["udp", "UDP"], ["tcp", "TCP"]], c.syslog_proto || "udp");
  g.appendChild(field(t("notify.syslog.proto"), proto));
  const src = el("div", "full notify-src");
  src.appendChild(el("span", "muted small", t("notify.sources") + " "));
  const [lA, cA] = check("notify.src.alerts", c.alerts);
  const [lT, cT] = check("notify.src.traps", c.traps);
  const [lH, cH] = check("notify.src.health", c.health);
  src.append(lA, lT, lH);
  g.appendChild(src);
  const rh = inp("ntf-retry", c.retry_hours ?? 24, "number", { min: 1, max: 168 });
  g.appendChild(field(t("notify.retry"), rh, t("notify.retry.hint")));
  box.appendChild(g);
  const acts = el("div", "archive-actions");
  const bSave = iconButton("btn with-icon", "check", t("notify.save"), t("notify.save"));
  bSave.onclick = async () => {
    bSave.disabled = true;
    const body = {
      webhook_enabled: cW.checked, webhook_format: fmt.value, syslog_enabled: cS.checked, syslog_target: tgt.value.trim(),
      syslog_proto: proto.value, alerts: cA.checked, traps: cT.checked, health: cH.checked,
      retry_hours: Math.min(168, Math.max(1, parseInt(rh.value, 10) || 24)),
    };
    if (url.value.trim() !== "") body.webhook_url = url.value.trim();
    try {
      await api("/api/notify", { method: "PUT", json: body });
      toast(t("notify.saved"));
      drawNotifyChannels(box);
    } catch (e) {
      toast(e.message, "error");
      bSave.disabled = false;
    }
  };
  acts.appendChild(bSave);
  if (c.has_webhook_url) {
    const bDel = iconButton("btn with-icon danger", "trash-2", t("notify.webhook.del"), t("notify.webhook.del"));
    bDel.onclick = async () => {
      try { await api("/api/notify", { method: "PUT", json: Object.assign({}, c, { webhook_enabled: false, webhook_url: "" }) }); drawNotifyChannels(box); } catch (e) { toast(e.message, "error"); }
    };
    acts.appendChild(bDel);
  }
  for (const ch of ["webhook", "syslog"]) {
    const b = iconButton("btn with-icon", "send", t("notify.test." + ch), t("notify.test." + ch));
    b.onclick = async () => {
      b.disabled = true;
      try { await api("/api/notify/test", { method: "POST", json: { channel: ch } }); toast(t("notify.test.ok")); } catch (e) { toast(e.message, "error"); }
      b.disabled = false;
    };
    acts.appendChild(b);
  }
  box.appendChild(acts);
}

function drawThresholds(body) {
  body.innerHTML = "";
  const cfg = ALERTS.cfg;
  const s = cfg.settings;
  // 1) Allgemein + Intervalle
  const g = thrSection(body, "thr.sec.general", "thr.sec.general.hint");
  const en = el("label", "radio full");
  const cEn = el("input");
  cEn.type = "checkbox";
  cEn.checked = !!s.enabled;
  cEn.onchange = () => { s.enabled = cEn.checked; markDirty(); };
  en.appendChild(cEn);
  en.appendChild(el("span", "", " " + t("thr.enabled")));
  g.appendChild(en);
  const grid = el("div", "form-grid");
  const ivSel = intervalSelect("thr-iv-default", { poll_interval: s.poll_default }, "", false);
  ivSel.onchange = () => { s.poll_default = parseInt(ivSel.value, 10) || 0; markDirty(); };
  grid.appendChild(field(t("thr.iv.default"), ivSel, t("thr.iv.default.hint")));
  g.appendChild(grid);
  // Gruppen-Intervalle
  const gi = el("div", "thr-groups");
  gi.appendChild(el("span", "", t("thr.iv.groups")));
  const gt = el("table", "sftp-table thr-table");
  const gtb = el("tbody");
  const groups = cfg.groups || [];
  (s.group_intervals || []).forEach((row, i) => {
    const tr = el("tr");
    const gs = sel(`thr-gi-g-${i}`, [...new Set([row.group, ...groups])].filter(Boolean).map((x) => [x, x]), row.group);
    gs.onchange = () => { row.group = gs.value; markDirty(); };
    const is = intervalSelect(`thr-gi-v-${i}`, { poll_interval: row.interval }, "", false);
    is.onchange = () => { row.interval = parseInt(is.value, 10) || 0; markDirty(); };
    const del = iconButton("btn small icon danger", "trash-2", t("common.delete"));
    del.onclick = () => { s.group_intervals.splice(i, 1); markDirty(); drawThresholds(body); };
    for (const x of [gs, is, del]) { const td = el("td"); td.appendChild(x); tr.appendChild(td); }
    gtb.appendChild(tr);
  });
  gt.appendChild(gtb);
  gi.appendChild(gt);
  const addG = iconButton("btn small with-icon", "plus", t("thr.iv.add.title"), t("thr.iv.add"));
  addG.disabled = !groups.length;
  addG.onclick = () => {
    const used = new Set((s.group_intervals || []).map((x) => x.group));
    const free = groups.find((x) => !used.has(x)) || groups[0];
    s.group_intervals = s.group_intervals || [];
    s.group_intervals.push({ group: free, interval: 60 });
    markDirty();
    drawThresholds(body);
  };
  gi.appendChild(addG);
  if (!groups.length) gi.appendChild(el("span", "form-hint", t("thr.iv.nogroups")));
  g.appendChild(gi);

  // 2) Benachrichtigung
  const n = thrSection(body, "thr.sec.notify", null);
  const ml = el("label", "radio full");
  const cMail = el("input");
  cMail.type = "checkbox";
  cMail.checked = !!s.mail;
  cMail.onchange = () => { s.mail = cMail.checked; markDirty(); };
  ml.appendChild(cMail);
  ml.appendChild(el("span", "", " " + t("thr.mail")));
  n.appendChild(ml);
  if (!cfg.smtp_configured) n.appendChild(el("div", "form-hint warn-text", t("thr.mail.nosmtp")));
  const ng = el("div", "form-grid");
  const rc = inp("thr-rcpt", (s.recipients || []).join(", "), "text", { placeholder: (cfg.trap_recipients || []).join(", ") || "technik@example.org" });
  rc.oninput = () => { s.recipients = rc.value.split(/[,;\s]+/).map((x) => x.trim()).filter(Boolean); markDirty(); };
  const rl = field(t("thr.mail.rcpt"), rc, t("thr.mail.rcpt.hint"));
  rl.classList.add("full");
  ng.appendChild(rl);
  const mm = sel("thr-mail-min", [["warning", t("alert.sev.warning")], ["critical", t("alert.sev.critical")]], s.mail_min || "warning");
  mm.onchange = () => { s.mail_min = mm.value; markDirty(); };
  ng.appendChild(field(t("thr.mail.min"), mm));
  const th = inp("thr-throttle", s.throttle_minutes ?? 15, "number", { min: 0, max: 1440 });
  th.oninput = () => { s.throttle_minutes = parseInt(th.value, 10) || 0; markDirty(); };
  ng.appendChild(field(t("thr.mail.throttle"), th, t("thr.mail.throttle.hint")));
  const mh = inp("thr-maxh", s.max_per_hour ?? 30, "number", { min: 0, max: 1000 });
  mh.oninput = () => { s.max_per_hour = parseInt(mh.value, 10) || 0; markDirty(); };
  ng.appendChild(field(t("thr.mail.maxh"), mh, t("thr.mail.maxh.hint")));
  n.appendChild(ng);
  const cl = el("label", "radio full");
  const cClr = el("input");
  cClr.type = "checkbox";
  cClr.checked = !!s.mail_clear;
  cClr.onchange = () => { s.mail_clear = cClr.checked; markDirty(); };
  cl.appendChild(cClr);
  cl.appendChild(el("span", "", " " + t("thr.mail.clear")));
  n.appendChild(cl);
  const ms = cfg.mail_status || {};
  if (ms.sent || ms.last_error) n.appendChild(el("div", "muted small", t("thr.mail.status", { s: ms.sent || 0, u: ms.suppressed || 0 }) + (ms.last_error ? " · " + t("thr.mail.lasterr", { e: ms.last_error }) : "")));
  // Zusätzliche Alarmkanäle (Webhook, Syslog) und Warteschlange – eigene Einstellungen (/api/notify)
  const nc = el("div", "notify-box");
  n.appendChild(nc);
  drawNotifyChannels(nc);

  // 3) Vorlagen
  const tp = thrSection(body, "thr.sec.templates", "thr.sec.templates.hint");
  const tl = el("div", "thr-templates");
  for (const tpl of cfg.templates || []) {
    const card = el("div", "thr-tpl");
    const active = s.rules.filter((r) => r.template === tpl.key).length;
    card.innerHTML = `<div><b>${esc(t("tpl." + tpl.key))}</b> <span class="muted small">${esc(scopeText(tpl.scope))} · ${esc(t("thr.tpl.rules", { n: tpl.rules.length }))}${active ? "" : " · " + esc(t("thr.tpl.notused"))}</span></div><div class="muted small">${esc(t("tpl." + tpl.key + ".desc"))}</div>`;
    const b = iconButton("btn small with-icon", "refresh-cw", t("thr.tpl.apply.title"), active ? t("thr.tpl.reset") : t("thr.tpl.apply"));
    b.onclick = async () => {
      if (active && !(await uiConfirm(t("thr.tpl.reset.confirm", { n: t("tpl." + tpl.key) }), { danger: true }))) return;
      s.rules = s.rules.filter((r) => r.template !== tpl.key).concat(JSON.parse(JSON.stringify(tpl.rules)));
      markDirty();
      drawThresholds(body);
    };
    card.appendChild(b);
    tl.appendChild(card);
  }
  tp.appendChild(tl);

  // 4) Regeln
  const rs = thrSection(body, "thr.sec.rules", "thr.sec.rules.hint");
  const filter = inp("thr-filter", ALERTS.filter || "", "text", { placeholder: t("thr.filter") });
  filter.oninput = () => { ALERTS.filter = filter.value; drawRules(); };
  rs.appendChild(filter);
  const rt = el("table", "sftp-table audit-table thr-table thr-rules");
  rs.appendChild(rt);
  const drawRules = () => {
    const q = (ALERTS.filter || "").toLowerCase();
    rt.innerHTML = `<thead><tr><th></th><th>${esc(t("thr.col.metric"))}</th><th>${esc(t("thr.col.scope"))}</th><th>${esc(t("thr.col.cond"))}</th><th class="num">${esc(t("thr.col.polls"))}</th><th>${esc(t("thr.col.mail"))}</th><th></th></tr></thead>`;
    const tb = el("tbody");
    const order = { device: 0, group: 1, standard: 2, kind: 3, all: 4 };
    const list = s.rules.map((r, i) => ({ r, i })).sort((a, b) => order[a.r.scope.kind] - order[b.r.scope.kind] || scopeText(a.r.scope).localeCompare(scopeText(b.r.scope)) || metricName(a.r.metric).localeCompare(metricName(b.r.metric)));
    for (const { r, i } of list) {
      const name = r.name || metricName(r.metric) + (r.metric === "custom" ? ` (${r.oid})` : "");
      if (q && !`${name} ${scopeText(r.scope)} ${r.instance}`.toLowerCase().includes(q)) continue;
      const tr = el("tr", r.enabled ? "" : "thr-off");
      const unit = r.metric === "custom" ? r.unit : metricUnit(r.metric);
      const fault = (ALERTS.catalog.find((c) => c.key === r.metric) || {}).fault;
      const cond = r.metric === "custom" && r.oid_mode === "text"
        ? `${opText(r.op)} "${esc(r.text)}" → ${esc(t("alert.sev." + r.severity))}`
        : fault ? esc(r.crit != null ? t("alert.sev.critical") : t("alert.sev.warning"))
        : [r.warn != null ? `<span class="thr-warn">${esc(opText(r.op) + " " + fmtMetric(r.warn, unit))}</span>` : "", r.crit != null ? `<span class="thr-crit">${esc(opText(r.op) + " " + fmtMetric(r.crit, unit))}</span>` : ""].filter(Boolean).join(" / ");
      tr.innerHTML = `<td></td><td><b>${esc(name)}</b>${r.instance ? `<div class="muted small">${esc(t("thr.instance"))}: ${esc(r.instance)}</div>` : ""}</td><td>${esc(scopeText(r.scope))}</td><td>${cond}</td><td class="num">${r.polls}</td><td>${r.mail ? inlineIcon("mail", 14) : "–"}</td><td class="thr-acts"></td>`;
      const cb = el("input");
      cb.type = "checkbox";
      cb.checked = !!r.enabled;
      cb.title = t("thr.rule.enabled");
      cb.onchange = () => { r.enabled = cb.checked; tr.classList.toggle("thr-off", !cb.checked); markDirty(); };
      tr.firstChild.appendChild(cb);
      const acts = tr.querySelector(".thr-acts");
      const be = iconButton("btn small icon", "pencil", t("thr.rule.edit"));
      be.onclick = () => openRuleEditor(body, i);
      const bc = iconButton("btn small icon", "copy", t("thr.rule.copy"));
      bc.onclick = () => {
        const c = JSON.parse(JSON.stringify(r));
        c.id = "";
        c.template = "";
        s.rules.push(c);
        markDirty();
        openRuleEditor(body, s.rules.length - 1);
      };
      const bd = iconButton("btn small icon danger", "trash-2", t("common.delete"));
      bd.onclick = () => { s.rules.splice(i, 1); markDirty(); drawRules(); };
      acts.append(be, bc, bd);
      tb.appendChild(tr);
    }
    rt.appendChild(tb);
  };
  drawRules();
  const addR = iconButton("btn small with-icon", "plus", t("thr.rule.new.title"), t("thr.rule.new"));
  addR.onclick = () => {
    s.rules.push({ id: "", name: "", enabled: true, metric: "temp", op: "gt", warn: 60, crit: 70, hysteresis: null, polls: 2, instance: "", scope: { kind: "all", value: "" }, mail: true, oid: "", oid_mode: "gauge", text: "", unit: "", severity: "warning", template: "" });
    markDirty();
    openRuleEditor(body, s.rules.length - 1);
  };
  rs.appendChild(addR);
  const editorHost = el("div", "");
  editorHost.id = "thr-editor-host";
  rs.appendChild(editorHost);

  // Speichern
  const acts = el("div", "archive-actions dev-actions thr-save");
  const bSave = iconButton("btn primary with-icon", "check", t("thr.save.title"), t("common.save"));
  bSave.onclick = async () => {
    bSave.disabled = true;
    try {
      const r = await api("/api/alerts/config", { method: "PUT", json: s });
      cfg.settings = r.settings;
      ALERTS.dirty = false;
      toast(t("thr.saved"));
      await loadDevices();
    } catch (e) {
      toast(e.message, "error");
    } finally {
      bSave.disabled = false;
    }
  };
  const bUndo = iconButton("btn with-icon", "x", t("thr.undo.title"), t("thr.undo"));
  bUndo.onclick = () => { ALERTS.dirty = false; ALERTS.cfg = null; renderDevDetail(); };
  acts.append(bSave, bUndo);
  const dirty = el("span", "form-hint" + (ALERTS.dirty ? "" : " hidden"), t("thr.dirty"));
  dirty.id = "thr-dirty";
  acts.appendChild(dirty);
  body.appendChild(acts);
  const how = el("div", "dev-how");
  how.innerHTML = t("thr.howto.html");
  body.appendChild(how);
  UX.thrTabs(body);
}

function openRuleEditor(body, idx) {
  const s = ALERTS.cfg.settings;
  const r = s.rules[idx];
  const host = $("#thr-editor-host");
  host.innerHTML = "";
  const box = el("div", "thr-editor");
  box.appendChild(el("div", "dev-hist-title", t("thr.editor.title")));
  const grid = el("div", "form-grid");
  const metricOpts = ALERTS.catalog.map((c) => [c.key, t("metric." + c.key)]);
  const mSel = sel("re-metric", metricOpts, r.metric);
  grid.appendChild(field(t("thr.col.metric"), mSel));
  grid.appendChild(field(t("thr.rule.name"), inp("re-name", r.name, "text", { placeholder: t("thr.rule.name.ph") })));
  const scSel = sel("re-scope", [["all", t("thr.scope.all")], ["kind", t("thr.scope.kind")], ["standard", t("thr.scope.standard")], ["group", t("thr.scope.group")], ["device", t("thr.scope.device")]], r.scope.kind);
  grid.appendChild(field(t("thr.col.scope"), scSel, t("thr.scope.hint")));
  const scVal = el("span", "");
  const scValLabel = field(t("thr.scope.value"), scVal);
  grid.appendChild(scValLabel);
  const drawScopeVal = () => {
    scVal.innerHTML = "";
    const k = scSel.value;
    let opts = [];
    if (k === "kind") opts = ALERT_KINDS.map((x) => [x, t("kind." + x)]);
    else if (k === "standard") opts = AV_STANDARDS.map((x) => [x.key, x.label]);
    else if (k === "group") opts = (ALERTS.cfg.groups || []).map((x) => [x, x]);
    else if (k === "device") opts = DEV.list.slice().sort((a, b) => a.name.localeCompare(b.name)).map((d) => [d.id, `${d.name} (${d.host})`]);
    scValLabel.classList.toggle("hidden", k === "all");
    if (k !== "all") scVal.appendChild(sel("re-scope-v", opts, r.scope.kind === k ? r.scope.value : (opts[0] || [""])[0]));
  };
  scSel.onchange = drawScopeVal;
  drawScopeVal();
  grid.appendChild(field(t("thr.rule.op"), sel("re-op", [["gt", t("thr.op.gt")], ["lt", t("thr.op.lt")], ["eq", t("thr.op.eq")], ["ne", t("thr.op.ne")]], r.op)));
  grid.appendChild(field(t("thr.rule.warn"), inp("re-warn", r.warn ?? "", "number", { step: "any" })));
  grid.appendChild(field(t("thr.rule.crit"), inp("re-crit", r.crit ?? "", "number", { step: "any" })));
  grid.appendChild(field(t("thr.rule.hyst"), inp("re-hyst", r.hysteresis ?? "", "number", { step: "any", min: 0 }), t("thr.rule.hyst.hint")));
  grid.appendChild(field(t("thr.col.polls"), inp("re-polls", r.polls ?? 2, "number", { min: 1, max: 20 }), t("thr.rule.polls.hint")));
  grid.appendChild(field(t("thr.instance"), inp("re-inst", r.instance, "text", { placeholder: t("thr.instance.ph") }), t("thr.instance.hint")));
  // eigene OID
  grid.appendChild(field("OID", inp("re-oid", r.oid, "text", { placeholder: "1.3.6.1.4.1.…" }), t("thr.oid.hint")));
  grid.appendChild(field(t("thr.oid.mode"), sel("re-oidmode", [["gauge", t("thr.oid.gauge")], ["rate", t("thr.oid.rate")], ["text", t("thr.oid.text")]], r.oid_mode || "gauge")));
  grid.appendChild(field(t("thr.oid.unit"), inp("re-unit", r.unit, "text", { placeholder: "°C, W, %" })));
  grid.appendChild(field(t("thr.oid.textval"), inp("re-text", r.text, "text", { placeholder: "locked" })));
  grid.appendChild(field(t("thr.oid.sev"), sel("re-sev", [["warning", t("alert.sev.warning")], ["critical", t("alert.sev.critical")]], r.severity || "warning")));
  box.appendChild(grid);
  const flags = el("div", "thr-flags");
  for (const [id, key, val] of [["re-enabled", "thr.rule.enabled", r.enabled], ["re-mail", "thr.rule.mail", r.mail]]) {
    const l = el("label", "radio");
    const c = el("input");
    c.type = "checkbox";
    c.id = id;
    c.checked = !!val;
    l.appendChild(c);
    l.appendChild(el("span", "", " " + t(key)));
    flags.appendChild(l);
  }
  box.appendChild(flags);
  const desc = el("p", "form-hint");
  box.appendChild(desc);
  const upd = () => {
    const m = mSel.value;
    const info = ALERTS.catalog.find((c) => c.key === m) || {};
    const custom = m === "custom";
    const text = custom && $("#re-oidmode").value === "text";
    for (const id of ["re-oid", "re-oidmode", "re-unit"]) $("#" + id).closest("label").classList.toggle("hidden", !custom);
    for (const id of ["re-text", "re-sev"]) $("#" + id).closest("label").classList.toggle("hidden", !text);
    for (const id of ["re-warn", "re-crit", "re-hyst"]) $("#" + id).closest("label").classList.toggle("hidden", text);
    $("#re-hyst").placeholder = info.hysteresis != null ? String(info.hysteresis) : "";
    desc.textContent = t("metric." + m + ".desc") + (info.source ? ` (${info.source}${info.unit ? ", " + info.unit : ""})` : "");
  };
  mSel.onchange = upd;
  setTimeout(() => { $("#re-oidmode").onchange = upd; upd(); }, 0);
  const acts = el("div", "archive-actions");
  const ok = iconButton("btn primary with-icon", "check", t("thr.editor.apply.title"), t("thr.editor.apply"));
  ok.onclick = () => {
    const num = (id) => { const v = $("#" + id).value.trim(); return v === "" ? null : Number(v); };
    const k = scSel.value;
    Object.assign(r, {
      metric: mSel.value,
      name: $("#re-name").value.trim(),
      op: $("#re-op").value,
      warn: num("re-warn"),
      crit: num("re-crit"),
      hysteresis: num("re-hyst"),
      polls: Math.max(1, Math.min(20, parseInt($("#re-polls").value, 10) || 1)),
      instance: $("#re-inst").value.trim(),
      scope: { kind: k, value: k === "all" ? "" : ($("#re-scope-v") || {}).value || "" },
      oid: $("#re-oid").value.trim(),
      oid_mode: $("#re-oidmode").value,
      unit: $("#re-unit").value.trim(),
      text: $("#re-text").value,
      severity: $("#re-sev").value,
      enabled: $("#re-enabled").checked,
      mail: $("#re-mail").checked,
    });
    if (r.metric !== "custom") r.oid = "";
    markDirty();
    drawThresholds(body);
  };
  const cancel = el("button", "btn", t("common.cancel"));
  cancel.onclick = () => { host.innerHTML = ""; };
  acts.append(ok, cancel);
  box.appendChild(acts);
  host.appendChild(box);
  box.scrollIntoView({ behavior: "smooth", block: "nearest" });
}

// ---------------------------------------------------------------------------
// Inventarliste nach Gruppen (seit v1.80): alle Geräte je Gruppe (voller Pfad oder nur oberste
// Ebene) mit Summen je Gruppe, wählbaren Spalten, CSV-Export (Excel: Semikolon, UTF-8 mit BOM)
// und Drucken/PDF über die Druckansicht #inv-print. Rein lesend, für alle Angemeldeten.
// ---------------------------------------------------------------------------
const INV_COLS_KEY = "avpilot_inv_cols";
const INV = { group: "", depth: "full", q: "" };
// [Schlüssel, Standard an, Wert je Gerät]
const INV_COLS = [
  ["name", true, (d) => d.name || ""],
  ["host", true, (d) => d.host || ""],
  ["kind", true, (d) => t("kind." + (d.kind_effective || d.kind_auto || "other"))],
  ["vendor", true, (d) => d.vendor || (d.platform && d.platform.make) || ""],
  ["model", true, (d) => d.model || (d.platform && d.platform.model) || ""],
  ["location", true, (d) => d.location || ""],
  ["mac", true, (d) => d.mac || (d.platform && d.platform.mac) || ""],
  ["status", true, (d) => t(`dev.status.${devStatus(d)}`)],
  ["alarm", true, (d) => devAlarmText(d)],
  ["standards", false, (d) => (d.standards || []).map((k) => (AV_BY_KEY[k] || {}).label || k).join(", ")],
  ["firmware", false, (d) => (d.platform && d.platform.firmware) || ""],
  ["serial", false, (d) => (d.platform && d.platform.serial) || ""],
  ["iface", false, (d) => d.interface || ""],
  ["seen", false, (d) => fmtTime(d.last_seen)],
  ["notes", false, (d) => (d.notes || "").replace(/\s*\n\s*/g, " · ")],
];

function invCols() {
  let saved = null;
  try { saved = JSON.parse(localStorage.getItem(INV_COLS_KEY) || "null"); } catch (_) { /* egal */ }
  const on = Array.isArray(saved) ? new Set(saved) : new Set(INV_COLS.filter((c) => c[1]).map((c) => c[0]));
  on.add("name");
  return INV_COLS.filter((c) => on.has(c[0]));
}

function invSaveCols(keys) {
  try { localStorage.setItem(INV_COLS_KEY, JSON.stringify(keys)); } catch (_) { /* egal */ }
}

// Gruppenname einer Zeile: voller Pfad oder nur die oberste Ebene; leer = „Ohne Gruppe“
function invGroupOf(d, depth) {
  const g = (d.group || "").split("/").map((x) => x.trim()).filter(Boolean);
  if (!g.length) return "";
  return depth === "top" ? g[0] : g.join("/");
}

// Gruppen mit Geräten (gefiltert), sortiert; „Ohne Gruppe“ zuletzt
function invGroups() {
  const q = INV.q.trim().toLowerCase();
  const map = new Map();
  for (const d of DEV.list) {
    const g = invGroupOf(d, INV.depth);
    if (INV.group) {
      const full = invGroupOf(d, "full");
      if (INV.group === "\u0000" ? full !== "" : full !== INV.group && !full.startsWith(INV.group + "/")) continue;
    }
    if (!devMatches(d, q)) continue;
    if (!map.has(g)) map.set(g, []);
    map.get(g).push(d);
  }
  const groups = [...map.entries()].map(([name, devices]) => {
    devices.sort((a, b) => (a.name || "").localeCompare(b.name || "", undefined, { numeric: true }));
    const c = { up: 0, down: 0, unknown: 0, alarm: 0, acked: 0 };
    for (const d of devices) {
      c[devStatus(d)] = (c[devStatus(d)] || 0) + 1;
      const lv = devAlarm(d);
      if (lv === "ack") c.acked++;
      else if (lv) c.alarm++;
    }
    return { name, label: name || t("dev.nogroup"), devices, ...c };
  });
  groups.sort((a, b) => (a.name === "" ? 1 : 0) - (b.name === "" ? 1 : 0) || a.name.localeCompare(b.name, undefined, { numeric: true }));
  return groups;
}

function invTotals(groups) {
  const s = { n: 0, up: 0, down: 0, unknown: 0, alarm: 0, acked: 0 };
  for (const g of groups) { s.n += g.devices.length; s.up += g.up; s.down += g.down; s.unknown += g.unknown; s.alarm += g.alarm; s.acked += g.acked; }
  return s;
}

// Alle vorhandenen Gruppenpfade inkl. Zwischenebenen (für die Auswahl „Gruppe“)
function invAllGroupPaths() {
  const set = new Set();
  let none = false;
  for (const d of DEV.list) {
    const parts = invGroupOf(d, "full").split("/").filter(Boolean);
    if (!parts.length) none = true;
    for (let i = 1; i <= parts.length; i++) set.add(parts.slice(0, i).join("/"));
  }
  return { paths: [...set].sort((a, b) => a.localeCompare(b, undefined, { numeric: true })), none };
}

function renderInventoryView(pane) {
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("clipboard-list", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("inv.title")));
  ht.appendChild(el("div", "muted", t("inv.subtitle")));
  head.appendChild(ht);
  pane.appendChild(head);

  // Bedienleiste: Gruppe, Gliederung, Suche, Spalten, Export, Drucken
  const bar = el("div", "archive-actions inv-tools");
  const selG = el("select");
  selG.id = "inv-group";
  selG.title = t("inv.group.title");
  const { paths, none } = invAllGroupPaths();
  const addOpt = (v, txt) => { const o = el("option", "", txt); o.value = v; selG.appendChild(o); };
  addOpt("", t("inv.group.all"));
  for (const p of paths) addOpt(p, "\u00a0\u00a0".repeat(p.split("/").length - 1) + p.split("/").pop());
  if (none) addOpt("\u0000", t("dev.nogroup"));
  if (INV.group && !paths.includes(INV.group) && !(INV.group === "\u0000" && none)) INV.group = "";
  selG.value = INV.group;
  const selD = el("select");
  selD.id = "inv-depth";
  selD.title = t("inv.depth.title");
  for (const [v, k] of [["full", "inv.depth.full"], ["top", "inv.depth.top"]]) { const o = el("option", "", t(k)); o.value = v; selD.appendChild(o); }
  selD.value = INV.depth;
  const q = el("input");
  q.id = "inv-filter";
  q.type = "search";
  q.placeholder = t("dev.filter");
  q.value = INV.q;
  q.autocomplete = "off";
  const cols = el("details", "inv-cols");
  cols.id = "inv-cols";
  cols.innerHTML = `<summary class="btn small with-icon">${icon("columns-2", 15)}<span>${esc(t("inv.cols"))}</span></summary>`;
  const colBox = el("div", "inv-cols-box");
  const active = new Set(invCols().map((c) => c[0]));
  for (const [k] of INV_COLS) {
    const l = el("label", "radio");
    const c = el("input");
    c.type = "checkbox";
    c.value = k;
    c.checked = active.has(k);
    c.disabled = k === "name";
    c.onchange = () => {
      invSaveCols([...colBox.querySelectorAll("input:checked")].map((x) => x.value));
      drawInventory(body);
    };
    l.appendChild(c);
    l.appendChild(el("span", "", " " + t("inv.col." + k)));
    colBox.appendChild(l);
  }
  cols.appendChild(colBox);
  // Aufklappliste nicht über den rechten Rand des Fensters hinaus
  cols.addEventListener("toggle", () => {
    colBox.classList.remove("right");
    if (!cols.open) return;
    const lim = (pane.getBoundingClientRect().right || window.innerWidth) - 8;
    if (colBox.getBoundingClientRect().right > lim) colBox.classList.add("right");
  });
  const bCsv = iconButton("btn small with-icon", "file-down", t("inv.csv.title"), t("inv.csv"));
  bCsv.id = "btn-inv-csv";
  bCsv.onclick = () => exportInventoryCsv();
  const bPrint = iconButton("btn small with-icon", "printer", t("inv.print.title"), t("inv.print"));
  bPrint.id = "btn-inv-print";
  bPrint.onclick = () => printInventory();
  for (const x of [selG, selD, q, cols, bCsv, bPrint]) bar.appendChild(x);
  pane.appendChild(bar);
  const body = el("div", "dev-tab-body inv-body");
  body.id = "inv-body";
  pane.appendChild(body);
  selG.onchange = () => { INV.group = selG.value; drawInventory(body); };
  selD.onchange = () => { INV.depth = selD.value; drawInventory(body); };
  q.oninput = () => { INV.q = q.value; drawInventory(body); };
  drawInventory(body);
}

// Gruppenpfad als Brotkrumen: übergeordnete Ebenen gedämpft, letzte Ebene fett (schnelles Erfassen)
function invCrumbHtml(g) {
  if (!g.name) return `<b>${esc(g.label)}</b>`;
  const parts = g.name.split("/");
  const last = parts.pop();
  return (parts.length ? `<span class="inv-crumb">${parts.map(esc).join(" / ")} / </span>` : "") + `<b>${esc(last)}</b>`;
}

// Gestapelter Balken erreichbar/nicht erreichbar/nicht geprüft (Breite = Anteil)
function invBarHtml(g) {
  const n = g.devices ? g.devices.length : g.n;
  if (!n) return "";
  const seg = (k, v) => (v ? `<span class="inv-bar-${k}" style="width:${((100 * v) / n).toFixed(2)}%"></span>` : "");
  return `<span class="inv-bar" role="img" aria-label="${esc(`${t("dev.status.up")} ${g.up}, ${t("dev.status.down")} ${g.down}, ${t("dev.status.unknown")} ${g.unknown}`)}">${seg("up", g.up)}${seg("down", g.down)}${seg("unknown", g.unknown)}</span>`;
}

// Status als farbiges Etikett mit Symbol (nicht nur Farbe): ✓ erreichbar, ✕ nicht erreichbar, ? nicht geprüft
// Logo für den Seitenkopf (CSS-Randbox braucht feste Pixelgröße; Kopie von static/icon.svg mit 30 × 30 px)
const INV_PRINT_LOGO = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIzMCIgaGVpZ2h0PSIzMCIgdmlld0JveD0iMCAwIDUxMiA1MTIiPgogIDxkZWZzPgogICAgPGxpbmVhckdyYWRpZW50IGlkPSJiZyIgeDE9IjAiIHkxPSIwIiB4Mj0iMSIgeTI9IjEiPgogICAgICA8c3RvcCBvZmZzZXQ9IjAiIHN0b3AtY29sb3I9IiMxYzcxZDgiLz4KICAgICAgPHN0b3Agb2Zmc2V0PSIxIiBzdG9wLWNvbG9yPSIjMzU4NGU0Ii8+CiAgICA8L2xpbmVhckdyYWRpZW50PgogIDwvZGVmcz4KICA8cmVjdCB4PSI4IiB5PSI4IiB3aWR0aD0iNDk2IiBoZWlnaHQ9IjQ5NiIgcng9IjExMCIgZmlsbD0idXJsKCNiZykiLz4KICA8IS0tIFN0ZXVlcnJhZDogU3BlaWNoZW4gbWl0IEdyaWZmZW4gLS0+CiAgPGcgc3Ryb2tlPSIjZmZmZmZmIiBzdHJva2Utd2lkdGg9IjI0IiBzdHJva2UtbGluZWNhcD0icm91bmQiPgogICAgPGxpbmUgeDE9IjI1NiIgeTE9IjQ0IiB4Mj0iMjU2IiB5Mj0iMTEyIi8+CiAgICA8bGluZSB4MT0iNDA2IiB5MT0iMTA2IiB4Mj0iMzU4IiB5Mj0iMTU0Ii8+CiAgICA8bGluZSB4MT0iNDY4IiB5MT0iMjU2IiB4Mj0iNDAwIiB5Mj0iMjU2Ii8+CiAgICA8bGluZSB4MT0iNDA2IiB5MT0iNDA2IiB4Mj0iMzU4IiB5Mj0iMzU4Ii8+CiAgICA8bGluZSB4MT0iMjU2IiB5MT0iNDY4IiB4Mj0iMjU2IiB5Mj0iNDAwIi8+CiAgICA8bGluZSB4MT0iMTA2IiB5MT0iNDA2IiB4Mj0iMTU0IiB5Mj0iMzU4Ii8+CiAgICA8bGluZSB4MT0iNDQiIHkxPSIyNTYiIHgyPSIxMTIiIHkyPSIyNTYiLz4KICAgIDxsaW5lIHgxPSIxMDYiIHkxPSIxMDYiIHgyPSIxNTQiIHkyPSIxNTQiLz4KICA8L2c+CiAgPCEtLSBTdGV1ZXJyYWQ6IEtyYW56IC0tPgogIDxjaXJjbGUgY3g9IjI1NiIgY3k9IjI1NiIgcj0iMTUwIiBmaWxsPSJub25lIiBzdHJva2U9IiNmZmZmZmYiIHN0cm9rZS13aWR0aD0iMzIiLz4KICA8IS0tIFRlcm1pbmFsLUZlbnN0ZXIgaW4gZGVyIE5hYmUgLS0+CiAgPGNpcmNsZSBjeD0iMjU2IiBjeT0iMjU2IiByPSI5OCIgZmlsbD0iIzFiMWQyMyIvPgogIDxwYXRoIGQ9Ik0yMTIgMjIwIGw0MCAzNiAtNDAgMzYiIGZpbGw9Im5vbmUiIHN0cm9rZT0iIzMzZDE3YSIgc3Ryb2tlLXdpZHRoPSIyNCIgc3Ryb2tlLWxpbmVjYXA9InJvdW5kIiBzdHJva2UtbGluZWpvaW49InJvdW5kIi8+CiAgPGxpbmUgeDE9IjI2OCIgeTE9IjI5NiIgeDI9IjMxMiIgeTI9IjI5NiIgc3Ryb2tlPSIjMzNkMTdhIiBzdHJva2Utd2lkdGg9IjI0IiBzdHJva2UtbGluZWNhcD0icm91bmQiLz4KPC9zdmc+Cg==";
const INV_ST_SYM = { up: "✓", down: "✕", unknown: "?" };
function invStatusHtml(d) {
  const st = devStatus(d);
  return `<span class="inv-st inv-st-${st}"><span aria-hidden="true">${INV_ST_SYM[st] || "?"}</span> ${esc(t(`dev.status.${st}`))}</span>`;
}

// Spalte Alarm: offener (rot/gelb) bzw. quittierter Alarm (blau), Symbol + Text
function invAlarmHtml(d) {
  const lv = devAlarm(d);
  return lv ? `<span class="alarm-mark ${lv}">${icon(ALARM_ICON[lv], 13)} ${esc(devAlarmText(d))}</span>` : "";
}

// Kennzahlen oben: Geräte, erreichbar, nicht erreichbar, nicht geprüft, Gruppen
function invKpiHtml(tot, ng) {
  const k = (cls, v, lbl) => `<div class="inv-kpi ${cls}"><b>${v}</b><span>${esc(lbl)}</span></div>`;
  return `<div class="inv-kpis">${k("", tot.n, t("inv.devices"))}${k("up", tot.up, t("dev.status.up"))}${k("down", tot.down, t("dev.status.down"))}${k("unknown", tot.unknown, t("dev.status.unknown"))}${k("alarm", tot.alarm, t("inv.alarm.open"))}${k("acked", tot.acked, t("inv.alarm.acked"))}${k("", ng, t("inv.groups"))}</div>`;
}

// Übersicht (Nr., Anzahl und Zustand je Gruppe) + je Gruppe eine Tabelle; Zeilenklick öffnet das Gerät
function drawInventory(body) {
  body.innerHTML = "";
  const groups = invGroups();
  if (!DEV.list.length) { body.appendChild(el("div", "muted dev-empty", t("dev.empty"))); return; }
  if (!groups.length) { body.appendChild(el("div", "muted dev-empty", t("dev.nomatch"))); return; }
  const tot = invTotals(groups);
  const kp = el("div");
  kp.innerHTML = invKpiHtml(tot, groups.length);
  body.appendChild(kp.firstChild);
  const st = el("div", "dev-hist-title", t("inv.summary"));
  st.id = "inv-top";
  body.appendChild(st);
  const sum = el("table", "sftp audit-table inv-sum");
  sum.id = "inv-sum";
  sum.innerHTML = `<thead><tr><th class="num">${esc(t("inv.nr"))}</th><th>${esc(t("inv.col.group"))}</th><th class="num">${esc(t("inv.devices"))}</th><th class="inv-bar-col">${esc(t("inv.state"))}</th><th class="num">${esc(t("dev.status.up"))}</th><th class="num">${esc(t("dev.status.down"))}</th><th class="num">${esc(t("dev.status.unknown"))}</th><th class="num">${esc(t("inv.alarm.open"))}</th><th class="num">${esc(t("inv.alarm.acked"))}</th></tr></thead>`;
  const sb = el("tbody");
  groups.forEach((g, i) => {
    const tr = el("tr", "clickable");
    tr.innerHTML = `<td class="num"><span class="inv-no">${i + 1}</span></td><td>${invCrumbHtml(g)}</td><td class="num"><b>${g.devices.length}</b></td><td class="inv-bar-col">${invBarHtml(g)}</td><td class="num">${g.up || ""}</td><td class="num${g.down ? " inv-down" : ""}">${g.down || ""}</td><td class="num">${g.unknown || ""}</td><td class="num${g.alarm ? " inv-alarm" : ""}">${g.alarm || ""}</td><td class="num${g.acked ? " inv-acked" : ""}">${g.acked || ""}</td>`;
    tr.title = t("inv.jump");
    tr.onclick = () => { const s = body.querySelector(`#inv-g-${i}`); if (s) s.scrollIntoView({ behavior: "smooth", block: "start" }); };
    sb.appendChild(tr);
  });
  sum.appendChild(sb);
  const tf = el("tfoot");
  tf.innerHTML = `<tr><th></th><th>${esc(t("inv.total", { n: groups.length }))}</th><th class="num">${tot.n}</th><th class="inv-bar-col">${invBarHtml(tot)}</th><th class="num">${tot.up || ""}</th><th class="num">${tot.down || ""}</th><th class="num">${tot.unknown || ""}</th><th class="num">${tot.alarm || ""}</th><th class="num">${tot.acked || ""}</th></tr>`;
  sum.appendChild(tf);
  body.appendChild(sum);

  const cols = invCols();
  groups.forEach((g, i) => {
    const sec = el("section", "inv-group");
    sec.id = `inv-g-${i}`;
    const h = el("div", "inv-group-head");
    h.innerHTML = `<span class="inv-no">${i + 1}</span><span class="inv-group-name">${invCrumbHtml(g)}</span><span class="dev-count">${g.devices.length}</span>${invBarHtml(g)}`;
    const up = el("button", "btn small icon inv-up");
    up.type = "button";
    up.title = t("inv.top");
    up.setAttribute("aria-label", t("inv.top"));
    up.innerHTML = icon("arrow-up", 14);
    up.onclick = () => body.querySelector("#inv-top")?.scrollIntoView({ behavior: "smooth", block: "start" });
    h.appendChild(up);
    sec.appendChild(h);
    const wrap = el("div", "inv-table-wrap");
    const tb = el("table", "sftp audit-table inv-table");
    tb.innerHTML = `<thead><tr>${cols.map((c) => `<th>${esc(t("inv.col." + c[0]))}</th>`).join("")}</tr></thead>`;
    const tbody = el("tbody");
    for (const d of g.devices) {
      const tr = el("tr", "clickable");
      tr.title = t("inv.open");
      for (const [k, , fn] of cols) {
        const td = el("td", "inv-c-" + k);
        if (k === "status") td.innerHTML = invStatusHtml(d);
        else if (k === "alarm") td.innerHTML = invAlarmHtml(d);
        else td.textContent = fn(d);
        tr.appendChild(td);
      }
      tr.onclick = () => { DEV.view = "device"; DEV.sel = d.id; DEV.tab = "general"; DEV.editing = null; renderDevTree(); renderDevDetail(); };
      tbody.appendChild(tr);
    }
    tb.appendChild(tbody);
    wrap.appendChild(tb);
    sec.appendChild(wrap);
    body.appendChild(sec);
  });
}

// CSV-Feld: Anführungszeichen verdoppeln, Formel-Anfänge entschärfen (CSV-Injection in Excel)
function invCsvField(s) {
  s = String(s ?? "");
  if (/^[=+\-@\t\r]/.test(s)) s = "'" + s;
  return `"${s.replace(/"/g, '""')}"`;
}

function invFileStamp() {
  const d = new Date();
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function exportInventoryCsv() {
  const groups = invGroups();
  const cols = invCols();
  // Nur oberste Ebene: zusätzlich der volle Gruppenpfad, damit in Excel weiter gefiltert werden kann
  const top = INV.depth === "top";
  const lines = [[t("inv.col.group"), ...(top ? [t("inv.col.path")] : []), ...cols.map((c) => t("inv.col." + c[0]))].map(invCsvField).join(";")];
  for (const g of groups) {
    for (const d of g.devices) lines.push([g.label, ...(top ? [invGroupOf(d, "full") || t("dev.nogroup")] : []), ...cols.map((c) => c[2](d))].map(invCsvField).join(";"));
  }
  // BOM, damit Excel UTF-8 (Umlaute) erkennt; CRLF wie von Excel erwartet
  mxSaveBlob(`av-pilot-${t("inv.file")}-${invFileStamp()}.csv`, "\ufeff" + lines.join("\r\n") + "\r\n", "text/csv;charset=utf-8");
}

// Drucken/PDF (DIN A4 hoch, Projektvorgabe): 1. Deckblatt (Logo, Titel, Stand, Kennzahlen; ohne Kopf/Fuß),
// 2. Verzeichnisse am Anfang: Gruppen-Übersicht (Nr., Anzahl, Zustand) und Geräteverzeichnis A–Z (Gruppen-Nr.),
// 3. je Gruppe ein Abschnitt (Nr. + Pfad). Ab Seite 2 Logo + Titel oben, Seitenzahl unten (CSS-Randboxen).
// @media print blendet alles andere aus.
function printInventory() {
  const groups = invGroups();
  const cols = invCols();
  const tot = invTotals(groups);
  document.getElementById("inv-print")?.remove();
  document.getElementById("inv-print-page")?.remove();
  const p = el("div");
  p.id = "inv-print";
  p.lang = LANG; // Silbentrennung im Druck (hyphens: auto) in der Oberflächensprache
  const logo = new URL(u("icon.svg"), location.href).href;
  const when = new Date().toLocaleString(uiLocale());
  const filt = [];
  if (INV.group) filt.push(`${t("inv.col.group")}: ${INV.group === "\u0000" ? t("dev.nogroup") : INV.group}`);
  if (INV.q.trim()) filt.push(`${t("inv.filter")}: ${INV.q.trim()}`);
  if (INV.depth === "top") filt.push(t("inv.depth.top"));
  // 1. Deckblatt
  let h = `<section class="inv-p-cover"><img class="inv-p-logo" src="${esc(logo)}" alt=""><div class="inv-p-brand">AV Pilot</div>`;
  h += `<h1>${esc(t("inv.title"))}</h1><p class="inv-p-sub">${esc(t("inv.subtitle.print"))}</p>`;
  h += `<p class="inv-p-when">${esc(t("inv.print.meta", { t: when, n: tot.n, g: groups.length }))}</p>`;
  if (filt.length) h += `<p class="inv-p-filter">${esc(filt.join(" · "))}</p>`;
  h += invKpiHtml(tot, groups.length);
  h += `<div class="inv-p-coverbar">${invBarHtml(tot)}</div>`;
  h += `<ol class="inv-p-toc"><li>${esc(t("inv.summary"))}</li><li>${esc(t("inv.index"))}</li><li>${esc(t("inv.details"))}</li></ol></section>`;
  // 2a. Gruppen-Übersicht
  h += `<section class="inv-p-start"><h2 class="inv-p-sec"><span class="inv-p-secno">1</span>${esc(t("inv.summary"))}</h2><table class="inv-p-sum"><thead><tr><th>${esc(t("inv.nr"))}</th><th>${esc(t("inv.col.group"))}</th><th>${esc(t("inv.devices"))}</th><th>${esc(t("inv.state"))}</th><th>${esc(t("dev.status.down"))}</th><th>${esc(t("inv.alarm.open"))}</th><th>${esc(t("inv.alarm.acked"))}</th></tr></thead><tbody>`;
  groups.forEach((g, i) => { h += `<tr><td class="c"><span class="inv-no">${i + 1}</span></td><td>${invCrumbHtml(g)}</td><td class="c"><b>${g.devices.length}</b></td><td>${invBarHtml(g)}</td><td class="c${g.down ? " inv-down" : ""}">${g.down || "–"}</td><td class="c${g.alarm ? " inv-alarm" : ""}">${g.alarm || "–"}</td><td class="c${g.acked ? " inv-acked" : ""}">${g.acked || "–"}</td></tr>`; });
  h += `</tbody><tfoot><tr><th></th><th>${esc(t("inv.total", { n: groups.length }))}</th><th class="c">${tot.n}</th><th>${invBarHtml(tot)}</th><th class="c">${tot.down || "–"}</th><th class="c">${tot.alarm || "–"}</th><th class="c">${tot.acked || "–"}</th></tr></tfoot></table></section>`;
  // 2b. Geräteverzeichnis A–Z: Name → Adresse, Gruppen-Nr.
  const idx = [];
  groups.forEach((g, i) => g.devices.forEach((d) => idx.push([d.name || d.host || "", d.host || "", i + 1, devStatus(d)])));
  idx.sort((a, b) => a[0].localeCompare(b[0], uiLocale(), { numeric: true, sensitivity: "base" }));
  h += `<section class="inv-p-index"><h2 class="inv-p-sec"><span class="inv-p-secno">2</span>${esc(t("inv.index"))}</h2><p class="inv-p-meta">${esc(t("inv.index.hint"))}</p><div class="inv-p-idx">`;
  let letter = null;
  for (const [n, host, no, st] of idx) {
    const L = (n.trim()[0] || "#").toLocaleUpperCase(uiLocale());
    const key = /\p{L}/u.test(L) ? L : "#";
    if (key !== letter) { letter = key; h += `<div class="inv-p-letter">${esc(key)}</div>`; }
    h += `<div class="inv-p-entry"><span class="n">${st === "down" ? `<span class="inv-down" title="${esc(t("dev.status.down"))}">✕ </span>` : ""}${esc(n)}</span><span class="h">${esc(host)}</span><span class="inv-no">${no}</span></div>`;
  }
  h += "</div></section>";
  // 3. Geräte je Gruppe
  h += `<section class="inv-p-details"><h2 class="inv-p-sec"><span class="inv-p-secno">3</span>${esc(t("inv.details"))}</h2>`;
  groups.forEach((g, i) => {
    h += `<section class="inv-p-group"><h2><span class="inv-no">${i + 1}</span><span class="inv-p-gname">${invCrumbHtml(g)}</span><span class="inv-p-gcount">${g.devices.length} ${esc(t("inv.devices"))}${g.down ? ` · <span class="inv-down">${g.down} ${esc(t("dev.status.down"))}</span>` : ""}</span></h2>`;
    h += `<table><thead><tr>${cols.map((c) => `<th>${esc(t("inv.col." + c[0]))}</th>`).join("")}</tr></thead><tbody>`;
    for (const d of g.devices) h += `<tr>${cols.map((c) => `<td class="inv-c-${c[0]}">${c[0] === "status" ? invStatusHtml(d) : esc(c[2](d))}</td>`).join("")}</tr>`;
    h += "</tbody></table></section>";
  });
  h += "</section>";
  p.innerHTML = h;
  // Kopf/Fuß ab Seite 2 (CSS-Randboxen; Texte lokalisiert, daher hier gesetzt); Deckblatt (:first) ohne
  const ps = document.createElement("style");
  ps.id = "inv-print-page";
  const q = (x) => JSON.stringify(String(x));
  const box = "font: 7.5pt system-ui, sans-serif; color: #555;";
  ps.textContent = `@media print {
@page { @top-left { content: url(${q(INV_PRINT_LOGO)}); vertical-align: middle; }
  @top-center { content: ${q(`AV Pilot · ${t("inv.title")}`)}; ${box} text-align: left; }
  @top-right { content: ${q(when)}; ${box} }
  @bottom-right { content: ${q(t("inv.page"))} " " counter(page) " / " counter(pages); ${box} } }
@page :first { @top-left { content: none; background: none; } @top-center { content: none; } @top-right { content: none; } @bottom-right { content: none; } } }`;
  document.head.appendChild(ps);
  document.body.appendChild(p);
  document.body.classList.add("printing-inv");
  const done = () => { document.body.classList.remove("printing-inv"); p.remove(); ps.remove(); window.removeEventListener("afterprint", done); };
  window.addEventListener("afterprint", done);
  // Logo laden lassen, bevor der Druckdialog die Seite festhält
  const img = p.querySelector(".inv-p-logo");
  let printed = false;
  const go = () => { if (printed) return; printed = true; window.print(); };
  if (img && !img.complete) { img.onload = img.onerror = go; setTimeout(go, 1500); } else go();
}

function renderTrapView(pane) {
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("bell", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("trap.title")));
  ht.appendChild(el("div", "muted", t("trap.subtitle")));
  head.appendChild(ht);
  pane.appendChild(head);
  const bar = el("div", "archive-actions");
  const bRef = iconButton("btn small with-icon", "refresh-cw", t("dev.refresh"), t("dev.refresh"));
  const list = el("div", "dev-tab-body");
  bRef.onclick = () => renderTrapList(list, null);
  const bClr = iconButton("btn small danger with-icon", "trash-2", t("trap.clear.title"), t("trap.clear"));
  bClr.onclick = async () => {
    if (!(await uiConfirm(t("trap.clear.confirm"), { danger: true }))) return;
    try {
      await api("/api/snmp/traps", { method: "DELETE" });
      renderTrapList(list, null);
    } catch (e) {
      toast(e.message, "error");
    }
  };
  bar.appendChild(bRef);
  if (!DEV.ro) {
    bar.appendChild(bClr);
    const bSet = iconButton("btn small with-icon", "settings-2", t("dev.settings.title"), t("trap.settings.btn"));
    bSet.id = "btn-trap-settings";
    bSet.onclick = () => { DEV.view = "settings"; DEV.clear = new Set(); renderDevDetail(); };
    bar.appendChild(bSet);
  }
  pane.appendChild(bar);
  const rc = DEV.info.mail_recipients || [];
  if (rc.length) {
    const ml = el("div", "dev-mail-rcpt");
    ml.innerHTML = icon("mail", 15) + `<span>${esc(t("mail.notify_to"))} <b>${esc(rc.join(", "))}</b></span>`;
    pane.appendChild(ml);
  }
  pane.appendChild(list);
  renderTrapList(list, null);
}

function renderTrapSettings(pane) {
  const head = el("div", "dev-head");
  const big = el("div", "dev-head-icon");
  big.innerHTML = icon("settings-2", 28);
  head.appendChild(big);
  const ht = el("div", "dev-head-text");
  ht.appendChild(el("div", "dev-head-name", t("trap.settings")));
  const ls = (DEV.info.trap_listeners || []).map((l) => "udp/" + l).join(", ");
  ht.appendChild(el("div", "muted", ls ? t("trap.listening", { a: ls }) : t("trap.notlistening")));
  head.appendChild(ht);
  pane.appendChild(head);
  const nav = el("div", "archive-actions");
  const bBack = iconButton("btn small with-icon", "arrow-left", t("trap.back"), t("trap.back"));
  bBack.id = "btn-trap-back";
  bBack.onclick = () => { DEV.view = "traps"; renderDevDetail(); };
  nav.appendChild(bBack);
  pane.appendChild(nav);
  if (DEV.info.trap_error) pane.appendChild(el("div", "err", DEV.info.trap_error));
  const f = el("div", "dev-form");
  // Empfang: welche Traps angenommen und gespeichert werden
  f.appendChild(el("div", "dev-hist-title dev-mail-sub", t("trap.recv.title")));
  const grid = el("div", "form-grid");
  grid.appendChild(secretField("ts-community", t("trap.community"), DEV.info.has_trap_community, t("trap.community.hint")));
  f.appendChild(grid);
  const l = el("label", "radio full");
  const c = el("input");
  c.type = "checkbox";
  c.id = "ts-unverified";
  c.checked = !!DEV.settings.accept_unverified_traps;
  l.appendChild(c);
  l.appendChild(el("span", "", " " + t("trap.accept_unverified")));
  f.appendChild(l);
  f.appendChild(el("p", "form-hint", t("trap.accept_unverified.hint")));
  const days = DEV.info.trap_retention_days;
  if (days != null) f.appendChild(el("p", "form-hint", days > 0 ? t("trap.retention", { n: days }) : t("trap.retention.none")));
  const how = el("details", "dev-how");
  how.innerHTML = `<summary>${esc(t("trap.howto.title"))}</summary>` + t("trap.howto.html");
  f.appendChild(how);
  f.appendChild(trapMailForm());
  const bar = el("div", "archive-actions");
  const b = iconButton("btn primary with-icon", "check", t("common.save"), t("common.save"));
  b.id = "btn-trap-save";
  b.onclick = async () => {
    const body = { accept_unverified_traps: $("#ts-unverified").checked, mail: readTrapMailForm() };
    if (DEV.clear.has("ts-community")) body.trap_community = "";
    else if ($("#ts-community").value) body.trap_community = $("#ts-community").value;
    try {
      await api("/api/snmp/settings", { method: "PUT", json: body });
      DEV.clear = new Set();
      toast(t("dev.saved"));
      await loadDevices();
    } catch (e) {
      toast(e.message, "error");
    }
  };
  bar.appendChild(b);
  f.appendChild(bar);
  pane.appendChild(f);
}

// E-Mail-Benachrichtigung bei Traps (nur Admins): Empfänger, Filter, Drosselung
function trapMailForm() {
  const m = (DEV.settings && DEV.settings.mail) || {};
  const box = el("div", "dev-mail");
  box.appendChild(el("div", "dev-hist-title", t("mail.title")));
  const le = el("label", "radio full");
  const ce = el("input");
  ce.type = "checkbox";
  ce.id = "tm-enabled";
  ce.checked = !!m.enabled;
  le.appendChild(ce);
  le.appendChild(el("span", "", " " + t("mail.enabled")));
  box.appendChild(le);
  // Versandweg: E-Mail-Server ist eine allgemeine Einstellung unter Sicherheit
  const srv = el("div", "dev-mail-server");
  const conf = DEV.info.smtp_configured;
  srv.innerHTML = icon(conf ? "mail" : "triangle-alert", 15) + `<span id="tm-server">${esc(conf ? t("mail.via", { s: `${m.host}:${m.port}`, f: m.from }) : t("mail.noserver"))}</span>`;
  const bs = iconButton("btn small with-icon", "settings-2", t("mail.server.btn"), t("mail.server.btn"));
  bs.type = "button";
  bs.id = "btn-tm-server";
  bs.onclick = openSmtpSettings;
  srv.appendChild(bs);
  srv.classList.toggle("warn", !conf);
  box.appendChild(srv);
  box.appendChild(field(t("mail.recipients"), inp("tm-rcpt", (m.recipients || []).join(", "), "text", { placeholder: "technik@example.org, noc@example.org" }), t("mail.recipients.hint")));
  // Filter und Drosselung
  box.appendChild(el("div", "dev-hist-title dev-mail-sub", t("mail.filter")));
  const lv = el("label", "radio full");
  const cv = el("input");
  cv.type = "checkbox";
  cv.id = "tm-verified";
  cv.checked = m.only_verified !== false;
  lv.appendChild(cv);
  lv.appendChild(el("span", "", " " + t("mail.only_verified")));
  box.appendChild(lv);
  const g2 = el("div", "form-grid");
  g2.appendChild(field(t("mail.match"), inp("tm-match", m.match_traps || "", "text", { placeholder: "linkDown, coldStart, 1.3.6.1.4.1" }), t("mail.match.hint")));
  g2.appendChild(field(t("mail.exclude"), inp("tm-exclude", m.exclude_traps || "", "text", { placeholder: "authenticationFailure" })));
  g2.appendChild(field(t("mail.throttle"), inp("tm-throttle", m.throttle_minutes ?? 5, "number", { min: 0, max: 1440 }), t("mail.throttle.hint")));
  g2.appendChild(field(t("mail.maxhour"), inp("tm-maxhour", m.max_per_hour ?? 20, "number", { min: 0, max: 1000 }), t("mail.maxhour.hint")));
  box.appendChild(g2);
  // Geräteauswahl (leer = alle)
  const devs = el("div", "dev-mail-devs");
  devs.appendChild(el("span", "", t("mail.devices")));
  const chosen = new Set(m.devices || []);
  const list = el("div", "dev-mail-devlist");
  for (const d of [...DEV.list].sort((a, b) => a.name.localeCompare(b.name))) {
    const l = el("label", "radio");
    const c = el("input");
    c.type = "checkbox";
    c.className = "tm-dev";
    c.value = d.id;
    c.checked = chosen.has(d.id);
    l.appendChild(c);
    l.appendChild(el("span", "", ` ${d.name} (${d.host})`));
    list.appendChild(l);
  }
  if (!DEV.list.length) list.appendChild(el("span", "muted small", t("dev.empty")));
  devs.appendChild(list);
  devs.appendChild(el("span", "form-hint", t("mail.devices.hint")));
  box.appendChild(devs);
  // Status + Test
  const st = DEV.info.mail_status || {};
  const stl = el("div", "muted small dev-mail-status");
  const parts = [];
  if (st.last_sent) parts.push(t("mail.last_sent", { t: fmtTime(st.last_sent) }));
  if (st.sent_total) parts.push(t("mail.sent_total", { n: st.sent_total }));
  if (st.suppressed_total) parts.push(t("mail.suppressed_total", { n: st.suppressed_total }));
  stl.textContent = parts.join(" · ");
  box.appendChild(stl);
  if (st.last_error) box.appendChild(el("div", "err", t("mail.last_error", { t: fmtTime(st.last_error_at), e: st.last_error })));
  const bt = iconButton("btn with-icon", "send", t("mail.test.title"), t("mail.test"));
  bt.type = "button";
  bt.onclick = async () => {
    bt.disabled = true;
    try {
      await api("/api/snmp/mail/test", { method: "POST" });
      toast(t("mail.test.ok"), "ok");
    } catch (e) {
      toast(e.message, "error");
    } finally {
      bt.disabled = false;
    }
  };
  const tb = el("div", "archive-actions");
  tb.appendChild(bt);
  tb.appendChild(el("span", "form-hint", t("mail.test.hint")));
  box.appendChild(tb);
  return box;
}

// Nur Trap-bezogene Felder; der E-Mail-Server wird unter Sicherheit gepflegt.
function readTrapMailForm() {
  return {
    enabled: $("#tm-enabled").checked,
    recipients: $("#tm-rcpt").value.split(/[,;\s]+/).map((x) => x.trim()).filter(Boolean),
    only_verified: $("#tm-verified").checked,
    devices: [...document.querySelectorAll(".tm-dev:checked")].map((c) => c.value),
    match_traps: $("#tm-match").value.trim(),
    exclude_traps: $("#tm-exclude").value.trim(),
    throttle_minutes: Math.max(0, Number($("#tm-throttle").value) || 0),
    max_per_hour: Math.max(0, Number($("#tm-maxhour").value) || 0),
  };
}

// ---------------------------------------------------------------------------
// Makro-/Skript-Bibliothek (Multi-Exec, Bibliotheks-Dialog, Terminal)
// Einträge = /api/snippets (kind macro|script, category = Ordnerpfad "A/B").
// ---------------------------------------------------------------------------
const MX = {
  loaded: null, // in Multi-Exec geladener Eintrag (id)
  sel: "", // gewählter Ordner (Ziel für Import/Neu)
  open: new Set(JSON.parse(localStorage.getItem("avpilot_macro_open") || "[]")),
  extra: new Set(JSON.parse(localStorage.getItem("avpilot_macro_folders") || "[]")), // leere Ordner (nur lokal)
  editing: null, // Eintrag im Editor (null = neu)
  folderAction: null,
  varVals: {},
};
const MX_BUILTIN = ["host", "username", "port"];
// {NAME}, aber nicht ${NAME} (Shell-Variablen in Skripten bleiben unangetastet)
const MX_VAR_RE = /(^|[^$])\{([A-Za-z_][A-Za-z0-9_]{0,31})\}/g;

function mxSaveUi() {
  localStorage.setItem("avpilot_macro_open", JSON.stringify([...MX.open]));
  localStorage.setItem("avpilot_macro_folders", JSON.stringify([...MX.extra]));
}

async function reloadSnippets() {
  try { S.snippets = await api("/api/snippets"); } catch (e) { toast(e.message, "error"); }
  // Lokale Leer-Ordner aufräumen, sobald sie Einträge haben
  for (const f of [...MX.extra]) if (S.snippets.some((s) => (s.category || "") === f)) MX.extra.delete(f);
  mxSaveUi();
  refreshMacroLibs();
}

function mxNormFolder(p) {
  return String(p || "").split(/[\/\\]/).map((x) => x.trim().replace(/\s+/g, " ")).filter(Boolean).join("/");
}

function mxAllFolders() {
  const set = new Set();
  const add = (p) => { const parts = p.split("/"); for (let i = 1; i <= parts.length; i++) set.add(parts.slice(0, i).join("/")); };
  for (const s of S.snippets) if (s.category) add(s.category);
  for (const f of MX.extra) add(f);
  return [...set].sort((a, b) => a.localeCompare(b));
}

function mxInFolder(cat, folder) {
  return cat === folder || cat.startsWith(folder + "/");
}

// Baum: { name, path, folders: Map, items: [] }
function mxBuildTree(items) {
  const root = { name: "", path: "", folders: new Map(), items: [] };
  const node = (path) => {
    let n = root;
    if (!path) return n;
    let acc = "";
    for (const part of path.split("/")) {
      acc = acc ? acc + "/" + part : part;
      if (!n.folders.has(part)) n.folders.set(part, { name: part, path: acc, folders: new Map(), items: [] });
      n = n.folders.get(part);
    }
    return n;
  };
  for (const f of mxAllFolders()) node(f);
  for (const s of items) node(s.category || "").items.push(s);
  return root;
}

function mxCount(n) {
  let c = n.items.length;
  for (const f of n.folders.values()) c += mxCount(f);
  return c;
}

function mxMatches(s, words) {
  if (!words.length) return true;
  const hay = `${s.name} ${s.category || ""} ${s.description || ""} ${s.commands.join(" ")}`.toLowerCase();
  return words.every((w) => hay.includes(w));
}

function mxKindIcon(s) { return s.kind === "script" ? "file-code" : "square-code"; }

// Bibliothek in einen Container zeichnen. opts.mode: "multi" (Klick lädt in Multi-Exec) | "manage" (Klick bearbeitet)
function renderMacroLib(container, opts) {
  if (opts) container._mx = opts;
  opts = container._mx || { mode: "manage" };
  const prevQ = container.querySelector(".mx-search") ? container.querySelector(".mx-search").value : "";
  container.innerHTML = "";
  const head = el("div", "mx-lib-head");
  const ttl = el("span", "mx-lib-title", t("mx.lib"));
  ttl.id = opts.mode === "multi" ? "mx-lib-lbl" : "";
  head.appendChild(ttl);
  const mk = (icn, key, fn) => { const b = iconEl("button", "btn small icon", icn); b.title = t(key); b.setAttribute("aria-label", t(key)); b.onclick = fn; return b; };
  head.append(
    mk("file-plus", "mx.new.title", () => openMacroEditor(null, { category: MX.sel })),
    mk("folder-plus", "mx.newfolder.title", () => openMacroFolderDialog("new", MX.sel)),
    mk("upload", "mx.import.title", () => mxPickImport()),
    mk("download", "mx.exportall.title", () => mxExport({ folder: "" }, "json")),
  );
  container.appendChild(head);
  const search = el("input", "mx-search");
  search.type = "search";
  search.placeholder = t("mx.search");
  search.title = t("mx.search");
  search.value = prevQ;
  search.oninput = () => drawTree();
  container.appendChild(search);
  const tree = el("div", "mx-tree");
  tree.setAttribute("role", "tree");
  container.appendChild(tree);
  const hint = el("div", "mx-sel-hint");
  container.appendChild(hint);

  function drawTree() {
    tree.innerHTML = "";
    const words = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const items = S.snippets.filter((s) => mxMatches(s, words)).sort((a, b) => a.name.localeCompare(b.name));
    const root = mxBuildTree(items);
    // Wurzel als Ablagefläche (Drag & Drop auf oberste Ebene)
    tree.ondragover = (e) => { if (e.target === tree) { e.preventDefault(); tree.classList.add("drop"); } };
    tree.ondragleave = () => tree.classList.remove("drop");
    tree.ondrop = (e) => { tree.classList.remove("drop"); if (e.target === tree) { e.preventDefault(); mxDrop(e, ""); } };
    if (!S.snippets.length && !MX.extra.size) {
      tree.appendChild(el("div", "empty-hint", t("mx.empty")));
    } else if (words.length && !items.length) {
      tree.appendChild(el("div", "empty-hint", t("mx.nomatch")));
    }
    drawNode(root, tree, 0, words);
    hint.textContent = MX.sel ? t("mx.sel", { folder: MX.sel }) : "";
  }

  function drawNode(n, wrap, depth, words) {
    const folders = [...n.folders.values()].sort((a, b) => a.name.localeCompare(b.name));
    for (const f of folders) {
      const cnt = mxCount(f);
      if (words.length && !cnt) continue;
      const open = words.length > 0 || MX.open.has(f.path);
      const row = el("div", "mx-folder" + (MX.sel === f.path ? " sel" : ""));
      row.setAttribute("role", "treeitem");
      row.setAttribute("aria-expanded", String(open));
      row.style.paddingLeft = 6 + depth * 16 + "px";
      row.draggable = true;
      row.title = t("mx.folder.rowtitle");
      row.innerHTML = `${inlineIcon(open ? "chevron-down" : "chevron-right")}${inlineIcon(open ? "folder-open" : "folder")}<span class="mx-name">${esc(f.name)}</span><span class="mx-cnt">${cnt}</span>`;
      const acts = el("span", "mx-acts");
      const a = (icn, key, fn, cls = "") => { const b = iconEl("button", "btn tiny icon " + cls, icn, 14); b.title = t(key); b.setAttribute("aria-label", t(key)); b.onclick = (e) => { e.stopPropagation(); fn(); }; acts.appendChild(b); };
      a("file-plus", "mx.newin.title", () => openMacroEditor(null, { category: f.path }));
      a("pencil", "mx.renamefolder.title", () => openMacroFolderDialog("rename", f.path));
      a("download", "mx.exportfolder.title", () => mxExport({ folder: f.path }, "json"));
      a("trash-2", "mx.delfolder.title", () => mxDeleteFolder(f.path, cnt), "danger");
      row.appendChild(acts);
      row.onclick = () => {
        if (MX.open.has(f.path) && MX.sel === f.path) MX.open.delete(f.path); else MX.open.add(f.path);
        MX.sel = f.path;
        mxSaveUi();
        refreshMacroLibs();
      };
      row.ondragstart = (e) => { e.dataTransfer.setData("text/x-mx-folder", f.path); e.dataTransfer.effectAllowed = "move"; };
      row.ondragover = (e) => { e.preventDefault(); row.classList.add("drop"); };
      row.ondragleave = () => row.classList.remove("drop");
      row.ondrop = (e) => { e.preventDefault(); e.stopPropagation(); row.classList.remove("drop"); mxDrop(e, f.path); };
      wrap.appendChild(row);
      if (open) drawNode(f, wrap, depth + 1, words);
    }
    for (const s of n.items) {
      const row = el("div", "mx-item" + (opts.mode === "multi" && MX.loaded === s.id ? " sel" : ""));
      row.setAttribute("role", "treeitem");
      row.style.paddingLeft = 6 + depth * 16 + 18 + "px";
      row.draggable = !!s.editable;
      const badges = [];
      if (s.kind === "script") badges.push(`<span class="mx-badge">${esc(t("mx.kind.script"))}</span>`);
      if (s.shared) badges.push(`<span class="mx-badge" title="${esc(t("mx.shared.badge"))}">${inlineIcon("share-2", 12)}</span>`);
      if (!s.editable) badges.push(`<span class="mx-badge" title="${esc(t("mx.readonly", { owner: s.owner || "-" }))}">${inlineIcon("lock", 12)}</span>`);
      if ((s.variables || []).length) badges.push(`<span class="mx-badge" title="${esc(t("mx.hasvars"))}">{…}</span>`);
      row.innerHTML = `${inlineIcon(mxKindIcon(s))}<span class="mx-name">${esc(s.name)}</span>${badges.join("")}`;
      row.title = (s.description ? s.description + "\n\n" : "") + s.commands.slice(0, 8).join("\n") + (s.commands.length > 8 ? "\n…" : "");
      const acts = el("span", "mx-acts");
      const a = (icn, key, fn, cls = "") => { const b = iconEl("button", "btn tiny icon " + cls, icn, 14); b.title = t(key); b.setAttribute("aria-label", t(key)); b.onclick = (e) => { e.stopPropagation(); fn(e); }; acts.appendChild(b); };
      if (opts.mode === "multi") a("corner-down-left", "mx.load.title", () => mxLoadIntoMulti(s));
      a(s.editable ? "pencil" : "eye", s.editable ? "mx.edit.title" : "mx.view.title", () => openMacroEditor(s));
      a("copy", "mx.dup.title", () => mxDuplicate(s));
      a("download", "mx.export.title", (e) => mxExportMenu(e.currentTarget, s));
      if (s.editable) a("trash-2", "mx.del.title", () => mxDelete(s), "danger");
      row.appendChild(acts);
      row.onclick = () => (opts.mode === "multi" ? mxLoadIntoMulti(s) : openMacroEditor(s));
      row.ondragstart = (e) => { e.dataTransfer.setData("text/x-mx-item", s.id); e.dataTransfer.effectAllowed = "move"; };
      wrap.appendChild(row);
    }
  }
  drawTree();
}

function refreshMacroLibs() {
  // Die Bibliothek lebt nur noch in Makros, Skripte & Multi-Exec (ein Menüpunkt seit v1.58.1)
  const c = $("#mx-lib");
  if (c && c._mx) renderMacroLib(c);
  const fl = $("#macro-folders");
  if (fl) { fl.innerHTML = ""; for (const f of mxAllFolders()) { const o = el("option"); o.value = f; fl.appendChild(o); } }
}

async function mxDrop(e, target) {
  const id = e.dataTransfer.getData("text/x-mx-item");
  const folder = e.dataTransfer.getData("text/x-mx-folder");
  try {
    if (id) {
      const s = S.snippets.find((x) => x.id === id);
      if (!s || (s.category || "") === target) return;
      await api(`/api/snippets/${id}`, { method: "PUT", json: Object.assign({}, s, { category: target }) });
      toast(t("mx.moved", { name: s.name, folder: target || t("mx.root") }));
    } else if (folder) {
      const name = folder.split("/").pop();
      const to = target ? target + "/" + name : name;
      if (to === folder || mxInFolder(target, folder)) return;
      await mxRenameFolder(folder, to);
      return;
    } else return;
    await reloadSnippets();
  } catch (err) { toast(err.message, "error"); }
}

// ---- Editor ----
function mxKindHint(kind) { return t(kind === "script" ? "mx.kind.script.hint" : "mx.kind.macro.hint"); }

function mxVarsToText(vars) { return (vars || []).map((v) => `${v.name}=${v.default || ""}`).join("\n"); }
function mxTextToVars(txt) {
  return txt.split("\n").map((l) => l.trim()).filter(Boolean).map((l) => {
    const i = l.indexOf("=");
    return i < 0 ? { name: l, default: "" } : { name: l.slice(0, i).trim(), default: l.slice(i + 1).trim() };
  });
}

async function openMacroEditor(s, preset = {}) {
  MX.editing = s ? s.id : null;
  const ro = s && !s.editable;
  const src = s || Object.assign({ name: "", category: "", kind: "macro", description: "", commands: [], variables: [], shared: false, allowed_groups: [] }, preset);
  $("#macro-title").textContent = ro ? t("mx.view") : s ? t("mx.edit") : t("mx.new");
  $("#macro-name").value = src.name || "";
  $("#macro-folder").value = src.category || "";
  $("#macro-kind").value = src.kind || "macro";
  $("#macro-desc").value = src.description || "";
  $("#macro-cmds").value = (src.commands || []).join("\n");
  $("#macro-vars").value = mxVarsToText(src.variables);
  $("#macro-shared").checked = !!src.shared;
  $("#macro-kind-hint").textContent = mxKindHint($("#macro-kind").value);
  $("#macro-owner").textContent = s && s.owner ? t("mx.owner", { owner: s.owner }) : "";
  document.querySelectorAll("#modal-macro input, #modal-macro textarea, #modal-macro select").forEach((x) => (x.disabled = ro));
  $("#btn-macro-save").classList.toggle("hidden", ro);
  // Freigabe auf Benutzergruppen einschränken: nur Admins (wie bei Verbindungen)
  const gw = $("#macro-groups-wrap");
  gw.classList.toggle("hidden", !S.isAdmin);
  if (S.isAdmin) {
    const picker = $("#macro-groups");
    picker.innerHTML = "";
    let groups = [];
    try { groups = await api("/api/user-groups"); } catch (_) {}
    for (const g of groups) {
      const lbl = el("label", "radio group-check");
      const cb = el("input");
      cb.type = "checkbox"; cb.value = g.id; cb.disabled = ro;
      cb.checked = (src.allowed_groups || []).includes(g.id);
      lbl.append(cb, document.createTextNode(" " + g.name));
      picker.appendChild(lbl);
    }
    gw.classList.toggle("dim", !$("#macro-shared").checked);
  }
  refreshMacroLibs();
  $("#modal-macro").classList.remove("hidden");
  setTimeout(() => $("#macro-name").focus(), 30);
}

async function saveMacroEditor() {
  const old = MX.editing ? S.snippets.find((x) => x.id === MX.editing) : null;
  const body = {
    id: MX.editing || "",
    name: $("#macro-name").value.trim(),
    category: mxNormFolder($("#macro-folder").value),
    kind: $("#macro-kind").value,
    description: $("#macro-desc").value.trim(),
    commands: $("#macro-cmds").value.split("\n"),
    variables: mxTextToVars($("#macro-vars").value),
    shared: $("#macro-shared").checked,
    allowed_groups: S.isAdmin
      ? [...document.querySelectorAll("#macro-groups input:checked")].map((c) => c.value)
      : (old && old.allowed_groups) || [],
  };
  if (!body.name) { toast(t("mx.err.name"), "error"); return; }
  try {
    const r = MX.editing
      ? await api(`/api/snippets/${MX.editing}`, { method: "PUT", json: body })
      : await api("/api/snippets", { method: "POST", json: body });
    $("#modal-macro").classList.add("hidden");
    if (body.category) { MX.open.add(body.category.split("/")[0]); for (let p = body.category; p; p = p.includes("/") ? p.slice(0, p.lastIndexOf("/")) : "") MX.open.add(p); }
    await reloadSnippets();
    // In Multi-Exec geladen? Dann den gespeicherten Stand anzeigen
    if (MX.loadIntoMultiAfterSave || MX.loaded === r.id) { MX.loadIntoMultiAfterSave = false; mxLoadIntoMulti(r); }
    toast(t("toast.saved.snippet"));
  } catch (e) { toast(t("toast.error.prefix.save") + e.message, "error"); }
}

async function mxDelete(s) {
  if (!(await uiConfirm(t("snip.delete.confirm", { name: s.name }), { danger: true }))) return;
  try {
    await api(`/api/snippets/${s.id}`, { method: "DELETE" });
    if (MX.loaded === s.id) { MX.loaded = null; mxShowCurrent(); }
    await reloadSnippets();
  } catch (e) { toast(e.message, "error"); }
}

async function mxDuplicate(s) {
  const body = Object.assign({}, s, { id: "", name: t("mx.copyname", { name: s.name }), shared: false, allowed_groups: [] });
  try {
    const r = await api("/api/snippets", { method: "POST", json: body });
    await reloadSnippets();
    openMacroEditor(S.snippets.find((x) => x.id === r.id) || r);
  } catch (e) { toast(e.message, "error"); }
}

// ---- Ordner ----
function openMacroFolderDialog(action, path) {
  MX.folderAction = { action, path };
  $("#macro-folder-title").textContent = t(action === "new" ? "mx.newfolder" : "mx.renamefolder");
  $("#macro-folder-path").value = action === "new" ? (path ? path + "/" : "") : path;
  $("#macro-folder-hint").textContent = t(action === "new" ? "mx.newfolder.hint" : "mx.renamefolder.hint");
  refreshMacroLibs();
  $("#modal-macro-folder").classList.remove("hidden");
  setTimeout(() => { const i = $("#macro-folder-path"); i.focus(); i.setSelectionRange(i.value.length, i.value.length); }, 30);
}

async function saveMacroFolderDialog() {
  const fa = MX.folderAction;
  const to = mxNormFolder($("#macro-folder-path").value);
  if (!fa) return;
  if (fa.action === "new") {
    if (!to) { toast(t("mx.err.folder"), "error"); return; }
    MX.extra.add(to);
    for (let p = to; p; p = p.includes("/") ? p.slice(0, p.lastIndexOf("/")) : "") MX.open.add(p);
    MX.sel = to;
    mxSaveUi();
    $("#modal-macro-folder").classList.add("hidden");
    refreshMacroLibs();
    return;
  }
  $("#modal-macro-folder").classList.add("hidden");
  if (to !== fa.path) await mxRenameFolder(fa.path, to);
}

async function mxRenameFolder(from, to) {
  try {
    const r = await api("/api/snippets/folders", { method: "POST", json: { action: "rename", path: from, to } });
    // lokale Leer-Ordner und Aufklapp-Zustand mitnehmen
    const mv = (set) => { for (const p of [...set]) if (mxInFolder(p, from)) { set.delete(p); const n = to + p.slice(from.length); if (n) set.add(n.replace(/^\//, "")); } };
    mv(MX.extra); mv(MX.open);
    if (mxInFolder(MX.sel, from)) MX.sel = (to + MX.sel.slice(from.length)).replace(/^\//, "");
    mxSaveUi();
    await reloadSnippets();
    toast(r.skipped ? t("mx.folder.renamed.skip", { n: r.changed, s: r.skipped }) : t("mx.folder.renamed", { n: r.changed }));
  } catch (e) { toast(e.message, "error"); }
}

async function mxDeleteFolder(path, cnt) {
  if (cnt && !(await uiConfirm(t("mx.delfolder.confirm", { folder: path, n: cnt }), { danger: true }))) return;
  for (const p of [...MX.extra]) if (mxInFolder(p, path)) MX.extra.delete(p);
  if (mxInFolder(MX.sel, path)) MX.sel = "";
  mxSaveUi();
  if (!cnt) { refreshMacroLibs(); return; }
  try {
    const r = await api("/api/snippets/folders", { method: "POST", json: { action: "delete", path } });
    await reloadSnippets();
    toast(r.skipped ? t("mx.folder.deleted.skip", { n: r.changed, s: r.skipped }) : t("mx.folder.deleted", { n: r.changed }));
  } catch (e) { toast(e.message, "error"); }
}

// ---- Import / Export ----
function mxPickImport() {
  const inp = el("input");
  inp.type = "file";
  inp.multiple = true;
  inp.onchange = () => mxImportFiles([...inp.files]);
  inp.click();
}

async function mxImportFiles(files) {
  let n = 0;
  const errs = [];
  for (const f of files) {
    if (f.size > 1024 * 1024) { errs.push(`${f.name}: ${t("mx.err.size")}`); continue; }
    try {
      const content = await f.text();
      const r = await api("/api/snippets/import", { method: "POST", json: { filename: f.name, content, folder: MX.sel } });
      n += r.imported.length;
    } catch (e) { errs.push(`${f.name}: ${e.message}`); }
  }
  if (MX.sel) MX.open.add(MX.sel);
  await reloadSnippets();
  if (errs.length) toast(t("mx.imported.err", { n, err: errs.join(" · ") }), "error");
  else toast(t("mx.imported", { n, folder: MX.sel || t("mx.root") }));
}

function mxSaveBlob(filename, content, mime) {
  const blob = new Blob([content], { type: mime || "text/plain" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 5000);
}

async function mxExport(sel, format) {
  try {
    const r = await api("/api/snippets/export", { method: "POST", json: Object.assign({ format }, sel) });
    mxSaveBlob(r.filename, r.content, r.mime);
    toast(t("mx.exported", { file: r.filename, n: r.count }));
  } catch (e) { toast(e.message, "error"); }
}

// Kleines Auswahlmenü für das Exportformat (.txt, .json, ohne Endung)
function mxExportMenu(anchor, s) {
  document.querySelectorAll(".mx-menu").forEach((m) => m.remove());
  const m = el("div", "mx-menu");
  m.setAttribute("role", "menu");
  for (const [fmt, key] of [["txt", "mx.exp.txt"], ["json", "mx.exp.json"], ["raw", "mx.exp.raw"]]) {
    const b = el("button", "mx-menu-item");
    b.setAttribute("role", "menuitem");
    b.innerHTML = `<b>${esc(t(key))}</b><span>${esc(t(key + ".hint"))}</span>`;
    b.onclick = () => { m.remove(); mxExport({ ids: [s.id] }, fmt); };
    m.appendChild(b);
  }
  document.body.appendChild(m);
  const r = anchor.getBoundingClientRect();
  m.style.top = Math.min(r.bottom + 4, window.innerHeight - m.offsetHeight - 8) + "px";
  m.style.left = Math.max(8, Math.min(r.left - 8, window.innerWidth - m.offsetWidth - 8)) + "px";
  const close = (e) => { if (!m.contains(e.target)) { m.remove(); document.removeEventListener("mousedown", close, true); } };
  setTimeout(() => document.addEventListener("mousedown", close, true), 0);
  m.querySelector("button").focus();
  m.onkeydown = (e) => { if (e.key === "Escape") { e.stopPropagation(); m.remove(); } };
}

// ---- Multi-Exec-Anbindung ----
function mxShowCurrent() {
  const cur = $("#mx-current");
  const s = MX.loaded && S.snippets.find((x) => x.id === MX.loaded);
  cur.classList.toggle("hidden", !s);
  cur.innerHTML = s ? `${inlineIcon(mxKindIcon(s))}${esc(s.category ? s.category + " / " : "")}<b>${esc(s.name)}</b>` : "";
  cur.title = s ? t("mx.current.title") : "";
  $("#mx-kind-hint").textContent = mxKindHint($("#mx-kind").value);
}

function mxLoadIntoMulti(s) {
  MX.loaded = s.id;
  MX.varVals = {};
  for (const v of s.variables || []) MX.varVals[v.name] = v.default || "";
  $("#multi-cmds").value = s.commands.join("\n");
  $("#mx-kind").value = s.kind || "macro";
  mxShowCurrent();
  mxRenderVars();
  refreshMacroLibs();
}

// Eigene Platzhalter im Text finden (ohne eingebaute und ohne ${…})
function mxFindVars(text) {
  const out = [];
  for (const m of text.matchAll(MX_VAR_RE)) {
    const n = m[2];
    if (!MX_BUILTIN.includes(n.toLowerCase()) && !out.includes(n)) out.push(n);
  }
  return out;
}

function mxSubstitute(text, vals) {
  return text.replace(MX_VAR_RE, (all, pre, n) => (n in vals && !MX_BUILTIN.includes(n.toLowerCase()) ? pre + vals[n] : all));
}

function mxRenderVarsInto(box, names, vals, defs) {
  box.innerHTML = "";
  box.classList.toggle("hidden", !names.length);
  if (!names.length) return;
  box.appendChild(el("div", "mx-vars-title", t("mx.vars.run")));
  for (const n of names) {
    const d = (defs || []).find((v) => v.name === n);
    const lbl = el("label", "mx-var");
    lbl.appendChild(el("span", "mono", `{${n}}`));
    const inp = el("input");
    inp.type = "text";
    inp.autocomplete = "off";
    inp.value = vals[n] ?? (d ? d.default : "");
    vals[n] = inp.value;
    if (d && d.label) inp.title = d.label;
    inp.placeholder = d && d.label ? d.label : t("mx.var.ph");
    inp.oninput = () => (vals[n] = inp.value);
    lbl.appendChild(inp);
    box.appendChild(lbl);
  }
}

function mxRenderVars() {
  const s = MX.loaded && S.snippets.find((x) => x.id === MX.loaded);
  mxRenderVarsInto($("#mx-vars"), mxFindVars($("#multi-cmds").value), MX.varVals, s ? s.variables : []);
}

function mxMultiSave(asNew) {
  const s = MX.loaded && S.snippets.find((x) => x.id === MX.loaded);
  const cmds = $("#multi-cmds").value;
  if (!cmds.trim()) { toast(t("multi.nocmds"), "error"); return; }
  if (s && s.editable && !asNew) {
    const body = Object.assign({}, s, { commands: cmds.split("\n"), kind: $("#mx-kind").value });
    api(`/api/snippets/${s.id}`, { method: "PUT", json: body })
      .then(async (r) => { await reloadSnippets(); mxLoadIntoMulti(r); toast(t("toast.saved.snippet")); })
      .catch((e) => toast(t("toast.error.prefix.save") + e.message, "error"));
    return;
  }
  const vars = mxFindVars(cmds).map((n) => ({ name: n, default: MX.varVals[n] || "" }));
  MX.loadIntoMultiAfterSave = true;
  openMacroEditor(null, {
    name: s ? t("mx.copyname", { name: s.name }) : "",
    category: s ? s.category : MX.sel,
    kind: $("#mx-kind").value,
    description: s ? s.description : "",
    commands: cmds.split("\n"),
    variables: s ? s.variables : vars,
  });
}

// Skript wie im Backend (macros::script_command) für das Terminal aufbereiten
function mxScriptCommand(lines) {
  const first = (lines[0] || "").trim();
  if (first.startsWith("#!")) {
    const interp = first.slice(2).trim();
    if (/^[A-Za-z0-9\/_.+\- ]{1,120}$/.test(interp)) return `${interp} <<'__AVPILOT_SCRIPT_END__'\n${lines.slice(1).join("\n")}\n__AVPILOT_SCRIPT_END__`;
  }
  return lines.join("\n");
}

// Platzhalter wie im Backend: {host}, {username}, {port}
function substituteSnip(cmd, conn) {
  return cmd
    .replaceAll("{host}", conn.host || "")
    .replaceAll("{username}", conn.username || "")
    .replaceAll("{port}", String(conn.port || ""));
}

// ---- Terminal: Eintrag auswählen und senden ----
function openSnippetPicker(conn, p) {
  if (!S.snippets.length) {
    toast(t("mx.empty"));
    return;
  }
  const filter = $("#snip-pick-filter");
  filter.value = "";
  const varsBox = $("#snip-pick-vars");
  varsBox.classList.add("hidden");
  const send = (s, vals) => {
    const eol = (conn.protocol || "ssh") === "telnet" ? "\r\n" : "\r";
    const sub = (x) => substituteSnip(mxSubstitute(x, vals || {}), conn);
    if (s.kind === "script") {
      for (const line of mxScriptCommand(s.commands).split("\n")) p.sendText(sub(line) + eol);
    } else {
      for (const cmd of s.commands) p.sendText(sub(cmd) + eol);
    }
    $("#modal-snip-pick").classList.add("hidden");
    toast(t("snip.run.done", { name: s.name }));
  };
  const draw = () => {
    const wrap = $("#snip-pick-list");
    wrap.innerHTML = "";
    const words = filter.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const list = S.snippets.filter((s) => mxMatches(s, words))
      .sort((a, b) => (a.category || "").localeCompare(b.category || "") || a.name.localeCompare(b.name));
    let lastCat = null;
    for (const s of list) {
      if ((s.category || "") !== lastCat) {
        lastCat = s.category || "";
        if (lastCat) wrap.appendChild(el("div", "snip-pick-cat", lastCat));
      }
      const row = el("button", "btn snippet-pick-row");
      row.innerHTML = `${inlineIcon(mxKindIcon(s))}${esc(s.name)}${s.description ? ` <span class="muted">– ${esc(s.description)}</span>` : ""}`;
      row.title = s.commands.slice(0, 8).join("\n");
      row.onclick = () => {
        const names = mxFindVars(s.commands.join("\n"));
        if (!names.length) { send(s); return; }
        const vals = {};
        mxRenderVarsInto(varsBox, names, vals, s.variables);
        const go = el("button", "btn primary small", t("mx.send"));
        go.onclick = () => send(s, vals);
        varsBox.appendChild(go);
        varsBox.querySelector("input").focus();
      };
      wrap.appendChild(row);
    }
    if (!list.length) wrap.appendChild(el("div", "empty-hint", t("mx.nomatch")));
  };
  filter.oninput = draw;
  draw();
  $("#modal-snip-pick").classList.remove("hidden");
  setTimeout(() => filter.focus(), 30);
}

// ---------------------------------------------------------------------------
// SFTP
// ---------------------------------------------------------------------------
/* Gestylte Dateifelder (.file-pick): zeigt Dateiname + Größe neben dem Button. */
function updateFilePick(input) {
  const pick = input.closest(".file-pick");
  const nameEl = pick && pick.querySelector(".file-name");
  if (!nameEl) return;
  const files = Array.from(input.files || []);
  if (!files.length) {
    nameEl.textContent = t("file.none");
    nameEl.classList.remove("has-file");
    nameEl.removeAttribute("title");
    return;
  }
  const txt = files.length === 1
    ? `${files[0].name} (${fmtSize(files[0].size)})`
    : t("file.many", { n: files.length });
  nameEl.textContent = txt;
  nameEl.title = files.map((f) => `${f.name} (${fmtSize(f.size)})`).join("\n");
  nameEl.classList.add("has-file");
}
function initFilePicks(root = document) {
  root.querySelectorAll(".file-pick .file-input").forEach((input) => {
    if (input.dataset.filePick) return;
    input.dataset.filePick = "1";
    input.addEventListener("change", () => updateFilePick(input));
    updateFilePick(input);
  });
}
function resetFilePick(input) { input.value = ""; updateFilePick(input); }
function fmtSize(n) {
  return bytesFmt(n);
}
function fmtTime(ts) {
  if (!ts) return "";
  return new Date(ts * 1000).toLocaleString(uiLocale());
}
function joinPath(base, name) {
  return (base.endsWith("/") ? base.slice(0, -1) : base) + "/" + name;
}

function openSftpTab(conn) {
  const pane = el("div", "pane");
  const toolbar = el("div", "sftp-toolbar");
  const btnUp = iconEl("button", "btn small", "arrow-up"); btnUp.title = t("sftp.up");
  const pathInput = el("input");
  pathInput.type = "text"; pathInput.value = "/";
  const btnGo = el("button", "btn small", t("sftp.open"));
  const btnRefresh = iconEl("button", "btn small", "refresh-cw"); btnRefresh.title = t("sftp.refresh");
  const btnMkdir = el("button", "btn small with-icon");
  btnMkdir.innerHTML = icon("folder-plus", 14);
  btnMkdir.appendChild(el("span", "", t("sftp.newfolder")));
  const btnUpload = iconButton("btn small primary with-icon", "upload", "", t("sftp.upload"), 14);
  const fileInput = el("input");
  fileInput.type = "file"; fileInput.multiple = true; fileInput.className = "hidden";
  toolbar.append(btnUp, pathInput, btnGo, btnRefresh, btnMkdir, btnUpload, fileInput);

  const wrap = el("div", "sftp-table-wrap");
  const status = el("div", "sftp-status", t("sftp.ready"));
  pane.append(toolbar, wrap, status);

  let cwd = "/";
  let parent = "/";
  let entries = [];

  const entry = addTab("sftp", conn.name, pane, null);
  entry.connId = conn.id;

  async function load(path) {
    status.textContent = t("sftp.loading", { path });
    try {
      const data = await api(`/api/sftp/${conn.id}/list?path=` + encodeURIComponent(path));
      cwd = data.path; parent = data.parent || "/"; entries = data.entries || [];
      pathInput.value = cwd;
      renderTable();
      status.textContent = t("sftp.entries", { count: entries.length, path: cwd });
    } catch (err) {
      status.textContent = t("sftp.error", { msg: err.message });
      toast("SFTP: " + err.message, "error");
    }
  }

  function renderTable() {
    wrap.innerHTML = "";
    const table = el("table", "sftp");
    table.innerHTML = `<thead><tr><th>${esc(t("sftp.col.name"))}</th><th>${esc(t("sftp.col.size"))}</th><th>${esc(t("sftp.col.modified"))}</th><th>${esc(t("sftp.col.perms"))}</th><th></th></tr></thead>`;
    const tbody = el("tbody");
    for (const f of entries) {
      const tr = el("tr", "file");
      const nameTd = el("td", "fname" + (f.is_dir ? " isdir" : ""));
      nameTd.innerHTML = inlineIcon(f.is_dir ? "folder" : "file") + esc(f.name);
      const perms = f.permissions != null ? (f.permissions & 0o7777).toString(8).padStart(4, "0") : "";
      tr.append(
        nameTd,
        el("td", "", f.is_dir ? "" : fmtSize(f.size)),
        el("td", "", fmtTime(f.mtime)),
        el("td", "", perms),
      );
      const acts = el("td", "actions");
      if (!f.is_dir) {
        const bDl = iconEl("button", "btn icon", "download"); bDl.title = t("sftp.download");
        bDl.onclick = (e) => {
          e.stopPropagation();
          download(`/api/sftp/${conn.id}/download?path=` + encodeURIComponent(f.path), f.name);
        };
        acts.appendChild(bDl);
      }
      const bRen = iconEl("button", "btn icon", "pencil"); bRen.title = t("sftp.rename");
      bRen.onclick = async (e) => {
        e.stopPropagation();
        const to = await uiPrompt(t("sftp.rename.prompt"), f.path, { title: t("sftp.rename"), okText: t("sftp.rename") });
        if (!to || to === f.path) return;
        try { await api(`/api/sftp/${conn.id}/rename`, { method: "POST", json: { from: f.path, to } }); load(cwd); }
        catch (err) { toast(t("toast.error.prefix.rename") + err.message, "error"); }
      };
      const bDel = iconEl("button", "btn icon danger", "trash-2"); bDel.title = t("sftp.delete");
      bDel.onclick = async (e) => {
        e.stopPropagation();
        if (!(await uiConfirm(t("confirm.delete.file", { name: f.name }), { danger: true }))) return;
        try {
          await api(`/api/sftp/${conn.id}/delete?path=` + encodeURIComponent(f.path) + "&dir=" + (f.is_dir ? 1 : 0), { method: "DELETE" });
          load(cwd);
        } catch (err) { toast(t("toast.error.prefix.delete") + err.message, "error"); }
      };
      acts.append(bRen, bDel);
      tr.appendChild(acts);
      tr.ondblclick = () => { if (f.is_dir) load(f.path); };
      tbody.appendChild(tr);
    }
    table.appendChild(tbody);
    wrap.appendChild(table);
  }

  btnUp.onclick = () => load(parent);
  btnRefresh.onclick = () => load(cwd);
  btnGo.onclick = () => load(pathInput.value.trim() || "/");
  pathInput.onkeydown = (e) => { if (e.key === "Enter") btnGo.click(); };
  btnMkdir.onclick = async () => {
    const name = await uiPrompt(t("sftp.mkdir.prompt"), "", { okText: t("dlg.create") });
    if (!name) return;
    try { await api(`/api/sftp/${conn.id}/mkdir`, { method: "POST", json: { path: joinPath(cwd, name) } }); load(cwd); }
    catch (err) { toast(t("toast.error.prefix.mkdir") + err.message, "error"); }
  };
  btnUpload.onclick = () => fileInput.click();
  fileInput.onchange = async () => {
    for (const file of fileInput.files) {
      status.textContent = t("sftp.uploading", { name: file.name });
      try {
        await api(`/api/sftp/${conn.id}/upload?path=` + encodeURIComponent(joinPath(cwd, file.name)), {
          method: "PUT",
          headers: { "Content-Type": "application/octet-stream" },
          body: file,
        });
      } catch (err) { toast(t("toast.error.prefix.upload", { name: file.name }) + err.message, "error"); }
    }
    fileInput.value = "";
    load(cwd);
  };

  load("/");
}

// ---------------------------------------------------------------------------
// Verbindungs-Editor
// ---------------------------------------------------------------------------
function fillGroupSelect(sel, selected) {
  sel.innerHTML = "";
  const none = el("option", "", t("conn.group.none"));
  none.value = "";
  sel.appendChild(none);
  for (const g of S.groups) {
    const o = el("option", "", g.name);
    o.value = g.id;
    if (g.id === selected) o.selected = true;
    sel.appendChild(o);
  }
}

function fillKeySelect(sel, selected) {
  sel.innerHTML = "";
  for (const k of S.keys) {
    const o = el("option", "", `${esc(k.name)} (${esc(k.fingerprint)})`);
    o.value = k.id;
    if (k.id === selected) o.selected = true;
    sel.appendChild(o);
  }
  if (S.keys.length === 0) {
    const o = el("option", "", t("conn.key.none"));
    o.value = "";
    sel.appendChild(o);
  }
}

const PROTOCOL_DEFAULT_PORTS = { ssh: 22, rdp: 3389, vnc: 5900, telnet: 23 };

function currentProtocol() {
  return $("#f-protocol").value || "ssh";
}

async function openConnModal(conn) {
  S.editingConn = conn ? conn.id : null;
  UX.dupBtn(conn);
  $("#modal-conn-title").textContent = conn ? t("conn.edit") : t("conn.new");
  $("#f-name").value = conn ? conn.name : "";
  $("#f-protocol").value = conn ? conn.protocol || "ssh" : "ssh";
  fillGroupSelect($("#f-group"), conn ? conn.group_id : null);
  $("#f-host").value = conn ? conn.host : "";
  $("#f-port").value = conn ? conn.port : 22;
  $("#f-user").value = conn ? conn.username : "";
  const isKey = conn && conn.auth_method === "key";
  const isCert = !!conn && conn.auth_method === "sshca";
  $("#auth-pw").checked = !isKey && !isCert;
  $("#auth-key").checked = isKey;
  $("#auth-sshca").checked = isCert;
  $("#f-password").value = conn && conn.password ? conn.password : "";
  // „leer = behalten“ nur bei einer gespeicherten Verbindung; neue Verbindung ohne Platzhalter
  $("#f-password").placeholder = conn ? t("conn.password.keep") : "";
  // Passwort-Sichtbarkeit: immer ausgeblendet beim Öffnen
  $("#f-password").type = "password";
  $("#f-keypass").type = "password";
  resetPwEyes($("#modal-conn"));
  fillKeySelect($("#f-key"), conn ? conn.key_id : null);
  $("#f-keypass").value = conn && conn.key_passphrase ? conn.key_passphrase : "";
  $("#f-domain").value = conn && conn.domain ? conn.domain : "";
  $("#f-width").value = conn && conn.desktop_width ? conn.desktop_width : 1280;
  $("#f-height").value = conn && conn.desktop_height ? conn.desktop_height : 800;
  $("#f-notes").value = conn ? conn.notes || "" : "";
  $("#f-postlogin").value = conn && conn.post_login ? conn.post_login.join("\n") : "";
  $("#f-teamshare").checked = conn && conn.share_credentials === true;
  // Bastion-Auswahl: eigene SSH-Verbindungen ohne Ketten (eine Ebene)
  const jumpSel = $("#f-jump");
  jumpSel.innerHTML = "";
  const jnone = el("option", "", t("conn.jump.none"));
  jnone.value = "";
  jumpSel.appendChild(jnone);
  const selfId = conn ? conn.id : S.editingConn;
  for (const c of S.connections.filter((x) => (x.protocol || "ssh") === "ssh" && x.id !== selfId && !x.jump_id)) {
    const o = el("option", "", `${c.name} (${c.username}@${c.host}:${c.port})`);
    o.value = c.id;
    jumpSel.appendChild(o);
  }
  jumpSel.value = conn && conn.jump_id ? conn.jump_id : "";
  // Multi-LAN: Schnittstellen-Dropdown befüllen (Name + aktuelle IP)
  const bdSel = $("#f-bind-device");
  bdSel.innerHTML = "";
  const bdAuto = el("option", "", t("conn.bind_device.auto"));
  bdAuto.value = "";
  bdSel.appendChild(bdAuto);
  try {
    const ifs = await api("/api/netifs");
    for (const i of ifs) {
      const o = el("option", "", ifLabel(i.name, i.kind, i.addr));
      o.value = i.name;
      bdSel.appendChild(o);
    }
  } catch (_) {}
  bdSel.value = conn && conn.bind_device ? conn.bind_device : "";
  updateAuthVisibility();
  renderForwardRows(conn ? conn.forwards || [] : []);
  renderVisibilityField(conn);
  $("#modal-conn").classList.remove("hidden");
}

// Sichtbarkeits-Auswahl (nur Admins): Verbindung für Benutzergruppen freigeben
async function renderVisibilityField(conn) {
  const wrap = $("#wrap-visibility");
  wrap.classList.toggle("hidden", !S.isAdmin);
  if (!S.isAdmin) return;
  const picker = $("#f-visibility");
  picker.innerHTML = "";
  let groups = [];
  try { groups = await api("/api/user-groups"); } catch (_) {}
  const current = (conn && conn.allowed_groups) || [];
  for (const g of groups) {
    const lbl = el("label", "radio group-check");
    const cb = el("input");
    cb.type = "checkbox"; cb.value = g.id;
    cb.checked = current.includes(g.id);
    lbl.append(cb, document.createTextNode(" " + g.name + (g.admin ? " (Admin)" : "")));
    picker.appendChild(lbl);
  }
}

function updateAuthVisibility() {
  const proto = currentProtocol();
  const isSsh = proto === "ssh";
  const isKey = isSsh && $("#auth-key").checked;
  const isCert = isSsh && $("#auth-sshca").checked;
  document.querySelectorAll(".only-ssh").forEach((n) => n.classList.toggle("hidden", !isSsh));
  document.querySelectorAll(".only-rdp").forEach((n) => n.classList.toggle("hidden", proto !== "rdp"));
  document.querySelectorAll(".only-shell").forEach((n) => n.classList.toggle("hidden", !(isSsh || proto === "telnet")));
  $("#wrap-user").classList.toggle("hidden", proto === "vnc");
  $("#wrap-password").classList.toggle("hidden", isKey || isCert);
  $("#wrap-sshca").classList.toggle("hidden", !isCert);
  $("#wrap-key").classList.toggle("hidden", !isKey);
  $("#wrap-keypass").classList.toggle("hidden", !isKey);
  $("#label-password").textContent = proto === "vnc" ? t("conn.vnc_password") : t("conn.password");
  // Gespeicherten Server-Schlüssel vergessen: nur Admin, nur bestehende SSH/RDP-Verbindung
  $("#btn-forget-hostkey").classList.toggle("hidden", !(S.isAdmin && S.editingConn && (proto === "ssh" || proto === "rdp")));
}

async function forgetHostKey() {
  if (!S.editingConn) return;
  if (!(await uiConfirm(t("conn.hostkey.forget.confirm"), { danger: true }))) return;
  try {
    const res = await api(`/api/connections/${S.editingConn}/hostkey`, { method: "DELETE" });
    toast(res.removed ? t("conn.hostkey.forgotten") : t("conn.hostkey.none"), "ok");
  } catch (err) { toast(err.message, "error"); }
}

let forwardRows = [];

function renderForwardRows(rules) {
  forwardRows = rules.map((r) => Object.assign({}, r));
  drawForwardRows();
}

function drawForwardRows() {
  const wrap = $("#forwards-list");
  wrap.innerHTML = "";
  forwardRows.forEach((r, i) => {
    const row = el("div", "fwd-row");
    const typeSel = el("select");
    for (const tp of ["local", "remote", "dynamic"]) {
      const o = el("option", "", t("conn.fwd." + tp)); o.value = tp;
      if ((r.type || "local") === tp) o.selected = true;
      typeSel.appendChild(o);
    }
    typeSel.onchange = () => { r.type = typeSel.value; drawForwardRows(); };
    const bind = el("input"); bind.type = "text"; bind.value = r.bind_addr || "127.0.0.1"; bind.title = t("fwd.t.bind");
    bind.oninput = () => (r.bind_addr = bind.value);
    const bport = el("input"); bport.type = "number"; bport.value = r.bind_port || 8080; bport.title = t("fwd.t.port");
    bport.oninput = () => (r.bind_port = parseInt(bport.value) || 0);
    row.append(typeSel, bind, bport);
    if ((r.type || "local") !== "dynamic") {
      const thost = el("input"); thost.type = "text"; thost.value = r.target_host || ""; thost.placeholder = t("fwd.ph.host"); thost.title = t("fwd.t.thost");
      thost.oninput = () => (r.target_host = thost.value);
      const tport = el("input"); tport.type = "number"; tport.value = r.target_port || 80; tport.title = t("fwd.t.tport");
      tport.oninput = () => (r.target_port = parseInt(tport.value) || 0);
      row.append(thost, tport);
    } else {
      row.append(el("span", "", t("conn.fwd.socks")), el("span"));
    }
    // SOCKS5-Anmeldung (Pflicht auf Netzwerk-Adressen, optional auf 127.0.0.1)
    let socksRow = null;
    if ((r.type || "local") === "dynamic") {
      socksRow = el("div", "fwd-socks");
      const su = el("input"); su.type = "text"; su.value = r.socks_user || ""; su.autocomplete = "off";
      su.placeholder = t("conn.fwd.socks_user"); su.title = t("conn.fwd.socks_user");
      su.oninput = () => (r.socks_user = su.value);
      const sp = el("input"); sp.type = "password"; sp.value = ""; sp.autocomplete = "new-password";
      sp.placeholder = r.socks_pass_set ? t("conn.fwd.socks_pass_keep") : t("conn.fwd.socks_pass");
      sp.title = t("conn.fwd.socks_pass");
      sp.oninput = () => (r.socks_pass = sp.value);
      socksRow.append(el("span", "form-hint", t("conn.fwd.socks_auth")), su, sp);
    }
    const enLabel = el("label", "radio"); enLabel.style.margin = "0";
    const en = el("input"); en.type = "checkbox"; en.checked = !!r.enabled; en.title = t("conn.fwd.autostart");
    en.onchange = () => (r.enabled = en.checked);
    enLabel.appendChild(en);
    row.appendChild(enLabel);
    const statusEl = el("span", "fwd-status");
    row.appendChild(statusEl);
    r._statusEl = statusEl;
    const bRun = iconEl("button", "btn small", "play"); bRun.title = t("conn.fwd.startstop");
    bRun.onclick = async () => {
      if (!S.editingConn) { toast(t("conn.fwd.savefirst"), "error"); return; }
      const key = `${S.editingConn}/${r.id}`;
      const st = (S.forwards[key] || {}).state;
      try {
        if (st === "running" || st === "starting") await api(`/api/connections/${S.editingConn}/forwards/${r.id}/stop`, { method: "POST" });
        else await api(`/api/connections/${S.editingConn}/forwards/${r.id}/start`, { method: "POST" });
        setTimeout(refreshForwards, 300);
      } catch (err) { toast(t("toast.error.prefix.forward") + err.message, "error"); }
    };
    row.appendChild(bRun);
    const bDel = iconEl("button", "btn icon danger", "trash-2"); bDel.title = t("conn.fwd.remove");
    bDel.onclick = () => { forwardRows.splice(i, 1); drawForwardRows(); };
    row.appendChild(bDel);
    wrap.appendChild(row);
  });
  renderForwardsStatus();
}

function renderForwardsStatus() {
  if (!forwardRows) return;
  for (const r of forwardRows) {
    if (!r._statusEl) continue;
    const st = S.editingConn ? (S.forwards[`${S.editingConn}/${r.id}`] || {}) : {};
    const state = st.state || "stopped";
    r._statusEl.textContent =
      state === "running" ? t("conn.fwd.running") :
      state === "error" ? t("conn.fwd.error") :
      state === "starting" ? "…" : t("conn.fwd.stopped");
    r._statusEl.className = "fwd-status " + state;
    if (st.detail) r._statusEl.title = st.detail;
  }
}

// keepOpen: speichern, Dialog aber offen lassen (für „Verbindung testen“); liefert true bei Erfolg
async function saveConn(opts = {}) {
  const proto = currentProtocol();
  const auth = proto !== "ssh" ? "password" : $("#auth-key").checked ? "key" : $("#auth-sshca").checked ? "sshca" : "password";
  const body = {
    id: S.editingConn || "",
    name: $("#f-name").value.trim(),
    protocol: proto,
    group_id: $("#f-group").value || null,
    host: $("#f-host").value.trim(),
    port: parseInt($("#f-port").value) || PROTOCOL_DEFAULT_PORTS[proto] || 22,
    username: proto === "vnc" ? "" : $("#f-user").value.trim(),
    auth_method: auth,
    password: auth === "password" ? ($("#f-password").value || null) : null,
    key_id: auth === "key" ? ($("#f-key").value || null) : null,
    key_passphrase: auth === "key" ? ($("#f-keypass").value || null) : null,
    domain: proto === "rdp" ? ($("#f-domain").value.trim() || null) : null,
    desktop_width: proto === "rdp" ? (parseInt($("#f-width").value) || null) : null,
    desktop_height: proto === "rdp" ? (parseInt($("#f-height").value) || null) : null,
    notes: $("#f-notes").value,
    post_login: (proto === "ssh" || proto === "telnet")
      ? $("#f-postlogin").value.split("\n").map((s) => s.trim()).filter(Boolean)
      : [],
    share_credentials: $("#f-teamshare").checked,
    jump_id: proto === "ssh" ? ($("#f-jump").value || null) : null,
    bind_device: $("#f-bind-device").value || null,
    allowed_groups: S.isAdmin
      ? [...document.querySelectorAll('#f-visibility input[type="checkbox"]:checked')].map((c) => c.value)
      : [],
    forwards: proto === "ssh" ? forwardRows.map((r) => ({
      id: r.id || "",
      type: r.type || "local",
      enabled: !!r.enabled,
      bind_addr: (r.bind_addr || "127.0.0.1").trim(),
      bind_port: parseInt(r.bind_port) || 0,
      target_host: (r.target_host || "").trim(),
      target_port: parseInt(r.target_port) || 0,
      socks_user: r.type === "dynamic" ? ((r.socks_user || "").trim() || null) : null,
      socks_pass: r.type === "dynamic" ? (r.socks_pass || null) : null,
    })) : [],
  };
  try {
    if (S.editingConn) await api(`/api/connections/${S.editingConn}`, { method: "PUT", json: body });
    else {
      const created = await api("/api/connections", { method: "POST", json: body });
      S.editingConn = created.id;
    }
    await loadState();
    if (opts.keepOpen) {
      // Gespeicherter Stand = neuer Ausgangspunkt für die Rückfrage „Änderungen verwerfen?“
      markGuardClean($("#modal-conn"));
      $("#modal-conn-title").textContent = t("conn.edit");
      return true;
    }
    $("#modal-conn").classList.add("hidden");
    toast(t("toast.saved.conn"));
    return true;
  } catch (err) { toast(t("toast.error.prefix.save") + err.message, "error"); return false; }
}

// Testet die Angaben im Formular: vorher speichern (der Test läuft über den Server mit den
// gespeicherten Zugangsdaten), der Dialog bleibt dabei offen
async function testConn() {
  if (!(await saveConn({ keepOpen: true })) || !S.editingConn) return;
  const btn = $("#btn-test-conn");
  btn.disabled = true; btn.textContent = t("conn.testing");
  try {
    const res = await api(`/api/connections/${S.editingConn}/test`, { method: "POST" });
    toast(res.ok ? t("toast.test.ok", { msg: res.message || "" }) : t("toast.test.fail", { msg: res.message }), res.ok ? "ok" : "error");
  } catch (err) { toast(t("toast.error.prefix.test") + err.message, "error"); }
  btn.disabled = false; btn.textContent = t("conn.test");
}

// ---------------------------------------------------------------------------
// Gruppen-Editor (auch aufrufbar aus dem Verbindungs-Editor, mit Callback)
// ---------------------------------------------------------------------------
function openGroupModal(group, onSaved) {
  S.editingGroup = group ? group.id : null;
  S.onGroupSaved = typeof onSaved === "function" ? onSaved : null;
  $("#g-name").value = group ? group.name : "";
  $("#g-color").value = group && group.color ? group.color : "";
  $("#modal-group").classList.remove("hidden");
  $("#g-name").focus();
}

async function saveGroup() {
  const body = { name: $("#g-name").value.trim(), color: $("#g-color").value || null };
  if (!body.name) { toast(t("toast.missing.name"), "error"); return; }
  try {
    let savedId = S.editingGroup;
    if (S.editingGroup) await api(`/api/groups/${S.editingGroup}`, { method: "PUT", json: body });
    else {
      const created = await api("/api/groups", { method: "POST", json: body });
      savedId = created.id;
    }
    await loadState();
    $("#modal-group").classList.add("hidden");
    toast(t("toast.saved.group"));
    if (S.onGroupSaved) {
      const cb = S.onGroupSaved;
      S.onGroupSaved = null;
      cb(savedId);
    }
  } catch (err) { toast(t("toast.error.prefix.save") + err.message, "error"); }
}

// ---------------------------------------------------------------------------
// Schlüsselverwaltung
// ---------------------------------------------------------------------------
function renderKeys() {
  const wrap = $("#keys-list");
  wrap.innerHTML = "";
  if (S.keys.length === 0) {
    wrap.appendChild(el("div", "empty-hint", t("keys.empty")));
  }
  for (const k of S.keys) {
    const row = el("div", "key-row");
    const meta = el("div", "kmeta");
    meta.innerHTML = `<div class="kname">${esc(k.name)} <span class="kfp">${esc(k.key_type)}${k.has_passphrase ? inlineIcon("lock") : ""}</span></div><div class="kfp">${esc(k.fingerprint)}</div>`;
    row.appendChild(meta);
    const bPub = el("button", "btn small", t("keys.pub"));
    bPub.title = k.public_key;
    bPub.onclick = async () => {
      try { await navigator.clipboard.writeText(k.public_key); toast(t("keys.pub.copied")); }
      catch (_) { uiCopy(t("keys.pub"), k.public_key); }
    };
    const bInstall = el("button", "btn small", t("keys.install"));
    bInstall.title = t("keys.install.title");
    bInstall.onclick = () => installKeyDialog(k);
    const bDel = iconEl("button", "btn small danger", "trash-2");
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("keys.delete.confirm", { name: k.name }), { danger: true }))) return;
      // Sofort löschen, ohne Bedenkzeit: ein entzogener Schlüssel muss sicher weg sein
      try { await api(`/api/keys/${k.id}`, { method: "DELETE" }); await loadState(); renderKeys(); toast(t("toast.deleted.key")); }
      catch (err) { toast(t("toast.error.prefix.delete") + err.message, "error"); }
    };
    row.append(bPub, bInstall, bDel);
    wrap.appendChild(row);
  }
}

async function installKeyDialog(key) {
  const usable = S.connections.filter((c) => (c.protocol || "ssh") === "ssh");
  if (usable.length === 0) { toast(t("keys.install.none"), "error"); return; }
  const idx = await uiPick(t("keys.install.pick", { name: key.name }),
    usable.map((c) => ({ label: c.name, hint: `${c.username}@${c.host}:${c.port}` })),
    { title: t("keys.install"), okText: t("keys.install") });
  if (idx === null || !usable[idx]) return;
  const conn = usable[idx];
  api(`/api/connections/${conn.id}/install-key`, { method: "POST", json: { key_id: key.id } })
    .then((r) => toast(srvText(r.message) || t("keys.install")))
    .catch((err) => toast(t("toast.error.prefix.install") + err.message, "error"));
}

async function generateKey() {
  const body = { name: $("#k-name").value.trim(), key_type: $("#k-type").value, passphrase: $("#k-pass").value || null };
  if (!body.name) { toast(t("toast.missing.name"), "error"); return; }
  try {
    await api("/api/keys/generate", { method: "POST", json: body });
    $("#k-name").value = ""; $("#k-pass").value = "";
    await loadState(); renderKeys();
    toast(t("toast.key.generated"));
  } catch (err) { toast(err.message, "error"); }
}

async function importKey() {
  const body = { name: $("#ki-name").value.trim(), private_key: $("#ki-content").value };
  if (!body.name || !body.private_key.trim()) { toast(t("toast.missing.key"), "error"); return; }
  try {
    await api("/api/keys/import", { method: "POST", json: body });
    $("#ki-name").value = ""; $("#ki-content").value = "";
    await loadState(); renderKeys();
    toast(t("toast.key.imported"));
  } catch (err) { toast(err.message, "error"); }
}

// ---------------------------------------------------------------------------
// Zertifizierungsstelle (X.509, seit v1.50)
// ---------------------------------------------------------------------------
const CA = { st: null, devs: [] };

function showKeysTab(tab) {
  document.querySelectorAll("#modal-keys [data-keys-tab]").forEach((b) => {
    const on = b.dataset.keysTab === tab;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  $("#keys-pane-keys").classList.toggle("hidden", tab !== "keys");
  $("#keys-pane-ca").classList.toggle("hidden", tab !== "ca");
  $("#keys-pane-sshca").classList.toggle("hidden", tab !== "sshca");
  localStorage.setItem("avpilot_keys_tab", tab);
  if (tab === "ca") loadCa();
  if (tab === "sshca") loadSshCa();
}

function openKeysModal(tab) {
  renderKeys();
  $("#modal-keys").classList.remove("hidden");
  resetPwEyes($("#modal-keys"));
  showKeysTab(tab || localStorage.getItem("avpilot_keys_tab") || "keys");
}

function caDate(ts) {
  if (!ts) return "";
  return new Date(ts * 1000).toLocaleDateString(uiLocale());
}

function caDaysLeft(ts) { return Math.floor((ts * 1000 - Date.now()) / 86400000); }

function caLeftCls(ts, warn = 30) {
  const d = caDaysLeft(ts);
  return d < 0 ? "ca-expired" : d < warn ? "ca-soon" : "";
}

async function loadCa() {
  try {
    CA.st = await api("/api/ca");
  } catch (err) { toast(err.message, "error"); return; }
  renderCa();
  if (CA.st.admin && CA.st.exists) loadCaDevices();
}

async function loadCaDevices() {
  try {
    const r = await api("/api/devices");
    CA.devs = (r.devices || []).filter((d) => d.host).sort((a, b) => a.name.localeCompare(b.name));
  } catch (_) { CA.devs = []; }
  const sel = $("#ca-dev");
  sel.innerHTML = "";
  sel.appendChild(new Option(t("ca.from.dev.none"), ""));
  for (const d of CA.devs) sel.appendChild(new Option(`${d.name} (${d.host})`, d.id));
}

function renderCa() {
  const c = CA.st;
  const admin = !!c.admin;
  document.querySelectorAll("#keys-pane-ca .ca-only-new").forEach((n) => n.classList.toggle("hidden", c.exists || !admin));
  document.querySelectorAll("#keys-pane-ca .ca-only-exists").forEach((n) => n.classList.toggle("hidden", !c.exists || !admin));
  const box = $("#ca-status");
  box.innerHTML = "";
  $("#ca-backup-details").classList.toggle("hidden", !admin);
  $("#ca-partner-details").classList.toggle("hidden", !admin || !c.peer);
  document.querySelectorAll("#keys-pane-ca .ca-root-only").forEach((n) => n.classList.toggle("hidden", !c.root_key));
  $("#keys-pane-ca .ca-bk-pass").classList.toggle("hidden", !c.root_key);
  if (admin) renderCaPartner();
  if (!c.exists) {
    box.appendChild(el("div", "empty-hint", t(admin ? "ca.none.admin" : "ca.none")));
    if (admin && c.peer) box.appendChild(el("div", "form-hint", t("ca.peer.none.hint")));
    if (admin && !$("#ca-constraints").value.trim()) $("#ca-constraints").value = (c.defaults || []).join("\n");
    if (admin && !$("#ca-imp-constraints").value.trim()) $("#ca-imp-constraints").value = (c.defaults || []).join("\n");
    $("#ca-imp-pending").textContent = c.pending_import ? t("ca.imp.pending", { date: fmtTime(c.pending_import.created_at) }) : "";
    caSyncImport();
    return;
  }
  const card = el("div", "ca-card");
  const row = (label, value, cls) => {
    const r = el("div", "ca-kv");
    r.append(el("span", "ca-k", label));
    const v = el("span", "ca-v" + (cls ? " " + cls : ""), value);
    r.append(v);
    return r;
  };
  card.append(el("div", "ca-title", c.name));
  card.append(row(t("ca.origin"), t("ca.origin." + (c.origin || "own"))));
  card.append(row(t("ca.root"), c.root.subject));
  card.append(row(t("ca.fp"), c.root.fingerprint, "mono"));
  card.append(row(t("ca.valid.root"), caDate(c.root.not_after), caLeftCls(c.root.not_after, 60)));
  card.append(row(t("ca.valid.int"), caDate(c.intermediate.not_after), caLeftCls(c.intermediate.not_after, 60)));
  if (admin) {
    card.append(row(t("ca.constraints.short"), (c.constraints || []).length ? c.constraints.join(", ") : t("ca.constraints.none")));
    card.append(row(t("ca.app.short"), c.tls_env ? t("ca.app.env") : c.app_cert ? (c.app_error ? t("ca.app.error", { err: srvText(c.app_error) }) : t("ca.app.on")) : t("ca.app.off"), c.app_cert && c.app_error ? "ca-expired" : ""));
  }
  const btns = el("div", "btn-row");
  const a1 = el("a", "btn small with-icon"); a1.href = u("/ca.crt"); a1.download = ""; a1.innerHTML = icon("download", 14) + " " + esc(t("ca.dl.crt"));
  const a2 = el("a", "btn small with-icon"); a2.href = u("/ca.der"); a2.download = ""; a2.innerHTML = icon("download", 14) + " " + esc(t("ca.dl.der"));
  btns.append(a1, a2);
  card.append(btns);
  const how = el("details", "ca-howto");
  how.append(el("summary", "", t("ca.howto")));
  const hb = el("div", "ca-howto-body");
  hb.innerHTML = t("ca.howto.html", { url: esc(location.origin + "/ca.crt"), fp: esc(c.root.fingerprint) });
  how.append(hb);
  card.append(how);
  box.append(card);
  if (!admin) return;
  $("#ca-app").checked = !!c.app_cert;
  $("#ca-app-hint").textContent = c.tls_env ? t("ca.app.env.hint") : t("ca.app.hint");
  $("#ca-days").max = c.max_days || 825;
  renderCaList();
  renderCaCrl();
  renderCaCas();
}

const CA_ORIGIN_HINT = { "import-int": "ca.origin.hint.int", partner: "ca.origin.hint.partner" };

// Sperrlisten: Stand, Downloads, Adressen für den Verweis in neuen Zertifikaten
function renderCaCrl() {
  const c = CA.st;
  const box = $("#ca-crl-status");
  box.innerHTML = "";
  const card = el("div", "ca-card");
  const kv = (k, v, cls) => { const r = el("div", "ca-kv"); r.append(el("span", "ca-k", k), el("span", "ca-v" + (cls ? " " + cls : ""), v)); return r; };
  if (c.crl_error) card.append(kv(t("ca.crl.state"), c.crl_error, "ca-expired"));
  else card.append(kv(t("ca.crl.state"), c.crl_updated ? t("ca.crl.updated", { date: fmtTime(c.crl_updated), next: caDate(c.crl_next) }) : t("ca.crl.none")));
  if (c.root_key) {
    card.append(kv(t("ca.rootcrl"), c.root_crl_next ? caDate(c.root_crl_next) : t("ca.crl.none"), c.root_crl_next ? caLeftCls(c.root_crl_next) : ""));
  }
  const revoked = (c.issued || []).filter((i) => i.revoked_at && !i.node).length;
  card.append(kv(t("ca.crl.count"), String(revoked)));
  const btns = el("div", "btn-row");
  const link = (href, label) => { const a = el("a", "btn small with-icon"); a.href = u(href); a.download = ""; a.innerHTML = icon("download", 14) + " " + esc(label); return a; };
  if (c.crl) btns.append(link(c.crl, t("ca.crl.dl")), link(c.crl.replace(/\.crl$/, ".pem"), t("ca.crl.dl.pem")));
  if (c.root_crl_next) btns.append(link("/ca/crl/root.crl", t("ca.rootcrl.dl")));
  card.append(btns);
  box.append(card);
  const ta = $("#ca-crl-urls");
  if (document.activeElement !== ta) ta.value = (c.crl_urls || []).join("\n");
  const sug = $("#btn-ca-crl-suggest");
  sug.classList.toggle("hidden", (c.crl_urls || []).length > 0);
  sug.textContent = t("ca.crl.suggest", { url: caCrlSuggest() });
}

function caCrlSuggest() {
  return "http://" + location.host;
}

async function caSaveCrlUrls() {
  try {
    CA.st = await api("/api/ca/settings", { method: "PUT", json: { crl_urls: caLines($("#ca-crl-urls").value) } });
    renderCa();
    toast(t("ca.crl.saved"));
  } catch (err) { toast(err.message, "error"); }
}

// Frühere Zwischen-CAs und die des Partners: mit der Root sperrbar
function renderCaCas() {
  const c = CA.st;
  const box = $("#ca-cas");
  box.innerHTML = "";
  const hint = CA_ORIGIN_HINT[c.origin];
  if (hint) box.append(el("p", "form-hint", t(hint)));
  const cas = c.cas || [];
  if (!cas.length) return;
  box.append(el("div", "ca-title", t("ca.cas")));
  for (const x of cas) {
    const r = el("div", "key-row ca-row");
    const meta = el("div", "kmeta");
    const kind = x.kind === "node" ? t("ca.cas.node", { node: x.node }) : t("ca.cas.retired");
    meta.innerHTML = `<div class="kname">${esc(x.subject)} <span class="kfp">${esc(kind)}</span></div>`
      + `<div class="kfp ${x.revoked ? "ca-expired" : caLeftCls(x.not_after, 60)}">${esc(x.revoked ? t("ca.revoked.short") : t("ca.valid.until", { date: caDate(x.not_after), days: caDaysLeft(x.not_after) }))}</div>`;
    meta.title = t("ca.serial") + " " + x.serial + "\n" + t("ca.fp") + " " + x.fingerprint;
    r.append(meta);
    if (!x.revoked && c.root_key) {
      const b = el("button", "btn small danger", t("ca.revoke"));
      b.onclick = () => caRevokeCa(x);
      r.append(b);
    }
    box.append(r);
  }
}

async function caRevokeCa(x) {
  const pass = $("#ca-pass-cur").value;
  if (!pass) { toast(t("ca.err.pass.cur"), "error"); $("#ca-pass-cur").focus(); return; }
  if (!(await uiConfirm(t("ca.revoke.ca.confirm", { name: x.subject }), { danger: true }))) return;
  try {
    CA.st = await api("/api/ca/revoke-ca", { method: "POST", json: { serial: x.serial, reason: x.kind === "node" ? "cessationOfOperation" : "superseded", passphrase: pass } });
    $("#ca-pass-cur").value = "";
    renderCa();
    toast(t("ca.revoked.toast"));
  } catch (err) { toast(err.message, "error"); }
}

async function caRootCrl() {
  const pass = $("#ca-pass-cur").value;
  if (!pass) { toast(t("ca.err.pass.cur"), "error"); $("#ca-pass-cur").focus(); return; }
  try {
    CA.st = await api("/api/ca/root-crl", { method: "POST", json: { passphrase: pass } });
    $("#ca-pass-cur").value = "";
    renderCa();
    toast(t("ca.rootcrl.done"));
  } catch (err) { toast(err.message, "error"); }
}

// Active-Active: Zwischen-CA für den Partner, geprüftes Partner-TLS
function renderCaPartner() {
  const c = CA.st;
  const p = c.peer;
  const box = $("#ca-partner-status");
  box.innerHTML = "";
  if (!p) return;
  const card = el("div", "ca-card");
  const kv = (k, v, cls) => { const r = el("div", "ca-kv"); r.append(el("span", "ca-k", k), el("span", "ca-v" + (cls ? " " + cls : ""), v)); return r; };
  card.append(kv(t("ca.peer.host"), p.peer_host + (p.peer_alive ? "" : " · " + t("ca.peer.down")), p.peer_alive ? "" : "ca-soon"));
  let st;
  if (!p.peer_ca_root) st = t("ca.peer.st.none");
  else if (p.same_root) st = t("ca.peer.st.same");
  else st = t("ca.peer.st.other");
  card.append(kv(t("ca.peer.ca"), st, p.peer_ca_root && !p.same_root ? "ca-soon" : ""));
  if (p.partner_intermediate) card.append(kv(t("ca.peer.int"), t("ca.valid.until", { date: caDate(p.partner_intermediate.not_after), days: caDaysLeft(p.partner_intermediate.not_after) }), caLeftCls(p.partner_intermediate.not_after, 60)));
  const tls = p.tls_verified ? t("ca.peer.tls.on") : p.tls_mode === "off" ? t("ca.peer.tls.off") : t("ca.peer.tls.auto");
  card.append(kv(t("ca.peer.tls"), tls, p.tls_verified ? "" : "ca-soon"));
  box.append(card);
  const canIssue = !!(c.exists && c.root_key && p.can_issue && (!p.peer_ca_root || p.same_root));
  document.querySelector("#ca-partner-details .ca-partner-issue").classList.toggle("hidden", !canIssue);
  $("#btn-ca-partner").textContent = t(p.same_root ? "ca.peer.renew" : "ca.peer.issue");
  if (!c.exists) box.append(el("p", "form-hint", t("ca.peer.none.hint")));
  else if (!c.root_key && !p.same_root) box.append(el("p", "form-hint", t("ca.peer.noroot")));
}

async function caPartner() {
  const pass = $("#ca-partner-pass").value;
  if (!pass) { toast(t("ca.err.pass.cur"), "error"); return; }
  if (!(await uiConfirm(t("ca.peer.confirm")))) return;
  const btn = $("#btn-ca-partner");
  btn.disabled = true;
  try {
    CA.st = await api("/api/ca/partner", { method: "POST", json: { passphrase: pass } });
    $("#ca-partner-pass").value = "";
    renderCa();
    toast(t("ca.peer.done"));
  } catch (err) { toast(err.message, "error"); }
  finally { btn.disabled = false; }
}

// Import einer Firmen-CA
function caImpKind() { return $("#ca-imp-root").checked ? "root" : "intermediate"; }

function caSyncImport() {
  const root = caImpKind() === "root";
  document.querySelectorAll("#ca-import-details .ca-imp-int-only").forEach((n) => n.classList.toggle("hidden", root));
  document.querySelectorAll("#ca-import-details .ca-imp-root-only").forEach((n) => n.classList.toggle("hidden", !root));
  $("#ca-imp-key-label").textContent = t(root ? "ca.imp.key.root" : "ca.imp.key.int");
}

async function caImportCsr() {
  try {
    const r = await api("/api/ca/import/csr", { method: "POST", json: { name: $("#ca-imp-name").value.trim() } });
    caSaveFile({ name: r.file, mime: "application/pkcs10", text: r.csr });
    CA.st = await api("/api/ca");
    renderCa();
    toast(t("ca.imp.csr.done"));
  } catch (err) { toast(err.message, "error"); }
}

async function caImport() {
  const kind = caImpKind();
  const body = {
    kind,
    name: $("#ca-imp-name").value.trim(),
    cert: $("#ca-imp-cert").value,
    key: $("#ca-imp-key").value,
    chain: $("#ca-imp-chain").value,
    constraints: caLines($("#ca-imp-constraints").value),
    app_cert: $("#ca-imp-app").checked,
  };
  if (!body.cert.trim()) { toast(t("ca.err.imp.cert"), "error"); return; }
  if (kind === "root") {
    body.passphrase = $("#ca-imp-pass").value;
    if (!body.key.trim()) { toast(t("ca.err.imp.key"), "error"); return; }
    if (body.passphrase.length < 12) { toast(t("ca.err.pass"), "error"); return; }
    if (body.passphrase !== $("#ca-imp-pass2").value) { toast(t("ca.err.pass2"), "error"); return; }
  }
  if (!body.constraints.length && !(await uiConfirm(t("ca.constraints.empty.confirm")))) return;
  const btn = $("#btn-ca-import");
  btn.disabled = true;
  try {
    CA.st = await api("/api/ca/import", { method: "POST", json: body });
    for (const id of ["ca-imp-cert", "ca-imp-key", "ca-imp-chain", "ca-imp-pass", "ca-imp-pass2"]) $("#" + id).value = "";
    updatePwMatch($("#ca-imp-pass2"));
    toast(t("ca.imp.done"));
    renderCa();
    loadCaDevices();
  } catch (err) { toast(err.message, "error"); }
  finally { btn.disabled = false; }
}

// Sicherung und Wiederherstellung
async function caBackup() {
  const pw = $("#ca-bk-pw").value;
  if (pw.length < 12) { toast(t("ca.err.bk.pw"), "error"); return; }
  if (pw !== $("#ca-bk-pw2").value) { toast(t("ca.err.pass2"), "error"); return; }
  const body = { password: pw, passphrase: $("#ca-bk-pass").value };
  if (CA.st.root_key && !body.passphrase) { toast(t("ca.err.pass.cur"), "error"); return; }
  const btn = $("#btn-ca-backup");
  btn.disabled = true;
  try {
    const r = await api("/api/ca/backup", { method: "POST", json: body });
    caSaveFile(r);
    for (const id of ["ca-bk-pw", "ca-bk-pw2", "ca-bk-pass"]) $("#" + id).value = "";
    updatePwMatch($("#ca-bk-pw2"));
    toast(t("ca.bk.done"));
  } catch (err) { toast(err.message, "error"); }
  finally { btn.disabled = false; }
}

async function caRestore() {
  const f = $("#ca-rs-file").files[0];
  if (!f) { toast(t("ca.err.rs.file"), "error"); return; }
  const password = $("#ca-rs-pw").value;
  if (!password) { toast(t("ca.err.rs.pw"), "error"); return; }
  const replace = !!(CA.st.exists && $("#ca-rs-replace").checked);
  if (CA.st.exists && !replace) { toast(t("ca.err.rs.replace"), "error"); return; }
  if (replace && CA.st.root_key && !$("#ca-pass-cur").value) { toast(t("ca.err.pass.cur"), "error"); $("#ca-admin-details").open = true; $("#ca-pass-cur").focus(); return; }
  if (replace && !(await uiConfirm(t("ca.rs.confirm"), { danger: true }))) return;
  const btn = $("#btn-ca-restore");
  btn.disabled = true;
  try {
    const data = await f.text();
    CA.st = await api("/api/ca/restore", { method: "POST", json: { data, password, replace, passphrase: $("#ca-pass-cur").value } });
    $("#ca-rs-pw").value = ""; $("#ca-pass-cur").value = ""; $("#ca-rs-replace").checked = false;
    $("#ca-rs-file").value = ""; updateFilePick($("#ca-rs-file"));
    toast(t("ca.rs.done"));
    renderCa();
    loadCaDevices();
  } catch (err) { toast(err.message, "error"); }
  finally { btn.disabled = false; }
}

function renderCaList() {
  const wrap = $("#ca-list");
  wrap.innerHTML = "";
  const list = (CA.st.issued || []).slice().sort((a, b) => (!!a.revoked_at - !!b.revoked_at) || a.not_after - b.not_after);
  if (!list.length) { wrap.appendChild(el("div", "empty-hint", t("ca.list.empty"))); return; }
  const head = el("div", "ca-list-head");
  const lab = el("label", "", "");
  lab.append(el("span", "", t("ca.reason")));
  const sel = el("select", "");
  sel.id = "ca-reason";
  for (const r of CA.st.reasons || ["unspecified"]) sel.appendChild(new Option(t("ca.reason." + r), r));
  if (CA.reason) sel.value = CA.reason;
  sel.onchange = () => { CA.reason = sel.value; };
  lab.append(sel);
  head.append(lab);
  wrap.append(head);
  for (const i of list) {
    const r = el("div", "key-row ca-row" + (i.revoked_at ? " ca-revoked" : ""));
    const meta = el("div", "kmeta");
    const src = t("ca.src." + i.source);
    const node = i.node ? " · " + t("ca.node", { node: i.node }) : "";
    const state = i.revoked_at
      ? `<div class="kfp ca-expired">${esc(t("ca.revoked.at", { date: fmtTime(i.revoked_at), reason: t("ca.reason." + (i.revoke_reason || "unspecified")) }))}</div>`
      : `<div class="kfp ${caLeftCls(i.not_after)}">${esc(t("ca.valid.until", { date: caDate(i.not_after), days: caDaysLeft(i.not_after) }))}</div>`;
    meta.innerHTML = `<div class="kname">${esc(i.common_name)} <span class="kfp">${esc(t("ca.usage." + i.usage))} · ${esc(src)}${esc(node)}</span></div>`
      + `<div class="kfp">${esc((i.sans || []).join(", "))}</div>` + state;
    meta.title = t("ca.serial") + " " + i.serial + "\n" + t("ca.fp") + " " + i.fingerprint + "\n" + t("ca.by", { user: i.created_by, date: fmtTime(i.created_at) })
      + (i.revoked_at ? "\n" + t("ca.revoked.by", { user: i.revoked_by }) : "");
    r.appendChild(meta);
    if (!i.node) {
      const bDl = iconEl("button", "btn small", "download");
      bDl.title = t("ca.dl.cert");
      bDl.onclick = () => download(`/api/ca/issued/${encodeURIComponent(i.serial)}`);
      r.appendChild(bDl);
    }
    if (!i.revoked_at && caDaysLeft(i.not_after) >= 0) {
      const bRv = el("button", "btn small danger", t("ca.revoke"));
      bRv.title = t("ca.revoke.tip");
      bRv.onclick = async () => {
        const reason = $("#ca-reason") ? $("#ca-reason").value : "unspecified";
        if (!(await uiConfirm(t("ca.revoke.confirm", { name: i.common_name, reason: t("ca.reason." + reason) }), { danger: true }))) return;
        try {
          CA.st = await api(`/api/ca/issued/${encodeURIComponent(i.serial)}/revoke`, { method: "POST", json: { reason, node: i.node || "" } });
          renderCa();
          toast(t("ca.revoked.toast"));
        } catch (err) { toast(err.message, "error"); }
      };
      r.appendChild(bRv);
    }
    if (i.source !== "app" && !i.node && (!i.revoked_at || caDaysLeft(i.not_after) < 0)) {
      const bDel = iconEl("button", "btn small danger", "trash-2");
      bDel.title = t("ca.remove");
      bDel.onclick = async () => {
        if (!(await uiConfirm(t("ca.remove.confirm", { name: i.common_name }), { danger: true }))) return;
        try { CA.st = await api(`/api/ca/issued/${encodeURIComponent(i.serial)}`, { method: "DELETE" }); renderCa(); }
        catch (err) { toast(err.message, "error"); }
      };
      r.appendChild(bDel);
    }
    wrap.appendChild(r);
  }
}

function caLines(v) {
  return v.split(/[\n,;]+/).map((x) => x.trim()).filter(Boolean);
}

function caMode() { return $("#ca-mode-csr").checked ? "csr" : "form"; }

function caSyncForm() {
  const csr = caMode() === "csr";
  $("#ca-form-wrap").classList.toggle("hidden", csr);
  $("#ca-csr-wrap").classList.toggle("hidden", !csr);
  document.querySelectorAll("#ca-issue-details .ca-form-only").forEach((n) => n.classList.toggle("hidden", csr));
  $("#ca-p12pw-wrap").classList.toggle("hidden", csr || !$("#ca-format").value.startsWith("p12"));
  $("#ca-sans-label").textContent = t(csr ? "ca.sans.extra" : "ca.sans");
}

function caFromDevice() {
  const d = CA.devs.find((x) => x.id === $("#ca-dev").value);
  if (!d) return;
  $("#ca-cn").value = d.name.slice(0, 64);
  const names = [d.host];
  for (const n of d.mdns_names || []) if (/^[A-Za-z0-9.-]+$/.test(n)) names.push(n.replace(/\.$/, ""));
  $("#ca-sans").value = [...new Set(names)].join("\n");
}

function caSaveFile(f) {
  let blob;
  if (f.b64) {
    const bin = atob(f.b64);
    const u8 = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) u8[i] = bin.charCodeAt(i);
    blob = new Blob([u8], { type: f.mime });
  } else {
    blob = new Blob([f.text], { type: f.mime });
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download = f.name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 10000);
}

function caShowResult(r) {
  let box = $("#ca-result");
  if (!box) {
    box = el("div", "ca-result");
    box.id = "ca-result";
    $("#btn-ca-issue").after(box);
  }
  box.innerHTML = "";
  box.append(el("div", "ca-title", t("ca.result", { name: r.common_name, date: caDate(r.not_after) })));
  const hasKey = r.files.some((f) => f.name.endsWith(".key") || f.name.endsWith(".pfx"));
  if (hasKey) box.append(el("div", "form-hint ca-soon", t("ca.result.key")));
  const btns = el("div", "btn-row");
  for (const f of r.files) {
    const b = el("button", "btn small with-icon");
    b.innerHTML = icon("download", 14) + " " + esc(f.name);
    b.onclick = () => caSaveFile(f);
    btns.append(b);
  }
  box.append(btns);
  if (r.files.length) caSaveFile(r.files[0]);
}

async function caCreate() {
  const pass = $("#ca-pass").value;
  if (pass.length < 12) { toast(t("ca.err.pass"), "error"); return; }
  if (pass !== $("#ca-pass2").value) { toast(t("ca.err.pass2"), "error"); return; }
  const constraints = caLines($("#ca-constraints").value);
  if (!constraints.length && !(await uiConfirm(t("ca.constraints.empty.confirm")))) return;
  const body = { name: $("#ca-name").value.trim() || "AV Pilot", passphrase: pass, constraints, app_cert: $("#ca-app-new").checked };
  const btn = $("#btn-ca-create");
  btn.disabled = true;
  try {
    CA.st = await api("/api/ca", { method: "POST", json: body });
    $("#ca-pass").value = ""; $("#ca-pass2").value = ""; updatePwMatch($("#ca-pass2"));
    toast(t("ca.created"));
    renderCa();
    loadCaDevices();
  } catch (err) { toast(err.message, "error"); }
  finally { btn.disabled = false; }
}

async function caIssue() {
  const csr = caMode() === "csr";
  const body = {
    usage: $("#ca-usage").value,
    days: parseInt($("#ca-days").value, 10) || 397,
    sans: caLines($("#ca-sans").value),
  };
  if (csr) {
    body.csr = $("#ca-csr").value;
    if (!body.csr.trim()) { toast(t("ca.err.csr"), "error"); return; }
  } else {
    body.common_name = $("#ca-cn").value.trim();
    body.format = $("#ca-format").value;
    body.p12_password = $("#ca-p12pw").value;
    if (!body.sans.length) { toast(t("ca.err.sans"), "error"); return; }
    if (body.format.startsWith("p12") && body.p12_password.length < 8) { toast(t("ca.err.p12pw"), "error"); return; }
  }
  const btn = $("#btn-ca-issue");
  btn.disabled = true;
  try {
    const r = await api(csr ? "/api/ca/sign" : "/api/ca/issue", { method: "POST", json: body });
    caShowResult(r);
    toast(t("ca.issued"));
    $("#ca-p12pw").value = "";
    CA.st = await api("/api/ca");
    renderCaList();
  } catch (err) { toast(err.message, "error"); }
  finally { btn.disabled = false; }
}

async function caSetApp() {
  const on = $("#ca-app").checked;
  try {
    CA.st = await api("/api/ca/settings", { method: "PUT", json: { app_cert: on } });
    renderCa();
    toast(t(on ? "ca.app.toast.on" : "ca.app.toast.off"));
  } catch (err) { $("#ca-app").checked = !on; toast(err.message, "error"); }
}

async function caRenew() {
  const pass = $("#ca-pass-cur").value;
  if (!pass) { toast(t("ca.err.pass.cur"), "error"); return; }
  const revokeOld = $("#ca-revoke-old").checked;
  if (!(await uiConfirm(t(revokeOld ? "ca.renew.confirm.revoke" : "ca.renew.confirm"), { danger: true }))) return;
  try {
    CA.st = await api("/api/ca/intermediate", { method: "POST", json: { passphrase: pass, revoke_old: revokeOld } });
    $("#ca-revoke-old").checked = false;
    $("#ca-pass-cur").value = "";
    renderCa();
    toast(t("ca.renewed"));
  } catch (err) { toast(err.message, "error"); }
}

async function caDelete() {
  const pass = $("#ca-pass-cur").value;
  if (!pass && CA.st.root_key) { toast(t("ca.err.pass.cur"), "error"); return; }
  if (!(await uiConfirm(t("ca.delete.confirm"), { danger: true }))) return;
  try {
    CA.st = await api("/api/ca", { method: "DELETE", json: { passphrase: pass } });
    $("#ca-pass-cur").value = "";
    const r = $("#ca-result"); if (r) r.remove();
    renderCa();
    toast(t("ca.deleted"));
  } catch (err) { toast(err.message, "error"); }
}

// ---------------------------------------------------------------------------
// SSH-Zertifizierungsstelle (CA-Stufe 3, seit v1.75)
// ---------------------------------------------------------------------------
const SSHCA = { st: null, groups: [], roles: [] };

async function loadSshCa() {
  try {
    SSHCA.st = await api("/api/sshca");
  } catch (err) { toast(err.message, "error"); return; }
  if (SSHCA.st.admin) {
    try { SSHCA.groups = await api("/api/user-groups"); } catch (_) { SSHCA.groups = []; }
  }
  renderSshCa();
}

function sshcaCopyBtn(text) {
  const b = iconEl("button", "btn small", "copy");
  b.title = t("sshca.copy");
  b.onclick = async () => {
    try { await navigator.clipboard.writeText(text); toast(t("sshca.copied")); }
    catch (_) { uiCopy(t("sshca.copy"), text); }
  };
  return b;
}

function sshcaTime(ts) { return ts ? new Date(ts * 1000).toLocaleString(uiLocale()) : ""; }

function renderSshCa() {
  const c = SSHCA.st;
  const admin = !!c.admin;
  document.querySelectorAll("#keys-pane-sshca .sshca-only-new").forEach((n) => n.classList.toggle("hidden", c.exists || !admin));
  document.querySelectorAll("#keys-pane-sshca .sshca-only-exists").forEach((n) => n.classList.toggle("hidden", !c.exists));
  document.querySelectorAll("#keys-pane-sshca .admin-only.sshca-only-exists").forEach((n) => n.classList.toggle("hidden", !c.exists || !admin));
  const box = $("#sshca-status");
  box.innerHTML = "";
  if (!c.exists) {
    box.appendChild(el("div", "empty-hint", t(admin ? "sshca.none.admin" : "sshca.none")));
    if (admin && c.settings) sshcaFillSettings(c.settings);
    return;
  }
  const card = el("div", "ca-card");
  const row = (label, value, cls) => {
    const r = el("div", "ca-kv");
    r.append(el("span", "ca-k", label), el("span", "ca-v" + (cls ? " " + cls : ""), value));
    return r;
  };
  card.append(el("div", "ca-title", t("sshca.title")));
  card.append(row(t("sshca.origin"), t("sshca.origin." + (c.origin || "own"))));
  card.append(row(t("sshca.user_ca"), c.user_ca_fp, "mono"));
  card.append(row(t("sshca.host_ca"), c.host_ca_fp, "mono"));
  const btns = el("div", "btn-row");
  for (const [f, key] of [["user_ca.pub", "sshca.dl.user"], ["host_ca.pub", "sshca.dl.host"], ["known_hosts", "sshca.dl.kh"], ["revoked_keys", "sshca.dl.rev"]]) {
    const a = el("a", "btn small with-icon");
    a.href = u("/ssh-ca/" + f); a.download = f; a.innerHTML = icon("download", 14) + " " + esc(t(key));
    btns.append(a);
  }
  card.append(btns);
  const how = el("details", "ca-howto");
  how.append(el("summary", "", t("sshca.howto")));
  const hb = el("div", "ca-howto-body");
  hb.innerHTML = t("sshca.howto.html", { user: esc(location.origin + "/ssh-ca/user_ca.pub"), kh: esc(c.known_hosts) });
  how.append(hb);
  card.append(how);
  box.append(card);
  renderSshCaMine();
  if (!admin) return;
  sshcaFillSettings(c.settings);
  renderSshCaHosts();
  renderSshCaList();
  sshcaFillConns();
}

function renderSshCaMine() {
  const c = SSHCA.st;
  const me = c.me;
  const hint = $("#sshca-mine-hint");
  if (!me) { hint.textContent = t("sshca.mine.nouser"); $("#btn-sshca-mine").disabled = true; return; }
  const p = me.principals.length ? me.principals.join(", ") : t("sshca.mine.none");
  let h = t("sshca.mine.hint", { principals: p, hours: c.max_hours });
  if (me.source_address) h += " " + t("sshca.mine.src", { src: me.source_address });
  if (me.force_command) h += " " + t("sshca.mine.force", { cmd: me.force_command });
  if (c.require_mfa && !me.mfa_ok) h += " " + t("sshca.mine.mfa");
  hint.textContent = h;
  $("#btn-sshca-mine").disabled = !me.principals.length || (c.require_mfa && !me.mfa_ok);
  const hrs = $("#sshca-hours");
  hrs.max = c.max_hours;
  if (!hrs.value || +hrs.value > c.max_hours) hrs.value = c.max_hours;
  const sel = $("#sshca-key");
  const cur = sel.value;
  sel.innerHTML = "";
  for (const k of S.keys || []) sel.appendChild(new Option(`${k.name} (${k.key_type})`, k.id));
  sel.appendChild(new Option(t("sshca.mine.paste"), ""));
  if (cur !== undefined && [...sel.options].some((o) => o.value === cur)) sel.value = cur;
  $("#sshca-pub-wrap").classList.toggle("hidden", sel.value !== "");
  const list = $("#sshca-mine-list");
  list.innerHTML = "";
  for (const i of c.mine || []) {
    const r = el("div", "key-row ca-row" + (i.revoked_at ? " ca-revoked" : ""));
    const m = el("div", "kmeta");
    m.innerHTML = `<div class="kname">${esc(t("sshca.serial", { n: i.serial }))} <span class="kfp">${esc(i.principals.join(", "))}</span></div>`
      + `<div class="kfp ${i.revoked_at ? "ca-expired" : ""}">${esc(i.revoked_at ? t("sshca.revoked.at", { date: sshcaTime(i.revoked_at) }) : t("sshca.valid.until", { date: sshcaTime(i.valid_before) }))}</div>`;
    r.append(m);
    list.append(r);
  }
}

async function sshcaIssueMine() {
  const keyId = $("#sshca-key").value;
  const body = { hours: parseInt($("#sshca-hours").value) || 0 };
  if (keyId) body.key_id = keyId; else body.public_key = $("#sshca-pub").value;
  try {
    const r = await api("/api/sshca/user-cert", { method: "POST", json: body });
    mxSaveBlob(r.filename, r.certificate, "text/plain");
    toast(t("sshca.mine.done", { file: r.filename, date: sshcaTime(r.valid_before) }));
    await loadSshCa();
  } catch (err) { toast(err.message, "error"); }
}

function sshcaFillSettings(s) {
  if (!s) return;
  $("#sshca-set-user-hours").value = s.user_hours;
  $("#sshca-set-conn-min").value = s.conn_minutes;
  $("#sshca-set-host-days").value = s.host_days;
  $("#sshca-set-username").checked = !!s.include_username;
  $("#sshca-set-mfa").checked = !!s.require_mfa;
  $("#sshca-set-strict").checked = !!s.hosts_require_cert;
  SSHCA.roles = (s.roles || []).map((r) => Object.assign({}, r));
  renderSshCaRoles();
}

function renderSshCaRoles() {
  const wrap = $("#sshca-roles");
  wrap.innerHTML = "";
  if (!SSHCA.roles.length) wrap.append(el("div", "empty-hint", t("sshca.roles.empty")));
  SSHCA.roles.forEach((r, idx) => {
    const row = el("div", "sshca-role");
    const g = el("select", "");
    for (const gr of SSHCA.groups) g.appendChild(new Option(gr.name + (gr.admin ? " (Admin)" : ""), gr.id));
    g.value = r.group || (SSHCA.groups[0] && SSHCA.groups[0].id) || "";
    r.group = g.value;
    g.onchange = () => { r.group = g.value; };
    const field = (key, ph, val, on) => {
      const lab = el("label", "", "");
      lab.append(el("span", "", t(key)));
      const inp = el("input", "");
      inp.type = "text"; inp.placeholder = ph; inp.value = val || "";
      inp.oninput = () => on(inp.value);
      lab.append(inp);
      return lab;
    };
    const lg = el("label", "", "");
    lg.append(el("span", "", t("sshca.role.group")), g);
    const del = iconEl("button", "btn small danger", "trash-2");
    del.title = t("sshca.role.del");
    del.onclick = () => { SSHCA.roles.splice(idx, 1); renderSshCaRoles(); };
    row.append(lg,
      field("sshca.role.principals", "admin, av-ops", (r.principals || []).join(", "), (v) => { r.principals = v.split(/[,\s]+/).filter(Boolean); }),
      field("sshca.role.src", "10.0.0.0/8", r.source_address, (v) => { r.source_address = v; }),
      field("sshca.role.force", "", r.force_command, (v) => { r.force_command = v; }),
      del);
    wrap.append(row);
  });
}

async function sshcaSaveSettings() {
  const body = {
    user_hours: parseInt($("#sshca-set-user-hours").value) || 0,
    conn_minutes: parseInt($("#sshca-set-conn-min").value) || 0,
    host_days: parseInt($("#sshca-set-host-days").value) || 0,
    include_username: $("#sshca-set-username").checked,
    require_mfa: $("#sshca-set-mfa").checked,
    hosts_require_cert: $("#sshca-set-strict").checked,
    roles: SSHCA.roles.map((r) => ({ group: r.group, principals: r.principals || [], source_address: r.source_address || "", force_command: r.force_command || "" })),
  };
  try {
    SSHCA.st = await api("/api/sshca/settings", { method: "PUT", json: body });
    renderSshCa();
    toast(t("sshca.saved"));
  } catch (err) { toast(err.message, "error"); }
}

function sshcaFillConns() {
  const sel = $("#sshca-conn");
  const cur = sel.value;
  sel.innerHTML = "";
  const conns = (S.connections || []).filter((c) => (c.protocol || "ssh") === "ssh").sort((a, b) => a.name.localeCompare(b.name));
  for (const c of conns) sel.appendChild(new Option(`${c.name} (${c.username}@${c.host}:${c.port})`, c.id));
  if (!conns.length) sel.appendChild(new Option(t("sshca.setup.noconn"), ""));
  if (cur && conns.some((c) => c.id === cur)) sel.value = cur;
}

async function sshcaSetup(run) {
  const conn_id = $("#sshca-conn").value;
  if (!conn_id) { toast(t("sshca.setup.noconn"), "error"); return; }
  const body = {
    conn_id, run,
    user_ca: $("#sshca-do-user").checked,
    host_cert: $("#sshca-do-host").checked,
    revoked: $("#sshca-do-rev").checked,
    names: $("#sshca-names").value.split(",").map((s) => s.trim()).filter(Boolean),
  };
  if (run && !(await uiConfirm(t("sshca.setup.confirm", { name: $("#sshca-conn").selectedOptions[0].textContent })))) return;
  const out = $("#sshca-setup-out");
  out.innerHTML = "";
  out.append(el("div", "form-hint", t("sshca.setup.busy")));
  try {
    const r = await api("/api/sshca/setup", { method: "POST", json: body });
    out.innerHTML = "";
    const res = el("div", "ca-result");
    if (run) {
      res.append(el("div", "ca-title " + (r.ok ? "" : "ca-expired"), t(r.ok ? "sshca.setup.ok" : "sshca.setup.fail")));
      const pre = el("pre", "sshca-pre", r.output || "");
      res.append(pre);
    } else {
      const head = el("div", "btn-row");
      head.append(el("div", "ca-title", t("sshca.setup.script.title")), sshcaCopyBtn(r.script));
      res.append(head, el("pre", "sshca-pre", r.script));
    }
    if (r.host_certificate) {
      const hc = el("div", "btn-row");
      hc.append(el("span", "form-hint", t("sshca.setup.hostcert", { date: sshcaTime(r.valid_before) })), sshcaCopyBtn(r.host_certificate));
      res.append(hc);
    }
    out.append(res);
    await loadSshCa();
  } catch (err) { out.innerHTML = ""; toast(err.message, "error"); }
}

function renderSshCaHosts() {
  const wrap = $("#sshca-hosts");
  wrap.innerHTML = "";
  const list = SSHCA.st.hosts || [];
  if (!list.length) { wrap.append(el("div", "empty-hint", t("sshca.hosts.empty"))); return; }
  for (const h of list) {
    const r = el("div", "key-row ca-row");
    const m = el("div", "kmeta");
    const left = Math.floor((h.valid_before * 1000 - Date.now()) / 86400000);
    m.innerHTML = `<div class="kname">${esc(h.conn_name)} <span class="kfp">${esc(h.host)}:${h.port}</span></div>`
      + `<div class="kfp">${esc(h.principals.join(", "))}</div>`
      + `<div class="kfp ${left < 0 ? "ca-expired" : left < 30 ? "ca-soon" : ""}">${esc(t("sshca.valid.until", { date: sshcaTime(h.valid_before) }))} · ${esc(h.installed_at ? t("sshca.hosts.installed", { date: sshcaTime(h.installed_at) }) : t("sshca.hosts.notinstalled"))}</div>`;
    m.title = h.fingerprint;
    r.append(m);
    wrap.append(r);
  }
}

function renderSshCaList() {
  const wrap = $("#sshca-list");
  wrap.innerHTML = "";
  const list = SSHCA.st.issued || [];
  if (!list.length) { wrap.append(el("div", "empty-hint", t("sshca.list.empty"))); return; }
  const now = Date.now() / 1000;
  for (const i of list) {
    const r = el("div", "key-row ca-row" + (i.revoked_at ? " ca-revoked" : ""));
    const m = el("div", "kmeta");
    const what = i.kind === "host" ? i.target : i.principals.join(", ") + (i.target ? " → " + i.target : "");
    const state = i.revoked_at ? t("sshca.revoked.at", { date: sshcaTime(i.revoked_at) })
      : i.valid_before < now ? t("sshca.expired") : t("sshca.valid.until", { date: sshcaTime(i.valid_before) });
    m.innerHTML = `<div class="kname">${esc(t("sshca.kind." + i.kind))} · ${esc(i.user)} <span class="kfp">${esc(t("sshca.serial", { n: i.serial }))}</span></div>`
      + `<div class="kfp">${esc(what)}</div><div class="kfp ${i.revoked_at || i.valid_before < now ? "ca-expired" : ""}">${esc(sshcaTime(i.valid_after))} – ${esc(state)}</div>`;
    m.title = i.key_id + "\n" + i.fingerprint;
    r.append(m);
    if (i.kind === "user" && !i.revoked_at && i.valid_before > now) {
      const b = el("button", "btn small danger", t("sshca.revoke"));
      b.onclick = async () => {
        if (!(await uiConfirm(t("sshca.revoke.confirm", { n: i.serial, user: i.user }), { danger: true }))) return;
        try { SSHCA.st = await api(`/api/sshca/issued/${i.serial}/revoke`, { method: "POST", json: {} }); renderSshCa(); toast(t("sshca.revoked.toast")); }
        catch (err) { toast(err.message, "error"); }
      };
      r.append(b);
    }
    wrap.append(r);
  }
}

async function sshcaCreate(imp) {
  const body = imp ? { import_user_key: $("#sshca-imp-user").value, import_host_key: $("#sshca-imp-host").value } : {};
  try {
    SSHCA.st = await api("/api/sshca", { method: "POST", json: body });
    $("#sshca-imp-user").value = ""; $("#sshca-imp-host").value = "";
    await loadSshCa();
    toast(t("sshca.created"));
  } catch (err) { toast(err.message, "error"); }
}

async function sshcaDelete() {
  if (!(await uiConfirm(t("sshca.delete.confirm"), { danger: true }))) return;
  try { SSHCA.st = await api("/api/sshca", { method: "DELETE" }); await loadSshCa(); }
  catch (err) { toast(err.message, "error"); }
}

function setupSshCa() {
  $("#btn-sshca-create").onclick = () => sshcaCreate(false);
  $("#btn-sshca-import").onclick = () => sshcaCreate(true);
  $("#btn-sshca-mine").onclick = sshcaIssueMine;
  $("#sshca-key").onchange = () => $("#sshca-pub-wrap").classList.toggle("hidden", $("#sshca-key").value !== "");
  $("#btn-sshca-role-add").onclick = () => { SSHCA.roles.push({ group: "", principals: [] }); renderSshCaRoles(); };
  $("#btn-sshca-save").onclick = sshcaSaveSettings;
  $("#btn-sshca-run").onclick = () => sshcaSetup(true);
  $("#btn-sshca-script").onclick = () => sshcaSetup(false);
  $("#btn-sshca-delete").onclick = sshcaDelete;
}

function setupCa() {
  setupSshCa();
  document.querySelectorAll("#modal-keys [data-keys-tab]").forEach((b) => { b.onclick = () => showKeysTab(b.dataset.keysTab); });
  $("#btn-ca-create").onclick = caCreate;
  $("#btn-ca-issue").onclick = caIssue;
  $("#ca-mode-form").onchange = caSyncForm;
  $("#ca-mode-csr").onchange = caSyncForm;
  $("#ca-format").onchange = caSyncForm;
  $("#ca-dev").onchange = caFromDevice;
  $("#ca-app").onchange = caSetApp;
  $("#btn-ca-renew").onclick = caRenew;
  $("#btn-ca-delete").onclick = caDelete;
  $("#btn-ca-root-crl").onclick = caRootCrl;
  $("#btn-ca-crl-save").onclick = caSaveCrlUrls;
  $("#btn-ca-crl-suggest").onclick = () => { $("#ca-crl-urls").value = caCrlSuggest(); caSaveCrlUrls(); };
  $("#btn-ca-partner").onclick = caPartner;
  $("#ca-imp-int").onchange = caSyncImport;
  $("#ca-imp-root").onchange = caSyncImport;
  $("#btn-ca-imp-csr").onclick = caImportCsr;
  $("#btn-ca-import").onclick = caImport;
  $("#btn-ca-backup").onclick = caBackup;
  $("#btn-ca-restore").onclick = caRestore;
  caSyncForm();
  caSyncImport();
}

// ---------------------------------------------------------------------------
// Archiv / Export / Import
// ---------------------------------------------------------------------------
function openArchiveModal() {
  $("#bk-section").classList.toggle("hidden", !S.isAdmin);
  if (S.isAdmin) renderBackups();
  renderArchives();
  $("#arc-content").value = "";
  $("#modal-archive").classList.remove("hidden");
}

// ---------------------------------------------------------------------------
// Komplett-Sicherung (alle Daten, für Updates und Umzug auf einen neuen Controller)
// ---------------------------------------------------------------------------
const BK = { data: null };

function bkKindLabel(k) {
  return t({ manual: "bk.kind.manual", auto: "bk.kind.auto", "pre-restore": "bk.kind.prerestore" }[k] || "bk.kind.invalid");
}

/* Datenstand einer Sicherung (nicht die Version, die sie geschrieben hat). */
function bkDataVersion(b) {
  return b.data_version || (b.kind === "manual" ? b.app_version : "");
}
function bkDataLabel(b) {
  const v = bkDataVersion(b);
  return v ? t("bk.datafrom", { v }) : t("bk.datafrom.old");
}

async function renderBackups() {
  const list = $("#bk-list");
  let d;
  try { d = await api("/api/backups"); } catch (err) { toast(err.message, "error"); return; }
  BK.data = d;
  const info = $("#bk-info");
  const dv = d.data_version || t("bk.dv.unknown");
  info.innerHTML = "";
  const line = (icon, txt) => { const p = el("div", "bk-line"); p.appendChild(iconEl("span", "", icon)); p.appendChild(el("span", "", txt)); info.appendChild(p); };
  line("server", t("bk.info.version", { v: d.version, dv }));
  line("hard-drive", t("bk.info.space", { data: fmtSize(d.data_bytes), free: d.free_bytes == null ? "?" : fmtSize(d.free_bytes) }));
  line("refresh-cw", d.auto ? t("bk.info.auto.on", { n: d.keep }) : t("bk.info.auto.off"));
  if (d.last_restore) {
    const lr = d.last_restore;
    line(lr.ok ? "circle-check" : "triangle-alert", lr.ok
      ? t("bk.info.restored", { name: lr.name, v: lr.backup_version, when: fmtTime(lr.restored_at) })
      : t("bk.info.restorefail", { name: lr.name, err: srvText(lr.error) || "" }));
  }
  $("#bk-sz-history").textContent = d.history_bytes ? `(${fmtSize(d.history_bytes)})` : "";
  $("#bk-sz-firmware").textContent = d.firmware_bytes ? `(${fmtSize(d.firmware_bytes)})` : "";
  $("#bk-sz-logs").textContent = d.logs_bytes ? `(${fmtSize(d.logs_bytes)})` : "";
  // Handbücher: nur fragen, wenn Dateien vorhanden sind; keine Vorauswahl (bewusste Antwort)
  $("#bk-man").classList.toggle("hidden", !d.manuals_bytes);
  $("#bk-sz-manuals").textContent = d.manuals_bytes ? `(${fmtSize(d.manuals_bytes)})` : "";
  $("#bk-man-yes").checked = false;
  $("#bk-man-no").checked = false;
  list.innerHTML = "";
  if (!d.backups.length) { list.appendChild(el("div", "empty-hint", t("bk.empty"))); return; }
  const targets = (d.targets || []).filter((x) => x.available);
  for (const b of d.backups) {
    const row = el("div", "key-row bk-row");
    row.dataset.name = b.name;
    const meta = el("div", "kmeta");
    const name = el("div", "kname");
    name.appendChild(iconEl("span", "bk-lock", b.encrypted ? "lock" : "shield-off"));
    name.appendChild(document.createTextNode(" " + (b.note || b.name)));
    const badge = el("span", "bk-kind bk-kind-" + b.kind, bkKindLabel(b.kind));
    name.appendChild(badge);
    meta.appendChild(name);
    const parts = [b.created_at ? fmtTime(b.created_at) : "", b.kind === "invalid" ? "" : bkDataLabel(b), fmtSize(b.size)];
    if (b.includes) {
      const inc = [];
      if (b.includes.history) inc.push(t("bk.inc.history"));
      if (b.includes.firmware) inc.push(t("bk.inc.firmware"));
      if (b.includes.logs) inc.push(t("bk.inc.logs"));
      if (b.includes.manuals) inc.push(t("bk.inc.manuals"));
      parts.push(inc.length ? "+ " + inc.join(", ") : t("bk.inc.none"));
    }
    meta.appendChild(el("div", "kfp", parts.filter(Boolean).join(" · ")));
    if (b.note) meta.appendChild(el("div", "kfp", b.name));
    if (b.error) meta.appendChild(el("div", "kfp bk-err", srvText(b.error)));
    row.appendChild(meta);
    if (b.encrypted) {
      const bDl = iconEl("button", "btn small", "download");
      bDl.title = t("bk.download");
      bDl.onclick = () => download(`/api/backups/${encodeURIComponent(b.name)}`, b.name);
      row.appendChild(bDl);
      if (targets.length) {
        const bCp = iconEl("button", "btn small", "usb");
        bCp.title = t("bk.copy.tip", { target: targets.map((x) => x.path).join(", ") });
        bCp.onclick = () => copyBackup(b, targets);
        row.appendChild(bCp);
      }
    }
    if (b.kind !== "invalid") {
      const bRes = el("button", "btn small danger", t("bk.restore"));
      bRes.onclick = () => restoreBackup(b);
      row.appendChild(bRes);
    }
    const bDel = iconEl("button", "btn small danger", "trash-2");
    bDel.title = t("common.delete");
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("bk.delete.confirm", { name: b.name }), { danger: true }))) return;
      try { await api(`/api/backups/${encodeURIComponent(b.name)}`, { method: "DELETE" }); renderBackups(); }
      catch (err) { toast(err.message, "error"); }
    };
    row.appendChild(bDel);
    list.appendChild(row);
  }
}

async function createBackup() {
  const pass = $("#bk-pass").value;
  if (pass.length < 8) { toast(t("bk.pass.short"), "error"); $("#bk-pass").focus(); return; }
  if (pass !== $("#bk-pass2").value) { toast(t("bk.pass.mismatch"), "error"); $("#bk-pass2").focus(); return; }
  const askMan = !$("#bk-man").classList.contains("hidden");
  if (askMan && !$("#bk-man-yes").checked && !$("#bk-man-no").checked) {
    toast(t("bk.manuals.ask"), "error");
    $("#bk-man").classList.add("bk-man-need");
    $("#bk-man-yes").focus();
    return;
  }
  $("#bk-man").classList.remove("bk-man-need");
  const btn = $("#btn-bk-create");
  btn.disabled = true;
  $("#bk-status").textContent = t("bk.creating");
  try {
    const r = await api("/api/backups", {
      method: "POST",
      json: {
        passphrase: pass,
        note: $("#bk-note").value.trim(),
        history: $("#bk-inc-history").checked,
        firmware: $("#bk-inc-firmware").checked,
        logs: $("#bk-inc-logs").checked,
        manuals: askMan && $("#bk-man-yes").checked,
      },
    });
    $("#bk-status").textContent = t("bk.created", { name: r.name, size: fmtSize(r.size) });
    $("#bk-pass2").value = "";
    updatePwMatch($("#bk-pass2"));
    $("#bk-note").value = "";
    await renderBackups();
  } catch (err) {
    $("#bk-status").textContent = "";
    toast(err.message, "error");
  } finally { btn.disabled = false; }
}

async function uploadBackup() {
  const input = $("#bk-file");
  const file = input.files[0];
  if (!file) return;
  $("#bk-status").textContent = t("bk.uploading", { size: fmtSize(file.size) });
  try {
    const r = await fetch(`/api/backups/upload?filename=${encodeURIComponent(file.name)}`, {
      method: "PUT",
      headers: { Authorization: "Bearer " + S.token, "Content-Type": "application/octet-stream" },
      body: file,
    });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(srvText(j.error) || `HTTP ${r.status}`);
    $("#bk-status").textContent = t("bk.uploaded", { name: j.name, v: j.app_version });
    await renderBackups();
  } catch (err) {
    $("#bk-status").textContent = "";
    toast(err.message, "error");
  } finally { resetFilePick(input); }
}

async function copyBackup(b, targets) {
  let target = targets[0].path;
  if (targets.length > 1) {
    const i = await uiPick(t("bk.copy.pick2"), targets.map((x) => ({ label: x.path })), { okText: t("dlg.copyto") });
    if (i === null) return;
    target = targets[i].path;
  }
  try {
    const r = await api(`/api/backups/${encodeURIComponent(b.name)}/copy`, { method: "POST", json: { target } });
    toast(t("bk.copied", { path: r.path }));
  } catch (err) { toast(err.message, "error"); }
}

async function restoreBackup(b) {
  const pass = $("#bk-pass").value;
  if (b.encrypted && !pass) { toast(t("bk.restore.needpass"), "error"); $("#bk-pass").focus(); return; }
  const when = b.created_at ? fmtTime(b.created_at) : "";
  if (!(await uiConfirm(t("bk.restore.confirm", { name: b.note || b.name, when, data: bkDataLabel(b) }), { danger: true }))) return;
  $("#bk-status").textContent = t("bk.restoring");
  try {
    await api(`/api/backups/${encodeURIComponent(b.name)}/restore`, {
      method: "POST",
      json: { passphrase: b.encrypted ? pass : null },
    });
  } catch (err) {
    $("#bk-status").textContent = "";
    toast(err.message, "error");
    return;
  }
  waitForRestart();
}

/* Nach der Wiederherstellung: warten, bis die App neu gestartet ist, dann neu laden. */
function waitForRestart() {
  const ov = el("div", "bk-restart");
  ov.innerHTML = `<div class="bk-restart-box"><div class="bk-spin"></div><div>${esc(t("bk.restarting"))}</div></div>`;
  document.body.appendChild(ov);
  const t0 = Date.now();
  let seenDown = false;
  const tick = async () => {
    let up = false;
    try { const r = await fetch("/healthz", { cache: "no-store" }); up = r.status === 200 || r.status === 503; } catch (_) { up = false; }
    if (!up) seenDown = true;
    if (up && (seenDown || Date.now() - t0 > 20000)) { location.reload(); return; }
    if (Date.now() - t0 > 10 * 60 * 1000) { ov.querySelector(".bk-restart-box > div:last-child").textContent = t("bk.restart.slow"); return; }
    setTimeout(tick, 2000);
  };
  setTimeout(tick, 2500);
}

async function doExport() {
  const secrets = $("#exp-secrets").checked;
  if (secrets && !(await uiConfirm(t("arch.export.warn"), { danger: true }))) return;
  download(`/api/export?secrets=${secrets ? 1 : 0}`).then(() => toast(t("arch.export.done")));
}

async function renderArchives() {
  const wrap = $("#archives-list");
  wrap.innerHTML = "";
  let archives = [];
  try { archives = await api("/api/archives"); } catch (err) { toast(t("toast.error.prefix.archive") + err.message, "error"); }
  if (archives.length === 0) {
    wrap.appendChild(el("div", "empty-hint", t("arch.empty")));
    return;
  }
  for (const a of archives) {
    const row = el("div", "key-row");
    const meta = el("div", "kmeta");
    const date = a.created_at ? fmtTime(a.created_at) : "";
    meta.innerHTML = `<div class="kname">${esc(a.name)}</div><div class="kfp">${date} · ${esc(bytesFmt(a.size))}</div>`;
    row.appendChild(meta);
    const bDl = iconEl("button", "btn small", "download");
    bDl.title = t("arch.download");
    bDl.onclick = () => download(`/api/archives/${encodeURIComponent(a.name)}`, a.name);
    const bMerge = el("button", "btn small", t("arch.merge"));
    bMerge.onclick = async () => {
      try {
        const r = await api(`/api/archives/${encodeURIComponent(a.name)}/restore`, {
          method: "POST",
          json: { mode: "merge", passphrase: $("#arc-passphrase").value || null },
        });
        await loadState();
        toast(t("arch.restored", { imported: r.imported, skipped: r.skipped }));
      } catch (err) { toast(t("toast.error.prefix.archive") + err.message, "error"); }
    };
    const bReplace = el("button", "btn small danger", t("arch.replace"));
    bReplace.title = t("arch.replace.title");
    bReplace.onclick = async () => {
      if (!(await uiConfirm(t("arch.replace.confirm", { name: a.name }), { danger: true }))) return;
      try {
        const r = await api(`/api/archives/${encodeURIComponent(a.name)}/restore`, {
          method: "POST",
          json: { mode: "replace", passphrase: $("#arc-passphrase").value || null },
        });
        await loadState();
        toast(t("arch.replaced", { imported: r.imported }));
      } catch (err) { toast(t("toast.error.prefix.archive") + err.message, "error"); }
    };
    const bDel = iconEl("button", "btn small danger", "trash-2");
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("arch.delete.confirm", { name: a.name }), { danger: true }))) return;
      try { await api(`/api/archives/${encodeURIComponent(a.name)}`, { method: "DELETE" }); renderArchives(); }
      catch (err) { toast(t("toast.error.prefix.archive") + err.message, "error"); }
    };
    row.append(bDl, bMerge, bReplace, bDel);
    wrap.appendChild(row);
  }
}

async function createArchive() {
  try {
    const r = await api("/api/archives", {
      method: "POST",
      json: { passphrase: $("#arc-passphrase").value || null },
    });
    toast(t("arch.created", { name: r.name }));
    renderArchives();
  } catch (err) { toast(t("toast.error.prefix.archive") + err.message, "error"); }
}

async function doArchiveImport() {
  const content = $("#arc-content").value.trim();
  if (!content) { toast(t("arch.import.empty"), "error"); return; }
  const mode = $("#arc-replace").checked ? "replace" : "merge";
  if (mode === "replace" && !(await uiConfirm(t("arch.import.replace.confirm"), { danger: true }))) return;
  try {
    const r = await api("/api/import/archive", {
      method: "POST",
      json: { content, mode, passphrase: $("#arc-import-pass").value || null },
    });
    await loadState();
    toast(t("arch.import.done", { mode, imported: r.imported, skipped: r.skipped }));
    $("#arc-content").value = "";
  } catch (err) { toast(err.message, "error"); }
}

// ---------------------------------------------------------------------------
// Seitenleiste: Breite ziehen, ausblenden, links/rechts andocken
// ---------------------------------------------------------------------------
const Sidebar = {
  load() {
    const ws = $("#workspace");
    const width = parseInt(localStorage.getItem("avpilot_sidebar_width") || "280");
    $("#sidebar").style.width = Math.min(600, Math.max(180, width)) + "px";
    ws.classList.toggle("sidebar-hidden", localStorage.getItem("avpilot_sidebar_hidden") === "1");
    ws.classList.toggle("sidebar-right", localStorage.getItem("avpilot_sidebar_right") === "1");
    this.updateArrows();
  },
  save() {
    localStorage.setItem("avpilot_sidebar_width", String(parseInt($("#sidebar").style.width) || 280));
    localStorage.setItem("avpilot_sidebar_hidden", $("#workspace").classList.contains("sidebar-hidden") ? "1" : "0");
    localStorage.setItem("avpilot_sidebar_right", $("#workspace").classList.contains("sidebar-right") ? "1" : "0");
  },
  updateArrows() {
    const right = $("#workspace").classList.contains("sidebar-right");
    $("#btn-hide").innerHTML = icon(right ? "chevrons-right" : "chevrons-left");
    $("#btn-sidebar").classList.toggle("primary", !$("#workspace").classList.contains("sidebar-hidden"));
  },
  toggle() {
    $("#workspace").classList.toggle("sidebar-hidden");
    this.updateArrows();
    this.save();
    window.dispatchEvent(new Event("resize"));
  },
  dock() {
    $("#workspace").classList.toggle("sidebar-right");
    this.updateArrows();
    this.save();
  },
  initDrag() {
    const resizer = $("#sidebar-resizer");
    const sidebar = $("#sidebar");
    const right = () => $("#workspace").classList.contains("sidebar-right");
    resizer.addEventListener("mousedown", (e) => {
      e.preventDefault();
      resizer.classList.add("dragging");
      const startX = e.clientX;
      const startW = sidebar.getBoundingClientRect().width;
      const onMove = (ev) => {
        const dx = ev.clientX - startX;
        const w = Math.min(600, Math.max(180, startW + (right() ? -dx : dx)));
        sidebar.style.width = w + "px";
        window.dispatchEvent(new Event("resize"));
      };
      const onUp = () => {
        resizer.classList.remove("dragging");
        document.removeEventListener("mousemove", onMove);
        document.removeEventListener("mouseup", onUp);
        Sidebar.save();
      };
      document.addEventListener("mousemove", onMove);
      document.addEventListener("mouseup", onUp);
    });
  },
};

// ---------------------------------------------------------------------------
// Hilfe / Bedienungsanleitung
// ---------------------------------------------------------------------------
const HELP_SECTIONS = 17;

// Nachschlagen: Inhaltsverzeichnis + alle Abschnitte
function buildHelp() {
  const wrap = $("#help-content");
  wrap.innerHTML = "";
  const toc = el("nav", "help-toc");
  toc.appendChild(el("div", "help-toc-title", t("help.toc")));
  const list = el("div", "help-toc-list");
  toc.appendChild(list);
  wrap.appendChild(toc);
  for (let i = 1; i <= HELP_SECTIONS; i++) {
    const h = el("h2", "", t(`help.s${i}.title`));
    h.id = `help-s${i}`;
    const div = el("div");
    // [i:name] im Hilfetext → Lucide-Icon wie in der Oberfläche
    div.innerHTML = t(`help.s${i}.html`).replace(/\[i:([a-z0-9-]+)\]/g, (_, n) => inlineIcon(n));
    wrap.append(h, div);
    const a = el("button", "help-toc-link", t(`help.s${i}.title`));
    a.type = "button";
    a.onclick = () => h.scrollIntoView({ behavior: "smooth", block: "start" });
    list.appendChild(a);
  }
}

// Anleitungen: bebilderte Abläufe. Bilder liegen je Sprache unter static/help/<de|en|fr>/;
// die roten Nummern im Bild entsprechen den <ol class="hs">-Schritten in help.g.<id>.s<n>.
const HELP_GUIDES = [
  { id: "start", doc: 1, icon: "log-in", steps: ["login", "pwchange", "main"] },
  // Einrichtungsassistent für Admins (Bilder: scripts/doku-screenshots/t_setup.js)
  { id: "setup", doc: 34, icon: "list-checks", admin: true, steps: ["setup-1", "setup-2", "setup-3"] },
  { id: "conn", doc: 2, icon: "plus", steps: ["conn"] },
  // Übersicht, Suche, Mehrfachauswahl (Texte in i18n-ux.js, Bilder: scripts/doku-screenshots/v_ux.js)
  { id: "ux", doc: 36, icon: "search", steps: ["ux-home", "ux-search", "ux-bulk"] },
  { id: "devview", doc: 20, icon: "activity", steps: ["devview", "devview2"] },
  // Inventarliste nach Gruppen (Bilder: scripts/doku-screenshots/s_inventory.js)
  { id: "inventory", doc: 33, icon: "clipboard-list", steps: ["inventory", "inventory-export"] },
  { id: "status", doc: 31, icon: "monitor", steps: ["status", "status-links", "status-ack", "status-nets", "status-widgets2", "status-widgets"] },
  { id: "device", doc: 3, icon: "network-tree", admin: true, steps: ["dev-new", "tree", "access"] },
  { id: "disc", doc: 4, icon: "radar", admin: true, steps: ["disc", "disc2", "disc-light", "disc-plat"] },
  { id: "cstd", doc: 18, icon: "star", admin: true, steps: ["cstd", "cstd-test", "cstd-disc"] },
  { id: "monitor", doc: 5, icon: "activity", admin: true, steps: ["snmp", "monitor"] },
  { id: "alerts", doc: 11, icon: "bell-ring", admin: true, steps: ["metrics", "alerts", "thresholds", "rules", "rule-edit"] },
  { id: "traps", doc: 6, icon: "bell", admin: true, steps: ["traps", "trapset", "mail", "mail2", "smtp"] },
  { id: "db", doc: 7, icon: "database", admin: true, steps: ["db"] },
  { id: "logs", doc: 10, icon: "scroll-text", admin: true, steps: ["logs", "logs-archive"] },
  { id: "users", doc: 8, icon: "users", admin: true, steps: ["users", "newuser", "readonly"] },
  { id: "pw", doc: 9, icon: "key-round", steps: ["pw"] },
  // Hilfe → Persönlich (Bilder: scripts/doku-screenshots/o_prefs.js)
  { id: "prefs", doc: 30, icon: "user", steps: ["prefs"] },
  { id: "ca", doc: 21, icon: "shield-check", admin: true, steps: ["ca-create", "ca-status", "ca-issue", "ca-revoke", "ca-backup", "ca-import", "ca-partner"] },
  { id: "sshca", doc: 32, icon: "lock", admin: true, steps: ["sshca-mine", "sshca-roles", "sshca-setup", "sshca-conn"] },
  { id: "backup", doc: 22, icon: "database", admin: true, steps: ["backup-create", "backup-list", "backup-restart"] },
  { id: "macros", doc: 25, icon: "square-code", steps: ["mx-lib", "mx-edit", "mx-export"] },
  { id: "devapi", doc: 26, icon: "plug", steps: ["da-exec", "da-setup"] },
  { id: "fwinst", doc: 23, icon: "calendar-clock", admin: true, steps: ["fw-repo", "fw-install", "fw-template", "fw-log"] },
  { id: "manuals", doc: 24, icon: "book-open", steps: ["manuals", "manuals-add", "manuals-backup"] },
  // Streams ansehen mit VLC (Bilder: scripts/doku-screenshots/u_streams.js)
  { id: "streams", doc: 35, icon: "tv-minimal-play", steps: ["streams", "streams-helper"] },
  // Admin-Menü „Einstellungen“ (Bilder: scripts/doku-screenshots/m_appcfg.js)
  { id: "appcfg", doc: 27, icon: "settings", admin: true, steps: ["acfg-params", "acfg-edit", "acfg-guard", "acfg-more"] },
  // Installation unter Linux (Schaubilder: scripts/doku-screenshots/n_install.js)
  { id: "install", doc: 28, icon: "download", admin: true, steps: ["inst-choose", "inst-linux", "inst-docker"] },
  // Einrichtung per Umgebungsvariablen (Schaubilder aus scripts/doku-screenshots/f_env.js,
  // Systemzustand-Fotos aus g_env.js)
  { id: "envbase", doc: 12, icon: "sliders-horizontal", admin: true, steps: ["env-where", "env-format", "env-check"] },
  { id: "peer", doc: 13, icon: "arrow-left-right", admin: true, steps: ["peer-plan", "peer-vars", "peer-steps", "peer-ok", "peer-traps"] },
  { id: "h247", doc: 14, icon: "radio-tower", admin: true, steps: ["hb-vars", "hb-ok"] },
  { id: "access", doc: 15, icon: "shield-check", admin: true, steps: ["net-vars", "tls-vars", "fwd-vars"] },
  { id: "servers", doc: 16, icon: "server", admin: true, steps: ["srv-vars", "trap-vars"] },
  { id: "storage", doc: 17, icon: "hard-drive", admin: true, steps: ["arch-vars", "logs-archive", "ret-vars", "misc-vars"] },
].sort((a, b) => a.doc - b.doc);
// Nummer = Nummer der Anleitung im Handbuch (docs/anleitungen/NN-*.md, seit v1.90), damit
// Hilfe und Handbuch dieselbe Zählung haben; Anleitungen ohne Hilfe-Gegenstück (19, 29) fehlen hier
// Ablaufgrafik: Discovery → Inventar → Überwachung → Schwellwerte → Traps/E-Mail → Datenbank
const HELP_FLOW = [["disc", "radar"], ["device", "network-tree"], ["monitor", "activity"], ["alerts", "bell-ring"], ["traps", "bell"], ["db", "database"]];

// Hilfe-Bilder je Sprache (static/help/<lang>/); fehlt ein Bild, nimmt das <img> das englische (onerror)
function helpImg(name, lang = LANG) {
  return `help/${I18N_STRINGS[lang] ? lang : "en"}/${name}.png`;
}

function helpHtml(key) {
  const d = el("div", "help-step-text");
  d.innerHTML = t(key).replace(/\[i:([a-z0-9-]+)\]/g, (_, n) => inlineIcon(n));
  // Nummerierung an die Markierungen im Bild anpassen (start="6" → Zähler ab 6)
  d.querySelectorAll("ol.hs").forEach((ol) => {
    const st = parseInt(ol.getAttribute("start") || "1", 10);
    ol.style.counterReset = `hs ${st - 1}`;
  });
  return d;
}

function buildGuides(id) {
  const wrap = $("#help-guides");
  wrap.innerHTML = "";
  wrap.scrollTop = 0;
  const g = HELP_GUIDES.find((x) => x.id === id);
  if (!g) {
    wrap.appendChild(el("p", "help-intro", t("help.guides.intro")));
    // Ablaufgrafik
    const flow = el("div", "help-flow");
    flow.appendChild(el("div", "help-flow-title", t("help.flow.title")));
    const row = el("div", "help-flow-row");
    HELP_FLOW.forEach(([gid, ic], i) => {
      if (i) row.appendChild(iconEl("span", "help-flow-arrow", "move-right", 18));
      const b = el("button", "help-flow-step");
      b.type = "button";
      b.innerHTML = `<span class="help-flow-num">${i + 1}</span>${icon(ic, 22)}<span class="help-flow-label">${esc(t(`help.flow.${i + 1}`))}</span>`;
      b.title = t(`help.g.${gid}.title`);
      b.onclick = () => buildGuides(gid);
      row.appendChild(b);
    });
    flow.appendChild(row);
    wrap.appendChild(flow);
    // Karten
    const grid = el("div", "help-cards");
    HELP_GUIDES.forEach((x) => {
      const c = el("button", "help-card");
      c.type = "button";
      c.innerHTML = `<span class="help-card-icon">${icon(x.icon, 20)}</span><span class="help-card-body"><span class="help-card-title">${x.doc}. ${esc(t(`help.g.${x.id}.title`))}</span><span class="help-card-desc">${esc(t(`help.g.${x.id}.desc`))}</span>${x.admin ? `<span class="help-badge">${esc(t("help.g.admin"))}</span>` : ""}</span>`;
      c.onclick = () => buildGuides(x.id);
      grid.appendChild(c);
    });
    wrap.appendChild(grid);
    return;
  }
  const idx = HELP_GUIDES.indexOf(g);
  const nav = el("div", "help-guide-nav");
  const back = iconButton("btn small with-icon", "chevron-left", t("help.g.back"), t("help.g.all"));
  back.onclick = () => buildGuides(null);
  nav.appendChild(back);
  wrap.appendChild(nav);
  const head = el("div", "help-guide-head");
  head.innerHTML = `<span class="help-card-icon">${icon(g.icon, 22)}</span><h2>${g.doc}. ${esc(t(`help.g.${g.id}.title`))}</h2>${g.admin ? `<span class="help-badge">${esc(t("help.g.admin"))}</span>` : ""}`;
  wrap.appendChild(head);
  g.steps.forEach((img, i) => {
    const sec = el("section", "help-step");
    sec.appendChild(el("h3", "", `${t(`help.g.${g.id}.s${i + 1}.t`)}`));
    const fig = el("figure", "help-fig");
    const im = el("img");
    im.onerror = () => { im.onerror = null; im.src = helpImg(img, "en"); };
    im.src = helpImg(img);
    im.alt = t(`help.g.${g.id}.s${i + 1}.t`);
    im.loading = "lazy";
    im.title = t("help.g.zoom");
    im.onclick = () => openHelpLightbox(im.src, im.alt);
    fig.appendChild(im);
    sec.appendChild(fig);
    sec.appendChild(helpHtml(`help.g.${g.id}.s${i + 1}`));
    wrap.appendChild(sec);
  });
  const foot = el("div", "help-guide-foot");
  if (idx > 0) {
    const pl = `${t("help.g.prev")}: ${t(`help.g.${HELP_GUIDES[idx - 1].id}.title`)}`;
    const p = iconButton("btn small with-icon", "chevron-left", pl, pl);
    p.onclick = () => buildGuides(HELP_GUIDES[idx - 1].id);
    foot.appendChild(p);
  }
  foot.appendChild(el("span", "spacer"));
  if (idx < HELP_GUIDES.length - 1) {
    const n = el("button", "btn small with-icon");
    n.type = "button";
    n.innerHTML = `<span>${esc(t("help.g.next"))}: ${esc(t(`help.g.${HELP_GUIDES[idx + 1].id}.title`))}</span>${icon("chevron-right", 16)}`;
    n.onclick = () => buildGuides(HELP_GUIDES[idx + 1].id);
    foot.appendChild(n);
  }
  wrap.appendChild(foot);
}

function openHelpLightbox(src, alt) {
  const lb = $("#help-lightbox");
  const im = lb.querySelector("img");
  im.src = src; im.alt = alt || "";
  lb.classList.remove("hidden");
  lb.querySelector(".help-lightbox-close").focus();
}

function closeHelpLightbox() {
  $("#help-lightbox").classList.add("hidden");
}

// Über-Tab: Autor, Repository und Lizenz.
const ABOUT = {
  author: "@Traxpoint",
  authorUrl: "https://github.com/Traxpoint",
  repoUrl: "https://github.com/Traxpoint/av-pilot",
};

function buildAbout() {
  const wrap = $("#help-about");
  wrap.innerHTML = "";
  const link = (href, text) => {
    const a = el("a", "", text || href);
    a.href = href; a.target = "_blank"; a.rel = "noopener noreferrer";
    return a;
  };
  const head = el("div", "about-head");
  const icon = el("img", "about-icon"); icon.src = "icon.svg"; icon.alt = "";
  const name = el("div", "about-name", "AV Pilot");
  // Build-Zeitpunkt (UTC vom Server), in Ortszeit und Sprache formatiert
  const bt = S.buildTime ? new Date(S.buildTime) : null;
  const built = bt && !isNaN(bt) ? bt.toLocaleString(LANG, { year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" }) : "";
  const titles = el("div"); titles.append(name);
  head.append(icon, titles);

  const desc = el("p", "about-desc", t("about.desc"));
  const dl = el("dl", "about-list");
  const row = (label, ...val) => {
    const dd = el("dd"); dd.append(...val);
    dl.append(el("dt", "", t(label)), dd);
  };
  if (S.version) {
    // Versionsnummer führt zu den Release Notes dieser Version auf GitHub
    const v = link(`${ABOUT.repoUrl}/releases/tag/v${encodeURIComponent(S.version)}`, S.version);
    v.title = t("about.versionLink", { v: S.version });
    v.setAttribute("aria-label", t("about.versionLink", { v: S.version }));
    row("about.version", v);
  }
  if (built) row("about.built", built);
  row("about.author", link(ABOUT.authorUrl, ABOUT.author));
  row("about.source", link(ABOUT.repoUrl, "github.com/Traxpoint/av-pilot"));
  // Lizenztexte der enthaltenen Fremdkomponenten (Dateiname, sprachneutral)
  row("about.license", "GNU GPL-3.0 · ", link(u("/third-party-licenses.txt"), "THIRD-PARTY-LICENSES.txt"));
  wrap.append(head, desc, dl);
}

function showHelpTab(name) {
  if (!["guides", "manual", "about"].includes(name)) name = "guides";
  document.querySelectorAll("#modal-help .help-tab").forEach((b) => {
    const on = b.dataset.helpTab === name;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  $("#help-guides").classList.toggle("hidden", name !== "guides");
  $("#help-content").classList.toggle("hidden", name !== "manual");
  $("#help-about").classList.toggle("hidden", name !== "about");

  if (name === "about") buildAbout();

}

function toggleHelp(force) {
  const m = $("#modal-help");
  const show = force !== undefined ? force : m.classList.contains("hidden");
  if (show) { buildHelp(); buildGuides(null); showHelpTab("guides"); m.classList.remove("hidden"); }
  else { closeHelpLightbox(); m.classList.add("hidden"); }
}

// ---------------------------------------------------------------------------
// Events & Init
// ---------------------------------------------------------------------------
async function refreshForwards() {
  // kein Polling bei Login-Maske, ausstehendem Passwortwechsel (Server antwortet dann 403) oder verdecktem Tab
  if (S.awaitingLogin || S.mustChangePassword || document.hidden) return;
  try {
    const st = await api("/api/forwards");
    const next = st.forwards || {};
    if (JSON.stringify(next) === JSON.stringify(S.forwards || {})) return; // nichts geändert: Baum nicht neu zeichnen
    S.forwards = next;
    renderForwardsStatus();
    renderTree();
  } catch (_) {}
}

// ---------------------------------------------------------------------------
// Logging: App-Log-Viewer, Speicher & Archiv, Einstellungen (nur Admins)
// ---------------------------------------------------------------------------
const LOG = {
  tab: "view",
  entries: [],
  next: null,
  status: null,
  live: null,         // Intervall-ID im Live-Modus
  source: null,       // {target, archive} = Archivdatei statt aktueller Logs
  seq: 0,             // verwirft veraltete Antworten
};
const LOG_CATS = ["auth", "session", "connection", "device", "snmp", "monitoring", "firmware", "discovery", "users", "data", "logging", "system"];
const LOG_CAT_ICON = { auth: "log-in", session: "square-terminal", connection: "link", device: "network-tree", snmp: "bell", monitoring: "activity", firmware: "hard-drive-download", discovery: "radar", users: "users", data: "archive", logging: "scroll-text", system: "server" };

function logCatLabel(c) {
  const k = "log.cat." + c;
  return I18N_STRINGS.en[k] !== undefined ? t(k) : c;
}
function logEvLabel(ev) {
  const k = "log.ev." + ev;
  return I18N_STRINGS.en[k] !== undefined ? t(k) : "";
}
// Meldung im Logbuch: Ereignis in Worten (fett, wenn bekannt), dann der Text in der Sprache der
// Oberfläche (Fehlercodes und deutsche Server-Texte übersetzt), Doppeltes entfällt
function logMsgHtml(e) {
  const label = logEvLabel(e.ev);
  const msg = authErrorText(e.msg || "");
  if (!label) return esc(msg);
  if (!msg || label.toLowerCase().includes(msg.toLowerCase())) return `<b>${esc(label)}</b>`;
  return `<b>${esc(label)}</b> – ${esc(msg)}`;
}
function fmtTimeMs(ms) {
  if (!ms) return "";
  return new Date(ms).toLocaleString(uiLocale(), {
    year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit",
  });
}

// ---------------------------------------------------------------------------
// Einstellungen (Admin-Menü, seit v1.59): alle Parameter/Umgebungsvariablen
// Werte: GET/PUT /api/appconfig; wirksam nach Neustart (POST /api/appconfig/restart).
// Netzwerkzugang (critical) muss nach dem Neustart bestätigt werden (/confirm, /revert).
// ---------------------------------------------------------------------------
const ACFG = { cfg: null, changes: {}, tab: "params", group: null, guardTimer: null, guardLeft: 0, lastGuardCheck: 0 };

function acfgSrcLabel(src) {
  return t("acfg.src." + src);
}

async function openAppcfgModal(tab) {
  $("#modal-appcfg").classList.remove("hidden");
  showAcfgTab(tab || ACFG.tab);
  await loadAppcfg();
}

function showAcfgTab(tab) {
  ACFG.tab = tab;
  document.querySelectorAll("#modal-appcfg .help-tab").forEach((b) => {
    const on = b.dataset.acfgTab === tab;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  $("#acfg-params").classList.toggle("hidden", tab !== "params");
  $("#acfg-more").classList.toggle("hidden", tab !== "more");
  for (const id of ["#btn-acfg-discard", "#btn-acfg-save", "#acfg-dirty"]) $(id).classList.toggle("hidden", tab !== "params");
  if (tab === "more") renderAcfgMore();
}

async function loadAppcfg() {
  try {
    ACFG.cfg = await api("/api/appconfig");
  } catch (e) {
    $("#acfg-list").innerHTML = "";
    $("#acfg-list").appendChild(el("div", "err", e.message));
    return;
  }
  ACFG.changes = {};
  renderAppcfg();
  applyGuardState(ACFG.cfg.guard);
}

function acfgItems() {
  return (ACFG.cfg && ACFG.cfg.items) || [];
}

function renderAppcfg() {
  const c = ACFG.cfg;
  if (!c) return;
  $("#acfg-subtitle").textContent = c.updated_at
    ? t("acfg.updated", { when: fmtTime(c.updated_at), who: c.updated_by || "-" })
    : "";
  renderAcfgBanners();
  // Navigation (Gruppen)
  const nav = $("#acfg-nav");
  nav.innerHTML = "";
  for (const g of c.groups) {
    const n = acfgItems().filter((i) => i.group === g);
    const b = el("button", "acfg-nav-item" + (ACFG.group === g ? " active" : ""));
    b.type = "button";
    b.appendChild(el("span", "", t("acfg.g." + g)));
    const set = n.filter((i) => i.ui_set).length;
    if (set) b.appendChild(el("span", "acfg-count", String(set)));
    b.onclick = () => {
      ACFG.group = g;
      nav.querySelectorAll(".acfg-nav-item").forEach((x) => x.classList.toggle("active", x === b));
      const sec = $(`#acfg-sec-${g}`);
      if (sec) sec.scrollIntoView({ block: "start", behavior: "smooth" });
    };
    nav.appendChild(b);
  }
  renderAcfgList();
}

function renderAcfgBanners() {
  const c = ACFG.cfg;
  const box = $("#acfg-banners");
  box.innerHTML = "";
  const add = (cls, icon, text) => {
    const d = el("div", "acfg-banner " + cls);
    d.innerHTML = inlineIcon(icon, 16) + `<span class="acfg-banner-text">${esc(text)}</span>`;
    box.appendChild(d);
    return d;
  };
  if (c.disabled) add("warn", "triangle-alert", t("acfg.disabled"));
  if (c.guard && c.guard.active) add("warn", "triangle-alert", t("acfg.guard.modal", { keys: c.guard.keys.join(", ") }));
  else if (c.guard) add("info", "shield-check", t("acfg.guard.pending", { keys: c.guard.keys.join(", "), min: Math.round(c.guard_secs / 60) }));
  if (c.restart_needed) {
    const b = add("info", "rotate-ccw", t("acfg.restart.needed"));
    const btn = iconEl("button", "btn small danger with-icon", "rotate-ccw");
    btn.appendChild(el("span", "", t("acfg.restart")));
    btn.onclick = restartAppcfg;
    b.appendChild(btn);
  }
  $("#btn-acfg-restart").classList.toggle("hidden", !c.restart_needed);
  if (!box.children.length) add("muted", "circle-check", t("acfg.intro"));
}

function acfgShown(v) {
  return v === "" ? t("acfg.empty") : v;
}

function acfgControl(it) {
  const cur = ACFG.changes[it.key];
  const base = it.saved ?? "";
  const val = cur === undefined ? base : cur === null ? (it.env ?? it.default) : cur;
  let input;
  if (it.kind === "bool") {
    const sw = makeSwitch(null, String(val).toLowerCase() === "on", "");
    input = sw.input;
    sw.input.onchange = () => acfgSet(it, sw.input.checked ? "on" : "off");
    sw.label.classList.add("acfg-switch");
    input.setAttribute("aria-label", it.key);
    if (!it.editable) input.disabled = true;
    return sw.label;
  }
  if (it.kind === "choice") {
    input = el("select");
    for (const o of it.options) {
      const op = el("option", "", o);
      op.value = o;
      input.appendChild(op);
    }
    input.value = String(val).toLowerCase();
    input.onchange = () => acfgSet(it, input.value);
  } else {
    input = el("input");
    if (it.secret) {
      input.type = "password";
      input.autocomplete = "new-password";
      input.value = cur && cur !== null ? cur : "";
      input.placeholder = it.ui_set || it.env_set ? t("acfg.secret.set") : t("acfg.secret.empty");
    } else {
      input.type = it.kind === "int" || it.kind === "port" ? "number" : "text";
      if (it.min !== null) input.min = it.min;
      if (it.max !== null) input.max = it.max;
      input.value = val ?? "";
      input.placeholder = it.default ? t("acfg.default.ph", { v: it.default }) : t("acfg.ph." + it.kind);
    }
    input.spellcheck = false;
    input.oninput = () => acfgSet(it, input.value, true);
  }
  input.classList.add("acfg-input");
  input.setAttribute("aria-label", it.key);
  if (!it.editable) input.disabled = true;
  return input;
}

function acfgSet(it, value, typing) {
  const base = it.secret ? "" : (it.saved ?? "");
  if (it.secret) {
    if (value === "") delete ACFG.changes[it.key];
    else ACFG.changes[it.key] = value;
  } else if (value === base && it.ui_set) delete ACFG.changes[it.key];
  else if (value === base && !it.ui_set) delete ACFG.changes[it.key];
  else ACFG.changes[it.key] = value;
  updateAcfgDirty();
  if (!typing) renderAcfgList();
  else {
    const row = $(`#acfg-row-${it.key}`);
    if (row) row.classList.toggle("dirty", ACFG.changes[it.key] !== undefined);
  }
}

function updateAcfgDirty() {
  const n = Object.keys(ACFG.changes).length;
  $("#acfg-dirty").textContent = n ? t("acfg.dirty", { n }) : "";
  $("#btn-acfg-save").disabled = !n;
  $("#btn-acfg-discard").disabled = !n;
}

function renderAcfgList() {
  const list = $("#acfg-list");
  const scroll = list.scrollTop;
  list.innerHTML = "";
  const q = ($("#acfg-filter").value || "").trim().toLowerCase();
  const onlySet = $("#acfg-only-set").checked;
  let shown = 0;
  for (const g of ACFG.cfg.groups) {
    const items = acfgItems().filter((it) => {
      if (it.group !== g) return false;
      if (onlySet && !it.ui_set && ACFG.changes[it.key] === undefined) return false;
      if (!q) return true;
      return (it.key + " " + t("acfg.v." + it.key) + " " + t("acfg.g." + g)).toLowerCase().includes(q);
    });
    if (!items.length) continue;
    const sec = el("section", "acfg-sec");
    sec.id = `acfg-sec-${g}`;
    const h = el("h3", "acfg-sec-title", t("acfg.g." + g));
    sec.appendChild(h);
    const hint = t("acfg.gh." + g);
    if (hint !== "acfg.gh." + g) sec.appendChild(el("p", "form-hint", hint));
    // Gruppen mit Gegenstück in der App: direkt dorthin springen (eine Stelle je Einstellung)
    const link = ACFG_GROUP_LINK[g] && ACFG_MORE.find((m) => m.id === ACFG_GROUP_LINK[g]);
    if (link) {
      const b = iconButton("btn small with-icon", "external-link", t("acfg.more." + link.id + ".d"), t("acfg.jump", { what: t("acfg.more." + link.id) }), 14);
      b.onclick = async () => { if (!(await confirmDiscard($("#modal-appcfg")))) return; $("#modal-appcfg").classList.add("hidden"); try { await link.go(); } catch (e) { toast(e.message, "error"); } };
      sec.appendChild(b);
    }
    for (const it of items) {
      shown++;
      const row = el("div", "acfg-row" + (ACFG.changes[it.key] !== undefined ? " dirty" : "") + (it.editable ? "" : " ro"));
      row.id = `acfg-row-${it.key}`;
      const head = el("div", "acfg-head");
      head.appendChild(el("code", "acfg-key", it.key));
      const badge = (cls, text, title) => {
        const b = el("span", "acfg-badge " + cls, text);
        if (title) b.title = title;
        head.appendChild(b);
      };
      badge("src-" + it.active_source, acfgSrcLabel(it.active_source), t("acfg.src.title"));
      if (it.pending) badge("pending", t("acfg.badge.pending"), t("acfg.badge.pending.title"));
      if (it.critical) badge("crit", t("acfg.badge.crit"), t("acfg.badge.crit.title"));
      if (!it.editable) badge("ro", t("acfg.badge.ro"), t("acfg.badge.ro.title"));
      row.appendChild(head);
      row.appendChild(el("div", "acfg-desc", t("acfg.v." + it.key)));
      const ctl = el("div", "acfg-ctl");
      ctl.appendChild(acfgControl(it));
      if (it.editable && (it.ui_set || ACFG.changes[it.key] !== undefined)) {
        const r = iconEl("button", "btn small with-icon", "rotate-ccw");
        r.title = t("acfg.reset.title");
        r.appendChild(el("span", "", ACFG.changes[it.key] !== undefined && !it.ui_set ? t("acfg.undo") : t("acfg.reset")));
        r.onclick = () => {
          if (ACFG.changes[it.key] !== undefined && !it.ui_set) delete ACFG.changes[it.key];
          else if (ACFG.changes[it.key] === null) delete ACFG.changes[it.key];
          else ACFG.changes[it.key] = null;
          updateAcfgDirty();
          renderAcfgList();
        };
        ctl.appendChild(r);
      }
      row.appendChild(ctl);
      // Herkunft: Standard / Umgebung / aktiv
      const meta = el("div", "acfg-meta");
      const parts = [];
      parts.push(t("acfg.meta.default") + ": " + acfgShown(it.default));
      if (it.env_set) parts.push(t("acfg.meta.env") + ": " + (it.secret ? t("acfg.secret.hidden") : acfgShown(it.env)));
      if (it.pending) parts.push(t("acfg.meta.active") + ": " + (it.secret ? t("acfg.secret.hidden") : acfgShown(it.active ?? "")));
      if (ACFG.changes[it.key] === null) parts.push(t("acfg.meta.willreset"));
      meta.textContent = parts.join(" · ");
      row.appendChild(meta);
      sec.appendChild(row);
    }
    list.appendChild(sec);
  }
  if (!shown) list.appendChild(el("div", "empty-hint", t("acfg.none")));
  list.scrollTop = scroll;
  updateAcfgDirty();
}

async function saveAppcfg() {
  const keys = Object.keys(ACFG.changes);
  if (!keys.length) return;
  const crit = keys.filter((k) => (acfgItems().find((i) => i.key === k) || {}).critical);
  if (crit.length && !(await uiConfirm(t("acfg.crit.confirm", { keys: crit.join(", "), min: Math.round(ACFG.cfg.guard_secs / 60) })))) return;
  try {
    const r = await api("/api/appconfig", { method: "PUT", json: { values: ACFG.changes } });
    ACFG.cfg = r.config;
    ACFG.changes = {};
    renderAppcfg();
    toast(r.changed.length ? t("acfg.saved", { n: r.changed.length }) : t("acfg.nochange"));
  } catch (e) {
    toast(e.message, "error");
  }
}

async function restartAppcfg() {
  if (Object.keys(ACFG.changes).length && !(await uiConfirm(t("acfg.restart.unsaved")))) return;
  if (!(await uiConfirm(t("acfg.restart.confirm")))) return;
  const next = (ACFG.cfg && ACFG.cfg.next) || {};
  try {
    await api("/api/appconfig/restart", { method: "POST" });
  } catch (e) {
    toast(e.message, "error");
    return;
  }
  $("#modal-appcfg").classList.add("hidden");
  const scheme = location.protocol.replace(":", "");
  const port = location.port || (scheme === "https" ? "443" : "80");
  if (next.scheme && next.port && (next.scheme !== scheme || String(next.port) !== port)) {
    waitForRestartAt(`${next.scheme}://${location.hostname}:${next.port}/`);
  } else {
    waitForRestart();
  }
}

// Neustart unter neuer Adresse (Port/TLS geändert): Link zeigen, erreichbar → umleiten
function waitForRestartAt(url) {
  const ov = el("div", "bk-restart");
  ov.innerHTML = `<div class="bk-restart-box"><div class="bk-spin"></div><div>${esc(t("acfg.restart.newaddr"))}</div>` +
    `<a class="btn primary" href="${esc(url)}">${esc(url)}</a></div>`;
  document.body.appendChild(ov);
  const t0 = Date.now();
  const tick = async () => {
    if (Date.now() - t0 > 4000) {
      try { await fetch(url + "healthz", { mode: "no-cors", cache: "no-store" }); location.href = url; return; } catch (_) { /* noch nicht da */ }
    }
    if (Date.now() - t0 < 5 * 60 * 1000) setTimeout(tick, 2500);
  };
  setTimeout(tick, 2500);
}

// Bestätigungsleiste für geänderte Netzwerk-Einstellungen (für Admins nach dem Login)
async function checkAppcfgGuard(force) {
  if (!S.isAdmin || S.mustChangePassword) return;
  if (!force && Date.now() - ACFG.lastGuardCheck < 30000) return;
  ACFG.lastGuardCheck = Date.now();
  try {
    const c = await api("/api/appconfig");
    applyGuardState(c.guard);
  } catch (_) { /* nicht kritisch */ }
}

function applyGuardState(g) {
  const bar = $("#acfg-guard");
  clearInterval(ACFG.guardTimer);
  if (!g || !g.active) { bar.classList.add("hidden"); return; }
  ACFG.guardLeft = g.remaining_s || 0;
  const draw = () => {
    const m = Math.floor(ACFG.guardLeft / 60), s = ACFG.guardLeft % 60;
    $("#acfg-guard-text").textContent = t("acfg.guard.bar", { keys: g.keys.join(", "), time: `${m}:${String(s).padStart(2, "0")}` });
  };
  draw();
  bar.classList.remove("hidden");
  ACFG.guardTimer = setInterval(() => {
    ACFG.guardLeft = Math.max(0, ACFG.guardLeft - 1);
    draw();
    if (ACFG.guardLeft === 0) { clearInterval(ACFG.guardTimer); waitForRestart(); }
  }, 1000);
}

async function confirmAppcfgGuard() {
  try {
    await api("/api/appconfig/confirm", { method: "POST" });
    applyGuardState(null);
    toast(t("acfg.guard.confirmed"));
    if (!$("#modal-appcfg").classList.contains("hidden")) loadAppcfg();
  } catch (e) { toast(e.message, "error"); }
}

async function revertAppcfgGuard() {
  if (!(await uiConfirm(t("acfg.guard.revert.confirm"), { danger: true }))) return;
  try {
    const r = await api("/api/appconfig/revert", { method: "POST" });
    applyGuardState(null);
    if (r.restarting) { $("#modal-appcfg").classList.add("hidden"); waitForRestart(); }
    else if (!$("#modal-appcfg").classList.contains("hidden")) loadAppcfg();
  } catch (e) { toast(e.message, "error"); }
}

// ---------------------------------------------------------------------------
// Einrichtungsassistent für Admins (seit v1.82): Rahmenbedingungen und erste
// Einstellungen. Erscheint nach der Anmeldung, bis ein Admin ihn abschließt oder
// „nicht mehr automatisch zeigen“ wählt; jederzeit über Einstellungen → Weitere
// Einstellungen. Status je Schritt erkennt der Server (GET /api/setup).
// ---------------------------------------------------------------------------
const SETUP = { data: null, idx: 0, auto: false, checked: false };
const SETUP_ICONS = {
  welcome: "info", admins: "users", backup: "archive", mail: "mail", network: "network", ports: "plug",
  devices: "radar", monitoring: "activity", traps: "radio-tower", extras: "settings", done: "check",
};

function setupSteps() {
  return [...((SETUP.data && SETUP.data.steps) || []), { id: "done", status: "info" }];
}

// Nach dem Laden der App: Admins sehen den Assistenten, solange er nicht erledigt ist
async function maybeAutoSetup() {
  if (SETUP.checked || !S.isAdmin || S.openAccess || S.mustChangePassword) return;
  SETUP.checked = true;
  try {
    const d = await api("/api/setup");
    // Seit v1.93: von selbst nur beim ersten Mal; danach erinnert die Startseite
    const first_time = UX.setupAuto(d);
    // Neue Port-Anpassung (Portkonflikt, Sicherheit): auch bei „nicht mehr automatisch
    // zeigen“ einmal den Schritt „Ports“ öffnen, bis ein Admin sie bestätigt
    const portsIdx = d.steps.findIndex((s) => s.id === "ports" && s.status === "open");
    if (((d.progress && d.progress.dismissed) || !first_time) && portsIdx < 0) return;
    SETUP.auto = true;
    SETUP.data = d;
    const first = d.steps.findIndex((s) => s.status === "open" || s.status === "partial");
    SETUP.idx = (d.progress && d.progress.dismissed) || !first_time ? portsIdx : (first < 0 ? 0 : first);
    showSetup();
  } catch (_) { /* kein Admin oder Server älter: still */ }
}

async function openSetupWizard(step) {
  SETUP.auto = false;
  await loadSetup();
  if (step) {
    const i = setupSteps().findIndex((s) => s.id === step);
    if (i >= 0) SETUP.idx = i;
  }
  showSetup();
}

async function loadSetup() {
  try { SETUP.data = await api("/api/setup"); } catch (e) { toast(e.message, "error"); throw e; }
}

function showSetup() {
  $("#setup-bar").classList.add("hidden");
  $("#setup-auto").checked = !!(SETUP.data && SETUP.data.progress && SETUP.data.progress.dismissed);
  renderSetup();
  $("#modal-setup").classList.remove("hidden");
  $("#setup-body").focus();
}

function setupStatusText(st) {
  return t("setup.st." + st);
}

function setupFactRow(label, value, kind) {
  const r = el("div", "setup-fact" + (kind ? " " + kind : ""));
  r.appendChild(el("span", "setup-fact-k", label));
  r.appendChild(el("span", "setup-fact-v", value));
  return r;
}

function onOff(v) { return v ? t("setup.on") : t("setup.off"); }

// Tatsächlicher Port eines Dienstes aus /api/setup (facts.ports), sonst Standard
function setupPort(f, id) {
  const e = (f.ports || []).find((x) => x.svc === id);
  return e ? e.effective : ({ web: 8080, tls: 8443, sftp: 2222, tftp: 1069, trap: 1162 })[id];
}

// Schritt „Ports“: je Dienst eingestellter/tatsächlicher Port und – in einfacher
// Sprache – warum AV Pilot einen anderen Port nimmt und was zu tun ist
function renderSetupPorts(f, facts) {
  const list = (f.ports || []).filter((e) => !e.inactive);
  facts.appendChild(setupFactRow(t("setup.f.portauto"), onOff(f.ports_auto), f.ports_auto ? "" : "warn"));
  if (f.network_mode === "bridge") facts.appendChild(setupFactRow(t("setup.f.portbridge"), t("setup.f.portbridge.v")));
  const changes = []; // Anpassungen: Grund + was zu tun ist
  const sec = []; // Anpassungen aus Sicherheitsgründen, die schon im Standard stecken
  for (const e of list) {
    const proto = e.proto.toUpperCase();
    const name = t("setup.p." + e.svc);
    const moved = e.effective !== e.configured;
    let v;
    if (e.unresolved) v = t("setup.p.v.unres", { proto, cfg: e.configured });
    else if (moved) v = t("setup.p.v.changed", { proto, eff: e.effective, cfg: e.configured });
    else v = t("setup.p.v.same", { proto, port: e.effective });
    if (e.manual) v += " · " + t("setup.p.v.manual");
    if (e.since && moved) v += " · " + t("setup.p.since", { t: fmtTime(e.since) });
    facts.appendChild(setupFactRow(name, v, e.unresolved || moved ? "warn" : ""));
    if (e.reason) {
      const why = t("setup.p.why." + e.reason, { cfg: e.configured });
      const key = !e.unresolved ? "setup.p.moved" : (f.ports_auto ? "setup.p.u.auto" : "setup.p.u.off");
      const lines = [t(key, { why, eff: e.effective })];
      if (!e.unresolved) {
        const doKey = e.svc === "trap" ? "setup.p.do.trap" : (e.svc === "web" || e.svc === "tls") ? "setup.p.do.web" : "setup.p.do.fw";
        lines.push(t(doKey, { eff: e.effective, cfg: e.configured }));
      }
      changes.push({ name, lines });
    } else if (e.protocol < 1024 && e.svc !== "tls") {
      // Ports unter 1024 (443/80, 22, 69, 162) brauchen Administratorrechte
      sec.push({ name, lines: [t("setup.p.sec." + e.svc, { port: e.effective })] });
    }
  }
  const box = el("div", "setup-ports-box");
  const ul = (items, cls) => {
    const u = el("ul", "setup-tips setup-ports" + (cls ? " " + cls : ""));
    for (const n of items) {
      const li = el("li", cls || "");
      if (n.name) li.appendChild(el("strong", "", n.name + ": "));
      li.appendChild(document.createTextNode(n.lines.join(" ")));
      u.appendChild(li);
    }
    return u;
  };
  box.appendChild(changes.length ? ul(changes, "warn") : ul([{ name: "", lines: [t("setup.p.none")] }]));
  if (sec.length) {
    // ohne Anpassung offen, sonst eingeklappt (die Anpassungen stehen im Vordergrund)
    const d = el("details", "setup-ports-sec");
    d.open = !changes.length;
    d.appendChild(el("summary", "", t("setup.p.secsum")));
    d.appendChild(ul(sec));
    box.appendChild(d);
  }
  return box;
}

function renderSetup() {
  const steps = setupSteps();
  if (SETUP.idx >= steps.length) SETUP.idx = steps.length - 1;
  const nav = $("#setup-nav");
  nav.innerHTML = "";
  nav.setAttribute("aria-label", t("setup.nav"));
  steps.forEach((s, i) => {
    const b = el("button", "setup-nav-item" + (i === SETUP.idx ? " active" : "") + " st-" + s.status);
    b.type = "button";
    b.dataset.step = s.id;
    if (i === SETUP.idx) b.setAttribute("aria-current", "step");
    b.innerHTML = `<span class="setup-nav-ic">${inlineIcon(s.status === "ok" ? "circle-check" : SETUP_ICONS[s.id] || "circle", 16)}</span>` +
      `<span class="setup-nav-t">${esc(t("setup." + s.id + ".title"))}</span>` +
      (s.id === "done" ? "" : `<span class="setup-pill st-${s.status}">${esc(setupStatusText(s.status))}</span>`);
    b.onclick = () => { SETUP.idx = i; renderSetup(); };
    nav.appendChild(b);
  });
  const s = steps[SETUP.idx];
  const f = (SETUP.data && SETUP.data.facts) || {};
  const body = $("#setup-body");
  body.innerHTML = "";
  const head = el("div", "setup-head");
  head.appendChild(el("h3", "", t("setup." + s.id + ".title")));
  if (s.id !== "done") head.appendChild(el("span", "setup-pill st-" + s.status, setupStatusText(s.status)));
  body.appendChild(head);
  body.appendChild(el("p", "setup-intro", t("setup." + s.id + ".intro", { limit: f.device_limit, port: f.trap_port })));
  const facts = el("div", "setup-facts");
  let extra = null; // zusätzlicher Block nach den Kennzahlen (Schritt „Ports“)
  const acts = [];
  const go = (label, iconName, fn) => acts.push({ label, iconName, fn });
  switch (s.id) {
    case "welcome":
      facts.appendChild(setupFactRow(t("setup.f.access"), f.apphub ? t("setup.f.access.app", { p: (f.base_path || "") + "/" }) : t("setup.f.access.own", { m: ["https", "both", "off"].includes(f.tls_mode) ? t("setup.tls." + f.tls_mode) : f.tls_mode })));
      facts.appendChild(setupFactRow(t("setup.f.net"), t("setup.f.net." + (f.network_mode === "bridge" ? "bridge" : "host")), f.network_mode === "bridge" ? "warn" : ""));
      facts.appendChild(setupFactRow(t("setup.f.limit"), t("setup.f.limit.v", { n: f.devices, limit: f.device_limit })));
      facts.appendChild(setupFactRow(t("setup.f.disk"), t("setup.f.disk.v", { free: f.free_bytes == null ? "?" : fmtSize(f.free_bytes), used: fmtSize(f.data_bytes || 0) }), f.free_bytes != null && f.free_bytes < 10 * 1024 ** 3 ? "warn" : ""));
      if (f.apphub) facts.appendChild(setupFactRow(t("setup.f.ram"), t("setup.f.ram.v")));
      facts.appendChild(setupFactRow(t("setup.f.sessions"), t("setup.f.sessions.v", { h: f.session_idle_hours, d: f.session_max_days })));
      facts.appendChild(setupFactRow(t("setup.f.updates"), t("setup.f.updates.v") + (f.auto_backup ? "" : " " + t("setup.f.updates.noauto")), f.auto_backup ? "" : "warn"));
      if (f.apphub) facts.appendChild(setupFactRow(t("setup.f.license"), t("setup.f.license.v")));
      facts.appendChild(setupFactRow(t("setup.f.version"), f.version || S.version || ""));
      break;
    case "admins":
      facts.appendChild(setupFactRow(t("setup.f.admins"), String(f.admins), f.admins < 2 && !f.ldap && !f.oidc ? "warn" : ""));
      facts.appendChild(setupFactRow(t("setup.f.owntotp"), onOff(f.own_totp), f.own_totp ? "" : "warn"));
      facts.appendChild(setupFactRow(t("setup.f.dir"), t("setup.f.dir.v", { l: onOff(f.ldap), o: onOff(f.oidc) })));
      go(t("setup.a.newuser"), "user-plus", async () => { await openSecurityModal(); openUserModal(); });
      go(t("setup.a.totp"), "shield-check", () => openSecurityModal());
      break;
    case "backup":
      facts.appendChild(setupFactRow(t("setup.f.manual"), f.manual_backups ? t("setup.f.manual.v", { n: f.manual_backups, t: fmtTime(f.last_manual_backup) }) : t("setup.none"), f.manual_backups ? "" : "warn"));
      facts.appendChild(setupFactRow(t("setup.f.exported"), f.backup_exported_at ? fmtTime(f.backup_exported_at) : t("setup.f.exported.no"), f.backup_exported_at ? "" : "warn"));
      facts.appendChild(setupFactRow(t("setup.f.autobk"), onOff(f.auto_backup)));
      go(t("setup.a.backup"), "archive", () => openArchiveModal());
      break;
    case "mail": {
      const smtp = f.smtp_host && f.smtp_from;
      facts.appendChild(setupFactRow(t("setup.f.smtp"), smtp ? t("setup.f.smtp.ok") : t("setup.f.smtp.no"), smtp ? "" : "warn"));
      facts.appendChild(setupFactRow(t("setup.f.recipients"), String(f.mail_recipients), f.mail_recipients ? "" : "warn"));
      facts.appendChild(setupFactRow(t("setup.f.alertmail"), onOff(f.alert_mail), f.alert_mail ? "" : "warn"));
      facts.appendChild(setupFactRow(t("setup.f.sent"), String(f.mail_sent_total || 0)));
      if (f.mail_last_error) facts.appendChild(setupFactRow(t("setup.f.mailerr"), srvText(f.mail_last_error), "warn"));
      go(t("setup.a.smtp"), "mail", () => openSmtpSettings());
      go(t("setup.a.recipients"), "sliders-horizontal", async () => { await openDevicesModal("devices"); $("#btn-dev-thresholds").click(); });
      break;
    }
    case "network":
      facts.appendChild(setupFactRow(t("setup.f.net"), t("setup.f.net." + (f.network_mode === "bridge" ? "bridge" : "host")), f.network_mode === "bridge" ? "warn" : ""));
      facts.appendChild(setupFactRow(t("setup.f.out"), t("setup.f.out.v")));
      facts.appendChild(setupFactRow(t("setup.f.in"), t("setup.f.in.v", { port: f.trap_port, tftp: setupPort(f, "tftp"), sftp: setupPort(f, "sftp") })));
      go(t("setup.a.lan"), "network", async () => { await openDevicesModal("devices"); $("#btn-dev-status").click(); });
      go(t("setup.a.disc"), "radar", () => openDiscoveryModal());
      break;
    case "ports":
      extra = renderSetupPorts(f, facts);
      go(t("setup.a.ports"), "settings", () => openAppcfgModal());
      break;
    case "devices":
      facts.appendChild(setupFactRow(t("setup.f.limit"), t("setup.f.limit.v", { n: f.devices, limit: f.device_limit }), f.devices ? "" : "warn"));
      go(t("setup.a.disc"), "radar", () => openDiscoveryModal());
      go(t("setup.a.newdev"), "plus", async () => { await openDevicesModal("devices"); $("#btn-dev-new").click(); });
      break;
    case "monitoring":
      facts.appendChild(setupFactRow(t("setup.f.monitored"), t("setup.f.monitored.v", { n: f.monitored, m: f.devices }), f.monitored ? "" : "warn"));
      facts.appendChild(setupFactRow(t("setup.f.poll"), f.poll_default ? t("setup.f.poll.v", { s: f.poll_default }) : t("setup.off")));
      facts.appendChild(setupFactRow(t("setup.f.alerts"), onOff(f.alerts_enabled), f.alerts_enabled ? "" : "warn"));
      go(t("setup.a.thresholds"), "sliders-horizontal", async () => { await openDevicesModal("devices"); $("#btn-dev-thresholds").click(); });
      go(t("setup.a.devices"), "network-tree", () => openDevicesModal("devices"));
      break;
    case "traps":
      facts.appendChild(setupFactRow(t("setup.f.trap"), f.trap_enabled ? t("setup.f.trap.v", { port: f.trap_port }) : t("setup.off")));
      facts.appendChild(setupFactRow(t("setup.f.trapsrx"), f.traps_received ? t("setup.f.trapsrx.yes") : t("setup.f.trapsrx.no"), f.traps_received ? "" : "warn"));
      go(t("setup.a.traps"), "radio-tower", async () => { await openDevicesModal("devices"); $("#btn-dev-traps").click(); });
      break;
    case "extras":
      facts.appendChild(setupFactRow(t("setup.f.ntp"), onOff(f.ntp)));
      facts.appendChild(setupFactRow(t("setup.f.heartbeat"), onOff(f.heartbeat)));
      facts.appendChild(setupFactRow(t("setup.f.weballow"), f.web_allow ? t("setup.f.weballow.yes") : t("setup.f.weballow.no")));
      facts.appendChild(setupFactRow(t("setup.f.archive"), f.archive_targets ? String(f.archive_targets) : t("setup.none")));
      facts.appendChild(setupFactRow(t("setup.f.peer"), onOff(f.peer)));
      go(t("setup.a.appcfg"), "settings", () => openAppcfgModal());
      go(t("setup.a.users"), "users", () => openSecurityModal());
      go(t("setup.a.status"), "monitor", async () => { await openDevicesModal("devices"); $("#btn-dev-status").click(); });
      break;
    case "done": {
      const list = el("ul", "setup-summary");
      for (const x of setupSteps().slice(0, -1)) {
        const li = el("li", "st-" + x.status);
        li.innerHTML = `<span class="setup-pill st-${x.status}">${esc(setupStatusText(x.status))}</span> ${esc(t("setup." + x.id + ".title"))}`;
        li.onclick = () => { SETUP.idx = setupSteps().findIndex((y) => y.id === x.id); renderSetup(); };
        list.appendChild(li);
      }
      body.appendChild(list);
      body.appendChild(el("p", "muted small", t("setup.done.again")));
      break;
    }
  }
  if (facts.children.length) body.appendChild(facts);
  if (extra) body.appendChild(extra);
  const tips = t("setup." + s.id + ".tips", { port: f.trap_port, limit: f.device_limit });
  if (tips && tips !== "setup." + s.id + ".tips") {
    const ul = el("ul", "setup-tips");
    for (const line of tips.split("\n")) if (line.trim()) ul.appendChild(el("li", "", line.trim()));
    body.appendChild(ul);
  }
  if (acts.length) {
    const row = el("div", "setup-acts");
    for (const a of acts) {
      const b = el("button", "btn with-icon");
      b.type = "button";
      b.innerHTML = inlineIcon(a.iconName, 16) + `<span>${esc(a.label)}</span>`;
      b.onclick = async () => {
        $("#modal-setup").classList.add("hidden");
        $("#setup-bar-text").textContent = t("setup.bar", { n: SETUP.idx + 1, m: steps.length, s: t("setup." + s.id + ".title") });
        $("#setup-bar").classList.remove("hidden");
        try { await a.fn(); } catch (e) { toast(e.message, "error"); }
      };
      row.appendChild(b);
    }
    body.appendChild(row);
  }
  if (s.manual) {
    const lab = el("label", "setup-manual");
    const cb = el("input"); cb.type = "checkbox"; cb.id = "setup-manual-cb";
    cb.checked = s.status === "ok";
    cb.onchange = async () => {
      try {
        SETUP.data = await api("/api/setup", { method: "PUT", json: { done: { [s.id]: cb.checked } } });
        renderSetup();
      } catch (e) { toast(e.message, "error"); cb.checked = !cb.checked; }
    };
    lab.appendChild(cb);
    lab.appendChild(el("span", "", t("setup.manual." + s.id)));
    body.appendChild(lab);
  }
  $("#btn-setup-prev").disabled = SETUP.idx === 0;
  const last = SETUP.idx === steps.length - 1;
  $("#btn-setup-next").classList.toggle("hidden", last);
  $("#btn-setup-finish").classList.toggle("hidden", !last);
  UX.setupDecorate();
  $("#setup-progress").textContent = t("setup.progress", { n: SETUP.idx + 1, m: steps.length, open: (SETUP.data && SETUP.data.open) || 0 });
}

async function closeSetup() {
  $("#modal-setup").classList.add("hidden");
  $("#setup-bar").classList.add("hidden");
}

async function setupSetAuto() {
  const dismissed = $("#setup-auto").checked;
  try { SETUP.data = await api("/api/setup", { method: "PUT", json: { dismissed } }); } catch (e) { toast(e.message, "error"); }
}

async function finishSetup() {
  try {
    SETUP.data = await api("/api/setup", { method: "PUT", json: { finished: true } });
    closeSetup();
    toast(t("setup.finished"), "ok");
  } catch (e) { toast(e.message, "error"); }
}

function setupSetup() {
  $("#btn-setup-prev").onclick = () => { if (SETUP.idx > 0) { SETUP.idx--; renderSetup(); } };
  $("#btn-setup-next").onclick = () => { SETUP.idx++; renderSetup(); };
  $("#btn-setup-finish").onclick = finishSetup;
  $("#btn-setup-later").onclick = closeSetup;
  $("#btn-setup-refresh").onclick = async () => { await loadSetup(); renderSetup(); };
  $("#setup-auto").onchange = setupSetAuto;
  $("#btn-setup-back").onclick = async () => { await loadSetup().catch(() => {}); showSetup(); };
  $("#btn-setup-bar-close").onclick = () => $("#setup-bar").classList.add("hidden");
  $("#modal-setup").addEventListener("keydown", (e) => {
    if (e.key === "Escape") { e.stopPropagation(); closeSetup(); }
  });
}

// Reiter „Weitere Einstellungen“: Einstellungen, die in der App selbst liegen
// Parametergruppe → Dialog in der App, in dem dasselbe Thema eingestellt wird
const ACFG_GROUP_LINK = { logging: "logs", snmp: "traps", firmware: "firmware", backup: "backup", security: "users" };
const ACFG_MORE = [
  { id: "setup", icon: "list-checks", go: () => openSetupWizard() },
  { id: "users", icon: "users", go: () => openSecurityModal() },
  { id: "smtp", icon: "mail", go: () => openSmtpSettings() },
  { id: "logs", icon: "scroll-text", go: async () => { await openLogsModal(); showLogTab("settings"); } },
  { id: "thresholds", icon: "sliders-horizontal", go: async () => { await openDevicesModal("devices"); $("#btn-dev-thresholds").click(); } },
  { id: "traps", icon: "radio-tower", go: async () => { await openDevicesModal("devices"); $("#btn-dev-traps").click(); } },
  { id: "db", icon: "database", go: async () => { await openDevicesModal("devices"); $("#btn-dev-db").click(); } },
  { id: "stds", icon: "radar", go: async () => { await openDevicesModal("devices"); $("#btn-dev-stds").click(); } },
  { id: "firmware", icon: "hard-drive-download", go: () => openFirmwareModal() },
  { id: "ca", icon: "shield-check", go: () => openKeysModal("ca") },
  { id: "sshca", icon: "lock", go: () => openKeysModal("sshca") },
  { id: "backup", icon: "archive", go: () => openArchiveModal() },
];

function renderAcfgMore() {
  const box = $("#acfg-more");
  box.innerHTML = "";
  box.appendChild(el("p", "form-hint", t("acfg.more.hint")));
  const grid = el("div", "acfg-more-grid");
  for (const m of ACFG_MORE) {
    const card = el("button", "acfg-more-card");
    card.type = "button";
    card.innerHTML = `<span class="acfg-more-icon">${inlineIcon(m.icon, 20)}</span>` +
      `<span class="acfg-more-text"><b>${esc(t("acfg.more." + m.id))}</b><span>${esc(t("acfg.more." + m.id + ".d"))}</span></span>`;
    card.onclick = async () => {
      if (!(await confirmDiscard($("#modal-appcfg")))) return;
      $("#modal-appcfg").classList.add("hidden");
      try { await m.go(); } catch (e) { toast(e.message, "error"); }
    };
    grid.appendChild(card);
  }
  box.appendChild(grid);
}

function setupAppcfg() {
  $("#btn-appcfg").onclick = () => openAppcfgModal();
  document.querySelectorAll("#modal-appcfg .help-tab").forEach((b) => { b.onclick = () => showAcfgTab(b.dataset.acfgTab); });
  $("#acfg-filter").oninput = () => renderAcfgList();
  $("#acfg-only-set").onchange = () => renderAcfgList();
  $("#btn-acfg-save").onclick = saveAppcfg;
  $("#btn-acfg-discard").onclick = () => { ACFG.changes = {}; renderAcfgList(); };
  $("#btn-acfg-restart").onclick = restartAppcfg;
  $("#btn-acfg-confirm").onclick = confirmAppcfgGuard;
  $("#btn-acfg-revert").onclick = revertAppcfgGuard;
}

async function openLogsModal() {
  $("#modal-logs").classList.remove("hidden");
  showLogTab(LOG.tab);
  await loadLogStatus();
  if (LOG.tab === "view") queryLogs(false);
}

function showLogTab(tab) {
  LOG.tab = tab;
  document.querySelectorAll("#modal-logs .help-tab").forEach((b) => {
    const on = b.dataset.logTab === tab;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on ? "true" : "false");
  });
  $("#log-view").classList.toggle("hidden", tab !== "view");
  $("#log-store").classList.toggle("hidden", tab !== "store");
  $("#log-settings").classList.toggle("hidden", tab !== "settings");
  if (tab !== "view") setLogLive(false);
  if (tab === "store") renderLogStore();
  if (tab === "settings") renderLogSettings();
}

async function loadLogStatus() {
  try {
    LOG.status = await api("/api/logs/status");
  } catch (e) {
    toast(e.message, "error");
    return null;
  }
  const s = LOG.status;
  $("#log-subtitle").textContent = t("log.subtitle", {
    s: fmtSize(s.total_bytes), m: mibFmt(s.settings.max_mb), d: Object.keys(s.days || {}).length, r: s.settings.retention_days,
  });
  fillLogSelects();
  return s;
}

function fillLogSelects() {
  const cat = $("#log-cat");
  const ev = $("#log-ev");
  const curCat = cat.value;
  const curEv = ev.value;
  cat.innerHTML = `<option value="">${esc(t("log.cat.all"))}</option>` +
    LOG_CATS.map((c) => `<option value="${c}">${esc(logCatLabel(c))}</option>`).join("");
  cat.value = curCat;
  const evs = ((LOG.status && LOG.status.events) || []).filter((x) => !cat.value || x.cat === cat.value);
  if (curEv && !evs.some((x) => x.ev === curEv)) evs.push({ ev: curEv, cat: cat.value });
  evs.sort((a, b) => a.ev.localeCompare(b.ev));
  ev.innerHTML = `<option value="">${esc(t("log.ev.all"))}</option>` +
    evs.map((x) => {
      const l = logEvLabel(x.ev);
      return `<option value="${esc(x.ev)}">${esc(x.ev)}${l ? " – " + esc(l) : ""}</option>`;
    }).join("");
  ev.value = curEv;
}

function logParams() {
  const p = new URLSearchParams();
  const range = $("#log-range").value;
  if (range === "custom") {
    const f = $("#log-from").value;
    const to = $("#log-to").value;
    if (f) p.set("from", String(new Date(f).getTime()));
    if (to) p.set("to", String(new Date(to).getTime() + 59999));
  } else if (Number(range) > 0) {
    p.set("from", String(Date.now() - Number(range) * 1000));
  }
  const set = (k, v) => { if (v && String(v).trim()) p.set(k, String(v).trim()); };
  set("lvl", $("#log-lvl").value);
  set("cat", $("#log-cat").value);
  set("ev", $("#log-ev").value);
  set("user", $("#log-user").value);
  set("q", $("#log-q").value);
  if (LOG.source) {
    p.set("target", LOG.source.target);
    p.set("archive", LOG.source.archive);
  }
  return p;
}

async function queryLogs(more) {
  const seq = ++LOG.seq;
  const p = logParams();
  p.set("limit", "300");
  if (more && LOG.next) p.set("cursor", LOG.next);
  const list = $("#log-list");
  if (!more && !LOG.entries.length) list.innerHTML = `<div class="muted small">${esc(t("common.loading"))}</div>`;
  let r;
  try {
    r = await api("/api/logs?" + p.toString());
  } catch (e) {
    if (seq === LOG.seq) list.innerHTML = `<div class="err">${esc(e.message)}</div>`;
    return;
  }
  if (seq !== LOG.seq) return;
  LOG.entries = more ? LOG.entries.concat(r.entries) : r.entries;
  LOG.next = r.next || null;
  renderLogChips();
  renderLogList();
}

// Filter „nur gleichartige Einträge“ setzen (Ereignistyp, Kategorie, Benutzer …)
function setLogFilter(kind, value) {
  if (kind === "ev") {
    const e = (LOG.status && LOG.status.events || []).find((x) => x.ev === value);
    if (e && $("#log-cat").value && $("#log-cat").value !== e.cat) $("#log-cat").value = "";
    fillLogSelects();
    $("#log-ev").value = value;
    if ($("#log-ev").value !== value) {
      const o = el("option", "", value);
      o.value = value;
      $("#log-ev").appendChild(o);
      $("#log-ev").value = value;
    }
  } else if (kind === "cat") {
    $("#log-cat").value = value;
    $("#log-ev").value = "";
    fillLogSelects();
  } else if (kind === "user") {
    $("#log-user").value = value;
  } else if (kind === "lvl") {
    $("#log-lvl").value = value;
  }
  queryLogs(false);
}

function renderLogChips() {
  const box = $("#log-chips");
  box.innerHTML = "";
  const chips = [];
  if ($("#log-lvl").value) chips.push(["lvl", $("#log-lvl").selectedOptions[0].textContent]);
  if ($("#log-cat").value) chips.push(["cat", t("log.chip.cat", { v: logCatLabel($("#log-cat").value) })]);
  if ($("#log-ev").value) chips.push(["ev", t("log.chip.ev", { v: $("#log-ev").value })]);
  if ($("#log-user").value.trim()) chips.push(["user", t("log.chip.user", { v: $("#log-user").value.trim() })]);
  if ($("#log-q").value.trim()) chips.push(["q", t("log.chip.q", { v: $("#log-q").value.trim() })]);
  for (const [k, label] of chips) {
    const c = el("span", "group-chip log-chip");
    c.appendChild(el("span", "", label));
    const x = el("button", "chip-x");
    x.type = "button";
    x.innerHTML = icon("x", 12);
    x.title = t("log.chip.remove");
    x.onclick = () => {
      const m = { lvl: "#log-lvl", cat: "#log-cat", ev: "#log-ev", user: "#log-user", q: "#log-q" };
      $(m[k]).value = "";
      if (k === "cat") fillLogSelects();
      queryLogs(false);
    };
    c.appendChild(x);
    box.appendChild(c);
  }
  // Facetten: Verteilung der geladenen Einträge nach Kategorie (klickbar)
  const fb = $("#log-facets");
  fb.innerHTML = "";
  const counts = {};
  for (const e of LOG.entries) counts[e.cat] = (counts[e.cat] || 0) + 1;
  const cats = Object.keys(counts).sort((a, b) => counts[b] - counts[a]);
  if (cats.length > 1 && !$("#log-cat").value) {
    for (const c of cats) {
      const b = el("button", "log-facet");
      b.type = "button";
      b.innerHTML = `${icon(LOG_CAT_ICON[c] || "file", 13)}<span>${esc(logCatLabel(c))}</span><b>${counts[c]}</b>`;
      b.title = t("log.facet.title", { c: logCatLabel(c) });
      b.onclick = () => setLogFilter("cat", c);
      fb.appendChild(b);
    }
  }
}

function renderLogList() {
  const list = $("#log-list");
  list.innerHTML = "";
  $("#btn-log-more").classList.toggle("hidden", !LOG.next);
  $("#log-count").textContent = t("log.count", { n: LOG.entries.length.toLocaleString(uiLocale()) });
  if (!LOG.entries.length) {
    list.appendChild(el("div", "muted log-empty", t("log.empty")));
    return;
  }
  const table = el("table", "sftp-table audit-table log-table");
  table.innerHTML = `<thead><tr><th>${esc(t("log.col.time"))}</th><th>${esc(t("log.col.lvl"))}</th><th>${esc(t("log.col.cat"))}</th><th>${esc(t("log.col.user"))}</th><th>${esc(t("log.col.msg"))}</th><th></th></tr></thead>`;
  const tb = el("tbody");
  for (const e of LOG.entries) {
    const row = el("tr", "log-row log-" + e.lvl);
    const lvlTxt = t("log.lvl." + e.lvl);
    row.innerHTML =
      `<td class="log-time">${esc(fmtTimeMs(e.ts))}</td>` +
      `<td><button type="button" class="log-lvl lvl-${esc(e.lvl)}" data-f="lvl" title="${esc(t("log.same.lvl"))}">${esc(lvlTxt)}</button></td>` +
      `<td><button type="button" class="log-link" data-f="cat" title="${esc(t("log.same.cat"))}">${icon(LOG_CAT_ICON[e.cat] || "file", 13)} ${esc(logCatLabel(e.cat))}</button></td>` +
      `<td>${e.user ? `<button type="button" class="log-link" data-f="user" title="${esc(t("log.same.user"))}">${esc(e.user)}</button>` : ""}${e.ip ? `<div class="muted small">${esc(e.ip)}</div>` : ""}</td>` +
      // Seit v1.90 keine eigene Spalte mit dem Ereignis-Code mehr: die Meldung sagt es in Worten,
      // der Code steht im Tooltip, „Gleiche Ereignisse“ (rechts) und der Filter oben finden ihn
      `<td class="log-msg" title="${esc(e.ev)}">${logMsgHtml(e)}${e.src && e.src !== "app" && e.src !== "audit" ? ` <span class="muted small">[${esc(e.src)}]</span>` : ""}</td>` +
      `<td class="log-act"></td>`;
    const same = iconButton("btn small icon log-same", "list-filter", t("log.same.title"));
    same.onclick = () => setLogFilter("ev", e.ev);
    row.querySelector(".log-act").appendChild(same);
    row.querySelectorAll("[data-f]").forEach((b) => {
      const f = b.dataset.f;
      b.onclick = () => setLogFilter(f, f === "lvl" ? (e.lvl === "debug" ? "" : e.lvl) : e[f]);
    });
    tb.appendChild(row);
  }
  table.appendChild(tb);
  list.appendChild(table);
}

function renderLogSource() {
  const box = $("#log-source");
  box.innerHTML = "";
  box.classList.toggle("hidden", !LOG.source);
  if (!LOG.source) return;
  box.innerHTML = `${icon("archive", 16)}<span>${esc(t("log.source.archive", { n: LOG.source.archive, t: LOG.source.target }))}</span>`;
  const b = iconButton("btn small with-icon", "x", t("log.source.live"), t("log.source.live"));
  b.onclick = () => { LOG.source = null; renderLogSource(); queryLogs(false); };
  box.appendChild(b);
}

function setLogLive(on) {
  if (LOG.live) { clearInterval(LOG.live); LOG.live = null; }
  if (on) {
    LOG.live = setInterval(() => {
      if ($("#modal-logs").classList.contains("hidden")) { setLogLive(false); return; }
      queryLogs(false);
    }, 5000);
  }
  const b = $("#btn-log-live");
  b.innerHTML = icon(on ? "pause" : "play", 16);
  b.title = t(on ? "log.live.off" : "log.live.on");
  b.classList.toggle("primary", on);
}

function exportLogs(fmt) {
  const p = logParams();
  p.set("format", fmt);
  download("/api/logs/export?" + p.toString(), "");
}

// Speicher & Archiv
async function renderLogStore() {
  const pane = $("#log-store");
  pane.innerHTML = `<div class="muted small">${esc(t("common.loading"))}</div>`;
  const s = await loadLogStatus();
  if (!s || LOG.tab !== "store") return;
  pane.innerHTML = "";
  const maxB = s.settings.max_mb * 1024 * 1024;
  const pct = Math.min(100, (s.total_bytes * 100) / maxB);
  const days = Object.keys(s.days || {}).length;
  const meter = el("div", "db-meter");
  meter.appendChild(el("div", "db-meter-label", t("log.store.usage", { u: fmtSize(s.total_bytes), m: fmtSize(maxB), p: numFmt(pct, 1), d: days, r: s.settings.retention_days })));
  const bar = el("div", "db-bar");
  bar.setAttribute("role", "meter");
  bar.setAttribute("aria-valuemin", "0");
  bar.setAttribute("aria-valuemax", "100");
  bar.setAttribute("aria-valuenow", pct.toFixed(1));
  bar.setAttribute("aria-label", t("log.store.usage.aria"));
  const fill = el("div", "db-bar-fill" + (pct > 90 ? " warn" : ""));
  fill.style.width = pct + "%";
  bar.appendChild(fill);
  meter.appendChild(bar);
  pane.appendChild(meter);
  const dl = el("dl", "about-list dev-facts");
  const add = (k, v) => { dl.appendChild(el("dt", "", k)); dl.appendChild(el("dd", "", v == null || v === "" ? "–" : String(v))); };
  add(t("log.store.range"), s.oldest_day ? `${s.oldest_day} – ${s.newest_day}` : "");
  add(t("log.store.limits"), t("log.store.limits.val", { d: s.settings.retention_days, m: mibFmt(s.settings.max_mb) }));
  add(t("log.store.datafree"), s.data_free_bytes != null ? fmtSize(s.data_free_bytes) : "");
  if (s.dropped) add(t("log.store.dropped"), s.dropped.toLocaleString(uiLocale()));
  const lm = s.last_maintenance;
  add(t("log.store.lastmaint"), lm ? t("log.store.lastmaint.val", { t: fmtTimeMs(lm.ts), n: lm.deleted_age + lm.deleted_size, f: fmtSize(lm.freed_bytes) }) : t("db.never"));
  const la = s.last_archive;
  add(t("log.store.lastarch"), la ? t("log.store.lastarch.val", { t: fmtTimeMs(la.ts), n: la.archived, tg: la.target, e: la.errors.length }) : t("db.never"));
  pane.appendChild(dl);
  if (la && la.errors && la.errors.length) pane.appendChild(el("div", "err small", la.errors.slice(0, 3).join(" · ")));

  const usable = (s.targets || []).filter((x) => x.available && x.writable);
  // Lokale Log-Dateien
  pane.appendChild(el("h3", "log-h3", t("log.files")));
  // Auswahl je Zeile (ganze Zeile klickbar); kein „Alle“-Kästchen im Kopf mehr.
  const table = el("table", "log-files");
  table.innerHTML = `<thead><tr><th class="log-files-cb"><span class="sr-only">${esc(t("log.files.sel"))}</span></th><th>${esc(t("log.files.day"))}</th><th>${esc(t("log.files.name"))}</th><th class="num">${esc(t("db.col.bytes"))}</th></tr></thead>`;
  const tb = el("tbody");
  for (const f of s.files || []) {
    const row = el("tr");
    row.title = t("log.files.sel.title");
    row.innerHTML = `<td class="log-files-cb"><input type="checkbox" class="log-file-sel" value="${esc(f.name)}" aria-label="${esc(f.name)}"></td><td class="log-files-day">${esc(f.day)}</td><td><span class="log-files-name"><code>${esc(f.name)}</code>${f.active ? `<span class="log-badge ok">${esc(t("log.files.active"))}</span>` : ""}</span></td><td class="num">${esc(fmtSize(f.bytes))}</td>`;
    const cb = row.querySelector("input");
    const mark = () => row.classList.toggle("sel", cb.checked);
    cb.onchange = mark;
    row.onclick = (ev) => { if (ev.target !== cb) { cb.checked = !cb.checked; mark(); } };
    tb.appendChild(row);
  }
  table.appendChild(tb);
  pane.appendChild(table);

  const acts = el("div", "archive-actions log-arch-acts");
  const sel = el("select");
  sel.id = "log-arch-target";
  sel.title = t("log.arch.target");
  for (const tg of usable) {
    const o = el("option", "", tg.path);
    o.value = tg.path;
    sel.appendChild(o);
  }
  if (s.settings.archive_target) sel.value = s.settings.archive_target;
  const delLbl = el("label", "log-arch-del");
  delLbl.title = t("log.arch.delete.title");
  delLbl.innerHTML = `<input type="checkbox" id="log-arch-del"><span>${esc(t("log.arch.delete"))}</span>`;
  const bArch = iconButton("btn primary with-icon", "archive", t("log.arch.btn.title"), t("log.arch.btn"));
  bArch.disabled = !usable.length;
  bArch.onclick = async () => {
    const files = [...table.querySelectorAll(".log-file-sel:checked")].map((c) => c.value);
    if (!files.length) { toast(t("log.arch.nosel"), "error"); return; }
    const del = $("#log-arch-del").checked;
    if (del && !(await uiConfirm(t("log.arch.delete.confirm", { n: files.length }), { danger: true }))) return;
    bArch.disabled = true;
    try {
      const r = await api("/api/logs/archive", { method: "POST", json: { target: sel.value, files, delete_source: del } });
      toast(t("log.arch.done", { n: r.archived, a: fmtSize(r.bytes_in), b: fmtSize(r.bytes_out), d: r.deleted }) + (r.errors.length ? " · " + r.errors[0] : ""), r.errors.length ? "error" : "ok");
    } catch (e) {
      toast(e.message, "error");
    }
    renderLogStore();
  };
  const bMaint = iconButton("btn with-icon log-maint", "activity", t("log.maint.title"), t("log.maint"));
  bMaint.onclick = async () => {
    bMaint.disabled = true;
    try {
      const r = await api("/api/logs/maintain", { method: "POST" });
      toast(t("log.maint.done", { n: r.deleted_age + r.deleted_size, f: fmtSize(r.freed_bytes) }));
    } catch (e) { toast(e.message, "error"); }
    renderLogStore();
  };
  if (usable.length) { acts.appendChild(sel); acts.appendChild(delLbl); }
  acts.appendChild(bArch);
  acts.appendChild(bMaint);
  pane.appendChild(acts);
  if (!usable.length) pane.appendChild(el("div", "form-hint", t("log.arch.unavailable")));
  // Archivziele
  pane.appendChild(el("h3", "log-h3", t("log.targets")));
  if (!(s.targets || []).length) {
    pane.appendChild(el("div", "form-hint", t("log.targets.none")));
  }
  for (const tg of s.targets || []) {
    const card = el("div", "log-target");
    const st = !tg.available ? ["err", t("log.tg.missing")] : !tg.writable ? ["err", t("log.tg.ro")] : !tg.separate_device ? ["warn", t("log.tg.samedisk")] : ["ok", t("log.tg.ok")];
    card.innerHTML = `<div class="log-target-head">${icon(tg.separate_device ? "usb" : "hard-drive", 18)}<code>${esc(tg.path)}</code><span class="log-badge ${st[0]}">${esc(st[1])}</span></div>` +
      `<div class="muted small">${tg.total_bytes ? esc(t("log.tg.space", { f: fmtSize(tg.free_bytes), t: fmtSize(tg.total_bytes) })) + " · " : ""}${esc(t("log.tg.archives", { n: tg.archives, s: fmtSize(tg.archive_bytes) }))}</div>`;
    if (tg.available) {
      const bList = iconButton("btn small with-icon", "folder-open", t("log.tg.show.title"), t("log.tg.show"));
      const listBox = el("div", "log-archives");
      bList.onclick = () => renderLogArchives(tg.path, listBox);
      const acts = el("div", "archive-actions");
      acts.appendChild(bList);
      card.appendChild(acts);
      card.appendChild(listBox);
    }
    pane.appendChild(card);
  }

  const how = el("div", "dev-how");
  how.innerHTML = t("log.store.howto.html");
  pane.appendChild(how);
}

async function renderLogArchives(target, box) {
  box.innerHTML = `<div class="muted small">${esc(t("common.loading"))}</div>`;
  let r;
  try {
    r = await api("/api/logs/archives?target=" + encodeURIComponent(target));
  } catch (e) {
    box.innerHTML = `<div class="err">${esc(e.message)}</div>`;
    return;
  }
  box.innerHTML = "";
  if (!r.archives.length) { box.appendChild(el("div", "muted small", t("log.tg.empty"))); return; }
  const table = el("table", "sftp-table audit-table db-table");
  table.innerHTML = `<thead><tr><th>${esc(t("log.files.day"))}</th><th>${esc(t("log.files.name"))}</th><th class="num">${esc(t("db.col.bytes"))}</th><th></th></tr></thead>`;
  const tb = el("tbody");
  for (const a of r.archives) {
    const row = el("tr");
    row.innerHTML = `<td>${esc(a.day)}</td><td><code>${esc(a.name)}</code></td><td class="num">${esc(fmtSize(a.bytes))}</td><td class="log-arch-btns"></td>`;
    const cell = row.querySelector(".log-arch-btns");
    const bView = iconButton("btn small icon", "eye", t("log.tg.view"));
    bView.onclick = () => {
      LOG.source = { target, archive: a.name };
      $("#log-range").value = "0";
      showLogTab("view");
      renderLogSource();
      queryLogs(false);
    };
    const bDl = iconButton("btn small icon", "download", t("log.tg.download"));
    bDl.onclick = () => download(`/api/logs/archives/download?target=${encodeURIComponent(target)}&name=${encodeURIComponent(a.name)}`, a.name);
    const bDel = iconButton("btn small icon danger", "trash-2", t("log.tg.delete"));
    bDel.onclick = async () => {
      if (!(await uiConfirm(t("log.tg.delete.confirm", { n: a.name }), { danger: true }))) return;
      try {
        await api(`/api/logs/archives?target=${encodeURIComponent(target)}&name=${encodeURIComponent(a.name)}`, { method: "DELETE" });
        renderLogArchives(target, box);
      } catch (e) { toast(e.message, "error"); }
    };
    cell.append(bView, bDl, bDel);
    tb.appendChild(row);
  }
  table.appendChild(tb);
  box.appendChild(table);
}

// Einstellungen
async function renderLogSettings() {
  const pane = $("#log-settings");
  const s = LOG.status || (await loadLogStatus());
  if (!s || LOG.tab !== "settings") return;
  const st = s.settings;
  const lim = s.limits;
  const usable = (s.targets || []).filter((x) => x.available && x.writable);
  pane.innerHTML = `
    <div class="form-grid">
      <label><span>${esc(t("log.set.days"))}</span><input id="log-set-days" type="number" min="1" max="${lim.max_retention_days}" value="${st.retention_days}">
        <span class="form-hint">${esc(t("log.set.days.hint", { n: lim.max_retention_days }))}</span></label>
      <label><span>${esc(t("log.set.mb"))}</span><input id="log-set-mb" type="number" min="${lim.min_mb}" max="${lim.max_mb}" step="1" value="${st.max_mb}">
        <span class="form-hint">${esc(t("log.set.mb.hint", { n: mibFmt(lim.max_mb) }))}</span></label>
      <label><span>${esc(t("log.set.lvl"))}</span><select id="log-set-lvl">
        <option value="debug">${esc(t("log.lvl.debug"))}</option><option value="info">${esc(t("log.lvl.info"))}</option>
        <option value="warn">${esc(t("log.lvl.warn"))}</option><option value="error">${esc(t("log.lvl.error"))}</option></select>
        <span class="form-hint">${esc(t("log.set.lvl.hint"))}</span></label>
      <label><span>${esc(t("log.set.target"))}</span><select id="log-set-target"><option value="">${esc(t("log.set.target.none"))}</option>
        ${(s.targets || []).map((x) => `<option value="${esc(x.path)}"${x.available && x.writable ? "" : " disabled"}>${esc(x.path)}${x.available ? "" : " – " + esc(t("log.tg.missing"))}</option>`).join("")}</select>
        <span class="form-hint">${esc(t("log.set.target.hint"))}</span></label>
    </div>
    <label class="radio"><input type="checkbox" id="log-set-auto"${st.archive_auto ? " checked" : ""}> <span>${esc(t("log.set.auto"))}</span></label>
    <div class="form-hint">${esc(t("log.set.auto.hint"))}</div>
    <div class="archive-actions"><button class="btn primary" id="btn-log-set-save">${esc(t("common.save"))}</button></div>
    <div class="dev-how">${t("log.set.howto.html")}</div>`;
  $("#log-set-lvl").value = st.min_level;
  $("#log-set-target").value = st.archive_target || "";
  if (!usable.length) $("#log-set-auto").disabled = !st.archive_auto;
  $("#btn-log-set-save").onclick = async () => {
    const body = {
      retention_days: Number($("#log-set-days").value) || lim.max_retention_days,
      max_mb: Number($("#log-set-mb").value) || lim.max_mb,
      min_level: $("#log-set-lvl").value,
      archive_auto: $("#log-set-auto").checked,
      archive_target: $("#log-set-target").value,
    };
    try {
      await api("/api/logs/settings", { method: "PUT", json: body });
      toast(t("log.set.saved"));
      await loadLogStatus();
      renderLogSettings();
    } catch (e) { toast(e.message, "error"); }
  };
}

function setupLogs() {
  $("#btn-logs").onclick = openLogsModal;
  document.querySelectorAll("#modal-logs .help-tab").forEach((b) => {
    b.onclick = () => { showLogTab(b.dataset.logTab); if (b.dataset.logTab === "view") queryLogs(false); };
  });
  const refilter = () => { renderLogChips(); queryLogs(false); };
  $("#log-range").onchange = () => {
    const c = $("#log-range").value === "custom";
    $("#log-from").classList.toggle("hidden", !c);
    $("#log-to").classList.toggle("hidden", !c);
    if (!c) refilter();
  };
  $("#log-from").onchange = refilter;
  $("#log-to").onchange = refilter;
  $("#log-lvl").onchange = refilter;
  $("#log-cat").onchange = () => { $("#log-ev").value = ""; fillLogSelects(); refilter(); };
  $("#log-ev").onchange = refilter;
  let tmr = null;
  const debounced = () => { clearTimeout(tmr); tmr = setTimeout(refilter, 350); };
  $("#log-user").oninput = debounced;
  $("#log-q").oninput = debounced;
  $("#btn-log-refresh").onclick = async () => { await loadLogStatus(); queryLogs(false); };
  $("#btn-log-more").onclick = () => queryLogs(true);
  $("#btn-log-live").onclick = () => setLogLive(!LOG.live);
  $("#btn-log-reset").onclick = () => {
    $("#log-range").value = "86400";
    $("#log-from").classList.add("hidden");
    $("#log-to").classList.add("hidden");
    for (const id of ["#log-lvl", "#log-cat", "#log-ev", "#log-user", "#log-q"]) $(id).value = "";
    fillLogSelects();
    queryLogs(false);
  };
  $("#btn-log-csv").onclick = () => exportLogs("csv");
  $("#btn-log-jsonl").onclick = () => exportLogs("jsonl");
}

function init() {
  applyI18n();
  Theme.init();
  A11y.init();
  UserMenu.init();
  Dialogs.init();
  setupTabbarKeys();
  Sidebar.load();
  Sidebar.initDrag();

  $("#btn-sidebar").onclick = () => Sidebar.toggle();
  $("#btn-hide").onclick = () => Sidebar.toggle();
  $("#btn-dock").onclick = () => Sidebar.dock();
  $("#btn-side-new-group").onclick = () => openGroupModal(null);
  $("#btn-help").onclick = () => toggleHelp();
  document.querySelectorAll("#modal-help .help-tab").forEach((b) => {
    b.onclick = () => showHelpTab(b.dataset.helpTab);
  });
  $("#help-lightbox").onclick = closeHelpLightbox;
  $("#btn-new-conn").onclick = () => openConnModal(null);
  $("#btn-keys").onclick = () => openKeysModal();
  setupCa();
  $("#btn-archive").onclick = openArchiveModal;
  $("#btn-bk-create").onclick = createBackup;
  $("#bk-file").addEventListener("change", uploadBackup);
  $("#btn-security").onclick = () => openSecurityModal();
  // E-Mail: Server hier, Empfänger bei Traps bzw. Schwellwerten – direkt dorthin springen
  $("#btn-smtp-to-traps").onclick = async () => { $("#modal-security").classList.add("hidden"); await openDevicesModal("devices"); DEV.view = "settings"; DEV.clear = new Set(); renderDevTree(); renderDevDetail(); };
  $("#btn-smtp-to-alerts").onclick = async () => { $("#modal-security").classList.add("hidden"); await openDevicesModal("devices"); $("#btn-dev-thresholds").click(); };
  $("#btn-audit-refresh").onclick = renderAudit;
  $("#btn-user-export").onclick = async () => {
    try {
      const r = await fetch("/api/user-export", { headers: { Authorization: "Bearer " + S.token } });
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      const blob = await r.blob();
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = `user-export-${S.username || "user"}.json`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
      toast(t("sec.userexport.done"));
    } catch (e) { toast(e.message, "error"); }
  };
  $("#btn-oidc-save").onclick = saveOidc;
  $("#btn-smtp-save").onclick = saveSmtp;
  $("#btn-smtp-test").onclick = testSmtp;
  $("#smtp-sec").onchange = () => { $("#smtp-port").value = { starttls: 587, tls: 465, none: 25 }[$("#smtp-sec").value]; };
  document.querySelectorAll("#win-devices [data-win-tab]").forEach((b) => { b.onclick = () => setDevWinTab(b.dataset.winTab); });
  $("#btn-multiexec").onclick = openMultiExecModal;
  $("#btn-firmware").onclick = () => openFirmwareModal();
  setupFwInstall();
  $("#btn-fw-upload").onclick = uploadFirmware;
  initFilePicks();
  $("#btn-multi-run").onclick = runMultiExec;
  $("#mx-target-ssh").onclick = () => mxSetTarget("ssh");
  $("#mx-target-api").onclick = () => mxSetTarget("api");
  $("#mx-api-all").onchange = renderApiList;
  $("#devapi-kind").onchange = devApiRender;
  $("#devapi-tls").onchange = devApiRender;
  $("#btn-devapi-save").onclick = devApiSave;
  $("#btn-devapi-auto").onclick = devApiAuto;
  $("#btn-devapi-test").onclick = devApiTest;
  $("#btn-multi-all").onclick = () => { document.querySelectorAll("#multi-conn-list .dev-pick-row:not(.hidden) input:not(:disabled)").forEach((c) => (c.checked = true)); updateMultiCount(); mxApiSyntax(); };
  $("#btn-multi-none").onclick = () => { document.querySelectorAll("#multi-conn-list .dev-pick-row:not(.hidden) input").forEach((c) => (c.checked = false)); updateMultiCount(); mxApiSyntax(); };
  $("#multi-filter").oninput = filterMultiExec;
  $("#btn-disc-start").onclick = runDiscoveryScan;
  $("#disc-iface").onchange = onDiscoveryIfaceChange;
  $("#disc-snmp").onchange = onDiscSnmpToggle;
  $("#disc-snmp-ver").onchange = onDiscSnmpToggle;
  $("#btn-disc-import").onclick = importDiscovered;
  $("#btn-devices").onclick = () => openDevicesModal();
  $("#dev-filter").oninput = renderDevTree;
  $("#dev-groupby").onchange = renderDevTree;
  $("#btn-dev-refresh").onclick = () => loadDevices();
  $("#btn-dev-new").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "new"; DEV.sel = null; DEV.tab = "general"; DEV.clear = new Set(); renderDevTree(); renderDevDetail(); };
  $("#btn-dev-traps").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "traps"; renderDevTree(); renderDevDetail(); };
  $("#btn-dev-inventory").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "inventory"; renderDevTree(); renderDevDetail(); };
  $("#btn-dev-db").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "db"; renderDevTree(); renderDevDetail(); };
  $("#btn-dev-alerts").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "alerts"; renderDevTree(); renderDevDetail(); };
  $("#btn-dev-thresholds").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "thresholds"; renderDevTree(); renderDevDetail(); };
  $("#btn-dev-stds").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "customstd"; DEV.cstdSel = null; renderDevTree(); renderDevDetail(); };
  $("#btn-dev-demo").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "demo"; renderDevTree(); renderDevDetail(); };
  $("#btn-dev-status").onclick = async () => { if (!(await devLeaveOk())) return; DEV.view = "statusboard"; renderDevTree(); renderDevDetail(); };
  $("#btn-macro-save").onclick = saveMacroEditor;
  $("#btn-macro-folder-ok").onclick = saveMacroFolderDialog;
  $("#macro-folder-path").onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); saveMacroFolderDialog(); } };
  $("#macro-kind").onchange = () => ($("#macro-kind-hint").textContent = mxKindHint($("#macro-kind").value));
  $("#macro-shared").onchange = () => $("#macro-groups-wrap").classList.toggle("dim", !$("#macro-shared").checked);
  $("#mx-kind").onchange = mxShowCurrent;
  $("#btn-mx-save").onclick = () => mxMultiSave(false);
  $("#btn-mx-saveas").onclick = () => mxMultiSave(true);
  $("#btn-mx-clear").onclick = () => { MX.loaded = null; MX.varVals = {}; $("#multi-cmds").value = ""; $("#mx-kind").value = "macro"; mxShowCurrent(); mxRenderVars(); refreshMacroLibs(); $("#multi-cmds").focus(); };
  let mxVarTimer = null;
  $("#multi-cmds").oninput = () => { clearTimeout(mxVarTimer); mxVarTimer = setTimeout(mxRenderVars, 250); };
  $("#btn-logout").onclick = doLogout;
  $("#btn-save-conn").onclick = saveConn;
  $("#btn-test-conn").onclick = testConn;
  $("#btn-forget-hostkey").onclick = forgetHostKey;
  $("#btn-add-forward").onclick = () => {
    forwardRows.push({ id: "", type: "local", enabled: false, bind_addr: "127.0.0.1", bind_port: 8080, target_host: "", target_port: 80 });
    drawForwardRows();
  };
  // Auge: Passwort 30 s einblenden (Default: ausgeblendet)
  document.querySelectorAll(".pw-eye").forEach((b) => {
    b.addEventListener("click", () => togglePwEye(b));
    hidePwEye(b);
  });
  // Wiederholungsfelder: Vergleich live beim Tippen in beiden Feldern
  document.querySelectorAll("[data-pw-match]").forEach((rep) => {
    const first = document.getElementById(rep.dataset.pwMatch);
    rep.addEventListener("input", () => updatePwMatch(rep));
    if (first) first.addEventListener("input", () => updatePwMatch(rep));
  });

  $("#btn-save-group").onclick = saveGroup;
  $("#btn-gen-key").onclick = generateKey;
  $("#btn-import-key").onclick = importKey;
  $("#btn-do-export").onclick = doExport;
  $("#btn-create-archive").onclick = createArchive;
  $("#btn-do-arc-import").onclick = doArchiveImport;
  $("#btn-login").onclick = () => {
    // Knopf während der Prüfung sperren und „Bitte warten“ zeigen (Passwort-Hash dauert spürbar)
    UX.busy($("#btn-login"), $("#login-username").readOnly && S.vaultLocked ? doUnlock() : doLogin());
  };
  $("#btn-sec-pw").onclick = () => UX.busy($("#btn-sec-pw"), changePassword());
  $("#btn-pwchange").onclick = () => UX.busy($("#btn-pwchange"), doForcedPasswordChange());
  $("#btn-pwchange-logout").onclick = doLogout;
  const pwChangeEnter = (e) => { if (e.key === "Enter") $("#btn-pwchange").click(); };
  ["#pwchange-cur", "#pwchange-new", "#pwchange-new2"].forEach((id) => { $(id).onkeydown = pwChangeEnter; });
  $("#btn-totp-begin").onclick = totpBegin;
  $("#btn-totp-enable").onclick = totpEnable;
  $("#btn-totp-disable").onclick = totpDisable;
  document.querySelectorAll('input[name="sec-mode"]').forEach((r) => {});
  const loginEnter = (e) => { if (e.key === "Enter") $("#btn-login").click(); };
  $("#login-username").onkeydown = loginEnter;
  $("#login-password").onkeydown = loginEnter;
  $("#login-totp").onkeydown = loginEnter;
  $("#btn-login-totp-show").onclick = () => { loginTotpField(true); $("#login-totp").focus(); };
  $("#login-username").addEventListener("input", () => loginTotpField(false));
  $("#btn-new-user-sec").onclick = openUserModal;
  $("#btn-nu-create").onclick = createUser;
  // Gruppe direkt im Verbindungs-Editor anlegen (Funktionen des Gruppe-Buttons)
  $("#btn-conn-new-group").onclick = () => {
    openGroupModal(null, (newId) => {
      fillGroupSelect($("#f-group"), newId);
    });
  };
  $("#btn-group-create").onclick = createUserGroup;
  const nuEnter = (e) => { if (e.key === "Enter" && !$("#btn-nu-create").disabled) createUser(); };
  $("#nu-name").addEventListener("input", validateUserForm);
  $("#nu-pass").addEventListener("input", validateUserForm);
  $("#nu-pass2").addEventListener("input", validateUserForm);
  $("#nu-name").onkeydown = nuEnter;
  $("#nu-pass").onkeydown = nuEnter;
  $("#nu-pass2").onkeydown = nuEnter;
  $("#btn-rp-save").onclick = doResetPw;
  const rpEnter = (e) => { if (e.key === "Enter" && !$("#btn-rp-save").disabled) doResetPw(); };
  ["#rp-pass", "#rp-pass2"].forEach((id) => {
    $(id).addEventListener("input", validateResetPw);
    $(id).onkeydown = rpEnter;
  });
  $("#btn-ldap-save").onclick = saveLdap;
  $("#btn-ldap-test").onclick = testLdap;
  $("#btn-ldap-map-add").onclick = () => { ldapMappingRows.push({ dn: "", gid: "" }); drawLdapMapping(); };
  $("#f-protocol").onchange = () => {
    const p = currentProtocol();
    const cur = parseInt($("#f-port").value) || 0;
    if (Object.values(PROTOCOL_DEFAULT_PORTS).includes(cur) || !cur) {
      $("#f-port").value = PROTOCOL_DEFAULT_PORTS[p] || 22;
    }
    updateAuthVisibility();
  };
  $("#auth-pw").onchange = updateAuthVisibility;
  $("#auth-key").onchange = updateAuthVisibility;
  $("#auth-sshca").onchange = updateAuthVisibility;
  // Oben rechts ein X an jedem Dialog (nicht Anmeldung/Pflicht-Passwortwechsel/Assistent mit eigenem Ablauf)
  document.querySelectorAll(".modal-backdrop:not(#modal-login):not(#modal-pwchange):not(#modal-setup) > .modal").forEach((md) => {
    if (md.querySelector(":scope > .modal-x")) return;
    const x = el("button", "modal-x");
    x.type = "button";
    x.setAttribute("data-close", "");
    x.setAttribute("data-i18n-title", "win.close");
    x.title = t("win.close");
    x.setAttribute("aria-label", t("win.close"));
    x.innerHTML = icon("x", 16);
    md.appendChild(x);
  });
  document.querySelectorAll("[data-close]").forEach((b) => {
    b.onclick = () => guardedClose(b.closest(".modal-backdrop"));
  });
  setupDirtyGuard();

  setupSidebarFilter();
  setupSidebarKeys();
  setupSideTabs();
  setupGlobalKeys();
  setupLogs();
  setupAppcfg();
  setupSetup();

  (async () => {
    const st = await refreshAuthStatus();
    if (!st.authenticated && !st.open_access) {
      S.awaitingLogin = true;
      showLogin();
      return;
    }
    if (S.mustChangePassword) {
      showPasswordChange();
      return;
    }
    if (S.vaultLocked) {
      showUnlock();
      return;
    }
    loadState().catch((e) => {
      if (!String(e.message).includes(t("login.err.required"))) toast(e.message, "error");
    });
    // Nach Sprachwechsel neu geladen: Nutzermenü wieder öffnen
    let reopen = false;
    try { reopen = sessionStorage.getItem("avpilot_open_umenu") === "1"; sessionStorage.removeItem("avpilot_open_umenu"); } catch (_) { /* egal */ }
    if (reopen) UserMenu.open();
  })();

  setInterval(refreshForwards, 4000);
}

document.addEventListener("DOMContentLoaded", init);
