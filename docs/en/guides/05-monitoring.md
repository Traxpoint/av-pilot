# 5 · Set up monitoring

AV Pilot polls every monitored device at a fixed interval, via **SNMP** (state, uptime, interfaces)
and/or a **TCP check** (is a port open?). Every result goes into the
[monitoring database](07-database-maintenance.md); from there come the state in the device tree,
availability, outages and response times. Only admins can set this up.

Requirement: the device is in the inventory ([guide 3](03-add-device.md) or [4](04-discovery-snmp.md)).
Select it in the device tree.

## Step 1: switch on SNMP

Open the **SNMP** tab. SNMP must be enabled on the device itself (usually in its web interface); note
the version and community or v3 user there.

![SNMP tab](../../../static/help/en/snmp.png)

1. Tick **Monitor this device via SNMP**.
2. Choose the **SNMP version**: v1, v2c or v3. The **port** is normally 161.
3. Enter the **community** (for v3 instead: user, authentication with password, privacy with password and
   optional context). Values are stored encrypted and never shown again; an empty field keeps the stored
   value, the bin deletes it.
4. **Poll interval**: 1 min, 5 min, 15 min, 1 h or off.
5. **Save**.
6. **Poll now** checks right away. Top right the state changes to **reachable** (green) or
   **not reachable** (red, with the error in the Monitoring tab).

## Step 2: TCP check (optional) and history

In the **Monitoring** tab you add a TCP check and see the measurements. Devices without SNMP can be
monitored with the TCP check alone (e.g. port 80 of the web interface).

![Monitoring tab with history](../../../static/help/en/monitor.png)

1. **TCP check (port)**: also check that this port answers, e.g. `80`, `22` or `1710` (Q-SYS).
2. **Poll interval** (the same as in the SNMP tab).
3. **History**: choose **24 h**, **7 d**, **30 d** or **90 d**. The tiles show availability in percent,
   number of polls, outages and average response time. Each bar is a time slot: **green** = reachable,
   **orange** = partial (outage within the slot), **red** = not reachable, **grey** = no data. Hover over
   a bar to see its numbers.
4. **Save**.

Above the history are the latest values: state, time of the last check, `sysUpTime`, interfaces
(up/down) and the result of SNMP and TCP.

## Good to know

- 24 h shows **raw values** (every single poll). Longer ranges show **hourly values**, because AV Pilot
  aggregates raw values into hourly values after 7 days (`MONITORING_RAW_DAYS`, see
  [configuration](../configuration.md)).
- The last state survives a restart of the app.
- Users without admin rights also see state and history but cannot change anything.
- If a monitored device fails, AV Pilot opens a **Device unreachable** alert (in the alert list and
  on the status display). It arrives by e-mail once you switch on alert mails under **Thresholds**
  ([guide 11](11-thresholds-and-alerts.md)). Messages the device sends itself (**SNMP traps** such as
  `linkDown`, `coldStart`) are set up in [guide 6](06-traps-and-email.md).

---
[← 4 · Discovery](04-discovery-snmp.md) · [Manual](../README.md) · Next: [6 · Traps and e-mail →](06-traps-and-email.md)
