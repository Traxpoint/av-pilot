#!/bin/sh
# AV Pilot Player-Helfer (Linux und macOS) – öffnet Streams aus AV Pilot in VLC.
#
# Der Browser ruft dieses Skript über Adressen der Form avpilot-play:<Daten> auf
# (registriert von "Install AV Pilot Player"). <Daten> ist Base64url von
#   AVP1 \n url|sdp \n <Name> \n <Stream-Adresse bzw. SDP-Text>
# Abgespielt wird nur, was hier geprüft ist: Adressen mit rtsp, rtsps, rtmp, rtmps,
# srt, rtp, udp, http, https, mms (ohne Leerzeichen, ohne Optionen) oder ein
# SDP-Text, der mit "v=0" beginnt. Andere Programme werden nie gestartet.
#
# Player: VLC, wenn installiert (auch Flatpak/Snap, unter macOS VLC.app);
# sonst mpv oder ffplay; ohne Player bietet der Helfer VLC zum Herunterladen an.
#
#   avpilot-play.sh avpilot-play:…   Stream öffnen
#   avpilot-play.sh --check          zeigt, welcher Player genutzt würde
set -u
umask 077

case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in
  de*) L=de ;; *) L=en ;;
esac
msg() { if [ "$L" = de ]; then printf '%s' "$1"; else printf '%s' "$2"; fi; }

OS=$(uname -s)

# Meldung sichtbar machen (Desktop-Dialog, sonst Terminal)
notify() {
  echo "AV Pilot Player: $1" >&2
  if [ "$OS" = Darwin ]; then
    t=$(printf '%s' "$1" | sed 's/[\\"]/ /g')
    osascript -e "display dialog \"$t\" with title \"AV Pilot Player\" buttons {\"OK\"} default button 1" >/dev/null 2>&1
    return
  fi
  if command -v notify-send >/dev/null 2>&1; then notify-send "AV Pilot Player" "$1" 2>/dev/null && return; fi
  if command -v zenity >/dev/null 2>&1; then zenity --warning --title="AV Pilot Player" --text="$1" 2>/dev/null && return; fi
  if command -v kdialog >/dev/null 2>&1; then kdialog --title "AV Pilot Player" --sorry "$1" 2>/dev/null && return; fi
  command -v xmessage >/dev/null 2>&1 && xmessage -center "AV Pilot Player: $1" 2>/dev/null
}

# Ja/Nein-Frage (Desktop-Dialog); 0 = ja
ask() {
  if [ "$OS" = Darwin ]; then
    t=$(printf '%s' "$1" | sed 's/[\\"]/ /g')
    r=$(osascript -e "button returned of (display dialog \"$t\" with title \"AV Pilot Player\" buttons {\"$(msg Nein No)\", \"$(msg Ja Yes)\"} default button 2)" 2>/dev/null)
    [ "$r" = "$(msg Ja Yes)" ]; return
  fi
  if command -v zenity >/dev/null 2>&1; then zenity --question --title="AV Pilot Player" --text="$1" 2>/dev/null; return; fi
  if command -v kdialog >/dev/null 2>&1; then kdialog --title "AV Pilot Player" --yesno "$1" 2>/dev/null; return; fi
  if [ -t 0 ]; then
    printf '%s [%s] ' "$1" "$(msg 'J/n' 'Y/n')"
    read -r a
    case "$a" in n*|N*) return 1 ;; *) return 0 ;; esac
  fi
  notify "$1"
  return 1
}

open_url() {
  if [ "$OS" = Darwin ]; then open "$1" >/dev/null 2>&1 &
  elif command -v xdg-open >/dev/null 2>&1; then xdg-open "$1" >/dev/null 2>&1 &
  fi
}

# Player suchen: setzt PLAYER (vlc|mpv|ffplay) und PLAYER_CMD (Programm, ggf. mit
# festen Vorab-Argumenten, als Leerzeichen-getrennte Liste ohne Leerzeichen im Pfad
# bzw. PLAYER_BIN für macOS-Pfade mit Leerzeichen)
find_player() {
  PLAYER=""; PLAYER_BIN=""; PLAYER_PRE=""
  if [ -n "${AVPILOT_PLAYER:-}" ] && [ -x "${AVPILOT_PLAYER}" ]; then
    PLAYER=vlc; PLAYER_BIN=$AVPILOT_PLAYER; return 0
  fi
  if [ "$OS" = Darwin ]; then
    for p in "/Applications/VLC.app/Contents/MacOS/VLC" "$HOME/Applications/VLC.app/Contents/MacOS/VLC"; do
      [ -x "$p" ] && { PLAYER=vlc; PLAYER_BIN=$p; return 0; }
    done
  fi
  if command -v vlc >/dev/null 2>&1; then PLAYER=vlc; PLAYER_BIN=$(command -v vlc); return 0; fi
  [ -x /snap/bin/vlc ] && { PLAYER=vlc; PLAYER_BIN=/snap/bin/vlc; return 0; }
  if command -v flatpak >/dev/null 2>&1 && flatpak info org.videolan.VLC >/dev/null 2>&1; then
    PLAYER=vlc; PLAYER_BIN=$(command -v flatpak); PLAYER_PRE="run org.videolan.VLC"; return 0
  fi
  if command -v mpv >/dev/null 2>&1; then PLAYER=mpv; PLAYER_BIN=$(command -v mpv); return 0; fi
  if command -v ffplay >/dev/null 2>&1; then PLAYER=ffplay; PLAYER_BIN=$(command -v ffplay); return 0; fi
  return 1
}

vlc_download_url() {
  if [ "$OS" = Darwin ]; then echo "https://www.videolan.org/vlc/download-macosx.html"
  else echo "https://www.videolan.org/vlc/#download"; fi
}

if [ "${1:-}" = "--check" ]; then
  if find_player; then echo "$PLAYER: $PLAYER_BIN $PLAYER_PRE"; exit 0; fi
  msg 'Kein Player gefunden (VLC, mpv, ffplay).' 'No player found (VLC, mpv, ffplay).'; echo
  exit 1
fi

arg=${1:-}
case "$arg" in
  avpilot-play:*) ;;
  *) notify "$(msg 'Aufruf: avpilot-play.sh avpilot-play:…' 'Usage: avpilot-play.sh avpilot-play:…')"; exit 2 ;;
esac
data=${arg#avpilot-play:}
data=${data#//}
data=${data%/}
# nur Base64url-Zeichen, höchstens 64 KiB
if [ -z "$data" ] || [ "${#data}" -gt 65536 ] || printf '%s' "$data" | LC_ALL=C grep -q '[^A-Za-z0-9_=-]'; then
  notify "$(msg 'Ungültige Stream-Adresse.' 'Invalid stream address.')"; exit 2
fi

TMPD=$(mktemp -d "${TMPDIR:-/tmp}/avpilot-play.XXXXXX") || exit 1
b64=$(printf '%s' "$data" | tr '_-' '/+' | tr -d '=')
case $(( ${#b64} % 4 )) in 2) b64="$b64==" ;; 3) b64="$b64=" ;; esac
if ! printf '%s' "$b64" | base64 -d > "$TMPD/payload" 2>/dev/null; then
  printf '%s' "$b64" | base64 -D > "$TMPD/payload" 2>/dev/null || {
    notify "$(msg 'Stream-Adresse nicht lesbar.' 'Stream address not readable.')"; rm -rf "$TMPD"; exit 2; }
fi
tr -d '\r' < "$TMPD/payload" > "$TMPD/p" && mv "$TMPD/p" "$TMPD/payload"
magic=$(sed -n 1p "$TMPD/payload")
kind=$(sed -n 2p "$TMPD/payload")
name=$(sed -n 3p "$TMPD/payload" | LC_ALL=C tr -d '\000-\037\177' | cut -c1-120)
if [ "$magic" != "AVP1" ]; then
  notify "$(msg 'Unbekanntes Format der Stream-Adresse.' 'Unknown stream address format.')"; rm -rf "$TMPD"; exit 2
fi

case "$kind" in
  url)
    target=$(sed -n 4p "$TMPD/payload")
    if [ "$(wc -l < "$TMPD/payload")" -gt 4 ] || [ -z "$target" ] || [ "${#target}" -gt 2048 ] \
      || printf '%s' "$target" | LC_ALL=C grep -q '[^[:graph:]]'; then
      notify "$(msg 'Ungültige Stream-Adresse.' 'Invalid stream address.')"; rm -rf "$TMPD"; exit 2
    fi
    scheme=$(printf '%s' "$target" | sed -n 's/^\([A-Za-z][A-Za-z0-9+.-]*\):.*/\1/p' | LC_ALL=C tr '[:upper:]' '[:lower:]')
    case "$scheme" in
      rtsp|rtsps|rtmp|rtmps|srt|rtp|udp|http|https|mms) ;;
      *) notify "$(msg "Adressen mit $scheme: werden nicht geöffnet." "Addresses with $scheme: are not opened.")"; rm -rf "$TMPD"; exit 2 ;;
    esac
    ;;
  sdp)
    sed -n '4,$p' "$TMPD/payload" > "$TMPD/stream.sdp"
    if [ "$(head -c 3 "$TMPD/stream.sdp")" != "v=0" ] || [ "$(wc -c < "$TMPD/stream.sdp")" -gt 32768 ] \
      || [ "$(LC_ALL=C tr -d '\011\012\015\040-\176\200-\377' < "$TMPD/stream.sdp" | wc -c)" -ne 0 ]; then
      notify "$(msg 'Ungültige SDP-Beschreibung.' 'Invalid SDP description.')"; rm -rf "$TMPD"; exit 2
    fi
    target="$TMPD/stream.sdp"
    ;;
  *) notify "$(msg 'Unbekannte Stream-Art.' 'Unknown stream type.')"; rm -rf "$TMPD"; exit 2 ;;
esac

if ! find_player; then
  if ask "$(msg 'VLC ist nicht installiert. Jetzt VLC herunterladen?' 'VLC is not installed. Download VLC now?')"; then
    open_url "$(vlc_download_url)"
  fi
  rm -rf "$TMPD"
  exit 1
fi

# Aufräumen: SDP-Datei nach 10 Minuten entfernen (der Player hat sie dann gelesen)
if [ "$kind" = sdp ]; then
  ( sleep 600; rm -rf "$TMPD" ) >/dev/null 2>&1 &
else
  rm -rf "$TMPD"
fi

title=${name:-AV Pilot}
# Adresse bzw. Datei immer als eigenes, letztes Argument; Optionen sind fest.
case "$PLAYER" in
  vlc)
    # shellcheck disable=SC2086
    nohup "$PLAYER_BIN" $PLAYER_PRE --no-one-instance "--meta-title=$title" "$target" >/dev/null 2>&1 &
    ;;
  mpv)
    nohup "$PLAYER_BIN" "--title=$title" -- "$target" >/dev/null 2>&1 &
    ;;
  ffplay)
    if [ "$kind" = sdp ]; then
      nohup "$PLAYER_BIN" -window_title "$title" -protocol_whitelist file,udp,rtp "$target" >/dev/null 2>&1 &
    else
      nohup "$PLAYER_BIN" -window_title "$title" "$target" >/dev/null 2>&1 &
    fi
    ;;
esac
exit 0
