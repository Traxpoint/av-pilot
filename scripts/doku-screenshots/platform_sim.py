# Simulator für Codecs und Steuerungen (nur zum Testen, siehe README, Abschnitt
# „Codecs und Steuerungen“). Läuft in einem Netz-Namespace mit den Adressen 10.78.0.2–7:
#   .2 Crestron DM-NVX-E30 (Autodiscovery UDP 41794 + CIP TCP 41794)
#   .3 Crestron CP4 (Steuerprozessor)
#   .4 AMX SVSI-Encoder (getStatus auf TCP 50002)
#   .5 AMX SVSI-Decoder
#   .6 Lightware UBEX (LW3 auf TCP 6107, CPU-Temperatur schwankt)
#   .7 AMX NX-2200 (Beacon UDP 9131 alle 2 s + ICSP TCP 1319)
# Die Antwortformate folgen den Hersteller-Dokumentationen; echte Geräte können abweichen.
import random, socket, threading, time

CRESTRON = {
    '10.78.0.2': ('NVX-ENC-SAAL1', 'DM-NVX-E30 [v7.1.5023.00025 (Mar 03 2025), #4B0C1F2A] @E-00107f1a2b3c'),
    '10.78.0.3': ('CP4-SAAL1', 'CP4 Cntrl Eng [v2.8000.00028 (Jan 10 2025), #00420001] @E-00107f4d5e6f'),
}
SVSI = {
    '10.78.0.4': 'SVSI_TXGEN2:N2312-000123\rNAME:Kamera Saal 1\rMAC:00:19:0B:80:12:34\rIP:10.78.0.4\rNM:255.255.255.0\rGW:10.78.0.1\rIPMODE:STATIC\rSWVER:12/01/2023\rrel:3.4.15\rSTREAM:12\rMODE:live\r',
    '10.78.0.5': 'SVSI_RXGEN2:N2322-000456\rNAME:Beamer Saal 1\rMAC:00:19:0B:80:56:78\rIP:10.78.0.5\rNM:255.255.255.0\rGW:10.78.0.1\rIPMODE:STATIC\rSWVER:12/01/2023\rrel:3.4.15\rSTREAM:12\rMODE:live\r',
}


def crestron_reply(host, data):
    b = bytearray(266)
    b[0] = 0x15
    b[10:10 + len(host)] = host.encode()
    return bytes(b) + data.encode() + b'\0'


def crestron_unicast(ip, host, data):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind((ip, 41794))
    while True:
        d, a = s.recvfrom(2048)
        if d[:1] == b'\x14':
            s.sendto(crestron_reply(host, data), a)


def crestron_broadcast():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
    s.bind(('0.0.0.0', 41794))
    senders = {}
    for ip in CRESTRON:
        x = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        x.bind((ip, 0))
        senders[ip] = x
    while True:
        d, a = s.recvfrom(2048)
        if d[:1] == b'\x14':
            for ip, (host, data) in CRESTRON.items():
                senders[ip].sendto(crestron_reply(host, data), a)


def tcp_server(ip, port, handler):
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind((ip, port))
    s.listen(16)
    while True:
        c, _ = s.accept()
        threading.Thread(target=handler, args=(c,), daemon=True).start()


def just_close(c):
    time.sleep(0.2)
    c.close()


def svsi_handler(ip):
    def h(c):
        c.settimeout(3)
        try:
            if b'getStatus' in c.recv(256):
                c.sendall(SVSI[ip].encode())
        except OSError:
            pass
        c.close()
    return h


def lw3_handler(c):
    c.settimeout(3)
    try:
        req = c.recv(1024).decode(errors='replace')
        temp = 44 + random.randint(0, 6)
        props = {
            '/.ProductName': 'UBEX-PRO20-HDMI-F110',
            '/.FirmwareVersion': '1.6.0b2',
            '/.SerialNumber': '8A012345',
            '/MANAGEMENT/STATUS.CpuTemperature': f'{temp} C; 0;75; 0;7',
        }
        out = []
        for line in req.splitlines():
            if line.startswith('GET '):
                p = line[4:].strip()
                out.append(f'pr {p}={props[p]}' if p in props else f'pE {p} %E001:Syntax error')
        c.sendall(('\r\n'.join(out) + '\r\n').encode())
    except OSError:
        pass
    c.close()


def amx_beacon():
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(('10.78.0.7', 0))
    s.setsockopt(socket.IPPROTO_IP, socket.IP_MULTICAST_IF, socket.inet_aton('10.78.0.7'))
    b = b'AMXB<-UUID=00609f112233><-SDKClass=Master><-Make=AMX><-Model=NX-2200><-Revision=1.6.193><-Config-Name=Saal-Master><-Config-URL=http://10.78.0.7/>\r'
    while True:
        s.sendto(b, ('239.255.250.250', 9131))
        time.sleep(2)


threads = [threading.Thread(target=crestron_broadcast)]
for ip, (host, data) in CRESTRON.items():
    threads.append(threading.Thread(target=crestron_unicast, args=(ip, host, data)))
    threads.append(threading.Thread(target=tcp_server, args=(ip, 41794, just_close)))
    threads.append(threading.Thread(target=tcp_server, args=(ip, 443, just_close)))
for ip in SVSI:
    threads.append(threading.Thread(target=tcp_server, args=(ip, 50002, svsi_handler(ip))))
threads.append(threading.Thread(target=tcp_server, args=('10.78.0.6', 6107, lw3_handler)))
threads.append(threading.Thread(target=tcp_server, args=('10.78.0.6', 80, just_close)))
threads.append(threading.Thread(target=tcp_server, args=('10.78.0.7', 1319, just_close)))
threads.append(threading.Thread(target=amx_beacon))
for t in threads:
    t.daemon = True
    t.start()
while True:
    time.sleep(3600)
