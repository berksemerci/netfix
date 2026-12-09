//! Network adapters: a read-only snapshot of every adapter's addresses and
//! settings (Configure › Adapters, `asbrun adapters`).
//!
//! The platform layer fills [`Adapter`] records (`platform::adapters`); the
//! text parsers for Linux and macOS tool output live here so they can be
//! tested on any OS.

use std::collections::BTreeMap;

/// What kind of link an adapter is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    Wifi,
    Ethernet,
    #[default]
    Other,
}

/// One network adapter as the OS reports it. Unknown values stay `None`/empty.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Adapter {
    /// Name the user knows ("Wi-Fi", "Ethernet", "eth0").
    pub name: String,
    /// Hardware or device description ("Intel Wi-Fi 6E AX211", "en0").
    pub description: String,
    pub kind: Kind,
    /// Connected / operational.
    pub up: bool,
    /// Software adapter (VPN, Hyper-V, bridges, tunnels).
    pub is_virtual: bool,
    pub speed_bps: Option<u64>,
    /// "AA:BB:CC:DD:EE:FF".
    pub mac: Option<String>,
    pub mtu: Option<u32>,
    /// "192.168.1.24/24".
    pub ipv4: Vec<String>,
    /// "fe80::1/64".
    pub ipv6: Vec<String>,
    /// Default gateways (IPv4 first).
    pub gateways: Vec<String>,
    /// IPv4 address from DHCP (`None` = unknown).
    pub dhcp: Option<bool>,
    /// When the DHCP lease ends, as the OS prints it.
    pub lease_ends: Option<String>,
    pub dns: Vec<String>,
}

impl Adapter {
    /// Carries traffic to the internet: up with a default gateway.
    pub fn in_use(&self) -> bool {
        self.up && !self.gateways.is_empty()
    }

    /// Plain-text details (copy button, CLI).
    pub fn details(&self) -> String {
        let dash = || "—".to_string();
        let list = |v: &[String]| if v.is_empty() { dash() } else { v.join(", ") };
        let mut out = self.name.clone();
        if !self.description.is_empty() {
            out.push_str(&format!(" ({})", self.description));
        }
        out.push('\n');
        let rows: Vec<(String, String)> = vec![
            (crate::ts("Status", "Durum").into(), self.status_text()),
            (crate::ts("Type", "Tür").into(), kind_name(self.kind, self.is_virtual).into()),
            (crate::ts("MAC address", "MAC adresi").into(), self.mac.clone().unwrap_or_else(dash)),
            ("MTU".into(), self.mtu.map(|m| m.to_string()).unwrap_or_else(dash)),
            ("IPv4".into(), list(&self.ipv4)),
            (crate::ts("Gateway", "Ağ geçidi").into(), list(&self.gateways)),
            (crate::ts("Assigned by", "Atayan").into(), self.assigned_text()),
            ("DNS".into(), list(&self.dns)),
            ("IPv6".into(), list(&self.ipv6)),
        ];
        let w = rows.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
        for (k, v) in rows {
            out.push_str(&format!("  {k:<w$}  {v}\n"));
        }
        out
    }

    /// "Connected · 1.2 Gbit/s" / "Disconnected".
    pub fn status_text(&self) -> String {
        if !self.up {
            return crate::ts("Disconnected", "Bağlı değil").into();
        }
        match self.speed_bps.filter(|s| *s > 0) {
            Some(s) => format!("{} · {}", crate::ts("Connected", "Bağlı"), format_speed(s)),
            None => crate::ts("Connected", "Bağlı").into(),
        }
    }

    /// "DHCP · lease ends …" / "Manual" / "—".
    pub fn assigned_text(&self) -> String {
        match self.dhcp {
            Some(true) => match &self.lease_ends {
                Some(l) => format!("DHCP · {} {l}", crate::ts("lease ends", "kira bitişi")),
                None => "DHCP".into(),
            },
            Some(false) if !self.ipv4.is_empty() => crate::ts("Manual", "Elle").into(),
            _ => "—".into(),
        }
    }
}

pub fn kind_name(kind: Kind, is_virtual: bool) -> &'static str {
    if is_virtual {
        return crate::ts("Virtual", "Sanal");
    }
    match kind {
        Kind::Wifi => "Wi-Fi",
        Kind::Ethernet => "Ethernet",
        Kind::Other => crate::ts("Other", "Diğer"),
    }
}

/// 1_200_000_000 → "1.2 Gbit/s"; 100_000_000 → "100 Mbit/s".
pub fn format_speed(bps: u64) -> String {
    let trim = |x: f64| {
        let s = format!("{x:.1}");
        s.strip_suffix(".0").map(String::from).unwrap_or(s)
    };
    if bps >= 1_000_000_000 {
        format!("{} Gbit/s", trim(bps as f64 / 1e9))
    } else if bps >= 1_000_000 {
        format!("{} Mbit/s", trim(bps as f64 / 1e6))
    } else {
        format!("{} kbit/s", trim(bps as f64 / 1e3))
    }
}

/// "3c-a9-f4-12-7e-0b" / "3c:a9:…" → "3C:A9:F4:12:7E:0B"; all-zero → None.
pub fn normalize_mac(s: &str) -> Option<String> {
    let hex: Vec<String> = s
        .trim()
        .split([':', '-'])
        .filter(|p| !p.is_empty())
        .map(|p| format!("{:0>2}", p.to_ascii_uppercase()))
        .collect();
    if hex.len() != 6 || hex.iter().any(|p| p.len() != 2 || !p.bytes().all(|b| b.is_ascii_hexdigit())) {
        return None;
    }
    if hex.iter().all(|p| p == "00") {
        return None;
    }
    Some(hex.join(":"))
}

/// Reads every adapter from the OS (read-only, no administrator rights needed).
pub fn read() -> anyhow::Result<Vec<Adapter>> {
    crate::platform::adapters()
}

/// Sorts for display: in use first, then up, physical before virtual, by name.
pub fn sort(list: &mut [Adapter]) {
    list.sort_by_key(|a| (!a.in_use(), !a.up, a.is_virtual, a.name.to_lowercase()));
}

/// Sample adapters for the CLI/GUI demo and screenshots.
pub fn demo() -> Vec<Adapter> {
    vec![
        Adapter {
            name: "Wi-Fi".into(),
            description: "Intel Wi-Fi 6E AX211 160MHz".into(),
            kind: Kind::Wifi,
            up: true,
            speed_bps: Some(1_201_000_000),
            mac: Some("3C:A9:F4:12:7E:0B".into()),
            mtu: Some(1500),
            ipv4: vec!["192.168.1.24/24".into()],
            ipv6: vec!["fe80::1c2:9ab4:7e1f:3a20/64".into()],
            gateways: vec!["192.168.1.1".into()],
            dhcp: Some(true),
            lease_ends: Some("2026-12-10 21:10".into()),
            dns: vec!["8.8.8.8".into(), "8.8.4.4".into()],
            ..Default::default()
        },
        Adapter {
            name: "Ethernet".into(),
            description: "Realtek PCIe 2.5GbE Family Controller".into(),
            kind: Kind::Ethernet,
            up: true,
            speed_bps: Some(1_000_000_000),
            mac: Some("D8:BB:C1:05:44:9E".into()),
            mtu: Some(1500),
            ipv4: vec!["192.168.1.31/24".into()],
            ipv6: vec!["fe80::7d4e:21ff:fe05:449e/64".into()],
            gateways: vec![],
            dhcp: Some(true),
            dns: vec!["8.8.8.8".into(), "8.8.4.4".into()],
            ..Default::default()
        },
        Adapter {
            name: "Bluetooth Network Connection".into(),
            description: "Bluetooth Device (Personal Area Network)".into(),
            kind: Kind::Other,
            up: false,
            mac: Some("3C:A9:F4:12:7E:0F".into()),
            mtu: Some(1500),
            ..Default::default()
        },
        Adapter {
            name: "vEthernet (Default Switch)".into(),
            description: "Hyper-V Virtual Ethernet Adapter".into(),
            kind: Kind::Ethernet,
            up: true,
            is_virtual: true,
            speed_bps: Some(10_000_000_000),
            mac: Some("00:15:5D:A1:20:01".into()),
            mtu: Some(1500),
            ipv4: vec!["172.27.96.1/20".into()],
            dhcp: Some(false),
            ..Default::default()
        },
    ]
}

// ------------------------------------------------------------------ Linux

/// `ip -j addr show` → adapters (loopback skipped). Kind, speed, virtual and
/// DNS come from sysfs / resolvectl and are filled in by the caller.
pub fn parse_ip_addr_json(json: &str) -> Vec<Adapter> {
    #[derive(serde::Deserialize)]
    struct Link {
        ifname: String,
        #[serde(default)]
        flags: Vec<String>,
        mtu: Option<u32>,
        operstate: Option<String>,
        link_type: Option<String>,
        address: Option<String>,
        #[serde(default)]
        addr_info: Vec<Addr>,
    }
    #[derive(serde::Deserialize)]
    struct Addr {
        family: Option<String>,
        local: Option<String>,
        prefixlen: Option<u32>,
        #[serde(default)]
        dynamic: bool,
    }
    let Ok(links) = serde_json::from_str::<Vec<Link>>(json.trim()) else {
        return Vec::new();
    };
    links
        .into_iter()
        .filter(|l| l.link_type.as_deref() != Some("loopback") && !l.flags.iter().any(|f| f == "LOOPBACK"))
        .map(|l| {
            let mut a = Adapter {
                name: l.ifname.clone(),
                up: l.operstate.as_deref() == Some("UP")
                    || (l.operstate.as_deref() == Some("UNKNOWN") && l.flags.iter().any(|f| f == "LOWER_UP")),
                mtu: l.mtu,
                mac: l.address.as_deref().and_then(normalize_mac),
                ..Default::default()
            };
            let mut dynamic = None;
            for x in &l.addr_info {
                let (Some(fam), Some(ip)) = (x.family.as_deref(), x.local.as_deref()) else { continue };
                let entry = match x.prefixlen {
                    Some(p) => format!("{ip}/{p}"),
                    None => ip.to_string(),
                };
                match fam {
                    "inet" => {
                        a.ipv4.push(entry);
                        dynamic = Some(dynamic.unwrap_or(false) || x.dynamic);
                    }
                    "inet6" => a.ipv6.push(entry),
                    _ => {}
                }
            }
            a.dhcp = dynamic;
            a
        })
        .collect()
}

/// `ip -j route show default` (or `ip -j -6 …`) → interface → gateways.
pub fn parse_ip_route_json(json: &str) -> BTreeMap<String, Vec<String>> {
    #[derive(serde::Deserialize)]
    struct Route {
        gateway: Option<String>,
        dev: Option<String>,
    }
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in serde_json::from_str::<Vec<Route>>(json.trim()).unwrap_or_default() {
        if let (Some(g), Some(d)) = (r.gateway, r.dev) {
            let v = out.entry(d).or_default();
            if !v.contains(&g) {
                v.push(g);
            }
        }
    }
    out
}

/// `resolvectl dns` → interface → servers ("Link 2 (eth0): 1.1.1.1 8.8.8.8").
pub fn parse_resolvectl_dns(out: &str) -> BTreeMap<String, Vec<String>> {
    let mut map = BTreeMap::new();
    for line in out.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("Link ") else { continue };
        let (Some(open), Some(close)) = (rest.find('('), rest.find("):")) else { continue };
        if close < open {
            continue;
        }
        let dev = rest[open + 1..close].to_string();
        let servers: Vec<String> = rest[close + 2..]
            .split_whitespace()
            .map(|s| s.split('#').next().unwrap_or(s).to_string())
            .collect();
        if !servers.is_empty() {
            map.insert(dev, servers);
        }
    }
    map
}

/// `nameserver` lines of /etc/resolv.conf.
pub fn parse_resolv_conf(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("nameserver"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

// ------------------------------------------------------------------ macOS

/// `networksetup -listallhardwareports` → device → hardware port name.
pub fn parse_hardware_ports(out: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut port: Option<String> = None;
    for line in out.lines() {
        let line = line.trim();
        if let Some(p) = line.strip_prefix("Hardware Port:") {
            port = Some(p.trim().to_string());
        } else if let Some(d) = line.strip_prefix("Device:") {
            if let Some(p) = port.take() {
                map.insert(d.trim().to_string(), p);
            }
        }
    }
    map
}

/// Kind of a macOS hardware port by its name.
pub fn port_kind(port: &str) -> Kind {
    let p = port.to_ascii_lowercase();
    if p.contains("wi-fi") || p.contains("airport") {
        Kind::Wifi
    } else if p.contains("ethernet") || p.contains("lan") || p.contains("thunderbolt") {
        Kind::Ethernet
    } else {
        Kind::Other
    }
}

/// `ifconfig` (macOS) → adapters by device name (loopback skipped).
pub fn parse_ifconfig(out: &str) -> Vec<Adapter> {
    let mut list: Vec<Adapter> = Vec::new();
    let mut flags_up = false;
    let mut has_status = false;
    let finish = |a: &mut Adapter, flags_up: bool, has_status: bool| {
        if !has_status {
            a.up = flags_up;
        }
    };
    for line in out.lines() {
        if !line.starts_with(['\t', ' ']) && line.contains(": flags=") {
            if let Some(last) = list.last_mut() {
                finish(last, flags_up, has_status);
            }
            let name = line.split(':').next().unwrap_or("").to_string();
            let flags = line.split('<').nth(1).and_then(|s| s.split('>').next()).unwrap_or("");
            flags_up = flags.split(',').any(|f| f == "UP") && flags.split(',').any(|f| f == "RUNNING");
            has_status = false;
            let mtu = line.split(" mtu ").nth(1).and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse().ok());
            list.push(Adapter { description: name.clone(), name, mtu, ..Default::default() });
            continue;
        }
        let Some(a) = list.last_mut() else { continue };
        let t = line.trim();
        let mut w = t.split_whitespace();
        match w.next() {
            Some("ether") => a.mac = w.next().and_then(normalize_mac),
            Some("inet") => {
                let ip = w.next().unwrap_or("");
                let mask = t.split(" netmask ").nth(1).and_then(|s| s.split_whitespace().next());
                let prefix = mask.and_then(|m| u32::from_str_radix(m.trim_start_matches("0x"), 16).ok()).map(u32::count_ones);
                a.ipv4.push(match prefix {
                    Some(p) => format!("{ip}/{p}"),
                    None => ip.to_string(),
                });
            }
            Some("inet6") => {
                let ip = w.next().unwrap_or("").split('%').next().unwrap_or("");
                let prefix = t.split(" prefixlen ").nth(1).and_then(|s| s.split_whitespace().next());
                a.ipv6.push(match prefix {
                    Some(p) => format!("{ip}/{p}"),
                    None => ip.to_string(),
                });
            }
            Some("status:") => {
                has_status = true;
                a.up = w.next() == Some("active");
            }
            _ => {}
        }
    }
    if let Some(last) = list.last_mut() {
        finish(last, flags_up, has_status);
    }
    list.retain(|a| !a.name.starts_with("lo"));
    list
}

/// `route -n get default` → (gateway, interface).
pub fn parse_route_get(out: &str) -> Option<(String, String)> {
    let mut gw = None;
    let mut dev = None;
    for line in out.lines() {
        let t = line.trim();
        if let Some(g) = t.strip_prefix("gateway:") {
            gw = Some(g.trim().split('%').next().unwrap_or("").to_string());
        } else if let Some(d) = t.strip_prefix("interface:") {
            dev = Some(d.trim().to_string());
        }
    }
    Some((gw.filter(|g| !g.is_empty())?, dev.filter(|d| !d.is_empty())?))
}

/// `scutil --dns` → interface → servers from the scoped resolvers, plus the
/// servers of the first general resolver under the key "".
pub fn parse_scutil_dns(out: &str) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut scoped = false;
    let mut servers: Vec<String> = Vec::new();
    let mut dev: Option<String> = None;
    let mut first_general = true;
    let mut flush = |servers: &mut Vec<String>, dev: &mut Option<String>, scoped: bool, map: &mut BTreeMap<String, Vec<String>>| {
        if !servers.is_empty() {
            if scoped {
                if let Some(d) = dev.take() {
                    map.entry(d).or_insert_with(|| servers.clone());
                }
            } else if first_general {
                map.insert(String::new(), servers.clone());
                first_general = false;
            }
        }
        servers.clear();
        *dev = None;
    };
    for line in out.lines() {
        let t = line.trim();
        if t.starts_with("DNS configuration") {
            flush(&mut servers, &mut dev, scoped, &mut map);
            scoped = t.contains("scoped");
        } else if t.starts_with("resolver #") {
            flush(&mut servers, &mut dev, scoped, &mut map);
        } else if t.starts_with("nameserver[") {
            if let Some((_, v)) = t.split_once(':') {
                let v = v.trim();
                if !v.is_empty() {
                    servers.push(v.to_string());
                }
            }
        } else if t.starts_with("if_index") {
            dev = t.split('(').nth(1).and_then(|s| s.split(')').next()).map(String::from);
        }
    }
    flush(&mut servers, &mut dev, scoped, &mut map);
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_and_mac() {
        assert_eq!(format_speed(1_201_000_000), "1.2 Gbit/s");
        assert_eq!(format_speed(1_000_000_000), "1 Gbit/s");
        assert_eq!(format_speed(100_000_000), "100 Mbit/s");
        assert_eq!(normalize_mac("3c-a9-f4-12-7e-0b").as_deref(), Some("3C:A9:F4:12:7E:0B"));
        assert_eq!(normalize_mac("0:1b:2:3:4:5").as_deref(), Some("00:1B:02:03:04:05"));
        assert_eq!(normalize_mac("00:00:00:00:00:00"), None);
        assert_eq!(normalize_mac(""), None);
    }

    #[test]
    fn linux_ip_addr() {
        let json = r#"[{"ifindex":1,"ifname":"lo","flags":["LOOPBACK","UP","LOWER_UP"],"mtu":65536,"operstate":"UNKNOWN","link_type":"loopback","address":"00:00:00:00:00:00","addr_info":[{"family":"inet","local":"127.0.0.1","prefixlen":8}]},
        {"ifindex":2,"ifname":"wlp2s0","flags":["BROADCAST","MULTICAST","UP","LOWER_UP"],"mtu":1500,"operstate":"UP","link_type":"ether","address":"3c:a9:f4:12:7e:0b","addr_info":[{"family":"inet","local":"192.168.1.24","prefixlen":24,"dynamic":true},{"family":"inet6","local":"fe80::1","prefixlen":64}]},
        {"ifindex":3,"ifname":"enp3s0","flags":["NO-CARRIER","BROADCAST","UP"],"mtu":1500,"operstate":"DOWN","link_type":"ether","address":"d8:bb:c1:05:44:9e","addr_info":[]}]"#;
        let a = parse_ip_addr_json(json);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].name, "wlp2s0");
        assert!(a[0].up);
        assert_eq!(a[0].ipv4, vec!["192.168.1.24/24"]);
        assert_eq!(a[0].ipv6, vec!["fe80::1/64"]);
        assert_eq!(a[0].dhcp, Some(true));
        assert_eq!(a[0].mac.as_deref(), Some("3C:A9:F4:12:7E:0B"));
        assert!(!a[1].up);
        assert_eq!(a[1].dhcp, None);
    }

    #[test]
    fn linux_routes_and_dns() {
        let r = parse_ip_route_json(r#"[{"dst":"default","gateway":"192.168.1.1","dev":"wlp2s0","protocol":"dhcp"}]"#);
        assert_eq!(r["wlp2s0"], vec!["192.168.1.1"]);
        let d = parse_resolvectl_dns("Global:\nLink 2 (wlp2s0): 1.1.1.1 8.8.8.8#dns.google\nLink 3 (enp3s0):\n");
        assert_eq!(d["wlp2s0"], vec!["1.1.1.1", "8.8.8.8"]);
        assert!(!d.contains_key("enp3s0"));
        assert_eq!(parse_resolv_conf("# x\nnameserver 127.0.0.53\noptions edns0\n"), vec!["127.0.0.53"]);
    }

    #[test]
    fn macos_ifconfig() {
        let out = "lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384\n\tinet 127.0.0.1 netmask 0xff000000\n\
en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500\n\tether 3c:a9:f4:12:7e:0b\n\tinet6 fe80::1c2:9ab4%en0 prefixlen 64 secured scopeid 0x6\n\tinet 192.168.1.24 netmask 0xffffff00 broadcast 192.168.1.255\n\tstatus: active\n\
en1: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500\n\tether d8:bb:c1:05:44:9e\n\tstatus: inactive\n\
utun0: flags=8051<UP,POINTOPOINT,RUNNING,MULTICAST> mtu 1380\n\tinet6 fe80::ce81%utun0 prefixlen 64 scopeid 0xf\n";
        let a = parse_ifconfig(out);
        assert_eq!(a.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["en0", "en1", "utun0"]);
        assert!(a[0].up && !a[1].up && a[2].up);
        assert_eq!(a[0].ipv4, vec!["192.168.1.24/24"]);
        assert_eq!(a[0].ipv6, vec!["fe80::1c2:9ab4/64"]);
        assert_eq!(a[0].mtu, Some(1500));
        assert_eq!(a[2].mtu, Some(1380));
    }

    #[test]
    fn macos_ports_route_dns() {
        let p = parse_hardware_ports("\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: 3c:a9\n\nHardware Port: Thunderbolt Bridge\nDevice: bridge0\n");
        assert_eq!(p["en0"], "Wi-Fi");
        assert_eq!(port_kind("Wi-Fi"), Kind::Wifi);
        assert_eq!(port_kind("USB 10/100/1000 LAN"), Kind::Ethernet);
        assert_eq!(
            parse_route_get("   route to: default\ndestination: default\n    gateway: 192.168.1.1\n  interface: en0\n"),
            Some(("192.168.1.1".into(), "en0".into()))
        );
        let dns = "DNS configuration\n\nresolver #1\n  nameserver[0] : 8.8.8.8\n  nameserver[1] : 8.8.4.4\n  if_index : 6 (en0)\n\nresolver #2\n  domain   : local\n\n\
DNS configuration (for scoped queries)\n\nresolver #1\n  nameserver[0] : 192.168.1.1\n  if_index : 6 (en0)\n";
        let m = parse_scutil_dns(dns);
        assert_eq!(m[""], vec!["8.8.8.8", "8.8.4.4"]);
        assert_eq!(m["en0"], vec!["192.168.1.1"]);
    }

    #[test]
    fn texts() {
        crate::i18n::set_lang(crate::Lang::En);
        let a = &demo()[0];
        assert!(a.in_use());
        assert_eq!(a.status_text(), "Connected · 1.2 Gbit/s");
        assert_eq!(a.assigned_text(), "DHCP · lease ends 2026-12-10 21:10");
        assert!(a.details().contains("192.168.1.24/24"));
        let mut list = demo();
        list.reverse();
        sort(&mut list);
        assert_eq!(list[0].name, "Wi-Fi");
    }
}
