# 3 · Gerät anlegen und im Gerätebaum finden

Das **Geräte-Inventar** ist die Liste aller AV- und Netzwerkgeräte, die AV Pilot überwacht. Sie
öffnen es mit dem **Netzwerkbaum-Symbol** in der Symbolleiste („Geräte & Überwachung“).
Geräte anlegen und ändern dürfen nur Admins; alle anderen sehen das Inventar
[nur lesend](08-benutzer-und-rollen.md#was-sehen-benutzer-ohne-admin-recht).

Es gibt zwei Wege, Geräte ins Inventar zu bringen:

- **automatisch** über die Netzwerk-Discovery ([Anleitung 4](04-discovery-snmp.md)), empfohlen für viele Geräte,
- **von Hand**, wie hier beschrieben.

> **Höchstens 500 Geräte.** Das Inventar fasst fest höchstens 500 Geräte; die Grenze lässt sich nicht
> ändern (seit v1.73.0). Der Zähler unter den Knöpfen zeigt **x / 500 Geräte** (orange ab 450, rot bei
> 500). Ist die Grenze erreicht, ist **+ Gerät** gesperrt; Discovery, Import und Demo-Szenarien legen
> keine neuen Geräte mehr an, aktualisieren bekannte aber weiter. Löschen Sie Geräte, die Sie nicht
> mehr brauchen, um wieder Platz zu schaffen. Enthält ein Inventar schon mehr als 500 Geräte (z. B. aus
> einer älteren Version oder Sicherung), wird nichts gelöscht – nur neue Geräte sind gesperrt.

## Gerät von Hand anlegen

![Neues Gerät anlegen](../bilder/06-geraet-anlegen.png)

1. Links oben im Fenster „Geräte & Überwachung“ auf **+ Gerät** klicken.
2. **Name** vergeben, z. B. „Verstärker Bühne links“.
3. **Host / IP-Adresse** des Geräts eintragen.
4. **Gruppe (Pfad im Baum)**: bestimmt den Ordner im Gerätebaum. Mit `/` bauen Sie Unterordner,
   z. B. `Halle 1/Bühne`. Leer = „(ohne Gruppe)“.
5. **AV-Standards** (optional): Was AV Pilot automatisch erkennt, ist bereits angehakt und mit
   „auto“ markiert. Hier können Sie Standards ergänzen (z. B. AVB/Milan, das ein IP-Scan nicht
   sieht) oder einen falsch erkannten Standard abwählen.
6. **Speichern**.

Optional tragen Sie Standort, Hersteller, Modell, MAC-Adresse und Notizen ein. Die
**Schnittstelle** legt fest, über welches LAN des Controllers das Gerät abgefragt wird (Multi-LAN).

Danach erscheinen die Reiter **SNMP**, **Zugang**, **Überwachung** und **Traps**. Wie Sie die
Überwachung einschalten, zeigt [Anleitung 5](05-monitoring-einrichten.md).

## Gerätebaum lesen

![Gerätebaum mit ausgewähltem Gerät](../bilder/08-geraetebaum.png)

1. **Gerätebaum**: Geräte stehen in ihren Gruppen und Unterordnern; die Zahl rechts zählt die
   Geräte im Ordner. Der Punkt vor dem Namen zeigt den Zustand: **grün** = erreichbar,
   **rot** = nicht erreichbar, **grau** = nicht geprüft (keine Abfrage eingerichtet oder noch keine Antwort). Das farbige Symbol zeigt den
   wichtigsten AV-Standard, weitere Standards stehen rechts in der Zeile.
2. **Erkannte Standards** mit kurzer Erklärung und der Quelle der Erkennung
   (z. B. `sysDescr`, mDNS, offener Port).
3. **Reiter** des Geräts: Allgemein, SNMP, Zugang, Überwachung, Traps.

Über der Liste filtern Sie nach Name oder Adresse und wählen die Sortierung: nach **Gruppe**,
**AV-Standard**, **Status** oder **Hersteller**. Die Legende unten links erklärt die Farben der
Standards (NDI, Dante, AES67, RAVENNA, ST 2110, NMOS, IPMX, SDVoE, AVB/Milan, Q-SYS, AirPlay, sACN,
Art-Net, RDM/RDMnet, OSC, KiNET, MA-Net), der Hersteller-Plattformen (Crestron, AMX SVSI, Matrox,
Lightware) und der weiteren Standards seit v1.78 (AES70, PTP, ST 2022, JPEG XS, SRT, ONVIF, PJLink,
VISCA, Google Cast, UPnP/SSDP, LLDP, PSN, RTP-MIDI, Ember+, MVR-xchange, KNX).

![Gerätebaum nach AV-Standard gruppiert](../bilder/13-baum-nach-standard.png)

## Zugang hinterlegen

Im Reiter **Zugang** speichern Sie, wie man sich am Gerät anmeldet. Das Passwort wird
verschlüsselt gespeichert und nie wieder angezeigt.

![Reiter Zugang](../bilder/10-geraet-zugang.png)

1. **Bevorzugter Zugang**: SSH, Telnet, RDP, VNC, HTTP oder HTTPS, dazu der Port.
2. **Benutzername** und
3. **Passwort** für das Gerät.
4. **Weboberfläche (URL)**, falls das Gerät eine hat.
5. **Verbindung anlegen** öffnet den Dialog „Neue Verbindung“, bereits mit Name, Adresse, Protokoll
   und Benutzer ausgefüllt ([Anleitung 2](02-verbindung-anlegen.md)). Das Passwort geben Sie dort
   noch einmal ein; es landet in Ihrem persönlichen Tresor.
6. **Weboberfläche öffnen** öffnet die URL in einem neuen Browser-Tab.

Mit **Speichern** übernehmen Sie Änderungen; **Löschen** entfernt das Gerät samt Verlauf aus dem
Inventar.

---
[← 2 · Verbindung anlegen](02-verbindung-anlegen.md) · [Handbuch](../README.md) · Weiter: [4 · Discovery →](04-discovery-snmp.md)
