use crate::name_normalizer_service::NameNormalizerService;
use price_catalog::PriceCatalog;
use std::collections::HashMap;
use price_source::{PriceSource, PriceSourceError, RawFile};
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
    /// Loads from `WAZE_PRICES` (directory, `.zip` file or http(s) url of a zip),
    /// defaulting to the `prices` directory.
    pub(crate) fn new() -> Self {
        let source = std::env::var("WAZE_PRICES")
            .map_or_else(|_| PriceSource::Dir("prices".into()), |v| PriceSource::parse(&v));
        Self::from_source(&source).unwrap()
    }

    pub fn from_source(source: &PriceSource) -> Result<Self, PriceSourceError> {
        Ok(Self::from_files(&source.load()?))
    }

    /// Files are expected as `<catalog>/<folder>/<file>.tsv`.
    pub(crate) fn from_files(files: &[RawFile]) -> Self {
        let name_normalizer_service = NameNormalizerService::default();
        let mut by_catalog: HashMap<PathBuf, Vec<RawFile>> = HashMap::new();
        for file in files {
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
                (name, PriceCatalog::from_files(&name_normalizer_service, &dir, &files))
            })
            .collect();
        Self { catalogs }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_and_zip_give_same_catalogs() {
        let dir = PriceSource::Dir("prices".into());
        let from_dir = PriceCatalogs::from_source(&dir).unwrap();
        assert!(!from_dir.catalogs.is_empty());

        let zip_path = std::env::temp_dir().join("waze_prices_test.zip");
        let status = std::process::Command::new("zip")
            .args(["-qr", zip_path.to_str().unwrap(), "prices"])
            .status();
        if !status.is_ok_and(|s| s.success()) {
            return; // zip tool unavailable
        }
        let from_zip =
            PriceCatalogs::from_source(&PriceSource::ZipFile(zip_path.clone())).unwrap();
        let _ = std::fs::remove_file(zip_path);
        for (name, catalog) in &from_dir.catalogs {
            assert_eq!(catalog.prices.len(), from_zip.catalogs[name].prices.len());
        }
        assert_eq!(from_dir.catalogs.len(), from_zip.catalogs.len());
    }
}
