# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> AV Pilot

**[Deutsch](README.md) | [English](README.en.md)**

**AV device connection manager and monitoring for the NETGEAR Align Controller.**

Web-based SSH, Telnet, RDP and VNC client with connection manager, written in Rust.
An independent application with a web interface. It runs as a **Docker container** and can be installed as
an `.app` file on the **NETGEAR Align Controller (GB406)**. The app also distributes
**firmware via TFTP/SFTP** to AV devices on the network.

> **Note:** Since v1.30.0 the app is called **AV Pilot** (formerly "SSH Pilot Web", repo `ssh-web-pilot`). If you run an older version, see [Migrating from SSH Pilot Web](#migrating-from-ssh-pilot-web).

**License:** [GPL-3.0-or-later](LICENSE). · **Downloads:** [Releases](https://github.com/Traxpoint/av-pilot/releases) · **Changes:** [CHANGELOG](CHANGELOG.md)

## Contents

- [Features](#features)
- [Quick start (Docker)](#quick-start-docker)
- [Installation on the NETGEAR Align Controller](#installation-on-the-netgear-align-controller)
  - [Migrating from SSH Pilot Web](#migrating-from-ssh-pilot-web)
- [Usage](#usage)
- [Firmware distribution (TFTP/SFTP)](#firmware-distribution-tftpsftp)
- [Multiple networks (multi-LAN)](#multiple-networks-multi-lan)
- [Devices, SNMP and AV standards](#devices-snmp-and-av-standards)
- [Users, sign-in and permissions](#users-sign-in-and-permissions)
- [Configuration](#configuration)
- [Troubleshooting](#troubleshooting)
- [Privacy, security and compliance](#privacy-security-and-compliance)
- [Browser compatibility](#browser-compatibility)
- [Development](#development)
- [Third-party components](#third-party-components)

## Features

### Connections and protocols
- **SSH terminal** in the browser (xterm.js) with password or key login (Ed25519/RSA). Compatible with OpenSSH and Dropbear (embedded Linux, AV devices).
- **Telnet** with automatic login (`login:`/`password:`). The app warns before connecting and the tab shows a red banner, because Telnet sends everything in plain text.
- **RDP** (IronRDP, NLA/CredSSP + TLS) and **VNC** (own RFB 3.8 implementation) as remote desktop in a browser tab, with mouse, keyboard, clipboard, Ctrl+Alt+Del and full screen.
- **Bastion / ProxyJump:** SSH through a jump host (one level). Works for terminal, SFTP, forwards and tests.
- **Groups, colours, notes** and a filter in the sidebar; **test connection** before saving.
- **Host key verification** with trust on first use (`data/known_hosts`) and a warning on mismatch.
- **RDP certificate verification** with trust on first use (`data/rdp_known_hosts.json`): if the server's key changes, the app aborts before signing in, so a man-in-the-middle never sees the password. Admins reset the stored key in the connection dialog (**Forget server key**, also works for SSH).

### Working in the terminal
- **Split view** with up to four terminals per tab, **broadcast** input to all terminals.
- **Search** the terminal history and **export** it as a text file; font size, full screen and opening in a separate browser tab (solo view).
- **Command snippets:** your own library with categories and placeholders `{host}`, `{username}`, `{port}`.
- **Post-login commands:** commands stored per connection that run automatically after login.
- **Multi-exec:** run commands in parallel on up to 20 SSH devices, with results per device.

### Files, keys, network
- **SFTP file manager:** browse, upload, download, rename, delete, create folders.
- **Key management:** generate or import Ed25519/RSA keys, install the public key on a server with one click (like `ssh-copy-id`).
- **Port forwarding:** local (`-L`), remote (`-R`) and dynamic (`-D`, SOCKS5), optionally with autostart. Regular users bind to `127.0.0.1` only; network addresses (e.g. `0.0.0.0`) are reserved for admins (`FORWARD_PUBLIC`) and accept clients from `FORWARD_ALLOW` only. A SOCKS5 proxy on a network address requires a username and password.
- **Network discovery** (admins): subnet scan for SSH, Telnet, RDP and VNC with banner detection, optionally via a specific controller interface; add hits as connections with one click. Optional SNMP v1/v2c/v3 and detection of AV standards (NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay).
- **Devices & monitoring** (admins edit, everyone else read-only): device inventory as a tree with encrypted SNMP/login credentials, SNMP polling and trap reception (v1/v2c/v3).
- **Multi-LAN:** bind outgoing connections to an interface; restrict the web UI and firmware servers to specific networks.

### Firmware for AV devices
- **Firmware repository** with device type, version, SHA-256 checksum and a recommended version (`current`) per device type.
- **TFTP server** (read-only) and **SFTP server** (read-only, login with app user or own SSH key; users with 2FA only by key, same login throttling as the web UI, only the firmware visible to that user) to distribute files to devices.
- The firmware dialog shows the **download addresses** per interface and ready-to-copy TFTP/SFTP URLs.

### Security and administration
- **Sign-in is mandatory.** Local users with password and/or **TOTP 2FA**, **LDAP/Active Directory** and **single sign-on via OIDC** (Keycloak, Authentik, Entra ID).
- **User groups** with admin rights; connections can be shared per group.
- **Encrypted vault:** credentials encrypted per user with AES-256-GCM; the key is held in memory only.
- **Team credentials:** team members can use stored credentials without seeing them.
- **HTTPS** by default (self-signed or your own certificate), automatic redirect from `http://`.
- **Audit log** with user, time and client IP; export to a **SIEM** (syslog/Wazuh, webhook).
- **GDPR features:** retention period, pseudonymisation, data export, encrypted backups.
- **Export and archive** as JSON; archives optionally encrypted with a passphrase.

### Interface
- Languages **German, English, French** (automatic, based on the browser language).
- **Light/dark** following the system setting or manually; consistent [Lucide](https://lucide.dev) icons.
- Resizable sidebar that can be hidden and docked left or right.
- Fully **keyboard** operable; built-in manual via **F1**.
- Runs completely **offline**: all libraries and icons are embedded.

## Quick start (Docker)

Ready-made images are available as `.app` files in the [releases](https://github.com/Traxpoint/av-pilot/releases)
(unzip first). The `.app` is a gzip-compressed `docker save` tarball:

```bash
docker load -i av-pilot-1.30.3.app
docker run -d --name av-pilot \
  -p 8080:8080 \
  -v avpilot-data:/data \
  av-pilot:1.30.3
```

Or build it yourself: `docker build -t av-pilot .`

Then open **`https://localhost:8080`** in the browser:

1. Accept the warning about the self-signed certificate once.
2. Sign in with **`admin` / `password`**.
3. Set a new password. The app enforces this on first sign-in.

With firmware servers and access to all network interfaces (recommended for multi-LAN and TFTP):

```bash
docker run -d --name av-pilot --network host \
  -e TFTP_SERVER=on -e SFTP_SERVER=on \
  -v avpilot-data:/data \
  av-pilot:1.30.3
```

With your own certificate, for example from an internal CA:

```bash
docker run -d --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /path/to/certs:/certs:ro \
  -e TLS_CERT=/certs/server.crt -e TLS_KEY=/certs/server.key \
  av-pilot:1.30.3
```

## Installation on the NETGEAR Align Controller

The Align Controller (GB406) is a Docker appliance; apps are installed as Docker images.

1. Download `av-pilot-<version>-app.zip` from the [releases](https://github.com/Traxpoint/av-pilot/releases) and unzip it.
2. Upload the included `.app` file in the controller's app management.
3. Open `https://<controller-ip>:8080` and sign in as described in the quick start.

`app.json` describes ports, volume and environment variables for the app management.
To update, simply upload the new `.app`; the data in the `/data` volume is kept.

Build the `.app` file yourself:

```bash
./build-app.sh        # creates dist/av-pilot-<version>.app
```

**Verify a download:** every release contains a `SHA256SUMS` file. Download the ZIP and `SHA256SUMS` into the
same folder and check:

```bash
sha256sum -c SHA256SUMS
```

On Windows (PowerShell), compare the output of `Get-FileHash av-pilot-<version>-app.zip` with the value in `SHA256SUMS`.

### Migrating from SSH Pilot Web

With v1.30.0 the image, binary and repo names changed (`sshpilot-web` → `av-pilot`,
`Traxpoint/ssh-web-pilot` → `Traxpoint/av-pilot`; old GitHub links are redirected).
The data format in `/data` is unchanged, AV Pilot reads it directly.

- **Docker:** stop the old container and start AV Pilot with the **existing volume**,
  e.g. `docker run -d --name av-pilot -p 8080:8080 -v sshpilot-data:/data av-pilot:<version>`.
- **Align Controller:** because the image name is new, the controller may create AV Pilot as a new
  app with an empty volume. First export an (encrypted) archive under *Archive* in the old app,
  install AV Pilot, import the archive there and remove the old app.
- **Still accepted:** old exports and encrypted archives (`sshpilot-export`, `sshpilot-enc-v1`),
  the environment variable `SSHPILOT_TOKEN` (new: `AVPILOT_TOKEN`) and browser settings
  (taken over on first visit).
- **Changed:** SIEM messages carry the app name `av-pilot` (adjust SIEM filters if needed),
  new 2FA enrolments show up as "AV Pilot"; existing authenticator entries keep working.

## Usage

### Toolbar

| Icon | Function |
|---|---|
| Sidebar panel | Show or hide the sidebar |
| **+ Connection** | Create a new connection (Alt+N) |
| Key | Generate, import and copy SSH keys to servers |
| Code brackets | Manage command snippets |
| Radar | Network discovery (admins) |
| Network tree | Devices & monitoring: inventory, SNMP, traps (admins; others read-only) |
| Lightning bolt | Multi-exec: commands on several devices |
| Drive with arrow | Firmware repository and download addresses |
| Archive box | Export, archives, restore |
| Shield | Security: account, users and groups, LDAP, SSO, audit log |
| Question mark | User manual (F1) |
| **Log out** (red) | Sign out |
| Sun / sun-moon / moon | Light, system default, dark |

The icons always sit in the middle of the bar, with the name on the left and user, log out and theme on the right. Every button has a tooltip. In narrow windows "Connection" and "Log out" also show only their icon, and in very narrow windows only the logo is shown on the left.

### Keyboard shortcuts

| Key | Action |
|---|---|
| F1 | Open/close the manual |
| / | Sidebar filter |
| Esc | Close dialog |
| Alt+N / Alt+G | New connection / new group |
| ↑ ↓, Enter | Select and open a connection in the sidebar |
| Ctrl+E / Del | Edit / delete the selected connection |
| Alt+1 … 9 | Jump to a tab |
| Ctrl+PgUp / PgDn | Previous / next tab |

In remote desktop tabs all keys go to the remote machine. Printable characters are sent
layout-safe as Unicode, key combinations as hardware key codes (RDP: scancodes, VNC: keysyms).

## Firmware distribution (TFTP/SFTP)

1. **Upload** (admin): open the firmware dialog, enter device type and version, choose the file. The app stores it under `data/firmware/<type>/<version>/` and computes the SHA-256 checksum.
2. Mark the **recommended version** per device type (star). The `current` path always points to this file.
3. Enable the **download servers**: `TFTP_SERVER=on` and/or `SFTP_SERVER=on`.
4. The firmware dialog shows the **IP addresses** to enter on the device and ready-to-copy URLs per file.

| Service | Port (default) | Paths | Authentication |
|---|---|---|---|
| TFTP | UDP 1069 (`TFTP_SERVER_PORT`) | `<type>/<version>/<file>`, `<type>/current/<file>` | none; only clients in `TFTP_ALLOW` |
| SFTP | TCP 2222 (`SFTP_SERVER_PORT`) | `/<type>/<version>/<file>`, `/<type>/current/<file>` | app user (password) or SSH key |

Both servers are **read-only**: write requests are rejected, and SFTP only sees the firmware
directory. Every download is recorded in the audit log with the client IP. TFTP supports
`blksize`/`tsize` and retransmits, reads files block by block and allows at most 32 concurrent transfers (4 per client IP). The standard port 69 requires root, so 1069 is the default.

**Docker networking:** in bridge mode the app only sees internal container IPs that devices
cannot reach. Either use `--network host` (recommended) or put the controller IPs in
`PUBLIC_HOSTS` and publish the ports (`-p 1069:1069/udp -p 2222:2222`).

## Multiple networks (multi-LAN)

The Align Controller has several network interfaces, which usually get their addresses via DHCP.

- **Outgoing:** in the connection dialog, choose an interface under "Interface (optional)". The connection is then bound to that interface via `SO_BINDTODEVICE`, which stays stable when DHCP addresses change. Empty means automatic routing.
- **Network discovery:** in the discovery dialog, choose under "Interface" which LAN to scan. The interface's subnet is filled in as target (at most a /22, i.e. 1024 addresses) and can be edited. All probes go out through that interface via `SO_BINDTODEVICE`; "+ Connection" carries it over into the new connection.
- **Incoming:** `WEB_LISTEN_ADDRS`, `SFTP_LISTEN_ADDR` and `TFTP_LISTEN_ADDR` restrict the services to specific IP addresses (comma-separated). The app opens one socket per address. Missing addresses are skipped with a warning; if none exists, the app listens on all addresses.
- Both require the container to see the real interfaces, i.e. to run with `--network host`.

## Devices, SNMP and AV standards

Since v1.29.0 the discovery identifies AV devices more precisely and adds them to a **device
inventory** for monitoring. Admins add, change and delete devices; all other signed-in users see
the tree, status, history and traps **read-only** – without the SNMP tab, credentials, SNMPv3 users,
settings and database maintenance (enforced on the server).

- **Extended discovery:** besides the TCP scan, optional **SNMP v1/v2c/v3** (sysDescr,
  sysObjectID, sysName; v1/v2c with up to 5 communities, v3 with auth MD5/SHA-1/SHA-224/256/384/512
  and privacy DES/AES-128) plus **AV probes**: mDNS/DNS-SD query, listening for SAP/SDP
  announcements (239.255.255.255:9875) and Q-SYS discovery (QDP, 224.0.23.175:2467). Results are
  grouped per host with the detected standards; “Add selected to devices” imports them.
  The multicast probes need `--network host` (as for multi-LAN), otherwise the container cannot see them.
- **AV standards** with their own icon, colour and description:

  | Standard | Detection |
  |---|---|
  | NDI | mDNS `_ndi._tcp`, TCP 5960, text “NDI” |
  | Dante | mDNS `_netaudio-arc/-cmc/-dbc/-chan._udp`, Audinate MAC OUI, text “Dante” |
  | AES67 | SDP with PTP reference clock + L16/L24, text “AES67” |
  | RAVENNA | mDNS `_ravenna._sub._rtsp/_http._tcp`, SDP `a=clock-domain`, text |
  | SMPTE ST 2110 | SDP parameters (raw/90000, 2110TPN, smpte291), text “2110” |
  | NMOS (IS-04/05) | mDNS `_nmos-node/-register/-registration/-query._tcp` |
  | IPMX | NMOS IS-04 query of the Node API (capabilities `transport:hkep`/`transport:privacy`/`usb_class`, transport `usb`), SDP `a=hkep`/`a=privacy`, text “IPMX” |
  | SDVoE | TCP 6970 (SDVoE API server), text “SDVoE”/“BlueRiver”/“AptoVision” in SNMP, banners or mDNS names |
  | AVB/Milan | layer 2, invisible to IP scans: text “AVB/Milan/AVDECC” in SNMP/names, or manual |
  | Q-SYS | QDP multicast, TCP 1710, QSC MAC OUI, text “Q-SYS” |
  | AirPlay | mDNS `_airplay._tcp`, `_raop._tcp` |

  The source of every assignment is shown; standards can be added or excluded manually per
  device. The icons are original, neutral drawings (no vendor logos).
- **Device tree** (network tree icon): grouped by your own groups with sub-folders
  (`Hall 1/FOH`), AV standard, status or vendor, with a filter. Per device: general data, SNMP
  credentials, access (user, password, web URL, “Create connection”), monitoring (poll interval,
  TCP check, uptime, interfaces up/down) and traps.
- **SNMP traps:** receiver on `udp/1162` (v1/v2c traps, v2c informs, v3 traps with auth/priv).
  By default only **verified** traps are stored (community or v3 user of a device in the
  inventory, or the global trap community); informs are only acknowledged for verified senders.
  Rate limit 20/s per source, 500/s overall; traps are kept in the monitoring database (see
  below). To use the standard port 162, publish `-p 162:1162/udp` in Docker.
- **E-mail on traps** (trap receiver settings, admins only): SMTP server, port, STARTTLS/TLS/none,
  sender, user and password (encrypted in the team vault, write-only), up to 10 recipients.
  Filters: verified traps only, device selection, trap name/OID include or exclude. Throttling:
  one mail per device and trap every *n* minutes (default 5) and at most *m* mails per hour
  (default 20); suppressed traps are counted in the next mail. Test mail button, last delivery/
  error is shown, changes are audited. Non-admins only see the recipient addresses (in the trap view).
- **Monitoring database (SQLite):** all periodically collected data – every device poll
  (state, SNMP/TCP, interfaces, response time) and all traps – is stored in the embedded
  database `data/monitoring.db` (WAL mode, no extra service). Every hour raw values are
  aggregated into hourly values and data past the retention periods is deleted
  (`MONITORING_RAW_DAYS`, `MONITORING_RETENTION_DAYS`, `TRAP_RETENTION_DAYS`). The monitoring tab
  shows availability, failures and response time for 24 h to 90 days; the last state survives
  restarts. An old `traps.jsonl` is imported on first start and deleted afterwards.
- **Database maintenance** (database icon in device management): size (file + WAL), usage
  (used/free pages, rows, storage, devices and oldest/newest entry per table), free disk space,
  retention, aggregation state and last maintenance. Actions: *Maintain now*, *Check integrity*
  (`PRAGMA integrity_check`), *Compact* (`VACUUM`) and *Delete history*; admins only, all in the
  audit log. For a backup, copy `monitoring.db` with `-wal`/`-shm` while the container is stopped.
- **Security:** communities and passwords are write-only, stored with AES-256-GCM in
  `data/devices/secrets.json` (team master key, AAD = device ID), never displayed and never
  logged. Credentials typed in the discovery dialog are used for that scan only.

## Users, sign-in and permissions

### First sign-in
On first start the app creates the user **`admin` / `password`** in the group "Administrators"
and enforces a password change on first sign-in. This also applies to any local user still
using `password`. If `AVPILOT_TOKEN` is set on first start, its value is used as the initial
password (without a forced change).

### Local users and 2FA
Under **Security → Users & groups** (admins):
- **Groups** with an **admin flag**. Only admins manage users, groups, LDAP and SSO. The last active admin is protected.
- **Password** (PBKDF2-HMAC-SHA256, 100,000 rounds) and/or **TOTP** (RFC 6238, set up via QR code). With both, classic 2FA applies. Once TOTP is enabled the password can be removed; the user then signs in with the one-time code only.
- Drag users by their handle onto a group (**drag & drop**).
- Admins reset passwords and 2FA and disable users.
- Sessions expire after 7 days.
- **Login throttling:** 10 failed attempts lock the user name for 60 seconds; in addition, a limit of 20 failed attempts per client IP applies.

### LDAP / Active Directory
Under **Security → LDAP / Active Directory**: server and port (LDAPS supported), bind DN template
(e.g. `DOMAIN\{username}` or `cn={username},ou=users,dc=company,dc=com`), base DN, user filter,
optional service account for the group search, **automatic provisioning** of users and
**group mapping** (LDAP group → local group). Tested with Active Directory, Entra ID
(Secure LDAP) and OpenLDAP. The test button checks bind and group search.

### Single sign-on (OIDC)
Under **Security → Single Sign-On (OIDC)**: issuer URL, client ID, optional client secret (empty =
public client, PKCE only), scopes, group claim, automatic provisioning and group mapping.
Register this redirect URI with the identity provider:

```
https://<app-address>:8080/api/auth/oidc/callback
```

Flow: authorization code flow with **PKCE**, verification of the signature (JWKS), nonce,
issuer, audience and expiry. Local sign-in and LDAP remain available in parallel.

Accounts are bound to **issuer + `sub`**, not to the name. A new account's user name comes from
`preferred_username`, otherwise the e-mail (only with `email_verified`), otherwise `sub`. An
existing local or LDAP account with the same name is **not** taken over (error
`oidc_username_taken`); disabled accounts stay disabled. OIDC accounts from versions before
1.27.9 are bound once on their first sign-in.

### Permissions per connection
Admins choose per connection which user groups may see it (empty = all). The app enforces
this on the server in all functions; connections that are not shared are invisible to other users.

### Encrypted vault
- Every connection has an **owner** (its creator, lock icon in the list). Only the owner sees and changes the credentials; admins cannot read them either.
- Passwords and passphrases are stored in `data/vaults/<user>.json`, encrypted with AES-256-GCM.
- The key is derived from the user's password (PBKDF2) and is held **in memory only**. After an app restart each user unlocks their vault once with their password.
- A password change re-encrypts the vault. If an admin resets the password or deletes the user, the vault is destroyed. This is intentional: without the password nothing can be recovered.
- For TOTP-only and SSO users the key is derived from a secret stored in `auth.json`. Their vault is then as well protected as the data directory.

### Team credentials
The owner can share a connection's credentials with the team (people icon in the list). Users
with view permission can **use** them for terminal, SFTP and forwards but **cannot see** them.
They are stored in a separate team vault (AES-256-GCM, key on the server only).

## Configuration

All settings are made via environment variables.

### Web interface and TLS

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `8080` | Port of the interface (HTTPS; HTTP with `TLS_MODE=off` or `both`) |
| `TLS_MODE` | `https` | `https` = HTTPS only · `both` = HTTP on `PORT` and HTTPS on `TLS_PORT` · `off` = HTTP only |
| `TLS_PORT` | `8443` | HTTPS port in `both` mode |
| `TLS_CERT` / `TLS_KEY` | *(empty)* | Your own certificate and key (PEM). Empty = self-signed in `data/tls/` |
| `HTTPS_REDIRECT` | `on` | Redirect `http://` requests on the HTTPS port to `https://` via 301 (`off` = disabled) |
| `WEB_ALLOW` | *(empty = all)* | CIDR allowlist for the interface, e.g. `192.168.1.0/24,10.0.0.5` |
| `TRUSTED_PROXIES` | *(empty = none)* | Reverse proxies whose `X-Forwarded-For`/`X-Real-IP` is used for the client IP, `WEB_ALLOW`, login throttling and the audit log, e.g. `127.0.0.1,172.17.0.1`. Without an entry the direct peer address always counts. |
| `WEB_LISTEN_ADDRS` | `0.0.0.0` | Listen only on these IP addresses (comma-separated) |

### Port forwarding

| Variable | Default | Meaning |
|---|---|---|
| `FORWARD_PUBLIC` | `admin` | Who may bind forwards to network addresses (anything except `127.0.0.1`/`::1`)? `admin` = admins only · `all` = all users · `off` = nobody |
| `FORWARD_ALLOW` | private networks | Source IPs a forward on a network address accepts (CIDR list). Default: `127.0.0.0/8,::1/128,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,fc00::/7,fe80::/10` |

A SOCKS5 proxy (`-D`) on a network address only starts with a username and password
(RFC 1929). Enter them in the browser, or use `curl --socks5-hostname user:pass@controller:1080`.

`TLS_MODE=off` only makes sense behind a reverse proxy with TLS, as passwords would otherwise
be sent unencrypted.

### Firmware servers

| Variable | Default | Meaning |
|---|---|---|
| `TFTP_SERVER` | `off` | `on` = enable the TFTP server (read-only) |
| `TFTP_SERVER_PORT` | `1069` | UDP port (69 requires root) |
| `TFTP_ALLOW` | `192.168.0.0/16,10.0.0.0/8,172.16.0.0/12` | CIDR allowlist for TFTP clients |
| `TFTP_LISTEN_ADDR` | `0.0.0.0` | Listen only on these IP addresses |
| `SFTP_SERVER` | `off` | `on` = enable the SFTP server (read-only; host key in `data/ssh_host_ed25519`) |
| `SFTP_SERVER_PORT` | `2222` | TCP port |
| `SFTP_LISTEN_ADDR` | `0.0.0.0` | Listen only on these IP addresses |
| `PUBLIC_HOSTS` | *(empty = automatic)* | IP addresses shown as download addresses in the firmware dialog (e.g. in bridge mode) |

### SNMP

| Variable | Default | Meaning |
|---|---|---|
| `SNMP_TRAP` | `on` | `off` = disable the trap receiver |
| `SNMP_TRAP_PORT` | `1162` | UDP port of the trap receiver (162 requires root) |
| `SNMP_TRAP_LISTEN_ADDR` | `0.0.0.0` | Only listen on these IP addresses |

### Audit, SIEM and other

| Variable | Default | Meaning |
|---|---|---|
| `AUDIT_RETENTION_DAYS` | `90` | Delete audit events after this many days (0 = never) |
| `MONITORING_RAW_DAYS` | `7` | Keep raw device poll values for this many days (min. 1), then hourly values only |
| `MONITORING_RETENTION_DAYS` | `365` | Delete hourly values after this many days (0 = never) |
| `TRAP_RETENTION_DAYS` | like `AUDIT_RETENTION_DAYS` (`90`) | Delete traps after this many days (0 = never) |
| `SIEM_MODE` | `off` | `syslog_udp` (e.g. Wazuh), `syslog_tcp` or `webhook` (HTTP POST, JSON) |
| `SIEM_TARGET` | `127.0.0.1:514` | `host:port` for syslog or URL for the webhook |
| `DATA_DIR` | `/data` (locally `./data`) | Data directory; mount it as a volume |
| `AVPILOT_TOKEN` | *(empty)* | Only on the very first start: initial password for `admin`. Not an API token |
| `RUST_LOG` | `info` | Log level |

### Data directory

| Path in `/data` | Contents |
|---|---|
| `store.json` | Connections, groups, snippets, key registry (without vault secrets) |
| `auth.json` | Users, groups, sessions, LDAP and OIDC configuration |
| `vaults/` | Encrypted per-user vaults and the team vault |
| `keys/` | Private SSH keys |
| `known_hosts` | Known host keys (trust on first use) |
| `rdp_known_hosts.json` | Known RDP server keys (SHA-256, trust on first use) |
| `firmware/` | Firmware repository |
| `devices/` | Device inventory (`devices.json`), encrypted device credentials (`secrets.json`) |
| `monitoring.db` (+ `-wal`, `-shm`) | Monitoring database (SQLite): poll history, hourly values, traps |
| `archives/` | Server-side archives |
| `audit.jsonl` | Audit log (rotated at about 5 MB, 5 backups `audit.jsonl.1`–`.5`) |
| `tls/` | Self-signed certificate |
| `ssh_host_ed25519` | Host key of the SFTP server |

Sensitive files are created with permissions `0600`. Private keys in `keys/` are only protected
by their own passphrase, so secure the volume accordingly.

> **Older installations:** connections without an owner (created before the vault was
> introduced) are migrated automatically at startup from v1.28.0: the first admin becomes the
> owner and the credentials move to the team vault (team connection). Users who can see them can
> still use them, but can no longer view or edit them. The same applies to imported connections.

## Troubleshooting

| Problem | Cause and solution |
|---|---|
| Browser warns about the certificate | Expected with the self-signed certificate. Accept it once or provide your own via `TLS_CERT`/`TLS_KEY`. |
| Garbled characters instead of the interface | `http://` on the HTTPS port with `HTTPS_REDIRECT=off`. Use `https://` or enable the redirect. |
| Page not reachable | Check the port mapping (`-p 8080:8080`), `WEB_ALLOW` and `WEB_LISTEN_ADDRS`. The container log (`docker logs av-pilot`) lists the bound addresses. |
| Devices cannot reach TFTP/SFTP | Is the server enabled? In bridge mode use `--network host` or set `PUBLIC_HOSTS` and publish the ports. For TFTP add the client IP to `TFTP_ALLOW`. |
| Stored passwords missing after a restart | The vault is locked. Enter your password at the next sign-in or in the unlock dialog. |
| Host key warning | The server presents a different key than on first connect. Only accept if the change is expected (e.g. reinstallation). |
| Admin password forgotten | Another admin can reset it. There is no recovery without an admin, so create at least two admins. |

## Privacy, security and compliance

**Data processed:** user names, possibly e-mail addresses (OIDC), IP addresses (audit log, login
throttling), connection data, snippets, TOTP secrets, SSH keys and stored credentials (the latter
only encrypted in the vault).

- **Storage limitation:** audit events are deleted automatically after `AUDIT_RETENTION_DAYS` (default 90), traps (contain source addresses and possibly SNMPv3 user names) after `TRAP_RETENTION_DAYS` (default like audit), monitoring values after `MONITORING_RETENTION_DAYS`.
- **Erasure (GDPR Art. 17):** deleting a user pseudonymises their audit entries (name replaced by a hash, IP addresses removed) and destroys their vault.
- **Access (GDPR Art. 15/20):** each user can export their data as JSON under **Security → My account** (without passwords and private keys).
- **Encrypted backups:** archives optionally with a passphrase (AES-256-GCM); restore and import require the same passphrase.
- **Hardening:** security headers (CSP, HSTS), one-time tickets for WebSocket connections and downloads (no session tokens in URLs or logs), login throttling, IP allowlist.
- **SIEM:** audit events via syslog or webhook to Wazuh or other systems, with raised severity for failed sign-ins.
- **Supply chain:** Dependabot, `cargo audit` and an SBOM are produced in GitHub Actions.
- **Reporting vulnerabilities:** see [SECURITY.md](SECURITY.md) and `/.well-known/security.txt` (RFC 9116).
- Self-hosted, no data transfer to third parties. With OIDC cloud providers or third-party hosting, check data processing agreements (GDPR Art. 28).

## Browser compatibility

| Browser | Linux | Windows | macOS | Minimum version |
|---|---|---|---|---|
| Chrome / Chromium / Edge | yes | yes | yes | 90 |
| Firefox | yes | yes | yes | 88 |
| Safari | – | – | yes | 15 (full screen from 16.4, older with fallback) |

The interface only uses widely supported standards (ES2020, Flexbox/Grid, WebSocket, Canvas). If
the Clipboard API is unavailable (it requires HTTPS or `localhost`), a fallback dialog is shown.

## Development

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

For end-to-end tests, `test/` contains a docker-compose environment with OpenSSH, Nginx, TigerVNC and xrdp.

### Architecture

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
├── i18n.js            Translations de/en/fr and built-in manual
├── icons.js           Lucide icons (embedded)
├── desktop.js         Remote desktop canvas
├── solo.html, solo.js Terminal in a separate browser tab
└── vendor/            xterm.js, qrcode-generator, license files
```

SSH uses libssh2 via the `ssh2` crate; blocking calls run in dedicated threads. RDP runs as a
Tokio task, VNC in its own thread. Both send JPEG tiles (about 15 fps) to the browser via WebSocket.

## Third-party components

| Component | License |
|---|---|
| [xterm.js](https://xtermjs.org) (+ fit and search addons) | MIT |
| [Lucide](https://lucide.dev) icons | ISC |
| [qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator) | MIT |
| [libssh2](https://libssh2.org), [ssh2-rs](https://github.com/alexcrichton/ssh2-rs) | BSD-3-Clause, MIT/Apache-2.0 |
| [IronRDP](https://github.com/Devolutions/IronRDP) (Devolutions) | MIT/Apache-2.0 |
| [russh](https://github.com/Eugeny/russh), russh-sftp | Apache-2.0 |
| [lettre](https://github.com/lettre/lettre) | MIT |
| [rusqlite](https://github.com/rusqlite/rusqlite) (with bundled [SQLite](https://sqlite.org)) | MIT (SQLite: public domain) |
| [axum](https://github.com/tokio-rs/axum), [tokio](https://tokio.rs) | MIT |
| [rustls](https://github.com/rustls/rustls), axum-server, rcgen | MIT/Apache-2.0/ISC |
| RustCrypto (ssh-key, aes-gcm, des, hmac, sha1, sha2) | MIT/Apache-2.0 |
| ldap3, jpeg-encoder | MIT/Apache-2.0 |
| Other crates: see `Cargo.lock` | MIT/Apache-2.0/BSD |
