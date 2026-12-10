//! Ethernet cable check (Networks › Ethernet, `asbrun ethernet`).
//!
//! Read-only: link state, speed, duplex, MTU and the error / drop counters
//! the OS keeps for each wired adapter. Nothing is sent and nothing changes.

use std::collections::BTreeMap;

/// Packet counters since the adapter started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counters {
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub rx_errors: u64,
    pub tx_errors: u64,
    pub rx_dropped: u64,
    pub tx_dropped: u64,
}

impl Counters {
    /// `self - earlier` (a counter reset counts as 0).
    pub fn since(&self, earlier: &Counters) -> Counters {
        let d = |a: u64, b: u64| a.saturating_sub(b);
        Counters {
            rx_packets: d(self.rx_packets, earlier.rx_packets),
            tx_packets: d(self.tx_packets, earlier.tx_packets),
            rx_errors: d(self.rx_errors, earlier.rx_errors),
            tx_errors: d(self.tx_errors, earlier.tx_errors),
            rx_dropped: d(self.rx_dropped, earlier.rx_dropped),
            tx_dropped: d(self.tx_dropped, earlier.tx_dropped),
        }
    }
}

/// One wired adapter.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Link {
    pub name: String,
    pub description: String,
    /// A cable is plugged in and the link is up.
    pub connected: bool,
    pub speed_bps: Option<u64>,
    pub full_duplex: Option<bool>,
    pub mtu: Option<u32>,
    pub counters: Counters,
    /// Times the link went down and up again (Linux only).
    pub link_changes: Option<u64>,
}

impl Link {
    /// The fastest speed the adapter supports, guessed from its name
    /// ("2.5GbE", "Gigabit", …); `None` if the name doesn't say.
    pub fn capable_bps(&self) -> Option<u64> {
        capable_from_name(&self.description)
    }
}

/// Speed class named in an adapter description.
pub fn capable_from_name(desc: &str) -> Option<u64> {
    let d = desc.to_ascii_lowercase().replace(' ', "");
    if d.contains("10gbe") || d.contains("10gigabit") || d.contains("10g") && !d.contains("10/100") && !d.contains("100g") {
        Some(10_000_000_000)
    } else if d.contains("5gbe") && !d.contains("2.5gbe") {
        Some(5_000_000_000)
    } else if d.contains("2.5g") {
        Some(2_500_000_000)
    } else if d.contains("gigabit") || d.contains("gbe") || d.contains("1000") || d.contains("gbit") {
        Some(1_000_000_000)
    } else if d.contains("fastethernet") || d.contains("10/100") {
        Some(100_000_000)
    } else {
        None
    }
}

/// Something worth telling the user, worst first.
#[derive(Debug, Clone, PartialEq)]
pub enum Finding {
    Disconnected,
    /// Running at 100 Mbit/s or less although the adapter can do more.
    Slow { speed: u64, capable: Option<u64> },
    HalfDuplex,
    /// Errors appeared while watching.
    ErrorsGrowing { rx: u64, tx: u64 },
    /// More than 0.1 % of packets had errors since start-up.
    ManyErrors { pct: f64 },
}

fn pct(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 * 100.0 / whole as f64
    }
}

/// Looks at a link and, if available, the counters of a short watch.
pub fn findings(l: &Link, watched: Option<&Counters>) -> Vec<Finding> {
    let mut out = Vec::new();
    if !l.connected {
        out.push(Finding::Disconnected);
        return out;
    }
    if let Some(s) = l.speed_bps.filter(|s| *s > 0 && *s <= 100_000_000) {
        let capable = l.capable_bps();
        if capable.is_none_or(|c| c > s) {
            out.push(Finding::Slow { speed: s, capable });
        }
    }
    if l.full_duplex == Some(false) {
        out.push(Finding::HalfDuplex);
    }
    if let Some(w) = watched {
        if w.rx_errors + w.tx_errors > 0 {
            out.push(Finding::ErrorsGrowing { rx: w.rx_errors, tx: w.tx_errors });
        }
    }
    let c = &l.counters;
    let errs = pct(c.rx_errors + c.tx_errors, c.rx_packets + c.tx_packets);
    if errs > 0.1 && !out.iter().any(|f| matches!(f, Finding::ErrorsGrowing { .. })) {
        out.push(Finding::ManyErrors { pct: errs });
    }
    out
}

/// Headline and explanation for the findings.
pub fn verdict(l: &Link, f: &[Finding], watched: bool) -> (String, String) {
    use crate::adapters::format_speed;
    let Some(first) = f.first() else {
        let duplex = match l.full_duplex {
            Some(true) => crate::ts("full duplex", "tam çift yönlü"),
            Some(false) => crate::ts("half duplex", "yarım çift yönlü"),
            None => "",
        };
        let speed = l.speed_bps.map(format_speed).unwrap_or_default();
        let parts: Vec<&str> = [speed.as_str(), duplex].into_iter().filter(|s| !s.is_empty()).collect();
        let tail = if watched {
            crate::ts("no errors while watching", "izleme sırasında hata yok")
        } else {
            crate::ts("no notable errors", "dikkat çeken hata yok")
        };
        let mut detail = format!("{}, {tail}.", parts.join(", "));
        if let (Some(c), Some(s)) = (l.capable_bps(), l.speed_bps) {
            if c > s {
                detail.push(' ');
                detail.push_str(&t!(
                    "The adapter could do {}; the other end (router or switch port) probably stops at {}, which is normal.",
                    "Bağdaştırıcı {} destekliyor; diğer uç (modem veya switch portu) büyük olasılıkla {} ile sınırlı, bu normaldir.",
                    format_speed(c),
                    format_speed(s)
                ));
            }
        }
        return (crate::ts("The cable connection looks healthy", "Kablo bağlantısı sağlıklı görünüyor").into(), detail);
    };
    match first {
        Finding::Disconnected => (
            crate::ts("No cable connection", "Kablo bağlantısı yok").into(),
            crate::ts(
                "Check that the cable is plugged in firmly at both ends and that the router port's light is on.",
                "Kablonun iki ucunun da sıkıca takılı olduğunu ve modem portunun ışığının yandığını kontrol edin.",
            )
            .into(),
        ),
        Finding::Slow { speed, capable } => (
            t!("The link runs at only {}", "Bağlantı yalnızca {} hızında çalışıyor", format_speed(*speed)),
            match capable {
                Some(c) => t!(
                    "This adapter can do {}. A worn cable, an old Cat5 cable with a broken pair, or a 100 Mbit port usually causes this. Try another cable or router port.",
                    "Bu bağdaştırıcı {} destekliyor. Bunun nedeni genellikle yıpranmış bir kablo, teli kopuk eski bir Cat5 kablo ya da 100 Mbit'lik bir porttur. Başka bir kablo veya modem portu deneyin.",
                    format_speed(*c)
                ),
                None => crate::ts(
                    "Most adapters and routers today do 1 Gbit/s. If yours do too, try another cable (Cat5e or better) or another router port.",
                    "Günümüzde çoğu bağdaştırıcı ve modem 1 Gbit/s destekler. Sizinkiler de destekliyorsa başka bir kablo (Cat5e veya üstü) ya da başka bir modem portu deneyin.",
                )
                .into(),
            },
        ),
        Finding::HalfDuplex => (
            crate::ts("The link is half duplex", "Bağlantı yarım çift yönlü").into(),
            crate::ts(
                "It can't send and receive at the same time, which slows things down. Usually a cable or port problem, or a speed setting forced on one end.",
                "Aynı anda hem gönderip hem alamaz; bu, bağlantıyı yavaşlatır. Genellikle kablo veya port sorunudur ya da bir uçta hız ayarı elle sabitlenmiştir.",
            )
            .into(),
        ),
        Finding::ErrorsGrowing { rx, tx } => (
            crate::ts("Errors are happening right now", "Şu anda hatalar oluşuyor").into(),
            t!(
                "{rx} received and {tx} sent packets had errors while watching. That usually means a damaged cable or connector: try another cable first.",
                "İzleme sırasında {rx} alınan ve {tx} gönderilen pakette hata oldu. Bu genellikle hasarlı bir kablo veya konnektör demektir: önce başka bir kablo deneyin."
            ),
        ),
        Finding::ManyErrors { pct } => (
            crate::ts("Many packets had errors", "Birçok pakette hata var").into(),
            t!(
                "{:.2}% of packets since start-up had errors. Watch for 10 seconds to see whether it's still happening.",
                "Açılıştan bu yana paketlerin %{:.2}'inde hata oldu. Hâlâ sürüp sürmediğini görmek için 10 saniye izleyin.",
                pct
            ),
        ),
    }
}

/// 9_812_345 → "9.8 M"; 1_240 → "1 240".
pub fn fmt_count(n: u64) -> String {
    if n >= 10_000_000 {
        format!("{:.0} M", n as f64 / 1e6)
    } else if n >= 1_000_000 {
        format!("{:.1} M", n as f64 / 1e6)
    } else {
        let s = n.to_string();
        let mut out = String::new();
        for (i, ch) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push(' ');
            }
            out.push(ch);
        }
        out
    }
}

/// "0.002%" style share.
pub fn fmt_pct(part: u64, whole: u64) -> String {
    let p = pct(part, whole);
    if part == 0 {
        "0%".into()
    } else if p < 0.01 {
        format!("{p:.3}%")
    } else {
        format!("{p:.2}%")
    }
}

/// Plain-text report (CLI, Activity log).
pub fn report(l: &Link, watched: Option<&Counters>) -> String {
    let f = findings(l, watched);
    let (t, d) = verdict(l, &f, watched.is_some());
    let c = &l.counters;
    let total_rx = c.rx_packets.max(1);
    let total_tx = c.tx_packets.max(1);
    let mut out = format!("{} ({})\n{t}\n{d}\n\n", l.name, l.description);
    let dash = || "—".to_string();
    let rows: Vec<(&str, String)> = vec![
        (crate::ts("Link speed", "Bağlantı hızı"), l.speed_bps.filter(|_| l.connected).map(crate::adapters::format_speed).unwrap_or_else(dash)),
        (
            crate::ts("Duplex", "Çift yönlülük"),
            match l.full_duplex {
                Some(true) => crate::ts("full", "tam").into(),
                Some(false) => crate::ts("half", "yarım").into(),
                None => dash(),
            },
        ),
        ("MTU", l.mtu.map(|m| m.to_string()).unwrap_or_else(dash)),
        (crate::ts("Received with errors", "Hatalı alınan"), format!("{} ({})", fmt_count(c.rx_errors), fmt_pct(c.rx_errors, total_rx))),
        (crate::ts("Sent with errors", "Hatalı gönderilen"), format!("{} ({})", fmt_count(c.tx_errors), fmt_pct(c.tx_errors, total_tx))),
        (crate::ts("Dropped (received)", "Düşen (alınan)"), format!("{} ({})", fmt_count(c.rx_dropped), fmt_pct(c.rx_dropped, total_rx))),
        (crate::ts("Packets received / sent", "Alınan / gönderilen paket"), format!("{} / {}", fmt_count(c.rx_packets), fmt_count(c.tx_packets))),
    ];
    let w = rows.iter().map(|(k, _)| k.chars().count()).max().unwrap_or(0);
    for (k, v) in rows {
        out.push_str(&format!("  {k:<w$}  {v}\n"));
    }
    if let Some(n) = l.link_changes {
        out.push_str(&format!("  {:<w$}  {n}\n", crate::ts("Link drops since start-up", "Açılıştan beri kopma")));
    }
    out
}

/// Reads the wired adapters (read-only).
pub fn read() -> anyhow::Result<Vec<Link>> {
    crate::platform::ethernet_links()
}

/// Sample adapter for screenshots and demos.
pub fn demo() -> Vec<Link> {
    vec![Link {
        name: "Ethernet".into(),
        description: "Realtek PCIe 2.5GbE Family Controller".into(),
        connected: true,
        speed_bps: Some(1_000_000_000),
        full_duplex: Some(true),
        mtu: Some(1500),
        counters: Counters { rx_packets: 9_812_345, tx_packets: 4_120_877, rx_errors: 0, tx_errors: 0, rx_dropped: 214, tx_dropped: 0 },
        link_changes: None,
    }]
}

// ------------------------------------------------------------------ parsers

/// JSON from the Windows Ethernet script.
pub fn parse_windows_json(json: &str) -> Vec<Link> {
    #[derive(serde::Deserialize)]
    struct Raw {
        name: String,
        desc: Option<String>,
        up: Option<bool>,
        speed: Option<i64>,
        full: Option<bool>,
        mtu: Option<i64>,
        rxp: Option<i64>,
        txp: Option<i64>,
        rxe: Option<i64>,
        txe: Option<i64>,
        rxd: Option<i64>,
        txd: Option<i64>,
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
    let u = |v: Option<i64>| v.filter(|x| *x >= 0).unwrap_or(0) as u64;
    list.into_iter()
        .map(|r| Link {
            name: r.name,
            description: r.desc.unwrap_or_default(),
            connected: r.up.unwrap_or(false),
            speed_bps: r.speed.filter(|s| *s > 0).map(|s| s as u64),
            full_duplex: r.full,
            mtu: r.mtu.filter(|m| *m > 0).map(|m| m as u32),
            counters: Counters { rx_packets: u(r.rxp), tx_packets: u(r.txp), rx_errors: u(r.rxe), tx_errors: u(r.txe), rx_dropped: u(r.rxd), tx_dropped: u(r.txd) },
            link_changes: None,
        })
        .collect()
}

/// `media:` line of macOS ifconfig: "autoselect (1000baseT <full-duplex>)" → (bps, full duplex).
pub fn parse_media(line: &str) -> (Option<u64>, Option<bool>) {
    let lower = line.to_ascii_lowercase();
    let inner = lower.split('(').nth(1).unwrap_or(&lower);
    let speed = inner
        .split("base")
        .next()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .or_else(|| {
            let s = inner.split('g').next()?.trim();
            s.parse::<f64>().ok().map(|g| (g * 1000.0) as u64)
        })
        .map(|mbps| mbps * 1_000_000);
    let duplex = if inner.contains("full-duplex") {
        Some(true)
    } else if inner.contains("half-duplex") {
        Some(false)
    } else {
        None
    };
    (speed, duplex)
}

/// `netstat -I en0 -d` (macOS) → counters, from the `<Link#…>` row.
pub fn parse_netstat_i(out: &str) -> Option<Counters> {
    let mut lines = out.lines();
    let head: Vec<&str> = lines.next()?.split_whitespace().collect();
    let col = |n: &str| head.iter().position(|h| *h == n);
    let row = lines.find(|l| l.contains("<Link#"))?;
    // The Address column may be empty on the link row: count from the right.
    let cells: Vec<&str> = row.split_whitespace().collect();
    let from_right = |n: &str| -> Option<u64> {
        let i = col(n)?;
        let idx = cells.len().checked_sub(head.len() - i)?;
        cells.get(idx)?.parse().ok()
    };
    Some(Counters {
        rx_packets: from_right("Ipkts")?,
        rx_errors: from_right("Ierrs").unwrap_or(0),
        tx_packets: from_right("Opkts")?,
        tx_errors: from_right("Oerrs").unwrap_or(0),
        rx_dropped: from_right("Drop").unwrap_or(0),
        tx_dropped: 0,
    })
}

/// Linux sysfs statistics files → counters.
pub fn counters_from_sysfs(stats: &BTreeMap<String, u64>) -> Counters {
    let g = |k: &str| stats.get(k).copied().unwrap_or(0);
    Counters {
        rx_packets: g("rx_packets"),
        tx_packets: g("tx_packets"),
        rx_errors: g("rx_errors"),
        tx_errors: g("tx_errors"),
        rx_dropped: g("rx_dropped"),
        tx_dropped: g("tx_dropped"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_from_name() {
        assert_eq!(capable_from_name("Realtek PCIe 2.5GbE Family Controller"), Some(2_500_000_000));
        assert_eq!(capable_from_name("Intel(R) Ethernet Connection (7) I219-V"), None);
        assert_eq!(capable_from_name("Realtek PCIe GbE Family Controller"), Some(1_000_000_000));
        assert_eq!(capable_from_name("Intel(R) 82574L Gigabit Network Connection"), Some(1_000_000_000));
        assert_eq!(capable_from_name("Realtek RTL8139 10/100 Fast Ethernet"), Some(100_000_000));
        assert_eq!(capable_from_name("Aquantia AQC107 10GbE"), Some(10_000_000_000));
    }

    #[test]
    fn findings_and_verdict() {
        crate::i18n::set_lang(crate::Lang::En);
        let ok = &demo()[0];
        assert!(findings(ok, None).is_empty());
        assert!(verdict(ok, &[], true).1.starts_with("1 Gbit/s, full duplex, no errors while watching. The adapter could do 2.5 Gbit/s"));
        let mut slow = ok.clone();
        slow.speed_bps = Some(100_000_000);
        assert_eq!(findings(&slow, None), vec![Finding::Slow { speed: 100_000_000, capable: Some(2_500_000_000) }]);
        let mut fast_e = slow.clone();
        fast_e.description = "10/100 Fast Ethernet".into();
        assert!(findings(&fast_e, None).is_empty(), "100 Mbit adapter at 100 is fine");
        let mut half = ok.clone();
        half.full_duplex = Some(false);
        assert_eq!(findings(&half, None), vec![Finding::HalfDuplex]);
        let watch = Counters { rx_errors: 3, ..Default::default() };
        assert_eq!(findings(ok, Some(&watch)), vec![Finding::ErrorsGrowing { rx: 3, tx: 0 }]);
        let mut bad = ok.clone();
        bad.counters.rx_errors = 50_000;
        assert!(matches!(findings(&bad, None)[0], Finding::ManyErrors { .. }));
        let mut off = ok.clone();
        off.connected = false;
        assert_eq!(findings(&off, None), vec![Finding::Disconnected]);
        assert!(report(ok, None).contains("Dropped (received)"));
    }

    #[test]
    fn formatting() {
        assert_eq!(fmt_count(9_812_345), "9.8 M");
        assert_eq!(fmt_count(1240), "1 240");
        assert_eq!(fmt_count(12), "12");
        assert_eq!(fmt_pct(214, 9_812_345), "0.002%");
        assert_eq!(fmt_pct(0, 5), "0%");
    }

    #[test]
    fn windows_json() {
        let l = parse_windows_json(r#"{"name":"Ethernet","desc":"Realtek","up":true,"speed":1000000000,"full":true,"mtu":1500,"rxp":779453,"txp":196491,"rxe":0,"txe":0,"rxd":0,"txd":0}"#);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].counters.rx_packets, 779_453);
        assert_eq!(l[0].full_duplex, Some(true));
    }

    #[test]
    fn macos_media_and_netstat() {
        assert_eq!(parse_media("\tmedia: autoselect (1000baseT <full-duplex,flow-control>)"), (Some(1_000_000_000), Some(true)));
        assert_eq!(parse_media("\tmedia: autoselect (100baseTX <half-duplex>)"), (Some(100_000_000), Some(false)));
        assert_eq!(parse_media("\tmedia: autoselect (2500Base-T <full-duplex>)"), (Some(2_500_000_000), Some(true)));
        assert_eq!(parse_media("\tmedia: autoselect (10GbaseT <full-duplex>)").0, Some(10_000_000_000));
        let ns = "Name       Mtu   Network       Address            Ipkts Ierrs     Opkts Oerrs  Coll Drop\n\
en5        1500  <Link#12>   a0:ce:c8:12:34:56  981234     2    412345     0     0   14\n\
en5        1500  192.168.1     192.168.1.31     981000     -    412000     -     -    -\n";
        let c = parse_netstat_i(ns).unwrap();
        assert_eq!((c.rx_packets, c.rx_errors, c.tx_packets, c.rx_dropped), (981_234, 2, 412_345, 14));
    }
}
