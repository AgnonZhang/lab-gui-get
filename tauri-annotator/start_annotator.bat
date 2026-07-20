@echo off
setlocal

set "ROOT=%~dp0"
set "EXE_DEBUG=%ROOT%target\debug\ducktrack-annotator.exe"
set "EXE_RELEASE=%ROOT%target\release\ducktrack-annotator.exe"
set "VENV_PY=%ROOT%..\.venv\Scripts\python.exe"

set "EXE=%EXE_RELEASE%"
if not exist "%EXE%" (
  set "EXE=%EXE_DEBUG%"
)

if not exist "%EXE%" (
  echo [DuckTrack] Annotator exe not found:
  echo %EXE_DEBUG%
  echo %EXE_RELEASE%
  echo.
  echo Build first:
  echo   cd /d "%ROOT%"
  echo   npm run tauri build
  echo   or
  echo   npm run tauri build -- --debug
  echo.
  pause
  exit /b 1
)

if exist "%VENV_PY%" (
  set "DUCKTRACK_BACKEND_PYTHON=%VENV_PY%"
)

start "DuckTrack Annotator" "%EXE%"
exit /b 0
