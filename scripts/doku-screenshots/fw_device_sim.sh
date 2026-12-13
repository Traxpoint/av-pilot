#!/bin/sh
# Simuliertes WLAN-Gerät für die Firmware-Installation (nur zum Testen, root nötig):
# Netz-Namespace „fwdev“ hinter der Schnittstelle wlan9 (10.77.0.1 ↔ 10.77.0.20) mit
# sshd (Benutzer fwtest / Geraet-2026), BusyBox-TFTP, curl, Skript firmware-update und
# einer simulierten Hersteller-API (fw_api_sim.py, Port 8081).
# App danach mit NETIF_KINDS=wlan9=wireless starten (veth zählt sonst als virtuell).
# Pakete: openssh-server busybox curl iproute2
set -e
DIR=$(cd "$(dirname "$0")" && pwd)
ip netns add fwdev 2>/dev/null || true
ip link add wlan9 type veth peer name eth0dev 2>/dev/null && ip link set eth0dev netns fwdev || true
ip addr add 10.77.0.1/24 dev wlan9 2>/dev/null || true
ip link set wlan9 up
ip netns exec fwdev ip addr add 10.77.0.20/24 dev eth0dev 2>/dev/null || true
ip netns exec fwdev ip link set eth0dev up
ip netns exec fwdev ip link set lo up
id fwtest >/dev/null 2>&1 || useradd -m -s /bin/sh fwtest
echo 'fwtest:Geraet-2026' | chpasswd
printf '#!/bin/sh\necho "Prüfe $1 ..."; ls -l "$1"; echo "Schreibe Flash ..."; sleep 2; echo "Update OK"\n' > /usr/local/bin/firmware-update
chmod +x /usr/local/bin/firmware-update
mkdir -p /run/sshd; ssh-keygen -A >/dev/null
printf 'Port 22\nListenAddress 10.77.0.20\nPasswordAuthentication yes\nUsePAM yes\nPidFile /tmp/sshd_fwdev.pid\n' > /tmp/sshd_fwdev.conf
ip netns exec fwdev /usr/sbin/sshd -f /tmp/sshd_fwdev.conf
ip netns exec fwdev nohup python3 -I "$DIR/fw_api_sim.py" >/tmp/fw_api_sim.log 2>&1 &
echo "Gerät 10.77.0.20 bereit (SSH fwtest/Geraet-2026, API :8081) hinter wlan9 (10.77.0.1)"
