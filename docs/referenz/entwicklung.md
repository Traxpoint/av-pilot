# Entwicklung und Architektur


Voraussetzungen: Rust (aktuelle stabile Version), `libssh2-1-dev`, `pkg-config`, `libssl-dev`.

```bash
cargo run                    # https://localhost:8080, Daten in ./data
TLS_MODE=off cargo run       # ohne TLS: http://localhost:8080
cargo test                   # Unit-Tests
```

Ohne lokale Rust-Installation im Container:

```bash
docker run --rm -v $PWD:/app -w /app rust:1-bookworm cargo test
```

Automatisierte Tests aller Stufen startet `test/run.sh`; Beschreibung und Testkatalog: [docs/tests](../tests/README.md).

Für manuelle End-to-End-Tests gibt es in `test/` eine docker-compose-Umgebung mit OpenSSH, Nginx, TigerVNC und xrdp.

## Architektur

```
src/
├── main.rs            HTTP(S)-Server (axum, Rustls), TLS-Modi, Listener, Middleware, statische Dateien
├── https_redirect.rs  HTTP→HTTPS-Umleitung auf demselben Port
├── api.rs             REST-API
├── auth.rs            Benutzer, Gruppen, Passwörter, TOTP, LDAP, Sitzungen
├── oidc.rs            Single Sign-On (OIDC, PKCE, JWKS)
├── vault.rs           Tresor pro Benutzer und Team-Tresor (AES-256-GCM)
├── audit.rs           Audit-Log, Aufbewahrung, Pseudonymisierung
├── siem.rs            Export an Syslog/Webhook
├── terminal.rs        WebSocket ↔ SSH-Terminal (libssh2)
├── telnet.rs          WebSocket ↔ Telnet
├── ws_desktop.rs      WebSocket ↔ Remote-Desktop (RDP/VNC)
├── desktop.rs         Kachel-Protokoll (JPEG), Eingabe-Modell
├── rdp.rs             RDP-Client (IronRDP)
├── vnc.rs             VNC-Client (RFB 3.8)
├── sftp_ops.rs        SFTP-Dateimanager
├── forward.rs         Port-Weiterleitungen (-L, -R, -D)
├── ssh_client.rs      Verbindungsaufbau, Bastion, Host-Keys, ssh-copy-id
├── discovery.rs       Netzwerk-Scan
├── snmp.rs            SNMP v1/v2c/v3 (BER, USM, Traps)
├── av.rs              AV-Erkennung (mDNS, SAP, QDP, OUI)
├── devices.rs         Geräte-Inventar, Polling, Trap-Empfänger
├── monitoring.rs      Monitoring-Datenbank (SQLite): Verlauf, Verdichtung, Aufbewahrung, Wartung
├── tftp.rs            TFTP-Server (Firmware)
├── sftp_server.rs     SFTP-Server (Firmware, russh)
├── netif.rs           Netzwerkschnittstellen
├── models.rs          Datenmodell
└── state.rs           Anwendungszustand, store.json

static/                Frontend (Vanilla-JS), zur Compile-Zeit ins Binary eingebettet
├── index.html, app.js, style.css
├── i18n.js            Übersetzungen (11 Sprachen) und eingebaute Anleitung
├── icons.js           Lucide-Icons (eingebettet)
├── desktop.js         Remote-Desktop-Canvas
├── solo.html, solo.js Terminal im eigenen Browser-Tab
└── vendor/            xterm.js, qrcode-generator, Lizenzdateien
```

SSH nutzt libssh2 über das `ssh2`-Crate; blockierende Aufrufe laufen in eigenen Threads.
RDP läuft als Tokio-Task, VNC in einem eigenen Thread. Beide senden JPEG-Kacheln (ca. 15 fps)
per WebSocket an den Browser.

---
[← Zurück zum Handbuch](../README.md)
