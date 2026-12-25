use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::Segment;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub section_id: String,
    pub road_local_name: String,
    pub section_local_name: String,
    /// `[longitude, latitude]`
    pub location: Option<Vec<f32>>,
    pub segments: Vec<Segment>,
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
            let query_string = match permalink.find("?") {
                Some(f) => permalink.split_at(f).1,
                None => permalink,
            };
            let arguments = query_string.split("&").collect::<Vec<&str>>();
            let mut longitude = 0.0;
            let mut latitude = 0.0;
            for argument in arguments {
                if &argument[..4] == "lon=" {
                    longitude = argument[4..].parse::<f32>().unwrap_or(0.0);
                    continue;
                }
                if &argument[..4] == "lat=" {
                    latitude = argument[4..].parse::<f32>().unwrap_or(0.0);
                    continue;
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

    #[test]
    fn fix_without_segments_keeps_location() {
        let mut section = Section::default();
        section.fix();
        assert_eq!(section.location, None);
    }
}
