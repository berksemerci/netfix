# Third-Party Notices

NetFix is released under the [MIT License](LICENSE). The downloadable packages (Windows, macOS and
Linux) also contain third-party Rust crates that are compiled into the `netfix-gui` and `netfix`
binaries, each distributed under its own license.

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

When a crate does not ship a license file, the standard text of its license from the
[SPDX License List](https://spdx.org/licenses/) is used. These texts are stored in
[`licenses/`](licenses/).

The build workflow regenerates the inventory on every build and **fails** if it is out of date, if a
component has no license, or if its license does not allow a permissive choice (GPL, LGPL, AGPL,
SSPL, unknown, …).

## Overview

The table lists the main components by role; the generated inventory has the complete list
(about 130 crates on Windows, 150 on macOS and 170 on Linux).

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
| self_cell | Apache-2.0 OR GPL-2.0-only — **used under Apache-2.0** |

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
| Linux | wayland-client, wayland-protocols, smithay-client-toolkit, smithay-clipboard, calloop | MIT |
| Linux | x11rb, x11-dl, xkbcommon-dl, xkeysym | MIT OR Apache-2.0 / MIT |
| Linux | rustix, linux-raw-sys | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| Linux | wl-clipboard-rs, libc | MIT OR Apache-2.0 |

## System libraries and fonts

NetFix uses each operating system's own libraries and fonts at runtime. They are part of the
operating system, are **not redistributed** with NetFix and are not covered by these notices —
for example Windows' Segoe UI / Consolas fonts, the Win32 system DLLs (such as `wlanapi.dll`) and
built-in tools such as `ipconfig` and `netsh`; the macOS system frameworks (AppKit, Foundation,
CoreFoundation, OpenGL), fonts and tools such as `networksetup`; and on Linux the X11, Wayland,
xkbcommon and OpenGL/EGL libraries, which are loaded dynamically, the system fonts, and tools such
as NetworkManager (`nmcli`) or systemd-resolved where available.

## Copyleft components

The packages contain **no GPL, LGPL or AGPL code**. This is enforced in CI: the build fails if a
component's license expression has no permissive option. Dual-licensed crates that also offer a
copyleft license (currently `self_cell`: Apache-2.0 OR GPL-2.0-only) are used under their
permissive license. No MPL-2.0 (weak, file-level copyleft) crates are included at present; if one
is added, the script lists it and records where its source code is available.

## Trademarks

Windows is a trademark of Microsoft Corporation. macOS is a trademark of Apple Inc. Linux® is the
registered trademark of Linus Torvalds. Wi-Fi® is a registered trademark of the Wi-Fi Alliance.
Google Public DNS is a trademark of Google LLC. OpenDNS is a trademark of Cisco Systems, Inc.
Buy Me a Coffee is a trademark of its owner. Other product names are trademarks of their
respective owners and are used only to describe compatibility.

NetFix is an independent project and is not affiliated with, endorsed or sponsored by Microsoft,
Apple, Google, Cisco or the Wi-Fi Alliance.
