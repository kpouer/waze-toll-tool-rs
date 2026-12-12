use crate::price_catalogs::category::Category;
use log::info;

#[derive(Default)]
pub(crate) struct Audit {
    pub(crate) buffer: String,
    fail_cars: usize,
    fail_motorcycles: usize,
    obsolete_prices: usize,
}

impl Audit {
    pub(crate) fn new_line(&mut self) {
        self.buffer.push('\n');
    }

    pub(crate) fn append(&mut self, text: &str) {
        self.buffer.push_str(text);
        info!("{text}");
        self.new_line();
    }

    pub(crate) fn increment_obsolete_price(&mut self) {
        self.obsolete_prices += 1;
    }

    pub(crate) fn increment(&mut self, category: Category) {
        match category {
            Category::Car => self.fail_cars += 1,
            Category::Motorcycle => self.fail_motorcycles += 1,
        }
    }
}
