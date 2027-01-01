# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> AV Pilot

**[Deutsch](README.md) | [English](README.en.md)**

**AV-Geräte Verbindungsmanager und Überwachung für den NETGEAR Align Controller.**

> [!IMPORTANT]
> **Align Controller nur über den NETGEAR Align AppHub.** Die Downloads in diesem Repository
> (`.app`/ZIP, Container-Image, Linux-Pakete) lassen sich **nicht** auf dem NETGEAR Align Controller
> installieren. Apps für den Align Controller gibt es ausschließlich über den **NETGEAR Align AppHub**;
> AV Pilot ist dort noch nicht verfügbar. Die Downloads hier sind für andere Docker-Hosts und
> Linux-Rechner ([Details](#installation-auf-dem-netgear-align-controller)).

[![Release](https://img.shields.io/github/v/release/Traxpoint/av-pilot?label=Release)](https://github.com/Traxpoint/av-pilot/releases)
[![Lizenz: GPL-3.0](https://img.shields.io/badge/Lizenz-GPL--3.0-blue)](LICENSE)

AV Pilot bündelt alles, was Sie im Alltag mit AV- und Netzwerkgeräten brauchen, in einer
Web-Oberfläche: **Zugang** zu jedem Gerät per SSH, Telnet, RDP oder VNC direkt im Browser,
ein **Geräte-Inventar**, das AV-Standards wie Dante, NDI, AES67, ST 2110, IPMX oder SDVoE und Lichtsteuerung wie sACN und Art-Net erkennt, Codecs und Mediensteuerungen von Crestron (DM NVX), AMX SVSI, Matrox und Lightware zuordnet,
**Überwachung** per SNMP mit Verlauf und **Benachrichtigung** per E-Mail bei SNMP-Traps.
AV Pilot läuft als Docker-Container (Image in der GitHub Container Registry, für den **NETGEAR Align
Controller (GB406)** vorbereitet) – oder ohne Docker als **Linux-Paket** (.deb/.rpm).
Geschrieben in Rust, läuft komplett offline.

![Geräte & Überwachung: Gerätebaum mit erkannten AV-Standards](docs/bilder/08-geraetebaum.png)

**Downloads:** [Releases](https://github.com/Traxpoint/av-pilot/releases) ·
**Handbuch:** [docs](docs/README.md) · **Änderungen:** [CHANGELOG](CHANGELOG.md) ·
**Sicherheit:** [SECURITY.md](SECURITY.md)

## Inhalt

- [Was AV Pilot kann](#was-av-pilot-kann)
- [Schnellstart (Docker)](#schnellstart-docker)
- [Installation unter Linux (.deb, .rpm)](#installation-unter-linux-deb-rpm)
- [Installation auf dem NETGEAR Align Controller](#installation-auf-dem-netgear-align-controller)
- [Handbuch mit Schritt-für-Schritt-Anleitungen](#handbuch-mit-schritt-für-schritt-anleitungen)
- [Nachschlagen](#nachschlagen)
- [Entwicklung](#entwicklung)
- [Lizenz und Drittanbieter-Komponenten](#lizenz-und-drittanbieter-komponenten)

## Was AV Pilot kann

| Bereich | Funktionen |
|---|---|
| **Verbindungen** | SSH-Terminal (auch Dropbear), Telnet mit Auto-Login, RDP und VNC als Remote-Desktop im Browser-Tab; Gruppen, Filter, Verbindungstest, Bastion/ProxyJump, Host-Key-Prüfung |
| **Arbeiten am Gerät** | geteilte Terminals mit Broadcast, Makro- und Skript-Bibliothek mit Ordnern (Import/Export als .txt, .json oder ohne Endung), Post-Login-Befehle, Multi-Exec auf bis zu 20 Geräten, SFTP-Dateimanager, SSH-Schlüssel, Port-Weiterleitungen |
| **Geräte-Inventar** | Fest höchstens **500 Geräte** (Zähler „x / 500“); Gerätebaum mit Gruppen und Unterordnern; Erkennung von NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS und AirPlay sowie der Lichtsteuerung (sACN, Art-Net, RDM/RDMnet, OSC, KiNET, MA-Net) und der Codecs/Steuerungen von Crestron NVX, AMX SVSI, Matrox und Lightware, dazu AES70/OCA, PTP, ST 2022, JPEG XS, SRT, ONVIF, PJLink, VISCA over IP, Google Cast, UPnP/SSDP, LLDP, PosiStageNet, RTP-MIDI, Ember+, MVR-xchange und KNXnet/IP – jeweils mit eigenem Symbol und Erklärung, dazu **Version/Variante**, soweit erkennbar (z. B. NDI 6, NDI\|HX3, Dante im AES67-Modus, Milan, ST 2110-20/-30, IS-05 v1.1, ONVIF-Profil, PJLink-Klasse, PTP-Profil, Art-Net 4, KNX Routing/Tunneling); **eigene Standards** mit Name und Erkennungsmerkmalen (Ports, mDNS, MAC-Präfix, Stichwörter, sysObjectID, HTTP); Gerätebaum auch als Reiter **Geräte** in der Seitenleiste, ein Klick verbindet; **Gerätedaten im Hauptfenster** als Tab: Werte, Erreichbarkeit und Auswertung der Verfügbarkeit (24 h/7/30/90 Tage, Ausfälle, MTTR/MTBF); Geräte & Überwachung als eigenes, verschieb- und größenveränderbares Fenster (minimieren, maximieren), neben dem die App bedienbar bleibt; **Statusanzeige** `/status` für Wand- und Leitstellenbildschirme mit widerrufbarem Anzeige-Link und 26 Widgets (Verfügbarkeit, Ausfall-Zeitleiste, Temperaturen, PoE, PTP, Projektoren …), Auswahl je Benutzer und je Anzeige-Link; **Inventarliste nach Gruppen** mit Anzahl je Gruppe, als CSV (Excel) oder PDF |
| **Discovery** | Reiter im Fenster Geräte & Überwachung: Subnetz-Scan mit Banner-Erkennung, SNMP v1/v2c/v3, mDNS/DNS-SD, SAP/SDP und Q-SYS-Discovery; über LAN und WLAN gleichzeitig; Treffer per Klick ins Inventar |
| **Überwachung** | SNMP- und TCP-Abfragen im Intervall, Erreichbarkeitsprüfung für jedes Gerät (grüner/roter Punkt im Baum), Verfügbarkeit, Ausfälle und Antwortzeit für 24 h bis 90 Tage in einer eingebetteten SQLite-Datenbank mit Wartungsansicht |
| **Logging** | alle Aktivitäten der App im Log-Ansicht (nur Admins): Filter nach Kategorie, Level, Ereignistyp, Benutzer und Text, „nur gleichartige Einträge“ per Klick, Live-Ansicht, CSV-/JSONL-Export; höchstens 30 Tage oder 1 GB, ältere Logs gzip-komprimiert auf USB-Laufwerk oder zusätzliche SSD |
| **Schwellwerte & Alarme** | SNMP-Messwerte (CPU, RAM, Flash, Temperatur, Lüfter, Netzteil, Bandbreite, Fehler, Multicast, PoE, IGMP, PTP) mit Warn-/Kritisch-Schwellen, Vorlagen je Gerätetyp (Switch, Audio, Video, DSP, Server), Abfrageintervall global, je Gruppe oder Gerät; Alarme in der App und per E-Mail mit Hysterese und Drosselung, Wartungsmodus |
| **Alarmierung** | SNMP-Trap-Empfänger (v1/v2c/v3), nur verifizierte Traps, E-Mail-Benachrichtigung mit Filtern und Drosselung |
| **Firmware** | Firmware-Ablage mit Prüfsummen, TFTP- und SFTP-Server (nur lesen) je Netzwerkschnittstelle zur Verteilung an AV-Geräte; **Installation auf Geräten** per SSH oder HTTP-API, sofort oder geplant, über LAN oder WLAN, mit Installationsprotokoll |
| **Streams ansehen** | Video- und Ton-Streams je Gerät (NMOS, ONVIF, SAP/SDP, NDI, von Hand) mit einem Klick in **VLC** auf dem eigenen Rechner; der passende Player-Helfer für Windows, macOS oder Linux wird als ZIP mit Installer angeboten und bietet VLC an, falls es fehlt |
| **Handbücher** | Datenblätter und Handbücher je Hersteller und Modell als Reiter am Gerät, auch offline verfügbar |
| **Sicherheit** | Login-Pflicht, Benutzergruppen mit Admin-Recht, 2FA (TOTP), LDAP/Active Directory, Single Sign-On (OIDC), verschlüsselter Tresor pro Benutzer, Audit-Log mit SIEM-Export, HTTPS, DSGVO-Funktionen |
| **Sicherung & Update** | verschlüsselte Komplett-Sicherung (Download, USB/SSD, Wiederherstellung, Umzug); automatische Sicherung vor jedem Update mit Wartebetrieb, bis sie fertig ist; Export und Archive der Verbindungsdaten |
| **Zertifikate** | eigene Zertifizierungsstelle (X.509) für die Weboberfläche und für Geräte, keine Browserwarnungen mehr; **SSH-CA** mit kurzlebigen SSH-Zertifikaten je Rolle und Host-Zertifikaten für Geräte mit OpenSSH |
| **Demo-Szenarien** | fertige Beispiel-Installationen (Leitstelle, TV-Sender, Konferenz, Arena …) mit simulierten Geräten, Verlauf und Alarmen für Vorführungen und Schulungen |
| **Einstellungen** | Admin-Menü mit allen Parametern der App, auch sämtlichen Umgebungsvariablen: Herkunft (Standard/Umgebung/Admin-Menü), Prüfung, Neustart per Klick; Änderungen am Netzwerkzugang müssen nach dem Neustart bestätigt werden, sonst kommen die alten Werte zurück |
| **Einrichtungsassistent** | Führt Admins nach der ersten Anmeldung durch Rahmenbedingungen und erste Einstellungen (zweiter Admin + 2FA, externe Sicherung, E-Mail-Alarme, Netzwerk, Geräte, Überwachung, Traps); prüft je Schritt selbst, was schon erledigt ist, jederzeit wieder unter Einstellungen → Weitere Einstellungen in der App |
| **Oberfläche** | Deutsch, Englisch, Französisch, Italienisch, Polnisch, Spanisch, Tschechisch, Dänisch, Schwedisch, Finnisch, Niederländisch; hell/dunkel/wie System und Barrierefreiheits-Modus (hohe Kontraste, Terminal für Screenreader), alles pro Benutzer im Benutzermenü ([Anleitung 30](docs/anleitungen/30-persoenliche-einstellungen.md)); komplett per Tastatur bedienbar; Multi-LAN für die mehreren Netzwerkschnittstellen des Controllers, auch WLAN |

Benutzer ohne Admin-Recht sehen Geräte, Status, Verlauf und Traps nur lesend; alles Weitere
unter [Rollen auf einen Blick](docs/README.md#rollen-auf-einen-blick). Alle Funktionen im Detail:
[Funktionsübersicht](docs/referenz/funktionen.md).

## Schnellstart (Docker)

Fertige Images liegen ab v1.61.0 in der GitHub Container Registry (`ghcr.io/traxpoint/av-pilot`, linux/amd64):

```bash
docker run -d --restart unless-stopped --name av-pilot \
  -p 8080:8080 \
  -v avpilot-data:/data \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

Ohne Registry-Zugang (offline) gibt es dasselbe Image als `.app`-Datei in den
[Releases](https://github.com/Traxpoint/av-pilot/releases) (ZIP entpacken). Die `.app` ist ein
gzip-komprimierter `docker save`-Tarball für beliebige Docker-Hosts: `docker load -i av-pilot-<version>.app`,
danach wie oben mit `av-pilot:<version>` starten.

**Signatur prüfen** (ab v1.61.0): Die Images sind mit [cosign](https://github.com/sigstore/cosign) signiert.
Der öffentliche Schlüssel ist [`cosign.pub`](cosign.pub) (SHA-256 des Schlüssels
`7778af8abc007827660c0dcbc9405f84f2370c6494b43323a71b80254ed164ef`). Digest aus
`av-pilot-<version>-image.txt` im Release einsetzen:

```bash
cosign verify --key cosign.pub --insecure-ignore-tlog=true ghcr.io/traxpoint/av-pilot@sha256:<digest>
```

Alternativ selbst bauen: `docker build -t av-pilot .`

Für den 24/7-Betrieb NTP am Align Controller einschalten und optional einen externen Heartbeat
(`HEARTBEAT_URL`) setzen; AV Pilot überwacht sich selbst und meldet Störungen per Mail
([24/7-Betrieb](docs/referenz/geraete-snmp.md#247-betrieb-und-selbstüberwachung)). Mit einem
zweiten Align Controller laufen zwei Instanzen als Active-Active-Paar (`PEER_URL`, `PEER_KEY`,
[Redundanz](docs/referenz/geraete-snmp.md#active-active-redundanz-zweiter-align-controller-seit-v140)).

Danach im Browser **`https://localhost:8080`** öffnen, die Zertifikatswarnung einmalig bestätigen,
mit **`admin` / `password`** anmelden und ein eigenes Passwort vergeben
([Anleitung 1](docs/anleitungen/01-erste-anmeldung.md)).

Empfohlen für den Betrieb (alle Netzwerkschnittstellen, Discovery mit Multicast, Firmware-Server
und SNMP-Traps):

```bash
docker run -d --restart unless-stopped --name av-pilot --network host \
  -e TFTP_SERVER=on -e SFTP_SERVER=on \
  -v avpilot-data:/data \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

Eigenes Zertifikat, z. B. von der internen CA:

```bash
docker run -d --restart unless-stopped --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /pfad/zu/certs:/certs:ro \
  -e TLS_CERT=/certs/server.crt -e TLS_KEY=/certs/server.key \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

Log-Archiv auf einem USB-Laufwerk oder einer zusätzlichen SSD (Schreibrecht für UID 10001,
siehe [Anleitung 10](docs/anleitungen/10-logging.md#externen-speicher-einbinden-usb-laufwerk-zusätzliche-ssd)):

```bash
docker run -d --restart unless-stopped --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /media/usb:/archive \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

Alle Einstellungen: [Konfiguration](docs/referenz/konfiguration.md).

## Installation unter Linux (.deb, .rpm)

Seit v1.60 hängt an jedem [Release](https://github.com/Traxpoint/av-pilot/releases) neben dem Container-Image
auch AV Pilot als Linux-Paket – ohne Docker, mit denselben Funktionen:

| System | Datei | Installation |
|---|---|---|
| Debian, Ubuntu | `av-pilot_<version>-1_amd64.deb` | `sudo apt install ./av-pilot_<version>-1_amd64.deb` – Dienst `av-pilot` läuft sofort |
| Red Hat, Rocky, Alma, Fedora | `av-pilot-<version>-1.x86_64.rpm` | `sudo dnf install ./av-pilot-<version>-1.x86_64.rpm` – Dienst `av-pilot` läuft sofort |
| andere Linux (x86_64, glibc ≥ 2.28) | `av-pilot-<version>-linux-x86_64.tar.gz` | entpacken, `./av-pilot-starten.sh` |

Danach `https://<rechner>:8080` öffnen und mit `admin` / `password` anmelden. Daten in `/var/lib/av-pilot`,
Einstellungen in `/etc/av-pilot/av-pilot.env`. Im Anwendungsmenü von KDE, GNOME und XFCE erscheint **AV Pilot**
(öffnet die Oberfläche im Browser; tar.gz: einmal `./install-desktop.sh`). Windows und macOS: per Docker (Docker Desktop) mit dem Container-Image,
siehe [Schnellstart](#schnellstart-docker). Schritt für Schritt: [Anleitung 28](docs/anleitungen/28-installation-linux.md).

## Installation auf dem NETGEAR Align Controller

Der Align Controller (GB406) ist eine Docker-Appliance; Apps laufen dort je in einem eigenen
Docker-Container und werden unter **Apps** (Align AppHub) verwaltet. Fremd-Apps brauchen nach den ersten
3 Monaten die App-Lizenz des Controllers (*Settings → Configuration → App Licenses*).

**Stand: AV Pilot ist noch nicht im Align AppHub und lässt sich deshalb noch nicht auf dem Controller
installieren.** **v1.61.0 ist die erste Version, die die technischen Anforderungen des Align AppHub an
App-Images erfüllt** ([Anleitung 29](docs/anleitungen/29-align-apphub.md)).
Frühere Versionen erfüllen sie nicht. Der Controller nimmt nur Pakete an, die NETGEARs Align AppHub selbst erzeugt
(*Export as USB Installed Image*, eigenes verschlüsseltes Format). Die `.app`-Datei aus den Releases ist
ein gewöhnliches Docker-Image und wird unter **Apps → Offline Install** mit „Unable to install
application“ abgelehnt (getestet auf einem GB406, Dezember 2026).

Jedes Release stellt das Container-Image `ghcr.io/traxpoint/av-pilot:<version>` (linux/amd64) bereit;
Referenz und sha256-Digest stehen in den Release-Notes und in `av-pilot-<version>-image.txt`.
Bis AV Pilot im AppHub verfügbar ist, läuft es auf einem anderen Rechner im selben Netz
([Linux-Paket](#installation-unter-linux-deb-rpm) oder Docker).

Die Datei `app.json` beschreibt Ports, Volume und Umgebungsvariablen.
Alle Umgebungsvariablen lassen sich seit v1.59 auch im Admin-Menü **Einstellungen** (Zahnrad) setzen,
ohne die App-Verwaltung des Controllers ([Anleitung 27](docs/anleitungen/27-einstellungen.md)).
Welche Einstellungen per Umgebungsvariable gesetzt werden und wie, zeigt
[Anleitung 12](docs/anleitungen/12-umgebungsvariablen.md).
**Update:** vorher unter **Sicherung & Archiv** eine Komplett-Sicherung erstellen und herunterladen,
dann die neue Version bei der **bestehenden** App einspielen (nicht vorher deinstallieren). Beim ersten
Start sichert die neue Version die alten Daten automatisch und übernimmt sie dann. Ablauf, Prüfung und
Rückweg: [Anleitung 22](docs/anleitungen/22-sicherung-und-update.md).

Die `.app`-Datei (für Docker-Hosts ohne Registry-Zugang) selbst bauen:

```bash
./build-app.sh        # erzeugt dist/av-pilot-<version>.app
```

**Download prüfen:** Jedes Release enthält die Datei `SHA256SUMS`. ZIP und `SHA256SUMS` in denselben
Ordner laden und prüfen:

```bash
sha256sum -c SHA256SUMS
```

Unter Windows (PowerShell) die Ausgabe von `Get-FileHash av-pilot-<version>-app.zip` mit dem Wert in `SHA256SUMS` vergleichen.

### Umstieg von SSH Pilot Web

Mit v1.30.0 haben sich Image-, Programm- und Repo-Name geändert (`sshpilot-web` → `av-pilot`,
`Traxpoint/ssh-web-pilot` → `Traxpoint/av-pilot`; alte GitHub-Links werden weitergeleitet).
Das Datenformat in `/data` ist unverändert, AV Pilot liest es direkt weiter.

- **Docker:** Den alten Container stoppen und AV Pilot mit dem **bisherigen Volume** starten,
  z. B. `docker run -d --name av-pilot -p 8080:8080 -v sshpilot-data:/data av-pilot:<version>`.
- **Align Controller:** Weil der Image-Name neu ist, legt der Controller AV Pilot unter Umständen
  als neue App mit leerem Volume an. Vorher in der alten App unter *Archiv* ein (verschlüsseltes)
  Archiv exportieren, AV Pilot installieren, das Archiv dort importieren und die alte App entfernen.
- **Weiterhin gültig:** alte Exporte und verschlüsselte Archive (`sshpilot-export`,
  `sshpilot-enc-v1`), die Umgebungsvariable `SSHPILOT_TOKEN` (neu: `AVPILOT_TOKEN`) und die
  Browser-Einstellungen (werden beim ersten Aufruf übernommen).
- **Geändert:** SIEM-Meldungen tragen den App-Namen `av-pilot` (Filter im SIEM ggf. anpassen),
  neue 2FA-Einrichtungen erscheinen als „AV Pilot“; bestehende Authenticator-Einträge funktionieren weiter.

## Handbuch mit Schritt-für-Schritt-Anleitungen

Jede Anleitung zeigt den Ablauf mit Bildschirmfotos aus der laufenden App; nummerierte rote
Markierungen zeigen, wo Sie klicken oder etwas eintragen.

| | Anleitung | |
|---|---|---|
| 1 | [Erste Anmeldung und Überblick](docs/anleitungen/01-erste-anmeldung.md) | Anmelden, Startpasswort ersetzen, Hauptfenster |
| 2 | [Verbindung anlegen](docs/anleitungen/02-verbindung-anlegen.md) | SSH, Telnet, RDP oder VNC einrichten und öffnen |
| 3 | [Gerät anlegen und im Gerätebaum finden](docs/anleitungen/03-geraet-anlegen.md) | Inventar, Gruppen, AV-Standards, Zugang |
| 4 | [Geräte im Netz finden](docs/anleitungen/04-discovery-snmp.md) | Discovery mit SNMP und AV-Erkennung |
| 5 | [Überwachung einrichten](docs/anleitungen/05-monitoring-einrichten.md) | SNMP, TCP-Prüfung, Verlauf |
| 6 | [Traps empfangen und per E-Mail melden](docs/anleitungen/06-traps-und-email.md) | Trap-Liste, Trap-Einstellungen, E-Mail-Server, Filter |
| 7 | [Überwachungsdatenbank warten](docs/anleitungen/07-datenbank-wartung.md) | Größe, Aufbewahrung, Wartung, Backup |
| 8 | [Benutzer, Gruppen und Rechte](docs/anleitungen/08-benutzer-und-rollen.md) | Admins, Nur-Lesen-Zugang, Sichtbarkeit |
| 9 | [Eigenes Passwort ändern](docs/anleitungen/09-passwort-aendern.md) | Passwort, 2FA, Datenexport |
| 10 | [Logging](docs/anleitungen/10-logging.md) | Log-Ansicht mit Filtern, 30 Tage / 1 GB, Archiv auf USB/SSD |
| 11 | [Schwellwerte und Alarme](docs/anleitungen/11-schwellwerte-und-alarme.md) | Messwerte, Vorlagen je Gerätetyp, Intervalle, Alarm-Mails |
| 12 | [Einstellungen per Umgebungsvariable](docs/anleitungen/12-umgebungsvariablen.md) | wo und wie am Align Controller eintragen, Schreibweise, Wirkung prüfen |
| 13 | [Zweiten Align Controller koppeln](docs/anleitungen/13-active-active.md) | Active-Active mit `PEER_URL`, `PEER_KEY`, `PEER_TRAPS` |
| 14 | [24/7-Betrieb](docs/anleitungen/14-heartbeat-uhr.md) | externer Heartbeat, Uhrprüfung, tägliche Statusmail |
| 15 | [Zugriff absichern](docs/anleitungen/15-zugriff-https.md) | `WEB_ALLOW`, HTTPS, eigenes Zertifikat, Weiterleitungen |
| 16 | [Firmware-Server und Trap-Empfang](docs/anleitungen/16-firmware-traps.md) | TFTP/SFTP, Trap-Port 162 → 1162 |
| 17 | [Speicher, Archiv, SIEM](docs/anleitungen/17-speicher-archiv-siem.md) | Archivlaufwerk `/archive`, Aufbewahrung, Größengrenzen, SIEM |
| 18 | [Eigene AV-Standards](docs/anleitungen/18-eigene-av-standards.md) | Name, Erkennungsmerkmale (Ports, mDNS, MAC, Stichwörter, sysObjectID, HTTP), Test |
| 19 | [Demo-Szenarien](docs/anleitungen/19-demo-szenarien.md) | Leitstelle, TV-Sender, Konferenz, Arena u. a. mit simulierten Geräten, Verlauf und Alarmen |
| 20 | [Gerätedaten im Hauptfenster](docs/anleitungen/20-geraeteansicht.md) | Werte, Erreichbarkeit, Verfügbarkeit über 24 h/7/30/90 Tage, Ausfälle, MTTR/MTBF |
| 21 | [Eigene Zertifizierungsstelle](docs/anleitungen/21-zertifizierungsstelle.md) | TLS-Zertifikate für Weboberfläche und Geräte, Root-Zertifikat verteilen, CSR, PKCS#12, Ablaufwarnung |
| 22 | [Komplett-Sicherung und App-Update](docs/anleitungen/22-sicherung-und-update.md) | alle Daten verschlüsselt sichern, Update ohne Datenverlust, Wiederherstellen, Umzug auf neuen Controller |
| 23 | [Firmware auf Geräten installieren](docs/anleitungen/23-firmware-installation.md) | bis zu 5 Versionen je Gerätetyp, Installationsbefehl per SSH oder Hersteller-API sofort oder geplant, über LAN oder WLAN, Installationsprotokoll mit Export |
| 25 | [Makros und Skripte](docs/anleitungen/25-makros-und-skripte.md) | Befehlsfolgen und Skripte in Ordnern ablegen, importieren/exportieren (.txt, .json, ohne Endung), mit Multi-Exec ausführen |
| 26 | [Geräte-APIs](docs/anleitungen/26-geraete-apis.md) | Nachrichten an Hersteller-APIs (Lightware LW3, SVSI, Crestron REST, HTTP/NMOS) senden und Antworten sehen; Einrichtungshinweise, automatische Einrichtung |
| 27 | [Einstellungen im Admin-Menü](docs/anleitungen/27-einstellungen.md) | alle Parameter und Umgebungsvariablen in der Oberfläche setzen, Neustart, Netzwerk-Änderungen bestätigen |
| 28 | [Installation unter Linux](docs/anleitungen/28-installation-linux.md) | ohne Docker: .deb/.rpm-Pakete mit systemd-Dienst, tar.gz, Update |
| 31 | [Statusanzeige](docs/anleitungen/31-statusanzeige.md) | Geräte und AV-LAN je Netzwerkschnittstelle mit offenen Alarmen als barrierearme Vollbildseite für Wand- und Leitstellenbildschirme; Anzeige-Link ohne Anmeldung, Quittieren mit eigener Anmeldung; Widgets je Benutzer wählen |
| 32 | [SSH-Zertifizierungsstelle](docs/anleitungen/32-ssh-zertifizierungsstelle.md) | kurzlebige SSH-Zertifikate statt Passwörtern, Rollen je Benutzergruppe, Geräte (OpenSSH) automatisch einrichten, Host-Zertifikate statt Vertrauen beim ersten Kontakt |
| 33 | [Inventarliste nach Gruppen](docs/anleitungen/33-inventarliste.md) | alle Geräte aufgeschlüsselt nach Gruppennamen mit Anzahl und Zustand je Gruppe; Spalten wählbar, Export als CSV (Excel) und Drucken/PDF |
| 34 | [Einrichtungsassistent](docs/anleitungen/34-einrichtungsassistent.md) | erste Schritte als Admin: Rahmenbedingungen, zweiter Admin, Sicherung, E-Mail, Netzwerk, Geräte, Überwachung, Traps |
| 35 | [Streams ansehen mit VLC](docs/anleitungen/35-streams.md) | Streams je Gerät aus NMOS, ONVIF, SAP/SDP oder von Hand mit einem Klick in VLC abspielen; Player-Helfer für Windows, macOS und Linux einrichten |
| 36 | [Übersicht, Suche und schnelle Bedienung](docs/anleitungen/36-uebersicht-und-bedienung.md) | Zustand aller Geräte auf der Startseite, Alarmzahl im Tab-Titel, Suche mit Strg+K, Mehrfachauswahl, Löschen mit Rückgängig, Hilfe passend zur Stelle |
| 24 | [Handbücher und Datenblätter](docs/anleitungen/24-handbuecher.md) | Datenblätter/Handbücher je Hersteller und Modell, Download bandbreitenbegrenzt, auch offline verfügbar |

<table>
<tr>
<td width="33%"><a href="docs/anleitungen/03-geraet-anlegen.md"><img src="docs/bilder/06-geraet-anlegen.png" alt="Gerät anlegen"></a><br><sub>Gerät anlegen</sub></td>
<td width="33%"><a href="docs/anleitungen/05-monitoring-einrichten.md"><img src="docs/bilder/12-geraet-verlauf.png" alt="Überwachung mit Verlauf"></a><br><sub>Überwachung mit Verlauf</sub></td>
<td width="33%"><a href="docs/anleitungen/04-discovery-snmp.md"><img src="docs/bilder/19-discovery-ergebnis.png" alt="Discovery"></a><br><sub>Discovery mit SNMP</sub></td>
</tr>
</table>

Dieselben Anleitungen sind in die App eingebaut: **F1** drücken und den Reiter **Anleitungen** öffnen
(in der Sprache der Oberfläche, je nach Browser-Sprache).

## Nachschlagen

| Thema | Inhalt |
|---|---|
| [Funktionsübersicht](docs/referenz/funktionen.md) | alle Funktionen im Detail |
| [Bedienung](docs/referenz/bedienung.md) | Symbolleiste, Tastenkürzel |
| [Geräte, SNMP und AV-Standards](docs/referenz/geraete-snmp.md) | Erkennungsregeln, Traps, Überwachungsdatenbank |
| [Firmware-Verteilung und Multi-LAN](docs/referenz/firmware-netzwerk.md) | TFTP/SFTP-Server, mehrere Netzwerkschnittstellen |
| [Benutzer, Sicherheit und Datenschutz](docs/referenz/benutzer-sicherheit.md) | 2FA, LDAP, SSO, Tresor, Team-Zugangsdaten, DSGVO |
| [Konfiguration](docs/referenz/konfiguration.md) | Umgebungsvariablen, Datenverzeichnis |
| [Fehlerbehebung](docs/referenz/fehlerbehebung.md) | häufige Probleme, unterstützte Browser |

## Entwicklung

Voraussetzungen: Rust (aktuelle stabile Version), `libssh2-1-dev`, `pkg-config`, `libssl-dev`.

```bash
cargo run                    # https://localhost:8080, Daten in ./data
TLS_MODE=off cargo run       # ohne TLS: http://localhost:8080
cargo test                   # Unit-Tests
test/run.sh                  # alle automatisierten Tests (Unit, API, Protokolle, Simulatoren, Browser)
```

Automatisierte Tests, Testkatalog und Anleitung: [docs/tests](docs/tests/README.md).

Architektur, Tests im Container und End-to-End-Umgebung: [Entwicklung](docs/referenz/entwicklung.md).
Konventionen für Beiträge stehen in [AGENTS.md](AGENTS.md).

## Lizenz und Drittanbieter-Komponenten

AV Pilot steht unter der [GPL-3.0-or-later](LICENSE).

| Komponente | Lizenz |
|---|---|
| [xterm.js](https://xtermjs.org) (+ Fit- und Search-Addon) | MIT |
| [Lucide](https://lucide.dev) Icons | ISC |
| [qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator) | MIT |
| [libssh2](https://libssh2.org), [ssh2-rs](https://github.com/alexcrichton/ssh2-rs) | BSD-3-Clause, MIT/Apache-2.0 |
| [IronRDP](https://github.com/Devolutions/IronRDP) (Devolutions) | MIT/Apache-2.0 |
| [russh](https://github.com/Eugeny/russh), russh-sftp | Apache-2.0 |
| [lettre](https://github.com/lettre/lettre) | MIT |
| [rusqlite](https://github.com/rusqlite/rusqlite) (mit gebündeltem [SQLite](https://sqlite.org)) | MIT (SQLite: Public Domain) |
| [axum](https://github.com/tokio-rs/axum), [tokio](https://tokio.rs) | MIT |
| [rustls](https://github.com/rustls/rustls), axum-server, rcgen | MIT/Apache-2.0/ISC |
| RustCrypto (ssh-key, aes-gcm, des, hmac, sha1, sha2) | MIT/Apache-2.0 |
| ldap3, jpeg-encoder | MIT/Apache-2.0 |
| Weitere Crates: siehe `Cargo.lock` | MIT/Apache-2.0/BSD |

Die vollständigen Lizenz- und Urheberhinweise aller enthaltenen Komponenten stehen in
[`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt) (erzeugt mit `scripts/third-party-licenses.py`). Die Datei liegt
auch im Container-Image (`/licenses/`), in den Linux-Paketen (`/usr/share/doc/av-pilot/`) und ist in der
Oberfläche unter Hilfe → Info verlinkt.
