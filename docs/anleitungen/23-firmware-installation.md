# 23 · Firmware auf Geräten installieren (geplant, über LAN oder WLAN)

AV Pilot verteilt Firmware nicht nur zum Abholen, sondern schickt den **Installationsbefehl** selbst
an die Geräte – sofort oder zu einem geplanten Zeitpunkt, über LAN oder WLAN. Jeder Schritt landet
im **Installationsprotokoll**, das sich als Logdatei exportieren lässt. Die Anleitung steht auch in
der App: **F1** → **Anleitungen** → *Firmware auf Geräten installieren*.

Installation, Vorlagen und Protokoll sind nur für Admins.

## Bis zu 5 Versionen je Gerätetyp

![Firmware-Ablage mit Versionszähler](../bilder/56-fw-ablage.png)

1. Der Firmware-Dialog (Symbol *Firmware*) hat drei Reiter: **Ablage**, **Installation** und
   **Installationsprotokoll**.
2. Je Gerätetyp steht, wie viele der **5 Versionen** belegt sind. Eine 6. Version lehnt AV Pilot ab –
   zuerst eine alte löschen. Dieselbe Version erneut hochladen ersetzt die Datei. Eine Firmware, die
   in einer geplanten oder laufenden Installation steckt, lässt sich nicht löschen.

## Installation planen

![Installation planen](../bilder/57-fw-installation.png)

1. **Firmware-Version** wählen (★ = empfohlene Version des Typs).
2. **Befehlsvorlage** wählen (siehe unten).
3. **Controller-Schnittstelle**: *Automatisch* nimmt die Adresse, über die der Controller das Gerät
   erreicht – LAN **oder WLAN** (Routing-Tabelle bzw. die Schnittstelle aus den Gerätedaten). Oder
   eine Schnittstelle fest wählen, z. B. `wlan0`. Läuft TFTP bzw. SFTP dort noch nicht, startet AV Pilot
   den Dienst auf dieser Schnittstelle (wie der Schiebeschalter in der Ablage).
4. **Zeitpunkt**: *Sofort* oder *Geplant* (Ortszeit des Browsers, höchstens ein Jahr im Voraus).
   Wurde ein Zeitpunkt um mehr als 60 Minuten verpasst (App war aus), läuft der Auftrag nicht mehr
   und steht auf *Verpasst*.
5. **Geräte** auswählen (Filter wie bei Multi-Exec). Das Warndreieck heißt: im Gerätezugang fehlen
   Benutzername oder Login-Passwort (Gerät → Zugang).
6. **Installation planen**: je Gerät ein Auftrag. Höchstens 4 Installationen laufen gleichzeitig, je
   Gerät eine. Geplante Aufträge lassen sich darunter abbrechen; laufende nicht.

## Befehlsvorlagen

![Befehlsvorlage](../bilder/58-fw-vorlage.png)

AV Pilot rät keine Herstellerbefehle: Den Befehl aus dem Gerätehandbuch eintragen.

- **SSH-Befehl**: läuft mit Benutzername + Login-Passwort aus dem Gerätezugang (Port aus dem
  Gerätezugang, sonst 22; Geräteschnittstelle per SO_BINDTODEVICE). Befehle mit `&&` verketten – der
  Exit-Code des letzten Befehls entscheidet. Die Ausgabe (stdout und stderr) steht zeilenweise im
  Protokoll.
- **HTTP-API-Aufruf**: GET/POST/PUT/PATCH an eine Hersteller-API, optional mit Inhalt (z. B. JSON),
  Basic-Auth mit dem Gerätezugang und „selbstsigniertes Zertifikat akzeptieren“. Erfolg = HTTP 2xx.
- **Gerät holt Datei über**: TFTP, SFTP oder HTTP – dafür steht `{url}`. HTTP ist ein Einmal-Link
  `/fwdl/<token>/<datei>` über den Webserver von AV Pilot (gilt bis 2 h nach Auftragsende, ohne Anmeldung;
  bei `TLS_MODE=https` mit dem Zertifikat der App).
- Optional: **Erfolg nur, wenn die Ausgabe enthält** / **Fehlschlag, wenn die Ausgabe enthält**,
  **Zeitlimit** (10–3600 s).

| Platzhalter | Wert |
|---|---|
| `{url}` | Download-Adresse für den gewählten Weg |
| `{tftp_url}`, `{sftp_url}`, `{http_url}` | Adresse je Weg (`{http_url}` nur bei Weg HTTP) |
| `{server}`, `{tftp_port}`, `{sftp_port}` | Controller-Adresse für dieses Gerät (LAN/WLAN) und Ports |
| `{path}` | `<typ>/<version>/<datei>` (Pfad auf TFTP/SFTP) |
| `{file}`, `{version}`, `{type}`, `{sha256}`, `{size}` | Angaben zur Firmware |
| `{host}`, `{device}`, `{user}` | Geräteadresse, Gerätename, Benutzer des Gerätezugangs |

Unter *Beispiel einfügen* stehen Ausgangspunkte (BusyBox/TFTP, curl/HTTP, Geräte-CLI,
Hersteller-API mit JSON) – vor dem Einsatz an einem Testgerät prüfen.

## Installationsprotokoll und Export

![Installationsprotokoll](../bilder/59-fw-protokoll.png)

1. Nach Zeitraum, Status und Text filtern. **CSV**, **JSONL** und **.log** exportieren alle Zeilen
   der gefilterten Installationen – wie im Menü *Logging*.
2. Jede Installation mit Zeit, Gerät, Firmware, Vorlage, **Netz** (Schnittstelle, LAN/WLAN) und
   Status; Dauer und wie oft das Gerät die Datei geladen hat. Zeile anklicken zeigt das Protokoll.
3. **Logdatei exportieren** lädt das Protokoll dieser Installation als `.log`; **Erneut versuchen**
   legt einen neuen Auftrag mit derselben Vorlage an (sofort).

Das Protokoll enthält: Planung (wer, was, wann), Server-Adresse und Schnittstelle, gestarteten Dienst,
Download-Adresse, Befehl bzw. HTTP-Aufruf, Ausgabe des Geräts, **Downloads durch das Gerät**
(TFTP/SFTP/HTTP, mit Geräte-IP) und das Ergebnis. Passwörter stehen nie darin. Eine Kurzfassung
geht zusätzlich ins App-Log (Kategorie *firmware*, Ereignisse `firmware.install.*`).

Aufbewahrung: bis zu 1000 Installationen bzw. 365 Tage in `/data/firmware_install.json` (Teil der
Komplett-Sicherung). Aufträge laufen auf dem Knoten, auf dem sie geplant wurden (Active-Active:
kein Abgleich).

## Grenzen

- Ob das Gerät die neue Firmware wirklich übernommen hat, zeigt nur seine Antwort bzw. Ausgabe.
  Eine eigene Prüfung der Version danach (z. B. über die Hersteller-API) folgt nicht automatisch.
- Telnet-only-Geräte und SSH mit Schlüssel statt Passwort werden noch nicht unterstützt.
- Getestet mit simulierten Geräten in einem Netz-Namespace (SSH + BusyBox-TFTP, curl/HTTP und eine
  simulierte Hersteller-API), nicht mit echter Hardware.
