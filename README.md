# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> AV Pilot

**[Deutsch](README.md) | [English](README.en.md)**

**AV-Geräte Verbindungsmanager und Überwachung für den NETGEAR Align Controller.**

Webbasierter SSH-, Telnet-, RDP- und VNC-Client mit Verbindungsmanager, geschrieben in Rust.
Eigenständige Entwicklung mit Web-Oberfläche. Läuft als **Docker-Container** und lässt sich als `.app`-Datei
auf dem **NETGEAR Align Controller (GB406)** installieren. Zusätzlich verteilt die App
**Firmware per TFTP/SFTP** an AV-Geräte im Netz.

> **Hinweis:** Seit v1.30.0 heißt die App **AV Pilot** (vorher „SSH Pilot Web“, Repo `ssh-web-pilot`). Wer eine ältere Version nutzt, findet die Schritte unter [Umstieg von SSH Pilot Web](#umstieg-von-ssh-pilot-web).

**Lizenz:** [GPL-3.0-or-later](LICENSE). · **Downloads:** [Releases](https://github.com/Traxpoint/av-pilot/releases) · **Änderungen:** [CHANGELOG](CHANGELOG.md)

## Inhalt

- [Funktionen](#funktionen)
- [Schnellstart (Docker)](#schnellstart-docker)
- [Installation auf dem NETGEAR Align Controller](#installation-auf-dem-netgear-align-controller)
  - [Umstieg von SSH Pilot Web](#umstieg-von-ssh-pilot-web)
- [Bedienung](#bedienung)
- [Firmware-Verteilung (TFTP/SFTP)](#firmware-verteilung-tftpsftp)
- [Mehrere Netzwerke (Multi-LAN)](#mehrere-netzwerke-multi-lan)
- [Geräte, SNMP und AV-Standards](#geräte-snmp-und-av-standards)
- [Benutzer, Anmeldung und Rechte](#benutzer-anmeldung-und-rechte)
- [Konfiguration](#konfiguration)
- [Fehlerbehebung](#fehlerbehebung)
- [Datenschutz, Sicherheit und Compliance](#datenschutz-sicherheit-und-compliance)
- [Browser-Kompatibilität](#browser-kompatibilität)
- [Entwicklung](#entwicklung)
- [Drittanbieter-Komponenten](#drittanbieter-komponenten)

## Funktionen

### Verbindungen und Protokolle
- **SSH-Terminal** im Browser (xterm.js) mit Passwort- oder Schlüssel-Login (Ed25519/RSA). Kompatibel mit OpenSSH und Dropbear (Embedded-Linux, AV-Geräte).
- **Telnet** mit automatischem Login (`login:`/`password:`). Vor dem Verbinden warnt die App, und der Tab zeigt ein rotes Banner, denn Telnet überträgt alles im Klartext.
- **RDP** (IronRDP, NLA/CredSSP + TLS) und **VNC** (eigene RFB-3.8-Implementierung) als Remote-Desktop im Browser-Tab, mit Maus, Tastatur, Zwischenablage, Strg+Alt+Entf und Vollbild.
- **Bastion / ProxyJump:** SSH über einen Jump-Host (eine Ebene). Funktioniert für Terminal, SFTP, Weiterleitungen und Tests.
- **Gruppen, Farben, Notizen** und Filter in der Seitenleiste; **Verbindung testen** vor dem Speichern.
- **Host-Key-Prüfung** nach Trust-On-First-Use (`data/known_hosts`) mit Warnung bei Abweichung.
- **RDP-Zertifikatsprüfung** nach Trust-On-First-Use (`data/rdp_known_hosts.json`): Ändert sich der Schlüssel des Servers, bricht die App vor der Anmeldung ab, damit kein Man-in-the-Middle das Passwort sieht. Admins setzen den gespeicherten Schlüssel im Verbindungsdialog zurück (**Server-Schlüssel vergessen**, gilt auch für SSH).

### Arbeiten im Terminal
- **Geteilte Ansicht** mit bis zu vier Terminals pro Tab, **Broadcast** der Eingabe an alle Terminals.
- **Suche** im Terminalverlauf und **Export** des Verlaufs als Textdatei; Schriftgröße, Vollbild und Öffnen in eigenem Browser-Tab (Solo-Ansicht).
- **Befehls-Snippets:** eigene Bibliothek mit Kategorien und Platzhaltern `{host}`, `{username}`, `{port}`.
- **Post-Login-Befehle:** pro Verbindung hinterlegte Befehle, die nach dem Login automatisch laufen.
- **Multi-Exec:** Befehle parallel auf bis zu 20 SSH-Geräten ausführen, mit Ergebnis pro Gerät.

### Dateien, Schlüssel, Netzwerk
- **SFTP-Dateimanager:** Browsen, Hoch- und Herunterladen, Umbenennen, Löschen, Ordner anlegen.
- **Schlüsselverwaltung:** Ed25519/RSA erzeugen oder importieren, öffentlichen Schlüssel per Klick auf dem Server installieren (wie `ssh-copy-id`).
- **Port-Weiterleitungen:** lokal (`-L`), remote (`-R`) und dynamisch (`-D`, SOCKS5), optional mit Autostart. Normalbenutzer binden nur an `127.0.0.1`; Netzwerk-Adressen (z. B. `0.0.0.0`) sind Admins vorbehalten (`FORWARD_PUBLIC`) und nehmen nur Clients aus `FORWARD_ALLOW` an. Ein SOCKS5-Proxy auf einer Netzwerk-Adresse verlangt Benutzername und Passwort.
- **Netzwerk-Discovery** (Admins): Subnetz-Scan nach SSH, Telnet, RDP und VNC mit Banner-Erkennung, wahlweise über eine bestimmte Schnittstelle des Controllers; Treffer per Klick als Verbindung übernehmen. Optional SNMP v1/v2c/v3 und Erkennung von AV-Standards (NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay).
- **Geräte & Überwachung** (Admins bearbeiten, alle anderen nur lesen): Geräte-Inventar im Baum mit verschlüsselt gespeicherten SNMP-/Login-Daten, SNMP-Polling und Trap-Empfang (v1/v2c/v3).
- **Multi-LAN:** ausgehende Verbindungen an eine Schnittstelle binden; Web-UI und Firmware-Server auf bestimmte Netze beschränken.

### Firmware für AV-Geräte
- **Firmware-Ablage** mit Gerätetyp, Version, SHA-256-Prüfsumme und empfohlener Version (`current`) pro Gerätetyp.
- **TFTP-Server** (nur lesen) und **SFTP-Server** (nur lesen, Login mit App-Benutzer oder eigenem SSH-Schlüssel; Benutzer mit 2FA nur per Schlüssel, gleiche Login-Bremse wie im Web, nur die für den Benutzer sichtbare Firmware) zur Verteilung an die Geräte.
- Der Firmware-Dialog zeigt die **Download-Adressen** pro Schnittstelle und fertige TFTP-/SFTP-URLs zum Kopieren.

### Sicherheit und Verwaltung
- **Login ist Pflicht.** Lokale Benutzer mit Passwort und/oder **TOTP-2FA**, **LDAP/Active Directory** und **Single Sign-On per OIDC** (Keycloak, Authentik, Entra ID).
- **Benutzergruppen** mit Admin-Recht; Verbindungen lassen sich pro Gruppe freigeben.
- **Verschlüsselter Tresor:** Zugangsdaten pro Benutzer mit AES-256-GCM verschlüsselt; der Schlüssel liegt nur im Arbeitsspeicher.
- **Team-Zugangsdaten:** Teammitglieder können gespeicherte Zugangsdaten nutzen, ohne sie zu sehen.
- **HTTPS** standardmäßig (selbstsigniert oder eigenes Zertifikat), automatische Umleitung von `http://`.
- **Audit-Log** mit Benutzer, Zeit und Client-IP; Export an **SIEM** (Syslog/Wazuh, Webhook).
- **DSGVO-Funktionen:** Aufbewahrungsfrist, Pseudonymisierung, Datenauskunft, verschlüsselte Backups.
- **Export und Archiv** als JSON; Archive optional mit Passphrase verschlüsselt.

### Oberfläche
- Sprachen **Deutsch, Englisch, Französisch** (automatisch nach Browser-Sprache).
- **Hell/Dunkel** nach Systemeinstellung oder manuell; einheitliche [Lucide](https://lucide.dev)-Icons.
- Seitenleiste in der Breite verstellbar, ausblendbar, links oder rechts andockbar.
- Vollständig per **Tastatur** bedienbar; eingebaute Anleitung per **F1**.
- Läuft komplett **offline**: alle Bibliotheken und Icons sind eingebettet.

## Schnellstart (Docker)

Fertige Images gibt es als `.app`-Datei in den [Releases](https://github.com/Traxpoint/av-pilot/releases)
(ZIP entpacken). Die `.app` ist ein gzip-komprimierter `docker save`-Tarball:

```bash
docker load -i av-pilot-1.30.3.app
docker run -d --name av-pilot \
  -p 8080:8080 \
  -v avpilot-data:/data \
  av-pilot:1.30.3
```

Alternativ selbst bauen: `docker build -t av-pilot .`

Danach im Browser **`https://localhost:8080`** öffnen:

1. Die Warnung zum selbstsignierten Zertifikat einmalig bestätigen.
2. Mit **`admin` / `password`** anmelden.
3. Ein neues Passwort vergeben. Die App erzwingt das beim ersten Login.

Mit Firmware-Servern und Zugriff auf alle Netzwerkschnittstellen (empfohlen für Multi-LAN und TFTP):

```bash
docker run -d --name av-pilot --network host \
  -e TFTP_SERVER=on -e SFTP_SERVER=on \
  -v avpilot-data:/data \
  av-pilot:1.30.3
```

Mit eigenem Zertifikat, zum Beispiel von der internen CA:

```bash
docker run -d --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /pfad/zu/certs:/certs:ro \
  -e TLS_CERT=/certs/server.crt -e TLS_KEY=/certs/server.key \
  av-pilot:1.30.3
```

## Installation auf dem NETGEAR Align Controller

Der Align Controller (GB406) ist eine Docker-Appliance; Apps werden als Docker-Images installiert.

1. Aus den [Releases](https://github.com/Traxpoint/av-pilot/releases) die Datei `av-pilot-<version>-app.zip` herunterladen und entpacken.
2. Die enthaltene `.app`-Datei in der App-Verwaltung des Controllers hochladen.
3. Die Oberfläche unter `https://<controller-ip>:8080` öffnen und wie im Schnellstart anmelden.

Die Datei `app.json` beschreibt Ports, Volume und Umgebungsvariablen für die App-Verwaltung.
Für Updates einfach die neue `.app` hochladen; die Daten im Volume `/data` bleiben erhalten.

Die `.app`-Datei selbst bauen:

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

## Bedienung

### Symbolleiste

| Icon | Funktion |
|---|---|
| Seitenleiste | Seitenleiste ein- oder ausblenden |
| **+ Verbindung** | Neue Verbindung anlegen (Alt+N) |
| Schlüssel | SSH-Schlüssel erzeugen, importieren, auf Server kopieren |
| Code-Klammern | Befehls-Snippets verwalten |
| Radar | Netzwerk-Discovery (Admins) |
| Netzwerkbaum | Geräte & Überwachung: Inventar, SNMP, Traps (Admins; andere nur lesen) |
| Blitz | Multi-Exec: Befehle auf mehreren Geräten |
| Festplatte mit Pfeil | Firmware-Ablage und Download-Adressen |
| Archivbox | Export, Archive, Wiederherstellung |
| Schild | Sicherheit: Konto, Benutzer und Gruppen, LDAP, SSO, Audit-Log |
| Fragezeichen | Bedienungsanleitung (F1) |
| **Abmelden** (rot) | Abmelden |
| Sonne / Sonne-Mond / Mond | Hell, Systemvorgabe, Dunkel |

Die Icons sitzen immer in der Mitte der Leiste, links steht der Name, rechts Benutzer, Abmelden und Theme. Jede Schaltfläche hat einen Tooltip. In schmalen Fenstern zeigen auch „Verbindung“ und „Abmelden“ nur ihr Icon, in sehr schmalen Fenstern steht links nur das Logo.

### Tastenkürzel

| Taste | Wirkung |
|---|---|
| F1 | Anleitung öffnen/schließen |
| / | Filter der Seitenleiste |
| Esc | Dialog schließen |
| Alt+N / Alt+G | Neue Verbindung / neue Gruppe |
| ↑ ↓, Enter | Verbindung in der Seitenleiste wählen und öffnen |
| Strg+E / Entf | Gewählte Verbindung bearbeiten / löschen |
| Alt+1 … 9 | Tab direkt anspringen |
| Strg+Bild↑ / Bild↓ | Vorheriger / nächster Tab |

In Remote-Desktop-Tabs gehen alle Tasten an den entfernten Rechner. Druckbare Zeichen werden
layout-sicher als Unicode gesendet, Kombinationen als Hardware-Tastencodes (RDP: Scancodes, VNC: Keysyms).

## Firmware-Verteilung (TFTP/SFTP)

1. **Hochladen** (Admin): Firmware-Dialog öffnen, Gerätetyp und Version angeben, Datei wählen. Die App speichert die Datei unter `data/firmware/<typ>/<version>/` und berechnet die SHA-256-Prüfsumme.
2. **Empfohlene Version** pro Gerätetyp markieren (Stern). Der Pfad `current` zeigt immer auf diese Datei.
3. **Download-Server** aktivieren: `TFTP_SERVER=on` und/oder `SFTP_SERVER=on`.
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
- Für beides muss der Container die echten Schnittstellen sehen, also mit `--network host` laufen.

## Geräte, SNMP und AV-Standards

Ab v1.29.0 erkennt die Discovery AV-Geräte genauer und übernimmt sie in ein **Geräte-Inventar**
für die Überwachung. Admins legen Geräte an, ändern und löschen sie; alle anderen angemeldeten
Benutzer sehen Baum, Status, Verlauf und Traps **nur lesend** – ohne SNMP-Tab, Zugangsdaten,
SNMPv3-Benutzer, Einstellungen und Datenbank-Wartung (serverseitig durchgesetzt).

- **Discovery erweitert:** Neben dem TCP-Scan optional **SNMP v1/v2c/v3** (sysDescr, sysObjectID,
  sysName; v1/v2c mit bis zu 5 Communities, v3 mit Auth MD5/SHA-1/SHA-224/256/384/512 und
  Privacy DES/AES-128) sowie **AV-Proben**: mDNS/DNS-SD-Abfrage, Mithören von SAP/SDP-Ankündigungen
  (239.255.255.255:9875) und der Q-SYS-Discovery (QDP, 224.0.23.175:2467). Ergebnisse erscheinen
  pro Host mit den erkannten Standards; „Ausgewählte zu Geräten hinzufügen“ übernimmt sie.
  Die Multicast-Proben brauchen `--network host` (wie Multi-LAN), sonst sieht der Container sie nicht.
- **AV-Standards** mit eigenem Icon, Farbe und Beschreibung:

  | Standard | Erkennung |
  |---|---|
  | NDI | mDNS `_ndi._tcp`, TCP 5960, Text „NDI“ |
  | Dante | mDNS `_netaudio-arc/-cmc/-dbc/-chan._udp`, MAC-OUI Audinate, Text „Dante“ |
  | AES67 | SDP mit PTP-Referenztakt + L16/L24, Text „AES67“ |
  | RAVENNA | mDNS `_ravenna._sub._rtsp/_http._tcp`, SDP `a=clock-domain`, Text |
  | SMPTE ST 2110 | SDP-Parameter (raw/90000, 2110TPN, smpte291), Text „2110“ |
  | NMOS (IS-04/05) | mDNS `_nmos-node/-register/-registration/-query._tcp` |
  | IPMX | NMOS-IS-04-Abfrage der Node-API (Capabilities `transport:hkep`/`transport:privacy`/`usb_class`, Transport `usb`), SDP `a=hkep`/`a=privacy`, Text „IPMX“ |
  | SDVoE | TCP 6970 (SDVoE-API-Server), Text „SDVoE“/„BlueRiver“/„AptoVision“ in SNMP, Bannern oder mDNS-Namen |
  | AVB/Milan | Layer 2, für IP-Scans unsichtbar: Text „AVB/Milan/AVDECC“ in SNMP/Namen oder manuell |
  | Q-SYS | QDP-Multicast, TCP 1710, MAC-OUI QSC, Text „Q-SYS“ |
  | AirPlay | mDNS `_airplay._tcp`, `_raop._tcp` |

  Die Quelle jeder Zuordnung wird angezeigt; Standards lassen sich pro Gerät manuell ergänzen
  oder ausschließen. Die Icons sind eigene, neutrale Zeichnungen (keine Hersteller-Logos).
- **Geräte-Baum** (Symbol Netzwerkbaum): gruppiert nach eigenen Gruppen mit Unterordnern
  (`Halle 1/FOH`), AV-Standard, Status oder Hersteller, mit Filter. Pro Gerät: Stammdaten,
  SNMP-Zugangsdaten, Zugang (Benutzer, Passwort, Web-URL, „Verbindung anlegen“),
  Überwachung (Abfrageintervall, TCP-Prüfung, Uptime, Schnittstellen aktiv/inaktiv) und Traps.
- **SNMP-Traps:** Empfänger auf `udp/1162` (v1-/v2c-Traps, v2c-Informs, v3-Traps mit
  Auth/Priv). Standardmäßig werden nur **verifizierte** Traps gespeichert (Community bzw.
  v3-Benutzer eines Geräts im Inventar oder globale Trap-Community); Informs werden nur
  verifizierten Absendern bestätigt. Ratenbegrenzung 20/s pro Quelle, 500/s gesamt; Traps
  liegen in der Monitoring-Datenbank (siehe unten). Für den Standardport 162 in Docker
  `-p 162:1162/udp` veröffentlichen.
- **E-Mail bei Traps** (Trap-Empfänger-Einstellungen, nur Admins): SMTP-Server, Port,
  STARTTLS/TLS/ohne, Absender, Benutzer und Passwort (verschlüsselt im Team-Tresor, write-only),
  bis zu 10 Empfänger. Filter: nur verifizierte Traps, Geräteauswahl, Trap-Name/OID enthalten
  bzw. ausschließen. Drosselung: eine Mail pro Gerät und Trap je *n* Minuten (Standard 5) und
  höchstens *m* Mails pro Stunde (Standard 20); unterdrückte Traps werden in der nächsten Mail
  gezählt. Test-Mail-Knopf, letzter Versand/Fehler wird angezeigt, Änderungen im Audit-Log.
  Nicht-Admins sehen von der Konfiguration nur die Empfängeradressen (in der Trap-Ansicht).
- **Monitoring-Datenbank (SQLite):** alle periodisch erfassten Daten – jede Geräteabfrage
  (Status, SNMP/TCP, Schnittstellen, Antwortzeit) und alle Traps – liegen in der eingebetteten
  Datenbank `data/monitoring.db` (WAL-Modus, kein zusätzlicher Dienst). Stündlich werden
  Rohwerte zu Stundenwerten verdichtet und Daten außerhalb der Aufbewahrungsfristen gelöscht
  (`MONITORING_RAW_DAYS`, `MONITORING_RETENTION_DAYS`, `TRAP_RETENTION_DAYS`). Der Tab
  Überwachung zeigt Verfügbarkeit, Ausfälle und Antwortzeit für 24 h bis 90 Tage; der letzte
  Status bleibt über Neustarts erhalten. Ein altes `traps.jsonl` wird beim ersten Start
  übernommen und danach gelöscht.
- **Datenbank-Wartung** (Symbol Datenbank in der Geräteverwaltung): Größe (Datei + WAL),
  Belegung (belegte/freie Seiten, Zeilen, Speicher, Geräte sowie ältester/neuester Eintrag je
  Tabelle), freier Platz auf dem Datenträger, Aufbewahrung, Stand der Verdichtung und letzte
  Wartung. Aktionen: *Wartung jetzt*, *Integrität prüfen* (`PRAGMA integrity_check`),
  *Komprimieren* (`VACUUM`) und *Verlauf löschen*; alle nur für Admins und im Audit-Log.
  Für ein Backup `monitoring.db` mit `-wal`/`-shm` bei gestopptem Container sichern.
- **Sicherheit:** Communities und Passwörter sind write-only, werden mit AES-256-GCM in
  `data/devices/secrets.json` (Team-Masterschlüssel, AAD = Geräte-ID) gespeichert, nie
  angezeigt und nie protokolliert. Zugangsdaten im Discovery-Dialog gelten nur für den Scan.

## Benutzer, Anmeldung und Rechte

### Erste Anmeldung
Beim ersten Start legt die App den Benutzer **`admin` / `password`** in der Gruppe
„Administratoren“ an und erzwingt beim ersten Login einen Passwortwechsel. Das gilt auch für
jeden lokalen Benutzer, der noch `password` verwendet. Ist beim ersten Start `AVPILOT_TOKEN`
gesetzt, dient dessen Wert als Startpasswort (ohne erzwungenen Wechsel).

### Lokale Benutzer und 2FA
Unter **Sicherheit → Benutzer & Gruppen** (Admins):
- **Gruppen** mit **Admin-Flag**. Nur Admins verwalten Benutzer, Gruppen, LDAP und SSO. Der letzte aktive Admin ist geschützt.
- **Passwort** (PBKDF2-HMAC-SHA256, 100.000 Runden) und/oder **TOTP** (RFC 6238, Einrichtung per QR-Code). Mit beidem gilt klassische 2FA. Nach Aktivierung von TOTP kann das Passwort entfernt werden; dann meldet sich der Benutzer nur mit dem Einmalcode an.
- Benutzer per **Drag & Drop** am Griff auf eine Gruppe ziehen.
- Admins setzen Passwörter und 2FA zurück und deaktivieren Benutzer.
- Sitzungen laufen nach 7 Tagen ab.
- **Login-Bremse:** 10 Fehlversuche sperren den Benutzernamen für 60 Sekunden; zusätzlich gilt eine Grenze von 20 Fehlversuchen pro Client-IP.

### LDAP / Active Directory
Unter **Sicherheit → LDAP / Active Directory**: Server und Port (LDAPS möglich), Bind-DN-Vorlage
(z. B. `DOMAIN\{username}` oder `cn={username},ou=users,dc=firma,dc=de`), Base-DN, Benutzerfilter,
optionales Dienstkonto für die Gruppensuche, **automatisches Anlegen** von Benutzern und
**Gruppen-Mapping** (LDAP-Gruppe → lokale Gruppe). Getestet mit Active Directory, Entra ID
(Secure LDAP) und OpenLDAP. Der Test-Button prüft Bind und Gruppensuche.

### Single Sign-On (OIDC)
Unter **Sicherheit → Single Sign-On (OIDC)**: Issuer-URL, Client-ID, optional Client-Secret (leer =
öffentlicher Client, nur PKCE), Scopes, Gruppen-Claim, automatisches Anlegen und Gruppen-Mapping.
Beim Identity Provider als Redirect-URI eintragen:

```
https://<adresse-der-app>:8080/api/auth/oidc/callback
```

Ablauf: Authorization Code Flow mit **PKCE**, Prüfung der Signatur (JWKS), von Nonce, Issuer,
Audience und Ablaufzeit. Lokaler Login und LDAP bleiben parallel möglich.

Konten werden fest über **Issuer + `sub`** zugeordnet, nicht über den Namen. Der Benutzername
eines neuen Kontos kommt aus `preferred_username`, sonst aus der E-Mail (nur mit
`email_verified`), sonst aus `sub`. Ein bestehendes lokales oder LDAP-Konto mit gleichem Namen
wird **nicht** übernommen (Fehler `oidc_username_taken`); gesperrte Konten bleiben gesperrt.
OIDC-Konten aus Versionen vor 1.27.9 werden beim ersten Login einmalig gebunden.

### Rechte pro Verbindung
Admins wählen pro Verbindung die Benutzergruppen, die sie sehen dürfen (leer = alle). Die App
setzt das serverseitig in allen Funktionen durch; nicht freigegebene Verbindungen sind für andere
Benutzer unsichtbar.

### Verschlüsselter Tresor
- Jede Verbindung hat einen **Besitzer** (den Ersteller, Schloss-Icon in der Liste). Nur er sieht und ändert die Zugangsdaten; auch Admins können sie nicht lesen.
- Passwörter und Passphrasen liegen in `data/vaults/<benutzer>.json`, verschlüsselt mit AES-256-GCM.
- Der Schlüssel wird aus dem Benutzerpasswort abgeleitet (PBKDF2) und liegt **nur im Arbeitsspeicher**. Nach einem Neustart der App entsperrt jeder Benutzer seinen Tresor einmal mit seinem Passwort.
- Eine Passwortänderung verschlüsselt den Tresor neu. Setzt ein Admin das Passwort zurück oder löscht er den Benutzer, wird der Tresor vernichtet. Das ist Absicht: Ohne Passwort ist nichts wiederherstellbar.
- Bei TOTP-only- und SSO-Benutzern wird der Schlüssel aus einem in `auth.json` gespeicherten Geheimnis abgeleitet. Ihr Tresor ist dann so gut geschützt wie das Datenverzeichnis.

### Team-Zugangsdaten
Der Besitzer kann die Zugangsdaten einer Verbindung für das Team freigeben (Personen-Icon in der
Liste). Benutzer mit Sichtrecht können Terminal, SFTP und Weiterleitungen damit **nutzen**, die
Zugangsdaten aber **nicht einsehen**. Sie liegen in einem eigenen Team-Tresor (AES-256-GCM,
Schlüssel nur auf dem Server).

## Konfiguration

Alle Einstellungen erfolgen über Umgebungsvariablen.

### Web-Oberfläche und TLS

| Variable | Standard | Bedeutung |
|---|---|---|
| `PORT` | `8080` | Port der Oberfläche (HTTPS; HTTP bei `TLS_MODE=off` oder `both`) |
| `TLS_MODE` | `https` | `https` = nur HTTPS · `both` = HTTP auf `PORT` und HTTPS auf `TLS_PORT` · `off` = nur HTTP |
| `TLS_PORT` | `8443` | HTTPS-Port im Modus `both` |
| `TLS_CERT` / `TLS_KEY` | *(leer)* | Eigenes Zertifikat und Schlüssel (PEM). Leer = selbstsigniert in `data/tls/` |
| `HTTPS_REDIRECT` | `on` | `http://`-Aufrufe auf dem HTTPS-Port per 301 auf `https://` umleiten (`off` = aus) |
| `WEB_ALLOW` | *(leer = alle)* | CIDR-Allowlist für die Oberfläche, z. B. `192.168.1.0/24,10.0.0.5` |
| `TRUSTED_PROXIES` | *(leer = keiner)* | Reverse-Proxys, deren `X-Forwarded-For`/`X-Real-IP` für Client-IP, `WEB_ALLOW`, Login-Bremse und Audit-Log gilt, z. B. `127.0.0.1,172.17.0.1`. Ohne Eintrag zählt immer die direkte Peer-Adresse. |
| `WEB_LISTEN_ADDRS` | `0.0.0.0` | Nur auf diesen IP-Adressen lauschen (kommagetrennt) |

### Port-Weiterleitungen

| Variable | Standard | Bedeutung |
|---|---|---|
| `FORWARD_PUBLIC` | `admin` | Wer darf Weiterleitungen an Netzwerk-Adressen (alles außer `127.0.0.1`/`::1`) binden? `admin` = nur Admins · `all` = alle Benutzer · `off` = niemand |
| `FORWARD_ALLOW` | private Netze | Quell-IPs, die eine Weiterleitung auf einer Netzwerk-Adresse annimmt (CIDR-Liste). Standard: `127.0.0.0/8,::1/128,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,fc00::/7,fe80::/10` |

Ein SOCKS5-Proxy (`-D`) auf einer Netzwerk-Adresse startet nur mit Benutzername und Passwort
(RFC 1929). Im Browser oder mit `curl --socks5-hostname user:pass@controller:1080` angeben.

`TLS_MODE=off` ist nur hinter einem Reverse-Proxy mit TLS sinnvoll, da Passwörter sonst
unverschlüsselt übertragen werden.

### Firmware-Server

| Variable | Standard | Bedeutung |
|---|---|---|
| `TFTP_SERVER` | `off` | `on` = TFTP-Server aktivieren (nur lesen) |
| `TFTP_SERVER_PORT` | `1069` | UDP-Port (69 erfordert Root) |
| `TFTP_ALLOW` | `192.168.0.0/16,10.0.0.0/8,172.16.0.0/12` | CIDR-Allowlist für TFTP-Clients |
| `TFTP_LISTEN_ADDR` | `0.0.0.0` | Nur auf diesen IP-Adressen lauschen |
| `SFTP_SERVER` | `off` | `on` = SFTP-Server aktivieren (nur lesen; Host-Key in `data/ssh_host_ed25519`) |
| `SFTP_SERVER_PORT` | `2222` | TCP-Port |
| `SFTP_LISTEN_ADDR` | `0.0.0.0` | Nur auf diesen IP-Adressen lauschen |
| `PUBLIC_HOSTS` | *(leer = automatisch)* | IP-Adressen, die der Firmware-Dialog als Download-Adressen anzeigt (z. B. im Bridge-Modus) |

### SNMP

| Variable | Standard | Bedeutung |
|---|---|---|
| `SNMP_TRAP` | `on` | `off` = Trap-Empfänger abschalten |
| `SNMP_TRAP_PORT` | `1162` | UDP-Port des Trap-Empfängers (162 erfordert Root) |
| `SNMP_TRAP_LISTEN_ADDR` | `0.0.0.0` | Nur auf diesen IP-Adressen lauschen |

### Audit, SIEM und Sonstiges

| Variable | Standard | Bedeutung |
|---|---|---|
| `AUDIT_RETENTION_DAYS` | `90` | Audit-Ereignisse nach so vielen Tagen löschen (0 = nie) |
| `MONITORING_RAW_DAYS` | `7` | Rohwerte der Geräteabfragen so viele Tage behalten (min. 1), danach nur Stundenwerte |
| `MONITORING_RETENTION_DAYS` | `365` | Stundenwerte nach so vielen Tagen löschen (0 = nie) |
| `TRAP_RETENTION_DAYS` | wie `AUDIT_RETENTION_DAYS` (`90`) | Traps nach so vielen Tagen löschen (0 = nie) |
| `SIEM_MODE` | `off` | `syslog_udp` (z. B. Wazuh), `syslog_tcp` oder `webhook` (HTTP POST, JSON) |
| `SIEM_TARGET` | `127.0.0.1:514` | `Host:Port` für Syslog oder URL für den Webhook |
| `DATA_DIR` | `/data` (lokal `./data`) | Datenverzeichnis; als Volume einhängen |
| `AVPILOT_TOKEN` | *(leer)* | Nur beim allerersten Start: Startpasswort für `admin`. Kein API-Token |
| `RUST_LOG` | `info` | Log-Level |

### Datenverzeichnis

| Pfad in `/data` | Inhalt |
|---|---|
| `store.json` | Verbindungen, Gruppen, Snippets, Schlüsselregister (ohne Tresor-Geheimnisse) |
| `auth.json` | Benutzer, Gruppen, Sitzungen, LDAP- und OIDC-Konfiguration |
| `vaults/` | Verschlüsselte Tresore pro Benutzer und Team-Tresor |
| `keys/` | Private SSH-Schlüssel |
| `known_hosts` | Bekannte Host-Keys (Trust-On-First-Use) |
| `rdp_known_hosts.json` | Bekannte RDP-Server-Schlüssel (SHA-256, Trust-On-First-Use) |
| `firmware/` | Firmware-Ablage |
| `devices/` | Geräte-Inventar (`devices.json`), verschlüsselte Geräte-Zugangsdaten (`secrets.json`) |
| `monitoring.db` (+ `-wal`, `-shm`) | Monitoring-Datenbank (SQLite): Abfrageverlauf, Stundenwerte, Traps |
| `archives/` | Serverseitige Archive |
| `audit.jsonl` | Audit-Log (Rotation bei ca. 5 MB, 5 Sicherungen `audit.jsonl.1`–`.5`) |
| `tls/` | Selbstsigniertes Zertifikat |
| `ssh_host_ed25519` | Host-Key des SFTP-Servers |

Sensible Dateien werden mit Rechten `0600` angelegt. Private Schlüssel in `keys/` sind nur durch
ihre eigene Passphrase geschützt, daher das Volume entsprechend absichern.

> **Ältere Installationen:** Verbindungen ohne Besitzer (vor Einführung des Tresors angelegt)
> werden ab v1.28.0 beim Start automatisch umgestellt: Besitzer wird der erste Admin, die
> Zugangsdaten wandern in den Team-Tresor (Team-Verbindung). Benutzer mit Sichtrecht können sie
> weiter nutzen, aber nicht mehr einsehen oder ändern. Dasselbe gilt für importierte Verbindungen.

## Fehlerbehebung

| Problem | Ursache und Lösung |
|---|---|
| Browser warnt vor dem Zertifikat | Das selbstsignierte Zertifikat ist erwartbar. Einmalig bestätigen oder eigenes Zertifikat per `TLS_CERT`/`TLS_KEY` einbinden. |
| Wirre Zeichen statt der Oberfläche | `http://` auf dem HTTPS-Port bei `HTTPS_REDIRECT=off`. Mit `https://` aufrufen oder die Umleitung einschalten. |
| Seite nicht erreichbar | Port-Freigabe (`-p 8080:8080`), `WEB_ALLOW` und `WEB_LISTEN_ADDRS` prüfen. Das Container-Log (`docker logs av-pilot`) nennt die gebundenen Adressen. |
| Geräte erreichen TFTP/SFTP nicht | Server aktiviert? Im Bridge-Modus `--network host` verwenden oder `PUBLIC_HOSTS` setzen und Ports veröffentlichen. Für TFTP die Client-IP in `TFTP_ALLOW` aufnehmen. |
| Gespeicherte Passwörter fehlen nach einem Neustart | Der Tresor ist gesperrt. Beim nächsten Login bzw. im Entsperren-Dialog das eigene Passwort eingeben. |
| Host-Key-Warnung | Der Server meldet einen anderen Schlüssel als beim ersten Verbinden. Nur bestätigen, wenn der Wechsel bekannt ist (z. B. Neuinstallation). |
| Admin-Passwort vergessen | Ein anderer Admin kann es zurücksetzen. Einen Wiederherstellungsweg ohne Admin gibt es nicht, daher mindestens zwei Admins anlegen. |

## Datenschutz, Sicherheit und Compliance

**Verarbeitete Daten:** Benutzernamen, ggf. E-Mail-Adressen (OIDC), IP-Adressen (Audit-Log,
Login-Bremse), Verbindungsdaten, Snippets, TOTP-Geheimnisse, SSH-Schlüssel und gespeicherte
Zugangsdaten (diese nur verschlüsselt im Tresor).

- **Speicherbegrenzung:** Audit-Ereignisse werden nach `AUDIT_RETENTION_DAYS` (Standard 90) automatisch gelöscht, Traps (enthalten Quelladressen und ggf. SNMPv3-Benutzernamen) nach `TRAP_RETENTION_DAYS` (Standard wie Audit), Monitoring-Werte nach `MONITORING_RETENTION_DAYS`.
- **Löschung (Art. 17 DSGVO):** Beim Löschen eines Benutzers werden seine Audit-Einträge pseudonymisiert (Name durch Hash ersetzt, IP-Adressen entfernt) und sein Tresor vernichtet.
- **Auskunft (Art. 15/20 DSGVO):** Jeder Benutzer exportiert unter **Sicherheit → Mein Konto** seine Daten als JSON (ohne Passwörter und private Schlüssel).
- **Verschlüsselte Backups:** Archive optional mit Passphrase (AES-256-GCM); Wiederherstellung und Import verlangen dieselbe Passphrase.
- **Härtung:** Security-Header (CSP, HSTS), Einmal-Tickets für WebSocket-Verbindungen und Downloads (keine Sitzungs-Tokens in URLs oder Logs), Login-Bremse, IP-Allowlist.
- **SIEM:** Audit-Ereignisse per Syslog oder Webhook an Wazuh oder andere Systeme, mit erhöhter Priorität bei fehlgeschlagenen Logins.
- **Lieferkette:** Dependabot, `cargo audit` und eine SBOM werden in GitHub Actions erzeugt.
- **Schwachstellen melden:** siehe [SECURITY.md](SECURITY.md) und `/.well-known/security.txt` (RFC 9116).
- Selbst gehostet, ohne Datenübermittlung an Dritte. Bei OIDC mit Cloud-Anbietern oder bei Fremd-Hosting die Auftragsverarbeitung (Art. 28 DSGVO) prüfen.

## Browser-Kompatibilität

| Browser | Linux | Windows | macOS | Mindestversion |
|---|---|---|---|---|
| Chrome / Chromium / Edge | ja | ja | ja | 90 |
| Firefox | ja | ja | ja | 88 |
| Safari | – | – | ja | 15 (Vollbild ab 16.4, ältere mit Fallback) |

Die Oberfläche nutzt nur verbreitete Standards (ES2020, Flexbox/Grid, WebSocket, Canvas). Für die
Zwischenablage gibt es einen Fallback-Dialog, falls die Clipboard-API nicht verfügbar ist (sie
erfordert HTTPS oder `localhost`).

## Entwicklung

Voraussetzungen: Rust (aktuelle stabile Version), `libssh2-1-dev`, `pkg-config`, `libssl-dev`.

```bash
cargo run                    # https://localhost:8080, Daten in ./data
TLS_MODE=off cargo run       # ohne TLS: http://localhost:8080
cargo test                   # Unit-Tests
```

Ohne lokale Rust-Installation im Container:

```bash
docker run --rm -v $PWD:/app -w /app rust:1-bookworm cargo test
```

Für End-to-End-Tests gibt es in `test/` eine docker-compose-Umgebung mit OpenSSH, Nginx, TigerVNC und xrdp.

### Architektur

```
src/
├── main.rs            HTTP(S)-Server (axum, Rustls), TLS-Modi, Listener, Middleware, statische Dateien
├── https_redirect.rs  HTTP→HTTPS-Umleitung auf demselben Port
├── api.rs             REST-API
├── auth.rs            Benutzer, Gruppen, Passwörter, TOTP, LDAP, Sitzungen
├── oidc.rs            Single Sign-On (OIDC, PKCE, JWKS)
├── vault.rs           Tresor pro Benutzer und Team-Tresor (AES-256-GCM)
├── audit.rs           Audit-Log, Aufbewahrung, Pseudonymisierung
├── siem.rs            Export an Syslog/Webhook
├── terminal.rs        WebSocket ↔ SSH-Terminal (libssh2)
├── telnet.rs          WebSocket ↔ Telnet
├── ws_desktop.rs      WebSocket ↔ Remote-Desktop (RDP/VNC)
├── desktop.rs         Kachel-Protokoll (JPEG), Eingabe-Modell
├── rdp.rs             RDP-Client (IronRDP)
├── vnc.rs             VNC-Client (RFB 3.8)
├── sftp_ops.rs        SFTP-Dateimanager
├── forward.rs         Port-Weiterleitungen (-L, -R, -D)
├── ssh_client.rs      Verbindungsaufbau, Bastion, Host-Keys, ssh-copy-id
├── discovery.rs       Netzwerk-Scan
├── snmp.rs            SNMP v1/v2c/v3 (BER, USM, Traps)
├── av.rs              AV-Erkennung (mDNS, SAP, QDP, OUI)
├── devices.rs         Geräte-Inventar, Polling, Trap-Empfänger
├── monitoring.rs      Monitoring-Datenbank (SQLite): Verlauf, Verdichtung, Aufbewahrung, Wartung
├── tftp.rs            TFTP-Server (Firmware)
├── sftp_server.rs     SFTP-Server (Firmware, russh)
├── netif.rs           Netzwerkschnittstellen
├── models.rs          Datenmodell
└── state.rs           Anwendungszustand, store.json

static/                Frontend (Vanilla-JS), zur Compile-Zeit ins Binary eingebettet
├── index.html, app.js, style.css
├── i18n.js            Übersetzungen de/en/fr und eingebaute Anleitung
├── icons.js           Lucide-Icons (eingebettet)
├── desktop.js         Remote-Desktop-Canvas
├── solo.html, solo.js Terminal im eigenen Browser-Tab
└── vendor/            xterm.js, qrcode-generator, Lizenzdateien
```

SSH nutzt libssh2 über das `ssh2`-Crate; blockierende Aufrufe laufen in eigenen Threads.
RDP läuft als Tokio-Task, VNC in einem eigenen Thread. Beide senden JPEG-Kacheln (ca. 15 fps)
per WebSocket an den Browser.

## Drittanbieter-Komponenten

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
