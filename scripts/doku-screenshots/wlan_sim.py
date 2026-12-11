# Simulator für die Suche über LAN und WLAN (nur zum Testen, siehe README,
# Abschnitt „LAN und WLAN“). Wird je Netz-Namespace einmal gestartet:
#   python3 wlan_sim.py <ip> <name> [<ip> <name> …]
# Jede Adresse bekommt einen SSH-artigen Dienst (Banner auf TCP 22), einen
# NDI-Port (TCP 5960) und antwortet auf mDNS-Anfragen (Legacy-Unicast an den
# Absender) mit _ndi._tcp.local. Die WLAN-Verzögerung entsteht nicht hier,
# sondern per `tc qdisc … netem delay` auf der Schnittstelle (siehe README).
import socket, struct, sys, threading


def tcp_server(ip, port, banner):
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind((ip, port))
    s.listen(16)
    while True:
        c, _ = s.accept()
        try:
            if banner:
                c.sendall(banner)
        finally:
            c.close()


def name(n):
    out = b''
    for part in n.rstrip('.').split('.'):
        out += bytes([len(part)]) + part.encode()
    return out + b'\0'


def rr(n, typ, rdata, ttl=120):
    return name(n) + struct.pack('>HHIH', typ, 1, ttl, len(rdata)) + rdata


def mdns_answer(qid, ip, inst, host):
    svc = '_ndi._tcp.local'
    full = f'{inst}.{svc}'
    ans = [
        rr(svc, 12, name(full)),
        rr(full, 33, struct.pack('>HHH', 0, 0, 5960) + name(host)),
        rr(full, 16, b'\x0bmodel=NDI-X'),
        rr(host, 1, socket.inet_aton(ip)),
    ]
    return struct.pack('>HHHHHH', qid, 0x8400, 0, len(ans), 0, 0) + b''.join(ans)


def mdns(hosts):
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(('0.0.0.0', 5353))
    for ip, _ in hosts:
        mreq = socket.inet_aton('224.0.0.251') + socket.inet_aton(ip)
        try:
            s.setsockopt(socket.IPPROTO_IP, socket.IP_ADD_MEMBERSHIP, mreq)
        except OSError:
            pass
    senders = {}
    for ip, _ in hosts:
        x = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        x.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        x.bind((ip, 5353))
        senders[ip] = x
    while True:
        d, a = s.recvfrom(9000)
        if len(d) < 12 or d[2] & 0x80:
            continue
        if b'_ndi' not in d:
            continue
        qid = struct.unpack('>H', d[:2])[0]
        for ip, label in hosts:
            host = label.lower().replace(' ', '-') + '.local'
            senders[ip].sendto(mdns_answer(qid, ip, label, host), a)


def main():
    args = sys.argv[1:]
    hosts = list(zip(args[0::2], args[1::2]))
    for ip, label in hosts:
        banner = f'SSH-2.0-OpenSSH_9.2 {label}\r\n'.encode()
        threading.Thread(target=tcp_server, args=(ip, 22, banner), daemon=True).start()
        threading.Thread(target=tcp_server, args=(ip, 5960, b''), daemon=True).start()
    mdns(hosts)


if __name__ == '__main__':
    main()
