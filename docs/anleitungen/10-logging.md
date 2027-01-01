# 10 · Logging: Aktivitäten ansehen, filtern und archivieren

AV Pilot protokolliert alle Aktivitäten der App in einem eigenen Log: Anmeldungen, Sitzungen
(Start, Ende, Dauer, Verbindungsfehler), Änderungen an Verbindungen, Geräten, Benutzern und
Einstellungen, Statuswechsel von Geräten, SNMP-Traps, Firmware-Übertragungen, Netzwerksuchen,
Wartung sowie Warnungen und Fehler des Systems. Passwörter, Communities und Schlüssel werden nie
protokolliert.

Das Logging gibt es nur für **Admins**, weil die Einträge Benutzernamen und IP-Adressen enthalten.
Benutzer ohne Admin-Recht sehen das Symbol nicht; der Server lehnt ihre Anfragen ebenfalls ab.

## Log-Ansicht öffnen und filtern

Klicken Sie in der oberen Leiste auf das Symbol **Logging** (Schriftrolle).

![Log-Ansicht](../bilder/25-logging.png)

Im Reiter **Log-Ansicht** stehen die neuesten Einträge oben. Warnungen sind orange, Fehler rot
hinterlegt.

- **Filter:** Zeitraum (15 Minuten bis alles, oder eigener Zeitraum), Mindest-Level, Kategorie,
  Ereignistyp, Benutzer und freier Suchtext.
- **Nur gleichartige Einträge:** Ein Klick auf Level, Kategorie oder Benutzer einer Zeile
  filtert genau danach. Das Filtersymbol am Zeilenende zeigt alle Einträge desselben Ereignistyps;
  den Code des Ereignisses (z. B. `login.fail`) zeigt der Tooltip der Meldung.
- **Chips:** Aktive Filter erscheinen als Chips; das ✕ entfernt einen Filter. Darunter zeigen
  Schaltflächen, wie sich die geladenen Einträge auf die Kategorien verteilen – ein Klick filtert.
- **Live** (Wiedergabe-Symbol) aktualisiert alle 5 Sekunden, **Aktualisieren** lädt neu, **✕**
  setzt alle Filter zurück.
- **CSV / JSONL** lädt die gefilterten Einträge herunter (bis 100.000).
- **Ältere Einträge laden** sucht weiter in die Vergangenheit.

| Kategorie | Beispiele für Ereignisse |
|---|---|
| Anmeldung & Zugriff | `login.ok`, `login.fail`, `logout`, `password.change`, `sftp.login.*` |
| Sitzungen | `session.ssh`, `session.telnet`, `session.desktop`, `session.end`, `session.fail` |
| Verbindungen | `conn.create/update/delete`, `key.*`, `snippet.*` |
| Geräte | `device.create/update/delete`, `device.state` (erreichbar/nicht erreichbar) |
| SNMP & Traps | `trap.recv`, `trap.unverified`, `trap.mail`, `snmp.settings` |
| Firmware | `firmware.upload/download/delete`, TFTP-/SFTP-Downloads |
| Netzwerksuche | `discovery.scan` |
| Benutzer & Gruppen | `user.*`, `ldap.*`, `oidc.*` |
| Archiv & Export | `archive.*`, `export.*` |
| Logging | `log.settings`, `log.archive`, `log.maintain`, `log.export` |
| System | `app.start`, Warnungen und Fehler der Module (`sys.*`) |

Alle Einträge des [Audit-Logs](../referenz/benutzer-sicherheit.md) erscheinen auch hier. Das
Audit-Log selbst (Sicherheit → Audit, `audit.jsonl`, SIEM-Export) bleibt unverändert bestehen.

## Speicher und Archiv

Im Reiter **Speicher & Archiv** sehen Sie, wie viel Platz die Logs belegen, und kopieren alte
Log-Dateien auf einen externen Speicher.

![Speicher & Archiv](../bilder/26-logging-archiv.png)

1. **Belegung** gegenüber den Grenzen. Logs bleiben **höchstens 30 Tage oder insgesamt 1 GB** – was
   zuerst erreicht ist. Danach löscht AV Pilot die ältesten Dateien (stündlich und sobald die Größe
   wächst).
2. **Log-Dateien:** eine Datei pro Tag (UTC), große Tage in mehreren Teilen zu je 16 MB. Die Datei
   „aktiv“ wird gerade beschrieben.
3. Dateien auswählen (Zeile anklicken), **Archivziel** wählen und **Auswahl archivieren**. Die Dateien werden
   gzip-komprimiert (typisch auf 5–10 %) nach `<Ziel>/av-pilot-logs/` geschrieben; mit
   **danach lokal löschen** wird Platz frei. **Grenzen jetzt anwenden** löscht sofort, was außerhalb
   der Grenzen liegt.
4. **Archivziele** mit Zustand (bereit, nicht eingebunden, nur lesbar, gleicher Datenträger wie
   `/data`) und freiem Platz. **Archive anzeigen** listet die Archive; sie lassen sich im Log-Ansicht
   öffnen, als `.gz` herunterladen oder löschen.

Archive auf externen Speichern löscht AV Pilot **nicht** automatisch.

## Einstellungen

![Einstellungen](../bilder/27-logging-einstellungen.png)

| Einstellung | Bedeutung |
|---|---|
| **Aufbewahrung (Tage)** | 1–30 Tage (Standard 30) |
| **Maximale Größe (MB)** | 10–1024 MB (Standard 1024) |
| **Speichern ab Level** | Info (Standard); Debug erfasst zusätzlich Routine-Aufgaben, Warnung/Fehler nur Probleme |
| **Archivziel** | eines der freigegebenen Verzeichnisse |
| **Vor dem Löschen automatisch archivieren** | Dateien, die die Grenzen verlassen, werden vorher komprimiert auf das Archivziel kopiert. Fehlt das Ziel (z. B. USB-Stick abgezogen), gelten die Grenzen trotzdem; der Fehler steht im Log |

## Externen Speicher einbinden (USB-Laufwerk, zusätzliche SSD)

AV Pilot läuft im Container und sieht nur Verzeichnisse, die der Host einbindet. Archivziele sind
ausschließlich die in **`LOG_ARCHIVE_DIRS`** genannten Pfade (kommagetrennt, Standard `/archive`);
beliebige Pfade lassen sich in der Oberfläche nicht eintragen.

1. Laufwerk auf dem Host einhängen, z. B. USB-Stick unter `/media/usb` oder die zusätzliche SSD des
   Align Controllers unter `/mnt/ssd`.
2. Schreibrechte für den Container-Benutzer (UID/GID **10001**) geben: bei ext4
   `chown 10001:10001 /media/usb`, bei FAT/exFAT/NTFS die Mount-Optionen `uid=10001,gid=10001`.
3. Das Verzeichnis in den Container einbinden, z. B.

```bash
docker run -d --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /media/usb:/archive \
  -v /mnt/ssd/av-pilot:/archive-ssd \
  -e LOG_ARCHIVE_DIRS=/archive,/archive-ssd \
  av-pilot:<version>
```

   Auf dem Align Controller trägt man das zusätzliche Volume in der App-Verwaltung ein
   (`app.json` beschreibt es als optionales Volume `/archive`).
4. Für USB-Sticks, die erst nach dem Start eingesteckt werden, das übergeordnete Verzeichnis mit
   Mount-Propagation einbinden: `-v /media:/archive:rslave` – dann erscheint ein später gemounteter
   Stick unter `/archive/<name>`; als Ziel `LOG_ARCHIVE_DIRS=/archive` lassen oder den Unterordner
   eintragen.

Zeigt die App **gleicher Datenträger wie /data**, liegt das Verzeichnis nicht auf einem eigenen
Laufwerk (Volume vergessen?) – die Archive würden dann denselben Speicher belegen.

## Datenschutz

- Wird ein Benutzer gelöscht, werden seine Einträge pseudonymisiert (in den Log-Dateien und in
  erreichbaren Archiven), wie im Audit-Log.
- Der Datenexport eines Benutzers (Sicherheit → Mein Konto) enthält seine Log-Einträge.
- Die Aufbewahrung ist auf 30 Tage begrenzt; für Archive auf externen Speichern sind Sie selbst
  verantwortlich.

Umgebungsvariablen: siehe [Konfiguration](../referenz/konfiguration.md#logging).
