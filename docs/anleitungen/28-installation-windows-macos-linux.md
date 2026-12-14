# 28 · AV Pilot auf Windows, macOS und Linux installieren

Neben der `.app` für den NETGEAR Align Controller hängt seit v1.60 an jedem
[Release](https://github.com/Traxpoint/av-pilot/releases) AV Pilot als eigenständiges Programm für
Windows, macOS und Linux – ohne Docker, mit allen Funktionen. Die Anleitung steht auch in der App:
**F1** → **Anleitungen** → *AV Pilot auf Windows, macOS und Linux installieren*.

Typischer Einsatz: ein Rechner (Server, Mini-PC, Notebook) im Netz der AV-Geräte, solange der Align
Controller selbst keine Fremd-Apps annimmt, oder für Service-Einsätze vor Ort.

## Die passende Datei wählen

![Welche Datei für welches System?](../../static/help/de/inst-choose.png)

| System | Datei | Voraussetzung |
|---|---|---|
| NETGEAR Align Controller / Docker | `av-pilot-<version>-app.zip` | siehe [README](../../README.md#installation-auf-dem-netgear-align-controller) |
| Windows | `av-pilot-<version>-windows-x86_64.zip` | Windows 10 oder 11, 64 Bit (x64) |
| macOS | `av-pilot-<version>-macos-universal.tar.gz` | macOS 11 oder neuer, Apple silicon und Intel |
| Debian, Ubuntu | `av-pilot_<version>-1_amd64.deb` | Debian 10+, Ubuntu 20.04+ (x86_64), systemd |
| Red Hat, Rocky, Alma, Fedora | `av-pilot-<version>-1.x86_64.rpm` | RHEL/Rocky/Alma 8+, Fedora (x86_64), systemd |
| andere Linux | `av-pilot-<version>-linux-x86_64.tar.gz` | x86_64, glibc ≥ 2.28 |

Die Datei `SHA256SUMS` im selben Release enthält die Prüfsummen aller Dateien:
`sha256sum -c SHA256SUMS --ignore-missing` (Windows: `Get-FileHash <datei>` und Wert vergleichen).

Der Rechner braucht Netzwerkzugang zu den AV-Geräten (Kabel oder WLAN; mehrere Schnittstellen sind
möglich). Standard-Ports, in der Firewall des Rechners freizugeben:

| Port | Zweck |
|---|---|
| 8080/TCP | Weboberfläche (HTTPS) |
| 1069/UDP | TFTP-Server für Firmware (nur wenn eingeschaltet) |
| 2222/TCP | SFTP-Server für Firmware (nur wenn eingeschaltet) |
| 1162/UDP | SNMP-Traps (Geräte auf Port 1162 senden lassen oder Port ändern) |

## Windows

![Windows: entpacken, starten, Firewall, anmelden](../../static/help/de/inst-win.png)

1. ZIP in einen eigenen Ordner entpacken, z. B. `C:\AV-Pilot`. **Nicht** nach `C:\Programme`: AV Pilot
   legt seine Daten im Ordner `data` neben `av-pilot.exe` ab und darf dort schreiben.
2. **AV Pilot starten.cmd** doppelklicken. Windows SmartScreen meldet ein unbekanntes Programm (es ist nicht
   von Microsoft signiert): *Weitere Informationen* → *Trotzdem ausführen*. Das Fenster zeigt die Ausgabe;
   Schließen beendet AV Pilot.
3. Die Windows-Firewall fragt nach: **Zugriff zulassen** (private Netzwerke). Ohne Freigabe erreichen
   andere Rechner die Oberfläche nicht, und SNMP-Traps/TFTP kommen nicht an.
4. Der Browser öffnet `https://localhost:8080`. Zertifikatswarnung bestätigen (selbstsigniertes Zertifikat,
   eigenes siehe [Anleitung 21](21-zertifizierungsstelle.md)), mit `admin` / `password` anmelden und ein
   eigenes Passwort vergeben.

**Dauerbetrieb:** Rechtsklick auf **Autostart einrichten.cmd** → *Als Administrator ausführen*. Das legt
die geplante Aufgabe „AV Pilot“ an (startet beim Hochfahren, auch ohne Anmeldung, als SYSTEM, ohne
Zeitlimit, Neustart nach Absturz) und gibt `av-pilot.exe` in der Windows-Firewall frei.
**Autostart entfernen.cmd** (ebenfalls als Administrator) nimmt beides zurück. Den Ordner danach nicht
mehr verschieben.

## macOS

![macOS: entpacken, öffnen, Netzwerk, anmelden](../../static/help/de/inst-mac.png)

1. `.tar.gz` doppelklicken und den entstandenen Ordner z. B. in den Benutzerordner legen
   (nicht in *Programme*).
2. Rechtsklick auf **AV Pilot starten.command** → *Öffnen* → *Öffnen*. Nötig nur beim ersten Mal, weil das
   Programm nicht von Apple signiert ist; das Skript hebt die Quarantäne für `av-pilot` selbst auf. Ein
   Terminal-Fenster zeigt die Ausgabe; Schließen beendet AV Pilot.
3. Fragt macOS „Eingehende Netzwerkverbindungen akzeptieren?“: **Erlauben**. Für die Geräte-Suche im
   lokalen Netz kann macOS 15 zusätzlich nach dem Zugriff auf das **lokale Netzwerk** fragen – ebenfalls
   erlauben (Systemeinstellungen → Datenschutz & Sicherheit → Lokales Netzwerk).
4. Der Browser öffnet `https://localhost:8080`: anmelden mit `admin` / `password`.

**Dauerbetrieb:** **Autostart ein-aus.command** doppelklicken. AV Pilot läuft dann bei jeder Anmeldung
im Hintergrund und startet nach einem Absturz neu (LaunchAgent, Ausgabe in `data/av-pilot-console.log`).
Erneut ausführen schaltet den Autostart wieder ab.

## Linux (.deb und .rpm)

![Linux-Pakete installieren](../../static/help/de/inst-linux.png)

```bash
# Debian / Ubuntu
sudo apt install ./av-pilot_<version>-1_amd64.deb
# Red Hat / Rocky / Alma / Fedora
sudo dnf install ./av-pilot-<version>-1.x86_64.rpm
```

- Das Paket legt den Systembenutzer `avpilot` und den systemd-Dienst **av-pilot** an, aktiviert ihn und
  startet ihn sofort. Prüfen: `systemctl status av-pilot`, Ausgabe: `journalctl -u av-pilot -f`.
- Daten: `/var/lib/av-pilot`. Einstellungen: `/etc/av-pilot/av-pilot.env` (danach
  `sudo systemctl restart av-pilot`) oder im Admin-Menü **Einstellungen** ([Anleitung 27](27-einstellungen.md)).
- Der Dienst darf Ports unter 1024 öffnen (z. B. TFTP 69, SNMP-Traps 162) und sich an eine
  Netzwerkschnittstelle binden, läuft aber nicht als root.
- Aktive Firewall: z. B. `sudo firewall-cmd --permanent --add-port=8080/tcp && sudo firewall-cmd --reload`
  bzw. `sudo ufw allow 8080/tcp`.
- **Entfernen:** `sudo apt remove av-pilot` bzw. `sudo dnf remove av-pilot`. Die Daten in `/var/lib/av-pilot`
  bleiben erhalten.

**Andere Distributionen:** `av-pilot-<version>-linux-x86_64.tar.gz` entpacken und `./av-pilot-starten.sh`
ausführen (Daten im Ordner `data` daneben). Für einen Dienst liegt `av-pilot.service.example` bei.

## Update und Umzug

- **Windows, macOS, tar.gz:** AV Pilot beenden (bzw. Autostart-Aufgabe stoppen), die neue Version in
  **denselben** Ordner entpacken und Dateien ersetzen, wieder starten. Der Ordner `data` bleibt.
- **.deb/.rpm:** neues Paket genauso installieren; der Dienst startet automatisch neu.
- Vor jedem Versionswechsel legt AV Pilot selbst eine Sicherung an ([Anleitung 22](22-sicherung-und-update.md)).
  Eine Komplett-Sicherung lässt sich auch zwischen den Systemen umziehen, z. B. vom Docker-Container auf
  einen Windows-Rechner: Sicherung herunterladen, auf dem neuen System hochladen und einspielen.

## Unterschiede zum Align Controller und zu Docker

- Der Datenordner heißt nicht `/data`, sondern siehe oben; Pfade in Einstellungen (z. B. `TLS_CERT`,
  `LOG_ARCHIVE_DIRS`) beziehen sich auf den Rechner.
- **Windows:** Eine Verbindung oder ein Scan „über Schnittstelle X“ nutzt die Adresse dieser Schnittstelle
  als Absender; für UDP (SNMP, mDNS) entscheidet Windows über die Route. Bei mehreren Netzen im selben
  Adressbereich lieber Linux verwenden.
- **macOS/Windows:** Die Art einer Schnittstelle (LAN/WLAN) wird am Namen erkannt; falls nötig mit
  `NETIF_KINDS` festlegen (z. B. `en0=wireless`).
- Die Programme sind nicht von Microsoft oder Apple signiert. Wer das nicht möchte, nutzt Docker
  (Docker Desktop) mit der `.app`-Datei wie im [README](../../README.md#schnellstart-docker) beschrieben.
