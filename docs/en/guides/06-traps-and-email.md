# 6 · Receive SNMP traps and alert by e-mail

A **trap** is a message a device sends on its own, e.g. when a network port goes down (`linkDown`),
comes back (`linkUp`) or the device restarts (`coldStart`). AV Pilot receives traps, stores them and
can send an e-mail. Only admins change these settings.

## View traps

Open **Devices & monitoring** (network tree icon) and click **Traps** above the device tree.

![List of received traps](../../../static/help/en/traps.png)

1. **Traps** lists all received traps, newest first: time, device or sender address, trap name,
   version and the data sent (varbinds). Verified traps carry a green tag.
2. **Settings** (admins only) opens the trap settings.

Above the list are the e-mail recipients and a count of dropped traps (unverified, invalid, rate limit).
**Refresh** reloads, **Clear** (admins only) empties the list. A single device's traps are in its
**Traps** tab.

## Step 1: trap reception

![Trap settings: reception](../../../static/help/en/trapset.png)

The top shows which port the receiver listens on (default `udp/1162`).

1. **Global trap community** (optional): traps with this community are accepted in addition to the
   communities of the individual devices.
2. **Also store unverified traps**: by default AV Pilot only stores **verified** traps, i.e. the
   community or SNMPv3 user must match a device in the inventory or the global trap community. Ticking
   this accepts everything (not recommended).

Below it you see how long received traps are kept (default 90 days, set with `TRAP_RETENTION_DAYS`).
**Back to traps** returns to the list.

**On the device** (expandable under **Configuring devices**) set the controller's IP address and port
**1162/udp** as trap destination, with the same community as in the SNMP tab. If you need the standard
port 162, publish it in Docker as `-p 162:1162/udp`. For SNMPv3 traps, store the same user with its
passwords on the device in the inventory (SNMP tab).

## Step 2: e-mail notification

Further down on the same page:

![E-mail notification: delivery and recipients](../../../static/help/en/mail.png)

1. Tick **Send an e-mail when a trap arrives**.
2. Shows which **e-mail server** is used. If none is set up yet, a notice appears; the **E-mail
   server** button opens its settings (see step 3).
3. **Recipients**: up to 10 addresses, comma-separated. All users can see who is notified.

![E-mail notification: filters, throttling, test](../../../static/help/en/mail2.png)

4. **Filters**: **Only traps containing** reports only traps whose name or OID contains one of the
   entries (e.g. `linkDown, coldStart`); **Never report** excludes traps (e.g.
   `authenticationFailure`). Empty = all. **Only report verified traps** is recommended.
5. **Throttling**: at most one mail per device and trap every *n* minutes (default 5) and at most *m*
   mails per hour (default 20). Suppressed traps are counted in the next mail. **Only for these
   devices** limits the mails to certain devices (no selection = all).
6. **Save**.
7. **Send test mail** (save first, then test). Above it AV Pilot shows when a mail was last sent and the
   last error, if any.

## Step 3: set up the e-mail server

The connection to the mail server is not a trap setting but a general one. It is under
**Security → E-mail server (SMTP)** (shield icon in the toolbar, admins only), or directly via the
**E-mail server** button in the trap settings.

![Security → E-mail server](../../../static/help/en/smtp.png)

1. Your mail server's **SMTP server** and **port**.
2. **Encryption**: STARTTLS (587), TLS/SMTPS (465) or none (port 25, internal network only); the port is
   set to match. Plus the **sender** address.
3. **SMTP user** and **SMTP password** if the server requires sign-in. The password is stored encrypted
   and never shown again; **Delete stored password** removes it.
4. **Save**.
5. **Send test mail**: goes to the trap recipients or to the address in the field next to it.

If the mail server uses a self-signed certificate, tick **Do not verify the SMTP server certificate**.

---
[← 5 · Monitoring](05-monitoring.md) · [Manual](../README.md) · Next: [7 · Database maintenance →](07-database-maintenance.md)
