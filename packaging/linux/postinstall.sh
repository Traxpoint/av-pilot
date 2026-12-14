#!/bin/sh
# AV Pilot – nach Installation/Update (.deb: configure, .rpm: $1 = 1/2)
set -e
if ! getent group avpilot >/dev/null 2>&1; then
  groupadd --system avpilot
fi
if ! getent passwd avpilot >/dev/null 2>&1; then
  useradd --system --gid avpilot --home-dir /var/lib/av-pilot --no-create-home \
    --shell /usr/sbin/nologin --comment "AV Pilot" avpilot
fi
mkdir -p /var/lib/av-pilot
chown avpilot:avpilot /var/lib/av-pilot
chmod 0750 /var/lib/av-pilot
chmod 0640 /etc/av-pilot/av-pilot.env 2>/dev/null || true
chgrp avpilot /etc/av-pilot/av-pilot.env 2>/dev/null || true

if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || true
  systemctl enable av-pilot.service >/dev/null 2>&1 || true
  # Neu starten: bei einem Update läuft danach die neue Version
  systemctl restart av-pilot.service >/dev/null 2>&1 || true
  echo "AV Pilot läuft als Dienst av-pilot: https://$(hostname -f 2>/dev/null || hostname):8080"
  echo "Erste Anmeldung: admin / password (Wechsel wird erzwungen). Daten: /var/lib/av-pilot"
else
  echo "AV Pilot installiert (ohne systemd kein Dienst). Start: DATA_DIR=/var/lib/av-pilot /usr/bin/av-pilot"
fi
exit 0
