// Codecs und Steuerungen in Discovery und Überwachung: braucht den Simulator platform_sim.py
// in einem Netz-Namespace (siehe README, Abschnitt „Codecs und Steuerungen“).
// Aufruf: node e_platforms.js de              → docs/bilder/35-discovery-codecs.png, 36-geraet-steuerung.png
//         OUT=static/help/en/ node e_platforms.js en help  → disc-plat.png für die Hilfe (F1)
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const help = process.argv[3] === 'help';
const loc = require('./lib').LOCALES[lang];
(async () => {
  const { browser, page } = await launch({ locale: loc });
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)');
  await page.waitForTimeout(500);
  await page.selectOption('#disc-iface', 'br-sim').catch(() => console.log('kein br-sim'));
  await page.fill('#disc-target', '10.78.0.0/28');
  await page.fill('#disc-ports', '22,80,443');
  await page.click('#btn-disc-start');
  await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 });
  await mark(page, [{ sel: '#disc-platforms', n: 1, side: 'l', pad: 6 }, { sel: '#disc-results', n: 2, side: 'l' }]);
  await shot(page, help ? 'disc-plat' : '35-discovery-codecs', { el: '#win-devices' });
  await unmark(page);
  if (!help) {
    await page.click('#btn-disc-import'); await page.waitForTimeout(1500);
    await page.evaluate(() => document.querySelector('#win-dev-close').click());
    await page.keyboard.press('Escape');
    await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(800);
    await page.click('#dev-tab-devices'); await page.waitForTimeout(600);
    await page.selectOption('#dev-groupby', 'standard'); await page.waitForTimeout(600);
    await page.locator('#win-devices .dev-row').filter({ hasText: 'CP4-SAAL1' }).first().click().catch((e) => console.log('kein CP4', e.message));
    await page.waitForTimeout(600);
    const mon = await page.evaluate(() => t('dev.tab.monitor'));
    await page.locator('.dev-tabs .help-tab', { hasText: mon }).click(); await page.waitForTimeout(500);
    const poll = await page.evaluate(() => t('dev.poll'));
    await page.locator('.dev-actions .btn', { hasText: poll }).first().click(); await page.waitForTimeout(2500);
    { const e = await page.$('.dev-view-note .btn'); if (e) { await e.click(); await page.waitForTimeout(600); } }
    await mark(page, [{ sel: '#dv-kind', n: 1, side: 'l' }, { sel: '#dv-mon-vendor', n: 2, side: 'l', pad: 3 }]);
    await shot(page, '36-geraet-steuerung', { el: '#win-devices' });
    await unmark(page);
  }
  await browser.close();
})();
