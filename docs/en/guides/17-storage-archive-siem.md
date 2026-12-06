# 17 · Storage: log archive, retention, SIEM

Archive drive with LOG_ARCHIVE_DIRS, retention periods, size limits, SIEM export and other settings.

This guide is also built into the app: **F1** → tab **Guides**.

## Mount an archive drive

![Mount an archive drive](../../../static/help/en/arch-vars.png)

1. Connect a USB drive or an additional SSD to the Align Controller and mount it in the app management as a **volume** with the container path `/archive`. The target must be writable for user and group **10001**.
2. `LOG_ARCHIVE_DIRS`: comma-separated archive targets inside the container, default `/archive`. For several drives, mount more volumes and list them all, e.g. `/archive,/archive2`. Only these targets can be selected in the interface.

## Check the archive target in the app

![Check the archive target in the app](../../../static/help/en/logs-archive.png)

Logging icon → tab **Storage & archive**:

4. The **archive target** shows status and free space. If it is missing or “not writable”, check the volume mapping, `LOG_ARCHIVE_DIRS` and the permissions (UID/GID 10001).

Archiving and automatic archiving are described in the guide *View and filter logs, archive old logs*.

## Retention and size limits

![Retention and size limits](../../../static/help/en/ret-vars.png)

1. **App log**: `LOG_RETENTION_DAYS` (1–30, default 30), `LOG_MAX_MB` (10–1024, default 1024), `LOG_LEVEL` (`debug`, `info`, `warn`, `error`). These are initial values; afterwards the settings in Logging apply.
2. **Monitoring database**: `MONITORING_RAW_DAYS` (raw values, default 7, at least 1), `MONITORING_RETENTION_DAYS` (hourly values, default 365), `MONITORING_MAX_MB` (size limit, default 5120, at least 100).
3. **Traps, alerts, audit**: `TRAP_RETENTION_DAYS` (default like `AUDIT_RETENTION_DAYS`), `ALERT_RETENTION_DAYS` (default 365), `AUDIT_RETENTION_DAYS` (default 90), each in days.

For days and `MONITORING_MAX_MB`, `0` means “never delete” or “no limit”. The database view shows the effective values under *Retention* and *Size limit*.

## SIEM export and other settings

![SIEM export and other settings](../../../static/help/en/misc-vars.png)

1. `SIEM_MODE`: send audit events to a SIEM: `syslog_udp` (e.g. Wazuh), `syslog_tcp` or `webhook`; `off` = off.
2. `SIEM_TARGET`: `host:port` for syslog, e.g. `192.168.10.50:514`, or the webhook URL.
3. `AVPILOT_TOKEN`: only on the very first start, the initial password for `admin`; no effect afterwards. Not an API token.
4. `DATA_DIR` (default `/data`) and `RUST_LOG` (console log, default `info`): normally leave unchanged.

Alert notifications via webhook or syslog are separate and set in the interface.

---
[← Back to the manual](../README.md)
