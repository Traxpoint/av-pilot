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
        if (id === "dev-tree-prob" && typeof S !== "undefined" && S.isAdmin) {
          mk("list-checks", "ux.bulk.mode", UX.selMode, (v) => { UX.selMode = v; if (!v) UX.sel.clear(); });
        }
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
    const so = home && S.isAdmin ? UX.setupOpen() : null;
    if (so) {
      const box = el("div", "ov-setup" + (so.must ? " must" : ""));
      box.innerHTML = icon("list-checks", 18) + `<span>${esc(t(so.must ? "ux.setup.home.must" : "ux.setup.home", { n: so.n, m: so.must }))}</span>`;
      const b = el("button", "btn small", t("ux.setup.home.btn"));
      b.type = "button";
      b.onclick = () => openSetupWizard();
      box.appendChild(b);
      wrap.appendChild(box);
    }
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

  async selectInWindow(d) {
    const win = document.getElementById("win-devices");
    if (!win || win.classList.contains("hidden") || document.getElementById("dev-tab-devices").getAttribute("aria-selected") !== "true") await openDevicesModal("devices");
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
  // --- Kopfleiste: sichtbare Beschriftung und Menü „Mehr“ (Punkt 40) ---
  TB: { "btn-keys": "keys", "btn-devices": "devices", "btn-status": "status", "btn-multiexec": "macros", "btn-firmware": "firmware",
    "btn-archive": "archive", "btn-logs": "logs", "btn-security": "security", "btn-help": "help", "btn-appcfg": "settings", "btn-search": "search" },
  topbar() {
    for (const [id, key] of Object.entries(UX.TB)) {
      const b = document.getElementById(id);
      if (!b || b.querySelector(".tb-label")) continue;
      const sp = document.createElement("span");
      sp.className = "tb-label";
      sp.dataset.i18n = "ux.tb." + key;
      sp.textContent = t("ux.tb." + key);
      b.appendChild(sp);
      b.classList.add("has-label");
      if (!b.getAttribute("aria-label") && b.title) b.setAttribute("aria-label", b.title);
    }
    const more = document.getElementById("btn-tb-more");
    const pop = document.getElementById("tb-more-pop");
    if (!more || !pop) return;
    const close = () => { pop.classList.add("hidden"); more.setAttribute("aria-expanded", "false"); };
    more.onclick = (e) => {
      e.stopPropagation();
      if (!pop.classList.contains("hidden")) { close(); return; }
      pop.innerHTML = "";
      for (const id of Object.keys(UX.TB)) {
        const b = document.getElementById(id);
        if (!b || b.classList.contains("hidden")) continue;
        const it = document.createElement("button");
        it.type = "button";
        it.className = "tb-more-item";
        it.setAttribute("role", "menuitem");
        it.innerHTML = icon(b.dataset.icon, 18) + `<span>${esc(t("ux.tb." + UX.TB[id]))}</span>`;
        it.onclick = () => { close(); b.click(); };
        pop.appendChild(it);
      }
      pop.classList.remove("hidden");
      more.setAttribute("aria-expanded", "true");
      const f = pop.querySelector("button");
      if (f) f.focus();
    };
    document.addEventListener("click", (e) => { if (!e.target.closest(".tb-more-wrap")) close(); });
    pop.addEventListener("keydown", (e) => {
      const items = [...pop.querySelectorAll("button")];
      const i = items.indexOf(document.activeElement);
      if (e.key === "Escape") { e.stopPropagation(); close(); more.focus(); }
      else if (e.key === "ArrowDown") { e.preventDefault(); items[(i + 1) % items.length].focus(); }
      else if (e.key === "ArrowUp") { e.preventDefault(); items[(i - 1 + items.length) % items.length].focus(); }
    });
  },

  // --- Suche über alles (Punkt 42): Strg+K ---
  searchItems() {
    const out = [];
    const add = (kind, iconName, label, sub, run) => out.push({ kind, iconName, label, sub: sub || "", run, hay: (label + " " + (sub || "")).toLowerCase() });
    for (const c of (S.connections || [])) {
      add("conn", c.protocol === "rdp" || c.protocol === "vnc" ? "monitor" : "terminal", c.name, `${c.username ? c.username + "@" : ""}${c.host}:${c.port}`, () => openConnFor(c));
    }
    const devs = (typeof DEV !== "undefined" && DEV.list && DEV.list.length ? DEV.list : (typeof SIDE !== "undefined" && SIDE.devs) || []);
    for (const d of devs) add("dev", "network-tree", d.name, [d.host, d.group].filter(Boolean).join(" · "), () => UX.selectInWindow(d));
    for (const [id, key] of Object.entries(UX.TB)) {
      const b = document.getElementById(id);
      if (!b || b.classList.contains("hidden") || id === "btn-search") continue;
      add("act", b.dataset.icon, t("ux.tb." + key), b.title, () => b.click());
    }
    add("act", "plus", t("top.new_conn.title"), "", () => document.getElementById("btn-new-conn").click());
    if (typeof openAlertList === "function" && !document.getElementById("btn-devices").classList.contains("hidden")) add("act", "bell-ring", t("ux.ov.open.alerts"), "", () => openAlertList());
    if (typeof HELP_GUIDES !== "undefined") {
      for (const g of HELP_GUIDES) {
        if (g.admin && !S.isAdmin) continue;
        add("help", "circle-help", t(`help.g.${g.id}.title`), t(`help.g.${g.id}.desc`), () => { toggleHelp(true); buildGuides(g.id); });
      }
    }
    return out;
  },
  search() {
    let bd = document.getElementById("ux-search");
    if (bd) { bd.remove(); return; }
    bd = document.createElement("div");
    bd.id = "ux-search";
    bd.className = "ux-search-backdrop";
    bd.innerHTML = `<div class="ux-search" role="dialog" aria-modal="true" aria-label="${esc(t("ux.search.title"))}">` +
      `<div class="ux-search-in">${icon("search", 18)}<input type="search" id="ux-search-q" autocomplete="off" spellcheck="false" role="combobox" aria-expanded="true" aria-controls="ux-search-list" placeholder="${esc(t("ux.search.ph"))}"></div>` +
      `<div class="ux-search-list" id="ux-search-list" role="listbox"></div>` +
      `<div class="ux-search-foot muted small">${esc(t("ux.search.foot"))}</div></div>`;
    document.body.appendChild(bd);
    const q = bd.querySelector("#ux-search-q");
    const list = bd.querySelector("#ux-search-list");
    const items = UX.searchItems();
    const back = document.activeElement;
    let shown = [], sel = 0;
    const close = () => { bd.remove(); };
    const draw = () => {
      const words = q.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      shown = items.filter((it) => words.every((w) => it.hay.includes(w)));
      if (!words.length) {
        const rec = UX.recentList().map((c) => items.find((it) => it.kind === "conn" && it.label === c.name)).filter(Boolean);
        shown = [...rec, ...items.filter((it) => it.kind === "act")];
      }
      shown = shown.slice(0, 40);
      if (sel >= shown.length) sel = Math.max(0, shown.length - 1);
      list.innerHTML = "";
      if (!shown.length) { const e = document.createElement("div"); e.className = "ux-search-empty muted"; e.textContent = t("ux.search.none"); list.appendChild(e); return; }
      let last = "";
      shown.forEach((it, i) => {
        if (it.kind !== last) {
          last = it.kind;
          const h = document.createElement("div");
          h.className = "ux-search-kind";
          h.textContent = t("ux.search.kind." + it.kind);
          list.appendChild(h);
        }
        const b = document.createElement("button");
        b.type = "button";
        b.className = "ux-search-item" + (i === sel ? " sel" : "");
        b.setAttribute("role", "option");
        b.setAttribute("aria-selected", i === sel ? "true" : "false");
        b.innerHTML = icon(it.iconName, 16) + `<span class="ux-search-l">${esc(it.label)}</span><span class="ux-search-s">${esc(it.sub)}</span>`;
        b.onclick = () => run(i);
        list.appendChild(b);
      });
      const cur = list.querySelector(".sel");
      if (cur) cur.scrollIntoView({ block: "nearest" });
    };
    const run = (i) => {
      const it = shown[i];
      if (!it) return;
      close();
      try { const r = it.run(); if (r && r.catch) r.catch((e) => toast(e.message, "error")); } catch (e) { toast(e.message, "error"); }
    };
    q.oninput = () => { sel = 0; draw(); };
    bd.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); if (back && back.focus) back.focus(); }
      else if (e.key === "ArrowDown") { e.preventDefault(); sel = Math.min(shown.length - 1, sel + 1); draw(); }
      else if (e.key === "ArrowUp") { e.preventDefault(); sel = Math.max(0, sel - 1); draw(); }
      else if (e.key === "Enter") { e.preventDefault(); run(sel); }
      else if (e.key === "Tab") { e.preventDefault(); }
    });
    bd.addEventListener("mousedown", (e) => { if (e.target === bd) close(); });
    draw();
    q.focus();
  },
  searchAllowed() {
    return typeof S !== "undefined" && S.stateLoaded && !S.awaitingLogin && !S.mustChangePassword &&
      document.getElementById("modal-login").classList.contains("hidden") && !(typeof uiDialogOpen === "function" && uiDialogOpen());
  },

  // --- Einrichtungsassistent (Punkt 45): nur beim ersten Mal von selbst, Dringlichkeit je Schritt ---
  SETUP_PRIO: { welcome: "rec", admins: "req", backup: "req", devices: "req", mail: "rec", monitoring: "rec", network: "rec", traps: "opt", extras: "opt", ports: "rec" },
  setupData: null,
  // true: Assistent jetzt von selbst zeigen (nur beim ersten Mal je Konto; seit 2.0.1
  // am Server gespeichert, damit ein neuer Browser ihn nicht erneut öffnet)
  setupAuto(d) {
    UX.setupData = d;
    UX.renderHome();
    const me = S.username || "";
    const seenBy = (d && d.progress && Array.isArray(d.progress.seen_by)) ? d.progress.seen_by : null;
    let seen = !!(seenBy && seenBy.includes(me));
    // Übernahme aus älteren Versionen: „gesehen“ stand nur im Browser
    try { if (localStorage.getItem("avpilot_setup_seen_" + me) === "1") seen = true; } catch (_) { /* privat */ }
    if (seenBy && !seenBy.includes(me)) {
      api("/api/setup", { method: "PUT", json: { seen: true } }).catch(() => {});
    }
    if (!seenBy) {
      // Server ohne seen_by (älter): wie bisher im Browser merken
      try { localStorage.setItem("avpilot_setup_seen_" + me, "1"); } catch (_) { /* privat */ }
    }
    return !seen;
  },
  setupOpen() {
    const d = UX.setupData;
    if (!d || !d.steps || (d.progress && (d.progress.dismissed || d.progress.finished_at))) return null;
    const open = d.steps.filter((s) => s.status === "open" || s.status === "partial");
    const must = open.filter((s) => UX.SETUP_PRIO[s.id] === "req");
    return open.length ? { n: open.length, must: must.length } : null;
  },
  setupDecorate() {
    const pill = (id) => {
      const pr = UX.SETUP_PRIO[id];
      if (!pr) return null;
      const sp = document.createElement("span");
      sp.className = "setup-prio prio-" + pr;
      sp.textContent = t("ux.setup.prio." + pr);
      sp.title = t("ux.setup.prio." + pr + ".title");
      return sp;
    };
    document.querySelectorAll("#setup-nav .setup-nav-item[data-step]").forEach((b) => {
      const pr = UX.SETUP_PRIO[b.dataset.step];
      if (pr) b.classList.add("prio-" + pr);
    });
    const steps = setupSteps();
    const s = steps[SETUP.idx];
    const head = document.querySelector("#setup-body .setup-head");
    if (s && head) {
      const p = pill(s.id);
      if (p) { head.classList.add("prio-" + UX.SETUP_PRIO[s.id]); head.insertBefore(p, head.children[1] || null); }
    }
    document.querySelectorAll("#setup-body .setup-summary li").forEach((li, i) => {
      const x = steps[i];
      const p = x && pill(x.id);
      if (p) { li.classList.add("prio-" + UX.SETUP_PRIO[x.id]); li.appendChild(p); }
    });
  },

  // --- Hilfe passend zur Stelle (Punkt 52) ---
  HELP_MODAL: { "modal-conn": "conn", "modal-group": "conn", "modal-archive": "backup", "modal-security": "users", "modal-user": "users", "modal-resetpw": "users",
    "modal-firmware": "fwinst", "modal-multiexec": "macros", "modal-macro": "macros", "modal-devapi": "devapi", "modal-setup": "setup", "modal-logs": "logs",
    "modal-pwchange": "pw", "modal-appcfg": "setup" },
  HELP_VIEW: { alerts: "alerts", thresholds: "alerts", traps: "traps", db: "db", inventory: "inventory", statusboard: "status", customstd: "cstd", new: "device", device: "monitor", settings: "monitor" },
  helpContext() {
    const open = [...document.querySelectorAll(".modal-backdrop")].filter((m) => !m.classList.contains("hidden") && m.id !== "modal-help" && !m.classList.contains("ui-dlg"));
    const top = open[open.length - 1];
    let id = null;
    if (top) {
      id = UX.HELP_MODAL[top.id] || null;
      if (top.id === "modal-keys") {
        const tab = top.querySelector(".help-tab.active, .tab.active");
        const n = tab ? (tab.dataset.keysTab || tab.dataset.tab || "") : "";
        id = n === "ca" ? "ca" : n === "sshca" ? "sshca" : "conn";
      }
    } else {
      const win = document.getElementById("win-devices");
      if (win && !win.classList.contains("hidden") && typeof DEV !== "undefined") {
        const disc = document.getElementById("dev-tab-disc");
        id = disc && disc.classList.contains("active") ? "disc" : (UX.HELP_VIEW[DEV.view] || "device");
        // ohne gewähltes Gerät steht rechts die Übersicht, mit Mehrfachauswahl die Sammelleiste → Anleitung „ux“
        if ((DEV.view === "device" && !DEV.selected) || UX.selMode) id = "ux";
      } else if (typeof S !== "undefined" && S.tabs && S.activeTab) {
        const tb = S.tabs.find((x) => x.id === S.activeTab);
        if (tb && tb.type === "dev") id = "devview";
      }
    }
    if (!id || typeof HELP_GUIDES === "undefined") return null;
    const g = HELP_GUIDES.find((x) => x.id === id);
    return g && (!g.admin || S.isAdmin) ? id : null;
  },
  help() {
    const m = document.getElementById("modal-help");
    if (!m.classList.contains("hidden")) { toggleHelp(false); return; }
    const ctx = UX.helpContext();
    toggleHelp(true);
    if (ctx) buildGuides(ctx);
  },
  helpButtons() {
    for (const id of [...Object.keys(UX.HELP_MODAL), "modal-keys"]) {
      if (id === "modal-pwchange") continue;
      const box = document.querySelector("#" + id + " > .modal");
      if (!box || box.querySelector(".modal-help-btn")) continue;
      const b = document.createElement("button");
      b.type = "button";
      b.className = "btn icon modal-help-btn";
      b.dataset.i18nTitle = "ux.help.here";
      b.title = t("ux.help.here");
      b.setAttribute("aria-label", b.title);
      b.dataset.roOk = "1";
      b.innerHTML = icon("circle-help", 18);
      b.onclick = () => UX.help();
      box.appendChild(b);
    }
    const bar = document.getElementById("win-devices-bar");
    if (bar && !bar.querySelector(".win-help-btn")) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "win-btn win-help-btn";
      b.dataset.i18nTitle = "ux.help.here";
      b.title = t("ux.help.here");
      b.setAttribute("aria-label", b.title);
      b.innerHTML = icon("circle-help", 16);
      b.onmousedown = (e) => e.stopPropagation();
      b.onclick = (e) => { e.stopPropagation(); UX.help(); };
      const min = document.getElementById("win-dev-min");
      bar.insertBefore(b, min);
    }
  },

  // --- Einstellungen (Punkt 46): von der Datenbank-Ansicht direkt zur passenden Einstellung ---
  cfgLink(key, filter) {
    const b = iconButton("btn small with-icon", "settings", t("ux.cfg.jump.title"), t(key), 14);
    b.classList.add("ux-cfg-link");
    b.onclick = async () => {
      try {
        await openAppcfgModal("params");
        const f = document.getElementById("acfg-filter");
        if (f) { f.value = filter; f.dispatchEvent(new Event("input", { bubbles: true })); }
      } catch (e) { toast(e.message, "error"); }
    };
    return b;
  },

  // --- Schwellwerte (Punkt 47): Abschnitte als Reiter, ein Speicherknopf je Reiter ---
  thrTab: 0,
  thrTabs(body) {
    const secs = [...body.querySelectorAll(":scope > .thr-section")];
    if (secs.length < 2) return;
    const panes = secs.map((sec) => ({ nodes: [sec], title: (sec.querySelector(".dev-hist-title") || {}).textContent || "", own: false }));
    // Weitere Alarmkanäle speichern getrennt: eigener Reiter, damit nie zwei Speicherknöpfe zu sehen sind
    const nb = body.querySelector(".notify-box");
    if (nb) {
      const holder = document.createElement("div");
      holder.className = "thr-section";
      holder.appendChild(nb);
      body.insertBefore(holder, secs[2] || null);
      panes.splice(2, 0, { nodes: [holder], title: t("notify.title"), own: true });
    }
    const save = body.querySelector(":scope > .thr-save");
    const bar = document.createElement("div");
    bar.className = "help-tabs ux-tabs";
    bar.setAttribute("role", "tablist");
    const show = (i) => {
      UX.thrTab = i;
      panes.forEach((pn, j) => pn.nodes.forEach((n) => n.classList.toggle("hidden", j !== i)));
      [...bar.children].forEach((b, j) => { b.classList.toggle("active", j === i); b.setAttribute("aria-selected", j === i ? "true" : "false"); b.tabIndex = j === i ? 0 : -1; });
      if (save) save.classList.toggle("hidden", !!panes[i].own);
    };
    panes.forEach((pn, i) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "help-tab";
      b.setAttribute("role", "tab");
      b.textContent = pn.title;
      b.dataset.roOk = "1";
      b.onclick = () => show(i);
      b.onkeydown = (e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        e.preventDefault();
        const n = (i + (e.key === "ArrowRight" ? 1 : panes.length - 1)) % panes.length;
        show(n);
        bar.children[n].focus();
      };
      bar.appendChild(b);
    });
    body.insertBefore(bar, body.firstChild);
    if (save) save.classList.add("ux-sticky-save");
    show(Math.min(UX.thrTab, panes.length - 1));
  },

  // --- Gerät anlegen und bearbeiten (Punkt 48) ---
  devFormEnhance(f, d, tab) {
    if (tab !== "general") return;
    for (const id of ["dv-name", "dv-host"]) {
      const i = f.querySelector("#" + id);
      if (!i) continue;
      i.required = true;
      i.setAttribute("aria-required", "true");
      const lab = i.closest("label");
      const sp = lab && lab.querySelector("span");
      if (sp && !sp.querySelector(".req")) { const st = document.createElement("span"); st.className = "req"; st.textContent = " *"; st.title = t("ux.dev.required"); sp.appendChild(st); }
    }
    // Gruppe: vorhandene Gruppen zur Auswahl, neue Namen bleiben möglich
    const g = f.querySelector("#dv-group");
    if (g) {
      const dl = document.createElement("datalist");
      dl.id = "dv-group-list";
      const names = [...new Set((DEV.list || []).map((x) => x.group).filter(Boolean))].sort((a, b) => a.localeCompare(b));
      for (const n of names) { const o = document.createElement("option"); o.value = n; dl.appendChild(o); }
      g.setAttribute("list", dl.id);
      g.autocomplete = "off";
      f.appendChild(dl);
    }
    // AV-Standards: eingeklappt, mit Anzahl; die Erkennung füllt sie meist von selbst
    const box = f.querySelector(".dev-std-pick");
    if (box) {
      const det = document.createElement("details");
      det.className = "key-details full ux-std-details";
      const sum = document.createElement("summary");
      const count = () => { sum.textContent = t("ux.dev.standards", { n: box.querySelectorAll("input:checked").length, m: box.querySelectorAll("input").length }); };
      box.addEventListener("change", count);
      count();
      box.parentNode.insertBefore(det, box);
      det.append(sum, box);
      const title = box.querySelector(":scope > span");
      if (title && !title.classList.contains("form-hint")) title.remove();
    }
    if (!d.id) {
      const p = document.createElement("p");
      p.className = "form-hint ux-dev-next";
      p.textContent = t("ux.dev.next");
      f.insertBefore(p, f.firstChild);
    }
  },
  devNewValid() {
    for (const id of ["dv-name", "dv-host"]) {
      const i = document.getElementById(id);
      if (i && !i.value.trim()) {
        toast(t("ux.dev.missing", { f: (i.closest("label").querySelector("span").textContent || "").replace(" *", "") }), "error");
        i.focus();
        return false;
      }
    }
    return true;
  },

  // --- Mehrere Geräte auf einmal (Punkt 49) ---
  selMode: false,
  sel: new Set(),
  rowSelect(row, d) {
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.className = "dev-row-cb";
    cb.checked = UX.sel.has(d.id);
    cb.tabIndex = -1;
    cb.setAttribute("aria-label", d.name);
    row.insertBefore(cb, row.firstChild);
    row.setAttribute("aria-selected", String(cb.checked));
    const tog = (e) => {
      if (e) e.preventDefault();
      if (UX.sel.has(d.id)) UX.sel.delete(d.id); else UX.sel.add(d.id);
      cb.checked = UX.sel.has(d.id);
      row.setAttribute("aria-selected", String(cb.checked));
      UX.bulkBar();
    };
    row.onclick = tog;
    cb.onclick = (e) => { e.stopPropagation(); tog(); cb.checked = UX.sel.has(d.id); };
    row.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") tog(e); };
  },
  bulkBar() {
    const tree = document.getElementById("dev-tree");
    if (!tree) return;
    if (UX.ttAdmin !== S.isAdmin) { UX.ttAdmin = S.isAdmin; UX.treeTools(); }
    let bar = document.getElementById("dev-bulk");
    if (!UX.selMode) { if (bar) bar.remove(); return; }
    if (!bar) {
      bar = document.createElement("div");
      bar.id = "dev-bulk";
      bar.className = "dev-bulk";
      bar.setAttribute("role", "toolbar");
      tree.parentNode.insertBefore(bar, tree);
    }
    // nur noch vorhandene Geräte zählen
    const ids = new Set(DEV.list.map((d) => d.id));
    for (const id of [...UX.sel]) if (!ids.has(id)) UX.sel.delete(id);
    const n = UX.sel.size;
    bar.textContent = "";
    const info = document.createElement("span");
    info.className = "dev-bulk-n";
    info.setAttribute("aria-live", "polite");
    info.textContent = t("ux.bulk.n", { n });
    bar.appendChild(info);
    const mk = (ic, key, fn, cls, always) => {
      const b = iconButton("btn small with-icon" + (cls ? " " + cls : ""), ic, t(key), t(key), 14);
      b.disabled = !always && !n;
      b.onclick = fn;
      bar.appendChild(b);
    };
    const picked = () => DEV.list.filter((d) => UX.sel.has(d.id));
    const each = async (list, fn, doneKey) => {
      let ok = 0, err = "";
      for (const d of list) { try { await fn(d); ok++; } catch (e) { err = e.message; } }
      toast(ok === list.length ? t(doneKey, { n: ok }) : t("ux.bulk.partial", { ok, n: list.length, e: err }), ok === list.length ? "ok" : "error");
      await loadDevices(false);
      UX.bulkBar();
    };
    const put = (d, body) => api(`/api/devices/${encodeURIComponent(d.id)}`, { method: "PUT", json: body });
    mk("list-checks", "ux.bulk.all", () => {
      const q = document.getElementById("dev-filter").value.trim().toLowerCase();
      const vis = DEV.list.filter((d) => devMatches(d, q) && (!UX.treeOnly() || UX.devRank(d) < 3));
      const all = vis.every((d) => UX.sel.has(d.id));
      for (const d of vis) { if (all) UX.sel.delete(d.id); else UX.sel.add(d.id); }
      renderDevTree();
    }, "", true);
    mk("folder", "ux.bulk.group", async () => {
      const list = picked();
      const g = await uiPrompt(t("ux.bulk.group.ask", { n: list.length }), list[0].group || "", { title: t("ux.bulk.group") });
      if (g === null || g === undefined) return;
      await each(list, (d) => put(d, { group: String(g).trim() }), "ux.bulk.group.done");
    });
    mk("bell-off", "ux.bulk.mute", async () => {
      const list = picked();
      const until = Math.floor(Date.now() / 1000) + 3600;
      await each(list, (d) => put(d, { monitor: Object.assign({}, d.monitor || {}, { mute_until: until }) }), "ux.bulk.mute.done");
    });
    mk("bell", "ux.bulk.unmute", async () => {
      await each(picked(), (d) => put(d, { monitor: Object.assign({}, d.monitor || {}, { mute_until: null }) }), "ux.bulk.unmute.done");
    });
    mk("trash-2", "ux.bulk.delete", async () => {
      const list = picked();
      if (!(await uiConfirm(t("ux.bulk.delete.confirm", { n: list.length, names: list.slice(0, 5).map((d) => d.name).join(", ") + (list.length > 5 ? " …" : "") }), { danger: true }))) return;
      UX.sel.clear();
      UX.deferDelete(t("ux.bulk.delete.what", { n: list.length }), list.map((d) => "dev:" + d.id),
        () => Promise.all(list.map((d) => api(`/api/devices/${encodeURIComponent(d.id)}`, { method: "DELETE", keepalive: true }))),
        () => { if (list.some((d) => d.id === DEV.sel)) DEV.sel = null; return loadDevices(false); });
    }, "danger");
    mk("x", "ux.bulk.end", () => { UX.selMode = false; UX.sel.clear(); UX.treeTools(); renderDevTree(); }, "", true);
  },

  // --- Löschen mit Bedenkzeit (Punkt 57): erst nach einigen Sekunden wirklich löschen ---
  gone: new Set(),
  pending: [],
  UNDO_SECS: 8,
  // mark: Zeile, die nicht über UX.gone ausgeblendet wird (Benutzer, Gruppen, Schlüssel):
  // sie bleibt sichtbar, aber durchgestrichen, bis gelöscht oder „Rückgängig“ gewählt ist.
  // Offene Löschungen sofort ausführen und abwarten (vor dem Abmelden, solange die Sitzung gilt).
  async flushDeletes() {
    await Promise.all([...UX.pending].map((it) => it.exec()));
  },
  // Löschen mit Bedenkzeit, nur für Verbindungen, Ordner und Geräte. Benutzer, Benutzergruppen und
  // Schlüssel werden bewusst sofort gelöscht (ein Konto darf nicht nur gelöscht aussehen). `run`
  // muss seine Anfragen mit keepalive senden, damit sie beim Verlassen der Seite (pagehide) noch
  // ankommen. Schlägt das Löschen fehl, erscheint der Eintrag wieder und der Fehler bleibt stehen.
  deferDelete(what, keys, run, refresh, mark) {
    if (mark) mark.classList.add("ux-going");
    let box = document.getElementById("ux-undo");
    if (!box) { box = document.createElement("div"); box.id = "ux-undo"; box.className = "ux-undo"; box.setAttribute("role", "status"); box.setAttribute("aria-live", "polite"); document.body.appendChild(box); }
    const redraw = () => { try { if (typeof renderTree === "function") renderTree(); renderDevTree(); renderSideDevTree(); UX.renderHome(); } catch (_) { /* Ansicht nicht offen */ } };
    for (const k of keys) UX.gone.add(k);
    const it = { left: UX.UNDO_SECS, done: false };
    const row = document.createElement("div");
    row.className = "ux-undo-item";
    const txt = document.createElement("span");
    const b = iconButton("btn small with-icon", "undo-2", t("ux.undo.title"), t("ux.undo"), 14);
    row.append(txt, b);
    box.appendChild(row);
    const label = () => { txt.textContent = t("ux.undo.msg", { what, s: it.left }); };
    const finish = () => { if (mark) mark.classList.remove("ux-going"); clearInterval(it.timer); row.remove(); UX.pending = UX.pending.filter((x) => x !== it); for (const k of keys) UX.gone.delete(k); };
    it.exec = async () => {
      if (it.done) return;
      it.done = true;
      clearInterval(it.timer);
      row.remove();
      UX.pending = UX.pending.filter((x) => x !== it);
      try { await run(); UX.noteAdd(t("ux.undo.deleted", { what }), "ok"); }
      catch (e) { toast(typeof authErrorText === "function" ? authErrorText(e.message) : e.message, "error"); if (mark) mark.classList.remove("ux-going"); }
      for (const k of keys) UX.gone.delete(k);
      try { if (refresh) await refresh(); } catch (_) { /* Liste lädt beim nächsten Mal */ }
      redraw();
    };
    b.onclick = () => { if (it.done) return; it.done = true; finish(); redraw(); toast(t("ux.undo.kept", { what })); };
    it.timer = setInterval(() => { it.left--; if (it.left <= 0) it.exec(); else label(); }, 1000);
    UX.pending.push(it);
    label();
    redraw();
    b.focus();
  },

  // --- Tabellen sortieren und filtern (Punkt 50) ---
  SORT_SEL: "table.alert-table, table.trap-table, table.inv-table, table.db-table, table.outage-table",
  cellKey(td) {
    if (!td) return "";
    if (td.dataset.sort !== undefined) return Number(td.dataset.sort);
    const s = (td.firstChild && td.firstChild.nodeType === 3 ? td.firstChild.textContent : td.textContent).trim();
    const m = s.match(/^(\d{1,2})\.(\d{1,2})\.(\d{4}),?\s+(\d{1,2}):(\d{2})(?::(\d{2}))?/);
    if (m) return new Date(+m[3], +m[2] - 1, +m[1], +m[4], +m[5], +(m[6] || 0)).getTime();
    const full = td.textContent.trim();
    if (/^-?[\d.,\s]+(%|°C|ms|s|W|V|A|[kMGT]?i?B|[kMG]?bit\/s)?$/i.test(full) && /\d/.test(full)) {
      const n = parseFloat(full.replace(/\s/g, "").replace(/\.(?=\d{3}\b)/g, "").replace(",", "."));
      if (!isNaN(n)) return n;
    }
    return full.toLowerCase();
  },
  sortInit() {
    document.addEventListener("click", (e) => {
      const th = e.target.closest("thead th");
      if (!th) return;
      const table = th.closest("table");
      if (!table || !table.matches(UX.SORT_SEL) || e.target.closest("button, a, input, select")) return;
      const tb = table.tBodies[0];
      if (!tb) return;
      const idx = [...th.parentNode.children].indexOf(th);
      const dir = th.getAttribute("aria-sort") === "ascending" ? -1 : 1;
      th.parentNode.querySelectorAll("th").forEach((x) => x.removeAttribute("aria-sort"));
      th.setAttribute("aria-sort", dir === 1 ? "ascending" : "descending");
      const rows = [...tb.rows].map((r, i) => ({ r, i, k: UX.cellKey(r.cells[idx]) }));
      rows.sort((a, b) => {
        const x = a.k, y = b.k;
        const c = typeof x === "number" && typeof y === "number" ? x - y : String(x).localeCompare(String(y), undefined, { numeric: true });
        return (c * dir) || (a.i - b.i);
      });
      for (const x of rows) tb.appendChild(x.r);
    });
    document.addEventListener("keydown", (e) => {
      if ((e.key === "Enter" || e.key === " ") && e.target.matches && e.target.matches("thead th[tabindex]")) { e.preventDefault(); e.target.click(); }
    });
    // Spaltenköpfe sortierbarer Tabellen per Tastatur erreichbar machen
    new MutationObserver(() => {
      document.querySelectorAll(UX.SORT_SEL).forEach((tbl) => {
        if (tbl.dataset.uxSort) return;
        tbl.dataset.uxSort = "1";
        tbl.querySelectorAll("thead th").forEach((th) => { if (th.textContent.trim()) { th.tabIndex = 0; th.classList.add("ux-sortable"); th.title = t("ux.sort.title"); } });
      });
    }).observe(document.body, { childList: true, subtree: true });
  },
  // Filterzeile über einer Tabelle (Traps): blendet Zeilen aus, die den Text nicht enthalten
  tableFilter(table, phKey) {
    const wrap = document.createElement("div");
    wrap.className = "alert-tools";
    const q = document.createElement("input");
    q.type = "search";
    q.placeholder = t(phKey);
    q.setAttribute("aria-label", t(phKey));
    const info = document.createElement("span");
    info.className = "muted small";
    info.setAttribute("aria-live", "polite");
    const run = () => {
      const words = q.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      let n = 0;
      for (const r of table.tBodies[0].rows) {
        const txt = r.textContent.toLowerCase();
        const ok = words.every((w) => txt.includes(w));
        r.classList.toggle("hidden", !ok);
        if (ok) n++;
      }
      info.textContent = words.length ? t("ux.filter.count", { n, m: table.tBodies[0].rows.length }) : "";
    };
    q.oninput = run;
    wrap.append(q, info);
    return wrap;
  },

  // --- Traps lesbar (Punkt 53): bekannte OIDs und Werte in Klartext ---
  OIDS: { "1.3.6.1.2.1.1.1": "sysDescr", "1.3.6.1.2.1.1.3": "sysUpTime", "1.3.6.1.2.1.1.4": "sysContact", "1.3.6.1.2.1.1.5": "sysName", "1.3.6.1.2.1.1.6": "sysLocation",
    "1.3.6.1.6.3.1.1.4.1": "snmpTrapOID", "1.3.6.1.6.3.1.1.4.3": "snmpTrapEnterprise", "1.3.6.1.6.3.18.1.3": "snmpTrapAddress", "1.3.6.1.6.3.18.1.4": "snmpTrapCommunity",
    "1.3.6.1.2.1.2.2.1.1": "ifIndex", "1.3.6.1.2.1.2.2.1.2": "ifDescr", "1.3.6.1.2.1.2.2.1.3": "ifType", "1.3.6.1.2.1.2.2.1.5": "ifSpeed", "1.3.6.1.2.1.2.2.1.7": "ifAdminStatus", "1.3.6.1.2.1.2.2.1.8": "ifOperStatus",
    "1.3.6.1.2.1.31.1.1.1.1": "ifName", "1.3.6.1.2.1.31.1.1.1.15": "ifHighSpeed", "1.3.6.1.2.1.31.1.1.1.18": "ifAlias",
    "1.3.6.1.2.1.47.1.1.1.1.2": "entPhysicalDescr", "1.3.6.1.2.1.47.1.1.1.1.7": "entPhysicalName", "1.3.6.1.2.1.99.1.1.1.4": "entPhySensorValue", "1.3.6.1.2.1.99.1.1.1.5": "entPhySensorOperStatus",
    "1.3.6.1.2.1.17.2.15.1.3": "dot1dStpPortState", "1.3.6.1.2.1.105.1.1.1.6": "pethPsePortDetectionStatus", "1.3.6.1.2.1.105.1.3.1.1.4": "pethMainPseConsumptionPower",
    "1.3.6.1.2.1.14.1.1": "ospfRouterId", "1.3.6.1.2.1.15.3.1.2": "bgpPeerState", "1.3.6.1.2.1.16.9.1.1.2": "eventDescription", "1.3.6.1.2.1.33.1.6.3.1": "upsAlarm" },
  OID_VALUES: { ifAdminStatus: ["", "up", "down", "testing"], ifOperStatus: ["", "up", "down", "testing", "unknown", "dormant", "notPresent", "lowerLayerDown"],
    dot1dStpPortState: ["", "disabled", "blocking", "listening", "learning", "forwarding", "broken"], entPhySensorOperStatus: ["", "ok", "unavailable", "nonoperational"] },
  oidName(oid) {
    const o = String(oid || "").replace(/^\./, "");
    const parts = o.split(".");
    for (let n = parts.length; n >= 7; n--) {
      const name = UX.OIDS[parts.slice(0, n).join(".")];
      if (name) { const rest = parts.slice(n).join("."); return { name, inst: rest === "0" ? "" : rest }; }
    }
    return null;
  },
  varbindHtml(oid, val) {
    const k = UX.oidName(oid);
    if (!k) return `<div><code>${esc(oid)}</code> = ${esc(val)}</div>`;
    let v = String(val);
    const map = UX.OID_VALUES[k.name];
    if (map && /^\d+$/.test(v) && map[+v]) v = `${map[+v]} (${v})`;
    else if (k.name === "snmpTrapOID" && typeof TRAP_NAMES !== "undefined" && TRAP_NAMES[v]) v = TRAP_NAMES[v];
    return `<div title="${esc(oid)}"><b class="vb-name">${esc(k.name)}</b>${k.inst ? `<span class="muted">.${esc(k.inst)}</span>` : ""} = ${esc(v)}</div>`;
  },

  // --- Verbindung duplizieren (Punkt 56) ---
  dupBtn(conn) {
    let b = document.getElementById("btn-dup-conn");
    const test = document.getElementById("btn-test-conn");
    if (!b && test) {
      b = iconButton("btn with-icon", "copy", t("ux.conn.dup.title"), t("ux.conn.dup"), 15);
      b.id = "btn-dup-conn";
      test.parentNode.insertBefore(b, test);
      b.onclick = async () => {
        const c = connById(S.editingConn);
        if (!c || !(await confirmDiscard(document.getElementById("modal-conn")))) return;
        const copy = Object.assign({}, c, { id: null, name: t("ux.conn.dup.name", { n: c.name }), password: "", key_passphrase: "" });
        await openConnModal(copy);
        document.getElementById("modal-conn-title").textContent = t("conn.new");
        const n = document.getElementById("f-name");
        n.focus(); n.select();
        toast(t("ux.conn.dup.hint"));
      };
    }
    if (b) b.classList.toggle("hidden", !(conn && conn.id));
  },

  // --- Sicherungsdialog (Punkt 51): Empfehlung oben, die übrigen Wege unter „Erweitert“ ---
  backupDialog() {
    const body = document.querySelector("#modal-archive .modal-body");
    const first = document.getElementById("bk-section");
    if (!body || !first || body.querySelector(".ux-adv")) return;
    const rec = document.createElement("p");
    rec.className = "ux-bk-rec";
    rec.innerHTML = icon("circle-check", 18) + `<span data-i18n="ux.bk.rec">${esc(t("ux.bk.rec"))}</span>`;
    body.insertBefore(rec, first);
    const adv = document.createElement("details");
    adv.className = "key-details ux-adv";
    adv.innerHTML = `<summary data-i18n="ux.bk.adv">${esc(t("ux.bk.adv"))}</summary><p class="form-hint" data-i18n="ux.bk.adv.hint">${esc(t("ux.bk.adv.hint"))}</p>`;
    const rest = [...body.querySelectorAll(":scope > details.key-details")].filter((x) => x !== first);
    if (!rest.length) return;
    body.insertBefore(adv, rest[0]);
    for (const r of rest) adv.appendChild(r);
  },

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
    UX.topbar();
    UX.sortInit();
    UX.backupDialog();
    // Tab schließen oder neu laden in der Bedenkzeit: jetzt löschen (Anfragen laufen mit keepalive weiter)
    window.addEventListener("pagehide", () => { for (const it of [...UX.pending]) it.exec(); });
    UX.helpButtons();
    const sb = document.getElementById("btn-search");
    if (sb) sb.onclick = () => { if (UX.searchAllowed()) UX.search(); };
    window.addEventListener("keydown", (e) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
        if (!UX.searchAllowed()) return;
        e.preventDefault();
        UX.search();
      }
    }, true);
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
