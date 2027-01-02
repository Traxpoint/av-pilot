// UI-*: Browser-Tests der Weboberfläche mit Playwright (Chromium, ohne Kopf).
// Prüfen den echten Ablauf im Browser: Anmeldung, Passwortwechsel, Sprachen, Verbindungen,
// Terminal, Hilfe, Geräte, Rechte und JavaScript-Fehler.
import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { startApp, setupAdmin, ADMIN_PASSWORD, createUser, login, client } from "../lib/harness.mjs";
import { T, targetsUp } from "../lib/targets.mjs";
import { oidcIdp } from "../lib/oidc-idp.mjs";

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
    // Danach öffnet sich für Admins der Einrichtungsassistent; „Nicht mehr automatisch zeigen“
    // hält ihn für die folgenden Tests geschlossen (UI-37 prüft ihn ausführlich).
    await page.waitForSelector("#modal-setup:not(.hidden)");
    await Promise.all([
      page.waitForResponse((r) => r.url().endsWith("/api/setup") && r.request().method() === "PUT"),
      page.check("#setup-auto"),
    ]);
    await page.click("#btn-setup-later");
    await page.waitForSelector("#modal-setup", { state: "hidden" });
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

  for (const [locale, title] of [["de-DE", "Anmelden"], ["en-US", "Sign in"], ["fr-FR", "Connexion"],
    ["it-IT", "Accedi"], ["pl-PL", "Logowanie"], ["es-ES", "Iniciar sesión"], ["cs-CZ", "Přihlásit se"],
    ["da-DK", "Log på"], ["sv-SE", "Logga in"], ["fi-FI", "Kirjaudu sisään"], ["nl-NL", "Aanmelden"], ["ja-JP", "Sign in"]]) {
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
    // Über-Tab: Versionsnummer verlinkt die Release Notes dieser Version auf GitHub
    await page.click('#modal-help [data-help-tab="about"]');
    const ver = page.locator("#help-about dd a", { hasText: /^\d+\.\d+\.\d+/ }).first();
    const v = (await ver.innerText()).trim();
    assert.equal(await ver.getAttribute("href"), `https://github.com/Traxpoint/av-pilot/releases/tag/v${v}`);
    assert.equal(await ver.getAttribute("target"), "_blank");
    assert.ok((await ver.getAttribute("title") || "").includes(v), "Tooltip fehlt");
    await page.keyboard.press("Escape");
    await page.waitForSelector("#modal-help", { state: "hidden" });
    await page.context().close();
  });

  test("UI-07 Benutzermenü: Design dunkel und hell per Maus und Tastatur", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-user-menu");
    await page.waitForSelector("#user-menu:not(.hidden)");
    assert.equal(await page.getAttribute("#btn-user-menu", "aria-expanded"), "true");
    await page.click('[data-umenu-theme="dark"]');
    assert.equal(await page.getAttribute("html", "data-theme"), "dark");
    assert.equal(await page.getAttribute('[data-umenu-theme="dark"]', "aria-checked"), "true");
    await page.click('[data-umenu-theme="light"]');
    assert.equal(await page.getAttribute("html", "data-theme"), "light");
    // Pfeiltaste wählt das nächste Design (Radiogruppe)
    await page.focus('[data-umenu-theme="light"]');
    await page.keyboard.press("ArrowRight");
    assert.equal(await page.getAttribute("html", "data-theme"), "dark");
    // Esc schließt und gibt den Fokus an den Knopf zurück
    await page.keyboard.press("Escape");
    await page.waitForSelector("#user-menu", { state: "hidden" });
    assert.equal(await page.evaluate(() => document.activeElement.id), "btn-user-menu");
    await page.context().close();
  });

  test("UI-39 Barrierefreiheit: Modus im Benutzermenü am Konto, Dialog-Fokus, angesagte Meldungen", async () => {
    const page = await newPage();
    await uiLogin(page);
    // Modus einschalten: html[data-a11y], am Konto gespeichert
    await page.click("#btn-user-menu");
    await Promise.all([
      page.waitForResponse((r) => r.url().endsWith("/api/auth/prefs") && r.request().method() === "PUT"),
      page.click(".umenu-a11y .switch-track"),
    ]);
    assert.equal(await page.getAttribute("html", "data-a11y"), "on");
    const st = await page.evaluate(async () => (await (await fetch("/api/auth/status", { headers: { Authorization: "Bearer " + localStorage.getItem("avpilot_token") } })).json()));
    assert.equal(st.ui_a11y, true);
    await page.click('[data-umenu-theme="dark"]');
    await page.keyboard.press("Escape");
    // Dialog: Fokus hinein, Tab bleibt drin, Esc gibt Fokus zurück
    await page.focus("#btn-keys");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#modal-keys:not(.hidden)");
    await page.waitForFunction(() => document.querySelector("#modal-keys").contains(document.activeElement));
    assert.equal(await page.getAttribute("#modal-keys .modal", "role"), "dialog");
    assert.equal(await page.getAttribute("#modal-keys .modal", "aria-modal"), "true");
    for (let i = 0; i < 30; i++) {
      await page.keyboard.press("Tab");
      assert.ok(await page.evaluate(() => document.querySelector("#modal-keys").contains(document.activeElement)), "Fokus hat den Dialog verlassen");
    }
    await page.keyboard.press("Escape");
    await page.waitForSelector("#modal-keys", { state: "hidden" });
    assert.equal(await page.evaluate(() => document.activeElement.id), "btn-keys");
    // Meldungen werden angesagt
    assert.equal(await page.getAttribute("#toast", "role"), "status");
    assert.equal(await page.getAttribute("#login-error", "role"), "alert");
    // Ausschalten entfernt den Wert am Konto
    await page.click("#btn-user-menu");
    await Promise.all([
      page.waitForResponse((r) => r.url().endsWith("/api/auth/prefs") && r.request().method() === "PUT"),
      page.click(".umenu-a11y .switch-track"),
    ]);
    assert.equal(await page.getAttribute("html", "data-a11y"), "off");
    await page.context().close();
  });

  test("UI-08 Alle Hauptdialoge öffnen ohne JavaScript-Fehler", async () => {
    const page = await newPage();
    const before = errors.length;
    await uiLogin(page);
    assert.equal(await page.$("#btn-discovery"), null, "Discovery-Knopf noch in der Kopfleiste");
    for (const btn of ["#btn-keys", "#btn-devices", "#btn-multiexec", "#btn-firmware", "#btn-archive", "#btn-logs", "#btn-security"]) {
      if (!(await page.isVisible(btn))) continue;
      await page.click(btn);
      await page.waitForTimeout(600);
      await page.keyboard.press("Escape");
      await page.waitForTimeout(200);
      // nicht-modales Fenster schließt nicht mit Escape, sondern über seinen Schließen-Knopf
      if (await page.isVisible("#win-devices")) await page.click("#win-dev-close");
    }
    // Discovery als Reiter im Fenster Geräte & Überwachung
    await page.click("#btn-devices");
    await page.click("#dev-tab-disc");
    await page.waitForSelector("#disc-target", { state: "visible" });
    await page.click("#win-dev-close");
    assert.deepEqual(errors.slice(before), [], "JavaScript-Fehler in der Oberfläche");
    await page.context().close();
  });

  test("UI-09 Geräteansicht zeigt angelegte Geräte im Baum", async () => {
    const admin = await setupAdminApi();
    await admin.post("/api/devices", { name: "UI-Stagebox", host: "192.0.2.61", group: "Halle 1" });
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-devices");
    await page.waitForSelector("#win-devices:not(.hidden)");
    await page.waitForSelector('#dev-tree :text("UI-Stagebox")');
    // feste Obergrenze: Zähler „x / 500 Geräte“, „+ Gerät“ bleibt frei
    assert.match(await page.textContent("#dev-count"), /^\d+ \/ 500 Geräte$/);
    assert.equal(await page.isDisabled("#btn-dev-new"), false);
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
    for (const b of ["#btn-dev-thresholds", "#btn-dev-stds", "#btn-dev-db", "#dev-tab-disc"]) {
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

  test("UI-15 Fenster Geräte & Überwachung: nicht modal, verschieben, Größe, minimieren, maximieren, Erreichbarkeit", async () => {
    const admin = await setupAdminApi();
    // 127.0.0.1 antwortet (offener oder abgelehnter Port = erreichbar), 192.0.2.0/24 (TEST-NET) nie
    await admin.post("/api/devices", { name: "UI-Lokal", host: "127.0.0.1", group: "Erreichbarkeit" });
    await admin.post("/api/devices", { name: "UI-Weg", host: "192.0.2.99", group: "Erreichbarkeit" });
    const page = await newPage();
    await uiLogin(page);
    await page.evaluate(() => localStorage.removeItem("avpilot_win_devices"));
    await page.click("#btn-devices");
    await page.waitForSelector("#win-devices:not(.hidden)");
    // nicht modal: kein Hintergrund, Seitenleiste bleibt bedienbar
    assert.equal(await page.$("#win-devices.modal-backdrop"), null);
    await page.click("#side-tab-devs");
    await page.waitForSelector('#side-dev-tree .dev-row:has-text("UI-Lokal")');
    // verschieben über die Titelleiste
    const b0 = await page.locator("#win-devices").boundingBox();
    await page.mouse.move(b0.x + 200, b0.y + 15);
    await page.mouse.down();
    await page.mouse.move(b0.x + 140, b0.y + 35, { steps: 5 });
    await page.mouse.up();
    const b1 = await page.locator("#win-devices").boundingBox();
    assert.ok(Math.abs(b1.x - (b0.x - 60)) <= 2 && Math.abs(b1.y - (b0.y + 20)) <= 2, `verschoben: ${JSON.stringify([b0, b1])}`);
    // Größe an der rechten unteren Ecke ändern
    await page.mouse.move(b1.x + b1.width - 6, b1.y + b1.height - 6);
    await page.mouse.down();
    await page.mouse.move(b1.x + b1.width - 106, b1.y + b1.height - 56, { steps: 5 });
    await page.mouse.up();
    const b2 = await page.locator("#win-devices").boundingBox();
    assert.ok(Math.abs(b2.width - (b1.width - 100)) <= 2 && Math.abs(b2.height - (b1.height - 50)) <= 2, `Größe: ${JSON.stringify([b1, b2])}`);
    // maximieren und wiederherstellen (Knopf und Doppelklick)
    await page.click("#win-dev-max");
    await page.waitForSelector("#win-devices.maximized");
    await page.dblclick("#win-devices-title");
    await page.waitForSelector("#win-devices:not(.maximized)");
    const b3 = await page.locator("#win-devices").boundingBox();
    assert.ok(Math.abs(b3.width - b2.width) <= 2, "Größe nach Wiederherstellen");
    // minimieren: Fenster weg, Leiste unten mit Knopf zum Wiederherstellen
    await page.click("#win-dev-min");
    await page.waitForSelector("#win-devices", { state: "hidden" });
    await page.click("#win-dev-task");
    await page.waitForSelector("#win-devices:not(.hidden)");
    assert.equal(await page.isVisible("#win-taskbar"), false);
    // Position bleibt nach dem Neuladen
    await page.reload();
    await page.click("#btn-devices");
    await page.waitForSelector("#win-devices:not(.hidden)");
    const b4 = await page.locator("#win-devices").boundingBox();
    assert.ok(Math.abs(b4.x - b3.x) <= 2 && Math.abs(b4.width - b3.width) <= 2, "Position/Größe gespeichert");
    // grüner Punkt = erreichbar, roter Punkt = nicht erreichbar (Prüfung ohne SNMP/TCP-Einstellung)
    await page.waitForFunction(async () => {
      document.querySelector("#btn-dev-refresh").click();
      await new Promise((r) => setTimeout(r, 800));
      const up = [...document.querySelectorAll("#dev-tree .dev-row")].find((r) => r.textContent.includes("UI-Lokal"));
      const down = [...document.querySelectorAll("#dev-tree .dev-row")].find((r) => r.textContent.includes("UI-Weg"));
      return up && up.querySelector(".status-dot.up") && down && down.querySelector(".status-dot.down");
    }, null, { timeout: 30000, polling: 1500 });
    // Discovery ist ein Reiter, Ergebnis-Bereich und Startknopf vorhanden
    await page.click("#dev-tab-disc");
    await page.waitForSelector("#btn-disc-start", { state: "visible" });
    assert.equal(await page.isVisible("#dev-tree"), false);
    await page.click("#dev-tab-devices");
    await page.waitForSelector("#dev-tree", { state: "visible" });
    await page.click("#win-dev-close");
    await page.waitForSelector("#win-devices", { state: "hidden" });
    await page.context().close();
  });

  test("UI-16 Geräteansicht im Hauptfenster: Werte, Verfügbarkeit und Auswertung, Klick verbindet weiter", async () => {
    const admin = await setupAdminApi();
    await admin.post("/api/devices", { name: "UI-Ansicht", host: "127.0.0.1", group: "Ansicht" });
    const page = await newPage();
    await uiLogin(page);
    await page.click("#side-tab-devs");
    const row = page.locator('#side-dev-tree .dev-row:has-text("UI-Ansicht")');
    await row.waitFor();
    // Aktivitäts-Knopf öffnet einen Tab im Hauptfenster, das Fenster Geräte & Überwachung bleibt zu
    await row.hover();
    await row.locator(".actions .btn").last().click();
    await page.waitForSelector('#tabbar .tab.active:has-text("UI-Ansicht")');
    await page.waitForSelector(".pane.active .devview .avail-grid, .pane.active .devview .dev-placeholder");
    assert.equal(await page.isVisible("#win-devices"), false, "Fenster Geräte & Überwachung geöffnet");
    await page.waitForSelector('#side-dev-tree .dev-row.active:has-text("UI-Ansicht")');
    // Admin: Jetzt abfragen → Zustand, Kennzahlen für 4 Zeiträume, Werte-Abschnitt
    await page.locator(".pane.active .devview-actions .btn", { hasText: "Jetzt abfragen" }).click();
    await page.waitForSelector(".pane.active .devview .avail-tile >> nth=3", { timeout: 15000 });
    assert.equal(await page.locator(".pane.active .devview .avail-tile").count(), 4);
    await page.waitForSelector(".pane.active .devview .devview-state.up");
    await page.waitForSelector(".pane.active .devview .devview-kv");
    await page.waitForSelector(".pane.active .devview .dev-metrics");
    // Strg+I auf der Zeile öffnet keinen zweiten Tab
    await row.focus();
    await page.keyboard.press("Control+i");
    await page.waitForTimeout(300);
    assert.equal(await page.locator('#tabbar .tab:has-text("UI-Ansicht")').count(), 1);
    // Tab schließen → Startseite
    await page.locator('#tabbar .tab:has-text("UI-Ansicht") .close').click();
    assert.equal(await page.locator('#tabbar .tab:has-text("UI-Ansicht")').count(), 0);
    // Gerät ohne Verbindungsmöglichkeit: Klick zeigt die Ansicht; mit Verbindung verbindet der Klick (UI-14)
    await row.click();
    await page.waitForSelector('#tabbar .tab.active:has-text("UI-Ansicht")');
    await page.context().close();
    // Betrachter: Ansicht ohne Abfrage-Knopf
    await createUser(admin, "ui-ansicht", "Ui-Ansicht-2026").catch(() => {});
    const vp = await newPage();
    await uiLogin(vp, "ui-ansicht", "Ui-Ansicht-2026");
    await vp.click("#side-tab-devs");
    const vrow = vp.locator('#side-dev-tree .dev-row:has-text("UI-Ansicht")');
    await vrow.waitFor();
    await vrow.focus();
    await vp.keyboard.press("Control+i");
    await vp.waitForSelector(".pane.active .devview .devview-actions");
    assert.equal(await vp.locator(".pane.active .devview-actions .btn", { hasText: "Jetzt abfragen" }).count(), 0, "Abfrage-Knopf für Betrachter");
    await vp.context().close();
  });

  test("UI-17 Benutzer & Gruppen ohne Überlappung, Multi-Exec-Geräteliste mit Filter und Gruppen", async () => {
    const admin = await setupAdminApi();
    const long = (await admin.post("/api/user-groups", { name: "UI Veranstaltungstechnik Großer Saal und Foyer", admin: false })).json;
    const second = (await admin.post("/api/user-groups", { name: "UI Leitstelle Nachtschicht", admin: false })).json;
    const users = (await admin.get("/api/users")).json;
    const me = users.find((u) => u.username === "admin");
    await admin.put(`/api/users/${me.id}`, { groups: [...me.groups, long.id, second.id] });
    const site = (await admin.post("/api/groups", { name: "UI-Standort", color: "#16a34a" })).json;
    for (const [n, h] of [["UI-Switch A", "192.0.2.81"], ["UI-Switch B", "192.0.2.82"], ["UI-Encoder Saal", "192.0.2.83"]])
      await admin.post("/api/connections", { id: "", name: n, protocol: "ssh", group_id: site.id, host: h, port: 22, username: "admin", auth_method: "password", password: "x", forwards: [], allowed_groups: [] });
    for (const width of [1440, 1000]) {
      const page = await newPage();
      await page.setViewportSize({ width, height: 900 });
      await uiLogin(page);
      await page.click("#btn-security");
      await page.waitForSelector('#users-list .user-row:has-text("UI Leitstelle Nachtschicht")');
      // Keine Überlappung: Chips, Aktionen und Löschen der Admin-Karte schneiden sich nicht, Chip-Texte vollständig
      const r = await page.evaluate(() => {
        const card = [...document.querySelectorAll("#users-list .user-row")].find((x) => x.querySelector(".ucard-uname")?.textContent === "admin");
        const boxes = [...card.querySelectorAll(".group-chip, .ucard-actions .btn, .ucard-head > .btn, .ucard-name, .ucard-status")].map((e) => e.getBoundingClientRect());
        let overlaps = 0;
        for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
          const a = boxes[i], b = boxes[j];
          if (a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1) overlaps++;
        }
        const clipped = [...card.querySelectorAll(".chip-label, .ucard-actions .btn")].filter((e) => e.scrollWidth > e.clientWidth + 1).length;
        const outside = [...card.querySelectorAll(".group-chip, .btn")].filter((e) => e.getBoundingClientRect().right > card.getBoundingClientRect().right + 1).length;
        return { overlaps, clipped, outside };
      });
      assert.deepEqual(r, { overlaps: 0, clipped: 0, outside: 0 }, `Benutzerkarte bei ${width} px`);
      assert.ok(await page.locator('#user-groups-list .group-row .btn:has-text("Admin-Rechte")').count() >= 1, "Knopf Admin-Rechte geben/entziehen");
      await page.context().close();
    }
    // Multi-Exec: Liste nach Standort, Filter, Gruppen-Checkbox, Zähler
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-multiexec");
    await page.waitForSelector('#multi-conn-list .dev-pick-group:has-text("UI-Standort") .dev-pick-row:has-text("UI-Switch A")');
    assert.equal(await page.locator('#multi-conn-list .dev-pick-row:has-text("UI-Switch A") .dev-pick-target').textContent(), "admin@192.0.2.81:22");
    await page.fill("#multi-filter", "ui-switch");
    await page.waitForSelector('#multi-conn-list .dev-pick-row:has-text("UI-Encoder Saal")', { state: "hidden" });
    await page.click('#multi-conn-list .dev-pick-group:has-text("UI-Standort") .dev-pick-head');
    assert.match(await page.textContent("#multi-count"), /^2 von \d+ ausgewählt$/);
    assert.equal(await page.locator('#multi-conn-list .dev-pick-group:has-text("UI-Standort") .dev-pick-gcb').evaluate((e) => e.indeterminate), true);
    await page.fill("#multi-filter", "");
    await page.click("#btn-multi-none");
    assert.match(await page.textContent("#multi-count"), /^0 von \d+ ausgewählt$/);
    await page.context().close();
  });

  test("UI-18 Logging → Speicher & Archiv: Log-Dateien per Zeilenklick wählbar, Aktionszeile einheitlich", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-logs");
    await page.click('#modal-logs [data-log-tab="store"]');
    await page.waitForSelector("#log-store .log-files tbody tr");
    assert.equal(await page.locator("#log-store .log-files thead input").count(), 0, "kein Kontrollkästchen im Tabellenkopf");
    const row = page.locator("#log-store .log-files tbody tr").first();
    await row.locator("td").nth(2).click();
    assert.equal(await row.locator("input").isChecked(), true, "Zeilenklick wählt die Datei");
    assert.match((await row.getAttribute("class")) || "", /\bsel\b/);
    await row.locator("td").nth(1).click();
    assert.equal(await row.locator("input").isChecked(), false, "zweiter Klick hebt die Auswahl auf");
    // Aktionszeile: Knöpfe gleich hoch und auf einer Mittellinie
    const r = await page.evaluate(() => [...document.querySelectorAll(".log-arch-acts > .btn")].map((b) => { const x = b.getBoundingClientRect(); return [Math.round(x.height), Math.round(x.top + x.height / 2)]; }));
    assert.ok(r.length >= 1);
    for (const [h, mid] of r) { assert.equal(h, r[0][0]); assert.ok(Math.abs(mid - r[0][1]) <= 1); }
    await page.context().close();
  });

  test("UI-19 Firmware hochladen: Dateifeld mit Label oben, App-Button und Dateiname mit Abstand", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-firmware");
    await page.waitForSelector("#modal-firmware:not(.hidden) .file-pick");
    const g = await page.evaluate(() => {
      const m = document.querySelector("#modal-firmware");
      const r = (sel) => m.querySelector(sel).getBoundingClientRect();
      const fs = (sel) => getComputedStyle(m.querySelector(sel)).fontSize;
      return { label: r(".file-field > span:first-child"), btn: r(".file-pick .file-btn"), name: r(".file-pick .file-name"),
        labelFs: fs(".file-field > span:first-child"), typeLabelFs: fs('[data-i18n="fw.type"]'), btnFs: fs(".file-pick .file-btn"), nameFs: fs(".file-pick .file-name") };
    });
    assert.ok(g.btn.top >= g.label.bottom, "Label steht über dem Button");
    assert.ok(g.name.left - g.btn.right >= 10, "Abstand Button ↔ Dateiname");
    assert.equal(g.labelFs, g.typeLabelFs, "Label wie Gerätetyp/Version");
    assert.equal(g.btnFs, g.nameFs, "Button und Dateiname gleich groß");
    assert.equal((await page.textContent("#modal-firmware .file-pick .file-name")).trim(), "Keine Datei ausgewählt");
    const [fc] = await Promise.all([page.waitForEvent("filechooser"), page.click("#modal-firmware .file-pick .file-btn")]);
    await fc.setFiles({ name: "fw.bin", mimeType: "application/octet-stream", buffer: Buffer.alloc(2048) });
    assert.equal((await page.textContent("#modal-firmware .file-pick .file-name")).trim(), "fw.bin (2\u00a0KiB)");
    await page.context().close();
  });

  test("UI-27 Reiter Handbücher: Dokumente je Hersteller/Modell, Link hinzufügen, Betrachter nur lesen, Sicherung fragt", async () => {
    const admin = await setupAdminApi();
    await admin.post("/api/devices", { name: "UI-Handbuch", host: "192.0.2.90", group: "Handbuch", vendor: "ACME Video", model: "X-100" });
    const pdf = new Uint8Array(Buffer.from("%PDF-1.4\n% UI\n%%EOF\n"));
    const up = await admin.call("PUT", "/api/manuals/upload?vendor=ACME%20Video&model=X-100&title=Datenblatt%20X-100&kind=datasheet&filename=x100.pdf", pdf, { headers: { "content-type": "application/octet-stream" } });
    assert.equal(up.status, 200, up.text);
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-devices");
    await page.waitForSelector("#win-devices:not(.hidden)");
    await page.locator('#dev-tree .dev-row:has-text("UI-Handbuch")').click();
    const tab = page.locator(".dev-tabs .help-tab", { hasText: "Handbücher" });
    assert.equal(await tab.count(), 1, "Reiter neben Traps");
    assert.equal(await page.locator(".dev-tabs .help-tab").last().textContent(), "Handbücher");
    assert.ok((await tab.getAttribute("title")).length > 10, "Tooltip");
    await tab.click();
    await page.waitForSelector(".man-row-ok");
    assert.match(await page.textContent(".man-row-ok .man-title"), /Datenblatt X-100/);
    await page.waitForSelector(".man-row-ok .man-acts .btn:has-text('Öffnen')");
    await page.waitForSelector(".man-status .man-status-line");
    // Link über das Formular hinzufügen (zugeklappt, sobald Dokumente da sind)
    await page.click(".man-add > summary");
    await page.fill("#man-url", "https://support.example.com/acme");
    await page.fill("#man-title", "ACME Support");
    await page.selectOption("#man-mode", "link");
    await page.selectOption("#man-scope", "vendor");
    await page.locator(".man-add-acts .btn.primary").click();
    await page.waitForSelector('.man-row-link:has-text("ACME Support")');
    assert.equal(await page.locator(".man-row").count(), 2);
    await page.click("#win-dev-close");
    // Komplett-Sicherung: Frage erscheint, ohne Antwort kein Start
    await page.click("#btn-archive");
    await page.waitForSelector("#bk-man:not(.hidden)");
    await page.fill("#bk-pass", "Sicherung-2026!");
    await page.fill("#bk-pass2", "Sicherung-2026!");
    await page.click("#btn-bk-create");
    await page.waitForSelector("#bk-man.bk-man-need");
    assert.equal(await page.locator("#bk-list .bk-row").count(), 0, "Sicherung ohne Antwort erstellt");
    await page.check("#bk-man-no");
    await page.click("#btn-bk-create");
    await page.waitForSelector("#bk-list .bk-row", { timeout: 30000 });
    await page.context().close();
    // Betrachter: Reiter sichtbar, Öffnen ja, Pflege nein
    await createUser(admin, "ui-handbuch", "Ui-Handbuch-2026").catch(() => {});
    const vp = await newPage();
    await uiLogin(vp, "ui-handbuch", "Ui-Handbuch-2026");
    await vp.click("#btn-devices");
    await vp.locator('#dev-tree .dev-row:has-text("UI-Handbuch")').click();
    await vp.locator(".dev-tabs .help-tab", { hasText: "Handbücher" }).click();
    await vp.waitForSelector(".man-row-ok .man-acts .btn");
    assert.equal(await vp.locator(".man-add, .man-set, .man-status-line, .man-acts .danger").count(), 0, "Pflege für Betrachter");
    await vp.context().close();
  });

  test("UI-25 Multi-Exec-Bibliothek: ein Menüpunkt, Ordnerbaum, laden mit Variablen, speichern, importieren, exportieren, verschieben", async () => {
    const admin = await setupAdminApi();
    await admin.post("/api/snippets", { id: "", name: "UI Stream", category: "UI-Crestron/NVX", kind: "macro", commands: ["streamlocation {URL}"], variables: [{ name: "URL", default: "rtsp://x" }] });
    const page = await newPage();
    await uiLogin(page);
    // Seit v1.58.1 ein Menüpunkt für Bibliothek und Ausführung (kein eigener Snippets-Knopf mehr)
    assert.equal(await page.$("#btn-snippets"), null, "eigener Bibliotheks-Knopf noch in der Kopfleiste");
    assert.equal(await page.$("#modal-snippets"), null, "eigener Bibliotheks-Dialog noch vorhanden");
    assert.match(await page.getAttribute("#btn-multiexec", "title"), /^Makros, Skripte & Multi-Exec/);
    await page.click("#btn-multiexec");
    assert.equal((await page.textContent("#modal-multiexec .modal-title")).trim(), "Makros, Skripte & Multi-Exec");
    await page.waitForSelector('#mx-lib .mx-folder:has-text("UI-Crestron")');
    await page.click('#mx-lib .mx-folder:has-text("UI-Crestron")');
    await page.click('#mx-lib .mx-folder:has-text("NVX")');
    await page.click('#mx-lib .mx-item:has-text("UI Stream")');
    assert.equal(await page.inputValue("#multi-cmds"), "streamlocation {URL}");
    assert.equal(await page.inputValue("#mx-vars input"), "rtsp://x", "Vorgabewert der Variablen");
    assert.match(await page.textContent("#mx-current"), /UI-Crestron\/NVX \/ UI Stream/);
    // ${VAR} ist keine eigene Variable, {NEU} schon
    await page.fill("#multi-cmds", "echo ${HOME} {NEU}");
    await page.waitForFunction(() => [...document.querySelectorAll("#mx-vars .mx-var span")].map((e) => e.textContent).join() === "{NEU}");
    // Speichern unter …: Editor vorbefüllt, Ordner = geladener Ordner
    await page.click("#btn-mx-saveas");
    await page.waitForSelector("#modal-macro:not(.hidden)");
    assert.equal(await page.inputValue("#macro-folder"), "UI-Crestron/NVX");
    await page.fill("#macro-name", "UI Echo");
    await page.selectOption("#macro-kind", "script");
    await page.click("#btn-macro-save");
    await page.waitForSelector('#mx-lib .mx-item.sel:has-text("UI Echo")');
    assert.equal(await page.inputValue("#mx-kind"), "script");
    // Import einer Datei ohne Endung in den gewählten Ordner
    await page.click('#mx-lib .mx-folder:has-text("NVX")');
    const [fc] = await Promise.all([page.waitForEvent("filechooser"), page.click('#mx-lib .mx-lib-head button[title^="Dateien importieren"]')]);
    await fc.setFiles({ name: "ui-reset", mimeType: "application/octet-stream", buffer: Buffer.from("#!/bin/sh\necho reset\n") });
    await page.waitForSelector('#mx-lib .mx-item:has-text("ui-reset")');
    const imp = (await admin.get("/api/snippets")).json.find((x) => x.name === "ui-reset");
    assert.equal(imp.kind, "script");
    assert.equal(imp.category, "UI-Crestron/NVX");
    // Export als .txt über das Formatmenü
    await page.hover('#mx-lib .mx-item:has-text("ui-reset")');
    await page.click('#mx-lib .mx-item:has-text("ui-reset") button[title^="Als .txt"]');
    const [dl] = await Promise.all([page.waitForEvent("download"), page.click(".mx-menu .mx-menu-item >> nth=0")]);
    assert.equal(dl.suggestedFilename(), "ui-reset.txt");
    // Per Drag & Drop in einen anderen Ordner verschieben
    await page.dragAndDrop('#mx-lib .mx-item:has-text("ui-reset")', '#mx-lib .mx-folder:has-text("UI-Crestron") >> nth=0');
    await waitForCat(admin, "ui-reset", "UI-Crestron");
    // Suche filtert über Ordner hinweg
    await page.fill("#mx-lib .mx-search", "streamlocation");
    assert.equal(await page.locator("#mx-lib .mx-item").count(), 1);
    await page.context().close();
  });

  test("UI-26 Multi-Exec über Geräte-APIs: Umschalter, Senden/Empfangen, Einrichtungsdialog mit Hinweisen", async () => {
    const admin = await setupAdminApi();
    // simuliertes LW3-Gerät auf 127.0.0.1
    const net = await import("node:net");
    const srv = net.createServer((c) => c.on("data", (d) => {
      for (const line of d.toString().split("\r\n").filter(Boolean)) {
        const [sig] = line.split("#");
        c.write(`{${sig}\r\npr /.ProductName=UI-Matrix\r\n}\r\n`);
      }
    }));
    await new Promise((r) => srv.listen(0, "127.0.0.1", r));
    const dev = (await admin.post("/api/devices", { name: "UI LW3", host: "127.0.0.1", group: "UI-Halle", standards_manual: ["lightware"] })).json;
    await admin.put(`/api/devapi/${dev.id}`, { api: { kind: "lw3", port: srv.address().port } });
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-multiexec");
    await page.click("#mx-target-api");
    await page.waitForSelector('#multi-conn-list .da-row:has-text("UI LW3")');
    assert.ok(await page.isHidden("#mx-kind"), "Makro/Skript-Auswahl im API-Modus aus");
    await page.check('#multi-conn-list .da-row:has-text("UI LW3") input');
    assert.match(await page.textContent("#mx-api-syntax"), /Lightware LW3/);
    await page.fill("#multi-cmds", "GET /.ProductName");
    await page.click("#btn-multi-run");
    await page.waitForSelector(".da-result .da-recv");
    assert.equal(await page.textContent(".da-result .da-recv"), "pr /.ProductName=UI-Matrix");
    // Einrichtungsdialog: Hinweise je Art, Crestron zeigt die Einrichtung am Gerät
    await page.click('#multi-conn-list .da-row:has-text("UI LW3") .da-cfg');
    await page.waitForSelector("#modal-devapi:not(.hidden)");
    assert.match(await page.textContent("#devapi-hint"), /6107/);
    await page.selectOption("#devapi-kind", "crestron");
    await page.waitForSelector(".devapi-devsetup #btn-devapi-macro");
    assert.ok(await page.isDisabled("#btn-devapi-macro"), "ohne SSH-Verbindung zur Adresse gesperrt");
    await page.selectOption("#devapi-kind", "lw3");
    await page.click("#btn-devapi-test");
    await page.waitForSelector("#devapi-result.ok");
    // zurück auf SSH: alte Liste und Makro-Auswahl wieder da
    await page.click("#modal-devapi [data-close]");
    await page.click("#mx-target-ssh");
    assert.ok(await page.isVisible("#mx-kind"));
    srv.close();
    await page.context().close();
  });

  test("UI-20 Firmware: Reiter Installation und Installationsprotokoll (Formular, Vorlagen, Filter, Export)", async () => {
    const page = await newPage();
    await uiLogin(page);
    await page.click("#btn-firmware");
    await page.waitForSelector("#modal-firmware:not(.hidden) .fw-tabs:not(.hidden)");
    await page.click('[data-fw-tab="install"]');
    await page.waitForSelector("#fw-pane-install:not(.hidden) #fwi-fw");
    assert.ok(await page.isHidden("#fw-pane-repo"), "Ablage bleibt sichtbar");
    // Schnittstellen-Auswahl beginnt mit „Automatisch“ (LAN oder WLAN)
    // Liste wird nach dem Öffnen asynchron gefüllt (auf langsamen CI-Runnern später)
    await page.waitForFunction(() => document.querySelector("#fwi-iface")?.options.length > 0);
    assert.equal(await page.$eval("#fwi-iface", (s) => s.options[0].value), "");
    // Geplant → Zeitfeld erscheint mit Vorschlag
    await page.selectOption("#fwi-when-mode", "at");
    assert.ok(await page.isVisible("#fwi-at"));
    assert.ok((await page.inputValue("#fwi-at")).length >= 16);
    // Vorlage per Beispiel füllen: HTTP-Felder erscheinen, SSH-Feld verschwindet
    await page.evaluate(() => (document.querySelector("#fwi-tpl-details").open = true));
    await page.selectOption("#fwt-example", "api");
    assert.ok(await page.isVisible("#fwt-http-url"));
    assert.ok(await page.isHidden("#fwt-command"));
    assert.match(await page.inputValue("#fwt-http-body"), /\{url\}/);
    assert.match(await page.textContent("#fwt-ph"), /\{sha256\}/);
    await page.click('[data-fw-tab="log"]');
    await page.waitForSelector("#fw-pane-log:not(.hidden) #btn-fwl-csv");
    for (const sel of ["#btn-fwl-csv", "#btn-fwl-jsonl", "#btn-fwl-log", "#fwl-status", "#fwl-q"]) assert.ok(await page.isVisible(sel), sel);
    await page.context().close();
  });

  test("UI-28 Einstellungen (Admin-Menü): alle Parameter, Herkunft, Speichern mit Hinweis „nach Neustart“, Zurücksetzen, weitere Einstellungen, Bestätigungsleiste", async () => {
    const admin = await setupAdminApi();
    const page = await newPage();
    await uiLogin(page);
    // Platz in der Menüleiste: direkt rechts neben „Hilfe“
    assert.equal(await page.evaluate(() => document.querySelector("#btn-help").nextElementSibling?.id), "btn-appcfg");
    await page.click("#btn-appcfg");
    await page.waitForSelector("#modal-appcfg:not(.hidden) .acfg-row");
    // Alle Gruppen in der Navigation, PORT aus der Umgebung (Test-Harness), Netzwerkzugang gekennzeichnet
    assert.equal(await page.locator("#acfg-nav .acfg-nav-item").count(), 12);
    assert.match(await page.textContent("#acfg-row-PORT .acfg-head"), /Umgebung.*Netzwerkzugang/);
    assert.equal(await page.inputValue("#acfg-row-PORT input"), String(app.port));
    // Suche
    await page.fill("#acfg-filter", "PEER_");
    assert.equal(await page.locator(".acfg-row").count(), 6);
    await page.fill("#acfg-filter", "");
    // Ändern, speichern → „nach Neustart“, Neustart-Knopf; Wert landet im Backend
    await page.fill("#acfg-row-BACKUP_KEEP input", "6");
    assert.ok(await page.isVisible("#acfg-row-BACKUP_KEEP.dirty"));
    assert.match(await page.textContent("#acfg-dirty"), /1/);
    await page.click("#btn-acfg-save");
    await page.waitForSelector("#acfg-row-BACKUP_KEEP .acfg-badge.pending");
    assert.ok(await page.isVisible("#btn-acfg-restart"));
    const cfg = (await admin.get("/api/appconfig")).json;
    assert.equal(cfg.items.find((i) => i.key === "BACKUP_KEEP").saved, "6");
    // Ungültiger Wert: Fehlermeldung, nichts gespeichert
    await page.fill("#acfg-row-HEARTBEAT_INTERVAL input", "5");
    await page.click("#btn-acfg-save");
    await page.waitForSelector("#toast.error");
    assert.match(await page.textContent("#toast"), /HEARTBEAT_INTERVAL/);
    await page.click("#btn-acfg-discard");
    // Zurücksetzen → wieder Standard
    await page.click("#acfg-row-BACKUP_KEEP .acfg-ctl .btn");
    await page.click("#btn-acfg-save");
    await page.waitForFunction(() => !document.querySelector("#acfg-row-BACKUP_KEEP .acfg-badge.pending"));
    assert.equal((await admin.get("/api/appconfig")).json.items.find((i) => i.key === "BACKUP_KEEP").ui_set, false);
    // Nur-Umgebung-Parameter gesperrt
    assert.ok(await page.isDisabled("#acfg-row-DATA_DIR input"));
    // Weitere Einstellungen: Karte öffnet Logging → Einstellungen
    await page.click('[data-acfg-tab="more"]');
    assert.equal(await page.locator(".acfg-more-card").count(), 12);
    await page.locator(".acfg-more-card", { hasText: "Logging" }).click();
    await page.waitForSelector("#modal-logs:not(.hidden) #log-settings:not(.hidden)");
    assert.ok(await page.isHidden("#modal-appcfg"));
    // Bestätigungsleiste (Anzeige) mit Countdown
    await page.evaluate(() => applyGuardState({ active: true, remaining_s: 125, keys: ["PORT"] }));
    assert.match(await page.textContent("#acfg-guard-text"), /PORT.*2:0[45]/);
    await page.evaluate(() => applyGuardState(null));
    assert.ok(await page.isHidden("#acfg-guard"));
    await page.context().close();
    // Betrachter: kein Zahnrad
    await createUser(admin, "ui-einst", "Ui-Einst-2026").catch(() => {});
    const vp = await newPage();
    await uiLogin(vp, "ui-einst", "Ui-Einst-2026");
    assert.ok(await vp.isHidden("#btn-appcfg"));
    assert.ok(await vp.isHidden("#modal-appcfg"));
    await vp.context().close();
  });

  test("UI-29 Hinter einem Proxy unter /apps/av-pilot: Anmeldung, Terminal per WebSocket, Discovery-Hinweis ohne Host-Netz", async () => {
    const http = require("node:http");
    const net = require("node:net");
    const PFX = "/apps/av-pilot";
    // Telnet-Gegenstelle: Begrüßung, dann Echo
    const dev = net.createServer((c) => { c.write("HELLO-FROM-DEVICE\r\n"); c.on("data", (d) => c.write(d)); c.on("error", () => {}); });
    await new Promise((r) => dev.listen(0, "127.0.0.1", r));
    const app2 = await startApp({ env: { APP_ID: "10021", APP_NAME: "av-pilot", ALIGN_HOST_DIR: "/nicht/da", NETWORK_MODE: "bridge" } });
    const target = new URL(app2.base);
    // Proxy wie der Controller: nur PFX/… wird (ohne Präfix) weitergereicht, alles andere 404
    const rejected = [];
    const strip = (u) => (u === PFX ? "/" : u.startsWith(PFX + "/") ? u.slice(PFX.length) : null);
    const proxy = http.createServer((req, res) => {
      const path = strip(req.url);
      if (path === null) { rejected.push(req.url); res.writeHead(404); return res.end(); }
      const up = http.request({ host: target.hostname, port: target.port, path, method: req.method, headers: req.headers }, (r) => { res.writeHead(r.statusCode, r.headers); r.pipe(res); });
      up.on("error", () => { res.writeHead(502); res.end(); });
      req.pipe(up);
    });
    proxy.on("upgrade", (req, sock, head) => {
      const path = strip(req.url);
      if (path === null) { rejected.push("WS " + req.url); return sock.destroy(); }
      const up = net.connect(Number(target.port), target.hostname, () => {
        let h = `${req.method} ${path} HTTP/1.1\r\n`;
        for (let i = 0; i < req.rawHeaders.length; i += 2) h += `${req.rawHeaders[i]}: ${req.rawHeaders[i + 1]}\r\n`;
        up.write(h + "\r\n"); up.write(head); up.pipe(sock); sock.pipe(up);
      });
      up.on("error", () => sock.destroy());
      sock.on("error", () => up.destroy());
    });
    await new Promise((r) => proxy.listen(0, "127.0.0.1", r));
    const pbase = `http://127.0.0.1:${proxy.address().port}${PFX}`;
    try {
      const admin = await setupAdmin({ ...app2, base: pbase });
      await admin.put("/api/setup", { dismissed: true, done: { ports: true } }); // Einrichtungsassistent nicht automatisch (UI-37)
      const c = await admin.post("/api/connections", { id: "", name: "UI-Proxy-Telnet", protocol: "telnet", host: "127.0.0.1", port: dev.address().port, username: "", auth_method: "password", password: "", notes: "", post_login: [], forwards: [], allowed_groups: [] });
      assert.ok(c.status < 300, c.text);
      const page = await newPage();
      await page.goto(pbase + "/");
      await page.waitForSelector("#modal-login:not(.hidden)");
      await page.fill("#login-username", "admin");
      await page.fill("#login-password", ADMIN_PASSWORD);
      await page.click("#btn-login");
      await page.waitForSelector("#modal-login", { state: "hidden" });
      await page.click('.tree-conn:has-text("UI-Proxy-Telnet")');
      // Warnung „unverschlüsselt“ im eigenen Dialog der App bestätigen (seit v1.90 kein Browser-confirm)
      await page.click(".ui-dlg .ui-dlg-ok");
      await page.waitForFunction(() => /HELLO-FROM-DEVICE/.test(document.querySelector(".xterm-rows")?.textContent || ""), null, { timeout: 15000 });
      await page.click(".xterm");
      await page.keyboard.type("UI-PROXY-29");
      await page.waitForFunction(() => /UI-PROXY-29/.test(document.querySelector(".xterm-rows")?.textContent || ""), null, { timeout: 10000 });
      // Ohne Host-Netz: Hinweis im Discovery-Reiter
      await page.click("#btn-devices");
      await page.click("#dev-tab-disc");
      await page.waitForSelector("#disc-bridge-note", { state: "visible" });
      await page.click("#win-dev-close");
      await page.context().close();
      assert.deepEqual(rejected, [], "Aufrufe außerhalb des Basis-Pfads");
    } finally {
      proxy.close();
      dev.close();
      await app2.stop();
    }
  });

  test("UI-30 Benutzermenü: Sprache und Farbschema am Konto, gelten in jedem Browser", async () => {
    const admin = await setupAdminApi();
    await createUser(admin, "ui-pers", "Ui-Pers-2026").catch(() => {});
    const page = await newPage("de-DE");
    await uiLogin(page, "ui-pers", "Ui-Pers-2026");
    // Seit v1.90 steht alles Persönliche im Benutzermenü, die Hilfe hat keinen eigenen Reiter mehr
    assert.equal(await page.$('[data-help-tab="prefs"]'), null);
    await page.click("#btn-user-menu");
    await page.waitForSelector("#user-menu:not(.hidden) #umenu-lang");
    assert.match(await page.textContent("#umenu-lang option[value='']"), /Sprache des Browsers \(Deutsch\)/);
    assert.ok(await page.isVisible("#umenu-account"));
    // Sprache wählen → Seite lädt neu, Benutzermenü wieder offen, jetzt Englisch
    await Promise.all([page.waitForEvent("load"), page.selectOption("#umenu-lang", "en")]);
    await page.waitForSelector("#user-menu:not(.hidden) #umenu-lang");
    assert.equal((await page.textContent("#umenu-account")).trim().slice(0, 10), "My account");
    assert.equal(await page.inputValue("#umenu-lang"), "en");
    // Farbschema dunkel
    await page.click('[data-umenu-theme="dark"]');
    assert.equal(await page.getAttribute("html", "data-theme"), "dark");
    await page.waitForFunction(async () => (await (await fetch("/api/auth/status", { headers: { Authorization: "Bearer " + localStorage.getItem("avpilot_token") } })).json()).ui_theme === "dark");
    // „Mein Konto“ öffnet Sicherheit → Mein Konto mit dem Passwortfeld
    await page.click("#umenu-account");
    await page.waitForSelector("#modal-security:not(.hidden)");
    await page.waitForFunction(() => document.activeElement && document.activeElement.id === "sec-pw-cur");
    await page.context().close();
    // Anderer Browser (Französisch, ohne gespeicherte Werte): Konto-Vorgaben gelten
    const p2 = await newPage("fr-FR");
    await p2.goto(app.base + "/");
    await p2.waitForSelector("#modal-login:not(.hidden)");
    await p2.fill("#login-username", "ui-pers");
    await p2.fill("#login-password", "Ui-Pers-2026");
    await Promise.all([p2.waitForEvent("load"), p2.click("#btn-login")]);
    await p2.waitForSelector("#welcome");
    assert.equal(await p2.getAttribute("html", "lang"), "en");
    assert.equal(await p2.getAttribute("html", "data-theme"), "dark");
    await p2.click("#btn-user-menu");
    await p2.click('[data-umenu-theme="light"]');
    await p2.waitForFunction(async () => (await (await fetch("/api/auth/status", { headers: { Authorization: "Bearer " + localStorage.getItem("avpilot_token") } })).json()).ui_theme === "light");
    await p2.context().close();
  });

  test("UI-32 SSO-Anmeldung (OIDC) im echten Browser: Rückkehr vom IdP meldet an, ohne Inline-Skript", async () => {
    const idp = await oidcIdp();
    const app2 = await startApp();
    try {
      const admin = await setupAdmin(app2);
      const r = await admin.put("/api/oidc", { enabled: true, issuer: idp.issuer, client_id: idp.clientId, client_secret: null, scopes: "openid profile email", group_claim: "groups", auto_provision: true, default_groups: [], group_mapping: [] });
      assert.equal(r.status, 200, r.text);
      const page = await newPage();
      const csp = [];
      page.on("console", (m) => /Content Security Policy/i.test(m.text()) && csp.push(m.text()));
      await page.goto(app2.base + "/");
      await page.waitForSelector("#modal-login:not(.hidden)");
      await page.click("#btn-oidc-login");
      // IdP leitet zurück → Callback → App: Anmeldefenster verschwindet, Sitzung gehört alice
      await page.waitForURL((u) => u.origin === new URL(app2.base).origin && !u.pathname.startsWith("/api/"), { timeout: 20000 });
      await page.waitForFunction(() => !!localStorage.getItem("avpilot_token"), null, { timeout: 20000 }).catch(() => {});
      await page.waitForSelector("#modal-login", { state: "hidden", timeout: 20000 });
      const token = await page.evaluate(() => localStorage.getItem("avpilot_token"));
      assert.match(token || "", /^[0-9a-f]{32,}$/, "kein Sitzungs-Token im Browser");
      const st = await page.evaluate(async () => (await fetch("/api/auth/status", { headers: { Authorization: "Bearer " + localStorage.getItem("avpilot_token") } })).json());
      assert.equal(st.username, "alice");
      // Einmal-Code steht nicht mehr in der Adresszeile, keine CSP-Verstöße
      assert.doesNotMatch(page.url(), /oidc=/);
      assert.deepEqual(csp, []);
      await page.context().close();
    } finally {
      await app2.stop();
      await idp.close();
    }
  });

  test("UI-33 Alte Gruppenzuordnungen (Teilstring) sind markiert und lassen sich auf genauen Vergleich umstellen", async () => {
    let app2 = await startApp();
    try {
      let admin = await setupAdmin(app2);
      await admin.put("/api/setup", { dismissed: true, done: { ports: true } }); // Einrichtungsassistent nicht automatisch (UI-37)
      const g = (await admin.post("/api/user-groups", { name: "UI-Verzeichnis-Admins", admin: true })).json;
      await admin.put("/api/ldap/config", { enabled: false, server: "ad.example.test", port: 389, group_mapping_exact: [["Technik", g.id]] });
      await admin.put("/api/oidc", { enabled: false, issuer: "", client_id: "", group_mapping_exact: [["technik", g.id]] });
      // Stand wie vor dem Update: je eine Teilstring-Regel in auth.json
      await app2.stop({ keepData: true });
      const file = join(app2.dataDir, "auth.json");
      const auth = JSON.parse(readFileSync(file, "utf8"));
      auth.ldap.group_mapping = [["admin", g.id]];
      auth.oidc.group_mapping = [["admin", g.id]];
      writeFileSync(file, JSON.stringify(auth));
      app2 = await startApp({ dataDir: app2.dataDir });
      admin = client(app2.base, (await login(app2.base, "admin", ADMIN_PASSWORD)).json.token);
      const page = await newPage();
      await page.goto(app2.base + "/");
      await page.waitForSelector("#modal-login:not(.hidden)");
      await page.fill("#login-username", "admin");
      await page.fill("#login-password", ADMIN_PASSWORD);
      await page.click("#btn-login");
      await page.waitForSelector("#modal-login", { state: "hidden" });
      await page.click("#btn-security");
      // LDAP: alte Regel gelb markiert mit Hinweis, neue ohne Markierung
      await page.click("#sec-ldap-details > summary");
      await page.waitForSelector("#ldap-mapping-list .ldap-map-row.legacy");
      assert.equal(await page.locator("#ldap-mapping-list .ldap-map-row").count(), 2);
      assert.equal(await page.locator("#ldap-mapping-list .ldap-map-row.legacy").count(), 1);
      assert.match(await page.locator(".map-legacy-badge").innerText(), /Teilstring \(alt\)/);
      assert.equal(await page.locator("#ldap-map-legacy").isVisible(), true);
      // „Genau vergleichen“ → Markierung und Hinweis verschwinden; nach dem Speichern steht die Regel in der neuen Liste
      await page.locator("#ldap-mapping-list .ldap-map-row.legacy button", { hasText: "Genau vergleichen" }).click();
      await page.waitForFunction(() => !document.querySelector("#ldap-mapping-list .ldap-map-row.legacy") && document.querySelectorAll("#ldap-mapping-list .ldap-map-row").length === 2);
      assert.equal(await page.locator("#ldap-map-legacy").isVisible(), false);
      await page.click("#btn-ldap-save");
      await page.waitForFunction(() => [...document.querySelectorAll(".toast")].some((t) => /gespeichert/i.test(t.textContent)), null, { timeout: 10000 }).catch(() => {});
      let ldap;
      for (let i = 0; i < 40; i++) {
        ldap = (await admin.get("/api/ldap/config")).json.config;
        if (ldap.group_mapping.length === 0) break;
        await new Promise((r) => setTimeout(r, 250));
      }
      assert.deepEqual(ldap.group_mapping, []);
      assert.deepEqual(ldap.group_mapping_exact.map((m) => m[0]).sort(), ["Technik", "admin"]);
      // OIDC: alte Regel mit ~ am Zeilenanfang und Hinweis; ~ entfernen stellt um, neue ~-Zeile wird nicht übernommen
      await page.click("#sec-oidc-details > summary");
      await page.waitForFunction(() => document.querySelector("#oidc-group-mapping").value.includes("~admin="));
      assert.equal(await page.locator("#oidc-map-legacy").isVisible(), true);
      assert.equal(await page.inputValue("#oidc-group-mapping"), "~admin=UI-Verzeichnis-Admins\ntechnik=UI-Verzeichnis-Admins");
      await page.fill("#oidc-group-mapping", "admin=UI-Verzeichnis-Admins\n~neu=UI-Verzeichnis-Admins");
      await page.click("#btn-oidc-save");
      await page.waitForFunction(() => !document.querySelector("#oidc-group-mapping").value.includes("~"), null, { timeout: 10000 });
      assert.equal(await page.locator("#oidc-map-legacy").isVisible(), false);
      const oidc = (await admin.get("/api/oidc")).json;
      assert.deepEqual(oidc.group_mapping, []);
      assert.deepEqual(oidc.group_mapping_exact.map((m) => m[0]), ["admin", "neu"]);
      await page.context().close();
    } finally {
      await app2.stop();
    }
  });

  test("UI-31 Statusanzeige: Anzeige-Link anlegen, Seite ohne Anmeldung, barrierearm bedienbar, Quittier-Anmeldung", async () => {
    const admin = await setupAdminApi();
    await admin.post("/api/devices", { name: "UI-Status-Encoder", host: "198.51.100.71", group: "Halle 2" });
    const g = await admin.post("/api/user-groups", { name: "UI-Quittierer", ack_alerts: true });
    await createUser(admin, "ui-quitt", "Ui-Quitt-2026!", [g.json.id]).catch(() => {});
    await createUser(admin, "ui-nurlesen", "Ui-Lesen-2026!").catch(() => {});
    const page = await newPage();
    await uiLogin(page);
    // Geräte & Überwachung → Statusanzeige → Anzeige-Link anlegen
    await page.click("#btn-devices");
    await page.waitForSelector("#win-devices:not(.hidden)");
    await page.click("#btn-dev-status");
    await page.waitForSelector(".sbd-view .sbd-form");
    await page.fill(".sbd-view > .sbd-form input[type=text]", "UI-Wand");
    await page.click(".sbd-view > .sbd-form .btn.primary");
    await page.waitForSelector(".sbd-link:not(.hidden) input");
    const url = await page.inputValue(".sbd-link input");
    assert.match(url, /\/status#key=[0-9a-f]{64}$/);
    assert.equal(await page.locator(".sbd-card", { hasText: "UI-Wand" }).count(), 1);
    // LAN-Name und VLANs: Tabelle mit beschrifteten Feldern; Name für die erste Schnittstelle
    const nets = (await admin.get("/api/status/displays")).json.interfaces;
    let netName = null;
    if (nets.length) {
      netName = nets[0].name;
      const row = page.locator(".sbd-nets-table tbody tr", { hasText: netName }).first();
      await row.locator("input").nth(0).fill("UI-AV-Core");
      await row.locator("input").nth(1).fill("10, 20-22");
      await row.locator("button").click();
      await page.waitForFunction(async (n) => {
        const r = await fetch("/api/status/displays", { headers: { Authorization: "Bearer " + localStorage.getItem("avpilot_token") } });
        return (await r.json()).interfaces.find((i) => i.name === n).label === "UI-AV-Core";
      }, netName);
      assert.ok(await row.locator("input").nth(0).getAttribute("aria-label"));
    }
    await page.context().close();
    // Wandbildschirm: eigener Browser ohne Anmeldung
    const ctx = await browser.newContext({ locale: "de-DE", viewport: { width: 1600, height: 1000 } });
    const wall = await ctx.newPage();
    wall.on("pageerror", (e) => errors.push(`status: ${e.message}`));
    await wall.goto(url);
    await wall.waitForSelector(".sb-if");
    assert.ok(!wall.url().includes("key="), "Schlüssel bleibt in der Adresszeile");
    assert.equal(await wall.textContent("#sb-name"), "UI-Wand");
    assert.equal(await wall.getAttribute("html", "lang"), "de");
    // LAN-Name statt Schnittstellenname, VLANs zusammengefasst
    if (netName) {
      const lt = wall.locator(".sb-if", { hasText: "UI-AV-Core" });
      assert.equal(await lt.count(), 1);
      assert.match(await lt.textContent(), /VLANs 10, 20–22/);
      assert.ok(!(await lt.locator(".sb-if-head").textContent()).includes(netName), "Schnittstellenname statt LAN-Name");
    }
    // Gerät außerhalb der lokalen Netze → Kachel „Ohne Schnittstelle“; Zustand als Symbol UND Text
    const tile = wall.locator(".sb-if", { hasText: "Ohne Schnittstelle" });
    assert.equal(await tile.count(), 1);
    assert.match(await tile.textContent(), /Geräte/);
    for (const st of await wall.locator(".sb-if-state, .sb-dev-state").all()) {
      assert.ok((await st.locator("svg").count()) === 1 && (await st.textContent()).trim().length > 2, "Zustand ohne Symbol oder Text");
    }
    // Jeder Knopf hat einen zugänglichen Namen
    const unnamed = await wall.evaluate(() => [...document.querySelectorAll("button")].filter((b) => b.offsetParent && !(b.getAttribute("aria-label") || b.textContent.trim())).map((b) => b.id || b.className));
    assert.deepEqual(unnamed, []);
    // Tastatur: Schnittstelle filtern
    await tile.focus();
    await wall.keyboard.press("Enter");
    await wall.waitForFunction(() => document.querySelector('.sb-if[aria-pressed="true"]'));
    assert.match(await wall.textContent("#sb-dev-scope"), /Ohne Schnittstelle/);
    assert.ok(await wall.locator(".sb-dev", { hasText: "UI-Status-Encoder" }).count());
    await wall.waitForFunction(() => /Ohne Schnittstelle/.test(document.querySelector("#sb-live").textContent));
    // Schrift größer, Kontrast-Modus
    await wall.click("#sb-larger");
    assert.equal(await wall.evaluate(() => getComputedStyle(document.documentElement).fontSize), "20.25px");
    // Start wie die Darstellung der App in diesem Browser (seit v1.90), dann reihum bis Kontrast
    for (let i = 0; i < 3 && (await wall.getAttribute("html", "data-sb-theme")) !== "contrast"; i++) await wall.click("#sb-theme");
    assert.equal(await wall.getAttribute("html", "data-sb-theme"), "contrast");
    // Quittier-Anmeldung: ohne Recht abgewiesen, mit Recht angemeldet (Token nur im Speicher)
    await wall.click("#sb-login-btn");
    await wall.fill("#sb-user", "ui-nurlesen");
    await wall.fill("#sb-pass", "Ui-Lesen-2026!");
    await wall.click("#sb-login-ok");
    await wall.waitForFunction(() => document.querySelector("#sb-login-err").textContent.length > 5);
    assert.match(await wall.textContent("#sb-login-err"), /darf keine Alarme quittieren/);
    await wall.fill("#sb-user", "ui-quitt");
    await wall.fill("#sb-pass", "Ui-Quitt-2026!");
    await wall.click("#sb-login-ok");
    await wall.waitForSelector("#sb-acker:not(.hidden)");
    assert.match(await wall.textContent("#sb-acker"), /ui-quitt/);
    assert.equal(await wall.evaluate(() => localStorage.getItem("avpilot_token")), null, "Quittier-Anmeldung gespeichert");
    await wall.click("#sb-acker button");
    await wall.waitForSelector("#sb-acker", { state: "hidden" });
    // Widerruf: Seite zeigt „kein Zugang“
    const id = (await admin.get("/api/status/displays")).json.displays.find((d) => d.name === "UI-Wand").id;
    await admin.del(`/api/status/displays/${id}`);
    await wall.reload();
    await wall.waitForSelector("#sb-gate:not(.hidden)");
    assert.match(await wall.textContent("#sb-gate"), /widerrufen/);
    await ctx.close();
  });

  test("UI-34 SSH-CA: anlegen, Rolle speichern, eigenes Zertifikat herunterladen, Anmeldeart SSH-Zertifikat", async () => {
    const admin = await setupAdminApi();
    await admin.del("/api/sshca").catch(() => {});
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.click("#btn-keys");
    await page.click('[data-keys-tab="sshca"]');
    await page.waitForSelector("#keys-pane-sshca:not(.hidden) #btn-sshca-create");
    await page.click("#btn-sshca-create");
    await page.waitForSelector("#sshca-status .ca-card");
    assert.match(await page.textContent("#sshca-status"), /Benutzer-CA \(Fingerabdruck\)SHA256:/);
    // Rolle: Admin-Gruppe → Principals admin, pilot
    await page.click("#btn-sshca-role-add");
    await page.fill("#sshca-roles .sshca-role input >> nth=0", "admin, pilot");
    await page.click("#btn-sshca-save");
    await page.waitForFunction(() => /pilot/.test(document.querySelector("#sshca-mine-hint").textContent));
    assert.match(await page.textContent("#sshca-mine-hint"), /admin, pilot/);
    // eigenes Zertifikat zu einem eingefügten öffentlichen Schlüssel
    const kid = (await admin.post("/api/keys/generate", { name: "ui-sshca", key_type: "ed25519" })).json;
    await page.selectOption("#sshca-key", "");
    await page.fill("#sshca-pub", kid.public_key || (await admin.get("/api/state")).json.keys.find((k) => k.name === "ui-sshca").public_key);
    const [dl] = await Promise.all([page.waitForEvent("download"), page.click("#btn-sshca-mine")]);
    assert.match(dl.suggestedFilename(), /-cert\.pub$/);
    // Anmeldeart im Verbindungsdialog
    await page.click("#modal-keys [data-close]");
    await page.evaluate(() => openConnModal(null));
    await page.check("#auth-sshca");
    assert.equal(await page.isVisible("#wrap-sshca"), true);
    assert.equal(await page.isVisible("#wrap-password"), false);
    assert.equal(await page.isVisible("#wrap-key"), false);
    await page.context().close();
  });

  test("UI-35 Statusanzeige: Widgets verwalten, Auswahl im Nutzerprofil, Standard wiederherstellen", async () => {
    const admin = await setupAdminApi();
    await admin.put("/api/auth/prefs", { status_widgets: [] });
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.goto(app.base + "/status");
    await page.waitForSelector('#sb-grid .sb-w[data-w="totals"]');
    // Standard = bisherige Anzeige: Summen, Schnittstellen, Alarme, Geräte
    assert.deepEqual(await page.$$eval("#sb-grid .sb-w", (l) => l.map((e) => e.dataset.w)), ["totals", "ifaces", "alerts", "devices"]);
    await page.click("#sb-widgets");
    await page.waitForSelector("#sb-wdlg[open] #sb-wr-avail");
    // Jedes Bedienelement im Dialog hat einen Namen
    const unnamed = await page.evaluate(() => [...document.querySelectorAll("#sb-wdlg input, #sb-wdlg select, #sb-wdlg button")].filter((e) => e.offsetParent && !(e.labels?.length || e.getAttribute("aria-label") || e.textContent.trim())).map((e) => e.id || e.dataset.fk));
    assert.deepEqual(unnamed, []);
    // Verfügbarkeit einschalten, Breite „halb“, zwei Stellen nach oben; Geräte ausschalten
    await page.check("#sb-wr-avail");
    await page.selectOption("#sb-wr-avail-size", "half");
    await page.click('[data-fk="wm:up:avail"]');
    await page.click('[data-fk="wm:up:avail"]');
    await page.uncheck("#sb-wr-devices");
    await page.click("#sb-wdlg-ok");
    await page.waitForSelector("#sb-wdlg", { state: "hidden" });
    await page.waitForSelector('.sb-w[data-w="avail"].sz-half #sb-w-avail table, .sb-w[data-w="avail"].sz-half #sb-w-avail .sb-kpis3');
    assert.deepEqual(await page.$$eval("#sb-grid .sb-w", (l) => l.map((e) => e.dataset.w)), ["totals", "ifaces", "avail", "alerts"]);
    // Im Profil gespeichert, gilt nach Neuladen und in jedem Browser
    const prof = (await admin.get("/api/auth/status")).json.status_widgets;
    assert.deepEqual(prof.map((w) => w.id), ["totals", "ifaces", "avail", "alerts"]);
    assert.equal(prof[2].size, "half");
    const p2 = await newPage("de-DE");
    await uiLogin(p2);
    await p2.goto(app.base + "/status");
    await p2.waitForSelector('#sb-grid .sb-w[data-w="avail"]');
    assert.equal(await p2.locator('#sb-grid .sb-w[data-w="devices"]').count(), 0);
    await p2.context().close();
    // Standard wiederherstellen
    await page.click("#sb-widgets");
    await page.click("#sb-wdlg-default");
    await page.click("#sb-wdlg-ok");
    await page.waitForSelector('#sb-grid .sb-w[data-w="devices"]');
    assert.equal(await page.locator('#sb-grid .sb-w[data-w="avail"]').count(), 0);
    assert.equal((await admin.get("/api/auth/status")).json.status_widgets ?? null, null);
    await page.context().close();
  });

  test("UI-36 Inventarliste nach Gruppen: Summen je Gruppe, Gliederung, Spalten, CSV-Export, Druckansicht", async () => {
    const admin = await setupAdminApi();
    const mk = async (name, host, group) => {
      const r = await admin.post("/api/devices", { name, host, group });
      assert.equal(r.status, 200, JSON.stringify(r.json));
      return r.json.id || (r.json.device && r.json.device.id);
    };
    const ids = [
      await mk("INV Kamera 1", "192.0.2.201", "INV Halle/Bühne"),
      await mk("INV Kamera 2", "192.0.2.202", "INV Halle/Bühne"),
      await mk("INV Mischpult", "192.0.2.203", "INV Halle/FOH"),
      await mk("=INV Formel", "192.0.2.204", "INV Foyer"),
    ];
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.evaluate(() => openDevicesModal("devices"));
    await page.click("#btn-dev-inventory");
    await page.waitForSelector("#inv-sum");
    // Gruppe „INV Halle“ (mit Untergruppen): je Untergruppe eine Zeile mit Anzahl, Summe 3
    await page.selectOption("#inv-group", "INV Halle");
    const rows = () => page.$$eval("#inv-sum tbody tr", (l) => l.map((tr) => [tr.cells[0].textContent.trim(), tr.cells[1].textContent.trim(), tr.cells[2].textContent.trim()]));
    assert.deepEqual(await rows(), [["1", "INV Halle / Bühne", "2"], ["2", "INV Halle / FOH", "1"]]);
    assert.match(await page.textContent("#inv-sum tfoot"), /Gesamt \(2 Gruppen\)\s*3/);
    assert.equal(await page.locator("#inv-body .inv-group").count(), 2);
    // Nur oberste Ebene: Untergruppen zusammengefasst
    await page.selectOption("#inv-depth", "top");
    assert.deepEqual(await rows(), [["1", "INV Halle", "3"]]);
    // Jedes Bedienelement hat einen Namen
    const unnamed = await page.evaluate(() => [...document.querySelectorAll(".inv-tools select, .inv-tools input, .inv-tools button")].filter((e) => e.offsetParent && !(e.labels?.length || e.title || e.getAttribute("aria-label") || e.placeholder || e.textContent.trim())).map((e) => e.id));
    assert.deepEqual(unnamed, []);
    // Spalte „Seriennummer“ zuschalten (bleibt gespeichert), „Standort“ ab
    await page.click("#inv-cols summary");
    await page.check('#inv-cols input[value="serial"]');
    await page.uncheck('#inv-cols input[value="location"]');
    const heads = await page.$$eval("#inv-body .inv-table thead th", (l) => l.map((e) => e.textContent));
    assert.ok(heads.includes("Seriennummer") && !heads.includes("Standort"), heads.join("|"));
    // CSV: BOM, Semikolon, Gruppe + Gruppenpfad, Formel-Anfang entschärft
    await page.selectOption("#inv-group", "");
    await page.fill("#inv-filter", "INV ");
    const [dl] = await Promise.all([page.waitForEvent("download"), page.click("#btn-inv-csv")]);
    assert.match(dl.suggestedFilename(), /^av-pilot-inventar-\d{4}-\d{2}-\d{2}\.csv$/);
    const csv = readFileSync(await dl.path(), "utf8");
    assert.equal(csv.charCodeAt(0), 0xfeff);
    const lines = csv.slice(1).trim().split("\r\n");
    assert.match(lines[0], /^"Gruppe";"Gruppenpfad";"Name";/);
    assert.equal(lines.length, 5, csv);
    assert.ok(lines.some((l) => l.startsWith('"INV Halle";"INV Halle/FOH";"INV Mischpult"')), csv);
    assert.ok(lines.some((l) => l.includes(`"'=INV Formel"`)), csv);
    // Druckansicht (PDF): Deckblatt, Übersicht, Verzeichnis A–Z, je Gruppe ein Abschnitt; danach wieder entfernt
    await page.evaluate(() => { window.print = () => { const r = document.getElementById("inv-print"); window.__invPrint = { cover: r.querySelectorAll(".inv-p-cover").length, groups: r.querySelectorAll(".inv-p-group").length, idx: r.querySelector(".inv-p-index")?.textContent || "", page: document.getElementById("inv-print-page")?.textContent || "" }; }; });
    await page.click("#btn-inv-print");
    await page.waitForFunction(() => window.__invPrint);
    const pr = await page.evaluate(() => window.__invPrint);
    assert.equal(pr.cover, 1);
    assert.equal(pr.groups, 2);
    assert.match(pr.idx, /INV Mischpult/);
    assert.match(pr.page, /@page :first/);
    assert.match(pr.page, /counter\(page\)/);
    await page.evaluate(() => window.dispatchEvent(new Event("afterprint")));
    assert.equal(await page.locator("#inv-print").count(), 0);
    assert.equal(await page.locator("#inv-print-page").count(), 0);
    // Zeilenklick öffnet das Gerät
    await page.click('#inv-body .inv-table td:text-is("INV Mischpult")');
    await page.waitForSelector(".dev-head-name");
    assert.equal((await page.textContent(".dev-head-name")).trim(), "INV Mischpult");
    await page.context().close();
    for (const id of ids) await admin.del(`/api/devices/${id}`);
  });

  test("UI-37 Einrichtungsassistent: Status je Schritt, Ports-Erklärung, Hinweis abhaken, Sprung in Dialog und zurück, Abschließen", async () => {
    const admin = await setupAdminApi();
    await admin.put("/api/setup", { reset: true });
    const page = await newPage("de-DE");
    await uiLogin(page);
    // Erscheint automatisch beim ersten offenen Schritt (nach dem Zurücksetzen: Willkommen)
    await page.waitForSelector("#modal-setup:not(.hidden)");
    assert.equal(await page.getAttribute("#setup-nav .active", "data-step"), "welcome");
    assert.equal(await page.locator("#setup-nav [data-step]").count(), 11);
    // Schritt „Ports“: je Dienst eine Zeile mit Port und verständlicher Erklärung
    await page.click('#setup-nav [data-step="ports"]');
    await page.waitForSelector("#setup-body .setup-ports-box li");
    assert.match(await page.textContent("#setup-body .setup-facts"), /Weboberfläche/);
    assert.match(await page.textContent("#setup-body .setup-ports-box"), /Administratorrechte/);
    assert.ok(await page.locator('#setup-nav [data-step="mail"] .setup-pill.st-open').count(), "E-Mail nicht als offen markiert");
    // Hinweis-Schritt „Netzwerk“ von Hand abhaken
    await page.click('#setup-nav [data-step="network"]');
    await Promise.all([
      page.waitForResponse((r) => r.url().endsWith("/api/setup") && r.request().method() === "PUT"),
      page.check("#setup-body .setup-manual input"),
    ]);
    await page.waitForSelector('#setup-nav [data-step="network"] .setup-pill.st-ok');
    assert.ok((await admin.get("/api/setup")).json.progress.done.includes("network"));
    // Aktion öffnet den passenden Dialog, die Leiste führt zurück
    await page.click('#setup-nav [data-step="mail"]');
    await page.click("#setup-body .setup-acts button");
    await page.waitForSelector("#setup-bar:not(.hidden)");
    assert.ok(await page.locator("#modal-setup.hidden").count());
    await page.click("#btn-setup-back");
    await page.waitForSelector("#modal-setup:not(.hidden)");
    assert.equal(await page.getAttribute("#setup-nav .active", "data-step"), "mail");
    // Bis zum Ende blättern und abschließen
    await page.click('#setup-nav [data-step="done"]');
    await page.click("#btn-setup-finish");
    await page.waitForSelector("#modal-setup", { state: "hidden" });
    const p = (await admin.get("/api/setup")).json.progress;
    assert.ok(p.finished_at > 0 && p.dismissed, JSON.stringify(p));
    await page.context().close();
  });

  test("UI-38 Passwortwechsel: Wiederholung mit Live-Vergleich, Auge 30 Sekunden, Admin-Dialog Passwort zurücksetzen", async () => {
    const admin = await setupAdminApi();
    await createUser(admin, "ui-pwtest", "erstes-pw-123");
    const page = await newPage("de-DE");
    await page.clock.install();
    await uiLogin(page);
    await page.click("#btn-security");
    await page.waitForSelector("#modal-security:not(.hidden)");
    // Mein Konto: Vergleich live, ohne Absenden
    await page.fill("#sec-pw-new", "neues-pw-123");
    await page.fill("#sec-pw-new2", "neues-pw-12");
    assert.match(await page.getAttribute("#sec-pw-new2-match", "class"), /\bbad\b/);
    assert.equal((await page.textContent("#sec-pw-new2-match")).trim(), "Passwörter stimmen nicht überein");
    await page.fill("#sec-pw-new2", "neues-pw-123");
    assert.match(await page.getAttribute("#sec-pw-new2-match", "class"), /\bok\b/);
    assert.equal((await page.textContent("#sec-pw-new2-match")).trim(), "Passwörter stimmen überein");
    await page.fill("#sec-pw-new", "neues-pw-1234");
    assert.match(await page.getAttribute("#sec-pw-new2-match", "class"), /\bbad\b/, "Änderung im ersten Feld nicht verglichen");
    // Auge: 30 Sekunden sichtbar, dann automatisch verdeckt; zweiter Klick verdeckt sofort
    const eye = '[data-pw-eye="sec-pw-new"]';
    assert.equal(await page.getAttribute(eye, "title"), "Passwort 30 Sekunden anzeigen");
    await page.click(eye);
    assert.equal(await page.getAttribute("#sec-pw-new", "type"), "text");
    assert.equal(await page.getAttribute(eye, "aria-pressed"), "true");
    await page.clock.runFor(29000);
    assert.equal(await page.getAttribute("#sec-pw-new", "type"), "text", "Auge vor Ablauf von 30 s verdeckt");
    await page.clock.runFor(1500);
    assert.equal(await page.getAttribute("#sec-pw-new", "type"), "password", "Auge nach 30 s nicht verdeckt");
    assert.equal(await page.getAttribute(eye, "aria-pressed"), "false");
    await page.click(eye);
    await page.click(eye);
    assert.equal(await page.getAttribute("#sec-pw-new", "type"), "password");
    // Admin: Passwort zurücksetzen im eigenen Dialog statt Browser-Abfrage
    const card = page.locator("#users-list .user-row").filter({ has: page.locator('.ucard-uname:text-is("ui-pwtest")') });
    await card.locator('button[title^="Neues Passwort"]').click();
    await page.waitForSelector("#modal-resetpw:not(.hidden)");
    assert.match(await page.textContent("#rp-user"), /ui-pwtest/);
    assert.equal(await page.isDisabled("#btn-rp-save"), true);
    await page.fill("#rp-pass", "zweites-pw-123");
    await page.fill("#rp-pass2", "zweites-pw-12");
    assert.equal(await page.isDisabled("#btn-rp-save"), true, "Speichern trotz Abweichung möglich");
    assert.match(await page.getAttribute("#rp-pass2-match", "class"), /\bbad\b/);
    await page.click('[data-pw-eye="rp-pass2"]');
    assert.equal(await page.getAttribute("#rp-pass2", "type"), "text");
    await page.fill("#rp-pass2", "zweites-pw-123");
    assert.match(await page.getAttribute("#rp-pass2-match", "class"), /\bok\b/);
    await page.click("#btn-rp-save");
    await page.waitForSelector("#modal-resetpw", { state: "hidden" });
    assert.equal((await login(app.base, "ui-pwtest", "zweites-pw-123")).status, 200, "neues Passwort greift nicht");
    // Benutzer anlegen hat jetzt ebenfalls Augen und den Vergleich
    await page.click("#btn-new-user-sec");
    await page.waitForSelector("#modal-user:not(.hidden)");
    assert.equal(await page.isVisible('[data-pw-eye="nu-pass"]'), true);
    assert.equal(await page.isVisible('[data-pw-eye="nu-pass2"]'), true);
    await page.fill("#nu-pass", "abcdefgh1");
    await page.fill("#nu-pass2", "abcdefgh1");
    assert.match(await page.getAttribute("#nu-pass2-match", "class"), /\bok\b/);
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
  if (r.status !== 200) await apiAdmin.put("/api/setup", { dismissed: true, done: { ports: true } });
  return apiAdmin;
}

async function waitForCat(admin, name, cat) {
  for (let i = 0; i < 40; i++) {
    const s = (await admin.get("/api/snippets")).json.find((x) => x.name === name);
    if (s && s.category === cat) return;
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`${name} nicht nach ${cat} verschoben`);
}
