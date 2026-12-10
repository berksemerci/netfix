//! Firewall overview (Configure › Firewall, `asbrun firewall`).
//!
//! Read-only: whether the firewall is on for the network in use and which
//! enabled inbound rules apply to it. Nothing is changed, nothing is sent.
//! - Windows: the Windows Firewall COM API (HNetCfg.FwPolicy2).
//! - macOS: the application firewall (socketfilterfw).
//! - Linux: ufw or firewalld, when installed.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileKind {
    Domain,
    Private,
    Public,
    /// Firewalls without profiles (macOS, Linux).
    Single,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub kind: ProfileKind,
    pub enabled: bool,
    /// Incoming connections are blocked unless a rule allows them.
    pub inbound_block: Option<bool>,
    pub outbound_allow: Option<bool>,
    /// Used by the network you're on.
    pub active: bool,
}

/// One enabled inbound rule that applies to the network in use.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub name: String,
    /// Program file name, when the rule is for one app.
    pub app: Option<String>,
    /// "TCP", "UDP", "ICMP" or "" (any).
    pub protocol: String,
    /// "445,139" or "" (any).
    pub ports: String,
    /// Only from the local network.
    pub local_only: bool,
    pub allow: bool,
    /// Comes with the operating system.
    pub system: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    /// "Windows Firewall", "macOS firewall", "ufw", "firewalld" or "" (none found).
    pub backend: String,
    pub profiles: Vec<Profile>,
    /// Name of the network in use (Windows).
    pub network: Option<String>,
    pub rules: Vec<Rule>,
}

impl Status {
    pub fn on(&self) -> bool {
        let active: Vec<&Profile> = self.profiles.iter().filter(|p| p.active).collect();
        !active.is_empty() && active.iter().all(|p| p.enabled)
    }
}

pub fn profile_name(k: ProfileKind) -> &'static str {
    match k {
        ProfileKind::Domain => crate::ts("Domain", "Etki alanı"),
        ProfileKind::Private => crate::ts("Private", "Özel"),
        ProfileKind::Public => crate::ts("Public", "Ortak"),
        ProfileKind::Single => crate::ts("Firewall", "Güvenlik duvarı"),
    }
}

pub fn profile_hint(k: ProfileKind) -> &'static str {
    match k {
        ProfileKind::Domain => crate::ts("work networks", "iş ağları"),
        ProfileKind::Private => crate::ts("home networks", "ev ağları"),
        ProfileKind::Public => crate::ts("cafés, airports", "kafeler, havalimanları"),
        ProfileKind::Single => "",
    }
}

/// Headline and explanation.
pub fn verdict(s: &Status) -> (String, String) {
    if s.backend.is_empty() {
        return (
            crate::ts("No firewall tool found", "Güvenlik duvarı aracı bulunamadı").into(),
            crate::ts(
                "Asbrun reads ufw and firewalld; neither is installed. The system may still filter traffic with nftables or iptables rules, which Asbrun doesn't read.",
                "Asbrun ufw ve firewalld'u okur; ikisi de kurulu değil. Sistem trafiği yine de nftables veya iptables kurallarıyla süzüyor olabilir; Asbrun bunları okumaz.",
            )
            .into(),
        );
    }
    let active = s.profiles.iter().find(|p| p.active);
    let net = s.network.clone().unwrap_or_default();
    if !s.on() {
        let how = if cfg!(windows) {
            crate::ts("Turn it on in Windows Security › Firewall & network protection.", "Windows Güvenliği › Güvenlik duvarı ve ağ koruması bölümünden açın.")
        } else if cfg!(target_os = "macos") {
            crate::ts("macOS ships with it off. If you use public networks, turn it on in System Settings › Network › Firewall.", "macOS'ta varsayılan olarak kapalıdır. Ortak ağlar kullanıyorsanız Sistem Ayarları › Ağ › Güvenlik Duvarı'ndan açın.")
        } else {
            crate::ts("Turn it on with your firewall tool, for example `sudo ufw enable`.", "Güvenlik duvarı aracınızla açın, örneğin `sudo ufw enable`.")
        };
        return (crate::ts("The firewall is off for this network", "Güvenlik duvarı bu ağda kapalı").into(), how.into());
    }
    let mut d = match active {
        Some(p) if p.kind != ProfileKind::Single && !net.is_empty() => {
            t!("\"{net}\" uses the {} profile.", "\"{net}\" ağı {} profilini kullanıyor.", profile_name(p.kind))
        }
        Some(p) if p.kind != ProfileKind::Single => t!("This network uses the {} profile.", "Bu ağ {} profilini kullanıyor.", profile_name(p.kind)),
        _ => String::new(),
    };
    if active.and_then(|p| p.inbound_block) != Some(false) {
        if !d.is_empty() {
            d.push(' ');
        }
        d.push_str(crate::ts(
            "Connections from other devices are blocked unless a rule below allows them.",
            "Diğer cihazlardan gelen bağlantılar, aşağıdaki bir kural izin vermedikçe engellenir.",
        ));
    }
    (crate::ts("The firewall is on for this network", "Güvenlik duvarı bu ağda açık").into(), d)
}

/// Rules of one app or feature, merged.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub protocols: Vec<String>,
    pub ports: Vec<String>,
    pub local_only: bool,
    pub system: bool,
}

impl Group {
    /// "TCP, UDP · any port · local network".
    pub fn detail(&self) -> String {
        let protos = if self.protocols.is_empty() || self.protocols.iter().any(|p| p.is_empty()) {
            crate::ts("any protocol", "tüm protokoller").to_string()
        } else {
            self.protocols.join(", ")
        };
        let ports = if self.ports.is_empty() || self.ports.iter().any(|p| p.is_empty()) {
            crate::ts("any port", "tüm portlar").to_string()
        } else {
            let mut all: Vec<&str> = self.ports.iter().flat_map(|p| p.split(',')).map(str::trim).collect();
            all.dedup();
            let more = all.len().saturating_sub(4);
            all.truncate(4);
            let mut s = all.join(", ");
            if more > 0 {
                s.push_str(&format!(" +{more}"));
            }
            s
        };
        let mut out = format!("{protos} · {ports}");
        if self.local_only {
            out.push_str(&format!(" · {}", crate::ts("local network", "yerel ağ")));
        }
        out
    }
}

/// "File and Printer Sharing (SMB-In)" → "File and Printer Sharing";
/// Store app resource names → their package name.
pub fn clean_name(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("@{") {
        let pkg = rest.split(['_', '?', '}']).next().unwrap_or(rest);
        return pkg.to_string();
    }
    let trimmed = match name.rfind(" (") {
        Some(i) if name.ends_with(')') && i > 0 => &name[..i],
        _ => name,
    };
    trimmed.trim().to_string()
}

/// Groups rules by app (or feature), allowed or blocked ones.
pub fn groups(rules: &[Rule], allow: bool) -> Vec<Group> {
    let mut m: BTreeMap<String, Group> = BTreeMap::new();
    for r in rules.iter().filter(|r| r.allow == allow) {
        let name = r.app.clone().unwrap_or_else(|| clean_name(&r.name));
        let g = m.entry(name.to_lowercase()).or_insert_with(|| Group { name: name.clone(), protocols: Vec::new(), ports: Vec::new(), local_only: true, system: r.system });
        if !g.protocols.contains(&r.protocol) {
            g.protocols.push(r.protocol.clone());
        }
        if !g.ports.contains(&r.ports) {
            g.ports.push(r.ports.clone());
        }
        g.local_only &= r.local_only;
        g.system &= r.system;
    }
    let mut v: Vec<Group> = m.into_values().collect();
    for g in &mut v {
        g.protocols.sort();
    }
    // Apps first, then the system's own.
    v.sort_by_key(|g| (g.system, g.name.to_lowercase()));
    v
}

/// Plain-text report (CLI).
pub fn report(s: &Status) -> String {
    let (t, d) = verdict(s);
    let mut out = format!("{t}\n{d}\n\n");
    for p in &s.profiles {
        let state = if p.enabled { crate::ts("on", "açık") } else { crate::ts("off", "kapalı") };
        let used = if p.active { crate::ts("  ← in use", "  ← kullanılıyor") } else { "" };
        out.push_str(&format!("  {:<14} {state}{used}\n", profile_name(p.kind)));
    }
    for (allow, head) in [(true, crate::ts("Allowed in", "İçeri izin verilenler")), (false, crate::ts("Blocked", "Engellenenler"))] {
        let g = groups(&s.rules, allow);
        if g.is_empty() {
            continue;
        }
        out.push_str(&format!("\n{head} ({}):\n", g.len()));
        for x in g {
            let tag = if x.system { crate::ts("system", "sistem") } else { crate::ts("app", "uygulama") };
            out.push_str(&format!("  {:<40} {:<8} {}\n", x.name, tag, x.detail()));
        }
    }
    out
}

/// Reads the firewall state (read-only).
pub fn read() -> anyhow::Result<Status> {
    crate::platform::firewall()
}

// ------------------------------------------------------------------ parsers

/// JSON from the Windows script (COM API values).
pub fn parse_windows_json(json: &str) -> Option<Status> {
    #[derive(serde::Deserialize)]
    struct RawProfile {
        t: i64,
        on: bool,
        inb: i64,
        outb: i64,
    }
    #[derive(serde::Deserialize)]
    struct RawRule {
        n: Option<String>,
        a: Option<String>,
        p: Option<i64>,
        lp: Option<String>,
        ra: Option<String>,
        act: Option<i64>,
        g: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct Raw {
        cur: i64,
        net: Option<String>,
        profiles: Vec<RawProfile>,
        #[serde(default)]
        rules: Option<serde_json::Value>,
    }
    let raw: Raw = serde_json::from_str(json.trim().trim_start_matches('\u{feff}')).ok()?;
    let rules: Vec<RawRule> = match raw.rules {
        Some(serde_json::Value::Array(a)) => a.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect(),
        Some(v @ serde_json::Value::Object(_)) => serde_json::from_value(v).ok().into_iter().collect(),
        _ => Vec::new(),
    };
    let profiles = raw
        .profiles
        .into_iter()
        .filter_map(|p| {
            let kind = match p.t {
                1 => ProfileKind::Domain,
                2 => ProfileKind::Private,
                4 => ProfileKind::Public,
                _ => return None,
            };
            Some(Profile { kind, enabled: p.on, inbound_block: Some(p.inb == 0), outbound_allow: Some(p.outb == 1), active: raw.cur & p.t != 0 })
        })
        .collect();
    let rules = rules
        .into_iter()
        .map(|r| {
            let name = r.n.unwrap_or_default();
            let app_path = r.a.unwrap_or_default();
            let lower = app_path.to_ascii_lowercase();
            let app = app_path.rsplit(['\\', '/']).next().filter(|f| !f.is_empty() && *f != "System").map(str::to_string);
            let group = r.g.unwrap_or_default();
            let system = lower.contains("\\windows\\") || lower.starts_with("%systemroot%") || lower.starts_with("%windir%") || (group.starts_with('@') && !group.starts_with("@{")) || app_path == "System" || name.starts_with("@{MicrosoftWindows.") || name.starts_with("@{Microsoft.Windows.") || name.starts_with("@{Microsoft.Win32WebViewHost");
            let protocol = match r.p.unwrap_or(256) {
                6 => "TCP",
                17 => "UDP",
                1 | 58 => "ICMP",
                _ => "",
            }
            .to_string();
            let ports = r.lp.unwrap_or_default();
            let ports = if ports == "*" { String::new() } else { ports.replace(' ', "") };
            let ra = r.ra.unwrap_or_default();
            let local_only = !ra.is_empty() && ra != "*" && ra.split(',').all(|a| a.eq_ignore_ascii_case("LocalSubnet") || a.eq_ignore_ascii_case("LocalSubnet4") || a.eq_ignore_ascii_case("LocalSubnet6") || crate::connections::scope_of(a.split(['/', '-']).next().unwrap_or(a)) == crate::connections::Scope::Local);
            Rule { name, app, protocol, ports, local_only, allow: r.act.unwrap_or(1) == 1, system }
        })
        .collect();
    Some(Status { backend: "Windows Firewall".into(), profiles, network: raw.net.filter(|n| !n.is_empty()), rules })
}

/// `socketfilterfw --getglobalstate` + `--listapps` (macOS).
pub fn parse_socketfilterfw(state: &str, apps: &str) -> Status {
    let enabled = state.contains("enabled") || state.contains("State = 1") || state.contains("State = 2");
    let mut rules = Vec::new();
    let mut lines = apps.lines().peekable();
    while let Some(l) = lines.next() {
        let Some((num, path)) = l.split_once(" : ") else { continue };
        if num.trim().parse::<u32>().is_err() {
            continue;
        }
        let path = path.trim();
        let next = lines.peek().copied().unwrap_or("");
        let allow = !next.contains("Block");
        let name = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".app").to_string();
        rules.push(Rule { name: name.clone(), app: Some(name), protocol: String::new(), ports: String::new(), local_only: false, allow, system: path.starts_with("/System/") || path.starts_with("/usr/") });
    }
    Status {
        backend: "macOS firewall".into(),
        profiles: vec![Profile { kind: ProfileKind::Single, enabled, inbound_block: Some(enabled), outbound_allow: Some(true), active: true }],
        network: None,
        rules,
    }
}

/// `ufw status verbose` (Linux).
pub fn parse_ufw(out: &str) -> Status {
    let enabled = out.lines().any(|l| l.trim() == "Status: active");
    let mut inbound_block = None;
    let mut outbound_allow = None;
    let mut rules = Vec::new();
    let mut in_table = false;
    for l in out.lines() {
        if let Some(d) = l.strip_prefix("Default:") {
            inbound_block = Some(d.contains("deny (incoming)") || d.contains("reject (incoming)"));
            outbound_allow = Some(d.contains("allow (outgoing)"));
        }
        if l.starts_with("--") {
            in_table = true;
            continue;
        }
        if !in_table || l.trim().is_empty() {
            continue;
        }
        // "80,443/tcp (Nginx Full)    ALLOW IN    Anywhere"
        let cols: Vec<&str> = l.split("  ").map(str::trim).filter(|s| !s.is_empty()).collect();
        if cols.len() < 3 || !cols[1].contains("IN") && cols[1] != "ALLOW" && cols[1] != "DENY" && cols[1] != "REJECT" && cols[1] != "LIMIT" {
            continue;
        }
        if cols[0].contains("(v6)") {
            continue;
        }
        let to = cols[0];
        let (spec, label) = match to.split_once(" (") {
            Some((s, n)) => (s, Some(n.trim_end_matches(')'))),
            None => (to, None),
        };
        let (ports, protocol) = match spec.split_once('/') {
            Some((p, pr)) => (p.to_string(), pr.to_ascii_uppercase()),
            None if spec.chars().next().is_some_and(|c| c.is_ascii_digit()) => (spec.to_string(), String::new()),
            None => (String::new(), String::new()),
        };
        let name = label.map(str::to_string).unwrap_or_else(|| if ports.is_empty() { spec.to_string() } else { t!("Port {}", "Port {}", ports.replace(':', "-")) });
        let from = cols[2];
        rules.push(Rule {
            name,
            app: None,
            protocol,
            ports: ports.replace(':', "-"),
            local_only: from != "Anywhere" && crate::connections::scope_of(from.split('/').next().unwrap_or(from)) == crate::connections::Scope::Local,
            allow: cols[1].starts_with("ALLOW") || cols[1].starts_with("LIMIT"),
            system: false,
        });
    }
    Status {
        backend: "ufw".into(),
        profiles: vec![Profile { kind: ProfileKind::Single, enabled, inbound_block, outbound_allow, active: true }],
        network: None,
        rules,
    }
}

/// `firewall-cmd --state` + `firewall-cmd --list-all` (Linux).
pub fn parse_firewalld(state: &str, list: &str) -> Status {
    let enabled = state.trim() == "running";
    let mut rules = Vec::new();
    let mut inbound_block = Some(true);
    for l in list.lines().map(str::trim) {
        if let Some(t) = l.strip_prefix("target:") {
            inbound_block = Some(!t.trim().eq_ignore_ascii_case("ACCEPT"));
        } else if let Some(s) = l.strip_prefix("services:") {
            for svc in s.split_whitespace() {
                rules.push(Rule { name: svc.into(), app: None, protocol: String::new(), ports: String::new(), local_only: false, allow: true, system: matches!(svc, "dhcpv6-client" | "mdns" | "samba-client" | "cockpit") });
            }
        } else if let Some(p) = l.strip_prefix("ports:") {
            for spec in p.split_whitespace() {
                let (port, proto) = spec.split_once('/').unwrap_or((spec, ""));
                rules.push(Rule { name: t!("Port {}", "Port {}", port), app: None, protocol: proto.to_ascii_uppercase(), ports: port.into(), local_only: false, allow: true, system: false });
            }
        }
    }
    Status {
        backend: "firewalld".into(),
        profiles: vec![Profile { kind: ProfileKind::Single, enabled, inbound_block, outbound_allow: Some(true), active: true }],
        network: None,
        rules,
    }
}

/// Sample state for screenshots.
pub fn demo() -> Status {
    let r = |name: &str, app: Option<&str>, protocol: &str, ports: &str, local_only, allow, system| Rule { name: name.into(), app: app.map(str::to_string), protocol: protocol.into(), ports: ports.into(), local_only, allow, system };
    let p = |kind, active| Profile { kind, enabled: true, inbound_block: Some(true), outbound_allow: Some(true), active };
    Status {
        backend: "Windows Firewall".into(),
        profiles: vec![p(ProfileKind::Domain, false), p(ProfileKind::Private, true), p(ProfileKind::Public, false)],
        network: Some("HomeWiFi".into()),
        rules: vec![
            r("Spotify Music", Some("Spotify.exe"), "TCP", "", false, true, false),
            r("Spotify Music", Some("Spotify.exe"), "UDP", "", false, true, false),
            r("Node.js JavaScript Runtime", Some("node.exe"), "TCP", "", false, true, false),
            r("Steam", Some("steam.exe"), "UDP", "", false, true, false),
            r("File and Printer Sharing (SMB-In)", None, "TCP", "445", true, true, true),
            r("File and Printer Sharing (NB-Session-In)", None, "TCP", "139", true, true, true),
            r("Network Discovery (LLMNR-UDP-In)", None, "UDP", "5355", true, true, true),
            r("Network Discovery (WSD-In)", None, "UDP", "3702", true, true, true),
            r("Remote Assistance (TCP-In)", None, "TCP", "", false, true, true),
            r("Cast to Device streaming server (HTTP-Streaming-In)", None, "TCP", "10246", true, true, true),
            r("Blocked game server", Some("gameserver.exe"), "", "", false, false, false),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_groups() {
        crate::i18n::set_lang(crate::Lang::En);
        assert_eq!(clean_name("File and Printer Sharing (SMB-In)"), "File and Printer Sharing");
        assert_eq!(clean_name("@{Microsoft.WindowsCamera_2026.2610.4.0_x64__8wekyb3d8bbwe?ms-resource://x}"), "Microsoft.WindowsCamera");
        let s = demo();
        let g = groups(&s.rules, true);
        assert_eq!(g[0].name, "node.exe");
        let spotify = g.iter().find(|x| x.name == "Spotify.exe").unwrap();
        assert_eq!(spotify.detail(), "TCP, UDP · any port");
        let fps = g.iter().find(|x| x.name == "File and Printer Sharing").unwrap();
        assert_eq!(fps.detail(), "TCP · 445, 139 · local network");
        assert!(fps.system);
        assert_eq!(groups(&s.rules, false).len(), 1);
        let (t, d) = verdict(&s);
        assert_eq!(t, "The firewall is on for this network");
        assert!(d.starts_with("\"HomeWiFi\" uses the Private profile."));
        assert!(report(&s).contains("Private        on  ← in use"));
    }

    #[test]
    fn windows_json() {
        let j = r#"{"cur":4,"net":"Ev","profiles":[{"t":1,"on":true,"inb":0,"outb":1},{"t":2,"on":true,"inb":0,"outb":1},{"t":4,"on":false,"inb":0,"outb":1}],
          "rules":[{"n":"Microsoft Store","a":"","p":256,"lp":"*","ra":"*","act":1,"g":"Microsoft Store"},
                   {"n":"Dosya ve Yazıcı Paylaşımı (SMB-Gelen)","a":"System","p":6,"lp":"445","ra":"LocalSubnet","act":1,"g":"@FirewallAPI.dll,-28502"},
                   {"n":"node","a":"C:\\Program Files\\nodejs\\node.exe","p":17,"lp":"*","ra":"*","act":0,"g":""}]}"#;
        let s = parse_windows_json(j).unwrap();
        assert_eq!(s.profiles.len(), 3);
        assert!(s.profiles[2].active && !s.on());
        assert_eq!(s.rules.len(), 3);
        assert!(s.rules[1].system && s.rules[1].local_only && s.rules[1].protocol == "TCP");
        assert_eq!(s.rules[2].app.as_deref(), Some("node.exe"));
        assert!(!s.rules[2].allow && !s.rules[2].system);
        let one = parse_windows_json(r#"{"cur":2,"net":null,"profiles":[{"t":2,"on":true,"inb":0,"outb":1}],"rules":{"n":"x","p":6,"lp":"80","act":1}}"#).unwrap();
        assert_eq!(one.rules.len(), 1);
    }

    #[test]
    fn macos_and_linux() {
        let s = parse_socketfilterfw("Firewall is enabled. (State = 1)", "ALF: total number of apps = 2 \n\n1 :  /Applications/Spotify.app \n \t (Allow incoming connections) \n\n2 :  /usr/libexec/sharingd \n \t (Block incoming connections) \n");
        assert!(s.on());
        assert_eq!(s.rules.len(), 2);
        assert_eq!(s.rules[0].name, "Spotify");
        assert!(!s.rules[1].allow && s.rules[1].system);
        assert!(!parse_socketfilterfw("Firewall is disabled. (State = 0)", "").on());

        let u = parse_ufw("Status: active\nLogging: on (low)\nDefault: deny (incoming), allow (outgoing), disabled (routed)\nNew profiles: skip\n\nTo                         Action      From\n--                         ------      ----\n22/tcp                     ALLOW IN    Anywhere\n80,443/tcp (Nginx Full)    ALLOW IN    Anywhere\n8080                       DENY IN     192.168.1.0/24\n22/tcp (v6)                ALLOW IN    Anywhere (v6)\n");
        assert!(u.on());
        assert_eq!(u.profiles[0].inbound_block, Some(true));
        assert_eq!(u.rules.len(), 3);
        assert_eq!((u.rules[0].ports.as_str(), u.rules[0].protocol.as_str()), ("22", "TCP"));
        assert_eq!(u.rules[1].name, "Nginx Full");
        assert!(!u.rules[2].allow && u.rules[2].local_only);
        assert!(!parse_ufw("Status: inactive\n").on());

        let f = parse_firewalld("running\n", "public (active)\n  target: default\n  interfaces: eth0\n  services: dhcpv6-client ssh\n  ports: 8080/tcp 9000-9010/udp\n");
        assert!(f.on());
        assert_eq!(f.rules.len(), 4);
        assert_eq!(f.rules[3].ports, "9000-9010");
    }
}
