//! The markdown form format's vocabulary: `packages/forms-core/form-format.json`,
//! embedded at build time and parsed once. The web app reads the same file,
//! so the keys, type names, operators and defaults are written down once.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::Value;

const FORM_FORMAT_JSON: &str = include_str!("../form-format.json");

/// The largest file the import accepts, checked by the caller before it is
/// read. Written out because a `const` cannot be read from the file; a test
/// below holds it to `formMarkdownMaxBytes`.
pub const FORM_MARKDOWN_MAX_BYTES: usize = 102_400;

/// The embedded file, exactly as committed, for the WebAssembly export.
pub fn form_format_json() -> &'static str {
    FORM_FORMAT_JSON
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FormFormat {
    pub form_description_max_length: usize,
    pub max_quiz_points: f64,
    pub max_responses_limit: f64,
    pub import_problem_codes: Vec<String>,
    pub question_keys: Vec<String>,
    pub repeatable_question_keys: Vec<String>,
    pub rating_keys: Vec<String>,
    pub question_type_names: BTreeMap<String, String>,
    pub show_if_operators: Vec<(String, String)>,
    pub settings_keys: Vec<String>,
    pub repeatable_settings: Vec<String>,
    pub form_languages: Vec<String>,
    pub form_layouts: Vec<String>,
    pub form_theme_presets: BTreeMap<String, ThemePreset>,
    pub form_typography_sizes: BTreeMap<String, Vec<f64>>,
    pub default_form_theme: Value,
    pub default_form_settings: Value,
    pub default_form_switches: Value,
    pub default_rating: Value,
    pub default_scale: Value,
    pub star_counts: Vec<f64>,
    pub scale_ends: Vec<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ThemePreset {
    pub accent_color: String,
    pub background_color: String,
}

pub(crate) static FORMAT: LazyLock<FormFormat> =
    LazyLock::new(|| serde_json::from_str(FORM_FORMAT_JSON).expect("form-format.json is valid"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_limit_is_the_files() {
        let file: Value = serde_json::from_str(FORM_FORMAT_JSON).unwrap();
        assert_eq!(
            FORM_MARKDOWN_MAX_BYTES as u64,
            file["formMarkdownMaxBytes"].as_u64().unwrap()
        );
    }

    #[test]
    fn every_typography_role_has_sizes() {
        for role in crate::markdown::settings::ROLES {
            assert!(FORMAT.form_typography_sizes.contains_key(role), "{role}");
        }
        assert_eq!(FORMAT.form_typography_sizes.len(), 3);
    }
}
