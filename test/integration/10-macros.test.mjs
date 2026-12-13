// API-MACRO: Makro-/Skript-Bibliothek (Multi-Exec): Ordner, Arten, Variablen, Freigabe,
// Import (.txt, .json, ohne Endung), Export und Ordner umbenennen/löschen.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { startApp, setupAdmin, createUser } from "../lib/harness.mjs";

let app, admin, bob, carol, grpBob;
const mk = (o = {}) => ({ id: "", name: "Makro", category: "", kind: "macro", commands: ["uptime"], ...o });

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  grpBob = (await admin.post("/api/user-groups", { name: "Team-Makro", admin: false })).json;
  bob = await createUser(admin, "mbob", "Bob-Passwort-2026", [grpBob.id]);
  carol = await createUser(admin, "mcarol", "Carol-Passwort-2026");
});
after(async () => app && (await app.stop()));

test("API-MACRO-01 Makro und Skript mit Ordner, Beschreibung und Variablen anlegen", async () => {
  const m = await bob.post("/api/snippets", mk({ name: " Neustart ", category: " Crestron / NVX ", commands: ["  reboot  ", "", "echo {ZIEL}"], description: "Startet neu", variables: [{ name: "ZIEL", default: "alle" }] }));
  assert.equal(m.status, 200, m.text);
  assert.equal(m.json.name, "Neustart");
  assert.equal(m.json.category, "Crestron/NVX");
  assert.deepEqual(m.json.commands, ["reboot", "echo {ZIEL}"]);
  assert.equal(m.json.owner, "mbob");
  assert.equal(m.json.editable, true);
  const s = await bob.post("/api/snippets", mk({ name: "Prüfskript", kind: "script", commands: ["#!/bin/sh", "if true; then", "  echo ok", "fi", ""] }));
  assert.equal(s.status, 200, s.text);
  assert.deepEqual(s.json.commands, ["#!/bin/sh", "if true; then", "  echo ok", "fi"], "Einrückung bleibt");
  // ungültig: eingebauter Platzhalter als Variable, falsche Art, Ordner mit ..
  assert.equal((await bob.post("/api/snippets", mk({ variables: [{ name: "host" }] }))).status, 400);
  assert.equal((await bob.post("/api/snippets", mk({ kind: "batch" }))).status, 400);
  assert.equal((await bob.post("/api/snippets", mk({ category: "a/../b" }))).status, 400);
  // liegt in store.json (damit in der Komplett-Sicherung)
  const store = JSON.parse(readFileSync(join(app.dataDir, "store.json"), "utf8"));
  assert.ok(store.snippets.some((x) => x.name === "Prüfskript" && x.kind === "script"));
});

test("API-MACRO-02 Freigabe: privat, für alle, nur für eine Benutzergruppe; fremde nur lesen", async () => {
  const priv = (await bob.post("/api/snippets", mk({ name: "Privat-B" }))).json;
  const all = (await bob.post("/api/snippets", mk({ name: "Für-alle-B", shared: true }))).json;
  const grp = (await admin.post("/api/snippets", mk({ name: "Nur-Team", shared: true, allowed_groups: [grpBob.id] }))).json;
  const names = async (c) => (await c.get("/api/snippets")).json.map((x) => x.name);
  const carolSees = await names(carol);
  assert.ok(!carolSees.includes("Privat-B"));
  assert.ok(carolSees.includes("Für-alle-B"));
  assert.ok(!carolSees.includes("Nur-Team"), "Gruppen-Freigabe gilt nicht für Carol");
  assert.ok((await names(bob)).includes("Nur-Team"));
  // fremde Freigabe: sichtbar, aber nicht änderbar/löschbar (404 ohne Leak)
  const seen = (await carol.get("/api/snippets")).json.find((x) => x.id === all.id);
  assert.equal(seen.editable, false);
  assert.equal((await carol.put(`/api/snippets/${all.id}`, { ...all, name: "gekapert" })).status, 404);
  assert.equal((await carol.del(`/api/snippets/${all.id}`)).status, 404);
  assert.equal((await carol.del(`/api/snippets/${priv.id}`)).status, 404);
  // Nicht-Admin kann allowed_groups nicht setzen
  const own = (await carol.post("/api/snippets", mk({ name: "C-Gruppe", shared: true, allowed_groups: [grpBob.id] }))).json;
  assert.deepEqual(own.allowed_groups || [], []);
});

test("API-MACRO-03 Import .txt, .json, ohne Endung und Export-Rundreise", async () => {
  const txt = await bob.post("/api/snippets/import", { filename: "status.txt", folder: "Import", content: "# description: Status\r\nuptime\r\n\r\nfree -m\r\n" });
  assert.equal(txt.status, 200, txt.text);
  assert.equal(txt.json.imported[0].name, "status");
  assert.equal(txt.json.imported[0].category, "Import");
  assert.deepEqual(txt.json.imported[0].commands, ["uptime", "free -m"]);
  const raw = await bob.post("/api/snippets/import", { filename: "backup-config", folder: "Import", content: "#!/bin/bash\nset -e\n  tar czf /tmp/x.tgz /etc\n" });
  assert.equal(raw.json.imported[0].kind, "script");
  assert.equal(raw.json.imported[0].name, "backup-config");
  const json = await bob.post("/api/snippets/import", { filename: "paket.json", folder: "Import", content: JSON.stringify({ format: "avpilot-macros", macros: [{ name: "A", folder: "Sub", commands: ["a"] }, { name: "B", script: "#!/bin/sh\necho b", variables: { X: "1" } }] }) });
  assert.equal(json.status, 200, json.text);
  assert.deepEqual(json.json.imported.map((x) => x.category), ["Import/Sub", "Import"]);
  assert.equal(json.json.imported[1].variables[0].name, "X");
  // gleicher Name im selben Ordner → „(2)“
  const again = await bob.post("/api/snippets/import", { filename: "status.txt", folder: "Import", content: "uptime" });
  assert.equal(again.json.imported[0].name, "status (2)");
  // kaputtes JSON → 400
  assert.equal((await bob.post("/api/snippets/import", { filename: "x.json", content: "{kaputt" })).status, 400);

  const id = raw.json.imported[0].id;
  const t = await bob.post("/api/snippets/export", { ids: [id], format: "txt" });
  assert.equal(t.json.filename, "backup-config.txt");
  assert.match(t.json.content, /^#!\/bin\/bash\n# name: backup-config\n/);
  const r = await bob.post("/api/snippets/export", { ids: [id], format: "raw" });
  assert.equal(r.json.filename, "backup-config");
  assert.equal(r.json.content, "#!/bin/bash\nset -e\n  tar czf /tmp/x.tgz /etc\n");
  const back = await bob.post("/api/snippets/import", { filename: t.json.filename, folder: "Zurück", content: t.json.content });
  assert.deepEqual(back.json.imported[0].commands, raw.json.imported[0].commands);
  // Ordner als Paket: Pfade relativ, beim Import unter neuem Ordner
  const f = await bob.post("/api/snippets/export", { folder: "Import", format: "json" });
  assert.equal(f.json.filename, "Import.json");
  const pkg = JSON.parse(f.json.content);
  assert.equal(pkg.format, "avpilot-macros");
  assert.ok(pkg.macros.some((m) => m.folder === "Sub" && m.name === "A"));
  // fremde, nicht freigegebene Einträge tauchen im Export nicht auf
  const all = await carol.post("/api/snippets/export", { folder: "", format: "json" });
  assert.ok(!all.json.content.includes("backup-config"));
});

test("API-MACRO-04 Ordner umbenennen/verschieben und löschen; fremde Einträge bleiben", async () => {
  await bob.post("/api/snippets", mk({ name: "B1", category: "Halle/Licht" }));
  await bob.post("/api/snippets", mk({ name: "B2", category: "Halle/Licht/Bühne" }));
  await admin.post("/api/snippets", mk({ name: "Admin-geteilt", category: "Halle/Licht", shared: true }));
  const r = await bob.post("/api/snippets/folders", { action: "rename", path: "Halle/Licht", to: "Archiv/Licht alt" });
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.changed, 2);
  assert.equal(r.json.skipped, 1, "fremder Eintrag wird übersprungen");
  const list = (await bob.get("/api/snippets")).json;
  assert.equal(list.find((x) => x.name === "B2").category, "Archiv/Licht alt/Bühne");
  assert.equal(list.find((x) => x.name === "Admin-geteilt").category, "Halle/Licht");
  assert.equal((await bob.post("/api/snippets/folders", { action: "rename", path: "Archiv", to: "Archiv/Innen" })).status, 400, "nicht in sich selbst");
  const d = await bob.post("/api/snippets/folders", { action: "delete", path: "Archiv" });
  assert.equal(d.json.changed, 2);
  assert.ok(!(await bob.get("/api/snippets")).json.some((x) => x.category.startsWith("Archiv")));
  const ad = await admin.post("/api/snippets/folders", { action: "delete", path: "Halle" });
  assert.equal(ad.json.changed, 1);
});
