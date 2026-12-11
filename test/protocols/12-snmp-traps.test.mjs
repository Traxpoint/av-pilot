// PROTO-SNMP / PROTO-TRAP: Geräteüberwachung per SNMP v2c/v3 gegen net-snmp-Agenten, Discovery mit
// AV-Erkennung aus sysDescr, Messwerte, Traps vom Gerät (verifiziert/unverifiziert) und Trap-Mail.
import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { startApp, setupAdmin, waitFor, hasCmd } from "../lib/harness.mjs";
import { smtpSink } from "../lib/sinks.mjs";
import { T, needTargets } from "../lib/targets.mjs";

const opt = await needTargets();
let app, admin, danteId, smtp;

/** Trap aus dem SNMP-Container senden (Absender-IP = Geräte-IP). */
function sendTrap(container, community, trapOid = "1.3.6.1.6.3.1.1.5.3", extra = []) {
  execFileSync("docker", ["exec", container, "snmptrap", "-v2c", "-c", community, `${T.gateway}:${app.trapPort}`, "", trapOid, "1.3.6.1.2.1.2.2.1.1.2", "i", "2", ...extra], { stdio: "pipe" });
}

describe("SNMP und Traps gegen net-snmp", { ...opt, skip: opt.skip || (!hasCmd("docker") && "docker fehlt (Traps werden aus dem Container gesendet)") }, () => {
  before(async () => {
    smtp = await smtpSink("0.0.0.0");
    app = await startApp({ traps: true });
    admin = await setupAdmin(app);
  });
  after(async () => {
    if (app) await app.stop();
    if (smtp) await smtp.close();
  });

  test("PROTO-SNMP-01 Gerät mit SNMP v2c: Abfrage up, sysDescr übernommen, Dante/AES67 erkannt", async () => {
    const r = await admin.post("/api/devices", { name: "Stagebox", host: T.snmpDante.host, community: "public", snmp: { enabled: true, version: "v2c", port: 161, poll_interval: 60 }, monitor: { traps: true } });
    danteId = r.json.id;
    const p = await admin.post(`/api/devices/${danteId}/poll`, {});
    assert.equal(p.status, 200, p.text);
    assert.equal(p.json.status.state, "up", JSON.stringify(p.json.status));
    assert.equal(p.json.status.snmp_ok, true);
    assert.match(p.json.sys_descr, /Dante AES67/);
    assert.equal(p.json.sys_name, "stagebox-foh");
    assert.deepEqual([...p.json.standards].sort(), ["aes67", "dante"]);
    assert.equal(p.json.kind_effective, "audio");
  });

  test("PROTO-SNMP-02 SNMP v3 (authPriv SHA/AES): Abfrage erfolgreich, Geheimnisse nicht auslesbar", async () => {
    const r = await admin.post("/api/devices", { name: "Switch v3", host: T.snmpSwitch.host, auth_pass: T.v3.auth, priv_pass: T.v3.priv, snmp: { enabled: true, version: "v3", port: 161, v3_user: T.v3.user, auth: "sha1", privp: "aes", poll_interval: 60 } });
    assert.equal(r.status, 200, r.text);
    const p = await admin.post(`/api/devices/${r.json.id}/poll`, {});
    assert.equal(p.json.status.snmp_ok, true, JSON.stringify(p.json.status));
    assert.equal(p.json.sys_object_id, T.snmpSwitch.objectId);
    const all = (await admin.get("/api/devices")).text;
    assert.ok(!all.includes(T.v3.auth) && !all.includes(T.v3.priv), "v3-Passwörter in /api/devices");
  });

  test("PROTO-SNMP-03 SNMP v3 mit falschem Passwort: snmp_ok=false", async () => {
    const r = await admin.post("/api/devices", { name: "Switch v3 falsch", host: T.snmpSwitch.host, auth_pass: "falsch-falsch", priv_pass: T.v3.priv, snmp: { enabled: true, version: "v3", port: 161, v3_user: T.v3.user, auth: "sha1", privp: "aes" } });
    const p = await admin.post(`/api/devices/${r.json.id}/poll`, {});
    assert.notEqual(p.json.status.snmp_ok, true);
  });

  test("PROTO-SNMP-04 Falsche Community: Gerät nicht per SNMP erreichbar", async () => {
    const r = await admin.post("/api/devices", { name: "Q-SYS falsch", host: T.snmpQsys.host, community: "falsch", snmp: { enabled: true, version: "v2c", port: 161 } });
    const p = await admin.post(`/api/devices/${r.json.id}/poll`, {});
    assert.notEqual(p.json.status.snmp_ok, true);
    assert.equal(p.json.status.state, "down");
  });

  test("PROTO-SNMP-05 Messwerte (HOST-RESOURCES, IF-MIB) und Alarm-Regeln je Gerät", async () => {
    const m = await admin.get(`/api/devices/${danteId}/metrics`);
    assert.equal(m.status, 200, m.text);
    assert.ok(m.json.groups.includes("IF-MIB"), JSON.stringify(m.json.groups));
    assert.ok(m.json.rules.some((x) => x.metric === "down"), "Standard-Regel down fehlt");
  });

  test("PROTO-SNMP-06 Discovery mit SNMP: drei Agenten, Q-SYS und Dante erkannt, bekanntes Gerät verknüpft", async () => {
    const r = await admin.post("/api/discovery/scan", { target: `${T.snmpDante.host.replace(/\.\d+$/, "")}.20-22`, snmp: { enabled: true, version: "v2c", communities: ["falsch", "public"] }, light: false, platforms: false });
    assert.equal(r.status, 200, r.text);
    const by = Object.fromEntries(r.json.hosts.map((h) => [h.host, h]));
    assert.deepEqual([...by[T.snmpDante.host].standards].sort(), ["aes67", "dante"]);
    assert.deepEqual(by[T.snmpQsys.host].standards, ["qsys"]);
    assert.equal(by[T.snmpDante.host].device_id, danteId, "vorhandenes Gerät nicht verknüpft");
    assert.equal(by[T.snmpSwitch.host].snmp.sys.object_id, T.snmpSwitch.objectId);
    assert.equal(by[T.snmpQsys.host].snmp.cred_index, 1, "zweite Community nicht probiert");
    assert.ok(!r.text.includes('"public"'), "Community steht im Scan-Ergebnis");
  });

  test("PROTO-TRAP-01 Trap vom bekannten Gerät mit richtiger Community: verifiziert und zugeordnet", async () => {
    const s = await admin.put("/api/snmp/settings", { accept_unverified_traps: false, trap_community: "avtraps", mail: { enabled: false, recipients: [], only_verified: true, devices: [], match_traps: "", exclude_traps: "", throttle_minutes: 0, max_per_hour: 100 } });
    assert.equal(s.status, 200, s.text);
    sendTrap(T.snmpDante.container, "avtraps");
    const t = await waitFor(async () => (await admin.get("/api/snmp/traps")).json.traps?.find((x) => x.source.startsWith(T.snmpDante.host)), { what: "Trap in der Liste" });
    assert.equal(t.verified, true, JSON.stringify(t));
    assert.equal(t.device_id, danteId);
    assert.equal(t.trap_oid, "1.3.6.1.6.3.1.1.5.3");
    assert.match(t.trap_name || "", /linkDown/i);
  });

  test("PROTO-TRAP-02 Trap mit falscher Community wird verworfen (accept_unverified=false)", async () => {
    await admin.del("/api/snmp/traps");
    sendTrap(T.snmpDante.container, "falsch");
    sendTrap(T.snmpQsys.container, "avtraps", "1.3.6.1.6.3.1.1.5.4");
    await waitFor(async () => (await admin.get("/api/snmp/traps")).json.traps?.some((x) => x.source.startsWith(T.snmpQsys.host)), { what: "Kontroll-Trap" });
    const traps = (await admin.get("/api/snmp/traps")).json.traps;
    assert.ok(!traps.some((x) => x.source.startsWith(T.snmpDante.host)), "Trap mit falscher Community gespeichert");
    const q = traps.find((x) => x.source.startsWith(T.snmpQsys.host));
    assert.equal(q.verified, true, "Kontroll-Trap mit richtiger Community nicht verifiziert");
  });

  test("PROTO-TRAP-03 Trap löst E-Mail an den SMTP-Server aus", async () => {
    const put = await admin.put("/api/mail/smtp", { host: T.gateway, port: smtp.port, security: "none", tls_insecure: false, from: "av-pilot@example.org", username: "", password: "" });
    assert.equal(put.status, 200, put.text);
    await admin.put("/api/snmp/settings", { accept_unverified_traps: false, trap_community: "avtraps", mail: { enabled: true, recipients: ["technik@example.org"], only_verified: true, devices: [], match_traps: "", exclude_traps: "", throttle_minutes: 0, max_per_hour: 100 } });
    sendTrap(T.snmpDante.container, "avtraps");
    const m = await waitFor(() => smtp.mails.find((x) => /technik@example.org/.test(x.to.join())), { timeout: 30000, what: "Trap-Mail" });
    assert.match(m.data, /Stagebox|172\.31\.250\.20/);
    assert.match(m.data, /linkDown|1\.3\.6\.1\.6\.3\.1\.1\.5\.3/);
  });

  test("PROTO-TRAP-04 Trap-Liste für Betrachter lesbar, Löschen nur Admin", async () => {
    const { createUser } = await import("../lib/harness.mjs");
    const v = await createUser(admin, "trapleser", "Trapleser-2026");
    assert.equal((await v.get("/api/snmp/traps")).status, 200);
    assert.ok([401, 403].includes((await v.del("/api/snmp/traps")).status));
  });
});
