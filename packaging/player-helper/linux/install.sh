#!/bin/sh
# AV Pilot Player-Helfer für Linux installieren (nur für den eigenen Benutzer, ohne root).
#
#   ./install.sh                 installieren (fragt, ob VLC fehlt und installiert werden soll)
#   ./install.sh --yes           ohne Rückfragen (VLC wird dann nicht installiert)
#   ./install.sh --uninstall     wieder entfernen (oder ./uninstall.sh)
#
# Danach öffnen Links "Mit VLC abspielen" in AV Pilot den Stream in VLC.
set -eu
DIR=$(cd "$(dirname "$0")" && pwd)
case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in de*) L=de ;; *) L=en ;; esac
msg() { if [ "$L" = de ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }

DATA=${XDG_DATA_HOME:-$HOME/.local/share}
BIN_DIR="$DATA/av-pilot-player"
HANDLER="$BIN_DIR/avpilot-play"
APPS="$DATA/applications"
DESKTOP="$APPS/avpilot-play.desktop"
YES=0

refresh() {
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$APPS" 2>/dev/null || true
  # KDE: Dienste-Cache neu aufbauen
  command -v kbuildsycoca6 >/dev/null 2>&1 && kbuildsycoca6 >/dev/null 2>&1 || \
    { command -v kbuildsycoca5 >/dev/null 2>&1 && kbuildsycoca5 >/dev/null 2>&1; } || true
}

for a in "$@"; do
  case "$a" in
    --yes|-y) YES=1 ;;
    --uninstall)
      rm -f "$DESKTOP" "$HANDLER"
      rmdir "$BIN_DIR" 2>/dev/null || true
      # Zuordnung in mimeapps.list entfernen (nur unsere Zeile)
      for f in "${XDG_CONFIG_HOME:-$HOME/.config}/mimeapps.list" "$DATA/applications/mimeapps.list"; do
        [ -f "$f" ] && sed -i.bak '/^x-scheme-handler\/avpilot-play=/d' "$f" 2>/dev/null && rm -f "$f.bak"
      done
      refresh
      msg "AV Pilot Player-Helfer entfernt." "AV Pilot Player helper removed."
      exit 0 ;;
    -h|--help) sed -n '2,8p' "$0"; exit 0 ;;
  esac
done

[ -f "$DIR/avpilot-play.sh" ] || { msg "avpilot-play.sh fehlt neben install.sh." "avpilot-play.sh is missing next to install.sh."; exit 1; }

mkdir -p "$BIN_DIR" "$APPS"
cp "$DIR/avpilot-play.sh" "$HANDLER.tmp"
chmod 0755 "$HANDLER.tmp"
mv "$HANDLER.tmp" "$HANDLER"

case "$HANDLER" in
  *[\"\`\$\\%\ ]*)
    msg "Der Pfad $HANDLER enthält Zeichen, die ein Desktop-Eintrag nicht verträgt." \
        "The path $HANDLER contains characters a desktop entry cannot hold."
    exit 1 ;;
esac

tmp="$DESKTOP.tmp"
cat > "$tmp" <<EOF
[Desktop Entry]
Type=Application
Version=1.4
Name=AV Pilot Player
Comment=Opens streams from AV Pilot in VLC
Comment[de]=Öffnet Streams aus AV Pilot in VLC
Exec=$HANDLER %u
Icon=vlc
Terminal=false
NoDisplay=true
StartupNotify=false
MimeType=x-scheme-handler/avpilot-play;
Categories=AudioVideo;Player;
EOF
chmod 0644 "$tmp"
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$tmp" || { rm -f "$tmp"; exit 1; }
fi
mv "$tmp" "$DESKTOP"
if command -v xdg-mime >/dev/null 2>&1; then
  xdg-mime default avpilot-play.desktop x-scheme-handler/avpilot-play || true
else
  # ohne xdg-utils: Zuordnung direkt eintragen
  mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}"
  f="${XDG_CONFIG_HOME:-$HOME/.config}/mimeapps.list"
  touch "$f"
  grep -q '^\[Default Applications\]' "$f" || printf '[Default Applications]\n' >> "$f"
  sed -i '/^x-scheme-handler\/avpilot-play=/d' "$f"
  sed -i '/^\[Default Applications\]/a x-scheme-handler/avpilot-play=avpilot-play.desktop' "$f"
fi
refresh
msg "AV Pilot Player-Helfer installiert: $HANDLER" "AV Pilot Player helper installed: $HANDLER"

# Player prüfen und VLC bei Bedarf anbieten
if player=$("$HANDLER" --check 2>/dev/null); then
  msg "Player: $player" "Player: $player"
  case "$player" in vlc:*) ;; *)
    msg "Hinweis: VLC wird bevorzugt, wenn er installiert ist." "Note: VLC is preferred once it is installed." ;;
  esac
  exit 0
fi

msg "VLC ist nicht installiert." "VLC is not installed."
cmd=""
if command -v apt-get >/dev/null 2>&1; then cmd="apt-get install -y vlc"
elif command -v dnf >/dev/null 2>&1; then cmd="dnf install -y vlc"
elif command -v zypper >/dev/null 2>&1; then cmd="zypper --non-interactive install vlc"
elif command -v pacman >/dev/null 2>&1; then cmd="pacman -S --noconfirm vlc"
fi
if [ "$YES" = 0 ] && [ -t 0 ]; then
  if [ -n "$cmd" ] && command -v sudo >/dev/null 2>&1; then
    printf '%s ' "$(msg "VLC jetzt installieren (sudo $cmd)? [J/n]" "Install VLC now (sudo $cmd)? [Y/n]")"
    read -r a
    case "$a" in n*|N*) ;; *)
      # shellcheck disable=SC2086
      sudo $cmd && { msg "VLC installiert." "VLC installed."; exit 0; } ;;
    esac
  elif command -v flatpak >/dev/null 2>&1; then
    printf '%s ' "$(msg "VLC als Flatpak installieren (flathub)? [J/n]" "Install VLC as Flatpak (flathub)? [Y/n]")"
    read -r a
    case "$a" in n*|N*) ;; *)
      flatpak install --user -y flathub org.videolan.VLC && { msg "VLC installiert." "VLC installed."; exit 0; } ;;
    esac
  fi
fi
msg "VLC herunterladen: https://www.videolan.org/vlc/ (die Paketverwaltung Ihrer Distribution bietet ihn meist an)." \
    "Get VLC: https://www.videolan.org/vlc/ (usually available from your distribution's package manager)."
exit 0
