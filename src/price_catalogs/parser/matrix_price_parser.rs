use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::category_price::CategoryPrice;
use crate::price_catalogs::price_item::PriceItem;
use crate::price_catalogs::price_source::RawFile;
use log::{error, info, warn};

pub(crate) struct MatrixPriceParser<'a> {
    pub(crate) name_normalizer_service: &'a NameNormalizerService,
}

impl<'a> MatrixPriceParser<'a> {
    pub(crate) const fn new(name_normalizer_service: &'a NameNormalizerService) -> Self {
        Self {
            name_normalizer_service,
        }
    }

    pub(crate) fn get_price_grid(
        &self,
        file: &RawFile,
        category: Category,
    ) -> Option<Vec<PriceItem>> {
        let path = file.path.as_path();
        info!("Loading {path:?}");
        let lines = file.content.replace(',', ".");
        let file_name = file.file_name()?;
        let year = if file_name.starts_with("202") {
            file_name[..4].parse::<u16>().ok()?
        } else {
            2019
        };
        let mut price_items = Vec::new();
        let line_tokens = lines
            .lines()
            .map(|s| s.trim().split('\t').collect::<Vec<&str>>())
            .collect::<Vec<Vec<&str>>>();

        let Some(header_line_tokens) = line_tokens.first() else {
            warn!("No header line");
            return None;
        };

        for (row, line_token) in line_tokens.iter().enumerate().skip(1) {
            let entry = line_token[0];
            for column in 1..line_token.len() {
                let exit = header_line_tokens.get(column)?;
                let value = line_token
                    .get(column)?
                    .parse::<f32>()
                    .inspect_err(|_| {
                        error!(
                            "Unable to parse value in {path:?} row {row} {entry}->{exit} {line_token:?}",
                        )
                    })
                    .ok()?;

                let normalized_entry = self.name_normalizer_service.normalize(entry);
                let normalized_exit = self.name_normalizer_service.normalize(exit);
                // don't share in case of merge
                let category_price = CategoryPrice::new(path.to_owned(), value, year);
                price_items.push(PriceItem::new_for_category(
                    normalized_entry.clone(),
                    normalized_exit.clone(),
                    category,
                    category_price.clone(),
                ));
                price_items.push(PriceItem::new_for_category(
                    normalized_exit.clone(),
                    normalized_entry.clone(),
                    category,
                    category_price.clone(),
                ));
            }
        }

        Some(price_items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn parse(path: &str, content: &str, category: Category) -> Option<Vec<PriceItem>> {
        let service = NameNormalizerService::default();
        let file = RawFile {
            path: path.into(),
            content: content.to_string(),
        };
        MatrixPriceParser::new(&service).get_price_grid(&file, category)
    }

    fn pairs(items: &[PriceItem]) -> Vec<(&str, &str, f32)> {
        items
            .iter()
            .map(|i| (i.entry.as_str(), i.exit.as_str(), i.get_car_price()))
            .collect()
    }

    #[test]
    fn gives_both_directions_of_each_cell() {
        // row entries and column exits do not have to be the same stations
        let items = parse(
            "2025_a.tsv",
            "X\tC\tD\nAix-Nord\t1,5\t2\nB\t3\t4.25\n",
            Category::Car,
        )
        .unwrap();

        assert_eq!(
            pairs(&items),
            vec![
                ("AIX NORD", "C", 1.5),
                ("C", "AIX NORD", 1.5),
                ("AIX NORD", "D", 2.0),
                ("D", "AIX NORD", 2.0),
                ("B", "C", 3.0),
                ("C", "B", 3.0),
                ("B", "D", 4.25),
                ("D", "B", 4.25),
            ]
        );
        assert!(items.iter().all(|i| i.motorcycle_price.is_none()));
        assert!(items.iter().all(|i| i.get_car_year() == 2025));
        assert_eq!(
            items[0].car_price.as_ref().unwrap().path,
            Path::new("2025_a.tsv")
        );
    }

    #[test]
    fn fills_the_requested_category() {
        let items = parse("a.tsv", "X\tB\nA\t1\n", Category::Motorcycle).unwrap();

        assert_eq!(items[0].get_motorcycle_price(), 1.0);
        assert_eq!(items[0].get_motorcycle_year(), 2019);
        assert!(items[0].car_price.is_none());
    }

    #[test]
    fn invalid_value_rejects_the_file() {
        assert!(parse("a.tsv", "X\tB\tC\nA\t1\t-\n", Category::Car).is_none());
    }

    #[test]
    fn row_longer_than_header_rejects_the_file() {
        assert!(parse("a.tsv", "X\tB\nA\t1\t2\n", Category::Car).is_none());
    }
}
