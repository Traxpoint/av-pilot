# Funktionsübersicht

Alle Funktionen von AV Pilot im Detail. Schritt-für-Schritt-Anleitungen stehen im [Handbuch](../README.md).


## Verbindungen und Protokolle
- **SSH-Terminal** im Browser (xterm.js) mit Passwort- oder Schlüssel-Login (Ed25519/RSA). Kompatibel mit OpenSSH und Dropbear (Embedded-Linux, AV-Geräte).
- **Telnet** mit automatischem Login (`login:`/`password:`). Vor dem Verbinden warnt die App, und der Tab zeigt ein rotes Banner, denn Telnet überträgt alles im Klartext.
- **RDP** (IronRDP, NLA/CredSSP + TLS, IPv4 und IPv6) und **VNC** (eigene RFB-Implementierung für 3.3, 3.7 und 3.8, mit und ohne Passwort) als Remote-Desktop im Browser-Tab, mit Maus, Tastatur, Strg+Alt+Entf und Vollbild. Zwischenablage nur bei VNC. Das RDP-Tastaturlayout folgt der Sprache des Browsers (unbekannt: Deutsch).
- **Laufende Sitzungen** (Terminal, Telnet, RDP, VNC) enden, wenn die Anmeldung endet: beim Abmelden, nach Ablauf oder wenn ein Passwortwechsel die Sitzung beendet. Kommt der Browser bei viel Ausgabe nicht nach, wird das Gerät gebremst, statt dass der Speicher wächst.
- **Bastion / ProxyJump:** SSH über einen Jump-Host (eine Ebene). Funktioniert für Terminal, SFTP, Weiterleitungen und Tests.
- **Gruppen, Farben, Notizen** und Filter in der Seitenleiste; **Verbindung testen** vor dem Speichern.
- **Host-Key-Prüfung** nach Trust-On-First-Use (`data/known_hosts`) mit Warnung bei Abweichung.
- **RDP-Zertifikatsprüfung** nach Trust-On-First-Use (`data/rdp_known_hosts.json`): Ändert sich der Schlüssel des Servers, bricht die App vor der Anmeldung ab, damit kein Man-in-the-Middle das Passwort sieht. Admins setzen den gespeicherten Schlüssel im Verbindungsdialog zurück (**Server-Schlüssel vergessen**, gilt auch für SSH).

## Arbeiten im Terminal
- **Geteilte Ansicht** mit bis zu vier Terminals pro Tab, **Broadcast** der Eingabe an alle Terminals.
- **Suche** im Terminalverlauf und **Export** des Verlaufs als Textdatei; Schriftgröße, Vollbild und Öffnen in eigenem Browser-Tab (Solo-Ansicht).
- **Makros & Skripte:** Bibliothek mit Ordnern und Unterordnern, Suche, Umbenennen/Verschieben per Drag & Drop, Beschreibung, eigenen Variablen `{NAME}` und Platzhaltern `{host}`, `{username}`, `{port}`. Makros laufen Zeile für Zeile, Skripte als Ganzes (`#!` wählt den Interpreter). Import und Export als `.txt` (mit Kopfzeilen), `.json` (strukturiert, auch ganze Ordner) oder ohne Endung (nur Inhalt). Eigene Einträge sind privat, lassen sich für alle oder (Admins) für Benutzergruppen freigeben – andere dürfen sie dann ausführen und kopieren. Anleitung: [Makros & Skripte](../anleitungen/25-makros-und-skripte.md).
- **Geräte-APIs in Multi-Exec (Admins):** Nachrichten an Lightware LW3 (TCP 6107), SVSI N-Series (TCP 50002), Crestron REST (CresNext, HTTPS mit Anmeldung), HTTP/REST bzw. NMOS (optional Basic-Auth) und einfache TCP-Text-Schnittstellen senden, Antworten je Nachricht sehen; bis zu 20 Geräte und 50 Nachrichten auf einmal. Art aus der erkannten Plattform oder von Hand; Hinweise, was am Gerät einzustellen ist; automatische Einrichtung (Port/TLS suchen, speichern, prüfen) ohne Änderung am Gerät; bei Crestron auf Wunsch Authentifizierung über die SSH-Konsole einschalten (mit Bestätigung). Anleitung: [Geräte-APIs](../anleitungen/26-geraete-apis.md).
- **Post-Login-Befehle:** pro Verbindung hinterlegte Befehle, die nach dem Login automatisch laufen.
- **Multi-Exec:** Befehle, Makros oder Skripte aus der Bibliothek (links im Dialog) parallel auf bis zu 20 SSH-Geräten ausführen, mit Ergebnis pro Gerät: Erfolg nur bei Exit-Status 0 (bei mehreren Zeilen zählt die letzte), Ausgabe und Fehlerausgabe getrennt, je 1 MB. Ein Befehl darf höchstens `MULTIEXEC_TIMEOUT` Sekunden laufen (Standard 60), danach wird er als abgebrochen angezeigt. Die Geräteauswahl ist nach Verbindungsgruppe (Standort) gegliedert, lässt sich filtern und gruppenweise an- oder abwählen.

## Dateien, Schlüssel, Netzwerk
- **SFTP-Dateimanager:** Browsen, Hoch- und Herunterladen, Umbenennen, Löschen, Ordner anlegen. Dateien bis 512 MB werden in beide Richtungen als Datenstrom übertragen; ein abgebrochener Upload hinterlässt keine Teil-Datei. Aktionen in kurzer Folge nutzen dieselbe SSH-Anmeldung (bis 45 s nach der letzten Aktion).
- **Schlüsselverwaltung:** Ed25519/RSA erzeugen oder importieren, öffentlichen Schlüssel per Klick auf dem Server installieren (wie `ssh-copy-id`).
- **Port-Weiterleitungen:** lokal (`-L`), remote (`-R`) und dynamisch (`-D`, SOCKS5), optional mit Autostart. Normalbenutzer binden nur an `127.0.0.1`; Netzwerk-Adressen (z. B. `0.0.0.0`) sind Admins vorbehalten (`FORWARD_PUBLIC`) und nehmen nur Clients aus `FORWARD_ALLOW` an. Ein SOCKS5-Proxy auf einer Netzwerk-Adresse verlangt Benutzername und Passwort; nach 5 Fehlversuchen wird die Quell-Adresse 60 Sekunden abgewiesen. Stoppen einer Weiterleitung (oder Abmelden) beendet auch ihre offenen Verbindungen. Je Weiterleitung höchstens 64 gleichzeitige Verbindungen, Verbindungen ohne Datenverkehr enden nach 2 Stunden.
- **Netzwerk-Discovery** (Admins): Subnetz-Scan nach SSH, Telnet, RDP und VNC mit Banner-Erkennung, wahlweise über eine bestimmte Schnittstelle des Controllers; Treffer per Klick als Verbindung übernehmen. Optional SNMP v1/v2c/v3 und Erkennung von AV-Standards (NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay) und der Lichtsteuerung (sACN mithören, Art-Net per ArtPoll, RDM/RDMnet, OSC, KiNET, MA-Net) sowie von Codecs und Mediensteuerungen (Crestron NVX und Steuerprozessoren per Autodiscovery/CIP, AMX SVSI per N-Series-API, AMX NetLinx per Beacon/ICSP, Lightware per LW3, Matrox per MAC-Hersteller/mDNS/NMOS) und weiterer Standards (seit v1.78: PTP mithören, ONVIF per WS-Discovery, PJLink, VISCA over IP, KNXnet/IP, UPnP/SSDP, LLDP über SNMP, PosiStageNet, Ember+, AES70, Google Cast, RTP-MIDI, MVR-xchange, ST 2022, JPEG XS, SRT); seit v1.81 zusätzlich Version bzw. Variante der Standards (NDI 5/6/HX/Bridge, Dante AES67/DDM, Milan, ST 2110-Teile, NMOS IS-xx, ONVIF-Profile, PJLink-Klasse, PTP-Profil, RDMnet, Art-Net 3/4, KNX Routing/Tunneling).
- **Geräte & Überwachung** (Admins bearbeiten, alle anderen nur lesen): Geräte-Inventar (fest höchstens 500 Geräte, Zähler „x / 500“) im Baum mit verschlüsselt gespeicherten SNMP-/Login-Daten, SNMP-Polling und Trap-Empfang (v1/v2c/v3).
- **Multi-LAN:** ausgehende Verbindungen an eine Schnittstelle binden; Web-UI und Firmware-Server auf bestimmte Netze beschränken.

## Firmware für AV-Geräte
- **Firmware-Ablage** mit Gerätetyp, Version, SHA-256-Prüfsumme und empfohlener Version (`current`) pro Gerätetyp.
- **TFTP-Server** (nur lesen) und **SFTP-Server** (nur lesen, Login mit App-Benutzer oder eigenem SSH-Schlüssel; Benutzer mit 2FA nur per Schlüssel, gleiche Login-Bremse wie im Web, nur die für den Benutzer sichtbare Firmware) zur Verteilung an die Geräte.
- Der Firmware-Dialog zeigt die **Download-Adressen** pro Schnittstelle und fertige TFTP-/SFTP-URLs zum Kopieren.
- **Firmware-Installation** (Admins, Reiter im Firmware-Dialog): bis zu 5 Versionen je Gerätetyp; Installationsbefehl per SSH oder HTTP-API (Vorlagen mit Platzhaltern) sofort oder geplant an ausgewählte Geräte, über LAN oder WLAN; TFTP/SFTP starten bei Bedarf selbst; jede Installation im **Installationsprotokoll**, exportierbar als CSV, JSONL oder .log ([Anleitung 23](../anleitungen/23-firmware-installation.md)).

## Sicherheit und Verwaltung
- **Login ist Pflicht.** Lokale Benutzer mit Passwort und/oder **TOTP-2FA**, **LDAP/Active Directory** und **Single Sign-On per OIDC** (Keycloak, Authentik, Entra ID).
- **Benutzergruppen** mit Admin-Recht; Verbindungen lassen sich pro Gruppe freigeben.
- **Verschlüsselter Tresor:** Zugangsdaten pro Benutzer mit AES-256-GCM verschlüsselt; der Schlüssel liegt nur im Arbeitsspeicher.
- **Team-Zugangsdaten:** Teammitglieder können gespeicherte Zugangsdaten nutzen, ohne sie zu sehen.
- **HTTPS** standardmäßig (selbstsigniert oder eigenes Zertifikat), automatische Umleitung von `http://`.
- **Audit-Log** mit Benutzer, Zeit und Client-IP; Export an **SIEM** (Syslog/Wazuh, Webhook).
- **Logging** (nur Admins): alle Aktivitäten der App (Anmeldungen, Sitzungen mit Dauer, Änderungen, Gerätestatus, Traps, Firmware, Netzwerksuche, Wartung, Systemmeldungen) im Logviewer mit Filtern nach Zeitraum, Level, Kategorie, Ereignistyp, Benutzer und Text; Live-Ansicht, CSV-/JSONL-Export; höchstens 30 Tage oder 1 GB; Archivierung gzip-komprimiert auf USB-Laufwerk oder zusätzliche SSD ([Anleitung 10](../anleitungen/10-logging.md)).
- **Schwellwerte & Alarme:** SNMP-Messwerte (CPU, RAM, Datenträger/Flash, Temperatur, Lüfter, Netzteil, Auslastung, Fehler, Multicast, PoE, IGMP-Querier, PTP) mit Warn-/Kritisch-Schwellen, Hysterese und Entprellung; Vorlagen je Gerätetyp, eigene Regeln und OIDs; Abfrageintervall global, je Gruppe oder Gerät; Alarme mit Quittierung in der App und gesammelt per E-Mail; Wartungsmodus je Gerät ([Anleitung 11](../anleitungen/11-schwellwerte-und-alarme.md)).
- **Statusanzeige** `/status`: Geräte und AV-LAN je Netzwerkschnittstelle (Link, Geschwindigkeit, Geräte, Alarme) mit offenen Alarmen als Vollbildseite für Wand- und Leitstellenbildschirme, barrierearm (Symbol + Text, Schriftgröße, hoher Kontrast, Tastatur, Bildschirmleser); widerrufbarer, nur lesender **Anzeige-Link** ohne Anmeldung, auf Adressen/Schnittstellen beschränkbar; Quittieren mit eigener Anmeldung; Gruppenrecht **Alarme quittieren** ohne Admin-Rechte ([Anleitung 31](../anleitungen/31-statusanzeige.md)).
- **Inventarliste nach Gruppen** (Geräte & Überwachung → Inventar, für alle Angemeldeten): alle Geräte aufgeschlüsselt nach Gruppennamen (jeder Gruppenpfad einzeln oder nur oberste Ebene), Anzahl und Zustand je Gruppe mit Summe, Gruppe und Filter wählbar, Spalten zuschaltbar (u. a. Firmware, Seriennummer, Notizen); Export als CSV für Excel (Semikolon, UTF-8 mit BOM, Formel-Schutz) und Drucken/PDF ([Anleitung 33](../anleitungen/33-inventarliste.md)).
- **DSGVO-Funktionen:** Aufbewahrungsfrist, Pseudonymisierung, Datenauskunft, verschlüsselte Backups.
- **Eigene Zertifizierungsstelle** (Admins, Schlüsselverwaltung → Zertifizierungsstelle): X.509-CA mit Name Constraints, Zertifikat für die Weboberfläche (ohne Neustart, automatisch erneuert) und Zertifikate für Geräte per Formular oder CSR; Stammzertifikat unter `/ca.crt` ([Anleitung 21](../anleitungen/21-zertifizierungsstelle.md)).
- **SSH-Zertifizierungsstelle** (Schlüsselverwaltung → SSH-CA): kurzlebige OpenSSH-Benutzerzertifikate (eigene bis 168 h, für Verbindungen aus AV Pilot wenige Minuten, je angemeldetem Benutzer), Principals je Benutzergruppe mit optionaler Adressbeschränkung, optional nur mit zweitem Faktor; Host-Zertifikate für Geräte (strenger Modus ohne Vertrauen beim ersten Kontakt), Geräte-Einrichtung per Skript (`TrustedUserCAKeys`, `HostCertificate`, `RevokedKeys`), Sperrliste, Protokoll ([Anleitung 32](../anleitungen/32-ssh-zertifizierungsstelle.md)).
- **Admin-Menü Einstellungen** (nur Admin-Gruppen): alle Parameter und Umgebungsvariablen in der Oberfläche, Vorrang Admin-Menü > Umgebung > Standard, Prüfung beim Speichern, Neustart per Klick, Schutz vor Aussperren ([Anleitung 27](../anleitungen/27-einstellungen.md)).
- **Demo-Szenarien** (Admins): 9 fertige Beispiel-Installationen mit simulierten Geräten, Verlauf, Alarmen und Traps; Demo-Geräte werden nie über das Netz abgefragt und lösen keine E-Mails aus ([Anleitung 19](../anleitungen/19-demo-szenarien.md)).
- **Export und Archiv** als JSON; Archive immer mit Passphrase verschlüsselt (seit v1.72.0).
- **Komplett-Sicherung** (nur Admins): alle Daten (Benutzer, Verbindungen, Tresore, Schlüssel, CA, Geräte-Inventar, optional Monitoring-Verlauf, Firmware, App-Log) in einer mit AES-256-GCM verschlüsselten Datei; Download, Kopie auf USB/SSD, Hochladen und Wiederherstellen mit automatischem Neustart. Vor jedem App-Update sichert AV Pilot den alten Stand automatisch; bis die Sicherung fertig ist, läuft ein Wartebetrieb (`/health` antwortet, Anmeldung gesperrt), und eine fehlgeschlagene Sicherung verhindert den Start mit ungesichertem Stand ([Anleitung 22](../anleitungen/22-sicherung-und-update.md)). Handbücher sind optional (bei Nein werden die Verweise in der Sicherung getrennt).
- **Handbücher & Datenblätter** (Reiter am Gerät): Dokumente je Hersteller/Modell per Adresse (Download im Hintergrund, eine Datei zur Zeit, bandbreitenbegrenzt, Speichergrenzen) oder Upload, Links auf Support-Seiten; die App sucht nicht selbst im Internet ([Anleitung 23](../anleitungen/24-handbuecher.md)).

## Oberfläche
- Sprachen **Deutsch, Englisch, Französisch, Italienisch, Polnisch, Spanisch, Tschechisch, Dänisch, Schwedisch, Finnisch, Niederländisch** (automatisch nach Browser-Sprache; auch die F1-Hilfe mit ihren Bildern).
- **Hell/Dunkel** nach Systemeinstellung oder manuell; Sprache und Farbschema pro Benutzer am Konto (Benutzermenü in der Kopfleiste); einheitliche [Lucide](https://lucide.dev)-Icons.
- Seitenleiste in der Breite verstellbar, ausblendbar, links oder rechts andockbar.
- Vollständig per **Tastatur** bedienbar; eingebaute Anleitung per **F1**.
- Läuft komplett **offline**: alle Bibliotheken und Icons sind eingebettet.

## Installation und Betrieb
- **Linux-Pakete** (.deb, .rpm, .tar.gz) mit systemd-Dienst und **Container-Image** `ghcr.io/traxpoint/av-pilot` (linux/amd64, mit cosign signiert) zu jedem Release ([Anleitung 28](../anleitungen/28-installation-linux.md)). Auf den NETGEAR Align Controller kommt AV Pilot nur über den NETGEAR Align AppHub ([Anleitung 29](../anleitungen/29-align-apphub.md)).
- **Reverse Proxy:** Oberfläche unter einem Unterpfad (`BASE_PATH` oder `X-Forwarded-Prefix`); `/health` als einfache Lebendprüfung, `/healthz` mit dem Zustand der Prüfungen (Einzelheiten nur für angemeldete Admins).
- **Ohne Host-Netz** (`NETWORK_MODE`): erkennt Container-Netze selbst, überspringt dann die Multicast-Erkennung und zeigt einen Hinweis.

---
[← Zurück zum Handbuch](../README.md)
