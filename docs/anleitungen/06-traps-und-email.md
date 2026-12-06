# 6 · SNMP-Traps empfangen und per E-Mail melden

Ein **Trap** ist eine Meldung, die ein Gerät von sich aus schickt, z. B. wenn ein Netzwerkport
ausfällt (`linkDown`), wieder da ist (`linkUp`) oder das Gerät neu startet (`coldStart`).
AV Pilot nimmt Traps an, speichert sie und schickt auf Wunsch eine E-Mail. Die Einstellungen
ändern nur Admins.

## Schritt 1: Trap-Empfänger einstellen

Öffnen Sie **Geräte & Überwachung** (Netzwerkbaum-Symbol) und klicken Sie auf das
**Regler-Symbol** über dem Gerätebaum.

![Trap-Empfänger-Einstellungen](../bilder/14-trap-einstellungen.png)

1. **Regler-Symbol**: öffnet die Trap-Einstellungen. Oben steht, auf welchem Port der Empfänger
   lauscht (Standard `udp/1162`).
2. **Globale Trap-Community** (optional): Traps mit dieser Community werden zusätzlich zu den
   Communities der einzelnen Geräte akzeptiert.

Standardmäßig speichert AV Pilot nur **verifizierte** Traps: Die Community bzw. der SNMPv3-Benutzer
muss zu einem Gerät im Inventar oder zur globalen Trap-Community passen. Mit **Auch nicht
verifizierte Traps speichern** nehmen Sie alles an (nicht empfohlen).

**Am Gerät** tragen Sie als Trap-Ziel die IP-Adresse des Controllers und Port **1162/udp** ein,
dazu dieselbe Community wie im Reiter SNMP. Wer den Standardport 162 braucht, veröffentlicht ihn
in Docker als `-p 162:1162/udp`. Für SNMPv3-Traps hinterlegen Sie denselben Benutzer samt
Passwörtern beim Gerät im Inventar (Reiter SNMP).

## Schritt 2: E-Mail-Benachrichtigung

Etwas weiter unten auf derselben Seite:

![E-Mail-Benachrichtigung: Server und Empfänger](../bilder/15-trap-email.png)

1. **Bei eingehenden Traps eine E-Mail senden** anhaken.
2. **SMTP-Server** und **Port** Ihres Mailservers.
3. **Verschlüsselung**: STARTTLS (587), TLS/SMTPS (465) oder keine (Port 25, nur im internen Netz); der Port wird passend gesetzt. Dazu die **Absender**-Adresse.
4. **SMTP-Benutzer** und **SMTP-Passwort**, falls der Server eine Anmeldung verlangt. Das Passwort
   wird verschlüsselt gespeichert und nie wieder angezeigt.
5. **Empfänger**: bis zu 10 Adressen, durch Komma getrennt. Alle Benutzer sehen, wer
   benachrichtigt wird.

Nutzt der Mailserver ein selbstsigniertes Zertifikat, haken Sie **Zertifikat des SMTP-Servers
nicht prüfen** an.

![E-Mail-Benachrichtigung: Filter, Drosselung, Test](../bilder/15b-trap-email-unten.png)

6. **Filter**: **Nur Traps mit** meldet nur Traps, deren Name oder OID einen der Einträge enthält
   (z. B. `linkDown, coldStart`); **Nie melden** schließt Traps aus (z. B. `authenticationFailure`).
   Leer = alle. **Nur verifizierte Traps melden** ist empfohlen.
7. **Drosselung**: höchstens eine Mail pro Gerät und Trap in *n* Minuten (Standard 5) und
   höchstens *m* Mails pro Stunde (Standard 20). Unterdrückte Traps werden in der nächsten Mail
   mitgezählt. Unter **Nur für diese Geräte** begrenzen Sie die Mails auf bestimmte Geräte
   (keine Auswahl = alle).
8. **Speichern**.
9. **Test-Mail senden** (erst speichern, dann testen). Darüber zeigt AV Pilot, wann zuletzt eine
   Mail verschickt wurde und gegebenenfalls den letzten Fehler.

## Traps ansehen

![Liste der empfangenen Traps](../bilder/16-traps.png)

1. **Traps** über dem Gerätebaum zeigt alle empfangenen Traps, die neuesten zuerst: Zeit, Gerät
   bzw. Absenderadresse, Trap-Name, Version und die mitgeschickten Daten (Varbinds). Verifizierte
   Traps tragen ein grünes Kennzeichen.

Darüber stehen die E-Mail-Empfänger und eine Zählung verworfener Traps (nicht verifiziert, ungültig,
Ratenlimit). **Aktualisieren** lädt neu, **Leeren** (nur Admins) löscht die Liste. Die Traps eines
einzelnen Geräts finden Sie in dessen Reiter **Traps**. Traps werden nach 90 Tagen gelöscht
(`TRAP_RETENTION_DAYS`).

---
[← 5 · Monitoring einrichten](05-monitoring-einrichten.md) · [Handbuch](../README.md) · Weiter: [7 · Datenbank-Wartung →](07-datenbank-wartung.md)
