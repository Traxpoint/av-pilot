// API-DEMO: Demo-Szenarien füllen auch die neueren Funktionen (seit v1.68.0):
// LAN-Namen/VLANs, Anzeige-Link, Quittier-Gruppe, Makros, Firmware mit Installationsprotokoll, Handbücher.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, waitFor } from "../lib/harness.mjs";

let app, admin, viewer;

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

const overview = (key) => fetch(app.base + "/api/status/overview", { headers: key ? { "x-display-key": key } : {} });

test("API-DEMO-01 Laden legt LAN-Namen, Anzeige-Link, Gruppe, Makros, Firmware-Verlauf und Handbücher an", async () => {
  // eigener LAN-Name des Admins bleibt
  assert.equal((await admin.put("/api/status/networks/eth1", { name: "Eigenes Video-LAN", vlans: "7" })).status, 200);
  const r = await admin.post("/api/demo/leitstelle/load", { days: 1 });
  assert.equal(r.status, 200, r.text);
  const s = r.json.summary;
  assert.equal(s.networks, 5, JSON.stringify(s));
  assert.equal(s.ack_group, "Demo Leitstelle · Schichtführung");
  assert.ok(s.macros >= 4 && s.firmware === 3 && s.installs >= 20 && s.manuals === 3, JSON.stringify(s));
  assert.match(s.display.key, /^[0-9a-f]{64}$/);
  // Statusanzeige: Demo-Namen und VLANs, eigener Name unverändert
  const ov = (await viewer.get("/api/status/overview")).json;
  const by = (n) => ov.ifaces.find((i) => i.name === n);
  assert.equal(by("eth0").label, "Netz & Zeit");
  assert.deepEqual(by("eth0").vlans, [10, 99]);
  assert.equal(by("eth1").label, "Eigenes Video-LAN");
  assert.equal(by("eth4").label, "Audio Dante");
  const list = (await admin.get("/api/status/displays")).json;
  assert.equal(list.interfaces.find((i) => i.name === "eth0").demo, true);
  assert.equal(list.interfaces.find((i) => i.name === "eth1").demo, false);
  // Anzeige-Link funktioniert und zeigt nur seine Schnittstellen
  const d = await overview(s.display.key);
  assert.equal(d.status, 200);
  const dj = await d.json();
  assert.equal(dj.title, "Demo Leitstelle · Videowand");
  assert.deepEqual(dj.ifaces.map((i) => i.name).sort(), ["eth1", "eth2", "eth3"]);
  // Gruppe mit Quittier-Recht
  const g = (await admin.get("/api/user-groups")).json.find((x) => x.name === s.ack_group);
  assert.ok(g && g.ack_alerts && !g.admin, JSON.stringify(g));
  // Makros für alle freigegeben
  const m = (await viewer.get("/api/snippets")).json.filter((x) => (x.category || "").startsWith("Demo Leitstelle Nordhafen/"));
  assert.equal(m.length, s.macros);
  assert.ok(m.some((x) => x.kind === "script") && m.some((x) => (x.variables || []).length));
  // Firmware-Ablage + Installationsprotokoll (erledigt, fehlgeschlagen, geplant)
  const fw = (await admin.get("/api/firmware")).json.filter((f) => f.id.startsWith("demo-leitstelle-"));
  assert.equal(fw.length, 3);
  assert.equal(fw.filter((f) => f.is_current).length, 2);
  for (const f of fw) assert.ok(existsSync(join(app.dataDir, "firmware", f.device_type, f.version, f.filename)), f.filename);
  const inst = (await admin.get("/api/firmware/install")).json;
  const jobs = inst.jobs.filter((j) => j.id.startsWith("demo-leitstelle-"));
  for (const st of ["ok", "failed", "scheduled"]) assert.ok(jobs.some((j) => j.status === st), st);
  assert.ok(inst.templates.some((t) => t.id.startsWith("demo-leitstelle-")));
  const failed = jobs.find((j) => j.status === "failed");
  const log = await admin.get(`/api/firmware/install/${failed.id}`);
  assert.equal(log.status, 200, log.text);
  assert.ok(log.json.log.some((l) => l.lvl === "error"));
  // Neue Installation an einem Demo-Gerät: Ablauf wird simuliert, das Gerät nie angesprochen
  const enc = fw.find((f) => f.device_type === "Polaris PV-E400 IPMX");
  const tpl = inst.templates.find((t) => t.id.startsWith("demo-leitstelle-"));
  const plan = await admin.post("/api/firmware/install", { firmware_id: enc.id, device_ids: ["demo-leitstelle-enc3"], template_id: tpl.id });
  assert.equal(plan.status, 200, plan.text);
  const jid = plan.json.jobs[0].id;
  await waitFor(async () => (await admin.get(`/api/firmware/install/${jid}`)).json.status === "ok", { timeout: 60000, what: "simulierte Installation" });
  const done = (await admin.get(`/api/firmware/install/${jid}`)).json;
  assert.ok(done.log.some((l) => l.msg.includes("simuliert")), JSON.stringify(done.log));
  // Handbücher am Demo-Gerät (PDF)
  const man = (await admin.get("/api/manuals?vendor=" + encodeURIComponent("Polaris Vision") + "&model=" + encodeURIComponent("PV-D400 IPMX"))).json.docs;
  assert.equal(man.length, 1);
  assert.equal(man[0].ext, "pdf");
  const file = await admin.get(`/api/manuals/${man[0].id}/file`);
  assert.equal(file.status, 200);
});

test("API-DEMO-02 Entfernen räumt alles wieder ab, eigene Einträge bleiben", async () => {
  const r = await admin.post("/api/demo/leitstelle/remove");
  assert.equal(r.status, 200, r.text);
  const list = (await admin.get("/api/status/displays")).json;
  assert.ok(!list.displays.some((d) => d.id.startsWith("demo-")), "Anzeige-Link bleibt");
  // Demo-LAN-Namen entfernt, eigener bleibt (Schnittstellen ohne Geräte fehlen in der Liste)
  const nets = JSON.parse(readFileSync(join(app.dataDir, "status-displays.json"), "utf8")).networks;
  assert.deepEqual(Object.keys(nets), ["eth1"]);
  assert.equal(nets.eth1.name, "Eigenes Video-LAN");
  assert.ok(!(await admin.get("/api/user-groups")).json.some((g) => g.name.startsWith("Demo Leitstelle")));
  assert.ok(!(await admin.get("/api/snippets")).json.some((x) => (x.category || "").startsWith("Demo Leitstelle")));
  const fw = (await admin.get("/api/firmware")).json;
  assert.ok(!fw.some((f) => f.id.startsWith("demo-")));
  assert.ok(!existsSync(join(app.dataDir, "firmware", "Polaris PV-D400 IPMX")), "Firmware-Ordner bleibt");
  const inst = (await admin.get("/api/firmware/install")).json;
  assert.ok(!inst.jobs.some((j) => j.id.startsWith("demo-")) && !inst.templates.some((t) => t.id.startsWith("demo-")));
  const man = (await admin.get("/api/manuals?vendor=" + encodeURIComponent("Polaris Vision") + "&model=" + encodeURIComponent("PV-D400 IPMX"))).json.docs;
  assert.equal(man.length, 0);
});

test("API-DEMO-03 Alle Szenarien zusammen: jedes Gerät hat ein Netz, keine Namenskonflikte, „Alle entfernen“ räumt ab", async () => {
  const list = (await admin.get("/api/demo")).json.scenarios;
  assert.equal(list.length, 9);
  for (const sc of list) {
    const r = await admin.post(`/api/demo/${sc.id}/load`, { days: 1 });
    assert.equal(r.status, 200, `${sc.id}: ${r.text}`);
    const s = r.json.summary;
    assert.ok(s.networks >= 0 && s.display && s.ack_group && s.firmware >= 1 && s.installs >= 1, `${sc.id}: ${JSON.stringify(s)}`);
  }
  const ov = (await admin.get("/api/status/overview")).json;
  const other = ov.ifaces.find((i) => i.name === "");
  assert.ok(!other || other.devices.total === 0, "Demo-Geräte ohne Netz");
  assert.ok(ov.ifaces.some((i) => i.name === "wlan0" && i.label), "WLAN-Netz fehlt");
  const groups = (await admin.get("/api/user-groups")).json.filter((g) => g.name.startsWith("Demo "));
  assert.equal(groups.length, 9);
  const r = await admin.post("/api/demo/all/remove");
  assert.equal(r.status, 200, r.text);
  assert.ok(!(await admin.get("/api/user-groups")).json.some((g) => g.name.startsWith("Demo ")));
  assert.ok(!(await admin.get("/api/firmware")).json.some((f) => f.id.startsWith("demo-")));
  assert.equal((await admin.get("/api/status/displays")).json.displays.filter((d) => d.id.startsWith("demo-")).length, 0);
});
