@echo off
setlocal
start "" /wait "%~dp0SmoothDesktopPersonal.exe" --restore
exit /b %errorlevel%
