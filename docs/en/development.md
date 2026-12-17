# Development and architecture


Requirements: Rust (current stable), `libssh2-1-dev`, `pkg-config`, `libssl-dev`.

```bash
cargo run                    # https://localhost:8080, data in ./data
TLS_MODE=off cargo run       # without TLS: http://localhost:8080
cargo test                   # unit tests
```

Without a local Rust installation, in a container:

```bash
docker run --rm -v $PWD:/app -w /app rust:1-bookworm cargo test
```

Automated tests of all stages run with `test/run.sh`, see [testing](testing.md).

For manual end-to-end tests, `test/` contains a docker-compose environment with OpenSSH, Nginx, TigerVNC and xrdp.

## Architecture

```
src/
├── main.rs            HTTP(S) server (axum, Rustls), TLS modes, listeners, middleware, static files
├── https_redirect.rs  HTTP→HTTPS redirect on the same port
├── api.rs             REST API
├── auth.rs            Users, groups, passwords, TOTP, LDAP, sessions
├── oidc.rs            Single sign-on (OIDC, PKCE, JWKS)
├── vault.rs           Per-user vault and team vault (AES-256-GCM)
├── audit.rs           Audit log, retention, pseudonymisation
├── siem.rs            Export to syslog/webhook
├── terminal.rs        WebSocket ↔ SSH terminal (libssh2)
├── telnet.rs          WebSocket ↔ Telnet
├── ws_desktop.rs      WebSocket ↔ remote desktop (RDP/VNC)
├── desktop.rs         Tile protocol (JPEG), input model
├── rdp.rs             RDP client (IronRDP)
├── vnc.rs             VNC client (RFB 3.8)
├── sftp_ops.rs        SFTP file manager
├── forward.rs         Port forwarding (-L, -R, -D)
├── ssh_client.rs      Connection setup, bastion, host keys, ssh-copy-id
├── snmp.rs            SNMP v1/v2c/v3 (BER, USM, traps)
├── av.rs              AV detection (mDNS, SAP, QDP, OUI)
├── devices.rs         device inventory, polling, trap receiver
├── monitoring.rs      monitoring database (SQLite): history, aggregation, retention, maintenance
├── discovery.rs       Network scan
├── tftp.rs            TFTP server (firmware)
├── sftp_server.rs     SFTP server (firmware, russh)
├── netif.rs           Network interfaces
├── models.rs          Data model
└── state.rs           Application state, store.json

static/                Frontend (vanilla JS), embedded into the binary at compile time
├── index.html, app.js, style.css
├── i18n.js            Translations (10 languages) and built-in manual
├── icons.js           Lucide icons (embedded)
├── desktop.js         Remote desktop canvas
├── solo.html, solo.js Terminal in a separate browser tab
└── vendor/            xterm.js, qrcode-generator, license files
```

SSH uses libssh2 via the `ssh2` crate; blocking calls run in dedicated threads. RDP runs as a
Tokio task, VNC in its own thread. Both send JPEG tiles (about 15 fps) to the browser via WebSocket.

---
[← Back to the manual](README.md)
