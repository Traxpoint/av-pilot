# 31 · Status display for wall and control-room screens

The state of all devices and of the AV LAN per network interface, with the open alerts, on one full-screen page –
also on a screen without sign-in through a **display link**. The guide is also in the app: **F1** → **Guides** →
*Status display for wall and control-room screens*.

The page is at `/status` (with `BASE_PATH` set, at `<BASE_PATH>/status`) and refreshes itself every 10 seconds. It is
built for large screens and distance: large text, high contrast, every state as a symbol **and** text (never by colour
alone), fully keyboard-operable and labelled for screen readers.

## Reading the status display

![Status display](../../bilder/73-statusanzeige-en.png)

1. **Overall state** at the top: *All OK*, *Warnings* or *n problem(s)*. The number of open critical alerts is also in
   the browser tab title.
2. **Overview**: devices in total, reachable, unreachable, unknown/stale plus open critical alerts and warnings.
3. **Network interfaces**: per LAN/Wi-Fi interface the LAN name and VLAN IDs (see below; without a name the
   interface name such as `eth0`), the link state and speed (from the operating system), addresses,
   number of devices and alerts. AV Pilot assigns devices by their configured interface, otherwise by the matching
   subnet; the rest is listed under *Without interface*. An interface set on devices but missing on the host is shown with
   a warning. Click or Enter on an interface shows only its devices and alerts; click again to clear the filter.
4. **Devices**: problems first; *Only problems* hides reachable devices.
5. **Open alerts**: unacknowledged first, with device, value, duration and acknowledgement. Acknowledged alerts have a
   blue stripe. When all open alerts of a device are acknowledged, its tile (and the LAN, if otherwise fine) turns blue
   with "Alert acknowledged"; the state (reachable/unreachable) stays unchanged above it. Acknowledging checks the
   device again right away (since v1.91).
6. **Controls** at the top right: pause/resume refresh, text smaller/larger (75–250 %), colour scheme *Dark*, *Light*
   or *High contrast*, full screen. The browser remembers these settings.

If the connection to AV Pilot is lost, a red notice with the time appears and the display fades. Screen readers
announce new critical alerts automatically. The page follows the system settings for *reduce motion* and *high
contrast* (Windows).

**Open the status display:** *Devices & monitoring* → **Status display** → **Open status display**. It opens in a new
tab with your own sign-in – this works for all users.

## Choosing widgets (since v1.79)

![Status display with own widgets](../../bilder/86-widgets-en.png)

The status display consists of **widgets**. The standard is the view described above (summary, network
interfaces, open alerts, devices). Each user can put together their own selection; it is stored **with the user
account** and applies in every browser.

| Group | Widgets |
|---|---|
| Availability and alerts | Availability (1/7/30 days, downtime, MTTR, per LAN), outages in the last 24 h (timeline), alert history (24 h, critical/warning), recently resolved alerts, latest SNMP traps, top 5 problem devices (7 days) |
| SNMP values | Temperatures, PoE budget, port utilisation, PTP clock (grandmaster, offset), multicast/IGMP (querier, groups), CPU/memory/storage |
| Overview | Devices by AV standard, devices by room/group, new devices (7 days, also unknown trap senders), projectors and displays (PJLink: power, lamp hours, errors, input), maintenance windows |
| Operations (admins only) | Firmware installations, system health of the app, active-active partner, notification queue, certificates (own CA) |

Widgets without data say why (e.g. "No measurements – the devices do not provide these values via SNMP"). Only
admins see the operations widgets; they never appear on display links.

![Managing widgets](../../bilder/87-widgets-verwalten-en.png)

1. **Widgets** in the toolbar at the top (only with your own sign-in) opens the selection. Tick = show the widget.
2. **Width**: full width, wide (3/5), narrow (2/5), half or third.
3. **Double height** for long lists (e.g. open alerts next to two other widgets).
4. The arrows move a widget up or down. Everything works with the keyboard; changes are announced to screen readers.
5. Admins: **Use for a display link** → choose a link → **Apply this layout** sets the selection for the wall
   screen; **Standard for the link** resets it. The link list in *Devices & monitoring* stays unchanged.
6. **Restore standard** and **Save** = the original view again.
7. **Save** applies the selection to your own account.

## Naming LANs and VLANs (admins)

![LAN names and VLANs](../../bilder/76-lan-namen-en.png)

The status display shows the LAN name and its VLAN IDs instead of `eth0` … `eth5`.

1. *Devices & monitoring* → **Status display** → **LAN names and VLANs**. The table lists every interface with its kind
   and address.
2. **LAN name**, e.g. *AV-Core* (at most 60 characters).
3. **VLAN IDs**, e.g. `10, 20-22` (1–4094, ranges with a hyphen, at most 64). Empty = the VLANs AV Pilot detects itself
   (VLAN interfaces of the host, `/proc/net/vlan/config`); they are listed as *Detected* under the interface name.
4. **Save** (or Enter). Both empty = interface name again.

The names also appear in the display links and in the device and alert lists of the status display; the interface
name is in the tile's tooltip. Stored in `/data/status-displays.json`, changes in the audit log (`display.network`).

> On the Align Controller the controller assigns the networks; inside the container AV Pilot only sees the interfaces.
> So enter names and VLAN IDs as they are set up in the controller for each interface.

## Creating a display link for a screen (admins)

![Display links](../../bilder/74-anzeige-links-en.png)

A display link opens the status display **without sign-in** and **read-only**, e.g. on a wall screen or a kiosk PC.

1. *Devices & monitoring* → **Status display**. Under **New display link** enter a name (e.g. the screen's location).
2. Optional **Allowed addresses**: IP addresses or networks (CIDR), e.g. the screen's IP. Empty = any device that
   reaches the web interface.
3. Optional **Show only these interfaces**: e.g. only the interface of one building section. Nothing selected = all.
4. **Create link**. The link is shown **only once**: copy it and open it once in the screen's browser. The browser
   remembers the key; the address bar no longer shows it.
5. Each link shows addresses, interfaces and when it was last used from which address. **Edit** changes name,
   addresses and interfaces; **New key** and **Revoke** block the old link immediately.

AV Pilot stores only a SHA-256 hash of the key (`/data/status-displays.json`, mode 0600). Attempts with a wrong key are
rate-limited like sign-in attempts and recorded in the audit log (`display.key_invalid`); so are create, edit, new key
and revoke (`display.create`, `display.update`, `display.renew`, `display.delete`).

> For the screen PC: start the browser in kiosk or full-screen mode (e.g. `chromium --kiosk "<link>"`) and turn off
> the screen saver. With a self-signed certificate, install your own CA's root certificate on the PC
> ([guide 21](21-certificate-authority.md)).

## Acknowledging alerts on the status display

![Acknowledging](../../bilder/75-quittieren-en.png)

1. With a display link, **Acknowledge** on an alert (or **Sign in to acknowledge** at the top) opens the sign-in.
2. Sign in with your **own** account, with a one-time code if two-factor sign-in is on.
3. Admins and members of groups with the right **May acknowledge alerts** may acknowledge. An admin grants it under
   *Security → Users & groups* with the button **Allow acknowledging** on the group (or when creating the group). Such
   members need no admin rights; they may also acknowledge in the main window under **Alerts**.

The sign-in applies to this tab only, is not stored and ends after **two minutes** without activity, with **Sign out**
or when the tab is closed. The top bar shows who acknowledges and when the sign-out follows. Every acknowledgement is
recorded with the user name in the alert and in the audit log. Anyone who opens the status display with their own
session acknowledges directly – provided they have the right.
