//! Main netfix window: sidebar navigation, pages, background task runner, log.

use crate::theme::{self, Palette};
use eframe::egui::{self, Align, Color32, Layout, Margin, RichText, ScrollArea, Stroke, Ui};
use netfix::{Action, DnsProvider, ProxyConfig};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Overview,
    Dns,
    Proxy,
    Log,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DnsChoice {
    Auto,
    Provider(DnsProvider),
}

enum Msg {
    Done { title: String, result: Result<String, String> },
    Status(Result<String, String>),
}

struct LogEntry {
    time: String,
    title: String,
    ok: bool,
    detail: String,
}

struct Toast {
    ok: bool,
    text: String,
    since: Instant,
}

pub struct NetFixApp {
    page: Page,
    elevated: bool,
    dark: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    busy: Option<String>,
    status: Option<Result<String, String>>,
    status_loading: bool,
    status_time: Option<String>,
    log: Vec<LogEntry>,
    toast: Option<Toast>,
    dns_choice: DnsChoice,
    proxy_host: String,
    proxy_port: String,
    proxy_bypass: String,
    proxy_error: Option<String>,
}

const TOAST_SECS: u64 = 6;

fn now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

/// Removes emoji variation selectors that egui's fonts can't render.
fn clean(s: &str) -> String {
    s.replace('\u{fe0f}', "")
}

impl NetFixApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let dark = cc.egui_ctx.global_style().visuals.dark_mode;
        crate::fonts::install(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, dark);
        let (tx, rx) = channel();
        // Debug builds only: NETFIX_DEV_PAGE=dns|proxy|log opens that page first.
        let page = match std::env::var("NETFIX_DEV_PAGE").ok().filter(|_| cfg!(debug_assertions)).as_deref() {
            Some("dns") => Page::Dns,
            Some("proxy") => Page::Proxy,
            Some("log") => Page::Log,
            _ => Page::Overview,
        };
        let mut app = Self {
            page,
            elevated: netfix::elevate::is_elevated(),
            dark,
            tx,
            rx,
            busy: None,
            status: None,
            status_loading: false,
            status_time: None,
            log: Vec::new(),
            toast: None,
            dns_choice: DnsChoice::Provider(DnsProvider::Google),
            proxy_host: String::new(),
            proxy_port: String::new(),
            proxy_bypass: String::from("localhost, 127.0.0.1"),
            proxy_error: None,
        };
        app.refresh_status(&cc.egui_ctx);
        app
    }

    fn pal(&self) -> Palette {
        theme::palette(self.dark)
    }

    /// Runs an action on a worker thread, then refreshes the status.
    fn start(&mut self, action: Action, ctx: &egui::Context) {
        if self.busy.is_some() {
            return;
        }
        let title = action.title();
        self.busy = Some(title.clone());
        self.status_loading = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = action.run().map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Done { title, result });
            ctx.request_repaint();
            let status = Action::Status.run().map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Status(status));
            ctx.request_repaint();
        });
    }

    fn refresh_status(&mut self, ctx: &egui::Context) {
        if self.status_loading {
            return;
        }
        self.status_loading = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let status = Action::Status.run().map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::Status(status));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Done { title, result } => {
                    self.busy = None;
                    let ok = result.is_ok();
                    let detail = clean(&result.unwrap_or_else(|e| e));
                    let text = if ok {
                        format!("{title} tamamlandı.")
                    } else {
                        format!("{title} başarısız oldu. Ayrıntılar günlükte.")
                    };
                    self.toast = Some(Toast { ok, text, since: Instant::now() });
                    self.log.push(LogEntry { time: now(), title, ok, detail });
                }
                Msg::Status(s) => {
                    self.status_loading = false;
                    self.status_time = Some(now());
                    self.status = Some(s.map(|t| clean(&t)).map_err(|e| clean(&e)));
                }
            }
        }
    }

    // ------------------------------------------------------------------ layout

    fn sidebar(&mut self, ui: &mut Ui) {
        let p = self.pal();
        egui::Panel::left("sidebar")
            .exact_size(232.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.stroke))
                    .inner_margin(Margin::symmetric(14, 18)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(p.accent)
                        .corner_radius(10)
                        .inner_margin(Margin::symmetric(9, 5))
                        .show(ui, |ui| {
                            ui.label(RichText::new("⚡").size(18.0).color(Color32::WHITE));
                        });
                    ui.vertical(|ui| {
                        ui.add_space(-2.0);
                        ui.label(RichText::new("NetFix").size(19.0).family(crate::fonts::semibold()));
                        ui.label(RichText::new("Ağ bakım aracı").size(12.0).color(p.weak));
                    });
                });
                ui.add_space(22.0);
                ui.label(RichText::new("MENÜ").size(11.0).color(p.weak).family(crate::fonts::semibold()));
                ui.add_space(2.0);

                let items = [
                    (Page::Overview, "🏠", "Genel Bakış"),
                    (Page::Dns, "🌐", "DNS Sunucusu"),
                    (Page::Proxy, "🔌", "Proxy"),
                    (Page::Log, "📋", "İşlem Günlüğü"),
                ];
                for (page, icon, label) in items {
                    let label = if page == Page::Log && !self.log.is_empty() {
                        format!("{label}  ({})", self.log.len())
                    } else {
                        label.to_string()
                    };
                    if theme::nav_item(ui, &p, icon, &label, self.page == page).clicked() {
                        self.page = page;
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.label(
                        RichText::new(format!("v{} · {}", env!("CARGO_PKG_VERSION"), netfix::os_name()))
                            .size(11.5)
                            .color(p.weak),
                    );
                    let (icon, label) = if self.dark { ("☀", "Açık tema") } else { ("🌙", "Koyu tema") };
                    if ui
                        .add_sized(
                            [ui.available_width(), 34.0],
                            theme::secondary_button(&p, &format!("{icon}  {label}")),
                        )
                        .clicked()
                    {
                        self.dark = !self.dark;
                        theme::apply(ui.ctx(), self.dark);
                    }
                    if self.elevated {
                        theme::pill(ui, "Yönetici yetkisi aktif", p.success, p.success_soft);
                    } else {
                        theme::pill(ui, "Yönetici yetkisi yok", p.danger, p.danger_soft);
                    }
                });
            });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let p = self.pal();
        egui::Panel::bottom("statusbar")
            .exact_size(34.0)
            .frame(
                egui::Frame::new()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.stroke))
                    .inner_margin(Margin::symmetric(16, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| match &self.busy {
                    Some(t) => {
                        ui.spinner();
                        ui.label(RichText::new(format!("{t} sürüyor...")).color(p.accent));
                    }
                    None => {
                        theme::dot(ui, p.success);
                        ui.label(RichText::new("Hazır").color(p.weak));
                    }
                });
            });
    }

    fn toast(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let Some(t) = &self.toast else { return };
        if t.since.elapsed() > Duration::from_secs(TOAST_SECS) {
            self.toast = None;
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        let (fg, bg, icon) = if t.ok { (p.success, p.success_soft, "✔") } else { (p.danger, p.danger_soft, "✖") };
        let mut close = false;
        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0, fg.gamma_multiply(0.5)))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).color(fg).family(crate::fonts::semibold()));
                    ui.label(RichText::new(&t.text).color(fg).family(crate::fonts::semibold()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !t.ok && ui.small_button("Günlüğü aç").clicked() {
                            self.page = Page::Log;
                            close = true;
                        }
                        if ui.small_button("✖").on_hover_text("Kapat").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if close {
            self.toast = None;
        }
        ui.add_space(6.0);
    }

    fn page_header(ui: &mut Ui, p: &Palette, title: &str, subtitle: &str) {
        ui.label(RichText::new(title).heading().family(crate::fonts::semibold()));
        ui.label(RichText::new(subtitle).color(p.weak));
        ui.add_space(8.0);
    }

    // ------------------------------------------------------------------- pages

    fn overview(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let idle = self.busy.is_none();
        Self::page_header(ui, &p, "Genel Bakış", "Bağlantı sorunlarını tek tıkla giderin.");

        // Hero: quick fix.
        egui::Frame::new()
            .fill(p.accent_soft)
            .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.45)))
            .corner_radius(16)
            .inner_margin(Margin::same(22))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                const BTN_W: f32 = 180.0;
                ui.horizontal(|ui| {
                    // Fixed text width so long labels wrap instead of widening the page.
                    let text_w = (ui.available_width() - BTN_W - 20.0).max(180.0);
                    ui.allocate_ui_with_layout(egui::vec2(text_w, 0.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(text_w);
                        ui.label(RichText::new("⚡  Hızlı Onarım").size(20.0).family(crate::fonts::semibold()));
                        ui.label(
                            RichText::new("DNS önbelleğini temizler ve IP adresini yeniler. Çoğu bağlantı sorununu çözer.")
                                .color(p.weak),
                        );
                        ui.label(
                            RichText::new("⚠ Yenileme sırasında bağlantı birkaç saniye kesilebilir.")
                                .size(12.5)
                                .color(p.warn),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let b = theme::primary_button(&p, "Onarımı Başlat").min_size(egui::vec2(BTN_W, 44.0));
                        if ui.add_enabled(idle, b).clicked() {
                            self.start(Action::QuickFix, ui.ctx());
                        }
                    });
                });
            });
        ui.add_space(4.0);

        ui.columns(2, |cols| {
            theme::card(&mut cols[0], &p, |ui| {
                theme::card_title(ui, "🗑", "DNS Önbelleği");
                ui.label(RichText::new("Eski veya hatalı DNS kayıtlarını siler; siteler yeniden çözümlenir.").color(p.weak));
                ui.add_space(4.0);
                if ui.add_enabled(idle, theme::secondary_button(&p, "Önbelleği Temizle")).clicked() {
                    self.start(Action::FlushDns, ui.ctx());
                }
            });
            theme::card(&mut cols[1], &p, |ui| {
                theme::card_title(ui, "🔄", "IP Adresi");
                ui.label(RichText::new("IP adresini bırakır ve DHCP sunucusundan yenisini ister.").color(p.weak));
                ui.add_space(4.0);
                if ui.add_enabled(idle, theme::secondary_button(&p, "IP Adresini Yenile")).clicked() {
                    self.start(Action::RenewIp, ui.ctx());
                }
            });
        });
        ui.add_space(4.0);

        // Network status.
        theme::card(ui, &p, |ui| {
            ui.horizontal(|ui| {
                theme::card_title(ui, "📡", "Ağ Durumu");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(!self.status_loading, theme::secondary_button(&p, "⟳  Yenile").min_size(egui::vec2(0.0, 30.0)))
                        .clicked()
                    {
                        self.refresh_status(ui.ctx());
                    }
                    if self.status_loading {
                        ui.spinner();
                    } else if let Some(t) = &self.status_time {
                        ui.label(RichText::new(format!("Son güncelleme {t}")).size(12.0).color(p.weak));
                    }
                });
            });
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.input)
                .corner_radius(10)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical().id_salt("status").max_height(280.0).auto_shrink([false, true]).show(ui, |ui| {
                        match &self.status {
                            None => {
                                ui.label(RichText::new("Durum alınıyor...").color(p.weak));
                            }
                            Some(Ok(s)) => {
                                ui.add(egui::Label::new(RichText::new(s).monospace()).selectable(true));
                            }
                            Some(Err(e)) => {
                                ui.label(RichText::new(e).monospace().color(p.danger));
                            }
                        }
                    });
                });
        });
    }

    fn dns_page(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let idle = self.busy.is_none();
        Self::page_header(
            ui,
            &p,
            "DNS Sunucusu",
            "Etkin ağ bağdaştırıcılarının kullandığı DNS sunucusunu seçin.",
        );

        let options = [
            (DnsChoice::Auto, "Otomatik (DHCP)", "ağdan alınır", "Modeminizin veya internet sağlayıcınızın DNS'i."),
            (
                DnsChoice::Provider(DnsProvider::Google),
                "Google DNS",
                "8.8.8.8 · 8.8.4.4",
                "Hızlı ve güvenilir, dünya çapında yaygın.",
            ),
            (
                DnsChoice::Provider(DnsProvider::Opendns),
                "OpenDNS",
                "208.67.222.222 · 208.67.220.220",
                "Cisco altyapısı, kimlik avı sitelerine karşı koruma.",
            ),
        ];
        ui.columns(3, |cols| {
            for (col, (choice, title, sub, desc)) in cols.iter_mut().zip(options) {
                if theme::option_tile(col, &p, self.dns_choice == choice, title, sub, desc).clicked() {
                    self.dns_choice = choice;
                }
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(idle, theme::primary_button(&p, "  Seçimi Uygula  ")).clicked() {
                let action = match self.dns_choice {
                    DnsChoice::Auto => Action::ResetDns,
                    DnsChoice::Provider(pr) => Action::SetDns(pr),
                };
                self.start(action, ui.ctx());
            }
            ui.label(RichText::new("ℹ Değişiklikten sonra DNS önbelleği otomatik temizlenir.").size(12.5).color(p.weak));
        });
    }

    fn validate_proxy(&self) -> Result<ProxyConfig, String> {
        let host = self.proxy_host.trim();
        if host.is_empty() {
            return Err("Sunucu adresi boş olamaz.".into());
        }
        if host.contains(char::is_whitespace) || host.contains("://") {
            return Err("Sunucu adresini protokol olmadan yazın (ör. 127.0.0.1 veya proxy.sirket.com).".into());
        }
        let port: u16 = match self.proxy_port.trim().parse() {
            Ok(p) if p > 0 => p,
            _ => return Err("Port 1 ile 65535 arasında bir sayı olmalı.".into()),
        };
        let bypass = self.proxy_bypass.trim();
        Ok(ProxyConfig {
            host: host.to_string(),
            port,
            bypass: (!bypass.is_empty()).then(|| bypass.to_string()),
        })
    }

    fn proxy_page(&mut self, ui: &mut Ui) {
        let p = self.pal();
        let idle = self.busy.is_none();
        Self::page_header(ui, &p, "Proxy", "Sistem genelinde HTTP/HTTPS proxy ayarlayın veya kaldırın.");

        theme::card(ui, &p, |ui| {
            theme::card_title(ui, "🔌", "Proxy Sunucusu");
            ui.add_space(6.0);
            egui::Grid::new("proxy_form").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
                let field_w = 400.0;
                ui.label("Sunucu");
                ui.add(
                    egui::TextEdit::singleline(&mut self.proxy_host)
                        .hint_text("ör. 127.0.0.1 veya proxy.sirket.com")
                        .desired_width(field_w)
                        .margin(Margin::symmetric(10, 8)),
                );
                ui.end_row();
                ui.label("Port");
                ui.add(
                    egui::TextEdit::singleline(&mut self.proxy_port)
                        .hint_text("8080")
                        .char_limit(5)
                        .desired_width(110.0)
                        .margin(Margin::symmetric(10, 8)),
                );
                ui.end_row();
                ui.label("Hariç tutulanlar");
                ui.add(
                    egui::TextEdit::singleline(&mut self.proxy_bypass)
                        .hint_text("localhost, 127.0.0.1, *.local")
                        .desired_width(field_w)
                        .margin(Margin::symmetric(10, 8)),
                );
                ui.end_row();
            });
            ui.label(RichText::new("Hariç tutulan adresler virgülle ayrılır; bunlara proxy kullanılmadan bağlanılır.").size(12.5).color(p.weak));

            if let Some(e) = &self.proxy_error {
                ui.label(RichText::new(format!("✖ {e}")).color(p.danger));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(idle, theme::primary_button(&p, "  Proxy'yi Etkinleştir  ")).clicked() {
                    match self.validate_proxy() {
                        Ok(cfg) => {
                            self.proxy_error = None;
                            self.start(Action::SetProxy(cfg), ui.ctx());
                        }
                        Err(e) => self.proxy_error = Some(e),
                    }
                }
                if ui.add_enabled(idle, theme::danger_button(&p, "  Proxy'yi Kaldır  ")).clicked() {
                    self.proxy_error = None;
                    self.start(Action::ClearProxy, ui.ctx());
                }
            });
        });
        ui.add_space(4.0);

        let note = if cfg!(windows) {
            "Windows: Kullanıcı proxy'si (WinINet) ve WinHTTP birlikte ayarlanır. Açık tarayıcılar yeni ayarı yeniden başlatıldığında alır."
        } else if cfg!(target_os = "macos") {
            "macOS: Tüm etkin ağ servislerinde web (HTTP) ve güvenli web (HTTPS) proxy ayarlanır."
        } else {
            "Linux: GNOME masaüstü proxy'si ve /etc/profile.d ortam değişkenleri ayarlanır. Yeni açılan terminaller ayarı kullanır."
        };
        egui::Frame::new()
            .fill(p.accent_soft)
            .corner_radius(10)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("ℹ  {note}")).size(13.0));
            });
    }

    fn log_page(&mut self, ui: &mut Ui) {
        let p = self.pal();
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("İşlem Günlüğü").heading().family(crate::fonts::semibold()));
                ui.label(RichText::new("Bu oturumda yapılan işlemler ve sistem komutlarının çıktısı.").color(p.weak));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!self.log.is_empty(), theme::secondary_button(&p, "Temizle")).clicked() {
                    self.log.clear();
                }
                if ui.add_enabled(!self.log.is_empty(), theme::secondary_button(&p, "📋  Kopyala")).clicked() {
                    let text = self
                        .log
                        .iter()
                        .map(|e| format!("[{}] {} — {}\n{}", e.time, if e.ok { "OK" } else { "HATA" }, e.title, e.detail))
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    ui.ctx().copy_text(text);
                    self.toast = Some(Toast { ok: true, text: "Günlük panoya kopyalandı.".into(), since: Instant::now() });
                }
            });
        });
        ui.add_space(8.0);

        if self.log.is_empty() {
            theme::card(ui, &p, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(RichText::new("📋").size(34.0).color(p.weak));
                    ui.label(RichText::new("Henüz işlem yapılmadı.").color(p.weak));
                    ui.add_space(20.0);
                });
            });
            return;
        }

        let last = self.log.len() - 1;
        ScrollArea::vertical().id_salt("log").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            for (i, e) in self.log.iter().enumerate() {
                let (fg, icon) = if e.ok { (p.success, "✔") } else { (p.danger, "✖") };
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0, p.stroke))
                    .corner_radius(12)
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::CollapsingHeader::new(
                            RichText::new(format!("{icon}  {}    ", e.title)).color(fg).family(crate::fonts::semibold()),
                        )
                        .id_salt(("log", i))
                        .default_open(i == last)
                        .show(ui, |ui| {
                            egui::Frame::new()
                                .fill(p.input)
                                .corner_radius(8)
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.add(egui::Label::new(RichText::new(&e.detail).monospace()).selectable(true));
                                });
                        });
                        ui.label(RichText::new(&e.time).size(11.5).color(p.weak));
                    });
                ui.add_space(2.0);
            }
        });
    }
}

impl eframe::App for NetFixApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.poll();
        if self.busy.is_some() || self.status_loading {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        self.sidebar(ui);
        self.status_bar(ui);
        let p = self.pal();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::symmetric(28, 22)))
            .show(ui, |ui| {
                self.toast(ui);
                ScrollArea::vertical().id_salt("page").auto_shrink([false, false]).show(ui, |ui| {
                    // Cap the content width on wide windows (never widen it).
                    let w = ui.available_width().min(980.0);
                    ui.set_max_width(w);
                    match self.page {
                        Page::Overview => self.overview(ui),
                        Page::Dns => self.dns_page(ui),
                        Page::Proxy => self.proxy_page(ui),
                        Page::Log => self.log_page(ui),
                    }
                });
            });
    }
}

/// Shown when the app could not obtain administrator rights.
pub struct LockedApp {
    reason: String,
    retry: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl LockedApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        reason: String,
        retry: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        crate::fonts::install(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, cc.egui_ctx.global_style().visuals.dark_mode);
        Self { reason, retry }
    }
}

impl eframe::App for LockedApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let p = theme::palette(ui.ctx().global_style().visuals.dark_mode);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::same(32)))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() / 2.0 - 170.0).max(0.0));
                    ui.set_max_width(460.0);
                    theme::card(ui, &p, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("🔒").size(40.0));
                            ui.label(RichText::new("Yönetici yetkisi gerekli").size(21.0).family(crate::fonts::semibold()));
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "NetFix DNS, IP ve proxy ayarlarını değiştirdiği için yönetici yetkisiyle çalışmalıdır.",
                                )
                                .color(p.weak),
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new(&self.reason).color(p.danger).size(13.0));
                            ui.add_space(12.0);
                            if ui
                                .add(theme::primary_button(&p, "  Yönetici olarak yeniden başlat  "))
                                .clicked()
                            {
                                self.retry.store(true, std::sync::atomic::Ordering::SeqCst);
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if ui.add(theme::secondary_button(&p, "Çıkış")).clicked() {
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    });
                });
            });
    }
}
