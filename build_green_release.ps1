$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$TauriRoot = Join-Path $Root "tauri-annotator"
$Python = Join-Path $Root ".venv\Scripts\python.exe"
$ReleaseDir = Join-Path $Root "release-green\DuckTrack-Green"

if (-not (Test-Path $Python)) {
  throw "Python venv not found: $Python"
}

Push-Location $Root
try {
  if (Test-Path (Join-Path $Root "dist")) {
    Remove-Item -LiteralPath (Join-Path $Root "dist") -Recurse -Force
  }
  if (Test-Path (Join-Path $Root "build")) {
    Remove-Item -LiteralPath (Join-Path $Root "build") -Recurse -Force
  }
  & $Python -m PyInstaller `
    --noconfirm `
    --onedir `
    --console `
    --add-data "assets;assets" `
    --collect-submodules ducktrack `
    --hidden-import ducktrack.server `
    --hidden-import ducktrack.recorder `
    --hidden-import ducktrack.capture_client `
    --hidden-import ducktrack.screen_video `
    --hidden-import ducktrack.metadata `
    --hidden-import ducktrack.util `
    --name DuckTrack `
    --icon "assets\duck.ico" `
    main.py
} finally {
  Pop-Location
}

Push-Location $TauriRoot
try {
  npm run tauri:build
} finally {
  Pop-Location
}

if (Test-Path $ReleaseDir) {
  Remove-Item -LiteralPath $ReleaseDir -Recurse -Force
}
New-Item -ItemType Directory -Path $ReleaseDir | Out-Null

$BackendDir = Join-Path $Root "dist\DuckTrack"
$BackendExe = Join-Path $BackendDir "DuckTrack.exe"
$FrontendExe = Join-Path $TauriRoot "target\release\ducktrack-annotator.exe"

if (-not (Test-Path $BackendExe)) {
  throw "Backend exe not found: $BackendExe"
}
if (-not (Test-Path $FrontendExe)) {
  throw "Annotator exe not found: $FrontendExe"
}

Copy-Item -LiteralPath $BackendDir -Destination (Join-Path $ReleaseDir "backend") -Recurse -Force
Copy-Item -LiteralPath $FrontendExe -Destination (Join-Path $ReleaseDir "ducktrack-annotator.exe") -Force
Copy-Item -LiteralPath (Join-Path $Root "README.md") -Destination (Join-Path $ReleaseDir "README.md") -Force -ErrorAction SilentlyContinue
Copy-Item -LiteralPath (Join-Path $Root "LICENSE") -Destination (Join-Path $ReleaseDir "LICENSE") -Force -ErrorAction SilentlyContinue

$StartBat = @'
@echo off
setlocal
set "ROOT=%~dp0"
set "DUCKTRACK_PREFER_NATIVE_BACKEND=1"
set "DUCKTRACK_ALLOW_NATIVE_BACKEND=1"
set "DUCKTRACK_OA_ENABLED=0"
start "DuckTrack Annotator" "%ROOT%ducktrack-annotator.exe"
exit /b 0
'@
Set-Content -LiteralPath (Join-Path $ReleaseDir "start_annotator.bat") -Value $StartBat -Encoding ASCII

$Info = @"
DuckTrack Green Release

Run:
  start_annotator.bat

Files:
  ducktrack-annotator.exe  - desktop UI
  backend\DuckTrack.exe    - local capture backend

Notes:
  - Keep ducktrack-annotator.exe and the backend folder together.
  - Recordings are saved to Documents\DuckTrack_Recordings by default.
  - If Windows security prompts for keyboard/mouse/screenshot access, allow it.
"@
Set-Content -LiteralPath (Join-Path $ReleaseDir "README_GREEN.txt") -Value $Info -Encoding UTF8

Write-Host "Green release created:"
Write-Host $ReleaseDir
