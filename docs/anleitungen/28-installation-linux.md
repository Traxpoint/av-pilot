# 28 · AV Pilot unter Linux installieren (.deb, .rpm)

Neben dem Container-Image hängt seit v1.60 an jedem
[Release](https://github.com/Traxpoint/av-pilot/releases) AV Pilot als Linux-Paket – ohne Docker, mit allen
Funktionen. Die Anleitung steht auch in der App: **F1** → **Anleitungen** → *AV Pilot installieren: Linux-Paket oder Docker*.

Typischer Einsatz: ein Linux-Rechner (Server, Mini-PC, VM) im Netz der AV-Geräte. Auf den NETGEAR Align
Controller kommt AV Pilot nur über den NETGEAR Align AppHub ([Anleitung 29](29-align-apphub.md)); keine der
Dateien aus den Releases lässt sich dort installieren.

## Die passende Datei wählen

![Welche Datei für welches System?](../../static/help/de/inst-choose.png)

| System | Datei | Voraussetzung |
|---|---|---|
| Docker (auch Windows, macOS) | Image `ghcr.io/traxpoint/av-pilot:<version>`, offline `av-pilot-<version>-app.zip` | siehe [README, Schnellstart](../../README.md#schnellstart-docker) |
| NETGEAR Align Controller | – | nur über den NETGEAR Align AppHub ([Anleitung 29](29-align-apphub.md)) |
| Debian, Ubuntu | `av-pilot_<version>-1_amd64.deb` | Debian 10+, Ubuntu 20.04+ (x86_64), systemd |
| Red Hat, Rocky, Alma, Fedora | `av-pilot-<version>-1.x86_64.rpm` | RHEL/Rocky/Alma 8+, Fedora (x86_64), systemd |
| andere Linux | `av-pilot-<version>-linux-x86_64.tar.gz` | x86_64, glibc ≥ 2.28 |

Die Datei `SHA256SUMS` im selben Release enthält die Prüfsummen aller Dateien:
`sha256sum -c SHA256SUMS --ignore-missing`.

Der Rechner braucht Netzwerkzugang zu den AV-Geräten (Kabel oder WLAN; mehrere Schnittstellen sind
möglich). Standard-Ports, in einer aktiven Firewall freizugeben:

| Port | Zweck |
|---|---|
| 8080/TCP | Weboberfläche (HTTPS) |
| 1069/UDP | TFTP-Server für Firmware (nur wenn eingeschaltet) |
| 2222/TCP | SFTP-Server für Firmware (nur wenn eingeschaltet) |
| 1162/UDP | SNMP-Traps (Geräte auf Port 1162 senden lassen oder Port ändern) |

## Installieren (.deb und .rpm)

![Linux-Pakete installieren](../../static/help/de/inst-linux.png)

```bash
# Debian / Ubuntu
sudo apt install ./av-pilot_<version>-1_amd64.deb
# Red Hat / Rocky / Alma / Fedora
sudo dnf install ./av-pilot-<version>-1.x86_64.rpm
```

- Das Paket legt den Systembenutzer `avpilot` und den systemd-Dienst **av-pilot** an, aktiviert ihn und
  startet ihn sofort. Prüfen: `systemctl status av-pilot`, Ausgabe: `journalctl -u av-pilot -f`.
- Im Browser `https://<rechner>:8080` öffnen, Zertifikatswarnung bestätigen (selbstsigniertes Zertifikat,
  eigenes siehe [Anleitung 21](21-zertifizierungsstelle.md)), mit `admin` / `password` anmelden und ein
  eigenes Passwort vergeben.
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

## Eintrag im Anwendungsmenü (KDE, GNOME, XFCE)

Seit v1.62 trägt sich AV Pilot selbst ins Anwendungsmenü ein – in KDE Plasma, GNOME, XFCE und allen anderen
Desktops nach dem freedesktop-Standard (Cinnamon, MATE, LXQt …). Auf Servern ohne Desktop stört der Eintrag nicht.

- **.deb/.rpm:** Das Paket installiert `/usr/share/applications/av-pilot.desktop`, das Symbol in allen
  Größen (`/usr/share/icons/hicolor/…/apps/av-pilot.png` und `.svg`) und den Starter `/usr/bin/av-pilot-open`.
  Der Eintrag **AV Pilot** steht unter *Internet* bzw. *Netzwerk* (GNOME: in der Anwendungsübersicht, Suche
  „AV Pilot“, „SNMP“, „SSH“ …).
- **Was ein Klick macht:** AV Pilot läuft als Dienst im Hintergrund; der Eintrag öffnet die Weboberfläche im
  Standard-Browser. Die Adresse (Port, HTTP/HTTPS, Basis-Pfad) schreibt der Dienst beim Start nach
  `/run/av-pilot/url` – Änderungen in `av-pilot.env` oder im Admin-Menü **Einstellungen** gelten also auch für
  den Menüeintrag. Läuft der Dienst nicht, startet ihn der Eintrag; der Desktop fragt dafür nach dem
  Administrator-Passwort.
- **Rechtsklick → Dienst neu starten** (KDE, GNOME, XFCE): startet den Dienst neu und öffnet danach die
  Oberfläche. Von der Kommandozeile: `av-pilot-open --restart`.
- Andere Adresse erzwingen (z. B. ein Rechner mit mehreren Netzwerkkarten): `AVPILOT_URL=https://… av-pilot-open`.
- Beim Entfernen des Pakets verschwinden Eintrag und Symbole wieder.
- **tar.gz:** Im entpackten Ordner einmal `./install-desktop.sh` ausführen. Das legt den Eintrag für den eigenen
  Benutzer unter `~/.local/share/applications` an (mit `sudo` für alle Benutzer unter `/usr/local/share`).
  Ein Klick startet AV Pilot in einem Terminalfenster und öffnet die Oberfläche; läuft AV Pilot schon, öffnet
  er nur den Browser. Beenden: Terminalfenster schließen oder Strg+C. Entfernen: `./install-desktop.sh --uninstall`.
  Nach dem Verschieben des Ordners das Skript erneut ausführen.

## Update und Umzug

- **.deb/.rpm:** neues Paket genauso installieren; der Dienst startet automatisch neu.
- **tar.gz:** AV Pilot beenden, die neue Version in **denselben** Ordner entpacken, wieder starten. Der
  Ordner `data` bleibt.
- Vor jedem Versionswechsel legt AV Pilot selbst eine Sicherung an ([Anleitung 22](22-sicherung-und-update.md)).
  Eine Komplett-Sicherung lässt sich auch zwischen Docker-Container und Linux-Paket umziehen: Sicherung
  herunterladen, auf dem neuen System hochladen und einspielen.

## Unterschiede zum Align Controller und zu Docker

- Der Datenordner heißt `/var/lib/av-pilot` statt `/data`; Pfade in Einstellungen (z. B. `TLS_CERT`,
  `LOG_ARCHIVE_DIRS`) beziehen sich auf den Rechner. Das Log-Archiv liegt standardmäßig in
  `/var/lib/av-pilot/archive`.
- Windows und macOS werden nicht als Paket angeboten; dort AV Pilot per Docker (Docker Desktop) mit der
  `.app`-Datei betreiben, wie im [README](../../README.md#schnellstart-docker) beschrieben.
