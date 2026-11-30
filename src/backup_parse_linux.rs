//! Pure parsers for the Linux DNS/proxy backup (no I/O, compiled on every OS
//! so the tests run everywhere). Used by `platform::linux`.

use std::collections::BTreeMap;

/// Splits one `nmcli -t` line into `(field, value)` at the first unescaped
/// ':' and unescapes `\:` / `\\` in the value.
fn split_terse_pair(line: &str) -> Option<(String, String)> {
    let mut key = String::new();
    let mut value = String::new();
    let mut in_value = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        let target = if in_value { &mut value } else { &mut key };
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    target.push(n);
                }
            }
            ':' if !in_value => in_value = true,
            _ => target.push(c),
        }
    }
    in_value.then(|| (key.trim().to_string(), value.trim().to_string()))
}

/// Parses `nmcli -t -f ipv4.dns,ipv4.ignore-auto-dns connection show id X`
/// (lines "field:value") into a map. "--" values become empty.
/// Repeated fields (older nmcli: `ipv4.dns[1]:...`) are merged comma-separated
/// under the base name.
pub fn parse_nmcli_fields(out: &str) -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for line in out.lines() {
        let Some((key, value)) = split_terse_pair(line) else { continue };
        if key.is_empty() {
            continue;
        }
        let base = key.split('[').next().unwrap_or(&key).to_ascii_lowercase();
        let value = if value == "--" { String::new() } else { value };
        match map.get_mut(&base) {
            Some(v) if !value.is_empty() => {
                if !v.is_empty() {
                    v.push(',');
                }
                v.push_str(&value);
            }
            Some(_) => {}
            None => {
                map.insert(base, value);
            }
        }
    }
    map
}

/// Splits an nmcli address list ("8.8.8.8,8.8.4.4" or "8.8.8.8 8.8.4.4").
pub fn split_dns_list(s: &str) -> Vec<String> {
    s.split(|c: char| c == ',' || c.is_whitespace())
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "--")
        .map(str::to_string)
        .collect()
}

/// Normalizes nmcli's yes/no ("yes", "no", "true", "false"); `None` if unknown.
pub fn nmcli_bool(s: &str) -> Option<&'static str> {
    match s.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "on" | "1" => Some("yes"),
        "no" | "false" | "off" | "0" => Some("no"),
        _ => None,
    }
}

/// Servers from `resolvectl dns <dev>` output, e.g.
/// "Link 2 (eth0): 192.168.1.1 fe80::1%eth0" or "Global: 1.1.1.1".
pub fn parse_resolvectl_dns(out: &str) -> Vec<String> {
    let mut v = Vec::new();
    for line in out.lines() {
        let rest = match line.find("):") {
            Some(i) => &line[i + 2..],
            None => match line.split_once(':') {
                Some((head, rest)) if !head.contains(' ') || head.starts_with("Global") => rest,
                _ => continue,
            },
        };
        v.extend(rest.split_whitespace().map(str::to_string));
    }
    v
}

/// `nameserver` entries of a resolv.conf file, in order.
pub fn parse_resolv_nameservers(content: &str) -> Vec<String> {
    content
        .lines()
        .map(|l| l.split(['#', ';']).next().unwrap_or("").trim())
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            (it.next() == Some("nameserver")).then(|| it.next()).flatten().map(str::to_string)
        })
        .collect()
}

/// Strips an optional GVariant type annotation ("uint32 8080", "@as []").
fn strip_type_prefix(s: &str) -> &str {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix('@') {
        return rest.split_once(' ').map_or("", |(_, r)| r.trim());
    }
    for p in ["uint32 ", "int32 ", "uint16 ", "int16 ", "uint64 ", "int64 ", "byte "] {
        if let Some(rest) = s.strip_prefix(p) {
            return rest.trim();
        }
    }
    s
}

/// Reads one quoted GVariant string starting at `chars` (after the quote).
fn read_quoted(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, quote: char) -> String {
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            }
            c if c == quote => break,
            c => out.push(c),
        }
    }
    out
}

/// Parses a GVariant string as printed by `gsettings get` ("'manual'",
/// "\"it's\"") into its content. Unquoted text is returned trimmed.
pub fn parse_gsettings_string(s: &str) -> String {
    let s = strip_type_prefix(s);
    let mut chars = s.chars().peekable();
    match chars.next() {
        Some(q @ ('\'' | '"')) => read_quoted(&mut chars, q),
        _ => s.to_string(),
    }
}

/// Parses a GVariant integer ("8080", "uint32 8080").
pub fn parse_gsettings_int(s: &str) -> Option<i64> {
    strip_type_prefix(s).parse().ok()
}

/// Parses a GVariant string array ("['localhost', '127.0.0.0/8']", "@as []").
pub fn parse_gsettings_list(s: &str) -> Vec<String> {
    let s = strip_type_prefix(s);
    let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) else {
        return Vec::new();
    };
    let mut v = Vec::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' | '"' => v.push(read_quoted(&mut chars, c)),
            _ => {}
        }
    }
    v
}

/// "host:port" from separate values; `None` when the host is empty.
/// IPv6 literals are bracketed.
pub fn host_port(host: &str, port: Option<i64>) -> Option<String> {
    let host = host.trim();
    if host.is_empty() {
        return None;
    }
    let host = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_string() };
    Some(match port {
        Some(p) if p > 0 => format!("{host}:{p}"),
        _ => host,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nmcli_terse_fields() {
        let m = parse_nmcli_fields("ipv4.dns:8.8.8.8,8.8.4.4\nipv4.ignore-auto-dns:yes\n");
        assert_eq!(m["ipv4.dns"], "8.8.8.8,8.8.4.4");
        assert_eq!(m["ipv4.ignore-auto-dns"], "yes");
        assert_eq!(split_dns_list(&m["ipv4.dns"]), vec!["8.8.8.8", "8.8.4.4"]);
    }

    #[test]
    fn nmcli_empty_and_dashes() {
        let m = parse_nmcli_fields("ipv4.dns:\nipv4.ignore-auto-dns:no");
        assert_eq!(m["ipv4.dns"], "");
        assert!(split_dns_list(&m["ipv4.dns"]).is_empty());
        let m = parse_nmcli_fields("ipv4.dns:                               --\n");
        assert_eq!(m["ipv4.dns"], "");
    }

    #[test]
    fn nmcli_indexed_fields_merge() {
        let m = parse_nmcli_fields("IPV4.DNS[1]:1.1.1.1\nIPV4.DNS[2]:9.9.9.9\nipv4.ignore-auto-dns:no");
        assert_eq!(m["ipv4.dns"], "1.1.1.1,9.9.9.9");
    }

    #[test]
    fn nmcli_escaped_colon() {
        let m = parse_nmcli_fields(r"ipv6.dns:fe80\:\:1");
        assert_eq!(m["ipv6.dns"], "fe80::1");
    }

    #[test]
    fn nmcli_bools() {
        assert_eq!(nmcli_bool("yes"), Some("yes"));
        assert_eq!(nmcli_bool(" no "), Some("no"));
        assert_eq!(nmcli_bool("false"), Some("no"));
        assert_eq!(nmcli_bool("--"), None);
    }

    #[test]
    fn space_separated_dns() {
        assert_eq!(split_dns_list("1.1.1.1 1.0.0.1"), vec!["1.1.1.1", "1.0.0.1"]);
    }

    #[test]
    fn resolvectl_link_line() {
        assert_eq!(
            parse_resolvectl_dns("Link 2 (eth0): 192.168.1.1 fe80::1%eth0"),
            vec!["192.168.1.1", "fe80::1%eth0"]
        );
        assert_eq!(parse_resolvectl_dns("Global: 1.1.1.1\nLink 3 (wlan0):"), vec!["1.1.1.1"]);
        assert!(parse_resolvectl_dns("").is_empty());
    }

    #[test]
    fn resolv_conf_nameservers() {
        let c = "# Generated by NetworkManager\nsearch lan\nnameserver 192.168.1.1\n  nameserver   8.8.8.8 # comment\n#nameserver 9.9.9.9\noptions edns0\nnameserver\n";
        assert_eq!(parse_resolv_nameservers(c), vec!["192.168.1.1", "8.8.8.8"]);
    }

    #[test]
    fn gsettings_strings() {
        assert_eq!(parse_gsettings_string("'manual'"), "manual");
        assert_eq!(parse_gsettings_string("''"), "");
        assert_eq!(parse_gsettings_string("\"it's\""), "it's");
        assert_eq!(parse_gsettings_string(r"'a\'b'"), "a'b");
        assert_eq!(parse_gsettings_string("none"), "none");
    }

    #[test]
    fn gsettings_ints() {
        assert_eq!(parse_gsettings_int("8080"), Some(8080));
        assert_eq!(parse_gsettings_int("uint32 3128"), Some(3128));
        assert_eq!(parse_gsettings_int("x"), None);
    }

    #[test]
    fn gsettings_lists() {
        assert_eq!(
            parse_gsettings_list("['localhost', '127.0.0.0/8', '::1']"),
            vec!["localhost", "127.0.0.0/8", "::1"]
        );
        assert!(parse_gsettings_list("@as []").is_empty());
        assert!(parse_gsettings_list("[]").is_empty());
        assert_eq!(parse_gsettings_list("['a, b', \"c\"]"), vec!["a, b", "c"]);
    }

    #[test]
    fn host_port_join() {
        assert_eq!(host_port("proxy", Some(8080)).as_deref(), Some("proxy:8080"));
        assert_eq!(host_port("proxy", Some(0)).as_deref(), Some("proxy"));
        assert_eq!(host_port("", Some(8080)), None);
        assert_eq!(host_port("::1", Some(3128)).as_deref(), Some("[::1]:3128"));
    }
}
