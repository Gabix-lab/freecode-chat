@echo off
chcp 65001 >nul
title Freecode Chat - indítás
cd /d "%~dp0"

echo.
echo   Freecode Chat  ·  indítás
echo   -------------------------
echo.

powershell -NoProfile -ExecutionPolicy Bypass -File "tools\freecode-lan.ps1"

echo.
echo   Ha fentebb látszik a "Szerver címe" és a "Párosító kód", kész vagy.
echo   A telefonon (Tailscale bekapcsolva) ezt a két adatot kell beírni az appban.
echo.
echo   Leállítás: kattints a Leallitas.bat fájlra.
echo.
pause
