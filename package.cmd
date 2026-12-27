@echo off
rem One-click packaging for View (Windows): runs scripts\package.ps1 with ExecutionPolicy Bypass.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\package.ps1" %*
if errorlevel 1 (
    echo.
    echo Packaging failed, see the output above.
    exit /b 1
)
