use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryExitMatrix {
    #[serde(default)]
    pub friendly_name: String,
    #[serde(default)]
    pub matrix_prices: Vec<Vec<f32>>,
    #[serde(default = "default_true")]
    pub each_section_is_entry_or_exit: bool,
    #[serde(default)]
    pub permit_id: String,
    #[serde(default)]
    pub limit_to_vehicles: Vec<String>,
    /// Fields unknown to this model, written back as they were read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl EntryExitMatrix {
    pub fn new(
        friendly_name: String,
        matrix_prices: Vec<Vec<f32>>,
        permit_id: &str,
        limit_to_vehicles: Vec<String>,
    ) -> Self {
        Self {
            friendly_name,
            matrix_prices,
            each_section_is_entry_or_exit: default_true(),
            permit_id: permit_id.to_string(),
            limit_to_vehicles,
            extra: Map::new(),
        }
    }
}

fn default_true() -> bool {
    true
}
