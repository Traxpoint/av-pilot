#!/bin/sh
# E2E-Sicherheitstest (Mehrbenutzer-Isolation): Export, Archive, Schlüssel.
# Läuft in einem Container mit curl im selben Docker-Netz wie sec-app (B anpassen);
# das App-Image hat seit v1.69.0 keine Shell mehr.
set -e
B=http://localhost:8080
PASS=0; FAIL=0
ok()   { PASS=$((PASS+1)); echo "PASS: $1"; }
bad()  { FAIL=$((FAIL+1)); echo "FAIL: $1"; }
check(){ # check <beschreibung> <erwarteter-http-code> <ist-http-code>
  if [ "$2" = "$3" ]; then ok "$1 ($3)"; else bad "$1 (erwartet $2, ist $3)"; fi
}
tok() { grep -o '"token":"[^"]*"' | cut -d'"' -f4; }
jid() { grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4; }

# Admin: Login + erzwungener Passwortwechsel
TA=$(curl -s -X POST $B/api/auth/login -H 'Content-Type: application/json' -d '{"username":"admin","password":"password"}' | tok)
curl -s -X POST $B/api/auth/password -H "Authorization: Bearer $TA" -H 'Content-Type: application/json' \
  -d '{"current_password":"password","new_password":"admin-2026-x"}' >/dev/null
TA=$(curl -s -X POST $B/api/auth/login -H 'Content-Type: application/json' -d '{"username":"admin","password":"admin-2026-x"}' | tok)
[ -n "$TA" ] && ok "Admin-Login nach Passwortwechsel" || bad "Admin-Login"

# Admin: Schlüssel + Verbindung mit Passwort
KA=$(curl -s -X POST $B/api/keys/generate -H "Authorization: Bearer $TA" -H 'Content-Type: application/json' -d '{"name":"Admin-Key","key_type":"ed25519"}' | jid)
curl -s -X POST $B/api/connections -H "Authorization: Bearer $TA" -H 'Content-Type: application/json' \
  -d '{"id":"","name":"Admin-Conn","protocol":"ssh","host":"example.invalid","port":22,"username":"root","password":"admin-secret-99"}' >/dev/null
[ -n "$KA" ] && ok "Admin-Schlüssel erzeugt" || bad "Admin-Schlüssel"

# Bob: anlegen + Login
curl -s -X POST $B/api/users -H "Authorization: Bearer $TA" -H 'Content-Type: application/json' \
  -d '{"username":"bob","password":"bob-2026-x","groups":[]}' >/dev/null
TB=$(curl -s -X POST $B/api/auth/login -H 'Content-Type: application/json' -d '{"username":"bob","password":"bob-2026-x"}' | tok)
[ -n "$TB" ] && ok "Bob-Login" || bad "Bob-Login"

# Bob: eigener Schlüssel
KB=$(curl -s -X POST $B/api/keys/generate -H "Authorization: Bearer $TB" -H 'Content-Type: application/json' -d '{"name":"Bob-Key","key_type":"ed25519"}' | jid)
[ -n "$KB" ] && ok "Bob-Schlüssel erzeugt" || bad "Bob-Schlüssel"

# 1) Bob-Export mit Secrets: nur eigener privater Schlüssel, kein Admin-Material
curl -s "$B/api/export?secrets=1" -H "Authorization: Bearer $TB" > /tmp/bob-export.json
PK=$(grep -c 'BEGIN OPENSSH PRIVATE KEY' /tmp/bob-export.json || true)
[ "$PK" = "1" ] && ok "Export enthält genau 1 privaten Schlüssel (Bob)" || bad "Private Keys im Bob-Export: $PK (erwartet 1)"
grep -q "$KA" /tmp/bob-export.json && bad "Admin-Schlüssel-ID im Bob-Export" || ok "Keine Admin-Schlüssel-ID im Bob-Export"
grep -q 'admin-secret-99' /tmp/bob-export.json && bad "Admin-Passwort im Bob-Export" || ok "Kein Admin-Passwort im Bob-Export"

# 2) Archive: für Bob komplett gesperrt
C=$(curl -s -o /dev/null -w '%{http_code}' $B/api/archives -H "Authorization: Bearer $TB")
check "Bob: Archive auflisten gesperrt" 401 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/archives -H "Authorization: Bearer $TB" -H 'Content-Type: application/json' -d '{"name":"bob.json"}')
check "Bob: Archiv erstellen gesperrt" 401 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' $B/api/archives/x.json -H "Authorization: Bearer $TB")
check "Bob: Archiv download gesperrt" 401 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/archives/x.json/restore -H "Authorization: Bearer $TB" -H 'Content-Type: application/json' -d '{"mode":"replace"}')
check "Bob: Archiv-Restore gesperrt" 401 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/import/archive -H "Authorization: Bearer $TB" -H 'Content-Type: application/json' -d '{"content":"{}","mode":"replace"}')
check "Bob: JSON-Import gesperrt" 401 "$C"

# 3) Fremden Schlüssel löschen → 404 (kein Existenz-Leak), Schlüssel bleibt
C=$(curl -s -o /dev/null -w '%{http_code}' -X DELETE $B/api/keys/$KA -H "Authorization: Bearer $TB")
check "Bob: fremden Schlüssel löschen → 404" 404 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' $B/api/state -H "Authorization: Bearer $TA")
check "Admin-Schlüssel existiert noch" 200 "$C"

# 4) Fremden Schlüssel per key_id referenzieren → 404
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/connections -H "Authorization: Bearer $TB" -H 'Content-Type: application/json' \
  -d "{\"id\":\"\",\"name\":\"Bob-Fremdkey\",\"protocol\":\"ssh\",\"host\":\"h\",\"port\":22,\"username\":\"u\",\"auth_method\":\"key\",\"key_id\":\"$KA\"}")
check "Bob: fremden key_id nutzen → 404" 404 "$C"

# 5) get_state: Bob sieht nur eigenen Schlüssel
curl -s $B/api/state -H "Authorization: Bearer $TB" > /tmp/bob-state.json
grep -q "$KA" /tmp/bob-state.json && bad "Admin-Schlüssel in Bobs get_state" || ok "get_state ohne Admin-Schlüssel"
grep -q "$KB" /tmp/bob-state.json && ok "get_state enthält Bobs Schlüssel" || bad "Bobs Schlüssel fehlt in get_state"

# 6) Admin-Export: weiterhin vollständig (eigener privater Schlüssel enthalten)
curl -s "$B/api/export?secrets=1" -H "Authorization: Bearer $TA" > /tmp/admin-export.json
grep -q 'BEGIN OPENSSH PRIVATE KEY' /tmp/admin-export.json && ok "Admin-Export enthält privaten Schlüssel" || bad "Admin-Export ohne privaten Schlüssel"

# 7) Admin: Archiv erstellen + auflisten weiterhin möglich
C=$(curl -s -o /dev/null -w '%{http_code}' -X POST $B/api/archives -H "Authorization: Bearer $TA" -H 'Content-Type: application/json' -d '{"name":"sec-test.json"}')
check "Admin: Archiv erstellen" 200 "$C"
C=$(curl -s -o /dev/null -w '%{http_code}' $B/api/archives -H "Authorization: Bearer $TA")
check "Admin: Archive auflisten" 200 "$C"

echo "----------------------------------------"
echo "ERGEBNIS: $PASS bestanden, $FAIL fehlgeschlagen"
[ "$FAIL" = "0" ]
