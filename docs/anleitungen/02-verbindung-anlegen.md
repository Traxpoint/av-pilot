# 2 · Verbindung anlegen (SSH, Telnet, RDP, VNC)

Eine **Verbindung** ist ein gespeicherter Zugang zu einem Gerät: Adresse, Protokoll und
Zugangsdaten. Sie erscheint in der Seitenleiste und öffnet sich per Klick in einem Tab.

> Verbindungen (für die tägliche Arbeit am Gerät) und **Geräte** im Inventar (für die
> Überwachung) sind zwei verschiedene Dinge. Aus einem Gerät lässt sich mit einem Klick eine
> Verbindung erzeugen, siehe [Anleitung 3](03-geraet-anlegen.md#zugang-hinterlegen).

## Schritt für Schritt

Klicken Sie in der Symbolleiste auf **+ Verbindung** (oder drücken Sie **Alt+N**).

![Dialog „Neue Verbindung“](../bilder/05-verbindung-anlegen.png)

1. **Name**: wie die Verbindung in der Seitenleiste heißen soll, z. B. „Stagebox FOH (SSH)“.
2. **Protokoll**: SSH (Terminal und Dateien per SFTP), RDP oder VNC (Remote-Desktop) oder Telnet.
   Der Port wird passend vorbelegt (22, 3389, 5900, 23).
3. **Gruppe**: Ordner in der Seitenleiste. Mit **+** daneben legen Sie direkt eine neue Gruppe an.
4. **Host**: IP-Adresse oder Name des Geräts.
5. **Benutzername** für die Anmeldung am Gerät.
6. **Passwort** (oder bei SSH **Schlüssel** wählen). Es wird verschlüsselt in Ihrem persönlichen
   Tresor gespeichert; auch Admins können es nicht lesen.
7. **Verbindung testen** speichert die Angaben und prüft Erreichbarkeit und Anmeldung. Der Dialog
   bleibt offen, sodass Sie bei einem Fehler gleich nachbessern können.
8. **Speichern**.

Weitere Felder im Dialog:

- **Schnittstelle**: bindet die Verbindung an ein bestimmtes LAN des Controllers (Multi-LAN).
- **Bastion / ProxyJump**: SSH über einen Jump-Host.
- **Post-Login-Befehle**: laufen nach dem Login automatisch, z. B. `show version`.
- **Team-Zugangsdaten**: Mitglieder mit Sichtrecht dürfen die gespeicherten Zugangsdaten
  *nutzen*, aber nicht einsehen.
- **Sichtbar für Benutzergruppen** (nur Admins): leer = alle; sonst sehen nur die gewählten
  Gruppen die Verbindung.
- **Port-Weiterleitungen** (SSH): lokal, remote oder SOCKS5.

## Verbindung öffnen

Die neue Verbindung steht in der Seitenleiste in ihrer Gruppe (siehe Bild in
[Anleitung 1](01-erste-anmeldung.md#das-hauptfenster)). Ein **Klick** (oder **↑/↓** und **Enter**) öffnet sie in
einem neuen Tab. Telnet-Tabs zeigen ein rotes Banner, weil Telnet unverschlüsselt ist.
Mit **Strg+E** bearbeiten Sie die markierte Verbindung, mit **Entf** löschen Sie sie.

Geräte aus *Geräte & Überwachung* erreichen Sie auch über den Reiter **Geräte** oben in der Seitenleiste: Ein Klick
auf ein Gerät öffnet seine gespeicherte Verbindung (gleiche Adresse), sonst seine Weboberfläche oder eine vorbelegte
neue Verbindung. Details: [Bedienung](../referenz/bedienung.md#seitenleiste-verbindungen-und-geräte).

---
[← 1 · Erste Anmeldung](01-erste-anmeldung.md) · [Handbuch](../README.md) · Weiter: [3 · Gerät anlegen →](03-geraet-anlegen.md)
