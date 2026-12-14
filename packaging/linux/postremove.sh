#!/bin/sh
# AV Pilot – nach dem Entfernen. Die Daten in /var/lib/av-pilot bleiben erhalten
# (Benutzer, Geräte, Verlauf); bei Bedarf von Hand löschen.
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi
case "$1" in
  remove|purge|0)
    echo "AV Pilot entfernt. Daten bleiben in /var/lib/av-pilot (bei Bedarf löschen)."
    ;;
esac
exit 0
