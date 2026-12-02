#!/usr/bin/env python3
"""Kleiner UDP-Syslog-Empfänger für den SIEM-E2E-Test (Wazuh-ähnlich)."""
import socket
import sys

s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.bind(("0.0.0.0", 514))
print("syslog-udp: listening on 514", flush=True)
while True:
    data, addr = s.recvfrom(65535)
    with open("/tmp/siem.log", "a") as f:
        f.write(data.decode(errors="replace") + "\n")
