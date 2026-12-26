use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use crate::price_catalogs::category_price::CategoryPrice;
use crate::price_catalogs::price_item::PriceItem;
use egui::{
    ComboBox, Key, Modifiers, Popup, PopupCloseBehavior, Response, ScrollArea, SetOpenCommand,
    TextEdit, Ui, Widget,
};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Column used to sort the explorer table.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Entry,
    Exit,
    CarPrice,
    CarYear,
    MotorcyclePrice,
    MotorcycleYear,
}

impl SortColumn {
    /// Ascending comparison of two items on this column, ties broken by (entry, exit).
    fn compare(self, a: &PriceItem, b: &PriceItem) -> Ordering {
        let ordering = match self {
            SortColumn::Entry => a.entry.cmp(&b.entry),
            SortColumn::Exit => a.exit.cmp(&b.exit),
            SortColumn::CarPrice => a.get_car_price().total_cmp(&b.get_car_price()),
            SortColumn::CarYear => a.get_car_year().cmp(&b.get_car_year()),
            SortColumn::MotorcyclePrice => a
                .get_motorcycle_price()
                .total_cmp(&b.get_motorcycle_price()),
            SortColumn::MotorcycleYear => a.get_motorcycle_year().cmp(&b.get_motorcycle_year()),
        };
        ordering.then_with(|| (&a.entry, &a.exit).cmp(&(&b.entry, &b.exit)))
    }
}

pub(crate) struct TollExplorer {
    country: String,
    entry: String,
    exit: String,
    /// Possible entries for the current country.
    entry_candidates: Vec<String>,
    /// Possible exits for the current country and entry.
    exit_candidates: Vec<String>,
    /// (country, entry) used to compute the candidates, to know when to refresh them.
    candidates_key: Option<(String, String)>,
    price_catalogs: Arc<PriceCatalogs>,
    name_normalizer_service: Arc<NameNormalizerService>,
    sort_column: SortColumn,
    /// Descending order: the items are kept sorted ascending and displayed reversed.
    reversed: bool,
    scroll_to_row: Option<usize>,
    price_items: Vec<Arc<PriceItem>>,
}

impl TollExplorer {
    pub(crate) fn new(
        price_catalogs: Arc<PriceCatalogs>,
        name_normalizer_service: Arc<NameNormalizerService>,
    ) -> Self {
        let country = price_catalogs
            .catalogs
            .keys()
            .min()
            .cloned()
            .unwrap_or_default();
        let mut explorer = Self {
            country,
            entry: String::new(),
            exit: String::new(),
            entry_candidates: Vec::new(),
            exit_candidates: Vec::new(),
            candidates_key: None,
            price_catalogs,
            name_normalizer_service,
            sort_column: SortColumn::Entry,
            reversed: false,
            scroll_to_row: None,
            price_items: Vec::new(),
        };
        explorer.search();
        explorer
    }

    /// Replaces the prices, keeping the filters and the sort order.
    pub(crate) fn set_price_catalogs(&mut self, price_catalogs: Arc<PriceCatalogs>) {
        self.price_catalogs = price_catalogs;
        if !self.price_catalogs.catalogs.contains_key(&self.country)
            && let Some(country) = self.price_catalogs.catalogs.keys().min()
        {
            self.country = country.clone();
        }
        self.candidates_key = None;
        self.search();
    }

    /// Recompute the entry/exit candidates if the country or the entry changed.
    fn refresh_candidates(&mut self) {
        let key = (self.country.clone(), self.entry.clone());
        if self.candidates_key.as_ref() == Some(&key) {
            return;
        }
        let country_changed = self
            .candidates_key
            .as_ref()
            .is_none_or(|(country, _)| *country != self.country);
        self.candidates_key = Some(key);

        let Some(price_catalog) = self.price_catalogs.catalogs.get(&self.country) else {
            self.entry_candidates.clear();
            self.exit_candidates.clear();
            return;
        };

        if country_changed {
            self.entry_candidates = price_catalog
                .prices
                .values()
                .map(|item| item.entry.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
        }

        // Only propose the exits reachable from the entry when it is a known one.
        let entry = self.name_normalizer_service.normalize(&self.entry);
        let known_entry = self.entry_candidates.binary_search(&entry).is_ok();
        self.exit_candidates = price_catalog
            .prices
            .values()
            .filter(|item| !known_entry || item.entry == entry)
            .map(|item| item.exit.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
    }

    pub(crate) fn get_prices(&self) -> Result<Vec<Arc<PriceItem>>, String> {
        let Some(price_catalog) = self.price_catalogs.catalogs.get(&self.country) else {
            return Err(format!("Unsupported country {}", self.country));
        };

        let entry = self.name_normalizer_service.normalize(self.entry.trim());
        let exit = self.name_normalizer_service.normalize(self.exit.trim());
        let mut price_items: Vec<Arc<PriceItem>> = price_catalog
            .prices
            .values()
            .filter(|item| entry.is_empty() || item.entry == entry)
            .filter(|item| exit.is_empty() || item.exit == exit)
            .cloned()
            .collect();
        price_items.sort_by(|a, b| self.sort_column.compare(a, b));
        Ok(price_items)
    }

    /// Arrow showing the sort direction if `column` is the sorted one.
    fn sort_indicator(&self, column: SortColumn) -> &'static str {
        match (self.sort_column == column, self.reversed) {
            (false, _) => "↕",
            (true, false) => "⬆",
            (true, true) => "⬇",
        }
    }

    /// Sort on `column`, or toggle the direction if it is already the sorted one.
    fn toggle_sort(&mut self, column: SortColumn) {
        if self.sort_column == column {
            self.reversed = !self.reversed;
        } else {
            self.sort_column = column;
            self.reversed = false;
            self.price_items.sort_by(|a, b| column.compare(a, b));
        }
    }

    // fn dump_price_items<'a>(&self, price_items: impl Iterator<Item = &'a PriceItem>) -> String {
    //     let mut builder = String::with_capacity(2000000);
    //     for price_item in price_items {
    //         builder.push_str(&format!(
    //             "{}\t{}\tCar : {} ({}) {:?}\tMoto : {} ({}) {:?}\n",
    //             self.name_normalizer_service.print_key(&price_item.entry),
    //             self.name_normalizer_service.print_key(&price_item.exit),
    //             price_item.get_car_price(),
    //             price_item.get_car_year(),
    //             price_item.get_car_path(),
    //             price_item.get_motorcycle_price(),
    //             price_item.get_motorcycle_year(),
    //             price_item.get_motorcycle_path(),
    //         ));
    //     }
    //     builder
    // }

    fn table_ui(&mut self, ui: &mut egui::Ui) {
        use egui_extras::{Column, TableBuilder};

        let text_height = egui::TextStyle::Body
            .resolve(ui.style())
            .size
            .max(ui.spacing().interact_size.y);

        let header_height = ui.spacing().interact_size.y + 4.0;
        let available_height = ui.available_height();
        let mut table = TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            // Entry / Exit: fixed initial width, their header hosts the autocomplete field.
            .column(Column::initial(250.0).at_least(120.0))
            .column(Column::initial(250.0).at_least(120.0))
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .min_scrolled_height(0.0)
            .max_scroll_height(available_height);

        if let Some(row_index) = self.scroll_to_row.take() {
            table = table.scroll_to_row(row_index, None);
        }

        let mut filter_changed = false;
        let mut clicked_sort: Option<SortColumn> = None;
        table
            .header(header_height, |mut header| {
                header.col(|ui| {
                    if ui
                        .small_button(self.sort_indicator(SortColumn::Entry))
                        .clicked()
                    {
                        clicked_sort = Some(SortColumn::Entry);
                    }
                    filter_changed |= autocomplete(
                        ui,
                        "explore_entry",
                        &mut self.entry,
                        "Entry",
                        &self.entry_candidates,
                    )
                    .changed();
                });
                header.col(|ui| {
                    if ui
                        .small_button(self.sort_indicator(SortColumn::Exit))
                        .clicked()
                    {
                        clicked_sort = Some(SortColumn::Exit);
                    }
                    filter_changed |= autocomplete(
                        ui,
                        "explore_exit",
                        &mut self.exit,
                        "Exit",
                        &self.exit_candidates,
                    )
                    .changed();
                });
                for (column, title) in [
                    (SortColumn::CarPrice, "Car price"),
                    (SortColumn::CarYear, "Car year"),
                    (SortColumn::MotorcyclePrice, "Motorcycle price"),
                    (SortColumn::MotorcycleYear, "Motorcycle year"),
                ] {
                    header.col(|ui| {
                        let text = format!("{title} {}", self.sort_indicator(column));
                        let label = egui::Label::new(egui::RichText::new(text).strong())
                            .sense(egui::Sense::click());
                        if ui
                            .add(label)
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            clicked_sort = Some(column);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(text_height, self.price_items.len(), |mut row| {
                    let row_index = if self.reversed {
                        self.price_items.len() - 1 - row.index()
                    } else {
                        row.index()
                    };
                    let price_item = &self.price_items[row_index];
                    row.col(|ui| {
                        ui.label(&price_item.entry);
                    });
                    row.col(|ui| {
                        ui.label(&price_item.exit);
                    });
                    row.col(|ui| {
                        if let Some(price) = &price_item.car_price {
                            Self::show_price(ui, price);
                        }
                    });
                    row.col(|ui| {
                        ui.label(price_item.get_car_year().to_string());
                    });
                    row.col(|ui| {
                        if let Some(price) = &price_item.motorcycle_price {
                            Self::show_price(ui, price);
                        }
                    });
                    row.col(|ui| {
                        ui.label(price_item.get_motorcycle_year().to_string());
                    });
                });
            });

        if let Some(column) = clicked_sort {
            self.toggle_sort(column);
        }
        if filter_changed {
            self.search();
        }
    }

    fn show_price(ui: &mut Ui, price: &CategoryPrice) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let response = ui.label(format!("{}€", price.price));
            response.on_hover_text(price.path.to_string_lossy());
        });
    }

    fn search(&mut self) {
        self.price_items = self.get_prices().ok().unwrap_or_default();
    }
}

impl Widget for &mut TollExplorer {
    fn ui(self, ui: &mut Ui) -> Response {
        self.refresh_candidates();
        let response = ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label("Country : ");
                let mut countries: Vec<&String> = self.price_catalogs.catalogs.keys().collect();
                countries.sort();
                let previous_country = self.country.clone();
                ComboBox::from_id_salt("explore_country")
                    .selected_text(self.country.as_str())
                    .show_ui(ui, |ui| {
                        for country in countries {
                            ui.selectable_value(&mut self.country, country.clone(), country);
                        }
                    });
                if self.country != previous_country {
                    self.refresh_candidates();
                    self.search();
                }
            });
            ui.label("Search results");
            self.table_ui(ui);
        });
        response.response
    }
}

/// Maximum number of suggestions rendered in the popup.
const MAX_SUGGESTIONS: usize = 200;

/// Single line text field with a suggestion popup.
///
/// The popup lists the `candidates` containing the typed text (case-insensitive).
/// A suggestion can be picked with the mouse, or with the Up/Down arrows and Enter.
/// The field fills the available width and shows `hint` while empty.
pub(crate) fn autocomplete(
    ui: &mut Ui,
    id_salt: &str,
    text: &mut String,
    hint: &str,
    candidates: &[String],
) -> Response {
    let edit_id = ui.make_persistent_id(id_salt);
    let popup_id = edit_id.with("popup");
    let selected_id = edit_id.with("selected");

    let query = text.to_uppercase();
    let matches: Vec<&String> = candidates
        .iter()
        .filter(|candidate| candidate.to_uppercase().contains(&query))
        .take(MAX_SUGGESTIONS)
        .collect();

    let mut selected: Option<usize> = ui.data(|d| d.get_temp(selected_id)).flatten();
    let popup_open = Popup::is_id_open(ui.ctx(), popup_id);

    // Keyboard navigation, consumed before the TextEdit sees the keys.
    if popup_open && ui.memory(|m| m.has_focus(edit_id)) && !matches.is_empty() {
        let (down, up) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
            )
        });
        if down {
            selected = Some(selected.map_or(0, |s| (s + 1).min(matches.len() - 1)));
        }
        if up {
            selected = selected.and_then(|s| s.checked_sub(1));
        }
    }
    if selected.is_some_and(|s| s >= matches.len()) {
        selected = None;
    }

    let mut response = ui.add(
        TextEdit::singleline(text)
            .id(edit_id)
            .hint_text(hint)
            .desired_width(ui.available_width()),
    );

    if response.changed() {
        selected = None;
    }

    let mut picked: Option<String> = None;
    if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        picked = selected.and_then(|s| matches.get(s)).map(|s| (*s).clone());
    }

    let popup_hovered = ui
        .ctx()
        .read_response(popup_id)
        .is_some_and(|r| r.contains_pointer());
    let command = if picked.is_some() {
        Some(false)
    } else if response.gained_focus() || response.changed() || response.clicked() {
        Some(true)
    } else if !response.has_focus() && !popup_hovered {
        Some(false)
    } else {
        None
    };

    if picked.is_none() && !matches.is_empty() {
        Popup::from_response(&response)
            .id(popup_id)
            .open_memory(command.map(SetOpenCommand::Bool))
            .close_behavior(PopupCloseBehavior::IgnoreClicks)
            .width(response.rect.width())
            .show(|ui| {
                ScrollArea::vertical().max_height(250.0).show(ui, |ui| {
                    for (index, candidate) in matches.iter().enumerate() {
                        let is_selected = selected == Some(index);
                        let item = ui.selectable_label(is_selected, candidate.as_str());
                        if is_selected {
                            item.scroll_to_me(None);
                        }
                        if item.clicked() {
                            picked = Some((*candidate).clone());
                        }
                    }
                });
            });
    } else {
        Popup::close_id(ui.ctx(), popup_id);
    }

    if let Some(value) = picked {
        *text = value;
        selected = None;
        Popup::close_id(ui.ctx(), popup_id);
        response.mark_changed();
    }

    ui.data_mut(|d| d.insert_temp::<Option<usize>>(selected_id, selected));
    response
}
