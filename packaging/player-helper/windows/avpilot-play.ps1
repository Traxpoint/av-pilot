# AV Pilot Player-Helfer (Windows) – öffnet Streams aus AV Pilot in VLC.
#
#   avpilot-play.ps1 -Install      für den eigenen Benutzer installieren (HKCU, ohne Admin-Rechte)
#   avpilot-play.ps1 -Uninstall    wieder entfernen
#   avpilot-play.ps1 -Check        zeigt, welcher Player genutzt würde
#   avpilot-play.ps1 avpilot-play:…  Stream öffnen (so ruft der Browser den Helfer auf)
#
# <Daten> nach "avpilot-play:" ist Base64url von  AVP1 \n url|sdp \n <Name> \n <Adresse bzw. SDP-Text>.
# Geöffnet werden nur Adressen mit rtsp, rtsps, rtmp, rtmps, srt, rtp, udp, http, https, mms
# (ohne Leerzeichen) oder SDP-Text, der mit "v=0" beginnt. Andere Programme startet der Helfer nie.
param(
  [switch]$Install,
  [switch]$Uninstall,
  [switch]$Check,
  [Parameter(Position = 0)][string]$Address = ""
)
$ErrorActionPreference = "Stop"
$De = (Get-Culture).TwoLetterISOLanguageName -eq "de"
function T([string]$de, [string]$en) { if ($De) { $de } else { $en } }

$Scheme = "avpilot-play"
$Target = Join-Path $env:LOCALAPPDATA "AV Pilot\avpilot-play.ps1"
$Key = "HKCU:\Software\Classes\$Scheme"

Add-Type -AssemblyName System.Windows.Forms | Out-Null
function Say([string]$text) {
  [System.Windows.Forms.MessageBox]::Show($text, "AV Pilot Player", "OK", "Information") | Out-Null
}
function Ask([string]$text) {
  return [System.Windows.Forms.MessageBox]::Show($text, "AV Pilot Player", "YesNo", "Question") -eq "Yes"
}

function Find-Vlc {
  if ($env:AVPILOT_PLAYER -and (Test-Path $env:AVPILOT_PLAYER)) { return $env:AVPILOT_PLAYER }
  foreach ($k in @("HKLM:\SOFTWARE\VideoLAN\VLC", "HKLM:\SOFTWARE\WOW6432Node\VideoLAN\VLC", "HKCU:\SOFTWARE\VideoLAN\VLC")) {
    try {
      $p = (Get-ItemProperty -Path $k -ErrorAction Stop)
      foreach ($c in @($p.'(default)', $(if ($p.InstallDir) { Join-Path $p.InstallDir "vlc.exe" }))) {
        if ($c -and (Test-Path $c)) { return $c }
      }
    } catch { }
  }
  foreach ($c in @("$env:ProgramFiles\VideoLAN\VLC\vlc.exe", "${env:ProgramFiles(x86)}\VideoLAN\VLC\vlc.exe",
                   "$env:LOCALAPPDATA\Programs\VideoLAN\VLC\vlc.exe")) {
    if ($c -and (Test-Path $c)) { return $c }
  }
  $cmd = Get-Command vlc.exe -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  return $null
}

function Offer-Vlc {
  $winget = Get-Command winget.exe -ErrorAction SilentlyContinue
  if ($winget) {
    if (Ask (T "VLC ist nicht installiert. Jetzt mit winget installieren (VideoLAN.VLC)?" "VLC is not installed. Install it now with winget (VideoLAN.VLC)?")) {
      Start-Process -FilePath $winget.Source -ArgumentList @("install", "-e", "--id", "VideoLAN.VLC", "--accept-package-agreements", "--accept-source-agreements") -Wait
      return
    }
  }
  if (Ask (T "VLC ist nicht installiert. VLC-Downloadseite öffnen?" "VLC is not installed. Open the VLC download page?")) {
    Start-Process "https://www.videolan.org/vlc/download-windows.html"
  }
}

if ($Install) {
  New-Item -ItemType Directory -Force -Path (Split-Path $Target) | Out-Null
  Copy-Item -Force -Path $PSCommandPath -Destination $Target
  $ps = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
  New-Item -Force -Path $Key | Out-Null
  Set-ItemProperty -Path $Key -Name "(default)" -Value "URL:AV Pilot Stream"
  Set-ItemProperty -Path $Key -Name "URL Protocol" -Value ""
  New-Item -Force -Path "$Key\DefaultIcon" | Out-Null
  Set-ItemProperty -Path "$Key\DefaultIcon" -Name "(default)" -Value "$ps,0"
  New-Item -Force -Path "$Key\shell\open\command" | Out-Null
  Set-ItemProperty -Path "$Key\shell\open\command" -Name "(default)" `
    -Value "`"$ps`" -NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$Target`" `"%1`""
  $vlc = Find-Vlc
  if ($vlc) {
    Say ((T "AV Pilot Player-Helfer installiert. Streams öffnen in VLC:" "AV Pilot Player helper installed. Streams open in VLC:") + "`n$vlc")
  } else {
    Say (T "AV Pilot Player-Helfer installiert." "AV Pilot Player helper installed.")
    Offer-Vlc
  }
  exit 0
}

if ($Uninstall) {
  if (Test-Path $Key) { Remove-Item -Recurse -Force -Path $Key }
  if (Test-Path $Target) { Remove-Item -Force -Path $Target }
  Say (T "AV Pilot Player-Helfer entfernt (VLC bleibt installiert)." "AV Pilot Player helper removed (VLC stays installed).")
  exit 0
}

if ($Check) {
  $vlc = Find-Vlc
  if ($vlc) { Write-Output "vlc: $vlc"; exit 0 }
  Write-Output (T "Kein VLC gefunden." "VLC not found.")
  exit 1
}

# --- Stream öffnen ---------------------------------------------------------
function Fail([string]$text) { Say $text; exit 2 }

if (-not $Address.StartsWith("${Scheme}:")) { Fail (T "Aufruf: avpilot-play.ps1 avpilot-play:…" "Usage: avpilot-play.ps1 avpilot-play:…") }
$data = $Address.Substring($Scheme.Length + 1).TrimStart("/").TrimEnd("/")
if ($data.Length -eq 0 -or $data.Length -gt 65536 -or $data -notmatch '^[A-Za-z0-9_=-]+$') {
  Fail (T "Ungültige Stream-Adresse." "Invalid stream address.")
}
$b64 = $data.Replace("_", "/").Replace("-", "+").TrimEnd("=")
switch ($b64.Length % 4) { 2 { $b64 += "==" } 3 { $b64 += "=" } }
try {
  $text = [System.Text.Encoding]::UTF8.GetString([System.Convert]::FromBase64String($b64))
} catch { Fail (T "Stream-Adresse nicht lesbar." "Stream address not readable.") }
$lines = $text.Replace("`r", "").Split("`n")
if ($lines.Length -lt 4 -or $lines[0] -ne "AVP1") { Fail (T "Unbekanntes Format der Stream-Adresse." "Unknown stream address format.") }
$kind = $lines[1]
$name = ($lines[2] -replace '[^\P{C}]', '')
if ($name.Length -gt 120) { $name = $name.Substring(0, 120) }
if (-not $name) { $name = "AV Pilot" }

if ($kind -eq "url") {
  $target = $lines[3]
  if ($lines.Length -gt 4 -and ($lines[4..($lines.Length - 1)] -join "").Length -gt 0) { Fail (T "Ungültige Stream-Adresse." "Invalid stream address.") }
  if ($target.Length -eq 0 -or $target.Length -gt 2048 -or $target -notmatch '^[\x21-\x7e]+$' -or $target -match '["^]') {
    Fail (T "Ungültige Stream-Adresse." "Invalid stream address.")
  }
  $sch = ($target -split ":", 2)[0].ToLowerInvariant()
  if (@("rtsp", "rtsps", "rtmp", "rtmps", "srt", "rtp", "udp", "http", "https", "mms") -notcontains $sch) {
    Fail ((T "Adressen mit $($sch): werden nicht geöffnet." "Addresses with $($sch): are not opened."))
  }
} elseif ($kind -eq "sdp") {
  $sdp = ($lines[3..($lines.Length - 1)] -join "`r`n")
  if (-not $sdp.StartsWith("v=0") -or $sdp.Length -gt 32768 -or $sdp -match '[\x00-\x08\x0b\x0c\x0e-\x1f]') {
    Fail (T "Ungültige SDP-Beschreibung." "Invalid SDP description.")
  }
  $dir = Join-Path $env:TEMP ("avpilot-play-" + [guid]::NewGuid().ToString("N"))
  New-Item -ItemType Directory -Path $dir | Out-Null
  $target = Join-Path $dir "stream.sdp"
  [System.IO.File]::WriteAllText($target, $sdp + "`r`n", (New-Object System.Text.UTF8Encoding($false)))
  # ältere SDP-Dateien des Helfers aufräumen
  Get-ChildItem -Path $env:TEMP -Directory -Filter "avpilot-play-*" -ErrorAction SilentlyContinue |
    Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-1) } | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
} else {
  Fail (T "Unbekannte Stream-Art." "Unknown stream type.")
}

$vlc = Find-Vlc
if (-not $vlc) { Offer-Vlc; exit 1 }
# Adresse bzw. Datei als eigenes, letztes Argument; Optionen sind fest. Anführungszeichen
# sind in Adressen oben ausgeschlossen, Name ohne Anführungszeichen.
# Ein Rückstrich am Ende würde das schließende Anführungszeichen maskieren.
$title = $name.Replace('"', "'").TrimEnd('\')
Start-Process -FilePath $vlc -ArgumentList @("--no-one-instance", "`"--meta-title=$title`"", "`"$target`"")
exit 0
