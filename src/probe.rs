//! Ping and traceroute (Tests › Ping & traceroute, `asbrun ping`, `asbrun trace`).
//!
//! Packets go only to the host the user typed, and only when they start a
//! test. Windows uses the system ICMP API (iphlpapi.dll), so no localized
//! command output has to be parsed; macOS and Linux run the system `ping`
//! and `traceroute` (or `tracepath`) with `LC_ALL=C` and parse their output.
//! IPv4 and IPv6 (macOS uses `ping6` / `traceroute6`); a name is tried as
//! IPv4 first.

use anyhow::{bail, Result};
use std::net::{IpAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};

/// How long to wait for each reply, in milliseconds.
pub const TIMEOUT_MS: u32 = 2000;
pub const MAX_HOPS: u8 = 30;

/// One traceroute hop.
#[derive(Debug, Clone, PartialEq)]
pub struct Hop {
    pub ttl: u8,
    /// `None` = no reply ("*").
    pub addr: Option<IpAddr>,
    pub ms: Option<f64>,
    /// This hop is the target.
    pub reached: bool,
}

/// Accepts a host name or IPv4 address; rejects anything that could be read
/// as a command-line option or contains characters a host can't have.
pub fn valid_target(host: &str) -> bool {
    let h = host.trim();
    !h.is_empty()
        && h.len() <= 253
        && !h.starts_with('-')
        && !h.starts_with('.')
        && h.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b':')
}

/// Resolves a target to an IP address; for a name, IPv4 is preferred.
pub fn resolve(host: &str) -> Result<IpAddr> {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    if !valid_target(h) {
        bail!("{}", t!("'{h}' is not a valid host name or address.", "'{h}' geçerli bir ana bilgisayar adı veya adres değil."));
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        if ip.is_unspecified() || ip.is_multicast() {
            bail!("{}", t!("'{h}' is not a host address.", "'{h}' bir ana bilgisayar adresi değil."));
        }
        return Ok(ip);
    }
    let addrs: Vec<IpAddr> = (h, 0)
        .to_socket_addrs()
        .map_err(|_| anyhow::anyhow!(t!("Couldn't find '{h}' (name lookup failed).", "'{h}' bulunamadı (ad çözümlenemedi).")))?
        .map(|a| a.ip())
        .collect();
    addrs
        .iter()
        .find(|a| a.is_ipv4())
        .or_else(|| addrs.first())
        .copied()
        .ok_or_else(|| anyhow::anyhow!(t!("'{h}' has no address.", "'{h}' için adres yok.")))
}

// ------------------------------------------------------------------ statistics

/// Summary of a ping run; `replies[i]` is `None` for a lost ping.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stats {
    pub sent: usize,
    pub received: usize,
    pub min: f64,
    pub avg: f64,
    pub max: f64,
    /// Mean difference between consecutive replies.
    pub jitter: f64,
}

impl Stats {
    pub fn of(replies: &[Option<f64>]) -> Stats {
        let got: Vec<f64> = replies.iter().flatten().copied().collect();
        let mut s = Stats { sent: replies.len(), received: got.len(), ..Default::default() };
        if got.is_empty() {
            return s;
        }
        s.min = got.iter().copied().fold(f64::INFINITY, f64::min);
        s.max = got.iter().copied().fold(0.0, f64::max);
        s.avg = got.iter().sum::<f64>() / got.len() as f64;
        if got.len() > 1 {
            s.jitter = got.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (got.len() - 1) as f64;
        }
        s
    }

    pub fn lost(&self) -> usize {
        self.sent - self.received
    }

    pub fn loss_pct(&self) -> f64 {
        if self.sent == 0 {
            0.0
        } else {
            self.lost() as f64 * 100.0 / self.sent as f64
        }
    }

    /// One plain sentence about the result.
    pub fn verdict(&self) -> String {
        if self.sent == 0 {
            return String::new();
        }
        if self.received == 0 {
            return crate::ts(
                "No replies. The host may be down, or it doesn't answer ping.",
                "Yanıt yok. Sunucu kapalı olabilir ya da ping'e yanıt vermiyor.",
            )
            .into();
        }
        let loss = self.loss_pct();
        if loss >= 10.0 {
            return t!(
                "Unstable: {:.0}% of the pings were lost. Check the cable or Wi-Fi signal, then your router.",
                "Kararsız: ping'lerin %{:.0}'i kayboldu. Önce kabloyu veya Wi-Fi sinyalini, sonra modemi kontrol edin.",
                loss
            );
        }
        if self.avg > 150.0 {
            return crate::ts(
                "Slow: replies take more than 150 ms on average. Calls and games will lag.",
                "Yavaş: yanıtlar ortalama 150 ms'den uzun sürüyor. Görüşmeler ve oyunlar gecikir.",
            )
            .into();
        }
        if self.jitter > 30.0 {
            return crate::ts(
                "Uneven: the delay changes a lot from ping to ping (jitter), which hurts calls and games.",
                "Dengesiz: gecikme ping'den ping'e çok değişiyor (jitter); bu görüşmeleri ve oyunları etkiler.",
            )
            .into();
        }
        match self.lost() {
            0 => crate::ts("Good connection: every ping answered quickly.", "Bağlantı iyi: her ping hızlı yanıtlandı.").into(),
            n => t!(
                "Good connection. {n} ping was lost, which can happen now and then, especially over Wi-Fi.",
                "Bağlantı iyi. {n} ping kayboldu; bu, özellikle Wi-Fi'da arada bir olabilir."
            ),
        }
    }
}

/// "14 ms", "0.8 ms".
pub fn fmt_ms(ms: f64) -> String {
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

/// Plain-text ping report (CLI, copy button).
pub fn ping_report(target: &str, ip: IpAddr, replies: &[Option<f64>]) -> String {
    let mut out = t!("Ping {target} ({ip})\n", "Ping {target} ({ip})\n");
    for (i, r) in replies.iter().enumerate() {
        match r {
            Some(ms) => out.push_str(&format!("  {:>3}  {}\n", i + 1, fmt_ms(*ms))),
            None => out.push_str(&format!("  {:>3}  {}\n", i + 1, crate::ts("lost", "kayıp"))),
        }
    }
    let s = Stats::of(replies);
    out.push_str(&t!(
        "{} sent, {} received, {} lost",
        "{} gönderildi, {} alındı, {} kayıp",
        s.sent,
        s.received,
        s.lost()
    ));
    if s.received > 0 {
        out.push_str(&format!(
            " · min {} · {} {} · max {} · jitter {}",
            fmt_ms(s.min),
            crate::ts("avg", "ort"),
            fmt_ms(s.avg),
            fmt_ms(s.max),
            fmt_ms(s.jitter)
        ));
    }
    out.push('\n');
    out.push_str(&s.verdict());
    out
}

/// What a hop is, in plain words ("Your router", "Destination", …).
pub fn hop_note(h: &Hop) -> &'static str {
    if h.reached {
        return crate::ts("Destination", "Hedef");
    }
    match h.addr {
        None => crate::ts("No reply (often normal)", "Yanıt yok (çoğu zaman normal)"),
        Some(a) if h.ttl == 1 && is_local(a) => crate::ts("Your router", "Modeminiz"),
        Some(a) if is_local(a) || is_shared(a) => crate::ts("Provider network", "Servis sağlayıcı ağı"),
        _ => "",
    }
}

/// 100.64.0.0/10 (carrier-grade NAT).
fn is_shared(a: IpAddr) -> bool {
    matches!(a, IpAddr::V4(v4) if v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1]))
}

/// Private IPv4, or IPv6 unique-local (fc00::/7) or link-local (fe80::/10).
fn is_local(a: IpAddr) -> bool {
    match a {
        IpAddr::V4(v4) => v4.is_private(),
        IpAddr::V6(v6) => {
            let s = v6.segments()[0];
            (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80
        }
    }
}

/// Plain-text traceroute report (CLI, copy button).
pub fn trace_report(target: &str, ip: IpAddr, hops: &[Hop]) -> String {
    let mut out = t!("Traceroute {target} ({ip})\n", "Traceroute {target} ({ip})\n");
    let w = hops.iter().filter_map(|h| h.addr).map(|a| a.to_string().len()).max().unwrap_or(0).max(16);
    for h in hops {
        let addr = h.addr.map(|a| a.to_string()).unwrap_or_else(|| "*".into());
        let ms = h.ms.map(fmt_ms).unwrap_or_else(|| "—".into());
        out.push_str(format!("  {:>2}  {addr:<w$} {ms:>8}  {}", h.ttl, hop_note(h)).trim_end());
        out.push('\n');
    }
    if !hops.iter().any(|h| h.reached) && !hops.is_empty() {
        out.push_str(crate::ts("The target wasn't reached.", "Hedefe ulaşılamadı."));
        out.push('\n');
    }
    out
}

// ------------------------------------------------------------------ running

/// Sends `count` pings, about one per second; `on(index, reply)` is called
/// for each one in order. Stops early when `cancel` is set.
pub fn ping(ip: IpAddr, count: usize, cancel: &AtomicBool, on: &mut dyn FnMut(usize, Option<f64>)) -> Result<()> {
    sys::ping(ip, count, cancel, on)
}

/// Traces the route to `ip`; `on` is called for each hop as it answers.
pub fn trace(ip: IpAddr, cancel: &AtomicBool, on: &mut dyn FnMut(Hop)) -> Result<()> {
    sys::trace(ip, cancel, on)
}

fn cancelled(c: &AtomicBool) -> bool {
    c.load(Ordering::Relaxed)
}

#[cfg(windows)]
mod sys {
    use super::*;
    use std::ffi::c_void;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::time::{Duration, Instant};

    #[repr(C)]
    struct IpOptionInformation {
        ttl: u8,
        tos: u8,
        flags: u8,
        options_size: u8,
        options_data: *mut u8,
    }

    #[repr(C)]
    struct IcmpEchoReply {
        address: u32,
        status: u32,
        round_trip_time: u32,
        data_size: u16,
        reserved: u16,
        data: *mut c_void,
        options: IpOptionInformation,
    }

    /// sockaddr_in6
    #[repr(C)]
    struct SockaddrIn6 {
        family: u16,
        port: u16,
        flowinfo: u32,
        addr: [u8; 16],
        scope_id: u32,
    }

    const AF_INET6: u16 = 23;
    // ICMPV6_ECHO_REPLY: a packed IPV6_ADDRESS_EX (port, flowinfo, the
    // address at bytes 6..22, scope id), then Status at 28 and the round-trip
    // time at 32; 36 bytes in all.
    const V6_ADDR: usize = 6;
    const V6_STATUS: usize = 28;
    const V6_REPLY_LEN: usize = 36;
    const ERROR_NETWORK_UNREACHABLE: i32 = 1231;

    thread_local! {
        /// Set when Windows has no route for an IPv6 echo.
        static NO_ROUTE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Fails with a plain message when the computer has no IPv6 route to `ip`.
    fn check_route(h: &Handle, ip: IpAddr) -> Result<()> {
        if !ip.is_ipv6() {
            return Ok(());
        }
        NO_ROUTE.set(false);
        echo(h, ip, 128);
        if NO_ROUTE.get() {
            bail!(
                "{}",
                crate::ts(
                    "This computer has no IPv6 connection to that address. Try an IPv4 address or a name instead.",
                    "Bu bilgisayarın o adrese IPv6 bağlantısı yok. Bunun yerine bir IPv4 adresi ya da ad deneyin.",
                )
            );
        }
        Ok(())
    }

    #[link(name = "iphlpapi")]
    extern "system" {
        fn Icmp6CreateFile() -> isize;
        #[allow(clippy::too_many_arguments)]
        fn Icmp6SendEcho2(
            h: isize,
            event: isize,
            apc: *const c_void,
            context: *const c_void,
            source: *const SockaddrIn6,
            dest: *const SockaddrIn6,
            data: *const c_void,
            size: u16,
            options: *const IpOptionInformation,
            reply: *mut c_void,
            reply_size: u32,
            timeout: u32,
        ) -> u32;
        fn IcmpCreateFile() -> isize;
        fn IcmpCloseHandle(h: isize) -> i32;
        fn IcmpSendEcho(
            h: isize,
            dest: u32,
            data: *const c_void,
            size: u16,
            options: *const IpOptionInformation,
            reply: *mut c_void,
            reply_size: u32,
            timeout: u32,
        ) -> u32;
    }

    const IP_SUCCESS: u32 = 0;
    const IP_TTL_EXPIRED_TRANSIT: u32 = 11013;

    struct Handle(isize);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { IcmpCloseHandle(self.0) };
        }
    }

    fn open(v6: bool) -> Result<Handle> {
        let h = unsafe { if v6 { Icmp6CreateFile() } else { IcmpCreateFile() } };
        if h == -1 || h == 0 {
            bail!("{}", crate::ts("Couldn't open the Windows ICMP service.", "Windows ICMP hizmeti açılamadı."));
        }
        Ok(Handle(h))
    }

    /// One echo; returns (responder, status, elapsed ms) or None on timeout/error.
    fn echo(h: &Handle, ip: IpAddr, ttl: u8) -> Option<(IpAddr, u32, f64)> {
        match ip {
            IpAddr::V4(v4) => echo4(h, v4, ttl).map(|(a, st, ms)| (IpAddr::V4(a), st, ms)),
            IpAddr::V6(v6) => echo6(h, v6, ttl).map(|(a, st, ms)| (IpAddr::V6(a), st, ms)),
        }
    }

    fn echo6(h: &Handle, ip: Ipv6Addr, ttl: u8) -> Option<(Ipv6Addr, u32, f64)> {
        let data = *b"asbrun-probe-asbrun-probe-asbrun";
        let opts = IpOptionInformation { ttl, tos: 0, flags: 0, options_size: 0, options_data: std::ptr::null_mut() };
        let src = SockaddrIn6 { family: AF_INET6, port: 0, flowinfo: 0, addr: [0; 16], scope_id: 0 };
        let dst = SockaddrIn6 { family: AF_INET6, port: 0, flowinfo: 0, addr: ip.octets(), scope_id: 0 };
        // Reply, echoed data, room for an ICMP error and an IO_STATUS_BLOCK.
        let mut buf = vec![0u8; V6_REPLY_LEN + data.len() + 8 + 16 + 64];
        let start = Instant::now();
        let n = unsafe {
            Icmp6SendEcho2(
                h.0,
                0,
                std::ptr::null(),
                std::ptr::null(),
                &src,
                &dst,
                data.as_ptr().cast(),
                data.len() as u16,
                &opts,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                TIMEOUT_MS,
            )
        };
        if n == 0 && std::io::Error::last_os_error().raw_os_error() == Some(ERROR_NETWORK_UNREACHABLE) {
            NO_ROUTE.set(true);
        }
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let addr: [u8; 16] = buf[V6_ADDR..V6_ADDR + 16].try_into().ok()?;
        let status = u32::from_ne_bytes(buf[V6_STATUS..V6_STATUS + 4].try_into().ok()?);
        let from = Ipv6Addr::from(addr);
        if from.is_unspecified() || (n == 0 && status != IP_TTL_EXPIRED_TRANSIT) {
            return None;
        }
        Some((from, status, ms))
    }

    fn echo4(h: &Handle, ip: Ipv4Addr, ttl: u8) -> Option<(Ipv4Addr, u32, f64)> {
        let data = *b"asbrun-probe-asbrun-probe-asbrun";
        let opts = IpOptionInformation { ttl, tos: 0, flags: 0, options_size: 0, options_data: std::ptr::null_mut() };
        let mut buf = vec![0u8; std::mem::size_of::<IcmpEchoReply>() + data.len() + 64];
        let start = Instant::now();
        let n = unsafe {
            IcmpSendEcho(
                h.0,
                u32::from_ne_bytes(ip.octets()),
                data.as_ptr().cast(),
                data.len() as u16,
                &opts,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                TIMEOUT_MS,
            )
        };
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        // SAFETY: the buffer is at least one reply long; read unaligned.
        let r: IcmpEchoReply = unsafe { std::ptr::read_unaligned(buf.as_ptr().cast()) };
        if r.address == 0 || (n == 0 && r.status != IP_TTL_EXPIRED_TRANSIT) {
            return None;
        }
        Some((Ipv4Addr::from(r.address.to_ne_bytes()), r.status, ms))
    }

    pub fn ping(ip: IpAddr, count: usize, cancel: &AtomicBool, on: &mut dyn FnMut(usize, Option<f64>)) -> Result<()> {
        let h = open(ip.is_ipv6())?;
        check_route(&h, ip)?;
        for i in 0..count {
            if cancelled(cancel) {
                break;
            }
            let start = Instant::now();
            let got = echo(&h, ip, 128).filter(|(from, st, _)| *st == IP_SUCCESS && *from == ip).map(|(_, _, ms)| ms);
            on(i, got);
            if i + 1 < count {
                let wait = Duration::from_secs(1).saturating_sub(start.elapsed());
                std::thread::sleep(wait);
            }
        }
        Ok(())
    }

    pub fn trace(ip: IpAddr, cancel: &AtomicBool, on: &mut dyn FnMut(Hop)) -> Result<()> {
        let h = open(ip.is_ipv6())?;
        check_route(&h, ip)?;
        for ttl in 1..=MAX_HOPS {
            if cancelled(cancel) {
                break;
            }
            let hop = match echo(&h, ip, ttl) {
                Some((from, st, ms)) if st == IP_SUCCESS || st == IP_TTL_EXPIRED_TRANSIT => {
                    Hop { ttl, addr: Some(from), ms: Some(ms), reached: from == ip && st == IP_SUCCESS }
                }
                _ => Hop { ttl, addr: None, ms: None, reached: false },
            };
            let done = hop.reached;
            on(hop);
            if done {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod sys {
    use super::*;
    use crate::cmd::{command, exists};
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Stdio};

    /// `icmp_seq` of the first ping (Linux iputils counts from 1).
    const FIRST_SEQ: u32 = if cfg!(target_os = "macos") { 0 } else { 1 };

    fn spawn(program: &str, args: &[String]) -> Result<Child> {
        command(program)
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| anyhow::anyhow!(t!("Couldn't run '{program}': {e}", "'{program}' çalıştırılamadı: {e}")))
    }

    /// Reads lines until EOF or cancel; the child is killed on cancel.
    fn lines(mut child: Child, cancel: &AtomicBool, f: &mut dyn FnMut(&str) -> bool) {
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if cancelled(cancel) || !f(&line) {
                    break;
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Adds `-6` for an IPv6 target (Linux iputils / BusyBox).
    fn family(ip: IpAddr, mut args: Vec<String>) -> Vec<String> {
        if ip.is_ipv6() {
            args.insert(0, "-6".into());
        }
        args
    }

    pub fn ping(ip: IpAddr, count: usize, cancel: &AtomicBool, on: &mut dyn FnMut(usize, Option<f64>)) -> Result<()> {
        let args = vec!["-n".into(), "-c".into(), count.to_string(), ip.to_string()];
        // macOS ping is IPv4 only; ping6 does IPv6.
        let child = if ip.is_ipv6() && cfg!(target_os = "macos") { spawn("ping6", &args)? } else { spawn("ping", &family(ip, args))? };
        let mut next = 0usize;
        lines(child, cancel, &mut |line| {
            if let Some(ev) = parse_ping_line(line) {
                let (seq, ms) = match ev {
                    PingLine::Reply { seq, ms } => (seq, Some(ms)),
                    PingLine::Lost { seq } => (seq, None),
                };
                let idx = seq.saturating_sub(FIRST_SEQ) as usize;
                if idx >= next && idx < count {
                    for lost in next..idx {
                        on(lost, None);
                    }
                    on(idx, ms);
                    next = idx + 1;
                }
            }
            next < count
        });
        if !cancelled(cancel) {
            for lost in next..count {
                on(lost, None);
            }
        }
        Ok(())
    }

    pub fn trace(ip: IpAddr, cancel: &AtomicBool, on: &mut dyn FnMut(Hop)) -> Result<()> {
        let max = MAX_HOPS.to_string();
        let args: Vec<String> = vec!["-n".into(), "-q".into(), "1".into(), "-w".into(), "2".into(), "-m".into(), max.clone(), ip.to_string()];
        let child = if ip.is_ipv6() && cfg!(target_os = "macos") {
            spawn("traceroute6", &args)?
        } else if exists("traceroute") {
            spawn("traceroute", &family(ip, args))?
        } else if exists("tracepath") {
            spawn("tracepath", &family(ip, vec!["-n".into(), "-m".into(), max, ip.to_string()]))?
        } else {
            bail!("{}", crate::ts("Neither traceroute nor tracepath is installed.", "traceroute veya tracepath kurulu değil."));
        };
        let mut last = 0u8;
        lines(child, cancel, &mut |line| {
            if let Some(mut hop) = parse_trace_line(line) {
                if hop.ttl > last {
                    last = hop.ttl;
                    hop.reached = hop.addr == Some(ip);
                    let done = hop.reached;
                    on(hop);
                    return !done;
                }
            }
            true
        });
        Ok(())
    }
}

// ------------------------------------------------------------------ parsers (Unix tool output)

#[derive(Debug, Clone, PartialEq)]
pub enum PingLine {
    Reply { seq: u32, ms: f64 },
    Lost { seq: u32 },
}

/// One line of `ping` output (LC_ALL=C), Linux iputils, BusyBox or macOS.
pub fn parse_ping_line(line: &str) -> Option<PingLine> {
    let l = line.trim();
    if l.starts_with("Request timeout for icmp_seq") {
        let seq = l.rsplit(' ').next()?.parse().ok()?;
        return Some(PingLine::Lost { seq });
    }
    if l.starts_with("no answer yet for icmp_seq=") {
        let seq = l.trim_start_matches("no answer yet for icmp_seq=").parse().ok()?;
        return Some(PingLine::Lost { seq });
    }
    if !l.contains("bytes from") || l.contains("DUP!") {
        return None;
    }
    let field = |key: &str| l.split(key).nth(1).and_then(|s| s.split([' ', ':']).next());
    let seq = field("icmp_seq=").or_else(|| field("seq="))?.parse().ok()?;
    let ms = field("time=")?.trim_end_matches("ms").parse().ok()?;
    Some(PingLine::Reply { seq, ms })
}

/// One hop line of `traceroute -n -q 1` or `tracepath -n`.
pub fn parse_trace_line(line: &str) -> Option<Hop> {
    let l = line.trim();
    let (num, rest) = l.split_once(|c: char| c.is_whitespace() || c == ':')?;
    let num = num.trim_end_matches('?');
    let ttl: u8 = num.parse().ok()?;
    let rest = rest.trim_start_matches(':').trim();
    if rest.contains("[LOCALHOST]") {
        return None;
    }
    if rest.starts_with('*') || rest.starts_with("no reply") {
        return Some(Hop { ttl, addr: None, ms: None, reached: false });
    }
    let mut words = rest.split_whitespace();
    let addr: IpAddr = words.next()?.parse().ok()?;
    let ms = words.find_map(|w| w.trim_end_matches("ms").parse::<f64>().ok());
    Some(Hop { ttl, addr: Some(addr), ms, reached: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets() {
        assert!(valid_target("google.com"));
        assert!(valid_target("1.1.1.1"));
        assert!(!valid_target("-c 5"));
        assert!(!valid_target("a b"));
        assert!(!valid_target("x;rm"));
        assert!(!valid_target(""));
        assert_eq!(resolve("192.168.1.1").unwrap(), IpAddr::from([192, 168, 1, 1]));
        assert_eq!(resolve("::1").unwrap(), "::1".parse::<IpAddr>().unwrap());
        assert_eq!(resolve(" [2606:4700:4700::1111] ").unwrap(), "2606:4700:4700::1111".parse::<IpAddr>().unwrap());
        assert!(resolve("::").is_err());
        assert!(resolve("ff02::1").is_err());
        assert!(resolve("0.0.0.0").is_err());
        assert!(resolve("--help").is_err());
    }

    #[test]
    fn stats_and_verdict() {
        crate::i18n::set_lang(crate::Lang::En);
        let s = Stats::of(&[Some(10.0), Some(14.0), None, Some(12.0)]);
        assert_eq!((s.sent, s.received, s.lost()), (4, 3, 1));
        assert_eq!((s.min, s.max, s.avg), (10.0, 14.0, 12.0));
        assert_eq!(s.jitter, 3.0);
        assert!(s.verdict().starts_with("Unstable"));
        let good = Stats::of(&[Some(10.0); 20]);
        assert!(good.verdict().starts_with("Good connection: every"));
        assert!(Stats::of(&[None, None]).verdict().starts_with("No replies"));
        assert_eq!(fmt_ms(0.84), "0.8 ms");
        assert_eq!(fmt_ms(14.2), "14 ms");
    }

    #[test]
    fn ping_lines() {
        assert_eq!(
            parse_ping_line("64 bytes from 1.1.1.1: icmp_seq=3 ttl=57 time=14.2 ms"),
            Some(PingLine::Reply { seq: 3, ms: 14.2 })
        );
        assert_eq!(
            parse_ping_line("64 bytes from 1.1.1.1: seq=0 ttl=57 time=9.875 ms"),
            Some(PingLine::Reply { seq: 0, ms: 9.875 })
        );
        // macOS ping6
        assert_eq!(parse_ping_line("16 bytes from 2606:4700:4700::1111, icmp_seq=0 hlim=57 time=14.913 ms"), Some(PingLine::Reply { seq: 0, ms: 14.913 }));
        assert_eq!(parse_ping_line("Request timeout for icmp_seq 4"), Some(PingLine::Lost { seq: 4 }));
        assert_eq!(parse_ping_line("no answer yet for icmp_seq=2"), Some(PingLine::Lost { seq: 2 }));
        assert_eq!(parse_ping_line("PING 1.1.1.1 (1.1.1.1) 56(84) bytes of data."), None);
        assert_eq!(parse_ping_line("64 bytes from 1.1.1.1: icmp_seq=3 ttl=57 time=14.2 ms (DUP!)"), None);
    }

    #[test]
    fn trace_lines() {
        let h = parse_trace_line(" 1  192.168.1.1  2.123 ms").unwrap();
        assert_eq!((h.ttl, h.addr, h.ms), (1, Some(IpAddr::from([192, 168, 1, 1])), Some(2.123)));
        assert_eq!(parse_trace_line(" 3  *").unwrap().addr, None);
        let v6 = parse_trace_line(" 2  2a02:ff0:2fc::1  9.871 ms").unwrap();
        assert_eq!((v6.ttl, v6.addr, v6.ms), (2, Some("2a02:ff0:2fc::1".parse().unwrap()), Some(9.871)));
        let t = parse_trace_line(" 2:  10.34.0.1                                             9.512ms ").unwrap();
        assert_eq!((t.ttl, t.ms), (2, Some(9.512)));
        assert_eq!(parse_trace_line(" 4:  no reply").unwrap().addr, None);
        assert_eq!(parse_trace_line(" 1?: [LOCALHOST]                      pmtu 1500"), None);
        assert_eq!(parse_trace_line("traceroute to 1.1.1.1 (1.1.1.1), 30 hops max"), None);
        assert_eq!(parse_trace_line("     Resume: pmtu 1500 hops 9 back 9 "), None);
    }

    #[test]
    fn notes_and_reports() {
        crate::i18n::set_lang(crate::Lang::En);
        let router = Hop { ttl: 1, addr: Some(IpAddr::from([192, 168, 1, 1])), ms: Some(2.0), reached: false };
        assert_eq!(hop_note(&router), "Your router");
        let cgn = Hop { ttl: 2, addr: Some(IpAddr::from([100, 70, 0, 1])), ms: Some(9.0), reached: false };
        assert_eq!(hop_note(&cgn), "Provider network");
        let r = trace_report("x", IpAddr::from([1, 1, 1, 1]), &[router]);
        assert!(r.contains("Your router") && r.contains("wasn't reached"));
        let v6router = Hop { ttl: 1, addr: Some("fe80::1".parse().unwrap()), ms: Some(1.0), reached: false };
        assert_eq!(hop_note(&v6router), "Your router");
        let ula = Hop { ttl: 2, addr: Some("fd00::1".parse().unwrap()), ms: Some(3.0), reached: false };
        assert_eq!(hop_note(&ula), "Provider network");
        let public = Hop { ttl: 3, addr: Some("2001:db8:1234:5678:9abc:def0:1234:5678".parse().unwrap()), ms: Some(9.0), reached: false };
        assert_eq!(hop_note(&public), "");
        // Long IPv6 hops keep the columns lined up.
        let r6 = trace_report("x", "2606:4700:4700::1111".parse().unwrap(), &[v6router, public]);
        let cols: Vec<usize> = r6.lines().skip(1).take(2).map(|l| l.find(" ms").unwrap()).collect();
        assert_eq!(cols[0], cols[1], "{r6}");
        let p = ping_report("x", IpAddr::from([1, 1, 1, 1]), &[Some(10.0), None]);
        assert!(p.contains("2 sent, 1 received, 1 lost"));
    }
}
