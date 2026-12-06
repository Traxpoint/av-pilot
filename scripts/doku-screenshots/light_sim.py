# Simulator für die Discovery-Bilder: Art-Net-Node + sACN-Quelle (nur zum Testen, siehe README).
import socket, struct, threading, time
def artnode():
    s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
    s.setsockopt(socket.SOL_SOCKET,socket.SO_BROADCAST,1); s.bind(('0.0.0.0',6454))
    while True:
        d,a=s.recvfrom(2048)
        if d[:8]==b'Art-Net\0' and d[8:10]==b'\x00\x20':
            r=bytearray(239); r[:8]=b'Art-Net\0'; r[8:10]=b'\x00\x21'; r[10:14]=bytes([10,77,0,2])
            r[14:16]=struct.pack('<H',6454); r[16:18]=b'\x01\x04'; r[18]=0; r[19]=0; r[23]=0xC2; r[24:26]=b'PL'
            r[26:26+12]=b'Truss-Node A'; ln=b'DMX-Node 4 Out (Buehne links)'; r[44:44+len(ln)]=ln
            rep=b'#0001 [0042] Power On Tests successful'; r[108:108+len(rep)]=rep
            r[173]=4
            for i in range(4): r[174+i]=0x80; r[182+i]=0x80; r[190+i]=i
            r[201:207]=bytes([0,6,0xa6,0x12,0x34,0x56]); r[212]=0x0e
            s.sendto(bytes(r),(a[0],6454))
def acn_root(vec):
    return b'\x00\x10\x00\x00ASC-E1.17\0\0\0'+b'\x72\x6e'+struct.pack('>I',vec)+bytes(range(16))
def name64(n): return n.encode().ljust(64,b'\0')
def sacn():
    s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.bind(('10.77.0.3',0))
    s.setsockopt(socket.IPPROTO_IP,socket.IP_MULTICAST_IF,socket.inet_aton('10.77.0.3'))
    seq=0; t=0
    while True:
        for u in (1,2,3,7):
            p=acn_root(4)+b'\x72\x58'+struct.pack('>I',2)+name64('Eos Ti Hauptpult')+bytes([100,0,0,seq&255,0])+struct.pack('>H',u)+b'\x72\x0b\x02\xa1\x00\x00\x00\x01\x02\x01\x00'+bytes(513)
            s.sendto(p,('239.255.%d.%d'%(u>>8,u&255),5568))
        if t%2==0:
            p=acn_root(8)+b'\x70\x00'+struct.pack('>I',2)+name64('Eos Ti Hauptpult')+b'\0\0\0\0'+b'\x70\x00'+struct.pack('>I',1)+b'\x00\x00'+b''.join(struct.pack('>H',u) for u in (1,2,3,7,20))
            s.sendto(p,('239.255.250.214',5568))
        seq+=1; t+=1; time.sleep(0.5)
threading.Thread(target=artnode,daemon=True).start(); sacn()
