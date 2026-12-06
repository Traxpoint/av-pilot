// Bilder für Schwellwerte & Alarme: Doku (docs/bilder, de) bzw. Hilfe (HELP=<lang> → static/help/<lang>)
// Voraussetzung: Demo-Installation wie in README.md, Gerät „Switch Etage 3“ mit SNMP (snmpd auf 127.0.0.6)
const path = require('path');
const lang = process.env.HELP;
if (lang) {
  process.env.OUT = path.resolve(__dirname, '../../static/help', lang) + '/';
  process.env.SHOT_LOCALE = { de: 'de-DE', en: 'en-US', fr: 'fr-FR' }[lang];
}
const { launch, mark, unmark, shot, BASE } = require('./lib');
const N = (de, help) => (lang ? help : de);
// Mountpunkte der Demo-Umgebung (Test-Container) durch typische Gerätepfade ersetzen
const tidy = (page) => page.evaluate(() => {
  const map = [[/\/mnt\/sandboxing\/[^\s<]*/g, '/tmp'], [/\/opt\/claude-code/g, '/media/flash'], [/\/opt\/env-runner/g, '/var/log']];
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n; (n = w.nextNode());) { let v = n.nodeValue; for (const [r, x] of map) v = v.replace(r, x); if (v !== n.nodeValue) n.nodeValue = v; }
});
(async () => {
  const { browser, page } = await launch(lang ? { viewport: { width: 1280, height: 860 } } : {});
  page.on('console', m => { if (m.text().startsWith('MISSING')) console.log(m.text()); });
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  if (lang) await page.evaluate((l) => localStorage.setItem('avpilot_lang', l), lang);
  await page.goto(BASE); await page.waitForTimeout(1500);
  const T = (k) => page.evaluate((k) => t(k), k);
  // 1) Messwerte im Überwachungs-Tab
  await page.click('#btn-devices'); await page.waitForSelector('#modal-devices:not(.hidden)'); await page.waitForTimeout(700);
  await page.locator('.dev-row', { hasText: 'Switch Etage 3' }).first().click(); await page.waitForTimeout(400);
  await page.locator('.dev-tabs .help-tab', { hasText: await T('dev.tab.monitor') }).click(); await page.waitForTimeout(1500);
  // Intervall-Feld oben ins Bild, darunter Typ, Wartung und Messwerttabelle
  await page.evaluate(() => { const f = document.querySelector('#dv-mon-iv'); f.scrollIntoView({ block: 'start' }); const p = f.closest('.dev-detail-pane'); if (p) p.scrollTop -= 60; });
  await mark(page, [{ sel: '#dv-mon-iv', n: 1, side: 'l' }, { sel: '#dv-kind', n: 2, side: 'l' }, { sel: '#dv-mute', n: 3, side: 'r' }, { sel: '.met-table thead', n: 4, side: 'l' }]);
  await tidy(page); await shot(page, N('28-messwerte', 'metrics')); await unmark(page);
  // 2) Alarmliste
  await page.click('#btn-dev-alerts'); await page.waitForTimeout(1200);
  await mark(page, [{ sel: '#btn-dev-alerts', n: 1, side: 'b' }, { sel: '.alert-table tbody tr', n: 2, side: 'l' }, { sel: '.alert-ack .btn', n: 3, side: 'r' }, { sel: '.dev-detail-pane .archive-actions .btn.with-icon:last-child', n: 4, side: 'b' }]);
  await tidy(page); await shot(page, N('29-alarme', 'alerts')); await unmark(page);
  // 3) Schwellwerte: Allgemein, Intervalle, Benachrichtigung
  await page.click('#btn-dev-thresholds'); await page.waitForTimeout(1200);
  await mark(page, [{ sel: '#btn-dev-thresholds', n: 1, pad: 2 }, { sel: '#thr-iv-default', n: 2, side: 'r' }, { sel: '.thr-groups table', n: 3, side: 'r' }, { sel: '#thr-rcpt', n: 4, side: 'l' }]);
  await tidy(page); await shot(page, N('30-schwellwerte', 'thresholds')); await unmark(page);
  // 4) Vorlagen und Regeln mit Editor
  await page.evaluate(() => document.querySelector('.thr-templates').scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(300);
  await mark(page, [{ sel: '.thr-tpl', n: 1, side: 'l' }, { sel: '.thr-rules', n: 2, side: 'l' }]);
  await tidy(page); await shot(page, N('31-vorlagen-regeln', 'rules')); await unmark(page);
  await page.locator('.thr-rules tbody tr').first().locator('.thr-acts button').first().click(); await page.waitForTimeout(600);
  await page.evaluate(() => document.querySelector('.thr-editor').scrollIntoView({ block: 'center' }));
  await page.waitForTimeout(300);
  await mark(page, [{ sel: '#re-metric', n: 1, side: 'l' }, { sel: '#re-scope', n: 2, side: 'l' }, { sel: '#re-warn', n: 3, side: 'l' }, { sel: '#re-hyst', n: 4, side: 'l' }, { sel: '#re-polls', n: 5, side: 'r' }, { sel: '.thr-editor .btn.primary', n: 6, side: 'l' }, { sel: '.thr-save .btn.primary', n: 7, side: 'l' }]);
  await tidy(page); await shot(page, N('32-regel-bearbeiten', 'rule-edit')); await unmark(page);
  await browser.close();
})();
