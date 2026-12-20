@echo off
rem Doppelklick baut ScreenCraft und erstellt das Setup im Ordner dist.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-setup.ps1"
set "result=%ERRORLEVEL%"
pause
exit /b %result%
