//! Wire-level tests for the Anthropic Messages backend through `SamplingClient`.
//!
//! Each test mounts a loopback `wiremock` endpoint matching the provider's request
//! shape and serves a raw provider SSE body from `tests/fixtures/messages/` (bytes as
//! the provider documents them, never serialized from Rust structs). The collected
//! response is asserted from the same path the actor uses:
//! `conversation_stream_messages` -> `stream_messages` -> `collect_response`.

use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use xai_grok_sampler::stream::{collect_response, stream_messages};
use xai_grok_sampler::{
    ApiBackend, AuthScheme, RequestId, RetryPolicy, SamplerActor, SamplerConfig, SamplingClient,
    SamplingErrorKind, SamplingEvent,
};
use xai_grok_sampling_types::{
    ConversationItem, ConversationRequest, ConversationResponse, StopReason,
};

const MODEL: &str = "messages-compatible-model";

/// A raw text-plus-tool-use exchange as the provider streams it.
/// `input_tokens` is the uncached portion; the cache read and creation buckets are
/// reported alongside it, so the full prompt is their sum.
const TEXT_AND_TOOL_SSE: &str = include_str!("fixtures/messages/text_and_tool.sse");
const THINKING_SIGNATURE_SSE: &str = include_str!("fixtures/messages/thinking_signature.sse");
const PARALLEL_TOOL_USE_SSE: &str = include_str!("fixtures/messages/parallel_tool_use.sse");

/// A non-streaming `MessagesResponse` body from the same fixture corpus shape.
const MESSAGES_CREATE_RESPONSE: &str = r#"{"id":"msg_create","type":"message","role":"assistant","content":[{"type":"text","text":"Hello from create"}],"model":"messages-compatible-model","stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":3,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}"#;

async fn mock_messages_server(body: &'static str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", "test-key"))
        .and(header("anthropic-version", "2023-06-01"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_raw(body, "text/event-stream"),
        )
        .mount(&server)
        .await;
    server
}

fn client(server: &MockServer) -> SamplingClient {
    SamplingClient::new(SamplerConfig {
        api_key: Some("test-key".into()),
        base_url: format!("{}/v1", server.uri()),
        model: MODEL.into(),
        context_window: 200_000,
        api_backend: ApiBackend::Messages,
        auth_scheme: AuthScheme::XApiKey,
        idle_timeout_secs: Some(30),
        ..Default::default()
    })
    .expect("client constructs")
}

fn conversation_request(text: &str) -> ConversationRequest {
    ConversationRequest {
        items: vec![
            ConversationItem::system("You are a helpful assistant."),
            ConversationItem::user(text),
        ],
        ..Default::default()
    }
}

async fn stream_once(
    client: &SamplingClient,
    request: ConversationRequest,
) -> ConversationResponse {
    let (raw, metadata) = client
        .conversation_stream_messages(request)
        .await
        .expect("stream opens");
    let events = stream_messages(raw, metadata, RequestId::random(), Duration::from_secs(10));
    collect_response(events).await.expect("stream completes").0
}

async fn collect(client: &SamplingClient, request: ConversationRequest) -> Value {
    let response = stream_once(client, request).await;

    let calls: Vec<Value> = response
        .tool_calls()
        .iter()
        .map(|call| {
            serde_json::json!({
                "id": call.id.as_ref(),
                "name": call.name,
                "arguments": call.arguments.as_ref(),
            })
        })
        .collect();
    serde_json::json!({
        "text": response.assistant_text(),
        "calls": calls,
        "stop_reason": format!("{:?}", response.stop_reason),
        "usage": response.usage.as_ref().map(|u| serde_json::json!({
            "prompt_tokens": u.prompt_tokens,
            "completion_tokens": u.completion_tokens,
            "cached_prompt_tokens": u.cached_prompt_tokens,
            "cache_creation_prompt_tokens": u.cache_creation_prompt_tokens,
        })),
        "raw_stop_reason": response.raw_stop_reason,
    })
}

#[tokio::test]
async fn messages_backend_streams_text_and_tool_call_end_to_end() {
    let server = mock_messages_server(TEXT_AND_TOOL_SSE).await;
    let client = client(&server);

    let collected = collect(&client, conversation_request("read a.txt")).await;

    assert_eq!(collected["text"], "Hello world");
    assert_eq!(
        collected["stop_reason"],
        format!("{:?}", Some(StopReason::ToolCalls))
    );
    assert_eq!(collected["raw_stop_reason"], "tool_use");

    let calls = collected["calls"].as_array().expect("calls array");
    assert_eq!(calls.len(), 1, "exactly one tool call: {collected}");
    let call = &calls[0];
    assert_eq!(call["id"], "call_abc");
    assert_eq!(call["name"], "read_file");
    let args: Value = serde_json::from_str(
        call["arguments"]
            .as_str()
            .expect("arguments are a raw JSON string"),
    )
    .expect("tool arguments are parseable JSON");
    assert_eq!(args["path"], "a.txt");

    let usage = &collected["usage"];
    assert_eq!(
        usage["prompt_tokens"], 5300,
        "prompt tokens are input + cache read + cache creation: {collected}"
    );
    assert_eq!(usage["cached_prompt_tokens"], 5000);
    assert_eq!(usage["cache_creation_prompt_tokens"], 200);
    assert_eq!(usage["completion_tokens"], 12);
}

#[tokio::test]
async fn messages_request_carries_required_fields() {
    let server = mock_messages_server(TEXT_AND_TOOL_SSE).await;
    let client = client(&server);

    // The request is sent eagerly; the raw stream is dropped unread here.
    let (_raw, _metadata) = client
        .conversation_stream_messages(conversation_request("hello"))
        .await
        .expect("stream opens");

    let requests = server
        .received_requests()
        .await
        .expect("wiremock records requests");
    assert_eq!(requests.len(), 1, "exactly one request");
    let request = &requests[0];

    assert_eq!(request.url.path(), "/v1/messages");

    let body: Value = serde_json::from_slice(&request.body).expect("request body is JSON");
    let max_tokens = body["max_tokens"]
        .as_u64()
        .expect("max_tokens is a positive integer");
    assert!(max_tokens > 0, "max_tokens must be positive: {body}");
    assert_eq!(max_tokens, 8192, "conservative fallback fills max_tokens");

    assert!(
        body.get("system").is_some(),
        "system prompt must be a top-level field: {body}"
    );
    let messages = body["messages"].as_array().expect("messages array");
    assert!(
        !messages.iter().any(|m| m["role"] == "system"),
        "system prompt must not be a system-role message: {body}"
    );

    assert!(
        request.headers.get("x-api-key").is_some(),
        "Messages auth rides x-api-key"
    );
    assert!(
        request.headers.get("authorization").is_none(),
        "Messages requests must not send Authorization"
    );
    assert!(
        !String::from_utf8_lossy(&request.body).contains("test-key"),
        "the credential must never reach the request body"
    );
    assert_eq!(
        request
            .headers
            .get("anthropic-version")
            .and_then(|v| v.to_str().ok()),
        Some("2023-06-01")
    );
}

/// A three-turn tool loop sends one request per turn and replays the paired
/// `tool_use` / `tool_result` blocks; the tool schema is flat and no
/// `reasoning_content` (a DeepSeek Chat-only field) leaks onto the wire.
#[tokio::test]
async fn messages_three_turn_tool_loop_replays_paired_calls() {
    let server = mock_messages_server(TEXT_AND_TOOL_SSE).await;
    let client = client(&server);

    let mut request = conversation_request("read a.txt");
    request.tools = vec![xai_grok_sampling_types::ToolSpec {
        name: "read_file".into(),
        description: Some("Read a file from disk.".into()),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {"path": {"type": "string"}},
            "required": ["path"]
        }),
    }];

    let mut items = request.items.clone();
    for _ in 0..3 {
        let response = stream_once(
            &client,
            ConversationRequest {
                items: items.clone(),
                tools: request.tools.clone(),
                ..Default::default()
            },
        )
        .await;
        items.extend(response.items.clone());
        items.push(ConversationItem::tool_result("call_abc", "file contents"));
    }

    let requests = server.received_requests().await.expect("requests recorded");
    assert_eq!(requests.len(), 3, "one request per turn");

    for (turn, captured) in requests.iter().enumerate() {
        let body: Value = serde_json::from_slice(&captured.body).expect("request body is JSON");
        assert!(
            body.get("system").is_some(),
            "turn {turn}: system prompt must stay top-level: {body}"
        );
        let messages = body["messages"].as_array().expect("messages array");
        assert!(
            !messages.iter().any(|m| m["role"] == "system"),
            "turn {turn}: no system-role message: {body}"
        );

        // Flat tool schema on the wire.
        let tools = body["tools"].as_array().expect("tools array");
        let read_file = tools
            .iter()
            .find(|tool| tool["name"] == "read_file")
            .expect("read_file tool present");
        assert!(
            read_file.get("input_schema").is_some(),
            "turn {turn}: tool schema is flat input_schema: {body}"
        );

        // Every tool_result id pairs with a replayed tool_use id.
        let use_ids: Vec<&str> = messages
            .iter()
            .filter_map(|m| m["content"].as_array())
            .flatten()
            .filter(|block| block["type"] == "tool_use")
            .filter_map(|block| block["id"].as_str())
            .collect();
        let result_ids: Vec<&str> = messages
            .iter()
            .filter_map(|m| m["content"].as_array())
            .flatten()
            .filter(|block| block["type"] == "tool_result")
            .filter_map(|block| block["tool_use_id"].as_str())
            .collect();
        for result_id in &result_ids {
            assert!(
                use_ids.contains(result_id),
                "turn {turn}: tool_result {result_id} has no matching tool_use: {body}"
            );
        }
        if turn > 0 {
            assert!(
                use_ids.contains(&"call_abc") && result_ids.contains(&"call_abc"),
                "turn {turn}: the prior call must be replayed as a paired tool_use/tool_result: {body}"
            );
        }

        assert!(
            !body.to_string().contains("reasoning_content"),
            "turn {turn}: reasoning_content is Chat-Completions-only: {body}"
        );
    }
}

#[tokio::test]
async fn messages_parallel_tool_use_yields_two_calls() {
    let server = mock_messages_server(PARALLEL_TOOL_USE_SSE).await;
    let client = client(&server);

    let response = stream_once(&client, conversation_request("run both")).await;

    let calls = response.tool_calls();
    assert_eq!(
        calls.len(),
        2,
        "N started calls yield N results: {response:?}"
    );
    assert_eq!(calls[0].id.as_ref(), "call_a");
    assert_eq!(calls[0].name, "tool_a");
    assert_eq!(calls[0].arguments.as_ref(), "{\"a\":1}");
    assert_eq!(calls[1].id.as_ref(), "call_b");
    assert_eq!(calls[1].name, "tool_b");
    assert_eq!(calls[1].arguments.as_ref(), "{\"b\":2}");
    assert_eq!(response.stop_reason, Some(StopReason::ToolCalls));
}

/// The thinking signature streams as `signature_delta` and must round-trip into the
/// neutral Reasoning item's `encrypted_content`.
#[tokio::test]
async fn messages_thinking_signature_round_trips() {
    let server = mock_messages_server(THINKING_SIGNATURE_SSE).await;
    let client = client(&server);

    let response = stream_once(&client, conversation_request("think")).await;

    let reasoning: Vec<_> = response.reasoning_items().collect();
    assert_eq!(reasoning.len(), 1, "one reasoning sibling: {response:?}");
    assert_eq!(
        reasoning[0].encrypted_content.as_deref(),
        Some("EqQBCgIYAhIMc2lnbmF0dXJlLWRlbHRh"),
        "the signature_delta value round-trips verbatim"
    );
    assert_eq!(response.assistant_text(), "Final answer");
}

/// Non-streaming create: the request bytes and the parsed provider response are
/// asserted explicitly so BACKEND-06's `create` operation is not left to the
/// streaming paths.
#[tokio::test]
async fn messages_create_request_bytes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .set_body_raw(MESSAGES_CREATE_RESPONSE, "application/json"),
        )
        .mount(&server)
        .await;
    let client = client(&server);

    let response = client
        .conversation_messages(conversation_request("hello"))
        .await
        .expect("create completes");

    let text: Vec<&str> = response
        .content
        .iter()
        .filter_map(|block| match block {
            xai_grok_sampling_types::messages::ContentBlock::Text { text, .. } => {
                Some(text.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(text, vec!["Hello from create"]);
    assert_eq!(response.usage.input_tokens, 10);
    assert_eq!(response.usage.output_tokens, 3);

    let requests = server.received_requests().await.expect("requests recorded");
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.url.path(), "/v1/messages");
    assert!(request.headers.get("x-api-key").is_some());
    assert!(request.headers.get("authorization").is_none());
    assert_eq!(
        request
            .headers
            .get("anthropic-version")
            .and_then(|v| v.to_str().ok()),
        Some("2023-06-01")
    );

    let body: Value = serde_json::from_slice(&request.body).expect("request body is JSON");
    assert!(
        body["max_tokens"].as_u64().is_some_and(|value| value > 0),
        "max_tokens must be positive: {body}"
    );
    assert!(
        body.get("system").is_some(),
        "system prompt must be top-level: {body}"
    );
    assert!(
        !String::from_utf8_lossy(&request.body).contains("test-key"),
        "the credential must never reach the request body"
    );
}

// ---------------------------------------------------------------------------
// Retry classification through the actor
// ---------------------------------------------------------------------------

fn actor_config(server: &MockServer) -> SamplerConfig {
    SamplerConfig {
        api_key: Some("test-key".into()),
        base_url: format!("{}/v1", server.uri()),
        model: MODEL.into(),
        context_window: 200_000,
        api_backend: ApiBackend::Messages,
        auth_scheme: AuthScheme::XApiKey,
        idle_timeout_secs: Some(30),
        max_retries: Some(2),
        rate_limit_retry_threshold: Some(4),
        ..Default::default()
    }
}

async fn drain_until_terminal(
    rx: &mut mpsc::UnboundedReceiver<SamplingEvent>,
    timeout: Duration,
) -> Vec<SamplingEvent> {
    let mut out = Vec::new();
    let start = tokio::time::Instant::now();
    loop {
        let remaining = timeout.saturating_sub(start.elapsed());
        match tokio::time::timeout(remaining, rx.recv()).await {
            Ok(Some(event)) => {
                let terminal = matches!(
                    event,
                    SamplingEvent::Completed { .. } | SamplingEvent::Failed { .. }
                );
                out.push(event);
                if terminal {
                    return out;
                }
            }
            Ok(None) => panic!("channel closed before a terminal event"),
            Err(_) => panic!("timed out after {:?}; got {} events", timeout, out.len()),
        }
    }
}

async fn mount_success(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/event-stream")
                .set_body_raw(TEXT_AND_TOOL_SSE, "text/event-stream"),
        )
        .mount(server)
        .await;
}

async fn mount_error_once(server: &MockServer, status: u16) {
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(
            ResponseTemplate::new(status)
                .insert_header("retry-after", "0")
                .insert_header("content-type", "application/json")
                .set_body_raw(
                    r#"{"type":"error","error":{"type":"rate_limit_error","message":"slow down"}}"#,
                    "application/json",
                ),
        )
        .up_to_n_times(1)
        .mount(server)
        .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_retries_429_then_completes() {
    let server = MockServer::start().await;
    mount_error_once(&server, 429).await;
    mount_success(&server).await;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let handle = SamplerActor::spawn(actor_config(&server), RetryPolicy::default(), event_tx);

    handle.submit(
        RequestId::from("messages-429"),
        conversation_request("hello"),
    );
    let events = drain_until_terminal(&mut event_rx, Duration::from_secs(15)).await;

    assert!(
        events
            .iter()
            .any(|event| matches!(event, SamplingEvent::Retrying { .. })),
        "a 429 must be retried: {events:?}"
    );
    match events.last() {
        Some(SamplingEvent::Completed { response, .. }) => {
            assert_eq!(response.assistant_text(), "Hello world");
        }
        other => panic!("expected Completed after the retry, got {other:?}"),
    }
    let requests = server.received_requests().await.expect("requests recorded");
    assert!(
        requests.len() >= 2,
        "the server must be hit again after the 429"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_retries_5xx_then_completes() {
    let server = MockServer::start().await;
    mount_error_once(&server, 500).await;
    mount_success(&server).await;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let handle = SamplerActor::spawn(actor_config(&server), RetryPolicy::default(), event_tx);

    handle.submit(
        RequestId::from("messages-500"),
        conversation_request("hello"),
    );
    let events = drain_until_terminal(&mut event_rx, Duration::from_secs(15)).await;

    assert!(
        events
            .iter()
            .any(|event| matches!(event, SamplingEvent::Retrying { .. })),
        "a 5xx must be retried: {events:?}"
    );
    assert!(
        matches!(events.last(), Some(SamplingEvent::Completed { .. })),
        "the retried attempt completes: {events:?}"
    );
    let requests = server.received_requests().await.expect("requests recorded");
    assert!(
        requests.len() >= 2,
        "the server must be hit again after the 5xx"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_400_is_not_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(
            ResponseTemplate::new(400)
                .insert_header("content-type", "application/json")
                .set_body_raw(
                    r#"{"type":"error","error":{"type":"invalid_request_error","message":"bad request"}}"#,
                    "application/json",
                ),
        )
        .mount(&server)
        .await;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let handle = SamplerActor::spawn(actor_config(&server), RetryPolicy::default(), event_tx);

    handle.submit(
        RequestId::from("messages-400"),
        conversation_request("hello"),
    );
    let events = drain_until_terminal(&mut event_rx, Duration::from_secs(15)).await;

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, SamplingEvent::Retrying { .. })),
        "a 400 must not be retried: {events:?}"
    );
    match events.last() {
        Some(SamplingEvent::Failed { error, .. }) => {
            assert_eq!(error.kind, SamplingErrorKind::Api);
            assert!(!error.is_retryable, "400 is a request-content failure");
        }
        other => panic!("expected Failed for a 400, got {other:?}"),
    }
    let requests = server.received_requests().await.expect("requests recorded");
    assert_eq!(requests.len(), 1, "exactly one attempt");
}
