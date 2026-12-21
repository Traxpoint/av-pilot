# Devices, SNMP and AV standards


Since v1.29.0 the discovery identifies AV devices more precisely and adds them to a **device
inventory** for monitoring. Admins add, change and delete devices; all other signed-in users see
the tree, status, history and traps **read-only** – without the SNMP tab, credentials, SNMPv3 users,
settings and database maintenance (enforced on the server).

**Fixed limit: 500 devices** (since v1.73.0, `devices::MAX_DEVICES`, deliberately not configurable).
Reason: load test 2026-12 – from about 1000–2000 SNMP devices the controller and the UI run short
(`GET /api/devices` > 30 s at 2000). Enforced on the server for `POST /api/devices` (400
`{"error":"device_limit"}`), `POST /api/devices/import` (new devices above the limit are skipped; reply
`created`, `updated`, `skipped`, `device_count`, `device_limit`) and demo scenarios (summary
`devices_skipped`). `GET /api/devices` returns `device_limit`. Inventories above the limit (legacy,
restored backup, active-active sync with an older partner) are never cut down; only new devices are
blocked and a warning is logged at start.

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
  | sACN (E1.31) | **passive**: listening to the sACN multicast groups 239.255.0.1–239.255.0.16 (universes 1–16) and Universe Discovery 239.255.250.214 on UDP 5568 – gives source name and universes; text “sACN”/“E1.31”/“Net3” |
  | Art-Net | **active**: one ArtPoll (UDP 6454, read-only query) to the broadcast address of the scanned networks, or unicast to routed targets, only via the selected interface; the ArtPollReply gives short/long name, port addresses, MAC and RDM flag. Passive: ArtPoll (console/controller) and broadcast ArtDmx from other devices. Artistic Licence MAC OUI, text “Art-Net” |
  | RDM/RDMnet (E1.20/E1.33) | RDM flag (Status1) in the ArtPollReply, ArtTodData, mDNS `_rdmnet._tcp` (RDMnet broker), text “RDM”/“RDMnet” |
  | OSC | mDNS `_osc._udp`, `_osc._tcp`, `_qlab._tcp`; TCP 3032 (ETC Eos), TCP 53000 (QLab) – add these ports to the port list if needed |
  | KiNET | Color Kinetics MAC OUI, text “KiNET”/“Color Kinetics” (no public discovery protocol) |
  | MA-Net | MA Lighting MAC OUI, text “grandMA2/3”/“MA-Net” (proprietary, cannot be queried) |
  | Crestron (DM NVX, control processors) | **active**: autodiscovery UDP 41794 (host name, model, firmware, MAC; broadcast into the scanned networks or unicast), TCP 41794/41796 (CIP); MAC OUI 00:10:7F, sysObjectID 1.3.6.1.4.1.3212, text “Crestron”/“DM-NVX”/“NVX” |
  | AMX SVSI / NetLinx | **active**: `getStatus` to TCP 50002 (N-Series API, reply `SVSI_TXGEN2:…`/`SVSI_RXGEN2:…`), TCP 1319 (ICSP); **passive**: AMX beacons UDP 9131 (239.255.250.250); MAC OUIs 00:19:0B (SVSI) and 00:60:9F (AMX), text “SVSI”/“NetLinx”/“AMX” |
  | Matrox (ConvertIP, Maevex, Monarch) | MAC OUI 00:20:FC, mDNS host name `mtxcip-…`, text “Matrox”/“Maevex”/“ConvertIP”; ConvertIP also via NMOS/IPMX |
  | Lightware (UBEX, VINX, TPN/TPX, Taurus/MMX) | **active**: LW3 on TCP 6107 (`GET /.ProductName`, `/.FirmwareVersion`, `/.SerialNumber`, `/MANAGEMENT/STATUS.CpuTemperature`); text “Lightware”/“UBEX”/“VINX” |
  | AES70/OCA | mDNS `_oca._tcp`, `_oca._udp`, `_ocaws._tcp`; text “AES70”/“OCP.1” |
  | PTP (IEEE 1588, SMPTE ST 2059) | **passive**: listening on UDP 319/320 (224.0.1.129) – Announce/Sync = grandmaster or leader, Delay_Req = follower, with domain, clock class, priority and vendor from the clock ID; SDP `a=ts-refclk:ptp`; text “PTP”/“IEEE 1588”/“ST 2059” |
  | SMPTE ST 2022-6/-7 | SDP `SMPTE2022-6/27000000`, `a=group:DUP`; NMOS media type `video/SMPTE2022-6`; text “ST 2022”/“2022-6”/“2022-7” |
  | JPEG XS | SDP `jxsv/90000`; NMOS media type `video/jxsv`; text “JPEG XS” |
  | SRT | no fixed port, only text “SRT”/“Secure Reliable Transport” in SNMP/names (or an own standard with a port) |
  | ONVIF/RTSP | **active**: WS-Discovery probe (UDP 3702, 239.255.255.250) – name, model, manufacturer and types from the scopes; TCP 554 (RTSP) in the port list; text “ONVIF” |
  | PJLink | **active**: TCP 4352 – greeting `PJLINK 0/1`; without password `%1NAME`, `%1INF1` (manufacturer), `%1INF2` (model), `%1CLSS`; class 2 search `%2SRCH` (UDP 4352, only into the scanned networks); text “PJLink” |
  | VISCA over IP | **active**: `CAM_VersionInq` to UDP 52381 – vendor, model and ROM IDs; text “VISCA” |
  | Google Cast | mDNS `_googlecast._tcp` (TXT `md` = model, `fn` = name); TCP 8009 in the port list; text “Chromecast”/“Google Cast” |
  | UPnP/SSDP/DLNA | **active**: M-SEARCH (UDP 1900, 239.255.255.250) and the device description at LOCATION (only on the responding device itself: manufacturer, model, name, serial number); text “UPnP”/“DLNA”. Generic standard: also reported by PCs and routers, such hits are not ticked automatically in discovery |
  | LLDP | only with **SNMP** in the scan: LLDP-MIB (1.0.8802.1.1.2) of the switches reached via SNMP – neighbours with management address, system name, description and switch port; the switch itself gets LLDP. Raw LLDP frames (EtherType 0x88CC) are not captured |
  | PosiStageNet (PSN) | **passive**: listening on UDP 56565 (236.10.10.10) – system name from the info packet; text “PosiStageNet” |
  | RTP-MIDI/AppleMIDI | mDNS `_apple-midi._udp`; text “RTP-MIDI”/“AppleMIDI” |
  | Ember+ | **active**: S101 keep-alive to TCP 9000 (common port, e.g. DHD; reply with an S101 frame); text “Ember+” |
  | MVR-xchange | mDNS `_mvrxchange._tcp`; TCP 42424 (grandMA3) in the port list; text “MVR-xchange” |
  | KNXnet/IP | **active**: SEARCH_REQUEST to UDP 3671 (224.0.23.12) – device name, serial number, MAC, individual address; text “KNX” |

  **Lighting control:** the option **Detect lighting control** (on by default) enables sACN listening
  and ArtPoll. Port 6454 is bound briefly for this; if it is in use, AV Pilot polls from a free port
  (Art-Net 4 nodes may then not answer). Older or vendor-specific protocols without a public query
  (Pathport, Strand ShowNet, ENTTEC ESP, ETCNet2) are not detected – such devices usually also speak
  sACN or Art-Net today. Further lighting MAC vendors (ETC, Pathway, Strand, Avolites, Martin, Robe,
  High End, Chauvet, GLP, Clay Paky) are shown as vendor. Lighting devices automatically get the
  device type **Lighting** with its own alert template.

  **Codecs and control systems:** the option **Detect codecs and controllers** (on by default) enables
  the Crestron, AMX/SVSI and Lightware queries and listening for AMX beacons. All queries are
  read-only. The model or reply gives the **role**: encoder, decoder, encoder/decoder (e.g. DM-NVX-35x,
  UBEX-F110), switcher (Taurus, MMX, DMPS, SVSI window processor), recorder or **control system**
  (Crestron CP/MC/PRO/RMC/VC-4, AMX NX/NI/NetLinx). Control systems get the device type **Control
  system** (template “Control system”: manufacturer API, response time, CPU, memory, temperature), codecs
  the type **Video**. The template “Codec API” warns for all platform devices when the manufacturer API
  stops answering; both templates are added once on update. During monitoring (switch **Query
  manufacturer API**) AV Pilot queries Crestron by autodiscovery unicast or CIP port, SVSI by
  `getStatus`, NetLinx via the ICSP port and Lightware via LW3; metric `api_down`, for Lightware also
  `temp` (“CPU (LW3)”). Firmware changes are written to the app log (`device.firmware`). So far this has
  only been tested with simulated devices that follow the manufacturer documentation.

  **More standards** (since v1.78): the option **Detect more standards** (on by default) listens for
  PTP and PosiStageNet, sends a WS-Discovery, SSDP, KNX and PJLink search once (twice per scan) and
  queries PJLink (TCP 4352), VISCA (UDP 52381) and Ember+ (TCP 9000) per host – like the codecs, all
  targets up to 256, otherwise only hosts that answered. With SNMP it also reads the LLDP neighbours of
  the switches. Everything is read-only. Found data (manufacturer, model, name, firmware, MAC) is taken
  over as vendor data when adding the device, the info lines (PTP role, UPnP type, LLDP port …) go to the
  master data. Device types: cameras, projectors, ST 2022/JPEG XS/SRT → **video**, AES70 → **audio**, KNX
  and Ember+ → **control**, PSN and MVR-xchange → **lighting**. PTP ports 319/320 are privileged:
  without root or `CAP_NET_BIND_SERVICE` (set in the .deb/.rpm service) PTP listening silently stays off.

  **AMX SVSI** (since v1.78): AV Pilot additionally listens for SVSI discovery packets (UDP 50019,
  239.254.12.16), parses the XML reply of the windowing processor (N3510), derives the model from the
  start of the serial number (e.g. `N2412A-1492000011` → N2412A) and, in monitoring, asks a second time
  after a short pause when port 50002 is busy with a control system (the port accepts one connection).

  **Versions and variants** (since v1.81): for many standards AV Pilot also shows the version or variant –
  in Discovery and on the device as an addition to the standard badge (tooltip with the source), and in
  the master data under "Versions/variants". Only what devices report anyway is used:

  | Standard | Variants | Source |
  |---|---|---|
  | NDI | NDI 5/6 (or SDK version such as 5.6), NDI\|HX, HX2, HX3, NDI Bridge, NDI Discovery Server | mDNS name/TXT, model, sysDescr, banner; TCP 5959 (Discovery Server) and 5990 (Bridge) are checked briefly on NDI devices |
  | Dante | AES67 mode active, Dante Domain Manager (server), platform (Brooklyn II/3, Ultimo, Broadway …), firmware | SAP/SDP together with Dante, mDNS `_dante-ddm-*`, TXT `router_info`/`router_vers` |
  | AVB | Milan or "AVB (no Milan hint)" | text "Milan" in name/model/sysDescr (AVDECC itself is layer 2 and not visible over IP) |
  | SMPTE ST 2110 | -20 (video), -22 (compressed), -30 (audio), -31 (AES3), -40 (data/ANC) | SDP media lines (SAP), IS-04 flows (`media_type`), text |
  | NMOS | IS-04 node/registry/query with versions, IS-05/-07/-08/-11/-12/-14 with version, HTTPS, IS-10 | mDNS service + TXT `api_ver`/`api_proto`/`api_auth`, node API `/x-nmos/`, device controls |
  | ONVIF | Profile S, T, G, M, Q, C, A, D | WS-Discovery scopes `onvif://www.onvif.org/Profile/…` |
  | PJLink | Class 1 / Class 2 | `%1CLSS ?`, reply to the Class 2 search `%2SRCH` |
  | PTP | SMPTE ST 2059-2, AES67 media profile, IEEE 1588 default, IEEE 802.1AS; PTPv2.1 | domain and message intervals (an estimate, marked as such in the tooltip), `minorVersionPTP` |
  | RDM | RDM over Art-Net, RDMnet (E1.33), RDM (E1.20) | ArtPollReply/ArtTodData, mDNS `_rdmnet._tcp`, text |
  | Art-Net | Art-Net 4, Art-Net 3/4, Art-Net I/II | Status2/Status3 of the ArtPollReply |
  | KNX | Tunnelling, routing, KNX IP Secure (each with version) | service families of the KNXnet/IP search response |

  When a device is added or taken over again, new entries for a standard replace the old ones; other
  standards stay. Tested with simulated devices (`variant_sim.py`), not with real hardware.

  **Own AV standards** (since v1.42, star icon above the tree, admins only): name, description,
  icon/colour, optional device type and detection features – TCP ports, mDNS service types, MAC
  prefixes, keywords (banner, sysDescr, mDNS name, model), sysObjectID prefixes and up to two HTTP(S)
  queries with a marker in the response header/body; mode “one feature is enough” or “all feature
  types”. No regular expressions (plain ASCII substrings with length limits); max. 32 standards, 16
  extra ports and 16 mDNS types across all active standards, HTTP to at most 256 hosts per scan,
  responses capped at 256 KiB, no redirects, no proxy. API key `c_<id>`; stored in the settings
  (inventory.db, active-active sync). API: `GET /api/av/custom` (all signed-in users, non-admins
  without features), `POST`/`PUT /api/av/custom[/{id}]`, `DELETE /api/av/custom/{id}`,
  `POST /api/av/custom/test` (admins). See [guide 18](guides/18-own-av-standards.md).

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

## Devices & monitoring window and status dots (since v1.47)

- **Own window instead of a dialog:** Devices & monitoring opens as a non-modal window above the
  workspace; sidebar, connections and terminals stay usable. Drag the title bar to move it (or use
  the arrow keys while the title bar has focus), drag edges and corners to resize, buttons at the top
  right: **minimize** (the bar at the bottom left restores it), **maximize / restore** (also
  double-click the title bar), **close**. Position, size, maximized state and the last tab are kept in
  the browser (`localStorage` `avpilot_win_devices`, `avpilot_win_devices_tab`). Below 760 px width the
  window is always maximized. Opening a connection from the window minimizes it.
- **Discovery tab** (admins only): the former network discovery; the radar button in the toolbar is
  gone. Imported devices appear right away in the Devices tab.
- **Status dot = availability:** green = reachable, red = not reachable, grey = not checked yet, ring
  only = last check outdated (older than three times the check interval, at least 3 minutes). The
  tooltip shows time and kind of the check (SNMP, API, TCP, reachability). The window reloads the
  state every 15 s without discarding open forms.
- **Reachability check for every device:** devices without their own monitoring (no SNMP, no TCP
  check port, no vendor API) are probed over TCP at least every 60 s: access port, ports found by
  discovery, then 80/443/22/23 (at most 6 ports, 2 s timeout, in parallel). A refused connection also
  counts as reachable – ICMP ping needs root privileges. These checks go into the history but raise
  **no alerts, e-mails, webhooks or syslog**; state changes appear in the app log as info only.
  Monitored devices behave as before (polling interval, alerts). API: `status.reach_ok`,
  `check_interval`, `monitored` per device.

## Thresholds and alerts

From v1.36.0 AV Pilot evaluates the values collected via SNMP against thresholds
(how to: [guide 11](guides/11-thresholds-and-alerts.md)).

| Measurement | Source (MIB) | Unit |
|---|---|---|
| CPU load | HOST-RESOURCES `hrProcessorLoad`, UCD-SNMP `ssCpuIdle`, CISCO-PROCESS | % |
| Memory | HOST-RESOURCES `hrStorage` (RAM), UCD-SNMP `memTotal/memAvail/memBuffer/memCached` | % |
| Storage/flash | HOST-RESOURCES `hrStorage` (fixed disk, flash) | % per drive |
| Temperature | ENTITY-SENSOR (celsius, scale/precision), LM-SENSORS, NETGEAR BOXSERVICES, CISCO-ENVMON | °C per sensor |
| Fan / power supply | ENTITY-SENSOR (rpm, operStatus), NETGEAR BOXSERVICES (state failed), CISCO-ENVMON | fault 0/1 |
| Utilisation, errors, discards, multicast | IF-MIB `ifXTable` (64-bit counters, `ifHighSpeed`), else 32-bit with wrap handling | %, per minute |
| Link lost | IF-MIB `ifOperStatus` while `ifAdminStatus` is up (remembered 24 h) | 0/1 per port |
| PoE budget / PoE fault | POWER-ETHERNET `pethMainPse*`, port detection fault/otherFault | %, 0/1 |
| IGMP querier / groups | IGMP-STD-MIB (querier, cache) | 0/1, count |
| PTP offset / fault | PTPBASE-MIB (RFC 8173): offset from master, port state (faulty, disabled …) | µs, 0/1 |
| Reachability, response time, reboot | poller (SNMP/TCP), `sysUpTime` | 0/1, ms |
| Own OID | any OID, number or text, optionally rate per minute | any |

- **Polling:** GETBULK walks (v2c/v3, v1 with GETNEXT). Unsupported MIB groups are retried after an
  hour. Poller tick 5 s, interval at least 15 s, at most 24 h.
- **Intervals:** fixed per device or "Default" (`snmp.poll_inherit`): then the most specific group's
  interval from *Intervals per group*, otherwise the global default (300 s).
- **Rules:** measurement, comparison (greater/less/equal/not equal; text: equal/not equal/contains),
  warning and critical threshold, hysteresis, number of confirming polls, instance filter, scope
  (device > group > AV standard > device type > all). Per measurement (own OIDs per OID) only the
  most specific rules apply.
- **Device type:** automatic from sysObjectID (e.g. NETGEAR 4526), sysDescr/model and AV standard,
  or manual; templates for switch, audio, video, DSP/control, server and base.
- **Alerts:** table `alerts` in `monitoring.db` (open/ended, peak value, acknowledgement), values in
  `metric_samples` (raw) and `metric_hourly` (hourly max/avg); retention like the polls or
  `ALERT_RETENTION_DAYS` (default 365, 0 = unlimited). Events `alert.raise/change/clear/mail.fail`
  in Logging (category Monitoring), configuration changes and acknowledgements in the audit log.
- **E-mail:** via the mail server under Security; one digest per device and poll, throttled per
  alert (default 15 min) and at most n mails per hour (default 30).
- **API:** `GET /api/alerts?active=1&device=<id>`, `GET /api/alerts/summary`,
  `GET /api/devices/{id}/metrics` (everyone signed in); `GET/PUT /api/alerts/config`,
  `POST /api/alerts/{id}/ack` (admins only).


## 24/7 operation and self-monitoring

Monitoring runs without a signed-in user from container start. Because the Align Controller does
not reliably restart crashed containers, AV Pilot monitors itself:

- **Device inventory in SQLite** (`devices/inventory.db`): devices, groups, thresholds and settings
  are stored in transactions, only on real changes (`last_seen` alone at most every 10 min per
  device). A crash or power cut never leaves a half-written file. On first start `devices.json` is
  imported once and kept as `devices.json.migriert`; an unreadable file is never overwritten but
  moved aside as `devices.json.unlesbar-<time>`.
- **Self-healing:** device polling, trap receiver, database maintenance and self-monitoring run under
  a supervisor. If a task ends (panic, error) or polling shows no sign of life for 60 s, it is logged
  and restarted. Locks stay usable after a panic. A single device poll takes at most 120 s. If
  binding the trap port fails, it is retried every 30 s.
- **Health check:** `GET /healthz` (detailed, 503 on fault; the Docker HEALTHCHECK uses the simple liveness check `GET /health`, since v1.68.1 via `av-pilot healthcheck` instead of curl) checks polling, trap receiver,
  both databases, disk space, clock, task restarts and heartbeat. Admins see the system status at the
  top of the database view (`GET /api/health`).
- **Self-alert:** if a check stays bad for more than 60 s, a mail goes to the alert recipients
  (otherwise the trap recipients), reminders at most every 6 h, clear mail on recovery. Events
  `health.*`, `task.restart`, `app.panic`, `clock.*` in Logging.
- **External heartbeat:** with `HEARTBEAT_URL` AV Pilot calls a URL every `HEARTBEAT_INTERVAL`
  seconds (e.g. Healthchecks.io or Uptime Kuma push) as long as no check fails. If the calls stop,
  the external service reports the outage, even if the app or the controller is down completely.
  Optional daily status mail with `HEARTBEAT_MAIL_HOUR`.
- **Clock check:** warning when the clock is before the minimum date, on jumps above 60 s and on an
  offset above 2 min against `CLOCK_NTP_SERVER` (SNTP) or the `Date` header of the heartbeat URL.
  With an implausible clock or a jump above 1 h, database maintenance skips once so no data is
  deleted based on a wrong time. **Enable NTP on the Align Controller.**
- **Delivery with retries (since v1.39):** alert, trap and system messages go through a queue (table
  `outbox` in `monitoring.db`). If delivery fails it is retried after 30 s, 1, 2, 5, 10, 15, 30 min and
  then hourly until the configured limit (default 24 h); the queue survives restarts. Late messages
  carry a note with the original time. Events `notify.retry/delivered/failed` in Logging.
- **Additional alert channels:** under *Thresholds → Notification → Additional alert channels*:
  **webhook** (JSON with `text` for Slack, Mattermost, Teams workflows, Rocket.Chat; plain text for
  ntfy/Gotify; URL stored encrypted in the vault) and/or **syslog** (UDP/TCP, RFC 5424, facility
  local0), selectable for alerts, traps and system status, with a test button. API:
  `GET/PUT /api/notify`, `POST /api/notify/test`, `GET /api/notify/outbox` (admins only).
- **Size limit:** `MONITORING_MAX_MB` (default 5120 MB). Above it, hourly maintenance deletes the oldest
  raw values day by day (the latest day stays), then the oldest hourly values (7 days stay) down to
  90 % of the limit; event `monitoring.size_trim`. Shown in the database view, warning in the system
  status from 95 %. The values of one poll are written in one transaction.
- **Shutdown:** AV Pilot runs directly as PID 1 (since v1.69.0 without `tini`); on SIGTERM (update, `docker stop`) AV Pilot flushes the app log and
  checkpoints the WAL of both databases before exiting.
- **Restart policy:** set `--restart unless-stopped` where possible (Docker/Compose). The app does not
  rely on it; a complete outage is detected via the heartbeat.


## Active-active redundancy (second Align Controller, since v1.40)

Two AV Pilot instances on two Align Controllers run at the same time. Each polls all devices itself,
receives traps and keeps its own monitoring database. If one controller fails, the other keeps
monitoring without any switchover.

**Setup** (step by step with pictures: [guide 13](guides/13-active-active.md))**:** on both nodes set `PEER_URL` to the address of the other one (e.g.
`https://10.0.0.2:8080`) and `PEER_KEY` to the same random key (at least 32 characters, e.g.
`openssl rand -hex 32`). Start the second node **empty**: on first contact it takes over the device
list, settings and credentials of the first. Do not copy the data directory (that gives both the same
node ID, see below). If `WEB_ALLOW` is set, include the partner's address.

- **Partner heartbeat:** every 30 s in both directions (`POST /api/peer/heartbeat`). If it is missing
  for 90 s, the *Redundancy partner* check in the system status warns and self-monitoring sends a
  mail. A node that is shut down in an orderly way (update, `docker stop`) signs off first; for
  10 min this counts as planned maintenance without an alert.
- **No duplicate mails:** each device is assigned to exactly one node by a fixed hash of its ID; only
  that node sends alert notifications (mail, webhook, syslog). If the partner is down or signed off,
  the remaining node takes over all devices at once. When in doubt (link between the nodes broken),
  both notify.
- **Traps** (`PEER_TRAPS`): `local` (default) – devices send traps to one node only, which notifies.
  `both` – devices send to both nodes, only the responsible node notifies. `relay` – each node
  forwards received traps to the partner, only the responsible node notifies (for devices with a
  single trap target).
- **Acknowledgements** of alerts are passed on to the partner.
- **Configuration sync:** devices, groups, thresholds, notification and trap settings and the
  credentials (SNMP, device login, SMTP password, webhook URL) are synchronised automatically. Every
  saved change increments a counter (independent of the clock); the node with the older state fetches
  the newer one within 30 s. If both change at the same time, one node wins and the other logs the
  event `peer.conflict`. Best always configure on the same node.
- **Security:** every request between the nodes is signed with HMAC-SHA256 over method, path, time,
  node ID and body (±15 min, replays are rejected). The configuration is additionally encrypted with
  AES-256-GCM. That is why the partner's (usually self-signed) certificate is not verified. The
  clocks of both nodes may differ by at most 15 min (enable NTP).
- **Node ID:** `data/peer-node.id`, created on first start. If both nodes report the same ID because
  the data directory was copied, delete this file on one node and restart it.
- **Not synchronised:** user accounts, connections, vaults, measurements and alert history (each node
  measures itself). Events `peer.*` in the log, details under `GET /api/health` (`peer`).

---
[← Back to the manual](README.md)

## Demo scenarios (since v1.45)

**Devices & monitoring → Demo scenarios** (admins) loads ready-made sample installations: control room,
TV broadcaster, conference centre, event arena, university, museum, house of worship, hotel and cruise
ship. Each scenario creates devices (own root “Demo …” in the tree), connection groups, connections,
custom standards where needed and a group polling interval, and generates 1–31 days of history with
metrics, alerts and traps. Demo devices (ID starts with `demo-`) are never contacted over the network but
simulated; their values run through the normal alert evaluation but never trigger e-mails, webhooks or
syslog. Remove deletes everything the scenario created. Guide:
[19 · Load demo scenarios](guides/19-demo-scenarios.md), file format: [demo/README.md](../../demo/README.md).

| API | Method | Purpose |
|---|---|---|
| `/api/demo` | GET | scenarios with size and load state |
| `/api/demo/{id}/load` | POST `{"days": 7}` | load or reload a scenario (1–31 days of history) |
| `/api/demo/{id}/remove` | POST | remove a scenario, `all` = every scenario |
