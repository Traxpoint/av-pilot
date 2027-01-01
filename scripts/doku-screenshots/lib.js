const { chromium } = require('playwright');
const OUT = process.env.OUT || require('path').resolve(__dirname, '../../docs/bilder') + '/';
const BASE = process.env.BASE || 'http://localhost:8080/';
// Browser-Locale je Oberflächensprache (wie I18N_LANGS in static/i18n.js)
const LOCALES = { de: 'de-DE', en: 'en-US', fr: 'fr-FR', it: 'it-IT', pl: 'pl-PL', es: 'es-ES', cs: 'cs-CZ', da: 'da-DK', sv: 'sv-SE', fi: 'fi-FI', nl: 'nl-NL' };
async function launch(opts = {}) {
  const browser = await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 2, locale: process.env.SHOT_LOCALE || 'de-DE', colorScheme: 'light', ...opts });
  const page = await ctx.newPage();
  page.on('pageerror', e => console.log('PAGEERR', e.message));
  // Esc in einem geänderten Formular fragt seit v1.92 „Änderungen verwerfen?“ – für die Bilder verwerfen
  const press = page.keyboard.press.bind(page.keyboard);
  page.keyboard.press = async (key, o) => {
    await press(key, o);
    if (key !== 'Escape') return;
    await page.waitForTimeout(150);
    const b = await page.$('.modal-backdrop.ui-dlg .btn.danger-solid');
    if (b) { await b.click(); await page.waitForTimeout(250); }
  };
  return { browser, ctx, page };
}
// Markierungen: [{sel, n, label?, pad?}] -> roter Rahmen + nummerierter Kreis
async function mark(page, marks) {
  await page.evaluate((marks) => {
    document.querySelectorAll('.doc-mark').forEach(e => e.remove());
    for (const m of marks) {
      const t = typeof m.sel === 'string' ? document.querySelector(m.sel) : null;
      if (!t) { console.log('MISSING ' + m.sel); continue; }
      const r = t.getBoundingClientRect(); const p = m.pad ?? 4;
      const box = document.createElement('div'); box.className = 'doc-mark';
      Object.assign(box.style, { position: 'fixed', left: (r.left - p) + 'px', top: (r.top - p) + 'px', width: (r.width + 2 * p) + 'px', height: (r.height + 2 * p) + 'px', border: '3px solid #e11d48', borderRadius: '8px', zIndex: 99999, pointerEvents: 'none', boxShadow: '0 0 0 3px rgba(225,29,72,.18)' });
      document.body.appendChild(box);
      if (m.n != null) {
        const b = document.createElement('div'); b.className = 'doc-mark'; b.textContent = m.n;
        const side = m.side || 'tl';
        let x = r.left - p - 14, y = r.top - p - 14;
        if (side === 'tr') x = r.right + p - 14;
        if (side === 'l') { x = r.left - p - 34; y = r.top + r.height / 2 - 13; }
        if (side === 'b') { x = r.left + r.width / 2 - 13; y = r.bottom + p + 6; }
        if (side === 'r') { x = r.right + p + 8; y = r.top + r.height / 2 - 13; }
        Object.assign(b.style, { position: 'fixed', left: Math.max(2, x) + 'px', top: Math.max(2, y) + 'px', width: '26px', height: '26px', borderRadius: '50%', background: '#e11d48', color: '#fff', font: '700 15px/26px system-ui,sans-serif', textAlign: 'center', zIndex: 100000, pointerEvents: 'none', boxShadow: '0 1px 4px rgba(0,0,0,.35)' });
        document.body.appendChild(b);
      }
    }
  }, marks);
  page.on('console', () => {});
}
async function unmark(page) { await page.evaluate(() => document.querySelectorAll('.doc-mark').forEach(e => e.remove())); }
async function shot(page, name, opts = {}) {
  await page.waitForTimeout(opts.wait ?? 400);
  let clip;
  if (opts.el) { const h = await page.$(opts.el); clip = await h.boundingBox(); const p = opts.pad ?? 16; clip = { x: Math.max(0, clip.x - p), y: Math.max(0, clip.y - p), width: clip.width + 2 * p, height: clip.height + 2 * p }; }
  await page.screenshot({ path: OUT + name + '.png', clip });
  console.log('shot', name);
}
module.exports = { launch, mark, unmark, shot, BASE, OUT, LOCALES };
