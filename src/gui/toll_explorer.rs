use crate::gui::autocomplete::autocomplete;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::PriceCatalogs;
use crate::price_catalogs::price_item::PriceItem;
use egui::{ComboBox, Response, Ui, Widget};
use std::collections::BTreeSet;
use std::sync::Arc;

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
    reversed: bool,
    scroll_to_row_slider: usize,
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
        Self {
            country,
            entry: String::new(),
            exit: String::new(),
            entry_candidates: Vec::new(),
            exit_candidates: Vec::new(),
            candidates_key: None,
            price_catalogs,
            name_normalizer_service,
            reversed: false,
            scroll_to_row_slider: 0,
            scroll_to_row: None,
            price_items: Vec::new(),
        }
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
        price_items.sort_by(|a, b| (&a.entry, &a.exit).cmp(&(&b.entry, &b.exit)));
        Ok(price_items)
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

        let available_height = ui.available_height();
        let mut table = TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .column(Column::auto())
            .min_scrolled_height(0.0)
            .max_scroll_height(available_height);

        if let Some(row_index) = self.scroll_to_row.take() {
            table = table.scroll_to_row(row_index, None);
        }

        table
            .header(20.0, |mut header| {
                header.col(|ui| {
                    ui.strong("Entry");
                });
                header.col(|ui| {
                    ui.strong("Exit");
                });
                header.col(|ui| {
                    ui.strong("Car price");
                });
                header.col(|ui| {
                    ui.strong("Car year");
                });
                header.col(|ui| {
                    ui.strong("Car path");
                });
                header.col(|ui| {
                    ui.strong("Motorcycle price");
                });
                header.col(|ui| {
                    ui.strong("Motorcycle year");
                });
                header.col(|ui| {
                    ui.strong("Motorcycle path");
                });
            })
            .body(|mut body| {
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
                        ui.label(price_item.get_car_price().to_string());
                    });
                    row.col(|ui| {
                        ui.label(price_item.get_car_year().to_string());
                    });
                    row.col(|ui| {
                        ui.label(
                            price_item
                                .get_car_path()
                                .map(|p| p.to_string_lossy())
                                .unwrap_or_default(),
                        );
                    });
                    row.col(|ui| {
                        ui.label(price_item.get_motorcycle_price().to_string());
                    });
                    row.col(|ui| {
                        ui.label(price_item.get_motorcycle_year().to_string());
                    });
                    row.col(|ui| {
                        ui.label(
                            price_item
                                .get_motorcycle_path()
                                .map(|p| p.to_string_lossy())
                                .unwrap_or_default(),
                        );
                    });
                });
            });
    }
}

impl Widget for &mut TollExplorer {
    fn ui(self, ui: &mut Ui) -> Response {
        self.refresh_candidates();
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label("Country : ");
                let mut countries: Vec<&String> = self.price_catalogs.catalogs.keys().collect();
                countries.sort();
                ComboBox::from_id_salt("explore_country")
                    .selected_text(self.country.as_str())
                    .show_ui(ui, |ui| {
                        for country in countries {
                            ui.selectable_value(&mut self.country, country.clone(), country);
                        }
                    });
                ui.label("Entry : ");
                if autocomplete(ui, "explore_entry", &mut self.entry, &self.entry_candidates).changed() {
                    self.search();
                }
                ui.label("Exit : ");
                if autocomplete(ui, "explore_exit", &mut self.exit, &self.exit_candidates).changed() {
                    self.search();
                }
            });
            ui.label("Search results");
            self.table_ui(ui);
        });
        ui.label("Hello world")
    }
}

impl TollExplorer {
    fn search(&mut self) {
        self.price_items = self.get_prices().ok().unwrap_or_default();
    }
}