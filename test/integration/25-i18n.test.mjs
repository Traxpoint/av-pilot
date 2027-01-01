// API-I18N: Texte für die Oberfläche in allen elf Sprachen (seit v1.92.0, Sprachprüfung).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import vm from "node:vm";
import { startApp, setupAdmin, ROOT } from "../lib/harness.mjs";

// i18n.js wie im Browser laden (nur die Wörterbücher)
function dictionaries() {
  const src = readFileSync(join(ROOT, "static/i18n.js"), "utf8");
  const ctx = { localStorage: { getItem: () => null }, navigator: { language: "en" }, document: {} };
  vm.createContext(ctx);
  vm.runInContext(src + ";this.S=I18N_STRINGS;this.L=I18N_LANGS;this.hcText=hcText;this.t=t;", ctx);
  return ctx;
}
const D = dictionaries();
const LANGS = D.L.map((l) => l[0]);

let app, admin;
before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
});
after(async () => app && (await app.stop()));

test("API-I18N-01 Alle Sprachen haben dieselben Schlüssel wie Englisch, Platzhalter gleich", () => {
  assert.equal(LANGS.length, 11);
  const en = D.S.en;
  // acfg.ph.choice/secret sind absichtlich leer (Englisch-Rückfall)
  const optional = new Set(["acfg.ph.choice", "acfg.ph.secret"]);
  const ph = (s) => (String(s).match(/\{[a-z_0-9]+\}/gi) || []).sort().join(",");
  for (const l of LANGS) {
    const d = D.S[l];
    const missing = Object.keys(en).filter((k) => !(k in d) && !optional.has(k));
    assert.deepEqual(missing, [], `${l}: fehlende Schlüssel`);
    const extra = Object.keys(d).filter((k) => !(k in en));
    assert.deepEqual(extra, [], `${l}: Schlüssel ohne Englisch`);
    for (const k of Object.keys(en)) {
      if (!(k in d) || k.startsWith("help.") || k === "mx.vars.hint") continue; // Hilfe: Beispielnamen dürfen übersetzt sein
      assert.equal(ph(d[k]), ph(en[k]), `${l}: Platzhalter in ${k}`);
    }
  }
});

test("API-I18N-02 Jede Kennung des Systemzustands im Quelltext hat einen Text in allen Sprachen", () => {
  const codes = new Set();
  for (const f of ["health.rs", "ca.rs", "peer.rs"]) {
    const src = readFileSync(join(ROOT, "src", f), "utf8").split("#[cfg(test)]")[0];
    // check(name, level, "code", …) und part("code", …)
    for (const m of src.matchAll(/\bcheck\(\s*"[a-z_]+",\s*"(?:ok|warn|fail)",\s*"([a-z_.]+)"/g)) codes.add(m[1]);
    for (const m of src.matchAll(/\bpart\(\s*"([a-z_.]+)"/g)) codes.add(m[1]);
    for (const m of src.matchAll(/\{\s*"(ca\.(?:root|int)_[a-z]+)"\s*\}/g)) codes.add(m[1]);
    for (const m of src.matchAll(/one\(\s*"(?:ok|warn|fail)",\s*"([a-z_.]+)"/g)) codes.add(m[1]);
  }
  codes.delete("raw");
  assert.ok(codes.size >= 40, `nur ${codes.size} Kennungen gefunden – Muster prüfen`);
  for (const l of LANGS) for (const c of codes) assert.ok(("hc." + c) in D.S[l], `${l}: hc.${c} fehlt`);
});

test("API-I18N-03 /api/health liefert für jede Prüfung übersetzbare Bausteine", async () => {
  const r = await admin.get("/api/health");
  assert.equal(r.status, 200, r.text);
  assert.ok(r.json.checks.length >= 8);
  for (const c of r.json.checks) {
    assert.ok(Array.isArray(c.parts) && c.parts.length, `${c.name}: keine Bausteine`);
    assert.ok(c.detail, `${c.name}: deutscher Text fehlt`);
    for (const p of c.parts) if (p.code !== "raw") assert.ok(("hc." + p.code) in D.S.en, `hc.${p.code} unbekannt`);
  }
  // In der Oberfläche: kein Rückfall auf den deutschen Text, keine offenen Platzhalter
  const txt = r.json.checks.map((c) => D.hcText(c)).join(" | ");
  assert.doesNotMatch(txt, /\{[a-z_]+\}/, txt);
});

test("API-I18N-04 Statische Seiten wenden die Übersetzung an (solo.html, status.html, index.html)", () => {
  for (const [html, js] of [["solo.html", "solo.js"], ["status.html", "status.js"], ["index.html", "app.js"]]) {
    const h = readFileSync(join(ROOT, "static", html), "utf8");
    const j = readFileSync(join(ROOT, "static", js), "utf8");
    if (/data-i18n/.test(h)) assert.match(j, /applyI18n\(\)/, `${js} ruft applyI18n() nicht auf`);
  }
  assert.ok(readdirSync(join(ROOT, "static/help")).length === 11, "Hilfe-Bilder für 11 Sprachen");
});

test("API-I18N-05 Texte der Geräteerkennung (Varianten, Nachweise, Herstellerdaten) werden übersetzt", () => {
  // [Text im Quelltext, Beispiel wie es der Server meldet]
  const SAMPLES = [
    ["src/avvar.rs", "AES67-Modus aktiv", "AES67-Modus aktiv"],
    ["src/avvar.rs", "Dante-Gerät mit AES67-Hinweis ({})", "Dante-Gerät mit AES67-Hinweis (mDNS _netaudio-arc._udp)"],
    ["src/avvar.rs", "AVB (ohne Milan-Hinweis)", "AVB (ohne Milan-Hinweis)"],
    ["src/avvar.rs", "RDM über Art-Net", "RDM über Art-Net"],
    ["src/avvar.rs", "TCP 5990 offen (Bridge-Host)", "TCP 5990 offen (Bridge-Host)"],
    ["src/avvar.rs", "ST 2110-20 (Video unkomprimiert)", "ST 2110-20 (Video unkomprimiert)"],
    ["src/avmore.rs", "PTP-Profil (vermutet): {why}", "PTP-Profil (vermutet): Sync-Intervall 1 s (Vorgabe Default-Profil)"],
    ["src/avmore.rs", "Priorität {}/{}", "Priorität 128/128"],
    ["src/avmore.rs", "Profil S (Video-Streaming)", "Profil S (Video-Streaming)"],
    ["src/avmore.rs", "Antwort auf PJLink-Suche %2SRCH", "Antwort auf PJLink-Suche %2SRCH"],
    ["src/avmore.rs", "Passwortschutz aktiv", "Passwortschutz aktiv"],
    ["src/av.rs", "ArtPollReply: RDM-fähig", "ArtPollReply: RDM-fähig"],
    ["src/platforms.rs", "LW3-Antwort (TCP 6107)", "LW3-Antwort (TCP 6107)"],
    ["src/platforms.rs", "\"Eingang\"", "Eingang 2"],
  ];
  const js = readFileSync(join(ROOT, "static/srvmsg.js"), "utf8");
  for (const [file, lit, sample] of SAMPLES) {
    const src = readFileSync(join(ROOT, file), "utf8");
    assert.ok(src.includes(lit.startsWith("\"") ? lit : `"${lit}"`), `${file}: Text ${lit} nicht mehr im Quelltext – Übersetzung und Test anpassen`);
    for (const l of LANGS.filter((x) => x !== "de")) {
      const ctx = { LANG: l, TextDecoder, TextEncoder };
      vm.createContext(ctx);
      vm.runInContext(js + ";this.srvText=srvText;", ctx);
      const out = ctx.srvText(sample);
      assert.notEqual(out, sample, `${l}: „${sample}“ nicht übersetzt`);
      assert.doesNotMatch(out, /\$\{\d+\}/, `${l}: offener Platzhalter in ${out}`);
    }
  }
  // Die Oberfläche übersetzt Nachweise, Varianten und Herstellerdaten beim Anzeigen
  const app = readFileSync(join(ROOT, "static/app.js"), "utf8");
  assert.match(app, /srvText\(e\.source\)/);
  assert.match(app, /srvText\(v\.label\)/);
  assert.match(app, /parts\.push\(srvText\(d\)\)/);
});
