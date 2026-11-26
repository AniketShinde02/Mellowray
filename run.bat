@echo off
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0"

if exist "target\release\mellowray.exe" (
    echo Starting Mellowray Release Build...
    start "" "target\release\mellowray.exe"
) else (
    echo Compiling and running Mellowray...
    cargo run --release
)
