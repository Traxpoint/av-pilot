# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> AV Pilot

**[Deutsch](README.md) | [English](README.en.md)**

**AV device connection manager and monitoring for the NETGEAR Align Controller.**

[![Release](https://img.shields.io/github/v/release/Traxpoint/av-pilot?label=Release)](https://github.com/Traxpoint/av-pilot/releases)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue)](LICENSE)

AV Pilot brings everything you need for day-to-day work with AV and network devices into one
web interface: **access** to every device via SSH, Telnet, RDP or VNC right in the browser, a
**device inventory** that detects AV standards such as Dante, NDI, AES67, ST 2110, IPMX or SDVoE,
**monitoring** via SNMP with history, and **e-mail alerts** on SNMP traps. AV Pilot runs as a
Docker container and installs as an `.app` on the **NETGEAR Align Controller (GB406)**. Written in
Rust, it works completely offline.

![Devices & monitoring: device tree with detected AV standards](docs/bilder/08-geraetebaum.png)

<sub>Screenshots show the German interface; the app switches to English automatically for English browsers.</sub>

**Downloads:** [Releases](https://github.com/Traxpoint/av-pilot/releases) ·
**Manual:** [docs/en](docs/en/README.md) · **Changes:** [CHANGELOG](CHANGELOG.md) ·
**Security:** [SECURITY.md](SECURITY.md)

## Contents

- [What AV Pilot does](#what-av-pilot-does)
- [Quick start (Docker)](#quick-start-docker)
- [Installation on the NETGEAR Align Controller](#installation-on-the-netgear-align-controller)
- [Step-by-step guides](#step-by-step-guides)
- [Reference](#reference)
- [Development](#development)
- [License and third-party components](#license-and-third-party-components)

## What AV Pilot does

| Area | Features |
|---|---|
| **Connections** | SSH terminal (Dropbear too), Telnet with auto-login, RDP and VNC as remote desktop in a browser tab; groups, filter, connection test, bastion/ProxyJump, host key checks |
| **Working on devices** | split terminals with broadcast, command snippets, post-login commands, multi-exec on up to 20 devices, SFTP file manager, SSH keys, port forwarding |
| **Device inventory** | device tree with groups and subfolders; detection of NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS and AirPlay with own icon and description |
| **Discovery** | subnet scan with banner detection, SNMP v1/v2c/v3, mDNS/DNS-SD, SAP/SDP and Q-SYS discovery; add hits to the inventory with one click |
| **Monitoring** | periodic SNMP and TCP checks, state in the tree, availability, outages and response time for 24 h to 90 days in an embedded SQLite database with a maintenance view |
| **Alerting** | SNMP trap receiver (v1/v2c/v3), verified traps only, e-mail notification with filters and throttling |
| **Firmware** | firmware store with checksums, read-only TFTP and SFTP servers for distribution to AV devices |
| **Security** | mandatory login, user groups with admin flag, 2FA (TOTP), LDAP/Active Directory, single sign-on (OIDC), encrypted per-user vault, audit log with SIEM export, HTTPS, GDPR features |
| **Interface** | German, English, French; light/dark; fully keyboard operable; multi-LAN for the controller's several network interfaces |

Users without admin rights see devices, state, history and traps read-only. All features in
detail: [feature overview](docs/en/features.md).

## Quick start (Docker)

Ready-made images are available as an `.app` file in the [releases](https://github.com/Traxpoint/av-pilot/releases)
(unzip first). The `.app` is a gzip-compressed `docker save` tarball:

```bash
docker load -i av-pilot-1.33.2.app
docker run -d --name av-pilot \
  -p 8080:8080 \
  -v avpilot-data:/data \
  av-pilot:1.33.2
```

Or build it yourself: `docker build -t av-pilot .`

Then open **`https://localhost:8080`**, accept the self-signed certificate warning once, sign in
with **`admin` / `password`** and choose your own password (the app enforces this on first login).

Recommended for production (all network interfaces, discovery with multicast, firmware servers and
SNMP traps):

```bash
docker run -d --name av-pilot --network host \
  -e TFTP_SERVER=on -e SFTP_SERVER=on \
  -v avpilot-data:/data \
  av-pilot:1.33.2
```

Your own certificate, e.g. from an internal CA:

```bash
docker run -d --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /path/to/certs:/certs:ro \
  -e TLS_CERT=/certs/server.crt -e TLS_KEY=/certs/server.key \
  av-pilot:1.33.2
```

All settings: [configuration](docs/en/configuration.md).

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

## Step-by-step guides

Illustrated guides with numbered markers on screenshots of the running app. They are written in
German for now; the screenshots and step numbers make them easy to follow either way.

| | Guide (German) | Covers |
|---|---|---|
| 1 | [First sign-in and overview](docs/anleitungen/01-erste-anmeldung.md) | sign in, replace the initial password, main window |
| 2 | [Create a connection](docs/anleitungen/02-verbindung-anlegen.md) | set up and open SSH, Telnet, RDP or VNC |
| 3 | [Add a device and use the device tree](docs/anleitungen/03-geraet-anlegen.md) | inventory, groups, AV standards, access |
| 4 | [Find devices on the network](docs/anleitungen/04-discovery-snmp.md) | discovery with SNMP and AV detection |
| 5 | [Set up monitoring](docs/anleitungen/05-monitoring-einrichten.md) | SNMP, TCP check, history |
| 6 | [Receive traps and alert by e-mail](docs/anleitungen/06-traps-und-email.md) | trap receiver, SMTP, filters, test mail |
| 7 | [Maintain the monitoring database](docs/anleitungen/07-datenbank-wartung.md) | size, retention, maintenance, backup |
| 8 | [Users, groups and permissions](docs/anleitungen/08-benutzer-und-rollen.md) | admins, read-only access, visibility |
| 9 | [Change your own password](docs/anleitungen/09-passwort-aendern.md) | password, 2FA, data export |

Inside the app, **F1** opens a short manual in English.

## Reference

| Topic | Contents |
|---|---|
| [Feature overview](docs/en/features.md) | all features in detail |
| [Usage](docs/en/usage.md) | toolbar, keyboard shortcuts |
| [Devices, SNMP and AV standards](docs/en/devices-snmp.md) | detection rules, traps, monitoring database |
| [Firmware distribution and multi-LAN](docs/en/firmware-network.md) | TFTP/SFTP servers, multiple network interfaces |
| [Users, security and privacy](docs/en/users-security.md) | 2FA, LDAP, SSO, vault, team credentials, GDPR |
| [Configuration](docs/en/configuration.md) | environment variables, data directory |
| [Troubleshooting](docs/en/troubleshooting.md) | common problems, supported browsers |

## Development

Requirements: Rust (current stable), `libssh2-1-dev`, `pkg-config`, `libssl-dev`.

```bash
cargo run                    # https://localhost:8080, data in ./data
TLS_MODE=off cargo run       # without TLS: http://localhost:8080
cargo test                   # unit tests
```

Architecture, tests in a container and the end-to-end environment: [development](docs/en/development.md).
Contribution conventions are in [AGENTS.md](AGENTS.md).

## License and third-party components

AV Pilot is licensed under the [GPL-3.0-or-later](LICENSE).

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
