//! Decode-level conformance tests for the Messages and Responses stream transforms.
//!
//! These pin the stop table the two wires can produce, the twelve-variant neutral
//! stop vocabulary, per-backend tool-call identity, and authoritative tool-argument
//! validation. The raw-byte fixture corpus and the byte-boundary property live here
//! as well: every `.sse` fixture under `tests/fixtures/` is decoded both whole and
//! one byte at a time through a loopback server, and both runs must agree.

use std::net::SocketAddr;
use std::pin::pin;
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use futures_util::stream::{self, Stream, StreamExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use xai_grok_sampler::stream::{
    ResponsesStreamItem, stream_chat_completions, stream_messages, stream_responses,
};
use xai_grok_sampler::{
    ApiBackend, AuthScheme, RequestId, SamplerConfig, SamplingClient, SamplingErrorKind,
    SamplingEvent,
};
use xai_grok_sampling_types::messages::{
    self, ContentBlock, MessageDeltaBody, MessageDeltaUsage, MessageStreamEvent, MessagesResponse,
    MessagesUsage, StreamDelta,
};
use xai_grok_sampling_types::{
    ChatCompletionChunk, ConversationItem, ConversationRequest, ConversationResponse,
    SamplingError, StopReason, rs,
};

fn rid() -> RequestId {
    RequestId::from("decode-test")
}

async fn collect(events: impl Stream<Item = SamplingEvent>) -> Vec<SamplingEvent> {
    let mut out = Vec::new();
    let mut events = pin!(events);
    while let Some(event) = events.next().await {
        out.push(event);
    }
    out
}

fn completed_response(events: &[SamplingEvent]) -> &xai_grok_sampling_types::ConversationResponse {
    match events.last() {
        Some(SamplingEvent::Completed { response, .. }) => response.as_ref(),
        other => panic!("expected Completed, got {other:?}"),
    }
}

fn assert_failed_non_retryably(events: &[SamplingEvent]) {
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, SamplingEvent::Completed { .. })),
        "the invalid turn must never complete: {events:?}"
    );
    match events.last() {
        Some(SamplingEvent::Failed { error, .. }) => {
            assert_eq!(error.kind, SamplingErrorKind::Serialization);
            assert!(
                !error.is_retryable,
                "invalid tool arguments are a deterministic request failure"
            );
        }
        other => panic!("expected Failed(Serialization), got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Messages event builders
// ---------------------------------------------------------------------------

fn messages_message_start() -> MessageStreamEvent {
    MessageStreamEvent::MessageStart {
        message: MessagesResponse {
            id: "msg_decode".into(),
            r#type: "message".into(),
            role: "assistant".into(),
            content: vec![],
            model: "messages-compatible-model".into(),
            stop_reason: None,
            usage: MessagesUsage {
                input_tokens: 10,
                output_tokens: 0,
                cache_creation_input_tokens: 0,
                cache_read_input_tokens: 0,
            },
        },
    }
}

fn messages_text_block(index: u32) -> MessageStreamEvent {
    MessageStreamEvent::ContentBlockStart {
        index,
        content_block: ContentBlock::Text {
            text: String::new(),
            cache_control: None,
        },
    }
}

fn messages_tool_block(index: u32, id: &str, name: &str) -> MessageStreamEvent {
    MessageStreamEvent::ContentBlockStart {
        index,
        content_block: ContentBlock::ToolUse {
            id: id.into(),
            name: name.into(),
            input: serde_json::json!({}),
            cache_control: None,
        },
    }
}

fn messages_text_delta(index: u32, text: &str) -> MessageStreamEvent {
    MessageStreamEvent::ContentBlockDelta {
        index,
        delta: StreamDelta::TextDelta { text: text.into() },
    }
}

fn messages_tool_delta(index: u32, partial_json: &str) -> MessageStreamEvent {
    MessageStreamEvent::ContentBlockDelta {
        index,
        delta: StreamDelta::InputJsonDelta {
            partial_json: partial_json.into(),
        },
    }
}

fn messages_block_stop(index: u32) -> MessageStreamEvent {
    MessageStreamEvent::ContentBlockStop { index }
}

fn messages_message_delta(stop: messages::StopReason) -> MessageStreamEvent {
    MessageStreamEvent::MessageDelta {
        delta: MessageDeltaBody {
            stop_reason: Some(stop),
            stop_sequence: None,
            stop_details: None,
        },
        usage: MessageDeltaUsage {
            output_tokens: 5,
            input_tokens: Some(10),
            cache_read_input_tokens: None,
            cache_creation_input_tokens: None,
        },
    }
}

async fn collect_messages(events: Vec<MessageStreamEvent>) -> Vec<SamplingEvent> {
    let raw = stream::iter(events.into_iter().map(Ok::<_, SamplingError>)).boxed();
    collect(stream_messages(raw, None, rid(), Duration::from_secs(60))).await
}

type ToolDelta = (u32, Option<String>, Option<String>, Option<String>);

fn tool_call_deltas(events: &[SamplingEvent]) -> Vec<ToolDelta> {
    events
        .iter()
        .filter_map(|event| match event {
            SamplingEvent::ToolCallDelta {
                tool_index,
                id,
                name,
                arguments_delta,
                ..
            } => Some((
                *tool_index,
                id.clone(),
                name.clone(),
                arguments_delta.clone(),
            )),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Responses event builders
// ---------------------------------------------------------------------------

fn responses_response(status: rs::Status, output: Vec<rs::OutputItem>) -> rs::Response {
    rs::Response {
        background: None,
        billing: None,
        conversation: None,
        created_at: 0,
        completed_at: None,
        error: None,
        id: "resp_decode".into(),
        incomplete_details: None,
        instructions: None,
        max_output_tokens: None,
        metadata: None,
        model: "responses-compatible-model".into(),
        object: "response".into(),
        output,
        parallel_tool_calls: None,
        previous_response_id: None,
        prompt: None,
        prompt_cache_key: None,
        prompt_cache_retention: None,
        reasoning: None,
        safety_identifier: None,
        service_tier: None,
        status,
        temperature: None,
        text: None,
        tool_choice: None,
        tools: None,
        top_logprobs: None,
        top_p: None,
        truncation: None,
        usage: None,
    }
}

fn responses_completed(output: Vec<rs::OutputItem>) -> rs::ResponseStreamEvent {
    rs::ResponseStreamEvent::ResponseCompleted(rs::ResponseCompletedEvent {
        response: responses_response(rs::Status::Completed, output),
        sequence_number: 0,
    })
}

fn responses_incomplete(reason: &str, output: Vec<rs::OutputItem>) -> rs::ResponseStreamEvent {
    let mut response = responses_response(rs::Status::Incomplete, output);
    response.incomplete_details = Some(rs::IncompleteDetails {
        reason: reason.into(),
    });
    rs::ResponseStreamEvent::ResponseIncomplete(rs::ResponseIncompleteEvent {
        response,
        sequence_number: 0,
    })
}

fn function_call_output(call_id: &str, name: &str, arguments: &str) -> rs::OutputItem {
    rs::OutputItem::FunctionCall(rs::FunctionToolCall {
        arguments: arguments.into(),
        call_id: call_id.into(),
        name: name.into(),
        id: None,
        status: None,
    })
}

fn responses_function_call_added(
    output_index: u32,
    item_id: Option<&str>,
    call_id: &str,
    name: &str,
) -> rs::ResponseStreamEvent {
    rs::ResponseStreamEvent::ResponseOutputItemAdded(rs::ResponseOutputItemAddedEvent {
        sequence_number: 0,
        output_index,
        item: rs::OutputItem::FunctionCall(rs::FunctionToolCall {
            arguments: String::new(),
            call_id: call_id.into(),
            name: name.into(),
            id: item_id.map(str::to_owned),
            status: None,
        }),
    })
}

fn responses_args_delta(item_id: &str, output_index: u32, delta: &str) -> rs::ResponseStreamEvent {
    rs::ResponseStreamEvent::ResponseFunctionCallArgumentsDelta(
        rs::ResponseFunctionCallArgumentsDeltaEvent {
            sequence_number: 0,
            item_id: item_id.into(),
            output_index,
            delta: delta.into(),
        },
    )
}

fn responses_args_done(
    item_id: &str,
    output_index: u32,
    arguments: &str,
) -> rs::ResponseStreamEvent {
    rs::ResponseStreamEvent::ResponseFunctionCallArgumentsDone(
        rs::ResponseFunctionCallArgumentsDoneEvent {
            name: None,
            sequence_number: 0,
            item_id: item_id.into(),
            output_index,
            arguments: arguments.into(),
        },
    )
}

async fn collect_responses(events: Vec<rs::ResponseStreamEvent>) -> Vec<SamplingEvent> {
    let items: Vec<Result<ResponsesStreamItem, SamplingError>> = events
        .into_iter()
        .map(|event| Ok(ResponsesStreamItem::Event(event)))
        .collect();
    let raw = stream::iter(items).boxed();
    collect(stream_responses(
        raw,
        None,
        rid(),
        Duration::from_secs(60),
        None,
    ))
    .await
}

// ---------------------------------------------------------------------------
// Stop table
// ---------------------------------------------------------------------------

/// Every stop value the two wires can produce lands on the documented neutral
/// variant, and the raw wire string is retained.
#[tokio::test]
async fn stop_table_maps_wire_producible_variants() {
    let message_cases = [
        (messages::StopReason::EndTurn, StopReason::Stop, "end_turn"),
        (
            messages::StopReason::MaxTokens,
            StopReason::Length,
            "max_tokens",
        ),
        (
            messages::StopReason::ToolUse,
            StopReason::ToolCalls,
            "tool_use",
        ),
        (
            messages::StopReason::StopSequence,
            StopReason::StopSequence,
            "stop_sequence",
        ),
        (
            messages::StopReason::PauseTurn,
            StopReason::Pause,
            "pause_turn",
        ),
        (
            messages::StopReason::Refusal,
            StopReason::Refusal,
            "refusal",
        ),
        (
            messages::StopReason::ModelContextWindowExceeded,
            StopReason::ContextWindowExceeded,
            "model_context_window_exceeded",
        ),
    ];
    for (wire, expected, raw) in message_cases {
        let events = collect_messages(vec![
            messages_message_start(),
            messages_text_block(0),
            messages_text_delta(0, "ok"),
            messages_block_stop(0),
            messages_message_delta(wire),
            MessageStreamEvent::MessageStop,
        ])
        .await;
        let response = completed_response(&events);
        assert_eq!(
            response.stop_reason,
            Some(expected),
            "Messages {raw} must map to {expected:?}"
        );
        assert_eq!(response.raw_stop_reason.as_deref(), Some(raw));
    }

    // The catch-all keeps the raw reason and completes as a clean stop.
    let events = collect_messages(vec![
        messages_message_start(),
        messages_text_block(0),
        messages_text_delta(0, "ok"),
        messages_block_stop(0),
        messages_message_delta(messages::StopReason::Unknown("mystery_reason".into())),
        MessageStreamEvent::MessageStop,
    ])
    .await;
    let response = completed_response(&events);
    assert_eq!(response.stop_reason, Some(StopReason::Stop));
    assert_eq!(response.raw_stop_reason.as_deref(), Some("mystery_reason"));

    let response_cases = [
        (responses_completed(vec![]), StopReason::Stop, None),
        (
            responses_incomplete("max_output_tokens", vec![]),
            StopReason::Length,
            Some("max_tokens"),
        ),
        (
            responses_incomplete("max_prompt_tokens", vec![]),
            StopReason::ContextWindowExceeded,
            Some("model_context_window_exceeded"),
        ),
        (
            responses_incomplete("max_time_limit", vec![]),
            StopReason::Incomplete,
            None,
        ),
        (
            responses_incomplete("content_filter", vec![]),
            StopReason::ContentFilter,
            None,
        ),
    ];
    for (event, expected, raw) in response_cases {
        let events = collect_responses(vec![event]).await;
        let response = completed_response(&events);
        assert_eq!(response.stop_reason, Some(expected));
        assert_eq!(response.raw_stop_reason.as_deref(), raw);
    }

    let events = collect_responses(vec![responses_completed(vec![function_call_output(
        "call_1",
        "do_thing",
        "{\"x\":1}",
    )])])
    .await;
    assert_eq!(
        completed_response(&events).stop_reason,
        Some(StopReason::ToolCalls)
    );
}

/// All twelve neutral variants exist and round-trip their snake_case wire names.
/// `ProviderUnavailable`, `Interrupted`, and `ProtocolError` are asserted for
/// existence and serde only; Phase 7 adds no speculative producer for them.
#[test]
fn neutral_stop_reason_variants_exist_and_serde() {
    let variants = [
        (StopReason::Stop, "stop"),
        (StopReason::Length, "length"),
        (StopReason::ToolCalls, "tool_calls"),
        (StopReason::ContentFilter, "content_filter"),
        (StopReason::StopSequence, "stop_sequence"),
        (StopReason::Pause, "pause"),
        (StopReason::Refusal, "refusal"),
        (StopReason::ContextWindowExceeded, "context_window_exceeded"),
        (StopReason::Incomplete, "incomplete"),
        (StopReason::ProviderUnavailable, "provider_unavailable"),
        (StopReason::Interrupted, "interrupted"),
        (StopReason::ProtocolError, "protocol_error"),
    ];
    assert_eq!(variants.len(), 12);
    for (variant, name) in variants {
        let value = serde_json::to_value(variant).expect("stop reason serializes");
        assert_eq!(value, serde_json::json!(name));
        let parsed: StopReason = serde_json::from_value(value).expect("stop reason round-trips");
        assert_eq!(parsed, variant);
    }
}

// ---------------------------------------------------------------------------
// Stop precedence
// ---------------------------------------------------------------------------

#[tokio::test]
async fn truncation_beats_tool_intent_on_messages() {
    for (wire, expected) in [
        (messages::StopReason::MaxTokens, StopReason::Length),
        (
            messages::StopReason::ModelContextWindowExceeded,
            StopReason::ContextWindowExceeded,
        ),
    ] {
        let events = collect_messages(vec![
            messages_message_start(),
            messages_tool_block(0, "call_cut", "do_thing"),
            messages_tool_delta(0, "{\"x\":1}"),
            messages_block_stop(0),
            messages_message_delta(wire),
            MessageStreamEvent::MessageStop,
        ])
        .await;
        let response = completed_response(&events);
        assert_eq!(
            response.stop_reason,
            Some(expected),
            "the truncation variant must survive complete tool calls"
        );
        assert_eq!(
            response.tool_calls().len(),
            1,
            "complete calls are retained so LengthPolicy may salvage them"
        );
    }
}

#[tokio::test]
async fn incomplete_beats_tool_intent_on_responses() {
    let events = collect_responses(vec![responses_incomplete(
        "max_output_tokens",
        vec![function_call_output("call_1", "do_thing", "{\"x\":1}")],
    )])
    .await;
    let response = completed_response(&events);
    assert_eq!(response.stop_reason, Some(StopReason::Length));
    assert_eq!(
        response.tool_calls().len(),
        1,
        "a truncation-class stop keeps the call for LengthPolicy"
    );
}

#[tokio::test]
async fn refusal_drops_completed_tool_calls_on_messages() {
    let events = collect_messages(vec![
        messages_message_start(),
        messages_tool_block(0, "call_refused", "do_thing"),
        messages_tool_delta(0, "{\"x\":1}"),
        messages_block_stop(0),
        messages_message_delta(messages::StopReason::Refusal),
        MessageStreamEvent::MessageStop,
    ])
    .await;
    let response = completed_response(&events);
    assert_eq!(response.stop_reason, Some(StopReason::Refusal));
    assert!(
        response.tool_calls().is_empty(),
        "a refusal must never execute a completed tool call"
    );
}

#[tokio::test]
async fn content_filter_drops_completed_tool_calls_on_responses() {
    let events = collect_responses(vec![responses_incomplete(
        "content_filter",
        vec![function_call_output(
            "call_filtered",
            "do_thing",
            "{\"x\":1}",
        )],
    )])
    .await;
    let response = completed_response(&events);
    assert_eq!(response.stop_reason, Some(StopReason::ContentFilter));
    assert!(
        response.tool_calls().is_empty(),
        "a filtered response must never execute a completed tool call"
    );
}

// ---------------------------------------------------------------------------
// Authoritative argument validation
// ---------------------------------------------------------------------------

/// Messages validates at `content_block_stop`: an unparseable finished payload is
/// a non-retryable serialization failure before the call can complete the turn.
#[tokio::test]
async fn unparseable_tool_arguments_fail_the_turn() {
    let events = collect_messages(vec![
        messages_message_start(),
        messages_tool_block(0, "call_bad", "do_thing"),
        messages_tool_delta(0, "{\"broken\":"),
        messages_block_stop(0),
        messages_message_delta(messages::StopReason::ToolUse),
        MessageStreamEvent::MessageStop,
    ])
    .await;
    assert_failed_non_retryably(&events);
}

/// Responses validates the authoritative `function_call_arguments.done` payload; this
/// test drives the raw provider fixture through the real client path.
#[tokio::test]
async fn unparseable_responses_tool_arguments_fail_the_turn() {
    let (addr, shutdown) = spawn_fixture_server(
        FixtureBackend::Responses,
        include_str!("fixtures/responses/unparseable_arguments.sse"),
    )
    .await;
    let outcome = run_fixture(addr, FixtureBackend::Responses, "whole").await;
    let _ = shutdown.send(());
    match outcome {
        Outcome::Failed {
            kind, retryable, ..
        } => {
            assert_eq!(kind, SamplingErrorKind::Serialization);
            assert!(
                !retryable,
                "invalid tool arguments are a deterministic request failure"
            );
        }
        other => panic!("expected a non-retryable serialization failure, got {other:?}"),
    }
}

/// Empty arguments are the zero-arg convention on both wires.
#[tokio::test]
async fn empty_tool_arguments_remain_the_zero_arg_convention() {
    let messages_events = collect_messages(vec![
        messages_message_start(),
        messages_tool_block(0, "call_zero", "do_thing"),
        messages_block_stop(0),
        messages_message_delta(messages::StopReason::ToolUse),
        MessageStreamEvent::MessageStop,
    ])
    .await;
    let response = completed_response(&messages_events);
    assert_eq!(response.tool_calls().len(), 1);
    assert_eq!(response.tool_calls()[0].arguments.as_ref(), "");

    let responses_events = collect_responses(vec![
        responses_function_call_added(0, Some("fc-zero"), "call_zero", "do_thing"),
        responses_args_done("fc-zero", 0, ""),
        responses_completed(vec![function_call_output("call_zero", "do_thing", "")]),
    ])
    .await;
    let response = completed_response(&responses_events);
    assert_eq!(response.tool_calls().len(), 1);
    assert_eq!(response.tool_calls()[0].arguments.as_ref(), "");
}

// ---------------------------------------------------------------------------
// Per-backend parallel tool-call identity
// ---------------------------------------------------------------------------

#[tokio::test]
async fn parallel_calls_keyed_by_block_index() {
    let events = collect_messages(vec![
        messages_message_start(),
        messages_tool_block(0, "call_a", "tool_a"),
        messages_tool_delta(0, "{\"a\":1}"),
        messages_block_stop(0),
        messages_tool_block(1, "call_b", "tool_b"),
        messages_tool_delta(1, "{\"b\":2}"),
        messages_block_stop(1),
        messages_message_delta(messages::StopReason::ToolUse),
        MessageStreamEvent::MessageStop,
    ])
    .await;
    let response = completed_response(&events);
    let calls = response.tool_calls();
    assert_eq!(calls.len(), 2, "N started calls yield N results");
    assert_eq!(calls[0].id.as_ref(), "call_a");
    assert_eq!(calls[0].name, "tool_a");
    let a: serde_json::Value =
        serde_json::from_str(&calls[0].arguments).expect("call_a arguments parse");
    assert_eq!(a["a"], 1);
    assert_eq!(calls[1].id.as_ref(), "call_b");
    assert_eq!(calls[1].name, "tool_b");
    let b: serde_json::Value =
        serde_json::from_str(&calls[1].arguments).expect("call_b arguments parse");
    assert_eq!(b["b"], 2);
}

/// Responses keys its accumulator by the function-call item id. The delta below
/// deliberately carries the *other* call's `output_index`; item-id keying must
/// still route it to the call whose item id it names.
#[tokio::test]
async fn parallel_calls_keyed_by_item_id() {
    let events = collect_responses(vec![
        responses_function_call_added(1, Some("fc-b"), "call_b", "tool_b"),
        responses_function_call_added(0, Some("fc-a"), "call_a", "tool_a"),
        responses_args_delta("fc-b", 0, "{\"b\":2}"),
        responses_args_delta("fc-a", 0, "{\"a\":1}"),
        responses_completed(vec![
            function_call_output("call_a", "tool_a", "{\"a\":1}"),
            function_call_output("call_b", "tool_b", "{\"b\":2}"),
        ]),
    ])
    .await;
    let deltas = tool_call_deltas(&events);
    let [added_b, added_a, args_b, args_a] = deltas.as_slice() else {
        panic!("expected four tool deltas, got {deltas:?}");
    };
    assert_eq!(added_b.0, 0);
    assert_eq!(added_b.1.as_deref(), Some("call_b"));
    assert_eq!(added_a.0, 1);
    assert_eq!(added_a.1.as_deref(), Some("call_a"));
    assert_eq!(
        args_b,
        &(0, None, None, Some("{\"b\":2}".to_string())),
        "the item-id key overrides display order"
    );
    assert_eq!(args_a, &(1, None, None, Some("{\"a\":1}".to_string())));

    let calls = completed_response(&events).tool_calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].id.as_ref(), "call_a");
    assert_eq!(calls[0].arguments.as_ref(), "{\"a\":1}");
    assert_eq!(calls[1].id.as_ref(), "call_b");
    assert_eq!(calls[1].arguments.as_ref(), "{\"b\":2}");
}

/// The Chat Completions identity stays the positional `index`.
#[tokio::test]
async fn chat_parallel_calls_keyed_by_index() {
    let chunks: Vec<ChatCompletionChunk> = [
        serde_json::json!({
            "id": "chatcmpl-parallel",
            "object": "chat.completion.chunk",
            "created": 0,
            "model": "chat-compatible-model",
            "choices": [{
                "index": 0,
                "delta": {"role": "assistant", "tool_calls": [{
                    "index": 0,
                    "id": "call_0",
                    "type": "function",
                    "function": {"name": "tool_a", "arguments": "{\"a\":1}"}
                }]},
                "finish_reason": null
            }]
        }),
        serde_json::json!({
            "id": "chatcmpl-parallel",
            "object": "chat.completion.chunk",
            "created": 0,
            "model": "chat-compatible-model",
            "choices": [{
                "index": 0,
                "delta": {"tool_calls": [{
                    "index": 1,
                    "id": "call_1",
                    "type": "function",
                    "function": {"name": "tool_b", "arguments": "{\"b\":2}"}
                }]},
                "finish_reason": null
            }]
        }),
        serde_json::json!({
            "id": "chatcmpl-parallel",
            "object": "chat.completion.chunk",
            "created": 0,
            "model": "chat-compatible-model",
            "choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}]
        }),
    ]
    .into_iter()
    .map(|value| serde_json::from_value(value).expect("raw chunk deserializes"))
    .collect();

    let raw = stream::iter(chunks.into_iter().map(Ok::<_, SamplingError>)).boxed();
    let events = collect(stream_chat_completions(
        raw,
        None,
        rid(),
        Duration::from_secs(60),
    ))
    .await;
    let response = completed_response(&events);
    let calls = response.tool_calls();
    assert_eq!(calls.len(), 2, "two indices yield two calls");
    assert_eq!(calls[0].id.as_ref(), "call_0");
    assert_eq!(calls[0].name, "tool_a");
    assert_eq!(calls[1].id.as_ref(), "call_1");
    assert_eq!(calls[1].name, "tool_b");
    let a: serde_json::Value =
        serde_json::from_str(&calls[0].arguments).expect("call_0 arguments parse");
    assert_eq!(a["a"], 1);
    let b: serde_json::Value =
        serde_json::from_str(&calls[1].arguments).expect("call_1 arguments parse");
    assert_eq!(b["b"], 2);
}

// ---------------------------------------------------------------------------
// Raw fixture corpus and the byte-boundary property
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum FixtureBackend {
    Messages,
    Responses,
}

/// Raw provider bytes, copied as the providers document them. Each fixture is
/// decoded whole and one byte at a time; both runs must agree.
const MESSAGES_FIXTURES: &[(&str, &str)] = &[
    (
        "text_and_tool",
        include_str!("fixtures/messages/text_and_tool.sse"),
    ),
    (
        "thinking_signature",
        include_str!("fixtures/messages/thinking_signature.sse"),
    ),
    (
        "parallel_tool_use",
        include_str!("fixtures/messages/parallel_tool_use.sse"),
    ),
    ("refusal", include_str!("fixtures/messages/refusal.sse")),
    (
        "max_tokens",
        include_str!("fixtures/messages/max_tokens.sse"),
    ),
    (
        "context_window",
        include_str!("fixtures/messages/context_window.sse"),
    ),
    (
        "ping_and_unknown_event",
        include_str!("fixtures/messages/ping_and_unknown_event.sse"),
    ),
    (
        "in_band_error",
        include_str!("fixtures/messages/in_band_error.sse"),
    ),
];

const RESPONSES_FIXTURES: &[(&str, &str)] = &[
    (
        "text_and_tool",
        include_str!("fixtures/responses/text_and_tool.sse"),
    ),
    (
        "reasoning_encrypted",
        include_str!("fixtures/responses/reasoning_encrypted.sse"),
    ),
    (
        "parallel_function_calls",
        include_str!("fixtures/responses/parallel_function_calls.sse"),
    ),
    ("refusal", include_str!("fixtures/responses/refusal.sse")),
    (
        "incomplete_max_output_tokens",
        include_str!("fixtures/responses/incomplete_max_output_tokens.sse"),
    ),
    (
        "incomplete_content_filter",
        include_str!("fixtures/responses/incomplete_content_filter.sse"),
    ),
    (
        "unknown_output_item",
        include_str!("fixtures/responses/unknown_output_item.sse"),
    ),
    (
        "unknown_event",
        include_str!("fixtures/responses/unknown_event.sse"),
    ),
    ("ping", include_str!("fixtures/responses/ping.sse")),
    ("failed", include_str!("fixtures/responses/failed.sse")),
    (
        "unparseable_arguments",
        include_str!("fixtures/responses/unparseable_arguments.sse"),
    ),
];

/// A normalized view of the decoded turn. `ConversationResponse` carries no
/// `PartialEq`, so compare the fields that express what the provider bytes mean.
#[derive(Debug, PartialEq)]
struct ResponseProjection {
    stop_reason: Option<StopReason>,
    raw_stop_reason: Option<String>,
    text: String,
    calls: Vec<(String, String, String)>,
    reasoning_encrypted: Vec<Option<String>>,
    usage: Option<(u32, u32, u32, u32, u32, u32)>,
    opaque_items: Vec<serde_json::Value>,
}

#[derive(Debug, PartialEq)]
enum Outcome {
    Completed(ResponseProjection),
    Failed {
        kind: SamplingErrorKind,
        retryable: bool,
        has_error_code: bool,
    },
}

fn project(response: &ConversationResponse) -> ResponseProjection {
    ResponseProjection {
        stop_reason: response.stop_reason,
        raw_stop_reason: response.raw_stop_reason.clone(),
        text: response.assistant_text(),
        calls: response
            .tool_calls()
            .iter()
            .map(|call| {
                (
                    call.id.to_string(),
                    call.name.clone(),
                    call.arguments.to_string(),
                )
            })
            .collect(),
        reasoning_encrypted: response
            .reasoning_items()
            .map(|reasoning| reasoning.encrypted_content.clone())
            .collect(),
        usage: response.usage.as_ref().map(|usage| {
            (
                usage.prompt_tokens,
                usage.completion_tokens,
                usage.total_tokens,
                usage.reasoning_tokens,
                usage.cached_prompt_tokens,
                usage.cache_creation_prompt_tokens,
            )
        }),
        opaque_items: response
            .items
            .iter()
            .filter_map(|item| match item {
                ConversationItem::OpaqueOutputItem { item, .. } => Some(item.clone()),
                _ => None,
            })
            .collect(),
    }
}

fn sse_response(body: &'static str) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/event-stream")
        .body(Body::from(body))
        .expect("whole-body response builds")
}

/// Serve the same raw bytes one byte at a time, in order.
fn byte_stream_response(body: &'static str) -> Response {
    let chunks: Vec<Result<Bytes, std::convert::Infallible>> = body
        .as_bytes()
        .iter()
        .map(|byte| Ok(Bytes::copy_from_slice(std::slice::from_ref(byte))))
        .collect();
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/event-stream")
        .body(Body::from_stream(stream::iter(chunks)))
        .expect("byte-stream response builds")
}

/// A loopback server exposing the fixture at `/whole/v1/<endpoint>` and the same
/// bytes at `/byte/v1/<endpoint>` as 1-byte chunks.
async fn spawn_fixture_server(
    backend: FixtureBackend,
    body: &'static str,
) -> (SocketAddr, oneshot::Sender<()>) {
    let endpoint = match backend {
        FixtureBackend::Messages => "messages",
        FixtureBackend::Responses => "responses",
    };
    let whole_path = format!("/whole/v1/{endpoint}");
    let byte_path = format!("/byte/v1/{endpoint}");
    let app = Router::new()
        .route(&whole_path, post(move || async move { sse_response(body) }))
        .route(
            &byte_path,
            post(move || async move { byte_stream_response(body) }),
        );
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("listener binds");
    let addr = listener.local_addr().expect("local addr");
    let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await;
    });
    tokio::time::sleep(Duration::from_millis(20)).await;
    (addr, shutdown_tx)
}

fn fixture_client(addr: SocketAddr, backend: FixtureBackend, side: &str) -> SamplingClient {
    let (api_backend, auth_scheme) = match backend {
        FixtureBackend::Messages => (ApiBackend::Messages, AuthScheme::XApiKey),
        FixtureBackend::Responses => (ApiBackend::Responses, AuthScheme::Bearer),
    };
    SamplingClient::new(SamplerConfig {
        api_key: Some("test-key".into()),
        base_url: format!("http://{addr}/{side}/v1"),
        model: "fixture-model".into(),
        context_window: 128_000,
        api_backend,
        auth_scheme,
        idle_timeout_secs: Some(30),
        ..Default::default()
    })
    .expect("client constructs")
}

fn fixture_request() -> ConversationRequest {
    ConversationRequest {
        items: vec![ConversationItem::user("hello")],
        model: Some("fixture-model".into()),
        ..Default::default()
    }
}

async fn run_fixture(addr: SocketAddr, backend: FixtureBackend, side: &str) -> Outcome {
    let client = fixture_client(addr, backend, side);
    let events = match backend {
        FixtureBackend::Messages => {
            let (raw, metadata) = match client.conversation_stream_messages(fixture_request()).await
            {
                Ok(opened) => opened,
                Err(error) => panic!("stream opens: {error}"),
            };
            collect(stream_messages(
                raw,
                metadata,
                rid(),
                Duration::from_secs(10),
            ))
            .await
        }
        FixtureBackend::Responses => {
            let (raw, metadata, doom_loop) = match client
                .conversation_stream_responses(fixture_request())
                .await
            {
                Ok(opened) => opened,
                Err(error) => panic!("stream opens: {error}"),
            };
            collect(stream_responses(
                raw,
                metadata,
                rid(),
                Duration::from_secs(10),
                doom_loop,
            ))
            .await
        }
    };

    match events.last() {
        Some(SamplingEvent::Completed { response, .. }) => Outcome::Completed(project(response)),
        Some(SamplingEvent::Failed { error, .. }) => Outcome::Failed {
            kind: error.kind,
            retryable: error.is_retryable,
            has_error_code: error.error_code.is_some(),
        },
        other => panic!("expected a terminal event, got {other:?}"),
    }
}

async fn assert_fixture_byte_boundary(backend: FixtureBackend, name: &str, body: &'static str) {
    let (addr, shutdown) = spawn_fixture_server(backend, body).await;
    let whole = run_fixture(addr, backend, "whole").await;
    let byte_at_a_time = run_fixture(addr, backend, "byte").await;
    let _ = shutdown.send(());
    assert_eq!(
        whole, byte_at_a_time,
        "{backend:?} fixture {name}: 1-byte chunking must not change the decoded result"
    );
}

/// A refusal-bearing Responses fixture completes as a refusal-class stop with the
/// refusal text visible, never as an empty turn the caller would resample.
#[tokio::test]
async fn responses_refusal_fixture_reports_refusal_text() {
    let body = include_str!("fixtures/responses/refusal.sse");
    let (addr, shutdown) = spawn_fixture_server(FixtureBackend::Responses, body).await;
    let outcome = run_fixture(addr, FixtureBackend::Responses, "whole").await;
    let _ = shutdown.send(());
    let Outcome::Completed(projection) = outcome else {
        panic!("the refusal fixture must complete, got {outcome:?}");
    };
    assert_eq!(
        projection.stop_reason,
        Some(StopReason::ContentFilter),
        "an incomplete content_filter response is a refusal-class stop"
    );
    assert_eq!(
        projection.text, "I can't help with that.",
        "the refusal content part must reach the assistant text"
    );
}

/// The byte-boundary property: every raw provider fixture decodes identically
/// whether it arrives whole or one byte at a time.
#[tokio::test]
async fn byte_boundary_matches_whole_body_for_every_fixture() {
    for (name, body) in MESSAGES_FIXTURES {
        assert_fixture_byte_boundary(FixtureBackend::Messages, name, body).await;
    }
    for (name, body) in RESPONSES_FIXTURES {
        assert_fixture_byte_boundary(FixtureBackend::Responses, name, body).await;
    }
}

/// The corpus is complete: 8 Messages and 11 Responses raw provider fixtures, each
/// holding real `event:` lines and no credential.
#[test]
fn fixture_corpus_is_complete_and_credential_free() {
    assert_eq!(MESSAGES_FIXTURES.len(), 8);
    assert_eq!(RESPONSES_FIXTURES.len(), 11);
    for (name, body) in MESSAGES_FIXTURES.iter().chain(RESPONSES_FIXTURES) {
        assert!(
            body.contains("event:"),
            "{name}: provider event names must be retained"
        );
        assert!(
            !body.contains("test-key") && !body.contains("Bearer "),
            "{name}: fixtures must never carry a credential"
        );
    }
    // Responses fixtures keep the mock's `[DONE]` line to prove it is skipped.
    for (name, body) in RESPONSES_FIXTURES {
        if *name != "failed"
            && *name != "unparseable_arguments"
            && *name != "refusal"
            && *name != "incomplete_max_output_tokens"
            && *name != "incomplete_content_filter"
        {
            assert!(
                body.contains("[DONE]"),
                "{name}: [DONE] must be proven skippable"
            );
        }
    }
}
