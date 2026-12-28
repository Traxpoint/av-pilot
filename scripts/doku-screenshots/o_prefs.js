// Nutzermenü (seit v1.90 statt Hilfe → Persönlich): Darstellung, Sprache, Barrierefreiheit, Mein Konto.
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
  await page.click('#btn-user-menu');
  await page.waitForSelector('#user-menu:not(.hidden) #umenu-lang');
  await page.waitForTimeout(300);
  const steps = [
    { sel: '#btn-user-menu', n: 1, side: 'l' },
    { sel: '.umenu-theme', n: 2, side: 'l' },
    { sel: '#umenu-lang', n: 3, side: 'l' },
    { sel: '.umenu-a11y', n: 4, side: 'l' },
    { sel: '#umenu-account', n: 5, side: 'l' },
  ];
  await mark(page, steps);
  if (lang === 'de' || lang === 'en') await shot(page, '72-persoenlich' + sfx, {});
  const m = await page.$('#user-menu'); const b = await m.boundingBox();
  const x = Math.max(0, b.x - 260), y = 0;
  await page.screenshot({ path: HELP + 'prefs.png', clip: { x, y, width: Math.min(1440 - x, b.width + 280), height: Math.min(900, b.y + b.height + 16) } });
  await unmark(page);
  console.log('help', lang, 'prefs');
  await browser.close();
})();
