@echo off
chcp 65001 >nul
title Freecode Chat - leallitas
cd /d "%~dp0"

echo.
echo   Freecode Chat  -  leallitas
echo   --------------------------
echo.

powershell -NoProfile -ExecutionPolicy Bypass -File "tools\freecode-lan.ps1" -Stop

echo.
echo   A szerver leallt. A telefonnak most nincs kapcsolata.
echo   A Tailscale nyugodtan bekapcsolva maradhat.
echo.
pause