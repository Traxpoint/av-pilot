# Feature overview

All features of AV Pilot in detail.


## Connections and protocols
- **SSH terminal** in the browser (xterm.js) with password or key login (Ed25519/RSA). Compatible with OpenSSH and Dropbear (embedded Linux, AV devices).
- **Telnet** with automatic login (`login:`/`password:`). The app warns before connecting and the tab shows a red banner, because Telnet sends everything in plain text.
- **RDP** (IronRDP, NLA/CredSSP + TLS, IPv4 and IPv6) and **VNC** (own RFB implementation for 3.3, 3.7 and 3.8, with and without password) as remote desktop in a browser tab, with mouse, keyboard, Ctrl+Alt+Del and full screen. Clipboard with VNC only. The RDP keyboard layout follows the browser language (unknown: German).
- **Running sessions** (terminal, Telnet, RDP, VNC) end when the sign-in ends: on sign-out, after expiry, or when a password change ends the session. If the browser cannot keep up with heavy output, the device is slowed down instead of memory growing.
- **Bastion / ProxyJump:** SSH through a jump host (one level). Works for terminal, SFTP, forwards and tests.
- **Groups, colours, notes** and a filter in the sidebar; **test connection** before saving.
- **Host key verification** with trust on first use (`data/known_hosts`) and a warning on mismatch.
- **RDP certificate verification** with trust on first use (`data/rdp_known_hosts.json`): if the server's key changes, the app aborts before signing in, so a man-in-the-middle never sees the password. Admins reset the stored key in the connection dialog (**Forget server key**, also works for SSH).

## Working in the terminal
- **Split view** with up to four terminals per tab, **broadcast** input to all terminals.
- **Search** the terminal history and **export** it as a text file; font size, full screen and opening in a separate browser tab (solo view).
- **Macros & scripts:** library with folders and subfolders, search, rename/move by drag & drop, description, own variables `{NAME}` and placeholders `{host}`, `{username}`, `{port}`. Macros run line by line, scripts as a whole (`#!` picks the interpreter). Import and export as `.txt` (with header lines), `.json` (structured, also whole folders) or without extension (content only). Own entries are private and can be shared with everyone or (admins) with user groups – others may then run and copy them. Guide: [Macros & scripts](guides/25-macros-and-scripts.md).
- **Device APIs in Multi-Exec (admins):** send messages to Lightware LW3 (TCP 6107), SVSI N-Series (TCP 50002), Crestron REST (CresNext, HTTPS with login), HTTP/REST or NMOS (optional Basic Auth) and simple TCP text interfaces and see the reply to each message; up to 20 devices and 50 messages at once. Type from the detected platform or by hand; hints what to set on the device; automatic setup (find port/TLS, store, test) without changing the device; for Crestron, optionally switch authentication on via the SSH console (with confirmation). Guide: [Device APIs](guides/26-device-apis.md).
- **Post-login commands:** commands stored per connection that run automatically after login.
- **Multi-exec:** run commands, macros or scripts from the library (left in the dialog) in parallel on up to 20 SSH devices, with results per device: success only on exit status 0 (the last line counts), output and error output shown separately, 1 MB each. A command may run for at most `MULTIEXEC_TIMEOUT` seconds (default 60), after that it is shown as stopped.

## Files, keys, network
- **SFTP file manager:** browse, upload, download, rename, delete, create folders. Files up to 512 MB are streamed in both directions; a cancelled upload leaves no partial file. Actions in quick succession share one SSH sign-in (up to 45 s after the last action).
- **Key management:** generate or import Ed25519/RSA keys, install the public key on a server with one click (like `ssh-copy-id`).
- **Port forwarding:** local (`-L`), remote (`-R`) and dynamic (`-D`, SOCKS5), optionally with autostart. Regular users bind to `127.0.0.1` only; network addresses (e.g. `0.0.0.0`) are reserved for admins (`FORWARD_PUBLIC`) and accept clients from `FORWARD_ALLOW` only. A SOCKS5 proxy on a network address requires a username and password; after 5 wrong attempts the source address is refused for 60 seconds. Stopping a forward (or signing out) also ends its open connections. Per forward at most 64 simultaneous connections, idle connections end after 2 hours.
- **Network discovery** (admins): subnet scan for SSH, Telnet, RDP and VNC with banner detection, optionally via a specific controller interface; add hits as connections with one click. Optional SNMP v1/v2c/v3 and detection of AV standards (NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay) and lighting control (listening to sACN, Art-Net via ArtPoll, RDM/RDMnet, OSC, KiNET, MA-Net) and of codecs and control systems (Crestron NVX and control processors via autodiscovery/CIP, AMX SVSI via the N-Series API, AMX NetLinx via beacon/ICSP, Lightware via LW3, Matrox via MAC vendor/mDNS/NMOS) and further standards (listening for PTP, ONVIF via WS-Discovery, PJLink, VISCA over IP, KNXnet/IP, UPnP/SSDP, LLDP via SNMP, PosiStageNet, Ember+, AES70, Google Cast, RTP-MIDI, MVR-xchange, ST 2022, JPEG XS, SRT); also the version or variant of the standards (NDI 5/6/HX/Bridge, Dante AES67/DDM, Milan, ST 2110 parts, NMOS IS-xx, ONVIF profiles, PJLink class, PTP profile, RDMnet, Art-Net 3/4, KNX routing/tunnelling).
- **Devices & monitoring** (admins edit, everyone else read-only): device inventory (fixed maximum of 500 devices, counter "x / 500") as a tree with encrypted SNMP/login credentials, SNMP polling and trap reception (v1/v2c/v3).
- **Multi-LAN:** bind outgoing connections to an interface; restrict the web UI and firmware servers to specific networks.

## Firmware for AV devices
- **Firmware repository** with device type, version, SHA-256 checksum and a recommended version (`current`) per device type.
- **TFTP server** (read-only) and **SFTP server** (read-only, login with app user or own SSH key; users with 2FA only by key, same login throttling as the web UI, only the firmware visible to that user) to distribute files to devices.
- The firmware dialog shows the **download addresses** per interface and ready-to-copy TFTP/SFTP URLs.
- **Firmware installation** (admins, tab in the firmware dialog): up to 5 versions per device type; install command via SSH or HTTP API (templates with placeholders) right away or scheduled on selected devices, over LAN or Wi-Fi; TFTP/SFTP start by themselves when needed; every installation in the **installation log**, exportable as CSV, JSONL or .log ([guide 23](guides/23-firmware-installation.md)).

## Security and administration
- **Sign-in is mandatory.** Local users with password and/or **TOTP 2FA**, **LDAP/Active Directory** and **single sign-on via OIDC** (Keycloak, Authentik, Entra ID).
- **User groups** with admin rights; connections can be shared per group.
- **Encrypted vault:** credentials encrypted per user with AES-256-GCM; the key is held in memory only.
- **Team credentials:** team members can use stored credentials without seeing them.
- **HTTPS** by default (self-signed or your own certificate), automatic redirect from `http://`.
- **Audit log** with user, time and client IP; export to a **SIEM** (syslog/Wazuh, webhook).
- **Logging** (admins only): all app activities (sign-ins, sessions with duration, changes, device status, traps, firmware, scans, maintenance, system messages) in a log viewer with filters by time range, level, category, event type, user and text; live view, CSV/JSONL export; at most 30 days or 1 GB; gzip-compressed archiving to a USB drive or additional SSD ([guide 10](guides/10-logging.md)).
- **Thresholds & alerts:** SNMP values (CPU, RAM, storage/flash, temperature, fans, power supplies, utilisation, errors, multicast, PoE, IGMP querier, PTP) with warning/critical thresholds, hysteresis and debouncing; templates per device type, own rules and OIDs; polling interval globally, per group or per device; alerts with acknowledgement in the app and as digest e-mail; maintenance mode per device ([guide 11](guides/11-thresholds-and-alerts.md)).
- **Status display** `/status`: devices and AV LAN per network interface (link, speed, devices, alerts) with open alerts as a full-screen page for wall and control-room screens, accessible (symbol + text, text size, high contrast, keyboard, screen readers); revocable read-only **display link** without sign-in, restrictable to addresses/interfaces; acknowledging with your own sign-in; group right **acknowledge alerts** without admin rights; 26 widgets (availability, outage timeline, temperatures, PoE, PTP, projectors …), selection, order and width per user and per display link ([guide 31](guides/31-status-display.md)).
- **Inventory list by group** (Devices & monitoring → Inventory, for everyone signed in): all devices broken down by group name (each group path separately or top level only), count and state per group with total, group and filter selectable, optional columns (firmware, serial number, notes …); export as CSV for Excel (semicolon, UTF-8 with BOM, formula protection) and print/PDF ([guide 33](guides/33-inventory-list.md)).
- **GDPR features:** retention period, pseudonymisation, data export, encrypted backups.
- **Own certificate authority** (admins, key management → certificate authority): X.509 CA with name constraints, certificate for the web interface (no restart, renewed automatically) and certificates for devices by form or CSR; root certificate at `/ca.crt` ([guide 21](guides/21-certificate-authority.md)).
- **SSH certificate authority** (key management → SSH CA): short-lived OpenSSH user certificates (own up to 168 h, for connections from AV Pilot a few minutes, per signed-in user), principals per user group with optional address restriction, optionally only with a second factor; host certificates for devices (strict mode without trust on first use), device setup by script (`TrustedUserCAKeys`, `HostCertificate`, `RevokedKeys`), revocation list, log ([guide 32](guides/32-ssh-ca.md)).
- **Admin menu Settings** (admin groups only): all parameters and environment variables in the interface, precedence admin menu > environment > default, validation on save, restart with one click, lock-out protection ([guide 27](guides/27-settings.md)).
- **Setup wizard** (admin groups only): opens after the first sign-in, shows the operating conditions (version, AppHub, network mode, device cap, free space) and nine steps with live status (second admin + 2FA, external backup, e-mail alerts, network, devices, monitoring, traps, extras); "don't show again", reopen under Settings → More settings in the app ([guide 34](guides/34-setup-wizard.md)).
- **Demo scenarios** (admins): 9 ready-made sample installations with simulated devices, history, alerts and traps; demo devices are never polled over the network and send no e-mails ([guide 19](guides/19-demo-scenarios.md)).
- **Watch streams** (device tab): video and audio streams from NMOS, ONVIF, SAP/SDP, NDI or entered by hand, played in VLC on your own computer with one click; player helper for Windows, macOS and Linux as a ZIP ([guide 35](guides/35-streams.md)).
- **Acknowledging alerts:** acknowledging checks the device again right away; once all alerts of a device are acknowledged it shows blue with a double check ("Acknowledged") without hiding its state; note when acknowledging, "Acknowledge all shown"; alert symbol also in the device tree, sidebar, device view and inventory list.
- **Quick operation:** state of all devices on the start page, alert count in the tab title, search with Ctrl+K, multiple selection in the device tree, delete with undo ([guide 36](guides/36-overview-and-operation.md)).
- **Automatic port choice:** if ports are taken at start, AV Pilot picks free ones (`PORT_AUTO`) and explains in the setup wizard what to change on the devices.
- **Export and archive** as JSON; archives always encrypted with a passphrase.
- **Full backup** (admins only): all data (users, connections, vaults, keys, CA, device inventory, optionally monitoring history, firmware, app log) in one AES-256-GCM encrypted file; download, copy to USB/SSD, upload and restore with automatic restart. Before every app update AV Pilot backs up the old state automatically; until the backup is done it runs in waiting mode (`/health` answers, sign-in blocked), and a failed backup prevents a start with unsaved data ([guide 22](guides/22-backup-and-update.md)). Manuals are optional (with No, the links are removed in the backup).
- **Manuals & datasheets** (device tab): documents per manufacturer/model by address (background download, one file at a time, bandwidth-limited, storage limits) or upload, links to support pages; the app does not search the internet by itself ([guide 23](guides/24-manuals.md)).

## Interface
- Languages **German, English, French, Italian, Polish, Spanish, Czech, Danish, Swedish, Finnish, Dutch** (fixed per user or automatic from the browser language; also the F1 help with its pictures).
- **User menu** in the top bar: appearance light, dark or like OS and **accessibility mode** (high contrast, clear focus outlines, terminal for screen readers, larger click targets, no animations); language and appearance per user, stored with the account; consistent [Lucide](https://lucide.dev) icons.
- **Password fields** with an eye (plain text for at most 30 seconds) and instant comparison of the repeat field (✓/✗).
- Resizable sidebar that can be hidden and docked left or right.
- Fully **keyboard** operable; built-in manual via **F1**.
- Runs completely **offline**: all libraries and icons are embedded.

## Installation and operation
- **Linux packages** (.deb, .rpm, .tar.gz) with a systemd service and a **container image** `ghcr.io/traxpoint/av-pilot` (linux/amd64, signed with cosign) with every release ([guide 28](guides/28-install-linux.md)). AV Pilot gets onto the NETGEAR Align Controller only through the NETGEAR Align AppHub ([guide 29](guides/29-align-apphub.md)).
- **Reverse proxy:** interface under a sub-path (`BASE_PATH` or `X-Forwarded-Prefix`); `/health` as a simple liveness check, `/healthz` with the state of the checks (details only for signed-in admins).
- **Without host network** (`NETWORK_MODE`): detects container networks by itself, then skips multicast detection and shows a hint.

---
[← Back to the manual](README.md)
