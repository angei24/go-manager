@echo off
REM gom installer launcher for Windows CMD
REM Usage:
REM   install.bat                  install latest GitHub release
REM   install.bat --local          build from local repo checkout
REM   install.bat --from-source    build from source (local or git clone)
REM   install.bat -Local -AddToPath

setlocal
set "SCRIPT_DIR=%~dp0"
set "PS_ARGS="

:parse
if "%~1"=="" goto run
if /i "%~1"=="--local" (
  set "PS_ARGS=%PS_ARGS% -Local"
  shift
  goto parse
)
if /i "%~1"=="--from-source" (
  set "PS_ARGS=%PS_ARGS% -FromSource"
  shift
  goto parse
)
if /i "%~1"=="--add-to-path" (
  set "PS_ARGS=%PS_ARGS% -AddToPath"
  shift
  goto parse
)
set "PS_ARGS=%PS_ARGS% %1"
shift
goto parse

:run
powershell -NoProfile -ExecutionPolicy Bypass -File "%SCRIPT_DIR%install.ps1" %PS_ARGS%
exit /b %ERRORLEVEL%
