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
            for column in row + 1..row_count {
                let line_tokens2 = &line_tokens[column];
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
