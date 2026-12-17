@echo off
chcp 65001 >nul
title Freecode Chat - inditas
cd /d "%~dp0"

echo.
echo   Freecode Chat  -  inditas
echo   -------------------------
echo.

powershell -NoProfile -ExecutionPolicy Bypass -File "tools\freecode-lan.ps1"

echo.
echo   Ha fentebb latszik a Szerver cime es a Parositasi kod, kesz vagy.
echo   A telefonon (Tailscale bekapcsolva) ezt a ket adatot kell beirni az appban.
echo.
echo   Leallitas: kattints a Leallitas.bat fajlra.
echo.
pause