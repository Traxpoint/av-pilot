// Streams ansehen (v1.84): Bilder für Anleitung 35 und die eingebaute Hilfe.
// Voraussetzungen: App wie in README.md gestartet, Demo-Passwort gesetzt. Lädt das Demo-Szenario
// „Leitstelle“ (Encoder Arbeitsplatz 3 mit NMOS-Streams, Lagekamera 1 mit ONVIF/NDI).
// Aufruf: node u_streams.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/94-streams(-en).png, 95-streams-helfer(-en).png
//   alle  → static/help/<lang>/streams.png, streams-helper.png (1200 px nach optimize.py)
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
  if (!s.loaded_devices) await fetch(BASE + 'api/demo/leitstelle/load', { method: 'POST', headers: H, body: '{"days":1}' });

  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.removeItem('avpilot_player_ok'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.click('#dev-tab-devices'); await page.waitForTimeout(700);
  await page.evaluate(() => { const w = document.querySelector('#win-devices'); if (!w.classList.contains('maximized')) document.querySelector('#win-dev-max').click(); });
  await page.fill('#dev-filter', '10.201.21.13'); await page.waitForTimeout(500);
  await page.locator('.dev-row:not(.side-dev-row)').first().click(); await page.waitForTimeout(500);
  await page.locator('.dev-tabs .help-tab').nth(-2).click();
  await page.waitForSelector('.stream-row'); await page.waitForTimeout(800);
  await page.evaluate(() => document.querySelector('.dev-tabs').scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(300);
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: Math.min(1440 - b.x + 8, b.width + 16), height: Math.min(900 - Math.max(0, b.y - 8), b.height + 16) } });
    console.log('help', lang, name);
  };
  // Bild 1: Reiter, Liste mit VLC-Prüfung, Abspielen, Datei/Adresse/SDP
  await page.evaluate(() => { document.querySelector('.stream-helper').open = false; });
  await page.waitForTimeout(200);
  await mark(page, [
    { sel: '.dev-tabs .help-tab:nth-last-child(2)', n: 1, side: 'r' },
    { sel: '.stream-row:nth-child(2) .stream-vlc', n: 2, side: 'l' },
    { sel: '.stream-row:nth-child(2) .btn.primary', n: 3, side: 'tl' },
    { sel: '.stream-row:nth-child(3) .man-acts .btn:nth-child(2)', n: 4, side: 'b', pad: 2 },
    { sel: '.stream-row:nth-child(1) .stream-why', n: 5, side: 'l' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '94-streams' + sfx);
  await unmark(page);
  await helpShot('streams', '#dev-detail');
  // Bild 2: Player-Helfer passend zum System + Stream von Hand eintragen
  await page.evaluate(() => { document.querySelector('.stream-helper').open = true; document.querySelector('.stream-pane .man-add').open = true; });
  await page.waitForTimeout(300);
  await page.evaluate(() => document.querySelector('.stream-helper').scrollIntoView({ block: 'start' }));
  await page.fill('#stream-name', 'Kamera Saal'); await page.fill('#stream-url', 'rtsp://10.201.22.11:554/Streaming/Channels/101');
  await page.waitForTimeout(200);
  await mark(page, [
    { sel: '.stream-helper-dl .btn.primary', n: 1, side: 'tl' },
    { sel: '.stream-helper-other', n: 2, side: 'tl' },
    { sel: '.stream-helper-steps', n: 3, side: 'l' },
    { sel: '#stream-url', n: 4, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '95-streams-helfer' + sfx);
  await unmark(page);
  await helpShot('streams-helper', '.stream-pane');
  await browser.close();
})();
