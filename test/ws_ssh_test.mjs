// E2E-Hilfstest: interaktive SSH-Sitzung über das WebSocket-Terminal.
// Aufruf: node ws_ssh_test.mjs <connection_id> <token> [app-host]
import WebSocket from "ws";

const [cid, tok, host = "bs-app:8080"] = process.argv.slice(2);
const clean = (s) =>
  s.replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, "").replace(/\x1b\][^\x07]*\x07/g, "");

const ws = new WebSocket(
  `ws://${host}/ws/terminal?connection_id=${cid}&token=${encodeURIComponent(tok)}`
);
let buf = "";
let sent = false;
const timer = setTimeout(() => {
  console.log("TIMEOUT:", JSON.stringify(clean(buf).slice(-300)));
  process.exit(1);
}, 30000);

ws.on("message", (d) => {
  buf += d.toString();
  const c = clean(buf);
  if (!sent && /pilot@[^:]+:.*\$/.test(c)) {
    sent = true;
    // Kurz warten, bis die Shell vollständig initialisiert ist
    setTimeout(() => ws.send(Buffer.from("echo MARKER-$(whoami)\r")), 800);
    setTimeout(() => {
      const ok = c.includes("MARKER-pilot") || clean(buf).includes("MARKER-pilot");
      console.log("Antwort:", JSON.stringify(clean(buf).slice(-100)));
      console.log("SSH-COMMAND-AUTH OK:", ok);
      process.exit(ok ? 0 : 1);
    }, 4000);
  }
});
ws.on("error", (e) => {
  console.log("WS-FEHLER", e.message);
  process.exit(1);
});
