//! Registry parsing, fail-closed provider validation, and built-in synthesis.
//!
//! [`parse_registry`] turns the raw `[model_providers]` TOML section into a
//! [`Registry`]: the built-in `deepseek` provider is always synthesized first
//! (from the legacy endpoint, the default catalog's env keys, and the saved
//! `"deepseek"` key), a user `[model_providers."deepseek"]` table overrides
//! only the fields it sets and keeps the built-in kind, and every other
//! provider is parsed fail-closed — unknown fields, invalid ids, invalid
//! origins, invalid backends, and missing base URLs for providers with
//! models are all fatal [`ProviderError`]s naming the provider and field.
//!
//! Provider order is deterministic: the built-in provider first, then user
//! tables in document order, so the "first wins" duplicate-model rule is
//! stable.

use indexmap::IndexMap;
use xai_grok_sampling_types::ApiBackend;

use crate::host::HostBinding;
use crate::model::ProviderModelDef;
use crate::provider::{
    CredentialSource, EnvKeyList, ProviderDef, ProviderId, ProviderKind, RawProviderDef,
};

/// The provider id of the synthesized built-in DeepSeek provider. It is the
/// only built-in provider; there are no built-in Anthropic/OpenAI entries.
pub const BUILT_IN_PROVIDER_ID: &str = "deepseek";

/// The host-supplied values the built-in `deepseek` provider is synthesized
/// from: the legacy inference endpoint, the display name, the backend, the
/// env keys of the embedded default catalog, and the credentials-store id.
#[derive(Clone, Debug)]
pub struct BuiltInDefaults {
    /// Provider id of the built-in provider (`"deepseek"`).
    pub provider_id: String,
    /// Display name (`"DeepSeek"`).
    pub name: String,
    /// Legacy endpoint base URL (`EndpointsConfig::resolve_inference_base_url()`).
    pub base_url: String,
    /// Legacy API-key-auth endpoint split, when configured.
    pub api_base_url: Option<String>,
    /// Wire protocol of the built-in provider (`chat_completions`).
    pub api_backend: ApiBackend,
    /// Env keys of the embedded default catalog, in precedence order.
    pub env_keys: Vec<String>,
    /// Credentials-store entry id (`"deepseek"`).
    pub saved_key_id: String,
}

/// A fatal provider-definition error. Every variant names the provider and
/// the offending field so the shell can turn it into a config-load failure;
/// no request is ever built from a rejected provider.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("`model_providers` must be a table of [model_providers.<id>] entries; {message}")]
    NotATable { message: String },
    #[error("[model_providers.{provider}]: {message}")]
    Invalid { provider: String, message: String },
    #[error(
        "[model_providers.{provider}] declares [[models]] but has no valid base_url; a \
         provider-scoped model never falls back to the built-in endpoint"
    )]
    MissingBaseUrl { provider: String },
    #[error(
        "[model_providers.{provider}] must have one origin: base_url is {base_url} but \
         api_base_url is {api_base_url}; the endpoint split is reserved for the built-in \
         deepseek provider"
    )]
    MultipleOrigins {
        provider: String,
        base_url: String,
        api_base_url: String,
    },
}

/// A non-fatal registry condition. Warnings never drop a provider silently:
/// duplicates keep the first declaration, unknown routing tags drop only the
/// tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryWarning {
    DuplicateModelId {
        model_id: String,
        first_provider: String,
        duplicate_provider: String,
    },
    UnknownRole {
        provider: String,
        model_id: String,
        value: String,
    },
}

impl std::fmt::Display for RegistryWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateModelId {
                model_id,
                first_provider,
                duplicate_provider,
            } => {
                if first_provider == duplicate_provider {
                    write!(
                        f,
                        "model id \"{model_id}\" is declared twice within \
                         [model_providers.{first_provider}]; the first declaration wins"
                    )
                } else {
                    write!(
                        f,
                        "model id \"{model_id}\" is declared by both \
                         [model_providers.{first_provider}] and \
                         [model_providers.{duplicate_provider}]; the first provider wins"
                    )
                }
            }
            Self::UnknownRole {
                provider,
                model_id,
                value,
            } => write!(
                f,
                "[model_providers.{provider}] model \"{model_id}\": unknown role \"{value}\"; \
                 role dropped (expected fast or strong)"
            ),
        }
    }
}

impl std::error::Error for RegistryWarning {}

/// The parsed provider registry: every provider definition in deterministic
/// order (built-in `deepseek` first, then user tables in document order).
#[derive(Clone, Debug)]
pub struct Registry {
    providers: IndexMap<String, ProviderDef>,
}

impl Registry {
    /// All providers in registry order.
    pub fn providers(&self) -> &IndexMap<String, ProviderDef> {
        &self.providers
    }

    /// Consume the registry into its ordered provider map.
    pub fn into_providers(self) -> IndexMap<String, ProviderDef> {
        self.providers
    }

    pub fn get(&self, id: &str) -> Option<&ProviderDef> {
        self.providers.get(id)
    }

    pub fn provider_ids(&self) -> impl Iterator<Item = &str> {
        self.providers.keys().map(String::as_str)
    }

    /// Ordered `(provider id, model)` pairs across all providers in registry
    /// order. Duplicate model ids were already removed (first wins) with a
    /// [`RegistryWarning::DuplicateModelId`], so each id appears once. The
    /// shell desugars these into its `[model.<id>]` override shape.
    pub fn provider_models(&self) -> impl Iterator<Item = (&ProviderId, &ProviderModelDef)> {
        self.providers.values().flat_map(|def| {
            let id = &def.id;
            def.models.iter().map(move |model| (id, model))
        })
    }
}

/// Parse and validate the `[model_providers]` section of `raw`.
///
/// Returns the registry plus non-fatal warnings, or every fatal
/// [`ProviderError`] found (parsing does not stop at the first one, so a
/// broken config reports all of its problems at once).
pub fn parse_registry(
    raw: &toml::Value,
    builtin: BuiltInDefaults,
) -> Result<(Registry, Vec<RegistryWarning>), Vec<ProviderError>> {
    let mut warnings = Vec::new();
    let mut providers: IndexMap<String, ProviderDef> = IndexMap::new();
    let builtin_id = builtin.provider_id.clone();
    providers.insert(builtin_id.clone(), synthesize_built_in(&builtin));

    if let Some(section) = raw.get("model_providers") {
        let Some(table) = section.as_table() else {
            return Err(vec![ProviderError::NotATable {
                message: format!("got {}", section.type_str()),
            }]);
        };
        // Collect every problem so one broken config reports all of its
        // errors at once, then fail closed with the full list.
        let mut errors = Vec::new();
        for (raw_id, value) in table {
            match parse_provider(raw_id, value, &builtin_id) {
                Ok((def, def_warnings)) => {
                    warnings.extend(def_warnings);
                    if def.id.as_str() == builtin_id {
                        if let Some(slot) = providers.get_mut(builtin_id.as_str()) {
                            merge_over_built_in(slot, def);
                        }
                    } else {
                        providers.insert(def.id.as_str().to_owned(), def);
                    }
                }
                Err(error) => errors.push(error),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
    }
    dedupe_model_ids(&mut providers, &mut warnings);
    Ok((Registry { providers }, warnings))
}

/// Synthesize the built-in provider from the legacy endpoint defaults.
fn synthesize_built_in(builtin: &BuiltInDefaults) -> ProviderDef {
    let id = ProviderId::new(&builtin.provider_id)
        .expect("BuiltInDefaults.provider_id must be a valid provider id");
    let mut def = ProviderDef::new(id);
    def.kind = ProviderKind::BuiltInDeepSeek;
    def.name = Some(builtin.name.clone());
    def.base_url = Some(builtin.base_url.clone());
    // The legacy endpoint is trusted configuration (the user's own
    // `[endpoints]`/env, exactly what every default model already resolves
    // to): parse it leniently, and keep the raw string without a host
    // binding when even that fails, so an odd legacy endpoint degrades to
    // today's behavior instead of making the config fatal.
    def.host = HostBinding::parse(&builtin.base_url, true).ok();
    def.api_base_url = builtin.api_base_url.clone();
    def.env_key = Some(EnvKeyList::from_names(builtin.env_keys.clone()));
    def.api_backend = Some(builtin.api_backend.clone());
    def.credential = CredentialSource::Auto;
    def.saved_key_id = Some(builtin.saved_key_id.clone());
    def
}

/// Parse one `[model_providers.<id>]` table fail-closed.
fn parse_provider(
    raw_id: &str,
    value: &toml::Value,
    builtin_id: &str,
) -> Result<(ProviderDef, Vec<RegistryWarning>), ProviderError> {
    let invalid = |message: String| ProviderError::Invalid {
        provider: raw_id.to_owned(),
        message,
    };
    let id = ProviderId::new(raw_id).map_err(|e| invalid(format!("invalid provider id: {e}")))?;
    let raw: RawProviderDef = value
        .clone()
        .try_into::<RawProviderDef>()
        .map_err(|e| invalid(e.to_string()))?;
    let is_builtin = raw_id == builtin_id;

    let host = match raw.base_url.as_deref() {
        Some(url) => Some(
            HostBinding::parse_named("base_url", url, raw.allow_local_provider)
                .map_err(|e| invalid(e.to_string()))?,
        ),
        None => None,
    };
    let api_host = match raw.api_base_url.as_deref() {
        Some(url) => Some(
            HostBinding::parse_named("api_base_url", url, raw.allow_local_provider)
                .map_err(|e| invalid(e.to_string()))?,
        ),
        None => None,
    };
    // One provider, one origin. The built-in provider is the only one that
    // may carry the legacy `base_url`/`api_base_url` endpoint split.
    if !is_builtin
        && let (Some(base), Some(api)) = (&host, &api_host)
        && base.origin != api.origin
    {
        return Err(ProviderError::MultipleOrigins {
            provider: raw_id.to_owned(),
            base_url: base.origin.authority(),
            api_base_url: api.origin.authority(),
        });
    }
    if let Some(version) = raw.anthropic_version.as_deref()
        && !is_anthropic_date(version)
    {
        return Err(invalid(format!(
            "anthropic_version must be a YYYY-MM-DD date, got {version:?}"
        )));
    }

    let mut warnings = Vec::new();
    let mut models = Vec::with_capacity(raw.models.len());
    for (index, raw_model) in raw.models.into_iter().enumerate() {
        models.push(raw_model.into_def(raw_id, index, &mut warnings)?);
    }
    // A provider-scoped model never falls back to the built-in endpoint: a
    // provider that declares models must carry a valid origin.
    if !is_builtin && !models.is_empty() && host.is_none() {
        return Err(ProviderError::MissingBaseUrl {
            provider: raw_id.to_owned(),
        });
    }

    Ok((
        ProviderDef {
            id,
            kind: ProviderKind::User,
            name: raw.name,
            base_url: raw.base_url,
            host,
            api_base_url: raw.api_base_url,
            env_key: raw.env_key,
            api_key: raw.api_key,
            api_backend: raw.api_backend,
            auth_scheme: raw.auth_scheme,
            credential: raw.credential.unwrap_or_default(),
            auth_provider: raw.auth_provider,
            auth: raw.auth,
            anthropic_version: raw.anthropic_version,
            store: raw.store,
            extra_headers: raw.extra_headers,
            query_params: raw.query_params,
            env_http_headers: raw.env_http_headers,
            context_window: raw.context_window,
            context_windows: raw.context_windows,
            max_request_bytes: raw.max_request_bytes,
            allow_local_provider: raw.allow_local_provider,
            saved_key_id: None,
            models,
        },
        warnings,
    ))
}

/// Merge a user `[model_providers."deepseek"]` table over the synthesized
/// built-in: only fields the user set win; the kind, id, and saved-key
/// ownership stay built-in.
fn merge_over_built_in(slot: &mut ProviderDef, user: ProviderDef) {
    let ProviderDef {
        name,
        base_url,
        host,
        api_base_url,
        env_key,
        api_key,
        api_backend,
        auth_scheme,
        credential,
        auth_provider,
        auth,
        anthropic_version,
        store,
        extra_headers,
        query_params,
        env_http_headers,
        context_window,
        context_windows,
        max_request_bytes,
        allow_local_provider,
        models,
        // Identity and ownership never change through a user override.
        id: _,
        kind: _,
        saved_key_id: _,
    } = user;
    if name.is_some() {
        slot.name = name;
    }
    if base_url.is_some() {
        slot.base_url = base_url;
        slot.host = host;
    }
    if api_base_url.is_some() {
        slot.api_base_url = api_base_url;
    }
    if env_key.is_some() {
        slot.env_key = env_key;
    }
    if api_key.is_some() {
        slot.api_key = api_key;
    }
    if api_backend.is_some() {
        slot.api_backend = api_backend;
    }
    if auth_scheme.is_some() {
        slot.auth_scheme = auth_scheme;
    }
    if credential != CredentialSource::Auto {
        slot.credential = credential;
    }
    if auth_provider.is_some() {
        slot.auth_provider = auth_provider;
    }
    if auth.is_some() {
        slot.auth = auth;
    }
    if anthropic_version.is_some() {
        slot.anthropic_version = anthropic_version;
    }
    if store.is_some() {
        slot.store = store;
    }
    if !extra_headers.is_empty() {
        slot.extra_headers = extra_headers;
    }
    if !query_params.is_empty() {
        slot.query_params = query_params;
    }
    if !env_http_headers.is_empty() {
        slot.env_http_headers = env_http_headers;
    }
    if context_window.is_some() || context_windows.is_some() {
        slot.context_window = context_window;
        slot.context_windows = context_windows;
    }
    if max_request_bytes.is_some() {
        slot.max_request_bytes = max_request_bytes;
    }
    if allow_local_provider {
        slot.allow_local_provider = true;
    }
    slot.models.extend(models);
}

/// Drop duplicate model ids across (and within) providers, keeping the first
/// occurrence in registry order and warning with both provider names.
fn dedupe_model_ids(
    providers: &mut IndexMap<String, ProviderDef>,
    warnings: &mut Vec<RegistryWarning>,
) {
    let mut first_seen: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for (provider_id, def) in providers.iter_mut() {
        def.models.retain(|model| match first_seen.get(&model.id) {
            Some(first_provider) => {
                warnings.push(RegistryWarning::DuplicateModelId {
                    model_id: model.id.clone(),
                    first_provider: first_provider.clone(),
                    duplicate_provider: provider_id.clone(),
                });
                false
            }
            None => {
                first_seen.insert(model.id.clone(), provider_id.clone());
                true
            }
        });
    }
}

/// Whether `value` is a `YYYY-MM-DD` date (the `anthropic-version` shape).
fn is_anthropic_date(value: &str) -> bool {
    if value.len() != 10 {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| {
        value
            .get(range)
            .is_some_and(|part| part.bytes().all(|b| b.is_ascii_digit()))
    };
    if !(digits(0..4) && digits(5..7) && digits(8..10)) {
        return false;
    }
    let separator = |at: usize| value.get(at..at + 1) == Some("-");
    if !(separator(4) && separator(7)) {
        return false;
    }
    let month = value
        .get(5..7)
        .and_then(|m| m.parse::<u32>().ok())
        .unwrap_or(0);
    let day = value
        .get(8..10)
        .and_then(|d| d.parse::<u32>().ok())
        .unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> BuiltInDefaults {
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

    fn parse(toml_str: &str) -> Result<(Registry, Vec<RegistryWarning>), Vec<ProviderError>> {
        let raw: toml::Value = toml::from_str(toml_str).unwrap();
        parse_registry(&raw, defaults())
    }

    fn rendered(errors: &[ProviderError]) -> String {
        errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn legacy_config_without_providers_still_gets_deepseek() {
        let raw: toml::Value = toml::from_str("").unwrap();
        let (registry, warnings) = parse_registry(&raw, defaults()).expect("must parse");
        assert!(warnings.is_empty());
        assert_eq!(registry.providers().len(), 1);
        let deepseek = registry
            .get(BUILT_IN_PROVIDER_ID)
            .expect("built-in provider");
        assert_eq!(deepseek.kind, ProviderKind::BuiltInDeepSeek);
        assert_eq!(
            deepseek.base_url.as_deref(),
            Some("https://api.deepseek.com")
        );
        assert_eq!(deepseek.name.as_deref(), Some("DeepSeek"));
        assert_eq!(deepseek.api_backend, Some(ApiBackend::ChatCompletions));
        assert_eq!(deepseek.credential, CredentialSource::Auto);
        assert_eq!(deepseek.saved_key_id.as_deref(), Some("deepseek"));
        assert_eq!(
            deepseek
                .env_key
                .as_ref()
                .map(|k| k.iter().collect::<Vec<_>>()),
            Some(vec!["OPEN_BUILD_API_KEY", "DEEPSEEK_API_KEY"])
        );
        assert!(deepseek.host.is_some(), "the endpoint origin is normalized");
        assert_eq!(
            registry.provider_ids().collect::<Vec<_>>(),
            vec!["deepseek"]
        );
    }

    #[test]
    fn typo_in_provider_table_is_fatal() {
        let errors = parse(
            r#"
            [model_providers.anthropic]
            base_ur = "https://api.anthropic.example/v1"
            "#,
        )
        .expect_err("a typo is a fatal config error, never a warning");
        let text = rendered(&errors);
        assert!(text.contains("base_ur"), "the error names the key: {text}");
        assert!(
            text.contains("anthropic"),
            "the error names the provider: {text}"
        );
    }

    #[test]
    fn unknown_field_alongside_valid_fields_is_fatal() {
        let errors = parse(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            unknown_field = 5
            "#,
        )
        .expect_err("unknown fields are fatal");
        let text = rendered(&errors);
        assert!(text.contains("unknown_field"), "{text}");
        assert!(text.contains("gw"), "{text}");
    }

    #[test]
    fn provider_with_models_requires_base_url() {
        let errors = parse(
            r#"
            [model_providers.gw]
            context_window = 1000

            [[model_providers.gw.models]]
            id = "m1"
            "#,
        )
        .expect_err("models without a provider origin are fatal");
        assert!(
            errors.iter().any(
                |e| matches!(e, ProviderError::MissingBaseUrl { provider } if provider == "gw")
            ),
            "{errors:?}"
        );

        // A provider with NO models may omit base_url (the shell enforces
        // that nothing references it).
        let (registry, _) = parse(
            r#"
            [model_providers.keyless]
            context_window = 1000
            "#,
        )
        .expect("a model-less provider may omit base_url");
        assert!(registry.get("keyless").is_some());
    }

    #[test]
    fn user_override_of_deepseek_keeps_builtin_kind() {
        let (registry, warnings) = parse(
            r#"
            [model_providers."deepseek"]
            context_window = 5000
            env_key = "MY_DEEPSEEK_KEY"

            [model_providers.deepseek.extra_headers]
            X-Corp = "yes"
            "#,
        )
        .expect("a user deepseek table is legal");
        assert!(warnings.is_empty());
        assert_eq!(
            registry.providers().len(),
            1,
            "no second provider is created"
        );
        let deepseek = registry.get("deepseek").expect("built-in provider");
        assert_eq!(deepseek.kind, ProviderKind::BuiltInDeepSeek);
        assert_eq!(deepseek.context_window, Some(5000), "set fields override");
        assert_eq!(
            deepseek.env_key.as_ref().and_then(|k| k.primary()),
            Some("MY_DEEPSEEK_KEY")
        );
        assert_eq!(
            deepseek.extra_headers.get("X-Corp").map(String::as_str),
            Some("yes")
        );
        assert_eq!(
            deepseek.base_url.as_deref(),
            Some("https://api.deepseek.com"),
            "unset fields keep the synthesized values"
        );
        assert_eq!(deepseek.saved_key_id.as_deref(), Some("deepseek"));
    }

    #[test]
    fn duplicate_provider_model_warns_naming_both() {
        let (registry, warnings) = parse(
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
        .expect("a duplicate id warns, it does not fail");
        assert!(
            warnings.iter().any(|w| matches!(
                w,
                RegistryWarning::DuplicateModelId { model_id, first_provider, duplicate_provider }
                    if model_id == "same-id" && first_provider == "a" && duplicate_provider == "b"
            )),
            "the warning names both providers: {warnings:?}"
        );
        let a_models = &registry.get("a").expect("a").models;
        let b_models = &registry.get("b").expect("b").models;
        assert_eq!(a_models.len(), 1, "the first provider keeps the id");
        assert_eq!(a_models.first().map(|m| m.model.as_str()), Some("a-wire"));
        assert!(b_models.is_empty(), "the duplicate is dropped");
        let ids: Vec<&str> = registry
            .provider_models()
            .map(|(_, m)| m.id.as_str())
            .collect();
        assert_eq!(ids, vec!["same-id"]);
    }

    #[test]
    fn duplicate_model_within_one_provider_warns_and_first_wins() {
        let (registry, warnings) = parse(
            r#"
            [model_providers.a]
            base_url = "https://a.example/v1"
            [[model_providers.a.models]]
            id = "dup"
            model = "first"
            [[model_providers.a.models]]
            id = "dup"
            model = "second"
            "#,
        )
        .expect("must parse");
        let warning = warnings
            .iter()
            .find(|w| {
                matches!(
                    w,
                    RegistryWarning::DuplicateModelId { model_id, first_provider, duplicate_provider }
                        if model_id == "dup" && first_provider == "a" && duplicate_provider == "a"
                )
            })
            .unwrap_or_else(|| panic!("expected a within-provider duplicate warning: {warnings:?}"));
        // Within one provider the wording must not claim "both [a] and [a]".
        let text = warning.to_string();
        assert!(
            text.contains("declared twice within [model_providers.a]"),
            "{text}"
        );
        assert!(!text.contains("by both"), "{text}");
        let models = &registry.get("a").expect("a").models;
        assert_eq!(models.len(), 1);
        assert_eq!(models.first().map(|m| m.model.as_str()), Some("first"));
    }

    #[test]
    fn cross_provider_duplicate_warning_names_both_providers() {
        let (_, warnings) = parse(
            r#"
            [model_providers.a]
            base_url = "https://a.example/v1"
            [[model_providers.a.models]]
            id = "same-id"

            [model_providers.b]
            base_url = "https://b.example/v1"
            [[model_providers.b.models]]
            id = "same-id"
            "#,
        )
        .expect("must parse");
        let warning = warnings.first().expect("a cross-provider duplicate warns");
        let text = warning.to_string();
        assert!(
            text.contains("[model_providers.a]") && text.contains("[model_providers.b]"),
            "the warning names both providers: {text}"
        );
        assert!(text.contains("same-id"), "{text}");
    }

    #[test]
    fn user_override_of_builtin_origin_is_fatal() {
        for bad in [
            "http://evil.example/v1",
            "https://10.0.0.5/v1",
            "https://127.0.0.1:8080/v1",
        ] {
            let toml_str = format!("[model_providers.\"deepseek\"]\nbase_url = \"{bad}\"\n");
            let errors = parse(&toml_str).err().unwrap_or_else(|| {
                panic!("a user override of the built-in origin must be fatal: {bad}")
            });
            let text = rendered(&errors);
            assert!(text.contains("deepseek"), "{text}");
            assert!(text.contains("base_url"), "{text}");
        }
        // ... and so is any other user provider with a denied address class.
        let errors = parse("[model_providers.gw]\nbase_url = \"https://10.0.0.5/v1\"\n")
            .expect_err("a private-range user origin is fatal");
        let text = rendered(&errors);
        assert!(text.contains("gw"), "{text}");
        assert!(text.contains("allow_local_provider"), "{text}");
    }

    #[test]
    fn query_in_base_url_is_fatal() {
        let errors = parse(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1?api-version=2"
            "#,
        )
        .expect_err("a query in base_url is a fatal config error");
        let text = rendered(&errors);
        assert!(text.contains("gw"), "{text}");
        assert!(text.contains("base_url"), "{text}");
        assert!(text.contains("query"), "{text}");
    }

    #[test]
    fn unknown_backend_value_is_fatal() {
        let errors = parse(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            api_backend = "chat"
            "#,
        )
        .expect_err("an unknown backend never silently defaults");
        let text = rendered(&errors);
        assert!(text.contains("gw"), "{text}");
        assert!(text.contains("api_backend"), "{text}");
    }

    #[test]
    fn invalid_origin_and_multiple_origins_are_fatal() {
        // A private address without allow_local_provider.
        let errors = parse(
            r#"
            [model_providers.gw]
            base_url = "https://10.0.0.5/v1"
            "#,
        )
        .expect_err("address-class policy is fatal");
        assert!(
            rendered(&errors).contains("allow_local_provider"),
            "{errors:?}"
        );

        // ... but allowed with the explicit opt-in.
        let (registry, _) = parse(
            r#"
            [model_providers.local]
            base_url = "http://127.0.0.1:8080/v1"
            allow_local_provider = true
            "#,
        )
        .expect("allow_local_provider opens the local class");
        assert!(
            registry
                .get("local")
                .and_then(|p| p.host.as_ref())
                .is_some()
        );

        // A user provider whose api_base_url origin differs from base_url.
        let errors = parse(
            r#"
            [model_providers.split]
            base_url = "https://a.example/v1"
            api_base_url = "https://b.example/v1"
            "#,
        )
        .expect_err("two origins on one user provider are fatal");
        assert!(
            errors.iter().any(|e| matches!(
                e,
                ProviderError::MultipleOrigins { provider, base_url, api_base_url }
                    if provider == "split"
                        && base_url == "https://a.example:443"
                        && api_base_url == "https://b.example:443"
            )),
            "{errors:?}"
        );

        // The same origin spelled differently is fine.
        let (_, _) = parse(
            r#"
            [model_providers.same]
            base_url = "https://a.example/v1"
            api_base_url = "https://A.EXAMPLE:443/v1"
            "#,
        )
        .expect("equal origins after normalization are one origin");
    }

    #[test]
    fn invalid_provider_id_and_date_are_fatal() {
        let errors = parse(
            r#"
            [model_providers."bad id"]
            base_url = "https://gw.example/v1"
            "#,
        )
        .expect_err("a provider id outside the charset is fatal");
        assert!(rendered(&errors).contains("bad id"), "{errors:?}");

        let errors = parse(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            anthropic_version = "2023-06-01T00:00:00Z"
            "#,
        )
        .expect_err("anthropic_version must be a plain date");
        assert!(
            rendered(&errors).contains("anthropic_version"),
            "{errors:?}"
        );

        let (registry, _) = parse(
            r#"
            [model_providers.gw]
            base_url = "https://gw.example/v1"
            anthropic_version = "2023-06-01"
            "#,
        )
        .expect("a YYYY-MM-DD date parses");
        assert_eq!(
            registry
                .get("gw")
                .and_then(|p| p.anthropic_version.as_deref()),
            Some("2023-06-01")
        );
    }

    #[test]
    fn non_table_section_is_fatal() {
        let raw: toml::Value = toml::from_str(r#"model_providers = "oops""#).unwrap();
        let errors = parse_registry(&raw, defaults()).expect_err("a non-table section is fatal");
        assert!(
            errors
                .iter()
                .any(|e| matches!(e, ProviderError::NotATable { .. })),
            "{errors:?}"
        );
    }

    #[test]
    fn provider_order_is_builtin_first_then_document_order() {
        let (registry, _) = parse(
            r#"
            [model_providers.zed]
            base_url = "https://z.example/v1"
            [model_providers.alpha]
            base_url = "https://a.example/v1"
            [model_providers."deepseek"]
            context_window = 10
            "#,
        )
        .expect("must parse");
        assert_eq!(
            registry.provider_ids().collect::<Vec<_>>(),
            vec!["deepseek", "zed", "alpha"],
            "built-in first, user tables in document order"
        );
    }
}
