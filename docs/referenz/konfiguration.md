# Konfiguration (Umgebungsvariablen)


Diese Einstellungen erfolgen über Umgebungsvariablen der App (alles andere stellen Sie in der
Oberfläche ein). **Seit v1.59 lassen sich alle Werte auch im Admin-Menü [Einstellungen](../anleitungen/27-einstellungen.md)
setzen** (Zahnrad in der oberen Leiste rechts neben der Hilfe, nur Mitglieder einer Admin-Gruppe). Reihenfolge: Admin-Menü > Umgebungsvariable > Standard.
Gespeichert wird in `data/app-settings.json`; wirksam nach einem Neustart, den das Menü auslöst. Nur `DATA_DIR`,
`AVPILOT_TOKEN` und `SETTINGS_OVERRIDE` gibt es ausschließlich als Umgebungsvariable. Wo und wie Sie sie am Align Controller eintragen und wie gültige Werte aussehen,
zeigen die Anleitungen [12 bis 17](../anleitungen/12-umgebungsvariablen.md), z. B.
[Zweiten Align Controller koppeln](../anleitungen/13-active-active.md).

## Web-Oberfläche und TLS

| Variable | Standard | Bedeutung |
|---|---|---|
| `PORT` | `8080` | Port der Oberfläche (HTTPS; HTTP bei `TLS_MODE=off` oder `both`) |
| `PORT_AUTO` | `on` | Automatische Portwahl: Ist ein Port von AV Pilot (Oberfläche, TLS, TFTP, SFTP, Traps) belegt, braucht er Administratorrechte oder sperren ihn Browser, nimmt AV Pilot den bestmöglichen freien Port ([Anleitung 34](../anleitungen/34-einrichtungsassistent.md#ports-der-dienste-automatische-portwahl)). `off` = Ports genau wie eingestellt, Konflikte nur melden |
| `TLS_MODE` | `https` (mit `APP_ID`: `off`) | `https` = nur HTTPS · `both` = HTTP auf `PORT` und HTTPS auf `TLS_PORT` · `off` = nur HTTP |
| `TLS_PORT` | `8443` | HTTPS-Port im Modus `both` |
| `TLS_CERT` / `TLS_KEY` | *(leer)* | Eigenes Zertifikat und Schlüssel (PEM). Leer = Zertifikat der eigenen CA, wenn in der Schlüsselverwaltung eingeschaltet ([Anleitung 21](../anleitungen/21-zertifizierungsstelle.md)), sonst selbstsigniert in `data/tls/` |
| `HTTPS_REDIRECT` | `on` | `http://`-Aufrufe auf dem HTTPS-Port per 301 auf `https://` umleiten (`off` = aus) |
| `WEB_ALLOW` | *(leer = alle)* | CIDR-Allowlist für die Oberfläche, z. B. `192.168.1.0/24,10.0.0.5` |
| `TRUSTED_PROXIES` | *(leer = keiner)* | Reverse-Proxys, deren `X-Forwarded-For`/`X-Real-IP` für Client-IP, `WEB_ALLOW`, Login-Bremse und Audit-Log gilt, z. B. `127.0.0.1,172.17.0.1`. Ohne Eintrag zählt immer die direkte Peer-Adresse. |
| `WEB_LISTEN_ADDRS` | `0.0.0.0` | Nur auf diesen IP-Adressen lauschen (kommagetrennt) |
| `BASE_PATH` | *(leer = `/`)* | Pfad, unter dem ein Reverse-Proxy die Oberfläche ausliefert, z. B. `/av-pilot`. Anfragen werden mit und ohne Präfix angenommen ([Anleitung 29](../anleitungen/29-align-apphub.md)) |

## Anmeldung & Rechte

| Variable | Standard | Bedeutung |
|---|---|---|
| `SESSION_IDLE_HOURS` | `8` | Stunden ohne Nutzung, nach denen eine Anmeldung endet (z. B. Browser geschlossen). Ein offener Tab hält die Sitzung aktiv. `0` = kein Leerlauf-Timeout |
| `SESSION_MAX_DAYS` | `7` | Höchstdauer einer Anmeldung in Tagen (1–90), auch wenn sie laufend genutzt wird |
| `USER_IFACES` | *(leer = alle)* | Schnittstellen, an die normale Benutzer Verbindungen binden dürfen (Feld „Schnittstelle“ im Verbindungsdialog), z. B. `eth0,wlan0`. Admins dürfen immer jede vorhandene Schnittstelle wählen |

## Port-Weiterleitungen

| Variable | Standard | Bedeutung |
|---|---|---|
| `FORWARD_PUBLIC` | `admin` | Wer darf Weiterleitungen an Netzwerk-Adressen (alles außer `127.0.0.1`/`::1`) binden? `admin` = nur Admins · `all` = alle Benutzer · `off` = niemand |
| `FORWARD_ALLOW` | private Netze | Quell-IPs, die eine Weiterleitung auf einer Netzwerk-Adresse annimmt (CIDR-Liste). Standard: `127.0.0.0/8,::1/128,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,fc00::/7,fe80::/10` |

Ein SOCKS5-Proxy (`-D`) auf einer Netzwerk-Adresse startet nur mit Benutzername und Passwort
(RFC 1929). Im Browser oder mit `curl --socks5-hostname user:pass@controller:1080` angeben.

`TLS_MODE=off` ist nur hinter einem Reverse-Proxy mit TLS sinnvoll, da Passwörter sonst
unverschlüsselt übertragen werden.

## Firmware-Server

| Variable | Standard | Bedeutung |
|---|---|---|
| `TFTP_SERVER` | `off` | `on` = TFTP-Server fest einschalten (nur lesen, in der App nicht abschaltbar). Bei `off` startet er, wenn ein Admin ihn beim Firmware-Upload oder per Schalter im Firmware-Dialog wählt |
| `TFTP_SERVER_PORT` | `1069` | UDP-Port (69 erfordert Root) |
| `TFTP_ALLOW` | `192.168.0.0/16,10.0.0.0/8,172.16.0.0/12` | CIDR-Allowlist für TFTP-Clients |
| `TFTP_LISTEN_ADDR` | `0.0.0.0` | Nur bei `TFTP_SERVER=on`: nur auf diesen IP-Adressen lauschen (in der App geschaltete Instanzen binden an ihre Schnittstelle) |
| `SFTP_SERVER` | `off` | `on` = SFTP-Server fest einschalten (nur lesen; Host-Key in `data/ssh_host_ed25519`). Bei `off` startet er, wenn ein Admin ihn beim Firmware-Upload oder per Schalter im Firmware-Dialog wählt |
| `SFTP_SERVER_PORT` | `2222` | TCP-Port |
| `SFTP_LISTEN_ADDR` | `0.0.0.0` | Nur bei `SFTP_SERVER=on`: nur auf diesen IP-Adressen lauschen (in der App geschaltete Instanzen binden an ihre Schnittstelle) |
| `FW_SERVICE_MAX_IFACES` | `6` | Höchstzahl der Netzwerkschnittstellen, auf denen TFTP bzw. SFTP gleichzeitig laufen dürfen (1–64; je Schnittstelle eine Instanz) |
| `PUBLIC_HOSTS` | *(leer = automatisch)* | IP-Adressen, die der Firmware-Dialog als Download-Adressen anzeigt (z. B. im Bridge-Modus) |
| `NETIF_KINDS` | *(leer = automatisch)* | Art einzelner Schnittstellen festlegen, falls die Erkennung nicht passt, z. B. `eth1=wireless,usb0=wired` (Werte `wired`, `wireless`, `virtual`). Steuert die Kennzeichnung LAN/WLAN und die längeren WLAN-Wartezeiten der Discovery |

## SNMP

| Variable | Standard | Bedeutung |
|---|---|---|
| `SNMP_TRAP` | `on` | `off` = Trap-Empfänger abschalten |
| `SNMP_TRAP_PORT` | `1162` | UDP-Port des Trap-Empfängers (162 erfordert Root) |
| `SNMP_TRAP_LISTEN_ADDR` | `0.0.0.0` | Nur auf diesen IP-Adressen lauschen |

## Logging

| Variable | Standard | Bedeutung |
|---|---|---|
| `LOG_RETENTION_DAYS` | `30` | Startwert der Aufbewahrung des App-Logs (1–30 Tage; danach in der Oberfläche einstellbar) |
| `LOG_MAX_MB` | `1024` | Startwert der Maximalgröße aller Log-Dateien (10–1024 MB) |
| `LOG_LEVEL` | `info` | Startwert „Speichern ab Level“: `debug`, `info`, `warn`, `error` |
| `LOG_ARCHIVE_DIRS` | `/archive` | Kommagetrennte Archivziele (eingebundene Volumes, z. B. USB-Laufwerk oder SSD); nur diese sind in der Oberfläche wählbar. Schreibbar für UID 10001 |

Die in der Oberfläche gespeicherten Werte (`logs/settings.json`) haben Vorrang. Siehe
[Anleitung 10](../anleitungen/10-logging.md).

## Audit, SIEM und Sonstiges

| Variable | Standard | Bedeutung |
|---|---|---|
| `AUDIT_RETENTION_DAYS` | `90` | Audit-Ereignisse nach so vielen Tagen löschen (0 = nie) |
| `MONITORING_RAW_DAYS` | `7` | Rohwerte der Geräteabfragen so viele Tage behalten (min. 1), danach nur Stundenwerte |
| `MONITORING_RETENTION_DAYS` | `365` | Stundenwerte nach so vielen Tagen löschen (0 = nie) |
| `TRAP_RETENTION_DAYS` | wie `AUDIT_RETENTION_DAYS` (`90`) | Traps nach so vielen Tagen löschen (0 = nie) |
| `MONITORING_MAX_MB` | `5120` | Größengrenze der Monitoring-Datenbank in MB (0 = keine, min. 100); darüber löscht die Wartung die ältesten Rohwerte, dann die ältesten Stundenwerte (der letzte Tag Rohwerte und 7 Tage Stundenwerte bleiben) |
| `ALERT_RETENTION_DAYS` | `365` | Beendete Schwellwert-Alarme nach so vielen Tagen löschen (0 = nie) |
| `HEARTBEAT_URL` | *(leer)* | URL, die AV Pilot regelmäßig aufruft, solange die Selbstüberwachung keine Störung meldet (z. B. Healthchecks.io, Uptime Kuma Push). Bleibt der Aufruf aus, meldet der externe Dienst den Ausfall |
| `HEARTBEAT_INTERVAL` | `60` | Abstand der Heartbeat-Aufrufe in Sekunden (30–3600) |
| `HEARTBEAT_MAIL_HOUR` | *(leer)* | Stunde (0–23, UTC) für eine tägliche Statusmail an die Alarm-Empfänger |
| `CLOCK_NTP_SERVER` | *(leer)* | NTP-Server für die stündliche Uhrprüfung (z. B. IP des Align Controllers); ohne Angabe dient der `Date`-Header der `HEARTBEAT_URL` als Referenz |
| `SIEM_MODE` | `off` | `syslog_udp` (z. B. Wazuh), `syslog_tcp` oder `webhook` (HTTP POST, JSON) |
| `SIEM_TARGET` | `127.0.0.1:514` | `Host:Port` für Syslog oder URL für den Webhook |
| `DATA_DIR` | `/data` (lokal `./data`; .deb/.rpm: `/var/lib/av-pilot`) | Datenverzeichnis; als Volume einhängen |
| `BACKUP_AUTO` | `on` | Automatische Sicherung der alten Daten beim ersten Start einer neuen Version (`off` = keine). Siehe [Anleitung 22](../anleitungen/22-sicherung-und-update.md) |
| `BACKUP_KEEP` | `3` | So viele automatische Sicherungen (vor Update / vor Wiederherstellung) bleiben in `data/backups`, 1–20 |
| `AVPILOT_TOKEN` | *(leer)* | Nur beim allerersten Start: Startpasswort für `admin`. Kein API-Token |
| `RUST_LOG` | `info` | Level der Konsolenausgabe |
| `HOSTNAME` | Hostname des Containers | Name dieses Knotens in Mails, Webhooks und Syslog-Meldungen |
| `MULTIEXEC_TIMEOUT` | `60` | Multi-Exec: maximale Laufzeit eines Befehls je Verbindung in Sekunden (5–3600) |
| `NETWORK_MODE` | `auto` | `auto` = erkennen, ob der Container die Netzwerkkarten des Controllers sieht · `host` = volle Funktion · `bridge` = eigenes Container-Netz: Multicast-Erkennung entfällt, Hinweise in Discovery und Firmware ([Anleitung 29](../anleitungen/29-align-apphub.md)) |
| `SETTINGS_OVERRIDE` | `on` | `off` = alle im Admin-Menü **Einstellungen** gespeicherten Werte ignorieren (Notbremse, falls ein Wert den Zugang verhindert). Nur als Umgebungsvariable |
| `PEER_URL` | *(leer)* | Active-Active: Adresse des zweiten AV-Pilot-Knotens, z. B. `https://10.0.0.2:8080` (leer = keine Redundanz) |
| `PEER_KEY` | *(leer)* | Active-Active: gemeinsamer Schlüssel beider Knoten, mind. 32 Zeichen |
| `PEER_ADOPT` | `off` | Active-Active: `on` = dieser Knoten übernimmt beim ersten Abgleich die Konfiguration des Partners und verwirft seine eigenen Geräte samt Verlauf. Nur nötig, wenn beide Knoten schon Geräte hatten; danach wieder `off` |
| `PEER_ALLOW_HTTP` | `off` | Active-Active: `on` erlaubt `PEER_URL` mit `http://` (nur in abgeschotteten Netzen; Inhalte sind trotzdem signiert und die Konfiguration verschlüsselt) |
| `PEER_TLS_VERIFY` | `auto` | Active-Active: TLS-Zertifikat des Partners gegen die Root der eigenen CA prüfen. `auto` = sobald beide Knoten ein Zertifikat dieser CA nutzen, `on` = immer (ohne gemeinsame CA keine Verbindung), `off` = nie (Inhalte bleiben signiert). Siehe [Anleitung 21](../anleitungen/21-zertifizierungsstelle.md) |
| `PEER_TRAPS` | `local` | Active-Active: `local` (Traps nur an einen Knoten), `both` (an beide, nur der zuständige benachrichtigt), `relay` (an den Partner weiterreichen) |

## Datenverzeichnis

| Pfad in `/data` | Inhalt |
|---|---|
| `store.json` | Verbindungen, Gruppen, Makros & Skripte (Bibliothek), Schlüsselregister (ohne Tresor-Geheimnisse) |
| `auth.json` | Benutzer, Gruppen, Sitzungen, LDAP- und OIDC-Konfiguration |
| `vaults/` | Verschlüsselte Tresore pro Benutzer und Team-Tresor |
| `keys/` | Private SSH-Schlüssel |
| `known_hosts` | Bekannte Host-Keys (Trust-On-First-Use) |
| `rdp_known_hosts.json` | Bekannte RDP-Server-Schlüssel (SHA-256, Trust-On-First-Use) |
| `firmware/` | Firmware-Ablage |
| `devices/` | Geräte-Inventar und Überwachungs-Einstellungen (`inventory.db`, SQLite; bis v1.37 `devices.json`, nach der Übernahme als `devices.json.migriert` aufbewahrt), verschlüsselte Geräte-Zugangsdaten (`secrets.json`) |
| `monitoring.db` (+ `-wal`, `-shm`) | Monitoring-Datenbank (SQLite): Abfrageverlauf, Stundenwerte, Traps |
| `archives/` | Serverseitige Archive |
| `audit.jsonl` | Audit-Log (Rotation bei ca. 5 MB, 5 Sicherungen `audit.jsonl.1`–`.5`) |
| `logs/` | App-Log: `app-JJJJ-MM-TT-NNN.jsonl` (ein Teil je 16 MB), `settings.json`, `events.json`; max. 30 Tage / 1 GB |
| `tls/` | Selbstsigniertes Zertifikat |
| `ca/` | Eigene Zertifizierungsstelle (Root-Schlüssel nur verschlüsselt, Zwischen-CA, Zertifikat der Weboberfläche) |
| `sshca/` | SSH-Zertifizierungsstelle (`sshca.json`, Schlüssel `user_ca`/`host_ca`, 0600) |
| `backups/` | Komplett-Sicherungen (`*.avpbak`): manuell (verschlüsselt), automatisch vor Updates/Wiederherstellungen (unverschlüsselt); `last-restore.json` |
| `app-settings.json` | Im Admin-Menü **Einstellungen** gespeicherte Parameter (0600), ggf. ausstehende Bestätigung von Netzwerk-Änderungen |
| `app-version.json` | Version, die die Daten zuletzt geschrieben hat (löst die automatische Sicherung beim Versionswechsel aus) |
| `peer-node.id` | Knoten-ID für Active-Active |
| `ssh_host_ed25519` | Host-Key des SFTP-Servers |

Sensible Dateien werden mit Rechten `0600` angelegt. Private Schlüssel in `keys/` sind nur durch
ihre eigene Passphrase geschützt, daher das Volume entsprechend absichern.

> **Ältere Installationen:** Verbindungen ohne Besitzer (vor Einführung des Tresors angelegt)
> werden ab v1.28.0 beim Start automatisch umgestellt: Besitzer wird der erste Admin, die
> Zugangsdaten wandern in den Team-Tresor (Team-Verbindung). Benutzer mit Sichtrecht können sie
> weiter nutzen, aber nicht mehr einsehen oder ändern. Dasselbe gilt für importierte Verbindungen.

---
[← Zurück zum Handbuch](../README.md)
