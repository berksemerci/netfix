//! Live traffic monitor (Monitor › Live, `asbrun live`).
//!
//! Reads each adapter's own byte counters about once a second and turns the
//! differences into speeds. Read-only, nothing is sent, nothing is saved.
//!
//! - Windows: one PowerShell process prints `Get-NetAdapterStatistics` every
//!   second (starting PowerShell each second would be far too slow). It exits
//!   when Asbrun stops reading or exits.
//! - Linux: /sys/class/net/<dev>/statistics/{rx,tx}_bytes.
//! - macOS: `netstat -ibn`.

use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// Byte counters of one adapter at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counter {
    /// Adapter name as the OS reports it (device name on macOS/Linux).
    pub name: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

/// All adapters' counters, read at `at`.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub at: Instant,
    pub counters: Vec<Counter>,
}

/// Bits per second between two readings of the same adapter (a counter
/// reset counts as 0).
pub fn rates(prev: &Counter, cur: &Counter, secs: f64) -> (f64, f64) {
    if secs <= 0.0 {
        return (0.0, 0.0);
    }
    let rx = cur.rx_bytes.saturating_sub(prev.rx_bytes) as f64 * 8.0 / secs;
    let tx = cur.tx_bytes.saturating_sub(prev.tx_bytes) as f64 * 8.0 / secs;
    (rx, tx)
}

/// 48_200_000 → "48.2 Mbit/s"; 0 → "0 kbit/s".
pub fn fmt_bps(bps: f64) -> String {
    if bps >= 1e9 {
        format!("{:.2} Gbit/s", bps / 1e9)
    } else if bps >= 100e6 {
        format!("{:.0} Mbit/s", bps / 1e6)
    } else if bps >= 1e6 {
        format!("{:.1} Mbit/s", bps / 1e6)
    } else {
        format!("{:.0} kbit/s", bps / 1e3)
    }
}

/// 412_000_000 → "412 MB"; bytes in powers of 1000, like the speeds.
pub fn fmt_bytes(b: f64) -> String {
    if b >= 1e9 {
        format!("{:.2} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} kB", b / 1e3)
    } else {
        format!("{b:.0} B")
    }
}

/// A round chart top at or above `max` bits/s (1, 2, 5 × 10ⁿ; at least 1 Mbit/s).
pub fn nice_max(max: f64) -> f64 {
    let max = max.max(1e6);
    let mag = 10f64.powf(max.log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if m * mag >= max {
            return m * mag;
        }
    }
    10.0 * mag
}

// ------------------------------------------------------------------ parsers

/// "Name<TAB>rx<TAB>tx" (Windows script).
pub fn parse_tab_line(line: &str) -> Option<Counter> {
    let mut p = line.trim_end_matches('\r').split('\t');
    let name = p.next()?.trim_start_matches('\u{feff}').to_string();
    let rx_bytes = p.next()?.trim().parse().ok()?;
    let tx_bytes = p.next()?.trim().parse().ok()?;
    (!name.is_empty()).then_some(Counter { name, rx_bytes, tx_bytes })
}

/// `netstat -ibn` (macOS): the `<Link#…>` row of each interface.
pub fn parse_netstat_ib(out: &str) -> Vec<Counter> {
    let mut lines = out.lines();
    let Some(head) = lines.next() else { return Vec::new() };
    let head: Vec<&str> = head.split_whitespace().collect();
    let (Some(ib), Some(ob)) = (head.iter().position(|h| *h == "Ibytes"), head.iter().position(|h| *h == "Obytes")) else {
        return Vec::new();
    };
    let mut out: Vec<Counter> = Vec::new();
    for l in lines.filter(|l| l.contains("<Link#")) {
        let cells: Vec<&str> = l.split_whitespace().collect();
        // The Address column can be empty: index from the right.
        let at = |i: usize| cells.len().checked_sub(head.len() - i).and_then(|j| cells.get(j)).and_then(|s| s.parse::<u64>().ok());
        let (Some(name), Some(rx), Some(tx)) = (cells.first(), at(ib), at(ob)) else { continue };
        let name = name.trim_end_matches('*').to_string();
        if !out.iter().any(|c| c.name == name) {
            out.push(Counter { name, rx_bytes: rx, tx_bytes: tx });
        }
    }
    out
}

// ------------------------------------------------------------------ reading

/// Reads all adapters' byte counters once.
pub fn read_once() -> Result<Vec<Counter>> {
    sys::read()
}

/// Calls `on` with a snapshot about once a second until `cancel` is set or
/// `on` returns false. Blocks; run it on its own thread.
pub fn watch(cancel: &AtomicBool, on: &mut dyn FnMut(Snapshot) -> bool) -> Result<()> {
    sys::watch(cancel, on)
}

#[cfg(windows)]
mod sys {
    use super::*;
    use crate::cmd::command;
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    pub fn read() -> Result<Vec<Counter>> {
        const SCRIPT: &str = "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; foreach ($s in @(Get-NetAdapterStatistics -ErrorAction SilentlyContinue)) { [Console]::Out.WriteLine([string]$s.Name + [char]9 + [string]$s.ReceivedBytes + [char]9 + [string]$s.SentBytes) }";
        let out = crate::cmd::run("powershell", &["-NoProfile", "-NonInteractive", "-Command", SCRIPT])?;
        Ok(out.lines().filter_map(parse_tab_line).collect())
    }

    pub fn watch(cancel: &AtomicBool, on: &mut dyn FnMut(Snapshot) -> bool) -> Result<()> {
        // Exits on its own when the pipe closes or Asbrun's process is gone.
        let script = format!(
            r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$parent = {pid}
while ($true) {{
  if (-not (Get-Process -Id $parent -ErrorAction SilentlyContinue)) {{ exit }}
  foreach ($s in @(Get-NetAdapterStatistics -ErrorAction SilentlyContinue)) {{ [Console]::Out.WriteLine([string]$s.Name + [char]9 + [string]$s.ReceivedBytes + [char]9 + [string]$s.SentBytes) }}
  [Console]::Out.WriteLine('--')
  [Console]::Out.Flush()
  Start-Sleep -Milliseconds 1000
}}"#,
            pid = std::process::id()
        );
        let mut child = command("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut current = Vec::new();
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                if line.trim_end() == "--" {
                    let snap = Snapshot { at: Instant::now(), counters: std::mem::take(&mut current) };
                    if !on(snap) {
                        break;
                    }
                } else if let Some(c) = parse_tab_line(&line) {
                    current.push(c);
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        Ok(())
    }
}

#[cfg(not(windows))]
mod sys {
    use super::*;
    use std::time::Duration;

    #[cfg(target_os = "linux")]
    pub fn read() -> Result<Vec<Counter>> {
        let mut out = Vec::new();
        for e in std::fs::read_dir("/sys/class/net")?.flatten() {
            let p = e.path().join("statistics");
            let num = |f: &str| std::fs::read_to_string(p.join(f)).ok().and_then(|s| s.trim().parse::<u64>().ok());
            if let (Some(rx), Some(tx)) = (num("rx_bytes"), num("tx_bytes")) {
                out.push(Counter { name: e.file_name().to_string_lossy().into_owned(), rx_bytes: rx, tx_bytes: tx });
            }
        }
        Ok(out)
    }

    #[cfg(target_os = "macos")]
    pub fn read() -> Result<Vec<Counter>> {
        Ok(parse_netstat_ib(&crate::cmd::run("netstat", &["-ibn"])?))
    }

    pub fn watch(cancel: &AtomicBool, on: &mut dyn FnMut(Snapshot) -> bool) -> Result<()> {
        while !cancel.load(Ordering::Relaxed) {
            let start = Instant::now();
            let snap = Snapshot { at: start, counters: read()? };
            if !on(snap) {
                break;
            }
            std::thread::sleep(Duration::from_secs(1).saturating_sub(start.elapsed()));
        }
        Ok(())
    }
}

/// The counter name of an adapter on this OS (macOS keeps the BSD device
/// name in `description`).
pub fn counter_name(a: &crate::adapters::Adapter) -> String {
    if cfg!(target_os = "macos") {
        a.description.clone()
    } else {
        a.name.clone()
    }
}

/// Sample traffic for screenshots: a minute of download/upload in bits/s.
pub fn demo_series() -> Vec<(f64, f64)> {
    (0..60)
        .map(|i| {
            let x = i as f64;
            let down = 30e6 + 25e6 * (x / 6.0).sin() + 12e6 * (x / 2.3).cos() + if (38..44).contains(&i) { 30e6 } else { 0.0 };
            let up = 2.5e6 + 1.2e6 * (x / 4.0).sin();
            (down.max(0.5e6), up.max(0.2e6))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_math() {
        let a = Counter { name: "e".into(), rx_bytes: 1_000_000, tx_bytes: 100 };
        let b = Counter { name: "e".into(), rx_bytes: 7_025_000, tx_bytes: 500_100 };
        let (rx, tx) = rates(&a, &b, 1.0);
        assert_eq!(rx, 48_200_000.0);
        assert_eq!(tx, 4_000_000.0);
        assert_eq!(rates(&b, &a, 1.0), (0.0, 0.0), "reset counts as 0");
        assert_eq!(fmt_bps(48_200_000.0), "48.2 Mbit/s");
        assert_eq!(fmt_bps(1_500_000_000.0), "1.50 Gbit/s");
        assert_eq!(fmt_bps(0.0), "0 kbit/s");
        assert_eq!(fmt_bytes(412_000_000.0), "412 MB");
        assert_eq!(nice_max(92e6), 100e6);
        assert_eq!(nice_max(130e6), 200e6);
        assert_eq!(nice_max(0.0), 1e6);
    }

    #[test]
    fn parsers() {
        assert_eq!(
            parse_tab_line("Ethernet\t123\t456\r"),
            Some(Counter { name: "Ethernet".into(), rx_bytes: 123, tx_bytes: 456 })
        );
        assert_eq!(parse_tab_line("--"), None);
        let ns = "Name       Mtu   Network       Address            Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll\n\
lo0        16384 <Link#1>                         1000     0     200000     1000     0     200000     0\n\
en0        1500  <Link#6>    3c:a9:f4:12:7e:0b  981234     0  812345678   412345     0   51234567     0\n\
en0        1500  192.168.1     192.168.1.24     981000     -  812000000   412000     -   51000000     -\n";
        let c = parse_netstat_ib(ns);
        assert_eq!(c.len(), 2);
        assert_eq!(c[1], Counter { name: "en0".into(), rx_bytes: 812_345_678, tx_bytes: 51_234_567 });
        assert_eq!(demo_series().len(), 60);
    }
}
