# 14 · 24/7 operation: heartbeat, clock check, status mail

HEARTBEAT_URL, HEARTBEAT_INTERVAL, HEARTBEAT_MAIL_HOUR and CLOCK_NTP_SERVER.

This guide is also built into the app: **F1** → tab **Guides**.

## Enter the variables

![Enter the variables](../../../static/help/en/hb-vars.png)

Self-monitoring reports faults by mail, but not when the whole controller is down. For that, AV Pilot regularly calls an address at an external monitoring service. If the call stops, the service raises the alarm.

1. `HEARTBEAT_URL`: the ping address from the service, e.g. `https://hc-ping.com/<uuid>` (Healthchecks.io) or `https://kuma.example.local/api/push/<token>` (Uptime Kuma, monitor type “Push”). Must start with `http://` or `https://`.
2. `HEARTBEAT_INTERVAL`: interval in seconds, 30–3600, default `60`. Set a grace period of at least twice that in the service.
3. `HEARTBEAT_MAIL_HOUR`: hour 0–23 in **UTC** for a daily status mail to the alert recipients, e.g. `6` = 07:00 CET / 08:00 CEST. Empty = no status mail.
4. `CLOCK_NTP_SERVER`: NTP server for the hourly clock check, e.g. the Align Controller's IP or `pool.ntp.org` (UDP 123; another port as `host:port`). Empty = the `Date` header of the heartbeat response is used as reference.

When self-monitoring reports a fault, AV Pilot deliberately skips the heartbeat so that the external service raises the alarm too.

## Check the effect

![Check the effect](../../../static/help/en/hb-ok.png)

Yellow database icon above the device tree → **System status**:

1. *Heartbeat*: “letzter Heartbeat vor … s” (last heartbeat … s ago). On “Heartbeat fehlgeschlagen” (failed), check the address, DNS and the controller's internet access.
2. *System clock*: offset and source. If the clock is off by more than 2 min, turn on NTP on the Align Controller.

---
[← Back to the manual](../README.md)
