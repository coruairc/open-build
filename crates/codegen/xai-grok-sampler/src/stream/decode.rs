//! Pure, per-event tolerant decoders for Messages and Responses SSE data frames.
//!
//! Envelope first: parse the frame's JSON, dispatch on the event `type` string, then
//! typed-parse known events. Unknown non-terminal events are skipped; malformed JSON
//! stays a fatal non-retryable [`SamplingError::Serialization`]. Terminal Responses
//! events are decoded through a tolerant shadow so one unknown output item can never
//! discard a completed turn.

use serde_json::Value;

use xai_grok_sampling_types::{Result, SamplingError, messages, rs};

/// One decoded Responses SSE data frame.
#[derive(Debug)]
pub(crate) enum DecodedResponsesEvent {
    /// A fully typed event.
    Event(rs::ResponseStreamEvent),
    /// An output item the pinned `OutputItem` enum cannot model, retained raw.
    UnknownOutputItem {
        item_id: Option<String>,
        output_index: Option<u32>,
        item: Value,
    },
    /// A frame that carries no usable typed event.
    Skip {
        event_type: String,
        why: &'static str,
    },
}

/// The item type of a decoded Responses event stream.
///
/// The pinned event enum is closed, so an unknown output item cannot travel inside
/// [`rs::ResponseStreamEvent`]; it rides alongside it as a sibling stream item.
#[derive(Debug, Clone)]
pub enum ResponsesStreamItem {
    /// A fully typed event.
    Event(rs::ResponseStreamEvent),
    /// An output item the pinned enum cannot model, retained raw for replay.
    UnknownOutputItem {
        item_id: Option<String>,
        output_index: Option<u32>,
        item: Value,
    },
}

/// One decoded Anthropic Messages SSE data frame.
#[derive(Debug)]
pub(crate) enum DecodedMessageEvent {
    /// A fully typed event.
    Event(messages::MessageStreamEvent),
    /// A frame that carries no usable typed event.
    Skip {
        event_type: String,
        why: &'static str,
    },
}

/// Decode one Responses SSE `data` frame into zero or more stream events.
/// A terminal frame yields its unknown-item notices in `output_index` order,
/// immediately followed by the terminal event.
pub(crate) fn decode_responses_event(data: &str) -> Result<Vec<DecodedResponsesEvent>> {
    if is_done_marker(data) {
        return Ok(vec![DecodedResponsesEvent::Skip {
            event_type: "[DONE]".to_owned(),
            why: "chat-completions terminator; skipped outside Chat Completions",
        }]);
    }

    // Malformed JSON is the one fatal case: it cannot be classified at all.
    let value: Value = serde_json::from_str(data).map_err(SamplingError::Serialization)?;
    let event_type = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    match event_type.as_str() {
        "response.completed" | "response.incomplete" | "response.failed" => {
            decode_terminal_responses_event(value)
        }
        _ => match serde_json::from_value::<rs::ResponseStreamEvent>(value) {
            Ok(event) => Ok(vec![DecodedResponsesEvent::Event(event)]),
            Err(_) => Ok(vec![DecodedResponsesEvent::Skip {
                event_type,
                why: "unknown or unmodelled non-terminal event",
            }]),
        },
    }
}

/// Decode a terminal Responses frame through the tolerant shadow.
///
/// The output array is split into known items (left in place for the typed event) and
/// unknown items (returned as raw notices in `output_index` order). Structural defaults
/// keep the terminal fields recoverable even when a provider omits an optional wrapper
/// field; usage, status, incomplete details, and error ride through untouched.
pub(crate) fn decode_terminal_responses_event(
    mut value: Value,
) -> Result<Vec<DecodedResponsesEvent>> {
    let event_type = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    apply_structural_defaults(&mut value, &event_type);

    let mut notices = Vec::new();
    if let Some(response) = value.get_mut("response") {
        // The pinned `rs::Tool` enum is closed too; a hosted-tool entry it cannot model
        // must not fail the terminal frame.
        retain_parseable_tools(response);
        notices = split_output_items(response);
    }

    let raw = value.clone();
    let mut event = serde_json::from_value::<rs::ResponseStreamEvent>(value).map_err(|error| {
        tracing::error!(
            event_type = %event_type,
            %error,
            "Failed to deserialize terminal Responses event"
        );
        SamplingError::Serialization(error)
    })?;
    crate::client::apply_terminal_event_overrides(&mut event, &raw);

    notices.push(DecodedResponsesEvent::Event(event));
    Ok(notices)
}

/// Decode one Anthropic Messages SSE `data` frame.
///
/// Unknown event, content-block, and delta types all fail the typed parse and are
/// skipped; the transform ignores deltas for an index it has no block state for.
pub(crate) fn decode_message_event(data: &str) -> Result<DecodedMessageEvent> {
    if is_done_marker(data) {
        return Ok(DecodedMessageEvent::Skip {
            event_type: "[DONE]".to_owned(),
            why: "chat-completions terminator; skipped outside Chat Completions",
        });
    }

    let value: Value = serde_json::from_str(data).map_err(SamplingError::Serialization)?;
    let event_type = value
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    match serde_json::from_value::<messages::MessageStreamEvent>(value) {
        Ok(event) => Ok(DecodedMessageEvent::Event(event)),
        Err(_) => Ok(DecodedMessageEvent::Skip {
            event_type,
            why: "unknown or unmodelled Messages event, content block, or delta",
        }),
    }
}

/// The Chat Completions terminator is not required on either new backend and must be
/// skipped when a mock or provider sends it.
fn is_done_marker(data: &str) -> bool {
    data.trim() == "[DONE]"
}

/// Fill the required terminal-envelope fields the typed `Response` needs when a provider
/// omits an optional shape. Existing values are never overwritten.
fn apply_structural_defaults(value: &mut Value, event_type: &str) {
    let Some(object) = value.as_object_mut() else {
        return;
    };
    object
        .entry("sequence_number")
        .or_insert_with(|| Value::from(0u64));

    let status = match event_type {
        "response.completed" => Some("completed"),
        "response.incomplete" => Some("incomplete"),
        "response.failed" => Some("failed"),
        _ => None,
    };
    let Some(response) = object.get_mut("response").and_then(Value::as_object_mut) else {
        return;
    };
    response
        .entry("created_at")
        .or_insert_with(|| Value::from(0u64));
    response.entry("id").or_insert_with(|| Value::from(""));
    response.entry("model").or_insert_with(|| Value::from(""));
    response
        .entry("object")
        .or_insert_with(|| Value::from("response"));
    response
        .entry("output")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(status) = status {
        response
            .entry("status")
            .or_insert_with(|| Value::from(status));
    }
}

/// Drop tool entries the pinned `rs::Tool` enum cannot deserialize.
fn retain_parseable_tools(response: &mut Value) {
    let Some(tools) = response.get_mut("tools").and_then(Value::as_array_mut) else {
        return;
    };
    tools.retain(|tool| serde_json::from_value::<rs::Tool>(tool.clone()).is_ok());
}

/// Split `response.output` into items the pinned enum models (left in place) and raw
/// unknown items (returned as notices in `output_index` order).
fn split_output_items(response: &mut Value) -> Vec<DecodedResponsesEvent> {
    let mut notices = Vec::new();
    let Some(output) = response.get_mut("output").and_then(Value::as_array_mut) else {
        return notices;
    };

    let mut kept = Vec::with_capacity(output.len());
    for (index, raw) in std::mem::take(output).into_iter().enumerate() {
        match serde_json::from_value::<rs::OutputItem>(raw.clone()) {
            Ok(_) => kept.push(raw),
            Err(_) => {
                let item_id = raw.get("id").and_then(Value::as_str).map(str::to_owned);
                notices.push(DecodedResponsesEvent::UnknownOutputItem {
                    item_id,
                    output_index: u32::try_from(index).ok(),
                    item: raw,
                });
            }
        }
    }
    *output = kept;
    notices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_non_terminal_event_is_skipped() {
        let decoded = decode_responses_event(
            r#"{"type":"response.future.event","sequence_number":1,"payload":{}}"#,
        )
        .expect("the envelope parses");
        assert!(
            matches!(decoded.as_slice(), [DecodedResponsesEvent::Skip { .. }]),
            "an unknown non-terminal event must be skipped, got {decoded:?}"
        );
    }

    #[test]
    fn malformed_json_is_fatal() {
        let err = decode_responses_event(r#"{"type":"response.output_text.delta""#)
            .expect_err("a malformed frame is fatal");
        assert!(
            matches!(err, SamplingError::Serialization(_)),
            "malformed JSON must stay a fatal Serialization error, got {err:?}"
        );

        let err = decode_message_event("not json")
            .err()
            .expect("a malformed frame is fatal");
        assert!(
            matches!(err, SamplingError::Serialization(_)),
            "malformed JSON must stay a fatal Serialization error, got {err:?}"
        );
    }

    #[test]
    fn done_marker_is_skipped_outside_chat() {
        let decoded = decode_responses_event("[DONE]").expect("the frame decodes");
        assert!(
            matches!(decoded.as_slice(), [DecodedResponsesEvent::Skip { .. }]),
            "a literal [DONE] must be skipped, not required and not fatal, got {decoded:?}"
        );

        let decoded = decode_message_event("[DONE]").expect("the frame decodes");
        assert!(
            matches!(decoded, DecodedMessageEvent::Skip { .. }),
            "a literal [DONE] must be skipped, not required and not fatal, got {decoded:?}"
        );
    }

    #[test]
    fn unknown_message_block_and_delta_are_skipped() {
        for data in [
            r#"{"type":"future_message_event","payload":{}}"#,
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"future_block"}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"future_delta"}}"#,
        ] {
            let decoded = decode_message_event(data).expect("the envelope parses");
            assert!(
                matches!(decoded, DecodedMessageEvent::Skip { .. }),
                "{data} must be skipped, got {decoded:?}"
            );
        }
    }

    #[test]
    fn known_event_with_unparseable_payload_is_skipped() {
        let decoded =
            decode_message_event(r#"{"type":"message_delta","usage":{"output_tokens":1}}"#)
                .expect("the envelope parses");
        assert!(
            matches!(decoded, DecodedMessageEvent::Skip { .. }),
            "a known event missing its required payload must be skipped, got {decoded:?}"
        );
    }

    #[test]
    fn terminal_unknown_item_notice_precedes_the_event() {
        let decoded = decode_terminal_responses_event(serde_json::json!({
            "type": "response.completed",
            "sequence_number": 3,
            "response": {
                "id": "resp_1",
                "model": "test-model",
                "status": "completed",
                "output": [
                    {"type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
                     "content": [{"type": "output_text", "text": "hello", "annotations": []}]},
                    {"type": "future_output_item", "id": "future_1", "payload": {"x": 1}}
                ]
            }
        }))
        .expect("the terminal frame decodes");

        assert!(
            matches!(
                decoded.as_slice(),
                [
                    DecodedResponsesEvent::UnknownOutputItem {
                        output_index: Some(1),
                        ..
                    },
                    DecodedResponsesEvent::Event(rs::ResponseStreamEvent::ResponseCompleted(_))
                ]
            ),
            "the unknown item notice must precede the terminal event in output_index order, got {decoded:?}"
        );
    }
}
