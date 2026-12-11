// Demo-Szenarien: Übersicht, Demo-Gerät mit Messwerten, Alarme aus dem simulierten Verlauf.
// Lädt Leitstelle, TV-Sender, Konferenzbereich und Event-Arena (die übrigen Szenarien werden entfernt).
// Aufruf: node e_demo.js de   → docs/bilder/43-demo-szenarien.png, 44-demo-geraet.png, 45-demo-alarme.png
//         node e_demo.js en   → dieselben Bilder mit Endung -en.png (für docs/en)
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = { de: 'de-DE', en: 'en-US', fr: 'fr-FR' }[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const want = ['leitstelle', 'tv', 'konferenz', 'arena'];
  const list = await (await fetch(BASE + 'api/demo', { headers: H })).json();
  for (const s of list.scenarios) {
    if (want.includes(s.id) && !s.loaded_devices) await fetch(BASE + `api/demo/${s.id}/load`, { method: 'POST', headers: H, body: '{"days":7}' });
    if (!want.includes(s.id) && s.loaded_devices) await fetch(BASE + `api/demo/${s.id}/remove`, { method: 'POST', headers: H });
  }
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.waitForSelector('#modal-devices:not(.hidden)'); await page.waitForTimeout(800);
  await page.click('#btn-dev-demo'); await page.waitForTimeout(1000);
  await page.evaluate(() => document.querySelector('.demo-grid').scrollIntoView({ block: 'start' }));
  await page.evaluate(() => document.querySelector('#dev-detail').scrollTo(0, 0));
  await mark(page, [
    { sel: '#btn-dev-demo', n: 1, side: 'b' },
    { sel: '#demo-days', n: 2, side: 'l' },
    { sel: '.demo-card .demo-card-actions', n: 3, side: 'l' },
    { sel: '.demo-bar .btn.danger', n: 4, side: 'r' },
  ]);
  await shot(page, '43-demo-szenarien' + sfx); await unmark(page);
  // Demo-Gerät mit offenem Alarm: Reiter Überwachung
  await page.fill('#dev-filter', 'Zugang Etage 2'); await page.waitForTimeout(500);
  await page.locator('.dev-row', { hasText: 'Zugang Etage 2' }).first().click(); await page.waitForTimeout(700);
  const tabMon = await page.evaluate(() => t('dev.tab.monitor'));
  await page.locator('.dev-tabs .help-tab', { hasText: tabMon }).click(); await page.waitForTimeout(1500);
  await page.evaluate(() => { const m = [...document.querySelectorAll('#dev-detail h4, #dev-detail .dev-sub')].pop(); if (m) m.scrollIntoView({ block: 'center' }); });
  await mark(page, [{ sel: '.dev-head-text .demo-badge', n: 1, side: 'r' }]);
  await shot(page, '44-demo-geraet' + sfx); await unmark(page);
  await page.fill('#dev-filter', ''); await page.waitForTimeout(300);
  await page.click('#btn-dev-alerts'); await page.waitForTimeout(1000);
  const hist = await page.evaluate(() => t('alert.mode.all'));
  await page.locator('#dev-detail .btn', { hasText: hist }).first().click().catch(() => {});
  await page.waitForTimeout(1000);
  await shot(page, '45-demo-alarme' + sfx);
  await browser.close();
})();
