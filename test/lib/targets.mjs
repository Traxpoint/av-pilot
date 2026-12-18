// Adressen der Protokoll-Testziele aus test/targets/docker-compose.yml.
// Fehlen die Ziele, werden die Tests übersprungen – außer AVTEST_REQUIRE_TARGETS=1
// (so in CI), dann schlagen sie fehl, damit nichts unbemerkt ausfällt.
import { tcpOpen } from "./sinks.mjs";

const NET = process.env.AVTEST_TARGET_NET || "172.31.250";
export const T = {
  gateway: `${NET}.1`,
  ssh: { host: `${NET}.10`, port: 22, user: "pilot", pass: "secret123" },
  telnet: { host: `${NET}.11`, port: 23, user: "pilot", pass: "secret123" },
  vnc: { host: `${NET}.12`, port: 5901, pass: "secret123" },
  rdp: { host: `${NET}.13`, port: 3389, user: "pilot", pass: "secret123" },
  sshca: { host: `${NET}.15`, port: 22, user: "pilot", pass: "secret123", container: "targets-sshca-1" },
  web: { host: `${NET}.14`, port: 80, marker: "AVTEST-WEB-OK" },
  snmpDante: { host: `${NET}.20`, container: "targets-snmp-dante-1" },
  snmpQsys: { host: `${NET}.21`, container: "targets-snmp-qsys-1" },
  snmpSwitch: { host: `${NET}.22`, container: "targets-snmp-switch-1", objectId: "1.3.6.1.4.1.4526.100.11.1" },
  v3: { user: "avtest", auth: "avtest-auth-2026", priv: "avtest-priv-2026" },
};

let cached;
/** true, wenn die Container-Ziele laufen (SSH-Port erreichbar). */
export async function targetsUp() {
  if (cached === undefined) cached = await tcpOpen(T.ssh.host, T.ssh.port);
  return cached;
}

/** Für describe/test: { skip: "Grund" } wenn Ziele fehlen. */
export async function needTargets() {
  if (await targetsUp()) return {};
  if (process.env.AVTEST_REQUIRE_TARGETS === "1") throw new Error("Testziele nicht erreichbar (docker compose -f test/targets/docker-compose.yml up -d)");
  return { skip: "Testziele laufen nicht – siehe docs/tests/README.md, Abschnitt Protokoll-Ziele" };
}
