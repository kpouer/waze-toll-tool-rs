use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Segment {
    pub permalink: String,
    pub id: i64,
    pub forwards: bool,
    #[serde(rename = "fromNode")]
    pub from_node: i64,
    #[serde(rename = "toNode")]
    pub to_node: i64,
    /// Fields unknown to this model, written back as they were read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
