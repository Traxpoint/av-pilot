FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      tigervnc-standalone-server tigervnc-common tigervnc-tools xterm x11-utils x11-xserver-utils fonts-liberation \
 && rm -rf /var/lib/apt/lists/* \
 && mkdir -p /root/.vnc \
 && echo secret123 | tigervncpasswd -f > /root/.vnc/passwd \
 && chmod 600 /root/.vnc/passwd
ENV HOME=/root
EXPOSE 5901
CMD ["sh", "-c", "\
  Xvnc :1 -geometry 1280x800 -depth 24 -SecurityTypes VncAuth \
        -PasswordFile /root/.vnc/passwd -AlwaysShared=1 & \
  sleep 2 && \
  DISPLAY=:1 xsetroot -solid steelblue && \
  DISPLAY=:1 xterm -fa Monospace -fs 14 -geometry 90x25+60+60 & \
  DISPLAY=:1 xclock & \
  wait"]
