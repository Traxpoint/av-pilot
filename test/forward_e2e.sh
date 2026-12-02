#!/bin/sh
# E2E-Test Port-Weiterleitungen (v1.27.3): Bind-Regeln, SOCKS5-Anmeldung,
# Passwort-Hash nicht in der API, Server-Schlüssel vergessen nur für Admins.
#
# Voraussetzungen: frisch gestartete App (Standard-Login admin/password),
# ein SSH-Server mit Passwort-Login und AllowTcpForwarding sowie ein HTTP-Ziel,
# das vom SSH-Server aus erreichbar ist. Alles per Umgebungsvariablen:
#   B=http://localhost:8080 SSH_HOST=test-ssh SSH_PORT=22 SSH_USER=pilot \
#   SSH_PASS=secret123 HTTP_TARGET=test-web HTTP_PORT=80 sh test/forward_e2e.sh
set -e
B=${B:-http://localhost:8080}
SSH_HOST=${SSH_HOST:-127.0.0.1}
SSH_PORT=${SSH_PORT:-22}
SSH_USER=${SSH_USER:-pilot}
SSH_PASS=${SSH_PASS:-secret123}
HTTP_TARGET=${HTTP_TARGET:-127.0.0.1}
HTTP_PORT=${HTTP_PORT:-80}
SOCKS_PORT=${SOCKS_PORT:-18080}
PASS=0; FAIL=0
ok()   { PASS=$((PASS+1)); echo "PASS: $1"; }
bad()  { FAIL=$((FAIL+1)); echo "FAIL: $1"; }
check(){ if [ "$2" = "$3" ]; then ok "$1 ($3)"; else bad "$1 (erwartet $2, ist $3)"; fi; }
tok() { grep -o '"token":"[^"]*"' | cut -d'"' -f4; }
jid() { grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4; }
H='Content-Type: application/json'

# Admin-Login (+ erzwungener Passwortwechsel)
TA=$(curl -s -X POST $B/api/auth/login -H "$H" -d '{"username":"admin","password":"password"}' | tok)
curl -s -X POST $B/api/auth/password -H "Authorization: Bearer $TA" -H "$H" \
  -d '{"current_password":"password","new_password":"admin-2026-x"}' >/dev/null
TA=$(curl -s -X POST $B/api/auth/login -H "$H" -d '{"username":"admin","password":"admin-2026-x"}' | tok)
[ -n "$TA" ] && ok "Admin-Login" || bad "Admin-Login"

# Normalbenutzer bob
curl -s -X POST $B/api/users -H "Authorization: Bearer $TA" -H "$H" \
  -d '{"username":"bob","password":"bob-2026-x","groups":[]}' >/dev/null
TB=$(curl -s -X POST $B/api/auth/login -H "$H" -d '{"username":"bob","password":"bob-2026-x"}' | tok)
[ -n "$TB" ] && ok "Bob-Login" || bad "Bob-Login"

conn() { # conn <name> <forwards-json>
  printf '{"id":"","name":"%s","protocol":"ssh","host":"%s","port":%s,"username":"%s","auth_method":"password","password":"%s","forwards":%s}' \
    "$1" "$SSH_HOST" "$SSH_PORT" "$SSH_USER" "$SSH_PASS" "$2"
}

# 1) Bob: Bind auf 0.0.0.0 → abgelehnt
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/connections -H "Authorization: Bearer $TB" -H "$H" \
  -d "$(conn bob-public '[{"id":"","type":"local","bind_addr":"0.0.0.0","bind_port":18081,"target_host":"x","target_port":80}]')")
check "Bob darf nicht an 0.0.0.0 binden" 400 "$C"

# 2) Bob: Hostname als Bind-Adresse → abgelehnt
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/connections -H "Authorization: Bearer $TB" -H "$H" \
  -d "$(conn bob-host '[{"id":"","type":"local","bind_addr":"evil.example","bind_port":18082,"target_host":"x","target_port":80}]')")
check "Hostname als Bind-Adresse abgelehnt" 400 "$C"

# 3) Bob: 127.0.0.1 → erlaubt
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/connections -H "Authorization: Bearer $TB" -H "$H" \
  -d "$(conn bob-local '[{"id":"","type":"local","bind_addr":"127.0.0.1","bind_port":18083,"target_host":"x","target_port":80}]')")
check "Bob darf an 127.0.0.1 binden" 200 "$C"

# 4) Admin: SOCKS5 auf 0.0.0.0 ohne Zugangsdaten → abgelehnt
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/connections -H "Authorization: Bearer $TA" -H "$H" \
  -d "$(conn socks-noauth "[{\"id\":\"\",\"type\":\"dynamic\",\"bind_addr\":\"0.0.0.0\",\"bind_port\":$SOCKS_PORT}]")")
check "SOCKS5 auf 0.0.0.0 ohne Passwort abgelehnt" 400 "$C"

# 5) Admin: SOCKS5 auf 0.0.0.0 mit Zugangsdaten → erlaubt, Hash nicht in der Antwort
R=$(curl -s -X POST $B/api/connections -H "Authorization: Bearer $TA" -H "$H" \
  -d "$(conn socks-auth "[{\"id\":\"\",\"type\":\"dynamic\",\"bind_addr\":\"0.0.0.0\",\"bind_port\":$SOCKS_PORT,\"socks_user\":\"proxy\",\"socks_pass\":\"sockspw-1\"}]")")
# serde_json sortiert die Schlüssel: Verbindungs-ID steht vor "key_id",
# Regel-ID nach "enabled"
CID=$(echo "$R" | grep -o '"id":"[^"]*","key_id"' | cut -d'"' -f4)
FID=$(echo "$R" | grep -o '"enabled":[a-z]*,"id":"[^"]*"' | head -1 | cut -d'"' -f6)
[ -n "$CID" ] && [ -n "$FID" ] && ok "SOCKS5 mit Passwort angelegt" || bad "SOCKS5 anlegen: $R"
echo "$R" | grep -q 'pbkdf2' && bad "Passwort-Hash in API-Antwort" || ok "Kein Passwort-Hash in API-Antwort"
echo "$R" | grep -q '"socks_pass_set":true' && ok "socks_pass_set gemeldet" || bad "socks_pass_set fehlt"
curl -s $B/api/state -H "Authorization: Bearer $TA" | grep -q pbkdf2 && bad "Hash in /api/state" || ok "Kein Hash in /api/state"

# 6) Starten und benutzen
curl -s -X POST $B/api/connections/$CID/forwards/$FID/start -H "Authorization: Bearer $TA" >/dev/null
sleep 1
OUT=$(curl -s --max-time 10 --noproxy '' --socks5-hostname proxy:sockspw-1@127.0.0.1:$SOCKS_PORT http://$HTTP_TARGET:$HTTP_PORT/ || true)
[ -n "$OUT" ] && ok "SOCKS5 mit richtigem Passwort liefert Ziel" || bad "SOCKS5 mit Passwort: keine Antwort"
C=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 --noproxy '' --socks5-hostname proxy:falsch@127.0.0.1:$SOCKS_PORT http://$HTTP_TARGET:$HTTP_PORT/ || true)
check "SOCKS5 mit falschem Passwort abgewiesen" 000 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 --noproxy '' --socks5-hostname 127.0.0.1:$SOCKS_PORT http://$HTTP_TARGET:$HTTP_PORT/ || true)
check "SOCKS5 ohne Anmeldung abgewiesen" 000 "$C"

# 7) Speichern mit leerem Passwortfeld behält das Passwort
curl -s -X POST $B/api/connections/$CID/forwards/$FID/stop -H "Authorization: Bearer $TA" >/dev/null
C=$(curl -s -o /dev/null -w '%{http_code}' -X PUT $B/api/connections/$CID -H "Authorization: Bearer $TA" -H "$H" \
  -d "$(conn socks-auth "[{\"id\":\"$FID\",\"type\":\"dynamic\",\"bind_addr\":\"0.0.0.0\",\"bind_port\":$SOCKS_PORT,\"socks_user\":\"proxy\"}]")")
check "Speichern ohne neues Passwort" 200 "$C"
sleep 1
curl -s -X POST $B/api/connections/$CID/forwards/$FID/start -H "Authorization: Bearer $TA" >/dev/null
sleep 1
OUT=$(curl -s --max-time 10 --noproxy '' --socks5-hostname proxy:sockspw-1@127.0.0.1:$SOCKS_PORT http://$HTTP_TARGET:$HTTP_PORT/ || true)
[ -n "$OUT" ] && ok "Altes SOCKS5-Passwort gilt weiter" || bad "Altes SOCKS5-Passwort verloren"
curl -s -X POST $B/api/connections/$CID/forwards/$FID/stop -H "Authorization: Bearer $TA" >/dev/null

# 8) Server-Schlüssel vergessen: nur Admin
BID=$(curl -s $B/api/state -H "Authorization: Bearer $TB" | grep -o '"id":"[^"]*","key_id":[^,]*,"key_passphrase":[^,]*,"name":"bob-local"' | cut -d'"' -f4)
C=$(curl -s -o /dev/null -w '%{http_code}' -X DELETE $B/api/connections/$BID/hostkey -H "Authorization: Bearer $TB")
check "Bob darf Server-Schlüssel nicht vergessen" 401 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' -X DELETE $B/api/connections/$CID/hostkey -H "Authorization: Bearer $TA")
check "Admin darf Server-Schlüssel vergessen" 200 "$C"

echo "Ergebnis: $PASS bestanden, $FAIL fehlgeschlagen"
[ "$FAIL" = 0 ]
