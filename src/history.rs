//! Opt-in local history (Monitor › Usage and Monitor › History).
//!
//! Off by default. When the user turns it on, Asbrun keeps, in
//! `history.json` in its config folder ([`crate::settings::config_dir`]):
//! - hourly download / upload byte totals per adapter, counted only while
//!   Asbrun is open (no apps, sites or addresses);
//! - the reports of checks and repairs the user ran (the same text as the
//!   Activity log), except Wi-Fi scans, which list other people's networks;
//! - speed test results, with the connection type only (Ethernet, Wi-Fi).
//!
//! A file that can't be read is kept as `history.json.bad` and reported
//! once ([`bad_file`]) until the user dismisses the notice.
//!
//! Everything older than 90 days is dropped. Turning it off deletes the file.
//! Nothing here is ever sent anywhere.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const KEEP_DAYS: i64 = 90;
const FILE: &str = "history.json";
const SETTING: &str = "history";

/// What kind of entry the Activity log gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Something that changed the network settings.
    Repair,
    /// A check or measurement.
    Test,
    /// Shown in the Activity log only, never saved.
    #[serde(skip)]
    Private,
}

/// One hour of traffic on one adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hour {
    /// Local time, "YYYY-MM-DDTHH".
    pub h: String,
    /// Adapter name.
    pub a: String,
    pub rx: u64,
    pub tx: u64,
}

/// One past check or repair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Local time, "YYYY-MM-DDTHH:MM:SS".
    pub t: String,
    pub kind: Kind,
    pub title: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub usage: Vec<Hour>,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub speeds: Vec<Speed>,
}

/// One finished speed test. Only the connection type is kept, never the
/// network name or an address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Speed {
    /// Local time, "YYYY-MM-DDTHH:MM:SS".
    pub t: String,
    /// "ethernet", "wifi" or "other".
    pub link: String,
    /// bits/s
    pub down: Option<f64>,
    pub up: Option<f64>,
    /// ms
    pub latency: Option<f64>,
    pub jitter: Option<f64>,
    /// Cloudflare location code, e.g. "FRA".
    pub colo: Option<String>,
}

/// Averages of one connection type: (tests, download, upload, latency).
pub fn speed_average(speeds: &[Speed], link: &str) -> Option<(usize, f64, f64, f64)> {
    let v: Vec<&Speed> = speeds.iter().filter(|s| s.link == link).collect();
    let avg = |f: fn(&Speed) -> Option<f64>| {
        let x: Vec<f64> = v.iter().filter_map(|s| f(s)).collect();
        if x.is_empty() { 0.0 } else { x.iter().sum::<f64>() / x.len() as f64 }
    };
    (!v.is_empty()).then(|| (v.len(), avg(|s| s.down), avg(|s| s.up), avg(|s| s.latency)))
}

/// The hour of day when downloads are slowest, and by how much (0–1), once
/// there are enough tests to say: at least 8 with a download, in at least 3
/// different hours with 2 or more tests each, and at least 15% below normal.
/// Each test is compared with the average of its own connection type, so a
/// Wi-Fi test doesn't look like a slow hour on Ethernet.
pub fn slowest_hour(speeds: &[Speed]) -> Option<(u32, f64)> {
    let with: Vec<(&Speed, f64)> = speeds.iter().filter_map(|s| s.down.filter(|d| *d > 0.0).map(|d| (s, d))).collect();
    if with.len() < 8 {
        return None;
    }
    let mut link_avg: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
    for (s, d) in &with {
        let e = link_avg.entry(s.link.as_str()).or_insert((0.0, 0));
        e.0 += d;
        e.1 += 1;
    }
    let mut hours: BTreeMap<u32, (f64, usize)> = BTreeMap::new();
    for (s, d) in &with {
        let Some(h) = s.t.get(11..13).and_then(|h| h.parse::<u32>().ok()) else { continue };
        let (sum, n) = link_avg[s.link.as_str()];
        let e = hours.entry(h).or_insert((0.0, 0));
        e.0 += d / (sum / n as f64);
        e.1 += 1;
    }
    let busy: Vec<(u32, f64)> = hours.into_iter().filter(|(_, (_, n))| *n >= 2).map(|(h, (r, n))| (h, r / n as f64)).collect();
    if busy.len() < 3 {
        return None;
    }
    let (h, ratio) = busy.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    (ratio <= 0.85).then_some((h, 1.0 - ratio))
}

impl Store {
    pub fn add_usage(&mut self, hour: &str, adapter: &str, rx: u64, tx: u64) {
        if rx == 0 && tx == 0 {
            return;
        }
        if let Some(e) = self.usage.iter_mut().rev().find(|e| e.h == hour && e.a == adapter) {
            e.rx += rx;
            e.tx += tx;
        } else {
            self.usage.push(Hour { h: hour.into(), a: adapter.into(), rx, tx });
        }
    }

    /// Drops everything before `cutoff_day` ("YYYY-MM-DD").
    pub fn prune(&mut self, cutoff_day: &str) {
        self.usage.retain(|e| e.h.as_str() >= cutoff_day);
        self.events.retain(|e| e.t.as_str() >= cutoff_day);
        self.speeds.retain(|e| e.t.as_str() >= cutoff_day);
    }

    /// Totals per day ("YYYY-MM-DD" → (rx, tx)) for days `>= from_day`.
    pub fn by_day(&self, from_day: &str) -> BTreeMap<String, (u64, u64)> {
        let mut out = BTreeMap::new();
        for e in self.usage.iter().filter(|e| e.h.as_str() >= from_day) {
            let d = out.entry(e.h.get(..10).unwrap_or(&e.h).to_string()).or_insert((0, 0));
            d.0 += e.rx;
            d.1 += e.tx;
        }
        out
    }

    /// Totals per hour (0..24) of one day.
    pub fn by_hour(&self, day: &str) -> [(u64, u64); 24] {
        let mut out = [(0, 0); 24];
        for e in self.usage.iter().filter(|e| e.h.starts_with(day)) {
            if let Some(h) = e.h.get(11..13).and_then(|s| s.parse::<usize>().ok()).filter(|h| *h < 24) {
                out[h].0 += e.rx;
                out[h].1 += e.tx;
            }
        }
        out
    }

    /// Totals per adapter for days `>= from_day`, biggest first.
    pub fn by_adapter(&self, from_day: &str) -> Vec<(String, u64, u64)> {
        let mut m: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
        for e in self.usage.iter().filter(|e| e.h.as_str() >= from_day) {
            let d = m.entry(&e.a).or_insert((0, 0));
            d.0 += e.rx;
            d.1 += e.tx;
        }
        let mut v: Vec<_> = m.into_iter().map(|(a, (rx, tx))| (a.to_string(), rx, tx)).collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.1 + e.2));
        v
    }
}

// ------------------------------------------------------------------ text reports (CLI)

/// "2026-12-12T09:15:00" → "12-12 09:15".
fn short_time(t: &str) -> String {
    t.get(5..16).unwrap_or(t).replace('T', " ")
}

/// The last `n` checks and repairs, newest first.
pub fn events_report(store: &Store, n: usize) -> String {
    if store.events.is_empty() {
        return crate::ts("No checks or repairs saved yet.", "Henüz kayıtlı kontrol veya onarım yok.").to_string();
    }
    let mut out = String::new();
    for e in store.events.iter().rev().take(n) {
        let mark = if e.ok { "✓" } else { "✗" };
        out.push_str(&format!("{}  {mark} {}\n", short_time(&e.t), e.title));
        if let Some(first) = e.detail.lines().find(|l| !l.trim().is_empty()) {
            out.push_str(&format!("               {}\n", first.trim()));
        }
    }
    out
}

/// Download and upload per day (or per hour for `days == 1`) and per adapter.
pub fn usage_report(store: &Store, days: i64) -> String {
    use crate::live::fmt_bytes;
    let days = days.clamp(1, KEEP_DAYS);
    let from = day(days - 1);
    let mut rows: Vec<(String, u64, u64)> = Vec::new();
    if days == 1 {
        for (h, (rx, tx)) in store.by_hour(&from).iter().enumerate() {
            if rx + tx > 0 {
                rows.push((format!("{h:02}:00"), *rx, *tx));
            }
        }
    } else {
        let m = store.by_day(&from);
        for i in (0..days).rev() {
            let d = day(i);
            let (rx, tx) = m.get(&d).copied().unwrap_or((0, 0));
            rows.push((d, rx, tx));
        }
    }
    let (rx, tx) = rows.iter().fold((0, 0), |a, r| (a.0 + r.1, a.1 + r.2));
    let title = if days == 1 { crate::ts("Today", "Bugün").to_string() } else { crate::t!("Last {days} days", "Son {days} gün") };
    let mut out = format!("{title}: {} (↓ {} · ↑ {})\n\n", fmt_bytes((rx + tx) as f64), fmt_bytes(rx as f64), fmt_bytes(tx as f64));
    for (k, r, t) in &rows {
        out.push_str(&format!("  {k:<10}  ↓ {:>10}  ↑ {:>10}\n", fmt_bytes(*r as f64), fmt_bytes(*t as f64)));
    }
    let adapters = store.by_adapter(&from);
    if !adapters.is_empty() {
        out.push_str(&format!("\n{}\n", crate::ts("By adapter:", "Bağdaştırıcıya göre:")));
        for (a, r, t) in adapters {
            out.push_str(&format!("  {a:<20}  ↓ {:>10}  ↑ {:>10}\n", fmt_bytes(r as f64), fmt_bytes(t as f64)));
        }
    }
    out
}

/// Saved speed tests of the last 30 days: averages, the slowest hour and the list.
pub fn speeds_report(store: &Store) -> String {
    use crate::speedtest::{fmt_mbps, fmt_ms};
    let from = day(29);
    let mut v: Vec<Speed> = store.speeds.iter().filter(|s| s.t.as_str() >= from.as_str()).cloned().collect();
    if v.is_empty() {
        return crate::ts("No speed tests saved in the last 30 days.", "Son 30 günde kayıtlı hız testi yok.").to_string();
    }
    v.sort_by(|a, b| a.t.cmp(&b.t));
    let name = |l: &str| match l {
        "ethernet" => "Ethernet",
        "wifi" => "Wi-Fi",
        _ => crate::ts("Other", "Diğer"),
    };
    let dash = || "—".to_string();
    let mut out = format!("{}\n", crate::ts("Last 30 days", "Son 30 gün"));
    for link in ["ethernet", "wifi", "other"] {
        if let Some((n, d, u, l)) = speed_average(&v, link) {
            out.push_str(&crate::t!(
                "  {:<9} {n} tests · average ↓ {} / ↑ {} Mbit/s · {}\n",
                "  {:<9} {n} test · ortalama ↓ {} / ↑ {} Mbit/s · {}\n",
                name(link),
                fmt_mbps(d),
                fmt_mbps(u),
                fmt_ms(l)
            ));
        }
    }
    if let Some((h, drop)) = slowest_hour(&v) {
        out.push_str(&crate::t!(
            "  Slowest time of day: {h:02}:00, downloads {:.0}% slower\n",
            "  En yavaş saat: {h:02}:00, indirme %{:.0} daha yavaş\n",
            drop * 100.0
        ));
    }
    out.push('\n');
    for s in v.iter().rev() {
        out.push_str(&format!(
            "  {}  {:<9} ↓ {:>6} / ↑ {:>6} Mbit/s  {:>7}  {}\n",
            short_time(&s.t),
            name(&s.link),
            s.down.map(fmt_mbps).unwrap_or_else(dash),
            s.up.map(fmt_mbps).unwrap_or_else(dash),
            s.latency.map(fmt_ms).unwrap_or_else(dash),
            s.colo.clone().unwrap_or_default()
        ));
    }
    out
}

// ------------------------------------------------------------------ the saved store

static LOCK: Mutex<Option<Store>> = Mutex::new(None);
/// Sample data in memory, nothing read or written (screenshots).
static MEMORY_ONLY: AtomicBool = AtomicBool::new(false);
static MEMORY_ON: AtomicBool = AtomicBool::new(true);

fn path() -> Option<PathBuf> {
    crate::settings::config_dir().map(|d| d.join(FILE))
}

/// Keeps everything in memory with sample data; the real file is never touched.
pub fn use_sample_data() {
    MEMORY_ONLY.store(true, Ordering::Relaxed);
    *lock() = Some(demo());
}

fn lock() -> std::sync::MutexGuard<'static, Option<Store>> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn now_hour() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H").to_string()
}

pub fn now_time() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// "YYYY-MM-DD" of `days_ago` days before today.
pub fn day(days_ago: i64) -> String {
    (chrono::Local::now() - chrono::Duration::days(days_ago)).format("%Y-%m-%d").to_string()
}

pub fn enabled() -> bool {
    if MEMORY_ONLY.load(Ordering::Relaxed) {
        return MEMORY_ON.load(Ordering::Relaxed);
    }
    crate::settings::read(SETTING).as_deref() == Some("on")
}

/// Turns saving on, or off: off also deletes the saved history.
pub fn set_enabled(on: bool) {
    if MEMORY_ONLY.load(Ordering::Relaxed) {
        MEMORY_ON.store(on, Ordering::Relaxed);
        if !on {
            *lock() = Some(Store::default());
        }
        return;
    }
    crate::settings::write(SETTING, if on { "on" } else { "off" });
    if !on {
        clear();
    }
}

/// Deletes all saved history.
pub fn clear() {
    // Hold the lock across the removal so a concurrent `change` can't
    // write the file back in between.
    let mut g = lock();
    *g = Some(Store::default());
    if !MEMORY_ONLY.load(Ordering::Relaxed) {
        if let Some(p) = path() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// A copy of the saved history (empty when off or unreadable).
pub fn snapshot() -> Store {
    if !enabled() {
        return Store::default();
    }
    with(|s| s.clone())
}

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut g = lock();
    let s = g.get_or_insert_with(load);
    f(s)
}

/// Where the history is saved (whether or not saving is on).
pub fn file_path() -> Option<PathBuf> {
    path()
}

const BAD_SEEN: &str = "history-bad-seen";

/// Modified time of a file, as text, to tell one `.bad` file from the next.
fn stamp(p: &std::path::Path) -> Option<String> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%dT%H:%M:%S%.f").to_string())
}

/// `history.json.bad`, when an unreadable history file was moved aside and
/// the user hasn't dismissed the notice for it yet.
pub fn bad_file() -> Option<PathBuf> {
    if MEMORY_ONLY.load(Ordering::Relaxed) {
        return None;
    }
    // Reading the store moves a broken file aside first.
    if enabled() {
        with(|_| ());
    }
    let p = path()?.with_extension("json.bad");
    let st = stamp(&p)?;
    (crate::settings::read(BAD_SEEN).as_deref() != Some(st.as_str())).then_some(p)
}

/// Hides the notice for the current `.bad` file (the file itself is kept).
pub fn dismiss_bad() {
    if let Some(st) = path().and_then(|p| stamp(&p.with_extension("json.bad"))) {
        crate::settings::write(BAD_SEEN, &st);
    }
}

/// Reads the saved file. One that can't be parsed is moved aside to
/// `history.json.bad` instead of being overwritten by the next save.
fn load() -> Store {
    let Some(p) = path() else { return Store::default() };
    let Ok(bytes) = std::fs::read(&p) else { return Store::default() };
    match serde_json::from_slice(&bytes) {
        Ok(s) => s,
        Err(_) => {
            if !MEMORY_ONLY.load(Ordering::Relaxed) {
                let _ = std::fs::rename(&p, p.with_extension("json.bad"));
            }
            Store::default()
        }
    }
}

/// Applies `f` and writes the file (atomically), if saving is on.
fn change(f: impl FnOnce(&mut Store)) {
    if !enabled() {
        return;
    }
    let memory = MEMORY_ONLY.load(Ordering::Relaxed);
    with(|s| {
        // Checked again under the lock: saving may have been turned off
        // (and the file deleted) while this call waited for it.
        if !enabled() {
            return;
        }
        f(s);
        s.prune(&day(KEEP_DAYS));
        if memory {
            return;
        }
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = p.with_extension("json.tmp");
        if let Ok(text) = serde_json::to_string(s) {
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    });
}

/// Saves a finished check or repair (not `Kind::Private`).
pub fn add_event(kind: Kind, title: &str, ok: bool, detail: &str) {
    if kind == Kind::Private {
        return;
    }
    change(|s| s.events.push(Event { t: now_time(), kind, title: title.into(), ok, detail: detail.into() }));
}

/// Saves a finished speed test (only when saving is on).
pub fn add_speed(speed: Speed) {
    change(|s| s.speeds.push(speed));
}

/// Adds traffic to the current hour.
pub fn add_usage(adapter: &str, rx: u64, tx: u64) {
    let h = now_hour();
    change(|s| s.add_usage(&h, adapter, rx, tx));
}

// ------------------------------------------------------------------ recording

static RECORDING: AtomicBool = AtomicBool::new(false);

/// Starts counting traffic in the background while saving is on (one thread;
/// it stops on its own when saving is turned off). Reads the adapters' byte
/// counters once a minute.
pub fn start_recording() {
    if MEMORY_ONLY.load(Ordering::Relaxed) || !enabled() || RECORDING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let mut last: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut tick = 0u32;
        // Wall-clock time: monotonic clocks stop during sleep on Linux/macOS.
        let mut last_read: Option<std::time::SystemTime> = None;
        while enabled() {
            // Which counters belong to real adapters, and their display names.
            if tick.is_multiple_of(10) {
                if let Ok(list) = crate::adapters::read() {
                    names = list.iter().filter(|a| !a.is_virtual).map(|a| (crate::live::counter_name(a), a.name.clone())).collect();
                }
            }
            tick = tick.wrapping_add(1);
            // After a long gap (sleep, hibernate) the counter delta can't be
            // placed in the right hours: start counting afresh instead.
            let now = std::time::SystemTime::now();
            if last_read.is_some_and(|t| now.duration_since(t).map_or(true, |d| d > std::time::Duration::from_secs(180))) {
                last.clear();
            }
            last_read = Some(now);
            if let Ok(counters) = crate::live::read_once() {
                for c in counters {
                    let Some(name) = names.get(&c.name) else { continue };
                    if let Some((rx, tx)) = last.insert(c.name.clone(), (c.rx_bytes, c.tx_bytes)) {
                        add_usage(name, c.rx_bytes.saturating_sub(rx), c.tx_bytes.saturating_sub(tx));
                    }
                }
            }
            for _ in 0..60 {
                if !enabled() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
        RECORDING.store(false, Ordering::SeqCst);
        // Turned back on while this thread was stopping: start again.
        if enabled() {
            start_recording();
        }
    });
}

/// Sample history for screenshots.
pub fn demo() -> Store {
    let mut s = Store::default();
    let gb = 1_000_000_000u64;
    let days = [2.1, 1.4, 2.9, 2.0, 3.2, 5.2, 2.5, 1.9, 2.6, 3.0, 2.2, 1.7, 4.1, 2.8];
    for (i, d) in days.iter().enumerate() {
        let date = day(i as i64);
        for h in 9..23u64 {
            let w = if (19..23).contains(&h) { 2.0 } else { 0.6 };
            let rx = (d * gb as f64 * w / 16.0) as u64;
            s.add_usage(&format!("{date}T{h:02}"), "Ethernet", rx * 97 / 100, rx / 9);
            s.add_usage(&format!("{date}T{h:02}"), "Wi-Fi", rx * 3 / 100, rx / 200);
        }
    }
    let ev = |d: i64, t: &str, kind, title: &str, ok, detail: &str| Event { t: format!("{}T{t}", day(d)), kind, title: title.into(), ok, detail: detail.into() };
    s.events = vec![
        ev(1, "20:58:10", Kind::Test, "Ping 1.1.1.1", true, "10 sent, 10 received, 0% loss\ntypical 38 ms"),
        ev(1, "21:05:42", Kind::Repair, "Quick repair", true, "Flush DNS cache: done\nRenew IP address: done\nReset Winsock: done\nReset TCP/IP: done"),
        ev(0, "18:30:05", Kind::Test, "Ethernet check", true, "Ethernet\nThe cable connection looks healthy\n1 Gbit/s, full duplex, no errors while watching."),
        ev(0, "18:42:31", Kind::Test, "DNS benchmark", true, "Your router is the fastest (1.1 ms). Keep it."),
    ];
    // (days ago, time, link, down, up, latency)
    let tests = [
        (27, "20:41", "ethernet", 452.0, 39.6, 43.0),
        (25, "09:12", "wifi", 221.0, 37.9, 47.0),
        (23, "21:15", "ethernet", 438.0, 40.2, 44.0),
        (20, "13:30", "ethernet", 611.0, 40.8, 41.0),
        (18, "21:05", "wifi", 158.0, 36.1, 52.0),
        (16, "09:40", "ethernet", 618.0, 41.1, 40.0),
        (13, "13:02", "wifi", 233.0, 38.4, 46.0),
        (11, "20:55", "ethernet", 447.0, 40.0, 43.0),
        (9, "09:25", "ethernet", 622.0, 41.3, 41.0),
        (7, "13:48", "ethernet", 607.0, 40.9, 41.0),
        (5, "09:05", "wifi", 226.0, 38.0, 47.0),
        (3, "13:20", "wifi", 238.0, 38.8, 46.0),
        (2, "09:50", "ethernet", 615.0, 41.0, 41.0),
        (0, "09:15", "ethernet", 617.0, 40.4, 41.0),
    ];
    s.speeds = tests
        .iter()
        .map(|(d, t, link, down, up, lat)| Speed {
            t: format!("{}T{t}:00", day(*d)),
            link: link.to_string(),
            down: Some(down * 1e6),
            up: Some(up * 1e6),
            latency: Some(*lat),
            jitter: Some(1.6),
            colo: Some("IST".into()),
        })
        .collect();
    s
}

#[cfg(test)]
mod tests {
    fn sp(t: &str, link: &str, down: f64) -> Speed {
        Speed { t: t.into(), link: link.into(), down: Some(down), up: None, latency: Some(40.0), jitter: None, colo: None }
    }

    #[test]
    fn speed_averages_per_link() {
        let v = [sp("2026-12-01T10:00:00", "ethernet", 600.0), sp("2026-12-02T10:00:00", "ethernet", 400.0), sp("2026-12-02T11:00:00", "wifi", 200.0)];
        assert_eq!(speed_average(&v, "ethernet"), Some((2, 500.0, 0.0, 40.0)));
        assert_eq!(speed_average(&v, "wifi").map(|a| a.0), Some(1));
        assert_eq!(speed_average(&v, "other"), None);
    }

    #[test]
    fn slowest_hour_needs_enough_tests() {
        let mut v = vec![
            sp("2026-12-01T09:00:00", "ethernet", 600.0),
            sp("2026-12-02T09:00:00", "ethernet", 600.0),
            sp("2026-12-01T13:00:00", "ethernet", 600.0),
            sp("2026-12-02T13:00:00", "ethernet", 600.0),
            sp("2026-12-01T21:00:00", "ethernet", 400.0),
            sp("2026-12-02T21:00:00", "ethernet", 400.0),
            sp("2026-12-03T09:00:00", "wifi", 200.0),
        ];
        assert_eq!(slowest_hour(&v), None, "7 tests are not enough");
        v.push(sp("2026-12-04T09:00:00", "wifi", 200.0));
        let (h, drop) = slowest_hour(&v).unwrap();
        assert_eq!(h, 21);
        // Ethernet averages 533; 400 is 25% below it.
        assert!((drop - 0.25).abs() < 0.01, "{drop}");
        // Wi-Fi alone being slower doesn't make 09:00 the slow hour.
        assert_ne!(h, 9);
    }

    #[test]
    fn slowest_hour_ignores_small_differences() {
        let v: Vec<Speed> = (0..9).map(|i| sp(&format!("2026-12-0{}T{:02}:00:00", i % 3 + 1, [9, 13, 21][i % 3]), "ethernet", 600.0 - (i % 3) as f64 * 20.0)).collect();
        assert_eq!(slowest_hour(&v), None);
    }

    #[test]
    fn demo_has_a_slow_evening() {
        let (h, drop) = slowest_hour(&demo().speeds).unwrap();
        assert_eq!(h, 21);
        assert!(drop > 0.15 && drop < 0.4, "{drop}");
    }

    #[test]
    fn text_reports() {
        crate::i18n::set_lang(crate::Lang::En);
        let d = demo();
        let s = speeds_report(&d);
        assert!(s.contains("Ethernet  9 tests") && s.contains("Slowest time of day: 21:00"), "{s}");
        let u = usage_report(&d, 7);
        assert!(u.starts_with("Last 7 days:") && u.contains("By adapter:") && u.contains("Ethernet"), "{u}");
        assert_eq!(usage_report(&d, 7).lines().filter(|l| l.starts_with("  20")).count(), 7);
        let e = events_report(&d, 2);
        assert!(e.contains("DNS benchmark") && !e.contains("Quick repair"), "{e}");
        assert!(speeds_report(&Store::default()).starts_with("No speed tests"));
    }

    #[test]
    fn old_files_without_speeds_still_load() {
        let s: Store = serde_json::from_str(r#"{"usage":[],"events":[]}"#).unwrap();
        assert!(s.speeds.is_empty());
    }

    use super::*;

    #[test]
    fn totals() {
        let mut s = Store::default();
        s.add_usage("2026-12-09T23", "Ethernet", 100, 10);
        s.add_usage("2026-12-10T08", "Ethernet", 50, 5);
        s.add_usage("2026-12-10T08", "Ethernet", 50, 5);
        s.add_usage("2026-12-10T09", "Wi-Fi", 7, 1);
        s.add_usage("2026-12-10T09", "Wi-Fi", 0, 0);
        assert_eq!(s.usage.len(), 3);
        let d = s.by_day("2026-12-10");
        assert_eq!(d.get("2026-12-10"), Some(&(107, 11)));
        assert_eq!(d.len(), 1);
        assert_eq!(s.by_hour("2026-12-10")[8], (100, 10));
        assert_eq!(s.by_adapter("2026-12-01")[0], ("Ethernet".to_string(), 200, 20));
        s.events.push(Event { t: "2026-09-01T10:00:00".into(), kind: Kind::Test, title: "x".into(), ok: true, detail: String::new() });
        s.prune("2026-12-10");
        assert_eq!(s.usage.len(), 2);
        assert!(s.events.is_empty());
    }

    #[test]
    fn json_round_trip() {
        let s = demo();
        let back: Store = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert!(serde_json::to_string(&s.events[0]).unwrap().contains(r#""kind":"test""#));
        let empty: Store = serde_json::from_str("{}").unwrap();
        assert!(empty.usage.is_empty());
    }
}
