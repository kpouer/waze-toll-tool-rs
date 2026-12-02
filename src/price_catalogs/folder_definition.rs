use crate::name_normalizer_service::NameNormalizerService;
use crate::price_catalogs::category::Category;
use crate::price_catalogs::parser::flat_price_parser::FlatPriceParser;
use crate::price_catalogs::parser::matrix_price_parser::MatrixPriceParser;
use crate::price_catalogs::parser::triangle_price_parser::TrianglePriceParser;
use crate::price_catalogs::price_item::PriceItem;
use crate::price_catalogs::price_source::RawFile;

pub(super) struct FolderDefinition {
    pub(crate) folder: String,
    pub(crate) price_parser_type: PriceParserType,
}

impl FolderDefinition {
    pub(crate) fn flat(folder: &str) -> Self {
        Self {
            folder: folder.to_string(),
            price_parser_type: PriceParserType::Flat,
        }
    }

    pub(crate) fn triangle(folder: &str, category: Category) -> FolderDefinition {
        Self {
            folder: folder.to_string(),
            price_parser_type: PriceParserType::Triangle(category),
        }
    }

    pub(crate) fn matrix(folder: &str, category: Category) -> FolderDefinition {
        Self {
            folder: folder.to_string(),
            price_parser_type: PriceParserType::Matrix(category),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum PriceParserType {
    Flat,
    Triangle(Category),
    Matrix(Category),
}

impl PriceParserType {
    pub(crate) fn get_price_grid(
        self,
        name_normalizer_service: &NameNormalizerService,
        file: &RawFile,
    ) -> Option<Vec<PriceItem>> {
        match self {
            PriceParserType::Flat => {
                FlatPriceParser::new(name_normalizer_service).get_price_grid(file)
            }
            PriceParserType::Triangle(category) => {
                TrianglePriceParser::new(name_normalizer_service).get_price_grid(file, category)
            }
            PriceParserType::Matrix(category) => {
                MatrixPriceParser::new(name_normalizer_service).get_price_grid(file, category)
            }
        }
    }
}
