# Anleitung 29: AV Pilot als App im NETGEAR Align AppHub

Auf den NETGEAR Align Controller kommen Apps **ausschließlich über den NETGEAR Align AppHub**. Der
Controller installiert nur Pakete, die der AppHub selbst erzeugt; eine selbst gebaute `.app` lehnt er
ab. AV Pilot ist im AppHub noch nicht verfügbar. Diese Anleitung beschreibt, was AV Pilot für den
Betrieb im AppHub mitbringt (seit v1.61.0) und welche Angaben eine Einreichung braucht.

> **v1.61.0 ist die erste Version von AV Pilot, die die technischen Anforderungen des Align AppHub an
> App-Images erfüllt.** Frühere Versionen erfüllen sie nicht und eignen sich nicht für eine Einreichung.
> Offen sind nur Schritte auf NETGEAR-Seite: Publisher-Zugang, Prüfung und Freigabe durch NETGEAR.

## Was AV Pilot im AppHub-Betrieb selbst erkennt

Der Controller setzt im Container die Variablen `APP_NAME` (Kurzname) und `APP_ID`. Ist `APP_ID`
gesetzt, gilt:

| Bereich | Verhalten |
|---|---|
| Pfad der Oberfläche | `/apps/<APP_NAME>/` (z. B. `/apps/av-pilot/`). Anfragen werden mit und ohne Präfix angenommen; fester Wert über `BASE_PATH`, Proxys können ihn per `X-Forwarded-Prefix` mitteilen |
| Verschlüsselung | `TLS_MODE=off`: Der Controller-Proxy spricht HTTP mit dem Container und übernimmt HTTPS selbst. Ein ausdrücklich gesetztes `TLS_MODE` hat Vorrang |
| Lebendprüfung | `GET /health` liefert `200 {"status":"ok"}`, ohne Anmeldung und auch bei gesetztem `WEB_ALLOW`. Die ausführliche Prüfung bleibt `/healthz` |
| Angaben für den Controller | Beim Start schreibt AV Pilot `/align-host/align-app.json` mit `APP_NAME`, `APP_ID`, `CREATED_AT`, Version, Erstellzeit, Pfad der Oberfläche, Netzwerkmodus und Erst-Anmeldung |
| Netzwerk | Ohne Host-Netz (`NETWORK_MODE=auto` erkennt das) entfällt die Erkennung per Multicast und Broadcast; Discovery und Firmware-Dienste zeigen einen Hinweis. Siehe unten |

## Angaben für die Einreichung im AppHub

| Feld | Wert |
|---|---|
| Anzeigename / Kurzname | AV Pilot / `av-pilot` (8 Zeichen, Grenze 16) |
| Version | wie das Release, z. B. `1.61.0` |
| Kategorie | AV |
| Lizenz | `GPL-3.0-or-later` |
| Beschreibung | AV-Geräte Verbindungsmanager und Überwachung für den NETGEAR Align Controller |
| Icon | `static/icon-512.png` (PNG, 512 × 512) |
| Release Notes | `av-pilot-<version>-release-notes.txt` aus dem Release (Klartext, ≤ 64 KB) |
| Produkt-, Doku-, Support-URL | `https://github.com/Traxpoint/av-pilot`, `…/tree/master/docs`, `…/issues` |
| Image / Digest | `ghcr.io/traxpoint/av-pilot:<version>` und der Digest aus `av-pilot-<version>-image.txt` (linux/amd64, öffentlich) |
| Verifikation | `digest`; `digest+cosign`, sobald die cosign-Secrets gesetzt sind (Workflow `container.yml`) |
| Web-Port | `8080`, WebSocket **an** (Terminal, RDP, VNC) |
| Lebendprüfung | Pfad `/health`, Start-Toleranz 60 s, Intervall 30 s, Timeout 5 s, 3 Versuche |
| Volume | `/data`, mindestens 10 GiB (siehe Speicher) |
| Zusatzports (optional) | `1162/udp` SNMP-Traps, `1069/udp` TFTP, `2222/tcp` SFTP |
| Profil | P1 reicht für Zugang, Inventar und SNMP-Abfrage. Discovery per Multicast, TFTP/SFTP je Netzwerkkarte und Traps auf Port 162 brauchen Host-Netz bzw. P2 (`NET_RAW`, `NET_BIND_SERVICE`) |

## Ressourcen (Messung)

Gemessen mit v1.61.0 (Release-Build) und allen 9 Demo-Szenarien (350 Geräte, 9 Gruppen) über 3 Minuten:

| Messgröße | Wert |
|---|---|
| Arbeitsspeicher leer (nach dem Start) | ca. 22 MB |
| Arbeitsspeicher mit 350 Geräten | 175–200 MB |
| CPU im Ruhebetrieb | unter 1 % eines Kerns |
| Daten in `/data` direkt nach dem Laden | ca. 175 MB |

Die Demo-Geräte werden simuliert und nicht über das Netz abgefragt. Echte SNMP-Abfragen, offene
RDP-/VNC-Sitzungen (Bildkodierung) und die nächtliche Datenbank-Wartung brauchen zusätzlich Spitzen
an CPU und Speicher. Empfehlung für die Einreichung:

| Ressource | Anfrage | Grenze |
|---|---|---|
| CPU | `250m` | `2000m` |
| Arbeitsspeicher | `256Mi` | `1Gi` |
| Speicher (`/data`) | 10 GiB | – |

Mit 10 GiB passen Monitoring-Datenbank (`MONITORING_MAX_MB`, Standard 5 GB), App-Log (`LOG_MAX_MB`,
Standard 1 GB) und drei automatische Sicherungen. Bei kleinerem Volume diese Grenzen im Admin-Menü
**Einstellungen** senken.

## Ohne Host-Netz

Im AppHub läuft eine App standardmäßig im eigenen Container-Netz. Dann gilt:

- **Funktioniert:** SSH, Telnet, RDP, VNC, Geräte-Inventar, SNMP-Abfrage, Verfügbarkeitsprüfung,
  Discovery per TCP-Ports und SNMP, Mail und Webhooks – sofern der Controller in die AV-Netze routet.
- **Entfällt:** Erkennung per mDNS, SAP, Q-SYS, sACN, Art-Net und Crestron-Broadcast; die
  Schnittstellenliste zeigt nur den Container; TFTP/SFTP je Netzwerkkarte und automatische
  Download-Adressen (dafür `PUBLIC_HOSTS` setzen).
- `NETWORK_MODE=host` bzw. `bridge` überschreibt die Erkennung.

Volle Funktion braucht Host-Netz; das vergibt NETGEAR nur auf Antrag.
