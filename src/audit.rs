use crate::price_catalogs::category::Category;
use std::path::PathBuf;

pub(crate) enum AuditProblem {
    BackwardPriceMoreUpToDate(Category, String, String),
    ObsoletePrice(Category, String, String, PathBuf),
    BackwardPriceObsolete(Category, String, String, PathBuf),
    UnknownPrice(Category, String, String),
}

impl AuditProblem {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::BackwardPriceMoreUpToDate(..) => "Backward price is more up to date",
            Self::ObsoletePrice(..) => "Price is obsolete",
            Self::BackwardPriceObsolete(..) => "Backward price is obsolete",
            Self::UnknownPrice(..) => "Unknown price",
        }
    }

    pub(crate) fn category(&self) -> Category {
        match self {
            Self::BackwardPriceMoreUpToDate(c, ..)
            | Self::ObsoletePrice(c, ..)
            | Self::BackwardPriceObsolete(c, ..)
            | Self::UnknownPrice(c, ..) => *c,
        }
    }

    pub(crate) fn entry(&self) -> &str {
        match self {
            Self::BackwardPriceMoreUpToDate(_, e, _)
            | Self::ObsoletePrice(_, e, _, _)
            | Self::BackwardPriceObsolete(_, e, _, _)
            | Self::UnknownPrice(_, e, _) => e,
        }
    }

    pub(crate) fn exit(&self) -> &str {
        match self {
            Self::BackwardPriceMoreUpToDate(_, _, x)
            | Self::ObsoletePrice(_, _, x, _)
            | Self::BackwardPriceObsolete(_, _, x, _)
            | Self::UnknownPrice(_, _, x) => x,
        }
    }

    pub(crate) fn path(&self) -> Option<&PathBuf> {
        match self {
            Self::ObsoletePrice(_, _, _, p) | Self::BackwardPriceObsolete(_, _, _, p) => Some(p),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Audit {
    pub(crate) problems: Vec<AuditProblem>,
    fail_cars: usize,
    fail_motorcycles: usize,
    obsolete_prices: usize,
}

impl Audit {
    pub(crate) fn increment_obsolete_price(&mut self) {
        self.obsolete_prices += 1;
    }

    pub(crate) fn increment(&mut self, category: Category) {
        match category {
            Category::Car => self.fail_cars += 1,
            Category::Motorcycle => self.fail_motorcycles += 1,
        }
    }
}
