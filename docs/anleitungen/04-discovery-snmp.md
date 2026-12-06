# 4 · Geräte im Netz finden (Discovery mit SNMP)

Die **Netzwerk-Discovery** durchsucht ein Subnetz nach Geräten, erkennt offene Dienste, liest per
SNMP Typ und Namen aus und ordnet AV-Standards zu. Gefundene Geräte übernehmen Sie mit einem Klick
ins Inventar. Die Discovery steht nur Admins zur Verfügung.

## Suche einrichten

Klicken Sie in der Symbolleiste auf das **Radar-Symbol**.

![Discovery: Einstellungen](../bilder/18-discovery-einstellungen.png)

1. **Schnittstelle**: das LAN des Controllers, in dem gesucht wird. Bei Auswahl wird das Subnetz
   der Schnittstelle als Ziel eingetragen. „automatisch“ nutzt die Routing-Tabelle.
2. **Ziel**: Subnetz (`192.168.1.0/24`), Bereich (`10.10.1.10-10.10.1.80`) oder einzelner Host;
   höchstens 1024 Adressen. Darunter die **Ports** für den TCP-Scan (vorbelegt u. a. mit 5960 = NDI,
   1710 = Q-SYS, 6970 = SDVoE).
3. **SNMP abfragen** anhaken. Zusätzlich (standardmäßig an) erkennt **AV-Protokolle erkennen**
   Geräte per mDNS/DNS-SD, SAP/SDP und Q-SYS-Discovery.
4. **Communities** (bei v1/v2c, bis zu 5, kommagetrennt) bzw. bei **v3** Benutzer, Authentifizierung
   und Privacy. Gespeichert werden sie nur bei Geräten, die Sie anschließend übernehmen
   (verschlüsselt beim jeweiligen Gerät); im Protokoll tauchen sie nie auf.
5. **Scan starten**.

> **Hinweis Docker:** Die Multicast-Proben (mDNS, SAP, Q-SYS) und die Wahl der Schnittstelle
> funktionieren nur, wenn der Container mit `--network host` läuft. AVB/Milan arbeitet auf Layer 2
> und ist für IP-Scans unsichtbar; solche Geräte legen Sie [von Hand](03-geraet-anlegen.md) an.

## Ergebnis übernehmen

![Discovery: Ergebnis](../bilder/19-discovery-ergebnis.png)

Pro Host sehen Sie die erkannten **AV-Standards**, die offenen **Dienste** (Ports, ein Pfeil zeigt
ein erkanntes Banner) und die Antwort auf die **SNMP**-Abfrage (`sysName`, `sysDescr`). Geräte,
die schon im Inventar sind, tragen den Hinweis „im Inventar“ und sind nicht angehakt.

6. Gewünschte Hosts anhaken und **Ausgewählte zu Geräten hinzufügen** klicken.

Die Geräte stehen danach im [Gerätebaum](03-geraet-anlegen.md#gerätebaum-lesen), zunächst
„(ohne Gruppe)“. Als Name dient der SNMP-`sysName` bzw. der mDNS-Name. Hat ein Gerät auf SNMP
geantwortet, übernimmt AV Pilot die passende Community (bzw. die v3-Zugangsdaten) und schaltet
die SNMP-Abfrage alle 5 Minuten ein; die Überwachung läuft also sofort. Vergeben Sie noch eine
Gruppe und passen Sie die [Überwachung](05-monitoring-einrichten.md) bei Bedarf an.

Welche Merkmale zu welchem Standard führen, steht in der Tabelle unter
[Geräte, SNMP und AV-Standards](../referenz/geraete-snmp.md).

---
[← 3 · Gerät anlegen](03-geraet-anlegen.md) · [Handbuch](../README.md) · Weiter: [5 · Monitoring einrichten →](05-monitoring-einrichten.md)
