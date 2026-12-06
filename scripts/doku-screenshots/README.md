# Bildschirmfotos für die Dokumentation

Die Bilder in [`docs/bilder`](../../docs/bilder) entstehen automatisch mit Playwright aus einer
Demo-Installation. So lassen sie sich nach Änderungen an der Oberfläche neu erzeugen.

## Ablauf

```bash
# 1. App mit leerem Datenverzeichnis starten (deutsche Oberfläche, ohne TLS)
DATA_DIR=/tmp/avdata TLS_MODE=off PORT=8080 cargo run --release &

# 2. Anmeldung und erzwungenen Passwortwechsel fotografieren (setzt das Demo-Passwort)
node scripts/doku-screenshots/a_login.js

# 3. Demo-Daten anlegen: Benutzer, Gruppen, Verbindungen, Geräte, Trap-/Mail-Einstellungen
node scripts/doku-screenshots/seed.js

# 4. Alle übrigen Bilder (oder nur einzelne Bereiche: main,conn,dev,disc,sec,help,ro)
node scripts/doku-screenshots/b_main.js
node scripts/doku-screenshots/b_main.js dev,disc

# 4b. Logging (Logviewer, Speicher & Archiv): App dafür mit LOG_ARCHIVE_DIRS=/tmp/arch-usb starten,
#     etwas Aktivität erzeugen (Fehl-Logins, Sitzungen) und zwei ältere Tage archivieren
node scripts/doku-screenshots/d_logs.js de      # docs/bilder/25–27 + static/help/de/logs*.png
node scripts/doku-screenshots/d_logs.js en      # bzw. fr: nur die Hilfe-Bilder

# 5. Bilder verkleinern (1800 px, 256 Farben)
python3 scripts/doku-screenshots/optimize.py docs/bilder
```

## Bilder für die eingebaute Hilfe (F1 → Anleitungen)

Die Hilfe zeigt eigene, enger zugeschnittene Bilder in der jeweiligen Sprache unter
[`static/help/<lang>`](../../static/help). Sie werden mit derselben Demo-Installation erzeugt:

```bash
# Hauptbilder je Sprache (Oberflächensprache und Browser-Locale werden umgestellt)
node scripts/doku-screenshots/c_help.js de
node scripts/doku-screenshots/c_help.js en
node scripts/doku-screenshots/c_help.js fr

# Anmeldung und Passwortwechsel brauchen eine frische Installation auf einem zweiten Port
DATA_DIR=/tmp/avfresh TLS_MODE=off PORT=8081 cargo run --release &
BASE=http://localhost:8081/ node scripts/doku-screenshots/login_help.js de   # bzw. en, fr

# Verkleinern (1200 px, 256 Farben)
python3 scripts/doku-screenshots/optimize.py static/help/de 1200
```

### Anleitungen zu Umgebungsvariablen (Schaubilder und Systemzustand)

```bash
# Variablen-Karten und Skizzen (keine laufende App nötig; zeigen bewusst nicht die Align-Oberfläche)
node scripts/doku-screenshots/f_env.js de      # bzw. en, fr → env-*, peer-*, *-vars.png

# Systemzustand mit zwei gekoppelten Knoten und Heartbeat (env-check, peer-ok, hb-ok):
# Aufbau der Testumgebung steht im Kopf von g_env.js (10.0.0.1/10.0.0.2 als Alias auf lo, NO_PROXY='*')
BASE=https://10.0.0.1:8080/ node scripts/doku-screenshots/g_env.js de
```

Die Selektoren in `c_help.js` nutzen die i18n-Schlüssel (`t()`), nicht deutsche Texte, damit
dasselbe Skript für alle Sprachen funktioniert. Die Bildnamen müssen zu `HELP_GUIDES` in
`static/app.js` passen.

`lib.js` stellt `mark()` bereit: roter Rahmen plus nummerierter Kreis um ein Element
(`side`: `tl`, `tr`, `l`, `r`, `b`). Die Nummern im Bild entsprechen den Schritten in den
Anleitungen.

## Demo-Umgebung für realistische Werte

Für die Bilder liefen zusätzlich (alles nur lokal, keine echten Geräte):

- **snmpd** (net-snmp) auf `127.0.0.4`, `127.0.0.5` und `127.0.0.6`, je mit eigener `sysDescr`
  (Q-SYS Core, Dante-Stagebox, NETGEAR-Switch) und Community `public`, dazu kleine TCP-Listener
  auf typischen Ports (22, 80, 443, 1710), damit Discovery und Überwachung echte Antworten bekommen.
- **Traps** per `snmptrap -v2c -c avtraps --clientaddr=127.0.0.5 127.0.0.1:1162 …`
  (`linkDown`/`linkUp`).
- Ein lokaler SMTP-Empfänger (aiosmtpd mit STARTTLS) für die Test-Mail.
- Sieben Tage Verlauf (eine Abfrage alle 5 Minuten mit einem Ausfall) direkt in die Tabelle
  `samples` von `monitoring.db` geschrieben.

Alle Namen, Adressen und Passwörter in den Skripten sind Demo-Werte.

## Lichtsteuerung (sACN/Art-Net) ohne Hardware

`light_sim.py` simuliert einen Art-Net-Node (10.77.0.2, antwortet auf ArtPoll mit RDM-Flag) und ein
sACN-Pult (10.77.0.3, Universen 1–3 und 7 plus Universe Discovery) in einem Netz-Namespace:

```bash
ip netns add lnode && ip link add vh0 type veth peer name vn0 && ip link set vn0 netns lnode
ip addr add 10.77.0.1/24 dev vh0 && ip link set vh0 up
ip netns exec lnode sh -c 'ip addr add 10.77.0.2/24 dev vn0; ip addr add 10.77.0.3/24 dev vn0; ip link set vn0 up; ip route add 224.0.0.0/4 dev vn0'
ip netns exec lnode python3 scripts/doku-screenshots/light_sim.py &
node scripts/doku-screenshots/e_light.js de                                   # docs/bilder/33, 34
for l in de en fr; do OUT=static/help/$l/ node scripts/doku-screenshots/e_light.js $l help; done   # disc-light.png
```
