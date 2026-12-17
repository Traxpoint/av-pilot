// Zertifizierungsstelle Stufe 2 (v1.71): Sperren, Sicherung, Import einer Firmen-CA und
// Active-Active-Partner. Bilder für Anleitung 21 und die eingebaute Hilfe.
//
// Aufruf: node i2_ca.js de|en|fr|it|pl|es|cs|da|sv|fi|nl [local|partner]
//   local (Standard): dieselbe Demo-Installation wie i_ca.js, NACH i_ca.js (nutzt deren CA)
//     de/en → docs/bilder/78-ca-sperren(-en), 79-ca-sicherung(-en), 80-ca-import(-en)
//     alle  → static/help/<lang>/ca-revoke.png, ca-backup.png, ca-import.png
//   partner: BASE zeigt auf Knoten A zweier gekoppelter Knoten (beide TLS_MODE=https,
//     PEER_URL/PEER_KEY gegenseitig, siehe README), PEER_BASE auf Knoten B.
//     Beide frisch: Admin-Passwort wird auf das Demo-Passwort gesetzt, A legt die CA an und
//     stellt B die Zwischen-CA aus.
//     de/en → docs/bilder/81-ca-partner(-en); alle → static/help/<lang>/ca-partner.png
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const mode = process.argv[3] || 'local';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const PASS = 'Demo-CA-Passphrase-2026';
const DEMO_PW = 'AvPilot-Demo-2026';
const BK_PW = 'Sicherung-Demo-2026';
if (BASE.startsWith('https')) process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0';

async function session(base) {
  const login = async (pw) => (await fetch(base + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: pw }) })).json();
  let r = await login(DEMO_PW);
  if (!r.token) {
    r = await login('password');
    await fetch(base + 'api/auth/password', { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + r.token }, body: JSON.stringify({ current_password: 'password', new_password: DEMO_PW }) });
    r = await login(DEMO_PW);
  }
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const api = async (m, p, b) => (await fetch(base + p, { method: m, headers: H, body: b ? JSON.stringify(b) : undefined })).json();
  return { token: r.token, api };
}

(async () => {
  const { token, api } = await session(BASE);
  const { browser, page } = await launch({ locale: loc, ignoreHTTPSErrors: true });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_keys_tab', 'ca'); }, token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: Math.min(900 - b.y + 8, b.height + 16) } });
    console.log('help', lang, name);
  };
  // nur die genannten Abschnitte der Schlüsselverwaltung offen
  const only = async (ids) => {
    await page.evaluate((ids) => {
      document.querySelectorAll('#keys-pane-ca details.key-details').forEach((d) => { d.open = ids.includes(d.id); });
      const how = document.querySelector('#ca-status .ca-howto'); if (how) how.open = false;
    }, ids);
    await page.waitForTimeout(300);
  };
  const reopen = async () => {
    await page.click('#modal-keys [data-keys-tab="keys"]'); await page.click('#modal-keys [data-keys-tab="ca"]'); await page.waitForTimeout(800);
  };

  if (mode === 'partner') {
    const B = process.env.PEER_BASE;
    const st = await api('GET', 'api/ca');
    if (!st.exists) await api('POST', 'api/ca', { name: 'Leitstelle', passphrase: PASS, constraints: st.defaults, app_cert: true });
    if (B) {
      const b = await session(B);
      if (!(await b.api('GET', 'api/ca')).exists) console.log('partner', JSON.stringify(await api('POST', 'api/ca/partner', { passphrase: PASS })).slice(0, 120));
      if ((await b.api('GET', 'api/ca')).issued.length === 0) await b.api('POST', 'api/ca/issue', { common_name: 'kamera-b-02', sans: ['10.20.2.22'], days: 397 });
    }
    for (let i = 0; i < 60 && !(await api('GET', 'api/ca')).peer?.tls_verified; i++) await new Promise((r) => setTimeout(r, 3000));
    await page.click('#btn-keys'); await page.waitForSelector('#ca-status .ca-card');
    await reopen();
    await only(['ca-partner-details']);
    // Ausstellen-Bereich zeigen (Erneuerung), Passphrase als Punkte
    await page.fill('#ca-partner-pass', PASS);
    await page.evaluate(() => document.activeElement && document.activeElement.blur());
    await page.evaluate(() => document.querySelector('#ca-partner-details').scrollIntoView({ block: 'start' }));
    await page.waitForTimeout(300);
    await mark(page, [
      { sel: '#ca-partner-status .ca-kv:nth-of-type(2)', n: 1, side: 'r' },
      { sel: '#ca-partner-status .ca-kv:nth-of-type(3)', n: 2, side: 'r' },
      { sel: '#ca-partner-status .ca-kv:nth-of-type(4)', n: 3, side: 'r' },
      { sel: '#ca-partner-pass', n: 4, side: 'r' },
      { sel: '#btn-ca-partner', n: 5, side: 'r' },
    ]);
    if (lang === 'de' || lang === 'en') await shot(page, '81-ca-partner' + sfx, { el: '#modal-keys .modal' });
    await helpShot('ca-partner', '#modal-keys .modal');
    await browser.close();
    return;
  }

  // Ausgangslage: CA aus i_ca.js mit zwei Beispielzertifikaten; ein drittes wird gesperrt
  let st = await api('GET', 'api/ca');
  if (!st.exists) st = await api('POST', 'api/ca', { name: 'Leitstelle', passphrase: PASS, constraints: st.defaults });
  await api('PUT', 'api/ca/settings', { crl_urls: ['http://192.168.1.250:8080'] });
  let old = st.issued.find((i) => i.common_name === 'projektor-alt');
  if (!old) old = await api('POST', 'api/ca/issue', { common_name: 'projektor-alt', sans: ['10.20.3.7'], days: 397 });
  st = await api('GET', 'api/ca');
  if (!st.issued.find((i) => i.common_name === 'projektor-alt').revoked_at) await api('POST', `api/ca/issued/${old.serial}/revoke`, { reason: 'cessationOfOperation' });

  // Bild 1: Sperren und Sperrlisten
  await page.click('#btn-keys'); await page.waitForSelector('#ca-status .ca-card');
  await reopen();
  await only(['ca-list-details', 'ca-crl-details']);
  await page.selectOption('#ca-reason', 'keyCompromise');
  await page.evaluate(() => document.querySelector('#ca-list-details').scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#ca-reason', n: 1, side: 'tr' },
    { sel: '#ca-list .ca-row:not(.ca-revoked) .btn.danger', n: 2, side: 'tl' },
    { sel: '#ca-list .ca-revoked', n: 3, side: 'tl' },
    { sel: '#ca-crl-status .ca-card', n: 4, side: 'tl' },
    { sel: '#ca-crl-urls', n: 5, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '78-ca-sperren' + sfx, { el: '#modal-keys .modal' });
  await helpShot('ca-revoke', '#modal-keys .modal');
  await unmark(page);

  // Bild 2: Sicherung und Wiederherstellung
  await only(['ca-backup-details']);
  await page.fill('#ca-bk-pass', PASS); await page.fill('#ca-bk-pw', BK_PW); await page.fill('#ca-bk-pw2', BK_PW);
  await page.evaluate(() => document.activeElement && document.activeElement.blur());
  await page.evaluate(() => document.querySelector('#ca-backup-details').scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#ca-bk-pass', n: 1, side: 'tl' },
    { sel: '#ca-bk-pw', n: 2, side: 'r' },
    { sel: '#btn-ca-backup', n: 3, side: 'r' },
    { sel: '#ca-backup-details .ca-restore .file-pick', n: 4, side: 'tl' },
    { sel: '#ca-rs-replace', n: 5, side: 'l' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '79-ca-sicherung' + sfx, { el: '#modal-keys .modal' });
  await helpShot('ca-backup', '#modal-keys .modal');
  await unmark(page);
  for (const id of ['ca-bk-pass', 'ca-bk-pw', 'ca-bk-pw2']) await page.fill('#' + id, '');
  await page.evaluate(() => document.activeElement && document.activeElement.blur());

  // Bild 3: Import (braucht „keine CA“): sichern, löschen, fotografieren, wiederherstellen
  const bk = await api('POST', 'api/ca/backup', { passphrase: PASS, password: BK_PW });
  await api('DELETE', 'api/ca', { passphrase: PASS });
  try {
    await reopen();
    await only(['ca-import-details']);
    await page.fill('#ca-imp-name', 'Leitstelle');
    await page.evaluate(() => document.activeElement && document.activeElement.blur());
    // Textfelder fürs Bild niedriger, damit der Import-Knopf mit aufs Bild passt
    await page.addStyleTag({ content: '#ca-import-details textarea { height: 58px !important; min-height: 0 !important; }' });
    await page.evaluate(() => document.querySelector('#ca-import-details .ca-mode').scrollIntoView({ block: 'start' }));
    await page.waitForTimeout(300);
    await mark(page, [
      { sel: '#ca-import-details .ca-mode', n: 1, side: 'l' },
      { sel: '#btn-ca-imp-csr', n: 2, side: 'r' },
      { sel: '#ca-imp-cert', n: 3, side: 'r' },
      { sel: '#ca-imp-chain', n: 4, side: 'r' },
      { sel: '#btn-ca-import', n: 5, side: 'r' },
    ]);
    if (lang === 'de' || lang === 'en') await shot(page, '80-ca-import' + sfx, { el: '#modal-keys .modal' });
    await helpShot('ca-import', '#modal-keys .modal');
    await unmark(page);
  } finally {
    const r = await api('POST', 'api/ca/restore', { data: bk.text, password: BK_PW });
    if (!r.exists) console.log('WIEDERHERSTELLUNG FEHLGESCHLAGEN', JSON.stringify(r));
  }
  await browser.close();
})();
