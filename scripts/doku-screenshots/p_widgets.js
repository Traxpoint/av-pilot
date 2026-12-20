// Statusanzeige-Widgets (v1.79): Bilder für Anleitung 31 und die eingebaute Hilfe.
// Lädt das Demo-Szenario „Leitstelle“, meldet den Admin an und stellt ein Layout mit vielen Widgets ein.
// Aufruf: node p_widgets.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/86-widgets(-en).png, 87-widgets-verwalten(-en).png
//   alle  → static/help/<lang>/status-widgets2.png (Anzeige), status-widgets.png (Dialog)
const path = require('path');
const { launch, mark, shot, unmark, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const LAYOUT = [
  { id: 'totals', size: 'full' },
  { id: 'avail', size: 'wide' },
  { id: 'alerts', size: 'narrow', tall: true },
  { id: 'temp', size: 'wide' },
  { id: 'timeline', size: 'full' },
  { id: 'top_problems', size: 'half' },
  { id: 'poe', size: 'half' },
  { id: 'bandwidth', size: 'third' },
  { id: 'resources', size: 'third' },
  { id: 'standards', size: 'third' },
  { id: 'ifaces', size: 'full' },
];
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const api = async (m, p, b) => (await fetch(BASE + p, { method: m, headers: H, body: b ? JSON.stringify(b) : undefined })).json();
  const list = await api('GET', 'api/demo');
  if (!list.scenarios.find((x) => x.id === 'leitstelle').loaded_devices) await api('POST', 'api/demo/leitstelle/load', { days: 7 });
  await api('PUT', 'api/auth/prefs', { status_widgets: LAYOUT });
  const { browser, ctx, page } = await launch({ locale: loc, colorScheme: 'dark', viewport: { width: 1600, height: 1500 } });
  await ctx.addInitScript(([t, l]) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_lang', l); }, [r.token, lang]);
  await page.goto(BASE + 'status');
  await page.waitForSelector('#sb-w-temp .sb-mlist, #sb-w-temp table, #sb-w-temp .sb-empty');
  await page.waitForTimeout(2500);
  // Bild 1: Anzeige mit eigenen Widgets
  await mark(page, [
    { sel: '#sb-widgets', n: 1, side: 'b' },
    { sel: '.sb-w[data-w="avail"]', n: 2, side: 'tl' },
    { sel: '.sb-w[data-w="temp"]', n: 3, side: 'tl' },
    { sel: '.sb-w[data-w="timeline"]', n: 4, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '86-widgets' + sfx);
  await page.screenshot({ path: HELP + 'status-widgets2.png' }); console.log('help', lang, 'status-widgets2');
  await unmark(page);
  // Bild 2: Widgets verwalten
  await page.click('#sb-widgets');
  await page.waitForSelector('#sb-wdlg[open] #sb-wr-avail');
  await page.waitForTimeout(600);
  await mark(page, [
    { sel: '#sb-wr-avail', n: 1, side: 'l', pad: 6 },
    { sel: '#sb-wr-avail-size', n: 2, side: 'b' },
    { sel: '.sb-wrow:has(#sb-wr-avail) .sb-wtall', n: 3, side: 'b' },
    { sel: '[data-fk="wm:up:avail"]', n: 4, side: 'b' },
    { sel: '#sb-wdisp:not(.hidden)', n: 5, side: 'tl' },
    { sel: '#sb-wdlg-default', n: 6, side: 'tl' },
    { sel: '#sb-wdlg-ok', n: 7, side: 'tl' },
  ]);
  // Markierungen in den Dialog holen (sonst liegen sie unter der obersten Ebene des Modals)
  await page.evaluate(() => { const d = document.querySelector('#sb-wdlg'); document.querySelectorAll('.doc-mark').forEach((m) => d.appendChild(m)); });
  if (lang === 'de' || lang === 'en') await shot(page, '87-widgets-verwalten' + sfx, { el: '#sb-wdlg', pad: 40 });
  { const bb = await (await page.$('#sb-wdlg')).boundingBox(); await page.screenshot({ path: HELP + 'status-widgets.png', clip: { x: Math.max(0, bb.x - 40), y: Math.max(0, bb.y - 40), width: bb.width + 80, height: bb.height + 80 } }); }
  console.log('help', lang, 'status-widgets');
  await browser.close();
})();
