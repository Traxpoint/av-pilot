// Lichtsteuerung in der Discovery: braucht den Simulator light_sim.py in einem
// Netz-Namespace (siehe README, Abschnitt „Lichtsteuerung“).
// Aufruf: node e_light.js de          → docs/bilder/33-discovery-licht.png, 34-geraet-licht.png
//         OUT=static/help/en/ node e_light.js en help  → disc-light.png für die Hilfe (F1)
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const help = process.argv[3] === 'help';
const loc = require('./lib').LOCALES[lang];
(async () => {
  const { browser, page } = await launch({ locale: loc });
  const r = await (await fetch('http://localhost:8080/api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)');
  await page.waitForTimeout(500);
  await page.selectOption('#disc-iface', 'vh0').catch(() => console.log('kein vh0'));
  await page.fill('#disc-target', '10.77.0.0/29');
  await page.fill('#disc-ports', '22,80,443');
  await page.click('#btn-disc-start');
  await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 });
  await mark(page, [{ sel: '#disc-light', n: 1, side: 'l', pad: 6 }, { sel: '#disc-results', n: 2, side: 'l' }]);
  await shot(page, help ? 'disc-light' : '33-discovery-licht', { el: '#win-devices' });
  await unmark(page);
  if (!help) {
    await page.click('#btn-disc-import'); await page.waitForTimeout(1500);
    await page.evaluate(() => document.querySelector('#win-dev-close').click());
    await page.keyboard.press('Escape');
    await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(800);
    await page.click('#dev-tab-devices'); await page.waitForTimeout(600);
    await page.selectOption('#dev-groupby', 'standard'); await page.waitForTimeout(600);
    await page.locator('#win-devices .dev-row').filter({ hasText: 'Truss-Node A' }).first().click().catch((e) => console.log('kein Knoten', e.message));
    await page.waitForTimeout(800);
    await shot(page, '34-geraet-licht', { el: '#win-devices' });
  }
  await browser.close();
})();
