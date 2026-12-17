// Komplett-Sicherung (v1.53): Bilder für Anleitung 22 und die eingebaute Hilfe.
// Braucht eine Demo-Installation (Passwort wie seed.js), gestartet mit LOG_ARCHIVE_DIRS=/tmp/arch-usb
// (Ordner anlegen), damit der Knopf „auf externen Speicher kopieren“ erscheint. Für eine automatische
// Sicherung „vor Update“ die App einmal mit einer älteren Version in data/app-version.json starten:
//   echo '{"version":"1.52.3","updated_at":1}' > /tmp/avdata/app-version.json   (dann App neu starten)
// Aufruf: node j_backup.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/53-sicherung-erstellen(-en).png, 54-sicherung-liste(-en).png, 55-sicherung-neustart(-en).png
//   alle  → static/help/<lang>/backup-create.png, backup-list.png, backup-restart.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const PASS = 'Demo-Sicherung-2026';
const NOTE = { de: 'vor Update auf 1.54', en: 'before update to 1.54', fr: 'avant la mise à jour 1.54' }[lang] || require('./bildtexte').bt(lang, 'misc').bk_note;
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: Math.min(900 - b.y + 8, b.height + 16) } });
    console.log('help', lang, name);
  };
  // Bild 1: Sicherung erstellen
  await page.click('#btn-archive'); await page.waitForSelector('#bk-list .bk-row');
  await page.fill('#bk-pass', PASS); await page.fill('#bk-pass2', PASS); await page.fill('#bk-note', NOTE);
  await page.evaluate(() => document.querySelectorAll('#modal-archive details:not(#bk-section)').forEach((d) => { d.open = false; }));
  await mark(page, [
    { sel: '#btn-archive', n: 1, side: 'b' },
    { sel: '#bk-info', n: 2, side: 'r' },
    { sel: '#bk-section .form-grid', n: 3, side: 'r' },
    { sel: '#bk-section .bk-opts', n: 4, side: 'r' },
    { sel: '#btn-bk-create', n: 5, side: 'l' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '53-sicherung-erstellen' + sfx, { el: '#modal-archive .modal' });
  await helpShot('backup-create', '#modal-archive .modal');
  await unmark(page);
  // Bild 2: Liste mit Aktionen
  await page.evaluate(() => document.querySelector('#bk-list').scrollIntoView({ block: 'center' }));
  await page.waitForTimeout(300);
  const man = '#bk-list .bk-row:has(.bk-kind-manual)';
  await mark(page, [
    { sel: '#bk-list .bk-row:has(.bk-kind-auto) .bk-kind', n: 1, side: 'tr' },
    { sel: man + ' button[title]', n: 2, side: 'b' },
    { sel: man + ' button:nth-of-type(2)', n: 3, side: 'b' },
    { sel: man + ' .btn.danger:not(:last-child)', n: 4, side: 'b' },
    { sel: '#bk-section .file-pick .file-btn', n: 5, side: 'b' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '54-sicherung-liste' + sfx, { el: '#modal-archive .modal' });
  await helpShot('backup-list', '#modal-archive .modal');
  await unmark(page);
  // Bild 3: Neustart-Anzeige (nur die Anzeige, ohne echte Wiederherstellung)
  await page.evaluate(() => {
    document.querySelector('#modal-archive').classList.add('hidden');
    const ov = document.createElement('div'); ov.className = 'bk-restart';
    ov.innerHTML = `<div class="bk-restart-box"><div class="bk-spin" style="animation:none"></div><div>${t('bk.restarting')}</div></div>`;
    document.body.appendChild(ov);
  });
  await page.waitForTimeout(300);
  if (lang === 'de' || lang === 'en') await shot(page, '55-sicherung-neustart' + sfx, {});
  await helpShot('backup-restart', '.bk-restart-box');
  await browser.close();
})();
