#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod fonts;
mod logo;
mod tab;
mod theme;

use app::NotingApp;
use eframe::egui;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let startup: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect();

    let icon_size = 128;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 680.0])
            .with_min_inner_size([460.0, 340.0])
            .with_icon(egui::IconData {
                rgba: logo::render(icon_size),
                width: icon_size,
                height: icon_size,
            }),
        ..Default::default()
    };

    eframe::run_native(
        "Noting",
        options,
        Box::new(move |cc| Ok(Box::new(NotingApp::new(cc, startup)))),
    )
}
