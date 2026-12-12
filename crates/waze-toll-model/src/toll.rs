use serde::{Deserialize, Serialize};

use crate::{EntryExitMatrix, Section};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Toll {
    pub toll_id: String,
    pub road_local_name: String,
    pub currency: String,
    pub currency_code: String,
    pub polyline: String,
    #[serde(rename = "type")]
    pub toll_type: String,
    pub rules: Vec<String>,
    pub entry_exit_matrix: Option<Vec<EntryExitMatrix>>,
    pub sections: Vec<Section>,
}

impl Toll {
    pub fn remove_price_matrices(&mut self) {
        self.entry_exit_matrix = None;
    }

    pub fn fix_sections(&mut self) {
        self.sections.iter_mut().for_each(Section::fix);
    }

    pub fn has_entry_exit_rule(&self) -> bool {
        self.rules.contains(&"entry_exit_price".to_string())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tolls {
    pub tolls: Vec<Toll>,
}

impl Tolls {
    pub fn remove_price_matrices(&mut self) {
        self.tolls.iter_mut().for_each(Toll::remove_price_matrices);
    }
}
