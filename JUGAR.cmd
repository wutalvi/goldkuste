@echo off
setlocal
where pwsh.exe >nul 2>nul
if errorlevel 1 (
    echo Se necesita PowerShell 7 x64 instalado.
    pause
    exit /b 1
)
pwsh.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Start-Goldkuste.ps1"
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" pause
exit /b %RESULT%