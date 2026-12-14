# 27 · Settings: all parameters in the admin menu

Set every parameter of the app – including all environment variables – in the interface, restart safely and keep access
when changing network settings. Admins only. This guide is also in the app: **F1** → **Guides** →
*Settings: all parameters in the admin menu*.

On the Align Controller, environment variables can only be changed in the app management. The admin menu **Settings**
replaces that: values saved here take **precedence** over the environment variables of the app.

| Order | Where the value comes from |
|---|---|
| 1 | **Admin menu** (stored in `/data/app-settings.json`, mode 0600) |
| 2 | **Environment** (environment variable of the app, e.g. in the app management or `docker run -e`) |
| 3 | **Default** (built-in default) |

## Open the settings and find a parameter

![Open the settings](../../bilder/68-einstellungen-en.png)

1. Gear icon **Settings** in the top bar, right next to Help. Only members of an admin group see it; it is hidden
   for everyone else, and the API rejects them.
2. Groups on the left: web interface & TLS, port forwarding, firmware servers, SNMP, logging, retention & database,
   self-monitoring, SIEM, active-active, backup, system. A number shows how many values are set here.
3. Search by name or description; *Only values set here* lists your own changes.
4. Each parameter shows its name, where the value in use comes from (**Default**, **Environment** or **Admin menu**) and
   the default and environment value below.

AV Pilot never displays secrets such as `PEER_KEY` or `HEARTBEAT_URL` (not in the audit log either). The field stays
empty; leaving it empty keeps the value.

## Change values and restart

![Change values](../../bilder/69-einstellungen-aendern-en.png)

1. Change the value. Changed rows are marked blue; **Undo** discards the input, **Reset** removes the value saved here
   (the environment variable or the default applies again).
2. Network access parameters (`PORT`, `TLS_MODE`, `TLS_PORT`, `HTTPS_REDIRECT`, `TLS_CERT`, `TLS_KEY`,
   `WEB_LISTEN_ADDRS`, `WEB_ALLOW`, `TRUSTED_PROXIES`) are marked **network access**.
3. **Save** checks all values: ranges, IP and CIDR lists, paths, URLs, minimum length of `PEER_KEY`, `TLS_CERT` and
   `TLS_KEY` only together and readable, different ports in `both` mode, and that your own address is in `WEB_ALLOW`.
   Invalid values are not saved. Every change is in the audit log (`appconfig.change`).
4. Saved values apply after a restart. Until then they are marked **after restart**; **Restart now** restarts AV Pilot.
   Open terminal, remote desktop and file sessions are disconnected.

> `PORT`, `TFTP_SERVER_PORT`, `SFTP_SERVER_PORT` and `SNMP_TRAP_PORT` are ports **inside the container**. On the Align
> Controller the port mapping of the app must match – otherwise the app is not reachable on the new port (the
> confirmation below then brings back the old value).

## Confirm network settings

![Confirm network settings](../../bilder/70-einstellungen-bestaetigen-en.png)

After a restart with changed network settings a bar with a countdown appears at the top. If the port or TLS changed, the
browser goes to the new address; sign in there.

1. The bar names the changed parameters and the time left.
2. **Keep settings** confirms the change.
3. **Restore old values** takes it back at once and restarts.

Without confirmation within **10 minutes** AV Pilot restores the old values by itself and restarts. If the web server
does not start at all with the new values (e.g. port in use, certificate unreadable), this happens immediately; likewise
after three starts without confirmation.

**Emergency brake:** the environment variable `SETTINGS_OVERRIDE=off` ignores all values from the admin menu; only
environment variables and defaults apply. Then reset the wrong value in the menu and remove `SETTINGS_OVERRIDE` again.

## More settings in the app

![More settings](../../bilder/71-einstellungen-weitere-en.png)

The tab **More settings in the app** collects the settings stored in the app itself, which apply immediately: users,
groups, LDAP & SSO · e-mail server · logging · thresholds, alerts & polling · SNMP traps · monitoring database · own AV
standards · firmware & TFTP/SFTP · certificate authority · backup & restore.

1. One click opens the matching dialog.

## Good to know

- `DATA_DIR`, `AVPILOT_TOKEN` and `SETTINGS_OVERRIDE` exist only as environment variables (the menu shows them for information).
- `LOG_RETENTION_DAYS`, `LOG_MAX_MB` and `LOG_LEVEL` are initial values; once saved under **Logging → Settings**, the
  values there apply.
- The settings are part of the full backup and are taken over on restore. With active-active they apply per node (no
  sync), since e.g. `PEER_URL` differs on both sides.
- All parameters in one table: [Configuration](../configuration.md).

---
[← Back to the manual](../README.md)
