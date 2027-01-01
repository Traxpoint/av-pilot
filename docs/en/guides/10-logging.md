# 10 · Logging: view, filter and archive activities

AV Pilot records all app activities in its own log: sign-ins, sessions (start, end, duration,
connection errors), changes to connections, devices, users and settings, device status changes,
SNMP traps, firmware transfers, network scans, maintenance and system warnings/errors. Passwords,
communities and keys are never logged.

Logging is available to **admins only**, because the entries contain user names and IP addresses.
Other users do not see the icon, and the server rejects their requests as well.

## Open the log viewer and filter

Click the **Logging** icon (scroll) in the top bar.

![Log viewer](../../../static/help/en/logs.png)

- **Filters:** time range (15 minutes up to everything, or custom), minimum level, category, event
  type, user and free text.
- **Only entries of the same kind:** clicking the level, category or user of a row filters by
  exactly that. The filter icon at the end of a row shows all entries of the same event type; the
  tooltip of the message shows the event code (e.g. `login.fail`).
- **Chips:** active filters appear as chips; ✕ removes one. Below, buttons show how the loaded
  entries are distributed over the categories – click to filter.
- **Live** refreshes every 5 seconds; **CSV / JSONL** downloads the filtered entries (up to 100,000);
  **Load older entries** searches further back.

All [audit log](../users-security.md) events also appear here. The audit log itself
(Security → Audit, `audit.jsonl`, SIEM export) stays as it is.

## Storage and archive

In the **Storage & archive** tab you see how much space the logs use and copy old log files to
external storage.

![Storage & archive](../../../static/help/en/logs-archive.png)

1. **Usage** against the limits: logs are kept for **at most 30 days or 1 GB in total** – whichever
   is reached first. AV Pilot then deletes the oldest files (hourly and whenever the size grows).
2. **Log files:** one file per day (UTC), large days in parts of 16 MB each.
3. Select files (click a row), choose the **archive target** and click **Archive selection**. Files are written
   gzip-compressed (typically 5–10 %) to `<target>/av-pilot-logs/`; **delete locally afterwards**
   frees space. **Enforce limits now** deletes whatever lies outside the limits.
4. **Archive targets** with status and free space. **Show archives** lists them; open them in the
   viewer, download them as `.gz` or delete them. Archives on external storage are never deleted
   automatically.

## Settings

| Setting | Meaning |
|---|---|
| **Retention (days)** | 1–30 days (default 30) |
| **Maximum size (MB)** | 10–1024 MB (default 1024) |
| **Store from level** | Info (default); Debug also records routine tasks, Warning/Error only problems |
| **Archive target** | one of the allowed directories |
| **Archive automatically before deleting** | files leaving the limits are first copied compressed to the archive target. If the target is missing (e.g. USB stick unplugged), the limits still apply; the error is logged |

## Mount external storage (USB drive, additional SSD)

AV Pilot runs in a container and only sees directories the host mounts. Archive targets are only
the paths listed in **`LOG_ARCHIVE_DIRS`** (comma-separated, default `/archive`).

1. Mount the drive on the host, e.g. a USB stick at `/media/usb` or the Align Controller's
   additional SSD at `/mnt/ssd`.
2. Give the container user (UID/GID **10001**) write access: `chown 10001:10001 /media/usb` for ext4,
   mount options `uid=10001,gid=10001` for FAT/exFAT/NTFS.
3. Mount it into the container:

```bash
docker run -d --name av-pilot -p 8080:8080 \
  -v avpilot-data:/data \
  -v /media/usb:/archive \
  -v /mnt/ssd/av-pilot:/archive-ssd \
  -e LOG_ARCHIVE_DIRS=/archive,/archive-ssd \
  av-pilot:<version>
```

   On the Align Controller, add the extra volume in the app management (`app.json` lists it as the
   optional volume `/archive`).
4. For USB sticks plugged in after start, mount the parent directory with propagation:
   `-v /media:/archive:rslave`.

If the app shows **same disk as /data**, the directory is not a separate drive (volume missing?).

## Privacy

When a user is deleted, their entries are pseudonymised (in the log files and in reachable archives).
A user's data export contains their log entries. Retention is capped at 30 days; archives on external
storage are your responsibility.
