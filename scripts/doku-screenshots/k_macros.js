// Makro-/Skript-Bibliothek in Multi-Exec (v1.56): Bilder für Anleitung 25 und die eingebaute Hilfe.
// Braucht eine laufende Demo-Installation (Passwort wie seed.js, sonst env PASS). Legt bei Bedarf drei
// SSH-Verbindungen (Gruppe „Leitstelle“) und Beispiel-Makros in der jeweiligen Sprache an.
// Aufruf: node k_macros.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/60-makro-bibliothek(-en).png, 61-makro-bearbeiten(-en).png, 62-makro-export(-en).png
//   alle  → static/help/<lang>/mx-lib.png, mx-edit.png, mx-export.png (1200 px nach optimize.py)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const PASS = process.env.PASS || 'AvPilot-Demo-2026';
const L = {
  de: { site: 'Leitstelle', reboot: 'Neustart', stream: 'Stream umschalten', fw: 'Firmware-Stand', logs: 'Logs sichern', rd: 'Gerät neu starten', ld: 'Log-Dateien packen und auflisten', lbl: 'Stream-Adresse' },
  en: { site: 'Control room', reboot: 'Reboot', stream: 'Switch stream', fw: 'Firmware version', logs: 'Back up logs', rd: 'Restart the device', ld: 'Pack and list log files', lbl: 'Stream address' },
  fr: { site: 'Salle de contrôle', reboot: 'Redémarrage', stream: 'Changer de flux', fw: 'Version du firmware', logs: 'Sauvegarder les journaux', rd: "Redémarrer l'appareil", ld: 'Compresser et lister les journaux', lbl: 'Adresse du flux' },
}[lang] || require('./bildtexte').bt(lang, 'macros');
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: PASS }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const api = async (p, m = 'GET', b) => (await fetch(BASE + p.replace(/^\//, ''), { method: m, headers: H, body: b && JSON.stringify(b) })).json();
  // Demo-Daten (nur wenn noch nicht vorhanden)
  const st = await api('/api/state');
  let site = st.groups.find((g) => g.name === L.site);
  if (!site) site = await api('/api/groups', 'POST', { name: L.site, color: '#16a34a' });
  for (const [n, h] of [['NVX Encoder 1', '192.0.2.81'], ['NVX Decoder 1', '192.0.2.82'], ['Lightware MX2', '192.0.2.83']])
    if (!st.connections.some((c) => c.name === n))
      await api('/api/connections', 'POST', { id: '', name: n, protocol: 'ssh', group_id: site.id, host: h, port: 22, username: 'admin', auth_method: 'password', password: 'x', forwards: [], allowed_groups: [] });
  const have = (await api('/api/snippets')).map((s) => s.name);
  const add = (o) => (have.includes(o.name) ? null : api('/api/snippets', 'POST', { id: '', kind: 'macro', ...o }));
  await add({ name: L.reboot, category: 'Crestron/NVX', commands: ['reboot'], description: L.rd });
  await add({ name: L.stream, category: 'Crestron/NVX', commands: ['streamlocation {URL}', 'showstatus'], variables: [{ name: 'URL', default: 'rtsp://192.0.2.81/live.sdp', label: L.lbl }] });
  await add({ name: L.fw, category: 'Crestron', commands: ['ver', 'showhw'] });
  await add({ name: L.logs, category: 'Linux', kind: 'script', description: L.ld, shared: true, commands: ['#!/bin/sh', 'set -e', 'for f in /var/log/*.log; do', '  gzip -c "$f" > /tmp/$(basename "$f").gz', 'done', 'ls -l /tmp/*.gz'] });
  await add({ name: 'Uptime', category: '', commands: ['uptime'] });

  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_macro_open', '[]'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: Math.min(900 - b.y + 8, b.height + 16) } });
    console.log('help', lang, name);
  };
  // Bild 1: Bibliothek in Multi-Exec, Makro mit Variable geladen
  await page.click('#btn-multiexec'); await page.waitForSelector('#mx-lib .mx-folder');
  await page.click('#mx-lib .mx-folder:has-text("Crestron")');
  await page.click('#mx-lib .mx-folder:has-text("NVX")');
  await page.click(`#mx-lib .mx-item:has-text("${L.stream}")`);
  await page.click('#multi-conn-list .dev-pick-head');
  await page.hover(`#mx-lib .mx-item:has-text("${L.reboot}")`);
  await mark(page, [
    { sel: '#mx-lib .mx-lib-head', n: 1, side: 'tr' },
    { sel: '#mx-lib .mx-folder', n: 2, side: 'l' },
    { sel: '#mx-lib .mx-item .mx-acts', n: 3, side: 'tr' },
    { sel: '#mx-current', n: 4, side: 'tl' },
    { sel: '#mx-kind', n: 5, side: 'tr' },
    { sel: '#btn-mx-saveas', n: 6, side: 'tr' },
    { sel: '#mx-vars', n: 7, side: 'r' },
    { sel: '#btn-multi-run', n: 8, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '60-makro-bibliothek' + sfx, { el: '#modal-multiexec .modal' });
  await helpShot('mx-lib', '#modal-multiexec .modal');
  await unmark(page);
  // Bild 2: Skript bearbeiten
  await page.click('#mx-lib .mx-folder:has-text("Linux")');
  await page.hover(`#mx-lib .mx-item:has-text("${L.logs}")`);
  await page.click(`#mx-lib .mx-item:has-text("${L.logs}") .mx-acts button >> nth=1`);
  await page.waitForSelector('#modal-macro:not(.hidden)');
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#macro-folder', n: 1, side: 'tr' },
    { sel: '#macro-kind', n: 2, side: 'l' },
    { sel: '#macro-cmds', n: 3, side: 'l' },
    { sel: '#macro-vars', n: 4, side: 'l' },
    { sel: '#modal-macro .mx-share', n: 5, side: 'l' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '61-makro-bearbeiten' + sfx, { el: '#modal-macro .modal' });
  await helpShot('mx-edit', '#modal-macro .modal');
  await unmark(page);
  await page.click('#modal-macro [data-close]');
  // Bild 3: Export-Menü und Import
  await page.hover(`#mx-lib .mx-item:has-text("${L.logs}")`);
  await page.click(`#mx-lib .mx-item:has-text("${L.logs}") .mx-acts button >> nth=3`);
  await page.waitForSelector('.mx-menu');
  await mark(page, [
    { sel: '.mx-menu', n: 1, side: 'r' },
    { sel: '#mx-lib .mx-lib-head button:nth-of-type(3)', n: 2, side: 'b' },
    { sel: '#mx-lib .mx-lib-head button:nth-of-type(4)', n: 3, side: 'tr' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '62-makro-export' + sfx, { el: '#modal-multiexec .modal' });
  await helpShot('mx-export', '#modal-multiexec .modal');
  await browser.close();
})();
