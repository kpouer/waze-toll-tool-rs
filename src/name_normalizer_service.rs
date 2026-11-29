use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct NameNormalizerService {
    alias: HashMap<String, String>,
}

impl NameNormalizerService {
    pub(crate) fn normalize(&self, key: &str) -> String {
        let normalized = deunicode::deunicode(key)
            .to_uppercase()
            .replace(" - ", " ")
            .replace(" / ", " ")
            .replace('-', " ")
            .replace('/', " ")
            .replace('’', " ")
            .replace('\'', " ");
        self.alias.get(&normalized).cloned().unwrap_or(normalized)
    }
    pub(crate) fn print_key(&self, key: &str) -> String {
        let normalized = self.normalize(key);
        if normalized == key {
            return normalized;
        }

        format!("{key} ({normalized})")
    }
}
