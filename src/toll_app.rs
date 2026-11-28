use crate::gui::toll_explorer::TollExplorer;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use std::sync::Arc;

/// Zone de texte multi-lignes qui remplit tout l'espace disponible.
pub fn text_area(ui: &mut egui::Ui, id: &str, text: &mut String) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_sized(
                ui.available_size(),
                egui::TextEdit::multiline(text).id_salt(id),
            );
        });
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    UpdateMatrix,
    Explore,
}

pub struct TollApp {
    page: Page,
    top_left: String,
    bottom_left: String,
    right: String,
    toll_explorer: TollExplorer,
}

impl TollApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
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
        let price_catalogs = Arc::new(PriceCatalogs::default());
        let name_normalizer_service = Arc::new(NameNormalizerService::default());
        Self {
            page: Page::default(),
            top_left: String::new(),
            bottom_left: String::new(),
            right: String::new(),
            toll_explorer: TollExplorer::new(price_catalogs, name_normalizer_service),
        }
    }

    fn on_go(&mut self) {
        // updateMatrix/France
        // TODO: traitement à brancher ici
    }
}

impl TollApp {
    fn update_matrix_ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("left_panel")
            .resizable(true)
            .default_size(ui.available_width() / 2.0)
            .show(ui, |ui| {
                let half = ui.available_height() / 2.0;
                egui::Panel::top("top_left_panel")
                    .resizable(true)
                    .default_size(half)
                    .show(ui, |ui| {
                        text_area(ui, "top_left", &mut self.top_left);
                    });
                egui::Panel::top("go_panel")
                    .resizable(false)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if ui.button("Go").clicked() {
                                self.on_go();
                            }
                        });
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    text_area(ui, "bottom_left", &mut self.bottom_left);
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            text_area(ui, "right", &mut self.right);
        });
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
            Page::UpdateMatrix => self.update_matrix_ui(ui),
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
