//! netfix core: platform network operations shared by the CLI and the GUI.

// Declared first so the `t!` macro is available in the modules below.
#[macro_use]
pub mod i18n;

pub mod actions;
pub mod cmd;
pub mod elevate;
pub mod platform;

pub use actions::Action;
pub use i18n::{ts, Lang};

/// Proxy settings passed to the platform layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyConfig {
    pub host: String,
    pub port: u16,
    /// Comma-separated bypass list, e.g. "localhost,127.0.0.1,*.local"
    pub bypass: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum DnsProvider {
    /// Google Public DNS (8.8.8.8, 8.8.4.4)
    Google,
    /// Cisco OpenDNS (208.67.222.222, 208.67.220.220)
    Opendns,
}

impl DnsProvider {
    pub fn servers(self) -> &'static [&'static str] {
        match self {
            DnsProvider::Google => &["8.8.8.8", "8.8.4.4"],
            DnsProvider::Opendns => &["208.67.222.222", "208.67.220.220"],
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            DnsProvider::Google => "Google DNS",
            DnsProvider::Opendns => "OpenDNS",
        }
    }
}

/// Human-readable OS name for the UI.
pub fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}
