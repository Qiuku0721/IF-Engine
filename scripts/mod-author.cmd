@echo off
setlocal
pushd "%~dp0.."
pwsh.exe -NoProfile -STA -File "scripts\mod-author.ps1" %*
if errorlevel 1 goto failed
popd
exit /b 0
:failed
popd
if not defined IF_AUTHOR_SMOKE pause
exit /b 1
