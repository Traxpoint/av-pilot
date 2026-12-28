/* AV Pilot – Remote-Desktop-Tab (RDP/VNC)
 * Kachel-Protokoll: [u16 x][u16 y][u16 w][u16 h][u8 fmt] + JPEG-Daten
 * Steuerung: JSON-Textframes (resize/status/clipboard)
 */
"use strict";

function openDesktopTab(conn) {
  const pane = el("div", "pane");
  const toolbar = el("div", "sftp-toolbar desktop-toolbar");
  const bFull = iconButton("btn small with-icon", "maximize", "", t("desk.fullscreen"), 14);
  bFull.title = t("desk.fullscreen");
  const bCAD = iconButton("btn small with-icon", "keyboard", "", t("desk.cad"), 14);
  bCAD.title = t("desk.cad.hint");
  const bClip = iconButton("btn small with-icon", "clipboard-paste", "", t("desk.clip"), 14);
  bClip.title = t("desk.clip.hint");
  const hint = el("span", "desktop-hint", conn.protocol.toUpperCase());
  toolbar.append(hint, bFull, bCAD, bClip);

  const wrap = el("div", "desktop-wrap");
  const canvas = document.createElement("canvas");
  canvas.className = "desktop-canvas";
  canvas.tabIndex = 0;
  wrap.appendChild(canvas);
  const status = el("div", "sftp-status", t("desk.connecting"));
  pane.append(toolbar, wrap, status);

  const ctx = canvas.getContext("2d");
  let W = 0, H = 0, ws = null, closed = false, lastErr = "";

  const entry = addTab("desktop", conn.name, pane, () => {
    closed = true;
    try { ws && ws.close(); } catch (_) {}
    ro.disconnect();
    window.removeEventListener("keydown", onKey, true);
    window.removeEventListener("keyup", onKey, true);
  });
  entry.connId = conn.id;

  function fit() {
    if (!W || !H) return;
    const s = Math.min(wrap.clientWidth / W, wrap.clientHeight / H);
    canvas.style.width = Math.max(1, Math.floor(W * s)) + "px";
    canvas.style.height = Math.max(1, Math.floor(H * s)) + "px";
  }
  const ro = new ResizeObserver(fit);
  ro.observe(wrap);
  entry.fit = fit;

  const proto = location.protocol === "https:" ? "wss" : "ws";

  function send(obj) {
    if (ws && ws.readyState === 1) ws.send(JSON.stringify(obj));
  }

  // Verbindungsaufbau als Funktion: nach Ende oder Fehlschlag bietet die Leiste
  // „Erneut verbinden“ an (seit v1.93, wie im Terminal; static/ux.js)
  const connect = async () => {
    UX.paneEndClear(wrap);
    lastErr = "";
    status.classList.remove("error");
    status.textContent = t("desk.connecting");
    const url = `${proto}://${location.host}${await wsAuthedUrl(
      // lang: Sprache des Browsers/Betriebssystems – daraus wählt der Server das RDP-Tastaturlayout
      `/ws/desktop?connection_id=${conn.id}&width=${wrap.clientWidth || 1280}&height=${wrap.clientHeight || 800}&lang=${encodeURIComponent(navigator.language || (typeof LANG !== "undefined" ? LANG : "de"))}`
    )}`;
    const sock = new WebSocket(url);
    ws = sock;
    sock.binaryType = "arraybuffer";
    sock.onopen = () => { status.textContent = t("desk.connected"); };
    sock.onclose = () => {
      if (closed || ws !== sock) return;
      if (!lastErr) status.textContent = t("desk.closed");
      const c = (typeof connById === "function" && connById(conn.id)) || conn;
      UX.paneEnded(wrap, c, lastErr ? "\x1b[1;31m" + lastErr : "", {
        reconnect: connect,
        edit: c.can_edit !== false ? () => openConnModal(c) : null,
      });
    };
    sock.onerror = () => { status.textContent = t("desk.wserror"); };
    sock.onmessage = async (ev) => {
    if (typeof ev.data === "string") {
      let m;
      try { m = JSON.parse(ev.data); } catch (_) { return; }
      if (m.type === "resize") {
        W = m.width; H = m.height;
        canvas.width = W; canvas.height = H;
        fit();
        status.textContent = t("desk.resolution", { w: W, h: H });
      } else if (m.type === "status") {
        status.textContent = typeof srvText === "function" ? srvText(m.text) : m.text;
        status.classList.toggle("error", m.level === "error");
        if (m.level === "error") lastErr = String(m.text || "");
      } else if (m.type === "clipboard") {
        status.textContent = t("desk.clip.recv", { len: m.text.length });
        try { await navigator.clipboard.writeText(m.text); } catch (_) {}
      }
      return;
    }
    // Binär-Kachel
    const dv = new DataView(ev.data);
    const x = dv.getUint16(0), y = dv.getUint16(2), w = dv.getUint16(4), h = dv.getUint16(6), fmt = dv.getUint8(8);
    if (fmt !== 0 || !W) return;
    const blob = new Blob([ev.data.slice(9)], { type: "image/jpeg" });
    try {
      const bmp = await createImageBitmap(blob);
      ctx.drawImage(bmp, x, y);
      bmp.close();
    } catch (_) {}
  };
  };
  connect();

  // --- Maus ----------------------------------------------------------------
  function canvasPos(e) {
    const r = canvas.getBoundingClientRect();
    if (!r.width || !r.height) return { x: 0, y: 0 };
    return {
      x: Math.max(0, Math.min(W - 1, Math.round(((e.clientX - r.left) * W) / r.width))),
      y: Math.max(0, Math.min(H - 1, Math.round(((e.clientY - r.top) * H) / r.height))),
    };
  }
  let lastMove = 0;
  canvas.addEventListener("mousemove", (e) => {
    const now = performance.now();
    if (now - lastMove < 25) return;
    lastMove = now;
    const p = canvasPos(e);
    send({ type: "mouse_move", x: p.x, y: p.y });
  });
  canvas.addEventListener("mousedown", (e) => {
    e.preventDefault();
    canvas.focus();
    const p = canvasPos(e);
    send({ type: "mouse_button", button: e.button, down: true, x: p.x, y: p.y });
  });
  canvas.addEventListener("mouseup", (e) => {
    e.preventDefault();
    const p = canvasPos(e);
    send({ type: "mouse_button", button: e.button, down: false, x: p.x, y: p.y });
  });
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.addEventListener("wheel", (e) => {
    e.preventDefault();
    const p = canvasPos(e);
    send({ type: "wheel", x: p.x, y: p.y, delta: Math.sign(e.deltaY) * 120 });
  }, { passive: false });

  // --- Tastatur --------------------------------------------------------------
  // Druckbare Zeichen ohne Ctrl/Alt → Text (layout-sicher), sonst Scancode/Keysym.
  function onKey(e) {
    if (e.key === "F1") return; // F1 öffnet die Bedienungsanleitung
    if (S.activeTab !== entry.id || closed) return;
    // Eingaben in nicht-modalen Fenstern (Geräte & Überwachung) und Dialogen nicht an den Remote-Host
    if (e.target && e.target.closest && e.target.closest(".app-window, .modal-backdrop")) return;
    const printable = e.key && e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey;
    if (e.type === "keydown") {
      if (e.repeat) { e.preventDefault(); return; }
      if (printable) send({ type: "text", text: e.key });
      else if (e.code) send({ type: "key", code: e.code, down: true });
    } else if (!printable && e.code) {
      send({ type: "key", code: e.code, down: false });
    }
    e.preventDefault();
    e.stopPropagation();
  }
  window.addEventListener("keydown", onKey, true);
  window.addEventListener("keyup", onKey, true);

  // --- Toolbar ---------------------------------------------------------------
  bFull.onclick = () => {
    // Cross-Browser: Standard (Chrome/Edge/Firefox/Safari 16.4+) + WebKit-Präfix (älteres Safari)
    const doc = document;
    const fsEl = doc.fullscreenElement || doc.webkitFullscreenElement;
    if (fsEl) {
      (doc.exitFullscreen || doc.webkitExitFullscreen).call(doc);
    } else {
      const req = wrap.requestFullscreen || wrap.webkitRequestFullscreen;
      if (req) req.call(wrap);
    }
  };
  bCAD.onclick = () => {
    for (const code of ["ControlLeft", "AltLeft", "Delete"]) send({ type: "key", code, down: true });
    setTimeout(() => {
      for (const code of ["Delete", "AltLeft", "ControlLeft"]) send({ type: "key", code, down: false });
    }, 120);
  };
  bClip.onclick = async () => {
    try {
      const text = await navigator.clipboard.readText();
      if (text) send({ type: "clipboard", text });
      toast(t("toast.clipboard.sent"));
    } catch (_) {
      const text = typeof uiPrompt === "function"
        ? await uiPrompt(t("desk.clip.prompt"), "", { multiline: true, okText: t("dlg.send") })
        : null;
      if (text) send({ type: "clipboard", text });
    }
  };

  setTimeout(fit, 50);
}
