# 16 · Firmware-Server und Trap-Empfang

TFTP- und SFTP-Server, PUBLIC_HOSTS sowie der SNMP-Trap-Empfänger mit Port-Zuordnung.

Diese Anleitung steht auch in der App: **F1** → Reiter **Anleitungen**.

## Firmware per TFTP oder SFTP bereitstellen

![Firmware per TFTP oder SFTP bereitstellen](../../static/help/de/srv-vars.png)

1. TFTP und SFTP brauchen keine Variable: Admins schalten sie im Firmware-Dialog je Netzwerkschnittstelle ein (bis zu 6 Schnittstellen je Dienst, `FW_SERVICE_MAX_IFACES`) oder wählen sie beim Hochladen einer Firmware. `TFTP_SERVER=on` schaltet den TFTP-Server fest auf allen Adressen ein (nur lesen, in der App nicht schaltbar). Port `TFTP_SERVER_PORT`, Standard `1069`, gleich für alle Schnittstellen. Damit Geräte den Standardport 69 nutzen können, in der App-Verwaltung UDP `69` → `1069` zuordnen.
2. `TFTP_ALLOW`: Netze, die Firmware laden dürfen, z. B. `192.168.20.0/24`. Standard: alle privaten Netze.
3. `TFTP_LISTEN_ADDR` / `SFTP_LISTEN_ADDR`: nur bei `TFTP_SERVER=on` / `SFTP_SERVER=on`: nur auf diesen IP-Adressen lauschen. In der App eingeschaltete Dienste binden an die Adresse ihrer Schnittstelle.
4. `SFTP_SERVER=on` schaltet den SFTP-Server fest ein, Port `SFTP_SERVER_PORT` (Standard `2222`). Anmeldung mit App-Benutzer oder SSH-Schlüssel, nur lesen.
5. `PUBLIC_HOSTS`: Adressen, die der Firmware-Dialog als Download-Adresse anzeigt, z. B. `192.168.20.5`. Nur nötig, wenn die automatisch erkannten Adressen nicht stimmen (Docker-Bridge-Netz).
6. `NETIF_KINDS`: legt die Art einzelner Schnittstellen fest, falls die automatische LAN/WLAN-Erkennung nicht passt, z. B. `eth1=wireless,usb0=wired`. Wirkt auf die Kennzeichnung in den Auswahllisten und die längeren WLAN-Wartezeiten der Discovery.

## SNMP-Traps empfangen

![SNMP-Traps empfangen](../../static/help/de/trap-vars.png)

1. `SNMP_TRAP`: `on` (Standard) oder `off`.
2. `SNMP_TRAP_PORT`: UDP-Port im Container, Standard `1162` (Port 162 würde Root-Rechte erfordern).
3. In der App-Verwaltung **UDP 162** des Controllers auf **1162** zuordnen. Dann tragen Sie in den Geräten als Trap-Ziel einfach die IP des Controllers mit Port 162 ein.
4. `SNMP_TRAP_LISTEN_ADDR`: Traps nur auf diesen IP-Adressen annehmen, kommagetrennt.

> **Belegte Ports:** Ist einer der Ports (TFTP, SFTP, Trap-Empfänger, auch die Weboberfläche) beim Start
> schon von einer anderen App belegt, wählt AV Pilot selbst einen freien (`PORT_AUTO=on`, Standard).
> Welcher Port tatsächlich gilt und was an den Geräten anzupassen ist, zeigt der Einrichtungsassistent
> im Schritt **Ports der Dienste** ([Anleitung 34](34-einrichtungsassistent.md)). Mit `PORT_AUTO=off`
> gelten die Ports genau wie eingestellt; Konflikte werden dann nur gemeldet.

Welche Traps angenommen und per Mail gemeldet werden, stellen Sie in der Oberfläche ein (Anleitung *Traps und E-Mail-Benachrichtigung*).

---
[← Zurück zum Handbuch](../README.md)
