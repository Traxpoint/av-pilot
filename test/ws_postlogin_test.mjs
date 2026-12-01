// E2E: Post-Login-Befehle + Platzhalter im SSH-Terminal (Dropbear).
// Erwartet: POSTMARKER-pilot (whoami) und SECOND-test-telnetd ({host}).
// Aufruf: node ws_postlogin_test.mjs <connection_id> <token> [app-host]
import WebSocket from "ws";

const [cid, tok, host = "bs-app:8080"] = process.argv.slice(2);
const clean = (s) =>
  s.replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, "").replace(/\x1b\][^\x07]*\x07/g, "");

const ws = new WebSocket(
  `ws://${host}/ws/terminal?connection_id=${cid}&token=${encodeURIComponent(tok)}`
);
let buf = "";
const timer = setTimeout(() => {
  console.log("TIMEOUT:", JSON.stringify(clean(buf).slice(-400)));
  process.exit(1);
}, 30000);

ws.on("message", (d) => {
  buf += d.toString();
  const c = clean(buf);
  const marker = c.includes("POSTMARKER-pilot");
  const placeholder = c.includes("SECOND-test-telnetd");
  if (marker && placeholder) {
    clearTimeout(timer);
    console.log("Post-Login-Befehl ausgeführt (whoami): OK");
    console.log("Platzhalter {host} ersetzt: OK");
    console.log("Ausgabe:", JSON.stringify(c.slice(-160)));
    process.exit(0);
  }
});
ws.on("error", (e) => {
  console.log("WS-FEHLER", e.message);
  process.exit(1);
});
