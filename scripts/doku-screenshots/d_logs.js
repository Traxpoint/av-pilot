// Bilder zum Logging (Logviewer, Speicher & Archiv) – für die Hilfe je Sprache und für docs/bilder (de).
// Aufruf: node d_logs.js de|en|fr|it|pl|es|cs|da|sv|fi|nl   (vorher a_login.js + seed.js; App mit LOG_ARCHIVE_DIRS=<Verzeichnis>,
// etwas Aktivität erzeugen und ggf. ältere Tage archivieren, siehe README.md)
const path = require('path');
const { launch, mark, unmark } = require('./lib');
const lang = process.argv[2] || 'de';
const locale = require('./lib').LOCALES[lang];
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const DOCS = path.resolve(__dirname, '../../docs/bilder') + '/';
const BASE = process.env.BASE || 'http://localhost:8080/';
const MODAL = '#modal-logs .modal';

async function login(page, user, pw) {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: user, password: pw }) })).json();
  await page.goto(BASE); await page.evaluate((tk) => localStorage.setItem('avpilot_token', tk), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
}
async function shot(page, file, el = MODAL) {
  await page.waitForTimeout(500);
  let clip;
  if (el) {
    const b = await (await page.$(el)).boundingBox(); const p = 22;
    clip = { x: Math.max(0, b.x - p - 18), y: Math.max(0, b.y - p), width: Math.min(1440, b.width + 2 * p + 36), height: Math.min(900, b.height + 2 * p) };
    clip.width = Math.min(clip.width, 1440 - clip.x); clip.height = Math.min(clip.height, 900 - clip.y);
  }
  await page.screenshot({ path: file, clip });
  console.log(lang, path.basename(file));
}

(async () => {
  const { browser, page } = await launch({ locale });
  await login(page, 'admin', process.env.DEMO_PW || 'AvPilot-Demo-2026');
  await page.click('#btn-logs'); await page.waitForSelector('#modal-logs:not(.hidden)'); await page.waitForTimeout(900);
  // Viewer: nur Warnungen und Fehler, damit Filter-Chips und Farben sichtbar sind
  await page.selectOption('#log-range', '604800');
  await page.selectOption('#log-lvl', 'warn'); await page.waitForTimeout(900);
  if (lang === 'de') {
    await mark(page, [{ sel: '#btn-logs', n: 1, side: 'b' }]);
    await shot(page, DOCS + '25-logging.png', null); await unmark(page);
  }
  await mark(page, [
    { sel: '.log-filters', n: 1, side: 'l' },
    { sel: '.log-table tbody tr:nth-child(1) .log-same', n: 2, side: 'l' },
    { sel: '#log-chips', n: 3, side: 'l' },
    { sel: '#btn-log-live', n: 4, side: 'b' },
  ]);
  await shot(page, HELP + 'logs.png'); await unmark(page);
  // Speicher & Archiv
  await page.click('#modal-logs [data-log-tab="store"]'); await page.waitForTimeout(900);
  await page.locator('.log-file-sel').nth(3).check(); await page.locator('.log-file-sel').nth(4).check();
  await page.evaluate(() => { document.querySelector('#log-store').scrollTop = 0; });
  await mark(page, [
    { sel: '#log-store .db-meter', n: 1, side: 'l' },
    { sel: '#log-store .log-files', n: 2, side: 'l' },
    { sel: '.log-arch-acts', n: 3, side: 'l' },
    { sel: '#log-store .log-target', n: 4, side: 'l' },
  ]);
  await shot(page, HELP + 'logs-archive.png'); await unmark(page);
  if (lang === 'de') {
    await page.locator('#log-store .log-target button').first().click(); await page.waitForTimeout(600);
    await page.evaluate(() => { document.querySelector('#log-store').scrollTop = 9999; });
    await shot(page, DOCS + '26-logging-archiv.png', null);
    await page.click('#modal-logs [data-log-tab="settings"]'); await page.waitForTimeout(600);
    await shot(page, DOCS + '27-logging-einstellungen.png', null);
  }
  await browser.close();
})();
