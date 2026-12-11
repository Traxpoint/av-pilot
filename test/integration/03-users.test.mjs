// API-USER: Benutzer, Benutzergruppen, Admin-Rechte, Schutzregeln.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, createUser, login } from "../lib/harness.mjs";

let app, admin, techGroup;
before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
});
after(async () => app && (await app.stop()));

test("API-USER-01 Benutzergruppe und Benutzer anlegen, Liste enthält beide", async () => {
  const g = await admin.post("/api/user-groups", { name: "Technik", admin: false });
  assert.equal(g.status, 200, g.text);
  techGroup = g.json;
  assert.ok(techGroup.id);
  const u = await admin.post("/api/users", { username: "techniker", password: "Techniker-2026", groups: [techGroup.id] });
  assert.equal(u.status, 200, u.text);
  const list = await admin.get("/api/users");
  assert.equal(list.status, 200);
  const users = Array.isArray(list.json) ? list.json : list.json.users;
  const t = users.find((x) => x.username === "techniker");
  assert.ok(t, "techniker fehlt in der Liste");
  assert.ok(!JSON.stringify(list.json).includes("Techniker-2026"), "Klartext-Passwort in der Benutzerliste");
  assert.ok(!/pbkdf2|password_hash|"salt"/i.test(JSON.stringify(t)), "Passwort-Hash wird ausgeliefert");
});

test("API-USER-02 Doppelter Benutzername wird abgelehnt", async () => {
  const r = await admin.post("/api/users", { username: "techniker", password: "Anders-2026-x", groups: [] });
  assert.ok(r.status >= 400, `doppelt angelegt (${r.status})`);
});

test("API-USER-03 Nicht-Admin: Admin-Endpunkte werden abgewiesen (401/403)", async () => {
  const u = await createUser(admin, "normalo", "Normalo-2026-x");
  for (const [m, p, b] of [
    ["get", "/api/users"],
    ["post", "/api/users", { username: "x", password: "Xxxxxxxx-2026" }],
    ["get", "/api/user-groups"],
    ["get", "/api/ldap/config"],
    ["get", "/api/audit"],
    ["get", "/api/logs"],
    ["get", "/api/health"],
    ["post", "/api/discovery/scan", { target: "127.0.0.1" }],
    ["post", "/api/devices", { name: "x", host: "127.0.0.1" }],
    ["put", "/api/alerts/config", {}],
    ["get", "/api/mail/smtp"],
    ["post", "/api/archives", {}],
  ]) {
    const r = await u[m](p, b);
    // Die App antwortet hier mit 401 {"error":"not_authorized"} (oder 403); entscheidend ist die Ablehnung
    assert.ok([401, 403].includes(r.status), `${m.toUpperCase()} ${p} → ${r.status}`);
  }
  // die eigene Sitzung bleibt dabei gültig
  assert.equal((await u.get("/api/state")).status, 200);
});

test("API-USER-04 Nicht-Admin darf lesend auf Geräte, Traps und Alarme zugreifen", async () => {
  const l = await login(app.base, "normalo", "Normalo-2026-x");
  const { client } = await import("../lib/harness.mjs");
  const u = client(app.base, l.json.token);
  for (const p of ["/api/devices", "/api/snmp/traps", "/api/alerts", "/api/alerts/summary", "/api/state"]) {
    assert.equal((await u.get(p)).status, 200, p);
  }
});

test("API-USER-05 Letzter Admin kann sich nicht selbst entfernen oder sperren", async () => {
  const me = (await admin.get("/api/users")).json;
  const users = Array.isArray(me) ? me : me.users;
  const a = users.find((x) => x.username === "admin");
  const del = await admin.del(`/api/users/${a.id}`);
  assert.ok(del.status >= 400, `letzter Admin gelöscht (${del.status})`);
  const dis = await admin.put(`/api/users/${a.id}`, { enabled: false });
  assert.ok(dis.status >= 400, `letzter Admin gesperrt (${dis.status})`);
  assert.equal((await admin.get("/api/state")).status, 200);
});

test("API-USER-06 Admin-Gruppe macht Mitglieder zu Admins", async () => {
  const g = await admin.post("/api/user-groups", { name: "Admins2", admin: true });
  const u = await createUser(admin, "zweitadmin", "Zweitadmin-2026", [g.json.id]);
  assert.equal((await u.get("/api/users")).status, 200, "Mitglied der Admin-Gruppe hat keine Admin-Rechte");
});

test("API-USER-07 Admin setzt Passwort zurück: altes ungültig, neues gilt", async () => {
  const u = await createUser(admin, "vergesslich", "Vergesslich-2026");
  const r = await admin.post(`/api/users/${u.user.id}/password`, { new_password: "Neu-Gesetzt-2026" });
  assert.equal(r.status, 200, r.text);
  assert.equal((await login(app.base, "vergesslich", "Vergesslich-2026")).status, 401);
  assert.equal((await login(app.base, "vergesslich", "Neu-Gesetzt-2026")).status, 200);
});

test("API-USER-08 Benutzer löschen: Login nicht mehr möglich", async () => {
  const u = await createUser(admin, "weg", "Weg-Damit-2026");
  assert.equal((await admin.del(`/api/users/${u.user.id}`)).status, 200);
  assert.equal((await login(app.base, "weg", "Weg-Damit-2026")).status, 401);
  assert.equal((await u.get("/api/state")).status, 401, "Sitzung eines gelöschten Benutzers gilt noch");
});

test("API-USER-09 Benutzer ändert eigenes Passwort", async () => {
  const u = await createUser(admin, "selbst", "Selbst-2026-alt");
  const r = await u.post("/api/auth/password", { current_password: "Selbst-2026-alt", new_password: "Selbst-2026-neu" });
  assert.equal(r.status, 200, r.text);
  assert.equal((await login(app.base, "selbst", "Selbst-2026-neu")).status, 200);
});
