// Bilder für die eingebaute Hilfe (static/help/<sprache>/): je Sprache, auf den Dialog zugeschnitten.
// Aufruf: node c_help.js de|en|fr|it|pl|es|cs|da|sv|fi|nl   (vorher seed.js; Demo-Passwort aus a_login.js)
const path = require('path');
const { launch, mark, unmark } = require('./lib');
const lang = process.argv[2] || 'de';
const locale = require('./lib').LOCALES[lang];
const OUT = path.resolve(__dirname, '../../static/help', lang) + '/';
const BASE = process.env.BASE || 'http://localhost:8080/';
const MODAL = '.modal-backdrop:not(.hidden) .modal, #win-devices:not(.hidden)';
require('fs').mkdirSync(OUT, { recursive: true });

async function login(page, user, pw) {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: user, password: pw }) })).json();
  await page.goto(BASE); await page.evaluate((tk) => localStorage.setItem('avpilot_token', tk), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
}
async function shot(page, name, el = MODAL) {
  await page.waitForTimeout(400);
  let clip;
  if (el) {
    const h = await page.$(el); const b = await h.boundingBox(); const p = 22;
    clip = { x: Math.max(0, b.x - p - 18), y: Math.max(0, b.y - p), width: Math.min(1440, b.width + 2 * p + 36), height: Math.min(900, b.height + 2 * p) };
    clip.width = Math.min(clip.width, 1440 - clip.x); clip.height = Math.min(clip.height, 900 - clip.y);
  }
  await page.screenshot({ path: OUT + name + '.png', clip });
  console.log(lang, name);
}
const T = (page, k) => page.evaluate((k) => t(k), k);
async function idByText(page, scope, key, id, pick = 'first') {
  const txt = await T(page, key);
  await page.evaluate(({ scope, txt, id, pick }) => {
    const bs = [...document.querySelectorAll(scope)].filter((b) => b.textContent.includes(txt));
    const b = pick === 'last' ? bs.pop() : bs[0]; if (b) b.id = id;
  }, { scope, txt, id, pick });
}

(async () => {
  const { browser, page } = await launch({ locale });
  await login(page, 'admin', process.env.DEMO_PW || 'AvPilot-Demo-2026');
  // Hauptfenster
  await mark(page, [{ sel: '#btn-new-conn', n: 1, side: 'b' }, { sel: '#btn-devices', n: 2, side: 'b' }, { sel: '#btn-security', n: 3, side: 'b' }, { sel: '#btn-help', n: 4, side: 'b' }, { sel: '#sidebar-filter', n: 5, side: 'tr' }]);
  await shot(page, 'main', null); await unmark(page);
  // Verbindung
  await page.click('#btn-new-conn'); await page.waitForSelector('#modal-conn:not(.hidden)');
  await page.fill('#f-name', 'Stagebox FOH (SSH)'); await page.selectOption('#f-group', { label: 'Halle 1' }).catch(() => {});
  await page.fill('#f-host', '10.10.1.10'); await page.fill('#f-user', 'admin'); await page.fill('#f-password', 'geheim123');
  await mark(page, [{ sel: '#f-name', n: 1, side: 'l' }, { sel: '#f-protocol', n: 2, side: 'r' }, { sel: '#f-group', n: 3, side: 'l' }, { sel: '#f-host', n: 4, side: 'r' }, { sel: '#f-user', n: 5, side: 'r' }, { sel: '#f-password', n: 6, side: 'r' }, { sel: '#btn-test-conn', n: 7, side: 'l' }, { sel: '#btn-save-conn', n: 8, side: 'tr' }]);
  await shot(page, 'conn'); await unmark(page);
  await page.keyboard.press('Escape'); await page.waitForTimeout(300);
  // Geräte
  await page.evaluate(() => localStorage.removeItem('avpilot_win_devices_tab'));
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(700);
  const tab = async (k) => { const l = await T(page, k); await page.locator('.dev-tabs .help-tab', { hasText: l }).click(); await page.waitForTimeout(600); };
  await page.click('#btn-dev-new'); await page.waitForTimeout(400);
  await page.fill('#dv-name', 'Verstärker Bühne links'); await page.fill('#dv-host', '10.10.1.40'); await page.fill('#dv-group', 'Halle 1/Bühne');
  await mark(page, [{ sel: '#btn-dev-new', n: 1 }, { sel: '#dv-name', n: 2, side: 'l' }, { sel: '#dv-host', n: 3, side: 'r' }, { sel: '#dv-group', n: 4, side: 'l' }, { sel: '.ux-std-details > summary', n: 5, side: 'l' }, { sel: '.dev-actions .btn.primary', n: 6, side: 'l' }]);
  await shot(page, 'dev-new'); await unmark(page);
  await page.locator('.dev-row:not(.side-dev-row)', { hasText: 'Stagebox Dante 32' }).first().click(); await page.waitForTimeout(500);
  { const b = await page.$('.modal-backdrop.ui-dlg .btn.danger-solid'); if (b) { await b.click(); await page.waitForTimeout(300); await page.locator('.dev-row:not(.side-dev-row)', { hasText: 'Stagebox Dante 32' }).first().click(); await page.waitForTimeout(500); } }
  await mark(page, [{ sel: '.dev-row.active:not(.side-dev-row)', n: 1, side: 'l' }, { sel: '.dev-std-info', n: 2, side: 'tl' }, { sel: '.dev-tabs', n: 3, side: 'tl' }]);
  await shot(page, 'tree'); await unmark(page);
  await page.click('.dev-view-note .btn'); await page.waitForTimeout(500);
  await tab('dev.tab.snmp');
  await mark(page, [{ sel: '.dev-tab-body input[type=checkbox]', n: 1, side: 'l', pad: 3 }, { sel: '#dv-snmp-ver', n: 2, side: 'l' }, { sel: '.dev-tab-body .secret-wrap', n: 3, side: 'l' }, { sel: '#dv-snmp-iv', n: 4, side: 'r' }, { sel: '.dev-actions .btn.primary', n: 5, side: 'l' }, { sel: '.dev-actions .btn:nth-child(2)', n: 6, side: 'b' }]);
  await shot(page, 'snmp'); await unmark(page);
  await tab('dev.tab.access');
  await idByText(page, '.dev-tab-body button, .dev-tab-body a', 'dev.acc.conn', 'doc-mkconn');
  await idByText(page, '.dev-tab-body button, .dev-tab-body a', 'dev.acc.openweb', 'doc-web');
  await mark(page, [{ sel: '#dv-acc-proto', n: 1, side: 'l' }, { sel: '#dv-acc-user', n: 2, side: 'l' }, { sel: '#dv-loginpass', n: 3, side: 'r' }, { sel: '#dv-acc-web', n: 4, side: 'l' }, { sel: '#doc-mkconn', n: 5, side: 'b' }, { sel: '#doc-web', n: 6, side: 'b' }]);
  await shot(page, 'access'); await unmark(page);
  await tab('dev.tab.monitor');
  await page.evaluate(() => { const b = document.querySelector('.dev-detail-pane'); b.scrollTop = b.scrollHeight; });
  await page.locator('.dev-hist button', { hasText: '7 d' }).click(); await page.waitForTimeout(800);
  await page.evaluate(() => { const m = document.querySelector('.dev-metrics'); if (m) m.style.display = 'none'; const f = document.querySelector('#dv-mon-tcp'); if (f) f.scrollIntoView({ block: 'start' }); });
  await mark(page, [{ sel: '#dv-mon-tcp', n: 1, side: 'l' }, { sel: '#dv-mon-iv', n: 2, side: 'r' }, { sel: '.dev-hist .dev-hist-head', n: 3, side: 'l' }, { sel: '.dev-actions .btn.primary', n: 4, side: 'l' }]);
  await shot(page, 'monitor'); await unmark(page);
  await page.click('#btn-dev-traps'); await page.waitForTimeout(600);
  await mark(page, [{ sel: '#btn-dev-traps', n: 1 }, { sel: '#btn-trap-settings', n: 2, side: 'r' }]);
  await shot(page, 'traps'); await unmark(page);
  await page.click('#btn-trap-settings'); await page.waitForTimeout(600);
  await page.evaluate(() => { document.querySelector('.dev-detail-pane').scrollTop = 0; });
  await mark(page, [{ sel: '#ts-community', n: 1, side: 'l' }, { sel: '#ts-unverified', n: 2, side: 'l', pad: 3 }]);
  await shot(page, 'trapset'); await unmark(page);
  await page.evaluate(() => document.querySelector('.dev-mail').scrollIntoView({ block: 'start' }));
  await mark(page, [{ sel: '#tm-enabled', n: 1, side: 'l', pad: 3 }, { sel: '.dev-mail-server', n: 2, side: 'l' }, { sel: '#tm-rcpt', n: 3, side: 'l' }]);
  await shot(page, 'mail'); await unmark(page);
  await page.evaluate(() => { const b = document.querySelector('.dev-detail-pane'); b.scrollTop = b.scrollHeight; });
  await idByText(page, '.dev-detail-pane button', 'mail.test', 'doc-testmail');
  await mark(page, [{ sel: '#tm-match', n: 4, side: 'l' }, { sel: '#tm-throttle', n: 5, side: 'l' }, { sel: '#btn-trap-save', n: 6, side: 'l' }, { sel: '#doc-testmail', n: 7, side: 'tr' }]);
  await shot(page, 'mail2'); await unmark(page);
  await page.click('#btn-dev-db'); await page.waitForTimeout(800);
  await page.evaluate(() => { const p = document.querySelector('.dev-detail-pane'); const tb = p.querySelector('table'); if (tb) tb.id = 'doc-dbtable'; });
  await idByText(page, '.dev-detail-pane button', 'db.act.maintain', 'doc-dbm');
  await page.evaluate(() => { const b = document.getElementById('doc-dbm'); if (b) b.parentElement.id = 'doc-dbacts'; });
  await mark(page, [{ sel: '#btn-dev-db', n: 1, pad: 2 }, { sel: '.db-meter', n: 2, side: 'l' }, { sel: '#doc-dbtable', n: 3, side: 'l' }, { sel: '#doc-dbacts', n: 4, side: 'l' }]);
  await shot(page, 'db'); await unmark(page);
  await page.keyboard.press('Escape'); await page.waitForTimeout(300);
  await page.evaluate(() => { const w = document.querySelector('#win-devices'); if (w && !w.classList.contains('hidden')) document.querySelector('#win-dev-close').click(); });
  // Discovery
  await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)');
  await page.fill('#disc-target', '127.0.0.4-127.0.0.6'); await page.check('#disc-snmp'); await page.waitForTimeout(200);
  await mark(page, [{ sel: '#disc-iface', n: 1, side: 'l' }, { sel: '#disc-target', n: 2, side: 'l' }, { sel: '#disc-snmp', n: 3, side: 'l', pad: 6 }, { sel: '#disc-snmp-comm', n: 4, side: 'l' }, { sel: '#btn-disc-start', n: 5, side: 'l' }]);
  await shot(page, 'disc'); await unmark(page);
  await page.click('#btn-disc-start');
  await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 }).catch(() => console.log('no import bar'));
  await page.waitForTimeout(800);
  await page.evaluate(() => document.querySelector('#disc-results').scrollIntoView({ block: 'start' }));
  await mark(page, [{ sel: '#btn-disc-import', n: 6, side: 'l' }]);
  await shot(page, 'disc2'); await unmark(page);
  await page.keyboard.press('Escape'); await page.waitForTimeout(300);
  await page.evaluate(() => { const w = document.querySelector('#win-devices'); if (w && !w.classList.contains('hidden')) document.querySelector('#win-dev-close').click(); });
  // Sicherheit
  await page.click('#btn-security'); await page.waitForSelector('#modal-security:not(.hidden)'); await page.waitForTimeout(600);
  await page.fill('#sec-pw-cur', 'AvPilot-Demo-2026'); await page.fill('#sec-pw-new', 'Neues-Passwort-2027'); await page.fill('#sec-pw-new2', 'Neues-Passwort-2027');
  await mark(page, [{ sel: '#sec-pw-cur', n: 2, side: 'l' }, { sel: '#sec-pw-new', n: 3, side: 'l' }, { sel: '#sec-pw-new2', n: 4, side: 'l' }, { sel: '#btn-sec-pw', n: 5, side: 'l' }]);
  await shot(page, 'pw'); await unmark(page);
  await page.evaluate(() => { const d = document.querySelector('#sec-smtp-details'); d.open = true; d.scrollIntoView({ block: 'start' }); }); await page.waitForTimeout(400);
  await mark(page, [{ sel: '#smtp-host', n: 1, side: 'l' }, { sel: '#smtp-sec', n: 2, side: 'l' }, { sel: '#smtp-pass', n: 3, side: 'r' }, { sel: '#btn-smtp-save', n: 4, side: 'l' }, { sel: '#btn-smtp-test', n: 5, side: 'r' }]);
  await shot(page, 'smtp'); await unmark(page);
  await page.evaluate(() => document.querySelector('#sec-users-details').scrollIntoView({ block: 'start' })); await page.waitForTimeout(400);
  await mark(page, [{ sel: '#btn-new-user-sec', n: 1, side: 'l' }, { sel: '#btn-group-create', n: 2, side: 'r' }]);
  await shot(page, 'users'); await unmark(page);
  await page.click('#btn-new-user-sec'); await page.waitForTimeout(500);
  await page.fill('#nu-name', 'techniker2'); await page.fill('#nu-pass', 'Techniker-2026'); await page.fill('#nu-pass2', 'Techniker-2026');
  await page.locator('#nu-groups label', { hasText: 'Technik' }).first().locator('input').check().catch(() => {});
  await mark(page, [{ sel: '#nu-name', n: 1, side: 'l' }, { sel: '#nu-pass', n: 2, side: 'l' }, { sel: '#nu-groups', n: 3, side: 'l' }, { sel: '#btn-nu-create', n: 4, side: 'l' }]);
  await shot(page, 'newuser', '#modal-user .modal'); await unmark(page);
  await browser.close();
  // Nur-Lesen-Ansicht
  const b2 = await launch({ locale });
  await login(b2.page, 'techniker', 'Techniker-2026');
  await b2.page.click('#btn-devices'); await b2.page.waitForSelector('#win-devices:not(.hidden)'); await b2.page.waitForTimeout(700);
  await b2.page.locator('.dev-row:not(.side-dev-row)', { hasText: 'Stagebox Dante 32' }).first().click(); await b2.page.waitForTimeout(500);
  await mark(b2.page, [{ sel: '#dev-ro-note', n: 1, side: 'l' }]);
  await shot(b2.page, 'readonly'); await b2.browser.close();
})();
