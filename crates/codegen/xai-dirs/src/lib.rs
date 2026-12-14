//! Home-directory resolution generally: USERPROFILE-first `home_dir`, plus
//! grok-home (`$OPEN_BUILD_HOME` or `<home>/.open-build`). Shared by
//! `xai-grok-config` and `xai-fast-worktree`.
//!
//! Config-home precedence (first match wins):
//! 1. a non-empty `$OPEN_BUILD_HOME` override, verbatim;
//! 2. a non-empty legacy home override, verbatim, with a warn-once;
//! 3. `<home>/.open-build` when it already exists;
//! 4. the previous config directory ([`LEGACY_CONFIG_DIR_NAME`]) when it exists,
//!    used in place, with a warn-once;
//! 5. `<home>/.open-build` (created by [`grok_home`], never by resolution).
//!
//! Resolution never creates, moves, or merges anything. The pre-`open-build`
//! `$GROK_HOME` name is ignored by design; see `legacy_home_env_is_ignored`.
//!
//! Which function to call:
//! - [`grok_home`]: the usual choice, a cached, created path to build on.
//! - [`user_grok_home`]: `None` instead of a cwd fallback when no home resolves.
//! - [`default_grok_home`]: the `<home>/.open-build` default, ignoring the env overrides and existence, so callers can detect an override.
//! - [`resolve_grok_home`]: a fresh, uncached resolve.
//! - [`resolve_grok_home_with_source`]: [`resolve_grok_home`] plus where the path came from.
//! - [`home_dir`]: the home directory itself, for sibling dot dirs (`~/.claude`, `~/.agents`, ...).
//!
//! TODO: collapse these getters by threading the path through config as an
//! explicit value.

#![deny(clippy::indexing_slicing)]

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
pub use xai_grok_brand::{
    CONFIG_DIR_NAME, HOME_ENV_VAR, LEGACY_CONFIG_DIR_NAME, LEGACY_HOME_ENV_VAR,
};
use xai_grok_brand::{ENV_PREFIX, EnvVarSource, env_var_os_with_source};

/// Where a resolved grok home came from, so "why did grok pick this
/// directory?" is answerable in diagnostics without re-reading the
/// environment at the asking site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrokHomeSource {
    /// A non-empty `$OPEN_BUILD_HOME` override.
    EnvOverride,
    /// A non-empty legacy home-override variable (read fallback; warns once).
    LegacyEnvOverride,
    /// `<home>/.open-build` derived from the home directory.
    HomeDefault,
    /// An existing previous config directory ([`LEGACY_CONFIG_DIR_NAME`]), used
    /// in place (warns once).
    LegacyHomeDefault,
}

/// The `HOME` suffix of the canonical home variable, derived so the helper
/// lookup and the constant cannot drift.
fn home_env_suffix() -> &'static str {
    HOME_ENV_VAR
        .strip_prefix(ENV_PREFIX)
        .and_then(|suffix| suffix.strip_prefix('_'))
        .expect("HOME_ENV_VAR must be ENV_PREFIX + '_' + suffix")
}

/// The user's home directory via [`std::env::home_dir`]: `HOME` on Unix, `USERPROFILE` on Windows.
/// Not `dirs::home_dir()`: on Windows `dirs` ignores a redirected `USERPROFILE`.
/// Every home-anchored path must come from this one function.
#[allow(deprecated, clippy::disallowed_methods)] // the one sanctioned std::env::home_dir call
pub fn home_dir() -> Option<PathBuf> {
    std::env::home_dir()
}

/// `<home>/.open-build`, canonicalized via `dunce` (not
/// `std::fs::canonicalize`, which yields Windows `\\?\` verbatim paths).
fn grok_home_in(home: &Path) -> PathBuf {
    dunce::canonicalize(home)
        .unwrap_or_else(|_| home.to_path_buf())
        .join(CONFIG_DIR_NAME)
}

/// The previous config directory ([`LEGACY_CONFIG_DIR_NAME`]) in the same
/// canonical form as [`grok_home_in`], for the read-only legacy fallback.
fn legacy_grok_home_in(home: &Path) -> PathBuf {
    dunce::canonicalize(home)
        .unwrap_or_else(|_| home.to_path_buf())
        .join(LEGACY_CONFIG_DIR_NAME)
}

/// Warn once when the legacy home override supplies the value. Names only the
/// variable, never a path or any other value.
fn warn_legacy_home_env_once() {
    static WARNED: OnceLock<()> = OnceLock::new();
    WARNED.get_or_init(|| {
        tracing::warn!(
            variable = xai_grok_brand::LEGACY_HOME_ENV_VAR,
            "using the legacy home override; prefer OPEN_BUILD_HOME"
        );
    });
}

/// Warn once when an existing legacy config directory is used in place. Names
/// only the directory name, never the full path or its contents.
fn warn_legacy_config_dir_once() {
    static WARNED: OnceLock<()> = OnceLock::new();
    WARNED.get_or_init(|| {
        tracing::warn!(
            directory = xai_grok_brand::LEGACY_CONFIG_DIR_NAME,
            "using the existing legacy config directory in place; move it to the new name to silence this warning"
        );
    });
}

/// Pure five-branch resolver. `exists` is injected so tests cover every branch
/// (including both directories present) without touching the developer's home.
/// It never creates, renames, or copies a directory.
fn resolve_grok_home_precedence(
    new_env: Option<&OsStr>,
    legacy_env: Option<&OsStr>,
    os_home: Option<&Path>,
    exists: impl Fn(&Path) -> bool,
) -> Option<(PathBuf, GrokHomeSource)> {
    if let Some(env) = new_env.filter(|env| !env.is_empty()) {
        return Some((PathBuf::from(env), GrokHomeSource::EnvOverride));
    }
    if let Some(env) = legacy_env.filter(|env| !env.is_empty()) {
        warn_legacy_home_env_once();
        return Some((PathBuf::from(env), GrokHomeSource::LegacyEnvOverride));
    }
    let home = os_home?;
    let new_default = grok_home_in(home);
    if exists(&new_default) {
        return Some((new_default, GrokHomeSource::HomeDefault));
    }
    let legacy_default = legacy_grok_home_in(home);
    if exists(&legacy_default) {
        warn_legacy_config_dir_once();
        return Some((legacy_default, GrokHomeSource::LegacyHomeDefault));
    }
    Some((new_default, GrokHomeSource::HomeDefault))
}

/// Resolve the grok home from the environment (fresh, no cache); `None` if neither resolves.
pub fn resolve_grok_home() -> Option<PathBuf> {
    resolve_grok_home_with_source().map(|(home, _)| home)
}

/// [`resolve_grok_home`] plus the [`GrokHomeSource`] the path came from.
///
/// `$OPEN_BUILD_HOME` is the primary override; the legacy home override is the
/// only fallback. Other names, including `$GROK_HOME`, are ignored by design
/// (see the `legacy_home_env_is_ignored` test).
pub fn resolve_grok_home_with_source() -> Option<(PathBuf, GrokHomeSource)> {
    let (new_env, legacy_env) = match env_var_os_with_source(home_env_suffix()) {
        Some((value, EnvVarSource::Primary)) => (Some(value), None),
        Some((value, EnvVarSource::Legacy)) => (None, Some(value)),
        None => (None, None),
    };
    resolve_grok_home_precedence(
        new_env.as_deref(),
        legacy_env.as_deref(),
        home_dir().as_deref(),
        |path| path.exists(),
    )
}

/// The default `<home>/.open-build`, used when the env overrides are unset.
pub fn default_grok_home() -> PathBuf {
    grok_home_in(&home_dir().unwrap_or_else(|| PathBuf::from(".")))
}

/// The grok home, created if missing and cached for the process; falls back to
/// [`default_grok_home`] when neither the env overrides nor a home resolves.
/// This is the only function that creates the directory, and it always creates
/// the new name (an existing legacy directory is used in place).
pub fn grok_home() -> PathBuf {
    static CONFIG_HOME_CACHE: OnceLock<PathBuf> = OnceLock::new();
    CONFIG_HOME_CACHE
        .get_or_init(|| {
            let home = resolve_grok_home().unwrap_or_else(default_grok_home);
            if let Err(err) = std::fs::create_dir_all(&home) {
                tracing::warn!(path = %home.display(), %err, "failed to create the open-build home directory");
            }
            home
        })
        .clone()
}

/// Like [`grok_home`], but `None` when no home resolves (no cwd fallback).
pub fn user_grok_home() -> Option<PathBuf> {
    resolve_grok_home().is_some().then(grok_home)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use std::ffi::OsString;

    #[test]
    fn env_wins_over_os_home() {
        let resolved = resolve_grok_home_precedence(
            Some(OsStr::new("/custom/home")),
            None,
            Some(Path::new("/home/u")),
            |_| false,
        );
        assert_eq!(
            resolved,
            Some((PathBuf::from("/custom/home"), GrokHomeSource::EnvOverride))
        );
    }

    #[test]
    fn new_env_beats_everything() {
        let tmp = tempfile::tempdir().unwrap();
        let resolved = resolve_grok_home_precedence(
            Some(OsStr::new("/new/home")),
            Some(OsStr::new("/legacy/home")), // egress-allow: legacy-branding legacy-env precedence fixture
            Some(tmp.path()),
            |_| true,
        );
        assert_eq!(
            resolved,
            Some((PathBuf::from("/new/home"), GrokHomeSource::EnvOverride))
        );
    }

    #[test]
    fn legacy_env_is_used_with_a_warning() {
        let resolved = resolve_grok_home_precedence(
            None,
            Some(OsStr::new("/legacy/home")), // egress-allow: legacy-branding legacy-env precedence fixture
            Some(Path::new("/home/u")),
            |_| true,
        );
        assert_eq!(
            resolved,
            Some((
                PathBuf::from("/legacy/home"), // egress-allow: legacy-branding legacy-env precedence fixture
                GrokHomeSource::LegacyEnvOverride
            ))
        );
        // The warn-once must not change the resolution on a second call.
        assert_eq!(
            resolve_grok_home_precedence(None, Some(OsStr::new("/legacy/home")), None, |_| {
                false
            }), // egress-allow: legacy-branding legacy-env precedence fixture
            Some((
                PathBuf::from("/legacy/home"), // egress-allow: legacy-branding legacy-env precedence fixture
                GrokHomeSource::LegacyEnvOverride
            ))
        );
    }

    #[test]
    fn env_used_verbatim_even_when_it_exists() {
        // A real, existing dir whose canonical form differs (macOS symlinks
        // `/var` -> `/private/var`): the env value must come back unchanged.
        let tmp = tempfile::tempdir().unwrap();
        let resolved =
            resolve_grok_home_precedence(Some(tmp.path().as_os_str()), None, None, |_| true);
        assert_eq!(
            resolved,
            Some((tmp.path().to_path_buf(), GrokHomeSource::EnvOverride))
        );
    }

    #[test]
    fn empty_env_falls_through_to_os_home() {
        let tmp = tempfile::tempdir().unwrap();
        let resolved =
            resolve_grok_home_precedence(Some(&OsString::new()), None, Some(tmp.path()), |_| false);
        assert_eq!(
            resolved,
            Some((
                dunce::canonicalize(tmp.path()).unwrap().join(".open-build"),
                GrokHomeSource::HomeDefault
            ))
        );
    }

    #[test]
    fn existing_new_home_wins_over_existing_legacy_home() {
        let tmp = tempfile::tempdir().unwrap();
        let new_dir = tmp.path().join(".open-build");
        let legacy_dir = tmp.path().join(".deepseek-build"); // egress-allow: legacy-branding legacy home fixture
        std::fs::create_dir_all(&new_dir).unwrap();
        std::fs::create_dir_all(&legacy_dir).unwrap(); // egress-allow: legacy-branding legacy home fixture

        let resolved =
            resolve_grok_home_precedence(None, None, Some(tmp.path()), |path| path.exists());
        assert_eq!(
            resolved,
            Some((
                dunce::canonicalize(tmp.path()).unwrap().join(".open-build"),
                GrokHomeSource::HomeDefault
            ))
        );
    }

    #[test]
    fn existing_legacy_home_is_used_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let canonical_tmp = dunce::canonicalize(tmp.path()).unwrap();
        let legacy_dir = canonical_tmp.join(".deepseek-build"); // egress-allow: legacy-branding legacy home fixture
        std::fs::create_dir_all(&legacy_dir).unwrap(); // egress-allow: legacy-branding legacy home fixture
        let new_dir = canonical_tmp.join(".open-build");

        let resolved =
            resolve_grok_home_precedence(None, None, Some(tmp.path()), |path| path.exists());
        assert_eq!(
            resolved,
            Some((legacy_dir.clone(), GrokHomeSource::LegacyHomeDefault))
        );
        assert!(
            legacy_dir.is_dir(),
            "the legacy directory must stay in place"
        );
        assert!(
            !new_dir.exists(),
            "resolution must not create the new directory when the legacy one exists"
        );
    }

    #[test]
    fn missing_directories_create_the_new_name() {
        let tmp = tempfile::tempdir().unwrap();
        let resolved =
            resolve_grok_home_precedence(None, None, Some(tmp.path()), |path| path.exists());
        assert_eq!(
            resolved,
            Some((
                dunce::canonicalize(tmp.path()).unwrap().join(".open-build"),
                GrokHomeSource::HomeDefault
            ))
        );
        assert!(default_grok_home().ends_with(".open-build"));
        assert!(
            !tmp.path().join(".deepseek-build").exists(), // egress-allow: legacy-branding legacy home fixture
            "resolution must not create the legacy directory"
        );
    }

    #[test]
    fn legacy_config_dir_default_is_not_used_for_new_home() {
        // Sanity: the resolved default is the rebranded dir, not the legacy one.
        let home = default_grok_home();
        assert!(home.ends_with(".open-build"));
    }

    #[test]
    fn default_grok_home_has_no_verbatim_prefix() {
        // The reason we canonicalize via dunce: std::fs::canonicalize yields
        // `\\?\` verbatim paths on Windows that break git and byte-exact
        // comparisons. No-op assertion on Unix.
        let home = default_grok_home();
        assert!(!home.to_string_lossy().starts_with(r"\\?\"));
        assert!(home.ends_with(".open-build"));
    }

    #[test]
    fn none_when_nothing_resolves() {
        assert_eq!(
            resolve_grok_home_precedence(
                /* new_env */ None,
                /* legacy_env */ None,
                /* os_home */ None,
                |_| false
            ),
            None
        );
    }

    /// Any older home env name — the pre-rebrand `GROK_HOME` above all — must be
    /// ignored; only the canonical and the legacy branded names can force an
    /// override.
    #[test]
    fn legacy_home_env_is_ignored() {
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let tmp = tempfile::tempdir().unwrap();
        let legacy = tmp.path().join("legacy-home");
        let primary = tmp.path().join("primary-home");
        let prev_primary = std::env::var_os(HOME_ENV_VAR);
        let prev_legacy = std::env::var_os("GROK_HOME");
        let prev_branded = std::env::var_os(xai_grok_brand::LEGACY_HOME_ENV_VAR);
        // Only the pre-rebrand name set: resolution must not produce an env override.
        unsafe {
            std::env::remove_var(HOME_ENV_VAR);
            std::env::remove_var(xai_grok_brand::LEGACY_HOME_ENV_VAR);
            std::env::set_var("GROK_HOME", &legacy);
        }
        let from_legacy = resolve_grok_home_with_source();
        // The canonical name still works.
        unsafe { std::env::set_var(HOME_ENV_VAR, &primary) };
        let from_primary = resolve_grok_home_with_source();
        unsafe {
            match prev_primary {
                Some(v) => std::env::set_var(HOME_ENV_VAR, v),
                None => std::env::remove_var(HOME_ENV_VAR),
            }
            match prev_legacy {
                Some(v) => std::env::set_var("GROK_HOME", v),
                None => std::env::remove_var("GROK_HOME"),
            }
            match prev_branded {
                Some(v) => std::env::set_var(xai_grok_brand::LEGACY_HOME_ENV_VAR, v),
                None => std::env::remove_var(xai_grok_brand::LEGACY_HOME_ENV_VAR),
            }
        }
        assert_ne!(
            from_legacy.as_ref().map(|(p, _)| p),
            Some(&legacy),
            "the pre-rebrand name must not be read"
        );
        assert!(
            from_legacy.as_ref().is_none_or(|(_, src)| !matches!(
                src,
                GrokHomeSource::EnvOverride | GrokHomeSource::LegacyEnvOverride
            )),
            "the pre-rebrand name must never yield an env override"
        );
        assert_eq!(
            from_primary,
            Some((primary, GrokHomeSource::EnvOverride)),
            "the canonical name is the primary override"
        );
    }
}
