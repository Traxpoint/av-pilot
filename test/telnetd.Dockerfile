FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends telnetd telnet dropbear openssh-client python3 && rm -rf /var/lib/apt/lists/* \
 && useradd -m -s /bin/bash pilot && echo 'pilot:secret123' | chpasswd \
 && mkdir -p /run/sshd && ssh-keygen -A
COPY telnetd.py /telnetd.py
EXPOSE 23 22
CMD ["sh", "-c", "python3 /telnetd.py & exec /usr/sbin/dropbear -R -F -E -w -g -p 22"]
