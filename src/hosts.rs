//! The hosts file (Configure › Hosts file, `asbrun hosts`).
//!
//! Edits keep the file as it is except for the lines the user changed:
//! comments, blank lines and lines Asbrun doesn't recognise are written back
//! byte for byte, and the original line ending style and byte order mark are
//! kept. That holds for files that aren't UTF-8 too (a comment in an old code
//! page): bytes that aren't UTF-8 are carried through as private-use
//! characters ([`decode`]) and turned back into the same bytes on save. An entry the
//! user turns off is commented out with an `#asbrun-off ` prefix, so it can
//! be turned on again; ordinary comments are never treated as entries.
//!
//! Saving copies the original file once (`hosts.asbrun-original`, next to
//! it), writes a temporary file in the same folder and renames it over the
//! hosts file, so an interrupted write can't leave a half-written file.

use anyhow::{bail, Context, Result};
use std::net::IpAddr;
use std::path::{Path, PathBuf};

/// Prefix of an entry Asbrun turned off.
pub const OFF: &str = "#asbrun-off ";

/// The system hosts file.
pub fn path() -> PathBuf {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        root.join(r"System32\drivers\etc\hosts")
    } else {
        PathBuf::from("/etc/hosts")
    }
}

/// Where the original file is copied before Asbrun's first save.
pub fn backup_path(hosts: &Path) -> PathBuf {
    hosts.with_file_name("hosts.asbrun-original")
}

/// One line of the file.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Entry(Entry),
    /// Comment, blank or unrecognised line, kept as is.
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub enabled: bool,
    pub ip: String,
    pub names: Vec<String>,
    /// Trailing `# comment`, without the `#`.
    pub comment: Option<String>,
    /// The line as read; `None` once changed (then it is rebuilt on save).
    raw: Option<String>,
}

impl Entry {
    pub fn new(ip: &str, name: &str) -> Entry {
        Entry { enabled: true, ip: ip.to_string(), names: vec![name.to_string()], comment: None, raw: None }
    }

    /// Part of the operating system's own setup (localhost and friends):
    /// shown, but not editable.
    pub fn is_system(&self) -> bool {
        self.names.iter().any(|n| {
            let n = n.to_ascii_lowercase();
            n == "localhost"
                || n.starts_with("localhost.")
                || n.starts_with("ip6-")
                || n == "broadcasthost"
                || n == "localhost6"
                || n == "localhost4"
        }) || self.ip == "255.255.255.255"
            || (self.ip.starts_with("127.0.1.") && self.names.len() <= 2) // Debian/Ubuntu: own host name
    }

    /// Sends the names nowhere (0.0.0.0, ::, or loopback for a non-local name).
    pub fn is_block(&self) -> bool {
        matches!(self.ip.as_str(), "0.0.0.0" | "::" | "127.0.0.1" | "::1") && !self.is_system()
    }

    fn render(&self) -> String {
        if let Some(raw) = &self.raw {
            return raw.clone();
        }
        let mut s = format!("{}\t{}", self.ip, self.names.join(" "));
        if let Some(c) = &self.comment {
            s.push_str(&format!("\t#{c}"));
        }
        if self.enabled {
            s
        } else {
            format!("{OFF}{s}")
        }
    }
}

/// The parsed file.
#[derive(Debug, Clone, PartialEq)]
pub struct Hosts {
    pub lines: Vec<Line>,
    bom: bool,
    crlf: bool,
    trailing_newline: bool,
}

fn parse_entry(text: &str) -> Option<(String, Vec<String>, Option<String>)> {
    let (body, comment) = match text.split_once('#') {
        Some((b, c)) => (b, Some(c.to_string())),
        None => (text, None),
    };
    let mut words = body.split_whitespace();
    let ip = words.next()?;
    ip.parse::<IpAddr>().ok()?;
    let names: Vec<String> = words.map(String::from).collect();
    if names.is_empty() || !names.iter().all(|n| valid_name(n)) {
        return None;
    }
    Some((ip.to_string(), names, comment))
}

impl Hosts {
    pub fn parse(text: &str) -> Hosts {
        let bom = text.starts_with('\u{feff}');
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let crlf = text.contains("\r\n");
        let trailing_newline = text.ends_with('\n') || text.is_empty();
        let lines = text
            .lines()
            .map(|l| {
                let raw = l.trim_end_matches('\r');
                let (enabled, body) = match raw.strip_prefix(OFF) {
                    Some(rest) => (false, rest),
                    None if raw.trim_start().starts_with('#') => return Line::Other(raw.to_string()),
                    None => (true, raw),
                };
                match parse_entry(body) {
                    Some((ip, names, comment)) => Line::Entry(Entry { enabled, ip, names, comment, raw: Some(raw.to_string()) }),
                    None => Line::Other(raw.to_string()),
                }
            })
            .collect();
        Hosts { lines, bom, crlf, trailing_newline }
    }

    pub fn render(&self) -> String {
        let nl = if self.crlf { "\r\n" } else { "\n" };
        let mut out = self
            .lines
            .iter()
            .map(|l| match l {
                Line::Entry(e) => e.render(),
                Line::Other(s) => s.clone(),
            })
            .collect::<Vec<_>>()
            .join(nl);
        if self.trailing_newline && !self.lines.is_empty() {
            out.push_str(nl);
        }
        if self.bom {
            out.insert(0, '\u{feff}');
        }
        out
    }

    /// Indexes (into `lines`) of the entries.
    pub fn entries(&self) -> Vec<(usize, &Entry)> {
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| match l {
                Line::Entry(e) => Some((i, e)),
                Line::Other(_) => None,
            })
            .collect()
    }

    fn entry_mut(&mut self, i: usize) -> Result<&mut Entry> {
        match self.lines.get_mut(i) {
            Some(Line::Entry(e)) if !e.is_system() => Ok(e),
            Some(Line::Entry(_)) => bail!("{}", crate::ts("System entries can't be changed.", "Sistem kayıtları değiştirilemez.")),
            _ => bail!("no entry at line {i}"),
        }
    }

    /// Turns an entry on or off.
    pub fn set_enabled(&mut self, i: usize, on: bool) -> Result<()> {
        let e = self.entry_mut(i)?;
        if e.enabled != on {
            e.enabled = on;
            e.raw = None;
        }
        Ok(())
    }

    pub fn remove(&mut self, i: usize) -> Result<()> {
        self.entry_mut(i)?;
        self.lines.remove(i);
        Ok(())
    }

    /// Line indexes of the entries (not the system's own) that have `name`.
    fn with_name(&self, name: &str) -> Result<Vec<usize>> {
        let name = name.trim().trim_end_matches('.');
        let all: Vec<(usize, &Entry)> = self.entries().into_iter().filter(|(_, e)| e.names.iter().any(|n| n.eq_ignore_ascii_case(name))).collect();
        if all.is_empty() {
            bail!("{}", t!("{name} isn't in the hosts file.", "{name} hosts dosyasında yok."));
        }
        if all.iter().all(|(_, e)| e.is_system()) {
            bail!("{}", crate::ts("System entries can't be changed.", "Sistem kayıtları değiştirilemez."));
        }
        Ok(all.into_iter().filter(|(_, e)| !e.is_system()).map(|(i, _)| i).collect())
    }

    /// Turns every entry with `name` on or off (the whole line, with any
    /// other names on it). Returns how many lines changed.
    pub fn set_enabled_name(&mut self, name: &str, on: bool) -> Result<usize> {
        let mut n = 0;
        for i in self.with_name(name)? {
            if let Some(Line::Entry(e)) = self.lines.get(i) {
                if e.enabled != on {
                    n += 1;
                }
            }
            self.set_enabled(i, on)?;
        }
        Ok(n)
    }

    /// Removes `name`: a line with only that name goes; on a line with
    /// other names too, just the name is taken out. Returns how many lines
    /// changed.
    pub fn remove_name(&mut self, name: &str) -> Result<usize> {
        let idx = self.with_name(name)?;
        let name = name.trim().trim_end_matches('.');
        for &i in idx.iter().rev() {
            let e = self.entry_mut(i)?;
            if e.names.len() == 1 {
                self.lines.remove(i);
            } else {
                e.names.retain(|n| !n.eq_ignore_ascii_case(name));
                e.raw = None;
            }
        }
        Ok(idx.len())
    }

    /// Adds `ip name` at the end. Fails on invalid input or when an entry
    /// that is on already has the name.
    pub fn add(&mut self, ip: &str, name: &str) -> Result<()> {
        let (ip, name) = (ip.trim(), name.trim().trim_end_matches('.').to_ascii_lowercase());
        if !valid_name(&name) {
            bail!("{}", t!("'{name}' is not a valid name.", "'{name}' geçerli bir ad değil."));
        }
        let addr: IpAddr = ip
            .parse()
            .map_err(|_| anyhow::anyhow!(t!("'{ip}' is not a valid IP address.", "'{ip}' geçerli bir IP adresi değil.")))?;
        if self.entries().iter().any(|(_, e)| e.enabled && e.names.iter().any(|n| n.eq_ignore_ascii_case(&name))) {
            bail!("{}", t!("{name} is already in the hosts file.", "{name} hosts dosyasında zaten var."));
        }
        if name == "localhost" {
            bail!("{}", crate::ts("localhost can't be changed.", "localhost değiştirilemez."));
        }
        self.lines.push(Line::Entry(Entry::new(&addr.to_string(), &name)));
        Ok(())
    }
}

/// A host name as the hosts file accepts it (letters, digits, `-`, `_`, dots).
pub fn valid_name(n: &str) -> bool {
    let n = n.trim_end_matches('.');
    !n.is_empty()
        && n.len() <= 253
        && n.split('.').all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
        && n.parse::<IpAddr>().is_err()
}

/// First of the 256 private-use characters that stand for raw bytes.
const RAW: u32 = 0x10FF00;

/// Bytes to text without losing anything: UTF-8 stays as it is, and each
/// byte that isn't UTF-8 becomes the character `RAW + byte`. A character
/// already in that range is stored as its own four bytes the same way, so
/// [`encode`] always gives the original bytes back.
pub fn decode(bytes: &[u8]) -> String {
    let raw = |b: u8| char::from_u32(RAW + b as u32).unwrap_or('\u{fffd}');
    let mut out = String::with_capacity(bytes.len());
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            if c as u32 >= RAW {
                out.extend(c.to_string().bytes().map(raw));
            } else {
                out.push(c);
            }
        }
        out.extend(chunk.invalid().iter().map(|b| raw(*b)));
    }
    out
}

/// The reverse of [`decode`].
pub fn encode(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        match (c as u32).checked_sub(RAW) {
            Some(b) => out.push(b as u8),
            None => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    out
}

/// Reads and parses a hosts file.
pub fn load(path: &Path) -> Result<(Hosts, String)> {
    let bytes = std::fs::read(path).with_context(|| t!("Couldn't read {}", "{} okunamadı", path.display()))?;
    let text = decode(&bytes);
    Ok((Hosts::parse(&text), text))
}

/// Writes `content` to `path` safely: copies the original to
/// [`backup_path`] once, writes a temporary file next to it, keeps the
/// original permissions (Unix) and renames it into place.
/// `content` is text from [`load`] / [`Hosts::render`]; bytes that weren't
/// UTF-8 are written back as they were.
pub fn save(path: &Path, content: &str) -> Result<()> {
    let backup = backup_path(path);
    if !backup.exists() && path.exists() {
        std::fs::copy(path, &backup).with_context(|| t!("Couldn't save a copy of the original hosts file to {}", "Özgün hosts dosyasının kopyası {} konumuna kaydedilemedi", backup.display()))?;
    }
    write_atomic(path, &encode(content))
}

/// Puts the copy saved before Asbrun's first change back.
pub fn restore_original(path: &Path) -> Result<()> {
    let backup = backup_path(path);
    let bytes = std::fs::read(&backup).with_context(|| crate::ts("No original copy has been saved yet.", "Henüz özgün dosyanın kopyası kaydedilmedi."))?;
    write_atomic(path, &bytes)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_file_name("hosts.asbrun-tmp");
    std::fs::write(&tmp, bytes).with_context(|| t!("Couldn't write {}", "{} yazılamadı", tmp.display()))?;
    #[cfg(unix)]
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(anyhow::anyhow!(t!(
            "Couldn't replace the hosts file ({e}). It may be read-only, or security software may be protecting it.",
            "Hosts dosyası değiştirilemedi ({e}). Dosya salt okunur olabilir ya da bir güvenlik yazılımı onu koruyor olabilir."
        )));
    }
    Ok(())
}

/// Sample file for screenshots and demos.
pub fn demo() -> Hosts {
    Hosts::parse(
        "# Copyright (c) 1993-2009 Microsoft Corp.\r\n#\r\n# This is a sample HOSTS file used by Microsoft TCP/IP for Windows.\r\n#\r\n\
127.0.0.1\tlocalhost\r\n::1\tlocalhost\r\n\r\n\
0.0.0.0\tads.example.com\r\n192.168.1.50\tdev.myapp.test\r\n#asbrun-off 10.0.0.12\told.intranet.local\r\n0.0.0.0\ttracker.example.net\r\n",
    )
}

/// Plain-text list (CLI).
pub fn report(h: &Hosts, path: &Path) -> String {
    let mut out = format!("{}\n", path.display());
    let entries = h.entries();
    if entries.is_empty() {
        out.push_str(crate::ts("  No entries.\n", "  Kayıt yok.\n"));
    }
    let w = entries.iter().map(|(_, e)| e.ip.len()).max().unwrap_or(0);
    for (_, e) in entries {
        let state = if e.is_system() {
            crate::ts("system", "sistem")
        } else if !e.enabled {
            crate::ts("off", "kapalı")
        } else if e.is_block() {
            crate::ts("blocked", "engelli")
        } else {
            ""
        };
        out.push_str(format!("  {:<w$}  {}  {state}", e.ip, e.names.join(" ")).trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: &str = "# Copyright (c) 1993-2009 Microsoft Corp.\r\n#\r\n#      102.54.94.97     rhino.acme.com          # source server\r\n\r\n# localhost name resolution is handled within DNS itself.\r\n#\t127.0.0.1       localhost\r\n127.0.0.1 localhost\r\n0.0.0.0   ads.example.com   # added by me\r\n";

    #[test]
    fn round_trip_is_exact() {
        let h = Hosts::parse(WIN);
        assert_eq!(h.render(), WIN);
        let lf = "127.0.0.1 localhost\n::1 localhost ip6-localhost\n10.0.0.1 a.test\n";
        assert_eq!(Hosts::parse(lf).render(), lf);
        let no_nl = "127.0.0.1 localhost";
        assert_eq!(Hosts::parse(no_nl).render(), no_nl);
        assert_eq!(Hosts::parse("").render(), "");
    }

    #[test]
    fn comments_are_not_entries() {
        let h = Hosts::parse(WIN);
        let e = h.entries();
        assert_eq!(e.len(), 2, "commented examples stay comments");
        assert!(e[0].1.is_system());
        assert!(e[1].1.is_block());
        assert_eq!(e[1].1.comment.as_deref(), Some(" added by me"));
    }

    #[test]
    fn edits_touch_only_changed_lines() {
        let mut h = Hosts::parse(WIN);
        let (ads, _) = h.entries()[1];
        h.set_enabled(ads, false).unwrap();
        let out = h.render();
        assert!(out.contains("#asbrun-off 0.0.0.0\tads.example.com\t# added by me\r\n"));
        assert!(out.starts_with("# Copyright (c) 1993-2009 Microsoft Corp.\r\n#\r\n#      102.54.94.97"));
        // Off survives a save/load cycle and can be turned on again.
        let mut again = Hosts::parse(&out);
        let (i, e) = again.entries()[1];
        assert!(!e.enabled);
        again.set_enabled(i, true).unwrap();
        assert!(again.render().contains("\r\n0.0.0.0\tads.example.com\t# added by me\r\n"));

        h.add("192.168.1.50", "Dev.MyApp.test.").unwrap();
        assert!(h.render().ends_with("192.168.1.50\tdev.myapp.test\r\n"));
        assert!(h.add("10.0.0.1", "dev.myapp.test").is_err(), "duplicate");
        assert!(h.add("999.1.1.1", "x.test").is_err());
        assert!(h.add("1.2.3.4", "bad name").is_err());
        assert!(h.add("1.2.3.4", "-x.test").is_err());
        assert!(h.add("1.2.3.4", "localhost").is_err());

        let (sys, _) = h.entries()[0];
        assert!(h.set_enabled(sys, false).is_err());
        assert!(h.remove(sys).is_err());
        let (last, _) = *h.entries().last().unwrap();
        h.remove(last).unwrap();
        assert!(!h.render().contains("dev.myapp.test"));
    }

    #[test]
    fn save_and_restore_on_a_copy() {
        let dir = std::env::temp_dir().join(format!("asbrun-hosts-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hosts");
        std::fs::write(&file, WIN).unwrap();

        let (mut h, _) = load(&file).unwrap();
        h.add("0.0.0.0", "tracker.example.net").unwrap();
        save(&file, &h.render()).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("tracker.example.net"));
        assert_eq!(std::fs::read_to_string(backup_path(&file)).unwrap(), WIN);
        assert!(!dir.join("hosts.asbrun-tmp").exists());

        // A second save doesn't overwrite the original copy.
        save(&file, "127.0.0.1 localhost\r\n").unwrap();
        assert_eq!(std::fs::read_to_string(backup_path(&file)).unwrap(), WIN);

        restore_original(&file).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), WIN);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn other_encodings_survive_an_edit() {
        // Windows-1254 comment ("Türkçe"), a UTF-8 BOM, CRLF, and a real
        // character from the range used for raw bytes.
        let mut bytes = b"\xef\xbb\xbf# T\xfcrk\xe7e notlar\r\n".to_vec();
        bytes.extend_from_slice("127.0.0.1 localhost # \u{10FF41}\r\n10.0.0.5 nas.home # ofis \u{fe}\r\n".as_bytes());
        // 'þ' above is UTF-8; this line has the raw byte 0xFE.
        bytes.extend_from_slice(b"10.0.0.6 printer.home # \xfe\r\n");
        let text = decode(&bytes);
        assert_eq!(encode(&text), bytes, "decode/encode round trip");
        let mut h = Hosts::parse(&text);
        assert_eq!(encode(&h.render()), bytes, "parse/render round trip");
        h.add("0.0.0.0", "ads.example.com").unwrap();
        let (i, _) = *h.entries().iter().find(|(_, e)| e.names[0] == "printer.home").unwrap();
        h.set_enabled(i, false).unwrap();
        let out = encode(&h.render());
        assert!(out.starts_with(b"\xef\xbb\xbf# T\xfcrk\xe7e notlar\r\n127.0.0.1 localhost # "));
        assert!(out.ends_with(b"#asbrun-off 10.0.0.6\tprinter.home\t# \xfe\r\n0.0.0.0\tads.example.com\r\n"), "{}", String::from_utf8_lossy(&out));
        assert!(out.windows(4).any(|w| w == "\u{10FF41}".as_bytes()));
    }

    #[test]
    fn edits_by_name() {
        crate::i18n::set_lang(crate::Lang::En);
        let mut h = Hosts::parse("127.0.0.1 localhost\n10.0.0.5 nas.home nas\n0.0.0.0 ads.example.com\n");
        assert!(h.remove_name("localhost").is_err());
        assert!(h.set_enabled_name("missing.example", false).is_err());
        assert_eq!(h.set_enabled_name("ADS.example.com.", false).unwrap(), 1);
        assert_eq!(h.set_enabled_name("ads.example.com", false).unwrap(), 0);
        assert_eq!(h.remove_name("nas").unwrap(), 1);
        assert_eq!(h.render(), "127.0.0.1 localhost\n10.0.0.5\tnas.home\n#asbrun-off 0.0.0.0\tads.example.com\n");
        assert_eq!(h.set_enabled_name("ads.example.com", true).unwrap(), 1);
        assert_eq!(h.remove_name("ads.example.com").unwrap(), 1);
        assert_eq!(h.render(), "127.0.0.1 localhost\n10.0.0.5\tnas.home\n");
    }

    #[test]
    fn names() {
        assert!(valid_name("a.example.com"));
        assert!(valid_name("my_host"));
        assert!(!valid_name("1.2.3.4"));
        assert!(!valid_name("a..b"));
        assert!(!valid_name("a b"));
        assert!(!valid_name(""));
        let d = demo();
        assert_eq!(d.entries().len(), 6);
        assert!(report(&d, Path::new("hosts")).contains("off"));
    }
}

#[cfg(test)]
mod system_file {
    /// Read-only: the real hosts file parses and renders back unchanged.
    #[test]
    #[ignore = "reads the machine's hosts file; run with --ignored"]
    fn real_file_round_trips() {
        let path = super::path();
        let (h, text) = super::load(&path).unwrap();
        assert!(h.render() == text, "render differs from the file");
        assert!(super::encode(&text) == std::fs::read(&path).unwrap(), "bytes differ from the file");
    }
}
