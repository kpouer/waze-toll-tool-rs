use strum::Display;

#[derive(Debug, Clone, Copy, Display)]
pub(crate) enum Category {
    Car,
    Motorcycle,
}

impl Category {
    pub fn get_vehicles(&self) -> Vec<String> {
        match self {
            Category::Car => vec!["PRIVATE".to_string(), "TAXI".to_string(), "EV".to_string()],
            Category::Motorcycle => vec!["MOTORCYCLE".to_string()],
        }
    }
}
