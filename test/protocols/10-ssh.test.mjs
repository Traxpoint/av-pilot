// PROTO-SSH: SSH-Terminal, Verbindungstest, Host-Key (TOFU), Schlüssel-Login, SFTP, Weiterleitungen,
// Post-Login-Befehle und Mehrfachausführung gegen einen echten OpenSSH-Server (Container ssh).
import { describe, test, before, after } from "node:test";
import net from "node:net";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { startApp, setupAdmin, openWs, wsTicket, freePort, waitFor, sleep } from "../lib/harness.mjs";
import { socks5HttpGet } from "../lib/sinks.mjs";
import { T, needTargets } from "../lib/targets.mjs";

const opt = await needTargets();
let app, admin, sshId;
const conn = (o = {}) => ({ id: "", name: "SSH-Ziel", protocol: "ssh", host: T.ssh.host, port: T.ssh.port, username: T.ssh.user, auth_method: "password", password: T.ssh.pass, notes: "", post_login: [], forwards: [], allowed_groups: [], ...o });

async function terminal(id) {
  const t = await wsTicket(admin);
  return openWs(`${app.base.replace("http", "ws")}/ws/terminal?connection_id=${id}&ticket=${t}`, { binaryAsText: true });
}

describe("SSH gegen OpenSSH-Container", opt, () => {
  before(async () => {
    app = await startApp();
    admin = await setupAdmin(app);
    sshId = (await admin.post("/api/connections", conn())).json.id;
  });
  after(async () => app && (await app.stop()));

  test("PROTO-SSH-01 Verbindungstest mit Passwort ist erfolgreich", async () => {
    const r = await admin.post(`/api/connections/${sshId}/test`, {});
    assert.equal(r.status, 200, r.text);
    assert.equal(r.json.ok, true, r.json.message);
  });

  test("PROTO-SSH-02 Host-Key wird beim ersten Kontakt gespeichert (TOFU)", async () => {
    const r = await admin.get(`/api/connections/${sshId}/hostkey`);
    assert.equal(r.status, 200, r.text);
    assert.match(JSON.stringify(r.json), /SHA256:|ssh-ed25519|ecdsa|fingerprint/i);
  });

  test("PROTO-SSH-03 Falsches Passwort: Verbindungstest schlägt mit Meldung fehl", async () => {
    const id = (await admin.post("/api/connections", conn({ name: "Falsch", password: "falsch" }))).json.id;
    const r = await admin.post(`/api/connections/${id}/test`, {});
    assert.equal(r.json.ok, false);
    assert.ok(r.json.message.length > 0);
  });

  test("PROTO-SSH-04 Web-Terminal: Befehl ausführen und Ausgabe lesen", async () => {
    const w = await terminal(sshId);
    try {
      await w.waitText(/pilot@[^:]+:.*\$/, 20000);
      w.type("echo MARKER-$(whoami)-$((6*7))\r");
      await w.waitText(/MARKER-pilot-42/);
    } finally {
      w.close();
    }
  });

  test("PROTO-SSH-05 Web-Terminal: Größenänderung wird angenommen", async () => {
    const w = await terminal(sshId);
    try {
      await w.waitText(/\$ ?$/m, 20000);
      w.send(JSON.stringify({ type: "resize", cols: 132, rows: 40 }));
      await sleep(500);
      w.type("stty size\r");
      await w.waitText(/40 132/);
    } finally {
      w.close();
    }
  });

  test("PROTO-SSH-06 Post-Login-Befehle laufen automatisch nach dem Login", async () => {
    const id = (await admin.post("/api/connections", conn({ name: "PostLogin", post_login: ["echo POSTLOGIN-OK"] }))).json.id;
    const w = await terminal(id);
    try {
      await w.waitText(/POSTLOGIN-OK[\s\S]*POSTLOGIN-OK|^POSTLOGIN-OK/m, 20000).catch(() => w.waitText(/POSTLOGIN-OK/));
    } finally {
      w.close();
    }
  });

  test("PROTO-SSH-07 Schlüssel erzeugen, auf Server kopieren, Login per Schlüssel", async () => {
    const k = await admin.post("/api/keys/generate", { name: "E2E-Key", key_type: "ed25519" });
    assert.equal(k.status, 200, k.text);
    const inst = await admin.post(`/api/connections/${sshId}/install-key`, { key_id: k.json.id });
    assert.equal(inst.status, 200, inst.text);
    const kid = (await admin.post("/api/connections", conn({ name: "Per Schlüssel", auth_method: "key", key_id: k.json.id, password: null }))).json.id;
    const r = await admin.post(`/api/connections/${kid}/test`, {});
    assert.equal(r.json.ok, true, r.json.message);
  });

  test("PROTO-SFTP-01 SFTP: Verzeichnis anlegen, hochladen, auflisten, herunterladen, umbenennen, löschen", async () => {
    const base = `/api/sftp/${sshId}`;
    const dir = "/home/pilot/avtest-" + Date.now();
    assert.equal((await admin.post(`${base}/mkdir`, { path: dir })).status, 200);
    const content = new TextEncoder().encode("Hallo SFTP äöü " + "x".repeat(100000));
    const up = await admin.call("PUT", `${base}/upload?path=${encodeURIComponent(dir + "/datei.txt")}`, content, { headers: { "content-type": "application/octet-stream" } });
    assert.equal(up.status, 200, up.text);
    const ls = await admin.get(`${base}/list?path=${encodeURIComponent(dir)}`);
    assert.equal(ls.status, 200, ls.text);
    assert.ok(ls.text.includes("datei.txt"));
    const t = await admin.post("/api/ws/ticket", {});
    const dl = await fetch(`${app.base}${base}/download?path=${encodeURIComponent(dir + "/datei.txt")}&ticket=${t.json.ticket}`, { headers: { authorization: "Bearer " + admin.token } });
    assert.equal(dl.status, 200);
    assert.deepEqual(new Uint8Array(await dl.arrayBuffer()), content, "heruntergeladene Datei weicht ab");
    assert.equal((await admin.post(`${base}/rename`, { from: dir + "/datei.txt", to: dir + "/neu.txt" })).status, 200);
    assert.ok((await admin.get(`${base}/list?path=${encodeURIComponent(dir)}`)).text.includes("neu.txt"));
    assert.equal((await admin.del(`${base}/delete?path=${encodeURIComponent(dir + "/neu.txt")}`)).status, 200);
    assert.equal((await admin.del(`${base}/delete?path=${encodeURIComponent(dir)}&dir=1`)).status, 200);
  });

  test("PROTO-FWD-01 Lokale Weiterleitung (-L) zum Web-Ziel", async () => {
    const port = await freePort();
    const c = (await admin.post("/api/connections", conn({ name: "Fwd-L", forwards: [{ id: "", type: "local", enabled: false, bind_addr: "127.0.0.1", bind_port: port, target_host: T.web.host, target_port: T.web.port }] }))).json;
    const fid = c.forwards[0].id;
    const st = await admin.post(`/api/connections/${c.id}/forwards/${fid}/start`, {});
    assert.equal(st.status, 200, st.text);
    const body = await waitFor(async () => {
      const r = await fetch(`http://127.0.0.1:${port}/`);
      return (await r.text()).includes(T.web.marker) && "ok";
    }, { what: "Antwort über -L" });
    assert.equal(body, "ok");
    assert.equal((await admin.post(`/api/connections/${c.id}/forwards/${fid}/stop`, {})).status, 200);
    await sleep(300);
    await assert.rejects(fetch(`http://127.0.0.1:${port}/`), "Port nach Stopp noch offen");
  });

  test("PROTO-FWD-02 Dynamische Weiterleitung (-D, SOCKS5) zum Web-Ziel", async () => {
    const port = await freePort();
    const c = (await admin.post("/api/connections", conn({ name: "Fwd-D", forwards: [{ id: "", type: "dynamic", enabled: false, bind_addr: "127.0.0.1", bind_port: port }] }))).json;
    const fid = c.forwards[0].id;
    const st = await admin.post(`/api/connections/${c.id}/forwards/${fid}/start`, {});
    assert.equal(st.status, 200, st.text);
    const resp = await waitFor(() => socks5HttpGet(port, T.web.host, 80).catch(() => null), { what: "SOCKS5" });
    assert.match(resp, new RegExp(T.web.marker));
    await admin.post(`/api/connections/${c.id}/forwards/${fid}/stop`, {});
  });

  test("PROTO-FWD-03 Weiterleitung auf 0.0.0.0 ohne Freigabe wird abgelehnt", async () => {
    const r = await admin.post("/api/connections", conn({ name: "Fwd-offen", forwards: [{ id: "", type: "dynamic", enabled: false, bind_addr: "0.0.0.0", bind_port: await freePort() }] }));
    assert.ok(r.status >= 400, `offener SOCKS-Proxy ohne Anmeldung angenommen (${r.status})`);
  });

  test("PROTO-MULTI-01 Mehrfachausführung auf zwei Verbindungen", async () => {
    const id2 = (await admin.post("/api/connections", conn({ name: "SSH-Ziel 2" }))).json.id;
    const r = await admin.post("/api/multiexec", { connection_ids: [sshId, id2], commands: ["echo MULTI-$(hostname | wc -c)"] });
    assert.equal(r.status, 200, r.text);
    assert.equal((r.text.match(/MULTI-/g) || []).length >= 2, true, r.text.slice(0, 400));
  });

  test("PROTO-MULTI-02 Skript mit Shebang und Platzhaltern aus der Bibliothek", async () => {
    // Skript: Einrückung, Leerzeile und Here-Document bleiben erhalten, läuft über /bin/sh
    const script = ["#!/bin/sh", "for i in 1 2; do", "  echo SKRIPT-$i", "done", "", "cat <<'X'", "HD-{username}@{port}", "X"];
    const r = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: script, kind: "script" });
    assert.equal(r.status, 200, r.text);
    const out = r.json.results[0];
    assert.equal(out.ok, true, r.text.slice(0, 400));
    assert.match(out.output, /SKRIPT-1\s+SKRIPT-2/);
    assert.match(out.output, new RegExp(`HD-${T.ssh.user}@22`));
    // Makro: eingebaute Platzhalter werden je Verbindung ersetzt
    const m = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: ["echo MAKRO-{port}"] });
    assert.match(m.json.results[0].output, /MAKRO-22/);
  });

  test("PROTO-MULTI-03 Mehrfachausführung meldet Exit-Status und Fehlerausgabe", async () => {
    const r = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: ["echo AUSGABE; echo FEHLERTEXT >&2; exit 3"] });
    assert.equal(r.status, 200, r.text);
    const out = r.json.results[0];
    assert.equal(out.ok, false, "fehlgeschlagener Befehl als Erfolg gemeldet");
    assert.equal(out.exit_status, 3);
    assert.match(out.output, /AUSGABE/);
    assert.match(out.stderr, /FEHLERTEXT/);
    assert.doesNotMatch(out.output, /FEHLERTEXT/);
    const good = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: ["true"] });
    assert.equal(good.json.results[0].ok, true);
    assert.equal(good.json.results[0].exit_status, 0);
  });

  test("PROTO-MULTI-04 Mehrfachausführung: Zeitlimit einstellbar, lange Befehle ohne Ausgabe laufen durch", async () => {
    // Früher endete jeder Befehl, der 15 s nichts ausgab, als Fehler: 17 s Pause müssen jetzt durchlaufen
    const slow = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: ["sleep 17; echo FERTIG"] });
    assert.equal(slow.json.results[0].ok, true, slow.text.slice(0, 300));
    assert.match(slow.json.results[0].output, /FERTIG/);
    // Eigene Instanz mit Zeitlimit 5 s (Einstellung MULTIEXEC_TIMEOUT gilt ab dem Start):
    // Ergebnis kommt nach dem Limit als abgebrochen, bisherige Ausgabe bleibt erhalten
    const app2 = await startApp({ env: { MULTIEXEC_TIMEOUT: "5" } });
    try {
      const admin2 = await setupAdmin(app2);
      const id2 = (await admin2.post("/api/connections", conn({ name: "SSH kurz" }))).json.id;
      const t0 = Date.now();
      const r = await admin2.post("/api/multiexec", { connection_ids: [id2], commands: ["echo ANFANG; sleep 60; echo ENDE"] });
      const out = r.json.results[0];
      assert.ok(Date.now() - t0 < 20000, `Zeitlimit greift nicht (${Date.now() - t0} ms)`);
      assert.equal(out.ok, false);
      assert.equal(out.timed_out, true);
      assert.equal(out.timeout_secs, 5);
      assert.match(out.output, /ANFANG/);
      assert.doesNotMatch(out.output, /ENDE/);
    } finally {
      await app2.stop();
    }
  });

  test("PROTO-SFTP-02 SFTP: große Datei kommt als Datenstrom mit richtiger Länge und Prüfsumme an", async () => {
    const file = "/home/pilot/avtest-gross-" + Date.now() + ".bin";
    const mk = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: [`head -c 20971520 /dev/urandom > ${file} && sha256sum ${file}`] });
    const sum = (mk.json.results[0].output.match(/[0-9a-f]{64}/) || [])[0];
    assert.ok(sum, mk.text.slice(0, 300));
    const t = await admin.post("/api/ws/ticket", {});
    const dl = await fetch(`${app.base}/api/sftp/${sshId}/download?path=${encodeURIComponent(file)}&ticket=${t.json.ticket}`, { headers: { authorization: "Bearer " + admin.token } });
    assert.equal(dl.status, 200);
    assert.equal(dl.headers.get("content-length"), "20971520");
    const h = createHash("sha256");
    let n = 0;
    for await (const chunk of dl.body) {
      h.update(chunk);
      n += chunk.length;
    }
    assert.equal(n, 20971520);
    assert.equal(h.digest("hex"), sum, "heruntergeladene Datei weicht ab");
    // Fehler vor dem ersten Byte bleiben eine normale Fehlermeldung
    const t2 = await admin.post("/api/ws/ticket", {});
    const miss = await fetch(`${app.base}/api/sftp/${sshId}/download?path=${encodeURIComponent(file + ".fehlt")}&ticket=${t2.json.ticket}`, { headers: { authorization: "Bearer " + admin.token } });
    assert.ok(miss.status >= 400, `fehlende Datei liefert ${miss.status}`);
    assert.equal((await admin.del(`/api/sftp/${sshId}/delete?path=${encodeURIComponent(file)}`)).status, 200);
  });

  test("PROTO-SFTP-03 SFTP: Aktionen in Folge teilen sich eine Anmeldung, Server-Fehler bleiben verständlich", async () => {
    const base = `/api/sftp/${sshId}`;
    const logins = async () => Number((await admin.post("/api/multiexec", { connection_ids: [sshId], commands: ["ps -eo args | grep -c '^sshd.*pilot' || true"] })).json.results[0].output.trim());
    const dir = "/home/pilot/avtest-pool-" + Date.now();
    assert.equal((await admin.post(`${base}/mkdir`, { path: dir })).status, 200);
    const before = await logins();
    for (let i = 0; i < 6; i++) assert.equal((await admin.get(`${base}/list?path=${encodeURIComponent(dir)}`)).status, 200);
    assert.equal((await admin.post(`${base}/mkdir`, { path: dir + "/a" })).status, 200);
    assert.equal((await admin.post(`${base}/rename`, { from: dir + "/a", to: dir + "/b" })).status, 200);
    const during = await logins();
    assert.ok(during - before <= 1, `8 Aktionen haben ${during - before} zusätzliche Sitzungen geöffnet`);
    // Ablehnung durch den Server (Ordner nicht leer / nicht vorhanden): Fehler, danach geht es normal weiter
    assert.ok((await admin.del(`${base}/delete?path=${encodeURIComponent(dir)}&dir=1`)).status >= 400);
    assert.ok((await admin.get(`${base}/list?path=${encodeURIComponent(dir + "/gibt-es-nicht")}`)).status >= 400);
    assert.equal((await admin.del(`${base}/delete?path=${encodeURIComponent(dir + "/b")}&dir=1`)).status, 200);
    assert.equal((await admin.del(`${base}/delete?path=${encodeURIComponent(dir)}&dir=1`)).status, 200);
  });

  test("PROTO-FWD-04 Stoppen beendet auch bestehende Tunnel-Verbindungen", async () => {
    const port = await freePort();
    const c = (await admin.post("/api/connections", conn({ name: "Fwd-Stopp", forwards: [{ id: "", type: "local", enabled: false, bind_addr: "127.0.0.1", bind_port: port, target_host: T.web.host, target_port: T.web.port }] }))).json;
    const fid = c.forwards[0].id;
    assert.equal((await admin.post(`/api/connections/${c.id}/forwards/${fid}/start`, {})).status, 200);
    await waitFor(async () => (await (await fetch(`http://127.0.0.1:${port}/`)).text()).includes(T.web.marker), { what: "Antwort über -L" });
    // Offene Verbindung durch den Tunnel, die nichts sendet (der Webserver wartet auf die Anfrage)
    const sock = net.connect(port, "127.0.0.1");
    await new Promise((res, rej) => sock.once("connect", res).once("error", rej));
    let closed = false;
    sock.on("close", () => (closed = true)).on("error", () => (closed = true));
    await sleep(1500); // SSH-Anmeldung und Kanal stehen
    assert.equal(closed, false, "Tunnel-Verbindung vorzeitig beendet");
    assert.equal((await admin.post(`/api/connections/${c.id}/forwards/${fid}/stop`, {})).status, 200);
    await waitFor(() => closed, { timeout: 5000, what: "Ende der Tunnel-Verbindung nach dem Stoppen" });
    sock.destroy();
  });

  test("PROTO-FWD-05 Viele gleichzeitige Tunnel-Verbindungen kommen alle an", async () => {
    const port = await freePort();
    const c = (await admin.post("/api/connections", conn({ name: "Fwd-viele", forwards: [{ id: "", type: "dynamic", enabled: false, bind_addr: "127.0.0.1", bind_port: port }] }))).json;
    const fid = c.forwards[0].id;
    assert.equal((await admin.post(`/api/connections/${c.id}/forwards/${fid}/start`, {})).status, 200);
    await waitFor(() => socks5HttpGet(port, T.web.host, 80).catch(() => null), { what: "SOCKS5" });
    // 24 auf einmal: die Anmeldungen am Ziel werden gestaffelt (höchstens 4 zugleich), keine geht verloren
    const all = await Promise.all(Array.from({ length: 24 }, () => socks5HttpGet(port, T.web.host, 80).catch((e) => "FEHLER " + e.message)));
    const ok = all.filter((x) => x.includes(T.web.marker)).length;
    assert.equal(ok, 24, `nur ${ok} von 24 Verbindungen erfolgreich: ${all.find((x) => !x.includes(T.web.marker))}`);
    await admin.post(`/api/connections/${c.id}/forwards/${fid}/stop`, {});
  });

  test("PROTO-SSH-08 Beschädigte known_hosts: Verbindung wird abgelehnt statt alle Host-Keys neu zu lernen", async () => {
    const kh = join(app.dataDir, "known_hosts");
    const good = readFileSync(kh);
    assert.ok(good.length > 0);
    try {
      writeFileSync(kh, "nur-ein-hostname-ohne-schluessel\n");
      const r = await admin.post(`/api/connections/${sshId}/test`, {});
      assert.equal(r.json.ok, false, "Verbindung trotz unlesbarer known_hosts aufgebaut");
      assert.match(r.json.message, /known_hosts/);
      assert.equal(readFileSync(kh, "utf8"), "nur-ein-hostname-ohne-schluessel\n", "Datei wurde überschrieben");
    } finally {
      writeFileSync(kh, good);
    }
    assert.equal((await admin.post(`/api/connections/${sshId}/test`, {})).json.ok, true);
  });

  test("PROTO-SSH-09 Verbindung über Bastion: große Übertragung in beide Richtungen bricht nicht ab", async () => {
    // Bastion und Ziel sind derselbe Server; entscheidend ist der Weg über die Brücke
    const viaId = (await admin.post("/api/connections", conn({ name: "Über Bastion", jump_id: sshId }))).json.id;
    const tst = await admin.post(`/api/connections/${viaId}/test`, {});
    assert.equal(tst.json.ok, true, tst.text);
    const file = "/home/pilot/avtest-bastion-" + Date.now() + ".bin";
    const content = new Uint8Array(12 * 1024 * 1024);
    for (let i = 0; i < content.length; i += 4096) content[i] = (i / 4096) & 0xff;
    const sum = createHash("sha256").update(content).digest("hex");
    const up = await admin.call("PUT", `/api/sftp/${viaId}/upload?path=${encodeURIComponent(file)}`, content, { headers: { "content-type": "application/octet-stream" } });
    assert.equal(up.status, 200, up.text);
    const remote = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: [`sha256sum ${file}`] });
    assert.match(remote.json.results[0].output, new RegExp(sum), "Datei kam über die Bastion nicht vollständig an");
    const t = await admin.post("/api/ws/ticket", {});
    const dl = await fetch(`${app.base}/api/sftp/${viaId}/download?path=${encodeURIComponent(file)}&ticket=${t.json.ticket}`, { headers: { authorization: "Bearer " + admin.token } });
    assert.equal(dl.status, 200);
    assert.equal(createHash("sha256").update(new Uint8Array(await dl.arrayBuffer())).digest("hex"), sum, "Download über die Bastion weicht ab");
    assert.equal((await admin.del(`/api/sftp/${viaId}/delete?path=${encodeURIComponent(file)}`)).status, 200);
  });

  test("PROTO-FWD-06 Remote-Weiterleitung (-R): Port am Server führt zum Web-Ziel, auch mehrfach gleichzeitig", async () => {
    const rport = 20000 + Math.floor(Math.random() * 20000);
    const c = (await admin.post("/api/connections", conn({ name: "Fwd-R", forwards: [{ id: "", type: "remote", enabled: false, bind_addr: "127.0.0.1", bind_port: rport, target_host: T.web.host, target_port: T.web.port }] }))).json;
    const fid = c.forwards[0].id;
    const st = await admin.post(`/api/connections/${c.id}/forwards/${fid}/start`, {});
    assert.equal(st.status, 200, st.text);
    // Vom SSH-Server aus den Remote-Port abrufen: sechs Abrufe auf einmal
    // (python3 statt curl: im Testziel-Image ist kein curl installiert)
    const get = `python3 -c "import urllib.request as u; print(u.urlopen('http://127.0.0.1:${rport}/', timeout=10).read().decode())"`;
    const cmd = `for i in 1 2 3 4 5 6; do ${get} & done; wait`;
    const out = await waitFor(async () => {
      const r = await admin.post("/api/multiexec", { connection_ids: [sshId], commands: [cmd] });
      const n = (r.json.results[0].output.match(new RegExp(T.web.marker, "g")) || []).length;
      return n === 6 && "ok";
    }, { timeout: 30000, interval: 1000, what: "sechs Antworten über -R" });
    assert.equal(out, "ok");
    assert.equal((await admin.post(`/api/connections/${c.id}/forwards/${fid}/stop`, {})).status, 200);
  });
});
