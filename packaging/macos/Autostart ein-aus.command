#!/bin/sh
# AV Pilot beim Anmelden automatisch starten (LaunchAgent) – oder wieder abschalten.
# Läuft im Hintergrund und wird nach einem Absturz neu gestartet.
cd "$(dirname "$0")" || exit 1
LABEL="com.github.traxpoint.av-pilot"
PLIST="$HOME/Library/LaunchAgents/$LABEL.plist"
DIR="$(pwd)"
if [ -f "$PLIST" ]; then
  printf "Autostart ist eingeschaltet. Abschalten und AV Pilot beenden? [j/N] "
  read -r a
  case "$a" in j|J|y|Y)
    launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null
    rm -f "$PLIST"
    echo "Autostart abgeschaltet." ;;
  esac
  exit 0
fi
xattr -d com.apple.quarantine ./av-pilot 2>/dev/null
chmod +x ./av-pilot
mkdir -p "$HOME/Library/LaunchAgents" "$DIR/data"
cat > "$PLIST" <<PL
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$LABEL</string>
  <key>ProgramArguments</key><array><string>$DIR/av-pilot</string></array>
  <key>WorkingDirectory</key><string>$DIR</string>
  <key>EnvironmentVariables</key><dict><key>DATA_DIR</key><string>$DIR/data</string></dict>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardOutPath</key><string>$DIR/data/av-pilot-console.log</string>
  <key>StandardErrorPath</key><string>$DIR/data/av-pilot-console.log</string>
</dict>
</plist>
PL
launchctl bootstrap "gui/$(id -u)" "$PLIST"
echo "Autostart eingeschaltet: AV Pilot läuft jetzt im Hintergrund – https://localhost:8080/"
echo "Ordner nicht verschieben (sonst Autostart erneut einschalten)."
