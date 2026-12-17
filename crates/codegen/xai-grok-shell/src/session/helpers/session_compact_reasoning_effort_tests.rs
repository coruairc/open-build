use super::*;
use crate::sampling::{Client, ConversationItem, SamplerConfig};
use axum::Router;
use axum::body::Bytes;
use axum::http::Uri;
use axum::response::IntoResponse;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::post;
use futures_util::stream;
use serde_json::json;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use xai_grok_sampling_types::ReasoningEffort;

const SUMMARY: &str = "<summary>ok</summary>";

fn chat_completions_stream(finish_reason: &str) -> Vec<Event> {
    vec![
        Event::default().data(
            json!({
                "id": "chatcmpl-test", "object": "chat.completion.chunk",
                "created": 1234567890, "model": "test-model",
                "choices": [{
                    "index": 0,
                    "delta": { "role": "assistant", "content": SUMMARY },
                    "finish_reason": finish_reason
                }]
            })
            .to_string(),
        ),
        Event::default().data("[DONE]"),
    ]
}

fn chat_completions_stop_stream() -> Vec<Event> {
    chat_completions_stream("stop")
}

fn chat_completions_max_tokens_stream() -> Vec<Event> {
    chat_completions_stream("length")
}

fn responses_response_response(status: &str) -> serde_json::Value {
    json!({
        "id": "resp_test", "object": "response", "created_at": 1234567890,
        "model": "test-model", "status": status, "output": []
    })
}

fn responses_stream() -> Vec<Event> {
    [
        json!({ "type": "response.created", "sequence_number": 0, "response": responses_response_response("in_progress") }),
        json!({
            "type": "response.output_text.delta", "sequence_number": 1,
            "item_id": "msg_test", "output_index": 0, "content_index": 0, "delta": SUMMARY
        }),
        json!({ "type": "response.completed", "sequence_number": 2, "response": responses_response_response("completed") }),
    ]
    .into_iter()
    .map(|event| Event::default().data(event.to_string()))
    .collect()
}

/// A Responses terminal `incomplete` frame carrying `reason` and the summary text.
fn responses_incomplete_stream(reason: &str) -> Vec<Event> {
    let mut response = responses_response_response("incomplete");
    response["incomplete_details"] = json!({ "reason": reason });
    [
        json!({ "type": "response.created", "sequence_number": 0, "response": responses_response_response("in_progress") }),
        json!({
            "type": "response.output_text.delta", "sequence_number": 1,
            "item_id": "msg_test", "output_index": 0, "content_index": 0, "delta": SUMMARY
        }),
        json!({ "type": "response.incomplete", "sequence_number": 2, "response": response }),
    ]
    .into_iter()
    .map(|event| Event::default().data(event.to_string()))
    .collect()
}

fn messages_stream(stop_reason: &str) -> Vec<Event> {
    [
        json!({
            "type": "message_start",
            "message": {
                "id": "msg_test", "type": "message", "role": "assistant",
                "content": [], "model": "test-model", "stop_reason": null,
                "usage": {
                    "input_tokens": 10, "output_tokens": 0,
                    "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0
                }
            }
        }),
        json!({ "type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""} }),
        json!({ "type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": SUMMARY} }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({
            "type": "message_delta",
            "delta": {"stop_reason": stop_reason},
            "usage": {"output_tokens": 5, "input_tokens": 10}
        }),
        json!({ "type": "message_stop" }),
    ]
    .into_iter()
    .map(|event| Event::default().data(event.to_string()))
    .collect()
}

fn messages_stop_stream() -> Vec<Event> {
    messages_stream("end_turn")
}

fn messages_max_tokens_stream() -> Vec<Event> {
    messages_stream("max_tokens")
}

fn endpoint_for(backend: &ApiBackend) -> &'static str {
    match backend {
        ApiBackend::ChatCompletions => "/v1/chat/completions",
        ApiBackend::Responses => "/v1/responses",
        ApiBackend::Messages => "/v1/messages",
    }
}

/// One compaction run's observable outcome: the result, the request body that reached
/// the mock, and the path it reached.
struct CompactionRun {
    result: Result<CompactOutput, CompactFailure>,
    body: Option<serde_json::Value>,
    path: Option<String>,
}

/// Runs one compaction against a mock server mounted at `backend`'s endpoint.
async fn run_compaction(
    backend: ApiBackend,
    events: Vec<Event>,
    reasoning_effort: Option<ReasoningEffort>,
) -> CompactionRun {
    let expected_path = endpoint_for(&backend);
    let captured = Arc::new(Mutex::new(None::<serde_json::Value>));
    let captured_path = Arc::new(Mutex::new(None::<String>));
    let cap = captured.clone();
    let cap_path = captured_path.clone();
    let app = Router::new().route(
        expected_path,
        post(move |uri: Uri, body: Bytes| {
            let cap = cap.clone();
            let cap_path = cap_path.clone();
            async move {
                *cap.lock().unwrap() = Some(serde_json::from_slice(&body).unwrap());
                *cap_path.lock().unwrap() = Some(uri.path().to_string());
                let stream =
                    stream::iter(events.into_iter().map(Ok::<_, std::convert::Infallible>));
                Sse::new(stream)
                    .keep_alive(KeepAlive::default())
                    .into_response()
            }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await
            .unwrap();
    });

    let config = SamplerConfig {
        api_key: Some("test-api-key".into()),
        base_url: format!("http://{addr}/v1"),
        model: "test-model".into(),
        max_completion_tokens: Some(1000),
        temperature: Some(0.7),
        api_backend: backend.clone(),
        context_window: 256_000,
        reasoning_effort,
        ..Default::default()
    };
    let client = Client::new(config.clone()).unwrap();
    let chat_history = vec![
        ConversationItem::system("You are a helpful assistant."),
        ConversationItem::user("<user_query>\nfix the bug\n</user_query>"),
        ConversationItem::assistant("I fixed it."),
        ConversationItem::user("Summarize the conversation so far."),
    ];
    let result = generate_session_compact(
        chat_history,
        0,
        vec![],
        vec![],
        client,
        acp::SessionId::new("reasoning-effort-test"),
        &config,
        std::time::Duration::from_secs(30),
        0,
        crate::util::config::CompactionToolChoice::Auto,
        &tokio_util::sync::CancellationToken::new(),
    )
    .await;

    let body = captured.lock().unwrap().take();
    let path = captured_path.lock().unwrap().take();
    let _ = shutdown_tx.send(());
    CompactionRun { result, body, path }
}

/// Runs one compaction that must succeed and returns the parsed request body.
async fn compaction_request_body(
    backend: ApiBackend,
    reasoning_effort: Option<ReasoningEffort>,
) -> serde_json::Value {
    let events = match backend {
        ApiBackend::ChatCompletions => chat_completions_stop_stream(),
        ApiBackend::Responses => responses_stream(),
        ApiBackend::Messages => messages_stop_stream(),
    };
    let run = run_compaction(backend.clone(), events, reasoning_effort).await;
    let output = run
        .result
        .unwrap_or_else(|_| panic!("{backend:?} compaction must succeed"));
    assert_eq!(output.content, SUMMARY);
    assert_eq!(
        run.path.as_deref(),
        Some(endpoint_for(&backend)),
        "{backend:?} compaction must reach its backend endpoint",
    );
    run.body
        .expect("compaction request must reach the mock server")
}

fn absent(body: &serde_json::Value, pointer: &str) -> bool {
    body.pointer(pointer).is_none_or(serde_json::Value::is_null)
}

#[tokio::test]
async fn chat_completions_compaction_sends_session_reasoning_effort() {
    let body =
        compaction_request_body(ApiBackend::ChatCompletions, Some(ReasoningEffort::Xhigh)).await;
    assert_eq!(
        body.pointer("/reasoning_effort"),
        Some(&json!("xhigh")),
        "{body:#}"
    );
}

#[tokio::test]
async fn chat_completions_compaction_omits_unset_reasoning_effort() {
    let body = compaction_request_body(ApiBackend::ChatCompletions, None).await;
    assert!(absent(&body, "/reasoning_effort"), "{body:#}");
}

#[tokio::test]
async fn responses_compaction_sends_session_reasoning_effort() {
    let body = compaction_request_body(ApiBackend::Responses, Some(ReasoningEffort::Xhigh)).await;
    assert_eq!(
        body.pointer("/reasoning/effort"),
        Some(&json!("xhigh")),
        "{body:#}"
    );
}

#[tokio::test]
async fn responses_compaction_omits_unset_reasoning_effort() {
    let body = compaction_request_body(ApiBackend::Responses, None).await;
    assert!(absent(&body, "/reasoning/effort"), "{body:#}");
}

#[tokio::test]
async fn messages_compaction_sends_session_reasoning_effort() {
    let body = compaction_request_body(ApiBackend::Messages, Some(ReasoningEffort::Xhigh)).await;
    assert_eq!(
        body.pointer("/output_config/effort"),
        Some(&json!("xhigh")),
        "{body:#}"
    );
    assert_eq!(
        body.pointer("/thinking/type"),
        Some(&json!("adaptive")),
        "{body:#}"
    );
}

#[tokio::test]
async fn messages_compaction_omits_unset_reasoning_effort() {
    let body = compaction_request_body(ApiBackend::Messages, None).await;
    assert!(absent(&body, "/output_config/effort"), "{body:#}");
    assert!(absent(&body, "/thinking"), "{body:#}");
}

/// Each backend dispatches to its own endpoint, returns the streamed summary text, and
/// reports a max-tokens stop as truncated.
#[tokio::test]
async fn compaction_dispatches_per_backend() {
    let cases = [
        (
            ApiBackend::ChatCompletions,
            chat_completions_max_tokens_stream(),
        ),
        (
            ApiBackend::Responses,
            responses_incomplete_stream("max_output_tokens"),
        ),
        (ApiBackend::Messages, messages_max_tokens_stream()),
    ];
    for (backend, events) in cases {
        let run = run_compaction(backend.clone(), events, None).await;
        let output = run
            .result
            .unwrap_or_else(|_| panic!("{backend:?} compaction must succeed"));
        assert_eq!(output.content, SUMMARY, "{backend:?} summary text");
        assert!(
            output.truncated,
            "{backend:?} must report a max-tokens stop as truncated",
        );
        assert_eq!(
            run.path.as_deref(),
            Some(endpoint_for(&backend)),
            "{backend:?} must dispatch to its own endpoint",
        );
        assert!(
            run.body.is_some(),
            "{backend:?} compaction request must reach the mock server",
        );
    }
}

/// A Responses content_filter result is deterministic (not retryable); a max_output_tokens
/// result stays a truncation.
#[tokio::test]
async fn compaction_content_filter_is_not_retryable() {
    let run = run_compaction(
        ApiBackend::Responses,
        responses_incomplete_stream("content_filter"),
        None,
    )
    .await;
    assert!(
        matches!(&run.result, Err(CompactFailure::Deterministic(_))),
        "content_filter must be non-retryable, got {:?}",
        run.result.map(|o| o.stop_reason),
    );

    let run = run_compaction(
        ApiBackend::Responses,
        responses_incomplete_stream("max_output_tokens"),
        None,
    )
    .await;
    let output = run.result.expect("max_output_tokens must complete");
    assert!(output.truncated);
    assert_eq!(output.stop_reason.as_deref(), Some("max_output_tokens"));
}

/// A Messages refusal that streamed text must not become the compacted summary.
/// The same payload is refused again, so it is not a transient empty response.
#[tokio::test]
async fn messages_compaction_refusal_is_not_a_summary() {
    let run = run_compaction(ApiBackend::Messages, messages_stream("refusal"), None).await;
    assert!(
        matches!(&run.result, Err(CompactFailure::Deterministic(_))),
        "a refusal must not replace history, got {:?}",
        run.result.map(|o| o.content),
    );
}

/// Runs one Messages-backend compaction against a mock and returns the request body
/// that reached it.
async fn messages_compaction_body(
    tools: Vec<ToolSpec>,
    tool_choice: crate::util::config::CompactionToolChoice,
) -> serde_json::Value {
    let captured = Arc::new(Mutex::new(None::<serde_json::Value>));
    let cap = captured.clone();
    let app = Router::new().route(
        "/v1/messages",
        post(move |body: Bytes| {
            let cap = cap.clone();
            async move {
                *cap.lock().unwrap() = Some(serde_json::from_slice(&body).unwrap());
                let events = messages_stop_stream();
                let stream =
                    stream::iter(events.into_iter().map(Ok::<_, std::convert::Infallible>));
                Sse::new(stream)
                    .keep_alive(KeepAlive::default())
                    .into_response()
            }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = shutdown_rx.await;
            })
            .await
            .unwrap();
    });

    let config = SamplerConfig {
        api_key: Some("test-api-key".into()),
        base_url: format!("http://{addr}/v1"),
        model: "test-model".into(),
        max_completion_tokens: Some(1000),
        temperature: Some(0.7),
        api_backend: ApiBackend::Messages,
        context_window: 256_000,
        reasoning_effort: None,
        ..Default::default()
    };
    let client = Client::new(config.clone()).unwrap();
    let chat_history = vec![
        ConversationItem::system("You are a helpful assistant."),
        ConversationItem::user("Summarize the conversation so far."),
    ];
    generate_session_compact(
        chat_history,
        0,
        tools,
        vec![],
        client,
        acp::SessionId::new("messages-tool-choice-test"),
        &config,
        std::time::Duration::from_secs(30),
        0,
        tool_choice,
        &tokio_util::sync::CancellationToken::new(),
    )
    .await
    .expect("Messages compaction must succeed");

    let _ = shutdown_tx.send(());
    captured
        .lock()
        .unwrap()
        .take()
        .expect("compaction request must reach the mock server")
}

/// Regression: the Messages compaction arm used to omit `tool_choice`, so
/// `compaction.tool_choice = "none"` still sent the tool list under the default `auto`.
/// The summarizer could then call a tool, return no text, and feed the
/// empty-response retry path.
#[tokio::test]
async fn messages_compaction_forwards_tool_choice() {
    let tools = vec![ToolSpec {
        name: "read_file".to_string(),
        description: Some("Reads a file".to_string()),
        parameters: json!({"type": "object", "properties": {}}),
    }];

    let with_tools =
        messages_compaction_body(tools, crate::util::config::CompactionToolChoice::None).await;
    assert_eq!(
        with_tools.pointer("/tool_choice"),
        Some(&json!({"type": "none"})),
        "compaction.tool_choice=none must reach the Messages request: {with_tools:#}",
    );
    let sent_tools = with_tools
        .pointer("/tools")
        .and_then(serde_json::Value::as_array)
        .expect("tools must be attached for prefix-cache alignment");
    assert_eq!(sent_tools.len(), 1);

    let without_tools =
        messages_compaction_body(vec![], crate::util::config::CompactionToolChoice::None).await;
    assert!(
        absent(&without_tools, "/tool_choice"),
        "tool_choice without tools must stay omitted: {without_tools:#}",
    );
    assert!(absent(&without_tools, "/tools"), "{without_tools:#}");
}
