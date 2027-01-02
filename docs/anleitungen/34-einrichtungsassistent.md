# 34 · Einrichtungsassistent für Admins

Der **Einrichtungsassistent** zeigt Admins nach der ersten Anmeldung, unter welchen **Rahmenbedingungen**
AV Pilot läuft, und führt durch die **ersten Einstellungen**, die vor dem Produktivbetrieb erledigt sein
sollten. Bei jedem Schritt prüft die App selbst, ob er schon erledigt ist.

Diese Anleitung steht auch in der App: **F1** → **Anleitungen** → *Einrichtungsassistent*.

## Wann erscheint der Assistent?

- Von selbst **einmal je Admin-Konto**: nach dem Pflicht-Passwortwechsel (siehe
  [Anleitung 1](01-erste-anmeldung.md)) bzw. bei der ersten Anmeldung eines weiteren Admins. AV Pilot merkt
  sich das am Konto, ein anderer Browser oder Rechner öffnet ihn also nicht erneut.
- Danach zeigt die **Startseite** die offenen Schritte mit **Einrichtung fortsetzen**, bis die Einrichtung
  **abgeschlossen** ist oder ein Admin **Nicht mehr automatisch anzeigen** wählt. Beides gilt für alle Admins.
- Nach einer neuen **automatischen Port-Anpassung** öffnet er sich einmal mit dem Schritt *Ports der Dienste*,
  bis ein Admin sie bestätigt.
- Jederzeit über **Einstellungen** (Zahnrad) → **Weitere Einstellungen in der App** → **Einrichtungsassistent**.
- Benutzer ohne Admin-Rechte sehen den Assistenten nie.

## Rahmenbedingungen

![Einrichtungsassistent mit Rahmenbedingungen](../bilder/91-einrichtungsassistent.png)

1. **Schritte** mit Status: *erledigt* (grün), *begonnen* (orange), *offen* (rot). Ein Klick öffnet den Schritt.
2. **Rahmenbedingungen**, aus der laufenden App ermittelt:
   - **Aufruf**: als App hinter dem Align Controller (HTTPS macht der Controller) oder eigener Webserver.
   - **Netzwerk**: Host-Netz oder eigenes Container-Netz; im Container-Netz entfallen die Erkennung per
     Multicast, TFTP/SFTP je Netzwerkkarte und automatische Download-Adressen.
   - **Geräte**: Anzahl und feste Obergrenze (500).
   - **Speicher**: freier und belegter Platz im Datenverzeichnis; empfohlen sind 10 GiB.
   - **Arbeitsspeicher** (nur als App): mindestens 256 MiB vorsehen.
   - **Anmeldungen**: Leerlauf- und Höchstdauer der Sitzungen.
   - **Updates**: immer die installierte App aktualisieren, nie löschen und neu installieren.
   - **Lizenz** (nur als App): AV Pilot ist lizenzfrei, der Align Controller braucht nach der Testphase
     seine eigene Lizenz.
3. Schritte ohne erkennbaren Zustand (Rahmenbedingungen, Netzwerk, Dauerbetrieb) **haken Sie selbst ab**.
4. **Später** schließt den Assistenten; die Startseite zeigt die offenen Schritte weiter an.
5. **Nicht mehr automatisch anzeigen**.
6. **Weiter** / **Zurück**; im letzten Schritt *Fertig* steht die Übersicht und **Einrichtung abschließen**.

## Die Schritte

| Schritt | Erledigt, wenn … | Öffnet |
|---|---|---|
| Rahmenbedingungen | Sie abgehakt haben | – |
| Zweites Admin-Konto | mindestens zwei aktive Admins (oder LDAP/SSO) und Zwei-Faktor für Ihr Konto; ohne Zwei-Faktor *begonnen* | Benutzer anlegen, Sicherheit |
| Sicherung außerhalb | eine Komplett-Sicherung heruntergeladen oder auf ein Archivziel kopiert wurde; nur angelegt = *begonnen* | Archiv → Sicherung |
| E-Mail für Alarme | E-Mail-Server, Empfänger und E-Mail bei Alarmen eingerichtet | Sicherheit → E-Mail-Server, Schwellwerte |
| Netzwerk und Ports | Sie abgehakt haben (zeigt ausgehende und eingehende Ports) | Statusanzeige (LAN-Namen, VLANs), Discovery |
| Ports der Dienste | kein Port angepasst werden musste – oder Sie die aktuellen Anpassungen bestätigt haben | Einstellungen |
| Geräte erfassen | mindestens ein Gerät im Inventar ist | Discovery, Gerät anlegen |
| Überwachung und Intervalle | mindestens ein Gerät überwacht wird und Schwellwert-Alarme an sind | Schwellwerte und Intervalle |
| SNMP-Traps | schon ein Trap empfangen wurde (Trap-Empfänger aus = nur Hinweis) | Traps und Trap-Einstellungen |
| Für den Dauerbetrieb | Sie abgehakt haben (NTP, Heartbeat, Zugriff, Speicher, Active-Active) | Einstellungen, Benutzer, Statusanzeige |

## Ports der Dienste (automatische Portwahl)

![Schritt Ports der Dienste](../bilder/96-einrichtung-ports.png)

1. **Ports je Dienst**: eingestellter und tatsächlicher Port; geänderte Ports in Orange mit Zeitpunkt.
2. **Grund und was zu tun ist**, in einfacher Sprache (hier: TFTP-Port von einer anderen App belegt).
3. **Warum AV Pilot nicht die üblichen Ports nutzt** (aufklappen): Ports unter 1024 brauchen
   Administratorrechte, AV Pilot läuft aus Sicherheitsgründen ohne sie.

Andere Apps auf dem Align Controller oder auf einem anderen Linux-System können dieselben Ports nutzen wie
AV Pilot (Weboberfläche, TFTP, SFTP, SNMP-Traps). Beim Start prüft AV Pilot deshalb jeden Port und nimmt bei
einem Konflikt automatisch den **bestmöglichen freien Port**:

1. den eingestellten Port, solange er frei ist,
2. den Ausweichport vom letzten Start (Geräte, die schon darauf eingestellt sind, funktionieren weiter),
3. die üblichen Ausweichports des Dienstes (z. B. 8081 für die Weboberfläche, 6969 für TFTP, 10162 für Traps),
4. einen kleinen Bereich dahinter. Ports unter 1024 und Ports verbreiteter Fremddienste (Datenbanken,
   Fernwartung) werden dabei nie gewählt.

Gründe, die der Schritt in einfacher Sprache nennt:

| Grund | Bedeutung |
|---|---|
| belegt | eine andere App nutzt den Port schon |
| Administratorrechte | Ports unter 1024 dürfen nur Programme mit Administratorrechten öffnen; AV Pilot läuft aus Sicherheitsgründen ohne sie |
| doppelt | zwei Dienste von AV Pilot sind auf denselben Port eingestellt |
| vom Browser gesperrt | Browser öffnen bestimmte Ports (z. B. 6000, 6667, 10080) aus Sicherheitsgründen nicht – nur für die Weboberfläche |

Zu jedem Dienst steht außerdem, warum AV Pilot schon im Standard nicht die üblichen Ports 443/80, 22, 69 und 162
verwendet, und **was zu tun ist**, wenn ein Port sich geändert hat (z. B. an den Geräten das Trap-Ziel anpassen).
Firmware-Aufträge und die Download-Adressen im Firmware-Dialog nutzen den neuen Port automatisch.

- **Ports selbst festlegen** bleibt jederzeit möglich: Einstellungen → `PORT`, `TLS_PORT`, `TFTP_SERVER_PORT`,
  `SFTP_SERVER_PORT`, `SNMP_TRAP_PORT`. Ein von Hand eingestellter Port bleibt gültig, solange er frei ist.
- **Automatische Portwahl abschalten:** `PORT_AUTO=off`. Dann gelten genau die eingestellten Ports; ein Konflikt
  steht nur hier und im App-Log. Ist der Port der Weboberfläche belegt, beendet sich AV Pilot mit einer
  Fehlermeldung und Exit-Code 1 (systemd/Docker zeigen das an).
- Gilt ein anderer Port als beim letzten Bestätigen, ist der Schritt wieder **offen** und der Assistent erscheint
  bei der nächsten Anmeldung eines Admins erneut bei diesem Schritt – auch wenn „nicht mehr automatisch anzeigen“
  gewählt ist.
- Läuft die App im eigenen Container-Netz des Controllers, sieht sie Belegungen anderer Apps nicht; welche Ports
  von außen zu ihr führen, legt dort der Controller fest.

Das Ergebnis steht in `/data/ports.json`; Anpassungen stehen im App-Log (`ports.changed`, `ports.conflict`).

## Schritt mit erkanntem Status

![Schritt Zweites Admin-Konto](../bilder/92-einrichtung-schritt.png)

1. **Status** des Schritts.
2. **Kennzahlen**; Werte in Orange fehlen noch.
3. **Knöpfe** öffnen den passenden Dialog.
4. **Erneut prüfen** liest den Zustand neu, z. B. nachdem Sie in einem anderen Browser etwas geändert haben.

## Zurück zum Assistenten

![Leiste Zurück zum Assistenten](../bilder/93-einrichtung-leiste.png)

1. Öffnet ein Knopf einen Dialog, bleibt unten links die Leiste **Zurück zum Assistenten**. Sie bringt Sie
   zum selben Schritt, mit neu geprüftem Status.

Der Fortschritt steht in `/data/setup-wizard.json` und ist Teil der Komplett-Sicherung. Abschließen
und „nicht mehr anzeigen“ stehen im Audit-Log (`setup.wizard`).
