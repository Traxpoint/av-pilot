// API-AUTH: Anmeldung, erzwungener Passwortwechsel, Sitzungen, Login-Bremse, TOTP, WS-Tickets.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { startApp, client, login, setupAdmin, createUser, totp, ADMIN_PASSWORD, openWs } from "../lib/harness.mjs";

let app;
before(async () => (app = await startApp()));
after(async () => app && (await app.stop()));

test("API-AUTH-01 Standard-Admin admin/password muss Passwort ändern", async () => {
  const r = await login(app.base, "admin", "password");
  assert.equal(r.status, 200);
  assert.equal(r.json.must_change_password, true);
  assert.equal(r.json.is_admin, true);
  const c = client(app.base, r.json.token);
  const s = await c.get("/api/state");
  assert.equal(s.status, 403);
  assert.equal(s.json.error, "password_change_required");
  // erlaubt bleiben Status und Passwortwechsel
  assert.equal((await c.get("/api/auth/status")).status, 200);
});

test("API-AUTH-02 Passwortwechsel: zu kurz/gleich abgelehnt, danach volles Arbeiten", async () => {
  const r = await login(app.base, "admin", "password");
  const c = client(app.base, r.json.token);
  const weak = await c.post("/api/auth/password", { current_password: "password", new_password: "kurz" });
  assert.ok(weak.status >= 400, `schwaches Passwort angenommen (${weak.status})`);
  const same = await c.post("/api/auth/password", { current_password: "password", new_password: "password" });
  assert.ok(same.status >= 400, "gleiches Passwort angenommen");
  const wrong = await c.post("/api/auth/password", { current_password: "falsch", new_password: ADMIN_PASSWORD });
  assert.ok(wrong.status >= 400, "falsches aktuelles Passwort angenommen");
  const ok = await c.post("/api/auth/password", { current_password: "password", new_password: ADMIN_PASSWORD });
  assert.equal(ok.status, 200, ok.text);
  const old = await login(app.base, "admin", "password");
  assert.equal(old.status, 401, "altes Passwort gilt noch");
  const n = await login(app.base, "admin", ADMIN_PASSWORD);
  assert.equal(n.status, 200);
  assert.equal(n.json.must_change_password, false);
  assert.equal((await client(app.base, n.json.token).get("/api/state")).status, 200);
});

test("API-AUTH-03 Falsches Passwort und unbekannter Benutzer: gleiche Antwort (401)", async () => {
  const a = await login(app.base, "admin", "falsch-123");
  const b = await login(app.base, "gibtesnicht", "falsch-123");
  assert.equal(a.status, 401);
  assert.equal(b.status, 401);
  assert.equal(a.json.error, b.json.error, "Fehlermeldung verrät, ob der Benutzer existiert");
});

test("API-AUTH-04 Abmelden macht das Token ungültig", async () => {
  const r = await login(app.base, "admin", ADMIN_PASSWORD);
  const c = client(app.base, r.json.token);
  assert.equal((await c.get("/api/state")).status, 200);
  assert.equal((await c.post("/api/auth/logout", {})).status, 200);
  assert.equal((await c.get("/api/state")).status, 401);
});

test("API-AUTH-05 Login-Bremse: nach 10 Fehlversuchen wird auch das richtige Passwort 60 s abgewiesen", async () => {
  const admin = await setupAdminOrLogin();
  await admin.post("/api/users", { username: "bremse", password: "Bremse-2026-ok", groups: [] });
  for (let i = 0; i < 10; i++) await login(app.base, "bremse", "falsch-" + i);
  const r = await login(app.base, "bremse", "Bremse-2026-ok");
  assert.ok(!r.json.token, "Token trotz Sperre ausgegeben");
  assert.match(r.text, /too_many_attempts/, `erwartet too_many_attempts, ist ${r.status} ${r.text}`);
});

test("API-AUTH-09 IP-Bremse: 20 Fehlversuche mit wechselnden Namen sperren die Adresse", async () => {
  const a2 = await startApp();
  try {
    const adm = await setupAdmin(a2);
    for (let i = 0; i < 20; i++) await login(a2.base, "name" + i, "falsch");
    const r = await login(a2.base, "admin", ADMIN_PASSWORD);
    assert.ok(!r.json.token, "Token trotz IP-Sperre");
    assert.match(r.text, /too_many_attempts/);
    // bestehende Sitzungen bleiben gültig
    assert.equal((await adm.get("/api/state")).status, 200);
  } finally {
    await a2.stop();
  }
});

test("API-AUTH-06 TOTP einrichten: falscher Code abgelehnt, danach Login nur mit Code", async () => {
  const admin = await setupAdminOrLogin();
  const u = await createUser(admin, "totpuser", "Totp-User-2026");
  const b = await u.post("/api/auth/totp/begin", {});
  assert.equal(b.status, 200, b.text);
  assert.match(b.json.url, /^otpauth:\/\/totp\//);
  const bad = await u.post("/api/auth/totp/enable", { code: "000000" });
  assert.ok(bad.status >= 400, "falscher TOTP-Code angenommen");
  const en = await u.post("/api/auth/totp/enable", { code: totp(b.json.secret) });
  assert.equal(en.status, 200, en.text);
  const noCode = await login(app.base, "totpuser", "Totp-User-2026");
  assert.notEqual(noCode.json && noCode.json.token ? "token" : "", "token", "Login ohne TOTP-Code liefert Token");
  const code = totp(b.json.secret);
  const withCode = await login(app.base, "totpuser", "Totp-User-2026", code);
  assert.equal(withCode.status, 200, withCode.text);
  assert.ok(withCode.json.token);
  // derselbe Code ein zweites Mal (mitgelesen): abgelehnt
  const replay = await login(app.base, "totpuser", "Totp-User-2026", code);
  assert.ok(!(replay.json && replay.json.token), "TOTP-Code zweimal verwendbar");
});

test("API-AUTH-07 WS-Einmal-Ticket: ohne Anmeldung keines, Ticket nur einmal gültig", async () => {
  assert.equal((await client(app.base).post("/api/ws/ticket", {})).status, 401);
  const admin = await setupAdminOrLogin();
  // Ohne gültiges Ticket/Token wird der WebSocket abgewiesen
  const url = app.base.replace("http", "ws") + "/ws/terminal?connection_id=nope";
  await assert.rejects(openWs(url), "WS ohne Anmeldung angenommen");
  const t = await admin.post("/api/ws/ticket", {});
  assert.equal(t.status, 200);
  assert.equal(t.json.expires_in, 60);
  assert.match(t.json.ticket, /^[0-9a-f]{64}$/);
});

test("API-AUTH-12 WS-Einmal-Ticket lässt sich nicht gegen ein Sitzungs-Token tauschen", async () => {
  const admin = await setupAdminOrLogin();
  const t = await admin.post("/api/ws/ticket", {});
  assert.equal(t.status, 200);
  const x = await client(app.base).post("/api/auth/oidc/exchange", { ticket: t.json.ticket });
  assert.equal(x.status, 401, x.text);
  assert.equal(x.json?.token, undefined);
});

test("API-AUTH-08 Gesperrter Benutzer kann sich nicht anmelden, bestehende Sitzung endet", async () => {
  const admin = await setupAdminOrLogin();
  const u = await createUser(admin, "gesperrt", "Gesperrt-2026-x");
  const upd = await admin.put(`/api/users/${u.user.id}`, { enabled: false });
  assert.equal(upd.status, 200, upd.text);
  assert.equal((await login(app.base, "gesperrt", "Gesperrt-2026-x")).status, 401);
  assert.equal((await u.get("/api/state")).status, 401, "Sitzung eines gesperrten Benutzers gilt noch");
});

test("API-AUTH-10 Sitzungen: Token nie im Klartext gespeichert, Passwortwechsel beendet andere Sitzungen", async () => {
  const admin = await setupAdminOrLogin();
  const u = await createUser(admin, "zweisitz", "Zwei-Sitzungen-1");
  const other = client(app.base, (await login(app.base, "zweisitz", "Zwei-Sitzungen-1")).json.token);
  const authJson = readFileSync(`${app.dataDir}/auth.json`, "utf8");
  assert.ok(authJson.includes("sha256:"), "Sitzungen nicht gehasht");
  assert.ok(!authJson.includes(other.token || "§"), "Token im Klartext in auth.json");
  const ch = await u.post("/api/auth/password", { current_password: "Zwei-Sitzungen-1", new_password: "Zwei-Sitzungen-2" });
  assert.equal(ch.status, 200, ch.text);
  assert.equal((await u.get("/api/state")).status, 200, "eigene Sitzung muss weiter gelten");
  assert.equal((await other.get("/api/state")).status, 401, "andere Sitzung gilt nach Passwortwechsel noch");
});

test("API-AUTH-11 Richtiges Passwort, falscher TOTP-Code: gleiche Antwort wie falsches Passwort", async () => {
  const admin = await setupAdminOrLogin();
  const u = await createUser(admin, "totp2", "Totp-Zwei-2026");
  const b = await u.post("/api/auth/totp/begin", {});
  assert.equal((await u.post("/api/auth/totp/enable", { code: totp(b.json.secret) })).status, 200);
  const wrongCode = await login(app.base, "totp2", "Totp-Zwei-2026", "000000");
  const wrongPw = await login(app.base, "totp2", "Falsch-Falsch-1", "000000");
  assert.equal(wrongCode.status, 401);
  assert.equal(wrongCode.status, wrongPw.status);
  assert.equal(wrongCode.json.error, wrongPw.json.error, "Antwort verrät, dass das Passwort stimmt");
});

let adminClient;
async function setupAdminOrLogin() {
  if (adminClient) return adminClient;
  const r = await login(app.base, "admin", ADMIN_PASSWORD);
  if (r.status === 200 && !r.json.must_change_password) return (adminClient = client(app.base, r.json.token));
  return (adminClient = await setupAdmin(app));
}

test("API-AUTH-13 Anmeldestatus nennt das Ende der Sitzung (für die Warnung vor dem Ablauf)", async () => {
  const admin = await setupAdminOrLogin();
  const st = (await admin.get("/api/auth/status")).json;
  const now = Math.floor(Date.now() / 1000);
  assert.ok(Number.isInteger(st.session_expires_at), JSON.stringify(st));
  assert.ok(st.session_expires_at > now + 3600 && st.session_expires_at <= now + 8 * 86400, `Ablauf ${st.session_expires_at - now} s`);
  const anon = (await client(app.base).get("/api/auth/status")).json;
  assert.ok(anon.session_expires_at == null, "ohne Anmeldung kein Ablauf");
});
