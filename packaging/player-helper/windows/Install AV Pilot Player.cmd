@echo off
rem AV Pilot Player-Helfer installieren (nur fuer den eigenen Benutzer, ohne Admin-Rechte).
rem Doppelklick genuegt. Bei "Der Computer wurde durch Windows geschuetzt": "Weitere Informationen" -> "Trotzdem ausfuehren".
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0avpilot-play.ps1" -Install
