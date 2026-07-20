@echo off
setlocal

set "ROOT=%~dp0"
set "EXE=%ROOT%tauri-annotator\target\release\ducktrack-annotator.exe"
set "VENV_PY=%ROOT%.venv\Scripts\python.exe"

if not exist "%EXE%" (
  echo [DuckTrack] Release annotator not found:
  echo %EXE%
  echo.
  echo Build it first:
  echo   cd /d "%ROOT%tauri-annotator"
  echo   npm run tauri build
  echo.
  pause
  exit /b 1
)

if exist "%VENV_PY%" (
  set "DUCKTRACK_BACKEND_PYTHON=%VENV_PY%"
)

start "DuckTrack Annotator" "%EXE%"
exit /b 0
