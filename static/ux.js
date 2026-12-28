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
  // true: Assistent jetzt von selbst zeigen (nur beim ersten Mal je Benutzer und Browser)
  setupAuto(d) {
    UX.setupData = d;
    UX.renderHome();
    const key = "avpilot_setup_seen_" + (S.username || "");
    let seen = false;
    try { seen = localStorage.getItem(key) === "1"; localStorage.setItem(key, "1"); } catch (_) { /* privat */ }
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
        if (DEV.view === "device" && !DEV.selected) id = "device";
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
