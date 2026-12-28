#!/bin/sh
# AV Pilot (.tar.gz): Eintrag im Anwendungsmenü von KDE, GNOME, XFCE und anderen
# freedesktop-Desktops anlegen bzw. entfernen.
#
#   ./install-desktop.sh              für den eigenen Benutzer (~/.local/share)
#   sudo ./install-desktop.sh         für alle Benutzer (/usr/local/share)
#   ./install-desktop.sh --uninstall  Eintrag und Symbole wieder entfernen
#
# Der Eintrag startet ./av-pilot-starten.sh aus DIESEM Ordner in einem Terminal-
# fenster (Beenden: Fenster schließen oder Strg+C) und öffnet die Weboberfläche.
# Nach einem Verschieben des Ordners das Skript erneut ausführen.
set -e
DIR=$(cd "$(dirname "$0")" && pwd)
if [ "$(id -u)" = 0 ]; then
  SHARE=/usr/local/share
else
  SHARE=${XDG_DATA_HOME:-$HOME/.local/share}
fi
APPS="$SHARE/applications"
ICONS="$SHARE/icons/hicolor"
DESKTOP="$APPS/av-pilot.desktop"
SIZES="16 22 24 32 48 64 128 256 512"

refresh() {
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$APPS" 2>/dev/null || true
  if [ -f "$ICONS/index.theme" ] && command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$ICONS" 2>/dev/null || true
  fi
  touch "$ICONS" 2>/dev/null || true
  # KDE: Menü-Cache sofort neu aufbauen
  command -v kbuildsycoca6 >/dev/null 2>&1 && kbuildsycoca6 >/dev/null 2>&1 || \
    { command -v kbuildsycoca5 >/dev/null 2>&1 && kbuildsycoca5 >/dev/null 2>&1; } || true
}

if [ "${1:-}" = "--uninstall" ]; then
  rm -f "$DESKTOP"
  for s in $SIZES; do rm -f "$ICONS/${s}x${s}/apps/av-pilot.png"; done
  rm -f "$ICONS/scalable/apps/av-pilot.svg"
  refresh
  echo "AV Pilot aus dem Anwendungsmenü entfernt ($DESKTOP)."
  exit 0
fi

case "$DIR" in
  *[\"\`\$\\%]*)
    echo "Der Ordnerpfad enthält Sonderzeichen (\" \` \$ \\ %), die ein Menüeintrag nicht verträgt:" >&2
    echo "  $DIR" >&2
    echo "Bitte AV Pilot in einen anderen Ordner entpacken." >&2
    exit 1 ;;
esac
[ -x "$DIR/av-pilot-starten.sh" ] || { echo "av-pilot-starten.sh fehlt in $DIR" >&2; exit 1; }

mkdir -p "$APPS"
for s in $SIZES; do
  install -D -m 0644 "$DIR/icons/hicolor/${s}x${s}/apps/av-pilot.png" "$ICONS/${s}x${s}/apps/av-pilot.png"
done
install -D -m 0644 "$DIR/icons/hicolor/scalable/apps/av-pilot.svg" "$ICONS/scalable/apps/av-pilot.svg"

# Zwischendatei im Zielverzeichnis (nicht im gemeinsamen /tmp)
tmp="$APPS/.av-pilot-install-$$.desktop"
cat > "$tmp" <<DESKTOP_END
[Desktop Entry]
Type=Application
Version=1.4
Name=AV Pilot
GenericName=AV Device Manager
GenericName[de]=AV-Geräte-Verwaltung
GenericName[fr]=Gestionnaire d’appareils AV
Comment=AV device connection manager and monitoring – starts AV Pilot and opens the web interface
Comment[de]=AV-Geräte Verbindungsmanager und Überwachung – startet AV Pilot und öffnet die Weboberfläche
Comment[fr]=Gestionnaire de connexions et surveillance des appareils AV – démarre AV Pilot et ouvre l’interface web
Exec="$DIR/av-pilot-starten.sh"
Path=$DIR
Icon=av-pilot
Terminal=true
StartupNotify=false
Categories=Network;RemoteAccess;Monitor;
Keywords=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Monitoring;NETGEAR;Align;
Keywords[de]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Überwachung;Monitoring;NETGEAR;Align;
Keywords[fr]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Surveillance;Monitoring;NETGEAR;Align;
DESKTOP_END
chmod 0644 "$tmp"
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$tmp" || { rm -f "$tmp"; exit 1; }
fi
mv "$tmp" "$DESKTOP"
refresh
echo "AV Pilot steht jetzt im Anwendungsmenü (Internet/Netzwerk): $DESKTOP"
echo "Entfernen: $DIR/install-desktop.sh --uninstall"
