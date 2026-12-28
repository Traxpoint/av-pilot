// API-STAT: Statusanzeige (/status), Anzeige-Links und Recht „Alarme quittieren“ (seit v1.65.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, waitFor } from "../lib/harness.mjs";

const DENIED = [401, 403];
let app, admin, viewer, acker, ackGroup;

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  const g = await admin.post("/api/user-groups", { name: "Leitstelle", ack_alerts: true });
  assert.equal(g.status, 200, g.text);
  ackGroup = g.json;
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
  acker = await createUser(admin, "operator", "Operator-2026!", [ackGroup.id]);
  const d = await admin.post("/api/demo/leitstelle/load", { days: 1 });
  assert.equal(d.status, 200, d.text);
});
after(async () => app && (await app.stop()));

const overview = (key) => fetch(app.base + "/api/status/overview", { headers: key ? { "x-display-key": key } : {} });

test("API-STAT-01 Anzeige-Links: nur Admins verwalten, Schlüssel nur als Hash gespeichert, Widerruf wirkt sofort", async () => {
  assert.ok(DENIED.includes((await viewer.get("/api/status/displays")).status), "Nicht-Admin liest Links");
  assert.ok(DENIED.includes((await viewer.post("/api/status/displays", { name: "x" })).status), "Nicht-Admin legt an");
  assert.equal((await admin.post("/api/status/displays", { name: "" })).status, 400);
  assert.equal((await admin.post("/api/status/displays", { name: "Wand", allow: "10.0.0.0/33" })).status, 400);
  const c = await admin.post("/api/status/displays", { name: "Wand links", allow: "127.0.0.1, 10.0.0.0/8", ifaces: [] });
  assert.equal(c.status, 200, c.text);
  const key = c.json.key;
  assert.match(key, /^[0-9a-f]{64}$/);
  assert.equal(c.json.display.allow, "127.0.0.1, 10.0.0.0/8");
  assert.equal((await admin.post("/api/status/displays", { name: "wand LINKS" })).status, 400, "Name doppelt");
  // Datei: nur Hash, kein Schlüssel; Liste ohne Schlüssel
  const file = join(app.dataDir, "status-displays.json");
  const raw = readFileSync(file, "utf8");
  assert.ok(!raw.includes(key), "Schlüssel im Klartext gespeichert");
  assert.equal(statSync(file).mode & 0o077, 0, "Datei nicht 0600");
  const l = await admin.get("/api/status/displays");
  assert.ok(!l.text.includes(key) && !l.text.includes("key_hash"), "Liste verrät Schlüssel/Hash");
  // Benutzen: ohne Sitzung, Zuletzt-benutzt wird vermerkt
  const r = await overview(key);
  assert.equal(r.status, 200);
  const ov = await r.json();
  assert.equal(ov.mode, "display");
  assert.equal(ov.title, "Wand links");
  assert.equal(ov.can_ack, false);
  assert.ok(ov.totals.total >= 40, JSON.stringify(ov.totals));
  const after1 = (await admin.get("/api/status/displays")).json.displays.find((x) => x.id === c.json.display.id);
  assert.ok(after1.last_used && after1.last_ip === "127.0.0.1", JSON.stringify(after1));
  // Adressbeschränkung
  await admin.put(`/api/status/displays/${c.json.display.id}`, { allow: "10.0.0.0/8" });
  const blocked = await overview(key);
  assert.equal(blocked.status, 401);
  assert.equal((await blocked.json()).error, "ip_not_allowed");
  await admin.put(`/api/status/displays/${c.json.display.id}`, { allow: "" });
  assert.equal((await overview(key)).status, 200);
  // Neuer Schlüssel: alter gilt nicht mehr
  const rn = await admin.post(`/api/status/displays/${c.json.display.id}/renew`);
  assert.equal(rn.status, 200, rn.text);
  assert.equal((await overview(key)).status, 401);
  assert.equal((await overview(rn.json.key)).status, 200);
  // Widerruf
  assert.equal((await admin.del(`/api/status/displays/${c.json.display.id}`)).status, 200);
  const gone = await overview(rn.json.key);
  assert.equal(gone.status, 401);
  assert.equal((await gone.json()).error, "invalid_key");
  // Ohne Schlüssel und ohne Sitzung kein Zugang, kaputte Schlüssel ebenso
  assert.equal((await overview(null)).status, 401);
  assert.equal((await overview("abc")).status, 401);
  // Audit
  const audit = readFileSync(join(app.dataDir, "audit.jsonl"), "utf8");
  for (const a of ["display.create", "display.update", "display.renew", "display.delete"]) assert.ok(audit.includes(a), a);
});

test("API-STAT-02 Übersicht je Schnittstelle: Zählung, Filter des Anzeige-Links, Sitzung jeder Rolle", async () => {
  const v = await viewer.get("/api/status/overview");
  assert.equal(v.status, 200, v.text);
  assert.equal(v.json.mode, "session");
  assert.equal(v.json.can_ack, false, "Betrachter darf nicht quittieren");
  const o = await acker.get("/api/status/overview");
  assert.equal(o.json.can_ack, true, "Gruppe mit Quittier-Recht");
  const ov = v.json;
  // Demo „Leitstelle“ verteilt ihre Geräte auf eth0…eth5
  const names = ov.ifaces.map((i) => i.name);
  for (const n of ["eth1", "eth2", "eth3", "eth4", "eth5"]) assert.ok(names.includes(n), `${n} fehlt: ${names}`);
  const sum = ov.ifaces.reduce((a, i) => a + i.devices.total, 0);
  assert.equal(sum, ov.totals.total, "jedes Gerät genau einer Schnittstelle zugeordnet");
  assert.equal(ov.devices.length, ov.totals.total);
  for (const i of ov.ifaces) assert.ok(["ok", "warn", "crit", "idle"].includes(i.level), i.level);
  const e1 = ov.ifaces.find((i) => i.name === "eth1");
  assert.equal(e1.devices.total, 13);
  // Anzeige-Link nur für eth1
  const c = await admin.post("/api/status/displays", { name: "Videowand", ifaces: ["eth1"] });
  const f = await (await overview(c.json.key)).json();
  assert.deepEqual(f.ifaces.map((i) => i.name), ["eth1"]);
  assert.equal(f.devices.length, 13);
  assert.ok(f.alerts.every((a) => a.iface === "eth1"));
  assert.equal((await admin.post("/api/status/displays", { name: "Böse", ifaces: ["eth0;rm"] })).status, 400);
  // Statusseite ist öffentlich erreichbar (die Daten nicht)
  const page = await fetch(app.base + "/status");
  assert.equal(page.status, 200);
  assert.match(await page.text(), /status\.js/);
});

test("API-STAT-03 Recht „Alarme quittieren“: Gruppe statt Admin, Betrachter abgewiesen, Anzeige-Link quittiert nie", async () => {
  // Gruppenrecht im Gruppen-JSON und im Anmeldestatus
  const gl = (await admin.get("/api/user-groups")).json;
  assert.equal(gl.find((g) => g.id === ackGroup.id).ack_alerts, true);
  assert.equal((await acker.get("/api/auth/status")).json.can_ack, true);
  assert.equal((await viewer.get("/api/auth/status")).json.can_ack, false);
  assert.equal((await admin.get("/api/auth/status")).json.can_ack, true);
  // Ein offener Alarm (Demo erzeugt welche)
  let alert;
  await waitFor(async () => {
    const a = await admin.get("/api/alerts?active=1");
    alert = (a.json.alerts || []).find((x) => !x.acked_at && !x.ended);
    return !!alert;
  }, { timeout: 90000, what: "offener Demo-Alarm" });
  assert.equal((await viewer.get("/api/alerts?active=1")).json.read_only, true);
  assert.equal((await acker.get("/api/alerts?active=1")).json.read_only, false);
  assert.ok(DENIED.includes((await viewer.post(`/api/alerts/${alert.id}/ack`)).status), "Betrachter quittiert");
  // Anzeige-Schlüssel ist kein Login
  const c = await admin.post("/api/status/displays", { name: "Flur" });
  const r = await fetch(`${app.base}/api/alerts/${alert.id}/ack`, { method: "POST", headers: { "x-display-key": c.json.key } });
  assert.equal(r.status, 401);
  const ok = await acker.post(`/api/alerts/${alert.id}/ack`);
  assert.equal(ok.status, 200, ok.text);
  const a2 = (await admin.get("/api/alerts?active=1")).json.alerts.find((x) => x.id === alert.id);
  assert.equal(a2.acked_by, "operator");
  // Recht entziehen wirkt sofort
  await admin.put(`/api/user-groups/${ackGroup.id}`, { ack_alerts: false });
  assert.equal((await acker.get("/api/auth/status")).json.can_ack, false);
  assert.equal((await acker.get("/api/status/overview")).json.can_ack, false);
});

test("API-STAT-04 LAN-Namen und VLAN-IDs je Schnittstelle: nur Admins, geprüft, in der Übersicht statt eth…", async () => {
  assert.ok(DENIED.includes((await viewer.put("/api/status/networks/eth1", { name: "X", vlans: "" })).status), "Nicht-Admin benennt");
  assert.equal((await admin.put("/api/status/networks/eth1", { name: "AV-Core", vlans: "4095" })).status, 400);
  assert.equal((await admin.put("/api/status/networks/eth1", { name: "AV-Core", vlans: "30-20" })).status, 400);
  assert.equal((await admin.put("/api/status/networks/eth%2F1", { name: "x", vlans: "" })).status, 400, "Schrägstrich im Namen");
  const r = await admin.put("/api/status/networks/eth1", { name: "  Video-Wand  ", vlans: "20, 10 11-12" });
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.label, "Video-Wand");
  assert.deepEqual(r.json.vlans, [10, 11, 12, 20]);
  // Admin-Liste nennt Name und VLANs, auch für simulierte Demo-Schnittstellen
  const l = (await admin.get("/api/status/displays")).json;
  const e1 = l.interfaces.find((i) => i.name === "eth1");
  assert.ok(e1, "Demo-Schnittstelle eth1 fehlt in der Admin-Liste");
  assert.equal(e1.label, "Video-Wand");
  // Übersicht (Sitzung und Anzeige-Link) liefert label + vlans
  const ov = (await viewer.get("/api/status/overview")).json;
  const t1 = ov.ifaces.find((i) => i.name === "eth1");
  assert.equal(t1.label, "Video-Wand");
  assert.deepEqual(t1.vlans, [10, 11, 12, 20]);
  // eth2 hat den LAN-Namen aus dem Demo-Szenario
  assert.equal(ov.ifaces.find((i) => i.name === "eth2").label, "Arbeitsplätze IPMX");
  // Beides leer = Eintrag entfernt
  assert.equal((await admin.put("/api/status/networks/eth1", { name: "", vlans: "" })).status, 200);
  const ov2 = (await viewer.get("/api/status/overview")).json;
  assert.equal(ov2.ifaces.find((i) => i.name === "eth1").label, "");
  assert.deepEqual(ov2.ifaces.find((i) => i.name === "eth1").vlans, []);
});

test("API-STAT-05 Widgets im Nutzerprofil: speichern, prüfen, zurücksetzen; Übersicht liefert nur angeforderte und erlaubte Widgets", async () => {
  // Ohne eigene Auswahl: Standard (= bisherige Anzeige)
  assert.equal((await viewer.get("/api/auth/status")).json.status_widgets ?? null, null);
  const ov0 = (await viewer.get("/api/status/overview")).json;
  assert.equal(ov0.layout ?? null, null, "ohne Auswahl kein eigenes Layout");
  assert.ok(ov0.allowed.includes("avail") && ov0.allowed.includes("totals"));
  // Ungültige Auswahl wird abgewiesen
  assert.equal((await viewer.put("/api/auth/prefs", { status_widgets: [{ id: "gibtsnicht" }] })).status, 400);
  assert.equal((await viewer.put("/api/auth/prefs", { status_widgets: [{ id: "avail", size: "riesig" }] })).status, 400);
  // Eigene Auswahl speichern (doppelte Einträge fallen weg)
  const mine = [
    { id: "totals", size: "full" },
    { id: "avail", size: "half" },
    { id: "temp", size: "third", tall: true },
    { id: "avail", size: "wide" },
  ];
  const s = await viewer.put("/api/auth/prefs", { status_widgets: mine });
  assert.equal(s.status, 200, s.text);
  const st = (await viewer.get("/api/auth/status")).json.status_widgets;
  assert.deepEqual(st.map((w) => w.id), ["totals", "avail", "temp"]);
  assert.equal(st[2].tall, true);
  assert.equal(st[1].size, "half");
  // Sprache/Farbschema bleiben unberührt, Admin-Profil ebenso
  assert.equal((await admin.get("/api/auth/status")).json.status_widgets ?? null, null);
  // Übersicht: Layout des Nutzers, Widget-Daten auf Anfrage
  const ov = (await viewer.get("/api/status/overview?w=avail,temp,health,quatsch")).json;
  assert.deepEqual(ov.layout.map((w) => w.id), ["totals", "avail", "temp"]);
  assert.equal(ov.is_admin, false);
  assert.ok(ov.widgets.avail, "avail fehlt");
  assert.deepEqual(ov.widgets.avail.periods.map((p) => p.days), [1, 7, 30]);
  assert.ok(ov.widgets.temp, "temp fehlt");
  assert.ok(!ov.widgets.health, "Admin-Widget für Betrachter");
  assert.ok(!ov.widgets.quatsch);
  for (const k of ["health", "peer", "outbox", "certs", "firmware"]) assert.ok(!ov0.allowed.includes(k), `${k} erlaubt`);
  // Admin bekommt Admin-Widgets
  const oa = (await admin.get("/api/status/overview?w=health,outbox,firmware")).json;
  assert.equal(oa.is_admin, true);
  assert.ok(oa.widgets.health && oa.widgets.outbox && oa.widgets.firmware, Object.keys(oa.widgets).join(","));
  // Leere Liste = zurück zum Standard
  assert.equal((await viewer.put("/api/auth/prefs", { status_widgets: [] })).status, 200);
  assert.equal((await viewer.get("/api/auth/status")).json.status_widgets ?? null, null);
  assert.equal((await viewer.get("/api/status/overview")).json.layout ?? null, null);
});

test("API-STAT-06 Widgets je Anzeige-Link: Admin legt fest, Link liefert nur seine Widgets, nie Admin-Widgets ohne Auswahl", async () => {
  const c = await admin.post("/api/status/displays", { name: "Technikraum", widgets: [{ id: "totals", size: "full" }, { id: "traps", size: "half" }, { id: "health", size: "half" }] });
  assert.equal(c.status, 200, c.text);
  // Betriebs-Widgets (nur Admins) fallen am Link weg: er ist ohne Anmeldung sichtbar
  assert.deepEqual(c.json.display.widgets.map((w) => w.id), ["totals", "traps"]);
  assert.equal((await admin.put(`/api/status/displays/${c.json.display.id}`, { widgets: [{ id: "x" }] })).status, 400);
  const f = await (await fetch(app.base + "/api/status/overview?w=traps,health,avail", { headers: { "x-display-key": c.json.key } })).json();
  assert.deepEqual(f.layout.map((w) => w.id), ["totals", "traps"]);
  assert.ok(f.widgets.traps, "traps fehlt");
  assert.ok(!f.widgets.avail, "Widget außerhalb des Link-Layouts geliefert");
  assert.ok(!f.widgets.health, "Admin-Widget über Anzeige-Link");
  // Zurücksetzen: Standard-Layout, keine Zusatz-Widgets
  const r = await admin.put(`/api/status/displays/${c.json.display.id}`, { widgets: [] });
  assert.equal(r.status, 200, r.text);
  const f2 = await (await fetch(app.base + "/api/status/overview?w=traps", { headers: { "x-display-key": c.json.key } })).json();
  assert.equal(f2.layout ?? null, null);
  assert.ok(!f2.widgets?.traps, "Standard-Layout liefert traps");
  // Betrachter darf Link-Widgets nicht ändern
  assert.ok(DENIED.includes((await viewer.put(`/api/status/displays/${c.json.display.id}`, { widgets: [] })).status));
});

test("API-STAT-07 Quittieren prüft das Gerät sofort erneut; Geräteliste und Übersicht zeigen offene Alarme rot/gelb und quittierte blau („ack“), der Zustand bleibt", async () => {
  // Demo neu laden: frische, unquittierte Alarme (API-STAT-03 hat schon quittiert)
  assert.equal((await admin.post("/api/demo/leitstelle/remove")).status, 200);
  const re = await admin.post("/api/demo/leitstelle/load", { days: 1 });
  assert.equal(re.status, 200, re.text);
  // Gerät mit offenem, unquittiertem Alarm (Demo „Leitstelle“)
  let alert;
  await waitFor(async () => {
    const a = await admin.get("/api/alerts?active=1");
    alert = (a.json.alerts || []).find((x) => !x.acked_at && !x.ended);
    return !!alert;
  }, { timeout: 90000, what: "offener Demo-Alarm" });
  const devOf = async () => (await admin.get("/api/devices")).json.devices.find((d) => d.id === alert.device_id);
  const before = await devOf();
  assert.ok(["crit", "warn"].includes(before.alarm.level), `Alarmstufe vor dem Quittieren: ${JSON.stringify(before.alarm)}`);
  assert.ok(before.alarm.unacked >= 1);
  // auch für Betrachter (Gerätebaum, Inventar) sichtbar
  const vd = (await viewer.get("/api/devices")).json.devices.find((d) => d.id === alert.device_id);
  assert.equal(vd.alarm.level, before.alarm.level);
  const t0 = Math.floor(Date.now() / 1000);
  // alle offenen Alarme dieses Geräts quittieren
  const open = (await admin.get(`/api/alerts?active=1&device=${encodeURIComponent(alert.device_id)}`)).json.alerts.filter((x) => !x.acked_at && !x.ended);
  for (const a of open) {
    const r = await admin.post(`/api/alerts/${a.id}/ack`);
    assert.equal(r.status, 200, r.text);
    assert.equal(r.json.rechecked, true, "Gerät nach dem Quittieren erneut geprüft");
  }
  const after = await devOf();
  assert.ok(after.status.checked_at >= t0, "Prüfzeitpunkt nach dem Quittieren");
  const one = (await admin.get(`/api/devices/${encodeURIComponent(alert.device_id)}`)).json.device;
  assert.deepEqual(one.alarm, after.alarm);
  const ov = (await admin.get("/api/status/overview")).json;
  const od = ov.devices.find((d) => d.id === alert.device_id);
  if (after.alarm.crit + after.alarm.warn > 0) {
    // weiter offen, aber quittiert → blau; neuer unquittierter Alarm wäre wieder rot/gelb
    if (after.alarm.unacked === 0) {
      assert.equal(after.alarm.level, "ack");
      assert.equal(od.level, "ack");
    }
  } else {
    // Prüfung hat den Alarm beendet → aktueller Zustand ohne Alarm
    assert.equal(after.alarm.level, "");
  }
  // Zustand (Erreichbarkeit) bleibt unabhängig von der Quittierung
  assert.equal(od.state, after.status.state);
});

test("API-STAT-08 Quittieren mit Vermerk: gespeichert, auf 200 Zeichen gekürzt, in Alarmliste und Übersicht sichtbar; ohne Vermerk bleibt er leer", async () => {
  assert.equal((await admin.post("/api/demo/leitstelle/remove")).status, 200);
  const re = await admin.post("/api/demo/leitstelle/load", { days: 1 });
  assert.equal(re.status, 200, re.text);
  let open = [];
  await waitFor(async () => {
    const a = await admin.get("/api/alerts?active=1");
    open = (a.json.alerts || []).filter((x) => !x.acked_at && !x.ended);
    return open.length >= 1;
  }, { timeout: 90000, what: "offener Demo-Alarm" });
  const a = open[0];
  assert.equal(a.ack_note, undefined, "Vermerk vor dem Quittieren");
  const long = "Techniker ist unterwegs. " + "x".repeat(300);
  const r = await admin.post(`/api/alerts/${a.id}/ack`, { note: `  ${long}  ` });
  assert.equal(r.status, 200, r.text);
  const got = (await admin.get("/api/alerts?limit=200")).json.alerts.find((x) => x.id === a.id);
  assert.ok(got.acked_at > 0);
  assert.equal(got.ack_note.length, 200, "Vermerk auf 200 Zeichen gekürzt");
  assert.ok(got.ack_note.startsWith("Techniker ist unterwegs."), got.ack_note);
  const sb = (await admin.get("/api/status/overview")).json;
  const sa = (sb.alerts || []).find((x) => x.id === a.id);
  if (sa) assert.equal(sa.ack_note, got.ack_note, "Vermerk in der Statusanzeige");
  // Betrachter sehen den Vermerk, dürfen aber nicht quittieren
  const va = (await viewer.get("/api/alerts?limit=200")).json.alerts.find((x) => x.id === a.id);
  assert.equal(va.ack_note, got.ack_note);
  // Ohne Vermerk (leerer Rumpf, leerer Text) bleibt das Feld weg
  if (open[1]) {
    const r2 = await admin.post(`/api/alerts/${open[1].id}/ack`, { note: "   " });
    assert.equal(r2.status, 200, r2.text);
    const g2 = (await admin.get("/api/alerts?limit=200")).json.alerts.find((x) => x.id === open[1].id);
    assert.equal(g2.ack_note, undefined);
  }
});
