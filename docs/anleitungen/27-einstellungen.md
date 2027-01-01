# 27 · Einstellungen: alle Parameter im Admin-Menü

Jeden Parameter der App – auch alle Umgebungsvariablen – in der Oberfläche setzen, sicher neu starten und bei
Netzwerk-Änderungen den Zugang behalten. Nur Admins. Die Anleitung steht auch in der App: **F1** → **Anleitungen** →
*Einstellungen: alle Parameter im Admin-Menü*.

Auf dem Align Controller sind Umgebungsvariablen nur über die App-Verwaltung änderbar. Das Admin-Menü
**Einstellungen** ersetzt diesen Weg: Hier gespeicherte Werte haben **Vorrang** vor den Umgebungsvariablen der App.

| Reihenfolge | Woher der Wert kommt |
|---|---|
| 1 | **Admin-Menü** (gespeichert in `/data/app-settings.json`, Modus 0600) |
| 2 | **Umgebung** (Umgebungsvariable der App, z. B. in der App-Verwaltung oder `docker run -e`) |
| 3 | **Standard** (eingebauter Standardwert) |

## Einstellungen öffnen und Parameter finden

![Einstellungen öffnen](../bilder/68-einstellungen.png)

1. Zahnrad **Einstellungen** in der oberen Leiste, rechts neben der Hilfe. Nur Mitglieder einer Admin-Gruppe
   sehen es; für alle anderen ist es ausgeblendet, und die Schnittstelle lehnt sie ab.
2. Links die Gruppen: Weboberfläche & TLS, Port-Weiterleitungen, Firmware-Server, SNMP, Logging, Aufbewahrung &
   Datenbank, Selbstüberwachung, SIEM, Active-Active, Sicherung, System. Eine Zahl zeigt, wie viele Werte hier gesetzt sind.
3. Suche nach Name oder Beschreibung; *Nur hier gesetzte Werte* zeigt Ihre eigenen Änderungen.
4. Jeder Parameter zeigt seinen Namen, die Herkunft des verwendeten Werts (**Standard**, **Umgebung** oder
   **Admin-Menü**) und darunter Standard- und Umgebungswert.

Geheimnisse wie `PEER_KEY` oder `HEARTBEAT_URL` zeigt AV Pilot nie an (auch nicht im Audit-Log). Das Feld bleibt
leer; leer lassen = unverändert.

## Werte ändern und neu starten

![Werte ändern](../bilder/69-einstellungen-aendern.png)

1. Wert ändern. Geänderte Zeilen sind blau markiert; **Rückgängig** verwirft die Eingabe, **Zurücksetzen** entfernt den
   hier gespeicherten Wert (dann gilt wieder die Umgebungsvariable bzw. der Standard).
2. Parameter des Netzwerkzugangs (`PORT`, `TLS_MODE`, `TLS_PORT`, `HTTPS_REDIRECT`, `TLS_CERT`, `TLS_KEY`,
   `WEB_LISTEN_ADDRS`, `WEB_ALLOW`, `TRUSTED_PROXIES`) tragen das Zeichen **Netzwerkzugang**.
3. **Speichern** prüft alle Werte: Bereiche, IP- und CIDR-Listen, Pfade, URLs, Mindestlänge von `PEER_KEY`,
   `TLS_CERT` und `TLS_KEY` nur zusammen und lesbar, verschiedene Ports im Modus `both`, und dass Ihre eigene Adresse
   in `WEB_ALLOW` liegt. Ungültiges wird nicht gespeichert. Jede Änderung steht im Audit-Log (`appconfig.change`).
4. Gespeicherte Werte gelten nach einem Neustart. Bis dahin kennzeichnet sie **nach Neustart**; der Knopf
   **Jetzt neu starten** startet AV Pilot neu. Offene Terminal-, Remote-Desktop- und Datei-Sitzungen werden dabei getrennt.

> Die Werte `PORT`, `TFTP_SERVER_PORT`, `SFTP_SERVER_PORT` und `SNMP_TRAP_PORT` sind Ports **im Container**. Auf dem
> Align Controller muss die Portzuordnung der App dazu passen – sonst ist die App unter dem neuen Port nicht erreichbar
> (die Bestätigung unten holt den alten Wert dann zurück).

## Netzwerk-Einstellungen bestätigen

![Netzwerk-Einstellungen bestätigen](../bilder/70-einstellungen-bestaetigen.png)

Nach einem Neustart mit geänderten Netzwerk-Einstellungen erscheint oben eine Leiste mit Countdown. Wurden Port oder TLS
geändert, wechselt der Browser zur neuen Adresse; dort anmelden.

1. Die Leiste nennt die geänderten Parameter und die verbleibende Zeit.
2. **Einstellungen behalten** bestätigt die Änderung.
3. **Alte Werte wiederherstellen** nimmt sie sofort zurück und startet neu.

Ohne Bestätigung innerhalb von **10 Minuten** stellt AV Pilot die alten Werte selbst wieder her und startet neu. Startet
der Webserver mit den neuen Werten gar nicht (z. B. Port belegt, Zertifikat unlesbar), geschieht das sofort; nach drei
Starts ohne Bestätigung ebenfalls.

**Notbremse:** Die Umgebungsvariable `SETTINGS_OVERRIDE=off` lässt alle Werte aus dem Admin-Menü unbeachtet; es gelten
nur Umgebungsvariablen und Standardwerte. Danach im Menü den falschen Wert zurücksetzen und `SETTINGS_OVERRIDE` wieder
entfernen.

## Weitere Einstellungen in der App

![Weitere Einstellungen](../bilder/71-einstellungen-weitere.png)

Der Reiter **Weitere Einstellungen in der App** sammelt die Einstellungen, die in der App selbst gespeichert sind und
sofort gelten: Benutzer, Gruppen, LDAP & SSO · E-Mail-Server · Logging · Schwellwerte, Alarme & Abfrage · SNMP-Traps ·
Überwachungsdatenbank · Eigene AV-Standards · Firmware & TFTP/SFTP · Zertifizierungsstelle · Sicherung & Wiederherstellung.

1. Ein Klick öffnet den passenden Dialog.

## Gut zu wissen

- `DATA_DIR`, `AVPILOT_TOKEN` und `SETTINGS_OVERRIDE` gibt es nur als Umgebungsvariable (das Menü zeigt sie zur Information).
- `LOG_RETENTION_DAYS`, `LOG_MAX_MB` und `LOG_LEVEL` sind Startwerte; sobald unter **Logging → Einstellungen**
  gespeichert wurde, gelten die Werte dort.
- Die Einstellungen sind in der Komplett-Sicherung enthalten und werden beim Wiederherstellen übernommen. Bei
  Active-Active gelten sie je Knoten (kein Abgleich), da z. B. `PEER_URL` auf beiden Seiten verschieden ist.
- Alle Parameter in einer Tabelle: [Konfiguration](../referenz/konfiguration.md).

---
[← Zurück zum Handbuch](../README.md)
