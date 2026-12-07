# 18 · Eigene AV-Standards anlegen

AV Pilot erkennt viele Standards von selbst (Dante, NDI, IPMX, sACN, Crestron …). Für Geräte mit
einem Protokoll, das AV Pilot noch nicht kennt, legen Sie einen **eigenen Standard** an: Sie geben
ihm einen Namen und beschreiben die Merkmale, an denen die Geräte im LAN zu erkennen sind. Danach
erscheint der Standard in Discovery, Gerätebaum und Gerätedetails wie ein eingebauter – mit eigenem
Icon, Farbe und Beschreibung. Nur Admins können eigene Standards anlegen; sehen können sie alle.

Diese Anleitung steht auch in der App: **F1** → Reiter **Anleitungen**.

## Name und Erkennungsmerkmale

Öffnen Sie **Geräte & Überwachung** und klicken Sie über dem Gerätebaum auf das **Stern-Symbol**,
dann auf **Neuer Standard**.

![Eigener Standard: Name und Merkmale](../bilder/37-eigener-standard.png)

1. **Name** – erscheint als Abzeichen (max. 32 Zeichen). Dazu Beschreibung, Icon und Farbe; optional
   der **Gerätetyp für Alarme**, damit die Geräte die passende Alarm-Vorlage bekommen.
2. **Erkennung** – *Ein Merkmal genügt* oder *Alle angegebenen Merkmalsarten müssen zutreffen*.
   „Alle“ vermeidet Fehltreffer: Im Beispiel muss Port 7000 offen sein **und** das Stichwort im Banner
   stehen **und** die HTTP-Abfrage passen.
3. **Offene TCP-Ports** – werden in der Discovery zusätzlich zu den eingetragenen Ports geprüft
   (nur Verbindungsaufbau; max. 8 pro Standard, 16 für alle aktiven eigenen Standards zusammen).
4. **Stichwörter** – ganze Wörter im SSH-/Telnet-Banner, in sysDescr, im mDNS-Namen oder im Modell.

Weitere Merkmale, alle optional:

| Merkmal | Beispiel | Hinweis |
|---|---|---|
| mDNS-/DNS-SD-Diensttyp | `_meinprodukt._tcp` | wird in die mDNS-Anfrage aufgenommen (max. 4 pro Standard, 16 insgesamt) |
| MAC-Präfix (OUI) | `00:1d:c1` | 3 bis 6 Bytes; nur für Geräte im selben L2-Segment sichtbar (ARP) |
| SNMP-sysObjectID-Präfix | `1.3.6.1.4.1.12345` | Enterprise-Nummer des Herstellers; braucht SNMP in der Discovery oder am Gerät |
| HTTP-Abfrage | Port 8081, `/api/info`, Kennung „VideoWall X“ | siehe unten |

Es gibt bewusst **keine regulären Ausdrücke**: Stichwörter und Kennungen sind reiner Text, Groß- und
Kleinschreibung spielt keine Rolle. Das hält die Erkennung schnell und sicher.

## HTTP-Abfrage und Test

![Eigener Standard: HTTP-Abfrage und Test](../bilder/38-eigener-standard-test.png)

5. **HTTP-Abfragen** (max. 2): Port, HTTPS an/aus, Pfad und eine **Kennung**, die im Antwortkopf
   (z. B. `Server: …`) oder im Inhalt vorkommen muss. AV Pilot schickt nur ein lesendes `GET`, folgt
   keinen Weiterleitungen und prüft keine Zertifikate (AV-Geräte haben fast immer selbstsignierte).
6. **Testen** prüft das noch nicht gespeicherte Formular gegen eine IP-Adresse – TCP-Ports (mit
   Banner), HTTP-Abfragen und MAC-Präfix – und zeigt, welche Merkmale zutrafen. mDNS und SNMP werden
   nur in der Discovery ausgewertet.

**Speichern** legt den Standard an. Geräte, die schon im Inventar sind, werden sofort mit ihren
gespeicherten Daten (Ports, Banner, MAC, sysDescr, Modell) neu bewertet. HTTP- und mDNS-Merkmale
greifen beim nächsten Scan. Bearbeiten und Löschen über die Stift- bzw. Papierkorb-Schaltfläche in
der Liste; ein gelöschter Standard verschwindet bei allen Geräten, auch bei manuellen Zuordnungen.
Mit **Aktiv** schalten Sie einen Standard vorübergehend ab, ohne ihn zu löschen.

## In der Discovery finden

![Discovery mit eigenem Standard](../bilder/39-discovery-eigener-standard.png)

1. **Eigene Standards erkennen** erscheint, sobald ein aktiver eigener Standard existiert. Die Option
   prüft zusätzlich dessen TCP-Ports und schickt die HTTP-Abfragen an die gefundenen Hosts (max. 256
   pro Scan). mDNS-Typen, MAC-Präfixe, Stichwörter und sysObjectIDs werden immer ausgewertet.
2. Treffer zeigen den eigenen Standard als Abzeichen. Übernehmen wie gewohnt mit
   **Ausgewählte zu Geräten hinzufügen**.

![Gerät mit eigenem Standard](../bilder/40-geraet-eigener-standard.png)

1. Im Gerät stehen Name, Beschreibung und die Quelle der Erkennung („warum?“). In der Gruppierung
   **AV-Standard** bekommt der eigene Standard einen eigenen Ordner im Baum. Im Reiter *Allgemein*
   lässt er sich wie jeder andere Standard manuell zuordnen oder ausschließen.

Eigene Standards gehören zu den Einstellungen und werden bei gekoppelten Controllern
(Active-Active) automatisch mit abgeglichen.

---
[← Zurück zum Handbuch](../README.md)
