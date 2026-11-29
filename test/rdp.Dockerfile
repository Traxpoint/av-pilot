FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends xrdp xorgxrdp xterm x11-xserver-utils \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -s /bin/bash pilot \
 && echo 'pilot:secret123' | chpasswd \
 && sed -i 's/^;*security_layer=.*/security_layer=negotiate/' /etc/xrdp/xrdp.ini \
 && printf 'xsetroot -solid steelblue\nxterm -fa Monospace -fs 14 -geometry 90x25+60+60\n' > /home/pilot/.xsession \
 && chown pilot:pilot /home/pilot/.xsession
EXPOSE 3389
CMD ["sh", "-c", "rm -f /var/run/xrdp/xrdp-sesman.pid /var/run/xrdp/xrdp.pid 2>/dev/null; /usr/sbin/xrdp-sesman && exec /usr/sbin/xrdp -nodaemon"]
