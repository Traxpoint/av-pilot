// PROTO-OIDC: Single Sign-on mit OpenID Connect (Authorization Code + PKCE) gegen einen Test-IdP.
// Braucht keine Container.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, client } from "../lib/harness.mjs";
import { oidcIdp } from "../lib/oidc-idp.mjs";

let app, admin, idp, adminGroup;
before(async () => {
  idp = await oidcIdp();
  app = await startApp();
  admin = await setupAdmin(app);
  adminGroup = (await admin.post("/api/user-groups", { name: "SSO-Admins", admin: true })).json;
  const r = await admin.put("/api/oidc", { enabled: true, issuer: idp.issuer, client_id: idp.clientId, client_secret: null, scopes: "openid profile email", group_claim: "groups", auto_provision: true, default_groups: [], group_mapping: [["av-admins", adminGroup.id]] });
  assert.equal(r.status, 200, r.text);
});
after(async () => {
  if (app) await app.stop();
  if (idp) await idp.close();
});

/** Kompletter Browser-Ablauf ohne Browser: Login-Redirect → IdP → Callback → Token. */
async function ssoLogin() {
  const start = await fetch(app.base + "/api/auth/oidc/login", { redirect: "manual" });
  assert.ok([302, 303, 307].includes(start.status), `Redirect erwartet, ist ${start.status}`);
  const loc = new URL(start.headers.get("location"));
  assert.equal(loc.origin, idp.issuer);
  assert.ok(loc.searchParams.get("code_challenge"), "PKCE fehlt");
  assert.equal(loc.searchParams.get("code_challenge_method"), "S256");
  await fetch(loc); // IdP: Benutzer meldet sich an
  const state = loc.searchParams.get("state");
  // Callback leitet auf die App um (kein Inline-Skript: CSP script-src 'self');
  // der Einmal-Code im Fragment wird wie in app.js gegen das Token getauscht.
  const cb = await fetch(`${app.base}/api/auth/oidc/callback?code=${state}&state=${state}`, { redirect: "manual" });
  const html = await cb.text();
  assert.doesNotMatch(html, /<script/i, "Callback darf kein Inline-Skript enthalten");
  const m = (cb.headers.get("location") || "").match(/#oidc=([0-9a-f]+)$/);
  let token = null;
  if (m) {
    const ex = await fetch(`${app.base}/api/auth/oidc/exchange`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ticket: m[1] }) });
    token = ex.ok ? (await ex.json()).token : null;
    // Einmal-Code ist verbraucht
    const again = await fetch(`${app.base}/api/auth/oidc/exchange`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ticket: m[1] }) });
    assert.equal(again.status, 401, "Einmal-Code zweimal einlösbar");
  }
  return { status: cb.status, token, html: html + " " + (cb.headers.get("location") || "") };
}

test("PROTO-OIDC-01 Login per SSO: Benutzer wird angelegt, Gruppen-Mapping macht ihn zum Admin", async () => {
  const r = await ssoLogin();
  assert.ok(r.token, "kein Token im Callback: " + r.html.slice(0, 200));
  const st = await client(app.base, r.token).get("/api/auth/status");
  assert.equal(st.json.authenticated, true);
  assert.equal(st.json.username, "alice");
  assert.equal(st.json.is_admin, true);
});

test("PROTO-OIDC-02 Tresor eines SSO-Benutzers bleibt über zwei Logins entschlüsselbar", async () => {
  const t1 = (await ssoLogin()).token;
  const c = await client(app.base, t1).post("/api/connections", { id: "", name: "SSO-Verbindung", protocol: "ssh", host: "192.0.2.5", port: 22, username: "x", auth_method: "password", password: "Sso-Geheim-1", forwards: [], allowed_groups: [] });
  assert.equal(c.status, 200, c.text);
  const t2 = (await ssoLogin()).token;
  const st = await client(app.base, t2).get("/api/state");
  const conn = st.json.connections.find((x) => x.id === c.json.id);
  assert.equal(conn.password, "Sso-Geheim-1", "Tresor nach erneutem SSO-Login nicht entschlüsselbar");
});

test("PROTO-OIDC-03 Callback mit unbekanntem state wird abgewiesen", async () => {
  const cb = await fetch(`${app.base}/api/auth/oidc/callback?code=x&state=gefaelscht`, { redirect: "manual" });
  assert.equal(cb.status, 401);
  assert.doesNotMatch(cb.headers.get("location") || "", /#oidc=/, "Einmal-Code trotz gefälschtem state");
});

test("PROTO-OIDC-04 ID-Token mit falscher Signatur oder falscher audience wird abgewiesen", async () => {
  for (const t of ["sig", "aud"]) {
    idp.setTamper(t);
    const r = await ssoLogin();
    assert.equal(r.token, null, `Token trotz manipuliertem ID-Token (${t})`);
  }
  idp.setTamper(null);
});

test("PROTO-OIDC-05 SSO übernimmt kein lokales Konto mit gleichem Namen", async () => {
  await admin.post("/api/users", { username: "bob", password: "Bob-Lokal-2026", groups: [] });
  idp.setUser({ sub: "bob-sso", preferred_username: "bob", email: "bob@example.com", groups: [] });
  const r = await ssoLogin();
  if (r.token) {
    const st = await client(app.base, r.token).get("/api/auth/status");
    assert.notEqual(st.json.username, "bob", "lokales Konto bob per SSO übernommen");
  }
  idp.setUser({ sub: "alice", preferred_username: "alice", email: "alice@example.com", groups: ["av-admins"] });
});
