// SIM-*: Discovery und Überwachung gegen simulierte AV-Geräte (ohne Hardware).
// Voraussetzung: `sudo test/simulators/sim-net.sh up` (Netz-Namespaces, braucht root).
// Fehlen die Netze, werden die Tests übersprungen (AVTEST_REQUIRE_SIM=1 macht daraus Fehler).
import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { networkInterfaces } from "node:os";
import { startApp, setupAdmin } from "../lib/harness.mjs";
import { tcpOpen } from "../lib/sinks.mjs";

const ifs = networkInterfaces();
const haveNs = !!ifs.vh0 && !!ifs["br-sim"];
const haveWlan = !!ifs.wlan9 && !!ifs.lansim0;
const haveMore = !!ifs.xh0;
const haveVar = !!ifs.vh2;
const haveCustom = await tcpOpen("127.0.0.10", 7000);
function skipUnless(cond, what) {
  if (cond) return {};
  if (process.env.AVTEST_REQUIRE_SIM === "1") throw new Error(`${what} fehlt – sudo test/simulators/sim-net.sh up`);
  return { skip: `${what} läuft nicht (sudo test/simulators/sim-net.sh up)` };
}

let app, admin;
before(async () => {
  // lansim0 ist ein veth und zählt sonst als virtuell; so wird es wie ein LAN-Port behandelt
  app = await startApp({ env: { NETIF_KINDS: "lansim0=wired" } });
  admin = await setupAdmin(app);
});
after(async () => app && (await app.stop()));

const byHost = (r) => Object.fromEntries(r.json.hosts.map((h) => [h.host, h]));

describe("Lichtsteuerung (light_sim.py, Netz 10.77.0.0/24 an vh0)", skipUnless(haveNs, "Simulator-Netz"), () => {
  test("SIM-LIGHT-01 Art-Net-Node antwortet auf ArtPoll: Art-Net + RDM, Name, Ports", async () => {
    const r = await admin.post("/api/discovery/scan", { target: "10.77.0.0/29", interface: "vh0", av: false, platforms: false, light: true });
    assert.equal(r.status, 200, r.text);
    const n = byHost(r)["10.77.0.2"];
    assert.ok(n, "Art-Net-Node nicht gefunden");
    assert.deepEqual(n.standards, ["artnet", "rdm"]);
    assert.equal(n.light.artnet.short_name, "Truss-Node A");
    assert.equal(n.light.artnet.ports, 4);
    assert.equal(n.light.artnet.rdm, true);
  });

  test("SIM-LIGHT-02 sACN-Pult wird durch Mithören erkannt (Quelle, Universen)", async () => {
    const r = await admin.post("/api/discovery/scan", { target: "10.77.0.0/29", interface: "vh0", av: false, platforms: false, light: true });
    const p = byHost(r)["10.77.0.3"];
    assert.ok(p, "sACN-Quelle nicht gefunden");
    assert.deepEqual(p.standards, ["sacn"]);
    assert.equal(p.light.sacn_source, "Eos Ti Hauptpult");
    for (const u of [1, 2, 3, 7]) assert.ok(p.light.sacn_universes.includes(u), `Universe ${u} fehlt`);
  });

  test("SIM-LIGHT-03 Mit light=false bleibt die Lichtsteuerung unerkannt", async () => {
    const r = await admin.post("/api/discovery/scan", { target: "10.77.0.0/29", interface: "vh0", av: false, platforms: false, light: false });
    const h = byHost(r);
    assert.ok(!h["10.77.0.2"] || !h["10.77.0.2"].standards.includes("artnet"));
  });

  test("SIM-LIGHT-04 Übernommenes Licht-Gerät bekommt den Gerätetyp lighting", async () => {
    const r = await admin.post("/api/discovery/scan", { target: "10.77.0.0/29", interface: "vh0", av: false, platforms: false, light: true });
    const n = byHost(r)["10.77.0.2"];
    const d = await admin.post("/api/devices", { name: "Truss-Node A", host: n.host, evidence: n.evidence, lighting: n.standards });
    assert.equal(d.status, 200, d.text);
    assert.equal(d.json.kind_effective, "lighting");
  });
});

describe("Codecs und Steuerungen (platform_sim.py, Netz 10.78.0.0/24 an br-sim)", skipUnless(haveNs, "Simulator-Netz"), () => {
  let scan;
  before(async () => {
    scan = await admin.post("/api/discovery/scan", { target: "10.78.0.0/28", interface: "br-sim", ports: [22, 80], av: false, light: false, platforms: true });
    assert.equal(scan.status, 200, scan.text);
  });

  const expect = [
    ["10.78.0.2", "crestron", "DM-NVX-E30", "encoder", "SIM-PLAT-01 Crestron DM-NVX (Autodiscovery UDP 41794) als Encoder"],
    ["10.78.0.3", "crestron", "CP4 Cntrl Eng", "control", "SIM-PLAT-02 Crestron CP4 als Steuerung"],
    ["10.78.0.4", "amx", "N2312", "encoder", "SIM-PLAT-03 AMX SVSI-Encoder (getStatus TCP 50002, Modell aus der Seriennummer)"],
    ["10.78.0.5", "amx", "N2322", "decoder", "SIM-PLAT-04 AMX SVSI-Decoder"],
    ["10.78.0.6", "lightware", "UBEX-PRO20-HDMI-F110", "codec", "SIM-PLAT-05 Lightware UBEX (LW3 TCP 6107)"],
    ["10.78.0.7", "amx", "NX-2200", "control", "SIM-PLAT-06 AMX NX-2200 (Beacon UDP 9131)"],
  ];
  for (const [host, std, model, role, title] of expect) {
    test(title, () => {
      const h = byHost(scan)[host];
      assert.ok(h, `${host} nicht gefunden`);
      assert.ok(h.standards.includes(std), `${host}: ${h.standards}`);
      assert.equal(h.platform.model, model);
      assert.equal(h.platform.role, role);
    });
  }

  test("SIM-PLAT-07 Matrox anhand der MAC-Herstellerkennung (00:20:fc)", () => {
    const h = byHost(scan)["10.78.0.8"];
    assert.ok(h, "Matrox-Gerät nicht gefunden");
    assert.deepEqual(h.standards, ["matrox"]);
    assert.equal(h.mac, "00:20:fc:12:34:56");
  });

  test("SIM-PLAT-08 Überwachung über die Hersteller-API (api_ok) für Lightware und SVSI", async () => {
    for (const host of ["10.78.0.6", "10.78.0.4"]) {
      const h = byHost(scan)[host];
      const d = await admin.post("/api/devices", { name: "API " + host, host, interface: "br-sim", evidence: h.evidence, platform: h.platform });
      assert.equal(d.status, 200, d.text);
      const p = await admin.post(`/api/devices/${d.json.id}/poll`, {});
      assert.equal(p.json.status.api_ok, true, `${host}: ${JSON.stringify(p.json.status)}`);
      assert.equal(p.json.status.state, "up");
    }
  });

  test("SIM-PLAT-09 Steuerung bekommt den Gerätetyp control", async () => {
    const h = byHost(scan)["10.78.0.3"];
    const d = await admin.post("/api/devices", { name: "CP4", host: h.host, evidence: h.evidence, platform: h.platform });
    assert.equal(d.json.kind_effective, "control");
  });
});

describe("Weitere Standards (more_sim.py, Netz 10.81.0.0/24 an xh0)", skipUnless(haveMore, "Simulator-Netz xh0"), () => {
  let scan;
  before(async () => {
    scan = await admin.post("/api/discovery/scan", { target: "10.81.0.0/28", interface: "xh0", ports: [22, 80], av: false, light: false, platforms: true, more: true });
    assert.equal(scan.status, 200, scan.text);
  });
  const host = (ip) => {
    const h = byHost(scan)[ip];
    assert.ok(h, `${ip} nicht gefunden`);
    return h;
  };

  test("SIM-MORE-01 PJLink-Projektor: Name, Hersteller, Modell (TCP 4352) und UPnP-Beschreibung", () => {
    const h = host("10.81.0.2");
    assert.ok(h.standards.includes("pjlink") && h.standards.includes("ssdp"), `${h.standards}`);
    assert.equal(h.platform.make, "EPSON");
    assert.equal(h.platform.model, "EB-L1500U");
    assert.equal(h.platform.name, "Beamer Saal");
    assert.ok(h.more.some((m) => m.tag === "PJLink" && /Klasse 2/.test(m.text)), JSON.stringify(h.more));
    assert.ok(h.variants.some((v) => v.standard === "pjlink" && v.label === "Class 2"), JSON.stringify(h.variants));
  });

  test("SIM-MORE-02 PTZ-Kamera: VISCA (UDP 52381) und ONVIF (WS-Discovery) mit Modell aus den Scopes", () => {
    const h = host("10.81.0.3");
    assert.ok(h.standards.includes("visca") && h.standards.includes("onvif"), `${h.standards}`);
    assert.equal(h.platform.make, "Sony");
    assert.equal(h.platform.name, "Kamera Buehne");
    assert.equal(h.platform.model, "SRG-X400");
    const onvif = h.variants.filter((v) => v.standard === "onvif").map((v) => v.label);
    assert.ok(onvif.some((l) => l.startsWith("Profil S")) && onvif.some((l) => l.startsWith("Profil T")), JSON.stringify(h.variants));
  });

  test("SIM-MORE-03 Audio-Pult: Ember+ (TCP 9000) und PTP-Grandmaster (Announce)", () => {
    const h = host("10.81.0.4");
    assert.ok(h.standards.includes("emberplus") && h.standards.includes("ptp"), `${h.standards}`);
    assert.ok(h.more.some((m) => m.tag === "PTP" && m.text.startsWith("Grandmaster")), JSON.stringify(h.more));
  });

  test("SIM-MORE-04 KNX-Router (Search UDP 3671): Name, MAC, Individualadresse", () => {
    const h = host("10.81.0.5");
    assert.deepEqual(h.standards, ["knx"]);
    assert.equal(h.platform.name, "KNX IP Router Saal");
    assert.equal(h.platform.mac, "00:24:6d:01:02:03");
    assert.ok(h.more.some((m) => /1\.1\.5/.test(m.text)), JSON.stringify(h.more));
    assert.ok(h.variants.some((v) => v.standard === "knx" && v.label === "Tunneling (v1)"), JSON.stringify(h.variants));
  });

  test("SIM-MORE-05 PosiStageNet-Server (UDP 56565) mit Systemname", () => {
    const h = host("10.81.0.6");
    assert.deepEqual(h.standards, ["psn"]);
    assert.equal(h.platform.name, "Stage Tracker");
  });

  test("SIM-MORE-06 SVSI-Discovery-Paket (UDP 50019): Decoder mit Modell aus der Seriennummer", () => {
    const h = host("10.81.0.7");
    assert.ok(h.standards.includes("amx"), JSON.stringify(h));
    assert.equal(h.platform.model, "N2312");
    assert.equal(h.platform.role, "decoder");
  });

  test("SIM-MORE-07 Mit more=false bleiben die weiteren Standards unerkannt", async () => {
    const r = await admin.post("/api/discovery/scan", { target: "10.81.0.0/28", interface: "xh0", ports: [22], av: false, light: false, platforms: false, more: false });
    for (const h of r.json.hosts) assert.ok(!h.standards.some((s) => ["pjlink", "visca", "onvif", "knx", "psn", "ptp", "emberplus"].includes(s)), `${h.host}: ${h.standards}`);
  });

  test("SIM-MORE-08 Übernommene Kamera bekommt den Gerätetyp video, KNX den Typ control", async () => {
    for (const [ip, kind] of [["10.81.0.3", "video"], ["10.81.0.5", "control"]]) {
      const h = host(ip);
      const d = await admin.post("/api/devices", { name: "More " + ip, host: ip, evidence: h.evidence, platform: h.platform });
      assert.equal(d.status, 200, d.text);
      assert.equal(d.json.kind_effective, kind);
    }
  });
});

describe("Versionen und Varianten (variant_sim.py, Netz 10.82.0.0/24 an vh2)", skipUnless(haveVar, "Simulator-Netz vh2"), () => {
  let scan;
  before(async () => {
    scan = await admin.post("/api/discovery/scan", { target: "10.82.0.0/28", interface: "vh2", ports: [22, 5960], av: true, light: true, platforms: false, more: true });
    assert.equal(scan.status, 200, scan.text);
  });
  const labels = (ip, std) => {
    const h = byHost(scan)[ip];
    assert.ok(h, `${ip} nicht gefunden`);
    assert.ok(h.standards.includes(std), `${ip}: ${h.standards}`);
    return (h.variants || []).filter((v) => v.standard === std).map((v) => v.label);
  };
  const has = (list, l) => assert.ok(list.includes(l), `${l} fehlt in ${JSON.stringify(list)}`);

  test("SIM-VAR-01 NDI-Kamera: NDI|HX3 aus dem mDNS-Namen, Discovery Server an TCP 5959", () => {
    const l = labels("10.82.0.2", "ndi");
    has(l, "NDI|HX3");
    has(l, "NDI Discovery Server");
  });

  test("SIM-VAR-02 NDI-Bridge-PC: NDI Bridge an TCP 5990", () => {
    has(labels("10.82.0.3", "ndi"), "NDI Bridge");
  });

  test("SIM-VAR-03 Dante-Gerät: AES67-Modus (SAP), Plattform Brooklyn II und Firmware aus mDNS-TXT", () => {
    const l = labels("10.82.0.4", "dante");
    has(l, "AES67-Modus aktiv");
    has(l, "Brooklyn II");
    has(l, "Firmware 4.2.6.7");
  });

  test("SIM-VAR-04 NMOS-Node: IS-04-Versionen, IS-05/IS-07 aus den Controls, ST 2110-20/-30 aus den Flows", () => {
    const l = labels("10.82.0.5", "nmos");
    has(l, "IS-04 v1.2–v1.3");
    assert.ok(!l.includes("IS-04 v1.0–v1.3"), "mDNS-Versionsliste neben der Node-API");
    has(l, "IS-05 v1.1");
    has(l, "IS-07 v1.0");
    assert.ok(!l.includes("IS-05"), "doppelte IS-05-Angabe ohne Version");
    const st = labels("10.82.0.5", "st2110");
    has(st, "ST 2110-20 (Video unkomprimiert)");
    has(st, "ST 2110-30 (Audio PCM)");
  });

  test("SIM-VAR-05 Art-Net-Node: Art-Net 4 aus Status2 der ArtPollReply", () => {
    has(labels("10.82.0.6", "artnet"), "Art-Net 4");
  });

  test("SIM-VAR-06 PTP-Leader: Profil SMPTE ST 2059-2 (Domain 127) und PTPv2.1", () => {
    const l = labels("10.82.0.7", "ptp");
    has(l, "SMPTE ST 2059-2");
    has(l, "PTPv2.1 (IEEE 1588-2019)");
  });

  test("SIM-VAR-07 Übernommenes Gerät behält die Varianten, neue Erkennung ersetzt sie je Standard", async () => {
    const h = byHost(scan)["10.82.0.2"];
    const d = await admin.post("/api/devices", { name: "NDI Cam", host: h.host, evidence: h.evidence, variants: h.variants });
    assert.equal(d.status, 200, d.text);
    assert.ok(d.json.variants.some((v) => v.label === "NDI|HX3"), JSON.stringify(d.json.variants));
    const u = await admin.put(`/api/devices/${d.json.id}`, { variants: [{ standard: "ndi", label: "NDI 6", source: "Test" }] });
    assert.equal(u.status, 200, u.text);
    const labels2 = u.json.variants.map((v) => v.label);
    assert.deepEqual(labels2, ["NDI 6"]);
  });
});

describe("Eigener AV-Standard (custom_sim.py auf 127.0.0.10)", skipUnless(haveCustom, "custom_sim.py"), () => {
  const std = { name: "VideoWall X", description: "Testgerät", icon: "", color: "", kind: "", enabled: true, match_all: true, tcp_ports: [7000], mdns_services: [], mac_ouis: [], keywords: ["videowall-x"], sys_object_ids: [], http: [{ port: 8081, tls: false, path: "/api/info", marker: "VideoWall X" }] };

  test("SIM-CUSTOM-01 Standard testen: Port, Banner-Stichwort und HTTP-Kennung treffen zu", async () => {
    const r = await admin.post("/api/av/custom/test", { standard: std, host: "127.0.0.10" });
    assert.equal(r.status, 200, r.text);
    assert.equal(r.json.match, true, JSON.stringify(r.json));
    assert.ok(r.json.evidence.length >= 3, JSON.stringify(r.json.evidence));
  });

  test("SIM-CUSTOM-02 Alle Merkmalsarten nötig: ein falsches Merkmal verhindert die Erkennung", async () => {
    const r = await admin.post("/api/av/custom/test", { standard: { ...std, http: [{ port: 8081, tls: false, path: "/api/info", marker: "Anderes Produkt" }] }, host: "127.0.0.10" });
    assert.equal(r.json.match, false, JSON.stringify(r.json));
  });

  test("SIM-CUSTOM-03 Gespeicherter Standard wird bei der Discovery erkannt (c_<id>)", async () => {
    const c = await admin.post("/api/av/custom", std);
    assert.equal(c.status, 200, c.text);
    const r = await admin.post("/api/discovery/scan", { target: "127.0.0.10", av: false, light: false, platforms: false, custom: true });
    const h = byHost(r)["127.0.0.10"];
    assert.ok(h, r.text.slice(0, 300));
    assert.ok(h.standards.includes("c_" + c.json.id), `${h.standards}`);
  });
});

describe("LAN und WLAN (wlan_sim.py, LAN 10.80.0.0/24 an lansim0, WLAN 10.79.0.0/24 an wlan9)", skipUnless(haveWlan, "LAN/WLAN-Simulator"), () => {
  test("SIM-WLAN-01 Schnittstellen werden als LAN bzw. WLAN eingeordnet (auch per NETIF_KINDS)", async () => {
    const r = await admin.get("/api/netifs");
    const by = Object.fromEntries(r.json.map((n) => [n.name, n.kind]));
    assert.equal(by.wlan9, "wireless");
    assert.equal(by.lansim0, "wired");
  });

  test("SIM-WLAN-02 Ein Scan über LAN- und WLAN-Netz zugleich findet alle Geräte mit NDI per mDNS", async () => {
    const r = await admin.post("/api/discovery/scan", { target: "10.80.0.0/29,10.79.0.0/29", ports: [22, 5960], light: false, platforms: false });
    assert.equal(r.status, 200, r.text);
    const h = byHost(r);
    for (const ip of ["10.80.0.2", "10.80.0.3", "10.79.0.2", "10.79.0.3", "10.79.0.4"]) {
      assert.ok(h[ip], `${ip} nicht gefunden`);
      assert.ok(h[ip].standards.includes("ndi"), `${ip}: ${h[ip].standards}`);
    }
  });

  test("SIM-WLAN-03 Jedes Ergebnis nennt die Schnittstelle, über die es erreichbar ist (via)", async () => {
    const r = await admin.post("/api/discovery/scan", { target: "10.80.0.0/29,10.79.0.0/29", ports: [22, 5960], light: false, platforms: false });
    const h = byHost(r);
    assert.deepEqual(h["10.79.0.2"].via, { kind: "wireless", name: "wlan9" });
    assert.deepEqual(h["10.80.0.2"].via, { kind: "wired", name: "lansim0" });
  });

  test("SIM-WLAN-04 Mehrere Zielangaben: Grenzen (max. 16 Angaben) werden geprüft", async () => {
    const many = Array.from({ length: 17 }, (_, i) => `10.79.0.${i + 1}`).join(",");
    const r = await admin.post("/api/discovery/scan", { target: many });
    assert.equal(r.status, 400, r.text);
  });
});
