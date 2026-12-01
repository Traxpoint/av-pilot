// E2E: WebSocket-Authentifizierung per Einmal-Ticket (60 s, single-use).
// Aufruf: node ws_ticket_test.mjs <connection_id> <ticket> <session-token> [app-host]
import WebSocket from "ws";

const [cid, ticket, token, host = "bs-app:8080"] = process.argv.slice(2);
const url = (param, value) =>
  `ws://${host}/ws/telnet?connection_id=${cid}&${param}=${encodeURIComponent(value)}`;

function tryConnect(u, onData) {
  return new Promise((resolve) => {
    const ws = new WebSocket(u);
    let buf = "";
    const to = setTimeout(() => resolve({ ok: false, buf }), 15000);
    ws.on("message", (d) => {
      buf += d.toString();
      if (buf.includes("login:")) {
        clearTimeout(to);
        ws.close();
        resolve({ ok: true, buf });
      }
    });
    ws.on("error", (e) => {
      clearTimeout(to);
      resolve({ ok: false, error: e.message });
    });
  });
}

// 1) Erste Nutzung des Tickets → Telnet-Banner erwartet
const first = await tryConnect(url("ticket", ticket));
console.log("Ticket-Verbindung (1. Nutzung):", first.ok ? "OK (Banner empfangen)" : `FEHLER ${first.error || first.buf}`);
if (!first.ok) process.exit(1);

// 2) Wiederverwendung desselben Tickets → muss abgelehnt werden (401)
const second = await tryConnect(url("ticket", ticket));
const rejected = !second.ok && (second.error || "").includes("401");
console.log("Ticket-Wiederverwendung abgelehnt (401):", rejected);
if (!rejected) process.exit(1);

// 3) Legacy ?token= bleibt kompatibel
const legacy = await tryConnect(url("token", token));
console.log("Legacy token= kompatibel:", legacy.ok);
process.exit(legacy.ok ? 0 : 1);
