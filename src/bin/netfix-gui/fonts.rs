//! Loads each OS's native UI fonts at runtime (no bundled font files):
//! Windows: Segoe UI / Segoe UI Semibold / Cascadia Mono or Consolas
//! macOS:   San Francisco / SF Mono or Menlo
//! Linux:   the fontconfig `sans-serif` / `monospace` fonts (Inter, Cantarell, Noto...)
//! egui's bundled fonts stay as fallbacks (emoji/icons, missing glyphs).

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};
use std::path::PathBuf;
use std::sync::Arc;

/// Family name for semibold text (headings, buttons, titles).
pub const SEMIBOLD: &str = "semibold";

pub fn semibold() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

struct Candidates {
    regular: Vec<PathBuf>,
    semibold: Vec<PathBuf>,
    mono: Vec<PathBuf>,
}

#[cfg(windows)]
fn candidates() -> Candidates {
    let sys = PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into())).join("Fonts");
    // Per-user installed fonts (e.g. Cascadia from Windows Terminal / VS Code installs).
    let user = std::env::var("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Fonts"))
        .unwrap_or_default();
    Candidates {
        regular: vec![sys.join("segoeui.ttf")],
        semibold: vec![sys.join("seguisb.ttf"), sys.join("segoeuib.ttf")],
        mono: vec![
            sys.join("CascadiaMono.ttf"),
            user.join("CascadiaMono.ttf"),
            sys.join("CascadiaCode.ttf"),
            user.join("CascadiaCode.ttf"),
            sys.join("consola.ttf"),
        ],
    }
}

#[cfg(target_os = "macos")]
fn candidates() -> Candidates {
    let f = |p: &str| PathBuf::from(p);
    Candidates {
        regular: vec![f("/System/Library/Fonts/SFNS.ttf"), f("/System/Library/Fonts/Helvetica.ttc")],
        semibold: vec![f("/System/Library/Fonts/SFNS.ttf"), f("/System/Library/Fonts/Helvetica.ttc")],
        mono: vec![f("/System/Library/Fonts/SFNSMono.ttf"), f("/System/Library/Fonts/Menlo.ttc")],
    }
}

#[cfg(target_os = "linux")]
fn candidates() -> Candidates {
    let fc = |pattern: &str| -> Vec<PathBuf> {
        netfix::cmd::run("fc-match", &["-f", "%{file}", pattern])
            .ok()
            .filter(|s| !s.is_empty())
            .map(|s| vec![PathBuf::from(s)])
            .unwrap_or_default()
    };
    Candidates {
        regular: fc("sans-serif:style=Regular"),
        semibold: [fc("sans-serif:style=SemiBold"), fc("sans-serif:style=Bold")].concat(),
        mono: fc("monospace:style=Regular"),
    }
}

/// Reads the first candidate file that exists and parses as a font.
fn load(paths: &[PathBuf]) -> Option<Arc<FontData>> {
    paths.iter().find_map(|p| {
        let bytes = std::fs::read(p).ok()?;
        // .ttc collections: face 0 is the regular face for Helvetica/Menlo.
        Some(Arc::new(FontData::from_owned(bytes)))
    })
}

/// Installs the system fonts into the egui context.
pub fn install(ctx: &egui::Context) {
    let c = candidates();
    let mut defs = FontDefinitions::default();
    let proportional_fallbacks = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mono_fallbacks = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();

    let regular = load(&c.regular);
    let semi = load(&c.semibold);
    let mono = load(&c.mono);

    let mut prop = proportional_fallbacks.clone();
    if let Some(f) = regular {
        defs.font_data.insert("ui-regular".into(), f);
        prop.insert(0, "ui-regular".into());
    }

    // Semibold falls back to the regular UI font, then egui's defaults.
    let mut semi_family = prop.clone();
    if let Some(f) = semi {
        defs.font_data.insert("ui-semibold".into(), f);
        semi_family.insert(0, "ui-semibold".into());
    }

    let mut mono_family = mono_fallbacks;
    if let Some(f) = mono {
        defs.font_data.insert("ui-mono".into(), f);
        mono_family.insert(0, "ui-mono".into());
    }

    defs.families.insert(FontFamily::Proportional, prop);
    defs.families.insert(semibold(), semi_family);
    defs.families.insert(FontFamily::Monospace, mono_family);
    ctx.set_fonts(defs);
}
