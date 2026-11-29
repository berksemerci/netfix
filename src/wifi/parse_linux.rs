//! Parsers for Linux Wi-Fi tool output (nmcli / iw). Pure functions so they
//! compile and are tested on every OS.

use super::{band_from_channel, band_from_freq_mhz, channel_from_freq_mhz, pct_to_dbm, WifiNetwork};

/// Splits one line of `nmcli -t` output on unescaped ':' and unescapes `\:` / `\\`.
pub fn split_nmcli_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    fields.last_mut().unwrap().push(n);
                }
            }
            ':' => fields.push(String::new()),
            _ => fields.last_mut().unwrap().push(c),
        }
    }
    fields
}

/// Leading number of a string such as "2437 MHz", "2437.0" or "-45.00 dBm".
fn leading_f64(s: &str) -> Option<f64> {
    let s = s.trim();
    let end = s
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && (c == '-' || c == '+'))))
        .map_or(s.len(), |(i, _)| i);
    s[..end].parse().ok()
}

/// Channel and band from a frequency (preferred) or a reported channel number.
fn channel_and_band(freq_mhz: Option<u32>, channel: Option<u16>) -> Option<(u16, super::Band)> {
    if let Some(f) = freq_mhz {
        if let (Some(band), Some(ch)) = (band_from_freq_mhz(f), channel_from_freq_mhz(f)) {
            return Some((ch, band));
        }
        if let (Some(band), Some(ch)) = (band_from_freq_mhz(f), channel) {
            return Some((ch, band));
        }
    }
    channel.filter(|&c| c > 0).map(|c| (c, band_from_channel(c)))
}

/// Parses `nmcli -t -f IN-USE,SSID,BSSID,CHAN,FREQ,SIGNAL,SECURITY device wifi list`.
pub fn parse_nmcli_wifi_list(out: &str) -> Vec<WifiNetwork> {
    out.lines()
        .filter_map(|line| {
            let f = split_nmcli_terse(line);
            if f.len() < 7 {
                return None;
            }
            let in_use = f[0].trim() == "*";
            let ssid = if f[1] == "--" { String::new() } else { f[1].clone() };
            let bssid = Some(f[2].trim().to_string()).filter(|b| !b.is_empty() && b != "--");
            let chan: Option<u16> = f[3].trim().parse().ok();
            let freq = leading_f64(&f[4]).map(|v| v.round() as u32);
            let (channel, band) = channel_and_band(freq, chan)?;
            let pct = f[5].trim().parse::<u8>().unwrap_or(0);
            let sec = f[6].trim();
            let security = if sec.is_empty() || sec == "--" { "Open".to_string() } else { sec.to_string() };
            Some(WifiNetwork {
                ssid,
                bssid,
                channel,
                band,
                signal_dbm: pct_to_dbm(pct),
                security: Some(security),
                connected: in_use,
            })
        })
        .collect()
}

/// A device row from `nmcli -t -f DEVICE,TYPE,STATE device`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NmDevice {
    pub device: String,
    pub state: String,
}

impl NmDevice {
    pub fn is_connected(&self) -> bool {
        self.state.starts_with("connected")
    }

    /// NetworkManager can scan with this device.
    pub fn is_usable(&self) -> bool {
        !matches!(self.state.as_str(), "unmanaged" | "unavailable")
    }
}

/// Wi-Fi devices (type `wifi`, not `wifi-p2p`) from `nmcli -t -f DEVICE,TYPE,STATE device`.
pub fn parse_nmcli_wifi_devices(out: &str) -> Vec<NmDevice> {
    out.lines()
        .filter_map(|line| {
            let f = split_nmcli_terse(line);
            if f.len() < 3 || f[1].trim() != "wifi" || f[0].trim().is_empty() {
                return None;
            }
            Some(NmDevice { device: f[0].trim().to_string(), state: f[2].trim().to_string() })
        })
        .collect()
}

/// Best device to scan with: connected first, then any usable one.
pub fn pick_nmcli_device(devs: &[NmDevice]) -> Option<&NmDevice> {
    devs.iter().find(|d| d.is_connected()).or_else(|| devs.iter().find(|d| d.is_usable()))
}

/// Interface names from `iw dev` ("Interface wlan0" lines), managed ones first.
pub fn parse_iw_dev(out: &str) -> Vec<String> {
    let mut ifaces: Vec<(String, bool)> = Vec::new();
    for line in out.lines() {
        let t = line.trim();
        if let Some(name) = t.strip_prefix("Interface ") {
            let name = name.trim();
            if !name.is_empty() {
                ifaces.push((name.to_string(), false));
            }
        } else if let Some(ty) = t.strip_prefix("type ") {
            if let Some(last) = ifaces.last_mut() {
                last.1 = ty.trim() == "managed";
            }
        }
    }
    let mut v: Vec<&(String, bool)> = ifaces.iter().collect();
    v.sort_by_key(|(_, managed)| !managed);
    v.into_iter().map(|(n, _)| n.clone()).collect()
}

/// Decodes iw's `\xNN` escapes in SSIDs (non-printable / non-ASCII bytes).
fn unescape_iw(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1] == b'x' {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 2..i + 4]).unwrap_or(""), 16) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Default)]
struct IwBss {
    bssid: String,
    connected: bool,
    freq: Option<u32>,
    signal: Option<f64>,
    ssid: String,
    channel: Option<u16>,
    rsn: bool,
    wpa: bool,
    sae: bool,
    psk: bool,
    privacy: bool,
}

impl IwBss {
    fn finish(self) -> Option<WifiNetwork> {
        let (channel, band) = channel_and_band(self.freq, self.channel)?;
        let security = if self.rsn {
            match (self.sae, self.psk) {
                (true, true) => "WPA2/WPA3",
                (true, false) => "WPA3",
                _ => "WPA2",
            }
        } else if self.wpa {
            "WPA"
        } else if self.privacy {
            "WEP"
        } else {
            "Open"
        };
        Some(WifiNetwork {
            ssid: self.ssid,
            bssid: Some(self.bssid).filter(|b| !b.is_empty()),
            channel,
            band,
            signal_dbm: self.signal.map_or(-100, |s| s.round() as i32),
            security: Some(security.to_string()),
            connected: self.connected,
        })
    }
}

/// Parses `iw dev <if> scan` output.
pub fn parse_iw_scan(out: &str) -> Vec<WifiNetwork> {
    let mut nets = Vec::new();
    let mut cur: Option<IwBss> = None;
    // Information element the current indented lines belong to ("RSN", "WPA", ...).
    let mut section = String::new();

    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("BSS ") {
            if let Some(b) = cur.take().and_then(IwBss::finish) {
                nets.push(b);
            }
            let bssid: String = rest.chars().take_while(|c| c.is_ascii_hexdigit() || *c == ':').collect();
            cur = Some(IwBss { bssid, connected: rest.contains("-- associated"), ..Default::default() });
            section.clear();
            continue;
        }
        let Some(b) = cur.as_mut() else { continue };
        let t = line.trim();
        if !t.starts_with('*') {
            section = t.split(':').next().unwrap_or("").trim().to_string();
        }
        // Element headers may carry their first item on the same line:
        // "RSN:\t * Version: 1".
        let item = t.trim_start_matches(|c: char| c == '*' || c.is_whitespace());
        if let Some(v) = t.strip_prefix("freq:") {
            b.freq = leading_f64(v).map(|f| f.round() as u32);
        } else if let Some(v) = t.strip_prefix("signal:") {
            b.signal = leading_f64(v);
        } else if let Some(v) = line.trim_start().strip_prefix("SSID:") {
            // Keep spaces inside the name; drop only the separator space.
            b.ssid = unescape_iw(v.strip_prefix(' ').unwrap_or(v).trim_end_matches(['\r', '\n']));
        } else if let Some(v) = t.strip_prefix("DS Parameter set: channel") {
            b.channel = v.trim().parse().ok().or(b.channel);
        } else if let Some(v) = item.strip_prefix("primary channel:") {
            if b.channel.is_none() {
                b.channel = v.trim().parse().ok();
            }
        } else if t.starts_with("capability:") {
            b.privacy = t.split_whitespace().any(|w| w == "Privacy");
        }

        match section.as_str() {
            "RSN" => b.rsn = true,
            "WPA" => b.wpa = true,
            _ => {}
        }
        if section == "RSN" {
            if let Some(i) = t.find("Authentication suites:") {
                let suites = &t[i + "Authentication suites:".len()..];
                for s in suites.split_whitespace() {
                    match s {
                        "SAE" | "FT/SAE" | "SAE-EXT-KEY" => b.sae = true,
                        "PSK" | "FT/PSK" | "PSK/SHA-256" => b.psk = true,
                        _ => {}
                    }
                }
            }
        }
    }
    if let Some(b) = cur.take().and_then(IwBss::finish) {
        nets.push(b);
    }
    nets
}

/// True when `nmcli radio wifi` says the radio is off.
pub fn nmcli_radio_disabled(out: &str) -> bool {
    out.trim().eq_ignore_ascii_case("disabled")
}

#[cfg(test)]
mod tests {
    use super::super::Band;
    use super::*;

    const NMCLI: &str = r#"*:HomeNet:AA\:BB\:CC\:DD\:EE\:01:6:2437 MHz:82:WPA2
 :HomeNet:AA\:BB\:CC\:DD\:EE\:02:44:5220 MHz:64:WPA2
 ::AA\:BB\:CC\:DD\:EE\:03:11:2462 MHz:30:WPA2
 :Cafe\:Guest:11\:22\:33\:44\:55\:66:1:2412 MHz:45:
 :Back\\slash:11\:22\:33\:44\:55\:67:149:5745 MHz:20:--
 :SixGig:11\:22\:33\:44\:55\:68:5:5975 MHz:58:WPA3
 :Mixed:11\:22\:33\:44\:55\:69:6:2437 MHz:100:WPA1 WPA2
"#;

    #[test]
    fn nmcli_list() {
        let n = parse_nmcli_wifi_list(NMCLI);
        assert_eq!(n.len(), 7);

        assert!(n[0].connected);
        assert_eq!(n[0].ssid, "HomeNet");
        assert_eq!(n[0].bssid.as_deref(), Some("AA:BB:CC:DD:EE:01"));
        assert_eq!((n[0].channel, n[0].band), (6, Band::Ghz2_4));
        assert_eq!(n[0].signal_dbm, pct_to_dbm(82));
        assert_eq!(n[0].security.as_deref(), Some("WPA2"));

        assert!(!n[1].connected);
        assert_eq!((n[1].channel, n[1].band), (44, Band::Ghz5));

        assert_eq!(n[2].ssid, "", "hidden network");
        assert_eq!(n[3].ssid, "Cafe:Guest");
        assert_eq!(n[3].security.as_deref(), Some("Open"));
        assert_eq!(n[4].ssid, "Back\\slash");
        assert_eq!(n[4].security.as_deref(), Some("Open"));
        assert_eq!((n[4].channel, n[4].band), (149, Band::Ghz5));

        // 6 GHz channel 5 must not be mistaken for 2.4 GHz channel 5.
        assert_eq!((n[5].channel, n[5].band), (5, Band::Ghz6));
        assert_eq!(n[6].security.as_deref(), Some("WPA1 WPA2"));
        assert_eq!(n[6].signal_dbm, -50);
    }

    #[test]
    fn nmcli_devices() {
        let out = "enp3s0:ethernet:connected\np2p-dev-wlp2s0:wifi-p2p:disconnected\nwlp2s0:wifi:disconnected\nwlan1:wifi:connected\nlo:loopback:connected (externally)\n";
        let d = parse_nmcli_wifi_devices(out);
        assert_eq!(d.len(), 2);
        assert_eq!(pick_nmcli_device(&d).unwrap().device, "wlan1");

        let d = parse_nmcli_wifi_devices("wlan0:wifi:unavailable\nwlan1:wifi:disconnected\n");
        assert_eq!(pick_nmcli_device(&d).unwrap().device, "wlan1");
        let d = parse_nmcli_wifi_devices("wlan0:wifi:unmanaged\n");
        assert!(pick_nmcli_device(&d).is_none());
        assert!(parse_nmcli_wifi_devices("eth0:ethernet:connected").is_empty());

        assert!(nmcli_radio_disabled("disabled\n"));
        assert!(!nmcli_radio_disabled("enabled"));
    }

    #[test]
    fn iw_dev() {
        let out = "phy#0\n\tUnnamed/non-netdev interface\n\t\twdev 0x2\n\t\ttype P2P-device\n\tInterface wlp0s20f3\n\t\tifindex 3\n\t\twdev 0x1\n\t\taddr 12:34:56:78:9a:bc\n\t\tssid HomeNet\n\t\ttype managed\n\t\tchannel 6 (2437 MHz), width: 20 MHz, center1: 2437 MHz\n";
        assert_eq!(parse_iw_dev(out), vec!["wlp0s20f3".to_string()]);
        let out = "phy#1\n\tInterface mon0\n\t\ttype monitor\nphy#0\n\tInterface wlan0\n\t\ttype managed\n";
        assert_eq!(parse_iw_dev(out), vec!["wlan0".to_string(), "mon0".to_string()]);
        assert!(parse_iw_dev("").is_empty());
    }

    const IW_SCAN: &str = "BSS aa:bb:cc:dd:ee:01(on wlan0) -- associated
\tlast seen: 1234.567s [boottime]
\tTSF: 123456789 usec (0d, 00:02:03)
\tfreq: 2437
\tbeacon interval: 100 TUs
\tcapability: ESS Privacy ShortSlotTime (0x0411)
\tsignal: -45.00 dBm
\tlast seen: 120 ms ago
\tInformation elements from Probe Response frame:
\tSSID: Home Net
\tSupported rates: 1.0* 2.0* 5.5* 11.0* 6.0 9.0 12.0 18.0
\tDS Parameter set: channel 6
\tRSN:\t * Version: 1
\t\t * Group cipher: CCMP
\t\t * Pairwise ciphers: CCMP
\t\t * Authentication suites: PSK
\t\t * Capabilities: 1-PTKSA-RC 1-GTKSA-RC (0x0000)
\tHT capabilities:
\t\tCapabilities: 0x1ad
BSS aa:bb:cc:dd:ee:02(on wlan0)
\tfreq: 5180.0
\tcapability: ESS Privacy SpectrumMgmt (0x0111)
\tsignal: -67.50 dBm
\tSSID:
\tRSN:\t * Version: 1
\t\t * Authentication suites: PSK SAE
\tHT operation:
\t\t * primary channel: 36
BSS aa:bb:cc:dd:ee:03(on wlan0)
\tfreq: 6115
\tsignal: -71.00 dBm
\tSSID: Caf\\xc3\\xa9
\tRSN:\t * Version: 1
\t\t * Authentication suites: SAE
BSS aa:bb:cc:dd:ee:04(on wlan0)
\tfreq: 2412
\tcapability: ESS ShortSlotTime (0x0401)
\tsignal: -80.00 dBm
\tDS Parameter set: channel 1
BSS aa:bb:cc:dd:ee:05(on wlan0)
\tfreq: 2462
\tcapability: ESS Privacy (0x0011)
\tsignal: -60.00 dBm
\tSSID: OldRouter
\tWPA:\t * Version: 1
\t\t * Authentication suites: PSK
";

    #[test]
    fn iw_scan() {
        let n = parse_iw_scan(IW_SCAN);
        assert_eq!(n.len(), 5);

        assert!(n[0].connected);
        assert_eq!(n[0].bssid.as_deref(), Some("aa:bb:cc:dd:ee:01"));
        assert_eq!(n[0].ssid, "Home Net");
        assert_eq!((n[0].channel, n[0].band), (6, Band::Ghz2_4));
        assert_eq!(n[0].signal_dbm, -45);
        assert_eq!(n[0].security.as_deref(), Some("WPA2"));

        assert!(!n[1].connected);
        assert_eq!(n[1].ssid, "");
        assert_eq!((n[1].channel, n[1].band), (36, Band::Ghz5));
        assert_eq!(n[1].signal_dbm, -68);
        assert_eq!(n[1].security.as_deref(), Some("WPA2/WPA3"));

        assert_eq!(n[2].ssid, "Café");
        assert_eq!((n[2].channel, n[2].band), (33, Band::Ghz6));
        assert_eq!(n[2].security.as_deref(), Some("WPA3"));

        assert_eq!(n[3].ssid, "", "missing SSID line");
        assert_eq!(n[3].channel, 1);
        assert_eq!(n[3].security.as_deref(), Some("Open"));

        assert_eq!(n[4].security.as_deref(), Some("WPA"));
        assert_eq!(n[4].channel, 11);
    }
}
