# 2 · Create a connection (SSH, Telnet, RDP, VNC)

A **connection** is a saved way into a device: address, protocol and credentials. It appears in the
sidebar and opens in a tab with one click.

> Connections (for day-to-day work on a device) and **devices** in the inventory (for monitoring) are
> two different things. A device can create a connection with one click, see
> [guide 3](03-add-device.md#store-access-data).

## Step by step

Click **+ Connection** in the toolbar (or press **Alt+N**).

![“New connection” dialog](../../../static/help/en/conn.png)

1. **Name** as shown in the sidebar, e.g. “Stagebox FOH (SSH)”.
2. **Protocol**: SSH (terminal and files via SFTP), RDP or VNC (remote desktop) or Telnet. The port is
   filled in to match (22, 3389, 5900, 23).
3. **Group**: sidebar folder. **+** next to it creates a new group.
4. **Host**: IP address or name of the device.
5. **Username** for signing in to the device.
6. **Password** (or choose **Key** for SSH). It is stored encrypted in your personal vault; even admins
   cannot read it.
7. **Test connection** saves the details and checks reachability and sign-in. The dialog stays
   open, so you can correct them right away if the test fails.
8. **Save**.

More fields in the dialog:

- **Interface**: binds the connection to one LAN of the controller (multi-LAN).
- **Bastion / ProxyJump**: SSH via a jump host.
- **Post-login commands**: run automatically after sign-in, e.g. `show version`.
- **Team credentials**: members who can see the connection may *use* the stored credentials without
  seeing them.
- **Visible for user groups** (admins only): empty = everyone; otherwise only the selected groups.
- **Port forwarding** (SSH): local, remote or SOCKS5.

## Open a connection

The new connection is listed in its group in the sidebar. One **click** (or **↑/↓** and **Enter**)
opens it in a new tab. Telnet tabs show a red banner because Telnet is unencrypted. **Ctrl+E** edits the
selected connection, **Del** deletes it.

Devices from *Devices & monitoring* are also reachable via the **Devices** tab at the top of the sidebar: clicking a
device opens its saved connection (same address), otherwise its web interface or a prefilled new connection.
Details: [Usage](../usage.md#sidebar-connections-and-devices).

---
[← 1 · First sign-in](01-first-sign-in.md) · [Manual](../README.md) · Next: [3 · Add a device →](03-add-device.md)
