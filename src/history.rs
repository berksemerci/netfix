//! Opt-in local history (Monitor › Usage and Monitor › History).
//!
//! Off by default. When the user turns it on, Asbrun keeps, in
//! `history.json` in its config folder ([`crate::settings::config_dir`]):
//! - hourly download / upload byte totals per adapter, counted only while
//!   Asbrun is open (no apps, sites or addresses);
//! - the reports of checks and repairs the user ran (the same text as the
//!   Activity log), except Wi-Fi scans, which list other people's networks.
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
    s
}

#[cfg(test)]
mod tests {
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
