# 19 · Load demo scenarios

For demos, training and trade shows AV Pilot ships ready-made **demo scenarios**: complete sample
installations with devices in the device tree, connections in the sidebar, several days of history,
metrics, alerts and traps. One click loads a scenario, another removes it again. Only admins can load
and remove scenarios.

This guide is also in the app: **F1** → **Help** tab → *Devices, SNMP & AV standards*.

## Load a scenario

Open **Devices & monitoring** and click the **Demo scenarios** icon (presentation board) above the
device tree.

![Demo scenarios](../../bilder/43-demo-szenarien-en.png)

1. **Demo scenarios** – opens the overview of all scenarios with description, AV standards and size.
2. **History to generate** – how many days of past data are created when loading (1, 7, 14 or 31
   days): the curves in the *Monitoring* tab, the ended alerts in the alert history and the traps.
3. **Load** or **Reload** – creates devices, connection groups, connections and any custom standards
   and generates the history. This takes about one second. **Remove** deletes the scenario again.
4. **Remove all demo data** – clears every loaded scenario at once.

Each scenario lives under its own root in the device tree (e.g. *Demo Leitstelle Nordhafen*) and gets
its own polling interval for that group. Several scenarios can be loaded at the same time.

## What demo devices do

![Demo device with metrics](../../bilder/44-demo-geraet-en.png)

1. Demo devices are marked **Demo**. They are **never contacted over the network** – no SNMP, no TCP
   check, no vendor API. Instead AV Pilot generates simulated values on every poll:

- **Daily pattern** per scenario: the control room runs around the clock, the broadcaster peaks at the
  midday and evening news, the conference centre works weekdays 8 am–6 pm, the arena has shows on
  Wednesday, Friday and Saturday evenings.
- **Scheduled faults**: overheating decoders, PTP offsets, vendor APIs not answering, devices briefly
  unreachable, lost links, full disks, exhausted PoE budgets. Some are permanent (open alerts right
  after loading), others repeat daily or weekly.
- The values run through the **normal alert evaluation** with your thresholds and templates. Change a
  threshold and the demo behaves differently.
- **No notifications**: AV Pilot never sends e-mails, webhooks or syslog messages for demo devices –
  even if an e-mail server is configured.
- Demo traps (coldStart after an outage, linkDown/linkUp, authenticationFailure) appear in the trap
  view without any packet on the network.

![Alert history with demo data](../../bilder/45-demo-alarme-en.png)

The scenarios' connections (SSH, Telnet, RDP, VNC) show what a sidebar looks like in practice. The
targets do not exist; a connection attempt goes nowhere.

## Scenarios

| Scenario | Devices | Content | Operation |
|---|---|---|---|
| Control room / dispatch | 40 | video wall with 12 IPMX decoders, workstation encoders, NDI cameras, Q-SYS with Dante talk stations, Crestron, PTP grandmaster, redundant NETGEAR network | 24/7 |
| TV broadcaster | 34 | spine/leaf for ST 2110, PTP grandmasters, NMOS registry, studio cameras, SDI/IP gateways, multiviewers, RAVENNA/AES67 audio, intercom, playout, NDI newsroom | evening peaks |
| Conference centre | 41 | Q-SYS with Dante ceiling mics and amplifiers, Crestron room controllers, AirPlay, Lightware matrix, NDI cameras, displays | weekdays 8 am–6 pm |
| Event arena | 55 | lighting consoles, DMX nodes (sACN, Art-Net, RDM), KiNET LED controllers, MA-Net, Dante stage boxes and amplifiers, SDVoE to LED walls, NDI cameras | Wed, Fri, Sat evenings |
| University campus | 50 | auditorium with Q-SYS, eight lecture halls with Crestron, AirPlay, NDI cameras, Matrox recorders, digital signage as a custom standard | weekdays 8 am–8 pm |
| Museum / exhibition | 35 | media stations as a custom standard, projectors, OSC show control, sACN lighting, Dante speakers, Lightware in the cinema | Tue–Sun 10 am–6 pm |
| House of worship | 20 | Dante console, stage boxes, wireless receivers, NDI cameras and streaming encoder, projection, sACN lighting, hearing loop | Sun mornings, Wed evenings |
| Hotel & convention centre | 38 | AMX controllers, SVSI encoders/decoders, Q-SYS with Dante background music zones, signage, AirPlay | meetings on weekdays, banquets in the evening |
| Cruise ship | 37 | show theatre with lighting and Dante, SDVoE LED wall in the atrium, onboard TV with NDI, Q-SYS for lounges, Crestron on the conference deck | evening shows |

All names, companies and addresses are fictitious. Manufacturer names only appear where the standard
itself is tied to a manufacturer (NETGEAR switches, Q-SYS, Crestron, AMX, Matrox, Lightware); all other
devices have fictitious manufacturers. The scenarios use the networks 10.201.0.0/16 to 10.209.0.0/16.
No logos are used. Device names inside the scenarios are German.

## What a scenario also creates

So that a demo also shows the newer features, each scenario additionally creates on loading:

![Result after loading](../../bilder/77-demo-ergebnis-en.png)

1. **Result** – after loading, the list above the scenarios shows what was created.
2. **Display link** – a link for the [status display](31-status-display.md) (named "Demo …"). The key
   appears **only here, once**; take it with **Copy** and open it on the wall screen. Later you can renew
   or revoke it under *Status display*.

- **LAN names and VLAN IDs** for the interfaces (`eth0` … `eth5`, for the church, hotel and campus also
  `wlan0` for a Wi-Fi network). Every demo device sits in one of these networks; the status display shows
  the names instead of `eth0`. In the *LAN names and VLANs* table these entries carry the **Demo** tag. A
  scenario never replaces your own entries; with several scenarios loaded, the one loaded first keeps an
  interface. Change a demo entry and it becomes your own and stays when the scenario is removed.
- **User group with the right "May acknowledge alerts"** (e.g. *Demo Leitstelle · Schichtführung*) –
  add users and they can acknowledge on the status display and in the alert list.
- **Macros and scripts** in Multi-Exec in the scenario's folder, shared with everyone, some with
  variables (e.g. VLAN ID) and as a Bash script.
- **Firmware repository** with two or three versions (demo files, no real firmware), one of them
  recommended, plus an **installation log**: completed and failed installations of the last weeks with
  the full log and planned installations in the coming days. A new installation on a demo device is
  simulated too – the device is never contacted.
- **Manuals/datasheets** as small PDFs in the *Manuals* tab of the matching devices.

| Scenario | Networks on the interfaces | Display link |
|---|---|---|
| Control room / dispatch centre | `eth0` Netz & Zeit (VLAN 10, 99) · `eth1` Videowand IPMX (VLAN 20) · `eth2` Arbeitsplätze IPMX (VLAN 21) · `eth3` Lagekameras NDI (VLAN 22) · `eth4` Audio Dante (VLAN 30, 31) · `eth5` Steuerung & Server (VLAN 40, 50) | Demo Leitstelle · Videowand |
| TV broadcaster | `eth0` Media-Netz Rot (ST 2110) (VLAN 100, 101) · `eth1` Studio 1 (VLAN 110) · `eth2` Regie & Multiviewer (VLAN 120) · `eth3` Ton & Intercom (AES67) (VLAN 130) · `eth4` Playout & Verteilung (VLAN 140) · `eth5` Steuerung & Newsroom (VLAN 150, 200) | Demo Sender · Sendeabwicklung |
| Conference centre | `eth0` Netz-Management (VLAN 1) · `eth1` Audio Dante (VLAN 10, 11) · `eth2` Video & Kameras (VLAN 20, 21) · `eth3` Raumsteuerung (VLAN 30) · `eth4` Präsentation (VLAN 31, 32) · `eth5` Server (VLAN 40) | Demo Konferenz · Empfang |
| Event arena | `eth0` Show-Netz Core (VLAN 1, 99) · `eth1` Licht (sACN/Art-Net) (VLAN 10, 11) · `eth2` Audio Dante (VLAN 20, 21) · `eth3` Video SDVoE (VLAN 30) · `eth4` Kameras NDI (VLAN 31) · `eth5` Hausbeschallung (VLAN 25) | Demo Arena · Produktionsbüro |
| University campus | `eth0` Campus-Backbone (VLAN 1) · `eth1` Audimax Dante (VLAN 10) · `eth2` Hörsaal-Steuerung (VLAN 20) · `eth3` Kameras & Aufzeichnung (VLAN 22, 23) · `eth4` Server & Signage (VLAN 40, 41) · `wlan0` Campus-WLAN Präsentation (VLAN 21) | Demo Campus · Medienzentrum |
| Museum / exhibition | `eth0` Haus-Netz (VLAN 1) · `eth1` Show-Steuerung (VLAN 10) · `eth2` Medienstationen (VLAN 20) · `eth3` Projektion & Kino (VLAN 21, 30) · `eth4` Licht sACN (VLAN 22) · `eth5` Audio Dante (VLAN 23) | Demo Museum · Aufsicht |
| House of worship | `eth0` Gemeinde-Netz (VLAN 1) · `eth1` Ton Dante (VLAN 10) · `eth2` Livestream (VLAN 20) · `eth3` Projektion (VLAN 30) · `eth4` Licht sACN (VLAN 40) · `wlan0` Gemeinde-WLAN (VLAN 50) | Demo St. Lukas · Sakristei |
| Hotel & convention centre | `eth0` Hotel-Netz (VLAN 1) · `eth1` Audio Dante (VLAN 10) · `eth2` Mediensteuerung (VLAN 20) · `eth3` Video SVSI (VLAN 21, 22) · `eth4` Digital Signage (VLAN 30) · `wlan0` Tagungs-WLAN (VLAN 31) | Demo Hotel · Rezeption |
| Cruise ship | `eth0` Entertainment-Core (VLAN 1, 99) · `eth1` Theater Licht (VLAN 10) · `eth2` Theater Ton (VLAN 11) · `eth3` Atrium SDVoE (VLAN 12) · `eth4` Bordfernsehen (VLAN 30) · `eth5` Lounges & Konferenz (VLAN 20, 40) | Demo MS Nordlicht · Brücke |

## Good to know

- **Remove** deletes everything the scenario created: devices, history, metrics, alerts, traps,
  connections, connection groups, custom standards, the group polling interval, LAN names, display
  link, user group, macros, firmware files, installation jobs and manuals. Your own devices and
  settings are untouched.
- **Reload** replaces the scenario's data; your changes to demo devices are lost.
- Demo devices are synchronised to an active-active partner like normal devices and simulated on both
  nodes.
- The scenarios are JSON files in [`demo/scenarios`](../../../demo/scenarios), compiled into the app.
  [`demo/README.md`](../../../demo/README.md) explains how to add your own scenario.
- Back to production after a demo: click **Remove all demo data**.
