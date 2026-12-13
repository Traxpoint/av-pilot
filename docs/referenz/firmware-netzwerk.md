# Firmware-Verteilung und Multi-LAN

## Firmware-Verteilung (TFTP/SFTP)

1. **Hochladen** (Admin): Firmware-Dialog öffnen, Gerätetyp und Version angeben, Datei wählen. Die App speichert die Datei unter `data/firmware/<typ>/<version>/` und berechnet die SHA-256-Prüfsumme.
2. **Empfohlene Version** pro Gerätetyp markieren (Stern). Der Pfad `current` zeigt immer auf diese Datei.
3. **Download-Dienste je Netzwerkschnittstelle** schalten: Oben im Firmware-Dialog listet die Tabelle der Download-Adressen jede Schnittstelle (LAN, WLAN, VLAN …) mit ihren IPv4-Adressen und je einem Schiebeschalter für **TFTP** und **SFTP**. Jede eingeschaltete Instanz bindet an die Adresse(n) ihrer Schnittstelle und – soweit der Kernel es erlaubt – per `SO_BINDTODEVICE` an die Schnittstelle selbst; sie bedient also nur das LAN dieser Schnittstelle, auch Antworten verlassen nur diese Karte. So lassen sich z. B. auf allen 6 Ports des Align Controllers getrennte TFTP-/SFTP-Instanzen betreiben (Obergrenze je Dienst `FW_SERVICE_MAX_IFACES`, Standard 6). Port und `TFTP_ALLOW` gelten für alle Instanzen. **DHCP:** Alle 10 s prüft die App die Adressen; ändert sich eine, bindet die Instanz neu, fehlt sie (Kabel ab, DHCP ausstehend), zeigt der Schalter **wartet auf Adresse** und die Instanz startet, sobald eine Adresse da ist. Beim Hochladen starten die Schiebeschalter **Bereitstellen für Geräte über** TFTP/SFTP auf allen LAN-/WLAN-Schnittstellen, falls der Dienst noch nirgends läuft. Die Wahl steht in `data/firmware_services.json` (ältere Einstellungen „an“ gelten als „auf allen LAN-/WLAN-Schnittstellen“) und gilt nach einem Neustart weiter. Wird die letzte Firmware gelöscht, stoppen alle Instanzen. Mit `TFTP_SERVER=on` bzw. `SFTP_SERVER=on` läuft ein Dienst fest auf `TFTP_LISTEN_ADDR`/`SFTP_LISTEN_ADDR` (Standard alle Adressen), seine Schalter sind gesperrt. Kann ein Port nicht geöffnet werden (z. B. belegt), zeigt die Zeile den Fehler (Maus darüber).

   ![Firmware-Dialog: TFTP und SFTP je Netzwerkschnittstelle](../bilder/52-firmware-je-schnittstelle.png)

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

## Firmware auf Geräten installieren (seit v1.54)

- **Bis zu 5 Versionen je Gerätetyp**; eine 6. wird mit HTTP 409 abgelehnt. Firmware in geplanten oder laufenden Installationen ist gegen Löschen gesperrt.
- **Reiter Installation** (Admins): Firmware-Version, Geräte, Befehlsvorlage, Controller-Schnittstelle (automatisch = Weg zum Gerät über LAN oder WLAN, oder fest) und Zeitpunkt (sofort/geplant). Je Gerät ein Auftrag, max. 4 parallel, je Gerät einer; über 60 min verpasste Aufträge laufen nicht („Verpasst“). Läuft TFTP/SFTP auf der gewählten Schnittstelle nicht, wird der Dienst dort gestartet.
- **Befehlsvorlagen**: SSH-Befehl (Gerätezugang: Benutzer + Login-Passwort, Exit-Code 0 = Erfolg) oder HTTP-API-Aufruf (2xx = Erfolg, optional Basic-Auth und selbstsignierte Zertifikate). Platzhalter `{url}`, `{tftp_url}`, `{sftp_url}`, `{http_url}`, `{server}`, `{tftp_port}`, `{sftp_port}`, `{path}`, `{file}`, `{version}`, `{type}`, `{sha256}`, `{size}`, `{host}`, `{device}`, `{user}`. HTTP-Downloads über Einmal-Link `/fwdl/<token>/<datei>` (ohne Anmeldung, gültig bis 2 h nach Auftragsende).
- **Installationsprotokoll**: jeder Schritt inkl. Geräteausgabe und Downloads durch das Gerät (TFTP/SFTP/HTTP); Export CSV/JSONL/.log, je Auftrag `.log`. Speicherort `data/firmware_install.json` (1000 Aufträge/365 Tage), App-Log-Kategorie *firmware*.
- API (Admins): `GET/POST /api/firmware/install`, `GET /api/firmware/install/{id}`, `…/{id}/log`, `POST …/{id}/cancel`, `…/{id}/retry`, `GET /api/firmware/install/export?format=csv|jsonl|log&status=&q=&from=&to=`, `POST /api/firmware/templates`, `DELETE /api/firmware/templates/{id}`.
- **Docker-Bridge-Modus**: „automatisch“ findet dann nur die Container-Adresse und bricht mit Hinweis ab; `--network host` verwenden.

Schritt für Schritt: [Anleitung 23](../anleitungen/23-firmware-installation.md).

## Mehrere Netzwerke (Multi-LAN)

Der Align Controller hat mehrere Netzwerkschnittstellen, die ihre Adressen meist per DHCP beziehen.

- **Ausgehend:** Im Verbindungsdialog unter „Schnittstelle (optional)“ eine Schnittstelle wählen. Die Verbindung wird dann per `SO_BINDTODEVICE` an diese Schnittstelle gebunden. Das bleibt auch bei wechselnden DHCP-Adressen stabil. Leer bedeutet: automatisches Routing.
- **Netzwerk-Discovery:** Im Discovery-Dialog unter „Schnittstelle“ wählen, in welchem LAN gesucht wird. Das Subnetz der Schnittstelle wird als Ziel eingetragen (höchstens ein /22, also 1024 Adressen) und lässt sich anpassen. Alle Proben laufen per `SO_BINDTODEVICE` über diese Schnittstelle; „+ Verbindung“ übernimmt sie in die neue Verbindung.
- **Eingehend:** `WEB_LISTEN_ADDRS`, `SFTP_LISTEN_ADDR` und `TFTP_LISTEN_ADDR` beschränken die Dienste auf bestimmte IP-Adressen (kommagetrennt). Für jede Adresse öffnet die App einen eigenen Socket. Nicht vorhandene Adressen werden mit Warnung übersprungen; ist keine vorhanden, lauscht die App auf allen Adressen.
- **WLAN:** WLAN-Schnittstellen (z. B. `wlan0`, `wlp2s0`) werden wie LAN-Schnittstellen behandelt und in allen Auswahllisten mit „WLAN“ gekennzeichnet (erkannt über `/sys/class/net/<name>/wireless`, sonst am Namen). Die Discovery mit „automatisch“ sucht in allen LAN- und WLAN-Subnetzen zugleich, tritt den Multicast-Gruppen (mDNS, SAP, QDP, sACN, AMX) auf jeder Schnittstelle bei und verlängert für Ziele hinter WLAN die Wartezeiten (TCP 1,5 s statt 0,4 s, SNMP 1,6 s statt 0,8 s, passive Proben 5,5 s statt 3,5 s). Virtuelle Schnittstellen (Docker-Bridges, veth, VPN) bleiben bei „automatisch“ außen vor.
- Für beides muss der Container die echten Schnittstellen sehen, also mit `--network host` laufen.

---
[← Zurück zum Handbuch](../README.md)
