# 31 · Statusanzeige für Wand- und Leitstellenbildschirme

Zustand aller Geräte und des AV-LANs je Netzwerkschnittstelle mit den offenen Alarmen auf einer Vollbildseite – auch
auf einem Bildschirm ohne Anmeldung über einen **Anzeige-Link**. Die Anleitung steht auch in der App: **F1** →
**Anleitungen** → *Statusanzeige für Wand- und Leitstellenbildschirme*.

Die Seite liegt unter `/status` (bei gesetztem `BASE_PATH` unter `<BASE_PATH>/status`) und aktualisiert sich alle
10 Sekunden selbst. Sie ist für große Bildschirme und Abstand gebaut: große Schrift, hoher Kontrast, jeder Zustand
als Symbol **und** Text (nie nur über die Farbe), vollständig per Tastatur bedienbar und für Bildschirmleser beschriftet.

## Die Statusanzeige lesen

![Statusanzeige](../bilder/73-statusanzeige.png)

1. **Gesamtzustand** oben: *Alles in Ordnung*, *Warnungen* oder *n Störung(en)*. Die Zahl der offenen kritischen
   Alarme steht zusätzlich im Titel des Browser-Tabs.
2. **Übersicht**: Geräte gesamt, erreichbar, nicht erreichbar, unbekannt/veraltet sowie offene kritische Alarme und
   Warnungen.
3. **Netzwerkschnittstellen**: je LAN-/WLAN-Schnittstelle der LAN-Name und die VLAN-IDs (siehe unten; ohne Namen
   der Schnittstellenname wie `eth0`), Link-Zustand und Geschwindigkeit (aus dem Betriebssystem),
   Adressen, Zahl der Geräte und Alarme. Geräte ordnet AV Pilot über ihre eingestellte Schnittstelle zu, sonst über
   das passende Subnetz; der Rest steht unter *Ohne Schnittstelle*. Eine Schnittstelle, die an Geräten eingestellt ist,
   aber auf dem Host fehlt, erscheint mit Warnung. Klick oder Enter auf eine Schnittstelle zeigt nur ihre Geräte und
   Alarme; nochmals klicken hebt den Filter auf.
4. **Geräte**: Störungen zuerst; *Nur Störungen* blendet erreichbare Geräte aus.
5. **Offene Alarme**: unquittierte zuerst, mit Gerät, Messwert, Dauer und Quittierung. Quittierte Alarme haben
   einen blauen Streifen. Sind alle offenen Alarme eines Geräts quittiert, wird seine Kachel (und das LAN, wenn es
   sonst in Ordnung ist) blau mit „Alarm quittiert“; der Zustand (erreichbar/nicht erreichbar) steht unverändert
   darüber. Beim Quittieren wird das Gerät sofort erneut geprüft (seit v1.91).
6. **Bedienung** oben rechts: Aktualisierung anhalten/fortsetzen, Schrift kleiner/größer (75–250 %), Farbschema
   *Dunkel*, *Hell* oder *Hoher Kontrast*, Vollbild. Der Browser merkt sich diese Einstellungen.

Bricht die Verbindung zu AV Pilot ab, erscheint ein roter Hinweis mit der Uhrzeit, und die Anzeige wird blasser.
Neue kritische Alarme sagt ein Bildschirmleser automatisch an. Die Seite folgt den Systemeinstellungen für
*Bewegung reduzieren* und *Hoher Kontrast* (Windows).

**Statusanzeige öffnen:** *Geräte & Überwachung* → **Statusanzeige** → **Statusanzeige öffnen**. Sie öffnet sich in
einem neuen Tab mit Ihrer eigenen Anmeldung – das geht für alle Benutzer.

## Widgets auswählen (seit v1.79)

![Statusanzeige mit eigenen Widgets](../bilder/86-widgets.png)

Die Statusanzeige besteht aus **Widgets**. Standard ist die oben beschriebene Ansicht (Übersicht,
Netzwerkschnittstellen, offene Alarme, Geräte). Jeder Benutzer kann sich eine eigene Auswahl zusammenstellen; sie wird
**am Benutzerkonto** gespeichert und gilt in jedem Browser.

| Gruppe | Widgets |
|---|---|
| Verfügbarkeit und Alarme | Verfügbarkeit (1/7/30 Tage, Ausfallzeit, MTTR, je LAN), Ausfälle der letzten 24 h (Zeitleiste), Alarm-Verlauf (24 h, kritisch/Warnung), zuletzt behobene Alarme, neueste SNMP-Traps, Top 5 Problemgeräte (7 Tage) |
| SNMP-Messwerte | Temperaturen, PoE-Budget, Port-Auslastung, PTP-Uhr (Grandmaster, Offset), Multicast/IGMP (Querier, Gruppen), CPU/Speicher/Datenträger |
| Überblick | Geräte je AV-Standard, Geräte je Raum/Gruppe, neue Geräte (7 Tage, auch unbekannte Trap-Absender), Projektoren und Displays (PJLink: Leistung, Lampenstunden, Fehler, Eingang), Wartungsfenster |
| Betrieb (nur Admins) | Firmware-Installationen, Systemzustand der App, Active-Active-Partner, Benachrichtigungs-Warteschlange, Zertifikate (eigene CA) |

Widgets ohne Daten sagen, warum (z. B. „Keine Messwerte – die Geräte liefern diese Werte nicht per SNMP“). Die
Betriebs-Widgets bekommen nur Admins zu sehen; an Anzeige-Links erscheinen sie nie.

![Widgets verwalten](../bilder/87-widgets-verwalten.png)

1. **Widgets** in der Werkzeugleiste oben (nur mit eigener Anmeldung) öffnet die Auswahl. Haken setzen = Widget zeigen.
2. **Breite**: ganze Breite, breit (3/5), schmal (2/5), halb oder Drittel.
3. **Doppelte Höhe** für lange Listen (z. B. offene Alarme neben zwei anderen Widgets).
4. Die Pfeile schieben ein Widget nach oben oder unten. Alles ist per Tastatur bedienbar, Änderungen werden für
   Bildschirmleser angesagt.
5. Admins: **Für einen Anzeige-Link übernehmen** → Link wählen → **Dieses Layout übernehmen** legt die Auswahl für den
   Wandbildschirm fest; **Standard für den Link** setzt ihn zurück. Die Linkliste in *Geräte & Überwachung* bleibt
   unverändert.
6. **Standard wiederherstellen** und **Speichern** = wieder die ursprüngliche Ansicht.
7. **Speichern** übernimmt die Auswahl für das eigene Konto.

## LANs und VLANs benennen (Admins)

![LAN-Namen und VLANs](../bilder/76-lan-namen.png)

Die Statusanzeige zeigt statt `eth0` … `eth5` den Namen des LANs und seine VLAN-IDs.

1. *Geräte & Überwachung* → **Statusanzeige** → **LAN-Namen und VLANs**. Die Tabelle nennt jede Schnittstelle mit Art
   und Adresse.
2. **LAN-Name**, z. B. *AV-Core* (höchstens 60 Zeichen).
3. **VLAN-IDs**, z. B. `10, 20-22` (1–4094, Bereiche mit Bindestrich, höchstens 64). Leer = die VLANs, die AV Pilot
   selbst erkennt (VLAN-Schnittstellen des Hosts, `/proc/net/vlan/config`); sie stehen als *Erkannt* unter dem Namen der
   Schnittstelle.
4. **Speichern** (oder Enter). Beides leer = wieder der Schnittstellenname.

Die Namen erscheinen auch bei den Anzeige-Links sowie in der Geräte- und Alarmliste der Statusanzeige; der
Schnittstellenname steht im Tooltip der Kachel. Gespeichert in `/data/status-displays.json`, Änderungen im Audit-Log
(`display.network`).

> Auf dem Align Controller vergibt der Controller die Netze; AV Pilot sieht im Container nur die Schnittstellen. Tragen
> Sie deshalb Namen und VLAN-IDs so ein, wie sie im Controller für die jeweilige Schnittstelle eingerichtet sind.

## Anzeige-Link für einen Bildschirm anlegen (Admins)

![Anzeige-Links](../bilder/74-anzeige-links.png)

Ein Anzeige-Link öffnet die Statusanzeige **ohne Anmeldung** und **nur lesend**, z. B. auf einem Wandbildschirm oder
einem Kiosk-PC.

1. *Geräte & Überwachung* → **Statusanzeige**. Unter **Neuer Anzeige-Link** einen Namen eingeben (z. B. den Standort
   des Bildschirms).
2. Optional **Erlaubte Adressen**: IP-Adressen oder Netze (CIDR), z. B. die IP des Bildschirms. Leer = jedes Gerät,
   das die Weboberfläche erreicht.
3. Optional **Nur diese Schnittstellen zeigen**: z. B. nur die Schnittstelle eines Gebäudeteils. Nichts ausgewählt =
   alle.
4. **Link anlegen**. Der Link wird **nur einmal** angezeigt: kopieren und einmal im Browser des Bildschirms öffnen.
   Der Browser merkt sich den Schlüssel, die Adresszeile zeigt ihn danach nicht mehr.
5. Jeder Link zeigt Adressen, Schnittstellen und wann er zuletzt von welcher Adresse benutzt wurde. **Bearbeiten**
   ändert Name, Adressen und Schnittstellen; **Neuer Schlüssel** und **Widerrufen** sperren den alten Link sofort.

AV Pilot speichert nur einen SHA-256-Hash des Schlüssels (`/data/status-displays.json`, Modus 0600). Fehlversuche mit
falschem Schlüssel werden wie Anmeldeversuche gebremst und im Audit-Log festgehalten (`display.key_invalid`); Anlegen,
Ändern, neuer Schlüssel und Widerrufen ebenso (`display.create`, `display.update`, `display.renew`, `display.delete`).

> Für den Bildschirm-PC: Browser im Kiosk- oder Vollbildmodus starten (z. B. `chromium --kiosk "<Link>"`) und den
> Bildschirmschoner abschalten. Bei selbst signiertem Zertifikat das Root-Zertifikat der eigenen CA auf dem PC
> installieren ([Anleitung 21](21-zertifizierungsstelle.md)).

## Alarme an der Statusanzeige quittieren

![Quittieren](../bilder/75-quittieren.png)

1. Am Anzeige-Link **Quittieren** an einem Alarm (oder oben **Zum Quittieren anmelden**) öffnet die Anmeldung.
2. Mit dem **eigenen** Konto anmelden, bei Zwei-Faktor-Anmeldung mit Einmalcode.
3. Quittieren dürfen Admins und Mitglieder von Gruppen mit dem Recht **Darf Alarme quittieren**. Ein Admin vergibt es unter
   *Sicherheit → Benutzer & Gruppen* mit dem Knopf **Quittieren erlauben** an der Gruppe (oder beim Anlegen der Gruppe).
   Solche Mitglieder brauchen keine Admin-Rechte; sie dürfen auch im Hauptfenster unter **Alarme** quittieren.

Die Anmeldung gilt nur für diesen Tab, wird nicht gespeichert und endet nach **zwei Minuten** ohne Aktivität, mit
**Abmelden** oder beim Schließen des Tabs. Oben steht, als wer quittiert wird und wann die Abmeldung folgt. Jede
Quittierung steht mit dem Benutzernamen im Alarm und im Audit-Log. Wer die Statusanzeige mit seiner eigenen Sitzung
öffnet, quittiert direkt – sofern er das Recht hat.
