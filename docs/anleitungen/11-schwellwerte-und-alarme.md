# 11 · Schwellwerte und Alarme: Messwerte überwachen und melden

AV Pilot fragt bei Geräten mit SNMP neben Erreichbarkeit und Schnittstellen auch Messwerte ab:
CPU-Last, Arbeitsspeicher, Datenträger/Flash, Temperaturen, Lüfter, Netzteile, Bandbreite je
Schnittstelle, Fehler und verworfene Pakete, Multicast, PoE-Budget, IGMP-Querier und PTP-Uhren.
Für jeden Messwert lassen sich Schwellen für **Warnung** und **Kritisch** festlegen. Wird eine
Schwelle überschritten, entsteht ein **Alarm** in der App und auf Wunsch eine E-Mail.

Einstellen dürfen das nur **Admins**. Alle Angemeldeten sehen Messwerte und Alarme.

Voraussetzung: Das Gerät ist mit SNMP eingetragen ([Anleitung 3](03-geraet-anlegen.md),
[Anleitung 5](05-monitoring-einrichten.md)). Für E-Mails muss unter **Sicherheit → E-Mail-Server
(SMTP)** ein Mailserver eingerichtet sein ([Anleitung 6](06-traps-und-email.md)).

## Messwerte eines Geräts

Öffnen Sie **Geräte & Überwachung**, wählen Sie das Gerät und den Reiter **Überwachung**.

![Messwerte im Reiter Überwachung](../bilder/28-messwerte.png)

1. **Abfrageintervall:** „Standard“ übernimmt das Intervall der Gruppe bzw. das globale
   Standard-Intervall. Alternativ ein festes Intervall von 15 Sekunden bis 24 Stunden.
2. **Gerätetyp:** bestimmt, welche Vorlage gilt (AV-Switch, Audio, Video, DSP, Mediensteuerung,
   Licht, Server, Sonstiges). „Automatisch“ erkennt den Typ aus sysObjectID, sysDescr und AV-Standard.
3. **Wartungsmodus:** schaltet die Alarme des Geräts für 1 Stunde bis 7 Tage stumm, z. B. bei Aufbau
   oder Firmware-Update. Messwerte werden weiter aufgezeichnet.
4. **Messwerte & Schwellen:** aktueller Wert je Messgröße und Instanz (Schnittstelle, Sensor,
   Laufwerk), die geltenden Schwellen, ein 24-Stunden-Verlauf und der Zustand.

Welche Werte erscheinen, hängt davon ab, welche MIBs das Gerät unterstützt (siehe
[Referenz](../referenz/geraete-snmp.md#schwellwerte-und-alarme)). Raten (Bandbreite, Fehler)
erscheinen ab der zweiten Abfrage.

## Alarme ansehen und quittieren

![Alarmliste](../bilder/29-alarme.png)

1. **Alarme** über dem Gerätebaum. Das rote Zeichen zählt unquittierte Alarme; es erscheint auch am
   Symbol **Geräte & Überwachung** in der oberen Leiste, in der Seitenleiste und am minimierten
   Fenster. Sind alle Alarme quittiert, verschwindet es, bis ein neuer Alarm auftritt oder ein
   quittierter von Warnung auf kritisch steigt. Ein Klick auf das rote Zeichen öffnet direkt diese
   Alarmliste. Bei einem neuen kritischen Alarm erscheint
   zusätzlich ein Hinweis.
2. Eine Zeile je Alarm: Zustand, Gerät, Messgröße mit Instanz, Wert mit Schwelle, Beginn.
   **Verlauf** zeigt auch beendete Alarme mit Dauer.
3. **Quittieren** markiert einen Alarm als gesehen. Er bleibt offen, bis der Wert wieder im Bereich
   ist. Beim Quittieren prüft AV Pilot das Gerät sofort erneut (höchstens etwa 30 Sekunden)
   und zeigt danach den aktuellen Zustand: Ist der Wert wieder in Ordnung, endet der Alarm; verlangt die
   Regel mehrere gute Abfragen hintereinander, endet er erst danach. Optional tragen Sie vorher einen
   **Vermerk** ein (höchstens 200 Zeichen, z. B. „Techniker ist unterwegs“); er steht am Alarm und in
   der Statusanzeige. Über der Liste filtern Sie nach Text und Schweregrad; **Alle sichtbaren
   quittieren** quittiert alle gerade angezeigten Alarme.
4. **Schwellwerte** (nur Admins) öffnet die Einstellungen.

### Farben für offene und quittierte Alarme

Der Punkt vor einem Gerät zeigt weiter nur die Erreichbarkeit: grün erreichbar, rot nicht erreichbar,
grau nicht geprüft. Daneben steht ein Alarm-Zeichen, im Gerätebaum, in der Seitenleiste, in der
Geräteansicht und in der Inventarliste (Spalte **Alarm**, Summen **Alarm offen** und **Quittiert**):

- rote Glocke: mindestens ein kritischer Alarm ist offen und nicht quittiert,
- gelbes Warndreieck: mindestens eine Warnung ist offen und nicht quittiert,
- blauer Doppelhaken: alle offenen Alarme des Geräts sind quittiert.

Kommt ein neuer, nicht quittierter Alarm dazu oder steigt ein quittierter von Warnung auf kritisch,
wird das Zeichen wieder rot bzw. gelb. In der Statusanzeige bekommen solche Geräte und LANs einen
blauen Rahmen mit „Quittiert“; der Zustand (z. B. „Nicht erreichbar“ in Rot) steht weiter darüber.

## Intervalle und Benachrichtigung

![Schwellwerte: Allgemein und Benachrichtigung](../bilder/30-schwellwerte.png)

1. Symbol **Schwellwerte** (Schieberegler) über dem Gerätebaum.
2. **Standard-Abfrageintervall** für alle Geräte, die „Standard“ verwenden (Voreinstellung 5 Minuten).
3. **Intervalle je Gruppe:** eigenes Intervall für eine Gruppe und ihre Untergruppen, z. B. 1 Minute
   für die Bühne. Es gilt die spezifischste Gruppe.
4. Reiter **Benachrichtigung:** Empfänger (leer = Empfänger der Trap-Mails), Mindest-Schweregrad,
   Entwarnungs-Mail, Drosselung (höchstens eine Mail je Alarm in n Minuten) und Höchstzahl pro Stunde.
   Mehrere Alarme eines Geräts aus einer Abfrage kommen in **einer** Mail.

## Vorlagen und Regeln

![Vorlagen und Regeln](../bilder/31-vorlagen-regeln.png)

1. **Vorlagen je Gerätetyp** enthalten bewährte Schwellen für typische AV-Geräte. Beim ersten Start
   sind alle Vorlagen angelegt. **Übernehmen** stellt fehlende Regeln einer Vorlage wieder her,
   **Zurücksetzen** setzt sie auf die Standardwerte zurück.
2. Reiter **Regeln:** aktivieren/deaktivieren, bearbeiten, kopieren, löschen; **+ Regel** legt eine neue an.

Je Messgröße gelten nur die Regeln mit dem spezifischsten Geltungsbereich:
**Gerät** vor **Gruppe** vor **AV-Standard** vor **Gerätetyp** vor **Alle Geräte**. Eine deaktivierte
Regel für ein Gerät schaltet die Messgröße für dieses Gerät ab.

| Vorlage | Beispiele für Schwellen (Warnung / Kritisch) |
|---|---|
| Basis (alle Geräte) | nicht erreichbar (kritisch), Antwortzeit 250/1000 ms, CPU 85/95 %, RAM 90/97 %, Datenträger 85/95 %, Temperatur 60/70 °C, Lüfter- oder Netzteilfehler, Neustart, Link verloren, PoE 80/95 %, PTP-Abweichung 10/100 µs |
| AV-Switch | Temperatur 55/65 °C, Auslastung je Port 80/95 %, verworfene Pakete 50/500 pro Minute, kein IGMP-Querier, PoE 80/92 % |
| Audio (Dante, AES67, RAVENNA, AVB) | PTP-Abweichung 1/10 µs, PTP-Fehler, Fehler 1/10 und verworfene Pakete 1/20 pro Minute, Antwortzeit 20/100 ms |
| Video (NDI, ST 2110, IPMX, SDVoE) | Temperatur 65/75 °C, Auslastung 90/98 %, Fehler 5/50 pro Minute, PTP-Abweichung 1/10 µs |
| DSP/Steuerung (Q-SYS u. a.) | CPU 75/90 %, Temperatur 55/65 °C, Lüfterfehler sofort |
| Server | CPU 90/98 % (5 Abfragen), RAM 90/97 %, Datenträger 85/95 %, Temperatur 70/80 °C |

## Regel bearbeiten

![Regel bearbeiten](../bilder/32-regel-bearbeiten.png)

1. **Messgröße** – oder **Eigene OID** für herstellerspezifische Werte: Zahlenvergleich oder
   Textvergleich (gleich / ungleich / enthält), auf Wunsch als Rate pro Minute.
2. **Geltungsbereich** und **Auswahl** (Gerätetyp, AV-Standard, Gruppe oder Gerät).
3. **Vergleich** sowie Schwellen **Warnung ab** und **Kritisch ab**. Eine Schwelle darf leer
   bleiben.
4. **Hysterese:** Ein Alarm endet erst, wenn der Wert um diesen Betrag zurückgegangen ist. So
   flattert ein Wert an der Schwelle nicht zwischen Alarm und Entwarnung.
5. **Abfragen:** So viele Abfragen in Folge müssen eine Änderung bestätigen. **Instanz** schränkt
   die Regel auf Schnittstellen, Sensoren oder Laufwerke ein, deren Name den Text enthält.
6. **Übernehmen** schließt den Editor.
7. **Speichern** sichert alle Änderungen; **Verwerfen** lädt den letzten Stand.

## Tipps

- Ist ein Gerät nicht erreichbar, meldet AV Pilot nur „nicht erreichbar“; andere Alarme bleiben
  unverändert stehen und folgen keine Fehlalarme.
- Ein Neustart wird an einem kleiner gewordenen sysUpTime erkannt.
- Alle Alarme (Beginn, Wechsel, Ende, Mail-Fehler) stehen auch im Logging
  ([Anleitung 10](10-logging.md)), Kategorie Überwachung.
- Alarme werden 365 Tage aufbewahrt (`ALERT_RETENTION_DAYS`).
