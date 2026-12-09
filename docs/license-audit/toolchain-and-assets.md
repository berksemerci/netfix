# License audit: Rust toolchain, embedded fonts and repository assets

> **Historical record.** This audit was made on 2026-11-30 for NetFix 0.7.0 (the egui-based app);
> names, file paths and figures below are those of that release and are kept as audited. NetFix was
> renamed Asbrun in 0.8.0, which no longer embeds egui's fonts (`licenses/fonts/`, referenced below, was removed). The current state is in
> [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) and `scripts/licensing/reviews.py`.

Audit date: 2026-11-30. Scope: what the Rust toolchain links into NetFix binaries, the fonts compiled into
them through `epaint_default_fonts` 0.37.0, the system fonts loaded at runtime, and the artwork and
screenshots in this repository. NetFix's own crates.io dependencies are covered elsewhere (`scripts/third_party.py`).

Machine-readable result: [`third_party/manual.json`](../../third_party/manual.json). Verbatim license texts:
`licenses/rust/1.100.1/` and `licenses/fonts/`.

## Summary

| # | Finding | Kind |
|---|---------|------|
| 1 | The Ubuntu Light and Noto Emoji copyright lines (`Copyright 2011 Canonical Ltd.`, `Copyright 2013 Google Inc. All Rights Reserved.`) are missing from `THIRD_PARTY_NOTICES.md` and `third_party/notices.json`. UFL 1.0 condition 1 and OFL 1.1 condition 2 require the copyright notice *and* the licence with every copy. The license files shipped by the crate have no copyright line, and the font's own metadata is inside the executable, where users cannot easily see it. The v0.5.0 and v0.6.0 packages are affected. | **Compliance gap** (fixed once the generator prints the `copyright` lines from `manual.json`) |
| 2 | 39 of the 650 glyphs in `emoji-icon-font.ttf` have outlines identical to icons in **IcoMoon Free** (CC BY 4.0 or GPL). That includes U+E61F (Windows logo), which is also in the always-embedded `egui-icons.ttf`. Upstream emoji-icon-font labels the whole font MIT, but its own `selection.json` says `"license": "To be determined"` and `"copyright": "Icomoon, Flatfonts, Wikimedia, John Slegers, ..."`. NetFix currently gives no CC BY 4.0 attribution. | **Compliance gap** (attribution missing; `manual.json` now has an IcoMoon Free entry used under CC BY 4.0) |
| 3 | We could not trace the other third-party glyphs in emoji-icon-font (Flatfonts, Wikimedia, Open Sans, and the Apple/Android/GitHub/git logos in egui-icons). Wikimedia material is often CC BY-SA. | **Risk** (unverifiable; see "Options") |
| 4 | egui-icons contains the Apple, Windows, Android and GitHub logos (trademarks). NetFix never shows them, but they are in every binary. | **Risk** (trademark, not copyright) |
| 5 | `rust-toolchain.toml` now pins 1.100.1. rustup treats this as a separate toolchain from the installed `stable` (which is also 1.100.1), so the first `cargo` run in the repo downloads `1.100.1-<host>` and the four listed targets. | Operational note |
| 6 | Local `build.ps1` builds (x86_64-pc-windows-gnu) statically link the MinGW-w64 runtime, winpthreads and libgcc/libgcc_eh. Release builds use MSVC and contain none of these. | **Risk** only if a local GNU build is ever distributed |
| 7 | Assets (`logo.svg`, `banner.svg`) and screenshots: no third-party material found. | OK |
| 8 | System fonts (Segoe UI, Cascadia/Consolas, SF, Menlo, fontconfig fonts) are only read at runtime and never packaged. | OK |

No GPL or LGPL code is statically linked into release binaries by the toolchain. The GCC runtime pieces apply only to
local GNU builds and to the Linux C runtime startup files (see the table below). Both fall under the GCC Runtime
Library Exception or the glibc linking exceptions.

## 1. Toolchain pin

`rust-toolchain.toml`:

```toml
[toolchain]
channel = "1.100.1"
profile = "minimal"
targets = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "x86_64-apple-darwin", "aarch64-apple-darwin"]
```

`rustc -Vv` of the locally installed toolchain (`%USERPROFILE%\.cargo\bin`, `stable-x86_64-pc-windows-gnu`):

```
rustc 1.100.1 (20ddd0171 2026-11-25)
binary: rustc
commit-hash: 20ddd01716a87c0fcf06ae4752d85a4abc15bcdf
commit-date: 2026-11-25
host: x86_64-pc-windows-gnu
release: 1.100.1
LLVM version: 23.1.5
```

The annotated tag `1.100.1` in rust-lang/rust (tag object `cb66036c…`) points to commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf`,
the same commit as the installed compiler. rustup 1.29.3 parses the file: with `RUSTUP_AUTO_INSTALL=0`, `rustup show active-toolchain` reports
`override toolchain '1.100.1-x86_64-pc-windows-gnu' is not installed: the toolchain file … specifies an uninstalled toolchain`.

* `targets` only adds standard libraries for those targets. The host stays whatever the machine's default host is
  (x86_64-pc-windows-gnu here), so `build.ps1` keeps working once the toolchain is installed.
* With the default auto-install, the first `cargo` call in the repo installs `1.100.1-x86_64-pc-windows-gnu` (minimal profile)
  plus the four targets. This download was **not** run during the audit, so a local build with the pinned toolchain is not verified yet.
* `profile = "minimal"` leaves out `clippy` and `rustfmt` for the pinned toolchain. If those are wanted locally, add
  `components = ["clippy", "rustfmt"]`.
* CI (agent C): `dtolnay/rust-toolchain@stable` installs `stable`. The toolchain file then overrides it, so cargo
  auto-installs 1.100.1. Pinning the action to `1.100.1`, or using a plain `rustup show`, avoids installing two toolchains.

## 2. What the toolchain puts into a NetFix binary

Sources: `library/Cargo.lock`, `library/std/Cargo.toml`, `library/unwind/src/{lib,libunwind}.rs`,
`library/compiler-builtins/**`, `REUSE.toml`, `COPYRIGHT` at tag 1.100.1, `compiler/rustc_target/src/spec/base/windows_gnu.rs`,
plus a listing of the installed sysroot (`lib/rustlib/<target>/lib/*.rlib`) and of the archive members of
`libcompiler_builtins`, `libunwind`, `libstd` and `libpanic_unwind`. The crates.io checksums of every registry crate in
`library/Cargo.lock` were checked against a fresh `cargo fetch` of the same versions: all match.

### Statically linked (Rust sysroot)

| Component | Version | License (original) | windows-msvc | linux-gnu | apple-darwin (x86_64 + aarch64) |
|---|---|---|---|---|---|
| core, alloc, std, panic_unwind, panic_abort, unwind, std_detect (0.1.5), windows_link | 1.100.1 | MIT OR Apache-2.0; `core/src/unicode/unicode_data.rs`: Unicode-3.0 | yes | yes | yes |
| backtrace-rs (compiled into std via `#[path]`, submodule `d902726a`) | 0.3.76 | MIT OR Apache-2.0 | yes | yes | yes |
| compiler_builtins (incl. libm) | 0.1.160 | MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0) | yes | yes | yes |
| LLVM compiler-rt C builtins (inside compiler_builtins) | LLVM 23.1.5, rust-lang/llvm-project `0a5579eb` | Apache-2.0 WITH LLVM-exception; legacy NCSA OR MIT | yes¹ | yes (33 objects) | yes (37 objects x86_64¹) |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 | yes | yes | yes |
| rustc-demangle | 0.1.28 | MIT/Apache-2.0 | yes | yes | yes |
| cfg-if | 1.0.4 | MIT OR Apache-2.0 | yes | yes | yes |
| libc | 0.2.189 | MIT OR Apache-2.0 | no | yes | yes |
| addr2line | 0.27.1 | Apache-2.0 OR MIT | no | yes | yes |
| gimli | 0.34.0 | MIT OR Apache-2.0 | no | yes | yes |
| object | 0.39.1 | Apache-2.0 OR MIT | no | yes | yes |
| memchr | 2.8.3 | Unlicense OR MIT | no | yes | yes |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | no | yes | yes |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | no | yes | yes |

¹ The rust-std for x86_64-pc-windows-msvc and aarch64-apple-darwin is not installed locally, so those archives
could not be inspected. The table rows for them come from the `cfg` conditions in the Cargo manifests at the tag.

Why MSVC differs: `library/std/Cargo.toml` adds `miniz_oxide`, `addr2line` and `object` only for
`cfg(not(all(windows, target_env = "msvc", …)))`, and `libc` only for `cfg(not(all(windows, target_env = "msvc")))`.
MSVC backtraces use dbghelp instead. gimli, memchr and adler2 come in only through those crates.

Not linked into NetFix: `proc_macro`, `test`, `getopts`, `rustc-literal-escaper`, `profiler_builtins`, the sanitizer
runtimes, `foldhash` (hashbrown is built without default features and the sysroot has no foldhash rlib), and every
crate that is only used on other targets (dlmalloc, wasi, hermit, r-efi, fortanix, vex-sdk, moto-rt, unwinding).
The BSD-2-Clause file `library/std/src/sys/sync/mutex/fuchsia.rs` is compiled only for Fuchsia.

Copyright lines for the Rust standard library entry:
`Copyright (c) The Rust Project Contributors` (LICENSE-MIT), `Copyright (c) 2014 Alex Crichton` (backtrace-rs),
`2019 The Crossbeam Project Developers` (REUSE.toml, `library/std/src/sync/mpmc/**`), `Copyright © 1991-2024 Unicode, Inc.`
(Rust's `LICENSES/Unicode-3.0.txt`). The generic `licenses/Unicode-3.0.txt` in this repo says 1991-2023. Use Rust's copy for the std entry.

compiler-rt obligations: the LLVM exception lifts Apache-2.0 §4(a), (b) and (d) for code embedded in object form,
so attribution is good practice rather than strictly required. The MIT-licensed parts (compiler-builtins, libm/musl) do
require their notices. All of these are in `manual.json`.

### Linked from the platform or the C toolchain (not shipped by NetFix)

| Target | Dynamic (OS-provided, not redistributed) | Static, from the C toolchain on the build machine |
|---|---|---|
| x86_64-pc-windows-msvc (releases) | `VCRUNTIME140.dll`, UCRT (`api-ms-win-crt-*`), kernel32/ntdll/ws2_32/bcrypt… (confirmed in the import strings of `dist/netfix-0.2.0-windows-x86_64.zip`) | CRT startup code from `msvcrt.lib`/`vcruntime.lib` (Visual Studio "distributable code"; not checked: terms of the runner's VS Build Tools) |
| x86_64-unknown-linux-gnu | glibc (`libc.so.6` …), `libgcc_s.so.1` (unwinder: `library/unwind/src/lib.rs` → `#[link(name = "gcc_s")]` without crt-static) | glibc `crt1.o/crti.o/crtn.o`, `libc_nonshared.a` and GCC `crtbegin/crtend.o` from the ubuntu-22.04 runner (glibc linking exception / GCC Runtime Library Exception; not inspected) |
| x86_64/aarch64-apple-darwin | `libSystem.B.dylib` (includes the system libunwind), Apple frameworks used by winit/glow | none known beyond Apple's linker stubs (not inspected) |
| x86_64-pc-windows-gnu (local `build.ps1` only) | `msvcrt.dll`, Windows system DLLs | `crt2.o`/`dllcrt2.o`, `libmingw32.a`, `libmingwex.a`, `libgcc.a`, `libgcc_eh.a`, `libpthread.a` (from `windows_gnu.rs`: `-lmingwex -lmingw32 -lgcc … -lgcc_eh -l:libpthread.a`) |

The Windows release zip contains only `netfix-gui.exe`, `netfix.exe`, README, LICENSE and the notices. It ships no
VC++ runtime, so users need the VC++ 2015+ redistributable. That is a deployment issue, not a licensing one.

### Note on the toolchain's own COPYRIGHT-library.html

The installed `share/doc/rust/COPYRIGHT-library.html` lists, among others, `memchr-2.8.0`, `hashbrown-0.17.1` and
`gimli-0.34.0`, but **not** `miniz_oxide`, `adler2`, `addr2line`, `object` or `memchr-2.8.3`. Those are in
`library/Cargo.lock` and present as rlibs in the sysroot. One in-tree entry also has an empty path. In REUSE.toml
that entry ("2003-2019 University of Illinois…") is `compiler/rustc_llvm/llvm-wrapper/SymbolWrapper.cpp`, which is
not part of std. The audit therefore relies on `library/Cargo.lock`, the manifests and the sysroot contents rather than that file.

## 3. Fonts compiled into NetFix (epaint_default_fonts 0.37.0)

`Cargo.toml` enables `eframe/default_fonts` and `egui/monochrome_emoji_fonts`. `epaint_default_fonts/src/lib.rs` therefore
`include_bytes!`s all five files on every platform. `egui-icons.ttf` is included whatever the features.
Name tables were read with a struct-based parser (nameID 0 = copyright, 7 = trademark, 13 = license, 14 = license URL).

| File | Version | sha256 (prefix) | nameID 0 (verbatim) | License | Provenance check |
|---|---|---|---|---|---|
| Ubuntu-Light.ttf | 0.83 | `80307b8d…` | `Copyright 2011 Canonical Ltd.  Licensed under the Ubuntu Font Licence 1.0` | Ubuntu-font-1.0 | Crate `UFL.txt` is byte-identical (git blob `ae78a8f9`) to google/fonts `ufl/ubuntu/LICENCE.txt`. The font file itself does not match Google Fonts' build (different size), and its upstream source was not found. nameID 7: `Ubuntu and Canonical are registered trademarks of Canonical Ltd.` |
| NotoEmoji-Regular.ttf | 1.05 ("Version 1.05 uh") | `415dc629…` | `Copyright 2013 Google Inc. All Rights Reserved.` | OFL-1.1 (nameID 13/14) | Byte-identical to googlefonts/noto-emoji `fonts/NotoEmoji-Regular.ttf` at `2f1ffdd6`. Crate `OFL.txt` is identical to upstream `fonts/LICENSE` at that commit. **No Reserved Font Name.** nameID 7: `Noto is a trademark of Google Inc.` |
| Hack-Regular.ttf | 3.003 | `15f55cc0…` | `Copyright (c) 2018 Source Foundry Authors / Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved.` | MIT AND Bitstream-Vera (DejaVu changes public domain) | Crate `Hack-Regular.txt` matches source-foundry/Hack `LICENSE.md` at tag v3.003 word for word (only Markdown and line wrapping differ). It includes the full Bitstream Vera License and the DejaVu public-domain statement. nameID 13 has the same text. It is complete, so no upstream text was missing. |
| emoji-icon-font.ttf | 1.1 | `f426bec3…` | *(none; only nameID 10 "Font generated by IcoMoon.")* | declared MIT (`Copyright (c) 2014 John Slegers`) | Byte-identical to jslegers/emoji-icon-font `fonts/emoji.ttf`. Mixed provenance; see below. |
| egui-icons.ttf | 1.1 | `12280655…` | *(none)* | declared MIT (subset of emoji-icon-font) | Five glyphs: U+E618 Android, U+E61F Windows, U+E624 GitHub, U+E625 git, U+F8FF Apple. |

### emoji-icon-font and IcoMoon Free

* The upstream README licenses the font MIT, "Copyright (c) 2014 John Slegers". It also says that some icons come from
  IcoMoon, others from Wikimedia and from the Open Sans font. The upstream `selection.json` metadata says
  `"copyright": "Icomoon, Flatfonts, Wikimedia, John Slegers, ..."` and `"license": "To be determined"`.
* The glyph path data in upstream `selection.json` was compared with `IcoMoon-Free.json` from Keyamoon/IcoMoon-Free
  (`d006795e`). **39 glyphs are identical**, including U+E61F `os-windows` = IcoMoon Free `windows8` (also in
  egui-icons.ttf), the media-player arrows, smileys, stars, card suits and several brand icons (Joomla, SoundCloud,
  Stack Overflow, Blogger, WordPress, Firefox).
* IcoMoon Free `License.txt`: "You can use this package under one of these two licenses: CC BY 4.0 or GPL." The GPL
  version is not stated. Using it under CC BY 4.0 requires attribution: the creator (Keyamoon), the license name with a
  URI, and a note that the icons were modified (repackaged and subset). That attribution is in `manual.json`, and
  `licenses/fonts/upstream/icomoon-free/CC-BY-4.0.txt` holds the legal code, taken from spdx/license-list-data, default branch, at the time of the audit (latest tag v3.29.0).
* The GitHub, Android, git and Apple glyphs do **not** match IcoMoon Free exactly. Their origin is unknown.

### Obligations and status

| Font | Obligation | Met by v0.6.0 packages? | Met after `manual.json` is consumed? |
|---|---|---|---|
| Ubuntu Light | UFL §1: copyright notice + licence with each copy; §2(a): keep name (unmodified, fine); trademark rights reserved | Licence text: yes. Copyright line: **no** | Yes, if the generator prints `copyright` and the TRADEMARKS notice |
| Noto Emoji | OFL §2: copyright notice + license with each copy; §1 not sold by itself (fine); no RFN | License text: yes. Copyright line: **no** | Yes |
| Hack | MIT notice; Bitstream Vera: copyright + trademark notices + permission notice; RFNs "Bitstream"/"Vera" (Hack is already renamed; NetFix does not modify it) | Yes: the Hack text with both notices is in the current notices | Yes |
| emoji-icon-font / egui-icons | MIT notice (John Slegers) | Yes | Yes |
| IcoMoon Free glyphs | CC BY 4.0 §3(a) attribution | **No** | Yes, if the IcoMoon Free entry is printed |
| Unknown-origin glyphs | unknown | unknown | unknown |

### Options for the remaining font risk (decision for the maintainer)

1. Keep the fonts and ship the attributions in `manual.json`. Remaining risk: the unverified Wikimedia, Flatfonts and logo glyphs.
2. Drop `egui/monochrome_emoji_fonts`. This removes NotoEmoji and the full emoji-icon-font, but icons that come from them would
   need replacing. `egui-icons.ttf` (with the IcoMoon Windows glyph and the four logos of unknown origin) stays,
   because epaint_default_fonts 0.37.0 includes it unconditionally.
3. Report the provenance question upstream (emilk/egui and jslegers/emoji-icon-font).

## 4. System fonts loaded at runtime

`src/bin/netfix-gui/fonts.rs` builds candidate paths only: `%WINDIR%\Fonts\segoeui.ttf`, `seguisb.ttf`/`segoeuib.ttf`,
`CascadiaMono.ttf`/`CascadiaCode.ttf` (system or `%LOCALAPPDATA%\Microsoft\Windows\Fonts`) and `consola.ttf`;
`/System/Library/Fonts/SFNS.ttf`, `Helvetica.ttc`, `SFNSMono.ttf` and `Menlo.ttc`; on Linux, the paths `fc-match` returns.
It reads them with `std::fs::read` into egui `FontData` at startup. There is no `include_bytes!` or `include_str!` of a
font anywhere in `src/`: the only includes are `LICENSE` and `third_party/notices.json`.

The CI packaging steps in `.github/workflows/build.yml` copy only the two binaries, `README.md`, `LICENSE` and
`THIRD_PARTY_NOTICES.txt`. The macOS step also writes `Info.plist` and runs codesign. No font file is packaged on any platform.

## 5. Repository artwork and screenshots

* `assets/logo.svg` (1225 B) and `assets/banner.svg` (2906 B) were added in commit `6fd2a4c` and not changed since.
  They contain only `<rect>`, `<circle>`, `<path>` (two arcs and a lightning bolt drawn with short hand-written
  coordinates), `<linearGradient>`/`<radialGradient>`, `<title>` and `<text>`. They have no `<image>`, no `data:` URIs,
  no `@font-face` or embedded font, no `<metadata>`, no RDF/CC/Inkscape/Illustrator namespaces and no external `href`.
  The banner's text uses `font-family="Segoe UI, -apple-system, BlinkMacSystemFont, Helvetica, Arial, sans-serif"`,
  which is a reference to the viewer's installed fonts, not a copy.
* `docs/screenshots/*.png` (about, dns, light, overview, settings, wifi): all six show only the NetFix window (Windows 11 title bar)
  with sample data: private addresses 192.168.1.x, public resolvers 8.8.8.8/8.8.4.4/208.67.222.222, SSID "HomeNet",
  and labels for "Google DNS", "OpenDNS" ("Run by Cisco") and "Buy me a coffee" (nominative use of names; no third-party logos).
  Icons are glyphs from the embedded fonts above, and text is rendered in Segoe UI and Cascadia. They show NetFix v0.5.0,
  while the crate is now 0.6.0 (cosmetic).
* Note: `docs/screenshots/about.png` shows "NetFix includes 129 third-party components", which will change after this audit.

## 6. Points that could not be verified

1. The rlib contents for **x86_64-pc-windows-msvc** and **aarch64-apple-darwin** (rust-std not installed locally). The per-target rows come from the Cargo `cfg` conditions at tag 1.100.1.
2. Whether the dist build of `compiler_builtins` compiled compiler-rt from exactly `src/llvm-project@0a5579eb`. This is inferred from the submodule pin, and the object names match compiler-rt builtins.
3. Which compiler-rt and std-dependency objects actually survive linking and LTO in each release binary (`strip = true` removes the symbols). The notices list them conservatively.
4. The terms of the MSVC CRT startup objects and the exact GCC/glibc startup objects on the CI runners (not inspected).
5. The upstream source of this exact `Ubuntu-Light.ttf` build (361676 bytes). Its name table identifies it as Ubuntu Light 0.83 by Dalton Maag for Canonical.
6. The origin and license of the emoji-icon-font glyphs that do not match IcoMoon Free (Wikimedia, Flatfonts, Open Sans, and the Apple/Android/GitHub/git logos).
7. The GPL version offered by IcoMoon Free (not stated). Irrelevant if CC BY 4.0 is chosen.
8. A local build with the pinned toolchain (needs the 1.100.1 toolchain download; not run during the audit).

## 7. Files

* `rust-toolchain.toml`
* `third_party/manual.json`: 19 components (Rust std, compiler_builtins, LLVM compiler-rt, 10 std dependency crates, 6 font/icon entries)
* `licenses/rust/1.100.1/`: `COPYRIGHT`, `LICENSE-MIT`, `LICENSE-APACHE`, `REUSE.toml` and `LICENSES/{Apache-2.0,MIT,LLVM-exception,Unicode-3.0}.txt`, all from rust-lang/rust@1.100.1;
  `backtrace-rs/` (submodule commit); `compiler-builtins/{LICENSE.txt,libm-LICENSE.txt}`; `llvm-compiler-rt/{LICENSE.TXT,CREDITS.TXT}`
  (rust-lang/llvm-project@0a5579eb); `deps/<crate>-<version>/` (license files copied unchanged from the crates.io packages)
* `licenses/fonts/epaint_default_fonts-0.37.0/` (the crate's five .txt files, unchanged) and `licenses/fonts/upstream/`
  (Hack v3.003 LICENSE.md; Noto Emoji fonts/LICENSE @2f1ffdd; Ubuntu LICENCE.txt and TRADEMARKS.txt from google/fonts;
  emoji-icon-font README; IcoMoon Free License.txt and README; CC-BY-4.0 legal code)

All texts were stored byte-for-byte with LF line endings. `.gitattributes` (`* text=auto eol=lf`) keeps them that way.
