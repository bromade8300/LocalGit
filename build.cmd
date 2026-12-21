@echo off
setlocal
cd /d "%~dp0"
if exist .tools\cargo\bin\cargo.exe (
 set "CARGO_HOME=%CD%\.tools\cargo"
 set "RUSTUP_HOME=%CD%\.tools\rust"
 set "PATH=%CD%\.tools\cargo\bin;%PATH%"
)
rem Teste le linker MSVC et le SDK avant npm et tout arret de LocalGit.
if not exist target mkdir target
echo fn main() {} | rustc --crate-name localgit_link_check - -o target\localgit-link-check.exe
if errorlevel 1 (
 echo Echec du test Rust. Si link.exe ou des bibliotheques Windows manquent,
 echo ouvrez Visual Studio Installer, puis Modifier et selectionnez
 echo Developpement Desktop en C++ avec MSVC x64 et le SDK Windows.
 exit /b 1
)
set "BUILD_HASH="
for /f %%H in ('powershell.exe -NoProfile -ExecutionPolicy Bypass -File windows\BuildHash.ps1') do set "BUILD_HASH=%%H"
if not defined BUILD_HASH exit /b 1
call npm ci || exit /b 1
call npm run check || exit /b 1
call npm run build || exit /b 1
rem Libere les exécutables verrouillés avant l'édition de liens.
sc query LocalGit 2>nul | find "RUNNING" >nul && (
 echo Arret du service Windows LocalGit...
 sc stop LocalGit >nul || (echo Arret du service LocalGit refuse : relancer en administrateur. & exit /b 1)
 timeout /t 2 /nobreak >nul
)
for %%P in (localgit-service.exe localgit-desktop.exe) do (
 tasklist /fi "imagename eq %%P" 2>nul | find /i "%%P" >nul && (
  echo Arret de %%P...
  taskkill /im %%P /f >nul || exit /b 1
 )
)
rem Les sessions MCP ouvertes continuent sur leur ancien executable.
set "MCP=target\delivery\localgit-mcp.exe"
set "OLD_MCP=localgit-mcp-%RANDOM%-%RANDOM%.old"
if exist "%MCP%" (
 ren "%MCP%" "%OLD_MCP%" || exit /b 1
)
cargo build --locked --profile delivery
if errorlevel 1 (
 if not exist "%MCP%" if exist "target\delivery\%OLD_MCP%" ren "target\delivery\%OLD_MCP%" localgit-mcp.exe
 exit /b 1
)
del /q target\delivery\localgit-mcp-*.old 2>nul
>target\delivery\build.sha256 echo %BUILD_HASH%
exit /b 0
