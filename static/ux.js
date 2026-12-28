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
  // Punkt 31: Sammelzustand der Gruppen im Gerätebaum, „Störungen zuerst“ und
  // „Nur Störungen“. Störung = nicht erreichbar oder offener, nicht quittierter
  // Alarm (devStatus/devAlarm aus app.js). Rang: 0 Ausfall, 1 kritisch, 2 Warnung, 3 gut.
  // -------------------------------------------------------------------------
  devRank(d) {
    if (devStatus(d) === "down") return 0;
    const lv = typeof devAlarm === "function" ? devAlarm(d) : "";
    return lv === "crit" ? 1 : lv === "warn" ? 2 : 3;
  },
  nodeRoll(node) {
    if (node._roll) return node._roll;
    const r = { n: 0, bad: 0, worst: 3 };
    for (const d of node.devices) {
      const k = UX.devRank(d);
      r.n += 1;
      if (k < 3) r.bad += 1;
      if (k < r.worst) r.worst = k;
    }
    for (const c of node.children.values()) {
      const x = UX.nodeRoll(c);
      r.n += x.n; r.bad += x.bad;
      if (x.worst < r.worst) r.worst = x.worst;
    }
    node._roll = r;
    return r;
  },
  nodeRank(node) { return UX.nodeRoll(node).worst; },
  rollBadge(node) {
    const r = UX.nodeRoll(node);
    if (!r.bad) return "";
    const cls = r.worst <= 1 ? "crit" : "warn";
    const label = t("ux.tree.roll", { bad: r.bad, n: r.n });
    return `<span class="dev-roll ${cls}" role="img" aria-label="${esc(label)}" title="${esc(label)}">${icon(r.worst === 0 ? "circle-x" : "triangle-alert", 12)}${r.bad}</span>`;
  },
  treeFirst() { return localStorage.getItem("avpilot_tree_first") !== "0"; },
  treeOnly() { return localStorage.getItem("avpilot_tree_only") === "1"; },
  // Zwei Umschalter je Baum (Fenster und Seitenleiste teilen sich die Einstellung)
  treeTools() {
    const draw = () => {
      for (const id of ["dev-tree-prob", "side-tree-prob"]) {
        const box = document.getElementById(id);
        if (!box) continue;
        box.textContent = "";
        const mk = (ic, key, on, set) => {
          const b = iconEl("button", "btn icon small tree-prob-btn" + (on ? " on" : ""), ic, 15);
          b.type = "button";
          b.title = t(key);
          b.setAttribute("aria-label", b.title);
          b.setAttribute("aria-pressed", String(on));
          b.dataset.roOk = "1";
          b.onclick = () => { set(!on); draw(); renderDevTree(); renderSideDevTree(); };
          box.appendChild(b);
        };
        mk("arrow-up", "ux.tree.first", UX.treeFirst(), (v) => localStorage.setItem("avpilot_tree_first", v ? "1" : "0"));
        mk("list-filter", "ux.tree.only", UX.treeOnly(), (v) => localStorage.setItem("avpilot_tree_only", v ? "1" : "0"));
      }
    };
    draw();
  },

  // -------------------------------------------------------------------------
  // Punkte 30 und 44: Übersicht über den Zustand aller Geräte – als Startseite
  // (wenn kein Reiter offen ist) und im Fenster „Geräte & Überwachung“, solange
  // kein Gerät gewählt ist. Punkt 56: zuletzt benutzte Verbindungen.
  // -------------------------------------------------------------------------
  alertSum: { crit: 0, warn: 0 },

  emptyActions(list) {
    const box = el("div", "empty-actions");
    for (const [ic, key, fn] of list) {
      const b = iconButton("btn small with-icon", ic, t(key), t(key), 14);
      b.onclick = fn;
      box.appendChild(b);
    }
    return box;
  },

  overview(pane, devs, opts = {}) {
    const home = opts.where === "home";
    const wrap = el("div", "ov");
    const c = { n: devs.length, up: 0, down: 0, unknown: 0 };
    for (const d of devs) c[devStatus(d)] = (c[devStatus(d)] || 0) + 1;
    const bad = devs.filter((d) => UX.devRank(d) < 3).sort((a, b) => UX.devRank(a) - UX.devRank(b) || a.name.localeCompare(b.name));
    const al = UX.alertSum;
    // Gesamtzustand in einem Satz, immer mit Symbol und Text
    const lv = c.down || al.crit ? "crit" : al.warn ? "warn" : c.n ? "ok" : "none";
    const head = el("div", "ov-state " + lv);
    head.setAttribute("role", "status");
    head.innerHTML = icon(lv === "crit" ? "circle-x" : lv === "warn" ? "triangle-alert" : lv === "ok" ? "circle-check" : "circle-help", 22) +
      `<span>${esc(t("ux.ov.state." + lv, { n: bad.length }))}</span>`;
    wrap.appendChild(head);
    if (c.n) {
      const kp = el("div", "ov-kpis");
      const k = (cls, n, label, fn) => {
        const b = el(fn ? "button" : "div", "ov-kpi " + cls);
        if (fn) { b.type = "button"; b.onclick = fn; b.dataset.roOk = "1"; }
        b.append(el("b", "", String(n)), el("span", "", label));
        kp.appendChild(b);
      };
      k("", c.n, t("inv.devices"));
      k("up", c.up, t("dev.status.up"));
      k(c.down ? "down" : "", c.down, t("dev.status.down"));
      k("", c.unknown, t("dev.status.unknown"));
      k(al.crit ? "down" : "", al.crit, t("ux.ov.crit"), () => openAlertList());
      k(al.warn ? "warn" : "", al.warn, t("ux.ov.warn"), () => openAlertList());
      wrap.appendChild(kp);
    }
    if (bad.length) {
      wrap.appendChild(el("div", "ov-title", t("ux.ov.problems", { n: bad.length })));
      const ul = el("div", "ov-list");
      for (const d of bad.slice(0, 50)) {
        const row = el("button", "ov-row");
        row.type = "button";
        row.dataset.roOk = "1";
        const dot = el("span", devDotCls(d));
        row.appendChild(dot);
        const mark = typeof devAlarmMark === "function" ? devAlarmMark(d, 14) : null;
        if (mark) row.appendChild(mark);
        const main = el("span", "ov-row-main");
        main.append(el("b", "", d.name), el("span", "muted", ` ${d.host}${d.group ? " · " + d.group : ""}`));
        row.appendChild(main);
        const what = [devStatus(d) === "down" ? t("dev.status.down") : "", typeof devAlarmText === "function" ? devAlarmText(d) : ""].filter(Boolean).join(" · ");
        row.appendChild(el("span", "ov-row-what", what));
        row.title = `${d.name} – ${devStatusText(d)}`;
        row.onclick = () => (home ? openDeviceView(d) : UX.selectInWindow(d));
        ul.appendChild(row);
      }
      wrap.appendChild(ul);
      if (bad.length > 50) wrap.appendChild(el("div", "muted small", t("ux.ov.more", { n: bad.length - 50 })));
    }
    // Wege von hier aus
    const acts = [];
    if (home) {
      if (c.n) {
        acts.push(["monitor", "ux.ov.open.status", () => window.open(u("/status"), "_blank", "noopener")]);
        acts.push(["bell-ring", "ux.ov.open.alerts", () => openAlertList()]);
        acts.push(["network-tree", "ux.ov.open.devices", () => openDevicesModal("devices")]);
      } else if (S.isAdmin) {
        acts.push(["radar", "ux.empty.discover", () => openDiscoveryModal()]);
        acts.push(["plus", "dev.new.title", async () => { await openDevicesModal("devices"); document.getElementById("btn-dev-new").click(); }]);
      }
      acts.push(["plus", "top.new_conn.title", () => openConnModal(null)]);
    } else if (!c.n && S.isAdmin) {
      acts.push(["radar", "ux.empty.discover", () => openDiscoveryModal()]);
      acts.push(["plus", "dev.new.title", () => document.getElementById("btn-dev-new").click()]);
    }
    if (acts.length) wrap.appendChild(UX.emptyActions(acts));
    if (!home && c.n) wrap.appendChild(el("p", "muted small ov-hint", t("dev.select")));
    if (home) {
      const rec = UX.recentList();
      if (rec.length) {
        wrap.appendChild(el("div", "ov-title", t("ux.ov.recent")));
        const box = el("div", "ov-recent");
        for (const cn of rec) {
          const proto = cn.protocol || "ssh";
          const b = iconButton("btn small with-icon", proto === "rdp" ? "monitor" : proto === "vnc" ? "screen-share" : "square-terminal", `${cn.username ? cn.username + "@" : ""}${cn.host}:${cn.port}`, cn.name, 14);
          b.onclick = () => openConnFor(cn);
          box.appendChild(b);
        }
        wrap.appendChild(box);
      }
    }
    pane.appendChild(wrap);
  },

  selectInWindow(d) {
    DEV.sel = d.id;
    DEV.view = "device";
    DEV.tab = "monitor";
    DEV.clear = new Set();
    renderDevTree();
    renderDevDetail();
  },

  renderHome() {
    const w = document.getElementById("welcome");
    if (!w || typeof S === "undefined" || !S.stateLoaded) return;
    let box = document.getElementById("home-ov");
    if (!box) {
      box = el("div", "home-ov");
      box.id = "home-ov";
      w.appendChild(box);
    }
    box.textContent = "";
    const devs = (typeof SIDE !== "undefined" && SIDE.loaded && SIDE.devs) || [];
    w.classList.toggle("has-ov", true);
    UX.overview(box, devs, { where: "home" });
  },

  RECENT_MAX: 6,
  recentAdd(id) {
    try {
      const l = JSON.parse(localStorage.getItem("avpilot_recent") || "[]").filter((x) => x !== id);
      l.unshift(id);
      localStorage.setItem("avpilot_recent", JSON.stringify(l.slice(0, UX.RECENT_MAX)));
    } catch (_) { /* privat/voll */ }
    UX.renderHome();
  },
  recentList() {
    try {
      return JSON.parse(localStorage.getItem("avpilot_recent") || "[]").map((id) => connById(id)).filter(Boolean);
    } catch (_) { return []; }
  },

  // -------------------------------------------------------------------------
  // Punkt 36: Alarmliste – Filter, Vermerk beim Quittieren, alle sichtbaren quittieren.
  // -------------------------------------------------------------------------
  _ackNote: "",
  ackNote() { return UX._ackNote.trim().slice(0, 200) || undefined; },

  alertTools(list, alerts, ro, reload, makeTable) {
    const bar = el("div", "alert-tools");
    const q = el("input");
    q.type = "search";
    q.placeholder = t("ux.alert.filter");
    q.setAttribute("aria-label", q.placeholder);
    const sev = el("select");
    sev.setAttribute("aria-label", t("ux.alert.sev"));
    for (const [v, key] of [["", "ux.alert.sev.all"], ["2", "ux.alert.sev.crit"], ["1", "ux.alert.sev.warn"]]) {
      const o = el("option", "", t(key));
      o.value = v;
      sev.appendChild(o);
    }
    bar.append(q, sev);
    const holder = el("div");
    const visible = () => {
      const s = q.value.trim().toLowerCase();
      return alerts.filter((a) => (!sev.value || String(a.severity) === sev.value) &&
        (!s || [a.device_name, a.label, metricName(a.metric), a.acked_by, a.ack_note].filter(Boolean).join(" ").toLowerCase().includes(s)));
    };
    let bAll = null;
    const draw = () => {
      const rows = visible();
      holder.textContent = "";
      if (rows.length) holder.appendChild(makeTable(rows));
      else holder.appendChild(el("div", "muted dev-placeholder", t("ux.alert.nomatch")));
      if (bAll) {
        const n = rows.filter((a) => !a.acked_at && !a.ended).length;
        bAll.disabled = !n;
        bAll.lastChild.textContent = t("ux.alert.ackall", { n });
      }
    };
    if (!ro) {
      const note = el("input");
      note.type = "text";
      note.maxLength = 200;
      note.className = "alert-note-in";
      note.placeholder = t("ux.alert.note");
      note.title = t("ux.alert.note.title");
      note.setAttribute("aria-label", note.title);
      note.value = UX._ackNote;
      note.oninput = () => { UX._ackNote = note.value; };
      bAll = iconButton("btn small with-icon", "check-check", t("ux.alert.ackall.title"), t("ux.alert.ackall", { n: 0 }), 14);
      bAll.onclick = async () => {
        const rows = visible().filter((a) => !a.acked_at && !a.ended);
        if (!rows.length) return;
        if (!(await uiConfirm(t("ux.alert.ackall.confirm", { n: rows.length }), { okText: t("alert.ack") }))) return;
        await UX.busy(bAll, (async () => {
          const res = await Promise.allSettled(rows.map((a) => api(`/api/alerts/${a.id}/ack`, { method: "POST", json: { note: UX.ackNote() } })));
          const failed = res.filter((r) => r.status === "rejected").length;
          toast(failed ? t("ux.alert.ackall.partial", { ok: rows.length - failed, n: rows.length }) : t("ux.alert.ackall.done", { n: rows.length }), failed ? "error" : "ok");
          UX._ackNote = "";
          reload();
          pollAlertSummary();
          devLiveRefresh();
          loadSideDevices(false);
        })());
      };
      bar.append(note, bAll);
    }
    q.oninput = draw;
    sev.onchange = draw;
    list.append(bar, holder);
    draw();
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
    UX.treeTools();
    const bs = document.getElementById("btn-status");
    if (bs) bs.onclick = () => window.open(u("/status"), "_blank", "noopener");
    // Startseite aktuell halten, solange sie zu sehen ist
    setInterval(() => {
      const w = document.getElementById("welcome");
      if (!w || w.style.display === "none" || document.hidden) return;
      if (typeof S === "undefined" || !S.stateLoaded || S.awaitingLogin || S.mustChangePassword) return;
      loadSideDevices(false);
    }, 30000);
  },
};

document.addEventListener("DOMContentLoaded", () => UX.init());
