# Firmware distribution and multi-LAN

## Firmware distribution (TFTP/SFTP)

1. **Upload** (admin): open the firmware dialog, enter device type and version, choose the file. The app stores it under `data/firmware/<type>/<version>/` and computes the SHA-256 checksum.
2. Mark the **recommended version** per device type (star). The `current` path always points to this file.
3. Switch the **download services per network interface**: at the top of the firmware dialog, the table of download addresses lists every interface (LAN, Wi-Fi, VLAN …) with its IPv4 addresses and one slide switch each for **TFTP** and **SFTP**. Each instance that is switched on binds to the address(es) of its interface and, where the kernel allows it, to the interface itself via `SO_BINDTODEVICE`; it only serves the LAN of that interface, and replies leave through that port only. This way, all 6 ports of the Align Controller can run separate TFTP/SFTP instances (limit per service `FW_SERVICE_MAX_IFACES`, default 6). Port and `TFTP_ALLOW` apply to all instances. **DHCP:** every 10 s the app checks the addresses; if one changes, the instance rebinds; if it is missing (cable unplugged, DHCP pending), the switch shows **waiting for address** and the instance starts as soon as an address is assigned. When uploading, the **Provide to devices via** switches start TFTP/SFTP on all LAN/Wi-Fi interfaces if the service is not running anywhere yet. The choice is stored in `data/firmware_services.json` (older "on" settings count as "on all LAN/Wi-Fi interfaces") and is kept after a restart. When the last firmware is deleted, all instances stop. With `TFTP_SERVER=on` or `SFTP_SERVER=on` a service runs permanently on `TFTP_LISTEN_ADDR`/`SFTP_LISTEN_ADDR` (default all addresses) and its switches are locked. If a port cannot be opened (e.g. in use), the row shows the error (hover).

   ![Firmware dialog: TFTP and SFTP per network interface](../bilder/52-firmware-je-schnittstelle-en.png)

4. The firmware dialog shows the **IP addresses** to enter on the device and ready-to-copy URLs per file.

| Service | Port (default) | Paths | Authentication |
|---|---|---|---|
| TFTP | UDP 1069 (`TFTP_SERVER_PORT`) | `<type>/<version>/<file>`, `<type>/current/<file>` | none; only clients in `TFTP_ALLOW` |
| SFTP | TCP 2222 (`SFTP_SERVER_PORT`) | `/<type>/<version>/<file>`, `/<type>/current/<file>` | app user (password) or SSH key |

Both servers are **read-only**: write requests are rejected, and SFTP only sees the firmware
directory. Every download is recorded in the audit log with the client IP. TFTP supports
`blksize`/`tsize` and retransmits, reads files block by block and allows at most 32 concurrent transfers (4 per client IP). The standard port 69 requires root, so 1069 is the default.

**Docker networking:** in bridge mode the app only sees internal container IPs that devices
cannot reach. Either use `--network host` (recommended) or put the controller IPs in
`PUBLIC_HOSTS` and publish the ports (`-p 1069:1069/udp -p 2222:2222`).

## Install firmware on devices (since v1.54)

- **Up to 5 versions per device type**; a 6th is refused with HTTP 409. Firmware used by planned or running installations cannot be deleted.
- **Installation tab** (admins): firmware version, devices, command template, controller interface (automatic = route to the device over LAN or Wi-Fi, or fixed) and time (now/planned). One job per device, max. 4 in parallel, one per device; jobs missed by more than 60 min do not run (“Missed”). If TFTP/SFTP is not running on the chosen interface, it is started there.
- **Command templates**: SSH command (device access: user + login password, exit code 0 = success) or HTTP API call (2xx = success, optional basic auth and self-signed certificates). Placeholders `{url}`, `{tftp_url}`, `{sftp_url}`, `{http_url}`, `{server}`, `{tftp_port}`, `{sftp_port}`, `{path}`, `{file}`, `{version}`, `{type}`, `{sha256}`, `{size}`, `{host}`, `{device}`, `{user}`. HTTP downloads via one-time link `/fwdl/<token>/<file>` (no sign-in, valid until 2 h after the job).
- **Installation log**: every step including device output and downloads by the device (TFTP/SFTP/HTTP); export CSV/JSONL/.log, per job `.log`. Stored in `data/firmware_install.json` (1000 jobs/365 days), app log category *firmware*.
- API (admins): `GET/POST /api/firmware/install`, `GET /api/firmware/install/{id}`, `…/{id}/log`, `POST …/{id}/cancel`, `…/{id}/retry`, `GET /api/firmware/install/export?format=csv|jsonl|log&status=&q=&from=&to=`, `POST /api/firmware/templates`, `DELETE /api/firmware/templates/{id}`.
- **Docker bridge mode**: “automatic” only finds the container address and stops with a hint; use `--network host`.

Step by step: [guide 23](guides/23-firmware-installation.md).

## Multiple networks (multi-LAN)

The Align Controller has several network interfaces, which usually get their addresses via DHCP.

- **Outgoing:** in the connection dialog, choose an interface under "Interface (optional)". The connection is then bound to that interface via `SO_BINDTODEVICE`, which stays stable when DHCP addresses change. Empty means automatic routing.
- **Network discovery:** in the discovery dialog, choose under "Interface" which LAN to scan. The interface's subnet is filled in as target (at most a /22, i.e. 1024 addresses) and can be edited. All probes go out through that interface via `SO_BINDTODEVICE`; "+ Connection" carries it over into the new connection.
- **Incoming:** `WEB_LISTEN_ADDRS`, `SFTP_LISTEN_ADDR` and `TFTP_LISTEN_ADDR` restrict the services to specific IP addresses (comma-separated). The app opens one socket per address. Missing addresses are skipped with a warning; if none exists, the app listens on all addresses.
- **Wi-Fi:** wireless interfaces (e.g. `wlan0`, `wlp2s0`) are treated like LAN interfaces and marked “Wi-Fi” in every interface list (detected via `/sys/class/net/<name>/wireless`, otherwise by name). Discovery with “automatic” scans all LAN and Wi-Fi subnets at once, joins the multicast groups (mDNS, SAP, QDP, sACN, AMX) on every interface and uses longer timeouts for targets behind Wi-Fi (TCP 1.5 s instead of 0.4 s, SNMP 1.6 s instead of 0.8 s, passive probes 5.5 s instead of 3.5 s). Virtual interfaces (Docker bridges, veth, VPN) are left out of “automatic”.
- Both require the container to see the real interfaces, i.e. to run with `--network host`.

---
[← Back to the manual](README.md)
