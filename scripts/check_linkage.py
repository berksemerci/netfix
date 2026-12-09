#!/usr/bin/env python3
"""Check that Asbrun release binaries only link operating-system libraries.

    python scripts/check_linkage.py <windows|linux|macos> <binary>...

Lists the dynamic dependencies of each binary (printed to the build log) and
fails if one is not on the platform's allow-list below. A new entry means a
library Asbrun would have to ship or document (and possibly license) itself, so
it needs a review before it is added here.

Tools: Windows `dumpbin /dependents` (MSVC developer shell) or `objdump -p`
(MinGW/binutils); Linux `readelf -d`; macOS `otool -L` and `lipo -archs` (the
macOS binaries must be universal: x86_64 + arm64). Override a tool's path with
the DUMPBIN, OBJDUMP, READELF, OTOOL or LIPO environment variable.

Python 3.9+, standard library only.
"""

from __future__ import annotations

import fnmatch
import os
import re
import shutil
import subprocess
import sys
from typing import List, Optional, Sequence

# Patterns are matched case-insensitively against the DLL name (Windows) or
# exactly against the NEEDED soname (Linux) / load path (macOS).
ALLOWED = {
    "windows": [
        # Windows system DLLs (part of every supported Windows version).
        "kernel32.dll", "user32.dll", "gdi32.dll", "opengl32.dll", "advapi32.dll",
        "shell32.dll", "wlanapi.dll", "ole32.dll", "oleaut32.dll", "imm32.dll",
        "uxtheme.dll", "dwmapi.dll", "ntdll.dll", "bcrypt.dll", "bcryptprimitives.dll",
        "ws2_32.dll", "userenv.dll", "comctl32.dll", "shcore.dll", "shlwapi.dll",
        "propsys.dll", "winmm.dll", "dbghelp.dll", "iphlpapi.dll", "secur32.dll",
        "crypt32.dll", "version.dll", "setupapi.dll", "powrprof.dll",
        # UI Automation (accessibility, via accesskit_windows) and DirectWrite
        # (system font lookup, via fontique): both part of Windows.
        "uiautomationcore.dll", "dwrite.dll",
        # API sets, incl. the Universal CRT (part of Windows 10+).
        "api-ms-win-*.dll",
        # The Windows system C runtime (GNU builds only).
        "msvcrt.dll",
        # Visual C++ runtime (MSVC builds). Microsoft redistributable; ships
        # with Windows and the VC++ redistributable, not with Asbrun.
        "vcruntime140.dll", "vcruntime140_1.dll",
    ],
    "linux": [
        # glibc and the GCC unwinder: present on every glibc-based distribution.
        "libc.so.6", "libm.so.6", "libdl.so.2", "libpthread.so.0", "librt.so.1",
        "libgcc_s.so.1", "ld-linux-x86-64.so.2",
    ],
    "macos": [
        "/usr/lib/libSystem.B.dylib", "/usr/lib/libobjc.A.dylib",
        "/usr/lib/libiconv.2.dylib", "/usr/lib/libresolv.9.dylib", "/usr/lib/libc++.1.dylib",
        "/System/Library/Frameworks/*.framework/*",
    ],
}
MACOS_ARCHS = {"x86_64", "arm64"}


class LinkageError(Exception):
    pass


def tool(env: str, *names: str) -> Optional[str]:
    if os.environ.get(env):
        return os.environ[env]
    for name in names:
        found = shutil.which(name)
        if found:
            return found
    return None


def run(cmd: Sequence[str]) -> str:
    proc = subprocess.run(cmd, capture_output=True, text=True, errors="replace")
    if proc.returncode != 0:
        raise LinkageError(f"`{' '.join(cmd)}` failed ({proc.returncode}): {proc.stderr.strip()}")
    return proc.stdout


# ---------------------------------------------------------------- parsers
def parse_dumpbin(out: str) -> List[str]:
    """DLL names from `dumpbin /dependents` (normal and delay-load sections)."""
    deps, inside = [], False
    for line in out.splitlines():
        s = line.strip()
        if s.startswith("Image has the following") and "dependencies" in s:
            inside = True
        elif inside and s.lower().endswith(".dll"):
            deps.append(s)
        elif inside and s == "Summary":
            inside = False
    return unique(deps)


def parse_objdump_pe(out: str) -> List[str]:
    """DLL names from `objdump -p` on a PE file (imports and delay imports)."""
    return unique(m.group(1).strip() for m in re.finditer(r"DLL Name:\s*(\S+)", out))


def parse_readelf(out: str) -> List[str]:
    return unique(re.findall(r"\(NEEDED\)\s+Shared library:\s*\[([^\]]+)\]", out))


def parse_otool(out: str) -> List[str]:
    """Load commands from `otool -L` (all architectures of a universal binary)."""
    deps = []
    for line in out.splitlines():
        if line.startswith(("\t", " ")) and line.strip():
            deps.append(re.sub(r"\s+\(compatibility version.*$", "", line.strip()))
    return unique(deps)


def unique(items) -> List[str]:
    seen, out = set(), []
    for i in items:
        key = i.lower()
        if key not in seen:
            seen.add(key)
            out.append(i)
    return out


def disallowed(platform: str, deps: Sequence[str]) -> List[str]:
    pats = ALLOWED[platform]
    if platform == "windows":
        return [d for d in deps if not any(fnmatch.fnmatch(d.lower(), p) for p in pats)]
    return [d for d in deps if not any(fnmatch.fnmatchcase(d, p) for p in pats)]


# ---------------------------------------------------------------- per platform
def dependencies(platform: str, binary: str) -> List[str]:
    if platform == "windows":
        dumpbin = tool("DUMPBIN", "dumpbin")
        if dumpbin:
            return parse_dumpbin(run([dumpbin, "/nologo", "/dependents", binary]))
        objdump = tool("OBJDUMP", "objdump", "x86_64-w64-mingw32-objdump", "llvm-objdump")
        if objdump:
            return parse_objdump_pe(run([objdump, "-p", binary]))
        raise LinkageError("neither dumpbin nor objdump found (set DUMPBIN or OBJDUMP)")
    if platform == "linux":
        readelf = tool("READELF", "readelf")
        if not readelf:
            raise LinkageError("readelf not found (set READELF)")
        out = run([readelf, "-d", binary])
        if "There is no dynamic section" in out:
            return []
        return parse_readelf(out)
    if platform == "macos":
        lipo = tool("LIPO", "lipo")
        if not lipo:
            raise LinkageError("lipo not found (set LIPO)")
        archs = set(run([lipo, "-archs", binary]).split())
        if archs != MACOS_ARCHS:
            raise LinkageError(f"{binary}: architectures {sorted(archs)}, expected "
                               f"{sorted(MACOS_ARCHS)} (universal binary)")
        otool = tool("OTOOL", "otool")
        if not otool:
            raise LinkageError("otool not found (set OTOOL)")
        return parse_otool(run([otool, "-L", binary]))
    raise LinkageError(f"unknown platform {platform!r}")


def main(argv: Optional[List[str]] = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    if len(args) < 2 or args[0] not in ALLOWED:
        print(__doc__.strip().split("\n\n")[1], file=sys.stderr)
        return 2
    platform, binaries = args[0], args[1:]
    failures = []
    for binary in binaries:
        if not os.path.isfile(binary):
            failures.append(f"{binary}: file not found")
            continue
        try:
            deps = dependencies(platform, binary)
        except LinkageError as exc:
            failures.append(str(exc))
            continue
        bad = disallowed(platform, deps)
        print(f"{binary}: {len(deps)} dynamic dependencies")
        for d in deps:
            print(f"  {'NOT ALLOWED  ' if d in bad else ''}{d}")
        failures += [f"{binary}: links {d}, which is not an allowed {platform} system library"
                     for d in bad]
    if failures:
        print("\nlinkage check FAILED:", file=sys.stderr)
        for f in failures:
            print(f"  - {f}", file=sys.stderr)
        if any("not an allowed" in f for f in failures):
            print("A non-system library would have to be shipped and licensed with Asbrun. "
                  "Review it, then extend ALLOWED in scripts/check_linkage.py if it is an OS "
                  "library.", file=sys.stderr)
        return 1
    print(f"linkage check passed ({platform}, {len(binaries)} binaries)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
