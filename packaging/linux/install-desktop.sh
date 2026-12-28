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
GenericName[it]=Gestione dispositivi AV
GenericName[pl]=Menedżer urządzeń AV
GenericName[es]=Gestor de dispositivos AV
GenericName[cs]=Správce zařízení AV
GenericName[da]=AV-enhedsstyring
GenericName[sv]=AV-enhetshanterare
GenericName[fi]=AV-laitteiden hallinta
GenericName[nl]=AV-apparaatbeheer
Comment=AV device connection manager and monitoring – starts AV Pilot and opens the web interface
Comment[de]=AV-Geräte Verbindungsmanager und Überwachung – startet AV Pilot und öffnet die Weboberfläche
Comment[fr]=Gestionnaire de connexions et surveillance des appareils AV – démarre AV Pilot et ouvre l’interface web
Comment[it]=Gestore connessioni e monitoraggio dei dispositivi AV – avvia AV Pilot e apre l’interfaccia web
Comment[pl]=Menedżer połączeń i monitorowanie urządzeń AV – uruchamia AV Pilot i otwiera interfejs WWW
Comment[es]=Gestor de conexiones y supervisión de dispositivos AV – inicia AV Pilot y abre la interfaz web
Comment[cs]=Správce připojení a monitorování zařízení AV – spustí AV Pilot a otevře webové rozhraní
Comment[da]=Forbindelsesstyring og overvågning af AV-enheder – starter AV Pilot og åbner webbrugerfladen
Comment[sv]=Anslutningshanterare och övervakning för AV-enheter – startar AV Pilot och öppnar webbgränssnittet
Comment[fi]=AV-laitteiden yhteyksien hallinta ja valvonta – käynnistää AV Pilotin ja avaa verkkokäyttöliittymän
Comment[nl]=Verbindingsbeheer en bewaking van AV-apparaten – start AV Pilot en opent de webinterface
Exec="$DIR/av-pilot-starten.sh"
Path=$DIR
Icon=av-pilot
Terminal=true
StartupNotify=false
Categories=Network;RemoteAccess;Monitor;
Keywords=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Monitoring;NETGEAR;Align;
Keywords[de]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Überwachung;Monitoring;NETGEAR;Align;
Keywords[fr]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Surveillance;Monitoring;NETGEAR;Align;
Keywords[it]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Monitoraggio;Monitoring;NETGEAR;Align;
Keywords[pl]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Monitorowanie;Monitoring;NETGEAR;Align;
Keywords[es]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Supervisión;Monitoring;NETGEAR;Align;
Keywords[cs]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Monitorování;Monitoring;NETGEAR;Align;
Keywords[da]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Overvågning;Monitoring;NETGEAR;Align;
Keywords[sv]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Övervakning;Monitoring;NETGEAR;Align;
Keywords[fi]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Valvonta;Monitoring;NETGEAR;Align;
Keywords[nl]=SSH;Telnet;RDP;VNC;SNMP;AV;Firmware;Bewaking;Monitoring;NETGEAR;Align;
DESKTOP_END
chmod 0644 "$tmp"
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$tmp" || { rm -f "$tmp"; exit 1; }
fi
mv "$tmp" "$DESKTOP"
refresh
echo "AV Pilot steht jetzt im Anwendungsmenü (Internet/Netzwerk): $DESKTOP"
echo "Entfernen: $DIR/install-desktop.sh --uninstall"
