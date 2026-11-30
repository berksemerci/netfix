# Third-Party Notices

NetFix is released under the [MIT License](LICENSE). The downloadable packages (Windows, macOS and
Linux) also contain third-party Rust crates that are compiled into the `netfix-gui` and `netfix`
binaries, plus the parts of the Rust standard library and runtime that the compiler links into
every Rust program, each distributed under its own license.

## Where to find the full license texts

The exact list of components — with versions, platforms and the complete license texts shipped by
each crate — is generated from `cargo metadata` by
[`scripts/third_party.py`](scripts/third_party.py) and stored in
[`third_party/notices.json`](third_party/notices.json). It only lists crates that are linked into
the binaries (no build-time, test-only or procedural-macro crates). You can read it:

- **In the app:** sidebar › *About* › *Open source licenses* (works offline — the inventory is
  embedded in the binary)
- **On the release page:** `netfix-<version>-<platform>-THIRD_PARTY_NOTICES.txt`
- **Inside each package:** `THIRD_PARTY_NOTICES.txt`, next to `LICENSE`

When a crate does not ship the text of the license NetFix uses it under, the standard text from
the [SPDX License List](https://spdx.org/licenses/) is added. These texts are stored in
[`licenses/`](licenses/).

## License policy

The build workflow regenerates the inventory on every build (`scripts/third_party.py --check`) and
**fails**, listing every problem, if the inventory is out of date or a component breaks the policy:

- **Allowed licenses:** `MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `0BSD`,
  `Unicode-3.0`, `BSL-1.0`, `CC0-1.0`, `OFL-1.1`. No weak or strong copyleft (MPL, LGPL, GPL, …).
- **Choice between alternatives:** when an expression offers alternatives (`MIT OR Apache-2.0`),
  NetFix uses the component under MIT if offered, otherwise Apache-2.0, otherwise the first allowed
  alternative. The choice is recorded in the component's note (“Used under MIT.”).
- **Explicit exceptions:** an expression that contains a copyleft alternative, a `LicenseRef-*`
  or any license outside the allowed list fails unless the crate is listed — with its exact
  expression, the license used and a justification — in the `EXCEPTIONS` table of the script. An
  entry whose expression no longer matches, or whose crate is gone, also fails.
- A crate **without license metadata**, or without any license text, always fails.
- Crates that build or link **native code** (a `links` key, a `cc` / `cmake` / `bindgen` /
  `pkg-config` build dependency, or prebuilt libraries) and crates that **bundle third-party
  material** under other licenses must be reviewed in the script (`NATIVE_REVIEW`, `BUNDLED`).

### Exceptions

| Crate | License expression | Used under | Why |
|---|---|---|---|
| `self_cell` | `Apache-2.0 OR GPL-2.0-only` | `Apache-2.0` | Dual-licensed; NetFix takes the Apache-2.0 option. The GPL text is not shipped. |
| `epaint_default_fonts` | `(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0` | `MIT AND OFL-1.1 AND Ubuntu-font-1.0` | The Ubuntu Light font is embedded unmodified; the Ubuntu Font Licence 1.0 allows redistributing unmodified fonts bundled with any software. |

### Bundled third-party material

No crate bundles third-party material under another license into the binaries. The check fails
if a linked crate ships a GPL-family license text that isn't explained here.

NetFix 0.6.0 dropped winit's native Wayland backend. It pulled in `wayland-protocols-plasma`,
which bundles KDE protocol files under LGPL-2.1. On Linux the app now uses X11, which runs
through XWayland on Wayland desktops.

### Native code

No third-party C, C++, Objective-C or assembly sources are compiled into the binaries. The crates
that could build or link native code were reviewed:

| Crate | Platform | Finding |
|---|---|---|
| `objc-sys` | macOS | Links the system `libobjc`. Its own `exception.m` is compiled only with the `unstable-exception` feature, which is off. |
| `wayland-backend` | Linux | Loads the system `libwayland-client` at runtime. Its own `log_shim.c` is compiled only with the `log` feature, which is off. |
| `wayland-sys`, `x11-dl`, `smithay-client-toolkit` | Linux | `pkg-config` build dependency only; the X11 / Wayland libraries are loaded at runtime from the system. Wayland is used only for clipboard access. |
| `windows_x86_64_msvc` | Windows | Ships a generated import library for Windows system DLLs, covered by the crate's MIT OR Apache-2.0 license. |

The script lists these crates on every run and fails when a new one appears.

## Overview

The table lists the main components by role; the generated inventory has the complete list
(130 components on Windows, 149 on macOS and 160 on Linux).

### Rust runtime (all platforms)

`rustc` statically links parts of the Rust toolchain into every binary. `cargo metadata` does not
list them, so the inventory adds them explicitly:

| Component | License |
|---|---|
| Rust standard library (`std`, `core`, `alloc`, …), including its internal copies of `hashbrown`, `libc`, `memchr`, `miniz_oxide`, `addr2line`, `gimli`, `object`, `rustc-demangle`, … | MIT OR Apache-2.0 — **used under MIT** |
| `compiler-builtins`, including portions of LLVM compiler-rt | MIT OR Apache-2.0 — **used under MIT**; the LLVM-derived parts are Apache-2.0 WITH LLVM-exception (text included) |

### User interface (all platforms)

| Component | License |
|---|---|
| egui, eframe, epaint, emath, ecolor, egui-winit, egui_glow, egui-wgpu | MIT OR Apache-2.0 |
| winit (windowing), dpi | Apache-2.0 / Apache-2.0 AND MIT |
| glow (OpenGL bindings) | MIT OR Apache-2.0 OR Zlib |
| glutin, glutin_egl_sys / glutin_glx_sys / glutin_wgl_sys | Apache-2.0 |
| glutin-winit | MIT |
| wgpu, wgpu-core, wgpu-hal, wgpu-types, naga | MIT OR Apache-2.0 |
| AccessKit (accessibility) | MIT OR Apache-2.0 |
| arboard (clipboard) | MIT OR Apache-2.0 |
| skrifa, read-fonts, font-types, harfrust (font loading and shaping) | MIT OR Apache-2.0 / MIT |
| vello_cpu, vello_common, peniko, kurbo, color | Apache-2.0 OR MIT |
| image, png, zune-jpeg, tiff, moxcms | MIT OR Apache-2.0 / MIT / BSD-3-Clause OR Apache-2.0 |
| self_cell | Apache-2.0 OR GPL-2.0-only — **used under Apache-2.0** (see [Exceptions](#exceptions)) |

### Fonts bundled in egui (`epaint_default_fonts`, all platforms)

The fonts are embedded in the binaries; their license files are part of the notices.

| Font | License |
|---|---|
| Ubuntu Light | Ubuntu Font Licence 1.0 (`Ubuntu-font-1.0`) |
| Noto Emoji | SIL Open Font License 1.1 (`OFL-1.1`) |
| Hack (incl. DejaVu and Bitstream Vera parts) | MIT; Bitstream Vera license; DejaVu changes public domain |
| emoji-icon-font / egui-icons | MIT |

### Command line and core

| Component | License |
|---|---|
| clap, clap_builder, clap_lex, anstyle, strsim | MIT OR Apache-2.0 / MIT |
| anyhow | MIT OR Apache-2.0 |
| serde, serde_json | MIT OR Apache-2.0 |
| chrono, iana-time-zone | MIT OR Apache-2.0 |
| unicode-ident, unicode-properties | (MIT OR Apache-2.0) AND Unicode-3.0 |
| hashbrown, indexmap, smallvec, parking_lot, log, tracing | MIT OR Apache-2.0 / MIT |
| miniz_oxide, flate2, zlib-rs, adler2 | MIT OR Zlib OR Apache-2.0 / Zlib / 0BSD OR MIT OR Apache-2.0 |
| libloading | ISC |

### Platform bindings

| Platform | Component | License |
|---|---|---|
| Windows | windows-sys, windows-targets, windows-link | MIT OR Apache-2.0 |
| Windows | clipboard-win, error-code | BSL-1.0 |
| macOS | objc2, objc2-foundation, objc2-app-kit, block2 and related crates | MIT / Zlib OR Apache-2.0 OR MIT |
| macOS | core-foundation, core-graphics, cgl | MIT OR Apache-2.0 |
| Linux | x11-dl, x11rb (X11); wayland-client, smithay-clipboard, calloop (Wayland clipboard support only) | MIT |
| Linux | x11rb, x11-dl, xkbcommon-dl, xkeysym | MIT OR Apache-2.0 / MIT |
| Linux | rustix, linux-raw-sys | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| Linux | wl-clipboard-rs, libc | MIT OR Apache-2.0 |

## System libraries, not redistributed

The binaries are linked dynamically against each operating system's C runtime. These libraries
are part of the operating system (or its standard runtime) and are **not shipped** in the packages:

- **Windows** (`x86_64-pc-windows-msvc`): the Universal C Runtime (UCRT) and the Visual C++
  runtime (`vcruntime140.dll`), and the Win32 system DLLs (`kernel32`, `user32`, `ws2_32`,
  `iphlpapi`, `wlanapi`, …).
- **Linux** (`x86_64-unknown-linux-gnu`): glibc (`libc`, `libm`, `libpthread`, `libdl`) and
  `libgcc_s` (stack unwinding).
- **macOS**: `libSystem` (C library, math, threads), `libobjc` and the system frameworks.

## System tools and fonts

NetFix also uses each operating system's own libraries, tools and fonts at runtime. They are part of the
operating system, are **not redistributed** with NetFix and are not covered by these notices —
for example Windows' Segoe UI / Consolas fonts, the Win32 system DLLs (such as `wlanapi.dll`) and
built-in tools such as `ipconfig` and `netsh`; the macOS system frameworks (AppKit, Foundation,
CoreFoundation, OpenGL), fonts and tools such as `networksetup`; and on Linux the X11, Wayland,
xkbcommon and OpenGL/EGL libraries, which are loaded dynamically, the system fonts, and tools such
as NetworkManager (`nmcli`) or systemd-resolved where available.

## Copyleft components

**The packages contain no GPL, LGPL, AGPL or MPL code on any platform.** The release workflow
enforces this. Dual-licensed crates that also offer a copyleft license (currently `self_cell`)
are used under their permissive license and must be listed in the [exceptions](#exceptions)
table.

## Verifying downloads

Every release has a `netfix-<version>-SHA256SUMS.txt` file with the SHA-256 checksum of each
release asset (all packages and `THIRD_PARTY_NOTICES.txt` files) in the standard `sha256sum`
format (`<hash>  <file name>`). Download it next to the files and run:

```sh
sha256sum -c --ignore-missing netfix-<version>-SHA256SUMS.txt      # Linux
shasum -a 256 -c --ignore-missing netfix-<version>-SHA256SUMS.txt  # macOS
```

On Windows (PowerShell), compare the result with the matching line of the file:

```powershell
(Get-FileHash .\netfix-<version>-windows-x86_64.zip -Algorithm SHA256).Hash.ToLower()
```

Builds of other commits carry a per-platform `.sha256` file in their workflow artifacts.

## Trademarks

Windows is a trademark of Microsoft Corporation. macOS is a trademark of Apple Inc. Linux® is the
registered trademark of Linus Torvalds. Wi-Fi® is a registered trademark of the Wi-Fi Alliance.
Google Public DNS is a trademark of Google LLC. OpenDNS is a trademark of Cisco Systems, Inc.
Buy Me a Coffee is a trademark of its owner. Other product names are trademarks of their
respective owners and are used only to describe compatibility.

NetFix is an independent project and is not affiliated with, endorsed or sponsored by Microsoft,
Apple, Google, Cisco or the Wi-Fi Alliance.
