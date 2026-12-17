// Admin-Menü „Einstellungen“ (v1.59): Bilder für Anleitung 27 und die eingebaute Hilfe.
// Braucht eine Demo-Installation (Passwort wie seed.js), gestartet z. B. mit
//   DATA_DIR=/tmp/avdata TLS_MODE=off PORT=8080 LOG_ARCHIVE_DIRS=/tmp/arch-usb TFTP_ALLOW=10.10.0.0/16
// (zwei Werte aus der Umgebung). Das Skript speichert BACKUP_KEEP=5 und HEARTBEAT_INTERVAL=120 im Admin-Menü
// (ohne Neustart → Hinweis „nach Neustart“).
// Aufruf: node m_appcfg.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/68-einstellungen(-en).png, 69-einstellungen-aendern, 70-einstellungen-bestaetigen, 71-einstellungen-weitere
//   alle  → static/help/<lang>/acfg-params.png, acfg-edit.png, acfg-guard.png, acfg-more.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  await fetch(BASE + 'api/appconfig', { method: 'PUT', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + r.token }, body: JSON.stringify({ values: { BACKUP_KEEP: '5', HEARTBEAT_INTERVAL: '120' } }) });
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: Math.min(900 - b.y + 8, b.height + 16) } });
    console.log('help', lang, name);
  };
  // Bild 1: Übersicht, Gruppe Sicherung
  await page.click('#btn-appcfg'); await page.waitForSelector('.acfg-row');
  await page.evaluate(() => { document.querySelector('#acfg-sec-retention').scrollIntoView({ block: 'start' }); });
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#btn-appcfg', n: 1, side: 'b' },
    { sel: '#acfg-nav', n: 2, side: 'tr' },
    { sel: '.acfg-tools', n: 3, side: 'b' },
    { sel: '#acfg-row-MONITORING_RAW_DAYS .acfg-head', n: 4, side: 'l' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '68-einstellungen' + sfx, {});
  await helpShot('acfg-params', '#modal-appcfg .modal');
  await unmark(page);
  // Bild 2: ändern (ungespeichert), Netzwerkzugang, Speichern/Neustart
  await page.evaluate(() => { document.querySelector('#acfg-list').scrollTop = 0; });
  await page.fill('#acfg-row-PORT input', '9443');
  await page.locator('#acfg-row-HTTPS_REDIRECT .switch').click();
  await page.waitForTimeout(200);
  await mark(page, [
    { sel: '#acfg-row-PORT', n: 1, side: 'l' },
    { sel: '#acfg-row-PORT .acfg-badge.crit', n: 2, side: 'b' },
    { sel: '#btn-acfg-save', n: 3, side: 'tr' },
    { sel: '#acfg-banners .acfg-banner.info', n: 4, side: 'l' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '69-einstellungen-aendern' + sfx, {});
  await helpShot('acfg-edit', '#modal-appcfg .modal');
  await unmark(page);
  await page.click('#btn-acfg-discard');
  // Bild 3: Bestätigungsleiste nach dem Neustart (nur Anzeige)
  await page.evaluate(() => {
    document.querySelector('#modal-appcfg').classList.add('hidden');
    applyGuardState({ active: true, remaining_s: 512, keys: ['PORT', 'HTTPS_REDIRECT'] });
    clearInterval(ACFG.guardTimer);
  });
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#acfg-guard-text', n: 1, side: 'b' },
    { sel: '#btn-acfg-confirm', n: 2, side: 'b' },
    { sel: '#btn-acfg-revert', n: 3, side: 'b' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '70-einstellungen-bestaetigen' + sfx, {});
  await unmark(page);
  const g = await (await page.$('#acfg-guard')).boundingBox();
  await page.screenshot({ path: HELP + 'acfg-guard.png', clip: { x: Math.max(0, g.x - 30), y: 0, width: g.width + 60, height: g.height + 60 } });
  console.log('help', lang, 'acfg-guard');
  await page.evaluate(() => applyGuardState(null));
  // Bild 4: Weitere Einstellungen
  await page.click('#btn-appcfg'); await page.waitForSelector('.acfg-row');
  await page.click('[data-acfg-tab=more]');
  await page.waitForTimeout(300);
  await mark(page, [{ sel: '.acfg-more-card', n: 1, side: 'l' }]);
  if (lang === 'de' || lang === 'en') await shot(page, '71-einstellungen-weitere' + sfx, {});
  await helpShot('acfg-more', '#modal-appcfg .modal');
  await browser.close();
})();
