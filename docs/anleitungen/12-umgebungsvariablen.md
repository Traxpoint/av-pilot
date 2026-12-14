# 12 · Einstellungen per Umgebungsvariable setzen

Wo und wie Sie Umgebungsvariablen am Align Controller eintragen, wie die Werte aussehen und wie Sie die Wirkung prüfen.

Diese Anleitung steht auch in der App: **F1** → Reiter **Anleitungen**.

> **Einfacher seit v1.59:** Alle diese Werte im Admin-Menü **Einstellungen** (Zahnrad) setzen, siehe
> [Anleitung 27](27-einstellungen.md). Dort gespeicherte Werte haben Vorrang vor den Umgebungsvariablen der App.
> Der Weg unten ist nur noch für `DATA_DIR`, `AVPILOT_TOKEN`, `SETTINGS_OVERRIDE`, Port-Zuordnungen und Volumes nötig.

## Wo werden Umgebungsvariablen eingetragen?

![Wo werden Umgebungsvariablen eingetragen?](../../static/help/de/env-where.png)

Manche Einstellungen gibt es nicht in der Oberfläche, sondern nur als **Umgebungsvariable** der App, z. B. der zweite Align Controller für die Redundanz, der externe Heartbeat oder das Archivlaufwerk. Sie gelten für die ganze Installation und werden beim Start gelesen.

1. Am **Align Controller** anmelden.
2. Die **App-Verwaltung** öffnen.
3. **AV Pilot** installieren oder die installierte App zum Bearbeiten öffnen. Im Bereich für **Umgebungsvariablen** den **Namen** und den **Wert** eintragen oder einen vorhandenen Eintrag ändern. Die Datei `app.json` der App listet alle Variablen mit Standardwerten; fehlt eine Variable in der Liste, sie neu hinzufügen.
4. **Speichern** und die App **neu starten**. AV Pilot liest die Werte nur beim Start. Die Daten im Volume `/data` bleiben dabei erhalten.

Port-Zuordnungen (z. B. UDP 162 → 1162) und Volumes (z. B. `/archive`) stellen Sie in derselben App-Verwaltung ein. Die genauen Menü- und Feldnamen hängen von der Firmware des Align Controllers ab, deshalb beschreibt diese Hilfe nur den Ablauf. Nach einem Update der App prüfen, ob Ihre Werte erhalten geblieben sind.

Mit Docker statt Align Controller: `docker run -e NAME=Wert …` oder `environment:` in docker-compose.

## So sehen gültige Werte aus

![So sehen gültige Werte aus](../../static/help/de/env-format.png)

1. **Name** genau wie angegeben, in Großbuchstaben mit Unterstrich, z. B. `PEER_URL`.
2. **Ein/Aus**: `on` oder `off`.
3. **Zahlen** ohne Einheit. Ob Sekunden, Tage oder MB gemeint sind, steht bei der Variable, z. B. `HEARTBEAT_INTERVAL=60` (Sekunden).
4. **Listen** kommagetrennt ohne Leerzeichen; Netze als CIDR (`192.168.1.0/24`), einzelne Adressen ohne Präfix (`10.0.0.5`).
5. **Adressen (URL)** vollständig mit `https://` und Port, z. B. `https://10.0.0.2:8080`.
6. **Leer** bedeutet Standardwert bzw. Funktion aus. Werte nie in Anführungszeichen setzen.

Ein ungültiger Wert führt meist zum Standardwert. Fehler bei wichtigen Einstellungen (z. B. `PEER_KEY` zu kurz) meldet AV Pilot im **Logging** als Fehler.

## Wirkung prüfen

![Wirkung prüfen](../../static/help/de/env-check.png)

1. Als Admin das gelbe **Datenbank**-Symbol über dem Gerätebaum öffnen.
2. Der Kasten **Systemzustand** zeigt alle Prüfungen der Selbstüberwachung, auch die per Umgebungsvariable eingeschalteten wie *Redundanz-Partner*, *Heartbeat* und *Systemuhr*.
3. Jede Zeile nennt Zustand und Details, z. B. die Adresse des Partners oder den letzten Heartbeat.

Startmeldungen und Konfigurationsfehler stehen im **Logging** (Kategorie System, z. B. `peer.start`, `peer.config`). Die folgenden Anleitungen beschreiben die Variablen nach Themen; alle Variablen in einer Tabelle: Reiter *Nachschlagen* bzw. `docs/referenz/konfiguration.md`.

---
[← Zurück zum Handbuch](../README.md)
