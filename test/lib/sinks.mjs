// Kleine Gegenstellen für Protokoll-Tests: SMTP-Empfänger, HTTP-Webhook-Empfänger,
// UDP-Syslog-Empfänger, SOCKS5- und TFTP-Client. Alles ohne Fremdpakete (nur Node 22).
import { createServer as tcpServer, connect } from "node:net";
import { createServer as httpServer } from "node:http";
import { createSocket } from "node:dgram";

/** Minimaler SMTP-Server (ohne TLS/AUTH-Prüfung). Sammelt Mails in .mails. */
export async function smtpSink(host = "127.0.0.1") {
  const mails = [];
  const srv = tcpServer((s) => {
    let buf = "";
    let inData = false;
    let cur = { from: "", to: [], data: "" };
    s.write("220 avtest-smtp ESMTP\r\n");
    s.on("data", (d) => {
      buf += d.toString("utf8");
      let i;
      while ((i = buf.indexOf("\r\n")) >= 0) {
        const line = buf.slice(0, i);
        buf = buf.slice(i + 2);
        if (inData) {
          if (line === ".") {
            inData = false;
            mails.push(cur);
            cur = { from: "", to: [], data: "" };
            s.write("250 OK queued\r\n");
          } else cur.data += (line.startsWith("..") ? line.slice(1) : line) + "\n";
          continue;
        }
        const cmd = line.slice(0, 4).toUpperCase();
        if (cmd === "EHLO") s.write("250-avtest\r\n250-8BITMIME\r\n250-AUTH PLAIN LOGIN\r\n250 SMTPUTF8\r\n");
        else if (cmd === "HELO") s.write("250 avtest\r\n");
        else if (cmd === "AUTH") s.write("235 2.7.0 Authentication successful\r\n");
        else if (cmd === "MAIL") (cur.from = line), s.write("250 OK\r\n");
        else if (cmd === "RCPT") cur.to.push(line), s.write("250 OK\r\n");
        else if (cmd === "DATA") (inData = true), s.write("354 End data with <CR><LF>.<CR><LF>\r\n");
        else if (cmd === "QUIT") s.end("221 Bye\r\n");
        else if (cmd === "RSET" || cmd === "NOOP") s.write("250 OK\r\n");
        else s.write("250 OK\r\n");
      }
    });
    s.on("error", () => {});
  });
  await new Promise((r) => srv.listen(0, host, r));
  return { host, port: srv.address().port, mails, close: () => new Promise((r) => srv.close(r)) };
}

/** HTTP-Empfänger (Webhook). Sammelt {method, url, headers, body} in .requests. */
export async function httpSink(host = "127.0.0.1") {
  const requests = [];
  const srv = httpServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      requests.push({ method: req.method, url: req.url, headers: req.headers, body });
      res.writeHead(200, { "content-type": "application/json" });
      res.end('{"ok":true}');
    });
  });
  await new Promise((r) => srv.listen(0, host, r));
  return { url: `http://${host}:${srv.address().port}/hook`, requests, close: () => new Promise((r) => srv.close(r)) };
}

/** UDP-Empfänger (Syslog/SIEM). Sammelt Text-Pakete in .messages. */
export async function udpSink(host = "127.0.0.1") {
  const messages = [];
  const s = createSocket("udp4");
  s.on("message", (m) => messages.push(m.toString("utf8")));
  await new Promise((r) => s.bind(0, host, r));
  return { host, port: s.address().port, target: `${host}:${s.address().port}`, messages, close: () => new Promise((r) => s.close(r)) };
}

/** HTTP-GET über einen SOCKS5-Proxy (ohne Anmeldung, Hostname-Auflösung beim Proxy). */
export function socks5HttpGet(proxyPort, host, port, path = "/") {
  return new Promise((resolve, reject) => {
    const s = connect(proxyPort, "127.0.0.1");
    let stage = 0;
    let buf = Buffer.alloc(0);
    const t = setTimeout(() => (s.destroy(), reject(new Error("SOCKS5-Zeitüberschreitung"))), 15000);
    s.on("connect", () => s.write(Buffer.from([5, 1, 0])));
    s.on("data", (d) => {
      buf = Buffer.concat([buf, d]);
      if (stage === 0 && buf.length >= 2) {
        if (buf[1] !== 0) return reject(new Error("SOCKS5: Methode abgelehnt"));
        buf = buf.subarray(2);
        stage = 1;
        const h = Buffer.from(host);
        s.write(Buffer.concat([Buffer.from([5, 1, 0, 3, h.length]), h, Buffer.from([port >> 8, port & 255])]));
      } else if (stage === 1 && buf.length >= 10) {
        if (buf[1] !== 0) return reject(new Error("SOCKS5: CONNECT abgelehnt, Code " + buf[1]));
        buf = buf.subarray(10);
        stage = 2;
        s.write(`GET ${path} HTTP/1.0\r\nHost: ${host}\r\n\r\n`);
      }
    });
    s.on("end", () => {
      clearTimeout(t);
      resolve(buf.toString("utf8"));
    });
    s.on("error", (e) => (clearTimeout(t), reject(e)));
  });
}

/** Datei per TFTP (RFC 1350, octet) lesen. Liefert Buffer. */
export function tftpGet(port, file, host = "127.0.0.1") {
  return new Promise((resolve, reject) => {
    const s = createSocket("udp4");
    const chunks = [];
    const t = setTimeout(() => (s.close(), reject(new Error("TFTP-Zeitüberschreitung"))), 15000);
    s.on("message", (m, rinfo) => {
      const op = m.readUInt16BE(0);
      if (op === 5) {
        clearTimeout(t);
        s.close();
        return reject(new Error("TFTP-Fehler: " + m.subarray(4).toString().replace(/\0.*/, "")));
      }
      if (op === 3) {
        const block = m.readUInt16BE(2);
        chunks.push(m.subarray(4));
        const ack = Buffer.from([0, 4, block >> 8, block & 255]);
        s.send(ack, rinfo.port, rinfo.address);
        if (m.length - 4 < 512) {
          clearTimeout(t);
          setTimeout(() => s.close(), 50);
          resolve(Buffer.concat(chunks));
        }
      }
    });
    const req = Buffer.concat([Buffer.from([0, 1]), Buffer.from(file), Buffer.from([0]), Buffer.from("octet"), Buffer.from([0])]);
    s.send(req, port, host);
  });
}

/** Prüft, ob ein TCP-Port erreichbar ist. */
export function tcpOpen(host, port, timeout = 1500) {
  return new Promise((res) => {
    const s = connect({ host, port });
    const t = setTimeout(() => (s.destroy(), res(false)), timeout);
    s.on("connect", () => (clearTimeout(t), s.destroy(), res(true)));
    s.on("error", () => (clearTimeout(t), res(false)));
  });
}
