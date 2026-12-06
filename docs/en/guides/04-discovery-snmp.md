# 4 · Find devices on the network (discovery with SNMP)

The **network discovery** scans a subnet for devices, detects open services, reads type and name via
SNMP and assigns AV standards. You add the devices found to the inventory with one click. Discovery is
available to admins only.

## Set up the scan

Click the **radar icon** in the toolbar.

![Discovery: settings](../../../static/help/en/disc.png)

1. **Interface**: the controller LAN to scan. Choosing one fills in its subnet as target.
   “automatic” uses the routing table.
2. **Target**: subnet (`192.168.1.0/24`), range (`10.10.1.10-10.10.1.80`) or a single host; at most
   1024 addresses. Below it the **ports** for the TCP scan (preset includes 5960 = NDI, 1710 = Q-SYS,
   6970 = SDVoE).
3. Tick **Query SNMP**. **Detect AV protocols** (on by default) also finds devices via mDNS/DNS-SD,
   SAP/SDP and Q-SYS discovery.
4. **Communities** (v1/v2c, up to 5, comma-separated) or, for **v3**, user, authentication and privacy.
   They are only stored for devices you add afterwards (encrypted with that device) and never logged.
5. **Start scan**.

> **Docker note:** the multicast probes (mDNS, SAP, Q-SYS) and the interface choice only work when the
> container runs with `--network host`. AVB/Milan works on layer 2 and is invisible to IP scans; add
> such devices [manually](03-add-device.md).

## Add the results

![Discovery: results](../../../static/help/en/disc2.png)

For each host you see the detected **AV standards**, the open **services** (ports; an arrow marks a
recognised banner) and the **SNMP** answer (`sysName`, `sysDescr`). Devices already in the inventory
are marked “in inventory” and not ticked.

6. Tick the hosts you want and click **Add selected to devices**.

The devices then appear in the [device tree](03-add-device.md#read-the-device-tree), at first under
“(no group)”. The name is the SNMP `sysName` or the mDNS name. If a device answered SNMP, AV Pilot stores
the matching community (or v3 credentials) and switches on SNMP polling every 5 minutes, so monitoring
starts right away. Give the devices a group and adjust [monitoring](05-monitoring.md) if needed.

Which features lead to which standard is listed in [devices, SNMP and AV standards](../devices-snmp.md).

---
[← 3 · Add a device](03-add-device.md) · [Manual](../README.md) · Next: [5 · Monitoring →](05-monitoring.md)
