use serde::{Deserialize, Serialize};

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
}
