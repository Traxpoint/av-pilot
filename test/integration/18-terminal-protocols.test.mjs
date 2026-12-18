// API-TERM: Telnet und VNC gegen Gegenstellen, die sich wie echte Geräte verhalten
// (ohne Container, auf 127.0.0.1): Telnet mit Optionsaushandlung (IAC) und langem
// Begrüßungstext, VNC ohne Passwort mit RFB 3.8 und RFB 3.3.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import { startApp, setupAdmin, openWs, wsTicket, waitFor } from "../lib/harness.mjs";

let app, admin;
const servers = [];
const listen = (srv) => new Promise((r) => (servers.push(srv), srv.listen(0, "127.0.0.1", () => r(srv.address().port))));
const conn = (o) => ({ id: "", notes: "", post_login: [], forwards: [], allowed_groups: [], auth_method: "password", host: "127.0.0.1", username: "", ...o });
const ws = async (kind, id, o) => openWs(`${app.base.replace("http", "ws")}/ws/${kind}?connection_id=${id}&ticket=${await wsTicket(admin)}`, o);

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
});
after(async () => {
  for (const s of servers) s.close();
  if (app) await app.stop();
});

const IAC = 255, DONT = 254, DO = 253, WONT = 252, WILL = 251, SB = 250, SE = 240;

/** Telnet-Dienst wie auf einem Gerät: handelt Optionen aus (in mehreren Paketen, eine
 *  Sequenz über die Paketgrenze), zeigt einen langen Begrüßungstext und fragt dann an. */
function telnetDevice(log) {
  return net.createServer((c) => {
    let stage = "user", line = "";
    c.on("error", () => {});
    // IAC DO TERMINAL-TYPE(24), IAC WILL ECHO(1), IAC WILL SGA(3), IAC DO NAWS(31) – letztes Byte im nächsten Paket
    c.write(Buffer.from([IAC, DO, 24, IAC, WILL, 1, IAC, WILL, 3, IAC, DO]));
    setTimeout(() => {
      c.write(Buffer.from([31, IAC, SB, 24, 1, IAC, SE]));
      c.write("\r\n" + "*".repeat(70) + "\r\n  AV-Matrix MX-8000 – Zugriff nur für berechtigtes Personal. Alle Zugriffe werden protokolliert.\r\n" + "*".repeat(70) + "\r\n\r\nmx8000 login: ");
    }, 80);
    c.on("data", (d) => {
      for (let i = 0; i < d.length; i++) {
        const b = d[i];
        if (b === IAC) {
          log.iac.push([d[i + 1], d[i + 2]]);
          i += 2;
          continue;
        }
        if (b === 13 || b === 10) {
          if (!line) continue;
          const l = line;
          line = "";
          if (stage === "user") {
            log.user = l;
            stage = "pass";
            c.write("\r\nPassword: ");
          } else if (stage === "pass") {
            log.pass = l;
            stage = "shell";
            c.write("\r\nLast login: Thu Dec 17 2026\r\nMX8000> ");
          } else {
            log.cmds.push(l);
            c.write(l === "show version" ? "\r\nFirmware 4.2.1\r\nMX8000> " : "\r\nMX8000> ");
          }
        } else if (b !== 0) line += String.fromCharCode(b);
      }
    });
  });
}

test("API-TERM-01 Telnet: Optionsaushandlung wird beantwortet, Anmeldung nach langem Begrüßungstext, Post-Login-Befehl", async () => {
  const log = { iac: [], cmds: [] };
  const port = await listen(telnetDevice(log));
  const id = (await admin.post("/api/connections", conn({ name: "Telnet IAC", protocol: "telnet", port, username: "operator", password: "Tel-Geheim-1", post_login: ["show version"] }))).json.id;
  const w = await ws("telnet", id, { binaryAsText: true });
  try {
    await w.waitText(/Firmware 4\.2\.1/, 20000);
    assert.equal(log.user, "operator");
    assert.equal(log.pass, "Tel-Geheim-1");
    assert.deepEqual(log.cmds, ["show version"]);
    // Antworten gingen an das Gerät (mit Optionsbyte), nicht an den Browser
    const has = (cmd, opt) => log.iac.some(([c, o]) => c === cmd && o === opt);
    assert.ok(has(WONT, 24), "IAC WONT TERMINAL-TYPE fehlt: " + JSON.stringify(log.iac));
    assert.ok(has(DO, 1), "IAC DO ECHO fehlt");
    assert.ok(has(DO, 3), "IAC DO SGA fehlt");
    assert.ok(has(WONT, 31), "IAC WONT NAWS fehlt (Sequenz über Paketgrenze)");
    // im Terminal kommt nur Text an: keine Options- oder Ersatzzeichen vor dem Begrüßungstext
    const shown = w.text().split("UNVERSCHLÜSSELTE")[1] || "";
    const beforeBanner = shown.slice(shown.indexOf("\n"), shown.indexOf("*****"));
    assert.match(beforeBanner, /^[\r\n ]*$/, "Zeichenmüll vor dem Begrüßungstext: " + JSON.stringify(beforeBanner));
    assert.doesNotMatch(w.text(), /\ufffd/, "Ersatzzeichen (ungültige Bytes) im Terminal");
  } finally {
    w.close();
  }
});

/** VNC-Server ohne Passwort: `version` 8 = RFB 3.8 (Typenliste + SecurityResult), 3 = RFB 3.3. */
function vncDevice(version, width, height) {
  return net.createServer((c) => {
    c.on("error", () => {});
    let buf = Buffer.alloc(0), stage = "version";
    c.write(version === 3 ? "RFB 003.003\n" : "RFB 003.008\n");
    const serverInit = () => {
      const name = Buffer.from("AV-Panel");
      const si = Buffer.alloc(24);
      si.writeUInt16BE(width, 0);
      si.writeUInt16BE(height, 2);
      si[4] = 32; si[5] = 24; si[7] = 1;
      si.writeUInt32BE(name.length, 20);
      c.write(Buffer.concat([si, name]));
    };
    c.on("data", (d) => {
      buf = Buffer.concat([buf, d]);
      for (;;) {
        if (stage === "version") {
          if (buf.length < 12) return;
          c.clientVersion = buf.subarray(0, 12).toString();
          buf = buf.subarray(12);
          if (version === 3) {
            c.write(Buffer.from([0, 0, 0, 1])); // Server legt „None“ fest, kein SecurityResult
            stage = "init";
          } else {
            c.write(Buffer.from([1, 1])); // ein Typ: None
            stage = "choice";
          }
        } else if (stage === "choice") {
          if (buf.length < 1) return;
          buf = buf.subarray(1);
          c.write(Buffer.from([0, 0, 0, 0])); // SecurityResult OK (RFB 3.8 auch bei None)
          stage = "init";
        } else if (stage === "init") {
          if (buf.length < 1) return;
          buf = buf.subarray(1);
          serverInit();
          stage = "run";
        } else {
          // Client-Nachrichten: SetPixelFormat(0)=20, SetEncodings(2)=4+4n, UpdateRequest(3)=10, Key(4)=8, Pointer(5)=6
          if (buf.length < 1) return;
          const t = buf[0];
          let len = { 0: 20, 3: 10, 4: 8, 5: 6 }[t];
          if (t === 2) {
            if (buf.length < 4) return;
            len = 4 + 4 * buf.readUInt16BE(2);
          }
          if (!len) return c.destroy();
          if (buf.length < len) return;
          const incremental = t === 3 && buf[1] === 1;
          buf = buf.subarray(len);
          if (t === 3 && !incremental) {
            const hdr = Buffer.alloc(16);
            hdr.writeUInt16BE(1, 2);
            hdr.writeUInt16BE(width, 8);
            hdr.writeUInt16BE(height, 10);
            c.write(Buffer.concat([hdr, Buffer.alloc(width * height * 4, 0x60)]));
          }
        }
      }
    });
  });
}

for (const [id, version, label] of [["API-TERM-02", 8, "RFB 3.8"], ["API-TERM-03", 3, "RFB 3.3"]]) {
  test(`${id} VNC ohne Passwort (${label}): Verbindung, Auflösung und Bildkachel`, async () => {
    const port = await listen(vncDevice(version, 320, 200));
    const id = (await admin.post("/api/connections", conn({ name: "VNC " + label, protocol: "vnc", port, password: "" }))).json.id;
    const w = await ws("desktop", id);
    try {
      const size = await waitFor(() => w.jsons.find((j) => j.type === "resize" || (j.type === "status" && j.level === "error")), { timeout: 20000, what: "resize von VNC" });
      assert.equal(size.type, "resize", "VNC-Fehler: " + JSON.stringify(size));
      assert.deepEqual([size.width, size.height], [320, 200]);
      await w.waitBinary(1);
      const b = w.binaries[0];
      assert.ok(b[9] === 0xff && b[10] === 0xd8, "Kachel ist kein JPEG");
    } finally {
      w.close();
    }
  });
}

test("API-TERM-04 SSH: Gegenstelle nimmt an und schweigt – Verbindungstest endet mit Fehler statt zu hängen", async () => {
  const srv = net.createServer(() => {}); // nimmt an, sendet nie ein SSH-Banner
  await new Promise((r) => srv.listen(0, "127.0.0.1", r));
  servers.push(srv);
  const c = await admin.post("/api/connections", { id: "", name: "Stumm", protocol: "ssh", host: "127.0.0.1", port: srv.address().port, username: "x", auth_method: "password", password: "x", notes: "", post_login: [], forwards: [], allowed_groups: [] });
  assert.equal(c.status, 200, c.text);
  const t0 = Date.now();
  const r = await admin.post(`/api/connections/${c.json.id}/test`, {});
  const ms = Date.now() - t0;
  assert.equal(r.json.ok, false);
  assert.match(r.json.message, /Handshake/);
  assert.ok(ms < 25000, `Verbindungstest brauchte ${ms} ms`);
});
