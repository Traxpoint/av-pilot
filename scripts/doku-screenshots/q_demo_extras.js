// Demo-Szenarien ab v1.68: Ergebnis nach dem Laden (LAN-Namen, Anzeige-Link, Gruppe, Makros, Firmware,
// Handbücher). Lädt „Leitstelle“ über die Oberfläche neu, damit die Ergebnisliste mit Anzeige-Link erscheint.
// Aufruf: node q_demo_extras.js de|en   → docs/bilder/77-demo-ergebnis(-en).png
//         SHOTS=/pfad node q_demo_extras.js de  → zusätzlich Statusanzeige, LAN-Tabelle, Installationsprotokoll,
//         Makros und Handbücher als PNG in /pfad (für Pull-Requests)
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const EXTRA = process.env.SHOTS;
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(800);
  await page.evaluate(() => { const w = document.querySelector('#win-devices'); if (!w.classList.contains('maximized')) document.querySelector('#win-dev-max')?.click(); });
  await page.click('#btn-dev-demo'); await page.waitForTimeout(1000);
  page.on('dialog', (d) => d.accept());
  await page.locator('.demo-card').first().locator('.demo-card-actions .btn.primary').click();
  // Rückfrage seit v1.92 als eigener Dialog statt confirm()
  await page.waitForTimeout(600);
  { const b = await page.$('.modal-backdrop.ui-dlg .btn.danger-solid, .modal-backdrop.ui-dlg .btn.primary'); if (b) await b.click(); }
  await page.waitForSelector('.demo-result', { timeout: 120000 }); await page.waitForTimeout(800);
  await page.evaluate(() => document.querySelector('#dev-detail').scrollTo(0, 0));
  await mark(page, [
    { sel: '.demo-result-list', n: 1, side: 'r' },
    { sel: '.demo-result .sbd-link-row', n: 2, side: 'r' },
  ]);
  await shot(page, '77-demo-ergebnis' + sfx, { el: '.demo-result', pad: 24 });
  await unmark(page);
  if (EXTRA) {
    const out = (n) => path.join(EXTRA, n + sfx + '.png');
    const key = await page.inputValue('.demo-result .sbd-link-row input');
    await page.screenshot({ path: out('demo-ergebnis-fenster') });
    // LAN-Namen und VLANs mit Demo-Kennzeichen
    await page.click('#btn-dev-status'); await page.waitForSelector('.sbd-nets-table'); await page.waitForTimeout(600);
    await page.evaluate(() => document.querySelector('.sbd-nets-table').scrollIntoView({ block: 'center' }));
    const h = await page.$('.sbd-nets-table'); await h.screenshot({ path: out('demo-lan-namen') });
    // Statusanzeige über den Demo-Anzeige-Link
    const p2 = await browser.newPage({ locale: loc, viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 2 });
    await p2.goto(key); await p2.waitForSelector('.sb-if'); await p2.waitForTimeout(2000);
    await p2.screenshot({ path: out('demo-statusanzeige-link') });
    await p2.goto(BASE); await p2.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
    await p2.goto(BASE + 'status'); await p2.waitForSelector('.sb-if'); await p2.waitForTimeout(2000);
    await p2.screenshot({ path: out('demo-statusanzeige') });
    await p2.close();
    console.log('extra shots in', EXTRA);
  }
  await browser.close();
})();
