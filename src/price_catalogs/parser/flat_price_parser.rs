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
