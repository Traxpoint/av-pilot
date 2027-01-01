# 20 · Gerätedaten im Hauptfenster anzeigen

Die **Geräteansicht** zeigt die Daten eines Geräts als Tab im Hauptfenster, direkt neben Ihren
Terminal- und Desktop-Verbindungen: den aktuellen Zustand, die Werte der letzten Prüfung und eine
**Auswertung der Verfügbarkeit** über 24 Stunden, 7, 30 und 90 Tage mit allen Ausfällen. Sie steht
allen Benutzern zur Verfügung; Nicht-Admins sehen sie nur lesend. Das Fenster *Geräte & Überwachung*
mit seinem Reiter *Discovery* bleibt davon unverändert.

Diese Anleitung steht auch in der App: **F1** → **Anleitungen** → *Gerätedaten im Hauptfenster*.

## Ansicht öffnen

![Geräteansicht im Hauptfenster](../bilder/47-geraeteansicht.png)

1. **Reiter Geräte** in der Seitenleiste – zeigt den Gerätebaum.
2. **Aktivitäts-Knopf** beim Gerät (erscheint beim Überfahren) – öffnet die Geräteansicht. Alternativ
   die Zeile mit den Pfeiltasten wählen und **Strg+I** drücken. Ein **Klick auf die Zeile** verbindet
   weiterhin mit dem Gerät (gespeicherte Verbindung, Weboberfläche oder neue Verbindung); nur bei
   Geräten ohne jede Verbindungsmöglichkeit öffnet der Klick die Geräteansicht.
3. **Tab im Hauptfenster** – je Gerät einmal; ein zweiter Aufruf springt zum vorhandenen Tab und lädt
   ihn neu. × schließt ihn. Das Gerät ist in der Seitenleiste markiert, solange sein Tab aktiv ist.
4. **Knöpfe** – Verbindungen zum Gerät (SSH, RDP, VNC …) bzw. Weboberfläche öffnen, **Jetzt abfragen**
   (nur Admins) und ⛶ das Gerät in *Geräte & Überwachung* öffnen, um es zu bearbeiten.
5. **Zustand jetzt** – erreichbar oder nicht erreichbar und seit wann. Gab es im betrachteten Zeitraum
   noch keinen Ausfall, steht dort „seit mindestens …“ (seit Beginn der Aufzeichnung).

Die Ansicht aktualisiert sich alle 30 Sekunden, solange ihr Tab sichtbar ist.

## Verfügbarkeit auswerten

![Auswertung der Verfügbarkeit](../bilder/48-geraeteansicht-auswertung.png)

1. **Kennzahlen je Zeitraum** (24 h, 7, 30, 90 Tage): Verfügbarkeit = Anteil erfolgreicher Prüfungen,
   Zahl der Ausfälle und Ausfallzeit. Der farbige Rand zeigt die Bewertung: grün ab 99,9 %, orange ab
   99 %, rot darunter. Der Tooltip einer Kachel nennt Prüfungen, längsten Ausfall, MTTR und MTBF. Reicht
   die Aufzeichnung nicht so weit zurück, steht „Daten seit …“ unter der Kachel.
2. **Längster Ausfall, MTTR, MTBF** der letzten 30 Tage. *MTTR* (Mean Time To Repair) ist die mittlere
   Dauer eines beendeten Ausfalls, *MTBF* (Mean Time Between Failures) die erfasste Betriebszeit geteilt
   durch die Zahl der Ausfälle.
3. **Letzte 24 Stunden** in 15-Minuten-Blöcken: grün erreichbar, orange teilweise, rot nicht
   erreichbar, gestrichelt keine Daten. Der Tooltip zeigt Zeitraum und Zahl der Prüfungen.
4. **Letzte 30 Tage** je Kalendertag (Ortszeit des Browsers). Die Balkenhöhe zeigt die Verfügbarkeit
   des Tages zwischen 90 und 100 %, so fallen auch kurze Ausfälle auf.
5. **Ausfälle** der letzten 90 Tage mit Beginn, Ende, Dauer und Ursache, die neuesten zuerst (10
   sichtbar, weitere per Klick). Ein laufender Ausfall ist rot und „dauert an“.

Darunter folgen **Aktuelle Werte** (letzte Prüfung, welche Prüfungen erfolgreich waren, Intervall,
Fehlertext, Laufzeit des Geräts, Schnittstellen, Hersteller, Plattform, Standort, sysName/sysDescr,
Art der Überwachung) und **Messwerte & Schwellen** mit den Alarmen des Geräts, wie im Reiter
*Überwachung* (siehe [Anleitung 11](11-schwellwerte-und-alarme.md)).

## Woher die Zahlen stammen

- Jede Prüfung eines Geräts landet in der Überwachungsdatenbank: SNMP, TCP-Port oder Hersteller-API bei
  überwachten Geräten, sonst die Erreichbarkeitsprüfung jede Minute (seit v1.47). Ein Ausfall beginnt mit
  der ersten Prüfung „nicht erreichbar“ und endet mit der nächsten Prüfung „erreichbar“; seine Dauer ist
  also auf ein Abfrageintervall genau.
- Rohwerte werden `MONITORING_RAW_DAYS` Tage (Standard 7) aufbewahrt, danach nur Stundenwerte. Ältere
  Ausfälle sind deshalb **stundengenau**: Beginn und Ende auf volle Stunden, die Dauer (≈) aus dem Anteil
  fehlgeschlagener Prüfungen geschätzt, Ursache „aus Stundenwerten“.
- Geräte, deren Abfrage abgeschaltet ist, haben keine Daten; die Ansicht sagt das.

Technisch liefert `GET /api/devices/{id}/availability` die Auswertung und `GET /api/devices/{id}` das
Gerät (beide für alle Angemeldeten, ohne Geheimnis-Kennzeichen für Nicht-Admins).
