@echo off
if exist "%~dp0mica.exe" (
  "%~dp0mica.exe" studio --open
) else if exist "%~dp0target\release\mica.exe" (
  "%~dp0target\release\mica.exe" studio --open
) else (
  echo Extract the Windows package or build the editor with cargo build --release --locked -p mica.
  pause
  exit /b 1
)
if errorlevel 1 pause
