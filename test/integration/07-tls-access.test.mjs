// API-NET: HTTPS (Standardbetrieb), HTTP→HTTPS-Umleitung, HSTS, WEB_ALLOW, TRUSTED_PROXIES.
import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { request } from "node:https";
import { startApp, waitFor, freePort } from "../lib/harness.mjs";

function httpsGet(port, path = "/healthz") {
  return new Promise((res, rej) => {
    const r = request({ host: "127.0.0.1", port, path, rejectUnauthorized: false, timeout: 5000, agent: false }, (resp) => {
      const cert = resp.socket && resp.socket.getPeerCertificate ? resp.socket.getPeerCertificate() : null;
      let body = "";
      resp.on("data", (d) => (body += d));
      resp.on("end", () => res({ status: resp.statusCode, headers: resp.headers, body, cert }));
    });
    r.on("error", rej);
    r.on("timeout", () => r.destroy(new Error("timeout")));
    r.end();
  });
}

test("API-NET-01 TLS_MODE=https: selbstsigniertes Zertifikat, HSTS, HTTP→HTTPS-Umleitung auf demselben Port", async () => {
  const app = await startApp({ env: { TLS_MODE: "https" } });
  try {
    const r = await waitFor(() => httpsGet(app.port).catch(() => null), { what: "HTTPS-Start" });
    assert.equal(r.status, 200);
    assert.match(r.headers["strict-transport-security"] || "", /max-age=/, "HSTS fehlt");
    assert.ok(existsSync(app.dataDir + "/tls"), "data/tls fehlt");
    const plain = await fetch(`http://127.0.0.1:${app.port}/`, { redirect: "manual" });
    assert.equal(plain.status, 301);
    assert.match(plain.headers.get("location") || "", /^https:\/\//);
  } finally {
    await app.stop();
  }
});

test("API-NET-02 HTTPS_REDIRECT=off: Klartext-HTTP wird nicht umgeleitet", async () => {
  const app = await startApp({ env: { TLS_MODE: "https", HTTPS_REDIRECT: "off" } });
  try {
    await waitFor(() => httpsGet(app.port).catch(() => null), { what: "HTTPS-Start" });
    const r = await fetch(`http://127.0.0.1:${app.port}/`, { redirect: "manual" }).catch((e) => ({ status: "fehler", e }));
    assert.notEqual(r.status, 301, "Umleitung trotz HTTPS_REDIRECT=off");
  } finally {
    await app.stop();
  }
});

test("API-NET-03 TLS_MODE=both: HTTP auf PORT und HTTPS auf TLS_PORT", async () => {
  const tlsPort = await freePort();
  const app = await startApp({ env: { TLS_MODE: "both", TLS_PORT: String(tlsPort) } });
  try {
    await waitFor(async () => (await fetch(app.base + "/healthz")).status === 200, { what: "HTTP" });
    const r = await waitFor(() => httpsGet(tlsPort).catch(() => null), { what: "HTTPS auf TLS_PORT" });
    assert.equal(r.status, 200);
  } finally {
    await app.stop();
  }
});

test("API-NET-04 WEB_ALLOW: fremde Adressen 403, /healthz lokal weiter erreichbar", async () => {
  const app = await startApp({ env: { WEB_ALLOW: "10.99.0.0/16" } });
  try {
    const r = await fetch(app.base + "/");
    assert.equal(r.status, 403);
    assert.equal((await r.json()).error, "ip_not_allowed");
    const api = await fetch(app.base + "/api/auth/login", { method: "POST", headers: { "content-type": "application/json" }, body: '{"username":"admin","password":"password"}' });
    assert.equal(api.status, 403, "Login trotz WEB_ALLOW möglich");
    assert.equal((await fetch(app.base + "/healthz")).status, 200, "Docker-HEALTHCHECK scheitert an WEB_ALLOW");
  } finally {
    await app.stop();
  }
});

test("API-NET-05 X-Forwarded-For wird ohne TRUSTED_PROXIES ignoriert (keine Umgehung von WEB_ALLOW)", async () => {
  const app = await startApp({ env: { WEB_ALLOW: "10.99.0.0/16" } });
  try {
    const r = await fetch(app.base + "/", { headers: { "x-forwarded-for": "10.99.0.5", "x-real-ip": "10.99.0.5" } });
    assert.equal(r.status, 403, "WEB_ALLOW per X-Forwarded-For umgangen");
  } finally {
    await app.stop();
  }
  const app2 = await startApp({ env: { WEB_ALLOW: "10.99.0.0/16", TRUSTED_PROXIES: "127.0.0.1/32" } });
  try {
    const r = await fetch(app2.base + "/", { headers: { "x-forwarded-for": "10.99.0.5" } });
    assert.equal(r.status, 200, "vertrauenswürdiger Proxy wird nicht ausgewertet");
  } finally {
    await app2.stop();
  }
});

test("API-NET-06 Eigenes Zertifikat über TLS_CERT/TLS_KEY", async () => {
  const { execFileSync } = await import("node:child_process");
  const { mkdtempSync } = await import("node:fs");
  const { tmpdir } = await import("node:os");
  const dir = mkdtempSync(tmpdir() + "/avcert-");
  try {
    execFileSync("openssl", ["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes", "-keyout", dir + "/k.pem", "-out", dir + "/c.pem", "-days", "2", "-subj", "/CN=avpilot-test.example"], { stdio: "ignore" });
  } catch {
    return test.skip?.("openssl fehlt");
  }
  const app = await startApp({ env: { TLS_MODE: "https", TLS_CERT: dir + "/c.pem", TLS_KEY: dir + "/k.pem" } });
  try {
    const r = await waitFor(() => httpsGet(app.port).catch(() => null), { what: "HTTPS-Start" });
    assert.equal(r.cert.subject.CN, "avpilot-test.example");
  } finally {
    await app.stop();
  }
});
