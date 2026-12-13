// API-MAN: Handbücher & Datenblätter je Hersteller/Modell und ihr Verhalten in der Komplett-Sicherung (seit v1.55.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, login, client, waitFor, ADMIN_PASSWORD } from "../lib/harness.mjs";

const PASS = "Sicherung-2026!";
const DENIED = [401, 403];
const PDF = new Uint8Array(Buffer.from("%PDF-1.4\n% Datenblatt Testgeraet\n%%EOF\n"));
const Q = "vendor=" + encodeURIComponent("ACME Video") + "&model=" + encodeURIComponent("X-100");
let app, admin, viewer;

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

const list = async (c = admin, q = Q) => (await c.get("/api/manuals?" + q)).json;
const upload = (title, body = PDF, model = "X-100", filename = "x100.pdf") =>
  admin.call("PUT", `/api/manuals/upload?vendor=ACME%20Video&model=${encodeURIComponent(model)}&title=${encodeURIComponent(title)}&kind=datasheet&filename=${filename}`, body, {
    headers: { "content-type": "application/octet-stream" },
  });

test("API-MAN-01 Einträge: nur Admins pflegen, Zuordnung nach Hersteller/Modell, Adressen geprüft", async () => {
  const empty = await list(viewer);
  assert.deepEqual(empty.docs, []);
  assert.equal(empty.admin, false);
  assert.equal(empty.status, null, "Betrachter sieht keine Speicher-/Download-Details");
  assert.match(empty.search_url, /^https:\/\/duckduckgo\.com\/\?q=ACME/);
  const link = { vendor: "ACME Video", model: "", title: "Support", kind: "other", url: "https://support.example.com/acme", mode: "link" };
  assert.ok(DENIED.includes((await viewer.post("/api/manuals", link)).status), "Betrachter legt an");
  for (const url of ["ftp://example.com/a.pdf", "http://127.0.0.1:8080/api/state", "http://localhost/x", "https://u:p@example.com/a.pdf", "javascript:alert(1)"]) {
    assert.equal((await admin.post("/api/manuals", { ...link, url, mode: "download" })).status, 400, url);
  }
  assert.equal((await admin.post("/api/manuals", { ...link, vendor: " " })).status, 400, "ohne Hersteller");
  assert.equal((await admin.post("/api/manuals", link)).status, 200);
  // Modell-Eintrag für ein anderes Modell erscheint nicht
  assert.equal((await admin.post("/api/manuals", { ...link, model: "Y-200", title: "Y", url: "https://example.com/y.pdf" })).status, 200);
  const l = await list(viewer, "vendor=acme%20%20video&model=x-100");
  assert.deepEqual(l.docs.map((d) => [d.title, d.status, d.source]), [["Support", "link", "link"]]);
  assert.equal(l.docs[0].added_by, "", "Betrachter sieht nicht, wer angelegt hat");
  const cr = await list(admin, "vendor=Crestron%20Electronics&model=DM-NVX-360");
  assert.equal(cr.vendor_link.name, "Crestron");
  assert.ok(cr.status && cr.status.settings.rate_kib === 256, JSON.stringify(cr.status));
});

test("API-MAN-02 Hochladen, Öffnen, Löschen, Einstellungen", async () => {
  const bad = await upload("Seite", new Uint8Array(Buffer.from("<!doctype html><p>x</p>")), "X-100", "seite.html");
  assert.equal(bad.status, 400, "Webseite als Datei");
  const up = await upload("Datenblatt X-100");
  assert.equal(up.status, 200, up.text);
  assert.ok(!readdirSync(join(app.dataDir, "manuals")).some((n) => n.endsWith(".tmp")), "Upload-Reste");
  const doc = (await list(viewer)).docs.find((d) => d.id === up.json.id);
  assert.ok(doc && doc.status === "ok" && doc.has_file && doc.ext === "pdf", JSON.stringify(doc));
  const f = await fetch(app.base + `/api/manuals/${doc.id}/file`, { headers: { authorization: "Bearer " + viewer.token } });
  assert.equal(f.status, 200);
  assert.equal(f.headers.get("content-type"), "application/pdf");
  assert.equal(f.headers.get("x-content-type-options"), "nosniff");
  assert.match(f.headers.get("content-disposition"), /^inline; filename="x100\.pdf"/);
  assert.deepEqual(new Uint8Array(await f.arrayBuffer()), PDF);
  const d = await fetch(app.base + `/api/manuals/${doc.id}/file?download=1`, { headers: { authorization: "Bearer " + viewer.token } });
  assert.match(d.headers.get("content-disposition"), /^attachment/);
  assert.equal((await fetch(app.base + `/api/manuals/${doc.id}/file`)).status, 401, "ohne Anmeldung");
  // gleiche Datei zweimal = einmal gespeichert
  const up2 = await upload("Kopie", PDF, "", "x100.pdf");
  assert.equal(up2.status, 200);
  assert.equal(readdirSync(join(app.dataDir, "manuals", "files")).length, 1);
  assert.ok(DENIED.includes((await viewer.del(`/api/manuals/${up2.json.id}`)).status));
  assert.equal((await admin.del(`/api/manuals/${up2.json.id}`)).status, 200);
  assert.equal(readdirSync(join(app.dataDir, "manuals", "files")).length, 1, "Datei noch vom ersten Eintrag genutzt");
  // Einstellungen: nur Admins, Grenzen
  assert.ok(DENIED.includes((await viewer.get("/api/manuals/settings")).status));
  const s = await admin.put("/api/manuals/settings", { paused: true, rate_kib: 1, max_file_mb: 99999, max_total_mb: 4096 });
  assert.equal(s.status, 200, s.text);
  assert.deepEqual([s.json.settings.paused, s.json.settings.rate_kib, s.json.settings.max_file_mb], [true, 16, 2048]);
  assert.ok(s.json.used_bytes >= PDF.length);
  // Upload über der Dateigrenze
  await admin.put("/api/manuals/settings", { paused: false, rate_kib: 256, max_file_mb: 1, max_total_mb: 4096 });
  // Die App lehnt anhand von Content-Length sofort ab; je nach Zeitpunkt sieht der Client 400 oder
  // eine geschlossene Verbindung (Body noch nicht gesendet). Entscheidend: nichts gespeichert.
  const big = await upload("Zu groß", new Uint8Array(2 * 1024 * 1024).fill(37)).catch(() => ({ status: 0 }));
  assert.ok([0, 400].includes(big.status), String(big.status));
  assert.ok(!(await list()).docs.some((d) => d.title === "Zu groß"), "zu große Datei gespeichert");
  assert.ok(!readdirSync(join(app.dataDir, "manuals")).some((n) => n.endsWith(".tmp")), "Upload-Reste");
  await admin.put("/api/manuals/settings", { paused: false, rate_kib: 256, max_file_mb: 200, max_total_mb: 2048 });
});

async function restore(name) {
  const r = await admin.post(`/api/backups/${name}/restore`, { passphrase: PASS });
  assert.equal(r.status, 200, r.text);
  await waitFor(async () => !(await fetch(app.base + "/healthz").then(() => true, () => false)), { timeout: 15000, what: "Neustart beginnt" });
  await waitFor(async () => (await fetch(app.base + "/healthz").then((x) => x.status, () => 0)) === 200, { timeout: 30000, what: "App wieder da" });
  const l = await login(app.base, "admin", ADMIN_PASSWORD);
  admin = client(app.base, l.json.token);
}

test("API-MAN-03 Komplett-Sicherung: Handbücher wahlweise, bei Nein Verweise getrennt", async () => {
  const st = (await admin.get("/api/backups")).json;
  assert.ok(st.manuals_bytes >= PDF.length, "Größe der Handbücher für die Frage");
  const withM = await admin.post("/api/backups", { passphrase: PASS, note: "mit", manuals: true });
  const without = await admin.post("/api/backups", { passphrase: PASS, note: "ohne", manuals: false });
  assert.equal(withM.status, 200, withM.text);
  assert.equal(without.status, 200, without.text);
  const bl = (await admin.get("/api/backups")).json.backups;
  assert.equal(bl.find((b) => b.name === withM.json.name).includes.manuals, true);
  assert.equal(bl.find((b) => b.name === without.json.name).includes.manuals, false);
  // Dokument löschen → Datei weg
  const id = (await list()).docs.find((d) => d.source === "upload").id;
  assert.equal((await admin.del(`/api/manuals/${id}`)).status, 200);
  assert.equal(readdirSync(join(app.dataDir, "manuals", "files")).length, 0);
  // Ohne Handbücher: Eintrag zurück, aber ohne Datei (Verweis getrennt) – stimmig, nichts kaputt
  await restore(without.json.name);
  let doc = (await list()).docs.find((d) => d.id === id);
  assert.ok(doc, "Eintrag aus der Sicherung");
  assert.equal(doc.status, "missing");
  assert.equal(doc.has_file, false);
  assert.equal((await fetch(app.base + `/api/manuals/${id}/file`, { headers: { authorization: "Bearer " + admin.token } })).status, 404);
  // Mit Handbüchern: Datei wieder da
  await restore(withM.json.name);
  doc = (await list()).docs.find((d) => d.id === id);
  assert.equal(doc.status, "ok");
  assert.ok(existsSync(join(app.dataDir, "manuals", "files")));
  const f = await fetch(app.base + `/api/manuals/${id}/file`, { headers: { authorization: "Bearer " + admin.token } });
  assert.equal(f.status, 200);
});
