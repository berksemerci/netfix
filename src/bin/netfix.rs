//! netfix command-line interface. Requires administrator/root rights.

use clap::{Parser, Subcommand};
use netfix::{elevate, i18n, wifi, Action, DnsProvider, ProxyConfig};

#[derive(Parser)]
#[command(
    name = "netfix",
    version,
    about = "Flush DNS, renew your IP, switch DNS providers, manage the system proxy and find the clearest Wi-Fi channel",
    after_help = "For the graphical app, run netfix-gui. All commands require administrator/root rights.\n\
                  Output language: --lang en|tr or the NETFIX_LANG environment variable (default: en).\n\n\
                  Enjoying NetFix? Buy me a coffee: https://buymeacoffee.com/berksemerci"
)]
struct Cli {
    /// Output language: en (English) or tr (Türkçe)
    #[arg(long, global = true, value_name = "en|tr", value_parser = parse_lang)]
    lang: Option<i18n::Lang>,

    #[command(subcommand)]
    command: Cmd,
}

fn parse_lang(s: &str) -> Result<i18n::Lang, String> {
    i18n::Lang::from_code(s).ok_or_else(|| format!("unsupported language '{s}' (use en or tr)"))
}

#[derive(Subcommand)]
enum Cmd {
    /// Flush the DNS cache
    Flush,
    /// Release and renew the IP address
    Renew,
    /// Flush DNS and renew the IP address
    All,
    /// Switch the DNS provider
    Dns {
        #[arg(value_enum)]
        provider: DnsProvider,
    },
    /// Set DNS back to automatic (DHCP)
    DnsReset,
    /// Set the system proxy
    ProxySet {
        host: String,
        port: u16,
        /// Addresses that bypass the proxy (comma-separated)
        #[arg(long)]
        bypass: Option<String>,
    },
    /// Clear the system proxy
    ProxyClear,
    /// Show the current network status
    Status,
    /// Scan nearby Wi-Fi networks and recommend the clearest channel
    Wifi,
}

impl Cmd {
    /// The network action for this command (`None` for the Wi-Fi scan,
    /// which returns structured data rather than a log).
    fn into_action(self) -> Option<Action> {
        Some(match self {
            Cmd::Flush => Action::FlushDns,
            Cmd::Renew => Action::RenewIp,
            Cmd::All => Action::QuickFix,
            Cmd::Dns { provider } => Action::SetDns(provider),
            Cmd::DnsReset => Action::ResetDns,
            Cmd::ProxySet { host, port, bypass } => Action::SetProxy(ProxyConfig { host, port, bypass }),
            Cmd::ProxyClear => Action::ClearProxy,
            Cmd::Status => Action::Status,
            Cmd::Wifi => return None,
        })
    }
}

fn fail(e: impl std::fmt::Display) -> ! {
    eprintln!("\n❌ {}: {e}", netfix::ts("Error", "Hata"));
    std::process::exit(1);
}

fn wifi_command() {
    println!("→ {}", netfix::ts("Scanning Wi-Fi networks...", "Wi-Fi ağları taranıyor..."));
    match wifi::scan() {
        Ok(Some(scan)) => {
            let rec = wifi::recommend(&scan);
            println!("{}", wifi::report(&scan, &rec));
        }
        Ok(None) => {
            println!("{}", netfix::ts("No Wi-Fi adapter found on this device.", "Bu cihazda Wi-Fi bağdaştırıcısı bulunamadı."));
        }
        Err(e) => fail(format!("{e:#}")),
    }
}

fn main() {
    let cli = Cli::parse();
    // --lang wins; otherwise NETFIX_LANG / saved preference / English.
    match cli.lang {
        Some(l) => i18n::set_lang(l),
        None => {
            i18n::init();
        }
    }

    if !elevate::is_elevated() {
        eprintln!(
            "❌ {}\n   {}",
            netfix::ts("netfix requires administrator rights.", "netfix yönetici yetkisi gerektirir."),
            elevate::how_to_elevate()
        );
        std::process::exit(2);
    }

    let Some(action) = cli.command.into_action() else {
        wifi_command();
        return;
    };
    println!("→ {}...", action.title());
    match action.run() {
        Ok(out) => println!("{out}\n✅ {}", netfix::ts("Done.", "Tamamlandı.")),
        Err(e) => fail(format!("{e:#}")),
    }
}
