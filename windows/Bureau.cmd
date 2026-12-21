@echo off
setlocal
cd /d "%~dp0"
localgit-mcp.exe --ensure || (pause & exit /b 1)
start "" "%~dp0localgit-desktop.exe"
