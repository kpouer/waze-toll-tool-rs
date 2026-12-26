use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::price_source::LoadResult;
use price_catalog::PriceCatalog;
use price_source::{PriceSource, PriceSourceError, RawFile};
use std::collections::HashMap;
use std::path::PathBuf;

pub(crate) mod category;
pub(crate) mod category_price;
mod folder_definition;
pub(crate) mod parser;
pub(crate) mod price_catalog;
pub(crate) mod price_item;
mod price_result;
pub mod price_source;

#[derive(Default)]
pub(crate) struct PriceCatalogs {
    pub(crate) catalogs: HashMap<String, PriceCatalog>,
}

impl PriceCatalogs {
    /// Loads and parses the prices without blocking the caller, then gives them to `on_done`.
    pub(crate) fn load_async(
        source: &PriceSource,
        refresh: bool,
        on_done: impl FnOnce(Result<Self, PriceSourceError>) + Send + 'static,
    ) {
        source.load_async(refresh, move |files| {
            on_done(files.map(|load_result| Self::from_files(load_result)))
        });
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    fn from_source(source: &PriceSource) -> Result<Self, PriceSourceError> {
        Ok(Self::from_files(source.load_with(false)?))
    }

    /// Files are expected as `<catalog>/<folder>/<file>.tsv`, plus `<catalog>/alias.csv`.
    pub(crate) fn from_files(load_result: LoadResult) -> Self {
        // Charge les alias globaux (un seul alias.csv à la racine de prices/)
        let name_normalizer_service = load_result
            .alias_file
            .map(|f| NameNormalizerService::from_alias_csv(&f.content))
            .unwrap_or_default();
        let mut by_catalog: HashMap<PathBuf, Vec<RawFile>> = HashMap::new();
        for file in load_result.price_files {
            let mut components = file.path.components();
            if let (Some(catalog), Some(_)) = (components.next(), components.next()) {
                by_catalog
                    .entry(PathBuf::from(catalog.as_os_str()))
                    .or_default()
                    .push(file.clone());
            }
        }
        let catalogs = by_catalog
            .into_iter()
            .map(|(dir, files)| {
                let name = dir.to_string_lossy().to_lowercase();
                (
                    name,
                    PriceCatalog::from_files(&name_normalizer_service, &dir, &files),
                )
            })
            .collect();
        Self { catalogs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn zip_gives_catalogs() {
        let zip_path = std::env::temp_dir().join("waze_prices_test.zip");
        let status = std::process::Command::new("zip")
            .args(["-qr", zip_path.to_str().unwrap(), "prices"])
            .status();
        if !status.is_ok_and(|s| s.success()) {
            return; // zip tool unavailable
        }
        let from_zip = PriceCatalogs::from_source(&PriceSource::ZipFile(zip_path.clone())).unwrap();
        let _ = std::fs::remove_file(zip_path);
        assert!(!from_zip.catalogs.is_empty());
    }
}
