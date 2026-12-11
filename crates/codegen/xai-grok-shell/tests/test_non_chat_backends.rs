//! Session-level proof for the two new backends.
//!
//! Each test writes `$DEEPSEEK_BUILD_HOME/config.toml` so `[model."test-model"].api_backend`
//! selects the wire, then drives a real ACP session against the in-process mock. The mock
//! `/v1/models` catalog never selects the backend here: `ModelsManager::from_config` calls
//! `resolve_model_catalog(cfg, None)`, `is_models_fetch_enabled()` is false, and
//! `bootstrap_with_cancel` ignores the prefetched catalog.

mod acp_harness;

use acp_harness::{AutoApproveClient, connect_and_auth, new_session, prompt_turn, run_agent_test};
use serde_json::json;
use std::time::Duration;
use xai_grok_test_support::{MockInferenceServer, ScriptedResponse, SseEvent, sse};

const MODEL: &str = "test-model";
const MESSAGES_PATH: &str = "/v1/messages";
const RESPONSES_PATH: &str = "/v1/responses";
const REQ_ID_HEADER: &str = "x-deepseek-build-req-id";
const WAIT_TIMEOUT: Duration = Duration::from_secs(30);

/// Write the sandbox-home config that selects `backend` for `test-model` and keeps the
/// turn-summary side call on the same model, so every request stays on the session wire.
fn write_session_config(server: &MockInferenceServer, backend: &str) {
    let home = std::env::var_os("DEEPSEEK_BUILD_HOME").expect("harness sets DEEPSEEK_BUILD_HOME");
    let config = format!(
        r#"[models]
default = "{MODEL}"

[model."{MODEL}"]
model = "{MODEL}"
base_url = "{}"
api_backend = "{backend}"
context_window = 200000

[turn_summary]
model = "{MODEL}"
"#,
        server.url()
    );
    std::fs::write(std::path::Path::new(&home).join("config.toml"), config)
        .expect("write sandbox config.toml");
}

fn messages_tool_call(call_id: &str, tool: &str, arguments: &str) -> Vec<SseEvent> {
    vec![
        SseEvent::data(
            json!({
                "type": "message_start",
                "message": {
                    "id": "msg_test", "type": "message", "role": "assistant",
                    "content": [], "model": MODEL, "stop_reason": null,
                    "usage": {
                        "input_tokens": 10, "output_tokens": 0,
                        "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0
                    }
                }
            })
            .to_string(),
        ),
        SseEvent::data(
            json!({
                "type": "content_block_start", "index": 0,
                "content_block": { "type": "tool_use", "id": call_id, "name": tool, "input": {} }
            })
            .to_string(),
        ),
        SseEvent::data(
            json!({
                "type": "content_block_delta", "index": 0,
                "delta": { "type": "input_json_delta", "partial_json": arguments }
            })
            .to_string(),
        ),
        SseEvent::data(json!({ "type": "content_block_stop", "index": 0 }).to_string()),
        SseEvent::data(
            json!({
                "type": "message_delta",
                "delta": { "stop_reason": "tool_use" },
                "usage": { "output_tokens": 5, "input_tokens": 10 }
            })
            .to_string(),
        ),
        SseEvent::data(json!({ "type": "message_stop" }).to_string()),
    ]
}

fn responses_tool_call(call_id: &str, tool: &str, arguments: &str) -> Vec<SseEvent> {
    let item_id = format!("fc_{call_id}");
    let item = json!({
        "type": "function_call", "id": item_id, "call_id": call_id,
        "name": tool, "arguments": arguments, "status": "completed"
    });
    let opened = json!({
        "type": "function_call", "id": item_id, "call_id": call_id,
        "name": tool, "arguments": "", "status": "in_progress"
    });
    let in_progress = json!({
        "id": "resp_test", "object": "response", "created_at": 1234567890,
        "model": MODEL, "status": "in_progress", "output": []
    });
    let completed = json!({
        "id": "resp_test", "object": "response", "created_at": 1234567890,
        "model": MODEL, "status": "completed", "output": [item],
        "usage": {
            "input_tokens": 10, "output_tokens": 5, "total_tokens": 15,
            "input_tokens_details": { "cached_tokens": 0 },
            "output_tokens_details": { "reasoning_tokens": 0 }
        }
    });
    vec![
        SseEvent::data(
            json!({ "type": "response.created", "sequence_number": 0, "response": in_progress })
                .to_string(),
        ),
        SseEvent::data(
            json!({
                "type": "response.output_item.added", "sequence_number": 1,
                "output_index": 0, "item": opened
            })
            .to_string(),
        ),
        SseEvent::data(
            json!({
                "type": "response.function_call_arguments.delta", "sequence_number": 2,
                "item_id": item_id, "output_index": 0, "delta": arguments
            })
            .to_string(),
        ),
        SseEvent::data(
            json!({
                "type": "response.function_call_arguments.done", "sequence_number": 3,
                "item_id": item_id, "output_index": 0, "name": tool, "arguments": arguments
            })
            .to_string(),
        ),
        SseEvent::data(
            json!({
                "type": "response.output_item.done", "sequence_number": 4,
                "output_index": 0, "item": item
            })
            .to_string(),
        ),
        SseEvent::data(
            json!({
                "type": "response.completed", "sequence_number": 5, "response": completed
            })
            .to_string(),
        ),
        SseEvent::data("[DONE]"),
    ]
}

/// A three-turn tool loop on one prompt: the initial turn calls `read_file`, the first
/// follow-up calls it again, and the final follow-up answers in text. The session must
/// complete with EndTurn, every request must land on `endpoint`, and each tool result must
/// reach the next request.
fn run_tool_loop(
    backend: &'static str,
    endpoint: &'static str,
    tool_call: fn(&str, &str, &str) -> Vec<SseEvent>,
) {
    run_agent_test(|cwd, server| async move {
        write_session_config(&server, backend);
        let hello = cwd.join("hello.txt");
        std::fs::write(&hello, "hello from the mock tool loop\n").expect("write tool target");
        let arguments = json!({ "target_file": hello.to_string_lossy() }).to_string();
        let first_call_id = "toolu_test_1";
        let second_call_id = "toolu_test_2";

        let text_turn = ScriptedResponse::sse(match backend {
            "messages" => sse::messages_api_script("done", MODEL, "end_turn"),
            _ => sse::responses_api_script_exact("done", MODEL),
        });
        server.enqueue_response(
            endpoint,
            ScriptedResponse::sse(tool_call(first_call_id, "read_file", &arguments)),
        );
        server.enqueue_response(
            endpoint,
            ScriptedResponse::sse(tool_call(second_call_id, "read_file", &arguments)),
        );
        server.enqueue_response(endpoint, text_turn);

        let (conn, _init) = connect_and_auth(AutoApproveClient, "test-client").await;
        let session_id = new_session(&conn, &cwd).await;
        prompt_turn(&conn, &session_id, "read hello.txt, then answer").await;

        assert!(
            server.request_count_for(endpoint) >= 3,
            "expected at least three {endpoint} requests, saw {}: {}",
            server.request_count_for(endpoint),
            server.request_log_summary(),
        );
        assert!(
            !server.has_chat_completion_request(),
            "a {backend} session must not touch /v1/chat/completions: {}",
            server.request_log_summary(),
        );
        let entries: Vec<_> = server
            .requests()
            .into_iter()
            .filter(|entry| entry.path == endpoint)
            .collect();
        let second = entries
            .get(1)
            .expect("a second request must follow the tool call");
        let second_body = second
            .body
            .as_ref()
            .expect("second request body")
            .to_string();
        assert!(
            second_body.contains(first_call_id),
            "the second request must carry the tool result for {first_call_id}: {second_body}",
        );
        let third = entries
            .get(2)
            .expect("a third request must follow the second tool call");
        let third_body = third.body.as_ref().expect("third request body").to_string();
        assert!(
            third_body.contains(second_call_id),
            "the third request must carry the tool result for {second_call_id}: {third_body}",
        );
    });
}

#[test]
fn messages_session_completes_three_turn_tool_loop() {
    run_tool_loop("messages", MESSAGES_PATH, messages_tool_call);
}

#[test]
fn responses_session_completes_three_turn_tool_loop() {
    run_tool_loop("responses", RESPONSES_PATH, responses_tool_call);
}

/// Waits until the endpoint has seen both a compaction request and a title/summary side
/// call, then asserts no request went to Chat Completions.
fn run_side_call_proof(backend: &'static str, endpoint: &'static str) {
    run_agent_test(|cwd, server| async move {
        write_session_config(&server, backend);
        // The harness disables the turn summary; the side-call proof needs it on.
        // SAFETY: the harness holds the process-global env lock for this body, and the
        // only live threads are the mock's HTTP workers, which never read this var.
        unsafe {
            std::env::set_var("DEEPSEEK_BUILD_TURN_SUMMARY", "true");
        }

        let (conn, _init) = connect_and_auth(AutoApproveClient, "test-client").await;
        let session_id = new_session(&conn, &cwd).await;
        // Three real-user turns reach the title-refresh checkpoint; the last turn is the
        // manual `/compact`, which issues the compaction side call.
        prompt_turn(&conn, &session_id, "hello one").await;
        prompt_turn(&conn, &session_id, "hello two").await;
        prompt_turn(&conn, &session_id, "hello three").await;
        prompt_turn(&conn, &session_id, "/compact").await;

        let found = tokio::time::timeout(WAIT_TIMEOUT, async {
            loop {
                let entries = server.requests();
                let has_compact = entries.iter().any(|entry| {
                    entry.path == endpoint
                        && entry
                            .header(REQ_ID_HEADER)
                            .is_some_and(|id| id.starts_with("xai-compact-"))
                });
                let has_title_or_summary = entries.iter().any(|entry| {
                    entry.path == endpoint
                        && entry.header(REQ_ID_HEADER).is_some_and(|id| {
                            id.starts_with("xai-title-refresh-")
                                || id.starts_with("xai-turn-summary-")
                        })
                });
                if has_compact && has_title_or_summary {
                    return true;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("side calls must arrive on the session endpoint before the deadline");
        assert!(found);
        assert!(
            !server.has_chat_completion_request(),
            "a {backend} session must dispatch its side calls on {endpoint}: {}",
            server.request_log_summary(),
        );
    });
}

#[test]
fn messages_side_calls_use_the_messages_endpoint() {
    run_side_call_proof("messages", MESSAGES_PATH);
}

#[test]
fn responses_side_calls_use_the_responses_endpoint() {
    run_side_call_proof("responses", RESPONSES_PATH);
}
