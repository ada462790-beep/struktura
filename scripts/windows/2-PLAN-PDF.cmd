@echo off
rem Grundrisse des Testprojekts als PDF schreiben: Doppelklick auf diese Datei.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0plan-pdf.ps1" %*
if errorlevel 1 (
  echo.
  echo PDF ist fehlgeschlagen. Bitte ein Bildschirmfoto dieses Fensters schicken.
  pause
  exit /b 1
)
