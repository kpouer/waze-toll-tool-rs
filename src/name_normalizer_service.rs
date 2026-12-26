use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct NameNormalizerService {
    alias: HashMap<String, String>,
}

impl NameNormalizerService {
    pub(crate) fn normalize(&self, key: &str) -> String {
        let normalized = Self::normalize_key(key);
        self.alias.get(&normalized).cloned().unwrap_or(normalized)
    }

    /// Charge les alias depuis le contenu d'un `alias.csv` (format : `alias,nom_officiel`).
    /// Les deux colonnes sont normalisées avec la même fonction que `normalize`.
    pub(crate) fn from_alias_csv(content: &str) -> Self {
        let mut alias = HashMap::new();
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some((from, to)) = line.split_once(',') {
                let from = Self::normalize_key(from.trim());
                let to = Self::normalize_key(to.trim());
                alias.insert(from, to);
            }
        }
        Self { alias }
    }

    fn normalize_key(key: &str) -> String {
        deunicode::deunicode(key)
            .to_uppercase()
            .replace(" - ", " ")
            .replace(" / ", " ")
            .replace(['-', '/', '’', '\''], " ")
    }
}
