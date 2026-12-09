//! Line icons (24×24, stroked) and the logo, drawn as inline SVG.
//!
//! SVG attributes can't read CSS variables, so callers pass the colour.

use crate::ui::*;

/// Path data per icon. Circles are written as two arcs.
fn paths(name: &str) -> &'static [&'static str] {
    match name {
        "home" => &["M3 10.5 12 4l9 6.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"],
        "wrench" => &["M14.7 6.3a4 4 0 0 0-5.4 5.4L4 17v3h3l5.3-5.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.4-.6-.6-2.4z"],
        "gauge" => &["M4 18a8 8 0 1 1 16 0", "m12 18 4-6"],
        "pulse" => &["M3 12h4l2-6 4 12 2-6h6"],
        "wifi" => &["M2.5 9a14 14 0 0 1 19 0", "M5.5 12.5a9.5 9.5 0 0 1 13 0", "M8.8 15.8a5 5 0 0 1 6.4 0", "M11 19a1 1 0 1 0 2 0a1 1 0 1 0 -2 0"],
        "sliders" => &["M4 7h10M18 7h2M4 17h2M10 17h10", "M14 7a2 2 0 1 0 4 0a2 2 0 1 0 -4 0", "M6 17a2 2 0 1 0 4 0a2 2 0 1 0 -4 0"],
        "clock" => &["M12 7v5l3 2", "M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0"],
        "gear" => &[
            "M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0",
            "M19.4 13.5a7.6 7.6 0 0 0 0-3l2-1.6-2-3.4-2.4 1a7.5 7.5 0 0 0-2.6-1.5L14 2.5h-4l-.4 2.5A7.5 7.5 0 0 0 7 6.5l-2.4-1-2 3.4 2 1.6a7.6 7.6 0 0 0 0 3l-2 1.6 2 3.4 2.4-1a7.5 7.5 0 0 0 2.6 1.5l.4 2.5h4l.4-2.5a7.5 7.5 0 0 0 2.6-1.5l2.4 1 2-3.4z",
        ],
        "info" => &["M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0", "M12 11v5M12 8h.01"],
        "chev" => &["m9 6 6 6-6 6"],
        "down" => &["m6 9 6 6 6-6"],
        "check" => &["m5 12 5 5 9-10"],
        "x" => &["M6 6l12 12M18 6 6 18"],
        "dash" => &["M7 12h10"],
        "copy" => &["M8 10a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2z", "M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"],
        "refresh" => &["M20 12a8 8 0 1 1-2.3-5.7M20 4v5h-5"],
        "ext" => &["M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"],
        "search" => &["M4 11a7 7 0 1 0 14 0a7 7 0 1 0 -14 0", "m20 20-3.5-3.5"],
        "play" => &["M7 5v14l11-7z"],
        _ => &[],
    }
}

#[component]
pub fn Icon(name: &'static str, color: String, #[props(default = 18)] size: u32, #[props(default = 1.75)] weight: f32) -> Element {
    let s = size.to_string();
    rsx! {
        svg {
            width: "{s}",
            height: "{s}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "{color}",
            stroke_width: "{weight}",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            for d in paths(name) {
                path { d: "{d}" }
            }
        }
    }
}

/// Window-control glyphs (10×10, 1 px lines).
#[component]
pub fn Glyph(name: &'static str, color: String) -> Element {
    let d = match name {
        "min" => "M0 5.5h10",
        "max" => "M.5 .5h9v9h-9z",
        "restore" => "M2.5 2.5V.5h7v7h-2M.5 2.5h7v7h-7z",
        _ => "M0 0l10 10M10 0 0 10",
    };
    rsx! {
        svg { width: "10", height: "10", view_box: "0 0 10 10", fill: "none", stroke: "{color}", stroke_width: "1",
            path { d: "{d}" }
        }
    }
}

/// The Asbrun mark in ink: three nested arches (Ásbrú, the bridge, drawn as
/// signal waves) on a rounded square.
#[component]
pub fn Logo(size: u32, ink: String, paper: String) -> Element {
    let s = size.to_string();
    rsx! {
        svg { width: "{s}", height: "{s}", view_box: "0 0 256 256",
            rect { x: "8", y: "8", width: "240", height: "240", rx: "60", fill: "{ink}" }
            for d in ["M44 184a84 84 0 0 1 168 0", "M76 184a52 52 0 0 1 104 0", "M108 184a20 20 0 0 1 40 0"] {
                path { d: "{d}", fill: "none", stroke: "{paper}", stroke_width: "18", stroke_linecap: "round" }
            }
        }
    }
}
