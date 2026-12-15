//! Provider identity, credential-source vocabulary, and the raw/parsed
//! `[model_providers.<id>]` table types.
//!
//! The raw table ([`RawProviderDef`]) is the only serde-deserialized provider
//! shape and carries `#[serde(deny_unknown_fields)]`: a provider definition is
//! an egress-authorizing security boundary, so a typo is a fatal configuration
//! error, never a warning. The parsed [`ProviderDef`] carries no serde derives
//! so validation can normalize fields before anything consumes them.

use std::num::NonZeroU64;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use xai_grok_sampling_types::{ApiBackend, AuthScheme};

use crate::host::HostBinding;
use crate::model::{ProviderModelDef, RawProviderModel};

/// Maximum byte length of a provider id (`[A-Za-z0-9._-]{1,64}`).
pub const PROVIDER_ID_MAX_BYTES: usize = 64;

/// A validated provider identifier: `[A-Za-z0-9._-]{1,64}`.
///
/// Provider ids key the credentials store, the `[model_providers.<id>]`
/// tables, and the `provider/model` qualified identity, so the charset is
/// deliberately narrow: no whitespace, no `/`, no control characters.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProviderId(String);

impl ProviderId {
    /// Validate `raw` as a provider id.
    ///
    /// Rejects the empty string, anything over [`PROVIDER_ID_MAX_BYTES`]
    /// bytes, and any character outside `[A-Za-z0-9._-]`.
    pub fn new(raw: &str) -> Result<Self, ProviderIdError> {
        if raw.is_empty() {
            return Err(ProviderIdError::Empty);
        }
        if raw.len() > PROVIDER_ID_MAX_BYTES {
            return Err(ProviderIdError::TooLong {
                len: raw.len(),
                max: PROVIDER_ID_MAX_BYTES,
            });
        }
        for c in raw.chars() {
            if !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
                return Err(ProviderIdError::InvalidChar { char: c });
            }
        }
        Ok(Self(raw.to_owned()))
    }

    /// The validated id text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for ProviderId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Why a string is not a valid [`ProviderId`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderIdError {
    #[error("provider id must not be empty")]
    Empty,
    #[error("provider id is {len} bytes; the maximum is {max}")]
    TooLong { len: usize, max: usize },
    #[error("provider id contains {char:?}; only [A-Za-z0-9._-] are allowed")]
    InvalidChar { char: char },
}

/// Where a provider's credential comes from.
///
/// The resolver semantics (precedence, fail-closed behavior) land in a later
/// plan; this enum is the schema vocabulary. `auto` is the default: resolve in
/// the documented precedence order. `none` is the explicit opt-out for local
/// no-auth providers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CredentialSource {
    #[default]
    Auto,
    Saved,
    Env,
    Inline,
    AuthProvider,
    None,
}

/// Whether the provider is the synthesized built-in DeepSeek provider or a
/// user-defined `[model_providers.<id>]` table.
///
/// The built-in provider is the only one allowed to carry the legacy
/// `base_url`/`api_base_url` endpoint split, and the only one the global
/// `DEEPSEEK_API_KEY`-family credentials may reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderKind {
    BuiltInDeepSeek,
    User,
}

/// One or more environment variable names that may hold a provider API key.
///
/// Serde `untagged`: accepts a single string or an array of strings in
/// TOML/JSON, in priority order. This type performs **no** environment lookup
/// and trims nothing: names are kept exactly as authored. The shell converts
/// it into its runtime `EnvKeys` shape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EnvKeyList {
    One(String),
    Many(Vec<String>),
}

impl EnvKeyList {
    /// Build from an ordered list of names (kept verbatim).
    pub fn from_names(names: Vec<String>) -> Self {
        match names.len() {
            1 => Self::One(names.into_iter().next().unwrap_or_default()),
            _ => Self::Many(names),
        }
    }

    /// Configured names in priority order.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        let (one, many): (Option<&str>, &[String]) = match self {
            Self::One(name) => (Some(name.as_str()), [].as_slice()),
            Self::Many(names) => (None, names.as_slice()),
        };
        one.into_iter().chain(many.iter().map(String::as_str))
    }

    /// The first non-empty configured name, if any.
    pub fn primary(&self) -> Option<&str> {
        self.iter().find(|name| !name.is_empty())
    }

    /// Whether no usable name is configured.
    pub fn is_empty(&self) -> bool {
        self.primary().is_none()
    }
}

impl Default for EnvKeyList {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl std::fmt::Display for EnvKeyList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut first = true;
        for name in self.iter() {
            if !first {
                f.write_str(", ")?;
            }
            first = false;
            f.write_str(name)?;
        }
        Ok(())
    }
}

/// The raw `[model_providers.<id>]` table, exactly as authored.
///
/// This is the only serde-deserialized provider shape. Unknown fields are
/// fatal (`deny_unknown_fields`) so a typo like `base_ur` can never silently
/// drop a provider to a default origin.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RawProviderDef {
    pub name: Option<String>,
    pub base_url: Option<String>,
    /// Legacy endpoint split; reserved for the built-in `deepseek` provider.
    pub api_base_url: Option<String>,
    pub env_key: Option<EnvKeyList>,
    pub api_key: Option<String>,
    pub api_backend: Option<ApiBackend>,
    pub auth_scheme: Option<AuthScheme>,
    pub credential: Option<CredentialSource>,
    pub auth_provider: Option<String>,
    pub auth: Option<xai_grok_config_types::AuthProviderConfig>,
    pub anthropic_version: Option<String>,
    /// Whether a resolved env credential may be persisted to the credentials
    /// store for this provider. Consumed by a later plan.
    pub store: Option<bool>,
    pub extra_headers: IndexMap<String, String>,
    pub query_params: IndexMap<String, String>,
    pub env_http_headers: IndexMap<String, String>,
    pub context_window: Option<u64>,
    pub context_windows: Option<Vec<NonZeroU64>>,
    pub max_request_bytes: Option<NonZeroU64>,
    /// Explicit opt-in that opens loopback/private/link-local/CGNAT/benchmark
    /// address classes for THIS provider's origin only.
    pub allow_local_provider: bool,
    /// Provider-scoped model catalog (`[[model_providers.<id>.models]]`).
    pub models: Vec<RawProviderModel>,
}

/// A parsed, validated provider definition.
///
/// No serde: everything downstream reads validated values. `Debug` is
/// hand-written so an inline `api_key` is never printed (configs are dumped
/// into debug logs).
#[derive(Clone, PartialEq)]
pub struct ProviderDef {
    pub id: ProviderId,
    pub kind: ProviderKind,
    /// Display name for the picker / status line.
    pub name: Option<String>,
    /// Origin plus optional path prefix, exactly as authored.
    pub base_url: Option<String>,
    /// Validated/normalized form of `base_url`; `None` when unset.
    pub host: Option<HostBinding>,
    /// Legacy endpoint split (API-key auth destination). Built-in provider
    /// only: a user provider whose `api_base_url` origin differs from
    /// `base_url` is a fatal `MultipleOrigins` error.
    pub api_base_url: Option<String>,
    pub env_key: Option<EnvKeyList>,
    pub api_key: Option<String>,
    /// Wire protocol. `None` means the table did not set one; inheritance
    /// treats "unset" differently from an explicit `chat_completions`.
    pub api_backend: Option<ApiBackend>,
    pub auth_scheme: Option<AuthScheme>,
    pub credential: CredentialSource,
    pub auth_provider: Option<String>,
    pub auth: Option<xai_grok_config_types::AuthProviderConfig>,
    /// `anthropic-version` header value, validated as a `YYYY-MM-DD` date.
    pub anthropic_version: Option<String>,
    pub store: Option<bool>,
    pub extra_headers: IndexMap<String, String>,
    pub query_params: IndexMap<String, String>,
    pub env_http_headers: IndexMap<String, String>,
    pub context_window: Option<u64>,
    pub context_windows: Option<Vec<NonZeroU64>>,
    pub max_request_bytes: Option<NonZeroU64>,
    pub allow_local_provider: bool,
    /// Credentials-store entry id for this provider. Set on the built-in
    /// provider (`"deepseek"`); consumed by the credential resolver in a
    /// later plan.
    pub saved_key_id: Option<String>,
    /// Provider-scoped model catalog, in declaration order. Duplicate ids
    /// (within one provider or across providers) are already removed by the
    /// registry parser with a [`crate::RegistryWarning`].
    pub models: Vec<ProviderModelDef>,
}

impl ProviderDef {
    /// A user-kind definition with inert defaults; fields are filled by the
    /// registry parser.
    pub fn new(id: ProviderId) -> Self {
        Self {
            id,
            kind: ProviderKind::User,
            name: None,
            base_url: None,
            host: None,
            api_base_url: None,
            env_key: None,
            api_key: None,
            api_backend: None,
            auth_scheme: None,
            credential: CredentialSource::Auto,
            auth_provider: None,
            auth: None,
            anthropic_version: None,
            store: None,
            extra_headers: IndexMap::new(),
            query_params: IndexMap::new(),
            env_http_headers: IndexMap::new(),
            context_window: None,
            context_windows: None,
            max_request_bytes: None,
            allow_local_provider: false,
            saved_key_id: None,
            models: Vec::new(),
        }
    }

    /// Whether this is the synthesized built-in DeepSeek provider.
    pub fn is_built_in(&self) -> bool {
        self.kind == ProviderKind::BuiltInDeepSeek
    }
}

/// Hand-written so `{:?}` never prints the inline API key (T-09-03).
impl std::fmt::Debug for ProviderDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderDef")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("name", &self.name)
            .field("base_url", &self.base_url)
            .field("host", &self.host)
            .field("api_base_url", &self.api_base_url)
            .field("env_key", &self.env_key)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("api_backend", &self.api_backend)
            .field("auth_scheme", &self.auth_scheme)
            .field("credential", &self.credential)
            .field("auth_provider", &self.auth_provider)
            .field("auth", &self.auth)
            .field("anthropic_version", &self.anthropic_version)
            .field("store", &self.store)
            .field("extra_headers", &self.extra_headers)
            .field("query_params", &self.query_params)
            .field("env_http_headers", &self.env_http_headers)
            .field("context_window", &self.context_window)
            .field("context_windows", &self.context_windows)
            .field("max_request_bytes", &self.max_request_bytes)
            .field("allow_local_provider", &self.allow_local_provider)
            .field("saved_key_id", &self.saved_key_id)
            .field("models", &self.models)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_id_charset() {
        for ok in ["deepseek", "anthropic", "Azure-OpenAI.1", "a_b-c"] {
            let id = ProviderId::new(ok).unwrap_or_else(|e| panic!("{ok:?} must be accepted: {e}"));
            assert_eq!(id.as_str(), ok);
        }
        // Exactly at the 64-byte ceiling.
        let max = "a".repeat(PROVIDER_ID_MAX_BYTES);
        assert!(ProviderId::new(&max).is_ok());

        for bad in [
            "",
            " ",
            "has space",
            "a/b",
            "ctrl\u{1}char",
            "tab\t",
            "unicode-é",
            &"b".repeat(PROVIDER_ID_MAX_BYTES + 1),
        ] {
            assert!(ProviderId::new(bad).is_err(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn credential_source_serde() {
        #[derive(Deserialize)]
        struct Wrapper {
            #[serde(default)]
            credential: CredentialSource,
        }
        let cases = [
            ("auto", CredentialSource::Auto),
            ("saved", CredentialSource::Saved),
            ("env", CredentialSource::Env),
            ("inline", CredentialSource::Inline),
            ("auth_provider", CredentialSource::AuthProvider),
            ("none", CredentialSource::None),
        ];
        for (raw, expected) in cases {
            let parsed: Wrapper = toml::from_str(&format!("credential = \"{raw}\""))
                .unwrap_or_else(|e| panic!("{raw:?} must parse: {e}"));
            assert_eq!(parsed.credential, expected);
        }
        // Absent defaults to `auto`.
        let parsed: Wrapper = toml::from_str("").unwrap();
        assert_eq!(parsed.credential, CredentialSource::Auto);
        // Unknown strings are errors, never a silent default.
        assert!(toml::from_str::<Wrapper>("credential = \"magic\"").is_err());
        assert!(toml::from_str::<Wrapper>("credential = \"Bearer\"").is_err());
    }

    #[test]
    fn env_key_list_accepts_string_or_array() {
        #[derive(Deserialize)]
        struct Wrapper {
            env_key: EnvKeyList,
        }
        let single: Wrapper = toml::from_str("env_key = \"MY_KEY\"").unwrap();
        assert_eq!(single.env_key.primary(), Some("MY_KEY"));
        assert_eq!(single.env_key.iter().collect::<Vec<_>>(), vec!["MY_KEY"]);

        let many: Wrapper = toml::from_str("env_key = [\"FIRST\", \"SECOND\"]").unwrap();
        assert_eq!(many.env_key.primary(), Some("FIRST"));
        assert_eq!(
            many.env_key.iter().collect::<Vec<_>>(),
            vec!["FIRST", "SECOND"]
        );

        // Values are kept verbatim: nothing is trimmed silently.
        let padded: Wrapper = toml::from_str("env_key = \"  SPACED  \"").unwrap();
        assert_eq!(
            padded.env_key.iter().collect::<Vec<_>>(),
            vec!["  SPACED  "]
        );

        // An empty name is never the primary.
        let empty_first = EnvKeyList::Many(vec![String::new(), "REAL".to_owned()]);
        assert_eq!(empty_first.primary(), Some("REAL"));
    }

    #[test]
    fn raw_provider_table_denies_unknown_fields() {
        let typed: Result<RawProviderDef, _> =
            toml::from_str("base_url = \"https://api.example.com/v1\"");
        assert!(typed.is_ok(), "known fields parse");
        let typo: Result<RawProviderDef, _> =
            toml::from_str("base_ur = \"https://api.example.com\"");
        let error = typo.expect_err("an unknown field is fatal");
        let message = error.to_string();
        assert!(
            message.contains("base_ur"),
            "the error names the offending key: {message}"
        );
    }

    #[test]
    fn provider_def_debug_redacts_inline_key() {
        let mut def = ProviderDef::new(ProviderId::new("gw").unwrap());
        def.api_key = Some("sk-SUPER-SECRET-CANARY".to_owned());
        let rendered = format!("{def:?}");
        assert!(!rendered.contains("sk-SUPER-SECRET-CANARY"), "{rendered}");
        assert!(rendered.contains("<redacted>"), "{rendered}");
    }
}
