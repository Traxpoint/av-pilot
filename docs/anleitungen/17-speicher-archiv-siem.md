# 17 · Speicher: Log-Archiv, Aufbewahrung, SIEM

Archivlaufwerk mit LOG_ARCHIVE_DIRS, Aufbewahrungsfristen, Größengrenzen, SIEM-Export und Sonstiges.

Diese Anleitung steht auch in der App: **F1** → Reiter **Anleitungen**.

## Archivlaufwerk einbinden

![Archivlaufwerk einbinden](../../static/help/de/arch-vars.png)

1. USB-Laufwerk oder zusätzliche SSD am Align Controller anschließen und in der App-Verwaltung als **Volume** mit dem Container-Pfad `/archive` einbinden. Das Ziel muss für Benutzer und Gruppe **10001** schreibbar sein.
2. `LOG_ARCHIVE_DIRS`: kommagetrennte Archivziele im Container, Standard `/archive`. Für mehrere Laufwerke weitere Volumes einbinden und alle angeben, z. B. `/archive,/archive2`. Nur diese Ziele sind in der Oberfläche wählbar.

## Archivziel in der App prüfen

![Archivziel in der App prüfen](../../static/help/de/logs-archive.png)

Logging-Symbol → Reiter **Speicher & Archiv**:

4. Das **Archivziel** zeigt Status und freien Platz. Fehlt es oder ist es „nicht schreibbar“, Volume-Zuordnung, `LOG_ARCHIVE_DIRS` und die Rechte (UID/GID 10001) prüfen.

Archivieren und automatisches Archivieren beschreibt die Anleitung *Logs ansehen, filtern und archivieren*.

## Aufbewahrung und Größengrenzen

![Aufbewahrung und Größengrenzen](../../static/help/de/ret-vars.png)

1. **App-Log**: `LOG_RETENTION_DAYS` (1–30, Standard 30), `LOG_MAX_MB` (10–1024, Standard 1024), `LOG_LEVEL` (`debug`, `info`, `warn`, `error`). Das sind Startwerte; danach gelten die Einstellungen im Logging.
2. **Überwachungsdatenbank**: `MONITORING_RAW_DAYS` (Rohwerte, Standard 7, mindestens 1), `MONITORING_RETENTION_DAYS` (Stundenwerte, Standard 365), `MONITORING_MAX_MB` (Größengrenze, Standard 5120, mindestens 100).
3. **Traps, Alarme, Audit**: `TRAP_RETENTION_DAYS` (Standard wie `AUDIT_RETENTION_DAYS`), `ALERT_RETENTION_DAYS` (Standard 365), `AUDIT_RETENTION_DAYS` (Standard 90), jeweils in Tagen.

Bei Tagen und `MONITORING_MAX_MB` bedeutet `0` „nie löschen“ bzw. „keine Grenze“. Die wirksamen Werte zeigt die Datenbank-Ansicht unter *Aufbewahrung* und *Größengrenze*.

## SIEM-Export und Sonstiges

![SIEM-Export und Sonstiges](../../static/help/de/misc-vars.png)

1. `SIEM_MODE`: Audit-Ereignisse an ein SIEM senden: `syslog_udp` (z. B. Wazuh), `syslog_tcp` oder `webhook`; `off` = aus.
2. `SIEM_TARGET`: `Host:Port` für Syslog, z. B. `192.168.10.50:514`, oder die URL des Webhooks.
3. `AVPILOT_TOKEN`: nur beim allerersten Start das Startpasswort für `admin`, danach ohne Wirkung. Kein API-Token.
4. `DATA_DIR` (Standard `/data`) und `RUST_LOG` (Konsolen-Log, Standard `info`) im Normalfall nicht ändern.

Alarm-Benachrichtigungen per Webhook oder Syslog sind davon getrennt und werden in der Oberfläche eingestellt.

---
[← Zurück zum Handbuch](../README.md)
