// AV Pilot – Nutzerführung (seit v1.93, Nutzeraudit Teil 2, Punkte 30–57).
// Eigene Datei, damit die Hilfen an einer Stelle liegen; app.js ruft sie über kurze
// Aufrufe (UX.…) auf. Wird VOR app.js geladen und greift erst zur Laufzeit auf dessen
// Funktionen ($, el, t, icon, iconEl, S …) zu.
"use strict";

const UX = {
  // -------------------------------------------------------------------------
  // Punkt 33: Meldungen. Fehler bleiben stehen, bis man sie schließt; alle
  // Meldungen der Sitzung stehen in der Liste „Letzte Meldungen“ (Glocke).
  // -------------------------------------------------------------------------
  notes: [],
  unseen: 0,
  toastTimer: null,
  TOAST_MS: 5000,
  NOTES_MAX: 50,

  toast(msg, kind = "ok") {
    const tEl = document.getElementById("toast");
    if (!tEl) return;
    const text = String(msg ?? "");
    const sticky = kind === "error";
    tEl.setAttribute("aria-live", sticky ? "assertive" : "polite");
    tEl.textContent = "";
    tEl.className = kind;
    const span = document.createElement("span");
    span.className = "toast-text";
    span.textContent = text;
    tEl.appendChild(span);
    clearTimeout(UX.toastTimer);
    if (sticky) {
      const b = iconEl("button", "toast-close", "x", 14);
      b.type = "button";
      b.title = t("ux.toast.close");
      b.setAttribute("aria-label", b.title);
      b.onclick = () => tEl.classList.add("hidden");
      tEl.appendChild(b);
    } else {
      UX.toastTimer = setTimeout(() => tEl.classList.add("hidden"), UX.TOAST_MS);
    }
    UX.noteAdd(text, kind);
  },

  noteAdd(text, kind) {
    if (!text) return;
    UX.notes.unshift({ text, kind, at: Date.now() });
    if (UX.notes.length > UX.NOTES_MAX) UX.notes.length = UX.NOTES_MAX;
    const pop = document.getElementById("notes-pop");
    const open = pop && !pop.classList.contains("hidden");
    if (kind === "error" && !open) UX.unseen += 1;
    UX.notesBadge();
    if (open) UX.notesRender();
  },

  notesBadge() {
    const b = document.getElementById("btn-notes");
    if (!b) return;
    let badge = b.querySelector(".notes-badge");
    if (!UX.unseen) { if (badge) badge.remove(); return; }
    if (!badge) { badge = el("span", "notes-badge"); b.appendChild(badge); }
    badge.textContent = UX.unseen > 99 ? "99+" : String(UX.unseen);
  },

  notesRender() {
    const list = document.getElementById("notes-list");
    if (!list) return;
    list.textContent = "";
    if (!UX.notes.length) { list.appendChild(el("p", "muted notes-empty", t("ux.notes.empty"))); return; }
    const fmt = new Intl.DateTimeFormat(typeof uiLocale === "function" ? uiLocale() : undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit" });
    for (const n of UX.notes) {
      const row = el("div", "notes-row " + (n.kind === "error" ? "error" : "ok"));
      row.append(el("span", "notes-time", fmt.format(new Date(n.at))), el("span", "notes-text", n.text));
      list.appendChild(row);
    }
  },

  notesToggle(show) {
    const pop = document.getElementById("notes-pop");
    const b = document.getElementById("btn-notes");
    const open = show !== undefined ? show : pop.classList.contains("hidden");
    pop.classList.toggle("hidden", !open);
    b.setAttribute("aria-expanded", String(open));
    if (open) { UX.unseen = 0; UX.notesBadge(); UX.notesRender(); }
  },

  // -------------------------------------------------------------------------
  // Punkt 32: offene Alarme im Titel des Browser-Tabs; auf Wunsch Browser-
  // Benachrichtigung und Ton bei einem neuen kritischen Alarm (je Browser).
  // -------------------------------------------------------------------------
  alertTitle(crit, warn) {
    const n = (crit || 0) + (warn || 0);
    document.title = n ? `(${n > 99 ? "99+" : n}) AV Pilot` : "AV Pilot";
  },

  notifyOn() { return localStorage.getItem("avpilot_alert_notify") === "1"; },

  async notifySet(on) {
    if (on && "Notification" in window && Notification.permission !== "granted") {
      let p = Notification.permission;
      if (p === "default") { try { p = await Notification.requestPermission(); } catch (_) { p = "denied"; } }
      if (p !== "granted") toast(t("ux.notify.denied"), "error"); // Ton bleibt trotzdem möglich
    }
    localStorage.setItem("avpilot_alert_notify", on ? "1" : "0");
  },

  alertNotify(text) {
    if (!UX.notifyOn()) return;
    try {
      if ("Notification" in window && Notification.permission === "granted") {
        const n = new Notification("AV Pilot", { body: text, icon: "icon-192.png", tag: "avpilot-alert" });
        n.onclick = () => { window.focus(); n.close(); if (typeof openAlertList === "function") openAlertList(); };
      }
    } catch (_) { /* z. B. in eingebetteten Ansichten nicht erlaubt */ }
    UX.beep();
  },

  beep() {
    try {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      const ac = UX._ac || (UX._ac = new AC());
      const now = ac.currentTime;
      for (const [f, at] of [[880, 0], [660, 0.22]]) {
        const o = ac.createOscillator(), g = ac.createGain();
        o.frequency.value = f;
        g.gain.setValueAtTime(0.0001, now + at);
        g.gain.exponentialRampToValueAtTime(0.15, now + at + 0.02);
        g.gain.exponentialRampToValueAtTime(0.0001, now + at + 0.2);
        o.connect(g).connect(ac.destination);
        o.start(now + at);
        o.stop(now + at + 0.21);
      }
    } catch (_) { /* Ton ist nur ein Zusatz */ }
  },

  // -------------------------------------------------------------------------
  // Punkt 34: Browser-Tab nicht versehentlich schließen, solange Sitzungen
  // offen sind oder ein Formular ungespeicherte Eingaben hat.
  // -------------------------------------------------------------------------
  leaveGuard() {
    window.addEventListener("beforeunload", (e) => {
      const sessions = typeof S !== "undefined" && (S.tabs || []).some((tb) => tb.type !== "dev");
      const dirty = typeof isGuardDirty === "function" &&
        [...document.querySelectorAll("[data-guard]")].some((m) => !m.classList.contains("hidden") && isGuardDirty(m));
      if (sessions || dirty) { e.preventDefault(); e.returnValue = ""; }
    });
  },

  // -------------------------------------------------------------------------
  // Punkt 37: Ende oder Fehlschlag einer Terminal-Sitzung.
  // -------------------------------------------------------------------------
  termTail() {
    let buf = "";
    const dec = new TextDecoder("utf-8", { fatal: false });
    return {
      reset() { buf = ""; },
      add(bytes) { buf = (buf + dec.decode(bytes, { stream: true })).slice(-1500); },
      text() { return buf; },
    };
  },

  // Aus der letzten Ausgabe eine verständliche Ursache ableiten (Schlüssel ux.term.hint.*).
  termHint(tail) {
    const s = tail.toLowerCase();
    if (/host ?key|hostschlüssel|known_hosts/.test(s)) return "hostkey";
    if (/connection refused|os error 111|os error 10061/.test(s)) return "refused";
    if (/timed out|timeout|zeitüberschreitung|os error 110/.test(s)) return "timeout";
    if (/no route|unreachable|os error 113|os error 101/.test(s)) return "route";
    if (/failed to lookup|name or service not known|dns|nodename nor servname/.test(s)) return "dns";
    if (/authenti|anmeldung|permission denied|passwor|access denied/.test(s)) return "auth";
    return "";
  },

  paneEndClear(body) {
    const old = body.querySelector(":scope > .term-ended");
    if (old) old.remove();
  },

  paneEnded(body, conn, tail, acts) {
    UX.paneEndClear(body);
    // Fett-rote Zeile des Servers = Verbindungsaufbau gescheitert, sonst normales Ende
    const failed = tail.includes("\x1b[1;31m");
    const bar = el("div", "term-ended" + (failed ? " failed" : ""));
    bar.setAttribute("role", "status");
    const txt = el("div", "term-ended-text");
    txt.appendChild(el("b", "", t(failed ? "ux.term.failed.title" : "ux.term.ended.title")));
    const hint = failed ? UX.termHint(tail) : "";
    if (hint) txt.appendChild(el("span", "", " " + t("ux.term.hint." + hint, { host: conn.host || "", port: conn.port || "" })));
    bar.appendChild(txt);
    const bRe = iconButton("btn small primary with-icon", "refresh-cw", t("ux.term.reconnect"), t("ux.term.reconnect"));
    bRe.onclick = () => { bar.remove(); acts.reconnect(); };
    bar.appendChild(bRe);
    if (acts.edit) {
      const bEd = iconButton("btn small with-icon", "pencil", t("ux.term.edit"), t("ux.term.edit"));
      bEd.onclick = acts.edit;
      bar.appendChild(bEd);
    }
    const bX = iconEl("button", "btn small icon", "x", 14);
    bX.title = t("ux.toast.close");
    bX.setAttribute("aria-label", bX.title);
    bX.onclick = () => bar.remove();
    bar.appendChild(bX);
    body.appendChild(bar);
  },

  // -------------------------------------------------------------------------
  // Punkt 38: Vorwarnung, bevor die Anmeldung endet (SESSION_MAX_DAYS).
  // -------------------------------------------------------------------------
  sessionTimer: null,
  SESSION_WARN_SECS: 600,

  sessionWatch(expTs) {
    clearTimeout(UX.sessionTimer);
    if (!expTs) return;
    const left = expTs - Math.floor(Date.now() / 1000);
    if (left <= 0) return;
    const warn = () => {
      const time = new Intl.DateTimeFormat(typeof uiLocale === "function" ? uiLocale() : undefined, { hour: "2-digit", minute: "2-digit" }).format(new Date(expTs * 1000));
      toast(t("ux.session.soon", { time }), "error");
    };
    const wait = left - UX.SESSION_WARN_SECS;
    if (wait <= 0) { if (UX._warnedFor !== expTs) { UX._warnedFor = expTs; warn(); } return; }
    // setTimeout verträgt höchstens ~24,8 Tage
    UX.sessionTimer = setTimeout(() => { UX._warnedFor = expTs; warn(); }, Math.min(wait * 1000, 2_000_000_000));
  },

  // -------------------------------------------------------------------------
  // Punkt 54: Knopf während eines längeren Vorgangs sperren und „Bitte warten“ zeigen.
  // -------------------------------------------------------------------------
  async busy(btn, promise) {
    if (!btn || btn.getAttribute("aria-busy") === "true") return promise;
    btn.setAttribute("aria-busy", "true");
    btn.disabled = true;
    const late = setTimeout(() => btn.classList.add("is-busy"), 250);
    btn.dataset.busyTitle = btn.title || "";
    btn.title = t("ux.busy");
    try { return await promise; }
    finally {
      clearTimeout(late);
      btn.classList.remove("is-busy");
      btn.removeAttribute("aria-busy");
      btn.disabled = false;
      btn.title = btn.dataset.busyTitle;
      delete btn.dataset.busyTitle;
    }
  },

  // -------------------------------------------------------------------------
  // Start: Ereignisse der eigenen Bedienelemente (nach dem Laden von app.js).
  // -------------------------------------------------------------------------
  init() {
    const bn = document.getElementById("btn-notes");
    if (bn) {
      bn.onclick = (e) => { e.stopPropagation(); UX.notesToggle(); };
      document.getElementById("btn-notes-clear").onclick = () => { UX.notes = []; UX.notesRender(); };
      document.addEventListener("click", (e) => {
        const pop = document.getElementById("notes-pop");
        if (!pop.classList.contains("hidden") && !e.target.closest(".notes-wrap")) UX.notesToggle(false);
      });
      document.getElementById("notes-pop").addEventListener("keydown", (e) => {
        if (e.key === "Escape") { e.stopPropagation(); UX.notesToggle(false); bn.focus(); }
      });
    }
    const sw = document.getElementById("umenu-notify");
    if (sw) {
      sw.checked = UX.notifyOn();
      sw.onchange = () => UX.notifySet(sw.checked);
    }
    UX.leaveGuard();
  },
};

document.addEventListener("DOMContentLoaded", () => UX.init());
