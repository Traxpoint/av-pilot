// PROTO-MAIL / PROTO-HOOK / PROTO-SYSLOG / PROTO-SIEM: Ausgehende Meldungen an lokale Empfänger
// (SMTP, Webhook, Syslog, SIEM-Export). Braucht keine Container.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, login, waitFor } from "../lib/harness.mjs";
import { smtpSink, httpSink, udpSink } from "../lib/sinks.mjs";

let app, admin, smtp, hook, syslog, siem;
before(async () => {
  smtp = await smtpSink();
  hook = await httpSink();
  syslog = await udpSink();
  siem = await udpSink();
  app = await startApp({ env: { SIEM_MODE: "syslog_udp", SIEM_TARGET: siem.target } });
  admin = await setupAdmin(app);
});
after(async () => {
  if (app) await app.stop();
  for (const s of [smtp, hook, syslog, siem]) if (s) await s.close();
});

test("PROTO-MAIL-01 Test-Mail über SMTP (ohne TLS) kommt beim Empfänger an", async () => {
  const put = await admin.put("/api/mail/smtp", { host: "127.0.0.1", port: smtp.port, security: "none", tls_insecure: false, from: "av-pilot@example.org", username: "", password: "" });
  assert.equal(put.status, 200, put.text);
  const r = await admin.post("/api/mail/test", { to: "pruefer@example.org" });
  assert.equal(r.status, 200, r.text);
  const m = await waitFor(() => smtp.mails.find((x) => /pruefer@example.org/.test(x.to.join())), { what: "Test-Mail" });
  assert.match(m.from, /av-pilot@example.org/);
  assert.match(m.data, /^Subject:.*AV Pilot/im);
});

test("PROTO-MAIL-02 Nicht erreichbarer SMTP-Server: verständliche Fehlermeldung statt Hänger", async () => {
  await admin.put("/api/mail/smtp", { host: "127.0.0.1", port: 1, security: "none", tls_insecure: false, from: "av-pilot@example.org", username: "", password: "" });
  const t0 = Date.now();
  const r = await admin.post("/api/mail/test", { to: "pruefer@example.org" });
  assert.ok(r.status >= 400 || r.json.ok === false, r.text);
  assert.ok(Date.now() - t0 < 30000, "Test-Mail hängt");
});

test("PROTO-HOOK-01 Webhook-Test: JSON-POST kommt an, URL wird nicht ausgeliefert", async () => {
  const cur = (await admin.get("/api/notify")).json;
  const p = await admin.put("/api/notify", { ...cur, webhook_enabled: true, webhook_format: "json", webhook_url: hook.url });
  assert.equal(p.status, 200, p.text);
  assert.ok(!(await admin.get("/api/notify")).text.includes(hook.url), "Webhook-URL (Geheimnis) wird ausgeliefert");
  const r = await admin.post("/api/notify/test", { channel: "webhook" });
  assert.equal(r.status, 200, r.text);
  const req = await waitFor(() => hook.requests[0], { what: "Webhook-Aufruf" });
  assert.equal(req.method, "POST");
  assert.match(req.headers["content-type"], /json/);
  assert.match(req.body, /Testmeldung/);
});

test("PROTO-SYSLOG-01 Syslog-Test (UDP) kommt an", async () => {
  const cur = (await admin.get("/api/notify")).json;
  const p = await admin.put("/api/notify", { ...cur, syslog_enabled: true, syslog_proto: "udp", syslog_target: syslog.target });
  assert.equal(p.status, 200, p.text);
  const r = await admin.post("/api/notify/test", { channel: "syslog" });
  assert.equal(r.status, 200, r.text);
  const m = await waitFor(() => syslog.messages[0], { what: "Syslog-Paket" });
  assert.match(m, /^<\d+>/, "kein Syslog-PRI");
  assert.match(m, /Testmeldung/);
});

test("PROTO-SYSLOG-02 Ungültige Ziele werden abgelehnt", async () => {
  const cur = (await admin.get("/api/notify")).json;
  for (const bad of [{ syslog_enabled: true, syslog_target: "" }, { syslog_target: "a b:514" }, { webhook_url: "ftp://x" }, { webhook_url: "http://a b" }]) {
    const r = await admin.put("/api/notify", { ...cur, ...bad });
    assert.equal(r.status, 400, `${JSON.stringify(bad)} → ${r.status}`);
  }
});

test("PROTO-SIEM-01 SIEM-Export (SIEM_MODE=syslog_udp): Fehl-Login als Warnung, ohne Passwort", async () => {
  await login(app.base, "admin", "siem-falsch-123");
  const m = await waitFor(() => siem.messages.find((x) => /login/.test(x) && /fail/.test(x)), { what: "SIEM-Meldung login.fail" });
  assert.ok(!m.includes("siem-falsch-123"), "Passwort im SIEM-Export");
  const pri = Number(m.match(/^<(\d+)>/)[1]);
  assert.equal(pri % 8, 4, `Severity nicht warning (PRI ${pri})`);
});
