// Bildschirmfotos „Systemzustand“ für die Anleitungen zu Umgebungsvariablen (env-check, peer-ok, hb-ok).
// Voraussetzung: zwei gekoppelte Knoten mit Heartbeat, z. B. (Adressen 10.0.0.1/10.0.0.2 als Alias auf lo):
//   K=$(openssl rand -hex 32)
//   DATA_DIR=/tmp/nodeA WEB_LISTEN_ADDRS=10.0.0.1 SNMP_TRAP_LISTEN_ADDR=10.0.0.1 PEER_URL=https://10.0.0.2:8080 \
//     PEER_KEY=$K HEARTBEAT_URL=http://10.0.0.1:9999/ping HEARTBEAT_INTERVAL=30 NO_PROXY='*' target/release/av-pilot &
//   (Knoten B entsprechend mit 10.0.0.2 / PEER_URL=https://10.0.0.1:8080; Heartbeat-Ziel: python3 -m http.server 9999)
// Aufruf: BASE=https://10.0.0.1:8080/ node g_env.js de|en|fr|it|pl|es|cs|da|sv|fi|nl   (Passwort wie a_login.js: DEMO_PW)
const path = require('path');
const { chromium } = require('playwright');
const { mark, unmark } = require('./lib');
const lang = process.argv[2] || 'de';
const locale = require('./lib').LOCALES[lang];
const OUT = path.resolve(__dirname, '../../static/help', lang) + '/';
const BASE = process.env.BASE || 'https://10.0.0.1:8080/';
const PW = process.env.DEMO_PW || 'AvPilot-Demo-2026';

async function api(p, body, token) {
  const r = await fetch(BASE + p, { method: 'POST', headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: JSON.stringify(body) });
  return r.json().catch(() => ({}));
}

(async () => {
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0';
  // Anmelden; bei frischer Installation erst das Standardpasswort ersetzen
  let r = await api('api/auth/login', { username: 'admin', password: PW });
  if (!r.token) {
    const f = await api('api/auth/login', { username: 'admin', password: 'password' });
    await api('api/auth/password', { current: 'password', new: PW, current_password: 'password', new_password: PW }, f.token);
    r = await api('api/auth/login', { username: 'admin', password: PW });
  }
  if (!r.token) throw new Error('Anmeldung fehlgeschlagen: ' + JSON.stringify(r));
  const browser = await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, locale, colorScheme: 'light', ignoreHTTPSErrors: true });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => console.log('PAGEERR', e.message));
  await page.goto(BASE); await page.evaluate((tk) => localStorage.setItem('avpilot_token', tk), r.token);
  await page.goto(BASE); await page.waitForTimeout(1200);
  await page.click('#btn-devices'); await page.waitForSelector('#win-devices:not(.hidden)'); await page.waitForTimeout(700);
  await page.click('#btn-dev-db'); await page.waitForSelector('.health-box'); await page.waitForTimeout(600);
  // Zeilen des Systemzustands per Prüfungsname markierbar machen
  await page.evaluate(() => {
    const names = { peer: t('db.health.c.peer'), heartbeat: t('db.health.c.heartbeat'), clock: t('db.health.c.clock') };
    document.querySelectorAll('.health-checks li').forEach((li) => {
      const b = li.querySelector('b')?.textContent;
      for (const [k, v] of Object.entries(names)) if (b === v) li.id = 'hc-' + k;
    });
  });
  const shot = async (name) => {
    await page.waitForTimeout(300);
    const box = await (await page.$('.health-box')).boundingBox(); const p = 22;
    const btn = await (await page.$('#btn-dev-db')).boundingBox();
    const top = name === 'env-check' ? Math.min(btn.y, box.y) - p : box.y - p;
    const left = name === 'env-check' ? Math.min(btn.x, box.x) - p - 18 : box.x - p - 18;
    await page.screenshot({ path: OUT + name + '.png', clip: { x: Math.max(0, left), y: Math.max(0, top), width: Math.min(1440, box.x + box.width + p - Math.max(0, left)), height: box.y + box.height + p - Math.max(0, top) } });
    console.log(lang, name);
  };
  await mark(page, [{ sel: '#btn-dev-db', n: 1, pad: 2 }, { sel: '.health-box', n: 2, side: 'l' }, { sel: '#hc-heartbeat', n: 3, side: 'r', pad: 2 }]);
  await shot('env-check'); await unmark(page);
  await mark(page, [{ sel: '#hc-peer', n: 1, side: 'l', pad: 2 }]);
  await shot('peer-ok'); await unmark(page);
  await mark(page, [{ sel: '#hc-heartbeat', n: 1, side: 'l', pad: 2 }, { sel: '#hc-clock', n: 2, side: 'l', pad: 2 }]);
  await shot('hb-ok'); await unmark(page);
  await browser.close();
})();
