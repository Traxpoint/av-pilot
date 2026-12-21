// Versionen/Varianten (v1.81) in der Discovery: braucht den Simulator variant_sim.py (Netz 10.82.0.0/24
// an vh2, siehe test/simulators/sim-net.sh). Aufruf: OUT=/tmp/shots/ node e_variants.js de|en
// → 90-discovery-varianten(-en).png (Ergebnisliste mit Varianten in den Abzeichen)
const { launch, shot, mark, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
(async () => {
  const { browser, page } = await launch({ locale: loc });
  await page.setViewportSize({ width: 1440, height: 1500 });
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)');
  await page.evaluate(() => document.querySelector('#win-dev-max') && document.querySelector('#win-dev-max').click());
  await page.waitForTimeout(500);
  await page.selectOption('#disc-iface', 'vh2').catch(() => console.log('kein vh2'));
  await page.fill('#disc-target', '10.82.0.0/28');
  await page.fill('#disc-ports', '22,5960');
  await page.click('#btn-disc-start');
  await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 });
  await page.evaluate(() => document.querySelector('#disc-results').scrollIntoView());
  await mark(page, [{ sel: '#disc-results tbody tr:nth-child(1) .av-var', n: 1, side: 'r' }, { sel: '#disc-results tbody tr:nth-child(4) .av-var', n: 2, side: 'b' }]);
  await shot(page, (lang === 'de' ? '90-discovery-varianten' : '90-discovery-varianten-en'), { el: '#disc-results' });
  await browser.close();
})();
