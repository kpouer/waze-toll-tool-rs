use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::folder_definition::FolderDefinition;
use crate::price_catalogs::price_item::{PriceItem, PriceKey};
use crate::price_catalogs::price_result::PriceResult;
use crate::price_catalogs::price_source::RawFile;
use log::{info, warn};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

pub(crate) struct PriceCatalog {
    pub(crate) prices: HashMap<PriceKey, Arc<PriceItem>>,
}

impl PriceCatalog {
    /// Builds a catalog from in-memory files. `root_path` is the catalog directory
    /// (relative to the prices root); only files located in its sub-folders are used.
    pub(crate) fn from_files(
        name_normalizer_service: &NameNormalizerService,
        root_path: &Path,
        files: &[RawFile],
    ) -> Self {
        info!("load {root_path:?}");
        let folder_definitions: Vec<FolderDefinition> = vec![
            FolderDefinition::flat("flat"),
            FolderDefinition::triangle("triangle/car", Category::Car),
            FolderDefinition::triangle("triangle/motorcycle", Category::Motorcycle),
            FolderDefinition::matrix("onedirmatrix/car", Category::Car),
            FolderDefinition::matrix("onedirmatrix/motorcycle", Category::Motorcycle),
        ];
        let mut price_grid_list: Vec<Vec<PriceItem>> = Vec::new();
        for folder_definition in folder_definitions {
            let dir = root_path.join(&folder_definition.folder);
            let mut found = false;
            for file in files
                .iter()
                .filter(|f| f.path.parent() == Some(dir.as_path()))
            {
                found = true;
                if let Some(prices) = folder_definition
                    .price_parser_type
                    .get_price_grid(name_normalizer_service, file)
                {
                    price_grid_list.push(prices);
                }
            }
            if !found {
                warn!("no price file in {dir:?}");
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

    pub(crate) fn get_price(&self, entry: String, exit: String) -> PriceResult {
        let price_item_forward = self.prices.get(&PriceKey::new(&entry, &exit));
        let price_item_backward = self.prices.get(&PriceKey::new(&exit, &entry));
        if price_item_forward.is_none() || price_item_backward.is_none() {
            return PriceResult {
                entry,
                exit,
                ..Default::default()
            };
        }
        PriceResult::new(
            entry,
            exit,
            Arc::clone(price_item_forward.unwrap()),
            Arc::clone(price_item_backward.unwrap()),
        )
    }
}
