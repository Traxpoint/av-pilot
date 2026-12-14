// API-ACFG: Admin-Menü „Einstellungen“ – alle Parameter/Umgebungsvariablen in der Oberfläche (seit v1.59.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, login, client, waitFor, sleep, freePort, ROOT, ADMIN_PASSWORD } from "../lib/harness.mjs";

const DENIED = [401, 403];
let app, admin, viewer;

before(async () => {
  app = await startApp({ env: { PEER_KEY: "env-geheimnis-0123456789-0123456789" } });
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

const item = (cfg, key) => cfg.items.find((i) => i.key === key);

// Neustart abwarten: erst weg, dann unter `base` wieder da; neu anmelden
async function restarted(base) {
  await waitFor(async () => {
    try { await fetch(app.base + "/healthz"); return false; } catch { return true; }
  }, { timeout: 15000, what: "Neustart beginnt" }).catch(() => {});
  await waitFor(async () => {
    const r = await fetch(base + "/healthz");
    return r.status === 200 || r.status === 503;
  }, { timeout: 30000, what: "App nach Neustart" });
  const l = await login(base, "admin", ADMIN_PASSWORD);
  assert.equal(l.status, 200, l.text);
  return client(base, l.json.token);
}

test("API-ACFG-01 Alle Parameter sichtbar (nur Admins), Herkunft, Geheimnisse maskiert, Prüfung", async () => {
  assert.ok(DENIED.includes((await viewer.get("/api/appconfig")).status), "Nicht-Admin liest Einstellungen");
  assert.ok(DENIED.includes((await viewer.put("/api/appconfig", { values: { BACKUP_KEEP: "5" } })).status), "Nicht-Admin schreibt");
  assert.ok(DENIED.includes((await viewer.post("/api/appconfig/restart")).status), "Nicht-Admin startet neu");
  const r = await admin.get("/api/appconfig");
  assert.equal(r.status, 200, r.text);
  const cfg = r.json;
  // Jede Umgebungsvariable aus app.json ist im Menü
  const appJson = JSON.parse(readFileSync(join(ROOT, "app.json"), "utf8"));
  for (const e of appJson.environment) assert.ok(item(cfg, e.name), `${e.name} fehlt`);
  assert.equal(item(cfg, "PORT").active_source, "env");
  assert.equal(item(cfg, "PORT").active, String(app.port));
  assert.equal(item(cfg, "BACKUP_KEEP").active_source, "default");
  assert.equal(item(cfg, "BACKUP_KEEP").active, "3");
  assert.equal(item(cfg, "DATA_DIR").editable, false);
  assert.equal(item(cfg, "PORT").critical, true);
  const pk = item(cfg, "PEER_KEY");
  assert.ok(pk.secret && pk.env_set && pk.env === null && pk.active === null, JSON.stringify(pk));
  assert.ok(!r.text.includes("env-geheimnis"), "Geheimnis in der Antwort");
  assert.equal(cfg.restart_needed, false);
  // Prüfungen
  const bad = async (values, re) => {
    const x = await admin.put("/api/appconfig", { values });
    assert.equal(x.status, 400, `${JSON.stringify(values)} → ${x.status} ${x.text}`);
    assert.match(x.json.error, re);
  };
  await bad({ BACKUP_KEEP: "99" }, /BACKUP_KEEP/);
  await bad({ TLS_MODE: "ssl" }, /TLS_MODE/);
  await bad({ WEB_ALLOW: "10.0.0.0/8" }, /ausgesperrt/);
  await bad({ DATA_DIR: "/tmp" }, /DATA_DIR/);
  await bad({ UNBEKANNT: "1" }, /unbekannt/);
  await bad({ PEER_KEY: "zu-kurz" }, /PEER_KEY/);
  await bad({ TLS_CERT: "/gibt/es/nicht.pem", TLS_KEY: "/gibt/es/nicht.key" }, /nicht lesbar/);
  assert.ok(!existsSync(join(app.dataDir, "app-settings.json")), "ungültige Werte gespeichert");
});

test("API-ACFG-05 Nur Mitglieder einer Admin-Gruppe: Gruppe ohne Admin-Recht abgelehnt, Admin-Recht der Gruppe gibt/entzieht Zugriff", async () => {
  const g = (await admin.post("/api/user-groups", { name: "Technik-Einst", admin: false })).json;
  assert.ok(g && g.id, JSON.stringify(g));
  const tech = await createUser(admin, "technik-einst", "Technik-Einst-2026", [g.id]);
  for (const [m, path, body] of [["get", "/api/appconfig"], ["put", "/api/appconfig", { values: { BACKUP_KEEP: "4" } }],
    ["post", "/api/appconfig/restart"], ["post", "/api/appconfig/confirm"], ["post", "/api/appconfig/revert"]]) {
    const r = await tech[m](path, body);
    assert.ok(DENIED.includes(r.status), `${m.toUpperCase()} ${path} ohne Admin-Gruppe → ${r.status}`);
  }
  const st = await tech.get("/api/auth/status");
  assert.equal(st.json.is_admin, false);
  // Gruppe wird Admin-Gruppe → Zugriff (gleiche Sitzung)
  assert.equal((await admin.put(`/api/user-groups/${g.id}`, { admin: true })).status, 200);
  assert.equal((await tech.get("/api/appconfig")).status, 200);
  assert.equal((await tech.get("/api/auth/status")).json.is_admin, true);
  // Admin-Recht wieder entzogen → sofort abgelehnt
  assert.equal((await admin.put(`/api/user-groups/${g.id}`, { admin: false })).status, 200);
  assert.ok(DENIED.includes((await tech.get("/api/appconfig")).status));
});

test("API-ACFG-02 Gespeicherte Werte haben Vorrang vor der Umgebung, gelten nach Neustart, Audit ohne Geheimnisse", async () => {
  const key = "ui-geheimnis-abcdefghijklmnopqrstuvwxyz";
  const r = await admin.put("/api/appconfig", { values: { BACKUP_KEEP: "7", PEER_KEY: key, LOG_LEVEL: "INFO" } });
  assert.equal(r.status, 200, r.text);
  assert.deepEqual(r.json.changed.sort(), ["BACKUP_KEEP", "LOG_LEVEL", "PEER_KEY"]);
  const c = r.json.config;
  assert.equal(c.restart_needed, true);
  assert.equal(item(c, "BACKUP_KEEP").pending, true);
  assert.equal(item(c, "BACKUP_KEEP").saved, "7");
  assert.equal(item(c, "BACKUP_KEEP").active, "3", "wirkt erst nach Neustart");
  assert.equal(item(c, "LOG_LEVEL").saved, "info", "normalisiert");
  assert.equal(c.guard, null, "unkritische Werte brauchen keine Bestätigung");
  // Datei 0600, Audit ohne Geheimnis
  const p = join(app.dataDir, "app-settings.json");
  assert.equal(readFileSync(p, "utf8").includes(key), true);
  const audit = readFileSync(join(app.dataDir, "audit.jsonl"), "utf8");
  assert.match(audit, /appconfig\.change/);
  assert.match(audit, /BACKUP_KEEP: \(Umgebung\/Standard\) → 7/);
  assert.ok(!audit.includes(key), "Geheimnis im Audit-Log");
  assert.equal((await admin.get("/api/backups")).json.keep, 3);
  // Neustart über das Menü
  assert.equal((await admin.post("/api/appconfig/restart")).status, 200);
  admin = await restarted(app.base);
  const after = (await admin.get("/api/appconfig")).json;
  assert.equal(item(after, "BACKUP_KEEP").active_source, "ui");
  assert.equal(item(after, "BACKUP_KEEP").pending, false);
  assert.equal(item(after, "PEER_KEY").active_source, "ui", "Admin-Menü schlägt Umgebungsvariable");
  assert.equal(after.restart_needed, false);
  assert.equal((await admin.get("/api/backups")).json.keep, 7, "Modul liest den Wert aus dem Admin-Menü");
  // Zurücksetzen (null) = wieder Umgebung/Standard
  const z = await admin.put("/api/appconfig", { values: { BACKUP_KEEP: null, PEER_KEY: null } });
  assert.equal(z.status, 200, z.text);
  assert.equal(item(z.json.config, "BACKUP_KEEP").saved_source, "default");
  assert.equal(item(z.json.config, "PEER_KEY").saved_source, "env");
});

test("API-ACFG-03 Port-Änderung: Neustart unter neuer Adresse, Bestätigung bzw. Rücknahme", async () => {
  const oldPort = app.port;
  const newPort = await freePort();
  const r = await admin.put("/api/appconfig", { values: { PORT: String(newPort) } });
  assert.equal(r.status, 200, r.text);
  assert.deepEqual(r.json.config.guard.keys, ["PORT"]);
  assert.equal(r.json.config.guard.active, false, "Frist läuft erst nach dem Neustart");
  assert.equal(r.json.config.next.port, String(newPort));
  assert.equal((await admin.post("/api/appconfig/confirm")).status, 400, "vor dem Neustart nichts zu bestätigen");
  assert.equal((await admin.post("/api/appconfig/restart")).status, 200);
  const newBase = `http://127.0.0.1:${newPort}`;
  admin = await restarted(newBase);
  await assert.rejects(fetch(app.base + "/healthz"), "alter Port antwortet noch");
  let g = (await admin.get("/api/appconfig")).json.guard;
  assert.ok(g && g.active && g.remaining_s > 500 && g.remaining_s <= 600, JSON.stringify(g));
  assert.equal(g.starts, 1);
  // Bestätigen → bleibt
  assert.equal((await admin.post("/api/appconfig/confirm")).status, 200);
  assert.equal((await admin.get("/api/appconfig")).json.guard, null);
  // Zurück auf den alten Port, nach Neustart aber nicht bestätigen, sondern zurücknehmen
  assert.equal((await admin.put("/api/appconfig", { values: { PORT: String(oldPort) } })).status, 200);
  assert.equal((await admin.post("/api/appconfig/restart")).status, 200);
  const oldBase = app.base;
  app.base = newBase;
  admin = await restarted(oldBase);
  g = (await admin.get("/api/appconfig")).json.guard;
  assert.ok(g && g.active, "Bestätigung nötig");
  const rv = await admin.post("/api/appconfig/revert");
  assert.equal(rv.status, 200, rv.text);
  assert.equal(rv.json.restarting, true);
  app.base = oldBase;
  admin = await restarted(newBase);
  const cfg = (await admin.get("/api/appconfig")).json;
  assert.equal(item(cfg, "PORT").active, String(newPort));
  assert.equal(cfg.guard, null);
  const audit = readFileSync(join(app.dataDir, "audit.jsonl"), "utf8");
  assert.match(audit, /appconfig\.confirm/);
  assert.match(audit, /appconfig\.revert/);
  app.base = newBase;
});

test("API-ACFG-04 Ohne Bestätigung nach mehreren Starts zurück; SETTINGS_OVERRIDE=off ignoriert die Datei", async () => {
  await app.stop({ keepData: true });
  const dataDir = app.dataDir;
  const port = await freePort();
  const other = await freePort();
  // Unbestätigte Port-Änderung, die schon 3 Starts hinter sich hat
  writeFileSync(join(dataDir, "app-settings.json"), JSON.stringify({
    values: { PORT: String(other), BACKUP_KEEP: "9" },
    guard: { keys: ["PORT"], previous: { PORT: String(port) }, starts: 3, by: "admin" },
  }));
  app = await startApp({ dataDir, port });
  admin = client(app.base, (await login(app.base, "admin", ADMIN_PASSWORD)).json.token);
  let cfg = (await admin.get("/api/appconfig")).json;
  assert.equal(cfg.guard, null);
  assert.equal(item(cfg, "PORT").active, String(port), "nach zu vielen Starts zurückgesetzt");
  assert.equal(item(cfg, "BACKUP_KEEP").active, "9", "unkritische Werte bleiben");
  assert.match(readFileSync(join(dataDir, "audit.jsonl"), "utf8") + app.log, /zurückgesetzt/);
  await app.stop({ keepData: true });
  // Notbremse
  app = await startApp({ dataDir, port, env: { SETTINGS_OVERRIDE: "off" } });
  admin = client(app.base, (await login(app.base, "admin", ADMIN_PASSWORD)).json.token);
  cfg = (await admin.get("/api/appconfig")).json;
  assert.equal(cfg.disabled, true);
  assert.equal(item(cfg, "BACKUP_KEEP").active, "3");
  assert.equal(item(cfg, "BACKUP_KEEP").ui_set, false);
});
