# Firmware-Verteilung und Multi-LAN

## Firmware-Verteilung (TFTP/SFTP)

1. **Hochladen** (Admin): Firmware-Dialog öffnen, Gerätetyp und Version angeben, Datei wählen. Die App speichert die Datei unter `data/firmware/<typ>/<version>/` und berechnet die SHA-256-Prüfsumme.
2. **Empfohlene Version** pro Gerätetyp markieren (Stern). Der Pfad `current` zeigt immer auf diese Datei.
3. **Download-Server** wählen: Beim Hochladen unter **Bereitstellen für Geräte über** TFTP und/oder SFTP ankreuzen. Die gewählten Dienste starten sofort, ohne Neustart der App. Die Schalter **TFTP-Server** / **SFTP-Server** oben bei den Download-Adressen starten oder stoppen sie jederzeit (laufende Übertragungen laufen zu Ende). Die Wahl wird in `data/firmware_services.json` gespeichert und nach einem Neustart wiederhergestellt. Wird die letzte Firmware gelöscht, stoppen die Dienste wieder. Mit `TFTP_SERVER=on` bzw. `SFTP_SERVER=on` läuft ein Dienst fest und lässt sich in der App nicht ausschalten. Ports, Adressen und `TFTP_ALLOW` kommen weiter aus den Umgebungsvariablen; kann ein Port nicht geöffnet werden (z. B. belegt), zeigt der Dialog den Fehler.
4. Im Firmware-Dialog stehen die **IP-Adressen**, die im Gerät einzutragen sind, und pro Datei fertige URLs zum Kopieren.

| Dienst | Port (Standard) | Pfade | Anmeldung |
|---|---|---|---|
| TFTP | UDP 1069 (`TFTP_SERVER_PORT`) | `<typ>/<version>/<datei>`, `<typ>/current/<datei>` | keine; nur Clients aus `TFTP_ALLOW` |
| SFTP | TCP 2222 (`SFTP_SERVER_PORT`) | `/<typ>/<version>/<datei>`, `/<typ>/current/<datei>` | App-Benutzer (Passwort) oder SSH-Schlüssel |

Beide Server sind **nur lesend**: Schreibzugriffe werden abgelehnt, und SFTP sieht nur das
Firmware-Verzeichnis. Jeder Download erscheint mit Client-IP im Audit-Log. TFTP unterstützt
`blksize`/`tsize` und Wiederholungen, liest Dateien blockweise und erlaubt höchstens 32 gleichzeitige Übertragungen (4 pro Client-IP). Der Standard-Port 69 erfordert Root-Rechte, deshalb ist 1069 voreingestellt.

**Docker-Netzwerk:** Im Bridge-Modus zeigt die App nur interne Container-IPs, die die Geräte
nicht erreichen. Dann entweder `--network host` verwenden (empfohlen) oder die Controller-IPs
in `PUBLIC_HOSTS` eintragen und die Ports veröffentlichen (`-p 1069:1069/udp -p 2222:2222`).

## Mehrere Netzwerke (Multi-LAN)

Der Align Controller hat mehrere Netzwerkschnittstellen, die ihre Adressen meist per DHCP beziehen.

- **Ausgehend:** Im Verbindungsdialog unter „Schnittstelle (optional)“ eine Schnittstelle wählen. Die Verbindung wird dann per `SO_BINDTODEVICE` an diese Schnittstelle gebunden. Das bleibt auch bei wechselnden DHCP-Adressen stabil. Leer bedeutet: automatisches Routing.
- **Netzwerk-Discovery:** Im Discovery-Dialog unter „Schnittstelle“ wählen, in welchem LAN gesucht wird. Das Subnetz der Schnittstelle wird als Ziel eingetragen (höchstens ein /22, also 1024 Adressen) und lässt sich anpassen. Alle Proben laufen per `SO_BINDTODEVICE` über diese Schnittstelle; „+ Verbindung“ übernimmt sie in die neue Verbindung.
- **Eingehend:** `WEB_LISTEN_ADDRS`, `SFTP_LISTEN_ADDR` und `TFTP_LISTEN_ADDR` beschränken die Dienste auf bestimmte IP-Adressen (kommagetrennt). Für jede Adresse öffnet die App einen eigenen Socket. Nicht vorhandene Adressen werden mit Warnung übersprungen; ist keine vorhanden, lauscht die App auf allen Adressen.
- **WLAN:** WLAN-Schnittstellen (z. B. `wlan0`, `wlp2s0`) werden wie LAN-Schnittstellen behandelt und in allen Auswahllisten mit „WLAN“ gekennzeichnet (erkannt über `/sys/class/net/<name>/wireless`, sonst am Namen). Die Discovery mit „automatisch“ sucht in allen LAN- und WLAN-Subnetzen zugleich, tritt den Multicast-Gruppen (mDNS, SAP, QDP, sACN, AMX) auf jeder Schnittstelle bei und verlängert für Ziele hinter WLAN die Wartezeiten (TCP 1,5 s statt 0,4 s, SNMP 1,6 s statt 0,8 s, passive Proben 5,5 s statt 3,5 s). Virtuelle Schnittstellen (Docker-Bridges, veth, VPN) bleiben bei „automatisch“ außen vor.
- Für beides muss der Container die echten Schnittstellen sehen, also mit `--network host` laufen.

---
[← Zurück zum Handbuch](../README.md)
