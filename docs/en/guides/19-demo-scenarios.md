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

## Good to know

- **Remove** deletes everything the scenario created: devices, history, metrics, alerts, traps,
  connections, connection groups, custom standards and the group polling interval. Your own devices and
  settings are untouched.
- **Reload** replaces the scenario's data; your changes to demo devices are lost.
- Demo devices are synchronised to an active-active partner like normal devices and simulated on both
  nodes.
- The scenarios are JSON files in [`demo/scenarios`](../../../demo/scenarios), compiled into the app.
  [`demo/README.md`](../../../demo/README.md) explains how to add your own scenario.
- Back to production after a demo: click **Remove all demo data**.
