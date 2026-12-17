@echo off
setlocal

set "PWSH=%ProgramFiles%\PowerShell\7\pwsh.exe"

if defined ProgramW6432 (
    if exist "%ProgramW6432%\PowerShell\7\pwsh.exe" (
        set "PWSH=%ProgramW6432%\PowerShell\7\pwsh.exe"
    )
)

if not exist "%PWSH%" (
    where pwsh.exe >nul 2>nul
    if errorlevel 1 (
        echo PowerShell 7 x64 is required.
        echo.
        echo Install it using:
        echo winget install --id Microsoft.PowerShell --exact --source winget
        pause
        exit /b 1
    )
    set "PWSH=pwsh.exe"
)

"%PWSH%" -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\Start-Goldkuste.ps1" %*

set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" pause
exit /b %RESULT%
