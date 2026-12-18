#!/bin/sh
# Startet je nach ROLE genau einen Testserver im Vordergrund.
set -e
case "$ROLE" in
  ssh)
    exec /usr/sbin/sshd -D -e ;;
  sshca)
    # SSH-CA-Tests (PROTO-SSHCA): pilot darf sudo ohne Passwort, damit AV Pilot
    # TrustedUserCAKeys/HostCertificate einrichten kann; sshd mit PID-Datei für das Neuladen
    echo 'pilot ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/pilot && chmod 440 /etc/sudoers.d/pilot
    exec /usr/sbin/sshd -D -e ;;
  telnet)
    exec python3 /usr/local/bin/telnetd.py ;;
  web)
    exec python3 -m http.server 80 --directory /srv/www ;;
  vnc)
    export HOME=/root
    Xvnc :1 -geometry 1024x768 -depth 24 -SecurityTypes VncAuth \
         -PasswordFile /root/.vnc/passwd -AlwaysShared=1 &
    sleep 2
    DISPLAY=:1 xsetroot -solid steelblue || true
    DISPLAY=:1 xterm -geometry 80x24+40+40 &
    wait ;;
  rdp)
    rm -f /var/run/xrdp/*.pid 2>/dev/null || true
    /usr/sbin/xrdp-sesman
    exec /usr/sbin/xrdp --nodaemon ;;
  snmp)
    # Ein SNMP-Agent je Container: sysDescr/sysName/sysObjectID aus der Umgebung,
    # v2c-Community "public" (nur lesen) und v3-Benutzer avtest (SHA/AES, authPriv).
    mkdir -p /var/lib/snmp
    cat > /etc/snmp/snmpd.conf <<CONF
agentAddress udp:0.0.0.0:161
rocommunity public default
sysDescr ${SYS_DESCR:-Generic SNMP device}
sysName ${SYS_NAME:-snmp-device}
sysObjectID ${SYS_OBJECTID:-.1.3.6.1.4.1.8072.3.2.10}
sysLocation Testlabor
sysContact test@example.org
createUser avtest SHA "avtest-auth-2026" AES "avtest-priv-2026"
rouser avtest priv
CONF
    if [ "${SNMP_INTEROP:-}" = "1" ]; then
      # Benutzer für die Rust-Interop-Tests (snmp.rs/metrics.rs, cargo test … -- --ignored)
      cat >> /etc/snmp/snmpd.conf <<CONF
createUser u256 SHA-256 "authpass123" AES "privpass123"
createUser u512 SHA-512 "authpass123" AES "privpass123"
createUser umd5 MD5 "authpass123" DES "privpass123"
createUser usha SHA "authpass123" AES "privpass123"
createUser uauth SHA "authpass123"
rouser u256 priv
rouser u512 priv
rouser umd5 priv
rouser usha priv
rouser uauth auth
CONF
    fi
    exec /usr/sbin/snmpd -f -Lo -C -c /etc/snmp/snmpd.conf ;;
  *)
    echo "Unbekannte ROLE: $ROLE" >&2; exit 2 ;;
esac
