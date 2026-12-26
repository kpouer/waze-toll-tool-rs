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
            // keep leading tabs: they are empty cells, and dropping them would shift the columns
            .map(|s| s.trim_end().split('\t').collect::<Vec<&str>>())
            .collect::<Vec<Vec<&str>>>();
        let row_count = line_tokens.len();

        let file_name = file.file_name()?;
        let year = if file_name.starts_with("202") {
            file_name[..4].parse::<u16>().ok()?
        } else {
            2019
        };
        // row n holds n prices followed by the station name, any further column is ignored
        let names = line_tokens
            .iter()
            .enumerate()
            .map(|(row, tokens)| {
                let name = tokens.get(row);
                if name.is_none() {
                    error!("Missing column in {path:?} row {row} {tokens:?}");
                }
                name.map(|name| self.name_normalizer_service.normalize(name))
            })
            .collect::<Option<Vec<_>>>()?;
        for row in 0..row_count {
            let entry = &names[row];
            for (line_tokens2, exit) in line_tokens.iter().zip(&names).skip(row + 1) {
                let cell = line_tokens2.get(row)?.trim();
                if cell.is_empty() {
                    // unknown price, only this pair is skipped
                    continue;
                }
                let value = cell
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
    fn empty_cell_skips_only_its_pair() {
        let items = parse("a.tsv", "A\t\n\tB\n3\t\tC\n", Category::Car).unwrap();

        let pairs = items
            .iter()
            .map(|i| (i.entry.as_str(), i.exit.as_str(), i.get_car_price()))
            .collect::<Vec<_>>();
        assert_eq!(pairs, vec![("A", "C", 3.0), ("C", "A", 3.0)]);
    }

    #[test]
    fn columns_after_the_station_name_are_ignored() {
        let items = parse("a.tsv", "A\n2\tB\t\t.\n3\t4\tC\tOTHER\n", Category::Car).unwrap();

        let exits = items.iter().map(|i| i.exit.as_str()).collect::<Vec<_>>();
        assert_eq!(exits, vec!["B", "A", "C", "A", "C", "B"]);
    }

    #[test]
    fn empty_file_gives_no_price() {
        assert!(parse("a.tsv", "", Category::Car).unwrap().is_empty());
    }
}
