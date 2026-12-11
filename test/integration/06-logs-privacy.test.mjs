// API-LOG: Audit-Log, App-Log (Logviewer), Archivziele, Datenschutz (Benutzer-Export, Pseudonymisierung).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, readFileSync } from "node:fs";
import { startApp, setupAdmin, createUser, login, sleep, waitFor } from "../lib/harness.mjs";

let app, admin;
before(async () => {
  app = await startApp();
  mkdirSync(app.dataDir + "/archive-target", { recursive: true });
  admin = await setupAdmin(app);
});
after(async () => app && (await app.stop()));

test("API-LOG-01 Audit-Log enthält Anmeldungen und Fehlversuche", async () => {
  await login(app.base, "admin", "falsch-falsch");
  const r = await admin.get("/api/audit?limit=200");
  assert.equal(r.status, 200, r.text);
  const txt = JSON.stringify(r.json);
  assert.match(txt, /login/i);
  assert.match(txt, /fail|fehl/i, "Fehlversuch fehlt im Audit-Log");
  assert.ok(!txt.includes("falsch-falsch"), "Passwort steht im Audit-Log");
});

test("API-LOG-02 App-Log: Einträge abrufbar, Filter nach Kategorie, keine Passwörter", async () => {
  await admin.post("/api/connections", { id: "", name: "Log-Test", protocol: "ssh", host: "192.0.2.1", port: 22, username: "x", auth_method: "password", password: "Log-Geheim-99", forwards: [], allowed_groups: [] });
  const r = await waitFor(async () => {
    const x = await admin.get("/api/logs?limit=500");
    return x.status === 200 && x.json.entries && x.json.entries.length > 0 && x;
  }, { what: "Einträge im App-Log" });
  const all = JSON.stringify(r.json);
  assert.ok(!all.includes("Log-Geheim-99"), "Verbindungspasswort im App-Log");
  assert.ok(!all.includes("Test-Admin-2026!"), "Admin-Passwort im App-Log");
  const cat = r.json.entries[0].cat;
  const f = await admin.get(`/api/logs?cat=${encodeURIComponent(cat)}&limit=50`);
  assert.equal(f.status, 200);
  assert.ok(f.json.entries.every((e) => e.cat === cat), "Kategorie-Filter wirkt nicht");
});

test("API-LOG-03 Log-Status und Export (Download)", async () => {
  const s = await admin.get("/api/logs/status");
  assert.equal(s.status, 200, s.text);
  const e = await admin.get("/api/logs/export");
  assert.equal(e.status, 200);
  assert.ok(e.text.length > 0);
});

test("API-LOG-04 Archivziele: nur aus LOG_ARCHIVE_DIRS, Pfad-Tricks abgewiesen", async () => {
  const ok = await admin.post("/api/logs/archive", { target: app.dataDir + "/archive-target", before_day: "2000-01-01" });
  assert.equal(ok.status, 200, ok.text);
  for (const target of ["/tmp", "/etc", app.dataDir + "/archive-target/../.."]) {
    const r = await admin.post("/api/logs/archive", { target, before_day: "2000-01-01" });
    assert.equal(r.status, 400, `${target} → ${r.status}`);
  }
  const bad = await admin.post("/api/logs/archive", { target: app.dataDir + "/archive-target", files: ["../../auth.json"] });
  assert.equal(bad.status, 400);
});

test("API-LOG-05 Log-Einstellungen: Grenzen werden übernommen", async () => {
  const s = (await admin.get("/api/logs/status")).json;
  const settings = s.settings || {};
  const r = await admin.put("/api/logs/settings", { ...settings, retention_days: 14, max_mb: 50 });
  assert.equal(r.status, 200, r.text);
  const after = (await admin.get("/api/logs/status")).json.settings;
  assert.equal(after.retention_days, 14);
  assert.equal(after.max_mb, 50);
  // Werte außerhalb der Grenzen (1–30 Tage, 10–1024 MB) werden nicht übernommen
  const bad = await admin.put("/api/logs/settings", { ...after, retention_days: 365, max_mb: 999999 });
  const now = (await admin.get("/api/logs/status")).json.settings;
  assert.ok(bad.status >= 400 || (now.retention_days <= 30 && now.max_mb <= 1024), `Grenzen verletzt: ${JSON.stringify(now)}`);
  assert.equal((await admin.post("/api/logs/maintain", {})).status, 200);
});

test("API-LOG-06 DSGVO-Benutzer-Export: eigene Daten, keine fremden Zugangsdaten", async () => {
  const u = await createUser(admin, "dsgvo", "Dsgvo-Nutzer-2026");
  await u.post("/api/connections", { id: "", name: "Meine Verbindung", protocol: "ssh", host: "192.0.2.7", port: 22, username: "me", auth_method: "password", password: "pw", forwards: [], allowed_groups: [] });
  const r = await u.get("/api/user-export");
  assert.equal(r.status, 200, r.text);
  assert.match(r.text, /dsgvo/);
  assert.match(r.text, /Meine Verbindung/);
  // sichtbare (geteilte) Verbindungen anderer stehen ohne Zugangsdaten drin
  assert.ok(!r.text.includes("Log-Geheim-99"), "Export enthält fremde Passwörter");
  assert.equal(r.json.format, "avpilot-user-export");
  assert.equal(r.json.account.username, "dsgvo");
  assert.ok(!/pbkdf2|password_hash/i.test(r.text), "Passwort-Hash im Export");
});

test("API-LOG-07 Benutzer löschen pseudonymisiert seine Audit-Einträge (Feld user, IP entfernt)", async () => {
  const u = await createUser(admin, "pseudo-user", "Pseudo-Nutzer-2026");
  await u.post("/api/auth/logout", {});
  const own = () => readFileSync(app.dataDir + "/audit.jsonl", "utf8").trim().split("\n").map((l) => JSON.parse(l)).filter((e) => e.user === "pseudo-user");
  assert.ok(own().length > 0, "keine eigenen Audit-Einträge vor dem Löschen");
  assert.equal((await admin.del(`/api/users/${u.user.id}`)).status, 200);
  await sleep(300);
  assert.equal(own().length, 0, "Einträge mit user=pseudo-user nach Löschung");
  const anon = readFileSync(app.dataDir + "/audit.jsonl", "utf8").trim().split("\n").map((l) => JSON.parse(l)).filter((e) => /^anon-[0-9a-f]{16}$/.test(e.user));
  assert.ok(anon.length > 0, "kein Pseudonym anon-… gefunden");
  assert.ok(anon.every((e) => !e.ip), "IP bei pseudonymisierten Einträgen nicht entfernt");
});

test("API-LOG-08 /api/health (Admin) liefert alle Prüfungen mit Details", async () => {
  const r = await admin.get("/api/health");
  assert.equal(r.status, 200, r.text);
  assert.ok(Array.isArray(r.json.checks) && r.json.checks.length >= 5);
});
