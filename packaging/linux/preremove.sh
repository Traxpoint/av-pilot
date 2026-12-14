#!/bin/sh
# AV Pilot – vor dem Entfernen (.deb: remove/upgrade, .rpm: $1 = 0 Entfernen, 1 Update)
# Nur beim Entfernen stoppen; bei einem Update startet postinstall neu.
case "$1" in
  remove|0)
    if [ -d /run/systemd/system ]; then
      systemctl disable --now av-pilot.service >/dev/null 2>&1 || true
    fi
    ;;
esac
exit 0
