// API-PREFS: Persönliche Einstellungen (Sprache, Farbschema) am Benutzerkonto (seit v1.63.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, createUser, login, client } from "../lib/harness.mjs";

let app, admin, anna;

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  anna = await createUser(admin, "anna", "Anna-Prefs-2026");
});
after(async () => app && (await app.stop()));

test("API-PREFS-01 Eigene Sprache, Farbschema und Barrierefreiheit speichern, im Status lesen, Werte prüfen", async () => {
  let st = (await anna.get("/api/auth/status")).json;
  assert.equal(st.ui_lang, null);
  assert.equal(st.ui_theme, null);
  let r = await anna.put("/api/auth/prefs", { lang: "fr", theme: "dark" });
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.ui_lang, "fr");
  assert.equal(r.json.ui_theme, "dark");
  // Nur übergebene Felder ändern sich
  r = await anna.put("/api/auth/prefs", { theme: "light" });
  assert.equal(r.json.ui_lang, "fr");
  assert.equal(r.json.ui_theme, "light");
  st = (await anna.get("/api/auth/status")).json;
  assert.equal(st.ui_lang, "fr");
  assert.equal(st.ui_theme, "light");
  // Ungültige Werte
  for (const body of [{ lang: "xx" }, { theme: "time" }, { lang: "<b>" }]) {
    const x = await anna.put("/api/auth/prefs", body);
    assert.equal(x.status, 400, JSON.stringify(body));
  }
  assert.equal((await anna.get("/api/auth/status")).json.ui_lang, "fr");
  // Barrierefreiheits-Modus (seit v1.86.0): an, im Status lesbar, aus; falscher Typ abgelehnt
  assert.equal(st.ui_a11y, false);
  r = await anna.put("/api/auth/prefs", { a11y: true });
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.ui_a11y, true);
  assert.equal(r.json.ui_theme, "light", "a11y ändert das Farbschema nicht");
  assert.equal((await anna.get("/api/auth/status")).json.ui_a11y, true);
  assert.equal((await anna.put("/api/auth/prefs", { a11y: "ja" })).status >= 400, true);
  r = await anna.put("/api/auth/prefs", { a11y: false });
  assert.equal(r.json.ui_a11y, false);
  // Leer = zurück auf Browser-/OS-Vorgabe
  r = await anna.put("/api/auth/prefs", { lang: "", theme: "" });
  assert.equal(r.json.ui_lang, null);
  assert.equal(r.json.ui_theme, null);
});

test("API-PREFS-02 Pro Benutzer getrennt, nach neuer Anmeldung erhalten, ohne Anmeldung abgelehnt", async () => {
  await anna.put("/api/auth/prefs", { lang: "en", theme: "dark" });
  await admin.put("/api/auth/prefs", { lang: "de", theme: "light" });
  // Neue Sitzung (anderer Browser): gleiche Werte
  const l = await login(app.base, "anna", "Anna-Prefs-2026");
  const anna2 = client(app.base, l.json.token);
  const st = (await anna2.get("/api/auth/status")).json;
  assert.equal(st.ui_lang, "en");
  assert.equal(st.ui_theme, "dark");
  const sa = (await admin.get("/api/auth/status")).json;
  assert.equal(sa.ui_lang, "de");
  assert.equal(sa.ui_theme, "light");
  // Ohne Anmeldung
  const anon = await client(app.base).put("/api/auth/prefs", { lang: "fr" });
  assert.equal(anon.status, 401);
  // Benutzerliste der Admins gibt die Einstellungen nicht als eigenes Feld preis
  const users = (await admin.get("/api/users")).json;
  assert.ok(!JSON.stringify(users).includes("\"ui\""));
});
