#!/bin/sh
# Simulierte AV-Netze für die Simulator-Tests (braucht root, iproute2, python3).
#   sudo test/simulators/sim-net.sh up     – Namespaces anlegen und Simulatoren starten
#   sudo test/simulators/sim-net.sh down   – alles wieder entfernen
# Netz 10.77.0.0/24 (Schnittstelle vh0): Lichtsteuerung – Art-Net-Node .2, sACN-Pult .3 (light_sim.py)
# Netz 10.78.0.0/24 (Bridge br-sim):     Crestron NVX .2, CP4 .3, SVSI-Encoder .4, -Decoder .5,
#                                         Lightware UBEX .6, AMX NX-2200 .7 (platform_sim.py),
#                                         Matrox-MAC .8 mit HTTP-Server
# Netz 10.80.0.0/24 (veth lansim0, LAN):  Encoder .2, Decoder .3 (wlan_sim.py: SSH-Banner, NDI, mDNS)
# Netz 10.79.0.0/24 (veth wlan9, WLAN):    Kamera .2, Tablet .3, Decoder .4 (wlan_sim.py)
#                                         – „wlan9“ gilt per Name als WLAN, lansim0 per NETIF_KINDS als LAN
# Netz 10.81.0.0/24 (veth xh0):          weitere Standards (more_sim.py): PJLink/UPnP-Projektor .2,
#                                         VISCA/ONVIF-Kamera .3, Ember+/PTP .4, KNX .5, PSN .6, SVSI-Discovery .7
# Netz 10.82.0.0/24 (veth vh2):          Versionen/Varianten (variant_sim.py): NDI-Kamera HX3 .2, NDI-Bridge .3,
#                                         Dante mit AES67 .4, NMOS-Node .5, Art-Net-4-Node .6, PTP ST 2059-2 .7
# 127.0.0.10 (Loopback, ohne Namespace):  Gerät mit eigenem Protokoll (custom_sim.py)
set -eu
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
SIM="$ROOT/scripts/doku-screenshots"
RUN=${AVTEST_SIM_RUN:-/tmp/avtest-sim}

up() {
  mkdir -p "$RUN"
  # Licht
  ip netns add lnode
  ip link add vh0 type veth peer name vn0
  ip link set vn0 netns lnode
  ip addr add 10.77.0.1/24 dev vh0
  ip link set vh0 up
  ip netns exec lnode sh -c 'ip link set lo up; ip addr add 10.77.0.2/24 dev vn0; ip addr add 10.77.0.3/24 dev vn0; ip link set vn0 up; ip route add 224.0.0.0/4 dev vn0'
  ip netns exec lnode python3 "$SIM/light_sim.py" >"$RUN/light.log" 2>&1 &
  echo $! >"$RUN/light.pid"
  # Codecs und Steuerungen
  ip link add br-sim type bridge
  ip link set br-sim up
  ip addr add 10.78.0.1/24 dev br-sim
  ip netns add pnode
  ip link add ph0 type veth peer name pn0
  ip link set pn0 netns pnode
  ip link set ph0 master br-sim
  ip link set ph0 up
  ip netns exec pnode sh -c 'ip link set lo up; for i in 2 3 4 5 6 7; do ip addr add 10.78.0.$i/24 brd 10.78.0.255 dev pn0; done; ip link set pn0 up; ip route add 224.0.0.0/4 dev pn0'
  ip netns add mnode
  ip link add mh0 type veth peer name mn0
  ip link set mn0 netns mnode
  ip link set mh0 master br-sim
  ip link set mh0 up
  ip netns exec mnode sh -c 'ip link set lo up; ip link set mn0 address 00:20:fc:12:34:56; ip addr add 10.78.0.8/24 dev mn0; ip link set mn0 up'
  ip netns exec pnode python3 "$SIM/platform_sim.py" >"$RUN/platform.log" 2>&1 &
  echo $! >"$RUN/platform.pid"
  ip netns exec mnode python3 -m http.server --bind 10.78.0.8 80 >"$RUN/matrox.log" 2>&1 &
  echo $! >"$RUN/matrox.pid"
  # LAN und WLAN (anderes LAN-Netz als in der Doku-Anleitung, damit es nicht mit br-sim kollidiert)
  ip netns add simlan
  ip netns add simwlan
  ip link add lansim0 type veth peer name lanpeer
  ip link set lanpeer netns simlan
  ip link add wlan9 type veth peer name wlanpeer
  ip link set wlanpeer netns simwlan
  ip addr add 10.80.0.1/24 dev lansim0
  ip link set lansim0 up
  ip addr add 10.79.0.1/24 dev wlan9
  ip link set wlan9 up
  ip netns exec simlan sh -c 'ip link set lo up; ip link set lanpeer up; for i in 2 3; do ip addr add 10.80.0.$i/24 dev lanpeer; done; ip route add default dev lanpeer'
  ip netns exec simwlan sh -c 'ip link set lo up; ip link set wlanpeer up; for i in 2 3 4; do ip addr add 10.79.0.$i/24 dev wlanpeer; done; ip route add default dev wlanpeer'
  ip netns exec simlan python3 "$SIM/wlan_sim.py" 10.80.0.2 "Encoder Saal" 10.80.0.3 "Decoder Saal" >"$RUN/lan.log" 2>&1 &
  echo $! >"$RUN/lan.pid"
  ip netns exec simwlan python3 "$SIM/wlan_sim.py" 10.79.0.2 "Kamera WLAN" 10.79.0.3 "Tablet Regie" 10.79.0.4 "Decoder Foyer" >"$RUN/wlan.log" 2>&1 &
  echo $! >"$RUN/wlan.pid"
  # Funk-Latenz nachbilden, wo das Kernelmodul sch_netem vorhanden ist (sonst ohne)
  tc qdisc add dev wlan9 root netem delay 150ms 2>/dev/null || echo "Hinweis: netem fehlt, WLAN ohne künstliche Latenz"
  # Weitere Standards (PJLink, UPnP, VISCA, ONVIF, Ember+, PTP, KNX, PSN, SVSI-Discovery)
  ip netns add xnode
  ip link add xh0 type veth peer name xn0
  ip link set xn0 netns xnode
  ip addr add 10.81.0.1/24 dev xh0
  ip link set xh0 up
  ip netns exec xnode sh -c 'ip link set lo up; for i in 2 3 4 5 6 7; do ip addr add 10.81.0.$i/24 brd 10.81.0.255 dev xn0; done; ip link set xn0 up; ip route add 224.0.0.0/4 dev xn0'
  ip netns exec xnode python3 "$SIM/more_sim.py" >"$RUN/more.log" 2>&1 &
  echo $! >"$RUN/more.pid"
  # Versionen/Varianten (NDI, Dante/AES67, NMOS, Art-Net 4, PTP-Profil)
  ip netns add vnode
  ip link add vh2 type veth peer name vn2
  ip link set vn2 netns vnode
  ip addr add 10.82.0.1/24 dev vh2
  ip link set vh2 up
  ip netns exec vnode sh -c 'ip link set lo up; for i in 2 3 4 5 6 7; do ip addr add 10.82.0.$i/24 brd 10.82.0.255 dev vn2; done; ip link set vn2 up; ip route add 224.0.0.0/4 dev vn2'
  ip netns exec vnode python3 "$SIM/variant_sim.py" >"$RUN/variant.log" 2>&1 &
  echo $! >"$RUN/variant.pid"
  # Eigenes Protokoll (Loopback)
  python3 "$SIM/custom_sim.py" >"$RUN/custom.log" 2>&1 &
  echo $! >"$RUN/custom.pid"
  sleep 1
  echo "Simulatoren laufen (Logs in $RUN)"
}

down() {
  for p in "$RUN"/*.pid; do
    [ -f "$p" ] && kill "$(cat "$p")" 2>/dev/null || true
    rm -f "$p"
  done
  ip netns del lnode 2>/dev/null || true
  ip netns del pnode 2>/dev/null || true
  ip netns del mnode 2>/dev/null || true
  ip netns del simlan 2>/dev/null || true
  ip netns del simwlan 2>/dev/null || true
  ip netns del xnode 2>/dev/null || true
  ip netns del vnode 2>/dev/null || true
  ip link del vh2 2>/dev/null || true
  ip link del xh0 2>/dev/null || true
  ip link del lansim0 2>/dev/null || true
  ip link del wlan9 2>/dev/null || true
  ip link del vh0 2>/dev/null || true
  ip link del ph0 2>/dev/null || true
  ip link del mh0 2>/dev/null || true
  ip link del br-sim 2>/dev/null || true
  echo "Simulatoren entfernt"
}

case "${1:-}" in
  up) down >/dev/null 2>&1 || true; up ;;
  down) down ;;
  *) echo "Aufruf: $0 up|down" >&2; exit 2 ;;
esac
