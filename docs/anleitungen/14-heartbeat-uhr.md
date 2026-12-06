# 14 · 24/7-Betrieb: Heartbeat, Uhrprüfung, Statusmail

HEARTBEAT_URL, HEARTBEAT_INTERVAL, HEARTBEAT_MAIL_HOUR und CLOCK_NTP_SERVER.

Diese Anleitung steht auch in der App: **F1** → Reiter **Anleitungen**.

## Variablen eintragen

![Variablen eintragen](../../static/help/de/hb-vars.png)

Die Selbstüberwachung meldet Störungen per Mail, aber nicht, wenn der ganze Controller steht. Dafür ruft AV Pilot regelmäßig eine Adresse bei einem externen Überwachungsdienst auf. Bleibt der Aufruf aus, alarmiert der Dienst.

1. `HEARTBEAT_URL`: die Ping-Adresse aus dem Dienst, z. B. `https://hc-ping.com/<uuid>` (Healthchecks.io) oder `https://kuma.example.local/api/push/<token>` (Uptime Kuma, Monitor-Typ „Push“). Muss mit `http://` oder `https://` beginnen.
2. `HEARTBEAT_INTERVAL`: Abstand in Sekunden, 30–3600, Standard `60`. Im Dienst eine Karenzzeit von mindestens dem Doppelten einstellen.
3. `HEARTBEAT_MAIL_HOUR`: Stunde 0–23 in **UTC** für eine tägliche Statusmail an die Alarm-Empfänger, z. B. `6` = 7 Uhr MEZ bzw. 8 Uhr MESZ. Leer = keine Statusmail.
4. `CLOCK_NTP_SERVER`: NTP-Server für die stündliche Uhrprüfung, z. B. die IP des Align Controllers oder `pool.ntp.org` (UDP 123; anderer Port als `host:port`). Leer = der `Date`-Header der Heartbeat-Antwort dient als Referenz.

Meldet die Selbstüberwachung eine Störung, lässt AV Pilot den Heartbeat absichtlich aus, damit der externe Dienst ebenfalls alarmiert.

## Wirkung prüfen

![Wirkung prüfen](../../static/help/de/hb-ok.png)

Gelbes Datenbank-Symbol über dem Gerätebaum → **Systemzustand**:

1. *Heartbeat*: „letzter Heartbeat vor … s“. Bei „Heartbeat fehlgeschlagen“ Adresse, DNS und Internetzugang des Controllers prüfen.
2. *Systemuhr*: Abweichung und Quelle. Weicht die Uhr mehr als 2 min ab, NTP am Align Controller einschalten.

---
[← Zurück zum Handbuch](../README.md)
