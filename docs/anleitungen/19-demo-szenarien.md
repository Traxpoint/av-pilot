# 19 · Demo-Szenarien laden

Für Vorführungen, Schulungen und Messen bringt AV Pilot fertige **Demo-Szenarien** mit: komplette
Beispiel-Installationen mit Geräten im Gerätebaum, Verbindungen in der Seitenleiste, mehreren Tagen
Verlauf, Messwerten, Alarmen und Traps. Ein Klick lädt ein Szenario, ein zweiter entfernt es wieder.
Nur Admins können Szenarien laden und entfernen.

Diese Anleitung steht auch in der App: **F1** → Reiter **Hilfe** → *Geräte, SNMP & AV-Standards*.

## Szenario laden

Öffnen Sie **Geräte & Überwachung** und klicken Sie über dem Gerätebaum auf das Symbol
**Demo-Szenarien** (Präsentationstafel).

![Demo-Szenarien](../bilder/43-demo-szenarien.png)

1. **Demo-Szenarien** – öffnet die Übersicht aller Szenarien mit Beschreibung, enthaltenen
   AV-Standards und Umfang.
2. **Verlauf erzeugen** – wie viele Tage Vergangenheit beim Laden entstehen (1, 7, 14 oder 31 Tage).
   Daraus ergeben sich die Kurven im Reiter *Überwachung*, die beendeten Alarme im Alarm-Verlauf und
   die Traps.
3. **Laden** bzw. **Neu laden** – legt Geräte, Verbindungsgruppen, Verbindungen und ggf. eigene
   Standards an und erzeugt den Verlauf. Das dauert etwa eine Sekunde. **Entfernen** löscht das
   Szenario wieder.
4. **Alle Demo-Daten entfernen** – räumt alle geladenen Szenarien auf einmal ab.

Jedes Szenario liegt im Gerätebaum unter einer eigenen Wurzel (z. B. *Demo Leitstelle Nordhafen*) und
bekommt ein eigenes Abfrageintervall für diese Gruppe. Mehrere Szenarien lassen sich gleichzeitig laden.

## Was Demo-Geräte tun

![Demo-Gerät mit Messwerten](../bilder/44-demo-geraet.png)

1. Demo-Geräte tragen das Kennzeichen **Demo**. Sie werden **nie über das Netz angesprochen** – weder
   per SNMP noch per TCP-Prüfung oder Hersteller-API. Stattdessen erzeugt AV Pilot bei jeder Abfrage
   simulierte Werte:

- **Tagesverlauf** je Szenario: Die Leitstelle läuft rund um die Uhr, der TV-Sender hat Spitzen zum
  Mittagsmagazin und zu den Abendnachrichten, der Konferenzbereich arbeitet werktags 8–18 Uhr, die
  Arena hat Veranstaltungen mittwochs, freitags und samstags abends.
- **Geplante Störungen**: zu warme Decoder, PTP-Abweichungen, ausgefallene Hersteller-APIs, kurz
  nicht erreichbare Geräte, Link-Verluste, volle Datenträger, ausgeschöpfte PoE-Budgets. Einige sind
  dauerhaft (offene Alarme direkt nach dem Laden), andere wiederholen sich täglich oder wöchentlich.
- Die Werte laufen durch die **normale Alarm-Auswertung** mit Ihren Schwellwerten und Vorlagen.
  Ändern Sie eine Schwelle, ändert sich auch das Verhalten der Demo.
- **Keine Benachrichtigungen**: Für Demo-Geräte verschickt AV Pilot keine E-Mails, Webhooks oder
  Syslog-Meldungen – auch nicht, wenn ein E-Mail-Server eingerichtet ist.
- Demo-Traps (coldStart nach einem Ausfall, linkDown/linkUp, authenticationFailure) erscheinen in der
  Trap-Ansicht, ohne dass ein Paket über das Netz geht.

![Alarm-Verlauf mit Demo-Daten](../bilder/45-demo-alarme.png)

Verbindungen der Szenarien (SSH, Telnet, RDP, VNC) zeigen, wie eine Seitenleiste in der Praxis
aussieht. Die Ziele existieren nicht; ein Verbindungsversuch läuft ins Leere.

## Szenarien

| Szenario | Geräte | Inhalt | Betrieb |
|---|---|---|---|
| Leitstelle / Kontrollraum | 40 | Videowand mit 12 IPMX-Decodern, Arbeitsplatz-Encoder, NDI-Lagekameras, Q-SYS mit Dante-Sprechstellen, Crestron, PTP-Grandmaster, redundantes NETGEAR-Netz | 24/7 |
| TV-Sender / Broadcast | 34 | Spine/Leaf für ST 2110, PTP-Grandmaster, NMOS-Registry, Studiokameras, SDI/IP-Gateways, Multiviewer, RAVENNA/AES67-Ton, Intercom, Playout, NDI-Newsroom | Spitzen abends |
| Konferenzbereich | 41 | Q-SYS mit Dante-Deckenmikrofonen und Verstärkern, Crestron-Raumsteuerungen, AirPlay, Lightware-Matrix, NDI-Kameras, Displays | werktags 8–18 Uhr |
| Event-Arena | 55 | Lichtpulte, DMX-Nodes (sACN, Art-Net, RDM), KiNET-LED-Controller, MA-Net, Dante-Stageboxen und -Verstärker, SDVoE zu LED-Wänden, NDI-Kameras | Mi, Fr, Sa abends |
| Hochschul-Campus | 50 | Audimax mit Q-SYS, acht Hörsäle mit Crestron, AirPlay, NDI-Kameras, Matrox-Recorder, Digital Signage als eigener Standard | werktags 8–20 Uhr |
| Museum / Ausstellung | 35 | Medienstationen als eigener Standard, Projektoren, OSC-Show-Steuerung, sACN-Licht, Dante-Lautsprecher, Lightware im Kinosaal | Di–So 10–18 Uhr |
| Kirche / Gemeindezentrum | 20 | Dante-Mischpult, Stageboxen, Funkempfänger, NDI-Kameras und Streaming-Encoder, Projektion, sACN-Licht, Induktionsschleife | So vormittags, Mi abends |
| Hotel & Kongresszentrum | 38 | AMX-Steuerungen, SVSI-Encoder/-Decoder, Q-SYS mit Dante-Zonen für Hintergrundmusik, Signage, AirPlay | Tagungen werktags, Bankette abends |
| Kreuzfahrtschiff | 37 | Showtheater mit Licht und Dante, SDVoE-LED-Wand im Atrium, Bordfernsehen mit NDI, Q-SYS für Lounges, Crestron im Konferenzdeck | Shows am Abend |

Alle Namen, Firmen und Adressen sind erfunden. Herstellernamen erscheinen nur dort, wo der Standard
selbst an einen Hersteller gebunden ist (NETGEAR-Switches, Q-SYS, Crestron, AMX, Matrox, Lightware);
alle anderen Geräte haben fiktive Hersteller. Die Szenarien nutzen die Netze 10.201.0.0/16 bis
10.209.0.0/16. Logos werden nicht verwendet.

## Gut zu wissen

- **Entfernen** löscht alles, was das Szenario angelegt hat: Geräte, Verlauf, Messwerte, Alarme,
  Traps, Verbindungen, Verbindungsgruppen, eigene Standards und das Gruppen-Abfrageintervall. Eigene
  Geräte und Einstellungen bleiben unberührt.
- **Neu laden** ersetzt die Daten des Szenarios; eigene Änderungen an Demo-Geräten gehen dabei verloren.
- Demo-Geräte zählen beim Partner-Abgleich (Active-Active) wie normale Geräte und werden auf beiden
  Knoten simuliert.
- Die Szenarien liegen als JSON-Dateien in [`demo/scenarios`](../../demo/scenarios) und werden beim
  Bauen fest eingebunden. Wie man ein eigenes Szenario ergänzt, steht in [`demo/README.md`](../../demo/README.md).
- Für den produktiven Betrieb nach einer Vorführung: **Alle Demo-Daten entfernen** klicken.
