// API-DEV: Geräte-Inventar, eigene AV-Standards, Alarme, Monitoring-DB, Mail-/Benachrichtigungs-Einstellungen.
// Läuft ohne echte Geräte; die Gegenstücke mit echten SNMP-Agenten stehen in test/protocols/.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { startApp, setupAdmin, createUser } from "../lib/harness.mjs";

let app, admin, viewer, devId;
before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

const findDev = async (c, id) => (await c.get("/api/devices")).json.devices.find((d) => d.id === id);

test("API-DEV-01 Gerät anlegen: SNMP-Community wird nie zurückgegeben (nur has_*-Flag)", async () => {
  const r = await admin.post("/api/devices", {
    name: "Stagebox", host: "192.0.2.50", group: "Halle 1/FOH", vendor: "Beispiel", model: "SB-32",
    community: "geheim-community", snmp: { enabled: true, version: "v2c", port: 161, poll_interval: 60 },
    monitor: { tcp_port: 22, traps: true }, standards_manual: ["dante"],
  });
  assert.equal(r.status, 200, r.text);
  devId = r.json.id || (r.json.device && r.json.device.id);
  assert.ok(devId, r.text);
  const list = await admin.get("/api/devices");
  assert.ok(!list.text.includes("geheim-community"), "Community in /api/devices");
  const d = await findDev(admin, devId);
  assert.equal(d.has_community, true, JSON.stringify(d));
  // Geheimnis liegt verschlüsselt auf der Platte
  const files = readdirSync(app.dataDir + "/devices");
  for (const f of files) {
    if (f.endsWith(".json")) assert.ok(!readFileSync(app.dataDir + "/devices/" + f, "utf8").includes("geheim-community"), `Klartext in devices/${f}`);
  }
});

test("API-DEV-02 Gerät ändern und Gruppe (Baum) übernehmen", async () => {
  const r = await admin.put(`/api/devices/${devId}`, { name: "Stagebox FOH", group: "Halle 2" });
  assert.equal(r.status, 200, r.text);
  const d = await findDev(admin, devId);
  assert.equal(d.name, "Stagebox FOH");
  assert.equal(d.group, "Halle 2");
  assert.equal(d.has_community, true, "Community ging beim Ändern verloren");
});

test("API-DEV-03 Betrachter (Nicht-Admin): liest Geräte, ohne Geheimnis-Flags, darf nichts ändern", async () => {
  const l = await viewer.get("/api/devices");
  assert.equal(l.status, 200);
  assert.equal(l.json.read_only, true);
  const d = l.json.devices.find((x) => x.id === devId);
  assert.ok(d, "Gerät für Betrachter unsichtbar");
  assert.equal(d.has_community, undefined, "has_community für Betrachter sichtbar");
  for (const [m, p, b] of [["put", `/api/devices/${devId}`, { name: "x" }], ["del", `/api/devices/${devId}`], ["post", `/api/devices/${devId}/poll`, {}], ["put", "/api/snmp/settings", {}], ["post", "/api/monitoring/maintain", { action: "maintain" }]]) {
    const r = await viewer[m](p, b);
    assert.ok([401, 403].includes(r.status), `${m} ${p} → ${r.status}`);
  }
});

test("API-DEV-04 Gerät ohne Host wird abgelehnt", async () => {
  const r = await admin.post("/api/devices", { name: "ohne Host" });
  assert.ok(r.status >= 400);
});

test("API-DEV-05 Sofort-Abfrage eines nicht erreichbaren Geräts meldet down", async () => {
  const r = await admin.post("/api/devices", { name: "Unerreichbar", host: "127.0.0.1", monitor: { tcp_port: 1 } });
  const id = r.json.id || r.json.device.id;
  const p = await admin.post(`/api/devices/${id}/poll`, {});
  assert.equal(p.status, 200, p.text);
  assert.equal(p.json.status.state, "down", JSON.stringify(p.json.status));
  const h = await admin.get(`/api/devices/${id}/history`);
  assert.equal(h.status, 200);
});

test("API-DEV-06 Massenimport (CSV-Übernahme als JSON-Liste)", async () => {
  const items = Array.from({ length: 5 }, (_, i) => ({ name: `Import ${i}`, host: `192.0.2.${100 + i}`, group: "Import" }));
  const r = await admin.post("/api/devices/import", items);
  assert.equal(r.status, 200, r.text);
  const names = (await admin.get("/api/devices")).json.devices.map((d) => d.name);
  for (const it of items) assert.ok(names.includes(it.name), `${it.name} fehlt`);
});

test("API-DEV-07 Gerät löschen", async () => {
  const r = await admin.post("/api/devices", { name: "Löschmich", host: "192.0.2.99" });
  const id = r.json.id || r.json.device.id;
  assert.equal((await admin.del(`/api/devices/${id}`)).status, 200);
  assert.equal(await findDev(admin, id), undefined);
});

test("API-DEV-08 Eigener AV-Standard: anlegen, ändern, Grenzen, löschen", async () => {
  const base = { name: "HausCodec", description: "Test", icon: "", color: "#7c3aed", kind: "", enabled: true, match_all: false, tcp_ports: [9999], mdns_services: [], mac_ouis: [], keywords: ["hauscodec"], sys_object_ids: [], http: [] };
  const c = await admin.post("/api/av/custom", base);
  assert.equal(c.status, 200, c.text);
  const id = c.json.id;
  assert.ok(id);
  const l = await viewer.get("/api/av/custom");
  assert.equal(l.status, 200, "Betrachter darf eigene Standards lesen");
  assert.ok(l.text.includes("HausCodec"));
  assert.ok([401, 403].includes((await viewer.post("/api/av/custom", base)).status), "Betrachter darf anlegen");
  const u = await admin.put(`/api/av/custom/${id}`, { ...base, id, keywords: ["hauscodec", "hc-9"] });
  assert.equal(u.status, 200, u.text);
  for (const bad of [{ ...base, name: "" }, { ...base, name: "Dante" }, { ...base, name: "hauscodec" }, { ...base, name: "Leer", tcp_ports: [], keywords: [] }, { ...base, name: "Viele", tcp_ports: [1, 2, 3, 4, 5, 6, 7, 8, 9] }, { ...base, name: "Stich", keywords: Array(17).fill("k") }, { ...base, name: "Typ", kind: "toaster" }]) {
    const r = await admin.post("/api/av/custom", bad);
    assert.ok(r.status >= 400, `ungültiger Standard angenommen: ${JSON.stringify(bad).slice(0, 90)}`);
  }
  // zu lange Namen werden auf 32 Zeichen gekürzt
  const long = await admin.post("/api/av/custom", { ...base, name: "L".repeat(200) });
  assert.equal(long.status, 200, long.text);
  const saved = long.json.standards.find((x) => x.id === long.json.id);
  assert.ok(saved.name.length <= 32, `Name nicht gekürzt (${saved.name.length})`);
  assert.equal((await admin.del(`/api/av/custom/${long.json.id}`)).status, 200);
  assert.equal((await admin.del(`/api/av/custom/${id}`)).status, 200);
});

test("API-DEV-09 Alarm-Konfiguration lesen und unverändert zurückschreiben", async () => {
  const g = await admin.get("/api/alerts/config");
  assert.equal(g.status, 200, g.text);
  const p = await admin.put("/api/alerts/config", g.json);
  assert.equal(p.status, 200, p.text);
  const s = await admin.get("/api/alerts/summary");
  assert.equal(s.status, 200);
  const a = await admin.get("/api/alerts");
  assert.equal(a.status, 200);
});

test("API-DEV-10 Monitoring-Datenbank: Statistik, Wartung, Integritätsprüfung", async () => {
  const s = await admin.get("/api/monitoring");
  assert.equal(s.status, 200, s.text);
  for (const action of ["maintain", "integrity", "vacuum"]) {
    const r = await admin.post("/api/monitoring/maintain", { action });
    assert.equal(r.status, 200, `${action}: ${r.text}`);
  }
});

test("API-DEV-11 SMTP-Einstellungen: Passwort ist write-only", async () => {
  const put = await admin.put("/api/mail/smtp", { host: "127.0.0.1", port: 2525, security: "none", tls_insecure: false, from: "av-pilot@example.org", username: "user", password: "Smtp-Geheim-77" });
  assert.equal(put.status, 200, put.text);
  const g = await admin.get("/api/mail/smtp");
  assert.equal(g.status, 200);
  assert.ok(!g.text.includes("Smtp-Geheim-77"), "SMTP-Passwort wird zurückgegeben");
  assert.equal(g.json.host, "127.0.0.1");
});

test("API-DEV-12 Trap-Einstellungen und Trap-Liste", async () => {
  const s = await admin.put("/api/snmp/settings", { accept_unverified_traps: false, trap_community: "avtraps", mail: { enabled: false, recipients: ["technik@example.org"], only_verified: true, devices: [], match_traps: "", exclude_traps: "", throttle_minutes: 5, max_per_hour: 20 } });
  assert.equal(s.status, 200, s.text);
  const t = await admin.get("/api/snmp/traps");
  assert.equal(t.status, 200);
  assert.equal((await admin.del("/api/snmp/traps")).status, 200);
});

test("API-DEV-13 Benachrichtigungen (Webhook/Syslog): Einstellungen und Warteschlange", async () => {
  const g = await admin.get("/api/notify");
  assert.equal(g.status, 200, g.text);
  const p = await admin.put("/api/notify", g.json);
  assert.equal(p.status, 200, p.text);
  const o = await admin.get("/api/notify/outbox");
  assert.equal(o.status, 200, o.text);
});

test("API-DEV-14 Netzwerkschnittstellen werden aufgelistet (Multi-LAN)", async () => {
  const r = await admin.get("/api/netifs");
  assert.equal(r.status, 200, r.text);
  assert.ok(JSON.stringify(r.json).includes("127.0.0.1") || JSON.stringify(r.json).includes("lo"), r.text.slice(0, 200));
});

test("API-DEV-15 Discovery: Eingabegrenzen (zu großes Netz, Unsinn, unbekannte Schnittstelle)", async () => {
  for (const body of [{ target: "10.0.0.0/8" }, { target: "kein-ziel" }, { target: "127.0.0.1", interface: "gibtsnicht0" }]) {
    const r = await admin.post("/api/discovery/scan", body);
    assert.equal(r.status, 400, `${JSON.stringify(body)} → ${r.status}`);
  }
});

test("API-DEV-16 Discovery auf 127.0.0.1 findet den eigenen Web-Port", async () => {
  const r = await admin.post("/api/discovery/scan", { target: "127.0.0.1", ports: [app.port], av: false, light: false, platforms: false });
  assert.equal(r.status, 200, r.text);
  assert.ok(r.text.includes(String(app.port)), r.text.slice(0, 300));
});

test("API-DEV-17 Geräteansicht: Einzelgerät und Verfügbarkeitsauswertung (Admin und Betrachter)", async () => {
  const r = await admin.post("/api/devices", { name: "Verfügbarkeit", host: "127.0.0.1", monitor: { tcp_port: 1 } });
  const id = r.json.id || r.json.device.id;
  // eine Abfrage „nicht erreichbar“ → laufender Ausfall
  assert.equal((await admin.post(`/api/devices/${id}/poll`, {})).status, 200);
  const a = await admin.get(`/api/devices/${id}/availability`);
  assert.equal(a.status, 200, a.text);
  assert.equal(a.json.state, "down");
  assert.deepEqual(a.json.periods.map((p) => p.days), [1, 7, 30, 90]);
  assert.equal(a.json.periods[0].availability, 0);
  assert.equal(a.json.outages.length, 1);
  assert.equal(a.json.outages[0].end, null, "Ausfall müsste andauern");
  assert.ok(a.json.outages[0].error, "Ursache fehlt");
  // Einzelgerät: Admin mit Geheimnis-Flags, Betrachter ohne
  const g = await admin.get(`/api/devices/${devId}`);
  assert.equal(g.status, 200, g.text);
  assert.equal(g.json.read_only, false);
  assert.equal(g.json.device.has_community, true);
  const gv = await viewer.get(`/api/devices/${devId}`);
  assert.equal(gv.status, 200);
  assert.equal(gv.json.read_only, true);
  assert.equal(gv.json.device.has_community, undefined, "has_community für Betrachter sichtbar");
  assert.equal((await viewer.get(`/api/devices/${id}/availability`)).status, 200);
  assert.equal((await admin.get("/api/devices/gibt-es-nicht/availability")).status, 404);
  assert.equal((await admin.get("/api/devices/gibt-es-nicht")).status, 404);
});
