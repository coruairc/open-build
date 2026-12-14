pub mod changelog;
pub mod dual_clock;
pub mod event_id;
pub mod grok_home;
pub mod secure_file;
pub mod subprocess;
pub mod tips;
pub mod uname;
pub use xai_grok_shared::clipboard;
pub use xai_grok_shared::stderr::{stderr_lock, with_locked_stderr};
/// Generate a pseudo-random f64 in [0.0, 1.0). Entropy comes entirely from `RandomState::new()`, which the OS seeds (via `getrandom`) on each call.
/// Dividing the top 53 hash bits by `2^53` stays uniform where casting a full `u64` to `f64` would collide values above `2^52`.
/// Not cryptographically secure; suitable for sampling and feature rollouts, not for security-sensitive uses.
pub fn random_f64() -> f64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let random_state = RandomState::new();
    let mut hasher = random_state.build_hasher();
    hasher.write_u64(0x517cc1b727220a95);
    (hasher.finish() >> 11) as f64 / (1u64 << 53) as f64
}
/// Returns `true` with probability `rate` (0.0 to 1.0).
pub fn probabilistic_sample(rate: f64) -> bool {
    random_f64() < rate
}
/// Expand a leading `~` to the home directory; other paths pass through.
pub fn expand_home(s: &str) -> std::path::PathBuf {
    if let Some(stripped) = s.strip_prefix("~/") {
        if let Some(home) = xai_dirs::home_dir() {
            return home.join(stripped);
        }
    } else if s == "~"
        && let Some(home) = xai_dirs::home_dir()
    {
        return home;
    }
    std::path::PathBuf::from(s)
}
#[cfg(test)]
mod expand_home_tests {
    use super::expand_home;
    #[test]
    fn passthrough_for_absolute_path() {
        assert_eq!(
            expand_home("/abs/path"),
            std::path::PathBuf::from("/abs/path")
        );
    }
    #[test]
    fn passthrough_for_relative_path() {
        assert_eq!(
            expand_home("rel/path"),
            std::path::PathBuf::from("rel/path")
        );
    }
    #[test]
    fn bare_tilde() {
        let home = xai_dirs::home_dir().expect("home_dir required for this test");
        assert_eq!(expand_home("~"), home);
    }
    #[test]
    fn tilde_slash() {
        let home = xai_dirs::home_dir().expect("home_dir required for this test");
        assert_eq!(expand_home("~/foo/bar"), home.join("foo/bar"));
    }
    #[test]
    fn does_not_handle_user_tilde() {
        assert_eq!(
            expand_home("~bob/path"),
            std::path::PathBuf::from("~bob/path")
        );
    }
}
/// True when `candidate` is `trusted_base` or a path under it (same scheme, host, and port).
pub fn matches_trusted_base_url(candidate: &str, trusted_base: &str) -> bool {
    let Ok(candidate) = reqwest::Url::parse(candidate) else {
        return false;
    };
    let Ok(trusted) = reqwest::Url::parse(trusted_base) else {
        return false;
    };
    let trusted_path = trusted.path();
    let candidate_path = candidate.path();
    // A trusted base with no path of its own ("/") owns every path on the host;
    // a base with a path owns that path and its subpaths.
    let path_matches = trusted_path == "/"
        || candidate_path == trusted_path
        || candidate_path
            .strip_prefix(trusted_path)
            .is_some_and(|suffix| suffix.starts_with('/'));
    candidate.scheme() == trusted.scheme()
        && candidate.host_str() == trusted.host_str()
        && candidate.port_or_known_default() == trusted.port_or_known_default()
        && path_matches
}
/// True for xAI-operated endpoints (`*.x.ai`, model-proxy, and optional non-production xAI hosts when that feature is enabled). `disable_api_key_auth` refuses keys only for these; other hosts are BYOK and exempt.
/// Safe against invalid URLs and suffix attacks (`evil-x.ai.example`). Scheme-agnostic so credential *refusal* fails closed. To decide where to *attach* a credential, use [`is_xai_api_bearer_url`].
pub fn is_xai_api_url(url: &str) -> bool {
    is_xai_api_url_impl(url, false)
}
/// Like [`is_xai_api_url`], but requires `https` on every arm, so a session bearer is never attached to a cleartext endpoint, including loopback.
/// A co-located process could otherwise read a token sent to `http://localhost`.
pub fn is_xai_api_bearer_url(url: &str) -> bool {
    if is_trusted_xai_https_url(url) {
        return true;
    }
    false
}
/// True for trusted first-party xAI HTTPS routes, excluding arbitrary loopback URLs.
pub fn is_trusted_xai_https_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    if is_loopback_host(&parsed) {
        return false;
    }
    is_first_party_api_origin(&parsed)
}
fn is_xai_api_url_impl(url: &str, require_https: bool) -> bool {
    if require_https {
        return is_xai_api_bearer_url(url);
    }
    // Loopback (local mock servers on any port) counts as first-party for credential refusal.
    if let Ok(u) = reqwest::Url::parse(url)
        && let Some(h) = u.host_str()
        && (h == "localhost" || h == "127.0.0.1" || h == "::1" || h == "[::1]")
    {
        return true;
    }
    reqwest::Url::parse(url)
        .ok()
        .is_some_and(|parsed| is_first_party_api_origin(&parsed))
}
/// `https://api.deepseek.com` on port 443 (explicit or implied) only.
/// Any other scheme or port on the same host is not first-party, so the key is never sent there.
fn is_first_party_api_origin(parsed: &reqwest::Url) -> bool {
    parsed.scheme() == "https"
        && parsed.host_str().is_some_and(is_first_party_api_host)
        && parsed.port_or_known_default() == Some(443)
}
/// The only first-party API host: exactly `api.deepseek.com`.
/// Every other host (xAI hosts, other `*.deepseek.com` subdomains, lookalikes)
/// is NOT first-party, so the key/session bearer is never auto-attached (fail-closed).
fn is_first_party_api_host(host: &str) -> bool {
    host == "api.deepseek.com"
}
fn is_loopback_host(parsed: &reqwest::Url) -> bool {
    match parsed.host() {
        Some(url::Host::Domain(host)) => host == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}
/// Truncate a string to at most `max_chars` characters.
/// Slices at char boundaries so multi-byte UTF-8 never panics.
pub fn truncate(s: &str, max_chars: usize) -> &str {
    if s.len() <= max_chars {
        return s;
    }
    match s.char_indices().nth(max_chars) {
        Some((i, _)) => s.get(..i).unwrap_or(s),
        None => s,
    }
}
/// Check if a process is still alive.
/// Unix: `kill(pid, 0)` via `nix`. True if the process exists (even under a different UID); false only on ESRCH.
/// Windows: `OpenProcess(SYNCHRONIZE)` then `WaitForSingleObject(0)`. True while running; false on exit, absence, or open failure.
#[cfg(unix)]
pub fn is_process_alive(pid: u32) -> bool {
    use nix::errno::Errno;
    use nix::sys::signal::kill;
    use nix::unistd::Pid;
    match kill(Pid::from_raw(pid as i32), None) {
        Ok(()) => true,
        Err(Errno::ESRCH) => false,
        Err(_) => true,
    }
}
#[cfg(windows)]
pub fn is_process_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }) else {
        return false;
    };
    let wait_result = unsafe { WaitForSingleObject(handle, 0) };
    let _ = unsafe { CloseHandle(handle) };
    wait_result == WAIT_TIMEOUT
}
/// Which termination signal to send.
/// On Windows both map to `TerminateProcess` (already forceful), so the distinction only matters on Unix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillSignal {
    /// Graceful `SIGTERM` (Unix); the process may catch and drain.
    Term,
    /// Forceful `SIGKILL` (Unix); the process cannot catch or block it.
    Kill,
}
/// Terminate a process by PID with `SIGTERM`. Idempotent: already-dead is `Ok`.
pub fn kill_process_by_pid(pid: u32) -> std::io::Result<()> {
    kill_process_with_signal(pid, KillSignal::Term)
}
/// Terminate a process by PID with a chosen signal. Idempotent: already-dead is `Ok`. Unix: `SIGTERM`/`SIGKILL` via `nix::sys::signal::kill`; ESRCH maps to `Ok`.
/// Windows: `OpenProcess(PROCESS_TERMINATE)` then `TerminateProcess`; ERROR_INVALID_PARAMETER maps to `Ok`. `TerminateProcess` is already forceful, so `signal` is ignored.
pub fn kill_process_with_signal(pid: u32, signal: KillSignal) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use nix::errno::Errno;
        use nix::sys::signal::{Signal, kill};
        use nix::unistd::Pid;
        let sig = match signal {
            KillSignal::Term => Signal::SIGTERM,
            KillSignal::Kill => Signal::SIGKILL,
        };
        match kill(Pid::from_raw(pid as i32), sig) {
            Ok(()) | Err(Errno::ESRCH) => Ok(()),
            Err(e) => Err(std::io::Error::from_raw_os_error(e as i32)),
        }
    }
    #[cfg(windows)]
    {
        let _ = signal;
        use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER};
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
        use windows::core::HRESULT;
        let no_such_process = HRESULT::from_win32(ERROR_INVALID_PARAMETER.0);
        let handle = match unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            Ok(h) => h,
            Err(e) if e.code() == no_such_process => return Ok(()),
            Err(e) => {
                return Err(std::io::Error::other(format!("OpenProcess({pid}): {e}")));
            }
        };
        let terminate = unsafe { TerminateProcess(handle, 0) };
        let _ = unsafe { CloseHandle(handle) };
        terminate.map_err(|e| std::io::Error::other(format!("TerminateProcess({pid}): {e}")))
    }
}
/// Command-line arguments of `pid`. Exact on Linux (/proc); approximate on
/// macOS/BSD (`ps`, whitespace-split — fine for flag lookups); `None` on
/// Windows or when the process is gone.
pub fn process_cmdline_args(pid: u32) -> Option<Vec<String>> {
    #[cfg(target_os = "linux")]
    {
        let data = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let args: Vec<String> = data
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
            .map(|part| String::from_utf8_lossy(part).into_owned())
            .collect();
        (!args.is_empty()).then_some(args)
    }
    #[cfg(all(not(target_os = "linux"), not(windows)))]
    {
        let mut cmd = std::process::Command::new("ps");
        cmd.args(["-o", "args=", "-p", &pid.to_string()])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        xai_tty_utils::detach_std_command(&mut cmd);
        let output = cmd.output().ok()?;
        if !output.status.success() {
            return None;
        }
        let args: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        (!args.is_empty()).then_some(args)
    }
    #[cfg(windows)]
    {
        let _ = pid;
        None
    }
}
/// True if `pid` is a grok process; pairs with [`kill_process_by_pid`] to avoid killing a recycled PID.
/// Best-effort on macOS/BSD (liveness-only via `kill -0`), exact on Linux (/proc cmdline) and Windows (image path).
pub fn is_grok_process(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let cmdline_path = format!("/proc/{pid}/cmdline");
        match std::fs::read(&cmdline_path) {
            Ok(data) => String::from_utf8_lossy(&data).contains("grok"),
            Err(_) => false,
        }
    }
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        };
        use windows::core::PWSTR;
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
        else {
            return false;
        };
        let mut buf: Vec<u16> = vec![0; 1024];
        let mut size: u32 = buf.len() as u32;
        let result = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
        };
        let _ = unsafe { CloseHandle(handle) };
        if result.is_err() {
            return false;
        }
        let Some(name) = buf.get(..size as usize) else {
            return false;
        };
        String::from_utf16_lossy(name)
            .to_ascii_lowercase()
            .contains("grok")
    }
    #[cfg(all(not(target_os = "linux"), not(windows)))]
    {
        let mut cmd = std::process::Command::new("kill");
        cmd.args(["-0", &pid.to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        xai_tty_utils::detach_std_command(&mut cmd);
        cmd.status().is_ok_and(|s| s.success())
    }
}
/// Stricter [`is_grok_process`] for the path that auto-kills zombie leaders. On macOS/BSD it matches the name via `ps` instead of liveness-only, so it never SIGKILLs a recycled PID now owned by an unrelated process.
/// Linux/Windows already match exactly, so this delegates there. Use the permissive [`is_grok_process`] for operator-driven `grok leaders kill`.
pub fn is_grok_process_strict(pid: u32) -> bool {
    #[cfg(all(not(target_os = "linux"), not(windows)))]
    {
        let mut cmd = std::process::Command::new("ps");
        cmd.args(["-p", &pid.to_string(), "-o", "comm="])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        xai_tty_utils::detach_std_command(&mut cmd);
        match cmd.output() {
            Ok(out) if out.status.success() => {
                let comm = String::from_utf8_lossy(&out.stdout);
                comm.lines()
                    .next()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .and_then(|line| std::path::Path::new(line).file_name())
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.to_ascii_lowercase().contains("grok"))
            }
            _ => false,
        }
    }
    #[cfg(any(target_os = "linux", windows))]
    {
        is_grok_process(pid)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_party_requires_https_port_443() {
        for ok in [
            "https://api.deepseek.com",
            "https://api.deepseek.com/v1/chat/completions",
            "https://api.deepseek.com:443/v1",
        ] {
            assert!(is_xai_api_url(ok), "{ok}");
            assert!(is_xai_api_bearer_url(ok), "{ok}");
        }
        for bad in [
            "https://api.deepseek.com:8443/v1",
            "https://api.deepseek.com:80/v1",
            "http://api.deepseek.com/v1",
            "http://api.deepseek.com:443/v1",
        ] {
            assert!(!is_xai_api_url(bad), "{bad}");
            assert!(!is_xai_api_bearer_url(bad), "{bad}");
        }
        // Loopback mock servers stay first-party for refusal, never for bearer attachment.
        assert!(is_xai_api_url("http://127.0.0.1:8080/v1"));
        assert!(!is_xai_api_bearer_url("http://127.0.0.1:8080/v1"));
    }
    #[test]
    fn test_first_party_url_accepts_proxy_subpath() {
        assert!(is_xai_api_url(
            "https://api.deepseek.com/v1/chat/completions"
        ));
    }
    #[test]
    fn test_first_party_url_rejects_foreign_api() {
        // The configured proxy origin is first-party; unrelated API hosts are not.
        assert!(!is_xai_api_url("https://api.openai.com/v1"));
        assert!(!is_xai_api_url("https://api.anthropic.com/v1"));
    }
    #[test]
    fn test_first_party_url_rejects_spoofed_hostname() {
        assert!(!is_xai_api_url("https://api.deepseek.com.evil.example/v1"));
    }
    #[test]
    fn test_first_party_url_rejects_origin_prefix_confusion() {
        // `deepseek.com.attacker.example` must not be read as the first-party origin.
        assert!(!is_xai_api_url(
            "https://deepseek.com.attacker.example/v1/chat/completions"
        ));
    }
    #[test]
    fn test_is_xai_api_url() {
        assert!(is_xai_api_url("https://api.deepseek.com/v1"));
        assert!(is_xai_api_url(
            "https://api.deepseek.com/v1/chat/completions"
        ));
        assert!(!is_xai_api_url("https://x.ai"));
        assert!(!is_xai_api_url("https://api.x.ai/v1")); // egress-allow: negative assertion; proves legacy xAI hosts are not first-party
        assert!(!is_xai_api_url("https://grok.com")); // egress-allow: negative assertion; proves legacy branding hosts are not first-party
        assert!(!is_xai_api_url("https://deepseek.com.evil.io"));
        assert!(!is_xai_api_url("https://foo.deepseek.com"));
        assert!(is_xai_api_url(
            "https://api.deepseek.com/v1/chat/completions"
        ));
        assert!(!is_xai_api_url("https://api.openai.com/v1"));
        assert!(!is_xai_api_url("https://api.anthropic.com/v1"));
        assert!(!is_xai_api_url("https://generativelanguage.googleapis.com"));
        assert!(!is_xai_api_url("https://api.deepseek.com.evil.example/v1"));
        assert!(!is_xai_api_url("https://evil-x.ai.attacker.com/v1"));
        assert!(!is_xai_api_url("https://prefixopen-build/v1"));
        assert!(!is_xai_api_url("not-a-url"));
        assert!(!is_xai_api_url(""));
        // rc5: first-party means https on port 443 only; cleartext is not first-party.
        assert!(!is_xai_api_url("http://api.deepseek.com/v1"));
        assert!(is_xai_api_url("http://localhost:11434/v1"));
    }
    #[test]
    fn test_is_xai_api_bearer_url() {
        assert!(is_xai_api_bearer_url("https://api.deepseek.com/v1"));
        assert!(!is_xai_api_bearer_url("http://api.deepseek.com/v1"));
        assert!(!is_xai_api_bearer_url("http://localhost:11434/v1"));
        {
            assert!(!is_xai_api_bearer_url("https://localhost:11434/v1"));
            assert!(!is_xai_api_bearer_url("https://127.0.0.2:11434/v1"));
            assert!(!is_xai_api_bearer_url("https://[::1]:11434/v1"));
        }
        assert!(is_xai_api_bearer_url("https://api.deepseek.com/v1"));
        assert!(!is_xai_api_bearer_url(
            "https://api.deepseek.com@attacker.example/v1"
        ));
        assert!(!is_xai_api_bearer_url("https://х.ai/v1"));
    }
    #[test]
    fn test_truncate() {
        assert_eq!(truncate("hello", 5), "hello");
        assert_eq!(truncate("hello world", 5), "hello");
        assert_eq!(truncate("abc🎉🎉def", 5), "abc🎉🎉");
    }
    #[test]
    fn is_process_alive_current_process() {
        assert!(is_process_alive(std::process::id()));
    }
    #[test]
    fn is_process_alive_dead_pid() {
        assert!(!is_process_alive(4_000_000_000));
    }
    #[cfg(unix)]
    #[test]
    fn is_process_alive_init_process() {
        assert!(is_process_alive(1));
    }
    #[test]
    fn kill_process_by_pid_already_dead_is_ok() {
        assert!(kill_process_by_pid(4_000_000_000).is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn kill_process_by_pid_terminates_live_child() {
        #[allow(clippy::disallowed_methods)]
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .expect("spawn sleep");
        let pid = child.id();
        kill_process_by_pid(pid).expect("kill should succeed");
        let status = child.wait().expect("wait child");
        assert!(
            !status.success(),
            "sleep was terminated, not exited cleanly"
        );
    }
    #[test]
    fn is_grok_process_self_true_impossible_pid_false() {
        assert!(is_grok_process(std::process::id()));
        assert!(!is_grok_process(u32::MAX));
    }
    #[test]
    fn is_grok_process_strict_self_true_impossible_pid_false() {
        assert!(is_grok_process_strict(std::process::id()));
        assert!(!is_grok_process_strict(u32::MAX));
    }
    #[cfg(unix)]
    #[test]
    fn kill_process_with_signal_sigkill_terminates_live_child() {
        #[allow(clippy::disallowed_methods)]
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .expect("spawn sleep");
        let pid = child.id();
        kill_process_with_signal(pid, KillSignal::Kill).expect("sigkill should succeed");
        let status = child.wait().expect("wait child");
        assert!(!status.success(), "sleep was killed, not exited cleanly");
    }
}
