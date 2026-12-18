// API-TERM: Telnet und VNC gegen Gegenstellen, die sich wie echte Geräte verhalten
// (ohne Container, auf 127.0.0.1): Telnet mit Optionsaushandlung (IAC) und langem
// Begrüßungstext, VNC ohne Passwort mit RFB 3.8 und RFB 3.3.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import net from "node:net";
import { startApp, setupAdmin, openWs, wsTicket, waitFor, login, client, sleep, ADMIN_PASSWORD } from "../lib/harness.mjs";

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
function vncDevice(version, width, height, opt = {}) {
  return net.createServer((c) => {
    c.on("error", () => {});
    let buf = Buffer.alloc(0), stage = "version";
    c.write(version === 3 ? "RFB 003.003\n" : "RFB 003.008\n");
    const serverInit = () => {
      const name = Buffer.from("AV-Panel" + "x".repeat(opt.nameLen ? opt.nameLen - 8 : 0));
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
          if (t === 3 && incremental && opt.shrinkTo && !c.shrunk) {
            // Ein Update mit zwei Rechtecken: Änderung unten rechts im alten Bild, dann DesktopSize
            c.shrunk = true;
            const [nw, nh] = opt.shrinkTo;
            const hdr = Buffer.alloc(4);
            hdr.writeUInt16BE(2, 2);
            const r1 = Buffer.alloc(12);
            r1.writeUInt16BE(width - 20, 0); r1.writeUInt16BE(height - 20, 2); r1.writeUInt16BE(20, 4); r1.writeUInt16BE(20, 6);
            const r2 = Buffer.alloc(12);
            r2.writeUInt16BE(nw, 4); r2.writeUInt16BE(nh, 6); r2.writeInt32BE(-223, 8);
            c.write(Buffer.concat([hdr, r1, Buffer.alloc(20 * 20 * 4, 0x20), r2]));
            width = nw; height = nh;
          } else if (t === 3 && incremental && opt.bigClipboard && c.shrunk !== "clip") {
            // ServerCutText, größer als jede sinnvolle Zwischenablage, danach ein normales Update
            c.shrunk = "clip";
            const cut = Buffer.alloc(8);
            cut[0] = 3;
            cut.writeUInt32BE(opt.bigClipboard, 4);
            c.write(cut);
            const block = Buffer.alloc(1024 * 1024, 0x41);
            for (let left = opt.bigClipboard; left > 0; left -= block.length) c.write(left >= block.length ? block : block.subarray(0, left));
            const hdr = Buffer.alloc(16);
            hdr.writeUInt16BE(1, 2);
            hdr.writeUInt16BE(8, 8); hdr.writeUInt16BE(8, 10);
            c.write(Buffer.concat([hdr, Buffer.alloc(8 * 8 * 4, 0x90)]));
          } else if (t === 3 && incremental && c.shrunk === "clip") {
            // Nächste Anfrage nach der Zwischenablage: der Client ist noch im Takt, kleines Update schicken
            c.shrunk = "clip2";
            const hdr = Buffer.alloc(16);
            hdr.writeUInt16BE(1, 2);
            hdr.writeUInt16BE(16, 8); hdr.writeUInt16BE(8, 10);
            setTimeout(() => c.write(Buffer.concat([hdr, Buffer.alloc(16 * 8 * 4, 0x30)])), 400);
          } else if (t === 3 && !incremental) {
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

test("API-TERM-05 VNC: langer Servername, Auflösungswechsel auf kleineres Bild und übergroße Zwischenablage", async () => {
  // Name mit 5000 Byte (nur 1024 werden behalten), danach muss alles weiter stimmen;
  // Server verkleinert das Bild von 320×200 auf 160×100 im selben Update wie eine Änderung im alten Bild
  const port = await listen(vncDevice(8, 320, 200, { nameLen: 5000, shrinkTo: [160, 100] }));
  const id = (await admin.post("/api/connections", conn({ name: "VNC klein", protocol: "vnc", port, password: "" }))).json.id;
  const w = await ws("desktop", id);
  try {
    const sizes = () => w.jsons.filter((j) => j.type === "resize").map((j) => [j.width, j.height]);
    const errors = () => w.jsons.filter((j) => j.type === "status" && j.level === "error");
    await waitFor(() => sizes().length >= 2 || errors().length, { timeout: 20000, what: "zweites resize" });
    assert.deepEqual(errors(), [], "VNC-Fehler nach Auflösungswechsel");
    assert.deepEqual(sizes(), [[320, 200], [160, 100]]);
    // Kachel nach dem Wechsel liegt im neuen Bild
    const tile = await waitFor(() => w.binaries.map((b) => [b[0] * 256 + b[1], b[2] * 256 + b[3], b[4] * 256 + b[5], b[6] * 256 + b[7]]).find(([x, y, tw, th]) => x === 0 && y === 0 && tw === 160 && th === 100), { timeout: 20000, what: "Kachel im neuen Bild" });
    assert.ok(tile);
    await sleep(500);
    assert.deepEqual(errors(), []);
    assert.equal(w.closed, null, "Sitzung endete nach dem Auflösungswechsel");
  } finally {
    w.close();
  }
  // ServerCutText mit 70 MB: wird überlesen, das folgende Update kommt an der richtigen Stelle an
  const port2 = await listen(vncDevice(8, 64, 48, { bigClipboard: 70 * 1024 * 1024 }));
  const id2 = (await admin.post("/api/connections", conn({ name: "VNC Zwischenablage", protocol: "vnc", port: port2, password: "" }))).json.id;
  const w2 = await ws("desktop", id2);
  try {
    const small = await waitFor(() => w2.binaries.find((b) => b[4] * 256 + b[5] === 16 && b[6] * 256 + b[7] === 8) || w2.jsons.find((j) => j.type === "status" && j.level === "error"), { timeout: 60000, what: "Update nach großer Zwischenablage" });
    assert.ok(small instanceof Uint8Array, "VNC-Fehler: " + JSON.stringify(small));
    assert.equal(w2.jsons.filter((j) => j.type === "clipboard").length, 0, "70 MB als Zwischenablage an den Browser geschickt");
  } finally {
    w2.close();
  }
});

test("API-TERM-06 Laufende Sitzungen enden, wenn die Anmeldung endet (Abmelden)", async () => {
  // Eigene Anmeldung, darin eine Telnet- und eine VNC-Sitzung
  const second = client(app.base, (await login(app.base, "admin", ADMIN_PASSWORD)).json.token);
  const tport = await listen(telnetDevice({ iac: [], cmds: [] }));
  const vport = await listen(vncDevice(8, 64, 48));
  const tid = (await admin.post("/api/connections", conn({ name: "Telnet Ende", protocol: "telnet", port: tport, username: "operator", password: "x" }))).json.id;
  const vid = (await admin.post("/api/connections", conn({ name: "VNC Ende", protocol: "vnc", port: vport, password: "" }))).json.id;
  const base = app.base.replace("http", "ws");
  const wt = await openWs(`${base}/ws/telnet?connection_id=${tid}&ticket=${await wsTicket(second)}`, { binaryAsText: true });
  const wv = await openWs(`${base}/ws/desktop?connection_id=${vid}&ticket=${await wsTicket(second)}`);
  // Zum Vergleich eine Sitzung der anderen Anmeldung: sie bleibt offen
  const other = await ws("telnet", tid, { binaryAsText: true });
  try {
    await wt.waitText(/MX8000>/, 20000);
    await wv.waitBinary(1);
    await sleep(6000);
    assert.equal(wt.closed, null, "Sitzung endete ohne Abmelden");
    assert.equal((await second.post("/api/auth/logout", {})).status, 200);
    await waitFor(() => wt.closed && wv.closed, { timeout: 15000, what: "Ende beider Sitzungen nach dem Abmelden" });
    assert.match(wt.text(), /Anmeldung ist nicht mehr gültig/);
    assert.ok(wv.jsons.some((j) => j.type === "status" && /nicht mehr gültig/.test(j.text)));
    assert.equal(other.closed, null, "Sitzung einer anderen Anmeldung wurde mit beendet");
  } finally {
    wt.close();
    wv.close();
    other.close();
  }
});

test("API-TERM-07 Langsamer Browser: das Gerät wird gebremst, statt dass die Ausgabe im Speicher wächst", async () => {
  // Telnet-Gerät, das nach der Anmeldung ununterbrochen Text liefert (bis zu 300 MB)
  const TOTAL = 300 * 1024 * 1024;
  let dev;
  const port = await listen(net.createServer((c) => {
    dev = c;
    c.on("error", () => {});
    const block = Buffer.alloc(64 * 1024, "A");
    let sent = 0;
    const pump = () => {
      while (sent < TOTAL) {
        sent += block.length;
        if (!c.write(block)) return c.once("drain", pump);
      }
    };
    pump();
  }));
  const id = (await admin.post("/api/connections", conn({ name: "Telnet Flut", protocol: "telnet", port, username: "", password: "" }))).json.id;
  // WebSocket von Hand öffnen und danach nicht mehr lesen (wie ein Tab, der nicht nachkommt)
  const u = new URL(`${app.base}/ws/telnet?connection_id=${id}&ticket=${await wsTicket(admin)}`);
  const sock = net.connect(Number(u.port), u.hostname);
  await new Promise((res, rej) => sock.once("connect", res).once("error", rej));
  sock.write(`GET ${u.pathname}${u.search} HTTP/1.1\r\nHost: ${u.host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n`);
  const head = await new Promise((res) => sock.once("data", (d) => res(d.toString("latin1"))));
  assert.match(head, /^HTTP\/1\.1 101/, head.slice(0, 80));
  sock.pause();
  try {
    await waitFor(() => dev && dev.bytesWritten > 0, { what: "erste Daten vom Gerät" });
    // Abwarten, bis nichts mehr fließt: zwei Messungen im Abstand von 1 s sind gleich
    let last = -1;
    await waitFor(() => {
      const same = dev.bytesWritten === last;
      last = dev.bytesWritten;
      return same;
    }, { timeout: 30000, interval: 1000, what: "Stillstand des Datenstroms" });
    assert.ok(last < 64 * 1024 * 1024, `App hat ${Math.round(last / 1048576)} MB vom Gerät abgenommen, obwohl der Browser nicht liest`);
    // Die App bleibt dabei bedienbar
    assert.equal((await admin.get("/api/auth/status")).status, 200);
  } finally {
    sock.destroy();
    dev?.destroy();
  }
});

test("API-TERM-08 RDP: Gegenstelle nimmt an und schweigt – Sitzung endet mit Meldung statt zu hängen", async () => {
  const port = await listen(net.createServer((c) => c.on("error", () => {}))); // nimmt an, antwortet nie
  const id = (await admin.post("/api/connections", conn({ name: "RDP stumm", protocol: "rdp", port, username: "x", password: "x" }))).json.id;
  const w = await ws("desktop", id);
  try {
    const t0 = Date.now();
    const err = await waitFor(() => w.jsons.find((j) => j.type === "status" && j.level === "error"), { timeout: 40000, interval: 500, what: "Fehlermeldung der RDP-Sitzung" });
    assert.match(err.text, /Zeitlimit/);
    assert.ok(Date.now() - t0 < 30000);
  } finally {
    w.close();
  }
});

