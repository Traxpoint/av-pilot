# 20 · Show device data in the main window

The **device view** shows one device's data as a tab in the main window, right next to your terminal
and desktop connections: the current state, the values of the last check and an **evaluation of
availability** over 24 hours, 7, 30 and 90 days with every outage. It is available to all users;
non-admins see it read-only. The *Devices & monitoring* window and its *Discovery* tab are unchanged.

This guide is also in the app: **F1** → **Guides** → *Device data in the main window*.

## Open the view

![Device view in the main window](../../bilder/47-geraeteansicht-en.png)

1. **Devices tab** in the sidebar – shows the device tree.
2. **Activity button** next to the device (appears on hover) – opens the device view. Alternatively
   select the row with the arrow keys and press **Ctrl+I**. **Clicking the row** still connects to the
   device (saved connection, web interface or new connection); only devices without any connection
   option open the device view on click.
3. **Tab in the main window** – one per device; opening it again switches to the existing tab and
   reloads it. × closes it. The device stays highlighted in the sidebar while its tab is active.
4. **Buttons** – open the device's connections (SSH, RDP, VNC …) or web interface, **Poll now**
   (admins only) and ⛶ open the device in *Devices & monitoring* to edit it.
5. **State now** – reachable or unreachable and since when. Without any outage in the period it reads
   "for at least …" (since recording began).

The view refreshes every 30 seconds while its tab is visible.

## Evaluate availability

![Availability evaluation](../../bilder/48-geraeteansicht-auswertung-en.png)

1. **Figures per period** (24 h, 7, 30, 90 days): availability = share of successful checks, number of
   outages and downtime. The coloured edge rates it: green from 99.9 %, orange from 99 %, red below.
   A tile's tooltip lists checks, longest outage, MTTR and MTBF. If recording does not reach back that
   far, "data since …" appears below the tile.
2. **Longest outage, MTTR, MTBF** of the last 30 days. *MTTR* (mean time to repair) is the average
   duration of a completed outage, *MTBF* (mean time between failures) the recorded uptime divided by
   the number of outages.
3. **Last 24 hours** in 15-minute blocks: green reachable, orange partly, red unreachable, dashed no
   data. The tooltip shows the period and the number of checks.
4. **Last 30 days** per calendar day (browser local time). The bar height shows the day's availability
   between 90 and 100 %, so short outages stand out.
5. **Outages** of the last 90 days with start, end, duration and cause, newest first (10 visible, more
   on click). An ongoing outage is red and "ongoing".

Below follow **Current values** (last check, which checks succeeded, interval, error text, device
uptime, interfaces, vendor, platform, location, sysName/sysDescr, kind of monitoring) and
**Measurements & thresholds** with the device's alerts, as on the *Monitoring* tab (see
[guide 11](11-thresholds-and-alerts.md)).

## Where the numbers come from

- Every check of a device is stored in the monitoring database: SNMP, TCP port or vendor API for
  monitored devices, otherwise the reachability check every minute (since v1.47). An outage starts with
  the first "unreachable" check and ends with the next "reachable" one, so its duration is accurate to
  one polling interval.
- Raw values are kept for `MONITORING_RAW_DAYS` days (default 7), after that only hourly values. Older
  outages are therefore **accurate to the hour**: start and end on full hours, duration (≈) estimated
  from the share of failed checks, cause "from hourly values".
- Devices whose polling is switched off have no data; the view says so.

Technically `GET /api/devices/{id}/availability` returns the evaluation and `GET /api/devices/{id}` the
device (both for every signed-in user, without secret flags for non-admins).
