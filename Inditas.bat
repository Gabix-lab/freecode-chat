@echo off
chcp 65001 >nul
title Freecode Chat - indítás
cd /d "%~dp0"

echo.
echo   Freecode Chat - minden indítása
echo   ------------------------------
echo.

powershell -NoProfile -ExecutionPolicy Bypass -File "tools\freecode-ngrok.ps1"

echo.
echo   Ha fentebb latszik a "Szerver cime" es a "Parosito kod", kesz vagy.
echo   A telefonon a cimet es a kodot kell beirni (vagy csak a cimet, ha
echo   mar parositottad a telefont korabban).
echo.
echo   Leallitas: kattints a Leallitas.bat fajlra.
echo.
pause
