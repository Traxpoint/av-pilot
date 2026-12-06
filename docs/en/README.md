# AV Pilot – Manual (English)

**AV device connection manager and monitoring for the NETGEAR Align Controller.**

Installation and first start are described in the [README](../../README.en.md#quick-start-docker).

## Step-by-step guides

The illustrated guides are currently available in German only. Every step is marked with a
numbered red frame on a screenshot, so they are easy to follow without reading every word.

| | Guide (German) | Covers |
|---|---|---|
| 1 | [First sign-in and overview](../anleitungen/01-erste-anmeldung.md) | sign in, replace the initial password, main window |
| 2 | [Create a connection](../anleitungen/02-verbindung-anlegen.md) | SSH, Telnet, RDP, VNC |
| 3 | [Add a device and use the device tree](../anleitungen/03-geraet-anlegen.md) | inventory, groups, AV standards, access |
| 4 | [Find devices on the network](../anleitungen/04-discovery-snmp.md) | discovery with SNMP |
| 5 | [Set up monitoring](../anleitungen/05-monitoring-einrichten.md) | SNMP, TCP check, history |
| 6 | [Receive traps and alert by e-mail](../anleitungen/06-traps-und-email.md) | trap receiver, SMTP |
| 7 | [Maintain the monitoring database](../anleitungen/07-datenbank-wartung.md) | admins only (yellow database icon) |
| 8 | [Users, groups and permissions](../anleitungen/08-benutzer-und-rollen.md) | admins and read-only users |
| 9 | [Change your own password](../anleitungen/09-passwort-aendern.md) | password, 2FA |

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
| Own password and 2FA | yes | yes |
