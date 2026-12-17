@echo off
rem Struktura-Testversion einrichten: Doppelklick auf diese Datei.
rem Entsperrt die heruntergeladenen Dateien und startet einrichten.ps1 ohne Skript-Sperre.
cd /d "%~dp0"
if not exist "%~dp0struktura.exe" (
  echo Bitte zuerst den ZIP-Ordner entpacken: Rechtsklick auf die ZIP-Datei, "Alle extrahieren".
  echo Danach im entpackten Ordner 1-EINRICHTEN.cmd doppelklicken.
  pause
  exit /b 1
)
powershell -NoProfile -ExecutionPolicy Bypass -Command "Get-ChildItem -LiteralPath '%~dp0' -Recurse | Unblock-File"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0einrichten.ps1" %*
if errorlevel 1 (
  echo.
  echo Einrichten ist fehlgeschlagen. Bitte ein Bildschirmfoto dieses Fensters schicken.
  pause
  exit /b 1
)
