// SSH-CA in der Schlüsselverwaltung (CA-Stufe 3, v1.75): Bilder für Anleitung 32 und die eingebaute
// Hilfe. Braucht eine Installation mit Admin-Passwort wie seed.js und einen OpenSSH-Server, auf dem
// der Benutzer sudo ohne Passwort hat – z. B. das Testziel sshca aus test/targets
// (docker compose -f test/targets/docker-compose.yml up -d sshca), Adresse über SSHCA_TARGET.
// Legt beim ersten Aufruf die SSH-CA, eine Benutzergruppe „Techniker“, Rollen und die Verbindung
// „Encoder-Server FOH“ an und richtet das Gerät ein; weitere Aufrufe (andere Sprache) nutzen das.
// Aufruf: node r_sshca.js de|en|fr|it|pl|es|cs|da|sv|fi|nl
//   de/en → docs/bilder/82-sshca-mein-zertifikat(-en).png, 83-sshca-rollen(-en).png,
//           84-sshca-geraet(-en).png, 85-sshca-verbindung(-en).png
//   alle  → static/help/<lang>/sshca-mine.png, sshca-roles.png, sshca-setup.png, sshca-conn.png
const path = require('path');
const { launch, mark, unmark, shot, BASE } = require('./lib');
const lang = process.argv[2] || 'de';
const loc = require('./lib').LOCALES[lang];
const sfx = lang === 'de' ? '' : `-${lang}`;
const HELP = path.resolve(__dirname, '../../static/help', lang) + '/';
const HOST = process.env.SSHCA_TARGET || '172.31.250.15';
(async () => {
  const r = await (await fetch(BASE + 'api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ username: 'admin', password: 'AvPilot-Demo-2026' }) })).json();
  const H = { 'content-type': 'application/json', authorization: 'Bearer ' + r.token };
  const api = async (m, p, b) => (await fetch(BASE + p, { method: m, headers: H, body: b ? JSON.stringify(b) : undefined })).json();
  // Ausgangslage: SSH-CA, Rollen, Verbindungen, eingerichtetes Gerät
  if (!(await api('GET', 'api/sshca')).exists) await api('POST', 'api/sshca', {});
  let groups = await api('GET', 'api/user-groups');
  if (!groups.find((g) => g.name === 'Techniker')) { await api('POST', 'api/user-groups', { name: 'Techniker', admin: false }); groups = await api('GET', 'api/user-groups'); }
  const st = await api('GET', 'api/sshca');
  await api('PUT', 'api/sshca/settings', { ...st.settings, roles: [
    { group: groups.find((g) => g.admin).id, principals: ['pilot', 'root'] },
    { group: groups.find((g) => g.name === 'Techniker').id, principals: ['av-ops'], source_address: '10.20.0.0/16' }] });
  const state = await api('GET', 'api/state');
  const conn = { id: '', name: 'Encoder-Server FOH', protocol: 'ssh', host: HOST, port: 22, username: 'pilot', auth_method: 'password', password: 'secret123', notes: '', post_login: [], forwards: [], allowed_groups: [] };
  let pw = state.connections.find((c) => c.name === conn.name);
  if (!pw) pw = await api('POST', 'api/connections', conn);
  let cc = state.connections.find((c) => c.name === conn.name + ' (SSH-CA)');
  if (!cc) cc = await api('POST', 'api/connections', { ...conn, name: conn.name + ' (SSH-CA)', auth_method: 'sshca', password: null });
  if (!st.hosts || !st.hosts.length) {
    const s = await api('POST', 'api/sshca/setup', { conn_id: pw.id, user_ca: true, host_cert: true, revoked: true, names: ['encoder-foh.local'], run: true });
    if (!s.ok) console.log('Einrichtung fehlgeschlagen', s.output || s.error);
    await new Promise((res) => setTimeout(res, 1500));
    await api('POST', `api/connections/${cc.id}/test`, {});
  }
  const { browser, page } = await launch({ locale: loc });
  await page.goto(BASE); await page.evaluate((t) => { localStorage.setItem('avpilot_token', t); localStorage.setItem('avpilot_keys_tab', 'sshca'); }, r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.addStyleTag({ content: '#toast, .toast { display: none !important; }' });
  const helpShot = async (name, sel) => {
    const h = await page.$(sel); const b = await h.boundingBox();
    await page.screenshot({ path: HELP + name + '.png', clip: { x: Math.max(0, b.x - 8), y: Math.max(0, b.y - 8), width: b.width + 16, height: Math.min(900 - b.y + 8, b.height + 16) } });
    console.log('help', lang, name);
  };
  const only = async (open) => page.evaluate((open) => {
    document.querySelectorAll('#keys-pane-sshca details.key-details').forEach((d) => { d.open = open.includes(d.id); });
    const how = document.querySelector('#sshca-status .ca-howto'); if (how) how.open = open.includes('howto');
  }, open);
  await page.click('#btn-keys'); await page.waitForSelector('#sshca-status .ca-card'); await page.waitForTimeout(500);
  // Bild 1: Status + Mein SSH-Zertifikat
  await only(['sshca-mine-details', 'howto']);
  await page.selectOption('#sshca-key', '');
  await page.fill('#sshca-pub', 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOtXhJb7kRm2QeqWbS0aGQ5o2Yh0c4mBq3vT7xLzv1Kp anna@laptop');
  await page.evaluate(() => document.querySelector('#keys-pane-sshca').scrollTop = 0);
  await mark(page, [
    { sel: '#modal-keys [data-keys-tab="sshca"]', n: 1, side: 'r' },
    { sel: '#sshca-status .btn-row', n: 2, side: 'r' },
    { sel: '#sshca-status .ca-howto', n: 3, side: 'tl' },
    { sel: '#sshca-mine-hint', n: 4, side: 'l' },
    { sel: '#sshca-pub', n: 5, side: 'r' },
    { sel: '#btn-sshca-mine', n: 6, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '82-sshca-mein-zertifikat' + sfx, { el: '#modal-keys .modal' });
  await helpShot('sshca-mine', '#modal-keys .modal');
  await unmark(page);
  // Bild 2: Rollen und Einstellungen
  await only(['sshca-roles-details']);
  await page.evaluate(() => document.querySelector('#sshca-roles-details').scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#sshca-roles .sshca-role select', n: 1, side: 'l' },
    { sel: '#sshca-roles .sshca-role:nth-child(2) input', n: 2, side: 'tl' },
    { sel: '#sshca-roles .sshca-role:nth-child(2) label:nth-child(3) input', n: 3, side: 'tl' },
    { sel: '.sshca-settings', n: 4, side: 'r' },
    { sel: '#sshca-set-mfa', n: 5, side: 'l' },
    { sel: '#sshca-set-strict', n: 6, side: 'l' },
    { sel: '#btn-sshca-save', n: 7, side: 'r' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '83-sshca-rollen' + sfx, { el: '#modal-keys .modal' });
  await helpShot('sshca-roles', '#modal-keys .modal');
  await unmark(page);
  // Bild 3: Gerät einrichten (Befehle anzeigen) + signierte Geräte
  await only(['sshca-setup-details', 'sshca-hosts-details']);
  await page.selectOption('#sshca-conn', pw.id);
  await page.fill('#sshca-names', 'encoder-foh.local');
  await page.uncheck('#sshca-do-host');
  await page.click('#btn-sshca-script');
  await page.waitForSelector('#sshca-setup-out .sshca-pre');
  await page.check('#sshca-do-host');
  await page.evaluate(() => { const p = document.querySelector('#sshca-setup-out .sshca-pre'); p.style.maxHeight = '150px'; document.querySelector('#sshca-setup-details').scrollIntoView({ block: 'start' }); });
  await page.waitForTimeout(300);
  await mark(page, [
    { sel: '#sshca-conn', n: 1, side: 'l' },
    { sel: '#sshca-names', n: 2, side: 'r' },
    { sel: '#sshca-do-user', n: 3, side: 'l' },
    { sel: '#btn-sshca-run', n: 4, side: 'b' },
    { sel: '#btn-sshca-script', n: 5, side: 'r' },
    { sel: '#sshca-hosts .ca-row', n: 6, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '84-sshca-geraet' + sfx, { el: '#modal-keys .modal' });
  await helpShot('sshca-setup', '#modal-keys .modal');
  await unmark(page);
  // Bild 4: Verbindung mit Anmeldeart SSH-Zertifikat
  await page.click('#modal-keys [data-close]');
  await page.evaluate((id) => openConnModal(connById(id)), cc.id);
  await page.waitForTimeout(500);
  await mark(page, [
    { sel: '#f-user', n: 1, side: 'r' },
    { sel: '#auth-sshca', n: 2, side: 'l' },
    { sel: '#wrap-sshca', n: 3, side: 'r' },
    { sel: '#btn-test-conn', n: 4, side: 'tl' },
  ]);
  if (lang === 'de' || lang === 'en') await shot(page, '85-sshca-verbindung' + sfx, { el: '#modal-conn .modal' });
  await helpShot('sshca-conn', '#modal-conn .modal');
  await unmark(page);
  await browser.close();
})();
