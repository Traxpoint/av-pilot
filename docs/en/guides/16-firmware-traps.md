# 16 · Firmware servers and trap reception

TFTP and SFTP server, PUBLIC_HOSTS and the SNMP trap receiver with port mapping.

This guide is also built into the app: **F1** → tab **Guides**.

## Provide firmware via TFTP or SFTP

![Provide firmware via TFTP or SFTP](../../../static/help/en/srv-vars.png)

1. TFTP and SFTP need no variable: admins switch them on per network interface in the firmware dialog (up to 6 interfaces per service, `FW_SERVICE_MAX_IFACES`), or choose them while uploading firmware. `TFTP_SERVER=on` turns on the TFTP server permanently on all addresses (read-only, cannot be switched in the app). Port `TFTP_SERVER_PORT`, default `1069`, the same for all interfaces. So that devices can use the standard port 69, map UDP `69` → `1069` in the app management.
2. `TFTP_ALLOW`: networks that may download firmware, e.g. `192.168.20.0/24`. Default: all private networks.
3. `TFTP_LISTEN_ADDR` / `SFTP_LISTEN_ADDR`: only with `TFTP_SERVER=on` / `SFTP_SERVER=on`: listen only on these IP addresses. Services switched on in the app bind to the address of their interface.
4. `SFTP_SERVER=on` turns on the SFTP server permanently, port `SFTP_SERVER_PORT` (default `2222`). Sign-in with an app user or SSH key, read-only.
5. `PUBLIC_HOSTS`: addresses the firmware dialog shows as download address, e.g. `192.168.20.5`. Only needed if the automatically detected addresses are wrong (Docker bridge network).
6. `NETIF_KINDS`: sets the kind of single interfaces when automatic LAN/Wi-Fi detection is wrong, e.g. `eth1=wireless,usb0=wired`. Affects the marking in interface lists and the longer Wi-Fi timeouts of discovery.

## Receive SNMP traps

![Receive SNMP traps](../../../static/help/en/trap-vars.png)

1. `SNMP_TRAP`: `on` (default) or `off`.
2. `SNMP_TRAP_PORT`: UDP port inside the container, default `1162` (port 162 would require root).
3. In the app management, map the controller's **UDP 162** to **1162**. Then simply enter the controller's IP with port 162 as trap target in the devices.
4. `SNMP_TRAP_LISTEN_ADDR`: accept traps only on these IP addresses, comma-separated.

> **Ports in use:** if one of the ports (TFTP, SFTP, trap receiver, also the web interface) is already used
> by another app at start, AV Pilot picks a free one itself (`PORT_AUTO=on`, default). Which port
> actually applies and what to change on the devices is shown by the setup wizard in the step
> **Ports of the services** ([guide 34](34-setup-wizard.md)). With `PORT_AUTO=off` the ports apply
> exactly as set; conflicts are then only reported.

Which traps are accepted and reported by mail is set in the interface (guide *Traps and e-mail alerts*).

---
[← Back to the manual](../README.md)
