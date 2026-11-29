# Builds netfix on Windows with the Rust GNU toolchain.
# The GNU toolchain needs MinGW's dlltool/as for the GUI dependencies:
#   winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --exact
param([switch]$Debug)

# Note: no $ErrorActionPreference = "Stop" — cargo writes progress to stderr,
# which Windows PowerShell 5.1 would treat as a terminating error.
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$mingw = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages" -Directory -Filter "BrechtSanders.WinLibs.POSIX.MSVCRT*" -ErrorAction SilentlyContinue |
    ForEach-Object { Join-Path $_.FullName "mingw64\bin" } |
    Where-Object { Test-Path (Join-Path $_ "dlltool.exe") } |
    Select-Object -First 1

if (-not $mingw) {
    Write-Host "WinLibs MinGW not found. Install it with: winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --exact" -ForegroundColor Red
    exit 1
}
$env:Path = "$cargoBin;$mingw;$env:Path"

if ($Debug) { cargo build } else { cargo build --release }
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$dir = if ($Debug) { "target\debug" } else { "target\release" }
Write-Host "`nDone:" -ForegroundColor Green
Write-Host "  $dir\netfix-gui.exe  (desktop app)"
Write-Host "  $dir\netfix.exe      (command line)"
