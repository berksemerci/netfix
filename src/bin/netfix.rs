//! netfix command-line interface. Network commands require administrator/root
//! rights; `about` and `licenses` don't.

use clap::{Parser, Subcommand};
use netfix::{elevate, i18n, third_party, wifi, Action, DnsProvider, ProxyConfig};
use std::io::Write;

#[derive(Parser)]
#[command(
    name = "netfix",
    version,
    about = "Flush DNS, renew your IP, switch DNS providers, manage the system proxy and find the clearest Wi-Fi channel",
    after_help = "For the graphical app, run netfix-gui. Network commands need administrator/root rights; about and licenses don't.\n\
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
    /// Show the backup of your original DNS/proxy settings
    Backup,
    /// Restore the DNS/proxy settings you had before NetFix changed them
    Restore,
    /// Show the version, license and project links
    About,
    /// Show NetFix's license and third-party notices
    Licenses,
}

impl Cmd {
    /// The network action for this command (`None` for the Wi-Fi scan,
    /// which returns structured data rather than a log, and for the
    /// read-only `about` / `licenses`).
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
            Cmd::Restore => Action::RestoreBackup,
            Cmd::Wifi | Cmd::Backup | Cmd::About | Cmd::Licenses => return None,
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

fn backup_command() {
    match netfix::backup::load() {
        Some(b) => println!(
            "{}\n{}\n\n{}",
            netfix::t!("Original settings saved on {}:", "{} tarihinde kaydedilen orijinal ayarlar:", b.created),
            b.summary(),
            netfix::ts("Restore them with: netfix restore", "Geri yüklemek için: netfix restore")
        ),
        None => println!(
            "{}",
            netfix::ts(
                "No backup yet. NetFix saves your current DNS and proxy settings before its first change.",
                "Henüz yedek yok. NetFix, ilk değişiklikten önce mevcut DNS ve proxy ayarlarınızı kaydeder."
            )
        ),
    }
}

/// Prints to stdout, ignoring a closed pipe (e.g. `netfix licenses | more`).
fn print_out(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

fn about_command() {
    let v = env!("CARGO_PKG_VERSION");
    let n = third_party::components().len();
    let issues = format!("{}/issues", third_party::REPOSITORY_URL);
    let rows = [
        (netfix::ts("License", "Lisans"), format!("{} ({})", third_party::APP_LICENSE, netfix::ts("free and open source", "ücretsiz ve açık kaynak"))),
        (
            netfix::ts("Third-party", "Üçüncü taraf"),
            netfix::t!(
                "{n} components, each under its own license (netfix licenses)",
                "{n} bileşen, her biri kendi lisansıyla (netfix licenses)"
            ),
        ),
        (netfix::ts("Source code", "Kaynak kod"), third_party::REPOSITORY_URL.to_string()),
        (netfix::ts("Report an issue", "Sorun bildir"), issues),
        (netfix::ts("Privacy policy", "Gizlilik politikası"), third_party::PRIVACY_URL.to_string()),
        (netfix::ts("Buy me a coffee", "Kahve ısmarla"), netfix::DONATE_URL.to_string()),
    ];
    let w = rows.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
    let mut out = format!(
        "NetFix {v} ({})\n{}\n\n",
        netfix::os_name(),
        netfix::ts(
            "Flush DNS, renew your IP, switch DNS providers, manage the system proxy and find the clearest Wi-Fi channel.",
            "DNS önbelleğini temizleyin, IP adresini yenileyin, DNS sağlayıcısını değiştirin, sistem proxy'sini yönetin ve en boş Wi-Fi kanalını bulun."
        )
    );
    for (k, val) in rows {
        out.push_str(&format!("  {k:<w$}  {val}\n"));
    }
    out.push_str(&format!(
        "\n{}\n",
        netfix::ts(
            "NetFix works entirely on your computer: no account, no telemetry, no analytics.",
            "NetFix tamamen bilgisayarınızda çalışır: hesap, telemetri veya analiz yok."
        )
    ));
    print_out(&out);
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

    // Read-only commands work without administrator rights.
    match cli.command {
        Cmd::About => return about_command(),
        Cmd::Licenses => return print_out(&third_party::notices_text()),
        _ => {}
    }

    if !elevate::is_elevated() {
        eprintln!(
            "❌ {}\n   {}",
            netfix::ts("netfix requires administrator rights.", "netfix yönetici yetkisi gerektirir."),
            elevate::how_to_elevate()
        );
        std::process::exit(2);
    }

    if matches!(cli.command, Cmd::Backup) {
        return backup_command();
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
