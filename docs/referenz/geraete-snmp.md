# Geräte, SNMP und AV-Standards

Technische Details zu Inventar, Erkennung, Traps und Überwachungsdatenbank. Die Bedienung zeigen die [Anleitungen](../README.md#anleitungen).


Ab v1.29.0 erkennt die Discovery AV-Geräte genauer und übernimmt sie in ein **Geräte-Inventar**
für die Überwachung. Admins legen Geräte an, ändern und löschen sie; alle anderen angemeldeten
Benutzer sehen Baum, Status, Verlauf und Traps **nur lesend** – ohne SNMP-Tab, Zugangsdaten,
SNMPv3-Benutzer, Einstellungen und Datenbank-Wartung (serverseitig durchgesetzt).

**Feste Obergrenze: 500 Geräte** (seit v1.73.0, `devices::MAX_DEVICES`, absichtlich nicht
konfigurierbar). Grund: Lastmessung 2026-12 – ab etwa 1000–2000 SNMP-Geräten werden Controller und
Oberfläche knapp (`GET /api/devices` > 30 s bei 2000). Durchgesetzt im Server für `POST /api/devices`
(400 `{"error":"device_limit"}`), `POST /api/devices/import` (neue Geräte über der Grenze werden
übersprungen, Antwort `created`, `updated`, `skipped`, `device_count`, `device_limit`) und Demo-Szenarien
(Zusammenfassung `devices_skipped`). `GET /api/devices` liefert `device_limit`. Inventare über der
Grenze (Altbestand, Wiederherstellung einer Sicherung, Active-Active-Abgleich mit einem älteren Partner)
werden nie gekürzt; dann sind nur neue Geräte gesperrt, beim Start steht eine Warnung im Log.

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
  | sACN (E1.31) | **passiv**: Mithören der sACN-Multicast-Gruppen 239.255.0.1–239.255.0.16 (Universen 1–16) und der Universe Discovery 239.255.250.214 auf UDP 5568 – liefert Quellname und Universen; Text „sACN“/„E1.31“/„Net3“ |
  | Art-Net | **aktiv**: ein ArtPoll (UDP 6454, reine Abfrage) an die Broadcast-Adresse der gescannten Netze bzw. per Unicast an geroutete Ziele, nur über die gewählte Schnittstelle; die ArtPollReply liefert Kurz-/Langname, Port-Adressen, MAC und RDM-Flag. Passiv: ArtPoll (Pult/Controller) und Broadcast-ArtDmx anderer Geräte. MAC-OUI Artistic Licence, Text „Art-Net“ |
  | RDM/RDMnet (E1.20/E1.33) | RDM-Flag (Status1) in der ArtPollReply, ArtTodData, mDNS `_rdmnet._tcp` (RDMnet-Broker), Text „RDM“/„RDMnet“ |
  | OSC | mDNS `_osc._udp`, `_osc._tcp`, `_qlab._tcp`; TCP 3032 (ETC Eos), TCP 53000 (QLab) – diese Ports bei Bedarf in die Portliste eintragen |
  | KiNET | MAC-OUI Color Kinetics, Text „KiNET“/„Color Kinetics“ (kein öffentliches Discovery-Protokoll) |
  | MA-Net | MAC-OUI MA Lighting, Text „grandMA2/3“/„MA-Net“ (proprietär, nicht abfragbar) |
  | Crestron (DM NVX, Steuerprozessoren) | **aktiv**: Autodiscovery UDP 41794 (Hostname, Modell, Firmware, MAC; Broadcast der gescannten Netze bzw. Unicast), TCP 41794/41796 (CIP); MAC-OUI 00:10:7F, sysObjectID 1.3.6.1.4.1.3212, Text „Crestron“/„DM-NVX“/„NVX“ |
  | AMX SVSI / NetLinx | **aktiv**: `getStatus` an TCP 50002 (N-Series-API, Antwort `SVSI_TXGEN2:…`/`SVSI_RXGEN2:…`), TCP 1319 (ICSP); **passiv**: AMX-Beacons UDP 9131 (239.255.250.250); MAC-OUIs 00:19:0B (SVSI) und 00:60:9F (AMX), Text „SVSI“/„NetLinx“/„AMX“ |
  | Matrox (ConvertIP, Maevex, Monarch) | MAC-OUI 00:20:FC, mDNS-Hostname `mtxcip-…`, Text „Matrox“/„Maevex“/„ConvertIP“; ConvertIP zusätzlich über NMOS/IPMX |
  | Lightware (UBEX, VINX, TPN/TPX, Taurus/MMX) | **aktiv**: LW3 auf TCP 6107 (`GET /.ProductName`, `/.FirmwareVersion`, `/.SerialNumber`, `/MANAGEMENT/STATUS.CpuTemperature`); Text „Lightware“/„UBEX“/„VINX“ |
  | AES70/OCA | mDNS `_oca._tcp`, `_oca._udp`, `_ocaws._tcp`; Text „AES70“/„OCP.1“ |
  | PTP (IEEE 1588, SMPTE ST 2059) | **passiv**: Mithören von UDP 319/320 (224.0.1.129) – Announce/Sync = Grandmaster bzw. Leader, Delay_Req = Follower, mit Domain, Clock Class, Priorität und Hersteller aus der Clock-ID; SDP `a=ts-refclk:ptp`; Text „PTP“/„IEEE 1588“/„ST 2059“ |
  | SMPTE ST 2022-6/-7 | SDP `SMPTE2022-6/27000000`, `a=group:DUP`; NMOS-Medientyp `video/SMPTE2022-6`; Text „ST 2022“/„2022-6“/„2022-7“ |
  | JPEG XS | SDP `jxsv/90000`; NMOS-Medientyp `video/jxsv`; Text „JPEG XS“ |
  | SRT | kein fester Port, nur Text „SRT“/„Secure Reliable Transport“ in SNMP/Namen (oder eigener Standard mit Port) |
  | ONVIF/RTSP | **aktiv**: WS-Discovery-Probe (UDP 3702, 239.255.255.250) – Name, Modell, Hersteller und Typen aus den Scopes; TCP 554 (RTSP) in der Portliste; Text „ONVIF“ |
  | PJLink | **aktiv**: TCP 4352 – Begrüßung `PJLINK 0/1`; ohne Passwortschutz `%1NAME`, `%1INF1` (Hersteller), `%1INF2` (Modell), `%1CLSS`; Class-2-Suche `%2SRCH` (UDP 4352, nur in die gescannten Netze); Text „PJLink“ |
  | VISCA over IP | **aktiv**: `CAM_VersionInq` an UDP 52381 – Hersteller-, Modell- und ROM-Kennung; Text „VISCA“ |
  | Google Cast | mDNS `_googlecast._tcp` (TXT `md` = Modell, `fn` = Name); TCP 8009 in der Portliste; Text „Chromecast“/„Google Cast“ |
  | UPnP/SSDP/DLNA | **aktiv**: M-SEARCH (UDP 1900, 239.255.255.250) und die Gerätebeschreibung unter LOCATION (nur am antwortenden Gerät selbst: Hersteller, Modell, Name, Seriennummer); Text „UPnP“/„DLNA“. Allgemeiner Standard: meldet auch PCs und Router, solche Treffer werden in der Discovery nicht automatisch angehakt |
  | LLDP | nur mit **SNMP** im Scan: LLDP-MIB (1.0.8802.1.1.2) der per SNMP erreichten Switches – Nachbarn mit Management-Adresse, Systemname, -beschreibung und Switch-Port; der Switch selbst bekommt LLDP. Rohe LLDP-Rahmen (EtherType 0x88CC) werden nicht mitgelesen |
  | PosiStageNet (PSN) | **passiv**: Mithören von UDP 56565 (236.10.10.10) – Systemname aus dem Info-Paket; Text „PosiStageNet“ |
  | RTP-MIDI/AppleMIDI | mDNS `_apple-midi._udp`; Text „RTP-MIDI“/„AppleMIDI“ |
  | Ember+ | **aktiv**: S101-Keep-Alive an TCP 9000 (üblicher Port, z. B. DHD; Antwort mit S101-Rahmen); Text „Ember+“ |
  | MVR-xchange | mDNS `_mvrxchange._tcp`; TCP 42424 (grandMA3) in der Portliste; Text „MVR-xchange“ |
  | KNXnet/IP | **aktiv**: SEARCH_REQUEST an UDP 3671 (224.0.23.12) – Gerätename, Seriennummer, MAC, Individualadresse; Text „KNX“ |

  **Lichtsteuerung:** die Option **Lichtsteuerung erkennen** (standardmäßig an) schaltet sACN-Mithören
  und ArtPoll ein. Port 6454 wird dafür kurz gebunden; ist er belegt, fragt AV Pilot von einem freien
  Port (Art-Net-4-Knoten antworten dann nicht immer). Nicht erkannt werden ältere bzw. herstellereigene
  Protokolle ohne öffentliche Abfrage (Pathport, Strand ShowNet, ENTTEC ESP, ETCNet2) – solche Geräte
  sprechen heute meist zusätzlich sACN oder Art-Net. Weitere MAC-Hersteller der Lichttechnik (ETC,
  Pathway, Strand, Avolites, Martin, Robe, High End, Chauvet, GLP, Clay Paky) erscheinen als Hersteller.
  Lichtgeräte erhalten automatisch den Gerätetyp **Licht** mit eigener Alarmvorlage.

  **Codecs und Steuerungen:** die Option **Codecs und Steuerungen erkennen** (standardmäßig an)
  schaltet die Abfragen von Crestron, AMX/SVSI und Lightware sowie das Mithören der AMX-Beacons ein.
  Alle Abfragen sind nur lesend. Aus Modell bzw. Antwort ergibt sich die **Rolle**: Encoder, Decoder,
  Encoder/Decoder (z. B. DM-NVX-35x, UBEX-F110), Switcher (Taurus, MMX, DMPS, SVSI-Fensterprozessor),
  Recorder oder **Mediensteuerung** (Crestron CP/MC/PRO/RMC/VC-4, AMX NX/NI/NetLinx). Steuerungen
  erhalten den Gerätetyp **Mediensteuerung** (Vorlage „Mediensteuerung“: Hersteller-API, Antwortzeit,
  CPU, Speicher, Temperatur), Codecs den Typ **Video**. Die Vorlage „Codec-API“ warnt bei allen
  Plattform-Geräten, wenn die Hersteller-API nicht mehr antwortet; beide Vorlagen werden bei einem
  Update einmalig ergänzt. In der Überwachung (Schalter **Hersteller-API abfragen**) fragt AV Pilot
  Crestron per Autodiscovery-Unicast bzw. CIP-Port, SVSI per `getStatus`, NetLinx über den ICSP-Port
  und Lightware per LW3 ab; Messgröße `api_down`, bei Lightware zusätzlich `temp` („CPU (LW3)“).
  Firmware-Wechsel schreibt AV Pilot ins App-Log (`device.firmware`). Getestet ist das bisher nur mit
  simulierten Geräten nach den Hersteller-Dokumentationen.

  **Weitere Standards** (seit v1.78): die Option **Weitere Standards erkennen** (standardmäßig an)
  hört PTP und PosiStageNet mit, schickt je einmal (bei kurzer Scandauer zweimal) eine WS-Discovery-,
  SSDP-, KNX- und PJLink-Suche und fragt je Host PJLink (TCP 4352), VISCA (UDP 52381) und Ember+
  (TCP 9000) ab – wie bei den Codecs bei bis zu 256 Zielen alle, sonst nur die Hosts, die sich gemeldet
  haben. Mit SNMP liest sie zusätzlich die LLDP-Nachbarn der Switches. Alles ist nur lesend. Gefundene
  Daten (Hersteller, Modell, Name, Firmware, MAC) übernimmt AV Pilot beim Hinzufügen als Herstellerdaten,
  die Infozeilen (PTP-Rolle, UPnP-Typ, LLDP-Port …) landen in den Stammdaten. Gerätetypen: Kameras,
  Projektoren, ST 2022/JPEG XS/SRT → **Video**, AES70 → **Audio**, KNX und Ember+ → **Mediensteuerung**,
  PSN und MVR-xchange → **Licht**. PTP-Ports 319/320 sind privilegiert: ohne Root bzw.
  `CAP_NET_BIND_SERVICE` (im .deb/.rpm-Dienst gesetzt) bleibt das PTP-Mithören still aus.

  **AMX SVSI** (seit v1.78): AV Pilot hört zusätzlich die SVSI-Discovery-Pakete (UDP 50019,
  239.254.12.16) mit, wertet die XML-Antwort des Windowing Processors (N3510) aus, leitet das Modell
  aus dem Anfang der Seriennummer ab (z. B. `N2412A-1492000011` → N2412A) und fragt in der Überwachung
  nach kurzer Pause ein zweites Mal, wenn Port 50002 gerade von einer Mediensteuerung belegt ist (der
  Port nimmt nur eine Verbindung an).

  **Versionen und Varianten** (seit v1.81): Zu vielen Standards zeigt AV Pilot zusätzlich die Version
  bzw. Variante – in der Discovery und am Gerät als Zusatz im Standard-Abzeichen (Tooltip mit Quelle),
  in den Stammdaten unter „Versionen/Varianten“. Ermittelt wird nur, was die Geräte ohnehin melden:

  | Standard | Varianten | Quelle |
  |---|---|---|
  | NDI | NDI 5/6 (bzw. SDK-Version wie 5.6), NDI\|HX, HX2, HX3, NDI Bridge, NDI Discovery Server | mDNS-Name/TXT, Modell, sysDescr, Banner; TCP 5959 (Discovery Server) und 5990 (Bridge) werden bei NDI-Geräten kurz geprüft |
  | Dante | AES67-Modus aktiv, Dante Domain Manager (Server), Plattform (Brooklyn II/3, Ultimo, Broadway …), Firmware | SAP/SDP zusammen mit Dante, mDNS `_dante-ddm-*`, TXT `router_info`/`router_vers` |
  | AVB | Milan bzw. „AVB (ohne Milan-Hinweis)“ | Text „Milan“ in Name/Modell/sysDescr (AVDECC selbst ist Layer 2 und über IP nicht sichtbar) |
  | SMPTE ST 2110 | -20 (Video), -22 (komprimiert), -30 (Audio), -31 (AES3), -40 (Daten/ANC) | SDP-Medienzeilen (SAP), IS-04-Flows (`media_type`), Text |
  | NMOS | IS-04 Node/Registry/Query mit Versionen, IS-05/-07/-08/-11/-12/-14 mit Version, HTTPS, IS-10 | mDNS-Dienst + TXT `api_ver`/`api_proto`/`api_auth`, Node-API `/x-nmos/`, Device-Controls |
  | ONVIF | Profil S, T, G, M, Q, C, A, D | WS-Discovery-Scopes `onvif://www.onvif.org/Profile/…` |
  | PJLink | Class 1 / Class 2 | `%1CLSS ?`, Antwort auf die Class-2-Suche `%2SRCH` |
  | PTP | SMPTE ST 2059-2, AES67-Medienprofil, IEEE 1588 Default, IEEE 802.1AS; PTPv2.1 | Domain und Nachrichtenintervalle (Schätzung, im Tooltip „vermutet“), `minorVersionPTP` |
  | RDM | RDM über Art-Net, RDMnet (E1.33), RDM (E1.20) | ArtPollReply/ArtTodData, mDNS `_rdmnet._tcp`, Text |
  | Art-Net | Art-Net 4, Art-Net 3/4, Art-Net I/II | Status2/Status3 der ArtPollReply |
  | KNX | Tunneling, Routing, KNX IP Secure (je mit Version) | Dienstfamilien der KNXnet/IP-Suchantwort |

  Beim Hinzufügen bzw. erneuten Übernehmen eines Geräts ersetzen neue Angaben eines Standards die alten,
  andere Standards bleiben. Getestet mit simulierten Geräten (`variant_sim.py`), nicht mit echter Hardware.

  **Eigene AV-Standards** (seit v1.42, Stern-Symbol über dem Baum, nur Admins): Name, Beschreibung,
  Icon/Farbe, optional Gerätetyp und Erkennungsmerkmale – TCP-Ports, mDNS-Diensttypen, MAC-Präfixe,
  Stichwörter (Banner, sysDescr, mDNS-Name, Modell), sysObjectID-Präfixe und bis zu zwei HTTP(S)-Abfragen
  mit Kennung im Antwortkopf/-inhalt; Modus „ein Merkmal genügt“ oder „alle Merkmalsarten“. Keine
  regulären Ausdrücke (nur ASCII-Teiltexte mit Längengrenzen); max. 32 Standards, 16 zusätzliche Ports
  und 16 mDNS-Typen über alle aktiven Standards, HTTP an höchstens 256 Hosts pro Scan, Antworten auf
  256 KiB begrenzt, keine Weiterleitungen, kein Proxy. API-Schlüssel `c_<id>`; gespeichert in den
  Einstellungen (inventory.db, Active-Active-Abgleich). API: `GET /api/av/custom` (alle Angemeldeten,
  Nicht-Admins ohne Merkmale), `POST`/`PUT /api/av/custom[/{id}]`, `DELETE /api/av/custom/{id}`,
  `POST /api/av/custom/test` (Admins). Siehe [Anleitung 18](../anleitungen/18-eigene-av-standards.md).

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
  liegen in der Überwachungsdatenbank (siehe unten). Für den Standardport 162 in Docker
  `-p 162:1162/udp` veröffentlichen.
- **Trap-Einstellungen** (nur Admins) öffnen Sie in der Trap-Ansicht über **Einstellungen**:
  globale Trap-Community, „Auch nicht verifizierte Traps speichern“, Anzeige von Empfangsport
  und Aufbewahrungsdauer sowie die E-Mail-Benachrichtigung.
- **E-Mail bei Traps** (Trap-Einstellungen, nur Admins): bis zu 10 Empfänger. Filter: nur verifizierte Traps, Geräteauswahl, Trap-Name/OID enthalten
  bzw. ausschließen. Drosselung: eine Mail pro Gerät und Trap je *n* Minuten (Standard 5) und
  höchstens *m* Mails pro Stunde (Standard 20); unterdrückte Traps werden in der nächsten Mail
  gezählt. Test-Mail-Knopf, letzter Versand/Fehler wird angezeigt, Änderungen im Audit-Log.
  Nicht-Admins sehen von der Konfiguration nur die Empfängeradressen (in der Trap-Ansicht).
- **E-Mail-Server** (Sicherheit → E-Mail-Server, nur Admins): SMTP-Server, Port,
  STARTTLS/TLS/ohne, Absender, Benutzer und Passwort (verschlüsselt im Team-Tresor, write-only),
  Zertifikatsprüfung abschaltbar; Test-Mail optional an einen eigenen Empfänger. Wird von der
  Trap-Benachrichtigung genutzt.
- **Überwachungsdatenbank (SQLite):** alle periodisch erfassten Daten – jede Geräteabfrage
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

## Fenster Geräte & Überwachung und Status-Punkte (seit v1.47)

- **Eigenes Fenster statt Dialog:** Geräte & Überwachung öffnet als nicht-modales Fenster über dem
  Arbeitsbereich; Seitenleiste, Verbindungen und Terminals bleiben bedienbar. Titelleiste ziehen
  verschiebt (Pfeiltasten bei fokussierter Titelleiste ebenso), Ränder und Ecken ändern die Größe,
  Knöpfe rechts oben: **Minimieren** (Leiste unten links stellt es wieder her), **Maximieren /
  Wiederherstellen** (auch Doppelklick auf die Titelleiste), **Schließen**. Position, Größe,
  Maximiert-Zustand und zuletzt gewählter Reiter bleiben im Browser gespeichert
  (`localStorage` `avpilot_win_devices`, `avpilot_win_devices_tab`). Unter 760 px Breite ist das
  Fenster immer maximiert. Öffnen Sie aus dem Fenster eine Verbindung, wird es minimiert.
- **Reiter Discovery** (nur Admins): die frühere Netzwerk-Discovery; der Radar-Knopf in der
  Symbolleiste ist entfallen. Übernommene Geräte erscheinen sofort im Reiter Geräte.
- **Status-Punkt = Verfügbarkeit:** grün = erreichbar, rot = nicht erreichbar, grau = noch nicht
  geprüft, nur Ring = letzte Prüfung veraltet (älter als das Dreifache des Prüfintervalls, mindestens
  3 Minuten). Der Tooltip nennt Zeitpunkt und Art der Prüfung (SNMP, API, TCP, Erreichbarkeit).
  Das Fenster lädt den Status alle 15 s nach, ohne offene Formulare zu verwerfen.
- **Erreichbarkeitsprüfung für alle Geräte:** Geräte ohne eigene Überwachung (kein SNMP, kein
  TCP-Prüfport, keine Hersteller-API) werden spätestens alle 60 s per TCP angefragt: Zugangsport,
  in der Discovery gefundene Ports, dann 80/443/22/23 (höchstens 6 Ports, 2 s Wartezeit, parallel).
  Auch „Verbindung abgelehnt“ gilt als erreichbar – ICMP-Ping ist ohne Root-Rechte nicht möglich.
  Diese Prüfungen landen im Verlauf, lösen aber **keine Alarme, E-Mails, Webhooks oder Syslog** aus;
  Zustandswechsel stehen im App-Log nur als Info. Überwachte Geräte verhalten sich wie bisher
  (Abfrageintervall, Alarme). API: `status.reach_ok`, `check_interval`, `monitored` je Gerät.

## Schwellwerte und Alarme

Ab v1.36.0 wertet AV Pilot die per SNMP gesammelten Messwerte gegen Schwellen aus
(Bedienung: [Anleitung 11](../anleitungen/11-schwellwerte-und-alarme.md)).

| Messgröße | Quelle (MIB) | Einheit |
|---|---|---|
| CPU-Last | HOST-RESOURCES `hrProcessorLoad`, UCD-SNMP `ssCpuIdle`, CISCO-PROCESS | % |
| Arbeitsspeicher | HOST-RESOURCES `hrStorage` (RAM), UCD-SNMP `memTotal/memAvail/memBuffer/memCached` | % |
| Datenträger/Flash | HOST-RESOURCES `hrStorage` (fixed disk, flash) | % je Laufwerk |
| Temperatur | ENTITY-SENSOR (celsius, Skalierung/Genauigkeit), LM-SENSORS, NETGEAR BOXSERVICES, CISCO-ENVMON | °C je Sensor |
| Lüfter / Netzteil | ENTITY-SENSOR (rpm, operStatus), NETGEAR BOXSERVICES (Zustand failed), CISCO-ENVMON | Fehler 0/1 |
| Auslastung, Fehler, Verworfen, Multicast | IF-MIB `ifXTable` (64-Bit-Zähler, `ifHighSpeed`), sonst 32 Bit mit Überlaufkorrektur | %, pro Minute |
| Link verloren | IF-MIB `ifOperStatus` bei `ifAdminStatus` up (Erinnerung 24 h) | 0/1 je Port |
| PoE-Budget / PoE-Fehler | POWER-ETHERNET `pethMainPse*`, Port-Erkennung fault/otherFault | %, 0/1 |
| IGMP-Querier / Gruppen | IGMP-STD-MIB (Querier, Cache) | 0/1, Anzahl |
| PTP-Abweichung / -Fehler | PTPBASE-MIB (RFC 8173): Offset zum Master, Port-Zustand (faulty, disabled …) | µs, 0/1 |
| Erreichbarkeit, Antwortzeit, Neustart | Poller (SNMP/TCP), `sysUpTime` | 0/1, ms |
| Eigene OID | beliebige OID, Zahl oder Text, optional Rate pro Minute | frei |

- **Abfrage:** GETBULK-Walks (v2c/v3, v1 mit GETNEXT). Nicht unterstützte MIB-Gruppen werden nach
  einer Stunde erneut versucht. Poller-Takt 5 s, Intervall mindestens 15 s, höchstens 24 h.
- **Intervalle:** Gerät fest oder „Standard“ (`snmp.poll_inherit`): dann Intervall der
  spezifischsten Gruppe aus *Intervalle je Gruppe*, sonst globales Standard-Intervall (300 s).
- **Regeln:** Messgröße, Vergleich (größer/kleiner/gleich/ungleich, Text: gleich/ungleich/enthält),
  Warn- und Kritisch-Schwelle, Hysterese, Anzahl bestätigender Abfragen, Instanzfilter,
  Geltungsbereich (Gerät > Gruppe > AV-Standard > Gerätetyp > alle). Je Messgröße (eigene OIDs je
  OID) gelten nur die spezifischsten Regeln.
- **Gerätetyp:** automatisch aus sysObjectID (z. B. NETGEAR 4526), sysDescr/Modell und AV-Standard
  oder manuell; Vorlagen für Switch, Audio, Video, DSP/Steuerung, Server und Basis.
- **Alarme:** Tabelle `alerts` in `monitoring.db` (offen/beendet, Höchstwert, Quittierung),
  Messwerte in `metric_samples` (Rohwerte) und `metric_hourly` (Stundenmaxima/-mittel);
  Aufbewahrung wie die Abfragen bzw. `ALERT_RETENTION_DAYS` (Standard 365, 0 = unbegrenzt).
  Ereignisse `alert.raise/change/clear/mail.fail` im Logging (Kategorie Überwachung),
  Konfigurationsänderungen und Quittierungen im Audit-Log.
- **E-Mail:** über den E-Mail-Server unter Sicherheit; eine Sammelmail je Gerät und Abfrage,
  Drosselung je Alarm (Standard 15 min) und höchstens n Mails pro Stunde (Standard 30).
- **API:** `GET /api/alerts?active=1&device=<id>`, `GET /api/alerts/summary`,
  `GET /api/devices/{id}/metrics` (alle Angemeldeten); `GET/PUT /api/alerts/config`,
  `POST /api/alerts/{id}/ack` (nur Admins).

## 24/7-Betrieb und Selbstüberwachung

Die Überwachung läuft ohne angemeldeten Benutzer ab dem Start des Containers. Weil der Align
Controller abgestürzte Container nicht zuverlässig neu startet, überwacht sich AV Pilot selbst:

- **Geräte-Inventar in SQLite** (`devices/inventory.db`): Geräte, Gruppen, Schwellwerte und
  Einstellungen werden transaktional gespeichert, nur bei echten Änderungen (`last_seen` allein
  höchstens alle 10 min je Gerät). Ein Absturz oder Stromausfall hinterlässt keine halbe Datei.
  Beim ersten Start wird `devices.json` einmalig übernommen und als `devices.json.migriert`
  aufbewahrt; eine unlesbare Datei wird nie überschrieben, sondern als
  `devices.json.unlesbar-<Zeit>` zur Seite gelegt.
- **Selbstheilung:** Geräteabfrage, Trap-Empfänger, Datenbank-Wartung und Selbstüberwachung laufen
  unter einem Supervisor. Endet ein Task (Panic, Fehler) oder meldet die Geräteabfrage 60 s kein
  Lebenszeichen, wird er protokolliert und neu gestartet. Sperren bleiben nach einem Panic nutzbar.
  Eine einzelne Geräteabfrage dauert höchstens 120 s. Scheitert das Binden des Trap-Ports, wird es
  alle 30 s erneut versucht.
- **Health-Prüfung:** `GET /healthz` (ausführlich, 503 bei Störung; der Docker-HEALTHCHECK nutzt die einfache Lebendprüfung `GET /health`, seit v1.68.1 über `av-pilot healthcheck` statt curl) prüft Geräteabfrage,
  Trap-Empfänger, beide Datenbanken, Speicherplatz, Uhr, Neustarts von Tasks und Heartbeat. Admins
  sehen den Systemzustand oben in der Datenbank-Ansicht (`GET /api/health`).
- **Selbst-Alarm:** Ist eine Prüfung länger als 60 s schlecht, geht eine Mail an die
  Alarm-Empfänger (sonst die Trap-Empfänger), Erinnerung höchstens alle 6 h, Entwarnung bei
  Besserung. Ereignisse `health.*`, `task.restart`, `app.panic`, `clock.*` im Logging.
- **Heartbeat nach außen:** Mit `HEARTBEAT_URL` ruft AV Pilot alle `HEARTBEAT_INTERVAL` Sekunden
  eine URL auf (z. B. Healthchecks.io oder Uptime Kuma Push), solange keine Prüfung fehlschlägt.
  Bleibt der Aufruf aus, meldet der externe Dienst den Ausfall – auch wenn App oder Controller ganz
  stehen. Optional tägliche Statusmail mit `HEARTBEAT_MAIL_HOUR`.
- **Uhrprüfung:** Warnung bei Uhr vor dem Mindestdatum, Zeitsprüngen über 60 s und Abweichung über
  2 min gegen `CLOCK_NTP_SERVER` (SNTP) bzw. den `Date`-Header der Heartbeat-URL. Bei einer
  unplausiblen Uhr oder einem Sprung über 1 h setzt die DB-Wartung einmal aus, damit keine Daten
  anhand einer falschen Zeit gelöscht werden. **NTP am Align Controller einschalten.**
- **Zustellung mit Wiederholung (seit v1.39):** Alarm-, Trap- und Systemmeldungen laufen über eine
  Warteschlange (Tabelle `outbox` in `monitoring.db`). Scheitert die Zustellung, wird sie nach 30 s,
  1, 2, 5, 10, 15, 30 min und danach stündlich wiederholt, bis die eingestellte Frist (Standard 24 h)
  abgelaufen ist; die Warteschlange übersteht Neustarts. Verspätete Meldungen tragen einen Hinweis
  mit dem ursprünglichen Zeitpunkt. Ereignisse `notify.retry/delivered/failed` im Logging.
- **Zusätzliche Alarmkanäle:** unter *Schwellwerte → Benachrichtigung → Zusätzliche Alarmkanäle*:
  **Webhook** (JSON mit `text` für Slack, Mattermost, Teams-Workflows, Rocket.Chat; reiner Text für
  ntfy/Gotify; URL verschlüsselt im Tresor) und/oder **Syslog** (UDP/TCP, RFC 5424, Facility local0),
  wahlweise für Alarme, Traps und Systemzustand, mit Testknopf. API: `GET/PUT /api/notify`,
  `POST /api/notify/test`, `GET /api/notify/outbox` (nur Admins).
- **Größengrenze:** `MONITORING_MAX_MB` (Standard 5120 MB). Wird sie überschritten, löscht die
  stündliche Wartung tageweise die ältesten Rohwerte (der jüngste Tag bleibt), dann die ältesten
  Stundenwerte (7 Tage bleiben) bis auf 90 % der Grenze; Ereignis `monitoring.size_trim`. Anzeige in
  der Datenbank-Ansicht, Warnung im Systemzustand ab 95 %. Messwerte einer Abfrage werden in einer
  Transaktion geschrieben.
- **Herunterfahren:** AV Pilot läuft direkt als PID 1 (seit v1.69.0 ohne `tini`); bei SIGTERM (Update, `docker stop`) schreibt AV Pilot das
  App-Log zu Ende und übernimmt das WAL beider Datenbanken, bevor der Prozess endet.
- **Restart-Policy:** Wo möglich `--restart unless-stopped` setzen (Docker/Compose). Darauf verlässt
  sich die App nicht; ein Totalausfall fällt über den Heartbeat auf.


## Active-Active-Redundanz (zweiter Align Controller, seit v1.40)

Zwei AV-Pilot-Instanzen auf zwei Align Controllern laufen gleichzeitig. Jede fragt alle Geräte
selbst ab, empfängt Traps und führt ihre eigene Überwachungsdatenbank. Fällt ein Controller aus,
überwacht der andere ohne Umschalten weiter.

**Einrichten** (Schritt für Schritt mit Bildern: [Anleitung 13](../anleitungen/13-active-active.md))**:** Auf beiden Knoten `PEER_URL` auf die Adresse des jeweils anderen setzen
(z. B. `https://10.0.0.2:8080`) und `PEER_KEY` auf denselben zufälligen Schlüssel (mind. 32 Zeichen,
z. B. `openssl rand -hex 32`). Den zweiten Knoten **leer** in Betrieb nehmen: Er übernimmt beim ersten
Kontakt Geräteliste, Einstellungen und Zugangsdaten des ersten. Das Datenverzeichnis nicht kopieren
(sonst gleiche Knoten-ID, siehe unten). Ist `WEB_ALLOW` gesetzt, die Adresse des Partners aufnehmen.

- **Partner-Heartbeat:** alle 30 s gegenseitig (`POST /api/peer/heartbeat`). Bleibt er 90 s aus,
  meldet die Prüfung *Redundanz-Partner* im Systemzustand eine Warnung, und die Selbstüberwachung
  schickt eine Mail. Wird ein Knoten geordnet beendet (Update, `docker stop`), meldet er sich vorher
  ab; 10 min lang gilt das als geplante Wartung ohne Alarm.
- **Keine doppelten Mails:** Jedes Gerät ist über einen festen Hash seiner ID genau einem Knoten
  zugeordnet; nur dieser verschickt Alarm-Benachrichtigungen (Mail, Webhook, Syslog). Ist der Partner
  ausgefallen oder abgemeldet, übernimmt der verbleibende Knoten sofort alle Geräte. Im Zweifel
  (Verbindung zwischen den Knoten gestört) benachrichtigen beide.
- **Traps** (`PEER_TRAPS`): `local` (Standard) – Geräte senden Traps nur an einen Knoten, dieser
  benachrichtigt. `both` – Geräte senden an beide Knoten, nur der zuständige benachrichtigt.
  `relay` – jeder Knoten reicht empfangene Traps an den Partner weiter, nur der zuständige
  benachrichtigt (für Geräte, die nur ein Trap-Ziel kennen).
- **Quittierungen** eines Alarms werden an den Partner weitergegeben.
- **Konfigurationsabgleich:** Geräte, Gruppen, Schwellwerte, Benachrichtigungs- und Trap-Einstellungen
  sowie die Zugangsdaten (SNMP, Geräte-Login, SMTP-Passwort, Webhook-URL) werden automatisch
  abgeglichen. Jede gespeicherte Änderung erhöht einen Zähler (unabhängig von der Uhr); der Knoten mit
  dem älteren Stand holt den neueren innerhalb von 30 s. Ändern beide gleichzeitig, gewinnt ein
  Knoten, und auf dem anderen erscheint das Ereignis `peer.conflict` im Logging. Am besten immer auf
  demselben Knoten konfigurieren.
- **Sicherheit:** Jede Anfrage zwischen den Knoten ist mit HMAC-SHA256 über Methode, Pfad, Zeit,
  Knoten-ID und Inhalt signiert (±15 min, Wiederholungen werden abgewiesen). Die Konfiguration wird
  zusätzlich mit AES-256-GCM verschlüsselt übertragen. Deshalb wird das (meist selbstsignierte)
  Zertifikat des Partners nicht geprüft. Die Uhren beider Knoten dürfen höchstens 15 min abweichen
  (NTP einschalten).
- **Knoten-ID:** `data/peer-node.id`, beim ersten Start erzeugt. Melden beide Knoten dieselbe ID,
  weil das Datenverzeichnis kopiert wurde, auf einem Knoten diese Datei löschen und neu starten.
- **Nicht abgeglichen:** Benutzerkonten, Verbindungen, Tresore, Messwerte und Alarmverläufe (jeder
  Knoten misst selbst). Ereignisse `peer.*` im Logging, Details unter `GET /api/health` (`peer`).

---
[← Zurück zum Handbuch](../README.md)

## Demo-Szenarien (seit v1.45)

**Geräte & Überwachung → Demo-Szenarien** (Admins) lädt fertige Beispiel-Installationen: Leitstelle,
TV-Sender, Konferenzbereich, Event-Arena, Hochschule, Museum, Kirche, Hotel und Kreuzfahrtschiff. Jedes
Szenario legt Geräte (eigene Wurzel „Demo …“ im Baum), Verbindungsgruppen, Verbindungen, ggf. eigene
Standards und ein Gruppen-Abfrageintervall an und erzeugt 1–31 Tage Verlauf mit Messwerten, Alarmen und
Traps. Demo-Geräte (ID beginnt mit `demo-`) werden nie über das Netz abgefragt, sondern simuliert; ihre
Werte laufen durch die normale Alarm-Auswertung, lösen aber keine E-Mails, Webhooks oder Syslog aus.
Entfernen löscht alles, was das Szenario angelegt hat. Anleitung:
[19 · Demo-Szenarien laden](../anleitungen/19-demo-szenarien.md), Dateiformat: [demo/README.md](../../demo/README.md).

| API | Methode | Zweck |
|---|---|---|
| `/api/demo` | GET | Szenarien mit Umfang und Ladezustand |
| `/api/demo/{id}/load` | POST `{"days": 7}` | Szenario laden bzw. neu laden (1–31 Tage Verlauf) |
| `/api/demo/{id}/remove` | POST | Szenario entfernen, `all` = alle |
