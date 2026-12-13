# 25 · Makros und Skripte in Multi-Exec

Wiederkehrende Befehlsfolgen und Skripte legen Sie in der **Bibliothek** ab, ordnen sie in Ordnern,
tauschen sie als Datei aus und führen sie mit Multi-Exec auf vielen Geräten gleichzeitig aus. Die
Anleitung steht auch in der App: **F1** → **Anleitungen** → *Makros & Skripte in Multi-Exec*.

Bibliothek und Ausführung sind ein Menüpunkt: Das Blitz-Symbol der Werkzeugleiste öffnet
**Makros, Skripte & Multi-Exec**, links die Bibliothek, rechts die Geräteauswahl und die Befehle.
(Bis v1.58.0 gab es dafür zwei Symbole.) Im Terminal schickt das Code-Klammern-Symbol einen Eintrag
an das Gerät (durchsuchbare Liste, nach Ordnern sortiert).

## Makro oder Skript?

| Art | Wie es läuft | Gut für |
|-----|--------------|---------|
| **Makro** | ein Befehl pro Zeile, Leerzeilen fallen weg | kurze Befehlsfolgen, Geräte-CLIs |
| **Skript** | unverändert als Ganzes (Einrückung, Leerzeilen, Here-Documents). Steht in der ersten Zeile `#!/bin/bash`, `#!/bin/sh` oder `#!/usr/bin/env python3`, läuft es über diesen Interpreter, sonst in der Login-Shell des Geräts | Schleifen, Bedingungen, Python |

Platzhalter: `{host}`, `{username}`, `{port}` setzt AV Pilot je Gerät ein. Eigene Platzhalter
`{NAME}` (Buchstaben, Ziffern, `_`) fragt Multi-Exec vor dem Ausführen ab. `${VAR}` in Skripten bleibt
eine Shell-Variable und wird nicht ersetzt.

## Bibliothek in Multi-Exec

![Bibliothek in Multi-Exec](../bilder/60-makro-bibliothek.png)

1. Werkzeuge: neues Makro/Skript, neuer Ordner, Dateien importieren, ganze Bibliothek exportieren.
2. Ordner (beliebig verschachtelt, z. B. `Crestron/NVX`). Ein Klick klappt auf und macht den Ordner
   zum Ziel für **Neu** und **Import**. Einträge und Ordner lassen sich per Drag & Drop verschieben.
3. Aktionen eines Eintrags: laden, bearbeiten, duplizieren, exportieren, löschen. Ein Schloss markiert
   Einträge, die jemand anderes freigegeben hat (nur ausführen und kopieren).
4. Der geladene Eintrag mit Ordner und Name.
5. Art: Makro oder Skript.
6. **Speichern** überschreibt Ihren geladenen Eintrag, **Speichern unter …** legt einen neuen an. Das
   Blatt-Symbol daneben leert das Feld für neue Befehle.
7. Werte für eigene Platzhalter, vorbelegt mit den Vorgaben des Eintrags.
8. Auf den ausgewählten Geräten ausführen.

## Makro oder Skript bearbeiten

![Makro oder Skript bearbeiten](../bilder/61-makro-bearbeiten.png)

1. Ordnerpfad, Ebenen mit `/` trennen; leer = oberste Ebene.
2. Art.
3. Inhalt.
4. Eigene Variablen, eine pro Zeile als `NAME=Vorgabe`.
5. Freigabe: Andere Benutzer sehen den Eintrag, dürfen ihn ausführen und kopieren, aber nicht ändern.
   Admins können die Freigabe zusätzlich auf Benutzergruppen beschränken.

Ohne Freigabe sieht einen Eintrag nur sein Besitzer (und Admins).

## Importieren und exportieren

![Export-Formate](../bilder/62-makro-export.png)

1. Exportformat eines Eintrags:
   - **.txt** – die Befehle mit Kopfzeilen (`# name: …`, `# description: …`, `# kind: …`,
     `# var: NAME=Vorgabe`), lässt sich wieder importieren und in jedem Editor bearbeiten.
   - **.json** – strukturiert: `name`, `folder`, `kind`, `description`, `commands`, `variables`.
   - **Ohne Endung** – nur der Inhalt, z. B. um ein Skript per SFTP auf ein Gerät zu legen.
2. **Importieren**: eine oder mehrere Dateien in den gewählten Ordner. `.json` darf ein einzelner
   Eintrag, eine Liste oder ein exportiertes Paket sein (Unterordner bleiben erhalten). Alles andere
   (`.txt`, `.sh`, ohne Endung) gilt als Klartext; eine erste Zeile `#!…` macht daraus ein Skript.
   Gleiche Namen im selben Ordner bekommen „(2)“. Max. 1 MB je Datei, 500 Zeilen / 64 KB je Eintrag.
3. **Alles exportieren** bzw. in einer Ordnerzeile **Ordner exportieren**: ein `.json`-Paket mit
   relativen Ordnerpfaden.

Beispiel einer importierbaren `.json`-Datei:

```json
{
  "name": "Stream umschalten",
  "folder": "Crestron/NVX",
  "kind": "macro",
  "description": "Encoder auf eine andere Quelle stellen",
  "commands": ["streamlocation {URL}", "showstatus"],
  "variables": [{ "name": "URL", "default": "rtsp://192.0.2.81/live.sdp" }]
}
```

## Wo die Bibliothek gespeichert wird

In `/data/store.json` – damit ist sie in der [Komplett-Sicherung](22-sicherung-und-update.md) und im
eigenen Datenexport (Sicherheit → Mein Konto) enthalten. Anlegen, Ändern, Löschen, Import und Export
stehen im Audit-Log.
