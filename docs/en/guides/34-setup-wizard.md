# 34 · Setup wizard for admins

The **setup wizard** shows admins, after their first sign-in, the **operating conditions** AV Pilot runs
under and takes them through the **first settings** that should be done before going live. For each step
the app checks itself whether it is already done.

This guide is also in the app: **F1** → **Guides** → *Setup wizard*.

## When does the wizard appear?

- By itself **once per admin account**: after the mandatory password change (see
  [guide 1](01-first-sign-in.md)) or at the first sign-in of a further admin. AV Pilot remembers this with the
  account, so another browser or computer does not open it again.
- After that the **start page** shows the open steps with **Continue setup** until setup is **finished** or an
  admin chooses **Do not show automatically**. Both apply to all admins.
- After a new **automatic port adjustment** it opens once at the step *Ports of the services* until an admin
  confirms it.
- At any time via **Settings** (gear) → **More settings in the app** → **Setup wizard**.
- Users without admin rights never see the wizard.

## Operating conditions

![Setup wizard with operating conditions](../../bilder/91-einrichtungsassistent-en.png)

1. **Steps** with status: *done* (green), *started* (orange), *open* (red). Click to open a step.
2. **Operating conditions**, read from the running app:
   - **Access**: as an app behind the Align Controller (the controller provides HTTPS) or own web server.
   - **Network**: host network or own container network; in a container network multicast discovery,
     TFTP/SFTP per network port and automatic download addresses are not available.
   - **Devices**: number and fixed limit (500).
   - **Storage**: free and used space in the data directory; 10 GiB is recommended.
   - **Memory** (app only): allow at least 256 MiB.
   - **Sign-ins**: idle and maximum session length.
   - **Updates**: always update the installed app, never delete and reinstall it.
   - **Licence** (app only): AV Pilot needs no licence, the Align Controller needs its own licence after
     the trial period.
3. **Tick yourself** steps whose state cannot be detected (operating conditions, network, 24/7 operation).
4. **Later** closes the wizard; the start page keeps showing the open steps.
5. **Do not show automatically**.
6. **Next** / **Back**; the last step *Done* shows the overview and **Finish setup**.

## The steps

| Step | Done when … | Opens |
|---|---|---|
| Operating conditions | you ticked it | – |
| Second admin account | at least two active admins (or LDAP/SSO) and two-factor for your account; without two-factor *started* | create user, security |
| Off-site backup | a full backup was downloaded or copied to an archive target; only created = *started* | archive → backup |
| Email for alerts | mail server, recipients and email on alerts are set up | security → mail server, thresholds |
| Network and ports | you ticked it (shows outgoing and incoming ports) | status display (LAN names, VLANs), discovery |
| Ports of the services | no port had to be changed – or you confirmed the current changes | settings |
| Add devices | at least one device is in the inventory | discovery, add device |
| Monitoring and intervals | at least one device is monitored and threshold alerts are on | thresholds and intervals |
| SNMP traps | a trap has been received (trap receiver off = note only) | traps and trap settings |
| For 24/7 operation | you ticked it (NTP, heartbeat, access, storage, active-active) | settings, users, status display |

## Ports of the services (automatic port choice)

![Step ports of the services](../../bilder/96-einrichtung-ports-en.png)

1. **Ports per service**: set and actual port; changed ports in orange with the time.
2. **Reason and what to do**, in plain words (here: TFTP port used by another app).
3. **Why AV Pilot does not use the usual ports** (expand): ports below 1024 need administrator rights,
   AV Pilot runs without them for security reasons.

Other apps on the Align Controller or on another Linux system can use the same ports as AV Pilot (web
interface, TFTP, SFTP, SNMP traps). At start AV Pilot therefore checks every port and, on a conflict,
automatically takes the **best free port**:

1. the set port, as long as it is free,
2. the replacement port from the last start (devices already set to it keep working),
3. the usual replacement ports of the service (e.g. 8081 for the web interface, 6969 for TFTP, 10162 for traps),
4. a small range behind them. Ports below 1024 and ports of common third-party services (databases, remote
   maintenance) are never chosen.

Reasons the step names in plain words:

| Reason | Meaning |
|---|---|
| in use | another app already uses the port |
| administrator rights | only programs with administrator rights may open ports below 1024; AV Pilot runs without them for security reasons |
| twice | two AV Pilot services are set to the same port |
| blocked by browsers | browsers refuse certain ports (e.g. 6000, 6667, 10080) for security reasons – web interface only |

For every service the step also says why AV Pilot does not use the usual ports 443/80, 22, 69 and 162 even by
default, and **what to do** when a port changed (e.g. change the trap target on the devices). Firmware jobs and
the download addresses in the firmware dialog use the new port automatically.

- **Setting ports yourself** stays possible at any time: Settings → `PORT`, `TLS_PORT`, `TFTP_SERVER_PORT`,
  `SFTP_SERVER_PORT`, `SNMP_TRAP_PORT`. A port you set stays in use as long as it is free.
- **Switching the automatic choice off:** `PORT_AUTO=off`. Then exactly the set ports apply; a conflict is only
  shown here and in the app log. If the web interface port is in use, AV Pilot exits with an error message and
  exit code 1 (systemd/Docker show this).
- If a different port applies than at the last confirmation, the step is **open** again and the wizard reappears
  at this step at the next admin sign-in – even if "do not show automatically" is chosen.
- If the app runs in its own container network on the controller, it cannot see ports used by other apps; the
  controller decides which outside ports lead to it.

The result is in `/data/ports.json`; changes are in the app log (`ports.changed`, `ports.conflict`).

## Step with detected status

![Step second access](../../bilder/92-einrichtung-schritt-en.png)

1. **Status** of the step.
2. **Key figures**; values in orange are still missing.
3. **Buttons** open the matching dialog.
4. **Check again** reads the state again, e.g. after you changed something in another browser.

## Back to the wizard

![Bar back to the wizard](../../bilder/93-einrichtung-leiste-en.png)

1. When a button opens a dialog, the bar **Back to the wizard** stays at the bottom left. It takes you back
   to the same step with a fresh status.

The progress is stored in `/data/setup-wizard.json` and is part of the full backup. Finishing and
"do not show" are recorded in the audit log (`setup.wizard`).
