// Schaubilder für die Anleitungen zu Umgebungsvariablen (static/help/<sprache>/env-*.png, peer-*.png …).
// Keine laufende App nötig: Die Bilder werden aus HTML erzeugt (Variablen-Karten mit Beispielwerten,
// Ablauf- und Prinzipskizzen). Sie zeigen bewusst NICHT die Oberfläche des Align Controllers.
// Aufruf: node f_env.js de|en|fr|it|pl|es|cs|da|sv|fi|nl   danach: python3 optimize.py static/help/<sprache> 1200
const path = require('path');
const { launch, mark, unmark } = require('./lib');
const lang = process.argv[2] || 'de';
const OUT = path.resolve(__dirname, '../../static/help', lang) + '/';
require('fs').mkdirSync(OUT, { recursive: true });

const T = {
  de: {
    example: 'Umgebungsvariablen · Beispielwerte', name: 'Name', value: 'Wert', note: 'Bedeutung',
    schema: 'Schema – die Bezeichnungen am Align Controller können je nach Firmware abweichen.',
    w1: 'Align Controller', w1s: 'anmelden', w2: 'App-Verwaltung', w2s: 'öffnen', w3: 'AV Pilot', w3s: 'installieren oder bearbeiten',
    w3f: 'Umgebungsvariablen', w4: 'Speichern', w4s: 'und App neu starten', w4n: 'Daten in /data bleiben erhalten',
    fmt: 'Schreibweise der Werte',
    f: [['PEER_URL', '', 'Name genau so, Großbuchstaben'], ['TFTP_SERVER', 'on', 'Ein/Aus: on oder off'], ['HEARTBEAT_INTERVAL', '60', 'Zahl ohne Einheit (hier Sekunden)'], ['WEB_ALLOW', '192.168.1.0/24,10.0.0.5', 'Liste: kommagetrennt, ohne Leerzeichen'], ['PEER_URL', 'https://10.0.0.2:8080', 'Adresse mit https:// und Port'], ['HEARTBEAT_URL', '', 'leer = Standard bzw. aus; keine Anführungszeichen']],
    nodeA: 'Align Controller A', nodeB: 'Align Controller B', node: 'AV Pilot · Knoten', own: 'eigene Datenbank', devs: 'AV-Geräte', poll: 'beide fragen alle Geräte ab',
    link: 'Heartbeat + Abgleich alle 30 s', linkp: 'HTTPS · TCP 8080', key: 'PEER_KEY auf beiden gleich (≥ 32 Zeichen)', ntp: 'NTP an: Uhren ≤ 15 min Abweichung',
    onA: 'auf Knoten A (10.0.0.1)', onB: 'auf Knoten B (10.0.0.2)', other: '= Adresse des anderen Knotens', same: '= identisch', mode: '= auf beiden gleich',
    st: [['Knoten A', 'Variablen eintragen, App neu starten', 'bestehende Installation mit Ihren Geräten'], ['Knoten B', 'neu und leer installieren, Variablen eintragen', 'Datenverzeichnis von A nicht kopieren'], ['B übernimmt', 'Geräte, Gruppen, Schwellwerte, Einstellungen, Zugangsdaten', 'innerhalb von ca. 30 s'], ['Auf B', 'anmelden, Passwort ändern, Benutzer anlegen', 'Benutzer, Verbindungen, Tresore werden nicht abgeglichen']],
    tr: [['local', 'Gerät → ein Knoten', 'dieser Knoten benachrichtigt'], ['both', 'Gerät → beide Knoten', 'nur der zuständige benachrichtigt'], ['relay', 'Gerät → ein Knoten → Partner', 'nur der zuständige benachrichtigt']],
    dev: 'Gerät', notif: 'Mail',
    hb: '24/7-Betrieb', hbr: [['HEARTBEAT_URL', 'https://hc-ping.com/<uuid>', 'Ping-Adresse des externen Dienstes'], ['HEARTBEAT_INTERVAL', '60', 'Sekunden, 30–3600'], ['HEARTBEAT_MAIL_HOUR', '6', 'tägliche Statusmail, Stunde 0–23 UTC'], ['CLOCK_NTP_SERVER', 'pool.ntp.org', 'NTP-Server für die Uhrprüfung']],
    net: 'Zugriff auf die Oberfläche', netr: [['WEB_ALLOW', '192.168.10.0/24,10.0.0.5', 'nur diese Netze/Adressen'], ['WEB_LISTEN_ADDRS', '192.168.10.20', 'nur auf diesen IPs lauschen'], ['TRUSTED_PROXIES', '172.17.0.1', 'nur hinter einem Reverse-Proxy']],
    tls: 'HTTPS und Zertifikat', tlsr: [['PORT', '8080', 'Port der Oberfläche'], ['TLS_MODE', 'https', 'https · both · off'], ['TLS_PORT', '8443', 'HTTPS-Port bei both'], ['HTTPS_REDIRECT', 'on', 'http:// auf https:// umleiten'], ['TLS_CERT / TLS_KEY', '/data/tls/avpilot.crt · .key', 'eigenes Zertifikat (PEM)']],
    fwd: 'Port-Weiterleitungen', fwdr: [['FORWARD_PUBLIC', 'admin', 'admin · all · off'], ['FORWARD_ALLOW', '192.168.10.0/24', 'erlaubte Quell-Adressen']],
    srv: 'Firmware-Server', srvr: [['TFTP_SERVER / TFTP_SERVER_PORT', 'on · 1069', 'Port-Zuordnung UDP 69 → 1069'], ['TFTP_ALLOW', '192.168.20.0/24', 'wer laden darf'], ['TFTP_LISTEN_ADDR / SFTP_LISTEN_ADDR', '192.168.20.5', 'nur auf diesen IPs'], ['SFTP_SERVER / SFTP_SERVER_PORT', 'on · 2222', 'SFTP, nur lesen'], ['PUBLIC_HOSTS', '192.168.20.5', 'im Firmware-Dialog angezeigt']],
    trap: 'SNMP-Trap-Empfänger', trapr: [['SNMP_TRAP', 'on', 'on · off'], ['SNMP_TRAP_PORT', '1162', 'UDP-Port im Container'], ['Port-Zuordnung', 'UDP 162 → 1162', 'in der App-Verwaltung'], ['SNMP_TRAP_LISTEN_ADDR', '192.168.20.5', 'nur auf diesen IPs']],
    arch: 'Archivlaufwerk', archr: [['Volume /archive', 'USB-Laufwerk / SSD', 'schreibbar für UID/GID 10001'], ['LOG_ARCHIVE_DIRS', '/archive,/archive2', 'wählbare Archivziele']],
    ret: 'Aufbewahrung und Größengrenzen', retr: [['LOG_RETENTION_DAYS · LOG_MAX_MB · LOG_LEVEL', '30 · 1024 · info', 'App-Log (Startwerte)'], ['MONITORING_RAW_DAYS · _RETENTION_DAYS · _MAX_MB', '7 · 365 · 5120', 'Monitoring-Datenbank'], ['TRAP_ · ALERT_ · AUDIT_RETENTION_DAYS', '90 · 365 · 90', 'Tage, 0 = nie löschen']],
    misc: 'SIEM und Sonstiges', miscr: [['SIEM_MODE', 'syslog_udp', 'syslog_udp · syslog_tcp · webhook · off'], ['SIEM_TARGET', '192.168.10.50:514', 'Host:Port oder Webhook-URL'], ['AVPILOT_TOKEN', '', 'nur beim allerersten Start'], ['DATA_DIR · RUST_LOG', '/data · info', 'nicht ändern']],
  },
  en: {
    example: 'Environment variables · example values', name: 'Name', value: 'Value', note: 'Meaning',
    schema: 'Diagram – the labels on the Align Controller may differ depending on its firmware.',
    w1: 'Align Controller', w1s: 'sign in', w2: 'App management', w2s: 'open', w3: 'AV Pilot', w3s: 'install or edit',
    w3f: 'Environment variables', w4: 'Save', w4s: 'and restart the app', w4n: 'data in /data is kept',
    fmt: 'How to write values',
    f: [['PEER_URL', '', 'name exactly like this, upper case'], ['TFTP_SERVER', 'on', 'on/off: on or off'], ['HEARTBEAT_INTERVAL', '60', 'number without unit (seconds here)'], ['WEB_ALLOW', '192.168.1.0/24,10.0.0.5', 'list: comma-separated, no spaces'], ['PEER_URL', 'https://10.0.0.2:8080', 'address with https:// and port'], ['HEARTBEAT_URL', '', 'empty = default or off; no quotes']],
    nodeA: 'Align Controller A', nodeB: 'Align Controller B', node: 'AV Pilot · node', own: 'own database', devs: 'AV devices', poll: 'both poll all devices',
    link: 'Heartbeat + sync every 30 s', linkp: 'HTTPS · TCP 8080', key: 'same PEER_KEY on both (≥ 32 characters)', ntp: 'NTP on: clocks ≤ 15 min apart',
    onA: 'on node A (10.0.0.1)', onB: 'on node B (10.0.0.2)', other: '= address of the other node', same: '= identical', mode: '= same on both',
    st: [['Node A', 'enter variables, restart the app', 'existing installation with your devices'], ['Node B', 'install new and empty, enter variables', 'do not copy the data directory of A'], ['B takes over', 'devices, groups, thresholds, settings, credentials', 'within about 30 s'], ['On B', 'sign in, change password, create users', 'users, connections, vaults are not synced']],
    tr: [['local', 'device → one node', 'this node notifies'], ['both', 'device → both nodes', 'only the responsible node notifies'], ['relay', 'device → one node → partner', 'only the responsible node notifies']],
    dev: 'Device', notif: 'Mail',
    hb: '24/7 operation', hbr: [['HEARTBEAT_URL', 'https://hc-ping.com/<uuid>', 'ping address of the external service'], ['HEARTBEAT_INTERVAL', '60', 'seconds, 30–3600'], ['HEARTBEAT_MAIL_HOUR', '6', 'daily status mail, hour 0–23 UTC'], ['CLOCK_NTP_SERVER', 'pool.ntp.org', 'NTP server for the clock check']],
    net: 'Access to the web interface', netr: [['WEB_ALLOW', '192.168.10.0/24,10.0.0.5', 'only these networks/addresses'], ['WEB_LISTEN_ADDRS', '192.168.10.20', 'listen on these IPs only'], ['TRUSTED_PROXIES', '172.17.0.1', 'only behind a reverse proxy']],
    tls: 'HTTPS and certificate', tlsr: [['PORT', '8080', 'port of the web interface'], ['TLS_MODE', 'https', 'https · both · off'], ['TLS_PORT', '8443', 'HTTPS port with both'], ['HTTPS_REDIRECT', 'on', 'redirect http:// to https://'], ['TLS_CERT / TLS_KEY', '/data/tls/avpilot.crt · .key', 'own certificate (PEM)']],
    fwd: 'Port forwarding', fwdr: [['FORWARD_PUBLIC', 'admin', 'admin · all · off'], ['FORWARD_ALLOW', '192.168.10.0/24', 'allowed source addresses']],
    srv: 'Firmware servers', srvr: [['TFTP_SERVER / TFTP_SERVER_PORT', 'on · 1069', 'port mapping UDP 69 → 1069'], ['TFTP_ALLOW', '192.168.20.0/24', 'who may download'], ['TFTP_LISTEN_ADDR / SFTP_LISTEN_ADDR', '192.168.20.5', 'only on these IPs'], ['SFTP_SERVER / SFTP_SERVER_PORT', 'on · 2222', 'SFTP, read-only'], ['PUBLIC_HOSTS', '192.168.20.5', 'shown in the firmware dialog']],
    trap: 'SNMP trap receiver', trapr: [['SNMP_TRAP', 'on', 'on · off'], ['SNMP_TRAP_PORT', '1162', 'UDP port inside the container'], ['Port mapping', 'UDP 162 → 1162', 'in the app management'], ['SNMP_TRAP_LISTEN_ADDR', '192.168.20.5', 'only on these IPs']],
    arch: 'Archive drive', archr: [['Volume /archive', 'USB drive / SSD', 'writable for UID/GID 10001'], ['LOG_ARCHIVE_DIRS', '/archive,/archive2', 'selectable archive targets']],
    ret: 'Retention and size limits', retr: [['LOG_RETENTION_DAYS · LOG_MAX_MB · LOG_LEVEL', '30 · 1024 · info', 'app log (initial values)'], ['MONITORING_RAW_DAYS · _RETENTION_DAYS · _MAX_MB', '7 · 365 · 5120', 'monitoring database'], ['TRAP_ · ALERT_ · AUDIT_RETENTION_DAYS', '90 · 365 · 90', 'days, 0 = never delete']],
    misc: 'SIEM and other settings', miscr: [['SIEM_MODE', 'syslog_udp', 'syslog_udp · syslog_tcp · webhook · off'], ['SIEM_TARGET', '192.168.10.50:514', 'host:port or webhook URL'], ['AVPILOT_TOKEN', '', 'only on the very first start'], ['DATA_DIR · RUST_LOG', '/data · info', 'do not change']],
  },
  fr: {
    example: 'Variables d’environnement · exemples', name: 'Nom', value: 'Valeur', note: 'Signification',
    schema: 'Schéma – les libellés de l’Align Controller peuvent varier selon son firmware.',
    w1: 'Align Controller', w1s: 'se connecter', w2: 'Gestion des apps', w2s: 'ouvrir', w3: 'AV Pilot', w3s: 'installer ou modifier',
    w3f: 'Variables d’environnement', w4: 'Enregistrer', w4s: 'et redémarrer l’app', w4n: 'les données de /data sont conservées',
    fmt: 'Écriture des valeurs',
    f: [['PEER_URL', '', 'nom exact, en majuscules'], ['TFTP_SERVER', 'on', 'marche/arrêt : on ou off'], ['HEARTBEAT_INTERVAL', '60', 'nombre sans unité (ici secondes)'], ['WEB_ALLOW', '192.168.1.0/24,10.0.0.5', 'liste : séparée par des virgules, sans espaces'], ['PEER_URL', 'https://10.0.0.2:8080', 'adresse avec https:// et port'], ['HEARTBEAT_URL', '', 'vide = défaut ou désactivé ; sans guillemets']],
    nodeA: 'Align Controller A', nodeB: 'Align Controller B', node: 'AV Pilot · nœud', own: 'base de données propre', devs: 'Appareils AV', poll: 'les deux interrogent tous les appareils',
    link: 'Heartbeat + synchro toutes les 30 s', linkp: 'HTTPS · TCP 8080', key: 'même PEER_KEY sur les deux (≥ 32 caractères)', ntp: 'NTP actif : horloges à ≤ 15 min',
    onA: 'sur le nœud A (10.0.0.1)', onB: 'sur le nœud B (10.0.0.2)', other: '= adresse de l’autre nœud', same: '= identique', mode: '= identique sur les deux',
    st: [['Nœud A', 'saisir les variables, redémarrer l’app', 'installation existante avec vos appareils'], ['Nœud B', 'installer neuf et vide, saisir les variables', 'ne pas copier le répertoire de données de A'], ['B reprend', 'appareils, groupes, seuils, réglages, identifiants', 'en 30 s environ'], ['Sur B', 'se connecter, changer le mot de passe, créer les utilisateurs', 'utilisateurs, connexions, coffres non synchronisés']],
    tr: [['local', 'appareil → un nœud', 'ce nœud notifie'], ['both', 'appareil → les deux nœuds', 'seul le nœud responsable notifie'], ['relay', 'appareil → un nœud → partenaire', 'seul le nœud responsable notifie']],
    dev: 'Appareil', notif: 'Mail',
    hb: 'Exploitation 24/7', hbr: [['HEARTBEAT_URL', 'https://hc-ping.com/<uuid>', 'adresse ping du service externe'], ['HEARTBEAT_INTERVAL', '60', 'secondes, 30–3600'], ['HEARTBEAT_MAIL_HOUR', '6', 'e-mail d’état quotidien, heure 0–23 UTC'], ['CLOCK_NTP_SERVER', 'pool.ntp.org', 'serveur NTP pour le contrôle de l’horloge']],
    net: 'Accès à l’interface', netr: [['WEB_ALLOW', '192.168.10.0/24,10.0.0.5', 'uniquement ces réseaux/adresses'], ['WEB_LISTEN_ADDRS', '192.168.10.20', 'écouter seulement sur ces IP'], ['TRUSTED_PROXIES', '172.17.0.1', 'seulement derrière un proxy inverse']],
    tls: 'HTTPS et certificat', tlsr: [['PORT', '8080', 'port de l’interface'], ['TLS_MODE', 'https', 'https · both · off'], ['TLS_PORT', '8443', 'port HTTPS avec both'], ['HTTPS_REDIRECT', 'on', 'rediriger http:// vers https://'], ['TLS_CERT / TLS_KEY', '/data/tls/avpilot.crt · .key', 'certificat propre (PEM)']],
    fwd: 'Redirections de ports', fwdr: [['FORWARD_PUBLIC', 'admin', 'admin · all · off'], ['FORWARD_ALLOW', '192.168.10.0/24', 'adresses source autorisées']],
    srv: 'Serveurs de firmware', srvr: [['TFTP_SERVER / TFTP_SERVER_PORT', 'on · 1069', 'mappage UDP 69 → 1069'], ['TFTP_ALLOW', '192.168.20.0/24', 'qui peut télécharger'], ['TFTP_LISTEN_ADDR / SFTP_LISTEN_ADDR', '192.168.20.5', 'seulement sur ces IP'], ['SFTP_SERVER / SFTP_SERVER_PORT', 'on · 2222', 'SFTP, lecture seule'], ['PUBLIC_HOSTS', '192.168.20.5', 'affichées dans le dialogue firmware']],
    trap: 'Récepteur de traps SNMP', trapr: [['SNMP_TRAP', 'on', 'on · off'], ['SNMP_TRAP_PORT', '1162', 'port UDP dans le conteneur'], ['Mappage de port', 'UDP 162 → 1162', 'dans la gestion des apps'], ['SNMP_TRAP_LISTEN_ADDR', '192.168.20.5', 'seulement sur ces IP']],
    arch: 'Disque d’archive', archr: [['Volume /archive', 'clé USB / SSD', 'inscriptible pour UID/GID 10001'], ['LOG_ARCHIVE_DIRS', '/archive,/archive2', 'cibles d’archivage proposées']],
    ret: 'Conservation et limites de taille', retr: [['LOG_RETENTION_DAYS · LOG_MAX_MB · LOG_LEVEL', '30 · 1024 · info', 'journal de l’app (valeurs initiales)'], ['MONITORING_RAW_DAYS · _RETENTION_DAYS · _MAX_MB', '7 · 365 · 5120', 'base de supervision'], ['TRAP_ · ALERT_ · AUDIT_RETENTION_DAYS', '90 · 365 · 90', 'jours, 0 = ne jamais supprimer']],
    misc: 'SIEM et divers', miscr: [['SIEM_MODE', 'syslog_udp', 'syslog_udp · syslog_tcp · webhook · off'], ['SIEM_TARGET', '192.168.10.50:514', 'hôte:port ou URL du webhook'], ['AVPILOT_TOKEN', '', 'seulement au tout premier démarrage'], ['DATA_DIR · RUST_LOG', '/data · info', 'ne pas modifier']],
  },
}[lang] || require('./bildtexte').bt(lang, 'f_env');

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

function card(title, rows, opts = {}) {
  const tr = rows.map(([n, v, d], i) => `<tr id="r${i + 1}"><td class="mono nm">${esc(n)}</td><td class="mono ${v ? 'val' : 'empty'}">${v ? esc(v) : '(leer)'.replace('leer', lang === 'de' ? 'leer' : lang === 'fr' ? 'vide' : lang === 'en' ? 'empty' : require('./bildtexte').bt(lang, 'misc').empty)}</td><td class="nt">${esc(d)}</td></tr>`).join('');
  return `<div class="card" id="cap"${opts.w ? ` style="width:${opts.w}px"` : ''}><h2>${esc(title)}</h2><div class="sub">${esc(T.example)}</div>
  <table><tr><th>${esc(T.name)}</th><th>${esc(T.value)}</th><th>${esc(T.note)}</th></tr>${tr}</table></div>`;
}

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
const rowMarks = (n, side = 'l') => Array.from({ length: n }, (_, i) => ({ sel: `#r${i + 1}`, n: i + 1, side, pad: 2 }));

(async () => {
  const { browser, page } = await launch({ viewport: { width: 1200, height: 900 } });

  // 1) Wo werden Umgebungsvariablen eingetragen?
  await render(page, 'env-where', `<div id="cap" style="width:1000px"><div class="flow">
    <div class="box" id="w1"><b>${esc(T.w1)}</b><span>${esc(T.w1s)}</span></div><div class="arrow">→</div>
    <div class="box" id="w2"><b>${esc(T.w2)}</b><span>${esc(T.w2s)}</span></div><div class="arrow">→</div>
    <div class="box" id="w3" style="flex:2.3"><b>${esc(T.w3)}</b><span>${esc(T.w3s)}</span>
      <div class="form"><div style="font-weight:700;font-size:13px">${esc(T.w3f)}</div>
      <div><span class="f mono">PEER_URL</span><span class="f mono">https://10.0.0.2:8080</span></div>
      <div><span class="f mono">HEARTBEAT_URL</span><span class="f mono">https://hc-ping.com/…</span></div>
      <div><span class="f mono">LOG_ARCHIVE_DIRS</span><span class="f mono">/archive</span></div></div></div><div class="arrow">→</div>
    <div class="box" id="w4"><b>${esc(T.w4)}</b><span>${esc(T.w4s)}</span><div class="foot" style="font-style:normal">${esc(T.w4n)}</div></div>
  </div><div class="foot">${esc(T.schema)}</div></div>`,
  [{ sel: '#w1', n: 1 }, { sel: '#w2', n: 2 }, { sel: '#w3', n: 3 }, { sel: '#w4', n: 4 }]);

  // 2) Schreibweise
  await render(page, 'env-format', card(T.fmt, T.f), rowMarks(6));

  // 3) Active-Active: Prinzip
  await render(page, 'peer-plan', `<div id="cap" style="width:1000px">
    <div class="flow">
      <div class="node" id="nA"><b>${esc(T.nodeA)}</b><div class="ip">10.0.0.1</div><div class="app">${esc(T.node)} A<br><span class="nt">${esc(T.own)}</span></div></div>
      <div class="link" id="lk"><b>${esc(T.link)}</b><div class="line"></div><span class="mono">${esc(T.linkp)}</span></div>
      <div class="node" id="nB"><b>${esc(T.nodeB)}</b><div class="ip">10.0.0.2</div><div class="app">${esc(T.node)} B<br><span class="nt">${esc(T.own)}</span></div></div>
    </div>
    <div class="devs"><b>${esc(T.devs)}</b> · <span class="nt">${esc(T.poll)}</span><br>
      <span class="d">Encoder</span><span class="d">Decoder</span><span class="d">Switch</span><span class="d">DSP</span><span class="d">Projektor</span><span class="d">…</span></div>
    <div class="badges"><div class="badge" id="bk">${esc(T.key)}</div><div class="badge" id="bn">${esc(T.ntp)}</div></div>
  </div>`,
  [{ sel: '#nA', n: 1 }, { sel: '#nB', n: null }, { sel: '#lk', n: 2, pad: 6 }, { sel: '#bk', n: 3 }, { sel: '#bn', n: 4 }]);

  // 4) Active-Active: Variablen auf beiden Knoten
  const pv = (on, url, id) => `<div class="card col"><h2>${esc(on)}</h2><div class="sub">${esc(T.example)}</div><table>
    <tr id="${id}1"><td class="mono nm">PEER_URL</td><td class="mono val">${url}</td></tr>
    <tr id="${id}2"><td class="mono nm">PEER_KEY</td><td class="mono val">3f9c1a…e07b <span class="nt">(64)</span></td></tr>
    <tr id="${id}3"><td class="mono nm">PEER_TRAPS</td><td class="mono val">local</td></tr></table></div>`;
  await render(page, 'peer-vars', `<div id="cap" style="width:1040px"><div class="cols">${pv(T.onA, 'https://10.0.0.2:8080', 'a')}${pv(T.onB, 'https://10.0.0.1:8080', 'b')}</div>
    <div class="foot" style="font-style:normal">PEER_URL ${esc(T.other)} · PEER_KEY ${esc(T.same)} · PEER_TRAPS ${esc(T.mode)}</div></div>`,
  [{ sel: '#a1', n: 1, side: 'l', pad: 2 }, { sel: '#b1', pad: 2 }, { sel: '#a2', n: 2, side: 'l', pad: 2 }, { sel: '#b2', pad: 2 }, { sel: '#a3', n: 3, side: 'l', pad: 2 }, { sel: '#b3', pad: 2 }]);

  // 5) Active-Active: Reihenfolge
  await render(page, 'peer-steps', `<div id="cap" style="width:1040px"><div class="steps">${T.st.map(([h, m, s], i) =>
    `<div class="step" id="s${i + 1}"><div class="h">${esc(h)}</div><div class="m">${esc(m)}</div><div class="s">${esc(s)}</div></div>`).join('')}</div></div>`,
  [1, 2, 3, 4].map((n) => ({ sel: `#s${n}`, n })));

  // 6) Active-Active: Trap-Modi
  const mini = (m) => m === 'local'
    ? `<span class="p">${T.dev}</span><span class="a">→</span><span class="p on">A</span><span class="p off">B</span>`
    : m === 'both' ? `<span class="p">${T.dev}</span><span class="a">⇉</span><span class="p on">A</span><span class="p on">B</span>`
      : `<span class="p">${T.dev}</span><span class="a">→</span><span class="p on">A</span><span class="a">→</span><span class="p on">B</span>`;
  await render(page, 'peer-traps', `<div id="cap" style="width:1000px"><div class="cols">${T.tr.map(([m, a, b], i) =>
    `<div class="mode" id="m${i + 1}"><code>PEER_TRAPS=${m}</code><div class="mini">${mini(m)}</div><div class="m" style="font-weight:600">${esc(a)}</div><div class="nt">${esc(b)}</div></div>`).join('')}</div></div>`,
  [1, 2, 3].map((n) => ({ sel: `#m${n}`, n })));

  // 7) Variablen-Karten
  await render(page, 'hb-vars', card(T.hb, T.hbr), rowMarks(4));
  await render(page, 'net-vars', card(T.net, T.netr), rowMarks(3));
  await render(page, 'tls-vars', card(T.tls, T.tlsr), rowMarks(5));
  await render(page, 'fwd-vars', card(T.fwd, T.fwdr), rowMarks(2));
  await render(page, 'srv-vars', card(T.srv, T.srvr), rowMarks(5));
  await render(page, 'trap-vars', card(T.trap, T.trapr), rowMarks(4));
  await render(page, 'arch-vars', card(T.arch, T.archr), rowMarks(2));
  await render(page, 'ret-vars', card(T.ret, T.retr), rowMarks(3));
  await render(page, 'misc-vars', card(T.misc, T.miscr), [{ sel: '#r1', n: 1, side: 'l', pad: 2 }, { sel: '#r2', n: 2, side: 'l', pad: 2 }, { sel: '#r3', n: 3, side: 'l', pad: 2 }, { sel: '#r4', n: 4, side: 'l', pad: 2 }]);
  await browser.close();
})();
