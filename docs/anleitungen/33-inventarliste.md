# 33 · Inventarliste nach Gruppen

Die **Inventarliste** zeigt alle Geräte aufgeschlüsselt nach ihren **Gruppennamen**: oben die Anzahl der
Geräte je Gruppe mit ihrem Zustand, darunter je Gruppe eine Tabelle. Die Liste lässt sich als **CSV**
(Excel, LibreOffice) speichern oder **drucken bzw. als PDF** ablegen, z. B. für Abnahmen, Wartungsverträge
oder die Inventur. Sie steht allen Angemeldeten zur Verfügung; Nicht-Admins sehen sie nur lesend.

Diese Anleitung steht auch in der App: **F1** → **Anleitungen** → *Inventarliste nach Gruppen*.

## Inventarliste öffnen

![Inventarliste nach Gruppen](../bilder/88-inventarliste.png)

1. **Inventar** im Fenster *Geräte & Überwachung* (Reiter *Geräte*) – öffnet die Liste rechts.
2. **Gruppe** – alle Gruppen oder nur eine; Untergruppen der gewählten Gruppe sind immer dabei. Geräte ohne
   Gruppe stehen unter „(ohne Gruppe)“.
3. **Aufschlüsselung** – *Jede Gruppe einzeln* zeigt jeden Gruppenpfad für sich (z. B. *Halle 1/FOH* und
   *Halle 1/Bühne*); *Nur oberste Ebene* fasst die Untergruppen zusammen (dann nur *Halle 1*).
4. **Filter** – wie im Gerätebaum: Name, Adresse, Gruppe, Hersteller, Modell, MAC, Standort oder AV-Standard.
5. **Geräte je Gruppe** – Anzahl der Geräte und wie viele davon *erreichbar*, *nicht erreichbar* oder *nicht
   geprüft* sind; unten die Summe über alle angezeigten Gruppen. Ein Klick auf eine Gruppe springt zu ihrer
   Tabelle.
6. **Tabelle je Gruppe** – die Geräte alphabetisch, mit Status-Punkt. Ein Klick auf eine Zeile öffnet das
   Gerät im Fenster.

## Spalten wählen, exportieren und drucken

![Spalten, CSV-Export und Drucken](../bilder/89-inventar-export.png)

1. **Spalten** – voreingestellt sind Name, Adresse, Typ, Hersteller, Modell, Standort, MAC-Adresse und Status.
   Zuschalten lassen sich AV-Standards, Firmware, Seriennummer (beide aus der Hersteller-Erkennung, z. B.
   Crestron, AMX, Lightware), Schnittstelle, Zuletzt gesehen und Notizen. Die Auswahl merkt sich der Browser.
2. **CSV** – speichert genau die angezeigte Liste (Gruppe, Aufschlüsselung, Filter, Spalten) als
   `av-pilot-inventar-<Datum>.csv`: Semikolon als Trennzeichen und UTF-8 mit Byte-Order-Mark, damit Excel
   Umlaute richtig zeigt. Erste Spalte ist die Gruppe; bei *Nur oberste Ebene* folgt der volle Gruppenpfad,
   damit sich in Excel weiter filtern lässt. Werte, die mit `=`, `+`, `-` oder `@` beginnen, bekommen ein
   führendes `'`, damit Excel sie nicht als Formel ausführt.
3. **Drucken / PDF** – öffnet den Druckdialog des Browsers mit einer eigenen Druckansicht im DIN-A4-Hochformat
   (Rand links 2 cm, rechts 1,5 cm, zum Abheften):
   - **Deckblatt** mit Logo, Titel, Stand (Datum, Anzahl Geräte und Gruppen), gewählter Gruppe/Filter, Kennzahlen
     (erreichbar, nicht erreichbar, nicht geprüft) und Zustandsbalken;
   - **Verzeichnisse am Anfang**: 1. *Geräte je Gruppe* mit Gruppen-Nr., Anzahl und Zustandsbalken, 2. *Geräteverzeichnis
     A–Z* – jedes Gerät mit Adresse und Gruppen-Nr. (nicht erreichbare mit ✕), so findet man ein Gerät über den Namen;
   - 3. *Geräte je Gruppe im Einzelnen*: je Gruppe ein Abschnitt mit Nr. und Pfad, Zebrazeilen und farbigem Status
     (✓/✕/? mit Text, auch schwarz-weiß lesbar);
   - **Logo, Titel und Seitenzahl** („Seite x / y“) auf jeder Seite außer dem Deckblatt. Für ein PDF im Druckdialog **Als PDF speichern** wählen.

Die Liste nutzt die Daten, die die App ohnehin hat (Geräte-Inventar und letzter Status); sie fragt keine
Geräte ab. Den Gruppennamen eines Geräts legen Admins im Gerät unter **Gruppe** fest (Pfad mit `/`, siehe
[Anleitung 3](03-geraet-anlegen.md)).
