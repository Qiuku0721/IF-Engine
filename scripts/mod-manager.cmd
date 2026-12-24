@echo off
setlocal
pushd "%~dp0.."
if not exist "target\debug\game-client.exe" goto build
if exist "target\debug\game-cli.exe" goto run
:build
pwsh.exe -NoProfile -Command "& .\scripts\cargo.ps1 -CargoArguments @('build','--locked','-p','game-cli','-p','game-client')"
if errorlevel 1 goto failed
:run
pwsh.exe -NoProfile -STA -File "scripts\mod-manager.ps1" %*
if errorlevel 1 goto failed
popd
exit /b 0
:failed
popd
pause
exit /b 1
