use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;

use crate::Segment;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub section_id: String,
    #[serde(default)]
    pub road_local_name: String,
    #[serde(default)]
    pub section_local_name: String,
    /// `[longitude, latitude]`
    pub location: Option<Vec<f64>>,
    #[serde(default)]
    pub segments: Vec<Segment>,
    /// Fields unknown to this model, written back as they were read.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Section {
    pub fn fix(&mut self) {
        if self.location.as_ref().is_none_or(|location| {
            location.len() != 2 || (location[0] == 0.0 && location[1] == 0.0)
        }) {
            // Without a segment there is no permalink to read the location from.
            let Some(segment) = self.segments.first() else {
                return;
            };
            let permalink = &segment.permalink;
            let query_string = permalink
                .split_once('?')
                .map_or(permalink.as_str(), |(_, query)| query);
            let mut longitude = 0.0;
            let mut latitude = 0.0;
            for argument in query_string.split('&') {
                if let Some(value) = argument.strip_prefix("lon=") {
                    longitude = value.parse::<f64>().unwrap_or(0.0);
                } else if let Some(value) = argument.strip_prefix("lat=") {
                    latitude = value.parse::<f64>().unwrap_or(0.0);
                }
            }
            self.location = Some(vec![longitude, latitude]);
        }
    }
}

/// A collection of sections with lookup by id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sections {
    pub sections: Vec<Section>,
    #[serde(skip)]
    index: HashMap<String, usize>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn fix_without_segments_keeps_location() {
        let mut section = Section::default();
        section.fix();
        assert_eq!(section.location, None);
    }

    #[test]
    fn fix_reads_location_among_short_and_empty_arguments() {
        let mut section = Section {
            segments: vec![Segment {
                permalink: "https://waze.com/editor?lon=2.5&s=1&é=é&&lat=48.5&".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        section.fix();
        assert_eq!(section.location, Some(vec![2.5, 48.5]));
    }
}
