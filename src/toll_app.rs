use crate::gui::toll_explorer::TollExplorer;
use crate::gui::update_matrix::UpdateMatrix;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    UpdateMatrix,
    Explore,
}

pub struct TollApp {
    page: Page,
    update_matrix: UpdateMatrix,
    toll_explorer: TollExplorer,
}

impl TollApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let rs = cc
            .wgpu_render_state
            .as_ref()
            .expect("eframe must use the wgpu renderer");
        egui_glass::init(rs, 1);
        // A gradient makes refraction visible; a uniform colour looks almost flat.
        let mut wallpaper = egui::ColorImage::filled([256, 256], egui::Color32::WHITE);
        for y in 0..256 {
            for x in 0..256 {
                wallpaper[(x, y)] =
                    egui::Color32::from_rgb(70 + x as u8 / 2, 130, 180 + y as u8 / 4);
            }
        }
        egui_glass::set_backdrop(&cc.egui_ctx, rs, &wallpaper); // what the glass refracts
        let price_catalogs = Arc::new(PriceCatalogs::new());
        let name_normalizer_service = Arc::new(NameNormalizerService::default());
        Self {
            page: Page::default(),
            update_matrix: UpdateMatrix::new(
                Arc::clone(&price_catalogs),
                Arc::clone(&name_normalizer_service),
            ),
            toll_explorer: TollExplorer::new(price_catalogs, name_normalizer_service),
        }
    }
}

impl eframe::App for TollApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("nav_panel")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.selectable_value(&mut self.page, Page::UpdateMatrix, "Update matrix");
                ui.selectable_value(&mut self.page, Page::Explore, "Explore");
            });

        match self.page {
            Page::UpdateMatrix => {
                ui.add(&mut self.update_matrix);
            }
            Page::Explore => {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.add(&mut self.toll_explorer);
                    });
                });
            }
        }
    }
}
