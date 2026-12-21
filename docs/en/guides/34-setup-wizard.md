# 34 · Setup wizard for admins

The **setup wizard** shows admins, after their first sign-in, the **operating conditions** AV Pilot runs
under and takes them through the **first settings** that should be done before going live. For each step
the app checks itself whether it is already done.

This guide is also in the app: **F1** → **Guides** → *Setup wizard*.

## When does the wizard appear?

- After the mandatory password change (see [guide 1](01-first-sign-in.md)) and then at every admin sign-in
  until setup is **finished** or an admin chooses **Do not show automatically**. Both apply to all admins.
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
4. **Later** closes the wizard; it appears again at the next sign-in.
5. **Do not show automatically**.
6. **Next** / **Back**; the last step *Done* shows the overview and **Finish setup**.

## The steps

| Step | Done when … | Opens |
|---|---|---|
| Operating conditions | you ticked it | – |
| Second access | at least two active admins (or LDAP/SSO) and two-factor for your account; without two-factor *started* | create user, security |
| Off-site backup | a full backup was downloaded or copied to an archive target; only created = *started* | archive → backup |
| Email for alerts | mail server, recipients and email on alerts are set up | security → mail server, thresholds |
| Network and ports | you ticked it (shows outgoing and incoming ports) | status display (LAN names, VLANs), discovery |
| Add devices | at least one device is in the inventory | discovery, add device |
| Monitoring and intervals | at least one device is monitored and threshold alerts are on | thresholds and intervals |
| SNMP traps | a trap has been received (trap receiver off = note only) | traps and trap settings |
| For 24/7 operation | you ticked it (NTP, heartbeat, access, storage, active-active) | settings, users, status display |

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
