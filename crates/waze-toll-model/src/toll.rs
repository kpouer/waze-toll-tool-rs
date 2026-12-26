use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{EntryExitMatrix, Section};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Toll {
    #[serde(default)]
    pub toll_id: String,
    #[serde(default)]
    pub road_local_name: String,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub currency_code: String,
    #[serde(default)]
    pub polyline: String,
    #[serde(default)]
    #[serde(rename = "type")]
    pub toll_type: String,
    #[serde(default)]
    pub rules: Vec<String>,
    pub entry_exit_matrix: Option<Vec<EntryExitMatrix>>,
    pub sections: Vec<Section>,
    /// Fields unknown to this model, written back as they were read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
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
pub struct Tolls {
    pub tolls: Vec<Toll>,
    /// Fields unknown to this model, written back as they were read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Tolls {
    pub fn remove_price_matrices(&mut self) {
        self.tolls.iter_mut().for_each(Toll::remove_price_matrices);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn unknown_fields_survive_a_round_trip() {
        let input = serde_json::json!({
            "new_root": 1,
            "tolls": [{
                "new_toll": "a",
                "entry_exit_matrix": [{ "new_matrix": true }],
                "sections": [{
                    "section_id": "s",
                    "new_section": [1, 2],
                    "segments": [{ "new_segment": { "nested": null } }]
                }]
            }]
        });
        let tolls: Tolls = serde_json::from_value(input.clone()).unwrap();
        let output = serde_json::to_value(&tolls).unwrap();
        for pointer in [
            "/new_root",
            "/tolls/0/new_toll",
            "/tolls/0/entry_exit_matrix/0/new_matrix",
            "/tolls/0/sections/0/new_section",
            "/tolls/0/sections/0/segments/0/new_segment",
        ] {
            assert_eq!(output.pointer(pointer), input.pointer(pointer), "{pointer}");
        }
    }

    #[test]
    fn required_fields_cannot_be_missing() {
        for (input, field) in [
            (serde_json::json!({}), "tolls"),
            (serde_json::json!({ "tolls": [{}] }), "sections"),
            (
                serde_json::json!({ "tolls": [{ "sections": [{}] }] }),
                "section_id",
            ),
        ] {
            let error = serde_json::from_value::<Tolls>(input).unwrap_err();
            assert_eq!(error.to_string(), format!("missing field `{field}`"));
        }
    }
}
