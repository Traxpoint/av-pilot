// Eigene AV-Standards: anlegen, testen, in der Discovery finden, im Baum anzeigen.
// Braucht ein simuliertes Gerät auf 127.0.0.10 (TCP 7000 mit Banner, HTTP 8081 /api/info):
//   python3 scripts/doku-screenshots/custom_sim.py &
// Aufruf: node e_custom.js de              → docs/bilder/37-eigener-standard.png, 38-eigener-standard-test.png,
//                                             39-discovery-eigener-standard.png, 40-geraet-eigener-standard.png
//         OUT=static/help/en/ node e_custom.js en help  → cstd.png, cstd-test.png, cstd-disc.png für die Hilfe (F1)
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const help = process.argv[3] === 'help';
const loc = require('./lib').LOCALES[lang];
const SIM = process.env.SIM_IP || '127.0.0.10';
(async () => {
  const { browser, page } = await launch({ locale: loc });
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  // vorhandenen Demo-Standard entfernen (Skript ist wiederholbar)
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const cur = await (await fetch(BASE + 'api/av/custom', { headers: H })).json();
  for (const c of cur.standards || []) await fetch(BASE + 'api/av/custom/' + c.id, { method: 'DELETE', headers: H });
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(800);
  await page.click('#btn-dev-stds'); await page.waitForTimeout(800);
  const newTxt = await page.evaluate(() => t('cstd.new'));
  await page.locator('.cstd-view .btn', { hasText: newTxt }).click(); await page.waitForTimeout(400);
  await page.fill('#cs-name', 'VideoWall X');
  await page.fill('#cs-desc', { de: 'Videowand-Controller (eigenes Protokoll, TCP 7000)', en: 'Video wall controller (proprietary protocol, TCP 7000)', fr: 'Contrôleur de mur vidéo (protocole propriétaire, TCP 7000)' }[lang] || require('./bildtexte').bt(lang, 'misc').cstd_desc);
  await page.selectOption('#cs-icon', 'monitor');
  await page.selectOption('#cs-color', 'purple');
  await page.selectOption('#cs-kind', 'video');
  await page.selectOption('#cs-mode', 'all');
  await page.fill('#cs-ports', '7000');
  await page.fill('#cs-kw', 'videowall-x');
  await page.fill('#cs-h0-port', '8081');
  await page.fill('#cs-h0-path', '/api/info');
  await page.fill('#cs-h0-marker', 'VideoWall X');
  await page.fill('#cs-test-ip', SIM);
  const testTxt = await page.evaluate(() => t('cstd.test.run'));
  await page.locator('.cstd-test .btn', { hasText: testTxt }).click();
  await page.waitForSelector('.cstd-test-out.ok, .cstd-test-out.err', { timeout: 20000 });
  console.log('Test:', await page.textContent('.cstd-test-out'));
  await page.evaluate(() => document.querySelector('#cs-name').scrollIntoView({ block: 'start' }));
  await mark(page, [{ sel: '#cs-name', n: 1, side: 'l' }, { sel: '#cs-mode', n: 2, side: 'l' }, { sel: '#cs-ports', n: 3, side: 'l' }, { sel: '#cs-kw', n: 4, side: 'l' }]);
  await shot(page, help ? 'cstd' : '37-eigener-standard', { el: '#win-devices' });
  await unmark(page);
  {
    await page.evaluate(() => document.querySelector('.cstd-test-out').scrollIntoView({ block: 'end' }));
    await mark(page, [{ sel: '.cstd-http', n: 5, side: 'l' }, { sel: '.cstd-test-out', n: 6, side: 'l' }]);
    await shot(page, help ? 'cstd-test' : '38-eigener-standard-test', { el: '#win-devices' });
    await unmark(page);
  }
  const saveTxt = await page.evaluate(() => t('common.save'));
  await page.locator('.cstd-edit .dev-actions .btn', { hasText: saveTxt }).click(); await page.waitForTimeout(1200);
  // Discovery
  await page.evaluate(() => document.querySelector('#win-dev-close').click());
  await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)'); await page.waitForTimeout(600);
  await page.fill('#disc-target', SIM);
  await page.fill('#disc-ports', '22,80,443');
  await page.click('#btn-disc-start');
  await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 });
  await mark(page, [{ sel: '#disc-custom-row', n: 1, side: 'l', pad: 6 }, { sel: '#disc-results', n: 2, side: 'l' }]);
  await shot(page, help ? 'cstd-disc' : '39-discovery-eigener-standard', { el: '#win-devices' });
  await unmark(page);
  if (!help) {
    await page.click('#btn-disc-import'); await page.waitForTimeout(1500);
    await page.evaluate(() => document.querySelector('#win-dev-close').click());
    await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(800);
    await page.click('#dev-tab-devices'); await page.waitForTimeout(600);
    await page.selectOption('#dev-groupby', 'standard'); await page.waitForTimeout(600);
    await page.locator('#win-devices .dev-row').filter({ hasText: SIM }).first().click(); await page.waitForTimeout(800);
    await mark(page, [{ sel: '.dev-std-info', n: 1, side: 'l' }]);
    await shot(page, '40-geraet-eigener-standard', { el: '#win-devices' });
    await unmark(page);
  }
  await browser.close();
})();
