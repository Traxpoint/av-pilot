// Schaubilder für die Anleitung „AV Pilot auf Windows, macOS und Linux installieren“
// (static/help/<sprache>/inst-*.png). Keine laufende App nötig: Bilder aus HTML.
// Aufruf: node n_install.js de|en|fr   danach: python3 optimize.py static/help/<sprache> 1200
const path = require('path');
const { launch, mark, unmark } = require('./lib');
const lang = process.argv[2] || 'de';
const OUT = path.resolve(__dirname, '../../static/help', lang) + '/';
require('fs').mkdirSync(OUT, { recursive: true });
const V = '1.60.0';

const T = {
  de: {
    choose: 'Welche Datei für welches System?', chooseSub: 'Assets jedes Releases auf GitHub · Beispiel Version ' + V,
    os: 'System', file: 'Datei', how: 'So geht es',
    rows: [
      ['NETGEAR Align Controller', `av-pilot-${V}-app.zip`, 'App-Verwaltung (bzw. Docker: docker load)'],
      ['Windows 10/11 (x64)', `av-pilot-${V}-windows-x86_64.zip`, 'entpacken, „AV Pilot starten.cmd“'],
      ['macOS 11+ (Apple silicon + Intel)', `av-pilot-${V}-macos-universal.tar.gz`, 'entpacken, „AV Pilot starten.command“'],
      ['Debian, Ubuntu', `av-pilot_${V}-1_amd64.deb`, 'sudo apt install ./…deb → Dienst läuft'],
      ['Red Hat, Rocky, Alma, Fedora', `av-pilot-${V}-1.x86_64.rpm`, 'sudo dnf install ./…rpm → Dienst läuft'],
      ['andere Linux (x86_64)', `av-pilot-${V}-linux-x86_64.tar.gz`, 'entpacken, ./av-pilot-starten.sh'],
    ],
    win: [['Entpacken', 'ZIP in einen eigenen Ordner, z. B. C:\\AV-Pilot', 'nicht nach C:\\Programme'], ['Starten', 'Doppelklick „AV Pilot starten.cmd“', 'SmartScreen: Weitere Informationen → Trotzdem ausführen'], ['Firewall', 'Zugriff zulassen (privates Netz)', 'sonst erreichen Geräte und andere PCs die App nicht'], ['Anmelden', 'Browser öffnet https://localhost:8080', 'Zertifikatswarnung bestätigen · admin / password']],
    winAuto: 'Dauerbetrieb: „Autostart einrichten.cmd“ → Rechtsklick → Als Administrator ausführen',
    mac: [['Entpacken', 'Doppelklick auf das .tar.gz', 'Ordner z. B. in den Benutzerordner legen'], ['Öffnen', 'Rechtsklick „AV Pilot starten.command“ → Öffnen', 'nur beim ersten Mal (nicht von Apple signiert)'], ['Netzwerk', 'Eingehende Verbindungen erlauben', 'Mitteilung der macOS-Firewall bestätigen'], ['Anmelden', 'Browser öffnet https://localhost:8080', 'admin / password']],
    macAuto: 'Dauerbetrieb: „Autostart ein-aus.command“ startet AV Pilot bei jeder Anmeldung',
    linux: 'Linux-Pakete (.deb / .rpm)', linuxSub: 'Dienst av-pilot (systemd) · startet sofort und bei jedem Hochfahren',
    cmd: 'Befehl', what: 'Wirkung',
    lrows: [
      ['sudo apt install ./av-pilot_' + V + '-1_amd64.deb', 'Debian/Ubuntu: installieren oder aktualisieren'],
      ['sudo dnf install ./av-pilot-' + V + '-1.x86_64.rpm', 'Red Hat/Rocky/Alma/Fedora: installieren oder aktualisieren'],
      ['systemctl status av-pilot', 'läuft der Dienst?'],
      ['sudo nano /etc/av-pilot/av-pilot.env', 'Port, TLS … (danach systemctl restart av-pilot)'],
      ['/var/lib/av-pilot', 'Daten (bleiben beim Entfernen erhalten)'],
    ],
  },
  en: {
    choose: 'Which file for which system?', chooseSub: 'Assets of every release on GitHub · example version ' + V,
    os: 'System', file: 'File', how: 'How',
    rows: [
      ['NETGEAR Align Controller', `av-pilot-${V}-app.zip`, 'app management (or Docker: docker load)'],
      ['Windows 10/11 (x64)', `av-pilot-${V}-windows-x86_64.zip`, 'extract, “AV Pilot starten.cmd”'],
      ['macOS 11+ (Apple silicon + Intel)', `av-pilot-${V}-macos-universal.tar.gz`, 'extract, “AV Pilot starten.command”'],
      ['Debian, Ubuntu', `av-pilot_${V}-1_amd64.deb`, 'sudo apt install ./…deb → service runs'],
      ['Red Hat, Rocky, Alma, Fedora', `av-pilot-${V}-1.x86_64.rpm`, 'sudo dnf install ./…rpm → service runs'],
      ['other Linux (x86_64)', `av-pilot-${V}-linux-x86_64.tar.gz`, 'extract, ./av-pilot-starten.sh'],
    ],
    win: [['Extract', 'ZIP into a folder of its own, e.g. C:\\AV-Pilot', 'not into C:\\Program Files'], ['Start', 'double-click “AV Pilot starten.cmd”', 'SmartScreen: More info → Run anyway'], ['Firewall', 'Allow access (private network)', 'otherwise devices and other PCs cannot reach the app'], ['Sign in', 'the browser opens https://localhost:8080', 'accept the certificate warning · admin / password']],
    winAuto: 'Always on: “Autostart einrichten.cmd” → right-click → Run as administrator',
    mac: [['Extract', 'double-click the .tar.gz', 'put the folder e.g. into your home folder'], ['Open', 'right-click “AV Pilot starten.command” → Open', 'only the first time (not signed by Apple)'], ['Network', 'Allow incoming connections', 'confirm the macOS firewall prompt'], ['Sign in', 'the browser opens https://localhost:8080', 'admin / password']],
    macAuto: 'Always on: “Autostart ein-aus.command” starts AV Pilot at every login',
    linux: 'Linux packages (.deb / .rpm)', linuxSub: 'service av-pilot (systemd) · starts right away and at every boot',
    cmd: 'Command', what: 'Effect',
    lrows: [
      ['sudo apt install ./av-pilot_' + V + '-1_amd64.deb', 'Debian/Ubuntu: install or update'],
      ['sudo dnf install ./av-pilot-' + V + '-1.x86_64.rpm', 'Red Hat/Rocky/Alma/Fedora: install or update'],
      ['systemctl status av-pilot', 'is the service running?'],
      ['sudo nano /etc/av-pilot/av-pilot.env', 'port, TLS … (then systemctl restart av-pilot)'],
      ['/var/lib/av-pilot', 'data (kept when the package is removed)'],
    ],
  },
  fr: {
    choose: 'Quel fichier pour quel système ?', chooseSub: 'Fichiers de chaque version sur GitHub · exemple version ' + V,
    os: 'Système', file: 'Fichier', how: 'Procédure',
    rows: [
      ['NETGEAR Align Controller', `av-pilot-${V}-app.zip`, 'gestion des apps (ou Docker : docker load)'],
      ['Windows 10/11 (x64)', `av-pilot-${V}-windows-x86_64.zip`, 'extraire, « AV Pilot starten.cmd »'],
      ['macOS 11+ (Apple silicon + Intel)', `av-pilot-${V}-macos-universal.tar.gz`, 'extraire, « AV Pilot starten.command »'],
      ['Debian, Ubuntu', `av-pilot_${V}-1_amd64.deb`, 'sudo apt install ./…deb → service actif'],
      ['Red Hat, Rocky, Alma, Fedora', `av-pilot-${V}-1.x86_64.rpm`, 'sudo dnf install ./…rpm → service actif'],
      ['autre Linux (x86_64)', `av-pilot-${V}-linux-x86_64.tar.gz`, 'extraire, ./av-pilot-starten.sh'],
    ],
    win: [['Extraire', 'le ZIP dans un dossier dédié, p. ex. C:\\AV-Pilot', 'pas dans C:\\Program Files'], ['Démarrer', 'double-clic sur « AV Pilot starten.cmd »', 'SmartScreen : Informations complémentaires → Exécuter quand même'], ['Pare-feu', 'Autoriser l’accès (réseau privé)', 'sinon appareils et autres PC n’atteignent pas l’app'], ['Se connecter', 'le navigateur ouvre https://localhost:8080', 'accepter l’avertissement du certificat · admin / password']],
    winAuto: 'Fonctionnement permanent : « Autostart einrichten.cmd » → clic droit → Exécuter en tant qu’administrateur',
    mac: [['Extraire', 'double-clic sur le .tar.gz', 'placer le dossier p. ex. dans le dossier personnel'], ['Ouvrir', 'clic droit sur « AV Pilot starten.command » → Ouvrir', 'seulement la première fois (non signé par Apple)'], ['Réseau', 'Autoriser les connexions entrantes', 'confirmer le message du pare-feu macOS'], ['Se connecter', 'le navigateur ouvre https://localhost:8080', 'admin / password']],
    macAuto: 'Fonctionnement permanent : « Autostart ein-aus.command » démarre AV Pilot à chaque ouverture de session',
    linux: 'Paquets Linux (.deb / .rpm)', linuxSub: 'service av-pilot (systemd) · démarre aussitôt et à chaque démarrage',
    cmd: 'Commande', what: 'Effet',
    lrows: [
      ['sudo apt install ./av-pilot_' + V + '-1_amd64.deb', 'Debian/Ubuntu : installer ou mettre à jour'],
      ['sudo dnf install ./av-pilot-' + V + '-1.x86_64.rpm', 'Red Hat/Rocky/Alma/Fedora : installer ou mettre à jour'],
      ['systemctl status av-pilot', 'le service tourne-t-il ?'],
      ['sudo nano /etc/av-pilot/av-pilot.env', 'port, TLS … (puis systemctl restart av-pilot)'],
      ['/var/lib/av-pilot', 'données (conservées à la désinstallation)'],
    ],
  },
}[lang];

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
const steps = (list, foot) => `<div id="cap" style="width:1040px"><div class="steps">${list.map(([h, m, s], i) =>
  `<div class="step" id="s${i + 1}"><div class="h">${i + 1} · ${esc(h)}</div><div class="m">${esc(m)}</div><div class="s">${esc(s)}</div></div>`).join('')}</div>
  <div class="badges"><div class="badge" id="auto">${esc(foot)}</div></div></div>`;

(async () => {
  const { browser, page } = await launch({ viewport: { width: 1200, height: 900 } });
  await render(page, 'inst-choose', `<div class="card" id="cap" style="width:1060px"><h2>${esc(T.choose)}</h2><div class="sub">${esc(T.chooseSub)}</div>
    <table><tr><th>${esc(T.os)}</th><th>${esc(T.file)}</th><th>${esc(T.how)}</th></tr>${T.rows.map(([o, f, h], i) =>
      `<tr id="r${i + 1}"><td><b>${esc(o)}</b></td><td class="mono nm" style="font-size:13px">${esc(f)}</td><td class="nt">${esc(h)}</td></tr>`).join('')}</table></div>`,
  rowMarks(6));
  await render(page, 'inst-win', steps(T.win, T.winAuto));
  await render(page, 'inst-mac', steps(T.mac, T.macAuto));
  await render(page, 'inst-linux', `<div class="card" id="cap" style="width:1060px"><h2>${esc(T.linux)}</h2><div class="sub">${esc(T.linuxSub)}</div>
    <table><tr><th>${esc(T.cmd)}</th><th>${esc(T.what)}</th></tr>${T.lrows.map(([c, w], i) =>
      `<tr id="r${i + 1}"><td class="mono nm" style="font-size:13px">${esc(c)}</td><td class="nt">${esc(w)}</td></tr>`).join('')}</table></div>`,
  rowMarks(5));
  await browser.close();
})();
