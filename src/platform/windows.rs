//! Windows implementation: ipconfig, netsh, reg and PowerShell.

use crate::cmd::{exists, run, run_lenient};
use crate::ts;
use anyhow::{bail, Result};
use std::process::Stdio;

const INET_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings";

/// `net session` only succeeds in an elevated (administrator) process.
pub fn is_elevated() -> bool {
    let ok = |prog: &str, args: &[&str]| {
        crate::cmd::command(prog)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    ok("net", &["session"]) || ok("fltmc", &[])
}

pub fn flush_dns() -> Result<String> {
    let mut log = String::from(ts(
        "→ Flushing the DNS cache (ipconfig /flushdns)...\n",
        "→ DNS önbelleği temizleniyor (ipconfig /flushdns)...\n",
    ));
    log.push_str(&run("ipconfig", &["/flushdns"])?);
    log.push_str(ts(
        "\n→ Re-registering DNS records (ipconfig /registerdns, optional)...\n",
        "\n→ DNS kayıtları yenileniyor (ipconfig /registerdns, isteğe bağlı)...\n",
    ));
    log.push_str(&run_lenient("ipconfig", &["/registerdns"]));
    Ok(log)
}

pub fn renew_ip() -> Result<String> {
    let mut log = String::from(ts(
        "→ Releasing the IP address (ipconfig /release)...\n",
        "→ IP adresi bırakılıyor (ipconfig /release)...\n",
    ));
    // Release may fail on adapters without DHCP or disconnected ones: non-fatal.
    log.push_str(&run_lenient("ipconfig", &["/release"]));
    log.push_str(ts(
        "\n→ Obtaining a new IP address (ipconfig /renew)...\n",
        "\n→ Yeni IP adresi alınıyor (ipconfig /renew)...\n",
    ));
    match run("ipconfig", &["/renew"]) {
        Ok(out) => log.push_str(&out),
        Err(e) => {
            // ipconfig returns an error if *any* adapter fails (e.g. a disconnected
            // one), even when the active adapter renewed fine. Surface, don't abort.
            log.push_str(&t!(
                "(warning) Some adapters could not be renewed (normal for disconnected adapters):\n{e:#}",
                "(uyarı) Bazı bağdaştırıcılar yenilenemedi (bağlı olmayan bağdaştırıcılar için normaldir):\n{e:#}"
            ));
        }
    }
    Ok(log)
}

pub fn set_dns(servers: &[&str]) -> Result<String> {
    let Some((primary, rest)) = servers.split_first() else {
        bail!("{}", ts("No DNS server specified", "DNS sunucusu belirtilmedi"));
    };
    let ifaces = active_interfaces()?;
    let mut log = String::new();
    for iface in &ifaces {
        let name = format!("name={iface}");
        log.push_str(&t!(
            "→ '{iface}': primary DNS {primary}\n",
            "→ '{iface}': birincil DNS {primary}\n"
        ));
        let out = run(
            "netsh",
            &["interface", "ipv4", "set", "dnsservers", &name, "static", *primary, "primary", "validate=no"],
        )?;
        push_nonempty(&mut log, &out);
        for (i, srv) in rest.iter().enumerate() {
            let index = format!("index={}", i + 2);
            log.push_str(&t!(
                "→ '{iface}': secondary DNS {srv}\n",
                "→ '{iface}': ikincil DNS {srv}\n"
            ));
            let out = run(
                "netsh",
                &["interface", "ipv4", "add", "dnsservers", &name, *srv, &index, "validate=no"],
            )?;
            push_nonempty(&mut log, &out);
        }
    }
    log.push_str(&flush_dns()?);
    Ok(log)
}

pub fn reset_dns() -> Result<String> {
    let ifaces = active_interfaces()?;
    let mut log = String::new();
    for iface in &ifaces {
        let name = format!("name={iface}");
        log.push_str(&t!(
            "→ '{iface}': setting DNS to automatic (DHCP)\n",
            "→ '{iface}': DNS otomatik (DHCP) yapılıyor\n"
        ));
        let out = run("netsh", &["interface", "ipv4", "set", "dnsservers", &name, "source=dhcp"])?;
        push_nonempty(&mut log, &out);
    }
    log.push_str(&flush_dns()?);
    Ok(log)
}

pub fn set_proxy(p: &crate::ProxyConfig) -> Result<String> {
    let server = format!("{}:{}", p.host, p.port);
    let mut bypass: Vec<String> = p
        .bypass
        .as_deref()
        .unwrap_or("")
        .split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    if !bypass.iter().any(|b| b.eq_ignore_ascii_case("<local>")) {
        bypass.push("<local>".to_string());
    }
    let bypass = bypass.join(";");

    let mut log = t!(
        "→ Setting the user proxy (WinINet): {server}\n",
        "→ Kullanıcı proxy'si ayarlanıyor (WinINet): {server}\n"
    );
    reg_set("ProxyEnable", "REG_DWORD", "1")?;
    reg_set("ProxyServer", "REG_SZ", &server)?;
    reg_set("ProxyOverride", "REG_SZ", &bypass)?;
    log.push_str(&format!("  ProxyEnable=1, ProxyServer={server}, ProxyOverride={bypass}\n"));

    log.push_str(ts(
        "→ Setting the WinHTTP proxy (requires administrator, optional)...\n",
        "→ WinHTTP proxy'si ayarlanıyor (yönetici gerekir, isteğe bağlı)...\n",
    ));
    let ps = format!("proxy-server={server}");
    let bl = format!("bypass-list={bypass}");
    log.push_str(&run_lenient("netsh", &["winhttp", "set", "proxy", &ps, &bl]));
    log.push_str(ts(
        "\nℹ️  Open apps (browsers, etc.) pick up the new proxy setting when restarted.",
        "\nℹ️  Açık uygulamalar (tarayıcılar vb.) yeni proxy ayarını yeniden başlatıldıklarında alır.",
    ));
    Ok(log)
}

pub fn clear_proxy() -> Result<String> {
    let mut log = String::from(ts(
        "→ Disabling the user proxy (WinINet)...\n",
        "→ Kullanıcı proxy'si kapatılıyor (WinINet)...\n",
    ));
    reg_set("ProxyEnable", "REG_DWORD", "0")?;
    for v in ["ProxyServer", "ProxyOverride"] {
        let out = run_lenient("reg", &["delete", INET_KEY, "/v", v, "/f"]);
        log.push_str(&t!("  Deleting {v}: {out}\n", "  {v} siliniyor: {out}\n"));
    }
    log.push_str(ts(
        "→ Resetting the WinHTTP proxy (optional)...\n",
        "→ WinHTTP proxy'si sıfırlanıyor (isteğe bağlı)...\n",
    ));
    log.push_str(&run_lenient("netsh", &["winhttp", "reset", "proxy"]));
    log.push_str(ts(
        "\nℹ️  Open apps pick up the change when restarted.",
        "\nℹ️  Açık uygulamalar değişikliği yeniden başlatıldıklarında alır.",
    ));
    Ok(log)
}

pub fn status() -> Result<String> {
    let mut log = String::from(ts("=== Network configuration ===\n", "=== Ağ yapılandırması ===\n"));
    if exists("powershell") {
        log.push_str(&run_lenient(
            "powershell",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                ts(
                    "Get-NetIPConfiguration | ForEach-Object { \
                       'Interface : ' + $_.InterfaceAlias; \
                       'IPv4      : ' + ($_.IPv4Address.IPAddress -join ', '); \
                       'Gateway   : ' + ($_.IPv4DefaultGateway.NextHop -join ', '); \
                       'DNS       : ' + (($_.DNSServer | Where-Object AddressFamily -eq 2).ServerAddresses -join ', '); \
                       '' }",
                    "Get-NetIPConfiguration | ForEach-Object { \
                       'Arayüz    : ' + $_.InterfaceAlias; \
                       'IPv4      : ' + ($_.IPv4Address.IPAddress -join ', '); \
                       'Ağ geçidi : ' + ($_.IPv4DefaultGateway.NextHop -join ', '); \
                       'DNS       : ' + (($_.DNSServer | Where-Object AddressFamily -eq 2).ServerAddresses -join ', '); \
                       '' }",
                ),
            ],
        ));
    } else {
        log.push_str(&run_lenient("netsh", &["interface", "ipv4", "show", "config"]));
    }
    log.push_str(ts(
        "\n\n=== User proxy (WinINet) ===\n",
        "\n\n=== Kullanıcı proxy'si (WinINet) ===\n",
    ));
    for v in ["ProxyEnable", "ProxyServer", "ProxyOverride"] {
        match run("reg", &["query", INET_KEY, "/v", v]) {
            Ok(out) => {
                let line = out.lines().find(|l| l.trim_start().starts_with(v)).unwrap_or("");
                log.push_str(&format!("{}\n", line.trim()));
            }
            Err(_) => log.push_str(&t!("{v}: (not set)\n", "{v}: (ayarlı değil)\n")),
        }
    }
    log.push_str(ts("\n=== WinHTTP proxy ===\n", "\n=== WinHTTP proxy'si ===\n"));
    log.push_str(&run_lenient("netsh", &["winhttp", "show", "proxy"]));
    Ok(log)
}

// ---------- helpers ----------

fn reg_set(value: &str, kind: &str, data: &str) -> Result<()> {
    run("reg", &["add", INET_KEY, "/v", value, "/t", kind, "/d", data, "/f"])?;
    Ok(())
}

fn push_nonempty(log: &mut String, out: &str) {
    if !out.trim().is_empty() {
        log.push_str("  ");
        log.push_str(out.trim());
        log.push('\n');
    }
}

/// Names of connected (Up) network adapters. PowerShell first (locale
/// independent), then falls back to parsing `netsh interface ipv4 show interfaces`.
fn active_interfaces() -> Result<Vec<String>> {
    let ps = run(
        "powershell",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-NetAdapter | Where-Object Status -eq 'Up' | Select-Object -ExpandProperty Name",
        ],
    );
    let mut names: Vec<String> = match ps {
        Ok(out) => out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
        Err(_) => Vec::new(),
    };
    if names.is_empty() {
        names = netsh_interfaces()?;
    }
    if names.is_empty() {
        bail!(
            "{}",
            ts("No connected (active) network adapter found", "Bağlı (etkin) ağ bağdaştırıcısı bulunamadı")
        );
    }
    Ok(names)
}

/// Parses rows like: `  12  25  1500  connected  Wi-Fi`.
fn netsh_interfaces() -> Result<Vec<String>> {
    let out = run("netsh", &["interface", "ipv4", "show", "interfaces"])?;
    let mut names = Vec::new();
    for line in out.lines() {
        let tok: Vec<&str> = line.split_whitespace().collect();
        if tok.len() < 5 || !tok[..3].iter().all(|t| t.parse::<u64>().is_ok()) {
            continue;
        }
        let state = tok[3].to_lowercase();
        // "connected" (EN) or "bağlı" (TR; may be garbled by the OEM codepage).
        let connected = state == "connected" || (state.starts_with("ba") && state.chars().count() <= 5);
        let name = tok[4..].join(" ");
        if connected && !name.to_lowercase().contains("loopback") {
            names.push(name);
        }
    }
    Ok(names)
}
