# Guide 29: AV Pilot and the NETGEAR Align AppHub

Apps reach the NETGEAR Align Controller **only through the NETGEAR Align AppHub**. A self-built `.app`
or the downloads from the GitHub releases cannot be installed there. AV Pilot is not yet available in
the AppHub.

> **v1.61.0 is the first version of AV Pilot that meets the Align AppHub's technical requirements for app
> images.** Earlier versions do not meet them. Only steps on NETGEAR's side remain.

## Running behind a reverse proxy

Since v1.61.0 AV Pilot can run under a sub-path and without its own HTTPS:

| Area | Behaviour |
|---|---|
| Path of the interface | fixed sub-path via `BASE_PATH` (e.g. `/av-pilot`), or the proxy sends it as `X-Forwarded-Prefix`. Requests are accepted with and without the prefix |
| Encryption | `TLS_MODE=off` when the proxy handles HTTPS |
| Liveness | `GET /health` returns `200 {"status":"ok"}`, without login. The detailed check stays `/healthz` |
| Network | `NETWORK_MODE` (`auto`, `host`, `bridge`). Without host network multicast and broadcast detection is skipped; see below |

Every release provides the container image as `ghcr.io/traxpoint/av-pilot:<version>`, with the sha256
digest in `av-pilot-<version>-image.txt` in the release.

## Resources (measured)

Measured with v1.61.0 (release build) and all 9 demo scenarios (350 devices, 9 groups) over 3 minutes:

| Measure | Value |
|---|---|
| Memory empty (after start) | about 22 MB |
| Memory with 350 devices | 175–200 MB |
| CPU at rest | below 1 % of one core |
| Data in `/data` right after loading | about 175 MB |

Demo devices are simulated, not polled over the network. Real SNMP polling, open RDP/VNC sessions and
the nightly database maintenance add CPU and memory. 10 GiB for `/data` is sensible (monitoring
database, app log, three automatic backups); with a smaller volume lower `MONITORING_MAX_MB` and
`LOG_MAX_MB` in the admin menu **Settings**.

## Without host network

- **Works:** SSH, Telnet, RDP, VNC, device inventory, SNMP polling, availability checks, discovery via
  TCP ports and SNMP, mail and webhooks, provided the host routes into the AV networks.
- **Not available:** detection via mDNS, SAP, Q-SYS, sACN, Art-Net and Crestron broadcast; the interface
  list only shows the container; TFTP/SFTP per network card and automatic download addresses (set
  `PUBLIC_HOSTS` instead).
- `NETWORK_MODE=host` or `bridge` overrides the detection.
