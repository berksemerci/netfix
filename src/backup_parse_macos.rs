//! Pure parsers for macOS `networksetup -get*` output, used by the macOS
//! backup/restore code. Kept OS-independent so the tests run everywhere.

/// Separator between service name and setting in `ProxyBackup.extra` keys.
pub const SEP: char = '\u{1f}';

/// Key suffixes stored in `ProxyBackup.extra` ("<service>\u{1f}<suffix>").
pub const WEB: &str = "web";
pub const SECURE_WEB: &str = "secureweb";
pub const SOCKS: &str = "socks";
pub const BYPASS: &str = "bypass";
pub const AUTO_PROXY: &str = "autoproxy";
pub const AUTO_DISCOVERY: &str = "autodiscovery";

/// `"<service>\u{1f}<suffix>"`.
pub fn key(service: &str, suffix: &str) -> String {
    format!("{service}{SEP}{suffix}")
}

/// Splits a key made by [`key`] into (service, suffix).
pub fn split_key(k: &str) -> Option<(&str, &str)> {
    k.rsplit_once(SEP)
}

/// Value of the first `Name: value` line (case-insensitive name), trimmed.
fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

fn yes(v: &str) -> bool {
    matches!(v.to_ascii_lowercase().as_str(), "yes" | "on" | "1" | "true")
}

/// Output of `-getdnsservers <svc>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsServers {
    /// "There aren't any DNS Servers set on <svc>."
    Automatic,
    Static(Vec<String>),
}

/// Parses `-getdnsservers`; `None` if the output is not recognised
/// (e.g. an error message).
pub fn parse_dns_servers(text: &str) -> Option<DnsServers> {
    if text.contains("aren't any DNS Servers") || text.contains("aren’t any DNS Servers") {
        return Some(DnsServers::Automatic);
    }
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return Some(DnsServers::Automatic);
    }
    // Every line must be an address; otherwise it's an error we don't understand.
    lines
        .iter()
        .all(|l| l.parse::<std::net::IpAddr>().is_ok())
        .then(|| DnsServers::Static(lines.iter().map(|s| s.to_string()).collect()))
}

/// One of the web / secure web / SOCKS proxies of a service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProxyEntry {
    pub enabled: bool,
    pub server: String,
    pub port: String,
    pub authenticated: bool,
}

impl ProxyEntry {
    /// "enabled|server|port|auth" with 1/0 flags.
    pub fn encode(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            u8::from(self.enabled),
            self.server,
            self.port,
            u8::from(self.authenticated)
        )
    }

    /// Inverse of [`encode`](Self::encode); the auth field is optional.
    pub fn decode(s: &str) -> Option<Self> {
        let mut it = s.split('|');
        let enabled = it.next()? == "1";
        let server = it.next()?.to_string();
        let port = it.next()?.to_string();
        let authenticated = it.next() == Some("1");
        Some(Self { enabled, server, port, authenticated })
    }

    /// Server and port are set (port 0 means "none").
    pub fn has_server(&self) -> bool {
        !self.server.is_empty() && !self.port.is_empty() && self.port != "0"
    }

    /// "host:port", if there is a server.
    pub fn address(&self) -> Option<String> {
        self.has_server().then(|| format!("{}:{}", self.server, self.port))
    }
}

/// Parses `-getwebproxy`, `-getsecurewebproxy` or `-getsocksfirewallproxy`:
/// ```text
/// Enabled: Yes
/// Server: proxy.example.com
/// Port: 8080
/// Authenticated Proxy Enabled: 0
/// ```
pub fn parse_proxy(text: &str) -> Option<ProxyEntry> {
    let enabled = yes(field(text, "Enabled")?);
    let server = field(text, "Server").unwrap_or("").to_string();
    let port = field(text, "Port").unwrap_or("").to_string();
    let authenticated = field(text, "Authenticated Proxy Enabled").is_some_and(yes);
    Some(ProxyEntry { enabled, server, port, authenticated })
}

/// Parses `-getproxybypassdomains`: one domain per line, or none for
/// "There aren't any bypass domains set on <svc>."
pub fn parse_bypass(text: &str) -> Vec<String> {
    if text.contains("aren't any bypass domains") || text.contains("aren’t any bypass domains") {
        return Vec::new();
    }
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("**"))
        .map(String::from)
        .collect()
}

/// Automatic proxy configuration (PAC URL) of a service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AutoProxy {
    pub enabled: bool,
    pub url: String,
}

impl AutoProxy {
    /// "enabled|url" with a 1/0 flag (the URL may itself contain '|').
    pub fn encode(&self) -> String {
        format!("{}|{}", u8::from(self.enabled), self.url)
    }

    pub fn decode(s: &str) -> Option<Self> {
        let (e, url) = s.split_once('|')?;
        Some(Self { enabled: e == "1", url: url.to_string() })
    }
}

/// Parses `-getautoproxyurl`:
/// ```text
/// URL: http://wpad/wpad.dat
/// Enabled: Yes
/// ```
/// "(null)" means no URL.
pub fn parse_auto_proxy(text: &str) -> Option<AutoProxy> {
    let enabled = yes(field(text, "Enabled")?);
    let url = field(text, "URL").unwrap_or("");
    let url = if url == "(null)" { "" } else { url };
    Some(AutoProxy { enabled, url: url.to_string() })
}

/// Parses `-getproxyautodiscovery` ("Auto Proxy Discovery: On").
pub fn parse_auto_discovery(text: &str) -> Option<bool> {
    field(text, "Auto Proxy Discovery").map(yes)
}

/// All services from `-listallnetworkservices`, disabled ones included
/// (their leading '*' removed).
pub fn parse_all_services(text: &str) -> Vec<String> {
    text.lines()
        .skip(1) // "An asterisk (*) denotes that a network service is disabled."
        .map(|l| l.trim().trim_start_matches('*').trim())
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dns_automatic() {
        assert_eq!(
            parse_dns_servers("There aren't any DNS Servers set on Wi-Fi.\n"),
            Some(DnsServers::Automatic)
        );
    }

    #[test]
    fn dns_static() {
        assert_eq!(
            parse_dns_servers("1.1.1.1\n2606:4700:4700::1111\n"),
            Some(DnsServers::Static(vec!["1.1.1.1".into(), "2606:4700:4700::1111".into()]))
        );
    }

    #[test]
    fn dns_error_unrecognised() {
        assert_eq!(parse_dns_servers("** Error: The parameters were not valid.\n"), None);
    }

    #[test]
    fn proxy_enabled() {
        let p = parse_proxy("Enabled: Yes\nServer: proxy.local\nPort: 3128\nAuthenticated Proxy Enabled: 1\n").unwrap();
        assert_eq!(
            p,
            ProxyEntry { enabled: true, server: "proxy.local".into(), port: "3128".into(), authenticated: true }
        );
        assert_eq!(p.address().as_deref(), Some("proxy.local:3128"));
        assert_eq!(ProxyEntry::decode(&p.encode()), Some(p));
    }

    #[test]
    fn proxy_disabled_empty() {
        let p = parse_proxy("Enabled: No\nServer: \nPort: 0\nAuthenticated Proxy Enabled: 0\n").unwrap();
        assert!(!p.enabled && !p.has_server() && !p.authenticated);
        assert_eq!(p.address(), None);
        assert_eq!(ProxyEntry::decode(&p.encode()), Some(p));
    }

    #[test]
    fn proxy_decode_three_fields() {
        assert_eq!(
            ProxyEntry::decode("1|h|80"),
            Some(ProxyEntry { enabled: true, server: "h".into(), port: "80".into(), authenticated: false })
        );
        assert_eq!(ProxyEntry::decode("garbage"), None);
    }

    #[test]
    fn proxy_unrecognised() {
        assert_eq!(parse_proxy("** Error: unknown service\n"), None);
    }

    #[test]
    fn bypass() {
        assert!(parse_bypass("There aren't any bypass domains set on Wi-Fi.\n").is_empty());
        assert_eq!(parse_bypass("*.local\n169.254/16\n"), vec!["*.local", "169.254/16"]);
    }

    #[test]
    fn auto_proxy() {
        let a = parse_auto_proxy("URL: (null)\nEnabled: No\n").unwrap();
        assert_eq!(a, AutoProxy { enabled: false, url: String::new() });
        let a = parse_auto_proxy("URL: http://wpad/wpad.dat?a=1|2\nEnabled: Yes\n").unwrap();
        assert_eq!(a.url, "http://wpad/wpad.dat?a=1|2");
        assert!(a.enabled);
        assert_eq!(AutoProxy::decode(&a.encode()), Some(a));
    }

    #[test]
    fn auto_discovery() {
        assert_eq!(parse_auto_discovery("Auto Proxy Discovery: On\n"), Some(true));
        assert_eq!(parse_auto_discovery("Auto Proxy Discovery: Off\n"), Some(false));
        assert_eq!(parse_auto_discovery("nonsense"), None);
    }

    #[test]
    fn all_services() {
        let out = "An asterisk (*) denotes that a network service is disabled.\nWi-Fi\n*Thunderbolt Bridge\nUSB 10/100/1000 LAN\n";
        assert_eq!(parse_all_services(out), vec!["Wi-Fi", "Thunderbolt Bridge", "USB 10/100/1000 LAN"]);
    }

    #[test]
    fn keys() {
        let k = key("Wi-Fi", WEB);
        assert_eq!(split_key(&k), Some(("Wi-Fi", WEB)));
    }
}
