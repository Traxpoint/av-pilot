# Testkatalog

Jeder automatisierte Test hat eine feste **Test-ID**. Sie steht im Testnamen im Code und in der Ausgabe
des Testlaufs. Dieser Katalog beschreibt zu jeder ID, **was** geprüft wird, **wie** (Ablauf) und **welches
Ergebnis** erwartet wird. `test/run.sh docs` prüft bei jedem Lauf, dass Katalog und Code zusammenpassen.

Aufbau der IDs: `<Stufe>-<Bereich>-<Nummer>`, z. B. `API-AUTH-05`. Stufen: `API` (Integration),
`PROTO` (Protokolle), `SIM` (Simulatoren), `UI` (Browser). Die Rust-Unit-Tests stehen in
[unit-tests.md](unit-tests.md).

Gemeinsam für alle Tests dieser Seite: Jede Testdatei startet **ihre eigene** AV-Pilot-Instanz mit leerem
Datenverzeichnis unter `/tmp`, freiem Port und `TLS_MODE=off` (außer bei den HTTPS-Tests) und meldet
sich, wo nötig, als Standard-Admin an (Passwort wird beim ersten Login auf ein Testpasswort geändert).
Nach der Datei wird die Instanz beendet und das Datenverzeichnis gelöscht. Tests verändern also nie
eine produktive Installation.

**Inhalt**

1. [Integration (API)](#1-integration-stufe-api) – ohne Zusatzdienste
2. [Protokolle](#2-protokolle-stufe-proto) – gegen echte Server in Containern und lokale Empfänger
3. [Simulatoren](#3-simulatoren-stufe-sim) – simulierte AV-, Licht- und Steuerungsgeräte
4. [Browser](#4-browser-stufe-ui) – die Weboberfläche in Chromium

---

## 1. Integration (Stufe `api`)

Ausführen: `test/run.sh api` · einzelne Datei: `node --test test/integration/<datei>`
Voraussetzung: gebaute App (`cargo build --locked`), Node.js 22. Keine Container, kein root.

### 1.1 Start und Grundschutz – [`01-start.test.mjs`](../../test/integration/01-start.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-START-01 | Start mit leerem Datenverzeichnis | App starten, `GET /healthz` | 200, `status: ok`, keine Version ohne Anmeldung, Prüfungen poller, inventory_db, monitoring_db, disk, tasks vorhanden |
| API-START-02 | Anlage des Datenverzeichnisses | Dateien nach dem Start ansehen | `auth.json` mit Rechten 0600, `monitoring.db`, `devices/inventory.db` existieren |
| API-START-03 | Auslieferung der Oberfläche | `GET /`, `app.js`, `i18n.js`, `style.css`, `icons.js`, `desktop.js`, `vendor/xterm.min.js`, `icon.svg` | 200, HTML mit Titel „AV Pilot“ |
| API-START-04 | Sicherheits-Header | `/`, `/api/auth/status`, `/healthz` abrufen | `X-Frame-Options: DENY`, `nosniff`, `Referrer-Policy: no-referrer`, CSP mit `default-src 'self'` und `frame-ancestors 'none'`, WebSockets nur zum eigenen Host |
| API-START-05 | Anmeldepflicht | geschützte Endpunkte ohne bzw. mit falschem Token | 401 für `/api/state`, `/api/devices`, `/api/users`, `/api/logs`, `/api/audit`, `/api/health`, `/api/netifs` |
| API-START-06 | Öffentlicher Status | `GET /api/auth/status` ohne Anmeldung | `authenticated: false`, kein Benutzername, `open_access: false` |
| API-START-07 | Pfad-Tricks | `/../../etc/passwd`, `/%2e%2e/Cargo.toml`, Verzeichnis `/vendor/` | kein Dateiinhalt außerhalb von `static/`, App läuft weiter |
| API-START-08 | Größenbegrenzung | Login-Anfrage mit 1,2 MB | 413 (Body-Limit 1 MB) |
| API-START-09 | Sauberes Beenden | `SIGTERM` an eine zweite Instanz | Prozess endet mit Exit-Code 0 |

### 1.2 Anmeldung und Sitzungen – [`02-auth.test.mjs`](../../test/integration/02-auth.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-AUTH-01 | Erzwungener Passwortwechsel | Login `admin`/`password`, dann `/api/state` | Login 200 mit `must_change_password: true`; `/api/state` 403 `password_change_required`; Status bleibt erreichbar |
| API-AUTH-02 | Passwortregeln | zu kurzes, gleiches Passwort, falsches aktuelles Passwort, dann gültiger Wechsel | die drei ersten abgelehnt; danach altes Passwort 401, neues 200, volles Arbeiten |
| API-AUTH-03 | Keine Benutzer-Aufzählung | falsches Passwort für `admin` und für unbekannten Namen | beide 401 mit derselben Fehlermeldung |
| API-AUTH-04 | Abmelden | Login, Logout, erneuter Zugriff | Token danach ungültig (401) |
| API-AUTH-05 | Login-Bremse je Benutzer und Adresse | 10 Fehlversuche, dann richtiges Passwort | kein Token, Fehler `too_many_attempts` (60 s Sperre) |
| API-AUTH-06 | Zwei-Faktor (TOTP) | TOTP starten, falschen Code, richtigen Code (RFC 6238 im Test berechnet) | `otpauth://`-URL; falscher Code abgelehnt; danach Login nur mit Code; derselbe Code ein zweites Mal abgelehnt |
| API-AUTH-07 | WebSocket-Tickets | Ticket ohne Anmeldung; WebSocket ohne Ticket; Ticket mit Anmeldung | 401; WebSocket abgewiesen; Ticket 64 Hex-Zeichen, 60 s gültig |
| API-AUTH-08 | Benutzer sperren | Benutzer anlegen und anmelden, dann sperren | neuer Login 401, laufende Sitzung sofort ungültig |
| API-AUTH-09 | Login-Bremse je IP-Adresse | eigene Instanz: 20 Fehlversuche mit wechselnden Namen, dann Admin-Login | Admin-Login gesperrt (`too_many_attempts`), bestehende Sitzungen gelten weiter |
| API-AUTH-10 | Sitzungen sicher speichern und beenden | Benutzer mit zwei Sitzungen, `auth.json` lesen, Passwort in einer Sitzung ändern | `auth.json` enthält nur `sha256:`-Schlüssel, kein Token; eigene Sitzung gilt weiter, die andere ist ungültig (401) |
| API-AUTH-11 | TOTP verrät das Passwort nicht | TOTP einrichten, Login mit richtigem Passwort + falschem Code und mit falschem Passwort | beide 401 mit derselben Fehlermeldung |
| API-AUTH-12 | WS-Ticket ist kein Anmelde-Code | WS-Ticket holen, an `/api/auth/oidc/exchange` senden | 401, kein Token |
| API-AUTH-13 | Ende der Sitzung im Anmeldestatus | `GET /api/auth/status` mit und ohne Anmeldung | angemeldet: `session_expires_at` als Zeitpunkt zwischen 1 Stunde und 8 Tagen in der Zukunft (Grundlage der Warnung vor dem Ablauf); ohne Anmeldung leer |

### 1.3 Benutzer und Rechte – [`03-users.test.mjs`](../../test/integration/03-users.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-USER-01 | Benutzer und Gruppen anlegen | Gruppe „Technik“, Benutzer mit dieser Gruppe | beide in den Listen; weder Klartext-Passwort noch Hash in der Antwort |
| API-USER-02 | Eindeutige Namen | gleichen Benutzernamen erneut anlegen | abgelehnt (4xx) |
| API-USER-03 | Admin-Endpunkte für Nicht-Admins | 12 Admin-Aufrufe (Benutzer, Gruppen, LDAP, Audit, Logs, Health, Discovery, Gerät anlegen, Alarme, SMTP, Archiv) | alle abgewiesen (401 `not_authorized` bzw. 403); eigene Sitzung bleibt gültig |
| API-USER-04 | Lesende Rechte für Nicht-Admins | Geräte, Traps, Alarme, Zusammenfassung, Zustand lesen | jeweils 200 |
| API-USER-05 | Schutz des letzten Admins | einzigen Admin löschen bzw. sperren | beides abgelehnt, Admin arbeitet weiter |
| API-USER-06 | Admin über Gruppe | Benutzer in Gruppe mit Admin-Flag | darf Admin-Endpunkte nutzen |
| API-USER-07 | Passwort zurücksetzen | Admin setzt neues Passwort | altes Passwort 401, neues 200 |
| API-USER-08 | Benutzer löschen | löschen, danach anmelden | Login 401, alte Sitzung 401 |
| API-USER-09 | Eigenes Passwort ändern | Benutzer ändert sein Passwort | Login mit neuem Passwort 200 |
| API-USER-10 | `/healthz` zeigt Details nur Admins | `/healthz` ohne Anmeldung, als Benutzer, als Admin | ohne Admin nur Zustand und Namen der Prüfungen; Admin sieht Version und Einzelheiten |
| API-USER-11 | Gelöschter Benutzer vererbt nichts | Benutzer legt Verbindung an, wird gelöscht, gleichnamiges Konto neu angelegt | Verbindung gehört dem löschenden Admin; neues Konto darf sie nicht ändern |
| API-USER-12 | Umbenennen nimmt Besitz mit | Benutzer mit Verbindung umbenennen, Konto mit altem Namen anlegen | Verbindung gehört dem neuen Namen und bleibt änderbar; Konto mit altem Namen darf sie nicht ändern |

### 1.4 Verbindungen, Tresor, Schlüssel, Archive – [`04-connections.test.mjs`](../../test/integration/04-connections.test.mjs)

Testbenutzer: Admin, `bob` (Gruppe „Team-Bob“), `carol` (ohne Gruppe).

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-CONN-01 | Ordner | anlegen und umbenennen | neuer Name in `/api/state` |
| API-CONN-02 | Verschlüsselte Zugangsdaten | SSH-Verbindung mit Passwort anlegen, Dateien prüfen | Passwort weder in `store.json` noch in `vaults/*` im Klartext |
| API-CONN-03 | Protokolle | Telnet-, RDP- und VNC-Verbindung anlegen | jeweils 200, Protokoll übernommen |
| API-CONN-04 | Eingabeprüfung | ohne Name, ohne Host, Port 0, ohne Benutzer, Schlüssel-Login ohne Schlüssel | alle abgelehnt (4xx) |
| API-CONN-05 | Bearbeiten nur durch Besitzer/Admin | Admin ändert; `bob` versucht Ändern und Löschen | Admin 200; `bob` 401/403/404, Name bleibt unverändert |
| API-CONN-06 | Fremde Zugangsdaten | `bob` legt Verbindung mit Passwort an; `carol` und Admin lesen Zustand und Export mit Zugangsdaten | Bobs Passwort taucht bei niemand anderem auf |
| API-CONN-07 | Sichtbarkeit über Benutzergruppen | Verbindung nur für „Team-Bob“ | `bob` sieht sie, `carol` nicht (auch direkt 404); Nicht-Admins können `allowed_groups` nicht setzen |
| API-CONN-08 | SSH-Schlüssel | ed25519 erzeugen, prüfen, löschen; Fremdzugriff | öffentlicher Schlüssel `ssh-ed25519 …`, kein privater Schlüssel in Antworten; `bob` sieht/löscht Admin-Schlüssel nicht |
| API-CONN-09 | Snippets | anlegen, ändern, löschen, ungültig anlegen | Änderungen sichtbar; leeres Snippet abgelehnt |
| API-CONN-10 | Export ohne Zugangsdaten | `GET /api/export` | enthält Verbindungen, aber keine Passwörter und keine privaten Schlüssel |
| API-CONN-11 | Verschlüsseltes Archiv | Archiv mit Passphrase anlegen, Verbindung löschen, mit falscher und richtiger Passphrase wiederherstellen | Archivdatei ohne Klartext; falsche Passphrase abgelehnt; Verbindung wieder da |
| API-CONN-12 | Archiv-Pfade | Wiederherstellen mit `../auth.json` u. Ä. | abgelehnt, `auth.json` unverändert |
| API-CONN-13 | Ordner löschen | anlegen und löschen | Ordner weg |
| API-CONN-14 | Ordner-Rechte | Admin-Ordner von Benutzer ändern/löschen; eigener Ordner mit Verbindung eines anderen Benutzers | fremder Ordner 403; eigener änderbar, mit fremder Verbindung nicht löschbar (403); Admin darf |
| API-CONN-15 | Archive nur verschlüsselt | Archiv ohne, mit leerer und mit zu kurzer Passphrase anlegen | jeweils 400, keine Archivdatei |
| API-CONN-16 | Schnittstelle einer Verbindung | Verbindung mit unbekannter Schnittstelle, mit ungültigem Namen, mit Schnittstelle aus `/api/netifs` | die ersten beiden 400; vorhandene Schnittstelle wird gespeichert |

### 1.5 Geräte, eigene Standards, Monitoring – [`05-devices.test.mjs`](../../test/integration/05-devices.test.mjs)

Ohne echte Geräte (Adressen aus 192.0.2.0/24, Dokumentationsnetz). Die Gegenstücke mit echten
SNMP-Agenten stehen in [2.3](#23-snmp-und-traps--12-snmp-trapstestmjs).

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-DEV-01 | Geheimnisse von Geräten | Gerät mit Community anlegen | Community nie in `/api/devices`, nur `has_community: true`; nicht im Klartext unter `devices/` |
| API-DEV-02 | Gerät ändern | Name und Gruppe ändern | Änderung sichtbar, Community bleibt erhalten |
| API-DEV-03 | Betrachter-Rechte | Nicht-Admin liest Geräte und versucht Änderungen | `read_only: true`, keine `has_*`-Flags; Ändern, Löschen, Abfragen, Einstellungen, Wartung abgewiesen |
| API-DEV-04 | Pflichtfeld Host | Gerät ohne Host | abgelehnt |
| API-DEV-05 | Sofort-Abfrage | Gerät auf geschlossenem Port 127.0.0.1:1 abfragen | Status `down`, Verlauf abrufbar |
| API-DEV-06 | Massenimport | 5 Geräte per `/api/devices/import` | alle 5 in der Liste |
| API-DEV-07 | Gerät löschen | anlegen und löschen | nicht mehr in der Liste |
| API-DEV-08 | Eigene AV-Standards | anlegen, Betrachter liest/legt an, ändern, ungültige Varianten, 200-Zeichen-Name, löschen | Betrachter darf lesen, nicht anlegen; abgelehnt: leerer Name, Name eines eingebauten Standards, doppelter Name, ohne Merkmal, > 8 Ports, > 16 Stichwörter, unbekannter Gerätetyp; langer Name auf 32 Zeichen gekürzt |
| API-DEV-09 | Alarm-Konfiguration | lesen und unverändert zurückschreiben, Alarme lesen | jeweils 200 |
| API-DEV-10 | Monitoring-Datenbank | Statistik, `maintain`, `integrity`, `vacuum` | jeweils 200 |
| API-DEV-11 | SMTP-Passwort | SMTP-Einstellungen mit Passwort speichern und lesen | Passwort wird nie zurückgegeben |
| API-DEV-12 | Trap-Einstellungen | speichern, Liste lesen, Liste leeren | jeweils 200 |
| API-DEV-13 | Benachrichtigungen | Einstellungen lesen/schreiben, Warteschlange lesen | jeweils 200 |
| API-DEV-14 | Netzwerkschnittstellen | `/api/netifs` | enthält die Loopback-Schnittstelle |
| API-DEV-15 | Discovery-Grenzen | `10.0.0.0/8`, Unsinn, unbekannte Schnittstelle | jeweils 400 |
| API-DEV-16 | Discovery auf 127.0.0.1 | Scan mit dem Web-Port der Test-Instanz | Port wird gefunden |
| API-DEV-17 | Geräteansicht: Einzelgerät + Verfügbarkeit | Gerät mit TCP-Port 1 abfragen, `/api/devices/{id}/availability`, `GET /api/devices/{id}` als Admin und Betrachter, unbekannte ID | Zustand down, Zeiträume 1/7/30/90 Tage, ein andauernder Ausfall mit Ursache; Betrachter ohne Geheimnis-Flags; 404 |

### 1.6 Logs und Datenschutz – [`06-logs-privacy.test.mjs`](../../test/integration/06-logs-privacy.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-LOG-01 | Audit-Log | Fehl-Login, Audit lesen | Login und Fehlversuch protokolliert, Passwort nicht |
| API-LOG-02 | App-Log (Logviewer) | Verbindung mit Passwort anlegen, Log lesen, nach Kategorie filtern | Einträge vorhanden; weder Verbindungs- noch Admin-Passwort im Log; Filter wirkt |
| API-LOG-03 | Log-Status und Export | `/api/logs/status`, `/api/logs/export` | jeweils 200, Export nicht leer |
| API-LOG-04 | Archivziele | Archiv ins erlaubte Ziel; `/tmp`, `/etc`, `…/../..`; Dateiname mit `../` | erlaubt 200; alles andere 400 |
| API-LOG-05 | Log-Grenzen | 14 Tage / 50 MB setzen; dann 365 Tage / 999 999 MB | Werte übernommen; Werte außerhalb 1–30 Tage bzw. 10–1024 MB werden nicht gespeichert |
| API-LOG-06 | Benutzer-Export (DSGVO Art. 15) | Benutzer legt Verbindung an und exportiert | Format `avpilot-user-export`, eigenes Konto und eigene Verbindung, keine fremden Passwörter, keine Hashes |
| API-LOG-07 | Pseudonymisierung (DSGVO Art. 17) | Benutzer anlegen, abmelden, löschen | keine Audit-Einträge mehr mit `user` = Name; stattdessen `anon-<16 hex>` ohne IP |
| API-LOG-08 | Selbstüberwachung für Admins | `/api/health` | mindestens 5 Prüfungen mit Details |

### 1.7 HTTPS und Zugriffsschutz – [`07-tls-access.test.mjs`](../../test/integration/07-tls-access.test.mjs)

Jeder Test startet eine eigene Instanz mit den genannten Umgebungsvariablen.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-NET-01 | HTTPS-Standardbetrieb | `TLS_MODE=https`; HTTPS und Klartext-HTTP auf demselben Port | HTTPS 200 mit HSTS, Zertifikat in `data/tls`; HTTP → 301 auf `https://` |
| API-NET-02 | Umleitung abschaltbar | zusätzlich `HTTPS_REDIRECT=off` | keine 301-Umleitung |
| API-NET-03 | Beide Protokolle | `TLS_MODE=both`, `TLS_PORT` | HTTP auf `PORT` und HTTPS auf `TLS_PORT` antworten |
| API-NET-04 | IP-Freigabeliste | `WEB_ALLOW=10.99.0.0/16`, Zugriff von 127.0.0.1 | Oberfläche und Login 403 `ip_not_allowed`; `/healthz` lokal weiter 200 (Docker-HEALTHCHECK) |
| API-NET-05 | Proxy-Header | wie 04, mit `X-Forwarded-For: 10.99.0.5`; dann mit `TRUSTED_PROXIES=127.0.0.1/32` | ohne vertrauenswürdigen Proxy weiter 403; mit ihm 200 |
| API-NET-06 | Eigenes Zertifikat | Zertifikat per `openssl` erzeugen, `TLS_CERT`/`TLS_KEY` | App liefert genau dieses Zertifikat (CN `avpilot-test.example`) |

### 1.8 Zertifizierungsstelle – [`08-ca.test.mjs`](../../test/integration/08-ca.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-CA-01 | CA anlegen | Betrachter und Admin legen eine CA an, kurze Passphrase, zweite CA; `/ca.crt` ohne Anmeldung | nur Admin mit Passphrase ≥ 12 Zeichen; `root.key.enc` ohne Klartextschlüssel; Root-Zertifikat öffentlich ladbar; Betrachter sieht keine Liste |
| API-CA-02 | Ausstellen | Formular (PEM, PKCS#12), Namen außerhalb der Beschränkung, Laufzeit > 825 Tage, Download/Entfernen; mit `openssl`: Kette prüfen, Geräte-CSR signieren, PKCS#12 lesen | Kette gültig (`openssl verify`), CSR ohne Schlüssel zurück, Fremdnamen und zu lange Laufzeit 400, Betrachter abgewiesen |
| API-CA-03 | Ablaufwarnung | Zertifikat mit 5 Tagen Laufzeit ausstellen, `/api/health` | Prüfung `certs` = warn mit dem Namen |
| API-CA-04 | Erneuern und Löschen | Zwischen-CA mit falscher/richtiger Passphrase erneuern, CA löschen | nur mit richtiger Passphrase; danach `/ca.crt` 404 |
| API-CA-05 | Weboberfläche mit CA-Zertifikat | `TLS_MODE=https`, CA mit `app_cert` anlegen, streng gegen die Root verbinden, wieder ausschalten | ohne Neustart gültiges Zertifikat der Zwischen-CA (SAN 127.0.0.1); nach dem Ausschalten wieder selbstsigniert |
| API-CA-06 | Sperren und Sperrliste | Zertifikat mit CRL-Adresse ausstellen, sperren (Grund), Sperrliste laden | CDP im Zertifikat, Seriennummer in `/ca.crl` (DER und PEM), `openssl verify -crl_check` lehnt das gesperrte ab, Entfernen gesperrter Zertifikate abgelehnt |
| API-CA-07 | CA-Sicherung | Sicherung mit Passphrase und Passwort, CA löschen, wiederherstellen; falsches Passwort | Sicherung ohne Klartext-Schlüssel; Root-Fingerabdruck, Liste und Sperrungen danach unverändert; falsche Passphrase, falsches Passwort und Wiederherstellen über eine bestehende CA ohne Ersetzen abgelehnt |
| API-CA-08 | Firmen-CA importieren | Zwischen-CA per CSR von einer openssl-Root (EC) signieren lassen und importieren; zweite Installation mit RSA-Root + Schlüssel | Import gelingt, ausgestellte Zertifikate verifizieren gegen die Firmen-Root, Kette ohne Root abgelehnt, ohne Root-Schlüssel kein Erneuern |
| API-CA-09 | Sperrliste per Klartext-HTTP | `TLS_MODE=https`, `http://` auf `/ca.crl` und `/ca.crt`, andere Pfade | CRL/Root-Zertifikat ohne TLS, andere Pfade 301 auf https:// |

### 1.9 Komplett-Sicherung und Update – [`09-backup.test.mjs`](../../test/integration/09-backup.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-BACKUP-01 | Komplett-Sicherung | Betrachter und Admin sichern, zu kurze Passphrase, Download, ungültiger Name, Kopie auf ein freigegebenes und ein fremdes Ziel, zweite Sicherung | nur Admin mit Passphrase ≥ 8; Datei beginnt mit `AVPILOT-BACKUP 1`, kein Klartext (Verbindungspasswort, Benutzer); Download nur Admin; Kopie nur nach `LOG_ARCHIVE_DIRS`; Archivziel im Datenverzeichnis nicht mitgesichert |
| API-BACKUP-02 | Hochladen und Passphrase | Müll hochladen, echte Sicherung hochladen, mit falscher/ohne Passphrase wiederherstellen | Müll 400 ohne Reste; Sicherung erscheint unter ihrem Namen; falsche Passphrase 400, nichts vorgemerkt, keine Sicherheitskopie |
| API-BACKUP-03 | Wiederherstellung | Verbindung nach der Sicherung anlegen, wiederherstellen | App startet per `exec` neu (gleiche PID), danach nur der gesicherte Stand; Sicherheitskopie „vor Wiederherstellung“; `last_restore` ok |
| API-BACKUP-04 | Versionswechsel | App stoppen, `app-version.json` auf 1.52.3 setzen, starten; noch einmal starten | genau eine automatische (unverschlüsselte, nicht herunterladbare) Sicherung mit Notiz „vor Update 1.52.3 → …“; Datenstand = laufende Version; zweiter Start ohne neue Sicherung; Log meldet den Wartebetrieb |
| API-BACKUP-05 | Sicherung vor dem Update scheitert | Versionswechsel wie API-BACKUP-04, Sicherungsordner durch eine Datei ersetzt; `/health`, `/healthz`, `/api/auth/status`, Login, `/`; danach Ordner zurück, neu starten | Wartebetrieb: `/health` 200 (`backup-failed`), `/healthz` 503 `preparing`, API und Login 503, Seite zeigt den Fehler; Prozess läuft weiter, Datenstand unverändert; nach Behebung normaler Start mit automatischer Sicherung |

### 1.10 Makro- und Skript-Bibliothek – [`10-macros.test.mjs`](../../test/integration/10-macros.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-MACRO-01 | Makro und Skript anlegen | Makro mit Ordner/Leerzeichen/Variablen, Skript mit Einrückung, ungültige Art/Variable/Ordner | Name/Ordner normalisiert, Makro ohne Leerzeilen, Skript behält Einrückung, Besitzer gesetzt, `editable`; Ungültiges 400; Eintrag in `store.json` (Komplett-Sicherung) |
| API-MACRO-02 | Freigabe | privat, für alle, für eine Benutzergruppe; fremd ändern/löschen; Nicht-Admin setzt Gruppen | nur Freigegebenes sichtbar, Gruppen-Freigabe nur für Mitglieder; fremde Einträge `editable: false`, Ändern/Löschen 404; Gruppen eines Nicht-Admins ignoriert |
| API-MACRO-03 | Import und Export | `.txt` mit CRLF, Skript ohne Endung, `.json`-Paket mit Unterordner und Variablen, gleicher Name, kaputtes JSON; Export txt/raw/Ordner | Einträge im Zielordner, `#!` → Skript, „(2)“ bei gleichem Namen, kaputtes JSON 400; txt mit Kopfzeilen und verlustfreier Rundreise, raw nur Inhalt ohne Endung, Ordner als Paket mit relativen Pfaden; nichts Fremdes im Export |
| API-MACRO-04 | Ordner umbenennen und löschen | Ordner mit eigenen und fremden Einträgen umbenennen, in sich selbst verschieben, löschen | eigene Einträge samt Unterordnern verschoben/gelöscht, fremde übersprungen (gezählt), Verschieben in sich selbst 400 |

### 1.11 Geräte-APIs in Multi-Exec – [`11-devapi.test.mjs`](../../test/integration/11-devapi.test.mjs)

Simulierte Geräte auf `127.0.0.1` (Node-Server im Test): Lightware LW3, SVSI, Crestron-REST mit Anmeldung, HTTP mit Basic-Auth.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-DEVAPI-01 | Geräte-API-Ziele | Gerät mit Lightware-Standard, ungültige Art, TCP ohne Port, Art „aus“, Zugriff als Nicht-Admin | LW3 auf 6107 automatisch erkannt; 400 bei ungültiger Art bzw. TCP ohne Port; „aus“ = keine API; Nicht-Admin abgewiesen |
| API-DEVAPI-02 | Senden und Empfangen LW3/SVSI | Simulierte LW3- und SVSI-Geräte, drei Nachrichten (eine fehlerhaft), Platzhalter `{port}`, belegter SVSI-Port, leere und zu viele Nachrichten | Antworten je Nachricht, pE-Zeile als Fehler; SVSI-Antwort mit Zeilenumbrüchen, `{port}` ersetzt; Code `busy` bei sofort geschlossener Verbindung; 400 bei leer bzw. > 50 Nachrichten |
| API-DEVAPI-03 | Crestron REST | Simulierte CresNext-Anmeldung: ohne Zugangsdaten, falsches Passwort, richtiges Passwort mit Sonderzeichen; GET und POST | Codes `no_credentials`/`auth_failed`; Anmeldung mit TRACKID, Origin/Referer, URL-kodiertem Passwort; GET/POST in einer Sitzung mit XSRF-Token, danach /logout; Passwort nicht im Inventar |
| API-DEVAPI-04 | Automatische Einrichtung | NMOS-Gerät mit Port-Vorgabe und Zugangsdaten, danach ohne Passwort; Gerät ohne bekannte API; geschlossener Port; Einrichtung am Gerät ohne Crestron | Port gefunden, gespeichert (Art bleibt automatisch), Prüfung mit Basic-Auth ok; `no_credentials` ohne Passwort; 400 ohne Art; `connect` bei geschlossenem Port; Einrichtung am Gerät 400; Audit `devapi.setup`/`devapi.exec` |
| API-DEVAPI-05 | HTTPS-Zertifikat merken | HTTPS-Simulator mit selbstsigniertem Zertifikat und Basic-Auth; prüfen (zweimal); Simulator mit anderem Zertifikat auf demselben Port; prüfen und Multi-Exec; Zertifikat verwerfen (Benutzer ohne Admin-Rechte, dann Admin); erneut prüfen | erster Kontakt ok, Fingerabdruck `SHA256:…` am Gerät sichtbar; anderes Zertifikat: `cert_changed`, der zweite Simulator erhält keine Anfrage und keine Zugangsdaten; Verwerfen nur für Admins (Audit-Eintrag); danach ok mit neuem Fingerabdruck |
| API-DEVAPI-06 | Kein stiller Rückfall auf HTTP | Gerät, an dem nur Port 8080 ohne TLS offen ist; automatische Einrichtung mit Zugangsdaten, dann mit Bestätigung (`allow_http`), dann ein Gerät ohne Zugangsdaten | ohne Bestätigung `insecure_http`, nichts gespeichert, nichts gesendet; mit Bestätigung eingerichtet (Port 8080, ohne TLS); ohne Zugangsdaten keine Rückfrage |
| API-DEVAPI-07 | Robustheit | Crestron: gültige und ungültige Nachricht in einem Auftrag; HTTP-Simulator mit 8 MB Antwort | Abbruch mit `bad_message`, letzte Anfrage am Gerät ist `/logout`; Antwort auf 64 KiB begrenzt, der Rest wird nicht abgeholt |
### 1.12 Handbücher & Datenblätter – [`12-manuals.test.mjs`](../../test/integration/12-manuals.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-MAN-01 | Einträge und Zuordnung | Betrachter liest/legt an, unzulässige Adressen (ftp, 127.0.0.1, localhost, Zugangsdaten, javascript:), ohne Hersteller, Link für alle Modelle + Eintrag für anderes Modell, Abfrage mit anderer Schreibweise, Hersteller Crestron | Betrachter liest ohne Speicher-/Download-Details und ohne „angelegt von“, legt nicht an; unzulässige Adressen 400; nur passende Einträge; Support-Seite für Crestron, Websuche-Adresse |
| API-MAN-02 | Hochladen, Öffnen, Löschen, Einstellungen | HTML hochladen, PDF hochladen, als Betrachter öffnen/herunterladen/ohne Anmeldung, gleiche Datei zweimal, löschen, Einstellungen außerhalb der Grenzen, Datei über der Grenze | HTML 400; PDF `application/pdf`, `nosniff`, inline bzw. attachment; ohne Anmeldung 401; Datei nur einmal gespeichert und erst mit dem letzten Eintrag gelöscht; Einstellungen nur Admins, begrenzt; zu große Datei 400 |
| API-MAN-03 | Komplett-Sicherung | Sicherung mit und ohne Handbücher, Dokument löschen, „ohne“ wiederherstellen, „mit“ wiederherstellen | `includes.manuals` richtig; nach „ohne“: Eintrag zurück, Status `missing`, Datei 404 (Verweis getrennt); nach „mit“: Status `ok`, Datei abrufbar |

### 1.13 Einstellungen (Admin-Menü) – [`13-appconfig.test.mjs`](../../test/integration/13-appconfig.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-ACFG-01 | Sichtbarkeit, Herkunft, Prüfung | Betrachter liest/schreibt/startet neu; Admin liest; `PEER_KEY` als Umgebungsvariable; ungültige Werte (Bereich, Auswahl, `WEB_ALLOW` ohne eigene Adresse, `DATA_DIR`, unbekannt, kurzer `PEER_KEY`, fehlende Zertifikatsdatei) | Betrachter 401/403; jede Umgebungsvariable aus `app.json` enthalten; `PORT` Herkunft `env`, `BACKUP_KEEP` `default`; Geheimnis nie in der Antwort; jeweils 400 mit passender Meldung, keine Datei angelegt |
| API-ACFG-02 | Vorrang und Neustart | `BACKUP_KEEP`, `PEER_KEY`, `LOG_LEVEL` speichern, Audit-Log lesen, Neustart über `/api/appconfig/restart`, danach zurücksetzen (null) | `pending` + `restart_needed`, wirkt erst nach Neustart; normalisiert (`info`); Audit `appconfig.change` ohne Geheimnis; nach Neustart Herkunft `ui` (auch vor der Umgebungsvariable `PEER_KEY`), Sicherungen nutzen `keep` 7; zurückgesetzt = `default` bzw. `env` |
| API-ACFG-03 | Port-Änderung mit Bestätigung | neuen Port speichern, vor dem Neustart bestätigen, neu starten, bestätigen; alten Port speichern, neu starten, zurücknehmen | Bestätigung vorgemerkt, vorher 400; App nur noch unter neuem Port, Frist ≈ 600 s aktiv; nach Bestätigung keine Frist; Rücknahme startet neu, wieder unter dem bestätigten Port; Audit `appconfig.confirm`/`appconfig.revert` |
| API-ACFG-04 | Automatische Rücknahme, Notbremse | Datei mit unbestätigter Port-Änderung nach 3 Starts; danach Start mit `SETTINGS_OVERRIDE=off` | Port zurückgesetzt, unkritische Werte bleiben, Meldung „zurückgesetzt“; mit Notbremse `disabled`, gespeicherte Werte wirkungslos |
| API-ACFG-05 | Nur Admin-Gruppen | Benutzer in Gruppe ohne Admin-Recht ruft alle `/api/appconfig*` auf; Gruppe erhält Admin-Recht; Recht wieder entzogen | Ohne Admin-Recht 401/403, mit Admin-Recht 200, nach Entzug sofort wieder abgelehnt |

### 1.14 Align AppHub und Reverse-Proxy – [`14-apphub.test.mjs`](../../test/integration/14-apphub.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-HUB-01 | Lebendprüfung `/health` | App mit `APP_ID`, `APP_NAME`, `WEB_ALLOW=10.99.0.0/16`; `/health` mit und ohne Präfix, `/api/auth/status` | `/health` 200 `{"status":"ok"}` ohne Anmeldung trotz `WEB_ALLOW`; übrige API 403 |
| API-HUB-02 | Basis-Pfad | `/apps/av-pilot?x=1`, API und `base.js` mit und ohne Präfix, HTML mit `X-Forwarded-Prefix` (gültig und ungültig), `/api/state` | 308 auf `/apps/av-pilot/?x=1`; alles 200; `<meta name="avp-base">` = `/apps/av-pilot` bzw. Proxy-Präfix, ungültiger ignoriert; `base_path` und `apphub` im Zustand |
| API-HUB-03 | `align-app.json` | `ALIGN_HOST_DIR` = Testordner, Datei nach dem Start lesen | `APP_NAME`, `APP_ID`, `CREATED_AT` (ms, Z), `WEB_PATH`, `NETWORK_MODE`, Version vorhanden |
| API-HUB-04 | Netzwerkmodus `bridge` | App mit `NETWORK_MODE=bridge`, `/api/state`, `/api/firmware/servers` | `network_mode` = `bridge`, kein Präfix ohne AppHub; Firmware-Dienste `bridge_suspected` |
| API-HUB-05 | `FIRST_LOGIN` in `align-app.json` | Neue Instanz mit `ALIGN_HOST_DIR`, Datei lesen, erzwungenen Passwortwechsel durchführen, Datei erneut lesen | Vorher `admin / password (Passwortwechsel wird erzwungen)`, danach kein Standardpasswort mehr, Hinweis auf eigenes Konto; übrige Angaben unverändert |

### 1.15 Persönliche Einstellungen – [`15-ui-prefs.test.mjs`](../../test/integration/15-ui-prefs.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-PREFS-01 | Sprache, Farbschema und Barrierefreiheit speichern | Benutzer setzt `fr`/`dark`, ändert nur das Farbschema, liest `/api/auth/status`, sendet ungültige Werte (`xx`, `time`, `<b>`), schaltet `a11y` an und aus (auch mit falschem Typ), setzt leer zurück | Status liefert `ui_lang`/`ui_theme`/`ui_a11y`; nur übergebene Felder ändern sich; ungültige Werte 400/422 ohne Änderung; leer = `null` (Browser-/OS-Vorgabe) |
| API-PREFS-02 | Pro Benutzer, über Sitzungen hinweg | Zwei Benutzer mit verschiedenen Werten; neue Anmeldung; ohne Anmeldung speichern; Benutzerliste der Admins | Werte je Konto getrennt und in neuer Sitzung gleich; ohne Anmeldung 401; Benutzerliste ohne Feld `ui` |
| API-I18N-01 | Wörterbücher vollständig | `static/i18n.js` wie im Browser laden, alle 11 Sprachen gegen Englisch | gleiche Schlüssel in allen Sprachen (außer den absichtlich leeren `acfg.ph.choice/secret`), Platzhalter `{…}` gleich |
| API-I18N-02 | Kennungen des Systemzustands übersetzt | alle Kennungen aus `health.rs`, `ca.rs`, `peer.rs` (Quelltext) | zu jeder Kennung `hc.<code>` in allen 11 Sprachen |
| API-I18N-03 | `/api/health` liefert Bausteine | Admin ruft `/api/health` ab, Oberflächen-Funktion `hcText()` setzt die Texte ein | jede Prüfung hat `parts` mit bekannter Kennung und weiterhin den deutschen `detail`; keine offenen Platzhalter |
| API-I18N-04 | Statische Seiten übersetzt | `solo.html`, `status.html`, `index.html` mit `data-i18n` | zugehöriges Skript ruft `applyI18n()` auf; Hilfebilder für 11 Sprachen |
| API-I18N-05 | Texte der Geräteerkennung übersetzt | Beispiel-Nachweise, -Varianten und Herstellerdaten (AES67-Modus, Milan, PTP-Profil, ONVIF-Profil, PJLink, LW3, SVSI-Eingang) durch `srvText()` aus `static/srvmsg.js` | in allen 10 Sprachen außer Deutsch übersetzt, keine offenen Platzhalter; Quelltexte noch vorhanden; `app.js` übersetzt Nachweise, Varianten und Herstellerdaten beim Anzeigen |

### 1.16 Statusanzeige und Anzeige-Links – [`16-statusboard.test.mjs`](../../test/integration/16-statusboard.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-STAT-01 | Anzeige-Links verwalten | Betrachter liest/legt an; Admin legt Link mit Adressliste an (leerer Name, `/33`, doppelter Name); Datei und Liste lesen; Übersicht mit Schlüssel; Adressliste ohne eigene Adresse; neuer Schlüssel; Widerruf; ohne/mit kaputtem Schlüssel | Betrachter 401/403; Fehler 400; Schlüssel 64 Hex-Zeichen, in Datei (0600) und Liste nur als Hash bzw. gar nicht; Übersicht `mode` `display`, Titel = Name, `can_ack` false, „zuletzt benutzt“ mit 127.0.0.1; fremde Adresse 401 `ip_not_allowed`; alter Schlüssel nach Erneuern/Widerruf 401 `invalid_key`; Audit `display.*` |
| API-STAT-02 | Übersicht je Schnittstelle | Demo „Leitstelle“ geladen; Übersicht als Betrachter und als Quittierer; Link nur für `eth1`; Link mit ungültigem Schnittstellennamen; `/status` ohne Anmeldung | Kacheln `eth1`…`eth5`, Summe der Geräte je Schnittstelle = Gesamtzahl, `eth1` 13 Geräte; gefilterter Link zeigt nur `eth1`, seine Geräte und Alarme; ungültiger Name 400; Seite 200 |
| API-STAT-03 | Recht „Alarme quittieren“ | Gruppe mit `ack_alerts`; Anmeldestatus von Betrachter/Quittierer/Admin; offener Demo-Alarm; Quittieren als Betrachter, mit Anzeige-Schlüssel, als Quittierer; Recht entziehen | `can_ack` nur Quittierer/Admin, `read_only` passend; Betrachter 401/403, Anzeige-Schlüssel 401; Quittierer 200, `acked_by` = `operator`; nach Entzug `can_ack` sofort false |
| API-STAT-04 | LAN-Namen und VLAN-IDs | Betrachter benennt `eth1`; Admin mit VLAN `4095`, `30-20`, Schnittstelle mit `/`; Admin setzt „  Video-Wand  “ mit `20, 10 11-12`; Admin-Liste und Übersicht lesen; beides leer speichern | Betrachter 401/403; ungültige Werte 400; Name getrimmt, VLANs `[10,11,12,20]`; Demo-Schnittstelle `eth1` in der Admin-Liste mit Name; Übersicht `label`/`vlans` (`eth2` mit dem LAN-Namen der Demo); leer = Eintrag entfernt |
| API-STAT-05 | Widgets im Nutzerprofil | Betrachter ohne Auswahl; ungültiges Widget/ungültige Größe speichern; eigene Auswahl mit doppeltem Eintrag; Übersicht mit `?w=avail,temp,health,quatsch`; Admin fragt Betriebs-Widgets an; leere Liste speichern | ohne Auswahl `layout` null; ungültig 400; gespeichert ohne Doppel, Größe/„hoch“ erhalten, anderes Profil unberührt; Übersicht liefert Layout des Nutzers, `avail` (1/7/30 Tage) und `temp`, kein `health` für Betrachter, Admin bekommt `health`/`outbox`/`firmware`; leere Liste = wieder Standard |
| API-STAT-06 | Widgets je Anzeige-Link | Admin legt Link mit `totals`, `traps`, `health` an; ungültiges Widget; Übersicht mit Schlüssel und `?w=traps,health,avail`; Layout zurücksetzen; Betrachter ändert Link | Betriebs-Widget `health` fällt am Link weg; ungültig 400; Link liefert nur sein Layout und `traps`, weder `avail` noch `health`; nach Zurücksetzen Standard ohne `traps`; Betrachter 401/403 |
| API-STAT-07 | Quittieren prüft erneut, Alarmstufe je Gerät | Demo „Leitstelle“: Gerät mit offenem Alarm in `GET /api/devices` (Admin und Betrachter); alle seine Alarme quittieren; danach Geräteliste, `GET /api/devices/{id}` und Übersicht | Vorher `alarm.level` crit/warn; jede Quittierung antwortet `rechecked: true`, `status.checked_at` liegt danach; ist der Alarm noch offen, ist die Stufe `ack` (Liste und Übersicht), sonst leer; `state` in der Übersicht = aktueller Zustand |
| API-STAT-08 | Quittieren mit Vermerk | Demo „Leitstelle“: offenen Alarm mit Vermerk aus 300+ Zeichen quittieren, einen zweiten mit leerem Vermerk | Vermerk gespeichert, an den Rändern bereinigt und auf 200 Zeichen gekürzt; in Alarmliste (auch für Betrachter) und Übersicht der Statusanzeige enthalten; leerer Vermerk wird nicht gespeichert |

### 1.17 Demo-Szenarien – [`17-demo.test.mjs`](../../test/integration/17-demo.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-DEMO-01 | Demo füllt neuere Funktionen | Eigener LAN-Name für `eth1`; Demo „Leitstelle“ laden; Statusanzeige, Admin-Liste, Anzeige-Link, Benutzergruppen, Makros (als Betrachter), Firmware-Ablage, Installationsprotokoll, sofortige Installation an Demo-Encoder, Handbücher | Zusammenfassung mit 5 LAN-Namen, Gruppe, ≥ 4 Makros, 3 Firmware-Dateien, ≥ 20 Installationen, 3 Handbüchern und Anzeige-Schlüssel; `eth0` „Netz & Zeit“ VLAN 10/99, `eth1` behält den eigenen Namen, `demo`-Kennzeichen nur an Demo-Einträgen; Link zeigt nur `eth1`–`eth3`; Gruppe mit `ack_alerts`; Skript und Variablen vorhanden; Dateien unter `firmware/`; Aufträge `ok`, `failed`, `scheduled` mit Fehlerprotokoll; neue Installation wird simuliert und endet `ok`; Handbuch als PDF abrufbar |
| API-DEMO-02 | Demo entfernen | Szenario entfernen | Anzeige-Link, Demo-LAN-Namen, Gruppe, Makros, Firmware (samt Ordner), Aufträge, Vorlagen und Handbücher weg; eigener LAN-Name bleibt |
| API-DEMO-03 | Alle Szenarien zusammen | Alle 9 Szenarien laden, Übersicht, Gruppen, „Alle entfernen“ | Jedes Laden 200 mit Anzeige-Link, Gruppe, Firmware und Installationen; kein Demo-Gerät ohne Netz; `wlan0` mit LAN-Namen; 9 Demo-Gruppen; danach keine Demo-Gruppen, -Firmware, -Anzeige-Links |

### 1.18 Terminal und Remote-Desktop gegen Simulatoren – [`18-terminal-protocols.test.mjs`](../../test/integration/18-terminal-protocols.test.mjs)

Gegenstellen sind kleine Simulatoren im Test selbst (kein Docker nötig): ein Telnet-Gerät, das wie echte
Geräte Optionen aushandelt, und VNC-Server ohne Passwort in den Protokollversionen 3.8 und 3.3. Dazu Gegenstellen,
die schweigen (SSH, RDP), und ein Browser, der nicht liest.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-TERM-01 | Telnet mit Options-Aushandlung | Simulator sendet `IAC DO/WILL …` (über zwei Pakete geteilt), ein Banner mit mehr als 64 Zeichen, dann `login:`/`Password:`; danach ein Befehl nach der Anmeldung | Antworten auf die Aushandlung kommen beim Gerät an (nicht im Browser), keine Steuerbytes im Terminal; automatische Anmeldung trotz langem Banner; Befehl nach der Anmeldung wird gesendet |
| API-TERM-02 | VNC ohne Passwort, RFB 3.8 | Simulator bietet nur „None“ an und sendet danach das SecurityResult | Verbindung steht, Bildschirmgröße und erstes Bild kommen an |
| API-TERM-03 | VNC ohne Passwort, RFB 3.3 | Simulator meldet `RFB 003.003` und gibt den Sicherheitstyp selbst vor | Verbindung steht, Bildschirmgröße kommt an |
| API-TERM-04 | SSH-Gegenstelle schweigt | Simulator nimmt die TCP-Verbindung an und sendet nichts; Verbindungstest | Fehler „SSH-Handshake fehlgeschlagen“ nach etwa 15 s statt eines hängenden Aufrufs |
| API-TERM-05 | VNC: Auflösungswechsel, langer Name, große Zwischenablage | Simulator mit 5000 Byte langem Namen verkleinert das Bild von 320×200 auf 160×100 im selben Update wie eine Änderung im alten Bild; zweiter Simulator sendet 70 MB Zwischenablage und danach ein Update | zwei `resize` (320×200, 160×100), Kachel im neuen Bild, keine Fehlermeldung, Sitzung bleibt offen; nach der Zwischenablage kommt das Update an, nichts davon geht an den Browser |
| API-TERM-06 | Sitzungen enden mit der Anmeldung | Zweite Anmeldung öffnet eine Telnet- und eine VNC-Sitzung, 6 s warten, abmelden; Telnet-Sitzung einer anderen Anmeldung zum Vergleich | beide Sitzungen bleiben bis zum Abmelden offen und schließen danach innerhalb von 15 s mit dem Hinweis „Anmeldung ist nicht mehr gültig“; die andere Sitzung bleibt offen |
| API-TERM-07 | Langsamer Browser bremst das Gerät | Telnet-Simulator liefert bis zu 300 MB; WebSocket wird geöffnet und nicht gelesen | Datenstrom vom Gerät kommt zum Stillstand, die App hat weniger als 64 MB abgenommen und bleibt bedienbar |
| API-TERM-08 | RDP-Gegenstelle schweigt | Simulator nimmt die TCP-Verbindung an und antwortet nie; RDP-Sitzung öffnen | Fehlermeldung mit „Zeitlimit“ in unter 30 s |

### 1.19 Feste Geräte-Obergrenze – [`19-device-limit.test.mjs`](../../test/integration/19-device-limit.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-LIMIT-01 | Grenze in der Geräteliste | `GET /api/devices` als Admin und Betrachter | `device_limit: 500` |
| API-LIMIT-02 | Import bis zur Grenze | 520 neue Geräte per `/api/devices/import` | `created` 500, `skipped` 20, `device_count` 500, Liste hat 500 Geräte |
| API-LIMIT-03 | Volle Grenze | Gerät von Hand anlegen; Import mit einem bekannten und einem neuen Gerät | 400 `device_limit`; Import: 0 neu, 1 aktualisiert (Hersteller geändert), 1 übersprungen |
| API-LIMIT-04 | Demo bei voller Grenze | Demo „Leitstelle“ laden, danach entfernen | Zusammenfassung `devices` 0, `devices_skipped` > 0, weiterhin 500 Geräte |
| API-LIMIT-05 | Platz nach dem Löschen | ein Gerät löschen, zwei anlegen | erstes Anlegen 200, zweites 400; wieder 500 Geräte |

### 1.20 SSH-Zertifizierungsstelle – [`20-sshca.test.mjs`](../../test/integration/20-sshca.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-SSHCA-01 | SSH-CA anlegen | ohne CA öffentliche Datei abrufen; Betrachter und Admin legen an, zweites Anlegen; öffentliche Dateien ohne Anmeldung, Pfad mit `..` | ohne CA 404; Betrachter abgewiesen, sieht keine Einstellungen/Liste; Admin ok, zweite CA 400, `user_ca`/`host_ca` mit Rechten 0600; `/ssh-ca/user_ca.pub` = API-Wert, `known_hosts` beginnt mit `@cert-authority * ssh-ed25519`, `..` 404; Benutzername als Principal |
| API-SSHCA-02 | Rollen | Betrachter ändert; ungültiger Principal, unbekannte Gruppe, falsches Netz, Gültigkeit außerhalb der Grenzen; gültige Rolle mit doppelten/umrandeten Principals und zwei Adressen | Betrachter abgewiesen, ungültige Eingaben 400; Principals bereinigt (`admin`, `av-ops`), Adressen normalisiert, `me` zeigt Principals und `source_address` |
| API-SSHCA-03 | Eigenes Zertifikat | privater Schlüssel, kaputter Schlüssel, dann öffentlicher Schlüssel mit 99 h Wunschdauer | 400 für private/kaputte Schlüssel; Zertifikat mit Principals der Rolle, auf 4 h gekappt; `ssh-keygen -L`: Benutzerzertifikat, Key-ID `avpilot:anna:user:<nr>`, `source-address`, von der Benutzer-CA signiert; steht in `mine` |
| API-SSHCA-04 | Sperren | Betrachter und Admin sperren, doppelt sperren, Sperrliste abrufen, Audit lesen | Betrachter abgewiesen, Admin 200, doppelt 400; Schlüssel ohne Kommentar in `/ssh-ca/revoked_keys`; Audit `sshca.create/settings/user_cert/revoke` |
| API-SSHCA-05 | Zweiter Faktor, Löschen | `require_mfa` an, Benutzer ohne TOTP holt Zertifikat; Betrachter und Admin löschen | 403 `mfa_required`, `me.mfa_ok` false; Löschen nur Admin, danach `exists: false`, Einstellung bleibt, Schlüsseldatei und `/ssh-ca/user_ca.pub` weg |

### 1.21 Anmeldung über LDAP – [`21-ldap.test.mjs`](../../test/integration/21-ldap.test.mjs)

Gegenstelle ist ein kleiner LDAP-Server im Test ([`test/lib/ldap-sim.mjs`](../../test/lib/ldap-sim.mjs), kein Docker
nötig): Simple Bind, Suche nach `memberOf`, Unbind. Er merkt sich jede Anfrage, damit die Tests prüfen können, was
die App an welchen Server sendet. TLS kann er nicht; StartTLS lehnt er ab.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-LDAP-01 | Gruppenzuordnung genau | Regeln `av-admins` (Gruppenname) und `CN=Licht,OU=Gruppen,DC=test` (DN, andere Schreibweise), dazu eine leere; `anna` (Mitglied beider Gruppen) und `bert` (Gruppe `keine-av-admins`) melden sich an | leere Regel wird nicht gespeichert; `anna` ist Admin und in beiden Gruppen; `bert` ist kein Admin |
| API-LDAP-02 | Keine neuen Teilstring-Regeln | Regel `admins` in der alten Teilstring-Liste speichern | Regel steht in der Liste mit genauem Vergleich; `bert` ist kein Admin |
| API-LDAP-03 | Unterscheidbare Fehler | falsches Passwort; leeres Passwort; Dienstkonto mit falschem Passwort; Server auf geschlossenem Port | `invalid_credentials`; leeres Passwort erreicht den Server nicht; `ldap_config`; `ldap_unavailable`; lokale Admin-Sitzung bleibt gültig |
| API-LDAP-04 | StartTLS vor dem Passwort | StartTLS einschalten (der Simulator lehnt es ab), anmelden; Testfunktion mit ungültiger Zertifizierungsstelle | Anmeldung scheitert, erste Anfrage ist StartTLS, kein Bind (kein Passwort im Klartext); Testfunktion meldet `ldap_config` |
| API-LDAP-05 | Testfunktion gibt das Dienstpasswort nicht heraus | Dienstkonto speichern; Test mit leerem Passwortfeld gegen denselben Server, gegen einen fremden Server, mit anderem Dienstkonto; fremder Server mit eingegebenem Passwort | gleicher Server ok; fremder Server und anderes Konto `ldap_password_required`, der fremde Server erhält keine Anfrage; mit eingegebenem Passwort ok; die Konfiguration liefert das Passwort nie aus |
| API-LDAP-06 | Alte Regeln nach dem Update | `auth.json` wie vor dem Update (Teilstring-Regel `av-admins`), App neu starten, `bert` anmelden; unverändert speichern; auf genauen Vergleich umstellen | Regel steht weiter in der alten Liste und wirkt wie bisher (`bert` ist Admin); bleibt beim Speichern erhalten; nach dem Umstellen ist `bert` kein Admin, `anna` schon |
| API-LDAP-07 | LDAPS mit eigener CA | Eigene CA + Serverzertifikat für 127.0.0.1 (openssl-CLI), TLS-Endpunkt vor dem LDAP-Simulator; LDAPS mit dieser CA anmelden und testen; dann CA einer fremden Zertifizierungsstelle eintragen und erneut anmelden | Anmeldung und Testfunktion klappen; mit fremder CA scheitert die Anmeldung (nicht „Passwort falsch“) und der Server erhält keine Anfrage, also kein Passwort |

### 1.22 Einrichtungsassistent – [`22-setup.test.mjs`](../../test/integration/22-setup.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-SETUP-01 | Rahmenbedingungen und Schritte | Admin ruft `GET /api/setup` auf frischer Instanz ab | zehn Schritte in fester Reihenfolge; Obergrenze 500, 0 Geräte, Version; zweiter Admin, Sicherung, E-Mail, Geräte, Überwachung offen |
| API-SETUP-02 | Nur Admins | Betrachter liest und ändert | beides abgewiesen (401/403) |
| API-SETUP-03 | Von Hand abhaken | Schritt `network` abhaken und wieder ab; Schritt `mail` abhaken | `network` erledigt bzw. wieder offen; `mail` 400 (wird erkannt, nicht abgehakt) |
| API-SETUP-04 | Erkannte Schritte | zweiten Admin (Admin-Gruppe) und ein Gerät anlegen | 2 Admins, Schritt Admins „teilweise“ (ohne 2FA), Geräte erledigt, Überwachung teilweise |
| API-SETUP-05 | Externe Sicherung | Sicherung erstellen, dann herunterladen | erst „teilweise“, nach dem Download erledigt mit `backup_exported_at` |
| API-SETUP-06 | Ausblenden, Abschließen, Zurücksetzen | `dismissed`, `finished`, `reset` nacheinander | Flags gesetzt, `finished_by` = admin; Zurücksetzen hebt alles auf außer dem Export-Zeitpunkt |
| API-SETUP-07 | Ausweichen bei belegten Ports | SFTP- und TFTP-Port vorab durch ein anderes Programm belegen, App starten | beide Dienste nutzen einen anderen freien Port (Grund `in_use`), Firmware-Server melden ihn; Schritt „Ports“ offen, nach Bestätigung erledigt |
| API-SETUP-08 | Automatische Portwahl aus | wie 07 mit `PORT_AUTO=off` | eingestellter Port bleibt, Konflikt als `unresolved` gemeldet, Schritt „Ports“ offen; freie Ports unverändert |

### 1.23 Last beim Demo-Laden – [`23-demo-load-stress.test.mjs`](../../test/integration/23-demo-load-stress.test.mjs)

Regression zum Hänger auf dem Align Controller (v1.70.0): Die Geräteliste hielt eine Lesesperre und sperrte im selben Thread erneut, während das Demo-Laden schreiben wollte – die App stand dauerhaft. Die App läuft hier mit nur einem Tokio-Worker (`TOKIO_WORKER_THREADS=1`).

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-DEMO-04 | App bleibt beim Laden aller Szenarien erreichbar | Alle Szenarien mit 2 Tagen Verlauf nacheinander laden; parallel alle 200 ms `/health`, `/api/devices`, `/api/alerts/summary`, `/api/monitoring` | Jedes Laden 200; keine Anfrage hängt (`/health` < 3 s, Rest < 15 s); danach ≥ 300 Geräte und `/health` in < 2 s; längste Antwortzeiten werden ausgegeben |

### 1.24 Streams ansehen (VLC) – [`24-streams.test.mjs`](../../test/integration/24-streams.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| API-STREAM-01 | Eintragen, Prüfen, Datei, Rechte | Betrachter liest/legt an; unzulässige Adressen; Text ohne `v=0`; Adresse und SDP zugleich; RTSP-Adresse, SDP mit L24 und SDP mit ST 2110-20 anlegen; `.m3u`/`.sdp` abrufen, auch ohne Anmeldung; löschen | Betrachter liest, legt/löscht nicht; unzulässige Eingaben 400; Liste mit `playable` (L24/RTSP ja, ST 2110-20 nein, Grund `uncompressed`) und `avpilot-play`-Link nur für Abspielbare; Geräteliste mit `stream_count` statt Streams; `.m3u`/`.sdp` mit CRLF und richtigem Typ, ohne Anmeldung 401; unbekannte IDs 404 |
| API-STREAM-02 | SAP aus der Discovery | Gerät mit `sap_sdp` anlegen, danach mit geänderter SDP erneut übernehmen | Stream mit Quelle `sap` und Format `SDP · L24`; erneute Übernahme aktualisiert statt zu verdoppeln |
| API-STREAM-03 | Am Gerät suchen (NMOS, ONVIF) | lokaler Simulator mit IS-04-Sendern + SDP und ONVIF (GetCapabilities, GetProfiles, GetStreamUri); Zugang mit Benutzer/Passwort; Betrachter sucht; Suche zweimal | Betrachter abgelehnt; 2 NMOS-Sender, 2 ONVIF-Profile; RTSP-Adressen ohne Benutzername/Passwort, Passwort nirgends in der Antwort; zweite Suche behält die IDs |
| API-STREAM-04 | Player-Helfer als ZIP | ohne Anmeldung, unbekanntes System; `/api/player-helper/windows|macos|linux` herunterladen und entpacken | 401 bzw. 404; ZIP mit Ordner `AV-Pilot-Player-<os>/`, Installer vorhanden, nur `.sh`/`.command` ausführbar, `.cmd` mit CRLF, `.ps1` mit UTF-8-BOM |
| API-STREAM-05 | Linux-Helfer installieren und abspielen | ZIP entpacken, `install.sh` mit Ersatz-VLC und Ersatz-`xdg-mime`; `avpilot-play`-Links mit Adresse und SDP; ungültige Links; Deinstallation | Handler und `.desktop` mit `x-scheme-handler/avpilot-play` angemeldet; VLC mit festen Optionen und Adresse bzw. SDP-Datei gestartet; ungültige Links Rückgabe 2; Deinstallation entfernt Handler und `.desktop` |

---

## 2. Protokolle (Stufe `proto`)

Ausführen: `test/run.sh proto` (startet die Container-Ziele selbst) · einzelne Datei:
`node --test test/protocols/<datei>` (Ziele vorher mit
`docker compose -f test/targets/docker-compose.yml up -d --build` starten).

Testziele (alle im Docker-Netz `172.31.250.0/24`, siehe [README](README.md#protokoll-ziele)):
SSH `.10`, Telnet `.11`, VNC `.12`, RDP `.13`, Web `.14`, SSH mit sudo für die SSH-CA `.15`, SNMP-Agenten `.20` (Dante-Stagebox),
`.21` (Q-SYS Core), `.22` (NETGEAR-Switch, v3), `.23` (Interop-Agent für die Rust-Tests).
Dateien 13–15 brauchen keine Container. Laufen die Ziele nicht, werden die betroffenen Tests als
übersprungen gemeldet; mit `test/run.sh all` bzw. `AVTEST_REQUIRE_TARGETS=1` gelten sie als Fehler.

Zusätzlich laufen in dieser Stufe die beiden Rust-Interop-Tests
`snmp::tests::interop_net_snmp` und `metrics::tests::interop_collect` gegen den Agenten `.23`
(SNMP v1, v2c, v3 mit MD5/SHA/SHA-256/SHA-512 und DES/AES), siehe [unit-tests.md](unit-tests.md).

### 2.1 SSH, SFTP, Weiterleitungen – [`10-ssh.test.mjs`](../../test/protocols/10-ssh.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| PROTO-SSH-01 | Verbindungstest | Verbindung `pilot`/`secret123` testen | `ok: true` |
| PROTO-SSH-02 | Host-Key (TOFU) | Host-Key nach dem ersten Kontakt abrufen | Fingerabdruck gespeichert |
| PROTO-SSH-03 | Falsches Passwort | Verbindung mit falschem Passwort testen | `ok: false` mit Meldung |
| PROTO-SSH-04 | Web-Terminal | WebSocket `/ws/terminal` mit Einmal-Ticket, `echo MARKER-$(whoami)-$((6*7))` tippen | Prompt `pilot@…$`, Ausgabe `MARKER-pilot-42` |
| PROTO-SSH-05 | Terminalgröße | Resize auf 132×40, `stty size` | Ausgabe `40 132` |
| PROTO-SSH-06 | Post-Login-Befehle | Verbindung mit Post-Login `echo POSTLOGIN-OK` öffnen | Ausgabe `POSTLOGIN-OK` ohne Eingabe |
| PROTO-SSH-07 | Schlüssel-Login | ed25519 erzeugen, „Auf Server kopieren“, Verbindung mit Schlüssel testen | `ok: true` |
| PROTO-SSH-08 | Beschädigte `known_hosts` | Datei durch eine unlesbare Zeile ersetzen, Verbindungstest; Datei zurücksetzen, erneut testen | Verbindung abgelehnt mit Hinweis auf `known_hosts`, Datei unverändert (keine Host-Keys neu gelernt); danach wieder `ok: true` |
| PROTO-SSH-09 | Bastion unter Last | Verbindung über Jump-Host; 12 MB per SFTP hoch- und wieder herunterladen | Prüfsumme am Ziel und nach dem Download gleich, kein Abbruch |
| PROTO-SFTP-01 | SFTP-Dateiverwaltung | Ordner anlegen, 100-KB-Datei mit Umlauten hochladen, auflisten, herunterladen, umbenennen, löschen | Download byte-gleich; alle Schritte 200 |
| PROTO-SFTP-02 | SFTP-Download als Datenstrom | 20-MB-Datei am Ziel erzeugen, herunterladen; fehlende Datei abrufen | `Content-Length` 20971520, SHA-256 stimmt; fehlende Datei liefert Fehlerstatus |
| PROTO-SFTP-03 | SFTP-Sitzung wird wiederverwendet | Ordner anlegen, 6× auflisten, Unterordner anlegen und umbenennen; nicht leeren Ordner löschen, fehlenden Ordner auflisten | höchstens eine zusätzliche SSH-Sitzung am Server für 8 Aktionen; Ablehnungen des Servers als Fehler, danach normale Weiterarbeit |
| PROTO-FWD-01 | Lokale Weiterleitung (-L) | 127.0.0.1:freier Port → Web-Ziel :80, starten, abrufen, stoppen | Antwort `AVTEST-WEB-OK`; nach Stopp Port geschlossen |
| PROTO-FWD-02 | Dynamische Weiterleitung (-D) | SOCKS5 auf 127.0.0.1, HTTP-Abruf über eigenen SOCKS5-Client | Antwort `AVTEST-WEB-OK` |
| PROTO-FWD-03 | Offener SOCKS-Proxy | dynamische Weiterleitung auf 0.0.0.0 ohne Anmeldung | abgelehnt |
| PROTO-FWD-04 | Stoppen beendet Tunnel-Verbindungen | -L starten, offene TCP-Verbindung durch den Tunnel halten, Weiterleitung stoppen | Verbindung bleibt bis zum Stoppen offen und endet danach innerhalb von 5 s |
| PROTO-FWD-05 | Viele Verbindungen gleichzeitig | SOCKS5 starten, 24 Abrufe auf einmal | alle 24 Antworten kommen an (Anmeldungen am Ziel gestaffelt) |
| PROTO-FWD-06 | Remote-Weiterleitung (-R) | Remote-Port am SSH-Server → Web-Ziel; vom Server sechs Abrufe gleichzeitig | sechs Antworten mit Marker |
| PROTO-MULTI-01 | Mehrfachausführung | Befehl auf zwei Verbindungen gleichzeitig | zwei Ergebnisse mit `MULTI-` |
| PROTO-MULTI-02 | Skript und Platzhalter | Skript mit `#!/bin/sh`, Schleife, Leerzeile, Here-Document und `{username}`/`{port}`; Makro mit `{port}` | Skript läuft als Ganzes über `/bin/sh`, Platzhalter je Verbindung ersetzt |
| PROTO-MULTI-03 | Exit-Status und Fehlerausgabe | `echo AUSGABE; echo FEHLERTEXT >&2; exit 3`, danach `true` | `ok: false`, `exit_status: 3`, Ausgabe und Fehlerausgabe getrennt; `true` ergibt `ok: true`, Status 0 |
| PROTO-MULTI-04 | Zeitlimit | `sleep 17; echo FERTIG` mit Standardlimit; eigene Instanz mit `MULTIEXEC_TIMEOUT=5` und `sleep 60` | 17 s ohne Ausgabe laufen durch; mit Limit 5 s kommt das Ergebnis in unter 20 s als `timed_out` mit der bisherigen Ausgabe |

### 2.2 Telnet und Remote-Desktop – [`11-telnet-desktop.test.mjs`](../../test/protocols/11-telnet-desktop.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| PROTO-TEL-01 | Telnet mit Auto-Login | WebSocket `/ws/telnet`, `hostname` | Prompt `pilot@cli:~$`, Ausgabe `av-embedded-01` |
| PROTO-TEL-02 | Telnet falsches Passwort | Verbindung mit falschem Passwort | `Login incorrect` |
| PROTO-VNC-01 | VNC-Bild | WebSocket `/ws/desktop` zu TigerVNC (1024×768), Maus und Text senden | `resize` 1024×768, Kacheln mit gültigem Kopf und JPEG-Daten; Sitzung bleibt nach Eingaben offen |
| PROTO-VNC-02 | VNC falsches Passwort | wie 01 mit falschem Passwort | Fehlerstatus bzw. Abbruch, kein Bild |
| PROTO-RDP-01 | RDP-Bild | WebSocket `/ws/desktop` zu xrdp (TLS, 1024×768) | Kacheln mit gültigem Kopf und JPEG-Daten (xrdp-Anmeldemaske) |

### 2.3 SNMP und Traps – [`12-snmp-traps.test.mjs`](../../test/protocols/12-snmp-traps.test.mjs)

Diese Instanz hat den Trap-Empfänger an (freier UDP-Port). Traps werden mit `snmptrap` **aus dem
Container des Agenten** gesendet, damit die Absenderadresse die Geräteadresse ist. Braucht `docker` auf
dem Testrechner.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| PROTO-SNMP-01 | SNMP v2c und AV-Erkennung | Gerät `.20` mit Community `public` anlegen, sofort abfragen | `up`, `snmp_ok`, sysDescr/sysName übernommen, Standards `dante` + `aes67`, Typ `audio` |
| PROTO-SNMP-02 | SNMP v3 authPriv | Gerät `.22`, Benutzer `avtest`, SHA/AES | `snmp_ok`, sysObjectID `1.3.6.1.4.1.4526.100.11.1`; v3-Passwörter nicht in `/api/devices` |
| PROTO-SNMP-03 | SNMP v3 falsches Passwort | wie 02 mit falschem Auth-Passwort | `snmp_ok` nicht true |
| PROTO-SNMP-04 | Falsche Community | Gerät `.21` mit Community `falsch` | `snmp_ok` nicht true, Status `down` |
| PROTO-SNMP-05 | Messwerte | `/api/devices/{id}/metrics` nach der Abfrage | MIB-Gruppe `IF-MIB` unterstützt, Standard-Regel `down` vorhanden |
| PROTO-SNMP-06 | Discovery mit SNMP | Scan `.20–.22` mit Communities `falsch`, `public` | Dante/AES67 und Q-SYS erkannt, vorhandenes Gerät verknüpft, sysObjectID des Switches, zweite Community benutzt, Community nicht im Ergebnis |
| PROTO-TRAP-01 | Verifizierter Trap | Trap-Community `avtraps`, linkDown aus `.20` | Trap verifiziert, Gerät zugeordnet, OID und Name `linkDown` |
| PROTO-TRAP-02 | Falsche Community | Trap mit `falsch` aus `.20`, Kontroll-Trap aus `.21` | falscher Trap verworfen, Kontroll-Trap verifiziert |
| PROTO-TRAP-03 | Trap-Mail | SMTP auf lokalen Testempfänger, Trap-Mail an, Trap senden | Mail an `technik@example.org` mit Gerät und Trap-Name |
| PROTO-TRAP-04 | Rechte an der Trap-Liste | Betrachter liest und löscht | Lesen 200, Löschen abgewiesen |

### 2.4 Mail, Webhook, Syslog, SIEM – [`13-notify.test.mjs`](../../test/protocols/13-notify.test.mjs)

Ohne Container: SMTP-, HTTP- und UDP-Empfänger laufen im Testprozess ([`test/lib/sinks.mjs`](../../test/lib/sinks.mjs)).
Die Instanz läuft mit `SIEM_MODE=syslog_udp`.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| PROTO-MAIL-01 | Test-Mail | SMTP ohne TLS auf Testempfänger, Test-Mail an `pruefer@example.org` | Mail kommt an, Absender korrekt, Betreff enthält „AV Pilot“ |
| PROTO-MAIL-02 | SMTP nicht erreichbar | Port 1, Test-Mail | Fehlermeldung, Antwort in unter 30 s |
| PROTO-HOOK-01 | Webhook | Webhook-URL speichern und testen | URL wird nicht zurückgegeben (Geheimnis); JSON-POST mit „Testmeldung“ kommt an |
| PROTO-SYSLOG-01 | Syslog UDP | Syslog-Ziel speichern und testen | Paket mit `<PRI>` und „Testmeldung“ |
| PROTO-SYSLOG-02 | Zielprüfung | leeres Ziel bei aktivem Syslog, Leerzeichen, `ftp://`, URL mit Leerzeichen | jeweils 400 |
| PROTO-SIEM-01 | SIEM-Export | Fehl-Login | Syslog-Meldung zum Fehl-Login mit Schweregrad warning, ohne Passwort |

### 2.5 Firmware und Active-Active – [`14-firmware-peer.test.mjs`](../../test/protocols/14-firmware-peer.test.mjs)

Ohne Container. Die Active-Active-Tests starten zwei Instanzen mit HTTPS und dauern wegen des
30-Sekunden-Heartbeats je etwa eine Minute (PEER-03 bis -05 deutlich kürzer).

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| PROTO-FW-01 | Firmware über TFTP | `TFTP_SERVER=on`, 70-KB-Datei hochladen, per eigenem TFTP-Client laden, als aktuell markieren, `…/current/…` laden, `../../auth.json` anfragen | Daten byte-gleich (auch > 128 Blöcke); `current` liefert die markierte Datei; Pfad-Trick → TFTP-Fehler |
| PROTO-FW-02 | TFTP-Freigabeliste | `TFTP_ALLOW=10.0.0.0/8`, Anfrage von 127.0.0.1 | abgewiesen |
| PROTO-FW-03 | Dienste beim Hochladen und je Schnittstelle starten | ohne `TFTP_SERVER`/`SFTP_SERVER`, `FW_SERVICE_ALLOW_LO=on` (Loopback als Schnittstelle): Upload mit `serve_tftp`/`serve_sftp`, TFTP-Abruf, SSH-Banner; Schalter für `lo` aus/an; ungültige/unbekannte Schnittstelle; Neustart; letzte Firmware löschen | starten beim Upload, Instanz auf `lo` mit `127.0.0.1:<port>`, Schalter wirken, Fehleingaben 400, nach Neustart wieder aktiv, leere Ablage stoppt alle Instanzen (`TFTP@lo`, `SFTP@lo`) |
| PROTO-FW-04 | Per Umgebungsvariable erzwungener Dienst | `TFTP_SERVER=on`, Ausschalten über `/api/firmware/services` | läuft, `forced`, Ausschalten mit 400 abgewiesen |
| PROTO-FW-05 | Firmware-Installation | `FW_SERVICE_ALLOW_LO=on`, 5 Versionen hochladen + 6.; Gerät mit Zugang; HTTP-Vorlage gegen simulierte Hersteller-API (Node-HTTP, prüft Basic-Auth, lädt `{url}`); Auftrag in 3 s planen, zweiten planen und abbrechen; Firmware löschen; Exporte; Nicht-Admin | 6. Version 409, Löschen 409 solange geplant; Auftrag startet nicht vor dem Zeitpunkt, Status ok, HTTP 202, Schnittstelle `lo`, 1 Download über Einmal-Link, kein Token/Passwort im Protokoll; `.log`, CSV/JSONL gefiltert; falsches Token 404; Nicht-Admin 401 |
| PROTO-FW-06 | Firmware-Installation per SSH | Braucht das SSH-Testziel. Gerät mit SSH-Zugang, SSH-Vorlage, deren Befehl eine Zeile und danach 3 MB auf die Fehlerausgabe schreibt; Auftrag sofort starten | Auftrag endet mit Status ok und Exit-Code 0 (bleibt nicht hängen), die Fehlerzeile steht im Protokoll |
| PROTO-PEER-01 | Zwei Knoten | gegenseitig `PEER_URL`/gleicher `PEER_KEY`; Gerät auf Knoten A anlegen | Prüfung `peer` meldet auf beiden „Partner … aktiv“; Gerät erscheint auf Knoten B |
| PROTO-PEER-02 | Falscher Schlüssel | unterschiedliche `PEER_KEY` | Partner nie „aktiv“, Fehler zur Signatur/zum Schlüssel |
| PROTO-PEER-03 | Beide Knoten befüllt | Knoten B allein mit eigenem Gerät betreiben, dann mit Knoten A (eigenes Gerät) koppeln | Abgleich angehalten (`sync_blocked`, Prüfung `peer` warnt); beide behalten ihr Gerät |
| PROTO-PEER-04 | Unsignierte Antwort | falscher Partner (Node-HTTP-Server) beantwortet Heartbeats ohne Signatur, `PEER_ALLOW_HTTP=on` | Fehler „ohne gültige Signatur“, kein Partner übernommen |
| PROTO-PEER-05 | Klartext-HTTP | `PEER_URL=http://…` ohne `PEER_ALLOW_HTTP` | Redundanz aus, Log nennt `PEER_ALLOW_HTTP` |
| PROTO-PEER-06 | CA auf beiden Knoten | zwei Knoten (`TLS_MODE=https`), A legt CA an und stellt B die Zwischen-CA aus, Zertifikat auf B ausstellen, von A sperren | beide `tls_verified`, Heartbeat ok, B sieht dasselbe Root, A zeigt B-Zertifikate, Sperrung landet in B's Sperrliste, A liefert B's CRL aus |

### 2.6 Single Sign-on (OIDC) – [`15-oidc.test.mjs`](../../test/protocols/15-oidc.test.mjs)

Ohne Container: Ein Test-IdP ([`test/lib/oidc-idp.mjs`](../../test/lib/oidc-idp.mjs)) liefert Discovery,
JWKS und RS256-signierte ID-Tokens.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| PROTO-OIDC-01 | SSO-Login | OIDC konfigurieren (Gruppe `av-admins` → Admin-Gruppe), Login-Redirect, IdP, Callback, Einmal-Code gegen Token tauschen, Code ein zweites Mal einlösen | Redirect mit PKCE (S256); Callback leitet ohne Inline-Skript auf `/#oidc=<Einmal-Code>` weiter; Benutzer `alice` angelegt, angemeldet, Admin; zweites Einlösen 401 |
| PROTO-OIDC-02 | Tresor bei SSO | Verbindung mit Passwort anlegen, erneut per SSO anmelden | Passwort nach zweitem Login entschlüsselbar |
| PROTO-OIDC-03 | Gefälschter state | Callback mit unbekanntem `state` | 401, kein Einmal-Code |
| PROTO-OIDC-04 | Manipulierte ID-Tokens | falsche Signatur; falsche audience | jeweils kein Token |
| PROTO-OIDC-05 | Keine Kontoübernahme | lokaler Benutzer `bob`, SSO-Login mit gleichem Namen | SSO-Sitzung ist nicht das lokale Konto `bob` |
| PROTO-OIDC-06 | Bindung an den Browser | Anmeldung beginnen, Rückkehr ohne das Bindungs-Cookie aufrufen; danach derselbe Ablauf mit Cookie | Login-Redirect setzt ein Cookie (`HttpOnly`, `SameSite=Lax`); ohne Cookie 401 und kein Einmal-Code; mit Cookie Anmeldung |
| PROTO-OIDC-07 | Gruppenzuordnung genau | Benutzer in Gruppe `keine-av-admins` bei Regel `av-admins`; neue Regel in der alten Teilstring-Liste und eine leere Regel speichern | kein Admin; die neue Regel landet in der Liste mit genauem Vergleich, die leere entfällt |
| PROTO-OIDC-08 | Eingestellter Gruppen-Claim | Gruppen-Claim `realm_access.roles`; Admin-Gruppe erst nur in `groups`, dann in `realm_access.roles` | erst kein Admin, dann Admin |
| PROTO-OIDC-09 | Schlüsseltausch und Ausstellerwechsel | Test-IdP tauscht sein Schlüsselpaar; danach anderer IdP eintragen, der sich im Token mit `/` am Ende nennt | Anmeldung klappt sofort (Schlüssel einmal neu geladen); Anmeldung am neuen Aussteller ohne Wartezeit |

### 2.7 SSH-Zertifizierungsstelle – [`17-sshca.test.mjs`](../../test/protocols/17-sshca.test.mjs)

Ziel `sshca` (`.15`): OpenSSH-Server, Benutzer `pilot` mit sudo ohne Passwort.

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| PROTO-SSHCA-01 | Gerät einrichten | Passwort-Verbindung als `pilot`; Skript nur anzeigen; ausführen mit Benutzer-CA, Host-Zertifikat (Zusatzname), Sperrliste; zweiter Lauf | Skript mit `TrustedUserCAKeys`, ohne Ausführung keine Ausgabe; `AVPILOT_SETUP_OK`, Host-Zertifikat `ssh-ed25519-cert-v01`, Gerät in der Liste mit Adresse + Zusatzname und Installationszeit; zweiter Lauf ok |
| PROTO-SSHCA-02 | Anmeldung mit Zertifikat | gelernten Host-Schlüssel vergessen, Verbindung mit Anmeldeart `sshca` testen | Test ok, kein neuer `known_hosts`-Eintrag (Host-Zertifikat statt TOFU); Verbindungszertifikat mit Principal `pilot` und höchstens 6 min Laufzeit im Protokoll; Audit `sshca.setup` |
| PROTO-SSHCA-03 | Terminal und Principals | Web-Terminal mit Zertifikat, `whoami`; Verbindung als `root` (kein Principal) testen | Ausgabe `CERT-pilot`; `root` abgewiesen mit Hinweis „gilt nicht für das Gerätekonto „root““ |
| PROTO-SSHCA-04 | Strenger Modus | `hosts_require_cert` an, Verbindung zum Ziel `ssh` (`.10`, ohne Host-Zertifikat), dann zum Ziel `sshca` | `.10` abgelehnt „ohne gültiges Host-Zertifikat“; `sshca` weiter ok |
| PROTO-SSHCA-05 | OpenSSH-Client | eigenes Zertifikat, `ssh` mit `known_hosts` aus `/ssh-ca/known_hosts` und `StrictHostKeyChecking=yes`; sperren, Sperrliste per Einrichtung neu verteilen | Anmeldung klappt ohne Host-Key-Frage; nach Sperre und Neuverteilung abgewiesen |

---

## 3. Simulatoren (Stufe `sim`)

Ausführen: `sudo test/run.sh sim` · manuell: `sudo test/simulators/sim-net.sh up`, dann
`node --test test/simulators/20-simulators.test.mjs`, danach `sudo test/simulators/sim-net.sh down`.

Simulierte Netze (angelegt von [`sim-net.sh`](../../test/simulators/sim-net.sh)): Licht `10.77.0.0/24` an `vh0`,
Codecs/Steuerungen `10.78.0.0/24` an der Bridge `br-sim`, weitere Standards `10.81.0.0/24` an `xh0`, LAN `10.80.0.0/24` an `lansim0`, WLAN
`10.79.0.0/24` an `wlan9` (mit 150 ms künstlicher Latenz, wo `sch_netem` vorhanden ist), eigenes Protokoll auf
`127.0.0.10`. Die Simulatoren stammen aus [`scripts/doku-screenshots`](../../scripts/doku-screenshots) und folgen den
Hersteller-Dokumentationen. Echte Geräte können abweichen; siehe [README](README.md#was-nicht-automatisiert-ist).

Datei: [`20-simulators.test.mjs`](../../test/simulators/20-simulators.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| SIM-LIGHT-01 | Art-Net | Scan `10.77.0.0/29` an `vh0`, Licht an | `10.77.0.2`: Standards `artnet` + `rdm`, Kurzname „Truss-Node A“, 4 Ports |
| SIM-LIGHT-02 | sACN | wie 01 | `10.77.0.3`: `sacn`, Quelle „Eos Ti Hauptpult“, Universen 1, 2, 3, 7 |
| SIM-LIGHT-03 | Licht abschaltbar | Scan mit `light: false` | kein `artnet` |
| SIM-LIGHT-04 | Gerätetyp Licht | Art-Net-Node als Gerät übernehmen | Typ `lighting` |
| SIM-PLAT-01 | Crestron NVX | Scan `10.78.0.0/28` an `br-sim`, Plattformen an | `10.78.0.2`: `crestron`, Modell DM-NVX-E30, Rolle Encoder |
| SIM-PLAT-02 | Crestron CP4 | wie 01 | `10.78.0.3`: Rolle Steuerung (`control`) |
| SIM-PLAT-03 | SVSI-Encoder | wie 01 | `10.78.0.4`: `amx`, Modell N2312 (aus der Seriennummer), Encoder |
| SIM-PLAT-04 | SVSI-Decoder | wie 01 | `10.78.0.5`: `amx`, Modell N2322, Decoder |
| SIM-PLAT-05 | Lightware | wie 01 | `10.78.0.6`: `lightware`, UBEX-PRO20-HDMI-F110, Codec |
| SIM-PLAT-06 | AMX NX | wie 01 | `10.78.0.7`: `amx`, NX-2200, Steuerung |
| SIM-PLAT-07 | Matrox per MAC | wie 01 (Ports 22, 80) | `10.78.0.8`: `matrox`, MAC 00:20:fc:12:34:56 |
| SIM-PLAT-08 | Hersteller-API-Überwachung | Lightware und SVSI als Gerät übernehmen, abfragen | `api_ok: true`, Status `up` |
| SIM-PLAT-09 | Gerätetyp Steuerung | CP4 übernehmen | Typ `control` |
| SIM-MORE-01 | PJLink + UPnP | Scan `10.81.0.0/28` an `xh0`, weitere Standards an | `10.81.0.2`: `pjlink` + `ssdp`, EPSON EB-L1500U „Beamer Saal“, Klasse 2, Variante `Class 2` |
| SIM-MORE-02 | VISCA + ONVIF | wie 01 | `10.81.0.3`: `visca` + `onvif`, Sony SRG-X400 „Kamera Buehne“, Varianten Profil S und T |
| SIM-MORE-03 | Ember+ + PTP | wie 01 | `10.81.0.4`: `emberplus` + `ptp`, Zeile „Grandmaster …“ |
| SIM-MORE-04 | KNXnet/IP | wie 01 | `10.81.0.5`: nur `knx`, Name „KNX IP Router Saal“, MAC aus der Antwort, Individualadresse 1.1.5, Variante `Tunneling (v1)` |
| SIM-MORE-05 | PosiStageNet | wie 01 | `10.81.0.6`: nur `psn`, Name „Stage Tracker“ |
| SIM-MORE-06 | SVSI-Discovery | wie 01 (Plattformen an) | `10.81.0.7`: `amx`, Modell N2312, Decoder |
| SIM-MORE-07 | Abschaltbar | Scan mit `more: false` | keiner der neuen Standards |
| SIM-MORE-08 | Gerätetypen | Kamera und KNX übernehmen | `video` bzw. `control` |
| SIM-VAR-01 | NDI-Kamera | Scan `10.82.0.0/28` an `vh2` (variant_sim.py), alle Proben an | `10.82.0.2`: Varianten `NDI\|HX3` (mDNS-Name) und `NDI Discovery Server` (TCP 5959) |
| SIM-VAR-02 | NDI Bridge | wie 01 | `10.82.0.3`: `NDI Bridge` (TCP 5990) |
| SIM-VAR-03 | Dante mit AES67 | wie 01 | `10.82.0.4`: `AES67-Modus aktiv`, `Brooklyn II`, `Firmware 4.2.6.7` |
| SIM-VAR-04 | NMOS-Node | wie 01 | `10.82.0.5`: `IS-04 v1.2–v1.3`, `IS-05 v1.1`, `IS-07 v1.0`, ST 2110-20/-30 |
| SIM-VAR-05 | Art-Net 4 | wie 01 | `10.82.0.6`: `Art-Net 4` (Status2) |
| SIM-VAR-06 | PTP-Profil | wie 01 | `10.82.0.7`: `SMPTE ST 2059-2`, `PTPv2.1 (IEEE 1588-2019)` |
| SIM-VAR-07 | Übernahme ins Inventar | NDI-Kamera übernehmen, dann Varianten per PUT ersetzen | Gerät hat `NDI\|HX3`; neue NDI-Varianten ersetzen die alten |
| SIM-CUSTOM-01 | Eigener Standard testen | „VideoWall X“ (Port 7000, Stichwort, HTTP-Kennung, alle Merkmalsarten) gegen 127.0.0.10 | `match: true` mit mindestens 3 Belegen |
| SIM-CUSTOM-02 | Alle Merkmalsarten nötig | wie 01 mit falscher HTTP-Kennung | `match: false` |
| SIM-CUSTOM-03 | Erkennung in der Discovery | Standard speichern, Scan 127.0.0.10 | Standard `c_<id>` erkannt |
| SIM-WLAN-01 | LAN/WLAN-Einordnung | `/api/netifs` (Instanz mit `NETIF_KINDS=lansim0=wired`) | `wlan9` = `wireless` (am Namen erkannt), `lansim0` = `wired` (per `NETIF_KINDS`) |
| SIM-WLAN-02 | Suche über LAN und WLAN zugleich | Scan `10.80.0.0/29,10.79.0.0/29`, Ports 22 und 5960 | alle 5 simulierten Geräte gefunden, jeweils NDI per mDNS erkannt |
| SIM-WLAN-03 | Schnittstelle je Ergebnis | wie 02 | `via` = `{wireless, wlan9}` bzw. `{wired, lansim0}` |
| SIM-WLAN-04 | Grenzen mehrerer Zielangaben | 17 Einzeladressen durch Komma getrennt | 400 (max. 16 Angaben) |

---

## 4. Browser (Stufe `ui`)

Ausführen: `test/run.sh ui` · einzelne Datei: `node --test test/ui/30-ui.test.mjs`
Voraussetzung: Playwright mit Chromium (`cd test && npm ci && npx playwright install chromium`).
Für UI-12 zusätzlich die Container-Ziele (sonst übersprungen). Fenster 1440×900, Sprache je Test.

Datei: [`30-ui.test.mjs`](../../test/ui/30-ui.test.mjs)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| UI-01 | Erste Anmeldung | `admin`/`password`, Passwortwechsel-Dialog ausfüllen, Augen-Schalter, speichern; im Einrichtungsassistenten „Nicht mehr automatisch zeigen“ und „Später“ | Dialog erscheint; Auge zeigt das Passwort (`type=text`); danach Startseite und der Einrichtungsassistent; er bleibt danach geschlossen |
| UI-02 | Fehlermeldung | falsches Passwort | Fehlertext sichtbar |
| UI-03 | Sprachen | Browser-Sprache de-DE, en-US, fr-FR, it-IT, pl-PL, es-ES, cs-CZ, da-DK, sv-SE, fi-FI, nl-NL und ja-JP (zwölf Tests) | Titel „Anmelden“, „Sign in“, „Connexion“, „Accedi“, „Logowanie“, „Iniciar sesión“, „Přihlásit se“, „Log på“, „Logga in“, „Kirjaudu sisään“, „Aanmelden“; nicht unterstützte Sprache (ja-JP) → „Sign in“ |
| UI-04 | Verbindung anlegen | Dialog „Neue Verbindung“ ausfüllen, speichern, Seitenleiste filtern | Eintrag erscheint; Filter blendet aus und wieder ein |
| UI-05 | Pflichtfelder | ohne Host speichern | Dialog bleibt offen |
| UI-06 | Hilfe | F1, dann Escape | Hilfe öffnet mit Inhalt und schließt |
| UI-07 | Benutzermenü: Design | Benutzermenü öffnen, Dunkel, dann Hell wählen; Pfeil rechts; Esc | `aria-expanded` am Knopf; `data-theme` und `aria-checked` wechseln; Pfeiltaste wählt das nächste Design; Esc schließt, Fokus zurück auf dem Knopf |
| UI-08 | Alle Dialoge | Schlüssel, Snippets, Geräte, Mehrfachausführung, Firmware, Archiv, Logging, Sicherheit öffnen; im Fenster Geräte & Überwachung den Reiter Discovery öffnen | kein Discovery-Knopf mehr in der Kopfleiste; Discovery-Formular sichtbar; keine JavaScript-Fehler |
| UI-09 | Geräteansicht | Gerät per API anlegen, Geräte öffnen | Gerät im Baum, Zähler „x / 500 Geräte“, „+ Gerät“ frei |
| UI-10 | Oberfläche für Nicht-Admins | als Betrachter anmelden | kein Logging-Knopf; Geräte mit Hinweis „nur lesen“, ohne Schwellwert-/Standard-/DB-Knöpfe und ohne Reiter Discovery; Sicherheit ohne Admin-Bereiche |
| UI-11 | Abmelden | Abmelden-Knopf | Anmeldedialog |
| UI-12 | SSH-Terminal im Browser | Verbindung zum SSH-Container anklicken, im xterm tippen | Prompt `pilot@…`, Ausgabe `UI-42` |
| UI-14 | Geräte-Reiter der Seitenleiste | Gerät + Verbindung mit gleicher Adresse anlegen, Reiter Geräte, filtern, Gerät anklicken, neu laden | Baum zeigt die Geräte, Filter wirkt, Tab „UI-Encoder SSH“ öffnet sich und das Gerät ist markiert, Reiter bleibt nach dem Neuladen |
| UI-15 | Fenster Geräte & Überwachung | zwei Geräte ohne Überwachung (127.0.0.1, 192.0.2.99) anlegen, Fenster öffnen, Seitenleiste bedienen, an der Titelleiste ziehen, Ecke ziehen, maximieren/Doppelklick, minimieren und über die Leiste wiederherstellen, neu laden, Reiter Discovery | Fenster nicht modal; Position und Größe folgen der Maus und bleiben nach dem Neuladen; 127.0.0.1 grüner, 192.0.2.99 roter Punkt; Discovery-Reiter zeigt das Formular |
| UI-16 | Geräteansicht im Hauptfenster | Gerät 127.0.0.1 ohne Verbindung, Reiter Geräte, Aktivitäts-Knopf, Jetzt abfragen, Strg+I, Tab schließen, Klick auf die Zeile, als Betrachter Strg+I | Tab im Hauptfenster mit Zustand „erreichbar“, 4 Kennzahlen-Kacheln, Werten und Messwerten; Fenster Geräte & Überwachung bleibt zu; Strg+I öffnet keinen zweiten Tab; Klick ohne Verbindung öffnet die Ansicht; Betrachter ohne Abfrage-Knopf |
| UI-17 | Benutzer & Gruppen, Multi-Exec-Liste | Admin in Gruppen mit langen Namen, Sicherheit bei 1440 und 1000 px öffnen; drei SSH-Verbindungen in einer Gruppe, Multi-Exec öffnen, filtern, Gruppen-Checkbox, „Keine“ | Chips, Status und Knöpfe der Benutzerkarte überlappen nicht, nichts abgeschnitten oder außerhalb der Karte; Knopf „Admin-Rechte …“; Geräteliste nach Gruppe mit Ziel `admin@host:22`, Filter blendet aus, Gruppen-Checkbox wählt nur sichtbare (2 von n, teilweise), „Keine“ setzt auf 0 |
| UI-18 | Log-Dateien in der App | Logging öffnen, Reiter Speicher & Archiv, Zeile anklicken, nochmals anklicken | kein Kontrollkästchen im Tabellenkopf; Zeilenklick wählt die Datei und hebt die Zeile hervor, zweiter Klick hebt die Auswahl auf; Knöpfe der Aktionszeile gleich hoch auf einer Mittellinie |
| UI-19 | Dateifeld Firmware hochladen | Firmware-Dialog öffnen, „Datei auswählen…“ anklicken, Datei wählen | Label „Firmware-Datei“ über dem Button in gleicher Schrift wie „Gerätetyp“; Button und Dateiname gleich groß mit ≥ 10 px Abstand; Klick öffnet die Dateiauswahl, danach Name + Größe statt „Keine Datei ausgewählt“ |
| UI-20 | Firmware-Installation in der Oberfläche | Firmware-Dialog → Reiter Installation, „Geplant“, Beispiel „Hersteller-API“ einfügen, Reiter Installationsprotokoll | Reiter wechseln, „Automatisch“ als erste Schnittstelle, Zeitfeld mit Vorschlag, HTTP-Felder statt SSH-Befehl, Platzhalterliste, Filter und Export-Knöpfe CSV/JSONL/.log sichtbar |
| UI-25 | Multi-Exec-Bibliothek | Kopfleiste: nur noch ein Knopf „Makros, Skripte & Multi-Exec“ (kein eigener Bibliotheks-Knopf/-Dialog), Makro aus Ordner laden, Text mit `${HOME}` und `{NEU}`, Speichern unter als Skript, Datei ohne Endung importieren, als .txt exportieren, per Drag & Drop verschieben, suchen | Befehle und Variablen-Vorgabe geladen, nur `{NEU}` als Variable; neuer Eintrag im Ordner und geladen; Import wird Skript im gewählten Ordner; Download `ui-reset.txt`; Eintrag im neuen Ordner; Suche findet über Ordner hinweg |
| UI-26 | Multi-Exec über Geräte-APIs | Umschalter Geräte-APIs, simuliertes LW3-Gerät wählen und Nachricht senden, Einrichtungsdialog öffnen, Art Crestron wählen, Verbindung prüfen, zurück zu SSH | Makro/Skript-Auswahl ausgeblendet, Syntax-Hinweis LW3; Antwort `pr /.ProductName=UI-Matrix`; Hinweis nennt Port 6107; Einrichtung am Gerät ohne SSH-Verbindung gesperrt; Prüfung ok; SSH-Modus wieder vollständig |
| UI-27 | Reiter Handbücher | Gerät mit Hersteller/Modell und hochgeladenem PDF, Fenster Geräte & Überwachung, Reiter Handbücher, Link über das Formular hinzufügen; Komplett-Sicherung ohne/mit Antwort; als Betrachter öffnen | Reiter „Handbücher“ als letzter neben Traps mit Tooltip; Eintrag „Gespeichert“ mit Öffnen-Knopf, Statuszeile; Link erscheint; Sicherung startet erst nach Antwort auf die Handbuch-Frage (roter Rahmen); Betrachter ohne Formular, Einstellungen, Statuszeile und Löschen |
| UI-28 | Einstellungen (Admin-Menü) | Zahnrad direkt rechts neben Hilfe, öffnen, suchen, `BACKUP_KEEP` ändern und speichern, ungültigen Wert speichern, verwerfen, zurücksetzen, Reiter „Weitere Einstellungen“ → Logging, Bestätigungsleiste anzeigen; als Betrachter anmelden | 12 Gruppen; `PORT` mit Herkunft Umgebung und Netzwerkzugang; Suche „PEER_“ = 5 Zeilen; Zeile markiert, Zähler; nach Speichern „nach Neustart“ + Neustart-Knopf, Wert im Backend; Fehlermeldung nennt `HEARTBEAT_INTERVAL`; nach Zurücksetzen kein eigener Wert; `DATA_DIR` gesperrt; 12 Karten (mit SSH-CA und Einrichtungsassistent), Logging-Einstellungen öffnen; Leiste mit Countdown; Betrachter ohne Zahnrad |
| UI-29 | Hinter einem Proxy unter `/apps/av-pilot` | Zweite App mit `APP_NAME=av-pilot`, `NETWORK_MODE=bridge`; Mini-Proxy reicht nur `/apps/av-pilot/…` (ohne Präfix) weiter; Telnet-Gegenstelle mit Echo; über den Proxy anmelden, Telnet-Verbindung anklicken, tippen; Discovery-Reiter öffnen | Anmeldung und Terminal (WebSocket) funktionieren, Echo kommt an; Hinweis „ohne Host-Netz“ sichtbar; kein Aufruf außerhalb des Präfixes |
| UI-30 | Benutzermenü: Sprache und Farbschema | Benutzer meldet sich mit deutschem Browser an; die Hilfe hat keinen Reiter „Persönlich“ mehr; Benutzermenü öffnen, Sprache „English“ wählen, Darstellung „Dunkel“, „Mein Konto“ anklicken; neuer Browser mit französischer Sprache meldet sich an und stellt im Benutzermenü „Hell“ ein | Seite lädt neu und öffnet das Benutzermenü wieder, jetzt Englisch; dunkel aktiv und am Konto gespeichert; „Mein Konto“ öffnet Sicherheit mit dem Feld „Aktuelles Passwort“ im Fokus; im neuen Browser Englisch und dunkel; „Hell“ wird am Konto gespeichert (`light`) |
| UI-31 | Statusanzeige | Admin legt in Geräte & Überwachung → Statusanzeige einen Anzeige-Link an und gibt der ersten Schnittstelle LAN-Name „UI-AV-Core“ und VLANs `10, 20-22`; zweiter Browser ohne Anmeldung öffnet ihn; Kachel „Ohne Schnittstelle“ per Tastatur filtern; Schrift größer, Farbschema bis „Hoher Kontrast“; Quittier-Anmeldung als Betrachter, dann mit Recht, abmelden; Link widerrufen, neu laden | Link `/status#key=…` (64 Hex), Schlüssel verschwindet aus der Adresszeile; Kachel zeigt „UI-AV-Core“ statt des Schnittstellennamens und „VLANs 10, 20–22“; Name und `lang="de"`; jeder Zustand mit Symbol und Text, jeder Knopf mit Namen; Filter `aria-pressed`, Ansage in der Live-Region; Schrift 20,25 px, `data-sb-theme="contrast"`; Betrachter abgewiesen („darf keine Alarme quittieren“), Quittierer angemeldet ohne gespeichertes Token; nach Widerruf „Kein Zugang … widerrufen“ |
| UI-35 | Statusanzeige: Widgets verwalten | Admin öffnet `/status` ohne eigene Auswahl; Dialog „Widgets“: „Verfügbarkeit“ an, Breite „halb“, zwei Stellen nach oben, „Geräte“ aus, speichern; zweiter Browser; „Standard wiederherstellen“ und speichern | Standard = Summen, Schnittstellen, Alarme, Geräte; jedes Bedienelement im Dialog benannt; danach Reihenfolge Summen, Schnittstellen, Verfügbarkeit (halbe Breite, mit Daten), Alarme; Auswahl im Profil (`status_widgets`) und im zweiten Browser gleich; Standard entfernt die Auswahl aus dem Profil |
| UI-36 | Inventarliste nach Gruppen | Admin legt vier Geräte in „INV Halle/Bühne“ (2), „INV Halle/FOH“, „INV Foyer“ an (eins heißt `=INV Formel`); Geräte & Überwachung → Inventar: Gruppe „INV Halle“, dann „Nur oberste Ebene“; Spalte Seriennummer an, Standort aus; alle Gruppen, Filter „INV “, CSV; Drucken; Klick auf eine Zeile | Übersicht: Bühne 2, FOH 1, Gesamt (2 Gruppen) 3, zwei Tabellen; oberste Ebene: „INV Halle“ 3; alle Bedienelemente benannt; Spaltenköpfe folgen der Auswahl; CSV mit BOM, `"Gruppe";"Gruppenpfad";"Name"`, 4 Geräte, Formel als `'=INV Formel`; Druckansicht mit 2 Gruppen, danach entfernt; Zeilenklick öffnet das Gerät |
| UI-37 | Einrichtungsassistent | Assistent per API zurücksetzen, Admin meldet sich an; Schritt Ports ansehen; Schritt Netzwerk von Hand abhaken; Schritt E-Mail: Aktion klicken, in der Leiste „Zurück zum Assistenten“; letzter Schritt „Abschließen“ | öffnet automatisch bei „Willkommen“, 11 Einträge, E-Mail „offen“; Ports zeigt je Dienst Port und Erklärung (Administratorrechte); Netzwerk danach erledigt (auch per API); Aktion schließt den Assistenten und zeigt die Leiste, zurück wieder bei E-Mail; Abschluss gespeichert (`finished_at`, `dismissed`) |
| UI-38 | Passwortwechsel und Augen | Mein Konto: neues Passwort und abweichende Wiederholung, dann passend, dann erstes Feld ändern; Auge klicken, Uhr 29 s und 30,5 s vorstellen, zweimal klicken; Admin: „Passwort zurücksetzen“ für einen Benutzer; „Benutzer anlegen“ öffnen | Vergleich unter dem Wiederholungsfeld zeigt sofort ✗/✓ und reagiert auf beide Felder; Auge zeigt Klartext (`aria-pressed=true`), nach 30 s automatisch verdeckt, zweiter Klick verdeckt sofort; Zurücksetzen im eigenen Dialog mit Wiederholung und Augen, Speichern erst bei Übereinstimmung, neues Passwort gilt; Benutzer anlegen mit Augen und Vergleich |
| UI-39 | Barrierefreiheit | Benutzermenü → Barrierefreiheits-Modus an; Design dunkel; Schlüssel-Dialog per Tastatur öffnen, 30× Tab, Esc; Modus wieder aus | `html[data-a11y=on]`, `ui_a11y` am Konto; Dialog mit `role=dialog`/`aria-modal`, Fokus im Dialog und bleibt beim Tabben drin, nach Esc auf dem Schlüssel-Knopf; Toast `role=status`, Anmeldefehler `role=alert`; aus = `data-a11y=off` |
| UI-32 | SSO-Anmeldung im Browser | Eigene App-Instanz mit OIDC und Test-IdP; Anmeldefenster → „Single Sign-on“; IdP leitet zurück | Browser ist als `alice` angemeldet (Token im Browser-Speicher), Einmal-Code steht nicht mehr in der Adresszeile, keine Verstöße gegen die Content-Security-Policy |
| UI-33 | Alte Gruppenzuordnungen sichtbar | Eigene App-Instanz mit je einer Teilstring-Regel aus einer älteren Version (LDAP und OIDC) und je einer genauen Regel; Sicherheit → LDAP: „Genau vergleichen“, speichern; OIDC: `~` entfernen und eine neue `~`-Zeile eintragen, speichern | LDAP: alte Regel gelb als „Teilstring (alt)“ mit Hinweistext, neue ohne; nach dem Umstellen keine Markierung, beide Regeln in der genauen Liste. OIDC: alte Regel mit `~` und Hinweis; nach dem Speichern keine `~`-Zeile mehr, beide Regeln genau |
| UI-34 | SSH-CA im Browser | Admin öffnet Schlüsselverwaltung → SSH-CA, legt die CA an, fügt eine Rolle (Principals „admin, pilot“) hinzu und speichert, fügt einen öffentlichen Schlüssel ein und lädt das Zertifikat; neuer Verbindungsdialog → Anmeldeart „SSH-Zertifikat“ | CA-Karte mit Fingerabdruck der Benutzer-CA; Hinweis „Mein SSH-Zertifikat“ nennt admin, pilot; Download `*-cert.pub`; Hinweis zur Anmeldeart sichtbar, Passwort- und Schlüsselfeld ausgeblendet |
| UI-13 | Fehlerfreiheit | Sammelprüfung über alle Browser-Tests | keine `pageerror`-Ereignisse |

Datei: [`31-ux.test.mjs`](../../test/ui/31-ux.test.mjs) – Nutzerführung seit v1.93 (eigene App-Instanz)

| ID | Was wird geprüft | Ablauf | Erwartetes Ergebnis |
|---|---|---|---|
| UI-50 | Übersicht auf einen Blick | Demo „Leitstelle“ laden, anmelden; Startseite ansehen; gestörtes Gerät anklicken; im Gerätebaum „Nur Störungen“ schalten | Startseite zeigt Zustandszeile (rot/gelb), Kennzahlen und die Liste der gestörten Geräte; Tab-Titel beginnt mit der Zahl offener Alarme; Statusanzeige-Knopf in der Kopfleiste; Klick öffnet die Geräteansicht als Reiter; Gruppen tragen einen Sammelzustand, gestörte Geräte stehen oben; „Nur Störungen“ blendet die übrigen aus |
| UI-51 | Alarmliste bedienen | Alarmliste öffnen; Filter ohne Treffer; Vermerk eintragen und „Alle sichtbaren quittieren“ | Ausfall steht in Klartext statt „1 (Schwelle 0)“; Filter ohne Treffer zeigt einen Hinweis; nach dem Sammel-Quittieren ist kein Alarm mehr unquittiert, der Vermerk steht in der Liste |
| UI-52 | Meldungen bleiben, Suche über alles | Fehlermeldung auslösen und 6 s warten; Glocke öffnen; Strg+K, Gerät suchen, Eingabe; Suche per Knopf, Funktion „Firmware“; Esc | Fehlermeldung bleibt bis zum Wegklicken und steht im Verlauf der Glocke; Suche findet das Gerät und öffnet es im Fenster; Funktion öffnet ihren Dialog; Esc schließt die Suche |
| UI-53 | Geräte anlegen und mehrere bearbeiten | „+ Gerät“ ohne Eingaben speichern; Mehrfachauswahl an, zwei Geräte wählen, Gruppe ändern; löschen und „Rückgängig“; erneut löschen und warten | Name und Adresse als Pflichtfeld gekennzeichnet, Gruppenliste gefüllt, Standards eingeklappt, Speichern nennt das fehlende Feld; beide Geräte in der neuen Gruppe; während der Bedenkzeit nicht im Baum, „Rückgängig“ behält alles; ohne Rückgängig nach 8 s wirklich gelöscht |
| UI-54 | Führung durch Assistent, Hilfe, Sicherung | Assistent zurücksetzen, anmelden, „Später“, neu laden, in einem zweiten Browser anmelden; im Sicherungsdialog F1; Verbindung duplizieren; Schwellwerte öffnen | Assistent kommt nur beim ersten Mal je Konto von selbst (auch nicht erneut in einem neuen Browser) und zeigt die Dringlichkeit je Schritt, danach erinnert die Startseite; F1 öffnet die Anleitung zur Sicherung; Sicherungsdialog mit Empfehlung, übrige Wege unter „Erweitert“; Kopie mit „(Kopie)“ wird als neue Verbindung gespeichert; Schwellwerte in fünf Reitern, auf „Zusätzliche Alarmkanäle“ keine zweite Speicherleiste |
| UI-56 | Löschen ohne falschen Anschein, Anleitung zur Übersicht | Benutzer löschen; Verbindung löschen und in der Bedenkzeit die Seite neu laden; im Fenster Geräte & Überwachung ohne gewähltes Gerät F1 drücken (Deutsch und Finnisch) | Benutzer ist nach der Rückfrage sofort gelöscht, ohne Bedenkzeit; die Verbindung besteht bis zum Neuladen und ist danach wirklich gelöscht; die Anleitung „Übersicht, Suche und Mehrfachauswahl“ öffnet sich in der Sprache des Browsers mit drei Bildern und zwölf nummerierten Schritten |
| UI-55 | Fehlerfreiheit der Nutzerführung | Sammelprüfung über die Tests dieser Datei | keine `pageerror`-Ereignisse |
