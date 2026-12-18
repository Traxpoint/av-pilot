// API-SSHCA: SSH-Zertifizierungsstelle (Schlüsselverwaltung → SSH-CA, CA-Stufe 3, seit v1.75.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, mkdtempSync, existsSync, statSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, hasCmd } from "../lib/harness.mjs";

const DENIED = [401, 403];
let app, admin, viewer, groups;
before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  const g = (await admin.get("/api/user-groups")).json;
  groups = g.groups || g;
  const tech = await admin.post("/api/user-groups", { name: "Techniker", admin: false });
  assert.ok(tech.status < 300, tech.text);
  groups = ((await admin.get("/api/user-groups")).json.groups) || (await admin.get("/api/user-groups")).json;
  const techId = groups.find((x) => x.name === "Techniker").id;
  viewer = await createUser(admin, "anna", "Anna-Passwort-2026", [techId]);
});
after(async () => app && (await app.stop()));

const techId = () => groups.find((x) => x.name === "Techniker").id;
const pubKey = () => {
  const dir = mkdtempSync(join(tmpdir(), "avp-sshca-k-"));
  execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-C", "anna@laptop", "-f", join(dir, "k")]);
  return readFileSync(join(dir, "k.pub"), "utf8");
};

test("API-SSHCA-01 SSH-CA anlegen: nur Admins, Schlüssel 0600, öffentliche Schlüssel und known_hosts-Zeile abrufbar", async () => {
  assert.equal((await fetch(app.base + "/ssh-ca/user_ca.pub")).status, 404, "ohne CA keine Schlüssel");
  const st = await viewer.get("/api/sshca");
  assert.equal(st.status, 200);
  assert.equal(st.json.exists, false);
  assert.equal(st.json.settings, undefined, "Einstellungen nur für Admins");
  assert.ok(DENIED.includes((await viewer.post("/api/sshca", {})).status), "Nicht-Admin legt SSH-CA an");
  const r = await admin.post("/api/sshca", {});
  assert.equal(r.status, 200, r.text);
  assert.match(r.json.user_ca_pub, /^ssh-ed25519 \S+ avpilot-user-ca$/);
  assert.match(r.json.host_ca_fp, /^SHA256:/);
  assert.notEqual(r.json.user_ca_pub, r.json.host_ca_pub);
  assert.equal((await admin.post("/api/sshca", {})).status, 400, "zweite SSH-CA");
  for (const f of ["user_ca", "host_ca"]) {
    const p = join(app.dataDir, "sshca", f);
    assert.ok(existsSync(p));
    assert.equal(statSync(p).mode & 0o777, 0o600, `${f} nicht 0600`);
  }
  assert.equal((await fetch(app.base + "/ssh-ca/user_ca.pub").then((x) => x.text())).trim(), r.json.user_ca_pub);
  assert.match(await fetch(app.base + "/ssh-ca/known_hosts").then((x) => x.text()), /^@cert-authority \* ssh-ed25519 /);
  assert.equal((await fetch(app.base + "/ssh-ca/../auth.json")).status, 404);
  const pub = (await viewer.get("/api/sshca")).json;
  assert.equal(pub.issued, undefined, "Liste nur für Admins");
  assert.deepEqual(pub.me.principals, ["anna"]);
});

test("API-SSHCA-02 Rollen: Principals je Gruppe, Prüfung der Eingaben, nur Admins", async () => {
  const s = (await admin.get("/api/sshca")).json.settings;
  assert.ok(DENIED.includes((await viewer.put("/api/sshca/settings", s)).status));
  const bad = [
    { ...s, roles: [{ group: techId(), principals: ["a b"] }] },
    { ...s, roles: [{ group: "gibt-es-nicht", principals: ["x"] }] },
    { ...s, roles: [{ group: techId(), principals: ["x"], source_address: "10.0.0.0/40" }] },
    { ...s, user_hours: 0 },
    { ...s, conn_minutes: 61 },
  ];
  for (const b of bad) assert.equal((await admin.put("/api/sshca/settings", b)).status, 400, JSON.stringify(b));
  const r = await admin.put("/api/sshca/settings", {
    ...s, user_hours: 4,
    roles: [{ group: techId(), principals: ["admin", " av-ops ", "admin"], source_address: "10.0.0.0/8, 192.168.1.5", force_command: "" }],
  });
  assert.equal(r.status, 200, r.text);
  assert.deepEqual(r.json.settings.roles[0].principals, ["admin", "av-ops"]);
  assert.equal(r.json.settings.roles[0].source_address, "10.0.0.0/8,192.168.1.5");
  const me = (await viewer.get("/api/sshca")).json.me;
  assert.deepEqual(me.principals, ["anna", "admin", "av-ops"]);
  assert.equal(me.source_address, "10.0.0.0/8,192.168.1.5");
});

test("API-SSHCA-03 Eigenes Zertifikat: Principals der Rolle, Höchstdauer, Quell-Adresse, nur öffentliche Schlüssel", { skip: hasCmd("ssh-keygen") ? false : "ssh-keygen fehlt" }, async () => {
  const pk = pubKey();
  assert.equal((await viewer.post("/api/sshca/user-cert", { public_key: "-----BEGIN OPENSSH PRIVATE KEY-----\nxx" })).status, 400);
  assert.equal((await viewer.post("/api/sshca/user-cert", { public_key: "ssh-ed25519 kaputt" })).status, 400);
  const r = await viewer.post("/api/sshca/user-cert", { public_key: pk, hours: 99 });
  assert.equal(r.status, 200, r.text);
  assert.match(r.json.certificate, /^ssh-ed25519-cert-v01@openssh.com /);
  assert.deepEqual(r.json.principals, ["anna", "admin", "av-ops"]);
  assert.ok(r.json.valid_before - Date.now() / 1000 <= 4 * 3600 + 5, "auf user_hours gekappt");
  const dir = mkdtempSync(join(tmpdir(), "avp-sshca-c-"));
  writeFileSync(join(dir, "c.pub"), r.json.certificate);
  const info = execFileSync("ssh-keygen", ["-L", "-f", join(dir, "c.pub")], { encoding: "utf8" });
  assert.match(info, /Type: ssh-ed25519-cert-v01@openssh.com user certificate/);
  assert.match(info, /Key ID: "avpilot:anna:user:\d+"/);
  assert.match(info, /source-address 10\.0\.0\.0\/8,192\.168\.1\.5/);
  const ca = (await viewer.get("/api/sshca")).json.user_ca_fp;
  assert.ok(info.includes(ca.replace(/^SHA256:/, "")), "von der Benutzer-CA signiert");
  // eigene Liste
  const mine = (await viewer.get("/api/sshca")).json.mine;
  assert.equal(mine.length, 1);
  assert.equal(mine[0].serial, r.json.serial);
});

test("API-SSHCA-04 Sperren: nur Admins, nur eigene Zertifikate, Sperrliste öffentlich, Audit", { skip: hasCmd("ssh-keygen") ? false : "ssh-keygen fehlt" }, async () => {
  const pk = pubKey();
  const r = await viewer.post("/api/sshca/user-cert", { public_key: pk });
  assert.ok(DENIED.includes((await viewer.post(`/api/sshca/issued/${r.json.serial}/revoke`, {})).status));
  const rv = await admin.post(`/api/sshca/issued/${r.json.serial}/revoke`, {});
  assert.equal(rv.status, 200, rv.text);
  assert.equal((await admin.post(`/api/sshca/issued/${r.json.serial}/revoke`, {})).status, 400, "doppelt gesperrt");
  const list = await fetch(app.base + "/ssh-ca/revoked_keys").then((x) => x.text());
  assert.ok(list.includes(pk.split(" ")[1]), "Schlüssel fehlt in der Sperrliste");
  assert.ok(!list.includes("anna@laptop"), "Kommentar gehört nicht in die Sperrliste");
  const audit = (await admin.get("/api/audit?limit=100")).text;
  for (const a of ["sshca.create", "sshca.settings", "sshca.user_cert", "sshca.revoke"]) assert.ok(audit.includes(a), a);
});

test("API-SSHCA-05 Zweiter Faktor verlangt: ohne TOTP kein Zertifikat; Löschen nur Admins, Einstellungen bleiben", { skip: hasCmd("ssh-keygen") ? false : "ssh-keygen fehlt" }, async () => {
  const s = (await admin.get("/api/sshca")).json.settings;
  assert.equal((await admin.put("/api/sshca/settings", { ...s, require_mfa: true })).status, 200);
  const r = await viewer.post("/api/sshca/user-cert", { public_key: pubKey() });
  assert.equal(r.status, 403);
  assert.equal(r.json.error, "mfa_required");
  assert.equal((await viewer.get("/api/sshca")).json.me.mfa_ok, false);
  assert.ok(DENIED.includes((await viewer.del("/api/sshca")).status));
  const d = await admin.del("/api/sshca");
  assert.equal(d.status, 200, d.text);
  assert.equal(d.json.exists, false);
  assert.equal(d.json.settings.require_mfa, true);
  assert.ok(!existsSync(join(app.dataDir, "sshca", "user_ca")));
  assert.equal((await fetch(app.base + "/ssh-ca/user_ca.pub")).status, 404);
});
