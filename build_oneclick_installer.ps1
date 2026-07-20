$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$ReleaseRoot = Join-Path $Root "release-green"
$GreenDir = Join-Path $ReleaseRoot "DuckTrack-Green"
$GreenZip = Join-Path $ReleaseRoot "DuckTrack-Green.zip"
$StageDir = Join-Path $ReleaseRoot "oneclick-stage"
$OutputExe = Join-Path $ReleaseRoot "DuckTrack-OneClick.exe"
$SedPath = Join-Path $ReleaseRoot "DuckTrack-OneClick.sed"

if (-not (Test-Path $GreenDir)) {
  throw "Green release folder not found: $GreenDir"
}

if (Test-Path $GreenZip) {
  Remove-Item -LiteralPath $GreenZip -Force
}
Compress-Archive -LiteralPath $GreenDir -DestinationPath $GreenZip -Force

if (Test-Path $StageDir) {
  Remove-Item -LiteralPath $StageDir -Recurse -Force
}
New-Item -ItemType Directory -Path $StageDir | Out-Null
Copy-Item -LiteralPath $GreenZip -Destination (Join-Path $StageDir "DuckTrack-Green.zip") -Force

$RunnerBat = @'
@echo off
setlocal EnableExtensions
set "APPBASE=%LOCALAPPDATA%"
set "APPDIR=%APPBASE%\DuckTrack-Green"
set "ZIP=%~dp0DuckTrack-Green.zip"

if not exist "%ZIP%" (
  echo DuckTrack-Green.zip not found.
  pause
  exit /b 1
)

if not exist "%ProgramFiles(x86)%\Microsoft\EdgeWebView\Application" (
  if not exist "%ProgramFiles%\Microsoft\EdgeWebView\Application" (
    echo Microsoft Edge WebView2 Runtime may be missing.
    echo If DuckTrack does not open, install WebView2 Runtime from Microsoft.
    echo.
  )
)

if exist "%APPDIR%" (
  rmdir /s /q "%APPDIR%" >nul 2>nul
)

powershell -NoProfile -ExecutionPolicy Bypass -Command "Expand-Archive -LiteralPath '%ZIP%' -DestinationPath '%APPBASE%' -Force"
if errorlevel 1 (
  echo Failed to extract DuckTrack.
  pause
  exit /b 1
)

if not exist "%APPDIR%\start_annotator.bat" (
  echo Extracted DuckTrack is incomplete:
  echo %APPDIR%
  pause
  exit /b 1
)

start "DuckTrack Annotator" "%APPDIR%\start_annotator.bat"
exit /b 0
'@
Set-Content -LiteralPath (Join-Path $StageDir "run_ducktrack.bat") -Value $RunnerBat -Encoding ASCII

$StageDirForSed = $StageDir.TrimEnd('\') + "\"
$OutputExeEscaped = $OutputExe

$Sed = @"
[Version]
Class=IEXPRESS
SEDVersion=3

[Options]
PackagePurpose=InstallApp
ShowInstallProgramWindow=0
HideExtractAnimation=1
UseLongFileName=1
InsideCompressed=0
CAB_FixedSize=0
CAB_ResvCodeSigning=0
RebootMode=N
InstallPrompt=
DisplayLicense=
FinishMessage=
TargetName=$OutputExeEscaped
FriendlyName=DuckTrack
AppLaunched=run_ducktrack.bat
PostInstallCmd=<None>
AdminQuietInstCmd=
UserQuietInstCmd=
SourceFiles=SourceFiles

[Strings]
FILE0="DuckTrack-Green.zip"
FILE1="run_ducktrack.bat"

[SourceFiles]
SourceFiles0=$StageDirForSed

[SourceFiles0]
%FILE0%=
%FILE1%=
"@
Set-Content -LiteralPath $SedPath -Value $Sed -Encoding ASCII

& "$env:SystemRoot\System32\iexpress.exe" /N $SedPath

if (-not (Test-Path $OutputExe)) {
  throw "IExpress did not create: $OutputExe"
}

Get-Item $OutputExe | Select-Object FullName,Length,LastWriteTime
