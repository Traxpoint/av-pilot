# 7 · Überwachungsdatenbank warten

Alle periodisch erfassten Daten (jede Geräteabfrage und alle Traps) liegen in der eingebetteten
SQLite-Datenbank `data/monitoring.db`. AV Pilot pflegt sie selbst: Stündlich werden Rohwerte zu
Stundenwerten verdichtet und alte Daten nach den Aufbewahrungsfristen gelöscht. Die Ansicht
**Datenbank-Wartung** zeigt den Zustand und bietet Aktionen für Sonderfälle.

Die Ansicht gibt es nur für Admins. Sie erkennen sie am **gelben Datenbank-Symbol** über dem
Gerätebaum; Benutzer ohne Admin-Recht sehen das Symbol nicht.

## Zustand prüfen

Öffnen Sie **Geräte & Überwachung** und klicken Sie auf das gelbe **Datenbank-Symbol**.

![Datenbank-Wartung](../bilder/17-datenbank.png)

1. **Datenbank-Symbol** (gelb): öffnet die Ansicht.
2. **Belegung**: belegter und freier Platz in der Datei. Darunter Größe (Datei und WAL),
   freier Platz auf dem Datenträger, Aufbewahrungsfristen, Stand der Verdichtung sowie Zeitpunkt
   der letzten Wartung, Komprimierung und Integritätsprüfung.
3. **Tabellen**: Zeilen, Speicher, Anzahl Geräte sowie ältester und neuester Eintrag für Rohwerte,
   Stundenwerte und SNMP-Traps.
4. **Aktionen** (siehe unten).

## Aktionen

| Schaltfläche | Wirkung | Wann sinnvoll |
|---|---|---|
| **Wartung jetzt** | verdichtet Rohwerte und löscht abgelaufene Daten sofort (sonst stündlich) | nach dem Ändern einer Aufbewahrungsfrist |
| **Integrität prüfen** | `PRAGMA integrity_check`, meldet Fehler in der Datei | nach Stromausfall oder hartem Neustart |
| **Komprimieren** | `VACUUM`, gibt freien Platz an den Datenträger zurück | wenn „frei“ groß ist, z. B. nach „Verlauf löschen“ |
| **Verlauf löschen** | löscht alle Messwerte (Roh- und Stundenwerte); Traps bleiben | z. B. vor einer Übergabe an einen Kunden |
| **Aktualisieren** | lädt die Anzeige neu | – |

Alle Aktionen landen im Audit-Log. **Verlauf löschen** fragt vorher nach und lässt sich nicht
rückgängig machen.

## Aufbewahrung und Sicherung

Die Fristen stellen Sie über Umgebungsvariablen ein
(siehe [Konfiguration](../referenz/konfiguration.md)):

| Variable | Standard | Bedeutung |
|---|---|---|
| `MONITORING_RAW_DAYS` | 7 | Rohwerte (jede Abfrage) so lange behalten, danach nur Stundenwerte |
| `MONITORING_RETENTION_DAYS` | 365 | Stundenwerte so lange behalten (0 = unbegrenzt) |
| `TRAP_RETENTION_DAYS` | 90 | Traps so lange behalten (0 = unbegrenzt) |

**Backup:** Die Komplett-Sicherung (Archiv-Symbol → *Sicherung & Archiv*) enthält die Überwachungsdatenbank als stimmige Momentaufnahme im laufenden Betrieb, siehe [Anleitung 22](22-sicherung-und-update.md).

---
[← 6 · Traps und E-Mail](06-traps-und-email.md) · [Handbuch](../README.md) · Weiter: [8 · Benutzer und Rechte →](08-benutzer-und-rollen.md)
