use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct PriceCatalogs {
    pub(crate) catalogs: HashMap<String, PriceCatalog>,
}

impl PriceCatalogs {}

pub(crate) struct PriceCatalog {
    pub(crate) prices: HashMap<PriceItem, PriceItem>,
}

pub(crate) struct PriceItem {
    pub(crate) entry: String,
    pub(crate) exit: String,
    car_price: Option<CategoryPrice>,
    motorcycle_price: Option<CategoryPrice>,
}

impl PriceItem {
    fn get_car_field<R>(&self, field_capture: fn(&CategoryPrice) -> R, def: R) -> R {
        self.car_price
            .as_ref()
            .map(|price| field_capture(price))
            .unwrap_or(def)
    }

    fn get_motorcycle_field<R>(&self, field_capture: fn(&CategoryPrice) -> R, def: R) -> R {
        self.motorcycle_price
            .as_ref()
            .map(|price| field_capture(price))
            .unwrap_or(def)
    }

    pub(crate) fn get_car_price(&self) -> f32 {
        self.get_car_field(|price| price.price, -1.0)
    }

    pub(crate) fn get_motorcycle_price(&self) -> f32 {
        self.get_motorcycle_field(|price| price.price, -1.0)
    }

    pub(crate) fn get_car_year(&self) -> u16 {
        self.get_car_field(|price| price.year, 0)
    }

    pub(crate) fn get_motorcycle_year(&self) -> u16 {
        self.get_motorcycle_field(|price| price.year, 0)
    }

    pub(crate) fn get_car_path(&self) -> &str {
        self.car_price
            .as_ref()
            .map(|price| price.path.as_str())
            .unwrap_or("")
    }

    pub(crate) fn get_motorcycle_path(&self) -> &str {
        self.motorcycle_price
            .as_ref()
            .map(|price| price.path.as_str())
            .unwrap_or("")
    }
}

struct CategoryPrice {
    price: f32,
    year: u16,
    path: String,
}

impl CategoryPrice {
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
