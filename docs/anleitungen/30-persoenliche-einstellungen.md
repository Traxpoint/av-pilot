# 30 · Sprache, Farbschema und Barrierefreiheit festlegen

Jeder Benutzer legt fest, in welcher Sprache, mit welchem Farbschema (hell/dunkel/wie System)
und ob im **Barrierefreiheits-Modus** AV Pilot für ihn erscheint. Die Einstellung hängt am **Benutzerkonto**:
Sie gilt in jedem Browser und auf jedem Rechner, an dem Sie sich anmelden.

![Benutzermenü: Darstellung, Sprache, Barrierefreiheit und Mein Konto](../bilder/72-persoenlich.png)

Alles Persönliche steht im **Benutzermenü** ganz rechts in der Kopfleiste (Personen-Symbol mit
Benutzername). Ein Klick oder Enter öffnet es:

1. **Benutzermenü** öffnen.
2. **Darstellung**: *Hell*, *Dunkel* oder *Wie System* (folgt dem Betriebssystem). Wirkt sofort;
   mit den Pfeiltasten wechseln.
3. **Sprache**: eine der elf Oberflächensprachen (Deutsch, English, Français, Italiano, Polski,
   Español, Čeština, Dansk, Svenska, Suomi, Nederlands) oder *Sprache des Browsers* (Standard, folgt
   der Spracheinstellung des Browsers). Die Seite lädt sofort in der neuen Sprache neu und öffnet das
   Benutzermenü wieder. Sind Verbindungen offen, fragt AV Pilot vorher (**Jetzt neu laden**), weil das
   Neuladen sie trennt; sonst gilt die Sprache beim nächsten Laden.
4. **Barrierefreiheits-Modus** an/aus (siehe unten).
5. **Mein Konto: Passwort, Zwei-Faktor, Datenexport …** öffnet Sicherheit → Mein Konto (nur mit
   Benutzerkonten).

Esc oder ein Klick daneben schließt das Menü. Alles wird am Konto gespeichert (bei offenem Zugang
nur im Browser).

## Barrierefreiheits-Modus

Für Menschen mit Sehbehinderung, mit Screenreader oder ohne Maus. Eingeschaltet gilt:

- **Hohe Kontraste** in hellem und dunklem Design (Text mindestens 4,5 : 1, meist über 7 : 1),
  deutliche Ränder an Eingabefeldern, dicker Fokusrahmen.
- **Terminal für Screenreader**: SSH- und Telnet-Ausgaben werden von NVDA, JAWS, Orca oder
  VoiceOver vorgelesen (gilt auch im abgelösten Terminalfenster); der Cursor blinkt nicht.
- **Knöpfe immer sichtbar**: Bearbeiten, Löschen und SFTP in der Verbindungsliste erscheinen nicht
  erst beim Überfahren mit der Maus.
- **Größere Klickflächen** (mindestens 28 × 28 Pixel) für kleine Symbolknöpfe.
- **Zustand auch über die Form**: erreichbar = Kreis, gestört = Raute, unbekannt = Ring.
- **Keine Animationen**, Links unterstrichen.
- **Tastatur**: Dialoge setzen den Fokus hinein, halten ihn beim Tabben im Dialog und geben ihn
  beim Schließen an den auslösenden Knopf zurück. Die Reiter offener Sitzungen sind per Tab
  erreichbar (←/→ wechseln, Enter springt in die Sitzung, Entf schließt).

Der Modus wirkt nur für Benutzer, die ihn einschalten. Für alle gilt nur, was man nicht sieht:
Dialoge, Felder und Reiter sind für Screenreader benannt, Meldungen werden angesagt. RDP- und
VNC-Sitzungen zeigen das Bild eines fremden Rechners und können nicht vorgelesen werden.

## Gut zu wissen

- Nach der Anmeldung übernimmt AV Pilot die Werte des Kontos. Ein anderer Benutzer am selben
  Browser bekommt nach seiner Anmeldung seine eigenen Einstellungen.
- Bei **offenem Zugang** (keine Benutzerkonten eingerichtet) bleiben die Einstellungen nur im
  jeweiligen Browser.
- Gilt auch für LDAP- und SSO-Benutzer; die Werte liegen mit dem Konto in `auth.json` und sind in
  Sicherungen enthalten.

---
[← 29 · AV Pilot und der NETGEAR Align AppHub](29-align-apphub.md) · [Handbuch](../README.md)
