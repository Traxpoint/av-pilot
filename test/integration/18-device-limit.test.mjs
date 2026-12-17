// API-LIMIT: feste Obergrenze von 500 Geräten im Inventar (v1.73.0, nicht konfigurierbar).
// Eigene Instanz, weil das Inventar hier bis zur Grenze gefüllt wird.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, createUser } from "../lib/harness.mjs";

const MAX = 500;
let app, admin, viewer;
before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

const host = (i) => `10.${Math.floor(i / 250)}.${i % 250}.1`;
const list = async () => (await admin.get("/api/devices")).json;

test("API-LIMIT-01 Geräteliste meldet die feste Obergrenze (Admin und Betrachter)", async () => {
  assert.equal((await list()).device_limit, MAX);
  assert.equal((await viewer.get("/api/devices")).json.device_limit, MAX);
});

test("API-LIMIT-02 Import füllt bis 500, überzählige neue Geräte werden übersprungen", async () => {
  const items = Array.from({ length: MAX + 20 }, (_, i) => ({ name: `L${i}`, host: host(i), group: "Grenze" }));
  const r = await admin.post("/api/devices/import", items);
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.created, MAX);
  assert.equal(r.json.skipped, 20);
  assert.equal(r.json.device_count, MAX);
  assert.equal(r.json.device_limit, MAX);
  assert.equal((await list()).devices.length, MAX);
});

test("API-LIMIT-03 Bei voller Grenze: manuelles Anlegen abgewiesen, bekannte Geräte weiter aktualisierbar", async () => {
  const c = await admin.post("/api/devices", { name: "Zu viel", host: "192.0.2.250" });
  assert.equal(c.status, 400);
  assert.equal(c.json.error, "device_limit");
  // Import: bekanntes Gerät wird aktualisiert, neues übersprungen
  const r = await admin.post("/api/devices/import", [
    { host: host(0), vendor: "Testhersteller" },
    { name: "Neu", host: "192.0.2.251" },
  ]);
  assert.equal(r.status, 200, r.text);
  assert.deepEqual([r.json.created, r.json.updated, r.json.skipped], [0, 1, 1]);
  const d = (await list()).devices.find((x) => x.host === host(0));
  assert.equal(d.vendor, "Testhersteller");
  assert.equal((await list()).devices.length, MAX);
});

test("API-LIMIT-04 Demo-Szenario lädt bei voller Grenze keine Geräte", async () => {
  const r = await admin.post("/api/demo/leitstelle/load", { days: 1 });
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.summary.devices, 0);
  assert.ok(r.json.summary.devices_skipped > 0, JSON.stringify(r.json.summary));
  assert.equal((await list()).devices.length, MAX);
  assert.equal((await admin.post("/api/demo/leitstelle/remove", {})).status, 200);
});

test("API-LIMIT-05 Nach dem Löschen eines Geräts ist wieder genau ein Platz frei", async () => {
  const victim = (await list()).devices[0];
  assert.equal((await admin.del(`/api/devices/${victim.id}`)).status, 200);
  const c = await admin.post("/api/devices", { name: "Wieder Platz", host: "192.0.2.252" });
  assert.equal(c.status, 200, c.text);
  assert.equal((await admin.post("/api/devices", { name: "Wieder zu viel", host: "192.0.2.253" })).status, 400);
  assert.equal((await list()).devices.length, MAX);
});
