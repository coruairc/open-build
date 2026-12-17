//! Model-id resolution: catalog keys, routing slugs, and selection.

use indexmap::IndexMap;

use super::ModelGlobSet;
use crate::agent::config::{self, ModelEntry};
use agent_client_protocol as acp;
use xai_grok_sampling_types::ReasoningEffort;

/// Which sources feed the model catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CatalogSource {
    /// The local bundled catalog plus every `[model.<id>]` table.
    Standard,
    /// External auth with a configured models endpoint. Built-in and bundled models never appear.
    ModelsEndpoint,
}

impl CatalogSource {
    pub(crate) fn for_config(cfg: &config::Config) -> Self {
        if cfg.grok_com_config.auth_provider_command.is_some()
            && cfg.endpoints.has_custom_endpoint()
        {
            CatalogSource::ModelsEndpoint
        } else {
            CatalogSource::Standard
        }
    }
}

/// The id used when the catalog has no usable model.
pub(crate) fn fallback_model_id(cfg: &config::Config, preferred: Option<&str>) -> String {
    match CatalogSource::for_config(cfg) {
        CatalogSource::Standard => crate::models::default_model().to_owned(),
        CatalogSource::ModelsEndpoint => preferred.unwrap_or_default().to_owned(),
    }
}

/// The outcome of a provider-qualified or bare catalog lookup (D-09-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CatalogKeyMatch {
    /// Exactly one catalog entry matched; carries its catalog key.
    Resolved(String),
    /// Several entries match a bare id. Ambiguity is a hard resolution
    /// failure surfaced to the caller (T-09-08), never a silent last-wins;
    /// the carrier lists the matching catalog keys for the message.
    Ambiguous(Vec<String>),
    /// Nothing matched: an unknown key, an invalid or unknown provider id, or
    /// an empty remainder.
    NotFound,
}

/// Resolve a user query — a catalog key, a `provider/model` qualified id, or
/// a bare wire id — to a catalog key.
///
/// Order: exact catalog key first (case-sensitive), then a qualified
/// `provider/remainder` (the provider part must be a valid registry id and
/// the remainder must equal one of the provider's entries' catalog key, wire
/// model id, or display name; a unique match wins), then a bare id through
/// the legacy `has_model_id` scan restricted to a unique match. When several
/// entries match a bare id, a unique **selectable** match still resolves (a
/// hidden alias must not make a visible model unaddressable); anything else
/// is [`CatalogKeyMatch::Ambiguous`].
///
/// Pure over the in-memory catalog: no config load, no auth commands.
pub(crate) fn resolve_qualified_catalog_key(
    models: &IndexMap<String, ModelEntry>,
    query: &str,
) -> CatalogKeyMatch {
    if models.contains_key(query) {
        return CatalogKeyMatch::Resolved(query.to_owned());
    }
    if let Some((provider, remainder)) = query.split_once('/') {
        if remainder.is_empty() || xai_grok_providers::ProviderId::new(provider).is_err() {
            return CatalogKeyMatch::NotFound;
        }
        let matches: Vec<String> = models
            .iter()
            .filter(|(key, entry)| {
                entry.info.provider_id.as_deref() == Some(provider)
                    && (key.as_str() == remainder
                        || entry.info.model == remainder
                        || entry.info.name.as_deref() == Some(remainder))
            })
            .map(|(key, _)| key.clone())
            .collect();
        return match matches.len() {
            1 => CatalogKeyMatch::Resolved(matches.into_iter().next().unwrap_or_default()),
            0 => CatalogKeyMatch::NotFound,
            _ => CatalogKeyMatch::Ambiguous(matches),
        };
    }
    let matches: Vec<&String> = models
        .iter()
        .filter(|(_, entry)| entry.info.has_model_id(query))
        .map(|(key, _)| key)
        .collect();
    match matches.len() {
        0 => CatalogKeyMatch::NotFound,
        1 => CatalogKeyMatch::Resolved((*matches.first().expect("len 1")).clone()),
        _ => {
            let selectable: Vec<&String> = matches
                .iter()
                .copied()
                .filter(|key| {
                    models
                        .get(*key)
                        .is_some_and(|entry| entry.info.user_selectable)
                })
                .collect();
            match selectable.len() {
                1 => CatalogKeyMatch::Resolved((*selectable.first().expect("len 1")).clone()),
                _ => {
                    let report = if selectable.is_empty() {
                        matches
                    } else {
                        selectable
                    };
                    CatalogKeyMatch::Ambiguous(report.into_iter().cloned().collect())
                }
            }
        }
    }
}

/// Map a model id (catalog key, `provider/model`, or routing slug) to its
/// catalog key. An ambiguous bare id resolves to `None` (with a warning),
/// never to a silent last-wins pick.
pub(crate) fn resolve_catalog_key(
    models: &IndexMap<String, ModelEntry>,
    id: &acp::ModelId,
) -> Option<acp::ModelId> {
    match resolve_qualified_catalog_key(models, id.0.as_ref()) {
        CatalogKeyMatch::Resolved(key) => Some(acp::ModelId::new(key)),
        CatalogKeyMatch::Ambiguous(matches) => {
            tracing::warn!(
                query = %id.0.as_ref(),
                matches = ?matches,
                "ambiguous model id; qualify it as provider/model"
            );
            None
        }
        CatalogKeyMatch::NotFound => None,
    }
}

/// The provider prefix of a provider-qualified persisted model id
/// (`provider/remainder`) when the prefix is a syntactically valid provider id.
/// Session restore uses this to keep its fallbacks from crossing providers.
pub(crate) fn qualified_provider_prefix(id: &str) -> Option<&str> {
    let (provider, remainder) = id.split_once('/')?;
    if remainder.is_empty() {
        return None;
    }
    xai_grok_providers::ProviderId::new(provider)
        .ok()
        .map(|_| provider)
}

/// Catalog key for a persisted session model id, restricted to **selectable** entries.
///
/// Resolves through the provider-aware catalog so a provider-scoped key
/// resumes the same entry (and the same provider). A missing or ambiguous
/// key yields `None` with a warning, so the caller falls back to its default
/// instead of crossing into another provider's model.
pub(crate) fn selectable_catalog_key_for_persisted(
    models: &IndexMap<String, ModelEntry>,
    available: &IndexMap<acp::ModelId, acp::ModelInfo>,
    id: &acp::ModelId,
) -> Option<acp::ModelId> {
    if available.contains_key(id) {
        return Some(id.clone());
    }
    let selectable: IndexMap<String, ModelEntry> = models
        .iter()
        .filter(|(key, _)| available.contains_key(&acp::ModelId::new((*key).clone())))
        .map(|(key, entry)| (key.clone(), entry.clone()))
        .collect();
    match resolve_qualified_catalog_key(&selectable, id.0.as_ref()) {
        CatalogKeyMatch::Resolved(key) => Some(acp::ModelId::new(key)),
        CatalogKeyMatch::Ambiguous(matches) => {
            tracing::warn!(
                persisted = %id.0.as_ref(),
                matches = ?matches,
                "persisted model id is ambiguous across providers; falling back to the default model"
            );
            None
        }
        CatalogKeyMatch::NotFound => {
            tracing::warn!(
                persisted = %id.0.as_ref(),
                "persisted model key is no longer in the catalog; falling back to the default model"
            );
            None
        }
    }
}

/// Pick the default model: CLI > env > config, then the catalog's own `default` when it is visible,
/// then the first visible model, then [`fallback_model_id`].
pub(crate) fn resolve_default_model(
    cfg: &config::Config,
    catalog: &IndexMap<String, ModelEntry>,
    is_session_auth: bool,
) -> (String, ModelEntry, config::ConfigSource) {
    let visible: IndexMap<String, ModelEntry> = catalog
        .iter()
        .filter(|(_, e)| e.info.visible_for_auth(is_session_auth) && e.info.user_selectable)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let model_pref = config::resolve_string_flag(
        cfg.default_model_override.as_deref(),
        "OPEN_BUILD_DEFAULT_MODEL",
        cfg.models.default.as_deref(),
        None,
    );

    let first_or_fallback = || -> (String, ModelEntry) {
        // With no CLI/env/`[models] default` preference, `default_models.json`
        // is the authority: prefer the catalog's declared default when it is
        // visible and selectable. A hidden or disabled default deliberately
        // falls through to the first visible entry, so an unselectable id is
        // never returned. Picker order is unaffected.
        if let Some((key, entry)) = visible.get_key_value(crate::models::default_model()) {
            return (key.clone(), entry.clone());
        }
        if let Some((key, first)) = visible.first() {
            return (key.clone(), first.clone());
        }
        if let Some((key, entry)) = catalog.iter().find(|(_, e)| e.info.user_selectable) {
            tracing::warn!("no auth-visible selectable model; using first selectable entry");
            return (key.clone(), entry.clone());
        }
        let local_pref = model_pref.as_ref().filter(|p| {
            matches!(
                p.source,
                config::ConfigSource::Cli
                    | config::ConfigSource::Env
                    | config::ConfigSource::Config
            )
        });
        let default_id = fallback_model_id(cfg, local_pref.map(|p| p.value.as_str()));
        tracing::warn!(model = %default_id, "no selectable models; using the fallback model id");
        let mut entry = ModelEntry::fallback(&default_id, &cfg.endpoints);
        entry.info.user_selectable = model_is_allowlisted(cfg, &default_id, &default_id);
        (default_id, entry)
    };

    match &model_pref {
        None => {
            let (key, first) = first_or_fallback();
            (key, first, config::ConfigSource::Default)
        }
        Some(pref) => {
            // Provider-aware lookup: exact catalog key, then `provider/model`
            // qualified, then a unique bare match. An ambiguous bare default
            // falls back instead of silently picking a provider (T-09-08).
            let found = match resolve_qualified_catalog_key(&visible, &pref.value) {
                CatalogKeyMatch::Resolved(key) => visible.get_key_value(&key),
                CatalogKeyMatch::Ambiguous(matches) => {
                    tracing::warn!(
                        model_id = %pref.value, source = %pref.source, matches = ?matches,
                        "ambiguous model preference; qualify it as provider/model — falling back"
                    );
                    None
                }
                CatalogKeyMatch::NotFound => None,
            };

            if let Some((key, entry)) = found {
                (key.clone(), entry.clone(), pref.source)
            } else {
                let is_explicit = matches!(
                    pref.source,
                    config::ConfigSource::Cli
                        | config::ConfigSource::Env
                        | config::ConfigSource::Config
                );
                if is_explicit {
                    tracing::warn!(
                        model_id = %pref.value, source = %pref.source,
                        "preferred model not in available models, falling back"
                    );
                }
                let (key, first) = first_or_fallback();
                (key, first, config::ConfigSource::Default)
            }
        }
    }
}

/// Keep the picker projection of `catalog` (`ModelInfo::is_picker_eligible`) in ACP wire format.
///
/// Plan 09-02: an entry whose provider has no resolving credential leaves the
/// picker silently (D-09-04) — `credentials_resolvable()` is side-effect free
/// (no auth command ever runs). A session-authenticated user keeps the
/// built-in/standalone models whose origin is the login authority, because
/// their credential is the session itself.
pub(crate) fn available_models(
    catalog: &IndexMap<String, ModelEntry>,
    is_session_auth: bool,
) -> IndexMap<acp::ModelId, acp::ModelInfo> {
    let visible: IndexMap<String, ModelEntry> = catalog
        .iter()
        .filter(|(_, e)| {
            e.info.is_picker_eligible(is_session_auth)
                && (e.credentials_resolvable() || (is_session_auth && e.session_origin_eligible()))
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    config::to_acp_model_info(&visible)
}

/// Resolved allowlist: fleet pin, user/project list, or unrestricted.
enum EffectiveAllowlist<'a> {
    Unrestricted,
    Invalid,
    User(&'a [String]),
    Fleet(&'a [String]),
}

fn effective_allowlist(cfg: &config::Config) -> EffectiveAllowlist<'_> {
    use crate::agent::config::AllowlistPin;
    match cfg.requirements.allowed_models.pin_ref() {
        Some(AllowlistPin::FailClosed) => EffectiveAllowlist::Invalid,
        Some(AllowlistPin::List(patterns)) if patterns.is_empty() => {
            EffectiveAllowlist::Unrestricted
        }
        Some(AllowlistPin::List(patterns)) => EffectiveAllowlist::Fleet(patterns),
        None => match cfg.models.allowed_models.as_deref() {
            Some(patterns) if !patterns.is_empty() => EffectiveAllowlist::User(patterns),
            _ => EffectiveAllowlist::Unrestricted,
        },
    }
}

impl EffectiveAllowlist<'_> {
    fn is_unrestricted(&self) -> bool {
        matches!(self, Self::Unrestricted)
    }

    fn is_fleet(&self) -> bool {
        matches!(self, Self::Fleet(_) | Self::Invalid)
    }

    fn is_selected(&self, key: &str, model: &str) -> bool {
        match self {
            Self::Unrestricted => true,
            Self::Invalid => false,
            Self::Fleet(patterns) | Self::User(patterns) => {
                match ModelGlobSet::compile(Some(patterns)) {
                    Ok(None) => true,
                    Ok(Some(set)) => {
                        if matches!(self, Self::Fleet(_)) {
                            set.matches_model(model)
                        } else {
                            set.matches(key, model)
                        }
                    }
                    Err(_) => false,
                }
            }
        }
    }

    fn apply_selectability(&self, catalog: &mut IndexMap<String, ModelEntry>) {
        match self {
            Self::Unrestricted => {
                for entry in catalog.values_mut() {
                    entry.info.user_selectable = true;
                }
            }
            Self::Invalid => {
                for entry in catalog.values_mut() {
                    entry.info.user_selectable = false;
                }
            }
            Self::Fleet(patterns) | Self::User(patterns) => {
                match ModelGlobSet::compile(Some(patterns)) {
                    Ok(None) => {
                        for entry in catalog.values_mut() {
                            entry.info.user_selectable = true;
                        }
                    }
                    Ok(Some(set)) => {
                        let fleet = matches!(self, Self::Fleet(_));
                        for (key, entry) in catalog.iter_mut() {
                            entry.info.user_selectable = if fleet {
                                set.matches_model(&entry.model)
                            } else {
                                set.matches(key, &entry.model)
                            };
                        }
                    }
                    Err(bad) => {
                        tracing::error!(
                            patterns = ?bad,
                            "allowed_models: invalid glob(s); marking nothing selectable"
                        );
                        for entry in catalog.values_mut() {
                            entry.info.user_selectable = false;
                        }
                    }
                }
            }
        }
    }
}

/// Catalog-key match is user-config only. A fleet pin matches the routing
/// slug so a user `[model.deepseek-4-anything]` cannot satisfy `deepseek-4*`.
fn model_is_allowlisted(cfg: &config::Config, key: &str, model: &str) -> bool {
    effective_allowlist(cfg).is_selected(key, model)
}

pub(crate) fn allowlist_denied_message(cfg: &config::Config) -> &'static str {
    if effective_allowlist(cfg).is_fleet() {
        "This model isn't allowed by your organization's policy. Contact your administrator."
    } else {
        "This model isn't allowed by your allowed_models setting."
    }
}

pub(crate) fn allowlist_excludes_all_message(cfg: &config::Config) -> String {
    match effective_allowlist(cfg) {
        EffectiveAllowlist::Invalid => {
            "The organization model policy is invalid. Contact your administrator.".to_owned()
        }
        EffectiveAllowlist::Fleet(_) => {
            "None of your models are allowed by your organization's policy. Contact your administrator."
                .to_owned()
        }
        _ => "None of your models are allowed by allowed_models. \
             Broaden it or remove it from your config, then restart."
            .to_owned(),
    }
}

/// Single source of truth for the catalog.
/// It keeps the sources [`CatalogSource`] allows, then applies `disabled_models`, `allowed_models`, and `hidden_models`.
pub(crate) fn resolve_model_catalog(
    cfg: &config::Config,
    prefetched: Option<IndexMap<String, ModelEntry>>,
) -> IndexMap<String, ModelEntry> {
    let mut catalog: IndexMap<String, ModelEntry> = config::resolve_model_list(cfg, prefetched);

    if let Ok(Some(disabled)) = ModelGlobSet::compile(cfg.models.disabled_models.as_deref()) {
        let before = catalog.len();
        catalog.retain(|key, entry| !disabled.matches(key, &entry.model));
        let removed = before - catalog.len();
        if removed > 0 {
            tracing::info!(count = removed, "disabled_models: removed from catalog");
        }
    }

    effective_allowlist(cfg).apply_selectability(&mut catalog);

    if let Ok(Some(hidden)) = ModelGlobSet::compile(cfg.models.hidden_models.as_deref()) {
        for (key, entry) in catalog.iter_mut() {
            if hidden.matches(key, &entry.model) {
                entry.info.hidden = true;
            }
        }
    }

    if let Some(effort) = cfg.models.default_reasoning_effort
        && let Some(default_id) = cfg.models.default.as_deref()
        && let Some(entry) = catalog.get_mut(default_id)
        && entry.info.supports_reasoning_effort
    {
        stamp_effort(&mut entry.info, effort);
    }

    if let Some(effort) = cfg.reasoning_effort_override {
        for entry in catalog.values_mut() {
            if model_offers_reasoning_effort(&entry.info, effort) {
                stamp_effort(&mut entry.info, effort);
            }
        }
    }

    catalog
}

/// The entry keeps its own model id, and `model_at` picks the id for this effort when a request is prepared.
fn stamp_effort(info: &mut config::ModelInfo, effort: ReasoningEffort) {
    info.reasoning_effort = Some(effort);
}

/// Whether `effort` is a value this model will accept on the wire.
fn model_offers_reasoning_effort(info: &config::ModelInfo, effort: ReasoningEffort) -> bool {
    if !info.supports_reasoning_effort {
        return false;
    }
    if info.reasoning_efforts.is_empty() {
        matches!(
            effort,
            ReasoningEffort::Low
                | ReasoningEffort::Medium
                | ReasoningEffort::High
                | ReasoningEffort::Xhigh
        )
    } else {
        info.reasoning_efforts.iter().any(|opt| opt.value == effort)
    }
}

/// True when an active `allowed_models` allowlist leaves no selectable model.
pub(crate) fn allowlist_matches_nothing(
    cfg: &config::Config,
    catalog: &IndexMap<String, ModelEntry>,
) -> bool {
    !effective_allowlist(cfg).is_unrestricted() && !catalog.values().any(|e| e.info.user_selectable)
}

/// The message that blocks prompts when the catalog is empty.
pub(crate) fn models_endpoint_empty_message(cfg: &config::Config) -> String {
    let url = cfg.endpoints.resolve_models_list_url();
    format!(
        "No models are available: {url} returned none or could not be reached. \
         Check the endpoint and your login, then try again."
    )
}

/// The error a subagent `Task.model` slug produces when it is not a selectable catalog entry.
pub(crate) fn task_model_error_for_catalog(
    requested: &str,
    available: &IndexMap<String, ModelEntry>,
    is_session_auth: bool,
) -> Option<String> {
    let is_available = |entry: &ModelEntry| entry.info.is_picker_eligible(is_session_auth);
    if config::find_model_by_id(available, requested).is_some_and(&is_available) {
        return None;
    }

    let mut slugs = available
        .iter()
        .filter(|(_, entry)| is_available(entry))
        .map(|(slug, _)| slug.as_str())
        .collect::<Vec<_>>();
    slugs.sort_unstable();
    let guidance = if slugs.is_empty() {
        "No valid model slugs are currently available. Omit `model` to inherit the parent model."
            .to_string()
    } else {
        format!(
            "Valid model slugs: {}. Omit `model` to inherit the parent model.",
            slugs.join(", ")
        )
    };
    Some(format!("Unknown Task.model slug '{requested}'. {guidance}"))
}

/// Reject an `allowed_models` allowlist that leaves no selectable model, or excludes an explicitly configured default.
pub(crate) fn validate_selectable(
    cfg: &config::Config,
    catalog: &IndexMap<String, ModelEntry>,
) -> Result<(), String> {
    let allowlist = effective_allowlist(cfg);
    match allowlist {
        EffectiveAllowlist::Unrestricted => return Ok(()),
        EffectiveAllowlist::Invalid => {
            return Err(
                "The organization model policy is invalid. Contact your administrator.".to_owned(),
            );
        }
        EffectiveAllowlist::Fleet(_) | EffectiveAllowlist::User(_) => {}
    }
    if !catalog.values().any(|e| e.info.user_selectable) {
        return Err(allowlist_excludes_all_message(cfg));
    }
    for (src, id) in [
        ("default", cfg.models.default.as_deref()),
        ("-m flag", cfg.default_model_override.as_deref()),
    ] {
        if let Some(id) = id {
            // Resolve the same way `resolve_default_model` does: exact key,
            // `provider/model` qualified, or a unique bare match, so a
            // provider-qualified `-m`/default is checked against its entry.
            let entry = catalog
                .get(id)
                .or_else(|| catalog.values().find(|e| e.has_model_id(id)))
                .or_else(|| match resolve_qualified_catalog_key(catalog, id) {
                    CatalogKeyMatch::Resolved(key) => catalog.get(&key),
                    CatalogKeyMatch::Ambiguous(_) | CatalogKeyMatch::NotFound => None,
                });
            if let Some(entry) = entry
                && !entry.info.user_selectable
            {
                return Err(if allowlist.is_fleet() {
                    format!(
                        "\"{id}\" (your {src}) isn't allowed by your organization's policy. \
                         Contact your administrator."
                    )
                } else {
                    format!(
                        "\"{id}\" (your {src}) isn't allowed by allowed_models. \
                         Broaden the patterns or remove allowed_models, then try again."
                    )
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::config::Config;
    use agent_client_protocol as acp;

    /// Two providers exposing the same wire model id under distinct catalog
    /// keys — the M1 ambiguity shape. `credential = "none"` keeps the picker
    /// tests independent of the ambient credential environment.
    fn two_provider_catalog() -> IndexMap<String, ModelEntry> {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.pa]
            base_url = "https://a.example/v1"
            credential = "none"

            [[model_providers.pa.models]]
            id = "a-same"
            model = "same"
            name = "Same A"

            [model_providers.pb]
            base_url = "https://b.example/v1"
            credential = "none"

            [[model_providers.pb.models]]
            id = "b-same"
            model = "same"
            name = "Same B"

            [model_providers.pc]
            base_url = "https://c.example/v1"
            credential = "none"

            [[model_providers.pc.models]]
            id = "c-unique"
            model = "unique"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        resolve_model_catalog(&cfg, None)
    }

    #[test]
    fn qualified_id_prefers_exact_key() {
        let models = two_provider_catalog();
        // An exact catalog key wins even though the bare wire id "same" is
        // ambiguous across providers.
        assert!(matches!(
            resolve_qualified_catalog_key(&models, "a-same"),
            CatalogKeyMatch::Resolved(key) if key == "a-same"
        ));
        // A qualified query that IS an exact key also short-circuits.
        let mut models = models;
        models.insert(
            "pa/weird".to_string(),
            models.get("c-unique").expect("fixture").clone(),
        );
        assert!(matches!(
            resolve_qualified_catalog_key(&models, "pa/weird"),
            CatalogKeyMatch::Resolved(key) if key == "pa/weird"
        ));
    }

    #[test]
    fn qualified_id_matches_wire_model_and_display_name() {
        let models = two_provider_catalog();
        for (query, expected) in [
            ("pa/same", "a-same"),   // wire model id
            ("pa/Same A", "a-same"), // display name
            ("pb/same", "b-same"),
            ("pb/Same B", "b-same"),
            ("pc/unique", "c-unique"),
            ("pc/c-unique", "c-unique"), // catalog key remainder
        ] {
            assert!(
                matches!(
                    resolve_qualified_catalog_key(&models, query),
                    CatalogKeyMatch::Resolved(ref key) if key == expected
                ),
                "{query} must resolve to {expected}"
            );
        }
        // The convenience wrapper agrees.
        assert_eq!(
            resolve_catalog_key(&models, &acp::ModelId::new("pb/same")),
            Some(acp::ModelId::new("b-same"))
        );
    }

    #[test]
    fn ambiguous_bare_id_is_rejected() {
        let models = two_provider_catalog();
        match resolve_qualified_catalog_key(&models, "same") {
            CatalogKeyMatch::Ambiguous(matches) => {
                assert_eq!(matches, vec!["a-same".to_string(), "b-same".to_string()]);
            }
            other => panic!("two providers share the wire id: {other:?}"),
        }
        assert_eq!(
            resolve_catalog_key(&models, &acp::ModelId::new("same")),
            None,
            "ambiguity is a hard resolution failure, never a silent last-wins"
        );
        // A unique bare wire id still resolves.
        assert_eq!(
            resolve_catalog_key(&models, &acp::ModelId::new("unique")),
            Some(acp::ModelId::new("c-unique"))
        );
    }

    #[test]
    fn qualified_id_rejects_unknown_provider() {
        let models = two_provider_catalog();
        assert!(matches!(
            resolve_qualified_catalog_key(&models, "ghost/same"),
            CatalogKeyMatch::NotFound
        ));
        // A provider id outside the registry charset never matches.
        assert!(matches!(
            resolve_qualified_catalog_key(&models, "p a/same"),
            CatalogKeyMatch::NotFound
        ));
        assert!(resolve_catalog_key(&models, &acp::ModelId::new("ghost/same")).is_none());
    }

    #[test]
    fn empty_remainder() {
        let models = two_provider_catalog();
        assert!(matches!(
            resolve_qualified_catalog_key(&models, "pa/"),
            CatalogKeyMatch::NotFound
        ));
        assert!(matches!(
            resolve_qualified_catalog_key(&models, "/same"),
            CatalogKeyMatch::NotFound
        ));
    }

    #[test]
    fn persisted_catalog_key_resumes_with_the_same_provider() {
        let models = two_provider_catalog();
        let available = available_models(&models, true);
        assert!(available.contains_key(&acp::ModelId::new("a-same")));
        // The persisted catalog key resumes the same entry, same provider.
        let resumed =
            selectable_catalog_key_for_persisted(&models, &available, &acp::ModelId::new("a-same"))
                .expect("the persisted key resolves");
        assert_eq!(resumed, acp::ModelId::new("a-same"));
        assert_eq!(
            models
                .get(resumed.0.as_ref())
                .and_then(|e| e.info.provider_id.as_deref()),
            Some("pa"),
            "the resumed entry's provider id comes from the catalog"
        );
        // A qualified spelling of the same identity resolves identically.
        assert_eq!(
            selectable_catalog_key_for_persisted(
                &models,
                &available,
                &acp::ModelId::new("pa/same")
            ),
            Some(acp::ModelId::new("a-same"))
        );
        // A persisted wire id that is unique resumes its entry.
        assert_eq!(
            selectable_catalog_key_for_persisted(&models, &available, &acp::ModelId::new("unique")),
            Some(acp::ModelId::new("c-unique"))
        );
    }

    #[test]
    fn missing_persisted_key_falls_back_without_crossing_providers() {
        let models = two_provider_catalog();
        let available = available_models(&models, true);
        // A key that is no longer in the catalog: None, so the caller falls
        // back to its default instead of selecting another provider's model.
        assert_eq!(
            selectable_catalog_key_for_persisted(
                &models,
                &available,
                &acp::ModelId::new("gone-model")
            ),
            None
        );
        // An ambiguous bare wire id never picks one of the two providers.
        assert_eq!(
            selectable_catalog_key_for_persisted(&models, &available, &acp::ModelId::new("same")),
            None
        );
        // A qualified id for an unknown provider never crosses over.
        assert_eq!(
            selectable_catalog_key_for_persisted(
                &models,
                &available,
                &acp::ModelId::new("ghost/same")
            ),
            None
        );
    }

    #[test]
    fn qualified_provider_prefix_parses_only_valid_qualified_ids() {
        assert_eq!(qualified_provider_prefix("pa/same"), Some("pa"));
        assert_eq!(qualified_provider_prefix("pa/"), None);
        assert_eq!(qualified_provider_prefix("/same"), None);
        assert_eq!(qualified_provider_prefix("plain"), None);
        assert_eq!(qualified_provider_prefix("p a/same"), None);
    }

    #[test]
    fn picker_excludes_unresolvable_credentials() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.acme]
            base_url = "https://acme.example/v1"
            env_key = "PICKER_TEST_VAR_DEFINITELY_UNSET"

            [[model_providers.acme.models]]
            id = "acme-m"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let models = resolve_model_catalog(&cfg, None);
        let available = available_models(&models, true);
        assert!(
            !available.contains_key(&acp::ModelId::new("acme-m")),
            "a model whose provider has no resolving credential leaves the picker"
        );
    }

    #[test]
    fn credential_none_stays_visible() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.local]
            base_url = "https://local.example/v1"
            credential = "none"

            [[model_providers.local.models]]
            id = "local-m"
            "#,
        )
        .unwrap();
        let cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let models = resolve_model_catalog(&cfg, None);
        let available = available_models(&models, true);
        assert!(
            available.contains_key(&acp::ModelId::new("local-m")),
            "credential = \"none\" needs no key and stays selectable"
        );
    }

    /// `--model provider/model` (`default_model_override`, CLI source) resolves
    /// through the provider-aware lookup to the catalog key and provider.
    #[test]
    fn qualified_cli_default_override_resolves() {
        let raw_config: toml::Value = toml::from_str(
            r#"
            [model_providers.pa]
            base_url = "https://a.example/v1"
            credential = "none"

            [[model_providers.pa.models]]
            id = "a-same"
            model = "same"

            [model_providers.pb]
            base_url = "https://b.example/v1"
            credential = "none"

            [[model_providers.pb.models]]
            id = "b-same"
            model = "same"
            "#,
        )
        .unwrap();
        let mut cfg = Config::new_from_toml_cfg(&raw_config).expect("config should parse");
        let models = resolve_model_catalog(&cfg, None);
        cfg.default_model_override = Some("pb/same".to_owned());
        let (key, entry, source) = resolve_default_model(&cfg, &models, true);
        assert_eq!(key, "b-same");
        assert_eq!(entry.info.provider_id.as_deref(), Some("pb"));
        assert_eq!(source, config::ConfigSource::Cli);
    }
}
