# Gemeinsames Image für alle Protokoll-Testziele der automatisierten Tests
# (Build-Kontext ist test/, damit telnetd.py der manuellen E2E-Umgebung mitbenutzt wird).
# Jeder Dienst in docker-compose.yml startet daraus einen anderen Server.
# BASE_IMAGE lässt sich umstellen, falls Docker Hub drosselt, z. B. auf
# mcr.microsoft.com/mirror/docker/library/ubuntu:24.04
ARG BASE_IMAGE=ubuntu:24.04
FROM ${BASE_IMAGE}
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      openssh-server sudo python3 snmpd snmp \
      tigervnc-standalone-server tigervnc-tools xterm x11-xserver-utils \
      xrdp xorgxrdp dbus-x11 ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && (userdel -r ubuntu 2>/dev/null || true) \
 && useradd -m -s /bin/bash pilot && echo 'pilot:secret123' | chpasswd \
 && mkdir -p /run/sshd && ssh-keygen -A \
 && printf 'PasswordAuthentication yes\nKbdInteractiveAuthentication yes\nAllowTcpForwarding yes\n' > /etc/ssh/sshd_config.d/10-test.conf \
 && mkdir -p /root/.vnc && echo secret123 | tigervncpasswd -f > /root/.vnc/passwd && chmod 600 /root/.vnc/passwd \
 && sed -i 's/^;*security_layer=.*/security_layer=negotiate/' /etc/xrdp/xrdp.ini \
 && printf 'xsetroot -solid steelblue\nxterm -geometry 90x25+60+60\n' > /home/pilot/.xsession \
 && chown pilot:pilot /home/pilot/.xsession \
 && mkdir -p /srv/www && echo 'AVTEST-WEB-OK' > /srv/www/index.html
COPY telnetd.py /usr/local/bin/telnetd.py
COPY targets/entrypoint.sh /usr/local/bin/entrypoint.sh
ENTRYPOINT ["/bin/sh", "/usr/local/bin/entrypoint.sh"]
