# 13 · Zweiten Align Controller koppeln (Active-Active)

Redundanz mit PEER_URL, PEER_KEY und PEER_TRAPS: beide überwachen, einer benachrichtigt.

Diese Anleitung steht auch in der App: **F1** → Reiter **Anleitungen**.

## Prinzip und Vorbereitung

![Prinzip und Vorbereitung](../../static/help/de/peer-plan.png)

Zwei AV-Pilot-Installationen auf zwei Align Controllern arbeiten gleichzeitig. Jede fragt alle Geräte selbst ab und führt ihre eigene Datenbank. Fällt ein Controller aus, überwacht der andere ohne Umschalten weiter.

1. **Zwei Knoten**: AV Pilot auf beiden Align Controllern, möglichst dieselbe Version, jeder Controller mit **fester IP-Adresse**.
2. Die Knoten tauschen alle 30 s einen **Heartbeat** aus und gleichen die Konfiguration ab, über den Web-Port (Standard **TCP 8080**). Dieser Port muss zwischen beiden Controllern erreichbar sein (Firewall, VLAN).
3. Ein **gemeinsamer Schlüssel** (`PEER_KEY`) sichert die Verbindung: mindestens 32 Zeichen, auf beiden Knoten identisch, geheim halten. Erzeugen z. B. mit `openssl rand -hex 32` (Linux/macOS) oder in PowerShell 7.2+ mit `[Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))`. Beides ergibt 64 Zeichen.
4. **NTP** an beiden Controllern einschalten: Die Uhren dürfen höchstens 15 min voneinander abweichen.

## Variablen auf beiden Knoten eintragen

![Variablen auf beiden Knoten eintragen](../../static/help/de/peer-vars.png)

Wie in der Anleitung *Einstellungen per Umgebungsvariable setzen* beschrieben, auf **beiden** Controllern eintragen:

1. `PEER_URL` = Adresse des **jeweils anderen** Knotens mit `https://` und Port: auf A `https://10.0.0.2:8080`, auf B `https://10.0.0.1:8080`. Den Port nur anpassen, wenn Sie `PORT` geändert haben.
2. `PEER_KEY` = derselbe Schlüssel auf beiden Knoten, ohne Anführungszeichen.
3. `PEER_TRAPS` = auf beiden Knoten derselbe Wert: `local`, `both` oder `relay` (siehe Schritt *Traps*). Zum Einstieg `local` lassen.

Ist `WEB_ALLOW` gesetzt, auf beiden Knoten die IP des Partners aufnehmen, sonst weist er die Anfragen ab.

## Reihenfolge der Inbetriebnahme

![Reihenfolge der Inbetriebnahme](../../static/help/de/peer-steps.png)

1. **Knoten A** ist Ihre bestehende Installation mit den Geräten: Variablen eintragen und die App neu starten.
2. **Knoten B**: AV Pilot auf dem zweiten Controller **neu und leer** installieren, Variablen eintragen, starten. Das Datenverzeichnis von A **nicht kopieren**, sonst haben beide Knoten dieselbe Knoten-ID.
3. B übernimmt innerhalb von etwa 30 s von A: Geräte, Gruppen, Schwellwerte, Trap- und Benachrichtigungs-Einstellungen sowie die Zugangsdaten (SNMP, Geräte-Login, SMTP-Passwort, Webhook).
4. **Nicht abgeglichen** werden Benutzer, Verbindungen und Tresore. Auf B wie bei jeder neuen Installation mit `admin` / `password` anmelden, das Passwort ändern und die nötigen Benutzer anlegen.

Danach Einstellungen möglichst immer auf demselben Knoten ändern; der andere übernimmt sie innerhalb von 30 s. Ändern beide gleichzeitig, gewinnt einer, und das Logging meldet `peer.conflict`.

## Kopplung prüfen

![Kopplung prüfen](../../static/help/de/peer-ok.png)

1. Auf beiden Knoten das gelbe **Datenbank**-Symbol über dem Gerätebaum öffnen. Im **Systemzustand** meldet *Redundanz-Partner* „Partner … aktiv“ mit Version und Zustand des anderen Knotens.

Meldungen und was zu tun ist:

- *warte auf Partner*: in den ersten 3 Minuten nach dem Start normal.
- *Partner … nie erreicht*: IP-Adresse, Port, Firewall und `WEB_ALLOW` prüfen; `PEER_URL` muss auf den **anderen** Knoten zeigen.
- *Signatur falsch – PEER_KEY auf beiden Knoten gleich setzen*: Die Schlüssel unterscheiden sich.
- Logging-Fehler `peer.config` (*PEER_KEY fehlt oder ist kürzer als 32 Zeichen* oder *PEER_URL muss mit https:// beginnen*): Die Redundanz ist aus, bis der Wert korrigiert ist.
- *Konfigurationsabgleich angehalten: Partner läuft mit v…*: Beide Knoten auf dieselbe Version bringen. Bis dahin überwachen beide weiter, nur Änderungen an Geräten und Einstellungen werden nicht abgeglichen.
- *Konfigurationsabgleich angehalten: beide Knoten haben eigene Geräte*: Beide Knoten wurden schon vor der Kopplung befüllt. Auf dem Knoten, dessen Geräte verworfen werden dürfen, `PEER_ADOPT=on` setzen und neu starten; nach dem ersten Abgleich wieder `off`.
- *Antwort des Partners ohne gültige Signatur*: Partner läuft mit einer Version vor 1.49.0 oder die Verbindung wird umgeleitet. Beide Knoten aktualisieren; bis dahin gilt der Partner als ausgefallen und dieser Knoten benachrichtigt allein.
- *Partner hat dieselbe Knoten-ID*: Das Datenverzeichnis wurde kopiert. Knoten B neu und leer installieren (oder dort `data/peer-node.id` löschen) und neu starten.
- *TLS-Zertifikat des Partners passt nicht zur eigenen CA*: `PEER_TLS_VERIFY` prüft das Zertifikat des Partners gegen die Root der eigenen CA ([Anleitung 21](21-zertifizierungsstelle.md#active-active-ca-auf-beiden-knoten)). Die Adresse aus `PEER_URL` muss im Weboberflächen-Zertifikat des Partners stehen (Namensbeschränkung der CA prüfen); notfalls `PEER_TLS_VERIFY=off`.

Fällt ein Knoten aus, meldet der andere nach 90 s eine Warnung per Mail und übernimmt alle Benachrichtigungen. Ein geordneter Neustart (Update) gilt 10 min lang als Wartung ohne Alarm.

## Traps: wohin senden die Geräte?

![Traps: wohin senden die Geräte?](../../static/help/de/peer-traps.png)

1. `local` (Standard): Jedes Gerät sendet Traps an **einen** Knoten, und dieser benachrichtigt. Einfach, aber fällt dieser Knoten aus, kommen die Traps des Geräts nicht mehr an.
2. `both`: Die Geräte senden Traps an **beide** Knoten (zwei Trap-Ziele im Gerät eintragen). Beide speichern sie, nur der zuständige benachrichtigt; es gibt keine doppelten Mails.
3. `relay`: Für Geräte, die nur **ein** Trap-Ziel kennen. Jeder Knoten reicht empfangene Traps an den Partner weiter, nur der zuständige benachrichtigt.

Trap-Ziel im Gerät ist die IP des Controllers mit UDP-Port 162 (siehe *Firmware-Server und Trap-Empfang*). Für jedes Gerät ist fest einer der beiden Knoten zuständig; fällt er aus, übernimmt der andere sofort.

---
[← Zurück zum Handbuch](../README.md)
