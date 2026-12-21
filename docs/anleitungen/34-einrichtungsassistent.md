# 34 · Einrichtungsassistent für Admins

Der **Einrichtungsassistent** zeigt Admins nach der ersten Anmeldung, unter welchen **Rahmenbedingungen**
AV Pilot läuft, und führt durch die **ersten Einstellungen**, die vor dem Produktivbetrieb erledigt sein
sollten. Bei jedem Schritt prüft die App selbst, ob er schon erledigt ist.

Diese Anleitung steht auch in der App: **F1** → **Anleitungen** → *Einrichtungsassistent*.

## Wann erscheint der Assistent?

- Nach dem Pflicht-Passwortwechsel (siehe [Anleitung 1](01-erste-anmeldung.md)) und danach bei jeder
  Anmeldung eines Admins, bis die Einrichtung **abgeschlossen** ist oder ein Admin **Nicht mehr automatisch
  anzeigen** wählt. Beides gilt für alle Admins.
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
4. **Später** schließt den Assistenten; bei der nächsten Anmeldung erscheint er wieder.
5. **Nicht mehr automatisch anzeigen**.
6. **Weiter** / **Zurück**; im letzten Schritt *Fertig* steht die Übersicht und **Einrichtung abschließen**.

## Die Schritte

| Schritt | Erledigt, wenn … | Öffnet |
|---|---|---|
| Rahmenbedingungen | Sie abgehakt haben | – |
| Zweiter Zugang | mindestens zwei aktive Admins (oder LDAP/SSO) und Zwei-Faktor für Ihr Konto; ohne Zwei-Faktor *begonnen* | Benutzer anlegen, Sicherheit |
| Sicherung außerhalb | eine Komplett-Sicherung heruntergeladen oder auf ein Archivziel kopiert wurde; nur angelegt = *begonnen* | Archiv → Sicherung |
| E-Mail für Alarme | E-Mail-Server, Empfänger und E-Mail bei Alarmen eingerichtet | Sicherheit → E-Mail-Server, Schwellwerte |
| Netzwerk und Ports | Sie abgehakt haben (zeigt ausgehende und eingehende Ports) | Statusanzeige (LAN-Namen, VLANs), Discovery |
| Geräte erfassen | mindestens ein Gerät im Inventar ist | Discovery, Gerät anlegen |
| Überwachung und Intervalle | mindestens ein Gerät überwacht wird und Schwellwert-Alarme an sind | Schwellwerte und Intervalle |
| SNMP-Traps | schon ein Trap empfangen wurde (Trap-Empfänger aus = nur Hinweis) | Traps und Trap-Einstellungen |
| Für den Dauerbetrieb | Sie abgehakt haben (NTP, Heartbeat, Zugriff, Speicher, Active-Active) | Einstellungen, Benutzer, Statusanzeige |

## Schritt mit erkanntem Status

![Schritt Zweiter Zugang](../bilder/92-einrichtung-schritt.png)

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
