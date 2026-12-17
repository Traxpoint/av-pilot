// Zertifizierungsstelle in der Schlüsselverwaltung (v1.50): Bilder für Anleitung 21 und die
// eingebaute Hilfe. Braucht eine Demo-Installation (Passwort wie seed.js, Demo „Leitstelle“ für
// die Geräteauswahl). Legt beim ersten Aufruf eine CA an (Passphrase siehe unten) und stellt
// zwei Beispielzertifikate aus; weitere Aufrufe (andere Sprache) nutzen dieselbe CA.
// Aufruf: node i_ca.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/49-ca-anlegen(-en).png, 50-ca-status(-en).png, 51-ca-ausstellen(-en).png
//   alle  → static/help/<lang>/ca-create.png, ca-status.png, ca-issue.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const PASS = 'Demo-CA-Passphrase-2026';
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const api = async (m, p, b) => (await fetch(BASE + p, { method: m, headers: H, body: b ? JSON.stringify(b) : undefined })).json();
  // Ausgangslage: keine CA (für das Bild „anlegen“)
  if ((await api('GET', 'api/ca')).exists) await api('DELETE', 'api/ca', { passphrase: PASS });
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_keys_tab', 'ca'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  // Hinweise (Toasts) nicht mitfotografieren
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: Math.min(900 - b.y + 8, b.height + 16) } });
    console.log('help', lang, name);
  };
  // Bild 1: CA anlegen
  await page.click('#btn-keys'); await page.waitForSelector('#ca-create-details:not(.hidden)');
  await page.fill('#ca-name', 'Leitstelle');
  await page.fill('#ca-pass', PASS); await page.fill('#ca-pass2', PASS);
  await mark(page, [
    { sel: '#modal-keys [data-keys-tab="ca"]', n: 1, side: 'r' },
    { sel: '#ca-name', n: 2, side: 'l' },
    { sel: '#ca-pass', n: 3, side: 'r' },
    { sel: '#ca-constraints', n: 4, side: 'r' },
    { sel: '#ca-app-new', n: 5, side: 'l' },
    { sel: '#btn-ca-create', n: 6, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '49-ca-anlegen' + sfx, { el: '#modal-keys .modal' });
  await helpShot('ca-create', '#modal-keys .modal');
  await unmark(page);
  await page.click('#btn-ca-create'); await page.waitForSelector('#ca-status .ca-card'); await page.waitForTimeout(500);
  // zwei Beispielzertifikate
  await api('POST', 'api/ca/issue', { common_name: 'videowand-01', sans: ['10.20.1.40', 'videowand-01.leitstelle.local'], days: 397 });
  await api('POST', 'api/ca/issue', { common_name: 'encoder-kamera-3', sans: ['10.20.2.13'], days: 20 });
  await page.click('#modal-keys [data-keys-tab="keys"]'); await page.click('#modal-keys [data-keys-tab="ca"]'); await page.waitForTimeout(800);
  // Bild 2: Status, Root-Zertifikat verteilen
  await page.evaluate(() => { document.querySelector('#ca-status .ca-howto').open = true; document.querySelector('#ca-issue-details').open = false; document.querySelector('#ca-list-details').open = false; });
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#ca-status .ca-kv:nth-of-type(4)', n: 1, side: 'r' },
    { sel: '#ca-status .btn-row', n: 2, side: 'r' },
    { sel: '#ca-status .ca-howto', n: 3, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '50-ca-status' + sfx, { el: '#modal-keys .modal' });
  await helpShot('ca-status', '#modal-keys .modal');
  await unmark(page);
  // Bild 3: Zertifikat ausstellen + Liste
  await page.evaluate(() => { document.querySelector('#ca-status .ca-howto').open = false; document.querySelector('#ca-issue-details').open = true; document.querySelector('#ca-list-details').open = true; });
  const dev = await page.$$eval('#ca-dev option', (o) => (o.find((x) => /Kamera|Encoder|encoder|caméra/i.test(x.textContent)) || o[1] || {}).value);
  if (dev) { await page.selectOption('#ca-dev', dev); }
  await page.selectOption('#ca-format', 'p12'); await page.fill('#ca-p12pw', 'Geraet-Pfx-2026');
  await page.evaluate(() => document.querySelector('#ca-issue-details').scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '.ca-mode', n: 1, side: 'l' },
    { sel: '#ca-dev', n: 2, side: 'l' },
    { sel: '#ca-sans', n: 3, side: 'r' },
    { sel: '#ca-format', n: 4, side: 'l' },
    { sel: '#btn-ca-issue', n: 5, side: 'r' },
    { sel: '#ca-list .ca-row', n: 6, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '51-ca-ausstellen' + sfx, { el: '#modal-keys .modal' });
  await helpShot('ca-issue', '#modal-keys .modal');
  await unmark(page);
  await browser.close();
})();
