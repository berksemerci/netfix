//! netfix command-line interface. Requires administrator/root rights.

use clap::{Parser, Subcommand};
use netfix::{elevate, Action, DnsProvider, ProxyConfig};

#[derive(Parser)]
#[command(
    name = "netfix",
    version,
    about = "DNS flush, IP yenileme, DNS sağlayıcı ve proxy yönetimi",
    after_help = "Arayüz için netfix-gui uygulamasını çalıştırın. Tüm komutlar yönetici/root yetkisi ister."
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// DNS önbelleğini temizle
    Flush,
    /// IP adresini bırak ve yeniden al (release/renew)
    Renew,
    /// Flush + Renew birlikte
    All,
    /// DNS sağlayıcısı ayarla
    Dns {
        #[arg(value_enum)]
        provider: DnsProvider,
    },
    /// DNS'i otomatik (DHCP) ayara döndür
    DnsReset,
    /// Sistem proxy'si ayarla
    ProxySet {
        host: String,
        port: u16,
        /// Proxy dışı tutulacak adresler (virgülle ayrılmış)
        #[arg(long)]
        bypass: Option<String>,
    },
    /// Sistem proxy'sini temizle
    ProxyClear,
    /// Mevcut ağ durumunu göster
    Status,
}

impl From<Cmd> for Action {
    fn from(c: Cmd) -> Self {
        match c {
            Cmd::Flush => Action::FlushDns,
            Cmd::Renew => Action::RenewIp,
            Cmd::All => Action::QuickFix,
            Cmd::Dns { provider } => Action::SetDns(provider),
            Cmd::DnsReset => Action::ResetDns,
            Cmd::ProxySet { host, port, bypass } => Action::SetProxy(ProxyConfig { host, port, bypass }),
            Cmd::ProxyClear => Action::ClearProxy,
            Cmd::Status => Action::Status,
        }
    }
}

fn main() {
    let cli = Cli::parse();

    if !elevate::is_elevated() {
        eprintln!("❌ netfix yönetici yetkisi gerektirir.\n   {}", elevate::how_to_elevate());
        std::process::exit(2);
    }

    let action: Action = cli.command.into();
    println!("→ {}...", action.title());
    match action.run() {
        Ok(out) => println!("{out}\n✅ Tamamlandı."),
        Err(e) => {
            eprintln!("\n❌ Hata: {e:#}");
            std::process::exit(1);
        }
    }
}
