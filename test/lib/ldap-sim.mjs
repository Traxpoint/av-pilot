// Kleiner LDAP-Server für Tests (Klartext, 127.0.0.1): Simple Bind, Suche nach memberOf,
// Unbind. Er merkt sich alles, was bei ihm ankommt (Bind-DN, Passwort, Reihenfolge der
// Anfragen), damit Tests prüfen können, WAS die App an welchen Server sendet.
import net from "node:net";

const len = (n) => (n < 128 ? Buffer.from([n]) : n < 256 ? Buffer.from([0x81, n]) : Buffer.from([0x82, n >> 8, n & 255]));
const tlv = (tag, ...parts) => {
  const body = Buffer.concat(parts.map((p) => (typeof p === "string" ? Buffer.from(p) : p)));
  return Buffer.concat([Buffer.from([tag]), len(body.length), body]);
};
/** Ein TLV ab `off` lesen: { tag, start, end } oder null, wenn noch nicht vollständig. */
function readTlv(buf, off) {
  if (off + 2 > buf.length) return null;
  let l = buf[off + 1], p = off + 2;
  if (l & 0x80) {
    const n = l & 0x7f;
    if (p + n > buf.length) return null;
    l = 0;
    for (let i = 0; i < n; i++) l = (l << 8) | buf[p + i];
    p += n;
  }
  if (p + l > buf.length) return null;
  return { tag: buf[off], start: p, end: p + l };
}
const result = (tag, rc) => tlv(tag, tlv(0x0a, Buffer.from([rc])), tlv(0x04), tlv(0x04));
const message = (id, op) => tlv(0x30, tlv(0x02, Buffer.from([id])), op);

/**
 * @param users  { "<bind-dn>": { password, memberOf: [dn, …] } }
 * @param opts.silent  true = Verbindung annehmen, aber nie antworten
 */
export async function ldapSim(users = {}, opts = {}) {
  const seen = []; // { op: "bind"|"search"|"starttls"|"unbind", dn?, password? }
  const srv = net.createServer((c) => {
    let buf = Buffer.alloc(0), who = null;
    c.on("error", () => {});
    c.on("data", (d) => {
      buf = Buffer.concat([buf, d]);
      for (;;) {
        const msg = readTlv(buf, 0);
        if (!msg) return;
        const idT = readTlv(buf, msg.start);
        const id = buf[idT.start];
        const op = readTlv(buf, idT.end);
        const rest = buf.subarray(msg.end);
        if (op.tag === 0x60) {
          // BindRequest: version, name, [0] simple
          const ver = readTlv(buf, op.start);
          const name = readTlv(buf, ver.end);
          const pw = readTlv(buf, name.end);
          const dn = buf.subarray(name.start, name.end).toString();
          const password = buf.subarray(pw.start, pw.end).toString();
          seen.push({ op: "bind", dn, password });
          if (!opts.silent) {
            const u = users[dn];
            const ok = u && u.password === password && password !== "";
            if (ok) who = dn;
            c.write(message(id, result(0x61, ok ? 0 : 49)));
          }
        } else if (op.tag === 0x63) {
          seen.push({ op: "search" });
          const u = users[opts.searchAs || who] || { memberOf: [] };
          const attrs = tlv(0x30, tlv(0x30, tlv(0x04, "memberOf"), tlv(0x31, ...u.memberOf.map((g) => tlv(0x04, g)))));
          c.write(message(id, tlv(0x64, tlv(0x04, opts.searchAs || who || ""), attrs)));
          c.write(message(id, result(0x65, 0)));
        } else if (op.tag === 0x77) {
          // ExtendedRequest (StartTLS): dieser Server kann kein TLS → protocolError
          seen.push({ op: "starttls" });
          c.write(message(id, result(0x78, 2)));
        } else if (op.tag === 0x42) {
          seen.push({ op: "unbind" });
          c.end();
        }
        buf = rest;
      }
    });
  });
  await new Promise((r) => srv.listen(0, "127.0.0.1", r));
  return { port: srv.address().port, seen, close: () => new Promise((r) => srv.close(r)) };
}
