//! asbrun command-line interface. Network commands require administrator/root
//! rights; `about` and `licenses` don't.

use clap::{Parser, Subcommand};
use asbrun::{elevate, i18n, third_party, wifi, Action, DnsProvider, ProxyConfig};
use std::io::Write;

#[derive(Parser)]
#[command(
    name = "asbrun",
    version,
    about = "Flush DNS, renew your IP, switch DNS providers, manage the system proxy and find the clearest Wi-Fi channel",
    after_help = "For the graphical app, run asbrun-gui. Network commands need administrator/root rights; about and licenses don't.\n\
                  Output language: --lang en|tr or the ASBRUN_LANG environment variable (default: en).\n\n\
                  Enjoying Asbrun? Buy me a coffee: https://buymeacoffee.com/berksemerci"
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
    /// Ping a host: delay, jitter and lost packets
    Ping {
        /// Host name, IPv4 or IPv6 address
        target: String,
        /// Number of pings
        #[arg(short = 'n', long, default_value_t = 10, value_parser = clap::value_parser!(u16).range(1..=500))]
        count: u16,
    },
    /// Compare the speed of your DNS server with Google, Cloudflare and OpenDNS
    DnsBench,
    /// Measure download, upload and latency with Cloudflare's speed test (uses up to about 1.3 GB)
    Speed,
    /// Show the path (hops) traffic takes to a host
    Trace {
        /// Host name, IPv4 or IPv6 address
        target: String,
    },
    /// Check what your DNS, VPN, proxy and IPv6 settings reveal (on this computer only)
    Privacy,
    /// Show whether the firewall is on and which incoming connections it allows (read-only)
    Firewall,
    /// List apps with open network connections (or, with --listening, apps waiting for connections)
    Connections {
        /// Show listening TCP sockets and UDP ports instead
        #[arg(long)]
        listening: bool,
    },
    /// Show download and upload speed of the adapter in use, every second (Ctrl+C stops)
    Live,
    /// Check the Ethernet cable: link speed, duplex and error counters
    Ethernet {
        /// Also watch the error counters for 10 seconds
        #[arg(long)]
        watch: bool,
    },
    /// List devices this computer has seen on the local network (no scan)
    Devices,
    /// List the entries of the hosts file (edit them in the app)
    Hosts,
    /// List network adapters with their addresses, MAC, MTU, gateway and DNS
    Adapters {
        /// Also list disconnected and virtual adapters
        #[arg(long)]
        all: bool,
    },
    /// Show the backup of your original DNS/proxy settings
    Backup,
    /// Restore the DNS/proxy settings you had before Asbrun changed them
    Restore,
    /// Show the version, license and project links
    About,
    /// Show Asbrun's license and third-party notices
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
            Cmd::Wifi | Cmd::Adapters { .. } | Cmd::Ping { .. } | Cmd::Trace { .. } | Cmd::DnsBench | Cmd::Speed | Cmd::Hosts | Cmd::Devices | Cmd::Ethernet { .. } | Cmd::Live | Cmd::Connections { .. } | Cmd::Firewall | Cmd::Privacy | Cmd::Backup | Cmd::About | Cmd::Licenses => return None,
        })
    }
}

fn fail(e: impl std::fmt::Display) -> ! {
    eprintln!("\n❌ {}: {e}", asbrun::ts("Error", "Hata"));
    std::process::exit(1);
}

fn wifi_command() {
    println!("→ {}", asbrun::ts("Scanning Wi-Fi networks...", "Wi-Fi ağları taranıyor..."));
    match wifi::scan() {
        Ok(Some(scan)) => {
            let rec = wifi::recommend(&scan);
            println!("{}", wifi::report(&scan, &rec));
        }
        Ok(None) => {
            println!("{}", asbrun::ts("No Wi-Fi adapter found on this device.", "Bu cihazda Wi-Fi bağdaştırıcısı bulunamadı."));
        }
        Err(e) => fail(format!("{e:#}")),
    }
}

fn ping_command(target: &str, count: usize) {
    use asbrun::probe;
    let ip = probe::resolve(target).unwrap_or_else(|e| fail(format!("{e:#}")));
    println!("→ {}", asbrun::t!("Pinging {target} ({ip}) {count} times...", "{target} ({ip}) {count} kez ping'leniyor..."));
    let mut replies = Vec::new();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let res = probe::ping(ip, count, &cancel, &mut |i, r| {
        match r {
            Some(ms) => println!("  {:>3}  {}", i + 1, probe::fmt_ms(ms)),
            None => println!("  {:>3}  {}", i + 1, asbrun::ts("lost", "kayıp")),
        }
        replies.push(r);
    });
    if let Err(e) = res {
        fail(format!("{e:#}"));
    }
    let report = probe::ping_report(target, ip, &replies);
    // The per-ping lines were already printed; show the summary lines only.
    for line in report.lines().skip(1 + replies.len()) {
        println!("{line}");
    }
}

fn live_command() {
    use asbrun::live;
    let adapters = asbrun::adapters::read().unwrap_or_else(|e| fail(format!("{e:#}")));
    let Some(a) = adapters.iter().find(|a| a.in_use()) else { fail(asbrun::ts("Not connected to a network.", "Bir ağa bağlı değilsiniz.")) };
    let name = live::counter_name(a);
    println!("→ {} ({})", a.name, asbrun::ts("Ctrl+C stops", "durdurmak için Ctrl+C"));
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut prev: Option<(std::time::Instant, live::Counter)> = None;
    let res = live::watch(&cancel, &mut |snap| {
        if let Some(cur) = snap.counters.into_iter().find(|c| c.name == name) {
            if let Some((t, p)) = &prev {
                let (rx, tx) = live::rates(p, &cur, snap.at.duration_since(*t).as_secs_f64());
                println!("  ↓ {:>14}   ↑ {:>14}", live::fmt_bps(rx), live::fmt_bps(tx));
            }
            prev = Some((snap.at, cur));
        }
        true
    });
    if let Err(e) = res {
        fail(format!("{e:#}"));
    }
}

fn ethernet_command(watch: bool) {
    use asbrun::ethernet;
    let first = ethernet::read().unwrap_or_else(|e| fail(format!("{e:#}")));
    if first.is_empty() {
        println!("{}", asbrun::ts("No Ethernet adapter found on this device.", "Bu cihazda Ethernet bağdaştırıcısı bulunamadı."));
        return;
    }
    let later = if watch {
        println!("→ {}", asbrun::ts("Watching the counters for 10 seconds...", "Sayaçlar 10 saniye izleniyor..."));
        std::thread::sleep(std::time::Duration::from_secs(10));
        Some(ethernet::read().unwrap_or_else(|e| fail(format!("{e:#}"))))
    } else {
        None
    };
    let blocks: Vec<String> = first
        .iter()
        .map(|l| {
            let now = later.as_ref().and_then(|v| v.iter().find(|x| x.name == l.name));
            let diff = now.map(|n| n.counters.since(&l.counters));
            ethernet::report(now.unwrap_or(l), diff.as_ref())
        })
        .collect();
    print_out(&blocks.join("\n"));
}

fn dns_bench_command() {
    use asbrun::dnsbench;
    let servers = dnsbench::servers(&dnsbench::current_dns());
    println!(
        "→ {}",
        asbrun::t!(
            "Asking {} DNS servers for {} popular names, {} times each...",
            "{} DNS sunucusuna {} yaygın ad {} kez soruluyor...",
            servers.len(),
            dnsbench::NAMES.len(),
            dnsbench::ROUNDS
        )
    );
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut out = dnsbench::run(&servers, &cancel, &mut |_, _| {}).unwrap_or_else(|e| fail(format!("{e:#}")));
    dnsbench::rank(&mut out);
    println!("{}", dnsbench::report(&out));
}

fn speed_command() {
    use asbrun::speedtest::{self, Phase};
    println!(
        "→ {}",
        asbrun::ts(
            "Testing with Cloudflare's speed test (speed.cloudflare.com). Depending on your speed this uses about 20 MB to 1.3 GB of data...",
            "Cloudflare hız testiyle ölçülüyor (speed.cloudflare.com). Hızınıza göre yaklaşık 20 MB ile 1,3 GB arası veri kullanır..."
        )
    );
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let mut shown: Option<Phase> = None;
    let r = speedtest::run(&cancel, &mut |r| {
        if r.phase != shown {
            shown = r.phase;
            match r.phase {
                Some(Phase::Latency) => println!("  {}", asbrun::ts("Latency...", "Gecikme...")),
                Some(Phase::Download) => println!("  {}", asbrun::ts("Download...", "İndirme...")),
                Some(Phase::Upload) => println!("  {}", asbrun::ts("Upload...", "Yükleme...")),
                None => {}
            }
        }
    })
    .unwrap_or_else(|e| fail(format!("{e:#}")));
    println!("\n{}", speedtest::report(&r));
}

fn trace_command(target: &str) {
    use asbrun::probe;
    let ip = probe::resolve(target).unwrap_or_else(|e| fail(format!("{e:#}")));
    println!("→ {}", asbrun::t!("Tracing the route to {target} ({ip})...", "{target} ({ip}) için yol izleniyor..."));
    let mut hops = Vec::new();
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let res = probe::trace(ip, &cancel, &mut |h| {
        println!("{}", probe::trace_report(target, ip, std::slice::from_ref(&h)).lines().nth(1).unwrap_or(""));
        hops.push(h);
    });
    if let Err(e) = res {
        fail(format!("{e:#}"));
    }
    if !hops.iter().any(|h| h.reached) {
        println!("{}", asbrun::ts("The target wasn't reached.", "Hedefe ulaşılamadı."));
    }
}

fn adapters_command(all: bool) {
    let list = match asbrun::adapters::read() {
        Ok(l) => l,
        Err(e) => fail(format!("{e:#}")),
    };
    let shown: Vec<_> = list.iter().filter(|a| all || (a.up && !a.is_virtual)).collect();
    if shown.is_empty() {
        println!("{}", asbrun::ts("No connected network adapters.", "Bağlı ağ bağdaştırıcısı yok."));
    }
    let blocks: Vec<String> = shown.iter().map(|a| a.details()).collect();
    print_out(&blocks.join("
"));
    let hidden = list.len() - shown.len();
    if hidden > 0 {
        println!(
            "
{}",
            asbrun::t!(
                "{hidden} disconnected or virtual adapter(s) hidden; show them with: asbrun adapters --all",
                "{hidden} bağlı olmayan veya sanal bağdaştırıcı gizlendi; göstermek için: asbrun adapters --all"
            )
        );
    }
}

fn backup_command() {
    match asbrun::backup::load() {
        Some(b) => println!(
            "{}\n{}\n\n{}",
            asbrun::t!("Original settings saved on {}:", "{} tarihinde kaydedilen orijinal ayarlar:", b.created),
            b.summary(),
            asbrun::ts("Restore them with: asbrun restore", "Geri yüklemek için: asbrun restore")
        ),
        None => println!(
            "{}",
            asbrun::ts(
                "No backup yet. Asbrun saves your current DNS and proxy settings before its first change.",
                "Henüz yedek yok. Asbrun, ilk değişiklikten önce mevcut DNS ve proxy ayarlarınızı kaydeder."
            )
        ),
    }
}

/// Prints to stdout, ignoring a closed pipe (e.g. `asbrun licenses | more`).
fn print_out(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

fn about_command() {
    let v = env!("CARGO_PKG_VERSION");
    let n = third_party::components().len();
    let issues = format!("{}/issues", third_party::REPOSITORY_URL);
    let rows = [
        (asbrun::ts("License", "Lisans"), format!("{} ({})", third_party::APP_LICENSE, asbrun::ts("free and open source", "ücretsiz ve açık kaynak"))),
        (
            asbrun::ts("Third-party", "Üçüncü taraf"),
            asbrun::t!(
                "{n} components, each under its own license (asbrun licenses)",
                "{n} bileşen, her biri kendi lisansıyla (asbrun licenses)"
            ),
        ),
        (asbrun::ts("Source code", "Kaynak kod"), third_party::REPOSITORY_URL.to_string()),
        (asbrun::ts("Report an issue", "Sorun bildir"), issues),
        (asbrun::ts("Privacy policy", "Gizlilik politikası"), third_party::PRIVACY_URL.to_string()),
        (asbrun::ts("Buy me a coffee", "Kahve ısmarla"), asbrun::DONATE_URL.to_string()),
    ];
    let w = rows.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
    let mut out = format!(
        "Asbrun {v} ({})\n{}\n\n",
        asbrun::os_name(),
        asbrun::ts(
            "Flush DNS, renew your IP, switch DNS providers, manage the system proxy and find the clearest Wi-Fi channel.",
            "DNS önbelleğini temizleyin, IP adresini yenileyin, DNS sağlayıcısını değiştirin, sistem proxy'sini yönetin ve en boş Wi-Fi kanalını bulun."
        )
    );
    for (k, val) in rows {
        out.push_str(&format!("  {k:<w$}  {val}\n"));
    }
    out.push_str(&format!(
        "\n{}\n",
        asbrun::ts(
            "Asbrun works entirely on your computer: no account, no telemetry, no analytics.",
            "Asbrun tamamen bilgisayarınızda çalışır: hesap, telemetri veya analiz yok."
        )
    ));
    print_out(&out);
}

fn main() {
    let cli = Cli::parse();
    // --lang wins; otherwise ASBRUN_LANG / saved preference / English.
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
        Cmd::Adapters { all } => return adapters_command(all),
        Cmd::Ping { target, count } => return ping_command(&target, count as usize),
        Cmd::Trace { target } => return trace_command(&target),
        Cmd::DnsBench => return dns_bench_command(),
        Cmd::Speed => return speed_command(),
        Cmd::Ethernet { watch } => return ethernet_command(watch),
        Cmd::Live => return live_command(),
        Cmd::Privacy => match asbrun::privacy::read() {
            Ok(i) => {
                print_out(&asbrun::privacy::report(&i));
                return;
            }
            Err(e) => fail(format!("{e:#}")),
        },
        Cmd::Firewall => match asbrun::firewall::read() {
            Ok(s) => {
                print_out(&asbrun::firewall::report(&s));
                return;
            }
            Err(e) => fail(format!("{e:#}")),
        },
        Cmd::Connections { listening } => match asbrun::connections::read() {
            Ok(c) => {
                print_out(&asbrun::connections::report(&c, listening));
                return;
            }
            Err(e) => fail(format!("{e:#}")),
        },
        Cmd::Devices => match asbrun::devices::scan() {
            Ok(lan) => return print_out(&asbrun::devices::report(&lan)),
            Err(e) => fail(format!("{e:#}")),
        },
        Cmd::Hosts => {
            let path = asbrun::hosts::path();
            match asbrun::hosts::load(&path) {
                Ok((h, _)) => return print_out(&asbrun::hosts::report(&h, &path)),
                Err(e) => fail(format!("{e:#}")),
            }
        }
        _ => {}
    }

    if !elevate::is_elevated() {
        eprintln!(
            "❌ {}\n   {}",
            asbrun::ts("asbrun requires administrator rights.", "asbrun yönetici yetkisi gerektirir."),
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
        Ok(out) => println!("{out}\n✅ {}", asbrun::ts("Done.", "Tamamlandı.")),
        Err(e) => fail(format!("{e:#}")),
    }
}
