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

// ----------------------------------------------------------- backup/restore

/// Reads the current DNS and proxy settings of every service that
/// `set_dns` / `set_proxy` would touch. Proxy settings are per service on
/// macOS, so they are stored in `ProxyBackup.extra` under
/// `"<service>\u{1f}<setting>"` keys (see [`crate::backup_parse_macos`]);
/// the top-level fields summarise the first service with a proxy on.
pub fn read_network_settings() -> Result<(Vec<crate::backup::DnsBackup>, crate::backup::ProxyBackup)> {
    use crate::backup::{DnsBackup, ProxyBackup};
    use crate::backup_parse_macos::{self as p, DnsServers};

    let (services, _) = target_services()?;
    let mut dns = Vec::new();
    let mut proxy = ProxyBackup::default();
    let mut summary_set = false;
    for svc in &services {
        let n = svc.name.as_str();

        let out = run("networksetup", &["-getdnsservers", n])?;
        let servers = match p::parse_dns_servers(&out) {
            Some(DnsServers::Automatic) => None,
            Some(DnsServers::Static(list)) => Some(list),
            None => bail!(
                "{}",
                t!(
                    "{n}: unexpected output from networksetup -getdnsservers: {}",
                    "{n}: networksetup -getdnsservers beklenmeyen çıktı verdi: {}",
                    out.trim()
                )
            ),
        };
        dns.push(DnsBackup { interface: svc.name.clone(), servers, extra: Default::default() });

        let mut entries = Vec::new();
        for (flag, suffix) in [
            ("-getwebproxy", p::WEB),
            ("-getsecurewebproxy", p::SECURE_WEB),
            ("-getsocksfirewallproxy", p::SOCKS),
        ] {
            let out = run("networksetup", &[flag, n])?;
            let entry = p::parse_proxy(&out).ok_or_else(|| {
                anyhow::anyhow!(t!(
                    "{n}: unexpected output from networksetup {flag}: {}",
                    "{n}: networksetup {flag} beklenmeyen çıktı verdi: {}",
                    out.trim()
                ))
            })?;
            proxy.extra.insert(p::key(n, suffix), entry.encode());
            entries.push(entry);
        }

        let bypass = p::parse_bypass(&run("networksetup", &["-getproxybypassdomains", n])?);
        proxy.extra.insert(p::key(n, p::BYPASS), bypass.join("\n"));

        // PAC / auto discovery are optional: skip them if unreadable.
        let auto = p::parse_auto_proxy(&run_lenient("networksetup", &["-getautoproxyurl", n]));
        if let Some(a) = &auto {
            proxy.extra.insert(p::key(n, p::AUTO_PROXY), a.encode());
        }
        if let Some(d) = p::parse_auto_discovery(&run_lenient("networksetup", &["-getproxyautodiscovery", n])) {
            proxy.extra.insert(p::key(n, p::AUTO_DISCOVERY), if d { "on" } else { "off" }.into());
        }

        if !summary_set {
            let active = entries.iter().find(|e| e.enabled && e.has_server());
            let pac = auto.as_ref().filter(|a| a.enabled && !a.url.is_empty());
            if active.is_some() || pac.is_some() {
                proxy.enabled = true;
                proxy.server = active.and_then(|e| e.address()).or_else(|| pac.map(|a| a.url.clone()));
                proxy.bypass = (!bypass.is_empty()).then(|| bypass.join(", "));
                summary_set = true;
            }
        }
    }
    Ok((dns, proxy))
}

/// Applies a backup taken by `read_network_settings`; returns a log.
/// Services that no longer exist are skipped; errors are collected per
/// service and reported (as an error, so the backup is kept) at the end.
pub fn restore_network(backup: &crate::backup::NetworkBackup) -> Result<String> {
    use crate::backup_parse_macos as p;

    let existing = p::parse_all_services(&run("networksetup", &["-listallnetworkservices"])?);

    // Services in the backup, in order: DNS entries first, then proxy keys.
    let mut names: Vec<&str> = backup.dns.iter().map(|d| d.interface.as_str()).collect();
    for k in backup.proxy.extra.keys() {
        if let Some((svc, _)) = p::split_key(k) {
            if !names.contains(&svc) {
                names.push(svc);
            }
        }
    }

    let mut log = t!("Restoring DNS and proxy settings...\n", "DNS ve proxy ayarları geri yükleniyor...\n");
    let mut failed = 0usize;
    for n in names {
        if !existing.iter().any(|e| e == n) {
            log.push_str(&t!(
                "  ⚠ {n}: network service no longer exists, skipped\n",
                "  ⚠ {n}: ağ servisi artık yok, atlandı\n"
            ));
            continue;
        }
        let errors = restore_service(n, backup);
        if errors.is_empty() {
            log.push_str(&t!("  ✓ {n}: restored\n", "  ✓ {n}: geri yüklendi\n"));
        } else {
            failed += 1;
            for e in errors {
                log.push_str(&format!("  ✗ {n}: {e}\n"));
            }
        }
    }

    match flush_dns() {
        Ok(f) => log.push_str(&f),
        Err(e) => log.push_str(&t!("  ⚠ DNS cache flush failed: {e}", "  ⚠ DNS önbelleği temizlenemedi: {e}")),
    }
    if failed > 0 {
        bail!(
            "{}\n{}",
            log.trim_end(),
            t!(
                "{failed} service(s) could not be fully restored; the backup was kept.",
                "{failed} servis tamamen geri yüklenemedi; yedek saklandı."
            )
        );
    }
    Ok(log.trim_end().to_string())
}

/// Restores one service; returns the errors (empty = success).
fn restore_service(n: &str, backup: &crate::backup::NetworkBackup) -> Vec<String> {
    use crate::backup_parse_macos::{self as p, AutoProxy, ProxyEntry};

    let mut errors = Vec::new();
    let mut exec = |args: &[&str]| {
        if let Err(e) = run("networksetup", args) {
            errors.push(format!("networksetup {}: {e:#}", args[0]));
        }
    };

    if let Some(d) = backup.dns.iter().find(|d| d.interface == n) {
        let mut args = vec!["-setdnsservers", n];
        match &d.servers {
            Some(list) if !list.is_empty() => args.extend(list.iter().map(String::as_str)),
            _ => args.push("Empty"),
        }
        exec(&args);
    }

    let extra = |suffix: &str| backup.proxy.extra.get(&p::key(n, suffix));
    for (suffix, get, set, state) in [
        (p::WEB, "-getwebproxy", "-setwebproxy", "-setwebproxystate"),
        (p::SECURE_WEB, "-getsecurewebproxy", "-setsecurewebproxy", "-setsecurewebproxystate"),
        (p::SOCKS, "-getsocksfirewallproxy", "-setsocksfirewallproxy", "-setsocksfirewallproxystate"),
    ] {
        let Some(want) = extra(suffix).and_then(|s| ProxyEntry::decode(s)) else {
            continue;
        };
        if want.has_server() {
            // Only rewrite server/port if they changed, so a saved proxy
            // password (authenticated proxy) is left alone.
            let current = p::parse_proxy(&run_lenient("networksetup", &[get, n]));
            let same = current.is_some_and(|c| c.server == want.server && c.port == want.port);
            if !same {
                exec(&[set, n, &want.server, &want.port]);
            }
        }
        exec(&[state, n, if want.enabled { "on" } else { "off" }]);
    }

    if let Some(b) = extra(p::BYPASS) {
        let mut args = vec!["-setproxybypassdomains", n];
        let domains: Vec<&str> = b.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if domains.is_empty() {
            args.push("Empty");
        } else {
            args.extend(domains);
        }
        exec(&args);
    }

    if let Some(a) = extra(p::AUTO_PROXY).and_then(|s| AutoProxy::decode(s)) {
        if !a.url.is_empty() {
            exec(&["-setautoproxyurl", n, &a.url]);
        }
        exec(&["-setautoproxystate", n, if a.enabled { "on" } else { "off" }]);
    }

    if let Some(d) = extra(p::AUTO_DISCOVERY) {
        exec(&["-setproxyautodiscovery", n, if d == "on" { "on" } else { "off" }]);
    }

    errors
}

/// Every network adapter with its addresses (read-only): ifconfig for links
/// and addresses, networksetup for names, route/scutil for gateways and DNS,
/// `ipconfig getpacket` for DHCP.
pub fn adapters() -> Result<Vec<crate::adapters::Adapter>> {
    use crate::adapters as ad;
    let mut list = ad::parse_ifconfig(&run("ifconfig", &[])?);
    let ports = ad::parse_hardware_ports(&run("networksetup", &["-listallhardwareports"]).unwrap_or_default());
    let mut routes: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for args in [&["-n", "get", "default"][..], &["-n", "get", "-inet6", "default"][..]] {
        if let Some((gw, dev)) = run("route", args).ok().as_deref().and_then(ad::parse_route_get) {
            routes.entry(dev).or_default().push(gw);
        }
    }
    let dns = ad::parse_scutil_dns(&run("scutil", &["--dns"]).unwrap_or_default());
    for a in &mut list {
        let dev = a.name.clone();
        match ports.get(&dev) {
            Some(port) => {
                a.kind = ad::port_kind(port);
                a.name = port.clone();
            }
            None => a.is_virtual = true,
        }
        a.gateways = routes.remove(&dev).unwrap_or_default();
        a.dns = dns.get(&dev).cloned().unwrap_or_default();
        if a.dns.is_empty() && a.in_use() {
            a.dns = dns.get("").cloned().unwrap_or_default();
        }
        if !a.ipv4.is_empty() && !a.is_virtual {
            a.dhcp = Some(run("ipconfig", &["getpacket", &dev]).is_ok_and(|o| !o.trim().is_empty()));
        }
    }
    ad::sort(&mut list);
    Ok(list)
}

/// IPv4 neighbor (ARP) table entries of one adapter (read-only). On macOS
/// the adapter's BSD device name (en0) is kept in `description`.
pub fn neighbors(adapter: &crate::adapters::Adapter) -> Result<Vec<crate::devices::Neighbor>> {
    let out = run("arp", &["-an"])?;
    Ok(crate::devices::parse_arp(&out, &adapter.description))
}

/// Wired adapters (Ethernet hardware ports) with link state and counters (read-only).
pub fn ethernet_links() -> Result<Vec<crate::ethernet::Link>> {
    use crate::adapters as ad;
    let ports = ad::parse_hardware_ports(&run("networksetup", &["-listallhardwareports"]).unwrap_or_default());
    let ifc = run("ifconfig", &[])?;
    let mut out = Vec::new();
    for a in ad::parse_ifconfig(&ifc) {
        let Some(port) = ports.get(&a.name) else { continue };
        if ad::port_kind(port) != ad::Kind::Ethernet || port.to_ascii_lowercase().contains("bridge") {
            continue;
        }
        // The media line of this interface's block.
        let media = ifc
            .split(&format!("\n{}:", a.name))
            .nth(1)
            .or_else(|| ifc.strip_prefix(&format!("{}:", a.name)))
            .and_then(|block| block.lines().take_while(|l| l.starts_with(['\t', ' ']) || !l.contains(": flags=")).find(|l| l.trim_start().starts_with("media:")).map(String::from))
            .unwrap_or_default();
        let (speed, duplex) = crate::ethernet::parse_media(&media);
        let counters = run("netstat", &["-I", &a.name, "-d"]).ok().and_then(|o| crate::ethernet::parse_netstat_i(&o)).unwrap_or_default();
        out.push(crate::ethernet::Link {
            name: port.clone(),
            description: a.name.clone(),
            connected: a.up,
            speed_bps: speed.filter(|_| a.up),
            full_duplex: duplex.filter(|_| a.up),
            mtu: a.mtu,
            counters,
            link_changes: None,
        });
    }
    Ok(out)
}

/// Open TCP connections, listening TCP sockets and UDP ports with their apps (read-only).
pub fn connections() -> Result<Vec<crate::connections::Conn>> {
    Ok(crate::connections::parse_lsof(&run("lsof", &["-nP", "-i", "-F", "pcPnT"])?))
}

/// The application firewall's state and app list (read-only).
pub fn firewall() -> Result<crate::firewall::Status> {
    const FW: &str = "/usr/libexec/ApplicationFirewall/socketfilterfw";
    let state = run(FW, &["--getglobalstate"])?;
    let apps = run(FW, &["--listapps"]).unwrap_or_default();
    Ok(crate::firewall::parse_socketfilterfw(&state, &apps))
}

/// Blocks incoming connections to one app (its full path, as the
/// application firewall lists it).
pub fn firewall_app_off(app: &str) -> Result<Vec<String>> {
    if !app.starts_with('/') {
        bail!("{}", crate::t!("'{app}' is not an app path.", "'{app}' bir uygulama yolu değil."));
    }
    run("/usr/libexec/ApplicationFirewall/socketfilterfw", &["--blockapp", app])?;
    Ok(vec![app.to_string()])
}

/// Allows incoming connections to one app again.
pub fn firewall_app_on(app: &str, _ids: &[String]) -> Result<()> {
    if !app.starts_with('/') {
        bail!("{}", crate::t!("'{app}' is not an app path.", "'{app}' bir uygulama yolu değil."));
    }
    run("/usr/libexec/ApplicationFirewall/socketfilterfw", &["--unblockapp", app]).map(|_| ())
}

/// Which adapter carries internet traffic (a route lookup for public
/// addresses, nothing is sent). Encrypted DNS profiles aren't read.
pub fn privacy_routes() -> Result<crate::privacy::Routes> {
    let get = |args: &[&str]| run("route", args).ok().and_then(|o| crate::privacy::parse_route_get_iface(&o));
    Ok(crate::privacy::Routes { v4: get(&["-n", "get", "1.1.1.1"]), v6: get(&["-n", "get", "-inet6", "2606:4700:4700::1111"]), encrypted_dns: None })
}
