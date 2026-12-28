// Übersicht, Suche und Mehrfachauswahl (v1.93): Bilder für Anleitung 36 und die eingebaute Hilfe.
// Voraussetzungen: App wie in README.md gestartet, Demo-Passwort gesetzt (oder DEMO_PW=…). Lädt das
// Demo-Szenario „Leitstelle“ (liefert Geräte mit offenen Alarmen für die Übersicht).
// Aufruf: node v_ux.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/96-uebersicht(-en).png, 97-suche(-en).png, 98-mehrfachauswahl(-en).png
//   alle  → static/help/<lang>/ux-home.png, ux-search.png, ux-bulk.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, BASE, OUT, LOCALES } = require('./lib');
const lang = process.argv[2] || 'de';
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const PW = process.env.DEMO_PW || 'AvPilot-Demo-2026';

(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: PW }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const list = await (await fetch(BASE + 'api/demo', { headers: H })).json();
  const s = list.scenarios.find((x) => x.id === 'leitstelle');
  if (!s.loaded_devices) await fetch(BASE + 'api/demo/leitstelle/load', { method: 'POST', headers: H, body: '{"days":1}' });

  const { browser, page } = await launch({ locale: LOCALES[lang] });
  await page.goto(BASE);
  await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_setup_seen_admin', '1'); }, r.token);
  await page.goto(BASE);
  await page.waitForSelector('#welcome .ov-state');
  await page.waitForTimeout(1500);
  const both = async (help, doc, clip) => {
    await page.waitForTimeout(300);
    await page.screenshot({ path: HELP + help + '.png', clip });
    if (lang === 'de' || lang === 'en') await page.screenshot({ path: OUT + doc + sfx + '.png', clip });
    console.log('help', lang, help);
  };
  // Bild 1: Startseite mit Zustandszeile, Kennzahlen, Geräten mit Störung
  await mark(page, [
    { sel: '#welcome .ov-state', n: 1, side: 'l' },
    { sel: '#welcome .ov-kpis', n: 2, side: 'l' },
    { sel: '#welcome .ov-list', n: 3, side: 'l' },
    { sel: '#btn-status', n: 4, side: 'b' },
    { sel: '#btn-notes', n: 5, side: 'b' },
  ]);
  await both('ux-home', '96-uebersicht', { x: 0, y: 0, width: 1440, height: 560 });
  await unmark(page);
  // Bild 2: Suche über alles
  await page.keyboard.press('Control+k');
  await page.waitForSelector('#ux-search-q');
  await page.keyboard.type('core');
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#btn-search', n: 1, side: 'b' },
    { sel: '.ux-search-in', n: 2, side: 'r' },
    { sel: '.ux-search-list', n: 3, side: 'r' },
  ]);
  await both('ux-search', '97-suche', { x: 0, y: 0, width: 1440, height: 480 });
  await unmark(page);
  await page.keyboard.press('Escape');
  // Bild 3: Gerätebaum mit Sammelzustand, Schaltern und Mehrfachauswahl
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.click('#dev-tab-devices'); await page.waitForTimeout(700);
  await page.evaluate(() => { const w = document.querySelector('#win-devices'); if (!w.classList.contains('maximized')) document.querySelector('#win-dev-max').click(); });
  await page.waitForTimeout(400);
  await page.click('#dev-tree-prob .tree-prob-btn >> nth=2');
  await page.waitForSelector('#dev-bulk');
  const rows = page.locator('#dev-tree .dev-row');
  await rows.nth(0).click(); await rows.nth(1).click();
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#dev-tree-prob', n: 1, side: 'tr', pad: 2 },
    { sel: '#dev-bulk', n: 2, side: 'r', pad: 0 },
    { sel: '#dev-tree .dev-roll', n: 3, side: 'r', pad: 2 },
    { sel: '#dev-detail .ov-state', n: 4, side: 'tr' },
  ]);
  await both('ux-bulk', '98-mehrfachauswahl', { x: 0, y: 50, width: 1440, height: 620 });
  await unmark(page);
  await browser.close();
})();
