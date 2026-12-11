// UI-*: Browser-Tests der Weboberfläche mit Playwright (Chromium, ohne Kopf).
// Prüfen den echten Ablauf im Browser: Anmeldung, Passwortwechsel, Sprachen, Verbindungen,
// Terminal, Hilfe, Geräte, Rechte und JavaScript-Fehler.
import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { startApp, setupAdmin, ADMIN_PASSWORD, createUser } from "../lib/harness.mjs";
import { T, targetsUp } from "../lib/targets.mjs";

const require = createRequire(import.meta.url);
let chromium;
try {
  ({ chromium } = require("playwright"));
} catch {
  chromium = null;
}
const opt = chromium ? {} : { skip: "Playwright fehlt (cd test && npm ci && npx playwright install chromium)" };

let app, browser;
const errors = [];

async function newPage(locale = "de-DE") {
  const ctx = await browser.newContext({ locale, viewport: { width: 1440, height: 900 } });
  const page = await ctx.newPage();
  page.on("pageerror", (e) => errors.push(`${locale}: ${e.message}`));
  page.on("dialog", (d) => d.accept());
  return page;
}

async function uiLogin(page, user = "admin", pass = ADMIN_PASSWORD) {
  await page.goto(app.base + "/");
  await page.waitForSelector("#modal-login:not(.hidden)");
  await page.fill("#login-username", user);
  await page.fill("#login-password", pass);
  await page.click("#btn-login");
  await page.waitForSelector("#modal-login", { state: "hidden" });
}

describe("Weboberfläche im Browser", opt, () => {
  before(async () => {
    app = await startApp();
    browser = await chromium.launch();
  });
  after(async () => {
    if (browser) await browser.close();
    if (app) await app.stop();
  });

  test("UI-01 Erster Start: Anmeldung admin/password erzwingt neues Passwort (mit Augen-Schalter)", async () => {
    const page = await newPage();
    await page.goto(app.base + "/");
    await page.waitForSelector("#modal-login:not(.hidden)");
    await page.fill("#login-username", "admin");
    await page.fill("#login-password", "password");
    await page.click("#btn-login");
    await page.waitForSelector("#modal-pwchange:not(.hidden)");
    await page.fill("#pwchange-cur", "password");
    await page.fill("#pwchange-new", ADMIN_PASSWORD);
    await page.fill("#pwchange-new2", ADMIN_PASSWORD);
    assert.equal(await page.getAttribute("#pwchange-new", "type"), "password");
    await page.click('[data-pw-eye="pwchange-new"]');
    assert.equal(await page.getAttribute("#pwchange-new", "type"), "text", "Augen-Schalter zeigt Passwort nicht");
    await page.click("#btn-pwchange");
    await page.waitForSelector("#modal-pwchange", { state: "hidden" });
    await page.waitForSelector("#welcome");
    await page.context().close();
  });

  test("UI-02 Falsches Passwort zeigt eine Fehlermeldung", async () => {
    const page = await newPage();
    await page.goto(app.base + "/");
    await page.waitForSelector("#modal-login:not(.hidden)");
    await page.fill("#login-username", "admin");
    await page.fill("#login-password", "ganz-falsch");
    await page.click("#btn-login");
    await page.waitForSelector("#login-error:not(.hidden)");
    assert.ok((await page.textContent("#login-error")).trim().length > 0);
    await page.context().close();
  });

  for (const [locale, title] of [["de-DE", "Anmelden"], ["en-US", "Sign in"], ["fr-FR", "Connexion"]]) {
    test(`UI-03 Sprache nach Browser-Einstellung: ${locale} → „${title}“`, async () => {
      const page = await newPage(locale);
      await page.goto(app.base + "/");
      await page.waitForSelector("#modal-login:not(.hidden)");
      assert.equal((await page.textContent('#modal-login [data-i18n="login.title"]')).trim(), title);
      await page.context().close();
    });
  }

  test("UI-04 Verbindung über den Dialog anlegen; sie erscheint in der Seitenleiste und lässt sich filtern", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-new-conn");
    await page.waitForSelector("#modal-conn:not(.hidden)");
    await page.fill("#f-name", "UI-Testgerät");
    await page.fill("#f-host", "192.0.2.44");
    await page.fill("#f-user", "root");
    await page.fill("#f-password", "ui-geheim");
    await page.click("#btn-save-conn");
    await page.waitForSelector("#modal-conn", { state: "hidden" });
    await page.waitForSelector('.tree-conn:has-text("UI-Testgerät")');
    await page.fill("#sidebar-filter", "zzz-nicht-vorhanden");
    await page.waitForSelector('.tree-conn:has-text("UI-Testgerät")', { state: "hidden" });
    await page.fill("#sidebar-filter", "UI-Test");
    await page.waitForSelector('.tree-conn:has-text("UI-Testgerät")');
    await page.context().close();
  });

  test("UI-05 Pflichtfelder: Speichern ohne Host wird verhindert", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-new-conn");
    await page.fill("#f-name", "Ohne Host");
    await page.click("#btn-save-conn");
    await page.waitForTimeout(800);
    assert.equal(await page.isVisible("#modal-conn"), true, "Dialog trotz fehlendem Host geschlossen");
    await page.context().close();
  });

  test("UI-06 Hilfe: F1 öffnet, Escape schließt", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.keyboard.press("F1");
    await page.waitForSelector("#modal-help:not(.hidden)");
    assert.ok((await page.locator("#help-guides, #help-content").first().innerText()).length > 50, "Hilfe ist leer");
    await page.keyboard.press("Escape");
    await page.waitForSelector("#modal-help", { state: "hidden" });
    await page.context().close();
  });

  test("UI-07 Design-Umschalter: dunkel und hell", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click('#theme-toggle [data-theme-val="dark"]');
    assert.equal(await page.getAttribute("html", "data-theme"), "dark");
    await page.click('#theme-toggle [data-theme-val="light"]');
    assert.equal(await page.getAttribute("html", "data-theme"), "light");
    await page.context().close();
  });

  test("UI-08 Alle Hauptdialoge öffnen ohne JavaScript-Fehler", async () => {
    const page = await newPage();
    const before = errors.length;
    await uiLogin(page);
    for (const btn of ["#btn-keys", "#btn-snippets", "#btn-discovery", "#btn-devices", "#btn-multiexec", "#btn-firmware", "#btn-archive", "#btn-logs", "#btn-security"]) {
      if (!(await page.isVisible(btn))) continue;
      await page.click(btn);
      await page.waitForTimeout(600);
      await page.keyboard.press("Escape");
      await page.waitForTimeout(200);
    }
    assert.deepEqual(errors.slice(before), [], "JavaScript-Fehler in der Oberfläche");
    await page.context().close();
  });

  test("UI-09 Geräteansicht zeigt angelegte Geräte im Baum", async () => {
    const admin = await setupAdminApi();
    await admin.post("/api/devices", { name: "UI-Stagebox", host: "192.0.2.61", group: "Halle 1" });
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-devices");
    await page.waitForSelector("#modal-devices:not(.hidden)");
    await page.waitForSelector('#dev-tree :text("UI-Stagebox")');
    await page.context().close();
  });

  test("UI-10 Nicht-Admin: Admin-Schaltflächen ausgeblendet, Geräte nur lesend", async () => {
    const admin = await setupAdminApi();
    await createUser(admin, "ui-leser", "Ui-Leser-2026");
    const page = await newPage();
    await uiLogin(page, "ui-leser", "Ui-Leser-2026");
    assert.equal(await page.isVisible("#btn-logs"), false, "Logviewer für Nicht-Admin sichtbar");
    await page.click("#btn-devices");
    await page.waitForSelector("#dev-ro-note:not(.hidden)");
    for (const b of ["#btn-dev-thresholds", "#btn-dev-stds", "#btn-dev-db"]) {
      assert.equal(await page.isVisible(b), false, `${b} für Nicht-Admin sichtbar`);
    }
    await page.keyboard.press("Escape");
    await page.click("#btn-security");
    await page.waitForSelector("#modal-security:not(.hidden)");
    for (const b of ["#sec-users-details", "#sec-smtp-details", "#sec-oidc-details", "#sec-audit-details", "#sec-ldap-details"]) {
      assert.equal(await page.isVisible(b), false, `${b} für Nicht-Admin sichtbar`);
    }
    await page.context().close();
  });

  test("UI-11 Abmelden führt zurück zur Anmeldung", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-logout");
    await page.waitForSelector("#modal-login:not(.hidden)");
    await page.context().close();
  });

  test("UI-12 SSH-Terminal im Browser (xterm.js) gegen den SSH-Container", async (t) => {
    if (!(await targetsUp())) return t.skip("Testziele laufen nicht");
    const admin = await setupAdminApi();
    await admin.post("/api/connections", { id: "", name: "UI-SSH", protocol: "ssh", host: T.ssh.host, port: 22, username: T.ssh.user, auth_method: "password", password: T.ssh.pass, forwards: [], allowed_groups: [] });
    const page = await newPage();
    await uiLogin(page);
    await page.click('.tree-conn:has-text("UI-SSH")');
    await page.waitForSelector(".xterm");
    await page.waitForFunction(() => /pilot@/.test(document.querySelector(".xterm-rows")?.textContent || ""), null, { timeout: 20000 });
    await page.click(".xterm");
    await page.keyboard.type("echo UI-$((40+2))\n");
    await page.waitForFunction(() => /UI-42/.test(document.querySelector(".xterm-rows")?.textContent || ""), null, { timeout: 10000 });
    await page.context().close();
  });

  test("UI-14 Seitenleiste: Reiter Geräte zeigt den Gerätebaum, Klick öffnet die Verbindung zum Gerät", async () => {
    const admin = await setupAdminApi();
    await admin.post("/api/devices", { name: "UI-Encoder", host: "192.0.2.71", group: "Bühne" });
    await admin.post("/api/devices", { name: "UI-Decoder", host: "192.0.2.72", group: "Bühne" });
    await admin.post("/api/connections", { id: "", name: "UI-Encoder SSH", protocol: "ssh", host: "192.0.2.71", port: 22, username: "admin", auth_method: "password", password: "x", forwards: [], allowed_groups: [] });
    const page = await newPage();
    await uiLogin(page);
    await page.click("#side-tab-devs");
    await page.waitForSelector('#side-dev-tree .dev-row:has-text("UI-Encoder")');
    assert.equal(await page.isVisible("#conn-tree"), false, "Verbindungsliste trotz Reiter Geräte sichtbar");
    // Filter gilt für den sichtbaren Reiter
    await page.fill("#sidebar-filter", "UI-Deco");
    await page.waitForSelector('#side-dev-tree .dev-row:has-text("UI-Encoder")', { state: "detached" });
    await page.waitForSelector('#side-dev-tree .dev-row:has-text("UI-Decoder")');
    await page.fill("#sidebar-filter", "");
    // Klick öffnet die gespeicherte Verbindung mit derselben Adresse in einem Tab
    await page.click('#side-dev-tree .dev-row:has-text("UI-Encoder")');
    await page.waitForSelector('#tabbar .tab:has-text("UI-Encoder SSH")');
    await page.waitForSelector('#side-dev-tree .dev-row.active:has-text("UI-Encoder")');
    // Reiter bleibt nach dem Neuladen erhalten
    await page.reload();
    await page.waitForSelector('#side-dev-tree .dev-row:has-text("UI-Decoder")');
    await page.click("#side-tab-conns");
    await page.waitForSelector('.tree-conn:has-text("UI-Encoder SSH")');
    await page.context().close();
  });

  test("UI-13 Keine JavaScript-Fehler über alle Browser-Tests", () => {
    assert.deepEqual(errors, []);
  });
});

let apiAdmin;
async function setupAdminApi() {
  if (apiAdmin) return apiAdmin;
  const { login, client } = await import("../lib/harness.mjs");
  const r = await login(app.base, "admin", ADMIN_PASSWORD);
  apiAdmin = r.status === 200 ? client(app.base, r.json.token) : await setupAdmin(app);
  return apiAdmin;
}
