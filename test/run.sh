#!/usr/bin/env bash
# Einstieg für alle automatisierten Tests von AV Pilot.
#
#   test/run.sh                 Standard: unit api docs (+ proto/sim/ui, wenn die Voraussetzungen da sind)
#   test/run.sh all             alle Stufen; fehlende Voraussetzungen führen zu Fehlern statt zum Überspringen
#   test/run.sh api ui          nur die genannten Stufen
#
# Stufen (Beschreibung in docs/tests/README.md):
#   unit   Rust-Unit-Tests (cargo test)
#   api    Integrations-/API-Tests gegen die laufende App (Node, ohne Zusatzdienste)
#   proto  Protokoll-Tests gegen echte Server in Containern (SSH, Telnet, VNC, RDP, SNMP, Traps, …)
#          und die SNMP-Interop-Tests aus Rust
#   sim    Simulator-Tests (Licht, Codecs/Steuerungen, eigene Standards; braucht root für Netz-Namespaces)
#   ui     Browser-Tests mit Playwright (Chromium)
#   docs   Prüft, dass jeder Test im Testkatalog beschrieben ist und umgekehrt, und dass jede
#          Fehlermeldung des Servers eine Übersetzung hat (scripts/i18n/server-messages.py --check)
#
# Umgebungsvariablen:
#   AVTEST_TARGETS=auto|keep|off   auto (Standard): Testziele per Docker starten und danach stoppen,
#                                  keep: starten und laufen lassen, off: nicht anfassen
#   AVTEST_BASE_IMAGE=…            Basis-Image der Testziele (Standard ubuntu:24.04)
#   AVTEST_VERBOSE=1               App-Ausgaben live anzeigen
#   AVTEST_KEEP_DATA=1             Datenverzeichnisse der Test-Instanzen nicht löschen
# Ergebnisse: test-results/<stufe>.xml (JUnit) und test-results/zusammenfassung.txt
set -uo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
OUT="$ROOT/test-results"
mkdir -p "$OUT"
: >"$OUT/zusammenfassung.txt"

STRICT=0
STAGES=()
if [ $# -eq 0 ]; then
  STAGES=(unit api proto sim ui docs)
elif [ "$1" = all ]; then
  STRICT=1
  STAGES=(unit api proto sim ui docs)
else
  STAGES=("$@")
fi
[ "$STRICT" = 1 ] && export AVTEST_REQUIRE_TARGETS=1 AVTEST_REQUIRE_SIM=1

declare -A RESULT
FAILED=0
have() { command -v "$1" >/dev/null 2>&1; }
note() { printf '\n\033[1;34m== %s ==\033[0m\n' "$*"; }
result() { # result <stufe> <OK|FEHLER|ÜBERSPRUNGEN> [grund]
  RESULT[$1]="$2${3:+ ($3)}"
  [ "$2" = FEHLER ] && FAILED=1
  printf '%-6s %s\n' "$1" "${RESULT[$1]}" >>"$OUT/zusammenfassung.txt"
}
skip_or_fail() { # Voraussetzung fehlt: im Modus all ein Fehler, sonst übersprungen
  if [ "$STRICT" = 1 ]; then result "$1" FEHLER "$2"; else result "$1" ÜBERSPRUNGEN "$2"; fi
}
node_tests() { # node_tests <stufe> <dateien…>
  local stage=$1; shift
  # Zeitgrenze je Testdatei: 10 Minuten. Die große Browser-Datei braucht auf schnellen Prüfrechnern
  # rund 3 Minuten, auf langsamen über 5; mit 5 Minuten brach sie dort ohne einen fehlerhaften Test ab.
  node --test --test-timeout=600000 \
    --test-reporter=spec --test-reporter-destination=stdout \
    --test-reporter=junit --test-reporter-destination="$OUT/$stage.xml" "$@"
}

needs_bin=0
for s in "${STAGES[@]}"; do case $s in api|proto|sim|ui) needs_bin=1 ;; esac; done
if [ "$needs_bin" = 1 ] && [ -z "${AVPILOT_BIN:-}" ]; then
  note "Build (cargo build --locked)"
  cargo build --locked || { echo "Build fehlgeschlagen" >&2; exit 1; }
fi
if ! have node || [ "$(node -p 'process.versions.node.split(".")[0]')" -lt 22 ]; then
  echo "Node.js 22 oder neuer wird gebraucht" >&2
  exit 1
fi

TARGETS_STARTED=0
cleanup() {
  if [ "$TARGETS_STARTED" = 1 ] && [ "${AVTEST_TARGETS:-auto}" = auto ]; then
    docker compose -f test/targets/docker-compose.yml down -t 2 >/dev/null 2>&1 || true
  fi
  if [ -n "${SIM_STARTED:-}" ]; then test/simulators/sim-net.sh down >/dev/null 2>&1 || true; fi
}
trap cleanup EXIT

start_targets() {
  [ "${AVTEST_TARGETS:-auto}" = off ] && return 0
  have docker || return 1
  docker compose -f test/targets/docker-compose.yml up -d --build --wait >/dev/null || return 1
  TARGETS_STARTED=1
  # bis SSH und SNMP antworten (Container laufen, Dienste brauchen einen Moment)
  for _ in $(seq 1 30); do
    (echo >/dev/tcp/172.31.250.10/22) >/dev/null 2>&1 && break
    sleep 1
  done
  sleep 2
}

for stage in "${STAGES[@]}"; do
  case $stage in
    unit)
      note "Stufe unit: Rust-Unit-Tests"
      if cargo test --locked 2>&1 | tee "$OUT/unit.log"; then result unit OK; else result unit FEHLER; fi
      ;;
    api)
      note "Stufe api: Integrations-/API-Tests"
      if node_tests api test/integration/*.test.mjs; then result api OK; else result api FEHLER; fi
      ;;
    proto)
      note "Stufe proto: Protokoll-Tests gegen Container-Ziele"
      if ! start_targets; then
        skip_or_fail proto "Docker/Testziele nicht verfügbar"
        continue
      fi
      ok=1
      SNMP_IT_ADDR=172.31.250.23:161 cargo test --locked interop -- --ignored 2>&1 | tee "$OUT/proto-interop.log" || ok=0
      node_tests proto test/protocols/*.test.mjs || ok=0
      if [ $ok = 1 ]; then result proto OK; else result proto FEHLER; fi
      ;;
    sim)
      note "Stufe sim: Simulatoren (Licht, Codecs, eigene Standards)"
      if [ "$(id -u)" != 0 ]; then
        skip_or_fail sim "braucht root für Netz-Namespaces (sudo test/run.sh sim)"
        continue
      fi
      if ! have ip || ! have python3; then skip_or_fail sim "iproute2/python3 fehlen"; continue; fi
      test/simulators/sim-net.sh up && SIM_STARTED=1
      if node_tests sim test/simulators/*.test.mjs; then result sim OK; else result sim FEHLER; fi
      test/simulators/sim-net.sh down >/dev/null 2>&1 || true
      SIM_STARTED=
      ;;
    ui)
      note "Stufe ui: Browser-Tests (Playwright)"
      if ! node -e 'require("playwright")' >/dev/null 2>&1 && ! (cd test && node -e 'require("playwright")') >/dev/null 2>&1; then
        skip_or_fail ui "Playwright fehlt (cd test && npm ci && npx playwright install chromium)"
        continue
      fi
      # Für UI-12 (Terminal im Browser) die Container-Ziele nutzen, falls vorhanden
      [ "$TARGETS_STARTED" = 1 ] || start_targets || true
      if node_tests ui test/ui/*.test.mjs; then result ui OK; else result ui FEHLER; fi
      ;;
    docs)
      note "Stufe docs: Testkatalog vollständig, Server-Meldungen übersetzt?"
      if node test/tools/catalog.mjs --check && python3 scripts/i18n/server-messages.py --check; then result docs OK; else result docs FEHLER; fi
      ;;
    *)
      echo "Unbekannte Stufe: $stage" >&2
      exit 2
      ;;
  esac
done

note "Zusammenfassung"
cat "$OUT/zusammenfassung.txt"
echo "JUnit-Berichte: $OUT/*.xml"
exit $FAILED
