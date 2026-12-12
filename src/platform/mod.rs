//! Platform dispatch. Every OS module MUST expose exactly these functions:
//!
//! ```ignore
//! pub fn is_elevated() -> bool;
//! pub fn flush_dns() -> anyhow::Result<String>;
//! pub fn renew_ip() -> anyhow::Result<String>;            // release + renew
//! pub fn set_dns(servers: &[&str]) -> anyhow::Result<String>; // IPv4 servers, primary first
//! pub fn reset_dns() -> anyhow::Result<String>;           // back to DHCP/automatic
//! pub fn set_proxy(p: &crate::ProxyConfig) -> anyhow::Result<String>;
//! pub fn clear_proxy() -> anyhow::Result<String>;
//! pub fn status() -> anyhow::Result<String>;              // current IP/DNS/proxy summary
//! pub fn wifi_scan() -> anyhow::Result<Option<crate::wifi::WifiScan>>; // None = no Wi-Fi adapter
//! pub fn open_url(url: &str) -> anyhow::Result<()>;      // browser as the desktop user
//! pub fn read_network_settings() -> anyhow::Result<(Vec<crate::backup::DnsBackup>, crate::backup::ProxyBackup)>;
//! pub fn restore_network(b: &crate::backup::NetworkBackup) -> anyhow::Result<String>;
//! pub fn adapters() -> anyhow::Result<Vec<crate::adapters::Adapter>>; // read-only, sorted
//! pub fn neighbors(a: &crate::adapters::Adapter) -> anyhow::Result<Vec<crate::devices::Neighbor>>; // ARP table
//! pub fn ethernet_links() -> anyhow::Result<Vec<crate::ethernet::Link>>; // wired adapters, counters
//! pub fn connections() -> anyhow::Result<Vec<crate::connections::Conn>>; // sockets with their apps
//! pub fn firewall() -> anyhow::Result<crate::firewall::Status>; // firewall state, inbound rules
//! pub fn firewall_app_off(app: &str) -> anyhow::Result<Vec<String>>; // stop an app's incoming connections; ids to undo
//! pub fn firewall_app_on(app: &str, ids: &[String]) -> anyhow::Result<()>; // undo firewall_app_off
//! pub fn privacy_routes() -> anyhow::Result<crate::privacy::Routes>; // internet route per family, encrypted DNS
//! ```
//! Returned `String` is a human-readable log of what was done.

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
compile_error!("asbrun yalnızca Windows, macOS ve Linux destekler.");
