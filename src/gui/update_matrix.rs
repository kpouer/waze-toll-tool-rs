use crate::audit::Audit;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::price_catalog::PriceCatalog;
use egui::{Response, Ui, Widget};
use std::sync::Arc;
use thiserror::Error;
use waze_toll_model::{EntryExitMatrix, Toll, Tolls};

/// Zone de texte multi-lignes qui remplit tout l'espace disponible.
fn text_area(ui: &mut Ui, id: &str, text: &mut String) {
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

/// Table des problèmes détectés lors de l'audit.
fn audit_table(ui: &mut Ui, audit: &Audit) {
    use egui_extras::{Column, TableBuilder};

    let row_height = ui.spacing().interact_size.y;
    TableBuilder::new(ui)
        .id_salt("audit_table")
        .striped(true)
        .resizable(true)
        .auto_shrink([false, false])
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::auto().at_least(80.0))
        .column(Column::auto().at_least(70.0))
        .column(Column::initial(150.0).at_least(60.0).clip(true))
        .column(Column::initial(150.0).at_least(60.0).clip(true))
        .column(Column::remainder().clip(true))
        .header(row_height, |mut header| {
            for title in ["Problem", "Category", "Entry", "Exit", "File"] {
                header.col(|ui| {
                    ui.strong(title);
                });
            }
        })
        .body(|body| {
            body.rows(row_height, audit.problems.len(), |mut row| {
                let problem = &audit.problems[row.index()];
                row.col(|ui| {
                    ui.label(problem.label());
                });
                row.col(|ui| {
                    ui.label(problem.category().to_string());
                });
                row.col(|ui| {
                    ui.label(problem.entry());
                });
                row.col(|ui| {
                    ui.label(problem.exit());
                });
                row.col(|ui| {
                    if let Some(path) = problem.path() {
                        ui.label(path.display().to_string());
                    }
                });
            });
        });
}

/// Écran « Update matrix ».
#[derive(Default)]
pub struct UpdateMatrix {
    price_catalogs: Arc<PriceCatalogs>,
    name_normalizer_service: Arc<NameNormalizerService>,
    country: String,
    source: String,
    audit: Audit,
    result: String,
    error: Option<String>,
}

impl UpdateMatrix {
    pub(crate) fn new(
        price_catalogs: Arc<PriceCatalogs>,
        name_normalizer_service: Arc<NameNormalizerService>,
    ) -> Self {
        Self {
            price_catalogs,
            name_normalizer_service,
            country: "france".to_string(),
            ..Default::default()
        }
    }

    fn update_matrix(&mut self) -> Result<(), UpdateMatrixError> {
        let mut tolls: Tolls = serde_json::from_str(&self.source)?;
        tolls.remove_price_matrices();
        let price_catalog = self
            .price_catalogs
            .catalogs
            .get(&self.country)
            .ok_or(UpdateMatrixError::UnsupportedCountry(self.country.clone()))?;

        let mut audit = Audit::default();
        for toll in &mut tolls.tolls {
            toll.fix_sections();
            if toll.has_entry_exit_rule() {
                self.build_matrix(toll, &mut audit, price_catalog, Category::Motorcycle);
                self.build_matrix(toll, &mut audit, price_catalog, Category::Car);
            }
        }
        self.result = serde_json::to_string(&tolls)?;
        self.audit = audit;
        Ok(())
    }

    fn build_matrix(
        &self,
        toll: &mut Toll,
        audit: &mut Audit,
        price_grid: &PriceCatalog,
        category: Category,
    ) {
        let mut full_prices = vec![Vec::new(); toll.sections.len()];
        for i1 in 0..toll.sections.len() {
            let entry = &toll.sections[i1];
            let mut prices = vec![0.0f32; toll.sections.len()];
            for i in 0..toll.sections.len() {
                let exit = &toll.sections[i];
                let entry_section_id = &entry.section_id;
                let exit_section_id = &exit.section_id;
                let normalized_entry = self.name_normalizer_service.normalize(entry_section_id);
                let normalized_exit = self.name_normalizer_service.normalize(exit_section_id);
                if normalized_entry == normalized_exit {
                    prices[i] = 0.0;
                } else {
                    let price_result = price_grid.get_price(normalized_entry, normalized_exit);
                    prices[i] = price_result.get_price(category, audit);
                }
            }
            full_prices[i1] = prices;
        }
        let matrix = EntryExitMatrix::new(
            category.to_string(),
            full_prices,
            "",
            category.get_vehicles(),
        );

        match &mut toll.entry_exit_matrix {
            Some(entry_exit_matrix) => entry_exit_matrix.push(matrix),
            None => toll.entry_exit_matrix = Some(vec![matrix]),
        }
    }
}

impl Widget for &mut UpdateMatrix {
    fn ui(self, ui: &mut Ui) -> Response {
        egui::Panel::left("left_panel")
            .resizable(true)
            .default_size(ui.available_width() / 2.0)
            .show(ui, |ui| {
                let half = ui.available_height() / 2.0;
                egui::Panel::top("top_left_panel")
                    .resizable(true)
                    .default_size(half)
                    .show(ui, |ui| {
                        text_area(ui, "top_left", &mut self.source);
                    });
                egui::Panel::top("go_panel")
                    .resizable(false)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if ui.button("Go").clicked() {
                                if let Err(e) = self.update_matrix() {
                                    self.error = Some(e.to_string());
                                }
                            }
                        });
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    audit_table(ui, &self.audit);
                });
            });

        let response = egui::CentralPanel::default()
            .show(ui, |ui| {
                text_area(ui, "right", &mut self.result);
            })
            .response;

        if let Some(message) = &self.error {
            let mut close = false;
            egui::Window::new("Erreur")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(message);
                    ui.add_space(8.0);
                    if ui.button("OK").clicked() {
                        close = true;
                    }
                });
            if close {
                self.error = None;
            }
        }
        response
    }
}

#[derive(Debug, Error)]
pub(crate) enum UpdateMatrixError {
    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),
    #[error("Unsupported country {0}")]
    UnsupportedCountry(String),
}
