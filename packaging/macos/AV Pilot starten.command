#!/bin/sh
# AV Pilot starten (macOS). Doppelklick öffnet dieses Skript im Terminal.
# Daten liegen im Ordner "data" neben diesem Skript; Beenden: Fenster schließen
# oder Ctrl+C.
cd "$(dirname "$0")" || exit 1
# Aus dem Internet geladene Dateien sind von macOS gesperrt (Quarantäne):
# für die Programmdatei aufheben, sonst verweigert Gatekeeper den Start.
xattr -d com.apple.quarantine ./av-pilot 2>/dev/null
chmod +x ./av-pilot
: "${DATA_DIR:=$(pwd)/data}"
export DATA_DIR
PORT="${PORT:-8080}"
case "$(echo "${TLS_MODE:-https}" | tr 'A-Z' 'a-z')" in off) SCHEME=http ;; *) SCHEME=https ;; esac
URL="$SCHEME://localhost:$PORT/"
echo "AV Pilot startet – Weboberfläche: $URL"
echo "Daten: $DATA_DIR"
echo "Beenden: dieses Fenster schließen oder Ctrl+C"
( sleep 3; open "$URL" ) &
exec ./av-pilot
