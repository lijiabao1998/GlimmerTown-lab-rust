@echo off
setlocal
pushd "%~dp0" || exit /b 1
set "mode="
if /i "%~1"=="--smoke" set "mode=--smoke"
if exist "target\debug\glimmer-town-lab-rust.exe" (
    "target\debug\glimmer-town-lab-rust.exe" %mode%
) else (
    cargo run --locked -- %mode%
)
set "rc=%errorlevel%"
popd
if not "%rc%"=="0" echo Glimmer Town exited with code %rc%.
exit /b %rc%
