#!/usr/bin/env python3
"""E2E: kompletter OIDC-Flow gegen sec-app + Mock-IdP (im Docker-Netz).
Prüft: Redirect, Callback, Session, Gruppen-Mapping (is_admin) und stabile
Vault-Ableitung über zwei Logins (Verbindungstest nach Re-Login)."""
import json
import re
import urllib.parse
import urllib.request

APP = "http://sec-app:8080"
IDP = "http://localhost:8081"


def req(url, data=None, token=None, redirect=False):
    r = urllib.request.Request(url, data=data)
    if token:
        r.add_header("Authorization", "Bearer " + token)
    if data is not None:
        ctype = "application/json" if data.startswith(b"{") else "application/x-www-form-urlencoded"
        r.add_header("Content-Type", ctype)
    if redirect:
        return urllib.request.urlopen(r)
    opener = urllib.request.build_opener(NoRedirect())
    try:
        return opener.open(r)
    except urllib.error.HTTPError as e:
        return e


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def login():
    resp = req(APP + "/api/auth/oidc/login")
    assert resp.status in (301, 302, 303, 307, 308), f"Login-Redirect erwartet, got {resp.status}"
    loc = resp.headers["Location"]
    q = urllib.parse.parse_qs(urllib.parse.urlparse(loc).query)
    state, nonce = q["state"][0], q["nonce"][0]
    # Benutzer-Login am IdP simulieren: /authorize bindet die Nonce an den state
    urllib.request.urlopen(IDP + "/authorize?" + urllib.parse.urlparse(loc).query)
    # Die App löst den Code selbst am Token-Endpunkt ein (kein manueller JWT nötig)
    cb = req(APP + "/api/auth/oidc/callback?" + urllib.parse.urlencode({"code": state, "state": state}), redirect=True)
    html = cb.read().decode()
    m = re.search(r'sshpilot_token","([0-9a-f]+)"', html)
    assert m, "Kein Session-Token im Callback: " + html[:200]
    return m.group(1)


t1 = login()
st = json.load(req(APP + "/api/auth/status", token=t1))
assert st["authenticated"] and st["username"] == "alice", st
assert st["is_admin"], "Gruppen-Mapping (Admin) fehlgeschlagen: " + str(st)
print("OIDC-Login + Gruppen-Mapping (alice, Admin): OK")

# Verbindung mit Secret anlegen (Vault des SSO-Benutzers)
conn = {"id": "", "name": "SSO-Dropbear", "protocol": "ssh", "host": "test-telnetd",
        "port": 22, "username": "pilot", "password": "secret123"}
r = req(APP + "/api/connections", data=json.dumps(conn).encode(), token=t1)
cid = json.loads(r.read())["id"]

# Zweiter Login: neuer Token, Vault muss weiterhin entsperrbar sein
t2 = login()
r = req(APP + f"/api/connections/{cid}/test", data=b"", token=t2)
result = json.loads(r.read())
assert result.get("ok"), "Verbindungstest nach Re-Login fehlgeschlagen: " + str(result)
print("Vault nach Re-Login stabil (Verbindungstest mit Secret): OK")
print("OIDC E2E: ALLE CHECKS BESTANDEN")
