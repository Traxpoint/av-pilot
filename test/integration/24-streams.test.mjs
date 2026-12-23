// API-STREAM: Streams je Gerät ansehen (VLC über den Player-Helfer) und Player-Helfer als ZIP (seit v1.84.0).
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import http from "node:http";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, writeFileSync, chmodSync, readFileSync, existsSync, statSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { startApp, setupAdmin, createUser, waitFor, hasCmd } from "../lib/harness.mjs";

const DENIED = [401, 403];
const AES67 = "v=0\no=- 1 1 IN IP4 127.0.0.1\ns=Stage L/R\nc=IN IP4 239.69.1.1/32\nt=0 0\nm=audio 5004 RTP/AVP 96\na=rtpmap:96 L24/48000/2";
const ST2110 = "v=0\no=- 2 1 IN IP4 127.0.0.1\ns=Cam 1 Video\nt=0 0\nm=video 5000 RTP/AVP 96\na=rtpmap:96 raw/90000";
let app, admin, viewer, mock, mockPort;

// Gegenstelle: NMOS-Node-API (IS-04 v1.3) und ONVIF (Device + Media) auf einem Port
function startMock() {
  return new Promise((resolve) => {
    const srv = http.createServer((req, res) => {
      let body = "";
      req.on("data", (d) => (body += d));
      req.on("end", () => {
        const port = srv.address().port;
        const json = (o) => { res.writeHead(200, { "content-type": "application/json" }); res.end(JSON.stringify(o)); };
        const soap = (x) => {
          res.writeHead(200, { "content-type": "application/soap+xml" });
          res.end(`<?xml version="1.0"?><env:Envelope xmlns:env="http://www.w3.org/2003/05/soap-envelope"><env:Body>${x}</env:Body></env:Envelope>`);
        };
        if (req.url === "/x-nmos/node/") return json(["v1.2/", "v1.3/"]);
        if (req.url === "/x-nmos/node/v1.3/senders/") {
          return json([
            { id: "s1", label: "Stage L/R", transport: "urn:x-nmos:transport:rtp.mcast", manifest_href: `http://127.0.0.1:${port}/sdp/s1.sdp` },
            { id: "s2", label: "Cam 1 Video", manifest_href: `http://127.0.0.1:${port}/sdp/s2.sdp` },
            { id: "s3", label: "Fremd", manifest_href: "http://192.0.2.1/x.sdp" },
          ]);
        }
        if (req.url === "/sdp/s1.sdp") { res.writeHead(200, { "content-type": "application/sdp" }); return res.end(AES67.replace(/\n/g, "\r\n")); }
        if (req.url === "/sdp/s2.sdp") { res.writeHead(200, { "content-type": "application/sdp" }); return res.end(ST2110); }
        if (req.url === "/onvif/device_service" && body.includes("GetCapabilities")) {
          if (!body.includes("PasswordDigest") || !body.includes("<Username>kamera</Username>")) { res.writeHead(400); return res.end(); }
          return soap(`<tds:GetCapabilitiesResponse><tds:Capabilities><tt:Media><tt:XAddr>http://127.0.0.1:${port}/onvif/Media</tt:XAddr></tt:Media></tds:Capabilities></tds:GetCapabilitiesResponse>`);
        }
        if (req.url === "/onvif/Media" && body.includes("GetProfiles")) {
          return soap(`<trt:GetProfilesResponse><trt:Profiles token="prof1" fixed="true"><tt:Name>Main</tt:Name></trt:Profiles><trt:Profiles token="prof2"><tt:Name>Sub</tt:Name></trt:Profiles></trt:GetProfilesResponse>`);
        }
        if (req.url === "/onvif/Media" && body.includes("GetStreamUri")) {
          const tok = /<ProfileToken>([^<]+)</.exec(body)[1];
          return soap(`<trt:GetStreamUriResponse><trt:MediaUri><tt:Uri>rtsp://kamera:geheim@127.0.0.1:554/${tok}?a=1&amp;b=2</tt:Uri></trt:MediaUri></trt:GetStreamUriResponse>`);
        }
        res.writeHead(404);
        res.end();
      });
    });
    srv.listen(0, "127.0.0.1", () => resolve(srv));
  });
}

before(async () => {
  app = await startApp();
  admin = await setupAdmin(app);
  viewer = await createUser(admin, "betrachter", "Betrachter-2026");
  mock = await startMock();
  mockPort = mock.address().port;
});
after(async () => {
  if (mock) mock.close();
  if (app) await app.stop();
});

const devId = (r) => r.json.id || (r.json.device && r.json.device.id);
const newDevice = async (body) => {
  const r = await admin.post("/api/devices", body);
  assert.equal(r.status, 200, r.text);
  return devId(r);
};
const decodePlay = (link) => Buffer.from(link.replace(/^avpilot-play:/, ""), "base64url").toString("utf8");

test("API-STREAM-01 Streams eintragen, prüfen, entfernen: nur Admins ändern, alle sehen und spielen ab", async () => {
  const d = { id: await newDevice({ name: "Encoder", host: "127.0.0.1" }) };
  const base = `/api/devices/${d.id}/streams`;
  const empty = await viewer.get(base);
  assert.equal(empty.status, 200);
  assert.deepEqual(empty.json.streams, []);
  assert.equal(empty.json.admin, false);
  assert.ok(DENIED.includes((await viewer.post(base, { url: "rtsp://10.0.0.5/s" })).status), "Betrachter legt an");
  for (const url of ["file:///etc/passwd", "smb://x/y", "rtsp://u:p@10.0.0.5/s", "rtsp://a b/c", "--extraintf=lua", "javascript:alert(1)"]) {
    assert.equal((await admin.post(base, { url })).status, 400, url);
  }
  assert.equal((await admin.post(base, { sdp: "hello" })).status, 400, "kein SDP");
  assert.equal((await admin.post(base, { url: "rtsp://a/b", sdp: AES67 })).status, 400, "beides");
  const a = await admin.post(base, { name: "Kamera Saal", url: "RTSP://10.0.0.5:554/stream1" });
  assert.equal(a.status, 200, a.text);
  const b = await admin.post(base, { name: "", sdp: AES67 });
  assert.equal(b.status, 200, b.text);
  const c = await admin.post(base, { name: "2110", sdp: ST2110 });
  const list = (await viewer.get(base)).json.streams;
  assert.deepEqual(list.map((s) => [s.name, s.source, s.playable.vlc]), [["Kamera Saal", "manual", "yes"], ["Stage L/R", "manual", "yes"], ["2110", "manual", "no"]]);
  assert.equal(list[0].url, "rtsp://10.0.0.5:554/stream1");
  assert.equal(decodePlay(list[0].play), "AVP1\nurl\nKamera Saal\nrtsp://10.0.0.5:554/stream1");
  assert.ok(decodePlay(list[1].play).startsWith("AVP1\nsdp\nStage L/R\nv=0\n"));
  assert.equal(list[2].play, null, "ST 2110-20 nicht für VLC");
  assert.equal(list[2].playable.why, "uncompressed");
  // Geräteliste: nur Anzahl, keine SDP-Texte
  const dev = (await viewer.get("/api/devices")).json.devices.find((x) => x.id === d.id);
  assert.equal(dev.stream_count, 3);
  assert.equal(dev.streams, undefined);
  // Datei-Ausweg ohne Helfer: .m3u bzw. .sdp
  const m3u = await fetch(app.base + `${base}/${list[0].id}/file`, { headers: { authorization: "Bearer " + viewer.token } });
  assert.equal(m3u.headers.get("content-type"), "audio/x-mpegurl");
  assert.match(m3u.headers.get("content-disposition"), /attachment; filename="Kamera_Saal\.m3u"/);
  assert.equal(await m3u.text(), "#EXTM3U\r\n#EXTINF:-1,Kamera Saal\r\nrtsp://10.0.0.5:554/stream1\r\n");
  const sdp = await fetch(app.base + `${base}/${list[1].id}/file`, { headers: { authorization: "Bearer " + viewer.token } });
  assert.equal(sdp.headers.get("content-type"), "application/sdp");
  assert.ok((await sdp.text()).startsWith("v=0\r\no=- 1 1"));
  assert.equal((await fetch(app.base + `${base}/${list[0].id}/file`)).status, 401, "ohne Anmeldung");
  // Entfernen
  assert.ok(DENIED.includes((await viewer.del(`${base}/${c.json.streams[2].id}`)).status));
  const del = await admin.del(`${base}/${c.json.streams[2].id}`);
  assert.equal(del.status, 200);
  assert.equal(del.json.streams.length, 2);
  assert.equal((await admin.del(`${base}/nichtda`)).status, 404);
  assert.equal((await admin.get("/api/devices/nichtda/streams")).status, 404);
});

test("API-STREAM-02 SAP-Ankündigungen aus der Discovery werden zu Streams", async () => {
  const id = await newDevice({ name: "Stagebox", host: "10.9.9.9", sap_sessions: ["Stage L/R"], sap_sdp: [AES67, "kaputt"] });
  let s = (await admin.get(`/api/devices/${id}/streams`)).json.streams;
  assert.deepEqual(s.map((x) => [x.name, x.source, x.playable.format]), [["Stage L/R", "sap", "SDP · L24"]]);
  // erneute Übernahme aktualisiert dieselbe Sitzung statt sie zu verdoppeln
  const u = await admin.call("PUT", `/api/devices/${id}`, { sap_sdp: [AES67.replace("5004", "5006")] });
  assert.equal(u.status, 200, u.text);
  s = (await admin.get(`/api/devices/${id}/streams`)).json.streams;
  assert.equal(s.length, 1);
  assert.match(s[0].sdp, /m=audio 5006/);
});

test("API-STREAM-03 Am Gerät suchen: NMOS-Sender mit SDP und ONVIF-Profile mit RTSP (ohne Zugangsdaten)", async () => {
  const id = await newDevice({
    name: "Kamera + Node", host: "127.0.0.1", services: [{ port: mockPort }],
    access: { username: "kamera" }, login_password: "geheim",
  });
  assert.ok(DENIED.includes((await viewer.post(`/api/devices/${id}/streams/scan`)).status));
  const sc = await admin.post(`/api/devices/${id}/streams/scan`);
  assert.equal(sc.status, 200, sc.text);
  assert.deepEqual(sc.json.found, { nmos: 2, onvif: 2, ndi: 0 });
  const s = sc.json.streams;
  assert.deepEqual(s.map((x) => [x.name, x.source, x.playable.vlc]), [
    ["Stage L/R", "nmos", "yes"], ["Cam 1 Video", "nmos", "no"], ["Main", "onvif", "yes"], ["Sub", "onvif", "yes"],
  ]);
  assert.equal(s[2].url, "rtsp://127.0.0.1:554/prof1?a=1&b=2", "Zugangsdaten entfernt");
  assert.ok(!JSON.stringify(s).includes("geheim"));
  // zweite Suche ersetzt, verdoppelt nicht; IDs bleiben
  const again = await admin.post(`/api/devices/${id}/streams/scan`);
  assert.deepEqual(again.json.streams.map((x) => x.id), s.map((x) => x.id));
});

test("API-STREAM-04 Player-Helfer als ZIP je System: entpackbar, Installer ausführbar", async () => {
  assert.equal((await fetch(app.base + "/api/player-helper/linux")).status, 401, "ohne Anmeldung");
  assert.equal((await viewer.get("/api/player-helper/android")).status, 404);
  const dir = mkdtempSync(join(tmpdir(), "avp-helper-"));
  const files = {
    linux: ["install.sh", "uninstall.sh", "avpilot-play.sh", "LIESMICH-README.txt"],
    macos: ["Install AV Pilot Player.command", "Uninstall AV Pilot Player.command", "avpilot-play.sh", "LIESMICH-README.txt"],
    windows: ["Install AV Pilot Player.cmd", "Uninstall AV Pilot Player.cmd", "avpilot-play.ps1", "LIESMICH-README.txt"],
  };
  for (const os of ["linux", "macos", "windows"]) {
    const r = await fetch(app.base + `/api/player-helper/${os}`, { headers: { authorization: "Bearer " + viewer.token } });
    assert.equal(r.status, 200);
    assert.equal(r.headers.get("content-type"), "application/zip");
    assert.match(r.headers.get("content-disposition"), new RegExp(`filename="AV-Pilot-Player-${os}\\.zip"`));
    const zip = join(dir, `${os}.zip`);
    writeFileSync(zip, Buffer.from(await r.arrayBuffer()));
    if (!hasCmd("unzip")) continue;
    execFileSync("unzip", ["-q", "-o", zip, "-d", dir]);
    const top = join(dir, `AV-Pilot-Player-${os}`);
    for (const f of files[os]) {
      assert.ok(existsSync(join(top, f)), `${os}: ${f}`);
      const exec = (statSync(join(top, f)).mode & 0o111) !== 0;
      assert.equal(exec, /\.(sh|command)$/.test(f), `${os}: ${f} ausführbar`);
    }
  }
  if (hasCmd("unzip")) {
    const cmd = readFileSync(join(dir, "AV-Pilot-Player-windows", "Install AV Pilot Player.cmd"), "utf8");
    assert.ok(cmd.includes("\r\n") && !cmd.replace(/\r\n/g, "").includes("\n"), "CRLF in .cmd");
    assert.equal(readFileSync(join(dir, "AV-Pilot-Player-windows", "avpilot-play.ps1"))[0], 0xef, "BOM in .ps1");
  }
});

test("API-STREAM-05 Linux-Helfer: installieren, Stream an VLC übergeben, Unzulässiges ablehnen", { skip: !hasCmd("unzip") || process.platform !== "linux" }, async () => {
  const r = await fetch(app.base + "/api/player-helper/linux", { headers: { authorization: "Bearer " + viewer.token } });
  const dir = mkdtempSync(join(tmpdir(), "avp-linux-"));
  writeFileSync(join(dir, "h.zip"), Buffer.from(await r.arrayBuffer()));
  execFileSync("unzip", ["-q", join(dir, "h.zip"), "-d", dir]);
  const home = join(dir, "home");
  const bin = join(dir, "bin");
  mkdirSync(home);
  mkdirSync(bin);
  // Ersatz für VLC und xdg-mime: schreiben ihre Argumente in Dateien
  writeFileSync(join(bin, "vlc"), '#!/bin/sh\nfor a; do last=$a; done\nprintf "%s\\n" "$@" > "$HOME/vlc-args"\n[ -f "$last" ] && cp "$last" "$HOME/got.sdp"\nexit 0\n');
  writeFileSync(join(bin, "xdg-mime"), '#!/bin/sh\necho "$@" > "$HOME/xdg-mime"\n');
  chmodSync(join(bin, "vlc"), 0o755);
  chmodSync(join(bin, "xdg-mime"), 0o755);
  const env = { HOME: home, PATH: `${bin}:/usr/bin:/bin`, LANG: "C", XDG_DATA_HOME: join(home, ".local/share") };
  const inst = spawnSync("sh", [join(dir, "AV-Pilot-Player-linux", "install.sh"), "--yes"], { env, encoding: "utf8" });
  assert.equal(inst.status, 0, inst.stdout + inst.stderr);
  const handler = join(home, ".local/share/av-pilot-player/avpilot-play");
  assert.ok(existsSync(handler));
  const desktop = readFileSync(join(home, ".local/share/applications/avpilot-play.desktop"), "utf8");
  assert.match(desktop, /MimeType=x-scheme-handler\/avpilot-play;/);
  assert.match(desktop, new RegExp(`Exec=${handler.replace(/[/.]/g, "\\$&")} %u`));
  assert.equal(readFileSync(join(home, "xdg-mime"), "utf8").trim(), "default avpilot-play.desktop x-scheme-handler/avpilot-play");
  assert.match(inst.stdout, /Player: vlc:/);
  // Links genau so, wie die App sie liefert
  const d = { id: await newDevice({ name: "Wiedergabe", host: "10.1.1.1" }) };
  await admin.post(`/api/devices/${d.id}/streams`, { name: "Kamera Saal", url: "srt://10.1.1.1:9000?mode=caller" });
  await admin.post(`/api/devices/${d.id}/streams`, { name: "Bühne", sdp: AES67 });
  const [u, s] = (await viewer.get(`/api/devices/${d.id}/streams`)).json.streams;
  spawnSync(handler, [u.play], { env });
  await waitFor(() => existsSync(join(home, "vlc-args")), { what: "VLC-Aufruf" });
  assert.deepEqual(readFileSync(join(home, "vlc-args"), "utf8").trim().split("\n"), ["--no-one-instance", "--meta-title=Kamera Saal", "srt://10.1.1.1:9000?mode=caller"]);
  spawnSync(handler, [s.play], { env });
  await waitFor(() => existsSync(join(home, "got.sdp")), { what: "SDP an VLC" });
  assert.equal(readFileSync(join(home, "got.sdp"), "utf8").trim(), AES67);
  assert.match(readFileSync(join(home, "vlc-args"), "utf8"), /--meta-title=Bühne/);
  // Unzulässiges lehnt der Helfer ab (Exit 2), ohne VLC zu starten
  const enc = (t) => "avpilot-play:" + Buffer.from(t).toString("base64url");
  for (const bad of [enc("AVP1\nurl\nx\nfile:///etc/passwd"), enc("AVP1\nurl\nx\n--extraintf=lua"), enc("AVP1\nsdp\nx\nhello"), enc("AVP2\nurl\nx\nrtsp://a/b"), "avpilot-play:abc$(id)", "https://x"]) {
    const p = spawnSync(handler, [bad], { env, encoding: "utf8" });
    assert.equal(p.status, 2, bad);
  }
  const un = spawnSync("sh", [join(dir, "AV-Pilot-Player-linux", "uninstall.sh")], { env, encoding: "utf8" });
  assert.equal(un.status, 0, un.stderr);
  assert.ok(!existsSync(handler) && !existsSync(join(home, ".local/share/applications/avpilot-play.desktop")));
});
