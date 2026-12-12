use crate::audit::Audit;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::price_item::PriceItem;
use chrono::{Datelike, Local};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct PriceResult {
    pub(crate) entry: String,
    pub(crate) exit: String,
    pub(crate) price_item_forward: Option<Arc<PriceItem>>,
    pub(crate) price_item_backward: Option<Arc<PriceItem>>,
}

impl PriceResult {
    pub fn new(
        entry: String,
        exit: String,
        price_item_forward: Arc<PriceItem>,
        price_item_backward: Arc<PriceItem>,
    ) -> PriceResult {
        PriceResult {
            entry,
            exit,
            price_item_forward: Some(price_item_forward),
            price_item_backward: Some(price_item_backward),
        }
    }

    pub(crate) fn get_price(&self, category: Category, audit: &mut Audit) -> f32 {
        let current_year = Local::now().year() as u16;
        let forward = self
            .price_item_forward
            .as_ref()
            .and_then(|item| item.get_category_price(category).as_ref());
        let backward = self
            .price_item_backward
            .as_ref()
            .and_then(|item| item.get_category_price(category).as_ref());

        match (forward, backward) {
            (Some(f), Some(b)) if b.year > f.year || (b.year == f.year && b.price > f.price) => {
                audit.append(&format!(
                    "Backward price is more up to date {} {}\t{}",
                    category, self.entry, self.exit
                ));
                b.price
            }
            (Some(f), _) => {
                if current_year != f.year {
                    audit.append(&format!(
                        "Price is obsolete {} {}\t{}, from file {:?}",
                        category, self.entry, self.exit, f.path
                    ));
                    audit.increment_obsolete_price();
                }
                f.price
            }
            (None, Some(b)) => {
                if current_year != b.year {
                    audit.append(&format!(
                        "Backward price is obsolete {} {}\t{}, from file {:?}",
                        category, self.entry, self.exit, b.path
                    ));
                    audit.increment_obsolete_price();
                }
                b.price
            }
            (None, None) => {
                audit.increment(category);
                audit.append(&format!(
                    "Unknown price for {} {}\t{}",
                    category, self.entry, self.exit
                ));
                0.0
            }
        }
    }
}
