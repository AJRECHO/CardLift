#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use cardlift::app::{ExtractApp, app_icon};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> eframe::Result<()> {
    let title = format!("CardLift v{VERSION}");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 830.0])
            .with_min_inner_size([820.0, 600.0])
            .with_icon(Arc::new(app_icon()))
            .with_title(title.clone()),
        ..Default::default()
    };

    eframe::run_native(
        &title,
        options,
        Box::new(|cc| Ok(Box::new(ExtractApp::new(cc)))),
    )
}
