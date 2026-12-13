# Teil von fw_device_sim.sh (Firmware-Installation testen)
# Simulierte Hersteller-API: POST /api/v1/firmware/update {"url": ...} -> lädt die Datei
import json, urllib.request, hashlib, base64
from http.server import BaseHTTPRequestHandler, HTTPServer
class H(BaseHTTPRequestHandler):
    def do_POST(self):
        auth = self.headers.get("authorization", "")
        if auth != "Basic " + base64.b64encode(b"fwtest:Geraet-2026").decode():
            self.send_response(401); self.end_headers(); self.wfile.write(b'{"error":"auth"}'); return
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        data = urllib.request.urlopen(body["url"], timeout=10).read()
        ok = hashlib.sha256(data).hexdigest() == body.get("sha256")
        out = json.dumps({"result": "accepted" if ok else "checksum mismatch", "bytes": len(data), "version": body.get("version")}).encode()
        self.send_response(202 if ok else 422); self.send_header("content-type","application/json"); self.end_headers(); self.wfile.write(out)
HTTPServer(("10.77.0.20", 8081), H).serve_forever()
