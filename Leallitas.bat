@echo off
chcp 65001 >nul
title Freecode Chat - leallitas
cd /d "%~dp0"

echo.
echo   Freecode Chat  -  leallitas
echo   --------------------------
echo.

set "LAUNCHER=tools\freecode-launcher.exe"
if not exist "%LAUNCHER%" set "LAUNCHER=rust\target\release\freecode-launcher.exe"
if not exist "%LAUNCHER%" (
  echo   A launcher nem talalhato.
  echo   Forditsd le: cd rust ^&^& cargo build -p freecode-launcher --release
  echo.
  pause
  exit /b 1
)

"%LAUNCHER%" --stop %*
if errorlevel 1 (
  echo.
  echo   Hiba tortent a leallitas kozben. Nezd meg a fenti uzenetet.
)

echo.
echo   A szerver leallt. A telefonnak most nincs kapcsolata.
echo   A Tailscale nyugodtan bekapcsolva maradhat.
echo.
pause