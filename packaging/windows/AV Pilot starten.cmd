@echo off
rem AV Pilot starten (Windows). Daten liegen im Ordner "data" neben av-pilot.exe.
rem Beenden: dieses Fenster schliessen oder Strg+C.
cd /d "%~dp0"
if not defined PORT set "PORT=8080"
set "SCHEME=https"
if /i "%TLS_MODE%"=="off" set "SCHEME=http"
echo AV Pilot startet - Weboberflaeche: %SCHEME%://localhost:%PORT%/
echo Beenden: dieses Fenster schliessen oder Strg+C
start "" /b cmd /c "timeout /t 4 /nobreak >nul & start %SCHEME%://localhost:%PORT%/"
av-pilot.exe
pause
