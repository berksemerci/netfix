//! Wi-Fi scanning and channel recommendation.
//!
//! Scanning is platform specific (`crate::platform::wifi_scan`); everything
//! else here — band/channel math, interference scoring and advice — is shared
//! and unit tested.
//!
//! Text parsers for platform tool output live in their own submodules so they
//! compile (and are tested) on every OS.

pub mod parse_linux;
pub mod parse_macos;

use anyhow::Result;

// ------------------------------------------------------------------ types

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Band {
    Ghz2_4,
    Ghz5,
    Ghz6,
}

impl Band {
    pub fn label(self) -> &'static str {
        match self {
            Band::Ghz2_4 => "2.4 GHz",
            Band::Ghz5 => "5 GHz",
            Band::Ghz6 => "6 GHz",
        }
    }
}

/// One access point (BSSID) seen in a scan.
#[derive(Debug, Clone, PartialEq)]
pub struct WifiNetwork {
    /// Network name; empty for hidden networks.
    pub ssid: String,
    /// Access point MAC address, when the platform reports it.
    pub bssid: Option<String>,
    /// Primary channel number.
    pub channel: u16,
    pub band: Band,
    /// Received signal strength in dBm (estimated from a percentage when the
    /// platform only reports that; see [`pct_to_dbm`]).
    pub signal_dbm: i32,
    /// Security as reported by the platform, e.g. "WPA2-Personal".
    pub security: Option<String>,
    /// True for the access point this device is currently connected to.
    pub connected: bool,
}

impl WifiNetwork {
    /// Signal quality 0–100 %.
    pub fn quality(&self) -> u8 {
        dbm_to_pct(self.signal_dbm)
    }

    /// Display name ("(hidden network)" for empty SSIDs).
    pub fn display_ssid(&self) -> String {
        if self.ssid.is_empty() {
            crate::ts("(hidden network)", "(gizli ağ)").to_string()
        } else {
            self.ssid.clone()
        }
    }
}

/// Result of a Wi-Fi scan.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WifiScan {
    /// Wireless interface used for the scan, e.g. "Wi-Fi", "en0", "wlan0".
    pub interface: Option<String>,
    pub networks: Vec<WifiNetwork>,
}

impl WifiScan {
    /// The access point this device is connected to, if any.
    pub fn connected(&self) -> Option<&WifiNetwork> {
        self.networks.iter().find(|n| n.connected)
    }

    /// Networks sorted strongest first.
    pub fn sorted_by_signal(&self) -> Vec<&WifiNetwork> {
        let mut v: Vec<&WifiNetwork> = self.networks.iter().collect();
        v.sort_by(|a, b| b.signal_dbm.cmp(&a.signal_dbm).then_with(|| a.ssid.cmp(&b.ssid)));
        v
    }
}

/// Scans for nearby Wi-Fi networks.
///
/// `Ok(None)` means this device has no Wi-Fi adapter (or the Wi-Fi service is
/// missing), so the feature should be shown as unavailable. A present but
/// switched-off radio, or an OS privacy block (Windows Location), is an `Err`
/// with an actionable, localized message.
pub fn scan() -> Result<Option<WifiScan>> {
    crate::platform::wifi_scan()
}

// ---------------------------------------------------------- unit helpers

/// Converts a signal percentage (0–100) to approximate dBm, the same mapping
/// Windows and NetworkManager use: 0 % ≈ -100 dBm, 100 % ≈ -50 dBm.
pub fn pct_to_dbm(pct: u8) -> i32 {
    i32::from(pct.min(100)) / 2 - 100
}

/// Converts dBm to a 0–100 % quality value (inverse of [`pct_to_dbm`]).
pub fn dbm_to_pct(dbm: i32) -> u8 {
    ((dbm + 100) * 2).clamp(0, 100) as u8
}

/// Band for a centre frequency in MHz.
pub fn band_from_freq_mhz(mhz: u32) -> Option<Band> {
    match mhz {
        2400..=2500 => Some(Band::Ghz2_4),
        4900..=5899 => Some(Band::Ghz5),
        5925..=7125 => Some(Band::Ghz6),
        _ => None,
    }
}

/// Channel number for a centre frequency in MHz.
pub fn channel_from_freq_mhz(mhz: u32) -> Option<u16> {
    let ch = match mhz {
        2484 => 14,
        2412..=2472 => (mhz - 2407) / 5,
        5000..=5899 => (mhz - 5000) / 5,
        5955..=7115 => (mhz - 5950) / 5,
        _ => return None,
    };
    u16::try_from(ch).ok()
}

/// Band for a channel number when no frequency is available. Channels 1–14
/// are taken as 2.4 GHz, everything else as 5 GHz (6 GHz needs a frequency).
pub fn band_from_channel(channel: u16) -> Band {
    if (1..=14).contains(&channel) {
        Band::Ghz2_4
    } else {
        Band::Ghz5
    }
}

// --------------------------------------------------------- recommendation

/// How busy a channel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Load {
    Clear,
    Light,
    Busy,
    Congested,
}

impl Load {
    fn from_score(score: f32) -> Load {
        if score < 0.05 {
            Load::Clear
        } else if score < 0.5 {
            Load::Light
        } else if score < 2.0 {
            Load::Busy
        } else {
            Load::Congested
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Load::Clear => crate::ts("Clear", "Boş"),
            Load::Light => crate::ts("Light", "Az yoğun"),
            Load::Busy => crate::ts("Busy", "Yoğun"),
            Load::Congested => crate::ts("Congested", "Çok yoğun"),
        }
    }
}

/// Interference estimate for one channel.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelScore {
    pub channel: u16,
    pub band: Band,
    /// Other networks on exactly this channel.
    pub same_channel: usize,
    /// Other networks that overlap this channel (including same channel).
    pub overlapping: usize,
    /// Weighted interference: roughly "number of -60 dBm networks" on top of
    /// this channel. Lower is better.
    pub score: f32,
    pub load: Load,
    /// 5 GHz DFS channel (radar detection; some devices avoid them).
    pub dfs: bool,
}

/// Channel advice derived from a scan.
#[derive(Debug, Clone, PartialEq)]
pub struct Recommendation {
    /// The connected network's channel score, if connected over Wi-Fi.
    pub current: Option<ChannelScore>,
    /// Best non-overlapping 2.4 GHz channel (1, 6 or 11).
    pub best_2_4: Option<ChannelScore>,
    /// Best 5 GHz channel (non-DFS preferred).
    pub best_5: Option<ChannelScore>,
    /// Scores for every 2.4 GHz channel 1–13 (for charts).
    pub channels_2_4: Vec<ChannelScore>,
    /// Scores for the common 5 GHz channels (for charts).
    pub channels_5: Vec<ChannelScore>,
    /// Should the user switch channel?
    pub should_switch: bool,
    /// Human-readable advice, most important first (current language).
    pub advice: Vec<String>,
}

/// The three non-overlapping 2.4 GHz channels.
pub const CHANNELS_2_4_RECOMMENDED: [u16; 3] = [1, 6, 11];
/// Non-DFS 5 GHz channels (UNII-1 and UNII-3).
pub const CHANNELS_5_NON_DFS: [u16; 9] = [36, 40, 44, 48, 149, 153, 157, 161, 165];
/// DFS 5 GHz channels (UNII-2 and UNII-2e).
pub const CHANNELS_5_DFS: [u16; 16] = [52, 56, 60, 64, 100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 140, 144];

/// Weight of one interfering network by its signal: 1.0 at -60 dBm, 10× per
/// 10 dB, capped so one very close network can't dominate everything.
fn signal_weight(dbm: i32) -> f32 {
    10f32.powf((dbm as f32 + 60.0) / 10.0).min(10.0)
}

/// How much a network on channel `other` interferes with channel `ch`.
fn overlap(band: Band, ch: u16, other: u16) -> f32 {
    match band {
        // 20 MHz channels 5 MHz apart: they overlap up to 4 channels away.
        Band::Ghz2_4 => (1.0 - f32::from(ch.abs_diff(other)) / 5.0).max(0.0),
        // Non-overlapping 20 MHz channels, but neighbours often use 40/80 MHz
        // wide channels inside the same 80 MHz block.
        Band::Ghz5 | Band::Ghz6 => {
            if ch == other {
                1.0
            } else if block_80(ch).is_some() && block_80(ch) == block_80(other) {
                0.3
            } else {
                0.0
            }
        }
    }
}

/// 80 MHz block index for 5 GHz channels.
fn block_80(ch: u16) -> Option<u16> {
    match ch {
        36..=48 => Some(0),
        52..=64 => Some(1),
        100..=112 => Some(2),
        116..=128 => Some(3),
        132..=144 => Some(4),
        149..=161 => Some(5),
        _ => None,
    }
}

fn score_channel(others: &[&WifiNetwork], band: Band, ch: u16) -> ChannelScore {
    let mut score = 0.0;
    let mut same = 0;
    let mut overlapping = 0;
    for n in others.iter().filter(|n| n.band == band) {
        let o = overlap(band, ch, n.channel);
        if o > 0.0 {
            overlapping += 1;
            score += o * signal_weight(n.signal_dbm);
        }
        if n.channel == ch {
            same += 1;
        }
    }
    let dfs = band == Band::Ghz5 && CHANNELS_5_DFS.contains(&ch);
    ChannelScore { channel: ch, band, same_channel: same, overlapping, score, load: Load::from_score(score), dfs }
}

/// Picks the best of `candidates`: lowest score, then fewest overlapping
/// networks, then non-DFS, then lowest channel.
fn best_of(scores: &[ChannelScore], candidates: &[u16]) -> Option<ChannelScore> {
    scores
        .iter()
        .filter(|s| candidates.contains(&s.channel))
        .min_by(|a, b| {
            // Scores within 5 % count as equal so ties fall through.
            let (x, y) = (a.score, b.score);
            let cmp = if (x - y).abs() <= 0.05 * x.max(y).max(0.01) {
                std::cmp::Ordering::Equal
            } else {
                x.total_cmp(&y)
            };
            cmp.then(a.overlapping.cmp(&b.overlapping))
                .then(a.dfs.cmp(&b.dfs))
                .then(a.channel.cmp(&b.channel))
        })
        .cloned()
}

/// Scores channels and builds advice for the scan.
///
/// Access points broadcasting the connected network's SSID are treated as the
/// user's own (router, mesh nodes) and don't count as interference.
pub fn recommend(scan: &WifiScan) -> Recommendation {
    let connected = scan.connected();
    let own_ssid = connected.map(|c| c.ssid.as_str()).filter(|s| !s.is_empty());
    let others: Vec<&WifiNetwork> = scan
        .networks
        .iter()
        .filter(|n| !n.connected && own_ssid.is_none_or(|own| n.ssid != own))
        .collect();

    let channels_2_4: Vec<ChannelScore> = (1..=13).map(|ch| score_channel(&others, Band::Ghz2_4, ch)).collect();
    let channels_5: Vec<ChannelScore> = CHANNELS_5_NON_DFS
        .iter()
        .chain(CHANNELS_5_DFS.iter())
        .map(|&ch| score_channel(&others, Band::Ghz5, ch))
        .collect();
    let mut channels_5 = channels_5;
    channels_5.sort_by_key(|s| s.channel);

    let best_2_4 = best_of(&channels_2_4, &CHANNELS_2_4_RECOMMENDED);
    // Channels 149–165 (UNII-3) are restricted or not allowed in some regions
    // (e.g. Türkiye and much of Europe). Only suggest them when networks
    // around us already use them, which means the region allows them.
    let unii3_in_use = scan.networks.iter().any(|n| n.band == Band::Ghz5 && (149..=165).contains(&n.channel));
    let non_dfs: Vec<u16> = CHANNELS_5_NON_DFS.iter().copied().filter(|&c| c < 149 || unii3_in_use).collect();
    // Prefer non-DFS: only pick DFS when it is clearly better.
    let best_5_non_dfs = best_of(&channels_5, &non_dfs);
    let best_5_dfs = best_of(&channels_5, &CHANNELS_5_DFS);
    let best_5 = match (best_5_non_dfs, best_5_dfs) {
        (Some(n), Some(d)) if d.score + 0.5 < n.score && n.load >= Load::Busy => Some(d),
        (n, d) => n.or(d),
    };

    let current = connected.map(|c| match c.band {
        Band::Ghz6 => score_channel(&others, Band::Ghz6, c.channel),
        b => {
            let list = if b == Band::Ghz2_4 { &channels_2_4 } else { &channels_5 };
            list.iter()
                .find(|s| s.channel == c.channel)
                .cloned()
                .unwrap_or_else(|| score_channel(&others, b, c.channel))
        }
    });

    let best_same_band = current.as_ref().and_then(|c| match c.band {
        Band::Ghz2_4 => best_2_4.clone(),
        Band::Ghz5 => best_5.clone(),
        Band::Ghz6 => None,
    });

    // Switch when a clearly better channel exists in the same band.
    let should_switch = match (&current, &best_same_band) {
        (Some(c), Some(b)) => b.channel != c.channel && c.load >= Load::Busy && b.score < c.score * 0.6,
        _ => false,
    };

    let mut advice = Vec::new();
    match (&current, connected) {
        (Some(c), Some(net)) => {
            let name = net.display_ssid();
            let ch = c.channel;
            let band = c.band.label();
            let load = c.load.label();
            let n = c.overlapping;
            advice.push(t!(
                "\"{name}\" is on channel {ch} ({band}): {load}, {n} other network(s) overlap it.",
                "\"{name}\" {ch}. kanalda ({band}): {load}, {n} başka ağ bu kanalla çakışıyor."
            ));
            if should_switch {
                if let Some(b) = &best_same_band {
                    let bch = b.channel;
                    let bload = b.load.label();
                    let bn = b.overlapping;
                    advice.push(t!(
                        "Switch your router to channel {bch} ({bload}, {bn} overlapping network(s)) for a stronger, more stable connection.",
                        "Daha güçlü ve kararlı bağlantı için modeminizi {bch}. kanala alın ({bload}, {bn} çakışan ağ)."
                    ));
                }
            } else {
                advice.push(
                    crate::ts(
                        "Your current channel is already a good choice; no change needed.",
                        "Mevcut kanalınız zaten iyi bir seçim; değiştirmenize gerek yok.",
                    )
                    .to_string(),
                );
            }
            if c.band == Band::Ghz2_4 && !CHANNELS_2_4_RECOMMENDED.contains(&ch) {
                advice.push(t!(
                    "Channel {ch} overlaps neighbours on both sides; on 2.4 GHz use only 1, 6 or 11.",
                    "{ch}. kanal iki yandaki komşu kanallarla çakışır; 2.4 GHz'de yalnızca 1, 6 veya 11'i kullanın."
                ));
            }
            if c.band == Band::Ghz2_4 {
                if let Some(b5) = &best_5 {
                    let b5ch = b5.channel;
                    advice.push(t!(
                        "If your router and device support 5 GHz, use it (e.g. channel {b5ch}): it is less crowded and faster, with a shorter range.",
                        "Modeminiz ve cihazınız 5 GHz destekliyorsa onu kullanın (ör. {b5ch}. kanal): daha az kalabalık ve daha hızlıdır, menzili daha kısadır."
                    ));
                }
            }
            if c.band == Band::Ghz5 && c.dfs {
                advice.push(
                    crate::ts(
                        "This is a DFS channel: the router may briefly switch channels when it detects radar.",
                        "Bu bir DFS kanalı: modem radar algıladığında kısa süreliğine kanal değiştirebilir.",
                    )
                    .to_string(),
                );
            }
        }
        _ => {
            if let Some(b) = &best_2_4 {
                let bch = b.channel;
                advice.push(t!(
                    "Not connected over Wi-Fi. Best 2.4 GHz channel here: {bch}.",
                    "Wi-Fi ile bağlı değilsiniz. Buradaki en iyi 2.4 GHz kanalı: {bch}."
                ));
            }
            if let Some(b) = &best_5 {
                let bch = b.channel;
                advice.push(t!("Best 5 GHz channel here: {bch}.", "Buradaki en iyi 5 GHz kanalı: {bch}."));
            }
        }
    }

    Recommendation { current, best_2_4, best_5, channels_2_4, channels_5, should_switch, advice }
}

/// Plain-text report of a scan and its recommendation (CLI and activity log).
pub fn report(scan: &WifiScan, rec: &Recommendation) -> String {
    let mut out = String::new();
    let iface = scan.interface.clone().unwrap_or_else(|| "?".into());
    let count = scan.networks.len();
    out.push_str(&t!(
        "=== Wi-Fi networks ({count}, interface: {iface}) ===\n",
        "=== Wi-Fi ağları ({count}, arayüz: {iface}) ===\n"
    ));
    let (h_ssid, h_sig, h_ch, h_band, h_sec) = if crate::i18n::is_tr() {
        ("Ağ adı", "Sinyal", "Kanal", "Bant", "Güvenlik")
    } else {
        ("SSID", "Signal", "Ch", "Band", "Security")
    };
    out.push_str(&format!("  {h_ssid:<28} {h_sig:>12} {h_ch:>5} {h_band:>8}  {h_sec}\n"));
    for n in scan.sorted_by_signal() {
        let mark = if n.connected { "*" } else { " " };
        let mut name = n.display_ssid();
        if name.chars().count() > 27 {
            name = name.chars().take(26).collect::<String>() + "…";
        }
        let sig = format!("{} dBm {:>3}%", n.signal_dbm, n.quality());
        out.push_str(&format!(
            "{mark} {name:<28} {sig:>12} {:>5} {:>8}  {}\n",
            n.channel,
            n.band.label(),
            n.security.as_deref().unwrap_or("-")
        ));
    }
    out.push_str(&t!("\n=== Channel advice ===\n", "\n=== Kanal önerisi ===\n"));
    for a in &rec.advice {
        out.push_str(&format!("• {a}\n"));
    }
    if let Some(b) = &rec.best_2_4 {
        out.push_str(&t!(
            "Best 2.4 GHz channel: {} ({})\n",
            "En iyi 2.4 GHz kanalı: {} ({})\n",
            b.channel,
            b.load.label()
        ));
    }
    if let Some(b) = &rec.best_5 {
        out.push_str(&t!(
            "Best 5 GHz channel: {} ({})\n",
            "En iyi 5 GHz kanalı: {} ({})\n",
            b.channel,
            b.load.label()
        ));
    }
    out.trim_end().to_string()
}

/// Realistic sample data for UI development (`ASBRUN_DEV_WIFI_DEMO=1` in
/// debug builds) and tests.
pub fn demo_scan() -> WifiScan {
    let n = |ssid: &str, ch: u16, band: Band, dbm: i32, connected: bool| WifiNetwork {
        ssid: ssid.into(),
        bssid: None,
        channel: ch,
        band,
        signal_dbm: dbm,
        security: Some("WPA2-Personal".into()),
        connected,
    };
    WifiScan {
        interface: Some("Wi-Fi".into()),
        networks: vec![
            n("HomeNet", 6, Band::Ghz2_4, -48, true),
            n("HomeNet", 44, Band::Ghz5, -55, false),
            n("Superonline_A3F2", 6, Band::Ghz2_4, -58, false),
            n("TurkTelekom_T7C1", 7, Band::Ghz2_4, -63, false),
            n("Vodafone-2G", 5, Band::Ghz2_4, -67, false),
            n("ZyXEL_KT", 1, Band::Ghz2_4, -74, false),
            n("DIRECT-HP-Printer", 6, Band::Ghz2_4, -70, false),
            n("", 3, Band::Ghz2_4, -80, false),
            n("FiberHome_5G", 36, Band::Ghz5, -71, false),
            n("Office-Guest", 11, Band::Ghz2_4, -86, false),
            n("Kat3", 149, Band::Ghz5, -82, false),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net(ssid: &str, ch: u16, dbm: i32, connected: bool) -> WifiNetwork {
        WifiNetwork {
            ssid: ssid.into(),
            bssid: None,
            channel: ch,
            band: band_from_channel(ch),
            signal_dbm: dbm,
            security: None,
            connected,
        }
    }

    #[test]
    fn conversions() {
        assert_eq!(pct_to_dbm(100), -50);
        assert_eq!(pct_to_dbm(0), -100);
        assert_eq!(dbm_to_pct(-50), 100);
        assert_eq!(dbm_to_pct(-75), 50);
        assert_eq!(dbm_to_pct(-30), 100);
        assert_eq!(channel_from_freq_mhz(2412), Some(1));
        assert_eq!(channel_from_freq_mhz(2437), Some(6));
        assert_eq!(channel_from_freq_mhz(2484), Some(14));
        assert_eq!(channel_from_freq_mhz(5180), Some(36));
        assert_eq!(channel_from_freq_mhz(5745), Some(149));
        assert_eq!(channel_from_freq_mhz(5955), Some(1));
        assert_eq!(band_from_freq_mhz(5955), Some(Band::Ghz6));
        assert_eq!(band_from_freq_mhz(2437), Some(Band::Ghz2_4));
    }

    #[test]
    fn crowded_channel_recommends_switch() {
        let scan = WifiScan {
            interface: None,
            networks: vec![
                net("Mine", 6, -45, true),
                net("A", 6, -55, false),
                net("B", 6, -60, false),
                net("C", 7, -62, false),
                net("D", 1, -85, false),
            ],
        };
        let rec = recommend(&scan);
        let cur = rec.current.as_ref().unwrap();
        assert_eq!(cur.channel, 6);
        assert!(cur.load >= Load::Busy);
        // Channel 1 only sees D at -85 dBm (≈0.003); 11 still catches C's
        // edge from channel 7 (≈0.13); 6 is congested.
        assert_eq!(rec.best_2_4.as_ref().unwrap().channel, 1);
        assert!(rec.should_switch);
    }

    #[test]
    fn own_access_points_are_not_interference() {
        let scan = WifiScan {
            interface: None,
            networks: vec![net("Mine", 1, -40, true), net("Mine", 1, -50, false), net("Other", 11, -60, false)],
        };
        let rec = recommend(&scan);
        assert_eq!(rec.current.as_ref().unwrap().overlapping, 0);
        assert_eq!(rec.best_2_4.as_ref().unwrap().channel, 1);
        assert!(!rec.should_switch);
    }

    #[test]
    fn five_ghz_prefers_non_dfs() {
        let scan = WifiScan { interface: None, networks: vec![net("X", 36, -60, false)] };
        let rec = recommend(&scan);
        let b = rec.best_5.unwrap();
        assert!(!b.dfs);
        assert_ne!(b.channel, 36);
    }

    #[test]
    fn unii3_only_when_seen_nearby() {
        // Busy UNII-1, nothing on 149–165 nearby: don't suggest 149–165.
        let busy = vec![net("A", 36, -50, false), net("B", 40, -50, false), net("C", 44, -50, false), net("D", 48, -50, false)];
        let rec = recommend(&WifiScan { interface: None, networks: busy.clone() });
        let ch = rec.best_5.unwrap().channel;
        assert!(!(149..=165).contains(&ch), "suggested restricted channel {ch}");

        // A neighbour on 149 shows the region allows UNII-3.
        let mut with_unii3 = busy;
        with_unii3.push(net("E", 149, -85, false));
        let rec = recommend(&WifiScan { interface: None, networks: with_unii3 });
        assert!((149..=165).contains(&rec.best_5.unwrap().channel));
    }

    #[test]
    fn demo_data_produces_advice() {
        let scan = demo_scan();
        let rec = recommend(&scan);
        assert!(rec.should_switch);
        assert!(!rec.advice.is_empty());
        assert!(report(&scan, &rec).contains("HomeNet"));
    }
}
