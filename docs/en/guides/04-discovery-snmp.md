# 4 · Find devices on the network (discovery with SNMP)

The **network discovery** scans a subnet for devices, detects open services, reads type and name via
SNMP and assigns AV standards. You add the devices found to the inventory with one click. Discovery is
available to admins only.

## Set up the scan

Click the **network tree icon** (Devices & monitoring) in the toolbar and then the **Discovery** tab in the window. The former radar button in the toolbar was removed in v1.47.

![Discovery: settings](../../../static/help/en/disc.png)

1. **Interface**: the controller LAN or Wi-Fi to scan (marked “LAN” or “Wi-Fi”). Choosing one fills
   in its subnet as target. “automatic” enters all LAN and Wi-Fi subnets at once and sends the
   multicast probes into each of these networks.
2. **Target**: subnet (`192.168.1.0/24`), range (`10.10.1.10-10.10.1.80`) or a single host, several
   separated by commas (`192.168.1.0/24, 192.168.50.0/24`); at most 1024 addresses in total. Below it the **ports** for the TCP scan (preset includes 5960 = NDI, 1710 = Q-SYS,
   6970 = SDVoE).
3. Tick **Query SNMP**. **Detect AV protocols** (on by default) also finds devices via mDNS/DNS-SD,
   SAP/SDP and Q-SYS discovery.
4. **Communities** (v1/v2c, up to 5, comma-separated) or, for **v3**, user, authentication and privacy.
   They are only stored for devices you add afterwards (encrypted with that device) and never logged.
5. **Start scan**.

> **Docker note:** the multicast probes (mDNS, SAP, Q-SYS) and the interface choice only work when the
> container runs with `--network host`. AVB/Milan works on layer 2 and is invisible to IP scans; add
> such devices [manually](03-add-device.md).

## Scanning over Wi-Fi

When the computer running AV Pilot is connected via Wi-Fi (or has both LAN and Wi-Fi), discovery finds
devices in both networks.

![Discovery over LAN and Wi-Fi (German UI)](../../bilder/41-discovery-lan-wlan.png)

Each hit shows below its address which interface it is reachable through
(e.g. `wlan0 · Wi-Fi`). Added devices are monitored and managed like all others; the device interface
stays “automatic” so switching between LAN and Wi-Fi breaks nothing.

- Over Wi-Fi the scan automatically waits longer for answers (radio latency, power saving).
- Devices on the LAN behind a Wi-Fi router are reachable as long as the router bridges or routes
  between Wi-Fi and LAN. mDNS, SAP and other multicast detection only reach as far as the access point
  forwards multicast.
- **Client isolation** (“AP isolation”, guest Wi-Fi) blocks traffic between Wi-Fi clients: the scan
  then finds nothing there. Turn isolation off for that Wi-Fi.
- On Docker the container only sees the Wi-Fi interface with `--network host`.

## Add the results

![Discovery: results](../../../static/help/en/disc2.png)

For each host you see the detected **AV standards**, the open **services** (ports; an arrow marks a
recognised banner) and the **SNMP** answer (`sysName`, `sysDescr`). Devices already in the inventory
are marked “in inventory” and not ticked.

Where the device reveals it, the **version or variant** follows the name of a standard, e.g.
"NDI · NDI|HX3", "Dante · AES67 mode active", "NMOS · IS-04 v1.3 · IS-05 v1.1", "ST 2110 · ST 2110-20
(uncompressed video)", "PTP · SMPTE ST 2059-2" or "Art-Net · Art-Net 4". The tooltip names the source.
After adding, the details are kept on the device (badges in the header and "Versions/variants" in the
master data). Which variants are detected is listed in the [reference](../devices-snmp.md).

![Discovery: versions and variants in the badges](../../bilder/90-discovery-varianten-en.png)

6. Tick the hosts you want and click **Add selected to devices**.

The devices then appear in the [device tree](03-add-device.md#read-the-device-tree), at first under
“(no group)”. The name is the SNMP `sysName` or the mDNS name. If a device answered SNMP, AV Pilot stores
the matching community (or v3 credentials) and switches on SNMP polling every 5 minutes, so monitoring
starts right away. Give the devices a group and adjust [monitoring](05-monitoring.md) if needed.

## Lighting control (sACN, Art-Net)

![Discovery: lighting control](../../../static/help/en/disc-light.png)

1. **Detect lighting control** (on by default): during the scan AV Pilot listens to **sACN**
   (universes 1–16 and Universe Discovery) and sends one **Art-Net ArtPoll**. The ArtPoll is a read-only
   query, goes only into the scanned networks (broadcast, unicast for routed targets) and only via the
   selected interface.
2. The result shows, for **Art-Net** nodes, short and long name, the port addresses
   (Net:Sub-Net:Universe) and “RDM” if the node supports RDM; for **sACN** sources (usually consoles or
   media servers) the source name and the universes sent. RDMnet brokers and OSC servers are found by
   the “AV protocols” option via DNS-SD; KiNET and MA-Net are recognised by MAC vendor or name.

On import the Art-Net short name or the sACN source name becomes the device name, the Art-Net model goes
into the model field and the lighting data appears in the general data. Lighting devices automatically
get the device type **Lighting** (own alert template for response time and packet errors).

> **Note:** sACN multicast and ArtPoll replies only reach the container with `--network host`. Many
> lighting networks use 2.x.x.x/8 or 10.x.x.x/8 – add an interface in that network on the controller and
> select it as **interface**.

## Codecs and control systems (Crestron NVX, AMX SVSI, Matrox, Lightware)

![Discovery: codecs and control systems](../../../static/help/en/disc-plat.png)

1. **Detect codecs and controllers** (on by default): during the scan AV Pilot asks the devices
   directly – read-only, nothing is changed on the devices:
   - **Crestron:** autodiscovery request on UDP 41794 (like Crestron Toolbox, only into the scanned
     networks); the reply gives host name, model, firmware and MAC. The CIP ports TCP 41794/41796 are
     checked too.
   - **AMX SVSI (N-Series):** `getStatus` to the N-Series API on TCP 50002 – gives encoder/decoder,
     name, firmware, stream and mode.
   - **AMX NetLinx:** AMX beacons on UDP 9131 (they only arrive about every 40 s, so a scan does not
     always see them) and the ICSP port TCP 1319.
   - **Lightware:** LW3 query on TCP 6107 (product name, firmware, serial number).
   - **Matrox:** via the MAC vendor (00:20:FC), mDNS names `mtxcip-…` and – for ConvertIP – NMOS/IPMX.
     Matrox has no public control interface AV Pilot could query.
2. The result shows manufacturer, model, **role** (encoder, decoder, switcher, recorder, control
   system), name and firmware.

For scans of up to 256 addresses AV Pilot queries every address, for larger ones only the hosts that
showed up in the scan (open port, SNMP, ARP). Routed networks are reached by unicast.

On import, name, model and manufacturer data are stored. Control processors (Crestron CP4, MC4, VC-4 …,
AMX NX/NetLinx) get the device type **Control system**, codecs and switchers the type **Video**. In the
**Monitoring** tab **Query manufacturer API** is switched on: on every poll AV Pilot checks the
manufacturer interface (Crestron CIP, SVSI API, AMX ICSP, Lightware LW3), takes over the firmware
(changes go to the log) and reads the CPU temperature of Lightware devices. If the interface stops
answering, the alert **Manufacturer API** fires – critical for control systems, a warning for codecs.

> **Note:** so far the detection has only been tested with simulated devices that follow the
> manufacturer documentation (`scripts/doku-screenshots/platform_sim.py`). With different firmware AV
> Pilot still recognises the device by port, MAC vendor or name; set the role via the device type. For
> Matrox devices enable a **TCP check** (e.g. port 443) or SNMP in the Monitoring tab. UDP replies and
> beacons only reach the container with `--network host`.

## More standards (PTP, ONVIF, PJLink, VISCA, KNX, UPnP, LLDP, PSN, Ember+)

1. **Detect more standards** (on by default): during the scan AV Pilot listens for **PTP**
   (UDP 319/320) and **PosiStageNet** (UDP 56565), sends one search each for **ONVIF** cameras
   (WS-Discovery), **UPnP/SSDP**, **KNXnet/IP** and **PJLink** (only into the scanned networks) and asks
   every host for **PJLink** (TCP 4352), **VISCA over IP** (UDP 52381) and **Ember+** (TCP 9000).
   All of these are read-only queries.
2. If **Query SNMP** is on, AV Pilot also reads the **LLDP** neighbours from the switches: devices in the
   scanned network then appear with name, description and switch port.
3. The **Info** column shows the details, e.g. "PTP · Grandmaster · Domain 0 · Clock Class 6",
   "PJLink · EPSON EB-L1500U · Klasse 2" or "KNX · Individualadresse 1.1.5". Manufacturer, model and
   name are taken over when adding the device.

AES70, Google Cast, RTP-MIDI and MVR-xchange are found by the "AV protocols" option via DNS-SD, ST 2022
and JPEG XS via SDP and NMOS. SRT has no fixed port and is only detected by the text "SRT". Hits that
only show **UPnP/SSDP** or **LLDP** (often PCs, routers, printers) are not ticked automatically.

> **Note:** PTP uses the privileged ports 319/320. If the service lacks the rights, listening silently
> stays off; the other probes still run.

Which features lead to which standard is listed in [devices, SNMP and AV standards](../devices-snmp.md).

---
[← 3 · Add a device](03-add-device.md) · [Manual](../README.md) · Next: [5 · Monitoring →](05-monitoring.md)
