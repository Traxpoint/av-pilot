# 22 · Full backup, app update and moving to a new controller

All AV Pilot data lives in the `/data` volume: users, connections, vaults, SSH keys, certificate
authority, device inventory, monitoring history, firmware, logs. This guide shows how to save
everything in **one encrypted file**, **update the app without losing data** and **move** AV Pilot
to a **new controller**. It is also built into the app: **F1** → **Guides** → *Full backup and app
updates*.

Only admins can back up, restore and upload.

## What AV Pilot protects by itself

- **Automatic backup before every update.** When a new version starts for the first time with data of
  an older one, AV Pilot saves the old state **before** anything is converted. The file is called
  `avpilot-<version>-<time>-auto.avpbak` and lives in `/data/backups`. The last **3** automatic backups
  are kept (`BACKUP_KEEP`). If space is short, AV Pilot saves without the monitoring history.
- **Waiting mode during the backup (since v1.61.1).** While the backup before the update or a scheduled
  restore runs, the interface shows "Preparing update, backup in progress …" and reloads every 5 s;
  logins and changes are blocked so the backup gets a consistent state. `/health` answers `200` during
  this time, so Docker or the platform does not restart the app as hung. Afterwards AV Pilot starts as
  usual.
- **Backup failed.** If even that does not fit, AV Pilot does **not** start with unsaved data. The app
  stays in waiting mode and shows the error; the data stay unchanged. Free up storage and restart the
  app or, if you deliberately want to update without a backup, set `BACKUP_AUTO=off`.
- **Data formats are converted at start.** Older formats (e.g. `devices.json` → `inventory.db`, old
  `auth.json`) are converted once. Nothing to do for you.
- **Data version.** `/data/app-version.json` records which version last wrote the data. The view shows
  both.

Automatic backups are **not encrypted** (they sit next to the original data) and therefore cannot be
downloaded. If the whole controller is lost they are gone too – that is what the **full backup** is for.

## Create a full backup

![Create a full backup](../../bilder/53-sicherung-erstellen-en.png)

1. Archive icon at the top (**Backup & archive**).
2. Running version, data version, data size, free storage and whether the automatic backup is on.
3. Enter a **passphrase** (min. 8 characters) twice. It is not stored anywhere – keep it in a password
   manager. Without it the backup cannot be restored.
4. **Also include**: monitoring history (values, traps, alerts) and firmware files are preselected,
   the app log is not. Sizes are shown next to them. If manuals are stored, AV Pilot also asks
   whether to include them ([guide 24](24-manuals.md)).
5. **Create full backup**. With a large history this can take a few minutes; the app keeps running.
   SQLite databases are saved as a consistent snapshot.

Always included: users and groups, connections, vaults and team vault, SSH keys, `known_hosts`,
certificate authority (`ca/`), TLS certificate, device inventory with credentials, alert rules,
mail/trap settings, archives and audit log.

The file is encrypted with **AES-256-GCM** (key from the passphrase via PBKDF2-SHA256, 600,000
rounds). Only the header with version, date and contents is readable; any change or a truncated
download is detected when restoring.

## Manage backups

![Manage backups](../../bilder/54-sicherung-liste-en.png)

1. **before update** (green) = automatic backup, **manual** (blue) = full backup, **before restore**
   (orange) = state right before a restore. The version the **data** comes from is shown.
2. **Download** (encrypted backups only).
3. **Copy to USB stick or SSD** – shown when an archive target is mounted (`LOG_ARCHIVE_DIRS`,
   default `/archive`, see [guide 17](17-storage-archive-siem.md)). The file goes into the folder
   `av-pilot-backups`.
4. **Restore** – see below.
5. **Upload backup** – bring a downloaded file (`.avpbak`) back onto the controller, e.g. after a reset
   or onto a replacement unit.

## Update the app on the Align Controller

How to update AV Pilot on the NETGEAR Align Controller (GB406) without losing data:

**Before**

1. In AV Pilot create a **full backup** and **download** it (and/or copy it to USB/SSD).
2. In the controller's app management note or photograph AV Pilot's **environment variables and port
   mappings**.
3. Check that the controller's **app license** is valid (*Settings → Configuration → App Licenses*).
   Without a license apps can neither be installed nor used after the first 3 months.

**Update**

4. The new version comes through the **NETGEAR Align AppHub**: under **Apps** update the existing AV Pilot
   app. The controller does not accept a self-built `.app` or the release downloads (see the notes below).
   Do **not delete** the old app first and do **not** create a second app –
   otherwise AV Pilot gets an empty data directory.
5. Set the app to **Running** under **Apps → Installed Apps** if it does not start by itself.

**Check afterwards**

6. Open AV Pilot and sign in with your existing account.
7. **F1 → About**: new version and build date.
8. Connections, devices, history and alerts are there; **system status** is green.
9. **Backup & archive** lists a new **before update** backup with the old data version.
10. Environment variables are still set (e.g. archive target, trap port).

**Notes on the Align Controller.** According to the NETGEAR user manual every app runs in its own
Docker container, app packages are verified by signature before installation, and offline images come
from the NETGEAR App Catalogue (*apphub.netgear.com → Export as USB Installed Image*). The controller does
not accept a self-built `.app` package (tested on a GB406, December 2026); AV Pilot reaches the controller
only through the Align AppHub. Whether the `/data` volume is kept on update has therefore not yet been
confirmed on real hardware. So download the full backup before every update. Controller
firmware and manual: [netgear.com/support/product/gb406](https://www.netgear.com/support/product/gb406).

## Restore

1. Enter the backup's passphrase in the **Passphrase** field above (not needed for automatic backups).
2. Choose **Restore** in the list and confirm.
3. AV Pilot checks the whole file, saves the current state as **before restore** and restarts. At start
   the data is swapped before any part of the app reads it.

![Restart after the restore](../../bilder/55-sicherung-neustart-en.png)

The page reloads by itself after the restart; sign in again if asked. The last restore is shown at the
top of the view and in the app log.

- **Whatever is not in the backup stays unchanged** – e.g. the app log or firmware files if they were
  not included.
- **Older backups** are converted to the current format after the restore.
- **Backups from a newer version** are refused: update AV Pilot to that version first. The automatic
  **before update** backup holds the *old* data version; with it you get back after a failed update,
  even after reinstalling the older app.
- If swapping the data fails at start, AV Pilot keeps the previous data.

## Move to a new controller

1. On the old controller create a full backup and download it.
2. On the new controller install AV Pilot, sign in with `admin`/`password` and change the password.
3. **Backup & archive → Upload backup**, choose the file.
4. Enter the passphrase and **Restore**. Afterwards the users and passwords from the backup apply.
5. Set environment variables and port mappings as on the old controller. With **active-active** back up
   each node separately and only restore the node that is replaced.

## Settings

| Variable | Default | Effect |
|---|---|---|
| `BACKUP_AUTO` | `on` | `off` = no automatic backup on a version change |
| `BACKUP_KEEP` | `3` | Number of automatic backups (before update / before restore) kept, 1–20 |

All actions are in the audit log (`backup.create`, `backup.download`, `backup.copy`, `backup.upload`,
`backup.restore`, `backup.delete`); start messages in the app log under `backup.startup`.
