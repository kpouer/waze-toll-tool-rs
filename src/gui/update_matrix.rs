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

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuditColumn {
    Problem,
    Category,
    Entry,
    Exit,
    File,
}

impl AuditColumn {
    const ALL: [(Self, &'static str); 5] = [
        (Self::Problem, "Problem"),
        (Self::Category, "Category"),
        (Self::Entry, "Entry"),
        (Self::Exit, "Exit"),
        (Self::File, "File"),
    ];
}

/// État de tri de la table d'audit : `order` contient les indices des problèmes triés.
#[derive(Default)]
struct AuditSort {
    column: Option<(AuditColumn, bool)>,
    order: Vec<usize>,
}

impl AuditSort {
    fn toggle(&mut self, column: AuditColumn) {
        self.column = match self.column {
            Some((c, true)) if c == column => Some((column, false)),
            Some((c, false)) if c == column => None,
            _ => Some((column, true)),
        };
    }

    fn rebuild(&mut self, audit: &Audit) {
        self.order = (0..audit.problems.len()).collect();
        if let Some((column, ascending)) = self.column {
            let key = |i: &usize| {
                let p = &audit.problems[*i];
                match column {
                    AuditColumn::Problem => p.label().to_string(),
                    AuditColumn::Category => p.category().to_string(),
                    AuditColumn::Entry => p.entry().to_string(),
                    AuditColumn::Exit => p.exit().to_string(),
                    AuditColumn::File => p
                        .path()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                }
            };
            self.order.sort_by_cached_key(key);
            if !ascending {
                self.order.reverse();
            }
        }
    }

    fn indicator(&self, column: AuditColumn) -> &'static str {
        match self.column {
            Some((c, true)) if c == column => " ▲",
            Some((c, false)) if c == column => " ▼",
            _ => "",
        }
    }
}

/// Table triable des problèmes détectés lors de l'audit.
fn audit_table(ui: &mut Ui, audit: &Audit, sort: &mut AuditSort) {
    use egui_extras::{Column, TableBuilder};

    if sort.order.len() != audit.problems.len() {
        sort.rebuild(audit);
    }
    let row_height = ui.spacing().interact_size.y;
    let mut clicked = None;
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
            for (column, title) in AuditColumn::ALL {
                header.col(|ui| {
                    let text = format!("{title}{}", sort.indicator(column));
                    if ui.button(egui::RichText::new(text).strong()).clicked() {
                        clicked = Some(column);
                    }
                });
            }
        })
        .body(|body| {
            body.rows(row_height, sort.order.len(), |mut row| {
                let problem = &audit.problems[sort.order[row.index()]];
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
    if let Some(column) = clicked {
        sort.toggle(column);
        sort.rebuild(audit);
    }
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
                    audit_table(ui, &self.audit, &mut self.audit_sort);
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
