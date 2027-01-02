# Changelog / Änderungsprotokoll

Alle nennenswerten Änderungen an AV Pilot. Ausführliche, zweisprachige (de/en) Hinweise
und die `.app`-Pakete stehen in den [GitHub-Releases](https://github.com/Traxpoint/av-pilot/releases).

All notable changes to AV Pilot. Detailed bilingual (de/en) notes and the `.app` packages
are in the [GitHub releases](https://github.com/Traxpoint/av-pilot/releases).

## [2.0.1](https://github.com/Traxpoint/av-pilot/releases/tag/v2.0.1) – 2027-01-02

- **Einrichtungsassistent merkt sich „schon gesehen“ am Konto statt im Browser:** Er öffnet sich für jedes Admin-Konto nur einmal von selbst, auch wenn sich der Admin später in einem anderen Browser oder an einem anderen Rechner anmeldet. Bisher im Browser gespeicherte Angaben werden übernommen; „Zurücksetzen“ lässt ihn wieder allen erscheinen. Anleitung 34 und F1-Hilfe (alle elf Sprachen) beschreiben jetzt das Verhalten seit 1.93 (einmal von selbst, danach Hinweis auf der Startseite). / **Setup wizard remembers "already seen" with the account instead of the browser:** it opens by itself only once per admin account, also when the admin later signs in from another browser or computer. What older versions stored in the browser is taken over; "Reset" shows it to everyone again. Guide 34 and the F1 help (all eleven languages) now describe the behaviour since 1.93 (once by itself, then a note on the start page).

## [2.0.0](https://github.com/Traxpoint/av-pilot/releases/tag/v2.0.0) – 2027-01-02

First public release / Erstes öffentliches Release

- **Erstes öffentliches Release.** Stand von 1.93.0 nach Code-Review, Sicherheitsaudit über alle Quellen und zwei Nutzeraudits (Korrekturen in 1.88.1 bis 1.93.0). Frühere Releases bleiben als Vorabversionen erhalten; Sicherheitskorrekturen gibt es für 2.0.x (siehe SECURITY.md).
- **Dokumentation und eingebaute Hilfe überarbeitet:** README und alle 36 Anleitungen (de/en) auf den aktuellen Stand gebracht, Versionshinweise wie „seit v1.x“ entfernt, Anleitungstabelle vollständig (1–36), Benutzermenü, Alarm-Quittieren, automatische Portwahl und schnelle Bedienung beschrieben, Bildschirmfotos in Doku und F1-Hilfe (alle elf Sprachen) neu erzeugt.
- **Korrekturen aus der QA:** „Verbindung testen“ speichert wie bisher vorher, lässt den Dialog aber offen, damit man nachbessern kann; nach dem ersten Passwortwechsel keine abgewiesene Anfrage mehr in der Browser-Konsole; Tschechisch, Dänisch und Niederländisch nennen den Knopf „Schwellwerte“ überall gleich.
- **Update:** von jeder 1.x-Version ohne Umweg; vor dem ersten Start legt AV Pilot wie gewohnt eine automatische Sicherung an. Keine Änderung an Daten oder Konfiguration gegenüber 1.93.0.
- **First public release.** State of 1.93.0 after a code review, a security audit of all sources and two user audits (fixes in 1.88.1 to 1.93.0). Earlier releases stay available as pre-releases; security fixes are provided for 2.0.x (see SECURITY.md).
- **Documentation and built-in help reworked:** README and all 36 guides (de/en) brought up to date, version notes such as "since v1.x" removed, complete guide table (1–36), user menu, acknowledging alerts, automatic port choice and quick operation described, screenshots in the docs and the F1 help (all eleven languages) regenerated.
- **Fixes from the QA:** "Test connection" still saves first but keeps the dialog open so you can correct the details; no rejected request in the browser console after the first password change; Czech, Danish and Dutch use one name for the "Thresholds" button.
- **Update:** from any 1.x version directly; as usual AV Pilot makes an automatic backup before the first start. No change to data or configuration compared with 1.93.0.

## [1.93.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.93.0) – 2027-01-01

Clearer user guidance (user audit part 2, points 30–57) / Deutlichere Nutzerführung (Nutzeraudit Teil 2, Punkte 30–57)

- **Zustand auf einen Blick:** Die Startseite und das Fenster „Geräte & Überwachung“ zeigen eine Zustandszeile, Kennzahlen und die Geräte mit Störung. Gruppen im Gerätebaum tragen einen Sammelzustand, gestörte Geräte stehen oben, „Nur Störungen“ blendet den Rest aus. Die Zahl offener Alarme steht im Browser-Tab; Benachrichtigung und Ton sind im Benutzermenü einschaltbar. Die Statusanzeige hat einen Knopf in der Kopfleiste.
- **Alarme:** Ausfall in Klartext statt „1 (Schwelle 0)“, Filter und Schwere über der Liste, Quittieren mit Vermerk (höchstens 200 Zeichen, auch in der Statusanzeige sichtbar), „Alle sichtbaren quittieren“.
- **Meldungen:** Fehlermeldungen bleiben stehen, die Glocke zeigt die letzten Meldungen. Warnung vor dem Ende der Anmeldung. Fehlgeschlagene Verbindungen nennen die Ursache in Klartext mit „Erneut verbinden“ und „Verbindung bearbeiten“, auch bei RDP und VNC; der Reiter bleibt nach einem Fehler nicht mehr scheinbar verbunden.
- **Suche und Kopfleiste:** Strg+K sucht über Verbindungen, Geräte, Funktionen und Anleitungen. Kopfleiste mit Beschriftung in breiten Fenstern und Menü „Weitere Funktionen“ in schmalen. F1 und „?“ öffnen die Anleitung passend zur Stelle. Neue bebilderte Anleitung „Übersicht, Suche und Mehrfachauswahl“ in der eingebauten Hilfe (alle elf Sprachen).
- **Geräte und Verbindungen:** Pflichtfelder und Gruppenauswahl beim Anlegen, Standards eingeklappt. Mehrfachauswahl im Gerätebaum (Gruppe ändern, stumm schalten, löschen). Löschen mit 8 Sekunden Bedenkzeit und „Rückgängig“ für Verbindungen, Verbindungsgruppen und Geräte; beim Abmelden oder Schließen des Tabs wird sofort gelöscht. Benutzer, Benutzergruppen und Schlüssel werden nach der Rückfrage weiterhin sofort gelöscht. Verbindung duplizieren, zuletzt benutzte Verbindungen auf der Startseite. Die Farbmarke der Verbindungsgruppe ist ein Streifen und kein Punkt mehr.
- **Einstellungen und Tabellen:** Einrichtungsassistent öffnet sich nur beim ersten Mal von selbst und kennzeichnet Schritte als wichtig, empfohlen oder optional. Einstellungen beginnen mit der Beschreibung statt mit dem Variablennamen. Schwellwerte in Reitern. Tabellen sortierbar, Trap-Liste mit Filter und benannten OIDs. Sicherungsdialog mit Empfehlung, übrige Wege unter „Erweitert“.
- **Anmeldung:** einheitlich „Benutzername oder Passwort falsch“; beim ersten Passwortwechsel ist das aktuelle Passwort vorbelegt; Knöpfe zeigen, dass gearbeitet wird. Das Fenster „Geräte & Überwachung“ bleibt bei 1024 px im Bild.
- Datenbank: neue Spalte `ack_note` in der Alarmtabelle (Schema 4), wird beim Start ergänzt. Sonst keine Änderung an Daten oder Konfiguration.
- **State at a glance:** the start page and the "Devices & monitoring" window show a state line, key figures and the devices with a problem. Groups in the device tree carry a rolled-up state, devices with problems come first, "problems only" hides the rest. The number of open alerts is in the browser tab; notification and sound can be switched on in the user menu. The status display has a button in the top bar.
- **Alerts:** outage in plain words instead of "1 (threshold 0)", filter and severity above the list, acknowledging with a note (up to 200 characters, also shown on the status display), "Acknowledge all shown".
- **Messages:** error messages stay, the bell shows the latest messages. Warning before the sign-in ends. Failed connections name the cause in plain words with "Reconnect" and "Edit connection", for RDP and VNC as well; the tab no longer looks connected after a failure.
- **Search and top bar:** Ctrl+K searches connections, devices, functions and guides. Top bar with labels in wide windows and a "More functions" menu in narrow ones. F1 and "?" open the guide that matches the place. New illustrated guide "Overview, search and multi-select" in the built-in help (all eleven languages).
- **Devices and connections:** required fields and group pick list when adding, standards collapsed. Multi-select in the device tree (change group, mute, delete). Delete with 8 seconds to reconsider and "Undo" for connections, connection groups and devices; signing out or closing the tab deletes at once. Users, user groups and keys are still deleted immediately after the confirmation. Duplicate connection, recently used connections on the start page. The colour mark of a connection group is a stripe, no longer a dot.
- **Settings and tables:** the setup wizard opens by itself only the first time and marks steps as important, recommended or optional. Settings start with the description instead of the variable name. Thresholds in tabs. Sortable tables, trap list with filter and named OIDs. Backup dialog with a recommendation, the other ways under "Advanced".
- **Sign-in:** uniform "User name or password wrong"; at the first password change the current password is prefilled; buttons show that work is in progress. The "Devices & monitoring" window stays inside the screen at 1024 px.
- Database: new column `ack_note` in the alert table (schema 4), added at start. No other change to data or configuration.

## [1.92.4](https://github.com/Traxpoint/av-pilot/releases/tag/v1.92.4) – 2027-01-01

Consistent user guidance, part 2 (user audit, findings 10–29) / Einheitliche Nutzerführung, Teil 2 (Nutzeraudit, Punkte 10–29)

- **Bedienelemente:** Reiter überall gleich (Symbol neben Text, auch Firmware und Multi-Exec), jeder Dialog hat oben rechts ein ×, Esc schließt auch das Fenster „Geräte & Überwachung“. Fußleisten: links „Abbrechen“ bzw. „Schließen“, rechts Speichern. Werkzeugleiste im Gerätefenster: Schwellwerte, Demo, Eigene Standards und Datenbank mit Text. Plus-Knöpfe mit Symbol statt getipptem „+“, Löschen überall rot, Stift und Papierkorb an Gruppen wie an Verbindungen erst beim Überfahren.
- **Anmeldung:** das Feld „Einmalcode“ erscheint nur, wenn es gebraucht wird (Konto mit 2FA in diesem Browser, Klick auf „Ich habe einen Einmalcode“ oder nach einer gescheiterten Anmeldung); hinter dem Anmeldedialog keine Kopfleisten-Knöpfe mehr.
- **Darstellung:** die Statusanzeige startet in der Darstellung der App; Seitenleiste nennt den gewählten Reiter, im Reiter Geräte „Gerät hinzufügen“ statt des Gruppen-Knopfs; die Legende der AV-Standards ist eingeklappt und zeigt nur Standards im Bestand.
- **Begriffe:** Verbindungsgruppe und Gerätegruppe statt nur „Gruppe“, Demo-Verbindungsgruppen heißen wie im Gerätebaum („Demo Leitstelle Nordhafen / Netz“); deutsche Texte einheitlich (E-Mail, Benutzermenü, Überwachungsdatenbank, Log-Ansicht, Reiter, durchgehend „Sie“); Dialogtitel wie die Knöpfe; Spalten der Alarme in App und Statusanzeige gleich; Multi-Exec nennt „SSH-Verbindungen“.
- **Zahlen und Einheiten:** App, Statusanzeige und Einzelfenster nutzen dieselben Formate (`static/fmt.js`): Dezimalzeichen und Prozent der Sprache („68,6 °C“, „84,3 %“), Größen mit KiB/MiB/GiB, Dauern wie „7 T 2 h“, Laufzeit vom Gerät ebenso, Datum vierstellig.
- **Platzhalter** übersetzt, kursiv und blass („z. B. …“); kein „leer = behalten“ bei einer neuen Verbindung.
- **Logbuch:** keine Spalte mit Roh-Codes mehr, das Ereignis steht in Worten in der Meldung; das Laden eines Demo-Szenarios erscheint einmal (Kategorie Geräte).
- **Übersetzungen:** Titel und Beschreibungen der Demo-Szenarien in allen elf Sprachen; Einrichtungsassistent ohne Rohwerte („nur HTTP, unverschlüsselt“), Schritt „Zweites Admin-Konto“.
- **Controls:** tabs look the same everywhere, every dialog has a × at the top right, Esc also closes the “Devices & monitoring” window; footers: Cancel/Close left, Save right; device window toolbar buttons with text; plus buttons with an icon, delete always red, group edit/delete on hover like connections.
- **Sign-in:** the one-time code field only appears when needed; no top bar buttons behind the sign-in dialog.
- **Appearance:** the status page starts in the app’s appearance; the sidebar names the chosen tab, with “Add device” on the Devices tab; the AV standards legend is collapsed and lists only standards in the inventory.
- **Terms:** connection group and device group instead of just “group”, demo connection groups named like the device tree; consistent German wording; dialog titles match the buttons; same alarm columns in app and status page.
- **Numbers and units:** one set of formats for app, status page and single windows (`static/fmt.js`): locale decimal and percent, sizes in KiB/MiB/GiB, durations, device uptime, four-digit years.
- **Placeholders** translated, italic and faint; no “empty = keep” for a new connection.
- **Log:** no raw event-code column, the event is named in the message; loading a demo scenario is logged once.
- **Translations:** demo scenario titles and descriptions in all eleven languages; setup wizard without raw values, step “Second admin account”.

## [1.92.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.92.3) – 2027-01-01

Detection texts in the chosen language / Texte der Geräteerkennung in der gewählten Sprache

- **Geräteerkennung:** Varianten und Nachweise der AV-Standards (z. B. „AES67-Modus aktiv“, „AVB (ohne Milan-Hinweis)“, ST-2110-Teile, ONVIF-Profile, PTP-Profil, PJLink-Klasse und Passwortschutz, NDI-Bridge, Art-Net/RDM, LLDP) und die Herstellerdaten von SVSI und Lightware erscheinen jetzt in allen 11 Sprachen: im Gerätefenster, in den Tooltips der Standard-Abzeichen und im Erkennungsergebnis. Der Server meldet weiter deutsch (so stehen sie in Export und Protokoll), die Oberfläche übersetzt beim Anzeigen.
- Texte der Demo-Szenarien bleiben deutsch.
- Keine Änderung an Daten oder Konfiguration.
- **Device detection:** variants and evidence of the AV standards (e.g. "AES67 mode active", "AVB (no Milan hint)", ST 2110 parts, ONVIF profiles, PTP profile, PJLink class and password protection, NDI Bridge, Art-Net/RDM, LLDP) and the vendor data of SVSI and Lightware now appear in all 11 languages: in the device window, the tooltips of the standard badges and the discovery result. The server still reports in German (as in export and log); the interface translates when showing them.
- Texts of the demo scenarios stay German.
- No change to data or configuration.
## [1.92.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.92.2) – 2026-12-31

Recheck after acknowledging with time limit / Prüfung nach dem Quittieren mit Zeitgrenze

- **Geräteprüfung nach dem Quittieren:** läuft jetzt mit denselben Grenzen wie die normale Abfrage (höchstens 120 s, höchstens 16 Abfragen gleichzeitig). Vorher konnte eine hängende Prüfung dazu führen, dass das Gerät bis zum Neustart nicht mehr abgefragt wurde.
- **Device check after acknowledging:** now runs with the same limits as regular polling (at most 120 s, at most 16 polls at a time). Before, a hanging check could stop the device from being polled until restart.
## [1.92.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.92.1) – 2026-12-31

Follow-up from the code review of v1.88.2–v1.91.0 / Nachtrag aus der Nachprüfung von v1.88.2–v1.91.0

- **Tresore:** Seit v1.88.2 löschte der Start den persönlichen Tresor jedes Besitzers, für den es kein Konto gibt. Fehlte die Benutzerliste nur (auth.json verloren oder aus einem älteren Stand zurückgelegt), waren die Zugangsdaten aller übrigen Benutzer unwiederbringlich weg. Solche Tresore werden jetzt beiseitegelegt (`vaults/<name>.json.verwaist-<Zeit>`) statt gelöscht und nach 30 Tagen endgültig entfernt; ein neues Konto gleichen Namens findet sie weiterhin nicht vor.
- **Benutzer löschen:** Der Tresor wird erst vernichtet, wenn feststeht, dass das Löschen erlaubt ist.
- **Vaults:** since v1.88.2 startup deleted the personal vault of every owner without an account. If the user list was merely missing (auth.json lost or put back from an older state), the credentials of all other users were gone for good. Such vaults are now set aside (`vaults/<name>.json.verwaist-<time>`) instead of deleted and removed for good after 30 days; a new account with the same name still does not find them.
- **Deleting users:** the vault is destroyed only once it is certain that the deletion is allowed.

## [1.92.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.92.0) – 2026-12-28

All texts in the chosen language (language check) / Alle Texte in der gewählten Sprache (Sprachprüfung)

- **Systemzustand** (Geräte & Überwachung und Statusseite): Die Zustandstexte („letzter Durchlauf vor 2 s“, „1 Empfänger aktiv“, Speicherplatz, Uhr, Benachrichtigungen, Zertifikate, Partner, Heartbeat) erscheinen jetzt in allen 11 Sprachen. Der Server liefert dazu eine Kennung mit Werten; Mails und Protokoll behalten den deutschen Text.
- **Terminal im eigenen Fenster:** Tooltips und Suchfeld werden übersetzt (vorher englisch bzw. deutsch).
- **Oberfläche:** Farbauswahl für Gruppen, Tooltips der Port-Weiterleitungen, Platzhalter (Name der Verbindung/Gruppe, OIDC-Client-Secret) und die Schrittleiste des Einrichtungsassistenten (Screenreader) sind übersetzt. Die Erklärung zu `PORT_AUTO` in der Konfiguration fehlte auf Italienisch, Polnisch, Spanisch, Tschechisch, Dänisch, Schwedisch, Finnisch und Niederländisch.
- **F1-Hilfe:** Der Absatz zum Anwendungsmenü bei der Linux-Installation fehlte auf Italienisch, Polnisch, Spanisch, Tschechisch, Dänisch, Schwedisch und Finnisch. Einzelne unübersetzte Begriffe auf Dänisch und „Active-active“ in sechs Sprachen nachgezogen.
- **Linux-Anwendungsmenü:** Name, Beschreibung und „Dienst neu starten“ in allen 11 Sprachen (vorher nur en/de/fr).
- Keine Änderung an Daten oder Konfiguration.
- **System health** (Devices & monitoring and status page): the state texts ("last run 2 s ago", "1 receiver active", disk space, clock, notifications, certificates, partner, heartbeat) now appear in all 11 languages. The server sends a code with values; mails and the log keep the German text.
- **Terminal in its own window:** tooltips and the search field are translated (were English or German).
- **Interface:** group colour choice, port forwarding tooltips, placeholders (connection/group name, OIDC client secret) and the setup wizard step bar (screen readers) are translated. The explanation of `PORT_AUTO` in the configuration was missing in Italian, Polish, Spanish, Czech, Danish, Swedish, Finnish and Dutch.
- **F1 help:** the paragraph about the application menu in the Linux installation was missing in Italian, Polish, Spanish, Czech, Danish, Swedish and Finnish. A few untranslated Danish terms and "Active-active" in six languages fixed.
- **Linux application menu:** name, description and "Restart service" in all 11 languages (were en/de/fr only).
- No change to data or configuration.

## [1.91.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.91.0) – 2026-12-28

Colours change after acknowledging an alert, everywhere / Farben ändern sich nach dem Quittieren eines Alarms überall

- **Quittieren prüft sofort neu:** Beim Quittieren (Hauptfenster, Geräteansicht und Statusanzeige) prüft AV Pilot das Gerät sofort erneut, höchstens etwa 30 Sekunden, und die Anzeige zeigt danach den aktuellen Zustand. Ist der Wert wieder in Ordnung, endet der Alarm; verlangt eine Regel mehrere gute Abfragen hintereinander, endet er erst danach.
- **Neue Stufe „Quittiert“ (blau mit Doppelhaken):** Sind alle offenen Alarme eines Geräts quittiert, wird es in der Statusanzeige (Gerätekacheln, LAN-Kacheln, Gesamtzeile, Alarmliste, Widgets „Gruppen“ und „AV-Standards“, auch an Anzeige-Links) blau statt rot/gelb. Ein neuer, nicht quittierter Alarm macht es wieder rot bzw. gelb.
- **Zustand bleibt sichtbar:** Die Quittierung überdeckt nie den Zustand. „Nicht erreichbar“ bleibt rot, „Erreichbar“ grün, jeweils mit Symbol und Text. Ein unerreichbares Gerät ohne quittierten Ausfall-Alarm (z. B. nicht überwacht) bleibt rot.
- **Offene Alarme auch außerhalb der Statusanzeige:** Gerätebaum, Seitenleiste, Geräteansicht und Inventarliste zeigen neben dem Erreichbarkeits-Punkt ein Alarm-Zeichen: rote Glocke (kritisch offen), gelbes Dreieck (Warnung offen), blauer Doppelhaken (quittiert). Bisher sah ein Gerät mit offenem Schwellwert-Alarm dort grün und „in Ordnung“ aus. Die Inventarliste hat dafür die Spalte „Alarm“ und die Summen „Alarm offen“ und „Quittiert“ (auch in CSV und PDF).
- Keine Änderung an Daten oder Konfiguration.
- **Acknowledging checks again right away:** when an alert is acknowledged (main window, device view and status display), AV Pilot checks the device again immediately, for at most about 30 seconds, and the view then shows the current state. If the value is fine again the alert ends; if a rule requires several good polls in a row, it ends after those.
- **New level "Acknowledged" (blue with double check):** when all open alerts of a device are acknowledged, it turns blue instead of red/yellow on the status display (device tiles, LAN tiles, overall line, alert list, widgets "Groups" and "AV standards", display links included). A new unacknowledged alert turns it red or yellow again.
- **State stays visible:** acknowledging never hides the state. "Unreachable" stays red, "Reachable" green, each with symbol and text. An unreachable device without an acknowledged outage alert (e.g. not monitored) stays red.
- **Open alerts outside the status display too:** device tree, sidebar, device view and inventory list show an alert mark next to the reachability dot: red bell (critical open), yellow triangle (warning open), blue double check (acknowledged). Until now a device with an open threshold alert looked green and fine there. The inventory list gains the column "Alert" and the totals "Alert open" and "Acknowledged" (also in CSV and PDF).
- No change to data or configuration.

## [1.90.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.90.0) – 2026-12-28

Consistent user guidance (user audit, findings 2–9) / Einheitliche Nutzerführung (Nutzeraudit, Punkte 2–9)

- **Eigene Dialoge statt Browser-Fenster:** Alle 55 Rückfragen und 11 Eingaben (Löschen, Passwort-Abfrage, Ordnername, Kopieren, Zielauswahl …) erscheinen jetzt als Dialoge der App, in der Sprache der Oberfläche, mit eindeutigen Knöpfen; Löschen und andere endgültige Schritte haben einen roten Knopf. Esc bricht ab, Enter bestätigt.
- **Benutzer bearbeiten:** ein Dialog mit Benutzername und Schalter „Konto aktiv“. Vorher fragte ein Browser-Fenster nach dem Status, und „Abbrechen“ deaktivierte den Benutzer.
- **Ungespeicherte Eingaben:** Esc, ×, „Abbrechen“ und ein Wechsel zu einem anderen Gerät fragen nach, bevor Änderungen in Verbindungen, Gruppen, Benutzern, Makros, Geräte-APIs, Einstellungen oder Gerätedaten verworfen werden.
- **Gerät anklicken:** zeigt das Gerät überall zuerst nur zum Ansehen; „Bearbeiten“ schaltet die Felder frei. Fenster und Geräteansicht haben dieselben Schnellaktionen (Verbinden, Weboberfläche, Geräteansicht, Daten bearbeiten).
- **Nur erlaubte Knöpfe:** Bearbeiten und Löschen erscheinen in der Seitenleiste nur noch bei Verbindungen und Gruppen, die man ändern darf (auch Strg+E und Entf). In der Alarmliste steht „Kein Recht“ statt eines Strichs; Firmware zeigt Nicht-Admins einen Hinweis „Nur lesen“.
- **Fehlermeldungen des Servers in der Sprache der Oberfläche:** rund 500 Meldungen (z. B. „Name darf nicht leer sein“) erscheinen jetzt in allen elf Sprachen, auch Statuszeilen im Terminal und in RDP/VNC. Das Prüfskript `scripts/i18n/server-messages.py --check` meldet neue Texte ohne Übersetzung in einer der Sprachen.
- **Persönliche Einstellungen an einem Ort:** Sprache jetzt im Nutzermenü neben Darstellung und Barrierefreiheit, dazu „Mein Konto“ (Passwort, Zwei-Faktor). Der Reiter „Persönlich“ in der Hilfe entfällt. In den Einstellungen springen Knöpfe zu Logging, Traps, Firmware, Sicherung und Benutzern; beim E-Mail-Server zeigen Knöpfe, wo die Empfänger für Trap- und Alarm-E-Mails eingestellt werden.
- **Hilfe:** Die Anleitungen in der F1-Hilfe tragen dieselben Nummern wie im Handbuch (docs/anleitungen) und stehen in dieser Reihenfolge.
- **Own dialogs instead of browser windows:** all 55 confirmations and 11 prompts (delete, password, folder name, copy, choose target …) are now app dialogs in the interface language with clear buttons; deleting and other final steps have a red button. Esc cancels, Enter confirms.
- **Edit user:** one dialog with user name and an “Account enabled” switch. Before, a browser window asked for the status and “Cancel” disabled the user.
- **Unsaved input:** Esc, ×, “Cancel” and switching to another device ask before changes to connections, groups, users, macros, device APIs, settings or device data are discarded.
- **Clicking a device:** shows the device everywhere first for viewing only; “Edit” unlocks the fields. Window and device view have the same quick actions (connect, web interface, device view, edit data).
- **Only permitted buttons:** edit and delete appear in the sidebar only for connections and groups you may change (also Ctrl+E and Delete). The alarm list shows “No right” instead of a dash; Firmware shows non-admins a “Read only” note.
- **Server error messages in the interface language:** about 500 messages (e.g. “Name must not be empty”) now appear in all eleven languages, including status lines in the terminal and in RDP/VNC. The check `scripts/i18n/server-messages.py --check` reports new texts missing a translation in any language.
- **Personal settings in one place:** language now in the user menu next to appearance and accessibility, plus “My account” (password, two-factor). The “Personal” tab in the help is gone. In Settings, buttons jump to logging, traps, firmware, backup and users; the e-mail server shows where the recipients of trap and alarm e-mails are set.
- **Help:** the guides in the F1 help have the same numbers as in the manual (docs/anleitungen) and are listed in that order.


## [1.89.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.89.0) – 2026-12-28

Free ports chosen automatically on port conflicts / Freie Ports bei Portkonflikten automatisch wählen

- **Automatische Portwahl:** Vor dem Start prüft AV Pilot die Ports von Weboberfläche, HTTPS (Modus both), TFTP, SFTP und SNMP-Trap-Empfänger. Ist ein Port von einer anderen App belegt, braucht er Administratorrechte, ist er schon für einen anderen eigenen Dienst vorgesehen oder sperren ihn Browser (nur Oberfläche), nimmt AV Pilot den bestmöglichen freien Port: Ausweichport vom letzten Start, dann die üblichen Ausweichports des Dienstes, dann einen kleinen Bereich. Ports unter 1024 und Ports verbreiteter Fremddienste werden nie gewählt. Werden TFTP/SFTP erst später gestartet und ist der Port inzwischen belegt, ziehen alle Instanzen gemeinsam auf einen freien Port um.
- **Einstellen von Hand bleibt möglich:** `PORT`, `TLS_PORT`, `TFTP_SERVER_PORT`, `SFTP_SERVER_PORT`, `SNMP_TRAP_PORT` gelten weiter, solange der Port frei ist. Neue Einstellung `PORT_AUTO` (Standard `on`); `off` = Ports genau wie eingestellt, Konflikte nur melden.
- **Einrichtungsassistent, neuer Schritt „Ports der Dienste“:** je Dienst eingestellter und tatsächlicher Port, der Grund einer Anpassung in verständlicher Sprache und was zu tun ist (z. B. Trap-Ziel an den Geräten); erklärt auch, warum AV Pilot schon im Standard nicht 443/80, 22, 69 und 162 nutzt. Neue Anpassungen öffnen den Assistenten bei diesem Schritt erneut, bis ein Admin sie bestätigt. Texte in allen elf Sprachen.
- **Belegter Port der Oberfläche:** AV Pilot beendet sich nicht mehr still mit Exit-Code 0, sondern mit Fehlermeldung (Hinweis auf `PORT_AUTO`/anderen Port) im Log und Exit-Code 1.
- Ergebnis in `/data/ports.json` (auch für `av-pilot healthcheck`), Einträge `ports.changed`/`ports.conflict` im App-Log; Firmware-Aufträge, Download-Adressen, Desktop-Menü-Adresse nutzen den tatsächlichen Port.
- **Automatic port choice:** before starting, AV Pilot checks the ports of the web interface, HTTPS (mode both), TFTP, SFTP and the SNMP trap receiver. If a port is used by another app, needs administrator rights, is already set for another own service or is blocked by browsers (interface only), AV Pilot takes the best free port: the replacement port of the last start, then the usual replacement ports of the service, then a small range. Ports below 1024 and ports of common third-party services are never chosen. If TFTP/SFTP start later and the port has been taken meanwhile, all instances move to a free port together.
- **Setting ports by hand stays possible:** `PORT`, `TLS_PORT`, `TFTP_SERVER_PORT`, `SFTP_SERVER_PORT`, `SNMP_TRAP_PORT` still apply as long as the port is free. New setting `PORT_AUTO` (default `on`); `off` = use the ports exactly as set and only report conflicts.
- **Setup wizard, new step "Ports of the services":** per service the set and the actual port, the reason for a change in plain words and what to do (e.g. trap target on the devices); also explains why AV Pilot does not use 443/80, 22, 69 and 162 even by default. New changes reopen the wizard at this step until an admin confirms them. Texts in all eleven languages.
- **Interface port in use:** AV Pilot no longer exits silently with exit code 0, but with an error message (hint to `PORT_AUTO`/another port) in the log and exit code 1.
- Result in `/data/ports.json` (also for `av-pilot healthcheck`), entries `ports.changed`/`ports.conflict` in the app log; firmware jobs, download addresses and the desktop menu address use the actual port.
## [1.88.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.88.2) – 2026-12-28

Security hardening before the first public release / Sicherheitshärtung vor dem ersten öffentlichen Release

- **Benutzer löschen/umbenennen:** Verbindungen, Schlüssel, Makros und Ordner eines gelöschten Benutzers gehen an den löschenden Admin, der persönliche Tresor wird entfernt; beim Umbenennen ziehen Besitz und Tresor mit. Einträge, deren Besitzer es nicht mehr gibt, gehen beim Start einmalig an den ersten Admin (Audit-Eintrag `owner.release`).
- **Login-Bremse:** Die Sperre je Benutzer gilt jetzt pro Absenderadresse (Web und SFTP). Die Grenze je Adresse bleibt.
- **`/healthz`:** Einzelheiten (Version, Aufgaben, Partner, Inventar) nur noch für angemeldete Admins; ohne Anmeldung wie bisher Zustand und Namen der Prüfungen. Der Docker-HEALTHCHECK (`/health`) ist nicht betroffen.
- **Trap-Weiterleitung an den Partner (PEER_TRAPS=relay):** nur noch Pakete, die die Eingangsprüfung bestanden haben, und höchstens 8 Weiterleitungen gleichzeitig. Empfangsfehler am Trap-Port drehen nicht mehr ohne Pause.
- **Einmal-Tickets:** WebSocket-/Download-Tickets und der Anmelde-Code der OIDC-Anmeldung sind getrennte Arten.
- **Weiterleitungen:** `/api/forwards` zeigt nur Weiterleitungen von Verbindungen, die der Benutzer sehen darf.
- **Dateirechte:** Der Prozess legt neue Dateien nur für den eigenen Benutzer an (umask 077); vorhandene Unterverzeichnisse und SQLite-Begleitdateien im Datenverzeichnis werden beim Start angepasst.
- **Selbstsigniertes Zertifikat:** neu erzeugte Zertifikate gelten 10 Jahre (vorher 1975 bis 4096) und werden nach 9 Jahren beim Start erneuert. Vorhandene Zertifikate bleiben, bis sich die Adressen ändern.
- **Redundanz:** Partner-Anfragen mit der eigenen Knoten-ID werden abgewiesen (außer dem Heartbeat, der die doppelte ID meldet).
- **SSH-CA:** Der Anmeldename `root` wird nicht mehr automatisch zum Principal (weiter möglich über eine Rolle). Das Einrichtungsskript legt seine Zwischendatei neben der sshd-Konfiguration an statt in `/tmp`.
- **Linux-Pakete:** zusätzliche systemd-Härtung (Kernel-, cgroup- und Namespace-Schutz, UMask 0077); `install-desktop.sh` ohne Zwischendatei in `/tmp`.
- **`security.txt`:** nur noch der vertrauliche Meldeweg.
- **Build:** Fremd-Actions auf Commit-Hashes festgelegt, `security.yml` mit Leserechten, rustup und nfpm mit Prüfsumme.
- **Deleting/renaming users:** connections, keys, macros and folders of a deleted user pass to the deleting admin, the personal vault is removed; on rename, ownership and vault move along. Entries whose owner no longer exists pass to the first admin once at startup (audit entry `owner.release`).
- **Login throttling:** the per-user lock now applies per source address (web and SFTP). The per-address limit stays.
- **`/healthz`:** details (version, tasks, partner, inventory) only for signed-in admins; without sign-in still state and names of the checks. The Docker HEALTHCHECK (`/health`) is not affected.
- **Trap relay to the partner (PEER_TRAPS=relay):** only packets that passed the intake check, and at most 8 relays at a time. Receive errors on the trap port no longer spin without a pause.
- **One-time tickets:** WebSocket/download tickets and the OIDC sign-in code are separate kinds.
- **Forwards:** `/api/forwards` lists only forwards of connections the user may see.
- **File permissions:** the process creates new files for its own user only (umask 077); existing subdirectories and SQLite side files in the data directory are adjusted at startup.
- **Self-signed certificate:** newly created certificates are valid for 10 years (was 1975 to 4096) and are renewed at startup after 9 years. Existing certificates stay until the addresses change.
- **Redundancy:** partner requests carrying the node's own ID are rejected (except the heartbeat, which reports the duplicate ID).
- **SSH CA:** the sign-in name `root` no longer becomes a principal automatically (still possible via a role). The setup script keeps its intermediate file next to the sshd configuration instead of in `/tmp`.
- **Linux packages:** additional systemd hardening (kernel, cgroup and namespace protection, UMask 0077); `install-desktop.sh` without an intermediate file in `/tmp`.
- **`security.txt`:** only the confidential reporting channel.
- **Build:** third-party actions pinned to commit hashes, `security.yml` with read permissions, rustup and nfpm verified by checksum.

## [1.88.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.88.1) – 2026-12-28

Fixes from the code review before the first public release / Korrekturen aus dem Code Review vor dem ersten öffentlichen Release

- **SVSI:** Eine XML-Antwort ohne Modell und Seriennummer (auch ein einzelnes Discovery-Paket an UDP 50019) ließ die Auswertung abstürzen: Der Discovery-Scan brach ab, das Gerät wurde nicht mehr überwacht. Behoben, mit Testfall.
- **TFTP:** Firmware mit mehr als 65535 Blöcken (ab etwa 32 MB bei Blockgröße 512) wurde nach Block 65535 abgebrochen und trotzdem als „abgeschlossen“ protokolliert. Die Blocknummer zählt jetzt bei 0 weiter, wie es gängige TFTP-Clients erwarten. Größte Datei jetzt 512 MB wie beim Upload (vorher 256 MB).
- **Lizenzen:** Neue Datei `THIRD-PARTY-LICENSES.txt` mit den Lizenz- und Urheberhinweisen aller enthaltenen Fremdkomponenten (Rust-Bibliotheken, OpenSSL, libssh2, xterm.js, qrcode-generator, Lucide). Sie liegt im Container-Image unter `/licenses/`, in den Linux-Paketen unter `/usr/share/doc/av-pilot/` und ist in der Oberfläche unter Hilfe → Info verlinkt (`/third-party-licenses.txt`). Fehlende Lizenztexte für xterm.js, das Fit-Addon und qrcode-generator in `static/vendor/` ergänzt.
- **Firmware-Installation:** Ein SSH-Befehl, der viel auf die Fehlerausgabe schreibt, blieb bis zum Zeitlimit hängen; Fehlerzeilen erscheinen jetzt laufend im Protokoll (ohne den Vorsatz `[stderr]`). Das Protokoll wird höchstens einmal pro Sekunde gespeichert statt je Zeile, die Namensauflösung blockiert andere Aufträge nicht mehr. Ein intern abgebrochener Auftrag wird als fehlgeschlagen beendet und belegt keinen Platz mehr. Antworten von Geräten werden schon beim Lesen begrenzt.
- **TFTP:** Doppelte oder fremde Pakete lösen kein erneutes Senden mehr aus; meldet das Gerät einen Fehler, endet die Übertragung sofort. Kurze Pause bei dauerhaftem Empfangsfehler.
- **Stream-Player-Helfer:** Linux/macOS lehnte SDP-Beschreibungen mit Umlauten im Namen ab; Windows öffnete Streams nicht, deren Name mit `\` endet. Die Helfer-Pakete bitte neu herunterladen.
- **Wiederherstellung:** Wird das Einspielen einer Sicherung unterbrochen (Stromausfall), setzt der nächste Start fort, statt den Zwischenstand zu verwerfen.
- **Zugriffsliste `WEB_ALLOW`:** Eine nicht lesbare Client-Adresse wird abgewiesen. Scheitert der Firmware-Download eines Geräts an der Liste, steht das jetzt im Log.
- **SSH-CA-Einrichtungsskript:** erkennt vorhandene Einträge auch hinter Tabulatoren.
- **SVSI:** an XML reply without model and serial number (even a single discovery packet to UDP 50019) crashed the parser: the discovery scan aborted and the device was no longer monitored. Fixed, with a test.
- **TFTP:** firmware with more than 65535 blocks (from about 32 MB at block size 512) was cut off after block 65535 and still logged as "done". The block number now continues at 0, as common TFTP clients expect. Largest file is now 512 MB as for uploads (was 256 MB).
- **Licences:** new file `THIRD-PARTY-LICENSES.txt` with the licence and copyright notices of all third-party components (Rust libraries, OpenSSL, libssh2, xterm.js, qrcode-generator, Lucide). It ships in the container image under `/licenses/`, in the Linux packages under `/usr/share/doc/av-pilot/` and is linked in the UI under Help → About (`/third-party-licenses.txt`). Added the missing licence texts for xterm.js, the fit addon and qrcode-generator in `static/vendor/`.
- **Firmware installation:** an SSH command writing a lot to standard error hung until the timeout; error lines now appear in the log as they arrive (without the `[stderr]` prefix). The log is saved at most once per second instead of per line, name resolution no longer blocks other jobs. A job that aborts internally ends as failed and no longer occupies a slot. Device responses are limited while reading.
- **TFTP:** duplicate or foreign packets no longer trigger a resend; if the device reports an error, the transfer ends at once. Short pause on a persistent receive error.
- **Stream player helper:** Linux/macOS rejected SDP descriptions with non-ASCII characters in the name; Windows failed to open streams whose name ends with `\`. Please download the helper packages again.
- **Restore:** if applying a backup is interrupted (power loss), the next start resumes instead of discarding the intermediate state.
- **Access list `WEB_ALLOW`:** an unreadable client address is rejected. If a device's firmware download fails because of the list, the log now says so.
- **SSH CA setup script:** also recognises existing entries behind tabs.

## [1.88.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.88.0) – 2026-12-28

Libraries, terminal and build image updated (stage 3) / Bibliotheken, Terminal und Build-Image aktualisiert (Stufe 3)

- **Terminal:** xterm.js 6.0.0 (vorher 5.5.0) mit addon-fit 0.11.0; addon-search 0.16.0 passt jetzt zur Terminal-Version. Bedienung unverändert.
- **TOTP-QR-Code:** qrcode-generator 2.0.4 (vorher 1.4.4).
- **HTTP-Aufrufe** (Geräte-APIs, OIDC, Handbücher, Active-Active, Webhooks): reqwest 0.13. Öffentliche HTTPS-Zertifikate werden jetzt gegen die Zertifizierungsstellen des Systems geprüft statt gegen eine eingebaute Liste, wie schon beim Mailversand (im Container-Image und in den Linux-Paketen enthalten).
- **Speicher-Allokator im Container-Image:** mimalloc 3 (vorher 0.1 mit mimalloc 2). Lastvergleich siehe Pull Request.
- **Build-Image** `rust:1-trixie` (Debian 13, neueres musl) und **Laufzeit-Image** `distroless/static-debian13:nonroot`, beide per Digest festgelegt.
- Keine Änderung an Daten oder Konfiguration.
- **Terminal:** xterm.js 6.0.0 (was 5.5.0) with addon-fit 0.11.0; addon-search 0.16.0 now matches the terminal version. Usage unchanged.
- **TOTP QR code:** qrcode-generator 2.0.4 (was 1.4.4).
- **HTTP calls** (device APIs, OIDC, manuals, active-active, webhooks): reqwest 0.13. Public HTTPS certificates are now checked against the system's certificate authorities instead of a built-in list, as mail delivery already did (included in the container image and the Linux packages).
- **Memory allocator in the container image:** mimalloc 3 (was 0.1 with mimalloc 2). Load comparison see pull request.
- **Build image** `rust:1-trixie` (Debian 13, newer musl) and **runtime image** `distroless/static-debian13:nonroot`, both pinned by digest.
- No change to data or configuration.

## [1.87.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.87.1) – 2026-12-28

Device view uses the full window width / Geräteansicht nutzt die volle Fensterbreite

- **Geräteansicht:** Die Geräte-Tabs im Hauptfenster (Verfügbarkeit, Aktuelle Werte, Messwerte & Schwellen) nutzen jetzt die ganze Breite des Fensters statt höchstens 1280 Pixel. Verbindungs-Tabs (Terminal, SFTP, Remote-Desktop) nutzten die volle Breite schon.
- **Device view:** device tabs in the main window (availability, current values, metrics & thresholds) now use the whole window width instead of at most 1280 pixels. Connection tabs (terminal, SFTP, remote desktop) already used the full width.

## [1.87.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.87.0) – 2026-12-26

Libraries on current major versions (stage 2) / Bibliotheken auf aktuellen Hauptversionen (Stufe 2)

- **SFTP-Server/SSH:** russh 0.67.1.
- **Datenbank:** rusqlite 0.44 mit SQLite 3.55.0 (vorher 3.54.1). Vorhandene Datenbanken bleiben unverändert nutzbar.
- **OIDC:** jsonwebtoken 12 (Krypto über aws-lc-rs, das schon für SSH eingebaut ist). Behebt die Dependabot-Warnung GHSA-h395-gr6q-cpjc (mittel): falsch typisierte Zeit-Claims (`exp`/`nbf`) wurden in Version 9 übersprungen statt abgelehnt; ausnutzbar nur mit einem vom Identitätsanbieter signierten Token.
- **Netzwerk:** socket2 0.6.
- **SIEM-Webhook:** sendet jetzt über reqwest wie alle anderen HTTP-Aufrufe; die Bibliothek ureq ist entfernt. Verhalten gleich (POST JSON, 1,5 s Zeitlimit, im Hintergrund).
- Doppelt eingebaute Bibliotheksversionen: 49 → 45.
- **IronRDP bleibt vorerst auf 0.14/0.13:** Die neue Version 0.15 bricht die Anmeldung an xrdp-Servern ab (Lizenzphase, Test PROTO-RDP-01); Umstellung, sobald IronRDP das behebt.
- **SFTP server/SSH:** russh 0.67.1.
- **Database:** rusqlite 0.44 with SQLite 3.55.0 (was 3.54.1). Existing databases keep working unchanged.
- **OIDC:** jsonwebtoken 12 (crypto via aws-lc-rs, which is already built in for SSH). Fixes Dependabot alert GHSA-h395-gr6q-cpjc (medium): wrongly typed time claims (`exp`/`nbf`) were skipped instead of rejected in version 9; exploitable only with a token signed by the identity provider.
- **Network:** socket2 0.6.
- **SIEM webhook:** now sent via reqwest like all other HTTP calls; the ureq library is removed. Same behavior (POST JSON, 1.5 s timeout, in the background).
- Library versions built in twice: 49 → 45.
- **IronRDP stays at 0.14/0.13 for now:** the new version 0.15 aborts sign-in to xrdp servers (licensing phase, test PROTO-RDP-01); will move once IronRDP fixes this.

## [1.86.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.86.2) – 2026-12-26

Libraries and build tools updated (stage 1) / Bibliotheken und Build-Werkzeuge aktualisiert (Stufe 1)

- **Rust-Bibliotheken:** `cargo update` auf die neuesten verträglichen Versionen (24 Pakete), u. a. tokio 1.55.0, ssh-key 0.7.1, uuid 1.30.0, p12-keystore 0.4.4, libc 0.2.192. Keine Codeänderung, keine sichtbare Änderung.
- **Build-Image:** `rust:1-bookworm` auf den aktuellen Digest (neuester Rust-Compiler). Laufzeit-Image distroless/static-debian12 war schon aktuell.
- **GitHub Actions:** actions/checkout v7, actions/upload-artifact v7, actions/download-artifact v8, actions/setup-node v7 (Node-24-Laufzeit statt der auslaufenden Node 20).
- **Dependabot:** schlägt openssl-src 400.1.0 (OpenSSL 4.1.0, offene Moderate-CVEs) nicht mehr vor; OpenSSL bleibt auf 4.0.4.
- **Rust libraries:** `cargo update` to the newest compatible versions (24 packages), e.g. tokio 1.55.0, ssh-key 0.7.1, uuid 1.30.0, p12-keystore 0.4.4, libc 0.2.192. No code change, nothing visible.
- **Build image:** `rust:1-bookworm` moved to the current digest (newest Rust compiler). The runtime image distroless/static-debian12 was already current.
- **GitHub Actions:** actions/checkout v7, actions/upload-artifact v7, actions/download-artifact v8, actions/setup-node v7 (Node 24 runtime instead of the expiring Node 20).
- **Dependabot:** no longer proposes openssl-src 400.1.0 (OpenSSL 4.1.0, open Moderate CVEs); OpenSSL stays at 4.0.4.

## [1.86.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.86.1) – 2026-12-23

align-app.json shows the default login only while it is valid / align-app.json nennt das Standardkonto nur, solange es gilt

- **`FIRST_LOGIN` in `align-app.json`:** Bisher stand dort immer „admin / password“, auch nachdem das Passwort längst geändert war. Jetzt nennt der Eintrag das Standardkonto nur, solange ein aktives lokales Konto noch das Standardpasswort hat; danach steht dort „Standardpasswort bereits geändert – mit eigenem Konto anmelden“. Die Datei wird beim Start und sofort nach einem Passwortwechsel neu geschrieben (nur wenn sich der Hinweis ändert).
- **Tests:** Unit-Test `align_info_first_login_follows_password_state`, API-HUB-05 neu.
- **`FIRST_LOGIN` in `align-app.json`:** it always showed "admin / password", even long after the password had been changed. It now names the default account only while an active local account still has the default password; afterwards it reads that the default password has been changed and to sign in with your own account. The file is rewritten at start and right after a password change (only when the hint changes).
- **Tests:** unit test `align_info_first_login_follows_password_state`, API-HUB-05 new.

## [1.86.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.86.0) – 2026-12-23

User menu with appearance and accessibility mode / Nutzermenü mit Darstellung und Barrierefreiheits-Modus

- **Nutzermenü:** Rechts in der Kopfleiste ersetzt ein Nutzermenü (Personen-Symbol mit Benutzername) die drei Hell/Dunkel-Schalter. Darin: **Darstellung** fest auf *Hell*, *Dunkel* oder *Wie System*, Schalter **Barrierefreiheits-Modus** und ein Weg zu Sprache und weiteren Einstellungen (Hilfe → Persönlich). Alles wird wie bisher am Benutzerkonto gespeichert (`ui_a11y` neu in `/api/auth/status` und `PUT /api/auth/prefs`), bei offenem Zugang nur im Browser.
- **Barrierefreiheits-Modus** (wirkt nur für Benutzer, die ihn einschalten): hohe Kontraste in hellem und dunklem Design (u. a. Hauptknöpfe, rote Texte, AV-Abzeichen, Log-Stufen), deutliche Feldränder, dicker Fokusrahmen; Terminal für Screenreader lesbar (xterm `screenReaderMode`, auch im abgelösten Fenster); Bearbeiten/Löschen/SFTP in der Verbindungsliste immer sichtbar; Klickflächen mindestens 28 × 28 px; Gerätezustand auch über die Form (Kreis/Raute/Ring); keine Animationen; Dialoge setzen den Fokus hinein, halten ihn beim Tabben und geben ihn beim Schließen zurück; Reiter offener Sitzungen per Tab erreichbar (←/→, Enter, Entf).
- **Für alle, unsichtbar:** Dialoge mit `role="dialog"`, `aria-modal` und Titel, benannte Felder (Einstellungen, Wiederherstellen, Filter), Sitzungsreiter als `tablist`/`tab`, Meldungen (`role="status"`) und Anmeldefehler (`role="alert"`) werden angesagt; Anmeldefehler im hellen Design lesbar; `prefers-reduced-motion` wird beachtet.
- Prüfung mit axe-core 4.14 (WCAG 2.2 AA): im Modus keine Kontrastfehler mehr in Hauptansicht und Dialogen, hell wie dunkel. Texte und Hilfe (F1) in allen elf Sprachen, Anleitung 30 erweitert.
- **Tests:** UI-07 (Nutzermenü), UI-39 (Modus, Dialog-Fokus, Ansagen) neu, API-PREFS-01 und Unit-Test um `a11y` erweitert.
- **User menu:** on the right of the top bar a user menu (person icon with user name) replaces the three light/dark buttons. It holds **Appearance** fixed to *Light*, *Dark* or *Like OS*, the **Accessibility mode** switch and a way to language and more settings (Help → Personal). Everything is saved with the user account as before (`ui_a11y` new in `/api/auth/status` and `PUT /api/auth/prefs`), with open access only in the browser.
- **Accessibility mode** (only for users who switch it on): high contrast in light and dark design, clear field borders, thick focus outline; terminal readable by screen readers (xterm `screenReaderMode`, also in the detached window); edit/delete/SFTP in the connection list always visible; click targets at least 28 × 28 px; device state also shown by shape (circle/diamond/ring); no animations; dialogs move focus inside, keep it while tabbing and return it on close; tabs of open sessions reachable with Tab (←/→, Enter, Delete).
- **For everyone, invisible:** dialogs with `role="dialog"`, `aria-modal` and title, named fields (settings, restore, filters), session tabs as `tablist`/`tab`, messages (`role="status"`) and sign-in errors (`role="alert"`) are announced; sign-in error readable in the light design; `prefers-reduced-motion` is honored.
- Checked with axe-core 4.14 (WCAG 2.2 AA): in the mode no contrast errors left in the main view and dialogs, light and dark. Texts and help (F1) in all eleven languages, guide 30 extended.
- **Tests:** UI-07 (user menu), UI-39 (mode, dialog focus, announcements) new, API-PREFS-01 and unit test extended with `a11y`.

## [1.85.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.85.0) – 2026-12-23

Password change: live comparison of the repeat field, eye for 30 seconds / Passwortwechsel: Live-Vergleich der Wiederholung, Auge für 30 Sekunden

- **Vergleich der Wiederholung:** Unter jedem Feld „Neues Passwort wiederholen“ steht beim Tippen sofort, ob beide Eingaben übereinstimmen (✓ grün) oder nicht (✗ rot), in beiden Passwortwechsel-Fenstern (erzwungen und Sicherheit → Mein Konto), bei Benutzer anlegen, Passwort zurücksetzen sowie bei CA- und Sicherungs-Passphrasen.
- **Auge für 30 Sekunden:** Das Augen-Symbol zeigt ein Passwort jetzt höchstens 30 Sekunden im Klartext, danach wird es automatisch wieder verdeckt; ein zweiter Klick verdeckt sofort. Gilt für alle Passwortfelder mit Auge. Für Screenreader meldet das Auge seinen Zustand (`aria-pressed`).
- **Admin: Passwort zurücksetzen** öffnet ein eigenes Fenster mit neuem Passwort, Wiederholung, Vergleich und Augen statt zweier Browser-Abfragen; Speichern erst, wenn beide übereinstimmen. **Benutzer anlegen** hat jetzt ebenfalls Augen.
- **Tests:** UI-38.
- **Repeat comparison:** below every "Repeat new password" field you see while typing whether both entries match (✓ green) or not (✗ red), in both password change windows (forced and Security → My account), when creating a user, resetting a password and for CA and backup passphrases.
- **Eye for 30 seconds:** the eye icon now shows a password in plain text for at most 30 seconds, then hides it again automatically; a second click hides it at once. Applies to all password fields with an eye. For screen readers the eye reports its state (`aria-pressed`).
- **Admin: Reset password** opens its own window with new password, repeat, comparison and eyes instead of two browser prompts; saving only once both match. **Create user** now has eyes too.
- **Tests:** UI-38.

## [1.84.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.84.0) – 2026-12-23

Watch device streams in VLC, player helper per system / Streams von Geräten in VLC ansehen, Player-Helfer je System

- **Streams ansehen:** neuer Reiter **Streams** je Gerät in Geräte & Überwachung. Streams kommen aus NMOS-Sendern (IS-04 mit SDP), ONVIF-Profilen (RTSP, mit dem Login aus dem Reiter Zugang), SAP/SDP-Ankündigungen der Discovery, NDI-Namen oder werden von Hand eingetragen (rtsp, rtsps, rtmp, rtmps, srt, rtp, udp, http, https, mms oder SDP-Text). **Am Gerät suchen** fragt NMOS/ONVIF/NDI ab. Benutzername und Passwort stehen nie in einer Stream-Adresse.
- **VLC bevorzugt:** Für jeden Stream prüft AV Pilot, ob VLC ihn abspielen kann (Formate aus der SDP-Beschreibung bzw. Adresse: z. B. H.264, AES67/L24 ja; ST 2110-20, JPEG XS, NDI nein, mit Grund). **Mit VLC abspielen** öffnet den Stream in VLC auf dem eigenen Rechner; ohne Helfer als .sdp-/.m3u-Datei oder Adresse kopieren.
- **Player-Helfer:** Die App erkennt Windows, macOS oder Linux und bietet den passenden Helfer als ZIP mit Installer an (Doppelklick, keine Administratorrechte). Er meldet sich für `avpilot-play:`-Links an, startet VLC mit festen Optionen und bietet VLC zum Installieren an, wenn es fehlt (winget, Homebrew, Paketverwaltung). Windows- und macOS-Helfer sind noch nicht auf echten Rechnern erprobt.
- Demo „Leitstelle“ mit Streams an Encodern und Kameras. Texte und Hilfe (F1) in allen elf Sprachen, neue Anleitung 35.
- **Tests:** API-STREAM-01 bis -05 (u. a. NMOS/ONVIF-Simulator, Linux-Helfer mit Ersatz-VLC), 7 neue Unit-Tests.
- **Watch streams:** new **Streams** tab per device in Devices & monitoring. Streams come from NMOS senders (IS-04 with SDP), ONVIF profiles (RTSP, using the login from the Access tab), SAP/SDP announcements from Discovery, NDI names, or are entered manually (rtsp, rtsps, rtmp, rtmps, srt, rtp, udp, http, https, mms or SDP text). **Search on device** queries NMOS/ONVIF/NDI. User names and passwords are never kept in a stream address.
- **VLC preferred:** for each stream AV Pilot checks whether VLC can play it (formats from the SDP description or address: e.g. H.264, AES67/L24 yes; ST 2110-20, JPEG XS, NDI no, with reason). **Play with VLC** opens the stream in VLC on your own computer; without the helper as an .sdp/.m3u file or copy the address.
- **Player helper:** the app detects Windows, macOS or Linux and offers the matching helper as a ZIP with installer (double-click, no admin rights). It registers for `avpilot-play:` links, starts VLC with fixed options and offers to install VLC if missing (winget, Homebrew, package manager). The Windows and macOS helpers have not yet been tried on real computers.
- Demo "Leitstelle" with streams on encoders and cameras. Texts and help (F1) in all eleven languages, new guide 35.
- **Tests:** API-STREAM-01 to -05 (incl. NMOS/ONVIF simulator, Linux helper with stand-in VLC), 7 new unit tests.

## [1.83.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.83.0) – 2026-12-22

App no longer hangs under load (Align Controller), database relieved / App hängt unter Last nicht mehr (Align Controller), Datenbank entlastet

- **Hänger behoben:** Auf dem Align Controller blieb AV Pilot beim Laden von Demo-Szenarien dauerhaft stehen (Status „Degraded“, keine neuen Messwerte, Oberfläche ohne Antwort). Ursache war eine Sperren-Verklemmung: Die Geräteliste hielt eine Lesesperre auf das Inventar und sperrte im selben Thread erneut, während das Laden schreiben wollte. Die Geräteliste kopiert jetzt kurz und gibt die Sperre sofort frei; die Geheimnis-Flags liest sie außerhalb des Webservers. In Debug-Builds (allen Tests) fällt jedes erneute Sperren im selben Thread sofort auf; die Prüfung des ganzen Codes fand keine weitere Stelle.
- **Datenbank:** eigene Leseverbindungen (WAL) für alle Abfragen der Oberfläche, Statusseite und Auswertungen – Lesen wartet nicht mehr auf Schreiben. Abfrage-Ergebnisse werden gepuffert und einmal pro Sekunde (bzw. ab 500 Zeilen) in einer Transaktion geschrieben statt je Gerät einzeln. Der Demo-Verlauf wird in Blöcken zu 2000 Zeilen geschrieben, dazwischen laufen Poller und Oberfläche weiter; bricht das Laden ab, wird das Szenario wieder entfernt.
- **Anmeldung:** Die Schlüsselableitung (PBKDF2) beim Entsperren des Tresors läuft nicht mehr unter der Sperre der Benutzerdaten, damit andere Anfragen bei einer Anmeldung nicht warten.
- **Tests:** neuer Lasttest API-DEMO-04 (alle Szenarien mit einem Tokio-Worker, parallele Lese-Anfragen; längste Antwort von `/health` 35 ms), 1 neuer Unit-Test.
- **Hang fixed:** on the Align Controller AV Pilot stopped for good while demo scenarios were loading (status "Degraded", no new readings, UI not answering). The cause was a lock deadlock: the device list held a read lock on the inventory and locked it again on the same thread while loading wanted to write. The device list now copies briefly and releases the lock at once; it reads the secret flags outside the web server. Debug builds (all tests) now catch any re-locking on the same thread immediately; a review of the whole code found no further case.
- **Database:** separate read connections (WAL) for all queries of the UI, status page and evaluations – reading no longer waits for writing. Poll results are buffered and written once per second (or from 500 rows) in one transaction instead of one per device. Demo history is written in blocks of 2000 rows, the poller and UI keep running in between; if loading fails, the scenario is removed again.
- **Sign-in:** key derivation (PBKDF2) when unlocking the vault no longer runs under the user-data lock, so other requests don't wait during a sign-in.
- **Tests:** new load test API-DEMO-04 (all scenarios with one Tokio worker, parallel read requests; longest `/health` answer 35 ms), 1 new unit test.

## [1.82.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.82.0) – 2026-12-21

Setup wizard for admins / Einrichtungsassistent für Admins

- **Einrichtungsassistent:** öffnet sich für Admins nach der ersten Anmeldung (nach dem Passwortwechsel) und zeigt die Rahmenbedingungen (Version, Betrieb im Align AppHub, Netzwerkmodus, feste Obergrenze 500 Geräte, freier Speicher, Sitzungsdauer, Sicherung bei Updates) und neun Schritte: zweiter Admin + 2FA, externe Sicherung, E-Mail-Alarme, Netzwerk, Geräte, Überwachung, Traps, Extras. Den Stand je Schritt erkennt die App selbst (erledigt / teilweise / offen); Hinweis-Schritte lassen sich abhaken. Jede Aktion öffnet den passenden Dialog, eine Leiste führt zurück. „Nicht mehr automatisch anzeigen“, jederzeit wieder unter Einstellungen → Weitere Einstellungen in der App.
- Das Herunterladen oder Kopieren einer Komplett-Sicherung wird als externe Sicherung vermerkt. Neue API `GET/PUT /api/setup` (nur Admins), Fortschritt in `setup-wizard.json`. Texte und Hilfe (F1) in allen elf Sprachen, neue Anleitung 34.
- **Tests:** API-SETUP-01 bis -06, UI-37, UI-01 erweitert, 4 neue Unit-Tests.
- **Setup wizard:** opens for admins after the first sign-in (after the password change) and shows the operating conditions (version, running in the Align AppHub, network mode, fixed cap of 500 devices, free space, session lifetime, backup on updates) and nine steps: second admin + 2FA, external backup, e-mail alerts, network, devices, monitoring, traps, extras. The app detects the state of each step itself (done / partly / open); hint steps can be ticked off. Each action opens the matching dialog, a bar leads back. "Do not show automatically", reopen any time under Settings → More settings in the app.
- Downloading or copying a full backup is noted as an external backup. New API `GET/PUT /api/setup` (admins only), progress in `setup-wizard.json`. Texts and help (F1) in all eleven languages, new guide 34.
- **Tests:** API-SETUP-01 to -06, UI-37, UI-01 extended, 4 new unit tests.

## [1.81.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.81.0) – 2026-12-21

Versions and variants of AV standards in Discovery / Versionen und Varianten der AV-Standards in der Discovery

- **Versionen und Varianten:** Discovery und Gerät zeigen neben dem Standard, soweit das Gerät es verrät, die Version bzw. Variante (Zusatz im Abzeichen, Tooltip mit Quelle, Stammdaten „Versionen/Varianten“): **NDI** 5/6 bzw. SDK-Version, NDI|HX/HX2/HX3, NDI Bridge (TCP 5990), NDI Discovery Server (TCP 5959); **Dante** AES67-Modus, Dante Domain Manager, Plattform (Brooklyn, Ultimo …) und Firmware aus mDNS-TXT; **AVB** Milan oder ohne Milan-Hinweis; **ST 2110**-20/-22/-30/-31/-40 aus SDP und IS-04-Flows; **NMOS** IS-04-Rolle und -Versionen, IS-05/-07/-08/-11/-12/-14 mit Version, HTTPS/IS-10; **ONVIF** Profil S/T/G/M/Q/C/A/D; **PJLink** Class 1/2; **PTP** Profil ST 2059-2 / AES67 / Default / 802.1AS (geschätzt) und PTPv2.1; **RDM** über Art-Net bzw. RDMnet; **Art-Net** 4, 3/4 oder I/II; **KNX** Tunneling, Routing, IP Secure.
- Neu übernommene Angaben ersetzen je Standard die alten. Demo-Szenarien zeigen Beispiel-Varianten. Hilfe (F1) in allen elf Sprachen, Referenz und Anleitung 4 ergänzt.
- **Tests:** neuer Simulator `variant_sim.py` (Netz 10.82.0.0/24), SIM-VAR-01 bis -07, SIM-MORE-01/-02/-04 erweitert, 9 neue Unit-Tests. Bisher nur mit Simulatoren getestet, nicht mit echter Hardware.
- **Versions and variants:** Discovery and the device show the version or variant next to the standard where the device reveals it (addition in the badge, tooltip with source, master data "Versions/variants"): **NDI** 5/6 or SDK version, NDI|HX/HX2/HX3, NDI Bridge (TCP 5990), NDI Discovery Server (TCP 5959); **Dante** AES67 mode, Dante Domain Manager, platform (Brooklyn, Ultimo …) and firmware from mDNS TXT; **AVB** Milan or no Milan hint; **ST 2110**-20/-22/-30/-31/-40 from SDP and IS-04 flows; **NMOS** IS-04 role and versions, IS-05/-07/-08/-11/-12/-14 with version, HTTPS/IS-10; **ONVIF** profile S/T/G/M/Q/C/A/D; **PJLink** Class 1/2; **PTP** profile ST 2059-2 / AES67 / default / 802.1AS (estimated) and PTPv2.1; **RDM** over Art-Net or RDMnet; **Art-Net** 4, 3/4 or I/II; **KNX** tunnelling, routing, IP Secure.
- Newly taken-over entries replace the old ones per standard. Demo scenarios show example variants. Help (F1) in all eleven languages, reference and guide 4 updated.
- **Tests:** new simulator `variant_sim.py` (network 10.82.0.0/24), SIM-VAR-01 to -07, SIM-MORE-01/-02/-04 extended, 9 new unit tests. Tested with simulators only so far, not with real hardware.

## [1.80.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.80.1) – 2026-12-20

Clearer inventory list, PDF in A4 portrait with cover and indexes / Übersichtlichere Inventarliste, PDF in A4 hoch mit Deckblatt und Verzeichnissen

- **Übersichtlichere Inventarliste:** Kennzahlen oben, Gruppen-Nr., Zustandsbalken je Gruppe, Gruppenpfad mit fetter letzter Ebene, farbige Status-Etiketten mit Symbol, Zebrazeilen, Sprung zurück zur Übersicht.
- **PDF mit Deckblatt und Verzeichnissen:** Deckblatt (Logo, Stand, Kennzahlen), am Anfang Gruppen-Übersicht und Geräteverzeichnis A–Z (Name → Gruppen-Nr.), danach je Gruppe ein nummerierter Abschnitt; Logo, Titel und Seitenzahl auf jeder Seite außer dem Deckblatt.
- **Inventarliste drucken / PDF:** immer DIN A4 Hochformat (bisher Querformat), Seitenrand links 2 cm, rechts 1,5 cm (oben/unten 1,2 cm), z. B. zum Abheften; etwas kleinere Schrift, lange Werte brechen um.
- **Clearer inventory list:** key figures at the top, group numbers, state bar per group, group path with the last level in bold, coloured status labels with symbol, zebra rows, jump back to the overview.
- **PDF with cover page and indexes:** cover page (logo, as-of date, key figures), group overview and device index A–Z (name → group number) at the start, then one numbered section per group; logo, title and page number on every page except the cover.
- **Inventory list print / PDF:** always A4 portrait (was landscape), page margin 2 cm left, 1.5 cm right (top/bottom 1.2 cm), e.g. for filing; slightly smaller font, long values wrap.

## [1.80.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.80.0) – 2026-12-20

Inventory list by group / Inventarliste nach Gruppen

- **Inventarliste nach Gruppen** im Fenster *Geräte & Überwachung* (Knopf **Inventar**, für alle Angemeldeten, Nicht-Admins nur lesend): alle Geräte aufgeschlüsselt nach Gruppennamen, oben die Anzahl je Gruppe mit erreichbar / nicht erreichbar / nicht geprüft und Summe, darunter je Gruppe eine Tabelle; Klick auf eine Zeile öffnet das Gerät. Gruppe (mit Untergruppen) und Filter wählbar, Aufschlüsselung je Gruppenpfad oder nur nach oberster Ebene.
- **Spalten** zuschaltbar (Standard: Name, Adresse, Typ, Hersteller, Modell, Standort, MAC, Status; dazu AV-Standards, Firmware, Seriennummer, Schnittstelle, Zuletzt gesehen, Notizen), **CSV-Export** für Excel (Semikolon, UTF-8 mit BOM, Schutz vor Formeln) und **Drucken / PDF** über eine eigene Druckansicht (Querformat).
- Hilfe (F1 → Anleitungen) in allen elf Sprachen, Anleitung 33, UI-Test UI-36.
- **Inventory list by group** in the *Devices & monitoring* window (**Inventory** button, for everyone signed in, read-only for non-admins): all devices broken down by group name, at the top the count per group with reachable / unreachable / not checked and a total, below one table per group; clicking a row opens the device. Group (with subgroups) and filter selectable, breakdown per group path or by top level only.
- Optional **columns** (default: name, address, type, vendor, model, location, MAC, status; plus AV standards, firmware, serial number, interface, last seen, notes), **CSV export** for Excel (semicolon, UTF-8 with BOM, formula protection) and **print / PDF** via a dedicated print view (landscape).
- Help (F1 → Guides) in all eleven languages, guide 33, UI test UI-36.

## [1.79.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.79.1) – 2026-12-20

Release notes keep the container image section / Release-Notes behalten den Abschnitt „Container-Image“

- **Prüfsummen-Skript:** `scripts/release-checksums.sh --update` (Workflow der Linux-Pakete) ersetzt jetzt nur noch seinen eigenen Prüfsummen-Abschnitt. War der Container-Workflow vorher fertig, ging bisher der Abschnitt „Container-Image“ verloren (so bei v1.79.0, dort von Hand ergänzt). Eine schon angehängte `release-notes.txt` wird mit den neuen Prüfsummen erneuert.
- **Checksum script:** `scripts/release-checksums.sh --update` (Linux package workflow) now replaces only its own checksum section. If the container workflow finished first, the "Container-Image" section used to be lost (as in v1.79.0, added by hand there). An already attached `release-notes.txt` is regenerated with the new checksums.

## [1.79.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.79.0) – 2026-12-20

Status display with widgets / Statusanzeige mit Widgets

- **22 neue Widgets für die Statusanzeige** neben Übersicht, Schnittstellen, Alarmen und Geräten: Verfügbarkeit (1/7/30 Tage, Ausfallzeit, MTTR, je LAN), Ausfälle der letzten 24 h als Zeitleiste, Alarm-Verlauf, zuletzt behobene Alarme, neueste Traps, Top 5 Problemgeräte, Temperaturen, PoE-Budget, Port-Auslastung, PTP-Uhr, Multicast/IGMP, CPU/Speicher/Datenträger, Geräte je AV-Standard und je Raum/Gruppe, neue Geräte, Projektoren und Displays per PJLink, Wartungsfenster; nur für Admins Firmware-Installationen, Systemzustand, Active-Active-Partner, Benachrichtigungs-Warteschlange und Zertifikate.
- **Widgets verwalten:** Knopf „Widgets“ auf der Statusanzeige: ein-/ausschalten, Reihenfolge, Breite (ganz, breit, schmal, halb, Drittel) und doppelte Höhe; per Tastatur bedienbar, Änderungen werden angesagt. Die Auswahl wird am Benutzerkonto gespeichert; Standard ist die bisherige Anzeige.
- **Anzeige-Links:** Admins legen aus demselben Dialog das Layout eines Wandbildschirms fest oder setzen es zurück. Betriebs-Widgets erscheinen an Anzeige-Links nie.
- **Tests:** API-STAT-05/06, UI-35, 5 neue Unit-Tests; Anleitung 31 und F1-Hilfe in allen elf Sprachen ergänzt.
- **22 new widgets for the status display** besides summary, interfaces, alerts and devices: availability (1/7/30 days, downtime, MTTR, per LAN), outages in the last 24 h as a timeline, alert history, recently resolved alerts, latest traps, top 5 problem devices, temperatures, PoE budget, port utilisation, PTP clock, multicast/IGMP, CPU/memory/storage, devices by AV standard and by room/group, new devices, projectors and displays via PJLink, maintenance windows; admins only: firmware installations, system health, active-active partner, notification queue and certificates.
- **Manage widgets:** "Widgets" button on the status display: show/hide, order, width (full, wide, narrow, half, third) and double height; keyboard operable, changes are announced. The selection is stored with the user account; the standard is the previous display.
- **Display links:** admins set or reset a wall screen's layout from the same dialog. Operations widgets never appear on display links.
- **Tests:** API-STAT-05/06, UI-35, 5 new unit tests; guide 31 and F1 help extended in all eleven languages.

## [1.78.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.78.0) – 2026-12-19

16 more AV standards in discovery / 16 weitere AV-Standards in der Erkennung

- **16 neue Standards** aus der Übersicht „AV-Gerätekennungen“, jeweils mit Symbol, Farbe und Erklärung in allen elf Sprachen: AES70/OCA, PTP (IEEE 1588/ST 2059), SMPTE ST 2022, JPEG XS, SRT, ONVIF/RTSP, PJLink, VISCA over IP, Google Cast, UPnP/SSDP/DLNA, LLDP, PosiStageNet, RTP-MIDI, Ember+, MVR-xchange und KNXnet/IP.
- **Neue Discovery-Option „Weitere Standards erkennen“** (standardmäßig an, nur lesend): Mithören von PTP (UDP 319/320, Grandmaster/Leader/Follower mit Domain und Clock Class) und PosiStageNet (UDP 56565); Suchen per WS-Discovery (ONVIF-Kameras mit Name/Modell/Hersteller), SSDP mit UPnP-Gerätebeschreibung, KNXnet/IP-Search und PJLink-Suche; je Host PJLink (TCP 4352: Name, Hersteller, Modell, Klasse), VISCA (UDP 52381) und Ember+ (TCP 9000). Mit SNMP liest die Discovery die LLDP-Nachbarn der Switches.
- **Über vorhandene Wege:** AES70, Google Cast (TXT md/fn als Modell/Name), RTP-MIDI und MVR-xchange per DNS-SD; ST 2022 (SMPTE2022-6, a=group:DUP) und JPEG XS (jxsv) über SDP und NMOS; PTP auch aus a=ts-refclk:ptp; SRT über das Stichwort.
- **Gerätetypen:** Kameras, Projektoren, ST 2022/JPEG XS/SRT → Video, AES70 → Audio, KNX und Ember+ → Mediensteuerung, PSN und MVR-xchange → Licht. Treffer nur mit UPnP/LLDP werden nicht automatisch angehakt.
- **AMX SVSI:** Discovery-Pakete (UDP 50019) werden mitgehört, die XML-Antwort des Windowing Processors (N3510) ausgewertet, das Modell aus der Seriennummer abgeleitet (N2412A statt „N-Series (TXGEN2)“), und die Überwachung fragt bei belegtem Port 50002 nach kurzer Pause ein zweites Mal.
- **Tests:** SIM-MORE-01 bis -08 mit neuem Simulator `more_sim.py`, 13 neue Unit-Tests. Bisher nur mit Simulatoren getestet, nicht mit echter Hardware.
- **16 new standards** from the "AV device identifiers" overview, each with icon, colour and description in all eleven languages: AES70/OCA, PTP (IEEE 1588/ST 2059), SMPTE ST 2022, JPEG XS, SRT, ONVIF/RTSP, PJLink, VISCA over IP, Google Cast, UPnP/SSDP/DLNA, LLDP, PosiStageNet, RTP-MIDI, Ember+, MVR-xchange and KNXnet/IP.
- **New discovery option "Detect more standards"** (on by default, read-only): listens for PTP (UDP 319/320, grandmaster/leader/follower with domain and clock class) and PosiStageNet (UDP 56565); searches via WS-Discovery (ONVIF cameras with name/model/manufacturer), SSDP with UPnP device description, KNXnet/IP search and PJLink search; per host PJLink (TCP 4352: name, manufacturer, model, class), VISCA (UDP 52381) and Ember+ (TCP 9000). With SNMP the discovery reads the LLDP neighbours of the switches.
- **Via existing paths:** AES70, Google Cast (TXT md/fn as model/name), RTP-MIDI and MVR-xchange via DNS-SD; ST 2022 (SMPTE2022-6, a=group:DUP) and JPEG XS (jxsv) via SDP and NMOS; PTP also from a=ts-refclk:ptp; SRT by keyword.
- **Device types:** cameras, projectors, ST 2022/JPEG XS/SRT → video, AES70 → audio, KNX and Ember+ → control, PSN and MVR-xchange → lighting. Hits with only UPnP/LLDP are not ticked automatically.
- **AMX SVSI:** discovery packets (UDP 50019) are captured, the XML reply of the windowing processor (N3510) is parsed, the model is derived from the serial number (N2412A instead of "N-Series (TXGEN2)"), and monitoring asks a second time after a short pause when port 50002 is busy.
- **Tests:** SIM-MORE-01 to -08 with the new simulator `more_sim.py`, 13 new unit tests. Tested with simulators only so far, not with real hardware.

## [1.77.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.77.1) – 2026-12-19

Built-in OpenSSL updated to 4.0.4 / Eingebautes OpenSSL auf 4.0.4 aktualisiert

- **OpenSSL 4.0.4 statt 3.6.3:** Container-Image und Linux-Pakete bringen OpenSSL fest eingebaut mit (für SSH-Verbindungen zu Geräten über libssh2 und für LDAPS/StartTLS). Die bisherige Version 3.6.3 hat seit dem 1.11.2026 keinen Support mehr; seit 3.6.3 wurden dort 24 Sicherheitslücken behoben. Keine davon war in AV Pilot erreichbar (sie betreffen DTLS, QUIC, CMS und CMP), Sicherheits-Scanner melden die alte Version aber. OpenSSL 4.0 wird bis Mai 2027 gepflegt; 4.1.0 wurde bewusst nicht gewählt, weil es von den Meldungen vom 1.12.2026 betroffen ist.
- **Abhängigkeiten aktualisiert:** 59 Rust-Bibliotheken auf ihre neuesten kompatiblen Versionen (u. a. tokio 1.54.2, hyper 1.13.1, aws-lc-rs 1.20, tar 0.4.47). `cargo audit`: keine Schwachstellen.
- **Tests:** neuer Test API-LDAP-07 (LDAPS mit eigener Zertifizierungsstelle; fremde CA wird vor dem Passwort abgelehnt).
- **OpenSSL 4.0.4 instead of 3.6.3:** the container image and Linux packages ship OpenSSL built in (for SSH connections to devices via libssh2 and for LDAPS/StartTLS). The previous 3.6.3 has been out of support since 2026-11-01; 24 vulnerabilities were fixed there after 3.6.3. None was reachable in AV Pilot (they concern DTLS, QUIC, CMS and CMP), but security scanners flag the old version. OpenSSL 4.0 is maintained until May 2027; 4.1.0 was deliberately not chosen because it is affected by the advisory of 2026-12-01.
- **Dependencies updated:** 59 Rust libraries to their latest compatible versions (including tokio 1.54.2, hyper 1.13.1, aws-lc-rs 1.20, tar 0.4.47). `cargo audit`: no vulnerabilities.
- **Tests:** new test API-LDAP-07 (LDAPS with an own certificate authority; a foreign CA is refused before the password is sent).

## [1.77.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.77.0) – 2026-12-18

Vendor APIs hardened / Hersteller-APIs sicherer

- **Geräte-APIs über HTTPS – Zertifikat wird gemerkt:** Beim ersten Kontakt merkt sich AV Pilot das Zertifikat des Geräts (Fingerabdruck, wie beim SSH-Host-Schlüssel). Zeigt das Gerät später ein anderes, wird die Anfrage mit „Zertifikat geändert“ abgelehnt, statt Zugangsdaten an eine fremde Gegenstelle zu senden. Nach einem gewollten Zertifikatstausch: in den API-Einstellungen des Geräts „Gemerktes Zertifikat verwerfen“.
- **Kein stiller Rückfall auf unverschlüsseltes HTTP:** Die automatische Einrichtung versucht zuerst HTTPS (443), dann 80 und 8080. Zugangsdaten über unverschlüsseltes HTTP sendet sie nur nach ausdrücklicher Bestätigung oder wenn Port und „ohne TLS“ von Hand gewählt sind.
- **Antworten begrenzt:** Geräte-Antworten werden bis 64 KiB gelesen. Bei Crestron wird die Sitzung auch nach einem Abbruch abgemeldet. Kann die gewählte Netzwerkschnittstelle nicht benutzt werden, wird das gemeldet.
- **Crestron-Einrichtung:** Der Zustand der Authentifizierung wird genauer erkannt und nach dem Einschalten nachgeprüft.
- **Handbücher:** Adressen, die auf das eigene Gerät zeigen, werden auch dann abgelehnt, wenn sie sich erst über den Namen oder eine IPv6-Schreibweise dorthin auflösen.
- **Tests:** API-DEVAPI-05 bis -07, 4 neue Unit-Tests.
- **Device APIs over HTTPS – certificate is remembered:** on first contact AV Pilot remembers the device certificate (fingerprint, like an SSH host key). If the device later presents a different one, the request is refused with "certificate changed" instead of sending credentials to a foreign peer. After an intended certificate change: "Gemerktes Zertifikat verwerfen" (forget remembered certificate) in the device's API settings.
- **No silent fallback to plain HTTP:** automatic setup tries HTTPS (443) first, then 80 and 8080. It sends credentials over plain HTTP only after explicit confirmation or when port and "without TLS" were chosen by hand.
- **Bounded replies:** device replies are read up to 64 KiB. With Crestron the session is logged out even after an abort. If the chosen network interface cannot be used, this is reported.
- **Crestron setup:** the authentication state is detected more precisely and re-checked after enabling.
- **Manuals:** addresses pointing to the own device are also refused when they only resolve there by name or an IPv6 notation.
- **Tests:** API-DEVAPI-05 to -07, 4 new unit tests.

## [1.76.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.76.0) – 2026-12-18

LDAP and SSO login hardened / Anmeldung über LDAP und SSO sicherer

- **Gruppenzuordnung genau statt Teilstring (LDAP und SSO):** Neue Zuordnungen vergleichen den ganzen Gruppennamen (LDAP: vollständiger DN oder Gruppenname, SSO: ganzer Wert). Eine Gruppe „keine-av-admins“ passt damit nicht mehr auf die Regel „av-admins“. **Bestehende Zuordnungen bleiben unverändert wirksam** und sind unter Sicherheit gelb als „Teilstring (alt)“ markiert; mit „Genau vergleichen“ (LDAP) bzw. Entfernen des `~` (SSO) stellt man sie um.
- **SSO (OIDC):** Der eingestellte Gruppen-Claim wird jetzt verwendet (auch verschachtelt, z. B. `realm_access.roles`). Tauscht der Anbieter seine Schlüssel, klappt die Anmeldung sofort wieder. Ein geänderter Aussteller wirkt ohne Neustart; Aussteller mit und ohne „/“ am Ende werden akzeptiert. Die Anmeldung ist an den Browser gebunden, der sie begonnen hat.
- **LDAP mit StartTLS und eigener Zertifizierungsstelle:** Neue Felder „StartTLS“ und „Zertifizierungsstelle (PEM)“ unter Sicherheit → LDAP. Zeitlimit 15 Sekunden.
- **LDAP-Fehler unterscheidbar:** „Server nicht erreichbar“ und „Konfiguration fehlerhaft“ werden getrennt von falschen Zugangsdaten gemeldet und protokolliert.
- **LDAP-Test:** Das gespeicherte Dienstpasswort wird nur noch an den gespeicherten Server und das gespeicherte Dienstkonto gesendet; für andere Angaben muss es neu eingegeben werden.
- **Tests:** API-LDAP-01 bis -06 (neuer LDAP-Simulator), PROTO-OIDC-06 bis -09, UI-33, 7 neue Unit-Tests.
- **Group mapping exact instead of substring (LDAP and SSO):** new mappings compare the whole group name (LDAP: full DN or group name, SSO: whole value). A group "keine-av-admins" no longer matches the rule "av-admins". **Existing mappings keep working unchanged** and are marked yellow as "Teilstring (alt)" under Security; switch them with "Genau vergleichen" (LDAP) or by removing the `~` (SSO).
- **SSO (OIDC):** the configured group claim is now used (also nested, e.g. `realm_access.roles`). When the provider rotates its keys, login works again at once. A changed issuer applies without restart; issuers with and without a trailing "/" are accepted. The login is bound to the browser that started it.
- **LDAP with StartTLS and own certificate authority:** new fields "StartTLS" and "Certificate authority (PEM)" under Security → LDAP. Time limit 15 seconds.
- **LDAP errors distinguishable:** "server unreachable" and "configuration faulty" are reported and logged separately from wrong credentials.
- **LDAP test:** the stored service password is only sent to the stored server and stored service account; for other values it has to be entered again.
- **Tests:** API-LDAP-01 to -06 (new LDAP simulator), PROTO-OIDC-06 to -09, UI-33, 7 new unit tests.

## [1.75.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.75.1) – 2026-12-18

Terminal and remote desktop made more robust / Terminal und Remote-Desktop robuster

- **Terminal, Telnet, RDP, VNC – begrenzte Ausgabe:** Ein langsamer Browser lässt den Arbeitsspeicher nicht mehr anwachsen. Im Terminal wird das Gerät gebremst, beim Remote-Desktop werden Bildänderungen zusammengefasst.
- **RDP:** Bildschirmgröße wird geprüft (höchstens 8192 Pixel je Seite), Zeitlimits für Verbindungsaufbau (10 s), Aushandlung (15 s) und Anmeldung (30 s), Ziele mit IPv6-Adresse. Die Bildkodierung blockiert andere Sitzungen nicht mehr.
- **RDP-Tastatur:** Das Tastaturlayout richtet sich nach der Sprache des Browsers statt fest Deutsch. Eine Zwischenablage für RDP gibt es weiterhin nicht; die Dokumentation ist berichtigt.
- **VNC:** Nach einer Größenänderung des entfernten Bildschirms stimmt das Bild wieder; lange Servernamen und sehr große Zwischenablage-Inhalte bringen die Verbindung nicht mehr aus dem Tritt; Schreib-Zeitlimit.
- **Sitzungen enden mit der Anmeldung:** Abmelden, Ablauf der Sitzung und Passwortwechsel schließen offene Terminal-, Telnet- und Desktop-Fenster innerhalb von etwa 5 Sekunden.
- **Weniger Grundlast:** Offene, unbenutzte Sitzungen fragen seltener ab (25 ms statt 5 bis 8 ms).
- **Tests:** API-TERM-05 bis -08, 6 neue Unit-Tests.
- **Terminal, Telnet, RDP, VNC – bounded output:** a slow browser no longer makes memory grow. In the terminal the device is slowed down, in remote desktop picture changes are merged.
- **RDP:** screen size is checked (at most 8192 pixels per side), time limits for connect (10 s), negotiation (15 s) and login (30 s), targets with IPv6 addresses. Picture encoding no longer blocks other sessions.
- **RDP keyboard:** the keyboard layout follows the browser language instead of always German. There is still no clipboard for RDP; the documentation is corrected.
- **VNC:** after the remote screen is resized the picture is correct again; long server names and very large clipboard contents no longer desynchronise the connection; write time limit.
- **Sessions end with the login:** signing out, session expiry and a password change close open terminal, Telnet and desktop windows within about 5 seconds.
- **Less idle load:** open, unused sessions poll less often (25 ms instead of 5 to 8 ms).
- **Tests:** API-TERM-05 to -08, 6 new unit tests.

## [1.75.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.75.0) – 2026-12-18

SSH certificate authority (CA stage 3) / SSH-Zertifizierungsstelle (CA-Stufe 3)

- **SSH-CA in der Schlüsselverwaltung** (neuer Reiter „SSH-CA“): Benutzer-CA und Host-CA (Ed25519) in `data/sshca/`, anlegen oder vorhandene Schlüssel importieren; öffentliche Dateien unter `/ssh-ca/user_ca.pub`, `host_ca.pub`, `known_hosts`, `revoked_keys`.
- **Kurzlebige Benutzerzertifikate:** neue Anmeldeart „SSH-Zertifikat“ an SSH-Verbindungen – AV Pilot erzeugt bei jedem Verbindungsaufbau (auch Jump-Host, SFTP, Tunnel, Multi-Exec) einen frischen Schlüssel und ein Zertifikat für den angemeldeten Benutzer (Standard 5 Minuten), nichts wird gespeichert. Eigene Zertifikate für den eigenen SSH-Client (Standard 8 h, höchstens 168 h).
- **Rollen je Benutzergruppe:** Principals (Gerätekonten), optional Adressbeschränkung (`source-address`) und fester Befehl; optional nur für Konten mit TOTP oder OIDC; optional der AV-Pilot-Benutzername als Principal.
- **Host-Zertifikate:** die CA signiert Host-Schlüssel der Geräte; AV Pilot erkennt signierte Geräte ohne Vertrauen beim ersten Kontakt, strenger Modus lehnt unbekannte Geräte ohne Zertifikat ab. Selbstüberwachung warnt 30 Tage vor Ablauf.
- **Gerät einrichten:** Skript für OpenSSH-Server (root oder sudo ohne Passwort) setzt `TrustedUserCAKeys`, `HostCertificate`, `RevokedKeys`, sichert `sshd_config`, prüft mit `sshd -t` (sonst Rücksicherung) und lädt sshd neu – automatisch oder als Befehle zum Kopieren.
- **Protokoll und Sperren:** alle Zertifikate mit Seriennummer/Key-ID im Reiter und im Audit-Log; eigene Zertifikate sperrbar (Sperrliste).
- 11 Sprachen, F1-Anleitung „SSH-Zertifizierungsstelle“ mit Bildern, Anleitung 32; Tests API-SSHCA-01..05, PROTO-SSHCA-01..05 (echter OpenSSH-Server), UI-34, 6 Unit-Tests.
- **SSH CA in key management** (new tab "SSH CA"): user CA and host CA (Ed25519) in `data/sshca/`, create or import existing keys; public files at `/ssh-ca/user_ca.pub`, `host_ca.pub`, `known_hosts`, `revoked_keys`.
- **Short-lived user certificates:** new sign-in method "SSH certificate" for SSH connections – at every connection (also jump host, SFTP, tunnels, Multi-Exec) AV Pilot creates a fresh key and a certificate for the signed-in user (default 5 minutes); nothing is stored. Own certificates for your own SSH client (default 8 h, at most 168 h).
- **Roles per user group:** principals (device accounts), optional address restriction (`source-address`) and fixed command; optionally only for accounts with TOTP or OIDC; optionally the AV Pilot user name as principal.
- **Host certificates:** the CA signs device host keys; AV Pilot recognises signed devices without trust on first use, strict mode rejects unknown devices without a certificate. Self-monitoring warns 30 days before expiry.
- **Set up a device:** script for OpenSSH servers (root or sudo without password) sets `TrustedUserCAKeys`, `HostCertificate`, `RevokedKeys`, backs up `sshd_config`, checks with `sshd -t` (restores otherwise) and reloads sshd – automatically or as commands to copy.
- **Log and revocation:** all certificates with serial/key ID in the tab and in the audit log; own certificates can be revoked (revocation list).
- 11 languages, F1 guide "SSH certificate authority" with pictures, guide 32; tests API-SSHCA-01..05, PROTO-SSHCA-01..05 (real OpenSSH server), UI-34, 6 unit tests.

## [1.74.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.74.0) – 2026-12-18

SSH, tunnels, SFTP and Multi-Exec made more robust / SSH, Tunnel, SFTP und Multi-Exec robuster

- **SSH-Aufbau mit Zeitlimit:** Eine Gegenstelle, die die Verbindung annimmt und dann schweigt, blockiert nicht mehr dauerhaft (15 Sekunden). Das gilt für Terminal, SFTP, Multi-Exec, Tunnel und Firmware-Installation.
- **Bekannte Host-Schlüssel:** `known_hosts` wird unter einer gemeinsamen Sperre gelesen und atomar geschrieben. Bei gleichzeitigen Verbindungen gehen keine Einträge mehr verloren; ist die Datei nicht lesbar, wird die Verbindung abgelehnt, statt alle Schlüssel neu zu lernen.
- **Verbindungen über einen Jump-Host** brechen bei großen Datenmengen nicht mehr ab.
- **Multi-Exec:** Das Ergebnis zeigt jetzt Exit-Status und Fehlerausgabe; „OK“ gibt es nur bei Exit-Status 0. Die Ausgabe ist auf 1 MiB je Gerät begrenzt. Neue Einstellung **`MULTIEXEC_TIMEOUT`** (Standard 60 Sekunden, 5 bis 3600; Einstellungen → System): Läuft ein Befehl länger, wird er als Zeitüberschreitung gemeldet.
- **Tunnel:** Stoppen und Abmelden beenden auch bestehende Verbindungen; ungenutzte Verbindungen enden nach 2 Stunden. Höchstens 64 gleichzeitige Verbindungen je Regel und 4 gleichzeitige SSH-Anmeldungen, damit ein Browser über SOCKS keine Anmeldesperre am Zielgerät auslöst. SOCKS5: nach 5 Fehlversuchen in 60 Sekunden werden weitere abgewiesen.
- **SFTP:** Downloads werden gestreamt statt bis zu 512 MB im Arbeitsspeicher zu halten. Aufeinanderfolgende Aktionen nutzen dieselbe Anmeldung (45 Sekunden). Abgebrochene Uploads hinterlassen keine Teil-Datei.
- **SFTP-Server (Firmware):** Dateien bis 512 MB wie in der Firmware-Ablage; größere werden mit einem Eintrag im Protokoll abgelehnt.
- **Terminal:** Eine Größenänderung des Fensters geht nicht mehr verloren.
- **Tests:** API-TERM-04, PROTO-SSH-08/09, PROTO-SFTP-02/03, PROTO-FWD-04 bis -06, PROTO-MULTI-03/04, 4 neue Unit-Tests.
- **SSH handshake with a time limit:** a peer that accepts the connection and then stays silent no longer blocks forever (15 seconds). This applies to terminal, SFTP, Multi-Exec, tunnels and firmware installation.
- **Known host keys:** `known_hosts` is read under a shared lock and written atomically. Parallel connections no longer lose entries; if the file cannot be read, the connection is refused instead of re-learning all keys.
- **Connections through a jump host** no longer break under heavy data.
- **Multi-Exec:** the result now shows exit status and error output; "OK" only for exit status 0. Output is limited to 1 MiB per device. New setting **`MULTIEXEC_TIMEOUT`** (default 60 seconds, 5 to 3600; Settings → System): a command running longer is reported as timed out.
- **Tunnels:** stopping and signing out also end existing connections; idle connections end after 2 hours. At most 64 concurrent connections per rule and 4 concurrent SSH logins, so a browser using SOCKS does not trigger a login lock on the target. SOCKS5: after 5 failed attempts within 60 seconds further ones are refused.
- **SFTP:** downloads are streamed instead of holding up to 512 MB in memory. Consecutive actions reuse the same login (45 seconds). Aborted uploads leave no partial file.
- **SFTP server (firmware):** files up to 512 MB as in the firmware store; larger ones are refused with a log entry.
- **Terminal:** a window resize is no longer lost.
- **Tests:** API-TERM-04, PROTO-SSH-08/09, PROTO-SFTP-02/03, PROTO-FWD-04 to -06, PROTO-MULTI-03/04, 4 new unit tests.
## [1.73.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.73.0) – 2026-12-18

Fixed limit of 500 devices / Feste Obergrenze von 500 Geräten

- **Höchstens 500 Geräte im Inventar** – feste Grenze, nicht einstellbar (keine Umgebungsvariable, keine Einstellung). Gilt für „+ Gerät“, Discovery-Übernahme, Import und Demo-Szenarien. Ist die Grenze erreicht, wird „+ Gerät“ gesperrt; Discovery/Import aktualisieren bekannte Geräte weiter und melden, wie viele neue übersprungen wurden; Demo-Szenarien laden nur so viele Geräte, wie Platz ist.
- **Zähler „x / 500 Geräte“** unter den Knöpfen im Fenster Geräte & Überwachung, orange ab 450, rot mit Hinweis bei 500. Meldungen in allen 11 Sprachen, F1-Hilfe ergänzt.
- **Bestehende Installationen mit mehr als 500 Geräten** (Altbestand, Wiederherstellung, Partner-Abgleich): es wird nichts gelöscht; nur neue Geräte sind gesperrt, bis die Anzahl unter 500 liegt. Beim Start steht eine Warnung im Log.
- **At most 500 devices in the inventory** – fixed limit, not configurable (no environment variable, no setting). Applies to "+ Device", discovery adoption, import and demo scenarios. At the limit "+ Device" is locked; discovery/import still update known devices and report how many new ones were skipped; demo scenarios only load as many devices as fit.
- **Counter "x / 500 devices"** below the buttons in Devices & monitoring, orange from 450, red with a note at 500. Messages in all 11 languages, F1 help updated.
- **Existing installations with more than 500 devices** (legacy, restore, peer sync): nothing is deleted; only new devices are blocked until the count is below 500. A warning is logged at start.

## [1.72.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.72.1) – 2026-12-17

Fixes for SSO sign-in, Telnet and VNC / Korrekturen für SSO-Anmeldung, Telnet und VNC

- **Single Sign-on (OIDC):** Die Rückkehr vom Anmeldedienst funktioniert jetzt im Browser. Bisher blockierte die eigene Content-Security-Policy das Skript der Rückkehrseite, die Anmeldung blieb hängen. Die App leitet nun mit einem Einmal-Code (60 Sekunden, einmal gültig) zur Startseite weiter und tauscht ihn dort gegen die Sitzung.
- **Telnet:** Die Options-Aushandlung (IAC) wird vollständig verarbeitet und dem Gerät beantwortet, auch wenn sie über mehrere Pakete verteilt ankommt. Im Terminal erscheinen keine Steuerzeichen mehr. Die automatische Anmeldung erkennt `login:`/`Password:` auch nach langen Begrüßungstexten und greift nur am Anfang der Sitzung (60 Sekunden).
- **VNC:** Server ohne Passwort (RFB 3.8) sowie ältere Server mit RFB 3.3 und 3.7 lassen sich verbinden. Lehnt der Server ab, zeigt die App dessen Begründung.
- **Tests:** neue Tests API-TERM-01 bis -03 (Telnet-Gerät mit Aushandlung, VNC 3.8/3.3 ohne Passwort) und UI-32 (SSO im echten Browser), 12 neue Unit-Tests.
- **Single sign-on (OIDC):** returning from the identity provider now works in the browser. The app's own Content Security Policy used to block the script of the return page, so the sign-in got stuck. The app now redirects to the start page with a one-time code (60 seconds, valid once) and exchanges it for the session there.
- **Telnet:** option negotiation (IAC) is processed completely and answered to the device, even when split across packets. No control characters show up in the terminal any more. Auto-login recognises `login:`/`Password:` after long banners too and only acts at the start of the session (60 seconds).
- **VNC:** servers without a password (RFB 3.8) and older servers using RFB 3.3 and 3.7 can be connected. If the server refuses, the app shows its reason.
- **Tests:** new tests API-TERM-01 to -03 (Telnet device with negotiation, VNC 3.8/3.3 without password) and UI-32 (SSO in a real browser), 12 new unit tests.

## [1.72.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.72.0) – 2026-12-17

Security hardening: sessions, vault, archives, interfaces / Sicherheits-Härtung: Sitzungen, Tresor, Archive, Schnittstellen

- **Sitzungen:** Eine Anmeldung endet nach 8 Stunden ohne Nutzung und spätestens nach 7 Tagen (neu: `SESSION_IDLE_HOURS`, `SESSION_MAX_DAYS` unter Einstellungen → Anmeldung & Rechte). In `auth.json` steht nur noch ein SHA-256 des Tokens; bestehende Sitzungen werden beim Start umgestellt. Ein Passwortwechsel beendet die anderen Sitzungen des Benutzers.
- **Tresor:** Schlüssel jetzt mit 600 000 PBKDF2-Runden (vorher 100 000); vorhandene Tresore werden bei der nächsten Anmeldung automatisch umgeschlüsselt. Tresor-Dateinamen sind eindeutig (ein Benutzer „_team“ oder „a b“/„a_b“ kollidieren nicht mehr).
- **Archive** werden immer mit Passphrase (mind. 8 Zeichen) verschlüsselt; Exporte/Archive nutzen 600 000 Runden, ältere lassen sich weiter einspielen.
- **Anmeldung:** falscher TOTP-Code und falsches Passwort geben dieselbe Meldung; unbekannte Benutzer brauchen gleich lange wie bekannte.
- **Schnittstelle einer Verbindung** wird geprüft (vorhanden, gültiger Name); mit `USER_IFACES` lassen sich die Schnittstellen für normale Benutzer einschränken.
- **Remote-Weiterleitung (-R)** auf 127.0.0.1/localhost des Controllers nur noch für Admins. SSH-Server mit nicht prüfbarem Host-Key-Typ werden abgelehnt.
- **SFTP:** Firmware-Server liest Dateien blockweise statt ganz in den Speicher (max. 32 offene Handles), Web-Download bricht bei Übergröße ab, auch wenn der Server eine falsche Größe meldet. Alarmzähler per SQL statt bis zu 2000 geladener Alarme.
- **Sessions:** a sign-in ends after 8 hours without use and after 7 days at the latest (new: `SESSION_IDLE_HOURS`, `SESSION_MAX_DAYS` under Settings → Sign-in & permissions). `auth.json` now only stores a SHA-256 of the token; existing sessions are converted at start. Changing the password ends the user's other sessions.
- **Vault:** key now derived with 600,000 PBKDF2 rounds (was 100,000); existing vaults are re-encrypted automatically at the next sign-in. Vault file names are unique (a user "_team" or "a b"/"a_b" no longer collide).
- **Archives** are always encrypted with a passphrase (at least 8 characters); exports/archives use 600,000 rounds, older ones can still be imported.
- **Sign-in:** a wrong TOTP code and a wrong password give the same message; unknown users take as long as known ones.
- **Connection interface** is validated (must exist, valid name); `USER_IFACES` restricts the interfaces regular users may choose.
- **Remote forwarding (-R)** to the controller's 127.0.0.1/localhost is admin-only. SSH servers with a host key type that cannot be checked are rejected.
- **SFTP:** the firmware server reads files in blocks instead of loading them whole (max. 32 open handles); web downloads stop at the size limit even if the server reports a wrong size. Alert counters via SQL instead of loading up to 2000 alerts.

## [1.71.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.71.0) – 2026-12-17

Certificate authority stage 2: revocation, company CA, CA backup, active-active / Zertifizierungsstelle Stufe 2: Sperren, Firmen-CA, CA-Sicherung, Active-Active

- **Zertifikate sperren:** ausgestellte Zertifikate mit Grund widerrufen; AV Pilot veröffentlicht Sperrlisten (CRL, 7 Tage gültig, automatisch erneuert) unter `/ca.crl` und `/ca/crl/<name>.crl`, auch per Klartext-HTTP am HTTPS-Port. Optional tragen neue Zertifikate die Adresse der Sperrliste (CRL Distribution Point). Zwischen-CAs lassen sich mit der Root sperren (Root-Sperrliste, 1 Jahr).
- **Firmen-CA importieren:** AV Pilot arbeitet als Zwischen-CA unter der Zertifizierungsstelle der Firma (CSR wird hier erzeugt, der Schlüssel bleibt im Gerät) oder übernimmt eine vorhandene Root mit Schlüssel. Kette und Signaturen werden geprüft, die eigene Namensbeschränkung gilt zusätzlich.
- **CA-Sicherung:** komplette CA als eigene, mit Passwort verschlüsselte Datei herunterladen und wiederherstellen.
- **Active-Active:** jeder Knoten bekommt eine eigene Zwischen-CA unter derselben Root; ausgestellte Zertifikate und Sperrungen werden abgeglichen. Die Knoten prüfen das TLS-Zertifikat des Partners gegen die Root, sobald beide ein Zertifikat der CA nutzen (neu: `PEER_TLS_VERIFY` auto/on/off).
- Zwischen-CA erneuern kann die alte Zwischen-CA gleich sperren. Selbstüberwachung warnt bei Problemen mit Sperrlisten.
- F1-Hilfe (11 Sprachen) und Anleitung 21 um vier Abschnitte mit Bildern erweitert.
- **Revoke certificates:** revoke issued certificates with a reason; AV Pilot publishes revocation lists (CRL, valid 7 days, renewed automatically) at `/ca.crl` and `/ca/crl/<name>.crl`, also over plain HTTP on the HTTPS port. Optionally new certificates carry the revocation list address (CRL distribution point). Intermediate CAs can be revoked with the root (root revocation list, 1 year).
- **Import a company CA:** AV Pilot works as an intermediate CA under the company's certificate authority (the CSR is created here, the key stays on the device) or takes over an existing root with key. Chain and signatures are checked, the own name constraints apply in addition.
- **CA backup:** download the complete CA as a separate password-encrypted file and restore it.
- **Active-active:** each node gets its own intermediate CA under the same root; issued certificates and revocations are synchronised. The nodes verify the partner's TLS certificate against the root once both use a certificate of the CA (new: `PEER_TLS_VERIFY` auto/on/off).
- Renewing the intermediate CA can revoke the old one right away. Self-monitoring warns about revocation list problems.
- F1 help (11 languages) and guide 21 extended by four illustrated sections.

## [1.70.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.70.0) – 2026-12-17

Updated cryptography libraries / Aktualisierte Kryptografie-Bibliotheken

- **Keine bekannten Schwachstellen mehr in den Rust-Abhängigkeiten:** ssh-key 0.7, russh 0.66 (SFTP-Server) und IronRDP (ironrdp-connector 0.13, ironrdp-session 0.14) mit der finalen rsa 0.10.0. Damit sind RUSTSEC-2023-0071 (rsa, „Marvin“), RUSTSEC-2026-0620 (curve25519-dalek) und RUSTSEC-2026-0387 (crypto-bigint) behoben; `cargo audit` läuft ohne Ausnahmen. Zurückgezogene Versionen (serde 1.0.229, sha2 0.11.2, pin-project-lite 0.2.18) ersetzt.
- Verhalten unverändert (SSH-Schlüssel, SFTP-Server, RDP ohne Ton wie bisher).
- **No known vulnerabilities left in the Rust dependencies:** ssh-key 0.7, russh 0.66 (SFTP server) and IronRDP (ironrdp-connector 0.13, ironrdp-session 0.14) with the final rsa 0.10.0. This fixes RUSTSEC-2023-0071 (rsa, "Marvin"), RUSTSEC-2026-0620 (curve25519-dalek) and RUSTSEC-2026-0387 (crypto-bigint); `cargo audit` runs without exceptions. Yanked versions (serde 1.0.229, sha2 0.11.2, pin-project-lite 0.2.18) replaced.
- Behaviour unchanged (SSH keys, SFTP server, RDP without sound as before).

## [1.69.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.69.0) – 2026-12-17

Minimal container image without operating system tools / Minimales Container-Image ohne Betriebssystem-Werkzeuge

- **Neues Laufzeit-Image:** AV Pilot läuft im Container jetzt als statisch gebautes Programm auf `distroless/static-debian12` (linux/amd64). Im Image sind nur noch CA-Zertifikate, Zeitzonen-Daten und das Programm – keine Shell, kein apt/dpkg, keine Systembibliotheken (glibc, OpenSSL, zlib …). Damit entfallen praktisch alle bekannten CVEs der Debian-Pakete im Image.
- OpenSSL, libssh2 und SQLite sind fest eingebaut (wie in den Linux-Paketen); als Speicher-Allokator dient mimalloc.
- Benutzer im Container bleibt UID/GID 10001, vorhandene `/data`-Volumes laufen unverändert weiter. `tini` entfällt: die App ist selbst PID 1 und beendet sich bei `docker stop` geordnet.
- Hinweis: `docker exec … sh` ist nicht mehr möglich. Dateien bei Bedarf mit `docker cp` holen.
- **New runtime image:** AV Pilot now runs in the container as a statically built program on `distroless/static-debian12` (linux/amd64). The image only contains CA certificates, time zone data and the program – no shell, no apt/dpkg, no system libraries (glibc, OpenSSL, zlib …). This removes practically all known CVEs of the Debian packages from the image.
- OpenSSL, libssh2 and SQLite are built in (as in the Linux packages); mimalloc is the memory allocator.
- The container user stays UID/GID 10001, existing `/data` volumes keep working unchanged. `tini` is gone: the app itself is PID 1 and shuts down cleanly on `docker stop`.
- Note: `docker exec … sh` is no longer possible. Use `docker cp` to fetch files if needed.

## [1.68.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.68.1) – 2026-12-17

Leaner container image with fewer known vulnerabilities / Schlankeres Container-Image mit weniger bekannten Schwachstellen

- **Container-Image ohne curl:** Der Docker-HEALTHCHECK läuft jetzt über den eingebauten Unterbefehl `av-pilot healthcheck`. Er folgt denselben Einstellungen wie der Server (Admin-Menü vor Umgebungsvariablen: `TLS_MODE`, `PORT`, `WEB_LISTEN_ADDRS`), prüft also auch nach einer Port-Änderung im Admin-Menü richtig. Mit curl fallen libcurl, Kerberos, OpenLDAP, SASL, nghttp2 und weitere Bibliotheken samt ihrer bekannten CVEs aus dem Image.
- **Debian-Sicherheitsupdates beim Bauen:** Das Image spielt beim Bauen alle verfügbaren Debian-12-Updates ein (`apt-get upgrade`), auch wenn das festgelegte Basis-Image älter ist (u. a. glibc, util-linux, PAM, zlib, zstd, shadow).
- **Container image without curl:** the Docker HEALTHCHECK now uses the built-in subcommand `av-pilot healthcheck`. It follows the same settings as the server (admin menu before environment variables: `TLS_MODE`, `PORT`, `WEB_LISTEN_ADDRS`), so it also checks correctly after a port change in the admin menu. Dropping curl removes libcurl, Kerberos, OpenLDAP, SASL, nghttp2 and other libraries with their known CVEs from the image.
- **Debian security updates at build time:** the image installs all available Debian 12 updates while building (`apt-get upgrade`), even if the pinned base image is older (incl. glibc, util-linux, PAM, zlib, zstd, shadow).

## [1.68.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.68.0) – 2026-12-17

Demo scenarios for the current version / Demo-Szenarien für die aktuelle Version

- **Demo-Szenarien füllen die neueren Funktionen:** Jedes der 9 Szenarien legt jetzt auch LAN-Namen mit VLAN-IDs für die 6 Schnittstellen an (`eth0` … `eth5`, bei Kirche, Hotel und Campus `wlan0` für ein WLAN; jedes Demo-Gerät liegt in einem Netz), einen Anzeige-Link für die Statusanzeige (Schlüssel einmalig nach dem Laden), eine Benutzergruppe mit „Darf Alarme quittieren“, freigegebene Makros/Skripte für Multi-Exec, Firmware-Dateien (Demo, keine echte Firmware) mit erledigten, fehlgeschlagenen und geplanten Installationen im Installationsprotokoll sowie PDF-Handbücher an den Geräten.
- Nach dem Laden zeigt die Demo-Übersicht, was angelegt wurde, samt Anzeige-Link zum Kopieren. Demo-LAN-Namen tragen in *Statusanzeige → LAN-Namen und VLANs* das Kennzeichen „Demo“; eigene Einträge ersetzt ein Szenario nie. „Entfernen“ räumt alles wieder ab.
- Installationen an Demo-Geräten werden simuliert (das Gerät wird nie angesprochen).
- Anleitung 19 (de/en) und F1-Hilfe in allen 11 Sprachen ergänzt, Tests API-DEMO-01..03, Unit-Tests `networks_assign_every_device`, `macros_firmware_and_manuals_are_valid`, `mini_pdf_is_wellformed`, `demo_labels_never_replace_own_ones`.
- **Demo scenarios fill the newer features:** each of the 9 scenarios now also creates LAN names with VLAN IDs for the 6 interfaces (`eth0` … `eth5`, for the church, hotel and campus `wlan0` for Wi-Fi; every demo device sits in one network), a status display link (key shown once after loading), a user group with "May acknowledge alerts", shared macros/scripts for Multi-Exec, firmware files (demo, no real firmware) with completed, failed and planned installations in the installation log, and PDF manuals on the devices.
- After loading, the demo overview lists what was created, including the display link to copy. Demo LAN names carry the "Demo" tag under *Status display → LAN names and VLANs*; a scenario never replaces your own entries. "Remove" cleans everything up again.
- Installations on demo devices are simulated (the device is never contacted).
- Guide 19 (de/en) and F1 help in all 11 languages updated, tests API-DEMO-01..03, unit tests as above.

## [1.67.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.67.0) – 2026-12-17

Dutch interface language / Niederländisch als Oberflächensprache

- **Neue Sprache Niederländisch:** alle Oberflächentexte inkl. Tooltips und die komplette F1-Hilfe mit 83 Bildern auf Niederländisch; wählbar unter Hilfe → Persönlich oder automatisch über die Browser-Sprache (`nl-…`). Damit elf Oberflächensprachen.
- **New language Dutch:** all interface texts incl. tooltips and the complete F1 help with 83 pictures in Dutch; selectable under Help → Personal or detected from the browser language (`nl-…`). Eleven interface languages in total.

## [1.66.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.66.0) – 2026-12-17

Seven more interface languages / Sieben weitere Oberflächensprachen

- **Neue Sprachen:** Italienisch, Polnisch, Spanisch, Tschechisch, Dänisch, Schwedisch, Finnisch – alle Oberflächentexte inkl. Tooltips und die komplette F1-Hilfe mit Bildern in der jeweiligen Sprache; Erkennung über die Browser-Sprache, Rückfall Englisch; Datum/Uhrzeit im Format der Sprache.
- **New languages:** Italian, Polish, Spanish, Czech, Danish, Swedish, Finnish – all interface texts incl. tooltips and the complete F1 help with pictures in each language; detected from the browser language, English fallback; date/time in the language's format.

## [1.65.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.65.1) – 2026-12-17

LAN names and VLAN IDs on the status display / LAN-Namen und VLAN-IDs in der Statusanzeige

- **Statusanzeige:** Die Kacheln zeigen den Namen des LANs und seine VLAN-IDs (z. B. „AV-Core · VLAN 10“, Bereiche zusammengefasst „VLANs 20–22“) statt `eth0` … `eth5`; auch in Geräte- und Alarmliste, Filteransage und bei den Anzeige-Links. Der Schnittstellenname steht im Tooltip.
- **LAN-Namen und VLANs (Admins):** neue Tabelle unter *Geräte & Überwachung* → **Statusanzeige** mit Name und VLAN-IDs je Schnittstelle (1–4094, Bereiche, geprüft, Audit `display.network`). Ohne Eingabe zeigt AV Pilot die selbst erkannten VLANs (VLAN-Schnittstellen des Hosts).
- F1-Anleitung „Statusanzeige“ um Schritt 4 ergänzt (de/en/fr), Anleitung 31 (de/en), Tests API-STAT-04, UI-31 erweitert, Unit-Test `lan_names_and_vlans`.
- **Status display:** tiles show the LAN name and its VLAN IDs (e.g. "AV-Core · VLAN 10", ranges merged as "VLANs 20–22") instead of `eth0` … `eth5`; also in the device and alert lists, the filter announcement and the display links. The interface name is in the tooltip.
- **LAN names and VLANs (admins):** new table under *Devices & monitoring* → **Status display** with name and VLAN IDs per interface (1–4094, ranges, validated, audit `display.network`). Without input AV Pilot shows the VLANs it detects itself (VLAN interfaces of the host).
- F1 guide "Status display" gets step 4 (de/en/fr), guide 31 (de/en), tests API-STAT-04, UI-31 extended, unit test `lan_names_and_vlans`.

## [1.65.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.65.0) – 2026-12-16

Status display for wall and control-room screens / Statusanzeige für Wand- und Leitstellenbildschirme

- **Statusanzeige `/status`:** Vollbildseite mit Gesamtzustand, Übersicht (Geräte gesamt/erreichbar/nicht erreichbar/unbekannt, offene kritische Alarme und Warnungen), dem AV-LAN je Netzwerkschnittstelle (Link-Zustand und Geschwindigkeit aus dem System, Adressen, Geräte, Alarme; Zuordnung über die eingestellte Schnittstelle, sonst über das Subnetz), Geräten (Störungen zuerst) und offenen Alarmen; Aktualisierung alle 10 s, Filter je Schnittstelle. Öffnen unter *Geräte & Überwachung* → **Statusanzeige**.
- **Barrierefreiheit:** Zustand immer als Symbol und Text, Kontraste nach WCAG AA (Schema *Hoher Kontrast* AAA), Schriftgröße 75–250 %, Farbschemata Dunkel/Hell/Hoher Kontrast, vollständig per Tastatur mit deutlichem Fokus, Sprunglink, Beschriftungen und Live-Ansagen für Bildschirmleser (neue kritische Alarme, Verbindungsabbruch), Tabellen mit Überschriften, *Bewegung reduzieren* und Windows-Kontrastmodus werden beachtet.
- **Anzeige-Links (Admins):** nur lesender Zugang ohne Anmeldung für Bildschirme, optional auf Adressen (CIDR) und Schnittstellen beschränkt, mit „zuletzt benutzt“, neuem Schlüssel und Widerruf. Gespeichert wird nur ein SHA-256-Hash; der Schlüssel steht nur im Fragment des Links und danach im Browser; Fehlversuche werden gebremst und protokolliert.
- **Quittieren an der Statusanzeige** mit persönlicher Anmeldung (auch Zwei-Faktor), nur für diesen Tab, automatische Abmeldung nach 2 Minuten ohne Aktivität.
- **Neues Gruppenrecht „Darf Alarme quittieren“** (*Sicherheit → Benutzer & Gruppen*): Mitglieder quittieren Alarme ohne Admin-Rechte, auch im Hauptfenster.
- Demo-Szenario *Leitstelle* verteilt seine Geräte auf sechs simulierte Schnittstellen. Neue F1-Anleitung und Anleitung 31 (de/en), Tests API-STAT-01..03, UI-31 und 5 Unit-Tests.
- **Status display `/status`:** full-screen page with overall state, overview (devices total/reachable/unreachable/unknown, open critical alerts and warnings), the AV LAN per network interface (link state and speed from the system, addresses, devices, alerts; assigned by the configured interface, otherwise by subnet), devices (problems first) and open alerts; refresh every 10 s, filter per interface. Open it under *Devices & monitoring* → **Status display**.
- **Accessibility:** state always as symbol and text, WCAG AA contrast (*High contrast* scheme AAA), text size 75–250 %, colour schemes dark/light/high contrast, fully keyboard-operable with a clear focus, skip link, labels and live announcements for screen readers (new critical alerts, connection loss), tables with headers, *reduce motion* and Windows contrast mode respected.
- **Display links (admins):** read-only access without sign-in for screens, optionally restricted to addresses (CIDR) and interfaces, with "last used", new key and revoke. Only a SHA-256 hash is stored; the key is only in the link fragment and then in the browser; failed attempts are rate-limited and logged.
- **Acknowledging on the status display** with a personal sign-in (two-factor too), for this tab only, automatic sign-out after 2 minutes without activity.
- **New group right "May acknowledge alerts"** (*Security → Users & groups*): members acknowledge alerts without admin rights, also in the main window.
- Demo scenario *control room* spreads its devices over six simulated interfaces. New F1 guide and guide 31 (de/en), tests API-STAT-01..03, UI-31 and 5 unit tests.

## [1.63.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.63.0) – 2026-12-16

Language and color scheme per user / Sprache und Farbschema pro Benutzer

- **Neuer Hilfe-Reiter „Persönlich“** rechts neben „Über“: Sprache (Deutsch, English, Français oder Sprache des Browsers) und Farbschema (Hell, System, Dunkel) je Benutzer festlegen.
- **Am Konto gespeichert** (`auth.json`, `PUT /api/auth/prefs`, `ui_lang`/`ui_theme` in `/api/auth/status`), gilt in jedem Browser und wird nach der Anmeldung übernommen; Sprachwechsel lädt neu, bei offenen Verbindungen erst nach Rückfrage. Die Hell/Dunkel-Schalter der Kopfleiste ändern dieselbe Einstellung. Offener Zugang: nur im Browser.
- F1-Anleitung „Sprache und Farbschema“ (de/en/fr), Anleitung 30, Tests API-PREFS-01/02 und UI-30.
- **New Help tab "Personal"** next to "About": set language (Deutsch, English, Français or browser language) and color scheme (light, system, dark) per user.
- **Saved with the account** (`auth.json`, `PUT /api/auth/prefs`, `ui_lang`/`ui_theme` in `/api/auth/status`), applies in every browser and after sign-in; changing the language reloads the page, with open connections only after asking. The top-bar light/dark buttons change the same setting. Open access: browser only.
- F1 guide "Language and color scheme" (de/en/fr), guide 30, tests API-PREFS-01/02 and UI-30.

## [1.62.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.62.0) – 2026-12-16

Application menu entry for the Linux packages / Eintrag im Anwendungsmenü für die Linux-Pakete

- **Anwendungsmenü (KDE, GNOME, XFCE …):** Die Pakete .deb und .rpm tragen **AV Pilot** selbst ins Menü ein (freedesktop-Eintrag `/usr/share/applications/av-pilot.desktop`, Kategorie Internet/Netzwerk, Symbol in 9 Größen + SVG im hicolor-Thema). Ein Klick öffnet die Weboberfläche im Standard-Browser und startet den Dienst bei Bedarf (der Desktop fragt nach dem Administrator-Passwort); Rechtsklick → *Dienst neu starten*. Entfernen des Pakets entfernt auch den Eintrag.
- **Richtige Adresse:** Der Dienst schreibt beim Start seine Adresse (Port, HTTP/HTTPS, Basis-Pfad – auch aus dem Admin-Menü Einstellungen) nach `/run/av-pilot/url` (neue Variable `AVPILOT_URL_FILE`, nur für die Pakete); der Starter `av-pilot-open` liest sie.
- **tar.gz:** neues Skript `install-desktop.sh` legt den Eintrag für den eigenen Benutzer (`~/.local/share`) bzw. mit sudo für alle (`/usr/local/share`) an, `--uninstall` entfernt ihn. `av-pilot-starten.sh` öffnet nur den Browser, wenn AV Pilot schon läuft.
- **Prüfung:** Der Paket-Workflow validiert den Eintrag mit `desktop-file-validate` und testet den Starter auf Debian, Ubuntu, Rocky, Alma und Fedora. Anleitung 28, F1-Hilfe (de/en/fr) und README ergänzt.
- **Application menu (KDE, GNOME, XFCE …):** the .deb and .rpm packages add **AV Pilot** to the menu by themselves (freedesktop entry `/usr/share/applications/av-pilot.desktop`, category Internet/Network, icon in 9 sizes + SVG in the hicolor theme). A click opens the web interface in the default browser and starts the service if needed (the desktop asks for the administrator password); right-click → *Restart service*. Removing the package removes the entry too.
- **Right address:** at start the service writes its address (port, HTTP/HTTPS, base path – also from the admin menu Settings) to `/run/av-pilot/url` (new variable `AVPILOT_URL_FILE`, packages only); the launcher `av-pilot-open` reads it.
- **tar.gz:** new script `install-desktop.sh` adds the entry for your own user (`~/.local/share`) or with sudo for everyone (`/usr/local/share`); `--uninstall` removes it. `av-pilot-starten.sh` only opens the browser when AV Pilot is already running.
- **Checks:** the packages workflow validates the entry with `desktop-file-validate` and tests the launcher on Debian, Ubuntu, Rocky, Alma and Fedora. Guide 28, F1 help (de/en/fr) and README updated.
## [1.61.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.61.2) – 2026-12-15

Help and guides brought up to date / Hilfe und Anleitungen auf den aktuellen Stand gebracht

- **F1-Hilfe (de/en/fr):** Anleitung „AV Pilot installieren: Linux-Paket oder Docker“ mit neuem Schritt Docker (Container-Image, Offline-Variante, Signaturprüfung, Reverse Proxy, `/health`, `NETWORK_MODE`) und neuen Schaubildern; der Align Controller steht dort nicht mehr mit der `.app`, sondern mit dem Hinweis „nur über den NETGEAR Align AppHub“. „App aktualisieren“ beschreibt Linux-Paket, Docker und AppHub sowie den Wartebetrieb aus v1.61.1.
- **Nachschlagen:** neuer Abschnitt „Installation, Betrieb & Einstellungen“; „Sicherung, Archiv & Export“ mit Komplett-Sicherung, Sicherung vor Updates und Wartebetrieb; Zertifizierungsstelle bei den Schlüsseln; Symbolleiste mit dem Zahnrad an der richtigen Stelle.
- **Systemzustand:** Hinweis nennt `/health` als Docker-Healthcheck und `/healthz` als ausführlichen Zustand.
- **README (de/en):** Docker-Beispiele mit `ghcr.io/traxpoint/av-pilot` statt eines alten lokalen Tags, Funktionstabelle um Firmware-Installation, Handbücher, Sicherung & Update, Zertifikate und Demo-Szenarien ergänzt, Linux-Abschnitt ohne `.app` für den Align Controller.
- **docs/:** Funktionsübersicht um Firmware-Installation, CA, Admin-Menü, Demo-Szenarien und Installation/Betrieb ergänzt; Symbolleisten- und Rollentabellen vervollständigt; Anleitungen 22 und 28 an „nur über den AppHub“ angepasst; zwei kaputte Links auf die Handbuch-Anleitung repariert; `/healthz` vs. `/health` in der Referenz korrigiert.
- **F1 help (de/en/fr):** guide "Install AV Pilot: Linux package or Docker" with a new Docker step (container image, offline variant, signature check, reverse proxy, `/health`, `NETWORK_MODE`) and new diagrams; the Align Controller is no longer listed with the `.app` but with "only through the NETGEAR Align AppHub". "Update the app" covers Linux package, Docker and AppHub plus the waiting mode from v1.61.1.
- **Reference:** new section "Installation, operation & settings"; "Backup, archive & export" with full backup, backup before updates and waiting mode; certificate authority with the keys; toolbar with the gear in the right place.
- **System status:** hint names `/health` as the Docker health check and `/healthz` as the detailed state.
- **README (de/en):** Docker examples use `ghcr.io/traxpoint/av-pilot` instead of an old local tag, feature table adds firmware installation, manuals, backup & update, certificates and demo scenarios, Linux section without the `.app` for the Align Controller.
- **docs/:** feature overview adds firmware installation, CA, admin menu, demo scenarios and installation/operation; toolbar and roles tables completed; guides 22 and 28 follow "only through the AppHub"; two broken links to the manuals guide fixed; `/healthz` vs. `/health` corrected in the reference.

## [1.61.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.61.1) – 2026-12-15

Waiting mode during the backup before an update / Wartebetrieb während der Sicherung vor einem Update

- **Wartebetrieb beim Start:** Läuft die automatische Sicherung vor einem Update oder eine vorgemerkte Wiederherstellung, lauscht sofort ein kleiner Webserver auf dem Port der Oberfläche. `/health` antwortet mit 200, die Oberfläche zeigt „Update wird vorbereitet, Sicherung läuft …“, Anmeldungen und Änderungen sind bis zum Ende gesperrt. Lange Sicherungen führen so nicht mehr zu einem Neustart durch eine Lebendprüfung, der die Sicherung jedes Mal von vorn beginnen ließ.
- **Fehlgeschlagene Sicherung:** AV Pilot startet nicht mehr mit ungesichertem Stand, sondern bleibt im Wartebetrieb und zeigt den Fehler an; die Daten bleiben unverändert (Abhilfe: Speicher freigeben oder `BACKUP_AUTO=off`).
- **Image-Signatur:** öffentlicher Schlüssel `cosign.pub` im Repository, Prüfanleitung in der README; `container.yml` prüft cosign per Prüfsumme und die Signatur gegen `cosign.pub`; neuer Workflow `cosign-sign.yml` signiert ein bereits veröffentlichtes Image nachträglich, ohne es neu zu bauen.
- Tests: API-BACKUP-05, Unit-Tests für Wartebetrieb und Starterkennung.
- **Waiting mode at start:** while the automatic backup before an update or a scheduled restore runs, a small web server listens on the interface port right away. `/health` answers 200, the interface shows "Preparing update, backup in progress …", logins and changes are blocked until it is done. Long backups no longer cause a restart by a liveness check that started the backup over each time.
- **Failed backup:** AV Pilot no longer starts with unsaved data; it stays in waiting mode and shows the error, the data stay unchanged (fix: free up storage or `BACKUP_AUTO=off`).
- **Image signature:** public key `cosign.pub` in the repository, verification steps in the README; `container.yml` checks cosign by checksum and the signature against `cosign.pub`; new workflow `cosign-sign.yml` signs an already published image afterwards without rebuilding it.
- Tests: API-BACKUP-05, unit tests for waiting mode and start detection.

## [1.61.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.61.0) – 2026-12-15

Ready for the NETGEAR Align AppHub / Vorbereitet für den NETGEAR Align AppHub

- **Erste Version, die die technischen Anforderungen des NETGEAR Align AppHub an App-Images erfüllt.** Frühere Versionen erfüllen sie nicht. Offen sind nur Schritte auf NETGEAR-Seite.
- **Hinweis überall:** Downloads aus diesem Repository lassen sich nicht auf dem Align Controller installieren; Apps für den Controller gibt es nur über den NETGEAR Align AppHub (README oben, Hinweisdatei in der ZIP, Workflow `release-notice.yml` setzt den Hinweis oben in die Release-Notes, auch rückwirkend per „Run workflow → all“).
- **Oberfläche unter einem Pfad-Präfix** hinter einem Reverse Proxy: neue Einstellung `BASE_PATH`, auch per `X-Forwarded-Prefix`. API-Aufrufe, WebSockets (Terminal, RDP/VNC), Downloads und SSO-Anmeldung folgen dem Präfix; Anfragen mit und ohne Präfix werden angenommen.
- **`/health`**: einfache Lebendprüfung (200 ohne Anmeldung, auch bei `WEB_ALLOW`); Docker-HEALTHCHECK nutzt sie.
- **Ohne Host-Netz** (neue Einstellung `NETWORK_MODE`, Standard `auto` erkennt Container-Netze): Multicast-Erkennung wird übersprungen, Hinweis im Discovery-Reiter und bei den Firmware-Diensten.
- **Container-Image auf ghcr.io:** Workflow `container.yml` baut, prüft und veröffentlicht `ghcr.io/traxpoint/av-pilot:<version>` (linux/amd64) und hängt Referenz + sha256-Digest an.
- Neue Anleitung 29 (de/en) mit gemessenem Ressourcenbedarf (350 Geräte ≈ 200 MB RAM). README, Anleitung 22 und build-app.sh korrigiert.
- Behoben: Klick auf eine Telnet-Verbindung in der Verbindungsliste öffnete ein Remote-Desktop- statt eines Terminal-Tabs.
- Tests: API-HUB-01…04, UI-29 (Proxy mit Pfad-Präfix, Terminal per WebSocket, Hinweis ohne Host-Netz).
- **First version that meets the NETGEAR Align AppHub's technical requirements for app images.** Earlier versions do not. Only steps on NETGEAR's side remain.
- **Notice everywhere:** downloads from this repository cannot be installed on the Align Controller; apps for the controller come only through the NETGEAR Align AppHub (README top, notice file in the ZIP, workflow `release-notice.yml` puts the notice at the top of the release notes, also for past releases via "Run workflow → all").
- **Interface under a path prefix** behind a reverse proxy: new setting `BASE_PATH`, also via `X-Forwarded-Prefix`. API calls, WebSockets (terminal, RDP/VNC), downloads and SSO login follow the prefix; requests with and without prefix are accepted.
- **`/health`**: simple liveness check (200 without login, also with `WEB_ALLOW`); the Docker HEALTHCHECK uses it.
- **Without host network** (new setting `NETWORK_MODE`, default `auto` detects container networks): multicast detection is skipped, hint in the discovery tab and with the firmware services.
- **Container image on ghcr.io:** workflow `container.yml` builds, tests and publishes `ghcr.io/traxpoint/av-pilot:<version>` (linux/amd64) and attaches reference + sha256 digest.
- New guide 29 (de/en) with measured resource use (350 devices ≈ 200 MB RAM). README, guide 22 and build-app.sh corrected.
- Fixed: clicking a Telnet connection in the connection list opened a remote desktop tab instead of a terminal.
- Tests: API-HUB-01…04, UI-29 (proxy with path prefix, terminal over WebSocket, hint without host network).

## [1.60.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.60.0) – 2026-12-14

AV Pilot as Linux packages (.deb/.rpm) / AV Pilot als Linux-Pakete (.deb/.rpm)

- **Linux-Pakete** neben der `.app` für den Align Controller: Jedes Release enthält ab jetzt `.deb` (Debian/Ubuntu), `.rpm` (Red Hat/Rocky/Alma/Fedora) und `…-linux-x86_64.tar.gz` – ohne Docker, mit allen Funktionen.
- systemd-Dienst `av-pilot` (eigener Benutzer `avpilot`, Daten in `/var/lib/av-pilot`, Einstellungen in `/etc/av-pilot/av-pilot.env`, Ports unter 1024 ohne root), Update per Paketinstallation, Entfernen behält die Daten. OpenSSL ist eingebaut; läuft ab glibc 2.28 (Debian 10+, Ubuntu 20.04+, RHEL 8+).
- **Release-Workflow** `packages.yml` baut die Pakete in GitHub Actions, startet sie zur Probe, installiert .deb/.rpm testweise auf Debian, Ubuntu, Rocky, Alma und Fedora und hängt sie samt ergänzter `SHA256SUMS` an das Release.
- Schnittstellenbindung und andere Linux-spezifische Stellen zentral gekapselt (`netif::bind_tcp`/`bind_socket`); Verhalten unter Linux unverändert.
- Neue F1-Anleitung (de/en/fr) und Anleitung 28 (de/en); README um die Installation ergänzt und Hinweis zum Align-Paketformat aktualisiert.
- **Linux packages** next to the `.app` for the Align Controller: every release now contains `.deb` (Debian/Ubuntu), `.rpm` (Red Hat/Rocky/Alma/Fedora) and `…-linux-x86_64.tar.gz` – no Docker, all features.
- systemd service `av-pilot` (own user `avpilot`, data in `/var/lib/av-pilot`, settings in `/etc/av-pilot/av-pilot.env`, ports below 1024 without root), update by installing the package, removal keeps the data. OpenSSL built in; runs on glibc 2.28 and later (Debian 10+, Ubuntu 20.04+, RHEL 8+).
- **Release workflow** `packages.yml` builds the packages in GitHub Actions, test-starts them, test-installs .deb/.rpm on Debian, Ubuntu, Rocky, Alma and Fedora and attaches them with an extended `SHA256SUMS` to the release.
- Interface binding and other Linux-specific code encapsulated (`netif::bind_tcp`/`bind_socket`); behaviour on Linux unchanged.
- New F1 guide (de/en/fr) and guide 28 (de/en); README covers the installation and updates the note on the Align package format.

## [1.59.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.59.1) – 2026-12-14

Admin menu next to Help, admin groups only / Admin-Menü neben der Hilfe, nur Admin-Gruppen

- **Admin-Menü „Einstellungen“ sitzt jetzt rechts neben der Hilfe** in der oberen Leiste.
- **Nur für Mitglieder einer Admin-Gruppe**: Für alle anderen ist das Zahnrad samt Fenster und Bestätigungsleiste ausgeblendet; die Schnittstelle `/api/appconfig*` lehnt sie ab, auch bei offenem Zugang ohne Benutzerverwaltung. Wird einer Gruppe das Admin-Recht entzogen, gilt das sofort.
- Tests: neuer API-ACFG-05, UI-28 prüft die Position.
- **Admin menu “Settings” now sits right next to Help** in the top bar.
- **Members of an admin group only**: for everyone else the gear icon, its window and the confirmation bar are hidden; the `/api/appconfig*` API rejects them, also with open access without user management. Revoking a group's admin right takes effect immediately.
- Tests: new API-ACFG-05, UI-28 checks the position.

## [1.59.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.59.0) – 2026-12-14

Admin menu for all app parameters and environment variables / Admin-Menü für alle App-Parameter und Umgebungsvariablen

- **Admin-Menü „Einstellungen“** (Zahnrad in der oberen Leiste, nur Admins): alle 52 Parameter der App, auch sämtliche Umgebungsvariablen, nach Gruppen geordnet, mit Suche, Beschreibung (de/en/fr), Standard- und Umgebungswert und der Herkunft des verwendeten Werts (Standard, Umgebung, Admin-Menü).
- **Vorrang Admin-Menü > Umgebungsvariable > Standard**: Werte werden in `/data/app-settings.json` gespeichert (0600) und gelten nach einem Neustart, den das Menü per Klick auslöst. Auf dem Align Controller muss die App-Verwaltung dafür nicht mehr geöffnet werden.
- **Prüfung beim Speichern** (Bereiche, IP-/CIDR-Listen, Pfade, URLs, `PEER_KEY`-Länge, TLS-Zertifikat lesbar, eigene Adresse in `WEB_ALLOW`), Geheimnisse (`PEER_KEY`, `HEARTBEAT_URL`) werden nie angezeigt, jede Änderung im Audit-Log ohne Geheimnisse.
- **Schutz vor Aussperren**: Änderungen am Netzwerkzugang (Port, TLS, Adressen, Allowlist, Proxys) müssen nach dem Neustart innerhalb von 10 Minuten bestätigt werden; sonst, bei Startfehlern des Webservers oder nach drei unbestätigten Starts stellt AV Pilot die alten Werte wieder her. Notbremse `SETTINGS_OVERRIDE=off`.
- **Reiter „Weitere Einstellungen in der App“** öffnet per Klick die Einstellungen, die in der App selbst liegen (Benutzer/LDAP/SSO, E-Mail-Server, Logging, Schwellwerte, Traps, Datenbank, eigene Standards, Firmware-Server, CA, Sicherung).
- Neue F1-Anleitung (de/en/fr), Anleitung 27 (de/en), Konfigurationsreferenz und Anleitung 12 ergänzt; Tests API-ACFG-01..04, UI-26 und Unit-Tests.
- **Admin menu “Settings”** (gear icon in the top bar, admins only): all 52 app parameters, including every environment variable, grouped, with search, description (de/en/fr), default and environment value and the source of the value in use (default, environment, admin menu).
- **Precedence admin menu > environment variable > default**: values are stored in `/data/app-settings.json` (0600) and apply after a restart, which the menu triggers with one click. On the Align Controller the app management no longer needs to be opened for this.
- **Validation on save** (ranges, IP/CIDR lists, paths, URLs, `PEER_KEY` length, TLS certificate readable, own address in `WEB_ALLOW`); secrets (`PEER_KEY`, `HEARTBEAT_URL`) are never displayed; every change in the audit log without secrets.
- **Lock-out protection**: network access changes (port, TLS, addresses, allowlist, proxies) must be confirmed within 10 minutes after the restart; otherwise, if the web server fails to start, or after three unconfirmed starts, AV Pilot restores the old values. Emergency brake `SETTINGS_OVERRIDE=off`.
- **Tab “More settings in the app”** opens the settings stored in the app itself with one click (users/LDAP/SSO, e-mail server, logging, thresholds, traps, database, own standards, firmware servers, CA, backup).
- New F1 guide (de/en/fr), guide 27 (de/en), configuration reference and guide 12 updated; tests API-ACFG-01..04, UI-26 and unit tests.

## [1.58.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.58.1) – 2026-12-13

Macros, scripts and Multi-Exec in one menu item / Makros, Skripte und Multi-Exec in einem Menüpunkt

- **Ein Menüpunkt statt zwei**: Das Blitz-Symbol der Kopfleiste heißt jetzt **Makros, Skripte & Multi-Exec** und öffnet ein Fenster mit der Bibliothek links (Ordner, Neu, Import/Export, Freigabe) und der Ausführung auf mehreren Geräten rechts. Das eigene Code-Klammern-Symbol für die Bibliothek und sein Dialog entfallen; alle Funktionen waren dort schon links in Multi-Exec vorhanden.
- Im Terminal bleibt das Code-Klammern-Symbol zum Ausführen eines Eintrags unverändert.
- F1-Hilfe (de/en/fr), Anleitungen 01 und 25 (de/en) und die Bedienungsreferenz angepasst; Test UI-25 prüft, dass nur noch ein Menüpunkt da ist.
- **One menu item instead of two**: the lightning icon in the top bar is now called **Macros, scripts & Multi-Exec** and opens one window with the library on the left (folders, new, import/export, sharing) and running on several devices on the right. The separate code-brackets icon for the library and its dialog are gone; all of their functions were already on the left in Multi-Exec.
- In a terminal the code-brackets icon for running an entry is unchanged.
- F1 help (de/en/fr), guides 01 and 25 (de/en) and the usage reference updated; test UI-25 checks that only one menu item is left.

## [1.58.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.58.0) – 2026-12-13

Manuals and datasheets per device / Handbücher und Datenblätter je Gerät

- **Reiter „Handbücher“** in der Geräteansicht (Geräte & Überwachung, neben Traps): Datenblätter, Handbücher, Kurzanleitungen, Versionshinweise und weitere Dokumente je Hersteller und Modell; gespeicherte Dateien sind auch ohne Internet verfügbar. Alle Angemeldeten sehen und öffnen, Admins pflegen.
- **Quellen**: Adresse eintragen (die App lädt die Datei im Hintergrund), nur als Link speichern oder Datei hochladen. Die App sucht nicht selbst im Internet; vorgeschlagen werden nur die Support-Seite bekannter Hersteller und eine Websuche im eigenen Browser.
- **Regelbetrieb geht vor**: immer nur ein Download, bandbreitenbegrenzt (Standard 256 KiB/s, einstellbar), anhaltbar, Grenzen je Datei (200 MB) und insgesamt (2 GB), mindestens 1 GB bleibt frei; vorübergehende Fehler bis zu dreimal wiederholt.
- **Komplett-Sicherung** fragt, ob Handbücher eingeschlossen werden. Bei Nein bleibt die Liste in der Sicherung, die Verweise auf die Dateien werden getrennt; nach dem Wiederherstellen verknüpft AV Pilot noch vorhandene Dateien automatisch, fehlende lassen sich neu laden.
- **Manuals tab** in the device view (Devices & monitoring, next to Traps): datasheets, manuals, quick start guides, release notes and other documents per manufacturer and model; stored files are available without internet. All signed-in users can view and open, admins maintain.
- **Sources**: enter an address (the app downloads the file in the background), save only as a link, or upload a file. The app does not search the internet by itself; it only suggests the support page of known manufacturers and a web search in your own browser.
- **Normal operation first**: one download at a time, bandwidth-limited (default 256 KiB/s, adjustable), can be paused, limits per file (200 MB) and in total (2 GB), at least 1 GB stays free; temporary errors retried up to three times.
- **Full backup** asks whether to include manuals. With No the list stays in the backup but the links to the files are removed; after a restore AV Pilot re-links files still present, missing ones can be downloaded again.

## [1.57.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.57.0) – 2026-12-13

Device APIs in Multi-Exec / Geräte-APIs in Multi-Exec

- **Geräte-APIs als Ziel in Multi-Exec** (Umschalter *SSH-Verbindungen | Geräte-APIs*, nur Admins): Nachrichten an Lightware LW3 (TCP 6107, Signatur je Nachricht), SVSI N-Series (TCP 50002), Crestron REST (CresNext, HTTPS mit Anmeldung über `/userlogin.html`), HTTP/REST bzw. NMOS (optional Basic-Auth) und einfache TCP-Text-Schnittstellen senden; die Antwort jeder Nachricht erscheint je Gerät. Bis zu 20 Geräte und 50 Nachrichten auf einmal, Makros und Platzhalter wie bei SSH.
- **API-Art automatisch** aus der erkannten Plattform (Lightware, Crestron außer Steuerprozessoren, SVSI-Encoder/-Decoder, Matrox/NMOS/IPMX) oder von Hand je Gerät (Art, Port, TLS, Benutzer, Passwort verschlüsselt).
- **Einrichtungshinweise** je API-Art laut Hersteller-Dokumentation (z. B. Cleartext Login bei Lightware, nur eine Verbindung und „Secure Ports Only“ bei SVSI, Authentifizierung bei Crestron) und Fehlermeldungen mit Hinweis, was am Gerät zu tun ist.
- **Automatisch einrichten**: Port und TLS suchen, speichern und Verbindung prüfen – ohne Änderung am Gerät. **Am Gerät einrichten** (Crestron): Authentifizierung über die SSH-Konsole einschalten und Administrator anlegen (`AUTH ON`), nur nach ausdrücklicher Bestätigung, optional mit Neustart. Alles im Audit-Log.
- **Doku**: neue Anleitung 26 (de/en, F1 de/en/fr).
- **Device APIs as a Multi-Exec target** (switch *SSH connections | Device APIs*, admins only): send messages to Lightware LW3 (TCP 6107, signature per message), SVSI N-Series (TCP 50002), Crestron REST (CresNext, HTTPS with login via `/userlogin.html`), HTTP/REST or NMOS (optional Basic Auth) and simple TCP text interfaces; the reply to every message is shown per device. Up to 20 devices and 50 messages at once, macros and placeholders as with SSH.
- **API type automatic** from the detected platform (Lightware, Crestron except control processors, SVSI encoders/decoders, Matrox/NMOS/IPMX) or by hand per device (type, port, TLS, user, password stored encrypted).
- **Setup hints** per API type from the vendor documentation (e.g. Cleartext Login on Lightware, single connection and “Secure ports only” on SVSI, authentication on Crestron) and error messages with a hint what to do on the device.
- **Set up automatically**: find port and TLS, store them and test the connection – without changing the device. **Set up on device** (Crestron): switch authentication on via the SSH console and create the administrator (`AUTH ON`), only after explicit confirmation, optionally with restart. Everything in the audit log.
- **Docs**: new guide 26 (de/en, F1 de/en/fr).

## 1.56.0 – 2026-12-13 (mit 1.57.0 veröffentlicht / released with 1.57.0)

Macro and script library in Multi-Exec / Makro- und Skript-Bibliothek in Multi-Exec

- **Bibliothek in Multi-Exec** (links im Dialog, auch über das Code-Klammern-Symbol): Makros und Skripte speichern, laden und in Ordnern mit Unterordnern ordnen; umbenennen, verschieben (auch per Drag & Drop), duplizieren, löschen, durchsuchen. Ersetzt die bisherigen Snippets (bestehende bleiben erhalten).
- **Makro oder Skript**: Makros laufen Zeile für Zeile, Skripte unverändert als Ganzes; `#!/bin/bash`, `#!/usr/bin/env python3` usw. wählt den Interpreter. Eigene Platzhalter `{NAME}` mit Vorgabewert werden vor dem Ausführen abgefragt; `{host}`, `{username}`, `{port}` jetzt auch in Multi-Exec je Gerät ersetzt.
- **Import/Export** als `.txt` (Befehle mit Kopfzeilen), `.json` (strukturiert, auch ganze Ordner als Paket) oder ohne Dateiendung (nur Inhalt, z. B. als Skriptdatei für ein Gerät).
- **Freigabe**: Einträge sind privat, lassen sich für alle oder (Admins) für Benutzergruppen freigeben – andere dürfen sie ausführen und kopieren, nicht ändern. Teil von `store.json` und damit der Komplett-Sicherung; Audit-Einträge für Anlegen, Ändern, Import, Export.
- **Doku**: neue Anleitung 25 (de/en, F1 de/en/fr).
- **Library in Multi-Exec** (left in the dialog, also behind the code-brackets icon): save, load and organise macros and scripts in folders and subfolders; rename, move (also by drag & drop), duplicate, delete, search. Replaces the former snippets (existing ones are kept).
- **Macro or script**: macros run line by line, scripts unchanged as a whole; `#!/bin/bash`, `#!/usr/bin/env python3` etc. picks the interpreter. Own placeholders `{NAME}` with defaults are asked for before running; `{host}`, `{username}`, `{port}` are now also replaced per device in Multi-Exec.
- **Import/export** as `.txt` (commands with header lines), `.json` (structured, also whole folders as a package) or without file extension (content only, e.g. as a script file for a device).
- **Sharing**: entries are private and can be shared with everyone or (admins) with user groups – others may run and copy them, not change them. Part of `store.json` and thus of the full backup; audit entries for create, change, import, export.
- **Docs**: new guide 25 (de/en, F1 de/en/fr).

## [1.54.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.54.0) – 2026-12-13

Firmware installation on devices – scheduled, over LAN or Wi-Fi, with installation log / Firmware-Installation auf Geräten – geplant, über LAN oder WLAN, mit Installationsprotokoll

- **Bis zu 5 Versionen je Gerätetyp** in der Firmware-Ablage (Zähler „3 von 5 Versionen“); eine 6. Version wird abgelehnt, Firmware in geplanten/laufenden Installationen ist gegen Löschen gesperrt.
- **Reiter Installation** (Admins): Firmware-Version, Geräte, Befehlsvorlage, Controller-Schnittstelle (automatisch = Weg zum Gerät über LAN **oder WLAN**, oder fest) und Zeitpunkt (sofort/geplant). Je Gerät ein Auftrag, max. 4 parallel; TFTP/SFTP wird bei Bedarf auf der passenden Schnittstelle gestartet.
- **Befehlsvorlagen** mit Platzhaltern (`{url}`, `{server}`, `{path}`, `{file}`, `{version}`, `{sha256}`, `{host}` …): SSH-Befehl mit dem Gerätezugang oder HTTP-Aufruf einer Hersteller-API (Basic-Auth, selbstsignierte Zertifikate); HTTP-Downloads über Einmal-Link. Keine geratenen Herstellerbefehle – Beispiele nur als Ausgangspunkt.
- **Reiter Installationsprotokoll**: jeder Schritt mit Geräteausgabe und Downloads durch das Gerät (TFTP/SFTP/HTTP), Filter, Export als CSV, JSONL und .log (wie Menü Logging), je Installation als .log; „Erneut versuchen“.
- **Doku**: Anleitung 23 (de/en, F1 de/en/fr), Referenz Firmware/Netzwerk; Tests PROTO-FW-05, UI-20.
- **Up to 5 versions per device type** in the firmware repository (counter “3 of 5 versions”); a 6th version is refused, firmware used by planned/running installations cannot be deleted.
- **Installation tab** (admins): firmware version, devices, command template, controller interface (automatic = route to the device over LAN **or Wi-Fi**, or fixed) and time (now/planned). One job per device, max. 4 in parallel; TFTP/SFTP is started on the matching interface if needed.
- **Command templates** with placeholders (`{url}`, `{server}`, `{path}`, `{file}`, `{version}`, `{sha256}`, `{host}` …): SSH command with the device access or HTTP call of a manufacturer API (basic auth, self-signed certificates); HTTP downloads via one-time link. No guessed manufacturer commands – examples are starting points only.
- **Installation log tab**: every step with device output and downloads by the device (TFTP/SFTP/HTTP), filters, export as CSV, JSONL and .log (like the Logging menu), per installation as .log; “Try again”.
- **Docs**: guide 23 (de/en, F1 de/en/fr), firmware/network reference; tests PROTO-FW-05, UI-20.
## [1.53.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.53.1) – 2026-12-13

Click on the alert badge opens the alert list / Klick auf das Alarm-Zeichen öffnet die Alarmliste

- **Klick auf das rote Alarm-Zeichen** (obere Leiste, Seitenleiste „Geräte“, Knopf „Alarme“, minimiertes Fenster) öffnet das Fenster „Geräte & Überwachung“ direkt mit der Liste der offenen Alarme. Ein Klick auf den Knopf daneben verhält sich wie bisher. Tooltip, Hilfe (F1) und Anleitung 11 ergänzt (de/en/fr).
- **Clicking the red alert badge** (top bar, “Devices” sidebar tab, “Alerts” button, minimised window) opens the Devices & monitoring window directly on the list of open alerts. Clicking the button next to it works as before. Tooltip, help (F1) and guide 11 updated (de/en/fr).
- Alarmtabelle: Spalte „Quittiert“ wird bei schmalerem Fenster nicht mehr abgeschnitten. / Alert table: the “Acknowledged” column is no longer cut off in a narrower window.

## [1.53.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.53.0) – 2026-12-13

Full backup and safe app updates / Komplett-Sicherung und sichere App-Updates

- **Komplett-Sicherung** (Archiv-Symbol → *Sicherung & Archiv*, nur Admins): alle Daten aus `/data` – Benutzer, Verbindungen, Tresore, Schlüssel, Zertifizierungsstelle, Geräte-Inventar, Einstellungen, optional Monitoring-Verlauf, Firmware und App-Log – in einer Datei (`.avpbak`), mit Passphrase per AES-256-GCM verschlüsselt (PBKDF2-SHA256, 600 000 Runden; Veränderung und abgeschnittene Dateien werden erkannt). SQLite-Datenbanken als stimmige Momentaufnahme im laufenden Betrieb. Herunterladen, auf USB/SSD kopieren (`LOG_ARCHIVE_DIRS`), hochladen.
- **Automatische Sicherung vor jedem Update**: Startet eine neue Version mit Daten einer älteren, sichert AV Pilot den alten Stand, bevor etwas umgewandelt wird (`data/backups`, die letzten 3 bleiben; `BACKUP_AUTO`, `BACKUP_KEEP`). `data/app-version.json` merkt sich den Datenstand.
- **Wiederherstellen**: prüft die ganze Datei, sichert den aktuellen Stand („vor Wiederherstellung“), startet AV Pilot neu und tauscht die Daten beim Start, bevor die App sie liest. Nicht gesicherte Teile bleiben; Sicherungen mit Daten einer neueren Version werden abgelehnt. Auch zum Umzug auf einen neuen Controller.
- **Doku**: neue Anleitung 22 (de/en, F1 de/en/fr) mit Update-Ablauf für den Align Controller (Apps → Offline Install, Installed Apps, App-Lizenz); README-Installationsabschnitt nach dem GB406-Handbuch ergänzt.
- **Full backup** (archive icon → *Backup & archive*, admins only): all data in `/data` – users, connections, vaults, keys, certificate authority, device inventory, settings, optionally monitoring history, firmware and app log – in one file (`.avpbak`), encrypted with a passphrase using AES-256-GCM (PBKDF2-SHA256, 600,000 rounds; tampering and truncated files are detected). SQLite databases as consistent snapshots while running. Download, copy to USB/SSD (`LOG_ARCHIVE_DIRS`), upload.
- **Automatic backup before every update**: when a new version starts with data of an older one, AV Pilot saves the old state before converting anything (`data/backups`, last 3 kept; `BACKUP_AUTO`, `BACKUP_KEEP`). `data/app-version.json` records the data version.
- **Restore**: verifies the whole file, saves the current state (“before restore”), restarts AV Pilot and swaps the data at start before the app reads it. Parts not in the backup stay; backups with data of a newer version are refused. Also for moving to a new controller.
- **Docs**: new guide 22 (de/en, F1 de/en/fr) with the update procedure for the Align Controller (Apps → Offline Install, Installed Apps, app license); README installation section extended from the GB406 manual.

## [1.52.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.52.3) – 2026-12-13

Tidy file field for firmware upload / Sauberes Dateifeld beim Firmware-Upload

- **Firmware hochladen → Firmware-Datei**: Label über dem Feld in derselben Schrift wie „Gerätetyp/Version/Notizen“; darunter ein Button „Datei auswählen…“ im App-Stil (Upload-Symbol, Tooltip) statt des Browser-Standardbuttons. Button und Dateiname gleich groß mit deutlichem Abstand; nach der Auswahl Name + Größe, nach dem Hochladen zurückgesetzt.
- **Upload firmware → Firmware file**: label above the field in the same type as “Device type/Version/Notes”; below it an app-style “Choose file…” button (upload icon, tooltip) instead of the browser’s default button. Button and file name share one font size with clear spacing; after choosing, name + size are shown, reset after the upload.

## [1.52.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.52.2) – 2026-12-13

Alert badge only for unacknowledged alerts / Alarm-Zeichen nur für unquittierte Alarme

- **Rotes Alarm-Zeichen** (obere Leiste, Seitenleiste „Geräte“, Alarme-Knopf, minimiertes Fenster) zählt nur noch unquittierte Alarme. Sind alle quittiert, verschwindet es sofort, bis ein neuer Alarm auftritt. Steigt ein quittierter Alarm von Warnung auf kritisch, gilt er als neu und wird wieder gezählt. `/api/alerts/summary` liefert dafür `critical_unacked`/`warning_unacked`.
- **Alarmliste übersichtlicher**: Die Tabelle nutzt die ganze Fensterbreite, die Spalten haben mehr Abstand und Trennlinien, lange Texte im Feld „Wert“ brechen um (auch in der Geräteansicht).
- **Red alert badge** (top bar, “Devices” sidebar, Alerts button, minimised window) now counts unacknowledged alerts only. Once all are acknowledged it disappears immediately until a new alert occurs. If an acknowledged alert escalates from warning to critical it counts as new again. `/api/alerts/summary` returns `critical_unacked`/`warning_unacked` for this.
- **Clearer alert list**: the table uses the full window width, columns have more spacing and row separators, long texts in the “Value” column wrap (also in the device view).

## [1.52.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.52.1) – 2026-12-13

Version number links to the release notes / Versionsnummer verlinkt die Release Notes

- **Hilfe (F1) → Über**: Die Versionsnummer ist jetzt ein Link auf die Release Notes genau dieser Version auf GitHub (`…/releases/tag/v<Version>`); öffnet in einem neuen Tab, mit Tooltip.
- **Help (F1) → About**: the version number is now a link to the release notes of exactly this version on GitHub (`…/releases/tag/v<version>`); opens in a new tab, with tooltip.

## [1.52.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.52.0) – 2026-12-13

TFTP/SFTP per network interface / TFTP/SFTP je Netzwerkschnittstelle

- **Schiebeschalter statt Kontrollkästchen** im Firmware-Dialog, bei den Download-Adressen und unter „Bereitstellen für Geräte über“.
- **Eine Instanz je Netzwerkschnittstelle**: Die Tabelle der Download-Adressen zeigt jede Schnittstelle (LAN, WLAN, VLAN) mit ihren Adressen und je einem Schalter für TFTP und SFTP. Bis zu 6 Instanzen je Dienst (`FW_SERVICE_MAX_IFACES`), z. B. auf allen 6 Ports des Align Controllers mit getrennten LANs. Jede Instanz bindet an die Adresse ihrer Schnittstelle und per `SO_BINDTODEVICE` an die Karte selbst; auch TFTP-Antworten verlassen nur diese Karte.
- **DHCP**: Adresswechsel werden innerhalb von 10 s übernommen (neu binden); ohne Adresse zeigt die Zeile „wartet auf Adresse“ und die Instanz startet, sobald eine da ist.
- Beim Hochladen starten die Schalter TFTP/SFTP auf allen LAN-/WLAN-Schnittstellen, falls der Dienst noch nirgends läuft. Ältere Einstellungen („an“) gelten als „auf allen LAN-/WLAN-Schnittstellen“. `TFTP_LISTEN_ADDR`/`SFTP_LISTEN_ADDR` gelten nur noch für `TFTP_SERVER=on`/`SFTP_SERVER=on`. Start/Stopp je Schnittstelle im Audit-Log (`TFTP@eth1`).
- **Slide switches instead of checkboxes** in the firmware dialog, at the download addresses and under “Provide to devices via”.
- **One instance per network interface**: the table of download addresses shows every interface (LAN, Wi-Fi, VLAN) with its addresses and one switch each for TFTP and SFTP. Up to 6 instances per service (`FW_SERVICE_MAX_IFACES`), e.g. on all 6 ports of the Align Controller with separate LANs. Each instance binds to the address of its interface and via `SO_BINDTODEVICE` to the port itself; TFTP replies also leave through that port only.
- **DHCP**: address changes are picked up within 10 s (rebind); without an address the row shows “waiting for address” and the instance starts as soon as one is assigned.
- When uploading, the TFTP/SFTP switches start the service on all LAN/Wi-Fi interfaces if it is not running anywhere yet. Older settings (“on”) count as “on all LAN/Wi-Fi interfaces”. `TFTP_LISTEN_ADDR`/`SFTP_LISTEN_ADDR` now only apply to `TFTP_SERVER=on`/`SFTP_SERVER=on`. Start/stop per interface is audited (`TFTP@eth1`).

## [1.51.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.51.2) – 2026-12-13

Tidier log file list / Aufgeräumte Log-Dateiliste

- **Logging → Speicher & Archiv, „Log-Dateien in der App“**: Kontrollkästchen im Tabellenkopf entfernt; stattdessen ist jede Zeile mit einem Klick wählbar (gewählte Zeilen hervorgehoben). Ruhigeres Schriftbild mit klaren Spaltenköpfen, Dateiname und „aktiv“-Abzeichen mit Abstand, Größe rechtsbündig.
- Aktionszeile neu ausgerichtet: Archivziel, „danach lokal löschen“ (normale Schrift, Kästchen auf der Mittellinie), „Auswahl archivieren“ und „Grenzen jetzt anwenden“ in einheitlicher Höhe mit gleichmäßigen Abständen; Tooltip am Löschen-Kästchen.
- **Logging → Storage & archive, “Log files in the app”**: removed the checkbox in the table header; each row can now be selected with one click instead (selected rows highlighted). Calmer type with clear column headers, file name and “active” badge spaced apart, size right-aligned.
- Action row realigned: archive target, “delete locally afterwards” (normal text, box on the centre line), “Archive selection” and “Apply limits now” at the same height with even spacing; tooltip on the delete checkbox.

## [1.51.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.51.1) – 2026-12-13

Readable user/group cards and device lists / Lesbare Benutzer-/Gruppenkarten und Gerätelisten

- **Sicherheit → Benutzer & Gruppen**: Karten neu aufgebaut, nichts überlappt mehr. Kopf mit Name und Abzeichen, Löschen abgesetzt oben rechts; darunter Status, Gruppen-Chips in voller Länge (umbrechend, größere ×-Schaltfläche mit Tooltip) und eine eigene Aktionszeile. Gruppenknopf heißt jetzt „Admin-Rechte geben/entziehen“ statt „Admin +/−“. Spalten stapeln sich, wenn der Dialog schmal ist.
- **Multi-Exec**: Geräteauswahl als Liste nach Verbindungsgruppe (Standort), Spalten Name und Ziel (`user@host:port`, Monospace), Filterfeld, Gruppen-Checkbox (alle/teilweise/keine), Zähler „n von m ausgewählt“, scrollbar mit festem Gruppenkopf. „Alle“/„Keine“ wirken auf die sichtbaren Geräte.
- Allgemein: Listenzeilen (Schlüssel, Archive, Firmware, Zertifikate) brechen Text um statt abzuschneiden, Buttons rutschen geschlossen in eine eigene Zeile; Checkbox-Listen (Gruppen bei Benutzer, Sichtbarkeit, LDAP) in bündigen Spalten.
- **Security → Users & groups**: cards rebuilt so nothing overlaps. Header with name and badges, delete set apart at the top right; below it status, full-length group chips (wrapping, larger × with tooltip) and a separate action row. The group button now reads “Grant/Revoke admin rights” instead of “Admin +/−”. Columns stack when the dialog is narrow.
- **Multi-Exec**: device selection as a list grouped by connection group (site), columns name and target (`user@host:port`, monospace), filter field, group checkbox (all/some/none), “n of m selected” counter, scrollable with sticky group headers. “All”/“None” apply to the visible devices.
- General: list rows (keys, archives, firmware, certificates) wrap text instead of clipping it, buttons move together to their own line; checkbox lists (user groups, visibility, LDAP) in aligned columns.

## [1.51.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.51.0) – 2026-12-12

Start TFTP/SFTP from the firmware dialog / TFTP/SFTP im Firmware-Dialog starten

- **Beim Hochladen wählen**: Im Firmware-Dialog unter „Bereitstellen für Geräte über“ TFTP und/oder SFTP ankreuzen – die gewählten Dienste starten sofort, ohne Umgebungsvariable und ohne Neustart der App.
- **Schalter bei den Download-Adressen**: TFTP-Server und SFTP-Server lassen sich jederzeit starten oder stoppen (laufende Übertragungen laufen zu Ende). Die Wahl bleibt nach einem Neustart erhalten (`data/firmware_services.json`); wird die letzte Firmware gelöscht, stoppen die Dienste wieder. Kann ein Port nicht geöffnet werden, zeigt der Dialog den Fehler.
- `TFTP_SERVER=on` / `SFTP_SERVER=on` schalten einen Dienst weiterhin fest ein (dann in der App nicht abschaltbar); Ports, Adressen und `TFTP_ALLOW` kommen wie bisher aus den Umgebungsvariablen. Nur Admins, Start/Stopp im Audit-Log.
- **Choose when uploading**: in the firmware dialog, tick TFTP and/or SFTP under “Provide to devices via” – the chosen services start right away, without an environment variable and without restarting the app.
- **Switches at the download addresses**: start or stop the TFTP and SFTP servers at any time (running transfers finish). The choice is kept after a restart (`data/firmware_services.json`); when the last firmware is deleted, the services stop again. If a port cannot be opened, the dialog shows the error.
- `TFTP_SERVER=on` / `SFTP_SERVER=on` still switch a service on permanently (it then cannot be switched off in the app); ports, addresses and `TFTP_ALLOW` still come from the environment variables. Admins only, start/stop is audited.

## [1.50.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.50.0) – 2026-12-12

Own certificate authority / Eigene Zertifizierungsstelle

- **Schlüsselverwaltung → Zertifizierungsstelle**: AV Pilot stellt als eigene CA TLS-Zertifikate aus. Root-CA (ECDSA P-256, 10 Jahre) mit Schlüssel nur verschlüsselt (CA-Passphrase, PBKDF2 600 000 Runden, nicht gespeichert), Zwischen-CA (3 Jahre) für den Alltag, Namensbeschränkung auf private Netze und lokale Domains (anpassbar).
- **Weboberfläche mit CA-Zertifikat**: auf Wunsch bezieht AV Pilot sein HTTPS-Zertifikat von der eigenen CA, für alle eigenen Adressen, wird ohne Neustart geladen und automatisch erneuert. Root-Zertifikat einmal verteilen (ohne Anmeldung unter `/ca.crt` bzw. `/ca.der`, Anleitung je System in der App) – keine Browserwarnungen mehr.
- **Zertifikate für Geräte**: per Formular (Schlüssel wird erzeugt, nur einmal ausgeliefert, PEM oder PKCS#12/.pfx mit AES-256 oder 3DES) oder durch Signieren eines CSR des Geräts; Name und Adresse aus der Geräteliste übernehmbar. Liste der ausgestellten Zertifikate mit Ablaufdatum.
- **Ablaufwarnung** in der Selbstüberwachung (Prüfung „Zertifikate“): Gerätezertifikate 30 Tage, Root/Zwischen-CA 60 Tage vor Ablauf.
- Nur Admins; alle Aktionen im Audit-Log. Neue Anleitung 21 (de/en) und F1-Hilfe. Noch nicht enthalten: Widerruf/Sperrlisten, Zwischen-CA je Active-Active-Knoten, Import einer Firmen-CA.
- **Key management → Certificate authority**: AV Pilot issues TLS certificates as its own CA. Root CA (ECDSA P-256, 10 years) whose key is stored only encrypted (CA passphrase, PBKDF2 600,000 rounds, never stored), intermediate CA (3 years) for daily use, name constraints limited to private networks and local domains (editable).
- **Web interface with a CA certificate**: optionally AV Pilot takes its HTTPS certificate from its own CA, for all its addresses, loaded without a restart and renewed automatically. Distribute the root certificate once (without sign-in at `/ca.crt` or `/ca.der`, per-system instructions in the app) – no more browser warnings.
- **Certificates for devices**: via form (key is generated and delivered only once, PEM or PKCS#12/.pfx with AES-256 or 3DES) or by signing the device's CSR; name and address can be taken from the device list. List of issued certificates with expiry.
- **Expiry warning** in self-monitoring (check “Certificates”): device certificates 30 days, root/intermediate CA 60 days before expiry.
- Admins only; every action is audited. New guide 21 (de/en) and F1 help. Not yet included: revocation/CRLs, one intermediate CA per active-active node, importing a company CA.

## [1.49.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.49.3) – 2026-12-12

Code quality / Codequalität

- Quelltext einheitlich mit `cargo fmt` formatiert und alle Clippy-Hinweise bereinigt; neuer CI-Job „Format + Clippy“ prüft beides bei jedem Push (keine Funktionsänderung).
- Uhrprüfung: `CLOCK_NTP_SERVER` mit einer IPv6-Adresse ohne eckige Klammern (z. B. `fe80::1`) oder `[IPv6]` ohne Port wird jetzt richtig angesprochen.
- Source code formatted consistently with `cargo fmt` and all Clippy findings fixed; a new CI job “Format + Clippy” checks both on every push (no functional change).
- Clock check: `CLOCK_NTP_SERVER` with an IPv6 address without square brackets (e.g. `fe80::1`) or `[IPv6]` without a port is now addressed correctly.

## [1.49.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.49.2) – 2026-12-12

Security hardening / Sicherheit nachgeschärft

- **Ordner-Rechte**: Verbindungsordner dürfen nur noch Admins oder ihr Ersteller umbenennen und löschen, der Ersteller nur, solange keine Verbindungen anderer Benutzer darin liegen (bisher durfte jeder angemeldete Benutzer jeden Ordner ändern). Anlegen, Ändern und Löschen stehen im Audit-Log.
- **TOTP-Codes nur einmal gültig**: Ein mitgelesener Zwei-Faktor-Code kann innerhalb seines Gültigkeitsfensters nicht erneut verwendet werden.
- **Passwort-Hashes mit 600 000 PBKDF2-Runden** (bisher 100 000); vorhandene Passwörter werden bei der nächsten Anmeldung automatisch umgestellt.
- **Content-Security-Policy**: WebSockets nur noch zum eigenen Host (bisher zu beliebigen Zielen erlaubt).
- **Selbstsigniertes Zertifikat enthält die LAN-Adressen** der Schnittstellen, den Hostnamen und `PUBLIC_HOSTS`; ändern sie sich, wird es neu erzeugt (der Browser fragt dann einmal erneut).
- **Docker**: Basis-Images per Digest festgelegt, Standard-Version des Image-Labels nicht mehr veraltet.
- Robustheitstest für den SNMP-Trap-Parser (zufällig veränderte Pakete).
- **Folder permissions**: connection folders can only be renamed or deleted by admins or their creator, the creator only while no other user's connections are in them (previously any signed-in user could change any folder). Creating, changing and deleting are audited.
- **TOTP codes valid only once**: an intercepted two-factor code can no longer be reused within its validity window.
- **Password hashes with 600,000 PBKDF2 rounds** (previously 100,000); existing passwords are upgraded automatically at the next sign-in.
- **Content Security Policy**: WebSockets only to the own host (previously to any destination).
- **Self-signed certificate includes the LAN addresses** of the interfaces, the host name and `PUBLIC_HOSTS`; if they change it is regenerated (the browser asks once more).
- **Docker**: base images pinned by digest, the image label's default version is no longer outdated.
- Robustness test for the SNMP trap parser (randomly mutated packets).

## [1.49.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.49.1) – 2026-12-12

Faster with many devices / Schneller bei vielen Geräten

- **Geräteliste**: Die verschlüsselte Geheimnisdatei wird nur noch einmal gelesen statt einmal je Gerät (bei 500 Geräten bisher 500-mal pro Aufruf).
- **Weniger Last durch offene Browser-Tabs**: Der Weiterleitungsstatus wird über den neuen, schlanken Endpunkt `GET /api/forwards` aktualisiert statt alle 4 s den gesamten Zustand samt eigener Zugangsdaten zu laden; verdeckte Tabs fragen nicht mehr ab, der Baum wird nur bei Änderungen neu gezeichnet.
- **/healthz und Partner-Heartbeat warten nie auf die Datenbank**: Während VACUUM oder Wartung liefern sie die zuletzt gelesenen Werte, statt zu blockieren (sonst konnte der Partner den Knoten für ausgefallen halten).
- **Keine doppelten Abfragen**: Ein Gerät wird erst wieder eingeplant, wenn seine vorige Abfrage beendet ist; „Jetzt abfragen“ wartet auf eine laufende automatische Abfrage.
- **SNMPv3**: Abgeleitete Schlüssel werden zwischengespeichert (bisher 1 MB Hash je Abfrage und je Trap); Traps werden außerhalb des Empfangs-Threads ausgewertet.
- **Benachrichtigungen**: Mail, Webhook und Syslog werden parallel zugestellt; ein nicht erreichbarer Mailserver hält die anderen Kanäle nicht mehr auf.
- **Kein Log-Fluten durch abgewiesene Traps**: höchstens eine Meldung je Quelle und Art in 10 min, mit Zahl der übersprungenen Pakete.
- **Uploads ohne Pufferung im Arbeitsspeicher**: Firmware wird direkt auf die Platte geschrieben (mit Prüfsumme und fsync), SFTP-Uploads werden stückweise weitergereicht (bisher bis 512 MB im RAM).
- **Device list**: the encrypted secrets file is read once instead of once per device (previously 500 times per call with 500 devices).
- **Less load from open browser tabs**: the forwarding status is refreshed via the new lightweight endpoint `GET /api/forwards` instead of loading the whole state including own credentials every 4 s; hidden tabs no longer poll, the tree is only redrawn on changes.
- **/healthz and the partner heartbeat never wait for the database**: during VACUUM or maintenance they return the last values instead of blocking (the partner could otherwise consider the node down).
- **No duplicate polls**: a device is only scheduled again once its previous poll has finished; “Poll now” waits for a running automatic poll.
- **SNMPv3**: derived keys are cached (previously a 1 MB hash per request and per trap); traps are evaluated outside the receiver thread.
- **Notifications**: mail, webhook and syslog are delivered in parallel; an unreachable mail server no longer holds up the other channels.
- **No log flooding from rejected traps**: at most one entry per source and kind in 10 min, with the number of skipped packets.
- **Uploads without buffering in memory**: firmware is written straight to disk (with checksum and fsync), SFTP uploads are passed on in chunks (previously up to 512 MB in RAM).

## [1.49.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.49.0) – 2026-12-12

Active-Active hardened / Active-Active abgesichert

- **Kein Datenverlust mehr beim Koppeln zweier befüllter Knoten**: Hatten beide Knoten schon eigene Geräte, übernahm bisher einer still die Konfiguration des anderen und löschte dabei seine Geräte samt Verlauf. Jetzt hält der Abgleich an und meldet das (Systemzustand, App-Log `peer.sync_blocked`); die Überwachung läuft auf beiden weiter. Mit `PEER_ADOPT=on` übernimmt ein Knoten bewusst die Konfiguration des Partners.
- **Abgleich nur zwischen gleichen Versionen**: Unterscheidet sich die Version (Haupt- und Nebenversion), wird die Konfiguration nicht abgeglichen, bis beide Knoten aktualisiert sind.
- **Signierte Antworten**: Auch die Antworten des Partners sind jetzt per HMAC an Anfrage, Status und Inhalt gebunden. Eine gefälschte Heartbeat-Antwort kann keine Geräte mehr einem Phantom-Knoten zuteilen und so deren Alarm-Mails unterdrücken. `PEER_URL` mit `http://` nur noch mit `PEER_ALLOW_HTTP=on`.
- **Zuständigkeit berücksichtigt die Zustellung des Partners**: Meldet der Partner seit über 10 min hängende Benachrichtigungen, stellt dieser Knoten alle Alarme selbst zu. Der nicht zuständige Knoten verbraucht kein Mail-Stundenkontingent mehr und kennt offene Alarme, sodass er bei einer Übernahme auch deren Ende meldet.
- Hinweis: Knoten mit 1.48.x und 1.49.0 erkennen sich gegenseitig nicht (Partner gilt als ausgefallen, beide benachrichtigen). Beide Knoten zeitnah aktualisieren.
- **No more data loss when pairing two filled nodes**: if both nodes already had their own devices, one silently took over the other's configuration and deleted its own devices including history. Sync now pauses and reports it (system status, app log `peer.sync_blocked`); monitoring continues on both. With `PEER_ADOPT=on` a node deliberately takes over the partner's configuration.
- **Sync only between equal versions**: if major or minor versions differ, the configuration is not synced until both nodes are updated.
- **Signed responses**: the partner's responses are now bound by HMAC to request, status and content. A forged heartbeat reply can no longer assign devices to a phantom node and suppress their alert mails. `PEER_URL` with `http://` only with `PEER_ALLOW_HTTP=on`.
- **Ownership considers the partner's delivery**: if the partner reports notifications stuck for more than 10 min, this node delivers all alerts itself. The non-owner no longer uses up the hourly mail quota and tracks open alerts, so after a takeover it also reports when they end.
- Note: nodes on 1.48.x and 1.49.0 do not recognise each other (partner counts as down, both notify). Update both nodes promptly.

## [1.48.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.48.1) – 2026-12-12

Safe configuration files / Konfigurationsdateien abgesichert

- **Keine stillen Datenverluste mehr durch beschädigte Dateien**: Eine unlesbare `store.json`, `auth.json`, Tresor- oder Geheimnisdatei wurde bisher still durch leere Daten ersetzt und beim nächsten Speichern überschrieben. Jetzt bleibt eine Kopie als `<name>.defekt-<Zeit>` erhalten, der Fehler wird laut gemeldet (Log, App-Log „file.corrupt“) und, wo vorhanden, aus der Sicherung `<name>.bak` (letzte gut gelesene Fassung) wiederhergestellt.
- **Kein neues Konto admin/password bei beschädigter `auth.json`**: Ohne brauchbare Sicherung startet die App nicht, statt alle Benutzer, Gruppen und TOTP-Geheimnisse durch das Standardkonto zu ersetzen.
- **Team-Schlüssel wird nie ersetzt**: Ein beschädigter `vaults/_team.key` führt zu einer Fehlermeldung statt zu einem neuen Schlüssel, der alle Team-Zugangsdaten und Geräte-Geheimnisse unlesbar gemacht hätte; die Erstanlage ist auch bei gleichzeitigen Zugriffen eindeutig.
- **Atomares, dauerhaftes Schreiben** (tmp-Datei mit 0600 ab dem Anlegen, fsync, rename) für Verbindungen, Benutzer, Tresore, Geräte-Geheimnisse, SSH-/Host-/TLS-Schlüssel, bekannte RDP-Schlüssel, Archive und Log-Einstellungen. Eine beschädigte `rdp_known_hosts.json` lehnt RDP-Verbindungen ab, statt alle bekannten Schlüssel neu zu lernen.
- **No more silent data loss from damaged files**: an unreadable `store.json`, `auth.json`, vault or secrets file used to be replaced by empty data and overwritten on the next save. A copy is now kept as `<name>.defekt-<time>`, the error is reported (log, app log “file.corrupt”) and, where available, restored from the backup `<name>.bak` (last good copy).
- **No new admin/password account when `auth.json` is damaged**: without a usable backup the app does not start instead of replacing all users, groups and TOTP secrets with the default account.
- **The team key is never replaced**: a damaged `vaults/_team.key` now causes an error instead of a new key that would have made all team credentials and device secrets unreadable; creating it is unique even under concurrent access.
- **Atomic, durable writes** (temp file with 0600 from creation, fsync, rename) for connections, users, vaults, device secrets, SSH/host/TLS keys, known RDP keys, archives and log settings. A damaged `rdp_known_hosts.json` refuses RDP connections instead of re-learning all known keys.

## [1.48.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.48.0) – 2026-12-12

Device data in the main window / Gerätedaten im Hauptfenster

- **Geräteansicht im Hauptfenster**: Der Aktivitäts-Knopf beim Gerät im Seitenleisten-Reiter „Geräte“ (oder Strg+I) öffnet einen Tab im Hauptfenster mit Zustand und „seit wann“, den aktuellen Werten (letzte Prüfung, Prüfungen, Intervall, Fehler, Laufzeit, Schnittstellen, Systemdaten) und den Messwerten, Schwellen und Alarmen des Geräts. Knöpfe für Verbindung/Weboberfläche, „Jetzt abfragen“ (Admins) und „In Geräte & Überwachung öffnen“; Aktualisierung alle 30 s, solange der Tab sichtbar ist.
- **Auswertung der Verfügbarkeit**: Verfügbarkeit, Zahl der Ausfälle und Ausfallzeit für 24 h, 7, 30 und 90 Tage (farbig bewertet), längster Ausfall, MTTR und MTBF, 24-Stunden-Streifen in 15-Minuten-Blöcken, 30 Tage je Kalendertag und Liste der Ausfälle mit Beginn, Ende, Dauer und Ursache (ältere als die Rohwert-Frist stundengenau).
- Ein Klick auf ein Gerät verbindet weiterhin; nur Geräte ohne Verbindungsmöglichkeit öffnen per Klick die neue Ansicht statt des Fensters. Das Fenster Geräte & Überwachung und sein Reiter Discovery sind unverändert.
- Neue Endpunkte `GET /api/devices/{id}` und `GET /api/devices/{id}/availability` (alle Angemeldeten, für Nicht-Admins ohne Geheimnis-Kennzeichen). Hilfe (F1, de/en/fr), Anleitung 20 (de/en), Unit-Tests, API-DEV-17 und Browser-Test UI-16 ergänzt.
- **Device view in the main window**: the activity button next to a device in the sidebar “Devices” tab (or Ctrl+I) opens a tab in the main window with the state and “since when”, the current values (last check, checks, interval, error, uptime, interfaces, system data) and the device's measurements, thresholds and alerts. Buttons for connection/web interface, “Poll now” (admins) and “Open in Devices & monitoring”; refreshes every 30 s while the tab is visible.
- **Availability evaluation**: availability, number of outages and downtime for 24 h, 7, 30 and 90 days (colour-rated), longest outage, MTTR and MTBF, 24-hour strip in 15-minute blocks, 30 days per calendar day and a list of outages with start, end, duration and cause (older than the raw-value retention accurate to the hour).
- Clicking a device still connects; only devices without any connection option now open the new view instead of the window. The Devices & monitoring window and its Discovery tab are unchanged.
- New endpoints `GET /api/devices/{id}` and `GET /api/devices/{id}/availability` (every signed-in user, without secret flags for non-admins). Help (F1, de/en/fr), guide 20 (de/en), unit tests, API-DEV-17 and browser test UI-16 added.

## [1.47.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.47.0) – 2026-12-12

Devices window with discovery and availability dots / Geräte-Fenster mit Discovery und Verfügbarkeitspunkten

- **Discovery im Fenster Geräte & Überwachung**: Die Netzwerk-Discovery ist jetzt ein eigener Reiter „Discovery“ (Admins) im Fenster Geräte & Überwachung; der Radar-Knopf in der Kopfleiste entfällt. Übernommene Geräte erscheinen sofort im Reiter „Geräte“.
- **Nicht-modales Fenster**: Geräte & Überwachung öffnet als eigenes Fenster über dem Arbeitsbereich, die übrige App (Seitenleiste, Verbindungen, Terminals) bleibt bedienbar. Titelleiste ziehen verschiebt, Ränder und Ecken ändern die Größe, Knöpfe für Minimieren (Leiste unten links), Maximieren/Wiederherstellen (auch Doppelklick) und Schließen; Pfeiltasten auf der Titelleiste verschieben, Umschalt+Pfeil ändert die Größe. Position, Größe und Reiter bleiben gespeichert; der Status lädt sich alle 15 s nach.
- **Grüne Punkte zeigen die Verfügbarkeit**: Jedes Gerät wird geprüft – Geräte ohne SNMP, TCP-Port oder Hersteller-API jetzt spätestens jede Minute per TCP auf Erreichbarkeit (auch „Verbindung abgelehnt“ zählt als erreichbar), ohne Alarme oder E-Mails. Grün = erreichbar, rot = nicht erreichbar, grau = nicht geprüft, Ring = Prüfung veraltet; Tooltip mit Zeitpunkt und Art der Prüfung.
- Eingaben in Fenstern und Dialogen gehen nicht mehr an eine darunter offene RDP-/VNC-Sitzung. Hilfe (F1, de/en/fr), Doku und Browser-Test UI-15 ergänzt.
- **Discovery in the Devices & monitoring window**: network discovery is now a “Discovery” tab (admins) in the Devices & monitoring window; the radar button in the top bar is gone. Imported devices show up right away in the “Devices” tab.
- **Non-modal window**: Devices & monitoring opens as its own window above the workspace; the rest of the app (sidebar, connections, terminals) stays usable. Drag the title bar to move, edges and corners to resize, buttons to minimize (bar at the bottom left), maximize/restore (also double-click) and close; arrow keys on the title bar move it, Shift+arrow resizes. Position, size and tab are kept; the state reloads every 15 s.
- **Green dots show availability**: every device is checked – devices without SNMP, TCP port or vendor API are now probed over TCP for reachability at least every minute (a refused connection also counts as reachable), without alerts or e-mails. Green = reachable, red = not reachable, grey = not checked, ring = check outdated; tooltip with time and kind of the check.
- Keystrokes in windows and dialogs no longer reach an RDP/VNC session open underneath. Help (F1, de/en/fr), docs and browser test UI-15 updated.

## [1.46.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.46.0) – 2026-12-12

Device tree in the sidebar / Geräte-Baum in der Seitenleiste

- **Reiter „Geräte“ in der Seitenleiste**: Neben „Verbindungen“ zeigt ein zweiter Reiter den Gerätebaum aus Geräte & Überwachung (Status, AV-Standard-Symbole, Gruppierung nach Gruppe/Standard/Status/Hersteller, Alarmzähler am Reiter). Der Filter (/) gilt für den sichtbaren Reiter, der Baum lädt sich alle 30 s neu.
- Ein Klick auf ein Gerät öffnet seine gespeicherte Verbindung (gleiche Adresse, bevorzugtes Protokoll aus dem Reiter „Zugang“), sonst die Weboberfläche, sonst eine vorbelegte neue Verbindung, sonst die Gerätedetails. Schaltflächen beim Überfahren für Verbindung, Weboberfläche, neue Verbindung und Details; Enter verbindet, Strg+I zeigt Details. Das Gerät der aktiven Verbindung ist markiert.
- Baum-Darstellung wird zwischen Fenster und Seitenleiste geteilt; Hilfe (F1, de/en/fr) und Doku ergänzt.
- **“Devices” tab in the sidebar**: next to “Connections”, a second tab shows the device tree from Devices & monitoring (status, AV standard icons, grouping by group/standard/status/vendor, alert counter on the tab). The filter (/) applies to the visible tab; the tree reloads every 30 s.
- Clicking a device opens its saved connection (same address, preferred protocol from the “Access” tab), otherwise its web interface, otherwise a prefilled new connection, otherwise the device details. Hover buttons for connection, web interface, new connection and details; Enter connects, Ctrl+I shows details. The device of the active connection is highlighted.
- The tree rendering is shared between the window and the sidebar; help (F1, de/en/fr) and docs updated.

## [1.45.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.45.0) – 2026-12-11

Demo scenarios / Demo-Szenarien

- **Demo-Szenarien** (Geräte & Überwachung → Symbol „Demo-Szenarien“, Admins): neun fertige Beispiel-Installationen für Vorführungen und Schulungen – Leitstelle/Kontrollraum, TV-Sender, Konferenzbereich, Event-Arena, Hochschul-Campus, Museum, Kirche/Gemeindezentrum, Hotel & Kongresszentrum und Kreuzfahrtschiff (20–55 Geräte je Szenario, zusammen 350). Ein Klick legt Geräte, Verbindungsgruppen, Verbindungen, ggf. eigene Standards und ein Gruppen-Abfrageintervall an und erzeugt 1–31 Tage Verlauf mit Messwerten, Alarmen und Traps; „Entfernen“ bzw. „Alle Demo-Daten entfernen“ räumt alles wieder ab.
- Demo-Geräte werden nie über das Netz abgefragt, sondern simuliert: Tagesverlauf je Szenario (24/7, Rundfunk, Büro, Veranstaltungen …) und geplante Störungen (Temperatur, PTP-Abweichung, Hersteller-API, Ausfälle, Link-Verlust, PoE-Budget, Datenträger). Die Werte laufen durch die normale Alarm-Auswertung mit den eingestellten Schwellwerten, lösen aber nie E-Mails, Webhooks oder Syslog aus. Kennzeichen „Demo“ im Gerätekopf.
- Alle Namen und Adressen sind erfunden (Netze 10.201–10.209.0.0/16), keine Logos; Szenarien als JSON in `demo/scenarios` (Format in `demo/README.md`). Neue Anleitung 19 (de/en), Hilfe (F1, de/en/fr) ergänzt.
- Behoben: Verbindungsgruppen mit „&“ im Namen wurden in der Seitenleiste und in der Gruppenauswahl als „&amp;“ angezeigt.
- **Demo scenarios** (Devices & monitoring → “Demo scenarios” icon, admins): nine ready-made sample installations for demos and training – control room, TV broadcaster, conference centre, event arena, university campus, museum, house of worship, hotel & convention centre and cruise ship (20–55 devices each, 350 in total). One click creates devices, connection groups, connections, custom standards where needed and a group polling interval and generates 1–31 days of history with metrics, alerts and traps; “Remove” or “Remove all demo data” cleans everything up again.
- Demo devices are never contacted over the network but simulated: a daily pattern per scenario (24/7, broadcast, office, events …) and scheduled faults (temperature, PTP offset, vendor API, outages, lost links, PoE budget, disks). The values run through the normal alert evaluation with your thresholds but never trigger e-mails, webhooks or syslog. “Demo” badge in the device header.
- All names and addresses are fictitious (networks 10.201–10.209.0.0/16), no logos; scenarios are JSON files in `demo/scenarios` (format in `demo/README.md`). New guide 19 (de/en), help (F1, de/en/fr) updated.
- Fixed: connection groups with “&” in their name were shown as “&amp;” in the sidebar and the group selection.
## [1.44.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.44.0) – 2026-12-11

Automated test environment / Automatisierte Testumgebung

- **Automatisierte Testumgebung**: `test/run.sh` führt alle Teststufen aus: Rust-Unit-Tests (158), Integrations-/API-Tests gegen die laufende App (70 Test-IDs), Protokoll-Tests gegen echte Server in Docker-Containern (SSH, SFTP, Weiterleitungen, Telnet, VNC, RDP, SNMP v1/v2c/v3, Traps, Mail, Webhook, Syslog, SIEM, TFTP, Active-Active, OIDC; 42 IDs plus die SNMP-Interop-Tests gegen net-snmp), Simulator-Tests für Licht, Codecs/Steuerungen, eigene Standards und LAN+WLAN (20 IDs) sowie Browser-Tests mit Playwright (13 IDs, de/en/fr). Jede Testdatei startet ihre eigene App-Instanz mit leerem Datenverzeichnis.
- **Testdoku**: `docs/tests/README.md` (Stufen, Schnellstart, Voraussetzungen, Testgerüst, Ergebnisse, Fehlersuche, neuen Test hinzufügen, was nicht automatisiert ist), `docs/tests/testkatalog.md` (jede Test-ID mit Was/Ablauf/erwartetem Ergebnis), `docs/tests/unit-tests.md` (alle Unit-Tests, erzeugt). `test/run.sh docs` prüft, dass Code und Katalog zusammenpassen. Englische Kurzfassung: `docs/en/testing.md`.
- **CI**: neuer Workflow `.github/workflows/tests.yml` mit allen Stufen; Ergebnisse als JUnit-Artefakte.
- Keine Änderung am Verhalten der App.
- **Automated test environment**: `test/run.sh` runs every test stage: Rust unit tests (158), integration/API tests against the running app (70 test IDs), protocol tests against real servers in Docker containers (SSH, SFTP, forwarding, Telnet, VNC, RDP, SNMP v1/v2c/v3, traps, mail, webhook, syslog, SIEM, TFTP, active-active, OIDC; 42 IDs plus the SNMP interop tests against net-snmp), simulator tests for lighting, codecs/control systems, own standards and LAN+Wi-Fi (20 IDs) and browser tests with Playwright (13 IDs, de/en/fr). Every test file starts its own app instance with an empty data directory.
- **Test documentation**: `docs/tests/` (German) with overview, test catalogue for every ID and the unit-test list; `test/run.sh docs` checks that code and catalogue match. English summary: `docs/en/testing.md`.
- **CI**: new workflow `.github/workflows/tests.yml` running all stages, results uploaded as JUnit artifacts.
- No change to the app's behaviour.

## [1.43.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.43.0) – 2026-12-11

Find devices over Wi-Fi / Geräte über WLAN finden

- **Geräte über WLAN finden und verwalten**: Schnittstellen werden als LAN, WLAN oder virtuell erkannt (sysfs `wireless`/`phy80211`, sonst am Namen wie `wlan0`/`wlp2s0`) und in allen Auswahllisten (Discovery, Gerät, Verbindung) so gekennzeichnet. Neue Umgebungsvariable `NETIF_KINDS` (z. B. `eth1=wireless`) korrigiert die Erkennung.
- Discovery „automatisch“ durchsucht alle LAN- und WLAN-Netze gleichzeitig: Das Ziel enthält alle Subnetze, mehrere Ziele lassen sich mit Komma angeben (max. 1024 Adressen insgesamt). Bisher gingen mDNS-Anfragen und Multicast-Beitritte (mDNS, SAP, Q-SYS, sACN, AMX) ohne gewählte Schnittstelle nur über die Default-Route – Geräte im zweiten Netz (z. B. WLAN neben LAN) blieben für die AV-Erkennung unsichtbar. Jetzt wird jede LAN-/WLAN-Schnittstelle bedient.
- Für Ziele hinter WLAN gelten längere Wartezeiten (TCP 1,5 s statt 0,4 s, SNMP 1,6 s statt 0,8 s, Hersteller-APIs 1,5 s, passive Proben 5,5 s statt 3,5 s), damit Geräte im Energiesparmodus nicht durchrutschen.
- Jeder Treffer zeigt, über welche Schnittstelle er erreichbar ist (z. B. `wlan0 · WLAN`). Übernommene WLAN-Geräte werden wie LAN-Geräte überwacht und verwaltet.
- Hilfe (F1, de/en/fr) und Handbuch ergänzt (Abschnitt „Suche über WLAN“ mit Hinweisen zu Client-Isolation, Multicast über Access Points und `--network host`). Getestet mit simulierten LAN- und WLAN-Netzen (`scripts/doku-screenshots/wlan_sim.py`), nicht mit echter WLAN-Hardware; die längeren WLAN-Timeouts wurden nicht unter echter Funk-Latenz geprüft.
- Sicherheits-Updates der Abhängigkeiten: lettre 0.11.26 (SMTP-Befehls-/Header-Injektion u. a., RUSTSEC-2026-0665 bis -0669) und p521 0.14.1 (RUSTSEC-2026-0662).
- **Find and manage devices over Wi-Fi**: interfaces are recognised as LAN, Wi-Fi or virtual (sysfs `wireless`/`phy80211`, otherwise by names like `wlan0`/`wlp2s0`) and marked accordingly in every interface list (discovery, device, connection). New environment variable `NETIF_KINDS` (e.g. `eth1=wireless`) corrects the detection.
- Discovery “automatic” scans all LAN and Wi-Fi networks at once: the target contains all subnets, several targets can be separated by commas (max. 1024 addresses in total). Previously, without a selected interface, mDNS queries and multicast joins (mDNS, SAP, Q-SYS, sACN, AMX) only used the default route – devices in a second network (e.g. Wi-Fi next to LAN) were invisible to AV detection. Every LAN/Wi-Fi interface is now served.
- Targets behind Wi-Fi get longer timeouts (TCP 1.5 s instead of 0.4 s, SNMP 1.6 s instead of 0.8 s, vendor APIs 1.5 s, passive probes 5.5 s instead of 3.5 s) so devices in power-save mode are not missed.
- Each hit shows the interface it is reachable through (e.g. `wlan0 · Wi-Fi`). Added Wi-Fi devices are monitored and managed like LAN devices.
- Help (F1, de/en/fr) and manual updated (section “Scanning over Wi-Fi” with notes on client isolation, multicast over access points and `--network host`). Tested with simulated LAN and Wi-Fi networks (`scripts/doku-screenshots/wlan_sim.py`), not with real Wi-Fi hardware; the longer Wi-Fi timeouts were not tested under real radio latency.
- Dependency security updates: lettre 0.11.26 (SMTP command/header injection and more, RUSTSEC-2026-0665 to -0669) and p521 0.14.1 (RUSTSEC-2026-0662).

## [1.42.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.42.0) – 2026-12-07

Own AV standards / Eigene AV-Standards

- Admins legen eigene AV-Standards an (Stern-Symbol über dem Gerätebaum): Name, Beschreibung, Icon, Farbe, optional Gerätetyp für Alarm-Vorlagen und die Merkmale, an denen die Geräte im LAN zu erkennen sind – offene TCP-Ports, mDNS-/DNS-SD-Diensttypen, MAC-Präfixe, Stichwörter (Banner, sysDescr, mDNS-Name, Modell), SNMP-sysObjectID-Präfixe und HTTP(S)-Abfragen mit Kennung in der Antwort. Modus „ein Merkmal genügt“ oder „alle Merkmalsarten müssen zutreffen“.
- Erkennung in Discovery (neue Option „Eigene Standards erkennen“: zusätzliche Ports und HTTP-Abfragen), SNMP-Poller und Inventar; Anzeige mit Abzeichen, Beschreibung und Quelle in Geräten, Baum (eigener Ordner bei Gruppierung nach AV-Standard) und Discovery; manuell zuordnen/ausschließen wie eingebaute Standards. Schaltfläche „Testen“ prüft einen Entwurf gegen eine IP-Adresse. Speichern bewertet das Inventar neu; Löschen entfernt den Standard bei allen Geräten. Abgleich mit dem Partner-Controller (Active-Active).
- Sicherheit: keine regulären Ausdrücke (kein ReDoS), nur ASCII-Teiltexte mit Längengrenzen; Pfade ohne Leer-/Steuerzeichen; HTTP nur lesendes GET ohne Weiterleitungen und Proxy, Antwort max. 256 KiB; Grenzen für Anzahl Standards (32), zusätzliche Ports (16) und mDNS-Typen (16) sowie HTTP-Ziele pro Scan (256). Verwaltung nur Admins, Änderungen im Audit-Log.
- F1-Anleitung „Eigene AV-Standards anlegen“ (de/en/fr) und Handbuch-Anleitung 18. Getestet mit einem simulierten Gerät (`scripts/doku-screenshots/custom_sim.py`), nicht mit echter Hardware.
- Admins can create own AV standards (star icon above the device tree): name, description, icon, colour, optional device type for alert templates and the features by which the devices are recognised in the LAN – open TCP ports, mDNS/DNS-SD service types, MAC prefixes, keywords (banner, sysDescr, mDNS name, model), SNMP sysObjectID prefixes and HTTP(S) queries with a marker in the response. Mode “one feature is enough” or “all feature types must match”.
- Detection in the discovery (new option “Detect own standards”: extra ports and HTTP queries), the SNMP poller and the inventory; shown with badge, description and source in devices, tree (own folder when grouped by AV standard) and discovery; manual assign/exclude like built-in standards. A “Test” button checks a draft against one IP address. Saving re-evaluates the inventory; deleting removes the standard from all devices. Synced with the partner controller (active-active).
- Security: no regular expressions (no ReDoS), only ASCII substrings with length limits; paths without spaces/control characters; HTTP is a read-only GET without redirects or proxy, responses capped at 256 KiB; limits for the number of standards (32), extra ports (16), mDNS types (16) and HTTP targets per scan (256). Admin-only management, changes in the audit log.
- F1 guide “Create own AV standards” (de/en/fr) and manual guide 18. Tested with a simulated device (`scripts/doku-screenshots/custom_sim.py`), not with real hardware.

## [1.41.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.41.1) – 2026-12-07

Version and build date in the About tab / Version und Erstellungsdatum im Über-Tab

- Der Reiter **Über** in der Hilfe (F1) zeigt jetzt **Version** und **Erstellt am** (Datum und Uhrzeit des Builds, in Ortszeit und Sprache formatiert) als eigene Zeilen. Das Datum wird beim Kompilieren gesetzt (`build.rs`); ist `SOURCE_DATE_EPOCH` gesetzt, wird es für reproduzierbare Builds verwendet. Das bisher fest eingetragene Datum neben dem Autor entfällt. `/api/state` liefert zusätzlich `build_time` (UTC, ISO 8601). Texte in de/en/fr.
- The **About** tab in the help (F1) now shows **Version** and **Build date** (date and time of the build, formatted in local time and language) as separate rows. The date is set at compile time (`build.rs`); if `SOURCE_DATE_EPOCH` is set it is used for reproducible builds. The previously hard-coded date next to the author is gone. `/api/state` also returns `build_time` (UTC, ISO 8601). Texts in de/en/fr.

## [1.41.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.41.0) – 2026-12-07

Codecs and control systems: Crestron NVX, AMX SVSI, Matrox, Lightware / Codecs und Steuerungen

- Neue Hersteller-Plattformen mit eigenem neutralen Icon, Farbe und Beschreibung: Crestron (DM NVX, Steuerprozessoren), AMX SVSI (N-Series, NetLinx), Matrox (ConvertIP, Maevex, Monarch) und Lightware (UBEX, VINX, TPN/TPX, Taurus/MMX).
- Discovery-Option „Codecs und Steuerungen erkennen“ (standardmäßig an, nur lesend): Crestron-Autodiscovery (UDP 41794) und CIP-Ports, SVSI-`getStatus` (TCP 50002), AMX-Beacons (UDP 9131) und ICSP-Port 1319, Lightware LW3 (TCP 6107), Matrox über MAC-Hersteller/mDNS/NMOS. Ergebnis mit Modell, Rolle, Name und Firmware.
- Überwachung: Schalter „Hersteller-API abfragen“, Messgröße „Hersteller-API“, Lightware-CPU-Temperatur, Firmware-Wechsel im App-Log. Neuer Gerätetyp „Mediensteuerung“ mit Vorlage, Vorlage „Codec-API“; neue Vorlagen werden bei Updates einmalig ergänzt.
- Getestet nur mit simulierten Geräten (`scripts/doku-screenshots/platform_sim.py`), nicht mit echter Hardware.
- New manufacturer platforms with their own neutral icon, colour and description: Crestron (DM NVX, control processors), AMX SVSI (N-Series, NetLinx), Matrox (ConvertIP, Maevex, Monarch) and Lightware (UBEX, VINX, TPN/TPX, Taurus/MMX).
- Discovery option “Detect codecs and controllers” (on by default, read-only): Crestron autodiscovery (UDP 41794) and CIP ports, SVSI `getStatus` (TCP 50002), AMX beacons (UDP 9131) and ICSP port 1319, Lightware LW3 (TCP 6107), Matrox via MAC vendor/mDNS/NMOS. Results show model, role, name and firmware.
- Monitoring: switch “Query manufacturer API”, metric “Manufacturer API”, Lightware CPU temperature, firmware changes in the app log. New device type “Control system” with a template, template “Codec API”; new templates are added once on update.
- Tested only with simulated devices (`scripts/doku-screenshots/platform_sim.py`), not with real hardware.

## [1.40.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.40.3) – 2026-12-07

Log viewer: all buttons in one row / Logviewer: alle Schaltflächen in einer Reihe

- Im Logviewer stehen die Download-Schaltflächen **CSV** und **JSONL** jetzt in derselben Reihe wie Live, Aktualisieren und Filter zurücksetzen und sind genauso gestaltet. Die Filterfelder werden bei Platzmangel schmaler, statt die Schaltflächen in eine zweite Zeile zu schieben; erst auf sehr schmalen Fenstern (< 900 px) brechen die Filter um, die Schaltflächen bleiben zusammen. Tooltips in de/en/fr.
- In the log viewer the **CSV** and **JSONL** download buttons now sit in the same row as Live, Refresh and Reset filters and share their style. The filter fields get narrower when space is short instead of pushing buttons onto a second line; only on very narrow windows (< 900 px) do the filters wrap, with the buttons kept together. Tooltips in de/en/fr.
- serde_json 1.0.154 → 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650; cargo audit).

## [1.40.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.40.2) – 2026-12-07

No false task restarts after sleep or a paused VM / Keine falschen Task-Neustarts nach Ruhezustand oder pausierter VM

- War der ganze Prozess angehalten (Ruhezustand des Rechners, pausierte VM oder pausierter Container), hat die Selbstüberwachung danach Hintergrund-Tasks wie „notify“ oder „poller“ als hängend gemeldet und neu gestartet („kein Lebenszeichen seit 8226 s“). Sie erkennt eine solche Pause jetzt an ihrem eigenen verspäteten Prüftakt, setzt die Frist neu an und protokolliert einmal eine Warnung „Prozess war … s angehalten“ statt eines Fehlers. Echte Hänger werden weiterhin nach 5 min (notify) bzw. 60 s (poller) neu gestartet. Die letzte Pause steht in `/api/health` (`last_stall`).
- If the whole process was halted (computer asleep, paused VM or container), the self-monitoring then reported background tasks such as "notify" or "poller" as hung and restarted them ("no sign of life for 8226 s"). It now recognises such a pause by its own late check, restarts the deadline and logs a single warning "process was halted for … s" instead of an error. Real hangs are still restarted after 5 min (notify) or 60 s (poller). The last pause is shown in `/api/health` (`last_stall`).

## [1.40.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.40.1) – 2026-12-06

Admin guides for all environment variables / Admin-Anleitungen für alle Umgebungsvariablen

- Sechs neue bebilderte Anleitungen in der F1-Hilfe (de/en/fr) und in `docs/` (de/en): Umgebungsvariablen am Align Controller setzen (wo, Schreibweise, Wirkung prüfen), zweiten Align Controller koppeln (Active-Active mit `PEER_URL`, `PEER_KEY`, `PEER_TRAPS`, Reihenfolge, Fehlermeldungen), 24/7-Betrieb (Heartbeat, Uhrprüfung, Statusmail), Zugriff absichern (`WEB_ALLOW`, HTTPS, Zertifikat, Weiterleitungen), Firmware-Server und Trap-Empfang (Port-Zuordnungen), Speicher (Archivlaufwerk, Aufbewahrung, Größengrenzen, SIEM).
- `ALERT_RETENTION_DAYS` fehlte in der Variablenliste von `app.json` und ist jetzt enthalten.
- Six new illustrated guides in the F1 help (de/en/fr) and in `docs/` (de/en): setting environment variables on the Align Controller (where, value format, checking the effect), pairing a second Align Controller (active-active with `PEER_URL`, `PEER_KEY`, `PEER_TRAPS`, order, error messages), 24/7 operation (heartbeat, clock check, status mail), securing access (`WEB_ALLOW`, HTTPS, certificate, forwarding), firmware servers and trap reception (port mappings), storage (archive drive, retention, size limits, SIEM).
- `ALERT_RETENTION_DAYS` was missing from the variable list in `app.json` and is now included.

## [1.40.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.40.0) – 2026-12-06

Active-active redundancy with a second Align Controller / Active-Active-Redundanz mit einem zweiten Align Controller

- Zwei AV-Pilot-Instanzen auf zwei Align Controllern überwachen gleichzeitig (`PEER_URL`, `PEER_KEY`): gegenseitiger Heartbeat alle 30 s, Ausfall des Partners nach 90 s im Systemzustand und per Mail, geordnetes Beenden wird als Wartung gemeldet.
- Keine doppelten Benachrichtigungen: Jedes Gerät gehört über einen festen Hash genau einem Knoten; fällt der Partner aus, übernimmt der verbleibende sofort alle Geräte. Traps wahlweise lokal, an beide Knoten oder weitergereicht (`PEER_TRAPS`).
- Quittierungen werden an den Partner weitergegeben; Geräteliste, Einstellungen und Zugangsdaten werden automatisch abgeglichen (Zähler statt Uhr, Konflikte werden gemeldet). Signiert mit HMAC-SHA256, Konfiguration AES-256-GCM-verschlüsselt.
- Two AV Pilot instances on two Align Controllers monitor at the same time (`PEER_URL`, `PEER_KEY`): mutual heartbeat every 30 s, partner failure after 90 s shown in the system status and mailed, orderly shutdown reported as maintenance.
- No duplicate notifications: each device belongs to exactly one node by a fixed hash; if the partner fails, the remaining node takes over all devices at once. Traps local, to both nodes or relayed (`PEER_TRAPS`).
- Acknowledgements are passed on to the partner; device list, settings and credentials are synchronised automatically (counter instead of clock, conflicts are reported). Signed with HMAC-SHA256, configuration encrypted with AES-256-GCM.

## [1.39.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.39.0) – 2026-12-06

Reliable alert delivery with a second channel, database size limit / Zuverlässige Alarmzustellung mit zweitem Kanal, Größengrenze der Datenbank

- Alarm-, Trap- und Systemmeldungen gehen nicht mehr verloren, wenn Mailserver oder Netz gestört sind: Sie laufen über eine Warteschlange in der Monitoring-Datenbank und werden mit wachsendem Abstand bis zu 24 h (einstellbar) erneut zugestellt, auch über Neustarts hinweg. Verspätete Meldungen tragen den ursprünglichen Zeitpunkt.
- Zusätzliche Alarmkanäle: Webhook (Slack, Mattermost, Teams-Workflow, Rocket.Chat, ntfy, Gotify) und Syslog (UDP/TCP), wahlweise für Alarme, Traps und Systemzustand, mit Testknopf (Schwellwerte → Benachrichtigung).
- Größengrenze der Monitoring-Datenbank (`MONITORING_MAX_MB`, Standard 5 GB): darüber werden die ältesten Werte gelöscht; Anzeige in der Datenbank-Ansicht, Warnung im Systemzustand. Messwerte werden je Abfrage in einer Transaktion geschrieben.
- Alert, trap and system messages are no longer lost when the mail server or network is down: they go through a queue in the monitoring database and are retried with growing intervals for up to 24 h (configurable), also across restarts. Late messages carry the original time.
- Additional alert channels: webhook (Slack, Mattermost, Teams workflow, Rocket.Chat, ntfy, Gotify) and syslog (UDP/TCP), selectable for alerts, traps and system status, with a test button (Thresholds → Notification).
- Size limit for the monitoring database (`MONITORING_MAX_MB`, default 5 GB): above it the oldest values are deleted; shown in the database view, warning in the system status. Measurements are written in one transaction per poll.

## [1.38.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.38.0) – 2026-12-06

24/7 monitoring: device inventory in SQLite, self-monitoring, heartbeat / 24/7-Überwachung: Geräteliste in SQLite, Selbstüberwachung, Heartbeat

- Geräteliste, Gruppen, Schwellwerte und Einstellungen liegen jetzt in der SQLite-Datenbank `devices/inventory.db` statt in `devices.json`: transaktional, nur bei echten Änderungen geschrieben (spart bei vielen Geräten viele GB Schreiblast pro Tag), sicher gegen Absturz und Stromausfall. `devices.json` wird beim ersten Start einmalig übernommen und als `devices.json.migriert` aufbewahrt; eine unlesbare Datei wird nie mehr überschrieben.
- Selbstheilung: Geräteabfrage, Trap-Empfänger und Wartung laufen unter einem Supervisor und starten nach einem Absturz oder Hänger von selbst neu; ein einzelner Fehler legt nicht mehr alle Abfragen lahm. Trap-Port wird bei Fehlern alle 30 s neu gebunden, jede Geräteabfrage ist auf 120 s begrenzt.
- Health-Prüfung `/healthz` für den Docker-Healthcheck (Geräteabfrage, Trap-Empfänger, Datenbanken, Speicherplatz, Uhr, Tasks, Heartbeat), Systemzustand oben in der Datenbank-Ansicht, Selbst-Alarm per Mail mit Entwarnung.
- Externer Heartbeat (`HEARTBEAT_URL`, z. B. Healthchecks.io/Uptime Kuma) meldet auch einen Totalausfall von App oder Controller; optionale tägliche Statusmail (`HEARTBEAT_MAIL_HOUR`).
- Uhrprüfung gegen NTP (`CLOCK_NTP_SERVER`) bzw. Heartbeat-Gegenstelle, Erkennung von Zeitsprüngen; die DB-Wartung setzt bei falscher Uhr aus.
- Geordnetes Herunterfahren bei Update/Neustart (SIGTERM, `tini` im Image): App-Log und Datenbanken werden sauber abgeschlossen.
- Device list, groups, thresholds and settings now live in the SQLite database `devices/inventory.db` instead of `devices.json`: transactional, written only on real changes (saves many GB of writes per day with many devices), safe against crashes and power cuts. `devices.json` is imported once on first start and kept as `devices.json.migriert`; an unreadable file is never overwritten again.
- Self-healing: device polling, trap receiver and maintenance run under a supervisor and restart by themselves after a crash or hang; a single fault no longer stops all polling. The trap port is re-bound every 30 s on errors, every device poll is limited to 120 s.
- Health check `/healthz` for the Docker health check (polling, trap receiver, databases, disk space, clock, tasks, heartbeat), system status at the top of the database view, self-alert e-mails with clear mails.
- External heartbeat (`HEARTBEAT_URL`, e.g. Healthchecks.io/Uptime Kuma) also reports a complete outage of the app or the controller; optional daily status mail (`HEARTBEAT_MAIL_HOUR`).
- Clock check against NTP (`CLOCK_NTP_SERVER`) or the heartbeat endpoint, detection of clock jumps; database maintenance pauses while the clock is wrong.
- Orderly shutdown on update/restart (SIGTERM, `tini` in the image): app log and databases are closed cleanly.

## [1.37.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.37.0) – 2026-12-06

Lighting control standards: sACN, Art-Net, RDM/RDMnet, OSC, KiNET, MA-Net / Standards der Lichtsteuerung

- Neue AV-Standards für Theater, Bühne und Event, jeweils mit eigenem neutralen Icon, Farbe und Beschreibung: sACN (E1.31), Art-Net, RDM/RDMnet (E1.20/E1.33), OSC, KiNET und MA-Net.
- Discovery-Option „Lichtsteuerung erkennen“ (standardmäßig an): hört sACN mit (Universen 1–16 und Universe Discovery, Quellname und Universen) und sendet einen Art-Net-ArtPoll – nur in die gescannten Netze und nur über die gewählte Schnittstelle (geroutete Ziele per Unicast). Die ArtPollReply liefert Name, Port-Adressen, MAC und RDM-Fähigkeit; ArtPoll/ArtDmx von Pulten werden ebenfalls erkannt.
- RDMnet-Broker und OSC-Server (auch QLab) per DNS-SD, OSC über TCP 3032 (ETC Eos) und 53000 (QLab), MAC-Hersteller der Lichttechnik (u. a. MA Lighting, Color Kinetics, Artistic Licence, ETC, Robe, Martin), Stichwörter in SNMP/Namen.
- Neuer Gerätetyp „Licht“ mit Alarmvorlage (Antwortzeit, Paketfehler/-verwürfe, Temperatur); Lichtdaten in den Gerätestammdaten.
- Hilfe (F1) mit neuem bebilderten Schritt, Anleitung 4 und Referenz in `docs/` ergänzt.
- New AV standards for theatre, stage and events, each with its own neutral icon, colour and description: sACN (E1.31), Art-Net, RDM/RDMnet (E1.20/E1.33), OSC, KiNET and MA-Net.
- Discovery option “Detect lighting control” (on by default): listens to sACN (universes 1–16 and Universe Discovery, source name and universes) and sends one Art-Net ArtPoll – only into the scanned networks and only via the selected interface (routed targets by unicast). The ArtPollReply gives name, port addresses, MAC and RDM capability; ArtPoll/ArtDmx from consoles are recognised too.
- RDMnet brokers and OSC servers (including QLab) via DNS-SD, OSC over TCP 3032 (ETC Eos) and 53000 (QLab), lighting MAC vendors (e.g. MA Lighting, Color Kinetics, Artistic Licence, ETC, Robe, Martin), keywords in SNMP/names.
- New device type “Lighting” with an alert template (response time, packet errors/discards, temperature); lighting data in the device's general data.
- Help (F1) with a new illustrated step, guide 4 and reference in `docs/` updated.

## [1.36.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.36.0) – 2026-12-06

Thresholds and alerts for SNMP values, configurable polling intervals / Schwellwerte und Alarme für SNMP-Messwerte, einstellbare Abfrageintervalle

- Neue Messwerte per SNMP: CPU-Last, Arbeitsspeicher, Datenträger/Flash, Temperaturen, Lüfter, Netzteile, Auslastung/Bandbreite je Schnittstelle, Fehler, verworfene Pakete, Multicast, Link verloren, PoE-Budget und PoE-Fehler, IGMP-Querier und -Gruppen, PTP-Abweichung und PTP-Portfehler, Antwortzeit, Neustart (HOST-RESOURCES, UCD-SNMP, ENTITY-SENSOR, LM-SENSORS, IF-MIB, POWER-ETHERNET, IGMP-STD, PTPBASE, NETGEAR BOXSERVICES, CISCO-ENVMON/-PROCESS). Abfrage per GETBULK.
- Schwellen für Warnung und Kritisch mit Hysterese und Bestätigung über mehrere Abfragen; Geltungsbereich alle Geräte, Gerätetyp, AV-Standard, Gruppe oder Gerät (spezifischste Regel gewinnt), Instanzfilter, eigene OIDs mit Zahl- oder Textvergleich.
- Vorlagen je Gerätetyp (AV-Switch, Audio, Video, DSP/Steuerung, Server, Basis) mit bewährten Schwellen; Gerätetyp automatisch erkannt oder manuell.
- Abfrageintervall global, je Gruppe oder je Gerät (15 s bis 24 h); Wartungsmodus je Gerät.
- Alarme in der App (Alarmliste mit Quittierung und Verlauf, Zähler am Geräte-Symbol, Hinweis bei neuen kritischen Alarmen), Messwerte mit 24-h-Verlauf im Reiter Überwachung, Alarm-E-Mails als Sammelmail je Gerät mit Drosselung und Entwarnung, Einträge im Logging. Konfiguration nur für Admins.
- Neue Tabellen in der Monitoring-Datenbank, `ALERT_RETENTION_DAYS` (Standard 365). Hilfe (F1) mit neuer bebilderter Anleitung, Anleitung 11 in `docs/`.
- New SNMP measurements: CPU load, memory, storage/flash, temperatures, fans, power supplies, utilisation/bandwidth per interface, errors, discards, multicast, link lost, PoE budget and PoE faults, IGMP querier and groups, PTP offset and PTP port faults, response time, reboot (HOST-RESOURCES, UCD-SNMP, ENTITY-SENSOR, LM-SENSORS, IF-MIB, POWER-ETHERNET, IGMP-STD, PTPBASE, NETGEAR BOXSERVICES, CISCO-ENVMON/-PROCESS). Polled with GETBULK.
- Warning and critical thresholds with hysteresis and confirmation over several polls; scope all devices, device type, AV standard, group or device (most specific rule wins), instance filter, own OIDs with numeric or text comparison.
- Templates per device type (AV switch, audio, video, DSP/control, server, base) with proven thresholds; device type detected automatically or set manually.
- Polling interval globally, per group or per device (15 s to 24 h); maintenance mode per device.
- Alerts in the app (alert list with acknowledgement and history, badge on the devices icon, notice on new critical alerts), measured values with 24 h trend in the Monitoring tab, alert e-mails as one digest per device with throttling and clear mails, entries in Logging. Configuration is admin-only.
- New tables in the monitoring database, `ALERT_RETENTION_DAYS` (default 365). Help (F1) with a new illustrated guide, guide 11 in `docs/`.

## [1.35.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.35.0) – 2026-12-06

Logging of all app activities with log viewer and archive / Logging aller Aktivitäten mit Logviewer und Archiv

- Neues Symbol „Logging“ in der oberen Leiste (nur Admins): Logviewer für alle Aktivitäten der App – Anmeldungen, Sitzungen (Start, Ende mit Dauer, Verbindungsfehler), Änderungen an Verbindungen, Geräten, Benutzern und Einstellungen, Gerätestatus (erreichbar/nicht erreichbar), SNMP-Traps, Firmware, Netzwerksuche, Wartung sowie Warnungen/Fehler des Systems. Alle Audit-Ereignisse erscheinen auch hier; das Audit-Log bleibt unverändert.
- Filter nach Zeitraum, Mindest-Level, Kategorie, Ereignistyp, Benutzer und Text; Klick auf Level, Kategorie, Ereignis oder Benutzer zeigt nur gleichartige Einträge; Filter-Chips, Kategorie-Verteilung, Live-Ansicht (5 s), CSV-/JSONL-Export.
- Aufbewahrung höchstens 30 Tage oder 1 GB (was zuerst erreicht ist), in der Oberfläche verringerbar. Alte Log-Dateien lassen sich gzip-komprimiert auf externe Speicher (USB-Laufwerk, zusätzliche SSD im Align Controller) archivieren – manuell oder automatisch vor dem Löschen; Archive im Viewer öffnen, herunterladen, löschen. Ziele = eingebundene Volumes aus `LOG_ARCHIVE_DIRS` (Standard `/archive`, optionales Volume in `app.json`).
- Datenschutz: keine Passwörter/Communities/Schlüssel im Log; Pseudonymisierung beim Löschen eines Benutzers; Log-Einträge im Datenexport. Hilfe (F1) mit neuer bebilderter Anleitung und Abschnitt „Logging“, Anleitung 10 in `docs/`.
- New "Logging" icon in the top bar (admins only): log viewer for all app activities – sign-ins, sessions (start, end with duration, connection errors), changes to connections, devices, users and settings, device status, SNMP traps, firmware, network scans, maintenance and system warnings/errors. All audit events appear here too; the audit log is unchanged.
- Filter by time range, minimum level, category, event type, user and text; clicking a level, category, event or user shows only entries of the same kind; filter chips, category distribution, live view (5 s), CSV/JSONL export.
- Retention at most 30 days or 1 GB (whichever comes first), can be lowered in the UI. Old log files can be archived gzip-compressed to external storage (USB drive, additional SSD in the Align Controller) – manually or automatically before deletion; open archives in the viewer, download or delete them. Targets = mounted volumes from `LOG_ARCHIVE_DIRS` (default `/archive`, optional volume in `app.json`).
- Privacy: no passwords/communities/keys in the log; pseudonymisation when a user is deleted; log entries in the data export. Help (F1) with a new illustrated guide and a "Logging" section, guide 10 in `docs/`.

## [1.34.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.34.0) – 2026-12-06

Trap settings moved into the Traps view / Trap-Einstellungen in die Trap-Ansicht verlegt

- Das Einstellungs-Symbol über dem Gerätebaum ist entfallen. Die Trap-Einstellungen öffnen Admins jetzt in der Trap-Ansicht über **Einstellungen**; **Zurück zu den Traps** führt zur Liste.
- Die Trap-Einstellungen enthalten nur noch, was für SNMP-Traps nötig ist: Empfang (globale Trap-Community, nicht verifizierte Traps speichern, Anzeige von Port und Aufbewahrungsdauer, aufklappbare Geräte-Anleitung) und E-Mail-Benachrichtigung (aktiv, Empfänger, Filter, Drosselung, Geräteauswahl, Test-Mail).
- Die Verbindung zum Mailserver (SMTP-Server, Port, Verschlüsselung, Absender, Benutzer, Passwort, Zertifikatsprüfung) ist eine allgemeine Einstellung und liegt jetzt unter **Sicherheit → E-Mail-Server (SMTP)**, mit eigener Test-Mail (optional an einen eigenen Test-Empfänger). Bestehende Einstellungen bleiben erhalten. Neue API `GET/PUT /api/mail/smtp`, `POST /api/mail/test`.
- Hilfe (F1), Anleitungen (de/en) und Bildschirmfotos angepasst.
- The settings icon above the device tree is gone. Admins now open the trap settings from the Traps view via **Settings**; **Back to traps** returns to the list.
- The trap settings now only contain what SNMP traps need: reception (global trap community, store unverified traps, receiver port and retention shown, collapsible device how-to) and e-mail notification (enabled, recipients, filters, throttling, device selection, test mail).
- The mail server connection (SMTP server, port, encryption, sender, user, password, certificate check) is a general setting and now lives under **Security → E-mail server (SMTP)**, with its own test mail (optionally to a separate test recipient). Existing settings are kept. New API `GET/PUT /api/mail/smtp`, `POST /api/mail/test`.
- Help (F1), guides (de/en) and screenshots updated.

## [1.33.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.33.3) – 2026-12-06

Illustrated in-app help, English guides / Bebilderte Hilfe in der App, englische Anleitungen

- Hilfe (F1) überarbeitet: neuer erster Reiter „Anleitungen“ mit einer Ablaufgrafik (Discovery → Gerät → Überwachung → Traps → Wartung) und neun bebilderten Schritt-für-Schritt-Anleitungen zu Konfiguration und Wartung. Bildschirmfotos mit nummerierten Markierungen in der jeweiligen Oberflächensprache (de/en/fr), Vergrößern per Klick, Vor/Zurück zwischen den Anleitungen. Der bisherige Handbuch-Reiter heißt jetzt „Nachschlagen“ und hat ein Inhaltsverzeichnis.
- Englische Anleitungen mit englischen Bildern unter `docs/en/guides`; englisches README überarbeitet (englische Bilder, Verweis auf die Anleitungen und die eingebaute Hilfe).
- In-app help (F1) reworked: new first tab "Guides" with a workflow graphic (discovery → device → monitoring → traps → maintenance) and nine illustrated step-by-step guides for configuration and maintenance. Screenshots with numbered markers in the current UI language (de/en/fr), click to enlarge, previous/next between guides. The former manual tab is now called "Reference" and has a table of contents.
- English guides with English screenshots in `docs/en/guides`; English README reworked (English images, links to the guides and the in-app help).

## [1.33.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.33.2) – 2026-12-06

New documentation with illustrated guides / Neue Dokumentation mit Bildanleitungen

- Neues Handbuch unter `docs/`: neun Schritt-für-Schritt-Anleitungen mit Bildschirmfotos und nummerierten Markierungen (erste Anmeldung, Verbindung anlegen, Gerät anlegen und Gerätebaum, Discovery mit SNMP, Überwachung einrichten, Traps und E-Mail, Datenbank-Wartung, Benutzer und Rollen, Passwort ändern). README (de/en) neu gegliedert; Nachschlage-Teile (Konfiguration, SNMP-Details, Sicherheit, Fehlerbehebung, Entwicklung) liegen jetzt in `docs/referenz` bzw. `docs/en`. Skripte zum Neuerzeugen der Bilder in `scripts/doku-screenshots`.
- Behoben: Unter Sicherheit → Benutzer & Gruppen erschien nur der erste Benutzer (JavaScript-Fehler `socksRow is not defined`).
- Behoben: Das Feld „Weboberfläche (URL)“ im Geräte-Reiter Zugang war nicht wie die übrigen Eingabefelder gestaltet.
- New manual in `docs/`: nine step-by-step guides (German) with screenshots and numbered markers (first sign-in, connections, adding devices and the device tree, discovery with SNMP, monitoring, traps and e-mail, database maintenance, users and roles, password change). README (de/en) restructured; reference parts (configuration, SNMP details, security, troubleshooting, development) moved to `docs/referenz` and `docs/en`. Scripts to regenerate the screenshots in `scripts/doku-screenshots`.
- Fixed: Security → Users & groups only listed the first user (JavaScript error `socksRow is not defined`).
- Fixed: the "Web interface (URL)" field in the device Access tab was not styled like the other inputs.

## [1.33.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.33.1) – 2026-12-06

New software description / Neue Softwarebeschreibung

- Neue Beschreibung „AV-Geräte Verbindungsmanager und Überwachung für den NETGEAR Align Controller“ in App-Kopfzeile, Über-Tab, App-Manifest (app.json), Docker-Image, Cargo.toml und README.
- New description "AV device connection manager and monitoring for the NETGEAR Align Controller" in the app header, About tab, app manifest (app.json), Docker image, Cargo.toml and README.

## [1.33.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.33.0) – 2026-12-05

E-mail on SNMP traps / E-Mail bei SNMP-Traps

- Trap-Empfänger-Einstellungen (nur Admins): E-Mail-Benachrichtigung bei eingehenden Traps mit SMTP-Server, Port, STARTTLS/TLS, Absender, Benutzer/Passwort (verschlüsselt), bis zu 10 Empfängern, Filtern (nur verifizierte, Geräte, Trap-Name/OID) und Drosselung (pro Gerät und Trap, Höchstzahl pro Stunde). Test-Mail, Anzeige von letztem Versand/Fehler, Audit-Log. Nicht-Admins sehen nur die Empfänger.
- Behoben: In der Trap-Ansicht stand für Nicht-Admins fälschlich „Trap-Empfänger läuft nicht“.
- Trap receiver settings (admins only): e-mail notification on incoming traps with SMTP server, port, STARTTLS/TLS, sender, user/password (encrypted), up to 10 recipients, filters (verified only, devices, trap name/OID) and throttling (per device and trap, maximum per hour). Test mail, last delivery/error shown, audit log. Non-admins only see the recipients.
- Fixed: the trap view wrongly said "trap receiver not running" for non-admins.

## [1.32.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.32.0) – 2026-12-05

Device management read-only for non-admins / Geräteverwaltung für Nicht-Admins nur lesbar

- Geräte & Überwachung ist jetzt für alle angemeldeten Benutzer erreichbar: Nicht-Admins sehen Baum, Status, Verlauf und Traps nur lesend. Ändern, Anlegen, Löschen, Abfragen, Trap-Einstellungen und Datenbank-Wartung bleiben Admins vorbehalten; der Server setzt das durch und liefert Nicht-Admins keine Hinweise auf Zugangsdaten (kein SNMP-Tab, keine SNMPv3-/Login-Benutzer).
- Das Datenbank-Symbol ist gelb (hell/dunkel) und nur für Admins sichtbar.
- Device management is now available to all signed-in users: non-admins see the tree, status, history and traps read-only. Editing, adding, deleting, polling, trap settings and database maintenance stay admin-only; enforced on the server, which sends non-admins no credential details (no SNMP tab, no SNMPv3/login users).
- The database icon is yellow (light/dark) and shown to admins only.

## [1.31.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.31.0) – 2026-12-05

Monitoring database (SQLite) / Monitoring-Datenbank (SQLite)

- Alle periodisch erfassten Daten (Geräteabfragen, SNMP-Traps) liegen in der eingebetteten SQLite-Datenbank `data/monitoring.db` (WAL). Stündliche Verdichtung Rohwerte → Stundenwerte, Aufbewahrung per `MONITORING_RAW_DAYS` (7), `MONITORING_RETENTION_DAYS` (365), `TRAP_RETENTION_DAYS` (wie Audit, 90). Altes `traps.jsonl` wird übernommen.
- Tab Überwachung: Verlauf mit Verfügbarkeit, Ausfällen und Antwortzeit (24 h bis 90 Tage); letzter Status bleibt über Neustarts erhalten.
- Neuer Bereich „Datenbank“ in der Geräteverwaltung: Größe, Belegung, Zeilen je Tabelle, ältester/neuester Eintrag, Datenträger, Aufbewahrung; Wartung jetzt, Integritätsprüfung, Komprimieren (VACUUM), Verlauf löschen.
- All periodically collected data (device polls, SNMP traps) is stored in the embedded SQLite database `data/monitoring.db` (WAL). Hourly aggregation raw → hourly values, retention via `MONITORING_RAW_DAYS` (7), `MONITORING_RETENTION_DAYS` (365), `TRAP_RETENTION_DAYS` (like audit, 90). An old `traps.jsonl` is imported.
- Monitoring tab: history with availability, failures and response time (24 h to 90 days); last state survives restarts.
- New "Database" view in device management: size, usage, rows per table, oldest/newest entry, disk, retention; maintain now, integrity check, compact (VACUUM), delete history.

## [1.30.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.30.3) – 2026-12-05

SSH config import removed / SSH-Config-Import entfernt

- Menüpunkt „SSH-Config importieren“ (Pfeil-Symbol in der oberen Leiste) samt Dialog, Übersetzungen (de/en/fr), Anleitungstexten und dem Endpunkt `POST /api/import/ssh-config` entfernt. Export/Import über „Export & Archiv“ bleibt unverändert.
- Removed the "Import SSH config" toolbar item (arrow icon) with its dialog, translations (de/en/fr), manual texts and the `POST /api/import/ssh-config` endpoint. Export/import via "Export & archive" is unchanged.

## [1.30.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.30.2) – 2026-12-05

Show password when changing it / Passwort beim Wechsel anzeigen

- Passwortwechsel (erzwungener Wechsel beim ersten Login und „Sicherheit → Mein Konto“): Augen-Symbol an allen drei Feldern blendet das Passwort im Klartext ein/aus, Standard ist verdeckt, Tooltip in de/en/fr. Nach dem Speichern bzw. erneuten Öffnen wird wieder verdeckt.
- Password change (forced change on first login and "Security → My account"): eye icon on all three fields shows/hides the password in plain text, hidden by default, tooltip in de/en/fr. Fields are masked again after saving or reopening.

## [1.30.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.30.1) – 2026-12-05

SDVoE as AV standard / SDVoE als AV-Standard

- Neuer Standard SDVoE mit eigenem Icon (vernetzte Endpunkte), Farbe und Beschreibung (de/en/fr)
- Erkennung über den Port des SDVoE-API-Servers (TCP 6970, jetzt in den Standard-Ports der Discovery) und Text „SDVoE“/„BlueRiver“/„AptoVision“ in SNMP, Bannern oder mDNS-Namen
- New standard SDVoE with its own icon, colour and description; detected via the SDVoE API server port (TCP 6970, now in the default discovery ports) and the text "SDVoE"/"BlueRiver"/"AptoVision"

## [1.30.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.30.0) – 2026-12-05

Renamed to AV Pilot / Umbenennung in AV Pilot

- Die App heißt jetzt überall **AV Pilot**: Oberfläche, de/en/fr, README, `app.json`, Docker-Image und Programm `av-pilot`, Container-User `avpilot`, Repo `Traxpoint/av-pilot`, Exportformate `avpilot-export`/`avpilot-enc-v1`, Umgebungsvariable `AVPILOT_TOKEN`, SIEM-App-Name, TOTP-Aussteller. Verweise auf das frühere Vorbild entfernt.
- Alte Exporte/Archive (`sshpilot-*`), `SSHPILOT_TOKEN` und Browser-Einstellungen werden weiter übernommen. Umstieg siehe README („Umstieg von SSH Pilot Web“).
- The app is now called **AV Pilot** everywhere: UI, de/en/fr, README, `app.json`, Docker image and binary `av-pilot`, container user `avpilot`, repo `Traxpoint/av-pilot`, export formats `avpilot-export`/`avpilot-enc-v1`, environment variable `AVPILOT_TOKEN`, SIEM app name, TOTP issuer. References to the former inspiration removed.
- Old exports/archives (`sshpilot-*`), `SSHPILOT_TOKEN` and browser settings are still accepted. Migration: see README ("Migrating from SSH Pilot Web").

## [1.29.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.29.1) – 2026-12-04

IPMX as AV standard / IPMX als AV-Standard

- Neuer Standard IPMX mit eigenem Icon und Beschreibung (de/en/fr)
- Erkennung über die NMOS-IS-04-Node-API (Port aus mDNS, Capabilities `transport:hkep`/`transport:privacy`/`usb_class`, Transport `usb`), SDP `a=hkep`/`a=privacy` und Text „IPMX“

## [1.29.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.29.0) – 2026-12-04

SNMP, AV standards & device tree / SNMP, AV-Standards & Geräte-Baum

- Discovery: optional SNMP v1/v2c/v3 (Auth MD5/SHA-1/SHA-2, Priv DES/AES-128) und AV-Proben (mDNS/DNS-SD, SAP/SDP, Q-SYS QDP), Ergebnisse pro Host
- AV-Standards mit eigenen Icons und Beschreibung: NDI, Dante, AES67, RAVENNA, SMPTE ST 2110, NMOS, AVB/Milan, Q-SYS, AirPlay (Erkennungsquelle sichtbar, manuell anpassbar)
- Neu „Geräte & Überwachung“: Inventar im Baum (Gruppen, Standard, Status, Hersteller), verschlüsselte SNMP-/Login-Zugangsdaten, SNMP-Polling, TCP-Prüfung
- SNMP-Trap-Empfänger (udp/1162, v1/v2c/v3, Informs), standardmäßig nur verifizierte Traps, Ratenbegrenzung

## [1.28.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.28.0) – 2026-12-03

Security hardening / Sicherheits-Härtung

- SSH-Schlüssel nur noch für ihren Besitzer nutzbar (Admins: alle), auch beim Jump-Host
- Verbindungen ohne Besitzer werden beim Start/Import in den Team-Tresor migriert
- VNC: Framebuffer und Update-Rechtecke werden geprüft (max. 8192×8192)
- Downloads über Einmal-Tickets, kein `?token=` mehr in URLs
- TFTP: max. 32 gleichzeitige Übertragungen (4 pro IP), blockweises Lesen

## [1.27.9](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.9) – 2026-12-03

Security hardening / Sicherheits-Härtung

- OIDC-Konten an Aussteller + Subject (`iss`/`sub`) gebunden, keine Übernahme lokaler Konten
- LDAP reaktiviert gesperrte Benutzer nicht mehr
- SFTP-Server: Login-Bremse, kein Login mit ausstehendem Passwortwechsel (Standard-`admin`) oder mit 2FA, nur eigene Schlüssel, Firmware nach Gruppenrechten

## [1.27.8](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.8) – 2026-12-03

Security hardening / Sicherheits-Härtung

- Proxy-Header (`X-Forwarded-For`) nur noch von `TRUSTED_PROXIES`
- Body-Limit 1 MB (Uploads 512 MB nur angemeldet)
- Audit-Log und SIEM-Export gegen überlange/manipulierte Eingaben abgesichert

## [1.27.7](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.7) – 2026-12-03

Discovery per interface / Discovery pro Schnittstelle

## [1.27.6](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.6) – 2026-12-02

RDP repariert

## [1.27.5](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.5) – 2026-12-02

Zentrierte obere Leiste

## [1.27.4](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.4) – 2026-12-02

SFTP-Server: russh-Update

## [1.27.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.3) – 2026-12-02

Port-Weiterleitung und RDP abgesichert

## [1.27.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.2) – 2026-12-02

Sicherheitsfixes (LDAP, Import)

## [1.27.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.1) – 2026-12-02

Dokumentation überarbeitet

## [1.27.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.27.0) – 2026-12-02

Lucide-Icons

## [1.26.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.26.1) – 2026-12-02

HTTP→HTTPS-Umleitung

## [1.26.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.26.0) – 2026-12-02

Download-Adressen im Firmware-Dialog, Cache-Header

## [1.25.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.25.1) – 2026-12-02

Hotfix: Login-Seite rendert wieder

## [1.25.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.25.0) – 2026-12-02

Multi-LAN-Support

## [1.24.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.24.0) – 2026-12-02

SIEM (Wazuh), Dependabot/SBOM, IP-Allowlist

## [1.23.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.23.0) – 2026-12-02

DSGVO/NIS2-Compliance

## [1.22.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.22.3) – 2026-12-02

Dateinamen mit Klammern/Leerzeichen; Abmelden-Button rot

## [1.22.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.22.2) – 2026-12-02

Tooltips für alle Buttons der Hauptansicht

## [1.22.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.22.1) – 2026-12-02

UI: Helligkeits-Auswahl rechts, kompakte Topbar

## [1.22.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.22.0) – 2026-12-02

SFTP-Server für Firmware-Distribution

## [1.21.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.21.0) – 2026-12-02

TFTP-Server für Firmware-Distribution

## [1.20.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.20.0) – 2026-12-02

Firmware-Repository

## [1.19.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.19.0) – 2026-12-02

Multi-Exec auf Gerätegruppen

## [1.18.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.18.0) – 2026-12-02

Terminal-Suche & Scrollback-Export

## [1.17.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.17.0) – 2026-12-02

OIDC / Single Sign-On

## [1.16.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.16.0) – 2026-12-02

Netzwerk-Discovery

## [1.15.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.15.0) – 2026-12-01

Bastion / ProxyJump

## [1.14.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.14.0) – 2026-12-01

Team-Credentials: nutzen ohne Einsicht

## [1.13.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.13.0) – 2026-12-01

Befehls-Snippets, Post-Login-Befehle, Terminal-Broadcast

## [1.12.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.12.0) – 2026-12-01

Audit-Log: Logins, Sitzungen und Änderungen nachvollziehbar

## [1.11.3](https://github.com/Traxpoint/av-pilot/releases/tag/v1.11.3) – 2026-12-01

OsRng-Nonces/Salze, Import-Body-Limits

## [1.11.2](https://github.com/Traxpoint/av-pilot/releases/tag/v1.11.2) – 2026-12-01

Security-Härtung: WS-Einmal-Tickets, Security-Header, IP-Login-Bremse

## [1.11.1](https://github.com/Traxpoint/av-pilot/releases/tag/v1.11.1) – 2026-12-01

Security: Mehrbenutzer-Isolation (Export, Archive, SSH-Schlüssel)

## [1.11.0](https://github.com/Traxpoint/av-pilot/releases/tag/v1.11.0) – 2026-12-01

Erzwungener Passwortwechsel, Über-Tab, TLS-Healthcheck

## 1.10.0 – 2026-12-01

Telnet-Unterstützung, WebSocket-Vault-Fix, Dropbear-Verifikation

## 1.9.4 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version

## 1.9.3 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version

## 1.9.2 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version

## 1.9.1 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version

## 1.9.0 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version

## 1.7.0 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version

## 1.6.0 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version

## 1.5.1 – 2026-11-29

Frühe Entwicklungsversion (ohne Release-Notes) / early development version
