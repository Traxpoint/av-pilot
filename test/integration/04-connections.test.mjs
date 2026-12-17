// API-CONN: Verbindungen, Ordner, Rechte, Tresor, Schlüssel, Snippets, Export und Archive.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { startApp, setupAdmin, createUser } from "../lib/harness.mjs";

let app, admin, bob, carol, grpBob, connId, folderId;
const SECRET = "Geheim-Verbindung-4711";
const conn = (o = {}) => ({ id: "", name: "Testgerät", protocol: "ssh", host: "192.0.2.10", port: 22, username: "root", auth_method: "password", password: SECRET, notes: "", post_login: [], forwards: [], allowed_groups: [], ...o });

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  grpBob = (await admin.post("/api/user-groups", { name: "Team-Bob", admin: false })).json;
  bob = await createUser(admin, "bob", "Bob-Passwort-2026", [grpBob.id]);
  carol = await createUser(admin, "carol", "Carol-Passwort-2026");
});
after(async () => app && (await app.stop()));

test("API-CONN-01 Ordner anlegen, umbenennen", async () => {
  const g = await admin.post("/api/groups", { name: "Halle 1", color: "#2563eb" });
  assert.equal(g.status, 200, g.text);
  folderId = g.json.id;
  const u = await admin.put(`/api/groups/${folderId}`, { ...g.json, name: "Halle 1 (neu)" });
  assert.equal(u.status, 200, u.text);
  const st = await admin.get("/api/state");
  assert.ok(st.json.groups.some((x) => x.name === "Halle 1 (neu)"));
});

test("API-CONN-02 Verbindung anlegen: Passwort liegt verschlüsselt im Tresor, nie im Klartext auf der Platte", async () => {
  const r = await admin.post("/api/connections", conn({ group_id: folderId }));
  assert.equal(r.status, 200, r.text);
  connId = r.json.id;
  assert.ok(connId);
  const st = await admin.get("/api/state");
  const c = st.json.connections.find((x) => x.id === connId);
  assert.ok(c, "Verbindung fehlt in /api/state");
  // der Besitzer selbst bekommt seine Zugangsdaten (zum Bearbeiten) aus dem entsperrten Tresor
  const store = readFileSync(app.dataDir + "/store.json", "utf8");
  assert.ok(!store.includes(SECRET), "Passwort im Klartext in store.json");
  // Tresor-Datei des Besitzers ist verschlüsselt
  const vaults = existsSync(app.dataDir + "/vaults") ? readdirSync(app.dataDir + "/vaults") : [];
  for (const f of vaults) assert.ok(!readFileSync(app.dataDir + "/vaults/" + f, "utf8").includes(SECRET), `Klartext in vaults/${f}`);
});

test("API-CONN-03 Alle vier Protokolle werden angenommen", async () => {
  for (const [protocol, port] of [["telnet", 23], ["rdp", 3389], ["vnc", 5900]]) {
    const r = await admin.post("/api/connections", conn({ name: "P-" + protocol, protocol, port }));
    assert.equal(r.status, 200, `${protocol}: ${r.text}`);
    assert.equal(r.json.protocol, protocol);
  }
});

test("API-CONN-04 Ungültige Eingaben werden abgelehnt", async () => {
  for (const bad of [conn({ name: "" }), conn({ host: "" }), conn({ port: 0 }), conn({ username: "" }), conn({ auth_method: "key", key_id: null })]) {
    const r = await admin.post("/api/connections", bad);
    assert.ok(r.status >= 400, `angenommen: ${JSON.stringify(bad).slice(0, 80)} → ${r.status}`);
  }
});

test("API-CONN-05 Verbindung bearbeiten (Besitzer) und Fremdzugriff (404 statt 403)", async () => {
  const st = (await admin.get("/api/state")).json.connections.find((x) => x.id === connId);
  const upd = await admin.put(`/api/connections/${connId}`, { ...st, name: "Testgerät neu", password: null });
  assert.equal(upd.status, 200, upd.text);
  // Bob sieht Admin-Verbindungen nur mit passender Gruppe; ändern darf er sie nie
  const bobUpd = await bob.put(`/api/connections/${connId}`, { ...st, name: "gekapert" });
  assert.ok([401, 403, 404].includes(bobUpd.status), `Bob konnte fremde Verbindung ändern (${bobUpd.status})`);
  const bobDel = await bob.del(`/api/connections/${connId}`);
  assert.ok([401, 403, 404].includes(bobDel.status), `Bob konnte fremde Verbindung löschen (${bobDel.status})`);
  const still = (await admin.get("/api/state")).json.connections.find((x) => x.id === connId);
  assert.equal(still.name, "Testgerät neu");
});

test("API-CONN-06 Zugangsdaten fremder Verbindungen sind nie sichtbar", async () => {
  const r = await bob.post("/api/connections", conn({ name: "Bobs Gerät", password: "Bob-Geheim-1" }));
  assert.equal(r.status, 200, r.text);
  // ohne allowed_groups ist die Verbindung für alle sichtbar, ihre Zugangsdaten aber nur für Bob
  for (const who of [carol, admin]) {
    const s = await who.get("/api/state");
    assert.ok(!s.text.includes("Bob-Geheim-1"), "Bobs Passwort für andere sichtbar");
  }
  assert.ok((await bob.get("/api/state")).json.connections.some((c) => c.name === "Bobs Gerät"));
  const ex = await carol.get("/api/export?secrets=1");
  assert.ok(!ex.text.includes("Bob-Geheim-1"), "Bobs Passwort in Carols Export mit Zugangsdaten");
});

test("API-CONN-07 allowed_groups: Admin-Verbindung nur für eine Benutzergruppe", async () => {
  const r = await admin.post("/api/connections", conn({ name: "Nur Team-Bob", allowed_groups: [grpBob.id], owner: null }));
  assert.equal(r.status, 200, r.text);
  const sb = (await bob.get("/api/state")).json.connections.map((c) => c.name);
  const sc = (await carol.get("/api/state")).json.connections.map((c) => c.name);
  assert.ok(sb.includes("Nur Team-Bob"), "Bob (Team-Bob) sieht die Verbindung nicht");
  assert.ok(!sc.includes("Nur Team-Bob"), "Carol sieht gruppenbeschränkte Verbindung");
  // direkter Zugriff liefert 404 (Existenz wird nicht verraten)
  const direct = await carol.get(`/api/connections/${r.json.id}/hostkey`);
  assert.equal(direct.status, 404, `Carol: ${direct.status}`);
  // Nicht-Admins dürfen allowed_groups nicht setzen/ändern
  const own = await carol.post("/api/connections", conn({ name: "Carol-Versuch", allowed_groups: [grpBob.id] }));
  if (own.status === 200) assert.deepEqual(own.json.allowed_groups, [], "Nicht-Admin konnte allowed_groups setzen");
});

test("API-CONN-08 SSH-Schlüssel erzeugen (ed25519) und löschen", async () => {
  const r = await admin.post("/api/keys/generate", { name: "Testschlüssel", key_type: "ed25519" });
  assert.equal(r.status, 200, r.text);
  const id = r.json.id;
  assert.match(r.json.public_key || JSON.stringify(r.json), /ssh-ed25519 /);
  assert.ok(!JSON.stringify(r.json).includes("PRIVATE KEY"), "privater Schlüssel in der Antwort");
  const st = await admin.get("/api/state");
  assert.ok(st.json.keys.some((k) => k.id === id));
  assert.ok(!st.text.includes("PRIVATE KEY"), "privater Schlüssel in /api/state");
  assert.equal((await admin.del(`/api/keys/${id}`)).status, 200);
  assert.ok(!(await admin.get("/api/state")).json.keys.some((k) => k.id === id));
  // fremde Benutzer sehen den Schlüssel nicht
  const k2 = await admin.post("/api/keys/generate", { name: "Admin-Key", key_type: "ed25519" });
  assert.ok(!(await bob.get("/api/state")).json.keys.some((k) => k.id === k2.json.id), "Bob sieht Admin-Schlüssel");
  assert.ok([401, 403, 404].includes((await bob.del(`/api/keys/${k2.json.id}`)).status), "Bob kann Admin-Schlüssel löschen");
});

test("API-CONN-09 Snippets anlegen, ändern, löschen", async () => {
  const r = await admin.post("/api/snippets", { id: "", name: "Uptime", commands: ["uptime"] });
  assert.equal(r.status, 200, r.text);
  const id = r.json.id;
  const u = await admin.put(`/api/snippets/${id}`, { ...r.json, commands: ["uptime", "df -h"] });
  assert.equal(u.status, 200, u.text);
  const l = await admin.get("/api/snippets");
  assert.ok(JSON.stringify(l.json).includes("df -h"));
  assert.equal((await admin.del(`/api/snippets/${id}`)).status, 200);
  const bad = await admin.post("/api/snippets", { id: "", name: "", commands: [] });
  assert.ok(bad.status >= 400);
});

test("API-CONN-10 Export ohne Zugangsdaten enthält keine Passwörter", async () => {
  const r = await admin.get("/api/export");
  assert.equal(r.status, 200);
  assert.ok(r.text.includes("Testgerät neu"));
  assert.ok(!r.text.includes(SECRET), "Passwort im Export ohne Zugangsdaten");
  assert.ok(!r.text.includes("PRIVATE KEY"), "privater Schlüssel im Export ohne Zugangsdaten");
});

test("API-CONN-11 Archiv anlegen (verschlüsselt), auflisten, wiederherstellen", async () => {
  const c = await admin.post("/api/archives", { name: "testarchiv", passphrase: "Archiv-Passphrase-2026" });
  assert.equal(c.status, 200, c.text);
  const name = c.json.name;
  const l = await admin.get("/api/archives");
  assert.ok(JSON.stringify(l.json).includes(name), "Archiv fehlt in der Liste");
  const raw = readFileSync(`${app.dataDir}/archives/${name}`, "utf8");
  assert.ok(!raw.includes("Testgerät neu"), "verschlüsseltes Archiv enthält Klartext");
  // Verbindung löschen, dann aus Archiv wiederherstellen
  assert.equal((await admin.del(`/api/connections/${connId}`)).status, 200);
  const wrong = await admin.post(`/api/archives/${encodeURIComponent(name)}/restore`, { mode: "merge", passphrase: "falsch" });
  assert.ok(wrong.status >= 400, "Wiederherstellung mit falscher Passphrase");
  const ok = await admin.post(`/api/archives/${encodeURIComponent(name)}/restore`, { mode: "merge", passphrase: "Archiv-Passphrase-2026" });
  assert.equal(ok.status, 200, ok.text);
  assert.ok((await admin.get("/api/state")).json.connections.some((x) => x.id === connId), "Verbindung nicht wiederhergestellt");
  assert.equal((await admin.del(`/api/archives/${encodeURIComponent(name)}`)).status, 200);
});

test("API-CONN-15 Archiv ohne oder mit zu kurzer Passphrase wird abgelehnt", async () => {
  for (const passphrase of [undefined, "", "kurz"]) {
    const r = await admin.post("/api/archives", { name: "ohnepass", passphrase });
    assert.equal(r.status, 400, `Archiv ohne gültige Passphrase angelegt: ${r.text}`);
  }
  assert.ok(!existsSync(`${app.dataDir}/archives/ohnepass.json`), "unverschlüsseltes Archiv auf der Platte");
});

test("API-CONN-16 Schnittstelle (bind_device): nur vorhandene, gültige Namen", async () => {
  const bad = await bob.post("/api/connections", conn({ name: "Bind falsch", bind_device: "gibtsnicht9" }));
  assert.equal(bad.status, 400, bad.text);
  const inj = await bob.post("/api/connections", conn({ name: "Bind Name", bind_device: "eth0;reboot" }));
  assert.equal(inj.status, 400, inj.text);
  const ifs = (await bob.get("/api/netifs")).json;
  assert.ok(Array.isArray(ifs) && ifs.length > 0, "keine Schnittstellen gemeldet");
  const ok = await bob.post("/api/connections", conn({ name: "Bind ok", bind_device: ifs[0].name }));
  assert.equal(ok.status, 200, ok.text);
  assert.equal(ok.json.bind_device, ifs[0].name);
  assert.equal((await bob.del(`/api/connections/${ok.json.id}`)).status, 200);
});

test("API-CONN-12 Archiv-Namen mit Pfadanteilen werden abgewiesen", async () => {
  for (const n of ["../auth.json", "..%2Fauth.json", "x/../../auth.json"]) {
    const r = await admin.post(`/api/archives/${n}/restore`, { mode: "merge" });
    assert.ok(r.status >= 400, `${n} → ${r.status}`);
  }
  assert.ok(existsSync(app.dataDir + "/auth.json"));
});

test("API-CONN-13 Ordner löschen", async () => {
  const g = await admin.post("/api/groups", { name: "Weg", color: "#000000" });
  assert.equal((await admin.del(`/api/groups/${g.json.id}`)).status, 200);
  assert.ok(!(await admin.get("/api/state")).json.groups.some((x) => x.id === g.json.id));
});

test("API-CONN-14 Ordner-Rechte: fremde Ordner weder umbenennen noch löschen", async () => {
  const adminFolder = (await admin.post("/api/groups", { name: "Admin-Ordner" })).json;
  for (const r of [await bob.put(`/api/groups/${adminFolder.id}`, { name: "gekapert" }), await bob.del(`/api/groups/${adminFolder.id}`)]) {
    assert.equal(r.status, 403, r.text);
  }
  // eigener Ordner: Ersteller darf ändern, solange keine fremden Verbindungen darin liegen
  const own = await bob.post("/api/groups", { name: "Bobs Ordner" });
  assert.equal(own.status, 200, own.text);
  assert.equal((await bob.put(`/api/groups/${own.json.id}`, { name: "Bobs Ordner 2" })).status, 200);
  assert.equal((await carol.put(`/api/groups/${own.json.id}`, { name: "x" })).status, 403);
  const c = await carol.post("/api/connections", conn({ name: "Carols Gerät", group_id: own.json.id }));
  assert.equal(c.status, 200, c.text);
  assert.equal((await bob.del(`/api/groups/${own.json.id}`)).status, 403, "Ordner mit fremder Verbindung gelöscht");
  assert.equal((await admin.del(`/api/groups/${own.json.id}`)).status, 200);
  assert.ok((await admin.get("/api/state")).json.groups.every((x) => x.id !== own.json.id));
});
