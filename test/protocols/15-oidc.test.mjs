// PROTO-OIDC: Single Sign-on mit OpenID Connect (Authorization Code + PKCE) gegen einen Test-IdP.
// Braucht keine Container.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, client } from "../lib/harness.mjs";
import { oidcIdp } from "../lib/oidc-idp.mjs";

let app, admin, idp, adminGroup;
const oidcCfg = (o = {}) => ({ enabled: true, issuer: idp.issuer, client_id: idp.clientId, client_secret: null, scopes: "openid profile email", group_claim: "groups", auto_provision: true, default_groups: [], group_mapping: [], group_mapping_exact: [["av-admins", adminGroup.id]], ...o });
const ALICE = { sub: "alice", preferred_username: "alice", email: "alice@example.com", groups: ["av-admins"] };
before(async () => {
  idp = await oidcIdp();
  app = await startApp();
  admin = await setupAdmin(app);
  adminGroup = (await admin.post("/api/user-groups", { name: "SSO-Admins", admin: true })).json;
  const r = await admin.put("/api/oidc", oidcCfg());
  assert.equal(r.status, 200, r.text);
});
after(async () => {
  if (app) await app.stop();
  if (idp) await idp.close();
});

/** Kompletter Browser-Ablauf ohne Browser: Login-Redirect → IdP → Callback → Token. */
async function ssoLogin({ withCookie = true, at = idp } = {}) {
  const start = await fetch(app.base + "/api/auth/oidc/login", { redirect: "manual" });
  assert.ok([302, 303, 307].includes(start.status), `Redirect erwartet, ist ${start.status}`);
  const loc = new URL(start.headers.get("location"));
  assert.equal(loc.origin, at.issuer);
  // Bindungs-Cookie wie ein Browser zurückgeben (nur Name=Wert)
  const setCookie = start.headers.get("set-cookie") || "";
  assert.match(setCookie, /^avp_oidc_[0-9a-f]+=[0-9a-f]+;.*HttpOnly.*SameSite=Lax/i, "Bindungs-Cookie fehlt: " + setCookie);
  const cookie = withCookie ? { cookie: setCookie.split(";")[0] } : {};
  assert.ok(loc.searchParams.get("code_challenge"), "PKCE fehlt");
  assert.equal(loc.searchParams.get("code_challenge_method"), "S256");
  await fetch(loc); // IdP: Benutzer meldet sich an
  const state = loc.searchParams.get("state");
  // Callback leitet auf die App um (kein Inline-Skript: CSP script-src 'self');
  // der Einmal-Code im Fragment wird wie in app.js gegen das Token getauscht.
  const cb = await fetch(`${app.base}/api/auth/oidc/callback?code=${state}&state=${state}`, { redirect: "manual", headers: cookie });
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
  idp.setUser(ALICE);
});

test("PROTO-OIDC-06 Rückkehr ohne Bindungs-Cookie (anderer Browser) wird abgewiesen", async () => {
  const r = await ssoLogin({ withCookie: false });
  assert.equal(r.status, 401);
  assert.equal(r.token, null, "Anmeldung ohne Bindungs-Cookie");
  // derselbe Ablauf mit Cookie funktioniert weiterhin
  assert.ok((await ssoLogin()).token);
});

test("PROTO-OIDC-07 Gruppenzuordnung vergleicht genau; neue Teilstring-Regeln werden nicht angelegt", async () => {
  // Gruppe enthält den Text "av-admins", ist aber eine andere
  idp.setUser({ sub: "carl", preferred_username: "carl", groups: ["keine-av-admins"] });
  const r = await ssoLogin();
  assert.ok(r.token, r.html.slice(0, 200));
  assert.equal((await client(app.base, r.token).get("/api/auth/status")).json.is_admin, false, "Teiltreffer hat Admin-Rechte vergeben");
  // Eintrag in der alten Liste, den es nie gab → wird als genauer Vergleich gespeichert; leere Einträge entfallen
  const put = await admin.put("/api/oidc", oidcCfg({ group_mapping: [["admins", adminGroup.id], ["", adminGroup.id]], group_mapping_exact: [] }));
  assert.equal(put.status, 200, put.text);
  const cfg = (await admin.get("/api/oidc")).json;
  assert.deepEqual(cfg.group_mapping, []);
  assert.deepEqual(cfg.group_mapping_exact, [["admins", adminGroup.id]]);
  const again = await ssoLogin();
  assert.equal((await client(app.base, again.token).get("/api/auth/status")).json.is_admin, false);
  await admin.put("/api/oidc", oidcCfg());
  idp.setUser(ALICE);
});

test("PROTO-OIDC-08 Gruppen kommen aus dem eingestellten Claim (auch verschachtelt)", async () => {
  // "groups" enthält die Admin-Gruppe, eingestellt ist aber "realm_access.roles"
  await admin.put("/api/oidc", oidcCfg({ group_claim: "realm_access.roles" }));
  idp.setUser({ sub: "dora", preferred_username: "dora", groups: ["av-admins"], realm_access: { roles: ["technik"] } });
  const no = await ssoLogin();
  assert.equal((await client(app.base, no.token).get("/api/auth/status")).json.is_admin, false, "Gruppen aus dem falschen Claim gelesen");
  idp.setUser({ sub: "dora", preferred_username: "dora", groups: [], realm_access: { roles: ["technik", "AV-Admins"] } });
  const yes = await ssoLogin();
  assert.equal((await client(app.base, yes.token).get("/api/auth/status")).json.is_admin, true);
  await admin.put("/api/oidc", oidcCfg());
  idp.setUser(ALICE);
});

test("PROTO-OIDC-09 Schlüsseltausch beim IdP und Wechsel des Ausstellers wirken sofort", async () => {
  assert.ok((await ssoLogin()).token);
  // IdP tauscht seine Signaturschlüssel: nächste Anmeldung lädt sie neu (kein Warten auf den Cache)
  idp.rotateKey();
  const hits = idp.jwksHits();
  const r = await ssoLogin();
  assert.ok(r.token, "Anmeldung nach Schlüsseltausch gescheitert: " + r.html.slice(0, 200));
  assert.equal(idp.jwksHits(), hits + 1);
  // Anderer Aussteller (nennt sich im Token mit "/" am Ende; eingetragen ohne): gilt ab dem Speichern
  const idp2 = await oidcIdp({ issuerSlash: true });
  try {
    idp2.setUser({ sub: "erik", preferred_username: "erik", groups: [] });
    const put = await admin.put("/api/oidc", oidcCfg({ issuer: idp2.issuer }));
    assert.equal(put.status, 200, put.text);
    const e = await ssoLogin({ at: idp2 });
    assert.ok(e.token, "Anmeldung am neuen Aussteller gescheitert: " + e.html.slice(0, 200));
    assert.equal((await client(app.base, e.token).get("/api/auth/status")).json.username, "erik");
  } finally {
    await admin.put("/api/oidc", oidcCfg());
    await idp2.close();
  }
});
