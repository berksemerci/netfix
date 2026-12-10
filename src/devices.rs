//! Local devices (Networks › Local devices, `asbrun devices`).
//!
//! The list comes from the operating system's neighbor (ARP) table: the
//! devices this computer has talked to recently. Asbrun doesn't scan the
//! network. Names are asked from the router (reverse DNS), so those lookups
//! stay on the local network. IPv4 only.

use crate::adapters::{Adapter, Kind};
use anyhow::{bail, Result};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Answered recently.
    Active,
    /// Known, but not confirmed lately.
    Seen,
    /// The OS doesn't say (macOS).
    Unknown,
}

/// One neighbor-table entry as the platform layer reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Neighbor {
    pub ip: Ipv4Addr,
    pub mac: Option<String>,
    pub state: State,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub ip: Ipv4Addr,
    pub mac: Option<String>,
    pub state: State,
    pub name: Option<String>,
    pub is_router: bool,
    pub is_self: bool,
}

impl Device {
    /// The MAC is locally administered: phones and laptops use such random
    /// "private" addresses instead of their hardware address.
    pub fn private_mac(&self) -> bool {
        self.mac
            .as_deref()
            .and_then(|m| u8::from_str_radix(m.get(..2)?, 16).ok())
            .is_some_and(|b| b & 0x02 != 0)
    }
}

/// The local network of the adapter in use, and what is on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Lan {
    pub adapter: String,
    pub kind: Kind,
    /// "192.168.1.0/24".
    pub network: String,
    pub gateway: Option<Ipv4Addr>,
    pub devices: Vec<Device>,
}

impl Lan {
    pub fn active(&self) -> usize {
        self.devices.iter().filter(|d| d.state == State::Active && !d.is_self).count()
    }
    pub fn router(&self) -> Option<&Device> {
        self.devices.iter().find(|d| d.is_router)
    }
}

/// "192.168.1.24/24" → (address, prefix length).
pub fn split_cidr(s: &str) -> Option<(Ipv4Addr, u8)> {
    let (ip, p) = s.split_once('/').unwrap_or((s, "32"));
    let p: u8 = p.parse().ok().filter(|p| *p <= 32)?;
    Some((ip.parse().ok()?, p))
}

fn mask(prefix: u8) -> u32 {
    if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix as u32)
    }
}

/// True for a unicast address of the network (not the network or broadcast
/// address, not multicast).
pub fn in_subnet(ip: Ipv4Addr, net: Ipv4Addr, prefix: u8) -> bool {
    let m = mask(prefix);
    let (a, n) = (u32::from(ip), u32::from(net));
    if a & m != n & m || ip.is_multicast() || ip.is_broadcast() || ip.is_unspecified() {
        return false;
    }
    prefix >= 31 || (a & !m != 0 && a & !m != !m)
}

/// A MAC that names a real device (not empty, all-zero or broadcast).
fn usable_mac(m: &str) -> Option<String> {
    let m = crate::adapters::normalize_mac(m)?;
    (m != "FF:FF:FF:FF:FF:FF" && !m.starts_with("01:00:5E")).then_some(m)
}

// ------------------------------------------------------------------ parsers

/// JSON from the Windows neighbor script: [{alias, ip, mac, state}], state
/// as the NetNeighbor name ("Reachable", "Stale", …).
pub fn parse_windows_json(json: &str, alias: &str) -> Vec<Neighbor> {
    #[derive(serde::Deserialize)]
    struct Raw {
        alias: String,
        ip: String,
        mac: Option<String>,
        state: Option<String>,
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
        .filter(|r| r.alias == alias)
        .filter_map(|r| {
            let state = match r.state.as_deref()? {
                "Reachable" | "Permanent" => State::Active,
                "Stale" | "Delay" | "Probe" => State::Seen,
                _ => return None,
            };
            Some(Neighbor { ip: r.ip.parse().ok()?, mac: r.mac.as_deref().and_then(usable_mac), state })
        })
        .collect()
}

/// `ip -j -4 neigh show` (Linux), for one device.
pub fn parse_ip_neigh_json(json: &str, dev: &str) -> Vec<Neighbor> {
    #[derive(serde::Deserialize)]
    struct Raw {
        dst: String,
        dev: Option<String>,
        lladdr: Option<String>,
        #[serde(default)]
        state: Vec<String>,
    }
    serde_json::from_str::<Vec<Raw>>(json.trim())
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.dev.as_deref() == Some(dev))
        .filter_map(|r| {
            let s = r.state.first().map(String::as_str).unwrap_or("");
            let state = match s {
                "REACHABLE" | "PERMANENT" | "NOARP" => State::Active,
                "STALE" | "DELAY" | "PROBE" => State::Seen,
                _ => return None,
            };
            Some(Neighbor { ip: r.dst.parse().ok()?, mac: r.lladdr.as_deref().and_then(usable_mac), state })
        })
        .collect()
}

/// `arp -an` (macOS), for one device: "? (192.168.1.1) at a4:2b:… on en0 ifscope [ethernet]".
pub fn parse_arp(out: &str, dev: &str) -> Vec<Neighbor> {
    out.lines()
        .filter_map(|l| {
            let ip = l.split('(').nth(1)?.split(')').next()?.parse().ok()?;
            let mac = l.split(" at ").nth(1)?.split_whitespace().next()?;
            let on = l.split(" on ").nth(1)?.split_whitespace().next()?;
            (on == dev).then_some(())?;
            Some(Neighbor { ip, mac: Some(usable_mac(mac)?), state: State::Unknown })
        })
        .collect()
}

// ------------------------------------------------------------------ names (reverse DNS)

/// PTR query for `ip` ("24.1.168.192.in-addr.arpa").
pub fn ptr_query(id: u16, ip: Ipv4Addr) -> Vec<u8> {
    let o = ip.octets();
    let name = format!("{}.{}.{}.{}.in-addr.arpa", o[3], o[2], o[1], o[0]);
    let mut q = crate::dnsbench::build_query(id, &name);
    let n = q.len();
    q[n - 3] = 12; // type PTR
    q
}

/// Reads a (possibly compressed) DNS name at `pos`.
fn read_name(msg: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut end = None;
    for _ in 0..64 {
        let len = *msg.get(pos)? as usize;
        if len == 0 {
            return Some((labels.join("."), end.unwrap_or(pos + 1)));
        }
        if len & 0xc0 == 0xc0 {
            let ptr = ((len & 0x3f) << 8) | *msg.get(pos + 1)? as usize;
            end.get_or_insert(pos + 2);
            pos = ptr;
            continue;
        }
        labels.push(String::from_utf8_lossy(msg.get(pos + 1..pos + 1 + len)?).into_owned());
        pos += 1 + len;
    }
    None
}

/// The first PTR name in a response to query `id`.
pub fn parse_ptr_answer(msg: &[u8], id: u16) -> Option<String> {
    if !crate::dnsbench::is_answer(msg, id) || msg[3] & 0x0f != 0 {
        return None;
    }
    let qd = u16::from_be_bytes([msg[4], msg[5]]) as usize;
    let an = u16::from_be_bytes([msg[6], msg[7]]) as usize;
    let mut pos = 12;
    for _ in 0..qd {
        pos = read_name(msg, pos)?.1 + 4;
    }
    for _ in 0..an {
        let (_, p) = read_name(msg, pos)?;
        let rtype = u16::from_be_bytes([*msg.get(p)?, *msg.get(p + 1)?]);
        let rdlen = u16::from_be_bytes([*msg.get(p + 8)?, *msg.get(p + 9)?]) as usize;
        if rtype == 12 {
            let (name, _) = read_name(msg, p + 10)?;
            return (!name.is_empty()).then(|| name.trim_end_matches('.').to_string());
        }
        pos = p + 10 + rdlen;
    }
    None
}

/// Asks `server` for the names of `ips`, all at once; unanswered = None.
pub fn lookup_names(server: Ipv4Addr, ips: &[Ipv4Addr]) -> Vec<Option<String>> {
    let mut names = vec![None; ips.len()];
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else { return names };
    if sock.connect(SocketAddrV4::new(server, 53)).is_err() {
        return names;
    }
    let base: u16 = (std::process::id() as u16).wrapping_mul(31);
    for (i, ip) in ips.iter().enumerate() {
        let _ = sock.send(&ptr_query(base.wrapping_add(i as u16), *ip));
    }
    let start = Instant::now();
    let deadline = Duration::from_millis(1500);
    let mut buf = [0u8; 1500];
    while names.iter().any(Option::is_none) {
        let Some(left) = deadline.checked_sub(start.elapsed()) else { break };
        if sock.set_read_timeout(Some(left.max(Duration::from_millis(1)))).is_err() {
            break;
        }
        let Ok(n) = sock.recv(&mut buf) else { break };
        if n < 2 {
            continue;
        }
        let i = u16::from_be_bytes([buf[0], buf[1]]).wrapping_sub(base) as usize;
        if i < ips.len() {
            if let Some(name) = parse_ptr_answer(&buf[..n], base.wrapping_add(i as u16)) {
                names[i] = Some(name);
            }
        }
    }
    names
}

// ------------------------------------------------------------------ putting it together

/// Builds the device list for `adapter` from its neighbor entries.
pub fn assemble(adapter: &Adapter, neighbors: Vec<Neighbor>) -> Result<Lan> {
    let Some((self_ip, prefix)) = adapter.ipv4.first().and_then(|s| split_cidr(s)) else {
        bail!("{}", crate::ts("The adapter in use has no IPv4 address.", "Kullanılan bağdaştırıcının IPv4 adresi yok."));
    };
    let m = mask(prefix);
    let net = Ipv4Addr::from(u32::from(self_ip) & m);
    let gateway: Option<Ipv4Addr> = adapter.gateways.iter().find_map(|g| g.parse().ok());
    let mut devices: Vec<Device> = Vec::new();
    for n in neighbors {
        if !in_subnet(n.ip, net, prefix) || n.ip == self_ip || devices.iter().any(|d| d.ip == n.ip) {
            continue;
        }
        devices.push(Device { ip: n.ip, mac: n.mac, state: n.state, name: None, is_router: Some(n.ip) == gateway, is_self: false });
    }
    devices.push(Device { ip: self_ip, mac: adapter.mac.clone(), state: State::Active, name: None, is_router: false, is_self: true });
    devices.sort_by_key(|d| u32::from(d.ip));
    Ok(Lan { adapter: adapter.name.clone(), kind: adapter.kind, network: format!("{net}/{prefix}"), gateway, devices })
}

/// Reads the local devices (neighbor table of the adapter in use, names from
/// the router). Sends only reverse-DNS lookups to the router.
pub fn scan() -> Result<Lan> {
    let adapters = crate::adapters::read()?;
    let Some(adapter) = adapters.iter().find(|a| a.in_use() && !a.ipv4.is_empty()) else {
        bail!("{}", crate::ts("Not connected to a network.", "Bir ağa bağlı değilsiniz."));
    };
    let neighbors = crate::platform::neighbors(adapter)?;
    let mut lan = assemble(adapter, neighbors)?;
    if let Some(gw) = lan.gateway {
        let ips: Vec<Ipv4Addr> = lan.devices.iter().map(|d| d.ip).collect();
        for (d, name) in lan.devices.iter_mut().zip(lookup_names(gw, &ips)) {
            d.name = name;
        }
    }
    Ok(lan)
}

pub fn state_text(s: State) -> &'static str {
    match s {
        State::Active => crate::ts("Active", "Etkin"),
        State::Seen => crate::ts("Seen earlier", "Daha önce görüldü"),
        State::Unknown => "—",
    }
}

/// Plain-text list (CLI, copy button).
pub fn report(lan: &Lan) -> String {
    let mut out = t!(
        "{} · {} · {} device(s)\n",
        "{} · {} · {} cihaz\n",
        lan.adapter,
        lan.network,
        lan.devices.len()
    );
    for d in &lan.devices {
        let mut name = d.name.clone().unwrap_or_default();
        if d.is_self {
            name = format!("{} {name}", crate::ts("(this computer)", "(bu bilgisayar)"));
        } else if d.is_router {
            name = format!("{} {name}", crate::ts("(router)", "(modem)"));
        }
        let state = if d.is_self { "" } else { state_text(d.state) };
        let mac = d.mac.clone().unwrap_or_else(|| "—".into());
        out.push_str(format!("  {:<15}  {mac:<17}  {:<14}  {}", d.ip.to_string(), state, name.trim()).trim_end());
        out.push('\n');
    }
    out
}

/// Sample network for screenshots and demos.
pub fn demo() -> Lan {
    let dev = |ip: [u8; 4], mac: &str, state, name: Option<&str>, is_router, is_self| Device {
        ip: Ipv4Addr::from(ip),
        mac: Some(mac.into()),
        state,
        name: name.map(String::from),
        is_router,
        is_self,
    };
    Lan {
        adapter: "Wi-Fi".into(),
        kind: Kind::Wifi,
        network: "192.168.1.0/24".into(),
        gateway: Some(Ipv4Addr::new(192, 168, 1, 1)),
        devices: vec![
            dev([192, 168, 1, 1], "A4:2B:B0:11:22:33", State::Active, Some("router.home"), true, false),
            dev([192, 168, 1, 24], "3C:A9:F4:12:7E:0B", State::Active, Some("desktop-pc.home"), false, true),
            dev([192, 168, 1, 31], "D8:BB:C1:05:44:9E", State::Active, Some("living-room-tv.home"), false, false),
            dev([192, 168, 1, 40], "7A:1F:3E:90:12:C4", State::Active, None, false, false),
            dev([192, 168, 1, 44], "E6:02:9A:31:7B:55", State::Active, Some("pixel-8.home"), false, false),
            dev([192, 168, 1, 52], "00:1E:0B:44:55:66", State::Seen, Some("printer.home"), false, false),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subnet() {
        let net = Ipv4Addr::new(192, 168, 1, 0);
        assert!(in_subnet(Ipv4Addr::new(192, 168, 1, 7), net, 24));
        assert!(!in_subnet(Ipv4Addr::new(192, 168, 1, 255), net, 24), "broadcast");
        assert!(!in_subnet(Ipv4Addr::new(192, 168, 1, 0), net, 24), "network");
        assert!(!in_subnet(Ipv4Addr::new(192, 168, 2, 7), net, 24));
        assert!(!in_subnet(Ipv4Addr::new(224, 0, 0, 2), net, 24));
        assert_eq!(split_cidr("10.0.0.5/8"), Some((Ipv4Addr::new(10, 0, 0, 5), 8)));
    }

    #[test]
    fn windows_neighbors() {
        let j = r#"[{"alias":"Wi-Fi","ip":"192.168.1.1","mac":"A4-2B-B0-11-22-33","state":"Reachable"},
        {"alias":"Wi-Fi","ip":"192.168.1.52","mac":"00-1E-0B-44-55-66","state":"Stale"},
        {"alias":"Wi-Fi","ip":"192.168.1.60","mac":"00-00-00-00-00-00","state":"Unreachable"},
        {"alias":"Wi-Fi","ip":"224.0.0.22","mac":"01-00-5E-00-00-16","state":"Permanent"},
        {"alias":"Ethernet","ip":"10.0.0.1","mac":"11-22-33-44-55-66","state":"Reachable"}]"#;
        let n = parse_windows_json(j, "Wi-Fi");
        assert_eq!(n.len(), 3);
        assert_eq!(n[0].state, State::Active);
        assert_eq!(n[1].state, State::Seen);
        assert_eq!(n[2].mac, None, "multicast MAC dropped");
    }

    #[test]
    fn linux_and_macos_neighbors() {
        let j = r#"[{"dst":"192.168.1.1","dev":"wlp2s0","lladdr":"a4:2b:b0:11:22:33","state":["REACHABLE"]},
        {"dst":"192.168.1.9","dev":"wlp2s0","state":["FAILED"]},
        {"dst":"192.168.1.52","dev":"wlp2s0","lladdr":"00:1e:0b:44:55:66","state":["STALE"]}]"#;
        let n = parse_ip_neigh_json(j, "wlp2s0");
        assert_eq!(n.len(), 2);
        assert_eq!(n[1].state, State::Seen);
        let a = "? (192.168.1.1) at a4:2b:b0:11:22:33 on en0 ifscope [ethernet]\n\
? (192.168.1.9) at (incomplete) on en0 ifscope [ethernet]\n\
? (10.0.0.1) at 11:22:33:44:55:66 on en5 ifscope [ethernet]\n\
? (224.0.0.251) at 1:0:5e:0:0:fb on en0 ifscope permanent [ethernet]\n";
        let n = parse_arp(a, "en0");
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].mac.as_deref(), Some("A4:2B:B0:11:22:33"));
    }

    #[test]
    fn ptr_round_trip() {
        let q = ptr_query(7, Ipv4Addr::new(192, 168, 1, 24));
        assert_eq!(&q[12..17], &[2, b'2', b'4', 1, b'1']);
        assert_eq!(&q[q.len() - 4..], &[0, 12, 0, 1]);
        // Response: header, the question copied, one PTR answer using a pointer to the question name.
        let mut r = q.clone();
        r[2] = 0x81;
        r[3] = 0x80;
        r[7] = 1; // ANCOUNT
        r.extend_from_slice(&[0xc0, 12, 0, 12, 0, 1, 0, 0, 0, 60]);
        let mut rd = vec![10u8];
        rd.extend_from_slice(b"desktop-pc");
        rd.push(4);
        rd.extend_from_slice(b"home");
        rd.push(0);
        r.extend_from_slice(&(rd.len() as u16).to_be_bytes());
        r.extend_from_slice(&rd);
        assert_eq!(parse_ptr_answer(&r, 7).as_deref(), Some("desktop-pc.home"));
        assert_eq!(parse_ptr_answer(&r, 8), None);
    }

    #[test]
    fn assemble_marks_router_and_self() {
        let a = Adapter {
            name: "Wi-Fi".into(),
            up: true,
            mac: Some("3C:A9:F4:12:7E:0B".into()),
            ipv4: vec!["192.168.1.24/24".into()],
            gateways: vec!["192.168.1.1".into()],
            ..Default::default()
        };
        let n = vec![
            Neighbor { ip: Ipv4Addr::new(192, 168, 1, 31), mac: Some("D8:BB:C1:05:44:9E".into()), state: State::Active },
            Neighbor { ip: Ipv4Addr::new(192, 168, 1, 1), mac: Some("A4:2B:B0:11:22:33".into()), state: State::Active },
            Neighbor { ip: Ipv4Addr::new(192, 168, 1, 255), mac: None, state: State::Active },
            Neighbor { ip: Ipv4Addr::new(192, 168, 1, 1), mac: None, state: State::Seen },
        ];
        let lan = assemble(&a, n).unwrap();
        assert_eq!(lan.network, "192.168.1.0/24");
        assert_eq!(lan.devices.len(), 3);
        assert!(lan.devices[0].is_router);
        assert!(lan.devices[1].is_self);
        assert_eq!(lan.active(), 2);
        let d = demo();
        assert!(d.devices.iter().find(|x| x.ip == Ipv4Addr::new(192, 168, 1, 40)).unwrap().private_mac());
        assert!(!d.devices[0].private_mac());
        crate::i18n::set_lang(crate::Lang::En);
        assert!(report(&d).contains("(router) router.home"));
    }
}
