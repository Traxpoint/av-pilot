@echo off
rem Autostart von AV Pilot entfernen (Rechtsklick - "Als Administrator ausfuehren").
net session >nul 2>&1 || (echo Bitte per Rechtsklick "Als Administrator ausfuehren". & pause & exit /b 1)
schtasks /End /TN "AV Pilot" >nul 2>&1
schtasks /Delete /TN "AV Pilot" /F
netsh advfirewall firewall delete rule name="AV Pilot"
echo Autostart entfernt. Die Daten im Ordner data bleiben erhalten.
pause
