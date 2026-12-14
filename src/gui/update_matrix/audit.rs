use crate::audit::{Audit, AuditProblem};
use egui::Ui;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AuditColumn {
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
pub struct AuditSort {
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

    pub(crate) fn rebuild(&mut self, audit: &Audit) {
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

/// Label non sélectionnable : il laisse passer les clics à la ligne et garde le curseur par défaut.
fn plain_label(text: impl Into<egui::WidgetText>) -> egui::Label {
    egui::Label::new(text).selectable(false)
}

/// Table triable des problèmes détectés lors de l'audit.
/// Retourne le problème sur lequel l'utilisateur a cliqué (pour l'afficher sur la carte).
pub fn audit_table<'a>(
    ui: &mut Ui,
    audit: &'a Audit,
    sort: &mut AuditSort,
) -> Option<&'a AuditProblem> {
    use egui_extras::{Column, TableBuilder};

    if sort.order.len() != audit.problems.len() {
        sort.rebuild(audit);
    }
    let row_height = ui.spacing().interact_size.y;
    let mut clicked = None;
    let mut selected = None;
    TableBuilder::new(ui)
        .id_salt("audit_table")
        .striped(true)
        .sense(egui::Sense::click())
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
                    ui.add(plain_label(problem.label()));
                });
                row.col(|ui| {
                    ui.add(plain_label(problem.category().to_string()));
                });
                row.col(|ui| {
                    ui.add(plain_label(problem.entry()));
                });
                row.col(|ui| {
                    ui.add(plain_label(problem.exit()));
                });
                row.col(|ui| {
                    if let Some(path) = problem.path() {
                        ui.add(plain_label(path.display().to_string()));
                    }
                });
                if row.response().clicked() {
                    selected = Some(problem);
                }
            });
        });
    if let Some(column) = clicked {
        sort.toggle(column);
        sort.rebuild(audit);
    }
    selected
}
