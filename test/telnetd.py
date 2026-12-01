#!/usr/bin/env python3
import socket, threading

HOST, PORT = "0.0.0.0", 23
USER, PASSWORD = "pilot", "secret123"

def handle(c, addr):
    try:
        c.sendall(b"Debian GNU/Linux bookworm\r\nlogin: ")
        user = b""
        while not user.endswith(b"\n"):
            d = c.recv(256)
            if not d: return
            user += d
        c.sendall(b"Password: ")
        pw = b""
        while not pw.endswith(b"\n"):
            d = c.recv(256)
            if not d: return
            pw += d
        if user.strip().decode().lower() != USER or pw.strip().decode() != PASSWORD:
            c.sendall(b"Login incorrect\r\n")
            c.close()
            return
        c.sendall(b"\r\nWelcome to the AV-Appliance CLI\r\npilot@cli:~$ ")
        buf = b""
        while True:
            d = c.recv(4096)
            if not d: return
            # Telnet-Zeilenende: CRLF, CR NUL oder nacktes CR -> LF normalisieren
            d = d.replace(b"\r\n", b"\n").replace(b"\r\x00", b"\n").replace(b"\r", b"\n")
            buf += d
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                cmd = line.strip().decode(errors="ignore")
                if cmd in ("exit", "quit", "logout"):
                    c.close(); return
                if cmd == "whoami":
                    c.sendall(b"pilot\r\npilot@cli:~$ ")
                elif cmd == "hostname":
                    c.sendall(b"av-embedded-01\r\npilot@cli:~$ ")
                elif cmd:
                    c.sendall(("sh: %s: command not found\r\npilot@cli:~$ " % cmd).encode())
                else:
                    c.sendall(b"pilot@cli:~$ ")
    except OSError:
        pass
    finally:
        c.close()

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind((HOST, PORT))
s.listen(8)
print("telnetd.py: listening on", PORT, flush=True)
while True:
    c, a = s.accept()
    threading.Thread(target=handle, args=(c, a), daemon=True).start()
