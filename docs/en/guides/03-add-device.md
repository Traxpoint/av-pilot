# 3 · Add a device and use the device tree

The **device inventory** lists all AV and network devices that AV Pilot monitors. Open it with the
**network tree icon** in the toolbar (“Devices & monitoring”). Only admins add and edit devices;
everyone else sees the inventory [read-only](08-users-and-roles.md#what-users-without-admin-rights-see).

There are two ways to get devices into the inventory:

- **automatically** with the network discovery ([guide 4](04-discovery-snmp.md)), recommended for many devices,
- **manually**, as described here.

> **At most 500 devices.** The inventory holds a fixed maximum of 500 devices; the limit cannot be
> changed (since v1.73.0). The counter below the buttons shows **x / 500 devices** (orange from 450,
> red at 500). At the limit **+ Device** is locked; discovery, import and demo scenarios add no new
> devices but still update known ones. Delete devices you no longer need to make room. If an inventory
> already holds more than 500 devices (e.g. from an older version or a backup), nothing is deleted –
> only new devices are blocked.

## Add a device manually

![Add a new device](../../../static/help/en/dev-new.png)

1. Click **+ Device** at the top left of “Devices & monitoring”.
2. Enter a **name**, e.g. “Amplifier stage left”.
3. Enter the device's **host / IP address**.
4. **Group (path in the tree)**: the folder in the device tree. Use `/` for subfolders, e.g.
   `Hall 1/Stage`. Empty = “(no group)”.
5. **AV standards** (optional): what AV Pilot detects automatically is already ticked and marked “auto”.
   Add standards here (e.g. AVB/Milan, which an IP scan cannot see) or deselect a wrong one.
6. **Save**.

Optionally enter location, vendor, model, MAC address and notes. The **interface** decides through which
LAN of the controller the device is polled (multi-LAN). After saving, the tabs **SNMP**, **Access**,
**Monitoring** and **Traps** appear. [Guide 5](05-monitoring.md) shows how to switch on monitoring.

## Read the device tree

![Device tree with a selected device](../../../static/help/en/tree.png)

1. **Device tree**: devices sit in their groups and subfolders; the number on the right counts the
   devices in a folder. The dot shows the state: **green** = reachable, **red** = not reachable,
   **grey** = not checked (no polling set up or no answer yet). The coloured icon shows the main AV
   standard; further standards are shown on the right of the row.
2. **Detected standards** with a short explanation and the detection source (e.g. `sysDescr`, mDNS,
   open port).
3. The device **tabs**: General, SNMP, Access, Monitoring, Traps.

Above the list you can filter by name or address and group by **group**, **AV standard**, **status** or
**vendor**. The legend at the bottom left explains the standard colours (NDI, Dante, AES67, RAVENNA,
ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay, sACN, Art-Net, RDM/RDMnet, OSC, KiNET, MA-Net) and the
manufacturer platforms (Crestron, AMX SVSI, Matrox, Lightware) and of the further standards since
v1.78 (AES70, PTP, ST 2022, JPEG XS, SRT, ONVIF, PJLink, VISCA, Google Cast, UPnP/SSDP, LLDP, PSN,
RTP-MIDI, Ember+, MVR-xchange, KNX).

## Store access data

In the **Access** tab you store how to sign in to the device. The password is stored encrypted and never
shown again.

![Access tab](../../../static/help/en/access.png)

1. **Preferred access**: SSH, Telnet, RDP, VNC, HTTP or HTTPS, plus the port.
2. **Username** and
3. **password** for the device.
4. **Web interface (URL)**, if the device has one.
5. **Create connection** opens the “New connection” dialog pre-filled with name, address, protocol and
   user ([guide 2](02-create-connection.md)). Enter the password there once more; it goes into your
   personal vault.
6. **Open web interface** opens the URL in a new browser tab.

**Save** applies changes; **Delete** removes the device and its history from the inventory.

---
[← 2 · Create a connection](02-create-connection.md) · [Manual](../README.md) · Next: [4 · Discovery →](04-discovery-snmp.md)
