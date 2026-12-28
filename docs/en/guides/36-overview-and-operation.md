# 36 · Overview, search and quick operation

Since version 1.93 AV Pilot shows the state of the devices on the start page and gives clearer
guidance in many places. This guide summarises these aids.

## State at a glance

![Start page with state line, key figures and devices with a problem](../../bilder/96-uebersicht-en.png)

- **Start page:** while no tab is open it shows a state line (green "All devices are fine", yellow
  "Warning", red "Fault"), key figures (devices, reachable, unreachable, open alerts) and the list of
  devices with a problem. A click on a device opens its device view as a tab. The
  same overview is shown in that window while no device is selected.
- **Browser tab:** the number of open alerts that are not acknowledged yet precedes the title, for
  example "(2) AV Pilot". In the user menu you can also switch on **notification and sound for new
  alerts**.
- **Device tree:** every group shows how many of its devices have a problem. Two switches above the
  tree set **problems first** (default) and **problems only**.
- **Status display:** the screen button in the top bar opens the status display in a new tab.

## Alerts

- An outage is shown in plain words ("unreachable") instead of a number.
- Above the alert list: a **filter**, the **severity**, a field for a **note** (for example
  "technician is on the way", up to 200 characters) and **Acknowledge all shown**. The note is
  stored when acknowledging and is then shown in the alert list and on the status display.

## Messages

- Success messages disappear after a few seconds, **error messages stay** until you close them.
- The **bell** at the top right shows the latest messages of this session.
- AV Pilot warns in good time before the sign-in ends (after 7 days at the latest).
- If a connection fails (SSH, Telnet, RDP or VNC), the tab shows the cause in plain words with the buttons **Reconnect** and
  **Edit connection**.

## Search and top bar

![Search everything with Ctrl+K](../../bilder/97-suche-en.png)

- **Ctrl+K** (or the magnifier) opens the search across connections, devices, functions and guides.
  Arrow keys select, Enter opens, Esc closes.
- In wide windows (from about 1500 px) the top bar icons carry a label. In very narrow windows all
  functions are in the **More functions** menu (three dots).
- **F1** and the question mark in the dialogs open the guide that matches the current place.

## Devices and connections

![Device tree with roll-up state and multi-select](../../bilder/98-mehrfachauswahl-en.png)

- **Add device:** name and address are required. The group can be picked from the existing groups,
  the AV standards are collapsed.
- **Several devices at once:** the switch **Select several devices** above the tree shows check
  boxes. For the selection there are **Change group**, **Mute alerts for 1 h**, **Unmute** and
  **Delete**.
- **Delete with time to reconsider:** deleted connections, connection groups and devices disappear from the list at once but are really deleted only after 8 seconds. Until then **Undo** brings them back.
  Signing out or closing the tab during that time deletes at once. Users, user groups and keys
  are always deleted immediately after the confirmation.
- **Duplicate connection:** in the dialog of an existing connection **Duplicate** creates a copy. A
  stored password must be entered again.
- **Recently used connections** are listed on the start page.

## Settings, tables, backup

- **Setup wizard:** it opens by itself only the first time. After that the start page reminds you
  of open steps. Every step is marked **Important**, **Recommended** or **Optional**.
- **Settings:** every row starts with the description in plain words, the name of the environment
  variable is shown small below it. The database view has a button that leads straight to the
  settings for retention and size.
- **Thresholds & alerts** are divided into tabs.
- **Tables** (alerts, traps, inventory, database) can be sorted by clicking a column head, the trap
  list has a filter. Known OIDs in traps are shown by name, for example
  `ifOperStatus.1 = down (2)`.
- **Backup:** the full backup is the recommendation at the top, export and import of single
  connections are under **Advanced**.
