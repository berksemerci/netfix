//! Local privacy check (Tests › Privacy check, `asbrun privacy`).
//!
//! Looks only at this computer's settings: VPN adapters, which adapter
//! carries internet traffic (a route lookup, nothing is sent), DNS servers,
//! encrypted DNS, the system proxy and IPv6. It can't see the public IP or
//! what really reaches a server. Nothing is sent, nothing is saved.

use crate::adapters::Adapter;
use crate::connections::{scope_of, Scope};

/// What the platform reports besides the adapters.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Routes {
    /// Adapter (name, or BSD device on macOS) that carries IPv4 internet traffic.
    pub v4: Option<String>,
    /// Same for IPv6 (`None` = no IPv6 route to the internet).
    pub v6: Option<String>,
    /// Encrypted DNS (DNS over HTTPS / TLS) set in the system; `None` = unknown.
    pub encrypted_dns: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Proxy {
    pub enabled: bool,
    pub server: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Check,
    Info,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub title: String,
    pub level: Level,
    pub detail: String,
    /// Page key that can fix it ("dns", "proxy").
    pub fix_page: Option<&'static str>,
}

const VPN_WORDS: &[&str] = &[
    "wireguard", "openvpn", "tap-windows", "tap-win32", "wintun", "vpn", "nordlynx", "anyconnect", "fortinet", "forticlient", "globalprotect", "pangp",
    "juniper", "pulse secure", "sonicwall", "ipsec", "l2tp", "pptp", "mullvad", "surfshark", "tailscale", "zerotier", "utun", "ppp",
];

/// A VPN or tunnel adapter, by name or driver.
pub fn is_vpn(a: &Adapter) -> bool {
    let s = format!("{} {}", a.name, a.description).to_ascii_lowercase();
    VPN_WORDS.iter().any(|w| s.contains(w)) || s.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.starts_with("tun") && w[3..].chars().all(|c| c.is_ascii_digit()) || w.starts_with("wg") && w.len() > 2 && w[2..].chars().all(|c| c.is_ascii_digit()))
}

fn find<'a>(adapters: &'a [Adapter], iface: &Option<String>) -> Option<&'a Adapter> {
    let i = iface.as_deref()?;
    adapters.iter().find(|a| a.name == i || a.description == i)
}

/// "192.168.1.1 (your router)", "8.8.8.8 (Google)".
fn describe_dns(ip: &str, gateways: &[String]) -> String {
    let who = if gateways.iter().any(|g| g == ip) {
        crate::ts("your router", "modeminiz")
    } else if let Some(p) = crate::dnsbench::servers(&[]).into_iter().find(|s| s.provider.is_some() && s.addr.to_string() == ip) {
        return format!("{ip} ({})", p.name);
    } else if scope_of(ip) == Scope::Local {
        crate::ts("on your local network", "yerel ağınızda")
    } else {
        return ip.to_string();
    };
    format!("{ip} ({who})")
}

/// The checks, worst first.
pub fn check(adapters: &[Adapter], routes: &Routes, proxy: &Proxy) -> Vec<Item> {
    let up: Vec<&Adapter> = adapters.iter().filter(|a| a.up).collect();
    let vpns: Vec<&Adapter> = up.iter().copied().filter(|a| is_vpn(a)).collect();
    let v4 = find(adapters, &routes.v4);
    let v6 = find(adapters, &routes.v6);
    let vpn_default = v4.is_some_and(is_vpn);
    let mut items = Vec::new();

    // VPN
    let vpn_item = match (vpns.first(), vpn_default) {
        (None, _) => Item { title: "VPN".into(), level: Level::Info, detail: crate::ts("No VPN is connected. Your provider can see which servers you connect to; that's normal at home.", "Bağlı VPN yok. İnternet sağlayıcınız hangi sunuculara bağlandığınızı görebilir; evde bu normaldir.").into(), fix_page: None },
        (Some(_), true) => Item { title: "VPN".into(), level: Level::Ok, detail: t!("\"{}\" is connected and carries your internet traffic.", "\"{}\" bağlı ve internet trafiğinizi taşıyor.", v4.map(|a| a.name.as_str()).unwrap_or("")), fix_page: None },
        (Some(v), false) => Item {
            title: "VPN".into(),
            level: Level::Info,
            detail: t!(
                "\"{}\" is connected, but internet traffic goes through \"{}\". The VPN only carries some addresses (split tunnel), or it's a private network like Tailscale.",
                "\"{}\" bağlı, ama internet trafiği \"{}\" üzerinden gidiyor. VPN yalnızca bazı adresleri taşıyor (bölünmüş tünel) ya da Tailscale gibi özel bir ağ.",
                v.name,
                v4.map(|a| a.name.as_str()).unwrap_or("?")
            ),
            fix_page: None,
        },
    };

    // DNS
    let dns_item = if vpn_default {
        let vpn = v4.expect("vpn_default implies v4");
        let leaks: Vec<String> = up
            .iter()
            .filter(|a| !is_vpn(a))
            .flat_map(|a| a.dns.iter().filter(|d| !vpn.dns.contains(d)).map(move |d| (a, d)))
            .map(|(a, d)| format!("\"{}\" {}", a.name, describe_dns(d, &a.gateways)))
            .collect();
        if leaks.is_empty() {
            Item { title: crate::ts("DNS", "DNS").into(), level: Level::Ok, detail: crate::ts("Lookups go through the VPN too.", "Sorgular da VPN üzerinden gidiyor.").into(), fix_page: None }
        } else {
            Item {
                title: crate::ts("DNS outside the VPN", "VPN dışındaki DNS").into(),
                level: Level::Check,
                detail: t!(
                    "{} is still set while the VPN is up, so your provider may see which sites you look up. Fix: let the VPN app set DNS, or pick a DNS provider under Configure › DNS.",
                    "VPN açıkken {} hâlâ ayarlı; internet sağlayıcınız hangi siteleri sorguladığınızı görebilir. Çözüm: DNS'i VPN uygulamasının ayarlamasına izin verin ya da Yapılandırma › DNS'ten bir DNS sağlayıcısı seçin.",
                    leaks.join(", ")
                ),
                fix_page: Some("dns"),
            }
        }
    } else {
        let servers: Vec<String> = v4.map(|a| a.dns.iter().map(|d| describe_dns(d, &a.gateways)).collect()).unwrap_or_default();
        Item {
            title: crate::ts("DNS", "DNS").into(),
            level: Level::Info,
            detail: if servers.is_empty() {
                crate::ts("No DNS server found for the adapter in use.", "Kullanılan bağdaştırıcı için DNS sunucusu bulunamadı.").into()
            } else {
                t!("Lookups go to {}. That server can see which sites you look up.", "Sorgular {} adresine gidiyor. Bu sunucu hangi siteleri sorguladığınızı görebilir.", servers.join(", "))
            },
            fix_page: Some("dns"),
        }
    };

    let doh_item = Item {
        title: crate::ts("Encrypted DNS", "Şifreli DNS").into(),
        level: if routes.encrypted_dns == Some(true) { Level::Ok } else { Level::Info },
        detail: match routes.encrypted_dns {
            Some(true) => crate::ts("On in the system settings: lookups are encrypted on the way to the DNS server.", "Sistem ayarlarında açık: sorgular DNS sunucusuna şifreli gider.").into(),
            Some(false) => crate::ts("Off in the system settings, which is normal on most computers. Lookups travel unencrypted. Browsers may still use their own secure DNS.", "Sistem ayarlarında kapalı; çoğu bilgisayarda böyledir. Sorgular şifresiz gider. Tarayıcılar yine de kendi güvenli DNS'lerini kullanıyor olabilir.").into(),
            None => crate::ts("Couldn't tell on this system. Browsers may use their own secure DNS.", "Bu sistemde anlaşılamadı. Tarayıcılar kendi güvenli DNS'lerini kullanıyor olabilir.").into(),
        },
        fix_page: None,
    };

    let proxy_item = match (proxy.enabled, &proxy.server) {
        (true, Some(s)) => Item {
            title: crate::ts("Proxy", "Proxy").into(),
            level: Level::Info,
            detail: t!("Apps that follow the system proxy send traffic through {s}. Make sure you trust it.", "Sistem proxy'sine uyan uygulamalar trafiği {s} üzerinden gönderir. Güvendiğiniz bir sunucu olduğundan emin olun."),
            fix_page: Some("proxy"),
        },
        (true, None) => Item { title: crate::ts("Proxy", "Proxy").into(), level: Level::Info, detail: crate::ts("A proxy is on (automatic configuration).", "Bir proxy açık (otomatik yapılandırma).").into(), fix_page: Some("proxy") },
        _ => Item { title: crate::ts("Proxy", "Proxy").into(), level: Level::Ok, detail: crate::ts("None set.", "Ayarlı değil.").into(), fix_page: None },
    };

    let v6_item = match (vpn_default, v6) {
        (true, Some(a)) if !is_vpn(a) => Item {
            title: crate::ts("IPv6 outside the VPN", "VPN dışındaki IPv6").into(),
            level: Level::Check,
            detail: t!(
                "The VPN carries IPv4, but IPv6 goes straight out through \"{}\". Sites reachable over IPv6 see your real address. Fix: turn on IPv6 in the VPN app, or its leak protection.",
                "VPN IPv4'ü taşıyor, ama IPv6 doğrudan \"{}\" üzerinden çıkıyor. IPv6 ile ulaşılan siteler gerçek adresinizi görür. Çözüm: VPN uygulamasında IPv6'yı ya da sızıntı korumasını açın.",
                a.name
            ),
            fix_page: None,
        },
        (true, Some(_)) => Item { title: "IPv6".into(), level: Level::Ok, detail: crate::ts("Goes through the VPN too.", "O da VPN üzerinden gidiyor.").into(), fix_page: None },
        (true, None) => Item { title: "IPv6".into(), level: Level::Ok, detail: crate::ts("No IPv6 internet route, so nothing can bypass the VPN this way.", "IPv6 internet yolu yok; VPN bu yoldan atlanamaz.").into(), fix_page: None },
        (false, Some(a)) => Item { title: "IPv6".into(), level: Level::Info, detail: t!("On, through \"{}\".", "Açık, \"{}\" üzerinden.", a.name), fix_page: None },
        (false, None) => Item { title: "IPv6".into(), level: Level::Info, detail: crate::ts("No IPv6 internet connection.", "IPv6 internet bağlantısı yok.").into(), fix_page: None },
    };

    items.extend([dns_item, vpn_item, doh_item, proxy_item, v6_item]);
    // Things to look at first, otherwise in this order.
    items.sort_by_key(|i| i.level != Level::Check);
    items
}

/// Headline and explanation.
pub fn summary(items: &[Item]) -> (String, String) {
    let checks: Vec<&Item> = items.iter().filter(|i| i.level == Level::Check).collect();
    match checks.len() {
        0 => (
            crate::ts("Nothing to fix", "Düzeltilecek bir şey yok").into(),
            crate::ts("Your settings don't reveal more than they need to. The notes below say who can see what.", "Ayarlarınız gerekenden fazlasını açığa vermiyor. Aşağıdaki notlar kimin neyi görebildiğini anlatıyor.").into(),
        ),
        1 => (crate::ts("1 thing to look at", "Bakılması gereken 1 şey").into(), checks[0].detail.split(". Fix:").next().unwrap_or("").split(". Çözüm:").next().unwrap_or("").trim_end_matches('.').to_string() + "."),
        n => (t!("{n} things to look at", "Bakılması gereken {n} şey"), checks.iter().map(|c| c.title.clone()).collect::<Vec<_>>().join(", ") + "."),
    }
}

/// Reads everything and checks it (read-only).
pub fn read() -> anyhow::Result<Vec<Item>> {
    let adapters = crate::adapters::read()?;
    let routes = crate::platform::privacy_routes().unwrap_or_default();
    let proxy = crate::platform::read_network_settings().map(|(_, p)| Proxy { enabled: p.enabled, server: p.server }).unwrap_or_default();
    Ok(check(&adapters, &routes, &proxy))
}

/// Plain-text report (CLI).
pub fn report(items: &[Item]) -> String {
    let (t, d) = summary(items);
    let mut out = format!("{t}\n{d}\n\n");
    for i in items {
        let mark = match i.level {
            Level::Ok => "✓",
            Level::Check => "!",
            Level::Info => "–",
        };
        out.push_str(&format!("{mark} {}\n  {}\n", i.title, i.detail));
    }
    out
}

// ------------------------------------------------------------------ parsers

/// `ip -j route get <addr>` (Linux) → device.
pub fn parse_ip_route_get(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.as_array()?.first()?.get("dev")?.as_str().map(str::to_string)
}

/// `route -n get <addr>` (macOS) → interface.
pub fn parse_route_get_iface(out: &str) -> Option<String> {
    out.lines().find_map(|l| l.trim().strip_prefix("interface:").map(|s| s.trim().to_string()))
}

/// `resolvectl status` → encrypted DNS on (+DNSOverTLS / DNSOverTLS=yes).
pub fn parse_resolvectl_dot(out: &str) -> Option<bool> {
    if out.contains("+DNSOverTLS") || out.contains("DNSOverTLS=yes") || out.contains("DNSOverTLS=opportunistic") {
        Some(true)
    } else if out.contains("-DNSOverTLS") || out.contains("DNSOverTLS=no") {
        Some(false)
    } else {
        None
    }
}

/// Sample situation for screenshots: a VPN with DNS still going to the router.
pub fn demo() -> Vec<Item> {
    use crate::adapters::Kind;
    let a = |name: &str, desc: &str, dns: &[&str], gw: &[&str], v6: bool| Adapter {
        name: name.into(),
        description: desc.into(),
        kind: if name == "Ethernet" { Kind::Ethernet } else { Kind::Other },
        up: true,
        is_virtual: name != "Ethernet",
        dns: dns.iter().map(|s| s.to_string()).collect(),
        gateways: gw.iter().map(|s| s.to_string()).collect(),
        ipv6: if v6 { vec!["2a02:1:2::5/64".into()] } else { Vec::new() },
        ..Default::default()
    };
    let adapters = vec![a("Ethernet", "Realtek PCIe 2.5GbE Family Controller", &["192.168.1.1"], &["192.168.1.1"], true), a("WireGuard", "WireGuard Tunnel", &["10.64.0.1"], &[], true)];
    let routes = Routes { v4: Some("WireGuard".into()), v6: Some("WireGuard".into()), encrypted_dns: Some(false) };
    check(&adapters, &routes, &Proxy::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(name: &str, desc: &str, dns: &[&str], gw: &[&str]) -> Adapter {
        Adapter { name: name.into(), description: desc.into(), up: true, dns: dns.iter().map(|s| s.to_string()).collect(), gateways: gw.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn vpn_detection() {
        assert!(is_vpn(&adapter("WireGuard", "WireGuard Tunnel", &[], &[])));
        assert!(is_vpn(&adapter("Ethernet 3", "TAP-Windows Adapter V9", &[], &[])));
        assert!(is_vpn(&adapter("tun0", "tun0", &[], &[])));
        assert!(is_vpn(&adapter("wg0", "wg0", &[], &[])));
        assert!(!is_vpn(&adapter("Ethernet", "Realtek PCIe 2.5GbE Family Controller", &[], &[])));
        assert!(!is_vpn(&adapter("Wi-Fi", "Intel(R) Wi-Fi 6E AX211", &[], &[])));
    }

    #[test]
    fn checks() {
        crate::i18n::set_lang(crate::Lang::En);
        let d = demo();
        assert_eq!(d[0].level, Level::Check);
        assert_eq!(d[0].title, "DNS outside the VPN");
        assert!(d[0].detail.contains("\"Ethernet\" 192.168.1.1 (your router)"));
        let (t, s) = summary(&d);
        assert_eq!(t, "1 thing to look at");
        assert!(s.ends_with("may see which sites you look up."));

        let eth = adapter("Ethernet", "Realtek", &["192.168.1.1"], &["192.168.1.1"]);
        let vpn = adapter("WireGuard", "WireGuard Tunnel", &["10.64.0.1"], &[]);
        // No VPN: nothing to fix.
        let r = Routes { v4: Some("Ethernet".into()), v6: None, encrypted_dns: Some(false) };
        let items = check(std::slice::from_ref(&eth), &r, &Proxy::default());
        assert!(items.iter().all(|i| i.level != Level::Check));
        assert_eq!(summary(&items).0, "Nothing to fix");
        // VPN with IPv6 leaking out of Ethernet.
        let mut eth_ok = eth.clone();
        eth_ok.dns.clear();
        let r = Routes { v4: Some("WireGuard".into()), v6: Some("Ethernet".into()), encrypted_dns: None };
        let items = check(&[eth_ok, vpn.clone()], &r, &Proxy { enabled: true, server: Some("10.0.0.5:8080".into()) });
        assert_eq!(items[0].title, "IPv6 outside the VPN");
        assert!(items.iter().any(|i| i.title == "Proxy" && i.detail.contains("10.0.0.5:8080")));
        // Split tunnel VPN.
        let r = Routes { v4: Some("Ethernet".into()), ..Default::default() };
        let items = check(&[eth, vpn], &r, &Proxy::default());
        assert!(items.iter().any(|i| i.title == "VPN" && i.detail.contains("split tunnel")));
    }

    #[test]
    fn parsers() {
        assert_eq!(parse_ip_route_get(r#"[{"dst":"1.1.1.1","gateway":"192.168.1.1","dev":"wlp2s0","prefsrc":"192.168.1.5","flags":[],"uid":1000,"cache":[]}]"#).as_deref(), Some("wlp2s0"));
        assert_eq!(parse_route_get_iface("   route to: one.one.one.one\ndestination: default\n    gateway: 192.168.1.1\n  interface: en0\n").as_deref(), Some("en0"));
        assert_eq!(parse_resolvectl_dot("Global\n       Protocols: +LLMNR +mDNS -DNSOverTLS DNSSEC=no/unsupported\n"), Some(false));
        assert_eq!(parse_resolvectl_dot("Protocols: +DNSOverTLS"), Some(true));
        assert_eq!(parse_resolvectl_dot(""), None);
    }
}
