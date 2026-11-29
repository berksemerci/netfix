//! Parsers for macOS Wi-Fi tool output (system_profiler / airport). Pure
//! functions so they compile and are tested on every OS.
//!
//! * `system_profiler SPAirPortDataType -json` — primary source (macOS 11+).
//!   Newer releases redact SSIDs ("<redacted>") without Location permission
//!   and may omit the signal of nearby networks.
//! * `airport -s` / `airport -I` — legacy tool, removed in macOS 14.4.
//! * `networksetup -listallhardwareports` / `-getairportpower` — device name
//!   and power state.

use super::{band_from_channel, Band, WifiNetwork, WifiScan};
use serde_json::Value;

/// Signal assumed when macOS does not report one (conservative: weak).
pub const UNKNOWN_SIGNAL_DBM: i32 = -80;

/// What `system_profiler SPAirPortDataType -json` told us.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfilerResult {
    /// No Wi-Fi interface in the report.
    NoInterface,
    /// The Wi-Fi interface exists but its radio is off.
    PoweredOff { interface: String },
    /// Interface found; `networks` may be empty.
    Scan(WifiScan),
}

/// Parses `system_profiler SPAirPortDataType -json`. Returns `None` when the
/// text is not valid JSON of the expected shape. Leading/trailing noise (e.g.
/// stderr warnings merged into the output) is tolerated.
pub fn parse_system_profiler(text: &str) -> Option<ProfilerResult> {
    let start = text.find('{')?;
    let root: Value = serde_json::Deserializer::from_str(&text[start..])
        .into_iter::<Value>()
        .next()?
        .ok()?;
    let entries = root.get("SPAirPortDataType")?.as_array()?;

    let interfaces: Vec<&Value> = entries
        .iter()
        .filter_map(|e| e.get("spairport_airport_interfaces")?.as_array())
        .flatten()
        .collect();

    // The Wi-Fi interface is the one with status or network keys (awdl0,
    // llw0 and Bluetooth PAN entries only carry a name).
    let is_wifi = |i: &&&Value| {
        ["spairport_status_information", "spairport_current_network_information", OTHER_KEY, OTHER_KEY_ALT]
            .iter()
            .any(|k| i.get(*k).is_some())
    };
    // Prefer one that actually has networks, then any Wi-Fi-looking one.
    let iface = interfaces
        .iter()
        .find(|i| {
            i.get("spairport_current_network_information").is_some()
                || i.get(OTHER_KEY).is_some()
                || i.get(OTHER_KEY_ALT).is_some()
        })
        .or_else(|| interfaces.iter().find(is_wifi));
    let Some(iface) = iface else {
        return Some(ProfilerResult::NoInterface);
    };

    let name = str_of(iface, "_name").unwrap_or("en0").to_string();
    let status = str_of(iface, "spairport_status_information").unwrap_or("");
    if status.ends_with("_off") {
        return Some(ProfilerResult::PoweredOff { interface: name });
    }

    let mut networks: Vec<WifiNetwork> = Vec::new();
    if let Some(cur) = iface.get("spairport_current_network_information") {
        if let Some(n) = network_from_json(cur, true) {
            networks.push(n);
        }
    }
    let others = iface
        .get(OTHER_KEY)
        .or_else(|| iface.get(OTHER_KEY_ALT))
        .and_then(Value::as_array);
    for o in others.into_iter().flatten() {
        let Some(n) = network_from_json(o, false) else { continue };
        let dup = networks.iter().any(|c| {
            c.connected && !c.ssid.is_empty() && c.ssid == n.ssid && c.channel == n.channel && c.band == n.band
        });
        if !dup {
            networks.push(n);
        }
    }

    Some(ProfilerResult::Scan(WifiScan { interface: Some(name), networks }))
}

const OTHER_KEY: &str = "spairport_airport_other_local_wireless_networks";
const OTHER_KEY_ALT: &str = "spairport_airport_local_wireless_networks";

fn str_of<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str()
}

fn network_from_json(v: &Value, connected: bool) -> Option<WifiNetwork> {
    let (channel, band) = match v.get("spairport_network_channel")? {
        Value::Number(n) => {
            let ch = u16::try_from(n.as_u64()?).ok()?;
            (ch, band_from_channel(ch))
        }
        Value::String(s) => parse_channel_text(s)?,
        _ => return None,
    };
    if channel == 0 {
        return None;
    }
    let ssid = clean_ssid(str_of(v, "_name").unwrap_or(""));
    let signal_dbm = str_of(v, "spairport_signal_noise")
        .and_then(parse_leading_int)
        .or_else(|| v.get("spairport_signal_noise").and_then(Value::as_i64).map(|x| x as i32))
        .unwrap_or(UNKNOWN_SIGNAL_DBM);
    let security = str_of(v, "spairport_security_mode").map(security_from_profiler);
    let bssid = str_of(v, "spairport_network_bssid")
        .map(str::to_string)
        .filter(|b| is_mac(b));
    Some(WifiNetwork { ssid, bssid, channel, band, signal_dbm, security, connected })
}

/// "<redacted>" (no Location permission) and blanks count as hidden.
fn clean_ssid(s: &str) -> String {
    let s = s.trim();
    if s.eq_ignore_ascii_case("<redacted>") {
        String::new()
    } else {
        s.to_string()
    }
}

/// "36 (5GHz, 80MHz)", "6 (2GHz, 20MHz)", "149,80MHz", "6" → (channel, band).
fn parse_channel_text(s: &str) -> Option<(u16, Band)> {
    let digits: String = s.trim().chars().take_while(char::is_ascii_digit).collect();
    let ch: u16 = digits.parse().ok()?;
    let lower = s.to_ascii_lowercase().replace(' ', "");
    let band = if lower.contains("6ghz") {
        Band::Ghz6
    } else if lower.contains("5ghz") {
        Band::Ghz5
    } else if lower.contains("2ghz") || lower.contains("2.4ghz") {
        Band::Ghz2_4
    } else {
        band_from_channel(ch)
    };
    Some((ch, band))
}

/// First (possibly negative) integer in "-55 dBm / -90 dBm".
fn parse_leading_int(s: &str) -> Option<i32> {
    let s = s.trim_start();
    let end = s
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && (c == '-' || c == '+'))))
        .map_or(s.len(), |(i, _)| i);
    s[..end].parse().ok()
}

/// "spairport_security_mode_wpa2_personal" → "WPA2-Personal".
fn security_from_profiler(raw: &str) -> String {
    let Some(s) = raw.strip_prefix("spairport_security_mode_") else {
        return raw.trim().to_string();
    };
    match s {
        "none" | "open" => return "Open".into(),
        "wpa3_transition" | "wpa2_wpa3_personal" => return "WPA2/WPA3-Personal".into(),
        "wpa_wpa2_personal" | "wpa2_wpa_personal" => return "WPA/WPA2-Personal".into(),
        _ => {}
    }
    s.split('_')
        .filter(|t| !t.is_empty())
        .map(upper_or_title)
        .collect::<Vec<_>>()
        .join("-")
}

fn upper_or_title(t: &str) -> String {
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("wpa") || matches!(lower.as_str(), "wep" | "owe" | "psk" | "sae") {
        lower.to_ascii_uppercase()
    } else {
        let mut c = lower.chars();
        c.next().map_or_else(String::new, |f| f.to_ascii_uppercase().to_string() + c.as_str())
    }
}

fn is_mac(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

// ------------------------------------------------------------------ airport

/// Parses `airport -s`. Columns: SSID (right aligned, may contain spaces)
/// BSSID RSSI CHANNEL HT CC SECURITY. Networks are never marked connected;
/// see [`parse_airport_info`].
pub fn parse_airport_scan(text: &str) -> Vec<WifiNetwork> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    // Right edge (in chars) of the SSID column, from the header.
    let mut ssid_end: Option<usize> = None;
    let mut out = Vec::new();
    let mut pending: Vec<&str> = Vec::new();
    for line in lines.by_ref() {
        if line.contains("BSSID") && line.contains("RSSI") {
            ssid_end = line.find("SSID").map(|i| line[..i].chars().count() + 4);
            break;
        }
        pending.push(line);
    }
    // No header found: treat every line as data.
    let data: Vec<&str> = if ssid_end.is_none() { pending } else { lines.collect() };
    for line in data {
        if let Some(n) = parse_airport_line(line, ssid_end) {
            out.push(n);
        }
    }
    out
}

fn parse_airport_line(line: &str, ssid_end: Option<usize>) -> Option<WifiNetwork> {
    let tokens: Vec<(usize, &str)> = token_offsets(line);
    // Split at the BSSID when present; otherwise at the header's SSID edge.
    let (ssid, bssid, rest): (String, Option<String>, Vec<&str>) =
        if let Some(pos) = tokens.iter().position(|(_, t)| is_mac(t)) {
            let ssid = line[..tokens[pos].0].trim().to_string();
            let rest = tokens[pos + 1..].iter().map(|(_, t)| *t).collect();
            (ssid, Some(tokens[pos].1.to_ascii_lowercase()), rest)
        } else {
            let edge = ssid_end?;
            let byte = line.char_indices().nth(edge).map_or(line.len(), |(i, _)| i);
            let ssid = line[..byte].trim().to_string();
            (ssid, None, line[byte..].split_whitespace().collect())
        };
    let mut it = rest.into_iter();
    let rssi: i32 = it.next()?.parse().ok()?;
    let ch_tok = it.next()?;
    let channel: u16 = ch_tok.split(',').next()?.parse().ok()?;
    if channel == 0 {
        return None;
    }
    let _ht = it.next();
    let _cc = it.next();
    let sec: Vec<&str> = it.collect();
    let security = (!sec.is_empty()).then(|| security_from_airport(&sec.join(" ")));
    Some(WifiNetwork {
        ssid: clean_ssid(&ssid),
        bssid,
        channel,
        band: band_from_channel(channel),
        signal_dbm: rssi,
        security,
        connected: false,
    })
}

fn token_offsets(line: &str) -> Vec<(usize, &str)> {
    let mut v = Vec::new();
    let mut start = None;
    for (i, c) in line.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                v.push((s, &line[s..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        v.push((s, &line[s..]));
    }
    v
}

/// "WPA2(PSK/AES/AES)" → "WPA2-Personal"; "WPA(PSK/..) WPA2(PSK/..)" →
/// "WPA/WPA2-Personal"; "NONE" → "Open".
fn security_from_airport(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("none") {
        return "Open".into();
    }
    let mut protos = Vec::new();
    let mut kind = None;
    for part in raw.split_whitespace() {
        let (proto, auth) = match part.split_once('(') {
            Some((p, a)) => (p, a.split('/').next().unwrap_or("")),
            None => (part, ""),
        };
        let proto = if proto.eq_ignore_ascii_case("RSN") { "WPA2" } else { proto };
        if !protos.contains(&proto) {
            protos.push(proto);
        }
        kind = kind.or(match auth.to_ascii_uppercase().as_str() {
            "PSK" | "SAE" => Some("Personal"),
            "802.1X" => Some("Enterprise"),
            _ => None,
        });
    }
    if protos.is_empty() {
        return raw.trim().to_string();
    }
    let p = protos.join("/");
    match kind {
        Some(k) => format!("{p}-{k}"),
        None => p,
    }
}

/// Parses `airport -I` into (SSID, channel) of the current connection.
pub fn parse_airport_info(text: &str) -> Option<(String, u16)> {
    let mut ssid = None;
    let mut channel = None;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        match k.trim() {
            "SSID" => ssid = Some(clean_ssid(v)),
            "channel" => channel = v.trim().split(',').next().and_then(|c| c.trim().parse().ok()),
            _ => {}
        }
    }
    Some((ssid?, channel?))
}

/// Marks the network matching the current connection (`airport -I`) as connected.
pub fn mark_connected(networks: &mut [WifiNetwork], ssid: &str, channel: u16) {
    if let Some(n) = networks
        .iter_mut()
        .filter(|n| n.channel == channel && (ssid.is_empty() || n.ssid == ssid))
        .max_by_key(|n| n.signal_dbm)
    {
        n.connected = true;
    }
}

// ------------------------------------------------------------- networksetup

/// Wi-Fi device (e.g. "en0") from `networksetup -listallhardwareports`.
pub fn parse_wifi_device(text: &str) -> Option<String> {
    let mut is_wifi = false;
    for line in text.lines().map(str::trim) {
        if let Some(port) = line.strip_prefix("Hardware Port:") {
            let p = port.trim();
            is_wifi = p == "Wi-Fi" || p == "AirPort";
        } else if let Some(dev) = line.strip_prefix("Device:") {
            if is_wifi && !dev.trim().is_empty() {
                return Some(dev.trim().to_string());
            }
        }
    }
    None
}

/// `networksetup -getairportpower en0` → Some(true) for "... : On".
pub fn parse_airport_power(text: &str) -> Option<bool> {
    let v = text.lines().find(|l| l.contains("Power"))?.rsplit(':').next()?.trim();
    if v.eq_ignore_ascii_case("on") {
        Some(true)
    } else if v.eq_ignore_ascii_case("off") {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILER_JSON: &str = r#"{
  "SPAirPortDataType" : [
    {
      "spairport_airport_interfaces" : [
        {
          "_name" : "en0",
          "spairport_caps_airdrop" : "spairport_caps_supported",
          "spairport_current_network_information" : {
            "_name" : "HomeNet",
            "spairport_network_channel" : "6 (2GHz, 20MHz)",
            "spairport_network_country_code" : "TR",
            "spairport_network_phymode" : "802.11ax",
            "spairport_network_type" : "spairport_network_type_station",
            "spairport_security_mode" : "spairport_security_mode_wpa2_personal",
            "spairport_signal_noise" : "-48 dBm / -93 dBm"
          },
          "spairport_airport_other_local_wireless_networks" : [
            {
              "_name" : "HomeNet",
              "spairport_network_channel" : "6 (2GHz, 20MHz)",
              "spairport_security_mode" : "spairport_security_mode_wpa2_personal",
              "spairport_signal_noise" : "-48 dBm / -93 dBm"
            },
            {
              "_name" : "Superonline_A3F2",
              "spairport_network_channel" : "36 (5GHz, 80MHz)",
              "spairport_network_phymode" : "802.11a/n/ac",
              "spairport_security_mode" : "spairport_security_mode_wpa3_transition",
              "spairport_signal_noise" : "-70 dBm / -92 dBm"
            },
            {
              "_name" : "<redacted>",
              "spairport_network_channel" : "11 (2GHz, 20MHz)",
              "spairport_security_mode" : "spairport_security_mode_none"
            },
            {
              "_name" : "SixNet",
              "spairport_network_channel" : "5 (6GHz, 160MHz)",
              "spairport_security_mode" : "spairport_security_mode_wpa3_personal"
            },
            {
              "_name" : "Legacy",
              "spairport_network_channel" : 149,
              "spairport_security_mode" : "spairport_security_mode_wpa2_enterprise",
              "spairport_signal_noise" : "-81 dBm / -95 dBm"
            }
          ],
          "spairport_status_information" : "spairport_status_connected",
          "spairport_supported_channels" : [ "1 (2GHz)", "36 (5GHz)" ]
        },
        { "_name" : "awdl0" },
        { "_name" : "llw0" }
      ],
      "spairport_software_information" : { "spairport_corewlan_version" : "16.0" }
    }
  ]
}"#;

    #[test]
    fn profiler_connected_and_others() {
        let Some(ProfilerResult::Scan(scan)) = parse_system_profiler(PROFILER_JSON) else {
            panic!("expected scan");
        };
        assert_eq!(scan.interface.as_deref(), Some("en0"));
        // HomeNet appears in both lists but is kept once.
        assert_eq!(scan.networks.len(), 5);

        let cur = scan.connected().unwrap();
        assert_eq!(cur.ssid, "HomeNet");
        assert_eq!((cur.channel, cur.band, cur.signal_dbm), (6, Band::Ghz2_4, -48));
        assert_eq!(cur.security.as_deref(), Some("WPA2-Personal"));

        let so = &scan.networks[1];
        assert_eq!((so.channel, so.band, so.signal_dbm), (36, Band::Ghz5, -70));
        assert_eq!(so.security.as_deref(), Some("WPA2/WPA3-Personal"));

        let redacted = &scan.networks[2];
        assert_eq!(redacted.ssid, "");
        assert_eq!(redacted.channel, 11);
        assert_eq!(redacted.signal_dbm, UNKNOWN_SIGNAL_DBM);
        assert_eq!(redacted.security.as_deref(), Some("Open"));
        assert!(!redacted.connected);

        // 6 GHz channel 5 must not be mistaken for 2.4 GHz.
        let six = &scan.networks[3];
        assert_eq!((six.channel, six.band), (5, Band::Ghz6));
        assert_eq!(six.security.as_deref(), Some("WPA3-Personal"));

        let legacy = &scan.networks[4];
        assert_eq!((legacy.channel, legacy.band, legacy.signal_dbm), (149, Band::Ghz5, -81));
        assert_eq!(legacy.security.as_deref(), Some("WPA2-Enterprise"));
    }

    #[test]
    fn profiler_off_none_and_noise() {
        let off = r#"{"SPAirPortDataType":[{"spairport_airport_interfaces":[
            {"_name":"en0","spairport_status_information":"spairport_status_off"},
            {"_name":"awdl0"}]}]}"#;
        assert_eq!(
            parse_system_profiler(off),
            Some(ProfilerResult::PoweredOff { interface: "en0".into() })
        );

        let none = r#"{"SPAirPortDataType":[{"spairport_airport_interfaces":[{"_name":"awdl0"}]}]}"#;
        assert_eq!(parse_system_profiler(none), Some(ProfilerResult::NoInterface));
        let empty = r#"{"SPAirPortDataType":[{"spairport_software_information":{}}]}"#;
        assert_eq!(parse_system_profiler(empty), Some(ProfilerResult::NoInterface));

        // stderr noise around the JSON is tolerated.
        let noisy = format!("2024-01-01 warning: something\n{PROFILER_JSON}\n");
        assert!(matches!(parse_system_profiler(&noisy), Some(ProfilerResult::Scan(_))));
        assert_eq!(parse_system_profiler("not json"), None);

        // Disconnected but on: scan with others only.
        let disc = r#"{"SPAirPortDataType":[{"spairport_airport_interfaces":[{"_name":"en1",
            "spairport_status_information":"spairport_status_disconnected"}]}]}"#;
        let Some(ProfilerResult::Scan(s)) = parse_system_profiler(disc) else { panic!() };
        assert_eq!(s.interface.as_deref(), Some("en1"));
        assert!(s.networks.is_empty());
    }

    const AIRPORT_S: &str = "                            SSID BSSID             RSSI CHANNEL HT CC SECURITY (auth/unicast/group)
                         HomeNet a4:2b:b0:11:22:33 -48  6       Y  TR WPA2(PSK/AES/AES)
                    My Cafe Wifi 10:fe:ed:aa:bb:cc -67  36,+1   Y  TR WPA(PSK/AES,TKIP/TKIP) WPA2(PSK/AES,TKIP/TKIP)
                       FreeSpot 00:11:22:33:44:55 -85  149,-1  Y  -- NONE
                        CorpNet 66:77:88:99:aa:bb -72  11      N  TR WPA2(802.1x/AES/AES)
";

    #[test]
    fn airport_scan() {
        let nets = parse_airport_scan(AIRPORT_S);
        assert_eq!(nets.len(), 4);
        assert_eq!(nets[0].ssid, "HomeNet");
        assert_eq!(nets[0].bssid.as_deref(), Some("a4:2b:b0:11:22:33"));
        assert_eq!((nets[0].channel, nets[0].band, nets[0].signal_dbm), (6, Band::Ghz2_4, -48));
        assert_eq!(nets[0].security.as_deref(), Some("WPA2-Personal"));
        assert_eq!(nets[1].ssid, "My Cafe Wifi");
        assert_eq!((nets[1].channel, nets[1].band), (36, Band::Ghz5));
        assert_eq!(nets[1].security.as_deref(), Some("WPA/WPA2-Personal"));
        assert_eq!(nets[2].channel, 149);
        assert_eq!(nets[2].security.as_deref(), Some("Open"));
        assert_eq!(nets[3].security.as_deref(), Some("WPA2-Enterprise"));
        assert!(nets.iter().all(|n| !n.connected));
    }

    #[test]
    fn airport_scan_without_bssid() {
        // Newer airport builds blank the BSSID column without permission.
        let text = "                            SSID BSSID             RSSI CHANNEL HT CC SECURITY (auth/unicast/group)
                    Ev Agı 5G                   -60  44      Y  TR WPA2(PSK/AES/AES)
";
        let nets = parse_airport_scan(text);
        assert_eq!(nets.len(), 1);
        assert_eq!(nets[0].ssid, "Ev Agı 5G");
        assert_eq!(nets[0].bssid, None);
        assert_eq!((nets[0].channel, nets[0].signal_dbm), (44, -60));
    }

    #[test]
    fn airport_info_and_mark() {
        let info = "     agrCtlRSSI: -48\n     agrCtlNoise: -93\n          state: running\n     lastTxRate: 573\n         BSSID: a4:2b:b0:11:22:33\n           SSID: HomeNet\n        channel: 6,1\n";
        assert_eq!(parse_airport_info(info), Some(("HomeNet".into(), 6)));
        let mut nets = parse_airport_scan(AIRPORT_S);
        mark_connected(&mut nets, "HomeNet", 6);
        assert!(nets[0].connected);
        assert_eq!(nets.iter().filter(|n| n.connected).count(), 1);
        assert_eq!(parse_airport_info("AirPort: Off\n"), None);
    }

    #[test]
    fn networksetup_parsers() {
        let ports = "\nHardware Port: Ethernet\nDevice: en1\nEthernet Address: aa:bb:cc:dd:ee:ff\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: 11:22:33:44:55:66\n";
        assert_eq!(parse_wifi_device(ports).as_deref(), Some("en0"));
        assert_eq!(parse_wifi_device("Hardware Port: Ethernet\nDevice: en1\n"), None);
        assert_eq!(parse_airport_power("Wi-Fi Power (en0): On\n"), Some(true));
        assert_eq!(parse_airport_power("Wi-Fi Power (en0): Off"), Some(false));
        assert_eq!(parse_airport_power("en5 is not a Wi-Fi interface."), None);
    }
}
