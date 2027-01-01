# AGENTS.md – AV Pilot

## Projekt
Webbasierter SSH/Telnet/RDP/VNC-Verbindungsmanager mit Firmware-Verteilung (TFTP/SFTP)
in Rust (GPL-3.0).
Repo: https://github.com/Traxpoint/av-pilot Deployment als Docker-Image (ghcr.io/traxpoint/av-pilot, seit v1.61.0,
Workflow container.yml) / .app-Datei (gzip-komprimierter `docker save`-Tarball, nur für Docker-Hosts: der
NETGEAR Align Controller (GB406) nimmt nur vom Align AppHub erzeugte Pakete an); seit v1.60 zusätzlich
als Linux-Pakete (.deb/.rpm/tar.gz) – siehe „Linux-Pakete“ unten. Windows/macOS: bewusst KEINE Pakete
(Entscheidung des Inhabers 2026-12-14: unsigniert, nicht auf echten Geräten getestet); dort Docker.
Ausnahme nur clientseitig: der kleine Player-Helfer für „Streams ansehen“ (packaging/player-helper/, Skripte, kein Binary).

## Stack
- Rust (Edition 2021): axum 0.8 (HTTP+WS), ssh2 0.9 (libssh2), ssh-key 0.7 (Zufall über `crate::rng`: `OsRng.fill_bytes`, `crypto_rng()` – rand_core 0.10 hat kein OsRng mehr),
  IronRDP (ironrdp-connector/-session/-async/-tls/-input/-pdu/-graphics) für RDP,
  eigene RFB-Implementierung (VNC) mit des-Crate, jpeg-encoder, tokio, serde,
  hmac/sha1/sha2 (Login), include_dir (bettet `static/` zur Compile-Zeit ein),
  russh 0.67 + russh-sftp 4.0 (SFTP-Server), IronRDP mit ironrdp-connector 0.13 (0.14/ironrdp-pdu 0.12 bricht die Lizenzphase mit xrdp 0.9: „RSA public key modulus is shorter than 512 bits“, PROTO-RDP-01 – vorerst nicht anheben) (picky rc.31, rsa 0.10.0;
  `.cargo/audit.toml` ohne Ausnahmen seit v1.70.0), rustls mit ring-Provider (`#[allow(deprecated)]`), aes-gcm (Tresor), ldap3, axum-server 0.9 (Rustls).
- Frontend: Vanilla-JS in `static/` (i18n.js, app.js, desktop.js, style.css,
  index.html), xterm.js 6 (+ addon-fit/-search) + qrcode-generator 2 vendored in `static/vendor/` (MIT, aus den npm-Paketen, ohne Source-Maps),
  Lucide-Icons (ISC) eingebettet in `static/icons.js` (icon()/iconEl()/inlineIcon(),
  statisch per data-icon; keine Emojis als UI-Icons verwenden),
  Icon: static/icon.svg (+ PNGs).
- Persistenz: JSON in `$DATA_DIR` (Standard `./data`, im Container `/data`, .deb/.rpm: `/var/lib/av-pilot`):
  `store.json` (Verbindungen, Gruppen, Snippets) + `manuals.db` + `manuals/` (Handbücher) + `keys/` + `known_hosts` (TOFU)
  + `archives/` + `backups/` (Komplett-Sicherungen, backup.rs) + `app-version.json` + `app-settings.json` (Admin-Menü Einstellungen) + `auth.json` (Login/LDAP/OIDC, 0600) + `vaults/` (Tresore,
  `_team.key`) + `firmware/` + `audit.jsonl` + `tls/` + `ca/` (eigene CA) + `sshca/` (SSH-CA) + `ssh_host_ed25519`.
  Periodisch erfasste Daten (Geräteabfragen, Traps) in SQLite `monitoring.db`
  (rusqlite „bundled“, WAL) – siehe `monitoring.rs`.

## Auth & i18n
- `auth.rs`: Mehrbenutzer: users[] + groups[] (Admin-Flag) + sessions + ldap
  (LdapConfig) + oidc (OidcConfig) in auth.json. Login ist Pflicht: ohne Benutzer
  wird admin/password angelegt (erzwungener Wechsel). Pro Benutzer
  Passwort und/oder TOTP (beides = 2FA, nur TOTP = Passwort-Alternative),
  ldap-Flag für LDAP-Benutzer (kein lokales Passwort). PBKDF2-HMAC-SHA256 (600k),
  TOTP RFC 6238. Sessions: Schlüssel in auth.json = session_key(token) ("sha256:<hex>", nie Klartext), Leerlauf SESSION_IDLE_HOURS (8) + Höchstdauer SESSION_MAX_DAYS (7), Passwortwechsel beendet andere Sessions (end_other_sessions). Tresor-KDF eigene Runden vault::KDF_ITER (600k, "iter" in der Tresordatei, Altdateien 100k → Umschlüsselung beim Login via vault_key_upgraded). Tresor-Dateiname vault_stem (eindeutig, "_u_<hex>" für Sondernamen; Team-Tresor nur über team_*). Migration aus Altformat + AVPILOT_TOKEN (Fallback SSHPILOT_TOKEN).
  Login-Bremse (10 Fehler → 60 s, login_fails in-memory).
  Erzwungener Passwortwechsel: User.must_change_password (Standard-Admin; beim
  Laden auch jeder lokale Benutzer mit Passwort "password"). auth_middleware
  antwortet dann 403 {"error":"password_change_required"} außer für
  allowed_while_password_change_required() (status/login/logout/password/prefs);
  Frontend zeigt #modal-pwchange. change_own_password setzt das Flag zurück.
  WICHTIG: async-Pfade dürfen KEINE std-Lock-Guards über Awaits halten
  (Guards garantiert vor await droppen, siehe login_inner/FirstStep);
  ldap3-Futures sind !Send → in spawn_blocking + current_thread-Runtime.
  Validierung atomar auf Klon (last_admin/self_lockout/no_auth_factor_left).
  Admin-Endpunkte: /api/users, /api/user-groups, /api/ldap/* (require_admin).
- Rechte: `allowed_groups` an Connection (leer=alle). Alle verbindungsbezogenen
  Endpunkte nutzen `visible_conn()` (404 statt 403). get_state filtert
  Verbindungen+Ordner pro Benutzer; Nicht-Admins können allowed_groups nicht ändern.
- TLS (main.rs): axum-server 0.9, tls_server() = RustlsAcceptor mit innerem
  https_redirect::RedirectAcceptor (peek erstes Byte: 0x16 → TLS, sonst 301 auf
  https://, HTTPS_REDIRECT=off schaltet ab); TLS_MODE=https (Default, PORT),
  both (HTTP auf PORT + HTTPS auf TLS_PORT=8443), off. Selbstsigniert via rcgen
  in data/tls/ (einmalig). Eigenes Zertifikat via TLS_CERT/TLS_KEY (PEM).
  WS läuft als WSS über denselben Server. Produktiv: Browser-Warnung beachten.
- Dateien (`fsutil.rs`): `atomic_write` (tmp 0600, fsync, rename) für alle Konfigurationsdateien; `load_json` sichert kaputte Dateien als `*.defekt-<Zeit>` und nutzt `*.bak`, nie still leere Daten.
- Tresor (`vault.rs`): data/vaults/<user>.json, AES-256-GCM (AAD=conn_id),
  Schlüssel = PBKDF2(Passwort, Salz) NUR im RAM (auth.vault_keys: token→key).
  Connection.owner = Ersteller; Zugangsdaten NUR via conn_secrets()/fill_secrets()
  auflösen (niemals direkt aus dem Store lesen!). store.json enthält keine
  Vault-Geheimnisse. unlock: /api/auth/unlock; Re-Encrypt bei Passwortwechsel;
  Vernichten bei Admin-Reset/Benutzer-Löschung. Bearbeiten/Löschen einer
  Verbindung nur durch Besitzer oder Admin (require_owner_or_admin → not_owner).
  Forwards: Autostart beim Boot nur für Legacy (owner=None); Benutzer-Forwards
  starten bei Login/Unlock (autostart_for_user), stoppen bei Logout.
- Client-IP: api::client_ip wertet X-Forwarded-For/X-Real-IP NUR aus, wenn der
  Peer in TRUSTED_PROXIES steht (rechtester nicht vertrauenswürdiger Eintrag).
  Body-Limit global 1 MB, 512 MB nur an SFTP-/Firmware-Upload (MethodRouter-Layer).
- OIDC: Zuordnung NUR über User.oidc_subject ("<issuer>|<sub>"), nie über den
  Namen; lokale/LDAP-Konten werden nie übernommen, gesperrte nie reaktiviert.
- SFTP-Server: Passwort-Login über auth.verify_sftp_password (Login-Bremse,
  kein TOTP-/Standardpasswort-Konto), Publickey nur eigene Schlüssel,
  Firmware-Sichtbarkeit wie in der Web-UI (api::firmware_visible).
- LDAP: Bind als Benutzer (bind_dn_template), dann memberOf-Suche
  (service_dn falls nötig – osixia-ACLs!), Auto-Provision + Mapping bei jedem Login.
- i18n: nur Frontend (static/i18n.js). Sprache = localStorage avpilot_lang (feste Sprache des Benutzers),
  sonst navigator.language-Präfix, wenn I18N_STRINGS ihn kennt (de/en/fr/it/pl/es/cs/da/sv/fi/nl), sonst Englisch.
  I18N_LANGS = [Code, Eigenname, Locale]; uiLocale() liefert die Locale für Datum/Zahlen. it/pl/es/cs/da/sv/fi
  seit v1.66.0 (nl seit v1.67.0) inkl. F1-Hilfe und Hilfe-Bildern (static/help/<lang>/); fehlende Schlüssel fallen auf en zurück.
  Persönliche Einstellungen (seit v1.63): User.ui (UiPrefs
  lang/theme, auth.rs UI_LANGS/UI_THEMES) in auth.json, PUT /api/auth/prefs (eigene, auch bei ausstehendem
  Passwortwechsel), /api/auth/status liefert ui_lang/ui_theme; refreshAuthStatus → applyAccountPrefs (Farbschema
  sofort, Sprache per Neuladen nur ohne offene Tabs), Theme.set(mode, save) speichert am Konto. UI: Hilfe → Reiter
  „Persönlich“ (#help-prefs, buildPrefs), F1-Anleitung „prefs“, Bilder scripts/doku-screenshots/o_prefs.js <lang>. Backend-Fehlermeldungen bleiben im Code Deutsch;
  Fehlercodes (login.err.*/err.*) werden im Frontend lokalisiert, alle übrigen Server-Texte (error/message, Terminal-/RDP-/VNC-
  Statuszeilen) übersetzt static/srvmsg.js (srvText/srvTermBytes), erzeugt von scripts/i18n/server-messages.py aus
  scripts/i18n/server-messages.<lang>.json (Schlüssel = deutsches Original, Platzhalter {} gleich lassen). Neue Server-Meldung =
  Eintrag in allen zehn Sprachdateien + Skript laufen lassen; `--check` (test/run.sh docs) meldet Lücken.
  Zahlen, Größen (Basis 1024, KiB/MiB/GiB), Prozent und Dauern immer über static/fmt.js (numFmt/pctFmt/bytesFmt/durFmt/
  uptimeFmt/metricFmt) – gleiche Schreibweise in App, Statusanzeige und Einzelfenster.
- Systemzustand (seit v1.92.0): jede Prüfung in health.rs/ca.rs/peer.rs hat neben dem deutschen `detail`
  (Mails, Protokoll) `parts` = [{code, vars}]; Oberfläche zeigt sie mit `hcText(c)` (i18n.js) als `hc.<code>`.
  Neue Prüfung/neuer Text = Kennung + `hc.<code>` in allen elf Sprachen (Test API-I18N-02 prüft das).
- Texte der Geräteerkennung (seit v1.92.3): Nachweise (`Evidence.source`), Varianten (`Variant.label/source`) und
  Herstellerdaten (`Platform.detail`) bleiben deutsch im Server; app.js zeigt sie mit `srvText()`. Neuer deutscher
  Text in av.rs/avvar.rs/avmore.rs/platforms.rs = Eintrag in scripts/i18n/server-messages.<lang>.json (alle 10 Dateien),
  dann `python3 scripts/i18n/server-messages.py` (Test API-I18N-05 prüft Beispiele).
- Neue UI-Texte: Schlüssel in allen elf Sprachen in i18n.js pflegen,
  statische Texte via data-i18n / data-i18n-ph / data-i18n-title.
- Sidebar (app.js `Sidebar`): Breite (Splitter), ausblendbar (panel-left/
  chevrons-left), rechts andockbar (arrow-left-right); Persistenz in localStorage
  (avpilot_sidebar_width/_hidden/_right). Filter-Input #sidebar-filter (/).
- Hilfe-Modal: 17 Abschnitte help.s1..s17 (title+html) in i18n.js, Anzahl in
  app.js HELP_SECTIONS; Platzhalter [i:icon-name] im HTML → Lucide-Icon. Bei neuen
  Funktionen Hilfe (alle elf Sprachen) und die Doku mitpflegen: README.md/README.en.md (Überblick,
  Schnellstart), Anleitungen mit Bildern in docs/anleitungen (de), Nachschlage-Teile in
  docs/referenz (de) und docs/en (en, Anleitungen in docs/en/guides); Bilder in docs/bilder
  per scripts/doku-screenshots; F1 öffnet/schließt (in desktop.js NICHT abfangen!), Escape
  schließt (zuerst die Bild-Lightbox).
- Hilfe-Reiter „Anleitungen“ (erster Reiter): app.js HELP_GUIDES (id, icon, admin, steps =
  Bildnamen) + HELP_FLOW, Texte help.g.<id>.title/desc/s<n>.t/s<n> und help.flow.* in
  i18n.js (alle elf Sprachen). Bilder pro Sprache in static/help/<lang>/<name>.png (1200 px,
  256 Farben), erzeugt mit scripts/doku-screenshots/c_help.js <lang> und login_help.js
  <lang>. Neuer Schritt = Bild + Texte in allen elf Sprachen (Skripte nehmen jede Sprache aus
  lib.js LOCALES; Bildtexte für it/pl/es/cs/da/sv/fi/nl in scripts/doku-screenshots/bildtexte.json; Hilfe-Bild fehlt → <img> lädt en).
  Anleitungen 12–17 (envbase, peer, h247, access, servers, storage) erklären die Umgebungsvariablen
  für Admins (seit v1.59 Hinweis auf Anleitung „appcfg“/27: alles im Admin-Menü Einstellungen); Bilder per f_env.js (Schaubilder) und g_env.js (Systemzustand). Neue Umgebungsvariable =
  appcfg::CATALOG + acfg.v.<KEY> (de/en/fr) + app.json + docs/referenz/konfiguration.md + docs/en/configuration.md + passende Anleitung (F1 de/en/fr,
  docs/anleitungen, docs/en/guides) ergänzen.
- Tastatur (app.js setupGlobalKeys/setupSidebarKeys): Alt+N/G, Alt+1..9,
  Strg+Bild↑/↓, /, Esc, ↑/↓+Enter/Strg+E/Entf in der Sidebar.
  In Desktop-Tabs gehen Tasten an den Remote-Host (capture+stopPropagation).
- DnD Benutzer→Gruppe: .user-row (draggable, grip-vertical-Griff) → .group-row (drop);
  während dragstart hat #dnd-groups-panel Klasse dnd-active (Drop-Zonen-Styling
  mit data-drop-label). Anlegen-Dialog: #modal-user (#btn-new-user Topbar, Admin).
  Karten (seit v1.51.1): .ucard mit .ucard-head (Name/Abzeichen + Löschen rechts), Status, .ucard-groups
  (Chips umbrechend), .ucard-actions; Spalten stapeln per @container unter 560 px. Multi-Exec-Auswahl:
  #multi-conn-list.dev-pick (Gruppen nach Verbindungsgruppe, Filter #multi-filter, updateMultiCount()).
- Fenster „Geräte & Überwachung“ (seit v1.47): NICHT modal, `#win-devices.app-window` (z-index 60, Modals 100) mit
  makeAppWindow() in app.js (Titelleiste ziehen, .win-rs-Griffe an Rändern/Ecken, minimieren → #win-taskbar,
  maximieren/Doppelklick, schließen; localStorage avpilot_win_devices/_tab; unter 760 px immer maximiert).
  Reiter Geräte (#dev-pane-devices) und Discovery (#dev-pane-disc, nur Admins); openDevicesModal(tab),
  openDiscoveryModal() = Reiter Discovery, minimizeDevicesWindow() beim Öffnen einer Verbindung. Escape
  schließt das Fenster, wenn es den Fokus hat und kein Dialog offen ist (seit v1.90, closeTopModal). Jeder Dialog
  (.modal) bekommt beim Start oben rechts ein X (.modal-x, data-close), außer Anmeldung/Passwortwechsel/Assistent. devLiveRefresh() alle 15 s: nur Baum + #dev-head-status (Formulare bleiben).
  desktop.js leitet Tasten aus .app-window/.modal-backdrop nicht an RDP/VNC weiter.
- Geräteansicht im Hauptfenster (seit v1.48): Tab-Typ „dev“ (addTab, entry.devId/reload, je Gerät einmal), openDeviceView(d)/
  renderDeviceView() in app.js; öffnet über den Aktivitäts-Knopf/Strg+I der Seitenleisten-Zeile (Klick verbindet weiter, nur
  sideDevAction-Fallback „view“). Lädt GET /api/devices/{id} (devices::get_device), /availability (MonitorDb::availability →
  compute_availability: Ausfälle aus Rohwerten minutengenau, aus Stundenwerten stundengenau/approx, Kennzahlen 1/7/30/90 Tage,
  MTTR/MTBF, max. 200 Ausfälle) und /history?hours=24|720; Messwerte über devMetricsBlock(d). Refresh 30 s nur bei sichtbarem Tab.
  Bilder: scripts/doku-screenshots/h_devview.js <lang> (Demo „Leitstelle“). Fenster Geräte & Überwachung bleibt unverändert.
- Inventarliste nach Gruppen (seit v1.80): DEV.view „inventory“ im Fenster Geräte & Überwachung (#btn-dev-inventory, alle
  Angemeldeten), rein im Frontend aus GET /api/devices: renderInventoryView/drawInventory (INV: group, depth full|top, q),
  invGroups() (Gruppenpfad bzw. oberste Ebene, „Ohne Gruppe“ zuletzt), Spalten INV_COLS (localStorage avpilot_inv_cols),
  CSV exportInventoryCsv (BOM, „;“, CRLF, invCsvField mit Formel-Schutz), Drucken printInventory → #inv-print +
  body.printing-inv (@media print in style.css; PDF immer A4 hoch, Ränder links 2 cm/rechts 1,5 cm; Deckblatt, Übersicht + Verzeichnis A–Z
  vorn, dann Gruppenabschnitte; Logo/Titel/Datum/Seitenzahl als @page-Randboxen im Stil #inv-print-page, :first = Deckblatt ohne). Bilder: scripts/doku-screenshots/s_inventory.js <lang>. Test: UI-36.
- Einrichtungsassistent (seit v1.82): src/setup.rs, GET/PUT /api/setup (nur Admin-Gruppen, nicht open access). Fortschritt in
  DATA_DIR/setup-wizard.json (dismissed, done nur für MANUAL-Schritte, backup_exported_at über note_backup_exported aus backup.rs
  download/copy, finished_*). Status je Schritt live aus Facts (evaluate: ok/partial/open/info). Frontend: SETUP-Block in app.js
  (maybeAutoSetup nach loadState, openSetupWizard, #modal-setup, #setup-bar beim Sprung in Dialoge), Eintrag in ACFG_MORE.
  Texte setup.* in allen 11 Sprachen; F1-Anleitung „setup“; Bilder scripts/doku-screenshots/t_setup.js <lang>.
- Status-Punkte (devDotCls/devStatusText): up grün, down rot, unknown grau, .stale = nur Ring (älter als
  3 × check_interval, min. 180 s). Backend: devices::is_monitored() (SNMP, TCP-Port, Hersteller-API);
  nicht überwachte Geräte prüft der Poller per reach_check() (TCP auf Zugangsport, services, 80/443/22/23;
  Connection refused = erreichbar) alle check_interval() ≤ REACH_INTERVAL 60 s → status.reach_ok,
  KEINE alerts::process/Mails, App-Log nur Info.
- Alarm-Zeichen je Gerät (seit v1.91): GET /api/devices und /api/devices/{id} liefern `alarm` {level crit|warn|ack|"", crit,
  warn, unacked} aus MonitorDb::open_alarms_by_device (alerts::AlarmSum: ack = alle offenen Alarme quittiert). Frontend
  devAlarm/devAlarmMark/devAlarmText (.alarm-mark crit/warn/ack, Farbe --ack) NEBEN dem Status-Punkt (Punkt = nur Erreichbarkeit).
  Statusanzeige: statusboard::dev_level (crit bei unquittiertem kritischem Alarm oder down ohne quittierten down-Alarm, warn,
  ack, ok) → Gerät `level`, Schnittstellen/Gesamt aus den Gerätestufen; Widgets groups/standards liefern `level`/`acked`.
  POST /api/alerts/{id}/ack prüft das Gerät danach sofort (devices::recheck_after_ack, claim_poll, max. 30 s) → `rechecked`.
- Browser-Kompat: nur Standards ES2020+; Fullscreen mit WebKit-Fallback;
  Clipboard mit Prompt-Fallback; keine polyfill-pflichtigen APIs.

## Module
- `desktop.rs`: gemeinsames Kachel-Protokoll (Binär-Frame: [u16 x][u16 y][u16 w][u16 h][u8 fmt]
  + JPEG; JSON für resize/status/clipboard), Eingabe-Modell, DirtyRegion, JPEG-Encoding.
- `rdp.rs`: RDP als Tokio-Task (ironrdp-async + eigene TokioStream-Wrapper für
  FramedRead/FramedWrite/StreamWrapper). NLA/CredSSP+TLS, Fast-Path-Input.
- `vnc.rs`: VNC in eigenem Thread. WICHTIG: read-Timeout nur beim Warten auf
  Nachrichten-Typ (5 ms); während einer Nachricht 10 s – sonst verwirft read_exact
  Teil-Nachrichten (Stream-Desync!).
- `terminal.rs`/`telnet.rs`: WS ↔ SSH-PTY bzw. Telnet (IAC-Filter, Expect-Login).
- `ssh_client.rs`: tcp_connect (bind_device = SO_BINDTODEVICE), Bastion/ProxyJump, TOFU.
- `oidc.rs`: Authorization Code + PKCE, JWKS; Callback /api/auth/oidc/callback leitet auf `/#oidc=<Einmal-Code>` weiter (kein Inline-Skript wegen CSP), Frontend tauscht ihn über POST /api/auth/oidc/exchange.
- `applog.rs`: App-Log (Logging, nur Admins) in data/logs/app-YYYY-MM-DD-NNN.jsonl (Teile à 16 MB),
  Einträge {ts ms, lvl, cat, ev, msg, user, ip, src}; globale Instanz (applog::init in main), Schreiben
  über Thread + sync_channel (record()/app() blockieren nie). Quellen: audit::log → from_audit (jedes
  Audit-Ereignis), tracing-Layer TracingLayer (App ab info, Bibliotheken ab warn), gezielte Ereignisse
  (session.end/fail, device.state, trap.*, discovery.scan). Grenzen max. 30 Tage / 1024 MB (Settings in
  logs/settings.json, LOG_*-Env als Startwerte), Wartung stündlich + bei Wachstum; Archiv gzip nach
  <Ziel>/av-pilot-logs/, Ziele NUR aus LOG_ARCHIVE_DIRS (Standard /archive). API /api/logs* (require_admin).
  Keine Geheimnisse übergeben! Pseudonymisierung bei Benutzer-Löschung, Einträge im Benutzer-Export.
  UI Speicher & Archiv (seit v1.51.2): Tabelle .log-files (Zeile klickbar → .sel, kein Alle-Kästchen), Aktionszeile
  .log-arch-acts mit einheitlicher Höhe 34 px.
- `audit.rs`/`siem.rs`: audit.jsonl (Rotation 5 MB, Retention, Pseudonymisierung),
  Export Syslog/Webhook. `discovery.rs`: Scan (max. 1024 Adressen, nur Admins, optional an eine Schnittstelle gebunden).
  `snmp.rs`: eigener SNMP-Client v1/v2c/v3 (BER, USM mit HMAC-MD5/SHA-1/SHA-2, DES/AES-128,
  RFC-3414-Testvektoren) + Trap-/Inform-Parser; Debug-Ausgaben verbergen Geheimnisse.
  Interop-Test gegen net-snmp: `SNMP_IT_ADDR=127.0.0.1:16161 cargo test interop -- --ignored`.
  `av.rs`: AV-Klassifizierung (AvStandard: NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB,
  Q-SYS, AirPlay; Licht: sACN, Art-Net, RDM/RDMnet, OSC, KiNET, MA-Net, PSN, MVR-xchange – is_lighting() → Gerätetyp
  „lighting“) aus mDNS/DNS-SD, SAP/SDP, QDP, Ports, MAC-OUI, sysDescr; passive_probe(iface, dur, av, light)
  läuft parallel zum TCP-Scan; Licht: sACN-Mithören (UDP 5568, Universen 1–16 + Discovery 64214, max. 20
  Gruppen/Socket) und ArtPoll (UDP 6454, Ziele aus artpoll_targets(): Broadcast der gescannten lokalen
  Netze der gewählten Schnittstelle, sonst Unicast; eigene IPs werden ignoriert). Test ohne Hardware:
  scripts/doku-screenshots/light_sim.py in einem Netz-Namespace (siehe README dort); Hersteller-Plattformen (`platforms.rs`, seit v1.41): AvStandard crestron/amx/matrox/lightware (is_platform()),
  PlatformInfo (Modell, Firmware, Rolle encoder|decoder|codec|switcher|recorder|control) in Device.platform; Discovery-Option
  `platforms`: Crestron-Autodiscovery UDP 41794 + AMX-Beacons UDP 9131 in passive_probe(…, plat), active_probe() fragt LW3
  (TCP 6107), SVSI getStatus (TCP 50002) und prüft 41794/41796/1319 (≤256 Ziele alle, sonst nur gemeldete Hosts); Überwachung
  platforms::poll() bei MonitorSettings.vendor_api (None = an) → DeviceStatus.api_ok, Metrik api_down, LW3-Temperatur;
  Rolle control → Gerätetyp „control“. Neue Alarm-Vorlagen ergänzt alerts::add_new_templates() einmalig (known_templates).
  Test ohne Hardware: scripts/doku-screenshots/platform_sim.py (README dort). Weitere Standards (`avmore.rs`, seit v1.78): AvStandard
  aes70/ptp/st2022/jpegxs/srt/onvif/pjlink/visca/googlecast/ssdp/lldp/psn/rtpmidi/emberplus/mvr/knx; Discovery-Option `more`: multicast_probe()
  (PTP 319/320 + PSN mithören, WS-Discovery/SSDP/KNX/PJLink-%2SRCH senden, UPnP-Beschreibung nur vom antwortenden Host), active_probe()
  (PJLink TCP 4352, VISCA UDP 52381, Ember+ S101 TCP 9000; ≤256 Ziele alle, sonst gemeldete Hosts), lldp_neighbors() (LLDP-MIB per SNMP);
  Ergebnis MoreFinding (evidence, lines → Host-JSON `more`, info → in `platform` gemischt, PlatformInfo ohne Plattform). AES70/Google Cast/
  RTP-MIDI/MVR über MDNS_SERVICES, ST 2022/JPEG XS über sdp_hints/nmos_ipmx_hints. Frontend GENERIC_KEYS (ssdp, lldp) haken nicht automatisch an.
  SVSI: svsi_model_from_serial, parse_svsi_xml (N3510), parse_svsi_discovery (UDP 50019, in passive_probe bei plat), query_svsi_retry in poll().
  Test ohne Hardware: scripts/doku-screenshots/more_sim.py (Netz 10.81.0.0/24 an xh0, sim-net.sh), SIM-MORE-01..08. Versionen/Varianten (`avvar.rs`, seit v1.81): Variant {standard,label,source} an Host-JSON `variants` und
  Device.variants (DeviceInput.variants ersetzt je Standard); Quellen from_text (NDI|HX/5/6/Bridge, Milan, RDMnet, 2110-xx, Art-Net 4,
  PJLink Class), from_sdp (2110-Teile), from_mdns (Dante-TXT, NMOS api_ver/Rolle, DDM), nmos_controls/nmos_apis/nmos_versions (IS-04-Node-API,
  höchste Version statt fest v1.3), probe_ndi (TCP 5959/5990 nur bei NDI-Hosts), ArtNode.rev (Status2/3), avmore: ptp_profile (Domain/
  Intervalle, „vermutet“), ONVIF-Profile aus Scopes, PJLink CLSS/%2SRCH, knx_variants (Dienstfamilien-DIB). finish() leitet ab (Dante+AES67,
  AVB ohne Milan, RDM über Art-Net) und behält nur erkannte Standards. Frontend avBadges(keys, ev, compact, variants) → .av-var.
  Demo: DeviceSpec.variants [[std,label]]. Test: variant_sim.py (10.82.0.0/24 an vh2), SIM-VAR-01..07. IPMX: probe_nmos_ipmx() fragt die IS-04-Node-API v1.3
  (Port aus mDNS-SRV _nmos-node._tcp) nach senders/receivers/self ab. Eigene AV-Standards (`customstd.rs`, seit v1.42): AvStandard::Custom(CustomId)
  (Copy, max. 20 Zeichen, API-Schlüssel „c_<id>“, eigene Serialize/Deserialize in av.rs), Liste in GlobalSettings.custom_standards,
  Registry per customstd::install() (Devices::load, set_custom_standards, apply_remote). Merkmale werden zentral eingespeist:
  text_hints → Stichwörter, snmp_hints → sysObjectID, mdns_service_types()/mdns_standards() → mDNS, customstd::port_matches/
  oui_matches/http_probe in discovery_scan; standards_of() filtert über customstd::accepted() (existiert, aktiv, Modus „alle“).
  KEINE Regex (ReDoS), Grenzen in customstd (MAX_*); Quelltexte der Hinweise bestimmen die Merkmalsart (cat_of: „TCP “, „mDNS “,
  „MAC-OUI “, „sysObjectID “, „HTTP“, sonst Stichwort). API /api/av/custom* (GET Viewer, Rest Admin). Test: custom_sim.py + e_custom.js. `devices.rs`: Geräte-Inventar data/devices/inventory.db (`inventory.rs`: SQLite, Diff-Speichern nur geänderter Geräte, last_seen gedrosselt 10 min, einmalige Migration devices.json → devices.json.migriert, unlesbare JSON nie überschreiben, unlesbare Zeilen nie löschen),
  Geheimnisse NUR über vault::device_secret_* (data/devices/secrets.json, Team-Schlüssel,
  AAD "device:<id>"), API liefert nur has_*-Flags; Poller (5-s-Takt, Intervall 15 s..24 h; effektiv per alerts::effective_interval: Gerät, sonst bei
  snmp.poll_inherit spezifischste Gruppe aus AlertSettings.group_intervals, sonst poll_default),
  Trap-Empfänger udp/1162 (SNMP_TRAP/_PORT/_LISTEN_ADDR), nur verifizierte Traps per Default,
  Ratenlimit, Informs nur für verifizierte Absender. Schreibende Endpunkte /api/devices*, /api/snmp/*, /api/monitoring* nur Admins; lesend (GET /api/devices, /api/devices/{id}/history, GET /api/snmp/traps) jeder Angemeldete via devices::require_viewer, für Nicht-Admins ohne has_*-Flags/SNMPv3-Benutzer/Login-Benutzer (redact_for_viewer); Frontend DEV.ro + makeReadOnly().
  `health.rs`: Selbstüberwachung (seit v1.38): `supervise(name, stale_after, make)` für Hintergrund-Tasks (Neustart nach
  Panic/Ende, `beat()`-Herzschlag), Panic-Hook → App-Log, `/healthz` (öffentlich, 503 bei fail; Details nur Loopback/Admin),
  `/api/health` (Admin), Selbst-Alarm-Mails, HEARTBEAT_URL/_INTERVAL/_MAIL_HOUR, Uhrprüfung (CLOCK_NTP_SERVER/SNTP,
  Zeitsprünge → `maintenance_should_skip`), `shutdown()` bei SIGTERM (App ist PID 1 im Image, kein tini). `sync.rs`: `lk()/rd()/wr()` statt
  `lock()/read()/write().unwrap()` – Sperren ohne Vergiftung, im neuen Code immer diese verwenden. Seit v1.83: In Debug-Builds
  (alle Tests) Panic bei erneutem Sperren derselben Sperre im selben Thread (std-RwLock verklemmt sonst, sobald ein Schreiber
  wartet). Nie bei gehaltener Sperre Funktionen rufen, die dieselbe Sperre nehmen (z. B. `settings()`, `get()` bei `devices.store.rd()`).
  `notify.rs` (seit v1.39): Warteschlange `outbox` in monitoring.db für Mail/Webhook/Syslog (notify::mail/event statt
  trapmail::send aus alerts/trapmail/health), Zusteller-Task mit Backoff 30 s…1 h bis retry_hours, GlobalSettings.notify,
  Webhook-URL im Tresor (`_webhook`), API /api/notify*. Größengrenze MONITORING_MAX_MB → MonitorDb::enforce_size.
  `peer.rs` (seit v1.40): Active-Active mit zweitem Knoten (PEER_URL/PEER_KEY/PEER_TRAPS): Heartbeat alle 30 s, Partner
  tot nach 90 s (Prüfung `peer`), `is_owner(key)` = FNV-1a % 2 über sortierte Knoten-IDs (data/peer-node.id) entscheidet,
  wer Alarm-/Trap-Mails verschickt, Ack-Weitergabe, Konfig-Abgleich (Lamport-Zähler cfg_rev/cfg_origin/cfg_base in
  inventory meta; Devices::save() → peer::bump, apply_remote() ohne bump), optional Trap-Relay. /api/peer/* ohne Sitzung
  (auth_middleware-Ausnahme), Handler prüfen HMAC-SHA256 selbst und signieren ihre Antworten (`signed()`, seit v1.49;
  `call()` verwirft unsignierte Antworten); Konfig AES-GCM-verschlüsselt. Abgleich angehalten (`sync_block_reason`) bei
  anderer Minor-Version oder wenn beide Knoten befüllt und nie abgeglichen sind (außer PEER_ADOPT=on); http:// nur mit
  PEER_ALLOW_HTTP=on; Partner mit hängender Zustellung (Beat.notify_problem) → `is_owner` liefert immer true.
  `monitoring.rs`: MonitorDb (Schreibverbindung hinter Mutex + seit v1.83 drei Leseverbindungen `read()` (WAL, `query_only`) für
  alle reinen Abfragen; Proben/Messwerte gepuffert, `flush()` im Sekundentakt (devices::spawn_db_flush) bzw. ab 500 Zeilen in einer
  Transaktion; Demo-Verlauf blockweise je 2000 Zeilen; Aufrufe aus async-Code per spawn_blocking), Tabellen samples/samples_hourly/traps/meta + metric_samples/metric_hourly/alerts (ALERT_RETENTION_DAYS), stündliche Wartung
  (Verdichtung ab meta.agg_until, Retention MONITORING_RAW_DAYS/_RETENTION_DAYS, TRAP_RETENTION_DAYS),
  Wartungs-Tab (/api/monitoring, POST /api/monitoring/maintain: maintain|vacuum|integrity|purge_history).
  Migration: altes devices/traps.jsonl wird beim Start übernommen und gelöscht.
  `metrics.rs`: SNMP-Messwerte je Gerät (collect(): HOST-RESOURCES, UCD-SNMP, ENTITY-SENSOR, LM-SENSORS,
  IF-MIB-HC-Zähler → Raten, POWER-ETHERNET, IGMP-STD, PTPBASE RFC 8173, NETGEAR BOXSERVICES, CISCO-*),
  CATALOG (Schlüssel, Einheit, Hysterese), DevState hält Zähler/Unterstützung je MIB-Gruppe (Retry 1 h).
  Interop-Test: `SNMP_IT_ADDR=127.0.0.1:16161 cargo test interop_collect -- --ignored`.
  `alerts.rs`: Schwellwert-Regeln (AlertRule, Scope Gerät > Gruppe > Standard > Typ > alle, je Metrik-Slot
  nur spezifischste Regeln), Vorlagen je Gerätetyp (templates(), ensure_defaults), Engine (Hysterese,
  Entprellung `polls`, bei Nichterreichbarkeit nur `down`), Mail-Sammelversand mit Drosselung über
  trapmail::send, Alarme in monitoring.db (alerts), App-Log alert.*. Einstellungen in
  GlobalSettings.alerts (PUT /api/alerts/config, nur Admins); GET /api/alerts, /api/alerts/summary,
  /api/devices/{id}/metrics für alle Angemeldeten; POST /api/alerts/{id}/ack (Admin, Audit).
  `trapmail.rs`: E-Mail bei Traps (lettre, Tokio, rustls/ring): GlobalSettings.mail, SMTP-Passwort
  NUR via vault::device_secret_* (ID `_smtp`), on_trap() aus handle_trap (Filter matches(),
  Drosselung admit(), Versand per tokio::spawn), POST /api/snmp/mail/test (= /api/mail/test, optional {to}).
  SMTP-Verbindung (host/port/security/from/username/tls_insecure + Passwort) NUR über
  GET/PUT /api/mail/smtp (UI: Sicherheit → E-Mail-Server); PUT /api/snmp/settings übernimmt aus
  `mail` nur die Trap-Felder (Empfänger, Filter, Drosselung). Trap-Einstellungen öffnen sich in der
  Trap-Ansicht (#btn-trap-settings), nicht mehr über die Baum-Toolbar; Nicht-Admins
  bekommen nur `mail_recipients` (GET /api/devices, GET /api/snmp/traps).
- Schlüssel-Nutzung: `api::require_key_for_use` (in visible_conn_for_use, auch für Jump-Host).
  `api::migrate_legacy_connections` (Start + Import): owner=None → erster Admin + Team-Tresor.
  Downloads im Frontend nur per `download()` mit Einmal-Ticket; `?token=` gibt es nicht mehr.
- `vnc.rs`: `check_fb_size`/`check_rect` (max. 8192) vor jeder Allokation/Kopie.
- `fwsvc.rs` (seit v1.51, je Schnittstelle seit v1.52): TFTP/SFTP zur Laufzeit starten/stoppen, eine Instanz je
  (Dienst, Schnittstelle), max. FW_SERVICE_MAX_IFACES (6). Instanz bindet an die IPv4-Adressen der Schnittstelle +
  SO_BINDTODEVICE (best effort, `bind_udp`/`bind_tcp`); TFTP-Übertragungssockets binden an dieselbe Adresse/Schnittstelle
  (tftp::run(…, device)). Wächter alle 10 s: Adresse geändert/weg → neu binden bzw. „waiting“. Wahl in
  data/firmware_services.json als {"tftp":[ifaces],"sftp":[…]} (alt: bool true → alle LAN/WLAN). POST /api/firmware/services
  {service, enabled, iface?} (ohne iface: alle LAN/WLAN bzw. alle aus), Upload serve_tftp/serve_sftp → enable_default, Admin,
  Audit „TFTP@eth1“; TFTP_SERVER/SFTP_SERVER=on = fest an auf *_LISTEN_ADDR (Schalter gesperrt); letzte Firmware gelöscht →
  alle Instanzen stoppen. GET /api/firmware/servers: je Dienst running/forced/ifaces/max/port/listen/error + interfaces[]
  (name, kind, ipv4, tftp/sftp: on/running/waiting/listen/error). UI: Schiebeschalter `makeSwitch()` / label.switch (style.css).
- `fwjobs.rs` (seit v1.54): Firmware-Installation an Geräten. Vorlagen (SSH-Befehl mit Gerätezugang = access.username +
  devices::login_password, bzw. HTTP-Aufruf per reqwest, Platzhalter `substitute()`/PLACEHOLDERS) und Aufträge in
  data/firmware_install.json (globale Instanz INNER, init() in main nach fwsvc::init). Planer alle 5 s (max. 4 parallel, je Gerät
  einer, >60 min überfällig → missed, beim Start running → failed). Server-Adresse `choose_server()`: feste Schnittstelle oder
  route_source() (UDP-connect, optional SO_BINDTODEVICE der Geräteschnittstelle) → fwsvc::interfaces(); TFTP/SFTP bei Bedarf per
  fwsvc::set_iface starten. HTTP-Einmal-Link /fwdl/{token}/{file} (öffentlich, Token 32 hex, gilt bis 2 h nach Ende, nie an die UI).
  Downloads durch Geräte: tftp.rs/sftp_server.rs rufen note_download(). Max. 5 Versionen je Gerätetyp (api::upload_firmware, 409),
  Löschen gesperrt bei firmware_in_use(). API /api/firmware/install*, /api/firmware/templates* (require_admin). UI: Reiter im
  Firmware-Dialog (showFwTab, FWI, renderFwiForm/renderFwLog/showFwJob), Bilder k_fwinstall.js <lang>.
- `tftp.rs`/`sftp_server.rs`: read-only Firmware-Server (`run()` auf gebundenem Socket/Listener),
  TFTP: `SessionSlot` (max. 32, 4 pro IP), liest blockweise per `read_exact_at`,
  Listener pro Adresse (`*_LISTEN_ADDR`). `netif.rs`: Schnittstellen (/api/netifs) mit Art kind wired|wireless|virtual|loopback (sysfs wireless/phy80211/device, sonst Name; NETIF_KINDS überschreibt), v4_nets()/iface_for()/via_wireless(). Discovery ohne Schnittstelle: Multicast (mDNS-Senden, Gruppenbeitritt) auf allen LAN/WLAN-Schnittstellen (av.rs mcast_locals/join_group/send_mdns), mehrere Ziele per Komma, längere Timeouts hinter WLAN, Treffer mit `via`. Test: wlan_sim.py + e_wlan.js.
- `demo.rs` (seit v1.45): Demo-Szenarien aus `demo/scenarios/*.json` (include_str, Liste FILES; Format in demo/README.md).
  IDs `demo-<szenario>-…` (Gruppen, Verbindungen, Geräte) bzw. `demo_<szenario>_…` (eigene Standards) → `demo::is_demo()`.
  Demo-Geräte werden in poll_device NIE über das Netz abgefragt, sondern per `demo::simulate()` (Tagesverlauf + geplante
  Ereignisse, deterministisch) simuliert; Traps via `traps_between()`; alerts::process verschickt für sie keine Mails/Webhooks.
  Laden: Verlauf per Offline-`alerts::Engine` im 5-min-Raster (`backfill`, Rohwerte ≤48 h, ältere als Stundenwerte), Schreiben
  in einer Transaktion (`MonitorDb::demo_insert`). API /api/demo, /api/demo/{id}/load|remove (nur Admins). UI: Geräte → Demo.
  Seit v1.68 zusätzlich je Szenario (`load_extras`/`remove_extras`): `networks` (LAN-Name/VLANs → statusboard::demo_apply,
  NetLabel.demo = Szenario, eigene Einträge nie ersetzt; Geräte-Schnittstelle über keys/groups → `device_iface`), Anzeige-Link
  `demo-<sz>-sb` (Schlüssel nur in der Lade-Antwort), Gruppe `demo-<sz>-ack` (ack_alerts), Makros `demo-<sz>-mNN` (shared),
  Firmware `demo-<sz>-fwNN` (Demo-Dateien unter firmware/) + Vorlagen/Aufträge `demo-<sz>-t…/j…` (fwjobs::demo_replace;
  fwjobs::execute simuliert Installationen an Demo-Geräten), Handbücher als `mini_pdf` (added_by `demo:<sz>`).
  Bilder: scripts/doku-screenshots/q_demo_extras.js <lang>. Tests: API-DEMO-01..03.
- `statusboard.rs` + `statuswidgets.rs` (Widgets seit v1.79): Statusseite /status (static/status.html/.js/.css). GET
  /api/status/overview liefert die Basisdaten (totals/ifaces/alerts/devices) und mit `?w=<ids>` die Daten weiterer Widgets
  (statuswidgets::build, Cache je Widget + Filter, blockierende Teile in spawn_blocking; PJLink je Gerät 60 s, max. 64). CATALOG
  (id, admin_only), SIZES full|wide|narrow|half|third (Raster 30 Spalten: 30/18/12/15/10), `tall` = 2 Zeilen. Layout: am Konto
  `UiPrefs.status_widgets` (PUT /api/auth/prefs, [] = Standard), am Anzeige-Link `Display.widgets` (PUT /api/status/displays/{id},
  Admin-Widgets werden beim Speichern entfernt), ohne Benutzer localStorage avpilot_sb_layout. `allowed` in der Antwort: Link =
  nur sein Layout ohne Admin-Widgets, Sitzung = alle (Admin-Widgets nur für Admins). Standard-Layout = bisherige Ansicht
  (default_layout() und DEFAULT_LAYOUT in status.js gleich halten). Neues Widget = CATALOG + Builder in statuswidgets.rs +
  WIDGETS/WRENDER in status.js + sb.w.<id>/.d (alle elf Sprachen). Bilder: p_status.js, p_widgets.js <lang>. Tests: API-STAT-01..06,
  UI-31, UI-35.
- `https_redirect.rs`: HTTP→HTTPS auf demselben Port (siehe TLS).
- `ca.rs` (seit v1.50): eigene X.509-CA (Schlüsselverwaltung → Reiter Zertifizierungsstelle, `#keys-pane-ca`, app.js CA/
  loadCa/renderCa). data/ca/: ca.json (Metadaten, Liste issued, Cache je data_dir), root.key.enc (AES-256-GCM, PBKDF2 600k aus
  CA-Passphrase, nie gespeichert), intermediate.key (0600), app.crt/app.key. ECDSA P-256 via rcgen (Feature x509-parser),
  Name Constraints auf Root+Zwischen-CA (fehlt IP- oder DNS-Typ → Typ gesperrt), `permitted()` prüft SANs vorab. Ausstellen per
  Formular (Schlüssel nur in der Antwort, nie gespeichert; PKCS#12 über p12-keystore) oder CSR (`CertificateSigningRequestParams`,
  nur CN/SANs übernommen). App-Zertifikat: main.rs `tls_material()` (TLS_CERT/KEY > CA > selbstsigniert), `ca::remember_tls` +
  `reload_tls` (RustlsConfig::reload_from_pem, ohne Neustart), stündlich `spawn_renewal`. Health-Prüfung `certs` (nur warn).
  API /api/ca* (GET alle Angemeldeten, gefiltert; Rest require_admin), öffentlich /ca.crt, /ca.der, /ca.crl, /ca/crl/{name}
  (https_redirect liefert diese Pfade auch als Klartext-HTTP am HTTPS-Port). Stufe 2 (seit v1.71): Sperren (Issued.revoked_at/
  revoke_reason, CRL je Zwischen-CA 7 Tage, crl_tick stündlich, Root-CRL 1 Jahr mit Passphrase, abgelöste Zwischen-CAs in data/ca/old/
  für ihre CRLs, CDP aus crl_urls), Import (origin import-root|import-int, CSR über pending.key, Kette in m.chain, nur ohne CA),
  CA-Sicherung (Format avpilot-ca-backup-v1, eigenes Passwort, restore mit replace), Active-Active (origin partner: Knoten B erzeugt
  Schlüssel + CSR, A signiert mit der Root – POST /api/peer/ca/csr + /install; partner.json = Spiegel der Partner-CA inkl. CRL;
  Abgleich über Beat.ca_root/ca_rev → peer::ca_sync; Sperren fremder Zertifikate über /api/peer/ca/revoke). peer::client() prüft das
  Partner-TLS gegen die eigene Root (PEER_TLS_VERIFY auto|on|off, verify_root). Bilder: scripts/doku-screenshots/i_ca.js <lang> und
  i2_ca.js <lang> [local|partner].
- `sshca.rs` (seit v1.75, CA-Stufe 3): SSH-CA (Schlüsselverwaltung → Reiter SSH-CA, `#keys-pane-sshca`, app.js SSHCA/loadSshCa).
  data/sshca/: sshca.json (Meta: Settings, Rollen je Benutzergruppe, issued ≤ 2000, hosts), user_ca/host_ca (OpenSSH, 0600, unverschlüsselt).
  Zertifikate per ssh-key 0.7 `certificate::Builder`; Key-ID `avpilot:<user>:<user|conn|host>:<serial>`. libssh2 (gebündelt 1.11) kann
  `*-cert-v01@openssh.com` → KEIN russh nötig: AuthMethod::SshCa (`"sshca"`) → ssh_client open_session erzeugt per `sshca::ephemeral`
  Ed25519-Schlüssel + Zertifikat (conn_minutes) und `userauth_pubkey_memory`. Kontext: `Connection.ssh_ca` (#[serde(skip)],
  ConnCtx {user, grant, mfa_ok}) setzt `sshca::attach` in visible_conn_for_use und forward::autostart_for_user – Rechte nach dem
  NUTZENDEN Benutzer. Host-Key-Prüfung: `sshca::check_host_blob` (Cert der eigenen Host-CA mit passendem Namen → Trusted, sonst TOFU
  auf dem inneren Schlüssel; strenger Modus hosts_require_cert lehnt Unbekannte ab). Einrichtung: `setup_script` (POSIX-sh, root
  oder `sudo -n`, Direktiven vor erstem Match, `sshd -T`-Werte, Sicherung .avpilot-bak, `sshd -t` + Rücksicherung, Reload) über
  ssh_client (Heredoc `__AVPILOT_SETUP_END__`). Sperrliste = Klartext-Schlüsselliste (RevokedKeys). Health `certs` +
  expiring_hosts (30 Tage). API /api/sshca* (GET alle, gefiltert; user-cert alle mit Rolle; Rest Admin), öffentlich /ssh-ca/{name}.
  Kein Active-Active-Abgleich. Bilder: scripts/doku-screenshots/r_sshca.js <lang> (Testziel sshca 172.31.250.15). Tests:
  sshca::tests, API-SSHCA-01..05, PROTO-SSHCA-01..05 (test/targets Rolle sshca, sudo), UI-34.
- `backup.rs` (seit v1.53): Komplett-Sicherung von DATA_DIR in data/backups/*.avpbak (Kopf `AVPILOT-BACKUP 1` + JSON-Zeile
  + tar.gz; mit Passphrase STREAM-verschlüsselt: AES-256-GCM in 1-MiB-Blöcken, Nonce = 7 B Präfix + Zähler + Schluss-Flag,
  Kopf als AAD, PBKDF2 600k). SQLite (monitoring.db, devices/inventory.db) per `VACUUM INTO`; nie gesichert: backups/,
  .restore-*, Archivziele aus LOG_ARCHIVE_DIRS; optional history/firmware/logs. `on_startup()` in main VOR applog::init/
  AppState::load: 1. vorgemerkte Wiederherstellung (.restore-pending.json + .restore-staging) einspielen (alte Einträge nach
  .restore-old, Rollback bei Fehler; nicht gesicherte Teile bleiben), 2. bei anderer Version in app-version.json automatische
  Sicherung (kind auto, unverschlüsselt, BACKUP_AUTO/BACKUP_KEEP); `mark_version()` nach dem Laden. Header.data_version =
  Datenstand (für den Versionsvergleich beim Einspielen, nicht app_version!). Wiederherstellung: Passphrase prüfen →
  Sicherheitskopie (pre-restore) → entpacken/prüfen → vormerken → `restart_soon()` (health::shutdown + exec, gleiche PID).
  API /api/backups* (require_admin), Download nur verschlüsselter Sicherungen, Upload ohne Body-Limit (max. 32 GB, gestreamt).
  UI: Bereich #bk-section oben im Archiv-Modal (renderBackups/createBackup/restoreBackup/waitForRestart). Bilder: j_backup.js.
  Optionaler Teil `manuals` (Includes.manuals, serde default false; automatische/pre-restore-Sicherungen nie): manuals.db ist
  immer dabei, ohne Handbücher trennt manuals::detach_files() in der Momentaufnahme die Datei-Verweise (status missing).
  Sicherungen ohne manuals.db (vor 1.58) behalten beim Wiederherstellen die vorhandene manuals.db. UI: Pflichtfrage #bk-man.
- `manuals.rs` (seit v1.58): Handbücher/Datenblätter je Hersteller (+ optional Modell, Schlüssel norm_key) in data/manuals.db
  (docs, meta.settings) + data/manuals/files/<sha256>.<ext> (inhaltsadressiert, dedupliziert). Quellen url (Download) | link | upload.
  KEINE automatische Suche/Scraping: nur feste Liste VENDORS (Support-Seiten) + DuckDuckGo-Link für den Browser des Benutzers.
  Download-Task `manuals` (supervise): 30 s nach Start, genau eine Datei zur Zeit, throttle_wait (Settings.rate_kib, Std. 256),
  5 s Pause, Pause-Schalter, check_space (max_file_mb 200, max_total_mb 2048, RESERVE 1 GiB frei), check_url (http/https, keine
  Zugangsdaten, kein Loopback/Link-Local/Multicast, auch bei Weiterleitungen), HTML wird abgelehnt (classify), Temp-Fehler 3 Versuche.
  load()/reconcile: downloading→queued, fehlende Dateien → missing, missing mit vorhandener <sha>.<ext> → ok, Verwaistes löschen.
  API /api/manuals* (GET Liste + /file: Viewer; Rest Admin, Audit manuals.*); Datei-Auslieferung nur pdf/Bild/Text inline, sonst
  attachment, nosniff. UI: Reiter „manuals“ in renderDevDetail → renderManuals() (MAN, Poll 3 s nur bei laufendem Download).
  Bilder: scripts/doku-screenshots/k_manuals.js <lang>. Tests: Unit manuals::tests, API-MAN-01..03, UI-20.
- `streams.rs` (seit v1.84): Streams je Gerät in Device.streams (inventory.db, max 32; source manual|sap|nmos|onvif|ndi; url ODER sdp,
  SDP ≤16 KiB, URL ≤1024, SCHEMES, nie Userinfo). playable() = VLC-3.x-Formatliste (live555) aus SDP rtpmap/Schema → yes|partly|no + why.
  play_link() = `avpilot-play:` + base64url("AVP1\n<url|sdp>\n<name>\n") ≤12 KiB. Quellen: add_sap (DeviceInput.sap_sdp aus Discovery
  PassiveFinding.sap_sdp), scan_nmos (IS-04 Sender + manifest_href nur gleicher Host), scan_onvif (GetProfiles/GetStreamUri, WS-Security
  PasswordDigest mit Gerätezugang, Userinfo entfernt), ndi_sources (mDNS-Namen); merge_auto ersetzt nur Einträge derselben Quelle.
  API /api/devices/{id}/streams (GET alle; POST/DELETE/scan Admin, Audit device.stream.*), /streams/{sid}/file (.sdp/.m3u),
  /api/player-helper/{windows|macos|linux} (ZIP in Rust gebaut: flate2, 0755 für .sh/.command, .cmd/.ps1 CRLF, .ps1 mit BOM).
  Helfer: packaging/player-helper/ (unix/avpilot-play.sh für Linux+macOS, linux/install.sh mit .desktop + xdg-mime, macos/*.command mit
  osacompile-App + CFBundleURLTypes, windows/avpilot-play.ps1 HKCU\Software\Classes\avpilot-play); alle prüfen Schema/Zeichen selbst,
  starten VLC mit festen Optionen, sonst mpv/ffplay, sonst VLC-Angebot (winget/brew/Paketverwaltung). CSP frame-src avpilot-play: (Firefox
  über verstecktes iframe). UI: Reiter „streams“ → renderStreams(); Helfer-Erkennung per blur ≤2,5 s, localStorage avpilot_player_ok.
  Bilder: scripts/doku-screenshots/u_streams.js <lang>. Tests: Unit streams::tests, API-STREAM-01..05. Windows/macOS-Helfer nur mit
  pwsh-Stubs bzw. gar nicht auf echten Systemen erprobt.
- `macros.rs` (seit v1.56): Makro-/Skript-Bibliothek = `Snippet` in store.json (kind macro|script, category = Ordnerpfad "A/B",
  description, variables [{name, default, label}], shared + allowed_groups). validate() normalisiert (Makro: getrimmt ohne Leerzeilen,
  Skript: Zeilen unverändert), script_command() = Shebang → `<interp> <<'__AVPILOT_SCRIPT_END__'`, parse_import() (.json = Objekt/Liste/
  Paket {format:"avpilot-macros",macros}, sonst Klartext mit Kopfzeilen `# name:`/`# description:`/`# kind:`/`# var:`), export() txt|json|raw.
  Sichtbar: Admin, Besitzer, Legacy (owner None), shared (+ Gruppe); ändern nur Besitzer/Admin, allowed_groups nur Admins.
  API /api/snippets (+ editable), /import, /export (liefert {filename, content, mime}, Frontend speichert per Blob), /folders (rename|delete).
  Multi-Exec: {kind:"script"} + Platzhalter {host}/{username}/{port} je Verbindung; eigene {NAME} ersetzt das Frontend (MX_VAR_RE, nicht ${…}).
  UI: renderMacroLib(container, {mode: multi|manage}) in #mx-lib (ein Menüpunkt "Makros, Skripte & Multi-Exec", #btn-multiexec; seit v1.58.1 kein eigenes #snip-lib/#btn-snippets mehr), Editor #modal-macro, Ordner #modal-macro-folder,
  leere Ordner nur lokal (localStorage avpilot_macro_folders). Bilder: scripts/doku-screenshots/k_macros.js <lang>.
- `devapi.rs` (seit v1.57): Hersteller-APIs als Multi-Exec-Ziel (nur Admins). `Device.api` = ApiSettings {kind ""=auto|off|lw3|svsi|crestron|http|tcp,
  port, tls, configured}; profile() = wirksame Art/Port/TLS (auto_kind aus Plattform: Lightware→lw3, Crestron außer role control→crestron,
  AMX nur mit SVSI-Hinweis bzw. Encoder/Decoder→svsi, Matrox/NMOS/IPMX→http). run(): LW3 mit Signatur `XXXX#cmd` + Antwort `{XXXX … }`,
  SVSI/TCP zeilenweise (CR bzw. CR LF, Ende nach 400 ms Pause), HTTP `METHODE /pfad [Inhalt]`, Crestron-Login TRACKID → POST /userlogin.html
  (Origin/Referer, Cookies, CREST-XSRF-TOKEN) → /logout. Fehler mit Code (connect|auth_disabled|auth_failed|no_credentials|busy|protocol|
  bad_message) → Frontend-Hinweise devapi.err.*. Passwort = login_password der Gerätegeheimnisse (devices::login_password/set_device_api).
  API: GET /api/devapi/targets, POST /api/devapi/exec (≤20 Geräte, ≤50 Nachrichten), PUT/POST test|setup|device-setup /api/devapi/{id}.
  setup = nur App-seitig (Port/TLS suchen, speichern, prüfen); device-setup = Crestron AUTH ON über ssh_client::Console (PTY-Shell,
  expect/send), SSH-Verbindung muss dieselbe Adresse haben, Frontend fragt per confirm(). Demo-Geräte: demo_reply() simuliert.
  UI: DA-Block in app.js (mxSetTarget, renderApiList, runApiExec, #modal-devapi). Bilder: scripts/doku-screenshots/l_devapi.js <lang>.
- `appcfg.rs` (seit v1.59): Admin-Menü „Einstellungen“ (#btn-appcfg, Zahnrad „settings“, nur Admins). CATALOG = alle Parameter/
  Umgebungsvariablen (Gruppe, Kind, Standard, editable, critical). Werte in data/app-settings.json (0600), Vorrang Admin-Menü >
  Env > Standard. ALLE Module lesen Parameter über `crate::appcfg::var()` (gleiche Signatur wie std::env::var, NIE direkt
  std::env::var – außer DATA_DIR in main). Werte werden beim Start geladen (init vor tracing, erneut nach backup::on_startup) und
  gelten bis zum nächsten Start; Neustart per POST /api/appconfig/restart (backup::restart_soon). Neue Umgebungsvariable = Eintrag in
  CATALOG + acfg.v.<KEY> (de/en/fr) + app.json (Unit-Test prüft app.json ⊆ CATALOG). critical (Netzwerkzugang): Guard in der Datei
  (previous = zuletzt bestätigter Stand, starts), arm_guard() beim Start → 10 min Frist (spawn_guard), /confirm, /revert; Webserver-
  Startfehler → revert_on_start_failure + restart_now; > 3 Starts → sofort zurück. SETTINGS_OVERRIDE=off ignoriert die Datei.
  Prüfung apply_changes() (u. a. eigene IP in WEB_ALLOW). Geheimnisse (Kind::Secret) nie in API/Audit. UI: openAppcfgModal/
  renderAcfgList/ACFG_MORE (Reiter „Weitere Einstellungen“), Bestätigungsleiste #acfg-guard (checkAppcfgGuard in refreshAuthStatus).
  Bilder: scripts/doku-screenshots/m_appcfg.js <lang>. Tests: appcfg::tests, API-ACFG-01..04, UI-28.
- Frontend-Eingaben: druckbare Zeichen → `text` (Unicode, layout-sicher);
  Tastenkombis/Steuertasten → `key` (Browser `code` → Scancode/Keysym).

## Linux-Pakete (seit v1.60)
- Workflow `.github/workflows/packages.yml` (Release published, PRs mit Paket-/Abhängigkeitsänderungen,
  manuell mit Tag): Build im Container almalinux:8 (glibc 2.28) mit Feature `vendored-openssl`
  (OpenSSL 4.0.4 statisch für libssh2/ldap3, openssl-src fest auf =400.0.3 in Cargo.toml; 3.6 ohne Support seit 2026-11, 4.1.0 bis 4.1.1 von CVEs betroffen), Probestart `packaging/smoke-test.sh`, nfpm (`packaging/linux/nfpm.yaml`,
  Binärdatei vorher nach target/package/av-pilot) → .deb/.rpm + tar.gz; Installationstest auf Debian 12,
  Ubuntu 22.04, Rocky 9, Alma 8, Fedora. Job publish lädt hoch und ruft `scripts/release-checksums.sh --update <tag>`
  (SHA256SUMS über alle Pakete, bestehende Summen bleiben, Notes-Abschnitt ersetzt).
- Paketinhalt: `packaging/` (LIESMICH.txt/README.txt, linux/: systemd-Dienst av-pilot (User avpilot,
  CAP_NET_BIND_SERVICE/CAP_NET_RAW, StateDirectory), /etc/av-pilot/av-pilot.env, pre/post-Skripte, Startskript).
  Datei-Namen: av-pilot_<v>-1_amd64.deb, av-pilot-<v>-1.x86_64.rpm, av-pilot-<v>-linux-x86_64.tar.gz.
  Doku: Anleitung 28, F1 „install“ (Schaubilder scripts/doku-screenshots/n_install.js).
- Anwendungsmenü (seit v1.62): `packaging/linux/av-pilot.desktop` (Exec av-pilot-open, Icon av-pilot, Categories
  Network;RemoteAccess;Monitor;, Aktion restart) + `icons/hicolor/<n>x<n>/apps/av-pilot.png` (aus static/icon.svg per
  rsvg-convert, 16–512) + scalable SVG; Starter `packaging/linux/av-pilot-open` (bash: AVPILOT_URL > /run/av-pilot/url >
  https://localhost:8080/, Port-Prüfung per /dev/tcp, startet den Dienst per `systemctl start` (polkit-Dialog), xdg-open).
  Die Adress-Datei schreibt `apphub::write_url_file(local_url(...))` in main, wenn `AVPILOT_URL_FILE` gesetzt ist (nur Env,
  bewusst nicht im appcfg::CATALOG; Dienst: RuntimeDirectory=av-pilot 0755). postinstall/postremove: update-desktop-database
  + gtk-update-icon-cache (beides optional). tar.gz: `install-desktop.sh` (~/.local/share bzw. als root /usr/local/share,
  --uninstall, Terminal=true auf av-pilot-starten.sh). Neue Dateien in .desktop immer mit `desktop-file-validate` prüfen.
- Plattformcode: Schnittstellenbindung NUR über `netif::bind_tcp` (tokio) bzw. `netif::bind_socket`
  (socket2, `source_bind` nur für Sockets ohne eigenes bind) und `netif::reuse_port` – nie direkt
  `bind_device`/`set_reuse_port`. Unix-only APIs mit `#[cfg(unix)]` + Gegenstück; der Code baut (ungetestet)
  auch für Windows/macOS: `cargo clippy --target x86_64-pc-windows-gnu` (gcc-mingw-w64-x86-64).

## Build & Test
- `cargo check` / `cargo run` (benötigt libssh2-1-dev, pkg-config, libssl-dev).
- Alternativ ohne Host-Pakete: Build im Container
  `docker run --rm -v $PWD:/app -w /app rust:1-trixie bash -c "apt-get update && apt-get install -y pkg-config libssh2-1-dev libssl-dev && cargo check"`
- Vor jedem Commit: `cargo fmt` und `cargo clippy --locked --all-targets -- -D warnings` (CI-Job „Format + Clippy“ prüft beides).
- `docker build -t av-pilot .` – seit v1.69: statisches musl-Binary (`--target x86_64-unknown-linux-musl --features
  vendored-openssl`, Allokator mimalloc nur bei musl) auf `gcr.io/distroless/static-debian13:nonroot` (amd64-Digest), USER 10001,
  ENTRYPOINT direkt die App (kein tini, keine Shell, kein apt im Image → `docker exec … sh` geht nicht; Prüfungen von außen
  per `docker cp`/`docker inspect`). Lokal: `apt install musl-tools`, `rustup target add x86_64-unknown-linux-musl`,
  `CC_x86_64_unknown_linux_musl=musl-gcc cargo build --release --target x86_64-unknown-linux-musl --features vendored-openssl`.
  Image immer linux/amd64 (Vorgabe Align).
- `./build-app.sh` erzeugt `dist/av-pilot-<version>.app`.
- Release: Version in Cargo.toml + app.json (version/image), Tag vX.Y.Z,
  GitHub-Release mit zweisprachigen Notes (en/de), `.app` als ZIP-Asset und
  `SHA256SUMS` (beides aus `build-app.sh`). Workflow `checksums.yml` prüft
  SHA256SUMS beim Veröffentlichen bzw. ergänzt Datei und Notes-Abschnitt
  (`scripts/release-checksums.sh`, auch lokal; DRY_RUN=1 = nur prüfen).
- Align AppHub / Reverse-Proxy (seit v1.61, `src/apphub.rs`): Oberfläche unter Basis-Pfad (`BASE_PATH`,
  `X-Forwarded-Prefix`); `build_router` schneidet den Präfix vor dem Routing ab, HTML bekommt ihn in
  `<meta name="avp-base">`. Frontend: `static/base.js` (vor allen Skripten) patcht `fetch` und liefert `u(pfad)` –
  absolute App-Pfade außerhalb von `fetch`/`api()` (WebSocket-URLs, `a.href`, `window.open`) immer mit `u()` bzw. über
  `wsAuthedUrl()` bilden. `APP_ID` gesetzt ⇒ Standard `TLS_MODE=off` (`appcfg::platform_default`); `/health` = Lebendprüfung (Docker-HEALTHCHECK = Unterbefehl `av-pilot healthcheck`, `src/healthcheck.rs`, seit v1.68.1; kein curl im Image);
  Info-Datei `align-app.json` beim Start; `NETWORK_MODE` (auto/host/bridge) – im Bridge-Modus keine passiven
  Multicast-Proben, Hinweise in Discovery/Firmware. Hinweis „nur über den AppHub“: `packaging/align-notice.md`,
  `scripts/release-align-notice.sh`, Workflow `release-notice.yml` (Releases dürfen aus Claude-Sitzungen nicht per API
  bearbeitet werden – dafür den Workflow nutzen).
- Workflow `container.yml` (Release published): baut das Image linux/amd64 (ohne Attestierungs-Index), prüft es
  per Startversuch, pusht `ghcr.io/traxpoint/av-pilot:<version>` (+ latest), signiert optional
  (Secrets COSIGN_PRIVATE_KEY/COSIGN_PASSWORD), ergänzt den Notes-Abschnitt „Container-Image“ (Referenz@Digest)
  und hängt `av-pilot-<version>-image.txt` und `av-pilot-<version>-release-notes.txt`
  (Klartext, `scripts/release-notes-txt.sh`) an.
- Automatisierte Tests: `test/run.sh [unit|api|proto|sim|ui|docs|all]` (Doku docs/tests/README.md,
  Katalog docs/tests/testkatalog.md). Jeder Test hat eine ID (API-/PROTO-/SIM-/UI-…) am Namensanfang und
  eine Katalogzeile; neue Rust-Unit-Tests brauchen eine Beschreibung in test/tools/unit-beschreibungen.json
  (`node test/tools/catalog.mjs --write-unit`). `test/run.sh docs` prüft beides. Testgerüst test/lib/harness.mjs
  (startApp/setupAdmin/createUser/openWs), Container-Ziele test/targets/ (172.31.250.0/24), Simulatoren
  test/simulators/sim-net.sh (root). CI: .github/workflows/tests.yml.
- Manuelle E2E-Testumgebung: `test/` (docker-compose: OpenSSH-Server, Nginx, TigerVNC, xrdp).
  VNC: Host test-vnc:5901, Passwort secret123. RDP: test-rdp:3389, pilot/secret123
  (xrdp zeigt grafischen Login – NLA-Fallback; Passwort ins Login-Feld eingeben).

## Konventionen
- UI-Sprachen: de/en/fr/it/pl/es/cs/da/sv/fi/nl (i18n.js, inkl. F1-Hilfe). Kommentare im Code: Deutsch.
- Blockierende libssh2-Aufrufe nie im Tokio-Executor: immer eigener Thread
  oder `tokio::task::spawn_blocking`.
- `Session` (ssh2) ist `Send` aber nicht `Sync` → nie über Threads teilen;
  jede Terminal-Sitzung/Tunnel/SFTP-Anfrage nutzt eine eigene Session.
- Fehler: `anyhow` im Backend; HTTP-Fehler als JSON `{"error": "..."}` (deutsch).
- Lizenzheader/Lizenz (GPL-3.0) beibehalten; Third-Party-Lizenzen in README.md pflegen. Nach jeder Änderung an
  Cargo.lock (neue/aktualisierte Crates) oder static/vendor: `python3 scripts/third-party-licenses.py` ausführen und
  THIRD-PARTY-LICENSES.txt mit einchecken (CI-Job „Format + Clippy“ prüft mit `--check`; ein reiner Versionssprung von
  AV Pilot ändert den Fingerabdruck nicht). Die Datei ist per include_str! eingebaut (GET /third-party-licenses.txt, öffentlich),
  liegt im Image unter /licenses/ und in den Paketen unter /usr/share/doc/av-pilot/. Neue Datei in static/vendor = Lizenztext
  daneben legen und in VENDOR im Skript eintragen.
