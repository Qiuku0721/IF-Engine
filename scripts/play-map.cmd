@echo off
setlocal
pushd "%~dp0.."
if not exist "target\debug\game-client.exe" (
    powershell.exe -NoProfile -File "scripts\build-client.ps1"
    if errorlevel 1 goto failed
)
"target\debug\game-client.exe" --content=packs/world.base
if errorlevel 1 goto failed
popd
exit /b 0
:failed
popd
pause
exit /b 1

