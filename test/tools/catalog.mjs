// Hält Testcode und Testdokumentation synchron.
//
//   node test/tools/catalog.mjs --check        prüft beide Kataloge (Exit 1 bei Abweichung)
//   node test/tools/catalog.mjs --write-unit   erzeugt docs/tests/unit-tests.md aus `cargo test -- --list`
//   node test/tools/catalog.mjs --list         listet alle Test-IDs aus dem Code
//
// 1. Jede Test-ID im Code (API-…, PROTO-…, SIM-…, UI-…) muss in docs/tests/testkatalog.md stehen
//    und jede dort beschriebene ID muss es im Code geben.
// 2. docs/tests/unit-tests.md muss genau die Rust-Unit-Tests auflisten, die `cargo test` kennt.
import { readFileSync, writeFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { execFileSync } from "node:child_process";
import { ROOT } from "../lib/harness.mjs";

const ID_RE = /\b(?:(?:API|PROTO|SIM)-[A-Z]+-\d{2}|UI-\d{2})\b/g;
const CATALOG = join(ROOT, "docs/tests/testkatalog.md");
const UNIT = join(ROOT, "docs/tests/unit-tests.md");
const UNIT_TEXT = join(ROOT, "test/tools/unit-beschreibungen.json");

function walk(dir, out = []) {
  for (const f of readdirSync(dir)) {
    if (f === "node_modules" || f === "lib" || f === "tools") continue;
    const p = join(dir, f);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (f.endsWith(".test.mjs")) out.push(p);
  }
  return out;
}

export function codeIds() {
  const ids = new Map();
  for (const f of walk(join(ROOT, "test"))) {
    for (const id of readFileSync(f, "utf8").match(ID_RE) || []) if (!ids.has(id)) ids.set(id, relative(ROOT, f));
  }
  return ids;
}

function unitTests() {
  const out = execFileSync("cargo", ["test", "--locked", "--quiet", "--", "--list", "--format", "terse", "--include-ignored"], { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  return out.split("\n").filter((l) => l.endsWith(": test")).map((l) => l.replace(/: test$/, "")).sort();
}

// Kurzbeschreibung je Rust-Modul für unit-tests.md
const MODULES = {
  alerts: "Schwellwert-Regeln, Vorlagen je Gerätetyp, Hysterese/Entprellung, Intervalle",
  api: "API-Hilfen: Eingabeprüfung, Rechte, Import-IDs, Client-IP, Weiterleitungsregeln",
  applog: "App-Log: Rotation, Filter, Grenzen, Archiv, Pseudonymisierung",
  audit: "Audit-Log: Rotation, Aufbewahrung, Pseudonymisierung",
  auth: "Anmeldung, Passwort-Hashing, TOTP, Sitzungen, Login-Bremse, Gruppenrechte",
  av: "AV-/Licht-Erkennung aus mDNS, SAP/SDP, QDP, Ports, OUI, sysDescr, sACN/Art-Net",
  avmore: "Weitere Standards: PTP, PSN, ONVIF, SSDP/UPnP, KNX, PJLink, VISCA, Ember+, LLDP",
  crypto_tests: "TLS-Krypto-Provider (main.rs)",
  customstd: "Eigene AV-Standards: Prüfung, Grenzen, Merkmalsabgleich",
  desktop: "Remote-Desktop-Kachelprotokoll, Eingaben, Dirty-Regionen",
  devices: "Geräte-Inventar, Eingaben, Rechte für Betrachter, Trap-Verarbeitung",
  discovery: "Discovery: Ziel-Parser, Grenzen, Schnittstellenprüfung",
  forward: "Port-Weiterleitungen: CIDR-Listen, Bind-Regeln, SOCKS5",
  health: "Selbstüberwachung: Prüfungen, Herzschlag, Uhr, Pausen-Erkennung",
  healthcheck: "Docker-Healthcheck (Unterbefehl av-pilot healthcheck)",
  hostkeys: "Host-Key-Speicher (TOFU)",
  https_redirect: "HTTP→HTTPS-Umleitung auf demselben Port",
  inventory: "SQLite-Inventar: Migration, Diff-Speichern",
  metrics: "SNMP-Messwerte: Katalog, Raten, MIB-Gruppen",
  monitoring: "Monitoring-Datenbank: Verdichtung, Aufbewahrung, Größengrenze",
  models: "Datenmodell: sichere IDs",
  netif: "Netzwerkschnittstellen: Art (LAN/WLAN/virtuell), Subnetz-Zuordnung",
  notify: "Benachrichtigungs-Warteschlange (Mail/Webhook/Syslog), Backoff",
  oidc: "OpenID Connect: PKCE, Token-Prüfung",
  peer: "Active-Active: Signatur, Verschlüsselung, Zuständigkeit, Konfig-Abgleich",
  platforms: "Hersteller-Plattformen: Crestron, AMX/SVSI, Lightware, Matrox",
  rng: "Systemzufall (getrandom) für Schlüssel, Salze, Nonces",
  sftp_server: "SFTP-Server (Firmware)",
  sync: "Sperren ohne Vergiftung (lk/rd/wr)",
  siem: "SIEM-Export (Syslog/Webhook)",
  snmp: "SNMP-Client v1/v2c/v3: BER, USM, RFC-3414-Testvektoren, Traps",
  ssh_client: "SSH-Client: Verbindungsaufbau, Bastion",
  telnet: "Telnet: IAC-Filter, Login-Erkennung",
  tftp: "TFTP-Server: Anfragen, Pfade, Sitzungsgrenzen",
  trapmail: "Trap-Mails: Filter, Drosselung",
  vault: "Tresor: AES-GCM, Schlüsselableitung, Team-Schlüssel",
  vnc: "VNC/RFB: Größenprüfungen, Kodierungen",
};

function unitMarkdown(list) {
  const texts = JSON.parse(readFileSync(UNIT_TEXT, "utf8"));
  const by = new Map();
  for (const t of list) {
    const mod = t.split("::")[0];
    if (!by.has(mod)) by.set(mod, []);
    by.get(mod).push(t);
  }
  const ignored = new Set(["snmp::tests::interop_net_snmp", "metrics::tests::interop_collect"]);
  let md = `# Rust-Unit-Tests (Stufe \`unit\`)\n\n`;
  md += `> Diese Datei wird erzeugt: \`node test/tools/catalog.mjs --write-unit\`. Nicht von Hand ändern.\n`;
  md += `> \`test/run.sh docs\` meldet einen Fehler, sobald sie nicht mehr zum Code passt.\n\n`;
  md += `Die Unit-Tests stehen direkt im Quelltext (\`#[cfg(test)] mod tests\` am Ende jedes Moduls in \`src/\`).\n`;
  md += `Sie laufen ohne Netz und ohne externe Dienste mit \`cargo test --locked\` (Stufe \`unit\`).\n`;
  md += `Der Testname beschreibt das geprüfte Verhalten; den genauen Ablauf zeigt der Test im jeweiligen Modul.\n\n`;
  md += `**Anzahl:** ${list.length} Tests, davon ${[...ignored].filter((x) => list.includes(x)).length} Interop-Tests, die nur mit einem net-snmp-Agenten laufen (Stufe \`proto\`).\n\n`;
  md += `| Modul | Bereich | Tests |\n|---|---|---|\n`;
  for (const [mod, ts] of [...by].sort()) md += `| [\`${mod}\`](#${mod.replace(/_/g, "")}) | ${MODULES[mod] || ""} | ${ts.length} |\n`;
  for (const [mod, ts] of [...by].sort()) {
    const file = mod === "crypto_tests" ? "main" : mod;
    md += `\n## ${mod}\n\nDatei: [\`src/${file}.rs\`](../../src/${file}.rs) – ${MODULES[mod] || ""}\n\n| Test | Geprüftes Verhalten |\n|---|---|\n`;
    for (const t of ts) {
      const text = texts[t] || "**Beschreibung fehlt** (test/tools/unit-beschreibungen.json)";
      md += `| \`${t.replace(/^[^:]+::tests::/, "")}\`${ignored.has(t) ? " *(Interop, ignoriert)*" : ""} | ${text} |\n`;
    }
  }
  return md;
}

const arg = process.argv[2] || "--check";
if (arg === "--list") {
  for (const [id, f] of codeIds()) console.log(`${id}\t${f}`);
} else if (arg === "--write-unit") {
  writeFileSync(UNIT, unitMarkdown(unitTests()));
  console.log("geschrieben:", relative(ROOT, UNIT));
} else if (arg === "--check") {
  let bad = 0;
  const code = codeIds();
  const doc = new Set(readFileSync(CATALOG, "utf8").match(ID_RE) || []);
  for (const [id, f] of code) if (!doc.has(id)) (bad++, console.error(`Im Testkatalog fehlt: ${id} (${f})`));
  for (const id of doc) if (!code.has(id)) (bad++, console.error(`Im Katalog beschrieben, aber kein Test im Code: ${id}`));
  if (process.env.AVTEST_SKIP_UNIT_CATALOG !== "1") {
    const list = unitTests();
    const texts = JSON.parse(readFileSync(UNIT_TEXT, "utf8"));
    for (const t of list) if (!texts[t]) (bad++, console.error(`Unit-Test ohne Beschreibung in test/tools/unit-beschreibungen.json: ${t}`));
    for (const t of Object.keys(texts)) if (!list.includes(t)) (bad++, console.error(`Beschreibung für nicht vorhandenen Unit-Test: ${t}`));
    const want = unitMarkdown(list);
    if (readFileSync(UNIT, "utf8") !== want) {
      bad++;
      console.error("docs/tests/unit-tests.md ist veraltet – node test/tools/catalog.mjs --write-unit ausführen");
    }
  }
  if (bad) {
    console.error(`${bad} Abweichung(en) zwischen Tests und Dokumentation`);
    process.exit(1);
  }
  console.log(`Testkatalog vollständig: ${code.size} Test-IDs, Unit-Test-Liste aktuell`);
}
