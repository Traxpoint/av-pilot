#!/bin/sh
# AV Pilot starten (Linux, entpacktes .tar.gz). Daten liegen im Ordner "data"
# neben diesem Skript; DATA_DIR/PORT/TLS_MODE können vorher gesetzt werden.
cd "$(dirname "$0")" || exit 1
: "${DATA_DIR:=$(pwd)/data}"
export DATA_DIR
PORT="${PORT:-8080}"
case "$(echo "${TLS_MODE:-https}" | tr 'A-Z' 'a-z')" in off) SCHEME=http ;; *) SCHEME=https ;; esac
URL="$SCHEME://localhost:$PORT/"
echo "AV Pilot startet – Weboberfläche: $URL (Beenden: Strg+C)"
echo "Daten: $DATA_DIR"
( sleep 3; command -v xdg-open >/dev/null 2>&1 && xdg-open "$URL" >/dev/null 2>&1 ) &
exec ./av-pilot
