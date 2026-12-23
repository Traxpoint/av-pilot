#!/bin/bash
# AV Pilot Player-Helfer für macOS installieren (nur für den eigenen Benutzer).
# Doppelklick im Finder (beim ersten Mal: Rechtsklick → Öffnen bzw. Systemeinstellungen →
# Datenschutz & Sicherheit → "Dennoch öffnen", das Skript ist nicht signiert).
#
# Legt "~/Applications/AV Pilot Player.app" an (mit osacompile erzeugt, registriert die
# Adressen avpilot-play:) und kopiert avpilot-play.sh nach
# "~/Library/Application Support/AV Pilot". Entfernen: "Uninstall AV Pilot Player.command".
set -euo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
case "${LANG:-}$(defaults read -g AppleLanguages 2>/dev/null | tr -d '\n ' | cut -c1-6)" in
  *de*) L=de ;; *) L=en ;;
esac
msg() { if [ "$L" = de ]; then printf '%s\n' "$1"; else printf '%s\n' "$2"; fi; }

SUP="$HOME/Library/Application Support/AV Pilot"
APP="$HOME/Applications/AV Pilot Player.app"
mkdir -p "$SUP" "$HOME/Applications"
cp "$DIR/avpilot-play.sh" "$SUP/avpilot-play.sh"
chmod 0755 "$SUP/avpilot-play.sh"
xattr -d com.apple.quarantine "$SUP/avpilot-play.sh" 2>/dev/null || true

rm -rf "$APP"
osacompile -o "$APP" \
  -e 'on open location theURL' \
  -e '  set h to POSIX path of (path to application support folder from user domain) & "AV Pilot/avpilot-play.sh"' \
  -e '  do shell script quoted form of h & " " & quoted form of theURL & " >/dev/null 2>&1 &"' \
  -e 'end open location' \
  -e 'on run' \
  -e '  display dialog "AV Pilot Player: avpilot-play: → VLC" buttons {"OK"} default button 1 with title "AV Pilot Player"' \
  -e 'end run'

PB=/usr/libexec/PlistBuddy
PL="$APP/Contents/Info.plist"
"$PB" -c "Set :CFBundleIdentifier de.traxpoint.avpilot.player" "$PL" 2>/dev/null \
  || "$PB" -c "Add :CFBundleIdentifier string de.traxpoint.avpilot.player" "$PL"
"$PB" -c "Set :CFBundleName AV Pilot Player" "$PL" 2>/dev/null || true
"$PB" -c "Delete :CFBundleURLTypes" "$PL" 2>/dev/null || true
"$PB" -c "Add :CFBundleURLTypes array" \
      -c "Add :CFBundleURLTypes:0 dict" \
      -c "Add :CFBundleURLTypes:0:CFBundleURLName string AV Pilot Stream" \
      -c "Add :CFBundleURLTypes:0:CFBundleURLSchemes array" \
      -c "Add :CFBundleURLTypes:0:CFBundleURLSchemes:0 string avpilot-play" "$PL"
"$PB" -c "Add :LSUIElement bool true" "$PL" 2>/dev/null || true
# Info.plist geändert: lokal (ad hoc) neu signieren, sonst startet die App auf Apple Silicon nicht
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
LSREG=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
[ -x "$LSREG" ] && "$LSREG" -f "$APP" || true

msg "AV Pilot Player-Helfer installiert: $APP" "AV Pilot Player helper installed: $APP"

if "$SUP/avpilot-play.sh" --check >/dev/null 2>&1; then
  msg "Player: $("$SUP/avpilot-play.sh" --check)" "Player: $("$SUP/avpilot-play.sh" --check)"
else
  msg "VLC ist nicht installiert." "VLC is not installed."
  if command -v brew >/dev/null 2>&1; then
    read -r -p "$(msg 'VLC jetzt mit Homebrew installieren (brew install --cask vlc)? [J/n] ' 'Install VLC now with Homebrew (brew install --cask vlc)? [Y/n] ')" a
    case "$a" in n*|N*) ;; *) brew install --cask vlc && msg "VLC installiert." "VLC installed." ;; esac
  else
    read -r -p "$(msg 'VLC-Downloadseite öffnen? [J/n] ' 'Open the VLC download page? [Y/n] ')" a
    case "$a" in n*|N*) ;; *) open "https://www.videolan.org/vlc/download-macosx.html" ;; esac
  fi
fi
msg "Fertig. Dieses Fenster kann geschlossen werden." "Done. You can close this window."
