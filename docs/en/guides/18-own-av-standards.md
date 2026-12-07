# 18 · Create own AV standards

AV Pilot recognises many standards on its own (Dante, NDI, IPMX, sACN, Crestron …). For devices with a
protocol AV Pilot does not know yet, you create an **own standard**: give it a name and describe the
features by which the devices can be recognised in the LAN. From then on the standard appears in the
discovery, the device tree and the device details like a built-in one – with its own icon, colour and
description. Only admins can create own standards; everyone can see them.

This guide is also built into the app: **F1** → **Guides** tab.

## Name and detection features

Open **Devices & monitoring**, click the **star icon** above the device tree, then **New standard**.

![Own standard: name and features](../../../static/help/en/cstd.png)

1. **Name** – shown as badge (max. 32 characters). Plus description, icon and colour; optionally the
   **device type for alerts** so the devices get the matching alert template.
2. **Detection** – *One feature is enough* or *All specified feature types must match*. “All” avoids
   false positives: in the example port 7000 must be open **and** the keyword must be in the banner
   **and** the HTTP query must match.
3. **Open TCP ports** – checked by the discovery in addition to the ports entered there (connect only;
   max. 8 per standard, 16 for all active own standards together).
4. **Keywords** – whole words in the SSH/Telnet banner, sysDescr, mDNS name or model.

More features, all optional:

| Feature | Example | Note |
|---|---|---|
| mDNS/DNS-SD service type | `_myproduct._tcp` | added to the mDNS query (max. 4 per standard, 16 in total) |
| MAC prefix (OUI) | `00:1d:c1` | 3 to 6 bytes; only visible for devices in the same L2 segment (ARP) |
| SNMP sysObjectID prefix | `1.3.6.1.4.1.12345` | vendor enterprise number; needs SNMP in the discovery or on the device |
| HTTP query | port 8081, `/api/info`, marker “VideoWall X” | see below |

There are deliberately **no regular expressions**: keywords and markers are plain text, case is
ignored. This keeps detection fast and safe.

## HTTP query and test

![Own standard: HTTP query and test](../../../static/help/en/cstd-test.png)

5. **HTTP queries** (max. 2): port, HTTPS on/off, path and a **marker** that must appear in the response
   header (e.g. `Server: …`) or body. AV Pilot sends a read-only `GET`, follows no redirects and does not
   check certificates (AV devices almost always use self-signed ones).
6. **Test** checks the unsaved form against one IP address – TCP ports (with banner), HTTP queries and
   MAC prefix – and lists which features matched. mDNS and SNMP are only evaluated in the discovery.

**Save** creates the standard. Devices already in the inventory are re-evaluated right away with their
stored data (ports, banners, MAC, sysDescr, model). HTTP and mDNS features apply from the next scan.
Edit and delete with the pencil and bin buttons in the list; a deleted standard disappears from all
devices, manual assignments included. **Active** switches a standard off temporarily without deleting it.

## Find in the discovery

![Discovery with own standard](../../../static/help/en/cstd-disc.png)

1. **Detect own standards** appears as soon as an active own standard exists. It additionally checks
   their TCP ports and sends the HTTP queries to the hosts found (max. 256 per scan). mDNS types, MAC
   prefixes, keywords and sysObjectIDs are always evaluated.
2. Hits show the own standard as a badge. Add them as usual with **Add selected to devices**. In the
   device the name, description and source of the detection are shown; grouping by **AV standard** gives
   the own standard its own folder in the tree.

Own standards are part of the settings and are synchronised automatically between coupled controllers
(active-active).

---
[← Back to the manual](../README.md)
