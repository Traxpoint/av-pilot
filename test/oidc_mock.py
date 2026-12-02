#!/usr/bin/env python3
"""Minimaler OIDC-Mock-IdP für E2E-Tests: Discovery, JWKS, Token-Endpunkt.
Signiert ID-Tokens mit RS256 (cryptography). Benutzer: alice, Gruppe: av-admins."""
import base64
import json
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import rsa, padding

ISSUER = "http://test-oidc:8081"
CLIENT_ID = "sshpilot"
KID = "mock-key-1"
NONCES = {}

key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
pub = key.public_key().public_numbers()


def b64u(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def b64u_int(n: int) -> str:
    return b64u(n.to_bytes((n.bit_length() + 7) // 8, "big"))


def jwt(payload: dict) -> str:
    header = {"alg": "RS256", "typ": "JWT", "kid": KID}
    signing_input = (b64u(json.dumps(header).encode()) + "." + b64u(json.dumps(payload).encode())).encode()
    sig = key.sign(signing_input, padding.PKCS1v15(), hashes.SHA256())
    return signing_input.decode() + "." + b64u(sig)


class Handler(BaseHTTPRequestHandler):
    def _json(self, obj, status=200):
        body = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path.startswith("/authorize"):
            # Wie ein echter IdP: Nonce an den state (Code) binden
            q = parse_qs(self.path.split("?", 1)[1])
            state = q.get("state", [""])[0]
            NONCES[state] = q.get("nonce", [""])[0]
            self._json({"code": state})
        elif self.path == "/.well-known/openid-configuration":
            self._json({
                "issuer": ISSUER,
                "authorization_endpoint": ISSUER + "/authorize",
                "token_endpoint": ISSUER + "/token",
                "jwks_uri": ISSUER + "/jwks",
            })
        elif self.path == "/jwks":
            self._json({"keys": [{"kty": "RSA", "use": "sig", "kid": KID, "alg": "RS256",
                                   "n": b64u_int(pub.n), "e": b64u_int(pub.e)}]})
        else:
            self._json({"error": "not found"}, 404)

    def do_POST(self):
        if self.path != "/token":
            self._json({"error": "not found"}, 404)
            return
        length = int(self.headers.get("Content-Length", 0))
        form = parse_qs(self.rfile.read(length).decode())
        code = form.get("code", [""])[0]
        # Nonce kommt aus der Authorization (gebunden an den Code/state),
        # NICHT aus dem Token-Formular (wie bei echten IdPs).
        nonce = NONCES.get(code, "")
        print("oidc-mock: token für code:", code, "nonce:", nonce, flush=True)
        now = int(time.time())
        id_token = jwt({
            "iss": ISSUER,
            "aud": CLIENT_ID,
            "sub": "alice",
            "preferred_username": "alice",
            "email": "alice@example.com",
            "groups": ["av-admins"],
            "nonce": nonce,
            "iat": now,
            "exp": now + 600,
        })
        self._json({"id_token": id_token, "access_token": "mock-access", "token_type": "Bearer"})

    def log_message(self, fmt, *args):
        print("oidc-mock:", fmt % args, flush=True)


if __name__ == "__main__":
    HTTPServer(("0.0.0.0", 8081), Handler).serve_forever()
