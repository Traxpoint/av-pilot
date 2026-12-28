// API-SETUP: Einrichtungsassistent für Admins (v1.82.0) – Rahmenbedingungen, Status je Schritt, Fortschritt.
// API-SETUP-07/08: automatische Portwahl bei Portkonflikten (v1.89.0), Schritt „Ports“.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import dgram from "node:dgram";
import { startApp, setupAdmin, createUser, freePort, freeUdpPort } from "../lib/harness.mjs";

const STEPS = ["welcome", "admins", "backup", "mail", "network", "ports", "devices", "monitoring", "traps", "extras"];
let app, admin, viewer;
before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

const step = (v, id) => v.steps.find((s) => s.id === id);

test("API-SETUP-01 Admin sieht Rahmenbedingungen und alle Schritte, frische Installation offen", async () => {
  const r = await admin.get("/api/setup");
  assert.equal(r.status, 200, r.text);
  assert.deepEqual(r.json.steps.map((s) => s.id), STEPS);
  assert.equal(r.json.facts.device_limit, 500);
  assert.equal(r.json.facts.devices, 0);
  assert.ok(r.json.facts.version, "Version fehlt");
  assert.equal(r.json.progress.dismissed, false);
  for (const id of ["admins", "backup", "mail", "devices", "monitoring"]) assert.equal(step(r.json, id).status, "open", id);
  assert.ok(r.json.open >= 5);
});

test("API-SETUP-02 Nicht-Admins haben keinen Zugriff", async () => {
  assert.ok([401, 403].includes((await viewer.get("/api/setup")).status));
  assert.ok([401, 403].includes((await viewer.put("/api/setup", { dismissed: true })).status));
});

test("API-SETUP-03 Nur Hinweis-Schritte lassen sich von Hand abhaken", async () => {
  const ok = await admin.put("/api/setup", { done: { network: true } });
  assert.equal(ok.status, 200, ok.text);
  assert.ok(ok.json.progress.done.includes("network"));
  assert.equal(step(ok.json, "network").status, "ok");
  assert.equal((await admin.put("/api/setup", { done: { mail: true } })).status, 400);
  const off = await admin.put("/api/setup", { done: { network: false } });
  assert.ok(!off.json.progress.done.includes("network"));
});

test("API-SETUP-04 Erkannte Schritte: zweiter Admin und Gerät ändern den Status", async () => {
  const g = await admin.post("/api/user-groups", { name: "Admins2", admin: true });
  await createUser(admin, "admin2", "Zweiter-Admin-2026", [g.json.id]);
  assert.equal((await admin.post("/api/devices", { name: "Encoder", host: "192.0.2.10" })).status < 300, true);
  const v = (await admin.get("/api/setup")).json;
  assert.equal(v.facts.admins, 2);
  assert.equal(step(v, "admins").status, "partial", "ohne 2FA nur teilweise");
  assert.equal(step(v, "devices").status, "ok");
  assert.equal(step(v, "monitoring").status, "partial");
});

test("API-SETUP-05 Heruntergeladene Sicherung zählt als externe Sicherung", async () => {
  const b = await admin.post("/api/backups", { passphrase: "Sicherung-2026!" });
  assert.equal(b.status, 200, b.text);
  assert.equal(step((await admin.get("/api/setup")).json, "backup").status, "partial");
  const dl = await admin.get(`/api/backups/${b.json.name}`);
  assert.equal(dl.status, 200);
  const v = (await admin.get("/api/setup")).json;
  assert.ok(v.progress.backup_exported_at > 0);
  assert.equal(step(v, "backup").status, "ok");
});

test("API-SETUP-06 Nicht mehr zeigen, Abschließen und Zurücksetzen", async () => {
  let r = await admin.put("/api/setup", { dismissed: true });
  assert.equal(r.json.progress.dismissed, true);
  r = await admin.put("/api/setup", { finished: true });
  assert.ok(r.json.progress.finished_at > 0);
  assert.equal(r.json.progress.finished_by, "admin");
  r = await admin.put("/api/setup", { reset: true });
  assert.equal(r.json.progress.dismissed, false);
  assert.equal(r.json.progress.finished_at ?? null, null);
  assert.ok(r.json.progress.backup_exported_at > 0, "Export-Zeitpunkt bleibt");
  const log = await admin.get("/api/audit?limit=50");
  if (log.status === 200) assert.ok(JSON.stringify(log.json).includes("setup.wizard"));
});

// Fremdes Programm simulieren: TCP- und UDP-Port belegen
async function occupy() {
  const tcpPort = await freePort();
  const srv = net.createServer();
  await new Promise((r) => srv.listen(tcpPort, "0.0.0.0", r));
  const udpPort = await freeUdpPort();
  const sock = dgram.createSocket("udp4");
  await new Promise((r) => sock.bind(udpPort, "0.0.0.0", r));
  return { tcpPort, udpPort, close: () => { srv.close(); sock.close(); } };
}

test("API-SETUP-07 Belegte Ports: AV Pilot weicht aus, Schritt Ports offen bis zur Bestätigung", async () => {
  const busy = await occupy();
  const a = await startApp({ env: { SFTP_SERVER_PORT: String(busy.tcpPort), TFTP_SERVER_PORT: String(busy.udpPort) } });
  try {
    const ad = await setupAdmin(a);
    let v = (await ad.get("/api/setup")).json;
    const p = (id) => v.facts.ports.find((e) => e.svc === id);
    assert.equal(v.facts.ports_auto, true);
    for (const [id, cfg] of [["sftp", busy.tcpPort], ["tftp", busy.udpPort]]) {
      assert.equal(p(id).configured, cfg, id);
      assert.notEqual(p(id).effective, cfg, `${id} muss ausweichen`);
      assert.equal(p(id).reason, "in_use", id);
      assert.equal(p(id).unresolved, false, id);
    }
    assert.equal(p("trap").inactive, true, "Trap-Empfänger aus");
    assert.equal(step(v, "ports").status, "open");
    // Firmware-Server melden den tatsächlichen Port
    const fw = await ad.get("/api/firmware/servers");
    if (fw.status === 200) assert.equal(fw.json.tftp.port, p("tftp").effective);
    // Bestätigen → erledigt
    v = (await ad.put("/api/setup", { done: { ports: true } })).json;
    assert.equal(step(v, "ports").status, "ok");
    assert.ok(v.progress.ports_ack.includes("tftp:"));
  } finally {
    await a.stop();
    busy.close();
  }
});

test("API-SETUP-08 PORT_AUTO=off: eingestellter Port bleibt, Konflikt wird nur gemeldet", async () => {
  const busy = await occupy();
  const a = await startApp({ env: { PORT_AUTO: "off", TFTP_SERVER_PORT: String(busy.udpPort) } });
  try {
    const ad = await setupAdmin(a);
    const v = (await ad.get("/api/setup")).json;
    const e = v.facts.ports.find((x) => x.svc === "tftp");
    assert.equal(v.facts.ports_auto, false);
    assert.equal(e.effective, busy.udpPort);
    assert.equal(e.reason, "in_use");
    assert.equal(e.unresolved, true);
    assert.equal(step(v, "ports").status, "open");
    // freie Ports: keine Anpassung, Weboberfläche auf dem eingestellten Port
    const web = v.facts.ports.find((x) => x.svc === "web");
    assert.equal(web.effective, web.configured);
    assert.equal(web.reason ?? null, null);
  } finally {
    await a.stop();
    busy.close();
  }
});
