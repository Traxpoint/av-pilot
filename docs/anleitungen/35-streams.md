# 35 · Streams ansehen mit VLC

Im Fenster **Geräte & Überwachung** hat jedes Gerät den Reiter **Streams**. Dort stehen die Video-
und Ton-Streams des Geräts – von Encodern, Kameras, Audio-Geräten, Mediaplayern. **Mit VLC abspielen**
öffnet einen Stream mit einem Klick im [VLC media player](https://www.videolan.org/vlc/) auf dem
**eigenen Rechner**, sofern VLC den Stream abspielen kann. Die Anleitung steht auch in der App:
**F1** → **Anleitungen** → *Streams ansehen (VLC)*.

Ansehen und abspielen dürfen alle angemeldeten Benutzer, Streams eintragen, suchen und entfernen nur
Admins. AV Pilot selbst empfängt und wandelt keine Streams um – das Bild kommt direkt vom Gerät zu VLC.

## Woher die Streams kommen

| Quelle | Wie | Abspielbar mit VLC |
|---|---|---|
| **NMOS-Sender** (IS-04) | **Am Gerät suchen**: Sender und SDP-Beschreibung (manifest_href) des Geräts | Ton (AES67/L16/L24), H.264/H.265, MPEG-TS ja; unkomprimiertes Video (ST 2110-20), JPEG XS, Zusatzdaten (ST 2110-40) nein |
| **ONVIF-Profile** (Kameras) | **Am Gerät suchen**: RTSP-Adressen aller Profile, mit dem Login aus dem Reiter **Zugang** | ja (H.264/H.265/MJPEG) |
| **SAP/SDP-Ankündigungen** | Discovery hört SAP mit; beim Übernehmen ins Inventar werden die SDP-Beschreibungen gespeichert | je nach Format wie bei NMOS |
| **NDI-Quellen** | Namen aus der mDNS-Erkennung | nein – dafür *NDI Studio Monitor* aus den NDI Tools |
| **Von Hand** | Admin trägt Adresse (rtsp, rtsps, rtmp, rtmps, srt, rtp, udp, http, https, mms) oder SDP-Text ein | je nach Format |

Benutzername und Passwort werden **nie** in der Stream-Adresse gespeichert oder an den Rechner
weitergegeben (auch nicht aus ONVIF); verlangt die Kamera eine Anmeldung, fragt VLC danach.

## Streams abspielen

![Reiter Streams](../bilder/94-streams.png)

1. Gerät wählen → Reiter **Streams**. Die Zahl am Reiter zeigt, wie viele Streams eingetragen sind.
2. Jede Zeile zeigt, ob **VLC** den Stream abspielen kann (*VLC*, *VLC teilweise*, *nicht mit VLC*).
   AV Pilot prüft das anhand der Adresse bzw. der Formate in der SDP-Beschreibung.
3. **Mit VLC abspielen** übergibt den Stream an den Player-Helfer auf diesem Rechner, der VLC startet.
   Beim ersten Mal fragt der Browser, ob er „AV Pilot Player“ öffnen darf – erlauben (und auf Wunsch
   „immer erlauben“ anhaken).
4. Ohne Player-Helfer: der Datei-Knopf öffnet den Stream als **.sdp**- bzw. **.m3u**-Datei, die das
   System mit dem zugeordneten Player (meist VLC) öffnet. Daneben: Adresse kopieren bzw. die
   SDP-Beschreibung anzeigen.
5. Kann VLC einen Stream nicht abspielen, steht der Grund unter dem Namen (z. B. unkomprimiertes
   Video nach ST 2110-20, NDI).

**Am Gerät suchen** (nur Admins) fragt NMOS, ONVIF und die bekannten NDI-Namen ab und ergänzt bzw.
aktualisiert die gefundenen Streams; von Hand eingetragene bleiben unverändert. Höchstens 32 Streams
je Gerät.

> **Multicast** (SAP/SDP, AES67, ST 2110) erreicht den Rechner nur, wenn er im Netz bzw. VLAN der
> Sender ist und die Switches den Multicast (IGMP) dorthin weiterleiten. RTSP/SRT/HTTP funktionieren
> über jede Verbindung zum Gerät.

## Player-Helfer einrichten

Ein Browser darf aus Sicherheitsgründen keine Programme starten. Den Schritt übernimmt der kleine
**Player-Helfer**: Er wird einmal pro Rechner installiert, meldet sich als Handler für
`avpilot-play:`-Links an und startet VLC mit dem Stream. Ist VLC nicht installiert, bietet er ihn
zum Herunterladen an; fehlt VLC, nimmt er mpv oder ffplay, falls vorhanden.

![Player-Helfer und Stream von Hand eintragen](../bilder/95-streams-helfer.png)

1. Die App erkennt das System des Rechners und bietet den **passenden Helfer** als ZIP-Datei an.
2. Die Helfer für die **anderen Systeme** stehen daneben (z. B. um sie für Kollegen weiterzugeben).
3. Einrichten:
   - ZIP-Datei entpacken (Doppelklick bzw. „Alle extrahieren …“).
   - **Windows**: `Install AV Pilot Player.cmd` doppelklicken (SmartScreen: „Weitere Informationen“ →
     „Trotzdem ausführen“). Fehlt VLC, installiert der Helfer ihn auf Wunsch mit `winget`, sonst öffnet
     er die Download-Seite von VideoLAN.
   - **macOS**: `Install AV Pilot Player.command` doppelklicken (beim ersten Mal Rechtsklick →
     „Öffnen“). Fehlt VLC, über Homebrew (`brew install --cask vlc`) oder die Download-Seite.
   - **Linux**: `install.sh` ausführen (Rechtsklick → „Als Programm ausführen“ oder `sh install.sh`).
     Fehlt VLC, über die Paketverwaltung (apt, dnf, zypper, pacman) oder Flatpak.
   - Es sind **keine Administratorrechte** nötig; der Helfer wird nur für den eigenen Benutzer
     eingerichtet. Entfernen: `Uninstall AV Pilot Player` bzw. `sh install.sh --uninstall`.
4. **Stream von Hand eintragen** (Admins): Name und Adresse bzw. SDP-Text. Die Adresse wird geprüft
   (erlaubte Verfahren, keine Leer- oder Steuerzeichen, kein Benutzername/Passwort).

Der Helfer nimmt nur Stream-Adressen der erlaubten Verfahren und SDP-Text an und startet VLC mit
festen Optionen – eine manipulierte Seite kann darüber keine anderen Programme oder VLC-Optionen
auslösen. Die Helfer für Windows und macOS sind auf echten Rechnern noch nicht erprobt.

## Siehe auch

- [Discovery mit SNMP](04-discovery-snmp.md) – SAP/SDP-Ankündigungen finden
- [Gerät anlegen](03-geraet-anlegen.md) – Reiter **Zugang** für das ONVIF-Login
