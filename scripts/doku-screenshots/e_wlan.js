// Suche über LAN und WLAN: braucht den Simulator wlan_sim.py in zwei
// Netz-Namespaces (siehe README, Abschnitt „LAN und WLAN“).
// Aufruf: node e_wlan.js de   → docs/bilder/41-discovery-lan-wlan.png, 42-discovery-wlan-ergebnis.png, 43-geraet-wlan.png (43 nur zur Kontrolle)
// App dabei mit NETIF_KINDS=lansim0=wired starten (veth zählt sonst als virtuell)
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
(async () => {
  const { browser, page } = await launch({ locale: loc });
  const r = await (await fetch('http://localhost:8080/api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)');
  await page.waitForTimeout(800);
  // Simulator-Ports (SSH + NDI); Ziel bleibt automatisch: alle LAN- und WLAN-Netze
  await page.fill('#disc-ports', '22,5960');
  await page.evaluate(() => { const s = document.querySelector('#disc-iface'); s.size = Math.min(6, s.options.length); s.style.height = 'auto'; });
  await mark(page, [{ sel: '#disc-iface', n: 1, side: 'l' }, { sel: '#disc-target', n: 2, side: 'l' }]);
  await shot(page, '41-discovery-lan-wlan', { el: '#win-devices' });
  await unmark(page);
  await page.evaluate(() => { const s = document.querySelector('#disc-iface'); s.size = 0; s.style.height = ''; });
  await page.click('#btn-disc-start');
  await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 });
  await mark(page, [{ sel: '#disc-results', n: 3, side: 'l' }]);
  await shot(page, '42-discovery-wlan-ergebnis', { el: '#win-devices' });
  await unmark(page);
  // übernehmen und im Gerätebaum zeigen (Verwaltung/Überwachung wie im LAN)
  await page.click('#btn-disc-import'); await page.waitForTimeout(1500);
  await page.evaluate(() => document.querySelector('#win-dev-close').click());
  await page.keyboard.press('Escape');
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(800);
  await page.click('#dev-tab-devices'); await page.waitForTimeout(600);
  await page.locator('#win-devices .dev-row').filter({ hasText: 'Kamera' }).first().click().catch((e) => console.log('kein Gerät', e.message));
  await page.waitForTimeout(800);
  await shot(page, '43-geraet-wlan', { el: '#win-devices' });
  await browser.close();
})();
