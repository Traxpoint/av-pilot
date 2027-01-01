# Automatisierte Tests von AV Pilot

Diese Seite erklärt, **wie AV Pilot automatisch getestet wird**, wie man die Tests startet und wie man
die Ergebnisse liest. Was jeder einzelne Test prüft, steht im [Testkatalog](testkatalog.md) (alle
Test-IDs mit Ablauf und erwartetem Ergebnis) und in der [Liste der Unit-Tests](unit-tests.md).

**Inhalt**

1. [Überblick: fünf Teststufen](#überblick-fünf-teststufen)
2. [Schnellstart](#schnellstart)
3. [Voraussetzungen je Stufe](#voraussetzungen-je-stufe)
4. [Verzeichnisaufbau](#verzeichnisaufbau)
5. [So funktioniert das Testgerüst](#so-funktioniert-das-testgerüst)
6. [Protokoll-Ziele (Container)](#protokoll-ziele)
7. [Simulatoren](#simulatoren)
8. [Ergebnisse lesen](#ergebnisse-lesen)
9. [Continuous Integration (GitHub Actions)](#continuous-integration)
10. [Fehlersuche](#fehlersuche)
11. [Einen neuen Test hinzufügen](#einen-neuen-test-hinzufügen)
12. [Was nicht automatisiert ist](#was-nicht-automatisiert-ist)
13. [Befunde aus dem Aufbau der Tests](#befunde-aus-dem-aufbau-der-tests)

---

## Überblick: fünf Teststufen

| Stufe | Was | Wogegen | Anzahl | Dauer* | Beschreibung |
|---|---|---|---|---|---|
| `unit` | Rust-Unit-Tests (Parser, Krypto, Erkennung, Datenbanken …) | Code direkt, ohne laufende App | 160 (2 davon nur in `proto`) | ~1 min (+ Build) | [unit-tests.md](unit-tests.md) |
| `api` | Integrations-/API-Tests | laufende App über HTTP/WebSocket | 92 IDs | ~1 min | [Katalog §1](testkatalog.md#1-integration-stufe-api) |
| `proto` | Protokolle: SSH, SFTP, Weiterleitungen, Telnet, VNC, RDP, SNMP v1/v2c/v3, Traps, Mail, Webhook, Syslog, SIEM, TFTP, Active-Active, OIDC | echte Server in Docker-Containern und lokale Empfänger | 45 IDs + 2 Rust-Interop-Tests | ~3 min (+ Image-Build beim ersten Mal) | [Katalog §2](testkatalog.md#2-protokolle-stufe-proto) |
| `sim` | AV-Erkennung: Licht (sACN, Art-Net, RDM, OSC, KiNET, MA-Net), Codecs/Steuerungen (NVX, SVSI, Matrox, Lightware), weitere Standards (PJLink, ONVIF, VISCA, Ember+, PTP, KNX, PSN, SVSI-Discovery), eigene Standards, LAN+WLAN | Simulatoren in Linux-Netz-Namespaces | 28 IDs | ~2 min | [Katalog §3](testkatalog.md#3-simulatoren-stufe-sim) |
| `ui` | Weboberfläche in Chromium: Login, Sprachen, Dialoge, Rechte, Terminal, Geräte-Reiter | laufende App + Playwright | 23 IDs | ~1 min | [Katalog §4](testkatalog.md#4-browser-stufe-ui) |
| `docs` | Katalog-Prüfung: jeder Test beschrieben, jede beschriebene ID existiert, Unit-Liste aktuell; jede Fehlermeldung des Servers hat eine Übersetzung (`scripts/i18n/server-messages.py --check`) | Code ↔ Doku | – | Sekunden | [diese Seite](#einen-neuen-test-hinzufügen) |

\* Richtwerte aus dem Gesamtlauf in der Entwicklungsumgebung (4 Kerne). Der erste Lauf baut zusätzlich
die App (`cargo build`) und das Container-Image der Testziele.

Alle Tests außer `unit` behandeln die App als **Black Box**: Sie starten das fertige Binary
(`target/debug/av-pilot`) mit eigener Konfiguration und sprechen es nur über seine öffentlichen
Schnittstellen an, so wie ein Browser oder ein Gerät im Netz.

## Schnellstart

```bash
cargo build --locked                 # App bauen (Debug genügt)
(cd test && npm ci)                  # nur für die Browser-Tests: Playwright
test/run.sh                          # Standard: alles, was auf diesem Rechner möglich ist
```

Weitere Aufrufe:

```bash
test/run.sh unit api docs            # schnell, ohne Docker und ohne root
test/run.sh proto                    # Protokolle; startet und stoppt die Container selbst
sudo -E test/run.sh sim              # Simulatoren (brauchen root für Netz-Namespaces)
test/run.sh ui                       # Browser
sudo -E test/run.sh all              # alle Stufen, streng: fehlende Voraussetzung = Fehler
node --test test/integration/02-auth.test.mjs                    # eine Datei
node --test --test-name-pattern "API-AUTH-05" test/integration/  # ein einzelner Test
```

Im Standardmodus werden Stufen, deren Voraussetzungen fehlen (kein Docker, kein root, kein
Playwright), als **übersprungen** gemeldet. Mit `all` gelten sie als **Fehler**; so ist sicher, dass
ein grüner Lauf wirklich alles geprüft hat.

Umgebungsvariablen für `test/run.sh`:

| Variable | Wirkung |
|---|---|
| `AVTEST_TARGETS=auto\|keep\|off` | `auto` (Standard): Testziele starten und danach stoppen; `keep`: laufen lassen (schneller beim wiederholten Testen); `off`: Container nicht anfassen |
| `AVTEST_BASE_IMAGE=…` | Basis-Image der Testziele (Standard `ubuntu:24.04`); z. B. ein Mirror, wenn Docker Hub drosselt |
| `AVTEST_VERBOSE=1` | Ausgaben der App-Instanzen live anzeigen |
| `AVTEST_KEEP_DATA=1` | Datenverzeichnisse der Test-Instanzen nach dem Lauf behalten (zum Nachsehen) |
| `AVPILOT_BIN=…` | anderes Binary testen, z. B. `target/release/av-pilot` |
| `AVTEST_REQUIRE_TARGETS=1` / `AVTEST_REQUIRE_SIM=1` | fehlende Container bzw. Simulatoren sind Fehler (setzt `all` automatisch) |

## Voraussetzungen je Stufe

| Stufe | Benötigt |
|---|---|
| `unit` | Rust (stable), `libssh2-1-dev`, `pkg-config`, `libssl-dev` |
| `api` | gebaute App, Node.js ≥ 22 (eingebautes `node:test`, `fetch`, `WebSocket`), `openssl` (für API-NET-06) |
| `proto` | zusätzlich Docker mit Compose-Plugin; das Image der Testziele wird beim ersten Lauf gebaut |
| `sim` | root (oder `sudo -E`), `ip` (iproute2), Python 3; optional `tc` mit `sch_netem` für die WLAN-Latenz |
| `ui` | `cd test && npm ci` und einmalig `npx playwright install --with-deps chromium` |
| `docs` | Node.js und Python 3; für die Unit-Liste zusätzlich `cargo` |

## Verzeichnisaufbau

```
test/
├── run.sh                    Einstieg für alle Stufen
├── package.json              Node-Abhängigkeiten (nur Playwright)
├── lib/
│   ├── harness.mjs           App starten/stoppen, HTTP-/WebSocket-Client, Anmeldung, TOTP
│   ├── sinks.mjs             Test-Empfänger: SMTP, HTTP (Webhook), UDP (Syslog/SIEM), SOCKS5, TFTP
│   ├── targets.mjs           Adressen und Zugangsdaten der Container-Ziele
│   └── oidc-idp.mjs          eingebauter OIDC-Identity-Provider für die SSO-Tests
├── integration/              Stufe api  (01–07)
├── protocols/                Stufe proto (10–15)
├── simulators/               Stufe sim  (sim-net.sh + 20-simulators.test.mjs)
├── ui/                       Stufe ui   (30-ui.test.mjs, 31-ux.test.mjs)
├── targets/                  Dockerfile, entrypoint.sh, docker-compose.yml der Testziele
├── tools/
│   ├── catalog.mjs           Katalog-Prüfung und Erzeugung von unit-tests.md
│   └── unit-beschreibungen.json  deutsche Beschreibung jedes Rust-Unit-Tests
└── docker-compose.yml, *.Dockerfile, *_e2e.sh …   ältere, manuelle E2E-Umgebung (siehe test/README.md)
docs/tests/
├── README.md                 diese Seite
├── testkatalog.md            jede Test-ID: Was, Ablauf, erwartetes Ergebnis
└── unit-tests.md             alle Rust-Unit-Tests (erzeugt)
.github/workflows/tests.yml   CI: alle Stufen auf GitHub Actions
```

## So funktioniert das Testgerüst

- **Eigene Instanz pro Testdatei.** `startApp()` aus `test/lib/harness.mjs` sucht einen freien Port,
  legt ein leeres Datenverzeichnis unter `/tmp` an und startet die App mit `TLS_MODE=off` (HTTPS-Tests
  setzen es selbst), ausgeschaltetem bzw. freiem Trap-Port und ohne Proxy-Variablen. Am Ende der Datei
  wird die Instanz beendet und das Verzeichnis gelöscht. Tests beeinflussen sich also nicht gegenseitig
  und berühren nie eine echte Installation.
- **Anmeldung wie ein Mensch.** `setupAdmin()` meldet sich mit `admin`/`password` an und durchläuft
  die erzwungene Passwortänderung (neues Passwort `Test-Admin-2026!`). `createUser()` legt weitere
  Benutzer an und liefert einen angemeldeten Client zurück, um Rechte aus Sicht eines Nicht-Admins zu
  prüfen.
- **WebSockets wie der Browser.** Terminal und Desktop werden über `?ticket=` geöffnet; Eingaben gehen
  als Binär-Frames, Fenstergrößen als JSON. `openWs()` sammelt Text, JSON und Binärdaten und kann auf
  bestimmte Ausgaben warten (`waitText`, `waitBinary`).
- **Empfänger statt echter Dienste.** Mailserver, Webhook-Ziel, Syslog-/SIEM-Server, SOCKS-Client und
  TFTP-Client sind kleine Node-Programme in `sinks.mjs`. Sie halten fest, was die App sendet, damit der
  Test den Inhalt genau prüfen kann.
- **Feste Test-IDs.** Jeder Testname beginnt mit seiner ID, z. B. `API-AUTH-05 TOTP: falscher Code`.
  Die ID verbindet Testausgabe, JUnit-Bericht und Katalog.

## Protokoll-Ziele

Die Stufe `proto` testet gegen **echte Server-Software** in Containern. Alle Container nutzen ein
gemeinsames Image (`test/targets/Dockerfile`, Ubuntu 24.04); die Rolle wird per `ROLE` gewählt. Sie
liegen im Docker-Netz `172.31.250.0/24`, die App läuft auf dem Host und erreicht sie direkt.

| Adresse | Rolle | Software | Zugang |
|---|---|---|---|
| `172.31.250.10` | SSH/SFTP | OpenSSH | `pilot` / `secret123`, Schlüssel-Login möglich |
| `172.31.250.11` | Telnet | `telnetd.py` (Login-Prompt wie ein Embedded-Gerät) | `pilot` / `secret123` |
| `172.31.250.12` | VNC | TigerVNC, 1024×768 | Passwort `secret123` |
| `172.31.250.13` | RDP | xrdp + Xorg | `pilot` / `secret123` |
| `172.31.250.14` | Web | Nginx, Antwort enthält `AVTEST-WEB-OK` | – (Ziel für Weiterleitungen) |
| `172.31.250.15` | SSH-CA | OpenSSH, `pilot` darf `sudo` ohne Passwort (Geräte-Einrichtung der SSH-CA) | `pilot` / `secret123` |
| `172.31.250.20` | SNMP „Dante-Stagebox“ | net-snmp | v2c `public` |
| `172.31.250.21` | SNMP „Q-SYS Core“ | net-snmp | v2c `public`, schickt Traps |
| `172.31.250.22` | SNMP „NETGEAR-Switch“ | net-snmp, sysObjectID `.1.3.6.1.4.1.4526.100.11.1` | v3 `avtest`, SHA `avtest-auth-2026`, AES `avtest-priv-2026` |
| `172.31.250.23` | SNMP-Interop | net-snmp mit Benutzern `u256`, `u512`, `umd5`, `usha`, `uauth` | `authpass123` / `privpass123`; für die Rust-Interop-Tests |

Von Hand starten und stoppen:

```bash
docker compose -f test/targets/docker-compose.yml up -d --build
docker compose -f test/targets/docker-compose.yml down
```

Traps sendet der Test mit `docker exec <container> snmptrap …` an den Host (`172.31.250.1`). Laufen
die Container nicht, werden die betroffenen Tests übersprungen (bzw. sind mit `all` Fehler).

## Simulatoren

Für AV-Geräte, die es nicht als Container gibt, nutzt die Stufe `sim` die Simulatoren aus
[`scripts/doku-screenshots`](../../scripts/doku-screenshots). `test/simulators/sim-net.sh up` legt dafür
eigene Netze in Linux-Netz-Namespaces an, `down` räumt sie wieder ab:

| Netz | Schnittstelle | Inhalt |
|---|---|---|
| `10.77.0.0/24` | `vh0` | Lichtpulte/-knoten: sACN, Art-Net mit RDM, OSC, KiNET, MA-Net (`light_sim.py`) |
| `10.78.0.0/24` | Bridge `br-sim` | Codecs/Steuerungen: Crestron NVX, AMX SVSI, Matrox (mit NMOS-Node), Lightware (`platform_sim.py`) |
| `10.81.0.0/24` | `xh0` | Weitere Standards: PJLink/UPnP-Projektor, VISCA/ONVIF-Kamera, Ember+/PTP-Pult, KNX-Router, PSN-Tracker, SVSI-Discovery (`more_sim.py`) |
| `10.82.0.0/24` | `vh2` | Versionen/Varianten: NDI-Kamera (HX3, Discovery Server), NDI-Bridge, Dante mit AES67, NMOS-Node, Art-Net-4-Node, PTP nach ST 2059-2 (`variant_sim.py`) |
| `10.80.0.0/24` | `lansim0` | kabelgebundenes LAN für den LAN+WLAN-Test |
| `10.79.0.0/24` | `wlan9` | „WLAN“ mit 150 ms künstlicher Latenz (`wlan_sim.py`) |
| `127.0.0.10` | Loopback | eigenes Protokoll für eigene AV-Standards (`custom_sim.py`) |

Die Simulatoren bilden die Hersteller-Dokumentation nach. Sie beweisen, dass die Erkennungs- und
Abfragelogik das dokumentierte Verhalten richtig auswertet, nicht aber, dass jedes reale Gerät sich
genau so verhält.

## Ergebnisse lesen

- **Konsole:** Jede Stufe gibt die Tests mit ✔/✖ und Laufzeit aus, am Ende eine Zusammenfassung:

  ```
  unit   OK
  api    OK
  proto  OK
  sim    OK
  ui     OK
  docs   OK
  ```

- **`test-results/zusammenfassung.txt`:** dieselbe Zusammenfassung als Datei (OK, FEHLER oder
  ÜBERSPRUNGEN mit Grund).
- **`test-results/<stufe>.xml`:** JUnit-Bericht je Stufe, lesbar von CI-Systemen und IDEs.
- **Übersprungene Tests** nennen ihren Grund (z. B. „Testziele laufen nicht“). Im Modus `all` gibt es
  keine Übersprünge.
- Der Exit-Code von `test/run.sh` ist 0 nur, wenn keine Stufe fehlgeschlagen ist.

## Continuous Integration

[`.github/workflows/tests.yml`](../../.github/workflows/tests.yml) führt die Tests bei jedem Push auf
`master`, bei Pull Requests und von Hand („Run workflow“) aus:

| Job | Inhalt |
|---|---|
| `build` | baut die App einmal und gibt das Binary an die anderen Jobs weiter |
| `unit-docs` | `test/run.sh unit docs` |
| `api` | `test/run.sh api` |
| `proto` | `test/run.sh proto` mit Docker, streng (fehlende Ziele = Fehler) |
| `sim` | `sudo -E test/run.sh sim`, streng |
| `ui` | Playwright mit Chromium, `test/run.sh ui` |

Jeder Job lädt `test-results/` als Artefakt hoch, auch bei Fehlern.

## Fehlersuche

| Problem | Lösung |
|---|---|
| `App-Binary fehlt` | `cargo build --locked` ausführen oder `AVPILOT_BIN` setzen |
| Proto-Tests übersprungen | Docker läuft nicht oder Image-Build fehlgeschlagen: `docker compose -f test/targets/docker-compose.yml up --build` direkt aufrufen und Meldung lesen |
| `toomanyrequests` beim Image-Build | Docker Hub drosselt: `AVTEST_BASE_IMAGE=mcr.microsoft.com/mirror/docker/library/ubuntu:24.04` |
| Sim-Tests übersprungen | als root bzw. mit `sudo -E` starten; Reste eines abgebrochenen Laufs mit `sudo test/simulators/sim-net.sh down` entfernen |
| UI-Tests übersprungen | `cd test && npm ci && npx playwright install --with-deps chromium` |
| `docs` meldet fehlende IDs | neuer Test ohne Katalogeintrag oder umgekehrt, siehe nächster Abschnitt |
| Was hat die App gemacht? | `AVTEST_VERBOSE=1` zeigt ihre Ausgabe, `AVTEST_KEEP_DATA=1` behält Datenverzeichnis und Logs |
| Hinter einem Proxy | die App-Instanzen laufen bewusst ohne `HTTP(S)_PROXY`; Container-Builds brauchen ggf. eigene Proxy-Einstellungen |

## Einen neuen Test hinzufügen

1. **Stufe wählen:** Reicht die App allein → `test/integration/`. Braucht es einen Server oder
   Empfänger → `test/protocols/` (Container-Ziel in `test/targets/` ergänzen). Braucht es ein
   simuliertes Gerät → `test/simulators/`. Geht es um die Oberfläche → `test/ui/`.
2. **ID vergeben:** nächste freie Nummer im Bereich, z. B. `API-DEV-17`. Neuer Bereich: kurzes Kürzel in
   Großbuchstaben.
3. **Test schreiben**, der Name beginnt mit der ID:

   ```js
   import { test, before, after } from "node:test";
   import assert from "node:assert/strict";
   import { startApp, setupAdmin } from "../lib/harness.mjs";

   let app, admin;
   before(async () => { app = await startApp(); admin = await setupAdmin(app); });
   after(async () => app && (await app.stop()));

   test("API-DEV-17 Gerät umbenennen", async () => {
     const r = await admin.put("/api/devices/…", { name: "Neu" });
     assert.equal(r.status, 200);
   });
   ```

4. **Katalog ergänzen:** eine Zeile in [testkatalog.md](testkatalog.md) im passenden Abschnitt mit
   *Was*, *Ablauf* und *erwartetem Ergebnis*.
5. **Neuer Rust-Unit-Test?** Beschreibung in `test/tools/unit-beschreibungen.json` eintragen
   (Schlüssel = voller Testpfad wie `snmp::tests::parse_trap`) und
   `node test/tools/catalog.mjs --write-unit` ausführen; das erneuert [unit-tests.md](unit-tests.md).
6. **Prüfen:** `test/run.sh docs` muss „Testkatalog vollständig“ melden, dann die betroffene Stufe
   laufen lassen.

Regeln: Tests sind unabhängig voneinander (keine Reihenfolge zwischen Dateien), räumen auf, was sie
anlegen, nutzen keine festen Ports außer den Container-Adressen und brauchen kein Internet.

## Was nicht automatisiert ist

Ehrlich aufgelistet, was die Tests **nicht** abdecken, damit grüne Tests nicht mehr versprechen, als sie
prüfen:

| Bereich | Warum nicht | Wie stattdessen |
|---|---|---|
| Echte AV-, Licht- und Steuerungsgeräte | keine Hardware in der Testumgebung | Simulatoren nach Hersteller-Doku; Abnahme an echten Geräten vor Ort |
| NETGEAR Align Controller (6 NICs, `.app`-Installation) | keine Hardware | `.app` manuell auf dem Controller installieren und prüfen |
| LDAP/Active Directory | kein Verzeichnisdienst im Testaufbau | manuell gegen ein Test-AD |
| Eingebauter SFTP-Server (Port 2222) | kein SFTP-Client im Testgerüst | manuell mit `sftp -P 2222` |
| Windows-RDP mit NLA | nur xrdp im Container | manuell gegen einen Windows-Rechner |
| Last, 24/7-Dauerbetrieb, Speicherverhalten über Tage | sprengt die Laufzeit eines Testlaufs | Langzeitbetrieb auf einem Testsystem beobachten (`/healthz`, Monitoring-DB) |
| Optik/Layout der Oberfläche | Browser-Tests prüfen Funktion, nicht Aussehen | Sichtprüfung, Screenshots in `scripts/doku-screenshots` |
| Echte Mail-/Webhook-/SIEM-Dienste | Test-Empfänger statt externer Dienste | einmalig gegen den echten Dienst testen (Test-Knopf in der App) |
| `.app`-Build und Release | läuft nur auf dem Build-Rechner | `build-app.sh` + Prüfsummen-Workflow |

Die ältere, manuelle E2E-Umgebung in [`test/README.md`](../../test/README.md) bleibt für Sichtprüfungen
von Terminal, VNC und RDP bestehen.

## Befunde aus dem Aufbau der Tests

Beim Schreiben der Tests sind folgende Punkte aufgefallen. Die Tests prüfen das **heutige** Verhalten;
ändert es sich, muss der jeweilige Test angepasst werden.

1. **Audit-Log nach Pseudonymisierung:** Beim Anlegen eines Benutzers steht sein Name zusätzlich im
   Detailtext des Audit-Eintrags (`user.create`). Die Pseudonymisierung beim Löschen ersetzt nur das
   Feld `user` und entfernt die IP, der Name im Detailtext bleibt erhalten (DSGVO-relevant).
2. **401 statt 403:** Angemeldete Nicht-Admins bekommen auf Admin-Endpunkte `401 not_authorized`
   statt `403`. Funktional sicher, aber für API-Clients missverständlich (401 heißt sonst „nicht
   angemeldet“).
3. **Knöpfe für Nicht-Admins:** „Discovery“ und „Firmware“ sind für Nicht-Admins sichtbar, obwohl der
   Server die Aktionen ablehnt. Kein Sicherheitsproblem, aber verwirrend.
4. **Lange Namen eigener Standards** werden still auf 32 Zeichen gekürzt statt abgelehnt.
