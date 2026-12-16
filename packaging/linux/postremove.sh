#!/bin/sh
# AV Pilot – nach dem Entfernen. Die Daten in /var/lib/av-pilot bleiben erhalten
# (Benutzer, Geräte, Verlauf); bei Bedarf von Hand löschen.
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi
# Menüeintrag und Symbole sind weg (bzw. neu): Caches auffrischen
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
fi
if [ -f /usr/share/icons/hicolor/index.theme ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
fi
case "$1" in
  remove|purge|0)
    echo "AV Pilot entfernt. Daten bleiben in /var/lib/av-pilot (bei Bedarf löschen)."
    ;;
esac
exit 0
