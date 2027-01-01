# Usage: toolbar and keyboard shortcuts


## Toolbar

| Icon | Function |
|---|---|
| Sidebar panel | Show or hide the sidebar |
| **+ Connection** | Create a new connection (Alt+N) |
| Key | Generate, import and copy SSH keys to servers; certificate authority tab (admins) and SSH CA tab (own certificate; management admins) |
| Network tree | Devices & monitoring window: inventory, SNMP, traps (admins; others read-only) and discovery tab (admins) |
| Lightning bolt | Macros, scripts & Multi-Exec: library on the left (folders, import/export, sharing), on the right run commands, macros and scripts on several devices |
| Drive with arrow | Firmware repository, download addresses, TFTP/SFTP per interface; installation on devices and installation log (admins) |
| Archive box | Backup & archive: full backup and app update (admins), export, archives, restore |
| Scroll | Logging: all app activity (admins only) |
| Shield | Security: account, users and groups, LDAP, SSO, e-mail server, audit log |
| Question mark | User manual (F1) |
| Gear | Settings: all parameters and environment variables (members of an admin group only, hidden for everyone else) |
| **Log out** (red) | Sign out |
| Person with name | User menu: appearance (light / dark / like OS), language, accessibility mode and My account (password, 2FA, data export) |

The icons always sit in the middle of the bar, with the name on the left and the user menu and log out on the right. Every button has a tooltip. In narrow windows "Connection" and "Log out" also show only their icon, and in very narrow windows only the logo is shown on the left.

## Sidebar: connections and devices

Two tabs at the top of the sidebar switch the view:

- **Connections**: the saved SSH, Telnet, RDP and VNC connections in their groups.
- **Devices**: the device tree from *Devices & monitoring* with status dot and AV standard icon. The selector
  above groups by group, AV standard, status or vendor (as in the window). The filter (/) applies to the
  visible tab. The tree reloads every 30 seconds; ↻ reloads at once, ⛶ opens *Devices & monitoring*.

**Clicking a device** opens the saved connection with the same address (with several, the one using the protocol
chosen on the device's *Access* tab first). If there is none, the device's web interface opens, otherwise a new
connection prefilled from its access data, otherwise the device view in the main window. The row tooltip names
the action. On hover, buttons for connection, web interface, new connection and **device data in the main window**
(activity icon, Ctrl+I) appear: a tab with values, reachability and an availability evaluation (24 h, 7/30/90 days,
outages), see [guide 20](guides/20-device-view.md). The device of the active connection or device view is highlighted.

![Sidebar with the Devices tab](../bilder/46-seitenleiste-geraete-en.png)

## Keyboard shortcuts

| Key | Action |
|---|---|
| F1 | Open/close the manual |
| / | Sidebar filter |
| Esc | Close dialog |
| Alt+N / Alt+G | New connection / new group |
| ↑ ↓, Enter | Select and open a connection in the sidebar |
| Ctrl+E / Del | Edit / delete the selected connection |
| Enter / Ctrl+I | Devices tab: connect to the device / show device data in the main window |
| Alt+1 … 9 | Jump to a tab |
| Ctrl+PgUp / PgDn | Previous / next tab |

In remote desktop tabs all keys go to the remote machine. Printable characters are sent
layout-safe as Unicode, key combinations as hardware key codes (RDP: scancodes, VNC: keysyms).

---
[← Back to the manual](README.md)
