# 28 · Install AV Pilot on Linux (.deb, .rpm)

Next to the container image, every [release](https://github.com/Traxpoint/av-pilot/releases)
since v1.60 ships AV Pilot as a Linux package – no Docker, all features. This guide is also in the app: **F1** →
**Guides** → *Install AV Pilot: Linux package or Docker*.

Typical use: a Linux computer (server, mini PC, VM) in the network of the AV devices. AV Pilot gets onto the
NETGEAR Align Controller only through the NETGEAR Align AppHub ([guide 29](29-align-apphub.md)); none of the
release files can be installed there.

## Pick the right file

![Which file for which system?](../../../static/help/en/inst-choose.png)

| System | File | Requirement |
|---|---|---|
| Docker (also Windows, macOS) | image `ghcr.io/traxpoint/av-pilot:<version>`, offline `av-pilot-<version>-app.zip` | see [README, quick start](../../../README.en.md#quick-start-docker) |
| NETGEAR Align Controller | – | only through the NETGEAR Align AppHub ([guide 29](29-align-apphub.md)) |
| Debian, Ubuntu | `av-pilot_<version>-1_amd64.deb` | Debian 10+, Ubuntu 20.04+ (x86_64), systemd |
| Red Hat, Rocky, Alma, Fedora | `av-pilot-<version>-1.x86_64.rpm` | RHEL/Rocky/Alma 8+, Fedora (x86_64), systemd |
| other Linux | `av-pilot-<version>-linux-x86_64.tar.gz` | x86_64, glibc ≥ 2.28 |

`SHA256SUMS` in the same release lists the checksums of all files: `sha256sum -c SHA256SUMS --ignore-missing`.

The computer needs network access to the AV devices (wired or Wi-Fi; several interfaces are fine).
Default ports to allow in an active firewall:

| Port | Purpose |
|---|---|
| 8080/TCP | web interface (HTTPS) |
| 1069/UDP | TFTP server for firmware (only when switched on) |
| 2222/TCP | SFTP server for firmware (only when switched on) |
| 1162/UDP | SNMP traps (let devices send to port 1162 or change the port) |

## Install (.deb and .rpm)

![Install the Linux packages](../../../static/help/en/inst-linux.png)

```bash
# Debian / Ubuntu
sudo apt install ./av-pilot_<version>-1_amd64.deb
# Red Hat / Rocky / Alma / Fedora
sudo dnf install ./av-pilot-<version>-1.x86_64.rpm
```

- The package creates the system user `avpilot` and the systemd service **av-pilot**, enables it and starts
  it right away. Check: `systemctl status av-pilot`, output: `journalctl -u av-pilot -f`.
- Open `https://<computer>:8080` in the browser, accept the certificate warning (self-signed certificate, own
  one see [guide 21](21-certificate-authority.md)), sign in with `admin` / `password` and set your own password.
- Data: `/var/lib/av-pilot`. Settings: `/etc/av-pilot/av-pilot.env` (then `sudo systemctl restart av-pilot`)
  or in the admin menu **Settings** ([guide 27](27-settings.md)).
- The service may open ports below 1024 (e.g. TFTP 69, SNMP traps 162) and bind to a network interface, but
  does not run as root.
- Active firewall: e.g. `sudo firewall-cmd --permanent --add-port=8080/tcp && sudo firewall-cmd --reload` or
  `sudo ufw allow 8080/tcp`.
- **Remove:** `sudo apt remove av-pilot` or `sudo dnf remove av-pilot`. The data in `/var/lib/av-pilot` is kept.

**Other distributions:** extract `av-pilot-<version>-linux-x86_64.tar.gz` and run `./av-pilot-starten.sh`
(data in the `data` folder next to it). `av-pilot.service.example` is included for a service.

## Update and moving

- **.deb/.rpm:** install the new package the same way; the service restarts by itself.
- **tar.gz:** quit AV Pilot, extract the new version into the **same** folder, start again. The `data` folder
  is kept.
- Before every version change AV Pilot makes a backup by itself ([guide 22](22-backup-and-update.md)). A full
  backup can also move between a Docker container and a Linux package: download the backup, upload it on the
  new system and restore it.

## Differences to the Align Controller and Docker

- The data folder is `/var/lib/av-pilot` instead of `/data`; paths in settings (e.g. `TLS_CERT`,
  `LOG_ARCHIVE_DIRS`) refer to the computer. The log archive defaults to `/var/lib/av-pilot/archive`.
- Windows and macOS get no package; run AV Pilot there with Docker (Docker Desktop) and the `.app` file as
  described in the [README](../../../README.en.md#quick-start-docker).
