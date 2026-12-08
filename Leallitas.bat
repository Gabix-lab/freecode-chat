@echo off
chcp 65001 >nul
title Freecode Chat - leállítás
cd /d "%~dp0"

echo.
echo   Freecode Chat  ·  leállítás
echo   --------------------------
echo.

powershell -NoProfile -ExecutionPolicy Bypass -File "tools\freecode-ngrok.ps1" -Stop

echo.
powershell -NoProfile -ExecutionPolicy Bypass -File "tools\freecode-lan.ps1" -Stop

echo.
echo   Az alagút és a szerver leállt. A telefonnak most nincs kapcsolata.
echo.
pause
