// API-DEVAPI: Multi-Exec über Hersteller-APIs (v1.57). Simulierte Geräte auf 127.0.0.1:
// Lightware LW3 (Signatur, Fehler), SVSI (CR, nur eine Verbindung), Crestron-REST
// (TRACKID-Anmeldung, Cookies, Logout) und HTTP mit Basic-Auth.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import http from "node:http";
import { startApp, setupAdmin, createUser } from "../lib/harness.mjs";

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
