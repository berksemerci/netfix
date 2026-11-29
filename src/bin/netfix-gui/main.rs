//! netfix graphical interface. Always runs with administrator/root rights:
//! when started without them it relaunches itself elevated.

// No console window behind the GUI on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod fonts;
mod theme;

use netfix::elevate;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("NetFix")
            .with_app_id("netfix")
            .with_inner_size([1060.0, 720.0])
            .with_min_inner_size([880.0, 600.0])
            .with_icon(theme::app_icon()),
        ..Default::default()
    }
}

fn main() -> eframe::Result {
    netfix::i18n::init();
    let mut reason: Option<String> = None;

    // Debug builds only: preview the UI without elevation (operations will fail).
    let dev_preview = cfg!(debug_assertions) && std::env::var_os("NETFIX_DEV_PREVIEW").is_some();

    loop {
        if elevate::is_elevated() || dev_preview {
            return eframe::run_native(
                "NetFix",
                native_options(),
                Box::new(|cc| Ok(Box::new(app::NetFixApp::new(cc)))),
            );
        }

        // Try to elevate automatically, unless this already is a failed
        // elevated relaunch (avoids an endless relaunch loop).
        if reason.is_none() && !elevate::was_relaunched() {
            match elevate::relaunch_elevated() {
                Ok(()) => return Ok(()),
                Err(e) => reason = Some(format!("{e:#}")),
            }
        }
        let why = reason
            .take()
            .unwrap_or_else(|| netfix::ts("Elevation failed.", "Yetki yükseltme başarısız oldu.").to_string());

        let retry = Arc::new(AtomicBool::new(false));
        let retry_flag = retry.clone();
        eframe::run_native(
            "NetFix",
            native_options(),
            Box::new(move |cc| Ok(Box::new(app::LockedApp::new(cc, why, retry_flag)))),
        )?;

        if !retry.load(Ordering::SeqCst) {
            return Ok(());
        }
        match elevate::relaunch_elevated() {
            Ok(()) => return Ok(()),
            Err(e) => reason = Some(format!("{e:#}")),
        }
    }
}
