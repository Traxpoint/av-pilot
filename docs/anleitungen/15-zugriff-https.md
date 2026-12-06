# 15 · Zugriff absichern: Netze, HTTPS, Zertifikat

WEB_ALLOW, WEB_LISTEN_ADDRS, TRUSTED_PROXIES, PORT, TLS_MODE, eigenes Zertifikat und Port-Weiterleitungen.

Diese Anleitung steht auch in der App: **F1** → Reiter **Anleitungen**.

## Wer darf die Oberfläche erreichen?

![Wer darf die Oberfläche erreichen?](../../static/help/de/net-vars.png)

1. `WEB_ALLOW`: Nur diese Netze oder Adressen dürfen die Oberfläche öffnen, z. B. `192.168.10.0/24,10.0.0.5`. Leer = alle. Bei Active-Active die IP des Partners aufnehmen. Achtung: Fehlt Ihr eigener PC in der Liste, sperren Sie sich aus; dann den Wert in der App-Verwaltung korrigieren.
2. `WEB_LISTEN_ADDRS`: Oberfläche nur auf diesen IP-Adressen des Controllers anbieten, z. B. nur im Management-LAN `192.168.10.20`. `0.0.0.0` = alle Schnittstellen; nicht vorhandene Adressen werden übersprungen. Wirkt nur, wenn die App die Schnittstellen des Controllers direkt sieht (Host-Netzwerk).
3. `TRUSTED_PROXIES`: Nur hinter einem Reverse-Proxy nötig: dessen IP-Adresse(n), z. B. `172.17.0.1`. Dann gilt die echte Client-IP aus `X-Forwarded-For` für `WEB_ALLOW`, Login-Bremse und Audit-Log.

## HTTPS, Port und eigenes Zertifikat

![HTTPS, Port und eigenes Zertifikat](../../static/help/de/tls-vars.png)

1. `PORT`: Port der Oberfläche, Standard `8080`. Bei einer Änderung auch die Port-Zuordnung der App und die `PEER_URL` des Partners anpassen.
2. `TLS_MODE`: `https` (Standard, nur HTTPS), `both` (HTTP auf `PORT` und HTTPS auf `TLS_PORT`) oder `off` (nur HTTP, nur hinter einem Reverse-Proxy mit TLS sinnvoll).
3. `TLS_PORT`: HTTPS-Port im Modus `both`, Standard `8443`.
4. `HTTPS_REDIRECT`: `on` leitet `http://`-Aufrufe auf dem HTTPS-Port auf `https://` um, `off` schaltet das ab.
5. `TLS_CERT` / `TLS_KEY`: Pfade zu eigenem Zertifikat und privatem Schlüssel (PEM) **im Container**, z. B. `/data/tls/avpilot.crt` und `/data/tls/avpilot.key`. Die Dateien müssen auf einem eingebundenen Volume liegen. Leer = selbstsigniertes Zertifikat (Browser-Warnung beim ersten Aufruf).

## Port-Weiterleitungen (SSH-Tunnel)

![Port-Weiterleitungen (SSH-Tunnel)](../../static/help/de/fwd-vars.png)

1. `FORWARD_PUBLIC`: Wer darf Weiterleitungen an Netzwerk-Adressen binden (nicht nur an 127.0.0.1)? `admin` (Standard), `all` oder `off`.
2. `FORWARD_ALLOW`: Quell-Adressen, die eine solche Weiterleitung annimmt, als CIDR-Liste, z. B. `192.168.10.0/24`. Leer = alle privaten Netze.

---
[← Zurück zum Handbuch](../README.md)
