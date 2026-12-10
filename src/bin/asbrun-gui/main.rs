//! Asbrun graphical interface (Dioxus Native). Always runs with
//! administrator/root rights: when started without them it relaunches itself
//! elevated, or shows a screen that explains why it can't.

// No console window behind the GUI on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod icons;
mod pages;
mod shell;
mod style;
mod worker;

/// What components use: the parts of Dioxus this app needs.
mod ui {
    pub use dioxus_core::{spawn, use_drop, use_hook, Element, EventHandler};
    pub use dioxus_core_macro::{component, rsx, Props};
    pub use dioxus_hooks::*;
    pub use dioxus_html as dioxus_elements;
    pub use dioxus_html::{events::*, extensions::*, GlobalAttributesExtension, SvgAttributesExtension};
    pub use dioxus_signals::*;
}

use asbrun::elevate;
use winit::dpi::LogicalSize;
use winit::window::{Icon, WindowAttributes};

/// The window/taskbar icon, decoded from the embedded PNG.
fn window_icon() -> Option<Icon> {
    const PNG: &[u8] = include_bytes!("../../../assets/icon/asbrun-256.png");
    let mut decoder = png::Decoder::new(PNG);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        _ => return None,
    };
    Icon::from_rgba(rgba, info.width, info.height).ok()
}

fn attributes() -> WindowAttributes {
    let attrs = WindowAttributes::default()
        .with_title("Asbrun")
        .with_inner_size(LogicalSize::new(920.0, 540.0))
        .with_min_inner_size(LogicalSize::new(800.0, 500.0))
        .with_decorations(false)
        .with_window_icon(window_icon());
    // macOS: keep the native window style for its rounded corners and shadow,
    // but hide the system title bar and buttons; Asbrun draws its own.
    #[cfg(target_os = "macos")]
    let attrs = {
        use winit::platform::macos::WindowAttributesExtMacOS;
        attrs
            .with_decorations(true)
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true)
            .with_titlebar_buttons_hidden(true)
    };
    // Debug builds only: keep the window on top for screenshots.
    if app::screenshot_mode() {
        attrs.with_window_level(winit::window::WindowLevel::AlwaysOnTop)
    } else {
        attrs
    }
}

fn main() {
    asbrun::i18n::init();

    // Debug builds only: preview the UI without elevation (operations will fail).
    let dev_preview = cfg!(debug_assertions) && std::env::var_os("ASBRUN_DEV_PREVIEW").is_some();
    if elevate::is_elevated() || dev_preview {
        shell::launch(app::root, attributes());
        return;
    }

    // Try to elevate automatically, unless this already is a failed elevated
    // relaunch (avoids an endless relaunch loop).
    let reason = if elevate::was_relaunched() {
        asbrun::ts("Elevation failed.", "Yetki yükseltme başarısız oldu.").to_string()
    } else {
        match elevate::relaunch_elevated() {
            Ok(()) => return,
            Err(e) => format!("{e:#}"),
        }
    };
    let _ = app::LOCK_REASON.set(reason);
    shell::launch(app::locked_root, attributes());
}
