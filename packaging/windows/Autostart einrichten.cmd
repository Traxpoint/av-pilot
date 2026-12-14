@echo off
rem AV Pilot als geplante Aufgabe beim Systemstart einrichten (ohne Anmeldung, als SYSTEM,
rem ohne Zeitlimit, Neustart nach Absturz) und die Windows-Firewall fuer av-pilot.exe oeffnen.
rem Rechtsklick - "Als Administrator ausfuehren".
net session >nul 2>&1 || (echo Bitte per Rechtsklick "Als Administrator ausfuehren". & pause & exit /b 1)
cd /d "%~dp0"
set "AVP_DIR=%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "$d=$env:AVP_DIR; $a=New-ScheduledTaskAction -Execute (Join-Path $d 'av-pilot.exe') -WorkingDirectory $d; $t=New-ScheduledTaskTrigger -AtStartup; $s=New-ScheduledTaskSettingsSet -ExecutionTimeLimit (New-TimeSpan -Seconds 0) -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable; Register-ScheduledTask -TaskName 'AV Pilot' -Action $a -Trigger $t -Settings $s -User 'SYSTEM' -RunLevel Highest -Force | Out-Null"
if errorlevel 1 (echo Einrichten fehlgeschlagen. & pause & exit /b 1)
netsh advfirewall firewall delete rule name="AV Pilot" >nul 2>&1
netsh advfirewall firewall add rule name="AV Pilot" dir=in action=allow program="%~dp0av-pilot.exe" enable=yes
schtasks /Run /TN "AV Pilot"
echo.
echo Autostart eingerichtet: AV Pilot laeuft jetzt im Hintergrund - https://localhost:8080/
echo Ordner nicht verschieben (sonst Autostart erneut einrichten).
pause
