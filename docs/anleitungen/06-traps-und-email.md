# 6 · SNMP-Traps empfangen und per E-Mail melden

Ein **Trap** ist eine Meldung, die ein Gerät von sich aus schickt, z. B. wenn ein Netzwerkport
ausfällt (`linkDown`), wieder da ist (`linkUp`) oder das Gerät neu startet (`coldStart`).
AV Pilot nimmt Traps an, speichert sie und schickt auf Wunsch eine E-Mail. Die Einstellungen
ändern nur Admins.

## Traps ansehen

Öffnen Sie **Geräte & Überwachung** (Netzwerkbaum-Symbol) und klicken Sie auf **Traps** über dem
Gerätebaum.

![Liste der empfangenen Traps](../bilder/16-traps.png)

1. **Traps** zeigt alle empfangenen Traps, die neuesten zuerst: Zeit, Gerät bzw. Absenderadresse,
   Trap-Name, Version und die mitgeschickten Daten (Varbinds). Verifizierte Traps tragen ein grünes
   Kennzeichen.
2. **Einstellungen** (nur Admins) öffnet die Trap-Einstellungen.

Darüber stehen die E-Mail-Empfänger und eine Zählung verworfener Traps (nicht verifiziert, ungültig,
Ratenlimit). **Aktualisieren** lädt neu, **Leeren** (nur Admins) löscht die Liste. Die Traps eines
einzelnen Geräts finden Sie in dessen Reiter **Traps**.

## Schritt 1: Trap-Empfang einstellen

![Trap-Einstellungen: Empfang](../bilder/14-trap-einstellungen.png)

Oben steht, auf welchem Port der Empfänger lauscht (Standard `udp/1162`).

1. **Globale Trap-Community** (optional): Traps mit dieser Community werden zusätzlich zu den
   Communities der einzelnen Geräte akzeptiert.
2. **Auch nicht verifizierte Traps speichern**: Standardmäßig speichert AV Pilot nur
   **verifizierte** Traps, d. h. die Community bzw. der SNMPv3-Benutzer muss zu einem Gerät im
   Inventar oder zur globalen Trap-Community passen. Mit diesem Haken nehmen Sie alles an (nicht
   empfohlen).

Darunter steht, wie lange empfangene Traps aufbewahrt werden (Standard 90 Tage, einstellbar über
`TRAP_RETENTION_DAYS`). **Zurück zu den Traps** führt wieder zur Liste.

**Am Gerät** (aufklappbar unter **Geräte einrichten**) tragen Sie als Trap-Ziel die IP-Adresse des
Controllers und Port **1162/udp** ein, dazu dieselbe Community wie im Reiter SNMP. Wer den
Standardport 162 braucht, veröffentlicht ihn in Docker als `-p 162:1162/udp`. Für SNMPv3-Traps
hinterlegen Sie denselben Benutzer samt Passwörtern beim Gerät im Inventar (Reiter SNMP).

## Schritt 2: E-Mail-Benachrichtigung

Etwas weiter unten auf derselben Seite:

![E-Mail-Benachrichtigung: Versand und Empfänger](../bilder/15-trap-email.png)

1. **Bei eingehenden Traps eine E-Mail senden** anhaken.
2. Hier steht, über welchen **E-Mail-Server** versendet wird. Ist noch keiner eingerichtet,
   erscheint ein Hinweis; der Knopf **E-Mail-Server** öffnet die Einstellung (siehe Schritt 3).
3. **Empfänger**: bis zu 10 Adressen, durch Komma getrennt. Alle Benutzer sehen, wer
   benachrichtigt wird.

![E-Mail-Benachrichtigung: Filter, Drosselung, Test](../bilder/15b-trap-email-unten.png)

4. **Filter**: **Nur Traps mit** meldet nur Traps, deren Name oder OID einen der Einträge enthält
   (z. B. `linkDown, coldStart`); **Nie melden** schließt Traps aus (z. B. `authenticationFailure`).
   Leer = alle. **Nur verifizierte Traps melden** ist empfohlen.
5. **Drosselung**: höchstens eine Mail pro Gerät und Trap in *n* Minuten (Standard 5) und
   höchstens *m* Mails pro Stunde (Standard 20). Unterdrückte Traps werden in der nächsten Mail
   mitgezählt. Unter **Nur für diese Geräte** begrenzen Sie die Mails auf bestimmte Geräte
   (keine Auswahl = alle).
6. **Speichern**.
7. **Test-Mail senden** (erst speichern, dann testen). Darüber zeigt AV Pilot, wann zuletzt eine
   Mail verschickt wurde und gegebenenfalls den letzten Fehler.

## Schritt 3: E-Mail-Server einrichten

Die Verbindung zum Mailserver ist keine Trap-Einstellung, sondern eine allgemeine Einstellung. Sie
steht unter **Sicherheit → E-Mail-Server (SMTP)** (Schild-Symbol in der Symbolleiste, nur Admins) oder
direkt über den Knopf **E-Mail-Server** in den Trap-Einstellungen.

![Sicherheit → E-Mail-Server](../bilder/15c-email-server.png)

1. **SMTP-Server** und **Port** Ihres Mailservers.
2. **Verschlüsselung**: STARTTLS (587), TLS/SMTPS (465) oder keine (Port 25, nur im internen Netz);
   der Port wird passend gesetzt. Dazu die **Absender**-Adresse.
3. **SMTP-Benutzer** und **SMTP-Passwort**, falls der Server eine Anmeldung verlangt. Das Passwort
   wird verschlüsselt gespeichert und nie wieder angezeigt; **Gespeichertes Passwort löschen**
   entfernt es.
4. **Speichern**.
5. **Test-Mail senden**: geht an die Trap-Empfänger oder an die Adresse im Feld davor.

Nutzt der Mailserver ein selbstsigniertes Zertifikat, haken Sie **Zertifikat des SMTP-Servers
nicht prüfen** an.

---
[← 5 · Monitoring einrichten](05-monitoring-einrichten.md) · [Handbuch](../README.md) · Weiter: [7 · Datenbank-Wartung →](07-datenbank-wartung.md)
