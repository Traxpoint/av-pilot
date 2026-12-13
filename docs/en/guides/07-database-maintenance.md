# 7 · Maintain the monitoring database

All periodically collected data (every device poll and all traps) is stored in the embedded SQLite
database `data/monitoring.db`. AV Pilot looks after it itself: every hour raw values are aggregated into
hourly values and old data is deleted according to the retention periods. The **database maintenance**
view shows the state and offers actions for special cases.

The view is for admins only. You recognise it by the **yellow database icon** above the device tree;
users without admin rights do not see the icon.

## Check the state

Open **Devices & monitoring** and click the yellow **database icon**.

![Database maintenance](../../../static/help/en/db.png)

1. **Database icon** (yellow): opens the view.
2. **Usage**: used and free space in the file. Below it: size (file and WAL), free disk space, retention
   periods, aggregation progress and the time of the last maintenance, compaction and integrity check.
3. **Tables**: rows, storage, number of devices and oldest/newest entry for raw values, hourly values and
   SNMP traps.
4. **Actions** (see below).

## Actions

| Button | Effect | When useful |
|---|---|---|
| **Maintain now** | aggregates raw values and deletes expired data immediately (otherwise hourly) | after changing a retention period |
| **Check integrity** | `PRAGMA integrity_check`, reports errors in the file | after a power cut or hard restart |
| **Compact** | `VACUUM`, returns free space to the disk | when “free” is large, e.g. after “Delete history” |
| **Delete history** | deletes all measurements (raw and hourly); traps stay | e.g. before handing over to a customer |
| **Refresh** | reloads the view | – |

All actions are written to the audit log. **Delete history** asks first and cannot be undone.

## Retention and backup

Set the retention periods with environment variables (see [configuration](../configuration.md)):

| Variable | Default | Meaning |
|---|---|---|
| `MONITORING_RAW_DAYS` | 7 | keep raw values (every poll) this long, then only hourly values |
| `MONITORING_RETENTION_DAYS` | 365 | keep hourly values this long (0 = unlimited) |
| `TRAP_RETENTION_DAYS` | 90 | keep traps this long (0 = unlimited) |

**Backup:** the full backup (archive icon → *Backup & archive*) includes the monitoring database as a consistent snapshot while the app keeps running, see [guide 22](22-backup-and-update.md).

---
[← 6 · Traps and e-mail](06-traps-and-email.md) · [Manual](../README.md) · Next: [8 · Users and roles →](08-users-and-roles.md)
