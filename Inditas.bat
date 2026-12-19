@echo off
chcp 65001 >nul
title Freecode Chat - inditas
cd /d "%~dp0"

echo.
echo   Freecode Chat  -  inditas
echo   -------------------------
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

"%LAUNCHER%" %*
if errorlevel 1 (
  echo.
  echo   Hiba tortent az inditas kozben. Nezd meg a fenti uzenetet.
)

echo.
echo   Ha fentebb latszik a Szerver cime es a Parositasi kod, kesz vagy.
echo   A telefonon (Tailscale bekapcsolva) ezt a ket adatot kell beirni az appban.
echo.
echo   Leallitas: kattints a Leallitas.bat fajlra.
echo.
pause