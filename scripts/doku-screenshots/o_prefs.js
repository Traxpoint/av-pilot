// Hilfe → Persönlich (v1.63): Sprache und Farbschema am Benutzerkonto.
// Braucht eine Demo-Installation (Passwort wie seed.js), z. B. DATA_DIR=/tmp/avdata TLS_MODE=off PORT=8080.
// Aufruf: node o_prefs.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/72-persoenlich(-en).png
//   alle  → static/help/<lang>/prefs.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  // Konto ohne feste Sprache (Browsersprache), Farbschema hell
  await fetch(BASE + 'api/auth/prefs', { method: 'PUT', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + r.token }, body: JSON.stringify({ lang: '', theme: 'light' }) });
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.removeItem('avpilot_lang'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  await page.click('#btn-help');
  await page.click('[data-help-tab="prefs"]');
  await page.waitForSelector('#prefs-lang');
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#btn-help', n: 1, side: 'b' },
    { sel: '[data-help-tab="prefs"]', n: 2, side: 'tr' },
    { sel: '#prefs-lang', n: 3, side: 'r' },
    { sel: '.prefs-theme', n: 4, side: 'r' },
    { sel: '#btn-user-menu', n: 5, side: 'b' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '72-persoenlich' + sfx, {});
  await unmark(page);
  await mark(page, [
    { sel: '[data-help-tab="prefs"]', n: 1, side: 'tr' },
    { sel: '#prefs-lang', n: 2, side: 'r' },
    { sel: '.prefs-theme', n: 3, side: 'r' },
  ]);
  const h = await page.$('#modal-help .modal'); const b = await h.boundingBox();
  await page.screenshot({ path: HELP + 'prefs.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: Math.min(900 - b.y + 8, b.height + 16) } });
  console.log('help', lang, 'prefs');
  await browser.close();
})();
