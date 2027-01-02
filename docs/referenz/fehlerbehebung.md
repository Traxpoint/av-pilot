# Fehlerbehebung und Browser-Kompatibilität

## Fehlerbehebung

| Problem | Ursache und Lösung |
|---|---|
| Browser warnt vor dem Zertifikat | Das selbstsignierte Zertifikat ist erwartbar. Einmalig bestätigen, eigenes Zertifikat per `TLS_CERT`/`TLS_KEY` einbinden oder die eigene Zertifizierungsstelle nutzen und ihr Root-Zertifikat verteilen ([Anleitung 21](../anleitungen/21-zertifizierungsstelle.md)). |
| Wirre Zeichen statt der Oberfläche | `http://` auf dem HTTPS-Port bei `HTTPS_REDIRECT=off`. Mit `https://` aufrufen oder die Umleitung einschalten. |
| Seite nicht erreichbar | Port-Freigabe (`-p 8080:8080`), `WEB_ALLOW` und `WEB_LISTEN_ADDRS` prüfen. Das Container-Log (`docker logs av-pilot`) nennt die gebundenen Adressen. |
| Geräte erreichen TFTP/SFTP nicht | Server aktiviert? Im Bridge-Modus `--network host` verwenden oder `PUBLIC_HOSTS` setzen und Ports veröffentlichen. Für TFTP die Client-IP in `TFTP_ALLOW` aufnehmen. |
| Gespeicherte Passwörter fehlen nach einem Neustart | Der Tresor ist gesperrt. Beim nächsten Login bzw. im Entsperren-Dialog das eigene Passwort eingeben. |
| Host-Key-Warnung | Der Server meldet einen anderen Schlüssel als beim ersten Verbinden. Nur bestätigen, wenn der Wechsel bekannt ist (z. B. Neuinstallation). |
| Admin-Passwort vergessen | Ein anderer Admin kann es zurücksetzen. Einen Wiederherstellungsweg ohne Admin gibt es nicht, daher mindestens zwei Admins anlegen. |

## Browser-Kompatibilität

| Browser | Linux | Windows | macOS | Mindestversion |
|---|---|---|---|---|
| Chrome / Chromium / Edge | ja | ja | ja | 90 |
| Firefox | ja | ja | ja | 88 |
| Safari | – | – | ja | 15 (Vollbild ab 16.4, ältere mit Fallback) |

Die Oberfläche nutzt nur verbreitete Standards (ES2020, Flexbox/Grid, WebSocket, Canvas). Für die
Zwischenablage gibt es einen Fallback-Dialog, falls die Clipboard-API nicht verfügbar ist (sie
erfordert HTTPS oder `localhost`).

## Umstieg von SSH Pilot Web

Mit v1.30.0 haben sich Image-, Programm- und Repo-Name geändert (`sshpilot-web` → `av-pilot`,
`Traxpoint/ssh-web-pilot` → `Traxpoint/av-pilot`; alte GitHub-Links werden weitergeleitet).
Das Datenformat in `/data` ist unverändert, AV Pilot liest es direkt weiter.

- **Docker:** Den alten Container stoppen und AV Pilot mit dem **bisherigen Volume** starten,
  z. B. `docker run -d --name av-pilot -p 8080:8080 -v sshpilot-data:/data av-pilot:<version>`.
- **Align Controller:** Weil der Image-Name neu ist, legt der Controller AV Pilot unter Umständen
  als neue App mit leerem Volume an. Vorher in der alten App unter *Archiv* ein (verschlüsseltes)
  Archiv exportieren, AV Pilot installieren, das Archiv dort importieren und die alte App entfernen.
- **Weiterhin gültig:** alte Exporte und verschlüsselte Archive (`sshpilot-export`,
  `sshpilot-enc-v1`), die Umgebungsvariable `SSHPILOT_TOKEN` (neu: `AVPILOT_TOKEN`) und die
  Browser-Einstellungen (werden beim ersten Aufruf übernommen).
- **Geändert:** SIEM-Meldungen tragen den App-Namen `av-pilot` (Filter im SIEM ggf. anpassen),
  neue 2FA-Einrichtungen erscheinen als „AV Pilot“; bestehende Authenticator-Einträge funktionieren weiter.

---
[← Zurück zum Handbuch](../README.md)
