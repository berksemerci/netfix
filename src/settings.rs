//! Small per-user preferences (language, theme), one plain-text file each in
//! the user's config folder:
//! - Windows: `%APPDATA%\asbrun`
//! - macOS: `~/Library/Application Support/asbrun`
//! - Linux: `$XDG_CONFIG_HOME/asbrun` or `~/.config/asbrun`

use std::path::PathBuf;

/// Asbrun's per-user config folder.
pub fn config_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    let dir = base.join("asbrun");
    // Versions before the rename used a "netfix" folder: move it over once.
    let legacy = base.join("netfix");
    if !dir.exists() && legacy.is_dir() && std::fs::rename(&legacy, &dir).is_err() {
        return Some(legacy);
    }
    Some(dir)
}

/// Reads a setting (`None` if unset or unreadable).
pub fn read(name: &str) -> Option<String> {
    let text = std::fs::read_to_string(config_dir()?.join(name)).ok()?;
    Some(text.trim().to_string()).filter(|s| !s.is_empty())
}

/// Writes a setting; failures are ignored (the choice still applies for now).
pub fn write(name: &str, value: &str) {
    if let Some(dir) = config_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(name), value);
    }
}

/// Theme preference of the desktop app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Follow the operating system's light/dark setting.
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];

    pub fn code(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Light => "light",
            ThemeChoice::Dark => "dark",
        }
    }

    pub fn from_code(s: &str) -> Option<ThemeChoice> {
        match s.trim() {
            "system" => Some(ThemeChoice::System),
            "light" => Some(ThemeChoice::Light),
            "dark" => Some(ThemeChoice::Dark),
            _ => None,
        }
    }

    /// Saved choice, or `System` when none.
    pub fn load() -> ThemeChoice {
        read("theme").and_then(|s| ThemeChoice::from_code(&s)).unwrap_or(ThemeChoice::System)
    }

    pub fn save(self) {
        write("theme", self.code());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_codes_round_trip() {
        for t in ThemeChoice::ALL {
            assert_eq!(ThemeChoice::from_code(t.code()), Some(t));
        }
        assert_eq!(ThemeChoice::from_code("purple"), None);
    }
}
