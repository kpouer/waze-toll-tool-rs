use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::category_price::CategoryPrice;
use crate::price_catalogs::price_item::PriceItem;
use crate::price_catalogs::price_source::RawFile;
use log::{error, info};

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

        let header_line_tokens = &line_tokens[0];

        for row in 1..line_tokens.len() {
            let line_token = &line_tokens[row];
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
