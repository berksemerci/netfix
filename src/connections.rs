//! Apps & connections (Monitor › Apps, `asbrun connections`).
//!
//! A read-only snapshot of the sockets the system lists: which apps have
//! connections open, to which address and port, and which apps wait for
//! connections from others. Nothing is sent (addresses aren't looked up),
//! nothing is saved.

use std::collections::BTreeMap;
use std::net::IpAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Proto {
    Tcp,
    Udp,
}

/// Where an address is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// This computer (127.0.0.1, ::1).
    Loopback,
    /// Your local network (private, link-local and multicast ranges).
    Local,
    Internet,
    /// Any address (0.0.0.0, ::, *): every network the computer is on.
    Any,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conn {
    pub proto: Proto,
    pub local_ip: String,
    pub local_port: u16,
    /// Set for connections; `None` for listening TCP sockets and UDP ports.
    pub remote: Option<(String, u16)>,
    /// OS state, e.g. "Established", "Listen" (empty for UDP).
    pub state: String,
    pub pid: u32,
    pub app: String,
}

impl Conn {
    pub fn listening(&self) -> bool {
        self.remote.is_none()
    }

    /// Where the other end is (for connections) or who can reach it (for
    /// listening sockets).
    pub fn scope(&self) -> Scope {
        match &self.remote {
            Some((ip, _)) => scope_of(ip),
            None => scope_of(&self.local_ip),
        }
    }
}

/// Classifies an address.
pub fn scope_of(ip: &str) -> Scope {
    if ip == "*" || ip.is_empty() {
        return Scope::Any;
    }
    let Ok(addr) = ip.parse::<IpAddr>() else { return Scope::Internet };
    let addr = match addr {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(addr),
        a => a,
    };
    if addr.is_unspecified() {
        return Scope::Any;
    }
    if addr.is_loopback() {
        return Scope::Loopback;
    }
    let local = match addr {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_multicast() || v4.is_broadcast(),
        IpAddr::V6(v6) => {
            let s = v6.segments()[0];
            (s & 0xffc0) == 0xfe80 || (s & 0xfe00) == 0xfc00 || v6.is_multicast()
        }
    };
    if local {
        Scope::Local
    } else {
        Scope::Internet
    }
}

/// "[::1]:631", "192.168.1.5%wlan0:68", "*:5353" → (ip, port).
pub fn split_host_port(s: &str) -> Option<(String, u16)> {
    let (host, port) = if let Some(rest) = s.strip_prefix('[') {
        let (h, p) = rest.split_once("]:")?;
        (h, p)
    } else {
        s.rsplit_once(':')?
    };
    let host = host.split('%').next().unwrap_or(host);
    let host = host.strip_prefix("::ffff:").filter(|h| h.contains('.')).unwrap_or(host);
    let port = if port == "*" { 0 } else { port.parse().ok()? };
    Some((host.to_string(), port))
}

/// Windows' own processes, shown with a "Windows" tag.
pub fn is_system_app(name: &str) -> bool {
    const SYS: &[&str] = &[
        "system", "svchost", "lsass", "services", "wininit", "spoolsv", "smss", "csrss", "winlogon", "searchhost", "searchindexer", "msmpeng",
        "mpdefendercoreservice", "explorer", "mdnsresponder", "launchd", "systemd", "systemd-resolved", "systemd-networkd", "systemd-timesyncd", "avahi-daemon", "networkmanager",
        "dhclient", "cupsd", "rapportd", "sharingd", "identityservicesd", "apsd", "netbiosd", "configd", "chronyd",
    ];
    let n = name.trim_end_matches(".exe").to_ascii_lowercase();
    SYS.contains(&n.as_str())
}

/// One app and its sockets.
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub name: String,
    pub conns: Vec<Conn>,
}

impl App {
    pub fn count(&self, p: Proto) -> usize {
        self.conns.iter().filter(|c| c.proto == p).count()
    }
}

/// Groups sockets by app, busiest first. `listening` picks listening
/// sockets (TCP listen and UDP ports) instead of connections.
pub fn by_app(conns: &[Conn], listening: bool) -> Vec<App> {
    let mut m: BTreeMap<String, Vec<Conn>> = BTreeMap::new();
    for c in conns.iter().filter(|c| c.listening() == listening && c.scope() != Scope::Loopback) {
        let name = if c.app.is_empty() { t!("Process {}", "Süreç {}", c.pid) } else { c.app.clone() };
        m.entry(name).or_default().push(c.clone());
    }
    let mut v: Vec<App> = m
        .into_iter()
        .map(|(name, mut conns)| {
            conns.sort_by(|a, b| (a.proto, &a.remote, a.local_port).cmp(&(b.proto, &b.remote, b.local_port)));
            conns.dedup_by(|a, b| a.proto == b.proto && a.remote == b.remote && a.local_port == b.local_port && a.remote.is_some());
            App { name, conns }
        })
        .collect();
    v.sort_by(|a, b| b.conns.len().cmp(&a.conns.len()).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

/// Summary numbers: (apps with connections, connections, of which to the
/// internet, apps reachable from other computers).
pub fn summary(conns: &[Conn]) -> (usize, usize, usize, usize) {
    let apps = by_app(conns, false);
    let n: usize = apps.iter().map(|a| a.conns.len()).sum();
    let internet = apps.iter().flat_map(|a| &a.conns).filter(|c| c.scope() == Scope::Internet).count();
    let reachable = by_app(conns, true).iter().filter(|a| a.conns.iter().any(|c| c.proto == Proto::Tcp && c.scope() != Scope::Loopback)).count();
    (apps.len(), n, internet, reachable)
}

pub fn scope_text(c: &Conn) -> &'static str {
    match (c.listening(), c.scope()) {
        (false, Scope::Local) => crate::ts("local network", "yerel ağ"),
        (false, _) => crate::ts("internet", "internet"),
        (true, Scope::Any) => crate::ts("all networks", "tüm ağlar"),
        (true, Scope::Local) => crate::ts("local network", "yerel ağ"),
        (true, Scope::Loopback) => crate::ts("this computer", "bu bilgisayar"),
        (true, Scope::Internet) => crate::ts("one address", "tek adres"),
    }
}

/// "Established" → "established"; listening TCP → "listening"; UDP → "UDP".
pub fn state_text(c: &Conn) -> String {
    match c.proto {
        Proto::Udp => "UDP".into(),
        Proto::Tcp if c.listening() => crate::ts("listening", "dinliyor").into(),
        Proto::Tcp => match c.state.to_ascii_lowercase().replace(['_', '-'], "").as_str() {
            "established" | "estab" => crate::ts("established", "kurulu").into(),
            "synsent" => crate::ts("connecting", "bağlanıyor").into(),
            "closewait" | "finwait1" | "finwait2" | "lastack" | "closing" => crate::ts("closing", "kapanıyor").into(),
            other => other.to_string(),
        },
    }
}

/// "1.2.3.4 : 443", IPv6 in brackets.
pub fn endpoint(ip: &str, port: u16) -> String {
    if ip.contains(':') {
        format!("[{ip}] : {port}")
    } else {
        format!("{ip} : {port}")
    }
}

/// Plain-text report (CLI).
pub fn report(conns: &[Conn], listening: bool) -> String {
    let apps = by_app(conns, listening);
    let (napps, n, internet, reach) = summary(conns);
    let mut out = if listening {
        t!("{} apps wait for connections ({} reachable from other computers).\n\n", "{} uygulama bağlantı bekliyor ({} tanesine başka bilgisayarlardan ulaşılabilir).\n\n", apps.len(), reach)
    } else {
        t!("{napps} apps, {n} connections ({internet} to the internet).\n\n", "{napps} uygulama, {n} bağlantı ({internet} tanesi internete).\n\n")
    };
    for a in &apps {
        out.push_str(&format!("{}  ({})\n", a.name, a.conns.len()));
        for c in &a.conns {
            let addr = match &c.remote {
                Some((ip, p)) => endpoint(ip, *p),
                None => endpoint(&c.local_ip, c.local_port),
            };
            out.push_str(&format!("    {:<5} {:<46} {:<14} {}\n", if c.proto == Proto::Tcp { "TCP" } else { "UDP" }, addr, scope_text(c), state_text(c)));
        }
    }
    out
}

/// Reads the sockets (read-only).
pub fn read() -> anyhow::Result<Vec<Conn>> {
    crate::platform::connections()
}

// ------------------------------------------------------------------ parsers

/// JSON from the Windows script.
pub fn parse_windows_json(json: &str) -> Vec<Conn> {
    #[derive(serde::Deserialize)]
    struct Raw {
        p: String,
        la: Option<String>,
        lp: Option<i64>,
        ra: Option<String>,
        rp: Option<i64>,
        s: Option<String>,
        pid: Option<i64>,
        app: Option<String>,
    }
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        Many(Vec<Raw>),
        One(Raw),
    }
    let list = match serde_json::from_str::<OneOrMany>(json.trim().trim_start_matches('\u{feff}')) {
        Ok(OneOrMany::Many(v)) => v,
        Ok(OneOrMany::One(x)) => vec![x],
        Err(_) => return Vec::new(),
    };
    list.into_iter()
        .filter_map(|r| {
            let proto = if r.p == "u" { Proto::Udp } else { Proto::Tcp };
            let state = r.s.unwrap_or_default();
            let remote = match (r.ra, r.rp) {
                (Some(ip), Some(p)) if proto == Proto::Tcp && state != "Listen" && p > 0 => Some((ip, p as u16)),
                _ => None,
            };
            Some(Conn {
                proto,
                local_ip: r.la.unwrap_or_default(),
                local_port: u16::try_from(r.lp?).ok()?,
                remote,
                state,
                pid: r.pid.unwrap_or(0).max(0) as u32,
                app: r.app.map(|a| if a.contains('.') || a.eq_ignore_ascii_case("system") || a.eq_ignore_ascii_case("idle") { a } else { format!("{a}.exe") }).unwrap_or_default(),
            })
        })
        .collect()
}

/// `ss -tunapH` (Linux).
pub fn parse_ss(out: &str) -> Vec<Conn> {
    let mut v = Vec::new();
    for line in out.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 {
            continue;
        }
        let proto = match f[0] {
            "tcp" => Proto::Tcp,
            "udp" => Proto::Udp,
            _ => continue,
        };
        let state = f[1].to_string();
        if matches!(state.as_str(), "TIME-WAIT" | "CLOSED") {
            continue;
        }
        let Some((lip, lport)) = split_host_port(f[4]) else { continue };
        let peer = split_host_port(f[5]).filter(|(ip, p)| *p != 0 && ip != "*" && scope_of(ip) != Scope::Any);
        let remote = if state == "LISTEN" || (proto == Proto::Udp && state == "UNCONN") { None } else { peer };
        let users = f.get(6..).map(|r| r.join(" ")).unwrap_or_default();
        let app = users.split("((\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
        let pid = users.split("pid=").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()).and_then(|s| s.parse().ok()).unwrap_or(0);
        v.push(Conn { proto, local_ip: lip, local_port: lport, remote, state, pid, app });
    }
    v
}

/// `lsof -nP -i -F pcPnT` (macOS).
pub fn parse_lsof(out: &str) -> Vec<Conn> {
    let mut v: Vec<Conn> = Vec::new();
    let (mut pid, mut app) = (0u32, String::new());
    let mut proto = Proto::Tcp;
    for line in out.lines() {
        let (tag, val) = line.split_at(line.len().min(1));
        match tag {
            "p" => pid = val.parse().unwrap_or(0),
            "c" => app = val.to_string(),
            "P" => proto = if val == "UDP" { Proto::Udp } else { Proto::Tcp },
            "n" => {
                let (l, r) = match val.split_once("->") {
                    Some((l, r)) => (l, Some(r)),
                    None => (val, None),
                };
                let Some((lip, lport)) = split_host_port(l) else { continue };
                v.push(Conn { proto, local_ip: lip, local_port: lport, remote: r.and_then(split_host_port), state: String::new(), pid, app: app.clone() });
            }
            "T" => {
                if let (Some(st), Some(last)) = (val.strip_prefix("ST="), v.last_mut()) {
                    last.state = st.to_string();
                    if st == "LISTEN" {
                        last.remote = None;
                    }
                }
            }
            _ => {}
        }
    }
    v.retain(|c| !matches!(c.state.as_str(), "TIME_WAIT" | "CLOSED"));
    v
}

/// Sample snapshot for screenshots.
pub fn demo() -> Vec<Conn> {
    let c = |proto, lp: u16, remote: Option<(&str, u16)>, state: &str, pid, app: &str| Conn {
        proto,
        local_ip: if remote.is_some() { "192.168.1.24".into() } else { "0.0.0.0".into() },
        local_port: lp,
        remote: remote.map(|(ip, p)| (ip.to_string(), p)),
        state: state.into(),
        pid,
        app: app.into(),
    };
    let mut v = Vec::new();
    let web = ["142.250.185.78", "104.16.124.96", "151.101.1.140", "140.82.112.25", "13.107.42.14", "172.217.17.46", "52.84.150.39", "185.199.108.153"];
    for i in 0..31u16 {
        v.push(c(Proto::Tcp, 50100 + i, Some((web[i as usize % web.len()], 443)), "Established", 8120, "chrome.exe"));
    }
    for i in 0..9u16 {
        v.push(c(Proto::Tcp, 50200 + i, Some((web[(i as usize + 3) % web.len()], 443)), "Established", 9040, "Spotify.exe"));
    }
    for i in 0..5u16 {
        v.push(c(Proto::Tcp, 50300 + i, Some(("162.159.135.232", 443)), "Established", 7712, "Discord.exe"));
    }
    v.push(c(Proto::Tcp, 50400, Some(("192.168.1.1", 80)), "Established", 1544, "svchost.exe"));
    v.push(c(Proto::Tcp, 50401, Some(("20.42.65.92", 443)), "Established", 1544, "svchost.exe"));
    v.push(c(Proto::Tcp, 50402, Some(("192.168.1.40", 8009)), "Established", 8120, "chrome.exe"));
    v.push(c(Proto::Tcp, 50403, Some(("40.126.31.4", 443)), "Established", 4410, "OneDrive.exe"));
    v.push(c(Proto::Tcp, 50404, Some(("192.168.1.31", 445)), "Established", 4, "System"));
    v.push(c(Proto::Tcp, 50405, Some(("140.82.113.21", 443)), "Established", 6200, "Code.exe"));
    v.push(c(Proto::Tcp, 50406, Some(("140.82.113.22", 443)), "Established", 6200, "Code.exe"));
    v.push(c(Proto::Tcp, 50407, Some(("52.97.146.2", 443)), "Established", 5300, "OUTLOOK.EXE"));
    v.push(c(Proto::Tcp, 50408, Some(("17.253.144.10", 443)), "Established", 7001, "iCloudServices.exe"));
    v.push(c(Proto::Tcp, 445, None, "Listen", 4, "System"));
    v.push(c(Proto::Tcp, 135, None, "Listen", 1188, "svchost.exe"));
    v.push(c(Proto::Tcp, 57621, None, "Listen", 9040, "Spotify.exe"));
    v.push(c(Proto::Udp, 5353, None, "", 8120, "chrome.exe"));
    v.push(c(Proto::Udp, 50000, None, "", 7712, "Discord.exe"));
    v.push(c(Proto::Udp, 5050, None, "", 1544, "svchost.exe"));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_and_addresses() {
        assert_eq!(scope_of("192.168.1.1"), Scope::Local);
        assert_eq!(scope_of("10.0.0.2"), Scope::Local);
        assert_eq!(scope_of("142.250.185.78"), Scope::Internet);
        assert_eq!(scope_of("::1"), Scope::Loopback);
        assert_eq!(scope_of("::ffff:127.0.0.1"), Scope::Loopback);
        assert_eq!(scope_of("fe80::1"), Scope::Local);
        assert_eq!(scope_of("2a00:1450:4001::200e"), Scope::Internet);
        assert_eq!(scope_of("0.0.0.0"), Scope::Any);
        assert_eq!(scope_of("*"), Scope::Any);
        assert_eq!(split_host_port("[::1]:631"), Some(("::1".into(), 631)));
        assert_eq!(split_host_port("192.168.1.5%wlan0:68"), Some(("192.168.1.5".into(), 68)));
        assert_eq!(split_host_port("[::ffff:1.2.3.4]:443"), Some(("1.2.3.4".into(), 443)));
        assert_eq!(split_host_port("*:5353"), Some(("*".into(), 5353)));
        assert_eq!(split_host_port("[fe80::1%en0]:5353"), Some(("fe80::1".into(), 5353)));
    }

    #[test]
    fn grouping() {
        crate::i18n::set_lang(crate::Lang::En);
        let d = demo();
        let apps = by_app(&d, false);
        assert_eq!(apps[0].name, "chrome.exe");
        assert_eq!(apps[0].conns.len(), 32);
        let (napps, n, internet, reach) = summary(&d);
        assert_eq!((napps, reach), (9, 3));
        assert_eq!(n, 54);
        assert_eq!(internet, 51);
        assert!(is_system_app("svchost.exe") && is_system_app("System") && !is_system_app("chrome.exe"));
        assert!(report(&d, false).contains("chrome.exe  (32)"));
        assert!(report(&d, true).contains("all networks"));
    }

    #[test]
    fn windows_json() {
        let j = r#"[{"p":"t","la":"192.168.1.24","lp":50100,"ra":"142.250.185.78","rp":443,"s":"Established","pid":8120,"app":"chrome"},
                    {"p":"t","la":"0.0.0.0","lp":445,"ra":"0.0.0.0","rp":0,"s":"Listen","pid":4,"app":"System"},
                    {"p":"u","la":"0.0.0.0","lp":5353,"ra":null,"rp":null,"s":null,"pid":8120,"app":"chrome"}]"#;
        let c = parse_windows_json(j);
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].remote, Some(("142.250.185.78".into(), 443)));
        assert_eq!(c[0].app, "chrome.exe");
        assert!(c[1].listening() && c[2].listening());
        assert_eq!(c[1].app, "System");
    }

    #[test]
    fn linux_ss() {
        let out = r#"tcp   ESTAB  0      0      192.168.1.5:43210   142.250.185.78:443  users:(("firefox",pid=2310,fd=88))
tcp   LISTEN 0      4096   127.0.0.53%lo:53    0.0.0.0:*           users:(("systemd-resolve",pid=612,fd=14))
tcp   LISTEN 0      128    [::]:22             [::]:*              users:(("sshd",pid=901,fd=4))
udp   UNCONN 0      0      0.0.0.0:5353        0.0.0.0:*           users:(("avahi-daemon",pid=640,fd=12))
tcp   TIME-WAIT 0   0      192.168.1.5:43200   1.1.1.1:443
"#;
        let c = parse_ss(out);
        assert_eq!(c.len(), 4);
        assert_eq!((c[0].app.as_str(), c[0].pid), ("firefox", 2310));
        assert_eq!(c[0].remote, Some(("142.250.185.78".into(), 443)));
        assert!(c[1].listening() && c[1].scope() == Scope::Loopback);
        assert_eq!(c[2].local_ip, "::");
        assert!(c[3].listening());
    }

    #[test]
    fn macos_lsof() {
        let out = "p321\ncrapportd\nf4\nPTCP\nn*:49152\nTST=LISTEN\np880\ncSafari\nf20\nPTCP\nn192.168.1.24:50100->17.253.144.10:443\nTST=ESTABLISHED\nf21\nPUDP\nn*:5353\n";
        let c = parse_lsof(out);
        assert_eq!(c.len(), 3);
        assert!(c[0].listening());
        assert_eq!(c[1].app, "Safari");
        assert_eq!(c[1].remote, Some(("17.253.144.10".into(), 443)));
        assert_eq!(c[2].proto, Proto::Udp);
    }
}
