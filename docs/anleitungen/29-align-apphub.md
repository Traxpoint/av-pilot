# Anleitung 29: AV Pilot und der NETGEAR Align AppHub

Auf den NETGEAR Align Controller kommen Apps **ausschließlich über den NETGEAR Align AppHub**. Eine
selbst gebaute `.app` oder die Downloads aus den GitHub-Releases lassen sich dort nicht installieren.
AV Pilot ist im AppHub noch nicht verfügbar.

> **v1.61.0 ist die erste Version von AV Pilot, die die technischen Anforderungen des Align AppHub an
> App-Images erfüllt.** Frühere Versionen erfüllen sie nicht. Offen sind nur Schritte auf
> NETGEAR-Seite.

## Betrieb hinter einem Reverse Proxy

Seit v1.61.0 lässt sich AV Pilot unter einem Unterpfad und ohne eigenes HTTPS betreiben:

| Bereich | Verhalten |
|---|---|
| Pfad der Oberfläche | fester Unterpfad über `BASE_PATH` (z. B. `/av-pilot`), oder der Proxy teilt ihn per `X-Forwarded-Prefix` mit. Anfragen werden mit und ohne Präfix angenommen |
| Verschlüsselung | `TLS_MODE=off`, wenn der Proxy HTTPS übernimmt |
| Lebendprüfung | `GET /health` liefert `200 {"status":"ok"}`, ohne Anmeldung. Die ausführliche Prüfung bleibt `/healthz` |
| Netzwerk | `NETWORK_MODE` (`auto`, `host`, `bridge`). Ohne Host-Netz entfällt die Erkennung per Multicast und Broadcast; siehe unten |

Das Container-Image steht zu jedem Release unter `ghcr.io/traxpoint/av-pilot:<version>` bereit, der
sha256-Digest in `av-pilot-<version>-image.txt` im Release.

## Ressourcen (Messung)

Gemessen mit v1.61.0 (Release-Build) und allen 9 Demo-Szenarien (350 Geräte, 9 Gruppen) über 3 Minuten:

| Messgröße | Wert |
|---|---|
| Arbeitsspeicher leer (nach dem Start) | ca. 22 MB |
| Arbeitsspeicher mit 350 Geräten | 175–200 MB |
| CPU im Ruhebetrieb | unter 1 % eines Kerns |
| Daten in `/data` direkt nach dem Laden | ca. 175 MB |

Die Demo-Geräte werden simuliert und nicht über das Netz abgefragt. Echte SNMP-Abfragen, offene
RDP-/VNC-Sitzungen und die nächtliche Datenbank-Wartung brauchen zusätzlich CPU und Speicher. Für
`/data` sind 10 GiB sinnvoll (Überwachungsdatenbank, App-Log, drei automatische Sicherungen); bei
kleinerem Volume `MONITORING_MAX_MB` und `LOG_MAX_MB` im Admin-Menü **Einstellungen** senken.

## Ohne Host-Netz

- **Funktioniert:** SSH, Telnet, RDP, VNC, Geräte-Inventar, SNMP-Abfrage, Verfügbarkeitsprüfung,
  Discovery per TCP-Ports und SNMP, Mail und Webhooks, sofern der Host in die AV-Netze routet.
- **Entfällt:** Erkennung per mDNS, SAP, Q-SYS, sACN, Art-Net und Crestron-Broadcast; die
  Schnittstellenliste zeigt nur den Container; TFTP/SFTP je Netzwerkkarte und automatische
  Download-Adressen (dafür `PUBLIC_HOSTS` setzen).
- `NETWORK_MODE=host` bzw. `bridge` überschreibt die Erkennung.
