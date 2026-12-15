// API-BACKUP: Komplett-Sicherung, Wiederherstellung und automatische Sicherung beim Versionswechsel (seit v1.53.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync } from "node:fs";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, login, client, waitFor, sleep, cargoVersion, ADMIN_PASSWORD } from "../lib/harness.mjs";

const PASS = "Sicherung-2026!";
const DENIED = [401, 403];
const conn = (name) => ({ id: "", name, protocol: "ssh", host: "192.0.2.20", port: 22, username: "root", auth_method: "password", password: "Geheim-" + name, notes: "", post_login: [], forwards: [], allowed_groups: [] });
let app, admin, viewer;

before(async () => {
  app = await startApp();
  mkdirSync(join(app.dataDir, "archive-target"), { recursive: true });
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

const names = async () => (await admin.get("/api/state")).json.connections.map((c) => c.name).sort();

test("API-BACKUP-01 Komplett-Sicherung: nur Admins, Passphrase-Pflicht, verschlüsselt, Download und Kopie auf Archivziel", async () => {
  assert.equal((await admin.post("/api/connections", conn("vorher"))).status, 200);
  assert.ok(DENIED.includes((await viewer.get("/api/backups")).status), "Nicht-Admin sieht Sicherungen");
  assert.ok(DENIED.includes((await viewer.post("/api/backups", { passphrase: PASS })).status), "Nicht-Admin sichert");
  assert.equal((await admin.post("/api/backups", { passphrase: "kurz" })).status, 400, "zu kurze Passphrase");
  const r = await admin.post("/api/backups", { passphrase: PASS, note: "Vor Test" });
  assert.equal(r.status, 200, r.text);
  assert.match(r.json.name, /^avpilot-[\d.]+-\d{8}-\d{6}-manuell-vor-test\.avpbak$/);
  const st = (await admin.get("/api/backups")).json;
  assert.equal(st.version, cargoVersion());
  assert.equal(st.data_version, cargoVersion(), "Datenstand nach dem Start vermerkt");
  const b = st.backups.find((x) => x.name === r.json.name);
  assert.ok(b && b.encrypted && b.kind === "manual" && b.files > 3, JSON.stringify(b));
  assert.ok(!st.backups.some((x) => x.kind === "auto"), "frisches Datenverzeichnis braucht keine automatische Sicherung");
  // Datei auf der Platte: Kopf lesbar, Geheimnisse nicht
  const raw = readFileSync(join(app.dataDir, "backups", r.json.name));
  assert.equal(raw.subarray(0, 17).toString(), "AVPILOT-BACKUP 1\n");
  assert.ok(!raw.includes(Buffer.from("Geheim-vorher")) && !raw.includes(Buffer.from('"users"')), "Klartext in der Sicherung");
  // Download (nur Admins)
  const dl = await fetch(app.base + "/api/backups/" + r.json.name, { headers: { authorization: "Bearer " + admin.token } });
  assert.equal(dl.status, 200);
  assert.equal(Buffer.from(await dl.arrayBuffer()).length, raw.length);
  assert.ok(DENIED.includes((await viewer.get("/api/backups/" + r.json.name)).status));
  assert.equal((await admin.get("/api/backups/..%2Fauth.json")).status, 400);
  // Kopie auf das freigegebene Archivziel (USB/SSD)
  const target = join(app.dataDir, "archive-target");
  assert.equal((await admin.post(`/api/backups/${r.json.name}/copy`, { target: "/etc" })).status, 400, "nicht freigegebenes Ziel");
  const cp = await admin.post(`/api/backups/${r.json.name}/copy`, { target });
  assert.equal(cp.status, 200, cp.text);
  assert.ok(existsSync(join(target, "av-pilot-backups", r.json.name)));
  // Zweite Sicherung enthält das Archivziel nicht (liegt hier im Datenverzeichnis)
  const r2 = await admin.post("/api/backups", { passphrase: PASS, history: false, firmware: false });
  assert.equal(r2.status, 200, r2.text);
  const s2 = readFileSync(join(app.dataDir, "backups", r2.json.name)).length;
  assert.ok(s2 < raw.length * 2 + 4096, "Sicherung enthält Kopie der Sicherung");
  assert.equal((await admin.del("/api/backups/" + r2.json.name)).status, 200);
});

test("API-BACKUP-02 Hochladen prüft das Format; falsche Passphrase startet nichts neu", async () => {
  const bad = await admin.call("PUT", "/api/backups/upload?filename=x.avpbak", new Uint8Array(Buffer.from("kein Backup")), {
    headers: { "content-type": "application/octet-stream" },
  });
  assert.equal(bad.status, 400);
  assert.ok(!readdirSync(join(app.dataDir, "backups")).some((n) => n.startsWith(".upload-")), "Upload-Rest liegt herum");
  const name = (await admin.get("/api/backups")).json.backups.find((x) => x.kind === "manual").name;
  const bytes = readFileSync(join(app.dataDir, "backups", name));
  const up = await admin.call("PUT", "/api/backups/upload?filename=" + encodeURIComponent("neu-" + name), new Uint8Array(bytes), {
    headers: { "content-type": "application/octet-stream" },
  });
  assert.equal(up.status, 200, up.text);
  assert.equal(up.json.name, "neu-" + name);
  assert.equal(up.json.encrypted, true);
  const wrong = await admin.post(`/api/backups/${up.json.name}/restore`, { passphrase: "falsch-falsch" });
  assert.equal(wrong.status, 400);
  assert.match(wrong.json.error, /Passphrase/);
  assert.equal((await admin.post(`/api/backups/${up.json.name}/restore`, {})).status, 400, "ohne Passphrase");
  assert.ok(!existsSync(join(app.dataDir, ".restore-pending.json")));
  assert.equal((await admin.get("/api/backups")).json.backups.filter((x) => x.kind === "pre-restore").length, 0, "Sicherheitskopie trotz Fehler");
  assert.equal((await admin.del("/api/backups/" + up.json.name)).status, 200);
});

test("API-BACKUP-03 Wiederherstellung: alter Stand zurück, Sicherheitskopie, Neustart, neue Anmeldung", async () => {
  const name = (await admin.get("/api/backups")).json.backups.find((x) => x.kind === "manual").name;
  assert.equal((await admin.post("/api/connections", conn("nachher"))).status, 200);
  assert.deepEqual(await names(), ["nachher", "vorher"]);
  const pid = app.proc.pid;
  const r = await admin.post(`/api/backups/${name}/restore`, { passphrase: PASS });
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.restarting, true);
  assert.match(r.json.safety, /vor-wiederherstellung\.avpbak$/);
  // Neustart per exec: gleicher Prozess, kurz nicht erreichbar, dann wieder da
  await waitFor(async () => !(await fetch(app.base + "/healthz").then(() => true, () => false)), { timeout: 15000, what: "Neustart beginnt" });
  await waitFor(async () => (await fetch(app.base + "/healthz").then((x) => x.status, () => 0)) === 200, { timeout: 30000, what: "App wieder da" });
  assert.equal(app.proc.pid, pid);
  assert.equal(app.proc.exitCode, null, "Prozess beendet statt neu gestartet");
  // Sitzungen stammen jetzt aus der Sicherung: neu anmelden
  const l = await login(app.base, "admin", ADMIN_PASSWORD);
  assert.equal(l.status, 200, l.text);
  admin = client(app.base, l.json.token);
  assert.deepEqual(await names(), ["vorher"], "Stand der Sicherung");
  const st = (await admin.get("/api/backups")).json;
  assert.ok(st.last_restore && st.last_restore.ok && st.last_restore.name === name, JSON.stringify(st.last_restore));
  assert.equal(st.backups.filter((x) => x.kind === "pre-restore").length, 1);
  assert.match(app.log, /wiederhergestellt/);
});

test("API-BACKUP-04 Versionswechsel: alter Stand wird vor dem Laden automatisch gesichert", async () => {
  await app.stop({ keepData: true });
  writeFileSync(join(app.dataDir, "app-version.json"), JSON.stringify({ version: "1.52.3", updated_at: 1 }));
  const dir = app.dataDir;
  app = await startApp({ dataDir: dir });
  const l = await login(app.base, "admin", ADMIN_PASSWORD);
  admin = client(app.base, l.json.token);
  const st = (await admin.get("/api/backups")).json;
  const auto = st.backups.filter((x) => x.kind === "auto");
  assert.equal(auto.length, 1, JSON.stringify(st.backups));
  assert.equal(auto[0].app_version, cargoVersion());
  assert.match(auto[0].note, /1\.52\.3/);
  assert.equal(auto[0].encrypted, false);
  assert.equal(st.data_version, cargoVersion());
  assert.match(app.log, /Wartebetrieb: Sicherung vor dem Update läuft/);
  assert.equal((await fetch(app.base + "/api/backups/" + auto[0].name, { headers: { authorization: "Bearer " + admin.token } })).status, 400, "unverschlüsselte Sicherung herunterladbar");
  // Wiederholter Start mit gleicher Version: keine weitere Sicherung
  await app.stop({ keepData: true });
  app = await startApp({ dataDir: dir });
  const l2 = await login(app.base, "admin", ADMIN_PASSWORD);
  const st2 = (await client(app.base, l2.json.token).get("/api/backups")).json;
  assert.equal(st2.backups.filter((x) => x.kind === "auto").length, 1);
  await sleep(10);
});

test("API-BACKUP-05 Sicherung vor dem Update scheitert: Wartebetrieb mit Fehler statt Start oder Neustart", async () => {
  await app.stop({ keepData: true });
  const dir = app.dataDir;
  writeFileSync(join(dir, "app-version.json"), JSON.stringify({ version: "1.52.3", updated_at: 1 }));
  // Sicherungsordner durch eine Datei ersetzen → Sicherung kann nicht geschrieben werden
  renameSync(join(dir, "backups"), join(dir, "backups.weg"));
  writeFileSync(join(dir, "backups"), "kein Ordner");
  app = await startApp({ dataDir: dir, allowStartgate: true });
  const h = await fetch(app.base + "/health");
  assert.equal(h.status, 200, "Lebendprüfung ok – Plattform startet nicht neu");
  assert.equal((await h.json()).phase, "backup-failed");
  const hz = await fetch(app.base + "/healthz");
  assert.equal(hz.status, 503);
  assert.equal((await hz.json()).status, "preparing");
  assert.equal((await fetch(app.base + "/api/auth/status")).status, 503, "keine Anmeldung im Wartebetrieb");
  const lr = await fetch(app.base + "/api/auth/login", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ username: "admin", password: ADMIN_PASSWORD }) });
  assert.equal(lr.status, 503);
  const page = await fetch(app.base + "/");
  assert.equal(page.status, 503);
  assert.match(await page.text(), /Sicherung vor dem Update ist fehlgeschlagen/);
  await sleep(1500);
  assert.equal(app.proc.exitCode, null, "Prozess läuft weiter");
  assert.equal(JSON.parse(readFileSync(join(dir, "app-version.json"), "utf8")).version, "1.52.3", "Datenstand unverändert");
  // Ursache behoben → normaler Start mit Sicherung
  await app.stop({ keepData: true });
  rmSync(join(dir, "backups"));
  renameSync(join(dir, "backups.weg"), join(dir, "backups"));
  app = await startApp({ dataDir: dir });
  const l = await login(app.base, "admin", ADMIN_PASSWORD);
  assert.equal(l.status, 200, l.text);
  admin = client(app.base, l.json.token);
  const st = (await admin.get("/api/backups")).json;
  assert.equal(st.data_version, cargoVersion());
  assert.ok(st.backups.some((x) => x.kind === "auto" && /1\.52\.3/.test(x.note)), JSON.stringify(st.backups));
});
