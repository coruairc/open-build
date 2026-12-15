//! The open-build backend: xAI OAuth2, enterprise OIDC, the operator's auth binary, or a devbox.

use std::sync::Arc;

use super::{AuthBackend, LoginRequest};
use crate::refresh::{
    AuthSnapshot, ExternalBinaryRefresher, ExternalCommandRunner, OidcRefresher, TokenRefresher,
};
use crate::{AuthManager, GrokAuth, GrokComConfig};

#[derive(Default)]
pub struct GrokAuthBackend;

#[async_trait::async_trait(?Send)]
impl AuthBackend for GrokAuthBackend {
    fn scope_key(&self, config: &GrokComConfig) -> String {
        config.auth_scope()
    }

    /// Devbox auth files from before the OIDC flow wrote this key, and only this backend ever minted credentials into it.
    fn inherited_scopes(&self) -> &'static [&'static str] {
        &[crate::model::LEGACY_SCOPE]
    }

    /// An xAI login can come from OAuth2, a customer's own login provider, the auth binary, or a devbox, so there is no one issuer to check for.
    /// Saying yes to all of them is safe: a credential minted elsewhere still gets sent to xAI, which rejects it.
    fn owns(&self, _auth: &GrokAuth) -> bool {
        true
    }

    /// The session token may only reach the login authority. The caller passes
    /// the built-in provider's origin as `allowed_origin`; this compares the
    /// parsed origins (scheme, lowercase host, normalized port) and fails
    /// closed on any parse error, so a lookalike host, a port shift, or a
    /// scheme downgrade never receives the bearer.
    fn may_receive_session(&self, url: &str, allowed_origin: &str) -> bool {
        match (
            super::session_origin_parts(url),
            super::session_origin_parts(allowed_origin),
        ) {
            (Some(actual), Some(allowed)) => actual == allowed,
            // A candidate or authority that cannot be normalized never matches.
            _ => false,
        }
    }

    fn login_host(&self, config: &GrokComConfig) -> String {
        super::host_of(&config.grok_ws_origin)
    }

    fn is_xai_authority(&self) -> bool {
        true
    }

    async fn login(&self, req: LoginRequest<'_>) -> anyhow::Result<(GrokAuth, bool)> {
        crate::flow::run_auth_flow_steps(
            req.auth_manager,
            req.grok_com_config,
            req.config_device_flow,
            req.reauth,
            req.force_interactive,
            req.on_stderr,
            req.url_tx,
            req.code_rx,
            req.login_override,
        )
        .await
    }

    fn refresher(
        &self,
        manager: Arc<AuthManager>,
        auth_provider_command: Option<String>,
    ) -> Arc<dyn TokenRefresher> {
        match auth_provider_command {
            Some(cmd) => {
                let snapshot: Arc<dyn AuthSnapshot> = manager.clone();
                let runner: Arc<dyn ExternalCommandRunner> = manager;
                Arc::new(ExternalBinaryRefresher::new(runner, snapshot, cmd))
            }
            None => {
                let snapshot: Arc<dyn AuthSnapshot> = manager;
                Arc::new(OidcRefresher::new(snapshot))
            }
        }
    }
}
