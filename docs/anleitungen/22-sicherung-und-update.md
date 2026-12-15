# 22 · Komplett-Sicherung, App-Update und Umzug

Alle Daten von AV Pilot liegen im Volume `/data`: Benutzer, Verbindungen, Tresore, SSH-Schlüssel,
Zertifizierungsstelle, Geräte-Inventar, Monitoring-Verlauf, Firmware, Logs. Diese Anleitung zeigt,
wie Sie alles in **einer verschlüsselten Datei** sichern, die App **ohne Datenverlust aktualisieren**
und AV Pilot auf einen **neuen Controller umziehen**. Sie steht auch in der App: **F1** →
**Anleitungen** → *Komplett-Sicherung und App-Updates*.

Sichern, Wiederherstellen und Hochladen dürfen nur Admins.

## Was AV Pilot selbst absichert

- **Automatische Sicherung vor jedem Update.** Startet eine neue Version zum ersten Mal mit den Daten
  einer älteren, sichert AV Pilot den alten Stand, **bevor** irgendetwas umgewandelt wird. Die Datei
  heißt `avpilot-<version>-<zeit>-auto.avpbak` und liegt in `/data/backups`. Die letzten **3**
  automatischen Sicherungen bleiben (`BACKUP_KEEP`). Reicht der Platz nicht, sichert AV Pilot ohne den
  Monitoring-Verlauf.
- **Wartebetrieb während der Sicherung (seit v1.61.1).** Solange die Sicherung vor dem Update oder eine
  vorgemerkte Wiederherstellung läuft, zeigt die Oberfläche „Update wird vorbereitet, Sicherung läuft …“
  und lädt sich alle 5 s neu; Anmeldungen und Änderungen sind gesperrt, damit die Sicherung einen
  einheitlichen Stand hat. `/health` antwortet in dieser Zeit mit `200`, damit Docker oder die
  Plattform die App nicht als hängend neu starten. Danach startet AV Pilot wie gewohnt.
- **Sicherung fehlgeschlagen.** Reicht der Platz auch ohne Monitoring-Verlauf nicht, startet AV Pilot
  **nicht** mit ungesichertem Stand. Die App bleibt im Wartebetrieb und zeigt den Fehler an; die Daten
  bleiben unverändert. Speicherplatz freigeben und die App neu starten oder, wenn Sie bewusst ohne
  Sicherung aktualisieren wollen, `BACKUP_AUTO=off` setzen.
- **Datenformate werden beim Start übernommen.** Ältere Formate (z. B. `devices.json` →
  `inventory.db`, altes `auth.json`) wandelt AV Pilot einmalig um. Sie müssen nichts tun.
- **Datenstand.** Die Datei `/data/app-version.json` merkt sich, welche Version die Daten zuletzt
  geschrieben hat. Die Ansicht zeigt beides an.

Automatische Sicherungen sind **nicht verschlüsselt** (sie liegen neben den Originaldaten) und lassen
sich deshalb nicht herunterladen. Geht der ganze Controller verloren, sind sie mit weg – dafür ist die
**Komplett-Sicherung** da.

## Komplett-Sicherung erstellen

![Komplett-Sicherung erstellen](../bilder/53-sicherung-erstellen.png)

1. Archiv-Symbol oben (**Sicherung & Archiv**).
2. Laufende Version, Datenstand, Datenmenge, freier Speicher und ob die automatische Sicherung an ist.
3. **Passphrase** (mind. 8 Zeichen) zweimal eingeben. Sie wird nirgends gespeichert – im
   Passwortmanager aufbewahren. Ohne sie lässt sich die Sicherung nicht wiederherstellen.
4. **Zusätzlich sichern**: Monitoring-Verlauf (Messwerte, Traps, Alarme) und Firmware-Dateien sind
   vorgewählt, das App-Log nicht. Die Größen stehen daneben. Sind Handbücher gespeichert, fragt
   AV Pilot zusätzlich, ob sie eingeschlossen werden ([Anleitung 24](24-handbuecher.md)).
5. **Komplett-Sicherung erstellen**. Bei großem Verlauf kann das einige Minuten dauern; die App läuft
   dabei normal weiter. SQLite-Datenbanken werden als stimmige Momentaufnahme gesichert.

Immer enthalten: Benutzer und Gruppen, Verbindungen, Tresore und Team-Tresor, SSH-Schlüssel,
`known_hosts`, Zertifizierungsstelle (`ca/`), TLS-Zertifikat, Geräte-Inventar mit Zugangsdaten,
Alarmregeln, E-Mail-/Trap-Einstellungen, Archive und Audit-Log.

Die Datei ist mit **AES-256-GCM** verschlüsselt (Schlüssel aus der Passphrase per PBKDF2-SHA256,
600 000 Runden). Nur der Kopf mit Version, Datum und Inhaltsangabe ist lesbar; jede Veränderung
oder ein abgeschnittener Download fällt beim Einspielen auf.

## Sicherungen verwalten

![Sicherungen verwalten](../bilder/54-sicherung-liste.png)

1. **vor Update** (grün) = automatische Sicherung, **manuell** (blau) = Komplett-Sicherung,
   **vor Wiederherstellung** (orange) = Stand unmittelbar vor einer Wiederherstellung.
   Angezeigt wird, von welcher Version die **Daten** stammen.
2. **Herunterladen** (nur verschlüsselte Sicherungen).
3. **Auf USB-Stick oder SSD kopieren** – erscheint, wenn ein Archivziel eingebunden ist
   (`LOG_ARCHIVE_DIRS`, Standard `/archive`, siehe [Anleitung 17](17-speicher-archiv-siem.md)).
   Die Datei landet im Ordner `av-pilot-backups`.
4. **Wiederherstellen** – siehe unten.
5. **Sicherung hochladen** – eine heruntergeladene Datei (`.avpbak`) wieder auf den Controller
   bringen, z. B. nach dem Neuaufsetzen oder auf einem Ersatzgerät.

## App auf dem Align Controller aktualisieren

So aktualisieren Sie AV Pilot auf dem NETGEAR Align Controller (GB406), ohne Daten zu verlieren:

**Vorher**

1. In AV Pilot eine **Komplett-Sicherung** erstellen und **herunterladen** (und/oder auf USB/SSD
   kopieren).
2. In der App-Verwaltung des Controllers die **Umgebungsvariablen und Port-Zuordnungen** von AV Pilot
   notieren oder abfotografieren.
3. Prüfen, ob die **App-Lizenz** des Controllers gültig ist (*Settings → Configuration → App
   Licenses*). Ohne Lizenz lassen sich Apps nach den ersten 3 Monaten weder installieren noch nutzen.

**Update**

4. Die neue Version kommt über den **NETGEAR Align AppHub**: unter **Apps** die vorhandene App AV Pilot
   aktualisieren. Eine selbst gebaute `.app` oder die Downloads aus den Releases nimmt der Controller
   nicht an (siehe Hinweise unten). Die alte App **nicht vorher löschen** und **keine zweite**
   App anlegen – sonst bekommt AV Pilot ein leeres Datenverzeichnis.
5. Die App unter **Apps → Installed Apps** auf **Running** stellen, falls sie nicht von selbst startet.

**Danach prüfen**

6. AV Pilot öffnen und mit dem bisherigen Konto anmelden.
7. **F1 → Über**: neue Version und Erstellungsdatum.
8. Verbindungen, Geräte, Verlauf und Alarme sind da; **Systemzustand** ist grün.
9. Unter **Sicherung & Archiv** steht eine neue Sicherung **vor Update** mit dem alten Datenstand.
10. Umgebungsvariablen sind noch gesetzt (z. B. Archivziel, Trap-Port).

**Hinweise zum Align Controller.** Laut NETGEAR-Handbuch läuft jede App in einem eigenen
Docker-Container, App-Pakete werden vor der Installation per Signatur geprüft, und offline
installierte Images stammen aus dem NETGEAR App Catalogue (*apphub.netgear.com → Export as USB
Installed Image*). Ein selbst gebautes `.app`-Paket nimmt der Controller nicht an (getestet auf einem GB406,
Dezember 2026); AV Pilot kommt erst über den Align AppHub auf den Controller. Ob beim Update das
Volume `/data` erhalten bleibt, ist deshalb auf echter Hardware noch nicht bestätigt. Deshalb vor
jedem Update die Komplett-Sicherung herunterladen. Firmware und Handbuch des Controllers:
[netgear.com/support/de/product/gb406](https://www.netgear.com/support/de/product/gb406).

## Wiederherstellen

1. Passphrase der Sicherung oben in das Feld **Passphrase** eintragen (bei automatischen Sicherungen
   nicht nötig).
2. In der Liste **Wiederherstellen** wählen und bestätigen.
3. AV Pilot prüft die Datei vollständig, sichert den aktuellen Stand als **vor Wiederherstellung**
   und startet neu. Beim Start werden die Daten ausgetauscht, bevor irgendein Teil der App sie liest.

![Neustart nach der Wiederherstellung](../bilder/55-sicherung-neustart.png)

Die Seite lädt nach dem Neustart von selbst neu; ggf. erneut anmelden. Die letzte Wiederherstellung
steht oben in der Ansicht und im App-Log.

- **Was nicht in der Sicherung ist, bleibt unverändert** – z. B. das App-Log oder Firmware-Dateien,
  wenn sie nicht mitgesichert wurden.
- **Ältere Sicherungen** werden nach dem Einspielen automatisch auf das aktuelle Format gebracht.
- **Sicherungen aus einer neueren Version** werden abgelehnt: erst AV Pilot auf diese Version
  aktualisieren. Die automatische Sicherung **vor Update** enthält den *alten* Datenstand; mit ihr
  kommen Sie nach einem misslungenen Update zurück, auch nachdem Sie die ältere App wieder installiert
  haben.
- Schlägt das Einspielen beim Start fehl, behält AV Pilot die bisherigen Daten.

## Auf einen neuen Controller umziehen

1. Auf dem alten Controller eine Komplett-Sicherung erstellen und herunterladen.
2. Auf dem neuen Controller AV Pilot installieren, mit `admin`/`password` anmelden und das Passwort
   ändern.
3. **Sicherung & Archiv → Sicherung hochladen**, die Datei wählen.
4. Passphrase eintragen und **Wiederherstellen**. Danach gelten wieder die Benutzer und Passwörter der
   Sicherung.
5. Umgebungsvariablen und Port-Zuordnungen wie auf dem alten Controller eintragen. Bei
   **Active-Active** jeden Knoten einzeln sichern und nur den Knoten wiederherstellen, der ersetzt wird.

## Einstellungen

| Variable | Standard | Wirkung |
|---|---|---|
| `BACKUP_AUTO` | `on` | `off` = keine automatische Sicherung beim Versionswechsel |
| `BACKUP_KEEP` | `3` | So viele automatische Sicherungen (vor Update / vor Wiederherstellung) bleiben, 1–20 |

Alle Aktionen stehen im Audit-Log (`backup.create`, `backup.download`, `backup.copy`, `backup.upload`,
`backup.restore`, `backup.delete`); Start-Meldungen im App-Log unter `backup.startup`.

---
[← 21 · Zertifizierungsstelle](21-zertifizierungsstelle.md) · [Handbuch](../README.md)
