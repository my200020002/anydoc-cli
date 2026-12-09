@echo off
setlocal
set "SRC=%~dp0anydoc-cli.exe"
set "DST=%APPDATA%\Microsoft\Windows\SendTo\anydoc-cli.exe"

if not exist "%SRC%" (
  echo anydoc-cli.exe not found next to this script.
  echo Put install_sendto.bat and anydoc-cli.exe in the same folder.
  pause
  exit /b 1
)

if not exist "%APPDATA%\Microsoft\Windows\SendTo" (
  mkdir "%APPDATA%\Microsoft\Windows\SendTo"
)

copy /Y "%SRC%" "%DST%" >nul
echo Installed to SendTo folder:
echo %DST%
echo.
echo Right-click any supported file -^> Send to -^> anydoc-cli
pause
