const { launch, mark, unmark, shot, BASE } = require('./lib');
const ids = require('./ids.json');
async function login(page, user, pw) {
  const r = await (await fetch('http://localhost:8080/api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: user, password: pw }) })).json();
  await page.goto(BASE); await page.evaluate((t) => localStorage.setItem('avpilot_token', t), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
}
const only = process.argv[2] ? process.argv[2].split(',') : null;
const want = (n) => !only || only.includes(n);
(async () => {
  const { browser, page } = await launch();
  page.on('console', m => { if (m.text().startsWith('MISSING')) console.log(m.text()); });
  await login(page, 'admin', 'AvPilot-Demo-2026');
  if (want('main')) {
    await mark(page, [{ sel: '#btn-new-conn', n: 1, side: 'b' }, { sel: '#btn-devices', n: 2, side: 'b' }, { sel: '#btn-security', n: 3, side: 'b' }, { sel: '#btn-help', n: 4, side: 'b' }, { sel: '#sidebar-filter', n: 5, side: 'tr' }]);
    await shot(page, '04-hauptfenster'); await unmark(page);
  }
  if (want('conn')) {
    await page.click('#btn-new-conn'); await page.waitForSelector('#modal-conn:not(.hidden)');
    await page.fill('#f-name', 'Stagebox FOH (SSH)');
    await page.selectOption('#f-protocol', 'ssh');
    await page.selectOption('#f-group', { label: 'Halle 1' }).catch(() => {});
    await page.fill('#f-host', '10.10.1.10'); await page.fill('#f-user', 'admin'); await page.fill('#f-password', 'geheim123');
    await mark(page, [{ sel: '#f-name', n: 1, side: 'l' }, { sel: '#f-protocol', n: 2, side: 'r' }, { sel: '#f-group', n: 3, side: 'l' }, { sel: '#f-host', n: 4, side: 'r' }, { sel: '#f-user', n: 5, side: 'r' }, { sel: '#f-password', n: 6, side: 'r' }, { sel: '#btn-test-conn', n: 7, side: 'l' }, { sel: '#btn-save-conn', n: 8, side: 'tr' }]);
    await shot(page, '05-verbindung-anlegen'); await unmark(page);
    await page.keyboard.press('Escape'); await page.waitForTimeout(300);
  }
  async function openDev() { await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.click('#dev-tab-devices'); await page.waitForTimeout(700); }
  const closeWin = () => page.evaluate(() => { const w = document.querySelector('#win-devices'); if (w && !w.classList.contains('hidden')) document.querySelector('#win-dev-close').click(); });
  async function selDev(name) { await page.locator('#win-devices .dev-row', { hasText: name }).first().click({ timeout: 5000 }); await page.waitForTimeout(300); const b = await page.$('.modal-backdrop.ui-dlg .btn.danger-solid'); if (b) { await b.click(); await page.waitForTimeout(300); await page.locator('#win-devices .dev-row', { hasText: name }).first().click(); } await page.waitForTimeout(500); }
  async function tab(label) { await page.locator('.dev-tabs .help-tab', { hasText: label }).click(); await page.waitForTimeout(600); }
  if (want('dev')) {
    await openDev();
    await page.click('#btn-dev-new'); await page.waitForTimeout(400);
    await page.fill('#dv-name', 'Verstärker Bühne links'); await page.fill('#dv-host', '10.10.1.40'); await page.fill('#dv-group', 'Halle 1/Bühne');
    const loc = await page.$('#dv-location'); if (loc) await loc.fill('Bühnenrack L');
    await mark(page, [{ sel: '#btn-dev-new', n: 1 }, { sel: '#dv-name', n: 2, side: 'l' }, { sel: '#dv-host', n: 3, side: 'r' }, { sel: '#dv-group', n: 4, side: 'l' }, { sel: '.ux-std-details > summary', n: 5, side: 'l' }, { sel: '.dev-actions .btn.primary', n: 6, side: 'l' }]);
    await shot(page, '06-geraet-anlegen'); await unmark(page);
    await selDev('Stagebox Dante 32');
    await mark(page, [{ sel: '#win-devices .dev-row.active', n: 1, side: 'l' }, { sel: '.dev-std-info', n: 2, side: 'tl' }, { sel: '.dev-tabs', n: 3, side: 'tl' }]);
    await shot(page, '08-geraetebaum'); await unmark(page);
    await page.click('.dev-view-note .btn'); await page.waitForTimeout(500);
    await tab('SNMP');
    await mark(page, [{ sel: '.dev-tab-body input[type=checkbox]', n: 1, side: 'l', pad: 3 }, { sel: '#dv-snmp-ver', n: 2, side: 'l' }, { sel: '.dev-tab-body .secret-wrap', n: 3, side: 'l' }, { sel: '#dv-snmp-iv', n: 4, side: 'r' }, { sel: '.dev-actions .btn.primary', n: 5, side: 'l' }, { sel: '.dev-actions .btn:nth-child(2)', n: 6, side: 'b' }]);
    await shot(page, '09-geraet-snmp'); await unmark(page);
    await tab('Zugang');
    await page.evaluate(() => { const bs=[...document.querySelectorAll('.dev-tab-body button, .dev-tab-body a')]; const a=bs.find(b=>/Verbindung anlegen/.test(b.textContent)); if(a) a.id='doc-mkconn'; const w=bs.find(b=>/Weboberfläche öffnen/.test(b.textContent)); if(w) w.id='doc-web'; });
    await mark(page, [{ sel: '#dv-acc-proto', n: 1, side: 'l' }, { sel: '#dv-acc-user', n: 2, side: 'l' }, { sel: '#dv-loginpass', n: 3, side: 'r' }, { sel: '#dv-acc-web', n: 4, side: 'l' }, { sel: '#doc-mkconn', n: 5, side: 'b' }, { sel: '#doc-web', n: 6, side: 'b' }]);
    await shot(page, '10-geraet-zugang'); await unmark(page);
    await tab('Überwachung'); await shot(page, '11-geraet-ueberwachung');
    await page.evaluate(() => { const b = document.querySelector('.dev-detail-pane'); b.scrollTop = b.scrollHeight; });
    await page.locator('.dev-hist button', { hasText: '7 d' }).click(); await page.waitForTimeout(800);
    await page.evaluate(() => { const m = document.querySelector('.dev-metrics'); if (m) m.style.display = 'none'; const f = document.querySelector('#dv-mon-tcp'); if (f) f.scrollIntoView({ block: 'start' }); });
  await mark(page, [{ sel: '#dv-mon-tcp', n: 1, side: 'l' }, { sel: '#dv-mon-iv', n: 2, side: 'r' }, { sel: '.dev-hist .dev-hist-head', n: 3, side: 'l' }, { sel: '.dev-actions .btn.primary', n: 4, side: 'l' }]);
    await shot(page, '12-geraet-verlauf'); await unmark(page);
    await page.selectOption('#dev-groupby', 'standard'); await page.waitForTimeout(500);
    await shot(page, '13-baum-nach-standard');
    await page.selectOption('#dev-groupby', 'group');
    await page.click('#btn-dev-traps'); await page.waitForTimeout(600);
    await mark(page, [{ sel: '#btn-dev-traps', n: 1 }, { sel: '#btn-trap-settings', n: 2, side: 'r' }]);
    await shot(page, '16-traps'); await unmark(page);
    await page.click('#btn-trap-settings'); await page.waitForTimeout(600);
    await page.evaluate(() => { document.querySelector('.dev-detail-pane').scrollTop = 0; });
    await mark(page, [{ sel: '#ts-community', n: 1, side: 'l' }, { sel: '#ts-unverified', n: 2, side: 'l', pad: 3 }]);
    await shot(page, '14-trap-einstellungen'); await unmark(page);
    await page.evaluate(() => document.querySelector('.dev-mail').scrollIntoView({ block: 'start' }));
    await mark(page, [{ sel: '#tm-enabled', n: 1, side: 'l', pad: 3 }, { sel: '.dev-mail-server', n: 2, side: 'l' }, { sel: '#tm-rcpt', n: 3, side: 'l' }]);
    await shot(page, '15-trap-email'); await unmark(page);
    await page.evaluate(() => { const b = document.querySelector('.dev-detail-pane'); b.scrollTop = b.scrollHeight; });
    await page.evaluate(() => { const bs=[...document.querySelectorAll('.dev-detail-pane button')]; const t=bs.find(b=>/Test-E-Mail|Test-Mail/.test(b.textContent)); if(t) t.id='doc-testmail'; });
    await mark(page, [{ sel: '#tm-match', n: 4, side: 'l' }, { sel: '#tm-throttle', n: 5, side: 'l' }, { sel: '#btn-trap-save', n: 6, side: 'l' }, { sel: '#doc-testmail', n: 7, side: 'tr' }]);
    await shot(page, '15b-trap-email-unten'); await unmark(page);
    await page.click('#btn-dev-db'); await page.waitForTimeout(800);
    await page.evaluate(() => { const p=document.querySelector('.dev-detail-pane'); const tb=p.querySelector('table'); if(tb) tb.id='doc-dbtable'; const bs=[...p.querySelectorAll('button')]; const w=bs.find(b=>/Wartung jetzt/.test(b.textContent)); if(w) w.parentElement.id='doc-dbacts'; const bar=p.querySelector('.db-bar, progress, .dev-db-bar'); });
    await mark(page, [{ sel: '#btn-dev-db', n: 1, pad: 2 }, { sel: '.db-meter', n: 2, side: 'l' }, { sel: '#doc-dbtable', n: 3, side: 'l' }, { sel: '#doc-dbacts', n: 4, side: 'l' }]);
    await shot(page, '17-datenbank'); await unmark(page);
    await page.evaluate(() => { const b = document.querySelector('.dev-detail-pane'); b.scrollTop = b.scrollHeight; });
    await shot(page, '17b-datenbank-unten');
    await page.keyboard.press('Escape'); await page.waitForTimeout(300); await closeWin();
  }
  if (want('disc')) {
    await page.click('#btn-devices'); await page.click('#dev-tab-disc'); await page.waitForSelector('#dev-pane-disc:not(.hidden)');
    await page.fill('#disc-target', '127.0.0.4-127.0.0.6');
    await page.check('#disc-snmp'); await page.waitForTimeout(200);
    await mark(page, [{ sel: '#disc-iface', n: 1, side: 'l' }, { sel: '#disc-target', n: 2, side: 'l' }, { sel: '#disc-snmp', n: 3, side: 'l', pad: 6 }, { sel: '#disc-snmp-comm', n: 4, side: 'l' }, { sel: '#btn-disc-start', n: 5, side: 'l' }]);
    await shot(page, '18-discovery-einstellungen'); await unmark(page);
    await page.click('#btn-disc-start');
    await page.waitForSelector('#disc-import-bar:not(.hidden)', { timeout: 60000 }).catch(() => console.log('no import bar'));
    await page.waitForTimeout(800);
    await page.evaluate(() => document.querySelector('#disc-results').scrollIntoView({ block: 'start' }));
    await mark(page, [{ sel: '#btn-disc-import', n: 6, side: 'l' }]);
    await shot(page, '19-discovery-ergebnis'); await unmark(page);
    await page.keyboard.press('Escape'); await page.waitForTimeout(300); await closeWin();
  }
  if (want('sec')) {
    await page.click('#btn-security'); await page.waitForSelector('#modal-security:not(.hidden)'); await page.waitForTimeout(600);
    await page.fill('#sec-pw-cur', 'AvPilot-Demo-2026'); await page.fill('#sec-pw-new', 'Neues-Passwort-2027'); await page.fill('#sec-pw-new2', 'Neues-Passwort-2027');
    await mark(page, [{ sel: '#btn-security', n: 1 }, { sel: '#sec-pw-cur', n: 2, side: 'l' }, { sel: '#sec-pw-new', n: 3, side: 'l' }, { sel: '#sec-pw-new2', n: 4, side: 'l' }, { sel: '#btn-sec-pw', n: 5, side: 'l' }]);
    await shot(page, '20-passwort-aendern'); await unmark(page);
    await page.evaluate(() => { const d = document.querySelector('#sec-smtp-details'); d.open = true; d.scrollIntoView({ block: 'start' }); });
    await page.waitForTimeout(400);
    await mark(page, [{ sel: '#smtp-host', n: 1, side: 'l' }, { sel: '#smtp-sec', n: 2, side: 'l' }, { sel: '#smtp-pass', n: 3, side: 'r' }, { sel: '#btn-smtp-save', n: 4, side: 'l' }, { sel: '#btn-smtp-test', n: 5, side: 'r' }]);
    await shot(page, '15c-email-server'); await unmark(page);
    await page.evaluate(() => document.querySelector('#sec-users-details').scrollIntoView({ block: 'start' }));
    await page.waitForTimeout(400);
    await mark(page, [{ sel: '#btn-new-user-sec', n: 1, side: 'l' }, { sel: '#btn-group-create', n: 2, side: 'r' }]);
    await shot(page, '21-benutzer-gruppen'); await unmark(page);
    await page.click('#btn-new-user-sec'); await page.waitForTimeout(500);
    await page.fill('#nu-name', 'techniker2'); await page.fill('#nu-pass', 'Techniker-2026'); await page.fill('#nu-pass2', 'Techniker-2026');
    await page.locator('#nu-groups label', { hasText: 'Technik' }).first().locator('input').check().catch(() => {});
    await shot(page, '22-benutzer-anlegen');
    await page.keyboard.press('Escape'); await page.keyboard.press('Escape'); await page.waitForTimeout(300);
  }
  if (want('help')) { await page.goto(BASE); await page.waitForTimeout(1000); await page.keyboard.press('F1'); await page.waitForTimeout(600); await shot(page, '23-hilfe'); await page.keyboard.press('Escape'); }
  if (want('ro')) {
    const { browser: b2, page: p2 } = await launch();
    const page0 = page;
    await login(p2, 'techniker', 'Techniker-2026');
    await p2.click('#btn-devices'); await p2.waitForSelector('#win-devices:not(.hidden)'); await p2.waitForTimeout(700);
    await p2.locator('.dev-row:not(.side-dev-row)', { hasText: 'Stagebox Dante 32' }).first().click(); await p2.waitForTimeout(500);
    await mark(p2, [{ sel: '#dev-ro-note', n: 1, side: 'l' }]);
    await shot(p2, '24-nur-lesen'); await b2.close();
  }
  await browser.close();
})();
