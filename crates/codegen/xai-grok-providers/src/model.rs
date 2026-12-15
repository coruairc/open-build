//! Provider-scoped model definitions (`[[model_providers.<id>.models]]`).
//!
//! A provider model is a catalog entry owned by its provider: the id is the
//! catalog key, the wire `model` defaults to the id, and connection fields
//! are inherited from the provider unless the model sets its own (the shell
//! performs that merge). The registry parser desugars these into the shell's
//! `[model.<id>]` override shape; an explicit `[model.<id>]` always wins.

use std::num::NonZeroU64;

use serde::{Deserialize, Serialize};
use xai_grok_sampling_types::{ApiBackend, AuthScheme, ReasoningEffort, ReasoningEffortOption};

use crate::registry::{ProviderError, RegistryWarning};

/// Routing role tags for a provider-scoped model.
///
/// Parsed and carried here; Phase 11 (routing) consumes them. This crate
/// never routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelRole {
    Fast,
    Strong,
}

impl ModelRole {
    /// Parse a role tag; unknown values are dropped with a warning by the
    /// registry (a routing tag is never worth failing the config).
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "fast" => Some(Self::Fast),
            "strong" => Some(Self::Strong),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Strong => "strong",
        }
    }
}

/// The raw `[[model_providers.<id>.models]]` table, exactly as authored.
/// Unknown fields are fatal: like the provider table, this is a security and
/// billing boundary.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RawProviderModel {
    pub id: Option<String>,
    /// Wire model id; defaults to `id`.
    pub model: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<u64>,
    pub context_windows: Option<Vec<NonZeroU64>>,
    pub max_completion_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub api_backend: Option<ApiBackend>,
    pub auth_scheme: Option<AuthScheme>,
    pub model_family: Option<String>,
    pub agent_type: Option<String>,
    pub hidden: bool,
    pub reasoning_effort: Option<ReasoningEffort>,
    pub reasoning_efforts: Vec<ReasoningEffortOption>,
    pub supports_reasoning_effort: Option<bool>,
    /// Routing role tags (`fast`/`strong`); unknown values warn and drop.
    pub roles: Vec<String>,
    /// Per-model pricing metadata. Phase 11 owns the schema and consumes it;
    /// parsed and carried verbatim, never acted on here.
    pub pricing: Option<toml::Value>,
}

impl RawProviderModel {
    /// Validate and convert into the parsed definition. Unknown role values
    /// become [`RegistryWarning::UnknownRole`] entries.
    pub(crate) fn into_def(
        self,
        provider: &str,
        index: usize,
        warnings: &mut Vec<RegistryWarning>,
    ) -> Result<ProviderModelDef, ProviderError> {
        let Some(id) = self
            .id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
        else {
            return Err(ProviderError::Invalid {
                provider: provider.to_owned(),
                message: format!(
                    "models[{index}]: `id` is required and must be a non-empty string"
                ),
            });
        };
        let model = self
            .model
            .as_deref()
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| id.clone());
        let mut roles = Vec::with_capacity(self.roles.len());
        for value in self.roles {
            match ModelRole::parse(&value) {
                Some(role) => roles.push(role),
                // A routing tag is never worth failing the config for.
                None => warnings.push(RegistryWarning::UnknownRole {
                    provider: provider.to_owned(),
                    model_id: id.clone(),
                    value,
                }),
            }
        }
        Ok(ProviderModelDef {
            id,
            model,
            name: self.name,
            description: self.description,
            context_window: self.context_window,
            context_windows: self.context_windows,
            max_completion_tokens: self.max_completion_tokens,
            temperature: self.temperature,
            top_p: self.top_p,
            api_backend: self.api_backend,
            auth_scheme: self.auth_scheme,
            model_family: self.model_family,
            agent_type: self.agent_type,
            hidden: self.hidden,
            reasoning_effort: self.reasoning_effort,
            reasoning_efforts: self.reasoning_efforts,
            supports_reasoning_effort: self.supports_reasoning_effort,
            roles,
            pricing: self.pricing,
        })
    }
}

/// A parsed, validated provider-scoped model definition.
///
/// No serde: the registry parser normalizes and validates before anything
/// consumes these. `roles` and `pricing` are parsed but not acted on until
/// Phase 11.
#[derive(Clone, Debug, PartialEq)]
pub struct ProviderModelDef {
    /// Catalog key / picker id; never empty.
    pub id: String,
    /// Wire model id sent in requests; defaults to `id`.
    pub model: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub context_window: Option<u64>,
    pub context_windows: Option<Vec<NonZeroU64>>,
    pub max_completion_tokens: Option<u32>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub api_backend: Option<ApiBackend>,
    pub auth_scheme: Option<AuthScheme>,
    pub model_family: Option<String>,
    pub agent_type: Option<String>,
    pub hidden: bool,
    pub reasoning_effort: Option<ReasoningEffort>,
    pub reasoning_efforts: Vec<ReasoningEffortOption>,
    pub supports_reasoning_effort: Option<bool>,
    /// Routing role tags. Phase 11 consumes them; not routed here.
    pub roles: Vec<ModelRole>,
    /// Pricing metadata. Phase 11 owns the schema; carried verbatim.
    pub pricing: Option<toml::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{BUILT_IN_PROVIDER_ID, BuiltInDefaults, parse_registry};

    fn test_defaults() -> BuiltInDefaults {
        BuiltInDefaults {
            provider_id: BUILT_IN_PROVIDER_ID.to_owned(),
            name: "DeepSeek".to_owned(),
            base_url: "https://api.deepseek.com".to_owned(),
            api_base_url: Some("https://api.deepseek.com".to_owned()),
            api_backend: ApiBackend::ChatCompletions,
            env_keys: vec![
                "OPEN_BUILD_API_KEY".to_owned(),
                "DEEPSEEK_API_KEY".to_owned(),
            ],
            saved_key_id: BUILT_IN_PROVIDER_ID.to_owned(),
        }
    }

    fn parse(toml_str: &str) -> Result<crate::Registry, Vec<ProviderError>> {
        let raw: toml::Value = toml::from_str(toml_str).unwrap();
        parse_registry(&raw, test_defaults()).map(|(registry, _)| registry)
    }

    #[test]
    fn provider_model_defaults_wire_model_to_id() {
        let registry = parse(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"

            [[model_providers.gw.models]]
            id = "m1"

            [[model_providers.gw.models]]
            id = "m2"
            model = "wire-m2"
            "#,
        )
        .expect("registry must parse");
        let models = &registry.get("gw").expect("gw provider").models;
        let first = models.first().expect("first model");
        assert_eq!(first.id, "m1");
        assert_eq!(first.model, "m1", "the wire model defaults to the id");
        let second = models.get(1).expect("second model");
        assert_eq!(second.model, "wire-m2");
    }

    #[test]
    fn provider_model_rejects_empty_id() {
        for fixture in [
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            [[model_providers.gw.models]]
            model = "wire"
            "#,
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            [[model_providers.gw.models]]
            id = ""
            "#,
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            [[model_providers.gw.models]]
            id = "   "
            "#,
        ] {
            let errors = parse(fixture).expect_err("a missing/empty id is fatal");
            let rendered = errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            assert!(rendered.contains("gw"), "{rendered}");
            assert!(rendered.contains("id"), "{rendered}");
        }
    }

    #[test]
    fn provider_model_denies_unknown_fields() {
        let errors = parse(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            [[model_providers.gw.models]]
            id = "m1"
            temprature = 0.5
            "#,
        )
        .expect_err("an unknown model field is fatal");
        let rendered = errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(rendered.contains("temprature"), "{rendered}");
    }

    #[test]
    fn provider_model_parses_roles_and_drops_unknown_with_warning() {
        let raw: toml::Value = toml::from_str(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            [[model_providers.gw.models]]
            id = "m1"
            roles = ["fast", "turbo", "strong"]
            "#,
        )
        .unwrap();
        let (registry, warnings) = parse_registry(&raw, test_defaults()).expect("must parse");
        let model = registry
            .get("gw")
            .and_then(|p| p.models.first())
            .expect("model");
        assert_eq!(model.roles, vec![ModelRole::Fast, ModelRole::Strong]);
        assert!(
            warnings.iter().any(|w| matches!(
                w,
                RegistryWarning::UnknownRole { provider, model_id, value }
                    if provider == "gw" && model_id == "m1" && value == "turbo"
            )),
            "the unknown role warns naming the model and value: {warnings:?}"
        );
    }
}
