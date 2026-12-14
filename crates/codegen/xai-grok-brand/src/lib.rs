//! Single source of truth for the user-facing product identity.
//!
//! Internal crate and package names intentionally stay `xai-grok-*` (decision
//! D2); only the surface a user sees or configures is branded here. Every
//! user-visible name, config directory, and environment-variable prefix must
//! come from this module so a future rename is a one-file change.
//!
//! The `LEGACY_*` constants are the read-only compatibility seam for names that
//! shipped before the `open-build` rename: a caller may read the old config
//! directory, environment variable, project directory or ACP namespace when the
//! new name is absent, but must never write or emit the old name.

use std::ffi::{OsStr, OsString};

/// User-facing product name: the installed binary, usage text, and window
/// titles.
pub const NAME: &str = "open-build";

/// Directory name (no leading path) under the user's home for per-user config.
pub const CONFIG_DIR_NAME: &str = ".open-build";

/// Previous per-user config directory name, read in place only when the new
/// directory does not exist. Never written; nothing is moved or merged.
pub const LEGACY_CONFIG_DIR_NAME: &str = ".deepseek-build"; // egress-allow: legacy-branding read-only config-dir compatibility

/// Directory name (no leading path) for project-scoped config, resolved relative
/// to a repository directory (`<repo>/.ob/agents`, `.ob/config.toml`, ...).
pub const PROJECT_DIR_NAME: &str = ".ob";

/// Legacy project-scoped directory names, lower priority than [`PROJECT_DIR_NAME`].
/// Kept as read compatibility so an existing project directory keeps working.
pub const LEGACY_PROJECT_DIR_NAMES: &[&str] = &[".deepseek", ".grok"]; // egress-allow: legacy-branding read-only project-dir compatibility

/// Absolute system-wide config directory (root-owned, lowest priority).
pub const SYSTEM_CONFIG_DIR: &str = "/etc/open-build";

/// Previous system-wide config directory, read only when the new one is absent.
pub const LEGACY_SYSTEM_CONFIG_DIR: &str = "/etc/deepseek-build"; // egress-allow: legacy-branding read-only system config-dir compatibility

/// Prefix for user-facing environment variables, e.g. `OPEN_BUILD_API_KEY`.
pub const ENV_PREFIX: &str = "OPEN_BUILD";

/// Previous user-facing environment-variable prefix, read as a fallback.
pub const LEGACY_ENV_PREFIX: &str = "DEEPSEEK_BUILD"; // egress-allow: legacy-branding read-only env fallback compatibility

/// Primary environment variable that overrides the per-user home directory.
pub const HOME_ENV_VAR: &str = "OPEN_BUILD_HOME";

/// Previous home-override environment variable, read as a fallback.
pub const LEGACY_HOME_ENV_VAR: &str = "DEEPSEEK_BUILD_HOME"; // egress-allow: legacy-branding read-only home env compatibility

/// Prefix for the product's outbound HTTP request headers.
pub const HEADER_PREFIX: &str = "x-open-build";

/// Outbound ACP method namespace (`open-build/<method>`).
pub const ACP_NAMESPACE: &str = "open-build";

/// Previous ACP method namespace, accepted for inbound parsing for one release.
/// Outbound helpers never emit this value.
pub const LEGACY_ACP_NAMESPACE: &str = "deepseek-build"; // egress-allow: legacy-branding inbound ACP compatibility for one release

/// Build the canonical `OPEN_BUILD_<SUFFIX>` environment-variable name.
///
/// Prefer a `const` specific to the call site when one exists; this helper is
/// for call sites that only have the suffix at runtime.
pub fn env_var(suffix: &str) -> String {
    format!("{ENV_PREFIX}_{suffix}")
}

/// Build the previous prefixed environment-variable name ([`LEGACY_ENV_PREFIX`])
/// for read-fallback and diagnostic text.
pub fn legacy_env_var(suffix: &str) -> String {
    format!("{LEGACY_ENV_PREFIX}_{suffix}")
}

/// Which name supplied a resolved environment value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvVarSource {
    /// The new `OPEN_BUILD_*` name.
    Primary,
    /// The previous prefixed name.
    Legacy,
}

/// Pick the first present value: the new name, then the legacy name.
///
/// Empty values count as unset so an exported-but-empty variable does not mask a
/// usable legacy value (the same rule the home resolver always applied).
/// Pure: it never reads the process environment, so tests need no env mutation.
pub fn resolve_env_value<'a>(
    new: Option<&'a OsStr>,
    legacy: Option<&'a OsStr>,
) -> Option<(&'a OsStr, EnvVarSource)> {
    if let Some(value) = new.filter(|value| !value.is_empty()) {
        return Some((value, EnvVarSource::Primary));
    }
    if let Some(value) = legacy.filter(|value| !value.is_empty()) {
        return Some((value, EnvVarSource::Legacy));
    }
    None
}

/// Resolve the canonical `<ENV_PREFIX>_<SUFFIX>` first, then the legacy prefix.
///
/// Returns the value and the name that supplied it. Callers must never log the
/// value; log the variable name at most.
pub fn env_var_os_with_source(suffix: &str) -> Option<(OsString, EnvVarSource)> {
    let new = std::env::var_os(env_var(suffix));
    let legacy = std::env::var_os(legacy_env_var(suffix));
    resolve_env_value(new.as_deref(), legacy.as_deref())
        .map(|(value, source)| (value.to_os_string(), source))
}

/// Like [`env_var_os_with_source`], as a trimmed UTF-8 string with blank
/// treated as unset.
pub fn env_var_string(suffix: &str) -> Option<String> {
    let (value, _) = env_var_os_with_source(suffix)?;
    let value = value.into_string().ok()?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Project-scoped config directory names in precedence order: the current name
/// first, then the legacy compatibility names.
pub fn project_dir_names() -> Vec<&'static str> {
    std::iter::once(PROJECT_DIR_NAME)
        .chain(LEGACY_PROJECT_DIR_NAMES.iter().copied())
        .collect()
}

/// Build the canonical outbound ACP method name `open-build/<suffix>`.
pub fn acp_method(suffix: &str) -> String {
    format!("{ACP_NAMESPACE}/{suffix}")
}

/// Build the previous ACP method name ([`LEGACY_ACP_NAMESPACE`]) for inbound
/// dual-read and test fixtures only.
pub fn legacy_acp_method(suffix: &str) -> String {
    format!("{LEGACY_ACP_NAMESPACE}/{suffix}")
}

/// Whether `method` belongs to `open-build/<suffix>` or the legacy namespace.
pub fn is_acp_method(method: &str, suffix: &str) -> bool {
    let Some(namespace) = method
        .strip_suffix(suffix)
        .and_then(|head| head.strip_suffix('/'))
    else {
        return false;
    };
    namespace == ACP_NAMESPACE || namespace == LEGACY_ACP_NAMESPACE
}

/// Persisted-session update method for new writes: `_open-build/session/update`.
pub fn xai_session_update_method() -> String {
    format!("_{}/session/update", ACP_NAMESPACE)
}

/// Previous persisted-session update method, accepted on replay for one release.
pub fn legacy_xai_session_update_method() -> String {
    format!("_{}/session/update", LEGACY_ACP_NAMESPACE)
}

/// Whether `method` is the current or the legacy persisted session-update form.
pub fn is_xai_session_update_method(method: &str) -> bool {
    method == xai_session_update_method() || method == legacy_xai_session_update_method()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn surface_strings_are_consistent() {
        assert_eq!(NAME, "open-build");
        assert_eq!(CONFIG_DIR_NAME, ".open-build");
        assert_eq!(LEGACY_CONFIG_DIR_NAME, ".deepseek-build"); // egress-allow: legacy-branding legacy constant assertion
        assert_eq!(SYSTEM_CONFIG_DIR, "/etc/open-build");
        assert_eq!(LEGACY_SYSTEM_CONFIG_DIR, "/etc/deepseek-build"); // egress-allow: legacy-branding legacy constant assertion
        assert_eq!(ENV_PREFIX, "OPEN_BUILD");
        assert_eq!(LEGACY_ENV_PREFIX, "DEEPSEEK_BUILD"); // egress-allow: legacy-branding legacy constant assertion
        assert_eq!(HOME_ENV_VAR, "OPEN_BUILD_HOME");
        assert_eq!(LEGACY_HOME_ENV_VAR, "DEEPSEEK_BUILD_HOME"); // egress-allow: legacy-branding legacy constant assertion
        assert_eq!(HEADER_PREFIX, "x-open-build");
        assert_eq!(PROJECT_DIR_NAME, ".ob");
        assert_eq!(LEGACY_PROJECT_DIR_NAMES, &[".deepseek", ".grok"]); // egress-allow: legacy-branding legacy constant assertion
        assert_eq!(ACP_NAMESPACE, "open-build");
        assert_eq!(LEGACY_ACP_NAMESPACE, "deepseek-build"); // egress-allow: legacy-branding legacy constant assertion
    }

    #[test]
    fn project_dir_names_puts_the_current_name_first() {
        assert_eq!(project_dir_names(), vec![".ob", ".deepseek", ".grok"]); // egress-allow: legacy-branding legacy project-dir assertion
        assert_eq!(project_dir_names().first().copied(), Some(PROJECT_DIR_NAME));
    }

    #[test]
    fn env_var_uses_prefix() {
        assert_eq!(env_var("API_KEY"), "OPEN_BUILD_API_KEY");
        assert_eq!(legacy_env_var("API_KEY"), "DEEPSEEK_BUILD_API_KEY"); // egress-allow: legacy-branding legacy env-name assertion
    }

    #[test]
    fn env_lookup_prefers_the_new_prefix() {
        let new = OsStr::new("new-value");
        let legacy = OsStr::new("legacy-value");
        assert_eq!(
            resolve_env_value(Some(new), Some(legacy)),
            Some((new, EnvVarSource::Primary))
        );
        assert_eq!(
            resolve_env_value(None, Some(legacy)),
            Some((legacy, EnvVarSource::Legacy))
        );
        // An empty primary is unset and must not mask a usable legacy value.
        assert_eq!(
            resolve_env_value(Some(OsStr::new("")), Some(legacy)),
            Some((legacy, EnvVarSource::Legacy))
        );
        assert_eq!(resolve_env_value(None, None), None);
        assert_eq!(
            resolve_env_value(Some(OsStr::new("")), Some(OsStr::new(""))),
            None
        );
    }

    /// Serializes the one env-mutating test in this crate.
    static ENV_PROBE_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn env_var_string_trims_and_blank_is_unset() {
        const SUFFIX: &str = "BRAND_ENV_STRING_PROBE";
        let _lock = ENV_PROBE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prior = std::env::var_os(env_var(SUFFIX));
        // SAFETY: the probe lock is the only serializer for this unique name.
        unsafe { std::env::set_var(env_var(SUFFIX), "  value  ") };
        assert_eq!(env_var_string(SUFFIX).as_deref(), Some("value"));
        // SAFETY: see above.
        unsafe { std::env::set_var(env_var(SUFFIX), "   ") };
        assert_eq!(env_var_string(SUFFIX), None);
        // SAFETY: see above.
        unsafe {
            match prior {
                Some(value) => std::env::set_var(env_var(SUFFIX), value),
                None => std::env::remove_var(env_var(SUFFIX)),
            }
        }
    }

    #[test]
    fn acp_helpers_are_dual_read_but_emit_new() {
        assert_eq!(acp_method("session/update"), "open-build/session/update");
        assert_eq!(
            legacy_acp_method("session/update"),
            "deepseek-build/session/update" // egress-allow: legacy-branding legacy ACP assertion
        );
        assert!(is_acp_method(
            &acp_method("session/update"),
            "session/update"
        ));
        assert!(is_acp_method(
            &legacy_acp_method("session/update"), // egress-allow: legacy-branding legacy ACP assertion
            "session/update"
        ));
        assert!(!is_acp_method("other/session/update", "session/update"));
        assert_ne!(
            acp_method("session/update"),
            legacy_acp_method("session/update")
        );

        assert_eq!(xai_session_update_method(), "_open-build/session/update");
        assert_eq!(
            legacy_xai_session_update_method(),
            "_deepseek-build/session/update" // egress-allow: legacy-branding legacy ACP assertion
        );
        assert!(is_xai_session_update_method(&xai_session_update_method()));
        assert!(is_xai_session_update_method(
            &legacy_xai_session_update_method() // egress-allow: legacy-branding legacy ACP assertion
        ));
        assert!(!is_xai_session_update_method("open-build/session/update"));
    }
}
