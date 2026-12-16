#!/bin/sh
# AV Pilot starten (Linux, entpacktes .tar.gz). Daten liegen im Ordner "data"
# neben diesem Skript; DATA_DIR/PORT/TLS_MODE können vorher gesetzt werden.
# Menüeintrag (KDE, GNOME, XFCE …): ./install-desktop.sh
cd "$(dirname "$0")" || exit 1
: "${DATA_DIR:=$(pwd)/data}"
export DATA_DIR
PORT="${PORT:-8080}"
case "$(echo "${TLS_MODE:-https}" | tr 'A-Z' 'a-z')" in off) SCHEME=http ;; *) SCHEME=https ;; esac
URL="$SCHEME://localhost:$PORT/"
open_browser() { command -v xdg-open >/dev/null 2>&1 && xdg-open "$URL" >/dev/null 2>&1; }
# Läuft AV Pilot schon (z. B. zweiter Klick im Menü)? Dann nur die Oberfläche öffnen.
if command -v bash >/dev/null 2>&1 && timeout 2 bash -c "exec 3<>/dev/tcp/127.0.0.1/$PORT" 2>/dev/null; then
  echo "AV Pilot läuft bereits – Weboberfläche: $URL"
  open_browser
  exit 0
fi
echo "AV Pilot startet – Weboberfläche: $URL (Beenden: Strg+C)"
echo "Daten: $DATA_DIR"
( sleep 3; open_browser ) &
exec ./av-pilot
