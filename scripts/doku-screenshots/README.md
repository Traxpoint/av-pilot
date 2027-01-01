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

Alle Skripte nehmen jede Oberflächensprache (`de en fr it pl es cs da sv fi`, Locale aus `LOCALES` in
`lib.js`). Texte, die die Skripte selbst in Bilder schreiben (Schaubilder in `f_env.js`/`n_install.js`,
Demo-Eingaben), stehen für de/en/fr in den Skripten und für it/pl/es/cs/da/sv/fi/nl in `bildtexte.json`.
Bilder für `docs/bilder` entstehen nur für de und en.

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

### Übersicht, Suche und Mehrfachauswahl (Anleitung 36, F1-Anleitung „ux“)

```bash
# je Sprache: static/help/<lang>/ux-home.png, ux-search.png, ux-bulk.png; de/en zusätzlich docs/bilder/96–98
node scripts/doku-screenshots/v_ux.js de        # bzw. en, fr, it, pl, es, cs, da, sv, fi, nl
python3 scripts/doku-screenshots/optimize.py static/help/de 1200
python3 scripts/doku-screenshots/optimize.py docs/bilder
```

Das Skript lädt das Demo-Szenario „Leitstelle“. Für Bild 1 und 3 sollte mindestens ein Gerät einen
offenen, nicht quittierten Alarm haben (Szenario bei Bedarf entfernen und neu laden).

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

## Codecs und Steuerungen (Crestron, AMX SVSI, Matrox, Lightware) ohne Hardware

`platform_sim.py` simuliert in einem Netz-Namespace einen Crestron DM-NVX-E30 (10.78.0.2) und CP4
(10.78.0.3) mit Autodiscovery (UDP 41794) und CIP-Port, einen SVSI-Encoder und -Decoder (10.78.0.4/5,
`getStatus` auf TCP 50002), einen Lightware UBEX (10.78.0.6, LW3 auf TCP 6107) und einen AMX NX-2200
(10.78.0.7, Beacon UDP 9131 + ICSP 1319). Ein zweiter Namespace mit Matrox-MAC (00:20:fc:…) steht für
ein Matrox-Gerät (10.78.0.8). Beide hängen an einer Bridge, damit ein Scan alle sieht:

```bash
ip link add br-sim type bridge && ip link set br-sim up && ip addr add 10.78.0.1/24 dev br-sim
ip netns add pnode && ip link add ph0 type veth peer name pn0 && ip link set pn0 netns pnode
ip link set ph0 master br-sim && ip link set ph0 up
ip netns exec pnode sh -c 'for i in 2 3 4 5 6 7; do ip addr add 10.78.0.$i/24 brd 10.78.0.255 dev pn0; done; ip link set pn0 up; ip route add 224.0.0.0/4 dev pn0'
ip netns add mnode && ip link add mh0 type veth peer name mn0 && ip link set mn0 netns mnode
ip link set mh0 master br-sim && ip link set mh0 up
ip netns exec mnode sh -c 'ip link set mn0 address 00:20:fc:12:34:56; ip addr add 10.78.0.8/24 dev mn0; ip link set mn0 up'
ip netns exec pnode python3 scripts/doku-screenshots/platform_sim.py &
ip netns exec mnode python3 -m http.server --bind 10.78.0.8 80 &
node scripts/doku-screenshots/e_platforms.js de                                   # docs/bilder/35, 36
for l in de en fr; do OUT=static/help/$l/ node scripts/doku-screenshots/e_platforms.js $l help; done   # disc-plat.png
```

Die Antworten folgen den Hersteller-Dokumentationen; echte Geräte können abweichen.

## Eigene AV-Standards ohne Hardware

`custom_sim.py` simuliert ein Gerät mit eigenem Protokoll auf `127.0.0.10` (Loopback, kein Root nötig):
TCP 7000 mit Banner `VWX-OS 2.1 videowall-x control ready` und HTTP 8081 mit `/api/info`
(`{"product":"VideoWall X"}`, Header `Server: vwx-httpd`). `e_custom.js` legt damit den Standard
„VideoWall X“ an (Port 7000 + Stichwort + HTTP-Kennung, „alle Merkmalsarten“), testet ihn, findet das
Gerät in der Discovery und zeigt es im Baum:

```bash
python3 scripts/doku-screenshots/custom_sim.py &
node scripts/doku-screenshots/e_custom.js de                                   # docs/bilder/37–40
for l in de en fr; do OUT=static/help/$l/ node scripts/doku-screenshots/e_custom.js $l help; done   # cstd*.png
```

## LAN und WLAN ohne Hardware

`wlan_sim.py` stellt je Adresse einen SSH-Banner (TCP 22), den NDI-Port 5960 und eine mDNS-Antwort
(`_ndi._tcp`, Legacy-Unicast) bereit. Zwei Namespaces bilden ein LAN (`lansim0`, 10.78.0.0/24) und ein
WLAN (`wlan9`, 10.79.0.0/24) nach; der Name `wlan9` wird als WLAN erkannt, das veth `lansim0` per
`NETIF_KINDS` als LAN markiert. Geprüft wird, dass „automatisch“ beide Netze zugleich durchsucht und
die mDNS-Anfrage in beide Netze geht. Funk-Latenz lässt sich mit `tc qdisc add dev wlan9 root netem
delay 300ms` nachbilden, wo das Kernelmodul `sch_netem` vorhanden ist.

```bash
ip netns add simlan && ip netns add simwlan
ip link add lansim0 type veth peer name lanpeer && ip link set lanpeer netns simlan
ip link add wlan9 type veth peer name wlanpeer && ip link set wlanpeer netns simwlan
ip addr add 10.78.0.1/24 dev lansim0 && ip link set lansim0 up
ip addr add 10.79.0.1/24 dev wlan9 && ip link set wlan9 up
ip netns exec simlan sh -c 'ip link set lo up; ip link set lanpeer up; for i in 2 3; do ip addr add 10.78.0.$i/24 dev lanpeer; done; ip route add default dev lanpeer'
ip netns exec simwlan sh -c 'ip link set lo up; ip link set wlanpeer up; for i in 2 3 4; do ip addr add 10.79.0.$i/24 dev wlanpeer; done; ip route add default dev wlanpeer'
ip netns exec simlan python3 scripts/doku-screenshots/wlan_sim.py 10.78.0.2 "Encoder Saal" 10.78.0.3 "Decoder Saal" &
ip netns exec simwlan python3 scripts/doku-screenshots/wlan_sim.py 10.79.0.2 "Kamera WLAN" 10.79.0.3 "Tablet Regie" 10.79.0.4 "Decoder Foyer" &
# App mit NETIF_KINDS=lansim0=wired starten, dann:
node scripts/doku-screenshots/e_wlan.js de                                     # docs/bilder/41, 42 (+ 43 zur Kontrolle)
```

## Firmware-Installation (k_fwinstall.js)

`sudo ./fw_device_sim.sh` legt ein simuliertes Gerät hinter der Schnittstelle `wlan9` an (SSH mit
BusyBox-TFTP/curl und eine simulierte Hersteller-API auf Port 8081). App mit
`NETIF_KINDS=wlan9=wireless TLS_MODE=off` starten, Firmware hochladen, Gerät `10.77.0.20` mit Zugang
`fwtest` / `Geraet-2026` anlegen, Vorlagen aus „Beispiel einfügen“ anpassen und ein paar Installationen
laufen lassen; dann `node k_fwinstall.js de|en|fr` (Bilder 56–59, für die Hilfe als `fw-repo`,
`fw-install`, `fw-template`, `fw-log` nach static/help/<lang>/ kopieren und mit optimize.py auf 1200 px bringen).
