#!/usr/bin/env bash
# Startversuch eines gebauten AV-Pilot-Programms (CI, alle Plattformen):
# frischer Datenordner, HTTP ohne TLS, Weboberfläche muss antworten und
# auth.json (Standard-Admin) angelegt werden.
#   packaging/smoke-test.sh <Pfad zur Programmdatei>
set -euo pipefail
BIN="$1"
DATA="$(mktemp -d)"
LOG="$DATA/../avp-smoke-$$.log"
DATA_DIR="$DATA" TLS_MODE=off PORT=18080 SNMP_TRAP_PORT=11162 "$BIN" >"$LOG" 2>&1 &
PID=$!
code=000
for _ in $(seq 1 90); do
  code=$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:18080/ || true)
  [ "$code" = 200 ] && break
  kill -0 "$PID" 2>/dev/null || break
  sleep 1
done
health=$(curl -s http://127.0.0.1:18080/healthz || true)
kill "$PID" 2>/dev/null || true
command -v taskkill >/dev/null 2>&1 && taskkill //F //IM av-pilot.exe >/dev/null 2>&1 || true
wait "$PID" 2>/dev/null || true
echo "---- Ausgabe ----"; tail -40 "$LOG"
echo "---- /healthz ----"; echo "$health"
[ "$code" = 200 ] || { echo "FEHLER: Weboberfläche antwortet nicht (HTTP $code)"; exit 1; }
[ -f "$DATA/auth.json" ] || { echo "FEHLER: $DATA/auth.json fehlt"; exit 1; }
echo "OK: Weboberfläche antwortet, Datenordner angelegt"
