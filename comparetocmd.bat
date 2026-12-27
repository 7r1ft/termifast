@echo off
setlocal

echo.
echo  ========================================
echo    TermiFast vs cmd.exe Benchmark
echo  ========================================
echo.

set "TF="
if exist "%~dp0termifast.exe" set "TF=%~dp0termifast.exe"
if not defined TF if exist "%~dp0target\release\termifast.exe" set "TF=%~dp0target\release\termifast.exe"
if not defined TF if exist "%LOCALAPPDATA%\TermiFast\termifast.exe" set "TF=%LOCALAPPDATA%\TermiFast\termifast.exe"
if not defined TF (
    for /f "delims=" %%i in ('where termifast.exe 2^>nul') do (
        if not defined TF set "TF=%%i"
    )
)

if not defined TF (
    echo  [ERROR] Could not find termifast.exe!
    echo  Place termifast.exe next to this script or build it with:
    echo    cargo build --release
    echo.
    pause
    exit /b 1
)

if not exist "%TF%" (
    echo  [ERROR] Resolved path does not exist: "%TF%"
    echo.
    pause
    exit /b 1
)

set "RUNS=30"
if not "%~1"=="" set "RUNS=%~1"

echo  Target: %TF%
echo  Runs:   %RUNS% cold invocations of /c "echo ok"
echo  Warming up OS cache...
echo.

powershell -NoProfile -Command ^
  "$tf = '%TF%'; $runs = %RUNS%; " ^
  "& $tf /c 'echo ok' | Out-Null; " ^
  "& cmd.exe /c 'echo ok' | Out-Null; " ^
  "$t1 = (Measure-Command { 1..$runs | ForEach-Object { & $tf /c 'echo ok' | Out-Null } }).TotalMilliseconds; " ^
  "$t2 = (Measure-Command { 1..$runs | ForEach-Object { & cmd.exe /c 'echo ok' | Out-Null } }).TotalMilliseconds; " ^
  "$a1 = $t1 / $runs; $a2 = $t2 / $runs; " ^
  "Write-Host ('  Shell          Total (ms)   Avg/Run (ms)'); " ^
  "Write-Host ('  -------------  ----------   ------------'); " ^
  "Write-Host ('  termifast.exe  {0,10:N1}   {1,12:N2}' -f $t1, $a1); " ^
  "Write-Host ('  cmd.exe        {0,10:N1}   {1,12:N2}' -f $t2, $a2); " ^
  "Write-Host ''; " ^
  "if ($a1 -lt $a2) { " ^
  "  $pct = (($a2 - $a1) / $a2) * 100; " ^
  "  Write-Host ('  Result: termifast is {0:N1}%% faster than cmd.exe' -f $pct) -ForegroundColor Green " ^
  "} else { " ^
  "  $pct = (($a1 - $a2) / $a2) * 100; " ^
  "  Write-Host ('  Result: cmd.exe was {0:N1}%% faster on this run (try again)' -f $pct) -ForegroundColor Yellow " ^
  "}"

echo.
pause
