# AV Pilot – Manual (English)

**AV device connection manager and monitoring for the NETGEAR Align Controller.**

Installation and first start are described in the [README](../../README.en.md#quick-start-docker).

## Step-by-step guides

Each guide walks through a task with screenshots of the running app. Numbered red markers show where
to click or what to enter; the numbers match the steps in the text. The same guides are built into the
app: press **F1** and open the **Guides** tab.

| | Guide | Who |
|---|---|---|
| 1 | [First sign-in and overview](guides/01-first-sign-in.md) | everyone |
| 2 | [Create a connection (SSH, Telnet, RDP, VNC)](guides/02-create-connection.md) | everyone |
| 3 | [Add a device and use the device tree](guides/03-add-device.md) | admins |
| 4 | [Find devices on the network (discovery with SNMP)](guides/04-discovery-snmp.md) | admins |
| 5 | [Set up monitoring](guides/05-monitoring.md) | admins |
| 6 | [Receive SNMP traps and alert by e-mail](guides/06-traps-and-email.md) | admins |
| 7 | [Maintain the monitoring database](guides/07-database-maintenance.md) | admins (yellow database icon) |
| 8 | [Users, groups and permissions](guides/08-users-and-roles.md) | admins |
| 9 | [Change your own password](guides/09-change-password.md) | everyone |
| 10 | [Logging: view, filter and archive activities](guides/10-logging.md) | admins |
| 11 | [Thresholds and alerts: monitor and report measured values](guides/11-thresholds-and-alerts.md) | admins |
| 18 | [Create own AV standards](guides/18-own-av-standards.md) | admins |
| 19 | [Load demo scenarios](guides/19-demo-scenarios.md) | admins |
| 20 | [Device data in the main window: values and availability](guides/20-device-view.md) | everyone |
| 21 | [Own certificate authority (CA) for TLS certificates](guides/21-certificate-authority.md) | admins |
| 22 | [Full backup, app update and moving to a new controller](guides/22-backup-and-update.md) | admins |
| 23 | [Install firmware on devices (scheduled, LAN or Wi-Fi)](guides/23-firmware-installation.md) | admins |
| 24 | [Manuals and datasheets for devices](guides/24-manuals.md) | all (maintenance: admins) |
| 25 | [Macros and scripts in Multi-Exec](guides/25-macros-and-scripts.md) | everyone |
| 26 | [Device APIs in Multi-Exec](guides/26-device-apis.md) | admins |
| 27 | [Settings: all parameters in the admin menu](guides/27-settings.md) | admins |
| 28 | [Install AV Pilot on Linux (.deb, .rpm)](guides/28-install-linux.md) | admins |
| 29 | [AV Pilot and the NETGEAR Align AppHub](guides/29-align-apphub.md) | admins |
| 30 | [Set language, color scheme and accessibility](guides/30-personal-settings.md) | all |
| 31 | [Status display for wall and control-room screens](guides/31-status-display.md) | all (display links: admins) |
| 32 | [SSH certificate authority: sign in with short-lived SSH certificates](guides/32-ssh-ca.md) | admins (own certificate: everyone with a role) |
| 33 | [Inventory list by group: count per group, CSV and PDF](guides/33-inventory-list.md) | all |
| 34 | [Setup wizard: first steps as an admin](guides/34-setup-wizard.md) | admins |
| 35 | [Watch streams with VLC: player helper for Windows, macOS and Linux](guides/35-streams.md) | all (maintaining streams: admins) |
| 36 | [Overview, search and quick operation](guides/36-overview-and-operation.md) | all |

**Setup with environment variables** (easier in the admin menu **Settings**, guide 27; otherwise on the Align Controller in the app management):

| No. | Guide | For |
|---|---|---|
| 12 | [Set options with environment variables](guides/12-environment-variables.md) | admins |
| 13 | [Pair a second Align Controller (active-active)](guides/13-active-active.md) | admins |
| 14 | [24/7 operation: heartbeat, clock check, status mail](guides/14-heartbeat-clock.md) | admins |
| 15 | [Secure access: networks, HTTPS, certificate](guides/15-access-https.md) | admins |
| 16 | [Firmware servers and trap reception](guides/16-firmware-traps.md) | admins |
| 17 | [Storage: log archive, retention, SIEM](guides/17-storage-archive-siem.md) | admins |

Typical order for a new installation: **1 → 8** (create users) **→ 4** (find devices) **→ 5** (monitor)
**→ 6** (get alerted) **→ 2** (connections for daily work).

A German version of the manual is in [docs](../README.md).

## Reference

| Topic | Contents |
|---|---|
| [Feature overview](features.md) | all features in detail |
| [Usage](usage.md) | toolbar, keyboard shortcuts |
| [Devices, SNMP and AV standards](devices-snmp.md) | detection rules, traps, monitoring database |
| [Firmware distribution and multi-LAN](firmware-network.md) | TFTP/SFTP servers, multiple network interfaces |
| [Users, security and privacy](users-security.md) | 2FA, LDAP, SSO, vault, GDPR |
| [Configuration](configuration.md) | environment variables, data directory |
| [Troubleshooting](troubleshooting.md) | common problems, supported browsers |
| [Development](development.md) | build, test, architecture |
| [Automated tests](testing.md) | test stages, catalogue, running and adding tests |

## Roles at a glance

| Feature | Admin | User without admin rights |
|---|---|---|
| Create and use own connections | yes | yes |
| Use shared connections | yes | yes (depending on group) |
| View devices & monitoring (tree, state, history, traps) | yes | yes, **read-only** |
| Add, edit, delete devices; SNMP credentials | yes | no |
| Discovery, trap settings, e-mail notification | yes | no (sees recipients only) |
| Database maintenance (yellow database icon) | yes | no |
| Users, groups, LDAP, SSO, audit log | yes | no |
| Logging, admin menu Settings | yes | no (hidden) |
| Upload firmware and install it on devices | yes | no |
| Full backup, restore, demo scenarios | yes | no |
| Manage the certificate authority | yes | no |
| Manage the SSH CA, set up devices | yes | no |
| Issue own SSH certificate | yes | yes (with a role) |
| View manuals | yes | yes (maintained by admins) |
| Macros and scripts, Multi-Exec | yes | yes (device APIs admins only) |
| Acknowledge alerts (alert list, status display) | yes | only in groups with "Allow acknowledging" |
| Own password and 2FA | yes | yes |
