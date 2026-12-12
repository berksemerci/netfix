//! Linux implementation. Linux is heterogeneous, so every operation detects the
//! available tooling (NetworkManager, systemd-resolved, dhclient, ...) and falls back.

use crate::cmd::{exists, run, run_lenient};
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::Path;

const RESOLV: &str = "/etc/resolv.conf";
// File names from the NetFix era, kept so backups made by older versions are
// still found and cleaned up.
const RESOLV_BAK: &str = "/etc/resolv.conf.netfix.bak";
const PROFILE_PROXY: &str = "/etc/profile.d/netfix-proxy.sh";

pub fn is_elevated() -> bool {
    run("id", &["-u"]).map(|s| s.trim() == "0").unwrap_or(false)
}

/// Runs a command, appends the outcome to `log`, returns whether it succeeded.
fn try_run(log: &mut Vec<String>, program: &str, args: &[&str]) -> bool {
    let shown = format!("{} {}", program, args.join(" "));
    match run(program, args) {
        Ok(out) => {
            log.push(format!("✔ {shown}"));
            if !out.is_empty() {
                log.push(format!("  {out}"));
            }
            true
        }
        Err(e) => {
            log.push(format!("✖ {shown}: {e:#}"));
            false
        }
    }
}

pub fn flush_dns() -> Result<String> {
    let mut log = vec![t!("Flushing DNS cache...", "DNS önbelleği temizleniyor...")];
    let mut done = false;

    if exists("resolvectl") && try_run(&mut log, "resolvectl", &["flush-caches"]) {
        done = true;
    } else if exists("systemd-resolve") && try_run(&mut log, "systemd-resolve", &["--flush-caches"]) {
        done = true;
    }
    if exists("nscd") {
        if try_run(&mut log, "nscd", &["-i", "hosts"])
            || (exists("systemctl") && try_run(&mut log, "systemctl", &["restart", "nscd"]))
        {
            done = true;
        }
    }
    if exists("systemctl") && run("systemctl", &["is-active", "--quiet", "dnsmasq"]).is_ok() {
        log.push(t!(
            "Restarting dnsmasq: {}",
            "dnsmasq yeniden başlatılıyor: {}",
            run_lenient("systemctl", &["restart", "dnsmasq"])
        ));
        done = true;
    }
    if !done {
        log.push(t!(
            "No local DNS cache found (systemd-resolved/nscd/dnsmasq missing or not running). \
             Many distributions have no local cache; nothing to flush.",
            "Yerel bir DNS önbelleği bulunamadı (systemd-resolved/nscd/dnsmasq yok veya çalışmıyor). \
             Birçok dağıtımda yerel önbellek yoktur; temizlenecek bir şey yok."
        ));
    }
    Ok(log.join("\n"))
}

/// Splits one line of `nmcli -t` output on unescaped ':' and unescapes `\:` / `\\`.
fn split_nmcli(line: &str) -> Vec<String> {
    crate::wifi::parse_linux::split_nmcli_terse(line)
}

struct NmConn {
    name: String,
    device: String,
}

/// Active NetworkManager connections, excluding loopback/bridges/VPN tunnels.
fn nm_active() -> Vec<NmConn> {
    if !exists("nmcli") {
        return Vec::new();
    }
    let out = match run("nmcli", &["-t", "-f", "NAME,DEVICE,TYPE", "connection", "show", "--active"]) {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    const SKIP: &[&str] = &["loopback", "bridge", "tun", "vpn", "wireguard"];
    out.lines()
        .filter_map(|l| {
            let f = split_nmcli(l);
            if f.len() < 3 {
                return None;
            }
            let (name, device, ty) = (f[0].clone(), f[1].clone(), f[2].as_str());
            if name.is_empty() || device.is_empty() || device == "lo" || SKIP.contains(&ty) {
                return None;
            }
            Some(NmConn { name, device })
        })
        .collect()
}

/// Interfaces that are up, excluding loopback (from `ip -o link show up`).
fn up_devices() -> Vec<String> {
    let out = run("ip", &["-o", "link", "show", "up"]).unwrap_or_default();
    out.lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .map(|d| d.trim_end_matches(':').split('@').next().unwrap_or("").to_string())
        .filter(|d| !d.is_empty() && d != "lo")
        .collect()
}

pub fn renew_ip() -> Result<String> {
    let mut log = vec![t!("Renewing IP address (release/renew)...", "IP adresi yenileniyor (release/renew)...")];
    let conns = nm_active();
    if !conns.is_empty() {
        log.push(t!("NetworkManager detected.", "NetworkManager algılandı."));
        for c in &conns {
            log.push(format!("→ {} ({})", c.name, c.device));
            try_run(&mut log, "nmcli", &["connection", "down", "id", c.name.as_str()]);
            // Bring it back up immediately; retry once on failure.
            if !try_run(&mut log, "nmcli", &["connection", "up", "id", c.name.as_str()])
                && !try_run(&mut log, "nmcli", &["connection", "up", "id", c.name.as_str()])
            {
                bail!(
                    "{}",
                    t!(
                        "Could not bring connection '{}' back up:\n{}",
                        "'{}' bağlantısı yeniden açılamadı:\n{}",
                        c.name,
                        log.join("\n")
                    )
                );
            }
        }
        return Ok(log.join("\n"));
    }

    let devs = up_devices();
    if devs.is_empty() {
        bail!("{}", t!("No active network interface found.", "Etkin ağ arayüzü bulunamadı."));
    }
    if exists("dhclient") {
        for d in &devs {
            try_run(&mut log, "dhclient", &["-r", d.as_str()]);
            try_run(&mut log, "dhclient", &[d.as_str()]);
        }
    } else if exists("dhcpcd") {
        try_run(&mut log, "dhcpcd", &["-k"]);
        try_run(&mut log, "dhcpcd", &["-n"]);
    } else if exists("networkctl") {
        for d in &devs {
            try_run(&mut log, "networkctl", &["renew", d.as_str()]);
        }
    } else {
        bail!(
            "{}",
            t!(
                "No supported DHCP tool found (nmcli, dhclient, dhcpcd, networkctl).",
                "Desteklenen DHCP aracı bulunamadı (nmcli, dhclient, dhcpcd, networkctl)."
            )
        );
    }
    Ok(log.join("\n"))
}

/// Re-applies a NetworkManager connection's settings (reapply, falls back to `up`).
fn nm_reapply(log: &mut Vec<String>, c: &NmConn) {
    if !try_run(log, "nmcli", &["device", "reapply", c.device.as_str()]) {
        try_run(log, "nmcli", &["connection", "up", "id", c.name.as_str()]);
    }
}

pub fn set_dns(servers: &[&str]) -> Result<String> {
    let mut log = vec![t!("Setting DNS servers: {}", "DNS sunucuları ayarlanıyor: {}", servers.join(", "))];
    let joined = servers.join(" ");
    let conns = nm_active();
    if !conns.is_empty() {
        for c in &conns {
            log.push(format!("→ {} ({})", c.name, c.device));
            if try_run(
                &mut log,
                "nmcli",
                &["connection", "modify", "id", c.name.as_str(), "ipv4.dns", joined.as_str(), "ipv4.ignore-auto-dns", "yes"],
            ) {
                nm_reapply(&mut log, c);
            }
        }
    } else if exists("resolvectl") {
        for d in up_devices() {
            let mut args = vec!["dns", d.as_str()];
            args.extend_from_slice(servers);
            try_run(&mut log, "resolvectl", &args);
        }
        log.push(t!(
            "Note: the resolvectl setting is not persistent; it resets on reboot/reconnect.",
            "Not: resolvectl ayarı kalıcı değildir; yeniden başlatma/yeniden bağlanmada sıfırlanır."
        ));
    } else {
        write_resolv_conf(&mut log, servers)?;
    }
    log.push(flush_dns()?);
    Ok(log.join("\n"))
}

fn write_resolv_conf(log: &mut Vec<String>, servers: &[&str]) -> Result<()> {
    if fs::symlink_metadata(RESOLV).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
        log.push(t!(
            "⚠️  {RESOLV} is a symlink; it may be managed by another service and the change may be overwritten.",
            "⚠️  {RESOLV} bir sembolik bağ; başka bir servis tarafından yönetiliyor olabilir ve değişiklik üzerine yazılabilir."
        ));
    }
    if Path::new(RESOLV).exists() && !Path::new(RESOLV_BAK).exists() {
        fs::copy(RESOLV, RESOLV_BAK).with_context(|| t!("Could not back up {RESOLV}", "{RESOLV} yedeklenemedi"))?;
        log.push(t!("Backup saved: {RESOLV_BAK}", "Yedek alındı: {RESOLV_BAK}"));
    }
    let mut content = String::from("# Generated by asbrun\n");
    for s in servers {
        content.push_str(&format!("nameserver {s}\n"));
    }
    fs::write(RESOLV, content).with_context(|| t!("Could not write {RESOLV} (root required)", "{RESOLV} yazılamadı (root gerekli)"))?;
    log.push(t!("{RESOLV} updated.", "{RESOLV} güncellendi."));
    Ok(())
}

pub fn reset_dns() -> Result<String> {
    let mut log = vec![t!("Reverting DNS to automatic (DHCP)...", "DNS otomatik (DHCP) ayara döndürülüyor...")];
    let conns = nm_active();
    if !conns.is_empty() {
        for c in &conns {
            log.push(format!("→ {} ({})", c.name, c.device));
            if try_run(
                &mut log,
                "nmcli",
                &["connection", "modify", "id", c.name.as_str(), "ipv4.dns", "", "ipv4.ignore-auto-dns", "no"],
            ) {
                nm_reapply(&mut log, c);
            }
        }
    } else if exists("resolvectl") {
        for d in up_devices() {
            try_run(&mut log, "resolvectl", &["revert", d.as_str()]);
        }
    } else if Path::new(RESOLV_BAK).exists() {
        fs::copy(RESOLV_BAK, RESOLV).with_context(|| t!("Could not restore {RESOLV} (root required)", "{RESOLV} geri yüklenemedi (root gerekli)"))?;
        fs::remove_file(RESOLV_BAK).ok();
        log.push(t!("{RESOLV} restored from backup.", "{RESOLV} yedekten geri yüklendi."));
    } else {
        log.push(t!("Backup ({RESOLV_BAK}) not found; no changes made.", "Yedek ({RESOLV_BAK}) bulunamadı; değişiklik yapılmadı."));
    }
    log.push(flush_dns()?);
    Ok(log.join("\n"))
}

fn bypass_list(p: &crate::ProxyConfig) -> Vec<String> {
    let raw = p.bypass.as_deref().unwrap_or("localhost,127.0.0.1,::1");
    raw.split(|c| c == ',' || c == ';')
        .map(|s| s.trim().replace('\'', ""))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The desktop user that started asbrun through pkexec/sudo: (name, uid).
/// GNOME settings live in that user's session, not root's.
fn desktop_user() -> Option<(String, String)> {
    if !is_elevated() {
        return None;
    }
    let uid = std::env::var("PKEXEC_UID").or_else(|_| std::env::var("SUDO_UID")).ok()?;
    if uid == "0" || !exists("runuser") {
        return None;
    }
    let name = run("id", &["-nu", uid.as_str()]).ok()?;
    Some((name.trim().to_string(), uid))
}

/// Builds the command line for gsettings, run as the desktop user when elevated.
fn gsettings_cmd(args: &[&str]) -> (String, Vec<String>) {
    match desktop_user() {
        Some((name, uid)) => {
            let mut a = vec![
                "-u".to_string(),
                name,
                "--".to_string(),
                "env".to_string(),
                format!("DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{uid}/bus"),
                "gsettings".to_string(),
            ];
            a.extend(args.iter().map(|s| s.to_string()));
            ("runuser".to_string(), a)
        }
        None => ("gsettings".to_string(), args.iter().map(|s| s.to_string()).collect()),
    }
}

fn gsettings(log: &mut Vec<String>, args: &[&str]) -> bool {
    let (prog, a) = gsettings_cmd(args);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    try_run(log, &prog, &a)
}

fn gsettings_get(args: &[&str]) -> String {
    let (prog, a) = gsettings_cmd(args);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    run_lenient(&prog, &a)
}

fn sudo_warning(log: &mut Vec<String>) {
    if is_elevated() && desktop_user().is_none() {
        log.push(t!(
            "⚠️  Could not detect the desktop user; the GNOME setting may be applied to the root session.",
            "⚠️  Masaüstü kullanıcısı tespit edilemedi; GNOME ayarı root oturumuna uygulanabilir."
        ));
    }
}

pub fn set_proxy(p: &crate::ProxyConfig) -> Result<String> {
    let mut log = vec![t!("Setting proxy: {}:{}", "Proxy ayarlanıyor: {}:{}", p.host, p.port)];
    let host = p.host.replace('\'', "");
    let port = p.port.to_string();
    let bypass = bypass_list(p);
    let mut applied = Vec::new();

    if exists("gsettings") {
        sudo_warning(&mut log);
        let quoted_host = format!("'{host}'");
        let ignore = format!(
            "[{}]",
            bypass.iter().map(|b| format!("'{b}'")).collect::<Vec<_>>().join(", ")
        );
        let ok = gsettings(&mut log, &["set", "org.gnome.system.proxy", "mode", "'manual'"])
            & gsettings(&mut log, &["set", "org.gnome.system.proxy.http", "host", quoted_host.as_str()])
            & gsettings(&mut log, &["set", "org.gnome.system.proxy.http", "port", port.as_str()])
            & gsettings(&mut log, &["set", "org.gnome.system.proxy.https", "host", quoted_host.as_str()])
            & gsettings(&mut log, &["set", "org.gnome.system.proxy.https", "port", port.as_str()])
            & gsettings(&mut log, &["set", "org.gnome.system.proxy", "ignore-hosts", ignore.as_str()]);
        if ok {
            applied.push("GNOME (gsettings)");
        }
    }

    if is_elevated() {
        let url = format!("http://{host}:{port}");
        let no_proxy = bypass.join(",");
        let script = format!(
            "# Generated by asbrun\n\
             export http_proxy=\"{url}\"\nexport https_proxy=\"{url}\"\n\
             export HTTP_PROXY=\"{url}\"\nexport HTTPS_PROXY=\"{url}\"\n\
             export no_proxy=\"{no_proxy}\"\nexport NO_PROXY=\"{no_proxy}\"\n"
        );
        match fs::write(PROFILE_PROXY, script) {
            Ok(()) => {
                log.push(t!("✔ {PROFILE_PROXY} written.", "✔ {PROFILE_PROXY} yazıldı."));
                applied.push(crate::ts("environment variables (/etc/profile.d)", "ortam değişkenleri (/etc/profile.d)"));
            }
            Err(e) => log.push(t!("✖ Could not write {PROFILE_PROXY}: {e}", "✖ {PROFILE_PROXY} yazılamadı: {e}")),
        }
    } else {
        log.push(t!(
            "{PROFILE_PROXY} skipped: root privileges required (sudo).",
            "{PROFILE_PROXY} atlandı: root yetkisi gerekli (sudo)."
        ));
    }

    if applied.is_empty() {
        bail!(
            "{}",
            t!(
                "No proxy method could be applied:\n{}",
                "Hiçbir proxy yöntemi uygulanamadı:\n{}",
                log.join("\n")
            )
        );
    }
    log.push(t!("Applied methods: {}", "Uygulanan yöntemler: {}", applied.join(", ")));
    log.push(t!(
        "Newly opened shells/sessions will use the proxy setting.",
        "Yeni açılan kabuk/oturumlar proxy ayarını kullanır."
    ));
    Ok(log.join("\n"))
}

pub fn clear_proxy() -> Result<String> {
    let mut log = vec![t!("Clearing proxy...", "Proxy temizleniyor...")];
    if exists("gsettings") {
        sudo_warning(&mut log);
        gsettings(&mut log, &["set", "org.gnome.system.proxy", "mode", "'none'"]);
    }
    if Path::new(PROFILE_PROXY).exists() {
        match fs::remove_file(PROFILE_PROXY) {
            Ok(()) => log.push(t!("✔ {PROFILE_PROXY} removed.", "✔ {PROFILE_PROXY} silindi.")),
            Err(e) => log.push(t!(
                "✖ Could not remove {PROFILE_PROXY} (root required?): {e}",
                "✖ {PROFILE_PROXY} silinemedi (root gerekli?): {e}"
            )),
        }
    } else {
        log.push(t!("{PROFILE_PROXY} does not exist.", "{PROFILE_PROXY} mevcut değil."));
    }
    log.push(t!(
        "Newly opened shells/sessions will see the change.",
        "Yeni açılan kabuk/oturumlar değişikliği görür."
    ));
    Ok(log.join("\n"))
}

pub fn status() -> Result<String> {
    let mut out = Vec::new();
    out.push(t!(
        "== IPv4 addresses ==\n{}",
        "== IPv4 adresleri ==\n{}",
        run_lenient("ip", &["-4", "-brief", "addr"])
    ));
    out.push(t!(
        "== Default route ==\n{}",
        "== Varsayılan rota ==\n{}",
        run_lenient("ip", &["route", "show", "default"])
    ));

    let resolved = if exists("resolvectl") { run("resolvectl", &["status"]).ok() } else { None };
    let dns = match resolved {
        Some(s) => s.lines().take(25).collect::<Vec<_>>().join("\n"),
        None => fs::read_to_string(RESOLV).unwrap_or_else(|e| t!("Could not read {RESOLV}: {e}", "{RESOLV} okunamadı: {e}")),
    };
    out.push(format!("== DNS ==\n{}", dns.trim()));

    let mut proxy = Vec::new();
    if exists("gsettings") {
        proxy.push(t!(
            "GNOME proxy mode: {}",
            "GNOME proxy modu: {}",
            gsettings_get(&["get", "org.gnome.system.proxy", "mode"])
        ));
    }
    proxy.push(format!(
        "{PROFILE_PROXY}: {}",
        if Path::new(PROFILE_PROXY).exists() {
            crate::ts("present", "mevcut")
        } else {
            crate::ts("absent", "yok")
        }
    ));
    out.push(format!("== Proxy ==\n{}", proxy.join("\n")));
    Ok(out.join("\n\n"))
}

// ------------------------------------------------------------------ Wi-Fi

fn wifi_off_error() -> anyhow::Error {
    anyhow::anyhow!(
        "{}",
        crate::ts("Wi-Fi is turned off. Turn it on and scan again.", "Wi-Fi kapalı. Açıp yeniden tarayın.")
    )
}

/// Wireless interfaces according to sysfs (`/sys/class/net/*/wireless`).
fn sysfs_wireless_ifaces() -> Vec<String> {
    let Ok(rd) = fs::read_dir("/sys/class/net") else { return Vec::new() };
    let mut v: Vec<String> = rd
        .flatten()
        .filter(|e| e.path().join("wireless").exists() || e.path().join("phy80211").exists())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// True when every Wi-Fi rfkill switch is soft- or hard-blocked.
fn rfkill_wifi_blocked() -> bool {
    let Ok(rd) = fs::read_dir("/sys/class/rfkill") else { return false };
    let read = |p: &Path, f: &str| fs::read_to_string(p.join(f)).map(|s| s.trim().to_string()).unwrap_or_default();
    let states: Vec<bool> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| read(p, "type") == "wlan")
        .map(|p| read(&p, "soft") == "1" || read(&p, "hard") == "1")
        .collect();
    !states.is_empty() && states.iter().all(|&b| b)
}

/// Scan via NetworkManager. `Ok(None)` = NetworkManager unavailable or has no
/// usable Wi-Fi device (caller falls back to `iw`).
fn wifi_scan_nmcli() -> Result<Option<crate::wifi::WifiScan>> {
    use crate::wifi::parse_linux as p;
    if !exists("nmcli") {
        return Ok(None);
    }
    // Fails when the NetworkManager daemon is not running.
    let Ok(devs) = run("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "device"]) else { return Ok(None) };
    let devs = p::parse_nmcli_wifi_devices(&devs);
    if devs.is_empty() {
        return Ok(None);
    }
    if run("nmcli", &["radio", "wifi"]).is_ok_and(|o| p::nmcli_radio_disabled(&o)) || rfkill_wifi_blocked() {
        return Err(wifi_off_error());
    }
    let Some(dev) = p::pick_nmcli_device(&devs) else { return Ok(None) };
    let ifname = dev.device.as_str();

    const FIELDS: &str = "IN-USE,SSID,BSSID,CHAN,FREQ,SIGNAL,SECURITY";
    let out = match run("nmcli", &["-t", "-f", FIELDS, "device", "wifi", "list", "ifname", ifname, "--rescan", "yes"]) {
        Ok(o) => o,
        // A rescan can be refused (e.g. one just ran); the cached list is still useful.
        Err(first) => run("nmcli", &["-t", "-f", FIELDS, "device", "wifi", "list", "ifname", ifname, "--rescan", "no"])
            .map_err(|_| {
                anyhow::anyhow!("{}", t!("Wi-Fi scan failed (nmcli):\n{first:#}", "Wi-Fi taraması başarısız (nmcli):\n{first:#}"))
            })?,
    };
    Ok(Some(crate::wifi::WifiScan { interface: Some(ifname.to_string()), networks: p::parse_nmcli_wifi_list(&out) }))
}

/// Scan via `iw` (requires root).
fn wifi_scan_iw(iface: &str) -> Result<crate::wifi::WifiScan> {
    let scan = || run("iw", &["dev", iface, "scan"]);
    let out = match scan() {
        Ok(o) => o,
        Err(e) => {
            let msg = format!("{e:#}");
            let retry = if msg.contains("Network is down") || msg.contains("(-100)") {
                // The interface must be up to scan; we run as root.
                run("ip", &["link", "set", "dev", iface, "up"]).is_ok()
            } else {
                msg.contains("busy") || msg.contains("(-16)")
            };
            if retry {
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
            match retry.then(scan) {
                Some(Ok(o)) => o,
                Some(Err(e)) => bail!("{}", t!("Wi-Fi scan failed (iw):\n{e:#}", "Wi-Fi taraması başarısız (iw):\n{e:#}")),
                None => bail!("{}", t!("Wi-Fi scan failed (iw):\n{msg}", "Wi-Fi taraması başarısız (iw):\n{msg}")),
            }
        }
    };
    Ok(crate::wifi::WifiScan {
        interface: Some(iface.to_string()),
        networks: crate::wifi::parse_linux::parse_iw_scan(&out),
    })
}

/// Scans nearby Wi-Fi networks. `Ok(None)` = no usable Wi-Fi adapter.
pub fn wifi_scan() -> Result<Option<crate::wifi::WifiScan>> {
    if let Some(scan) = wifi_scan_nmcli()? {
        return Ok(Some(scan));
    }

    let mut ifaces = if exists("iw") {
        crate::wifi::parse_linux::parse_iw_dev(&run_lenient("iw", &["dev"]))
    } else {
        Vec::new()
    };
    if ifaces.is_empty() {
        ifaces = sysfs_wireless_ifaces();
    }
    let Some(iface) = ifaces.first() else { return Ok(None) };

    if rfkill_wifi_blocked() {
        return Err(wifi_off_error());
    }
    if !exists("iw") {
        bail!(
            "{}",
            t!(
                "Wi-Fi adapter {iface} found, but no scanning tool is available. Install NetworkManager (nmcli) or iw.",
                "{iface} Wi-Fi bağdaştırıcısı bulundu ancak tarama aracı yok. NetworkManager (nmcli) veya iw yükleyin."
            )
        );
    }
    wifi_scan_iw(iface).map(Some)
}

// --------------------------------------------------------------- open URL

/// Opens `url` with xdg-open. When running as root via pkexec/sudo it runs as
/// the desktop user inside their session, so the browser doesn't run as root.
pub fn open_url(url: &str) -> Result<()> {
    use std::process::Stdio;
    let mut cmd = match desktop_user() {
        Some((name, uid)) => {
            let mut c = crate::cmd::command("runuser");
            c.args(["-u", name.as_str(), "--", "env"]);
            for var in ["DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY"] {
                if let Ok(v) = std::env::var(var) {
                    c.arg(format!("{var}={v}"));
                }
            }
            c.arg(format!("XDG_RUNTIME_DIR=/run/user/{uid}"))
                .arg(format!("DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{uid}/bus"))
                .arg("xdg-open")
                .arg(url);
            c
        }
        None => {
            let mut c = crate::cmd::command("xdg-open");
            c.arg(url);
            c
        }
    };
    cmd.stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .with_context(|| t!("Could not open the browser", "Tarayıcı açılamadı"))
}

// ----------------------------------------------------------- backup/restore

const KIND_NM: &str = "networkmanager";
const KIND_RESOLVED: &str = "resolved";
const KIND_RESOLV_CONF: &str = "resolv.conf";

/// GNOME proxy keys saved verbatim: (extra key, schema, key). Mode is first.
const GNOME_PROXY_KEYS: &[(&str, &str, &str)] = &[
    ("gnome.mode", "org.gnome.system.proxy", "mode"),
    ("gnome.http.host", "org.gnome.system.proxy.http", "host"),
    ("gnome.http.port", "org.gnome.system.proxy.http", "port"),
    ("gnome.https.host", "org.gnome.system.proxy.https", "host"),
    ("gnome.https.port", "org.gnome.system.proxy.https", "port"),
    ("gnome.ignore-hosts", "org.gnome.system.proxy", "ignore-hosts"),
];

/// `gsettings get` as the desktop user; `None` on failure.
fn gsettings_try_get(schema: &str, key: &str) -> Option<String> {
    let (prog, a) = gsettings_cmd(&["get", schema, key]);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    run(&prog, &a).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn read_dns_settings() -> Result<Vec<crate::backup::DnsBackup>> {
    use crate::backup::DnsBackup;
    use crate::backup_parse_linux as p;
    use std::collections::BTreeMap;

    let conns = nm_active();
    if !conns.is_empty() {
        let mut v = Vec::new();
        for c in &conns {
            let out = run(
                "nmcli",
                &["-t", "-f", "ipv4.dns,ipv4.ignore-auto-dns", "connection", "show", "id", c.name.as_str()],
            )
            .with_context(|| t!("Could not read the DNS settings of '{}'", "'{}' DNS ayarları okunamadı", c.name))?;
            let fields = p::parse_nmcli_fields(&out);
            let servers = p::split_dns_list(fields.get("ipv4.dns").map(String::as_str).unwrap_or(""));
            let ignore = fields
                .get("ipv4.ignore-auto-dns")
                .and_then(|s| p::nmcli_bool(s))
                .unwrap_or(if servers.is_empty() { "no" } else { "yes" });
            let mut extra = BTreeMap::new();
            extra.insert("kind".to_string(), KIND_NM.to_string());
            extra.insert("device".to_string(), c.device.clone());
            extra.insert("ignore-auto-dns".to_string(), ignore.to_string());
            v.push(DnsBackup {
                interface: c.name.clone(),
                servers: (!servers.is_empty()).then_some(servers),
                extra,
            });
        }
        return Ok(v);
    }

    if exists("resolvectl") {
        // Per-link servers are runtime state (DHCP or an earlier `resolvectl dns`);
        // they can't reliably be told apart, so they are recorded for reference
        // only and the restore is a `resolvectl revert`.
        return Ok(up_devices()
            .into_iter()
            .map(|d| {
                let current = p::parse_resolvectl_dns(&run("resolvectl", &["dns", d.as_str()]).unwrap_or_default());
                let mut extra = BTreeMap::new();
                extra.insert("kind".to_string(), KIND_RESOLVED.to_string());
                if !current.is_empty() {
                    extra.insert("runtime_servers".to_string(), current.join(" "));
                }
                DnsBackup { interface: d, servers: None, extra }
            })
            .collect());
    }

    let mut extra = BTreeMap::new();
    extra.insert("kind".to_string(), KIND_RESOLV_CONF.to_string());
    if let Ok(target) = fs::read_link(RESOLV) {
        extra.insert("symlink".to_string(), target.to_string_lossy().into_owned());
    }
    let servers = if fs::symlink_metadata(RESOLV).is_ok() {
        match fs::read_to_string(RESOLV) {
            Ok(content) => {
                let ns = p::parse_resolv_nameservers(&content);
                extra.insert("content".to_string(), content);
                ns
            }
            // A dangling symlink is restored as a symlink; anything else must be readable.
            Err(_) if extra.contains_key("symlink") => Vec::new(),
            Err(e) => bail!("{}", t!("Could not read {RESOLV}: {e}", "{RESOLV} okunamadı: {e}")),
        }
    } else {
        extra.insert("exists".to_string(), "no".to_string());
        Vec::new()
    };
    Ok(vec![DnsBackup {
        interface: RESOLV.to_string(),
        servers: (!servers.is_empty()).then_some(servers),
        extra,
    }])
}

fn read_proxy_settings() -> crate::backup::ProxyBackup {
    use crate::backup_parse_linux as p;
    let mut b = crate::backup::ProxyBackup::default();

    if exists("gsettings") {
        for (k, schema, key) in GNOME_PROXY_KEYS {
            if let Some(v) = gsettings_try_get(schema, key) {
                b.extra.insert(k.to_string(), v);
            }
        }
        let get = |k: &str| b.extra.get(k).map(String::as_str).unwrap_or("").to_string();
        b.enabled = p::parse_gsettings_string(&get("gnome.mode")) == "manual";
        b.server = p::host_port(
            &p::parse_gsettings_string(&get("gnome.http.host")),
            p::parse_gsettings_int(&get("gnome.http.port")),
        );
        let ignore = p::parse_gsettings_list(&get("gnome.ignore-hosts"));
        b.bypass = (!ignore.is_empty()).then(|| ignore.join(","));
    }

    if Path::new(PROFILE_PROXY).exists() {
        if let Ok(content) = fs::read_to_string(PROFILE_PROXY) {
            b.extra.insert("profile_d_state".to_string(), "present".to_string());
            b.extra.insert("profile_d".to_string(), content);
        }
    } else {
        b.extra.insert("profile_d_state".to_string(), "absent".to_string());
    }
    b
}

/// Reads the current DNS (per interface) and proxy settings for a backup,
/// using the same mechanism `set_dns` would pick.
pub fn read_network_settings() -> Result<(Vec<crate::backup::DnsBackup>, crate::backup::ProxyBackup)> {
    Ok((read_dns_settings()?, read_proxy_settings()))
}

/// Names of all NetworkManager connection profiles (active or not).
fn nm_connection_names() -> Vec<String> {
    run("nmcli", &["-t", "-f", "NAME", "connection", "show"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| split_nmcli(l).into_iter().next())
        .filter(|n| !n.is_empty())
        .collect()
}

fn restore_dns_nm(log: &mut Vec<String>, errors: &mut Vec<String>, d: &crate::backup::DnsBackup) {
    if !exists("nmcli") {
        log.push(t!("✖ {}: nmcli not found.", "✖ {}: nmcli bulunamadı.", d.interface));
        errors.push(d.interface.clone());
        return;
    }
    if !nm_connection_names().iter().any(|n| n == &d.interface) {
        log.push(t!("Connection '{}' no longer exists; skipped.", "'{}' bağlantısı artık yok; atlandı.", d.interface));
        return;
    }
    let servers = d.servers.as_ref().map(|s| s.join(",")).unwrap_or_default();
    let ignore = d
        .extra
        .get("ignore-auto-dns")
        .and_then(|s| crate::backup_parse_linux::nmcli_bool(s))
        .unwrap_or(if servers.is_empty() { "no" } else { "yes" });
    if try_run(
        log,
        "nmcli",
        &["connection", "modify", "id", d.interface.as_str(), "ipv4.dns", servers.as_str(), "ipv4.ignore-auto-dns", ignore],
    ) {
        // Re-apply only if it is active now (on whatever device it uses now).
        if let Some(c) = nm_active().into_iter().find(|c| c.name == d.interface) {
            nm_reapply(log, &c);
        }
    } else {
        errors.push(d.interface.clone());
    }
}

fn restore_dns_resolved(log: &mut Vec<String>, errors: &mut Vec<String>, d: &crate::backup::DnsBackup) {
    if !Path::new("/sys/class/net").join(&d.interface).exists() {
        log.push(t!("Interface '{}' no longer exists; skipped.", "'{}' arayüzü artık yok; atlandı.", d.interface));
        return;
    }
    if !exists("resolvectl") {
        log.push(t!("✖ {}: resolvectl not found.", "✖ {}: resolvectl bulunamadı.", d.interface));
        errors.push(d.interface.clone());
        return;
    }
    if !try_run(log, "resolvectl", &["revert", d.interface.as_str()]) {
        errors.push(d.interface.clone());
    }
}

fn restore_resolv_conf(log: &mut Vec<String>, errors: &mut Vec<String>, d: &crate::backup::DnsBackup) {
    let meta = fs::symlink_metadata(RESOLV);
    let present = meta.is_ok();
    let is_link = meta.map(|m| m.file_type().is_symlink()).unwrap_or(false);
    let result: std::io::Result<String> = (|| {
        if let Some(target) = d.extra.get("symlink") {
            if present {
                fs::remove_file(RESOLV)?;
            }
            std::os::unix::fs::symlink(target, RESOLV)?;
            Ok(t!("✔ {RESOLV} → {target} restored.", "✔ {RESOLV} → {target} geri yüklendi."))
        } else if d.extra.get("exists").map(String::as_str) == Some("no") {
            if present {
                fs::remove_file(RESOLV)?;
            }
            Ok(t!("✔ {RESOLV} removed (it did not exist before).", "✔ {RESOLV} silindi (önceden yoktu)."))
        } else if let Some(content) = d.extra.get("content") {
            if is_link {
                // It was a regular file; don't write through a symlink created since.
                fs::remove_file(RESOLV)?;
            }
            fs::write(RESOLV, content)?;
            Ok(t!("✔ {RESOLV} restored.", "✔ {RESOLV} geri yüklendi."))
        } else {
            Ok(t!("{RESOLV}: nothing saved; no changes made.", "{RESOLV}: kayıt yok; değişiklik yapılmadı."))
        }
    })();
    match result {
        Ok(msg) => {
            log.push(msg);
            // Asbrun's own copy is obsolete once the original is back.
            if Path::new(RESOLV_BAK).exists() && fs::remove_file(RESOLV_BAK).is_ok() {
                log.push(t!("{RESOLV_BAK} removed.", "{RESOLV_BAK} silindi."));
            }
        }
        Err(e) => {
            log.push(t!(
                "✖ Could not restore {RESOLV} (root required?): {e}",
                "✖ {RESOLV} geri yüklenemedi (root gerekli?): {e}"
            ));
            errors.push(RESOLV.to_string());
        }
    }
}

fn restore_proxy(log: &mut Vec<String>, errors: &mut Vec<String>, p: &crate::backup::ProxyBackup) {
    if GNOME_PROXY_KEYS.iter().any(|(k, _, _)| p.extra.contains_key(*k)) {
        if exists("gsettings") {
            sudo_warning(log);
            // Mode last, so the proxy turns on only once host/port are back.
            for (k, schema, key) in GNOME_PROXY_KEYS.iter().skip(1).chain(GNOME_PROXY_KEYS.iter().take(1)) {
                if let Some(v) = p.extra.get(*k) {
                    // The saved value is `gsettings get` output, valid input for `set`.
                    if !gsettings(log, &["set", schema, key, v.as_str()]) {
                        errors.push(format!("{schema} {key}"));
                    }
                }
            }
        } else {
            log.push(t!(
                "✖ gsettings not found; GNOME proxy not restored.",
                "✖ gsettings bulunamadı; GNOME proxy geri yüklenmedi."
            ));
            errors.push("gsettings".to_string());
        }
    }

    match p.extra.get("profile_d_state").map(String::as_str) {
        Some("present") => {
            let content = p.extra.get("profile_d").map(String::as_str).unwrap_or("");
            match fs::write(PROFILE_PROXY, content) {
                Ok(()) => log.push(t!("✔ {PROFILE_PROXY} restored.", "✔ {PROFILE_PROXY} geri yüklendi.")),
                Err(e) => {
                    log.push(t!("✖ Could not write {PROFILE_PROXY}: {e}", "✖ {PROFILE_PROXY} yazılamadı: {e}"));
                    errors.push(PROFILE_PROXY.to_string());
                }
            }
        }
        Some("absent") if Path::new(PROFILE_PROXY).exists() => match fs::remove_file(PROFILE_PROXY) {
            Ok(()) => log.push(t!("✔ {PROFILE_PROXY} removed.", "✔ {PROFILE_PROXY} silindi.")),
            Err(e) => {
                log.push(t!(
                    "✖ Could not remove {PROFILE_PROXY} (root required?): {e}",
                    "✖ {PROFILE_PROXY} silinemedi (root gerekli?): {e}"
                ));
                errors.push(PROFILE_PROXY.to_string());
            }
        },
        _ => {}
    }
}

/// Applies a backup taken by `read_network_settings`; returns a log.
/// Every item is attempted; if any fails, the whole log is returned as an
/// error so the backup is kept for another try.
pub fn restore_network(backup: &crate::backup::NetworkBackup) -> Result<String> {
    let mut log = vec![t!("Restoring your DNS and proxy settings...", "DNS ve proxy ayarlarınız geri yükleniyor...")];
    let mut errors: Vec<String> = Vec::new();

    for d in &backup.dns {
        log.push(format!("→ {}", d.interface));
        let fallback = if d.interface == RESOLV { KIND_RESOLV_CONF } else { KIND_NM };
        match d.extra.get("kind").map(String::as_str).unwrap_or(fallback) {
            KIND_NM => restore_dns_nm(&mut log, &mut errors, d),
            KIND_RESOLVED => restore_dns_resolved(&mut log, &mut errors, d),
            KIND_RESOLV_CONF => restore_resolv_conf(&mut log, &mut errors, d),
            other => log.push(t!(
                "Unknown backup entry type '{other}'; skipped.",
                "Bilinmeyen yedek kaydı türü '{other}'; atlandı."
            )),
        }
    }

    log.push("→ Proxy".to_string());
    restore_proxy(&mut log, &mut errors, &backup.proxy);

    match flush_dns() {
        Ok(s) => log.push(s),
        Err(e) => log.push(t!("✖ Could not flush the DNS cache: {e:#}", "✖ DNS önbelleği temizlenemedi: {e:#}")),
    }

    if !errors.is_empty() {
        bail!(
            "{}",
            t!(
                "Some settings could not be restored ({}); the backup is kept so you can try again.\n{}",
                "Bazı ayarlar geri yüklenemedi ({}); tekrar deneyebilmeniz için yedek saklanıyor.\n{}",
                errors.join(", "),
                log.join("\n")
            )
        );
    }
    Ok(log.join("\n"))
}

/// Every network adapter with its addresses (read-only): `ip -j` for links,
/// addresses and default routes, sysfs for type and speed, resolvectl (or
/// /etc/resolv.conf for the adapters in use) for DNS.
pub fn adapters() -> Result<Vec<crate::adapters::Adapter>> {
    use crate::adapters::{self as ad, Kind};
    let out = run("ip", &["-j", "addr", "show"])?;
    let mut list = ad::parse_ip_addr_json(&out);
    if list.is_empty() && !out.trim().starts_with('[') {
        bail!("{}", crate::ts("Couldn't read the network adapters (ip -j addr).", "Ağ bağdaştırıcıları okunamadı (ip -j addr)."));
    }
    let mut routes = ad::parse_ip_route_json(&run("ip", &["-j", "route", "show", "default"]).unwrap_or_default());
    for (dev, gws) in ad::parse_ip_route_json(&run("ip", &["-j", "-6", "route", "show", "default"]).unwrap_or_default()) {
        routes.entry(dev).or_default().extend(gws);
    }
    let dns = if exists("resolvectl") {
        ad::parse_resolvectl_dns(&run("resolvectl", &["dns"]).unwrap_or_default())
    } else {
        Default::default()
    };
    let global_dns = ad::parse_resolv_conf(&fs::read_to_string("/etc/resolv.conf").unwrap_or_default());
    for a in &mut list {
        let sys = Path::new("/sys/class/net").join(&a.name);
        a.is_virtual = !sys.join("device").exists();
        a.kind = if sys.join("wireless").exists() || sys.join("phy80211").exists() {
            Kind::Wifi
        } else if fs::read_to_string(sys.join("type")).is_ok_and(|t| t.trim() == "1") {
            Kind::Ethernet
        } else {
            Kind::Other
        };
        if a.up {
            a.speed_bps = fs::read_to_string(sys.join("speed"))
                .ok()
                .and_then(|s| s.trim().parse::<i64>().ok())
                .filter(|s| *s > 0)
                .map(|mbps| mbps as u64 * 1_000_000);
        }
        if let Ok(driver) = fs::read_link(sys.join("device/driver")) {
            if let Some(n) = driver.file_name() {
                a.description = format!("{} · {}", ad::kind_name(a.kind, a.is_virtual), n.to_string_lossy());
            }
        }
        if a.description.is_empty() {
            a.description = ad::kind_name(a.kind, a.is_virtual).to_string();
        }
        a.gateways = routes.remove(&a.name).unwrap_or_default();
        a.dns = dns.get(&a.name).cloned().unwrap_or_default();
        if a.dns.is_empty() && a.in_use() {
            a.dns = global_dns.clone();
        }
    }
    ad::sort(&mut list);
    Ok(list)
}

/// IPv4 neighbor (ARP) table entries of one adapter (read-only).
pub fn neighbors(adapter: &crate::adapters::Adapter) -> Result<Vec<crate::devices::Neighbor>> {
    let out = run("ip", &["-j", "-4", "neigh", "show"])?;
    Ok(crate::devices::parse_ip_neigh_json(&out, &adapter.name))
}

/// Wired physical adapters with link state and counters, from sysfs (read-only).
pub fn ethernet_links() -> Result<Vec<crate::ethernet::Link>> {
    let read = |p: &Path| fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    let mut out = Vec::new();
    for entry in fs::read_dir("/sys/class/net")?.flatten() {
        let sys = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let wired = sys.join("device").exists()
            && read(&sys.join("type")).as_deref() == Some("1")
            && !sys.join("wireless").exists()
            && !sys.join("phy80211").exists();
        if !wired {
            continue;
        }
        let connected = read(&sys.join("carrier")).as_deref() == Some("1");
        let mut stats = std::collections::BTreeMap::new();
        if let Ok(dir) = fs::read_dir(sys.join("statistics")) {
            for f in dir.flatten() {
                if let Some(v) = read(&f.path()).and_then(|s| s.parse().ok()) {
                    stats.insert(f.file_name().to_string_lossy().into_owned(), v);
                }
            }
        }
        let driver = fs::read_link(sys.join("device/driver")).ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        out.push(crate::ethernet::Link {
            description: driver.unwrap_or_else(|| "Ethernet".into()),
            connected,
            speed_bps: read(&sys.join("speed")).and_then(|s| s.parse::<i64>().ok()).filter(|s| *s > 0).map(|m| m as u64 * 1_000_000),
            full_duplex: match read(&sys.join("duplex")).as_deref() {
                Some("full") => Some(true),
                Some("half") => Some(false),
                _ => None,
            },
            mtu: read(&sys.join("mtu")).and_then(|s| s.parse().ok()),
            counters: crate::ethernet::counters_from_sysfs(&stats),
            link_changes: read(&sys.join("carrier_changes")).and_then(|s| s.parse::<u64>().ok()).map(|n| n / 2),
            name,
        });
    }
    out.sort_by(|a, b| (!a.connected, &a.name).cmp(&(!b.connected, &b.name)));
    Ok(out)
}

/// Open TCP connections, listening TCP sockets and UDP ports with their apps (read-only).
pub fn connections() -> Result<Vec<crate::connections::Conn>> {
    Ok(crate::connections::parse_ss(&run("ss", &["-tunapH"])?))
}

/// ufw or firewalld state and inbound rules, when installed (read-only).
pub fn firewall() -> Result<crate::firewall::Status> {
    if exists("ufw") {
        return Ok(crate::firewall::parse_ufw(&run("ufw", &["status", "verbose"])?));
    }
    if exists("firewall-cmd") {
        let state = run("firewall-cmd", &["--state"]).unwrap_or_default();
        let list = run("firewall-cmd", &["--list-all"]).unwrap_or_default();
        return Ok(crate::firewall::parse_firewalld(&state, &list));
    }
    Ok(crate::firewall::Status { backend: String::new(), profiles: Vec::new(), network: None, rules: Vec::new() })
}

fn firewall_read_only() -> anyhow::Error {
    anyhow::anyhow!(
        "{}",
        crate::ts(
            "Asbrun doesn't change ufw or firewalld rules. Use your firewall tool, for example `sudo ufw deny <port>` or `sudo ufw delete <rule number>`.",
            "Asbrun ufw veya firewalld kurallarını değiştirmez. Güvenlik duvarı aracınızı kullanın, örneğin `sudo ufw deny <port>` ya da `sudo ufw delete <kural numarası>`."
        )
    )
}

/// Not supported: Linux firewall rules stay read-only.
pub fn firewall_app_off(_app: &str) -> Result<Vec<String>> {
    Err(firewall_read_only())
}

/// Not supported: Linux firewall rules stay read-only.
pub fn firewall_app_on(_app: &str, _ids: &[String]) -> Result<()> {
    Err(firewall_read_only())
}

/// Which adapter carries internet traffic (a route lookup for public
/// addresses, nothing is sent) and whether DNS over TLS is on (read-only).
pub fn privacy_routes() -> Result<crate::privacy::Routes> {
    let get = |args: &[&str]| run("ip", args).ok().and_then(|o| crate::privacy::parse_ip_route_get(&o));
    let dot = if exists("resolvectl") { run("resolvectl", &["status"]).ok().and_then(|o| crate::privacy::parse_resolvectl_dot(&o)) } else { None };
    Ok(crate::privacy::Routes { v4: get(&["-j", "route", "get", "1.1.1.1"]), v6: get(&["-j", "-6", "route", "get", "2606:4700:4700::1111"]), encrypted_dns: dot })
}
