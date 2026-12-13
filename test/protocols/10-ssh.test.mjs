// PROTO-SSH: SSH-Terminal, Verbindungstest, Host-Key (TOFU), Schlüssel-Login, SFTP, Weiterleitungen,
// Post-Login-Befehle und Mehrfachausführung gegen einen echten OpenSSH-Server (Container ssh).
import { describe, test, before, after } from "node:test";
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
});
