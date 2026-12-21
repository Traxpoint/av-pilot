#!/usr/bin/env python3
"""Simulator für die weiteren AV-Standards (v1.78) im Netz 10.81.0.0/24 (Namespace xnode):

  .2  Projektor:   PJLink (TCP 4352, ohne Passwort; Suche UDP 4352), UPnP/SSDP (UDP 1900)
                   mit Gerätebeschreibung (HTTP 8080)
  .3  PTZ-Kamera:  VISCA over IP (UDP 52381), ONVIF WS-Discovery (UDP 3702)
  .4  Audio-Pult:  Ember+ (TCP 9000, S101-Keep-Alive), PTP-Grandmaster (Announce an UDP 320)
  .5  KNX-Router:  KNXnet/IP Search (UDP 3671, 224.0.23.12)
  .6  Tracking:    PosiStageNet-Info-Pakete (UDP 56565, 236.10.10.10)
  .7  SVSI-Gerät:  Discovery-Pakete (UDP 50019, 239.254.12.16) mit Statuszeilen

Nur zum Testen ohne Hardware; antwortet ausschließlich lesend und mit festen Werten.
"""
import socket
import struct
import threading
import time

NET = "10.81.0."


def mcast_rx(port, group, local):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, socket.IPPROTO_UDP)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("", port))
    mreq = socket.inet_aton(group) + socket.inet_aton(local)
    s.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP, mreq)
    return s


def tx(local, port=0):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, socket.IPPROTO_UDP)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind((local, port))
    s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_IF, socket.inet_aton(local))
    s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_TTL, 4)
    return s


def thread(f, *a):
    threading.Thread(target=f, args=a, daemon=True).start()


# --- .2 Projektor -----------------------------------------------------------------
def pjlink_tcp():
    srv = socket.socket()
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind((NET + "2", 4352))
    srv.listen(4)
    answers = {"%1NAME": "Beamer Saal", "%1INF1": "EPSON", "%1INF2": "EB-L1500U", "%1CLSS": "2"}
    while True:
        c, _ = srv.accept()
        c.settimeout(2)
        try:
            c.sendall(b"PJLINK 0\r")
            while True:
                q = c.recv(64).decode(errors="replace").strip()
                if not q:
                    break
                cmd = q[:6]
                c.sendall(("%s=%s\r" % (cmd, answers.get(cmd, "ERR1"))).encode())
        except OSError:
            pass
        c.close()


def pjlink_udp():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    s.bind(("", 4352))
    me = tx(NET + "2")
    while True:
        d, a = s.recvfrom(256)
        if d.startswith(b"%2SRCH"):
            me.sendto(b"%2ACKN=00:26:9e:12:34:56\r", a)


def ssdp():
    s = mcast_rx(1900, "239.255.255.250", NET + "2")
    me = tx(NET + "2")
    while True:
        d, a = s.recvfrom(2048)
        if d.startswith(b"M-SEARCH"):
            me.sendto(
                b"HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLOCATION: http://10.81.0.2:8080/desc.xml\r\n"
                b"SERVER: Linux/4.9 UPnP/1.0 Epson-Projector/1.0\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n"
                b"USN: uuid:epson-1::urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n",
                a,
            )


def upnp_http():
    body = (
        b'<?xml version="1.0"?><root xmlns="urn:schemas-upnp-org:device-1-0"><device>'
        b"<deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType><friendlyName>Beamer Saal</friendlyName>"
        b"<manufacturer>EPSON</manufacturer><modelName>EB-L1500U</modelName><serialNumber>X5ZK1234567</serialNumber>"
        b"</device></root>"
    )
    srv = socket.socket()
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind((NET + "2", 8080))
    srv.listen(4)
    while True:
        c, _ = srv.accept()
        try:
            c.recv(2048)
            c.sendall(b"HTTP/1.0 200 OK\r\nContent-Type: text/xml\r\nContent-Length: %d\r\n\r\n" % len(body) + body)
        except OSError:
            pass
        c.close()


# --- .3 PTZ-Kamera ------------------------------------------------------------------
def visca():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind((NET + "3", 52381))
    while True:
        d, a = s.recvfrom(64)
        if len(d) >= 13 and d[:2] == b"\x01\x10" and d[8:13] == b"\x81\x09\x00\x02\xff":
            payload = bytes([0x90, 0x50, 0x00, 0x01, 0x05, 0x19, 0x02, 0x00, 0x02, 0xFF])
            s.sendto(b"\x01\x11" + struct.pack(">H", len(payload)) + d[4:8] + payload, a)


def wsd():
    s = mcast_rx(3702, "239.255.255.250", NET + "3")
    me = tx(NET + "3")
    while True:
        d, a = s.recvfrom(4096)
        if b"Probe" in d and b"ProbeMatch" not in d:
            me.sendto(
                b'<?xml version="1.0"?><SOAP-ENV:Envelope><SOAP-ENV:Body><d:ProbeMatches><d:ProbeMatch>'
                b"<d:Types>dn:NetworkVideoTransmitter tds:Device</d:Types>"
                b"<d:Scopes>onvif://www.onvif.org/type/video_encoder onvif://www.onvif.org/type/ptz "
                b"onvif://www.onvif.org/hardware/SRG-X400 onvif://www.onvif.org/name/Kamera%20Buehne "
                b"onvif://www.onvif.org/mfr/Sony onvif://www.onvif.org/Profile/Streaming "
                b"onvif://www.onvif.org/Profile/T</d:Scopes>"
                b"<d:XAddrs>http://10.81.0.3/onvif/device_service</d:XAddrs>"
                b"</d:ProbeMatch></d:ProbeMatches></SOAP-ENV:Body></SOAP-ENV:Envelope>",
                a,
            )


# --- .4 Audio-Pult ------------------------------------------------------------------
def ember():
    srv = socket.socket()
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind((NET + "4", 9000))
    srv.listen(4)
    while True:
        c, _ = srv.accept()
        c.settimeout(2)
        try:
            d = c.recv(64)
            if d[:1] == b"\xfe":
                # Keep-Alive-Antwort (Kommando 0x02); CRC hier nicht geprüft
                c.sendall(b"\xfe\x00\x0e\x02\x01\x00\x00\xff")
        except OSError:
            pass
        c.close()


def ptp():
    me = tx(NET + "4", 320)
    clock = bytes([0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x81, 0x00, 0x04])
    seq = 0
    while True:
        b = bytearray(64)
        b[0] = 0x0B
        b[1] = 0x02
        b[2:4] = struct.pack(">H", 64)
        b[4] = 0
        b[20:28] = clock
        b[28:30] = struct.pack(">H", 1)
        b[30:32] = struct.pack(">H", seq & 0xFFFF)
        b[47] = 100
        b[48] = 6
        b[52] = 128
        b[53:61] = clock
        me.sendto(bytes(b), ("224.0.1.129", 320))
        seq += 1
        time.sleep(0.5)


# --- .5 KNX-Router ------------------------------------------------------------------
def knx():
    s = mcast_rx(3671, "224.0.23.12", NET + "5")
    me = tx(NET + "5")
    while True:
        d, a = s.recvfrom(256)
        if len(d) >= 14 and d[:4] == b"\x06\x10\x02\x01":
            ip = socket.inet_ntoa(d[8:12])
            port = struct.unpack(">H", d[12:14])[0]
            dst = a if ip == "0.0.0.0" or port == 0 else (ip, port)
            name = b"KNX IP Router Saal".ljust(30, b"\x00")
            dib = bytes([0x36, 0x01, 0x20, 0x00, 0x11, 0x05, 0x00, 0x00]) + bytes([0x00, 0xC5, 0x01, 0x02, 0x03, 0x04])
            dib += socket.inet_aton("224.0.23.12") + bytes([0x00, 0x24, 0x6D, 0x01, 0x02, 0x03]) + name
            fam = bytes([0x08, 0x02, 0x02, 0x01, 0x03, 0x01, 0x04, 0x01])
            body = bytes([0x08, 0x01]) + socket.inet_aton(NET + "5") + struct.pack(">H", 3671) + dib + fam
            me.sendto(b"\x06\x10\x02\x02" + struct.pack(">H", 6 + len(body)) + body, dst)


# --- .6 PosiStageNet ----------------------------------------------------------------
def chunk(cid, data, sub=False):
    return struct.pack("<I", cid | (len(data) << 16) | ((1 << 31) if sub else 0)) + data


def psn():
    me = tx(NET + "6")
    inner = chunk(0x0000, bytes(12)) + chunk(0x0001, b"Stage Tracker")
    pkt = chunk(0x6756, inner, True)
    while True:
        me.sendto(pkt, ("236.10.10.10", 56565))
        time.sleep(0.5)


# --- .7 SVSI-Discovery --------------------------------------------------------------
def svsi_disc():
    me = tx(NET + "7")
    pkt = b"SVSI_RXGEN2:N2312-1500000042\rNAME:Decoder Foyer\rMAC:00:19:0b:81:00:07\rSWVER:1.3.4\rIP:10.81.0.7\r"
    while True:
        me.sendto(pkt, ("239.254.12.16", 50019))
        time.sleep(0.5)


for f in (pjlink_tcp, pjlink_udp, ssdp, upnp_http, visca, wsd, ember, ptp, knx, psn, svsi_disc):
    thread(f)
print("more_sim läuft (10.81.0.2–.7)", flush=True)
while True:
    time.sleep(3600)
