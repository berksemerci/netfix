# Vendored crates

## blitz-shell 0.2.3

An unmodified copy of [blitz-shell 0.2.3](https://crates.io/crates/blitz-shell/0.2.3)
(MIT OR Apache-2.0, https://github.com/DioxusLabs/blitz), used through
`[patch.crates-io]` in `Cargo.toml`, with **one change** in `Cargo.toml`:
its `winit` dependency has `default-features = false, features = ["rwh_06", "x11"]`
instead of `features = ["rwh_06"]`.

Why: winit's default `wayland` feature pulls in `wayland-protocols-plasma`,
whose KDE blur protocol definition (LGPL-2.1-or-later) is compiled into the
Linux binary. Asbrun's license policy allows no copyleft code, so the Linux
build uses the X11 backend only, as Asbrun (NetFix) 0.7.0 did. On Wayland
desktops the app runs through XWayland.

`src/` is byte-for-byte the published crate. Remove this folder and the
patch when blitz-shell lets dependents choose winit's features.
