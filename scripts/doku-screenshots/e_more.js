// Weitere Standards (v1.78) in der Discovery: braucht den Simulator more_sim.py (Netz 10.81.0.0/24
// an xh0, siehe test/simulators/sim-net.sh). Aufruf: OUT=/tmp/shots/ node e_more.js de|en
// → disc-more-<lang>.png (Ergebnisliste) und disc-more-opt-<lang>.png (Option)
const { launch, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
(async () => {
  const { browser, page } = await launch({ locale: loc });
  await page.setViewportSize({ width: 1440, height: 1300 });
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)');
  await page.evaluate(() => document.querySelector('#win-dev-max') && document.querySelector('#win-dev-max').click());
  await page.waitForTimeout(500);
  await page.selectOption('#disc-iface', 'xh0').catch(() => console.log('kein xh0'));
  await page.fill('#disc-target', '10.81.0.0/28');
  await page.fill('#disc-ports', '22,80');
  await shot(page, 'disc-more-opt-' + lang, { el: '.disc-options' });
  await page.click('#btn-disc-start');
  await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 });
  await page.evaluate(() => document.querySelector('#disc-results').scrollIntoView());
  await shot(page, 'disc-more-' + lang, { el: '#disc-results' });
  await browser.close();
})();
