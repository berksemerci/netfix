//! The operations the app can perform, shared by the CLI and the GUI.

use crate::{platform, DnsProvider, ProxyConfig};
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
    Status,
}

impl Action {
    /// Short Turkish title for logs and UI.
    pub fn title(&self) -> String {
        match self {
            Action::QuickFix => "Hızlı onarım (DNS temizle + IP yenile)".into(),
            Action::FlushDns => "DNS önbelleği temizleme".into(),
            Action::RenewIp => "IP adresi yenileme".into(),
            Action::SetDns(p) => format!("{} etkinleştirme", p.name()),
            Action::ResetDns => "DNS'i otomatik (DHCP) yapma".into(),
            Action::SetProxy(p) => format!("Proxy ayarlama ({}:{})", p.host, p.port),
            Action::ClearProxy => "Proxy temizleme".into(),
            Action::Status => "Ağ durumu".into(),
        }
    }

    /// Runs the action; returns a human-readable log.
    pub fn run(&self) -> Result<String> {
        match self {
            Action::QuickFix => Ok(format!("{}\n\n{}", platform::flush_dns()?, platform::renew_ip()?)),
            Action::FlushDns => platform::flush_dns(),
            Action::RenewIp => platform::renew_ip(),
            Action::SetDns(p) => platform::set_dns(p.servers()),
            Action::ResetDns => platform::reset_dns(),
            Action::SetProxy(p) => platform::set_proxy(p),
            Action::ClearProxy => platform::clear_proxy(),
            Action::Status => platform::status(),
        }
    }
}
