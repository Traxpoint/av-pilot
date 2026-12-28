// Gemeinsames Test-Gerüst für alle automatisierten Tests (API, Protokolle, Simulatoren, UI).
//
// startApp() startet die echte AV-Pilot-Binärdatei als Black Box:
//   - eigenes, leeres Datenverzeichnis unter /tmp (wird am Ende gelöscht),
//   - freier HTTP-Port, TLS aus (außer env TLS_MODE wird übergeben),
//   - Trap-Empfänger auf freiem UDP-Port (oder aus),
//   - wartet, bis /healthz antwortet.
// Mehrere Instanzen können parallel laufen, weil jede eigene Ports und Daten hat.
//
// Die Binärdatei kommt aus env AVPILOT_BIN, sonst target/debug/av-pilot
// (test/run.sh baut sie vorher mit `cargo build --locked`).

import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, existsSync, readFileSync } from "node:fs";
import { createServer } from "node:net";
import { createSocket } from "node:dgram";
import { tmpdir } from "node:os";
import { join, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { createHmac } from "node:crypto";

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
export const BIN = process.env.AVPILOT_BIN || join(ROOT, "target/debug/av-pilot");
export const ADMIN_PASSWORD = "Test-Admin-2026!";

/** Version aus Cargo.toml (für den Abgleich mit /healthz). */
export function cargoVersion() {
  const m = readFileSync(join(ROOT, "Cargo.toml"), "utf8").match(/^version\s*=\s*"([^"]+)"/m);
  return m && m[1];
}

/** Freien TCP-Port auf 127.0.0.1 holen. */
export function freePort() {
  return new Promise((res, rej) => {
    const s = createServer();
    s.unref();
    s.on("error", rej);
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => res(port));
    });
  });
}

/** Freien UDP-Port holen. */
export function freeUdpPort() {
  return new Promise((res, rej) => {
    const s = createSocket("udp4");
    s.on("error", rej);
    s.bind(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => res(port));
    });
  });
}

// Alle gestarteten App-Prozesse beim Ende des Testprozesses sicher beenden
// (auch wenn ein Test mit einer Ausnahme abbricht).
const RUNNING = new Set();
process.on("exit", () => {
  for (const p of RUNNING) {
    try {
      p.kill("SIGKILL");
    } catch {}
  }
});

export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** Wartet, bis fn() einen truthy Wert liefert (oder wirft nach timeout ms). */
export async function waitFor(fn, { timeout = 15000, interval = 250, what = "Bedingung" } = {}) {
  const end = Date.now() + timeout;
  let last;
  while (Date.now() < end) {
    try {
      const v = await fn();
      if (v) return v;
    } catch (e) {
      last = e;
    }
    await sleep(interval);
  }
  throw new Error(`Zeitüberschreitung: ${what}${last ? ` (zuletzt: ${last.message})` : ""}`);
}

/**
 * Startet eine AV-Pilot-Instanz.
 * @param {object} opts
 * @param {object} [opts.env]   zusätzliche Umgebungsvariablen
 * @param {boolean} [opts.traps] Trap-Empfänger an (Standard: aus)
 * @param {string} [opts.dataDir] vorhandenes Datenverzeichnis (sonst neues)
 * @param {number} [opts.port]   fester HTTP(S)-Port (sonst ein freier)
 */
export async function startApp(opts = {}) {
  if (!existsSync(BIN)) {
    throw new Error(`AV-Pilot-Binärdatei fehlt: ${BIN} – zuerst \`cargo build --locked\` ausführen`);
  }
  const dataDir = opts.dataDir || mkdtempSync(join(tmpdir(), "avpilot-test-"));
  const port = opts.port || (await freePort());
  const trapPort = opts.traps ? await freeUdpPort() : 0;
  // Eigene freie Firmware-Ports je Instanz: Laufen parallel andere Programme auf 1069/2222,
  // würde die automatische Portwahl ausweichen und den Einrichtungsassistenten öffnen
  const fwPorts = { TFTP_SERVER_PORT: String(await freeUdpPort()), SFTP_SERVER_PORT: String(await freePort()) };
  const env = {
    ...fwPorts,
    ...process.env,
    DATA_DIR: dataDir,
    PORT: String(port),
    TLS_MODE: "off",
    SNMP_TRAP: opts.traps ? "on" : "off",
    ...(opts.traps ? { SNMP_TRAP_PORT: String(trapPort) } : {}),
    LOG_LEVEL: process.env.AVTEST_LOG_LEVEL || "info",
    LOG_ARCHIVE_DIRS: join(dataDir, "archive-target"),
    ...(opts.env || {}),
  };
  // Die App im Test spricht nur mit lokalen Gegenstellen: Proxy-Variablen der
  // Umgebung (z. B. Firmen- oder CI-Proxy) dürfen das nicht umleiten.
  for (const k of ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"]) delete env[k];
  const proc = spawn(BIN, [], { env, cwd: dataDir, stdio: ["ignore", "pipe", "pipe"] });
  let log = "";
  const onData = (d) => {
    log += d.toString();
    if (log.length > 400_000) log = log.slice(-200_000);
    if (process.env.AVTEST_VERBOSE) process.stderr.write(d);
  };
  proc.stdout.on("data", onData);
  proc.stderr.on("data", onData);
  let exited = null;
  RUNNING.add(proc);
  proc.on("exit", (code, sig) => {
    exited = { code, sig };
    RUNNING.delete(proc);
  });

  const tls = (opts.env && opts.env.TLS_MODE) || "off";
  const scheme = tls === "https" ? "https" : "http";
  const base = `${scheme}://127.0.0.1:${port}`;
  const app = {
    base,
    port,
    trapPort,
    dataDir,
    proc,
    get log() {
      return log;
    },
    async stop({ keepData = false } = {}) {
      if (!exited) {
        proc.kill("SIGTERM");
        await waitFor(() => exited, { timeout: 8000, what: "App-Ende" }).catch(() => proc.kill("SIGKILL"));
      }
      if (!keepData && !opts.dataDir && !process.env.AVTEST_KEEP_DATA) rmSync(dataDir, { recursive: true, force: true });
    },
  };
  // HTTPS-Instanzen nur abwarten, wenn der Testprozess selbstsignierte Zertifikate akzeptiert
  if (scheme === "http" || process.env.NODE_TLS_REJECT_UNAUTHORIZED === "0") {
    await waitFor(
      async () => {
        if (exited) throw new Error(`App beendet (${JSON.stringify(exited)}):\n${log.slice(-2000)}`);
        const r = await fetch(base + "/healthz");
        if (r.status === 200) return true;
        if (r.status !== 503) return false;
        // 503 „preparing“ = Wartebetrieb (Sicherung/Wiederherstellung vor dem Start)
        const j = await r.json().catch(() => ({}));
        return j.status !== "preparing" || !!opts.allowStartgate;
      },
      { timeout: 30000, what: "App-Start /healthz" },
    ).catch((e) => {
      proc.kill("SIGKILL");
      throw e;
    });
  }
  return app;
}

/** Kleiner JSON-API-Client mit Bearer-Token. */
export function client(base, token = null) {
  async function call(method, path, body, extra = {}) {
    const headers = { ...(extra.headers || {}) };
    if (token) headers.authorization = "Bearer " + token;
    let payload;
    if (body !== undefined && !(body instanceof Uint8Array) && !(body instanceof FormData)) {
      headers["content-type"] = "application/json";
      payload = JSON.stringify(body);
    } else payload = body;
    const r = await fetch(base + path, { method, headers, body: payload, redirect: "manual" });
    const text = await r.text();
    let json;
    try {
      json = JSON.parse(text);
    } catch {
      json = undefined;
    }
    return { status: r.status, json, text, headers: r.headers };
  }
  return {
    token,
    base,
    get: (p, x) => call("GET", p, undefined, x),
    post: (p, b, x) => call("POST", p, b, x),
    put: (p, b, x) => call("PUT", p, b, x),
    del: (p, b, x) => call("DELETE", p, b, x),
    call,
  };
}

/** Anmelden; liefert die JSON-Antwort (token, must_change_password …). */
export async function login(base, username, password, totp_code) {
  const r = await client(base).post("/api/auth/login", { username, password, ...(totp_code ? { totp_code } : {}) });
  return r;
}

/**
 * Standard-Admin einrichten: admin/password anmelden, Passwort auf ADMIN_PASSWORD
 * ändern, neu anmelden. Liefert einen API-Client mit gültigem Admin-Token.
 */
export async function setupAdmin(app) {
  const first = await login(app.base, "admin", "password");
  if (first.status !== 200) throw new Error(`Erst-Login fehlgeschlagen: ${first.status} ${first.text}`);
  const c = client(app.base, first.json.token);
  const ch = await c.post("/api/auth/password", { current_password: "password", new_password: ADMIN_PASSWORD });
  if (ch.status >= 300) throw new Error(`Passwortwechsel fehlgeschlagen: ${ch.status} ${ch.text}`);
  const again = await login(app.base, "admin", ADMIN_PASSWORD);
  if (again.status !== 200) throw new Error(`Login nach Wechsel fehlgeschlagen: ${again.status} ${again.text}`);
  return client(app.base, again.json.token);
}

/** Benutzer anlegen und als dieser anmelden (liefert API-Client). */
export async function createUser(admin, username, password, groups = []) {
  const r = await admin.post("/api/users", { username, password, groups });
  if (r.status >= 300) throw new Error(`Benutzer ${username}: ${r.status} ${r.text}`);
  const l = await login(admin.base, username, password);
  if (l.status !== 200) throw new Error(`Login ${username}: ${l.status} ${l.text}`);
  return Object.assign(client(admin.base, l.json.token), { user: r.json });
}

/** TOTP (RFC 6238, SHA-1, 30 s, 6 Stellen) aus Base32-Geheimnis. */
export function totp(secretB32, t = Date.now()) {
  const alph = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  let bits = "";
  for (const ch of secretB32.replace(/=+$/, "").toUpperCase()) {
    const v = alph.indexOf(ch);
    if (v < 0) continue;
    bits += v.toString(2).padStart(5, "0");
  }
  const bytes = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const ctr = Buffer.alloc(8);
  ctr.writeBigUInt64BE(BigInt(Math.floor(t / 1000 / 30)));
  const h = createHmac("sha1", bytes).update(ctr).digest();
  const o = h[h.length - 1] & 0xf;
  const code = ((h.readUInt32BE(o) & 0x7fffffff) % 1_000_000).toString().padStart(6, "0");
  return code;
}

/** Ist ein Kommando im PATH? */
export function hasCmd(cmd) {
  try {
    execFileSync("sh", ["-c", `command -v ${cmd}`], { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
}

export const isRoot = () => typeof process.getuid === "function" && process.getuid() === 0;

/**
 * WebSocket öffnen (Node 22: global WebSocket). Sammelt Text- und Binärnachrichten.
 * Liefert { ws, text(), binaries, waitText(re), waitBinary(), close() }.
 */
export async function openWs(url, { binaryAsText = false } = {}) {
  const ws = new WebSocket(url);
  ws.binaryType = "arraybuffer";
  let text = "";
  const dec = new TextDecoder();
  const binaries = [];
  const jsons = [];
  ws.addEventListener("message", (ev) => {
    if (typeof ev.data === "string") {
      text += ev.data;
      try {
        jsons.push(JSON.parse(ev.data));
      } catch {}
    } else if (binaryAsText) text += dec.decode(new Uint8Array(ev.data), { stream: true });
    else binaries.push(new Uint8Array(ev.data));
  });
  let closed = null;
  ws.addEventListener("close", (ev) => (closed = { code: ev.code, reason: ev.reason }));
  await new Promise((res, rej) => {
    ws.addEventListener("open", res, { once: true });
    ws.addEventListener("error", (e) => rej(new Error("WebSocket-Fehler: " + (e.message || "Verbindung abgelehnt"))), { once: true });
  });
  const clean = (s) => s.replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, "").replace(/\x1b\][^\x07]*\x07/g, "");
  return {
    ws,
    binaries,
    jsons,
    get closed() {
      return closed;
    },
    text: () => clean(text),
    send: (d) => ws.send(d),
    /** Tastatureingabe als Binär-Nachricht (so erwartet es das Web-Terminal) */
    type: (str) => ws.send(new TextEncoder().encode(str)),
    waitText: (re, timeout = 15000) =>
      waitFor(() => re.test(clean(text)), { timeout, what: `WS-Text ${re}` }).catch((e) => {
        throw new Error(`${e.message}; bisher: ${JSON.stringify(clean(text).slice(-300))}`);
      }),
    waitBinary: (n = 1, timeout = 20000) => waitFor(() => binaries.length >= n, { timeout, what: `${n} Binär-Frame(s)` }),
    close: () => ws.close(),
  };
}

/** Holt ein WS-Einmal-Ticket für den angemeldeten Client. */
export async function wsTicket(c) {
  const r = await c.post("/api/ws/ticket", {});
  if (r.status !== 200) throw new Error(`WS-Ticket: ${r.status} ${r.text}`);
  return r.json.ticket;
}
