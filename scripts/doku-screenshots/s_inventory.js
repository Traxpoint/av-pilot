// Inventarliste nach Gruppen (v1.80): Bilder für Anleitung 33 und die eingebaute Hilfe.
// Lädt das Demo-Szenario „Konferenz“ (falls nicht geladen) und zeigt seine Gruppen.
// Aufruf: node s_inventory.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/88-inventarliste(-en).png, 89-inventar-export(-en).png
//   alle  → static/help/<lang>/inventory.png, inventory-export.png (1200 px nach optimize.py)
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
  const s = list.scenarios.find((x) => x.id === 'konferenz');
  if (!s.loaded_devices) await fetch(BASE + 'api/demo/konferenz/load', { method: 'POST', headers: H, body: '{"days":1}' });
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE);
  await page.evaluate(([t, l]) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_lang', l); localStorage.removeItem('avpilot_inv_cols'); }, [r.token, lang]);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(800);
  await page.evaluate(() => { const w = document.querySelector('#win-devices'); if (!w.classList.contains('maximized')) document.querySelector('#win-dev-max')?.click(); });
  await page.click('#btn-dev-inventory'); await page.waitForSelector('#inv-sum');
  const grp = await page.$eval('#inv-group', (s) => [...s.options].map((o) => o.value).find((v) => /Lindenhof$/.test(v)) || '');
  await page.selectOption('#inv-group', grp);
  await page.waitForTimeout(500);
  // Bild 1: Inventar-Knopf, Gruppe, Aufschlüsselung, Filter, Summen je Gruppe, Tabelle je Gruppe
  await mark(page, [
    { sel: '#btn-dev-inventory', n: 1, side: 'tl' },
    { sel: '#inv-group', n: 2, side: 'tl' },
    { sel: '#inv-depth', n: 3, side: 'tl' },
    { sel: '#inv-filter', n: 4, side: 'tl' },
    { sel: '#inv-sum', n: 5, side: 'r' },
    { sel: '#inv-body .inv-group', n: 6, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '88-inventarliste' + sfx);
  await page.screenshot({ path: HELP + 'inventory.png' }); console.log('help', lang, 'inventory');
  await unmark(page);
  // Bild 2: Spalten (aufgeklappt, Seriennummer + Firmware zugeschaltet), CSV, Drucken / PDF
  await page.click('#inv-cols summary');
  await page.check('#inv-cols input[value="firmware"]');
  await page.check('#inv-cols input[value="serial"]');
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#inv-cols .inv-cols-box', n: 1, side: 'l' },
    { sel: '#btn-inv-csv', n: 2, side: 'tl' },
    { sel: '#btn-inv-print', n: 3, side: 'tr' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '89-inventar-export' + sfx);
  await page.screenshot({ path: HELP + 'inventory-export.png' }); console.log('help', lang, 'inventory-export');
  await page.evaluate(() => localStorage.removeItem('avpilot_inv_cols'));
  await browser.close();
})();
