# Simuliertes Gerät für eigene AV-Standards (e_custom.js): TCP 7000 mit Banner,
# HTTP 8081 mit /api/info ("VideoWall X"). Lauscht auf 127.0.0.10 (Loopback, kein Root nötig).
import socketserver, threading, http.server
class Banner(socketserver.BaseRequestHandler):
    def handle(self):
        self.request.sendall(b"VWX-OS 2.1 videowall-x control ready\r\n")
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = b'{"product":"VideoWall X","fw":"2.1"}' if self.path=="/api/info" else b"hello"
        self.send_response(200); self.send_header("Server","vwx-httpd"); self.send_header("Content-Length",str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self,*a): pass
socketserver.ThreadingTCPServer.allow_reuse_address=True
a=socketserver.ThreadingTCPServer(("127.0.0.10",7000),Banner)
b=http.server.ThreadingHTTPServer(("127.0.0.10",8081),H)
threading.Thread(target=a.serve_forever,daemon=True).start()
b.serve_forever()
