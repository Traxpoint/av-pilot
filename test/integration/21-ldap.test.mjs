// API-LDAP: Anmeldung über einen Verzeichnisdienst gegen einen kleinen LDAP-Server
// (test/lib/ldap-sim.mjs, ohne Container): Gruppenzuordnung mit genauem Vergleich,
// unterscheidbare Fehler, StartTLS vor dem Passwort, Testfunktion ohne Passwort-Abfluss.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import tls from "node:tls";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startApp, setupAdmin, login, client, hasCmd, ADMIN_PASSWORD } from "../lib/harness.mjs";
import { ldapSim } from "../lib/ldap-sim.mjs";

const SERVICE_PW = "Dienst-Geheim-2026";
const USERS = {
  "uid=anna,ou=people,dc=test": { password: "Anna-Pw-1", memberOf: ["CN=AV-Admins, OU=Gruppen, DC=test", "cn=licht,ou=gruppen,dc=test"] },
  // "keine-av-admins" enthält den Text "av-admins", ist aber eine andere Gruppe
  "uid=bert,ou=people,dc=test": { password: "Bert-Pw-1", memberOf: ["cn=keine-av-admins,ou=gruppen,dc=test"] },
  "cn=dienst,dc=test": { password: SERVICE_PW, memberOf: [] },
};
let app, admin, sim, adminGroup, lightGroup;
const base = () => ({ enabled: true, server: "127.0.0.1", port: sim.port, ldaps: false, starttls: false, ca_pem: "", auto_provision: true, bind_dn_template: "uid={username},ou=people,dc=test", base_dn: "dc=test", user_filter: "(uid={username})", service_dn: "", service_password: "", default_groups: [], group_mapping: [], group_mapping_exact: [] });

before(async () => {
  sim = await ldapSim(USERS);
  app = await startApp();
  admin = await setupAdmin(app);
  adminGroup = (await admin.post("/api/user-groups", { name: "LDAP-Admins", admin: true })).json;
  lightGroup = (await admin.post("/api/user-groups", { name: "LDAP-Licht" })).json;
});
after(async () => {
  if (app) await app.stop();
  if (sim) await sim.close();
});

test("API-LDAP-01 Gruppenzuordnung vergleicht genau: voller DN oder Gruppenname, keine Teiltreffer", async () => {
  // Zuordnung einmal als Gruppenname, einmal als DN (andere Schreibweise); leere Zeile wird verworfen
  const put = await admin.put("/api/ldap/config", { ...base(), group_mapping_exact: [["av-admins", adminGroup.id], ["CN=Licht,OU=Gruppen,DC=test", lightGroup.id], ["", adminGroup.id]] });
  assert.equal(put.status, 200, put.text);
  const cfg = (await admin.get("/api/ldap/config")).json.config;
  assert.equal(cfg.group_mapping_exact.length, 2, "leere Zuordnung wurde gespeichert");

  const anna = await login(app.base, "anna", "Anna-Pw-1");
  assert.equal(anna.status, 200, anna.text);
  const st = (await client(app.base, anna.json.token).get("/api/auth/status")).json;
  assert.equal(st.is_admin, true, "anna ist Mitglied von AV-Admins");
  const users = (await admin.get("/api/users")).json;
  const a = users.find((u) => u.username === "anna");
  assert.deepEqual([...a.groups].sort(), [adminGroup.id, lightGroup.id].sort());

  const bert = await login(app.base, "bert", "Bert-Pw-1");
  assert.equal(bert.status, 200, bert.text);
  const sb = (await client(app.base, bert.json.token).get("/api/auth/status")).json;
  assert.equal(sb.is_admin, false, "Teiltreffer 'keine-av-admins' hat Admin-Rechte vergeben");
});

test("API-LDAP-02 Neue Teilstring-Zuordnungen lassen sich nicht mehr anlegen", async () => {
  // Ein Eintrag in der alten Liste, den es vorher nicht gab, wird als genauer Vergleich gespeichert
  const put = await admin.put("/api/ldap/config", { ...base(), group_mapping: [["admins", adminGroup.id]], group_mapping_exact: [] });
  assert.equal(put.status, 200, put.text);
  const cfg = (await admin.get("/api/ldap/config")).json.config;
  assert.deepEqual(cfg.group_mapping, []);
  assert.deepEqual(cfg.group_mapping_exact, [["admins", adminGroup.id]]);
  // "admins" ist kein voller Gruppenname von bert → kein Admin
  const bert = await login(app.base, "bert", "Bert-Pw-1");
  const sb = (await client(app.base, bert.json.token).get("/api/auth/status")).json;
  assert.equal(sb.is_admin, false);
});

test("API-LDAP-03 Fehler sind unterscheidbar: falsches Passwort, Server nicht erreichbar, Dienstkonto falsch", async () => {
  await admin.put("/api/ldap/config", base());
  const wrong = await login(app.base, "anna", "falsch");
  assert.equal(wrong.status, 401);
  assert.equal(wrong.json.error, "invalid_credentials");
  // leeres Passwort geht nie an den Server
  const before = sim.seen.length;
  const empty = await login(app.base, "anna", "");
  assert.equal(empty.json.error, "invalid_credentials");
  assert.equal(sim.seen.length, before, "leeres Passwort wurde an den LDAP-Server gesendet");
  // Dienstkonto mit falschem Passwort: Einrichtungsfehler, nicht "Passwort falsch"
  await admin.put("/api/ldap/config", { ...base(), service_dn: "cn=dienst,dc=test", service_password: "stimmt-nicht" });
  const svc = await login(app.base, "anna", "Anna-Pw-1");
  assert.equal(svc.status, 401);
  assert.equal(svc.json.error, "ldap_config");
  // Server nicht erreichbar (geschlossener Port)
  const closed = await new Promise((r) => {
    const s = net.createServer().listen(0, "127.0.0.1", () => {
      const p = s.address().port;
      s.close(() => r(p));
    });
  });
  await admin.put("/api/ldap/config", { ...base(), port: closed });
  const down = await login(app.base, "anna", "Anna-Pw-1");
  assert.equal(down.status, 401);
  assert.equal(down.json.error, "ldap_unavailable");
  // lokale Anmeldung des Admins bleibt davon unberührt
  assert.equal(admin.token.length > 0 && (await admin.get("/api/auth/status")).json.authenticated, true);
});

test("API-LDAP-04 StartTLS: ohne Verschlüsselung geht kein Passwort an den Server", async () => {
  await admin.put("/api/ldap/config", { ...base(), starttls: true });
  const n = sim.seen.length;
  const r = await login(app.base, "anna", "Anna-Pw-1");
  assert.equal(r.status, 401, "Anmeldung trotz abgelehntem StartTLS");
  assert.notEqual(r.json.error, "invalid_credentials");
  const since = sim.seen.slice(n);
  assert.equal(since[0]?.op, "starttls", "StartTLS wurde nicht als Erstes angefragt");
  assert.equal(since.some((e) => e.op === "bind"), false, "Passwort wurde unverschlüsselt gesendet");
  // ungültige Zertifizierungsstelle: verständlicher Einrichtungsfehler in der Testfunktion
  const t = await admin.post("/api/ldap/test", { config: { ...base(), ldaps: true, ca_pem: "kein PEM" } });
  assert.equal(t.json.ok, false);
  assert.equal(t.json.error, "ldap_config");
});

test("API-LDAP-05 Testfunktion sendet das gespeicherte Dienstpasswort nur an den gespeicherten Server", async () => {
  const stored = { ...base(), service_dn: "cn=dienst,dc=test", service_password: SERVICE_PW };
  await admin.put("/api/ldap/config", stored);
  // gleicher Server, Passwortfeld leer (= unverändert): Test nutzt das gespeicherte Passwort
  const ok = await admin.post("/api/ldap/test", { config: { ...stored, service_password: "" } });
  assert.equal(ok.json.ok, true, ok.text);
  // fremder Server, Passwortfeld leer: nichts wird gesendet
  const other = await ldapSim(USERS);
  try {
    const leak = await admin.post("/api/ldap/test", { config: { ...stored, port: other.port, service_password: "" } });
    assert.equal(leak.json.ok, false);
    assert.equal(leak.json.error, "ldap_password_required");
    assert.equal(other.seen.length, 0, "fremder Server hat eine Anfrage erhalten: " + JSON.stringify(other.seen));
    // anderes Dienstkonto am selben Server: ebenfalls erst Passwort eingeben
    const acct = await admin.post("/api/ldap/test", { config: { ...stored, service_dn: "cn=anderes,dc=test", service_password: "" } });
    assert.equal(acct.json.error, "ldap_password_required");
    // mit ausdrücklich eingegebenem Passwort darf der fremde Server getestet werden
    const typed = await admin.post("/api/ldap/test", { config: { ...stored, port: other.port, service_password: SERVICE_PW } });
    assert.equal(typed.json.ok, true, typed.text);
  } finally {
    await other.close();
  }
  // das Dienstpasswort wird nie an die Oberfläche geliefert
  const got = await admin.get("/api/ldap/config");
  assert.equal(got.json.config.service_password, "");
  assert.equal(got.text.includes(SERVICE_PW), false);
});

test("API-LDAP-06 Zuordnungen aus älteren Versionen wirken nach dem Update weiter und sind als alt erkennbar", async () => {
  // Stand wie vor dem Update: Teilstring-Regel "av-admins" in auth.json
  await admin.put("/api/ldap/config", base());
  await app.stop({ keepData: true });
  const file = join(app.dataDir, "auth.json");
  const auth = JSON.parse(readFileSync(file, "utf8"));
  auth.ldap.group_mapping = [["av-admins", adminGroup.id]];
  delete auth.ldap.group_mapping_exact;
  delete auth.ldap.starttls;
  delete auth.ldap.ca_pem;
  writeFileSync(file, JSON.stringify(auth));
  app = await startApp({ dataDir: app.dataDir });
  const l = await login(app.base, "admin", ADMIN_PASSWORD);
  admin = client(app.base, l.json.token);
  // Die alte Regel steht weiter in der alten Liste (die Oberfläche markiert genau diese Liste)
  const cfg = (await admin.get("/api/ldap/config")).json.config;
  assert.deepEqual(cfg.group_mapping, [["av-admins", adminGroup.id]]);
  assert.deepEqual(cfg.group_mapping_exact, []);
  // … und wirkt wie bisher, auch als Teiltreffer (bert: "keine-av-admins")
  const bert = await login(app.base, "bert", "Bert-Pw-1");
  assert.equal((await client(app.base, bert.json.token).get("/api/auth/status")).json.is_admin, true, "alte Regel wirkt nach dem Update nicht mehr");
  // Speichern ohne Änderung erhält sie; Umstellen auf genauen Vergleich nimmt bert die Rechte
  await admin.put("/api/ldap/config", { ...base(), group_mapping: cfg.group_mapping });
  assert.deepEqual((await admin.get("/api/ldap/config")).json.config.group_mapping, [["av-admins", adminGroup.id]]);
  await admin.put("/api/ldap/config", { ...base(), group_mapping: [], group_mapping_exact: [["av-admins", adminGroup.id]] });
  const bert2 = await login(app.base, "bert", "Bert-Pw-1");
  assert.equal((await client(app.base, bert2.json.token).get("/api/auth/status")).json.is_admin, false);
  const anna = await login(app.base, "anna", "Anna-Pw-1");
  assert.equal((await client(app.base, anna.json.token).get("/api/auth/status")).json.is_admin, true);
});

/** Eigene Zertifizierungsstelle + Serverzertifikat für 127.0.0.1 (openssl-CLI). */
function caAndServer(cn) {
  const dir = mkdtempSync(join(tmpdir(), "avtest-ldaps-"));
  const f = (n) => join(dir, n);
  const run = (...a) => execFileSync("openssl", a, { stdio: "ignore" });
  run("req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-keyout", f("ca.key"), "-out", f("ca.pem"), "-days", "2", "-subj", `/CN=${cn}`);
  run("req", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-keyout", f("srv.key"), "-out", f("srv.csr"), "-subj", "/CN=127.0.0.1");
  writeFileSync(f("ext.cnf"), "subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n");
  run("x509", "-req", "-in", f("srv.csr"), "-CA", f("ca.pem"), "-CAkey", f("ca.key"), "-CAcreateserial", "-out", f("srv.pem"), "-days", "2", "-extfile", f("ext.cnf"));
  return { ca: readFileSync(f("ca.pem"), "utf8"), cert: readFileSync(f("srv.pem"), "utf8"), key: readFileSync(f("srv.key"), "utf8") };
}

test("API-LDAP-07 LDAPS mit eigener Zertifizierungsstelle: Anmeldung klappt, fremde CA wird vor dem Passwort abgelehnt", { skip: !hasCmd("openssl") && "openssl fehlt" }, async () => {
  const pki = caAndServer("AVTEST-LDAP-CA");
  const other = caAndServer("AVTEST-FREMDE-CA");
  // TLS-Endpunkt vor dem LDAP-Simulator (wie ein Verzeichnisdienst mit LDAPS auf 636)
  const front = tls.createServer({ cert: pki.cert, key: pki.key }, (c) => {
    const up = net.connect(sim.port, "127.0.0.1");
    c.pipe(up).pipe(c);
    c.on("error", () => up.destroy());
    up.on("error", () => c.destroy());
  });
  front.on("tlsClientError", () => {});
  await new Promise((r) => front.listen(0, "127.0.0.1", r));
  try {
    const ldaps = { ...base(), port: front.address().port, ldaps: true };
    await admin.put("/api/ldap/config", { ...ldaps, ca_pem: pki.ca });
    const ok = await login(app.base, "anna", "Anna-Pw-1");
    assert.equal(ok.status, 200, ok.text);
    const t = await admin.post("/api/ldap/test", { config: { ...ldaps, ca_pem: pki.ca } });
    assert.equal(t.json.ok, true, t.text);
    // Zertifikat einer anderen CA: kein Bind, also kein Passwort an den Server
    await admin.put("/api/ldap/config", { ...ldaps, ca_pem: other.ca });
    const n = sim.seen.length;
    const bad = await login(app.base, "anna", "Anna-Pw-1");
    assert.equal(bad.status, 401);
    assert.notEqual(bad.json.error, "invalid_credentials");
    assert.equal(sim.seen.length, n, "trotz fremder CA hat der Server Anfragen erhalten");
  } finally {
    front.close();
  }
});
