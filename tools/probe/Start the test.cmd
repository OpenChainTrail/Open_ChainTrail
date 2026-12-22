@echo off
rem Temporary test: times ChainTrail's Bitcoin facts check four times, turn about, with and
rem without Electrum servers. Leave the window open; results are written to results.txt.
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0test.ps1"
echo.
echo Finished. The results are in results.txt in this folder.
pause
