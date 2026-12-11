//! Wire-level tests for the OpenAI Responses backend through `SamplingClient`.
//!
//! Each test mounts a loopback `wiremock` endpoint and serves a raw provider SSE
//! body from `tests/fixtures/responses/` (bytes as the provider documents them,
//! never serialized from Rust structs). The collected response is asserted from the
//! same path the actor uses:
//! `conversation_stream_responses` -> `stream_responses` -> `collect_response`.

use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use xai_grok_sampler::stream::{collect_response, stream_responses};
use xai_grok_sampler::{
    ApiBackend, AuthScheme, RequestId, RetryPolicy, SamplerActor, SamplerConfig, SamplingClient,
    SamplingErrorKind, SamplingEvent,
};
use xai_grok_sampling_types::{
    ConversationItem, ConversationRequest, ConversationResponse, StopReason, ToolSpec,
};

const MODEL: &str = "responses-compatible-model";

/// A raw text-plus-function-call exchange as the provider streams it.
/// `response.completed` is terminal; the fixture keeps the `[DONE]` line the mock
/// server emits, proving it is skipped rather than required.
const TEXT_AND_TOOL_SSE: &str = include_str!("fixtures/responses/text_and_tool.sse");
const REASONING_ENCRYPTED_SSE: &str = include_str!("fixtures/responses/reasoning_encrypted.sse");
const PARALLEL_FUNCTION_CALLS_SSE: &str =
    include_str!("fixtures/responses/parallel_function_calls.sse");

/// A non-streaming `Response` body from the same fixture corpus shape.
const RESPONSES_CREATE_RESPONSE: &str = r#"{"id":"resp_create","object":"response","created_at":1700000000,"status":"completed","model":"responses-compatible-model","output":[{"type":"message","id":"msg_create","role":"assistant","status":"completed","content":[{"type":"output_text","text":"Hello from create","annotations":[]}]}],"usage":{"input_tokens":10,"input_tokens_details":{"cached_tokens":2},"output_tokens":3,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":13}}"#;

async fn mock_responses_server(body: &'static str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/responses"))
        .and(header("authorization", "Bearer test-key"))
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
        context_window: 128_000,
        api_backend: ApiBackend::Responses,
        auth_scheme: AuthScheme::Bearer,
        idle_timeout_secs: Some(30),
        ..Default::default()
    })
    .expect("client constructs")
}

fn tool_spec() -> ToolSpec {
    ToolSpec {
        name: "read_file".into(),
        description: Some("Read a file from disk.".into()),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {"path": {"type": "string"}},
            "required": ["path"]
        }),
    }
}

fn conversation_request() -> ConversationRequest {
    ConversationRequest {
        items: vec![
            ConversationItem::system("You are a helpful assistant."),
            ConversationItem::user("read a.txt"),
        ],
        tools: vec![tool_spec()],
        ..Default::default()
    }
}

async fn stream_once(
    client: &SamplingClient,
    request: ConversationRequest,
) -> ConversationResponse {
    let (raw, metadata, doom_loop) = client
        .conversation_stream_responses(request)
        .await
        .expect("stream opens");
    let events = stream_responses(
        raw,
        metadata,
        RequestId::random(),
        Duration::from_secs(10),
        doom_loop,
    );
    collect_response(events).await.expect("stream completes").0
}

#[tokio::test]
async fn responses_backend_streams_text_and_tool_call_end_to_end() {
    let server = mock_responses_server(TEXT_AND_TOOL_SSE).await;
    let client = client(&server);

    let response = stream_once(&client, conversation_request()).await;

    assert_eq!(response.assistant_text(), "Hello world");
    assert_eq!(response.stop_reason, Some(StopReason::ToolCalls));

    let calls = response.tool_calls();
    assert_eq!(calls.len(), 1, "exactly one tool call: {response:?}");
    let call = &calls[0];
    assert_eq!(call.id.as_ref(), "call_abc");
    assert_eq!(call.name, "read_file");
    let args: Value = serde_json::from_str(&call.arguments).expect("parseable JSON arguments");
    assert_eq!(args["path"], "a.txt");

    let usage = response
        .usage
        .as_ref()
        .expect("usage from response.completed");
    assert_eq!(usage.prompt_tokens, 100);
    assert_eq!(usage.cached_prompt_tokens, 20);
    assert_eq!(usage.completion_tokens, 15);
    assert_eq!(usage.reasoning_tokens, 5);
    assert_eq!(usage.total_tokens, 115);
}

#[tokio::test]
async fn responses_request_carries_store_false_and_bearer() {
    let server = mock_responses_server(TEXT_AND_TOOL_SSE).await;
    let client = client(&server);

    // Consume the stream so the terminal usage is collected; the request is recorded
    // eagerly by `create_response_stream_inner`.
    let response = stream_once(&client, conversation_request()).await;
    let usage = response
        .usage
        .as_ref()
        .expect("usage from response.completed");
    assert_eq!(
        (usage.prompt_tokens, usage.completion_tokens),
        (100, 15),
        "usage comes from the response.completed terminal event"
    );

    let requests = server
        .received_requests()
        .await
        .expect("wiremock records requests");
    assert_eq!(requests.len(), 1, "exactly one request");
    let request = &requests[0];

    assert_eq!(request.url.path(), "/v1/responses");
    assert_eq!(
        request
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok()),
        Some("Bearer test-key"),
        "Responses auth rides Authorization: Bearer"
    );
    assert!(
        request.headers.get("x-api-key").is_none(),
        "Responses requests must not send x-api-key"
    );
    assert!(
        !String::from_utf8_lossy(&request.body).contains("test-key"),
        "the credential must never reach the request body"
    );

    let body: Value = serde_json::from_slice(&request.body).expect("request body is JSON");
    assert_eq!(body["store"], false, "store:false is mandatory (ZDR)");
    assert_eq!(body["stream"], true);

    let includes = body["include"].as_array().expect("include array");
    assert!(
        includes
            .iter()
            .any(|v| v.as_str() == Some("reasoning.encrypted_content")),
        "encrypted reasoning must be included: {body}"
    );

    let tools = body["tools"].as_array().expect("flat tools array");
    assert_eq!(tools.len(), 1);
    let tool = &tools[0];
    assert_eq!(tool["type"], "function", "flat function tool shape");
    assert_eq!(tool["name"], "read_file");
    assert!(
        tool.get("function").is_none(),
        "function tools are flat, not nested: {tool}"
    );
    assert_eq!(tool["parameters"]["type"], "object");
    assert_eq!(tool["description"], "Read a file from disk.");
}

/// A three-turn tool loop sends one request per turn, replays `instructions` from the
/// leading System run (never duplicated as an input message), pairs `function_call` /
/// `function_call_output` by `call_id`, and never emits `reasoning_content`.
#[tokio::test]
async fn responses_three_turn_tool_loop_replays_paired_calls() {
    let server = mock_responses_server(TEXT_AND_TOOL_SSE).await;
    let client = client(&server);

    let mut items = conversation_request().items.clone();
    for _ in 0..3 {
        let response = stream_once(
            &client,
            ConversationRequest {
                items: items.clone(),
                tools: vec![tool_spec()],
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
        assert_eq!(
            body["instructions"], "You are a helpful assistant.",
            "turn {turn}: the leading System run rides instructions"
        );
        assert_eq!(body["store"], false);

        let input = body["input"].as_array().expect("input array");
        assert!(
            !input
                .iter()
                .any(|item| item["role"].as_str() == Some("system")),
            "turn {turn}: the folded System item must not be duplicated in input: {body}"
        );

        let call_ids: Vec<&str> = input
            .iter()
            .filter(|item| item["type"] == "function_call")
            .filter_map(|item| item["call_id"].as_str())
            .collect();
        let output_ids: Vec<&str> = input
            .iter()
            .filter(|item| item["type"] == "function_call_output")
            .filter_map(|item| item["call_id"].as_str())
            .collect();
        for output_id in &output_ids {
            assert!(
                call_ids.contains(output_id),
                "turn {turn}: function_call_output {output_id} has no matching function_call: {body}"
            );
        }
        if turn > 0 {
            assert!(
                call_ids.contains(&"call_abc") && output_ids.contains(&"call_abc"),
                "turn {turn}: the prior call must be replayed as a paired call/output: {body}"
            );
        }

        let tools = body["tools"].as_array().expect("flat tools array");
        assert!(
            tools
                .iter()
                .all(|tool| tool.get("function").is_none() && tool["type"] == "function"),
            "turn {turn}: tools stay flat: {body}"
        );
        assert!(
            !body.to_string().contains("reasoning_content"),
            "turn {turn}: reasoning_content is Chat-Completions-only: {body}"
        );
    }
}

#[tokio::test]
async fn responses_parallel_function_calls_yield_two_calls() {
    let server = mock_responses_server(PARALLEL_FUNCTION_CALLS_SSE).await;
    let client = client(&server);

    let response = stream_once(&client, conversation_request()).await;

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

/// Encrypted reasoning streams as a typed output item and must round-trip into the
/// neutral Reasoning item's `encrypted_content`.
#[tokio::test]
async fn responses_encrypted_reasoning_round_trips() {
    let server = mock_responses_server(REASONING_ENCRYPTED_SSE).await;
    let client = client(&server);

    let response = stream_once(&client, conversation_request()).await;

    let reasoning: Vec<_> = response.reasoning_items().collect();
    assert_eq!(reasoning.len(), 1, "one reasoning sibling: {response:?}");
    assert_eq!(
        reasoning[0].encrypted_content.as_deref(),
        Some("encrypted-reasoning-blob"),
        "the encrypted content round-trips verbatim"
    );
    assert_eq!(response.assistant_text(), "Done");
}

/// Non-streaming create: the request bytes and the parsed provider response are
/// asserted explicitly so BACKEND-06's `create` operation is not left to the
/// streaming paths.
#[tokio::test]
async fn responses_create_request_bytes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/responses"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .set_body_raw(RESPONSES_CREATE_RESPONSE, "application/json"),
        )
        .mount(&server)
        .await;
    let client = client(&server);

    let response = client
        .conversation_responses(conversation_request())
        .await
        .expect("create completes");

    let text = xai_grok_sampling_types::response_to_conversation_items(response.clone());
    let assistant_text = text
        .iter()
        .find_map(|item| match item {
            ConversationItem::Assistant(assistant) => Some(assistant.content.as_ref()),
            _ => None,
        })
        .unwrap_or_default();
    assert_eq!(assistant_text, "Hello from create");
    let usage = response.usage.as_ref().expect("usage from the JSON body");
    assert_eq!(usage.input_tokens, 10);
    assert_eq!(usage.output_tokens, 3);
    assert_eq!(usage.input_tokens_details.cached_tokens, 2);

    let requests = server.received_requests().await.expect("requests recorded");
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.url.path(), "/v1/responses");
    assert_eq!(
        request
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok()),
        Some("Bearer test-key")
    );
    assert!(request.headers.get("x-api-key").is_none());
    assert!(
        !String::from_utf8_lossy(&request.body).contains("test-key"),
        "the credential must never reach the request body"
    );

    let body: Value = serde_json::from_slice(&request.body).expect("request body is JSON");
    assert_eq!(body["store"], false);
    let includes = body["include"].as_array().expect("include array");
    assert!(
        includes
            .iter()
            .any(|v| v.as_str() == Some("reasoning.encrypted_content")),
        "encrypted reasoning must be included: {body}"
    );
    assert_eq!(body["instructions"], "You are a helpful assistant.");
    let input = body["input"].as_array().expect("input array");
    assert!(
        !input
            .iter()
            .any(|item| item["role"].as_str() == Some("system")),
        "the folded System item must not be duplicated in input: {body}"
    );
    let tools = body["tools"].as_array().expect("flat tools array");
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["type"], "function");
    assert!(tools[0].get("function").is_none());
}

// ---------------------------------------------------------------------------
// Retry classification through the actor
// ---------------------------------------------------------------------------

fn actor_config(server: &MockServer) -> SamplerConfig {
    SamplerConfig {
        api_key: Some("test-key".into()),
        base_url: format!("{}/v1", server.uri()),
        model: MODEL.into(),
        context_window: 128_000,
        api_backend: ApiBackend::Responses,
        auth_scheme: AuthScheme::Bearer,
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
        .and(path("/v1/responses"))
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
        .and(path("/v1/responses"))
        .respond_with(
            ResponseTemplate::new(status)
                .insert_header("retry-after", "0")
                .insert_header("content-type", "application/json")
                .set_body_raw(
                    r#"{"error":{"code":"rate_limit_exceeded","message":"slow down"}}"#,
                    "application/json",
                ),
        )
        .up_to_n_times(1)
        .mount(server)
        .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn responses_retries_429_then_completes() {
    let server = MockServer::start().await;
    mount_error_once(&server, 429).await;
    mount_success(&server).await;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let handle = SamplerActor::spawn(actor_config(&server), RetryPolicy::default(), event_tx);

    handle.submit(RequestId::from("responses-429"), conversation_request());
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
async fn responses_retries_5xx_then_completes() {
    let server = MockServer::start().await;
    mount_error_once(&server, 503).await;
    mount_success(&server).await;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let handle = SamplerActor::spawn(actor_config(&server), RetryPolicy::default(), event_tx);

    handle.submit(RequestId::from("responses-503"), conversation_request());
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
async fn responses_400_is_not_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/responses"))
        .respond_with(
            ResponseTemplate::new(400)
                .insert_header("content-type", "application/json")
                .set_body_raw(
                    r#"{"error":{"code":"invalid_request_error","message":"bad request"}}"#,
                    "application/json",
                ),
        )
        .mount(&server)
        .await;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let handle = SamplerActor::spawn(actor_config(&server), RetryPolicy::default(), event_tx);

    handle.submit(RequestId::from("responses-400"), conversation_request());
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
