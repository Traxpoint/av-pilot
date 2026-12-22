// API-DEMO-04: Alle Demo-Szenarien nacheinander laden, während die Oberfläche laufend
// liest – mit nur einem Tokio-Worker (wie auf dem Align Controller mit CPU-Kontingent).
// Die App darf dabei nie hängen bleiben: /health antwortet immer schnell, und jede
// Lese-Anfrage kommt in angemessener Zeit zurück (Regression: Sperren-Verklemmung bzw.
// Datenbank-Sperre über die ganze Ladezeit in v1.70.0 auf dem Align).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { startApp, setupAdmin } from "../lib/harness.mjs";

let app, admin;

before(async () => {
  app = await startApp({ env: { TOKIO_WORKER_THREADS: "1" } });
  admin = await setupAdmin(app);
});
after(async () => app && (await app.stop()));

async function timed(path, headers, limitMs) {
  const t0 = Date.now();
  const ctl = new AbortController();
  const to = setTimeout(() => ctl.abort(), limitMs);
  try {
    const r = await fetch(app.base + path, { headers, signal: ctl.signal });
    await r.arrayBuffer();
    return { ms: Date.now() - t0, status: r.status };
  } catch (e) {
    return { ms: Date.now() - t0, status: 0, error: String(e) };
  } finally {
    clearTimeout(to);
  }
}

test("API-DEMO-04 Alle Szenarien laden mit 1 Worker und parallelen Lese-Anfragen: App bleibt erreichbar", { timeout: 600_000 }, async () => {
  const list = (await admin.get("/api/demo")).json;
  const ids = (list.scenarios || list).map((s) => s.id);
  assert.ok(ids.length >= 5, JSON.stringify(list).slice(0, 200));
  const headers = { authorization: "Bearer " + admin.token };
  let running = true;
  const worst = {};
  const failures = [];
  const reader = async (path, limit) => {
    while (running) {
      const r = await timed(path, path === "/health" ? {} : headers, limit);
      worst[path] = Math.max(worst[path] || 0, r.ms);
      if (r.status === 0) failures.push(`${path}: ${r.error} nach ${r.ms} ms`);
      await new Promise((res) => setTimeout(res, 200));
    }
  };
  const readers = [
    reader("/health", 3000),
    reader("/api/devices", 15000),
    reader("/api/alerts/summary", 15000),
    reader("/api/monitoring", 15000),
  ];
  try {
    for (const id of ids) {
      const r = await admin.post(`/api/demo/${id}/load`, { days: 2 });
      assert.equal(r.status, 200, `${id}: ${r.text}`);
    }
  } finally {
    running = false;
    await Promise.all(readers);
  }
  assert.deepEqual(failures, [], `Anfragen hingen: ${JSON.stringify(worst)}`);
  const devs = (await admin.get("/api/devices")).json;
  assert.ok((devs.devices || devs).length >= 300, "alle Demo-Geräte geladen");
  const h = await timed("/health", {}, 2000);
  assert.equal(h.status, 200);
  console.log("längste Antwortzeiten (ms):", JSON.stringify(worst));
});
