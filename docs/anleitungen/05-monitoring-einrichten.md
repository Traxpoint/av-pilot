# 5 · Überwachung (Monitoring) einrichten

AV Pilot fragt jedes überwachte Gerät in einem festen Intervall ab, per **SNMP** (Zustand, Uptime,
Schnittstellen) und/oder per **TCP-Prüfung** (ist ein Port offen?). Jedes Ergebnis landet in der
[Überwachungsdatenbank](07-datenbank-wartung.md); daraus entstehen Status im Gerätebaum,
Verfügbarkeit, Ausfälle und Antwortzeiten. Einrichten dürfen das nur Admins.

Voraussetzung: Das Gerät steht im Inventar ([Anleitung 3](03-geraet-anlegen.md) oder
[4](04-discovery-snmp.md)). Wählen Sie es im Gerätebaum aus.

## Schritt 1: SNMP einschalten

Öffnen Sie den Reiter **SNMP**. Am Gerät selbst muss SNMP aktiviert sein (meist in dessen
Weboberfläche); notieren Sie dort Version und Community bzw. v3-Benutzer.

![Reiter SNMP](../bilder/09-geraet-snmp.png)

1. **Gerät per SNMP überwachen** anhaken.
2. **SNMP-Version** wählen: v1, v2c oder v3. Der **Port** ist normalerweise 161.
3. **Community** eintragen (bei v3 stattdessen Benutzer, Authentifizierung mit Passwort,
   Privacy mit Passwort und optional Kontext). Die Werte werden verschlüsselt gespeichert und nie
   wieder angezeigt; ein leeres Feld behält den gespeicherten Wert, der Papierkorb löscht ihn.
4. **Abfrageintervall**: 1 min, 5 min, 15 min, 1 h oder aus.
5. **Speichern**.
6. **Jetzt abfragen** prüft sofort, ob die Abfrage klappt. Oben rechts wechselt der Zustand auf
   **erreichbar** (grün) oder **nicht erreichbar** (rot, mit Fehlermeldung im Reiter Überwachung).

## Schritt 2: TCP-Prüfung (optional) und Verlauf

Im Reiter **Überwachung** ergänzen Sie eine TCP-Prüfung und sehen die Messwerte. Geräte ohne SNMP
überwachen Sie allein mit der TCP-Prüfung (z. B. Port 80 der Weboberfläche).

![Reiter Überwachung mit Verlauf](../bilder/12-geraet-verlauf.png)

1. **TCP-Prüfung (Port)**: zusätzlich prüfen, ob dieser Port antwortet, z. B. `80`, `22` oder
   `1710` (Q-SYS).
2. **Abfrageintervall** (dasselbe wie im Reiter SNMP).
3. **Verlauf**: Zeitraum **24 h**, **7 d**, **30 d** oder **90 d** wählen. Die Kacheln zeigen
   Verfügbarkeit in Prozent, Anzahl der Abfragen, Ausfälle und die mittlere Antwortzeit. Jeder
   Balken ist ein Zeitabschnitt: **grün** = erreichbar, **orange** = teilweise (Ausfall in diesem
   Abschnitt), **rot** = nicht erreichbar, **grau** = keine Daten. Fahren Sie mit der Maus
   über einen Balken, um die Zahlen dieses Abschnitts zu sehen.
4. **Speichern**.

Darüber stehen die letzten Werte: Zustand, Zeit der letzten Prüfung, `sysUpTime`, Schnittstellen
(aktiv/inaktiv) sowie das Ergebnis von SNMP und TCP.

## Gut zu wissen

- 24 h zeigt **Rohwerte** (jede einzelne Abfrage). Ältere Zeiträume zeigen **Stundenwerte**, weil
  AV Pilot Rohwerte nach 7 Tagen zu Stundenwerten verdichtet (einstellbar mit
  `MONITORING_RAW_DAYS`, siehe [Konfiguration](../referenz/konfiguration.md)).
- Der letzte Zustand bleibt über einen Neustart der App erhalten.
- Benutzer ohne Admin-Recht sehen Zustand und Verlauf ebenfalls, können aber nichts ändern.
- Fällt ein überwachtes Gerät aus, öffnet AV Pilot einen Alarm **Gerät nicht erreichbar** (in der
  Alarmliste und auf der Statusanzeige). Per E-Mail kommt er, sobald Sie unter **Schwellwerte** die
  Alarm-Mails einschalten ([Anleitung 11](11-schwellwerte-und-alarme.md)). Meldungen, die das Gerät
  selbst schickt (**SNMP-Traps** wie `linkDown`, `coldStart`), richten Sie in
  [Anleitung 6](06-traps-und-email.md) ein.

---
[← 4 · Discovery](04-discovery-snmp.md) · [Handbuch](../README.md) · Weiter: [6 · Traps und E-Mail →](06-traps-und-email.md)
