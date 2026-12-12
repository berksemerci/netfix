//! The pages. Pages not built yet show what they will contain.

use crate::app::{use_ui, Page, ProbeKind, ProbeRun, WifiState};
use crate::icons::{Icon, Logo};
use asbrun::diagnose::{self, State};
use asbrun::settings::ThemeChoice;
use asbrun::wifi::{Band, ChannelScore};
use asbrun::{t, ts, Action, DnsProvider, Lang, ProxyConfig};
use crate::ui::*;

fn chevron(open: bool) -> &'static str {
    if open {
        "down"
    } else {
        "chev"
    }
}

pub fn page(p: Page) -> Element {
    match p {
        Page::Overview => rsx! { Overview {} },
        Page::Smart => rsx! { SmartRepair {} },
        Page::Report => rsx! { Report {} },
        Page::Wifi => rsx! { Wifi {} },
        Page::Adapters => rsx! { Adapters {} },
        Page::Speed => rsx! { SpeedPage {} },
        Page::Ping => rsx! { PingPage {} },
        Page::Bench => rsx! { Bench {} },
        Page::Hosts => rsx! { HostsPage {} },
        Page::Devices => rsx! { Devices {} },
        Page::Ethernet => rsx! { EthernetPage {} },
        Page::Live => rsx! { LivePage {} },
        Page::Usage => rsx! { UsagePage {} },
        Page::Apps => rsx! { AppsPage {} },
        Page::Firewall => rsx! { FirewallPage {} },
        Page::Privacy => rsx! { PrivacyPage {} },
        Page::History => rsx! { HistoryPage {} },
        Page::Dns => rsx! { Dns {} },
        Page::Proxy => rsx! { Proxy {} },
        Page::Profiles => rsx! { Profiles {} },
        Page::Activity => rsx! { Activity {} },
        Page::Settings => rsx! { Settings {} },
        Page::About => rsx! { About {} },
    }
}

// ------------------------------------------------------------------ building blocks

#[component]
fn Head(title: String, sub: String, children: Element) -> Element {
    rsx! {
        div { class: "head",
            div { class: "titles",
                h1 { "{title}" }
                p { "{sub}" }
            }
            {children}
        }
    }
}

/// Segmented tabs; `on` is the selected index.
#[component]
fn Seg(items: Vec<String>, on: usize, onpick: EventHandler<usize>) -> Element {
    rsx! {
        div { class: "seg", role: "tablist",
            for (i, label) in items.into_iter().enumerate() {
                button {
                    key: "{i}",
                    role: "tab",
                    class: if i == on { "on" } else { "" },
                    onclick: move |_| onpick.call(i),
                    "{label}"
                }
            }
        }
    }
}

#[component]
fn Mark(state: State) -> Element {
    let ui = use_ui();
    let p = ui.pal();
    match state {
        State::Ok => rsx! { span { class: "mark ok", Icon { name: "check", color: p.text.to_string(), size: 12, weight: 3.0 } } },
        State::Problem => rsx! { span { class: "mark bad", "!" } },
        State::Skipped => rsx! { span { class: "mark skip", Icon { name: "dash", color: p.faint.to_string(), size: 12, weight: 2.5 } } },
    }
}

fn btn(base: &str, off: bool) -> String {
    if off {
        format!("{base} off")
    } else {
        base.to_string()
    }
}

#[component]
fn Overview() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let busy = ui.is_busy();
    let current = ui.current.read().clone();
    let backup = ui.backup.read().clone();
    let (dns, proxy, adapters) = match &current {
        Some(Ok(s)) => (
            diagnose::describe_dns(s),
            if s.proxy.enabled { s.proxy.server.clone().unwrap_or_else(|| ts("On", "Açık").into()) } else { ts("Off", "Kapalı").into() },
            s.dns.clone(),
        ),
        Some(Err(_)) => ("—".into(), "—".into(), Vec::new()),
        None => ("…".into(), "…".into(), Vec::new()),
    };
    let saved = backup.as_ref().map(|b| b.created.clone()).unwrap_or_else(|| ts("Not yet", "Henüz yok").into());
    let quick = [
        (ts("Quick fix: flush DNS and renew IP", "Hızlı onarım: DNS temizle, IP yenile"), Some(Action::QuickFix), None),
        (ts("Flush DNS cache", "DNS önbelleğini temizle"), Some(Action::FlushDns), None),
        (ts("Renew IP address", "IP adresini yenile"), Some(Action::RenewIp), None),
        (ts("Open the network report", "Ağ raporunu aç"), None, Some(Page::Report)),
    ];
    rsx! {
        Head {
            title: Page::Overview.title().to_string(),
            sub: ts("Your connection at a glance.", "Bağlantınız tek bakışta.").to_string(),
        }
        div { class: "content",
            div { class: "stats",
                div { class: "stat",
                    div { class: "k", "DNS" }
                    div { class: "v", "{dns}" }
                    div { class: "s", {ts("All active adapters", "Tüm etkin bağdaştırıcılar")} }
                }
                div { class: "stat",
                    div { class: "k", "Proxy" }
                    div { class: "v", "{proxy}" }
                    div { class: "s", {ts("System proxy", "Sistem proxy'si")} }
                }
                div { class: "stat",
                    div { class: "k", {ts("Original settings", "Orijinal ayarlar")} }
                    div { class: "v", "{saved}" }
                    div { class: "s", {ts("Saved before the first change", "İlk değişiklikten önce kaydedilir")} }
                }
            }
            div { class: "band",
                Icon { name: "wrench", color: p.text.to_string(), size: 22 }
                div { class: "grow",
                    div { class: "t", {ts("Something not working?", "Bir şey mi çalışmıyor?")} }
                    div { class: "d", {ts("Smart repair checks the connection and fixes what it finds.", "Akıllı onarım bağlantıyı kontrol eder ve bulduğunu düzeltir.")} }
                }
                button {
                    class: btn("btn pri lg", busy),
                    onclick: move |_| {
                        ui.go(Page::Smart);
                        ui.run_checks();
                    },
                    {ts("Run smart repair", "Akıllı onarımı çalıştır")}
                }
            }
            div { class: "cols",
                div {
                    div { class: "cap", {ts("Adapters", "Bağdaştırıcılar")} }
                    div { class: "group",
                        if adapters.is_empty() {
                            div { class: "row", span { class: "val", {ts("Reading settings…", "Ayarlar okunuyor…")} } }
                        }
                        for (i, a) in adapters.iter().enumerate() {
                            div { key: "{i}", class: "row",
                                span { class: "lbl grow", "{a.interface}" }
                                span { class: "val mono",
                                    {a.servers.as_ref().filter(|s| !s.is_empty()).map(|s| s.join(", ")).unwrap_or_else(|| ts("automatic DNS", "otomatik DNS").into())}
                                }
                            }
                        }
                    }
                }
                div {
                    div { class: "cap", {ts("Quick actions", "Hızlı işlemler")} }
                    div { class: "group",
                        for (i, (label, action, target)) in quick.into_iter().enumerate() {
                            div {
                                key: "{i}",
                                class: "row click",
                                onclick: move |_| {
                                    if let Some(a) = action.clone() {
                                        ui.run(a);
                                    } else if let Some(t) = target {
                                        ui.go(t);
                                    }
                                },
                                span { class: "lbl grow", "{label}" }
                                Icon { name: "chev", color: p.faint.to_string(), size: 16 }
                            }
                        }
                    }
                }
            }
            p { class: "note", {ts("Renewing the IP address can drop the connection for a few seconds.", "IP adresini yenilemek bağlantıyı birkaç saniye kesebilir.")} }
        }
    }
}

// ------------------------------------------------------------------ Smart repair

#[component]
fn SmartRepair() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let busy = ui.is_busy();
    let checking = (ui.checking)();
    let checks = ui.checks.read().clone();
    let at = ui.checked_at.read().clone().unwrap_or_default();
    let mut fixes: Vec<Action> = Vec::new();
    for c in checks.iter().flatten() {
        if let Some(f) = &c.fix {
            if c.state == State::Problem && !fixes.contains(f) {
                fixes.push(f.clone());
            }
        }
    }
    let count = |s: State| checks.iter().flatten().filter(|c| c.state == s).count();
    let (bad, good, skip) = (count(State::Problem), count(State::Ok), count(State::Skipped));
    let n = fixes.len();
    let all = fixes.clone();
    rsx! {
        Head {
            title: Page::Smart.title().to_string(),
            sub: ts("Finds what's wrong with the connection and fixes it.", "Bağlantıdaki sorunu bulur ve düzeltir.").to_string(),
            button { class: btn("btn", busy), onclick: move |_| ui.run_checks(),
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                if checks.is_some() { {ts("Check again", "Yeniden kontrol et")} } else { {ts("Run checks", "Kontrolleri başlat")} }
            }
            if n > 0 {
                button {
                    class: btn("btn pri", busy),
                    onclick: move |_| {
                        let list = all.clone();
                        ui.job(t!("Fix {n} problems", "{n} sorunu düzelt"), move || {
                            let mut log = Vec::new();
                            for a in list {
                                let out = a.run().map_err(|e| format!("{}: {e:#}", a.title()))?;
                                log.push(format!("== {} ==\n{out}", a.title()));
                            }
                            Ok(log.join("\n\n"))
                        });
                    },
                    {t!("Fix {n} problems", "{n} sorunu düzelt")}
                }
            }
        }
        div { class: "content",
            if checking {
                div { class: "empty",
                    div { class: "t", {ts("Checking the connection…", "Bağlantı kontrol ediliyor…")} }
                    div { {ts("This takes a few seconds.", "Bu birkaç saniye sürer.")} }
                }
            } else if let Some(list) = checks {
                div { class: "caprow",
                    span { style: "flex:1;font-size:13.5px",
                        b { {t!("{bad} problems", "{bad} sorun")} }
                        span { style: "color:var(--muted)", {t!(" · {good} passed · {skip} skipped · checked {at}", " · {good} geçti · {skip} atlandı · kontrol {at}")} }
                    }
                }
                div { class: "group",
                    for (i, c) in list.into_iter().enumerate() {
                        div { key: "{i}", class: "row",
                            Mark { state: c.state }
                            span { style: "width:130px;font-size:13.5px;font-weight:600;flex:none", "{c.title}" }
                            span { class: "val grow", "{c.detail}" }
                            if let (State::Problem, Some(fix)) = (c.state, c.fix.clone()) {
                                button { class: btn("btn sm", busy), onclick: move |_| ui.run(fix.clone()), {fix_label(c.fix.as_ref())} }
                            }
                        }
                    }
                }
                p { class: "note", {ts("Fixes that change DNS or the proxy save your original settings first. Restore them under Configure › Profiles.", "DNS'i veya proxy'yi değiştiren düzeltmeler önce orijinal ayarlarınızı kaydeder. Yapılandırma › Profiller'den geri yükleyebilirsiniz.")} }
            } else {
                div { class: "empty",
                    Icon { name: "wrench", color: p.faint.to_string(), size: 30 }
                    div { class: "t", {ts("Check the connection", "Bağlantıyı kontrol edin")} }
                    div { style: "max-width:430px",
                        {t!(
                            "Asbrun connects to 1.1.1.1 and 8.8.8.8 and looks up {}. Nothing else is sent.",
                            "Asbrun 1.1.1.1 ve 8.8.8.8'e bağlanır ve {} adresini sorgular. Başka hiçbir şey gönderilmez.",
                            diagnose::LOOKUP_HOST
                        )}
                    }
                    button { class: btn("btn pri lg", busy), style: "margin-top:8px", onclick: move |_| ui.run_checks(),
                        {ts("Run checks", "Kontrolleri başlat")}
                    }
                }
            }
        }
    }
}

fn fix_label(a: Option<&Action>) -> &'static str {
    match a {
        Some(Action::SetDns(_)) => ts("Switch DNS", "DNS'i değiştir"),
        Some(Action::FlushDns) => ts("Flush", "Temizle"),
        Some(Action::RenewIp) => ts("Renew IP", "IP yenile"),
        Some(Action::ClearProxy) => ts("Turn off proxy", "Proxy'yi kapat"),
        _ => ts("Fix", "Düzelt"),
    }
}

// ------------------------------------------------------------------ Network report

#[component]
fn Report() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    use_hook(move || {
        if ui.report.peek().is_none() {
            ui.load_report();
        }
    });
    let report = ui.report.read().clone();
    let at = ui.report_at.read().clone().unwrap_or_default();
    let text = match &report {
        Some(Ok(s)) => s.clone(),
        Some(Err(e)) => e.clone(),
        None => String::new(),
    };
    let copy = text.clone();
    rsx! {
        Head {
            title: Page::Report.title().to_string(),
            sub: ts("Addresses, gateway, DNS and proxy, ready to copy.", "Adresler, ağ geçidi, DNS ve proxy; kopyalamaya hazır.").to_string(),
            button { class: "btn", onclick: move |_| ui.load_report(),
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Refresh", "Yenile")}
            }
            button { class: btn("btn", text.is_empty()), onclick: move |_| ui.copy(copy.clone()),
                Icon { name: "copy", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Copy", "Kopyala")}
            }
        }
        div { class: "content",
            if report.is_none() {
                div { class: "empty", div { class: "t", {ts("Reading the network configuration…", "Ağ yapılandırması okunuyor…")} } }
            } else {
                pre { class: "out mono", "{text}" }
                p { class: "note", {t!("Read at {at}. Share it with whoever helps you; it contains your local addresses.", "{at} itibarıyla. Size yardım eden kişiyle paylaşabilirsiniz; yerel adreslerinizi içerir.")} }
            }
        }
    }
}

// ------------------------------------------------------------------ Wi-Fi

#[component]
fn Wifi() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let mut tab = use_signal(|| 0usize);
    use_hook(move || {
        if matches!(*ui.wifi.peek(), WifiState::Idle) {
            ui.scan_wifi();
        }
    });
    let state = ui.wifi.read().clone();
    let scanning = matches!(state, WifiState::Scanning);
    let at = ui.wifi_at.read().clone();
    let tabs = vec![ts("Channels", "Kanallar").to_string(), ts("Roaming", "Dolaşım").to_string()];
    rsx! {
        Head {
            title: "Wi-Fi".to_string(),
            sub: ts("Find the clearest channel for your router.", "Modeminiz için en boş kanalı bulun.").to_string(),
            Seg { items: tabs, on: tab(), onpick: move |i| tab.set(i) }
            if let Some(at) = at {
                span { class: "note", style: "margin-bottom:9px", {t!("Scanned {at}", "Tarandı {at}")} }
            }
            button { class: btn("btn", scanning), onclick: move |_| ui.scan_wifi(),
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Scan", "Tara")}
            }
        }
        div { class: "content",
            if tab() == 1 {
                div { class: "group",
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("Wi-Fi roaming analysis", "Wi-Fi dolaşım analizi")} }
                            div { class: "sub", {ts("How your device moves between access points, and how long each switch takes.", "Cihazınızın erişim noktaları arasında nasıl geçtiği ve her geçişin ne kadar sürdüğü.")} }
                        }
                        span { class: "tag", {ts("Planned", "Planlandı")} }
                    }
                }
            } else {
                match state {
                    WifiState::Idle | WifiState::Scanning => rsx! {
                        div { class: "empty",
                            div { class: "t", {ts("Scanning nearby networks…", "Yakındaki ağlar taranıyor…")} }
                            div { {ts("This takes a few seconds.", "Bu birkaç saniye sürer.")} }
                        }
                    },
                    WifiState::NoAdapter => rsx! {
                        div { class: "empty",
                            Icon { name: "wifi", color: p.faint.to_string(), size: 30 }
                            div { class: "t", {ts("No Wi-Fi adapter found", "Wi-Fi bağdaştırıcısı bulunamadı")} }
                            div { {ts("Channel advice needs a wireless adapter that is turned on.", "Kanal önerisi için açık bir kablosuz bağdaştırıcı gerekir.")} }
                        }
                    },
                    WifiState::Error(e) => rsx! {
                        div { class: "empty",
                            div { class: "t", {ts("Wi-Fi scan failed", "Wi-Fi taraması başarısız")} }
                            div { class: "mono", style: "max-width:560px", "{e}" }
                        }
                    },
                    WifiState::Ready(scan) => rsx! { WifiResults { scan: *scan } },
                }
            }
        }
    }
}

#[component]
fn WifiResults(scan: asbrun::wifi::WifiScan) -> Element {
    let _ui = use_ui();
    let rec = asbrun::wifi::recommend(&scan);
    let mut show_all = use_signal(|| false);
    let current = rec.current.clone();
    let best_same = current.as_ref().and_then(|c| match c.band {
        Band::Ghz2_4 => rec.best_2_4.clone(),
        Band::Ghz5 => rec.best_5.clone(),
        Band::Ghz6 => None,
    });
    let (headline, big, small) = match (&current, &best_same) {
        (Some(c), Some(b)) if rec.should_switch => (
            t!("Move your router to channel {}", "Modeminizi {}. kanala alın", b.channel),
            b.channel.to_string(),
            t!("now {}", "şu an {}", c.channel),
        ),
        (Some(c), _) => (
            t!("Channel {} is a good choice", "{}. kanal iyi bir seçim", c.channel),
            c.channel.to_string(),
            c.band.label().to_string(),
        ),
        _ => (ts("Not connected over Wi-Fi", "Wi-Fi ile bağlı değilsiniz").to_string(), String::new(), String::new()),
    };
    let advice = rec.advice.join(" ");
    let cur_ch = |band: Band| current.as_ref().filter(|c| c.band == band).map(|c| c.channel);
    let (you24, best24) = (cur_ch(Band::Ghz2_4), rec.best_2_4.as_ref().map(|b| b.channel));
    let (you5, best5) = (cur_ch(Band::Ghz5), rec.best_5.as_ref().map(|b| b.channel));
    let max = rec.channels_2_4.iter().map(|c| c.score).fold(0.0f32, f32::max).max(0.01);
    let nets = scan.sorted_by_signal().into_iter().cloned().collect::<Vec<_>>();
    let total = nets.len();
    let shown: Vec<_> = if show_all() { nets } else { nets.into_iter().take(5).collect() };
    rsx! {
        div { class: "band soft",
            div { class: "grow",
                div { class: "t", "{headline}" }
                div { class: "d", "{advice}" }
            }
            if !big.is_empty() {
                div { style: "text-align:center;flex:none;padding:0 8px",
                    div { style: "font-size:34px;font-weight:700;line-height:1", "{big}" }
                    div { class: "note", style: "margin-top:4px", "{small}" }
                }
            }
        }
        div { class: "cols",
            div {
                div { class: "cap", {ts("2.4 GHz · taller = busier", "2.4 GHz · uzun = yoğun")} }
                div { class: "group", style: "padding:14px 16px 12px",
                    div { class: "chart",
                        for c in rec.channels_2_4.iter() {
                            {bar(c, max, you24, best24)}
                        }
                    }
                    div { class: "legend",
                        span { span { class: "sw you" } {ts("Your channel", "Kanalınız")} }
                        span { span { class: "sw" } {ts("Recommended", "Önerilen")} }
                    }
                }
                div { class: "cap", style: "margin-top:12px", {ts("5 GHz", "5 GHz")} }
                div { class: "chips",
                    for c in rec.channels_5.iter() {
                        span {
                            key: "{c.channel}",
                            class: if Some(c.channel) == you5 { "chip you" } else if Some(c.channel) == best5 { "chip best" } else { "chip" },
                            {if c.dfs { format!("{} · DFS", c.channel) } else { c.channel.to_string() }}
                        }
                    }
                }
            }
            div {
                div { class: "cap", {t!("Nearby networks · {total}", "Yakındaki ağlar · {total}")} }
                div { class: "group",
                    for (i, n) in shown.iter().enumerate() {
                        div { key: "{i}", class: "row",
                            div { class: "grow", style: "display:flex;gap:8px;align-items:center;white-space:nowrap;overflow:hidden",
                                span { class: "lbl", "{n.display_ssid()}" }
                                if n.connected {
                                    span { class: "tag", {ts("You", "Siz")} }
                                }
                            }
                            span { class: "val", style: "width:92px", "{n.channel} · {n.band.label()}" }
                            span { class: "val", style: "width:40px;text-align:right", "{n.quality()}%" }
                        }
                    }
                    if total > 5 {
                        div { class: "row",
                            a { onclick: move |_| show_all.set(!show_all()),
                                if show_all() { {ts("Show fewer", "Daha az göster")} } else { {ts("Show all", "Tümünü göster")} }
                            }
                        }
                    }
                }
            }
        }
        p { class: "note",
            {ts(
                "Asbrun can't change the channel itself. Open your router's admin page (often 192.168.1.1) → Wireless → Channel.",
                "Asbrun kanalı kendisi değiştiremez. Modeminizin yönetim sayfasını açın (genellikle 192.168.1.1) → Kablosuz → Kanal.",
            )}
        }
    }
}

fn bar(c: &ChannelScore, max: f32, you: Option<u16>, best: Option<u16>) -> Element {
    let h = ((c.score / max) * 100.0).clamp(3.0, 100.0);
    let (cls, label) = if Some(c.channel) == you {
        ("b you", "n hi")
    } else if Some(c.channel) == best {
        ("b best", "n hi")
    } else {
        ("b", "n")
    };
    rsx! {
        div { key: "{c.channel}", class: "c",
            div { class: cls, style: "height:{h}%" }
            span { class: label, "{c.channel}" }
        }
    }
}

// ------------------------------------------------------------------ Ping & traceroute

const PING_COUNTS: [usize; 3] = [10, 20, 50];

#[component]
fn PingPage() -> Element {
    let ui = use_ui();
    // Debug builds: ASBRUN_DEV_TAB=1 opens the Traceroute tab (screenshots).
    let mut tab = use_signal(|| if crate::app::dev_flag("ASBRUN_DEV_TAB") { 1usize } else { 0 });
    let mut target = use_signal(|| "1.1.1.1".to_string());
    let mut count = use_signal(|| 20usize);
    let mut err = use_signal(|| None::<String>);
    use_hook(move || {
        if ui.adapters.peek().is_none() {
            ui.load_adapters();
        }
        if crate::app::screenshot_mode() && ui.probe.peek().ping.is_none() {
            let kind = if *tab.peek() == 1 { ProbeKind::Trace } else { ProbeKind::Ping };
            ui.start_probe(kind, "1.1.1.1".into(), 20);
        }
    });
    let gateway = ui
        .adapters
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .and_then(|l| l.iter().find(|a| a.in_use()).and_then(|a| a.gateways.iter().find(|g| !g.contains(':')).cloned()));
    let probe = ui.probe.read().clone();
    let kind = if tab() == 0 { ProbeKind::Ping } else { ProbeKind::Trace };
    let running = probe.running;
    let this_running = running == Some(kind);
    let run = if kind == ProbeKind::Ping { probe.ping.clone() } else { probe.trace.clone() };
    let mut quick: Vec<(String, String)> = Vec::new();
    if let Some(g) = gateway {
        quick.push((t!("Router ({g})", "Modem ({g})"), g));
    }
    quick.push(("Cloudflare 1.1.1.1".into(), "1.1.1.1".into()));
    quick.push(("Google 8.8.8.8".into(), "8.8.8.8".into()));
    quick.push(("google.com".into(), "google.com".into()));
    let start = move |_| {
        let t = target.peek().trim().to_string();
        if !asbrun::probe::valid_target(&t) {
            err.set(Some(ts("Enter a host name or IP address, e.g. 1.1.1.1, 2606:4700:4700::1111 or example.com.", "Bir ad veya IP adresi girin, örn. 1.1.1.1, 2606:4700:4700::1111 ya da example.com.").into()));
            return;
        }
        err.set(None);
        ui.start_probe(kind, t, *count.peek());
    };
    let tabs = vec!["Ping".to_string(), "Traceroute".to_string()];
    rsx! {
        Head {
            title: ts("Ping & traceroute", "Ping ve izleme").to_string(),
            sub: ts("Check how a host answers and the path traffic takes.", "Bir sunucunun nasıl yanıt verdiğini ve trafiğin izlediği yolu görün.").to_string(),
            Seg { items: tabs, on: tab(), onpick: move |i| tab.set(i) }
        }
        div { class: "content",
            div { style: "display:flex;gap:8px;align-items:flex-end",
                div { class: if err().is_some() { "field err" } else { "field" }, style: "flex:1",
                    input { r#type: "text", value: "{target}", placeholder: "1.1.1.1 / example.com",
                        oninput: move |e| target.set(e.value()) }
                }
                if kind == ProbeKind::Ping {
                    div { class: "seg", role: "tablist", style: "flex:none",
                        for n in PING_COUNTS {
                            button { key: "{n}", class: if count() == n { "on" } else { "" }, onclick: move |_| count.set(n), "{n}" }
                        }
                    }
                }
                if this_running {
                    button { class: "btn", style: "flex:none", onclick: move |_| ui.stop_probe(), {ts("Stop", "Durdur")} }
                } else {
                    button { class: btn("btn pri", running.is_some()), style: "flex:none", onclick: start, {ts("Start", "Başlat")} }
                }
            }
            if let Some(e) = err() {
                span { class: "note", style: "font-weight:600;color:var(--text)", "{e}" }
            }
            div { class: "chips", style: "align-items:center",
                span { class: "note", {ts("Quick:", "Hızlı:")} }
                for (label, value) in quick {
                    span {
                        key: "{value}",
                        class: if *target.read() == value { "chip you" } else { "chip" },
                        style: "cursor:default",
                        onclick: { let v = value.clone(); move |_| { target.set(v.clone()); err.set(None); } },
                        "{label}"
                    }
                }
            }
            match run {
                None => rsx! {
                    div { class: "empty",
                        div { class: "t",
                            if kind == ProbeKind::Ping { {ts("Pick a host and press Start", "Bir sunucu seçip Başlat'a basın")} } else { {ts("See every router on the way to a host", "Bir sunucuya giden yoldaki her yönlendiriciyi görün")} }
                        }
                        div { {ts("Packets go only to the host you choose, and only when you start a test.", "Paketler yalnızca seçtiğiniz sunucuya ve yalnızca testi başlattığınızda gönderilir.")} }
                    }
                },
                Some(r) => rsx! {
                    if kind == ProbeKind::Ping { PingResult { r, running: this_running } } else { TraceResult { r, running: this_running } }
                },
            }
        }
    }
}

fn probe_copy(r: &ProbeRun, kind: ProbeKind) -> Option<String> {
    let ip = r.ip?;
    Some(match kind {
        ProbeKind::Ping => asbrun::probe::ping_report(&r.target, ip, &r.replies),
        ProbeKind::Trace => asbrun::probe::trace_report(&r.target, ip, &r.hops),
    })
}

#[component]
fn PingResult(r: ProbeRun, running: bool) -> Element {
    use asbrun::probe::{fmt_ms, Stats};
    let ui = use_ui();
    let p = ui.pal();
    if let Some(e) = &r.error {
        return rsx! { div { class: "band soft", div { class: "grow", div { class: "t", {ts("The test couldn't run", "Test çalıştırılamadı")} } div { class: "d", "{e}" } } } };
    }
    let s = Stats::of(&r.replies);
    let dash = || "—".to_string();
    let some = s.received > 0;
    let max = r.replies.iter().flatten().copied().fold(1.0f64, f64::max);
    let ip = r.ip.map(|i| i.to_string()).unwrap_or_default();
    let progress = t!("{} of {}", "{} / {}", r.replies.len(), r.count);
    let copy = probe_copy(&r, ProbeKind::Ping);
    rsx! {
        div { class: "stats",
            div { class: "stat", div { class: "k", {ts("Average", "Ortalama")} } div { class: "v", {if some { fmt_ms(s.avg) } else { dash() }} } }
            div { class: "stat", div { class: "k", {ts("Min / max", "En düşük / en yüksek")} }
                div { class: "v", {if some { format!("{} / {}", fmt_ms(s.min).trim_end_matches(" ms"), fmt_ms(s.max)) } else { dash() }} } }
            div { class: "stat", div { class: "k", "Jitter" } div { class: "v", {if s.received > 1 { fmt_ms(s.jitter) } else { dash() }} } }
            div { class: "stat", div { class: "k", {ts("Lost", "Kayıp")} } div { class: "v", "{s.lost()} / {s.sent}" } }
        }
        div { class: "group", style: "padding:12px 16px",
            div { style: "display:flex;justify-content:space-between",
                div { class: "cap", style: "margin:0 0 8px 0", {ts("Each reply · taller = slower · gap = lost", "Her yanıt · uzun = yavaş · boşluk = kayıp")} }
                span { class: "note", if running { "{progress}" } else { "{r.target} ({ip})" } }
            }
            div { class: "pings",
                for i in 0..r.count {
                    {
                        let (cls, h) = match r.replies.get(i) {
                            Some(Some(ms)) => (if *ms >= max * 0.99 && s.received > 1 { "b hi" } else { "b" }, (ms / max * 100.0).clamp(4.0, 100.0)),
                            Some(None) => ("b lost", 0.0),
                            None => ("b wait", 0.0),
                        };
                        rsx! { div { key: "{i}", class: "c", div { class: cls, style: "height:{h}%" } } }
                    }
                }
            }
        }
        if !running && s.sent > 0 {
            div { class: "band soft",
                div { class: "grow", div { class: "d", style: "margin:0;color:var(--text)", {s.verdict()} } }
                if let Some(c) = copy {
                    button { class: "btn sm", onclick: move |_| ui.copy(c.clone()),
                        Icon { name: "copy", color: p.text.to_string(), size: 14, weight: 2.0 }
                        {ts("Copy results", "Sonuçları kopyala")}
                    }
                }
            }
        }
    }
}

#[component]
fn TraceResult(r: ProbeRun, running: bool) -> Element {
    use asbrun::probe::{fmt_ms, hop_note};
    let ui = use_ui();
    let p = ui.pal();
    if let Some(e) = &r.error {
        return rsx! { div { class: "band soft", div { class: "grow", div { class: "t", {ts("The test couldn't run", "Test çalıştırılamadı")} } div { class: "d", "{e}" } } } };
    }
    let ip = r.ip.map(|i| i.to_string()).unwrap_or_default();
    let reached = r.hops.iter().any(|h| h.reached);
    let n = r.hops.len();
    let status = if running {
        ts("Tracing… hops appear as they answer", "İzleniyor… atlamalar yanıt verdikçe görünür").to_string()
    } else if reached {
        t!("{n} hops", "{n} atlama")
    } else {
        ts("The target wasn't reached", "Hedefe ulaşılamadı").to_string()
    };
    let copy = probe_copy(&r, ProbeKind::Trace);
    rsx! {
        div { style: "display:flex;justify-content:space-between;align-items:center",
            span { class: "note", "{r.target} ({ip}) · {status}" }
            if !running {
                if let Some(c) = copy {
                    button { class: "btn sm", onclick: move |_| ui.copy(c.clone()),
                        Icon { name: "copy", color: p.text.to_string(), size: 14, weight: 2.0 }
                        {ts("Copy results", "Sonuçları kopyala")}
                    }
                }
            }
        }
        div { class: "group hops",
            div { class: "row hd",
                span { class: "n", {ts("Hop", "Sıra")} }
                span { class: "a", {ts("Address", "Adres")} }
                span { class: "ms", {ts("Time", "Süre")} }
                span { class: "grow", {ts("Note", "Not")} }
            }
            for h in r.hops.iter() {
                div { key: "{h.ttl}", class: if h.addr.is_none() { "row dim" } else { "row" },
                    span { class: "n", "{h.ttl}" }
                    span { class: "a mono", {h.addr.map(|a| a.to_string()).unwrap_or_else(|| "*".into())} }
                    span { class: "ms", {h.ms.map(fmt_ms).unwrap_or_else(|| "—".into())} }
                    span { class: "grow val", {hop_note(h)} }
                }
            }
        }
        if r.hops.iter().any(|h| h.addr.is_none()) {
            p { class: "note",
                {ts(
                    "Many routers don't answer traceroute but still pass traffic on, so a * hop alone isn't a fault.",
                    "Birçok yönlendirici traceroute'a yanıt vermez ama trafiği iletmeye devam eder; tek başına * bir arıza değildir.",
                )}
            }
        }
    }
}

// ------------------------------------------------------------------ DNS benchmark

#[component]
fn SpeedPage() -> Element {
    use asbrun::speedtest::{fmt_bytes, fmt_mbps, fmt_ms, ratings, Phase};
    let ui = use_ui();
    let p = ui.pal();
    // Debug builds: ASBRUN_DEV_TAB=1 opens the History tab (screenshots).
    let mut tab = use_signal(|| if crate::app::dev_flag("ASBRUN_DEV_TAB") { 1usize } else { 0 });
    use_hook(move || {
        if crate::app::screenshot_mode() && ui.speed.peek().results.is_none() && *tab.peek() == 0 {
            ui.start_speed();
        }
    });
    let tabs = vec![ts("Last test", "Son test").to_string(), ts("History", "Geçmiş").to_string()];
    let s = ui.speed.read().clone();
    let shown = if s.running { s.live.clone() } else { s.results.clone() };
    let phase = shown.as_ref().and_then(|r| r.phase);
    let dash = || "—".to_string();
    let sub = |measuring: bool, unit: &'static str| if measuring { ts("measuring", "ölçülüyor") } else { unit };
    let privacy = ts(
        "Results stay on this computer; nothing but the test traffic goes to Cloudflare. Depending on your speed the test uses about 20 MB to 1.3 GB of data.",
        "Sonuçlar yalnızca bu bilgisayarda kalır; Cloudflare'a test trafiği dışında bir şey gönderilmez. Test, hızınıza göre yaklaşık 20 MB ile 1,3 GB arası veri kullanır.",
    );
    rsx! {
        Head {
            title: ts("Internet speed test", "İnternet hız testi").to_string(),
            sub: ts("Measured on Cloudflare's network. Runs only when you press Start.", "Cloudflare'ın ağı üzerinden ölçülür. Yalnızca Başlat'a bastığınızda çalışır.").to_string(),
            Seg { items: tabs, on: tab(), onpick: move |i| tab.set(i) }
            if tab() == 1 {
            } else if s.running {
                button { class: "btn", onclick: move |_| ui.stop_speed(), {ts("Stop", "Durdur")} }
            } else if s.results.is_some() {
                button { class: "btn", onclick: move |_| ui.start_speed(),
                    Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                    {ts("Test again", "Yeniden test et")}
                }
            }
        }
        if tab() == 1 {
            SpeedHistory {}
        } else {
        div { class: "content",
            if let Some(e) = s.error.clone() {
                div { class: "band soft", div { class: "grow", div { class: "t", {ts("The speed test couldn't finish", "Hız testi tamamlanamadı")} } div { class: "d", "{e}" } } }
            }
            match shown {
                None => rsx! {
                    div { class: "empty",
                        Icon { name: "gauge", color: p.faint.to_string(), size: 30 }
                        div { class: "t", {ts("How fast is your connection?", "Bağlantınız ne kadar hızlı?")} }
                        div { style: "max-width:540px", "{privacy}" }
                        button { class: "btn pri lg", style: "margin-top:8px", onclick: move |_| ui.start_speed(), {ts("Start", "Başlat")} }
                    }
                },
                Some(r) => {
                    let down = r.download_bps();
                    let up = r.upload_bps();
                    let meta = {
                        let mut parts = Vec::new();
                        if let Some(at) = s.at.clone().filter(|_| !s.running) {
                            parts.push(t!("Tested {at}", "Test edildi {at}"));
                        }
                        parts.push(r.colo.as_deref().map(|c| format!("Cloudflare {c}")).unwrap_or_else(|| "Cloudflare".into()));
                        if !s.running {
                            parts.push(t!("{} of data used", "{} veri kullanıldı", fmt_bytes(r.bytes_used)));
                        }
                        parts.join(" · ")
                    };
                    let steps = [(Phase::Latency, ts("Latency", "Gecikme")), (Phase::Download, ts("Download", "İndirme")), (Phase::Upload, ts("Upload", "Yükleme"))];
                    rsx! {
                        if s.running {
                            div { class: "group", style: "padding:14px 16px",
                                div { class: "chips",
                                    for (ph, label) in steps {
                                        span { key: "{label}", class: if phase == Some(ph) { "chip you" } else { "chip" }, "{label}" }
                                    }
                                }
                                div { class: "meter", style: "margin-top:12px",
                                    div { style: {format!("width:{:.0}%", r.progress * 100.0)} }
                                }
                            }
                        }
                        div { class: "stats",
                            div { class: "stat", div { class: "k", {ts("Download", "İndirme")} }
                                div { class: "v big", {down.map(fmt_mbps).unwrap_or_else(dash)} }
                                div { class: "s", {sub(s.running && phase == Some(Phase::Download), "Mbit/s")} }
                            }
                            div { class: "stat", div { class: "k", {ts("Upload", "Yükleme")} }
                                div { class: "v big", {up.map(fmt_mbps).unwrap_or_else(dash)} }
                                div { class: "s", {sub(s.running && phase == Some(Phase::Upload), "Mbit/s")} }
                            }
                            div { class: "stat", div { class: "k", {ts("Latency", "Gecikme")} }
                                div { class: "v big", {r.latency_ms().map(fmt_ms).unwrap_or_else(dash)} }
                                div { class: "s", {ts("idle", "boşta")} }
                            }
                            div { class: "stat", div { class: "k", {ts("Jitter", "Dalgalanma")} }
                                div { class: "v big", {r.jitter_ms().map(fmt_ms).unwrap_or_else(dash)} }
                                div { class: "s", {ts("change between pings", "ölçümler arası değişim")} }
                            }
                        }
                        span { class: "note", style: "margin-left:4px", "{meta}" }
                        if !s.running {
                            div { class: "group speedlist",
                                div { class: "row",
                                    div { class: "grow lbl", {ts("Latency while downloading", "İndirme sırasında gecikme")} }
                                    span { class: "val", {r.down_loaded_ms().map(fmt_ms).unwrap_or_else(dash)} }
                                }
                                div { class: "row",
                                    div { class: "grow lbl", {ts("Latency while uploading", "Yükleme sırasında gecikme")} }
                                    span { class: "val", {r.up_loaded_ms().map(fmt_ms).unwrap_or_else(dash)} }
                                }
                                for (e, g) in ratings(&r) {
                                    div { key: "{e.name()}", class: "row",
                                        div { class: "grow lbl", "{e.name()}" }
                                        span { class: "tag", "{g.name()}" }
                                    }
                                }
                            }
                            p { class: "note", style: "margin-left:4px",
                                {ts(
                                    "Ratings use the method of Cloudflare's speed test. Packet loss isn't measured.",
                                    "Değerlendirmeler Cloudflare hız testinin yöntemiyle hesaplanır. Paket kaybı ölçülmez.",
                                )}
                            }
                        }
                        p { class: "note", style: "margin-left:4px", "{privacy}" }
                    }
                },
            }
        }
        }
    }
}

fn link_name(link: &str) -> &'static str {
    match link {
        "ethernet" => "Ethernet",
        "wifi" => "Wi-Fi",
        _ => ts("Other", "Diğer"),
    }
}

#[component]
fn SpeedHistory() -> Element {
    use asbrun::history::{self, slowest_hour, speed_average};
    use asbrun::speedtest::{fmt_mbps, fmt_ms};
    let ui = use_ui();
    let p = ui.pal();
    let mut metric = use_signal(|| 0usize);
    let _ = ui.history_rev.read();
    if !history::enabled() {
        return rsx! {
            div { class: "content",
                BadHistoryNotice {}
                HistoryOff { what: ts("Speed test history is off", "Hız testi geçmişi kapalı").to_string() }
            }
        };
    }
    let store = history::snapshot();
    let from = history::day(29);
    let mut speeds: Vec<history::Speed> = store.speeds.iter().filter(|s| s.t.as_str() >= from.as_str()).cloned().collect();
    speeds.sort_by(|a, b| a.t.cmp(&b.t));
    if speeds.is_empty() {
        return rsx! {
            div { class: "content",
                BadHistoryNotice {}
                div { class: "empty",
                    Icon { name: "gauge", color: p.faint.to_string(), size: 30 }
                    div { class: "t", {ts("No speed tests saved yet", "Henüz kayıtlı hız testi yok")} }
                    div { style: "max-width:520px", {ts("Every speed test you run from now on is added here, so you can compare connections and times of day.", "Bundan sonra çalıştırdığınız her hız testi buraya eklenir; bağlantıları ve günün saatlerini karşılaştırabilirsiniz.")} }
                }
                HistoryControls {}
            }
        };
    }
    let tile = |link: &str| speed_average(&speeds, link);
    let slow = slowest_hour(&speeds);
    // Chart: x = time within the last 30 days, y = the chosen metric.
    let m = metric();
    let val = |s: &history::Speed| match m {
        0 => s.down,
        1 => s.up,
        _ => s.latency,
    };
    let start = chrono::NaiveDate::parse_from_str(&from, "%Y-%m-%d").ok();
    let (w, h) = (600.0f64, 150.0f64);
    let xpos = |t: &str| -> f64 {
        let d = chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%dT%H:%M:%S").ok();
        let mins = match (d, start) {
            (Some(d), Some(s)) => (d - s.and_hms_opt(0, 0, 0).unwrap_or_default()).num_minutes() as f64,
            _ => 0.0,
        };
        8.0 + (mins / (30.0 * 1440.0)).clamp(0.0, 1.0) * (w - 16.0)
    };
    let max = speeds.iter().filter_map(val).fold(0.0f64, f64::max);
    let top = if m == 2 { asbrun::live::nice_max(max.max(1.0) * 1e6) / 1e6 } else { asbrun::live::nice_max(max) };
    let ypos = |v: f64| h - 1.0 - (v / top).min(1.0) * (h - 12.0);
    let series: Vec<(&str, Vec<(f64, f64)>)> = ["ethernet", "wifi", "other"]
        .iter()
        .map(|l| (*l, speeds.iter().filter(|s| s.link == *l).filter_map(|s| val(s).map(|v| (xpos(&s.t), ypos(v)))).collect::<Vec<_>>()))
        .filter(|(_, pts)| !pts.is_empty())
        .collect();
    let grid = if *ui.dark.read() { "#333331" } else { "#DDD9D0" };
    let top_label = if m == 2 { format!("{top:.0} ms") } else { format!("{} Mbit/s", fmt_mbps(top)) };
    let metrics = vec![ts("Download", "İndirme").to_string(), ts("Upload", "Yükleme").to_string(), ts("Latency", "Gecikme").to_string()];
    let recent: Vec<history::Speed> = speeds.iter().rev().take(10).cloned().collect();
    let dash = || "—".to_string();
    rsx! {
        div { class: "content",
            BadHistoryNotice {}
            div { class: "stats speedlist",
                for link in ["ethernet", "wifi"] {
                    div { key: "{link}", class: "stat",
                        div { class: "k", {match tile(link) { Some((n, ..)) => t!("{} · {n} tests", "{} · {n} test", link_name(link)), None => link_name(link).to_string() }} }
                        div { class: "v big", {tile(link).map(|(_, d, u, _)| format!("{} / {}", fmt_mbps(d), fmt_mbps(u))).unwrap_or_else(dash)} }
                        div { class: "s", {match tile(link) { Some((.., l)) => t!("avg Mbit/s ↓ / ↑ · {}", "ort. Mbit/s ↓ / ↑ · {}", fmt_ms(l)), None => ts("no tests yet", "henüz test yok").to_string() }} }
                    }
                }
                div { class: "stat",
                    div { class: "k", {ts("Slowest time of day", "En yavaş saat")} }
                    div { class: "v big", {slow.map(|(h, _)| format!("{h:02}:00")).unwrap_or_else(dash)} }
                    div { class: "s", {match slow {
                        Some((_, d)) => t!("downloads {:.0}% slower", "indirme %{:.0} daha yavaş", d * 100.0),
                        None => ts("needs tests at different hours", "farklı saatlerde test gerekir").to_string(),
                    }} }
                }
            }
            div { class: "group speedlist", style: "padding:12px 14px",
                div { style: "display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;gap:12px",
                    span { class: "note", style: "display:flex;align-items:center;gap:6px",
                        {ts("Last 30 days", "Son 30 gün")}
                        span { style: "width:12px;height:2px;background:{p.text};margin-left:10px" }
                        "Ethernet"
                        span { style: "width:12px;height:0;border-top:2px dashed {p.faint};margin-left:8px" }
                        "Wi-Fi"
                        span { style: "margin-left:8px", {t!("scale {}", "ölçek {}", top_label)} }
                    }
                    Seg { items: metrics, on: m, onpick: move |i| metric.set(i) }
                }
                svg { view_box: "0 0 600 150", width: "100%", height: "150",
                    line { x1: "0", y1: "11", x2: "600", y2: "11", stroke: "{grid}", stroke_width: "1" }
                    line { x1: "0", y1: "80", x2: "600", y2: "80", stroke: "{grid}", stroke_width: "1" }
                    line { x1: "0", y1: "149", x2: "600", y2: "149", stroke: "{grid}", stroke_width: "1" }
                    for (link, pts) in series {
                        path {
                            key: "{link}",
                            d: pts.iter().enumerate().map(|(i, (x, y))| format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { " L" })).collect::<String>(),
                            fill: "none",
                            stroke: if link == "ethernet" { p.text } else { p.faint },
                            stroke_width: if link == "ethernet" { "2" } else { "1.5" },
                            stroke_dasharray: if link == "wifi" { "5 4" } else if link == "other" { "2 3" } else { "none" },
                        }
                        for (i, (x, y)) in pts.iter().enumerate() {
                            circle { key: "{link}{i}", cx: "{x:.1}", cy: "{y:.1}", r: "3", fill: if link == "ethernet" { p.text } else { p.faint } }
                        }
                    }
                }
                div { style: "display:flex;justify-content:space-between;margin-top:2px",
                    span { class: "note", {ts("30 days ago", "30 gün önce")} }
                    span { class: "note", {ts("today", "bugün")} }
                }
            }
            div { class: "group speedlist",
                div { class: "row", style: "font-size:12px;color:var(--faint);min-height:32px",
                    span { style: "width:110px;flex:none", {ts("Date", "Tarih")} }
                    span { style: "width:80px;flex:none", {ts("Connection", "Bağlantı")} }
                    span { class: "grow", {ts("Download / upload", "İndirme / yükleme")} }
                    span { style: "width:70px;flex:none;text-align:right", {ts("Latency", "Gecikme")} }
                    span { style: "width:56px;flex:none;text-align:right", {ts("Server", "Sunucu")} }
                }
                for (i, sp) in recent.into_iter().enumerate() {
                    div { key: "{i}", class: "row", style: "font-size:13px;min-height:38px",
                        span { style: "width:110px;flex:none", {sp.t.get(5..16).unwrap_or(&sp.t).replace('T', " ")} }
                        span { style: "width:80px;flex:none", {link_name(&sp.link)} }
                        span { class: "grow", {format!("{} / {} Mbit/s", sp.down.map(fmt_mbps).unwrap_or_else(dash), sp.up.map(fmt_mbps).unwrap_or_else(dash))} }
                        span { style: "width:70px;flex:none;text-align:right", {sp.latency.map(fmt_ms).unwrap_or_else(dash)} }
                        span { style: "width:56px;flex:none;text-align:right", {sp.colo.clone().unwrap_or_else(dash)} }
                    }
                }
            }
            p { class: "note", style: "margin-left:4px",
                {ts(
                    "Only the connection type (Ethernet or Wi-Fi) is saved with each test, never the network name or an IP address.",
                    "Her testle yalnızca bağlantı türü (Ethernet veya Wi-Fi) kaydedilir; ağ adı (SSID) ya da IP adresi kaydedilmez.",
                )}
            }
            HistoryControls {}
        }
    }
}

#[component]
fn Bench() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    use_hook(move || {
        if crate::app::screenshot_mode() && ui.bench.peek().results.is_none() {
            ui.start_bench();
        }
    });
    let b = ui.bench.read().clone();
    let has = b.results.is_some();
    rsx! {
        Head {
            title: ts("DNS benchmark", "DNS karşılaştırma").to_string(),
            sub: ts("Find the fastest DNS server from where you are.", "Bulunduğunuz yerden en hızlı DNS sunucusunu bulun.").to_string(),
            if let Some(at) = b.at.clone() {
                if !b.running {
                    span { class: "note", style: "margin-bottom:9px", {t!("Tested {at}", "Test edildi {at}")} }
                }
            }
            if b.running {
                button { class: "btn", onclick: move |_| ui.stop_bench(), {ts("Stop", "Durdur")} }
            } else if has {
                button { class: "btn", onclick: move |_| ui.start_bench(),
                    Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                    {ts("Run again", "Yeniden çalıştır")}
                }
            }
        }
        div { class: "content",
            if b.running {
                div { class: "group", style: "padding:14px 16px",
                    div { style: "display:flex;justify-content:space-between",
                        span { class: "lbl", {ts("Testing DNS servers…", "DNS sunucuları test ediliyor…")} }
                        span { class: "val", {if b.total > 0 { format!("{} / {}", b.done, b.total) } else { String::new() }} }
                    }
                    div { class: "meter", style: "margin-top:10px",
                        div { style: {format!("width:{}%", (b.done * 100).checked_div(b.total).unwrap_or(0))} }
                    }
                }
            }
            if let Some(e) = b.error.clone() {
                div { class: "band soft", div { class: "grow", div { class: "t", {ts("The benchmark couldn't run", "Karşılaştırma çalıştırılamadı")} } div { class: "d", "{e}" } } }
            }
            match b.results.clone() {
                Some(r) => rsx! { BenchResults { r } },
                None if !b.running => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Which DNS server answers fastest for you?", "Sizin için hangi DNS sunucusu en hızlı yanıt veriyor?")} }
                        div { style: "max-width:520px",
                            {ts(
                                "Asbrun asks your current DNS server, Google, Cloudflare and OpenDNS for the same 10 popular sites and compares the times. It takes about 10 seconds.",
                                "Asbrun mevcut DNS sunucunuza, Google'a, Cloudflare'e ve OpenDNS'e aynı 10 yaygın siteyi sorar ve süreleri karşılaştırır. Yaklaşık 10 saniye sürer.",
                            )}
                        }
                        button { class: "btn pri lg", style: "margin-top:8px", onclick: move |_| ui.start_bench(), {ts("Run benchmark", "Karşılaştırmayı başlat")} }
                    }
                },
                None => rsx! {},
            }
        }
    }
}

#[component]
fn BenchResults(r: Vec<asbrun::dnsbench::Outcome>) -> Element {
    use asbrun::dnsbench::{advice, advice_text, Advice};
    use asbrun::probe::fmt_ms;
    let ui = use_ui();
    let busy = ui.is_busy();
    let mut confirm = use_signal(|| false);
    let adv = advice(&r);
    let max = r.iter().filter_map(|o| o.typical()).fold(1.0f64, f64::max);
    let (headline, detail) = match &adv {
        Advice::Switch { provider, faster_ms } => (
            t!("{} is the fastest for you", "{} sizin için en hızlısı", provider.name()),
            match faster_ms {
                Some(ms) => t!(
                    "About {:.0} ms quicker per lookup than your current DNS, so websites start loading a little sooner.",
                    "Mevcut DNS'inizden sorgu başına yaklaşık {:.0} ms daha hızlı; web siteleri biraz daha çabuk açılmaya başlar.",
                    ms
                ),
                None => ts("Your current DNS couldn't be measured.", "Mevcut DNS'iniz ölçülemedi.").to_string(),
            },
        ),
        Advice::Keep => (ts("Your current DNS is a good choice", "Mevcut DNS'iniz iyi bir seçim").to_string(), advice_text(&adv)),
        Advice::NoAnswers => (ts("No DNS server answered", "Hiçbir DNS sunucusu yanıt vermedi").to_string(), advice_text(&adv)),
    };
    let switch_to = match adv {
        Advice::Switch { provider, .. } => Some(provider),
        _ => None,
    };
    rsx! {
        div { class: "band soft",
            div { class: "grow",
                if confirm() {
                    if let Some(pr) = switch_to {
                        div { class: "t", {t!("Switch to {}?", "{} kullanılsın mı?", pr.name())} }
                        div { class: "d",
                            {t!(
                                "DNS on all active adapters becomes {}. Your current settings are saved first, so you can go back under Configure › Profiles.",
                                "Tüm etkin bağdaştırıcılarda DNS {} olur. Mevcut ayarlarınız önce kaydedilir; Yapılandırma › Profiller'den geri dönebilirsiniz.",
                                pr.servers().join(", ")
                            )}
                        }
                    }
                } else {
                    div { class: "t", "{headline}" }
                    div { class: "d", "{detail}" }
                }
            }
            if let Some(pr) = switch_to {
                if confirm() {
                    button { class: "btn ghost", onclick: move |_| confirm.set(false), {ts("Cancel", "Vazgeç")} }
                    button { class: btn("btn pri", busy), onclick: move |_| { confirm.set(false); ui.run(asbrun::Action::SetDns(pr)); },
                        {t!("Switch to {}", "{} kullan", asbrun::dnsbench::short_name(pr))}
                    }
                } else {
                    button { class: btn("btn pri", busy), onclick: move |_| confirm.set(true),
                        {t!("Switch to {}", "{} kullan", asbrun::dnsbench::short_name(pr))}
                    }
                }
            }
        }
        div { class: "cap", {ts("Results · lower is better", "Sonuçlar · düşük daha iyi")} }
        div { class: "group bench",
            div { class: "row hd",
                span { class: "n", "#" }
                span { class: "who", {ts("Server", "Sunucu")} }
                span { class: "grow" }
                span { class: "num", {ts("Typical", "Tipik")} }
                span { class: "num w", {ts("First lookup", "İlk sorgu")} }
                span { class: "num", {ts("Answered", "Yanıt")} }
            }
            for (i, o) in r.iter().enumerate() {
                div { key: "{o.server.addr}", class: "row",
                    span { class: "n", "{i + 1}" }
                    div { class: "who",
                        div { class: "top",
                            span { class: "lbl", "{o.server.name}" }
                            if i == 0 && o.typical().is_some() {
                                span { class: "tag", {ts("Fastest", "En hızlı")} }
                            }
                            if o.server.current {
                                span { class: "tag line", {ts("Current", "Mevcut")} }
                            }
                        }
                        div { class: "mono addr", "{o.server.addr}" }
                    }
                    div { class: "grow",
                        div { class: if i == 0 { "hbar hi" } else { "hbar" },
                            style: {format!("width:{}%", o.typical().map(|t| (t / max * 100.0).clamp(3.0, 100.0)).unwrap_or(0.0))} }
                    }
                    span { class: "num", {o.typical().map(fmt_ms).unwrap_or_else(|| "—".into())} }
                    span { class: "num w val", {o.first().map(fmt_ms).unwrap_or_else(|| "—".into())} }
                    span { class: "num val", {format!("{:.0}%", o.answered_pct())} }
                }
            }
        }
        p { class: "note",
            {ts(
                "Each server is asked for 10 popular sites three times. \"Typical\" is the middle time; \"first lookup\" is the first round, before the server could cache the names. Only these names are sent, and only when you run the test.",
                "Her sunucuya 10 yaygın site üçer kez sorulur. \"Tipik\" ortanca süredir; \"ilk sorgu\", sunucu adları önbelleğe almadan önceki ilk turdur. Yalnızca bu adlar ve yalnızca testi başlattığınızda gönderilir.",
            )}
        }
    }
}

// ------------------------------------------------------------------ Privacy check (local)

#[component]
fn PrivacyPage() -> Element {
    use asbrun::privacy::{self as pv, Level};
    let ui = use_ui();
    let p = ui.pal();
    let mut data = use_signal(|| None::<Result<Vec<pv::Item>, String>>);
    let mut loading = use_signal(|| false);
    let mut at = use_signal(|| None::<String>);
    let load = move || {
        if loading() {
            return;
        }
        loading.set(true);
        spawn(async move {
            let demo = crate::app::screenshot_mode();
            let got = crate::worker::blocking(move || if demo { Ok(pv::demo()) } else { pv::read().map_err(|e| format!("{e:#}")) }).await.and_then(|r| r);
            data.set(Some(got));
            at.set(Some(crate::app::now()));
            loading.set(false);
        });
    };
    use_hook(load);
    rsx! {
        Head {
            title: ts("Privacy check", "Gizlilik kontrolü").to_string(),
            sub: ts("What your settings reveal, checked on this computer.", "Ayarlarınızın neyi açığa verdiği, bu bilgisayarda kontrol edilir.").to_string(),
            if let Some(at) = at() {
                span { class: "note", style: "margin-bottom:9px", {t!("Checked {at}", "Kontrol edildi {at}")} }
            }
            button { class: btn("btn", loading()), onclick: move |_| { let mut l = load; l() },
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Check again", "Yeniden kontrol et")}
            }
        }
        div { class: "content",
            match data() {
                None => rsx! { div { class: "empty", div { class: "t", {ts("Checking your settings…", "Ayarlarınız kontrol ediliyor…")} } } },
                Some(Err(e)) => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Couldn't read the network settings", "Ağ ayarları okunamadı")} }
                        div { class: "mono", style: "max-width:560px", "{e}" }
                    }
                },
                Some(Ok(items)) => {
                    let (headline, detail) = pv::summary(&items);
                    rsx! {
                        div { class: "band soft",
                            div { class: "grow", div { class: "t", "{headline}" } div { class: "d", "{detail}" } }
                        }
                        div { class: "group privlist",
                            for (i, it) in items.into_iter().enumerate() {
                                div { key: "{i}", class: "row",
                                    span { class: "mark",
                                        Icon {
                                            name: match it.level { Level::Ok => "check", Level::Check => "info", Level::Info => "dash" },
                                            color: if it.level == Level::Check { p.text.to_string() } else { p.faint.to_string() },
                                            size: 16,
                                            weight: 2.0,
                                        }
                                    }
                                    div { class: "grow",
                                        div { class: "t", "{it.title}" }
                                        div { class: "d", "{it.detail}" }
                                    }
                                    if let Some(key) = it.fix_page.filter(|_| it.level == Level::Check) {
                                        button { class: "btn sm", onclick: move |_| { if let Some(pg) = Page::from_key(key) { ui.go(pg) } }, {ts("Open", "Aç")} }
                                    }
                                    span { class: if it.level == Level::Check { "tag line strong" } else { "tag line" },
                                        {match it.level { Level::Ok => ts("OK", "Tamam"), Level::Check => ts("Check", "Kontrol et"), Level::Info => ts("Info", "Bilgi") }}
                                    }
                                }
                            }
                        }
                        p { class: "note",
                            {ts(
                                "Checked on this computer only: Asbrun reads your DNS, VPN, proxy and IPv6 settings and asks the system which adapter would carry internet traffic. Nothing is sent and nothing is saved. It can't see your public IP or what really reaches a server; an online leak test can.",
                                "Yalnızca bu bilgisayarda kontrol edilir: Asbrun DNS, VPN, proxy ve IPv6 ayarlarınızı okur ve internet trafiğini hangi bağdaştırıcının taşıyacağını sisteme sorar. Hiçbir şey gönderilmez, kaydedilmez. Genel IP'nizi ya da bir sunucuya gerçekte neyin ulaştığını göremez; bunu çevrimiçi bir sızıntı testi yapabilir.",
                            )}
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Firewall (read-only)

#[component]
fn FirewallPage() -> Element {
    use asbrun::firewall as fw;
    let ui = use_ui();
    let p = ui.pal();
    let mut data = use_signal(|| None::<Result<fw::Status, String>>);
    let mut loading = use_signal(|| false);
    let mut at = use_signal(|| None::<String>);
    let mut tab = use_signal(|| 0usize);
    // App waiting for "turn off?" / "block?" to be confirmed (its target).
    // Debug builds: ASBRUN_DEV_CONFIRM=1 opens the question for node.exe (screenshots).
    let mut confirm = use_signal(|| (crate::app::screenshot_mode() && crate::app::dev_flag("ASBRUN_DEV_CONFIRM")).then(|| "node.exe".to_string()));
    let mut working = use_signal(|| false);
    let mut off_list = use_signal(Vec::<fw::Off>::new);
    let demo = crate::app::screenshot_mode();
    let load = move || {
        if loading() {
            return;
        }
        loading.set(true);
        spawn(async move {
            let got = crate::worker::blocking(move || if demo { Ok(fw::demo()) } else { fw::read().map_err(|e| format!("{e:#}")) }).await.and_then(|r| r);
            data.set(Some(got));
            off_list.set(if demo { fw::demo_off() } else { fw::turned_off() });
            at.set(Some(crate::app::now()));
            loading.set(false);
        });
    };
    use_hook(load);
    // Turns an app off (on = false) or back on, logs it and re-reads the rules.
    let change = move |target: String, on: bool| {
        confirm.set(None);
        if demo || working() || ui.is_busy() {
            return;
        }
        working.set(true);
        let name = fw::target_name(&target);
        let title = if on { t!("Firewall: turn on {name}", "Güvenlik duvarı: {name} aç") } else { t!("Firewall: turn off {name}", "Güvenlik duvarı: {name} kapat") };
        spawn(async move {
            let res = crate::worker::blocking(move || if on { fw::turn_on(&target) } else { fw::turn_off(&target) }.map_err(|e| format!("{e:#}"))).await.and_then(|r| r);
            working.set(false);
            let ok = res.is_ok();
            ui.push_log(asbrun::history::Kind::Repair, title.clone(), ok, res.unwrap_or_else(|e| e));
            ui.notify(ok, if ok { t!("{title}: done.", "{title} tamamlandı.") } else { t!("{title} failed.", "{title} başarısız oldu.") });
            let mut l = load;
            l();
        });
    };
    let allow = tab() == 0;
    let mac = cfg!(target_os = "macos");
    rsx! {
        Head {
            title: ts("Firewall", "Güvenlik duvarı").to_string(),
            sub: ts("See whether the firewall is on and what it lets in.", "Güvenlik duvarının açık olup olmadığını ve neye izin verdiğini görün.").to_string(),
            if let Some(at) = at() {
                span { class: "note", style: "margin-bottom:9px", {t!("Updated {at}", "Güncellendi {at}")} }
            }
            button { class: btn("btn", loading()), onclick: move |_| { let mut l = load; l() },
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Refresh", "Yenile")}
            }
        }
        div { class: "content",
            match data() {
                None => rsx! { div { class: "empty", div { class: "t", {ts("Reading the firewall settings…", "Güvenlik duvarı ayarları okunuyor…")} } } },
                Some(Err(e)) => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Couldn't read the firewall settings", "Güvenlik duvarı ayarları okunamadı")} }
                        div { class: "mono", style: "max-width:560px", "{e}" }
                    }
                },
                Some(Ok(s)) => {
                    let (headline, detail) = fw::verdict(&s);
                    let groups = fw::groups(&s.rules, allow);
                    let n_allow = fw::groups(&s.rules, true).len();
                    let n_block = fw::groups(&s.rules, false).len();
                    let tabs = vec![t!("Allowed in ({n_allow})", "İzinli ({n_allow})"), t!("Blocked ({n_block})", "Engelli ({n_block})")];
                    let has_profiles = s.profiles.iter().any(|p| p.kind != fw::ProfileKind::Single);
                    rsx! {
                        div { class: "band soft",
                            div { class: "grow", div { class: "t", "{headline}" } div { class: "d", "{detail}" } }
                        }
                        if has_profiles {
                            div { class: "stats",
                                for pr in s.profiles.clone() {
                                    div { key: "{pr.kind:?}", class: if pr.active { "stat on" } else { "stat" },
                                        div { class: "k", {if pr.active { t!("{} · in use", "{} · kullanılıyor", fw::profile_name(pr.kind)) } else { fw::profile_name(pr.kind).to_string() }} }
                                        div { class: "v", {if pr.enabled { ts("On", "Açık") } else { ts("Off", "Kapalı") }} }
                                        div { class: "s",
                                            {if pr.active && pr.enabled && pr.inbound_block == Some(true) {
                                                ts("in blocked, out allowed", "gelen engelli, giden serbest")
                                            } else {
                                                fw::profile_hint(pr.kind)
                                            }}
                                        }
                                    }
                                }
                            }
                        }
                        if !s.backend.is_empty() {
                            div { style: "display:flex;justify-content:space-between;align-items:center",
                                div { class: "cap", style: "margin:0 0 0 4px",
                                    {if has_profiles { ts("Rules for this network", "Bu ağın kuralları") } else { ts("Rules", "Kurallar") }}
                                }
                                Seg { items: tabs, on: tab(), onpick: move |i| tab.set(i) }
                            }
                            if groups.is_empty() {
                                div { class: "empty", style: "flex:none;height:100px",
                                    div { {if allow { ts("No rule lets incoming connections in.", "Gelen bağlantılara izin veren kural yok.") } else { ts("No blocking rule.", "Engelleme kuralı yok.") }} }
                                }
                            } else {
                                div { class: "group fwlist",
                                    for g in groups {
                                        if let (Some(tg), true) = (g.target.clone().filter(|t| confirm().as_deref() == Some(t.as_str())), fw::CAN_CHANGE) {
                                            div { key: "{g.name}", class: "row", style: "flex-direction:column;align-items:stretch;gap:4px;padding-top:10px;padding-bottom:10px",
                                                div { style: "display:flex;align-items:center;gap:8px",
                                                    span { class: "grow",
                                                        {match (mac, allow) {
                                                            (true, true) => t!("Block incoming connections to {}?", "{} uygulamasına gelen bağlantılar engellensin mi?", g.name),
                                                            (true, false) => t!("Allow incoming connections to {} again?", "{} uygulamasına gelen bağlantılara yeniden izin verilsin mi?", g.name),
                                                            _ => t!("Turn off incoming connections to {}?", "{} gelen bağlantı izni kapatılsın mı?", g.name),
                                                        }}
                                                    }
                                                    button { class: "btn sm ghost", onclick: move |_| confirm.set(None), {ts("Cancel", "Vazgeç")} }
                                                    button { class: "btn sm pri", onclick: { let tg = tg.clone(); move |_| { let mut c = change; c(tg.clone(), !allow) } },
                                                        {match (mac, allow) { (true, true) => ts("Block", "Engelle"), (true, false) => ts("Allow", "İzin ver"), _ => ts("Turn off", "Kapat") }}
                                                    }
                                                }
                                                if allow {
                                                    span { class: "note",
                                                        {if mac {
                                                            t!("Other devices won't be able to connect to {}. You can allow it again any time.", "Diğer cihazlar {} uygulamasına bağlanamaz. İstediğiniz zaman yeniden izin verebilirsiniz.", g.name)
                                                        } else {
                                                            t!("The rules aren't deleted, only turned off. Other devices won't be able to connect to {}. You can turn them back on any time.", "Kurallar silinmez, yalnızca devre dışı bırakılır. Diğer cihazlar {} uygulamasına bağlanamaz. İstediğiniz zaman yeniden açabilirsiniz.", g.name)
                                                        }}
                                                    }
                                                }
                                            }
                                        } else {
                                            div { key: "{g.name}", class: "row",
                                                span { class: "grow ell", "{g.name}" }
                                                span { class: "val ell", style: "max-width:300px", {g.detail()} }
                                                span { class: "tag line",
                                                    {if !g.system { ts("app", "uygulama") } else if cfg!(windows) { "Windows" } else { ts("system", "sistem") }}
                                                }
                                                if fw::CAN_CHANGE && (allow || mac) {
                                                    if let Some(tg) = g.target.clone() {
                                                        button { class: btn("btn sm", working()), style: "flex:none", onclick: move |_| confirm.set(Some(tg.clone())),
                                                            {match (mac, allow) { (true, true) => ts("Block", "Engelle"), (true, false) => ts("Allow", "İzin ver"), _ => ts("Turn off", "Kapat") }}
                                                        }
                                                    } else {
                                                        span { style: "width:62px;flex:none" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if !off_list().is_empty() {
                                div { class: "cap", style: "margin:4px 0 0 4px", {t!("Turned off by Asbrun ({})", "Asbrun'un kapattıkları ({})", off_list().len())} }
                                div { class: "group fwlist",
                                    for o in off_list() {
                                        div { key: "{o.app}", class: "row",
                                            span { class: "grow ell", style: "color:{p.faint}", "{o.app}" }
                                            span { class: "val", {ts("off", "kapalı")} }
                                            button { class: btn("btn sm", working()), style: "flex:none", onclick: { let a = o.app.clone(); move |_| { let mut c = change; c(a.clone(), true) } }, {ts("Turn back on", "Yeniden aç")} }
                                        }
                                    }
                                }
                            }
                        }
                        p { class: "note",
                            {if fw::CAN_CHANGE {
                                ts(
                                    "Asbrun changes a rule only when you confirm it, one app at a time, and never the system's own rules. Only enabled rules for incoming connections on the network in use are listed, merged per app; outgoing rules are left out because outgoing traffic is usually allowed.",
                                    "Asbrun bir kuralı yalnızca siz onaylayınca, her seferinde tek uygulama için değiştirir; sistemin kendi kurallarına dokunmaz. Yalnızca kullanılan ağda gelen bağlantılar için etkin kurallar, uygulama başına birleştirilerek listelenir; giden trafiğe genellikle izin verildiğinden giden kurallar gösterilmez.",
                                )
                            } else {
                                ts(
                                    "Read-only: Asbrun doesn't change ufw or firewalld rules; use your firewall tool, for example `sudo ufw deny <port>`. Only enabled rules for incoming connections are listed.",
                                    "Yalnızca okur: Asbrun ufw veya firewalld kurallarını değiştirmez; güvenlik duvarı aracınızı kullanın, örneğin `sudo ufw deny <port>`. Yalnızca gelen bağlantılar için etkin kurallar listelenir.",
                                )
                            }}
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Apps & connections

#[component]
fn AppsPage() -> Element {
    use asbrun::connections as cx;
    let ui = use_ui();
    let p = ui.pal();
    let mut data = use_signal(|| None::<Result<Vec<cx::Conn>, String>>);
    let mut loading = use_signal(|| false);
    let mut at = use_signal(|| None::<String>);
    let mut tab = use_signal(|| 0usize);
    // Screenshots show the first app opened.
    let open = use_signal(|| crate::app::screenshot_mode().then(|| "chrome.exe".to_string()));
    let mut load = move || {
        if loading() {
            return;
        }
        loading.set(true);
        spawn(async move {
            let demo = crate::app::screenshot_mode();
            let got = crate::worker::blocking(move || if demo { Ok(cx::demo()) } else { cx::read().map_err(|e| format!("{e:#}")) }).await.and_then(|r| r);
            data.set(Some(got));
            at.set(Some(crate::app::now()));
            loading.set(false);
        });
    };
    use_hook(load);
    let listening = tab() == 1;
    let state = data();
    let tabs = vec![ts("Connected", "Bağlı").to_string(), ts("Listening", "Dinleyen").to_string()];
    rsx! {
        Head {
            title: ts("Apps & connections", "Uygulamalar ve bağlantılar").to_string(),
            sub: ts("Which apps use the network, and where they connect.", "Ağı kullanan uygulamalar ve bağlandıkları yerler.").to_string(),
            if let Some(at) = at() {
                span { class: "note", style: "margin-bottom:9px", {t!("Updated {at}", "Güncellendi {at}")} }
            }
            Seg { items: tabs, on: tab(), onpick: move |i| tab.set(i) }
            button { class: btn("btn", loading()), onclick: move |_| load(),
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Refresh", "Yenile")}
            }
        }
        div { class: "content",
            match state {
                None => rsx! { div { class: "empty", div { class: "t", {ts("Reading connections…", "Bağlantılar okunuyor…")} } } },
                Some(Err(e)) => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Couldn't read the connections", "Bağlantılar okunamadı")} }
                        div { class: "mono", style: "max-width:560px", "{e}" }
                    }
                },
                Some(Ok(conns)) => {
                    let (napps, n, internet, reach) = cx::summary(&conns);
                    let apps = cx::by_app(&conns, listening);
                    rsx! {
                        div { class: "stats",
                            div { class: "stat", div { class: "k", {ts("Apps online", "Bağlı uygulama")} } div { class: "v big", "{napps}" } }
                            div { class: "stat", div { class: "k", {ts("Open connections", "Açık bağlantı")} } div { class: "v big", "{n}" }
                                div { class: "s", {t!("{internet} internet · {} local network", "{internet} internet · {} yerel ağ", n - internet)} } }
                            div { class: "stat", div { class: "k", {ts("Listening for others", "Bağlantı bekleyen")} } div { class: "v big", {t!("{reach} apps", "{reach} uygulama")} }
                                div { class: "s", {ts("reachable from your network", "ağınızdan ulaşılabilir")} } }
                        }
                        if apps.is_empty() {
                            div { class: "empty", style: "flex:none;height:120px",
                                div { {if listening { ts("No app is waiting for connections.", "Bağlantı bekleyen uygulama yok.") } else { ts("No app has a connection open right now.", "Şu an açık bağlantısı olan uygulama yok.") }} }
                            }
                        } else {
                            div { class: "group apps",
                                for a in apps {
                                    AppRow { key: "{a.name}", app: a.clone(), open }
                                }
                            }
                        }
                        p { class: "note",
                            {ts(
                                "A snapshot of the connections your system lists right now, without the computer itself (127.0.0.1). Read-only: nothing is sent, nothing is saved and addresses aren't looked up. How much data each app uses isn't shown: the system doesn't give it per app without deeper tracing.",
                                "Sisteminizin şu an listelediği bağlantıların anlık görüntüsü; bilgisayarın kendi içindeki bağlantılar (127.0.0.1) hariç. Yalnızca okur: hiçbir şey gönderilmez, kaydedilmez ve adresler sorgulanmaz. Uygulama başına veri kullanımı gösterilmez: sistem bunu derin izleme olmadan uygulama başına vermez.",
                            )}
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn AppRow(app: asbrun::connections::App, open: Signal<Option<String>>) -> Element {
    use asbrun::connections::{self as cx, Proto};
    let ui = use_ui();
    let is_open = open().as_deref() == Some(app.name.as_str());
    let name = app.name.clone();
    let (tcp, udp) = (app.count(Proto::Tcp), app.count(Proto::Udp));
    let split = match (tcp, udp) {
        (t, 0) => format!("TCP {t}"),
        (0, u) => format!("UDP {u}"),
        (t, u) => format!("TCP {t} · UDP {u}"),
    };
    let n = app.conns.len();
    let icon: &'static str = if is_open { "down" } else { "chev" };
    let faint = ui.pal().faint.to_string();
    let system = cx::is_system_app(&app.name);
    // Same address, place and state on one line, with a count.
    let mut lines: Vec<(String, &'static str, String, usize)> = Vec::new();
    for c in &app.conns {
        let addr = match &c.remote { Some((ip, port)) => cx::endpoint(ip, *port), None => cx::endpoint(&c.local_ip, c.local_port) };
        let (place, state) = (cx::scope_text(c), cx::state_text(c));
        match lines.iter_mut().find(|l| l.0 == addr && l.1 == place && l.2 == state) {
            Some(l) => l.3 += 1,
            None => lines.push((addr, place, state, 1)),
        }
    }
    let more = lines.len().saturating_sub(12);
    lines.truncate(12);
    rsx! {
        div { class: "row click", onclick: move |_| open.set(if is_open { None } else { Some(name.clone()) }),
            span { class: "grow ell", style: "font-weight:500", "{app.name}" }
            if system {
                span { class: "tag line", "Windows" }
            }
            span { class: "val", {t!("{n} connections", "{n} bağlantı")} }
            span { class: "note split", "{split}" }
            Icon { name: icon, color: faint, size: 14 }
        }
        if is_open {
            div { class: "conns mono",
                for (i, (addr, place, state, count)) in lines.into_iter().enumerate() {
                    div { key: "{i}", class: "c",
                        span { class: "a", "{addr}" }
                        span { class: "x", {if count > 1 { format!("×{count}") } else { String::new() }} }
                        span { class: "w", "{place}" }
                        span { class: "w", "{state}" }
                    }
                }
                if more > 0 {
                    div { class: "c note", {t!("+ {more} more", "+ {more} tane daha")} }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Usage / History (saved history)

/// Shown on Usage and History while saving is off.
#[component]
fn HistoryOff(what: String) -> Element {
    let ui = use_ui();
    rsx! {
        div { class: "band soft",
            div { class: "grow",
                div { class: "t", "{what}" }
                div { class: "d",
                    {ts(
                        "Turn it on to keep, on this computer only: hourly download and upload totals per adapter, your speed test results, and the reports of the checks and repairs you run. No apps, sites or Wi-Fi networks. Kept 90 days, counted only while Asbrun is open.",
                        "Açarsanız yalnızca bu bilgisayarda şunlar tutulur: bağdaştırıcı başına saatlik indirme ve yükleme toplamları, hız testi sonuçlarınız ve çalıştırdığınız kontrol ve onarımların raporları. Uygulamalar, siteler ve Wi-Fi ağları tutulmaz. 90 gün saklanır, yalnızca Asbrun açıkken sayılır.",
                    )}
                }
            }
            button { class: "btn pri", onclick: move |_| ui.set_history(true), {ts("Turn on", "Aç")} }
        }
    }
}

/// "Turn off" / "Delete history" with an inline confirmation.
/// Shown when an unreadable history file was moved aside, until dismissed.
#[component]
fn BadHistoryNotice() -> Element {
    let ui = use_ui();
    let _ = ui.history_rev.read();
    // Debug builds: ASBRUN_DEV_BAD=1 shows the notice (screenshots).
    let demo = crate::app::screenshot_mode();
    let file = if demo { crate::app::dev_flag("ASBRUN_DEV_BAD").then(|| std::path::PathBuf::from("history.json.bad")) } else { asbrun::history::bad_file() };
    let Some(file) = file else { return rsx! {} };
    let folder = file.parent().map(|d| d.display().to_string()).unwrap_or_default();
    rsx! {
        div { class: "band soft", style: "flex-shrink:0",
            div { class: "grow",
                div { class: "t", {ts("Saved history couldn't be read, so it started fresh", "Kayıtlı geçmiş okunamadı, yeniden başlatıldı")} }
                div { class: "d", {ts("The old file wasn't deleted; it's kept as history.json.bad in the same folder.", "Bozuk dosya silinmedi; history.json.bad adıyla aynı klasörde duruyor.")} }
            }
            if !demo {
                button { class: "btn sm", onclick: move |_| { if let Err(e) = asbrun::open_url(&folder) { ui.notify(false, format!("{e:#}")); } }, {ts("Open folder", "Klasörü aç")} }
            }
            button { class: "btn sm", onclick: move |_| { if !demo { asbrun::history::dismiss_bad(); } let mut r = ui.history_rev; *r.write() += 1; }, {ts("OK", "Tamam")} }
        }
    }
}

#[component]
fn HistoryControls() -> Element {
    let ui = use_ui();
    let mut confirm = use_signal(|| None::<bool>);
    rsx! {
        div { style: "display:flex;justify-content:space-between;align-items:center;gap:12px",
            span { class: "note",
                {match confirm() {
                    Some(true) => ts("Turn off and delete everything saved so far?", "Kapatılsın ve şimdiye kadar kaydedilenlerin hepsi silinsin mi?"),
                    Some(false) => ts("Delete everything saved so far? Saving stays on.", "Şimdiye kadar kaydedilenlerin hepsi silinsin mi? Kayıt açık kalır."),
                    None => ts("Saved on this computer only, for 90 days. Counted while Asbrun is open.", "Yalnızca bu bilgisayarda, 90 gün saklanır. Asbrun açıkken sayılır."),
                }}
            }
            div { style: "display:flex;gap:8px;flex:none",
                if let Some(off) = confirm() {
                    button { class: "btn sm ghost", onclick: move |_| confirm.set(None), {ts("Cancel", "Vazgeç")} }
                    button { class: "btn sm pri", onclick: move |_| { if off { ui.set_history(false) } else { ui.clear_history() } confirm.set(None); },
                        {if off { ts("Turn off and delete", "Kapat ve sil") } else { ts("Delete", "Sil") }}
                    }
                } else {
                    button { class: "btn sm", onclick: move |_| confirm.set(Some(true)), {ts("Turn off", "Kapat")} }
                    button { class: "btn sm", onclick: move |_| confirm.set(Some(false)), {ts("Delete history", "Geçmişi sil")} }
                }
            }
        }
    }
}

fn weekday(date: &str) -> String {
    use chrono::Datelike;
    let Ok(d) = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") else { return date.to_string() };
    let i = d.weekday().num_days_from_monday() as usize;
    let en = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let tr = ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"];
    ts(en[i], tr[i]).to_string()
}

#[component]
fn UsagePage() -> Element {
    use asbrun::history;
    use asbrun::live::fmt_bytes;
    let ui = use_ui();
    let mut range = use_signal(|| 1usize);
    let _ = ui.history_rev.read();
    let on = history::enabled();
    // Refresh while open: the recorder adds a minute at a time.
    use_hook(move || {
        spawn(async move {
            loop {
                crate::worker::sleep(std::time::Duration::from_secs(60)).await;
                let mut rev = ui.history_rev;
                *rev.write() += 1;
            }
        });
    });
    let store = history::snapshot();
    let r = range();
    let days = [1i64, 7, 30][r];
    let from = history::day(days - 1);
    // (label, rx, tx) per bar.
    let bars: Vec<(String, u64, u64)> = if r == 0 {
        store.by_hour(&from).iter().enumerate().map(|(h, v)| (if h % 6 == 0 { format!("{h:02}") } else { String::new() }, v.0, v.1)).collect()
    } else {
        let m = store.by_day(&from);
        (0..days)
            .rev()
            .map(|i| {
                let d = history::day(i);
                let v = m.get(&d).copied().unwrap_or((0, 0));
                let label = if days == 7 { weekday(&d) } else if i % 5 == 0 { d[8..].to_string() } else { String::new() };
                (label, v.0, v.1)
            })
            .collect()
    };
    let rx: u64 = bars.iter().map(|b| b.1).sum();
    let tx: u64 = bars.iter().map(|b| b.2).sum();
    let peak = bars.iter().enumerate().max_by_key(|(_, b)| b.1 + b.2).filter(|(_, b)| b.1 + b.2 > 0);
    let (peak_k, peak_v, peak_s) = match peak {
        Some((i, b)) if r == 0 => (ts("Busiest hour", "En yoğun saat"), format!("{i:02}:00"), fmt_bytes((b.1 + b.2) as f64)),
        Some((i, b)) => {
            let d = history::day(days - 1 - i as i64);
            (ts("Busiest day", "En yoğun gün"), if days == 7 { weekday(&d) } else { format!("{} {}", weekday(&d), &d[8..]) }, fmt_bytes((b.1 + b.2) as f64))
        }
        None => (ts("Busiest day", "En yoğun gün"), "—".to_string(), String::new()),
    };
    let max = bars.iter().map(|b| b.1 + b.2).max().unwrap_or(0).max(1);
    let adapters = store.by_adapter(&from);
    let ranges = vec![ts("Today", "Bugün").to_string(), ts("7 days", "7 gün").to_string(), ts("30 days", "30 gün").to_string()];
    rsx! {
        Head {
            title: ts("Usage", "Kullanım").to_string(),
            sub: ts("How much data your adapters moved, by day.", "Bağdaştırıcılarınızın gün gün ne kadar veri aktardığı.").to_string(),
            if on {
                Seg { items: ranges, on: r, onpick: move |i| range.set(i) }
            }
        }
        div { class: "content",
            BadHistoryNotice {}
            if !on {
                HistoryOff { what: ts("Usage history is off", "Kullanım geçmişi kapalı").to_string() }
            } else {
                div { class: "stats",
                    div { class: "stat", div { class: "k", {ts("↓ Downloaded", "↓ İndirilen")} } div { class: "v big", {fmt_bytes(rx as f64)} } }
                    div { class: "stat", div { class: "k", {ts("↑ Uploaded", "↑ Yüklenen")} } div { class: "v big", {fmt_bytes(tx as f64)} } }
                    div { class: "stat", div { class: "k", "{peak_k}" } div { class: "v big", "{peak_v}" } div { class: "s", "{peak_s}" } }
                }
                div { class: "group usage",
                    if rx + tx == 0 {
                        div { class: "empty", style: "height:120px;flex:none",
                            div { {ts("Nothing counted yet for this period. Asbrun adds traffic every minute while it's open.", "Bu dönem için henüz bir şey sayılmadı. Asbrun açıkken her dakika trafiği ekler.")} }
                        }
                    } else {
                        div { class: "bars",
                            for (i, b) in bars.iter().enumerate() {
                                div { key: "{i}", class: "bar",
                                    div { class: "fill", style: "height:{(b.1 + b.2) as f64 * 100.0 / max as f64:.1}%" }
                                }
                            }
                        }
                        div { class: "bars labels",
                            for (i, b) in bars.iter().enumerate() {
                                span { key: "{i}", class: "bar", "{b.0}" }
                            }
                        }
                    }
                }
                if !adapters.is_empty() {
                    div { class: "group",
                        for (name, arx, atx) in adapters {
                            div { key: "{name}", class: "row",
                                span { class: "grow", "{name}" }
                                span { class: "val", {format!("{} ↓ · {} ↑", fmt_bytes(arx as f64), fmt_bytes(atx as f64))} }
                            }
                        }
                    }
                }
                HistoryControls {}
            }
        }
    }
}

#[component]
fn HistoryPage() -> Element {
    use asbrun::history::{self, Kind};
    let ui = use_ui();
    let mut filter = use_signal(|| 0usize);
    let open = use_signal(|| None::<String>);
    let _ = ui.history_rev.read();
    let on = history::enabled();
    let store = history::snapshot();
    let f = filter();
    let mut events: Vec<history::Event> = store
        .events
        .into_iter()
        .filter(|e| match f {
            1 => e.kind == Kind::Repair,
            2 => e.kind == Kind::Test,
            _ => true,
        })
        .collect();
    events.reverse();
    // Group by day, newest first.
    let mut groups: Vec<(String, Vec<history::Event>)> = Vec::new();
    for e in events {
        let d = e.t.get(..10).unwrap_or("").to_string();
        match groups.last_mut() {
            Some((g, v)) if *g == d => v.push(e),
            _ => groups.push((d, vec![e])),
        }
    }
    let (today, yesterday) = (history::day(0), history::day(1));
    let filters = vec![ts("All", "Tümü").to_string(), ts("Repairs", "Onarımlar").to_string(), ts("Tests", "Testler").to_string()];
    rsx! {
        Head {
            title: ts("History", "Geçmiş").to_string(),
            sub: ts("Past checks and repairs, newest first.", "Geçmiş kontroller ve onarımlar, en yenisi üstte.").to_string(),
            if on {
                Seg { items: filters, on: f, onpick: move |i| filter.set(i) }
            }
        }
        div { class: "content",
            BadHistoryNotice {}
            if !on {
                HistoryOff { what: ts("History is off", "Geçmiş kapalı").to_string() }
            } else {
                if groups.is_empty() {
                    div { class: "empty", style: "flex:none;height:140px",
                        div { class: "t", {ts("Nothing saved yet", "Henüz kayıt yok")} }
                        div { {ts("Checks and repairs you run from now on appear here.", "Bundan sonra çalıştırdığınız kontroller ve onarımlar burada görünür.")} }
                    }
                }
                for (d, list) in groups {
                    div { key: "{d}", style: "display:flex;flex-direction:column;gap:6px",
                        div { class: "cap", style: "margin:0 0 0 4px",
                            {if d == today { ts("Today", "Bugün").to_string() } else if d == yesterday { ts("Yesterday", "Dün").to_string() } else { format!("{} {}", weekday(&d), d) }}
                        }
                        div { class: "group hist",
                            for e in list {
                                HistRow { key: "{e.t}{e.title}", e: e.clone(), open }
                            }
                        }
                    }
                }
                HistoryControls {}
            }
        }
    }
}

#[component]
fn HistRow(e: asbrun::history::Event, open: Signal<Option<String>>) -> Element {
    use asbrun::history::Kind;
    let ui = use_ui();
    let id = format!("{}{}", e.t, e.title);
    let is_open = open().as_deref() == Some(id.as_str());
    let status = match (e.ok, e.kind) {
        (false, _) => ts("Failed", "Başarısız"),
        (true, Kind::Repair) => ts("Done", "Tamamlandı"),
        _ => ts("Finished", "Bitti"),
    };
    let time = e.t.get(11..16).unwrap_or("").to_string();
    let tag = if e.ok { "tag" } else { "tag bad" };
    let icon: &'static str = if is_open { "down" } else { "chev" };
    let faint = ui.pal().faint.to_string();
    rsx! {
        div { class: "row click", onclick: move |_| open.set(if is_open { None } else { Some(id.clone()) }),
            span { class: "time", "{time}" }
            span { class: "grow ell", "{e.title}" }
            span { class: tag, "{status}" }
            Icon { name: icon, color: faint, size: 14 }
        }
        if is_open {
            div { class: "mono histdetail", "{e.detail}" }
        }
    }
}

// ------------------------------------------------------------------ Live monitor

/// Live traffic of one adapter while the page is open.
#[derive(Clone, PartialEq, Default)]
struct Track {
    /// (download, upload) bits/s, oldest first, at most 60.
    hist: Vec<(f64, f64)>,
    last: Option<(std::time::Instant, asbrun::live::Counter)>,
    first: Option<(std::time::Instant, asbrun::live::Counter)>,
    peak: (f64, f64),
}

#[component]
fn LivePage() -> Element {
    use asbrun::live;
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    let ui = use_ui();
    let p = ui.pal();
    let mut picked = use_signal(|| 0usize);
    let mut paused = use_signal(|| false);
    let mut tracks = use_signal(BTreeMap::<String, Track>::new);
    let mut error = use_signal(|| None::<String>);
    let cancel = use_hook(|| Arc::new(AtomicBool::new(false)));
    {
        let cancel = cancel.clone();
        use_drop(move || cancel.store(true, Ordering::Relaxed));
    }
    use_hook(move || {
        if ui.adapters.peek().is_none() {
            ui.load_adapters();
        }
        if crate::app::screenshot_mode() {
            let hist = live::demo_series();
            let peak = hist.iter().fold((0.0f64, 0.0f64), |a, b| (a.0.max(b.0), a.1.max(b.1)));
            let now = std::time::Instant::now();
            let c = |rx, tx| live::Counter { name: "Ethernet".into(), rx_bytes: rx, tx_bytes: tx };
            let t = Track { hist, last: Some((now, c(388_000_000, 24_000_000))), first: Some((now - std::time::Duration::from_secs(128), c(0, 0))), peak };
            tracks.write().insert("Ethernet".into(), t);
            return;
        }
        let queue: Arc<Mutex<Vec<live::Snapshot>>> = Arc::default();
        let (q, c) = (queue.clone(), cancel.clone());
        let failed: Arc<Mutex<Option<String>>> = Arc::default();
        let f2 = failed.clone();
        std::thread::spawn(move || {
            if let Err(e) = live::watch(&c, &mut |s| {
                q.lock().unwrap_or_else(|e| e.into_inner()).push(s);
                true
            }) {
                *f2.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{e:#}"));
            }
        });
        let cancel = cancel.clone();
        spawn(async move {
            while !cancel.load(Ordering::Relaxed) {
                crate::worker::sleep(std::time::Duration::from_millis(300)).await;
                if let Some(e) = failed.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    error.set(Some(e));
                }
                let snaps: Vec<live::Snapshot> = std::mem::take(&mut *queue.lock().unwrap_or_else(|e| e.into_inner()));
                if snaps.is_empty() {
                    continue;
                }
                let frozen = *paused.peek();
                let mut map = tracks.write();
                for s in snaps {
                    for cur in s.counters {
                        let t = map.entry(cur.name.clone()).or_default();
                        if let Some((at, prev)) = &t.last {
                            let (rx, tx) = live::rates(prev, &cur, s.at.duration_since(*at).as_secs_f64());
                            if !frozen {
                                t.hist.push((rx, tx));
                                if t.hist.len() > 60 {
                                    t.hist.remove(0);
                                }
                                t.peak = (t.peak.0.max(rx), t.peak.1.max(tx));
                            }
                        }
                        if t.first.is_none() {
                            t.first = Some((s.at, cur.clone()));
                        }
                        t.last = Some((s.at, cur));
                    }
                }
            }
        });
    });
    // Adapters to offer: up and physical, the one in use first.
    let adapters: Vec<(String, String)> = ui
        .adapters
        .read()
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|l| l.iter().filter(|a| a.up && !a.is_virtual).map(|a| (a.name.clone(), asbrun::live::counter_name(a))).collect())
        .unwrap_or_default();
    let adapters = if crate::app::screenshot_mode() { vec![("Ethernet".to_string(), "Ethernet".to_string()), ("Wi-Fi".to_string(), "Wi-Fi".to_string())] } else { adapters };
    let idx = picked().min(adapters.len().saturating_sub(1));
    let names: Vec<String> = adapters.iter().map(|a| a.0.clone()).collect();
    let key = adapters.get(idx).map(|a| a.1.clone()).unwrap_or_default();
    let t = tracks.read().get(&key).cloned().unwrap_or_default();
    let now = t.hist.last().copied();
    let dash = || "—".to_string();
    let (total_rx, total_tx) = match (&t.first, &t.last) {
        (Some((_, f)), Some((_, l))) => (l.rx_bytes.saturating_sub(f.rx_bytes) as f64, l.tx_bytes.saturating_sub(f.tx_bytes) as f64),
        _ => (0.0, 0.0),
    };
    let top = live::nice_max(t.hist.iter().fold(0.0f64, |m, s| m.max(s.0).max(s.1)));
    let (w, h) = (600.0f64, 150.0f64);
    let pt = |i: usize, v: f64| {
        let x = w - (t.hist.len() - 1 - i) as f64 * (w / 59.0);
        let y = h - 1.0 - (v / top).min(1.0) * (h - 12.0);
        (x, y)
    };
    let line = |sel: fn(&(f64, f64)) -> f64| -> String {
        t.hist.iter().enumerate().map(|(i, s)| { let (x, y) = pt(i, sel(s)); format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { " L" }) }).collect()
    };
    let down = line(|s| s.0);
    let up = line(|s| s.1);
    let area = if t.hist.len() > 1 {
        let (x0, _) = pt(0, 0.0);
        format!("{down} L{w:.1} {:.1} L{x0:.1} {:.1} Z", h - 1.0, h - 1.0)
    } else {
        String::new()
    };
    let fill = if ui.dark.read().to_owned() { "rgba(241,239,234,0.10)" } else { "rgba(20,20,19,0.08)" };
    let grid = if ui.dark.read().to_owned() { "#333331" } else { "#DDD9D0" };
    let top_label = live::fmt_bps(top);
    rsx! {
        Head {
            title: ts("Live monitor", "Canlı izleme").to_string(),
            sub: ts("Watch traffic on your adapters as it happens.", "Bağdaştırıcılarınızdaki trafiği anlık izleyin.").to_string(),
            if names.len() > 1 {
                Seg { items: names.clone(), on: idx, onpick: move |i| picked.set(i) }
            }
            button { class: "btn", onclick: move |_| paused.set(!paused()),
                if paused() { {ts("Resume", "Devam et")} } else { {ts("Pause", "Duraklat")} }
            }
        }
        div { class: "content",
            if let Some(e) = error() {
                div { class: "band soft", div { class: "grow", div { class: "t", {ts("Live monitoring stopped", "Canlı izleme durdu")} } div { class: "d", "{e}" } } }
            }
            if adapters.is_empty() {
                div { class: "empty", div { class: "t", {ts("No connected adapter", "Bağlı bağdaştırıcı yok")} } }
            } else {
                div { class: "stats",
                    div { class: "stat", div { class: "k", {ts("↓ Download now", "↓ Anlık indirme")} }
                        div { class: "v big", {now.map(|n| live::fmt_bps(n.0)).unwrap_or_else(dash)} }
                        div { class: "s", {now.map(|n| format!("{}/s", live::fmt_bytes(n.0 / 8.0))).unwrap_or_default()} } }
                    div { class: "stat", div { class: "k", {ts("↑ Upload now", "↑ Anlık yükleme")} }
                        div { class: "v big", {now.map(|n| live::fmt_bps(n.1)).unwrap_or_else(dash)} }
                        div { class: "s", {now.map(|n| format!("{}/s", live::fmt_bytes(n.1 / 8.0))).unwrap_or_default()} } }
                    div { class: "stat", div { class: "k", {ts("Peak", "En yüksek")} }
                        div { class: "v big", {if t.hist.is_empty() { dash() } else { format!("{:.0} / {:.0}", t.peak.0 / 1e6, t.peak.1 / 1e6) }} }
                        div { class: "s", {ts("Mbit/s ↓ / ↑", "Mbit/s ↓ / ↑")} } }
                    div { class: "stat", div { class: "k", {ts("Since you opened", "Açtığınızdan beri")} }
                        div { class: "v big", {live::fmt_bytes(total_rx + total_tx)} }
                        div { class: "s", {format!("↓ {} · ↑ {}", live::fmt_bytes(total_rx), live::fmt_bytes(total_tx))} } }
                }
                div { class: "group", style: "padding:12px 14px",
                    div { style: "display:flex;justify-content:space-between;margin-bottom:6px",
                        span { class: "note", if paused() { {ts("Paused", "Duraklatıldı")} } else { {ts("Last 60 seconds", "Son 60 saniye")} } }
                        span { class: "note", style: "display:flex;align-items:center;gap:6px",
                            span { style: "width:12px;height:2px;background:{p.text}" }
                            {ts("Download", "İndirme")}
                            span { style: "width:12px;height:0;border-top:2px dashed {p.faint};margin-left:8px" }
                            {ts("Upload", "Yükleme")}
                            span { style: "margin-left:8px", {t!("scale {}", "ölçek {}", top_label)} }
                        }
                    }
                    if t.hist.len() < 2 {
                        div { class: "empty", style: "height:150px;flex:none", div { {ts("Collecting the first readings…", "İlk ölçümler alınıyor…")} } }
                    } else {
                        svg { view_box: "0 0 600 150", width: "100%", height: "150",
                            line { x1: "0", y1: "11", x2: "600", y2: "11", stroke: "{grid}", stroke_width: "1" }
                            line { x1: "0", y1: "80", x2: "600", y2: "80", stroke: "{grid}", stroke_width: "1" }
                            line { x1: "0", y1: "149", x2: "600", y2: "149", stroke: "{grid}", stroke_width: "1" }
                            path { d: "{area}", fill: "{fill}" }
                            path { d: "{down}", fill: "none", stroke: "{p.text}", stroke_width: "2" }
                            path { d: "{up}", fill: "none", stroke: "{p.faint}", stroke_width: "1.5", stroke_dasharray: "4 3" }
                        }
                        div { style: "display:flex;justify-content:space-between;margin-top:2px",
                            span { class: "note", {ts("60 s ago", "60 sn önce")} }
                            span { class: "note", {ts("now", "şimdi")} }
                        }
                    }
                }
                p { class: "note",
                    {ts(
                        "Updated every second from the adapter's own byte counters: all traffic on the adapter, from every app. Nothing is saved; the graph lives in memory and stops when you leave this page.",
                        "Her saniye bağdaştırıcının kendi bayt sayaçlarından güncellenir: bağdaştırıcıdaki tüm uygulamaların trafiği. Hiçbir şey kaydedilmez; grafik bellekte tutulur ve bu sayfadan çıkınca durur.",
                    )}
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Ethernet

#[component]
fn EthernetPage() -> Element {
    use asbrun::ethernet::{findings, fmt_count, fmt_pct, verdict};
    let ui = use_ui();
    let p = ui.pal();
    let mut picked = use_signal(|| 0usize);
    use_hook(move || {
        if ui.ethernet.peek().is_none() {
            ui.load_ethernet();
        }
    });
    let loading = *ui.ethernet_loading.read();
    let watching = *ui.ethernet_watching.read();
    let at = ui.ethernet_at.read().clone();
    let state = ui.ethernet.read().clone();
    let links = match &state {
        Some(Ok(v)) => v.clone(),
        _ => Vec::new(),
    };
    let names: Vec<String> = links.iter().map(|l| l.name.clone()).collect();
    let idx = picked().min(links.len().saturating_sub(1));
    rsx! {
        Head {
            title: "Ethernet".to_string(),
            sub: ts("Check the cable connection.", "Kablo bağlantısını kontrol edin.").to_string(),
            if names.len() > 1 {
                Seg { items: names.clone(), on: idx, onpick: move |i| picked.set(i) }
            }
            if let Some(at) = at {
                span { class: "note", style: "margin-bottom:9px", {t!("Updated {at}", "Güncellendi {at}")} }
            }
            button { class: btn("btn", loading || watching), onclick: move |_| ui.load_ethernet(),
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Refresh", "Yenile")}
            }
        }
        div { class: "content",
            match state {
                None => rsx! { div { class: "empty", div { class: "t", {ts("Reading the Ethernet adapters…", "Ethernet bağdaştırıcıları okunuyor…")} } } },
                Some(Err(e)) => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Couldn't read the Ethernet adapters", "Ethernet bağdaştırıcıları okunamadı")} }
                        div { class: "mono", style: "max-width:560px", "{e}" }
                    }
                },
                Some(Ok(_)) if links.is_empty() => rsx! {
                    div { class: "empty",
                        Icon { name: "pulse", color: p.faint.to_string(), size: 30 }
                        div { class: "t", {ts("No Ethernet adapter found", "Ethernet bağdaştırıcısı bulunamadı")} }
                        div { {ts("This page checks wired connections. This device has no Ethernet port, or it is turned off.", "Bu sayfa kablolu bağlantıları kontrol eder. Bu cihazda Ethernet portu yok ya da kapalı.")} }
                    }
                },
                Some(Ok(_)) => {
                    let l = links[idx].clone();
                    let watch = ui.ethernet_watch.read().clone().filter(|(n, _)| *n == l.name).map(|(_, c)| c);
                    let f = findings(&l, watch.as_ref());
                    let (headline, detail) = verdict(&l, &f, watch.is_some());
                    let c = l.counters;
                    let dash = || "—".to_string();
                    let w = |v: fn(&asbrun::ethernet::Counters) -> u64| watch.as_ref().map(|c| fmt_count(v(c))).unwrap_or_else(dash);
                    let name = l.name.clone();
                    rsx! {
                        div { class: "band soft",
                            div { class: "grow", div { class: "t", "{headline}" } div { class: "d", "{detail}" } }
                        }
                        div { class: "stats",
                            div { class: "stat", div { class: "k", {ts("Cable", "Kablo")} }
                                div { class: "v", {if l.connected { ts("Connected", "Bağlı") } else { ts("Unplugged", "Takılı değil") }} }
                                div { class: "s", {l.link_changes.map(|n| t!("{n} drop(s) since start-up", "açılıştan beri {n} kopma")).unwrap_or_default()} }
                            }
                            div { class: "stat", div { class: "k", {ts("Link speed", "Bağlantı hızı")} }
                                div { class: "v", {l.speed_bps.filter(|_| l.connected).map(asbrun::adapters::format_speed).unwrap_or_else(dash)} }
                                div { class: "s", {l.capable_bps().map(|c| t!("adapter max {}", "en çok {}", asbrun::adapters::format_speed(c))).unwrap_or_default()} }
                            }
                            div { class: "stat", div { class: "k", {ts("Duplex", "Çift yönlülük")} }
                                div { class: "v", {match l.full_duplex.filter(|_| l.connected) { Some(true) => ts("Full", "Tam").to_string(), Some(false) => ts("Half", "Yarım").to_string(), None => dash() }} }
                                div { class: "s", {match l.full_duplex.filter(|_| l.connected) { Some(true) => ts("both ways at once", "iki yön aynı anda"), Some(false) => ts("one way at a time", "tek seferde tek yön"), None => "" }} }
                            }
                            div { class: "stat", div { class: "k", "MTU" }
                                div { class: "v", {l.mtu.map(|m| m.to_string()).unwrap_or_else(dash)} }
                                div { class: "s", {if l.mtu == Some(1500) { ts("standard", "standart") } else { "" }} }
                            }
                        }
                        div { style: "display:flex;justify-content:space-between;align-items:center",
                            div { class: "cap", style: "margin:0 0 0 4px", {ts("Errors and dropped packets", "Hatalar ve düşen paketler")} }
                            button { class: btn("btn sm", watching || !l.connected), onclick: move |_| ui.watch_ethernet(name.clone()),
                                if watching { {ts("Watching… 10 s", "İzleniyor… 10 sn")} } else { {ts("Watch for 10 seconds", "10 saniye izle")} }
                            }
                        }
                        div { class: "group ethtab",
                            div { class: "row hd",
                                span { class: "grow" }
                                span { class: "num", {ts("Since start-up", "Açılıştan beri")} }
                                span { class: "num", {ts("Of all packets", "Tüm paketlerde")} }
                                span { class: "num", {ts("Last 10 seconds", "Son 10 saniye")} }
                            }
                            div { class: "row",
                                span { class: "grow", {ts("Received with errors", "Hatalı alınan")} }
                                span { class: "num", {fmt_count(c.rx_errors)} }
                                span { class: "num val", {fmt_pct(c.rx_errors, c.rx_packets)} }
                                span { class: "num", {w(|c| c.rx_errors)} }
                            }
                            div { class: "row",
                                span { class: "grow", {ts("Sent with errors", "Hatalı gönderilen")} }
                                span { class: "num", {fmt_count(c.tx_errors)} }
                                span { class: "num val", {fmt_pct(c.tx_errors, c.tx_packets)} }
                                span { class: "num", {w(|c| c.tx_errors)} }
                            }
                            div { class: "row",
                                span { class: "grow", {ts("Dropped (received)", "Düşen (alınan)")} }
                                span { class: "num", {fmt_count(c.rx_dropped)} }
                                span { class: "num val", {fmt_pct(c.rx_dropped, c.rx_packets)} }
                                span { class: "num", {w(|c| c.rx_dropped)} }
                            }
                            div { class: "row",
                                span { class: "grow", {ts("Packets (received / sent)", "Paket (alınan / gönderilen)")} }
                                span { class: "num", {format!("{} / {}", fmt_count(c.rx_packets), fmt_count(c.tx_packets))} }
                                span { class: "num" }
                                span { class: "num val", {watch.as_ref().map(|d| format!("{} / {}", fmt_count(d.rx_packets), fmt_count(d.tx_packets))).unwrap_or_else(dash)} }
                            }
                        }
                        p { class: "note",
                            {ts(
                                "Asbrun looks for a link stuck at 100 Mbit/s (often a worn cable or an old Cat5 cable with a broken pair), half duplex, and errors that keep growing. A few dropped packets are normal. If it warns, try another cable or router port first.",
                                "Asbrun 100 Mbit/s'de takılı kalan bağlantıya (çoğunlukla yıpranmış ya da teli kopuk eski bir Cat5 kablo), yarım çift yönlülüğe ve artmaya devam eden hatalara bakar. Birkaç düşen paket normaldir. Uyarı verirse önce başka bir kablo veya modem portu deneyin.",
                            )}
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Local devices

#[component]
fn Devices() -> Element {
    use asbrun::devices::{state_text, State};
    let ui = use_ui();
    let p = ui.pal();
    use_hook(move || {
        if ui.devices.peek().is_none() {
            ui.load_devices();
        }
    });
    let loading = *ui.devices_loading.read();
    let at = ui.devices_at.read().clone();
    let state = ui.devices.read().clone();
    rsx! {
        Head {
            title: ts("Local devices", "Yerel cihazlar").to_string(),
            sub: ts("See what else is on your network.", "Ağınızda başka nelerin olduğunu görün.").to_string(),
            if let Some(at) = at {
                span { class: "note", style: "margin-bottom:9px", {t!("Updated {at}", "Güncellendi {at}")} }
            }
            button { class: btn("btn", loading), onclick: move |_| ui.load_devices(),
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Refresh", "Yenile")}
            }
        }
        div { class: "content",
            match state {
                None => rsx! { div { class: "empty", div { class: "t", {ts("Reading the device list…", "Cihaz listesi okunuyor…")} } } },
                Some(Err(e)) => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Couldn't read the local devices", "Yerel cihazlar okunamadı")} }
                        div { class: "mono", style: "max-width:560px", "{e}" }
                    }
                },
                Some(Ok(lan)) => {
                    let total = lan.devices.len();
                    let active = lan.active();
                    let router = lan.router().map(|d| (d.ip.to_string(), d.state));
                    let kind = asbrun::adapters::kind_name(lan.kind, false);
                    let report = asbrun::devices::report(&lan);
                    rsx! {
                        div { class: "stats",
                            div { class: "stat", div { class: "k", {ts("Network", "Ağ")} } div { class: "v", "{lan.network}" } div { class: "s", {if lan.adapter == kind { lan.adapter.clone() } else { format!("{} · {kind}", lan.adapter) }} } }
                            div { class: "stat", div { class: "k", {ts("Devices seen", "Görülen cihaz")} } div { class: "v", "{total}" }
                                div { class: "s", {t!("{active} active now", "{active} tanesi şu an etkin")} } }
                            div { class: "stat", div { class: "k", {ts("Router", "Modem")} }
                                div { class: "v mono", {router.as_ref().map(|r| r.0.clone()).unwrap_or_else(|| "—".into())} }
                                div { class: "s", {match router.map(|r| r.1) {
                                    Some(State::Active) => ts("answering", "yanıt veriyor"),
                                    Some(_) => ts("seen", "görüldü"),
                                    None => ts("not in the list", "listede yok"),
                                }} }
                            }
                        }
                        div { class: "group devlist",
                            div { class: "row hd",
                                span { class: "ip", {ts("Address", "Adres")} }
                                span { class: "grow", {ts("Name", "Ad")} }
                                span { class: "mac", {ts("MAC address", "MAC adresi")} }
                                span { class: "st", {ts("State", "Durum")} }
                            }
                            for d in lan.devices.iter() {
                                div { key: "{d.ip}", class: if d.state == State::Seen { "row dim" } else { "row" },
                                    span { class: "ip mono", "{d.ip}" }
                                    span { class: "grow", style: "display:flex;align-items:center;gap:8px;min-width:0",
                                        span { class: if d.name.is_some() || d.is_self { "lbl ell" } else { "val ell" },
                                            {if d.is_self { ts("This computer", "Bu bilgisayar").to_string() } else { d.name.clone().unwrap_or_else(|| ts("No name", "Adsız").to_string()) }}
                                        }
                                        if d.is_router { span { class: "tag", {ts("Router", "Modem")} } }
                                        if d.is_self { span { class: "tag line", {ts("You", "Siz")} } }
                                    }
                                    span { class: "mac",
                                        span { class: "mono val", {d.mac.clone().unwrap_or_else(|| "—".into())} }
                                        if d.private_mac() && !d.is_self { span { class: "val pm", {ts("private", "gizli")} } }
                                    }
                                    span { class: "st val", {if d.is_self { "—" } else { state_text(d.state) }} }
                                }
                            }
                        }
                        div { style: "display:flex;gap:12px;align-items:flex-start",
                            p { class: "note grow", style: "flex:1",
                                {ts(
                                    "This list comes from your computer's memory of devices it talked to recently (the neighbor table); Asbrun doesn't scan the network, so sleeping devices may be missing. Names are asked from your router. \"Private\" means the device hides its hardware address, as phones do by default.",
                                    "Bu liste, bilgisayarınızın yakın zamanda iletişim kurduğu cihazları tuttuğu komşu tablosundan gelir; Asbrun ağı taramaz, bu yüzden uykudaki cihazlar eksik olabilir. Adlar modeminize sorulur. \"Gizli\", cihazın donanım adresini sakladığı anlamına gelir; telefonlar varsayılan olarak bunu yapar.",
                                )}
                            }
                            button { class: "btn sm", style: "flex:none", onclick: move |_| ui.copy(report.clone()),
                                Icon { name: "copy", color: p.text.to_string(), size: 14, weight: 2.0 }
                                {ts("Copy list", "Listeyi kopyala")}
                            }
                        }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Hosts file

/// The hosts file as read: parsed, the text, and whether an original copy exists.
#[derive(Clone, PartialEq)]
struct HostsFile {
    parsed: asbrun::hosts::Hosts,
    text: String,
    has_backup: bool,
}

#[component]
fn HostsPage() -> Element {
    use asbrun::hosts;
    let ui = use_ui();
    let p = ui.pal();
    let mut tab = use_signal(|| 0usize);
    let mut file = use_signal(|| None::<Result<HostsFile, String>>);
    let mut work = use_signal(|| None::<hosts::Hosts>);
    let mut changes = use_signal(|| 0usize);
    let mut name = use_signal(String::new);
    let mut ip = use_signal(|| "0.0.0.0".to_string());
    let mut err = use_signal(|| None::<String>);
    let mut filter = use_signal(String::new);
    let mut confirm_restore = use_signal(|| false);
    // (Re)read the file on open and after every save or restore.
    use_effect(move || {
        let _ = ui.hosts_rev.read();
        spawn(async move {
            let got = worker_read_hosts().await;
            if let Ok(f) = &got {
                work.set(Some(f.parsed.clone()));
            }
            changes.set(0);
            file.set(Some(got));
        });
    });
    let busy = ui.is_busy();
    let demo = crate::app::screenshot_mode();
    let path = hosts::path().display().to_string();
    let state = file.read().clone();
    let Some(state) = state else {
        return rsx! {
            HostsHead { tab: tab(), onpick: move |i| tab.set(i) }
            div { class: "content", div { class: "empty", div { class: "t", {ts("Reading the hosts file…", "Hosts dosyası okunuyor…")} } } }
        };
    };
    let f = match state {
        Ok(f) => f,
        Err(e) => {
            return rsx! {
                HostsHead { tab: tab(), onpick: move |i| tab.set(i) }
                div { class: "content",
                    div { class: "empty",
                        div { class: "t", {ts("Couldn't read the hosts file", "Hosts dosyası okunamadı")} }
                        div { class: "mono", style: "max-width:560px", "{e}" }
                    }
                }
            };
        }
    };
    let w = work.read().clone().unwrap_or_else(|| f.parsed.clone());
    let dirty = changes() > 0 && w.render() != f.text;
    let q = filter.read().trim().to_ascii_lowercase();
    let entries: Vec<(usize, hosts::Entry)> = w
        .entries()
        .into_iter()
        .filter(|(_, e)| q.is_empty() || e.ip.contains(&q) || e.names.iter().any(|n| n.to_ascii_lowercase().contains(&q)))
        .map(|(i, e)| (i, e.clone()))
        .collect();
    let total = w.entries().len();
    let base = f.parsed.clone();
    let mut apply = move |op: &dyn Fn(&mut hosts::Hosts) -> anyhow::Result<()>| {
        let Some(mut h) = work.peek().clone() else { return };
        match op(&mut h) {
            Ok(()) => {
                work.set(Some(h));
                *changes.write() += 1;
                err.set(None);
            }
            Err(e) => err.set(Some(format!("{e:#}"))),
        }
    };
    let add = move |_| {
        let (n, a) = (name.peek().clone(), ip.peek().clone());
        let Some(mut h) = work.peek().clone() else { return };
        match h.add(&a, &n) {
            Ok(()) => {
                work.set(Some(h));
                *changes.write() += 1;
                err.set(None);
                name.set(String::new());
            }
            Err(e) => err.set(Some(format!("{e:#}"))),
        }
    };
    let save_text = w.render();
    let shown = entries.len();
    rsx! {
        HostsHead { tab: tab(), onpick: move |i| tab.set(i) }
        div { class: "content",
            if tab() == 1 {
                div { class: "note", "{path}" }
                div { class: "group", style: "padding:12px 16px",
                    pre { class: "mono", style: "margin:0;white-space:pre-wrap;user-select:text", "{f.text}" }
                }
            } else {
                div { style: "display:flex;gap:8px;align-items:flex-start",
                    div { class: if err().is_some() { "field err" } else { "field" }, style: "flex:1",
                        input { r#type: "text", value: "{name}", placeholder: ts("Name, e.g. ads.example.com", "Ad, örn. ads.example.com"),
                            oninput: move |e| name.set(e.value()) }
                    }
                    div { class: "field", style: "flex:none;width:170px",
                        input { r#type: "text", value: "{ip}", oninput: move |e| ip.set(e.value()) }
                    }
                    button { class: btn("btn", busy || demo), style: "flex:none", onclick: add, {ts("Add", "Ekle")} }
                }
                if let Some(e) = err() {
                    span { class: "note", style: "font-weight:600;color:var(--text)", "{e}" }
                } else {
                    span { class: "note",
                        {ts(
                            "0.0.0.0 blocks the name. Any other address sends the name there, e.g. a test server.",
                            "0.0.0.0 adı engeller. Başka bir adres, adı oraya yönlendirir (örn. bir test sunucusu).",
                        )}
                    }
                }
                div { style: "display:flex;justify-content:space-between;align-items:center",
                    div { class: "cap", style: "margin:0 0 0 4px", {t!("Entries · {total}", "Kayıtlar · {total}")} }
                    if total > 6 {
                        div { class: "search", style: "width:200px",
                            input { r#type: "text", value: "{filter}", placeholder: ts("Filter", "Filtrele"), oninput: move |e| filter.set(e.value()) }
                        }
                    }
                }
                div { class: "group hostlist",
                    if shown == 0 {
                        div { class: "row", span { class: "val", {ts("No entries yet. Add one above.", "Henüz kayıt yok. Yukarıdan ekleyin.")} } }
                    }
                    for (i, e) in entries {
                        div { key: "{i}", class: if !e.enabled && !e.is_system() { "row off" } else { "row" },
                            if e.is_system() {
                                span { class: "lock", title: ts("System entry", "Sistem kaydı"), "—" }
                            } else {
                                button { class: if e.enabled { "switch sm on" } else { "switch sm" }, role: "switch",
                                    onclick: { let on = !e.enabled; move |_| apply(&move |h: &mut hosts::Hosts| h.set_enabled(i, on)) },
                                    span { class: "knob" }
                                }
                            }
                            span { class: "grow lbl", style: "white-space:nowrap;overflow:hidden;text-overflow:ellipsis", {e.names.join(" ")} }
                            if e.is_system() {
                                span { class: "val", {ts("System", "Sistem")} }
                            } else if !e.enabled {
                                span { class: "val", {ts("Off", "Kapalı")} }
                            } else if e.is_block() {
                                span { class: "tag", {ts("Blocked", "Engellendi")} }
                            }
                            span { class: "val mono", style: "width:150px;text-align:right", "{e.ip}" }
                            if e.is_system() {
                                span { style: "width:22px" }
                            } else {
                                button { class: "iconbtn", title: ts("Remove", "Kaldır"),
                                    onclick: move |_| apply(&move |h: &mut hosts::Hosts| h.remove(i)),
                                    Icon { name: "x", color: p.faint.to_string(), size: 14, weight: 2.0 }
                                }
                            }
                        }
                    }
                }
                if dirty {
                    div { class: "band soft",
                        div { class: "grow",
                            div { class: "d", style: "margin:0;color:var(--text)",
                                {t!(
                                    "{} unsaved change(s). Saving writes the file and flushes the DNS cache.",
                                    "{} kaydedilmemiş değişiklik. Kaydetmek dosyayı yazar ve DNS önbelleğini temizler.",
                                    changes()
                                )}
                            }
                        }
                        button { class: "btn ghost", onclick: move |_| { work.set(Some(base.clone())); changes.set(0); err.set(None); }, {ts("Discard", "Vazgeç")} }
                        button { class: btn("btn pri", busy), onclick: move |_| ui.save_hosts(save_text.clone(), false), {ts("Save", "Kaydet")} }
                    }
                }
                if confirm_restore() {
                    div { class: "band soft",
                        div { class: "grow",
                            div { class: "t", {ts("Restore the original hosts file?", "Özgün hosts dosyası geri yüklensin mi?")} }
                            div { class: "d", {ts("The file goes back to how it was before Asbrun's first save. Later changes are lost.", "Dosya, Asbrun'un ilk kaydından önceki haline döner. Sonraki değişiklikler kaybolur.")} }
                        }
                        button { class: "btn ghost", onclick: move |_| confirm_restore.set(false), {ts("Cancel", "Vazgeç")} }
                        button { class: btn("btn pri", busy), onclick: move |_| { confirm_restore.set(false); ui.save_hosts(String::new(), true); }, {ts("Restore", "Geri yükle")} }
                    }
                }
                p { class: "note",
                    if f.has_backup {
                        {ts("The original file was copied before Asbrun's first save. ", "Özgün dosya, Asbrun'un ilk kaydından önce kopyalandı. ")}
                        a { onclick: move |_| confirm_restore.set(true), {ts("Restore original", "Özgün dosyayı geri yükle")} }
                        {ts(". ", ". ")}
                    } else {
                        {ts("The original file is copied before the first save. ", "Özgün dosya ilk kayıttan önce kopyalanır. ")}
                    }
                    {ts(
                        "Comments and lines Asbrun doesn't recognise are kept as they are.",
                        "Yorumlar ve Asbrun'un tanımadığı satırlar olduğu gibi korunur.",
                    )}
                }
            }
        }
    }
}

#[component]
fn HostsHead(tab: usize, onpick: EventHandler<usize>) -> Element {
    rsx! {
        Head {
            title: ts("Hosts file", "Hosts dosyası").to_string(),
            sub: ts("Edit the hosts file safely.", "Hosts dosyasını güvenle düzenleyin.").to_string(),
            Seg { items: vec![ts("Entries", "Kayıtlar").to_string(), ts("File", "Dosya").to_string()], on: tab, onpick: move |i| onpick.call(i) }
        }
    }
}

async fn worker_read_hosts() -> Result<HostsFile, String> {
    let demo = crate::app::screenshot_mode();
    crate::worker::blocking(move || {
        if demo {
            let parsed = asbrun::hosts::demo();
            let text = parsed.render();
            return Ok(HostsFile { parsed, text, has_backup: true });
        }
        let path = asbrun::hosts::path();
        let (parsed, text) = asbrun::hosts::load(&path).map_err(|e| format!("{e:#}"))?;
        Ok(HostsFile { parsed, text, has_backup: asbrun::hosts::backup_path(&path).exists() })
    })
    .await
    .and_then(|r| r)
}

// ------------------------------------------------------------------ Adapters

#[component]
fn Adapters() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let mut picked = use_signal(|| None::<String>);
    let mut show_virtual = use_signal(|| false);
    use_hook(move || {
        if ui.adapters.peek().is_none() {
            ui.load_adapters();
        }
    });
    let loading = *ui.adapters_loading.read();
    let at = ui.adapters_at.read().clone();
    let state = ui.adapters.read().clone();
    rsx! {
        Head {
            title: ts("Adapters", "Bağdaştırıcılar").to_string(),
            sub: ts("Everything about your network adapters.", "Ağ bağdaştırıcılarınızla ilgili her şey.").to_string(),
            if let Some(at) = at {
                span { class: "note", style: "margin-bottom:9px", {t!("Updated {at}", "Güncellendi {at}")} }
            }
            button { class: btn("btn", loading), onclick: move |_| ui.load_adapters(),
                Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Refresh", "Yenile")}
            }
        }
        div { class: "content",
            match state {
                None => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Reading network adapters…", "Ağ bağdaştırıcıları okunuyor…")} }
                    }
                },
                Some(Err(e)) => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("Couldn't read the network adapters", "Ağ bağdaştırıcıları okunamadı")} }
                        div { class: "mono", style: "max-width:560px", "{e}" }
                    }
                },
                Some(Ok(list)) if list.is_empty() => rsx! {
                    div { class: "empty",
                        div { class: "t", {ts("No network adapters found", "Ağ bağdaştırıcısı bulunamadı")} }
                    }
                },
                Some(Ok(list)) => {
                    let virtual_count = list.iter().filter(|a| a.is_virtual).count();
                    let shown: Vec<asbrun::adapters::Adapter> =
                        list.iter().filter(|a| show_virtual() || !a.is_virtual).cloned().collect();
                    let sel_name = picked()
                        .filter(|n| shown.iter().any(|a| &a.name == n))
                        .or_else(|| shown.first().map(|a| a.name.clone()));
                    let sel = shown.iter().find(|a| Some(&a.name) == sel_name.as_ref()).cloned();
                    rsx! {
                        div { class: "cols adapters",
                            div { class: "adlist",
                                div { class: "group",
                                    for a in shown.iter().cloned() {
                                        div {
                                            key: "{a.name}",
                                            class: if Some(&a.name) == sel_name.as_ref() { "row click sel" } else if a.up { "row click" } else { "row click down" },
                                            onclick: { let n = a.name.clone(); move |_| picked.set(Some(n.clone())) },
                                            div { class: "grow",
                                                div { class: "lbl", style: "white-space:nowrap;overflow:hidden;text-overflow:ellipsis", "{a.name}" }
                                                div { class: "sub", style: "white-space:nowrap;overflow:hidden;text-overflow:ellipsis", {adapter_line(&a)} }
                                            }
                                            if a.in_use() {
                                                span { class: "tag", {ts("In use", "Kullanımda")} }
                                            } else if a.up {
                                                span { class: "val", {ts("Up", "Açık")} }
                                            } else {
                                                span { class: "val", {ts("Down", "Kapalı")} }
                                            }
                                        }
                                    }
                                }
                                if virtual_count > 0 {
                                    a { class: "note", style: "display:block;margin:10px 4px 0",
                                        onclick: move |_| show_virtual.set(!show_virtual()),
                                        if show_virtual() {
                                            {ts("Hide virtual adapters", "Sanal bağdaştırıcıları gizle")}
                                        } else {
                                            {t!("Show virtual adapters ({virtual_count})", "Sanal bağdaştırıcıları göster ({virtual_count})")}
                                        }
                                    }
                                }
                            }
                            div { class: "addetail",
                                if let Some(a) = sel { AdapterDetail { a } }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// "Wi-Fi · 192.168.1.24" / "Not connected" (the device name is in the details).
fn adapter_line(a: &asbrun::adapters::Adapter) -> String {
    let kind = asbrun::adapters::kind_name(a.kind, a.is_virtual);
    match (a.up, a.ipv4.first()) {
        (true, Some(ip)) => format!("{kind} · {}", ip.split('/').next().unwrap_or(ip)),
        (true, None) => kind.to_string(),
        (false, _) => ts("Not connected", "Bağlı değil").to_string(),
    }
}

#[component]
fn AdapterDetail(a: asbrun::adapters::Adapter) -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let dash = "—".to_string();
    let join = |v: &[String]| if v.is_empty() { dash.clone() } else { v.join(", ") };
    let kind = asbrun::adapters::kind_name(a.kind, a.is_virtual);
    let mac = a.mac.clone();
    let ipv4 = a.ipv4.clone();
    let details = a.details();
    let copy_row = |value: Option<String>| -> Element {
        match value {
            Some(v) => rsx! {
                span { class: "val mono copyable", title: ts("Copy", "Kopyala"),
                    onclick: { let v = v.clone(); move |_| ui.copy(v.clone()) },
                    "{v}"
                    Icon { name: "copy", color: p.faint.to_string(), size: 13 }
                }
            },
            None => rsx! { span { class: "val", "—" } },
        }
    };
    rsx! {
        div { class: "cap", {ts("Connection", "Bağlantı")} }
        div { class: "group",
            div { class: "row", span { class: "grow lbl", {ts("Status", "Durum")} } span { class: "val", {a.status_text()} } }
            div { class: "row", span { class: "grow lbl", {ts("Type", "Tür")} } span { class: "val", "{kind}" } }
            if !a.description.is_empty() {
                div { class: "row", span { class: "grow lbl", {ts("Device", "Aygıt")} } span { class: "val", style: "text-align:right", "{a.description}" } }
            }
            div { class: "row", span { class: "grow lbl", {ts("MAC address", "MAC adresi")} } {copy_row(mac)} }
            div { class: "row", span { class: "grow lbl", "MTU" } span { class: "val", {a.mtu.map(|m| m.to_string()).unwrap_or(dash.clone())} } }
        }
        div { class: "cap", style: "margin-top:14px", "IPv4" }
        div { class: "group",
            div { class: "row", span { class: "grow lbl", {ts("Address", "Adres")} }
                {copy_row((!ipv4.is_empty()).then(|| ipv4.join(", ")))}
            }
            div { class: "row", span { class: "grow lbl", {ts("Gateway", "Ağ geçidi")} } span { class: "val mono", {join(&a.gateways)} } }
            div { class: "row", span { class: "grow lbl", {ts("Assigned by", "Atayan")} } span { class: "val", {a.assigned_text()} } }
            div { class: "row", span { class: "grow lbl", "DNS" } span { class: "val mono", {join(&a.dns)} } }
        }
        div { class: "cap", style: "margin-top:14px", "IPv6" }
        div { class: "group",
            if a.ipv6.is_empty() {
                div { class: "row", span { class: "grow lbl", {ts("Addresses", "Adresler")} } span { class: "val", "—" } }
            }
            for (i, ip) in a.ipv6.iter().enumerate() {
                div { key: "{i}", class: "row",
                    span { class: "grow lbl", if i == 0 { {ts("Addresses", "Adresler")} } }
                    span { class: "val mono", "{ip}" }
                }
            }
        }
        div { style: "display:flex;gap:8px;margin-top:14px",
            button { class: "btn", onclick: move |_| ui.copy(details.clone()),
                Icon { name: "copy", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Copy details", "Ayrıntıları kopyala")}
            }
        }
        p { class: "note", style: "margin-top:10px",
            {ts("Read-only: this page doesn't change any setting.", "Salt okunur: bu sayfa hiçbir ayarı değiştirmez.")}
        }
    }
}

// ------------------------------------------------------------------ DNS

#[component]
fn Dns() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let busy = ui.is_busy();
    let mut tab = use_signal(|| 0usize);
    let in_use = ui.current.read().as_ref().and_then(|r| r.as_ref().ok()).and_then(diagnose::in_use);
    let mut pick = use_signal(|| None::<Option<DnsProvider>>);
    let chosen = pick().or(in_use).unwrap_or(Some(DnsProvider::Cloudflare));
    let options: [(Option<DnsProvider>, &str, String); 4] = [
        (None, ts("Automatic", "Otomatik"), ts("Use the DNS servers your router hands out.", "Modeminizin verdiği DNS sunucularını kullanır.").into()),
        (Some(DnsProvider::Google), "Google DNS", "8.8.8.8 · 8.8.4.4".into()),
        (Some(DnsProvider::Cloudflare), "Cloudflare DNS", t!("1.1.1.1 · 1.0.0.1 · privacy-focused, very fast", "1.1.1.1 · 1.0.0.1 · gizlilik odaklı, çok hızlı")),
        (Some(DnsProvider::Opendns), "OpenDNS", t!("208.67.222.222 · 208.67.220.220 · by Cisco", "208.67.222.222 · 208.67.220.220 · Cisco")),
    ];
    let apply_label = match chosen {
        None => ts("Use automatic DNS", "Otomatik DNS'e geç").to_string(),
        Some(pr) => t!("Switch to {}", "{} kullan", pr.name()),
    };
    let tabs = vec![ts("Servers", "Sunucular").to_string(), ts("Cache", "Önbellek").to_string()];
    rsx! {
        Head {
            title: "DNS".to_string(),
            sub: ts("Choose which server turns site names into addresses.", "Site adlarını adreslere çeviren sunucuyu seçin.").to_string(),
            Seg { items: tabs, on: tab(), onpick: move |i| tab.set(i) }
        }
        div { class: "content",
            if tab() == 0 {
                div {
                    div { class: "cap", {ts("DNS server", "DNS sunucusu")} }
                    div { class: "group",
                        for (i, (choice, name, sub)) in options.into_iter().enumerate() {
                            div { key: "{i}", class: "row click", onclick: move |_| pick.set(Some(choice)),
                                div { class: "grow",
                                    div { class: "lbl", style: "display:flex;gap:8px;align-items:center",
                                        "{name}"
                                        if in_use == Some(choice) {
                                            span { class: "tag", {ts("In use", "Kullanımda")} }
                                        }
                                    }
                                    div { class: "sub", "{sub}" }
                                }
                                span { class: if chosen == choice { "radio on" } else { "radio" } }
                            }
                        }
                    }
                }
                div { class: "actions",
                    span { class: "grow", {ts("Applies to all active adapters, then flushes the DNS cache.", "Tüm etkin bağdaştırıcılara uygulanır, ardından DNS önbelleği temizlenir.")} }
                    button {
                        class: btn("btn pri", busy),
                        onclick: move |_| ui.run(match chosen {
                            None => Action::ResetDns,
                            Some(pr) => Action::SetDns(pr),
                        }),
                        "{apply_label}"
                    }
                }
            } else {
                div { class: "group",
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("Flush the DNS cache", "DNS önbelleğini temizle")} }
                            div { class: "sub", {ts("Removes stale or broken entries so names are looked up again.", "Eski veya hatalı kayıtları siler; adlar yeniden sorgulanır.")} }
                        }
                        button { class: btn("btn", busy), onclick: move |_| ui.run(Action::FlushDns),
                            Icon { name: "refresh", color: p.text.to_string(), size: 15, weight: 2.0 }
                            {ts("Flush", "Temizle")}
                        }
                    }
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("DNS cache viewer", "DNS önbellek görüntüleyici")} }
                            div { class: "sub", {ts("Browse and search the cached entries.", "Önbellekteki kayıtlara göz atın ve arayın.")} }
                        }
                        span { class: "tag", {ts("Planned", "Planlandı")} }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Proxy

fn validate_proxy(host: &str, port: &str, bypass: &str) -> Result<ProxyConfig, (u8, &'static str)> {
    let host = host.trim();
    if host.is_empty() {
        return Err((0, ts("Enter the server address.", "Sunucu adresini yazın.")));
    }
    if host.contains(char::is_whitespace) || host.contains("://") {
        return Err((0, ts("Without a protocol, e.g. proxy.example.com.", "Protokol olmadan yazın, ör. proxy.ornek.com.")));
    }
    let port = match port.trim().parse::<u16>() {
        Ok(p) if p > 0 => p,
        _ => return Err((1, ts("Use 1–65535.", "1–65535 arası olmalı."))),
    };
    let bypass = bypass.trim();
    Ok(ProxyConfig { host: host.to_string(), port, bypass: (!bypass.is_empty()).then(|| bypass.to_string()) })
}

/// Splits a saved "host:port" proxy server (other formats leave the form empty).
fn split_server(s: &str) -> (String, String) {
    match s.rsplit_once(':') {
        Some((h, p)) if !h.contains(['=', ';']) && p.parse::<u16>().is_ok() => (h.to_string(), p.to_string()),
        _ => (String::new(), String::new()),
    }
}

#[component]
fn Proxy() -> Element {
    let ui = use_ui();
    let busy = ui.is_busy();
    let saved = ui.current.read().as_ref().and_then(|r| r.as_ref().ok()).map(|s| s.proxy.clone());
    let init = saved.clone();
    let mut enabled = use_signal(|| init.as_ref().is_some_and(|p| p.enabled));
    let init_server = split_server(init.as_ref().and_then(|p| p.server.as_deref()).unwrap_or(""));
    let mut host = use_signal(|| init_server.0.clone());
    let mut port = use_signal(|| init_server.1.clone());
    let init_bypass = init.as_ref().and_then(|p| p.bypass.clone()).unwrap_or_else(|| "localhost, 127.0.0.1".into());
    let mut bypass = use_signal(|| init_bypass.clone());
    let mut error = use_signal(|| None::<(u8, &'static str)>);
    let reset = move |_| {
        let s = saved.clone();
        enabled.set(s.as_ref().is_some_and(|p| p.enabled));
        let (h, p) = split_server(s.as_ref().and_then(|p| p.server.as_deref()).unwrap_or(""));
        host.set(h);
        port.set(p);
        bypass.set(s.and_then(|p| p.bypass).unwrap_or_else(|| "localhost, 127.0.0.1".into()));
        error.set(None);
    };
    let save = move |_| {
        if !enabled() {
            error.set(None);
            ui.run(Action::ClearProxy);
            return;
        }
        match validate_proxy(&host(), &port(), &bypass()) {
            Ok(cfg) => {
                error.set(None);
                ui.run(Action::SetProxy(cfg));
            }
            Err(e) => error.set(Some(e)),
        }
    };
    let note = if cfg!(windows) {
        ts(
            "Sets the user proxy and WinHTTP. Open browsers pick it up after a restart.",
            "Kullanıcı proxy'si ve WinHTTP ayarlanır. Açık tarayıcılar yeniden başlatınca alır.",
        )
    } else if cfg!(target_os = "macos") {
        ts("Sets the web and secure web proxy on all active network services.", "Tüm etkin ağ servislerinde web ve güvenli web proxy'si ayarlanır.")
    } else {
        ts(
            "Sets the GNOME proxy and /etc/profile.d variables. New terminals use it.",
            "GNOME proxy'si ve /etc/profile.d değişkenleri ayarlanır. Yeni terminaller kullanır.",
        )
    };
    let err = error();
    rsx! {
        Head {
            title: "Proxy".to_string(),
            sub: ts("Route web traffic through a proxy server.", "Web trafiğini bir proxy sunucusu üzerinden yönlendirin.").to_string(),
        }
        div { class: "content",
            div { class: "group",
                div { class: "row click", onclick: move |_| enabled.set(!enabled()),
                    div { class: "grow",
                        div { class: "lbl", {ts("Use a proxy server", "Proxy sunucusu kullan")} }
                        div { class: "sub", {ts("Send web traffic through another computer. Most home networks don't need this.", "Web trafiğini başka bir bilgisayar üzerinden gönderir. Çoğu ev ağında gerekmez.")} }
                    }
                    button { class: if enabled() { "switch on" } else { "switch" }, role: "switch", span { class: "knob" } }
                }
            }
            div { class: if enabled() { "formcard" } else { "formcard dim" },
                div { class: "cols",
                    div { class: if err.is_some_and(|e| e.0 == 0) { "field err" } else { "field" },
                        span { class: "l", {ts("Server", "Sunucu")} }
                        input { r#type: "text", value: "{host}", placeholder: "proxy.example.com", oninput: move |e| host.set(e.value()) }
                        if let Some((0, m)) = err { span { class: "e", "{m}" } }
                    }
                    div { class: if err.is_some_and(|e| e.0 == 1) { "field err" } else { "field" }, style: "flex:none;width:150px",
                        span { class: "l", "Port" }
                        input { r#type: "text", value: "{port}", placeholder: "8080", oninput: move |e| port.set(e.value()) }
                        if let Some((1, m)) = err { span { class: "e", "{m}" } }
                    }
                }
                div { class: "field",
                    span { class: "l", {ts("Don't use the proxy for", "Proxy kullanılmayacak adresler")} }
                    input { r#type: "text", value: "{bypass}", oninput: move |e| bypass.set(e.value()) }
                    span { class: "h", {ts("Separate addresses with commas. * matches anything.", "Adresleri virgülle ayırın. * her şeyle eşleşir.")} }
                }
            }
            div { class: "actions",
                span { class: "grow", "{note}" }
                button { class: "btn ghost", onclick: reset, {ts("Cancel", "Vazgeç")} }
                button { class: btn("btn pri", busy), onclick: save, {ts("Save", "Kaydet")} }
            }
        }
    }
}

// ------------------------------------------------------------------ Profiles

#[component]
fn Profiles() -> Element {
    let ui = use_ui();
    let busy = ui.is_busy();
    let backup = ui.backup.read().clone();
    rsx! {
        Head {
            title: Page::Profiles.title().to_string(),
            sub: ts("Your original settings and saved network setups.", "Orijinal ayarlarınız ve kayıtlı ağ düzenleriniz.").to_string(),
        }
        div { class: "content",
            div {
                div { class: "cap", {ts("Original settings", "Orijinal ayarlar")} }
                div { class: "group",
                    match backup {
                        Some(b) => rsx! {
                            div { class: "row",
                                div { class: "grow",
                                    div { class: "lbl", {ts("Restore what you had before Asbrun", "Asbrun'dan önceki ayarlara dön")} }
                                    div { class: "sub", {t!("Saved {} · {}", "{} kaydedildi · {}", b.created, b.summary())} }
                                }
                                button { class: btn("btn", busy), onclick: move |_| ui.run(Action::RestoreBackup), {ts("Restore", "Geri yükle")} }
                            }
                            div { class: "row",
                                div { class: "grow",
                                    div { class: "lbl", style: "color:var(--muted)", {ts("Forget the saved settings", "Kayıtlı ayarları unut")} }
                                    div { class: "sub", {ts("Keeps your current settings.", "Mevcut ayarlarınız korunur.")} }
                                }
                                button {
                                    class: btn("btn ghost", busy),
                                    onclick: move |_| {
                                        asbrun::backup::discard();
                                        ui.refresh_current();
                                        ui.notify(true, ts("Saved settings forgotten.", "Kayıtlı ayarlar unutuldu.").into());
                                    },
                                    {ts("Forget", "Unut")}
                                }
                            }
                        },
                        None => rsx! {
                            div { class: "row",
                                div { class: "grow",
                                    div { class: "lbl", {ts("Nothing saved yet", "Henüz kayıt yok")} }
                                    div { class: "sub", {ts("Before its first DNS or proxy change, Asbrun saves your current settings here so you can always go back.", "Asbrun, ilk DNS veya proxy değişikliğinden önce mevcut ayarlarınızı burada saklar; böylece her zaman geri dönebilirsiniz.")} }
                                }
                            }
                        },
                    }
                }
            }
            div {
                div { class: "cap", {ts("Network profiles", "Ağ profilleri")} }
                div { class: "group",
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("Saved setups", "Kayıtlı düzenler")} }
                            div { class: "sub", {ts("Switch DNS, proxy and addresses together, e.g. Home and Office.", "DNS, proxy ve adresleri birlikte değiştirin; ör. Ev ve Ofis.")} }
                        }
                        span { class: "tag", {ts("Planned", "Planlandı")} }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Activity

#[component]
fn Activity() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let mut open = use_signal(|| None::<usize>);
    let log = ui.log.read().clone();
    let all = log
        .iter()
        .map(|e| format!("[{}] {} — {}\n{}", e.time, if e.ok { "OK" } else { "FAILED" }, e.title, e.detail))
        .collect::<Vec<_>>()
        .join("\n\n");
    let empty = log.is_empty();
    let mut entries = ui.log;
    rsx! {
        Head {
            title: Page::Activity.title().to_string(),
            sub: ts("What Asbrun ran in this session, with the output.", "Asbrun'un bu oturumda çalıştırdıkları ve çıktıları.").to_string(),
            button { class: btn("btn", empty), onclick: move |_| ui.copy(all.clone()),
                Icon { name: "copy", color: p.text.to_string(), size: 15, weight: 2.0 }
                {ts("Copy", "Kopyala")}
            }
            button { class: btn("btn ghost", empty), onclick: move |_| { entries.write().clear(); open.set(None); }, {ts("Clear", "Temizle")} }
        }
        div { class: "content",
            if empty {
                div { class: "empty",
                    Icon { name: "clock", color: p.faint.to_string(), size: 30 }
                    div { class: "t", {ts("Nothing yet", "Henüz bir şey yok")} }
                    div { {ts("Repairs, changes and scans show up here.", "Onarımlar, değişiklikler ve taramalar burada görünür.")} }
                }
            } else {
                div { class: "group",
                    for (i, e) in log.iter().enumerate().rev() {
                        div { key: "{i}",
                            div { class: "row click", onclick: move |_| open.set(if open() == Some(i) { None } else { Some(i) }),
                                span { class: if e.ok { "mark ok" } else { "mark bad" },
                                    if e.ok {
                                        Icon { name: "check", color: p.text.to_string(), size: 12, weight: 3.0 }
                                    } else {
                                        "!"
                                    }
                                }
                                span { class: "lbl grow", style: "font-weight:600", "{e.title}" }
                                span { class: "note", "{e.time}" }
                                Icon { name: chevron(open() == Some(i)), color: p.faint.to_string(), size: 16 }
                            }
                            if open() == Some(i) {
                                div { style: "padding:0 16px 14px 52px",
                                    pre { class: "out mono", "{e.detail}" }
                                }
                            }
                        }
                    }
                }
            }
            p { class: "note", {ts("Kept only while Asbrun is open. Nothing is written to disk.", "Yalnızca Asbrun açıkken tutulur. Diske hiçbir şey yazılmaz.")} }
        }
    }
}

// ------------------------------------------------------------------ Settings

#[component]
fn Settings() -> Element {
    let ui = use_ui();
    let ctl = use_context::<crate::shell::WindowCtl>();
    let theme = (ui.theme)();
    let lang = (ui.lang)();
    // Screenshots show a generic path instead of the real user profile.
    let folder = if crate::app::screenshot_mode() {
        r"C:\Users\you\AppData\Roaming\asbrun".to_string()
    } else {
        asbrun::settings::config_dir().map(|d| d.display().to_string()).unwrap_or_else(|| "—".into())
    };
    let copy_folder = folder.clone();
    let themes = vec![ts("System", "Sistem").to_string(), ts("Light", "Açık").to_string(), ts("Dark", "Koyu").to_string()];
    let theme_on = ThemeChoice::ALL.iter().position(|t| *t == theme).unwrap_or(0);
    let langs: Vec<String> = Lang::ALL.iter().map(|l| l.native_name().to_string()).collect();
    let lang_on = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    let system = if cfg!(windows) { "Windows" } else { asbrun::os_name() };
    rsx! {
        Head {
            title: Page::Settings.title().to_string(),
            sub: ts("Appearance and language are saved on this computer.", "Görünüm ve dil tercihleri bu bilgisayarda saklanır.").to_string(),
        }
        div { class: "content",
            div {
                div { class: "cap", {ts("Appearance", "Görünüm")} }
                div { class: "group",
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("Theme", "Tema")} }
                            div { class: "sub", {t!("System follows {system}'s light or dark setting.", "Sistem, {system} açık/koyu ayarını izler.")} }
                        }
                        Seg { items: themes, on: theme_on, onpick: move |i: usize| ui.set_theme(ThemeChoice::ALL[i], ctl.system_dark()) }
                    }
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("Language", "Dil")} }
                            div { class: "sub", {ts("On the command line: --lang en|tr", "Komut satırında: --lang en|tr")} }
                        }
                        Seg { items: langs, on: lang_on, onpick: move |i: usize| ui.set_lang(Lang::ALL[i]) }
                    }
                }
            }
            div {
                div { class: "cap", {ts("Data", "Veriler")} }
                div { class: "group",
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("Settings folder", "Ayar klasörü")} }
                            div { class: "sub mono", "{folder}" }
                        }
                        button { class: "btn", onclick: move |_| ui.copy(copy_folder.clone()), {ts("Copy path", "Yolu kopyala")} }
                    }
                    div { class: "row",
                        div { class: "grow",
                            div { class: "lbl", {ts("Original network settings", "Orijinal ağ ayarları")} }
                            div { class: "sub", {ts("Restore or forget them under Configure › Profiles.", "Yapılandırma › Profiller'den geri yükleyin veya unutun.")} }
                        }
                        button { class: "btn", onclick: move |_| ui.go(Page::Profiles), {ts("Open", "Aç")} }
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ About

#[component]
fn About() -> Element {
    let ui = use_ui();
    let p = ui.pal();
    let mut query = use_signal(String::new);
    let comps = asbrun::third_party::components();
    let q = query();
    let shown: Vec<_> = comps.iter().filter(|c| q.trim().is_empty() || c.matches(q.trim())).collect();
    let list = comps.iter().map(|c| format!("{} {} — {}", c.name, c.version, c.license)).collect::<Vec<_>>().join("\n");
    let total = comps.len();
    let version = env!("CARGO_PKG_VERSION");
    let links: [(&str, &'static str); 3] = [
        (ts("Source", "Kaynak kodu"), asbrun::third_party::REPOSITORY_URL),
        (ts("Privacy", "Gizlilik"), asbrun::third_party::PRIVACY_URL),
        (ts("Support", "Destek ol"), asbrun::DONATE_URL),
    ];
    rsx! {
        Head {
            title: Page::About.title().to_string(),
            sub: ts("Version, privacy and licenses.", "Sürüm, gizlilik ve lisanslar.").to_string(),
        }
        div { class: "content",
            div { style: "display:flex;align-items:center;gap:16px",
                Logo { size: 52, ink: p.text.to_string(), paper: p.panel.to_string() }
                div { style: "flex:1",
                    div { style: "font-size:18px;font-weight:600", "Asbrun {version}" }
                    div { class: "val", {t!("Network Management Utility · MIT License · {}", "Ağ yönetim aracı · MIT Lisansı · {}", asbrun::os_name())} }
                }
                for (label, url) in links {
                    a { key: "{url}", style: "display:flex;align-items:center;gap:4px;font-size:13px", onclick: move |_| ui.open(url),
                        "{label}"
                        Icon { name: "ext", color: p.text.to_string(), size: 12, weight: 2.0 }
                    }
                }
            }
            p { class: "note", style: "font-size:13.5px;color:var(--muted)",
                {ts(
                    "No account, no telemetry, no analytics. Asbrun only changes your network settings when you ask it to, and opens links only when you click them.",
                    "Hesap yok, telemetri yok, analiz yok. Asbrun ağ ayarlarınızı yalnızca siz istediğinizde değiştirir, bağlantıları yalnızca siz tıkladığınızda açar.",
                )}
            }
            div {
                div { class: "caprow",
                    span { class: "cap", {t!("Open source components · {total}", "Açık kaynak bileşenler · {total}")} }
                    div { class: "search",
                        input { r#type: "text", value: "{query}", placeholder: ts("Filter", "Filtrele"), oninput: move |e| query.set(e.value()) }
                    }
                    button { class: "btn sm", onclick: move |_| ui.copy(list.clone()),
                        Icon { name: "copy", color: p.text.to_string(), size: 14, weight: 2.0 }
                        {ts("Copy list", "Listeyi kopyala")}
                    }
                }
                div { class: "group", style: "padding:4px 16px",
                    for (i, c) in shown.iter().enumerate() {
                        div { key: "{c.name}{c.version}", style: if i == 0 { "display:flex;gap:12px;padding:5px 0;font-size:13px" } else { "display:flex;gap:12px;padding:5px 0;font-size:13px;border-top:1px solid var(--line)" },
                            span { style: "flex:1", "{c.name} " span { style: "color:var(--faint)", "{c.version}" } }
                            span { class: "val", "{c.license}" }
                        }
                    }
                    if shown.is_empty() {
                        div { class: "val", style: "padding:8px 0", {ts("No match.", "Eşleşme yok.")} }
                    }
                }
                p { class: "note", style: "margin:10px 4px 0",
                    {ts(
                        "Each component keeps its own license. The full license texts ship in THIRD_PARTY_NOTICES.txt with every download and are in the source repository.",
                        "Her bileşen kendi lisansıyla gelir. Lisans metinlerinin tamamı her indirmede THIRD_PARTY_NOTICES.txt dosyasında ve kaynak deposunda yer alır.",
                    )}
                }
            }
        }
    }
}
