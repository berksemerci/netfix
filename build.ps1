# Builds netfix on Windows with the Rust GNU toolchain.
# The GNU toolchain needs MinGW's dlltool/as for the GUI dependencies:
#   winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --exact
#
# LOCAL DEVELOPER BUILD ONLY - NOT AN OFFICIAL NETFIX DISTRIBUTION.
# Official Windows releases are built by CI with the MSVC toolchain
# (x86_64-pc-windows-msvc) and ship THIRD_PARTY_NOTICES.txt for that build.
# A windows-gnu binary additionally contains statically linked code from the
# MinGW toolchain: the mingw-w64 CRT startup and runtime (crt2.o, libmingw32,
# libmingwex, libmsvcrt: ZPL-2.1 / public domain / other permissive notices)
# and GCC's runtime (crtbegin/crtend, libgcc, libgcc_eh: GPL-3.0 with the GCC
# Runtime Library Exception). Whoever redistributes such a build must add the
# notices for those components; THIRD_PARTY_NOTICES.txt does not cover them.
# Details: docs/license-audit/platforms.md (GNU/MinGW section).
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
