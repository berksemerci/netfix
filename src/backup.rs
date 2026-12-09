//! Backup and restore of the user's own DNS and proxy settings.
//!
//! Before Asbrun changes DNS or proxy settings for the first time, it saves
//! the current ones to `network-backup.json` in the config folder (see
//! [`crate::settings::config_dir`]). Later changes keep that first backup, so
//! "Restore" always returns to the settings the user had *before* Asbrun.
//! A successful restore deletes the backup.
//!
//! Reading and applying settings is platform specific:
//! `crate::platform::read_network_settings()` and
//! `crate::platform::restore_network(&NetworkBackup)`.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// File name inside the config folder.
pub const FILE_NAME: &str = "network-backup.json";
/// Format version of the backup file.
pub const FORMAT: u32 = 1;

/// DNS configuration of one network interface / service / connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsBackup {
    /// Name the platform uses to address it: Windows interface alias
    /// ("Wi-Fi"), macOS network service ("Wi-Fi"), NetworkManager
    /// connection name, systemd-resolved link or "/etc/resolv.conf".
    pub interface: String,
    /// `None` = automatic (DHCP); `Some(list)` = static servers, in order.
    pub servers: Option<Vec<String>>,
    /// Platform details needed for an exact restore (e.g. NetworkManager
    /// `ipv4.ignore-auto-dns`, the device name, the resolv.conf content).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
}

/// System proxy configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProxyBackup {
    pub enabled: bool,
    /// "host:port" (or the platform's raw server string).
    pub server: Option<String>,
    /// Bypass list as stored by the platform.
    pub bypass: Option<String>,
    /// Platform details needed for an exact restore (e.g. WinHTTP proxy,
    /// per-service macOS settings, GNOME mode, the profile.d file content).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
}

/// Everything Asbrun may change, as it was before Asbrun changed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkBackup {
    pub format: u32,
    /// Local time the backup was taken, "YYYY-MM-DD HH:MM".
    pub created: String,
    /// "windows" | "macos" | "linux" — a backup only restores on its own OS.
    pub os: String,
    pub dns: Vec<DnsBackup>,
    pub proxy: ProxyBackup,
}

impl NetworkBackup {
    /// Human-readable one-paragraph summary (current language).
    pub fn summary(&self) -> String {
        let auto = crate::ts("automatic", "otomatik");
        let dns: Vec<String> = self
            .dns
            .iter()
            .map(|d| match &d.servers {
                None => format!("{}: {auto}", d.interface),
                Some(s) if s.is_empty() => format!("{}: {auto}", d.interface),
                Some(s) => format!("{}: {}", d.interface, s.join(", ")),
            })
            .collect();
        let dns = if dns.is_empty() { "-".to_string() } else { dns.join("; ") };
        let proxy = if self.proxy.enabled {
            self.proxy.server.clone().unwrap_or_else(|| crate::ts("on", "açık").to_string())
        } else {
            crate::ts("off", "kapalı").to_string()
        };
        t!("DNS — {dns}. Proxy — {proxy}.", "DNS — {dns}. Proxy — {proxy}.")
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::settings::config_dir().map(|d| d.join(FILE_NAME))
}

/// The saved backup, if any (and if it was taken on this OS).
pub fn load() -> Option<NetworkBackup> {
    let text = std::fs::read_to_string(path()?).ok()?;
    let b: NetworkBackup = serde_json::from_str(&text).ok()?;
    (b.format == FORMAT && b.os == crate::third_party::current_platform()).then_some(b)
}

fn save(b: &NetworkBackup) -> Result<()> {
    let p = path().context(t!("No config folder for the backup", "Yedek için yapılandırma klasörü yok"))?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&p, serde_json::to_string_pretty(b)?)
        .with_context(|| t!("Could not write the backup to {}", "Yedek yazılamadı: {}", p.display()))
}

/// Deletes the saved backup.
pub fn discard() {
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}

/// Reads the current settings into a new backup (not saved).
pub fn capture() -> Result<NetworkBackup> {
    let (dns, proxy) = crate::platform::read_network_settings()?;
    Ok(NetworkBackup {
        format: FORMAT,
        created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        os: crate::third_party::current_platform().to_string(),
        dns,
        proxy,
    })
}

/// Saves a backup of the current settings unless one already exists.
/// Called before every DNS/proxy change. Returns a log line.
pub fn ensure() -> String {
    if load().is_some() {
        return crate::ts(
            "Your original settings are already backed up; you can restore them any time.",
            "Orijinal ayarlarınız zaten yedekli; istediğiniz zaman geri yükleyebilirsiniz.",
        )
        .to_string();
    }
    match capture().and_then(|b| save(&b).map(|_| b)) {
        Ok(b) => t!(
            "Saved a backup of your current settings — {}",
            "Mevcut ayarlarınız yedeklendi — {}",
            b.summary()
        ),
        Err(e) => t!(
            "⚠ Could not back up your current settings: {e:#}",
            "⚠ Mevcut ayarlarınız yedeklenemedi: {e:#}"
        ),
    }
}

/// Restores the saved backup and deletes it on success.
pub fn restore() -> Result<String> {
    let b = load().context(t!(
        "There is no saved backup to restore.",
        "Geri yüklenecek bir yedek yok."
    ))?;
    let log = crate::platform::restore_network(&b)?;
    discard();
    Ok(format!(
        "{}\n{log}",
        t!("Restored settings from {}.", "{} tarihli ayarlar geri yüklendi.", b.created)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> NetworkBackup {
        let mut extra = BTreeMap::new();
        extra.insert("winhttp".into(), "direct".into());
        NetworkBackup {
            format: FORMAT,
            created: "2026-11-30 10:00".into(),
            os: "windows".into(),
            dns: vec![
                DnsBackup { interface: "Wi-Fi".into(), servers: None, extra: BTreeMap::new() },
                DnsBackup {
                    interface: "Ethernet".into(),
                    servers: Some(vec!["10.0.0.1".into(), "10.0.0.2".into()]),
                    extra: BTreeMap::new(),
                },
            ],
            proxy: ProxyBackup { enabled: true, server: Some("proxy:8080".into()), bypass: Some("<local>".into()), extra },
        }
    }

    #[test]
    fn json_round_trip() {
        let b = sample();
        let json = serde_json::to_string_pretty(&b).unwrap();
        assert_eq!(serde_json::from_str::<NetworkBackup>(&json).unwrap(), b);
    }

    #[test]
    fn summary_mentions_settings() {
        crate::i18n::set_lang(crate::Lang::En);
        let s = sample().summary();
        assert!(s.contains("Wi-Fi: automatic"), "{s}");
        assert!(s.contains("10.0.0.1, 10.0.0.2"), "{s}");
        assert!(s.contains("proxy:8080"), "{s}");
    }
}
