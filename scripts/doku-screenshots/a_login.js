const { launch, mark, shot, BASE } = require('./lib');
(async () => {
  const { browser, page } = await launch();
  await page.goto(BASE); await page.waitForSelector('#modal-login:not(.hidden)');
  await page.fill('#login-username', 'admin'); await page.fill('#login-password', 'password');
  await mark(page, [{ sel: '#login-username', n: 1, side: 'l' }, { sel: '#login-password', n: 2, side: 'l' }, { sel: '#btn-login', n: 3, side: 'l' }]);
  await shot(page, '01-anmeldung');
  await page.evaluate(() => document.querySelectorAll('.doc-mark').forEach(e => e.remove()));
  await page.click('#btn-login'); await page.waitForSelector('#modal-pwchange:not(.hidden)');
  await page.fill('#pwchange-cur', 'password'); await page.fill('#pwchange-new', 'AvPilot-Demo-2026'); await page.fill('#pwchange-new2', 'AvPilot-Demo-2026');
  await page.click('[data-pw-eye="pwchange-new"]');
  await mark(page, [{ sel: '#pwchange-cur', n: 1, side: 'l' }, { sel: '#pwchange-new', n: 2, side: 'l' }, { sel: '#pwchange-new2', n: 3, side: 'l' }, { sel: '[data-pw-eye="pwchange-new"]', n: 4, side: 'r', pad: 2 }, { sel: '#btn-pwchange', n: 5, side: 'l' }]);
  await shot(page, '02-erster-passwortwechsel');
  await page.evaluate(() => document.querySelectorAll('.doc-mark').forEach(e => e.remove()));
  await page.click('#btn-pwchange'); await page.waitForTimeout(1500);
  // Seit v1.82 erscheint danach der Einrichtungsassistent (eigene Bilder: t_setup.js) – für die leere Startseite schließen
  if (await page.$('#modal-setup:not(.hidden)')) { await page.click('#btn-setup-later'); await page.waitForTimeout(300); }
  await shot(page, '03-startseite-leer');
  await browser.close();
})();
