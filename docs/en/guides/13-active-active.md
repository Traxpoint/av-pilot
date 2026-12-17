# 13 · Pair a second Align Controller (active-active)

Redundancy with PEER_URL, PEER_KEY and PEER_TRAPS: both monitor, one notifies.

This guide is also built into the app: **F1** → tab **Guides**.

## How it works and what you need

![How it works and what you need](../../../static/help/en/peer-plan.png)

Two AV Pilot installations on two Align Controllers work at the same time. Each polls all devices itself and keeps its own database. If one controller fails, the other keeps monitoring without any switch-over.

1. **Two nodes**: AV Pilot on both Align Controllers, ideally the same version, each controller with a **fixed IP address**.
2. Every 30 s the nodes exchange a **heartbeat** and sync the configuration via the web port (default **TCP 8080**). This port must be reachable between both controllers (firewall, VLAN).
3. A **shared key** (`PEER_KEY`) secures the connection: at least 32 characters, identical on both nodes, keep it secret. Create one e.g. with `openssl rand -hex 32` (Linux/macOS) or in PowerShell 7.2+ with `[Convert]::ToHexString([Security.Cryptography.RandomNumberGenerator]::GetBytes(32))`. Both give 64 characters.
4. Turn on **NTP** on both controllers: the clocks may differ by at most 15 min.

## Enter the variables on both nodes

![Enter the variables on both nodes](../../../static/help/en/peer-vars.png)

As described in the guide *Set options with environment variables*, enter on **both** controllers:

1. `PEER_URL` = address of the **other** node with `https://` and port: on A `https://10.0.0.2:8080`, on B `https://10.0.0.1:8080`. Only change the port if you changed `PORT`.
2. `PEER_KEY` = the same key on both nodes, without quotes.
3. `PEER_TRAPS` = the same value on both nodes: `local`, `both` or `relay` (see step *Traps*). Leave it at `local` to start with.

If `WEB_ALLOW` is set, add the partner's IP on both nodes, otherwise it rejects the requests.

## Order of commissioning

![Order of commissioning](../../../static/help/en/peer-steps.png)

1. **Node A** is your existing installation with the devices: enter the variables and restart the app.
2. **Node B**: install AV Pilot on the second controller **new and empty**, enter the variables, start it. Do **not copy** the data directory of A, otherwise both nodes have the same node ID.
3. Within about 30 s, B takes over from A: devices, groups, thresholds, trap and notification settings as well as the credentials (SNMP, device login, SMTP password, webhook).
4. Users, connections and vaults are **not synced**. On B, sign in with `admin` / `password` as on any new installation, change the password and create the users you need.

Afterwards, preferably always change settings on the same node; the other one picks them up within 30 s. If both change at the same time, one wins and Logging reports `peer.conflict`.

## Check the pairing

![Check the pairing](../../../static/help/en/peer-ok.png)

1. On both nodes, open the yellow **database** icon above the device tree. In **System status**, *Redundancy partner* reports “Partner … aktiv” with the version and state of the other node.

Messages (shown in German) and what to do:

- *warte auf Partner* (waiting for partner): normal during the first 3 minutes after start.
- *Partner … nie erreicht* (never reached): check IP address, port, firewall and `WEB_ALLOW`; `PEER_URL` must point to the **other** node.
- *Signatur falsch – PEER_KEY auf beiden Knoten gleich setzen* (signature wrong): the keys differ.
- Logging error `peer.config` (*PEER_KEY fehlt oder ist kürzer als 32 Zeichen* = key missing or shorter than 32 characters, or *PEER_URL muss mit https:// beginnen*): redundancy is off until the value is fixed.
- *Konfigurationsabgleich angehalten: Partner läuft mit v…* (sync paused, other version): bring both nodes to the same version. Until then both keep monitoring; only changes to devices and settings are not synced.
- *Konfigurationsabgleich angehalten: beide Knoten haben eigene Geräte* (both nodes have their own devices): both nodes were filled before pairing. On the node whose devices may be discarded, set `PEER_ADOPT=on` and restart; set it back to `off` after the first sync.
- *Antwort des Partners ohne gültige Signatur* (partner reply not signed): the partner runs a version before 1.49.0 or the connection is redirected. Update both nodes; until then the partner counts as down and this node notifies alone.
- *Partner hat dieselbe Knoten-ID* (same node ID): the data directory was copied. Reinstall node B new and empty (or delete `data/peer-node.id` there) and restart.
- *TLS-Zertifikat des Partners passt nicht zur eigenen CA* (partner TLS certificate does not match the own CA): `PEER_TLS_VERIFY` checks the partner's certificate against the root of the own CA ([guide 21](21-certificate-authority.md#active-active-ca-on-both-nodes)). The address from `PEER_URL` must be in the partner's web interface certificate (check the CA's name constraints); if necessary set `PEER_TLS_VERIFY=off`.

If a node fails, the other one sends a warning mail after 90 s and takes over all notifications. An orderly restart (update) counts as maintenance for 10 min without an alarm.

## Traps: where do the devices send them?

![Traps: where do the devices send them?](../../../static/help/en/peer-traps.png)

1. `local` (default): each device sends traps to **one** node, and that node notifies. Simple, but if that node fails, the device's traps no longer arrive.
2. `both`: the devices send traps to **both** nodes (enter two trap targets in the device). Both store them, only the responsible node notifies; there are no duplicate mails.
3. `relay`: for devices that know only **one** trap target. Each node forwards received traps to its partner, only the responsible node notifies.

The trap target in the device is the controller's IP with UDP port 162 (see *Firmware servers and trap reception*). Each device is permanently assigned to one of the two nodes; if it fails, the other takes over at once.

---
[← Back to the manual](../README.md)
