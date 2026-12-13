# 23 · Install firmware on devices (scheduled, over LAN or Wi-Fi)

AV Pilot does not only offer firmware for download – it sends the **install command** to the devices
itself, now or at a planned time, over LAN or Wi-Fi. Every step goes to the **installation log**,
which can be exported as a log file. The guide is also in the app: **F1** → **Guides** →
*Install firmware on devices*.

Installation, templates and log are for admins only.

## Up to 5 versions per device type

![Firmware repository with version counter](../../bilder/56-fw-ablage-en.png)

1. The firmware dialog has three tabs: **Repository**, **Installation** and **Installation log**.
2. Each device type shows how many of its **5 versions** are used. A 6th version is refused – delete an
   old one first. Uploading the same version again replaces the file. Firmware used by a planned or
   running installation cannot be deleted.

## Plan an installation

![Plan an installation](../../bilder/57-fw-installation-en.png)

1. Choose the **firmware version** (★ = recommended version of the type).
2. Choose the **command template** (see below).
3. **Controller interface**: *Automatic* uses the address over which the controller reaches the device –
   LAN **or Wi-Fi** (routing table or the interface from the device data). Or pick an interface, e.g.
   `wlan0`. If TFTP or SFTP is not running there yet, AV Pilot starts it on that interface.
4. **Time**: *Now* or *Planned* (browser local time, at most one year ahead). Missed by more than
   60 minutes (app was off) → not run, status *Missed*.
5. Select the **devices**. The warning sign means: user name or login password missing in the
   device access (device → Access).
6. **Plan installation**: one job per device. At most 4 installations run at the same time, one per
   device. Planned jobs can be cancelled below; running ones cannot.

## Command templates

![Command template](../../bilder/58-fw-vorlage-en.png)

AV Pilot does not guess manufacturer commands: enter the command from the device manual.

- **SSH command**: runs with the user name + login password of the device access (port from the device
  access, otherwise 22). Chain commands with `&&` – the exit code of the last command decides. Output
  (stdout and stderr) is logged line by line.
- **HTTP API call**: GET/POST/PUT/PATCH to a manufacturer API, optional body (e.g. JSON), basic auth with
  the device access and “accept self-signed certificate”. Success = HTTP 2xx.
- **Device fetches file via**: TFTP, SFTP or HTTP – that is what `{url}` stands for. HTTP is a one-time
  link `/fwdl/<token>/<file>` on AV Pilot's web server (valid until 2 h after the job, no sign-in;
  with `TLS_MODE=https` using the app certificate).
- Optional: **success only if output contains** / **failure if output contains**, **time limit**
  (10–3600 s).

| Placeholder | Value |
|---|---|
| `{url}` | download address for the chosen transfer |
| `{tftp_url}`, `{sftp_url}`, `{http_url}` | address per transfer (`{http_url}` only with HTTP) |
| `{server}`, `{tftp_port}`, `{sftp_port}` | controller address for this device (LAN/Wi-Fi) and ports |
| `{path}` | `<type>/<version>/<file>` (path on TFTP/SFTP) |
| `{file}`, `{version}`, `{type}`, `{sha256}`, `{size}` | firmware details |
| `{host}`, `{device}`, `{user}` | device address, device name, user of the device access |

*Insert example* offers starting points (BusyBox/TFTP, curl/HTTP, device CLI, manufacturer API with
JSON) – test them on one device first.

## Installation log and export

![Installation log](../../bilder/59-fw-protokoll-en.png)

1. Filter by period, status and text. **CSV**, **JSONL** and **.log** export all lines of the filtered
   installations – like the *Logging* menu.
2. Every installation with time, device, firmware, template, **network** (interface, LAN/Wi-Fi) and
   status; duration and how often the device downloaded the file. Click a row to see its log.
3. **Export log file** downloads the log of this installation as `.log`; **Try again** creates a new job
   with the same template (now).

The log contains: planning (who, what, when), server address and interface, started service, download
address, command or HTTP call, device output, **downloads by the device** (TFTP/SFTP/HTTP, with device
IP) and the result. Passwords never appear. A summary also goes to the app log (category *firmware*,
events `firmware.install.*`).

Retention: up to 1000 installations or 365 days in `/data/firmware_install.json` (part of the full
backup). Jobs run on the node where they were planned (active-active: not synchronised).

## Limits

- Whether the device really applied the firmware is only shown by its answer/output. A separate version
  check afterwards is not automatic.
- Telnet-only devices and SSH with a key instead of a password are not supported yet.
- Tested with simulated devices in a network namespace (SSH + BusyBox TFTP, curl/HTTP and a simulated
  manufacturer API), not with real hardware.
