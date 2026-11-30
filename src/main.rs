use eframe::egui;
use toll_app::TollApp;

pub mod gui;
mod name_normalizer_service;
mod price_catalogs;
mod toll_app;

fn main() -> eframe::Result {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Waze Toll Tool",
        options,
        Box::new(|cc| Ok(Box::new(TollApp::new(cc)))),
    )
}
