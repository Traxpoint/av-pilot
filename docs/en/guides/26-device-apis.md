# 26 · Device APIs in Multi-Exec

Besides SSH, many AV devices have their own vendor control interface. Multi-Exec sends messages to
these APIs and shows the replies – for one device or up to 20 at once. The guide is also in the app:
**F1** → **Guides** → *Device APIs in Multi-Exec*. Admins only.

| API type | Devices | Connection | Default |
|----------|---------|-----------|---------|
| **Lightware LW3** | Lightware matrices, UBEX, Taurus … | TCP, lines with CR LF, signature per message | port 6107 |
| **SVSI N-Series** | AMX/Harman SVSI encoders and decoders | TCP, commands with CR, one connection only | port 50002 |
| **Crestron REST** | DM NVX and other CresNext devices | HTTPS, login via `/userlogin.html`, then `GET/POST /Device…` | port 443 |
| **HTTP/REST** | NMOS IS-04/IS-05 (Matrox ConvertIP, IPMX), other REST devices | HTTP(S), optional Basic Auth | port 80 |
| **TCP text** | devices with a simple text interface | TCP, lines with CR LF | port by hand |

AV Pilot derives the type from the detected platform (discovery or inventory). Crestron control
processors and projectors with an AMX beacon get no API; other devices can be set up by hand.

## Send messages and see the replies

![Device APIs in Multi-Exec](../../bilder/63-geraete-api-en.png)

1. Switch **SSH connections | Device APIs** above the device list.
2. **All devices** also lists devices without a detected API, to set one up by hand.
3. API type, TLS and port per device. The dot shows the last reachability check.
4. Wrench: set up the API (see below).
5. Message syntax of the selected devices. One message per line; library macros load and save as with
   SSH, `{host}`, `{port}`, `{username}` and your own placeholders `{NAME}` are replaced.
6. Result per device: every message sent (→) with the device's reply. Errors are shown in red with a
   hint what to do on the device and a button to set it up.

Examples:

```text
# Lightware LW3 (AV Pilot adds the signature)
GET /.ProductName
CALL /MEDIA/VIDEO/XP:switch(I1:O1)

# SVSI
getStatus
set:12

# Crestron REST
GET /Device/DeviceInfo
# POST with the subtree to change (paths as in the Crestron REST documentation)
POST /Device {"Device":{ … }}

# NMOS
GET /x-nmos/node/v1.3/self
```

HTTP targets use `METHOD /path [body]`; without a method `GET` is sent. A JSON body gets
`Content-Type: application/json`. With Crestron, AV Pilot logs in once, sends all messages in the same
session and logs out again.

## Set up the API

![Set up device API](../../bilder/64-geraete-api-einrichten-en.png)

1. **API type**: automatic (from the platform), a fixed type or **Off**. Empty port = default; HTTPS
   applies to Crestron REST and HTTP.
2. **User and password** of the device. The password is stored encrypted with the device secrets (like
   the login password in the device view); empty = unchanged.
3. **Device configuration**: what the vendor documentation says must be set on the device (see the
   table below), plus the message syntax.
4. **Set up on device** (Crestron only): AV Pilot logs in to the console over an SSH connection to the
   same address, switches authentication on with `AUTH ON` and creates the user above as administrator
   (same steps as Crestron's “Enable Authentication” example script). The app asks for explicit
   confirmation first. Optionally the device restarts afterwards (`REBOOT`) so the change applies. If
   authentication was already on, AV Pilot changes nothing.
5. **Test connection**: a harmless read request (`GET /.ProductName`, `getStatus`,
   `GET /Device/DeviceInfo`, `GET /`) with its reply.
6. **Set up automatically**: AV Pilot looks for the open port (Crestron 443, then 80; HTTP 443, 80,
   8080), stores type, port and TLS plus the credentials entered and tests the connection. **Nothing is
   changed on the device.** If only an unencrypted port is open and credentials would be sent, the app
   asks first: user name and password would then cross the network in plain text. Without confirmation
   nothing is stored and nothing is sent.

## What must be set on the device

| API type | Setting on the device | Typical message when missing |
|----------|----------------------|------------------------------|
| Lightware LW3 | on by default. If “Cleartext Login” is on in the Lightware Device Controller (Settings → Security), the device only answers after a login – switch it off for the API | “login required” |
| SVSI | on by default. Only **one** connection at a time: disconnect a permanently connected control system (NetLinx, N-Able). Switch “Secure ports only” off in the web interface | “port busy” |
| Crestron REST | authentication on and a user present (web interface → Settings → Security / Users, or **Set up on device**) | “authentication off”, “login refused” |
| HTTP/REST | REST/NMOS interface enabled in the web interface; credentials if required | “HTTP 401” |
| TCP text | enable the control port as the vendor documentation describes | “port refused” |

## Security and logging

- Only admins see the switch and may send messages.
- Every send, settings change and setup (in the app and on the device) is in the audit log
  (`devapi.exec`, `devapi.settings`, `devapi.setup`, `devapi.device_setup`).
- **Certificates (HTTPS):** AV devices almost always use self-signed certificates. AV Pilot remembers
  the certificate on first contact (as with SSH keys and RDP) and shows its fingerprint in the “Set up
  device API” dialog. If a peer later presents a different certificate, the app stops with “certificate
  has changed” **before** user name and password are sent. If the certificate was renewed on the device
  (firmware update, factory reset), choose **Discard remembered certificate** in the dialog; the next
  contact remembers the new one (audit log `devapi.cert.forget`). The first contact itself is not
  protected, so set devices up in a trusted network.
- Replies are read up to 64 KiB; a Crestron session is logged out even after an aborted run.
- Demo devices (demo scenarios) answer with simulated replies; setup on the device changes nothing there.
- The replies follow the vendor documentation and were tested with simulators; real devices and firmware
  versions may differ.
