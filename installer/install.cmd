@echo off
setlocal
set "INSTALL_DIR=%LOCALAPPDATA%\AbyssalClient"
if not exist "%INSTALL_DIR%" mkdir "%INSTALL_DIR%"
copy /Y "%~dp0abyssal-launcher.exe" "%INSTALL_DIR%\abyssal-launcher.exe" >nul

powershell -NoProfile -ExecutionPolicy Bypass -Command ^
  "$ws = New-Object -ComObject WScript.Shell;" ^
  "$exe = '%INSTALL_DIR%\abyssal-launcher.exe';" ^
  "$s1 = $ws.CreateShortcut([Environment]::GetFolderPath('Desktop') + '\Abyssal Client.lnk'); $s1.TargetPath = $exe; $s1.WorkingDirectory = '%INSTALL_DIR%'; $s1.Save();" ^
  "$sm = [Environment]::GetFolderPath('Programs') + '\Abyssal Client';" ^
  "if (-not (Test-Path $sm)) { New-Item -ItemType Directory -Path $sm | Out-Null };" ^
  "$s2 = $ws.CreateShortcut($sm + '\Abyssal Client.lnk'); $s2.TargetPath = $exe; $s2.WorkingDirectory = '%INSTALL_DIR%'; $s2.Save()"

start "" "%INSTALL_DIR%\abyssal-launcher.exe"
exit /b 0
