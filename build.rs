//! Windows only: embeds the app icon (assets/icon/asbrun.ico) and version
//! information into asbrun-gui.exe and asbrun.exe, so Explorer, the taskbar
//! and Task Manager show the Asbrun logo and name.
//!
//! The Win32 resource file (.res) is written here in plain Rust: no extra
//! build dependency and no resource compiler is needed for MSVC builds, whose
//! linker reads .res files directly. GNU builds (build.ps1) convert it to a
//! COFF object with MinGW's `windres`; without it the icon is skipped.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const ICON: &str = "assets/icon/asbrun.ico";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let ico = std::fs::read(ICON).unwrap_or_else(|e| panic!("{ICON}: {e}"));
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();

    let mut res = Res::default();
    add_icon(&mut res, &ico);
    res.add(RT_VERSION, 1, &version_info(&version));
    let res_path = out.join("asbrun.res");
    std::fs::write(&res_path, &res.0).expect("write asbrun.res");

    let obj = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        res_path
    } else {
        match to_coff(&res_path, &out.join("asbrun-res.o")) {
            Some(o) => o,
            None => {
                println!("cargo:warning=windres not found: the executables will have no icon (see build.ps1)");
                return;
            }
        }
    };
    println!("cargo:rustc-link-arg-bins={}", obj.display());
}

/// GNU toolchain: converts the .res file into a linkable COFF object.
fn to_coff(res: &Path, obj: &Path) -> Option<PathBuf> {
    let ok = Command::new("windres")
        .args(["--input-format=res", "--output-format=coff", "-i"])
        .arg(res)
        .arg("-o")
        .arg(obj)
        .status()
        .ok()?
        .success();
    ok.then(|| obj.to_path_buf())
}

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const LANG_EN_US: u16 = 0x0409;

/// A 32-bit Win32 .res file, starting with the mandatory empty entry.
struct Res(Vec<u8>);

impl Default for Res {
    fn default() -> Self {
        let mut r = Res(Vec::new());
        r.entry(0, 0, 0, 0, &[]);
        r
    }
}

impl Res {
    fn add(&mut self, kind: u16, id: u16, data: &[u8]) {
        // MOVEABLE | PURE (| DISCARDABLE for icons), as rc.exe writes them.
        let flags = if kind == RT_ICON { 0x1010 } else { 0x0030 };
        self.entry(kind, id, flags, LANG_EN_US, data);
    }

    fn entry(&mut self, kind: u16, id: u16, flags: u16, lang: u16, data: &[u8]) {
        let b = &mut self.0;
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(32u32.to_le_bytes()); // header size
        for v in [0xFFFF, kind, 0xFFFF, id] {
            b.extend(v.to_le_bytes());
        }
        b.extend(0u32.to_le_bytes()); // data version
        b.extend(flags.to_le_bytes());
        b.extend(lang.to_le_bytes());
        b.extend(0u32.to_le_bytes()); // version
        b.extend(0u32.to_le_bytes()); // characteristics
        b.extend(data);
        pad4(b);
    }
}

fn pad4(b: &mut Vec<u8>) {
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Splits an .ico file into RT_ICON images plus the RT_GROUP_ICON directory.
fn add_icon(res: &mut Res, ico: &[u8]) {
    assert!(ico.len() >= 6 && u16_at(ico, 2) == 1, "{ICON} is not an icon file");
    let count = u16_at(ico, 4);
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend(count.to_le_bytes());
    for i in 0..count {
        let e = 6 + 16 * i as usize;
        let (size, offset) = (u32_at(ico, e + 8) as usize, u32_at(ico, e + 12) as usize);
        let id = i + 1;
        res.add(RT_ICON, id, &ico[offset..offset + size]);
        group.extend(&ico[e..e + 12]); // width, height, colors, reserved, planes, bit count, size
        group.extend(id.to_le_bytes());
    }
    res.add(RT_GROUP_ICON, 1, &group);
}

/// One node of a VS_VERSIONINFO tree.
fn node(key: &str, value: &[u8], text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0, 0]; // length, patched below
    let value_len = if text { value.len() / 2 } else { value.len() };
    b.extend((value_len as u16).to_le_bytes());
    b.extend(u16::from(text).to_le_bytes());
    b.extend(utf16z(key));
    pad4(&mut b);
    b.extend(value);
    for c in children {
        pad4(&mut b);
        b.extend(c);
    }
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    b
}

fn utf16z(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn version_info(version: &str) -> Vec<u8> {
    let mut parts = version.split(['.', '-']).map(|p| p.parse::<u16>().unwrap_or(0));
    let mut v = [0u16; 4];
    for slot in v.iter_mut().take(3) {
        *slot = parts.next().unwrap_or(0);
    }
    let ms = (u32::from(v[0]) << 16) | u32::from(v[1]);
    let ls = (u32::from(v[2]) << 16) | u32::from(v[3]);

    let mut fixed = Vec::new();
    for x in [0xFEEF04BDu32, 0x0001_0000, ms, ls, ms, ls, 0x3F, 0, 0x0004_0004, 1, 0, 0, 0] {
        fixed.extend(x.to_le_bytes()); // signature, struct version, file/product versions,
    } // flags mask/flags, VOS_NT_WINDOWS32, VFT_APP, subtype, date

    let strings: Vec<Vec<u8>> = [
        ("CompanyName", "Berk Semerci"),
        ("FileDescription", "Asbrun"),
        ("FileVersion", version),
        ("InternalName", "asbrun"),
        ("LegalCopyright", "Copyright (c) 2026 Berk Semerci. MIT License."),
        ("ProductName", "Asbrun"),
        ("ProductVersion", version),
    ]
    .iter()
    .map(|(k, val)| node(k, &utf16z(val), true, &[]))
    .collect();
    let table = node("040904B0", &[], true, &strings);
    let sfi = node("StringFileInfo", &[], true, &[table]);
    let translation = node("Translation", &[0x09, 0x04, 0xB0, 0x04], false, &[]);
    let vfi = node("VarFileInfo", &[], true, &[translation]);
    node("VS_VERSION_INFO", &fixed, false, &[sfi, vfi])
}
