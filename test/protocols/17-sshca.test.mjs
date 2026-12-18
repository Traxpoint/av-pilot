// PROTO-SSHCA: SSH-Zertifizierungsstelle (CA-Stufe 3) gegen einen echten OpenSSH-Server
// (Container sshca: pilot darf sudo ohne Passwort). Einrichtung per AV Pilot, Anmeldung mit
// kurzlebigem Benutzerzertifikat, Host-Zertifikat statt TOFU, strikter Modus, eigenes
// Zertifikat für den OpenSSH-Client und Sperrliste.
import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, mkdtempSync, existsSync, chmodSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startApp, setupAdmin, openWs, wsTicket, hasCmd, waitFor } from "../lib/harness.mjs";
import { T, needTargets } from "../lib/targets.mjs";
import { tcpOpen } from "../lib/sinks.mjs";

const opt = await needTargets();
if (!opt.skip && !(await tcpOpen(T.sshca.host, T.sshca.port))) {
  if (process.env.AVTEST_REQUIRE_TARGETS === "1") throw new Error("Testziel sshca nicht erreichbar");
  opt.skip = "Testziel sshca läuft nicht";
}
let app, admin, pwId, caId;
const conn = (o = {}) => ({
  id: "", name: "SSH-CA-Ziel", protocol: "ssh", host: T.sshca.host, port: T.sshca.port, username: T.sshca.user,
  auth_method: "password", password: T.sshca.pass, notes: "", post_login: [], forwards: [], allowed_groups: [], ...o,
});
// sshd startet nach dem Neuladen (SIGHUP) kurz neu: bis der Port wieder offen ist
const sshdBack = () => waitFor(() => tcpOpen(T.sshca.host, T.sshca.port), { timeout: 15000, what: "sshd nach dem Neuladen" });
const knownHosts = () => (existsSync(join(app.dataDir, "known_hosts")) ? readFileSync(join(app.dataDir, "known_hosts"), "utf8") : "");

describe("SSH-CA gegen OpenSSH-Container", opt, () => {
  before(async () => {
    app = await startApp();
    admin = await setupAdmin(app);
    assert.equal((await admin.post("/api/sshca", {})).status, 200);
    const groups = (await admin.get("/api/user-groups")).json;
    const adminGroup = (groups.groups || groups).find((g) => g.admin);
    const s = (await admin.get("/api/sshca")).json.settings;
    const r = await admin.put("/api/sshca/settings", { ...s, roles: [{ group: adminGroup.id, principals: ["pilot"] }] });
    assert.equal(r.status, 200, r.text);
    pwId = (await admin.post("/api/connections", conn())).json.id;
  });
  after(async () => app && (await app.stop()));

  test("PROTO-SSHCA-01 Gerät einrichten: Benutzer-CA, Host-Zertifikat und Sperrliste per sudo, sshd -t, Neuladen", async () => {
    const dry = await admin.post("/api/sshca/setup", { conn_id: pwId, user_ca: true, host_cert: false, revoked: false, run: false });
    assert.equal(dry.status, 200, dry.text);
    assert.match(dry.json.script, /TrustedUserCAKeys/);
    assert.equal(dry.json.output, null, "ohne run nichts ausgeführt");
    const r = await admin.post("/api/sshca/setup", { conn_id: pwId, user_ca: true, host_cert: true, revoked: true, names: ["sshca-ziel.test"], run: true });
    assert.equal(r.status, 200, r.text);
    assert.equal(r.json.ok, true, r.json.output);
    assert.match(r.json.output, /AVPILOT_SETUP_OK/);
    assert.match(r.json.host_certificate, /^ssh-ed25519-cert-v01@openssh.com /);
    const st = (await admin.get("/api/sshca")).json;
    assert.equal(st.hosts.length, 1);
    assert.ok(st.hosts[0].installed_at > 0);
    assert.deepEqual(st.hosts[0].principals, [T.sshca.host, "sshca-ziel.test"]);
    // zweimal einrichten ändert nichts Doppeltes
    await sshdBack();
    const again = await admin.post("/api/sshca/setup", { conn_id: pwId, user_ca: true, host_cert: false, revoked: true, run: true });
    assert.equal(again.json.ok, true, again.text);
  });

  test("PROTO-SSHCA-02 Anmeldung mit SSH-Zertifikat, Host-Zertifikat ersetzt TOFU", async () => {
    await sshdBack();
    // gelernten Schlüssel vergessen: das Host-Zertifikat muss reichen
    await admin.del(`/api/connections/${pwId}/hostkey`);
    assert.ok(!knownHosts().includes(T.sshca.host), "known_hosts noch mit Eintrag");
    caId = (await admin.post("/api/connections", conn({ name: "Mit Zertifikat", auth_method: "sshca", password: null }))).json.id;
    const r = await admin.post(`/api/connections/${caId}/test`, {});
    assert.equal(r.json.ok, true, r.json.message);
    assert.ok(!knownHosts().includes(T.sshca.host), "Host-Zertifikat hätte TOFU ersetzen sollen");
    const st = (await admin.get("/api/sshca")).json;
    const c = st.issued.find((i) => i.kind === "conn");
    assert.ok(c, "Ausstellung protokolliert");
    assert.deepEqual(c.principals, ["pilot"]);
    assert.ok(c.valid_before - c.valid_after <= 6 * 60, "Verbindungszertifikat höchstens Minuten gültig");
    const audit = await admin.get("/api/audit?limit=50");
    assert.match(audit.text, /sshca\.setup/);
  });

  test("PROTO-SSHCA-03 Web-Terminal mit Zertifikat; nicht erlaubtes Gerätekonto wird abgewiesen", async () => {
    const t = await wsTicket(admin);
    const w = await openWs(`${app.base.replace("http", "ws")}/ws/terminal?connection_id=${caId}&ticket=${t}`, { binaryAsText: true });
    try {
      await w.waitText(/pilot@[^:]+:.*\$/, 20000);
      w.type("echo CERT-$(whoami)\r");
      await w.waitText(/CERT-pilot/);
    } finally {
      w.close();
    }
    const rootId = (await admin.post("/api/connections", conn({ name: "Als root", username: "root", auth_method: "sshca", password: null }))).json.id;
    const r = await admin.post(`/api/connections/${rootId}/test`, {});
    assert.equal(r.json.ok, false);
    assert.match(r.json.message, /gilt nicht für das Gerätekonto „root“/);
  });

  test("PROTO-SSHCA-04 Strikter Modus: unbekanntes Gerät ohne Host-Zertifikat wird abgelehnt", async () => {
    const s = (await admin.get("/api/sshca")).json.settings;
    assert.equal((await admin.put("/api/sshca/settings", { ...s, hosts_require_cert: true })).status, 200);
    try {
      const plainId = (await admin.post("/api/connections", { ...conn({ name: "Ohne Zertifikat" }), host: T.ssh.host, port: T.ssh.port, username: T.ssh.user, password: T.ssh.pass })).json.id;
      const r = await admin.post(`/api/connections/${plainId}/test`, {});
      assert.equal(r.json.ok, false);
      assert.match(r.json.message, /ohne gültiges Host-Zertifikat/);
      const ok = await admin.post(`/api/connections/${caId}/test`, {});
      assert.equal(ok.json.ok, true, ok.json.message);
    } finally {
      await admin.put("/api/sshca/settings", { ...s, hosts_require_cert: false });
    }
  });

  test("PROTO-SSHCA-05 Eigenes Zertifikat für den OpenSSH-Client, @cert-authority, Sperren wirkt nach Neuverteilung", { skip: hasCmd("ssh") && hasCmd("ssh-keygen") ? false : "ssh/ssh-keygen fehlen" }, async () => {
    const dir = mkdtempSync(join(tmpdir(), "avp-sshca-"));
    const key = join(dir, "id_ed25519");
    execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-f", key]);
    const r = await admin.post("/api/sshca/user-cert", { public_key: readFileSync(key + ".pub", "utf8"), hours: 1 });
    assert.equal(r.status, 200, r.text);
    writeFileSync(key + "-cert.pub", r.json.certificate);
    chmodSync(key, 0o600);
    const kh = join(dir, "known_hosts");
    writeFileSync(kh, (await fetch(app.base + "/ssh-ca/known_hosts").then((x) => x.text())));
    const ssh = () =>
      execFileSync("ssh", ["-F", "/dev/null", "-i", key, "-o", `UserKnownHostsFile=${kh}`, "-o", "StrictHostKeyChecking=yes",
        "-o", "BatchMode=yes", "-o", "PasswordAuthentication=no", "-o", "ConnectTimeout=10", `pilot@${T.sshca.host}`, "echo SSH-$(whoami)"],
      { encoding: "utf8", env: { ...process.env, SSH_AUTH_SOCK: "" } });
    assert.match(ssh(), /SSH-pilot/, "Anmeldung mit eigenem Zertifikat + Host-CA");
    assert.equal((await admin.post(`/api/sshca/issued/${r.json.serial}/revoke`, {})).status, 200);
    assert.match(await fetch(app.base + "/ssh-ca/revoked_keys").then((x) => x.text()), /ssh-ed25519 /);
    const push = await admin.post("/api/sshca/setup", { conn_id: caId, revoked: true, run: true });
    assert.equal(push.json.ok, true, push.json.output);
    await sshdBack();
    assert.throws(ssh, "gesperrtes Zertifikat darf nicht mehr anmelden");
  });
});
