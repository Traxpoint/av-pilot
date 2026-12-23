#!/bin/bash
# AV Pilot Player-Helfer entfernen (VLC bleibt installiert).
set -u
APP="$HOME/Applications/AV Pilot Player.app"
LSREG=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
[ -x "$LSREG" ] && [ -d "$APP" ] && "$LSREG" -u "$APP" 2>/dev/null
rm -rf "$APP" "$HOME/Library/Application Support/AV Pilot/avpilot-play.sh"
rmdir "$HOME/Library/Application Support/AV Pilot" 2>/dev/null
echo "AV Pilot Player removed / entfernt."
