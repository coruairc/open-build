//! First-party API-key environment primitives.
//!
//! Only the env-key checks the auth subsystem itself needs live here. The ACP
//! `auth_methods` list-building surface (`build_auth_methods`,
//! `AuthMethodsBuildInputs`, `should_advertise_xai_api_key`, ...) stays in
//! `xai_grok_shell::agent::auth_method`, which depends on shell's `ModelEntry`.

use std::sync::{OnceLock, RwLock};

/// Primary env var that supplies the API key.
///
/// Kept as a constant so test code and the production check stay in sync.
pub const API_KEY_ENV_VAR: &str = "OPEN_BUILD_API_KEY";

/// Legacy branded alias for the primary key.
/// Checked as a read fallback when `OPEN_BUILD_API_KEY` is not set; warns once.
pub const LEGACY_API_KEY_ENV_VAR: &str = "DEEPSEEK_BUILD_API_KEY"; // egress-allow: legacy-branding legacy provider credential alias

/// The DeepSeek vendor credential. Kept as its own name; it is not a product
/// rename target.
pub const VENDOR_API_KEY_ENV_VAR: &str = "DEEPSEEK_API_KEY";

/// Deprecated alias for [`API_KEY_ENV_VAR`]; existing call sites keep compiling.
pub const XAI_API_KEY_ENV_VAR: &str = API_KEY_ENV_VAR;

/// Deprecated alias for [`LEGACY_API_KEY_ENV_VAR`].
pub const LEGACY_XAI_API_KEY_ENV_VAR: &str = LEGACY_API_KEY_ENV_VAR;

/// Warn once per process when the legacy branded key supplies the value.
fn warn_legacy_api_key_once() {
    static WARNED: OnceLock<()> = OnceLock::new();
    WARNED.get_or_init(|| {
        tracing::warn!(
            variable = LEGACY_API_KEY_ENV_VAR,
            preferred = API_KEY_ENV_VAR,
            "using the legacy API-key environment variable; prefer the new name"
        );
    });
}

/// Runtime-loaded keys live here instead of the process env: `set_var` races C `getenv` on other threads (DNS, libgit2).
static RUNTIME_API_KEY: RwLock<Option<String>> = RwLock::new(None);

pub fn set_runtime_xai_api_key(key: &str) {
    *RUNTIME_API_KEY
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(key.to_owned());
}

/// Falls back to the process env; an inherited key can only be removed by the shell that exported it.
pub fn clear_runtime_xai_api_key() {
    *RUNTIME_API_KEY
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
}

/// Treat a blank value as unset: an exported-but-blank credential is not usable
/// and must not mask a lower-precedence fallback.
fn non_blank(value: String) -> Result<String, std::env::VarError> {
    if value.trim().is_empty() {
        Err(std::env::VarError::NotPresent)
    } else {
        Ok(value)
    }
}

/// `std::env::var` that also sees the runtime key when `name` is the primary
/// `OPEN_BUILD_API_KEY`. Blank values count as unset, including a blank runtime
/// override, so a later tier can supply the key.
pub fn read_env_var(name: &str) -> Result<String, std::env::VarError> {
    if name == API_KEY_ENV_VAR
        && let Some(key) = RUNTIME_API_KEY
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
        && !key.trim().is_empty()
    {
        return Ok(key);
    }
    std::env::var(name).and_then(non_blank)
}

/// Read the API key from the runtime override or the environment.
///
/// Precedence: `OPEN_BUILD_API_KEY`, then the legacy branded key (warn once),
/// then the DeepSeek vendor `DEEPSEEK_API_KEY`.
pub fn read_xai_api_key_env() -> Result<String, std::env::VarError> {
    if let Ok(key) = read_env_var(API_KEY_ENV_VAR) {
        return Ok(key);
    }
    if let Ok(key) = read_env_var(LEGACY_API_KEY_ENV_VAR) {
        warn_legacy_api_key_once();
        return Ok(key);
    }
    read_env_var(VENDOR_API_KEY_ENV_VAR)
}

/// Returns `true` if any of the three API-key env names is set.
pub fn has_xai_api_key_env() -> bool {
    read_xai_api_key_env().is_ok()
}

/// Resolve the API key with the documented precedence: `OPEN_BUILD_API_KEY`,
/// then the legacy branded key, then `DEEPSEEK_API_KEY`, then the saved
/// credentials file.
///
/// `load_saved` is injected so tests can exercise precedence without touching
/// the process-wide deepseek-build home.
pub fn resolve_xai_api_key_with(
    load_saved: impl FnOnce() -> Result<Option<String>, crate::credentials_store::CredentialsError>,
) -> Result<Option<String>, crate::credentials_store::CredentialsError> {
    if let Ok(key) = read_xai_api_key_env() {
        return Ok(Some(key));
    }
    load_saved()
}

/// Resolve the API key from the environment, falling back to the saved file.
///
/// File errors (for example insecure permissions) are returned so the caller can
/// show the path and the fix; the key itself is never part of the error.
pub fn resolve_xai_api_key() -> Result<Option<String>, crate::credentials_store::CredentialsError> {
    resolve_xai_api_key_with(crate::credentials_store::read_saved_api_key)
}

/// Whether an environment or saved key is available.
pub fn has_xai_api_key() -> bool {
    matches!(resolve_xai_api_key(), Ok(Some(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use xai_grok_test_support::EnvGuard;

    fn clear_env() -> (EnvGuard, EnvGuard, EnvGuard) {
        (
            EnvGuard::unset(API_KEY_ENV_VAR),
            EnvGuard::unset(LEGACY_API_KEY_ENV_VAR),
            EnvGuard::unset(VENDOR_API_KEY_ENV_VAR),
        )
    }

    #[test]
    #[serial]
    fn primary_env_wins_over_saved_file() {
        let _env = clear_env();
        let _primary = EnvGuard::set(XAI_API_KEY_ENV_VAR, "env-primary");
        let resolved = resolve_xai_api_key_with(|| Ok(Some("saved-key".into()))).unwrap();
        assert_eq!(resolved.as_deref(), Some("env-primary"));
    }

    #[test]
    #[serial]
    fn legacy_env_wins_over_saved_file() {
        let _env = clear_env();
        let _legacy = EnvGuard::set(LEGACY_API_KEY_ENV_VAR, "env-legacy");
        let resolved = resolve_xai_api_key_with(|| Ok(Some("saved-key".into()))).unwrap();
        assert_eq!(resolved.as_deref(), Some("env-legacy"));
    }

    /// All four tiers: new primary, legacy branded, vendor, then the saved file.
    #[test]
    #[serial]
    fn api_key_precedence_is_new_legacy_vendor_saved() {
        let _env = clear_env();

        // Saved file is the last tier.
        assert_eq!(
            resolve_xai_api_key_with(|| Ok(Some("saved-key".into())))
                .unwrap()
                .as_deref(),
            Some("saved-key")
        );

        {
            let _vendor = EnvGuard::set(VENDOR_API_KEY_ENV_VAR, "vendor-key");
            assert_eq!(
                resolve_xai_api_key_with(|| Ok(Some("saved-key".into())))
                    .unwrap()
                    .as_deref(),
                Some("vendor-key")
            );
        }

        {
            let _legacy = EnvGuard::set(LEGACY_API_KEY_ENV_VAR, "legacy-key");
            let _vendor = EnvGuard::set(VENDOR_API_KEY_ENV_VAR, "vendor-key");
            assert_eq!(
                resolve_xai_api_key_with(|| Ok(Some("saved-key".into())))
                    .unwrap()
                    .as_deref(),
                Some("legacy-key")
            );
        }

        {
            let _new = EnvGuard::set(API_KEY_ENV_VAR, "new-key");
            let _legacy = EnvGuard::set(LEGACY_API_KEY_ENV_VAR, "legacy-key");
            let _vendor = EnvGuard::set(VENDOR_API_KEY_ENV_VAR, "vendor-key");
            assert_eq!(
                resolve_xai_api_key_with(|| Ok(Some("saved-key".into())))
                    .unwrap()
                    .as_deref(),
                Some("new-key")
            );
            assert_eq!(read_xai_api_key_env().unwrap(), "new-key");
        }
    }

    #[test]
    #[serial]
    fn blank_api_key_env_values_do_not_mask_fallbacks() {
        let _env = clear_env();

        for blank in ["", "   ", "\t"] {
            let _new = EnvGuard::set(API_KEY_ENV_VAR, blank);
            let _legacy = EnvGuard::set(LEGACY_API_KEY_ENV_VAR, "legacy-key");
            let _vendor = EnvGuard::set(VENDOR_API_KEY_ENV_VAR, "vendor-key");
            assert_eq!(
                resolve_xai_api_key_with(|| Ok(Some("saved-key".into())))
                    .unwrap()
                    .as_deref(),
                Some("legacy-key"),
                "blank primary {blank:?} must fall through to the legacy key"
            );
        }

        {
            let _new = EnvGuard::unset(API_KEY_ENV_VAR);
            let _legacy = EnvGuard::set(LEGACY_API_KEY_ENV_VAR, " ");
            let _vendor = EnvGuard::set(VENDOR_API_KEY_ENV_VAR, "vendor-key");
            assert_eq!(
                resolve_xai_api_key_with(|| Ok(Some("saved-key".into())))
                    .unwrap()
                    .as_deref(),
                Some("vendor-key"),
                "blank legacy key must fall through to the vendor key"
            );
        }

        {
            let _new = EnvGuard::unset(API_KEY_ENV_VAR);
            let _legacy = EnvGuard::unset(LEGACY_API_KEY_ENV_VAR);
            let _vendor = EnvGuard::set(VENDOR_API_KEY_ENV_VAR, "\n");
            assert_eq!(
                resolve_xai_api_key_with(|| Ok(Some("saved-key".into())))
                    .unwrap()
                    .as_deref(),
                Some("saved-key"),
                "blank vendor key must fall through to the saved file"
            );
        }

        {
            set_runtime_xai_api_key("   ");
            let _legacy = EnvGuard::set(LEGACY_API_KEY_ENV_VAR, "legacy-key");
            let resolved = read_xai_api_key_env();
            clear_runtime_xai_api_key();
            assert_eq!(
                resolved.unwrap(),
                "legacy-key",
                "a blank runtime override must fall through to the legacy key"
            );
        }
    }

    #[test]
    #[serial]
    fn saved_file_is_used_only_when_no_env_is_set() {
        let _env = clear_env();
        let resolved = resolve_xai_api_key_with(|| Ok(Some("saved-key".into()))).unwrap();
        assert_eq!(resolved.as_deref(), Some("saved-key"));
    }

    #[test]
    #[serial]
    fn no_env_and_no_file_is_none() {
        let _env = clear_env();
        let resolved = resolve_xai_api_key_with(|| Ok(None)).unwrap();
        assert_eq!(resolved, None);
    }

    #[test]
    #[serial]
    fn file_error_is_propagated_when_no_env_is_set() {
        let _env = clear_env();
        let err =
            resolve_xai_api_key_with(|| Err(crate::credentials_store::CredentialsError::EmptyKey))
                .unwrap_err();
        assert!(err.to_string().contains("must not be empty"));
    }
}
