use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct CategoryPrice {
    pub(crate) path: PathBuf,
    pub(crate) price: f32,
    pub(crate) year: u16,
}

impl CategoryPrice {
    pub(crate) const fn new(path: PathBuf, price: f32, year: u16) -> Self {
        Self {
            path,
            price,
            year,
        }
    }

    pub(crate) fn merge(&mut self, category_price: Option<Self>) {
        let Some(category_price) = category_price else {
            return;
        };
        if self.year < category_price.year
            || (self.price < category_price.price && self.year <= category_price.year)
        {
            self.price = category_price.price;
            self.year = category_price.year;
            self.path = category_price.path;
        }
    }
}