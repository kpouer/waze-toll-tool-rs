use price_catalog::PriceCatalog;
use std::collections::HashMap;
use std::fs;
use crate::name_normalizer_service::NameNormalizerService;

mod category_price;
pub(crate) mod price_item;
mod price_catalog;
mod folder_definition;
mod category;
pub mod parser;

#[derive(Default)]
pub(crate) struct PriceCatalogs {
    pub(crate) catalogs: HashMap<String, PriceCatalog>,
}

impl PriceCatalogs {
    pub(crate) fn new() -> Self {
        Self {
            catalogs: Self::load().unwrap(),
        }
    }

    pub(crate) fn load() -> Result<HashMap<String, PriceCatalog>, std::io::Error> {
        let mut catalogs = HashMap::new();
        let name_normalizer_service = NameNormalizerService::default();
        for entry in fs::read_dir("prices")? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                catalogs.insert(
                    path.file_name().unwrap().to_string_lossy().to_lowercase(),
                    PriceCatalog::from_path(&name_normalizer_service, &path),
                );
            }
        }
        Ok(catalogs)
    }
}

