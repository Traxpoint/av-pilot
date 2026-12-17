# 24 · Handbücher und Datenblätter zu Geräten

Im Fenster **Geräte & Überwachung** hat jedes Gerät den Reiter **Handbücher**. Dort liegen
Datenblätter, Handbücher, Kurzanleitungen, Versionshinweise und weitere technische Dokumente,
die man für den Betrieb des Geräts braucht. Gespeicherte Dateien liegen auf dem Controller und sind
deshalb **auch ohne Internetzugang** verfügbar. Die Anleitung steht auch in der App: **F1** →
**Anleitungen** → *Handbücher und Datenblätter*.

Ansehen dürfen alle angemeldeten Benutzer, hinzufügen, löschen und einstellen nur Admins.

## Zuordnung: Hersteller und Modell

Dokumente gehören zu einem **Hersteller** und wahlweise zu einem **Modell** – genau so, wie sie im
Reiter **Allgemein** des Geräts eingetragen sind (Groß-/Kleinschreibung und doppelte Leerzeichen
spielen keine Rolle). Ein Datenblatt für „Polaris Vision PV-E400 IPMX“ erscheint also bei allen
40 Encodern dieses Modells, wird aber nur **einmal** gespeichert. Dokumente für **alle Modelle**
(z. B. das Support-Portal des Herstellers) erscheinen bei jedem Gerät dieses Herstellers.
Ohne Herstellerangabe zeigt der Reiter nur einen Hinweis.

## Dokumente ansehen

![Reiter Handbücher](../bilder/65-handbuecher.png)

1. Gerät wählen → Reiter **Handbücher**.
2. Nur für Admins: belegter Speicher, Anzahl, wartende Downloads und Bandbreite. **Anhalten**
   stoppt alle Downloads (z. B. während einer Veranstaltung), **Fehlende neu laden** reiht alle
   fehlgeschlagenen oder fehlenden Downloads erneut ein. Darunter steht, was gerade geladen wird.
3. **Öffnen** zeigt ein gespeichertes PDF, Bild oder Textdokument in einem neuen Browser-Tab,
   der Pfeil speichert es auf dem eigenen Rechner, das Ketten-Symbol öffnet die ursprüngliche Adresse.
   Andere Dateiarten (ZIP, Word …) werden immer heruntergeladen.
4. Zustand: **In Warteschlange** / **Wird geladen** (mit Prozent), **Gespeichert** (Größe), **Fehler**
   (Grund steht unter dem Titel), **Link** (nur ein Verweis), **Nicht vorhanden** (Datei fehlt, z. B.
   nach einer Sicherung ohne Handbücher).
5. **Wo finde ich Dokumente?** Für bekannte Hersteller (u. a. NETGEAR, Crestron, AMX/HARMAN, Matrox,
   Lightware, Audinate, Biamp, Q-SYS, Barco, Shure, Blackmagic, AJA, Extron) gibt es einen Knopf zur
   **Support-Seite**; **Im Web suchen** öffnet eine Websuche nach Datenblatt und Handbuch. Beides
   öffnet sich in **Ihrem** Browser.

> AV Pilot **sucht nicht selbst im Internet** und rät keine Adressen. Die App lädt nur, was ein Admin
> ausdrücklich einträgt. So entstehen keine falschen Zuordnungen, und Herstellerseiten werden nicht
> automatisch abgegrast.

## Dokumente hinzufügen (Admins)

![Dokument hinzufügen und Download-Einstellungen](../bilder/66-handbuch-hinzufuegen.png)

1. **Adresse (URL)**: die **direkte** Adresse der Datei (PDF, ZIP, TXT, MIB …), z. B. auf der
   Download-Seite des Herstellers per Rechtsklick → *Link-Adresse kopieren*. Optional **Titel** und
   **Art** (Datenblatt, Handbuch, Kurzanleitung, Installationsanleitung, Versionshinweise,
   API/Protokoll, Sonstiges); **Gilt für**: nur dieses Modell oder alle Geräte des Herstellers.
2. **Aktion**: *Herunterladen und in der App speichern* oder *Nur als Link speichern*. Webseiten
   (HTML) lassen sich nur als Link speichern – liefert eine Adresse eine Webseite statt einer Datei,
   steht das als Fehler am Eintrag.
3. **Hinzufügen**: der Download läuft im Hintergrund. Vorübergehende Fehler (Netz, Zeitüberschreitung,
   Server-Fehler 5xx) wiederholt AV Pilot bis zu dreimal im Abstand von 10 und 20 Minuten; dauerhafte
   (404, Webseite, zu groß, Speichergrenze) bleiben als **Fehler** stehen.
4. Oder **Datei auswählen** und **Hochladen** – praktisch, wenn der Controller keinen Internetzugang
   hat. Titel, Art und Geltungsbereich von oben gelten auch hier.
5. **Download-Einstellungen** (gelten für alle Geräte): Bandbreite, maximale Dateigröße und
   Speichergrenze für alle Dokumente.

### Der Regelbetrieb geht vor

- Es läuft **immer nur ein Download**, mit 5 Sekunden Pause zwischen zwei Dateien und erst
  30 Sekunden nach dem Start der App.
- Die **Bandbreite** ist begrenzt (Standard **256 KiB/s**, wählbar 64 KiB/s bis 10 MiB/s); eine
  Änderung gilt sofort, auch für den laufenden Download.
- **Anhalten** stoppt sofort; ein unterbrochener Download beginnt später neu.
- **Speicher**: maximale Dateigröße (Standard 200 MB), Grenze für alle Dokumente (Standard 2 GB) und
  immer mindestens **1 GB frei** – der GB406 hat rund 37 GB App-Speicher, den sich Monitoring-Verlauf,
  Logs, Firmware und Sicherungen teilen.
- Erlaubt sind nur `http://` und `https://`; Adressen mit Zugangsdaten sowie Loopback-, Link-Local-
  und Multicast-Adressen lehnt AV Pilot ab, auch wenn ein Name dorthin auflöst oder die Adresse anders
  geschrieben ist (`[::ffff:127.0.0.1]`). Ein HTTP-Proxy wird über `HTTPS_PROXY`/`HTTP_PROXY`
  berücksichtigt; dann löst der Proxy die Namen auf.
- Downloads und Fehler stehen im App-Log (Kategorie `manuals`), Hinzufügen/Löschen/Einstellungen im
  Audit-Log.

## Handbücher in der Komplett-Sicherung

![Sicherung fragt nach den Handbüchern](../bilder/67-sicherung-handbuecher.png)

1. Sind Dokumente gespeichert, fragt die **Komplett-Sicherung**, ob sie eingeschlossen werden sollen.
   Eine Antwort ist Pflicht (sonst ein Hinweis und ein roter Rahmen).
   - **Ja, einschließen**: die Dateien kommen mit in die Sicherung, sie wird entsprechend größer.
   - **Nein, Verweise auf die Dateien trennen**: die Liste der Dokumente (Titel, Adresse, Prüfsumme)
     bleibt in der Sicherung, die Verbindung von der Datenbank zu den Dateien wird in der Sicherung
     aber getrennt. So bleibt eine Wiederherstellung stimmig.
2. **Komplett-Sicherung erstellen**.

Automatische Sicherungen vor Updates und die Sicherheitskopie vor einer Wiederherstellung enthalten
die Dateien **nie** (die Dateien bleiben bei einer Wiederherstellung ohnehin auf dem Controller).

Nach dem Wiederherstellen:

- **Gleicher Controller**: die Dateien sind noch da; AV Pilot verknüpft die Einträge beim Start
  anhand der Prüfsumme automatisch wieder.
- **Neuer Controller**: die Einträge zeigen **Nicht vorhanden**. **Fehlende neu laden** lädt alle
  Adressen erneut; hochgeladene Dateien bitte neu hochladen.

Speicherort: `/data/manuals.db` (Liste) und `/data/manuals/files/` (Dateien, je Prüfsumme einmal).
