// PROTO-FW / PROTO-PEER: Firmware-Ablage mit TFTP-Server und Active-Active mit zweitem Knoten.
// Braucht keine Container.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { startApp, setupAdmin, freePort, freeUdpPort, waitFor } from "../lib/harness.mjs";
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
