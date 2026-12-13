// PROTO-FW / PROTO-PEER: Firmware-Ablage mit TFTP-/SFTP-Server und Active-Active mit zweitem Knoten.
// Braucht keine Container.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { rmSync } from "node:fs";
import net from "node:net";
import { startApp, setupAdmin, freePort, freeUdpPort, waitFor, login, client, ADMIN_PASSWORD } from "../lib/harness.mjs";
import { tftpGet } from "../lib/sinks.mjs";

test("PROTO-FW-01 Firmware hochladen, als aktuell markieren, per TFTP abrufen (auch über „current“)", async () => {
  const tftpPort = await freeUdpPort();
  const app = await startApp({ env: { TFTP_SERVER: "on", TFTP_SERVER_PORT: String(tftpPort), TFTP_LISTEN_ADDR: "127.0.0.1", TFTP_ALLOW: "127.0.0.0/8" } });
  try {
    const admin = await setupAdmin(app);
    const data = new Uint8Array(70000).map((_, i) => (i * 7) % 251); // > 128 Blöcke à 512 Byte
    const up = await admin.call("PUT", "/api/firmware?device_type=stagebox&version=2.1.0&filename=fw.bin", data, { headers: { "content-type": "application/octet-stream" } });
    assert.equal(up.status, 200, up.text);
    const list = await admin.get("/api/firmware");
    const fw = (Array.isArray(list.json) ? list.json : list.json.firmware || list.json.files).find((f) => f.filename === "fw.bin");
    assert.ok(fw, list.text);
    if (fw.sha256) assert.equal(fw.sha256, createHash("sha256").update(data).digest("hex"));
    const viaTftp = await tftpGet(tftpPort, "stagebox/2.1.0/fw.bin");
    assert.equal(viaTftp.length, data.length);
    assert.deepEqual(new Uint8Array(viaTftp), data, "TFTP-Daten weichen ab");
    assert.equal((await admin.post(`/api/firmware/${fw.id}/current`, {})).status, 200);
    const cur = await tftpGet(tftpPort, "stagebox/current/fw.bin");
    assert.equal(cur.length, data.length, "'current' liefert nicht die markierte Version");
    await assert.rejects(tftpGet(tftpPort, "../../auth.json"), /TFTP-Fehler/);
    const srv = await admin.get("/api/firmware/servers");
    assert.equal(srv.status, 200, srv.text);
  } finally {
    await app.stop();
  }
});

test("PROTO-FW-02 TFTP: Client außerhalb von TFTP_ALLOW wird abgewiesen", async () => {
  const tftpPort = await freeUdpPort();
  const app = await startApp({ env: { TFTP_SERVER: "on", TFTP_SERVER_PORT: String(tftpPort), TFTP_LISTEN_ADDR: "127.0.0.1", TFTP_ALLOW: "10.0.0.0/8" } });
  try {
    const admin = await setupAdmin(app);
    await admin.call("PUT", "/api/firmware?device_type=x&version=1&filename=a.bin", new Uint8Array(10), { headers: { "content-type": "application/octet-stream" } });
    await assert.rejects(tftpGet(tftpPort, "x/1/a.bin"), /TFTP-Fehler|Zeitüberschreitung/);
  } finally {
    await app.stop();
  }
});

test("PROTO-FW-03 Dienste beim Hochladen starten (ohne TFTP_SERVER/SFTP_SERVER), je Schnittstelle schalten, nach Neustart wieder da, leere Ablage stoppt", async () => {
  const tftpPort = await freeUdpPort();
  const sftpPort = await freePort();
  // FW_SERVICE_ALLOW_LO: Loopback gilt als Schnittstelle (Test ohne zweite Netzwerkkarte)
  const env = { TFTP_SERVER_PORT: String(tftpPort), TFTP_ALLOW: "127.0.0.0/8", SFTP_SERVER_PORT: String(sftpPort), FW_SERVICE_ALLOW_LO: "on" };
  const app = await startApp({ env });
  let app2;
  try {
    const admin = await setupAdmin(app);
    let srv = (await admin.get("/api/firmware/servers")).json;
    assert.equal(srv.tftp.running, false, "TFTP läuft ohne Auswahl");
    assert.equal(srv.sftp.running, false, "SFTP läuft ohne Auswahl");
    assert.equal(srv.tftp.max, 6);
    assert.ok(srv.interfaces.some((i) => i.name === "lo"), JSON.stringify(srv.interfaces));
    const data = new Uint8Array(3000).map((_, i) => i % 251);
    const up = await admin.call("PUT", "/api/firmware?device_type=enc&version=1.0&filename=fw.bin&serve_tftp=true&serve_sftp=true", data, { headers: { "content-type": "application/octet-stream" } });
    assert.equal(up.status, 200, up.text);
    assert.deepEqual(up.json.services_started.sort(), ["SFTP", "TFTP"], up.text);
    const got = await tftpGet(tftpPort, "enc/1.0/fw.bin");
    assert.equal(got.length, data.length);
    srv = (await admin.get("/api/firmware/servers")).json;
    assert.equal(srv.tftp.running, true);
    assert.equal(srv.sftp.running, true);
    assert.equal(srv.sftp.forced, false);
    const lo = srv.interfaces.find((i) => i.name === "lo");
    assert.equal(lo.tftp.running, true, JSON.stringify(lo));
    assert.ok(lo.tftp.listen.includes(`127.0.0.1:${tftpPort}`), JSON.stringify(lo));
    // SFTP-Port nimmt Verbindungen an (SSH-Banner)
    const banner = await new Promise((resolve, reject) => {
      const s = net.connect(sftpPort, "127.0.0.1");
      s.once("data", (d) => { resolve(d.toString()); s.destroy(); });
      s.once("error", reject);
      setTimeout(() => { s.destroy(); reject(new Error("kein SSH-Banner")); }, 5000);
    });
    assert.match(banner, /^SSH-2\.0-/);
    // Schalter je Schnittstelle: TFTP auf lo stoppen → Abruf scheitert, wieder starten → klappt
    const off = await admin.post("/api/firmware/services", { service: "tftp", iface: "lo", enabled: false });
    assert.equal(off.status, 200, off.text);
    assert.equal(off.json.iface.on, false);
    assert.equal(off.json.iface.running, false);
    await assert.rejects(tftpGet(tftpPort, "enc/1.0/fw.bin"), /TFTP-Fehler|Zeitüberschreitung/);
    const on = await admin.post("/api/firmware/services", { service: "tftp", iface: "lo", enabled: true });
    assert.equal(on.status, 200, on.text);
    assert.equal(on.json.iface.running, true);
    assert.equal((await tftpGet(tftpPort, "enc/1.0/fw.bin")).length, data.length);
    // Unbekannter Dienst, ungültige oder fehlende Schnittstelle werden abgewiesen
    assert.equal((await admin.post("/api/firmware/services", { service: "ftp", enabled: true })).status, 400);
    assert.equal((await admin.post("/api/firmware/services", { service: "tftp", iface: "../x", enabled: true })).status, 400);
    const unknown = await admin.post("/api/firmware/services", { service: "tftp", iface: "nonic9", enabled: true });
    assert.equal(unknown.status, 400, unknown.text);
    assert.match(unknown.json.error, /nicht gefunden/);
    // Neustart: gewählte Instanzen starten wieder
    await app.stop({ keepData: true });
    app2 = await startApp({ dataDir: app.dataDir, env });
    const admin2 = client(app2.base, (await login(app2.base, "admin", ADMIN_PASSWORD)).json.token);
    srv = (await admin2.get("/api/firmware/servers")).json;
    assert.equal(srv.tftp.running, true, "TFTP nach Neustart nicht gestartet");
    assert.equal(srv.sftp.running, true, "SFTP nach Neustart nicht gestartet");
    assert.ok(srv.tftp.ifaces.includes("lo"), JSON.stringify(srv.tftp));
    assert.equal((await tftpGet(tftpPort, "enc/1.0/fw.bin")).length, data.length);
    // Letzte Firmware löschen → alle Instanzen stoppen
    const fw = (await admin2.get("/api/firmware")).json[0];
    const del = await admin2.call("DELETE", `/api/firmware/${fw.id}`);
    assert.equal(del.status, 200, del.text);
    assert.ok(del.json.services_stopped.includes("TFTP@lo"), del.text);
    assert.ok(del.json.services_stopped.includes("SFTP@lo"), del.text);
    srv = (await admin2.get("/api/firmware/servers")).json;
    assert.equal(srv.tftp.running, false);
    assert.equal(srv.sftp.running, false);
  } finally {
    if (app2) await app2.stop();
    else await app.stop();
    rmSync(app.dataDir, { recursive: true, force: true });
  }
});

test("PROTO-FW-04 TFTP_SERVER=on: Dienst läuft fest und lässt sich in der Oberfläche nicht ausschalten", async () => {
  const tftpPort = await freeUdpPort();
  const app = await startApp({ env: { TFTP_SERVER: "on", TFTP_SERVER_PORT: String(tftpPort), TFTP_LISTEN_ADDR: "127.0.0.1" } });
  try {
    const admin = await setupAdmin(app);
    const srv = (await admin.get("/api/firmware/servers")).json;
    assert.equal(srv.tftp.running, true);
    assert.equal(srv.tftp.forced, true);
    const off = await admin.post("/api/firmware/services", { service: "tftp", enabled: false });
    assert.equal(off.status, 400, off.text);
    assert.match(off.json.error, /TFTP_SERVER=on/);
  } finally {
    await app.stop();
  }
});

test("PROTO-PEER-01 Active-Active: zwei Knoten sehen sich (Heartbeat) und gleichen Geräte ab", async () => {
  const prev = process.env.NODE_TLS_REJECT_UNAUTHORIZED;
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0"; // selbstsignierte Zertifikate der Testknoten
  const [pa, pb] = [await freePort(), await freePort()];
  const key = "avtest-peer-key-0123456789-abcdefghijkl";
  const env = (other) => ({ TLS_MODE: "https", PEER_URL: `https://127.0.0.1:${other}`, PEER_KEY: key, HEARTBEAT_INTERVAL: "5" });
  const a = await startApp({ port: pa, env: env(pb) });
  const b = await startApp({ port: pb, env: env(pa) });
  try {
    const admA = await setupAdmin(a);
    const admB = await setupAdmin(b);
    const peerOk = async (adm) => {
      const h = await adm.get("/api/health");
      const c = h.json.checks.find((x) => x.name === "peer");
      return c && c.level === "ok" && /aktiv/.test(c.detail) && c;
    };
    await waitFor(() => peerOk(admA), { timeout: 90000, interval: 2000, what: "Partner auf Knoten A ok" });
    await waitFor(() => peerOk(admB), { timeout: 90000, interval: 2000, what: "Partner auf Knoten B ok" });
    const r = await admA.post("/api/devices", { name: "Sync-Gerät", host: "192.0.2.77" });
    assert.equal(r.status, 200, r.text);
    await waitFor(async () => (await admB.get("/api/devices")).json.devices.some((d) => d.name === "Sync-Gerät"), { timeout: 90000, interval: 2000, what: "Gerät auf Knoten B" });
  } finally {
    await a.stop();
    await b.stop();
    if (prev === undefined) delete process.env.NODE_TLS_REJECT_UNAUTHORIZED;
    else process.env.NODE_TLS_REJECT_UNAUTHORIZED = prev;
  }
});

test("PROTO-PEER-02 Falscher PEER_KEY: Partner wird nicht akzeptiert", async () => {
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
  const [pa, pb] = [await freePort(), await freePort()];
  const a = await startApp({ port: pa, env: { TLS_MODE: "https", PEER_URL: `https://127.0.0.1:${pb}`, PEER_KEY: "schluessel-A-0123456789-0123456789-xx" } });
  const b = await startApp({ port: pb, env: { TLS_MODE: "https", PEER_URL: `https://127.0.0.1:${pa}`, PEER_KEY: "schluessel-B-0123456789-0123456789-yy" } });
  try {
    const admA = await setupAdmin(a);
    // mindestens ein Heartbeat-Takt (30 s) muss verstrichen sein
    const h = await waitFor(async () => {
      const x = (await admA.get("/api/health")).json;
      return x.peer && x.peer.last_error && !/error sending request/.test(x.peer.last_error[1]) && x;
    }, { timeout: 70000, interval: 2000, what: "Heartbeat-Fehler auf Knoten A" });
    const c = h.checks.find((x) => x.name === "peer");
    assert.ok(c, "Prüfung peer fehlt");
    assert.doesNotMatch(c.detail, /aktiv/, `Partner mit falschem Schlüssel akzeptiert: ${JSON.stringify(c)}`);
    assert.match(JSON.stringify(h.peer.last_error), /Signatur|PEER_KEY|401|403/i);
  } finally {
    await a.stop();
    await b.stop();
    delete process.env.NODE_TLS_REJECT_UNAUTHORIZED;
  }
});

test("PROTO-PEER-03 Beide Knoten schon befüllt: Abgleich angehalten, keine Geräte gelöscht", async () => {
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
  const [pa, pb] = [await freePort(), await freePort()];
  const key = "avtest-peer-key-0123456789-abcdefghijkl";
  // Knoten B zuerst allein betreiben und befüllen
  const b0 = await startApp({ port: pb, env: { TLS_MODE: "https" } });
  const admB0 = await setupAdmin(b0);
  assert.equal((await admB0.post("/api/devices", { name: "Gerät-B", host: "192.0.2.82" })).status, 200);
  await b0.stop({ keepData: true });
  const a = await startApp({ port: pa, env: { TLS_MODE: "https", PEER_URL: `https://127.0.0.1:${pb}`, PEER_KEY: key } });
  let b;
  try {
    const admA = await setupAdmin(a);
    assert.equal((await admA.post("/api/devices", { name: "Gerät-A", host: "192.0.2.81" })).status, 200);
    b = await startApp({ port: pb, dataDir: b0.dataDir, env: { TLS_MODE: "https", PEER_URL: `https://127.0.0.1:${pa}`, PEER_KEY: key } });
    const admB = client(b.base, (await login(b.base, "admin", ADMIN_PASSWORD)).json.token);
    const blocked = await waitFor(async () => {
      for (const adm of [admA, admB]) {
        const h = (await adm.get("/api/health")).json;
        if (h.peer && h.peer.sync_blocked) return h;
      }
      return null;
    }, { timeout: 70000, interval: 2000, what: "Abgleich angehalten" });
    assert.match(blocked.peer.sync_blocked, /beide Knoten haben eigene Geräte/);
    assert.ok(blocked.checks.some((c) => c.name === "peer" && c.level !== "ok"), "Prüfung peer warnt nicht");
    const names = async (adm) => (await adm.get("/api/devices")).json.devices.map((d) => d.name);
    assert.deepEqual(await names(admA), ["Gerät-A"]);
    assert.deepEqual(await names(admB), ["Gerät-B"]);
  } finally {
    await a.stop();
    if (b) await b.stop();
    rmSync(b0.dataDir, { recursive: true, force: true });
    delete process.env.NODE_TLS_REJECT_UNAUTHORIZED;
  }
});

test("PROTO-PEER-04 Unsignierte Antwort eines vermeintlichen Partners wird verworfen", async () => {
  // falscher Partner: beantwortet jeden Heartbeat mit 200 und plausiblem Inhalt, aber ohne Signatur
  const fake = createServer((req, res) => {
    req.resume();
    req.on("end", () => {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ node: "phantom", version: "9.9.9", health: "ok", time: Math.floor(Date.now() / 1000), rev: 0, origin: "", leaving: false }));
    });
  });
  await new Promise((r) => fake.listen(0, "127.0.0.1", r));
  const a = await startApp({ env: { PEER_URL: `http://127.0.0.1:${fake.address().port}`, PEER_ALLOW_HTTP: "on", PEER_KEY: "avtest-peer-key-0123456789-abcdefghijkl" } });
  try {
    const admA = await setupAdmin(a);
    const h = await waitFor(async () => {
      const x = (await admA.get("/api/health")).json;
      return x.peer && x.peer.last_error && x;
    }, { timeout: 15000, what: "Heartbeat-Fehler" });
    assert.match(h.peer.last_error[1], /ohne gültige Signatur/);
    assert.equal(h.peer.peer_node, null, "Phantom-Knoten übernommen");
  } finally {
    await a.stop();
    fake.close();
  }
});

test("PROTO-PEER-05 PEER_URL mit http:// nur mit PEER_ALLOW_HTTP=on", async () => {
  const a = await startApp({ env: { PEER_URL: "http://127.0.0.1:9", PEER_KEY: "avtest-peer-key-0123456789-abcdefghijkl" } });
  try {
    const admA = await setupAdmin(a);
    const h = (await admA.get("/api/health")).json;
    assert.ok(!h.peer, `Redundanz trotz http:// aktiv: ${JSON.stringify(h.peer)}`);
    assert.match(a.log, /PEER_ALLOW_HTTP/);
  } finally {
    await a.stop();
  }
});
