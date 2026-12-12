// API-CA: eigene Zertifizierungsstelle (Schlüsselverwaltung → Zertifizierungsstelle, seit v1.50.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { request } from "node:https";
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, waitFor, hasCmd, ADMIN_PASSWORD } from "../lib/harness.mjs";

const PASS = "CA-Passphrase-2026";
/** Nicht-Admins: require_admin antwortet 401 not_authorized */
const DENIED = [401, 403];
let app, admin, viewer;
before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
});
after(async () => app && (await app.stop()));

/** PEM-Zertifikate eines Textes einzeln. */
const pems = (t) => t.match(/-----BEGIN CERTIFICATE-----[\s\S]+?-----END CERTIFICATE-----\n?/g) || [];

test("API-CA-01 CA anlegen: nur Admins, Passphrase-Pflicht, Root-Schlüssel nur verschlüsselt, Root öffentlich ladbar", async () => {
  assert.equal((await fetch(app.base + "/ca.crt")).status, 404, "ohne CA kein Root-Zertifikat");
  const st = await viewer.get("/api/ca");
  assert.equal(st.status, 200);
  assert.equal(st.json.exists, false);
  assert.ok(DENIED.includes((await viewer.post("/api/ca", { name: "Test", passphrase: PASS })).status), "Nicht-Admin legt CA an");
  const short = await admin.post("/api/ca", { name: "Test", passphrase: "kurz" });
  assert.equal(short.status, 400);
  const r = await admin.post("/api/ca", { name: "Halle", passphrase: PASS, constraints: st.json.defaults });
  assert.equal(r.status, 200, r.text);
  assert.equal(r.json.exists, true);
  assert.match(r.json.root.fingerprint, /^([0-9A-F]{2}:){31}[0-9A-F]{2}$/);
  assert.equal((await admin.post("/api/ca", { name: "Zweite", passphrase: PASS })).status, 400, "zweite CA");
  const enc = readFileSync(join(app.dataDir, "ca/root.key.enc"), "utf8");
  assert.ok(!enc.includes("PRIVATE KEY"), "Root-Schlüssel im Klartext");
  const pub = await fetch(app.base + "/ca.crt");
  assert.equal(pub.status, 200, "Root-Zertifikat ohne Anmeldung");
  assert.equal(pems(await pub.text()).length, 1);
  assert.equal((await fetch(app.base + "/ca.der")).status, 200);
  const v = await viewer.get("/api/ca");
  assert.equal(v.json.exists, true);
  assert.equal(v.json.issued, undefined, "Liste für Nicht-Admins sichtbar");
  assert.equal(v.json.constraints, undefined);
});

test("API-CA-02 Ausstellen per Formular (PEM, PKCS#12) und CSR; Namensbeschränkung und Rechte greifen", async () => {
  assert.ok(DENIED.includes((await viewer.post("/api/ca/issue", { common_name: "x", sans: ["10.0.0.1"] })).status));
  const out = await admin.post("/api/ca/issue", { common_name: "nvx-foh", sans: ["192.168.10.21", "nvx-foh.local"], usage: "server", days: 397, format: "pem" });
  assert.equal(out.status, 200, out.text);
  assert.equal(out.headers.get("cache-control"), "no-store");
  const crt = out.json.files.find((f) => f.name.endsWith(".crt"));
  const key = out.json.files.find((f) => f.name.endsWith(".key"));
  assert.equal(pems(crt.text).length, 2, "Zertifikat + Zwischen-CA");
  assert.match(key.text, /BEGIN PRIVATE KEY/);
  const p12 = await admin.post("/api/ca/issue", { common_name: "pfx", sans: ["10.1.1.1"], format: "p12", p12_password: "pfx-pass-1" });
  assert.equal(p12.status, 200, p12.text);
  assert.equal(p12.json.files.length, 1);
  assert.ok(p12.json.files[0].b64.length > 500);
  assert.equal((await admin.post("/api/ca/issue", { common_name: "pfx", sans: ["10.1.1.1"], format: "p12", p12_password: "kurz" })).status, 400);
  for (const bad of [["8.8.8.8"], ["www.example.com"]]) {
    const r = await admin.post("/api/ca/issue", { common_name: "bad", sans: bad });
    assert.equal(r.status, 400, `außerhalb der Beschränkung ausgestellt: ${bad}`);
    assert.match(r.json.error, /Namensbeschränkung/);
  }
  assert.equal((await admin.post("/api/ca/issue", { common_name: "lang", sans: ["10.0.0.1"], days: 900 })).status, 400, "Laufzeit > 825 Tage");
  const st = (await admin.get("/api/ca")).json;
  assert.equal(st.issued.length, 2);
  assert.ok(st.issued.every((i) => !("pem" in i)));
  // Download und Entfernen
  const serial = st.issued.find((i) => i.common_name === "pfx").serial;
  const dl = await admin.get(`/api/ca/issued/${serial}`);
  assert.equal(dl.status, 200);
  assert.equal(pems(dl.text).length, 2);
  assert.ok(DENIED.includes((await viewer.get(`/api/ca/issued/${serial}`)).status));
  assert.equal((await admin.get("/api/ca/issued/../../x")).status, 404);
  assert.equal((await admin.del(`/api/ca/issued/${serial}`)).status, 200);
  assert.equal((await admin.del(`/api/ca/issued/${serial}`)).status, 404);
  // Prüfen mit OpenSSL (Kette + Namensbeschränkung) und CSR eines „Geräts“
  if (!hasCmd("openssl")) return;
  const dir = mkdtempSync(join(tmpdir(), "avpilot-ca-"));
  try {
    const root = await (await fetch(app.base + "/ca.crt")).text();
    const [leaf, inter] = pems(crt.text);
    writeFileSync(join(dir, "root.pem"), root);
    writeFileSync(join(dir, "int.pem"), inter);
    writeFileSync(join(dir, "leaf.pem"), leaf);
    const ok = execFileSync("openssl", ["verify", "-CAfile", join(dir, "root.pem"), "-untrusted", join(dir, "int.pem"), "-purpose", "sslserver", join(dir, "leaf.pem")], { encoding: "utf8" });
    assert.match(ok, /OK/);
    execFileSync("openssl", ["req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", join(dir, "dev.key"), "-out", join(dir, "dev.csr"), "-subj", "/CN=lightware-1", "-addext", "subjectAltName=IP:192.168.20.5,DNS:lightware-1.local"], { stdio: "ignore" });
    const signed = await admin.post("/api/ca/sign", { csr: readFileSync(join(dir, "dev.csr"), "utf8"), usage: "server", days: 200 });
    assert.equal(signed.status, 200, signed.text);
    assert.deepEqual(signed.json.sans.sort(), ["192.168.20.5", "lightware-1.local"]);
    assert.equal(signed.json.files.length, 1, "beim CSR keinen Schlüssel ausliefern");
    writeFileSync(join(dir, "dev.pem"), pems(signed.json.files[0].text)[0]);
    assert.match(execFileSync("openssl", ["verify", "-CAfile", join(dir, "root.pem"), "-untrusted", join(dir, "int.pem"), join(dir, "dev.pem")], { encoding: "utf8" }), /OK/);
    // CSR mit Namen außerhalb der Beschränkung
    execFileSync("openssl", ["req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", join(dir, "bad.key"), "-out", join(dir, "bad.csr"), "-subj", "/CN=www.google.com", "-addext", "subjectAltName=DNS:www.google.com"], { stdio: "ignore" });
    const bad = await admin.post("/api/ca/sign", { csr: readFileSync(join(dir, "bad.csr"), "utf8") });
    assert.equal(bad.status, 400);
    // PKCS#12 mit OpenSSL lesbar
    writeFileSync(join(dir, "x.pfx"), Buffer.from(p12.json.files[0].b64, "base64"));
    const info = execFileSync("openssl", ["pkcs12", "-in", join(dir, "x.pfx"), "-passin", "pass:pfx-pass-1", "-nokeys"], { encoding: "utf8" });
    assert.equal(pems(info).length, 3, "PKCS#12: Zertifikat, Zwischen-CA, Root");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("API-CA-03 Selbstüberwachung meldet bald ablaufende Zertifikate (Prüfung certs)", async () => {
  await admin.post("/api/ca/issue", { common_name: "kurzlaeufer", sans: ["10.2.2.2"], days: 5 });
  const h = await admin.get("/api/health");
  const c = h.json.checks.find((x) => x.name === "certs");
  assert.ok(c, "Prüfung certs fehlt");
  assert.equal(c.level, "warn");
  assert.match(c.detail, /kurzlaeufer/);
});

test("API-CA-04 Zwischen-CA erneuern und CA löschen nur mit Passphrase", async () => {
  const before = (await admin.get("/api/ca")).json.intermediate.fingerprint;
  assert.equal((await admin.post("/api/ca/intermediate", { passphrase: "falsch-falsch-falsch" })).status, 400);
  const r = await admin.post("/api/ca/intermediate", { passphrase: PASS });
  assert.equal(r.status, 200, r.text);
  assert.notEqual(r.json.intermediate.fingerprint, before);
  assert.ok(DENIED.includes((await viewer.del("/api/ca", { passphrase: PASS })).status));
  assert.equal((await admin.del("/api/ca", { passphrase: "falsch-falsch-falsch" })).status, 400);
  const d = await admin.del("/api/ca", { passphrase: PASS });
  assert.equal(d.status, 200);
  assert.equal(d.json.exists, false);
  assert.equal((await fetch(app.base + "/ca.crt")).status, 404);
});

// --- HTTPS mit dem Zertifikat der eigenen CA ---------------------------------

function https(port, { method = "GET", path = "/healthz", body, token, ca } = {}) {
  return new Promise((res, rej) => {
    const headers = {};
    if (token) headers.authorization = "Bearer " + token;
    if (body) headers["content-type"] = "application/json";
    const opts = { host: "127.0.0.1", port, path, method, headers, timeout: 15000, agent: false };
    if (ca) Object.assign(opts, { ca, rejectUnauthorized: true, servername: undefined });
    else opts.rejectUnauthorized = false;
    const r = request(opts, (resp) => {
      const cert = resp.socket.getPeerCertificate();
      let text = "";
      resp.on("data", (d) => (text += d));
      resp.on("end", () => {
        let json;
        try { json = JSON.parse(text); } catch { json = undefined; }
        res({ status: resp.statusCode, text, json, cert });
      });
    });
    r.on("error", rej);
    r.on("timeout", () => r.destroy(new Error("timeout")));
    if (body) r.write(JSON.stringify(body));
    r.end();
  });
}

test("API-CA-05 Weboberfläche: Zertifikat der eigenen CA wird ohne Neustart geladen und ist gegen die Root gültig", async () => {
  const tls = await startApp({ env: { TLS_MODE: "https" } });
  try {
    await waitFor(() => https(tls.port).catch(() => null), { what: "HTTPS-Start" });
    const login = async (u, p) => (await https(tls.port, { method: "POST", path: "/api/auth/login", body: { username: u, password: p } })).json;
    let tok = (await login("admin", "password")).token;
    await https(tls.port, { method: "POST", path: "/api/auth/password", token: tok, body: { current_password: "password", new_password: ADMIN_PASSWORD } });
    tok = (await login("admin", ADMIN_PASSWORD)).token;
    const st = (await https(tls.port, { path: "/api/ca", token: tok })).json;
    const c = await https(tls.port, { method: "POST", path: "/api/ca", token: tok, body: { name: "TLS", passphrase: PASS, constraints: st.defaults, app_cert: true } });
    assert.equal(c.status, 200, c.text);
    const root = (await https(tls.port, { path: "/ca.crt" })).text;
    // ohne Neustart: strenge Prüfung gegen die eigene Root gelingt
    const r = await waitFor(() => https(tls.port, { ca: root }).catch(() => null), { what: "CA-Zertifikat aktiv", timeout: 10000 });
    assert.equal(r.status, 200);
    assert.match(r.cert.issuer.CN, /TLS Zwischen-CA/);
    const app = (await https(tls.port, { path: "/api/ca", token: tok })).json.issued.find((i) => i.source === "app");
    assert.ok(app.sans.includes("127.0.0.1"));
    // ausschalten → wieder selbstsigniert
    await https(tls.port, { method: "PUT", path: "/api/ca/settings", token: tok, body: { app_cert: false } });
    await assert.rejects(https(tls.port, { ca: root }), "noch das CA-Zertifikat aktiv");
  } finally {
    await tls.stop();
  }
});
