@echo off
setlocal
pushd "%~dp0.."
pwsh.exe -NoProfile -File "scripts\preview-1936.ps1" %*
if errorlevel 1 pause
popd
endlocal
