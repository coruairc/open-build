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
    #[allow(dead_code)] // fields are read by consumers that match the raw payload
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
pub(crate) fn decode_responses_event(_data: &str) -> Result<Vec<DecodedResponsesEvent>> {
    // RED stub: implemented in the GREEN phase.
    Ok(Vec::new())
}

/// Decode one terminal Responses frame through the tolerant shadow.
pub(crate) fn decode_terminal_responses_event(_value: Value) -> Result<Vec<DecodedResponsesEvent>> {
    // RED stub: implemented in the GREEN phase.
    Ok(Vec::new())
}

/// Decode one Anthropic Messages SSE `data` frame.
pub(crate) fn decode_message_event(_data: &str) -> Result<DecodedMessageEvent> {
    // RED stub: implemented in the GREEN phase.
    Ok(DecodedMessageEvent::Skip {
        event_type: String::new(),
        why: "stub",
    })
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
}
