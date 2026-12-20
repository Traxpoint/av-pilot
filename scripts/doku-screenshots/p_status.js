// Statusanzeige (v1.65): Bilder für Anleitung 31 und die eingebaute Hilfe.
// Lädt das Demo-Szenario „Leitstelle“ (verteilt auf eth0…eth5), legt die Gruppe „Leitstand“ mit dem
// Recht „Alarme quittieren“, den Benutzer „leitstand“ und einen Anzeige-Link an (falls nicht vorhanden).
// Aufruf: node p_status.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/73-statusanzeige(-en).png, 74-anzeige-links(-en).png, 75-quittieren(-en).png, 76-lan-namen(-en).png
//   alle  → static/help/<lang>/status.png, status-links.png, status-ack.png, status-nets.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const NAME = { de: 'Leitstelle Wand links', en: 'Control room wall left', fr: 'Salle de contrôle mur gauche' }[lang] || require('./bildtexte').bt(lang, 'status');
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const api = async (m, p, b) => (await fetch(BASE + p, { method: m, headers: H, body: b ? JSON.stringify(b) : undefined })).json();
  const list = await api('GET', 'api/demo');
  if (!list.scenarios.find((x) => x.id === 'leitstelle').loaded_devices) await api('POST', 'api/demo/leitstelle/load', { days: 7 });
  let g = (await api('GET', 'api/user-groups')).find((x) => x.name === 'Leitstand');
  if (!g) g = await api('POST', 'api/user-groups', { name: 'Leitstand', ack_alerts: true });
  const users = await api('GET', 'api/users');
  if (!users.find((u) => u.username === 'leitstand')) await api('POST', 'api/users', { username: 'leitstand', password: 'Leitstand-2026!', groups: [g.id] });
  // Anzeige-Link je Sprache neu (der Schlüssel ist nur bei Anlage/Erneuerung bekannt)
  const ds = await api('GET', 'api/status/displays');
  for (const d of ds.displays.filter((x) => x.name === NAME)) await api('DELETE', `api/status/displays/${d.id}`);
  const created = await api('POST', 'api/status/displays', { name: NAME, allow: '' });
  // LAN-Namen und VLANs der simulierten Schnittstellen (Demo „Leitstelle“)
  const NETS = { eth0: ['AV-Core', '10'], eth1: ['Videowand', '20'], eth2: ['Encoder', '30-31'], eth3: ['PTZ-Kameras', '40'], eth4: ['Dante / Intercom', '50, 51'], eth5: ['Steuerung', '60'] };
  for (const [n, [name, vlans]] of Object.entries(NETS)) await api('PUT', `api/status/networks/${n}`, { name, vlans });
  const { browser, page } = await launch({ locale: loc, colorScheme: 'dark' });
  // Bild 1: Statusanzeige am Wandbildschirm (Anzeige-Link, ohne Anmeldung)
  await page.goto(BASE + 'status#key=' + created.key);
  await page.waitForSelector('.sb-if'); await page.waitForTimeout(1500);
  await mark(page, [
    { sel: '#sb-overall', n: 1, side: 'r' },
    { sel: '#sb-totals-body', n: 2, side: 'tl' },
    { sel: '#sb-ifaces', n: 3, side: 'tl' },
    { sel: '.sb-w[data-w="alerts"]', n: 4, side: 'tl' },
    { sel: '.sb-tools', n: 5, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '73-statusanzeige' + sfx);
  await page.screenshot({ path: HELP + 'status.png' }); console.log('help', lang, 'status');
  await unmark(page);
  // Bild 3: Zum Quittieren anmelden
  const ack = page.locator('button[data-ack]').first();
  if (await ack.count()) await ack.click(); else await page.click('#sb-login-btn');
  await page.waitForSelector('#sb-login[open]');
  await page.fill('#sb-user', 'leitstand');
  await page.fill('#sb-pass', 'Leitstand-2026!');
  await page.waitForTimeout(300);
  if (lang === 'de' || lang === 'en') await shot(page, '75-quittieren' + sfx);
  await page.screenshot({ path: HELP + 'status-ack.png' }); console.log('help', lang, 'status-ack');
  await page.click('#sb-login-cancel');
  // Bild 2: Anzeige-Links in Geräte & Überwachung (Admin)
  const p2 = await browser.newPage({ locale: loc, viewport: { width: 1440, height: 1300 }, deviceScaleFactor: 2 });
  await p2.goto(BASE); await p2.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await p2.goto(BASE); await p2.waitForTimeout(1200);
  await p2.click('#btn-devices'); await p2.waitForSelector('#win-devices:not(.hidden)');
  await p2.evaluate(() => { const w = document.querySelector('#win-devices'); if (!w.classList.contains('maximized')) document.querySelector('#win-dev-max')?.click(); });
  await p2.click('#btn-dev-status'); await p2.waitForSelector('.sbd-view .sbd-form');
  p2.on('dialog', (d) => d.accept());
  await p2.locator('.sbd-card', { hasText: NAME }).locator('button', { hasText: await p2.evaluate(() => t('sbd.renew')) }).click();
  await p2.waitForTimeout(800);
  // Bild 4: LAN-Namen und VLANs
  await mark(p2, [
    { sel: '.sbd-nets .sbd-h', n: 1, side: 'tl' },
    { sel: '.sbd-nets-table tbody tr:first-child td:nth-child(2) input', n: 2, side: 'b' },
    { sel: '.sbd-nets-table tbody tr:first-child td:nth-child(3) input', n: 3, side: 'b' },
    { sel: '.sbd-nets-table tbody tr:first-child button', n: 4, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(p2, '76-lan-namen' + sfx, { el: '.sbd-nets', pad: 40 });
  { const bb = await (await p2.$('.sbd-nets')).boundingBox(); await p2.screenshot({ path: HELP + 'status-nets.png', clip: { x: Math.max(0, bb.x - 40), y: Math.max(0, bb.y - 40), width: bb.width + 80, height: bb.height + 80 } }); }
  console.log('help', lang, 'status-nets');
  await unmark(p2);
  await p2.evaluate(() => { document.querySelectorAll('#win-devices *').forEach((e) => { if (e.scrollTop) e.scrollTop = 0; }); });
  await mark(p2, [
    { sel: '#btn-dev-status', n: 1, side: 'b' },
    { sel: '.sbd-view .archive-actions .btn.primary', n: 2, side: 'r' },
    { sel: '.sbd-link:not(.hidden)', n: 3, side: 'tl' },
    { sel: '.sbd-card', n: 4, side: 'tl' },
    { sel: '.sbd-view > .sbd-form', n: 5, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(p2, '74-anzeige-links' + sfx);
  await p2.screenshot({ path: HELP + 'status-links.png' }); console.log('help', lang, 'status-links');
  await unmark(p2);
  await browser.close();
})();
