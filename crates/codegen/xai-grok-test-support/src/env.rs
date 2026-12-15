//! Binary resolution, serial env guards, and git sandbox creation.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::sandbox::TestSandbox;

// First setter wins and later sets are ignored, so parallel tests never race the process-wide choice.
static OPEN_BUILD_BINARY_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_grok_binary_override(path: PathBuf) {
    let _ = OPEN_BUILD_BINARY_OVERRIDE.set(path);
}

pub fn resolved_grok_binary_override() -> Option<PathBuf> {
    resolved_override()
}

/// Parse env var `key` into `T`, falling back to `default` when it is unset or present-but-unparseable (warning in the latter case).
pub fn env_parse<T: std::str::FromStr>(key: &str, default: T) -> T {
    let Ok(raw) = std::env::var(key) else {
        return default;
    };
    match raw.parse() {
        Ok(value) => value,
        Err(_) => {
            eprintln!("[test-support] ignoring unparseable {key}={raw:?}; using default");
            default
        }
    }
}

/// RAII guard for a single environment variable in `#[serial]` tests. Restoring rather than always unsetting avoids
/// clobbering vars a parent process/harness set (e.g. `RUST_LOG`). Callers MUST be `#[serial_test::serial]`. The `unsafe`
/// `set_var`/`remove_var` are sound only when no other thread accesses the environment concurrently.
pub struct EnvGuard {
    key: &'static str,
    prior: Option<OsString>,
}

impl EnvGuard {
    /// Set `key` to `value` for the guard's lifetime.
    pub fn set(key: &'static str, value: impl AsRef<OsStr>) -> Self {
        let prior = std::env::var_os(key);
        // SAFETY: callers are `#[serial]`, so no other thread touches the env.
        unsafe { std::env::set_var(key, value) };
        Self { key, prior }
    }

    /// Unset `key` for the guard's lifetime.
    pub fn unset(key: &'static str) -> Self {
        let prior = std::env::var_os(key);
        // SAFETY: see [`EnvGuard::set`].
        unsafe { std::env::remove_var(key) };
        Self { key, prior }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        // SAFETY: see [`EnvGuard::set`].
        match self.prior.take() {
            Some(v) => unsafe { std::env::set_var(self.key, v) },
            None => unsafe { std::env::remove_var(self.key) },
        }
    }
}

/// Environment names a test child must not inherit. Kept as a const so a unit
/// test can pin credential and rename coverage without mutating the process
/// environment.
pub(crate) const SCRUBBED_ENV_VARS: &[&str] = &[
    // Current product-prefixed names. Scrub both prefixes: a reader may
    // still consult either during the rename.
    "OPEN_BUILD_AUTH",
    "OPEN_BUILD_DEPLOYMENT_KEY",
    "OPEN_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE",
    "OPEN_BUILD_API_KEY",
    "OPEN_BUILD_CONFIG",
    "OPEN_BUILD_CONFIG_PATH",
    "OPEN_BUILD_CLI_CHAT_PROXY_BASE_URL",
    "OPEN_BUILD_MODELS_BASE_URL",
    "OPEN_BUILD_MODELS_LIST_URL",
    "OPEN_BUILD_XAI_API_BASE_URL",
    "OPEN_BUILD_FEEDBACK_BASE_URL",
    "OPEN_BUILD_MANAGED_CONFIG_URL",
    "OPEN_BUILD_AUTH_PROVIDER_COMMAND",
    "OPEN_BUILD_FEEDBACK_ENABLED",
    // Legacy branded names, read as fallbacks.
    "DEEPSEEK_BUILD_AUTH", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_DEPLOYMENT_KEY", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_CONFIG", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_CONFIG_PATH", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_CLI_CHAT_PROXY_BASE_URL", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_MODELS_BASE_URL", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_MODELS_LIST_URL", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_XAI_API_BASE_URL", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_FEEDBACK_BASE_URL", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_MANAGED_CONFIG_URL", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_AUTH_PROVIDER_COMMAND", // egress-allow: legacy-branding test-isolation scrub
    "DEEPSEEK_BUILD_API_KEY", // egress-allow: legacy-branding test-isolation scrub
    // Pre-rename xAI names.
    "GROK_AUTH_PATH",
    "GROK_CODE_XAI_API_KEY",
    "GROK_EXTRA_AUTH_KEY",
    "GROK_MANAGED_CONFIG",
    "GROK_API_KEY",
    "XAI_API_KEY",
    // Provider credential.
    "DEEPSEEK_API_KEY",
    "OTEL_EXPORTER_OTLP_HEADERS",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
];

/// Scrub credentials and config-steering overrides from a child process before
/// spawning it. Removes every [`SCRUBBED_ENV_VARS`] entry plus the current and
/// legacy home aliases, `GROK_API_KEY` (the legacy key alias), `GROK_HOME`,
/// and `GROK_AGENT_DASHBOARD`. The credential names mirror
/// `FIRST_PARTY_CREDENTIAL_ENV_VARS` in `xai-grok-env`'s registry, so a
/// developer's exported credentials or endpoint overrides cannot reach a test
/// child.
pub fn scrub_child_env(cmd: &mut Command) -> &mut Command {
    for var in SCRUBBED_ENV_VARS {
        cmd.env_remove(var);
    }
    cmd.env_remove("OPEN_BUILD_HOME")
        .env_remove("DEEPSEEK_BUILD_HOME") // egress-allow: legacy-branding test-isolation home alias
        .env_remove("GROK_API_KEY")
        .env_remove("GROK_HOME")
        .env_remove("GROK_AGENT_DASHBOARD")
}

/// # Safety
/// No other thread may access the environment concurrently; call before any other thread exists.
pub unsafe fn isolate_grok_env(home: &Path) {
    // SAFETY: forwarded to the caller.
    unsafe {
        std::env::set_var("OPEN_BUILD_HOME", home);
        // The legacy home alias stays set while the rename is in flight so a
        // child that still reads the old name sees the same isolated home.
        std::env::set_var("DEEPSEEK_BUILD_HOME", home); // egress-allow: legacy-branding test-isolation home alias
        for var in SCRUBBED_ENV_VARS {
            std::env::remove_var(var);
        }
        std::env::set_var("OPEN_BUILD_FEEDBACK_ENABLED", "false");
        std::env::set_var("DEEPSEEK_BUILD_FEEDBACK_ENABLED", "false"); // egress-allow: legacy-branding test-isolation scrub
        std::env::set_var("GROK_TRACE_UPLOAD", "false");
    }
}

fn workspace_root() -> PathBuf {
    // nth(3): crate is nested three levels below the cargo workspace root.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("workspace root")
        .to_path_buf()
}

fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("target"))
}

/// Resolve a workspace binary: the prebuilt `target/debug/<bin>`, else `cargo build -p <package>
/// --bin <bin>` with stdin closed, `pager_env()` applied, and the child detached from the TTY.
pub fn ensure_cargo_bin(package: &str, bin: &str) -> PathBuf {
    let binary = target_dir()
        .join("debug")
        .join(format!("{bin}{}", std::env::consts::EXE_SUFFIX));
    if binary.exists() {
        return binary;
    }

    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let mut cmd = Command::new(&cargo);
    cmd.current_dir(workspace_root())
        .args(["build", "-p", package, "--bin", bin])
        .stdin(std::process::Stdio::null())
        .envs(xai_tty_utils::pager_env());
    xai_tty_utils::detach_std_command(&mut cmd);
    let output = cmd
        .output()
        .unwrap_or_else(|e| panic!("failed to spawn {cargo} to build {bin}: {e}"));

    assert!(
        output.status.success(),
        "failed to build {bin} (exit {:?})\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(
        binary.exists(),
        "{bin} build completed but binary missing at {}",
        binary.display()
    );
    binary
}

// Reserve four cores for the pager children other test threads spawn, so a cold build does not starve them.
fn build_jobs() -> usize {
    let cores = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1);
    cores.saturating_sub(4).max(1)
}

pub fn ensure_cargo_bin_with_features(
    package: &str,
    bin: &str,
    features: &[&str],
    target_subdir: &str,
) -> PathBuf {
    let out_target = target_dir().join(target_subdir);
    let binary = out_target
        .join("debug")
        .join(format!("{bin}{}", std::env::consts::EXE_SUFFIX));
    if binary.exists() {
        return binary;
    }

    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let mut cmd = Command::new(&cargo);
    cmd.current_dir(workspace_root())
        .args(["build", "-p", package, "--bin", bin])
        .args(["--features", &features.join(",")])
        .args(["--jobs", &build_jobs().to_string()])
        .env("CARGO_TARGET_DIR", &out_target)
        .stdin(std::process::Stdio::null())
        .envs(xai_tty_utils::pager_env());
    xai_tty_utils::detach_std_command(&mut cmd);
    let output = cmd
        .output()
        .unwrap_or_else(|e| panic!("failed to spawn {cargo} to build {bin}: {e}"));

    assert!(
        output.status.success(),
        "failed to build {bin} with features {features:?} (exit {:?})\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(
        binary.exists(),
        "{bin} build completed but binary missing at {}",
        binary.display()
    );
    binary
}

/// Resolve the pager binary: the prebuilt `target/debug/<name>`, else `cargo build -p xai-grok-pager-bin --bin <name>`.
/// The bin target was renamed to `open-build` with the rebrand; the package name is unchanged (D2).
pub fn grok_binary() -> PathBuf {
    if let Some(path) = resolved_override() {
        return path;
    }
    if let Some(path) = env_binary("OPEN_BUILD_BINARY") {
        return path;
    }

    if let Ok(path) = std::env::var("CARGO_BIN_EXE_open-build") {
        let p = PathBuf::from(path);
        if p.exists() {
            return p;
        }
    }

    ensure_cargo_bin("xai-grok-pager-bin", "open-build")
}

fn resolved_override() -> Option<PathBuf> {
    OPEN_BUILD_BINARY_OVERRIDE.get().cloned()
}

pub fn env_binary(key: &str) -> Option<PathBuf> {
    let path = std::env::var(key).ok().filter(|path| !path.is_empty())?;
    let p = PathBuf::from(path);
    assert!(p.exists(), "{key} does not exist: {}", p.display());
    // Bazel leaves this path runfiles-relative, and the child cwd is not the runfiles root.
    Some(std::path::absolute(&p).unwrap_or(p))
}

/// Off `target/debug`, so this build cannot overwrite [`grok_binary`].
fn shipped_pager_target_dir() -> PathBuf {
    target_dir().join("shipped-pager")
}

fn feature_stamp(features: &[&str]) -> String {
    format!("no-default:{}", features.join(","))
}

fn stamp_matches(stamp: &Path, wanted: &str) -> bool {
    std::fs::read_to_string(stamp)
        .ok()
        .is_some_and(|have| have == wanted)
}

fn reuse_shipped_binary(binary: &Path, stamp: &Path, wanted: &str) -> bool {
    binary.exists() && stamp_matches(stamp, wanted)
}

/// The feature stamp rejects a mismatched binary; cargo still runs.
pub fn ensure_default_target_with_features(package: &str, bin: &str, features: &[&str]) -> PathBuf {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    build_shipped_pager(
        package,
        bin,
        features,
        &shipped_pager_target_dir(),
        &workspace_root(),
        &cargo,
    )
}

fn build_shipped_pager(
    package: &str,
    bin: &str,
    features: &[&str],
    out_target: &Path,
    workspace: &Path,
    cargo: &str,
) -> PathBuf {
    let binary = out_target
        .join("debug")
        .join(format!("{bin}{}", std::env::consts::EXE_SUFFIX));
    let stamp = binary.with_extension("features");
    let wanted = feature_stamp(features);
    if binary.exists() && !reuse_shipped_binary(&binary, &stamp, &wanted) {
        std::fs::remove_file(&binary).unwrap_or_else(|e| {
            panic!(
                "failed to reject {bin} with a mismatched feature stamp at {}: {e}",
                binary.display()
            )
        });
    }

    let mut cmd = Command::new(cargo);
    cmd.current_dir(workspace)
        .args(["build", "-p", package, "--bin", bin])
        .args(["--no-default-features", "--features"])
        .arg(features.join(","))
        .args(["--jobs", &build_jobs().to_string()])
        .env("CARGO_TARGET_DIR", out_target)
        .stdin(std::process::Stdio::null())
        .envs(xai_tty_utils::pager_env());
    xai_tty_utils::detach_std_command(&mut cmd);
    let output = cmd
        .output()
        .unwrap_or_else(|e| panic!("failed to spawn {cargo} to build {bin}: {e}"));
    assert!(
        output.status.success(),
        "failed to build {bin} with features {features:?} (exit {:?})\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(
        binary.exists(),
        "{bin} build completed but binary missing at {}",
        binary.display()
    );
    std::fs::write(&stamp, &wanted).unwrap_or_else(|e| {
        panic!(
            "failed to record features for {bin} at {}: {e}",
            stamp.display()
        )
    });
    binary
}

pub fn git_workdir() -> TestSandbox {
    TestSandbox::builder().git().build()
}

#[cfg(test)]
mod tests {
    use super::SCRUBBED_ENV_VARS;
    use super::{
        build_shipped_pager, feature_stamp, reuse_shipped_binary, shipped_pager_target_dir,
        target_dir,
    };

    /// The scrub list must cover every first-party credential surface and both
    /// rename prefixes; a dropped entry would leak a credential into a child.
    #[test]
    fn scrub_list_covers_credentials_and_both_prefixes() {
        for name in [
            // FIRST_PARTY_CREDENTIAL_ENV_VARS, mirrored here so a dropped
            // scrub row fails this test without adding a crate dependency.
            "OPEN_BUILD_AUTH",
            "OPEN_BUILD_DEPLOYMENT_KEY",
            "OPEN_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE",
            "OPEN_BUILD_API_KEY",
            "DEEPSEEK_BUILD_AUTH", // egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_BUILD_DEPLOYMENT_KEY", // egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_BUILD_TRACE_UPLOAD_CREDENTIALS_FILE", // egress-allow: legacy-branding credential-redaction-list
            "DEEPSEEK_BUILD_API_KEY", // egress-allow: legacy-branding credential-redaction-list
            "GROK_AUTH_PATH",
            "GROK_CODE_XAI_API_KEY",
            "GROK_EXTRA_AUTH_KEY",
            "XAI_API_KEY",
            "DEEPSEEK_API_KEY",
            "OTEL_EXPORTER_OTLP_HEADERS",
            // Rename-scoped config and model overrides for both prefixes.
            "OPEN_BUILD_CONFIG",
            "OPEN_BUILD_CONFIG_PATH",
            "OPEN_BUILD_CLI_CHAT_PROXY_BASE_URL",
            "OPEN_BUILD_MODELS_BASE_URL",
            "OPEN_BUILD_MODELS_LIST_URL",
            "OPEN_BUILD_XAI_API_BASE_URL",
            "OPEN_BUILD_FEEDBACK_BASE_URL",
            "OPEN_BUILD_MANAGED_CONFIG_URL",
            "OPEN_BUILD_AUTH_PROVIDER_COMMAND",
            "OPEN_BUILD_FEEDBACK_ENABLED",
            "DEEPSEEK_BUILD_CONFIG", // egress-allow: legacy-branding test-isolation scrub
            "DEEPSEEK_BUILD_CONFIG_PATH", // egress-allow: legacy-branding test-isolation scrub
            "DEEPSEEK_BUILD_MODELS_BASE_URL", // egress-allow: legacy-branding test-isolation scrub
            "DEEPSEEK_BUILD_MODELS_LIST_URL", // egress-allow: legacy-branding test-isolation scrub
            "DEEPSEEK_BUILD_XAI_API_BASE_URL", // egress-allow: legacy-branding test-isolation scrub
            "DEEPSEEK_BUILD_FEEDBACK_BASE_URL", // egress-allow: legacy-branding test-isolation scrub
            "DEEPSEEK_BUILD_MANAGED_CONFIG_URL", // egress-allow: legacy-branding test-isolation scrub
            "DEEPSEEK_BUILD_AUTH_PROVIDER_COMMAND", // egress-allow: legacy-branding test-isolation scrub
            // Proxy variables.
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            assert!(
                SCRUBBED_ENV_VARS.contains(&name),
                "{name} must be scrubbed from the child environment"
            );
        }

        let mut seen = std::collections::HashSet::new();
        for name in SCRUBBED_ENV_VARS {
            assert!(seen.insert(*name), "duplicate scrub entry: {name}");
        }
    }

    #[test]
    fn shipped_pager_binary_is_not_the_grok_binary_path() {
        let name = format!("xai-grok-pager{}", std::env::consts::EXE_SUFFIX);
        let grok = target_dir().join("debug").join(&name);
        let shipped = shipped_pager_target_dir().join("debug").join(&name);
        assert_ne!(grok, shipped);
    }

    #[test]
    fn feature_stamp_mismatch_rejects_the_shipped_binary() {
        let dir = std::env::temp_dir().join("shipped-pager-stamp-mismatch");
        let binary = dir.join(format!("xai-grok-pager{}", std::env::consts::EXE_SUFFIX));
        let stamp = binary.with_extension("features");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&binary, b"shipped").unwrap();
        let wanted = feature_stamp(&["jemalloc", "chat"]);
        std::fs::write(&stamp, feature_stamp(&["jemalloc"])).unwrap();
        assert!(
            !reuse_shipped_binary(&binary, &stamp, &wanted),
            "a mismatched feature stamp must not reuse the binary"
        );
        std::fs::write(&stamp, &wanted).unwrap();
        assert!(
            reuse_shipped_binary(&binary, &stamp, &wanted),
            "a matching feature stamp may reuse the binary"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn matching_feature_stamp_still_asks_cargo() {
        let dir = std::env::temp_dir().join(format!("shipped-pager-cargo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let out_target = dir.join("out");
        let debug = out_target.join("debug");
        std::fs::create_dir_all(&debug).unwrap();
        let binary = debug.join(format!("xai-grok-pager{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&binary, b"stale").unwrap();
        let features = ["jemalloc", "chat"];
        std::fs::write(binary.with_extension("features"), feature_stamp(&features)).unwrap();
        let marker = dir.join("invoked");
        let cargo = dir.join("cargo");
        std::fs::write(
            &cargo,
            format!("#!/bin/sh\nprintf yes > '{}'\n", marker.display()),
        )
        .unwrap();
        let mut perms = std::fs::metadata(&cargo).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(&cargo, perms).unwrap();
        let got = build_shipped_pager(
            "xai-grok-pager-bin",
            "xai-grok-pager",
            &features,
            &out_target,
            &dir,
            cargo.to_str().unwrap(),
        );
        assert_eq!(got, binary);
        assert_eq!(
            std::fs::read_to_string(&marker).unwrap_or_default(),
            "yes",
            "matching feature stamp must not return the cached binary without cargo"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
