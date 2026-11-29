//! macOS implementation (networksetup / ipconfig / dscacheutil).

use crate::cmd::{run, run_lenient};
use anyhow::{bail, Result};

/// A network service as known by `networksetup` plus its BSD device (e.g. en0).
struct Service {
    name: String,
    device: Option<String>,
}

pub fn is_elevated() -> bool {
    run("id", &["-u"]).map(|s| s.trim() == "0").unwrap_or(false)
}

pub fn flush_dns() -> Result<String> {
    let mut log = t!("Flushing DNS cache...\n", "DNS önbelleği temizleniyor...\n");
    run("dscacheutil", &["-flushcache"])?;
    log.push_str("  ✓ dscacheutil -flushcache\n");
    match run("killall", &["-HUP", "mDNSResponder"]) {
        Ok(_) => log.push_str(crate::ts(
            "  ✓ mDNSResponder reloaded (killall -HUP)",
            "  ✓ mDNSResponder yeniden yüklendi (killall -HUP)",
        )),
        Err(e) => log.push_str(&t!(
            "  ⚠ Could not reload mDNSResponder (root may be required): {e}",
            "  ⚠ mDNSResponder yeniden yüklenemedi (root gerekli olabilir): {e}"
        )),
    }
    Ok(log)
}

pub fn renew_ip() -> Result<String> {
    let (services, note) = target_services()?;
    let mut log = format!("IP release / renew{note}\n");
    for svc in &services {
        match &svc.device {
            Some(dev) => {
                let dev = dev.as_str();
                // BOOTP -> DHCP forces the DHCP client to drop its lease and request a new one.
                let release = run("ipconfig", &["set", dev, "BOOTP"]);
                let renew = run("ipconfig", &["set", dev, "DHCP"]);
                match (release, renew) {
                    (Ok(_), Ok(_)) => log.push_str(&t!(
                        "  ✓ {} ({dev}): lease released and renewed via DHCP\n",
                        "  ✓ {} ({dev}): kira bırakıldı ve DHCP ile yenilendi\n",
                        svc.name
                    )),
                    (r, n) => {
                        if let Err(e) = r.and(n) {
                            log.push_str(&t!(
                                "  ⚠ {} ({dev}): ipconfig failed: {e}\n",
                                "  ⚠ {} ({dev}): ipconfig başarısız: {e}\n",
                                svc.name
                            ));
                        }
                        // Fallback: let networksetup put the service back on DHCP.
                        match run("networksetup", &["-setdhcp", &svc.name]) {
                            Ok(_) => log.push_str(&t!(
                                "  ✓ {}: networksetup -setdhcp applied\n",
                                "  ✓ {}: networksetup -setdhcp uygulandı\n",
                                svc.name
                            )),
                            Err(e) => log.push_str(&t!(
                                "  ✗ {}: could not renew DHCP: {e}\n",
                                "  ✗ {}: DHCP yenilenemedi: {e}\n",
                                svc.name
                            )),
                        }
                    }
                }
            }
            None => match run("networksetup", &["-setdhcp", &svc.name]) {
                Ok(_) => log.push_str(&t!(
                    "  ✓ {}: networksetup -setdhcp applied\n",
                    "  ✓ {}: networksetup -setdhcp uygulandı\n",
                    svc.name
                )),
                Err(e) => log.push_str(&t!(
                    "  ✗ {}: could not renew DHCP: {e}\n",
                    "  ✗ {}: DHCP yenilenemedi: {e}\n",
                    svc.name
                )),
            },
        }
    }
    for svc in services.iter().filter_map(|s| s.device.as_deref()) {
        let ip = run_lenient("ipconfig", &["getifaddr", svc]);
        let ip = if ip.is_empty() {
            crate::ts("(none yet)", "(henüz yok)")
        } else {
            ip.as_str()
        };
        log.push_str(&t!("  {svc} new IP: {ip}\n", "  {svc} yeni IP: {ip}\n"));
    }
    Ok(log.trim_end().to_string())
}

pub fn set_dns(servers: &[&str]) -> Result<String> {
    if servers.is_empty() {
        bail!("{}", t!("DNS server list is empty", "DNS sunucu listesi boş"));
    }
    let (services, note) = target_services()?;
    let mut log = t!(
        "Setting DNS servers: {}{note}\n",
        "DNS sunucuları ayarlanıyor: {}{note}\n",
        servers.join(", ")
    );
    for svc in &services {
        let mut args = vec!["-setdnsservers", svc.name.as_str()];
        args.extend_from_slice(servers);
        run("networksetup", &args)?;
        log.push_str(&format!("  ✓ {}\n", svc.name));
    }
    log.push_str(&flush_dns()?);
    Ok(log)
}

pub fn reset_dns() -> Result<String> {
    let (services, note) = target_services()?;
    let mut log = t!(
        "Resetting DNS to automatic (DHCP){note}\n",
        "DNS otomatik (DHCP) ayara döndürülüyor{note}\n"
    );
    for svc in &services {
        run("networksetup", &["-setdnsservers", &svc.name, "Empty"])?;
        log.push_str(&format!("  ✓ {}\n", svc.name));
    }
    log.push_str(&flush_dns()?);
    Ok(log)
}

pub fn set_proxy(p: &crate::ProxyConfig) -> Result<String> {
    let port = p.port.to_string();
    let bypass: Vec<&str> = p
        .bypass
        .as_deref()
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let (services, note) = target_services()?;
    let mut log = t!(
        "Setting proxy: {}:{}{note}\n",
        "Proxy ayarlanıyor: {}:{}{note}\n",
        p.host,
        port
    );
    for svc in &services {
        let n = svc.name.as_str();
        run("networksetup", &["-setwebproxy", n, &p.host, &port])?;
        run("networksetup", &["-setsecurewebproxy", n, &p.host, &port])?;
        run("networksetup", &["-setwebproxystate", n, "on"])?;
        run("networksetup", &["-setsecurewebproxystate", n, "on"])?;
        log.push_str(&t!(
            "  ✓ {n}: HTTP + HTTPS proxy enabled\n",
            "  ✓ {n}: HTTP + HTTPS proxy etkin\n"
        ));
        if !bypass.is_empty() {
            let mut args = vec!["-setproxybypassdomains", n];
            args.extend_from_slice(&bypass);
            run("networksetup", &args)?;
            log.push_str(&t!(
                "  ✓ {n}: bypass list: {}\n",
                "  ✓ {n}: bypass listesi: {}\n",
                bypass.join(", ")
            ));
        }
    }
    Ok(log.trim_end().to_string())
}

pub fn clear_proxy() -> Result<String> {
    let (services, note) = target_services()?;
    let mut log = t!("Clearing proxy{note}\n", "Proxy temizleniyor{note}\n");
    for svc in &services {
        let n = svc.name.as_str();
        run("networksetup", &["-setwebproxystate", n, "off"])?;
        run("networksetup", &["-setsecurewebproxystate", n, "off"])?;
        let socks = run_lenient("networksetup", &["-setsocksfirewallproxystate", n, "off"]);
        let bypass = run_lenient("networksetup", &["-setproxybypassdomains", n, "Empty"]);
        log.push_str(&t!(
            "  ✓ {n}: HTTP/HTTPS/SOCKS proxy disabled\n",
            "  ✓ {n}: HTTP/HTTPS/SOCKS proxy kapatıldı\n"
        ));
        for w in [socks, bypass] {
            if crate::cmd::is_lenient_warning(&w) {
                log.push_str(&format!("    {w}\n"));
            }
        }
    }
    Ok(log.trim_end().to_string())
}

pub fn status() -> Result<String> {
    let (services, note) = target_services()?;
    let mut log = t!("=== Network status{note} ===\n", "=== Ağ durumu{note} ===\n");
    for svc in &services {
        let n = svc.name.as_str();
        log.push_str(&format!(
            "\n--- {n} ({}) ---\n",
            svc.device
                .as_deref()
                .unwrap_or(crate::ts("no device", "cihaz yok"))
        ));
        log.push_str(&format!("[IP]\n{}\n", run_lenient("networksetup", &["-getinfo", n])));
        log.push_str(&format!("[DNS]\n{}\n", run_lenient("networksetup", &["-getdnsservers", n])));
        log.push_str(&format!("[Web proxy]\n{}\n", run_lenient("networksetup", &["-getwebproxy", n])));
    }
    let dns = run_lenient("scutil", &["--dns"]);
    let head: Vec<&str> = dns.lines().take(20).collect();
    log.push_str(&t!(
        "\n[scutil --dns (first 20 lines)]\n{}",
        "\n[scutil --dns (ilk 20 satır)]\n{}",
        head.join("\n")
    ));
    Ok(log)
}

// ---------------------------------------------------------------- helpers

/// Enabled services from `networksetup -listallnetworkservices`.
fn enabled_services() -> Result<Vec<String>> {
    let out = run("networksetup", &["-listallnetworkservices"])?;
    Ok(out
        .lines()
        .skip(1) // "An asterisk (*) denotes that a network service is disabled."
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('*'))
        .map(String::from)
        .collect())
}

/// Parses `networksetup -listnetworkserviceorder` into (service, device) pairs.
fn service_devices() -> Vec<(String, Option<String>)> {
    let out = run_lenient("networksetup", &["-listnetworkserviceorder"]);
    let mut pairs = Vec::new();
    let mut current: Option<String> = None;
    for line in out.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("(Hardware Port:") {
            if let Some(name) = current.take() {
                let dev = rest
                    .split("Device:")
                    .nth(1)
                    .map(|d| d.trim().trim_end_matches(')').trim().to_string())
                    .filter(|d| !d.is_empty());
                pairs.push((name, dev));
            }
        } else if line.starts_with('(') {
            // "(1) Wi-Fi" or "(*) Disabled Service"
            if let Some(idx) = line.find(") ") {
                current = Some(line[idx + 2..].trim().to_string());
            }
        }
    }
    pairs
}

/// Services with an IPv4 address on their device; falls back to all enabled
/// services when none can be detected. Returns the list and a log note.
fn target_services() -> Result<(Vec<Service>, String)> {
    let enabled = enabled_services()?;
    if enabled.is_empty() {
        bail!(
            "{}",
            t!(
                "No enabled network service found (networksetup -listallnetworkservices)",
                "Etkin ağ servisi bulunamadı (networksetup -listallnetworkservices)"
            )
        );
    }
    let devices = service_devices();
    let device_of = |name: &str| {
        devices
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, d)| d.clone())
    };
    let active: Vec<Service> = enabled
        .iter()
        .filter_map(|name| {
            let dev = device_of(name)?;
            let ip = run("ipconfig", &["getifaddr", &dev]).ok()?;
            (!ip.trim().is_empty()).then(|| Service { name: name.clone(), device: Some(dev) })
        })
        .collect();
    if !active.is_empty() {
        let names: Vec<&str> = active.iter().map(|s| s.name.as_str()).collect();
        let note = t!(" [active service: {}]", " [aktif servis: {}]", names.join(", "));
        return Ok((active, note));
    }
    let all = enabled
        .iter()
        .map(|name| Service { name: name.clone(), device: device_of(name) })
        .collect();
    let note = t!(
        " [no active service detected, applying to all enabled services]",
        " [aktif servis tespit edilemedi, tüm etkin servislere uygulanıyor]"
    );
    Ok((all, note))
}

// ------------------------------------------------------------------ Wi-Fi

/// Legacy scanner; removed in macOS 14.4 but still useful on older systems.
const AIRPORT: &str = "/System/Library/PrivateFrameworks/Apple80211.framework/Versions/Current/Resources/airport";

fn wifi_off_error() -> anyhow::Error {
    anyhow::anyhow!(
        "{}",
        crate::ts(
            "Wi-Fi is turned off. Turn it on and scan again.",
            "Wi-Fi kapalı. Açıp yeniden tarayın."
        )
    )
}

/// Scans nearby Wi-Fi networks. `Ok(None)` = no usable Wi-Fi adapter.
///
/// Uses `system_profiler SPAirPortDataType -json` and falls back to the
/// legacy `airport -s` when that yields no networks.
pub fn wifi_scan() -> Result<Option<crate::wifi::WifiScan>> {
    use crate::wifi::parse_macos::{self as p, ProfilerResult};
    use crate::wifi::WifiScan;

    let profiler = run("system_profiler", &["SPAirPortDataType", "-json"])
        .ok()
        .and_then(|out| p::parse_system_profiler(&out));
    let scan = match profiler {
        Some(ProfilerResult::PoweredOff { .. }) => return Err(wifi_off_error()),
        Some(ProfilerResult::Scan(s)) if !s.networks.is_empty() => return Ok(Some(s)),
        Some(ProfilerResult::Scan(s)) => Some(s),
        Some(ProfilerResult::NoInterface) | None => None,
    };

    // Device name: from system_profiler, else from the hardware port list.
    let device = scan
        .as_ref()
        .and_then(|s| s.interface.clone())
        .or_else(|| p::parse_wifi_device(&run_lenient("networksetup", &["-listallhardwareports"])));
    let Some(device) = device else {
        return Ok(None);
    };
    if p::parse_airport_power(&run_lenient("networksetup", &["-getairportpower", &device])) == Some(false) {
        return Err(wifi_off_error());
    }

    if std::path::Path::new(AIRPORT).exists() {
        if let Ok(out) = run(AIRPORT, &["-s"]) {
            let mut networks = p::parse_airport_scan(&out);
            if !networks.is_empty() {
                if let Some((ssid, ch)) = run(AIRPORT, &["-I"]).ok().and_then(|i| p::parse_airport_info(&i)) {
                    p::mark_connected(&mut networks, &ssid, ch);
                }
                return Ok(Some(WifiScan { interface: Some(device), networks }));
            }
        }
    }

    // Adapter present and on, but nothing visible.
    Ok(Some(scan.unwrap_or(WifiScan { interface: Some(device), networks: Vec::new() })))
}

// --------------------------------------------------------------- open URL

/// Opens `url` in the console user's session (as that user) when running as
/// root, so the browser doesn't run with root rights.
pub fn open_url(url: &str) -> Result<()> {
    use std::process::Stdio;
    if is_elevated() {
        if let Ok(uid) = run("stat", &["-f", "%u", "/dev/console"]) {
            let uid = uid.trim().to_string();
            if !uid.is_empty() && uid != "0" {
                let as_user = format!("#{uid}");
                let launched = crate::cmd::command("launchctl")
                    .args(["asuser", uid.as_str(), "sudo", "-u", as_user.as_str(), "open", url])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .is_ok();
                if launched {
                    return Ok(());
                }
            }
        }
    }
    crate::cmd::command("open")
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| anyhow::anyhow!(t!("Could not open the browser: {e}", "Tarayıcı açılamadı: {e}")))
}
