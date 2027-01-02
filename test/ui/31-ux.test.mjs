// UI-5x: Browser-Tests der Nutzerführung seit v1.93 (Nutzeraudit Teil 2, Punkte 30–57):
// Übersicht auf der Startseite, Alarmliste, Meldungen, Suche, Mehrfachauswahl, Löschen mit
// Rückgängig, Einrichtungsassistent, Hilfe passend zur Stelle, Anleitung „ux“. Eigene App-Instanz.
import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { startApp, setupAdmin, ADMIN_PASSWORD, waitFor } from "../lib/harness.mjs";

const require = createRequire(import.meta.url);
let chromium;
try {
  ({ chromium } = require("playwright"));
} catch {
  chromium = null;
}
const opt = chromium ? {} : { skip: "Playwright fehlt (cd test && npm ci && npx playwright install chromium)" };

let app, browser, admin;
// Assistent nicht von selbst zeigen. Der Schritt „Ports“ wird dazu bestätigt: Laufen zwei Testdateien
// gleichzeitig, weicht die zweite App auf freie Ports aus, und eine unbestätigte Port-Anpassung öffnet
// den Assistenten trotz „nicht mehr automatisch zeigen“ bei jeder Anmeldung.
const QUIET_SETUP = { dismissed: true, done: { ports: true } };
const errors = [];

async function newPage(locale = "de-DE") {
  const ctx = await browser.newContext({ locale, viewport: { width: 1440, height: 900 } });
  const page = await ctx.newPage();
  page.on("pageerror", (e) => errors.push(`${locale}: ${e.message}`));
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

describe("Nutzerführung im Browser", opt, () => {
  before(async () => {
    app = await startApp();
    admin = await setupAdmin(app);
    // Der Einrichtungsassistent soll die Tests nicht überdecken (UI-54 prüft ihn eigens)
    await admin.put("/api/setup", QUIET_SETUP);
    browser = await chromium.launch();
  });
  after(async () => {
    if (browser) await browser.close();
    if (app) await app.stop();
  });

  test("UI-50 Übersicht: Startseite zeigt den Zustand aller Geräte, Alarmzahl im Tab-Titel, Gruppen mit Sammelzustand, Störungen zuerst, Statusanzeige-Knopf", async () => {
    const re = await admin.post("/api/demo/leitstelle/load", { days: 1 });
    assert.equal(re.status, 200, re.text);
    let bad;
    await waitFor(async () => {
      const d = (await admin.get("/api/devices")).json.devices;
      bad = d.filter((x) => x.alarm && ["crit", "warn"].includes(x.alarm.level));
      return bad.length > 0;
    }, { timeout: 90000, what: "Demo-Gerät mit offenem Alarm" });
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.waitForSelector("#welcome .ov-state");
    await page.waitForFunction(() => /^\(\d+\) /.test(document.title), null, { timeout: 20000 });
    const cls = await page.getAttribute("#welcome .ov-state", "class");
    assert.ok(/crit|warn/.test(cls), `Zustandszeile: ${cls}`);
    assert.ok(await page.locator("#welcome .ov-row").count(), "Liste der Geräte mit Störung fehlt");
    assert.ok(await page.locator("#welcome .ov-kpi").count() >= 6);
    assert.ok(await page.isVisible("#btn-status"), "Statusanzeige-Knopf in der Kopfleiste");
    // Klick auf ein gestörtes Gerät öffnet seine Geräteansicht als Reiter
    const tabs = await page.locator("#tabbar .tab").count();
    await page.click("#welcome .ov-row >> nth=0");
    await page.waitForFunction((n) => document.querySelectorAll("#tabbar .tab").length > n, tabs);
    await page.evaluate(() => openDevicesModal("devices"));
    await page.waitForSelector("#win-devices:not(.hidden) #dev-tree .dev-row");
    // Gruppen tragen den Sammelzustand, Störungen stehen oben
    assert.ok(await page.locator("#dev-tree .dev-roll").count(), "Sammelzustand an der Gruppe fehlt");
    const first = await page.locator("#dev-tree .dev-row").first().innerText();
    assert.ok(bad.some((d) => first.includes(d.name)), `erstes Gerät im Baum: ${first}`);
    // „Nur Störungen“ blendet die übrigen aus
    const all = await page.locator("#dev-tree .dev-row").count();
    await page.click("#dev-tree-prob .tree-prob-btn >> nth=1");
    const only = await page.locator("#dev-tree .dev-row").count();
    assert.ok(only >= 1 && only < all, `nur Störungen: ${only} von ${all}`);
    await page.click("#dev-tree-prob .tree-prob-btn >> nth=1");
    await page.context().close();
  });

  test("UI-51 Alarmliste: Ausfall in Klartext, Filter, Quittieren mit Vermerk, alle sichtbaren quittieren", async () => {
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.evaluate(() => openAlertList());
    await page.waitForSelector(".alert-tools");
    const rows = await page.locator(".alert-table tbody tr").count();
    assert.ok(rows >= 1, "keine offenen Alarme in der Liste");
    assert.ok(!/·\s*1\s*\(Schwelle 0\)/.test(await page.innerText(".alert-table")), "Ausfall steht noch als „1 (Schwelle 0)“ da");
    // Filter ohne Treffer zeigt einen Hinweis, kein leeres Feld
    await page.fill('.alert-tools input[type="search"]', "gibt-es-nicht-xyz");
    await page.waitForSelector(".alert-table", { state: "detached" });
    assert.ok((await page.innerText("#dev-detail")).includes("Kein Alarm passt zum Filter"));
    await page.fill('.alert-tools input[type="search"]', "");
    await page.waitForSelector(".alert-table");
    // Vermerk + Sammel-Quittieren
    await page.fill(".alert-note-in", "Techniker ist unterwegs");
    await page.click(".alert-tools button");
    await page.click(".ui-dlg-ok");
    await page.waitForSelector(".alert-table .alert-note");
    assert.equal(await page.locator(".alert-table .alert-note").first().innerText(), "Techniker ist unterwegs");
    const left = (await admin.get("/api/alerts?active=1")).json.alerts.filter((a) => !a.acked_at && !a.ended);
    assert.equal(left.length, 0, "nach dem Sammel-Quittieren sind noch Alarme offen und unquittiert");
    await page.context().close();
    assert.equal((await admin.post("/api/demo/leitstelle/remove")).status, 200);
  });

  test("UI-52 Meldungen und Suche: Fehlermeldung bleibt stehen und steht im Verlauf, Strg+K findet Verbindung, Gerät und Funktion", async () => {
    const r = await admin.post("/api/devices", { name: "Suchgerät Foyer", host: "192.0.2.77", group: "UX" });
    assert.equal(r.status, 200, r.text);
    const page = await newPage("de-DE");
    await uiLogin(page);
    // Fehler bleibt stehen, bis er weggeklickt wird; die Glocke merkt ihn sich
    await page.evaluate(() => toast("Testfehler bleibt", "error"));
    await page.waitForTimeout(6500);
    assert.ok(await page.isVisible("#toast"), "Fehlermeldung ist nach 6 s verschwunden");
    await page.click("#toast .toast-close");
    await page.waitForSelector("#toast", { state: "hidden" });
    await page.click("#btn-notes");
    assert.ok((await page.innerText("#notes-list")).includes("Testfehler bleibt"));
    await page.keyboard.press("Escape");
    // Suche über alles
    await page.keyboard.press("Control+k");
    await page.waitForSelector("#ux-search-q");
    await page.keyboard.type("suchgerät");
    await page.waitForSelector(".ux-search-item");
    assert.ok((await page.innerText(".ux-search-list")).includes("Suchgerät Foyer"));
    await page.keyboard.press("Enter");
    await page.waitForSelector("#win-devices:not(.hidden) #dev-tree .dev-row.active");
    assert.ok((await page.innerText("#dev-tree .dev-row.active")).includes("Suchgerät Foyer"));
    await page.click("#win-dev-close");
    await page.click("#btn-search");
    await page.keyboard.type("firmware");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#modal-firmware:not(.hidden)");
    await page.keyboard.press("Escape");
    // Esc schließt die Suche, ohne etwas zu öffnen
    await page.keyboard.press("Control+k");
    await page.waitForSelector("#ux-search");
    await page.keyboard.press("Escape");
    await page.waitForSelector("#ux-search", { state: "detached" });
    await page.context().close();
  });

  test("UI-53 Geräte: Pflichtfelder mit Hinweis, Gruppenauswahl, Standards eingeklappt, Mehrfachauswahl ändert die Gruppe, Löschen mit Rückgängig", async () => {
    for (const [n, h] of [["Bulk A", "192.0.2.81"], ["Bulk B", "192.0.2.82"]]) {
      const r = await admin.post("/api/devices", { name: n, host: h, group: "UX" });
      assert.equal(r.status, 200, r.text);
    }
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.evaluate(() => openDevicesModal("devices"));
    await page.click("#btn-dev-new");
    await page.waitForSelector("#dv-name");
    assert.equal(await page.getAttribute("#dv-name", "aria-required"), "true");
    assert.ok(await page.locator("#dv-group-list option").count() >= 1, "Gruppenauswahl leer");
    assert.equal(await page.locator(".ux-std-details[open]").count(), 0, "Standards sind nicht eingeklappt");
    await page.click(".dev-actions .btn.primary");
    await page.waitForSelector("#toast.error");
    assert.ok((await page.innerText("#toast")).includes("Bitte ausfüllen"));
    await page.click("#toast .toast-close");
    // Mehrfachauswahl: zwei Geräte in eine andere Gruppe
    await page.click("#dev-tree-prob .tree-prob-btn >> nth=2");
    await page.waitForSelector("#dev-bulk");
    await page.click('#dev-tree .dev-row:has-text("Bulk A")');
    await page.click('#dev-tree .dev-row:has-text("Bulk B")');
    assert.ok((await page.innerText("#dev-bulk .dev-bulk-n")).startsWith("2 "));
    await page.click("#dev-bulk >> text=Gruppe ändern");
    await page.fill(".ui-dlg input", "UX/Neu");
    await page.click(".ui-dlg-ok");
    await page.waitForFunction(() => DEV.list.filter((d) => d.group === "UX/Neu").length === 2);
    // Die Auswahl bleibt nach der Aktion bestehen. Löschen: erst nach der Bedenkzeit, „Rückgängig“ behält alles
    assert.ok((await page.innerText("#dev-bulk .dev-bulk-n")).startsWith("2 "));
    await page.click("#dev-bulk >> text=Löschen");
    await page.click(".ui-dlg-ok");
    await page.waitForSelector("#ux-undo .ux-undo-item");
    assert.equal(await page.locator('#dev-tree .dev-row:has-text("Bulk A")').count(), 0, "Gerät steht während der Bedenkzeit noch im Baum");
    await page.click("#ux-undo button");
    await page.waitForSelector('#dev-tree .dev-row:has-text("Bulk A")');
    assert.equal((await admin.get("/api/devices")).json.devices.filter((d) => d.name.startsWith("Bulk ")).length, 2, "Rückgängig hat nicht alles behalten");
    // ohne Rückgängig wird nach der Bedenkzeit wirklich gelöscht
    await page.click('#dev-tree .dev-row:has-text("Bulk A")');
    await page.click("#dev-bulk >> text=Löschen");
    await page.click(".ui-dlg-ok");
    await page.waitForSelector("#ux-undo .ux-undo-item");
    await page.waitForSelector("#ux-undo .ux-undo-item", { state: "detached", timeout: 15000 });
    await page.waitForFunction(() => !DEV.list.some((d) => d.name === "Bulk A"));
    assert.equal((await admin.get("/api/devices")).json.devices.filter((d) => d.name === "Bulk A").length, 0);
    await page.click("#dev-bulk >> text=Fertig");
    await page.context().close();
  });

  test("UI-54 Führung: Assistent kommt nur beim ersten Mal je Konto von selbst (auch in neuem Browser), Startseite erinnert; Hilfe passend zur Stelle; Sicherung mit Empfehlung; Verbindung duplizieren; Schwellwerte in Reitern", async () => {
    await admin.put("/api/setup", { reset: true });
    await admin.put("/api/setup", { done: { ports: true } }); // sonst öffnet eine Port-Anpassung den Assistenten bei jeder Anmeldung
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.waitForSelector("#modal-setup:not(.hidden)");
    assert.ok(await page.locator("#setup-body .setup-head .setup-prio").count(), "Dringlichkeit am Schritt fehlt");
    await page.click("#btn-setup-later");
    // zweite Anmeldung im selben Browser: kein Assistent, dafür der Hinweis auf der Startseite
    await page.reload();
    await page.waitForSelector("#welcome .ov-setup");
    assert.ok(await page.locator("#modal-setup.hidden").count(), "Assistent öffnet sich erneut von selbst");
    // „gesehen“ steht am Konto: auch ein neuer Browser öffnet ihn nicht erneut (seit 2.0.1)
    assert.ok((await admin.get("/api/setup")).json.progress.seen_by.includes("admin"), "„gesehen“ nicht am Konto gespeichert");
    const other = await newPage("de-DE");
    await uiLogin(other);
    await other.waitForSelector("#welcome .ov-setup");
    await other.waitForTimeout(500);
    assert.ok(await other.locator("#modal-setup.hidden").count(), "Assistent öffnet sich in einem neuen Browser erneut");
    await other.context().close();
    await page.click("#welcome .ov-setup button");
    await page.waitForSelector("#modal-setup:not(.hidden)");
    await page.keyboard.press("Escape");
    // F1 im Sicherungsdialog öffnet die Anleitung zur Sicherung
    await page.click("#btn-archive");
    await page.waitForSelector("#modal-archive:not(.hidden)");
    assert.ok(await page.isVisible("#modal-archive .ux-bk-rec"));
    assert.equal(await page.locator("#modal-archive .ux-adv[open]").count(), 0, "„Erweitert“ ist aufgeklappt");
    assert.equal(await page.locator("#modal-archive .ux-adv > details").count(), 3);
    await page.keyboard.press("F1");
    await page.waitForSelector("#modal-help:not(.hidden) .help-guide-head");
    assert.ok((await page.innerText("#help-guides .help-guide-head")).includes("Komplett-Sicherung"));
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    // Verbindung duplizieren
    const c = await admin.post("/api/connections", { id: "", name: "Dup Quelle", protocol: "ssh", host: "192.0.2.90", port: 22, username: "u", auth_method: "password", password: "", notes: "", post_login: [], forwards: [] });
    assert.equal(c.status, 200, c.text);
    await page.reload();
    await page.waitForSelector("#welcome");
    await page.evaluate(() => openConnModal(S.connections.find((x) => x.name === "Dup Quelle")));
    await page.click("#btn-dup-conn");
    await page.waitForFunction(() => document.querySelector("#f-name").value === "Dup Quelle (Kopie)");
    assert.equal(await page.inputValue("#f-host"), "192.0.2.90");
    assert.ok(await page.locator("#btn-dup-conn.hidden").count());
    await page.click("#btn-save-conn");
    await page.waitForSelector("#modal-conn", { state: "hidden" });
    assert.equal((await admin.get("/api/state")).json.connections.filter((x) => x.name.startsWith("Dup Quelle")).length, 2);
    // Schwellwerte: Reiter statt einer langen Seite, auf „Zusätzliche Alarmkanäle“ kein zweiter Speicherknopf
    await page.evaluate(() => openDevicesModal("devices"));
    await page.click("#btn-dev-thresholds");
    await page.waitForSelector(".ux-tabs .help-tab");
    assert.equal(await page.locator(".ux-tabs .help-tab").count(), 5);
    assert.equal(await page.locator(".thr-view > .thr-section:not(.hidden)").count(), 1);
    await page.click(".ux-tabs .help-tab >> nth=2");
    assert.ok(await page.locator(".thr-view > .thr-save.hidden").count(), "Speicherleiste auf dem Kanäle-Reiter sichtbar");
    await admin.put("/api/setup", QUIET_SETUP);
    await page.context().close();
  });

  test("UI-56 Benutzer wird nach der Rückfrage sofort gelöscht; Verbindung löschen und in der Bedenkzeit neu laden löscht wirklich; F1 im Gerätefenster öffnet die bebilderte Anleitung zur Übersicht (auch auf Finnisch)", async () => {
    const u = await admin.post("/api/users", { username: "probe56", password: "Probe-Nutzer-2026!", groups: [] });
    assert.equal(u.status, 200, u.text);
    const c = await admin.post("/api/connections", { id: "", name: "Weg56", protocol: "ssh", host: "192.0.2.91", port: 22, username: "u", auth_method: "password", password: "", notes: "", post_login: [], forwards: [] });
    assert.equal(c.status, 200, c.text);
    const page = await newPage("de-DE");
    await uiLogin(page);
    await page.click("#btn-security");
    const row = page.locator(".user-row", { hasText: "probe56" });
    await row.waitFor();
    await row.locator("button.danger").last().click();
    await page.click(".ui-dlg-ok");
    // keine Bedenkzeit: das Konto ist sofort weg
    await waitFor(async () => !(await admin.get("/api/users")).json.some((x) => x.username === "probe56"), { timeout: 3000, what: "Benutzer sofort gelöscht" });
    assert.equal(await page.locator("#ux-undo .ux-undo-item").count(), 0, "Bedenkzeit beim Benutzer");
    await page.keyboard.press("Escape");
    // Verbindung: Bedenkzeit läuft, Seite wird neu geladen → die Löschung wird trotzdem ausgeführt
    await page.evaluate(async () => { const x = S.connections.find((k) => k.name === "Weg56"); UX.deferDelete(x.name, ["conn:" + x.id], () => api(`/api/connections/${x.id}`, { method: "DELETE", keepalive: true }), () => loadState()); });
    await page.waitForSelector("#ux-undo .ux-undo-item");
    assert.ok((await admin.get("/api/state")).json.connections.some((x) => x.name === "Weg56"), "schon vor Ablauf gelöscht");
    await page.reload();
    await waitFor(async () => !(await admin.get("/api/state")).json.connections.some((x) => x.name === "Weg56"), { timeout: 5000, what: "Verbindung nach Neuladen gelöscht" });
    await page.context().close();
    // Anleitung „ux“: Texte und Bilder in der Sprache des Browsers
    for (const [locale, title] of [["de-DE", "Übersicht, Suche und Mehrfachauswahl"], ["fi-FI", "Yleiskuva, haku ja monivalinta"]]) {
      const p = await newPage(locale);
      await uiLogin(p);
      await p.evaluate(() => openDevicesModal("devices"));
      await p.waitForSelector("#win-devices:not(.hidden) #dev-detail .ov-state");
      await p.keyboard.press("F1");
      await p.waitForSelector("#modal-help:not(.hidden) .help-guide-head");
      assert.ok((await p.innerText("#help-guides .help-guide-head")).includes(title), `${locale}: falsche Anleitung`);
      await p.waitForFunction(() => { const i = [...document.querySelectorAll("#help-guides img")]; return i.length === 3 && i.every((x) => x.complete && x.naturalWidth === 1200); });
      const src = await p.getAttribute("#help-guides img >> nth=0", "src");
      assert.ok(src.includes(`help/${locale.slice(0, 2)}/ux-home.png`), src);
      assert.equal(await p.locator("#help-guides ol.hs li").count(), 12);
      await p.context().close();
    }
  });

  test("UI-55 Keine JavaScript-Fehler in den Tests der Nutzerführung", () => {
    assert.deepEqual(errors, []);
  });
});
