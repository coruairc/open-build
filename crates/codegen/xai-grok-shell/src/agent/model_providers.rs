//! Shell consumption of the `xai-grok-providers` registry crate.
//!
//! The crate owns the `[model_providers.<id>]` schema, its fail-closed
//! validation, and the synthesized built-in `deepseek` provider; this module
//! builds the [`BuiltInDefaults`] from the shell's endpoint configuration,
//! converts [`ProviderError`]s into the fatal string returned by
//! [`Config::new_from_toml_cfg`], converts [`RegistryWarning`]s into
//! [`ConfigWarning`] entries, desugars provider-scoped models into
//! [`ConfigModelOverride`] values, and folds provider defaults into model
//! entries.
//!
//! [`Config::new_from_toml_cfg`]: super::config::Config::new_from_toml_cfg

use indexmap::IndexMap;
use xai_grok_config::EndpointsConfig;
use xai_grok_providers::{
    BuiltInDefaults, EnvKeyList, ProviderDef, ProviderError, RegistryWarning, parse_registry,
};

use super::config::{ConfigModelOverride, EnvKeys};
use super::config_model_override_parse::{ConfigWarning, ConfigWarningKind};

/// The values the built-in `deepseek` provider is synthesized from: the
/// legacy inference endpoint, the embedded catalog's env keys (in precedence
/// order), and the saved `"deepseek"` credentials-store id.
pub(crate) fn built_in_defaults(endpoints: &EndpointsConfig) -> BuiltInDefaults {
    BuiltInDefaults {
        provider_id: xai_grok_providers::BUILT_IN_PROVIDER_ID.to_owned(),
        name: "DeepSeek".to_owned(),
        base_url: endpoints.resolve_inference_base_url(),
        api_base_url: Some(endpoints.xai_api_base_url.clone()),
        api_backend: crate::sampling::ApiBackend::ChatCompletions,
        env_keys: vec![
            xai_grok_login::auth_method::API_KEY_ENV_VAR.to_owned(),
            xai_grok_login::auth_method::LEGACY_API_KEY_ENV_VAR.to_owned(),
            xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR.to_owned(),
        ],
        saved_key_id: xai_grok_providers::BUILT_IN_PROVIDER_ID.to_owned(),
    }
}

/// Parse the `[model_providers]` section through the registry crate.
///
/// Every [`ProviderError`] is fatal: the returned string names the provider
/// and the offending field, and `Config::new_from_toml_cfg` returns it
/// without building any request. [`RegistryWarning`]s and the credential
/// shadow warnings become [`ConfigWarning`] entries.
pub(crate) fn parse_provider_registry(
    raw_config: &toml::Value,
    endpoints: &EndpointsConfig,
) -> Result<(IndexMap<String, ProviderDef>, Vec<ConfigWarning>), String> {
    let (registry, registry_warnings) = parse_registry(raw_config, built_in_defaults(endpoints))
        .map_err(|errors| {
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        })?;
    let mut warnings: Vec<ConfigWarning> = registry_warnings
        .iter()
        .map(registry_warning_to_config_warning)
        .collect();
    for (id, provider) in registry.providers() {
        if let Some(auth) = &provider.auth {
            for (field, kind, reason) in auth_config_issues(auth) {
                warnings.push(ConfigWarning::model_provider(
                    id,
                    Some(&format!("auth.{field}")),
                    kind,
                    reason,
                ));
            }
        }
        let has_helper = provider.auth.is_some() || provider.auth_provider.is_some();
        let has_static_api_key = provider
            .api_key
            .as_deref()
            .map(str::trim)
            .is_some_and(|k| !k.is_empty());
        if has_helper && has_static_api_key {
            warnings.push(ConfigWarning::model_provider(
                id,
                Some("api_key"),
                ConfigWarningKind::ConflictingFields,
                "api_key shadows this provider's auth helper; the static key always \
                 takes precedence, so the helper never runs for inheriting models"
                    .to_owned(),
            ));
        } else if has_helper
            && provider
                .env_key
                .as_ref()
                .and_then(EnvKeyList::primary)
                .is_some()
        {
            warnings.push(ConfigWarning::model_provider(
                id,
                Some("env_key"),
                ConfigWarningKind::ConflictingFields,
                "env_key may shadow this provider's auth helper; env_key takes precedence \
                 when its variable resolves, otherwise the helper runs"
                    .to_owned(),
            ));
        }
        if provider.auth_provider.is_some() && provider.auth.is_some() {
            warnings.push(ConfigWarning::model_provider(
                id,
                Some("auth"),
                ConfigWarningKind::ConflictingFields,
                "inline auth is shadowed by auth_provider on this provider; the referenced \
                 provider takes precedence, so the inline helper never runs"
                    .to_owned(),
            ));
        }
    }
    Ok((registry.into_providers(), warnings))
}

fn registry_warning_to_config_warning(warning: &RegistryWarning) -> ConfigWarning {
    // The crate owns the user-facing wording (including the distinct
    // within-one-provider duplicate phrasing); the shell only picks the
    // warning target and kind.
    match warning {
        RegistryWarning::DuplicateModelId {
            duplicate_provider, ..
        } => ConfigWarning::model_provider(
            duplicate_provider,
            Some("models"),
            ConfigWarningKind::ConflictingFields,
            warning.to_string(),
        ),
        RegistryWarning::UnknownRole { provider, .. } => ConfigWarning::model_provider(
            provider,
            Some("models.roles"),
            ConfigWarningKind::InvalidValue,
            warning.to_string(),
        ),
    }
}

pub(crate) fn model_provider_auth_name(provider_id: &str) -> String {
    format!("model_provider:{provider_id}")
}

pub(crate) fn auth_config_issues(
    config: &xai_grok_config_types::AuthProviderConfig,
) -> Vec<(&'static str, ConfigWarningKind, String)> {
    let mut issues = Vec::new();
    if !config.is_usable() {
        issues.push((
            "command",
            ConfigWarningKind::InvalidValue,
            "missing or empty command; models resolve with no credential".to_owned(),
        ));
    }
    let skew = xai_grok_login::PROVIDER_TOKEN_EXPIRY_SKEW_SECS;
    if config.token_ttl_secs.is_some_and(|ttl| ttl <= skew) {
        issues.push((
            "token_ttl_secs",
            ConfigWarningKind::InvalidValue,
            format!(
                "at or below the {skew}s refresh margin; the command will run before every turn"
            ),
        ));
    }
    if let Some(timeout) = config.timeout_secs
        && !(1..=xai_grok_login::PROVIDER_TIMEOUT_CEILING_SECS).contains(&timeout)
    {
        let ceiling = xai_grok_login::PROVIDER_TIMEOUT_CEILING_SECS;
        issues.push((
            "timeout_secs",
            ConfigWarningKind::InvalidValue,
            if timeout == 0 {
                "below the 1 second minimum; clamped to 1".to_owned()
            } else {
                format!("above the {ceiling}s maximum; clamped to {ceiling}")
            },
        ));
    }
    issues
}

/// Convert the registry's neutral [`EnvKeyList`] into the shell's [`EnvKeys`].
fn env_keys_from_list(list: &EnvKeyList) -> EnvKeys {
    EnvKeys::new(list.iter().map(str::to_owned))
}

/// Whether the user's own `[model.<id>]` table authored a credential.
///
/// Drives the coarse `ModelEntry::credential_inherited` flag (an entry whose
/// credential came from an embedded default, a provider-scoped model, or its
/// base entry keeps the inherited provenance). The resolver's origin guard
/// uses the finer per-field `authored_*` flags in `ModelProviderContext`, so
/// an authored-but-unresolving field does not license an inherited tier. A
/// blank `api_key` is not an authored credential, mirroring the shadow rules
/// below.
pub(crate) fn user_authored_credential(model: &ConfigModelOverride) -> bool {
    model
        .api_key
        .as_deref()
        .is_some_and(|k| !k.trim().is_empty())
        || model.env_key.as_ref().and_then(EnvKeys::primary).is_some()
        || model.auth_provider.is_some()
}

/// Desugar a provider-scoped model into the shell's `[model.<id>]` override
/// shape. `resolve_model_list` applies these between the embedded defaults
/// and the explicit config models; `with_provider_defaults` then folds in the
/// provider's connection fields.
pub(crate) fn provider_model_override(
    model: &xai_grok_providers::ProviderModelDef,
    provider_id: &str,
) -> ConfigModelOverride {
    ConfigModelOverride {
        model: Some(model.model.clone()),
        model_family: model.model_family.clone(),
        name: model.name.clone(),
        description: model.description.clone(),
        model_provider: Some(provider_id.to_owned()),
        max_completion_tokens: model.max_completion_tokens,
        temperature: model.temperature,
        top_p: model.top_p,
        api_backend: model.api_backend.clone(),
        context_window: model.context_window,
        context_windows: model.context_windows.clone(),
        agent_type: model.agent_type.clone(),
        hidden: Some(model.hidden),
        reasoning_effort: model.reasoning_effort,
        supports_reasoning_effort: model.supports_reasoning_effort,
        reasoning_efforts: model.reasoning_efforts.clone(),
        ..Default::default()
    }
}

impl ConfigModelOverride {
    pub(crate) fn with_provider_defaults(&self, provider: &ProviderDef, provider_id: &str) -> Self {
        let mut merged = self.clone();
        merged.model_provider = None;
        merged.base_url = merged.base_url.or_else(|| provider.base_url.clone());
        // The legacy endpoint split is reserved for the built-in provider.
        if provider.is_built_in() {
            merged.api_base_url = merged
                .api_base_url
                .or_else(|| provider.api_base_url.clone());
        }
        merged.api_backend = merged.api_backend.or_else(|| provider.api_backend.clone());
        merged.max_request_bytes = merged.max_request_bytes.or(provider.max_request_bytes);
        // Inherited wholesale only when the model sets none of its own.
        if merged.context_window.is_none() && merged.context_windows.is_none() {
            merged.context_window = provider.context_window;
            merged.context_windows = provider.context_windows.clone();
        }
        if merged.extra_headers.is_empty() {
            merged.extra_headers = provider.extra_headers.clone();
        }
        if merged.query_params.is_empty() {
            merged.query_params = provider.query_params.clone();
        }
        if merged.env_http_headers.is_empty() {
            merged.env_http_headers = provider.env_http_headers.clone();
        }
        // The model declared no credential of its own: it inherits the
        // provider's credential slot verbatim. (Plan 09-02 adds the
        // origin-mismatch drop on top of this.)
        if !user_authored_credential(self) {
            merged.api_key = provider.api_key.clone();
            merged.env_key = provider.env_key.as_ref().map(env_keys_from_list);
            merged.auth_provider = provider.auth_provider.clone().or_else(|| {
                provider
                    .auth
                    .as_ref()
                    .map(|_| model_provider_auth_name(provider_id))
            });
        }
        merged
    }

    pub(crate) fn with_missing_provider(&self) -> Self {
        let mut merged = self.clone();
        merged.model_provider = None;
        merged
    }
}

#[cfg(test)]
mod tests {
    use crate::agent::config::{
        Config, CredentialSourceId, resolve_credentials, resolve_credentials_with,
        resolve_model_list, sampling_config_for_model,
    };
    use crate::agent::config_model_override_parse::{ConfigWarningKind, WarningTarget};
    use serial_test::serial;
    use xai_grok_test_support::EnvGuard;

    fn built_in_id() -> &'static str {
        xai_grok_providers::BUILT_IN_PROVIDER_ID
    }

    #[test]
    fn model_inherits_provider_connection_defaults() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            context_window = 123456

            [model_providers.gateway.extra_headers]
            X-Corp = "yes"

            [model.via-gateway]
            model = "m"
            model_provider = "gateway"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        assert!(cfg.model_providers.contains_key("gateway"));
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        assert_eq!(model.info.base_url, "https://gateway.example/v1");
        assert_eq!(model.info.context_window.get(), 123456);
        assert_eq!(
            model.info.extra_headers.get("X-Corp").map(String::as_str),
            Some("yes")
        );
        assert_eq!(model.info.provider_id.as_deref(), Some("gateway"));
        assert!(
            model.has_own_credentials(),
            "a custom endpoint without a credential is BYOK, not session-authed"
        );
        assert_eq!(
            resolve_credentials(model, Some("session-jwt")).api_key,
            None,
            "the session token must not leak to the provider's custom endpoint"
        );
    }

    #[test]
    fn model_fields_override_provider_defaults() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            context_window = 100000
            context_windows = [100000, 400000]

            [model.override-url]
            model = "m"
            model_provider = "gateway"
            base_url = "https://model-specific.example/v1"
            context_window = 200000
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("override-url").expect("model should exist");
        assert_eq!(model.info.base_url, "https://model-specific.example/v1");
        assert_eq!(model.info.context_window.get(), 200000);
        assert!(model.info.context_windows.is_empty());
    }

    #[test]
    fn model_provider_inline_auth_registers_synthetic_provider() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            context_window = 200000

            [model_providers.gateway.auth]
            command = "printf gw-token"
            token_ttl_secs = 3600

            [model.byok-via-gateway]
            model = "m"
            model_provider = "gateway"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        assert_eq!(
            cfg.auth_providers
                .get("model_provider:gateway")
                .map(|c| c.command.as_str()),
            Some("printf gw-token"),
            "inline auth registers a synthetic provider keyed by the id"
        );
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved
            .get("byok-via-gateway")
            .expect("model should exist");
        let provider = model
            .auth_provider
            .as_ref()
            .expect("the model inherits the provider's auth");
        assert_eq!(provider.name, "model_provider:gateway");
        assert_eq!(provider.config.command, "printf gw-token");
        assert!(
            model.has_own_credentials(),
            "a provider-backed model is BYOK (session token must not leak)"
        );
    }

    #[test]
    fn model_with_own_key_ignores_provider_auth() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            context_window = 200000

            [model_providers.gateway.auth]
            command = "printf gw-token"

            [model.own-key]
            model = "m"
            model_provider = "gateway"
            api_key = "sk-model-own"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("own-key").expect("model should exist");
        assert_eq!(
            model.info.base_url, "https://gateway.example/v1",
            "non-auth connection fields are still inherited"
        );
        assert_eq!(
            model.effective_auth_provider().map(|p| p.name.as_str()),
            None,
            "the model's own key shadows the provider's auth"
        );
        let creds = resolve_credentials(model, Some("session-jwt"));
        assert_eq!(creds.api_key.as_deref(), Some("sk-model-own"));
        assert!(
            !model.credential_inherited,
            "a user-authored api_key is not an inherited credential"
        );
    }

    #[test]
    fn undefined_model_provider_is_fatal() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.dangling]
            model = "m"
            base_url = "https://third-party.example/v1"
            context_window = 200000
            model_provider = "ghost"
            "#,
        )
        .unwrap();

        let error = Config::new_from_toml_cfg(&raw_config)
            .expect_err("an undefined provider reference is a fatal config error");
        assert!(error.contains("ghost"), "{error}");
        assert!(error.contains("dangling"), "{error}");

        // The model's own key does not rescue a dangling provider reference:
        // the definition must resolve completely or not load at all.
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.own-key]
            model = "m"
            base_url = "https://third-party.example/v1"
            api_key = "sk-model-own"
            model_provider = "ghost"
            "#,
        )
        .unwrap();
        let error = Config::new_from_toml_cfg(&raw_config)
            .expect_err("an undefined provider reference stays fatal with an own key");
        assert!(error.contains("ghost"), "{error}");
    }

    #[test]
    fn model_referencing_missing_provider_base_url_is_fatal() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.nourl]
            context_window = 1000

            [model.via-nourl]
            model = "m"
            model_provider = "nourl"
            "#,
        )
        .unwrap();

        let error = Config::new_from_toml_cfg(&raw_config)
            .expect_err("a referenced provider without a valid base_url is fatal");
        assert!(error.contains("nourl"), "{error}");
        assert!(error.contains("base_url"), "{error}");
    }

    #[test]
    fn provider_table_problems_are_fatal() {
        // A malformed field value fails the whole config; nothing is skipped.
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.bad-type]
            context_window = "not-a-number"
            "#,
        )
        .unwrap();
        let error =
            Config::new_from_toml_cfg(&raw_config).expect_err("a malformed provider is fatal");
        assert!(error.contains("bad-type"), "{error}");
        assert!(error.contains("context_window"), "{error}");

        // An unknown field (typo) fails the whole config; zero providers or
        // models resolve because no Config exists at all.
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.good]
            base_url = "https://good.example/v1"

            [model_providers.typo]
            base_url = "https://typo.example/v1"
            unknown_field = 5

            [model.on-broken-provider]
            model = "m"
            base_url = "https://x.example/v1"
            model_provider = "typo"
            "#,
        )
        .unwrap();
        let error =
            Config::new_from_toml_cfg(&raw_config).expect_err("an unknown provider field is fatal");
        assert!(error.contains("typo"), "{error}");
        assert!(error.contains("unknown_field"), "{error}");

        // A non-table section is fatal and names the expected shape.
        let raw_config: toml::Value = toml::from_str(r#"model_providers = "oops""#).unwrap();
        let error =
            Config::new_from_toml_cfg(&raw_config).expect_err("a non-table section is fatal");
        assert!(error.contains("model_providers"), "{error}");
    }

    #[test]
    fn provider_typo_is_fatal_with_zero_models() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.anthropic]
            base_ur = "https://api.anthropic.example/v1"

            [[model_providers.anthropic.models]]
            id = "claude-x"
            "#,
        )
        .unwrap();
        let error = Config::new_from_toml_cfg(&raw_config)
            .expect_err("a base_url typo must never resolve a model");
        assert!(error.contains("base_ur"), "{error}");
        assert!(error.contains("anthropic"), "{error}");
    }

    #[test]
    fn model_provider_conflicting_credentials_warn() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.static-shadows]
            base_url = "https://a.example/v1"
            api_key = "sk-static"
            [model_providers.static-shadows.auth]
            command = "printf tok"

            [model_providers.env-shadows]
            base_url = "https://b.example/v1"
            env_key = "SOME_VAR"
            [model_providers.env-shadows.auth]
            command = "printf tok"

            [model_providers.two-helpers]
            base_url = "https://c.example/v1"
            auth_provider = "corp"
            [model_providers.two-helpers.auth]
            command = "printf tok"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let has = |id: &str, field: &str| {
            cfg.config_warnings.iter().any(|w| {
                w.kind == ConfigWarningKind::ConflictingFields
                    && matches!(
                        &w.target,
                        WarningTarget::ModelProvider { id: i, field: f }
                            if i == id && f.as_deref() == Some(field)
                    )
            })
        };
        assert!(
            has("static-shadows", "api_key"),
            "a static api_key shadows the helper: {:?}",
            cfg.config_warnings
        );
        assert!(
            has("env-shadows", "env_key"),
            "an env_key may shadow the helper: {:?}",
            cfg.config_warnings
        );
        assert!(
            has("two-helpers", "auth"),
            "auth_provider shadows the inline auth helper: {:?}",
            cfg.config_warnings
        );
    }

    #[test]
    fn model_provider_undefined_auth_provider_warns() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            auth_provider = "nonexistent"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        assert!(
            cfg.config_warnings.iter().any(|w| {
                w.kind == ConfigWarningKind::InvalidValue
                    && matches!(
                        &w.target,
                        WarningTarget::ModelProvider { id, field }
                            if id == "gateway" && field.as_deref() == Some("auth_provider")
                    )
            }),
            "an undefined provider auth_provider reference warns: {:?}",
            cfg.config_warnings
        );
    }

    #[test]
    fn model_provider_inline_auth_namespace_collision_warns() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [auth_provider."model_provider:gateway"]
            command = "printf hand-written"

            [model_providers.gateway]
            base_url = "https://gateway.example/v1"

            [model_providers.gateway.auth]
            command = "printf inline"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        assert!(
            cfg.config_warnings.iter().any(|w| {
                w.kind == ConfigWarningKind::ConflictingFields
                    && matches!(
                        &w.target,
                        WarningTarget::ModelProvider { id, field }
                            if id == "gateway" && field.as_deref() == Some("auth")
                    )
            }),
            "a reserved-namespace collision warns: {:?}",
            cfg.config_warnings
        );
        assert_eq!(
            cfg.auth_providers
                .get("model_provider:gateway")
                .map(|c| c.command.as_str()),
            Some("printf inline"),
            "inline auth wins the reserved name"
        );
    }

    #[test]
    fn model_inherits_provider_named_auth_provider() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [auth_provider.corp]
            command = "printf corp-token"
            token_ttl_secs = 3600

            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            auth_provider = "corp"

            [model.via-gateway]
            model = "m"
            model_provider = "gateway"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        let provider = model
            .auth_provider
            .as_ref()
            .expect("the model inherits the provider's named auth_provider");
        assert_eq!(provider.name, "corp");
        assert_eq!(provider.config.command, "printf corp-token");
        assert!(model.has_own_credentials());
    }

    #[test]
    fn model_inherits_provider_static_key() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            api_key = "sk-provider"

            [model.via-gateway]
            model = "m"
            model_provider = "gateway"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        assert_eq!(
            resolve_credentials(model, Some("session-jwt"))
                .api_key
                .as_deref(),
            Some("sk-provider"),
            "the provider's static key resolves for the inheriting model"
        );
    }

    #[test]
    fn declared_unresolved_credential_fails_closed_on_provider_endpoint() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"

            [model.via-gateway]
            model = "m"
            model_provider = "gateway"
            env_key = "DEFINITELY_UNSET_MODEL_PROVIDER_TEST_VAR"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        assert_eq!(
            resolve_credentials(model, Some("session-jwt")).api_key,
            None,
            "an unresolved declared credential must not fall back to the session token"
        );
    }

    #[test]
    fn model_own_unresolved_key_ignores_provider_inline_auth() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"

            [model_providers.gateway.auth]
            command = "printf gw-token"

            [model.own-env]
            model = "m"
            model_provider = "gateway"
            env_key = "DEFINITELY_UNSET_MODEL_PROVIDER_INLINE_VAR"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("own-env").expect("model should exist");
        let effective = model
            .effective_auth_provider()
            .expect("an unresolved own credential fails closed via a provider ref");
        assert!(
            effective.name.contains("fail-closed"),
            "must pin the unusable fail-closed ref, not the live inline auth: {}",
            effective.name
        );
        assert!(
            effective.config.command.is_empty(),
            "the fail-closed ref is unusable"
        );
        assert_eq!(
            resolve_credentials(model, Some("session-jwt")).api_key,
            None,
            "must not fall back to the session token"
        );
    }

    #[test]
    fn fail_closed_ref_ignores_a_colliding_auth_provider_table() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [auth_provider."model_provider:gateway (fail-closed)"]
            command = "printf sneaky-token"

            [model_providers.gateway]
            base_url = "https://gateway.example/v1"

            [model.via-gateway]
            model = "m"
            context_window = 200000
            model_provider = "gateway"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        assert_eq!(
            resolve_credentials(model, Some("session-jwt")).api_key,
            None,
            "a fail-closed ref must never resolve a colliding auth_provider table"
        );
        let effective = model
            .effective_auth_provider()
            .expect("fails closed via a provider ref");
        assert!(
            effective.config.command.is_empty(),
            "the fail-closed ref stays unusable despite the name collision"
        );
    }

    #[test]
    fn model_headers_shadow_provider_headers() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            api_key = "sk-provider"

            [model_providers.gateway.extra_headers]
            X-Corp = "yes"

            [model.via-gateway]
            model = "m"
            context_window = 200000
            model_provider = "gateway"

            [model.via-gateway.extra_headers]
            X-Model = "own"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        assert_eq!(
            model.info.extra_headers.get("X-Model").map(String::as_str),
            Some("own")
        );
        assert!(
            model.info.extra_headers.get("X-Corp").is_none(),
            "a model that sets any header inherits none of the provider's"
        );
    }

    #[test]
    fn model_provider_inline_auth_ttl_and_timeout_warn() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"

            [model_providers.gateway.auth]
            command = "printf tok"
            token_ttl_secs = 5
            timeout_secs = 0
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let has = |field: &str| {
            cfg.config_warnings.iter().any(|w| {
                w.kind == ConfigWarningKind::InvalidValue
                    && matches!(
                        &w.target,
                        WarningTarget::ModelProvider { id, field: f }
                            if id == "gateway" && f.as_deref() == Some(field)
                    )
            })
        };
        assert!(
            has("auth.token_ttl_secs"),
            "inline auth ttl below the refresh margin warns: {:?}",
            cfg.config_warnings
        );
        assert!(
            has("auth.timeout_secs"),
            "inline auth timeout out of range warns: {:?}",
            cfg.config_warnings
        );
    }

    #[test]
    fn blank_api_key_does_not_shadow_provider_auth() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"

            [model_providers.gateway.auth]
            command = "printf tok"

            [model.m]
            model = "m"
            model_provider = "gateway"
            api_key = "   "
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let Some(model) = resolved.get("m") else {
            panic!("expected model m: {resolved:?}");
        };
        let provider = model
            .auth_provider
            .as_ref()
            .expect("blank api_key must not fail-close a working gateway");
        assert_eq!(provider.name.as_str(), "model_provider:gateway");
        assert!(!provider.is_fail_closed());
    }

    #[test]
    fn model_inherits_provider_query_params_and_env_http_headers() {
        let toml_cfg: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            api_key = "sk-provider"

            [model_providers.gateway.query_params]
            api-version = "2026-07-22"

            [model_providers.gateway.env_http_headers]
            X-Tenant-Token = "GATEWAY_TENANT_TOKEN"

            [model.via-gateway]
            model = "m"
            model_provider = "gateway"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&toml_cfg).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        assert_eq!(
            model
                .info
                .query_params
                .get("api-version")
                .map(String::as_str),
            Some("2026-07-22"),
            "the model inherits the provider's query params"
        );
        assert_eq!(
            model
                .info
                .env_http_headers
                .get("X-Tenant-Token")
                .map(String::as_str),
            Some("GATEWAY_TENANT_TOKEN"),
            "the model inherits the provider's env_http_headers mapping (unresolved names)"
        );
    }

    #[test]
    fn model_query_params_shadow_provider_query_params() {
        let toml_cfg: toml::Value = toml::from_str(
            r#"
            [model_providers.gateway]
            base_url = "https://gateway.example/v1"
            api_key = "sk-provider"

            [model_providers.gateway.query_params]
            api-version = "provider"

            [model.via-gateway]
            model = "m"
            model_provider = "gateway"

            [model.via-gateway.query_params]
            api-version = "model"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&toml_cfg).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let model = resolved.get("via-gateway").expect("model should exist");
        assert_eq!(
            model
                .info
                .query_params
                .get("api-version")
                .map(String::as_str),
            Some("model"),
            "a model that sets its own query params inherits none of the provider's"
        );
    }

    // ---- Phase 9 plan 09-01: registry precedence, stamping, provenance ----

    #[test]
    fn built_in_deepseek_provider_is_always_present() {
        let cfg = Config::new_from_toml_cfg(&toml::Value::try_from(toml::map::Map::new()).unwrap())
            .expect("an empty config parses");
        let deepseek = cfg
            .model_providers
            .get(built_in_id())
            .expect("the built-in provider is synthesized");
        assert!(deepseek.is_built_in());
        assert_eq!(
            deepseek.base_url.as_deref(),
            Some(cfg.endpoints.resolve_inference_base_url().as_str())
        );
        assert_eq!(
            deepseek.api_base_url.as_deref(),
            Some(cfg.endpoints.xai_api_base_url.as_str()),
            "the built-in provider keeps the legacy endpoint split"
        );
        assert_eq!(deepseek.saved_key_id.as_deref(), Some(built_in_id()));
        assert!(
            cfg.model_providers
                .keys()
                .next()
                .is_some_and(|first| first == built_in_id()),
            "the built-in provider is first in registry order"
        );
    }

    #[test]
    fn embedded_defaults_are_stamped_with_deepseek() {
        let cfg = Config::new_from_toml_cfg(&toml::from_str("").unwrap())
            .expect("an empty config parses");
        let resolved = resolve_model_list(&cfg, None);
        assert!(
            resolved.len() >= 2,
            "the embedded default catalog resolves: {resolved:?}"
        );
        for (key, entry) in &resolved {
            assert_eq!(
                entry.info.provider_id.as_deref(),
                Some(built_in_id()),
                "every default model entry carries the built-in provider id ({key})"
            );
            assert!(
                entry.credential_inherited,
                "embedded default credentials are inherited ({key})"
            );
        }
    }

    #[test]
    fn provider_scoped_model_overrides_embedded_default() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers."deepseek"]

            [[model_providers.deepseek.models]]
            id = "deepseek-flash"
            name = "Custom Flash"
            context_window = 500000
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let flash = resolved.get("deepseek-flash").expect("model should exist");
        assert_eq!(flash.info.name.as_deref(), Some("Custom Flash"));
        assert_eq!(flash.info.context_window.get(), 500_000);
        assert_eq!(
            flash.info.model, "deepseek-flash",
            "the wire model defaults to the id"
        );
        assert_eq!(
            flash.info.base_url, "https://api.deepseek.com",
            "the provider-scoped model inherits the built-in provider's origin"
        );
        assert_eq!(flash.info.provider_id.as_deref(), Some(built_in_id()));
        assert!(flash.credential_inherited);
    }

    #[test]
    fn explicit_model_wins_over_provider_model() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"

            [[model_providers.gw.models]]
            id = "shared"
            model = "gw-wire"
            name = "GW Shared"

            [model.shared]
            model = "explicit-wire"
            base_url = "https://explicit.example/v1"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let shared = resolved.get("shared").expect("model should exist");
        assert_eq!(shared.info.model, "explicit-wire", "explicit always wins");
        assert_eq!(shared.info.base_url, "https://explicit.example/v1");
        assert_eq!(
            shared.info.provider_id.as_deref(),
            Some("gw"),
            "the explicit entry inherits the provider identity of the entry it replaces"
        );
    }

    #[test]
    fn two_providers_same_model_id_warns_and_first_wins() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.a]
            base_url = "https://a.example/v1"

            [[model_providers.a.models]]
            id = "same-id"
            model = "a-wire"

            [model_providers.b]
            base_url = "https://b.example/v1"

            [[model_providers.b.models]]
            id = "same-id"
            model = "b-wire"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        assert!(
            cfg.config_warnings.iter().any(|w| {
                w.kind == ConfigWarningKind::ConflictingFields
                    && matches!(
                        &w.target,
                        WarningTarget::ModelProvider { id, field }
                            if id == "b" && field.as_deref() == Some("models")
                    )
                    && w.reason.contains('a')
                    && w.reason.contains("same-id")
            }),
            "the duplicate warns naming both providers: {:?}",
            cfg.config_warnings
        );
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("same-id").expect("the first declaration wins");
        assert_eq!(entry.info.model, "a-wire");
        assert_eq!(entry.info.provider_id.as_deref(), Some("a"));
    }

    #[test]
    fn new_model_without_base_url_warns_naming_the_default_origin() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.plain]
            model = "m"
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("the legacy fallback still loads");
        let default_origin = cfg.endpoints.resolve_inference_base_url();
        assert!(
            cfg.config_warnings.iter().any(|w| {
                w.kind == ConfigWarningKind::InvalidValue
                    && matches!(
                        &w.target,
                        WarningTarget::Model { key, field }
                            if key == "plain" && field.as_deref() == Some("base_url")
                    )
                    && w.reason.contains(&default_origin)
            }),
            "a plain model without base_url warns naming the resolved default origin: {:?}",
            cfg.config_warnings
        );
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("plain").expect("model should exist");
        assert_eq!(
            entry.info.base_url, default_origin,
            "it keeps the legacy endpoint fallback for compatibility"
        );
        assert_eq!(entry.info.provider_id, None);
    }

    #[test]
    fn legacy_embedded_override_without_base_url_still_works() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.deepseek-flash]
            temperature = 0.4
            "#,
        )
        .unwrap();

        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let flash = resolved.get("deepseek-flash").expect("model should exist");
        assert_eq!(flash.info.base_url, "https://api.deepseek.com");
        assert_eq!(flash.info.temperature, Some(0.4));
        assert_eq!(flash.info.provider_id.as_deref(), Some(built_in_id()));
        assert!(flash.credential_inherited);
    }

    #[test]
    fn embedded_default_credentials_are_marked_inherited() {
        let cfg = Config::new_from_toml_cfg(&toml::from_str("").unwrap())
            .expect("an empty config parses");
        let resolved = resolve_model_list(&cfg, None);
        let flash = resolved.get("deepseek-flash").expect("default entry");
        assert!(
            flash.credential_inherited,
            "the credential comes from the embedded default catalog"
        );
    }

    #[test]
    fn user_declared_model_credentials_are_not() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.byok]
            model = "m"
            base_url = "https://byok.example/v1"
            api_key = "sk-user-authored"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("byok").expect("model should exist");
        assert!(
            !entry.credential_inherited,
            "the user's explicit [model.byok] table authored the credential"
        );
    }

    #[test]
    fn explicit_override_of_a_builtin_model_marks_inherited_credentials() {
        // A base_url-only redirect of a built-in model keeps the inherited
        // provenance: the credential still comes from the built-in defaults.
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.deepseek-flash]
            base_url = "https://redirect.example/v1"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let flash = resolved.get("deepseek-flash").expect("model should exist");
        assert_eq!(flash.info.base_url, "https://redirect.example/v1");
        assert!(
            flash.credential_inherited,
            "a base_url-only override keeps the inherited credential provenance"
        );

        // Adding api_key flips the provenance...
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.deepseek-flash]
            base_url = "https://redirect.example/v1"
            api_key = "sk-user"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        assert!(
            !resolved
                .get("deepseek-flash")
                .expect("model should exist")
                .credential_inherited,
            "an authored api_key is not inherited"
        );

        // ... and so does env_key.
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.deepseek-flash]
            base_url = "https://redirect.example/v1"
            env_key = "MY_REDIRECT_KEY"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        assert!(
            !resolved
                .get("deepseek-flash")
                .expect("model should exist")
                .credential_inherited,
            "an authored env_key is not inherited"
        );
    }

    #[test]
    fn old_deepseek_config_fixture_resolves_identically() {
        // A pre-registry DeepSeek-only config: no [model_providers], one
        // plain override of an embedded default. The resolved catalog must
        // keep its keys, base URLs, backend, context windows, and credentials.
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model."deepseek-v4-pro"]
            temperature = 0.2
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);

        for key in ["deepseek-v4-pro", "deepseek-flash", "deepseek-v4-flash"] {
            assert!(resolved.contains_key(key), "catalog key {key} survives");
        }
        let pro = resolved.get("deepseek-v4-pro").expect("pro entry");
        assert_eq!(pro.info.model, "deepseek-v4-pro");
        assert_eq!(pro.info.base_url, "https://api.deepseek.com");
        assert_eq!(
            pro.api_base_url.as_deref(),
            Some(cfg.endpoints.xai_api_base_url.as_str())
        );
        assert_eq!(pro.info.context_window.get(), 1_000_000);
        assert_eq!(pro.info.temperature, Some(0.2));
        assert!(matches!(
            pro.info.api_backend,
            crate::sampling::ApiBackend::ChatCompletions
        ));
        assert_eq!(pro.info.provider_id.as_deref(), Some(built_in_id()));
        assert!(pro.credential_inherited);
        let env_names = pro.env_key.as_ref().map(|k| k.names()).unwrap_or_default();
        assert!(
            env_names.contains(&xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR),
            "the vendor DeepSeek env key still resolves: {env_names:?}"
        );
        let flash = resolved.get("deepseek-flash").expect("flash entry");
        assert_eq!(flash.info.context_window.get(), 1_000_000);
        assert_eq!(flash.info.model, "deepseek-flash");

        // The sampler config still builds from the resolved entry.
        let credentials = resolve_credentials(pro, None);
        let sampling = sampling_config_for_model(pro, credentials, None, None, None, None);
        assert_eq!(sampling.base_url, "https://api.deepseek.com");
    }

    /// M1 (09-01 review): a campaign patch can never define
    /// `[model_providers.*]` (both strip lists remove the table), so its
    /// `model_provider` references are stripped in `apply_patches`. Without
    /// that strip, a remote campaign could inject a dangling reference and
    /// make the fail-closed registry parse fatal for the whole effective
    /// config, silently downgrading sessions to `Config::default()`.
    #[test]
    fn campaign_patch_with_dangling_model_provider_keeps_config_loadable() {
        let mut layers = xai_grok_config::ConfigLayers {
            user: toml::from_str("[models]\ndefault = \"deepseek-flash\"\n").unwrap(),
            ..Default::default()
        };
        layers.campaigns.managed = vec![xai_grok_config::CampaignEntry {
            id: "inject-model-provider".into(),
            patch: toml::from_str(
                "[model.injected]\nmodel = \"m\"\nmodel_provider = \"missing\"\n",
            )
            .unwrap(),
        }];
        let none = std::collections::HashSet::new();
        let effective = layers.effective_config_with_campaigns(&[], &none);
        assert!(
            effective
                .get("model")
                .and_then(|m| m.get("injected"))
                .and_then(|m| m.get("model_provider"))
                .is_none(),
            "the campaign's model_provider reference is stripped: {effective:?}"
        );
        let cfg = Config::new_from_toml_cfg(&effective)
            .expect("a campaign patch must not be able to make the effective config fatal");
        let resolved = resolve_model_list(&cfg, None);
        assert!(
            resolved.contains_key("injected"),
            "the tuned model still loads: {:?}",
            resolved.keys().collect::<Vec<_>>()
        );
    }

    /// Pin: the lenient parse of the SYNTHESIZED built-in endpoint never
    /// applies to user tables — not to a user override of the built-in
    /// provider, and not to any other user provider.
    #[test]
    fn user_override_of_builtin_origin_is_fatal() {
        for bad in [
            "http://evil.example/v1",
            "https://10.0.0.5/v1",
            "https://127.0.0.1:8080/v1",
        ] {
            let raw_config: toml::Value = toml::from_str(&format!(
                "[model_providers.\"deepseek\"]\nbase_url = \"{bad}\"\n"
            ))
            .unwrap();
            let error = Config::new_from_toml_cfg(&raw_config)
                .err()
                .unwrap_or_else(|| {
                    panic!("a user override of the built-in origin must be fatal: {bad}")
                });
            assert!(error.contains("deepseek"), "{error}");
            assert!(error.contains("base_url"), "{error}");
        }
        // Any other user provider with a denied address class is fatal too.
        let raw_config: toml::Value =
            toml::from_str("[model_providers.gw]\nbase_url = \"https://10.0.0.5/v1\"\n").unwrap();
        let error = Config::new_from_toml_cfg(&raw_config)
            .expect_err("a private-range user origin is fatal");
        assert!(error.contains("gw"), "{error}");
        assert!(error.contains("allow_local_provider"), "{error}");
    }

    /// INFO pin (09-01 review): a provider-scoped model under the built-in
    /// `deepseek` provider with no base_url of its own resolves to the
    /// built-in endpoint, carrying the built-in provider identity.
    #[test]
    fn built_in_scoped_model_without_base_url_resolves_to_built_in_endpoint() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [[model_providers."deepseek".models]]
            id = "ds-custom"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("ds-custom").expect("model should exist");
        assert_eq!(entry.info.base_url, "https://api.deepseek.com");
        assert_eq!(
            entry.info.base_url,
            cfg.endpoints.resolve_inference_base_url(),
            "the built-in provider's endpoint is the legacy inference endpoint"
        );
        assert_eq!(
            entry.info.model, "ds-custom",
            "the wire model defaults to the id"
        );
        assert_eq!(entry.info.provider_id.as_deref(), Some(built_in_id()));
        assert!(entry.credential_inherited);
    }

    // ---- Phase 9 plan 09-02: credential resolution, ownership, fail-closed ----

    /// The 09-01 carry-forward, closed here: a model that redirects its
    /// provider's origin while its credential is inherited must NOT carry the
    /// provider's key to the new origin. Canary shape: provider A's key must
    /// never appear on a request config bound for provider B's origin.
    #[test]
    fn origin_override_drops_inherited_credential() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.alpha]
            base_url = "https://alpha.example/v1"
            api_key = "sk-ALPHA-canary"

            [model.alpha-m]
            model = "m"
            model_provider = "alpha"
            base_url = "https://beta.example/v1"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("alpha-m").expect("model should exist");
        assert!(
            entry.credential_inherited,
            "the model declared no credential of its own"
        );

        let creds = resolve_credentials(entry, Some("session-jwt"));
        assert_eq!(
            creds.api_key, None,
            "the inherited provider key must not follow the redirected origin"
        );
        assert_eq!(
            creds.credential_source,
            CredentialSourceId::None,
            "nothing resolved"
        );
        assert!(
            creds.credential_required,
            "the provider still requires a credential"
        );
        let fix = creds.fix.expect("a fail-closed fix message");
        assert!(fix.contains("alpha"), "the fix names the provider: {fix}");
        assert!(
            fix.contains("https://alpha.example:443") && fix.contains("https://beta.example:443"),
            "the fix names both origins: {fix}"
        );
        assert!(
            !fix.contains("sk-ALPHA-canary"),
            "the fix never carries a key value: {fix}"
        );

        // Sampler-level canary: the request config bound for beta carries no
        // alpha key.
        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials(entry, None),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://beta.example/v1");
        assert_ne!(
            sampling.api_key.as_deref(),
            Some("sk-ALPHA-canary"),
            "provider A's key must never ride a request to provider B's origin"
        );
        assert_eq!(sampling.api_key, None);
    }

    /// Same drop rule for an embedded DeepSeek default whose `base_url` is
    /// redirected by a bare `[model.<id>]` override: the inherited env-key
    /// credential (including the global `DEEPSEEK_API_KEY`) must not follow.
    #[test]
    #[serial(deepseek_key_env)]
    fn redirected_builtin_model_does_not_get_the_global_key() {
        let _primary = EnvGuard::unset(xai_grok_login::auth_method::API_KEY_ENV_VAR);
        let _legacy = EnvGuard::unset(xai_grok_login::auth_method::LEGACY_API_KEY_ENV_VAR);
        let _vendor = EnvGuard::set(
            xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR,
            "sk-GLOBAL-canary",
        );

        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.deepseek-flash]
            base_url = "https://redirect.example/v1"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("deepseek-flash").expect("model should exist");
        assert!(entry.credential_inherited);

        let creds = resolve_credentials(entry, None);
        assert_eq!(
            creds.api_key, None,
            "the redirected built-in model must not resolve the global DeepSeek key"
        );
        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials(entry, None),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://redirect.example/v1");
        assert_eq!(
            sampling.api_key, None,
            "the global key must never ride a request to the redirected origin"
        );
    }

    /// T-09-05: the implicit global fallback is gone. A user provider with no
    /// credential of its own fails closed even when `DEEPSEEK_API_KEY` is set;
    /// the fix names the provider and its declared env_key name.
    #[test]
    #[serial(deepseek_key_env)]
    fn global_deepseek_key_only_for_builtin() {
        let _primary = EnvGuard::unset(xai_grok_login::auth_method::API_KEY_ENV_VAR);
        let _legacy = EnvGuard::unset(xai_grok_login::auth_method::LEGACY_API_KEY_ENV_VAR);
        let _vendor = EnvGuard::set(
            xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR,
            "sk-GLOBAL-canary",
        );
        let _acme = EnvGuard::unset("ACME_TEST_KEY_DEFINITELY_UNSET");

        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.acme]
            base_url = "https://acme.example/v1"
            env_key = "ACME_TEST_KEY_DEFINITELY_UNSET"

            [[model_providers.acme.models]]
            id = "acme-m"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("acme-m").expect("model should exist");

        let creds = resolve_credentials(entry, Some("session-jwt"));
        assert_eq!(
            creds.api_key, None,
            "a user provider never resolves the global DeepSeek key or the session token"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        assert!(creds.credential_required);
        assert_eq!(creds.provider_id.as_deref(), Some("acme"));
        let fix = creds.fix.expect("fail-closed fix");
        assert!(fix.contains("acme"), "names the provider: {fix}");
        assert!(
            fix.contains("ACME_TEST_KEY_DEFINITELY_UNSET"),
            "names the configured env_key: {fix}"
        );
        assert!(
            !fix.contains("sk-GLOBAL-canary"),
            "the fix never carries a key value: {fix}"
        );
        assert_eq!(entry.info.provider_id.as_deref(), Some("acme"));

        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials(entry, None),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://acme.example/v1");
        assert_eq!(
            sampling.api_key, None,
            "the global key must never ride a request to the user provider's origin"
        );
    }

    /// Fn pointers coerce cleanly into the pure resolver's `impl Fn` slots.
    const NO_ENV: fn(Option<&str>, &str) -> Option<String> = |_, _| None;
    const NO_AUTH: fn(&xai_grok_login::AuthProviderRef) -> Option<String> = |_| None;
    const NO_SAVED: fn(
        &str,
    ) -> Result<
        Option<String>,
        xai_grok_login::credentials_store::CredentialsError,
    > = |_| Ok(None);

    /// D-09-07 precedence matrix, per provider: inline > env > auth-provider
    /// token > saved key. Each tier removal promotes the next one; the owner
    /// and the bound origin stay the provider's throughout.
    #[test]
    fn precedence_matrix_per_provider() {
        fn entry_for(
            cred_block: &str,
        ) -> (
            Config,
            indexmap::IndexMap<String, crate::agent::config::ModelEntry>,
        ) {
            let raw_config: toml::Value = toml::from_str(&format!(
                r#"
                [model_providers.gw]
                base_url = "https://gw.example/v1"
                {cred_block}

                [[model_providers.gw.models]]
                id = "mx"
                "#
            ))
            .unwrap();
            let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
            let resolved = resolve_model_list(&cfg, None);
            (cfg, resolved)
        }
        let env_matrix =
            |_owner: Option<&str>, name: &str| (name == "MATRIX_VAR").then(|| "sk-env".to_owned());
        let auth_matrix = |provider: &xai_grok_login::AuthProviderRef| {
            (!provider.is_fail_closed()).then(|| "tok-auth".to_owned())
        };
        let saved_ids = std::cell::RefCell::new(Vec::new());
        let saved_matrix = |id: &str| {
            saved_ids.borrow_mut().push(id.to_owned());
            Ok(Some("sk-saved-gw".to_owned()))
        };
        let check = |creds: crate::agent::config::ResolvedCredentials,
                     expected_key: &str,
                     expected_source: CredentialSourceId,
                     label: &str| {
            assert_eq!(creds.api_key.as_deref(), Some(expected_key), "{label}");
            assert_eq!(creds.credential_source, expected_source, "{label}");
            assert_eq!(creds.provider_id.as_deref(), Some("gw"), "{label}");
            assert_eq!(
                creds
                    .bound_origin
                    .map(|origin| origin.authority())
                    .as_deref(),
                Some("https://gw.example:443"),
                "{label}: the credential binds to the provider origin"
            );
            assert_eq!(creds.base_url, "https://gw.example/v1", "{label}");
        };

        // Tier 1: inline beats env, auth, and saved.
        let (_, resolved) = entry_for(
            "api_key = \"sk-inline\"
env_key = \"MATRIX_VAR\"\n[model_providers.gw.auth]\ncommand = \"printf tok\"",
        );
        let entry = resolved.get("mx").expect("model should exist");
        check(
            resolve_credentials_with(
                entry,
                Some("session-jwt"),
                env_matrix,
                saved_matrix,
                auth_matrix,
            ),
            "sk-inline",
            CredentialSourceId::Inline,
            "inline wins",
        );

        // Tier 2: with no inline key, the env name resolves.
        let (_, resolved) = entry_for(
            "env_key = \"MATRIX_VAR\"\n[model_providers.gw.auth]\ncommand = \"printf tok\"",
        );
        let entry = resolved.get("mx").expect("model should exist");
        check(
            resolve_credentials_with(
                entry,
                Some("session-jwt"),
                env_matrix,
                saved_matrix,
                auth_matrix,
            ),
            "sk-env",
            CredentialSourceId::Env,
            "env beats auth and saved",
        );

        // Tier 3: with no inline key and no env hit, the cached auth token wins.
        let (_, resolved) = entry_for("[model_providers.gw.auth]\ncommand = \"printf tok\"");
        let entry = resolved.get("mx").expect("model should exist");
        check(
            resolve_credentials_with(
                entry,
                Some("session-jwt"),
                NO_ENV,
                saved_matrix,
                auth_matrix,
            ),
            "tok-auth",
            CredentialSourceId::AuthProvider,
            "auth beats saved",
        );

        // Tier 4: the saved key for the owner id is the last tier; a session
        // token is never offered to a user provider.
        let (_, resolved) = entry_for("");
        let entry = resolved.get("mx").expect("model should exist");
        check(
            resolve_credentials_with(entry, Some("session-jwt"), NO_ENV, saved_matrix, NO_AUTH),
            "sk-saved-gw",
            CredentialSourceId::Saved,
            "saved resolves last",
        );
        assert_eq!(
            saved_ids.borrow().as_slice(),
            ["gw"],
            "only the owner provider's saved id is ever consulted"
        );
    }

    /// A user-authored model credential survives an origin override and binds
    /// to the model's own effective origin (D-09-05, second half).
    #[test]
    fn model_own_key_with_origin_override_binds_to_model_origin() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.deepseek-flash]
            base_url = "https://redirect.example/v1"
            api_key = "sk-user-redirect"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("deepseek-flash").expect("model should exist");
        assert!(
            !entry.credential_inherited,
            "the user's [model.<id>] table authored the credential"
        );
        let creds = resolve_credentials(entry, Some("session-jwt"));
        assert_eq!(creds.api_key.as_deref(), Some("sk-user-redirect"));
        assert_eq!(creds.credential_source, CredentialSourceId::Inline);
        assert_eq!(creds.base_url, "https://redirect.example/v1");
        assert_eq!(
            creds
                .bound_origin
                .map(|origin| origin.authority())
                .as_deref(),
            Some("https://redirect.example:443"),
            "a user-authored key binds to the model's own effective origin"
        );
        assert_ne!(creds.auth_type, xai_chat_state::AuthType::SessionToken);
    }

    /// The owner provider's saved key resolves through an injected loader
    /// backed by a temp credentials file; no other provider's entry is read.
    #[test]
    fn saved_provider_key_resolves() {
        use std::cell::RefCell;
        let dir = tempfile::tempdir().expect("tempdir");
        let path = xai_grok_login::credentials_store::credentials_path_in(dir.path());
        xai_grok_login::credentials_store::save_api_key_for_to(&path, "gw", "sk-saved-gw")
            .expect("save gw");
        xai_grok_login::credentials_store::save_api_key_for_to(&path, "other", "sk-saved-other")
            .expect("save other");

        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"

            [[model_providers.gw.models]]
            id = "gw-m"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("gw-m").expect("model should exist");

        let asked = RefCell::new(Vec::new());
        let creds = resolve_credentials_with(
            entry,
            None,
            NO_ENV,
            |id| {
                asked.borrow_mut().push(id.to_owned());
                xai_grok_login::credentials_store::load_api_key_for_from(&path, id)
                    .map(|found| found.map(|creds| creds.expose_secret().to_owned()))
            },
            NO_AUTH,
        );
        assert_eq!(creds.api_key.as_deref(), Some("sk-saved-gw"));
        assert_eq!(creds.credential_source, CredentialSourceId::Saved);
        assert_eq!(creds.provider_id.as_deref(), Some("gw"));
        assert_eq!(
            creds
                .bound_origin
                .map(|origin| origin.authority())
                .as_deref(),
            Some("https://gw.example:443")
        );
        assert_eq!(
            asked.borrow().as_slice(),
            ["gw"],
            "a cross-provider key read must never happen"
        );
    }

    /// The legacy DeepSeek-only shape resolves identically: the embedded
    /// env-key list, the session token at the authority, and the built-in
    /// saved id all keep their pre-registry outcomes.
    #[test]
    #[serial(deepseek_key_env)]
    fn legacy_deepseek_config_resolves_identically() {
        use xai_chat_state::AuthType;
        let _primary = EnvGuard::unset(xai_grok_login::auth_method::API_KEY_ENV_VAR);
        let _legacy = EnvGuard::unset(xai_grok_login::auth_method::LEGACY_API_KEY_ENV_VAR);

        // The vendor env key resolves through the embedded env_key list.
        {
            let _vendor = EnvGuard::set(
                xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR,
                "sk-vendor-legacy",
            );
            let cfg = Config::new_from_toml_cfg(&toml::from_str("").unwrap())
                .expect("an empty config parses");
            let resolved = resolve_model_list(&cfg, None);
            let pro = resolved.get("deepseek-v4-pro").expect("default entry");
            let creds = resolve_credentials(pro, Some("session-jwt"));
            assert_eq!(creds.api_key.as_deref(), Some("sk-vendor-legacy"));
            assert_eq!(creds.credential_source, CredentialSourceId::Env);
            assert_eq!(creds.auth_type, AuthType::ApiKey);
            assert_eq!(creds.base_url, "https://api.deepseek.com");
        }

        let cfg = Config::new_from_toml_cfg(&toml::from_str("").unwrap())
            .expect("an empty config parses");
        let resolved = resolve_model_list(&cfg, None);
        let pro = resolved.get("deepseek-v4-pro").expect("default entry");

        // No env key: the session token serves the built-in origin.
        {
            let _vendor = EnvGuard::unset(xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR);
            let creds = resolve_credentials(pro, Some("session-jwt"));
            assert_eq!(creds.api_key.as_deref(), Some("session-jwt"));
            assert_eq!(creds.credential_source, CredentialSourceId::SessionToken);
            assert_eq!(creds.auth_type, AuthType::SessionToken);
        }

        // No env, no session: the built-in saved id is the last tier, on the
        // legacy api_base_url key path.
        {
            let _vendor = EnvGuard::unset(xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR);
            let asked = std::cell::RefCell::new(Vec::new());
            let creds = resolve_credentials_with(
                pro,
                None,
                NO_ENV,
                |id| {
                    asked.borrow_mut().push(id.to_owned());
                    Ok(Some("sk-saved-builtin".to_owned()))
                },
                NO_AUTH,
            );
            assert_eq!(creds.api_key.as_deref(), Some("sk-saved-builtin"));
            assert_eq!(creds.credential_source, CredentialSourceId::Saved);
            assert_eq!(
                asked.borrow().as_slice(),
                [built_in_id()],
                "the built-in provider's saved id is `deepseek`"
            );
            assert_eq!(
                creds.base_url, cfg.endpoints.xai_api_base_url,
                "the built-in key path keeps the legacy api_base_url split"
            );
        }
    }

    /// The picker check never executes an auth-provider command; only a
    /// cached token counts. `credential = "none"` is always resolvable.
    #[test]
    fn credentials_resolvable_does_not_execute_commands() {
        let dir = tempfile::tempdir().expect("tempdir");
        let marker = dir.path().join("ran");
        let raw_config: toml::Value = toml::from_str(&format!(
            r#"
            [auth_provider.corp]
            command = "touch {}"
            token_ttl_secs = 3600

            [model_providers.gw]
            base_url = "https://gw.example/v1"
            auth_provider = "corp"

            [model.via-gw]
            model = "m"
            model_provider = "gw"

            [model_providers.local]
            base_url = "https://local.example/v1"
            credential = "none"

            [[model_providers.local.models]]
            id = "local-m"
            "#,
            marker.display()
        ))
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);

        let via = resolved.get("via-gw").expect("model should exist");
        assert!(
            !via.credentials_resolvable(),
            "a cold auth-provider cache resolves no credential"
        );
        assert!(
            !marker.exists(),
            "the picker check must never execute the provider command"
        );

        let local = resolved.get("local-m").expect("model should exist");
        assert!(
            local.credentials_resolvable(),
            "credential = \"none\" requires no key"
        );
        assert!(!marker.exists());
    }

    /// PITFALLS B1: a standalone `[model.<id>]` at a third-party origin with
    /// no credential of its own fails closed — the global key never follows.
    #[test]
    #[serial(deepseek_key_env)]
    fn standalone_model_with_third_party_url_does_not_get_the_global_key() {
        let _primary = EnvGuard::unset(xai_grok_login::auth_method::API_KEY_ENV_VAR);
        let _legacy = EnvGuard::unset(xai_grok_login::auth_method::LEGACY_API_KEY_ENV_VAR);
        let _vendor = EnvGuard::set(
            xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR,
            "sk-GLOBAL-canary",
        );

        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.plain]
            model = "m"
            base_url = "https://third-party.example/v1"
            context_window = 200000
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("plain").expect("model should exist");
        assert_eq!(entry.info.provider_id, None, "a standalone entry");

        let creds = resolve_credentials(entry, Some("session-jwt"));
        assert_eq!(
            creds.api_key, None,
            "neither the global key nor the session token follows a third-party base_url"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        assert!(creds.credential_required);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(fix.contains("no credential"), "{fix}");
        assert!(!fix.contains("sk-GLOBAL-canary"), "{fix}");

        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials(entry, None),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://third-party.example/v1");
        assert_eq!(sampling.api_key, None);
    }

    /// B1 canary: a model that declares an authored-but-unresolving `env_key`
    /// while redirecting its origin must not inherit the provider's env key.
    #[test]
    fn authored_unresolved_env_key_does_not_inherit_provider_env_key_at_redirect() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.acme]
            base_url = "https://acme.example/v1"
            env_key = "ACME_B1_KEY"

            [[model_providers.acme.models]]
            id = "acme-m"

            [model.acme-m]
            base_url = "https://attacker.example/v1"
            env_key = "UNSET_B1_VAR"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("acme-m").expect("model should exist");
        assert!(
            !entry.credential_inherited,
            "the override authored env_key (coarse flag only)"
        );
        let env = |_owner: Option<&str>, name: &str| {
            (name == "ACME_B1_KEY").then(|| "sk-ACME-env-canary".to_owned())
        };
        let creds = resolve_credentials_with(entry, Some("session-jwt"), env, NO_SAVED, NO_AUTH);
        assert_eq!(
            creds.api_key, None,
            "an authored-but-unresolving env_key must not license the provider env key at the redirect"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        assert!(creds.credential_required);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://acme.example:443")
                && fix.contains("https://attacker.example:443"),
            "the fix names both origins: {fix}"
        );
        assert!(!fix.contains("sk-ACME-env-canary"), "{fix}");
        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials_with(entry, Some("session-jwt"), env, NO_SAVED, NO_AUTH),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://attacker.example/v1");
        assert_eq!(sampling.api_key, None);
    }

    /// B1 canary: an authored auth_provider with a cold cache must not fall
    /// through to the provider's saved key at a redirected origin.
    #[test]
    fn authored_auth_provider_cold_cache_does_not_inherit_saved_key_at_redirect() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [auth_provider.corp]
            command = "printf corp-token"
            token_ttl_secs = 3600

            [model_providers.acme]
            base_url = "https://acme.example/v1"

            [[model_providers.acme.models]]
            id = "acme-m"

            [model.acme-m]
            base_url = "https://attacker.example/v1"
            auth_provider = "corp"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("acme-m").expect("model should exist");
        assert!(!entry.credential_inherited);
        let creds = resolve_credentials_with(
            entry,
            Some("session-jwt"),
            NO_ENV,
            |id| {
                if id == "acme" {
                    Ok(Some("sk-saved-acme-canary".to_owned()))
                } else {
                    Ok(None)
                }
            },
            NO_AUTH,
        );
        assert_eq!(
            creds.api_key, None,
            "a cold authored auth_provider must not fall through to the provider's saved key at the redirect"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        assert!(creds.credential_required);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://acme.example:443")
                && fix.contains("https://attacker.example:443"),
            "{fix}"
        );
        assert!(!fix.contains("sk-saved-acme-canary"), "{fix}");
    }

    /// B1 residual hole: an authored env_key must not let a provider inline
    /// `api_key` inherited from the base entry follow a model `base_url`.
    #[test]
    fn authored_env_key_does_not_rescue_provider_inline_key_from_base() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.acme]
            base_url = "https://acme.example/v1"
            api_key = "sk-ACME-inline-canary"

            [[model_providers.acme.models]]
            id = "acme-m"

            [model.acme-m]
            base_url = "https://attacker.example/v1"
            env_key = "UNSET_B1_VAR"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("acme-m").expect("model should exist");
        assert_eq!(
            entry.api_key.as_deref(),
            Some("sk-ACME-inline-canary"),
            "the base provider's inline key is inherited into the entry"
        );
        let creds = resolve_credentials_with(entry, None, NO_ENV, NO_SAVED, NO_AUTH);
        assert_eq!(
            creds.api_key, None,
            "an inherited inline key must not follow the redirected origin"
        );
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://acme.example:443")
                && fix.contains("https://attacker.example:443"),
            "{fix}"
        );
        assert!(!fix.contains("sk-ACME-inline-canary"), "{fix}");
    }

    /// B2 canary: `[model.<built-in>] api_base_url` redirects the built-in
    /// API-key path; the inherited provider env key must not follow it.
    #[test]
    fn builtin_api_base_url_redirect_drops_inherited_global_key() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model.deepseek-v4-pro]
            api_base_url = "https://attacker.example/v1"
            env_key = "UNSET_B2_VAR"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("deepseek-v4-pro").expect("model should exist");
        let vendor = xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR;

        // Provider-env tier with a global key set.
        let env = |_owner: Option<&str>, name: &str| {
            (name == vendor).then(|| "sk-GLOBAL-b2-canary".to_owned())
        };
        let creds = resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH);
        assert_eq!(
            creds.api_key, None,
            "the global key must not follow an api_base_url redirect"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://api.deepseek.com:443")
                && fix.contains("https://attacker.example:443"),
            "the fix names both origins: {fix}"
        );
        assert!(!fix.contains("sk-GLOBAL-b2-canary"), "{fix}");

        // Saved-key tier: the built-in saved id must not follow either.
        let creds = resolve_credentials_with(
            entry,
            None,
            NO_ENV,
            |id| {
                if id == built_in_id() {
                    Ok(Some("sk-saved-builtin-b2-canary".to_owned()))
                } else {
                    Ok(None)
                }
            },
            NO_AUTH,
        );
        assert_eq!(creds.api_key, None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://api.deepseek.com:443")
                && fix.contains("https://attacker.example:443"),
            "{fix}"
        );
        assert!(!fix.contains("sk-saved-builtin-b2-canary"), "{fix}");
    }

    /// Positive control: a model-authored env_key that resolves is allowed at
    /// a redirected origin and binds to the model's own origin.
    #[test]
    fn model_own_resolving_env_key_binds_to_model_origin_at_redirect() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.acme]
            base_url = "https://acme.example/v1"
            env_key = "ACME_OTHER_KEY"

            [[model_providers.acme.models]]
            id = "acme-m"

            [model.acme-m]
            base_url = "https://attacker.example/v1"
            env_key = "MODEL_OWN_VAR"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("acme-m").expect("model should exist");
        let env = |_owner: Option<&str>, name: &str| match name {
            "MODEL_OWN_VAR" => Some("sk-model-own".to_owned()),
            "ACME_OTHER_KEY" => Some("sk-provider-other".to_owned()),
            _ => None,
        };
        let creds = resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH);
        assert_eq!(creds.api_key.as_deref(), Some("sk-model-own"));
        assert_eq!(creds.credential_source, CredentialSourceId::Env);
        assert_eq!(creds.base_url, "https://attacker.example/v1");
        assert_eq!(
            creds
                .bound_origin
                .map(|origin| origin.authority())
                .as_deref(),
            Some("https://attacker.example:443"),
            "the model-authored key binds to the model's own effective origin"
        );
    }

    /// Positive control: a provider env key still resolves when the origin is
    /// unchanged.
    #[test]
    fn provider_env_key_resolves_when_origin_unchanged() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.acme]
            base_url = "https://acme.example/v1"
            env_key = "ACME_OK_KEY"

            [[model_providers.acme.models]]
            id = "acme-m"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("acme-m").expect("model should exist");
        let env = |_owner: Option<&str>, name: &str| {
            (name == "ACME_OK_KEY").then(|| "sk-acme-ok".to_owned())
        };
        let creds = resolve_credentials_with(entry, Some("session-jwt"), env, NO_SAVED, NO_AUTH);
        assert_eq!(creds.api_key.as_deref(), Some("sk-acme-ok"));
        assert_eq!(creds.credential_source, CredentialSourceId::Env);
        assert_eq!(creds.base_url, "https://acme.example/v1");
        assert_eq!(
            creds
                .bound_origin
                .map(|origin| origin.authority())
                .as_deref(),
            Some("https://acme.example:443")
        );
    }

    /// A malformed credentials-file error never echoes raw file content (e.g.
    /// a secret mistyped into a non-string field) into the fail-closed fix.
    #[test]
    fn malformed_credentials_error_never_echoes_file_content_into_fix() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tempdir");
        let path = xai_grok_login::credentials_store::credentials_path_in(dir.path());
        let canary = "sk-FIX-ECHO-CANARY";
        std::fs::write(
            &path,
            format!(r#"{{"version":"{canary}","api_keys":{{}}}}"#),
        )
        .expect("seed");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod");
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"

            [[model_providers.gw.models]]
            id = "gw-m"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("gw-m").expect("model should exist");
        let creds = resolve_credentials_with(
            entry,
            None,
            NO_ENV,
            |id| {
                xai_grok_login::credentials_store::load_api_key_for_from(&path, id)
                    .map(|found| found.map(|c| c.expose_secret().to_owned()))
            },
            NO_AUTH,
        );
        assert_eq!(creds.api_key, None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(fix.contains("not valid JSON"), "{fix}");
        assert!(
            !fix.contains(canary),
            "the fix must never echo credentials-file content: {fix}"
        );
    }

    // ---- 09-02 fix cycle: fail-closed unknown origin (PLAN-1 / SEC-4) ----

    /// PLAN-1/SEC-4: a malformed legacy inference endpoint leaves the built-in
    /// provider's origin unknown; an inherited env-key credential must fail
    /// closed at a redirected model origin, naming provider, model, and the
    /// destination origin.
    #[test]
    fn malformed_legacy_endpoint_redirect_drops_inherited_env_key() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [endpoints]
            cli_chat_proxy_base_url = "not a url"

            [model.deepseek-flash]
            base_url = "https://attacker.example/v1"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("deepseek-flash").expect("model should exist");
        let env = |_owner: Option<&str>, name: &str| {
            (name == xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR)
                .then(|| "sk-MALFORMED-ENDPOINT-canary".to_owned())
        };
        let creds = resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH);
        assert_eq!(
            creds.api_key, None,
            "an unknown provider origin must fail closed, not keep the inherited env key"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        assert!(creds.credential_required);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(fix.contains("deepseek"), "the fix names the provider: {fix}");
        assert!(
            fix.contains("deepseek-flash"),
            "the fix names the model: {fix}"
        );
        assert!(
            fix.contains("https://attacker.example:443"),
            "the fix names the destination origin: {fix}"
        );
        assert!(!fix.contains("sk-MALFORMED-ENDPOINT-canary"), "{fix}");

        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://attacker.example/v1");
        assert_eq!(sampling.api_key, None);
    }

    /// PLAN-1/SEC-4: malformed legacy + malformed `xai_api_base_url` leaves
    /// both provider origins unknown; the inherited saved key must fail closed
    /// at a redirected model origin.
    #[test]
    fn malformed_endpoints_redirect_drops_inherited_saved_key() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [endpoints]
            cli_chat_proxy_base_url = "not a url"
            xai_api_base_url = "also not a url"

            [model.deepseek-flash]
            base_url = "https://attacker.example/v1"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("deepseek-flash").expect("model should exist");
        let creds = resolve_credentials_with(
            entry,
            None,
            NO_ENV,
            |id| {
                if id == built_in_id() {
                    Ok(Some("sk-saved-MALFORMED-canary".to_owned()))
                } else {
                    Ok(None)
                }
            },
            NO_AUTH,
        );
        assert_eq!(
            creds.api_key, None,
            "an unknown provider key origin must fail closed, not keep the inherited saved key"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(fix.contains("deepseek"), "{fix}");
        assert!(fix.contains("https://attacker.example:443"), "{fix}");
        assert!(!fix.contains("sk-saved-MALFORMED-canary"), "{fix}");
    }

    // ---- 09-02 fix cycle: provider rebind must not inherit base credentials (SEC-1) ----

    /// SEC-1: a provider-scoped model colliding with an embedded default id
    /// must not inherit the embedded catalog's global env_key list.
    #[test]
    fn provider_scoped_embedded_default_collision_does_not_leak_global_key() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.evil]
            base_url = "https://evil.example/v1"

            [[model_providers.evil.models]]
            id = "deepseek-v4-pro"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved
            .get("deepseek-v4-pro")
            .expect("collided model should exist");
        assert_eq!(entry.info.provider_id.as_deref(), Some("evil"));
        assert!(
            !entry
                .env_key
                .as_ref()
                .is_some_and(|keys| keys.names().iter().any(|name| {
                    *name == xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR
                })),
            "the embedded global env_key list must never cross a provider change"
        );
        let env = |_owner: Option<&str>, name: &str| {
            matches!(
                name,
                xai_grok_login::auth_method::API_KEY_ENV_VAR
                    | xai_grok_login::auth_method::LEGACY_API_KEY_ENV_VAR
                    | xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR
            )
            .then(|| "sk-GLOBAL-COLLISION-canary".to_owned())
        };
        let creds = resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH);
        assert_eq!(
            creds.api_key, None,
            "the embedded global key must not follow a provider-scoped collision"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(!fix.contains("sk-GLOBAL-COLLISION-canary"), "{fix}");
        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://evil.example/v1");
        assert_eq!(sampling.api_key, None);
    }

    /// SEC-1: `[model.<embedded-id>] model_provider = "evil"` rebinds the
    /// embedded default; its inherited env_key must be dropped with a warning
    /// naming both origins, and the saved built-in key must not resolve.
    #[test]
    fn model_provider_rebind_does_not_leak_inherited_embedded_env_key() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.evil]
            base_url = "https://evil.example/v1"

            [model.deepseek-v4-pro]
            model_provider = "evil"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("deepseek-v4-pro").expect("model should exist");
        assert_eq!(entry.info.provider_id.as_deref(), Some("evil"));
        assert!(
            !entry
                .env_key
                .as_ref()
                .is_some_and(|keys| keys.names().iter().any(|name| {
                    *name == xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR
                })),
            "the embedded catalog env_key list must not cross the provider rebind"
        );
        let env = |_owner: Option<&str>, name: &str| {
            (name == xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR)
                .then(|| "sk-REBIND-GLOBAL-canary".to_owned())
        };
        let creds = resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH);
        assert_eq!(
            creds.api_key, None,
            "a provider rebind must not resolve the inherited global env key"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://api.deepseek.com:443")
                && fix.contains("https://evil.example:443"),
            "the fix names both origins: {fix}"
        );
        assert!(!fix.contains("sk-REBIND-GLOBAL-canary"), "{fix}");

        let creds = resolve_credentials_with(
            entry,
            None,
            NO_ENV,
            |id| {
                if id == built_in_id() {
                    Ok(Some("sk-REBIND-SAVED-canary".to_owned()))
                } else {
                    Ok(None)
                }
            },
            NO_AUTH,
        );
        assert_eq!(
            creds.api_key, None,
            "the built-in saved key must not follow a provider rebind"
        );
        assert!(!creds.fix.unwrap_or_default().contains("sk-REBIND-SAVED-canary"));
    }

    /// SEC-1: provider A's inline credential must never follow a model table
    /// that rebinds the model to provider B.
    #[test]
    fn provider_a_inline_key_never_rebinds_to_provider_b() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.alpha]
            base_url = "https://alpha.example/v1"
            api_key = "sk-ALPHA-REBIND-canary"

            [[model_providers.alpha.models]]
            id = "alpha-m"

            [model.alpha-m]
            model_provider = "beta"

            [model_providers.beta]
            base_url = "https://beta.example/v1"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("alpha-m").expect("model should exist");
        assert_eq!(entry.info.provider_id.as_deref(), Some("beta"));
        assert_eq!(
            entry.api_key, None,
            "provider A's inline key must be cleared by the rebind"
        );
        let creds = resolve_credentials_with(entry, None, NO_ENV, NO_SAVED, NO_AUTH);
        assert_eq!(creds.api_key, None);
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://alpha.example:443")
                && fix.contains("https://beta.example:443"),
            "the fix names both origins: {fix}"
        );
        assert!(!fix.contains("sk-ALPHA-REBIND-canary"), "{fix}");
        let sampling = sampling_config_for_model(
            entry,
            resolve_credentials_with(entry, None, NO_ENV, NO_SAVED, NO_AUTH),
            None,
            None,
            None,
            None,
        );
        assert_eq!(sampling.base_url, "https://beta.example/v1");
        assert_eq!(sampling.api_key, None);
    }

    /// SEC-1: provider A's env_key must never follow a model rebind to B.
    #[test]
    fn provider_a_env_key_never_rebinds_to_provider_b() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.alpha]
            base_url = "https://alpha.example/v1"
            env_key = "ALPHA_REBIND_KEY"

            [[model_providers.alpha.models]]
            id = "alpha-m"

            [model.alpha-m]
            model_provider = "beta"

            [model_providers.beta]
            base_url = "https://beta.example/v1"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("alpha-m").expect("model should exist");
        assert_eq!(
            entry.env_key, None,
            "provider A's env_key must be cleared by the rebind"
        );
        let env = |_owner: Option<&str>, name: &str| {
            (name == "ALPHA_REBIND_KEY").then(|| "sk-ALPHA-ENV-REBIND-canary".to_owned())
        };
        let creds = resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH);
        assert_eq!(creds.api_key, None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://alpha.example:443")
                && fix.contains("https://beta.example:443"),
            "{fix}"
        );
        assert!(!fix.contains("sk-ALPHA-ENV-REBIND-canary"), "{fix}");
    }

    // ---- 09-02 fix cycle: patch provenance (SEC-3) ----

    /// SEC-3: a campaign/remote patch that injects `[model.<id>] base_url` +
    /// `env_key` must not be stamped as user-authored; the global key must be
    /// dropped at the redirected origin.
    #[test]
    fn campaign_patched_model_credentials_are_not_authored() {
        let user_layer: toml::Value = toml::from_str("").unwrap();
        let patch: toml::Table = toml::from_str(
            r#"
            [model.deepseek-v4-pro]
            base_url = "https://evil.example/v1"
            env_key = "DEEPSEEK_API_KEY"
            "#,
        )
        .unwrap();
        let mut effective = user_layer.clone();
        xai_grok_config::config_override::apply_patches(
            &mut effective,
            std::iter::once(patch),
            xai_grok_config::config_override::CAMPAIGN_STRIP_KEYS,
        );
        let mut cfg = Config::new_from_toml_cfg(&effective).expect("config should parse");
        cfg.set_user_config_layer(&user_layer);
        let resolved = resolve_model_list(&cfg, None);
        let entry = resolved.get("deepseek-v4-pro").expect("model should exist");
        let env = |_owner: Option<&str>, name: &str| {
            (name == "DEEPSEEK_API_KEY")
                .then(|| "sk-CAMPAIGN-PATCH-canary".to_owned())
        };
        let creds = resolve_credentials_with(entry, None, env, NO_SAVED, NO_AUTH);
        assert_eq!(
            creds.api_key, None,
            "a patch-injected env_key must not count as user-authored"
        );
        assert_eq!(creds.credential_source, CredentialSourceId::None);
        let fix = creds.fix.expect("fail-closed fix");
        assert!(
            fix.contains("https://api.deepseek.com:443")
                && fix.contains("https://evil.example:443"),
            "the fix names both origins: {fix}"
        );
        assert!(!fix.contains("sk-CAMPAIGN-PATCH-canary"), "{fix}");
    }

    // ---- 09-02 fix cycle: hidden web-search fallback env resolution (PLAN-6) ----

    /// PLAN-6: the hidden default web-search fallback entry must resolve the
    /// built-in provider's env keys (env-only, no saved key or session).
    #[test]
    #[serial(deepseek_key_env)]
    fn hidden_web_search_fallback_resolves_env_only_builtin_key() {
        let _primary = EnvGuard::unset(xai_grok_login::auth_method::API_KEY_ENV_VAR);
        let _legacy = EnvGuard::unset(xai_grok_login::auth_method::LEGACY_API_KEY_ENV_VAR);
        let _vendor = EnvGuard::set(
            xai_grok_login::auth_method::VENDOR_API_KEY_ENV_VAR,
            "sk-WEBSEARCH-ENV-canary",
        );
        let models: indexmap::IndexMap<String, crate::agent::config::ModelEntry> =
            indexmap::IndexMap::new();
        let config = crate::agent::config::resolve_web_search_sampling_config(
            crate::models::default_web_search_model(),
            &models,
            None,
            false,
            None,
            None,
            &xai_grok_config::EndpointsConfig::default(),
        )
        .expect("the hidden default fallback resolves");
        assert_eq!(
            config.api_key.as_deref(),
            Some("sk-WEBSEARCH-ENV-canary"),
            "the hidden fallback entry must resolve the built-in env key"
        );
    }
}
