//! Smart repair: quick connection checks and the fixes they suggest.
//!
//! Checks use only the standard library. They contact public resolvers
//! (1.1.1.1, 8.8.8.8) and look up `example.com`; nothing else is sent.

use crate::backup::NetworkBackup;
use crate::{Action, DnsProvider};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Host used for the name-lookup check (reserved for documentation, RFC 2606).
pub const LOOKUP_HOST: &str = "example.com";
/// Addresses used for the "internet by address" check.
pub const PROBE_ADDRS: [&str; 2] = ["1.1.1.1:443", "8.8.8.8:443"];
const TIMEOUT: Duration = Duration::from_secs(3);
/// A lookup slower than this counts as a problem.
const SLOW_LOOKUP: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ok,
    Problem,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub title: String,
    pub detail: String,
    pub state: State,
    /// Fix offered for a problem.
    pub fix: Option<Action>,
}

fn check(title: String, state: State, detail: String, fix: Option<Action>) -> Check {
    Check { title, detail, state, fix }
}

fn ms(d: Duration) -> u128 {
    d.as_millis()
}

/// Connects to the first reachable address; returns it and the time taken.
fn reach(addrs: &[SocketAddr]) -> Option<(SocketAddr, Duration)> {
    addrs.iter().find_map(|a| {
        let start = Instant::now();
        TcpStream::connect_timeout(a, TIMEOUT).ok().map(|_| (*a, start.elapsed()))
    })
}

/// Runs all checks. `settings` is the current DNS/proxy configuration
/// (`backup::capture()`), if it could be read.
pub fn run(settings: Option<&NetworkBackup>) -> Vec<Check> {
    let mut out = Vec::new();

    // 1. Internet by address (no DNS involved).
    let probes: Vec<SocketAddr> = PROBE_ADDRS.iter().filter_map(|a| a.parse().ok()).collect();
    let by_addr = reach(&probes);
    out.push(match by_addr {
        Some((a, t)) => check(crate::ts("Internet", "İnternet").into(), State::Ok, t!("Reachable · {} ms to {}", "Erişilebilir · {} ms ({})", ms(t), a.ip()), None),
        None => check(
            crate::ts("Internet", "İnternet").into(),
            State::Problem,
            crate::ts("Can't reach the internet by address. The connection or router may be down.", "İnternete adresle ulaşılamıyor. Bağlantı ya da modem kapalı olabilir.").into(),
            Some(Action::RenewIp),
        ),
    });

    // 2. Name lookup.
    let start = Instant::now();
    let lookup = (LOOKUP_HOST, 443).to_socket_addrs().map(|i| i.collect::<Vec<_>>());
    let took = start.elapsed();
    let resolved = match &lookup {
        Ok(a) if !a.is_empty() => {
            let slow = took > SLOW_LOOKUP;
            out.push(check(
                crate::ts("DNS lookups", "DNS sorguları").into(),
                if slow { State::Problem } else { State::Ok },
                if slow {
                    t!("Took {} ms. The DNS server is slow.", "{} ms sürdü. DNS sunucusu yavaş.", ms(took))
                } else {
                    t!("{} resolved in {} ms", "{} {} ms'de çözüldü", LOOKUP_HOST, ms(took))
                },
                slow.then_some(Action::SetDns(DnsProvider::Cloudflare)),
            ));
            a.clone()
        }
        _ => {
            out.push(check(
                crate::ts("DNS lookups", "DNS sorguları").into(),
                State::Problem,
                crate::ts("Names don't resolve. The DNS server is unreachable or failing.", "Adlar çözülmüyor. DNS sunucusuna ulaşılamıyor ya da hata veriyor.").into(),
                Some(if by_addr.is_some() { Action::SetDns(DnsProvider::Cloudflare) } else { Action::FlushDns }),
            ));
            Vec::new()
        }
    };

    // 3. A website by name.
    out.push(if resolved.is_empty() {
        check(crate::ts("Websites", "Web siteleri").into(), State::Skipped, crate::ts("Skipped: no address to try.", "Atlandı: denenecek adres yok.").into(), None)
    } else {
        match reach(&resolved) {
            Some((_, t)) => check(crate::ts("Websites", "Web siteleri").into(), State::Ok, t!("{} answers in {} ms", "{} {} ms'de yanıt veriyor", LOOKUP_HOST, ms(t)), None),
            None => check(
                crate::ts("Websites", "Web siteleri").into(),
                State::Problem,
                crate::ts("The name resolves but the site can't be reached.", "Ad çözülüyor ama siteye ulaşılamıyor.").into(),
                Some(Action::FlushDns),
            ),
        }
    });

    // 4. Proxy.
    let proxy = settings.map(|s| &s.proxy);
    out.push(match proxy {
        None => check("Proxy".into(), State::Skipped, crate::ts("Couldn't read the proxy settings.", "Proxy ayarları okunamadı.").into(), None),
        Some(p) if !p.enabled => check("Proxy".into(), State::Ok, crate::ts("Off", "Kapalı").into(), None),
        Some(p) => {
            let server = p.server.clone().unwrap_or_default();
            let sites_fail = out.iter().any(|c| c.state == State::Problem);
            check(
                "Proxy".into(),
                if sites_fail { State::Problem } else { State::Ok },
                t!("On · {}", "Açık · {}", server),
                sites_fail.then_some(Action::ClearProxy),
            )
        }
    });

    // 5. DNS configuration.
    out.push(match settings {
        None => check(crate::ts("DNS settings", "DNS ayarları").into(), State::Skipped, crate::ts("Couldn't read the DNS settings.", "DNS ayarları okunamadı.").into(), None),
        Some(s) => check(crate::ts("DNS settings", "DNS ayarları").into(), State::Ok, describe_dns(s), None),
    });
    out
}

/// "Google DNS", "Automatic (from your router)", or the server list.
pub fn describe_dns(s: &NetworkBackup) -> String {
    match in_use(s) {
        Some(Some(p)) => p.name().to_string(),
        Some(None) => crate::ts("Automatic (from your router)", "Otomatik (modemden)").to_string(),
        None => {
            let mut all: Vec<String> = s.dns.iter().filter_map(|d| d.servers.clone()).flatten().collect();
            all.dedup();
            if all.is_empty() {
                "-".into()
            } else {
                all.join(", ")
            }
        }
    }
}

/// DNS used by every interface: `Some(None)` = automatic, `Some(Some(p))` =
/// a known provider, `None` = mixed or custom servers.
pub fn in_use(s: &NetworkBackup) -> Option<Option<DnsProvider>> {
    if s.dns.is_empty() {
        return None;
    }
    let auto = |d: &crate::backup::DnsBackup| d.servers.as_ref().is_none_or(|v| v.is_empty());
    if s.dns.iter().all(auto) {
        return Some(None);
    }
    [DnsProvider::Google, DnsProvider::Cloudflare, DnsProvider::Opendns].into_iter().find_map(|p| {
        let want: Vec<String> = p.servers().iter().map(|x| x.to_string()).collect();
        s.dns
            .iter()
            .all(|d| d.servers.as_ref().is_some_and(|v| v.iter().all(|x| want.contains(x)) && !v.is_empty()))
            .then_some(Some(p))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{DnsBackup, ProxyBackup};

    fn settings(servers: Vec<Option<Vec<&str>>>) -> NetworkBackup {
        NetworkBackup {
            format: 1,
            created: String::new(),
            os: String::new(),
            dns: servers
                .into_iter()
                .enumerate()
                .map(|(i, s)| DnsBackup {
                    interface: format!("if{i}"),
                    servers: s.map(|v| v.into_iter().map(String::from).collect()),
                    extra: Default::default(),
                })
                .collect(),
            proxy: ProxyBackup::default(),
        }
    }

    #[test]
    fn detects_provider_in_use() {
        assert_eq!(in_use(&settings(vec![Some(vec!["8.8.8.8", "8.8.4.4"]), Some(vec!["8.8.8.8"])])), Some(Some(DnsProvider::Google)));
        assert_eq!(in_use(&settings(vec![None, Some(vec![])])), Some(None));
        assert_eq!(in_use(&settings(vec![Some(vec!["8.8.8.8"]), None])), None);
        assert_eq!(in_use(&settings(vec![Some(vec!["9.9.9.9"])])), None);
        assert_eq!(in_use(&settings(vec![])), None);
    }
}
