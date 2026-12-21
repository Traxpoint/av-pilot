# 4 · Geräte im Netz finden (Discovery mit SNMP)

Die **Netzwerk-Discovery** durchsucht ein Subnetz nach Geräten, erkennt offene Dienste, liest per
SNMP Typ und Namen aus und ordnet AV-Standards zu. Gefundene Geräte übernehmen Sie mit einem Klick
ins Inventar. Die Discovery steht nur Admins zur Verfügung.

## Suche einrichten

Klicken Sie in der Symbolleiste auf das **Netzwerkbaum-Symbol** (Geräte & Überwachung) und dann im Fenster auf den Reiter **Discovery**. Der frühere Radar-Knopf in der Symbolleiste ist seit v1.47 entfallen.

![Discovery: Einstellungen](../bilder/18-discovery-einstellungen.png)

1. **Schnittstelle**: das LAN oder WLAN des Controllers, in dem gesucht wird (gekennzeichnet mit
   „LAN“ bzw. „WLAN“). Bei Auswahl wird das Subnetz der Schnittstelle als Ziel eingetragen.
   „automatisch“ trägt alle LAN- und WLAN-Subnetze zugleich ein und sendet die Multicast-Proben in
   jedes dieser Netze.
2. **Ziel**: Subnetz (`192.168.1.0/24`), Bereich (`10.10.1.10-10.10.1.80`) oder einzelner Host,
   mehrere durch Komma getrennt (`192.168.1.0/24, 192.168.50.0/24`); höchstens 1024 Adressen insgesamt. Darunter die **Ports** für den TCP-Scan (vorbelegt u. a. mit 5960 = NDI,
   1710 = Q-SYS, 6970 = SDVoE).
3. **SNMP abfragen** anhaken. Zusätzlich (standardmäßig an) erkennt **AV-Protokolle erkennen**
   Geräte per mDNS/DNS-SD, SAP/SDP und Q-SYS-Discovery.
4. **Communities** (bei v1/v2c, bis zu 5, kommagetrennt) bzw. bei **v3** Benutzer, Authentifizierung
   und Privacy. Gespeichert werden sie nur bei Geräten, die Sie anschließend übernehmen
   (verschlüsselt beim jeweiligen Gerät); im Protokoll tauchen sie nie auf.
5. **Scan starten**.

> **Hinweis Docker:** Die Multicast-Proben (mDNS, SAP, Q-SYS) und die Wahl der Schnittstelle
> funktionieren nur, wenn der Container mit `--network host` läuft. AVB/Milan arbeitet auf Layer 2
> und ist für IP-Scans unsichtbar; solche Geräte legen Sie [von Hand](03-geraet-anlegen.md) an.

## Suche über WLAN

Ist der Rechner mit AV Pilot per WLAN verbunden (oder hat er LAN und WLAN), findet die Discovery
Geräte in beiden Netzen. Die Schnittstellen sind mit „LAN“ bzw. „WLAN“ gekennzeichnet (1); bei
„automatisch“ stehen alle LAN- und WLAN-Subnetze im Ziel (2).

![Discovery über LAN und WLAN](../bilder/41-discovery-lan-wlan.png)

Jeder Treffer zeigt unter der Adresse, über welche Schnittstelle er erreichbar ist (z. B.
`wlan0 · WLAN`, 3).

![Discovery: Treffer aus LAN und WLAN](../bilder/42-discovery-wlan-ergebnis.png)
 Übernommene Geräte werden wie alle anderen überwacht und
verwaltet; die Schnittstelle im Gerät bleibt „automatisch“, damit ein Wechsel zwischen LAN und WLAN
nichts kaputt macht.

- Über WLAN wartet die Suche automatisch länger auf Antworten (Funk-Latenz, Energiesparmodus).
- Geräte im LAN hinter einem WLAN-Router sind erreichbar, solange der Router zwischen WLAN und LAN
  vermittelt (gleiches Subnetz oder geroutet). mDNS, SAP und andere Multicast-Erkennung reichen
  nur so weit, wie der Access Point Multicast weiterleitet.
- **Client-Isolation** („AP-Isolation“, Gäste-WLAN) blockiert Verbindungen zwischen WLAN-Geräten:
  dann findet die Suche dort nichts. In dem Fall die Isolation für dieses WLAN abschalten.
- Unter Docker sieht der Container die WLAN-Schnittstelle nur mit `--network host`.

## Ergebnis übernehmen

![Discovery: Ergebnis](../bilder/19-discovery-ergebnis.png)

Pro Host sehen Sie die erkannten **AV-Standards**, die offenen **Dienste** (Ports, ein Pfeil zeigt
ein erkanntes Banner) und die Antwort auf die **SNMP**-Abfrage (`sysName`, `sysDescr`). Geräte,
die schon im Inventar sind, tragen den Hinweis „im Inventar“ und sind nicht angehakt.

Hinter dem Namen eines Standards steht, soweit das Gerät es verrät, die **Version oder Variante**,
z. B. „NDI · NDI|HX3“, „Dante · AES67-Modus aktiv“, „NMOS · IS-04 v1.3 · IS-05 v1.1“, „ST 2110 ·
ST 2110-20 (Video unkomprimiert)“, „PTP · SMPTE ST 2059-2“ oder „Art-Net · Art-Net 4“. Der Tooltip
nennt die Quelle. Nach dem Übernehmen stehen die Angaben am Gerät (Abzeichen im Kopf und Stammdaten
„Versionen/Varianten“). Welche Varianten erkannt werden, steht in der
[Referenz](../referenz/geraete-snmp.md).

![Discovery: Versionen und Varianten in den Abzeichen](../bilder/90-discovery-varianten.png)

6. Gewünschte Hosts anhaken und **Ausgewählte zu Geräten hinzufügen** klicken.

Die Geräte stehen danach im [Gerätebaum](03-geraet-anlegen.md#gerätebaum-lesen), zunächst
„(ohne Gruppe)“. Als Name dient der SNMP-`sysName` bzw. der mDNS-Name. Hat ein Gerät auf SNMP
geantwortet, übernimmt AV Pilot die passende Community (bzw. die v3-Zugangsdaten) und schaltet
die SNMP-Abfrage alle 5 Minuten ein; die Überwachung läuft also sofort. Vergeben Sie noch eine
Gruppe und passen Sie die [Überwachung](05-monitoring-einrichten.md) bei Bedarf an.

## Lichtsteuerung (sACN, Art-Net)

![Discovery: Lichtsteuerung](../bilder/33-discovery-licht.png)

1. **Lichtsteuerung erkennen** (standardmäßig an): AV Pilot hört während des Scans **sACN** mit
   (Universen 1–16 und Universe Discovery) und sendet einen **Art-Net-ArtPoll**. Der ArtPoll ist eine
   reine Abfrage, geht nur in die gescannten Netze (Broadcast, bei gerouteten Zielen Unicast) und nur
   über die gewählte Schnittstelle.
2. Im Ergebnis stehen bei **Art-Net**-Nodes Kurz- und Langname, die Port-Adressen
   (Net:Sub-Net:Universe) und „RDM“, wenn der Node RDM kann; bei **sACN**-Quellen (meist Pulte oder
   Medienserver) der Quellname und die gesendeten Universen. RDMnet-Broker und OSC-Server erkennt die
   Option „AV-Protokolle“ per DNS-SD, KiNET und MA-Net werden am MAC-Hersteller bzw. Namen erkannt.

Beim Übernehmen wird der Art-Net-Kurzname bzw. der sACN-Quellname zum Gerätenamen, das Art-Net-Modell
landet im Feld Modell und die Lichtdaten erscheinen in den Stammdaten. Lichtgeräte bekommen
automatisch den Gerätetyp **Licht** (eigene Alarmvorlage für Antwortzeit und Paketfehler).

![Gerät mit Art-Net und RDM](../bilder/34-geraet-licht.png)

> **Hinweis:** sACN-Multicast und ArtPoll-Antworten erreichen den Container nur mit
> `--network host`. Viele Lichtnetze nutzen 2.x.x.x/8 oder 10.x.x.x/8 – legen Sie dafür am Controller
> eine Schnittstelle in diesem Netz an und wählen Sie sie als **Schnittstelle**.

## Codecs und Steuerungen (Crestron NVX, AMX SVSI, Matrox, Lightware)

![Discovery: Codecs und Steuerungen](../bilder/35-discovery-codecs.png)

1. **Codecs und Steuerungen erkennen** (standardmäßig an): AV Pilot fragt die Geräte während des
   Scans direkt – nur lesend, an den Geräten wird nichts verändert:
   - **Crestron:** Autodiscovery-Anfrage auf UDP 41794 (wie die Crestron Toolbox, nur in die
     gescannten Netze); die Antwort nennt Hostname, Modell, Firmware und MAC. Zusätzlich wird geprüft,
     ob die CIP-Ports TCP 41794/41796 offen sind.
   - **AMX SVSI (N-Series):** `getStatus` an die N-Series-API auf TCP 50002 – liefert Encoder/Decoder,
     Name, Firmware, Stream und Modus.
   - **AMX NetLinx:** AMX-Beacons auf UDP 9131 (sie kommen nur etwa alle 40 s, ein Scan sieht sie daher
     nicht immer) und der ICSP-Port TCP 1319.
   - **Lightware:** LW3-Abfrage auf TCP 6107 (Produktname, Firmware, Seriennummer).
   - **Matrox:** über den MAC-Hersteller (00:20:FC), mDNS-Namen `mtxcip-…` und – bei ConvertIP – NMOS/IPMX.
     Matrox hat keine öffentliche Steuerschnittstelle, die AV Pilot abfragen könnte.
2. Im Ergebnis stehen Hersteller, Modell, **Rolle** (Encoder, Decoder, Switcher, Recorder,
   Mediensteuerung), Name und Firmware.

Bei Scans mit bis zu 256 Adressen fragt AV Pilot alle Adressen ab, bei größeren nur die Hosts, die sich
im Scan gemeldet haben (offener Port, SNMP, ARP). Geroutete Netze erreicht die Crestron-Autodiscovery
per Unicast.

Beim Übernehmen werden Name, Modell und Herstellerdaten gespeichert. Steuerprozessoren (Crestron CP4,
MC4, VC-4 …, AMX NX/NetLinx) erhalten den Gerätetyp **Mediensteuerung**, Codecs und Switcher den Typ
**Video**. Im Reiter **Überwachung** ist **Hersteller-API abfragen** eingeschaltet: Bei jeder Abfrage
prüft AV Pilot die Hersteller-Schnittstelle (Crestron CIP, SVSI-API, AMX ICSP, Lightware LW3), übernimmt
die Firmware (Wechsel landen im Log) und liest bei Lightware die CPU-Temperatur. Antwortet die
Schnittstelle nicht mehr, meldet der Alarm **Hersteller-API** das – bei Steuerungen kritisch, bei
Codecs als Warnung.

![Steuerprozessor im Reiter Überwachung](../bilder/36-geraet-steuerung.png)

> **Hinweis:** Getestet ist die Erkennung bisher nur mit simulierten Geräten nach den
> Hersteller-Dokumentationen (`scripts/doku-screenshots/platform_sim.py`). Bei abweichenden Firmwares
> erkennt AV Pilot das Gerät trotzdem über Port, MAC-Hersteller oder Namen, die Rolle lässt sich dann
> über den Gerätetyp festlegen. Für Matrox-Geräte im Reiter Überwachung eine **TCP-Prüfung** (z. B.
> Port 443) oder SNMP einschalten. UDP-Antworten und Beacons erreichen den Container nur mit
> `--network host`.

## Weitere Standards (PTP, ONVIF, PJLink, VISCA, KNX, UPnP, LLDP, PSN, Ember+)

1. **Weitere Standards erkennen** (standardmäßig an): AV Pilot hört während des Scans **PTP**
   (UDP 319/320) und **PosiStageNet** (UDP 56565) mit, schickt je eine Suche für **ONVIF**-Kameras
   (WS-Discovery), **UPnP/SSDP**, **KNXnet/IP** und **PJLink** (nur in die gescannten Netze) und fragt
   jeden Host nach **PJLink** (TCP 4352), **VISCA over IP** (UDP 52381) und **Ember+** (TCP 9000).
   Alles sind reine Lese-Abfragen.
2. Ist **SNMP abfragen** eingeschaltet, liest AV Pilot außerdem die **LLDP**-Nachbarn aus den
   Switches: Geräte im gescannten Netz erscheinen dann mit Name, Beschreibung und Switch-Port.
3. In der Spalte **Infos** stehen die Details, z. B. „PTP · Grandmaster · Domain 0 · Clock Class 6“,
   „PJLink · EPSON EB-L1500U · Klasse 2“ oder „KNX · Individualadresse 1.1.5“. Hersteller, Modell und
   Name übernimmt AV Pilot beim Hinzufügen.

AES70, Google Cast, RTP-MIDI und MVR-xchange findet die Option „AV-Protokolle“ per DNS-SD, ST 2022 und
JPEG XS über SDP und NMOS. SRT hat keinen festen Port und wird nur über den Text „SRT“ erkannt.
Treffer, die nur **UPnP/SSDP** oder **LLDP** zeigen (oft PCs, Router, Drucker), sind nicht automatisch
angehakt.

> **Hinweis:** PTP nutzt die privilegierten Ports 319/320. Fehlen dem Dienst die Rechte, bleibt
> das Mithören still aus; die anderen Proben laufen trotzdem.

Welche Merkmale zu welchem Standard führen, steht in der Tabelle unter
[Geräte, SNMP und AV-Standards](../referenz/geraete-snmp.md).

---
[← 3 · Gerät anlegen](03-geraet-anlegen.md) · [Handbuch](../README.md) · Weiter: [5 · Monitoring einrichten →](05-monitoring-einrichten.md)
