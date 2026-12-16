AV Pilot – AV device connection manager and monitoring
======================================================

AV Pilot as a Linux program (no Docker needed).
Full guide: https://github.com/Traxpoint/av-pilot/blob/master/docs/en/guides/28-install-linux.md

Debian/Ubuntu:             sudo apt install ./av-pilot_<version>-1_amd64.deb
Red Hat/Rocky/Alma/Fedora: sudo dnf install ./av-pilot-<version>-1.x86_64.rpm
  → service "av-pilot" runs right away (systemctl status av-pilot),
    data in /var/lib/av-pilot, settings in /etc/av-pilot/av-pilot.env.
Other distributions (x86_64, glibc ≥ 2.28): extract
  av-pilot-<version>-linux-x86_64.tar.gz and run ./av-pilot-starten.sh
  (data in the "data" folder next to it).

Application menu (KDE, GNOME, XFCE …): the packages add "AV Pilot" by
themselves (opens the interface in the browser, starts the service if needed).
tar.gz: run ./install-desktop.sh once (remove: ./install-desktop.sh --uninstall).

Then open https://<computer>:8080, accept the certificate warning and sign in
with admin / password (you must change it).

Update: install the new package the same way (or extract the tar.gz into the
same folder). AV Pilot makes a backup by itself before every version change.

Ports (default): 8080/TCP web UI, 1069/UDP TFTP, 2222/TCP SFTP,
1162/UDP SNMP traps. Discovery and monitoring need access to the network of
the AV devices (wired or Wi-Fi).

License: GPL-3.0-or-later (see LICENSE)
