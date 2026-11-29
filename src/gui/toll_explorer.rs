use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::price_item::PriceItem;
use crate::price_catalogs::PriceCatalogs;
use egui::{Response, Ui, Widget};
use std::sync::Arc;

pub(crate) struct TollExplorer {
    country: String,
    entry: String,
    exit: String,
    result: String,
    price_catalogs: Arc<PriceCatalogs>,
    name_normalizer_service: Arc<NameNormalizerService>,
}

impl TollExplorer {
    pub(crate) const fn new(
        price_catalogs: Arc<PriceCatalogs>,
        name_normalizer_service: Arc<NameNormalizerService>,
    ) -> Self {
        Self {
            country: String::new(),
            entry: String::new(),
            exit: String::new(),
            result: String::new(),
            price_catalogs,
            name_normalizer_service,
        }
    }

    pub(crate) fn get_prices(&self) -> String {
        let Some(price_catalog) = self.price_catalogs.catalogs.get(&self.country) else {
            return format!("Unsupported country {}", self.country);
        };

        let price_items = price_catalog.prices.values();
        self.dump_price_items(price_items)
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
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label("Entry : ");
                ui.text_edit_singleline(&mut self.entry);
                ui.label("Exit : ");
                ui.text_edit_singleline(&mut self.exit);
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
