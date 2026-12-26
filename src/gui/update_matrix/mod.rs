use crate::audit::Audit;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::price_catalog::PriceCatalog;
use audit::AuditSort;
use egui::{Button, Response, Ui};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use thiserror::Error;
use waze_toll_model::{EntryExitMatrix, Toll, Tolls};

mod audit;

/// Zone de texte multi-lignes qui remplit tout l'espace disponible.
///
/// Retourne `true` si le texte a été modifié pendant cette frame.
fn text_area(ui: &mut Ui, id: &str, text: &mut String) -> bool {
    let mut changed = false;
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let response = ui.add_sized(
                ui.available_size(),
                egui::TextEdit::multiline(text).id_salt(id),
            );
            changed = response.changed();
        });
    changed
}

/// Écran « Update matrix ».
#[derive(Default)]
pub struct UpdateMatrix {
    price_catalogs: Arc<PriceCatalogs>,
    name_normalizer_service: Arc<NameNormalizerService>,
    country: String,
    source: String,
    audit: Audit,
    audit_sort: AuditSort,
    result: String,
    error: Option<String>,
    /// Entry/exit (normalized names) of the audit row to show on the map.
    show_on_map: Option<(String, String)>,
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

    /// Replaces the prices used by the next "Go". The input, result and audit are kept.
    pub(crate) fn set_price_catalogs(&mut self, price_catalogs: Arc<PriceCatalogs>) {
        self.price_catalogs = price_catalogs;
    }

    /// Takes the pending request to show an audit problem on the map.
    pub(crate) fn take_show_on_map(&mut self) -> Option<(String, String)> {
        self.show_on_map.take()
    }

    /// Ids of the sections whose normalized name is `entry` or `exit`.
    pub(crate) fn matching_sections(
        &self,
        tolls: &Tolls,
        entry: &str,
        exit: &str,
    ) -> HashSet<String> {
        tolls
            .tolls
            .iter()
            .flat_map(|toll| &toll.sections)
            .filter(|s| {
                let name = self.name_normalizer_service.normalize(&s.section_id);
                name == entry || name == exit
            })
            .map(|s| s.section_id.clone())
            .collect()
    }

    fn update_matrix(&mut self, tolls: &mut Tolls) -> Result<(), UpdateMatrixError> {
        // Validate everything that can fail before touching `tolls`.
        let price_catalog = self
            .price_catalogs
            .catalogs
            .get(&self.country)
            .ok_or(UpdateMatrixError::UnsupportedCountry(self.country.clone()))?;
        let mut audit = Audit::default();
        for toll in &mut tolls.tolls {
            toll.fix_sections();
            // the other matrices can't be rebuilt, they are kept as they were read
            if toll.has_entry_exit_rule() {
                toll.remove_price_matrices();
                self.build_matrix(toll, &mut audit, price_catalog, Category::Motorcycle);
                self.build_matrix(toll, &mut audit, price_catalog, Category::Car);
            }
        }
        self.result = serde_json::to_string_pretty(&tolls)?;
        self.audit = audit;
        self.audit_sort.rebuild(&self.audit);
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

    pub(crate) fn ui(
        &mut self,
        ui: &mut Ui,
        json_tx: &Sender<String>,
        tolls: Option<&mut Tolls>,
        parse_error: Option<&str>,
    ) -> Response {
        egui::Panel::left("left_panel")
            .resizable(true)
            .default_size(ui.available_width() / 2.0)
            .show(ui, |ui| {
                let half = ui.available_height() / 2.0;
                egui::Panel::top("top_left_panel")
                    .resizable(true)
                    .default_size(half)
                    .show(ui, |ui| {
                        let pasted = ui
                            .input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
                        if text_area(ui, "top_left", &mut self.source) {
                            if pasted
                                && let Ok(pretty) =
                                    serde_json::from_str::<serde_json::Value>(&self.source)
                                        .and_then(|value| serde_json::to_string_pretty(&value))
                            {
                                self.source = pretty;
                            }
                            if json_tx.send(self.source.clone()).is_err() {
                                self.error = Some("JSON parser thread stopped".to_string());
                            }
                        }
                    });
                egui::Panel::top("go_panel")
                    .resizable(false)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if ui.add_enabled(tolls.is_some(), Button::new("Go")).clicked()
                                && let Some(tolls) = tolls
                                && let Err(e) = self.update_matrix(tolls)
                            {
                                self.error = Some(e.to_string());
                            }
                            if let Some(message) = parse_error {
                                ui.colored_label(
                                    ui.visuals().error_fg_color,
                                    format!("Invalid JSON: {message}"),
                                );
                            }
                        });
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    if let Some(problem) = audit::audit_table(ui, &self.audit, &mut self.audit_sort)
                    {
                        self.show_on_map =
                            Some((problem.entry().to_string(), problem.exit().to_string()));
                    }
                });
            });

        let response = egui::CentralPanel::default()
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    if ui
                        .add_enabled(
                            self.error.is_none() && !self.result.is_empty(),
                            Button::new("Copy"),
                        )
                        .clicked()
                    {
                        ui.ctx().copy_text(self.result.clone());
                    }
                    text_area(ui, "right", &mut self.result);
                })
            })
            .response;

        if let Some(message) = &self.error {
            let mut close = false;
            egui::Window::new("Error")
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn only_rebuilt_matrices_are_replaced() {
        let catalog = PriceCatalog {
            prices: HashMap::new(),
        };
        let price_catalogs = PriceCatalogs {
            catalogs: HashMap::from([("france".to_string(), catalog)]),
        };
        let mut update_matrix = UpdateMatrix::new(Arc::new(price_catalogs), Arc::default());
        let old = serde_json::json!([{ "old": true }]);
        let mut tolls: Tolls = serde_json::from_value(serde_json::json!({
            "tolls": [
                { "rules": [], "entry_exit_matrix": old, "sections": [] },
                { "rules": ["entry_exit_price"], "entry_exit_matrix": old, "sections": [] },
            ]
        }))
        .unwrap();
        let kept = tolls.tolls[0].entry_exit_matrix.clone();

        update_matrix.update_matrix(&mut tolls).unwrap();

        assert_eq!(tolls.tolls[0].entry_exit_matrix, kept);
        // motorcycle and car, without the old one
        let rebuilt = tolls.tolls[1].entry_exit_matrix.as_ref().unwrap();
        assert_eq!(rebuilt.len(), 2);
    }
}
