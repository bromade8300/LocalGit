@echo off
setlocal
cd /d "%~dp0"
set "LOCALGIT_PORTABLE=1"
for %%F in (localgit-desktop.exe localgit-service.exe localgit-mcp.exe build.sha256) do (
 if not exist "target\delivery\%%F" goto build
)
set "BUILD_HASH="
for /f %%H in ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File windows\BuildHash.ps1') do set "BUILD_HASH=%%H"
if not defined BUILD_HASH goto error
findstr /x /l "%BUILD_HASH%" target\delivery\build.sha256 >nul && goto launch
:build
echo Compilation de LocalGit...
call build.cmd || goto error
:launch
rem Explorer ne recoit pas le PATH du terminal Codex.
where.exe /q git.exe || (
 for /f "usebackq delims=" %%G in (`powershell.exe -NoProfile -ExecutionPolicy Bypass -File windows\FindGit.ps1`) do set "PATH=%%G;%PATH%"
)
target\delivery\localgit-mcp.exe --ensure || goto error
start "" target\delivery\localgit-desktop.exe
exit /b 0
:error
pause
exit /b 1
