# 33 · Inventory list by group

The **inventory list** shows all devices broken down by their **group names**: at the top the number of
devices per group with their state, below one table per group. The list can be saved as **CSV** (Excel,
LibreOffice) or **printed / saved as PDF**, e.g. for acceptance tests, maintenance contracts or stocktaking.
Everyone who is signed in can use it; non-admins see it read-only.

The guide is also in the app: **F1** → **Guides** → *Inventory list by group*.

## Opening the inventory list

![Inventory list by group](../../bilder/88-inventarliste-en.png)

1. **Inventory** in the *Devices & monitoring* window (tab *Devices*) – opens the list on the right.
2. **Group** – all groups or just one; the subgroups of the chosen group are always included. Devices without
   a group are listed under "(no group)".
3. **Breakdown** – *Each group separately* shows every group path on its own (e.g. *Hall 1/FOH* and
   *Hall 1/Stage*); *Top level only* combines the subgroups (then just *Hall 1*).
4. **Filter** – as in the device tree: name, address, group, vendor, model, MAC, location or AV standard.
5. **Devices per group** – number of devices and how many of them are *reachable*, *unreachable* or *not
   checked*; at the bottom the total over all groups shown. A click on a group jumps to its table.
6. **Table per group** – the devices in alphabetical order, with status dot. A click on a row opens the device
   in the window.

## Choosing columns, exporting and printing

![Columns, CSV export and print](../../bilder/89-inventar-export-en.png)

1. **Columns** – name, address, type, vendor, model, location, MAC address and status are shown by default.
   AV standards, firmware, serial number (both from vendor detection, e.g. Crestron, AMX, Lightware),
   interface, last seen and notes can be added. The browser remembers the choice.
2. **CSV** – saves exactly the list as shown (group, breakdown, filter, columns) as
   `av-pilot-inventory-<date>.csv`: semicolon separated and UTF-8 with byte order mark so that Excel shows
   umlauts correctly. The first column is the group; with *top level only* the full group path follows so you
   can filter further in Excel. Values starting with `=`, `+`, `-` or `@` get a leading `'` so Excel does not
   run them as formulas.
3. **Print / PDF** – opens the browser's print dialog with a plain print view: title, as-of line (date, number
   of devices and groups), chosen group/filter, overview per group and one table per group, as A4 portrait with a 2 cm margin on the left and 1.5 cm on the right (for filing). For a
   PDF choose **Save as PDF** in the print dialog.

The list uses the data the app already has (device inventory and last status); it does not poll devices. Admins
set a device's group name in the device under **Group** (path with `/`, see [guide 3](03-add-device.md)).
