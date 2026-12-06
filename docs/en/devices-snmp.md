# Devices, SNMP and AV standards


Since v1.29.0 the discovery identifies AV devices more precisely and adds them to a **device
inventory** for monitoring. Admins add, change and delete devices; all other signed-in users see
the tree, status, history and traps **read-only** – without the SNMP tab, credentials, SNMPv3 users,
settings and database maintenance (enforced on the server).

- **Extended discovery:** besides the TCP scan, optional **SNMP v1/v2c/v3** (sysDescr,
  sysObjectID, sysName; v1/v2c with up to 5 communities, v3 with auth MD5/SHA-1/SHA-224/256/384/512
  and privacy DES/AES-128) plus **AV probes**: mDNS/DNS-SD query, listening for SAP/SDP
  announcements (239.255.255.255:9875) and Q-SYS discovery (QDP, 224.0.23.175:2467). Results are
  grouped per host with the detected standards; “Add selected to devices” imports them.
  The multicast probes need `--network host` (as for multi-LAN), otherwise the container cannot see them.
- **AV standards** with their own icon, colour and description:

  | Standard | Detection |
  |---|---|
  | NDI | mDNS `_ndi._tcp`, TCP 5960, text “NDI” |
  | Dante | mDNS `_netaudio-arc/-cmc/-dbc/-chan._udp`, Audinate MAC OUI, text “Dante” |
  | AES67 | SDP with PTP reference clock + L16/L24, text “AES67” |
  | RAVENNA | mDNS `_ravenna._sub._rtsp/_http._tcp`, SDP `a=clock-domain`, text |
  | SMPTE ST 2110 | SDP parameters (raw/90000, 2110TPN, smpte291), text “2110” |
  | NMOS (IS-04/05) | mDNS `_nmos-node/-register/-registration/-query._tcp` |
  | IPMX | NMOS IS-04 query of the Node API (capabilities `transport:hkep`/`transport:privacy`/`usb_class`, transport `usb`), SDP `a=hkep`/`a=privacy`, text “IPMX” |
  | SDVoE | TCP 6970 (SDVoE API server), text “SDVoE”/“BlueRiver”/“AptoVision” in SNMP, banners or mDNS names |
  | AVB/Milan | layer 2, invisible to IP scans: text “AVB/Milan/AVDECC” in SNMP/names, or manual |
  | Q-SYS | QDP multicast, TCP 1710, QSC MAC OUI, text “Q-SYS” |
  | AirPlay | mDNS `_airplay._tcp`, `_raop._tcp` |

  The source of every assignment is shown; standards can be added or excluded manually per
  device. The icons are original, neutral drawings (no vendor logos).
- **Device tree** (network tree icon): grouped by your own groups with sub-folders
  (`Hall 1/FOH`), AV standard, status or vendor, with a filter. Per device: general data, SNMP
  credentials, access (user, password, web URL, “Create connection”), monitoring (poll interval,
  TCP check, uptime, interfaces up/down) and traps.
- **SNMP traps:** receiver on `udp/1162` (v1/v2c traps, v2c informs, v3 traps with auth/priv).
  By default only **verified** traps are stored (community or v3 user of a device in the
  inventory, or the global trap community); informs are only acknowledged for verified senders.
  Rate limit 20/s per source, 500/s overall; traps are kept in the monitoring database (see
  below). To use the standard port 162, publish `-p 162:1162/udp` in Docker.
- **Trap settings** (admins only) are opened from the trap view via **Settings**: global trap
  community, "Also store unverified traps", receiver port and retention period, and the e-mail
  notification.
- **E-mail on traps** (trap settings, admins only): up to 10 recipients. Filters: verified traps only, device selection, trap name/OID include or exclude. Throttling:
  one mail per device and trap every *n* minutes (default 5) and at most *m* mails per hour
  (default 20); suppressed traps are counted in the next mail. Test mail button, last delivery/
  error is shown, changes are audited. Non-admins only see the recipient addresses (in the trap view).
- **E-mail server** (Security → E-mail server, admins only): SMTP server, port, STARTTLS/TLS/none,
  sender, user and password (encrypted in the team vault, write-only), optional certificate check
  bypass; test mail optionally to a separate recipient. Used by the trap notification.
- **Monitoring database (SQLite):** all periodically collected data – every device poll
  (state, SNMP/TCP, interfaces, response time) and all traps – is stored in the embedded
  database `data/monitoring.db` (WAL mode, no extra service). Every hour raw values are
  aggregated into hourly values and data past the retention periods is deleted
  (`MONITORING_RAW_DAYS`, `MONITORING_RETENTION_DAYS`, `TRAP_RETENTION_DAYS`). The monitoring tab
  shows availability, failures and response time for 24 h to 90 days; the last state survives
  restarts. An old `traps.jsonl` is imported on first start and deleted afterwards.
- **Database maintenance** (database icon in device management): size (file + WAL), usage
  (used/free pages, rows, storage, devices and oldest/newest entry per table), free disk space,
  retention, aggregation state and last maintenance. Actions: *Maintain now*, *Check integrity*
  (`PRAGMA integrity_check`), *Compact* (`VACUUM`) and *Delete history*; admins only, all in the
  audit log. For a backup, copy `monitoring.db` with `-wal`/`-shm` while the container is stopped.
- **Security:** communities and passwords are write-only, stored with AES-256-GCM in
  `data/devices/secrets.json` (team master key, AAD = device ID), never displayed and never
  logged. Credentials typed in the discovery dialog are used for that scan only.

---
[← Back to the manual](README.md)
