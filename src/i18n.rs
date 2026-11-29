//! Minimal runtime localization: English (default) and Turkish.
//!
//! Usage:
//! - `t!("Done: {x}", "Tamamlandı: {x}")` → `String` in the current language
//!   (both literals are `format!` strings; inline `{var}` captures work).
//! - `ts("Ready", "Hazır")` → `&'static str` for constant text.
//!
//! The language is chosen with this priority: `--lang <en|tr>` argument,
//! `NETFIX_LANG` environment variable, the saved preference, then English.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Tr,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Tr];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Tr => "tr",
        }
    }

    pub fn from_code(s: &str) -> Option<Lang> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" | "english" => Some(Lang::En),
            "tr" | "turkish" | "türkçe" => Some(Lang::Tr),
            _ => None,
        }
    }

    /// The language's name in itself, for language pickers.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Tr => "Türkçe",
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::Tr as u8 {
        Lang::Tr
    } else {
        Lang::En
    }
}

pub fn is_tr() -> bool {
    lang() == Lang::Tr
}

/// Picks constant text for the current language.
pub fn ts(en: &'static str, tr: &'static str) -> &'static str {
    if is_tr() {
        tr
    } else {
        en
    }
}

/// Formats text in the current language. See the module docs.
#[macro_export]
macro_rules! t {
    ($en:literal, $tr:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::is_tr() {
            format!($tr $(, $arg)*)
        } else {
            format!($en $(, $arg)*)
        }
    };
}

/// Command-line flag carrying the language (used by the CLI and the
/// elevated GUI relaunch).
pub const LANG_FLAG: &str = "--lang";

/// Reads `--lang <code>` / `--lang=<code>` from the process arguments.
fn lang_from_args() -> Option<Lang> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().enumerate().find_map(|(i, a)| {
        if let Some(v) = a.strip_prefix("--lang=") {
            Lang::from_code(v)
        } else if a == LANG_FLAG {
            args.get(i + 1).and_then(|v| Lang::from_code(v))
        } else {
            None
        }
    })
}

/// Resolves the language from args, environment and saved preference, and
/// makes it current. Returns the chosen language.
pub fn init() -> Lang {
    let lang = lang_from_args()
        .or_else(|| std::env::var("NETFIX_LANG").ok().and_then(|v| Lang::from_code(&v)))
        .or_else(load_saved)
        .unwrap_or(Lang::En);
    set_lang(lang);
    lang
}

/// Per-user config file holding the language code.
fn config_file() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(base.join("netfix").join("language"))
}

pub fn load_saved() -> Option<Lang> {
    let text = std::fs::read_to_string(config_file()?).ok()?;
    Lang::from_code(&text)
}

/// Saves the preference; failures are ignored (the choice still applies now).
pub fn save(lang: Lang) {
    if let Some(path) = config_file() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, lang.code());
    }
}
