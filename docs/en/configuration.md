# Configuration (environment variables)


These settings are made via environment variables of the app (everything else is set in the
interface). **Since v1.59 every value can also be set in the admin menu [Settings](guides/27-settings.md)**
(gear icon in the top bar right next to Help, members of an admin group only). Order: admin menu > environment variable > default. Values are stored
in `data/app-settings.json` and apply after a restart, which the menu triggers. Only `DATA_DIR`,
`AVPILOT_TOKEN` and `SETTINGS_OVERRIDE` exist solely as environment variables. Where and how to enter them on the Align Controller and what valid values look like is
shown in guides [12 to 17](guides/12-environment-variables.md), e.g.
[Pair a second Align Controller](guides/13-active-active.md).

## Web interface and TLS

| Variable | Default | Meaning |
|---|---|---|
| `PORT` | `8080` | Port of the interface (HTTPS; HTTP with `TLS_MODE=off` or `both`) |
| `PORT_AUTO` | `on` | Automatic port choice: if a port of AV Pilot (interface, TLS, TFTP, SFTP, traps) is in use, needs administrator rights or is blocked by browsers, AV Pilot takes the best free port ([guide 34](guides/34-setup-wizard.md#ports-of-the-services-automatic-port-choice)). `off` = use the ports exactly as set and only report conflicts |
| `TLS_MODE` | `https` (with `APP_ID`: `off`) | `https` = HTTPS only · `both` = HTTP on `PORT` and HTTPS on `TLS_PORT` · `off` = HTTP only |
| `TLS_PORT` | `8443` | HTTPS port in `both` mode |
| `TLS_CERT` / `TLS_KEY` | *(empty)* | Your own certificate and key (PEM). Empty = certificate of the own CA if switched on in key management ([guide 21](guides/21-certificate-authority.md)), otherwise self-signed in `data/tls/` |
| `HTTPS_REDIRECT` | `on` | Redirect `http://` requests on the HTTPS port to `https://` via 301 (`off` = disabled) |
| `WEB_ALLOW` | *(empty = all)* | CIDR allowlist for the interface, e.g. `192.168.1.0/24,10.0.0.5` |
| `TRUSTED_PROXIES` | *(empty = none)* | Reverse proxies whose `X-Forwarded-For`/`X-Real-IP` is used for the client IP, `WEB_ALLOW`, login throttling and the audit log, e.g. `127.0.0.1,172.17.0.1`. Without an entry the direct peer address always counts. |
| `WEB_LISTEN_ADDRS` | `0.0.0.0` | Listen only on these IP addresses (comma-separated) |
| `BASE_PATH` | *(empty = `/`)* | Path under which a reverse proxy serves the interface, e.g. `/av-pilot`. Requests are accepted with and without the prefix ([guide 29](guides/29-align-apphub.md)) |

## Sign-in & permissions

| Variable | Default | Meaning |
|---|---|---|
| `SESSION_IDLE_HOURS` | `8` | Hours without use after which a sign-in ends (e.g. browser closed). An open tab keeps the session active. `0` = no idle timeout |
| `SESSION_MAX_DAYS` | `7` | Maximum lifetime of a sign-in in days (1–90), even while it is used |
| `USER_IFACES` | *(empty = all)* | Interfaces regular users may bind connections to (field "Interface" in the connection dialog), e.g. `eth0,wlan0`. Admins may always choose any existing interface |

## Port forwarding

| Variable | Default | Meaning |
|---|---|---|
| `FORWARD_PUBLIC` | `admin` | Who may bind forwards to network addresses (anything except `127.0.0.1`/`::1`)? `admin` = admins only · `all` = all users · `off` = nobody |
| `FORWARD_ALLOW` | private networks | Source IPs a forward on a network address accepts (CIDR list). Default: `127.0.0.0/8,::1/128,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16,fc00::/7,fe80::/10` |

A SOCKS5 proxy (`-D`) on a network address only starts with a username and password
(RFC 1929). Enter them in the browser, or use `curl --socks5-hostname user:pass@controller:1080`.

`TLS_MODE=off` only makes sense behind a reverse proxy with TLS, as passwords would otherwise
be sent unencrypted.

## Firmware servers

| Variable | Default | Meaning |
|---|---|---|
| `TFTP_SERVER` | `off` | `on` = TFTP server permanently on (read-only, cannot be switched off in the app). With `off` it starts when an admin chooses it during a firmware upload or with the switch in the firmware dialog |
| `TFTP_SERVER_PORT` | `1069` | UDP port (69 requires root) |
| `TFTP_ALLOW` | `192.168.0.0/16,10.0.0.0/8,172.16.0.0/12` | CIDR allowlist for TFTP clients |
| `TFTP_LISTEN_ADDR` | `0.0.0.0` | Only with `TFTP_SERVER=on`: listen only on these IP addresses (instances switched in the app bind to their interface) |
| `SFTP_SERVER` | `off` | `on` = SFTP server permanently on (read-only; host key in `data/ssh_host_ed25519`). With `off` it starts when an admin chooses it during a firmware upload or with the switch in the firmware dialog |
| `SFTP_SERVER_PORT` | `2222` | TCP port |
| `SFTP_LISTEN_ADDR` | `0.0.0.0` | Only with `SFTP_SERVER=on`: listen only on these IP addresses (instances switched in the app bind to their interface) |
| `FW_SERVICE_MAX_IFACES` | `6` | Maximum number of network interfaces TFTP or SFTP may run on at the same time (1–64; one instance per interface) |
| `PUBLIC_HOSTS` | *(empty = automatic)* | IP addresses shown as download addresses in the firmware dialog (e.g. in bridge mode) |
| `NETIF_KINDS` | *(empty = automatic)* | Set the kind of single interfaces when detection is wrong, e.g. `eth1=wireless,usb0=wired` (values `wired`, `wireless`, `virtual`). Controls the LAN/Wi-Fi marking and the longer Wi-Fi timeouts of discovery |

## SNMP

| Variable | Default | Meaning |
|---|---|---|
| `SNMP_TRAP` | `on` | `off` = disable the trap receiver |
| `SNMP_TRAP_PORT` | `1162` | UDP port of the trap receiver (162 requires root) |
| `SNMP_TRAP_LISTEN_ADDR` | `0.0.0.0` | Only listen on these IP addresses |

## Logging

| Variable | Default | Meaning |
|---|---|---|
| `LOG_RETENTION_DAYS` | `30` | Initial retention of the app log (1–30 days; adjustable in the UI afterwards) |
| `LOG_MAX_MB` | `1024` | Initial maximum size of all log files (10–1024 MB) |
| `LOG_LEVEL` | `info` | Initial "store from level": `debug`, `info`, `warn`, `error` |
| `LOG_ARCHIVE_DIRS` | `/archive` | Comma-separated archive targets (mounted volumes, e.g. USB drive or SSD); only these can be chosen in the UI. Must be writable for UID 10001 |

Values saved in the UI (`logs/settings.json`) take precedence. See [guide 10](guides/10-logging.md).

## Audit, SIEM and other

| Variable | Default | Meaning |
|---|---|---|
| `AUDIT_RETENTION_DAYS` | `90` | Delete audit events after this many days (0 = never) |
| `MONITORING_RAW_DAYS` | `7` | Keep raw device poll values for this many days (min. 1), then hourly values only |
| `MONITORING_RETENTION_DAYS` | `365` | Delete hourly values after this many days (0 = never) |
| `TRAP_RETENTION_DAYS` | like `AUDIT_RETENTION_DAYS` (`90`) | Delete traps after this many days (0 = never) |
| `MONITORING_MAX_MB` | `5120` | Size limit of the monitoring database in MB (0 = none, min. 100); above it maintenance deletes the oldest raw values, then the oldest hourly values (the last day of raw values and 7 days of hourly values are kept) |
| `ALERT_RETENTION_DAYS` | `365` | Delete ended threshold alerts after this many days (0 = never) |
| `HEARTBEAT_URL` | *(empty)* | URL that AV Pilot calls regularly as long as self-monitoring reports no fault (e.g. Healthchecks.io, Uptime Kuma push). If the calls stop, the external service reports the outage |
| `HEARTBEAT_INTERVAL` | `60` | Interval of the heartbeat calls in seconds (30–3600) |
| `HEARTBEAT_MAIL_HOUR` | *(empty)* | Hour (0–23, UTC) for a daily status mail to the alert recipients |
| `CLOCK_NTP_SERVER` | *(empty)* | NTP server for the hourly clock check (e.g. the Align Controller's IP); without it the `Date` header of `HEARTBEAT_URL` is used as reference |
| `SIEM_MODE` | `off` | `syslog_udp` (e.g. Wazuh), `syslog_tcp` or `webhook` (HTTP POST, JSON) |
| `SIEM_TARGET` | `127.0.0.1:514` | `host:port` for syslog or URL for the webhook |
| `DATA_DIR` | `/data` (locally `./data`; .deb/.rpm: `/var/lib/av-pilot`) | Data directory; mount it as a volume |
| `BACKUP_AUTO` | `on` | Automatic backup of the old data at the first start of a new version (`off` = none). See [guide 22](guides/22-backup-and-update.md) |
| `BACKUP_KEEP` | `3` | Number of automatic backups (before update / before restore) kept in `data/backups`, 1–20 |
| `AVPILOT_TOKEN` | *(empty)* | Only on the very first start: initial password for `admin`. Not an API token |
| `RUST_LOG` | `info` | Level of the console output |
| `HOSTNAME` | host name of the container | Name of this node in mails, webhooks and syslog messages |
| `MULTIEXEC_TIMEOUT` | `60` | Multi-Exec: maximum run time of a command per connection in seconds (5–3600) |
| `NETWORK_MODE` | `auto` | `auto` = detect whether the container sees the controller's network cards · `host` = full functionality · `bridge` = own container network: multicast detection skipped, hints in discovery and firmware ([guide 29](guides/29-align-apphub.md)) |
| `SETTINGS_OVERRIDE` | `on` | `off` = ignore all values saved in the admin menu **Settings** (emergency brake if a value prevents access). Environment variable only |
| `PEER_URL` | *(empty)* | Active-active: address of the second AV Pilot node, e.g. `https://10.0.0.2:8080` (empty = no redundancy) |
| `PEER_KEY` | *(empty)* | Active-active: shared key of both nodes, at least 32 characters |
| `PEER_ADOPT` | `off` | Active-active: `on` = this node takes over the partner's configuration at the first sync and discards its own devices including history. Only needed if both nodes already had devices; set back to `off` afterwards |
| `PEER_ALLOW_HTTP` | `off` | Active-active: `on` allows `PEER_URL` with `http://` (isolated networks only; content is still signed and the configuration encrypted) |
| `PEER_TLS_VERIFY` | `auto` | Active-active: verify the partner's TLS certificate against the root of the own CA. `auto` = once both nodes use a certificate of this CA, `on` = always (no connection without a shared CA), `off` = never (content stays signed). See [guide 21](guides/21-certificate-authority.md) |
| `PEER_TRAPS` | `local` | Active-active: `local` (traps to one node only), `both` (to both, only the responsible node notifies), `relay` (forward to the partner) |

## Data directory

| Path in `/data` | Contents |
|---|---|
| `store.json` | Connections, groups, macros & scripts (library), key registry (without vault secrets) |
| `auth.json` | Users, groups, sessions, LDAP and OIDC configuration |
| `vaults/` | Encrypted per-user vaults and the team vault |
| `keys/` | Private SSH keys |
| `known_hosts` | Known host keys (trust on first use) |
| `rdp_known_hosts.json` | Known RDP server keys (SHA-256, trust on first use) |
| `firmware/` | Firmware repository |
| `devices/` | Device inventory and monitoring settings (`inventory.db`, SQLite; up to v1.37 `devices.json`, kept as `devices.json.migriert` after the import), encrypted device credentials (`secrets.json`) |
| `monitoring.db` (+ `-wal`, `-shm`) | Monitoring database (SQLite): poll history, hourly values, traps |
| `archives/` | Server-side archives |
| `audit.jsonl` | Audit log (rotated at about 5 MB, 5 backups `audit.jsonl.1`–`.5`) |
| `logs/` | App log: `app-YYYY-MM-DD-NNN.jsonl` (one part per 16 MB), `settings.json`, `events.json`; max. 30 days / 1 GB |
| `tls/` | Self-signed certificate |
| `ca/` | Own certificate authority (root key only encrypted, intermediate CA, web interface certificate) |
| `sshca/` | SSH certificate authority (`sshca.json`, keys `user_ca`/`host_ca`, 0600) |
| `backups/` | Full backups (`*.avpbak`): manual (encrypted), automatic before updates/restores (unencrypted); `last-restore.json` |
| `app-settings.json` | Parameters saved in the admin menu **Settings** (0600), plus a pending confirmation of network changes |
| `app-version.json` | Version that last wrote the data (triggers the automatic backup on a version change) |
| `peer-node.id` | Node ID for active-active |
| `ssh_host_ed25519` | Host key of the SFTP server |

Sensitive files are created with permissions `0600`. Private keys in `keys/` are only protected
by their own passphrase, so secure the volume accordingly.

> **Older installations:** connections without an owner (created before the vault was
> introduced) are migrated automatically at startup from v1.28.0: the first admin becomes the
> owner and the credentials move to the team vault (team connection). Users who can see them can
> still use them, but can no longer view or edit them. The same applies to imported connections.

---
[← Back to the manual](README.md)
