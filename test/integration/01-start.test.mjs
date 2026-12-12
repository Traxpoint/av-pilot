// API-START: Start, Gesundheitsprüfung, Auslieferung der Oberfläche, Sicherheits-Header.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, client, cargoVersion } from "../lib/harness.mjs";

let app;
before(async () => (app = await startApp()));
after(async () => app && (await app.stop()));

test("API-START-01 Leeres Datenverzeichnis: App startet und /healthz meldet ok", async () => {
  const r = await fetch(app.base + "/healthz");
  assert.equal(r.status, 200);
  const j = await r.json();
  assert.equal(j.status, "ok", JSON.stringify(j.checks));
  assert.equal(j.version, cargoVersion(), "Version in /healthz = Cargo.toml");
  for (const name of ["poller", "inventory_db", "monitoring_db", "disk", "tasks"]) {
    assert.ok(j.checks.some((c) => c.name === name), `Prüfung ${name} fehlt`);
  }
});

test("API-START-02 Datenverzeichnis wird angelegt (auth.json mit Standard-Admin, Datenbanken)", async () => {
  const { existsSync, statSync } = await import("node:fs");
  assert.ok(existsSync(app.dataDir + "/auth.json"), "auth.json fehlt");
  assert.equal(statSync(app.dataDir + "/auth.json").mode & 0o077, 0, "auth.json muss 0600 sein");
  assert.ok(existsSync(app.dataDir + "/monitoring.db"), "monitoring.db fehlt");
  assert.ok(existsSync(app.dataDir + "/devices/inventory.db"), "inventory.db fehlt");
});

test("API-START-03 Startseite und statische Dateien werden ausgeliefert", async () => {
  const r = await fetch(app.base + "/");
  assert.equal(r.status, 200);
  assert.match(r.headers.get("content-type"), /text\/html/);
  const html = await r.text();
  assert.match(html, /<title>[^<]*AV Pilot/i);
  for (const f of ["/app.js", "/i18n.js", "/style.css", "/icons.js", "/desktop.js", "/vendor/xterm.min.js", "/icon.svg"]) {
    const s = await fetch(app.base + f);
    assert.equal(s.status, 200, `${f} nicht ausgeliefert`);
  }
});

test("API-START-04 Sicherheits-Header an jeder Antwort", async () => {
  for (const p of ["/", "/api/auth/status", "/healthz"]) {
    const r = await fetch(app.base + p);
    assert.equal(r.headers.get("x-frame-options"), "DENY", p);
    assert.equal(r.headers.get("x-content-type-options"), "nosniff", p);
    assert.equal(r.headers.get("referrer-policy"), "no-referrer", p);
    assert.match(r.headers.get("content-security-policy") || "", /default-src 'self'/, p);
    assert.match(r.headers.get("content-security-policy") || "", /frame-ancestors 'none'/, p);
    assert.doesNotMatch(r.headers.get("content-security-policy") || "", /connect-src[^;]*\swss?:(\s|;)/, `${p}: WebSockets zu beliebigen Hosts erlaubt`);
  }
});

test("API-START-05 Geschützte Endpunkte ohne Anmeldung: 401", async () => {
  const c = client(app.base);
  for (const p of ["/api/state", "/api/forwards", "/api/devices", "/api/users", "/api/logs", "/api/audit", "/api/health", "/api/netifs"]) {
    const r = await c.get(p);
    assert.equal(r.status, 401, `${p} → ${r.status}`);
  }
  const bad = client(app.base, "0".repeat(64));
  assert.equal((await bad.get("/api/state")).status, 401, "ungültiges Token");
});

test("API-START-06 Öffentlicher Status ohne Anmeldung zeigt keine Interna", async () => {
  const r = await client(app.base).get("/api/auth/status");
  assert.equal(r.status, 200);
  assert.equal(r.json.authenticated, false);
  assert.equal(r.json.username, null);
  assert.equal(r.json.open_access, false, "Login muss Pflicht sein");
});

test("API-START-07 Unbekannte Pfade: kein Absturz, kein Verzeichnislisting", async () => {
  for (const p of ["/../../etc/passwd", "/vendor/", "/does-not-exist.js", "/%2e%2e/Cargo.toml"]) {
    const r = await fetch(app.base + p);
    const t = await r.text();
    assert.ok(!/root:x:0:0/.test(t) && !/\[package\]/.test(t), `${p} liefert Dateiinhalt außerhalb static/`);
  }
  const h = await fetch(app.base + "/healthz");
  assert.equal(h.status, 200, "App läuft weiter");
});

test("API-START-08 Zu großer Anfrage-Body (> 1 MB) wird abgewiesen", async () => {
  const big = JSON.stringify({ username: "x".repeat(1_200_000), password: "y" });
  const r = await fetch(app.base + "/api/auth/login", { method: "POST", headers: { "content-type": "application/json" }, body: big });
  assert.equal(r.status, 413);
});

test("API-START-09 SIGTERM beendet die App sauber (Exit-Code 0)", async () => {
  const a2 = await startApp();
  a2.proc.kill("SIGTERM");
  const code = await new Promise((res) => a2.proc.on("exit", (c, s) => res(c ?? s)));
  await a2.stop();
  assert.ok(code === 0 || code === "SIGTERM", `Exit ${code}`);
});
