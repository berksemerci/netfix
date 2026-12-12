//! asbrun core: platform network operations shared by the CLI and the GUI.

// Declared first so the `t!` macro is available in the modules below.
#[macro_use]
pub mod i18n;

pub mod actions;
pub mod adapters;
pub mod backup;
pub mod connections;
pub mod backup_parse_linux;
pub mod backup_parse_macos;
pub mod cmd;
pub mod devices;
pub mod diagnose;
pub mod dnsbench;
pub mod elevate;
pub mod ethernet;
pub mod firewall;
pub mod history;
pub mod hosts;
pub mod live;
pub mod platform;
pub mod privacy;
pub mod probe;
pub mod settings;
pub mod speedtest;
pub mod third_party;
pub mod wifi;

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
    /// Cloudflare DNS (1.1.1.1, 1.0.0.1)
    Cloudflare,
    /// Cisco OpenDNS (208.67.222.222, 208.67.220.220)
    Opendns,
}

impl DnsProvider {
    pub fn servers(self) -> &'static [&'static str] {
        match self {
            DnsProvider::Google => &["8.8.8.8", "8.8.4.4"],
            DnsProvider::Cloudflare => &["1.1.1.1", "1.0.0.1"],
            DnsProvider::Opendns => &["208.67.222.222", "208.67.220.220"],
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            DnsProvider::Google => "Google DNS",
            DnsProvider::Cloudflare => "Cloudflare DNS",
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

/// Where donations go ("Buy me a coffee" button, README, CLI help).
pub const DONATE_URL: &str = "https://buymeacoffee.com/berksemerci";

/// Opens an `https://` URL in the browser of the logged-in desktop user.
///
/// asbrun runs elevated, so a plain "open URL" would start the browser with
/// administrator/root rights; the platform layer hands the URL to the user's
/// own session instead.
pub fn open_url(url: &str) -> anyhow::Result<()> {
    if !url.starts_with("https://") {
        anyhow::bail!("{}", t!("Refusing to open a non-https link: {url}", "https olmayan bağlantı açılmadı: {url}"));
    }
    platform::open_url(url)
}
