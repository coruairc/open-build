//! Compile-time selection of the authority this build talks to.
//!
//! One implementation compiles, so the trait is a checklist: a backend that forgets a decision fails to build.
use crate::flow::StderrCallback;
use crate::refresh::TokenRefresher;
use crate::{AuthManager, AuthUrlInfo, GrokAuth, GrokComConfig, LoginTransportOverride};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};
mod grok;
/// The inputs of one login attempt.
pub struct LoginRequest<'a> {
    pub auth_manager: &'a Arc<AuthManager>,
    pub grok_com_config: &'a GrokComConfig,
    /// `[grok_com_config] login_device_flow` config tier, resolved by the caller (no longer a `GrokComConfig` field).
    pub config_device_flow: Option<bool>,
    pub reauth: bool,
    pub force_interactive: bool,
    pub on_stderr: Option<StderrCallback>,
    pub url_tx: Option<Rc<RefCell<Option<oneshot::Sender<AuthUrlInfo>>>>>,
    pub code_rx: Option<mpsc::Receiver<String>>,
    pub login_override: LoginTransportOverride,
}
/// `?Send`: `url_tx` is an `Rc`, so a login future can never cross threads.
#[async_trait::async_trait(?Send)]
pub trait AuthBackend {
    /// Key under which this backend owns its entry in auth.json.
    fn scope_key(&self, config: &GrokComConfig) -> String;
    /// Older scope keys this backend minted, and so may adopt from and tidy, most recent first.
    fn inherited_scopes(&self) -> &'static [&'static str];
    /// Whether this backend minted the credential, which the scope key alone cannot establish.
    fn owns(&self, auth: &GrokAuth) -> bool;
    /// Whether this backend's session token may be sent to `url`.
    /// A model entry carries its own base URL, so without this a poisoned or hand-edited entry aims the bearer anywhere.
    /// `allowed_origin` is the login authority — the built-in provider's origin — passed by the caller; implementations
    /// compare parsed origins (scheme, lowercase host, normalized port), never strings.
    fn may_receive_session(&self, url: &str, allowed_origin: &str) -> bool;
    /// The host to name when telling the user whose session they hold.
    fn login_host(&self, config: &GrokComConfig) -> String;
    /// Whether xAI issued this backend's credentials and may therefore receive them.
    /// Gates every request that carries the bearer to an xAI host, and every xAI-only policy.
    fn is_xai_authority(&self) -> bool;
    /// Obtain a credential; the flag reports whether a login actually ran.
    async fn login(&self, req: LoginRequest<'_>) -> anyhow::Result<(GrokAuth, bool)>;
    /// The renewal authority for the credentials this backend mints.
    fn refresher(
        &self,
        manager: Arc<AuthManager>,
        auth_provider_command: Option<String>,
    ) -> Arc<dyn TokenRefresher>;
}
pub type ActiveAuthBackend = grok::GrokAuthBackend;
/// Reports a URL the way a user says it, without the scheme.
pub fn host_of(url: &str) -> String {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url)
        .to_owned()
}
/// Parsed origin components for the session gate: lowercase http(s) scheme,
/// lowercase host (one trailing dot stripped), and the URL default-normalized
/// port. `None` on any parse failure, empty host, userinfo lookalike (the
/// `url` crate resolves those to the real host, which then simply differs),
/// or non-http(s) scheme — a candidate that cannot be normalized can never
/// match an allowed origin.
pub(crate) fn session_origin_parts(url: &str) -> Option<(String, String, Option<u16>)> {
    let parsed = url::Url::parse(url).ok()?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = parsed.host_str()?.to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host);
    if host.is_empty() {
        return None;
    }
    Some((scheme, host.to_owned(), parsed.port_or_known_default()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_of_drops_the_scheme_and_leaves_the_rest_alone() {
        assert_eq!(host_of("https://example.test"), "example.test");
        assert_eq!(host_of("http://localhost:8080"), "localhost:8080");
        assert_eq!(host_of("api.deepseek.com"), "api.deepseek.com");
    }

    /// T-09-07: the session gate compares parsed origins against the login
    /// authority. Lookalikes — subdomain, suffix, userinfo, port, scheme
    /// downgrade, trailing dot, uppercase — are rejected or normalized.
    #[test]
    fn session_gate_matches_only_the_allowed_origin() {
        let backend = grok::GrokAuthBackend;
        let allowed = "https://api.deepseek.com";
        let gate = |url: &str| backend.may_receive_session(url, allowed);

        // Exact and normalized-equal origins pass.
        for ok in [
            "https://api.deepseek.com",
            "https://api.deepseek.com/v1",
            "https://api.deepseek.com:443",
            "https://api.deepseek.com:443/chat/completions",
            "https://api.deepseek.com/path?q=1#f",
        ] {
            assert!(gate(ok), "{ok} is the allowed origin");
        }

        // Lookalikes never pass.
        for bad in [
            "",
            "not a url",
            "api.deepseek.com",                           // no scheme: not an absolute URL
            "https://api.deepseek.com.evil.test",         // suffix lookalike
            "https://sub.api.deepseek.com",               // subdomain
            "https://evil.test/https://api.deepseek.com", // path smuggling
            "https://api.deepseek.com:444",               // wrong port
            "https://api.deepseek.com:8443/v1",           // wrong port with path
            "http://api.deepseek.com",                    // scheme downgrade
            "ftp://api.deepseek.com",                     // non-http(s) scheme
            "https://api.deepseek.com@evil.test",         // userinfo lookalike: real host is evil.test
        ] {
            assert!(!gate(bad), "{bad} must not receive the session token");
        }

        // An unparsable or non-http(s) allowed origin fails closed.
        assert!(!backend.may_receive_session("https://api.deepseek.com", ""));
        assert!(!backend.may_receive_session("https://api.deepseek.com", "ftp://api.deepseek.com"));
    }

    #[test]
    fn uppercase_and_trailing_dot_do_not_escape() {
        let backend = grok::GrokAuthBackend;
        // Both sides normalize: case, trailing dot, explicit default port.
        assert!(backend.may_receive_session(
            "HTTPS://API.DEEPSEEK.COM./v1",
            "https://api.deepseek.com:443"
        ));
        assert!(backend.may_receive_session(
            "https://api.deepseek.com.",
            "HTTPS://API.DEEPSEEK.COM"
        ));
        // A trailing-dot lookalike of a different host still fails.
        assert!(!backend.may_receive_session(
            "https://api.deepseek.com.evil.test.",
            "https://api.deepseek.com"
        ));
        // http and https never normalize into each other, with or without case.
        assert!(!backend.may_receive_session(
            "HTTP://api.deepseek.com",
            "https://api.deepseek.com"
        ));
        assert!(backend.may_receive_session(
            "http://api.deepseek.com:80",
            "HTTP://API.DEEPSEEK.COM"
        ));
    }
}
