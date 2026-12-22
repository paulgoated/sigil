#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod background;
mod cover;
mod desktop;
mod discord;
mod fx;
mod lastfm;
mod lyrics;
mod net;
mod online;
mod stream;
mod ui_overlays;
mod ui_mini;
mod ui_pages;
mod engine;
mod icons;
mod library;
mod store;
mod theme;
mod tools;
mod ui_bottom;
mod ui_center;
mod ui_left;
mod ui_right;
mod ui_top;
mod updater;
mod vibe;
mod widgets;

fn main() -> eframe::Result {
    let exe = std::env::current_exe();
    updater::clean_up();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Sigil")
            .with_decorations(false)
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([1100.0, 680.0])
            .with_icon(eframe::egui::IconData { rgba: desktop::icon_rgba(64), width: 64, height: 64 }),
        centered: true,
        ..Default::default()
    };
    let result = eframe::run_native("Sigil", options, Box::new(|cc| Ok(Box::new(app::SigilApp::new(cc)))));
    // Started only now, so the new version finds the hotkeys and the tray free.
    if updater::RESTART.load(std::sync::atomic::Ordering::Relaxed) {
        if let Ok(exe) = exe {
            let _ = std::process::Command::new(exe).spawn();
        }
    }
    result
}

/// Background behind floating buttons.
pub fn left_bg() -> eframe::egui::Color32 {
    eframe::egui::Color32::BLACK
}
