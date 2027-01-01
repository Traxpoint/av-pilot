# 36 · Übersicht, Suche und schnelle Bedienung

Seit Version 1.93 zeigt AV Pilot den Zustand der Geräte schon auf der Startseite und führt an vielen
Stellen deutlicher durch die Arbeit. Diese Anleitung fasst die Hilfen zusammen.

## Zustand auf einen Blick

![Startseite mit Zustandszeile, Kennzahlen und Geräten mit Störung](../bilder/96-uebersicht.png)

- **Startseite:** Solange kein Reiter offen ist, steht dort eine Zustandszeile (grün „Alle Geräte in
  Ordnung“, gelb „Warnung“, rot „Störung“), darunter Kennzahlen (Geräte, erreichbar, nicht
  erreichbar, offene Alarme) und die Liste der Geräte mit Störung. Ein Klick auf ein Gerät öffnet
  seine Geräteansicht als Reiter. Dieselbe Übersicht steht in diesem Fenster, solange kein
  Gerät gewählt ist.
- **Browser-Tab:** Die Zahl der offenen, noch nicht quittierten Alarme steht vor dem Titel, zum
  Beispiel „(2) AV Pilot“. Im Benutzermenü lässt sich zusätzlich **Benachrichtigung und Ton bei neuen
  Alarmen** einschalten.
- **Gerätebaum:** Jede Gruppe zeigt, wie viele ihrer Geräte gestört sind. Zwei Schalter über dem
  Baum stellen **Störungen zuerst** (Standard) und **Nur Störungen** ein.
- **Statusanzeige:** Der Bildschirm-Knopf in der Kopfleiste öffnet die Statusanzeige in einem neuen
  Tab.

## Alarme

- Ein Ausfall steht in Klartext („nicht erreichbar“) statt als Zahl.
- Über der Alarmliste: **Filter**, Auswahl der **Schwere**, ein Feld für einen **Vermerk** (zum
  Beispiel „Techniker ist unterwegs“, höchstens 200 Zeichen) und **Alle sichtbaren quittieren**. Der
  Vermerk wird beim Quittieren gespeichert und steht danach in der Alarmliste und in der
  Statusanzeige.

## Meldungen

- Erfolgsmeldungen verschwinden nach einigen Sekunden, **Fehlermeldungen bleiben stehen**, bis Sie
  sie schließen.
- Die **Glocke** oben rechts zeigt die letzten Meldungen dieser Sitzung.
- Vor dem Ende der Anmeldung (spätestens nach 7 Tagen) warnt AV Pilot rechtzeitig.
- Schlägt eine Verbindung fehl (SSH, Telnet, RDP oder VNC), steht die Ursache in Klartext im Reiter, mit den Knöpfen **Erneut
  verbinden** und **Verbindung bearbeiten**.

## Suche und Kopfleiste

![Suche über alles mit Strg+K](../bilder/97-suche.png)

- **Strg+K** (oder die Lupe) öffnet die Suche über Verbindungen, Geräte, Funktionen und
  Anleitungen. Pfeiltasten wählen, Eingabe öffnet, Esc schließt.
- In breiten Fenstern (ab etwa 1500 px) tragen die Symbole der Kopfleiste eine Beschriftung. In
  sehr schmalen Fenstern stehen alle Funktionen im Menü **Weitere Funktionen** (drei Punkte).
- **F1** und das Fragezeichen in den Dialogen öffnen die Anleitung, die zur aktuellen Stelle passt.

## Geräte und Verbindungen

![Gerätebaum mit Sammelzustand und Mehrfachauswahl](../bilder/98-mehrfachauswahl.png)

- **Gerät anlegen:** Name und Adresse sind Pflichtfelder. Die Gruppe lässt sich aus den vorhandenen
  Gruppen wählen, die AV-Standards sind eingeklappt.
- **Mehrere Geräte auf einmal:** Der Schalter **Mehrere Geräte auswählen** über dem Baum zeigt
  Ankreuzfelder. Für die Auswahl gibt es **Gruppe ändern**, **Alarme 1 h stumm**, **Stumm aufheben**
  und **Löschen**.
- **Löschen mit Bedenkzeit:** Gelöschte Verbindungen, Verbindungsgruppen und Geräte verschwinden sofort aus der Liste,
  werden aber erst nach 8 Sekunden wirklich gelöscht. Bis dahin holt **Rückgängig** sie zurück.
  Wer sich in dieser Zeit abmeldet oder den Tab schließt, löscht sofort. Benutzer, Benutzergruppen
  und Schlüssel werden nach der Rückfrage immer sofort gelöscht.
- **Verbindung duplizieren:** Im Dialog einer vorhandenen Verbindung legt **Duplizieren** eine Kopie
  an. Ein gespeichertes Passwort muss neu eingegeben werden.
- **Zuletzt benutzte Verbindungen** stehen auf der Startseite.

## Einstellungen, Tabellen, Sicherung

- **Einrichtungsassistent:** Er öffnet sich nur beim ersten Mal von selbst. Danach erinnert die
  Startseite an offene Schritte. Jeder Schritt ist als **Wichtig**, **Empfohlen** oder **Optional**
  gekennzeichnet.
- **Einstellungen:** Jede Zeile beginnt mit der Beschreibung in Klartext, der Name der
  Umgebungsvariable steht klein darunter. Die Datenbank-Ansicht führt mit einem Knopf direkt zu den
  Einstellungen für Aufbewahrung und Größe.
- **Schwellwerte & Alarme** sind in Reiter gegliedert.
- **Tabellen** (Alarme, Traps, Inventar, Datenbank) lassen sich per Klick auf den Spaltenkopf
  sortieren, die Trap-Liste hat einen Filter. Bekannte OIDs in Traps stehen mit Namen da, zum
  Beispiel `ifOperStatus.1 = down (2)`.
- **Sicherung:** Die Komplett-Sicherung steht als Empfehlung oben, Export und Import einzelner
  Verbindungen unter **Erweitert**.
