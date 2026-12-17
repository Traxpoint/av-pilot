// Anmeldung + erzwungener Passwortwechsel für die Hilfe (frische Installation nötig).
// Aufruf: BASE=http://localhost:8081/ node login_help.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
const path = require('path');
const { launch, mark, unmark } = require('./lib');
const lang = process.argv[2] || 'de';
const OUT = path.resolve(__dirname, '../../static/help', lang) + '/';
const BASE = process.env.BASE || 'http://localhost:8080/';
(async () => {
  const { browser, page } = await launch({ locale: require('./lib').LOCALES[lang] });
  const cut = async (name, sel) => { await page.waitForTimeout(400); const b = await (await page.$(sel)).boundingBox(); await page.screenshot({ path: OUT + name + '.png', clip: { x: b.x - 60, y: b.y - 20, width: b.width + 120, height: b.height + 40 } }); console.log(lang, name); };
  await page.goto(BASE); await page.waitForSelector('#modal-login:not(.hidden)');
  await page.fill('#login-username', 'admin'); await page.fill('#login-password', 'password');
  await mark(page, [{ sel: '#login-username', n: 1, side: 'l' }, { sel: '#login-password', n: 2, side: 'l' }, { sel: '#btn-login', n: 3, side: 'l' }]);
  await cut('login', '#modal-login .modal'); await unmark(page);
  await page.click('#btn-login'); await page.waitForSelector('#modal-pwchange:not(.hidden)');
  await page.fill('#pwchange-cur', 'password'); await page.fill('#pwchange-new', 'AvPilot-Demo-2026'); await page.fill('#pwchange-new2', 'AvPilot-Demo-2026');
  await page.click('[data-pw-eye="pwchange-new"]');
  await mark(page, [{ sel: '#pwchange-cur', n: 1, side: 'l' }, { sel: '#pwchange-new', n: 2, side: 'l' }, { sel: '#pwchange-new2', n: 3, side: 'l' }, { sel: '[data-pw-eye="pwchange-new"]', n: 4, side: 'r', pad: 2 }, { sel: '#btn-pwchange', n: 5, side: 'l' }]);
  await cut('pwchange', '#modal-pwchange .modal');
  await browser.close();
})();
