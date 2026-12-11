//! Wire-level tests for the OpenAI Responses backend through `SamplingClient`.
//!
//! Each test mounts a loopback `wiremock` endpoint and serves a raw provider SSE
//! body (bytes as the provider documents them, never serialized from Rust structs).
//! The collected response is asserted from the same path the actor uses:
//! `conversation_stream_responses` -> `stream_responses` -> `collect_response`.

use std::time::Duration;

use serde_json::Value;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use xai_grok_sampler::stream::{collect_response, stream_responses};
use xai_grok_sampler::{ApiBackend, AuthScheme, RequestId, SamplerConfig, SamplingClient};
use xai_grok_sampling_types::{ConversationItem, ConversationRequest, StopReason, ToolSpec};

const MODEL: &str = "responses-compatible-model";

/// A raw text-plus-function-call exchange as the provider streams it.
/// `response.completed` is terminal; the Responses API sends no `[DONE]` sentinel.
const TEXT_AND_TOOL_SSE: &str = r#"event: response.created
data: {"type":"response.created","sequence_number":0,"response":{"id":"resp_test","object":"response","created_at":1700000000,"status":"in_progress","model":"responses-compatible-model","output":[]}}

event: response.output_text.delta
data: {"type":"response.output_text.delta","sequence_number":1,"item_id":"msg_test","output_index":0,"content_index":0,"delta":"Hello "}

event: response.output_text.delta
data: {"type":"response.output_text.delta","sequence_number":2,"item_id":"msg_test","output_index":0,"content_index":0,"delta":"world"}

event: response.output_item.added
data: {"type":"response.output_item.added","sequence_number":3,"output_index":1,"item":{"type":"function_call","call_id":"call_abc","name":"read_file","arguments":""}}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","sequence_number":4,"item_id":"fc_test","output_index":1,"delta":"{\"path\":\"a.txt\"}"}

event: response.completed
data: {"type":"response.completed","sequence_number":5,"response":{"id":"resp_test","object":"response","created_at":1700000000,"status":"completed","model":"responses-compatible-model","output":[{"type":"message","id":"msg_test","role":"assistant","status":"completed","content":[{"type":"output_text","text":"Hello world","annotations":[]}]},{"type":"function_call","call_id":"call_abc","name":"read_file","arguments":"{\"path\":\"a.txt\"}"}],"usage":{"input_tokens":100,"input_tokens_details":{"cached_tokens":20},"output_tokens":15,"output_tokens_details":{"reasoning_tokens":5},"total_tokens":115}}}

"#;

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

fn conversation_request() -> ConversationRequest {
    ConversationRequest {
        items: vec![
            ConversationItem::system("You are a helpful assistant."),
            ConversationItem::user("read a.txt"),
        ],
        tools: vec![ToolSpec {
            name: "read_file".into(),
            description: Some("Read a file from disk.".into()),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}},
                "required": ["path"]
            }),
        }],
        ..Default::default()
    }
}

async fn collect(
    client: &SamplingClient,
    request: ConversationRequest,
) -> xai_grok_sampling_types::ConversationResponse {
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

    let response = collect(&client, conversation_request()).await;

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
    let response = collect(&client, conversation_request()).await;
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
