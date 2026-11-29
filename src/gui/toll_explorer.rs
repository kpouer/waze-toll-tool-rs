use crate::gui::autocomplete::autocomplete;
use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::price_item::PriceItem;
use crate::price_catalogs::PriceCatalogs;
use egui::{ComboBox, Response, Ui, Widget};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(crate) struct TollExplorer {
    country: String,
    entry: String,
    exit: String,
    result: String,
    /// Possible entries for the current country.
    entry_candidates: Vec<String>,
    /// Possible exits for the current country and entry.
    exit_candidates: Vec<String>,
    /// (country, entry) used to compute the candidates, to know when to refresh them.
    candidates_key: Option<(String, String)>,
    price_catalogs: Arc<PriceCatalogs>,
    name_normalizer_service: Arc<NameNormalizerService>,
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
            result: String::new(),
            entry_candidates: Vec::new(),
            exit_candidates: Vec::new(),
            candidates_key: None,
            price_catalogs,
            name_normalizer_service,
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

    pub(crate) fn get_prices(&self) -> String {
        let Some(price_catalog) = self.price_catalogs.catalogs.get(&self.country) else {
            return format!("Unsupported country {}", self.country);
        };

        let entry = self.name_normalizer_service.normalize(self.entry.trim());
        let exit = self.name_normalizer_service.normalize(self.exit.trim());
        let mut price_items: Vec<&PriceItem> = price_catalog
            .prices
            .values()
            .filter(|item| entry.is_empty() || item.entry == entry)
            .filter(|item| exit.is_empty() || item.exit == exit)
            .collect();
        price_items.sort_by(|a, b| (&a.entry, &a.exit).cmp(&(&b.entry, &b.exit)));
        self.dump_price_items(price_items.into_iter())
    }

    fn dump_price_items<'a>(&self, price_items: impl Iterator<Item = &'a PriceItem>) -> String {
        let mut builder = String::with_capacity(2000000);
        for price_item in price_items {
            builder.push_str(&format!(
                "{}\t{}\tCar : {} ({}) {:?}\tMoto : {} ({}) {:?}\n",
                self.name_normalizer_service.print_key(&price_item.entry),
                self.name_normalizer_service.print_key(&price_item.exit),
                price_item.get_car_price(),
                price_item.get_car_year(),
                price_item.get_car_path(),
                price_item.get_motorcycle_price(),
                price_item.get_motorcycle_year(),
                price_item.get_motorcycle_path(),
            ));
        }
        builder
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
                autocomplete(ui, "explore_entry", &mut self.entry, &self.entry_candidates);
                ui.label("Exit : ");
                autocomplete(ui, "explore_exit", &mut self.exit, &self.exit_candidates);
                if ui.button("Search").clicked() {
                    self.result = self.get_prices();
                }
            });
            ui.label("Search results");
            ui.text_edit_multiline(&mut self.result);
        });
        ui.label("Hello world")
    }
}
