// Geräte-APIs in Multi-Exec (v1.57): Bilder für Anleitung 26 und die eingebaute Hilfe.
// Braucht eine laufende Demo-Installation (Passwort wie seed.js, sonst env PASS). Lädt die Demo-Szenarien
// „Leitstelle“ und „Konferenz“ (simulierte API-Antworten) und legt einen Crestron-NVX-Encoder mit
// SSH-Verbindung an (für den Einrichtungsdialog; dieses Gerät wird nicht angesprochen).
// Aufruf: node l_devapi.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/63-geraete-api(-en).png, 64-geraete-api-einrichten(-en).png
//   alle  → static/help/<lang>/da-exec.png, da-setup.png (1200 px nach optimize.py)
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
  const api = async (p, m = 'GET', b) => (await fetch(BASE + p.replace(/^\//, ''), { method: m, headers: H, body: b && JSON.stringify(b) })).json();
  for (const s of (await api('/api/demo')).scenarios)
    if (['leitstelle', 'konferenz'].includes(s.id) && !s.loaded_devices) await api(`/api/demo/${s.id}/load`, 'POST', { days: 1 });
  const devs = (await api('/api/devices')).devices;
  if (!devs.some((d) => d.name === 'NVX Encoder Saal 1')) {
    await api('/api/devices', 'POST', { name: 'NVX Encoder Saal 1', host: '192.0.2.81', group: 'Saal 1', vendor: 'Crestron', model: 'DM-NVX-E30', standards_manual: ['crestron'], platform: { platform: 'crestron', make: 'Crestron', model: 'DM-NVX-E30', role: 'encoder', source: 'Crestron-Autodiscovery (UDP 41794)' } });
    await api('/api/connections', 'POST', { id: '', name: 'NVX Encoder Saal 1', protocol: 'ssh', host: '192.0.2.81', port: 22, username: 'admin', auth_method: 'password', password: 'x', forwards: [], allowed_groups: [] });
  }
  const { browser, page } = await launch({ locale: loc, viewport: { width: 1440, height: 1500 } });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_macro_open', '[]'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: b.height + 16 } });
    console.log('help', lang, name);
  };
  // Bild 1: Geräte-APIs, zwei Geräte gesendet und empfangen
  await page.click('#btn-multiexec'); await page.waitForTimeout(400);
  await page.click('#mx-target-api');
  await page.waitForSelector('#multi-conn-list .da-row');
  await page.fill('#multi-filter', 'Matrix Saal'); await page.dispatchEvent('#multi-filter', 'input');
  await page.check('#multi-conn-list .da-row:has-text("Matrix Saal") input');
  await page.fill('#multi-filter', 'Videowand 01'); await page.dispatchEvent('#multi-filter', 'input');
  await page.check('#multi-conn-list .da-row:has-text("Decoder Videowand 01") input');
  await page.fill('#multi-filter', ''); await page.dispatchEvent('#multi-filter', 'input');
  await page.fill('#multi-cmds', 'GET /.ProductName\nGET /Device/DeviceInfo');
  await page.dispatchEvent('#multi-cmds', 'input');
  await page.click('#btn-multi-run'); await page.waitForSelector('.da-result');
  await page.evaluate(() => { const b = document.querySelector('#modal-multiexec .mx-main'); b.scrollTop = 0; document.querySelector('#multi-conn-list').scrollTop = 0; });
  await page.evaluate(() => document.querySelector('#multi-conn-list .da-row input:checked').scrollIntoView({ block: 'center' }));
  await mark(page, [
    { sel: '#mx-target', n: 1, side: 'tl' },
    { sel: '#mx-api-allwrap', n: 2, side: 'tr' },
    { sel: '#multi-conn-list .da-row input:checked ~ .da-kind', n: 3, side: 'tl' },
    { sel: '#multi-conn-list .da-row input:checked ~ .da-cfg', n: 4, side: 'tr' },
    { sel: '#mx-api-syntax', n: 5, side: 'tl' },
    { sel: '#multi-results .da-result', n: 6, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, `63-geraete-api${sfx}`, { el: '#modal-multiexec .modal', pad: 0 });
  await helpShot('da-exec', '#modal-multiexec .modal');
  await unmark(page);
  // Bild 2: Einrichtungsdialog (Crestron, mit Einrichtung am Gerät)
  await page.fill('#multi-filter', 'NVX Encoder'); await page.dispatchEvent('#multi-filter', 'input');
  await page.click('#multi-conn-list .da-row:has-text("NVX Encoder Saal 1") .da-cfg');
  await page.waitForSelector('#modal-devapi:not(.hidden)');
  await page.fill('#devapi-user', 'api-admin');
  await mark(page, [
    { sel: '#devapi-kind', n: 1, side: 'tl' },
    { sel: '#devapi-user', n: 2, side: 'tl' },
    { sel: '#devapi-hint .devapi-steps', n: 3, side: 'l' },
    { sel: '.devapi-devsetup', n: 4, side: 'l' },
    { sel: '#btn-devapi-test', n: 5, side: 'tl' },
    { sel: '#btn-devapi-auto', n: 6, side: 'tr' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, `64-geraete-api-einrichten${sfx}`, { el: '#modal-devapi .modal', pad: 24 });
  await helpShot('da-setup', '#modal-devapi .modal');
  await browser.close();
})();
