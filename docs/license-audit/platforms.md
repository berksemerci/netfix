# Platforms and toolchains — license audit

> **Historical record.** This audit was made on 2026-11-30 for NetFix 0.7.0 (the egui-based app);
> names, file paths and figures below are those of that release and are kept as audited. NetFix was
> renamed Asbrun in 0.8.0, which no longer embeds egui's fonts. The current state is in
> [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) and `scripts/licensing/reviews.py`.

## Windows GNU/MinGW builds (`build.ps1`) — unofficial

**Status: local developer build only. Not an official NetFix distribution.**
Official Windows packages are built by CI (`.github/workflows/build.yml`) with the MSVC toolchain
(`x86_64-pc-windows-msvc`); their `THIRD_PARTY_NOTICES.txt` and SBOM describe that build. A
`x86_64-pc-windows-gnu` binary produced by `build.ps1` contains additional statically linked code
from the MinGW toolchain that those notices do **not** cover. Anyone who redistributes a GNU
build must ship the notices listed below in addition to `THIRD_PARTY_NOTICES.txt`.

### What a windows-gnu binary links

Checked on 2026-11-30 with rustc 1.100.1 (`x86_64-pc-windows-gnu` host) and WinLibs
`gcc-16.2.0-mingw-w64msvcrt-14.0.0-r3` (GCC 16.2.0, mingw-w64 14.0.0, msvcrt flavour).
rustc finds `x86_64-w64-mingw32-gcc` on `PATH` (added by `build.ps1`) and uses it as the linker,
so the runtime objects come from the **WinLibs installation**, not from the `self-contained`
copies in the Rust toolchain (those are only used when no MinGW gcc is found). rustc passes
(`--print link-args`):

```
-lgcc_eh -l:libpthread.a -lmsvcrt -lmingwex -lmingw32 -lgcc -lmsvcrt -lmingwex
-lkernel32 -luser32 -lshell32 -lwlanapi -lntdll -luserenv -lws2_32 -ldbghelp -lsynchronization
```

plus gcc's default startup files. A linker map (`-Wl,-Map`) / `--trace` of the builds (`netfix`
debug and `netfix-gui` release) shows which archive members actually end up in the binaries
(`netfix-gui` release: crt2.o, crtbegin.o, crtend.o, 1 member of libgcc, 1 of libgcc_eh,
20 of libmingw32, 14 of libmingwex, 74 of libmsvcrt, 0 of libpthread):

| Component | Pulled in | Origin | License |
|---|---|---|---|
| `crt2.o` (process startup, `mainCRTStartup`) | yes | mingw-w64 CRT | ZPL-2.1 / public domain |
| `libmingw32.a` (TLS callbacks, `__main`, SEH helpers, argv, matherr …) | yes (~20 members) | mingw-w64 CRT | ZPL-2.1 / public domain |
| `libmingwex.a` (C99 math: `exp2l`, `log2l`, `ldexp`, `fpclassify` …) | yes | mingw-w64 CRT | ZPL-2.1 / public domain; some math files carry their own permissive notices (e.g. fdlibm/Cephes/gdtoa-derived code) |
| `libmsvcrt.a` (import stubs **and** small code: `ceil`, `fabs`, `pow`, `round`, `__p___initenv` …) | yes | mingw-w64 CRT | ZPL-2.1 / public domain |
| `crtbegin.o` / `crtend.o` (frame registration) | yes | GCC (libgcc) | GPL-3.0-or-later WITH GCC-exception-3.1 |
| `libgcc.a` (`_ctors.o`) | yes | GCC | GPL-3.0-or-later WITH GCC-exception-3.1 |
| `libgcc_eh.a` (`unwind-seh.o`: the `_Unwind_*` unwinder used for Rust panics) | yes | GCC | GPL-3.0-or-later WITH GCC-exception-3.1 |
| `libpthread.a` (winpthreads) | **no** members pulled in (no `pthread_*` symbols) | mingw-w64 winpthreads | MIT-style + BSD-3-Clause-style notices |
| `msvcrt.dll` | imported dynamically (Windows system DLL, not shipped) | Microsoft | — |

Integer/`chkstk` helpers such as `__udivti3` and `___chkstk_ms` come from Rust's own
`compiler_builtins` (already in the inventory), not from libgcc. The binaries import no MinGW
DLLs (`libgcc_s_seh-1.dll`, `libwinpthread-1.dll`, `libstdc++-6.dll`): `objdump -p` lists only
Windows system DLLs, and `python scripts/check_linkage.py windows target/release/netfix-gui.exe
target/release/netfix.exe` (with `OBJDUMP` pointing at WinLibs' `objdump.exe`) passes:

```
netfix-gui.exe: api-ms-win-core-synch-l1-2-0, imm32, ntdll, uxtheme, ADVAPI32, GDI32, KERNEL32,
                msvcrt, OPENGL32, USER32, bcryptprimitives, dwmapi, ole32, shell32
netfix.exe:     KERNEL32, msvcrt, ntdll, api-ms-win-core-synch-l1-2-0
```

(The binaries contain the string `libgcc_s_dw2-1.dll`: `crtbegin.o` probes for that DLL at
startup with `GetModuleHandle`; it is not an import.)

### License obligations for a GNU build

- **GCC runtime (crtbegin/crtend, libgcc, libgcc_eh):** GPL-3.0-or-later with the
  [GCC Runtime Library Exception 3.1](https://www.gnu.org/licenses/gcc-exception-3.1.html). The
  exception lets the combined "Target Code" be distributed under terms of your choice when it was
  produced by an "Eligible Compilation Process" (no GPL-incompatible software in the
  compilation; rustc/LLVM are Apache-2.0/MIT and qualify). No source-offer obligation; including
  the exception text with the notices is good practice.
- **mingw-w64 CRT (crt2.o, libmingw32, libmingwex, libmsvcrt):** mostly Zope Public License 2.1
  and public domain, see `COPYING.MinGW-w64-runtime.txt` in the mingw-w64 sources. ZPL-2.1
  §2 requires binary redistributions to **reproduce the copyright notice, conditions and
  disclaimer** in the documentation, and some files carry their own permissive notices that must
  be kept too.
- **winpthreads:** not linked today. If a future change pulls it in (a dependency calling
  `pthread_*`, or `-l:libpthread.a` members appearing in the map), its MIT/BSD-style notices
  (`mingw-w64-libraries/winpthreads/COPYING`) must be shipped as well.

Because NetFix only publishes MSVC builds, these texts are not part of `THIRD_PARTY_NOTICES.txt`.
Someone redistributing a GNU build must append them (taken from the exact WinLibs/mingw-w64
version used) or use the official MSVC packages.

### Crate set: windows-gnu vs windows-msvc

`cargo metadata --filter-platform` for both triples (normal dependencies reachable from `netfix`)
gives 141 crates each; the only difference is the `windows-targets` import-library crate:

| `x86_64-pc-windows-gnu` | `x86_64-pc-windows-msvc` |
|---|---|
| `windows_x86_64_gnu 0.52.6` (MIT OR Apache-2.0) | `windows_x86_64_msvc 0.52.6` (MIT OR Apache-2.0) |

Same license, same authors; the crates only carry import libraries. No separate GNU inventory is
generated — the third-party crate notices of the Windows package apply to a GNU build as well,
except for that one crate name and the MinGW/GCC runtime above.

### For comparison: the official MSVC build

An `x86_64-pc-windows-msvc` binary links Microsoft's C runtime instead: small static startup
objects from the Visual C++ runtime libraries plus dynamic imports of `VCRUNTIME140.dll` and the
Universal CRT (`api-ms-win-crt-*.dll`); panics unwind through SEH, so no libgcc code is
involved. These are Microsoft redistributable components under the Visual Studio license and
need no notice in NetFix's package. `scripts/check_linkage.py` allows exactly these runtime DLLs
plus Windows system DLLs, and CI runs it (with `dumpbin /dependents`) on every packaged binary.
Not verified locally (no MSVC toolchain on the audit machine); CI is the check.
