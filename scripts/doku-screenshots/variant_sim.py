#!/usr/bin/env python3
"""Simulator für Versionen/Varianten der AV-Standards (v1.81) im Netz 10.82.0.0/24
(Namespace vnode, Schnittstelle vh2):

  .2  NDI-Kamera:     mDNS _ndi._tcp „CAM-7 (NDI HX3)“, TCP 5960/5961, NDI Discovery Server TCP 5959
  .3  NDI-Bridge-PC:  mDNS _ndi._tcp „BRIDGE-PC (Remote 1)“, TCP 5960, NDI Bridge TCP 5990
  .4  Dante-Gerät:    mDNS _netaudio-arc._udp (TXT router_vers, router_info=Brooklyn_II) und
                      SAP-Ankündigung eines AES67-Streams (AES67-Modus)
  .5  NMOS-Node:      mDNS _nmos-node._tcp (TXT api_ver/api_proto), IS-04-Node-API auf HTTP 8080
                      (Versionen v1.2/v1.3, IS-05/IS-07-Controls, ST 2110-20/-30-Flows)
  .6  Art-Net-Node:   ArtPollReply mit Status2 = 15-Bit-Port-Adresse + sACN-Umschaltung (Art-Net 4)
  .7  PTP-Leader:     Announce/Sync in Domain 127 mit ST-2059-2-Intervallen

Nur zum Testen ohne Hardware; antwortet ausschließlich lesend und mit festen Werten.
"""
import socket
import struct
import threading
import time
from http.server import BaseHTTPRequestHandler, HTTPServer

NET = "10.82.0."


def thread(f, *a):
    threading.Thread(target=f, args=a, daemon=True).start()


def tx(local, port=0):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, socket.IPPROTO_UDP)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind((local, port))
    s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_IF, socket.inet_aton(local))
    s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_TTL, 4)
    return s


def tcp_listen(ip, port):
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind((ip, port))
    s.listen(16)
    while True:
        c, _ = s.accept()
        c.close()


# --- mDNS (Legacy-Unicast-Antworten an den Absender) ---------------------------------
def name(n):
    out = b""
    for part in n.rstrip(".").split("."):
        out += bytes([len(part)]) + part.encode()
    return out + b"\0"


def rr(n, typ, rdata, ttl=120):
    return name(n) + struct.pack(">HHIH", typ, 1, ttl, len(rdata)) + rdata


def txt(*kv):
    return b"".join(bytes([len(x)]) + x.encode() for x in kv)


# IP → (Diensttyp, Instanz, Port, TXT-Paare)
MDNS = {
    NET + "2": ("_ndi._tcp.local", "CAM-7 (NDI HX3)", 5961, ()),
    NET + "3": ("_ndi._tcp.local", "BRIDGE-PC (Remote 1)", 5961, ()),
    NET + "4": ("_netaudio-arc._udp.local", "Stagebox-16", 4440,
                ("arcp_vers=2.8.0", "router_vers=4.2.6.7", "router_info=Brooklyn_II", "mf=Audinate", "model=SB16")),
    NET + "5": ("_nmos-node._tcp.local", "gateway-5", 8080,
                ("api_ver=v1.0,v1.1,v1.2,v1.3", "api_proto=http", "api_auth=false", "pri=100")),
}


def mdns_answer(qid, ip):
    svc, inst, port, kv = MDNS[ip]
    full = f"{inst}.{svc}"
    host = "sim-" + ip.split(".")[-1] + ".local"
    ans = [
        rr(svc, 12, name(full)),
        rr(full, 33, struct.pack(">HHH", 0, 0, port) + name(host)),
        rr(full, 16, txt(*kv) if kv else b"\0"),
        rr(host, 1, socket.inet_aton(ip)),
    ]
    return struct.pack(">HHHHHH", qid, 0x8400, 0, len(ans), 0, 0) + b"".join(ans)


def mdns():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("0.0.0.0", 5353))
    for ip in MDNS:
        try:
            s.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP,
                         socket.inet_aton("224.0.0.251") + socket.inet_aton(ip))
        except OSError:
            pass
    senders = {}
    for ip in MDNS:
        x = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        x.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        x.bind((ip, 5353))
        senders[ip] = x
    while True:
        d, a = s.recvfrom(9000)
        if len(d) < 12 or d[2] & 0x80:
            continue
        qid = struct.unpack(">H", d[:2])[0]
        for ip, (svc, *_r) in MDNS.items():
            if svc.split(".")[0].encode() in d:
                senders[ip].sendto(mdns_answer(qid, ip), a)


# --- .4 Dante im AES67-Modus: SAP-Ankündigung ----------------------------------------
def sap():
    me = tx(NET + "4")
    sdp = (
        "v=0\r\no=- 1 1 IN IP4 10.82.0.4\r\ns=Stagebox-16 : 32\r\nc=IN IP4 239.69.0.1/32\r\nt=0 0\r\n"
        "m=audio 5004 RTP/AVP 97\r\na=rtpmap:97 L24/48000/8\r\n"
        "a=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-82-00-04:0\r\na=mediaclk:direct=0\r\n"
    ).encode()
    pkt = bytes([0x20, 0, 0x12, 0x34]) + socket.inet_aton(NET + "4") + b"application/sdp\0" + sdp
    while True:
        me.sendto(pkt, ("239.255.255.255", 9875))
        time.sleep(0.5)


# --- .5 NMOS-Node-API -------------------------------------------------------------------
NMOS = {
    "/x-nmos/": '["node/","connection/","events/"]',
    "/x-nmos/node/": '["v1.2/","v1.3/"]',
    "/x-nmos/node/v1.3/self/": '{"id":"n1","label":"gateway-5"}',
    "/x-nmos/node/v1.3/devices/": '[{"id":"d1","controls":[{"type":"urn:x-nmos:control:sr-ctrl/v1.0","href":"http://10.82.0.5:8080/x-nmos/connection/v1.0/"},{"type":"urn:x-nmos:control:sr-ctrl/v1.1","href":"http://10.82.0.5:8080/x-nmos/connection/v1.1/"},{"type":"urn:x-nmos:control:events/v1.0","href":"http://10.82.0.5:8080/x-nmos/events/v1.0/"}]}]',
    "/x-nmos/node/v1.3/flows/": '[{"id":"f1","format":"urn:x-nmos:format:video","media_type":"video/raw"},{"id":"f2","format":"urn:x-nmos:format:audio","media_type":"audio/L24"}]',
    "/x-nmos/node/v1.3/senders/": '[{"id":"s1","transport":"urn:x-nmos:transport:rtp.mcast"}]',
    "/x-nmos/node/v1.3/receivers/": "[]",
}


class Nmos(BaseHTTPRequestHandler):
    def do_GET(self):
        body = NMOS.get(self.path)
        if body is None:
            self.send_response(404)
            self.end_headers()
            return
        b = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def log_message(self, *a):
        pass


def nmos_http():
    HTTPServer((NET + "5", 8080), Nmos).serve_forever()


# --- .6 Art-Net 4 -----------------------------------------------------------------------
def artnet():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    s.bind(("", 6454))
    me = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    me.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    me.bind((NET + "6", 0))
    while True:
        d, a = s.recvfrom(1024)
        if d[:8] != b"Art-Net\0" or d[8:10] != b"\x00\x20":
            continue
        r = bytearray(239)
        r[:8] = b"Art-Net\0"
        r[8:10] = b"\x00\x21"
        r[10:14] = socket.inet_aton(NET + "6")
        r[14:16] = struct.pack("<H", 6454)
        r[26:26 + 11] = b"Node Art4 A"
        r[44:44 + 18] = b"DMX Gateway Art-Net"
        r[173] = 1
        r[174] = 0x80
        r[190] = 1
        r[201:207] = bytes([0x00, 0x06, 0xA6, 0x82, 0x00, 0x06])
        r[212] = 0x18  # Status2: 15-Bit-Port-Adresse + Art-Net/sACN umschaltbar
        me.sendto(bytes(r), (a[0], 6454))


# --- .7 PTP-Leader nach SMPTE ST 2059-2 ---------------------------------------------------
def ptp():
    me = tx(NET + "7", 320)
    ev = tx(NET + "7", 319)
    clock = bytes([0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x82, 0x00, 0x07])
    seq = 0
    while True:
        a = bytearray(64)
        a[0] = 0x0B
        a[1] = 0x12  # PTPv2.1
        a[2:4] = struct.pack(">H", 64)
        a[4] = 127
        a[20:28] = clock
        a[30:32] = struct.pack(">H", seq & 0xFFFF)
        a[33] = 0xFE  # logMessageInterval -2
        a[47], a[48], a[52] = 128, 6, 128
        a[53:61] = clock
        me.sendto(bytes(a), ("224.0.1.129", 320))
        s = bytearray(44)
        s[0] = 0x00
        s[1] = 0x12
        s[2:4] = struct.pack(">H", 44)
        s[4] = 127
        s[20:28] = clock
        s[33] = 0xFD  # logMessageInterval -3
        ev.sendto(bytes(s), ("224.0.1.129", 319))
        seq += 1
        time.sleep(0.25)


thread(tcp_listen, NET + "2", 5960)
thread(tcp_listen, NET + "2", 5961)
thread(tcp_listen, NET + "2", 5959)
thread(tcp_listen, NET + "3", 5960)
thread(tcp_listen, NET + "3", 5990)
for f in (mdns, sap, nmos_http, artnet, ptp):
    thread(f)
print("variant_sim läuft (10.82.0.2–.7)", flush=True)
while True:
    time.sleep(3600)
