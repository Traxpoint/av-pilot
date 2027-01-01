# 1 · Erste Anmeldung und Überblick

Nach der Installation (siehe [README](../../README.md#schnellstart-docker)) öffnen Sie
`https://<adresse-des-controllers>:8080` im Browser. Beim ersten Aufruf warnt der Browser vor dem
selbstsignierten Zertifikat; das ist erwartbar. Bestätigen Sie die Warnung einmalig oder hinterlegen
Sie ein eigenes Zertifikat (`TLS_CERT`/`TLS_KEY`, siehe [Konfiguration](../referenz/konfiguration.md)).

## Anmelden

![Anmeldedialog](../bilder/01-anmeldung.png)

1. **Benutzername** eingeben. Bei einer neuen Installation: `admin`.
2. **Passwort** eingeben. Bei einer neuen Installation: `password`.
3. Auf **Anmelden** klicken.

Ist für Ihr Konto 2FA eingerichtet, tragen Sie zusätzlich den sechsstelligen Einmalcode ein. Gibt es
einen Single-Sign-On-Anbieter, erscheint darunter **Mit SSO anmelden**.

## Startpasswort ersetzen

Beim ersten Login mit `admin` / `password` verlangt die App sofort ein eigenes Passwort. Vorher
lässt sich nichts anderes bedienen.

![Neues Passwort festlegen](../bilder/02-erster-passwortwechsel.png)

1. **Aktuelles Passwort**: `password`.
2. **Neues Passwort**: mindestens 8 Zeichen.
3. Das neue Passwort **wiederholen**.
4. Mit dem **Auge** blenden Sie die Eingabe für 30 Sekunden ein, um Tippfehler zu erkennen. Unter dem
   Wiederholungsfeld steht sofort, ob beide neuen Passwörter übereinstimmen.
5. **Passwort speichern und fortfahren**.

> **Tipp:** Legen Sie gleich einen zweiten Admin an ([Anleitung 8](08-benutzer-und-rollen.md)).
> Ein vergessenes Admin-Passwort kann nur ein anderer Admin zurücksetzen.

Danach öffnet sich für Admins der **Einrichtungsassistent** mit den ersten Schritten für den Betrieb
([Anleitung 34](34-einrichtungsassistent.md)).

## Das Hauptfenster

![Hauptfenster mit Symbolleiste und Seitenleiste](../bilder/04-hauptfenster.png)

1. **+ Verbindung**: neue SSH-, Telnet-, RDP- oder VNC-Verbindung ([Anleitung 2](02-verbindung-anlegen.md)).
2. **Netzwerkbaum**: Fenster Geräte & Überwachung mit Gerätebaum, Status, Verlauf und Traps ([Anleitung 3](03-geraet-anlegen.md), [5](05-monitoring-einrichten.md)) und dem Reiter **Discovery**, der Geräte im LAN sucht ([Anleitung 4](04-discovery-snmp.md)).
3. **Schild**: Sicherheit mit eigenem Konto, Passwort, 2FA sowie Benutzerverwaltung ([Anleitung 8](08-benutzer-und-rollen.md), [9](09-passwort-aendern.md)).
4. **Fragezeichen**: eingebaute Kurzanleitung (Taste **F1**).
5. **Filter** der Seitenleiste (Taste **/**): Verbindungen nach Name oder Adresse suchen.

Die übrigen Symbole sind Schlüssel (SSH-Schlüssel und Zertifizierungsstellen), Blitz (Makros,
Skripte & Multi-Exec: Bibliothek und Ausführung auf mehreren Geräten), Festplatte (Firmware-Ablage
und -Installation), Archiv (Sicherung und Export), für Admins außerdem Schriftrolle (Logging) und
Zahnrad (Einstellungen). Alle Symbole und Tastenkürzel listet die
[Bedienungsreferenz](../referenz/bedienung.md).

Rechts steht das **Benutzermenü** (Personen-Symbol mit Ihrem Namen): Darstellung hell, dunkel
oder wie System, Sprache, Barrierefreiheits-Modus und **Mein Konto** (Passwort, 2FA)
([Anleitung 30](30-persoenliche-einstellungen.md)).
Ganz rechts meldet Sie **Abmelden** (rot) ab.

## Kurzanleitung in der App

**F1** oder das Fragezeichen öffnet die eingebaute Bedienungsanleitung (in der Sprache der
Oberfläche: eigene Wahl im Benutzermenü, sonst die Sprache des Browsers). Der Reiter **Über** zeigt Version, Erstellungsdatum (Build) und Lizenz.

![Eingebaute Bedienungsanleitung](../bilder/23-hilfe.png)

---
[← Handbuch](../README.md) · Weiter: [2 · Verbindung anlegen →](02-verbindung-anlegen.md)
