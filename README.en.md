# <img src="static/icon.svg" width="48" align="left" style="margin-right:12px"> AV Pilot

**[Deutsch](README.md) | [English](README.en.md)**

**AV device connection manager and monitoring for the NETGEAR Align Controller.**

> [!IMPORTANT]
> **Align Controller only through the NETGEAR Align AppHub.** The downloads in this repository
> (`.app`/ZIP, container image, Linux packages) **cannot** be installed on the NETGEAR Align Controller.
> Apps for the Align Controller are available **only through the NETGEAR Align AppHub**; AV Pilot is not
> available there yet. The downloads here are for other Docker hosts and Linux computers
> ([details](#installation-on-the-netgear-align-controller)).

[![Release](https://img.shields.io/github/v/release/Traxpoint/av-pilot?label=Release)](https://github.com/Traxpoint/av-pilot/releases)
[![License: GPL-3.0](https://img.shields.io/badge/License-GPL--3.0-blue)](LICENSE)

AV Pilot brings everything you need for day-to-day work with AV and network devices into one
web interface: **access** to every device via SSH, Telnet, RDP or VNC right in the browser, a
**device inventory** that detects AV standards such as Dante, NDI, AES67, ST 2110, IPMX or SDVoE and lighting control such as sACN and Art-Net, classifies codecs and control systems from Crestron (DM NVX), AMX SVSI, Matrox and Lightware,
**monitoring** via SNMP with history, and **e-mail alerts** on SNMP traps. AV Pilot runs as a
Docker container (image in the GitHub Container Registry, prepared for the **NETGEAR Align Controller
(GB406)**) – or without Docker as a **Linux package** (.deb/.rpm). Written in Rust, it works completely offline.

![Devices & monitoring: device tree with detected AV standards](static/help/en/tree.png)

**Downloads:** [Releases](https://github.com/Traxpoint/av-pilot/releases) ·
**Manual:** [docs/en](docs/en/README.md) · **Changes:** [CHANGELOG](CHANGELOG.md) ·
**Security:** [SECURITY.md](SECURITY.md)

## Contents

- [What AV Pilot does](#what-av-pilot-does)
- [Quick start (Docker)](#quick-start-docker)
- [Installation on Linux (.deb, .rpm)](#installation-on-linux-deb-rpm)
- [Installation on the NETGEAR Align Controller](#installation-on-the-netgear-align-controller)
- [Step-by-step guides](#step-by-step-guides)
- [Reference](#reference)
- [Development](#development)
- [License and third-party components](#license-and-third-party-components)

## What AV Pilot does

| Area | Features |
|---|---|
| **Connections** | SSH terminal (Dropbear too), Telnet with auto-login, RDP and VNC as remote desktop in a browser tab; groups, filter, connection test, bastion/ProxyJump, host key checks |
| **Working on devices** | split terminals with broadcast, macro and script library with folders (import/export as .txt, .json or without extension), post-login commands, multi-exec on up to 20 devices, SFTP file manager, SSH keys, port forwarding |
| **Device inventory** | fixed maximum of **500 devices** (counter "x / 500"); device tree with groups and subfolders; detection of NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS and AirPlay plus lighting control (sACN, Art-Net, RDM/RDMnet, OSC, KiNET, MA-Net) and the codecs/control systems of Crestron NVX, AMX SVSI, Matrox and Lightware, plus AES70/OCA, PTP, ST 2022, JPEG XS, SRT, ONVIF, PJLink, VISCA over IP, Google Cast, UPnP/SSDP, LLDP, PosiStageNet, RTP-MIDI, Ember+, MVR-xchange and KNXnet/IP – each with own icon and description, plus the **version/variant** where detectable (e.g. NDI 6, NDI\|HX3, Dante in AES67 mode, Milan, ST 2110-20/-30, IS-05 v1.1, ONVIF profile, PJLink class, PTP profile, Art-Net 4, KNX routing/tunnelling); **own standards** with name and detection features (ports, mDNS, MAC prefix, keywords, sysObjectID, HTTP); device tree also as **Devices** tab in the sidebar, one click connects; **device data in the main window** as a tab: values, reachability and availability evaluation (24 h/7/30/90 days, outages, MTTR/MTBF); Devices & monitoring as its own movable, resizable window (minimize, maximize) next to which the app stays usable; **status display** `/status` for wall and control-room screens with a revocable display link and 26 widgets (availability, outage timeline, temperatures, PoE, PTP, projectors …), chosen per user and per display link; **inventory list by group** with counts per group, as CSV (Excel) or PDF |
| **Discovery** | tab in the Devices & monitoring window: subnet scan with banner detection, SNMP v1/v2c/v3, mDNS/DNS-SD, SAP/SDP and Q-SYS discovery; over LAN and Wi-Fi at once; add hits to the inventory with one click |
| **Monitoring** | periodic SNMP and TCP checks, reachability check for every device (green/red dot in the tree), availability, outages and response time for 24 h to 90 days in an embedded SQLite database with a maintenance view |
| **Logging** | all app activities in a log viewer (admins only): filter by category, level, event type, user and text, "only entries of the same kind" with one click, live view, CSV/JSONL export; at most 30 days or 1 GB, older logs gzip-compressed to a USB drive or additional SSD |
| **Thresholds & alerts** | SNMP values (CPU, RAM, flash, temperature, fans, power supplies, bandwidth, errors, multicast, PoE, IGMP, PTP) with warning/critical thresholds, templates per device type (switch, audio, video, DSP, server), polling interval globally, per group or per device; alerts in the app and by e-mail with hysteresis and throttling, maintenance mode |
| **Alerting** | SNMP trap receiver (v1/v2c/v3), verified traps only, e-mail notification with filters and throttling |
| **Firmware** | firmware store with checksums, read-only TFTP and SFTP servers per network interface for distribution to AV devices; **installation on devices** via SSH or HTTP API, right away or scheduled, over LAN or Wi-Fi, with installation log |
| **Watch streams** | video and audio streams per device (NMOS, ONVIF, SAP/SDP, NDI, manual) in **VLC** on your own computer with one click; the matching player helper for Windows, macOS or Linux is offered as a ZIP with installer and offers VLC if it is missing |
| **Manuals** | datasheets and manuals per manufacturer and model as a device tab, also available offline |
| **Security** | mandatory login, user groups with admin flag, 2FA (TOTP), LDAP/Active Directory, single sign-on (OIDC), encrypted per-user vault, audit log with SIEM export, HTTPS, GDPR features |
| **Backup & update** | encrypted full backup (download, USB/SSD, restore, move to new hardware); automatic backup before every update with waiting mode until it is done; export and archives of the connection data |
| **Certificates** | own certificate authority (X.509) for the web interface and for devices, no more browser warnings; **SSH CA** with short-lived SSH certificates per role and host certificates for devices with OpenSSH |
| **Demo scenarios** | ready-made sample installations (control room, TV station, conference, arena …) with simulated devices, history and alerts for demos and training |
| **Settings** | admin menu with every app parameter, including all environment variables: source (default/environment/admin menu), validation, restart with one click; network access changes must be confirmed after the restart, otherwise the old values come back |
| **Setup wizard** | takes admins through the operating conditions and first settings after their first sign-in (second admin + 2FA, external backup, e-mail alerts, network, devices, monitoring, traps); checks for each step itself what is already done, can be reopened any time under Settings → More settings in the app |
| **Interface** | German, English, French, Italian, Polish, Spanish, Czech, Danish, Swedish, Finnish, Dutch; light/dark/like OS and accessibility mode (high contrast, terminal for screen readers), all per user in the user menu ([guide 30](docs/en/guides/30-personal-settings.md)); fully keyboard operable; multi-LAN for the controller's several network interfaces, Wi-Fi included |

Users without admin rights see devices, state, history and traps read-only; see
[roles at a glance](docs/en/README.md#roles-at-a-glance). All features in detail:
[feature overview](docs/en/features.md).

## Quick start (Docker)

From v1.61.0 ready-made images are in the GitHub Container Registry (`ghcr.io/traxpoint/av-pilot`, linux/amd64):

```bash
docker run -d --restart unless-stopped --name av-pilot \
  -p 8080:8080 \
  -v avpilot-data:/data \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

Without registry access (offline) the same image is available as an `.app` file in the
[releases](https://github.com/Traxpoint/av-pilot/releases) (unzip first). The `.app` is a gzip-compressed
`docker save` tarball for any Docker host: `docker load -i av-pilot-<version>.app`, then start it as above
with `av-pilot:<version>`.

**Verify the signature** (from v1.61.0): the images are signed with [cosign](https://github.com/sigstore/cosign).
The public key is [`cosign.pub`](cosign.pub) (SHA-256 of the key
`7778af8abc007827660c0dcbc9405f84f2370c6494b43323a71b80254ed164ef`). Insert the digest from
`av-pilot-<version>-image.txt` in the release:

```bash
cosign verify --key cosign.pub --insecure-ignore-tlog=true ghcr.io/traxpoint/av-pilot@sha256:<digest>
```

Or build it yourself: `docker build -t av-pilot .`

For 24/7 operation enable NTP on the Align Controller and optionally set an external heartbeat
(`HEARTBEAT_URL`); AV Pilot monitors itself and reports faults by e-mail
([24/7 operation](docs/en/devices-snmp.md#247-operation-and-self-monitoring)). With a
second Align Controller, two instances run as an active-active pair (`PEER_URL`, `PEER_KEY`,
[redundancy](docs/en/devices-snmp.md#active-active-redundancy-second-align-controller-since-v140)).

Then open **`https://localhost:8080`**, accept the self-signed certificate warning once, sign in
with **`admin` / `password`** and choose your own password
([guide 1](docs/en/guides/01-first-sign-in.md)).

Recommended for production (all network interfaces, discovery with multicast, firmware servers and
SNMP traps):

```bash
docker run -d --restart unless-stopped --name av-pilot --network host \
  -e TFTP_SERVER=on -e SFTP_SERVER=on \
  -v avpilot-data:/data \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

Your own certificate, e.g. from an internal CA:

```bash
docker run -d --restart unless-stopped --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /path/to/certs:/certs:ro \
  -e TLS_CERT=/certs/server.crt -e TLS_KEY=/certs/server.key \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

Log archive on a USB drive or additional SSD (writable for UID 10001, see
[guide 10](docs/en/guides/10-logging.md#mount-external-storage-usb-drive-additional-ssd)):

```bash
docker run -d --restart unless-stopped --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /media/usb:/archive \
  ghcr.io/traxpoint/av-pilot:1.63.0
```

All settings: [configuration](docs/en/configuration.md).

## Installation on Linux (.deb, .rpm)

Since v1.60 every [release](https://github.com/Traxpoint/av-pilot/releases) ships, next to the container image,
AV Pilot as a Linux package – no Docker, same features:

| System | File | Installation |
|---|---|---|
| Debian, Ubuntu | `av-pilot_<version>-1_amd64.deb` | `sudo apt install ./av-pilot_<version>-1_amd64.deb` – service `av-pilot` runs right away |
| Red Hat, Rocky, Alma, Fedora | `av-pilot-<version>-1.x86_64.rpm` | `sudo dnf install ./av-pilot-<version>-1.x86_64.rpm` – service `av-pilot` runs right away |
| other Linux (x86_64, glibc ≥ 2.28) | `av-pilot-<version>-linux-x86_64.tar.gz` | extract, `./av-pilot-starten.sh` |

Then open `https://<computer>:8080` and sign in with `admin` / `password`. Data in `/var/lib/av-pilot`,
settings in `/etc/av-pilot/av-pilot.env`. **AV Pilot** appears in the application menu of KDE, GNOME and XFCE
(opens the interface in the browser; tar.gz: run `./install-desktop.sh` once). Windows and macOS: use Docker (Docker Desktop) with the container image, see the
[quick start](#quick-start-docker). Step by step: [guide 28](docs/en/guides/28-install-linux.md).

## Installation on the NETGEAR Align Controller

The Align Controller (GB406) is a Docker appliance; every app runs in its own Docker container and is
managed under **Apps** (Align AppHub). Third-party apps need the controller's app license after the first
3 months (*Settings → Configuration → App Licenses*).

**Status: AV Pilot is not yet in the Align AppHub and therefore cannot be installed on the controller
yet.** **v1.61.0 is the first version that meets the Align AppHub's technical requirements for app
images** ([guide 29](docs/en/guides/29-align-apphub.md)). Earlier
versions do not meet them. The controller only accepts packages generated by NETGEAR's Align AppHub itself (*Export as USB
Installed Image*, its own encrypted format). The `.app` file from the releases is a plain Docker image and
is rejected under **Apps → Offline Install** with "Unable to install application" (tested on a GB406,
December 2026).

Every release provides the container image `ghcr.io/traxpoint/av-pilot:<version>` (linux/amd64);
reference and sha256 digest are in the release notes and in `av-pilot-<version>-image.txt`.
Until AV Pilot is available in the AppHub, run it on another computer in the same network
([Linux package](#installation-on-linux-deb-rpm) or Docker).

`app.json` describes ports, volume and environment variables.
Since v1.59 every environment variable can also be set in the admin menu **Settings** (gear icon),
without the controller's app management ([guide 27](docs/en/guides/27-settings.md)).
Which options are set via environment variables, and how, is shown in
[guide 12](docs/en/guides/12-environment-variables.md).
**Update:** first create and download a full backup under **Backup & archive**, then install the new
version over the **existing** app (do not uninstall it first). At its first start the new version backs up
the old data automatically and then takes it over. Steps, checks and the way back:
[guide 22](docs/en/guides/22-backup-and-update.md).

Build the `.app` file (for Docker hosts without registry access) yourself:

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

Each guide shows the workflow with screenshots of the running app; numbered red markers show where to
click or what to enter. The same illustrated guides are built into the app: press **F1** and open the
**Guides** tab (in the interface language, following the browser language).

| | Guide | Covers |
|---|---|---|
| 1 | [First sign-in and overview](docs/en/guides/01-first-sign-in.md) | sign in, replace the initial password, main window |
| 2 | [Create a connection](docs/en/guides/02-create-connection.md) | set up and open SSH, Telnet, RDP or VNC |
| 3 | [Add a device and use the device tree](docs/en/guides/03-add-device.md) | inventory, groups, AV standards, access |
| 4 | [Find devices on the network](docs/en/guides/04-discovery-snmp.md) | discovery with SNMP and AV detection |
| 5 | [Set up monitoring](docs/en/guides/05-monitoring.md) | SNMP, TCP check, history |
| 6 | [Receive traps and alert by e-mail](docs/en/guides/06-traps-and-email.md) | trap list, trap settings, e-mail server, filters |
| 7 | [Maintain the monitoring database](docs/en/guides/07-database-maintenance.md) | size, retention, maintenance, backup |
| 8 | [Users, groups and permissions](docs/en/guides/08-users-and-roles.md) | admins, read-only access, visibility |
| 9 | [Change your own password](docs/en/guides/09-change-password.md) | password, 2FA, data export |
| 10 | [Logging](docs/en/guides/10-logging.md) | log viewer with filters, 30 days / 1 GB, archive to USB/SSD |
| 11 | [Thresholds and alerts](docs/en/guides/11-thresholds-and-alerts.md) | measured values, templates per device type, intervals, alert mails |
| 12 | [Options via environment variables](docs/en/guides/12-environment-variables.md) | where and how to enter them on the Align Controller, value format, checking the effect |
| 13 | [Pair a second Align Controller](docs/en/guides/13-active-active.md) | active-active with `PEER_URL`, `PEER_KEY`, `PEER_TRAPS` |
| 14 | [24/7 operation](docs/en/guides/14-heartbeat-clock.md) | external heartbeat, clock check, daily status mail |
| 15 | [Secure access](docs/en/guides/15-access-https.md) | `WEB_ALLOW`, HTTPS, own certificate, forwarding |
| 16 | [Firmware servers and trap reception](docs/en/guides/16-firmware-traps.md) | TFTP/SFTP, trap port 162 → 1162 |
| 17 | [Storage, archive, SIEM](docs/en/guides/17-storage-archive-siem.md) | archive drive `/archive`, retention, size limits, SIEM |
| 18 | [Own AV standards](docs/en/guides/18-own-av-standards.md) | name, detection features (ports, mDNS, MAC, keywords, sysObjectID, HTTP), test |
| 19 | [Demo scenarios](docs/en/guides/19-demo-scenarios.md) | control room, TV broadcaster, conference, arena and more with simulated devices, history and alerts |
| 20 | [Device data in the main window](docs/en/guides/20-device-view.md) | values, reachability, availability over 24 h/7/30/90 days, outages, MTTR/MTBF |
| 21 | [Own certificate authority](docs/en/guides/21-certificate-authority.md) | TLS certificates for web interface and devices, distribute the root certificate, CSR, PKCS#12, expiry warning |
| 22 | [Full backup and app update](docs/en/guides/22-backup-and-update.md) | back up all data encrypted, update without data loss, restore, move to a new controller |
| 23 | [Install firmware on devices](docs/en/guides/23-firmware-installation.md) | up to 5 versions per device type, install command via SSH or manufacturer API now or scheduled, over LAN or Wi-Fi, installation log with export |
| 25 | [Macros and scripts](docs/en/guides/25-macros-and-scripts.md) | keep command sequences and scripts in folders, import/export (.txt, .json, no extension), run them with Multi-Exec |
| 26 | [Device APIs](docs/en/guides/26-device-apis.md) | send messages to vendor APIs (Lightware LW3, SVSI, Crestron REST, HTTP/NMOS) and see the replies; setup hints, automatic setup |
| 27 | [Settings in the admin menu](docs/en/guides/27-settings.md) | set every parameter and environment variable in the interface, restart, confirm network changes |
| 28 | [Installation on Linux](docs/en/guides/28-install-linux.md) | without Docker: .deb/.rpm packages with systemd service, tar.gz, update |
| 31 | [Status display](docs/en/guides/31-status-display.md) | devices and AV LAN per network interface with open alerts as an accessible full-screen page for wall and control-room screens; display link without sign-in, acknowledging with your own sign-in; widgets chosen per user |
| 32 | [SSH certificate authority](docs/en/guides/32-ssh-ca.md) | short-lived SSH certificates instead of passwords, roles per user group, set up devices (OpenSSH) automatically, host certificates instead of trust on first use |
| 33 | [Inventory list by group](docs/en/guides/33-inventory-list.md) | all devices broken down by group name with count and state per group; selectable columns, export as CSV (Excel) and print/PDF |
| 34 | [Setup wizard](docs/en/guides/34-setup-wizard.md) | first steps as an admin: operating conditions, second admin, backup, e-mail, network, devices, monitoring, traps |
| 35 | [Watch streams with VLC](docs/en/guides/35-streams.md) | play streams per device from NMOS, ONVIF, SAP/SDP or entered manually in VLC with one click; set up the player helper for Windows, macOS and Linux |
| 24 | [Manuals and datasheets](docs/en/guides/24-manuals.md) | datasheets/manuals per manufacturer and model, bandwidth-limited download, available offline |

<table>
<tr>
<td width="33%"><a href="docs/en/guides/03-add-device.md"><img src="static/help/en/dev-new.png" alt="Add a device"></a><br><sub>Add a device</sub></td>
<td width="33%"><a href="docs/en/guides/05-monitoring.md"><img src="static/help/en/monitor.png" alt="Monitoring with history"></a><br><sub>Monitoring with history</sub></td>
<td width="33%"><a href="docs/en/guides/04-discovery-snmp.md"><img src="static/help/en/disc2.png" alt="Discovery"></a><br><sub>Discovery with SNMP</sub></td>
</tr>
</table>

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
test/run.sh                  # all automated tests (unit, API, protocols, simulators, browser)
```

Automated tests: [testing](docs/en/testing.md).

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

The complete licence and copyright notices of all included components are in
[`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt) (generated with `scripts/third-party-licenses.py`). The file also ships
in the container image (`/licenses/`), in the Linux packages (`/usr/share/doc/av-pilot/`) and is linked in the UI
under Help → About.
