# E2E-Testumgebung (manuell)

> Die **automatisierten** Tests (Unit, API, Protokolle, Simulatoren, Browser) startet `test/run.sh`.
> Beschreibung: [docs/tests/README.md](../docs/tests/README.md), Testkatalog: [docs/tests/testkatalog.md](../docs/tests/testkatalog.md).
> Diese Seite beschreibt die ältere, manuelle Umgebung für Sichtprüfungen.

```bash
docker compose -f test/docker-compose.yml up -d --build
```

- **test-sshd**: OpenSSH-Server, Benutzer `pilot` / Passwort `secret123`
- **test-web**: Nginx als Ziel für Port-Weiterleitungen
- **test-vnc**: TigerVNC (Xvnc :1, 1280x800), Passwort `secret123`
- **test-rdp**: xrdp + Xorg, Benutzer `pilot` / Passwort `secret123`
- **av-pilot-app**: <http://localhost:8080>

## Manueller Testablauf

1. **SSH**: Verbindung anlegen: Host `test-sshd`, Port 22, Benutzer `pilot`, Passwort `secret123`
2. „Verbindung testen" → Terminal-Tab öffnen
3. SFTP-Tab: Dateien hoch-/herunterladen
4. Schlüssel erzeugen → „Auf Server kopieren" → neue Verbindung mit Schlüssel-Auth
5. Weiterleitungen an der Verbindung:
   - `-L`: Bind `0.0.0.0:9090` → Ziel `test-web:80` → `curl localhost:9090`
   - `-D`: Bind `0.0.0.0:1080` → `curl --socks5-hostname localhost:1080 http://test-web/`
   - `-R`: Bind-Port `8899` → Ziel `test-web:80` → `docker exec test-sshd curl localhost:8899`
6. **VNC**: Verbindung Protokoll VNC, Host `test-vnc`, Port 5901, Passwort `secret123`
   → Desktop-Tab öffnet sich, xterm sichtbar, Tastatur/Maus testen
7. **RDP**: Verbindung Protokoll RDP, Host `test-rdp`, Port 3389, Benutzer `pilot`,
   Passwort `secret123` → Desktop-Tab; xrdp zeigt grafischen Login (NLA-Fallback):
   Passwort ins Login-Feld eingeben → Session mit xterm
8. **Archiv**: Archiv-Dialog → Export mit/ohne Zugangsdaten, Archiv erstellen,
   Wiederherstellen (Merge/Ersetzen)
