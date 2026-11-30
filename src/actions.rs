//! The operations the app can perform, shared by the CLI and the GUI.

use crate::{backup, platform, DnsProvider, ProxyConfig};
use anyhow::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Flush DNS + release/renew IP.
    QuickFix,
    FlushDns,
    RenewIp,
    SetDns(DnsProvider),
    ResetDns,
    SetProxy(ProxyConfig),
    ClearProxy,
    /// Put back the DNS/proxy settings saved before NetFix's first change.
    RestoreBackup,
    Status,
}

impl Action {
    /// Short title for logs and UI, in the current language.
    pub fn title(&self) -> String {
        match self {
            Action::QuickFix => t!("Quick fix (flush DNS + renew IP)", "Hızlı onarım (DNS temizle + IP yenile)"),
            Action::FlushDns => t!("Flush DNS cache", "DNS önbelleği temizleme"),
            Action::RenewIp => t!("Renew IP address", "IP adresi yenileme"),
            Action::SetDns(p) => t!("Switch to {}", "{} etkinleştirme", p.name()),
            Action::ResetDns => t!("Set DNS to automatic (DHCP)", "DNS'i otomatik (DHCP) yapma"),
            Action::SetProxy(p) => t!("Set proxy ({}:{})", "Proxy ayarlama ({}:{})", p.host, p.port),
            Action::ClearProxy => t!("Clear proxy", "Proxy temizleme"),
            Action::RestoreBackup => t!("Restore original settings", "Orijinal ayarları geri yükleme"),
            Action::Status => t!("Network status", "Ağ durumu"),
        }
    }

    /// True for actions that change DNS or proxy settings (a backup of the
    /// user's original settings is taken first).
    pub fn changes_settings(&self) -> bool {
        matches!(self, Action::SetDns(_) | Action::ResetDns | Action::SetProxy(_) | Action::ClearProxy)
    }

    /// Runs the action; returns a human-readable log.
    pub fn run(&self) -> Result<String> {
        let backup_note = if self.changes_settings() { Some(backup::ensure()) } else { None };
        let log = match self {
            Action::QuickFix => format!("{}\n\n{}", platform::flush_dns()?, platform::renew_ip()?),
            Action::FlushDns => platform::flush_dns()?,
            Action::RenewIp => platform::renew_ip()?,
            Action::SetDns(p) => platform::set_dns(p.servers())?,
            Action::ResetDns => platform::reset_dns()?,
            Action::SetProxy(p) => platform::set_proxy(p)?,
            Action::ClearProxy => platform::clear_proxy()?,
            Action::RestoreBackup => backup::restore()?,
            Action::Status => platform::status()?,
        };
        Ok(match backup_note {
            Some(note) => format!("{note}\n\n{log}"),
            None => log,
        })
    }
}
