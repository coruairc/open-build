//! Default model IDs loaded from `default_models.json` at runtime.
//! Edit that JSON file to change them.
//!
//! At runtime each model is resolved from the first of these that is set: CLI flag, ENV var, config.toml, remote settings, these defaults.

#![deny(clippy::indexing_slicing)]

use std::sync::LazyLock;

/// The raw JSON, embedded at compile time.
/// It is `pub` because `xai_grok_shell::models` re-exports it and `agent::config` reads it.
pub const DEFAULT_MODELS_JSON: &str = include_str!("../default_models.json");

#[derive(serde::Deserialize)]
struct DefaultModels {
    default: String,
    /// Falls back to `default` if not specified in JSON.
    web_search: Option<String>,
    /// Falls back to `default` if not specified in JSON.
    image_description: Option<String>,
    /// Falls back to `default` if not specified in JSON.
    session_summary: Option<String>,
    models: Vec<DefaultModelEntry>,
}

#[derive(serde::Deserialize)]
struct DefaultModelEntry {
    model: String,
}

static DEFAULTS: LazyLock<DefaultModels> = LazyLock::new(|| {
    let defaults: DefaultModels = serde_json::from_str(DEFAULT_MODELS_JSON)
        .expect("default_models.json: invalid JSON or missing 'default' field");

    // Baked-in JSON: a mismatch here is a developer error
    let model_ids: Vec<&str> = defaults.models.iter().map(|m| m.model.as_str()).collect();
    assert!(
        model_ids.contains(&defaults.default.as_str()),
        "default_models.json: 'default' is '{}' but 'models' array only has {model_ids:?}",
        defaults.default,
    );

    defaults
});

/// Primary model for coding tasks and general fallback.
pub fn default_model() -> &'static str {
    &DEFAULTS.default
}

/// Model for web search tool synthesis. Falls back to default model.
pub fn default_web_search_model() -> &'static str {
    DEFAULTS.web_search.as_deref().unwrap_or(&DEFAULTS.default)
}

/// Model for image describe. Falls back to default model.
pub fn default_image_description_model() -> &'static str {
    DEFAULTS
        .image_description
        .as_deref()
        .unwrap_or(&DEFAULTS.default)
}

/// Model for session title generation. Falls back to default model.
pub fn default_session_summary_model() -> &'static str {
    DEFAULTS
        .session_summary
        .as_deref()
        .unwrap_or(&DEFAULTS.default)
}

#[cfg(test)]
mod tests {
    use super::DEFAULT_MODELS_JSON;

    /// The catalog's `env_key` order must mirror the credential precedence in
    /// `xai-grok-login` (`OPEN_BUILD_API_KEY` > legacy branded > vendor), because
    /// resolution walks the list in order.
    #[test]
    fn catalog_env_keys_prefer_the_documented_credential_order() {
        let parsed: serde_json::Value = serde_json::from_str(DEFAULT_MODELS_JSON).unwrap();
        let models = parsed["models"].as_array().expect("models array");
        assert!(!models.is_empty());
        for model in models {
            let id = model["id"].as_str().unwrap_or("<unknown>");
            let keys: Vec<&str> = model["env_key"]
                .as_array()
                .expect("env_key array")
                .iter()
                .map(|value| value.as_str().expect("env_key string"))
                .collect();
            assert_eq!(
                keys.first().copied(),
                Some("OPEN_BUILD_API_KEY"),
                "model {id}: the new key must be first: {keys:?}"
            );
            let legacy = keys.iter().position(|key| *key == "DEEPSEEK_BUILD_API_KEY");
            let vendor = keys.iter().position(|key| *key == "DEEPSEEK_API_KEY");
            assert!(
                matches!((legacy, vendor), (Some(legacy), Some(vendor)) if legacy < vendor),
                "model {id}: the legacy branded key must precede the vendor key: {keys:?}"
            );
        }
    }
}
