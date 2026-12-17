// Geräteansicht im Hauptfenster (v1.48): Bilder für Anleitung 20 und die eingebaute Hilfe.
// Lädt das Demo-Szenario „Leitstelle“ mit 31 Tagen Verlauf (falls nicht geladen) und zeigt den
// Videowandprozessor (Demo-Ausfälle alle drei Tage).
// Aufruf: node h_devview.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/47-geraeteansicht(-en).png, 48-geraeteansicht-auswertung(-en).png
//   alle  → static/help/<lang>/devview.png, devview2.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const list = await (await fetch(BASE + 'api/demo', { headers: H })).json();
  const s = list.scenarios.find((x) => x.id === 'leitstelle');
  if (!s.loaded_devices) await fetch(BASE + 'api/demo/leitstelle/load', { method: 'POST', headers: H, body: '{"days":31}' });
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_side_dev_collapsed', '[]'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#side-tab-devs'); await page.waitForTimeout(800);
  await page.fill('#sidebar-filter', 'Videowand'); await page.waitForTimeout(500);
  const row = page.locator('#side-dev-tree .dev-row', { hasText: /Videowandprozessor|Video wall processor/ }).first();
  await row.scrollIntoViewIfNeeded();
  await row.hover();
  await row.locator('.actions .btn').last().click();
  await page.waitForSelector('.pane.active .devview .avail-grid'); await page.waitForTimeout(1500);
  await row.hover(); await page.waitForTimeout(300);
  const helpShot = async (name, el) => {
    const h = await page.$(el); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: Math.min(1440 - b.x + 8, b.width + 16), height: Math.min(900 - b.y + 8, b.height + 16) } });
    console.log('help', lang, name);
  };
  // Bild 1: Seitenleiste → Aktivitäts-Knopf → Tab im Hauptfenster mit Kopf und Kennzahlen
  await mark(page, [
    { sel: '#side-tab-devs', n: 1, side: 'tl' },
    { sel: '#side-dev-tree .dev-row.active .actions .btn:last-child', n: 2, side: 'r' },
    { sel: '#tabbar .tab.active', n: 3, side: 'r' },
    { sel: '.pane.active .devview-actions', n: 4, side: 'b' },
    { sel: '.pane.active .devview-state', n: 5, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '47-geraeteansicht' + sfx);
  await page.screenshot({ path: HELP + 'devview.png' }); console.log('help', lang, 'devview');
  await unmark(page);
  // Bild 2: Auswertung (Kennzahlen, 24 h, 30 Tage, Ausfälle)
  await page.evaluate(() => { const c = document.querySelector('.pane.active .devview-avail'); document.querySelector('.pane.active .devview').scrollTo(0, c.offsetTop - 12); });
  await page.waitForTimeout(400);
  await mark(page, [
    { sel: '.pane.active .avail-grid', n: 1, side: 'tl' },
    { sel: '.pane.active .avail-kpis', n: 2, side: 'r' },
    { sel: '.pane.active .devview-avail .hist-strip', n: 3, side: 'tl' },
    { sel: '.pane.active .avail-days', n: 4, side: 'tl' },
    { sel: '.pane.active .outage-table thead', n: 5, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '48-geraeteansicht-auswertung' + sfx);
  await helpShot('devview2', '.pane.active .devview-avail');
  await unmark(page);
  await page.fill('#sidebar-filter', '');
  await browser.close();
})();
