//! Shared text lookup for desktop, terminal and notification interfaces.
//! FLOWSTER_LANGUAGE defaults to "en". Optional dictionaries are loaded from
//! FLOWSTER_LOCALES_DIR/<language>.json once per process.
use std::{collections::HashMap, sync::OnceLock};

pub struct Catalog {
    english: HashMap<String, String>,
    translation: HashMap<String, String>,
}
impl Catalog {
    pub fn from_json(translation: Option<&str>) -> Result<Self, serde_json::Error> {
        Ok(Self {
            english: serde_json::from_str(include_str!("../locales/en.json"))?,
            translation: translation
                .map(serde_json::from_str)
                .transpose()?
                .unwrap_or_default(),
        })
    }

    pub fn text<'a>(&'a self, key: &'a str) -> &'a str {
        self.translation
            .get(key)
            .filter(|s| !s.trim().is_empty())
            .or_else(|| self.english.get(key))
            .map(String::as_str)
            .unwrap_or(key)
    }
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let language = std::env::var("FLOWSTER_LANGUAGE").unwrap_or_else(|_| "en".into());
        let valid = !language.is_empty()
            && language
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
        let json = if language != "en" && valid {
            std::env::var_os("FLOWSTER_LOCALES_DIR").and_then(|directory| {
                std::fs::read_to_string(
                    std::path::PathBuf::from(directory).join(format!("{language}.json")),
                )
                .ok()
            })
        } else {
            None
        };
        Catalog::from_json(json.as_deref())
            .unwrap_or_else(|_| Catalog::from_json(None).expect("valid English dictionary"))
    })
}

pub fn t(key: &'static str) -> &'static str {
    catalog().text(key)
}

pub fn text(key: &'static str, values: &[(&str, String)]) -> String {
    interpolate(t(key), values)
}

fn interpolate(template: &str, values: &[(&str, String)]) -> String {
    let mut output = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        output.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('}') else {
            output.push_str(&rest[start..]);
            return output;
        };
        let end = start + end;
        let key = &rest[start + 1..end];
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == key) {
            output.push_str(value);
        } else {
            output.push_str(&rest[start..=end]);
        }
        rest = &rest[end + 1..];
    }
    output.push_str(rest);
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_dictionary_falls_back_to_english() {
        let catalog =
            Catalog::from_json(Some(r#"{"action.start":"Démarrer","action.pause":""}"#)).unwrap();
        assert_eq!(catalog.text("action.start"), "Démarrer");
        assert_eq!(catalog.text("action.pause"), "Pause");
        assert_eq!(catalog.text("phase.work"), "Work");
        assert_eq!(catalog.text("unknown.key"), "unknown.key");
        assert!(Catalog::from_json(Some("invalid")).is_err());
    }
    #[test]
    fn placeholders_can_be_reordered_and_values_are_literal() {
        assert_eq!(
            interpolate(
                "{time} — {phase}",
                &[("phase", "Work".into()), ("time", "{phase}".into())]
            ),
            "{phase} — Work"
        );
    }
}
