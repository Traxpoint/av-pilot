// Handbücher & Datenblätter (v1.58): Bilder für Anleitung 24 und die eingebaute Hilfe.
// Voraussetzungen: App wie in README.md gestartet (zusätzlich NO_PROXY='*'), Demo-Passwort gesetzt,
// ein kleiner Datei-Server mit Beispiel-PDFs unter DOCS (Standard http://192.0.2.2:8099/,
// nicht 127.0.0.1 – Loopback-Adressen lehnt die App ab), z. B.:
//   (cd /tmp/docsrv && python3 -m http.server 8099 --bind 192.0.2.2)
// mit PV-E400_Datasheet.pdf, PV-E400_User_Manual.pdf (einige MB), PV-E400_Quick_Install.pdf,
// release-notes.html. Lädt das Demo-Szenario „Leitstelle“ und hinterlegt Dokumente für den
// Encoder „Polaris Vision PV-E400 IPMX“ (falls noch keine da sind).
// Aufruf: node k_manuals.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/65-handbuecher(-en).png, 66-handbuch-hinzufuegen(-en).png, 67-sicherung-handbuecher(-en).png
//   alle  → static/help/<lang>/manuals.png, manuals-add.png, manuals-backup.png (1200 px nach optimize.py)
const fs = require('fs');
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const DOCS = process.env.DOCS || 'http://192.0.2.2:8099/';
const VENDOR = 'Polaris Vision';
const MODEL = 'PV-E400 IPMX';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const j = async (p, o = {}) => (await fetch(BASE + p, Object.assign({ headers: H }, o))).json();
  const list = await j('api/demo');
  const s = list.scenarios.find((x) => x.id === 'leitstelle');
  if (!s.loaded_devices) await fetch(BASE + 'api/demo/leitstelle/load', { method: 'POST', headers: H, body: '{"days":2}' });
  const q = `vendor=${encodeURIComponent(VENDOR)}&model=${encodeURIComponent(MODEL)}`;
  let docs = (await j('api/manuals?' + q)).docs;
  const setRate = (kib, paused = false) => j('api/manuals/settings', { method: 'PUT', body: JSON.stringify({ paused, rate_kib: kib, max_file_mb: 200, max_total_mb: 4096 }) });
  if (!docs.length) {
    await setRate(10240);
    const add = (title, kind, url, model, mode = 'download') => j('api/manuals', { method: 'POST', body: JSON.stringify({ vendor: VENDOR, model, title, kind, url, mode }) });
    await add('Datenblatt PV-E400 IPMX', 'datasheet', DOCS + 'PV-E400_Datasheet.pdf', MODEL);
    await add('Polaris Vision Support-Portal', 'other', 'https://support.example.com/polaris-vision', '', 'link');
    await add('Versionshinweise Firmware 3.2', 'release_notes', DOCS + 'release-notes.html', MODEL);
    const pdf = fs.readFileSync('/tmp/docsrv/PV-E400_Quick_Install.pdf');
    await fetch(BASE + `api/manuals/upload?${q}&title=${encodeURIComponent('Kurzanleitung Installation')}&kind=quickstart&filename=PV-E400_Quick_Install.pdf`, { method: 'PUT', headers: { authorization: H.authorization, 'content-type': 'application/octet-stream' }, body: pdf });
    // warten, bis Datenblatt und Fehlerfall durch sind
    for (let i = 0; i < 60; i++) {
      docs = (await j('api/manuals?' + q)).docs;
      if (!docs.some((d) => d.status === 'queued' || d.status === 'downloading')) break;
      await sleep(1000);
    }
  }
  // Großes Handbuch langsam laden, damit „Wird geladen“ im Bild ist
  docs = (await j('api/manuals?' + q)).docs;
  let big = docs.find((d) => d.title.startsWith('Benutzerhandbuch'));
  if (big) await fetch(BASE + `api/manuals/${big.id}`, { method: 'DELETE', headers: H });
  await setRate(64);
  await j('api/manuals', { method: 'POST', body: JSON.stringify({ vendor: VENDOR, model: MODEL, title: 'Benutzerhandbuch PV-E400', kind: 'manual', url: DOCS + 'PV-E400_User_Manual.pdf', mode: 'download' }) });
  for (let i = 0; i < 40; i++) {
    const st = (await j('api/manuals/settings')).current;
    if (st && st.done > 900000) break;
    await sleep(1000);
  }

  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.click('#dev-tab-devices'); await page.waitForTimeout(700);
  await page.evaluate(() => { const w = document.querySelector('#win-devices'); if (!w.classList.contains('maximized')) document.querySelector('#win-dev-max').click(); });
  await page.fill('#dev-filter', 'Arbeitsplatz 5').catch(() => {});
  await page.waitForTimeout(500);
  await page.locator('.dev-row:not(.side-dev-row)', { hasText: /Arbeitsplatz 5|Workstation 5|Poste de travail 5/ }).first().click(); await page.waitForTimeout(500);
  const tab = page.locator('.dev-tabs .help-tab').last();
  await tab.click(); await page.waitForSelector('.man-row'); await page.waitForTimeout(1200);
  await page.evaluate(() => { const b = document.querySelector('.dev-tabs'); b.scrollIntoView({ block: 'start' }); });
  await page.waitForTimeout(300);
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: Math.min(1440 - b.x + 8, b.width + 16), height: Math.min(900 - Math.max(0, b.y - 8), b.height + 16) } });
    console.log('help', lang, name);
  };
  // Bild 1: Reiter, Status/Bandbreite, Liste mit Zuständen, Herstellerseite/Websuche
  await mark(page, [
    { sel: '.dev-tabs .help-tab:last-child', n: 1, side: 'r' },
    { sel: '.man-status', n: 2, side: 'tl' },
    { sel: '.man-row-ok .man-acts', n: 3, side: 'tl', pad: 2 },
    { sel: '.man-row-downloading .man-st, .man-row-queued .man-st', n: 4, side: 'l' },
    { sel: '.man-find', n: 5, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '65-handbuecher' + sfx);
  await unmark(page);
  await helpShot('manuals', '#dev-detail');
  // Bild 2: Dokument hinzufügen + Download-Einstellungen
  await page.evaluate(() => { document.querySelectorAll('.man-add, .man-set').forEach((d) => { d.open = true; }); document.querySelector('.man-add').scrollIntoView({ block: 'start' }); });
  await page.fill('#man-url', DOCS.replace(/\/$/, '') + '/PV-E400_API_Guide.pdf');
  await page.fill('#man-title', lang === 'de' ? 'API-Beschreibung' : lang === 'fr' ? 'Description de l’API' : lang === 'en' ? 'API guide' : require('./bildtexte').bt(lang, 'misc').man_title);
  await page.selectOption('#man-kind', 'api');
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#man-url', n: 1, side: 'tl' },
    { sel: '#man-mode', n: 2, side: 'tl' },
    { sel: '.man-add-acts .btn.primary', n: 3, side: 'b' },
    { sel: '.man-add-acts .file-pick', n: 4, side: 'b' },
    { sel: '#man-rate', n: 5, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '66-handbuch-hinzufuegen' + sfx);
  await unmark(page);
  await helpShot('manuals-add', '.man-pane');
  // Bild 3: Komplett-Sicherung fragt nach den Handbüchern
  await page.click('#win-devices .win-close, #win-devices [data-win-close]').catch(() => {});
  await page.evaluate(() => openArchiveModal());
  await page.waitForSelector('#bk-man:not(.hidden)'); await page.waitForTimeout(500);
  await page.evaluate(() => document.querySelectorAll('#modal-archive details:not(#bk-section)').forEach((d) => { d.open = false; }));
  await page.fill('#bk-pass', 'Sicherung-2026'); await page.fill('#bk-pass2', 'Sicherung-2026');
  await page.click('#btn-bk-create'); await page.waitForTimeout(400); // ohne Antwort: Hinweis + roter Rahmen
  await page.check('#bk-man-no'); await page.waitForTimeout(200);
  await page.evaluate(() => document.querySelector('#bk-man').scrollIntoView({ block: 'center' }));
  await mark(page, [{ sel: '#bk-man', n: 1, side: 'tl' }, { sel: '#btn-bk-create', n: 2, side: 'l' }]);
  if (lang === 'de' || lang === 'en') await shot(page, '67-sicherung-handbuecher' + sfx);
  await unmark(page);
  await helpShot('manuals-backup', '#bk-section .bk-form');
  await setRate(256);
  await browser.close();
})();
