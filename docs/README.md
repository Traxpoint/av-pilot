# AV Pilot – Handbuch

**AV-Geräte Verbindungsmanager und Überwachung für den NETGEAR Align Controller.**

Dieses Handbuch zeigt Schritt für Schritt, wie Sie mit AV Pilot arbeiten. Jede Anleitung hat
Bildschirmfotos aus der laufenden App. Rote Rahmen mit Nummern zeigen, wo Sie klicken oder etwas
eintragen; die Nummern entsprechen den Schritten im Text.

> Installation und Start beschreibt die [README](../README.md#schnellstart-docker).
> English version: [docs/en](en/README.md) (mit englischen Anleitungen und Bildern).
>
> Dieselben Anleitungen stecken auch in der App: **F1** drücken und den Reiter **Anleitungen** öffnen.

## Anleitungen

| Nr. | Anleitung | Für wen |
|---|---|---|
| 1 | [Erste Anmeldung und Überblick](anleitungen/01-erste-anmeldung.md) | alle |
| 2 | [Verbindung anlegen (SSH, Telnet, RDP, VNC)](anleitungen/02-verbindung-anlegen.md) | alle |
| 3 | [Gerät anlegen und im Gerätebaum finden](anleitungen/03-geraet-anlegen.md) | Admins |
| 4 | [Geräte im Netz finden (Discovery mit SNMP)](anleitungen/04-discovery-snmp.md) | Admins |
| 5 | [Überwachung (Monitoring) einrichten](anleitungen/05-monitoring-einrichten.md) | Admins |
| 6 | [SNMP-Traps empfangen und per E-Mail melden](anleitungen/06-traps-und-email.md) | Admins |
| 7 | [Überwachungsdatenbank warten](anleitungen/07-datenbank-wartung.md) | Admins |
| 8 | [Benutzer, Gruppen und Rechte](anleitungen/08-benutzer-und-rollen.md) | Admins |
| 9 | [Eigenes Passwort ändern](anleitungen/09-passwort-aendern.md) | alle |
| 10 | [Logging: Aktivitäten ansehen, filtern und archivieren](anleitungen/10-logging.md) | Admins |
| 11 | [Schwellwerte und Alarme: Messwerte überwachen und melden](anleitungen/11-schwellwerte-und-alarme.md) | Admins |
| 18 | [Eigene AV-Standards anlegen](anleitungen/18-eigene-av-standards.md) | Admins |
| 19 | [Demo-Szenarien laden](anleitungen/19-demo-szenarien.md) | Admins |
| 20 | [Gerätedaten im Hauptfenster: Werte und Verfügbarkeit](anleitungen/20-geraeteansicht.md) | alle |
| 21 | [Eigene Zertifizierungsstelle (CA) für TLS-Zertifikate](anleitungen/21-zertifizierungsstelle.md) | Admins |
| 22 | [Komplett-Sicherung, App-Update und Umzug](anleitungen/22-sicherung-und-update.md) | Admins |
| 23 | [Firmware auf Geräten installieren (geplant, LAN oder WLAN)](anleitungen/23-firmware-installation.md) | Admins |
| 24 | [Handbücher und Datenblätter zu Geräten](anleitungen/24-handbuecher.md) | alle (Pflege: Admins) |
| 25 | [Makros und Skripte in Multi-Exec](anleitungen/25-makros-und-skripte.md) | alle |
| 26 | [Geräte-APIs in Multi-Exec](anleitungen/26-geraete-apis.md) | Admins |
| 27 | [Einstellungen: alle Parameter im Admin-Menü](anleitungen/27-einstellungen.md) | Admins |
| 28 | [AV Pilot unter Linux installieren (.deb, .rpm)](anleitungen/28-installation-linux.md) | Admins |
| 29 | [AV Pilot und der NETGEAR Align AppHub](anleitungen/29-align-apphub.md) | Admins |
| 30 | [Sprache, Farbschema und Barrierefreiheit festlegen](anleitungen/30-persoenliche-einstellungen.md) | alle |
| 31 | [Statusanzeige für Wand- und Leitstellenbildschirme](anleitungen/31-statusanzeige.md) | alle (Anzeige-Links: Admins) |
| 32 | [SSH-Zertifizierungsstelle: Anmeldung mit kurzlebigen SSH-Zertifikaten](anleitungen/32-ssh-zertifizierungsstelle.md) | Admins (eigenes Zertifikat: alle mit Rolle) |
| 33 | [Inventarliste nach Gruppen: Anzahl je Gruppe, CSV und PDF](anleitungen/33-inventarliste.md) | alle |
| 34 | [Einrichtungsassistent: die ersten Schritte als Admin](anleitungen/34-einrichtungsassistent.md) | Admins |
| 35 | [Streams ansehen mit VLC: Player-Helfer für Windows, macOS und Linux](anleitungen/35-streams.md) | alle (Streams pflegen: Admins) |
| 36 | [Übersicht, Suche und schnelle Bedienung](anleitungen/36-uebersicht-und-bedienung.md) | alle |

**Einrichtung per Umgebungsvariablen** (einfacher im Admin-Menü **Einstellungen**, Anleitung 27; sonst am Align Controller in der App-Verwaltung):

| Nr. | Anleitung | Für wen |
|---|---|---|
| 12 | [Einstellungen per Umgebungsvariable setzen](anleitungen/12-umgebungsvariablen.md) | Admins |
| 13 | [Zweiten Align Controller koppeln (Active-Active)](anleitungen/13-active-active.md) | Admins |
| 14 | [24/7-Betrieb: Heartbeat, Uhrprüfung, Statusmail](anleitungen/14-heartbeat-uhr.md) | Admins |
| 15 | [Zugriff absichern: Netze, HTTPS, Zertifikat](anleitungen/15-zugriff-https.md) | Admins |
| 16 | [Firmware-Server und Trap-Empfang](anleitungen/16-firmware-traps.md) | Admins |
| 17 | [Speicher: Log-Archiv, Aufbewahrung, SIEM](anleitungen/17-speicher-archiv-siem.md) | Admins |

Typischer Ablauf bei einer neuen Installation: **1 → 8** (Benutzer anlegen) **→ 4** (Geräte finden)
**→ 5** (überwachen) **→ 11** (Schwellwerte) **→ 6** (bei Störungen benachrichtigen) **→ 2** (Zugänge für die tägliche Arbeit).

## Nachschlagen

| Thema | Inhalt |
|---|---|
| [Funktionsübersicht](referenz/funktionen.md) | alle Funktionen im Detail |
| [Bedienung](referenz/bedienung.md) | Symbolleiste, Tastenkürzel |
| [Geräte, SNMP und AV-Standards](referenz/geraete-snmp.md) | Erkennung der Standards, Traps, Überwachungsdatenbank technisch |
| [Firmware-Verteilung und Multi-LAN](referenz/firmware-netzwerk.md) | TFTP/SFTP-Server, mehrere Netzwerkschnittstellen |
| [Benutzer, Sicherheit und Datenschutz](referenz/benutzer-sicherheit.md) | 2FA, LDAP, SSO, Tresor, DSGVO |
| [Konfiguration](referenz/konfiguration.md) | alle Umgebungsvariablen, Datenverzeichnis |
| [Fehlerbehebung](referenz/fehlerbehebung.md) | häufige Probleme, unterstützte Browser |
| [Entwicklung](referenz/entwicklung.md) | bauen, testen, Architektur |
| [Automatisierte Tests](tests/README.md) | Teststufen, Testkatalog, Tests ausführen und ergänzen |

In der App öffnet **F1** (oder das Fragezeichen in der Symbolleiste) die Hilfe mit den Reitern **Anleitungen** (bebilderte Abläufe in allen elf Oberflächensprachen, mit Ablaufgrafik und Bild-Zoom) und **Nachschlagen**.

## Rollen auf einen Blick

| Funktion | Admin | Benutzer ohne Admin-Recht |
|---|---|---|
| Eigene Verbindungen anlegen und nutzen | ja | ja |
| Freigegebene Verbindungen nutzen | ja | ja (je nach Gruppe) |
| Geräte & Überwachung ansehen (Baum, Status, Verlauf, Traps) | ja | ja, **nur lesen** |
| Geräte anlegen, ändern, löschen, SNMP-Zugangsdaten | ja | nein |
| Discovery, Trap-Einstellungen, E-Mail-Benachrichtigung | ja | nein (sieht nur die Empfänger) |
| Datenbank-Wartung (gelbes Datenbank-Symbol) | ja | nein |
| Benutzer, Gruppen, LDAP, SSO, Audit-Log | ja | nein |
| Logging, Admin-Menü Einstellungen | ja | nein (ausgeblendet) |
| Firmware hochladen und auf Geräten installieren | ja | nein |
| Komplett-Sicherung, Wiederherstellung, Demo-Szenarien | ja | nein |
| Zertifizierungsstelle verwalten | ja | nein |
| SSH-CA verwalten, Geräte einrichten | ja | nein |
| Eigenes SSH-Zertifikat ausstellen | ja | ja (mit Rolle) |
| Handbücher ansehen | ja | ja (pflegen nur Admins) |
| Streams ansehen und abspielen | ja | ja (eintragen und suchen nur Admins) |
| Makros und Skripte, Multi-Exec | ja | ja (Geräte-APIs nur Admins) |
| Alarme quittieren (Alarmliste, Statusanzeige) | ja | nur in Gruppen mit „Quittieren erlauben“ |
| Eigenes Passwort und 2FA | ja | ja |

## Bilder aktualisieren

Die Bildschirmfotos (`docs/bilder` für dieses Handbuch, `static/help/<sprache>` für die Hilfe in allen elf Sprachen in der
App und die englischen Anleitungen) entstehen automatisch aus einer Demo-Installation, siehe
[scripts/doku-screenshots](../scripts/doku-screenshots/README.md).
