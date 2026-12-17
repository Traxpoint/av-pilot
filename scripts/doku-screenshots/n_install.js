// Schaubilder für die Anleitung „AV Pilot unter Linux installieren“
// (static/help/<sprache>/inst-*.png: Dateiwahl, Linux-Pakete, Docker). Keine laufende App nötig: Bilder aus HTML.
// Aufruf: node n_install.js de|en|fr|it|pl|es|cs|da|sv|fi|nl   danach: python3 optimize.py static/help/<sprache> 1200
const path = require('path');
const { launch, mark, unmark } = require('./lib');
const lang = process.argv[2] || 'de';
const OUT = path.resolve(__dirname, '../../static/help', lang) + '/';
require('fs').mkdirSync(OUT, { recursive: true });
const V = '1.62.0';

const T = {
  de: {
    choose: 'Welche Datei für welches System?', chooseSub: 'Assets jedes Releases auf GitHub · Beispiel Version ' + V,
    os: 'System', file: 'Datei', how: 'So geht es',
    rows: [
      ['Docker (auch Windows, macOS)', `ghcr.io/traxpoint/av-pilot:${V}`, 'docker run … (offline: …-app.zip, docker load)'],
      ['NETGEAR Align Controller', '–', 'nur über den NETGEAR Align AppHub'],
      ['Debian, Ubuntu', `av-pilot_${V}-1_amd64.deb`, 'sudo apt install ./…deb → Dienst läuft'],
      ['Red Hat, Rocky, Alma, Fedora', `av-pilot-${V}-1.x86_64.rpm`, 'sudo dnf install ./…rpm → Dienst läuft'],
      ['andere Linux (x86_64)', `av-pilot-${V}-linux-x86_64.tar.gz`, 'entpacken, ./av-pilot-starten.sh'],
    ],
    docker: 'Docker (Container-Image)', dockerSub: 'ghcr.io/traxpoint/av-pilot · linux/amd64 · signiert mit cosign',
    drows: [
      ['docker run -d --name av-pilot -p 8080:8080 -v avpilot-data:/data ghcr.io/traxpoint/av-pilot:' + V, 'starten (Discovery mit Multicast: --network host)'],
      ['docker load -i av-pilot-' + V + '.app', 'ohne Registry-Zugang: Image aus der ZIP laden'],
      ['cosign verify --key cosign.pub … ghcr.io/traxpoint/av-pilot@sha256:<Digest>', 'Signatur prüfen (Digest aus …-image.txt)'],
      ['BASE_PATH=/av-pilot  ·  GET /health', 'hinter Reverse Proxy · Lebendprüfung ohne Anmeldung'],
      ['NETWORK_MODE=auto', 'ohne Host-Netz: keine Multicast-Erkennung, Hinweis in Discovery'],
    ],
    linux: 'Linux-Pakete (.deb / .rpm)', linuxSub: 'Dienst av-pilot (systemd) · startet sofort und bei jedem Hochfahren',
    cmd: 'Befehl', what: 'Wirkung',
    lrows: [
      ['sudo apt install ./av-pilot_' + V + '-1_amd64.deb', 'Debian/Ubuntu: installieren oder aktualisieren'],
      ['sudo dnf install ./av-pilot-' + V + '-1.x86_64.rpm', 'Red Hat/Rocky/Alma/Fedora: installieren oder aktualisieren'],
      ['systemctl status av-pilot', 'läuft der Dienst?'],
      ['sudo nano /etc/av-pilot/av-pilot.env', 'Port, TLS … (danach systemctl restart av-pilot)'],
      ['/var/lib/av-pilot', 'Daten (bleiben beim Entfernen erhalten)'],
      ['Menü → AV Pilot  ·  ./install-desktop.sh (tar.gz)', 'Eintrag in KDE, GNOME, XFCE: öffnet die Oberfläche'],
    ],
  },
  en: {
    choose: 'Which file for which system?', chooseSub: 'Assets of every release on GitHub · example version ' + V,
    os: 'System', file: 'File', how: 'How',
    rows: [
      ['Docker (also Windows, macOS)', `ghcr.io/traxpoint/av-pilot:${V}`, 'docker run … (offline: …-app.zip, docker load)'],
      ['NETGEAR Align Controller', '–', 'only through the NETGEAR Align AppHub'],
      ['Debian, Ubuntu', `av-pilot_${V}-1_amd64.deb`, 'sudo apt install ./…deb → service runs'],
      ['Red Hat, Rocky, Alma, Fedora', `av-pilot-${V}-1.x86_64.rpm`, 'sudo dnf install ./…rpm → service runs'],
      ['other Linux (x86_64)', `av-pilot-${V}-linux-x86_64.tar.gz`, 'extract, ./av-pilot-starten.sh'],
    ],
    docker: 'Docker (container image)', dockerSub: 'ghcr.io/traxpoint/av-pilot · linux/amd64 · signed with cosign',
    drows: [
      ['docker run -d --name av-pilot -p 8080:8080 -v avpilot-data:/data ghcr.io/traxpoint/av-pilot:' + V, 'start (discovery with multicast: --network host)'],
      ['docker load -i av-pilot-' + V + '.app', 'without registry access: load the image from the ZIP'],
      ['cosign verify --key cosign.pub … ghcr.io/traxpoint/av-pilot@sha256:<digest>', 'verify the signature (digest from …-image.txt)'],
      ['BASE_PATH=/av-pilot  ·  GET /health', 'behind a reverse proxy · liveness check without sign-in'],
      ['NETWORK_MODE=auto', 'without host network: no multicast detection, hint in discovery'],
    ],
    linux: 'Linux packages (.deb / .rpm)', linuxSub: 'service av-pilot (systemd) · starts right away and at every boot',
    cmd: 'Command', what: 'Effect',
    lrows: [
      ['sudo apt install ./av-pilot_' + V + '-1_amd64.deb', 'Debian/Ubuntu: install or update'],
      ['sudo dnf install ./av-pilot-' + V + '-1.x86_64.rpm', 'Red Hat/Rocky/Alma/Fedora: install or update'],
      ['systemctl status av-pilot', 'is the service running?'],
      ['sudo nano /etc/av-pilot/av-pilot.env', 'port, TLS … (then systemctl restart av-pilot)'],
      ['/var/lib/av-pilot', 'data (kept when the package is removed)'],
      ['Menu → AV Pilot  ·  ./install-desktop.sh (tar.gz)', 'entry in KDE, GNOME, XFCE: opens the interface'],
    ],
  },
  fr: {
    choose: 'Quel fichier pour quel système ?', chooseSub: 'Fichiers de chaque version sur GitHub · exemple version ' + V,
    os: 'Système', file: 'Fichier', how: 'Procédure',
    rows: [
      ['Docker (aussi Windows, macOS)', `ghcr.io/traxpoint/av-pilot:${V}`, 'docker run … (hors ligne : …-app.zip, docker load)'],
      ['NETGEAR Align Controller', '–', 'uniquement via le NETGEAR Align AppHub'],
      ['Debian, Ubuntu', `av-pilot_${V}-1_amd64.deb`, 'sudo apt install ./…deb → service actif'],
      ['Red Hat, Rocky, Alma, Fedora', `av-pilot-${V}-1.x86_64.rpm`, 'sudo dnf install ./…rpm → service actif'],
      ['autre Linux (x86_64)', `av-pilot-${V}-linux-x86_64.tar.gz`, 'extraire, ./av-pilot-starten.sh'],
    ],
    docker: 'Docker (image conteneur)', dockerSub: 'ghcr.io/traxpoint/av-pilot · linux/amd64 · signée avec cosign',
    drows: [
      ['docker run -d --name av-pilot -p 8080:8080 -v avpilot-data:/data ghcr.io/traxpoint/av-pilot:' + V, 'démarrer (découverte multicast : --network host)'],
      ['docker load -i av-pilot-' + V + '.app', 'sans accès au registre : charger l’image du ZIP'],
      ['cosign verify --key cosign.pub … ghcr.io/traxpoint/av-pilot@sha256:<digest>', 'vérifier la signature (digest dans …-image.txt)'],
      ['BASE_PATH=/av-pilot  ·  GET /health', 'derrière un proxy inverse · contrôle de vie sans connexion'],
      ['NETWORK_MODE=auto', 'sans réseau hôte : pas de détection multicast, avertissement'],
    ],
    linux: 'Paquets Linux (.deb / .rpm)', linuxSub: 'service av-pilot (systemd) · démarre aussitôt et à chaque démarrage',
    cmd: 'Commande', what: 'Effet',
    lrows: [
      ['sudo apt install ./av-pilot_' + V + '-1_amd64.deb', 'Debian/Ubuntu : installer ou mettre à jour'],
      ['sudo dnf install ./av-pilot-' + V + '-1.x86_64.rpm', 'Red Hat/Rocky/Alma/Fedora : installer ou mettre à jour'],
      ['systemctl status av-pilot', 'le service tourne-t-il ?'],
      ['sudo nano /etc/av-pilot/av-pilot.env', 'port, TLS … (puis systemctl restart av-pilot)'],
      ['/var/lib/av-pilot', 'données (conservées à la désinstallation)'],
      ['Menu → AV Pilot  ·  ./install-desktop.sh (tar.gz)', 'entrée dans KDE, GNOME, XFCE : ouvre l’interface'],
    ],
  },
}[lang] || require('./bildtexte').bt(lang, 'n_install', V);

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const CSS = `
*{box-sizing:border-box} body{margin:0;padding:40px 56px;background:#eef1f5;font:15px/1.45 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;color:#1f2933;width:1080px}
.card{background:#fff;border:1px solid #d5dbe3;border-radius:12px;box-shadow:0 2px 8px rgba(15,23,42,.08);padding:18px 22px}
.card h2{margin:0 0 4px;font-size:18px} .sub{color:#64748b;font-size:13px;margin-bottom:12px}
table{border-collapse:separate;border-spacing:0 6px;width:100%} th{text-align:left;font-size:12px;color:#64748b;font-weight:600;padding:0 10px}
td{padding:8px 10px;background:#f8fafc;border-top:1px solid #e2e8f0;border-bottom:1px solid #e2e8f0;vertical-align:middle}
td:first-child{border-left:1px solid #e2e8f0;border-radius:8px 0 0 8px} td:last-child{border-right:1px solid #e2e8f0;border-radius:0 8px 8px 0}
code,.mono{font-family:ui-monospace,"Cascadia Mono",Consolas,monospace;font-size:14px}
.nm{color:#0f4c81;font-weight:700} .val{color:#166534;font-weight:700} .empty{color:#94a3b8;font-style:italic} .nt{color:#475569;font-size:13.5px}
.flow{display:flex;align-items:stretch;gap:0} .box{flex:1;background:#fff;border:2px solid #cbd5e1;border-radius:12px;padding:14px;text-align:center}
.box b{display:block;font-size:16px} .box span{color:#64748b;font-size:13px} .arrow{align-self:center;font-size:26px;color:#94a3b8;padding:0 10px}
.form{margin-top:10px;text-align:left;border:1px dashed #94a3b8;border-radius:8px;padding:8px;background:#f8fafc}
.form div{display:flex;gap:6px;margin:4px 0} .form .f{flex:1;background:#fff;border:1px solid #cbd5e1;border-radius:5px;padding:3px 6px;font-size:12.5px;white-space:nowrap;overflow:hidden}
.foot{color:#64748b;font-size:12.5px;margin-top:12px;font-style:italic}
.node{flex:1;background:#fff;border:2px solid #0f4c81;border-radius:14px;padding:14px 16px}
.node b{font-size:17px} .node .ip{font-family:ui-monospace,monospace;color:#0f4c81} .node .app{margin-top:8px;background:#e0ecf8;border-radius:8px;padding:8px 10px}
.link{width:260px;align-self:center;text-align:center;padding:0 8px} .link .line{height:4px;background:#0f4c81;border-radius:2px;position:relative;margin:8px 0}
.link .line:before,.link .line:after{content:"";position:absolute;top:-6px;border:8px solid transparent} .link .line:before{left:-8px;border-right-color:#0f4c81} .link .line:after{right:-8px;border-left-color:#0f4c81}
.badges{display:flex;gap:14px;margin-top:14px} .badge{flex:1;background:#fff7ed;border:1px solid #fdba74;border-radius:10px;padding:8px 12px;font-weight:600;color:#9a3412;text-align:center}
.devs{margin-top:14px;background:#fff;border:2px dashed #94a3b8;border-radius:12px;padding:10px;text-align:center}
.devs .d{display:inline-block;margin:4px 6px;padding:4px 10px;border-radius:6px;background:#f1f5f9;border:1px solid #cbd5e1;font-size:13px}
.steps{display:flex;gap:12px} .step{flex:1;background:#fff;border:2px solid #cbd5e1;border-radius:12px;padding:12px} .step .h{font-weight:700;color:#0f4c81;font-size:16px}
.step .m{margin-top:6px;font-weight:600} .step .s{margin-top:6px;color:#64748b;font-size:13px}
.cols{display:flex;gap:14px} .col{flex:1}
.mode{flex:1;background:#fff;border:2px solid #cbd5e1;border-radius:12px;padding:12px;text-align:center} .mode code{font-size:17px;font-weight:700;color:#0f4c81}
.mini{display:flex;justify-content:center;align-items:center;gap:6px;margin:12px 0 8px;font-size:13px}
.mini .p{padding:4px 8px;border-radius:6px;border:1px solid #94a3b8;background:#f8fafc} .mini .p.on{background:#dcfce7;border-color:#16a34a;font-weight:700} .mini .p.off{color:#94a3b8;border-style:dashed}
.mini .a{color:#64748b}
`;

async function render(page, name, html, marks) {
  await page.setContent(`<!DOCTYPE html><html><head><meta charset="utf-8"><style>${CSS}</style></head><body>${html}</body></html>`);
  await page.waitForTimeout(100);
  if (marks) await mark(page, marks);
  const b = await (await page.$('#cap')).boundingBox();
  const p = 30;
  await page.screenshot({ path: OUT + name + '.png', clip: { x: Math.max(0, b.x - p - 10), y: Math.max(0, b.y - p), width: b.width + 2 * p + 20, height: b.height + 2 * p } });
  await unmark(page);
  console.log(lang, name);
}

const rowMarks = (n) => Array.from({ length: n }, (_, i) => ({ sel: `#r${i + 1}`, n: i + 1, side: 'l', pad: 2 }));
(async () => {
  const { browser, page } = await launch({ viewport: { width: 1200, height: 900 } });
  await render(page, 'inst-choose', `<div class="card" id="cap" style="width:1060px"><h2>${esc(T.choose)}</h2><div class="sub">${esc(T.chooseSub)}</div>
    <table><tr><th>${esc(T.os)}</th><th>${esc(T.file)}</th><th>${esc(T.how)}</th></tr>${T.rows.map(([o, f, h], i) =>
      `<tr id="r${i + 1}"><td><b>${esc(o)}</b></td><td class="mono nm" style="font-size:13px">${esc(f)}</td><td class="nt">${esc(h)}</td></tr>`).join('')}</table></div>`,
  rowMarks(T.rows.length));
  await render(page, 'inst-linux', `<div class="card" id="cap" style="width:1060px"><h2>${esc(T.linux)}</h2><div class="sub">${esc(T.linuxSub)}</div>
    <table><tr><th>${esc(T.cmd)}</th><th>${esc(T.what)}</th></tr>${T.lrows.map(([c, w], i) =>
      `<tr id="r${i + 1}"><td class="mono nm" style="font-size:13px">${esc(c)}</td><td class="nt">${esc(w)}</td></tr>`).join('')}</table></div>`,
  rowMarks(T.lrows.length));
  await render(page, 'inst-docker', `<div class="card" id="cap" style="width:1060px"><h2>${esc(T.docker)}</h2><div class="sub">${esc(T.dockerSub)}</div>
    <table><tr><th>${esc(T.cmd)}</th><th>${esc(T.what)}</th></tr>${T.drows.map(([c, w], i) =>
      `<tr id="r${i + 1}"><td class="mono nm" style="font-size:12.5px">${esc(c)}</td><td class="nt">${esc(w)}</td></tr>`).join('')}</table></div>`,
  rowMarks(5));
  await browser.close();
})();
