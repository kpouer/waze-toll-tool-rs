use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::category_price::CategoryPrice;
use crate::price_catalogs::price_item::PriceItem;
use crate::price_catalogs::price_source::RawFile;
use log::error;

pub(crate) struct TrianglePriceParser<'a> {
    pub(crate) name_normalizer_service: &'a NameNormalizerService,
}

impl<'a> TrianglePriceParser<'a> {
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
        let lines = file.content.replace(',', ".");
        let mut price_items = Vec::new();
        let line_tokens = lines
            .lines()
            .map(|s| s.trim().split('\t').collect::<Vec<&str>>())
            .collect::<Vec<Vec<&str>>>();
        let row_count = line_tokens.len();

        let file_name = file.file_name()?;
        let year = if file_name.starts_with("202") {
            file_name[..4].parse::<u16>().ok()?
        } else {
            2019
        };
        for row in 0..row_count {
            let line_token = &line_tokens[row];
            let entry = self.name_normalizer_service.normalize(line_token.last()?);
            for line_tokens2 in line_tokens.iter().take(row_count).skip(row + 1) {
                let exit = self.name_normalizer_service.normalize(line_tokens2.last()?);
                let value = line_tokens2
                    .get(row)?
                    .parse::<f32>()
                    .inspect_err(|_| {
                        error!(
                            "Unable to parse value in {path:?} row {row} {entry}->{exit} {line_tokens2:?}",
                        )
                    })
                    .ok()?;
                let category_price = CategoryPrice::new(path.to_owned(), value, year);
                price_items.push(PriceItem::new_for_category(
                    entry.clone(),
                    exit.clone(),
                    category,
                    category_price.clone(),
                ));
                price_items.push(PriceItem::new_for_category(
                    exit.clone(),
                    entry.clone(),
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
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;
    use std::path::Path;

    fn parse(path: &str, content: &str, category: Category) -> Option<Vec<PriceItem>> {
        let service = NameNormalizerService::default();
        let file = RawFile {
            path: path.into(),
            content: content.to_string(),
        };
        TrianglePriceParser::new(&service).get_price_grid(&file, category)
    }

    #[test]
    fn reads_prices_from_the_column_of_the_first_station() {
        // each row ends with its station name, preceded by the prices to the previous ones
        let items = parse(
            "2022_a.tsv",
            "Aix-Nord\t\t\n1,1\tB\t\n3,1\t1.6\tC\n",
            Category::Car,
        )
        .unwrap();

        let pairs = items
            .iter()
            .map(|i| (i.entry.as_str(), i.exit.as_str(), i.get_car_price()))
            .collect::<Vec<_>>();
        assert_eq!(
            pairs,
            vec![
                ("AIX NORD", "B", 1.1),
                ("B", "AIX NORD", 1.1),
                ("AIX NORD", "C", 3.1),
                ("C", "AIX NORD", 3.1),
                ("B", "C", 1.6),
                ("C", "B", 1.6),
            ]
        );
        assert!(items.iter().all(|i| i.motorcycle_price.is_none()));
        assert!(items.iter().all(|i| i.get_car_year() == 2022));
        assert_eq!(
            items[0].car_price.as_ref().unwrap().path,
            Path::new("2022_a.tsv")
        );
    }

    #[test]
    fn fills_the_requested_category() {
        let items = parse("a.tsv", "A\t\n2\tB\n", Category::Motorcycle).unwrap();

        assert_eq!(items[0].get_motorcycle_price(), 2.0);
        assert_eq!(items[0].get_motorcycle_year(), 2019);
        assert!(items[0].car_price.is_none());
    }

    #[test]
    fn invalid_value_rejects_the_file() {
        assert!(parse("a.tsv", "A\t\n-\tB\n", Category::Car).is_none());
    }

    #[test]
    fn empty_file_gives_no_price() {
        assert!(parse("a.tsv", "", Category::Car).unwrap().is_empty());
    }
}
