# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> SSH Pilot Web

Ein webbasierter **SSH-, Telnet-, RDP- & VNC-Client und Verbindungsmanager in Rust** – funktional
angelehnt an [SSH Pilot](https://github.com/mfat/sshpilot) (GPL-3.0), aber als
vollständige Neuentwicklung mit Web-Oberfläche, die als **Docker-Image** läuft und
als `.app`-Datei auf dem **NETGEAR Align Controller (GB406)** installiert werden kann.

**Lizenz:** [GPL-3.0-or-later](LICENSE) – bewusst dieselbe Open-Source-Lizenz wie das Original.

## Funktionen (angelehnt an SSH Pilot)

| Funktion | Beschreibung |
|---|---|
| 🗂 Verbindungsmanager | Verbindungen mit Gruppen, Farben, Notizen; CRUD über Web-UI |
| 🖥 Web-Terminal | Tabs mit echtem SSH-Terminal (xterm.js), Resize-fähig, mehrere Sitzungen parallel; kompatibel mit OpenSSH und Dropbear (Embedded-Linux/AV), Passwort- und Ed25519/RSA-Key-Auth |
| 📟 Telnet-Terminal | Rohes TCP mit IAC-Filter und automatischem Expect-Login (`login:`/`password:`). **Warnung vor Verbindungsaufbau und rotes Banner im Tab: Verbindung und Passwort werden im Klartext übertragen!** |
| 🪟 RDP-Remote-Desktop | Volle RDP-Sessions (IronRDP, NLA/CredSSP + TLS) im Browser-Tab: Maus, Tastatur, Strg+Alt+Entf, Vollbild |
| 🖼 VNC-Remote-Desktop | Eigene RFB-3.8-Implementierung (Raw/CopyRect/DesktopSize, VNC-Auth per DES, Clipboard, Server-Resize) |
| 📁 SFTP-Dateimanager | Browsen, Up-/Download, Umbenennen, Löschen, Ordner anlegen |
| 🔑 Schlüsselverwaltung | Ed25519/RSA-Schlüssel erzeugen, importieren, Public Keys kopieren |
| 📤 ssh-copy-id | Öffentlichen Schlüssel per Klick in `authorized_keys` des Servers installieren |
| ↪ Port-Weiterleitung | Lokal (`-L`), Remote (`-R`) und Dynamisch (`-D`, SOCKS5) mit Autostart |
| ⤓ SSH-Config-Import | Importiert `Host`-Blöcke aus einer eingefügten `~/.ssh/config` |
| 🗄 Export & Archiv | JSON-Export (mit/ohne Zugangsdaten), serverseitige Archive in `data/archives/`, Merge-/Replace-Wiederherstellung |
| 🛡 Host-Key-Prüfung | Trust-On-First-Use gegen `data/known_hosts`, Mismatch-Warnung |
| 🔐 Login & 2FA | Passwort-Login (PBKDF2-HMAC-SHA256, 7-Tage-Sessions) und/oder TOTP-Einmalcodes (RFC 6238, auch als Passwort-Alternative), QR-Code-Setup |
| 🌐 Mehrsprachig | Deutsch, Englisch, Französisch – automatisch nach OS-/Browser-Sprache, Fallback Englisch |
| 🎨 Eigenes Icon | Vektor-Logo (Steuerrad + Terminal-Prompt) als SVG/PNG |
| ⬅ Anpassbare Sidebar | Breite per Ziehen ändern, ausblendbar (☰), links/rechts andockbar (⇄), Filter – Einstellungen bleiben erhalten |
| ❓ Bedienungsanleitung | Integrierte Anleitung (dreisprachig) per **F1** oder Hilfe-Button |
| 🌗 Farbschema | Hell/Dunkel nach OS-Einstellung (`prefers-color-scheme`), alternativ Tageszeit-Modus (hell 7–19 Uhr, dunkel sonst) oder manuell – inkl. Terminal-Theme |
| 👥 Benutzer & Gruppen | Mehrbenutzerbetrieb mit Benutzergruppen und Admin-Flag, Deaktivierung, Passwort-/2FA-Reset durch Admins, Schutz des letzten Admins |
| 🔐 Verschlüsselter Tresor | Zugangsdaten pro Benutzer mit **AES-256-GCM** verschlüsselt, Schlüssel aus dem Benutzerpasswort (PBKDF2-HMAC-SHA256) – nur im RAM der Session, niemals auf Platte; nur der Besitzer sieht/ändert seine Credentials |
| 🔒 HTTPS & WSS | Die UI läuft standardmäßig verschlüsselt (Rustls). Selbstsigniertes Zertifikat beim ersten Start (data/tls/) oder eigenes via `TLS_CERT`/`TLS_KEY`. Modi: `https`, `both` (HTTP+HTTPS), `off` |
| 🏢 LDAP / Active Directory | Anmeldung via LDAP(S)-Bind (AD, Entra ID Secure LDAP, OpenLDAP), Auto-Provisionierung, Gruppen-Mapping (memberOf → lokale Gruppen), Dienstkonto für Gruppensuche |
| 🎯 Rechte pro Verbindung | Verbindungen sind pro Benutzergruppe freigebbar – Benutzer sehen nur ihre erlaubten Einträge (serverseitig durchgesetzt) |
| 🖱 Drag & Drop | Benutzer am ⠿-Griff auf Gruppen ziehen (Side-by-Side-Ansicht mit animierten Drop-Zonen „Hier ablegen"); Chips per ✕ entfernen; Menüpunkt „+ Benutzer" mit eigenem Anlegen-Dialog |
| 🛡 Validierungsregeln | Keine unlogischen/gefährlichen Kombinationen: Self-Lockout-Schutz, min. ein Auth-Faktor, letzter Admin, Login-Bremse (10 Fehler → 60 s), Live-Formularvalidierung |
| ⌨ Tastaturbedienung | Vollständig tastaturbedienbar: F1, /, Esc, Alt+N/G, ↑/↓+Enter, Strg+E, Entf, Alt+1…9, Strg+Bild↑/↓ |

## Benutzer, Login & Zwei-Faktor-Authentifizierung

Beim ersten Start wird automatisch der Standardnutzer **`admin` / `password`** angelegt.
**Die App ist ohne Anmeldung nicht nutzbar.** Beim ersten Login mit dem Standardpasswort
erzwingt die App einen **Passwortwechsel**; bis dahin sind alle anderen Funktionen gesperrt.
Das gilt auch für bestehende Installationen, in denen ein Benutzer noch `password` verwendet.
Unter **🛡 Sicherheit → Benutzer** legen Sie weitere Benutzer und Gruppen an
(persistiert in `data/auth.json`, 0600):

- **Lokale Anmeldung** mit Benutzername + Passwort (PBKDF2-HMAC-SHA256).
- **Alternative 2FA**: Nach Aktivierung von TOTP kann das Passwort pro Benutzer
  entfernt werden (Button „Nur 2FA") – Login dann **nur mit dem Einmalcode**.
- **LDAP / Active Directory** (falls konfiguriert): Anmeldung via LDAP-Bind mit
  Auto-Provisionierung und Gruppen-Mapping. **Lokale Anmeldung bleibt parallel möglich.**
- **Login-Bremse:** nach 10 Fehlversuchen ist der Benutzername 60 s gesperrt.
- **Standardnutzer `admin` / `password`:** wird bei jedem Start ohne vorhandene
  Benutzer erneut angelegt (nur zur Ersteinrichtung gedacht) und muss sein Passwort
  beim ersten Login ändern. `password` ist als neues Passwort nicht erlaubt.

- **Benutzergruppen** mit **Admin-Flag**: Nur Mitglieder von Admin-Gruppen verwalten
  Benutzer und Gruppen. Der letzte aktive Admin ist gegen Entfernung geschützt.
- Jeder Benutzer meldet sich mit **Benutzername + Passwort** an (PBKDF2-HMAC-SHA256)
  und kann optional **TOTP-2FA** (RFC 6238, QR-Code-Setup) aktivieren.
- **Passwort-Alternative:** Benutzer ohne gesetztes Passwort melden sich allein mit
  dem Einmalcode an; mit beidem konfiguriert gilt klassische 2FA (beides erforderlich).
- Admins setzen Passwörter zurück (beendet dessen Sessions), deaktivieren Benutzer
  und setzen deren 2FA zurück.
- Sessions laufen nach 7 Tagen ab. Ein gesetztes `SSHPILOT_TOKEN` wird beim ersten
  Start als Passwort des Benutzers `admin` migriert.
- **Login-Bremse:** nach 10 Fehlversuchen ist der Benutzername 60 s gesperrt.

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
  -e SSHPILOT_TOKEN='geheim-waehlen' \
  sshpilot-web
```

Oberfläche: <http://localhost:8080>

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
docker load -i dist/sshpilot-web-1.0.0.app
docker run -d --name sshpilot -p 8080:8080 -v sshpilot-data:/data sshpilot-web:1.0.0
```

`app.json` enthält App-Metadaten (Port, Volume, Umgebungsvariablen) und kann an
das finale Paketformat des Controllers angepasst werden, sobald NETGEAR dieses
für Drittanbieter-Apps veröffentlicht.

## Konfiguration

| Umgebungsvariable | Standard | Bedeutung |
|---|---|---|
| `PORT` | `8080` | Port der Weboberfläche (HTTPS oder HTTP bei `off`/`both`) |
| `TLS_MODE` | `https` | `https` (nur HTTPS), `both` (HTTP auf `PORT` + HTTPS auf `TLS_PORT`), `off` (nur HTTP) |
| `TLS_PORT` | `8443` | HTTPS-Port im Modus `both` |
| `TLS_CERT` | *(leer)* | Pfad zur PEM-Zertifikatsdatei (eigenes Zertifikat) |
| `TLS_KEY` | *(leer)* | Pfad zum PEM-Privatschlüssel |
| `DATA_DIR` | `/data` | Datenverzeichnis (Volume einhängen!) |
| `SSHPILOT_TOKEN` | *(leer)* | Legacy: wird beim ersten Start als Login-Passwort migriert |
| `RUST_LOG` | `info` | Log-Level |

**HTTPS:** Ohne `TLS_CERT`/`TLS_KEY` erzeugt die App beim ersten Start ein
selbstsigniertes Zertifikat in `data/tls/` (wiederverwendet). Der Browser zeigt
dabei erwartungsgemäß eine Zertifikatswarnung (einmalig bestätigen oder eigene
Zertifikate verwenden). Terminals und Desktops nutzen **WSS** (wss://).

Im Volume `/data` liegen: `store.json` (Verbindungen/Gruppen/Schlüsselregister,
0600), `keys/` (private Schlüssel, 0600), `known_hosts` (Host-Keys, TOFU),
`auth.json` (Login-Konfiguration, 0600), `archives/` (JSON-Archive).

> ⚠️ **Hinweis:** Im Modus `none` ist die Oberfläche ungeschützt – unter
> **Sicherheit** ein Passwort und/oder TOTP einrichten. Passwörter werden in
> `store.json` gespeichert; das Volume entsprechend schützen.

## Lokale Entwicklung

Voraussetzungen: Rust ≥ 1.75, `libssh2-1-dev`, `pkg-config`, `libssl-dev` (Debian/Ubuntu).

```bash
cargo run            # startet auf http://localhost:8080, Daten in ./data
cargo check          # schneller Compile-Check
```

Das Frontend liegt in `static/` (Vanilla-JS, xterm.js ist in `static/vendor/`
eingebettet, MIT-Lizenz) und wird zur Compile-Zeit ins Binary eingebettet.

## Architektur

```
src/
├── main.rs        – HTTP-Server (axum), statische Dateien, Auth-Middleware
├── auth.rs        – Login: PBKDF2-Passwort, TOTP (RFC 6238), Sessions (data/auth.json)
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
├── models.rs      – Datenmodell (serde, JSON-Persistenz, Protokoll ssh/rdp/vnc)
└── state.rs       – AppState, Speicherung in data/store.json

static/
├── i18n.js        – Übersetzungen de/en/fr, Spracherkennung (navigator.language)
├── app.js         – UI-Logik (Tabs, Editor, SFTP, Schlüssel, Archiv, Sicherheit, Login)
├── desktop.js     – Remote-Desktop-Canvas (Kacheln, Maus/Tastatur)
├── icon.svg       – App-Logo (Vektor) + PNG-Varianten
└── vendor/        – xterm.js, qrcode-generator (beide MIT)
```

SSH-Funktionen nutzen [libssh2](https://libssh2.org) über das `ssh2`-Crate
(blockierende Aufrufe laufen in eigenen Threads / `spawn_blocking`).
RDP läuft als Tokio-Task über IronRDP (async), VNC in einem eigenen Thread.
Beide senden JPEG-Kacheln (~15 fps, Dirty-Region-Zusammenfassung) an den Browser.

## Drittanbieter-Komponenten

| Komponente | Lizenz |
|---|---|
| [xterm.js](https://xtermjs.org) (+ Fit-Addon) | MIT |
| [libssh2](https://libssh2.org) | BSD-3-Clause |
| [IronRDP](https://github.com/Devolutions/IronRDP) (Devolutions) | MIT/Apache-2.0 |
| [axum](https://github.com/tokio-rs/axum), [tokio](https://tokio.rs) | MIT |
| [ssh2-rs](https://github.com/alexcrichton/ssh2-rs) | MIT/Apache-2.0 |
| [ssh-key](https://github.com/RustCrypto/SSH), des, hmac, sha1, sha2 (RustCrypto) | MIT/Apache-2.0 |
| [qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator) | MIT |
| jpeg-encoder | MIT/Apache-2.0 |
| Weitere Crates: siehe `Cargo.lock` | MIT/Apache-2.0/BSD |

## Danksagung

Inspiriert von **SSH Pilot** von [mfat](https://github.com/mfat/sshpilot) – ein
hervorragender GTK-basierter SSH-Client. Dieses Projekt ist eine unabhängige
Neuimplementierung für den Headless-/Container-Einsatz und steht wie das
Original unter der GPL-3.0.
