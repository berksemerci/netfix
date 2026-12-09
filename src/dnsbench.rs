//! DNS benchmark (Tests › DNS benchmark, `asbrun dns-bench`).
//!
//! Asks each DNS server for the same popular names, directly over UDP port
//! 53 (the system DNS cache is not involved), and measures how long the
//! answers take. Only these names are sent, and only when the user runs the
//! test. IPv4 servers only.

use crate::DnsProvider;
use anyhow::Result;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Names asked for: popular sites that every resolver has a reason to cache.
pub const NAMES: [&str; 10] = [
    "google.com",
    "youtube.com",
    "wikipedia.org",
    "microsoft.com",
    "apple.com",
    "amazon.com",
    "github.com",
    "cloudflare.com",
    "instagram.com",
    "netflix.com",
];
pub const ROUNDS: usize = 3;
const TIMEOUT: Duration = Duration::from_millis(1500);

/// A DNS server to test.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub name: String,
    pub addr: Ipv4Addr,
    /// One of the providers Asbrun can switch to.
    pub provider: Option<DnsProvider>,
    /// The computer uses this server now.
    pub current: bool,
}

/// Times for one server, round by round (`None` = no answer).
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub server: Server,
    /// `ROUNDS * NAMES.len()` entries: round 0 first.
    pub times: Vec<Option<f64>>,
}

impl Outcome {
    /// Median of all answered lookups.
    pub fn typical(&self) -> Option<f64> {
        median(self.times.iter().flatten().copied().collect())
    }

    /// Average of the first round (before the server could cache the names).
    pub fn first(&self) -> Option<f64> {
        let first: Vec<f64> = self.times.iter().take(NAMES.len()).flatten().copied().collect();
        (!first.is_empty()).then(|| first.iter().sum::<f64>() / first.len() as f64)
    }

    pub fn answered_pct(&self) -> f64 {
        if self.times.is_empty() {
            return 0.0;
        }
        self.times.iter().flatten().count() as f64 * 100.0 / self.times.len() as f64
    }
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    Some(if v.len().is_multiple_of(2) { (v[m - 1] + v[m]) / 2.0 } else { v[m] })
}

const PROVIDERS: [DnsProvider; 3] = [DnsProvider::Cloudflare, DnsProvider::Google, DnsProvider::Opendns];

/// Short provider name for tables ("Cloudflare").
pub fn short_name(p: DnsProvider) -> &'static str {
    match p {
        DnsProvider::Google => "Google",
        DnsProvider::Cloudflare => "Cloudflare",
        DnsProvider::Opendns => "OpenDNS",
    }
}

/// The servers to test: the providers Asbrun can switch to, plus the first
/// IPv4 DNS server the computer uses now (unless it is one of them, or a
/// local stub such as 127.0.0.53 that would only measure its own cache).
pub fn servers(current_dns: &[String]) -> Vec<Server> {
    let current: Option<Ipv4Addr> = current_dns.iter().find_map(|s| s.trim().parse().ok());
    let mut list: Vec<Server> = PROVIDERS
        .iter()
        .map(|&p| {
            let addr: Ipv4Addr = p.servers()[0].parse().expect("provider address");
            let current = current.is_some_and(|c| p.servers().iter().any(|s| s.parse() == Ok(c)));
            Server { name: short_name(p).to_string(), addr, provider: Some(p), current }
        })
        .collect();
    if let Some(c) = current {
        if !list.iter().any(|s| s.current) && !c.is_loopback() && !c.is_unspecified() {
            let name = if c.is_private() {
                crate::ts("Your router", "Modeminiz")
            } else {
                crate::ts("Current DNS", "Mevcut DNS")
            };
            list.push(Server { name: name.to_string(), addr: c, provider: None, current: true });
        }
    }
    list
}

/// The DNS servers the computer uses now (adapters in use first).
pub fn current_dns() -> Vec<String> {
    let Ok(list) = crate::adapters::read() else { return Vec::new() };
    list.iter().filter(|a| a.in_use()).chain(list.iter().filter(|a| a.up && !a.in_use())).flat_map(|a| a.dns.clone()).collect()
}

/// Builds a standard recursive query for the A record of `name`.
pub fn build_query(id: u16, name: &str) -> Vec<u8> {
    let mut q = Vec::with_capacity(17 + name.len());
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]); // RD; 1 question
    for label in name.split('.').filter(|l| !l.is_empty()) {
        q.push(label.len().min(63) as u8);
        q.extend_from_slice(&label.as_bytes()[..label.len().min(63)]);
    }
    q.extend_from_slice(&[0, 0, 1, 0, 1]); // root; type A; class IN
    q
}

/// True if `resp` answers query `id` (NOERROR or NXDOMAIN).
pub fn is_answer(resp: &[u8], id: u16) -> bool {
    resp.len() >= 12 && resp[..2] == id.to_be_bytes() && resp[2] & 0x80 != 0 && matches!(resp[3] & 0x0f, 0 | 3)
}

/// One lookup; returns the time in ms, or None on timeout/error.
fn lookup(sock: &UdpSocket, id: u16, name: &str) -> Option<f64> {
    let q = build_query(id, name);
    let start = Instant::now();
    sock.send(&q).ok()?;
    let mut buf = [0u8; 1500];
    loop {
        let left = TIMEOUT.checked_sub(start.elapsed())?;
        sock.set_read_timeout(Some(left.max(Duration::from_millis(1)))).ok()?;
        let n = sock.recv(&mut buf).ok()?;
        if is_answer(&buf[..n], id) {
            return Some(start.elapsed().as_secs_f64() * 1000.0);
        }
        // A late answer to an earlier query: keep waiting for ours.
    }
}

/// Runs the benchmark. Servers take turns name by name, so a short network
/// hiccup affects all of them alike. `progress(done, total)` is called after
/// every lookup. Stops early when `cancel` is set.
pub fn run(servers: &[Server], cancel: &AtomicBool, progress: &mut dyn FnMut(usize, usize)) -> Result<Vec<Outcome>> {
    let mut socks = Vec::new();
    for s in servers {
        let sock = UdpSocket::bind("0.0.0.0:0")?;
        sock.connect(SocketAddrV4::new(s.addr, 53))?;
        socks.push(sock);
    }
    let mut out: Vec<Outcome> = servers.iter().map(|s| Outcome { server: s.clone(), times: Vec::new() }).collect();
    let total = ROUNDS * NAMES.len() * servers.len();
    let mut done = 0;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let mut id: u16 = (std::process::id() as u16) ^ (nanos as u16);
    'outer: for _ in 0..ROUNDS {
        for name in NAMES {
            for (i, sock) in socks.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break 'outer;
                }
                id = id.wrapping_add(1);
                out[i].times.push(lookup(sock, id, name));
                done += 1;
                progress(done, total);
            }
        }
    }
    Ok(out)
}

/// Fastest first; servers that never answered last.
pub fn rank(outcomes: &mut [Outcome]) {
    outcomes.sort_by(|a, b| match (a.typical(), b.typical()) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
}

/// What to suggest after [`rank`].
#[derive(Debug, Clone, PartialEq)]
pub enum Advice {
    /// Switch to this provider; it is `faster_ms` quicker than the current
    /// server (None when the current one wasn't measured).
    Switch { provider: DnsProvider, faster_ms: Option<f64> },
    /// The current server is the fastest, or close enough.
    Keep,
    /// No server answered.
    NoAnswers,
}

/// Recommends switching only for a clear gain: at least 5 ms and 20 %
/// quicker than the current server, and answering at least 90 % of lookups.
pub fn advice(ranked: &[Outcome]) -> Advice {
    let Some(best) = ranked.iter().find(|o| o.typical().is_some()) else { return Advice::NoAnswers };
    if best.server.current {
        return Advice::Keep;
    }
    let candidate = ranked.iter().find(|o| o.server.provider.is_some() && o.answered_pct() >= 90.0 && o.typical().is_some());
    let (Some(c), Some(provider)) = (candidate, candidate.and_then(|c| c.server.provider)) else { return Advice::Keep };
    let ct = c.typical().unwrap_or_default();
    match ranked.iter().find(|o| o.server.current).and_then(Outcome::typical) {
        Some(cur) if cur - ct >= 5.0 && ct <= cur * 0.8 => Advice::Switch { provider, faster_ms: Some(cur - ct) },
        Some(_) => Advice::Keep,
        // Current server unknown or not answering: suggest the fastest provider.
        None => Advice::Switch { provider, faster_ms: None },
    }
}

/// Plain-text report (CLI, copy button, Activity log).
pub fn report(ranked: &[Outcome]) -> String {
    use crate::probe::fmt_ms;
    let dash = || "—".to_string();
    let mut out = format!(
        "{:<3}{:<38}{:>9}{:>14}{:>10}\n",
        "#",
        crate::ts("Server", "Sunucu"),
        crate::ts("Typical", "Tipik"),
        crate::ts("First lookup", "İlk sorgu"),
        crate::ts("Answered", "Yanıt"),
    );
    for (i, o) in ranked.iter().enumerate() {
        let mut name = format!("{} ({})", o.server.name, o.server.addr);
        if o.server.current {
            name.push_str(crate::ts(" · current", " · mevcut"));
        }
        out.push_str(&format!(
            "{:<3}{:<38}{:>9}{:>14}{:>9.0}%\n",
            i + 1,
            name,
            o.typical().map(fmt_ms).unwrap_or_else(dash),
            o.first().map(fmt_ms).unwrap_or_else(dash),
            o.answered_pct()
        ));
    }
    out.push('\n');
    out.push_str(&advice_text(&advice(ranked)));
    out
}

/// One sentence for [`Advice`].
pub fn advice_text(a: &Advice) -> String {
    match a {
        Advice::Switch { provider, faster_ms: Some(ms) } => t!(
            "{} is the fastest for you: about {:.0} ms quicker per lookup than your current DNS.",
            "{} sizin için en hızlısı: mevcut DNS'inizden sorgu başına yaklaşık {:.0} ms daha hızlı.",
            provider.name(),
            ms
        ),
        Advice::Switch { provider, faster_ms: None } => t!(
            "{} is the fastest for you. Your current DNS couldn't be measured.",
            "{} sizin için en hızlısı. Mevcut DNS'iniz ölçülemedi.",
            provider.name()
        ),
        Advice::Keep => crate::ts(
            "Your current DNS is already fast: switching wouldn't make a noticeable difference.",
            "Mevcut DNS'iniz zaten hızlı: değiştirmek fark edilir bir kazanç sağlamaz.",
        )
        .into(),
        Advice::NoAnswers => crate::ts(
            "No DNS server answered. Port 53 may be blocked by a firewall, VPN or the network.",
            "Hiçbir DNS sunucusu yanıt vermedi. 53 numaralı port bir güvenlik duvarı, VPN veya ağ tarafından engelleniyor olabilir.",
        )
        .into(),
    }
}

/// Sample results for screenshots and demos.
pub fn demo() -> Vec<Outcome> {
    let make = |name: &str, addr: [u8; 4], provider: Option<DnsProvider>, current: bool, base: f64, first: f64, lost: usize| {
        let mut times = Vec::new();
        for r in 0..ROUNDS {
            for i in 0..NAMES.len() {
                let jitter = ((i * 7 + r * 3) % 5) as f64 * 0.6;
                let t = if r == 0 { first + jitter } else { base + jitter };
                times.push(if i < lost && r == 1 { None } else { Some(t) });
            }
        }
        Outcome { server: Server { name: name.into(), addr: Ipv4Addr::from(addr), provider, current }, times }
    };
    let mut v = vec![
        make("Cloudflare", [1, 1, 1, 1], Some(DnsProvider::Cloudflare), false, 8.2, 14.0, 0),
        make("Google", [8, 8, 8, 8], Some(DnsProvider::Google), false, 11.4, 31.0, 0),
        make("OpenDNS", [208, 67, 222, 222], Some(DnsProvider::Opendns), false, 39.8, 62.0, 2),
        make(crate::ts("Your router", "Modeminiz"), [192, 168, 1, 1], None, true, 29.6, 48.0, 0),
    ];
    rank(&mut v);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_bytes() {
        let q = build_query(0x1234, "a.bc");
        assert_eq!(q, vec![0x12, 0x34, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, b'a', 2, b'b', b'c', 0, 0, 1, 0, 1]);
        assert!(is_answer(&[0x12, 0x34, 0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0], 0x1234));
        assert!(is_answer(&[0x12, 0x34, 0x81, 0x83, 0, 1, 0, 0, 0, 0, 0, 0], 0x1234), "NXDOMAIN is an answer");
        assert!(!is_answer(&[0x12, 0x34, 0x81, 0x82, 0, 1, 0, 0, 0, 0, 0, 0], 0x1234), "SERVFAIL is not");
        assert!(!is_answer(&[0x12, 0x35, 0x81, 0x80, 0, 1, 0, 0, 0, 0, 0, 0], 0x1234));
        assert!(!is_answer(&[0x12, 0x34, 0x01, 0x00], 0x1234));
    }

    #[test]
    fn server_list() {
        crate::i18n::set_lang(crate::Lang::En);
        let s = servers(&["192.168.1.1".into()]);
        assert_eq!(s.len(), 4);
        assert_eq!(s[3].name, "Your router");
        assert!(s[3].current);
        let s = servers(&["1.0.0.1".into()]);
        assert_eq!(s.len(), 3);
        assert!(s.iter().any(|x| x.current && x.provider == Some(DnsProvider::Cloudflare)));
        assert_eq!(servers(&["127.0.0.53".into()]).len(), 3);
        assert_eq!(servers(&["fe80::1".into()]).len(), 3);
    }

    #[test]
    fn stats_rank_advice() {
        crate::i18n::set_lang(crate::Lang::En);
        let d = demo();
        assert_eq!(d[0].server.name, "Cloudflare");
        assert_eq!(d.last().unwrap().server.name, "OpenDNS");
        assert!(d.last().unwrap().answered_pct() < 100.0);
        match advice(&d) {
            Advice::Switch { provider, faster_ms: Some(ms) } => {
                assert_eq!(provider, DnsProvider::Cloudflare);
                assert!(ms > 15.0);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(vec![4.0, 1.0, 2.0, 3.0]), Some(2.5));
        // Current server only slightly slower: keep it.
        let mut close = demo();
        for o in &mut close {
            if o.server.current {
                o.times = o.times.iter().map(|t| t.map(|_| 10.0)).collect();
            }
        }
        rank(&mut close);
        assert_eq!(advice(&close), Advice::Keep);
        assert!(report(&d).contains("Cloudflare (1.1.1.1)"));
    }
}
