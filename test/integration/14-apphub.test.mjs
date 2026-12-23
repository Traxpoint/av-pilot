// API-HUB: Betrieb als App im NETGEAR Align AppHub bzw. hinter einem Reverse-Proxy
// mit Pfad-Präfix (seit v1.61.0): Basis-Pfad, /health, align-app.json, Netzwerkmodus.
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, mkdtempSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { startApp, setupAdmin } from "../lib/harness.mjs";

const PREFIX = "/apps/av-pilot";
let app, alignDir;

before(async () => {
  alignDir = mkdtempSync(join(tmpdir(), "avpilot-align-"));
  app = await startApp({
    env: {
      APP_ID: "10021",
      APP_NAME: "av-pilot",
      ALIGN_HOST_DIR: alignDir,
      NETWORK_MODE: "bridge",
      WEB_ALLOW: "10.99.0.0/16",
    },
  });
});
after(async () => app && (await app.stop()));

const get = (path, headers = {}) => fetch(app.base + path, { headers, redirect: "manual" });
const meta = (html) => (html.match(/<meta name="avp-base" content="([^"]*)">/) || [])[1];

test("API-HUB-01 /health: 200 ohne Anmeldung, auch wenn WEB_ALLOW den Aufrufer sperrt", async () => {
  const r = await get("/health");
  assert.equal(r.status, 200);
  assert.deepEqual(await r.json(), { status: "ok" });
  assert.equal((await get(PREFIX + "/health")).status, 200, "auch unter dem Basis-Pfad");
  assert.equal((await get("/api/auth/status")).status, 403, "Rest bleibt durch WEB_ALLOW gesperrt");
});

test("API-HUB-02 Basis-Pfad: mit und ohne Präfix erreichbar, Umleitung auf Präfix/, Meta-Tag im HTML", async () => {
  // WEB_ALLOW für die übrigen Prüfungen aus: zweite Instanz ohne Sperre
  const app2 = await startApp({ env: { APP_ID: "10021", APP_NAME: "av-pilot", ALIGN_HOST_DIR: "/nicht/da" } });
  try {
    const g = (p, h = {}) => fetch(app2.base + p, { headers: h, redirect: "manual" });
    const red = await g(PREFIX + "?x=1");
    assert.equal(red.status, 308);
    assert.equal(red.headers.get("location"), PREFIX + "/?x=1");
    for (const p of [PREFIX + "/api/auth/status", "/api/auth/status", PREFIX + "/base.js", "/base.js"]) {
      assert.equal((await g(p)).status, 200, p);
    }
    assert.equal(meta(await (await g(PREFIX + "/")).text()), PREFIX, "Präfix aus APP_NAME");
    assert.equal(meta(await (await g("/")).text()), PREFIX, "auch ohne Präfix (Proxy schneidet ab)");
    assert.equal(meta(await (await g("/solo.html")).text()), PREFIX, "Terminal-Fenster");
    assert.equal(meta(await (await g("/", { "X-Forwarded-Prefix": "/proxy/avp/" })).text()), "/proxy/avp", "X-Forwarded-Prefix");
    assert.equal(meta(await (await g("/", { "X-Forwarded-Prefix": "/x\"><script>" })).text()), PREFIX, "ungültiger Präfix ignoriert");
    assert.equal((await g("/proxy/avp/api/auth/status", { "X-Forwarded-Prefix": "/proxy/avp" })).status, 200);
    // Zustand: Basis-Pfad, AppHub-Erkennung; TLS_MODE=off kommt hier vom Testgerüst
    const admin = await setupAdmin(app2);
    const st = await admin.get("/api/state");
    assert.equal(st.json.base_path, PREFIX);
    assert.equal(st.json.apphub, true);
  } finally {
    await app2.stop();
  }
});

test("API-HUB-03 align-app.json: Pflichtschlüssel APP_NAME, APP_ID, CREATED_AT und weitere Angaben", async () => {
  const j = JSON.parse(readFileSync(join(alignDir, "align-app.json"), "utf8"));
  assert.equal(j.APP_NAME, "av-pilot");
  assert.equal(j.APP_ID, "10021");
  assert.match(j.CREATED_AT, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z$/);
  assert.equal(j.WEB_PATH, PREFIX + "/");
  assert.equal(j.NETWORK_MODE, "bridge");
  assert.ok(j.APP_VERSION && j.BUILD_TIME, JSON.stringify(j));
});

test("API-HUB-05 align-app.json: FIRST_LOGIN nennt admin/password nur bis zum Passwortwechsel", async () => {
  const dir = mkdtempSync(join(tmpdir(), "avpilot-align-"));
  const app5 = await startApp({ env: { APP_ID: "10021", APP_NAME: "av-pilot", ALIGN_HOST_DIR: dir } });
  try {
    const read = () => JSON.parse(readFileSync(join(dir, "align-app.json"), "utf8"));
    assert.equal(read().FIRST_LOGIN, "admin / password (Passwortwechsel wird erzwungen)");
    await setupAdmin(app5); // erzwungener Passwortwechsel
    const j = read();
    assert.doesNotMatch(j.FIRST_LOGIN, /password/, JSON.stringify(j));
    assert.match(j.FIRST_LOGIN, /geändert/);
    assert.equal(j.APP_ID, "10021", "übrige Angaben bleiben");
  } finally {
    await app5.stop();
  }
});

test("API-HUB-04 Netzwerkmodus bridge: /api/state meldet ihn, Firmware-Dienste warnen", async () => {
  const app3 = await startApp({ env: { NETWORK_MODE: "bridge" } });
  try {
    const admin = await setupAdmin(app3);
    const st = await admin.get("/api/state");
    assert.equal(st.json.network_mode, "bridge");
    assert.equal(st.json.apphub, false);
    assert.equal(st.json.base_path, "");
    const fw = await admin.get("/api/firmware/servers");
    assert.equal(fw.status, 200, fw.text);
    assert.equal(fw.json.bridge_suspected, true);
  } finally {
    await app3.stop();
  }
});
