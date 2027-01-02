# Rust-Unit-Tests (Stufe `unit`)

> Diese Datei wird erzeugt: `node test/tools/catalog.mjs --write-unit`. Nicht von Hand ändern.
> `test/run.sh docs` meldet einen Fehler, sobald sie nicht mehr zum Code passt.

Die Unit-Tests stehen direkt im Quelltext (`#[cfg(test)] mod tests` am Ende jedes Moduls in `src/`).
Sie laufen ohne Netz und ohne externe Dienste mit `cargo test --locked` (Stufe `unit`).
Der Testname beschreibt das geprüfte Verhalten; den genauen Ablauf zeigt der Test im jeweiligen Modul.

**Anzahl:** 388 Tests, davon 2 Interop-Tests, die nur mit einem net-snmp-Agenten laufen (Stufe `proto`).

| Modul | Bereich | Tests |
|---|---|---|
| [`alerts`](#alerts) | Schwellwert-Regeln, Vorlagen je Gerätetyp, Hysterese/Entprellung, Intervalle | 10 |
| [`api`](#api) | API-Hilfen: Eingabeprüfung, Rechte, Import-IDs, Client-IP, Weiterleitungsregeln | 11 |
| [`appcfg`](#appcfg) |  | 8 |
| [`apphub`](#apphub) |  | 8 |
| [`applog`](#applog) | App-Log: Rotation, Filter, Grenzen, Archiv, Pseudonymisierung | 5 |
| [`audit`](#audit) | Audit-Log: Rotation, Aufbewahrung, Pseudonymisierung | 5 |
| [`auth`](#auth) | Anmeldung, Passwort-Hashing, TOTP, Sitzungen, Login-Bremse, Gruppenrechte | 34 |
| [`av`](#av) | AV-/Licht-Erkennung aus mDNS, SAP/SDP, QDP, Ports, OUI, sysDescr, sACN/Art-Net | 14 |
| [`avmore`](#avmore) | Weitere Standards: PTP, PSN, ONVIF, SSDP/UPnP, KNX, PJLink, VISCA, Ember+, LLDP | 14 |
| [`avvar`](#avvar) |  | 6 |
| [`backup`](#backup) |  | 13 |
| [`ca`](#ca) |  | 8 |
| [`crypto_tests`](#cryptotests) | TLS-Krypto-Provider (main.rs) | 1 |
| [`customstd`](#customstd) | Eigene AV-Standards: Prüfung, Grenzen, Merkmalsabgleich | 6 |
| [`demo`](#demo) |  | 8 |
| [`desktop`](#desktop) | Remote-Desktop-Kachelprotokoll, Eingaben, Dirty-Regionen | 4 |
| [`devapi`](#devapi) |  | 7 |
| [`devices`](#devices) | Geräte-Inventar, Eingaben, Rechte für Betrachter, Trap-Verarbeitung | 16 |
| [`discovery`](#discovery) | Discovery: Ziel-Parser, Grenzen, Schnittstellenprüfung | 6 |
| [`forward`](#forward) | Port-Weiterleitungen: CIDR-Listen, Bind-Regeln, SOCKS5 | 8 |
| [`fsutil`](#fsutil) |  | 4 |
| [`fwjobs`](#fwjobs) |  | 5 |
| [`fwsvc`](#fwsvc) |  | 7 |
| [`health`](#health) | Selbstüberwachung: Prüfungen, Herzschlag, Uhr, Pausen-Erkennung | 7 |
| [`healthcheck`](#healthcheck) | Docker-Healthcheck (Unterbefehl av-pilot healthcheck) | 1 |
| [`hostkeys`](#hostkeys) | Host-Key-Speicher (TOFU) | 4 |
| [`https_redirect`](#httpsredirect) | HTTP→HTTPS-Umleitung auf demselben Port | 4 |
| [`inventory`](#inventory) | SQLite-Inventar: Migration, Diff-Speichern | 2 |
| [`macros`](#macros) |  | 7 |
| [`manuals`](#manuals) |  | 12 |
| [`metrics`](#metrics) | SNMP-Messwerte: Katalog, Raten, MIB-Gruppen | 4 |
| [`models`](#models) | Datenmodell: sichere IDs | 2 |
| [`monitoring`](#monitoring) | Monitoring-Datenbank: Verdichtung, Aufbewahrung, Größengrenze | 10 |
| [`netif`](#netif) | Netzwerkschnittstellen: Art (LAN/WLAN/virtuell), Subnetz-Zuordnung | 3 |
| [`notify`](#notify) | Benachrichtigungs-Warteschlange (Mail/Webhook/Syslog), Backoff | 2 |
| [`oidc`](#oidc) | OpenID Connect: PKCE, Token-Prüfung | 4 |
| [`pace`](#pace) |  | 1 |
| [`peer`](#peer) | Active-Active: Signatur, Verschlüsselung, Zuständigkeit, Konfig-Abgleich | 8 |
| [`platforms`](#platforms) | Hersteller-Plattformen: Crestron, AMX/SVSI, Lightware, Matrox | 7 |
| [`ports`](#ports) |  | 12 |
| [`rng`](#rng) | Systemzufall (getrandom) für Schlüssel, Salze, Nonces | 1 |
| [`setup`](#setup) |  | 6 |
| [`siem`](#siem) | SIEM-Export (Syslog/Webhook) | 2 |
| [`snmp`](#snmp) | SNMP-Client v1/v2c/v3: BER, USM, RFC-3414-Testvektoren, Traps | 13 |
| [`ssh_client`](#sshclient) | SSH-Client: Verbindungsaufbau, Bastion | 2 |
| [`sshca`](#sshca) |  | 6 |
| [`startgate`](#startgate) |  | 2 |
| [`statusboard`](#statusboard) |  | 8 |
| [`statuswidgets`](#statuswidgets) |  | 5 |
| [`streams`](#streams) |  | 7 |
| [`sync`](#sync) | Sperren ohne Vergiftung (lk/rd/wr) | 2 |
| [`telnet`](#telnet) | Telnet: IAC-Filter, Login-Erkennung | 5 |
| [`tftp`](#tftp) | TFTP-Server: Anfragen, Pfade, Sitzungsgrenzen | 7 |
| [`trapmail`](#trapmail) | Trap-Mails: Filter, Drosselung | 5 |
| [`vault`](#vault) | Tresor: AES-GCM, Schlüsselableitung, Team-Schlüssel | 9 |
| [`vnc`](#vnc) | VNC/RFB: Größenprüfungen, Kodierungen | 10 |

## alerts

Datei: [`src/alerts.rs`](../../src/alerts.rs) – Schwellwert-Regeln, Vorlagen je Gerätetyp, Hysterese/Entprellung, Intervalle

| Test | Geprüftes Verhalten |
|---|---|
| `alarm_sum_level_ack_only_when_all_acked` | Alarmstufe je Gerät: rot/gelb solange ein Alarm unquittiert ist, „quittiert“ erst wenn alle offenen Alarme quittiert sind, leer ohne offenen Alarm |
| `hysteresis_and_debounce` | Alarm erst nach der eingestellten Zahl von Abfragen (Entprellung), Aufhebung erst nach Unterschreiten der Hysterese |
| `intervals` | Abfrageintervall: Gerät vor Gruppe vor globalem Standard, Grenzen 15 s bis 24 h |
| `lower_bound_and_text_rules` | Regeln mit Untergrenze (kleiner als) und Text-Regeln (enthält/ist gleich) lösen richtig aus |
| `mail_throttling_and_digest` | Alarm-Mails werden gedrosselt und als Sammelmail verschickt |
| `new_templates_added_once` | Neue Alarm-Vorlagen werden bei einem Update genau einmal ergänzt, gelöschte nicht wiederhergestellt |
| `non_owner_keeps_state_but_sends_nothing` | Active-Active: nicht zuständiger Knoten verschickt keine Alarm-Mail und verbraucht kein Stundenkontingent, merkt sich den Alarm aber für eine Übernahme |
| `scope_override_and_disable` | Spezifischere Regel (Gerät > Gruppe > Standard > Typ > alle) überschreibt allgemeinere, auch zum Abschalten |
| `templates_validate_and_kind` | Alle Vorlagen sind gültig und passen zu ihrem Gerätetyp |
| `unreachable_device_keeps_other_alerts` | Nicht erreichbares Gerät meldet nur „down“ und lässt bestehende Alarme stehen |

## api

Datei: [`src/api.rs`](../../src/api.rs) – API-Hilfen: Eingabeprüfung, Rechte, Import-IDs, Client-IP, Weiterleitungsregeln

| Test | Geprüftes Verhalten |
|---|---|
| `api::client_ip_tests::ignores_proxy_headers_from_untrusted_peer` | X-Forwarded-For von nicht vertrauenswürdigem Absender wird ignoriert |
| `api::client_ip_tests::ignores_proxy_headers_without_trusted_proxies` | Ohne TRUSTED_PROXIES zählen nur die echte Absenderadresse |
| `api::client_ip_tests::mapped_ipv6_peer_is_canonical` | IPv4-gemappte IPv6-Adressen (::ffff:a.b.c.d) werden als IPv4 behandelt |
| `api::client_ip_tests::takes_rightmost_untrusted_address_from_trusted_proxy` | Hinter vertrauenswürdigem Proxy gilt der rechteste nicht vertrauenswürdige Eintrag |
| `api::client_ip_tests::x_real_ip_only_from_trusted_proxy` | X-Real-IP wird nur von vertrauenswürdigen Proxys übernommen |
| `api::import_tests::import_accepts_normal_ids` | Import nimmt normale IDs an |
| `api::import_tests::import_rejects_path_traversal_key_id` | Import weist Schlüssel-IDs mit Pfadanteilen (../) ab |
| `api::ownership_tests::bind_device_checked` | Schnittstelle einer Verbindung: gültiger Name, vorhanden, Freigabeliste USER_IFACES für Nicht-Admins |
| `api::ownership_tests::foreign_keys_are_not_usable` | Fremde SSH-Schlüssel können nicht für eigene Verbindungen benutzt werden |
| `api::ownership_tests::legacy_connections_are_migrated_to_team_vault` | Alte Verbindungen ohne Besitzer wandern in den Team-Tresor |
| `api::ownership_tests::ownership_follows_rename_and_does_not_outlive_the_account` | Besitz von Verbindungen und Ordnern zieht beim Umbenennen mit; Einträge ohne vorhandenes Konto gehen an den ersten Admin, der Tresor unter diesem Namen wird entfernt |

## appcfg

Datei: [`src/appcfg.rs`](../../src/appcfg.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `audit_text_hides_secrets` | Admin-Menü: Audit-Text nennt geänderte Geheimnisse nur als „(geheim)“ |
| `catalog_covers_app_json` | Admin-Menü: jede Umgebungsvariable aus app.json ist im Katalog, Gruppen gültig, Schlüssel eindeutig, Standardwerte gültig |
| `cross_checks` | Admin-Menü: Zusammenhänge geprüft (verschiedene Ports bei both, PEER_URL nur mit PEER_KEY, Zertifikat lesbar) |
| `file_roundtrip_and_overlay` | Admin-Menü: app-settings.json wird verlustfrei gelesen/geschrieben, unbekannte Schlüssel werden nicht verwendet |
| `guard_remembers_first_state_and_reverts` | Admin-Menü: Bestätigungspflicht merkt sich den zuletzt bestätigten Stand, Rücknahme stellt ihn her, Rückkehr zum Ausgangswert braucht keine Bestätigung |
| `readonly_and_unknown_rejected` | Admin-Menü: nur-Umgebung- und unbekannte Parameter werden abgelehnt, nichts gespeichert |
| `validate_kinds` | Admin-Menü: Prüfung und Normalisierung je Werttyp (on/off, Zahlenbereiche, Ports, Auswahl, IP-/CIDR-Listen, Pfade, URLs, Geheimnis-Mindestlänge) |
| `web_allow_must_keep_admin` | Admin-Menü: WEB_ALLOW ohne die eigene Adresse wird abgelehnt (kein Aussperren) |

## apphub

Datei: [`src/apphub.rs`](../../src/apphub.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `align_info_first_login_follows_password_state` | align-app.json: FIRST_LOGIN nennt admin/password nur, solange das Standardpasswort gilt |
| `align_info_has_required_keys` | align-app.json für den Align Controller enthält APP_NAME, APP_ID, CREATED_AT, Version und Pfad; atomar geschrieben |
| `base_injected_into_meta` | Basis-Pfad wird in <meta name="avp-base"> der Oberfläche eingetragen |
| `bridge_detected_from_veth_links` | Netzwerkmodus: im Container nur veth-Schnittstellen = bridge, echte Netzwerkkarte oder kein Container = host |
| `local_url_for_menu_entry` | Adresse für den Menüeintrag der Linux-Pakete: http/https je TLS_MODE, TLS_PORT bei both, localhost bzw. erste eigene Adresse (IPv6 in Klammern) |
| `prefix_normalized_and_validated` | Pfad-Präfix (BASE_PATH, X-Forwarded-Prefix) wird normalisiert; relative, ../, // und Sonderzeichen werden abgelehnt |
| `timestamp_format` | CREATED_AT im Format YYYY-MM-DDTHH:mm:ss.sssZ |
| `url_file_written_world_readable` | AVPILOT_URL_FILE wird atomar mit Zeilenende und Rechten 0644 geschrieben (für alle Benutzer lesbar) |

## applog

Datei: [`src/applog.rs`](../../src/applog.rs) – App-Log: Rotation, Filter, Grenzen, Archiv, Pseudonymisierung

| Test | Geprüftes Verhalten |
|---|---|
| `archive_roundtrip_gz` | App-Log-Archiv (gzip) lässt sich schreiben und wieder lesen |
| `categories_from_actions` | Audit-Aktionen werden den richtigen Log-Kategorien zugeordnet |
| `global_lifecycle` | App-Log: Start, Schreiben, Rotation, Grenzen und Wartung |
| `names_parse_and_validate` | Log-Dateinamen werden geprüft (keine fremden Pfade) |
| `query_filters_and_paging` | Logviewer-Abfrage: Filter (Level, Kategorie, Benutzer, Text) und Blättern |

## audit

Datei: [`src/audit.rs`](../../src/audit.rs) – Audit-Log: Rotation, Aufbewahrung, Pseudonymisierung

| Test | Geprüftes Verhalten |
|---|---|
| `long_fields_are_clipped` | Überlange Felder im Audit-Log werden gekürzt |
| `purge_and_anonymize` | Aufbewahrungsfrist löscht alte Einträge, Pseudonymisierung ersetzt Benutzer und IP |
| `rotation_keeps_several_backups` | Rotation behält mehrere Sicherungen |
| `rotation_keeps_single_backup` | Rotation mit nur einer Sicherung |
| `write_read_roundtrip` | Audit-Einträge werden geschrieben und gelesen |

## auth

Datei: [`src/auth.rs`](../../src/auth.rs) – Anmeldung, Passwort-Hashing, TOTP, Sitzungen, Login-Bremse, Gruppenrechte

| Test | Geprüftes Verhalten |
|---|---|
| `allowed_paths_while_password_change_required` | Vor dem Pflicht-Passwortwechsel sind nur Status, Login, Logout und Passwort erlaubt |
| `base32_roundtrip` | Base32 (TOTP-Geheimnis) kodiert und dekodiert verlustfrei |
| `change_password_rejects_default_and_unchanged` | Neues Passwort darf weder „password“ noch das alte sein |
| `corrupt_auth_json_never_creates_default_admin` | Beschädigte auth.json: Start ohne Sicherung verweigert (kein neues admin/password), mit Sicherung wird die letzte gute Fassung geladen |
| `default_admin_must_change_password` | Standard-Admin muss das Passwort beim ersten Login ändern |
| `existing_default_passwords_are_flagged` | Bestehende Konten mit Standardpasswort werden zum Wechsel gezwungen |
| `external_groups_exact_and_old_substring_rules` | Lokale Gruppen externer Benutzer: genaue Regeln, alte Teilstring-Regeln wirken weiter, leerer Suchtext trifft nichts |
| `ip_rate_limit_locks_after_max_fails` | IP-Login-Bremse sperrt nach der Höchstzahl an Fehlversuchen |
| `ldap_group_match_is_exact` | Gruppenzuordnung vergleicht genau: voller DN oder Gruppenname (LDAP), ganzer Gruppenwert (OIDC), keine Teiltreffer |
| `ldap_provision_never_takes_over_or_reenables` | LDAP-Anmeldung übernimmt keine lokalen Konten und reaktiviert keine gesperrten |
| `ldap_rejects_empty_password_before_bind` | LDAP mit leerem Passwort wird vor dem Bind abgelehnt (kein anonymer Bind) |
| `legacy_vault_rekeyed_to_new_rounds_on_login` | Tresor mit 100 000 PBKDF2-Runden wird beim Login auf 600 000 umgeschlüsselt, Einträge bleiben lesbar |
| `mapping_lists_are_cleaned_and_new_substring_rules_refused` | Gruppenzuordnung: leere und doppelte Einträge entfallen; neue Teilstring-Regeln werden als genauer Vergleich gespeichert, vorhandene bleiben |
| `migration_empty_keeps_open` | Migration ohne alte Daten |
| `migration_old_format` | Altes auth.json-Format wird übernommen |
| `must_change_password_serde` | Kennzeichen „Passwort ändern“ wird gespeichert und geladen |
| `oidc_binds_legacy_account_once` | OIDC verknüpft ein vorhandenes SSO-Konto genau einmal |
| `oidc_disabled_account_stays_disabled` | Gesperrtes OIDC-Konto bleibt gesperrt |
| `oidc_maps_by_subject_not_by_name` | OIDC ordnet über issuer|sub zu, nie über den Namen |
| `oidc_never_takes_over_local_accounts` | OIDC übernimmt nie lokale Konten mit gleichem Namen |
| `password_change_can_end_other_sessions` | Nach dem Passwortwechsel enden die anderen Sitzungen des Benutzers, die aktuelle bleibt |
| `password_roundtrip` | Passwort-Hash (PBKDF2, 600 000 Runden) prüft richtiges und falsches Passwort; alte Hashes mit 100 000 Runden gelten weiter und werden als erneuerungsbedürftig erkannt |
| `pem_text_is_split_into_certificates` | LDAP: Zertifizierungsstellen werden aus PEM-Text gelesen, Unvollständiges ignoriert |
| `session_ends_after_idle_time_and_max_age` | Sitzung endet nach 8 h ohne Nutzung bzw. nach der Höchstdauer; Nutzung wird vermerkt |
| `session_restricted_until_password_changed` | Sitzung bleibt bis zum Passwortwechsel eingeschränkt |
| `sessions_stored_hashed_and_legacy_tokens_migrated` | auth.json enthält nur SHA-256 der Sitzungs-Tokens; Sitzungen im Altformat werden beim Laden umgestellt und gelten weiter |
| `sftp_password_rules` | SFTP-Login: nur Konten mit Passwort, ohne TOTP und ohne Standardpasswort |
| `totp_code_only_once_per_user` | TOTP: ein Code gilt je Benutzer nur einmal (kein Wiederverwenden mitgelesener Codes), unabhängig von Groß-/Kleinschreibung |
| `totp_rfc6238_vector` | TOTP stimmt mit dem Testvektor aus RFC 6238 überein |
| `ui_prefs_per_user_persist_and_validate` | Sprache und Farbschema pro Benutzer: nur erlaubte Werte, nur übergebene Felder ändern sich, bleiben nach Neustart erhalten, leer = Browser-/OS-Vorgabe |
| `user_lock_applies_per_source_address` | Login-Bremse je Benutzer gilt pro Absenderadresse: gesperrt nur dort, wo die Fehlversuche herkamen; gemerkte Einträge bleiben begrenzt |
| `wrong_totp_gives_same_error_as_wrong_password` | Falscher TOTP-Code bei richtigem Passwort liefert dieselbe Meldung wie ein falsches Passwort |
| `ws_ticket_expires` | WebSocket-Ticket läuft nach 60 s ab |
| `ws_ticket_single_use` | WebSocket-Ticket gilt nur einmal |

## av

Datei: [`src/av.rs`](../../src/av.rs) – AV-/Licht-Erkennung aus mDNS, SAP/SDP, QDP, Ports, OUI, sysDescr, sACN/Art-Net

| Test | Geprüftes Verhalten |
|---|---|
| `artnet_poll_and_reply` | Art-Net: ArtPoll wird gebaut, ArtPollReply ausgewertet |
| `artpoll_targets_broadcast_or_unicast` | ArtPoll-Ziele: Broadcast im lokalen Netz, sonst Unicast |
| `ipmx_detection` | IPMX wird aus NMOS-IS-04-Angaben erkannt |
| `lighting_text_and_mdns_hints` | Licht-Standards aus Texten und mDNS-Diensten |
| `mdns_compression_loop_rejected` | mDNS-Antworten mit Kompressionsschleife werden verworfen |
| `mdns_custom_service_type` | mDNS-Diensttypen eigener Standards werden abgefragt und erkannt |
| `mdns_query_and_response_roundtrip` | mDNS-Anfrage und -Antwort werden richtig kodiert/dekodiert |
| `new_standards_sdp_mdns_text` | Weitere Standards: SDP (JPEG XS, PTP, ST 2022), mDNS (AES70, Google Cast, RTP-MIDI, MVR), Stichwörter, NMOS-Medientypen |
| `nmos_probe_against_fake_node` | NMOS-IS-04-Abfrage gegen einen simulierten Node |
| `qdp_fields` | Q-SYS-QDP-Ankündigungen werden ausgewertet |
| `sacn_data_and_discovery` | sACN-Datenpakete und Universe Discovery werden ausgewertet |
| `sap_and_sdp_classification` | SAP/SDP: ST 2110, AES67, Dante werden unterschieden |
| `sdvoe_detection` | SDVoE wird erkannt |
| `text_and_oui_hints` | AV-Standards aus Texten (sysDescr) und MAC-Herstellerkennung |

## avmore

Datei: [`src/avmore.rs`](../../src/avmore.rs) – Weitere Standards: PTP, PSN, ONVIF, SSDP/UPnP, KNX, PJLink, VISCA, Ember+, LLDP

| Test | Geprüftes Verhalten |
|---|---|
| `ember_s101_keepalive` | Ember+: S101-Rahmen, CRC-CCITT, Maskierung, Keep-Alive |
| `knx_routing_and_secure_variants` | KNXnet/IP: Dienstfamilien der Suchantwort → Tunneling, Routing, KNX IP Secure mit Version |
| `knx_search_and_response` | KNXnet/IP: SEARCH_REQUEST und SEARCH_RESPONSE (Name, MAC, Seriennr., Individualadresse) |
| `lldp_index` | LLDP-MIB: Index der Management-Adresse |
| `onvif_profiles_from_scopes` | ONVIF: Profile S/T/G/Q aus den WS-Discovery-Scopes |
| `pjlink_probe_against_fake_projector` | PJLink: Begrüßung und Abfrage gegen einen simulierten Projektor |
| `pjlink_values` | PJLink: Antwortwerte, ERR-Antworten, Suche %2ACKN |
| `psn_info_packet_name` | PosiStageNet: Info-Paket mit Systemname, Datenpaket |
| `ptp_announce_and_grandmaster` | PTP: Announce/Delay_Req, Grandmaster/Follower, Clock-ID-Hersteller |
| `ptp_profile_guess` | PTP-Profil aus Domain und Intervallen (ST 2059-2, AES67, Default, 802.1AS) und PTPv2.1 aus dem Kopf |
| `ssdp_and_upnp_description` | SSDP-Antwort, UPnP-Gerätebeschreibung, LOCATION nur zum antwortenden Host |
| `visca_version_reply` | VISCA over IP: CAM_VersionInq und Antwort (Hersteller, Modell, ROM) |
| `wsd_probe_match` | ONVIF WS-Discovery: Probe und ProbeMatch (Name, Modell, Hersteller), Windows-WSD ignoriert |
| `xml_first_ignores_prefix_and_case` | XML-Hilfe: erstes Element ohne Namensraum-Präfix, Entitäten |

## avvar

Datei: [`src/avvar.rs`](../../src/avvar.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `finish_derives_and_filters` | Zusammenführen: Dante + AES67 = AES67-Modus, AVB ohne Milan, nur erkannte Standards, genauere NDI-Angabe gewinnt |
| `mdns_variants` | Varianten aus mDNS: Dante-Firmware/Plattform (TXT), NMOS-Rolle/IS-04-Versionen/HTTPS, NDI|HX aus dem Namen |
| `ndi_text_variants` | NDI-Varianten aus Namen/Texten: NDI|HX/HX2/HX3, NDI 5/5.6/6, Bridge, SDK-Version; „NDI 4K“ ist keine Version |
| `nmos_bodies` | NMOS: IS-05/IS-07 mit Version aus Device-Controls, IS-04-Versionsliste, API-Liste, ST 2110 aus Flows |
| `other_text_variants` | Varianten aus Texten: Milan, RDMnet, ST 2110-Teile, Art-Net 4, PJLink Class |
| `sdp_parts` | ST 2110-20/-22/-30/-40 aus SDP-Medienzeilen; reines AES67 zählt nicht als ST 2110-30 |

## backup

Datei: [`src/backup.rs`](../../src/backup.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `manuals_optional_and_links_detached` | Komplett-Sicherung ohne Handbücher: keine Dateien, Verweise getrennt, Original unverändert; mit Handbüchern vollständig; Wiederherstellung verknüpft vorhandene Dateien neu |
| `names_validated` | Nur eigene Sicherungsnamen (.avpbak, ohne Pfad/Punkt am Anfang) werden angenommen |
| `newer_backup_refused` | Sicherung mit Daten einer neueren App-Version wird nicht eingespielt; der von einer neueren App gesicherte ältere Datenstand (Rückweg nach misslungenem Update) schon |
| `options_exclude_parts` | Optionen Verlauf/Firmware/Log wirken; Sicherungen landen nie in Sicherungen |
| `path_traversal_rejected` | Sicherung mit ../-Pfad wird abgelehnt, nichts außerhalb des Zielverzeichnisses geschrieben |
| `restore_of_old_backup_keeps_manuals_db` | Wiederherstellung einer Sicherung ohne manuals.db (vor 1.58) behält die vorhandenen Handbücher |
| `restore_resumes_after_interruption` | Wiederherstellung: Nach einer Unterbrechung mitten im Einspielen (Stromausfall) setzt der nächste Start fort, in beiden Phasen |
| `restore_swaps_data_and_keeps_excluded_parts` | Wiederherstellung beim Start: Daten der Sicherung ersetzen den Stand, später angelegte Dateien verschwinden, nicht gesicherte Teile (Firmware, App-Log) und Sicherungen bleiben |
| `roundtrip_encrypted_with_sqlite_snapshot` | Verschlüsselte Komplett-Sicherung lässt sich vollständig entpacken; kein Klartext in der Datei, SQLite-Momentaufnahme enthält auch WAL-Inhalte, App-Log und tmp-Dateien standardmäßig nicht enthalten |
| `startup_snapshot_on_version_change_and_prune` | Beim Start mit anderer Datenversion automatische Sicherung, bei gleicher Version keine; nur die neuesten automatischen Stände bleiben, manuelle nie gelöscht |
| `startup_work_detected_and_failure_reported` | Start erkennt anstehende Arbeit (Wiederherstellung, Sicherung bei Versionswechsel); scheitert die Sicherung, meldet der Bericht backup_failed und der Datenstand bleibt |
| `version_compare` | Versionen werden numerisch verglichen (1.53.0 > 1.52.9, v-Präfix, fehlende Teile = 0) |
| `wrong_passphrase_and_tampering_rejected` | Falsche/fehlende Passphrase, veränderter Kopf, abgeschnittene Datei und gekipptes Byte werden erkannt |

## ca

Datei: [`src/ca.rs`](../../src/ca.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `app_certificate_and_health` | Zertifikat der Weboberfläche von der eigenen CA: nur erlaubte Adressen, neu nur bei geänderten Adressen, Ablaufwarnung in der Selbstüberwachung |
| `backup_and_restore` | CA-Sicherung: nur mit richtiger Passphrase, mit eigenem Passwort verschlüsselt, Wiederherstellung auf leerem Verzeichnis, Ersetzen nur mit Passphrase, falsches Passwort abgelehnt |
| `constraints_parse_and_match` | CA-Namensbeschränkung: Netze/Domains werden geprüft und normalisiert, IPs und Namen korrekt als erlaubt/verboten erkannt |
| `create_issue_sign_and_verify_chain` | Eigene CA: anlegen (Root-Schlüssel nur verschlüsselt), ausstellen per Formular und CSR, Kette und Signaturen gültig, PKCS#12 (AES und 3DES), Erneuern und Löschen nur mit Passphrase |
| `import_company_ca` | Firmen-CA importieren: Zwischen-CA per CSR mit Kette bis zur Root, Root mit Schlüssel, Prüfung von Kette, Signaturen und CA-Eigenschaft |
| `missing_type_is_blocked` | CA-Namensbeschränkung: fehlt IP oder DNS in der Liste, wird dieser Namenstyp ganz gesperrt (sonst nach RFC 5280 unbeschränkt) |
| `partner_intermediate_and_sync` | Active-Active-CA: Zwischen-CA für den Partner unter derselben Root, Partner-Spiegel mit geprüfter Sperrliste, fremde Root abgelehnt |
| `revoke_and_crl` | CA-Sperren: Zertifikat sperren (Grund, Zeitpunkt), Sperrliste signiert von der Zwischen-CA mit Seriennummer, CDP in neuen Zertifikaten, Root-Sperrliste, gesperrte Zertifikate nicht entfernbar |

## crypto_tests

Datei: [`src/main.rs`](../../src/main.rs) – TLS-Krypto-Provider (main.rs)

| Test | Geprüftes Verhalten |
|---|---|
| `crypto_tests::default_provider_is_available_for_tls_clients` | TLS-Krypto-Provider (ring) ist für Clients installiert (RDP/Mail/Webhook) |

## customstd

Datei: [`src/customstd.rs`](../../src/customstd.rs) – Eigene AV-Standards: Prüfung, Grenzen, Merkmalsabgleich

| Test | Geprüftes Verhalten |
|---|---|
| `custom_key_roundtrip` | Schlüssel „c_<id>“ eigener Standards wird serialisiert und gelesen |
| `http_probe_finds_marker` | HTTP-Merkmal findet die Kennung im Kopf oder Inhalt |
| `list_limits` | Grenzen der Liste (Anzahl, doppelte Namen, Ports gesamt) |
| `matching_and_match_all` | Ein Merkmal genügt bzw. alle Merkmalsarten müssen zutreffen |
| `slugs_unique` | Kennungen aus Namen sind eindeutig |
| `validate_normalizes_and_rejects` | Eingaben werden bereinigt, ungültige abgelehnt (kein Regex, Längen, eingebaute Namen) |

## demo

Datei: [`src/demo.rs`](../../src/demo.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `all_scenarios_parse_and_are_consistent` | Alle Demo-Szenarien lassen sich lesen: eindeutige Hosts und IDs, bekannte AV-Standards, Verbindungsgruppen vorhanden, gültige eigene Standards |
| `events_follow_schedule` | Geplante Demo-Störungen beginnen und enden zur eingestellten Ortszeit; dauerhafte Störungen sind immer aktiv |
| `load_patterns_stay_in_range` | Tagesverläufe der Demo-Szenarien bleiben zwischen 0 und 1 (Büro werktags lebhaft, sonntags ruhig) |
| `macros_firmware_and_manuals_are_valid` | Demo-Makros, -Firmware (gültige Namen, Prüfsumme, Typ+Version eindeutig), Installationsaufträge (erledigt/fehlgeschlagen/geplant mit Protokoll) und Handbücher sind gültig |
| `mini_pdf_is_wellformed` | Erzeugte Demo-Handbücher sind gültige PDF (xref, maskierte Klammern, Umlaute als WinAnsi) und werden als PDF erkannt |
| `networks_assign_every_device` | Jedes Demo-Gerät liegt in einem Netz des Szenarios (LAN-Name, gültige VLAN-IDs), jedes Netz hat Geräte, Anzeige-Link und Quittier-Gruppe passen |
| `placeholders_and_hosts` | Platzhalter {n}/{nn} und fortlaufende IP-Adressen mehrfacher Demo-Geräte |
| `simulation_is_deterministic_and_plausible` | Simulation der Demo-Geräte ist wiederholbar und liefert plausible Werte; echte Geräte werden nie simuliert |

## desktop

Datei: [`src/desktop.rs`](../../src/desktop.rs) – Remote-Desktop-Kachelprotokoll, Eingaben, Dirty-Regionen

| Test | Geprüftes Verhalten |
|---|---|
| `desktop::queue_tests::framebuffer_size_limits` | Remote-Desktop: Bildschirmgrößen über 8192 Pixel oder 0 werden abgelehnt (RDP und VNC) |
| `desktop::queue_tests::keyboard_layout_follows_language` | RDP: Tastaturlayout folgt der Sprache des Browsers, unbekannt = Deutsch |
| `desktop::queue_tests::pack_rect_respects_stride` | Remote-Desktop: Bildausschnitt wird zeilenweise richtig herauskopiert |
| `desktop::queue_tests::tiles_pause_when_browser_is_slow` | Remote-Desktop: liest der Browser nicht, entstehen keine weiteren Kacheln; die Warteschlange bleibt begrenzt |

## devapi

Datei: [`src/devapi.rs`](../../src/devapi.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `auto_profiles` | Geräte-API: Art aus der Plattform (Lightware → LW3, Crestron außer Steuerprozessor → REST, SVSI-Encoder → SVSI, NMOS → HTTP, Projektor mit AMX-Beacon → keine); eigene Einstellung und „aus“ gehen vor, Standard-Ports |
| `cookies_and_encoding` | Crestron-Anmeldung: Set-Cookie-Werte übernehmen/ersetzen, Anmeldedaten URL-kodiert |
| `crestron_auth_state_ignores_prompt_and_echo` | Crestron: Zustand der Authentifizierung wird aus ganzen Wörtern der Antwort gelesen; Gerätename in der Eingabeaufforderung und Befehlsecho zählen nicht |
| `http_messages` | HTTP-Nachrichten `METHODE /pfad [Inhalt]` zerlegen, ohne Methode = GET; absolute URLs und Text ohne / abgelehnt |
| `lw3_reply_parsing` | LW3-Antwort zwischen den Signatur-Klammern auslesen; pE/nE-Zeilen gelten als Fehler, unvollständige Antwort wird erkannt |
| `setup_prefers_encrypted_ports` | Geräte-API: automatische Einrichtung probiert verschlüsselte Ports zuerst |
| `validate_settings` | Geräte-API-Einstellungen: Art normalisiert, unbekannte Art und TCP ohne Port abgelehnt |

## devices

Datei: [`src/devices.rs`](../../src/devices.rs) – Geräte-Inventar, Eingaben, Rechte für Betrachter, Trap-Verarbeitung

| Test | Geprüftes Verhalten |
|---|---|
| `corrupt_devices_json_is_never_overwritten` | Unlesbare devices.json wird nie überschrieben |
| `demo_replace_stops_at_device_limit` | Demo-Szenario belegt nur den freien Platz bis 500 Geräte |
| `device_limit_is_fixed_at_500` | Feste Geräte-Obergrenze 500, freie Plätze nie negativ |
| `hanging_poll_is_cut_off_and_frees_slot_and_claim` | Geräteabfrage mit Platz- und Zeitgrenze: eine hängende Abfrage wird abgebrochen, Platz und Anspruch werden frei, ohne freien Platz läuft keine Abfrage |
| `input_validation` | Geräte-Eingaben werden geprüft und gekürzt |
| `inventory_over_limit_is_kept_on_restart` | Inventar über 500 Geräten bleibt beim Neustart vollständig |
| `migrates_devices_json_once` | devices.json wird einmalig nach inventory.db migriert |
| `monitored_vs_reach_only` | Gerät ohne SNMP/TCP-Port gilt als nicht überwacht (nur Erreichbarkeit), mit SNMP oder TCP-Port als überwacht |
| `poll_claim_is_exclusive_until_dropped` | Ein Gerät wird erst wieder abgefragt, wenn seine vorige Abfrage beendet ist |
| `reach_check_open_and_refused_count_as_reachable` | Erreichbarkeitsprüfung: offener und abgelehnter Port zählen als erreichbar, leere Adresse und nicht auflösbarer Name als Fehler |
| `reach_ports_order_and_limit` | Erreichbarkeitsprüfung: Reihenfolge der Ports (Zugangsport, Discovery-Dienste, 80/443/22/23), ohne Doppelte, höchstens 6 |
| `rejected_trap_log_is_throttled_per_source` | Abgewiesene Traps werden je Quelle und Art höchstens einmal in 10 Minuten protokolliert |
| `standards_manual_and_excluded` | Manuell gesetzte und ausgeschlossene AV-Standards wirken |
| `trap_admission_limits_per_source` | Trap-Eingangsprüfung: unplausible Quellen und Pakete über der Mengengrenze werden weder ausgewertet noch weitergereicht |
| `trap_verification_and_storage` | Traps: Community-Prüfung, Zuordnung zum Gerät, Speicherung |
| `viewer_redaction` | Betrachter sehen keine Geheimnis-Flags, v3-Benutzer oder Login-Namen |

## discovery

Datei: [`src/discovery.rs`](../../src/discovery.rs) – Discovery: Ziel-Parser, Grenzen, Schnittstellenprüfung

| Test | Geprüftes Verhalten |
|---|---|
| `bind_unknown_interface_fails` | Scan an unbekannter Schnittstelle schlägt fehl |
| `parse_multiple_targets` | Mehrere Zielangaben (LAN- und WLAN-Netz) durch Komma/Semikolon/Leerzeichen, doppelte Adressen nur einmal, Grenzen |
| `parse_ranges` | Ziel-Bereiche (a.b.c.d-e) werden verstanden |
| `parse_rejects_invalid_and_too_large` | Ungültige oder zu große Ziele (> 1024 Adressen) werden abgelehnt |
| `parse_single_and_cidr` | Einzeladresse und CIDR werden verstanden |
| `scan_bound_to_loopback_finds_listener` | Scan an lo findet einen offenen Port |

## forward

Datei: [`src/forward.rs`](../../src/forward.rs) – Port-Weiterleitungen: CIDR-Listen, Bind-Regeln, SOCKS5

| Test | Geprüftes Verhalten |
|---|---|
| `bind_addr_parsing` | Bind-Adressen von Weiterleitungen werden geprüft |
| `cidr_allowlist` | CIDR-Freigabelisten (FORWARD_ALLOW/WEB_ALLOW) treffen richtig |
| `gate_limits_parallel_logins_and_honours_stop` | Tunnel: höchstens so viele SSH-Anmeldungen gleichzeitig wie erlaubt; Wartende geben beim Stoppen auf |
| `policy_parsing` | Freigabe-Richtlinie für Weiterleitungen wird gelesen |
| `remote_target_loopback_admin_only` | Remote-Weiterleitung auf Loopback/localhost/0.0.0.0 nur für Admins |
| `rule_checks` | Weiterleitungsregeln: offene SOCKS-Proxys ohne Anmeldung werden abgelehnt |
| `socks_failures_block_source_ip_but_not_known_good_logins` | SOCKS5: nach 5 Fehlversuchen wird die Quell-IP 60 s abgewiesen; andere Adressen und bekannte Zugangsdaten bleiben unberührt |
| `socks_handshake_auth` | SOCKS5-Handshake mit Benutzername/Passwort (RFC 1929) |

## fsutil

Datei: [`src/fsutil.rs`](../../src/fsutil.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `atomic_write_replaces_and_is_private` | Atomares Schreiben: neue Fassung ersetzt die alte, Modus 0600, keine tmp-Reste |
| `corrupt_without_backup_is_an_error` | Beschädigte Datei ohne Sicherung führt zu einem Fehler statt zu leeren Daten |
| `missing_then_good_then_corrupt_uses_backup` | Beschädigte Datei wird beiseitegelegt und aus der Sicherung (.bak) wiederhergestellt |
| `tighten_data_dir_restricts_subdirs_and_db_sidecars` | Unterverzeichnisse (0700) und Datenbank-Begleitdateien (0600) im Datenverzeichnis nur für den eigenen Benutzer; Datenverzeichnis selbst und andere Dateien unverändert |

## fwjobs

Datei: [`src/fwjobs.rs`](../../src/fwjobs.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `job_log_is_capped` | Installationsprotokoll: Geräteausgabe wird nach 600 Zeilen gekürzt, Ergebniszeilen kommen trotzdem hinein |
| `placeholders_are_substituted` | Firmware-Installation: Platzhalter wie {url} und {file} werden ersetzt, unbekannte Platzhalter und einzelne Klammern bleiben stehen |
| `route_source_loopback` | Firmware-Installation: Server-Adresse wird über die Routing-Tabelle zum Gerät bestimmt |
| `summary_hides_token_and_log` | Installationsaufträge: Liste und Detail geben das HTTP-Einmal-Token nie an die Oberfläche |
| `url_encoding` | Firmware-Installation: Leerzeichen und Klammern in Pfaden werden für Download-URLs kodiert |

## fwsvc

Datei: [`src/fwsvc.rs`](../../src/fwsvc.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `choice_drops_bad_names_and_duplicates` | Firmware-Dienste: ungültige oder doppelte Schnittstellennamen in der Datei werden verworfen |
| `choice_migrates_old_bools` | Firmware-Dienste: alte Einstellung {"tftp": true} wird zu "auf allen LAN-/WLAN-Schnittstellen" |
| `choice_roundtrip` | Firmware-Dienste: gespeicherte Schnittstellenwahl je Dienst bleibt beim Speichern/Laden erhalten, leere Datei = alles aus |
| `hidden_ifaces` | Firmware-Dienste: Docker-/veth-Brücken erscheinen nicht in der Schnittstellenliste |
| `iface_names` | Firmware-Dienste: Schnittstellennamen (eth0, eth0.10 …) gültig, Pfadteile und zu lange Namen abgewiesen |
| `svc_parse` | Firmware-Dienste: Namen tftp/sftp werden erkannt (Groß-/Kleinschreibung egal), andere abgewiesen |
| `two_instances_same_port_different_ips` | Firmware-Dienste: TFTP und SFTP binden denselben Port auf zwei Adressen (eine Instanz je Netzwerkkarte) |

## health

Datei: [`src/health.rs`](../../src/health.rs) – Selbstüberwachung: Prüfungen, Herzschlag, Uhr, Pausen-Erkennung

| Test | Geprüftes Verhalten |
|---|---|
| `host_only` | Hostname aus URL für Meldungen |
| `http_date` | HTTP-Date-Header wird als Zeitreferenz gelesen |
| `pause_of_whole_process_is_no_hang` | Pause des ganzen Prozesses (Ruhezustand) zählt nicht als Hänger |
| `stall_is_noted_once` | Hängender Task wird einmal gemeldet |
| `supervisor_does_not_restart_after_process_pause` | Kein Task-Neustart nach Pause des Hosts/VM |
| `supervisor_restarts_after_panic` | Abgestürzter Hintergrund-Task wird neu gestartet |
| `supervisor_restarts_stale_task` | Task ohne Herzschlag wird neu gestartet |

## healthcheck

Datei: [`src/healthcheck.rs`](../../src/healthcheck.rs) – Docker-Healthcheck (Unterbefehl av-pilot healthcheck)

| Test | Geprüftes Verhalten |
|---|---|
| `url_follows_tls_mode_and_listen_addrs` | Docker-Healthcheck: HTTP bei TLS_MODE off/both, sonst HTTPS; Loopback bei 0.0.0.0/::, sonst erste Adresse aus WEB_LISTEN_ADDRS |

## hostkeys

Datei: [`src/hostkeys.rs`](../../src/hostkeys.rs) – Host-Key-Speicher (TOFU)

| Test | Geprüftes Verhalten |
|---|---|
| `api_cert_tofu_learn_match_changed_forget` | Geräte-API: Zertifikat wird beim ersten Kontakt gemerkt, Änderung gemeldet, Verwerfen möglich; beschädigte Datei führt zu Fehler statt Neulernen |
| `fingerprint_format` | Fingerabdruck im SHA256-Format |
| `rdp_tofu_learn_match_mismatch_forget` | RDP-Zertifikat: lernen, wiedererkennen, Abweichung melden, vergessen |
| `ssh_forget_removes_only_matching_host` | Host-Key vergessen entfernt nur den passenden Host |

## https_redirect

Datei: [`src/https_redirect.rs`](../../src/https_redirect.rs) – HTTP→HTTPS-Umleitung auf demselben Port

| Test | Geprüftes Verhalten |
|---|---|
| `ca_paths_only` | Klartext-HTTP am HTTPS-Port: nur /ca.crt, /ca.der, /ca.crl und /ca/crl/* werden ausgeliefert, alles andere umgeleitet |
| `falls_back_to_local_address_without_host` | Umleitung ohne Host-Header nutzt die lokale Adresse |
| `redirects_to_https_with_host_and_path` | Umleitung auf https:// mit Host und Pfad |
| `rejects_injection_and_open_redirect` | Keine Header-Injektion und keine offene Umleitung |

## inventory

Datei: [`src/inventory.rs`](../../src/inventory.rs) – SQLite-Inventar: Migration, Diff-Speichern

| Test | Geprüftes Verhalten |
|---|---|
| `unreadable_rows_are_kept` | Unlesbare Zeilen im Inventar werden nie gelöscht |
| `writes_only_changes_and_throttles_last_seen` | Nur geänderte Geräte werden geschrieben, last_seen gedrosselt |

## macros

Datei: [`src/macros.rs`](../../src/macros.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `export_roundtrip` | Export als .txt, .json und ohne Endung lässt sich verlustfrei wieder importieren; Ordner-Pakete mit relativen Pfaden, mehrere Einträge nur als .json |
| `folder_normalize_and_rename` | Makro-Bibliothek: Ordnerpfade normalisieren (/ und \, Leerzeichen), .. und zu tiefe Pfade abgelehnt, Ordner umbenennen/verschieben |
| `import_json_forms` | Import als .json: einzelner Eintrag, Liste und exportiertes Paket; Befehle als Liste oder Text, Variablen als Liste oder Objekt, Ordner unter dem Zielordner; kaputtes JSON abgelehnt |
| `import_text_and_noext` | Import als Klartext (.txt, .sh, ohne Endung): Name aus dem Dateinamen (Versionsnummern bleiben), Kopfzeilen als Metadaten, #! macht ein Skript, JSON-Inhalt ohne Endung erkannt, leere Datei abgelehnt |
| `script_command_uses_shebang` | Skripte mit Shebang laufen als Here-Document über den genannten Interpreter, ohne Shebang in der Login-Shell; unsichere Shebang-Zeilen und die reservierte Ende-Zeile abgelehnt |
| `unique_names` | Gleiche Namen im selben Ordner bekommen beim Import „(2)“, „(3)“ … |
| `validate_macro_and_script` | Makro-Bibliothek: Makros werden getrimmt und ohne Leerzeilen gespeichert, Skripte behalten Einrückung; ungültige Art, leerer Inhalt und eingebaute/ungültige Variablennamen abgelehnt |

## manuals

Datei: [`src/manuals.rs`](../../src/manuals.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `classify_types` | Dateiart aus den ersten Bytes (PDF, ZIP/DOCX, PNG, JPG, MIB, Text); Webseiten werden abgelehnt |
| `dedupe_and_delete_keeps_shared_file` | Gleiche Datei wird nur einmal gespeichert und erst gelöscht, wenn kein Eintrag sie mehr nutzt |
| `detach_then_relink_on_load` | Sicherung ohne Handbücher trennt die Datei-Verweise; beim Start wieder verknüpft, wenn die Datei noch da ist, sonst „nicht vorhanden“ |
| `download_throttled_and_stored` | Download gegen lokalen Server: Bandbreite eingehalten, Datei gespeichert; Webseite und zu große Datei dauerhaft abgelehnt ohne Reste |
| `filename_from_headers_and_url` | Dateiname aus Content-Disposition (ohne Pfad) oder der Adresse (dekodiert) |
| `match_vendor_and_model` | Zuordnung nach Hersteller/Modell unabhängig von Groß-/Kleinschreibung und Leerzeichen; Modell-Einträge vor Herstellereinträgen |
| `orphans_and_tmp_removed_on_load` | Verwaiste Dateien und abgebrochene Downloads werden beim Start entfernt |
| `resolver_drops_names_pointing_to_this_host` | Handbuch-Download: Namen, die auf den Controller selbst zeigen, werden nicht aufgelöst |
| `settings_clamped_and_persisted` | Download-Einstellungen werden begrenzt und gespeichert; Speichergrenze greift |
| `throttle_math` | Bandbreitenbegrenzung: Wartezeit aus übertragenen Bytes und Rate |
| `url_rules` | Handbuch-Adressen: nur http/https, keine Zugangsdaten, kein Loopback/Link-Local/Multicast/localhost |
| `vendor_links_and_search` | Bekannte Hersteller-Support-Seiten nur bei ganzem Wort; Websuche-Adresse für den eigenen Browser |

## metrics

Datei: [`src/metrics.rs`](../../src/metrics.rs) – SNMP-Messwerte: Katalog, Raten, MIB-Gruppen

| Test | Geprüftes Verhalten |
|---|---|
| `counter_delta` | Zähler-Differenzen (auch Überlauf) ergeben Raten |
| `interop_collect` *(Interop, ignoriert)* | Messwerte gegen echten net-snmp-Agenten (v1/v2c/v3) – Stufe proto |
| `ptp_time_interval` | PTP-Zeitintervalle (RFC 8173) werden umgerechnet |
| `value_parsing` | SNMP-Werte werden in Zahlen umgewandelt |

## models

Datei: [`src/models.rs`](../../src/models.rs) – Datenmodell: sichere IDs

| Test | Geprüftes Verhalten |
|---|---|
| `safe_id_accepts_uuid` | Sichere IDs: UUIDs werden angenommen |
| `safe_id_rejects_paths_and_junk` | Sichere IDs: Pfade und Sonderzeichen werden abgelehnt |

## monitoring

Datei: [`src/monitoring.rs`](../../src/monitoring.rs) – Monitoring-Datenbank: Verdichtung, Aufbewahrung, Größengrenze

| Test | Geprüftes Verhalten |
|---|---|
| `alert_ack_and_escalation_resets_ack` | Quittierter Alarm bleibt quittiert, bis er von Warnung auf kritisch steigt (gilt dann als neu und zählt wieder im Alarm-Zeichen); der Vermerk zum Quittieren wird gespeichert und beim Eskalieren gelöscht |
| `availability_ongoing_outage_and_db` | Verfügbarkeit: andauernder Ausfall, Zustand seit, Gerät ohne Ausfälle und ohne Werte |
| `availability_outages_and_periods` | Verfügbarkeit: Ausfälle aus Roh- und Stundenwerten, Kennzahlen je Zeitraum (Ausfallzeit, MTTR, Abdeckung) |
| `outbox_retry_and_delivery` | Benachrichtigungs-Warteschlange: Wiederholung und Zustellung |
| `quick_stats_never_wait_for_a_busy_db` | Zustandsprüfung wartet nie auf eine belegte Monitoring-Datenbank (liefert die letzten Werte) |
| `retention_env_defaults` | Aufbewahrungsfristen aus Umgebungsvariablen |
| `size_limit_deletes_oldest_raw_values_first` | Größengrenze löscht zuerst die ältesten Rohwerte |
| `stats_vacuum_integrity_purge` | Statistik, VACUUM, Integritätsprüfung und Verlauf löschen |
| `traps_migration_query_and_retention` | Traps: Migration aus traps.jsonl, Abfrage, Aufbewahrung |
| `wal_samples_downsampling_and_retention` | Messwerte im WAL-Modus, Verdichtung auf Stundenwerte, Aufbewahrung |

## netif

Datei: [`src/netif.rs`](../../src/netif.rs) – Netzwerkschnittstellen: Art (LAN/WLAN/virtuell), Subnetz-Zuordnung

| Test | Geprüftes Verhalten |
|---|---|
| `iface_for_picks_matching_subnet` | Schnittstelle für eine Zieladresse wird über das passende Subnetz gefunden |
| `kind_from_sysfs_and_names` | Schnittstellenart (LAN/WLAN/virtuell) aus sysfs und Namen, Überschreiben per NETIF_KINDS |
| `lists_loopback` | Schnittstellenliste enthält lo |

## notify

Datei: [`src/notify.rs`](../../src/notify.rs) – Benachrichtigungs-Warteschlange (Mail/Webhook/Syslog), Backoff

| Test | Geprüftes Verhalten |
|---|---|
| `settings_defaults` | Standardwerte der Benachrichtigungen |
| `syslog_line_is_single_line` | Syslog-Zeile ist einzeilig (keine Zeilenumbrüche aus Meldungen) |

## oidc

Datei: [`src/oidc.rs`](../../src/oidc.rs) – OpenID Connect: PKCE, Token-Prüfung

| Test | Geprüftes Verhalten |
|---|---|
| `cache_reset_and_cookie_name` | OIDC: Zwischenspeicher wird geleert; Aussteller-Adresse und Cookie-Name werden bereinigt |
| `groups_come_from_configured_claim` | OIDC: Gruppen kommen aus dem eingestellten Claim (wörtlich oder als Pfad, Liste oder Text) |
| `pending_list_is_capped_and_drops_oldest` | OIDC: Liste begonnener Anmeldungen ist begrenzt, abgelaufene und älteste Einträge entfallen |
| `username_ignores_unverified_email_and_name` | Benutzername nicht aus unbestätigter E-Mail oder Anzeigenamen |

## pace

Datei: [`src/pace.rs`](../../src/pace.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `idle_wait_grows_after_inactivity` | Sitzungen: Wartezeit im Leerlauf steigt nach 2 s ohne Aktivität von 5 auf 25 ms |

## peer

Datei: [`src/peer.rs`](../../src/peer.rs) – Active-Active: Signatur, Verschlüsselung, Zuständigkeit, Konfig-Abgleich

| Test | Geprüftes Verhalten |
|---|---|
| `newer_ordering` | Konfigurationsstände (Lamport-Zähler) werden richtig geordnet |
| `owner_is_stable_and_splits` | Zuständiger Knoten je Gerät ist stabil und verteilt gleichmäßig |
| `peer_activity_rules` | Partner gilt nach 90 s ohne Lebenszeichen als ausgefallen |
| `response_signature_checks` | Antworten des Partners sind signiert; fehlende oder falsche Signatur, anderer Status oder veränderter Inhalt werden abgewiesen |
| `seal_roundtrip_and_aad` | Verschlüsselte Konfiguration (AES-GCM) mit Zusatzdaten |
| `signature_checks` | HMAC-Signatur, Zeitfenster und Wiederholungsschutz |
| `sync_guard_blocks_risky_merges` | Konfigurationsabgleich wird bei unterschiedlicher Version oder zwei befüllten, nie abgeglichenen Knoten angehalten (außer PEER_ADOPT) |
| `tls_verify_decision` | PEER_TLS_VERIFY: auto prüft nur bei gemeinsamer Root mit CA-Zertifikat des Partners, on erzwingt die Prüfung, off nie |

## platforms

Datei: [`src/platforms.rs`](../../src/platforms.rs) – Hersteller-Plattformen: Crestron, AMX/SVSI, Lightware, Matrox

| Test | Geprüftes Verhalten |
|---|---|
| `amx_beacons` | AMX-Beacons (UDP 9131) werden ausgewertet |
| `crestron_query_and_reply` | Crestron-Autodiscovery-Anfrage und -Antwort |
| `lw3_parsing` | Lightware-LW3-Antworten werden gelesen |
| `roles_from_models` | Rolle (Encoder/Decoder/Steuerung …) aus dem Modellnamen |
| `svsi_and_lw3_against_fake_devices` | SVSI- und LW3-Abfrage gegen simulierte Geräte |
| `svsi_model_serial_xml_discovery` | SVSI: Modell aus Seriennummer, XML-Antwort (N3510), Discovery-Paket |
| `svsi_status` | SVSI-getStatus wird gelesen |

## ports

Datei: [`src/ports.rs`](../../src/ports.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `alternates_skip_avoid_and_blocked` | Portwahl: Ausweichliste überspringt Ports verbreiteter Fremddienste (z. B. 8000) |
| `auto_off_keeps_port_and_reports` | Portwahl: PORT_AUTO=off behält den Port und meldet den Konflikt als ungelöst |
| `browser_blocked_web_port` | Portwahl: von Browsern gesperrter Port nur für die Weboberfläche ersetzt, SFTP darf ihn nutzen |
| `busy_port_moves_to_first_alternate` | Portwahl: belegter Port → erster freier Ausweichport des Dienstes (8081 Web, 6969 TFTP) |
| `collision_between_own_services` | Portwahl: zwei eigene Dienste auf demselben Port → der spätere weicht aus (Grund collision) |
| `fingerprint_only_changed` | Portwahl: Kennung der Anpassungen enthält nur geänderte Dienste |
| `free_port_kept` | Portwahl: freier eingestellter Port wird unverändert genutzt |
| `manual_free_port_respected` | Portwahl: von Hand gesetzter freier Port bleibt maßgeblich |
| `manual_privileged_port_falls_back_to_default` | Portwahl: von Hand gesetzter Port unter 1024 ohne Rechte → Standardport (Grund no_permission) |
| `nothing_free_unresolved` | Portwahl: kein freier Ausweichport → eingestellter Port, als ungelöst gemeldet |
| `previous_alternate_preferred` | Portwahl: Ausweichport vom letzten Start hat Vorrang (Geräte bleiben eingestellt) |
| `real_probe_detects_busy_ports` | Portwahl: Probebindung erkennt belegte TCP-/UDP-Ports und freigegebene wieder als frei |

## rng

Datei: [`src/rng.rs`](../../src/rng.rs) – Systemzufall (getrandom) für Schlüssel, Salze, Nonces

| Test | Geprüftes Verhalten |
|---|---|
| `fills_with_os_randomness` | Systemzufall: Puffer werden zufällig gefüllt, Ed25519-Schlüssel lassen sich mit der Systemquelle erzeugen |

## setup

Datei: [`src/setup.rs`](../../src/setup.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `detected_states` | Einrichtungsassistent: Status je Schritt aus den erkannten Einstellungen (erledigt, teilweise, offen, Hinweis) |
| `fresh_install_everything_open` | Einrichtungsassistent: frische Installation – zweiter Admin, Sicherung, E-Mail, Geräte und Überwachung sind offen |
| `manual_steps_and_flags` | Einrichtungsassistent: nur Hinweis-Schritte von Hand abhakbar; Nicht-mehr-zeigen, Abschließen und Zurücksetzen |
| `ports_step_needs_ack_of_current_changes` | Einrichtungsassistent: Schritt „Ports“ erledigt ohne Anpassung, sonst erst nach Bestätigung genau der aktuellen Anpassung |
| `progress_file_roundtrip_and_export_note` | Einrichtungsassistent: Fortschritt in setup-wizard.json gespeichert und gelesen; Download einer Sicherung wird vermerkt |
| `seen_is_stored_per_account` | Einrichtungsassistent: „schon gesehen“ je Admin-Konto am Server (kein Doppeleintrag), Zurücksetzen leert die Liste, alte Datei ohne Feld lädt |

## siem

Datei: [`src/siem.rs`](../../src/siem.rs) – SIEM-Export (Syslog/Webhook)

| Test | Geprüftes Verhalten |
|---|---|
| `syslog_escapes_newlines` | SIEM-Syslog maskiert Zeilenumbrüche |
| `syslog_format` | SIEM-Syslog-Format (RFC 3164) mit Schweregrad |

## snmp

Datei: [`src/snmp.rs`](../../src/snmp.rs) – SNMP-Client v1/v2c/v3: BER, USM, RFC-3414-Testvektoren, Traps

| Test | Geprüftes Verhalten |
|---|---|
| `ber_int_roundtrip` | BER-Kodierung von Ganzzahlen |
| `ber_oid_roundtrip` | BER-Kodierung von OIDs |
| `cipher_roundtrips` | SNMPv3-Verschlüsselung DES und AES-128 |
| `credentials_debug_hides_secrets` | Debug-Ausgaben zeigen keine SNMP-Geheimnisse |
| `garbage_is_rejected` | Kaputte SNMP-Pakete werden abgelehnt, ohne Absturz |
| `interop_net_snmp` *(Interop, ignoriert)* | SNMP v1/v2c/v3 (MD5/SHA/SHA-256/SHA-512, DES/AES) gegen echten net-snmp-Agenten – Stufe proto |
| `key_localization_rfc3414_vectors` | Schlüssel-Lokalisierung nach RFC-3414-Testvektoren |
| `localize_key_cache_matches_direct_derivation` | SNMPv3: zwischengespeicherte lokalisierte Schlüssel sind identisch mit der direkten Ableitung und hängen von Passwort und Engine-ID ab |
| `parser_survives_mutated_packets` | Robustheit: zufällig veränderte, gekürzte und verlängerte Trap-Pakete führen nie zum Absturz des Parsers |
| `v1_trap_generic_mapping` | SNMPv1-Traps werden auf v2-Trap-OIDs abgebildet |
| `v2c_get_against_fake_agent` | SNMPv2c-GET gegen simulierten Agenten |
| `v2c_trap_and_inform` | SNMPv2c-Trap und -Inform werden gelesen, Inform bestätigt |
| `v3_message_auth_and_priv_roundtrip` | SNMPv3-Nachricht mit Authentifizierung und Verschlüsselung |

## ssh_client

Datei: [`src/ssh_client.rs`](../../src/ssh_client.rs) – SSH-Client: Verbindungsaufbau, Bastion

| Test | Geprüftes Verhalten |
|---|---|
| `bridge_write_reports_real_errors` | Bastion-Brücke: echte Schreibfehler werden gemeldet |
| `bridge_write_survives_would_block_and_partial_writes` | Bastion-Brücke: Teil-Schreibvorgänge und „nicht bereit“ führen nicht zu Datenverlust |

## sshca

Datei: [`src/sshca.rs`](../../src/sshca.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `grant_combines_roles` | SSH-CA-Rollen: Principals aller Gruppen werden vereinigt, Adressbeschränkung und fester Befehl nur, wenn alle Rollen sie haben, Benutzername optional als Principal |
| `host_cert_is_trusted_only_for_own_ca_and_name` | Host-Zertifikat gilt nur, wenn es von der eigenen Host-CA stammt und den Gerätenamen enthält; sonst Vertrauen beim ersten Kontakt bzw. Ablehnung im strengen Modus |
| `import_and_public_key_parsing` | SSH-CA-Import vorhandener Schlüssel; öffentliche Schlüssel: Zertifikate, private Schlüssel und RSA unter 2048 Bit abgelehnt |
| `settings_validation` | SSH-CA-Einstellungen: Gültigkeiten in Grenzen, ungültige Principals/Adressen/unbekannte Gruppen abgelehnt |
| `setup_script_contains_requested_parts` | Einrichtungsskript enthält nur die gewählten Teile (TrustedUserCAKeys, HostCertificate, RevokedKeys), Prüfung mit sshd -t und Rücksicherung |
| `user_and_conn_certs_validate_against_ca` | SSH-Benutzer- und Verbindungszertifikate sind von der Benutzer-CA signiert, mit richtigen Principals, Laufzeit und Optionen |

## startgate

Datei: [`src/startgate.rs`](../../src/startgate.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `failure_shown_escaped_without_refresh` | Wartebetrieb nach fehlgeschlagener Sicherung: Fehler HTML-maskiert angezeigt, kein Neuladen, /health bleibt 200 |
| `health_ok_everything_else_blocked` | Wartebetrieb: /health 200 (auch unter Basis-Pfad), /healthz und API 503, Hinweisseite mit Neuladen, Connection: close |

## statusboard

Datei: [`src/statusboard.rs`](../../src/statusboard.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `demo_interfaces_are_simulated` | Statusanzeige: von Demo-Geräten genannte Schnittstellen erscheinen als simulierte Kacheln mit aktivem Link |
| `demo_labels_never_replace_own_ones` | Statusanzeige: LAN-Namen aus Demo-Szenarien ersetzen nie eigene Einträge, das erste Szenario behält eine Schnittstelle, nur Demo-Einträge tragen eine Markierung |
| `display_key_hash_and_allow_list` | Anzeige-Links: Schlüssel 64 Hex-Zeichen, nur Hash gespeichert, Adressliste (CIDR) geprüft und angewendet, Link-Zustand aus operstate/carrier |
| `iface_resolution_fixed_then_subnet` | Statusanzeige: Schnittstelle eines Geräts – fest eingestellt vor passendem lokalen Subnetz, Hostnamen ohne Zuordnung |
| `lan_names_and_vlans` | VLAN-Eingabe (Liste, Bereiche, 1–4094, Höchstzahl), Auswertung von /proc/net/vlan/config (Eltern- und VLAN-Schnittstelle), Übersicht nimmt LAN-Name und VLANs des Admins vor den erkannten |
| `overview_acked_alarms_level_ack_but_keep_state` | Statusanzeige: quittierte Alarme färben Gerät und Schnittstelle „quittiert“ (blau), der Zustand „nicht erreichbar“ bleibt; unerreichbar ohne quittierten Ausfall-Alarm bleibt rot, neue Warnung wieder gelb; Sortierung rot, gelb, quittiert |
| `overview_aggregates_per_interface` | Statusanzeige: Geräte und Alarme je Schnittstelle gezählt, Stufe (Störung bei Ausfall oder fehlendem Link), Gerät ohne passende Schnittstelle bzw. mit nicht vorhandener, Sortierung Störungen zuerst |
| `overview_filter_limits_interfaces_devices_and_alerts` | Statusanzeige: Schnittstellen-Filter des Anzeige-Links beschränkt Kacheln, Geräte und Alarme |

## statuswidgets

Datei: [`src/statuswidgets.rs`](../../src/statuswidgets.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `admin_widgets` | Betriebs-Widgets (Health, Cluster, Ausgang, Zertifikate, Firmware) sind nur für Admins |
| `alert_hist_buckets` | Alarm-Verlauf: Alarme der letzten 24 h landen im richtigen Stunden-Balken nach Stufe, ältere zählen nicht, quittierte werden gezählt |
| `default_layout_is_valid_and_known` | Standard-Widgets der Statusanzeige entsprechen der bisherigen Anzeige und sind alle im Katalog |
| `normalize_rejects_unknown_and_dedups` | Widget-Auswahl: unbekannte Widgets/Größen abgewiesen, doppelte entfernt, leere Liste = Standard |
| `pjlink_erst_parse` | PJLink-Fehlerstatus (ERST) des Projektor-Widgets wird richtig gelesen, ungültige Antworten verworfen |

## streams

Datei: [`src/streams.rs`](../../src/streams.rs) – 

| Test | Geprüftes Verhalten |
|---|---|
| `helper_zips` | Streams: Player-Helfer-ZIPs je System mit Installer, Ausführrechten und Zeilenenden passend zum System |
| `onvif_parsing_helpers` | Streams: ONVIF-Antworten auslesen (Media-Adresse, Profile, Stream-Adresse), WS-Security-Kopf, Benutzerdaten aus Adressen entfernt |
| `play_link_roundtrip` | Streams: avpilot-play-Link kodiert Adresse bzw. SDP und Namen verlustfrei |
| `sap_and_auto_merge` | Streams: SAP-Sitzungen werden übernommen und aktualisiert; Gerätesuche ersetzt nur Einträge derselben Quelle |
| `sdp_is_checked` | Streams: SDP-Beschreibung muss mit v=0 beginnen und darf höchstens 16 KiB groß sein |
| `urls_are_checked` | Streams: Adressen nur mit erlaubten Verfahren, ohne Leer-/Steuerzeichen, Anführungszeichen und Benutzername/Passwort; %-Kodierung geprüft |
| `vlc_playability` | Streams: VLC-Abspielbarkeit aus SDP-Formaten und Adresse (L24/H.264 ja, ST 2110-20/JPEG XS nein, gemischt teilweise, NDI nein) |

## sync

Datei: [`src/sync.rs`](../../src/sync.rs) – Sperren ohne Vergiftung (lk/rd/wr)

| Test | Geprüftes Verhalten |
|---|---|
| `poisoned_lock_stays_usable` | Gesperrte (vergiftete) Locks bleiben nutzbar |
| `reentrant_lock_panics_in_debug` | Erneutes Sperren derselben Sperre im selben Thread fällt in Debug-Builds sofort auf (statt die App zu verklemmen) |

## telnet

Datei: [`src/telnet.rs`](../../src/telnet.rs) – Telnet: IAC-Filter, Login-Erkennung

| Test | Geprüftes Verhalten |
|---|---|
| `literal_ff_and_nul` | Telnet: doppeltes IAC ergibt ein Datenbyte 0xFF |
| `negotiation_is_answered_and_removed_from_output` | Telnet: Options-Aushandlung wird beantwortet und aus der Terminal-Ausgabe entfernt |
| `sequences_split_across_reads` | Telnet: über mehrere Pakete geteilte Steuerfolgen werden richtig erkannt |
| `subnegotiation_ends_only_at_iac_se` | Telnet: Unterverhandlung endet erst bei IAC SE |
| `tail_keeps_the_end` | Telnet: Prompt-Erkennung behält die letzten 64 Zeichen |

## tftp

Datei: [`src/tftp.rs`](../../src/tftp.rs) – TFTP-Server: Anfragen, Pfade, Sitzungsgrenzen

| Test | Geprüftes Verhalten |
|---|---|
| `block_number_rolls_over` | TFTP: Datei mit mehr als 65535 Blöcken kommt vollständig an (Blocknummer zählt bei 0 weiter) |
| `cidr_matching` | TFTP-Freigabeliste (TFTP_ALLOW) |
| `packet_encoding` | TFTP-Pakete (DATA/ACK/ERROR/OACK) |
| `part_validation` | TFTP-Pfadteile werden geprüft (kein ../) |
| `rrq_parsing` | TFTP-Leseanfragen mit Optionen |
| `session_slots_are_limited_and_released` | TFTP-Sitzungen begrenzt (32, 4 je IP) und wieder freigegeben |
| `stale_ack_is_ignored_and_error_aborts` | TFTP: Ein altes, doppeltes ACK löst kein erneutes Senden aus; eine ERROR-Meldung des Clients beendet die Übertragung sofort |

## trapmail

Datei: [`src/trapmail.rs`](../../src/trapmail.rs) – Trap-Mails: Filter, Drosselung

| Test | Geprüftes Verhalten |
|---|---|
| `compose_and_validate` | Trap-Mail wird zusammengesetzt, Adressen geprüft |
| `filters` | Filter: Geräte, Trap-Muster, Ausschlüsse, nur verifizierte |
| `send_plain_smtp` | Versand über SMTP ohne TLS gegen lokalen Testserver |
| `starttls_required` | Bei STARTTLS-Pflicht kein Versand im Klartext |
| `throttling` | Mail-Drosselung (Minuten-Abstand und Höchstzahl je Stunde) |

## vault

Datei: [`src/vault.rs`](../../src/vault.rs) – Tresor: AES-GCM, Schlüsselableitung, Team-Schlüssel

| Test | Geprüftes Verhalten |
|---|---|
| `corrupt_files_are_never_overwritten` | Beschädigte Geheimnisdatei wird beiseitegelegt statt überschrieben; beschädigter Team-Schlüssel wird nie ersetzt |
| `device_secrets_encrypted` | Geräte-Geheimnisse liegen verschlüsselt auf der Platte |
| `encrypted_export_roundtrip_and_legacy_format` | Verschlüsselter Export/Archiv, auch altes Format |
| `export_uses_new_rounds_and_reads_old` | Verschlüsselte Exporte/Archive nutzen 600 000 Runden, unsinnige Rundenzahlen werden abgelehnt |
| `old_vault_file_names_migrated_only_when_unambiguous` | Alte Tresor-Dateinamen werden nur umbenannt, wenn sie eindeutig einem Benutzer gehören |
| `rekey_is_all_or_nothing` | Umschlüsseln ändert nichts, wenn ein Eintrag nicht lesbar ist; beim Passwortwechsel bleiben solche Einträge stehen |
| `roundtrip` | Tresor: verschlüsseln und entschlüsseln (AES-256-GCM) |
| `team_key_is_created_once_under_contention` | Team-Schlüssel entsteht bei gleichzeitigen Aufrufen genau einmal |
| `vault_names_unique_and_team_vault_separate` | Tresor-Dateinamen eindeutig („a b“ ≠ „a_b“); Benutzer „_team“ berührt den Team-Tresor nicht |

## vnc

Datei: [`src/vnc.rs`](../../src/vnc.rs) – VNC/RFB: Größenprüfungen, Kodierungen

| Test | Geprüftes Verhalten |
|---|---|
| `vnc::bounds_tests::rejects_huge_or_empty_framebuffer` | VNC: zu große oder leere Bildschirme werden abgelehnt |
| `vnc::bounds_tests::rejects_rect_outside_framebuffer` | VNC: Rechtecke außerhalb des Bildschirms werden abgelehnt |
| `vnc::bounds_tests::skip_bytes_consumes_exactly` | VNC: Überlesen großer Nachrichten verbraucht genau die angegebene Länge |
| `vnc::handshake_tests::unsupported_type_and_no_vnc` | VNC: nicht unterstützter Sicherheitstyp und Nicht-VNC-Gegenstelle werden abgelehnt |
| `vnc::handshake_tests::v33_server_decides_type` | VNC 3.3: Server gibt den Sicherheitstyp vor |
| `vnc::handshake_tests::v37_none_has_no_security_result` | VNC 3.7 ohne Passwort: kein SecurityResult erwartet |
| `vnc::handshake_tests::v38_none_reads_security_result` | VNC 3.8 ohne Passwort: SecurityResult wird gelesen |
| `vnc::handshake_tests::v38_none_rejected_shows_reason` | VNC 3.8 ohne Passwort: Ablehnung zeigt den Grund des Servers |
| `vnc::handshake_tests::v38_vnc_auth_and_wrong_password` | VNC 3.8 mit Passwort: Anmeldung und Meldung bei falschem Passwort |
| `vnc::handshake_tests::version_mapping` | VNC: Protokollversionen 3.3/3.7/3.8 (und Varianten) werden richtig zugeordnet |
