# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> SSH Pilot Web

**[Deutsch](README.md) | [English](README.en.md)**

Ein webbasierter **SSH-, Telnet-, RDP- & VNC-Client und Verbindungsmanager in Rust** – funktional
angelehnt an [SSH Pilot](https://github.com/mfat/sshpilot) (GPL-3.0), aber als
vollständige Neuentwicklung mit Web-Oberfläche, die als **Docker-Image** läuft und
als `.app`-Datei auf dem **NETGEAR Align Controller (GB406)** installiert werden kann.

**Lizenz:** [GPL-3.0-or-later](LICENSE) – bewusst dieselbe Open-Source-Lizenz wie das Original.

## Funktionen (angelehnt an SSH Pilot)

| Funktion | Beschreibung |
|---|---|
| 🗂 Verbindungsmanager | Verbindungen mit Gruppen, Farben, Notizen; CRUD über Web-UI |
| 🔍 Netzwerk-Discovery | Subnetz-Scan (CIDR/Bereich/einzelner Host) nach SSH/Telnet/RDP/VNC mit Banner-Erkennung (Dropbear/OpenSSH); Treffer per Klick als Verbindung übernehmen – nur für Admins, mit Audit-Eintrag |
| 🖥 Web-Terminal | Tabs mit echtem SSH-Terminal (xterm.js), Resize-fähig, mehrere Sitzungen parallel; kompatibel mit OpenSSH und Dropbear (Embedded-Linux/AV), Passwort- und Ed25519/RSA-Key-Auth. Suche im Terminalverlauf (🔍, vorwärts/rückwärts) und Scrollback-Export als Textdatei (⬇) – auch in der Solo-Ansicht |
| 📟 Telnet-Terminal | Rohes TCP mit IAC-Filter und automatischem Expect-Login (`login:`/`password:`). **Warnung vor Verbindungsaufbau und rotes Banner im Tab: Verbindung und Passwort werden im Klartext übertragen!** |
| 🪟 RDP-Remote-Desktop | Volle RDP-Sessions (IronRDP, NLA/CredSSP + TLS) im Browser-Tab: Maus, Tastatur, Strg+Alt+Entf, Vollbild |
| 🖼 VNC-Remote-Desktop | Eigene RFB-3.8-Implementierung (Raw/CopyRect/DesktopSize, VNC-Auth per DES, Clipboard, Server-Resize) |
| 📁 SFTP-Dateimanager | Browsen, Up-/Download, Umbenennen, Löschen, Ordner anlegen |
| 📦 Firmware-Ablage | Versioniertes Firmware-Repository (Gerätetyp/Version/Datei) für AV-Geräte: Upload per Web-UI (Admin), SHA-256-Hash, empfohlene `current`-Version pro Gerätetyp, Download mit Gruppenrechten, Audit-Einträge |
| 🔗 Download-Adressen | Der Firmware-Dialog zeigt, unter welcher IP (pro Schnittstelle, DHCP-aktuell) und mit welchen Diensten die Geräte Firmware laden können, plus fertige kopierbare TFTP-/SFTP-URLs pro Datei; Warnung im Docker-Bridge-Modus |
| 📡 TFTP-/SFTP-Server | Read-only-Firmware-Verteilung an AV-Geräte (RFC 1350, Octet, blksize/tsize, Retransmits): Pfade `<typ>/<version>/<datei>` und `<typ>/current/<datei>`; WRQ abgelehnt, Subnet-Allowlist (CIDR), Audit mit Client-IP. Opt-in via `TFTP_SERVER=on`, Port `TFTP_SERVER_PORT` (1069) |
| 🔐 SFTP-Server | SFTP-Firmware-Download mit App-Benutzer oder SSH-Publickey (russh): Read-only-Jail auf das Repository, Pfade `/<typ>/<version>/<datei>` und `/<typ>/current/<datei>`, persistenter ed25519-Host-Key, Audit. Opt-in via `SFTP_SERVER=on`, Port `SFTP_SERVER_PORT` (2222) |
| 🔑 Schlüsselverwaltung | Ed25519/RSA-Schlüssel erzeugen, importieren, Public Keys kopieren |
| 📤 ssh-copy-id | Öffentlichen Schlüssel per Klick in `authorized_keys` des Servers installieren |
| ↪ Port-Weiterleitung | Lokal (`-L`), Remote (`-R`) und Dynamisch (`-D`, SOCKS5) mit Autostart |
| 🛡 Bastion / ProxyJump | SSH-Verbindungen über eine andere SSH-Verbindung (Jump-Host, eine Ebene) – Ziel muss nicht direkt erreichbar sein; funktioniert für Terminal, SFTP, Forwards und Tests inkl. Team-Credentials |
| 🌐 Multi-LAN | Ausgehende Verbindungen optional an eine Schnittstelle binden (`bind_device`, SO_BINDTODEVICE – stabil bei DHCP); Web-UI und TFTP/SFTP-Server optional auf Adresslisten beschränkt (`WEB_LISTEN_ADDRS`, `SFTP_LISTEN_ADDR`, `TFTP_LISTEN_ADDR`) mit Mehrfach-Sockets pro Adresse und DHCP-tolerantem Fallback |
| ⤓ SSH-Config-Import | Importiert `Host`-Blöcke aus einer eingefügten `~/.ssh/config` |
| 🧩 Befehls-Snippets | Eigene Snippet-Bibliothek (Name, Kategorie, Befehle) pro Benutzer; Ausführung per Klick im Terminal, Platzhalter `{host}`/`{username}`/`{port}`, optional Broadcast auf alle Terminal-Panes |
| ⚡ Post-Login-Befehle | Pro Verbindung hinterlegte Befehle, die nach dem SSH-/Telnet-Login automatisch ausgeführt werden (z. B. Statusabfragen auf AV-Geräten) |
| ⚡ Multi-Exec | Befehle parallel auf bis zu 20 SSH-Geräten ausführen (Auswahl per Checkbox, Team-Credentials werden genutzt); Ergebnis mit Ausgabe pro Gerät, Audit-Eintrag |
| 🗄 Export & Archiv | JSON-Export (mit/ohne Zugangsdaten), serverseitige Archive in `data/archives/`, Merge-/Replace-Wiederherstellung |
| 🛡 Host-Key-Prüfung | Trust-On-First-Use gegen `data/known_hosts`, Mismatch-Warnung |
| 🔐 Login & 2FA | Passwort-Login (PBKDF2-HMAC-SHA256, 7-Tage-Sessions) und/oder TOTP-Einmalcodes (RFC 6238, auch als Passwort-Alternative), QR-Code-Setup |
| 🧾 Audit-Log | Sicherheitsrelevante Ereignisse (Logins inkl. Fehlversuche, Terminal-/Desktop-Sitzungen, Änderungen an Verbindungen/Schlüsseln/Benutzern, Exporte/Archive) mit Benutzer, Zeitstempel und Client-IP – für Admins unter Sicherheit → Audit-Log |
| 🌐 Mehrsprachig | Deutsch, Englisch, Französisch – automatisch nach OS-/Browser-Sprache, Fallback Englisch |
| 🎨 Eigenes Icon | Vektor-Logo (Steuerrad + Terminal-Prompt) als SVG/PNG |
| ⬅ Anpassbare Sidebar | Breite per Ziehen ändern, ausblendbar (☰), links/rechts andockbar (⇄), Filter – Einstellungen bleiben erhalten |
| ❓ Bedienungsanleitung | Integrierte Anleitung (dreisprachig) per **F1** oder Hilfe-Button |
| 🌗 Farbschema | Hell/Dunkel nach OS-Einstellung (`prefers-color-scheme`), alternativ Tageszeit-Modus (hell 7–19 Uhr, dunkel sonst) oder manuell – inkl. Terminal-Theme |
| 👥 Benutzer & Gruppen | Mehrbenutzerbetrieb mit Benutzergruppen und Admin-Flag, Deaktivierung, Passwort-/2FA-Reset durch Admins, Schutz des letzten Admins |
| 🔐 Verschlüsselter Tresor | Zugangsdaten pro Benutzer mit **AES-256-GCM** verschlüsselt, Schlüssel aus dem Benutzerpasswort (PBKDF2-HMAC-SHA256) – nur im RAM der Session, niemals auf Platte; nur der Besitzer sieht/ändert seine Credentials |
| 🔒 HTTPS & WSS | Die UI läuft standardmäßig verschlüsselt (Rustls). Selbstsigniertes Zertifikat beim ersten Start (data/tls/) oder eigenes via `TLS_CERT`/`TLS_KEY`. Modi: `https`, `both` (HTTP+HTTPS), `off`. Security-Header (CSP, HSTS) und Einmal-Tickets für WebSocket-URLs (keine Session-Tokens in Logs)
| 🏢 LDAP / Active Directory | Anmeldung via LDAP(S)-Bind (AD, Entra ID Secure LDAP, OpenLDAP), Auto-Provisionierung, Gruppen-Mapping (memberOf → lokale Gruppen), Dienstkonto für Gruppensuche |
| 🪪 OIDC / SSO | Single Sign-On per OpenID Connect (Authorization Code Flow mit **PKCE**, JWKS-Signaturprüfung, Nonce, iss/aud/exp) – Keycloak, Authentik, Entra ID; Auto-Provisionierung mit Gruppen-Mapping, stabile Tresor-Schlüsselableitung ohne Passwort; koexistiert mit lokalem Login und LDAP |
| 🎯 Rechte pro Verbindung | Verbindungen sind pro Benutzergruppe freigebbar – Benutzer sehen nur ihre erlaubten Einträge (serverseitig durchgesetzt) |
| 👥 Team-Credentials | Besitzer kann Zugangsdaten für das Team freigeben (👥-Badge): Mitglieder mit Sichtrecht **nutzen** Terminal/SFTP/Forwards mit den gespeicherten Credentials, können sie aber **nicht einsehen** – verschlüsselter Team-Tresor (AES-256-GCM, Masterschlüssel nur am Server) |
| 🖱 Drag & Drop | Benutzer am ⠿-Griff auf Gruppen ziehen (Side-by-Side-Ansicht mit animierten Drop-Zonen „Hier ablegen"); Chips per ✕ entfernen; Menüpunkt „+ Benutzer" mit eigenem Anlegen-Dialog |
| 🛡 Validierungsregeln | Keine unlogischen/gefährlichen Kombinationen: Self-Lockout-Schutz, min. ein Auth-Faktor, letzter Admin, Login-Bremse (10 Fehler → 60 s), Live-Formularvalidierung |
| ⌨ Tastaturbedienung | Vollständig tastaturbedienbar: F1, /, Esc, Alt+N/G, ↑/↓+Enter, Strg+E, Entf, Alt+1…9, Strg+Bild↑/↓ |

## Benutzer, Login & Zwei-Faktor-Authentifizierung

Beim ersten Start (noch kein Benutzer in `data/auth.json`) wird automatisch der
Standardnutzer **`admin` / `password`** in der Admin-Gruppe „Administratoren" angelegt.
**Die App ist ohne Anmeldung nicht nutzbar.** Beim ersten Login mit dem Standardpasswort
erzwingt die App einen **Passwortwechsel**; bis dahin sind alle anderen Funktionen gesperrt.
Das gilt auch für bestehende Installationen, in denen ein Benutzer noch `password` verwendet.
Ist beim ersten Start `SSHPILOT_TOKEN` gesetzt, wird dessen Wert statt `password` als
Startpasswort für `admin` verwendet (dann ohne erzwungenen Wechsel).

Unter **🛡 Sicherheit → Benutzer** legen Sie weitere Benutzer und Gruppen an
(persistiert in `data/auth.json`, 0600):

- **Benutzergruppen** mit **Admin-Flag**: Nur Mitglieder von Admin-Gruppen verwalten
  Benutzer, Gruppen und LDAP. Der letzte aktive Admin ist gegen Entfernung geschützt.
- **Lokale Anmeldung** mit Benutzername + Passwort (PBKDF2-HMAC-SHA256, 100.000 Runden).
- **TOTP-2FA** (RFC 6238, QR-Code-Setup): Mit Passwort **und** TOTP gilt klassische
  2FA (beides erforderlich).
- **Passwort-Alternative:** Nach Aktivierung von TOTP kann das Passwort pro Benutzer
  entfernt werden (Button „Nur 2FA") – Login dann **nur mit dem Einmalcode**.
- **LDAP / Active Directory** (falls konfiguriert): Anmeldung via LDAP-Bind mit
  Auto-Provisionierung und Gruppen-Mapping. Lokale Anmeldung bleibt parallel möglich.
- Admins setzen Passwörter zurück (beendet die Sessions des Benutzers und vernichtet
  seinen Tresor), deaktivieren Benutzer und setzen deren 2FA zurück.
- Sessions laufen nach 7 Tagen ab.
- **Standardpasswort `password`** ist als neues Passwort nicht erlaubt.
- **Login-Bremse:** nach 10 Fehlversuchen ist der Benutzername 60 s gesperrt, zusätzlich 20 Fehlversuche pro Client-IP.

### LDAP / Active Directory

Unter **🛡 Sicherheit → LDAP / Active Directory** (Admin) konfigurierbar:
Server + Port (LDAPS möglich), Bind-DN-Vorlage (z. B. `DOMAIN\{username}` oder
`cn={username},ou=users,dc=firma,dc=de`), Base-DN und Benutzerfilter,
optionales Dienstkonto für die Gruppensuche (empfohlen – viele Verzeichnisse
lassen Benutzer keine fremden Einträge lesen), **Auto-Provisionierung** mit
Standardgruppen und **Gruppen-Mapping** (LDAP-DN-Teilstring → lokale Gruppe).
Funktioniert mit Active Directory, Entra ID (Secure LDAP) und OpenLDAP.
Lokale TOTP-2FA lässt sich zusätzlich aktivieren. Ein Test-Button prüft Bind
und Gruppensuche.

### Rechteverwaltung auf die Verbindungsliste

Admins können pro Verbindung die sichtbaren **Benutzergruppen** wählen
(leer = alle). Nicht-Admins sehen nur Verbindungen, für die sie berechtigt sind –
serverseitig in allen Endpunkten (Liste, Zugriff, Terminal, SFTP, Desktop,
Weiterleitungen) durchgesetzt; nicht sichtbare Verbindungen liefern 404.

### Verschlüsselter Credential-Tresor (pro Benutzer)

- Jede Verbindung hat einen **Besitzer** (der Ersteller). Nur er sieht und ändert
  ihre Zugangsdaten – auch Admins können sie nicht lesen (🔒-Icon in der Liste).
- Passwörter und Schlüssel-Passphrasen liegen **nicht** in `store.json`, sondern in
  `data/vaults/<benutzer>.json`, verschlüsselt mit **AES-256-GCM** (AAD = Verbindungs-ID).
- Der Schlüssel wird per **PBKDF2-HMAC-SHA256 (100.000 Runden)** aus dem
  Benutzerpasswort abgeleitet und liegt **nur im RAM der aktiven Session** –
  er wird niemals gespeichert. Nach App-Neustart entsperrt der Benutzer den
  Tresor einmalig mit seinem Passwort (Unlock-Dialog).
- **Passwortänderung** verschlüsselt den Tresor atomar mit dem neuen Schlüssel.
- **Admin-Passwort-Reset** und **Benutzer löschen** vernichten den Tresor des
  Benutzers unwiderruflich (by design – ohne Passwort ist nichts wiederherstellbar).
- TOTP-only-Benutzer: Schlüsselableitung aus dem TOTP-Secret.
- Ältere geteilte Verbindungen (ohne Besitzer) behalten das bisherige Verhalten.

## Browser-Kompatibilität

Geprüft mit Chromium (Lighthouse: Accessibility 0.95, Best Practices 1.0) sowie
statischer Analyse der verwendeten Web-APIs:

| Browser | Linux | Windows | macOS | Mindestversion |
|---|---|---|---|---|
| Chrome / Chromium / Edge | ✅ | ✅ | ✅ | ≥ 90 |
| Firefox | ✅ | ✅ | ✅ | ≥ 88 |
| Safari | – | – | ✅ | ≥ 15 (für `createImageBitmap`; Vollbild ab 16.4, ältere via Fallback) |

Die UI nutzt ausschließlich breit unterstützte Standards (ES2020, Flexbox/Grid,
ResizeObserver, WebSocket, Canvas). Unsichere APIs wie `navigator.clipboard`
besitzen Fallbacks (Prompt-Dialog), Safari-spezifische Fälle (Fullscreen-Präfix)
sind abgedeckt. Hinweis: Clipboard-API erfordert sicheren Kontext (HTTPS oder localhost).

### Remote Desktop im Detail

RDP und VNC nutzen denselben Transport: Der Server rendert den Desktop und sendet
JPEG-Kacheln über WebSocket an den Browser (Canvas), Eingaben (Maus, Tastatur,
Mausrad, Zwischenablage) gehen als JSON-Nachrichten zurück. Druckbare Zeichen
werden layout-sicher als Unicode-Text übertragen, Tastenkombinationen als
Scancodes (RDP) bzw. Keysyms (VNC).

- **RDP** ([IronRDP](https://github.com/Devolutions/IronRDP), Devolutions):
  NLA/CredSSP mit Benutzername/Passwort (+ optionale Domäne), TLS mit
  RDP-üblicher Zertifikatsbehandlung, wählbare Auflösung, Fast-Path-Eingaben.
- **VNC** (eigene RFB-Implementierung): Security None/VNC-Auth (DES),
  Encodings Raw/CopyRect/DesktopSize, Clipboard in beide Richtungen.

## Schnellstart (Docker)

```bash
docker build -t sshpilot-web .
docker run -d --name sshpilot \
  -p 8080:8080 \
  -v sshpilot-data:/data \
  sshpilot-web
```

Oberfläche: <https://localhost:8080> – Anmeldung mit **`admin` / `password`**
(danach sofort ändern). Beim ersten Aufruf zeigt der Browser eine Warnung zum
selbstsignierten Zertifikat, die einmalig bestätigt werden muss.

Mit eigenem Zertifikat (z. B. von der internen CA):

```bash
docker run -d --name sshpilot \
  -p 8080:8080 \
  -v sshpilot-data:/data \
  -v /pfad/zu/certs:/certs:ro \
  -e TLS_CERT=/certs/server.crt \
  -e TLS_KEY=/certs/server.key \
  sshpilot-web
```

Mit `-e TLS_MODE=both -p 8080:8080 -p 8443:8443` ist die Oberfläche zusätzlich
per HTTP auf Port 8080 erreichbar (HTTPS dann auf 8443), mit `TLS_MODE=off` nur
unverschlüsselt per HTTP – das ist nur hinter einem TLS-terminierenden Reverse-Proxy
sinnvoll, da Passwörter sonst im Klartext übertragen werden.

## .app-Datei für den NETGEAR Align Controller

Der Align Controller (GB406) ist eine Ubuntu/Docker-Appliance; Apps werden als
Docker-Images verteilt. Das mitgelieferte Skript erzeugt die `.app`-Datei
(ein gzip-komprimierter `docker save`-Tarball des Images):

```bash
./build-app.sh
# → dist/sshpilot-web-<version>.app
```

Diese Datei auf dem Controller in der App-Verwaltung hochladen – oder auf jedem
Docker-Host manuell laden:

```bash
docker load -i dist/sshpilot-web-1.11.0.app
docker run -d --name sshpilot -p 8080:8080 -v sshpilot-data:/data sshpilot-web:1.11.0
```

Danach ist die Oberfläche unter `https://<controller-ip>:8080` erreichbar.

`app.json` enthält App-Metadaten (Ports, Volume, Umgebungsvariablen inkl. `TLS_*`) und kann an
das finale Paketformat des Controllers angepasst werden, sobald NETGEAR dieses
für Drittanbieter-Apps veröffentlicht.

## Konfiguration

| Umgebungsvariable | Standard | Bedeutung |
|---|---|---|
| `PORT` | `8080` | Port der Weboberfläche (HTTPS oder HTTP bei `off`/`both`) |
| `TLS_MODE` | `https` | `https` (nur HTTPS), `both` (HTTP auf `PORT` + HTTPS auf `TLS_PORT`), `off` (nur HTTP) |
| `TLS_PORT` | `8443` | HTTPS-Port im Modus `both` |
| `HTTPS_REDIRECT` | `on` | `http://`-Aufrufe auf dem HTTPS-Port automatisch per 301 auf `https://` umleiten (`off` = abschalten) |
| `TLS_CERT` | *(leer)* | Pfad zur PEM-Zertifikatsdatei (eigenes Zertifikat) |
| `TLS_KEY` | *(leer)* | Pfad zum PEM-Privatschlüssel |
| `DATA_DIR` | `/data` (lokal: `./data`) | Datenverzeichnis (Volume einhängen!) |
| `SSHPILOT_TOKEN` | *(leer)* | Legacy: Startpasswort des Benutzers `admin`; wird nur übernommen, solange noch kein Benutzer existiert. Kein API-/Bearer-Token |
| `SFTP_SERVER` | `off` | `on` = SFTP-Server (SSH) für Firmware-Download aktivieren: Auth mit App-Benutzer/SSH-Keys, Read-only-Jail auf das Repository, Host-Key in `data/ssh_host_ed25519` |
| `SFTP_SERVER_PORT` | `2222` | TCP-Port des SFTP-Servers |
| `TFTP_SERVER` | `off` | `on` = TFTP-Server für Firmware-Download (read-only) aktivieren |
| `TFTP_SERVER_PORT` | `1069` | UDP-Port des TFTP-Servers (69 erfordert Root/CAP_NET_BIND_SERVICE) |
| `TFTP_ALLOW` | `192.168.0.0/16,10.0.0.0/8,172.16.0.0/12` | Kommagetrennte CIDR-Allowlist für TFTP-Clients |
| `AUDIT_RETENTION_DAYS` | `90` | Tage, nach denen Audit-Ereignisse automatisch gelöscht werden (0 = deaktiviert; DSGVO-Speicherbegrenzung) |
| `SIEM_MODE` | `off` | SIEM-Export: `syslog_udp` (Wazuh/Syslog UDP 514), `syslog_tcp`, `webhook` (HTTP POST JSON) |
| `SIEM_TARGET` | `127.0.0.1:514` | Ziel des SIEM-Exports (Host:Port für Syslog, URL für Webhook) |
| `WEB_ALLOW` | *(leer = alle)* | Optionale CIDR-Allowlist für die Web-UI (z. B. `192.168.1.0/24,10.0.0.0/8` oder einzelne IP `192.168.1.10`) |
| `WEB_LISTEN_ADDRS` | `0.0.0.0` | Adressliste für die Web-UI (kommagetrennte IPs, z. B. `192.168.1.10,192.168.50.20` = nur diese LANs; nicht vorhandene Adressen werden mit Warnung übersprungen) |
| `SFTP_LISTEN_ADDR` | `0.0.0.0` | Adressliste für den SFTP-Server (wie WEB_LISTEN_ADDRS) |
| `TFTP_LISTEN_ADDR` | `0.0.0.0` | Adressliste für den TFTP-Server (wie WEB_LISTEN_ADDRS) |
| `PUBLIC_HOSTS` | *(leer)* | IPs, die im Firmware-Dialog als Download-Adressen angezeigt werden (z. B. Controller-IPs im Docker-Bridge-Modus). Leer = automatisch aus den Schnittstellen |
| `RUST_LOG` | `info` | Log-Level |

**HTTPS:** Ohne `TLS_CERT`/`TLS_KEY` erzeugt die App beim ersten Start ein
selbstsigniertes Zertifikat in `data/tls/` (wiederverwendet). Der Browser zeigt
dabei erwartungsgemäß eine Zertifikatswarnung (einmalig bestätigen oder eigene
Zertifikate verwenden). Terminals und Desktops nutzen **WSS** (wss://).
Wer versehentlich `http://` aufruft, wird auf demselben Port automatisch auf
`https://` umgeleitet.

Im Volume `/data` liegen:

| Pfad | Inhalt |
|---|---|
| `store.json` | Verbindungen, Gruppen, Schlüsselregister (0600) – **ohne** Passwörter von Verbindungen mit Besitzer |
| `vaults/<benutzer>.json` | Verschlüsselter Tresor pro Benutzer (AES-256-GCM, 0600) |
| `auth.json` | Benutzer, Gruppen, Sessions, LDAP-Konfiguration (0600) |
| `keys/` | Private SSH-Schlüssel (0600) |
| `known_hosts` | Host-Keys (Trust-On-First-Use) |
| `tls/` | Selbstsigniertes Zertifikat + Schlüssel (falls kein `TLS_CERT`/`TLS_KEY`) |
| `archives/` | Serverseitige JSON-Archive |
| `audit.jsonl` | Audit-Log (JSON-Lines, Rotation bei ~5 MB mit einer Sicherung) |

> ⚠️ **Hinweis:** Zugangsdaten (Passwörter, Schlüssel-Passphrasen) liegen
> verschlüsselt im Tresor des Besitzers, nicht in `store.json`. Ausnahme sind
> ältere Verbindungen ohne Besitzer (vor Einführung des Tresors angelegt): deren
> Zugangsdaten stehen weiterhin im Klartext in `store.json` – diese Verbindungen
> am besten neu anlegen. Private Schlüssel in `keys/` liegen unverschlüsselt
> (bzw. nur durch ihre eigene Passphrase geschützt) – das Volume entsprechend
> schützen. Das Standardpasswort `admin`/`password` muss beim ersten Login geändert werden (erzwungen).

## Lokale Entwicklung

Voraussetzungen: Rust ≥ 1.75, `libssh2-1-dev`, `pkg-config`, `libssl-dev` (Debian/Ubuntu).

```bash
cargo run                    # startet auf https://localhost:8080, Daten in ./data
TLS_MODE=off cargo run       # ohne TLS auf http://localhost:8080
cargo check                  # schneller Compile-Check
cargo test --locked          # Unit-Tests (Auth, Tresor)
```

Für manuelle End-to-End-Tests gibt es in `test/` eine docker-compose-Umgebung
mit OpenSSH-Server, Nginx, TigerVNC und xrdp.

Das Frontend liegt in `static/` (Vanilla-JS, xterm.js ist in `static/vendor/`
eingebettet, MIT-Lizenz) und wird zur Compile-Zeit ins Binary eingebettet.

## Architektur

```
src/
├── main.rs        – HTTP(S)-Server (axum, axum-server/Rustls), TLS-Modi, selbstsigniertes Zertifikat, statische Dateien, Auth-Middleware
├── auth.rs        – Benutzer/Gruppen, PBKDF2-Passwort, TOTP (RFC 6238), LDAP, Sessions (data/auth.json)
├── vault.rs       – Credential-Tresor pro Benutzer (AES-256-GCM, data/vaults/)
├── api.rs         – REST-API: Gruppen, Verbindungen, Schlüssel, Auth, Import/Export, Archive, Tests
├── terminal.rs    – WebSocket ↔ SSH-PTY-Bridge (libssh2, nicht-blockierend)
├── telnet.rs      – WebSocket ↔ Telnet-Bridge (rohes TCP, IAC-Filter, Expect-Login)
├── ws_desktop.rs  – WebSocket ↔ Remote-Desktop-Bridge (RDP/VNC, gemeinsamer Kanal)
├── desktop.rs     – Kachel-Protokoll (JPEG-Tiles), Eingabe-Modell, Dirty-Region
├── rdp.rs         – RDP-Client (IronRDP, Tokio-Task, NLA/CredSSP+TLS, Fast-Path-Input)
├── vnc.rs         – VNC-Client (eigene RFB-3.8-Implementierung, eigener Thread)
├── sftp_ops.rs    – SFTP-Endpunkte (Liste, Up-/Download, mkdir, rename, delete)
├── forward.rs     – Port-Weiterleitungen: -L, -R und -D (SOCKS5), Autostart
├── ssh_client.rs  – Session-Aufbau, Host-Key-TOFU, ssh-copy-id
├── models.rs      – Datenmodell (serde, JSON-Persistenz, Protokoll ssh/telnet/rdp/vnc)
└── state.rs       – AppState, Speicherung in data/store.json

static/
├── i18n.js        – Übersetzungen de/en/fr, Spracherkennung (navigator.language)
├── app.js         – UI-Logik (Tabs, Editor, SFTP, Schlüssel, Archiv, Sicherheit, Login)
├── desktop.js     – Remote-Desktop-Canvas (Kacheln, Maus/Tastatur)
├── solo.html/.js  – Einzel-Terminal im eigenen Browser-Tab
├── icon.svg       – App-Logo (Vektor) + PNG-Varianten
└── vendor/        – xterm.js, qrcode-generator (beide MIT), lucide.LICENSE (ISC)
```

SSH-Funktionen nutzen [libssh2](https://libssh2.org) über das `ssh2`-Crate
(blockierende Aufrufe laufen in eigenen Threads / `spawn_blocking`).
RDP läuft als Tokio-Task über IronRDP (async), VNC in einem eigenen Thread.
Beide senden JPEG-Kacheln (~15 fps, Dirty-Region-Zusammenfassung) an den Browser.

## Drittanbieter-Komponenten

| Komponente | Lizenz |
|---|---|
| [xterm.js](https://xtermjs.org) (+ Fit- und Search-Addon) | MIT |
| [libssh2](https://libssh2.org) | BSD-3-Clause |
| [IronRDP](https://github.com/Devolutions/IronRDP) (Devolutions) | MIT/Apache-2.0 |
| [axum](https://github.com/tokio-rs/axum), [tokio](https://tokio.rs) | MIT |
| [ssh2-rs](https://github.com/alexcrichton/ssh2-rs) | MIT/Apache-2.0 |
| [ssh-key](https://github.com/RustCrypto/SSH), des, hmac, sha1, sha2 (RustCrypto) | MIT/Apache-2.0 |
| [qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator) | MIT |
| [Lucide](https://lucide.dev) Icons (`static/icons.js`, eingebettet) | ISC |
| jpeg-encoder | MIT/Apache-2.0 |
| aes-gcm (RustCrypto) | MIT/Apache-2.0 |
| [rustls](https://github.com/rustls/rustls), axum-server, rcgen | MIT/Apache-2.0/ISC |
| ldap3 | MIT/Apache-2.0 |
| Weitere Crates: siehe `Cargo.lock` | MIT/Apache-2.0/BSD |

## Datenschutz, Sicherheit & Compliance (NIS2 / DSGVO)

**Verarbeitete Daten:** Benutzernamen, ggf. E-Mail (OIDC), IP-Adressen (Audit-Log,
Login-Bremse), Verbindungsmetadaten, Snippets, TOTP-Secrets, SSH-Schlüssel und
gespeicherte Zugangsdaten (letztere ausschließlich verschlüsselt in den Tresoren).

**Maßnahmen:**
- **Speicherbegrenzung:** Audit-Ereignisse werden nach `AUDIT_RETENTION_DAYS`
  (Default 90 Tage) automatisch gelöscht (stündlicher Job + beim Start).
- **Löschung (Art. 17):** Beim Löschen eines Benutzers werden dessen Audit-Einträge
  pseudonymisiert (Username durch SHA-256-Hash ersetzt, IP-Adressen entfernt);
  die persönliche Vault wird unwiderruflich vernichtet.
- **Auskunft (Art. 15/20):** `GET /api/user-export` liefert Account, sichtbare
  Verbindungen/Snippets/Schlüssel (nur öffentliche Metadaten, keine Passwörter
  oder privaten Schlüssel) und die eigenen Audit-Ereignisse als JSON.
- **Verschlüsselte Backups:** Archive können mit Passphrase erstellt werden
  (AES-256-GCM, PBKDF2). Restore/Import verlangt dieselbe Passphrase.
  Externe Backups bitte verschlüsselt und getrennt aufbewahren.
- **Meldeweg:** `SECURITY.md` und `/.well-known/security.txt` (RFC 9116).
- **SIEM/Alerting:** Audit-Ereignisse können per Syslog (UDP/TCP) oder Webhook an
  Wazuh bzw. andere SIEMs exportiert werden (`SIEM_MODE`/`SIEM_TARGET`),
  inkl. Severity-Warnung bei Login-Fehlern mit Client-IP.
- **IP-Allowlist:** Die Web-UI kann auf feste CIDR-Netze beschränkt werden
  (`WEB_ALLOW`), zusätzlich zur Anmeldung.
- Selbst gehostet: keine Drittlandübermittlung (bei OIDC/Cloud-Hosting ggf.
  zusätzlich prüfen). Auftragsverarbeitung (Art. 28) bei Dritthosting beachten.

## Danksagung

Inspiriert von **SSH Pilot** von [mfat](https://github.com/mfat/sshpilot) – ein
hervorragender GTK-basierter SSH-Client. Dieses Projekt ist eine unabhängige
Neuimplementierung für den Headless-/Container-Einsatz und steht wie das
Original unter der GPL-3.0.
