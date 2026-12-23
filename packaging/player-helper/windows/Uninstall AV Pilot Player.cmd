@echo off
rem AV Pilot Player-Helfer entfernen (VLC bleibt installiert).
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%LOCALAPPDATA%\AV Pilot\avpilot-play.ps1" -Uninstall
if errorlevel 1 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0avpilot-play.ps1" -Uninstall
