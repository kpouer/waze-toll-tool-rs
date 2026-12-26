use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::category_price::CategoryPrice;
use crate::price_catalogs::price_item::PriceItem;
use crate::price_catalogs::price_source::RawFile;
use log::info;
use std::num::ParseFloatError;
use std::path::Path;

pub(crate) struct FlatPriceParser<'a> {
    pub(crate) name_normalizer_service: &'a NameNormalizerService,
}

impl<'a> FlatPriceParser<'a> {
    pub(crate) const fn new(name_normalizer_service: &'a NameNormalizerService) -> Self {
        Self {
            name_normalizer_service,
        }
    }

    pub(crate) fn get_price_grid(&self, file: &RawFile) -> Option<Vec<PriceItem>> {
        let path = file.path.as_path();
        info!("Loading {path:?}");
        // 2020_APRR-1,2,4,8.tsv
        let file_name = file.file_name()?;
        let end = file_name.split("-").collect::<Vec<&str>>();
        // 1,2,4,8.tsv
        let s = end[end.len() - 1];
        let tokens = s[..s.len() - 4].split(",").collect::<Vec<&str>>();
        let entry_index = tokens[0].parse::<usize>().ok()? - 1;
        let exit_index = tokens[1].parse::<usize>().ok()? - 1;
        let car_index = tokens[2].parse::<usize>().map(|v| v - 1).ok();
        let motorcycle_index = tokens[3].parse::<usize>().map(|v| v - 1).ok();
        let year = if file_name.starts_with("202") {
            file_name[..4].parse::<u16>().ok()?
        } else {
            2019
        };
        let lines = file.content.as_str();
        Some(
            lines
                .lines()
                .skip(1)
                .filter_map(|line| {
                    let line = line.trim().replace(',', ".");
                    let fields = line.split('\t').collect::<Vec<&str>>();
                    self.get_default_price_item(
                        path,
                        self.name_normalizer_service.normalize(fields[entry_index]),
                        self.name_normalizer_service.normalize(fields[exit_index]),
                        year,
                        &fields,
                        car_index,
                        motorcycle_index,
                    )
                    .ok()
                })
                .collect(),
        )
    }

    pub(crate) fn get_default_price_item(
        &self,
        path: &Path,
        entry: String,
        exit: String,
        year: u16,
        fields: &[&str],
        car_index: Option<usize>,
        motor_cycle_index: Option<usize>,
    ) -> Result<PriceItem, ParseFloatError> {
        Ok(PriceItem::new(
            entry,
            exit,
            Self::extract_price(path, year, fields, car_index)?,
            Self::extract_price(path, year, fields, motor_cycle_index)?,
        ))
    }

    fn extract_price(
        path: &Path,
        year: u16,
        fields: &[&str],
        index: Option<usize>,
    ) -> Result<Option<CategoryPrice>, ParseFloatError> {
        index.map_or(Ok(None), |index| {
            let price = fields[index].parse()?;
            Ok(Some(CategoryPrice::new(path.to_owned(), price, year)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const HEADER: &str = "Entry\tExit\tKm\tClass 1\tClass 5\n";

    fn parse(path: &str, rows: &str) -> Option<Vec<PriceItem>> {
        let service = NameNormalizerService::default();
        let file = RawFile {
            path: path.into(),
            content: format!("{HEADER}{rows}"),
        };
        FlatPriceParser::new(&service).get_price_grid(&file)
    }

    #[test]
    fn reads_columns_given_by_file_name() {
        let items = parse(
            "france/flat/2024_APRR-1,2,4,5.tsv",
            "Aix-Nord\tSaint-Élie\t462,61\t58,20\t32,80\n",
        )
        .unwrap();

        assert_eq!(items.len(), 1);
        let item = &items[0];
        assert_eq!(item.entry, "AIX NORD");
        assert_eq!(item.exit, "SAINT ELIE");
        assert_eq!(item.get_car_price(), 58.2);
        assert_eq!(item.get_motorcycle_price(), 32.8);
        assert_eq!(item.get_car_year(), 2024);
        assert_eq!(item.get_motorcycle_year(), 2024);
        assert_eq!(
            item.car_price.as_ref().unwrap().path,
            Path::new("france/flat/2024_APRR-1,2,4,5.tsv")
        );
    }

    #[test]
    fn keeps_the_direction_of_the_file() {
        let items = parse("2024_A-2,1,4,5.tsv", "B\tA\t1\t2\t3\n").unwrap();

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].entry, "A");
        assert_eq!(items[0].exit, "B");
    }

    #[test]
    fn non_numeric_column_means_no_price_for_category() {
        let items = parse("2024_A-1,2,4,x.tsv", "A\tB\t1\t2,5\t3\n").unwrap();

        assert_eq!(items[0].get_car_price(), 2.5);
        assert!(items[0].motorcycle_price.is_none());
    }

    #[test]
    fn year_defaults_to_2019() {
        let items = parse("APRR-1,2,4,5.tsv", "A\tB\t1\t2\t3\n").unwrap();

        assert_eq!(items[0].get_car_year(), 2019);
    }

    #[test]
    fn skips_rows_with_an_invalid_price() {
        let items = parse(
            "2024_A-1,2,4,5.tsv",
            "A\tB\t1\t-\t3\nA\tC\t1\t2\t-\nA\tD\t1\t2\t3\n",
        )
        .unwrap();

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].exit, "D");
    }

    #[test]
    fn invalid_entry_column_in_file_name_rejects_the_file() {
        assert!(parse("2024_A-x,2,4,5.tsv", "A\tB\t1\t2\t3\n").is_none());
    }

    #[test]
    fn applies_aliases() {
        let service = NameNormalizerService::from_alias_csv("Old-Name,New Name");
        let file = RawFile {
            path: "2024_A-1,2,3,4.tsv".into(),
            content: "header\nold name\tB\t1\t2".to_string(),
        };

        let items = FlatPriceParser::new(&service)
            .get_price_grid(&file)
            .unwrap();

        assert_eq!(items[0].entry, "NEW NAME");
    }
}
