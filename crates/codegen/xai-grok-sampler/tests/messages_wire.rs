//! Wire-level tests for the Anthropic Messages backend through `SamplingClient`.
//!
//! Each test mounts a loopback `wiremock` endpoint matching the provider's request
//! shape and serves a raw provider SSE body (bytes as the provider documents them,
//! never serialized from Rust structs). The collected response is asserted from the
//! same path the actor uses: `conversation_stream_messages` -> `stream_messages` ->
//! `collect_response`.

use std::time::Duration;

use serde_json::Value;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use xai_grok_sampler::stream::{collect_response, stream_messages};
use xai_grok_sampler::{ApiBackend, AuthScheme, RequestId, SamplerConfig, SamplingClient};
use xai_grok_sampling_types::{ConversationItem, ConversationRequest, StopReason};

const MODEL: &str = "messages-compatible-model";

/// A raw text-plus-tool-use exchange as the provider streams it.
///
/// `input_tokens` is the uncached portion; the cache read and creation buckets are
/// reported alongside it, so the full prompt is their sum.
const TEXT_AND_TOOL_SSE: &str = r#"event: message_start
data: {"type":"message_start","message":{"id":"msg_test","type":"message","role":"assistant","content":[],"model":"messages-compatible-model","stop_reason":null,"usage":{"input_tokens":100,"output_tokens":0,"cache_creation_input_tokens":200,"cache_read_input_tokens":5000}}}

event: content_block_start
data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello "}}

event: content_block_delta
data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"world"}}

event: content_block_stop
data: {"type":"content_block_stop","index":0}

event: content_block_start
data: {"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"call_abc","name":"read_file","input":{}}}

event: content_block_delta
data: {"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"path\":\"a.txt\"}"}}

event: content_block_stop
data: {"type":"content_block_stop","index":1}

event: message_delta
data: {"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":12,"input_tokens":100,"cache_read_input_tokens":5000,"cache_creation_input_tokens":200}}

event: message_stop
data: {"type":"message_stop"}

"#;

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

async fn collect(client: &SamplingClient, request: ConversationRequest) -> Value {
    let (raw, metadata) = client
        .conversation_stream_messages(request)
        .await
        .expect("stream opens");
    let events = stream_messages(raw, metadata, RequestId::random(), Duration::from_secs(10));
    let (response, _metrics) = collect_response(events).await.expect("stream completes");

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
