# Bedienung: Symbolleiste und Tastenkürzel


## Symbolleiste

| Icon | Funktion |
|---|---|
| Seitenleiste | Seitenleiste ein- oder ausblenden |
| **+ Verbindung** | Neue Verbindung anlegen (Alt+N) |
| Schlüssel | SSH-Schlüssel erzeugen, importieren, auf Server kopieren; Reiter Zertifizierungsstelle (Admins) und SSH-CA (eigenes Zertifikat; Verwaltung Admins) |
| Netzwerkbaum | Fenster Geräte & Überwachung: Inventar, SNMP, Traps (Admins; andere nur lesen) und Reiter Discovery (Admins) |
| Blitz | Makros, Skripte & Multi-Exec: links die Bibliothek (Ordner, Import/Export, Freigabe), rechts Befehle, Makros und Skripte auf mehreren Geräten ausführen |
| Festplatte mit Pfeil | Firmware-Ablage, Download-Adressen, TFTP/SFTP je Schnittstelle; Installation auf Geräten und Installationsprotokoll (Admins) |
| Archivbox | Sicherung & Archiv: Komplett-Sicherung und App-Update (Admins), Export, Archive, Wiederherstellung |
| Schriftrolle | Logging: alle Aktivitäten der App (nur Admins) |
| Schild | Sicherheit: Konto, Benutzer und Gruppen, LDAP, SSO, E-Mail-Server, Audit-Log |
| Fragezeichen | Bedienungsanleitung (F1) |
| Zahnrad | Einstellungen: alle Parameter und Umgebungsvariablen (nur für Mitglieder einer Admin-Gruppe, sonst ausgeblendet) |
| **Abmelden** (rot) | Abmelden |
| Person mit Name | Benutzermenü: Darstellung (Hell / Dunkel / wie System), Sprache, Barrierefreiheits-Modus und Mein Konto (Passwort, 2FA, Datenexport) |

Die Icons sitzen immer in der Mitte der Leiste, links steht der Name, rechts das Benutzermenü und Abmelden. Jede Schaltfläche hat einen Tooltip. In schmalen Fenstern zeigen auch „Verbindung“ und „Abmelden“ nur ihr Icon, in sehr schmalen Fenstern steht links nur das Logo.

## Seitenleiste: Verbindungen und Geräte

Oben in der Seitenleiste wechseln zwei Reiter die Ansicht:

- **Verbindungen**: die gespeicherten SSH-, Telnet-, RDP- und VNC-Verbindungen in ihren Gruppen.
- **Geräte**: der Gerätebaum aus *Geräte & Überwachung* mit Status-Punkt und AV-Standard-Symbol. Die Auswahl
  darüber gruppiert nach Gruppe, AV-Standard, Status oder Hersteller (wie im Fenster). Der Filter (/) gilt für
  den sichtbaren Reiter. Der Baum lädt sich alle 30 Sekunden neu; ↻ lädt sofort, ⛶ öffnet *Geräte & Überwachung*.

Ein **Klick auf ein Gerät** öffnet die gespeicherte Verbindung mit derselben Adresse (bei mehreren zuerst die mit
dem im Reiter *Zugang* gewählten Protokoll). Gibt es keine, öffnet sich die Weboberfläche des Geräts, sonst eine aus
den Zugangsdaten vorbelegte neue Verbindung, sonst die Geräteansicht im Hauptfenster. Der Tooltip der Zeile
nennt die Aktion. Beim Überfahren erscheinen Schaltflächen für Verbindung, Weboberfläche, neue Verbindung und
**Gerätedaten im Hauptfenster** (Aktivitäts-Symbol, Strg+I): ein Tab mit Werten, Erreichbarkeit und Auswertung
der Verfügbarkeit (24 h, 7/30/90 Tage, Ausfälle), siehe [Anleitung 20](../anleitungen/20-geraeteansicht.md).
Das Gerät der aktiven Verbindung bzw. Geräteansicht ist markiert.

![Seitenleiste mit Reiter Geräte](../bilder/46-seitenleiste-geraete.png)

## Tastenkürzel

| Taste | Wirkung |
|---|---|
| F1 | Anleitung öffnen/schließen |
| / | Filter der Seitenleiste |
| Esc | Dialog schließen |
| Alt+N / Alt+G | Neue Verbindung / neue Gruppe |
| ↑ ↓, Enter | Verbindung in der Seitenleiste wählen und öffnen |
| Strg+E / Entf | Gewählte Verbindung bearbeiten / löschen |
| Enter / Strg+I | Reiter Geräte: Gerät verbinden / Gerätedaten im Hauptfenster anzeigen |
| Alt+1 … 9 | Tab direkt anspringen |
| Strg+Bild↑ / Bild↓ | Vorheriger / nächster Tab |

In Remote-Desktop-Tabs gehen alle Tasten an den entfernten Rechner. Druckbare Zeichen werden
layout-sicher als Unicode gesendet, Kombinationen als Hardware-Tastencodes (RDP: Scancodes, VNC: Keysyms).

---
[← Zurück zum Handbuch](../README.md)
