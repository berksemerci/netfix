//! Internet speed test (Tests › Speed test, `asbrun speed`).
//!
//! Runs only when the user starts it. Requests go to Cloudflare's speed test
//! service (speed.cloudflare.com), through the system `curl`, so Asbrun
//! itself contains no network code. Nothing else is sent: unlike Cloudflare's
//! own page, the results are not reported back.
//!
//! The method (measurement sequence, timing rules, percentiles and the
//! streaming / gaming / video call ratings) is ported from Cloudflare's
//! `@cloudflare/speedtest` library, MIT License, Copyright (c) 2023
//! Cloudflare (see THIRD_PARTY_NOTICES). Packet loss isn't measured: that
//! needs a TURN relay the library leaves to the embedding site.

use anyhow::{bail, Result};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const DOWN_URL: &str = "https://speed.cloudflare.com/__down";
pub const UP_URL: &str = "https://speed.cloudflare.com/__up";

/// One step of the test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// Empty downloads; only the time to the first byte counts.
    Latency(u32),
    Down { bytes: u64, count: u32, bypass: bool },
    Up { bytes: u64, count: u32 },
}

/// The library's default sequence. Larger sizes in a direction are skipped
/// once a set's shortest request took more than [`FINISH_MS`].
pub const PLAN: &[Step] = &[
    Step::Latency(2),
    Step::Down { bytes: 100_000, count: 1, bypass: true },
    Step::Latency(20),
    Step::Down { bytes: 100_000, count: 9, bypass: false },
    Step::Latency(2),
    Step::Down { bytes: 1_000_000, count: 8, bypass: false },
    Step::Latency(2),
    Step::Up { bytes: 100_000, count: 8 },
    Step::Latency(2),
    Step::Up { bytes: 1_000_000, count: 6 },
    Step::Latency(2),
    Step::Down { bytes: 10_000_000, count: 6, bypass: false },
    Step::Latency(2),
    Step::Up { bytes: 10_000_000, count: 4 },
    Step::Latency(2),
    Step::Down { bytes: 25_000_000, count: 4, bypass: false },
    Step::Latency(2),
    Step::Up { bytes: 25_000_000, count: 4 },
    Step::Latency(2),
    Step::Down { bytes: 100_000_000, count: 3, bypass: false },
    Step::Latency(2),
    Step::Up { bytes: 50_000_000, count: 3 },
    Step::Latency(2),
    Step::Down { bytes: 250_000_000, count: 2, bypass: false },
];

const FINISH_MS: f64 = 1000.0;
const MIN_REQUEST_MS: f64 = 10.0;
const LOADED_MIN_MS: f64 = 250.0;
const LOADED_MAX_POINTS: usize = 20;
const LOADED_EVERY: Duration = Duration::from_millis(400);
const HEADER_FRACTION: f64 = 0.005;
const LATENCY_PERCENTILE: f64 = 0.5;
const BANDWIDTH_PERCENTILE: f64 = 0.9;

/// Which part of the test is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Latency,
    Download,
    Upload,
}

/// One download or upload request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub bytes: u64,
    pub bps: f64,
    pub ms: f64,
}

/// A latency sample taken while a download or upload set was running.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loaded {
    /// Size of the set it was taken during.
    pub bytes: u64,
    pub ms: f64,
}

/// Everything measured so far.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Results {
    pub latency: Vec<f64>,
    pub down: Vec<Point>,
    pub up: Vec<Point>,
    pub down_loaded: Vec<Loaded>,
    pub up_loaded: Vec<Loaded>,
    /// Cloudflare location code (IATA airport code), e.g. "FRA".
    pub colo: Option<String>,
    /// Bytes sent and received by the test.
    pub bytes_used: u64,
    pub phase: Option<Phase>,
    /// Rough progress, 0.0–1.0.
    pub progress: f32,
}

impl Results {
    pub fn latency_ms(&self) -> Option<f64> {
        (!self.latency.is_empty()).then(|| percentile(&self.latency, LATENCY_PERCENTILE))
    }
    pub fn jitter_ms(&self) -> Option<f64> {
        jitter(&self.latency)
    }
    pub fn download_bps(&self) -> Option<f64> {
        bandwidth(&self.down)
    }
    pub fn upload_bps(&self) -> Option<f64> {
        bandwidth(&self.up)
    }
    pub fn down_loaded_ms(&self) -> Option<f64> {
        loaded(&self.down_loaded, &self.down)
    }
    pub fn up_loaded_ms(&self) -> Option<f64> {
        loaded(&self.up_loaded, &self.up)
    }
}

/// Value at `p` (0–1) with linear interpolation, as the library computes it.
pub fn percentile(vals: &[f64], p: f64) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let idx = (v.len() - 1) as f64 * p;
    let (lo, hi) = (idx.floor() as usize, idx.ceil() as usize);
    v[lo] + (v[hi] - v[lo]) * (idx - lo as f64)
}

/// Mean absolute difference between consecutive samples.
pub fn jitter(vals: &[f64]) -> Option<f64> {
    (vals.len() >= 2).then(|| vals.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (vals.len() - 1) as f64)
}

fn bandwidth(points: &[Point]) -> Option<f64> {
    let v: Vec<f64> = points.iter().filter(|p| p.ms >= MIN_REQUEST_MS && p.bps > 0.0).map(|p| p.bps).collect();
    (!v.is_empty()).then(|| percentile(&v, BANDWIDTH_PERCENTILE))
}

/// Median of the last loaded samples, from sets that kept the line busy
/// (every request of the set took at least [`LOADED_MIN_MS`]).
fn loaded(samples: &[Loaded], points: &[Point]) -> Option<f64> {
    let busy = |bytes: u64| {
        let ms: Vec<f64> = points.iter().filter(|p| p.bytes == bytes).map(|p| p.ms).collect();
        !ms.is_empty() && ms.iter().all(|m| *m >= LOADED_MIN_MS)
    };
    let mut v: Vec<f64> = samples.iter().filter(|s| busy(s.bytes)).map(|s| s.ms).collect();
    if v.len() > LOADED_MAX_POINTS {
        v.drain(..v.len() - LOADED_MAX_POINTS);
    }
    (!v.is_empty()).then(|| percentile(&v, LATENCY_PERCENTILE))
}

// ------------------------------------------------------------------ ratings

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Experience {
    Streaming,
    Gaming,
    VideoCalls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Bad,
    Poor,
    Average,
    Good,
    Great,
}

impl Experience {
    pub fn name(self) -> &'static str {
        match self {
            Experience::Streaming => crate::ts("Video streaming", "Video izleme"),
            Experience::Gaming => crate::ts("Online gaming", "Çevrim içi oyun"),
            Experience::VideoCalls => crate::ts("Video calls", "Görüntülü arama"),
        }
    }
}

impl Grade {
    pub fn name(self) -> &'static str {
        match self {
            Grade::Bad => crate::ts("Bad", "Kötü"),
            Grade::Poor => crate::ts("Poor", "Zayıf"),
            Grade::Average => crate::ts("Average", "Orta"),
            Grade::Good => crate::ts("Good", "İyi"),
            Grade::Great => crate::ts("Great", "Çok iyi"),
        }
    }
}

/// `range[i]` for the first threshold `value` is below (the library's scaleThreshold).
fn scale(value: f64, domain: &[f64], range: &[i32]) -> i32 {
    range[domain.iter().take_while(|d| value >= **d).count()]
}

/// The library's AIM ratings. Packet loss counts as 0 points (not measured);
/// an experience whose inputs are missing is left out.
pub fn ratings(r: &Results) -> Vec<(Experience, Grade)> {
    let ms = [10.0, 20.0, 50.0, 100.0, 500.0];
    let ms_pts = [20, 10, 5, 0, -10, -20];
    let bps = [1e6, 10e6, 50e6, 100e6];
    let bps_pts = [0, 5, 10, 20, 30];
    let latency = r.latency_ms();
    let lat = latency.map(|v| scale(v, &ms, &ms_pts));
    let jit = r.jitter_ms().map(|v| scale(v, &[10.0, 20.0, 100.0, 500.0], &[10, 5, 0, -10, -20]));
    let down = r.download_bps().map(|v| scale(v, &bps, &bps_pts));
    let loaded = match (r.down_loaded_ms(), r.up_loaded_ms()) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    let increase = latency.zip(loaded).map(|(l, x)| scale(x - l, &ms, &ms_pts));
    let defs: [(Experience, Vec<Option<i32>>, [f64; 4]); 3] = [
        (Experience::Streaming, vec![lat, down, increase], [15.0, 20.0, 40.0, 60.0]),
        (Experience::Gaming, vec![lat, increase], [5.0, 15.0, 25.0, 30.0]),
        (Experience::VideoCalls, vec![lat, jit, increase], [5.0, 15.0, 25.0, 40.0]),
    ];
    let grades = [Grade::Bad, Grade::Poor, Grade::Average, Grade::Good, Grade::Great];
    defs.into_iter()
        .filter_map(|(e, inputs, thresholds)| {
            let pts: Option<Vec<i32>> = inputs.into_iter().collect();
            let sum = pts?.iter().sum::<i32>().max(0) as f64;
            Some((e, grades[thresholds.iter().take_while(|t| sum >= **t).count()]))
        })
        .collect()
}

// ------------------------------------------------------------------ curl output

/// One finished request, from `curl -D - -w ...` output.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Transfer {
    pub code: u16,
    /// Seconds from start until the request is sent (DNS, TCP, TLS done).
    pub pre: f64,
    /// Seconds until the first response byte.
    pub first: f64,
    pub total: f64,
    pub size_down: u64,
    pub size_header: u64,
    /// Server processing time from the `Server-Timing` header, ms.
    pub server_ms: Option<f64>,
    pub colo: Option<String>,
}

impl Transfer {
    /// Time from sending the request to the first byte, minus the server's own time.
    pub fn ping_ms(&self) -> f64 {
        ((self.first - self.pre) * 1000.0 - self.server_ms.unwrap_or(0.0)).max(0.0)
    }
    /// Download request: duration and speed (bits/s, headers included).
    pub fn download(&self, bytes: u64) -> Point {
        let ms = (self.total - self.pre) * 1000.0 - self.server_ms.unwrap_or(0.0);
        let size = if self.size_down > 0 { (self.size_down + self.size_header) as f64 } else { bytes as f64 * (1.0 + HEADER_FRACTION) };
        Point { bytes, ms, bps: if ms > 0.0 { size * 8.0 / (ms / 1000.0) } else { 0.0 } }
    }
    /// Upload request: time until the server answered.
    pub fn upload(&self, bytes: u64) -> Point {
        let ms = (self.first - self.pre) * 1000.0;
        Point { bytes, ms, bps: if ms > 0.0 { bytes as f64 * (1.0 + HEADER_FRACTION) * 8.0 / (ms / 1000.0) } else { 0.0 } }
    }
}

/// The `-w` format; one line per request, after its headers.
pub const WRITE_OUT: &str = "\\n##W %{http_code} %{time_pretransfer} %{time_starttransfer} %{time_total} %{size_download} %{size_header}\\n";

/// Server time from `Server-Timing` values (the library's cfGetServerTime):
/// `cfRequestDuration` if present, otherwise the sum of `cfSpeed*` entries.
pub fn server_time(values: &[String]) -> Option<f64> {
    let entries: Vec<(String, f64)> = values
        .iter()
        .flat_map(|v| v.split(','))
        .filter_map(|e| {
            let mut parts = e.split(';').map(str::trim);
            let name = parts.next()?.to_ascii_lowercase();
            let dur = parts.find_map(|p| p.strip_prefix("dur=").or_else(|| p.strip_prefix("DUR=")))?.parse::<f64>().ok()?;
            Some((name, dur))
        })
        .collect();
    let req = entries.iter().find(|(n, _)| matches!(n.as_str(), "cfreqdur" | "cfrequestdur" | "cfreqduration" | "cfrequestduration")).map(|(_, d)| *d);
    if let Some(d) = req.filter(|d| *d > 0.01) {
        return Some(d);
    }
    let sum: f64 = entries.iter().filter(|(n, _)| n.starts_with("cfspeed")).map(|(_, d)| d).sum();
    (sum > 0.01).then_some(sum)
}

/// Collects header lines and `##W` lines into transfers.
#[derive(Default)]
pub struct Collector {
    timing: Vec<String>,
    colo: Option<String>,
}

impl Collector {
    pub fn feed(&mut self, line: &str) -> Option<Transfer> {
        let line = line.trim_end_matches(['\r', '\n']);
        if let Some(rest) = line.strip_prefix("##W ") {
            let f: Vec<&str> = rest.split_whitespace().collect();
            let num = |i: usize| f.get(i).and_then(|s| s.parse::<f64>().ok());
            let t = Transfer {
                code: f.first().and_then(|s| s.parse().ok()).unwrap_or(0),
                pre: num(1)?,
                first: num(2)?,
                total: num(3)?,
                size_down: num(4)? as u64,
                size_header: num(5)? as u64,
                server_ms: server_time(&self.timing),
                colo: self.colo.take(),
            };
            self.timing.clear();
            return Some(t);
        }
        if line.starts_with("HTTP/") {
            // A new response (or an interim 1xx): its own headers follow.
            self.timing.clear();
        } else if let Some((k, v)) = line.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "server-timing" {
                self.timing.push(v.to_string());
            } else if (k == "colo" || k == "cf-meta-colo") && v.len() <= 5 && !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphabetic()) {
                self.colo = Some(v.to_ascii_uppercase());
            }
        }
        None
    }
}

// ------------------------------------------------------------------ running

fn curl_path() -> Option<PathBuf> {
    if cfg!(windows) {
        // Absolute path: Asbrun runs elevated, so don't search PATH.
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        Some(root.join(r"System32\curl.exe")).filter(|p| p.exists())
    } else {
        ["/usr/bin/curl", "/bin/curl", "/usr/local/bin/curl"].iter().map(PathBuf::from).find(|p| p.exists())
    }
}

const NULL_DEVICE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// Runs one curl process for `count` requests of `bytes` (upload from
/// `body` when given); `on` gets each finished request.
fn curl(curl: &Path, bytes: u64, count: u32, body: Option<&Path>, cancel: &AtomicBool, on: &mut dyn FnMut(Transfer)) -> Result<()> {
    let mut args: Vec<String> = ["-s", "--connect-timeout", "10", "-m", "60", "-D", "-", "-w", WRITE_OUT].iter().map(|s| s.to_string()).collect();
    if let Some(b) = body {
        // No `Expect: 100-continue` (curl adds it for bodies over 1 MB): the
        // interim 100 reply would end the timing before the body is sent.
        args.extend(["--data-binary".into(), format!("@{}", b.display()), "-H".into(), "Content-Type: text/plain;charset=UTF-8".into(), "-H".into(), "Expect:".into()]);
    }
    let url = format!("{}?bytes={bytes}", if body.is_some() { UP_URL } else { DOWN_URL });
    for _ in 0..count {
        args.extend(["-o".into(), NULL_DEVICE.into(), url.clone()]);
    }
    let mut child = crate::cmd::command(&curl.to_string_lossy())
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| anyhow::anyhow!(t!("Couldn't run curl: {e}", "curl çalıştırılamadı: {e}")))?;
    let mut col = Collector::default();
    let mut limited = false;
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            if cancelled(cancel) {
                break;
            }
            if let Some(t) = col.feed(&line) {
                if t.code == 429 {
                    limited = true;
                    break;
                }
                on(t);
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    if limited {
        bail!(
            "{}",
            crate::ts(
                "Cloudflare is limiting speed tests from this connection right now. Try again later.",
                "Cloudflare şu anda bu bağlantıdan yapılan hız testlerini sınırlıyor. Daha sonra yeniden deneyin."
            )
        );
    }
    Ok(())
}

fn cancelled(c: &AtomicBool) -> bool {
    c.load(Ordering::Relaxed)
}

/// Upload body: `bytes` ASCII zeros in a new temporary file (removed on drop).
struct Body(PathBuf);

impl Body {
    fn new(bytes: u64) -> Result<Body> {
        let path = std::env::temp_dir().join(format!("asbrun-speedtest-{}-{bytes}.bin", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
        let chunk = vec![b'0'; 1 << 20];
        let mut left = bytes;
        while left > 0 {
            let n = left.min(chunk.len() as u64) as usize;
            f.write_all(&chunk[..n])?;
            left -= n as u64;
        }
        Ok(Body(path))
    }
}

impl Drop for Body {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Pings every [`LOADED_EVERY`] on its own curl until `stop` is set.
fn loaded_pings(curl_bin: PathBuf, stop: Arc<AtomicBool>, out: Arc<Mutex<Vec<f64>>>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            let started = Instant::now();
            let _ = curl(&curl_bin, 0, 1, None, &stop, &mut |t| {
                if t.code == 200 {
                    out.lock().unwrap_or_else(|e| e.into_inner()).push(t.ping_ms());
                }
            });
            let wait = LOADED_EVERY.saturating_sub(started.elapsed());
            let until = Instant::now() + wait;
            while Instant::now() < until && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    })
}

/// Runs the test; `on` is called after every request with the results so
/// far. Stops early when `cancel` is set (results so far are returned).
pub fn run(cancel: &AtomicBool, on: &mut dyn FnMut(&Results)) -> Result<Results> {
    let Some(curl_bin) = curl_path() else {
        bail!("{}", crate::ts("curl isn't installed. Install it to run the speed test.", "curl kurulu değil. Hız testi için curl'ü kurun."));
    };
    let mut r = Results::default();
    let (mut down_done, mut up_done) = (false, false);
    let total = PLAN.len() as f32;
    for (i, step) in PLAN.iter().enumerate() {
        if cancelled(cancel) {
            break;
        }
        r.progress = i as f32 / total;
        match *step {
            Step::Latency(n) => {
                r.phase.get_or_insert(Phase::Latency);
                curl(&curl_bin, 0, n, None, cancel, &mut |t| {
                    if t.code == 200 {
                        r.latency.push(t.ping_ms());
                        r.bytes_used += t.size_down + t.size_header;
                        if r.colo.is_none() {
                            r.colo = t.colo.clone();
                        }
                        on(&r);
                    }
                })?;
            }
            Step::Down { bytes, count, bypass } if !down_done => {
                r.phase = Some(Phase::Download);
                let finished = set(&curl_bin, &mut r, Phase::Download, bytes, count, None, cancel, on)?;
                down_done = finished && !bypass;
            }
            Step::Up { bytes, count } if !up_done => {
                r.phase = Some(Phase::Upload);
                let body = Body::new(bytes)?;
                up_done = set(&curl_bin, &mut r, Phase::Upload, bytes, count, Some(&body.0), cancel, on)?;
            }
            _ => {}
        }
        if down_done && up_done {
            break;
        }
    }
    r.phase = None;
    r.progress = 1.0;
    if r.latency.is_empty() && r.down.is_empty() && !cancelled(cancel) {
        bail!("{}", crate::ts("Couldn't reach speed.cloudflare.com. Check the internet connection.", "speed.cloudflare.com'a ulaşılamadı. İnternet bağlantısını kontrol edin."));
    }
    Ok(r)
}

/// One download or upload set, with loaded latency alongside. Returns true
/// when the shortest request took longer than [`FINISH_MS`].
#[allow(clippy::too_many_arguments)]
fn set(curl_bin: &Path, r: &mut Results, phase: Phase, bytes: u64, count: u32, body: Option<&Path>, cancel: &AtomicBool, on: &mut dyn FnMut(&Results)) -> Result<bool> {
    let stop = Arc::new(AtomicBool::new(false));
    let pings = Arc::new(Mutex::new(Vec::new()));
    let pinger = loaded_pings(curl_bin.to_path_buf(), stop.clone(), pings.clone());
    let mut shortest = f64::INFINITY;
    let mut timed_out = false;
    let res = curl(curl_bin, bytes, count, body, cancel, &mut |t| {
        if t.code != 200 {
            timed_out = true;
            return;
        }
        let p = if phase == Phase::Download { t.download(bytes) } else { t.upload(bytes) };
        shortest = shortest.min(p.ms);
        r.bytes_used += if phase == Phase::Download { t.size_down + t.size_header } else { bytes };
        if phase == Phase::Download { r.down.push(p) } else { r.up.push(p) }
        on(r);
    });
    stop.store(true, Ordering::Relaxed);
    let _ = pinger.join();
    let got: Vec<Loaded> = pings.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|ms| Loaded { bytes, ms: *ms }).collect();
    if phase == Phase::Download { r.down_loaded.extend(got) } else { r.up_loaded.extend(got) }
    res?;
    // A failed or timed-out request (slow line): don't try larger sizes.
    Ok(timed_out || shortest > FINISH_MS)
}

// ------------------------------------------------------------------ text

/// "438" / "47.6" / "3.25" (Mbit/s).
pub fn fmt_mbps(bps: f64) -> String {
    let m = bps / 1e6;
    if m >= 100.0 {
        format!("{m:.0}")
    } else if m >= 10.0 {
        format!("{m:.1}")
    } else {
        format!("{m:.2}")
    }
}

pub fn fmt_ms(ms: f64) -> String {
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

pub fn fmt_bytes(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.2} GB", b / 1e9)
    } else {
        format!("{:.0} MB", b / 1e6)
    }
}

/// Plain-text summary (activity log, CLI).
pub fn report(r: &Results) -> String {
    let dash = || "—".to_string();
    let mbps = |v: Option<f64>| v.map(|b| format!("{} Mbit/s", fmt_mbps(b))).unwrap_or_else(dash);
    let ms = |v: Option<f64>| v.map(fmt_ms).unwrap_or_else(dash);
    let mut out = String::new();
    let mut line = |k: &str, v: String| out.push_str(&format!("  {k:<28} {v}\n"));
    line(crate::ts("Download", "İndirme"), mbps(r.download_bps()));
    line(crate::ts("Upload", "Yükleme"), mbps(r.upload_bps()));
    line(crate::ts("Latency (idle)", "Gecikme (boşta)"), ms(r.latency_ms()));
    line(crate::ts("Jitter", "Dalgalanma"), ms(r.jitter_ms()));
    line(crate::ts("Latency while downloading", "İndirme sırasında gecikme"), ms(r.down_loaded_ms()));
    line(crate::ts("Latency while uploading", "Yükleme sırasında gecikme"), ms(r.up_loaded_ms()));
    for (e, g) in ratings(r) {
        line(e.name(), g.name().to_string());
    }
    let server = r.colo.as_deref().map(|c| format!("Cloudflare {c}")).unwrap_or_else(|| "Cloudflare".into());
    line(crate::ts("Server", "Sunucu"), server);
    line(crate::ts("Data used", "Kullanılan veri"), fmt_bytes(r.bytes_used));
    out
}

/// Sample results for screenshots and demos.
pub fn demo() -> Results {
    let latency = vec![9.1, 8.7, 9.4, 10.2, 8.9, 9.0, 11.3, 8.8, 9.2, 9.6, 8.6, 9.9, 10.4, 9.1, 8.9, 9.3, 12.0, 9.0, 8.8, 9.5];
    let mut r = Results { latency, colo: Some("IST".into()), bytes_used: 486_000_000, ..Default::default() };
    for (i, mb) in [431.0, 445.0, 438.0, 452.0, 440.0, 436.0].iter().enumerate() {
        r.down.push(Point { bytes: 25_000_000, bps: mb * 1e6, ms: 450.0 + i as f64 });
    }
    for mb in [46.8, 47.9, 47.2, 48.1] {
        r.up.push(Point { bytes: 10_000_000, bps: mb * 1e6, ms: 1700.0 });
    }
    r.down_loaded = [22.0, 25.0, 24.0, 23.0, 26.0].iter().map(|ms| Loaded { bytes: 25_000_000, ms: *ms }).collect();
    r.up_loaded = [58.0, 63.0, 61.0, 60.0, 64.0].iter().map(|ms| Loaded { bytes: 10_000_000, ms: *ms }).collect();
    r.progress = 1.0;
    r
}


/// Saves a finished test to History, if saving is on. Only the connection
/// type of the adapter carrying internet traffic is kept ("ethernet",
/// "wifi" or "other"), never the network name or an address.
pub fn save_to_history(r: &Results) {
    if !crate::history::enabled() {
        return;
    }
    use crate::adapters::Kind;
    let link = match crate::adapters::read().ok().and_then(|l| l.into_iter().find(|a| a.in_use())).map(|a| a.kind) {
        Some(Kind::Ethernet) => "ethernet",
        Some(Kind::Wifi) => "wifi",
        _ => "other",
    };
    crate::history::add_speed(crate::history::Speed {
        t: crate::history::now_time(),
        link: link.into(),
        down: r.download_bps(),
        up: r.upload_bps(),
        latency: r.latency_ms(),
        jitter: r.jitter_ms(),
        colo: r.colo.clone(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_matches_library() {
        assert_eq!(percentile(&[], 0.5), 0.0);
        assert_eq!(percentile(&[3.0, 1.0, 2.0], 0.5), 2.0);
        assert_eq!(percentile(&[1.0, 2.0, 3.0, 4.0], 0.5), 2.5);
        assert!((percentile(&[10.0, 20.0, 30.0, 40.0, 50.0], 0.9) - 46.0).abs() < 1e-9);
    }

    #[test]
    fn jitter_is_mean_delta() {
        assert_eq!(jitter(&[10.0]), None);
        assert_eq!(jitter(&[10.0, 12.0, 11.0]), Some(1.5));
    }

    #[test]
    fn server_timing() {
        assert_eq!(server_time(&["cfSpeedEdge;dur=8, cfSpeedWorker;dur=37".into()]), Some(45.0));
        assert_eq!(server_time(&["cfRequestDuration;dur=12.5".into(), "cfSpeedEdge;dur=8".into()]), Some(12.5));
        assert_eq!(server_time(&["cfL4;desc=\"?proto=TCP&rtt=36507\"".into()]), None);
        assert_eq!(server_time(&[]), None);
    }

    #[test]
    fn collects_transfers() {
        let out = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\ncolo: FRA\r\nServer-Timing: cfSpeedEdge;dur=8, cfSpeedWorker;dur=37\r\nserver-timing: cfL4;desc=\"x\"\r\n\r\n\n##W 200 0.186389 0.274291 0.274339 0 1329\nHTTP/1.1 200 OK\r\n\r\n\n##W 200 0.000100 0.040100 0.050100 100000 300\n";
        let mut c = Collector::default();
        let got: Vec<Transfer> = out.lines().filter_map(|l| c.feed(l)).collect();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].colo.as_deref(), Some("FRA"));
        assert_eq!(got[0].server_ms, Some(45.0));
        assert!((got[0].ping_ms() - 42.902).abs() < 0.01);
        assert_eq!(got[1].colo, None);
        assert_eq!(got[1].server_ms, None);
        let p = got[1].download(100_000);
        assert!((p.ms - 50.0).abs() < 1e-6);
        assert!((p.bps - 100_300.0 * 8.0 / 0.05).abs() < 1.0);
        let u = got[1].upload(100_000);
        assert!((u.ms - 40.0).abs() < 1e-6);
    }

    #[test]
    fn bad_writeout_lines_are_ignored() {
        let mut c = Collector::default();
        assert_eq!(c.feed("##W 000"), None);
        assert_eq!(c.feed("colo: <script>"), None);
        assert_eq!(c.feed("##W 200 0.1 0.2 0.3 0 10").unwrap().colo, None);
    }

    #[test]
    fn bandwidth_skips_short_requests() {
        let pts = [Point { bytes: 1, bps: 1e9, ms: 5.0 }, Point { bytes: 1, bps: 100e6, ms: 50.0 }];
        assert_eq!(bandwidth(&pts), Some(100e6));
    }

    #[test]
    fn loaded_latency_needs_busy_sets() {
        let down = [Point { bytes: 1_000_000, bps: 1.0, ms: 100.0 }, Point { bytes: 10_000_000, bps: 1.0, ms: 300.0 }];
        let samples = [Loaded { bytes: 1_000_000, ms: 90.0 }, Loaded { bytes: 10_000_000, ms: 30.0 }, Loaded { bytes: 10_000_000, ms: 40.0 }];
        assert_eq!(loaded(&samples, &down), Some(35.0));
        assert_eq!(loaded(&samples[..1], &down), None);
    }

    #[test]
    fn demo_ratings() {
        let r = demo();
        assert_eq!(r.latency_ms().map(|v| v.round()), Some(9.0));
        let g = ratings(&r);
        assert_eq!(g.len(), 3);
        // latency 20 + download 30 + loaded increase (≈52 ms → 0) = 50 → good.
        assert_eq!(g[0], (Experience::Streaming, Grade::Good));
        // latency 20 + 0 = 20 → average.
        assert_eq!(g[1], (Experience::Gaming, Grade::Average));
        // latency 20 + jitter 10 + 0 = 30 → good.
        assert_eq!(g[2], (Experience::VideoCalls, Grade::Good));
    }

    #[test]
    fn ratings_need_inputs() {
        assert!(ratings(&Results::default()).is_empty());
    }

    #[test]
    fn scale_threshold() {
        assert_eq!(scale(5.0, &[10.0, 20.0], &[2, 1, 0]), 2);
        assert_eq!(scale(10.0, &[10.0, 20.0], &[2, 1, 0]), 1);
        assert_eq!(scale(99.0, &[10.0, 20.0], &[2, 1, 0]), 0);
    }

    /// Sends two empty requests, one 100 kB download and one 2 MB upload
    /// to speed.cloudflare.com. Run by hand: `cargo test -- --ignored live_small`.
    #[test]
    #[ignore]
    fn live_small_requests() {
        let bin = curl_path().expect("curl");
        let cancel = AtomicBool::new(false);
        let mut got = Vec::new();
        curl(&bin, 0, 2, None, &cancel, &mut |t| got.push(t)).unwrap();
        curl(&bin, 100_000, 1, None, &cancel, &mut |t| got.push(t)).unwrap();
        // Over 1 MB, where curl would otherwise send `Expect: 100-continue`.
        let body = Body::new(2_000_000).unwrap();
        curl(&bin, 2_000_000, 1, Some(&body.0), &cancel, &mut |t| got.push(t)).unwrap();
        assert_eq!(got.len(), 4, "{got:?}");
        assert!(got.iter().all(|t| t.code == 200), "{got:?}");
        assert!(got[0].colo.is_some());
        assert!(got[2].size_down >= 100_000);
        for (i, t) in got.iter().enumerate() {
            println!("{i}: ping {:.1} ms, server {:?} ms, down {:.1} Mbit/s, up {:.1} Mbit/s", t.ping_ms(), t.server_ms, t.download(100_000).bps / 1e6, t.upload(2_000_000).bps / 1e6);
        }
    }

    #[test]
    fn formats() {
        assert_eq!(fmt_mbps(438.4e6), "438");
        assert_eq!(fmt_mbps(47.62e6), "47.6");
        assert_eq!(fmt_mbps(3.254e6), "3.25");
        assert_eq!(fmt_ms(9.04), "9.0 ms");
        assert_eq!(fmt_ms(24.4), "24 ms");
    }
}
