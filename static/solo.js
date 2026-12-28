/* AV Pilot – Solo-Terminal (eigenständiger Browser-Tab) */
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

(function () {
  const params = new URLSearchParams(location.search);
  const connId = params.get("c");
  const host = document.getElementById("solo-term");
  const titleEl = document.getElementById("solo-title");
  const statusEl = document.getElementById("solo-status");
  const token = localStorage.getItem("avpilot_token") || "";

  // Farbschema wie in der Haupt-App anwenden
  const mode = localStorage.getItem("avpilot_theme") || "auto";
  const isDark =
    mode === "dark" ||
    (mode === "time" && (new Date().getHours() < 7 || new Date().getHours() >= 19)) ||
    (mode !== "light" && mode !== "time" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = isDark ? "dark" : "light";
  // Tooltips/Platzhalter der Leiste in der Sprache des Benutzers (data-i18n-*)
  if (typeof applyI18n === "function") applyI18n();
  // Barrierefreiheits-Modus wie in der Haupt-App (Nutzermenü)
  let a11y = false;
  try { a11y = localStorage.getItem("avpilot_a11y") === "1"; } catch (_) { /* privat */ }
  document.documentElement.dataset.a11y = a11y ? "on" : "off";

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

  function setStatus(text, isError) {
    statusEl.textContent = text;
    statusEl.style.color = isError ? "var(--red)" : "";
  }

  // Schriftgröße (geteilt mit der Haupt-App)
  const FONT_KEY = "avpilot_fontsize";
  let fontSize = Math.min(28, Math.max(8, parseInt(localStorage.getItem(FONT_KEY)) || 14));

  const term = new Terminal({
    theme: isDark ? TERM_THEME_DARK : TERM_THEME_LIGHT,
    screenReaderMode: a11y,
    fontSize, cursorBlink: true, scrollback: 10000,
    fontFamily: '"Cascadia Code", "JetBrains Mono", ui-monospace, Menlo, Consolas, monospace',
  });
  const fit = new FitAddon.FitAddon();
  term.loadAddon(fit);
  const search = new SearchAddon.SearchAddon();
  term.loadAddon(search);
  term.open(host);
  host.classList.add("term-host");

  // Suche + Scrollback-Export
  const searchWrap = document.getElementById("solo-search-wrap");
  const searchInput = document.getElementById("solo-search-input");
  document.getElementById("solo-search-btn").onclick = () => {
    searchWrap.classList.toggle("hidden");
    if (!searchWrap.classList.contains("hidden")) searchInput.focus();
    else search.clearDecorations();
  };
  searchInput.addEventListener("input", () => {
    if (searchInput.value) search.findNext(searchInput.value);
    else search.clearDecorations();
  });
  searchInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") search.findNext(searchInput.value);
    if (e.key === "Escape") {
      search.clearDecorations();
      searchWrap.classList.add("hidden");
    }
  });
  document.getElementById("solo-export-btn").onclick = () => {
    const buf = term.buffer.active;
    const lines = [];
    for (let i = 0; i < buf.length; i++) {
      const line = buf.getLine(i);
      lines.push(line ? line.translateToString(true) : "");
    }
    const blob = new Blob([lines.join("\n")], { type: "text/plain;charset=utf-8" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "terminal-log.txt";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  };

  // Steuerung unten rechts: − + ⛶
  const controls = document.createElement("div");
  controls.className = "term-controls";
  const bDec = document.createElement("button");
  bDec.className = "btn small"; bDec.innerHTML = icon("a-arrow-down", 16); bDec.title = t("term.font.dec");
  const bInc = document.createElement("button");
  bInc.className = "btn small"; bInc.innerHTML = icon("a-arrow-up", 16); bInc.title = t("term.font.inc");
  const bFs = document.createElement("button");
  bFs.className = "btn small"; bFs.innerHTML = icon("maximize", 16); bFs.title = t("desk.fullscreen");
  controls.append(bDec, bInc, bFs);
  host.appendChild(controls);

  function applyFont(delta) {
    fontSize = Math.min(28, Math.max(8, fontSize + delta));
    localStorage.setItem(FONT_KEY, String(fontSize));
    term.options.fontSize = fontSize;
    try { fit.fit(); } catch (_) {}
  }
  bDec.onclick = () => applyFont(-1);
  bInc.onclick = () => applyFont(1);
  bFs.onclick = () => {
    const doc = document;
    if (doc.fullscreenElement || doc.webkitFullscreenElement) {
      (doc.exitFullscreen || doc.webkitExitFullscreen).call(doc);
    } else {
      const req = host.requestFullscreen || host.webkitRequestFullscreen;
      if (req) req.call(host);
    }
  };

  new ResizeObserver(() => { try { fit.fit(); sendResize(); } catch (_) {} }).observe(host);
  setTimeout(() => { try { fit.fit(); } catch (_) {} }, 50);

  if (!connId) {
    setStatus(t("term.connectfail", { msg: t("solo.noconn") }), true);
    return;
  }

  // Verbindungsinfo laden (für Titel)
  fetch(`/api/connections/${connId}`, {
    headers: token ? { Authorization: "Bearer " + token } : {},
  })
    .then((r) => (r.ok ? r.json() : null))
    .then((conn) => {
      if (conn) {
        const label = `${conn.name} (${conn.username}@${conn.host}:${conn.port})`;
        titleEl.textContent = label;
        document.title = `${conn.name} – AV Pilot`;
      }
    })
    .catch(() => {});

  const proto = location.protocol === "https:" ? "wss" : "ws";
  let ws = null;
  (async () => {
    // Einmal-Ticket statt Session-Token in der WS-URL (Logs/History)
    let path = `/ws/terminal?connection_id=${connId}`;
    if (token) {
      const r = await fetch("/api/ws/ticket", {
        method: "POST",
        headers: { Authorization: "Bearer " + token },
      });
      const j = await r.json();
      path += `&ticket=${encodeURIComponent(j.ticket)}`;
    }
    ws = new WebSocket(`${proto}://${location.host}${u(path)}`);
    ws.binaryType = "arraybuffer";
    ws.onopen = () => { setStatus("●"); sendResize(); };
    ws.onmessage = (ev) => term.write(typeof srvTermBytes === "function" ? srvTermBytes(new Uint8Array(ev.data)) : new Uint8Array(ev.data));
    ws.onclose = () => setStatus(t("term.wsclosed"), false);
    ws.onerror = () => setStatus(t("term.wserror"), true);
  })();

  function sendResize() {
    if (ws && ws.readyState === 1) ws.send(JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }));
  }
  term.onData((d) => {
    if (ws && ws.readyState === 1) ws.send(new TextEncoder().encode(d));
  });
})();
