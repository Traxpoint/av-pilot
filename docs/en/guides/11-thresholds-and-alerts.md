# 11 · Thresholds and alerts: monitor and report measured values

For devices with SNMP, AV Pilot polls measured values in addition to reachability and interfaces:
CPU load, memory, storage/flash, temperatures, fans, power supplies, bandwidth per interface, errors
and discarded packets, multicast, PoE budget, IGMP querier and PTP clocks. For each value you can
set **Warning** and **Critical** thresholds. When a threshold is crossed, an **alert** appears in the
app and, if enabled, an e-mail is sent.

Only **admins** can configure this. Everyone signed in can see measured values and alerts.

Prerequisite: the device is registered with SNMP ([guide 3](03-add-device.md),
[guide 5](05-monitoring.md)). For e-mail, a mail server must be set up under **Security → E-mail
server (SMTP)** ([guide 6](06-traps-and-email.md)).

## Measured values of a device

Open **Devices & monitoring**, select the device and the **Monitoring** tab.

![Measured values in the Monitoring tab](../../../static/help/en/metrics.png)

1. **Polling interval:** "Default" uses the group's interval or the global default. Otherwise a
   fixed interval from 15 seconds to 24 hours.
2. **Device type:** decides which template applies (AV switch, audio, video, DSP, control system, lighting, server,
   other). "Automatic" detects it from sysObjectID, sysDescr and AV standard.
3. **Maintenance mode:** mutes the device's alerts for 1 hour to 7 days, e.g. during installation
   or a firmware update. Values are still recorded.
4. **Measured values & thresholds:** current value per measurement and instance (interface, sensor,
   drive), the thresholds in force, a 24-hour trend and the state.

Which values appear depends on the MIBs the device supports (see
[reference](../devices-snmp.md#thresholds-and-alerts)). Rates (bandwidth, errors) appear from the
second poll.

## View and acknowledge alerts

![Alert list](../../../static/help/en/alerts.png)

1. **Alerts** above the device tree. The red badge counts unacknowledged alerts; it also appears on the
   **Devices & monitoring** icon in the top bar, in the sidebar and on the minimised window. Once all
   alerts are acknowledged it disappears until a new alert occurs or an acknowledged one escalates
   from warning to critical. Clicking the red badge opens this alert list directly. A new critical alert also shows a notice.
2. One row per alert: state, device, measurement with instance, value with threshold, start.
   **History** also lists ended alerts with their duration.
3. **Acknowledge** marks an alert as seen. It stays open until the value is back in range. You can
   add a **note** first (up to 200 characters, e.g. "technician on the way"); it is shown with the alert
   and on the status display. Above the list you filter by text and severity; **Acknowledge all shown**
   acknowledges every alert currently listed.
4. **Thresholds** (admins only) opens the configuration.

### Colours for open and acknowledged alerts

When you acknowledge an alert, AV Pilot checks the device again right away (at most about 30 seconds)
and then shows its current state. If the value is fine again, the alert ends; if the rule requires
several good polls in a row, it ends after those.

The dot in front of a device still shows reachability only: green reachable, red unreachable, grey
not checked. Next to it an alert mark appears in the device tree, the sidebar, the device view and the
inventory list (column **Alert**, totals **Alert open** and **Acknowledged**):

- red bell: at least one critical alert is open and not acknowledged,
- yellow warning triangle: at least one warning is open and not acknowledged,
- blue double check: all open alerts of the device are acknowledged.

A new unacknowledged alert, or an acknowledged warning escalating to critical, turns the mark red or
yellow again. On the status display such devices and LANs get a blue frame with "Acknowledged"; the
state (e.g. "Unreachable" in red) stays visible above it.

## Intervals and notification

![Thresholds: general and notification](../../../static/help/en/thresholds.png)

1. **Thresholds** icon (sliders) above the device tree.
2. **Default poll interval** for all devices set to "Default" (preset 5 minutes).
3. **Intervals per group:** own interval for a group and its subgroups, e.g. 1 minute for the stage.
   The most specific group wins.
4. **Notification** tab: recipients (empty = trap mail recipients), minimum severity, clear mail,
   throttling (at most one mail per alert every n minutes) and a maximum per hour. Several alerts of
   one device from one poll are sent in **one** mail.

## Templates and rules

![Templates and rules](../../../static/help/en/rules.png)

1. **Templates per device type** contain proven thresholds for typical AV devices. All templates are
   created on first start. **Apply** restores missing rules of a template, **Reset** restores its
   defaults.
2. **Rules** tab: enable/disable, edit, copy, delete; **+ Rule** adds a new one.

Per measurement only the rules with the most specific scope apply:
**device** before **group** before **AV standard** before **device type** before **all devices**. A
disabled rule for a device switches that measurement off for the device.

| Template | Example thresholds (warning / critical) |
|---|---|
| Base (all devices) | unreachable (critical), response time 250/1000 ms, CPU 85/95 %, RAM 90/97 %, storage 85/95 %, temperature 60/70 °C, fan or PSU failure, reboot, link lost, PoE 80/95 %, PTP offset 10/100 µs |
| AV switch | temperature 55/65 °C, utilisation per port 80/95 %, discards 50/500 per minute, no IGMP querier, PoE 80/92 % |
| Audio (Dante, AES67, RAVENNA, AVB) | PTP offset 1/10 µs, PTP fault, errors 1/10 and discards 1/20 per minute, response time 20/100 ms |
| Video (NDI, ST 2110, IPMX, SDVoE) | temperature 65/75 °C, utilisation 90/98 %, errors 5/50 per minute, PTP offset 1/10 µs |
| DSP/control (Q-SYS etc.) | CPU 75/90 %, temperature 55/65 °C, fan failure immediately |
| Server | CPU 90/98 % (5 polls), RAM 90/97 %, storage 85/95 %, temperature 70/80 °C |

## Edit a rule

![Edit rule](../../../static/help/en/rule-edit.png)

1. **Measurement**, or **Own OID** for vendor-specific values: numeric comparison or text
   comparison (equal / not equal / contains), optionally as rate per minute.
2. **Scope** and **selection** (device type, AV standard, group or device).
3. **Comparison** and thresholds **Warning at** and **Critical at**. One threshold may stay empty.
4. **Hysteresis:** an alert ends only once the value has fallen back by this amount, so a value at
   the threshold does not flap between alert and clear.
5. **Polls:** this many consecutive polls must confirm a change. **Instance** limits the rule to
   interfaces, sensors or drives whose name contains the text.
6. **Apply** closes the editor.
7. **Save** stores all changes; **Discard** reloads the last state.

## Tips

- If a device is unreachable, AV Pilot only reports "unreachable"; other alerts stay as they are and
  no false alerts follow.
- A reboot is detected from a decreasing sysUpTime.
- All alerts (start, change, end, mail errors) are also in Logging ([guide 10](10-logging.md)),
  category Monitoring.
- Alerts are kept for 365 days (`ALERT_RETENTION_DAYS`).
