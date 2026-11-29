//! Colors, styling and small reusable widgets for the netfix GUI.

use eframe::egui::{
    self, Align2, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Response,
    RichText, Sense, Shadow, Stroke, TextStyle, Ui, Vec2, Visuals,
};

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
        }
    } else {
        Palette {
            bg: Color32::from_rgb(0xF3, 0xF5, 0xF9),
            sidebar: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card_hover: Color32::from_rgb(0xF7, 0xF9, 0xFC),
            stroke: Color32::from_rgb(0xE1, 0xE5, 0xEE),
            text: Color32::from_rgb(0x1A, 0x1E, 0x2A),
            weak: Color32::from_rgb(0x6A, 0x72, 0x86),
            accent: Color32::from_rgb(0x3B, 0x6E, 0xF5),
            accent_soft: Color32::from_rgba_unmultiplied(0x3B, 0x6E, 0xF5, 26),
            success: Color32::from_rgb(0x15, 0xA3, 0x62),
            success_soft: Color32::from_rgba_unmultiplied(0x15, 0xA3, 0x62, 26),
            danger: Color32::from_rgb(0xE0, 0x45, 0x45),
            danger_soft: Color32::from_rgba_unmultiplied(0xE0, 0x45, 0x45, 24),
            warn: Color32::from_rgb(0xC9, 0x85, 0x0F),
            input: Color32::from_rgb(0xF6, 0xF8, 0xFB),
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
                dot(ui, fg);
                ui.label(RichText::new(text).color(fg).size(12.5).family(crate::fonts::semibold()));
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

/// Generates the window icon: a rounded accent square with a white ring.
pub fn app_icon() -> egui::IconData {
    const N: u32 = 64;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    let c = (N as f32 - 1.0) / 2.0;
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 - c, y as f32 - c);
            // Rounded square mask (radius 14).
            let (qx, qy) = ((fx.abs() - (c - 14.0)).max(0.0), (fy.abs() - (c - 14.0)).max(0.0));
            let inside = (qx * qx + qy * qy).sqrt() <= 14.0;
            let d = (fx * fx + fy * fy).sqrt();
            let px = if !inside {
                [0, 0, 0, 0]
            } else if (d - 17.0).abs() < 4.0 || d < 6.0 {
                [255, 255, 255, 255]
            } else {
                let t = y as f32 / N as f32;
                [(0x5B as f32 - 30.0 * t) as u8, (0x8C as f32 - 30.0 * t) as u8, 0xFF, 255]
            };
            rgba.extend_from_slice(&px);
        }
    }
    egui::IconData { rgba, width: N, height: N }
}
