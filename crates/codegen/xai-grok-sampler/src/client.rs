//! HTTP client for the xAI sampling APIs.
//!
//! Owns the `reqwest::Client`, default request headers, and per-method defaults.
//! Talks the OpenAI-compatible Chat Completions shape (`/chat/completions`).
//!
//! All trace-upload and URL-based header injection is intentionally *not* here.
//! The session puts per-request headers (proxy auth, OTel context, etc.) into [`SamplerConfig::extra_headers`] before constructing the client.

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eventsource_stream::Eventsource;
use futures_util::stream::{self, BoxStream};
use futures_util::{Stream, StreamExt};
use indexmap::IndexMap;
use reqwest::header::{
    ACCEPT, AUTHORIZATION, CONTENT_ENCODING, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue,
    USER_AGENT,
};
use serde::Serialize;
use tracing::Instrument;

use xai_grok_sampling_types::error::{
    parse_error_code, try_parse_stream_error, user_facing_api_error_message,
};
use xai_grok_sampling_types::{
    ChatCompletionChunk, ChatCompletionRequest, ChatCompletionResponse, ConversationRequest,
    ConversationResponse, CreateResponseWrapper, DEFAULT_EXACT_REPETITION_MIN_TOKENS,
    DOOM_LOOP_CHECK_HEADER, EXACT_REPETITION_CHECK_HEADER, MessagesRequestWrapper,
    ResponseModelMetadata, Result, SamplingError, SentCredential, build_messages_request,
    is_check_event, messages, rs,
};

use crate::config::{AuthScheme, OriginClientInfo, RequestCompression, SamplerConfig};
use crate::events::SamplingErrorInfo;
use crate::request_compression::{compress_body, should_compress};
use crate::span_timing::{ERROR, ItemClass, STATUS_CODE, SUCCESS, StreamSpanTiming};
use crate::stream::decode::{
    DecodedMessageEvent, DecodedResponsesEvent, ResponsesStreamItem, decode_message_event,
    decode_responses_event,
};
use crate::stream_classify::{chat_chunk_class, message_event_class, responses_event_class};
use xai_grok_auth::bearer_suffix;

pub use xai_grok_sampling_types::ApiBackend;

/// Process-level fallback for the `x-deepseek-build-client-identifier` header.
const DEFAULT_CLIENT_IDENTIFIER: &str = xai_grok_brand::NAME;

/// Product identifier baked into User-Agent strings.
const AGENT_PRODUCT: &str = xai_grok_brand::NAME;

/// Default `anthropic-version` sent on Messages requests. A configured `extra_headers`
/// value wins because it is applied after this default.
const DEFAULT_ANTHROPIC_VERSION: &str = "2023-06-01";

/// First `anthropic-version` (inclusive) that rejects `temperature`, `top_p`, and
/// `top_k` on every model. The effective header may be the default or an
/// `extra_headers` override.
const SAMPLING_PARAMS_REMOVED_ANTHROPIC_VERSION: (u32, u32, u32) = (2026, 10, 21);

/// Parse an `anthropic-version` date (`YYYY-MM-DD`). Anything else is not comparable
/// and leaves the default behavior in place.
fn parse_anthropic_version(value: &str) -> Option<(u32, u32, u32)> {
    let mut parts = value.trim().split('-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((year, month, day))
}

/// Conservative fallback `max_tokens` for the Messages API when neither the request nor
/// the client defaults supply one. The provider requires a positive value.
const ANTHROPIC_DEFAULT_MAX_TOKENS: u32 = 8192;

/// Per-request `x-deepseek-build-*` headers. Optional fields are skipped when empty/`None`.
struct GrokRequestHeaders<'a> {
    conv_id: &'a str,
    req_id: &'a str,
    model_id: &'a str,
    session_id: &'a str,
    turn_idx: Option<&'a str>,
    /// Turn-level resubmit attempt; the proxy counts retry traffic by it.
    transient_retry: Option<&'a str>,
    agent_id: &'a str,
    deployment_id: Option<&'a str>,
    user_id: Option<&'a str>,
}

impl GrokRequestHeaders<'_> {
    fn apply(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        // Header names come from the centralized brand prefix so a rename is a
        // one-line change in `xai-grok-brand`.
        let h = |suffix: &str| format!("{}-{suffix}", xai_grok_brand::HEADER_PREFIX);
        let mut b = builder
            .header(h("conv-id"), self.conv_id)
            .header(h("req-id"), self.req_id)
            .header(h("model-override"), self.model_id)
            .header(h("session-id"), self.session_id)
            .header(h("agent-id"), self.agent_id);
        if let Some(idx) = self.turn_idx {
            b = b.header(h("turn-idx"), idx);
        }
        if let Some(attempt) = self.transient_retry {
            b = b.header(h("transient-retry"), attempt);
        }
        if let Some(id) = self.deployment_id.filter(|s| !s.is_empty()) {
            b = b.header(h("deployment-id"), id);
        }
        if let Some(id) = self.user_id.filter(|s| !s.is_empty()) {
            b = b.header(h("user-id"), id);
        }
        b
    }
}

/// On `response.completed` / `response.incomplete`, rewrite `usage.total_tokens` to the live context length from `context_details`.
/// Billing fields stay on the cumulative wire values, so telemetry is unaffected.
/// The terminal decoder calls this with the same raw JSON it parsed the event from.
pub(crate) fn apply_terminal_event_overrides(
    event: &mut rs::ResponseStreamEvent,
    value: &serde_json::Value,
) {
    let response = match event {
        rs::ResponseStreamEvent::ResponseCompleted(e) => &mut e.response,
        rs::ResponseStreamEvent::ResponseIncomplete(e) => &mut e.response,
        _ => return,
    };
    // Stash cost ticks in metadata for stream_responses.
    if let Some(ticks) = xai_grok_sampling_types::reported_cost_ticks(
        value
            .pointer("/response/usage/cost_in_usd_ticks")
            .and_then(|v| v.as_i64()),
    ) {
        response
            .metadata
            .get_or_insert_with(Default::default)
            .insert(COST_USD_TICKS_METADATA_KEY.to_owned(), ticks.to_string());
    }
    let Some(usage) = response.usage.as_mut() else {
        return;
    };
    let Some(total) = extract_context_total(value) else {
        return;
    };
    usage.total_tokens = total;
}

/// Convert one decoded Responses frame into stream items: known events pass through,
/// unknown output-item notices ride alongside, and skipped frames vanish with a debug log.
fn decode_responses_items(data: &str) -> Vec<Result<ResponsesStreamItem>> {
    match decode_responses_event(data) {
        Ok(decoded) => {
            let mut items = Vec::with_capacity(decoded.len());
            for decoded in decoded {
                match decoded {
                    DecodedResponsesEvent::Event(event) => {
                        items.push(Ok(ResponsesStreamItem::Event(event)));
                    }
                    DecodedResponsesEvent::UnknownOutputItem {
                        item_id,
                        output_index,
                        item,
                    } => {
                        items.push(Ok(ResponsesStreamItem::UnknownOutputItem {
                            item_id,
                            output_index,
                            item,
                        }));
                    }
                    DecodedResponsesEvent::Skip { event_type, why } => {
                        tracing::debug!(
                            event_type = %event_type,
                            why,
                            "skipping tolerant Responses SSE frame"
                        );
                    }
                }
            }
            items
        }
        Err(error) => vec![Err(error)],
    }
}

/// Classify one Responses stream item for `hold_until_first_content`.
/// An unknown output item is real provider content: it is retained and replayed.
fn responses_stream_item_class(item: &ResponsesStreamItem) -> ItemClass {
    match item {
        ResponsesStreamItem::Event(event) => responses_event_class(event),
        ResponsesStreamItem::UnknownOutputItem { .. } => ItemClass::Content,
    }
}

/// Metadata key that carries cost ticks through the typed Response events, which have no field for them.
pub(crate) const COST_USD_TICKS_METADATA_KEY: &str = "xai.cost_usd_ticks";

/// Read `response.usage.context_details.{input_tokens, output_tokens}` from the parsed terminal-event JSON and return their sum.
/// Returns `None` if either field is missing or out of `u32` range.
fn extract_context_total(value: &serde_json::Value) -> Option<u32> {
    let cd = value.pointer("/response/usage/context_details")?;
    let i = u32::try_from(cd.get("input_tokens")?.as_u64()?).ok()?;
    let o = u32::try_from(cd.get("output_tokens")?.as_u64()?).ok()?;
    Some(i.saturating_add(o))
}

/// Splice the raw-JSON hosted-tool entries for `web_search` and `x_search` into a serialized Responses request body's `tools` array.
/// `x_search` has no `rs::Tool` variant, and `web_search`'s typed filters cannot carry `excluded_domains`, so both travel as raw JSON.
/// Neither may also be emitted as a typed `rs::Tool`; the API rejects the duplicate.
/// Replace the serialized `input` array with the wrapper-carried ordered input, which
/// includes any Responses-tagged opaque items in their original wire positions.
fn apply_ordered_input(
    request_body: &mut serde_json::Value,
    ordered_input: Option<serde_json::Value>,
) {
    if let Some(input) = ordered_input
        && let Some(object) = request_body.as_object_mut()
    {
        object.insert("input".to_owned(), input);
    }
}

fn splice_extra_tool_entries(
    request_body: &mut serde_json::Value,
    entries: Vec<serde_json::Value>,
) {
    if entries.is_empty() {
        return;
    }
    if let Some(tools) = request_body.get_mut("tools").and_then(|v| v.as_array_mut()) {
        tools.extend(entries);
    } else {
        if let Some(obj) = request_body.as_object_mut() {
            obj.insert("tools".to_owned(), serde_json::Value::Array(entries));
        }
    }
}

/// Parse `Retry-After` as integer seconds, capped at 120; HTTP-dates yield `None`.
fn extract_retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .map(|s| s.min(120))
}

fn extract_should_retry(headers: &reqwest::header::HeaderMap) -> Option<bool> {
    headers
        .get("x-should-retry")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            if s.eq_ignore_ascii_case("true") {
                Some(true)
            } else if s.eq_ignore_ascii_case("false") {
                Some(false)
            } else {
                None // unknown value, treat as absent
            }
        })
}

fn extract_model_metadata(headers: &reqwest::header::HeaderMap) -> Option<ResponseModelMetadata> {
    let context_window = headers
        .get("x-deepseek-build-context-window")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());

    let max_completion_tokens = headers
        .get("x-deepseek-build-max-completion-tokens")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u32>().ok());

    let models_etag = headers
        .get("x-models-etag")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    if context_window.is_some() || max_completion_tokens.is_some() || models_etag.is_some() {
        Some(ResponseModelMetadata {
            context_window,
            max_completion_tokens,
            models_etag,
        })
    } else {
        None
    }
}

/// Wrapper for streaming chat completion requests that adds `stream` and `stream_options` without modifying the original `ChatCompletionRequest`.
#[derive(Serialize)]
struct StreamingChatRequest<'a> {
    #[serde(flatten)]
    inner: &'a ChatCompletionRequest,
    stream: bool,
    stream_options: StreamOptions,
}

#[derive(Serialize)]
struct StreamOptions {
    include_usage: bool,
}

fn append_response_includes(body: &mut serde_json::Value, extra_includes: &[String]) {
    if extra_includes.is_empty() {
        return;
    }
    let Some(body) = body.as_object_mut() else {
        return;
    };
    let include = body.entry("include").or_insert(serde_json::Value::Null);
    if include.is_null() {
        *include = serde_json::Value::Array(Vec::new());
    }
    let Some(include) = include.as_array_mut() else {
        return;
    };
    for value in extra_includes {
        if !include
            .iter()
            .any(|existing| existing.as_str() == Some(value.as_str()))
        {
            include.push(serde_json::Value::String(value.clone()));
        }
    }
}

/// Resolve `env_http_headers` (`header -> env var`) into `headers` via `getenv`, skipping unset/blank/invalid entries and trimming values.
fn apply_env_http_headers(
    env_http_headers: &IndexMap<String, String>,
    getenv: impl Fn(&str) -> Option<String>,
    headers: &mut HeaderMap,
) {
    for (key, env_var) in env_http_headers {
        let Some(value) = getenv(env_var) else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        let (Ok(name), Ok(header_value)) = (
            HeaderName::try_from(key.as_str()),
            HeaderValue::from_str(value),
        ) else {
            tracing::warn!(
                header = %key,
                env_var = %env_var,
                "skipping env_http_header with an invalid header name or value"
            );
            continue;
        };
        headers.insert(name, header_value);
    }
}

/// Host that gets the minimal header set (see [`restrict_deepseek_headers`]).
const DEEPSEEK_API_HOST: &str = "api.deepseek.com";

/// Headers a request to [`DEEPSEEK_API_HOST`] may carry. `Accept` selects SSE for
/// streaming and `Content-Encoding` describes an optionally compressed body; both are
/// transport-level, not identifying.
const DEEPSEEK_ALLOWED_HEADERS: [HeaderName; 5] = [
    AUTHORIZATION,
    CONTENT_TYPE,
    USER_AGENT,
    ACCEPT,
    CONTENT_ENCODING,
];

/// Extra headers a Messages-backend request to [`DEEPSEEK_API_HOST`] may carry.
/// The Messages API authenticates with `x-api-key` under [`AuthScheme::XApiKey`]
/// and version-gates with `anthropic-version` / `anthropic-beta`; stripping them
/// would make a Messages model on the DeepSeek host unusable.
const DEEPSEEK_MESSAGES_ALLOWED_HEADERS: [&str; 3] =
    ["x-api-key", "anthropic-version", "anthropic-beta"];

/// `deepseek-build/<version>`, the only User-Agent sent to DeepSeek.
fn deepseek_user_agent() -> String {
    format!("{}/{}", xai_grok_brand::NAME, xai_grok_version::VERSION)
}

/// For requests to `api.deepseek.com`, drop every header outside
/// [`DEEPSEEK_ALLOWED_HEADERS`] (client/session/telemetry ids, traceparent, extra and
/// env headers) and pin the User-Agent. Messages requests also keep
/// [`DEEPSEEK_MESSAGES_ALLOWED_HEADERS`], which their protocol requires. Other hosts
/// are left untouched.
fn restrict_deepseek_headers(
    url: &reqwest::Url,
    headers: &mut HeaderMap,
    api_backend: &ApiBackend,
) {
    if !url
        .host_str()
        .is_some_and(|h| h.eq_ignore_ascii_case(DEEPSEEK_API_HOST))
    {
        return;
    }
    let keep_messages_headers = *api_backend == ApiBackend::Messages;
    let names: Vec<HeaderName> = headers.keys().cloned().collect();
    for name in names {
        let allowed = DEEPSEEK_ALLOWED_HEADERS.contains(&name)
            || (keep_messages_headers
                && DEEPSEEK_MESSAGES_ALLOWED_HEADERS.contains(&name.as_str()));
        if !allowed {
            headers.remove(&name);
        }
    }
    if let Ok(v) = HeaderValue::from_str(&deepseek_user_agent()) {
        headers.insert(USER_AGENT, v);
    }
}

/// UTF-8 byte-order mark. `eventsource-stream` 0.2.3 strips a leading BOM with
/// `&string[1..]`, which panics because byte 1 is not a char boundary, so the
/// BOM must be removed before the decoder sees it.
const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// Strip a leading UTF-8 BOM from `stream` before it reaches the SSE decoder.
///
/// Buffers only the first bytes that could still be a BOM prefix, so a BOM split
/// across HTTP chunks (or preceded by empty chunks) is stripped exactly once even
/// though the decoder cannot handle it. Everything after the decision point is
/// forwarded unchanged.
fn strip_utf8_bom<S, B, E>(stream: S) -> impl Stream<Item = std::result::Result<B, E>>
where
    S: Stream<Item = std::result::Result<B, E>>,
    B: AsRef<[u8]> + From<Vec<u8>>,
{
    enum State<S> {
        /// Holding the first bytes until they provably are not a BOM prefix.
        Buffering { stream: Pin<Box<S>>, buf: Vec<u8> },
        /// The BOM decision is made; forward every chunk unchanged.
        Forwarding { stream: Pin<Box<S>> },
    }

    stream::unfold(
        State::Buffering {
            stream: Box::pin(stream),
            buf: Vec::new(),
        },
        |state| async move {
            match state {
                State::Buffering {
                    mut stream,
                    mut buf,
                } => loop {
                    match stream.next().await {
                        Some(Ok(chunk)) => {
                            buf.extend_from_slice(chunk.as_ref());
                            let head = if buf.starts_with(UTF8_BOM) {
                                // Full BOM: drop it and forward whatever follows.
                                Some(buf.split_off(UTF8_BOM.len()))
                            } else if UTF8_BOM.starts_with(&buf) {
                                // A prefix of the BOM (empty included): wait for more.
                                None
                            } else {
                                Some(std::mem::take(&mut buf))
                            };
                            if let Some(head) = head {
                                return Some((Ok(B::from(head)), State::Forwarding { stream }));
                            }
                        }
                        Some(Err(err)) => {
                            return Some((Err(err), State::Forwarding { stream }));
                        }
                        None => {
                            // Truncated stream: forward the buffered tail if any.
                            return if buf.is_empty() {
                                None
                            } else {
                                Some((Ok(B::from(buf)), State::Forwarding { stream }))
                            };
                        }
                    }
                },
                State::Forwarding { mut stream } => stream
                    .next()
                    .await
                    .map(|item| (item, State::Forwarding { stream })),
            }
        },
    )
}

/// HTTP client for sampling. Cheap to clone.
/// Carries an `Arc`-backed `reqwest::Client` and the default headers/request-defaults computed from a [`SamplerConfig`] at construction time.
#[derive(Clone)]
pub struct SamplingClient {
    http: reqwest::Client,
    default_headers: HeaderMap,
    base_url: String,
    defaults: ClientDefaults,
    /// Optional 401-attribution hook.
    /// The shell wires this to emit a structured event at every UNAUTHORIZED arm so 401s can be bucketed by stale-snapshot vs. live-token-rejected.
    /// `None` for sampler-only callers and tests.
    attribution_callback: Option<crate::attribution::SharedAttributionCallback>,
    /// Per-request bearer override. See `SamplerConfig::bearer_resolver`.
    bearer_resolver: Option<crate::config::SharedBearerResolver>,
    /// Per-request header injection (OTel traceparent).
    header_injector: Option<crate::config::SharedHeaderInjector>,
    /// Endpoint URL builder, resolved once from `base_url` and `query_params`.
    endpoint: EndpointTemplate,
    first_use_noted: Arc<AtomicBool>,
}

impl std::fmt::Debug for SamplingClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SamplingClient")
            .field("base_url", &self.base_url)
            .field("defaults", &self.defaults)
            .field(
                "has_attribution_callback",
                &self.attribution_callback.is_some(),
            )
            .field("has_bearer_resolver", &self.bearer_resolver.is_some())
            .finish()
    }
}

#[derive(Clone, Debug, Default)]
struct ClientDefaults {
    model: String,
    max_completion_tokens: Option<u32>,
    temperature: Option<f32>,
    top_p: Option<f32>,
    api_backend: ApiBackend,
    model_routing: crate::model_routing::ModelRoutingPolicy,
    auth_scheme: AuthScheme,
    request_compression: RequestCompression,
    stream_tool_calls: bool,
    reasoning_summary: Option<xai_grok_sampling_types::ReasoningSummary>,
    extra_response_includes: Vec<String>,
    doom_loop_recovery: Option<xai_grok_sampling_types::DoomLoopRecoveryPolicy>,
}

/// Endpoint URL builder, resolved once at client construction so each request only appends its path.
#[derive(Clone, Debug)]
enum EndpointTemplate {
    /// No query params and no query on the base URL (or an unparseable base): append the path to the base verbatim.
    Plain(String),
    /// Query params configured: `{prefix}/{path}{suffix}`.
    /// `suffix` starts with `?` and folds any base-URL params; a configured key wins over the same key in `base_url`.
    /// Pairs are percent-encoded with no duplicates.
    WithQuery { prefix: String, suffix: String },
}

impl EndpointTemplate {
    fn new(base_url: &str, query_params: &IndexMap<String, String>) -> Self {
        let base = base_url.trim_end_matches('/').to_string();
        // The fast path is safe only when there is nothing to fold: no configured params and no query already on the base
        // A base query would otherwise land before the appended path
        if query_params.is_empty() && !base.contains('?') {
            return Self::Plain(base);
        }
        let mut url = match reqwest::Url::parse(&base) {
            Ok(url) => url,
            Err(error) => {
                tracing::warn!(
                    url = %base,
                    %error,
                    "failed to parse base URL for endpoint; sending without folded query"
                );
                return Self::Plain(base);
            }
        };
        let overridden: std::collections::HashSet<&str> =
            query_params.keys().map(String::as_str).collect();
        let kept: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(k, _)| !overridden.contains(k.as_ref()))
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        let prefix = {
            let mut prefix_url = url.clone();
            prefix_url.set_query(None);
            prefix_url.as_str().trim_end_matches('/').to_string()
        };
        {
            let mut pairs = url.query_pairs_mut();
            pairs.clear();
            for (key, value) in &kept {
                pairs.append_pair(key, value);
            }
            for (key, value) in query_params {
                pairs.append_pair(key, value);
            }
        }
        let suffix = url.query().map(|q| format!("?{q}")).unwrap_or_default();
        Self::WithQuery { prefix, suffix }
    }

    fn url_for_path(&self, path: &str) -> String {
        let path = path.trim_start_matches('/');
        match self {
            Self::Plain(base) => format!("{base}/{path}"),
            Self::WithQuery { prefix, suffix } => format!("{prefix}/{path}{suffix}"),
        }
    }
}

// =============================================================================
// User-Agent helpers
// =============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
struct PlatformInfo {
    os: String,
    arch: String,
}

impl PlatformInfo {
    fn current() -> Self {
        let os = match std::env::consts::OS {
            "macos" => "macos",
            "windows" => "windows",
            other => other,
        }
        .to_string();

        let arch = match std::env::consts::ARCH {
            "arm64" => "aarch64",
            "x86_64" => "x86_64",
            other => other,
        }
        .to_string();

        Self { os, arch }
    }
}

fn agent_version() -> String {
    xai_grok_version::VERSION.to_string()
}

/// Render a User-Agent string for the given origin client.
/// Mirrors the shell's `user_agent_string_for` but uses sampler-local constants.
/// The session typically owns the canonical User-Agent rendering for process-wide HTTP clients.
pub fn user_agent_string_for(origin: &OriginClientInfo) -> String {
    let agent_version = agent_version();
    let platform = PlatformInfo::current();

    if origin.product == AGENT_PRODUCT && origin.version.as_deref() == Some(agent_version.as_str())
    {
        return format!(
            "{}/{} ({}; {})",
            AGENT_PRODUCT, agent_version, platform.os, platform.arch
        );
    }

    match origin.version.as_deref() {
        Some(origin_version) => format!(
            "{}/{} {}/{} ({}; {})",
            origin.product,
            origin_version,
            AGENT_PRODUCT,
            agent_version,
            platform.os,
            platform.arch
        ),
        None => format!(
            "{} {}/{} ({}; {})",
            origin.product, AGENT_PRODUCT, agent_version, platform.os, platform.arch
        ),
    }
}

/// A request builder coupled to the credential state it was built with, so a 401 arm cannot classify from anything but the build-time capture.
/// The wire default (`SentCredential::Unknown`, which charges the retry budget) stays the fail-closed one.
/// Only an explicit `sent_bearer: None` (a send the builder provably stamped no credential onto) reaches the uncharged lane via [`auth_rejected`].
struct SentRequest {
    builder: reqwest::RequestBuilder,
    /// Tail fragment of the credential in the built headers (`None` means no credential header).
    sent_bearer: Option<String>,
}

/// The one way a 401 becomes a `SamplingError::Auth` with a wire-derived credential classification: from the fragment its [`SentRequest`] captured.
fn auth_rejected(message: String, sent_bearer: Option<&str>) -> SamplingError {
    SamplingError::Auth {
        message,
        credential: SentCredential::from_sent_fragment(sent_bearer),
    }
}

// =============================================================================
// SamplingClient
// =============================================================================

impl SamplingClient {
    /// Uses an identity-specific client for configured mTLS; otherwise grabs the process-wide shared client.
    /// This does not perform any network I/O.
    pub fn new(config: SamplerConfig) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(ref api_key) = config.api_key {
            match config.auth_scheme {
                AuthScheme::XApiKey => {
                    let header_value = HeaderValue::from_str(api_key).map_err(|_| {
                        tracing::debug!(
                            "Invalid api_key: cannot be converted to a valid HTTP header"
                        );
                        SamplingError::auth_unknown(
                            "Invalid api_key: cannot be converted to a valid HTTP header",
                        )
                    })?;
                    headers.insert(HeaderName::from_static("x-api-key"), header_value);
                }
                AuthScheme::Bearer => {
                    let bearer = format!("Bearer {}", api_key);
                    let header_value = HeaderValue::from_str(&bearer).map_err(|_| {
                        tracing::debug!(
                            "Invalid api_key: cannot be converted to a valid HTTP Authorization header"
                        );
                        SamplingError::auth_unknown(
                            "Invalid api_key: cannot be converted to a valid HTTP Authorization header",
                        )
                    })?;
                    headers.insert(AUTHORIZATION, header_value);
                }
            }
        }

        // The Messages API requires `anthropic-version`. Insert the compiled default
        // before `extra_headers`, so an explicitly configured header wins.
        if config.api_backend == ApiBackend::Messages {
            headers.insert(
                HeaderName::from_static("anthropic-version"),
                HeaderValue::from_static(DEFAULT_ANTHROPIC_VERSION),
            );
        }

        // Apply all extra headers verbatim
        // This is the single injection point for proxy-auth headers and any other URL- or environment-specific headers the session decides to set
        for (key, value) in &config.extra_headers {
            let header_name = HeaderName::try_from(key.as_str())
                .map_err(|_| SamplingError::InvalidConfiguration("Invalid extra header name"))?;
            let header_value = HeaderValue::from_str(value)
                .map_err(|_| SamplingError::InvalidConfiguration("Invalid extra header value"))?;
            headers.insert(header_name, header_value);
        }

        // Resolve here, not into `extra_headers`, so an env-sourced secret stays out of persisted state
        apply_env_http_headers(
            &config.env_http_headers,
            |var| std::env::var(var).ok(),
            &mut headers,
        );

        // Add x-deepseek-build-client-version header for version gating at the proxy.
        if let Some(client_version) = config.client_version.as_ref()
            && let Ok(header_value) = HeaderValue::from_str(client_version)
        {
            headers.insert(
                HeaderName::from_static("x-deepseek-build-client-version"),
                header_value,
            );
        }

        if let Some(deployment_id) = config.deployment_id.as_ref()
            && let Ok(header_value) = HeaderValue::from_str(deployment_id)
        {
            headers.insert(
                HeaderName::from_static("x-deepseek-build-deployment-id"),
                header_value,
            );
        }

        if let Some(user_id) = config.user_id.as_ref()
            && let Ok(header_value) = HeaderValue::from_str(user_id)
        {
            headers.insert(
                HeaderName::from_static("x-deepseek-build-user-id"),
                header_value,
            );
        }

        if let Some(conversation_group_id) = config.conversation_group_id.as_ref()
            && let Ok(header_value) = HeaderValue::from_str(conversation_group_id.as_ref())
        {
            headers.insert(
                HeaderName::from_static("x-deepseek-build-conv-group-id"),
                header_value,
            );
        }

        {
            let client_id = config
                .client_identifier
                .clone()
                .unwrap_or_else(|| DEFAULT_CLIENT_IDENTIFIER.to_string());
            if let Ok(header_value) = HeaderValue::from_str(&client_id) {
                headers.insert(
                    HeaderName::from_static("x-deepseek-build-client-identifier"),
                    header_value,
                );
            }
        }

        // Always set User-Agent: per-session origin if available, else fallback.
        {
            let ua_string = match config.origin_client.as_ref() {
                Some(origin) => user_agent_string_for(origin),
                None => user_agent_string_for(&OriginClientInfo {
                    product: AGENT_PRODUCT.to_string(),
                    version: Some(agent_version()),
                }),
            };
            if let Ok(v) = HeaderValue::from_str(&ua_string) {
                headers.insert(USER_AGENT, v);
            }
        }

        if config.force_http1 {
            tracing::info!("Using HTTP/1.1 for sampling client (force_http1=true)");
        }
        let http = if let Some(cert_dir) = config.mtls_cert_dir.as_deref() {
            crate::shared_http::mtls_client(cert_dir, config.force_http1)?
        } else if config.force_http1 {
            crate::shared_http::client_http1().map_err(SamplingError::Http)?
        } else {
            crate::shared_http::client().map_err(SamplingError::Http)?
        };

        tracing::info!(
            target: crate::sampling_log::TARGET,
            event = "client_new",
            base_url = %config.base_url,
            model = %config.model,
            api_backend = ?config.api_backend,
            auth_scheme = ?config.auth_scheme,
            request_compression = ?config.request_compression,
            // "unset" (not "none"): `ReasoningEffort::None` is a real wire value; logging the absent Option as "none" looked like we were sending it
            reasoning_effort = config.reasoning_effort.map_or("unset", |e| e.into()),
            has_api_key = config.api_key.is_some(),
            has_bearer_resolver = config.bearer_resolver.is_some(),
            has_authorization_header = headers.get(AUTHORIZATION).is_some(),
            has_x_api_key_header = headers.get(HeaderName::from_static("x-api-key")).is_some(),
        );

        let defaults = ClientDefaults {
            model: config.model,
            max_completion_tokens: config.max_completion_tokens,
            temperature: config.temperature,
            top_p: config.top_p,
            api_backend: config.api_backend,
            model_routing: config.model_routing,
            auth_scheme: config.auth_scheme,
            request_compression: config.request_compression,
            stream_tool_calls: config.stream_tool_calls,
            reasoning_summary: config.reasoning_summary,
            extra_response_includes: config.extra_response_includes,
            doom_loop_recovery: config.doom_loop_recovery,
        };

        let endpoint = EndpointTemplate::new(&config.base_url, &config.query_params);

        Ok(Self {
            http,
            default_headers: headers,
            base_url: config.base_url,
            defaults,
            attribution_callback: config.attribution_callback,
            bearer_resolver: config.bearer_resolver,
            header_injector: config.header_injector,
            endpoint,
            first_use_noted: Arc::new(AtomicBool::new(false)),
        })
    }

    pub fn api_backend(&self) -> ApiBackend {
        self.defaults.api_backend.clone()
    }

    /// The configured automatic model-routing policy.
    pub fn model_routing_policy(&self) -> crate::model_routing::ModelRoutingPolicy {
        self.defaults.model_routing
    }

    /// Resolve the model/effort route for `request`.
    ///
    /// Returns `None` when routing is disabled (`Off`) and there is no manual
    /// override, meaning the caller's configured model should stand. The pro model
    /// defaults to the client's configured model so routing never silently changes
    /// the base model id.
    pub fn route_turn(
        &self,
        request: &ConversationRequest,
        manual_override: Option<crate::model_routing::ModelRoute>,
    ) -> Option<crate::model_routing::ModelRoute> {
        let config = crate::model_routing::ModelRoutingConfig {
            policy: self.defaults.model_routing,
            pro_model: self.defaults.model.clone(),
            manual_override,
            ..Default::default()
        };
        crate::model_routing::resolve_route(&config, request)
    }

    /// Give the bearer resolver its pre-send hook before [`Self::post`] reads it.
    /// Awaited separately because `post` is sync (its callers hand the builder straight to `send()`).
    async fn prepare_bearer(&self) {
        if let Some(resolver) = &self.bearer_resolver {
            resolver.prepare_for_send().await;
        }
    }

    /// The credential tail is captured at build time — see [`SentRequest`] for
    /// why a record-time re-read would race the recovery a 401 triggers.
    fn post(&self, url: impl reqwest::IntoUrl) -> SentRequest {
        if !self.first_use_noted.load(Ordering::Relaxed)
            && !self.first_use_noted.swap(true, Ordering::Relaxed)
        {
            crate::prewarm::note_first_sampling_use(&self.base_url);
        }
        let mut headers = self.default_headers.clone();
        if let Some(resolver) = &self.bearer_resolver {
            // Sole auth source: without a live bearer, send no credential rather than a stale seed key.
            headers.remove(AUTHORIZATION);
            headers.remove(HeaderName::from_static("x-api-key"));
            if let Some(fresh) = resolver.current_bearer() {
                match self.defaults.auth_scheme {
                    AuthScheme::XApiKey => {
                        if let Ok(v) = HeaderValue::from_str(&fresh) {
                            headers.insert(HeaderName::from_static("x-api-key"), v);
                        }
                    }
                    AuthScheme::Bearer => {
                        if let Ok(v) = HeaderValue::from_str(&format!("Bearer {fresh}")) {
                            headers.insert(AUTHORIZATION, v);
                        }
                    }
                }
            }
        }
        {
            let auth_prefix = headers
                .get(AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.split(' ').next().unwrap_or_default().to_string());
            let x_api_key_prefix = headers
                .get(HeaderName::from_static("x-api-key"))
                .and_then(|v| v.to_str().ok())
                .map(|_| "present".to_string());
            tracing::info!(
                target: crate::sampling_log::TARGET,
                event = "client_post",
                base_url = %self.base_url,
                model = %self.defaults.model,
                api_backend = ?self.defaults.api_backend,
                auth_scheme = ?self.defaults.auth_scheme,
                has_bearer_resolver = self.bearer_resolver.is_some(),
                has_authorization_header = headers.get(AUTHORIZATION).is_some(),
                has_x_api_key_header = headers.get(HeaderName::from_static("x-api-key")).is_some(),
                auth_header_prefix = auth_prefix.as_deref().unwrap_or("none"),
                x_api_key_prefix = x_api_key_prefix.as_deref().unwrap_or("none"),
            );
        }
        let sent_bearer = Self::sent_fragment_from_headers(&headers, &self.defaults.auth_scheme);
        if let Some(injector) = &self.header_injector {
            injector.inject(&mut headers);
        }
        SentRequest {
            builder: self.http.post(url).headers(headers),
            sent_bearer,
        }
    }

    /// Must run before the span gets its first child, which starts it and freezes its parent.
    fn adopt_traceparent(&self, span: &tracing::Span, traceparent: Option<&str>) {
        if let Some(injector) = &self.header_injector
            && let Some(traceparent) = traceparent
            && !span.is_disabled()
        {
            injector.set_span_parent(span, traceparent);
        }
    }

    /// Tail fragment of the credential in `headers`: `x-api-key` (Messages-API scheme) or `Authorization`.
    /// The fragment length is [`crate::attribution::BEARER_SUFFIX_LEN`].
    fn sent_fragment_from_headers(headers: &HeaderMap, scheme: &AuthScheme) -> Option<String> {
        let raw = match scheme {
            AuthScheme::XApiKey => headers
                .get(HeaderName::from_static("x-api-key"))
                .and_then(|v| v.to_str().ok()),
            AuthScheme::Bearer => headers
                .get(AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.strip_prefix("Bearer ")),
        };
        raw.map(|s| bearer_suffix(s).to_string())
    }

    /// Best-effort *build-time* view of what the next request would carry (resolver-authoritative).
    /// For request-start diagnostics ([`Self::auth_info`]) only.
    /// 401 attribution must use the fragment captured by [`Self::post`], which cannot race a recovery.
    fn current_sent_bearer_suffix(&self) -> Option<String> {
        if self.bearer_resolver.is_some() {
            return self
                .bearer_resolver
                .as_ref()
                .and_then(|r| r.current_bearer())
                .map(|s| bearer_suffix(&s).to_string());
        }
        Self::sent_fragment_from_headers(&self.default_headers, &self.defaults.auth_scheme)
    }

    /// Invoke the optional 401 attribution callback for one logical 401 response.
    /// The emit happens at the lowest layer that saw the status, so higher layers that react to a 401 must not emit a duplicate event.
    /// `sent_suffix` is the fragment [`Self::post`] captured for the rejected request.
    fn record_401_attribution(
        &self,
        consumer: crate::attribution::SamplingConsumer,
        sent_suffix: Option<&str>,
    ) {
        if let Some(cb) = self.attribution_callback.as_ref() {
            cb.record_401(consumer, sent_suffix);
        }
    }

    pub fn auth_info(&self) -> crate::sampling_log::AuthInfo {
        let auth_prefix = self.current_sent_bearer_suffix();
        let auth_type = match (&self.defaults.auth_scheme, &auth_prefix) {
            (AuthScheme::XApiKey, Some(_)) => "x-api-key",
            (AuthScheme::Bearer, Some(_)) => "bearer",
            (_, None) => "none",
        };
        crate::sampling_log::AuthInfo {
            auth_type,
            auth_prefix,
        }
    }

    fn is_sensitive_header(name: &str) -> bool {
        let lower = name.to_lowercase();
        lower.contains("authorization")
            || lower.contains("api-key")
            || lower.contains("apikey")
            || lower.contains("token")
            || lower.contains("secret")
    }

    /// Short lossy body snippet for error logs (never user-facing).
    fn body_preview(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).chars().take(500).collect()
    }

    /// Log all headers from a request at debug level (redacting sensitive values).
    fn log_request_headers(request: &reqwest::Request, endpoint_name: &str) {
        for (name, value) in request.headers().iter() {
            let value_str = if Self::is_sensitive_header(name.as_str()) {
                "[REDACTED]"
            } else {
                value.to_str().unwrap_or("[non-utf8]")
            };
            tracing::debug!(
                header_name = %name,
                header_value = %value_str,
                "Request header ({})",
                endpoint_name
            );
        }
    }

    fn endpoint(&self, path: &str) -> String {
        self.endpoint.url_for_path(path)
    }

    fn apply_defaults(&self, mut request: ChatCompletionRequest) -> Result<ChatCompletionRequest> {
        if request.model.is_none() {
            request.model = Some(self.defaults.model.clone());
        }

        if request.max_tokens.is_none() {
            request.max_tokens = self.defaults.max_completion_tokens;
        }

        if request.temperature.is_none() {
            request.temperature = self.defaults.temperature;
        }

        if request.top_p.is_none() {
            request.top_p = self.defaults.top_p;
        }

        Ok(request)
    }

    /// `sent_bearer` is the fragment [`Self::post`] captured for the request that produced `response` (401 attribution).
    async fn handle_response(
        &self,
        response: reqwest::Response,
        sent_bearer: Option<&str>,
    ) -> Result<ChatCompletionResponse> {
        let status = response.status();
        let model_metadata = extract_model_metadata(response.headers());
        let retry_after_secs = extract_retry_after(response.headers());
        let should_retry = extract_should_retry(response.headers());
        let bytes = response.bytes().await?;

        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                self.record_401_attribution(
                    crate::attribution::SamplingConsumer::ChatCompletions,
                    sent_bearer,
                );
                let server_message = user_facing_api_error_message(status, bytes.as_ref());
                return Err(auth_rejected(
                    format!("Unauthorized (401): {server_message}"),
                    sent_bearer,
                ));
            }
            let message = user_facing_api_error_message(status, bytes.as_ref());
            return Err(SamplingError::Api {
                status,
                message,
                model_metadata,
                retry_after_secs,
                should_retry,
                error_code: parse_error_code(bytes.as_ref()),
            });
        }

        let completion = serde_json::from_slice::<ChatCompletionResponse>(&bytes).map_err(|e| {
            let raw_body = String::from_utf8_lossy(&bytes);
            tracing::error!(
                error = %e,
                raw_body = %raw_body,
                "Failed to deserialize ChatCompletionResponse"
            );
            SamplingError::Serialization(e)
        })?;
        Ok(completion)
    }

    // =========================================================================
    // Chat Completions API
    // =========================================================================

    pub async fn chat_completion(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse> {
        let payload = self.apply_defaults(request)?;
        let x_grok_conv_id = &payload.x_grok_conv_id.clone().unwrap_or_default();
        let x_grok_req_id = &payload.x_grok_req_id.clone().unwrap_or_default();
        let model_id = payload.model.clone().unwrap_or_default();

        let request_region = crate::span_timing::Region::from_span(tracing::info_span!(
            "sampling.nonstream_request",
            model = %model_id,
            status_code = tracing::field::Empty,
            success = tracing::field::Empty,
        ));

        tracing::debug!(
            base_url = %self.base_url,
            model_id = %model_id,
            "Sending chat completion request"
        );

        let grok_headers = GrokRequestHeaders {
            conv_id: x_grok_conv_id,
            req_id: x_grok_req_id,
            model_id: &model_id,
            session_id: payload.x_grok_session_id.as_deref().unwrap_or_default(),
            turn_idx: payload.x_grok_turn_idx.as_deref(),
            transient_retry: payload.x_grok_transient_retry.as_deref(),
            agent_id: payload.x_grok_agent_id.as_deref().unwrap_or_default(),
            deployment_id: payload.x_grok_deployment_id.as_deref(),
            user_id: payload.x_grok_user_id.as_deref(),
        };
        self.prepare_bearer().await;
        let SentRequest {
            builder,
            sent_bearer,
        } = self.post(self.endpoint("chat/completions"));
        let built_request = self
            .build_json_request(grok_headers.apply(builder), &payload)
            .await?;
        let response = self.send(built_request).await?;

        let status = response.status();
        request_region
            .span()
            .record("status_code", status.as_u16() as i64);
        request_region.span().record("success", status.is_success());

        self.handle_response(response, sent_bearer.as_deref()).await
    }

    /// Serialize `payload` onto `builder` the way `RequestBuilder::json` does
    /// (a caller-set `Content-Type` wins), zstd-compressing large bodies when
    /// the shell marked this endpoint as accepting it.
    async fn build_json_request<T: Serialize + ?Sized>(
        &self,
        builder: reqwest::RequestBuilder,
        payload: &T,
    ) -> Result<reqwest::Request> {
        let json = serde_json::to_vec(payload).map_err(|e| {
            tracing::error!("Failed to serialize request body: {}", e);
            SamplingError::Serialization(e)
        })?;
        let mut request = builder.build().map_err(|e| {
            tracing::error!("Failed to build HTTP request: {}", e);
            SamplingError::Http(e)
        })?;
        if !request.headers().contains_key(CONTENT_TYPE) {
            request
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        }
        let body = if should_compress(self.defaults.request_compression, json.len()) {
            match compress_body(&json).await {
                Some(compressed) => {
                    request
                        .headers_mut()
                        .insert(CONTENT_ENCODING, HeaderValue::from_static("zstd"));
                    compressed
                }
                None => json,
            }
        } else {
            json
        };
        *request.body_mut() = Some(reqwest::Body::from(body));
        let url = request.url().clone();
        restrict_deepseek_headers(&url, request.headers_mut(), &self.defaults.api_backend);
        Ok(request)
    }

    async fn send(&self, request: reqwest::Request) -> Result<reqwest::Response> {
        self.http
            .execute(request)
            .await
            .inspect_err(|e| tracing::debug!("HTTP request failed: {}", e))
            .map_err(Into::into)
    }

    async fn execute_stream_request(
        &self,
        built_request: reqwest::Request,
        span_timing: &mut StreamSpanTiming,
    ) -> Result<reqwest::Response> {
        span_timing.record_request_build();
        let response = self.http.execute(built_request).await.map_err(|e| {
            tracing::debug!("HTTP request failed: {}", e);
            span_timing.record_transport_failure(&e.to_string());
            e
        })?;
        span_timing.record_response_headers();
        Ok(response)
    }

    /// Start a streaming chat completion request. Returns a stream of typed chunks.
    pub async fn chat_completion_stream(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<(
        BoxStream<'static, Result<ChatCompletionChunk>>,
        Option<ResponseModelMetadata>,
    )> {
        let region = crate::span_timing::stream_span!(
            "http.chat_completion_stream",
            endpoint = %self.endpoint("chat/completions"),
            model_id = request.model.as_deref().unwrap_or(""),
        );
        self.adopt_traceparent(region.span(), request.traceparent.as_deref());
        if region.span().is_disabled() {
            self.chat_completion_stream_inner(request, region).await
        } else {
            let span = region.span().clone();
            self.chat_completion_stream_inner(request, region)
                .instrument(span)
                .await
        }
    }

    async fn chat_completion_stream_inner(
        &self,
        request: ChatCompletionRequest,
        region: crate::span_timing::Region,
    ) -> Result<(
        BoxStream<'static, Result<ChatCompletionChunk>>,
        Option<ResponseModelMetadata>,
    )> {
        let mut span_timing = StreamSpanTiming::start(region);
        let payload = self.apply_defaults(request)?;
        let x_grok_conv_id = &payload.x_grok_conv_id.clone().unwrap_or_default();
        let x_grok_req_id = &payload.x_grok_req_id.clone().unwrap_or_default();
        let model_id = payload.model.clone().unwrap_or_default();

        // Wrap the request with streaming fields and serialize once.
        let streaming_request = StreamingChatRequest {
            inner: &payload,
            stream: true,
            stream_options: StreamOptions {
                include_usage: true,
            },
        };

        let grok_headers = GrokRequestHeaders {
            conv_id: x_grok_conv_id,
            req_id: x_grok_req_id,
            model_id: &model_id,
            session_id: payload.x_grok_session_id.as_deref().unwrap_or_default(),
            turn_idx: payload.x_grok_turn_idx.as_deref(),
            transient_retry: payload.x_grok_transient_retry.as_deref(),
            agent_id: payload.x_grok_agent_id.as_deref().unwrap_or_default(),
            deployment_id: payload.x_grok_deployment_id.as_deref(),
            user_id: payload.x_grok_user_id.as_deref(),
        };
        self.prepare_bearer().await;
        let SentRequest {
            builder,
            sent_bearer,
        } = self.post(self.endpoint("chat/completions"));
        let http_request = grok_headers
            .apply(builder)
            .header(ACCEPT, HeaderValue::from_static("text/event-stream"));
        let built_request = self
            .build_json_request(http_request, &streaming_request)
            .await?;

        tracing::debug!(
            url = %built_request.url(),
            method = %built_request.method(),
            "Sending chat/completions request"
        );
        Self::log_request_headers(&built_request, "chat/completions");
        let response = self
            .execute_stream_request(built_request, &mut span_timing)
            .await?;

        let status = response.status();
        span_timing
            .span()
            .record(STATUS_CODE, status.as_u16() as i64);
        span_timing.span().record(SUCCESS, status.is_success());
        let model_metadata = extract_model_metadata(response.headers());
        let retry_after_secs = extract_retry_after(response.headers());
        let should_retry = extract_should_retry(response.headers());
        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                span_timing.span().record(ERROR, "unauthorized (401)");
                self.record_401_attribution(
                    crate::attribution::SamplingConsumer::ChatCompletionsStream,
                    sent_bearer.as_deref(),
                );
                let endpoint = self.endpoint("chat/completions");
                let body = response.bytes().await.unwrap_or_default();
                let server_message = user_facing_api_error_message(status, body.as_ref());
                return Err(auth_rejected(
                    format!("Unauthorized (401) from {endpoint}: {server_message}"),
                    sent_bearer.as_deref(),
                ));
            }

            let bytes = response.bytes().await?;
            let message = user_facing_api_error_message(status, bytes.as_ref());
            span_timing.span().record(ERROR, message.as_str());
            tracing::error!(
                status = %status,
                error_message = %message,
                body_preview = %Self::body_preview(bytes.as_ref()),
                model_id = %model_id,
                "chat/completions API error"
            );
            return Err(SamplingError::Api {
                status,
                message,
                model_metadata,
                retry_after_secs,
                should_retry,
                error_code: parse_error_code(bytes.as_ref()),
            });
        }

        // Strip a leading UTF-8 BOM before the SSE decoder sees it; it may arrive
        // split across HTTP chunks (see `strip_utf8_bom`).
        let event_stream = strip_utf8_bom(response.bytes_stream()).eventsource();

        // Map SSE events into ChatCompletionChunk.
        // Uses `scan` so that `[DONE]` and transport errors both terminate the stream (`None`)
        // The first transport error is emitted to the consumer, then subsequent polls return `None`
        let chunks = event_stream
            .scan(false, |had_transport_error, event_res| {
                if *had_transport_error {
                    return std::future::ready(None);
                }
                let item = match event_res {
                    Ok(event) => {
                        let data = &event.data;
                        if data == "[DONE]" {
                            return std::future::ready(None);
                        }

                        tracing::info!(
                            target: crate::sampling_log::TARGET,
                            event = "sse_chunk",
                            backend = "chat_completions",
                            data = %data,
                        );

                        if let Some(stream_error) = try_parse_stream_error(data) {
                            Some(Err(stream_error))
                        } else {
                            Some(
                                serde_json::from_str::<ChatCompletionChunk>(data).map_err(|e| {
                                    tracing::error!(
                                        error = %e,
                                        raw_data = %data,
                                        "Failed to deserialize ChatCompletionChunk from stream"
                                    );
                                    SamplingError::Serialization(e)
                                }),
                            )
                        }
                    }
                    Err(e) => {
                        *had_transport_error = true;
                        Some(Err(SamplingError::EventStreamError(e.to_string())))
                    }
                };
                std::future::ready(item)
            })
            .boxed();

        Ok((
            span_timing.hold_until_first_content(chunks, chat_chunk_class),
            model_metadata,
        ))
    }

    // =========================================================================
    // Responses API
    // =========================================================================

    fn apply_response_defaults(&self, request: &mut CreateResponseWrapper) -> Result<()> {
        if request.inner.model.is_none() {
            request.inner.model = Some(self.defaults.model.clone());
        }

        if request.inner.temperature.is_none() {
            request.inner.temperature = self.defaults.temperature;
        }

        if request.inner.top_p.is_none() {
            request.inner.top_p = self.defaults.top_p;
        }

        if request.inner.max_output_tokens.is_none() {
            request.inner.max_output_tokens = self.defaults.max_completion_tokens;
        }

        // The API defaults `store` to true, which breaks ZDR compliance
        if request.inner.store.is_none() {
            request.inner.store = Some(false);
        }

        if let Some(summary) = self.defaults.reasoning_summary {
            let summary = summary.to_responses_api();
            match request.inner.reasoning.as_mut() {
                Some(reasoning) => reasoning.summary = summary,
                None if summary.is_some() => {
                    request.inner.reasoning = Some(rs::Reasoning {
                        effort: None,
                        summary,
                    });
                }
                None => {}
            }
        }

        // Include encrypted reasoning content if not specified
        let includes = request.inner.include.get_or_insert_with(Vec::new);
        if !includes.contains(&rs::IncludeEnum::ReasoningEncryptedContent) {
            includes.push(rs::IncludeEnum::ReasoningEncryptedContent);
        }

        Ok(())
    }

    /// Create a response using the Responses API (non-streaming).
    pub async fn create_response(
        &self,
        mut request: CreateResponseWrapper,
    ) -> Result<rs::Response> {
        self.apply_response_defaults(&mut request)?;

        let x_grok_conv_id = request.x_grok_conv_id.as_deref().unwrap_or_default();
        let x_grok_req_id = request.x_grok_req_id.as_deref().unwrap_or_default();
        let model_id = request.inner.model.clone().unwrap_or_default();

        let request_region = crate::span_timing::Region::from_span(tracing::info_span!(
            "sampling.nonstream_request",
            model = %model_id,
            status_code = tracing::field::Empty,
            success = tracing::field::Empty,
        ));

        // The trace field is process-local: upstream session code consumes it (and may upload a payload artifact); the sampler never forwards it
        // Drop it before we send
        request.trace.take();

        tracing::debug!("create_response: {:?}", &request);
        tracing::debug!("endpoint: {:?}", self.endpoint("responses"));

        let grok_headers = GrokRequestHeaders {
            conv_id: x_grok_conv_id,
            req_id: x_grok_req_id,
            model_id: &model_id,
            session_id: request.x_grok_session_id.as_deref().unwrap_or_default(),
            turn_idx: request.x_grok_turn_idx.as_deref(),
            transient_retry: request.x_grok_transient_retry.as_deref(),
            agent_id: request.x_grok_agent_id.as_deref().unwrap_or_default(),
            deployment_id: request.x_grok_deployment_id.as_deref(),
            user_id: request.x_grok_user_id.as_deref(),
        };
        let extra_tool_entries = std::mem::take(&mut request.extra_tool_entries);
        let mut request_body = serde_json::to_value(&request.inner).map_err(|e| {
            tracing::error!("Failed to serialize responses request: {}", e);
            SamplingError::Serialization(e)
        })?;
        // Rebuild `input` from the conversation so Responses-tagged opaque items replay in wire order.
        apply_ordered_input(&mut request_body, request.ordered_input.take());
        splice_extra_tool_entries(&mut request_body, extra_tool_entries);
        append_response_includes(&mut request_body, &self.defaults.extra_response_includes);
        // async-openai's ReasoningTextContent struct omits the `type` discriminator that the Responses API requires on input
        // Patch it in after serializing
        xai_grok_sampling_types::patch_reasoning_text_types(&mut request_body);
        self.prepare_bearer().await;
        let SentRequest {
            builder,
            sent_bearer,
        } = self.post(self.endpoint("responses"));
        let built_request = self
            .build_json_request(grok_headers.apply(builder), &request_body)
            .await?;
        let response = self.send(built_request).await?;

        let status = response.status();
        request_region
            .span()
            .record("status_code", status.as_u16() as i64);
        request_region.span().record("success", status.is_success());
        let model_metadata = extract_model_metadata(response.headers());
        let retry_after_secs = extract_retry_after(response.headers());
        let should_retry = extract_should_retry(response.headers());
        let bytes = response.bytes().await?;

        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                self.record_401_attribution(
                    crate::attribution::SamplingConsumer::Responses,
                    sent_bearer.as_deref(),
                );
                let endpoint = self.endpoint("responses");
                let server_message = user_facing_api_error_message(status, bytes.as_ref());
                return Err(auth_rejected(
                    format!("Unauthorized (401) from {endpoint}: {server_message}"),
                    sent_bearer.as_deref(),
                ));
            }

            let message = user_facing_api_error_message(status, bytes.as_ref());
            tracing::warn!(
                status = %status,
                error_message = %message,
                body_preview = %Self::body_preview(bytes.as_ref()),
                model_id = %model_id,
                "responses API error"
            );
            return Err(SamplingError::Api {
                status,
                message,
                model_metadata,
                retry_after_secs,
                should_retry,
                error_code: parse_error_code(bytes.as_ref()),
            });
        }

        let response_obj = serde_json::from_slice::<rs::Response>(&bytes).map_err(|e| {
            let raw_body = String::from_utf8_lossy(&bytes);
            tracing::error!(
                error = %e,
                raw_body = %raw_body,
                "Failed to deserialize rs::Response"
            );
            SamplingError::Serialization(e)
        })?;
        Ok(response_obj)
    }

    /// Create a streaming response using the Responses API.
    ///
    /// Third element is the doom-loop collector, `Some` only when `doom_loop_recovery` is set.
    #[allow(clippy::type_complexity)]
    pub async fn create_response_stream(
        &self,
        request: CreateResponseWrapper,
    ) -> Result<(
        BoxStream<'static, Result<ResponsesStreamItem>>,
        Option<ResponseModelMetadata>,
        Option<crate::doom_loop::DoomLoopSignalCollector>,
    )> {
        let region = crate::span_timing::stream_span!(
            "http.create_response_stream",
            endpoint = %self.endpoint("responses"),
            model_id = request.inner.model.as_deref().unwrap_or(""),
        );
        self.adopt_traceparent(region.span(), request.traceparent.as_deref());
        if region.span().is_disabled() {
            self.create_response_stream_inner(request, region).await
        } else {
            let span = region.span().clone();
            self.create_response_stream_inner(request, region)
                .instrument(span)
                .await
        }
    }

    #[allow(clippy::type_complexity)]
    async fn create_response_stream_inner(
        &self,
        mut request: CreateResponseWrapper,
        region: crate::span_timing::Region,
    ) -> Result<(
        BoxStream<'static, Result<ResponsesStreamItem>>,
        Option<ResponseModelMetadata>,
        Option<crate::doom_loop::DoomLoopSignalCollector>,
    )> {
        let mut span_timing = StreamSpanTiming::start(region);
        self.apply_response_defaults(&mut request)?;

        request.inner.stream = Some(true);

        let x_grok_conv_id = request.x_grok_conv_id.as_deref().unwrap_or_default();
        let x_grok_req_id = request.x_grok_req_id.as_deref().unwrap_or_default();
        let model_id = request.inner.model.clone().unwrap_or_default();

        // Drop process-local trace data (see note in `create_response`).
        request.trace.take();

        tracing::debug!(
            base_url = %self.base_url,
            model_id = model_id.as_str(),
            "Sending responses API stream request"
        );

        let grok_headers = GrokRequestHeaders {
            conv_id: x_grok_conv_id,
            req_id: x_grok_req_id,
            model_id: &model_id,
            session_id: request.x_grok_session_id.as_deref().unwrap_or_default(),
            turn_idx: request.x_grok_turn_idx.as_deref(),
            transient_retry: request.x_grok_transient_retry.as_deref(),
            agent_id: request.x_grok_agent_id.as_deref().unwrap_or_default(),
            deployment_id: request.x_grok_deployment_id.as_deref(),
            user_id: request.x_grok_user_id.as_deref(),
        };
        let extra_tool_entries = std::mem::take(&mut request.extra_tool_entries);
        let mut request_body = serde_json::to_value(&request.inner).map_err(|e| {
            tracing::error!("Failed to serialize responses request: {}", e);
            SamplingError::Serialization(e)
        })?;
        // Inject xAI-specific fields not in async-openai's CreateResponse type.
        if self.defaults.stream_tool_calls
            && let Some(obj) = request_body.as_object_mut()
        {
            obj.insert("stream_tool_calls".to_owned(), serde_json::json!(true));
        }
        // Rebuild `input` from the conversation so Responses-tagged opaque items replay in wire order.
        apply_ordered_input(&mut request_body, request.ordered_input.take());
        splice_extra_tool_entries(&mut request_body, extra_tool_entries);
        append_response_includes(&mut request_body, &self.defaults.extra_response_includes);
        xai_grok_sampling_types::patch_reasoning_text_types(&mut request_body);
        // Fresh per attempt so signals never leak across retries; `None` (check disabled) sends no header and does no peek work per event
        let doom_loop = self
            .defaults
            .doom_loop_recovery
            .map(crate::doom_loop::DoomLoopSignalCollector::new);
        self.prepare_bearer().await;
        let SentRequest {
            builder,
            sent_bearer,
        } = self.post(self.endpoint("responses"));
        let mut http_request = grok_headers
            .apply(builder)
            .header(ACCEPT, HeaderValue::from_static("text/event-stream"));
        if let Some(policy) = self.defaults.doom_loop_recovery {
            http_request = http_request
                .header(DOOM_LOOP_CHECK_HEADER, policy.window_tokens.to_string())
                .header(
                    EXACT_REPETITION_CHECK_HEADER,
                    DEFAULT_EXACT_REPETITION_MIN_TOKENS.to_string(),
                );
        }
        let built_request = self.build_json_request(http_request, &request_body).await?;

        tracing::debug!(
            url = %built_request.url(),
            method = %built_request.method(),
            "Sending responses API stream request"
        );
        Self::log_request_headers(&built_request, "responses");
        let response = self
            .execute_stream_request(built_request, &mut span_timing)
            .await?;

        let status = response.status();
        span_timing
            .span()
            .record(STATUS_CODE, status.as_u16() as i64);
        span_timing.span().record(SUCCESS, status.is_success());
        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                span_timing.span().record(ERROR, "unauthorized (401)");
                self.record_401_attribution(
                    crate::attribution::SamplingConsumer::ResponsesStream,
                    sent_bearer.as_deref(),
                );
                let endpoint = self.endpoint("responses");
                let body = response.bytes().await.unwrap_or_default();
                let server_message = user_facing_api_error_message(status, body.as_ref());
                return Err(auth_rejected(
                    format!("Unauthorized (401) from {endpoint}: {server_message}"),
                    sent_bearer.as_deref(),
                ));
            }
            let model_metadata = extract_model_metadata(response.headers());
            let retry_after_secs = extract_retry_after(response.headers());
            let should_retry = extract_should_retry(response.headers());
            let bytes = response.bytes().await?;
            let message = user_facing_api_error_message(status, bytes.as_ref());
            span_timing.span().record(ERROR, message.as_str());
            tracing::error!(
                status = %status,
                error_message = %message,
                body_preview = %Self::body_preview(bytes.as_ref()),
                model_id = %model_id,
                "responses API error"
            );
            return Err(SamplingError::Api {
                status,
                message,
                model_metadata,
                retry_after_secs,
                should_retry,
                error_code: parse_error_code(bytes.as_ref()),
            });
        }

        let model_metadata = extract_model_metadata(response.headers());

        // Strip a leading UTF-8 BOM before the SSE decoder sees it; it may arrive
        // split across HTTP chunks (see `strip_utf8_bom`).
        let event_stream = strip_utf8_bom(response.bytes_stream()).eventsource();

        let doom_loop_for_stream = doom_loop.clone();

        // The scan item is an `Option<Vec<_>>`: an empty vec skips an absorbed or
        // unknown frame without terminating the stream (`filter_map` + `flat_map`
        // below). An outer `None` still ends the stream.
        let events = event_stream
            .scan(false, move |had_transport_error, event_res| {
                if *had_transport_error {
                    return std::future::ready(None);
                }
                let items: Option<Vec<Result<ResponsesStreamItem>>> = match event_res {
                    Ok(event) => {
                        let data = &event.data;

                        tracing::info!(
                            target: crate::sampling_log::TARGET,
                            event = "sse_chunk",
                            backend = "responses",
                            data = %data,
                        );

                        if data.trim() == "[DONE]" {
                            // Not required outside Chat Completions; skip, never fatal.
                            Some(Vec::new())
                        } else {
                            // Intercept the non-standard doom-loop event before typed deserialization
                            // async-openai's event enum does not know it and would fail to parse it
                            // With the check disabled, `is_check_event` still guards against a server emitting it without opt-in (rollout skew)
                            let swallow = match &doom_loop_for_stream {
                                Some(collector) => collector.absorb(&event.event, data),
                                None => is_check_event(&event.event, data),
                            };
                            if swallow {
                                Some(Vec::new())
                            } else if let Some(stream_error) = try_parse_stream_error(data) {
                                Some(vec![Err(stream_error)])
                            } else {
                                Some(decode_responses_items(data))
                            }
                        }
                    }
                    Err(e) => {
                        *had_transport_error = true;
                        Some(vec![Err(SamplingError::EventStreamError(e.to_string()))])
                    }
                };
                std::future::ready(items)
            })
            .flat_map(futures_util::stream::iter)
            .boxed();

        Ok((
            span_timing.hold_until_first_content(events, responses_stream_item_class),
            model_metadata,
            doom_loop,
        ))
    }

    // =========================================================================
    // Anthropic Messages API
    // =========================================================================

    fn apply_message_defaults(&self, request: &mut MessagesRequestWrapper) -> Result<()> {
        if request.inner.model.is_empty() {
            request.inner.model = self.defaults.model.clone();
        }

        if request.inner.max_tokens == 0 {
            request.inner.max_tokens = self
                .defaults
                .max_completion_tokens
                .unwrap_or(ANTHROPIC_DEFAULT_MAX_TOKENS);
        }

        // `anthropic-version` 2026-10-21 and later reject the sampling parameters on
        // every model, even when the converter supplied them. The effective header is
        // the compiled default unless `extra_headers` overrode it (HeaderMap lookups are
        // case-insensitive).
        let sampling_params_rejected = self
            .default_headers
            .get("anthropic-version")
            .and_then(|value| value.to_str().ok())
            .and_then(parse_anthropic_version)
            .is_some_and(|version| version >= SAMPLING_PARAMS_REMOVED_ANTHROPIC_VERSION);

        if sampling_params_rejected {
            request.inner.temperature = None;
            request.inner.top_p = None;
            request.inner.top_k = None;
        } else {
            if request.inner.temperature.is_none() {
                request.inner.temperature = self.defaults.temperature;
            }

            if request.inner.top_p.is_none() {
                request.inner.top_p = self.defaults.top_p;
            }
        }

        // Enforce the provider's request invariants before send: a positive max_tokens
        // and, when thinking is enabled, a budget strictly below it.
        request
            .inner
            .validate()
            .map_err(SamplingError::InvalidConfiguration)?;

        Ok(())
    }

    /// Create a message using the Anthropic Messages API (non-streaming).
    pub async fn create_message(
        &self,
        mut request: MessagesRequestWrapper,
    ) -> Result<messages::MessagesResponse> {
        self.apply_message_defaults(&mut request)?;

        let x_grok_conv_id = request.x_grok_conv_id.as_deref().unwrap_or_default();
        let x_grok_req_id = request.x_grok_req_id.as_deref().unwrap_or_default();
        let model_id = request.inner.model.clone();

        let request_region = crate::span_timing::Region::from_span(tracing::info_span!(
            "sampling.nonstream_request",
            model = %model_id,
            status_code = tracing::field::Empty,
            success = tracing::field::Empty,
        ));

        // Drop process-local trace data.
        request.trace.take();

        tracing::debug!("create_message: {:?}", &request.inner);
        tracing::debug!("endpoint: {:?}", self.endpoint("messages"));

        let grok_headers = GrokRequestHeaders {
            conv_id: x_grok_conv_id,
            req_id: x_grok_req_id,
            model_id: &model_id,
            session_id: request.x_grok_session_id.as_deref().unwrap_or_default(),
            turn_idx: request.x_grok_turn_idx.as_deref(),
            transient_retry: request.x_grok_transient_retry.as_deref(),
            agent_id: request.x_grok_agent_id.as_deref().unwrap_or_default(),
            deployment_id: request.x_grok_deployment_id.as_deref(),
            user_id: request.x_grok_user_id.as_deref(),
        };
        self.prepare_bearer().await;
        let SentRequest {
            builder,
            sent_bearer,
        } = self.post(self.endpoint("messages"));
        let built_request = self
            .build_json_request(grok_headers.apply(builder), &request.inner)
            .await?;
        let response = self.send(built_request).await?;

        let status = response.status();
        request_region
            .span()
            .record("status_code", status.as_u16() as i64);
        request_region.span().record("success", status.is_success());
        let model_metadata = extract_model_metadata(response.headers());
        let retry_after_secs = extract_retry_after(response.headers());
        let should_retry = extract_should_retry(response.headers());
        let bytes = response.bytes().await?;

        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                self.record_401_attribution(
                    crate::attribution::SamplingConsumer::Messages,
                    sent_bearer.as_deref(),
                );
                let endpoint = self.endpoint("messages");
                let server_message = user_facing_api_error_message(status, bytes.as_ref());
                return Err(auth_rejected(
                    format!("Unauthorized (401) from {endpoint}: {server_message}"),
                    sent_bearer.as_deref(),
                ));
            }

            let message = user_facing_api_error_message(status, bytes.as_ref());
            tracing::warn!(
                status = %status,
                error_message = %message,
                body_preview = %Self::body_preview(bytes.as_ref()),
                model_id = %model_id,
                "messages API error"
            );
            return Err(SamplingError::Api {
                status,
                message,
                model_metadata,
                retry_after_secs,
                should_retry,
                error_code: parse_error_code(bytes.as_ref()),
            });
        }

        let response_obj =
            serde_json::from_slice::<messages::MessagesResponse>(&bytes).map_err(|e| {
                let raw_body = String::from_utf8_lossy(&bytes);
                tracing::error!(
                    error = %e,
                    raw_body = %raw_body,
                    "Failed to deserialize MessagesResponse"
                );
                SamplingError::Serialization(e)
            })?;
        Ok(response_obj)
    }

    /// Create a streaming message using the Anthropic Messages API.
    pub async fn create_message_stream(
        &self,
        request: MessagesRequestWrapper,
    ) -> Result<(
        BoxStream<'static, Result<messages::MessageStreamEvent>>,
        Option<ResponseModelMetadata>,
    )> {
        let region = crate::span_timing::stream_span!(
            "http.create_message_stream",
            endpoint = %self.endpoint("messages"),
            model_id = request.inner.model.as_str(),
        );
        self.adopt_traceparent(region.span(), request.traceparent.as_deref());
        if region.span().is_disabled() {
            self.create_message_stream_inner(request, region).await
        } else {
            let span = region.span().clone();
            self.create_message_stream_inner(request, region)
                .instrument(span)
                .await
        }
    }

    async fn create_message_stream_inner(
        &self,
        mut request: MessagesRequestWrapper,
        region: crate::span_timing::Region,
    ) -> Result<(
        BoxStream<'static, Result<messages::MessageStreamEvent>>,
        Option<ResponseModelMetadata>,
    )> {
        let mut span_timing = StreamSpanTiming::start(region);
        self.apply_message_defaults(&mut request)?;

        request.inner.stream = Some(true);

        let x_grok_conv_id = request.x_grok_conv_id.as_deref().unwrap_or_default();
        let x_grok_req_id = request.x_grok_req_id.as_deref().unwrap_or_default();
        let model_id = request.inner.model.clone();

        // Drop process-local trace data.
        request.trace.take();

        tracing::debug!(
            base_url = %self.base_url,
            model_id = model_id.as_str(),
            "Sending Messages API stream request"
        );

        let grok_headers = GrokRequestHeaders {
            conv_id: x_grok_conv_id,
            req_id: x_grok_req_id,
            model_id: &model_id,
            session_id: request.x_grok_session_id.as_deref().unwrap_or_default(),
            turn_idx: request.x_grok_turn_idx.as_deref(),
            transient_retry: request.x_grok_transient_retry.as_deref(),
            agent_id: request.x_grok_agent_id.as_deref().unwrap_or_default(),
            deployment_id: request.x_grok_deployment_id.as_deref(),
            user_id: request.x_grok_user_id.as_deref(),
        };
        self.prepare_bearer().await;
        let SentRequest {
            builder,
            sent_bearer,
        } = self.post(self.endpoint("messages"));
        let http_request = grok_headers
            .apply(builder)
            .header(ACCEPT, HeaderValue::from_static("text/event-stream"));
        let built_request = self
            .build_json_request(http_request, &request.inner)
            .await?;

        tracing::debug!(
            url = %built_request.url(),
            method = %built_request.method(),
            "Sending messages API stream request"
        );
        Self::log_request_headers(&built_request, "messages");
        let response = self
            .execute_stream_request(built_request, &mut span_timing)
            .await?;

        let status = response.status();
        span_timing
            .span()
            .record(STATUS_CODE, status.as_u16() as i64);
        span_timing.span().record(SUCCESS, status.is_success());
        if !status.is_success() {
            if status == reqwest::StatusCode::UNAUTHORIZED {
                span_timing.span().record(ERROR, "unauthorized (401)");
                self.record_401_attribution(
                    crate::attribution::SamplingConsumer::MessagesStream,
                    sent_bearer.as_deref(),
                );
                let endpoint = self.endpoint("messages");
                let body = response.bytes().await.unwrap_or_default();
                let server_message = user_facing_api_error_message(status, body.as_ref());
                return Err(auth_rejected(
                    format!("Unauthorized (401) from {endpoint}: {server_message}"),
                    sent_bearer.as_deref(),
                ));
            }
            let model_metadata = extract_model_metadata(response.headers());
            let retry_after_secs = extract_retry_after(response.headers());
            let should_retry = extract_should_retry(response.headers());
            let bytes = response.bytes().await?;
            let message = user_facing_api_error_message(status, bytes.as_ref());
            span_timing.span().record(ERROR, message.as_str());
            tracing::error!(
                status = %status,
                error_message = %message,
                body_preview = %Self::body_preview(bytes.as_ref()),
                model_id = %model_id,
                "messages API error"
            );
            return Err(SamplingError::Api {
                status,
                message,
                model_metadata,
                retry_after_secs,
                should_retry,
                error_code: parse_error_code(bytes.as_ref()),
            });
        }

        let model_metadata = extract_model_metadata(response.headers());

        // Strip a leading UTF-8 BOM before the SSE decoder sees it; it may arrive
        // split across HTTP chunks (see `strip_utf8_bom`).
        let event_stream = strip_utf8_bom(response.bytes_stream()).eventsource();

        // Map SSE events into MessageStreamEvent through the tolerant decoder.
        // Uses `scan` so transport errors terminate the stream after the first error (same pattern as `chat_completion_stream`)
        let events = event_stream
            .scan(false, |had_transport_error, event_res| {
                if *had_transport_error {
                    return std::future::ready(None);
                }
                let item: Option<Option<Result<messages::MessageStreamEvent>>> = match event_res {
                    Ok(event) => {
                        let data = &event.data;

                        tracing::info!(
                            target: crate::sampling_log::TARGET,
                            event = "sse_chunk",
                            backend = "messages",
                            data = %data,
                        );

                        if data.trim() == "[DONE]" {
                            // Not required outside Chat Completions; skip, never fatal.
                            Some(None)
                        } else if let Some(stream_error) = try_parse_stream_error(data) {
                            Some(Some(Err(stream_error)))
                        } else {
                            match decode_message_event(data) {
                                Ok(DecodedMessageEvent::Event(event)) => Some(Some(Ok(event))),
                                Ok(DecodedMessageEvent::Skip { event_type, why }) => {
                                    tracing::debug!(
                                        event_type = %event_type,
                                        why,
                                        "skipping tolerant Messages SSE frame"
                                    );
                                    Some(None)
                                }
                                Err(error) => Some(Some(Err(error))),
                            }
                        }
                    }
                    Err(e) => {
                        *had_transport_error = true;
                        Some(Some(Err(SamplingError::EventStreamError(e.to_string()))))
                    }
                };
                std::future::ready(item)
            })
            .filter_map(std::future::ready)
            .boxed();

        Ok((
            span_timing.hold_until_first_content(events, message_event_class),
            model_metadata,
        ))
    }

    // =========================================================================
    // Unified Conversation API
    // =========================================================================

    fn apply_conversation_defaults(&self, request: &mut ConversationRequest) -> Result<()> {
        if request.model.is_none() {
            request.model = Some(self.defaults.model.clone());
        }

        if request.temperature.is_none() {
            request.temperature = self.defaults.temperature;
        }

        if request.top_p.is_none() {
            request.top_p = self.defaults.top_p;
        }

        if request.max_output_tokens.is_none() {
            request.max_output_tokens = self.defaults.max_completion_tokens;
        }

        Ok(())
    }

    /// Send a conversation request using the Chat Completions API (streaming).
    pub async fn conversation_stream(
        &self,
        mut request: ConversationRequest,
    ) -> Result<(
        BoxStream<'static, Result<ChatCompletionChunk>>,
        Option<ResponseModelMetadata>,
    )> {
        self.apply_conversation_defaults(&mut request)?;

        let trace = request.trace.take();
        let mut chat_request: ChatCompletionRequest = request.into();
        if let Some(trace) = trace {
            chat_request.trace = Some(trace);
        }

        self.chat_completion_stream(chat_request).await
    }

    /// Send a conversation request using the Chat Completions API (non-streaming).
    pub async fn conversation(
        &self,
        mut request: ConversationRequest,
    ) -> Result<ChatCompletionResponse> {
        self.apply_conversation_defaults(&mut request)?;

        let trace = request.trace.take();
        let mut chat_request: ChatCompletionRequest = request.into();
        if let Some(trace) = trace {
            chat_request.trace = Some(trace);
        }

        self.chat_completion(chat_request).await
    }

    /// Send a conversation request using the Responses API (streaming).
    /// The third tuple element is the per-request doom-loop signal collector (see [`Self::create_response_stream`]).
    /// Callers that don't consume the signals can ignore it.
    #[allow(clippy::type_complexity)]
    pub async fn conversation_stream_responses(
        &self,
        mut request: ConversationRequest,
    ) -> Result<(
        BoxStream<'static, Result<ResponsesStreamItem>>,
        Option<ResponseModelMetadata>,
        Option<crate::doom_loop::DoomLoopSignalCollector>,
    )> {
        self.apply_conversation_defaults(&mut request)?;

        let trace = request.trace.take();
        let x_grok_conv_id = request.x_grok_conv_id.clone();
        let x_grok_req_id = request.x_grok_req_id.clone();
        let x_grok_session_id = request.x_grok_session_id.clone();
        let x_grok_turn_idx = request.x_grok_turn_idx.clone();
        let x_grok_transient_retry = request.x_grok_transient_retry.clone();
        let x_grok_agent_id = request.x_grok_agent_id.clone();

        // The hosted tools travel as raw JSON, spliced in after serialization by `splice_extra_tool_entries`, whose doc explains why each one does
        let extra_tools = xai_grok_sampling_types::extra_tool_entries(&request.hosted_tools);
        // The serialized body is rebuilt from this ordered array so opaque items replay in wire order.
        let ordered_input = xai_grok_sampling_types::build_responses_input_json(&request);

        let responses_request: rs::CreateResponse = (&request).into();

        let mut wrapper = CreateResponseWrapper::new(responses_request);
        wrapper.ordered_input = Some(serde_json::Value::Array(ordered_input));
        wrapper.x_grok_conv_id = x_grok_conv_id;
        wrapper.x_grok_req_id = x_grok_req_id;
        wrapper.x_grok_session_id = x_grok_session_id;
        wrapper.x_grok_turn_idx = x_grok_turn_idx;
        wrapper.x_grok_transient_retry = x_grok_transient_retry;
        wrapper.x_grok_agent_id = x_grok_agent_id;
        wrapper.extra_tool_entries = extra_tools;
        wrapper.traceparent = request.traceparent;

        if let Some(trace) = trace {
            wrapper.trace = Some(trace);
        }

        self.create_response_stream(wrapper).await
    }

    /// Send a conversation request using the Responses API (non-streaming).
    pub async fn conversation_responses(
        &self,
        mut request: ConversationRequest,
    ) -> Result<rs::Response> {
        self.apply_conversation_defaults(&mut request)?;

        let trace = request.trace.take();
        let x_grok_conv_id = request.x_grok_conv_id.clone();
        let x_grok_req_id = request.x_grok_req_id.clone();
        let x_grok_session_id = request.x_grok_session_id.clone();
        let x_grok_turn_idx = request.x_grok_turn_idx.clone();
        let x_grok_transient_retry = request.x_grok_transient_retry.clone();
        let x_grok_agent_id = request.x_grok_agent_id.clone();

        // The hosted tools travel as raw JSON, spliced in by `create_response` via `splice_extra_tool_entries`, whose doc explains why
        let extra_tools = xai_grok_sampling_types::extra_tool_entries(&request.hosted_tools);
        // The serialized body is rebuilt from this ordered array so opaque items replay in wire order.
        let ordered_input = xai_grok_sampling_types::build_responses_input_json(&request);

        let responses_request: rs::CreateResponse = (&request).into();

        let mut wrapper = CreateResponseWrapper::new(responses_request);
        wrapper.ordered_input = Some(serde_json::Value::Array(ordered_input));
        wrapper.x_grok_conv_id = x_grok_conv_id;
        wrapper.x_grok_req_id = x_grok_req_id;
        wrapper.x_grok_session_id = x_grok_session_id;
        wrapper.x_grok_turn_idx = x_grok_turn_idx;
        wrapper.x_grok_transient_retry = x_grok_transient_retry;
        wrapper.x_grok_agent_id = x_grok_agent_id;
        wrapper.extra_tool_entries = extra_tools;

        if let Some(trace) = trace {
            wrapper.trace = Some(trace);
        }

        self.create_response(wrapper).await
    }

    /// Send a conversation request using the Anthropic Messages API (streaming).
    pub async fn conversation_stream_messages(
        &self,
        mut request: ConversationRequest,
    ) -> Result<(
        BoxStream<'static, Result<messages::MessageStreamEvent>>,
        Option<ResponseModelMetadata>,
    )> {
        self.apply_conversation_defaults(&mut request)?;

        let trace = request.trace.take();
        let x_grok_conv_id = request.x_grok_conv_id.clone();
        let x_grok_req_id = request.x_grok_req_id.clone();
        let x_grok_session_id = request.x_grok_session_id.clone();
        let x_grok_turn_idx = request.x_grok_turn_idx.clone();
        let x_grok_transient_retry = request.x_grok_transient_retry.clone();
        let x_grok_agent_id = request.x_grok_agent_id.clone();

        let messages_request = build_messages_request(&request);

        let mut wrapper = MessagesRequestWrapper::new(messages_request);
        wrapper.x_grok_conv_id = x_grok_conv_id;
        wrapper.x_grok_req_id = x_grok_req_id;
        wrapper.x_grok_session_id = x_grok_session_id;
        wrapper.x_grok_turn_idx = x_grok_turn_idx;
        wrapper.x_grok_transient_retry = x_grok_transient_retry;
        wrapper.x_grok_agent_id = x_grok_agent_id;
        wrapper.traceparent = request.traceparent;

        if let Some(trace) = trace {
            wrapper.trace = Some(trace);
        }

        self.create_message_stream(wrapper).await
    }

    /// Send a conversation request using the Anthropic Messages API (non-streaming).
    pub async fn conversation_messages(
        &self,
        mut request: ConversationRequest,
    ) -> Result<messages::MessagesResponse> {
        self.apply_conversation_defaults(&mut request)?;

        let trace = request.trace.take();
        let x_grok_conv_id = request.x_grok_conv_id.clone();
        let x_grok_req_id = request.x_grok_req_id.clone();
        let x_grok_session_id = request.x_grok_session_id.clone();
        let x_grok_turn_idx = request.x_grok_turn_idx.clone();
        let x_grok_transient_retry = request.x_grok_transient_retry.clone();
        let x_grok_agent_id = request.x_grok_agent_id.clone();

        let messages_request = build_messages_request(&request);

        let mut wrapper = MessagesRequestWrapper::new(messages_request);
        wrapper.x_grok_conv_id = x_grok_conv_id;
        wrapper.x_grok_req_id = x_grok_req_id;
        wrapper.x_grok_session_id = x_grok_session_id;
        wrapper.x_grok_turn_idx = x_grok_turn_idx;
        wrapper.x_grok_transient_retry = x_grok_transient_retry;
        wrapper.x_grok_agent_id = x_grok_agent_id;

        if let Some(trace) = trace {
            wrapper.trace = Some(trace);
        }

        self.create_message(wrapper).await
    }

    /// Backend-aware streaming call that collects the full response.
    /// Honors the request's [`LengthPolicy`](xai_grok_sampling_types::LengthPolicy) like the actor path.
    /// The default still fails a text-only or empty `Length` stop, so side callers never persist a silently truncated result.
    pub async fn conversation_collect(
        &self,
        request: ConversationRequest,
    ) -> Result<ConversationResponse> {
        self.conversation_collect_with_idle_timeout(request, std::time::Duration::from_secs(300))
            .await
    }

    /// [`Self::conversation_collect`] with a caller-chosen idle timeout, for short side calls (autocomplete, memory notes) that must give up fast.
    pub async fn conversation_collect_with_idle_timeout(
        &self,
        request: ConversationRequest,
        idle_timeout: std::time::Duration,
    ) -> Result<ConversationResponse> {
        let request_id = crate::types::RequestId::random();
        let length_policy = request.length_policy;
        let result = match self.api_backend() {
            ApiBackend::ChatCompletions => {
                let (raw, meta) = self.conversation_stream(request).await?;
                let events =
                    crate::stream::stream_chat_completions(raw, meta, request_id, idle_timeout);
                crate::stream::collect_response(events).await
            }
            ApiBackend::Responses => {
                let (raw, meta, doom_loop) = self.conversation_stream_responses(request).await?;
                let events =
                    crate::stream::stream_responses(raw, meta, request_id, idle_timeout, doom_loop);
                crate::stream::collect_response(events).await
            }
            ApiBackend::Messages => {
                let (raw, meta) = self.conversation_stream_messages(request).await?;
                let events = crate::stream::stream_messages(raw, meta, request_id, idle_timeout);
                crate::stream::collect_response(events).await
            }
        };
        let response = result
            .map(|(response, _metrics)| response)
            .map_err(stream_collect_error)?;
        apply_length_policy(length_policy, response)
    }
}

/// Applies the request's [`xai_grok_sampling_types::LengthPolicy`] to a collected response.
/// Fails a `Length` stop the policy rejects, logs the salvage breadcrumb otherwise.
/// The single gate shared by `drive_l2` and the direct-collect path so the two cannot drift.
pub(crate) fn apply_length_policy(
    policy: xai_grok_sampling_types::LengthPolicy,
    response: xai_grok_sampling_types::ConversationResponse,
) -> Result<xai_grok_sampling_types::ConversationResponse> {
    use xai_grok_sampling_types::LengthVerdict;
    match policy.verdict(&response) {
        LengthVerdict::Pass => Ok(response),
        LengthVerdict::Fail => Err(SamplingError::MaxTokensTruncation),
        LengthVerdict::Salvage => {
            // Breadcrumb for "why did the user get half an answer".
            tracing::info!(
                content_len = response.assistant().map_or(0, |a| a.content.len()),
                completion_tokens = response.usage.as_ref().map(|u| u.completion_tokens),
                "salvaging Length-truncated response per LengthPolicy::CompletePartial"
            );
            Ok(response)
        }
        LengthVerdict::SalvageToolCalls => {
            // Breadcrumb for counting turns rescued from max_tokens_truncation.
            tracing::info!(
                tool_calls = response.tool_calls().len(),
                content_len = response.assistant().map_or(0, |a| a.content.len()),
                completion_tokens = response.usage.as_ref().map(|u| u.completion_tokens),
                "completing Length-truncated response with completed tool calls"
            );
            Ok(response)
        }
    }
}

/// Rebuild `Api` from stream-collected info, preserving status, `Retry-After`, and `x-should-retry` (kind is lost on this path).
fn stream_collect_error(info: SamplingErrorInfo) -> SamplingError {
    SamplingError::Api {
        status: info
            .status_code
            .and_then(|c| reqwest::StatusCode::from_u16(c).ok())
            .unwrap_or(reqwest::StatusCode::INTERNAL_SERVER_ERROR),
        message: info.message,
        model_metadata: info.model_metadata,
        retry_after_secs: info.retry_after_secs,
        should_retry: info.should_retry,
        error_code: info.error_code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nth<T>(xs: &[T], i: usize) -> &T {
        let Some(x) = xs.get(i) else {
            panic!("expected item {i}, got {} items", xs.len());
        };
        x
    }
    use indexmap::IndexMap;
    use xai_grok_sampling_types::ApiErrorCode;
    use xai_grok_sampling_types::types::ChatRequestMessage;

    #[test]
    fn opaque_item_replays_in_serialized_request_body() {
        use xai_grok_sampling_types::{
            ApiBackend, ConversationItem, ConversationRequest, build_responses_input_json,
        };

        let raw_item = serde_json::json!({
            "type": "future_output_item",
            "id": "foi_123",
            "payload": { "nested": [1, 2, 3] }
        });
        let request = ConversationRequest {
            items: vec![
                ConversationItem::user("before"),
                ConversationItem::OpaqueOutputItem {
                    backend: ApiBackend::Responses,
                    item: raw_item.clone(),
                },
                ConversationItem::user("after"),
            ],
            model: Some("test-model".to_string()),
            ..Default::default()
        };

        let typed: rs::CreateResponse = (&request).into();
        let mut body = serde_json::to_value(&typed).expect("the request serializes");
        apply_ordered_input(
            &mut body,
            Some(serde_json::Value::Array(build_responses_input_json(
                &request,
            ))),
        );
        let input = body
            .get("input")
            .and_then(serde_json::Value::as_array)
            .expect("input is an array");
        assert_eq!(
            input.len(),
            3,
            "two user messages plus the opaque item: {input:?}"
        );
        assert_eq!(
            input.get(1),
            Some(&raw_item),
            "the opaque item replays verbatim at its original position"
        );

        let messages_tagged = ConversationRequest {
            items: vec![
                ConversationItem::user("before"),
                ConversationItem::OpaqueOutputItem {
                    backend: ApiBackend::Messages,
                    item: raw_item,
                },
                ConversationItem::user("after"),
            ],
            model: Some("test-model".to_string()),
            ..Default::default()
        };
        let input = build_responses_input_json(&messages_tagged);
        assert_eq!(
            input.len(),
            2,
            "a Messages-tagged opaque item is omitted from the Responses body"
        );
        assert!(
            input.iter().all(|value| {
                value.get("type").and_then(serde_json::Value::as_str) != Some("future_output_item")
            }),
            "the Messages-tagged payload must not appear: {input:?}"
        );
    }

    #[test]
    fn stream_collect_error_preserves_should_retry() {
        let info = SamplingErrorInfo {
            kind: crate::events::SamplingErrorKind::Api,
            status_code: Some(529),
            message: "Overloaded".into(),
            is_retryable: true,
            retry_after_secs: Some(3),
            should_retry: Some(false),
            error_code: Some(ApiErrorCode::InvalidImage),
            model_metadata: None,
            empty_response_context: None,
            doom_loop_triggers: None,
            doom_loop_aborted_at_chunk: None,
            credential: xai_grok_sampling_types::SentCredential::Unknown,
        };
        // SamplingError is not PartialEq (it carries reqwest/serde errors), so destructure once and compare all fields in a single assert
        let SamplingError::Api {
            status,
            message,
            model_metadata,
            retry_after_secs,
            should_retry,
            error_code,
        } = stream_collect_error(info)
        else {
            panic!("expected Api");
        };
        assert_eq!(
            (
                status.as_u16(),
                message.as_str(),
                model_metadata.is_none(),
                retry_after_secs,
                should_retry,
                error_code,
            ),
            (
                529,
                "Overloaded",
                true,
                Some(3),
                Some(false),
                Some(ApiErrorCode::InvalidImage)
            ),
        );
    }

    fn minimal_config() -> SamplerConfig {
        SamplerConfig {
            api_key: Some("test-key".to_string()),
            base_url: "https://example.test".to_string(),
            model: "test-model".to_string(),
            context_window: 8192,
            ..Default::default()
        }
    }

    /// The Messages API rejects `temperature`, `top_p`, and `top_k` from
    /// `anthropic-version` 2026-10-21 on; the compiled default keeps them.
    #[test]
    fn version_gate_omits_sampling_parameters() {
        use xai_grok_sampling_types::{
            ConversationItem, ConversationRequest, build_messages_request,
        };

        fn client_with_version(version: Option<&str>) -> SamplingClient {
            let mut config = minimal_config();
            config.api_backend = ApiBackend::Messages;
            config.temperature = Some(0.7);
            config.top_p = Some(0.9);
            if let Some(version) = version {
                // Header names are case-insensitive; the override wins over the default.
                config
                    .extra_headers
                    .insert("Anthropic-Version".to_string(), version.to_string());
            }
            SamplingClient::new(config).expect("client constructs")
        }

        fn wrapper() -> MessagesRequestWrapper {
            let request = ConversationRequest::from_items(vec![ConversationItem::user("hi")])
                .with_model("messages-compatible-model");
            MessagesRequestWrapper::new(build_messages_request(&request))
        }

        for version in ["2026-10-21", "2027-01-01"] {
            let client = client_with_version(Some(version));
            let mut request = wrapper();
            client
                .apply_message_defaults(&mut request)
                .expect("defaults apply");
            let body = serde_json::to_value(&request.inner).expect("body serializes");
            assert!(body.get("temperature").is_none(), "{version}: {body}");
            assert!(body.get("top_p").is_none(), "{version}: {body}");
            assert!(body.get("top_k").is_none(), "{version}: {body}");
        }

        // The compiled default (2023-06-01) keeps the sampling parameters.
        let client = client_with_version(None);
        let mut request = wrapper();
        client
            .apply_message_defaults(&mut request)
            .expect("defaults apply");
        let body = serde_json::to_value(&request.inner).expect("body serializes");
        let temperature = body
            .get("temperature")
            .and_then(serde_json::Value::as_f64)
            .expect("temperature present");
        assert!((temperature - 0.7).abs() < 0.001, "temperature: {body}");
        let top_p = body
            .get("top_p")
            .and_then(serde_json::Value::as_f64)
            .expect("top_p present");
        assert!((top_p - 0.9).abs() < 0.001, "top_p: {body}");
    }

    /// The serialized StreamingChatRequest flattens all ChatCompletionRequest fields at top level.
    /// The wrapper adds `stream: true` and `stream_options.include_usage: true`.
    #[test]
    fn streaming_chat_request_serializes_correctly() {
        let request = ChatCompletionRequest {
            model: Some("test-model".into()),
            messages: vec![ChatRequestMessage::user("hello")],
            temperature: Some(0.7),
            max_tokens: None,
            top_p: None,
            frequency_penalty: None,
            presence_penalty: None,
            user: None,
            tools: None,
            tool_choice: None,
            search_parameters: None,
            response_format: None,
            reasoning_effort: None,
            thinking: None,
            x_grok_conv_id: None,
            x_grok_req_id: None,
            x_grok_session_id: None,
            x_grok_turn_idx: None,
            x_grok_transient_retry: None,
            x_grok_agent_id: None,
            x_grok_deployment_id: None,
            x_grok_user_id: None,
            trace: None,
            traceparent: None,
        };

        let wrapper = StreamingChatRequest {
            inner: &request,
            stream: true,
            stream_options: StreamOptions {
                include_usage: true,
            },
        };

        let json: serde_json::Value = serde_json::to_value(&wrapper).unwrap();
        let obj = json.as_object().unwrap();

        assert_eq!(obj.get("stream").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(
            obj.get("stream_options")
                .and_then(|v| v.get("include_usage"))
                .and_then(|v| v.as_bool()),
            Some(true)
        );
        assert!(
            !obj.keys().any(|k| k.starts_with("x_grok_")),
            "x_grok_* are header fields and must never serialize into the body: {:?}",
            obj.keys().collect::<Vec<_>>()
        );
        assert!(
            obj.get("traceparent").is_none(),
            "traceparent rides the span, never the body"
        );

        assert!(
            obj.get("inner").is_none(),
            "inner field should be flattened"
        );
        assert_eq!(
            obj.get("model").and_then(|v| v.as_str()),
            Some("test-model")
        );
        assert!(obj.get("messages").is_some());
        let temp = obj.get("temperature").and_then(|v| v.as_f64()).unwrap();
        assert!((temp - 0.7).abs() < 0.001, "temperature should be ~0.7");

        assert!(obj.get("max_tokens").is_none());
        assert!(obj.get("tools").is_none());
    }

    #[test]
    fn extract_retry_after_parses_seconds() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "30".parse().unwrap());
        assert_eq!(extract_retry_after(&headers), Some(30));
    }

    #[test]
    fn extract_retry_after_caps_at_120() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "3600".parse().unwrap());
        assert_eq!(extract_retry_after(&headers), Some(120));
    }

    #[test]
    fn extract_retry_after_zero_is_valid() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "0".parse().unwrap());
        assert_eq!(extract_retry_after(&headers), Some(0));
    }

    #[test]
    fn extract_retry_after_ignores_http_date() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::RETRY_AFTER,
            "Fri, 31 Dec 2025 23:59:59 GMT".parse().unwrap(),
        );
        assert_eq!(extract_retry_after(&headers), None);
    }

    #[test]
    fn extract_retry_after_none_when_missing() {
        let headers = reqwest::header::HeaderMap::new();
        assert_eq!(extract_retry_after(&headers), None);
    }

    #[test]
    fn extract_should_retry_true() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("x-should-retry", "true".parse().unwrap());
        assert_eq!(extract_should_retry(&headers), Some(true));
    }

    #[test]
    fn extract_should_retry_true_case_insensitive() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("x-should-retry", "TRUE".parse().unwrap());
        assert_eq!(extract_should_retry(&headers), Some(true));
    }

    #[test]
    fn extract_should_retry_false() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("x-should-retry", "false".parse().unwrap());
        assert_eq!(extract_should_retry(&headers), Some(false));
    }

    #[test]
    fn extract_should_retry_unknown_value_is_none() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("x-should-retry", "banana".parse().unwrap());
        assert_eq!(extract_should_retry(&headers), None);
    }

    #[test]
    fn extract_should_retry_absent_is_none() {
        let headers = reqwest::header::HeaderMap::new();
        assert_eq!(extract_should_retry(&headers), None);
    }

    #[test]
    fn new_with_minimal_config_succeeds() {
        let client = SamplingClient::new(minimal_config()).expect("client should construct");
        assert_eq!(client.api_backend(), ApiBackend::ChatCompletions);
    }

    #[test]
    fn apply_env_http_headers_resolves_trims_skips_and_overrides() {
        let mut map = IndexMap::new();
        map.insert("x-tenant-token".to_string(), "TENANT".to_string());
        map.insert("x-blank".to_string(), "BLANK".to_string());
        map.insert("x-missing".to_string(), "MISSING".to_string());
        map.insert("x-override".to_string(), "OVERRIDE".to_string());
        map.insert("x invalid".to_string(), "INVALID".to_string());

        let mut headers = HeaderMap::new();
        headers.insert(
            HeaderName::from_static("x-override"),
            HeaderValue::from_static("static"),
        );

        apply_env_http_headers(
            &map,
            |var| match var {
                // Leading space and trailing newline exercise trimming
                "TENANT" => Some(" tenant-secret\n".to_string()),
                "BLANK" => Some("   ".to_string()),
                "OVERRIDE" => Some("from-env".to_string()),
                "INVALID" => Some("value".to_string()),
                _ => None,
            },
            &mut headers,
        );

        assert_eq!(headers.get("x-tenant-token").unwrap(), "tenant-secret");
        assert!(headers.get("x-blank").is_none());
        assert!(headers.get("x-missing").is_none());
        // A resolved env value overrides an existing header of the same name.
        assert_eq!(headers.get("x-override").unwrap(), "from-env");
        // An invalid header name is skipped rather than panicking.
        assert!(headers.get("x invalid").is_none());
    }

    #[test]
    fn endpoint_appends_path_before_a_base_url_query_without_configured_params() {
        let template =
            EndpointTemplate::new("https://gateway.example/v1?api-version=x", &IndexMap::new());
        let url = template.url_for_path("responses");
        assert!(
            url.starts_with("https://gateway.example/v1/responses?"),
            "url: {url}"
        );
        assert!(url.contains("api-version=x"), "url: {url}");
        assert!(!url.contains("x/responses"), "url: {url}");
    }

    // Regression: a past change dropped User-Agent from sampling requests.
    #[test]
    fn sampling_client_always_has_user_agent() {
        let client = SamplingClient::new(minimal_config()).expect("build");
        assert!(client.default_headers.contains_key(USER_AGENT));
    }

    // Regression: a past change dropped HeaderInjector (traceparent) from sampling requests.
    #[test]
    fn header_injector_is_called_in_post() {
        #[derive(Debug)]
        struct TestInjector;
        impl crate::config::HeaderInjector for TestInjector {
            fn inject(&self, headers: &mut HeaderMap) {
                headers.insert(
                    HeaderName::from_static("traceparent"),
                    HeaderValue::from_static("00-test-trace-id-00"),
                );
            }
        }

        let mut config = minimal_config();
        config.header_injector = Some(std::sync::Arc::new(TestInjector));
        let client = SamplingClient::new(config).expect("build");
        let SentRequest { builder, .. } = client.post("http://localhost/test");
        let req = builder.build().expect("build request");
        assert!(
            req.headers().contains_key("traceparent"),
            "HeaderInjector should inject traceparent into post() requests"
        );
    }

    /// Nothing listens on port 1: each send fails right after the hook runs.

    #[test]
    fn user_agent_includes_origin_and_agent_product() {
        let origin = OriginClientInfo {
            product: "my-client".to_string(),
            version: Some("1.2.3".to_string()),
        };
        let ua = user_agent_string_for(&origin);
        assert!(ua.contains("my-client/1.2.3"));
        assert!(ua.contains(AGENT_PRODUCT));
    }

    #[test]
    fn user_agent_omits_origin_version_when_absent() {
        let origin = OriginClientInfo {
            product: "my-client".to_string(),
            version: None,
        };
        let ua = user_agent_string_for(&origin);
        // No slash between product and the deepseek-build agent product.
        assert!(
            ua.starts_with(&format!("my-client {}/", xai_grok_brand::NAME)),
            "{ua}"
        );
    }

    #[test]
    fn user_agent_collapses_when_origin_matches_agent() {
        let agent_version = xai_grok_version::VERSION.to_string();
        let origin = OriginClientInfo {
            product: AGENT_PRODUCT.to_string(),
            version: Some(agent_version.clone()),
        };
        let ua = user_agent_string_for(&origin);
        // Single product/version slot when the origin and agent match.
        assert!(ua.starts_with(&format!("{}/{}", AGENT_PRODUCT, agent_version)));
    }

    /// Counts callbacks for assertions in the tests below.
    #[derive(Default, Debug)]
    struct CountingCallback {
        invocations: std::sync::Mutex<Vec<(crate::attribution::SamplingConsumer, Option<String>)>>,
    }

    #[derive(Debug)]
    struct StaticBearerResolver(&'static str);

    impl crate::config::BearerResolver for StaticBearerResolver {
        fn current_bearer(&self) -> Option<String> {
            Some(self.0.to_string())
        }
    }

    impl crate::attribution::Auth401AttributionCallback for CountingCallback {
        fn record_401(
            &self,
            consumer: crate::attribution::SamplingConsumer,
            sent_bearer: Option<&str>,
        ) {
            self.invocations
                .lock()
                .unwrap()
                .push((consumer, sent_bearer.map(|s| s.to_string())));
        }
    }

    /// `post()` strips the `"Bearer "` scheme prefix off `Authorization` and captures the tail fragment (see `BEARER_SUFFIX_LEN`).
    #[test]
    fn post_captures_bearer_tail_for_openai_compat() {
        let cfg = SamplerConfig {
            api_key: Some("test-bearer-1234567890".to_string()),
            api_backend: ApiBackend::ChatCompletions,
            ..minimal_config()
        };
        let client = SamplingClient::new(cfg).expect("client should build");
        let SentRequest {
            sent_bearer: bearer,
            ..
        } = client.post("https://example.test/v1/chat/completions");
        assert_eq!(bearer.as_deref(), Some("r-1234567890"));
        assert_eq!(
            bearer.as_deref().map(str::len),
            Some(crate::attribution::BEARER_SUFFIX_LEN),
        );
    }

    /// `post()` captures `x-api-key` for Messages-API backends and keeps the value's tail fragment.

    /// `post()` captures `None` when the request carries no auth header.
    #[test]
    fn post_captures_none_when_no_header() {
        let cfg = SamplerConfig {
            api_key: None,
            api_backend: ApiBackend::ChatCompletions,
            ..minimal_config()
        };
        let client = SamplingClient::new(cfg).expect("client should build");
        let SentRequest {
            sent_bearer: bearer,
            ..
        } = client.post("https://example.test/v1/chat/completions");
        assert!(bearer.is_none());
    }

    /// The race this design closes: a 401 triggers a recovery that rotates the resolver.
    /// A record-time re-read would then attribute a bearer the rejected request never carried.
    /// The attributed fragment must be the one captured when the request was built.

    /// Regression: `api_key` seeds `default_headers` with `Authorization: Bearer ...`.
    /// With a `bearer_resolver` also set, `post()` must produce exactly one `Authorization` header on the wire.
    /// `RequestBuilder::header(AUTHORIZATION, ...)` appends rather than replaces, causing two identical headers and a 400 from model-proxy.

    /// The callback receives the `post()`-captured fragment only; the full bearer never crosses the crate boundary.
    #[test]
    fn record_401_attribution_invokes_callback_with_captured_bearer() {
        let cb = std::sync::Arc::new(CountingCallback::default());
        let cb_dyn: crate::attribution::SharedAttributionCallback = cb.clone();
        let cfg = SamplerConfig {
            api_key: Some("the-bearer-1234567890-extra-tail".to_string()),
            api_backend: ApiBackend::ChatCompletions,
            attribution_callback: Some(cb_dyn),
            bearer_resolver: None,
            ..minimal_config()
        };
        let client = SamplingClient::new(cfg).expect("client should build");
        let SentRequest { sent_bearer, .. } =
            client.post("https://example.test/v1/chat/completions");
        client.record_401_attribution(
            crate::attribution::SamplingConsumer::ChatCompletionsStream,
            sent_bearer.as_deref(),
        );
        let calls = cb.invocations.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(
            nth(&calls, 0).0,
            crate::attribution::SamplingConsumer::ChatCompletionsStream
        );
        assert_eq!(nth(&calls, 0).1.as_deref(), Some("0-extra-tail"));
        assert_eq!(
            nth(&calls, 0).1.as_deref().map(str::len),
            Some(crate::attribution::BEARER_SUFFIX_LEN),
        );
    }

    /// Every outbound identity this client can put on the wire must carry the
    /// centralized brand prefix, and the model-provider UA must be the brand
    /// name. Drift here means a rename left stale identifiers on requests to
    /// the provider.
    #[test]
    fn outbound_identity_carries_the_brand_prefix() {
        let header_names = [
            "x-deepseek-build-conv-id",
            "x-deepseek-build-req-id",
            "x-deepseek-build-model-override",
            "x-deepseek-build-session-id",
            "x-deepseek-build-agent-id",
            "x-deepseek-build-turn-idx",
            "x-deepseek-build-transient-retry",
            "x-deepseek-build-deployment-id",
            "x-deepseek-build-user-id",
            "x-deepseek-build-client-version",
            "x-deepseek-build-client-identifier",
            "x-deepseek-build-conv-group-id",
        ];
        for name in header_names {
            assert!(
                name.starts_with(xai_grok_brand::HEADER_PREFIX),
                "header {name} must start with {}",
                xai_grok_brand::HEADER_PREFIX
            );
            assert!(!name.contains("grok"), "stale header name: {name}");
        }
        for name in [
            xai_grok_sampling_types::DOOM_LOOP_CHECK_HEADER,
            xai_grok_sampling_types::EXACT_REPETITION_CHECK_HEADER,
        ] {
            assert!(
                name.starts_with(xai_grok_brand::HEADER_PREFIX),
                "header {name} must start with {}",
                xai_grok_brand::HEADER_PREFIX
            );
        }
        assert_eq!(super::AGENT_PRODUCT, xai_grok_brand::NAME);
        assert_eq!(super::DEFAULT_CLIENT_IDENTIFIER, xai_grok_brand::NAME);
    }
    #[test]
    fn deepseek_requests_carry_only_auth_content_type_and_user_agent() {
        let mut h = HeaderMap::new();
        h.insert(AUTHORIZATION, HeaderValue::from_static("Bearer test-token"));
        h.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        h.insert(USER_AGENT, HeaderValue::from_static("grok-cli/1 (xai)"));
        for n in [
            "x-deepseek-build-client-version",
            "x-deepseek-build-client-identifier",
            "x-deepseek-build-session-id",
            "x-deepseek-build-conv-id",
            "x-deepseek-build-user-id",
            "x-grok-conv-id",
            "x-xai-client",
            "traceparent",
        ] {
            h.insert(HeaderName::from_static(n), HeaderValue::from_static("v"));
        }
        let mut deepseek = h.clone();
        restrict_deepseek_headers(
            &reqwest::Url::parse("https://api.deepseek.com/v1/chat/completions").unwrap(),
            &mut deepseek,
            &ApiBackend::ChatCompletions,
        );
        let mut names: Vec<&str> = deepseek.keys().map(|k| k.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["authorization", "content-type", "user-agent"]);
        assert_eq!(
            deepseek.get(USER_AGENT).unwrap(),
            &format!("deepseek-build/{}", xai_grok_version::VERSION)
        );

        let mut other = h.clone();
        restrict_deepseek_headers(
            &reqwest::Url::parse("http://localhost/v1").unwrap(),
            &mut other,
            &ApiBackend::ChatCompletions,
        );
        assert_eq!(other.len(), h.len());
    }

    /// The Messages protocol authenticates with `x-api-key` and requires
    /// `anthropic-version`; a Messages model served by `api.deepseek.com` must keep
    /// those (and `anthropic-beta`) while still losing the identifying headers.
    #[test]
    fn deepseek_messages_requests_keep_auth_and_version_headers() {
        let mut h = HeaderMap::new();
        for (name, value) in [
            ("x-api-key", "sk-test"),
            ("anthropic-version", "2023-06-01"),
            ("anthropic-beta", "some-beta"),
            ("traceparent", "00-test-00"),
        ] {
            h.insert(
                HeaderName::from_static(name),
                HeaderValue::from_static(value),
            );
        }
        let session_id_header = format!("{}-session-id", xai_grok_brand::HEADER_PREFIX);
        h.insert(
            HeaderName::from_bytes(session_id_header.as_bytes()).expect("valid header name"),
            HeaderValue::from_static("session"),
        );

        let mut messages = h.clone();
        restrict_deepseek_headers(
            &reqwest::Url::parse("https://api.deepseek.com/v1/messages").unwrap(),
            &mut messages,
            &ApiBackend::Messages,
        );
        let mut names: Vec<&str> = messages.keys().map(|k| k.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "anthropic-beta",
                "anthropic-version",
                "user-agent",
                "x-api-key"
            ]
        );

        // The same headers on a Chat Completions request are still dropped.
        let mut chat = h.clone();
        restrict_deepseek_headers(
            &reqwest::Url::parse("https://api.deepseek.com/v1/chat/completions").unwrap(),
            &mut chat,
            &ApiBackend::ChatCompletions,
        );
        assert!(!chat.contains_key("x-api-key"));
        assert!(!chat.contains_key("anthropic-version"));
        assert!(!chat.contains_key("anthropic-beta"));
    }

    /// End to end through request building: a Messages client against the DeepSeek
    /// host keeps its `x-api-key` and default `anthropic-version`, and still drops
    /// the client-identifier headers.
    #[tokio::test]
    async fn deepseek_messages_request_keeps_configured_auth_headers() {
        let mut config = minimal_config();
        config.base_url = "https://api.deepseek.com".to_string();
        config.api_backend = ApiBackend::Messages;
        config.auth_scheme = AuthScheme::XApiKey;
        let session_id_header = format!("{}-session-id", xai_grok_brand::HEADER_PREFIX);
        config
            .extra_headers
            .insert(session_id_header.clone(), "session".to_string());
        config
            .extra_headers
            .insert("traceparent".to_string(), "00-test-00".to_string());
        let client = SamplingClient::new(config).expect("client should build");

        let sent = client.post("https://api.deepseek.com/v1/messages");
        let request = client
            .build_json_request(sent.builder, &serde_json::json!({"model": "test-model"}))
            .await
            .expect("request should build");

        let client_identifier_header =
            format!("{}-client-identifier", xai_grok_brand::HEADER_PREFIX);
        let headers = request.headers();
        assert_eq!(headers.get("x-api-key").unwrap(), "test-key");
        assert_eq!(
            headers.get("anthropic-version").unwrap(),
            DEFAULT_ANTHROPIC_VERSION
        );
        assert!(!headers.contains_key(client_identifier_header.as_str()));
        assert!(!headers.contains_key(session_id_header.as_str()));
        assert!(!headers.contains_key("traceparent"));
    }

    /// Concatenate everything `strip_utf8_bom` forwards for the given chunks.
    async fn stripped_chunks(chunks: Vec<Vec<u8>>) -> Vec<u8> {
        let stream = futures_util::stream::iter(
            chunks
                .into_iter()
                .map(Ok::<_, std::io::Error>)
                .collect::<Vec<_>>(),
        );
        strip_utf8_bom(stream)
            .map(|chunk| chunk.expect("no transport errors in this test"))
            .collect::<Vec<Vec<u8>>>()
            .await
            .concat()
    }

    #[tokio::test]
    async fn bom_split_across_chunks_is_stripped() {
        let mut third = vec![0xBF];
        third.extend_from_slice(b"data: hello\n\n");
        assert_eq!(
            stripped_chunks(vec![vec![0xEF], vec![0xBB], third]).await,
            b"data: hello\n\n"
        );
    }

    #[tokio::test]
    async fn bom_after_empty_chunks_is_stripped() {
        assert_eq!(
            stripped_chunks(vec![
                Vec::new(),
                Vec::new(),
                vec![0xEF, 0xBB, 0xBF],
                b"data: hello\n\n".to_vec(),
            ])
            .await,
            b"data: hello\n\n"
        );
    }

    #[tokio::test]
    async fn bom_whole_and_alone_is_stripped() {
        assert_eq!(
            stripped_chunks(vec![vec![0xEF, 0xBB, 0xBF]]).await,
            Vec::<u8>::new()
        );
    }

    #[tokio::test]
    async fn stream_without_bom_is_forwarded_unchanged() {
        assert_eq!(
            stripped_chunks(vec![b"data: hello\n\n".to_vec(), b"data: bye\n\n".to_vec()]).await,
            b"data: hello\n\ndata: bye\n\n"
        );
        // A byte sequence that starts like the BOM but diverges is not stripped.
        assert_eq!(
            stripped_chunks(vec![vec![0xEF], vec![0x41, 0x42]]).await,
            vec![0xEF, 0x41, 0x42]
        );
        // A partial BOM at EOF is forwarded rather than swallowed.
        assert_eq!(
            stripped_chunks(vec![vec![0xEF, 0xBB]]).await,
            vec![0xEF, 0xBB]
        );
    }

    /// Regression for the panic in `eventsource-stream` 0.2.3: it slices a
    /// leading BOM at byte 1, which is not a char boundary. The BOM must be gone
    /// before the decoder sees it, even when HTTP splits it across chunks.
    #[tokio::test]
    async fn split_bom_does_not_panic_the_sse_decoder() {
        let stream = futures_util::stream::iter(vec![
            Ok::<_, std::io::Error>(vec![0xEF]),
            Ok(vec![0xBB]),
            Ok(vec![0xBF]),
            Ok(b"data: hello\n\n".to_vec()),
        ]);
        let events = strip_utf8_bom(stream)
            .eventsource()
            .collect::<Vec<_>>()
            .await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].as_ref().expect("one event").data, "hello");
    }
}
