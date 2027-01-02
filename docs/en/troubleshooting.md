# Troubleshooting and browser compatibility

## Troubleshooting

| Problem | Cause and solution |
|---|---|
| Browser warns about the certificate | Expected with the self-signed certificate. Accept it once, provide your own via `TLS_CERT`/`TLS_KEY` or use the own certificate authority and distribute its root certificate ([guide 21](guides/21-certificate-authority.md)). |
| Garbled characters instead of the interface | `http://` on the HTTPS port with `HTTPS_REDIRECT=off`. Use `https://` or enable the redirect. |
| Page not reachable | Check the port mapping (`-p 8080:8080`), `WEB_ALLOW` and `WEB_LISTEN_ADDRS`. The container log (`docker logs av-pilot`) lists the bound addresses. |
| Devices cannot reach TFTP/SFTP | Is the server enabled? In bridge mode use `--network host` or set `PUBLIC_HOSTS` and publish the ports. For TFTP add the client IP to `TFTP_ALLOW`. |
| Stored passwords missing after a restart | The vault is locked. Enter your password at the next sign-in or in the unlock dialog. |
| Host key warning | The server presents a different key than on first connect. Only accept if the change is expected (e.g. reinstallation). |
| Admin password forgotten | Another admin can reset it. There is no recovery without an admin, so create at least two admins. |

## Browser compatibility

| Browser | Linux | Windows | macOS | Minimum version |
|---|---|---|---|---|
| Chrome / Chromium / Edge | yes | yes | yes | 90 |
| Firefox | yes | yes | yes | 88 |
| Safari | – | – | yes | 15 (full screen from 16.4, older with fallback) |

The interface only uses widely supported standards (ES2020, Flexbox/Grid, WebSocket, Canvas). If
the Clipboard API is unavailable (it requires HTTPS or `localhost`), a fallback dialog is shown.

## Migrating from SSH Pilot Web

With v1.30.0 the image, binary and repo names changed (`sshpilot-web` → `av-pilot`,
`Traxpoint/ssh-web-pilot` → `Traxpoint/av-pilot`; old GitHub links are redirected).
The data format in `/data` is unchanged, AV Pilot reads it directly.

- **Docker:** stop the old container and start AV Pilot with the **existing volume**,
  e.g. `docker run -d --name av-pilot -p 8080:8080 -v sshpilot-data:/data av-pilot:<version>`.
- **Align Controller:** because the image name is new, the controller may create AV Pilot as a new
  app with an empty volume. First export an (encrypted) archive under *Archive* in the old app,
  install AV Pilot, import the archive there and remove the old app.
- **Still accepted:** old exports and encrypted archives (`sshpilot-export`, `sshpilot-enc-v1`),
  the environment variable `SSHPILOT_TOKEN` (new: `AVPILOT_TOKEN`) and browser settings
  (taken over on first visit).
- **Changed:** SIEM messages carry the app name `av-pilot` (adjust SIEM filters if needed),
  new 2FA enrolments show up as "AV Pilot"; existing authenticator entries keep working.

---
[← Back to the manual](README.md)
