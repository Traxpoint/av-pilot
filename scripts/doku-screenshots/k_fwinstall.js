// Firmware-Installation (v1.54): Reiter Ablage (5 Versionen), Installation, Installationsprotokoll.
// Braucht ein laufendes WLAN-Testgerät (Netz-Namespace mit sshd, siehe README „Firmware-Installation“)
// und eine App mit Firmware, Gerät, Vorlagen und ein paar Aufträgen.
// Aufruf: node k_fwinstall.js de   → docs/bilder/56-fw-ablage.png, 57-fw-installation.png, 58-fw-vorlage.png, 59-fw-protokoll.png
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = { de: 'de-DE', en: 'en-US', fr: 'fr-FR' }[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
(async () => {
  const { browser, page } = await launch({ locale: loc, viewport: { width: 1440, height: 1000 } });
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: process.env.ADMIN_PW || 'AvPilot-Demo-2026' }) })).json();
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_fw_tab', 'repo'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-firmware'); await page.waitForTimeout(900);
  await page.evaluate(() => { document.querySelector('#fw-servers-details').open = false; document.querySelector('#fw-upload-details').open = false; });
  await mark(page, [{ sel: '#modal-firmware .fw-tabs .help-tab.active', n: 1, side: 'r' }, { sel: '#firmware-list .fw-vcount', n: 2, side: 'r' }]);
  await shot(page, `56-fw-ablage${sfx}`, { el: '#modal-firmware .modal' });
  await unmark(page);
  await page.click('[data-fw-tab="install"]'); await page.waitForTimeout(1200);
  await page.selectOption('#fwi-when-mode', 'at'); await page.dispatchEvent('#fwi-when-mode', 'change');
  await page.locator('#fwi-devs .dev-pick-row input').first().check();
  await page.evaluate(() => document.querySelector('#modal-firmware .modal-body:not(.hidden)').scrollTop = 0);
  await mark(page, [{ sel: '#fwi-fw', n: 1, side: 'l' }, { sel: '#fwi-tpl', n: 2, side: 'r' }, { sel: '#fwi-iface', n: 3, side: 'l' }, { sel: '#fwi-at', n: 4, side: 'r' }, { sel: '#fwi-devs', n: 5, side: 'l' }, { sel: '#btn-fwi-plan', n: 6, side: 'r' }]);
  await shot(page, `57-fw-installation${sfx}`, { el: '#modal-firmware .modal' });
  await unmark(page);
  await page.evaluate(() => { const d = document.querySelector('#fwi-tpl-details'); d.open = true; });
  await page.locator('#fwi-tpl-list .btn').first().click(); await page.waitForTimeout(300);
  await page.evaluate(() => document.querySelector('#btn-fwt-save').scrollIntoView({ block: 'end' }));
  await mark(page, [{ sel: '#fwt-command', n: 1, side: 'l' }, { sel: '#fwt-ph', n: 2, side: 'l' }, { sel: '#fwt-example', n: 3, side: 'r' }]);
  await shot(page, `58-fw-vorlage${sfx}`, { el: '#modal-firmware .modal' });
  await unmark(page);
  await page.click('[data-fw-tab="log"]'); await page.waitForTimeout(1000);
  await page.locator('#fwl-list tr.clickable').first().click(); await page.waitForTimeout(900);
  await mark(page, [{ sel: '#fw-pane-log .log-actions', n: 1, side: 'l' }, { sel: '#fwl-list table', n: 2, side: 'l' }, { sel: '#fwl-detail .fwl-acts', n: 3, side: 'b' }]);
  await shot(page, `59-fw-protokoll${sfx}`, { el: '#modal-firmware .modal' });
  await unmark(page);
  await browser.close();
})();
