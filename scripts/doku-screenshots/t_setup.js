// Einrichtungsassistent (v1.82): Bilder für Anleitung 34 und die eingebaute Hilfe.
// Setzt den Fortschritt des Assistenten zurück, damit er nach dem Laden erscheint.
// Aufruf: node t_setup.js de|en|fr|it|pl|es|cs|da|sv|fi|nl   (PASS = Admin-Passwort, Standard Demo-Passwort)
//   de/en → docs/bilder/91-einrichtungsassistent(-en).png, 92-einrichtung-schritt(-en).png, 93-einrichtung-leiste(-en).png,
//           96-einrichtung-ports(-en).png (Portkonflikt nachstellen: vor dem App-Start UDP 1069 belegen, z. B.
//           python3 -c "import socket,time;s=socket.socket(2,2);s.bind(('',1069));time.sleep(9999)")
//   alle  → static/help/<lang>/setup-1.png, setup-2.png, setup-3.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const PASS = process.env.PASS || 'AvPilot-Demo-2026';
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: PASS }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  await fetch(BASE + 'api/setup', { method: 'PUT', headers: H, body: JSON.stringify({ reset: true }) });
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE);
  await page.evaluate(([t, l]) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_lang', l); }, [r.token, lang]);
  await page.goto(BASE);
  await page.waitForSelector('#modal-setup:not(.hidden)');
  // Bild 1: Rahmenbedingungen – Schritte mit Status, Kennzahlen, Haken, „Später“/„nicht mehr zeigen“
  await page.click('.setup-nav-item[data-step="welcome"]');
  await page.waitForTimeout(400);
  await mark(page, [
    { sel: '#setup-nav', n: 1, side: 'tl' },
    { sel: '.setup-facts', n: 2, side: 'tl' },
    { sel: '.setup-manual', n: 3, side: 'l' },
    { sel: '#btn-setup-later', n: 4, side: 'tl' },
    { sel: '.setup-auto', n: 5, side: 'tl' },
    { sel: '#btn-setup-next', n: 6, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '91-einrichtungsassistent' + sfx);
  await page.screenshot({ path: HELP + 'setup-1.png' }); console.log('help', lang, 'setup-1');
  await unmark(page);
  // Bild 2: ein erkannter Schritt (zweiter Zugang) – Status, offene Werte, Knöpfe zum passenden Dialog, erneut prüfen
  await page.click('.setup-nav-item[data-step="admins"]');
  await page.waitForTimeout(400);
  await mark(page, [
    { sel: '.setup-head .setup-pill', n: 1, side: 'r' },
    { sel: '.setup-facts', n: 2, side: 'tl' },
    { sel: '.setup-acts', n: 3, side: 'tl' },
    { sel: '#btn-setup-refresh', n: 4, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '92-einrichtung-schritt' + sfx);
  await page.screenshot({ path: HELP + 'setup-2.png' }); console.log('help', lang, 'setup-2');
  await unmark(page);
  // Bild 4 (nur Doku): Schritt „Ports der Dienste“ – Ports, Gründe in einfacher Sprache, Einstellungen
  if (lang === 'de' || lang === 'en') {
    await page.click('.setup-nav-item[data-step="ports"]');
    await page.waitForTimeout(400);
    await mark(page, [
      { sel: '.setup-facts', n: 1, side: 'tl' },
      { sel: '.setup-ports.warn', n: 2, side: 'tl' },
      { sel: '.setup-ports-sec summary', n: 3, side: 'tl' },
    ]);
    await shot(page, '96-einrichtung-ports' + sfx);
    await unmark(page);
    await page.click('.setup-nav-item[data-step="admins"]');
    await page.waitForTimeout(300);
  }
  // Bild 3: Dialog aus dem Assistenten geöffnet, Leiste „Zurück zum Assistenten“
  await page.click('.setup-acts button');
  await page.waitForSelector('#setup-bar:not(.hidden)');
  await page.waitForTimeout(800);
  await mark(page, [{ sel: '#btn-setup-back', n: 1, side: 'tl' }]);
  if (lang === 'de' || lang === 'en') await shot(page, '93-einrichtung-leiste' + sfx);
  await page.screenshot({ path: HELP + 'setup-3.png' }); console.log('help', lang, 'setup-3');
  await browser.close();
  // andere Bildskripte nicht stören
  await fetch(BASE + 'api/setup', { method: 'PUT', headers: H, body: JSON.stringify({ dismissed: true }) });
})();
