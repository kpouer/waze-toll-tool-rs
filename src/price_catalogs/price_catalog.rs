use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::folder_definition::FolderDefinition;
use crate::price_catalogs::price_item::{PriceItem, PriceKey};
use log::{info, warn};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;

pub(crate) struct PriceCatalog {
    pub(crate) prices: HashMap<PriceKey, Arc<PriceItem>>,
}

impl PriceCatalog {
    pub(crate) fn from_path(
        name_normalizer_service: &NameNormalizerService,
        root_path: &Path,
    ) -> Self {
        info!("load {root_path:?}");
        let mut folder_definitions: Vec<FolderDefinition> = Vec::new();
        folder_definitions.push(FolderDefinition::flat("flat", "tsv"));
        folder_definitions.push(FolderDefinition::triangle(
            "triangle/car",
            "tsv",
            Category::Car,
        ));
        folder_definitions.push(FolderDefinition::triangle(
            "triangle/motorcycle",
            "tsv",
            Category::Motorcycle,
        ));
        folder_definitions.push(FolderDefinition::matrix(
            "onedirmatrix/car",
            "tsv",
            Category::Car,
        ));
        folder_definitions.push(FolderDefinition::matrix(
            "onedirmatrix/motorcycle",
            "tsv",
            Category::Motorcycle,
        ));

        let mut price_grid_list: Vec<Vec<PriceItem>> = Vec::new();
        for folder_definition in folder_definitions {
            let dir = root_path.join(folder_definition.folder);
            if !dir.is_dir() {
                warn!("{dir:?} is not a directory");
                continue;
            }
            match fs::read_dir(&dir) {
                Ok(files) => {
                    files
                        .filter_map(|path| path.ok())
                        .filter(|path| {
                            path.path()
                                .extension()
                                .is_some_and(|ext| ext == folder_definition.extension)
                        })
                        .for_each(|path| {
                            if let Some(prices) = folder_definition
                                .price_parser_type
                                .get_price_grid(name_normalizer_service, &path.path())
                            {
                                price_grid_list.push(prices);
                            }
                        });
                }
                Err(e) => {
                    warn!("Error reading directory {dir:?}: {e}");
                }
            }
        }

        Self {
            prices: Self::merge_prices(price_grid_list),
        }
    }

    fn merge_prices(price_grid_list: Vec<Vec<PriceItem>>) -> HashMap<PriceKey, Arc<PriceItem>> {
        let mut prices: HashMap<PriceKey, PriceItem> = HashMap::new();
        for price_grid in price_grid_list {
            for price_item in price_grid {
                let key = PriceKey::new(&price_item.entry, &price_item.exit);
                match prices.get_mut(&key) {
                    Some(existing_price) => existing_price.merge(price_item),
                    None => {
                        prices.insert(key, price_item);
                    }
                }
            }
        }
        prices.into_iter().map(|(k, v)| (k, Arc::new(v))).collect()
    }
}
