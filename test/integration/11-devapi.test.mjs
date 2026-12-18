// API-DEVAPI: Multi-Exec über Hersteller-APIs (v1.57). Simulierte Geräte auf 127.0.0.1:
// Lightware LW3 (Signatur, Fehler), SVSI (CR, nur eine Verbindung), Crestron-REST
// (TRACKID-Anmeldung, Cookies, Logout) und HTTP mit Basic-Auth.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import http from "node:http";
import https from "node:https";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, hasCmd } from "../lib/harness.mjs";

let app, admin, bob, lw3, svsi, cres, web, svsiBusy = false;
const cresLog = [];
const listen = (srv) => new Promise((r) => srv.listen(0, "127.0.0.1", () => r(srv.address().port)));

function lw3Server() {
  return net.createServer((c) => {
    let buf = "";
    c.on("data", (d) => {
      buf += d.toString();
      let i;
      while ((i = buf.indexOf("\r\n")) >= 0) {
        const line = buf.slice(0, i);
        buf = buf.slice(i + 2);
        const [sig, cmd] = line.split("#");
        let body;
        if (cmd === "GET /.ProductName") body = "pr /.ProductName=UBEX-PRO20-HDMI-F110";
        else if (cmd.startsWith("CALL /MEDIA/VIDEO/XP:switch")) body = "mO /MEDIA/VIDEO/XP:switch";
        else body = `pE ${cmd.split(" ")[1] || ""} %E001:Not exists`;
        c.write(`{${sig}\r\n${body}\r\n}\r\n`);
      }
    });
  });
}

function svsiServer() {
  return net.createServer((c) => {
    if (svsiBusy) return c.destroy();
    c.on("data", (d) => {
      for (const cmd of d.toString().split("\r").filter(Boolean)) {
        if (cmd === "getStatus") c.write("SVSI_RXGEN2:N2322-000456\rNAME:Beamer\rSTREAM:12\r");
        else if (/^set:\d+$/.test(cmd)) c.write(`STREAM:${cmd.slice(4)}\r`);
        else c.write(`unknown:${cmd}\r`);
      }
    });
  });
}

function crestronServer() {
  return http.createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      cresLog.push(`${req.method} ${req.url}`);
      const cookie = req.headers.cookie || "";
      if (req.url === "/userlogin.html" && req.method === "GET") {
        res.writeHead(200, { "Set-Cookie": "TRACKID=t123; Path=/" });
        return res.end("<html>login</html>");
      }
      if (req.url === "/userlogin.html" && req.method === "POST") {
        if (!cookie.includes("TRACKID=t123") || !req.headers.origin || !req.headers.referer) { res.writeHead(400); return res.end(); }
        if (body !== "login=apiuser&passwd=Geheim%26123") { res.writeHead(403); return res.end(); }
        res.writeHead(200, { "Set-Cookie": ["userstr=apiuser; Path=/", "userid=abc; Path=/", "AuthByPasswd=x; Path=/"], "CREST-XSRF-TOKEN": "xs1" });
        return res.end();
      }
      if (!cookie.includes("userstr=apiuser")) { res.writeHead(403); return res.end(); }
      if (req.url === "/logout") { res.writeHead(200); return res.end(); }
      if (req.url === "/Device/DeviceInfo" && req.method === "GET") {
        res.writeHead(200, { "content-type": "application/json" });
        return res.end(JSON.stringify({ Device: { DeviceInfo: { Model: "DM-NVX-E30", DeviceVersion: "7.1" } } }));
      }
      if (req.url === "/Device" && req.method === "POST") {
        assert.equal(req.headers["crest-xsrf-token"], "xs1");
        res.writeHead(200, { "content-type": "application/json" });
        return res.end(JSON.stringify({ Actions: [{ Results: [{ Path: "Device.Body", StatusId: 0, echo: JSON.parse(body) }] }] }));
      }
      res.writeHead(404);
      res.end();
    });
  });
}

function webServer() {
  return http.createServer((req, res) => {
    if (req.headers.authorization !== "Basic " + Buffer.from("nmos:pw").toString("base64")) {
      res.writeHead(401, { "WWW-Authenticate": "Basic" });
      return res.end();
    }
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ id: "node-1", label: "ConvertIP" }));
  });
}

let ports = {};
before(async () => {
  [lw3, svsi, cres, web] = [lw3Server(), svsiServer(), crestronServer(), webServer()];
  ports = { lw3: await listen(lw3), svsi: await listen(svsi), cres: await listen(cres), web: await listen(web) };
  app = await startApp();
  admin = await setupAdmin(app);
  bob = await createUser(admin, "dbob", "Bob-Passwort-2026");
});
after(async () => {
  for (const s of [lw3, svsi, cres, web]) s && s.close();
  if (app) await app.stop();
});

async function device(name, api, extra = {}) {
  const d = (await admin.post("/api/devices", { name, host: "127.0.0.1", ...extra })).json;
  const r = await admin.put(`/api/devapi/${d.id}`, { api });
  assert.equal(r.status, 200, r.text);
  return r.json;
}

test("API-DEVAPI-01 Ziele: automatische Art aus der Plattform, eigene Einstellungen, nur Admins", async () => {
  const d = (await admin.post("/api/devices", { name: "UBEX auto", host: "127.0.0.1", standards_manual: ["lightware"] })).json;
  let t = (await admin.get("/api/devapi/targets")).json.devices.find((x) => x.id === d.id);
  assert.equal(t.auto_kind, "lw3");
  assert.deepEqual(t.profile, { kind: "lw3", port: 6107, tls: false, auto: true });
  // ungültige Eingaben
  assert.equal((await admin.put(`/api/devapi/${d.id}`, { api: { kind: "telnet" } })).status, 400);
  assert.equal((await admin.put(`/api/devapi/${d.id}`, { api: { kind: "tcp" } })).status, 400, "TCP ohne Port");
  // aus = keine API
  await admin.put(`/api/devapi/${d.id}`, { api: { kind: "off" } });
  t = (await admin.get("/api/devapi/targets")).json.devices.find((x) => x.id === d.id);
  assert.equal(t.profile, null);
  // Nicht-Admins
  assert.ok([401, 403].includes((await bob.get("/api/devapi/targets")).status));
  assert.ok([401, 403].includes((await bob.post("/api/devapi/exec", { device_ids: [d.id], messages: ["x"] })).status));
});

test("API-DEVAPI-02 Senden und Empfangen: LW3 mit Signatur und Fehlern, SVSI mit CR", async () => {
  const a = await device("UBEX", { kind: "lw3", port: ports.lw3 });
  const b = await device("SVSI RX", { kind: "svsi", port: ports.svsi });
  const r = await admin.post("/api/devapi/exec", { device_ids: [a.id, b.id], messages: ["GET /.ProductName", "CALL /MEDIA/VIDEO/XP:switch(I1:O1)", "GET /.Gibtsnicht"] });
  assert.equal(r.status, 200, r.text);
  const lw = r.json.results.find((x) => x.id === a.id);
  assert.equal(lw.kind, "lw3");
  assert.deepEqual(lw.exchanges.map((e) => [e.received, e.ok]), [
    ["pr /.ProductName=UBEX-PRO20-HDMI-F110", true],
    ["mO /MEDIA/VIDEO/XP:switch", true],
    ["pE /.Gibtsnicht %E001:Not exists", false],
  ]);
  assert.equal(lw.ok, false, "ein Fehler → Gerät nicht ok");
  const sv = (await admin.post("/api/devapi/exec", { device_ids: [b.id], messages: ["getStatus", "set:{port}"] })).json.results[0];
  assert.ok(sv.ok, JSON.stringify(sv));
  assert.match(sv.exchanges[0].received, /SVSI_RXGEN2:N2322-000456\nNAME:Beamer/);
  assert.equal(sv.exchanges[1].sent, `set:${ports.svsi}`, "Platzhalter {port} ersetzt");
  // nur eine Verbindung erlaubt → verständlicher Fehlercode
  svsiBusy = true;
  const busy = (await admin.post(`/api/devapi/${b.id}/test`)).json;
  svsiBusy = false;
  assert.equal(busy.ok, false);
  assert.equal(busy.error.code, "busy");
  // Grenzen
  assert.equal((await admin.post("/api/devapi/exec", { device_ids: [a.id], messages: ["  "] })).status, 400);
  assert.equal((await admin.post("/api/devapi/exec", { device_ids: [a.id], messages: Array(51).fill("GET /.ProductName") })).status, 400);
});

test("API-DEVAPI-03 Crestron REST: Anmeldung mit TRACKID/Cookies, GET und POST, Abmeldung, Fehlercodes", async () => {
  const d = await device("NVX", { kind: "crestron", port: ports.cres, tls: false });
  // ohne Zugangsdaten
  let r = (await admin.post(`/api/devapi/${d.id}/test`)).json;
  assert.equal(r.error.code, "no_credentials");
  // falsches Passwort
  await admin.put(`/api/devapi/${d.id}`, { api: d.api, username: "apiuser", password: "falsch" });
  r = (await admin.post(`/api/devapi/${d.id}/test`)).json;
  assert.equal(r.error.code, "auth_failed");
  // richtig (Sonderzeichen werden kodiert)
  const u = (await admin.put(`/api/devapi/${d.id}`, { api: d.api, password: "Geheim&123" })).json;
  assert.equal(u.has_password, true);
  assert.equal(u.username, "apiuser");
  cresLog.length = 0;
  r = (await admin.post("/api/devapi/exec", { device_ids: [d.id], messages: ["GET /Device/DeviceInfo", 'POST /Device {"Device":{"Osd":{"Text":"Hallo"}}}'] })).json.results[0];
  assert.ok(r.ok, JSON.stringify(r));
  assert.match(r.exchanges[0].received, /^HTTP 200 OK\n\{\n  "Device"/);
  assert.match(r.exchanges[1].received, /"Text": "Hallo"/);
  assert.deepEqual(cresLog, ["GET /userlogin.html", "POST /userlogin.html", "GET /Device/DeviceInfo", "POST /Device", "GET /logout"]);
  // Passwort steht nicht im Inventar
  const inv = (await admin.get(`/api/devices/${d.id}`)).text;
  assert.ok(!inv.includes("Geheim&123"));
});

test("API-DEVAPI-04 Automatische Einrichtung (nur App-seitig) und HTTP mit Basic-Auth", async () => {
  const d = (await admin.post("/api/devices", { name: "ConvertIP", host: "127.0.0.1", standards_manual: ["nmos"] })).json;
  // Port vorgeben → wird gefunden, gespeichert und geprüft; Zugangsdaten werden übernommen
  let r = await admin.post(`/api/devapi/${d.id}/setup`, { api: { kind: "", port: ports.web, tls: false }, username: "nmos", password: "pw" });
  assert.equal(r.status, 200, r.text);
  assert.ok(r.json.ok, JSON.stringify(r.json));
  assert.deepEqual(r.json.steps, [`port:${ports.web}:open`, "saved", "test:ok"]);
  assert.equal(r.json.device.api.kind, "", "bleibt automatisch (Art erkannt)");
  assert.equal(r.json.device.api.port, ports.web);
  assert.ok(r.json.device.api.configured > 0);
  assert.match(r.json.exchanges[0].received, /"label": "ConvertIP"/);
  // ohne Passwort → 401 → no_credentials bzw. auth_failed
  await admin.put(`/api/devapi/${d.id}`, { api: r.json.device.api, password: "" });
  r = (await admin.post(`/api/devapi/${d.id}/test`)).json;
  assert.equal(r.error.code, "no_credentials");
  // Gerät ohne bekannte API: Art muss gewählt werden
  const x = (await admin.post("/api/devices", { name: "Unbekannt", host: "127.0.0.1" })).json;
  assert.equal((await admin.post(`/api/devapi/${x.id}/setup`, {})).status, 400);
  // geschlossener Port → klare Meldung, nichts gespeichert
  r = (await admin.post(`/api/devapi/${x.id}/setup`, { api: { kind: "tcp", port: 1 } })).json;
  assert.equal(r.ok, false);
  assert.equal(r.error.code, "connect");
  // Einrichtung am Gerät nur für Crestron und nur mit passender SSH-Verbindung
  assert.equal((await admin.post(`/api/devapi/${d.id}/device-setup`, { connection_id: "x", username: "a", password: "123456" })).status, 400);
  // Audit-Einträge
  const audit = (await admin.get("/api/audit")).text;
  assert.match(audit, /devapi\.setup/);
  assert.match(audit, /devapi\.exec/);
});

/** Selbstsigniertes Zertifikat wie auf einem AV-Gerät (jedes Mal ein neues Schlüsselpaar). */
function selfSigned(cn) {
  const dir = mkdtempSync(join(tmpdir(), "avpilot-cert-"));
  try {
    execFileSync("openssl", ["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-keyout", join(dir, "k.pem"), "-out", join(dir, "c.pem"), "-days", "2", "-subj", `/CN=${cn}`], { stdio: "ignore" });
    return { key: readFileSync(join(dir, "k.pem")), cert: readFileSync(join(dir, "c.pem")) };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
const basic = "Basic " + Buffer.from("nmos:pw").toString("base64");
/** HTTPS-Gerät mit Basic-Auth; merkt sich, ob Zugangsdaten angekommen sind. */
function tlsDevice(pair, seen, port = 0) {
  const srv = https.createServer(pair, (req, res) => {
    seen.push(req.headers.authorization || "(ohne)");
    if (req.headers.authorization !== basic) return res.writeHead(401).end();
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ id: "node-tls", label: "TLS-Gerät" }));
  });
  return new Promise((r) => srv.listen(port, "127.0.0.1", () => r(srv)));
}

test("API-DEVAPI-05 HTTPS: Zertifikat wird beim ersten Kontakt gemerkt, ein anderes abgelehnt, bevor Zugangsdaten fließen", { skip: !hasCmd("openssl") && "openssl fehlt" }, async () => {
  const seenA = [], seenB = [];
  let srv = await tlsDevice(selfSigned("geraet-a"), seenA);
  const port = srv.address().port;
  try {
    const d = await device("TLS-Gerät", { kind: "http", port, tls: true });
    await admin.put(`/api/devapi/${d.id}`, { api: d.api, username: "nmos", password: "pw" });
    // erster Kontakt: selbstsigniertes Zertifikat wird angenommen und gemerkt
    let r = (await admin.post(`/api/devapi/${d.id}/test`)).json;
    assert.ok(r.ok, JSON.stringify(r));
    assert.deepEqual(seenA, [basic]);
    let tgt = (await admin.get("/api/devapi/targets")).json.devices.find((x) => x.id === d.id);
    assert.match(tgt.cert_fingerprint, /^SHA256:[A-Za-z0-9+/]{43}$/);
    const first = tgt.cert_fingerprint;
    // zweiter Kontakt mit demselben Zertifikat: ok
    assert.ok((await admin.post(`/api/devapi/${d.id}/test`)).json.ok);
    // jemand anderes antwortet auf derselben Adresse (anderes Zertifikat)
    await new Promise((res) => srv.close(res));
    srv.closeAllConnections?.();
    srv = await tlsDevice(selfSigned("angreifer"), seenB, port);
    r = (await admin.post(`/api/devapi/${d.id}/test`)).json;
    assert.equal(r.ok, false);
    assert.equal(r.error.code, "cert_changed", JSON.stringify(r));
    assert.match(r.error.message, /keine Zugangsdaten gesendet/);
    assert.deepEqual(seenB, [], "Zugangsdaten gingen an die Gegenstelle mit fremdem Zertifikat");
    // auch über Multi-Exec
    const mx = (await admin.post("/api/devapi/exec", { device_ids: [d.id], messages: ["GET /x"] })).json.results[0];
    assert.equal(mx.error.code, "cert_changed");
    assert.deepEqual(seenB, []);
    // Verwerfen nur für Admins; danach wird das neue Zertifikat gemerkt
    assert.ok([401, 403].includes((await bob.del(`/api/devapi/${d.id}/cert`)).status));
    const del = await admin.del(`/api/devapi/${d.id}/cert`);
    assert.equal(del.status, 200, del.text);
    assert.equal(del.json.removed, true);
    assert.equal(del.json.device.cert_fingerprint, null);
    r = (await admin.post(`/api/devapi/${d.id}/test`)).json;
    assert.ok(r.ok, JSON.stringify(r));
    assert.deepEqual(seenB, [basic]);
    tgt = (await admin.get("/api/devapi/targets")).json.devices.find((x) => x.id === d.id);
    assert.notEqual(tgt.cert_fingerprint, first);
    assert.match((await admin.get("/api/audit")).text, /devapi\.cert\.forget/);
  } finally {
    srv.close();
    srv.closeAllConnections?.();
  }
});

test("API-DEVAPI-06 Automatische Einrichtung: unverschlüsseltes HTTP mit Zugangsdaten nur nach Bestätigung", async (t) => {
  // Kandidaten der Art „HTTP“: 443 (TLS), 80, 8080. Auf 127.0.0.2 lauscht nur 8080.
  const open = (port) => new Promise((r) => {
    const c = net.connect(port, "127.0.0.2");
    c.on("connect", () => (c.destroy(), r(true)));
    c.on("error", () => r(false));
  });
  if ((await open(443)) || (await open(80))) return t.skip("Port 80/443 auf 127.0.0.2 belegt");
  const seen = [];
  const srv = http.createServer((req, res) => {
    seen.push(req.headers.authorization || "(ohne)");
    if (req.headers.authorization !== basic) return res.writeHead(401).end();
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ label: "nur-http" }));
  });
  const bound = await new Promise((r) => srv.once("error", () => r(false)).listen(8080, "127.0.0.2", () => r(true)));
  if (!bound) return t.skip("Port 8080 auf 127.0.0.2 nicht frei");
  try {
    const d = (await admin.post("/api/devices", { name: "Nur-HTTP", host: "127.0.0.2" })).json;
    // mit Zugangsdaten: kein stiller Rückfall, nichts gespeichert, nichts gesendet
    let r = (await admin.post(`/api/devapi/${d.id}/setup`, { api: { kind: "http" }, username: "nmos", password: "pw" })).json;
    assert.equal(r.ok, false);
    assert.equal(r.error.code, "insecure_http", JSON.stringify(r));
    assert.equal(r.port, 8080);
    assert.deepEqual(r.steps, ["port:443:closed", "port:80:closed", "port:8080:open", "insecure"]);
    assert.deepEqual(seen, []);
    const tgt = (await admin.get("/api/devapi/targets")).json.devices.find((x) => x.id === d.id);
    assert.ok(!tgt || !tgt.has_password, "Zugangsdaten trotz Abbruch gespeichert");
    // nach Bestätigung
    r = (await admin.post(`/api/devapi/${d.id}/setup`, { api: { kind: "http" }, username: "nmos", password: "pw", allow_http: true })).json;
    assert.ok(r.ok, JSON.stringify(r));
    assert.equal(r.profile.port, 8080);
    assert.equal(r.profile.tls, false);
    assert.deepEqual(seen, [basic]);
    // ohne Zugangsdaten ist keine Bestätigung nötig (es geht nichts Geheimes über das Netz)
    const d2 = (await admin.post("/api/devices", { name: "Nur-HTTP-offen", host: "127.0.0.2" })).json;
    r = (await admin.post(`/api/devapi/${d2.id}/setup`, { api: { kind: "http" } })).json;
    assert.notEqual(r.error?.code, "insecure_http");
    assert.ok(r.steps.includes("saved"));
  } finally {
    srv.close();
  }
});

test("API-DEVAPI-07 Robustheit: Crestron-Abmeldung auch bei Abbruch, große Antworten begrenzt", async () => {
  // Crestron: ungültige Nachricht bricht ab – die Sitzung am Gerät wird trotzdem beendet
  const targets = (await admin.get("/api/devapi/targets")).json.devices;
  const nvx = targets.find((x) => x.name === "NVX");
  cresLog.length = 0;
  const bad = (await admin.post("/api/devapi/exec", { device_ids: [nvx.id], messages: ["GET /Device/DeviceInfo", "GET http://fremd/"] })).json.results[0];
  assert.equal(bad.ok, false);
  assert.equal(bad.error.code, "bad_message");
  assert.equal(cresLog.at(-1), "GET /logout", cresLog.join(", "));
  // Antwort mit 8 MB: die App liest höchstens 64 KiB und bleibt schnell
  let sent = 0;
  const big = http.createServer((req, res) => {
    res.writeHead(200, { "content-type": "text/plain" });
    const chunk = "x".repeat(64 * 1024);
    const pump = () => {
      while (sent < 8 * 1024 * 1024) {
        sent += chunk.length;
        if (!res.write(chunk)) return res.once("drain", pump);
      }
      res.end();
    };
    res.on("close", () => (sent = Math.max(sent, 0)));
    pump();
  });
  const bigPort = await listen(big);
  try {
    const d = await device("Geschwätzig", { kind: "http", port: bigPort, tls: false });
    const r = (await admin.post("/api/devapi/exec", { device_ids: [d.id], messages: ["GET /viel"] })).json.results[0];
    assert.ok(r.ok, JSON.stringify(r).slice(0, 300));
    assert.ok(r.exchanges[0].received.length <= 64 * 1024 + 64, `Antwort nicht begrenzt: ${r.exchanges[0].received.length}`);
    assert.ok(sent < 8 * 1024 * 1024, "die ganze Antwort wurde abgeholt");
  } finally {
    big.close();
    big.closeAllConnections?.();
  }
});
