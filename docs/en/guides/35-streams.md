# 35 · Watch streams with VLC

In the **Devices & monitoring** window every device has the **Streams** tab. It lists the video and
audio streams of the device – from encoders, cameras, audio devices, media players. **Play with VLC**
opens a stream with one click in the [VLC media player](https://www.videolan.org/vlc/) on **your own
computer**, provided VLC can play it. The guide is also in the app: **F1** → **Guides** →
*Watch streams (VLC)*.

All signed-in users can view and play streams; only admins can add, search and remove them.
AV Pilot itself does not receive or transcode streams – the picture goes straight from the device to VLC.

## Where streams come from

| Source | How | Playable with VLC |
|---|---|---|
| **NMOS senders** (IS-04) | **Search on device**: the device's senders and SDP description (manifest_href) | audio (AES67/L16/L24), H.264/H.265, MPEG-TS yes; uncompressed video (ST 2110-20), JPEG XS, ancillary data (ST 2110-40) no |
| **ONVIF profiles** (cameras) | **Search on device**: RTSP addresses of all profiles, using the login from the **Access** tab | yes (H.264/H.265/MJPEG) |
| **SAP/SDP announcements** | Discovery listens to SAP; adding the device to the inventory stores the SDP descriptions | depends on the format, as for NMOS |
| **NDI sources** | names from mDNS detection | no – use *NDI Studio Monitor* from NDI Tools |
| **Manual** | an admin enters an address (rtsp, rtsps, rtmp, rtmps, srt, rtp, udp, http, https, mms) or SDP text | depends on the format |

User names and passwords are **never** stored in a stream address or passed to the computer (not
even from ONVIF); if the camera needs a login, VLC asks for it.

## Play streams

![Streams tab](../../bilder/94-streams-en.png)

1. Select the device → tab **Streams**. The number on the tab shows how many streams are listed.
2. Each row shows whether **VLC** can play the stream (*VLC*, *VLC partly*, *not with VLC*). AV Pilot
   checks this from the address or the formats in the SDP description.
3. **Play with VLC** hands the stream to the player helper on this computer, which starts VLC. The
   first time, the browser asks whether it may open “AV Pilot Player” – allow it (and tick “always
   allow” if you like).
4. Without the player helper: the file button opens the stream as an **.sdp** or **.m3u** file, which
   the system opens with the associated player (usually VLC). Next to it: copy the address or show
   the SDP description.
5. If VLC cannot play a stream, the reason is shown below its name (e.g. uncompressed ST 2110-20
   video, NDI).

**Search on device** (admins only) queries NMOS, ONVIF and the known NDI names and adds or updates
the streams found; manually entered streams stay unchanged. At most 32 streams per device.

> **Multicast** (SAP/SDP, AES67, ST 2110) only reaches the computer if it is in the senders' network
> or VLAN and the switches forward the multicast (IGMP) to it. RTSP/SRT/HTTP work over any connection
> to the device.

## Set up the player helper

For security reasons a browser may not start programs. The small **player helper** does that step:
it is installed once per computer, registers as the handler for `avpilot-play:` links and starts VLC
with the stream. If VLC is not installed, it offers to download it; without VLC it uses mpv or ffplay
if present.

![Player helper and adding a stream manually](../../bilder/95-streams-helfer-en.png)

1. The app detects the computer's system and offers the **matching helper** as a ZIP file.
2. The helpers for the **other systems** are listed next to it (e.g. to pass them on to colleagues).
3. Set up:
   - Unzip the file (double-click or “Extract all …”).
   - **Windows**: double-click `Install AV Pilot Player.cmd` (SmartScreen: “More info” → “Run
     anyway”). If VLC is missing, the helper installs it with `winget` on request, otherwise it opens
     the VideoLAN download page.
   - **macOS**: double-click `Install AV Pilot Player.command` (first time: right-click → “Open”).
     If VLC is missing, via Homebrew (`brew install --cask vlc`) or the download page.
   - **Linux**: run `install.sh` (right-click → “Run as program” or `sh install.sh`). If VLC is
     missing, via the package manager (apt, dnf, zypper, pacman) or Flatpak.
   - **No administrator rights** needed; the helper is set up for your own user only. To remove it:
     `Uninstall AV Pilot Player` or `sh install.sh --uninstall`.
4. **Add a stream manually** (admins): name and address or SDP text. The address is checked
   (allowed schemes, no spaces or control characters, no user name/password).

The helper only accepts stream addresses with the allowed schemes and SDP text and starts VLC with
fixed options – a manipulated page cannot use it to run other programs or VLC options. The Windows
and macOS helpers have not yet been tried on real computers.

## See also

- [Discovery with SNMP](04-discovery-snmp.md) – find SAP/SDP announcements
- [Add a device](03-add-device.md) – **Access** tab for the ONVIF login
