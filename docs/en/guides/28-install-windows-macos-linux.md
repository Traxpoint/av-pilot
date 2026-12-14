# 28 · Install AV Pilot on Windows, macOS and Linux

Next to the `.app` for the NETGEAR Align Controller, every [release](https://github.com/Traxpoint/av-pilot/releases)
since v1.60 ships AV Pilot as a stand-alone program for Windows, macOS and Linux – no Docker, all features.
This guide is also in the app: **F1** → **Guides** → *Install AV Pilot on Windows, macOS and Linux*.

Typical use: a computer (server, mini PC, notebook) in the network of the AV devices, as long as the Align
Controller itself does not accept third-party apps, or for on-site service work.

## Pick the right file

![Which file for which system?](../../../static/help/en/inst-choose.png)

| System | File | Requirement |
|---|---|---|
| NETGEAR Align Controller / Docker | `av-pilot-<version>-app.zip` | see [README](../../../README.en.md#installation-on-the-netgear-align-controller) |
| Windows | `av-pilot-<version>-windows-x86_64.zip` | Windows 10 or 11, 64-bit (x64) |
| macOS | `av-pilot-<version>-macos-universal.tar.gz` | macOS 11 or later, Apple silicon and Intel |
| Debian, Ubuntu | `av-pilot_<version>-1_amd64.deb` | Debian 10+, Ubuntu 20.04+ (x86_64), systemd |
| Red Hat, Rocky, Alma, Fedora | `av-pilot-<version>-1.x86_64.rpm` | RHEL/Rocky/Alma 8+, Fedora (x86_64), systemd |
| other Linux | `av-pilot-<version>-linux-x86_64.tar.gz` | x86_64, glibc ≥ 2.28 |

`SHA256SUMS` in the same release lists the checksums of all files:
`sha256sum -c SHA256SUMS --ignore-missing` (Windows: `Get-FileHash <file>` and compare).

The computer needs network access to the AV devices (wired or Wi-Fi; several interfaces are fine).
Default ports to allow in the computer's firewall:

| Port | Purpose |
|---|---|
| 8080/TCP | web interface (HTTPS) |
| 1069/UDP | TFTP server for firmware (only when switched on) |
| 2222/TCP | SFTP server for firmware (only when switched on) |
| 1162/UDP | SNMP traps (let devices send to port 1162 or change the port) |

## Windows

![Windows: extract, start, firewall, sign in](../../../static/help/en/inst-win.png)

1. Extract the ZIP into a folder of its own, e.g. `C:\AV-Pilot`. **Not** into `C:\Program Files`: AV Pilot
   keeps its data in the `data` folder next to `av-pilot.exe` and must be able to write there.
2. Double-click **AV Pilot starten.cmd**. Windows SmartScreen reports an unknown program (it is not signed
   by Microsoft): *More info* → *Run anyway*. The window shows the output; closing it quits AV Pilot.
3. The Windows firewall asks: **Allow access** (private networks). Without it other computers cannot reach
   the interface, and SNMP traps/TFTP do not arrive.
4. The browser opens `https://localhost:8080`. Accept the certificate warning (self-signed certificate, own
   one see [guide 21](21-certificate-authority.md)), sign in with `admin` / `password` and set your own password.

**Always on:** right-click **Autostart einrichten.cmd** → *Run as administrator*. This creates the scheduled
task "AV Pilot" (starts at boot, even without anyone signed in, as SYSTEM, without time limit, restart after a
crash) and allows `av-pilot.exe` in the Windows firewall. **Autostart entfernen.cmd** (also as administrator)
undoes both. Do not move the folder afterwards.

## macOS

![macOS: extract, open, network, sign in](../../../static/help/en/inst-mac.png)

1. Double-click the `.tar.gz` and put the resulting folder e.g. into your home folder (not *Applications*).
2. Right-click **AV Pilot starten.command** → *Open* → *Open*. Only needed the first time because the
   program is not signed by Apple; the script removes the quarantine flag of `av-pilot` itself. A Terminal
   window shows the output; closing it quits AV Pilot.
3. If macOS asks "Accept incoming network connections?": **Allow**. For discovery in the local network,
   macOS 15 may also ask for **local network** access – allow it as well (System Settings → Privacy &
   Security → Local Network).
4. The browser opens `https://localhost:8080`: sign in with `admin` / `password`.

**Always on:** double-click **Autostart ein-aus.command**. AV Pilot then runs in the background at every
login and restarts after a crash (LaunchAgent, output in `data/av-pilot-console.log`). Run it again to
switch autostart off.

## Linux (.deb and .rpm)

![Install the Linux packages](../../../static/help/en/inst-linux.png)

```bash
# Debian / Ubuntu
sudo apt install ./av-pilot_<version>-1_amd64.deb
# Red Hat / Rocky / Alma / Fedora
sudo dnf install ./av-pilot-<version>-1.x86_64.rpm
```

- The package creates the system user `avpilot` and the systemd service **av-pilot**, enables it and starts
  it right away. Check: `systemctl status av-pilot`, output: `journalctl -u av-pilot -f`.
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

- **Windows, macOS, tar.gz:** quit AV Pilot (or stop the autostart task), extract the new version into the
  **same** folder and replace the files, start again. The `data` folder is kept.
- **.deb/.rpm:** install the new package the same way; the service restarts by itself.
- Before every version change AV Pilot makes a backup by itself ([guide 22](22-backup-and-update.md)). A full
  backup can also move between systems, e.g. from the Docker container to a Windows computer: download the
  backup, upload it on the new system and restore it.

## Differences to the Align Controller and Docker

- The data folder is not `/data` but see above; paths in settings (e.g. `TLS_CERT`, `LOG_ARCHIVE_DIRS`)
  refer to the computer.
- **Windows:** a connection or scan "via interface X" uses that interface's address as source; for UDP (SNMP,
  mDNS) Windows decides by its routes. With several networks in the same address range prefer Linux.
- **macOS/Windows:** the kind of an interface (LAN/Wi-Fi) is detected by its name; set it with `NETIF_KINDS`
  if needed (e.g. `en0=wireless`).
- The programs are not signed by Microsoft or Apple. If that is not acceptable, use Docker (Docker Desktop)
  with the `.app` file as described in the [README](../../../README.en.md#quick-start-docker).
