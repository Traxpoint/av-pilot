# 15 · Secure access: networks, HTTPS, certificate

WEB_ALLOW, WEB_LISTEN_ADDRS, TRUSTED_PROXIES, PORT, TLS_MODE, own certificate and port forwarding.

This guide is also built into the app: **F1** → tab **Guides**.

## Who may reach the web interface?

![Who may reach the web interface?](../../../static/help/en/net-vars.png)

1. `WEB_ALLOW`: only these networks or addresses may open the interface, e.g. `192.168.10.0/24,10.0.0.5`. Empty = all. With active-active, add the partner's IP. Careful: if your own PC is not in the list, you lock yourself out; then correct the value in the app management.
2. `WEB_LISTEN_ADDRS`: offer the interface only on these IP addresses of the controller, e.g. only in the management LAN `192.168.10.20`. `0.0.0.0` = all interfaces; addresses that do not exist are skipped. Only works if the app sees the controller's interfaces directly (host network).
3. `TRUSTED_PROXIES`: only needed behind a reverse proxy: its IP address(es), e.g. `172.17.0.1`. Then the real client IP from `X-Forwarded-For` is used for `WEB_ALLOW`, the login throttle and the audit log.

## HTTPS, port and own certificate

![HTTPS, port and own certificate](../../../static/help/en/tls-vars.png)

1. `PORT`: port of the interface, default `8080`. If you change it, also adjust the app's port mapping and the partner's `PEER_URL`.
2. `TLS_MODE`: `https` (default, HTTPS only), `both` (HTTP on `PORT` and HTTPS on `TLS_PORT`) or `off` (HTTP only, only sensible behind a reverse proxy with TLS).
3. `TLS_PORT`: HTTPS port in mode `both`, default `8443`.
4. `HTTPS_REDIRECT`: `on` redirects `http://` requests on the HTTPS port to `https://`, `off` turns that off.
5. `TLS_CERT` / `TLS_KEY`: paths to your own certificate and private key (PEM) **inside the container**, e.g. `/data/tls/avpilot.crt` and `/data/tls/avpilot.key`. The files must be on a mounted volume. Empty = self-signed certificate (browser warning on first visit).

## Port forwarding (SSH tunnels)

![Port forwarding (SSH tunnels)](../../../static/help/en/fwd-vars.png)

1. `FORWARD_PUBLIC`: who may bind forwards to network addresses (not only to 127.0.0.1)? `admin` (default), `all` or `off`.
2. `FORWARD_ALLOW`: source addresses such a forward accepts, as a CIDR list, e.g. `192.168.10.0/24`. Empty = all private networks.

---
[← Back to the manual](../README.md)
