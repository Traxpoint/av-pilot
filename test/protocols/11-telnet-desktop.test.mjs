// PROTO-TEL / PROTO-VNC / PROTO-RDP: Telnet-Terminal und Remote-Desktop (VNC, RDP) über WebSocket.
import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, openWs, wsTicket, waitFor, sleep } from "../lib/harness.mjs";
import { T, needTargets } from "../lib/targets.mjs";

const opt = await needTargets();
let app, admin;
const conn = (o) => ({ id: "", notes: "", post_login: [], forwards: [], allowed_groups: [], auth_method: "password", ...o });
const ws = async (kind, id, o) => openWs(`${app.base.replace("http", "ws")}/ws/${kind}?connection_id=${id}&ticket=${await wsTicket(admin)}`, o);

/** Prüft einen Desktop-Kachel-Frame: [u16 x][u16 y][u16 w][u16 h][u8 fmt] + Bilddaten (JPEG) */
function checkTile(b, width, height) {
  assert.ok(b.length > 9, "Frame zu kurz");
  const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const [x, y, w, h] = [0, 2, 4, 6].map((o) => dv.getUint16(o));
  assert.ok(w > 0 && h > 0 && x + w <= width && y + h <= height, `Kachel außerhalb: ${x},${y} ${w}x${h} (${width}x${height})`);
  const img = b.subarray(9);
  assert.ok(img[0] === 0xff && img[1] === 0xd8, "Kachel ist kein JPEG");
}

describe("Telnet und Remote-Desktop", opt, () => {
  before(async () => {
    app = await startApp();
    admin = await setupAdmin(app);
  });
  after(async () => app && (await app.stop()));

  test("PROTO-TEL-01 Telnet: automatischer Login und Befehl", async () => {
    const id = (await admin.post("/api/connections", conn({ name: "Telnet", protocol: "telnet", host: T.telnet.host, port: T.telnet.port, username: T.telnet.user, password: T.telnet.pass }))).json.id;
    const w = await ws("telnet", id, { binaryAsText: true });
    try {
      await w.waitText(/pilot@cli:~\$/, 20000);
      w.type("hostname\r");
      await w.waitText(/av-embedded-01/);
    } finally {
      w.close();
    }
  });

  test("PROTO-TEL-02 Telnet: falsches Passwort wird erkannt", async () => {
    const id = (await admin.post("/api/connections", conn({ name: "Telnet falsch", protocol: "telnet", host: T.telnet.host, port: T.telnet.port, username: T.telnet.user, password: "falsch" }))).json.id;
    const w = await ws("telnet", id, { binaryAsText: true });
    try {
      await w.waitText(/Login incorrect/, 20000);
    } finally {
      w.close();
    }
  });

  test("PROTO-VNC-01 VNC: Auflösung und Bildkacheln (JPEG) kommen an", async () => {
    const id = (await admin.post("/api/connections", conn({ name: "VNC", protocol: "vnc", host: T.vnc.host, port: T.vnc.port, username: "", password: T.vnc.pass }))).json.id;
    const w = await ws("desktop", id);
    try {
      const size = await waitFor(() => w.jsons.find((j) => j.type === "resize"), { timeout: 20000, what: "resize von VNC" });
      assert.equal(size.width, 1024);
      assert.equal(size.height, 768);
      await w.waitBinary(1);
      checkTile(w.binaries[0], size.width, size.height);
      // Eingaben werden angenommen, Sitzung bleibt offen
      w.send(JSON.stringify({ type: "mouse_move", x: 100, y: 100 }));
      w.send(JSON.stringify({ type: "text", text: "a" }));
      await sleep(500);
      assert.equal(w.closed, null, "Sitzung nach Eingabe geschlossen");
    } finally {
      w.close();
    }
  });

  test("PROTO-VNC-02 VNC: falsches Passwort meldet Fehler", async () => {
    const id = (await admin.post("/api/connections", conn({ name: "VNC falsch", protocol: "vnc", host: T.vnc.host, port: T.vnc.port, username: "", password: "falsch" }))).json.id;
    const w = await ws("desktop", id);
    try {
      const st = await waitFor(() => w.jsons.find((j) => j.type === "status" && j.level === "error") || (w.closed && { closed: true }), { timeout: 20000, what: "Fehlermeldung" });
      assert.ok(st);
      assert.equal(w.binaries.length, 0, "Bild trotz falschem Passwort");
    } finally {
      w.close();
    }
  });

  test("PROTO-RDP-01 RDP (xrdp): Verbindung und Bildkacheln", async () => {
    const id = (await admin.post("/api/connections", conn({ name: "RDP", protocol: "rdp", host: T.rdp.host, port: T.rdp.port, username: T.rdp.user, password: T.rdp.pass, desktop_width: 1024, desktop_height: 768 }))).json.id;
    const w = await ws("desktop", id);
    try {
      await w.waitBinary(1, 30000).catch((e) => {
        throw new Error(`${e.message}; Status: ${JSON.stringify(w.jsons.slice(-3))}`);
      });
      const size = w.jsons.find((j) => j.type === "resize") || { width: 1024, height: 768 };
      checkTile(w.binaries[0], size.width, size.height);
    } finally {
      w.close();
    }
  });
});
