//! Local API-key credential store.
//!
//! Key precedence is: `OPEN_BUILD_API_KEY`, then the legacy branded key, then
//! the vendor `DEEPSEEK_API_KEY`, then the saved file. The file lives at
//! `<open-build home>/credentials.json`, is written atomically, and must be
//! owner-only (`0600` on Unix). A group/other accessible file is refused rather
//! than silently accepted.
//!
//! The value is never logged, displayed, or embedded in an error message. Use
//! [`Credentials::expose_secret`] at the single point that needs the raw key.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// File name inside the open-build home.
pub const CREDENTIALS_FILE_NAME: &str = "credentials.json";
/// Key id inside `api_keys`, so the shape can grow to other providers.
pub const DEEPSEEK_API_KEY_ID: &str = "deepseek";
/// On-disk schema version.
pub const CREDENTIALS_VERSION: u32 = 1;
/// Maximum byte length of a provider id (`[A-Za-z0-9._-]{1,64}`).
/// Mirrors `xai_grok_providers::PROVIDER_ID_MAX_BYTES`; duplicated here so
/// the store keeps its dependency footprint (no providers-crate dep).
pub const PROVIDER_ID_MAX_BYTES: usize = 64;

/// A loaded credential. Deliberately has no `Display` and a redacting `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    api_key: String,
}

impl Credentials {
    fn new(api_key: String) -> Self {
        Self { api_key }
    }

    /// The raw key. Callers must not log, format, or persist it anywhere except
    /// the request that needs it.
    pub fn expose_secret(&self) -> &str {
        &self.api_key
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credentials { api_key: \"[REDACTED]\" }")
    }
}

/// Errors name the path and the fix; they never carry the key.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CredentialsError {
    #[error("failed to read credentials file {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to write credentials file {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error(
        "refusing to use credentials file {path}: permissions {mode:04o} allow group/other access; run `chmod 600 {path}`"
    )]
    InsecurePermissions { path: PathBuf, mode: u32 },

    // Never carries `serde_json::Error`: its Display can echo raw parsed
    // values (e.g. a secret mistyped into a non-string field), and this
    // message reaches WARN logs and failure text (D13). Only the location is
    // surfaced.
    #[error(
        "credentials file {path} is not valid JSON at line {line} column {column}; fix the file or re-save the key"
    )]
    Malformed {
        path: PathBuf,
        line: usize,
        column: usize,
    },

    #[error("credentials file {path} uses unsupported version {version}")]
    UnsupportedVersion { path: PathBuf, version: u32 },

    #[error("saved API key must not be empty")]
    EmptyKey,

    #[error("saved API key must not contain leading or trailing whitespace")]
    SurroundingWhitespace,

    #[error("saved API key must not contain newlines or control characters")]
    ControlCharacter,

    // The raw id is never echoed: a pasted secret is exactly the shape of
    // input this validation rejects, and error text reaches logs/terminals.
    #[error("provider id must be 1-64 characters of [A-Za-z0-9._-] (got {len} bytes)")]
    InvalidProviderId { len: usize },
}

#[derive(Serialize, Deserialize)]
struct CredentialsFile {
    version: u32,
    #[serde(default)]
    api_keys: BTreeMap<String, String>,
}

/// Path of the credentials file under the resolved open-build home.
pub fn credentials_path() -> PathBuf {
    credentials_path_in(&xai_grok_shell_base::util::grok_home::grok_home())
}

/// Path of the credentials file under an explicit home directory.
pub fn credentials_path_in(home: &Path) -> PathBuf {
    home.join(CREDENTIALS_FILE_NAME)
}

/// Validate a provider id: `[A-Za-z0-9._-]{1,64}`, never empty, never
/// overlong. The error names the id shape and its byte length only — the raw
/// id is not echoed (a pasted secret is a real invalid-id shape).
pub fn validate_provider_id(provider_id: &str) -> Result<(), CredentialsError> {
    let invalid = || CredentialsError::InvalidProviderId {
        len: provider_id.len(),
    };
    if provider_id.is_empty() || provider_id.len() > PROVIDER_ID_MAX_BYTES {
        return Err(invalid());
    }
    if !provider_id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(invalid());
    }
    Ok(())
}

/// Read and validate the credentials file. `Ok(None)` when the file does not
/// exist or is empty; refuses group/other-readable files, malformed JSON, and
/// unsupported versions.
fn read_credentials_file(path: &Path) -> Result<Option<CredentialsFile>, CredentialsError> {
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(CredentialsError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = metadata.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(CredentialsError::InsecurePermissions {
                path: path.to_path_buf(),
                mode,
            });
        }
    }
    #[cfg(not(unix))]
    let _ = metadata;

    let contents = std::fs::read_to_string(path).map_err(|source| CredentialsError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    // An empty file is treated as "no saved key" rather than malformed JSON.
    if contents.trim().is_empty() {
        return Ok(None);
    }

    let file: CredentialsFile =
        serde_json::from_str(&contents).map_err(|source| CredentialsError::Malformed {
            path: path.to_path_buf(),
            line: source.line(),
            column: source.column(),
        })?;
    if file.version != CREDENTIALS_VERSION {
        return Err(CredentialsError::UnsupportedVersion {
            path: path.to_path_buf(),
            version: file.version,
        });
    }
    Ok(Some(file))
}

/// Load the saved credential for one provider id, if any.
pub fn load_api_key_for(provider_id: &str) -> Result<Option<Credentials>, CredentialsError> {
    load_api_key_for_from(&credentials_path(), provider_id)
}

/// Load one provider's saved credential from an explicit path (tests and
/// callers with a pinned home). `Ok(None)` when the file or the entry is
/// absent; refuses insecure permissions like every other read path.
pub fn load_api_key_for_from(
    path: &Path,
    provider_id: &str,
) -> Result<Option<Credentials>, CredentialsError> {
    validate_provider_id(provider_id)?;
    let Some(file) = read_credentials_file(path)? else {
        return Ok(None);
    };
    let Some(api_key) = file.api_keys.get(provider_id) else {
        return Ok(None);
    };
    validate_key(api_key)?;
    Ok(Some(Credentials::new(api_key.clone())))
}

/// The saved provider ids, names only — never values. Refuses insecure
/// permissions like a load; a missing or empty file yields an empty list.
pub fn saved_key_ids() -> Result<Vec<String>, CredentialsError> {
    saved_key_ids_from(&credentials_path())
}

/// [`saved_key_ids`] from an explicit path.
pub fn saved_key_ids_from(path: &Path) -> Result<Vec<String>, CredentialsError> {
    Ok(match read_credentials_file(path)? {
        Some(file) => file.api_keys.into_keys().collect(),
        None => Vec::new(),
    })
}

/// Load the saved built-in (`deepseek`) credential, if any. Returns `Ok(None)`
/// when the file does not exist or holds no DeepSeek key.
pub fn load_credentials() -> Result<Option<Credentials>, CredentialsError> {
    load_credentials_from(&credentials_path())
}

/// Load from an explicit path (used by tests and by callers with a pinned home).
pub fn load_credentials_from(path: &Path) -> Result<Option<Credentials>, CredentialsError> {
    load_api_key_for_from(path, DEEPSEEK_API_KEY_ID)
}

/// Read only the saved built-in key. The caller must already have established
/// that no environment variable is set.
pub fn read_saved_api_key() -> Result<Option<String>, CredentialsError> {
    Ok(load_credentials()?.map(|credentials| credentials.api_key))
}

/// Validate, then atomically write the built-in (`deepseek`) key with
/// owner-only permissions.
pub fn save_api_key(key: &str) -> Result<PathBuf, CredentialsError> {
    save_api_key_for(DEEPSEEK_API_KEY_ID, key)
}

/// Save to an explicit path (used by tests).
pub fn save_api_key_to(path: &Path, key: &str) -> Result<(), CredentialsError> {
    save_api_key_for_to(path, DEEPSEEK_API_KEY_ID, key)
}

/// Validate, then atomically write one provider's key with owner-only
/// permissions. Every other provider entry in the file is preserved.
pub fn save_api_key_for(provider_id: &str, key: &str) -> Result<PathBuf, CredentialsError> {
    let path = credentials_path();
    save_api_key_for_to(&path, provider_id, key)?;
    Ok(path)
}

/// [`save_api_key_for`] to an explicit path (used by tests).
pub fn save_api_key_for_to(
    path: &Path,
    provider_id: &str,
    key: &str,
) -> Result<(), CredentialsError> {
    validate_provider_id(provider_id)?;
    validate_key(key)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| CredentialsError::Write {
            path: path.to_path_buf(),
            source,
        })?;
    }

    // Preserve any other provider entries already in the file. Permission
    // problems are irrelevant here: the replacement file is written 0600.
    let mut api_keys = BTreeMap::new();
    if let Ok(contents) = std::fs::read_to_string(path)
        && let Ok(existing) = serde_json::from_str::<CredentialsFile>(&contents)
    {
        api_keys = existing.api_keys;
    }
    api_keys.insert(provider_id.to_string(), key.to_string());
    write_api_keys(path, api_keys)
}

/// Remove one provider's saved key, preserving every other entry. Returns
/// whether an entry was removed; a missing id writes nothing.
pub fn remove_api_key(provider_id: &str) -> Result<bool, CredentialsError> {
    remove_api_key_from(&credentials_path(), provider_id)
}

/// [`remove_api_key`] on an explicit path (used by tests).
pub fn remove_api_key_from(path: &Path, provider_id: &str) -> Result<bool, CredentialsError> {
    validate_provider_id(provider_id)?;
    let Some(mut file) = read_credentials_file(path)? else {
        return Ok(false);
    };
    if file.api_keys.remove(provider_id).is_none() {
        return Ok(false);
    }
    write_api_keys(path, file.api_keys)?;
    Ok(true)
}

/// Serialize and atomically write the api-key map with 0600, re-asserting
/// permissions after the rename.
fn write_api_keys(path: &Path, api_keys: BTreeMap<String, String>) -> Result<(), CredentialsError> {
    let file = CredentialsFile {
        version: CREDENTIALS_VERSION,
        api_keys,
    };
    let json =
        serde_json::to_string_pretty(&file).map_err(|source| CredentialsError::Malformed {
            path: path.to_path_buf(),
            line: source.line(),
            column: source.column(),
        })?;

    xai_grok_config::fs_atomic::write_user_file_atomically(path, &json, Some(0o600)).map_err(
        |source| CredentialsError::Write {
            path: path.to_path_buf(),
            source,
        },
    )?;

    // Re-assert after the rename (covers filesystems that ignore the create mode).
    if let Err(source) = xai_grok_shell_base::util::secure_file::ensure_owner_only_permissions(path)
    {
        return Err(CredentialsError::Write {
            path: path.to_path_buf(),
            source,
        });
    }
    Ok(())
}

fn validate_key(key: &str) -> Result<(), CredentialsError> {
    if key.is_empty() {
        return Err(CredentialsError::EmptyKey);
    }
    if key.trim() != key {
        return Err(CredentialsError::SurroundingWhitespace);
    }
    if key.chars().any(char::is_control) {
        return Err(CredentialsError::ControlCharacter);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    fn mode_of(path: &Path) -> u32 {
        std::fs::metadata(path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn round_trips_the_saved_key() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());

        save_api_key_to(&path, "sk-test-key-123").expect("save");
        let creds = load_credentials_from(&path)
            .expect("load")
            .expect("some credentials");
        assert_eq!(creds.expose_secret(), "sk-test-key-123");
    }

    #[test]
    fn writes_exactly_0600() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());

        save_api_key_to(&path, "sk-test-key-123").expect("save");
        assert_eq!(mode_of(&path), 0o600);
    }

    #[test]
    fn refuses_group_or_other_readable_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());
        std::fs::write(&path, r#"{"version":1,"api_keys":{"deepseek":"sk-test"}}"#).expect("seed");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("chmod");

        let err = load_credentials_from(&path).expect_err("must refuse 0644");
        let msg = err.to_string();
        assert!(matches!(err, CredentialsError::InsecurePermissions { .. }));
        assert!(msg.contains("chmod 600"), "message names the fix: {msg}");
        assert!(
            msg.contains(&path.display().to_string()),
            "message names the path"
        );
        assert!(!msg.contains("sk-test"), "message must not leak the key");
    }

    #[test]
    fn atomic_write_leaves_no_temp_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());

        save_api_key_to(&path, "sk-test-key-123").expect("save");
        // A non-deepseek provider id writes through the same atomic path.
        save_api_key_for_to(&path, "acme", "sk-acme-key").expect("save for provider");
        let mut entries: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read_dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        entries.sort();
        assert_eq!(
            entries,
            vec![std::ffi::OsString::from(CREDENTIALS_FILE_NAME)]
        );
    }

    #[test]
    fn malformed_json_is_a_clear_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());
        std::fs::write(&path, "{not json").expect("seed");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod");

        let err = load_credentials_from(&path).expect_err("must reject malformed json");
        assert!(matches!(err, CredentialsError::Malformed { .. }));
        assert!(err.to_string().contains(&path.display().to_string()));
    }

    #[test]
    fn malformed_json_never_echoes_file_content() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());
        let canary = "sk-CREDENTIAL-ECHO-CANARY";
        std::fs::write(
            &path,
            format!(r#"{{"version":"{canary}","api_keys":{{}}}}"#),
        )
        .expect("seed");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).expect("chmod");

        let err = load_credentials_from(&path).expect_err("must reject malformed json");
        assert!(matches!(err, CredentialsError::Malformed { .. }));
        let display = err.to_string();
        assert!(
            display.contains("not valid JSON"),
            "the error names the problem: {display}"
        );
        assert!(
            !display.contains(canary),
            "Display must not echo file content: {display}"
        );
        assert!(
            !format!("{err:?}").contains(canary),
            "Debug must not echo file content"
        );
        assert!(
            std::error::Error::source(&err).is_none(),
            "no source error may carry raw content"
        );
    }

    #[test]
    fn rejects_newline_in_key() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());

        let err = save_api_key_to(&path, "sk-test\nkey").expect_err("must reject newline");
        assert!(matches!(err, CredentialsError::ControlCharacter));
        assert!(
            !path.exists(),
            "nothing may be written on validation failure"
        );
    }

    #[test]
    fn rejects_surrounding_whitespace() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());

        let err = save_api_key_to(&path, " sk-test ").expect_err("must reject whitespace");
        assert!(matches!(err, CredentialsError::SurroundingWhitespace));
    }

    #[test]
    fn debug_redacts_the_key() {
        let creds = Credentials::new("sk-super-secret-value".into());
        let rendered = format!("{creds:?}");
        assert!(rendered.contains("[REDACTED]"), "got {rendered}");
        assert!(
            !rendered.contains("sk-super-secret-value"),
            "Debug must not leak the key"
        );
    }

    // ---- Phase 9 plan 09-02: per-provider key API ----

    #[test]
    fn per_provider_round_trip_preserves_other_entries() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());

        save_api_key_for_to(&path, "acme", "sk-acme-1").expect("save acme");
        save_api_key_for_to(&path, "gateway", "sk-gw-2").expect("save gateway");

        let acme = load_api_key_for_from(&path, "acme")
            .expect("load acme")
            .expect("acme entry");
        assert_eq!(acme.expose_secret(), "sk-acme-1");
        let gateway = load_api_key_for_from(&path, "gateway")
            .expect("load gateway")
            .expect("gateway entry");
        assert_eq!(gateway.expose_secret(), "sk-gw-2");

        // Removing one id preserves the other and keeps version 1.
        let removed = remove_api_key_from(&path, "acme").expect("remove acme");
        assert!(removed, "an existing entry reports removal");
        assert!(
            load_api_key_for_from(&path, "acme")
                .expect("load acme")
                .is_none(),
            "the removed id is gone"
        );
        let gateway = load_api_key_for_from(&path, "gateway")
            .expect("load gateway")
            .expect("gateway survives");
        assert_eq!(gateway.expose_secret(), "sk-gw-2");

        let contents = std::fs::read_to_string(&path).expect("read");
        let file: serde_json::Value = serde_json::from_str(&contents).expect("json");
        assert_eq!(file["version"].as_u64(), Some(1), "version stays 1");

        // Removing the last entry writes an empty map, still 0600.
        assert!(remove_api_key_from(&path, "gateway").expect("remove gateway"));
        let contents = std::fs::read_to_string(&path).expect("read");
        let file: serde_json::Value = serde_json::from_str(&contents).expect("json");
        assert_eq!(file["version"].as_u64(), Some(1));
        assert_eq!(
            file["api_keys"].as_object().map(|m| m.len()),
            Some(0),
            "the map is empty: {contents}"
        );
        assert_eq!(mode_of(&path), 0o600);
    }

    #[test]
    fn writes_exactly_0600_for_any_provider() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());
        save_api_key_for_to(&path, "acme", "sk-acme").expect("save");
        assert_eq!(mode_of(&path), 0o600);
        // A second provider's save re-asserts the mode.
        save_api_key_for_to(&path, "gateway", "sk-gw").expect("save");
        assert_eq!(mode_of(&path), 0o600);
    }

    #[test]
    fn refuses_insecure_permissions_for_any_provider() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());
        std::fs::write(&path, r#"{"version":1,"api_keys":{"acme":"sk-test"}}"#).expect("seed");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).expect("chmod");

        let err = load_api_key_for_from(&path, "acme").expect_err("must refuse 0640");
        assert!(matches!(err, CredentialsError::InsecurePermissions { .. }));
        let msg = err.to_string();
        assert!(msg.contains("chmod 600"), "message names the fix: {msg}");
        assert!(!msg.contains("sk-test"), "message must not leak the key");

        // The ids-only listing refuses the same file.
        let err = saved_key_ids_from(&path).expect_err("ids must refuse 0640");
        assert!(matches!(err, CredentialsError::InsecurePermissions { .. }));
        assert!(!err.to_string().contains("sk-test"));
    }

    #[test]
    fn remove_missing_provider_is_false_and_writes_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());

        // No file at all: false, and nothing is created.
        assert!(!remove_api_key_from(&path, "ghost").expect("remove"));
        assert!(!path.exists(), "a missing entry must not create the file");

        // Existing file, missing id: false, contents untouched.
        save_api_key_for_to(&path, "acme", "sk-acme").expect("save");
        let before = std::fs::read_to_string(&path).expect("read");
        assert!(!remove_api_key_from(&path, "ghost").expect("remove"));
        let after = std::fs::read_to_string(&path).expect("read");
        assert_eq!(before, after, "a missing id writes nothing");
    }

    #[test]
    fn saved_key_ids_returns_ids_only() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());
        assert_eq!(
            saved_key_ids_from(&path).expect("ids"),
            Vec::<String>::new(),
            "a missing file is an empty list"
        );

        save_api_key_for_to(&path, "acme", "sk-acme-secret").expect("save");
        save_api_key_for_to(&path, DEEPSEEK_API_KEY_ID, "sk-deep-secret").expect("save");
        let mut ids = saved_key_ids_from(&path).expect("ids");
        ids.sort();
        assert_eq!(ids, vec!["acme".to_owned(), "deepseek".to_owned()]);
        // Values never surface through the listing API.
        let rendered = format!("{ids:?}");
        assert!(!rendered.contains("sk-acme-secret") && !rendered.contains("sk-deep-secret"));
    }

    #[test]
    fn rejects_bad_provider_ids() {
        for ok in ["deepseek", "acme", "Azure-OpenAI.1", "a_b-c"] {
            validate_provider_id(ok).unwrap_or_else(|e| panic!("{ok:?} must be accepted: {e}"));
        }
        let max = "a".repeat(PROVIDER_ID_MAX_BYTES);
        validate_provider_id(&max).expect("exactly 64 bytes is valid");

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
            let err = validate_provider_id(bad)
                .err()
                .unwrap_or_else(|| panic!("{bad:?} must be rejected"));
            assert!(
                matches!(err, CredentialsError::InvalidProviderId { .. }),
                "{bad:?}: {err}"
            );
            // The raw id is never echoed (it may be a pasted secret).
            let msg = err.to_string();
            let probe = bad.trim();
            if !probe.is_empty() && !probe.bytes().all(|b| b == b'b') {
                assert!(!msg.contains(probe), "echoes input: {msg}");
            }
        }

        // Every public entry point validates before touching the file.
        let dir = tempfile::tempdir().expect("tempdir");
        let path = credentials_path_in(dir.path());
        assert!(matches!(
            load_api_key_for_from(&path, "a/b"),
            Err(CredentialsError::InvalidProviderId { .. })
        ));
        assert!(matches!(
            save_api_key_for_to(&path, "", "sk-x"),
            Err(CredentialsError::InvalidProviderId { .. })
        ));
        assert!(!path.exists(), "a failed validation writes nothing");
        assert!(matches!(
            remove_api_key_from(&path, "bad id"),
            Err(CredentialsError::InvalidProviderId { .. })
        ));
    }
}
