# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> SSH Pilot Web

**[English](README.en.md) | [Deutsch](README.md)**

A web-based **SSH, Telnet, RDP & VNC client and connection manager written in Rust** –
functionally inspired by [SSH Pilot](https://github.com/mfat/sshpilot) (GPL-3.0), but a
complete reimplementation with a web UI that runs as a **Docker image** and can be
installed as an `.app` file on the **NETGEAR Align Controller (GB406)**.

**License:** [GPL-3.0-or-later](LICENSE) – deliberately the same open-source license as the original.

## Features (inspired by SSH Pilot)

| Feature | Description |
|---|---|
| 🗂 Connection manager | Connections with groups, colors, notes; CRUD via web UI |
| 🔍 Network discovery | Subnet scan (CIDR/range/single host) for SSH/Telnet/RDP/VNC with banner detection (Dropbear/OpenSSH); adopt hits as connections with one click – admins only, with audit entry |
| 🖥 Web terminal | Tabs with a real SSH terminal (xterm.js), resizable, multiple sessions in parallel; compatible with OpenSSH and Dropbear (embedded Linux/AV), password and Ed25519/RSA key auth. Search in the terminal history (🔍, forward/backward) and scrollback export as text file (⬇) – also in the solo view |
| 📟 Telnet terminal | Raw TCP with IAC filtering and automatic expect-login (`login:`/`password:`). **Warning before connecting and a red banner in the tab: the connection and the password are transmitted in plain text!** |
| 🪟 RDP remote desktop | Full RDP sessions (IronRDP, NLA/CredSSP + TLS) in a browser tab: mouse, keyboard, Ctrl+Alt+Del, fullscreen |
| 🖼 VNC remote desktop | Custom RFB 3.8 implementation (Raw/CopyRect/DesktopSize, VNC auth via DES, clipboard, server resize) |
| 📁 SFTP file manager | Browse, upload/download, rename, delete, create folders |
| 📦 Firmware repository | Versioned firmware repository (device type/version/file) for AV devices: upload via web UI (admin), SHA-256 hash, recommended `current` version per device type, download with group permissions, audit entries |
| 🔗 Download addresses | The firmware dialog shows which IP (per interface, current DHCP address) and which services devices can use to fetch firmware, plus ready-to-copy TFTP/SFTP URLs per file; warning in Docker bridge mode |
| 📡 TFTP-/SFTP-Server | Read-only firmware distribution to AV devices (RFC 1350, octet, blksize/tsize, retransmits): paths `<type>/<version>/<file>` and `<type>/current/<file>`; WRQ rejected, subnet allowlist (CIDR), audit with client IP. Opt-in via `TFTP_SERVER=on`, port `TFTP_SERVER_PORT` (1069) |
| 🔐 SFTP server | SFTP firmware download with app user or SSH public key (russh): read-only jail on the repository, paths `/<type>/<version>/<file>` and `/<type>/current/<file>`, persistent ed25519 host key, audit. Opt-in via `SFTP_SERVER=on`, port `SFTP_SERVER_PORT` (2222) |
| 🔑 Key management | Generate and import Ed25519/RSA keys, copy public keys |
| 📤 ssh-copy-id | Install a public key into the server's `authorized_keys` with one click |
| ↪ Port forwarding | Local (`-L`), remote (`-R`) and dynamic (`-D`, SOCKS5) with autostart |
| 🛡 Bastion / ProxyJump | SSH connections via another SSH connection (jump host, one level) – the target does not need to be directly reachable; works for terminal, SFTP, forwards and tests incl. team credentials |
| 🌐 Multi-LAN | Optionally bind outgoing connections to an interface (`bind_device`, SO_BINDTODEVICE – stable across DHCP changes); optionally restrict web UI and TFTP/SFTP servers to address lists (`WEB_LISTEN_ADDRS`, `SFTP_LISTEN_ADDR`, `TFTP_LISTEN_ADDR`) with one socket per address and DHCP-tolerant fallback |
| ⤓ SSH config import | Imports `Host` blocks from a pasted `~/.ssh/config` |
| 🧩 Command snippets | Personal snippet library (name, category, commands) per user; one-click execution in the terminal, placeholders `{host}`/`{username}`/`{port}`, optional broadcast to all terminal panes |
| ⚡ Post-login commands | Per-connection commands that run automatically after SSH/Telnet login (e.g. status queries on AV devices) |
| ⚡ Multi-exec | Run commands on up to 20 SSH devices in parallel (checkbox selection, team credentials supported); per-device output, audit entry |
| 🗄 Export & archive | JSON export (with/without credentials), server-side archives in `data/archives/`, merge/replace restore |
| 🛡 Host key verification | Trust on first use against `data/known_hosts`, mismatch warning |
| 🔐 Login & 2FA | Password login (PBKDF2-HMAC-SHA256, 7-day sessions) and/or TOTP one-time codes (RFC 6238, also as a password alternative), QR code setup |
| 🧾 Audit log | Security-relevant events (logins incl. failures, terminal/desktop sessions, changes to connections/keys/users, exports/archives) with user, timestamp and client IP – visible to admins under Security → Audit log |
| 🌐 Multilingual | German, English, French – automatic based on OS/browser language, English fallback |
| 🎨 Custom icon | Vector logo (ship's wheel + terminal prompt) as SVG/PNG |
| ⬅ Customizable sidebar | Drag to resize, hideable (☰), dock left/right (⇄), filter – settings persist |
| ❓ User manual | Built-in manual (trilingual) via **F1** or the help button |
| 🌗 Color scheme | Light/dark following the OS setting (`prefers-color-scheme`), alternatively a time-of-day mode (light 7am–7pm, dark otherwise) or manual – including terminal theme |
| 👥 Users & groups | Multi-user operation with user groups and admin flag, deactivation, password/2FA reset by admins, last-admin protection |
| 🔐 Encrypted vault | Per-user credentials encrypted with **AES-256-GCM**, key derived from the user password (PBKDF2-HMAC-SHA256) – held only in session RAM, never on disk; only the owner can see/change their credentials |
| 🔒 HTTPS & WSS | The UI is encrypted by default (Rustls). Self-signed certificate on first start (data/tls/) or your own via `TLS_CERT`/`TLS_KEY`. Modes: `https`, `both` (HTTP+HTTPS), `off`. Security headers (CSP, HSTS) and one-time tickets for WebSocket URLs (no session tokens in logs)
| 🏢 LDAP / Active Directory | Sign-in via LDAP(S) bind (AD, Entra ID Secure LDAP, OpenLDAP), auto-provisioning, group mapping (memberOf → local groups), service account for group searches |
| 🪪 OIDC / SSO | Single sign-on via OpenID Connect (authorization code flow with **PKCE**, JWKS signature verification, nonce, iss/aud/exp) – Keycloak, Authentik, Entra ID; auto-provisioning with group mapping, stable vault key derivation without a password; coexists with local login and LDAP |
| 🎯 Per-connection permissions | Connections can be shared per user group – users only see their permitted entries (enforced server-side) |
| 👥 Team credentials | Owners can share credentials with the team (👥 badge): members with visibility **use** terminal/SFTP/forwards with the stored credentials but **cannot view them** – encrypted team vault (AES-256-GCM, master key server-side only) |
| 🖱 Drag & drop | Drag users by the ⠿ handle onto groups (side-by-side view with animated drop zones "Drop here"); remove chips via ✕; "+ User" menu item with its own creation dialog |
| 🛡 Validation rules | No illogical/dangerous combinations: self-lockout protection, at least one auth factor, last admin, login rate limit (10 failures → 60 s), live form validation |
| ⌨ Keyboard operation | Fully keyboard-operable: F1, /, Esc, Alt+N/G, ↑/↓+Enter, Ctrl+E, Del, Alt+1…9, Ctrl+Page↑/↓ |

## Users, login & two-factor authentication

On first start (no users in `data/auth.json` yet), the default user
**`admin` / `password`** is created in the "Administrators" admin group.
**The app cannot be used without signing in.** On the first login with the default
password, the app **forces a password change**; until then all other features are locked.
This also applies to existing installations where a user still uses `password`.
If `SSHPILOT_TOKEN` is set on first start, its value is used as the initial password
for `admin` instead of `password` (no forced change in that case).

Under **🛡 Security → Users** you can create additional users and groups
(persisted in `data/auth.json`, 0600):

- **User groups** with an **admin flag**: only members of admin groups manage
  users, groups and LDAP. The last active admin is protected from removal.
- **Local sign-in** with username + password (PBKDF2-HMAC-SHA256, 100,000 rounds).
- **TOTP 2FA** (RFC 6238, QR code setup): with password **and** TOTP you get classic
  2FA (both required).
- **Password alternative:** after enabling TOTP, the password can be removed per user
  ("2FA only" button) – sign-in then works **with the one-time code only**.
- **LDAP / Active Directory** (if configured): sign-in via LDAP bind with
  auto-provisioning and group mapping. Local sign-in remains available in parallel.
- Admins reset passwords (ends the user's sessions and destroys their vault),
  deactivate users and reset their 2FA.
- Sessions expire after 7 days.
- The **default password `password`** is not allowed as a new password.
- **Login rate limit:** after 10 failed attempts the username is locked for 60 s, plus 20 failed attempts per client IP.

### LDAP / Active Directory

Configurable under **🛡 Security → LDAP / Active Directory** (admin):
server + port (LDAPS supported), bind DN template (e.g. `DOMAIN\{username}` or
`cn={username},ou=users,dc=company,dc=com`), base DN and user filter,
optional service account for group searches (recommended – many directories
do not let users read other entries), **auto-provisioning** with
default groups and **group mapping** (LDAP DN substring → local group).
Works with Active Directory, Entra ID (Secure LDAP) and OpenLDAP.
Local TOTP 2FA can be enabled additionally. A test button checks bind
and group search.

### Permissions on the connection list

Admins can choose the visible **user groups** per connection
(empty = everyone). Non-admins only see connections they are authorized for –
enforced server-side in all endpoints (list, access, terminal, SFTP, desktop,
forwarding); invisible connections return 404.

### Encrypted credential vault (per user)

- Every connection has an **owner** (its creator). Only they can see and change
  its credentials – even admins cannot read them (🔒 icon in the list).
- Passwords and key passphrases are **not** stored in `store.json`, but in
  `data/vaults/<user>.json`, encrypted with **AES-256-GCM** (AAD = connection ID).
- The key is derived from the user password via **PBKDF2-HMAC-SHA256 (100,000 rounds)**
  and exists **only in the RAM of the active session** – it is never stored.
  After an app restart the user unlocks the vault once with their password (unlock dialog).
- **Password changes** atomically re-encrypt the vault with the new key.
- **Admin password resets** and **deleting a user** irreversibly destroy the user's
  vault (by design – without the password nothing is recoverable).
- TOTP-only users: key derivation from the TOTP secret.
- Older shared connections (without an owner) keep their previous behavior.

## Browser compatibility

Verified with Chromium (Lighthouse: Accessibility 0.95, Best Practices 1.0) plus
static analysis of the web APIs used:

| Browser | Linux | Windows | macOS | Minimum version |
|---|---|---|---|---|
| Chrome / Chromium / Edge | ✅ | ✅ | ✅ | ≥ 90 |
| Firefox | ✅ | ✅ | ✅ | ≥ 88 |
| Safari | – | – | ✅ | ≥ 15 (for `createImageBitmap`; fullscreen from 16.4, older versions via fallback) |

The UI uses only widely supported standards (ES2020, Flexbox/Grid,
ResizeObserver, WebSocket, Canvas). Insecure APIs such as `navigator.clipboard`
have fallbacks (prompt dialog), and Safari-specific cases (fullscreen prefix)
are covered. Note: the clipboard API requires a secure context (HTTPS or localhost).

### Remote desktop in detail

RDP and VNC share the same transport: the server renders the desktop and sends
JPEG tiles over WebSocket to the browser (canvas); inputs (mouse, keyboard,
scroll wheel, clipboard) go back as JSON messages. Printable characters
are transmitted layout-safely as Unicode text, key combinations as
scancodes (RDP) or keysyms (VNC).

- **RDP** ([IronRDP](https://github.com/Devolutions/IronRDP), Devolutions):
  NLA/CredSSP with username/password (+ optional domain), TLS with
  RDP-typical certificate handling, selectable resolution, fast-path input.
- **VNC** (custom RFB implementation): security None/VNC auth (DES),
  encodings Raw/CopyRect/DesktopSize, clipboard in both directions.

## Quick start (Docker)

```bash
docker build -t sshpilot-web .
docker run -d --name sshpilot \
  -p 8080:8080 \
  -v sshpilot-data:/data \
  sshpilot-web
```

UI: <https://localhost:8080> – sign in with **`admin` / `password`**
(change it immediately afterwards). On first visit the browser shows a warning
about the self-signed certificate, which must be confirmed once.

With your own certificate (e.g. from an internal CA):

```bash
docker run -d --name sshpilot \
  -p 8080:8080 \
  -v sshpilot-data:/data \
  -v /path/to/certs:/certs:ro \
  -e TLS_CERT=/certs/server.crt \
  -e TLS_KEY=/certs/server.key \
  sshpilot-web
```

With `-e TLS_MODE=both -p 8080:8080 -p 8443:8443` the UI is additionally
available via HTTP on port 8080 (HTTPS then on 8443); with `TLS_MODE=off` it is
unencrypted HTTP only – that only makes sense behind a TLS-terminating reverse
proxy, as passwords would otherwise be transmitted in plain text.

## .app file for the NETGEAR Align Controller

The Align Controller (GB406) is an Ubuntu/Docker appliance; apps are distributed
as Docker images. The included script creates the `.app` file
(a gzip-compressed `docker save` tarball of the image):

```bash
./build-app.sh
# → dist/sshpilot-web-<version>.app
```

Upload this file in the controller's app management – or load it manually on any
Docker host:

```bash
docker load -i dist/sshpilot-web-1.11.0.app
docker run -d --name sshpilot -p 8080:8080 -v sshpilot-data:/data sshpilot-web:1.11.0
```

The UI is then available at `https://<controller-ip>:8080`.

`app.json` contains app metadata (ports, volume, environment variables incl. `TLS_*`)
and can be adapted to the controller's final package format once NETGEAR publishes
it for third-party apps.

## Configuration

| Environment variable | Default | Meaning |
|---|---|---|
| `PORT` | `8080` | Web UI port (HTTPS, or HTTP with `off`/`both`) |
| `TLS_MODE` | `https` | `https` (HTTPS only), `both` (HTTP on `PORT` + HTTPS on `TLS_PORT`), `off` (HTTP only) |
| `TLS_PORT` | `8443` | HTTPS port in `both` mode |
| `HTTPS_REDIRECT` | `on` | Automatically redirect `http://` requests on the HTTPS port to `https://` via 301 (`off` = disable) |
| `TLS_CERT` | *(empty)* | Path to a PEM certificate file (custom certificate) |
| `TLS_KEY` | *(empty)* | Path to the PEM private key |
| `DATA_DIR` | `/data` (local: `./data`) | Data directory (mount a volume!) |
| `SSHPILOT_TOKEN` | *(empty)* | Legacy: initial password of the `admin` user; only applied while no user exists. Not an API/bearer token |
| `SFTP_SERVER` | `off` | `on` = enable SFTP (SSH) server for firmware download: auth with app users/SSH keys, read-only jail on the repository, host key in `data/ssh_host_ed25519` |
| `SFTP_SERVER_PORT` | `2222` | TCP port of the SFTP server |
| `TFTP_SERVER` | `off` | `on` = enable TFTP server for firmware download (read-only) |
| `TFTP_SERVER_PORT` | `1069` | UDP port of the TFTP server (69 requires root/CAP_NET_BIND_SERVICE) |
| `TFTP_ALLOW` | `192.168.0.0/16,10.0.0.0/8,172.16.0.0/12` | Comma-separated CIDR allowlist for TFTP clients |
| `AUDIT_RETENTION_DAYS` | `90` | Days after which audit events are automatically deleted (0 = disabled; GDPR storage limitation) |
| `SIEM_MODE` | `off` | SIEM export: `syslog_udp` (Wazuh/syslog UDP 514), `syslog_tcp`, `webhook` (HTTP POST JSON) |
| `SIEM_TARGET` | `127.0.0.1:514` | SIEM export target (host:port for syslog, URL for webhook) |
| `WEB_ALLOW` | *(empty = all)* | Optional CIDR allowlist for the web UI (e.g. `192.168.1.0/24,10.0.0.0/8` or single IP `192.168.1.10`) |
| `WEB_LISTEN_ADDRS` | `0.0.0.0` | Address list for the web UI (comma-separated IPs, e.g. `192.168.1.10,192.168.50.20` = only these LANs; unavailable addresses are skipped with a warning) |
| `SFTP_LISTEN_ADDR` | `0.0.0.0` | Address list for the SFTP server (like WEB_LISTEN_ADDRS) |
| `TFTP_LISTEN_ADDR` | `0.0.0.0` | Address list for the TFTP server (like WEB_LISTEN_ADDRS) |
| `PUBLIC_HOSTS` | *(empty)* | IPs shown as download addresses in the firmware dialog (e.g. controller IPs in Docker bridge mode). Empty = detected automatically from the interfaces |
| `RUST_LOG` | `info` | Log level |

**HTTPS:** Without `TLS_CERT`/`TLS_KEY` the app generates a self-signed
certificate in `data/tls/` on first start (reused afterwards). The browser will
expectedly show a certificate warning (confirm once or use your own
certificates). Terminals and desktops use **WSS** (wss://).
Accidental `http://` requests are automatically redirected to `https://` on
the same port.

The `/data` volume contains:

| Path | Contents |
|---|---|
| `store.json` | Connections, groups, key registry (0600) – **without** passwords of owned connections |
| `vaults/<user>.json` | Encrypted vault per user (AES-256-GCM, 0600) |
| `auth.json` | Users, groups, sessions, LDAP configuration (0600) |
| `keys/` | Private SSH keys (0600) |
| `known_hosts` | Host keys (trust on first use) |
| `tls/` | Self-signed certificate + key (if no `TLS_CERT`/`TLS_KEY`) |
| `archives/` | Server-side JSON archives |
| `audit.jsonl` | Audit log (JSON lines, rotation at ~5 MB with one backup) |

> ⚠️ **Note:** Credentials (passwords, key passphrases) are stored encrypted in
> the owner's vault, not in `store.json`. The exception are older connections
> without an owner (created before the vault was introduced): their credentials
> remain in plain text in `store.json` – best recreate those connections.
> Private keys in `keys/` are unencrypted (or only protected by their own
> passphrase) – protect the volume accordingly. The default password
> `admin`/`password` must be changed on first login (enforced).

## Local development

Requirements: Rust ≥ 1.75, `libssh2-1-dev`, `pkg-config`, `libssl-dev` (Debian/Ubuntu).

```bash
cargo run                    # starts on https://localhost:8080, data in ./data
TLS_MODE=off cargo run       # without TLS on http://localhost:8080
cargo check                  # quick compile check
cargo test --locked          # unit tests (auth, vault)
```

For manual end-to-end tests, `test/` provides a docker-compose environment
with an OpenSSH server, Nginx, TigerVNC and xrdp.

The frontend lives in `static/` (vanilla JS; xterm.js is vendored in
`static/vendor/`, MIT license) and is embedded into the binary at compile time.

## Architecture

```
src/
├── main.rs        – HTTP(S) server (axum, axum-server/Rustls), TLS modes, self-signed certificate, static files, auth middleware
├── auth.rs        – users/groups, PBKDF2 password, TOTP (RFC 6238), LDAP, sessions (data/auth.json)
├── vault.rs       – per-user credential vault (AES-256-GCM, data/vaults/)
├── api.rs         – REST API: groups, connections, keys, auth, import/export, archives, tests
├── terminal.rs    – WebSocket ↔ SSH PTY bridge (libssh2, non-blocking)
├── telnet.rs      – WebSocket ↔ Telnet bridge (raw TCP, IAC filter, expect-login)
├── ws_desktop.rs  – WebSocket ↔ remote desktop bridge (RDP/VNC, shared channel)
├── desktop.rs     – tile protocol (JPEG tiles), input model, dirty region
├── rdp.rs         – RDP client (IronRDP, Tokio task, NLA/CredSSP+TLS, fast-path input)
├── vnc.rs         – VNC client (custom RFB 3.8 implementation, own thread)
├── sftp_ops.rs    – SFTP endpoints (list, upload/download, mkdir, rename, delete)
├── forward.rs     – port forwarding: -L, -R and -D (SOCKS5), autostart
├── ssh_client.rs  – session setup, host key TOFU, ssh-copy-id
├── models.rs      – data model (serde, JSON persistence, protocol ssh/telnet/rdp/vnc)
└── state.rs       – AppState, persistence in data/store.json

static/
├── i18n.js        – translations de/en/fr, language detection (navigator.language)
├── app.js         – UI logic (tabs, editor, SFTP, keys, archive, security, login)
├── desktop.js     – remote desktop canvas (tiles, mouse/keyboard)
├── solo.html/.js  – single terminal in its own browser tab
├── icon.svg       – app logo (vector) + PNG variants
└── vendor/        – xterm.js, qrcode-generator (both MIT), lucide.LICENSE (ISC)
```

SSH functionality uses [libssh2](https://libssh2.org) via the `ssh2` crate
(blocking calls run in dedicated threads / `spawn_blocking`).
RDP runs as a Tokio task via IronRDP (async), VNC in its own thread.
Both send JPEG tiles (~15 fps, dirty-region coalescing) to the browser.

## Third-party components

| Component | License |
|---|---|
| [xterm.js](https://xtermjs.org) (+ Fit and Search addons) | MIT |
| [libssh2](https://libssh2.org) | BSD-3-Clause |
| [IronRDP](https://github.com/Devolutions/IronRDP) (Devolutions) | MIT/Apache-2.0 |
| [axum](https://github.com/tokio-rs/axum), [tokio](https://tokio.rs) | MIT |
| [ssh2-rs](https://github.com/alexcrichton/ssh2-rs) | MIT/Apache-2.0 |
| [ssh-key](https://github.com/RustCrypto/SSH), des, hmac, sha1, sha2 (RustCrypto) | MIT/Apache-2.0 |
| [qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator) | MIT |
| [Lucide](https://lucide.dev) Icons (`static/icons.js`, embedded) | ISC |
| jpeg-encoder | MIT/Apache-2.0 |
| aes-gcm (RustCrypto) | MIT/Apache-2.0 |
| [rustls](https://github.com/rustls/rustls), axum-server, rcgen | MIT/Apache-2.0/ISC |
| ldap3 | MIT/Apache-2.0 |
| Additional crates: see `Cargo.lock` | MIT/Apache-2.0/BSD |

## Privacy, security & compliance (NIS2 / GDPR)

**Data processed:** usernames, email (OIDC), IP addresses (audit log, login rate
limit), connection metadata, snippets, TOTP secrets, SSH keys and stored
credentials (the latter only encrypted in vaults).

**Measures:**
- **Storage limitation:** audit events are automatically deleted after
  `AUDIT_RETENTION_DAYS` (default 90 days; hourly job + at startup).
- **Erasure (Art. 17):** when a user is deleted, their audit entries are
  pseudonymized (username replaced by a SHA-256 hash, IP addresses removed);
  the personal vault is irreversibly destroyed.
- **Access (Art. 15/20):** `GET /api/user-export` returns account, visible
  connections/snippets/keys (public metadata only, no passwords or private
  keys) and the user's own audit events as JSON.
- **Encrypted backups:** archives can be created with a passphrase
  (AES-256-GCM, PBKDF2). Restore/import requires the same passphrase.
  Store external backups encrypted and off-site.
- **Disclosure:** `SECURITY.md` and `/.well-known/security.txt` (RFC 9116).
- **SIEM/alerting:** audit events can be exported via syslog (UDP/TCP) or
  webhook to Wazuh or other SIEMs (`SIEM_MODE`/`SIEM_TARGET`), including
  a warning severity for failed logins with client IP.
- **IP allowlist:** the web UI can be restricted to fixed CIDR networks
  (`WEB_ALLOW`), in addition to the sign-in.
- Self-hosted: no third-country transfer (review additionally for OIDC/cloud
  hosting). Processor agreement (Art. 28) required for third-party hosting.

## Acknowledgements

Inspired by **SSH Pilot** by [mfat](https://github.com/mfat/sshpilot) – an
excellent GTK-based SSH client. This project is an independent
reimplementation for headless/container use and is, like the original,
licensed under GPL-3.0.
