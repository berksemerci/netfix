//! Colors, styling and small reusable widgets for the netfix GUI.

use eframe::egui::{
    self,
    text::{LayoutJob, TextWrapping},
    Align2, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Painter, Pos2, Rect,
    Response, RichText, Sense, Shadow, Stroke, StrokeKind, TextStyle, Ui, Vec2, Visuals,
};
use netfix::wifi::{ChannelScore, Load};
use netfix::{t, ts};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub warn: Color32,
    pub input: Color32,
    /// "Buy me a coffee" button colors.
    pub coffee_bg: Color32,
    pub coffee_fg: Color32,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color32::from_rgb(0x0F, 0x11, 0x17),
            sidebar: Color32::from_rgb(0x14, 0x17, 0x20),
            card: Color32::from_rgb(0x1A, 0x1E, 0x29),
            card_hover: Color32::from_rgb(0x21, 0x26, 0x34),
            stroke: Color32::from_rgb(0x2A, 0x30, 0x40),
            text: Color32::from_rgb(0xE7, 0xE9, 0xF0),
            weak: Color32::from_rgb(0x8B, 0x92, 0xA6),
            accent: Color32::from_rgb(0x5B, 0x8C, 0xFF),
            accent_soft: Color32::from_rgba_unmultiplied(0x5B, 0x8C, 0xFF, 34),
            success: Color32::from_rgb(0x3D, 0xD6, 0x8C),
            success_soft: Color32::from_rgba_unmultiplied(0x3D, 0xD6, 0x8C, 30),
            danger: Color32::from_rgb(0xFF, 0x6B, 0x6B),
            danger_soft: Color32::from_rgba_unmultiplied(0xFF, 0x6B, 0x6B, 30),
            warn: Color32::from_rgb(0xF5, 0xB8, 0x4B),
            input: Color32::from_rgb(0x12, 0x15, 0x1D),
            coffee_bg: Color32::from_rgb(0xFF, 0xDD, 0x00),
            coffee_fg: Color32::from_rgb(0x1A, 0x1E, 0x2A),
        }
    } else {
        Palette {
            bg: Color32::from_rgb(0xF3, 0xF5, 0xF9),
            sidebar: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_hover: Color32::from_rgb(0xF7, 0xF9, 0xFC),
            stroke: Color32::from_rgb(0xE1, 0xE5, 0xEE),
            text: Color32::from_rgb(0x1A, 0x1E, 0x2A),
            weak: Color32::from_rgb(0x5C, 0x64, 0x78),
            accent: Color32::from_rgb(0x3B, 0x6E, 0xF5),
            accent_soft: Color32::from_rgba_unmultiplied(0x3B, 0x6E, 0xF5, 26),
            success: Color32::from_rgb(0x15, 0xA3, 0x62),
            success_soft: Color32::from_rgba_unmultiplied(0x15, 0xA3, 0x62, 26),
            danger: Color32::from_rgb(0xE0, 0x45, 0x45),
            danger_soft: Color32::from_rgba_unmultiplied(0xE0, 0x45, 0x45, 24),
            warn: Color32::from_rgb(0xC9, 0x85, 0x0F),
            input: Color32::from_rgb(0xF6, 0xF8, 0xFB),
            coffee_bg: Color32::from_rgb(0xFF, 0xDD, 0x00),
            coffee_fg: Color32::from_rgb(0x1A, 0x1E, 0x2A),
        }
    }
}

/// Applies the palette and spacing to the whole egui context.
pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.stroke);
    v.window_corner_radius = CornerRadius::same(14);
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(60) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(40) };
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = p.input;
    v.faint_bg_color = p.card_hover;
    v.code_bg_color = p.input;
    v.hyperlink_color = p.accent;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.danger;

    let r = CornerRadius::same(10);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.card;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.stroke);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    for (state, fill) in [
        (&mut w.inactive, p.card_hover),
        (&mut w.hovered, p.stroke),
        (&mut w.active, p.stroke),
        (&mut w.open, p.card_hover),
    ] {
        state.weak_bg_fill = fill;
        state.bg_fill = fill;
        state.corner_radius = r;
        state.fg_stroke = Stroke::new(1.0, p.text);
    }
    w.inactive.bg_stroke = Stroke::new(1.0, p.stroke);
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.7));
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.hovered.expansion = 0.0;
    w.active.expansion = 0.0;
    ctx.set_visuals(v);

    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(10.0, 10.0);
        s.spacing.button_padding = Vec2::new(14.0, 8.0);
        s.spacing.interact_size.y = 32.0;
        s.text_styles = [
            (TextStyle::Heading, FontId::new(25.0, crate::fonts::semibold())),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.5, crate::fonts::semibold())),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
        ]
        .into();
    });
}

/// A rounded content card.
pub fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.stroke))
        .corner_radius(14)
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Plain top-down layout: parents like `ui.columns` are justified,
            // which would stretch word spacing in wrapped labels.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner
        })
        .inner
}

/// Card title with an icon.
pub fn card_title(ui: &mut Ui, icon: &str, title: &str) {
    ui.label(RichText::new(format!("{icon}  {title}")).size(16.5).family(crate::fonts::semibold()));
}

pub fn primary_button(p: &Palette, text: &str) -> Button<'static> {
    Button::new(RichText::new(text.to_string()).color(Color32::WHITE).family(crate::fonts::semibold()))
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(10)
        .min_size(Vec2::new(0.0, 38.0))
}

pub fn secondary_button(p: &Palette, text: &str) -> Button<'static> {
    Button::new(RichText::new(text.to_string()).color(p.text))
        .fill(p.card_hover)
        .stroke(Stroke::new(1.0, p.stroke))
        .corner_radius(10)
        .min_size(Vec2::new(0.0, 38.0))
}

/// Warm yellow "Buy me a coffee" button.
pub fn coffee_button(p: &Palette, text: &str) -> Button<'static> {
    Button::new(RichText::new(text.to_string()).color(p.coffee_fg).family(crate::fonts::semibold()))
        .fill(p.coffee_bg)
        .stroke(Stroke::NONE)
        .corner_radius(10)
        .min_size(Vec2::new(0.0, 30.0))
}

pub fn danger_button(p: &Palette, text: &str) -> Button<'static> {
    Button::new(RichText::new(text.to_string()).color(p.danger).family(crate::fonts::semibold()))
        .fill(p.danger_soft)
        .stroke(Stroke::new(1.0, p.danger.gamma_multiply(0.5)))
        .corner_radius(10)
        .min_size(Vec2::new(0.0, 38.0))
}

/// Small filled status dot (painted, so it doesn't depend on font glyphs).
pub fn dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
}

/// Small colored pill with a status dot, e.g. "● Yönetici".
pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(255)
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // `horizontal` follows the parent's direction; keep the dot first.
                let rtl = ui.layout().prefer_right_to_left();
                if !rtl {
                    dot(ui, fg);
                }
                ui.label(RichText::new(text).color(fg).size(12.5).family(crate::fonts::semibold()));
                if rtl {
                    dot(ui, fg);
                }
            });
        });
}

/// Painted radio indicator.
fn radio(ui: &mut Ui, p: &Palette, selected: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let c = rect.center();
    if selected {
        ui.painter().circle_stroke(c, 7.5, Stroke::new(2.0, p.accent));
        ui.painter().circle_filled(c, 4.0, p.accent);
    } else {
        ui.painter().circle_stroke(c, 7.5, Stroke::new(1.5, p.weak));
    }
}

/// Full-width sidebar navigation row.
pub fn nav_item(ui: &mut Ui, p: &Palette, icon: &str, label: &str, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let painter = ui.painter();
    let fill = if selected {
        p.accent_soft
    } else if resp.hovered() {
        p.card_hover
    } else {
        Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 10, fill);
    if selected {
        let bar = egui::Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 10.0), Vec2::new(3.0, 20.0));
        painter.rect_filled(bar, 2, p.accent);
    }
    let color = if selected { p.accent } else { p.text };
    painter.text(
        rect.left_center() + Vec2::new(16.0, 0.0),
        Align2::LEFT_CENTER,
        icon,
        FontId::proportional(16.0),
        color,
    );
    painter.text(
        rect.left_center() + Vec2::new(44.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(14.5, if selected { crate::fonts::semibold() } else { FontFamily::Proportional }),
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Selectable option tile (used for DNS providers).
pub fn option_tile(ui: &mut Ui, p: &Palette, selected: bool, title: &str, sub: &str, desc: &str) -> Response {
    let stroke = if selected { Stroke::new(2.0, p.accent) } else { Stroke::new(1.0, p.stroke) };
    let fill = if selected { p.accent_soft } else { p.card };
    let inner = Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(12)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(104.0);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.horizontal(|ui| {
                    radio(ui, p, selected);
                    ui.label(RichText::new(title).size(15.5).family(crate::fonts::semibold()));
                });
                ui.label(RichText::new(sub).monospace().size(12.0).color(p.accent));
                ui.label(RichText::new(desc).color(p.weak).size(13.0));
            });
        });
    ui.interact(inner.response.rect, egui::Id::unique(("option_tile", title)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Window/taskbar icon: the NetFix logo, rendered by scripts/make_icons.py.
pub fn app_icon() -> egui::IconData {
    const PNG: &[u8] = include_bytes!("../../../assets/icon/netfix-256.png");
    eframe::icon_data::from_png_bytes(PNG).unwrap_or_default()
}

/// The NetFix logo as an image of `size` points (texture created once).
pub fn logo(ui: &mut Ui, size: f32) -> egui::Response {
    let id = egui::Id::unique("netfix_logo_texture");
    let ctx = ui.ctx().clone();
    let tex = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let icon = app_icon();
        let img = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
        let opts = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
        let t = ctx.load_texture("netfix_logo", img, opts);
        ctx.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), Vec2::splat(size))))
}

// ------------------------------------------------------------- Wi-Fi widgets

/// Translucent version of a palette color (for pill/chip backgrounds).
pub fn soft(c: Color32) -> Color32 {
    c.gamma_multiply(0.16)
}

/// Color for a channel load: clear/light green, busy amber, congested red.
pub fn load_color(p: &Palette, load: Load) -> Color32 {
    match load {
        Load::Clear | Load::Light => p.success,
        Load::Busy => p.warn,
        Load::Congested => p.danger,
    }
}

/// Color for a signal quality percentage.
pub fn quality_color(p: &Palette, quality: u8) -> Color32 {
    match quality {
        60.. => p.success,
        35..=59 => p.warn,
        _ => p.danger,
    }
}

/// Pill showing a channel load ("● Busy").
pub fn load_pill(ui: &mut Ui, p: &Palette, text: &str, load: Load) {
    let c = load_color(p, load);
    pill(ui, text, c, soft(c));
}

/// Paints a horizontal signal-strength bar into `rect`.
pub fn paint_signal_bar(painter: &Painter, rect: Rect, p: &Palette, quality: u8) {
    let r = (rect.height() / 2.0) as u8;
    painter.rect_filled(rect, r, p.stroke);
    let w = (rect.width() * f32::from(quality.min(100)) / 100.0).max(rect.height());
    let fill = Rect::from_min_size(rect.min, Vec2::new(w, rect.height()));
    painter.rect_filled(fill, r, quality_color(p, quality));
}

/// Signal-strength bar widget, `width` wide and vertically centered in a row.
pub fn signal_bar(ui: &mut Ui, p: &Palette, quality: u8, width: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::hover());
    let bar = Rect::from_center_size(rect.center(), Vec2::new(width, 7.0));
    paint_signal_bar(ui.painter(), bar, p, quality);
    resp
}

/// Paints single-line text left-aligned at `pos` (vertical center), cut off
/// with "…" when wider than `max_w`.
pub fn paint_text_trunc(painter: &Painter, pos: Pos2, text: &str, font: FontId, color: Color32, max_w: f32) {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = TextWrapping::truncate_at_width(max_w.max(10.0));
    let galley = painter.layout_job(job);
    let top = Pos2::new(pos.x, pos.y - galley.size().y / 2.0);
    painter.galley(top, galley, color);
}

/// Tooltip body for one channel.
fn channel_tooltip(ui: &mut Ui, p: &Palette, c: &ChannelScore) {
    let ch = c.channel;
    let load = c.load.label();
    ui.label(
        RichText::new(t!("Channel {ch} · {load}", "{ch}. kanal · {load}"))
            .family(crate::fonts::semibold())
            .color(load_color(p, c.load)),
    );
    let n = c.overlapping;
    let same = c.same_channel;
    ui.label(t!(
        "{n} overlapping network(s), {same} on this exact channel",
        "{n} çakışan ağ, {same} tanesi tam bu kanalda"
    ));
    if c.dfs {
        ui.label(RichText::new(ts("DFS channel (shared with radar)", "DFS kanalı (radarla paylaşılır)")).color(p.weak).size(12.5));
    }
}

/// Bar chart of 2.4 GHz channel interference (channels 1–13).
///
/// Bar height grows with the square root of the score so lightly used
/// channels stay visible next to congested ones.
pub fn channel_chart(ui: &mut Ui, p: &Palette, channels: &[ChannelScore], current: Option<u16>, best: Option<u16>) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 196.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let slot = w / channels.len().max(1) as f32;
    let top_pad = 24.0;
    let base_y = rect.bottom() - 46.0;
    let max_h = base_y - rect.top() - top_pad;
    let max_score = channels.iter().map(|c| c.score).fold(0.0, f32::max).max(2.0);

    for (i, c) in channels.iter().enumerate() {
        let x0 = rect.left() + slot * i as f32;
        let slot_rect = Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x0 + slot, rect.bottom()));
        let cx = slot_rect.center().x;
        let main = netfix::wifi::CHANNELS_2_4_RECOMMENDED.contains(&c.channel);
        let is_best = best == Some(c.channel);
        let is_cur = current == Some(c.channel);

        let resp = ui
            .interact(slot_rect, ui.make_persistent_id(("ch24", c.channel)), Sense::hover())
            .on_hover_ui(|ui| channel_tooltip(ui, p, c));
        let col_rect = Rect::from_min_max(Pos2::new(x0 + 2.0, rect.top() + 2.0), Pos2::new(x0 + slot - 2.0, base_y + 22.0));
        if resp.hovered() {
            painter.rect_filled(col_rect, 8, p.stroke.gamma_multiply(0.6));
        } else if main {
            painter.rect_filled(col_rect, 8, p.card_hover);
        }

        let frac = if c.score > 0.0 { (c.score / max_score).sqrt().min(1.0) } else { 0.0 };
        let bh = (frac * max_h).max(if c.score > 0.0 { 6.0 } else { 3.0 });
        let bw = (slot * 0.56).min(34.0);
        let bar = Rect::from_min_max(Pos2::new(cx - bw / 2.0, base_y - bh), Pos2::new(cx + bw / 2.0, base_y));
        let fill = if is_best { p.accent } else { load_color(p, c.load).gamma_multiply(0.8) };
        painter.rect_filled(bar, CornerRadius { nw: 5, ne: 5, sw: 1, se: 1 }, fill);
        if is_cur {
            painter.rect_stroke(bar.expand(2.5), 6, Stroke::new(2.0, p.text), StrokeKind::Outside);
        }
        if is_best {
            painter.text(
                Pos2::new(cx, bar.top() - if is_cur { 8.0 } else { 5.0 }),
                Align2::CENTER_BOTTOM,
                ts("Best", "En iyi"),
                FontId::new(11.5, crate::fonts::semibold()),
                p.accent,
            );
        }

        let num_color = if is_best {
            p.accent
        } else if main || is_cur {
            p.text
        } else {
            p.weak
        };
        let num_font = if main || is_best || is_cur { crate::fonts::semibold() } else { FontFamily::Proportional };
        painter.text(Pos2::new(cx, base_y + 11.0), Align2::CENTER_CENTER, c.channel.to_string(), FontId::new(13.0, num_font), num_color);

        if is_cur {
            let you = ts("You", "Siz");
            let galley = painter.layout_no_wrap(you.to_string(), FontId::new(11.0, crate::fonts::semibold()), p.card);
            let tag = Rect::from_center_size(Pos2::new(cx, base_y + 34.0), galley.size() + Vec2::new(12.0, 4.0));
            painter.rect_filled(tag, 255, p.text);
            painter.galley(tag.center() - galley.size() / 2.0, galley, p.card);
        }
    }
    painter.line_segment(
        [Pos2::new(rect.left(), base_y + 0.5), Pos2::new(rect.right(), base_y + 0.5)],
        Stroke::new(1.0, p.stroke),
    );
}

/// Compact wrap of 5 GHz channel chips, colored by load.
pub fn channel_chips(ui: &mut Ui, p: &Palette, channels: &[ChannelScore], current: Option<u16>, best: Option<u16>) {
    // Spread the chips over as few rows as possible with equal row lengths.
    const GAP: f32 = 6.0;
    const MIN_W: f32 = 46.0;
    let avail = ui.available_width();
    let n = channels.len().max(1);
    let fit = (((avail + GAP) / (MIN_W + GAP)).floor() as usize).max(1);
    let rows = n.div_ceil(fit);
    let per_row = n.div_ceil(rows);
    let chip_w = ((avail - GAP * (per_row as f32 - 1.0)) / per_row as f32 - 0.5).clamp(MIN_W.min(avail), 72.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
        for (i, c) in channels.iter().enumerate() {
            if i > 0 && i % per_row == 0 {
                ui.end_row();
            }
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(chip_w, 44.0), Sense::hover());
            let resp = resp.on_hover_ui(|ui| channel_tooltip(ui, p, c));
            let is_best = best == Some(c.channel);
            let is_cur = current == Some(c.channel);
            let lc = load_color(p, c.load);
            let (fill, fg) = if is_best {
                (p.accent, Color32::WHITE)
            } else {
                (if resp.hovered() { lc.gamma_multiply(0.28) } else { soft(lc) }, lc)
            };
            let painter = ui.painter();
            painter.rect_filled(rect, 10, fill);
            if is_cur {
                painter.rect_stroke(rect, 10, Stroke::new(2.0, p.text), StrokeKind::Inside);
            }
            let sub = if is_best {
                ts("Best", "En iyi")
            } else if is_cur {
                ts("You", "Siz")
            } else if c.dfs {
                "DFS"
            } else {
                ""
            };
            let num_y = if sub.is_empty() { rect.center().y } else { rect.top() + 16.0 };
            painter.text(
                Pos2::new(rect.center().x, num_y),
                Align2::CENTER_CENTER,
                c.channel.to_string(),
                FontId::new(15.0, crate::fonts::semibold()),
                fg,
            );
            if !sub.is_empty() {
                let sub_color = if is_best {
                    Color32::WHITE
                } else if is_cur {
                    p.text
                } else {
                    p.weak
                };
                painter.text(
                    Pos2::new(rect.center().x, rect.bottom() - 11.0),
                    Align2::CENTER_CENTER,
                    sub,
                    FontId::new(10.5, crate::fonts::semibold()),
                    sub_color,
                );
            }
        }
    });
}

/// Legend for the channel load colors.
pub fn load_legend(ui: &mut Ui, p: &Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let items = [
            (p.success, ts("Clear / light", "Boş / az yoğun")),
            (p.warn, ts("Busy", "Yoğun")),
            (p.danger, ts("Congested", "Çok yoğun")),
            (p.accent, ts("Recommended", "Önerilen")),
        ];
        for (c, label) in items {
            dot(ui, c);
            ui.label(RichText::new(label).size(12.0).color(p.weak));
            ui.add_space(8.0);
        }
    });
}

// ------------------------------------------------------------- About widgets

/// Small sidebar button ("ℹ About"), highlighted while its page is open.
pub fn small_nav_button(p: &Palette, text: &str, selected: bool) -> Button<'static> {
    let (fg, fill, stroke) = if selected {
        (p.accent, p.accent_soft, Stroke::new(1.0, p.accent.gamma_multiply(0.6)))
    } else {
        (p.text, p.card_hover, Stroke::new(1.0, p.stroke))
    };
    Button::new(RichText::new(text.to_string()).size(12.5).color(fg).family(crate::fonts::semibold()))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(8)
        .min_size(Vec2::new(0.0, 22.0))
}

/// Accent-colored clickable text (links are opened by the caller).
pub fn link(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    let resp = ui.add(egui::Label::new(RichText::new(text).color(p.accent)).sense(Sense::click()).truncate());
    if resp.hovered() {
        let r = resp.rect;
        ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(1.0, p.accent));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Clickable chip "label ×count" (license summary).
pub fn count_chip(ui: &mut Ui, p: &Palette, label: &str, count: usize, selected: bool) -> Response {
    let font = FontId::new(12.5, crate::fonts::semibold());
    let label_g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), if selected { Color32::WHITE } else { p.text });
    let count_g = ui.painter().layout_no_wrap(
        format!("×{count}"),
        FontId::new(12.5, FontFamily::Proportional),
        if selected { Color32::WHITE } else { p.weak },
    );
    let size = Vec2::new(label_g.size().x + count_g.size().x + 30.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if selected {
        p.accent
    } else if resp.hovered() {
        p.stroke
    } else {
        p.card_hover
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 255, fill);
    if !selected {
        painter.rect_stroke(rect, 255, Stroke::new(1.0, p.stroke), StrokeKind::Inside);
    }
    let y = rect.center().y;
    let lx = rect.left() + 12.0;
    painter.galley(Pos2::new(lx, y - label_g.size().y / 2.0), label_g.clone(), p.text);
    painter.galley(Pos2::new(lx + label_g.size().x + 6.0, y - count_g.size().y / 2.0), count_g, p.weak);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Paints a right-aligned license pill ending at `right` (vertical center `y`),
/// at most `max_w` wide. Returns its left edge.
pub fn paint_license_pill(painter: &Painter, p: &Palette, right: f32, y: f32, text: &str, max_w: f32) -> f32 {
    let mut job = LayoutJob::simple_singleline(text.to_string(), FontId::new(12.0, crate::fonts::semibold()), p.accent);
    job.wrap = TextWrapping::truncate_at_width((max_w - 20.0).max(20.0));
    let g = painter.layout_job(job);
    let rect = Rect::from_min_max(Pos2::new(right - g.size().x - 20.0, y - 11.0), Pos2::new(right, y + 11.0));
    painter.rect_filled(rect, 255, soft(p.accent));
    painter.galley(Pos2::new(rect.left() + 10.0, y - g.size().y / 2.0), g, p.accent);
    rect.left()
}

/// Paints a small disclosure triangle (right when closed, down when open).
pub fn paint_chevron(painter: &Painter, center: Pos2, open: bool, color: Color32) {
    let s = 4.5;
    let pts = if open {
        vec![center + Vec2::new(-s, -s * 0.55), center + Vec2::new(s, -s * 0.55), center + Vec2::new(0.0, s * 0.75)]
    } else {
        vec![center + Vec2::new(-s * 0.55, -s), center + Vec2::new(s * 0.75, 0.0), center + Vec2::new(-s * 0.55, s)]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}
