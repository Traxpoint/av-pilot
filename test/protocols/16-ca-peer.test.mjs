// PROTO-PEER-06: Active-Active mit eigener CA (zwei Knoten, eigenes File wegen der Laufzeit:
// node --test begrenzt jede Datei auf 300 s, 14-firmware-peer.test.mjs braucht allein ~240 s).
// Braucht keine Container.
import { test } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin, freePort, waitFor } from "../lib/harness.mjs";

test("PROTO-PEER-06 Active-Active mit eigener CA: Zwischen-CA für den Partner, geprüftes Partner-TLS, Sperren über den Partner", async () => {
  const prev = process.env.NODE_TLS_REJECT_UNAUTHORIZED;
  process.env.NODE_TLS_REJECT_UNAUTHORIZED = "0";
  const PASS = "CA-Passphrase-2026";
  const [pa, pb] = [await freePort(), await freePort()];
  const key = "avtest-peer-key-0123456789-abcdefghijkl";
  const env = (other) => ({ TLS_MODE: "https", PEER_URL: `https://127.0.0.1:${other}`, PEER_KEY: key });
  const a = await startApp({ port: pa, env: env(pb) });
  const b = await startApp({ port: pb, env: env(pa) });
  try {
    const admA = await setupAdmin(a);
    const admB = await setupAdmin(b);
    const peerOk = async (adm) => {
      const h = await adm.get("/api/health");
      const c = h.json.checks.find((x) => x.name === "peer");
      return c && c.level === "ok" && /aktiv/.test(c.detail) && c;
    };
    await waitFor(() => peerOk(admA), { timeout: 90000, interval: 2000, what: "Partner auf Knoten A ok" });
    await waitFor(() => peerOk(admB), { timeout: 90000, interval: 2000, what: "Partner auf Knoten B ok" });
    const defaults = (await admA.get("/api/ca")).json.defaults;
    const c = await admA.post("/api/ca", { name: "Redundanz", passphrase: PASS, constraints: defaults, app_cert: true });
    assert.equal(c.status, 200, c.text);
    assert.equal((await admA.get("/api/ca")).json.peer.can_issue, true);
    assert.equal((await admA.post("/api/ca/partner", { passphrase: "falsch-falsch-falsch" })).status, 400);
    assert.equal((await admB.get("/api/ca")).json.exists, false, "falsche Passphrase: Partner unverändert");
    const p = await admA.post("/api/ca/partner", { passphrase: PASS });
    assert.equal(p.status, 200, p.text);
    const sb = (await admB.get("/api/ca")).json;
    assert.equal(sb.exists, true);
    assert.equal(sb.origin, "partner");
    assert.equal(sb.root_key, false, "Root-Schlüssel darf den Knoten nicht verlassen");
    assert.equal(sb.root.fingerprint, c.json.root.fingerprint);
    assert.notEqual(sb.intermediate.fingerprint, c.json.intermediate.fingerprint, "eigene Zwischen-CA je Knoten");
    assert.equal(sb.app_cert, true);
    // Partner-TLS wird auf beiden Seiten gegen die Root geprüft, Heartbeat bleibt ok
    await waitFor(async () => (await admA.get("/api/ca")).json.peer.tls_verified, { timeout: 120000, interval: 3000, what: "A prüft das TLS-Zertifikat von B" });
    await waitFor(async () => (await admB.get("/api/ca")).json.peer.tls_verified, { timeout: 120000, interval: 3000, what: "B prüft das TLS-Zertifikat von A" });
    const t0 = Date.now() / 1000;
    await waitFor(async () => {
      const h = (await admA.get("/api/health")).json.peer;
      return h.last_seen > t0 + 1 && h;
    }, { timeout: 90000, interval: 3000, what: "Heartbeat mit geprüftem TLS" });
    // B stellt aus, A sieht es und sperrt es über den Partner
    const out = await admB.post("/api/ca/issue", { common_name: "b-geraet", sans: ["10.6.6.6"], format: "pem" });
    assert.equal(out.status, 200, out.text);
    const serial = out.json.serial;
    await waitFor(async () => (await admA.get("/api/ca")).json.issued.some((i) => i.serial === serial && i.node), { timeout: 90000, interval: 3000, what: "Zertifikat von B auf A sichtbar" });
    const rv = await admA.post(`/api/ca/issued/${serial}/revoke`, { reason: "keyCompromise" });
    assert.equal(rv.status, 200, rv.text);
    const ib = (await admB.get("/api/ca")).json.issued.find((i) => i.serial === serial);
    assert.equal(ib.revoke_reason, "keyCompromise");
    assert.match(ib.revoked_by, /Partner/);
    // A liefert auch die Sperrliste der Zwischen-CA von B aus
    await waitFor(async () => (await fetch(`${a.base}/ca/crl/${sb.intermediate.serial}.crl`)).status === 200, { timeout: 30000, interval: 2000, what: "Sperrliste von B auf A" });
  } finally {
    await a.stop();
    await b.stop();
    if (prev === undefined) delete process.env.NODE_TLS_REJECT_UNAUTHORIZED;
    else process.env.NODE_TLS_REJECT_UNAUTHORIZED = prev;
  }
});
