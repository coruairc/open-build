use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use xai_grok_brand::EnvVarSource;

/// Environment names whose values are first-party credentials and must be
/// redacted from logs, saved sessions, panic text, and error output.
///
/// The legacy rows are kept deliberately: an old deployment may still export
/// them, so they must stay redacted after the rename. This file is excluded
/// from the mechanical codemod, so every edit here is final.
pub const FIRST_PARTY_CREDENTIAL_ENV_VARS: &[&str] = &[
    "DEEPSEEK_BUILD_AUTH", // egress-allow: legacy-branding credential-redaction-list
    "GROK_AUTH_PATH",      // egress-allow: legacy-branding credential-redaction-list
    "XAI_API_KEY",
    "DEEPSEEK_BUILD_DEPLOYMENT_KEY", // egress-allow: legacy-branding credential-redaction-list
    "GROK_CODE_XAI_API_KEY",         // egress-allow: legacy-branding credential-redaction-list
    "GROK_EXTRA_AUTH_KEY",           // egress-allow: legacy-branding credential-redaction-list
    "DEEPSEEK_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE", // egress-allow: legacy-branding credential-redaction-list
    "OTEL_EXPORTER_OTLP_HEADERS",
    "OPEN_BUILD_AUTH",
    "OPEN_BUILD_DEPLOYMENT_KEY",
    "OPEN_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE",
    "OPEN_BUILD_API_KEY",
    "DEEPSEEK_API_KEY",
    "DEEPSEEK_BUILD_API_KEY",
];

/// Suffixes already warned about, so a legacy hit warns once per process.
static WARNED_LEGACY_SUFFIXES: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn warned_legacy() -> &'static Mutex<HashSet<String>> {
    WARNED_LEGACY_SUFFIXES.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Warn once per suffix when the legacy name supplied the value. Names the
/// variable only; the value is never logged.
fn warn_legacy_once(suffix: &str) {
    let mut warned = warned_legacy()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if warned.insert(suffix.to_string()) {
        tracing::warn!(
            legacy_variable = %xai_grok_brand::legacy_env_var(suffix),
            preferred_prefix = xai_grok_brand::ENV_PREFIX,
            "using a legacy environment variable; prefer the new prefix"
        );
    }
}

/// The shared lookup: canonical prefix first, legacy prefix second, verbatim
/// otherwise. Non-UTF-8 values count as unset, matching the old `std::env::var`
/// behavior.
fn resolve(name: &str) -> Option<String> {
    let (value, source) = crate::resolve_env_value(name)?;
    if source == EnvVarSource::Legacy
        && let Some(suffix) = crate::product_env_suffix(name)
    {
        warn_legacy_once(suffix);
    }
    value.into_string().ok()
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" | "enabled" => Some(true),
        "0" | "false" | "no" | "off" | "disabled" => Some(false),
        _ => None,
    }
}

pub fn env_bool(name: &str) -> Option<bool> {
    parse_bool(&resolve(name)?)
}

pub fn env_string(name: &str) -> Option<String> {
    let value = resolve(name)?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(test)]
fn warned_suffixes() -> Vec<String> {
    warned_legacy()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .iter()
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EnvVarGuard;

    #[test]
    fn parse_bool_reads_known_spellings() {
        for on in ["1", "true", "YES", "On", "enabled"] {
            assert_eq!(parse_bool(on), Some(true), "{on}");
        }
        for off in ["0", "false", "NO", "Off", "disabled"] {
            assert_eq!(parse_bool(off), Some(false), "{off}");
        }
        for none in ["", "  ", "maybe", "2"] {
            assert_eq!(parse_bool(none), None, "{none:?}");
        }
    }

    #[test]
    fn env_string_trims_and_treats_blank_as_unset() {
        let guard = EnvVarGuard::set("OPEN_BUILD_TEST_ENV_STRING", "  hi  ");
        assert_eq!(
            env_string("OPEN_BUILD_TEST_ENV_STRING"),
            Some("hi".to_string())
        );
        guard.set_value("   ");
        assert_eq!(env_string("OPEN_BUILD_TEST_ENV_STRING"), None);
    }

    #[test]
    fn env_string_prefers_new_prefix_and_falls_back() {
        let guard = EnvVarGuard::set("OPEN_BUILD_TEST_ENV_STRING_PREF", "  new  ")
            .and_set("DEEPSEEK_BUILD_TEST_ENV_STRING_PREF", "legacy"); // egress-allow: legacy-branding legacy-env precedence fixture

        // Either spelling of the name resolves the same suffix; the new value wins.
        assert_eq!(
            env_string("OPEN_BUILD_TEST_ENV_STRING_PREF"),
            Some("new".to_string())
        );
        assert_eq!(
            env_string("DEEPSEEK_BUILD_TEST_ENV_STRING_PREF"), // egress-allow: legacy-branding legacy-env precedence fixture
            Some("new".to_string())
        );

        // An empty canonical value is unset, so the legacy value is read and warned about.
        guard.set_value("");
        assert_eq!(
            env_string("OPEN_BUILD_TEST_ENV_STRING_PREF"),
            Some("legacy".to_string())
        );
        assert!(
            warned_suffixes()
                .iter()
                .any(|suffix| suffix == "TEST_ENV_STRING_PREF"),
            "the legacy hit must be recorded for warn-once"
        );

        // A whitespace-only canonical value is present but blank: unset, no fallback.
        guard.set_value("   ");
        assert_eq!(env_string("OPEN_BUILD_TEST_ENV_STRING_PREF"), None);
    }

    #[test]
    fn env_bool_prefers_new_prefix() {
        let guard = EnvVarGuard::set("OPEN_BUILD_TEST_BOOL_PREF", "true")
            .and_set("DEEPSEEK_BUILD_TEST_BOOL_PREF", "false"); // egress-allow: legacy-branding legacy-env precedence fixture
        assert_eq!(env_bool("OPEN_BUILD_TEST_BOOL_PREF"), Some(true));

        guard.set_value("");
        assert_eq!(env_bool("OPEN_BUILD_TEST_BOOL_PREF"), Some(false));
    }

    #[test]
    fn credential_list_keeps_old_and_adds_new() {
        let old = [
            "DEEPSEEK_BUILD_AUTH", // egress-allow: legacy-branding credential-redaction-list
            "GROK_AUTH_PATH",      // egress-allow: legacy-branding credential-redaction-list
            "XAI_API_KEY",
            "DEEPSEEK_BUILD_DEPLOYMENT_KEY", // egress-allow: legacy-branding credential-redaction-list
            "GROK_CODE_XAI_API_KEY", // egress-allow: legacy-branding credential-redaction-list
            "GROK_EXTRA_AUTH_KEY",   // egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE", // egress-allow: legacy-branding credential-redaction-list
            "OTEL_EXPORTER_OTLP_HEADERS",
        ];
        let new = [
            "OPEN_BUILD_AUTH",
            "OPEN_BUILD_DEPLOYMENT_KEY",
            "OPEN_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE",
            "OPEN_BUILD_API_KEY",
        ];
        for name in old.into_iter().chain(new) {
            assert!(
                FIRST_PARTY_CREDENTIAL_ENV_VARS.contains(&name),
                "{name} must stay in the credential redaction list"
            );
        }
    }
}
