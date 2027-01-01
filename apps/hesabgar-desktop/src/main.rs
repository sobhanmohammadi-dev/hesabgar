//! Entry point for the hesabgar desktop workspace foundation.

#![forbid(unsafe_code)]

mod app;

use app::HesabgarApp;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "hesabgar",
        options,
        Box::new(|cc| Ok(Box::new(HesabgarApp::new(cc)))),
    )?;
    Ok(())
}
