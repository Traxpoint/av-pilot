# Demo-Szenarien

Fertige Beispiel-Installationen für Vorführungen und Schulungen. Laden und Entfernen in der App:
**Geräte & Überwachung → Demo-Szenarien** (Admins), Anleitung:
[docs/anleitungen/19-demo-szenarien.md](../docs/anleitungen/19-demo-szenarien.md).

Die JSON-Dateien in [`scenarios/`](scenarios) werden beim Bauen fest eingebunden (`src/demo.rs`,
Liste `FILES`). Ein neues Szenario = neue Datei + Eintrag in `FILES`; der Unit-Test
`demo::tests::all_scenarios_parse_and_are_consistent` prüft Format, Standards, doppelte Hosts und IDs.

## Regeln

- Nur erfundene Namen, Firmen und Orte, keine Kundendaten, keine Logos.
- Herstellernamen nur, wo der Standard herstellergebunden ist (NETGEAR, Q-SYS, Crestron, AMX, Matrox,
  Lightware); sonst fiktive Hersteller (Nordwind Audio, Polaris Vision, Lumenhaus, Aurion …).
- Je Szenario ein eigenes Netz 10.2xx.0.0/16 (belegt: 10.201 bis 10.209). Hosts müssen über alle
  Szenarien eindeutig sein.
- Wurzelgruppe, Anzeige-Link und Quittier-Gruppe beginnen mit „Demo “.
- Jedes Gerät liegt in einem der `networks` (Unit-Test `demo::tests::networks_assign_every_device`);
  Firmware-Typ + Version sind über alle Szenarien eindeutig.

## Format

```jsonc
{
  "id": "leitstelle",              // a-z0-9, Teil aller IDs (demo-leitstelle-…)
  "icon": "monitor",               // Lucide-Icon aus static/icons.js
  "title":   { "de": "…", "en": "…", "fr": "…", "it": "…", "pl": "…", "es": "…", "cs": "…", "da": "…", "sv": "…", "fi": "…", "nl": "…" },   // alle elf Sprachen (Unit-Test)
  "summary": { "de": "…", … wie title },
  "group": "Demo Leitstelle Nordhafen",   // Wurzel im Gerätebaum
  "pattern": "24x7",               // Tagesverlauf: 24x7 | broadcast | office | campus | event | museum | worship | hotel | ship
  "interval": 60,                  // Abfrageintervall der Gruppe in Sekunden
  "conn_groups": [ { "key": "netz", "name": "…", "color": "#16a34a" } ],
  "connections": [ { "name": "…", "group": "netz", "protocol": "ssh|telnet|rdp|vnc", "host": "10.201.0.2", "port": 22, "username": "admin", "domain": "…", "notes": "…" } ],
  "custom_standards": [ { "id": "signage", "name": "Digital Signage", "keywords": ["signage"], "tcp_ports": [8090], "icon": "screen-share", "color": "teal", "kind": "other", "enabled": true } ],
  // Netze an den Schnittstellen des Controllers: LAN-Name + VLANs für die Statusanzeige; Geräte über
  // "keys" (Gerätevorlagen) oder "groups" (Gerätegruppe, längster Treffer) zugeordnet, "interface" am Gerät geht vor
  "networks": [ { "iface": "eth1", "name": "Videowand IPMX", "vlans": [20], "groups": ["Videowand"], "keys": [] } ],
  "display": { "name": "Demo Leitstelle · Videowand", "ifaces": ["eth1"] },   // Anzeige-Link (leer = alle Schnittstellen)
  "ack_group": "Demo Leitstelle · Schichtführung",                            // Gruppe mit „Darf Alarme quittieren“
  "macros": [ { "folder": "Netz", "name": "…", "kind": "macro|script", "description": "…", "commands": ["show version"],
                "variables": [ { "name": "VLAN", "default": "20", "label": "VLAN-ID" } ] } ],
  // Firmware-Ablage (Demo-Datei) + Installationsaufträge: "ago" Tage zurück (erledigt) oder "in" Stunden (geplant)
  "firmware": [ { "type": "Polaris PV-D400 IPMX", "version": "4.2.1", "file": "pv-d400-4.2.1.bin", "notes": "…", "current": true,
                  "method": "ssh|http", "transfer": "tftp|sftp|http",
                  "installs": [ { "devices": "dec", "ago": 9.4, "failed": [7] }, { "devices": "dec", "in": 26, "only": [7] } ] } ],
  // Handbücher als kleine PDF (Hersteller + Modell wie an den Geräten)
  "manuals": [ { "vendor": "Polaris Vision", "model": "PV-D400 IPMX", "title": "…", "kind": "quickstart", "lines": ["…"] } ],
  "devices": [
    {
      "key": "dec", "count": 12,                 // count > 1: {n}/{nn} im Text, Host zählt hoch
      "name": "Decoder Videowand {nn}", "host": "10.201.20.11", "group": "Videowand/Decoder",
      "vendor": "…", "model": "…", "location": "…", "notes": "…",
      "kind": "",                                // leer = automatisch, sonst switch|audio|video|dsp|control|lighting|server|other
      "evidence": [ ["ipmx", "NMOS IS-04 …"] ],  // Standard + Quelle wie aus der Discovery; eigene Standards als "c_<id>"
      "mdns": [], "sap": [], "lighting": [], "services": [ [6970, "Banner"] ],
      "variants": [ ["ipmx", "…"], ["nmos", "IS-05 v1.1"] ],  // Versionen/Varianten (Anzeige wie aus der Discovery)
      "streams": [ ["onvif", "Hauptstrom", "rtsp://{host}:554/stream1"], ["nmos", "Ton", "v=0\\n…"] ],  // Reiter Streams: [Quelle manual|sap|nmos|onvif|ndi, Name, Adresse oder SDP]
      "platform": { "platform": "crestron", "make": "Crestron", "model": "…", "role": "control", "firmware": "…" },
      "sys_descr": "…", "sys_object_id": "1.3.6.1.4.1.4526.…",
      "tcp_port": 22,
      "sim": { "cpu": 20, "mem": 40, "disk": 50, "temp": 45, "if_util": 30, "mcast": 50000, "ptp": 0.3, "poe": 50, "igmp": 30, "rtt": 1.0, "ifs": [24, 2], "api": true, "flat": false },
      "events": [
        { "n": 7, "m": "temp", "v": 68.5, "every": 24, "at": 15.0, "dur": 55 },   // täglich 15 Uhr, 55 min, nur Exemplar 7
        { "m": "poe_budget", "v": 84 },                                           // every fehlt/0 = dauerhaft
        { "m": "down", "every": 168, "at": 106, "dur": 14 },                      // wöchentlich: at = Stunde ab Montag 0 Uhr
        { "m": "trap", "trap": "authenticationFailure", "every": 168, "at": 75.3, "dur": 1 }
      ]
    }
  ]
}
```

`sim`: Grundwerte; fehlt ein Wert, gibt es die Messgröße bei dem Gerät nicht. CPU, Temperatur,
Auslastung, PoE und IGMP folgen dem Tagesverlauf (`flat: true` = gleichmäßig). Ereignisse (`events`)
überschreiben eine Messgröße (`cpu`, `mem`, `disk`, `temp`, `if_util`, `if_mcast`, `ptp_offset`,
`poe_budget`, `igmp_groups`, `api_down`, `fan`, `psu`, `if_errors`, `if_discards`, `link_lost`,
`poe_fault`, `ptp_fault`, `igmp_querier`, `rtt`), machen das Gerät nicht erreichbar (`down`) oder
senden einen Trap (`trap`). Ob daraus ein Alarm wird, entscheiden die Schwellwerte der App.
Zeiten sind Ortszeit (MEZ).

## Weitere Ideen

Szenarien, die sich mit denselben Bausteinen abbilden lassen:

- **Stadion** – PA-Zonen mit Dante, LED-Banden über SDVoE, Anzeigetafel, Kameras, Durchsagen (Q-SYS)
- **Flughafen-Terminal** – Durchsagen, Fluginfo-Displays (eigener Standard), Videoüberwachung, Lounges
- **Theater / Oper** – Bühnenlicht (sACN/Art-Net/RDM), Ton (RAVENNA/Dante), Inspizientenanlage, Übertitel
- **Fernsehstudio-Truck (Ü-Wagen)** – kompakte ST-2110-Umgebung mit PTP, wechselnde Einsatzorte
- **Krankenhaus / OP-Integration** – Video-Routing (IPMX), Konferenzräume, Signage
- **Freizeitpark** – Show-Steuerung (OSC), Licht, Audio-Zonen, Wartezeit-Displays
- **Retail / Flagship-Store** – Hintergrundmusik-Zonen, Videowände, Signage
- **Rechenzentrum-Leitwarte / Verkehrsleitzentrale** – Videowand, KVM, 24/7-Betrieb
- **Messe-Halle** – temporäre Stände, viele PoE-Switches, kurzzeitige Nutzung
