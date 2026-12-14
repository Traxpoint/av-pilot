AV Pilot – AV device connection manager and monitoring
======================================================

This package contains AV Pilot as a stand-alone program (no Docker needed).
Full guide: https://github.com/Traxpoint/av-pilot/blob/master/docs/en/guides/28-install-windows-macos-linux.md

Windows (av-pilot-<version>-windows-x86_64.zip)
  1. Extract the ZIP into a folder of its own, e.g. C:\AV-Pilot
     (not "C:\Program Files" – the program can't write its data there).
  2. Double-click "AV Pilot starten.cmd". On first start SmartScreen
     ("More info" → "Run anyway") and the Windows firewall ("Allow access") ask.
  3. The browser opens https://localhost:8080 – accept the certificate warning,
     sign in with admin / password (you must change it).
  Always on: right-click "Autostart einrichten.cmd" → "Run as administrator"
  (starts AV Pilot at boot, even without anyone signed in).

macOS (av-pilot-<version>-macos-universal.tar.gz, Apple silicon and Intel)
  1. Extract (double-click) and put the folder e.g. into your home folder.
  2. Right-click "AV Pilot starten.command" → "Open" (needed the first time,
     the program is not signed by Apple).
  3. The browser opens https://localhost:8080 – sign in with admin / password.
  Always on: "Autostart ein-aus.command" starts AV Pilot at every login.

Linux
  Debian/Ubuntu:             sudo apt install ./av-pilot_<version>-1_amd64.deb
  Red Hat/Rocky/Alma/Fedora: sudo dnf install ./av-pilot-<version>-1.x86_64.rpm
  → service "av-pilot" runs right away, data in /var/lib/av-pilot,
    settings in /etc/av-pilot/av-pilot.env.
  Other distributions: extract av-pilot-<version>-linux-x86_64.tar.gz and run
  ./av-pilot-starten.sh

Data
  Windows/macOS/tar.gz: folder "data" next to the program. Update = extract the
  new version into the same folder (quit AV Pilot first); data is kept.
  AV Pilot makes a backup by itself before every version change.

Ports (default): 8080/TCP web UI, 1069/UDP TFTP, 2222/TCP SFTP,
1162/UDP SNMP traps. Discovery and monitoring need access to the network of
the AV devices (wired or Wi-Fi).

License: GPL-3.0-or-later (see LICENSE)
