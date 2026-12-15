//! Provider registry definitions for open-build.
//!
//! This leaf crate owns the `[model_providers.<id>]` schema, its fail-closed
//! validation, provider id rules, origin (scheme/host/port) normalization with
//! SSRF address-class policy, and provider-scoped model definitions.
//!
//! A provider definition is a security and billing boundary: unknown fields,
//! missing origins, and malformed addresses are fatal here, never warnings.
//! The runtime model catalog stays in `xai-grok-shell`; this crate is data and
//! rules only — no network, no credential values, no environment lookups.
//!
//! Dependencies are limited to `serde`, `toml`, `indexmap`, `thiserror`, `url`,
//! `xai-grok-sampling-types` (the shared `ApiBackend`/`AuthScheme` vocabulary),
//! and `xai-grok-config-types` (`AuthProviderConfig`). It must never depend on
//! the shell, login, or the sampler runtime config.

#![deny(clippy::indexing_slicing)]

pub mod host;
pub mod model;
pub mod provider;
pub mod registry;

pub use host::{HostBinding, Origin, OriginError, OriginMismatch, OriginScheme, origin_allowed};
pub use model::{ModelRole, ProviderModelDef};
pub use provider::{
    CredentialSource, EnvKeyList, ProviderDef, ProviderId, ProviderIdError, ProviderKind,
};
pub use registry::{
    BUILT_IN_PROVIDER_ID, BuiltInDefaults, ProviderError, Registry, RegistryWarning, parse_registry,
};
