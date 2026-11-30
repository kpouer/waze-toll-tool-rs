use crate::price_catalogs::category::Category;
use crate::price_catalogs::category_price::CategoryPrice;
use std::hash::Hash;

#[derive(Debug)]
pub(crate) struct PriceItem {
    pub(crate) entry: String,
    pub(crate) exit: String,
    pub(crate) car_price: Option<CategoryPrice>,
    pub(crate) motorcycle_price: Option<CategoryPrice>,
}

impl PriceItem {
    pub(crate) const fn new(
        entry: String,
        exit: String,
        car_price: Option<CategoryPrice>,
        motorcycle_price: Option<CategoryPrice>,
    ) -> Self {
        Self {
            entry,
            exit,
            car_price,
            motorcycle_price,
        }
    }

    pub(crate) const fn new_for_category(
        entry: String,
        exit: String,
        category: Category,
        category_price: CategoryPrice,
    ) -> Self {
        match category {
            Category::Car => Self {
                entry,
                exit,
                car_price: Some(category_price),
                motorcycle_price: None,
            },
            Category::Motorcycle => Self {
                entry,
                exit,
                car_price: None,
                motorcycle_price: Some(category_price),
            },
        }
    }

    fn get_car_field<R>(&self, field_capture: fn(&CategoryPrice) -> R, def: R) -> R {
        self.car_price.as_ref().map(field_capture).unwrap_or(def)
    }

    fn get_motorcycle_field<R>(&self, field_capture: fn(&CategoryPrice) -> R, def: R) -> R {
        self.motorcycle_price
            .as_ref()
            .map(field_capture)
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

    pub(crate) fn get_category_price(&self, category: Category) -> &Option<CategoryPrice> {
        match category {
            Category::Car => &self.car_price,
            Category::Motorcycle => &self.motorcycle_price,
        }
    }

    pub(crate) fn merge(&mut self, price_item: PriceItem) {
        if let Some(car_price) = &mut self.car_price {
            car_price.merge(price_item.car_price);
        } else {
            self.car_price = price_item.car_price;
        }
        if let Some(motorcycle_price) = &mut self.motorcycle_price {
            motorcycle_price.merge(price_item.motorcycle_price);
        } else {
            self.motorcycle_price = price_item.motorcycle_price;
        }
    }
}

#[derive(Hash, Eq, PartialEq)]
pub(crate) struct PriceKey {
    pub(crate) entry: String,
    pub(crate) exit: String,
}

impl PriceKey {
    pub(crate) fn new(entry: &str, exit: &str) -> Self {
        Self {
            entry: entry.to_string(),
            exit: exit.to_string(),
        }
    }
}
