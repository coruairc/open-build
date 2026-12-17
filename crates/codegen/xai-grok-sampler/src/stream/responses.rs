//! Layer-2 stream transform for the OpenAI Responses API.
//!
//! Consumes a raw `rs::ResponseStreamEvent` stream and produces [`SamplingEvent`]s.
//! Pure: no I/O, no shell coupling.

use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use futures_util::stream::{BoxStream, Stream};

use xai_grok_sampling_types::{
    ConversationItem, ConversationResponse, ResponseModelMetadata, SamplingError, StopReason,
    TokenUsage, messages as messages_types, rs,
};

use crate::doom_loop_recovery::FailedResponseCapture;
use crate::events::{SamplingChannel, SamplingErrorInfo, SamplingEvent};
use crate::metrics::InferenceLatencyStats;
use crate::stream::decode::ResponsesStreamItem;
use crate::types::RequestId;

/// Wire values of `incomplete_details.reason` on an `Incomplete` response.
/// The xAI server emits the three `max_*` values; `content_filter` is OpenAI vocabulary, kept for spec compatibility.
const INCOMPLETE_REASON_CONTENT_FILTER: &str = "content_filter";
const INCOMPLETE_REASON_MAX_OUTPUT_TOKENS: &str = "max_output_tokens";
/// The model's context window was exhausted mid-generation (xAI extension).
const INCOMPLETE_REASON_MAX_PROMPT_TOKENS: &str = "max_prompt_tokens";
/// A server-side time limit cut generation short (xAI extension).
const INCOMPLETE_REASON_MAX_TIME_LIMIT: &str = "max_time_limit";

/// Validate a finished tool-call argument payload at the backend's authoritative point.
///
/// Empty arguments are the zero-arg convention and stay valid; anything else must parse
/// as JSON or the turn fails before a tool call can execute. The returned error is
/// [`SamplingError::Serialization`], which is non-retryable.
fn validate_finished_tool_arguments(arguments: &str) -> std::result::Result<(), SamplingError> {
    if arguments.is_empty() {
        return Ok(());
    }
    serde_json::from_str::<serde::de::IgnoredAny>(arguments)
        .map(|_| ())
        .map_err(SamplingError::Serialization)
}

/// Returns whether a Responses API event reflects real model progress rather than a liveness-only heartbeat or status transition.
pub(crate) fn responses_event_has_meaningful_content(event: &rs::ResponseStreamEvent) -> bool {
    use rs::ResponseStreamEvent;

    match event {
        ResponseStreamEvent::ResponseCreated(_)
        | ResponseStreamEvent::ResponseInProgress(_)
        | ResponseStreamEvent::ResponseQueued(_) => false,
        ResponseStreamEvent::ResponseOutputTextDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseOutputTextDone(event) => !event.text.is_empty(),
        ResponseStreamEvent::ResponseRefusalDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseRefusalDone(event) => !event.refusal.is_empty(),
        ResponseStreamEvent::ResponseFunctionCallArgumentsDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseFunctionCallArgumentsDone(event) => {
            !event.arguments.is_empty() || event.name.as_ref().is_some_and(|name| !name.is_empty())
        }
        ResponseStreamEvent::ResponseReasoningSummaryTextDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseReasoningSummaryTextDone(event) => !event.text.is_empty(),
        ResponseStreamEvent::ResponseReasoningTextDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseReasoningTextDone(event) => !event.text.is_empty(),
        ResponseStreamEvent::ResponseMCPCallArgumentsDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseMCPCallArgumentsDone(event) => !event.arguments.is_empty(),
        ResponseStreamEvent::ResponseCodeInterpreterCallCodeDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseCodeInterpreterCallCodeDone(event) => !event.code.is_empty(),
        ResponseStreamEvent::ResponseCustomToolCallInputDelta(event) => !event.delta.is_empty(),
        ResponseStreamEvent::ResponseCustomToolCallInputDone(event) => !event.input.is_empty(),
        ResponseStreamEvent::ResponseFailed(event) => {
            !event.response.output.is_empty()
                || event
                    .response
                    .usage
                    .as_ref()
                    .is_some_and(|usage| usage.output_tokens > 0)
        }
        ResponseStreamEvent::ResponseCompleted(_)
        | ResponseStreamEvent::ResponseIncomplete(_)
        | ResponseStreamEvent::ResponseOutputItemAdded(_)
        | ResponseStreamEvent::ResponseOutputItemDone(_)
        | ResponseStreamEvent::ResponseContentPartAdded(_)
        | ResponseStreamEvent::ResponseContentPartDone(_)
        | ResponseStreamEvent::ResponseFileSearchCallInProgress(_)
        | ResponseStreamEvent::ResponseFileSearchCallSearching(_)
        | ResponseStreamEvent::ResponseFileSearchCallCompleted(_)
        | ResponseStreamEvent::ResponseWebSearchCallInProgress(_)
        | ResponseStreamEvent::ResponseWebSearchCallSearching(_)
        | ResponseStreamEvent::ResponseWebSearchCallCompleted(_)
        | ResponseStreamEvent::ResponseReasoningSummaryPartAdded(_)
        | ResponseStreamEvent::ResponseReasoningSummaryPartDone(_)
        | ResponseStreamEvent::ResponseImageGenerationCallCompleted(_)
        | ResponseStreamEvent::ResponseImageGenerationCallGenerating(_)
        | ResponseStreamEvent::ResponseImageGenerationCallInProgress(_)
        | ResponseStreamEvent::ResponseImageGenerationCallPartialImage(_)
        | ResponseStreamEvent::ResponseMCPCallCompleted(_)
        | ResponseStreamEvent::ResponseMCPCallFailed(_)
        | ResponseStreamEvent::ResponseMCPCallInProgress(_)
        | ResponseStreamEvent::ResponseMCPListToolsCompleted(_)
        | ResponseStreamEvent::ResponseMCPListToolsFailed(_)
        | ResponseStreamEvent::ResponseMCPListToolsInProgress(_)
        | ResponseStreamEvent::ResponseCodeInterpreterCallInProgress(_)
        | ResponseStreamEvent::ResponseCodeInterpreterCallInterpreting(_)
        | ResponseStreamEvent::ResponseCodeInterpreterCallCompleted(_)
        | ResponseStreamEvent::ResponseOutputTextAnnotationAdded(_)
        | ResponseStreamEvent::ResponseError(_) => true,
    }
}

pub(crate) fn responses_event_may_have_output(event: &rs::ResponseStreamEvent) -> bool {
    !matches!(event, rs::ResponseStreamEvent::ResponseError(_))
        && responses_event_has_meaningful_content(event)
}

/// Copy everything the Doom-loop capture needs out of a frame.
/// Any frame that names tool activity or compaction state vetoes the replay, since reasoning must never be retried without the item it is bound to.
fn observe_for_recovery(capture: &FailedResponseCapture, event: &rs::ResponseStreamEvent) {
    use rs::ResponseStreamEvent as Event;
    if !capture.is_armed() {
        return;
    }
    match event {
        Event::ResponseOutputTextDelta(text) => capture.record_output_delta(
            text.output_index,
            text.content_index,
            text.item_id.clone(),
            &text.delta,
        ),
        Event::ResponseOutputTextDone(text) => capture.record_output_done(
            text.output_index,
            text.content_index,
            text.item_id.clone(),
            text.text.clone(),
        ),
        Event::ResponseReasoningTextDelta(reasoning) => capture.record_reasoning_delta(
            reasoning.output_index,
            reasoning.content_index,
            reasoning.item_id.clone(),
            &reasoning.delta,
        ),
        Event::ResponseReasoningTextDone(reasoning) => capture.record_reasoning_done(
            reasoning.output_index,
            reasoning.content_index,
            reasoning.item_id.clone(),
            reasoning.text.clone(),
        ),
        Event::ResponseReasoningSummaryTextDelta(summary) => capture
            .record_reasoning_summary_delta(
                summary.output_index,
                summary.summary_index,
                summary.item_id.clone(),
                &summary.delta,
            ),
        Event::ResponseReasoningSummaryTextDone(summary) => capture.record_reasoning_summary_done(
            summary.output_index,
            summary.summary_index,
            summary.item_id.clone(),
            summary.text.clone(),
        ),
        Event::ResponseOutputItemAdded(added) => capture.record_item_start(&added.item),
        Event::ResponseOutputItemDone(done) => {
            capture.record_output_item(done.output_index, &done.item);
        }
        Event::ResponseCompleted(completed) => {
            capture.record_terminal_output(&completed.response.output);
        }
        Event::ResponseIncomplete(incomplete) => {
            capture.record_terminal_output(&incomplete.response.output);
        }
        // Frames that only name in-flight tool work
        // The item they belong to may never complete on this attempt, so the frame itself is the notice that a call was in flight
        Event::ResponseFunctionCallArgumentsDelta(_)
        | Event::ResponseFunctionCallArgumentsDone(_)
        | Event::ResponseCustomToolCallInputDelta(_)
        | Event::ResponseCustomToolCallInputDone(_)
        | Event::ResponseCodeInterpreterCallCodeDelta(_)
        | Event::ResponseCodeInterpreterCallCodeDone(_)
        | Event::ResponseCodeInterpreterCallInProgress(_)
        | Event::ResponseCodeInterpreterCallInterpreting(_)
        | Event::ResponseCodeInterpreterCallCompleted(_)
        | Event::ResponseFileSearchCallInProgress(_)
        | Event::ResponseFileSearchCallSearching(_)
        | Event::ResponseFileSearchCallCompleted(_)
        | Event::ResponseWebSearchCallInProgress(_)
        | Event::ResponseWebSearchCallSearching(_)
        | Event::ResponseWebSearchCallCompleted(_)
        | Event::ResponseImageGenerationCallInProgress(_)
        | Event::ResponseImageGenerationCallGenerating(_)
        | Event::ResponseImageGenerationCallCompleted(_)
        | Event::ResponseMCPCallInProgress(_)
        | Event::ResponseMCPCallCompleted(_)
        | Event::ResponseMCPCallFailed(_)
        | Event::ResponseMCPCallArgumentsDelta(_)
        | Event::ResponseMCPCallArgumentsDone(_) => capture.record_unreplayable(),
        _ => {}
    }
}

/// Transform a raw Responses API event stream into a stream of [`SamplingEvent`]s.
/// `None` (check disabled) leaves the response untouched.
pub fn stream_responses<'a>(
    raw_stream: BoxStream<'a, Result<ResponsesStreamItem, SamplingError>>,
    model_metadata: Option<ResponseModelMetadata>,
    request_id: RequestId,
    idle_timeout: Duration,
    doom_loop: Option<crate::doom_loop::DoomLoopSignalCollector>,
) -> impl Stream<Item = SamplingEvent> + Send + 'a {
    stream_responses_tracked(
        raw_stream,
        model_metadata,
        request_id,
        idle_timeout,
        doom_loop,
        Arc::new(AtomicBool::new(false)),
        FailedResponseCapture::default(),
    )
}

pub(crate) fn stream_responses_tracked<'a>(
    raw_stream: BoxStream<'a, Result<ResponsesStreamItem, SamplingError>>,
    model_metadata: Option<ResponseModelMetadata>,
    request_id: RequestId,
    idle_timeout: Duration,
    doom_loop: Option<crate::doom_loop::DoomLoopSignalCollector>,
    output_observed: Arc<AtomicBool>,
    failed_response: FailedResponseCapture,
) -> impl Stream<Item = SamplingEvent> + Send + 'a {
    async_stream::stream! {
        use rs::{ResponseStreamEvent, Status};

        let decode_region = crate::span_timing::Region::from_span(tracing::info_span!(
            "sampling.stream_decode",
            ttft_ms = tracing::field::Empty,
            ttlb_ms = tracing::field::Empty,
            output_tokens = tracing::field::Empty,
            chunk_count = tracing::field::Empty,
        ));
        let stream_start = Instant::now();
        let mut chunk_timestamps: Vec<Instant> = Vec::new();

        yield SamplingEvent::StreamStarted {
            request_id: request_id.clone(),
            timestamp_ms: chrono::Utc::now().timestamp_millis(),
        };

        if let Some(metadata) = model_metadata {
            yield SamplingEvent::ModelMetadata {
                request_id: request_id.clone(),
                metadata,
            };
        }

        let mut final_response: Option<rs::Response> = None;
        let mut chunk_index: u64 = 0;
        let mut message_chunk_count: u64 = 0;
        let mut first_token_emitted = false;
        let mut reasoning_acc = String::new();
        // Streamed text, kept so a terminal frame that omits the message body cannot discard it.
        let mut text_acc = String::new();
        // Streamed refusal text; a refusal is assistant-authored output and a
        // deterministic stop, so it must reach the response instead of an empty turn.
        let mut refusal_acc = String::new();
        // Unknown terminal output items, retained raw in `output_index` order for replay.
        let mut opaque_items: Vec<(Option<u32>, serde_json::Value)> = Vec::new();
        let mut last_content_chunk_at = Instant::now();

        // Tool-call identity is the function-call item id: `response.output_item.added`
        // and `function_call_arguments.delta` both name it. `output_index` counts every
        // output item (reasoning, messages, calls), so it only orders display indices.
        let mut tool_index_by_item_id: BTreeMap<String, u32> = BTreeMap::new();
        let mut tool_index_by_output_index: BTreeMap<u32, u32> = BTreeMap::new();
        let mut next_tool_index: u32 = 0;

        let mut stream = raw_stream;
        loop {
            let event_result = match tokio::time::timeout(idle_timeout, stream.next()).await {
                Ok(Some(event_result)) => event_result,
                Ok(None) => break,
                Err(_elapsed) => {
                    let err = SamplingError::IdleTimeout {
                        elapsed_secs: idle_timeout.as_secs(),
                    };
                    yield SamplingEvent::Failed {
                        request_id: request_id.clone(),
                        error: SamplingErrorInfo::from(&err),
                    };
                    return;
                }
            };

            let event = match event_result {
                Ok(ResponsesStreamItem::Event(event)) => event,
                Ok(ResponsesStreamItem::UnknownOutputItem {
                    item_id,
                    output_index,
                    item,
                }) => {
                    // The item is real model output, but the pinned enum cannot type it.
                    // Retain it raw and replay it only on the Responses wire.
                    output_observed.store(true, Ordering::Relaxed);
                    tracing::debug!(
                        request_id = %request_id,
                        item_id = item_id.as_deref().unwrap_or_default(),
                        ?output_index,
                        "retaining unknown Responses output item"
                    );
                    opaque_items.push((output_index, item));
                    continue;
                }
                Err(err) => {
                    yield SamplingEvent::Failed {
                        request_id: request_id.clone(),
                        error: SamplingErrorInfo::from(&err),
                    };
                    return;
                }
            };

            if responses_event_may_have_output(&event) {
                output_observed.store(true, Ordering::Relaxed);
            }

            // A confident midstream signal aborts the attempt immediately.
            // Terminal frames are processed so their complete response items remain available to the retry loop
            // `drive_l2` rejects the completed response before it can be accepted
            let is_terminal_response = matches!(
                &event,
                ResponseStreamEvent::ResponseCompleted(_)
                    | ResponseStreamEvent::ResponseIncomplete(_)
            );
            // Observation happens before the abort gate so the aborting frame lands in the capture like any other
            // The attempt is discarded either way, so nothing here reaches downstream consumers
            observe_for_recovery(&failed_response, &event);

            if !is_terminal_response
                && let Some(triggers) = doom_loop.as_ref().and_then(|c| c.abort_triggers())
            {
                let all_triggers = doom_loop
                    .as_ref()
                    .map(|collector| {
                        collector
                            .take()
                            .into_iter()
                            .map(|signal| signal.raw)
                            .collect()
                    })
                    .unwrap_or_default();
                yield SamplingEvent::DoomLoopSignals {
                    request_id: request_id.clone(),
                    triggers: all_triggers,
                };
                let err = SamplingError::DoomLoopDetected {
                    triggers,
                    aborted_at_chunk: Some(chunk_index),
                };
                yield SamplingEvent::Failed {
                    request_id: request_id.clone(),
                    error: SamplingErrorInfo::from(&err),
                };
                return;
            }

            let event_has_content = responses_event_has_meaningful_content(&event);

            // Track whether ResponseIncomplete should break the loop after the content-aware idle check below
            let mut should_break = false;

            match event {
                ResponseStreamEvent::ResponseOutputTextDelta(text_delta_event) => {
                    let delta = text_delta_event.delta;
                    if !delta.is_empty() {
                        if !first_token_emitted {
                            first_token_emitted = true;
                            yield SamplingEvent::FirstToken {
                                request_id: request_id.clone(),
                            };
                        }
                        chunk_timestamps.push(Instant::now());
                        chunk_index += 1;
                        message_chunk_count += 1;
                        text_acc.push_str(&delta);
                        yield SamplingEvent::ChannelToken {
                            request_id: request_id.clone(),
                            channel: SamplingChannel::Text,
                            text: delta,
                            chunk_index,
                        };
                    }
                }

                // A refusal is user-visible assistant output; stream it on the text
                // channel like `output_text` so the user sees the model's refusal.
                ResponseStreamEvent::ResponseRefusalDelta(refusal_delta_event) => {
                    let delta = refusal_delta_event.delta;
                    if !delta.is_empty() {
                        if !first_token_emitted {
                            first_token_emitted = true;
                            yield SamplingEvent::FirstToken {
                                request_id: request_id.clone(),
                            };
                        }
                        chunk_timestamps.push(Instant::now());
                        chunk_index += 1;
                        message_chunk_count += 1;
                        text_acc.push_str(&delta);
                        refusal_acc.push_str(&delta);
                        yield SamplingEvent::ChannelToken {
                            request_id: request_id.clone(),
                            channel: SamplingChannel::Text,
                            text: delta,
                            chunk_index,
                        };
                    }
                }

                // The finalizer carries the full refusal. Stream any suffix the
                // deltas did not cover, then adopt the final text so the live
                // stream and the completed response agree.
                ResponseStreamEvent::ResponseRefusalDone(done_event) => {
                    let done_refusal = done_event.refusal;
                    if !done_refusal.is_empty() && done_refusal.len() >= refusal_acc.len() {
                        if let Some(suffix) = done_refusal.strip_prefix(refusal_acc.as_str())
                            && !suffix.is_empty()
                        {
                            let suffix = suffix.to_string();
                            if !first_token_emitted {
                                first_token_emitted = true;
                                yield SamplingEvent::FirstToken {
                                    request_id: request_id.clone(),
                                };
                            }
                            chunk_timestamps.push(Instant::now());
                            chunk_index += 1;
                            message_chunk_count += 1;
                            text_acc.push_str(&suffix);
                            yield SamplingEvent::ChannelToken {
                                request_id: request_id.clone(),
                                channel: SamplingChannel::Text,
                                text: suffix,
                                chunk_index,
                            };
                        } else if text_acc == refusal_acc {
                            // Divergent final text: replace the accumulator so the
                            // completed response carries the authoritative refusal.
                            text_acc.clone_from(&done_refusal);
                        }
                        refusal_acc = done_refusal;
                    }
                }

                ResponseStreamEvent::ResponseReasoningSummaryTextDelta(summary_event) => {
                    let delta = summary_event.delta;
                    if !delta.is_empty() {
                        if !first_token_emitted {
                            first_token_emitted = true;
                            yield SamplingEvent::FirstToken {
                                request_id: request_id.clone(),
                            };
                        }
                        chunk_index += 1;
                        yield SamplingEvent::ChannelToken {
                            request_id: request_id.clone(),
                            channel: SamplingChannel::Reasoning,
                            text: delta,
                            chunk_index,
                        };
                    }
                }

                ResponseStreamEvent::ResponseReasoningTextDelta(reasoning_event) => {
                    let delta = reasoning_event.delta;
                    if !delta.is_empty() {
                        if !first_token_emitted {
                            first_token_emitted = true;
                            yield SamplingEvent::FirstToken {
                                request_id: request_id.clone(),
                            };
                        }
                        chunk_index += 1;
                        reasoning_acc.push_str(&delta);
                        yield SamplingEvent::ChannelToken {
                            request_id: request_id.clone(),
                            channel: SamplingChannel::Reasoning,
                            text: delta,
                            chunk_index,
                        };
                    }
                }

                // Start of a Responses FunctionCall: emit the initial id and name, and remember
                // the item-id (authoritative) and output-index (ordering fallback) mappings.
                ResponseStreamEvent::ResponseOutputItemAdded(added_event) => {
                    if let rs::OutputItem::FunctionCall(fc) = added_event.item {
                        let tool_index = next_tool_index;
                        next_tool_index += 1;
                        tool_index_by_output_index.insert(added_event.output_index, tool_index);
                        if let Some(item_id) = fc.id {
                            tool_index_by_item_id.insert(item_id, tool_index);
                        }

                        yield SamplingEvent::ToolCallDelta {
                            request_id: request_id.clone(),
                            tool_index,
                            id: Some(fc.call_id),
                            name: Some(fc.name),
                            arguments_delta: None,
                        };
                    }
                }

                // Continuation chunk for a streaming FunctionCall's args.
                // The delta is dropped silently when no preceding OutputItemAdded named its item.
                ResponseStreamEvent::ResponseFunctionCallArgumentsDelta(args_event) => {
                    let delta = args_event.delta;
                    let tool_index = tool_index_by_item_id
                        .get(&args_event.item_id)
                        .copied()
                        .or_else(|| {
                            tool_index_by_output_index
                                .get(&args_event.output_index)
                                .copied()
                        });
                    if !delta.is_empty()
                        && let Some(tool_index) = tool_index
                    {
                        yield SamplingEvent::ToolCallDelta {
                            request_id: request_id.clone(),
                            tool_index,
                            id: None,
                            name: None,
                            arguments_delta: Some(delta),
                        };
                    }
                }

                // The authoritative finished arguments for one function call.
                ResponseStreamEvent::ResponseFunctionCallArgumentsDone(done_event) => {
                    if let Err(error) =
                        validate_finished_tool_arguments(&done_event.arguments)
                    {
                        yield SamplingEvent::Failed {
                            request_id: request_id.clone(),
                            error: SamplingErrorInfo::from(&error),
                        };
                        return;
                    }
                }

                ResponseStreamEvent::ResponseCompleted(completed_event) => {
                    final_response = Some(completed_event.response);
                }

                ResponseStreamEvent::ResponseIncomplete(incomplete_event) => {
                    final_response = Some(incomplete_event.response);
                    should_break = true;
                }

                ResponseStreamEvent::ResponseFailed(failed_event) => {
                    let response = failed_event.response;
                    let error_message = response
                        .error
                        .as_ref()
                        .map(|e| format!("{}: {}", e.code, e.message))
                        .unwrap_or_else(|| "Response failed with unknown error".to_string());
                    let err = SamplingError::Api {
                        status: reqwest::StatusCode::INTERNAL_SERVER_ERROR,
                        message: error_message,
                        model_metadata: None,
                        retry_after_secs: None,
                        should_retry: None,
                        error_code: response
                            .error
                            .as_ref()
                            .map(|e| xai_grok_sampling_types::ApiErrorCode::parse(&e.code)),
                    };
                    yield SamplingEvent::Failed {
                        request_id: request_id.clone(),
                        error: SamplingErrorInfo::from(&err),
                    };
                    return;
                }

                ResponseStreamEvent::ResponseError(error_event) => {
                    let error_message = format!(
                        "{}: {}",
                        error_event.code.as_deref().unwrap_or("error"),
                        error_event.message
                    );
                    let err = SamplingError::Api {
                        status: reqwest::StatusCode::INTERNAL_SERVER_ERROR,
                        message: error_message,
                        model_metadata: None,
                        retry_after_secs: None,
                        should_retry: None,
                        // The wire code, absent when the event carried none.
                        error_code: error_event
                            .code
                            .as_deref()
                            .map(xai_grok_sampling_types::ApiErrorCode::parse),
                    };
                    yield SamplingEvent::Failed {
                        request_id: request_id.clone(),
                        error: SamplingErrorInfo::from(&err),
                    };
                    return;
                }

                // ── Backend-hosted tool lifecycle events ────────────
                // These tools are executed server-side by the agentic sampler
                // We emit progress events so the shell/pager can show status to the user

                // Web search
                ResponseStreamEvent::ResponseWebSearchCallInProgress(ev) => {
                    yield SamplingEvent::BackendToolCallStarted {
                        request_id: request_id.clone(),
                        call_id: ev.item_id.clone(),
                        name: "web_search".to_string(),
                    };
                }
                // Completed/Searching carry no data; the real payload arrives via ResponseOutputItemDone(WebSearchCall) below
                ResponseStreamEvent::ResponseWebSearchCallCompleted(_)
                | ResponseStreamEvent::ResponseWebSearchCallSearching(_) => {}

                // Code interpreter runs server-side, like web/x search
                // The shell renders that as a client `tool_use` and `user` `tool_result` split grok has no HostedTool::CodeInterpreter, so these events never arrive under the current hosted-tool set
                // The started event fires on InProgress; the full payload (code and outputs) rides ResponseOutputItemDone(CodeInterpreterCall) below
                ResponseStreamEvent::ResponseCodeInterpreterCallInProgress(ev) => {
                    yield SamplingEvent::BackendToolCallStarted {
                        request_id: request_id.clone(),
                        call_id: ev.item_id.clone(),
                        name: "code_interpreter".to_string(),
                    };
                }
                // Interpreting/Completed carry no payload; the result arrives via ResponseOutputItemDone(CodeInterpreterCall) below
                ResponseStreamEvent::ResponseCodeInterpreterCallInterpreting(_)
                | ResponseStreamEvent::ResponseCodeInterpreterCallCompleted(_) => {}

                // OutputItemDone carries the full result for backend tools.
                // For WebSearchCall this includes the query and source URLs.
                // For CustomToolCall this includes x_search results.
                ResponseStreamEvent::ResponseOutputItemDone(done_event) => {
                    match &done_event.item {
                        // The done item carries the authoritative finished arguments.
                        rs::OutputItem::FunctionCall(fc) => {
                            if let Err(error) =
                                validate_finished_tool_arguments(&fc.arguments)
                            {
                                yield SamplingEvent::Failed {
                                    request_id: request_id.clone(),
                                    error: SamplingErrorInfo::from(&error),
                                };
                                return;
                            }
                        }
                        rs::OutputItem::WebSearchCall(ws) => {
                            let result = serde_json::to_value(ws).ok();
                            yield SamplingEvent::BackendToolCallCompleted {
                                request_id: request_id.clone(),
                                call_id: ws.id.clone(),
                                name: "web_search".to_string(),
                                result,
                            };
                        }
                        // X search results arrive as CustomToolCall with names like x_keyword_search, x_semantic_search, etc
                        // Use "x_search" consistently (matching the Started event)
                        // The specific sub-type is in the serialized result payload and extracted by the pager from raw_output.name
                        rs::OutputItem::CustomToolCall(ct) => {
                            let result = serde_json::to_value(ct).ok();
                            yield SamplingEvent::BackendToolCallCompleted {
                                request_id: request_id.clone(),
                                call_id: ct.id.clone(),
                                name: "x_search".to_string(),
                                result,
                            };
                        }
                        // Code interpreter: the full call (code and outputs) rides the done item
                        // The completed event uses the shared "code_interpreter" name (matching the Started event)
                        rs::OutputItem::CodeInterpreterCall(ci) => {
                            let result = serde_json::to_value(ci).ok();
                            yield SamplingEvent::BackendToolCallCompleted {
                                request_id: request_id.clone(),
                                call_id: ci.id.clone(),
                                name: "code_interpreter".to_string(),
                                result,
                            };
                        }
                        _ => {}
                    }
                }

                // CustomToolCallInputDelta is x_search in-progress streaming.
                // Emit a started event on first delta per item_id.
                ResponseStreamEvent::ResponseCustomToolCallInputDone(ev) => {
                    yield SamplingEvent::BackendToolCallStarted {
                        request_id: request_id.clone(),
                        call_id: ev.item_id.clone(),
                        name: "x_search".to_string(),
                    };
                }

                // A non-delta finalizer carries the full text; use it only when no deltas arrived.
                ResponseStreamEvent::ResponseOutputTextDone(done_event) => {
                    if text_acc.is_empty() && !done_event.text.is_empty() {
                        text_acc = done_event.text;
                    }
                }

                // All other events (intermediate progress, annotations, image gen, file search, etc.) need no action
                _ => {}
            }

            if event_has_content {
                last_content_chunk_at = Instant::now();
            } else if last_content_chunk_at.elapsed() > idle_timeout {
                let err = SamplingError::IdleTimeout {
                    elapsed_secs: idle_timeout.as_secs(),
                };
                yield SamplingEvent::Failed {
                    request_id: request_id.clone(),
                    error: SamplingErrorInfo::from(&err),
                };
                return;
            }

            if should_break {
                break;
            }
        }

        // ── Build the final response ─────────────────────────────────
        let mut response = match final_response {
            Some(r) => r,
            None => {
                let err = SamplingError::Api {
                    status: reqwest::StatusCode::INTERNAL_SERVER_ERROR,
                    message: "No ResponseCompleted or ResponseIncomplete event received from \
                              Responses API"
                        .to_string(),
                    model_metadata: None,
                    retry_after_secs: None,
                    should_retry: None,
                    // Synthesized client-side; no wire envelope to read.
                    error_code: None,
                };
                yield SamplingEvent::Failed {
                    request_id: request_id.clone(),
                    error: SamplingErrorInfo::from(&err),
                };
                return;
            }
        };

        // The terminal output array is authoritative for finished arguments: validate every
        // function call here too, so a provider that omits the streaming done frames still
        // cannot slip an unparseable call into an executable turn.
        for item in &response.output {
            if let rs::OutputItem::FunctionCall(fc) = item
                && let Err(error) = validate_finished_tool_arguments(&fc.arguments)
            {
                yield SamplingEvent::Failed {
                    request_id: request_id.clone(),
                    error: SamplingErrorInfo::from(&error),
                };
                return;
            }
        }

        // Billing fields (`prompt_tokens`, `completion_tokens`, `cached_prompt_tokens`, `reasoning_tokens`) are the cumulative wire values
        // The SSE decoder (`deserialize_response_event`) has already rewritten `u.total_tokens` to `context_details.input + output`
        let usage = response.usage.as_ref().map(|u| TokenUsage {
            prompt_tokens: u.input_tokens,
            completion_tokens: u.output_tokens,
            total_tokens: u.total_tokens,
            reasoning_tokens: u.output_tokens_details.reasoning_tokens,
            cached_prompt_tokens: u.input_tokens_details.cached_tokens,
            cache_creation_prompt_tokens: 0,
        });

        let cost_usd_ticks = response
            .metadata
            .as_mut()
            .and_then(|m| m.remove(crate::client::COST_USD_TICKS_METADATA_KEY))
            .and_then(|s| s.parse::<i64>().ok());

        let status = response.status.clone();
        // Wire reason for an incomplete response (the `INCOMPLETE_REASON_*` values above)
        // It is captured before `response` is consumed below
        let incomplete_reason = response
            .incomplete_details
            .as_ref()
            .map(|d| d.reason.clone());

        // A refusal is assistant-authored text, not an empty turn. The terminal output
        // is authoritative; the streamed refusal text is the fallback when the terminal
        // frame omits the message body. It doubles as `stop_message`, mirroring the
        // Messages backend's `stop_details.explanation`.
        let refusal_text = response
            .output
            .iter()
            .find_map(|item| match item {
                rs::OutputItem::Message(message) => {
                    message.content.iter().find_map(|part| match part {
                        rs::OutputMessageContent::Refusal(refusal)
                            if !refusal.refusal.is_empty() =>
                        {
                            Some(refusal.refusal.clone())
                        }
                        _ => None,
                    })
                }
                _ => None,
            })
            .or_else(|| (!refusal_acc.is_empty()).then(|| refusal_acc.clone()));

        // Convert to ConversationItem(s); patch in accumulated reasoning text as a fallback when the final response lacks `content` or `summary`
        // The streaming deltas may have arrived out of band
        // Splice policy lives in `inject_streaming_reasoning_fallback`.
        // Unknown items were stripped from `response.output`, so pair each kept item with
        // its provider `output_index` before the fallback can insert a synthesized sibling.
        let kept_indices = reconstruct_kept_output_indices(response.output.len(), &opaque_items);
        let indexed = xai_grok_sampling_types::response_to_conversation_items_indexed(
            response,
            &kept_indices,
        );
        let assistant_index = indexed
            .iter()
            .rev()
            .find_map(|(index, item)| {
                matches!(item, ConversationItem::Assistant(_)).then_some(*index)
            })
            .unwrap_or(u32::MAX);
        let mut sibling_indices = indexed
            .iter()
            .filter_map(|(index, item)| {
                (!matches!(item, ConversationItem::Assistant(_))).then_some(*index)
            })
            .collect::<Vec<_>>()
            .into_iter();
        let mut items: Vec<ConversationItem> = indexed.into_iter().map(|(_, item)| item).collect();
        xai_grok_sampling_types::inject_streaming_reasoning_fallback(&mut items, reasoning_acc);

        // Terminal content fallback: a completed frame whose message item carries no text
        // must not discard what was already streamed to the user.
        if !text_acc.is_empty()
            && let Some(ConversationItem::Assistant(assistant)) = items
                .iter_mut()
                .rev()
                .find(|item| matches!(item, ConversationItem::Assistant(_)))
            && assistant.content.is_empty()
        {
            assistant.content = Arc::<str>::from(text_acc);
        }

        // A synthesized reasoning fallback has no provider index; it stays with the assistant.
        let indexed_items: Vec<(u32, ConversationItem)> = items
            .into_iter()
            .map(|item| {
                let index = if matches!(item, ConversationItem::Assistant(_)) {
                    assistant_index
                } else {
                    sibling_indices.next().unwrap_or(assistant_index)
                };
                (index, item)
            })
            .collect();
        // Unknown terminal items merge by provider `output_index` so an item emitted
        // before a reasoning sibling is replayed before it, not clustered in front of
        // the trailing assistant. They replay verbatim only on the Responses wire.
        opaque_items.sort_by(|left, right| {
            left.0.unwrap_or(u32::MAX).cmp(&right.0.unwrap_or(u32::MAX))
        });
        let mut items = merge_opaque_items_by_output_index(indexed_items, opaque_items);

        let has_tool_calls = items.iter().any(|i| match i {
            ConversationItem::Assistant(a) => !a.tool_calls.is_empty(),
            _ => false,
        });

        // The single classification of an Incomplete response: the collapsed [`StopReason`] plus the typed raw reason carried to consumers
        // The Responses wire strings never leave this module; the raw reason reuses the Messages wire strings so the shell speaks one vocabulary
        // Only the strings match: the xAI Messages backend itself reports a context cut as `max_tokens`, and only this mapping splits it
        let incomplete_classification: Option<(StopReason, Option<messages_types::StopReason>)> =
            if matches!(status, Status::Incomplete) {
                Some(match incomplete_reason.as_deref() {
                    // A moderation cut ("content_filter") maps to ContentFilter, not a truncation class
                    // A filter-cut response must never be salvaged and continued by `LengthPolicy`
                    Some(INCOMPLETE_REASON_CONTENT_FILTER) => (StopReason::ContentFilter, None),
                    Some(INCOMPLETE_REASON_MAX_OUTPUT_TOKENS) => (
                        StopReason::Length,
                        Some(messages_types::StopReason::MaxTokens),
                    ),
                    // A prompt-side context cut is its own truncation variant, not output length
                    Some(INCOMPLETE_REASON_MAX_PROMPT_TOKENS) => (
                        StopReason::ContextWindowExceeded,
                        Some(messages_types::StopReason::ModelContextWindowExceeded),
                    ),
                    // A server-side time-limit cut maps to the generic incomplete variant
                    // Log it because the truncation notice the user sees says "output limit"
                    Some(INCOMPLETE_REASON_MAX_TIME_LIMIT) => {
                        tracing::info!(
                            request_id = %request_id,
                            "response cut by the server-side time limit"
                        );
                        (StopReason::Incomplete, None)
                    }
                    // An Incomplete response without a reason is a length cut with nothing to carry
                    None => (StopReason::Length, None),
                    Some(other) => {
                        tracing::warn!(
                            reason = %other,
                            "unknown incomplete reason; treating as Length"
                        );
                        (StopReason::Length, None)
                    }
                })
            } else {
                None
            };

        // Precedence: a truncation, filter, or incomplete stop beats tool intent.
        // Truncation-class stops keep the variant (and the calls) so `LengthPolicy` may
        // salvage JSON-complete arguments; filter/refusal-class stops drop the calls so a
        // filtered call can never execute. A completed refusal is a refusal stop, never
        // `Stop`/`ToolCalls`, so the caller cannot mistake it for output it may resample.
        let refused = refusal_text.is_some();
        let (stop_reason, raw_stop_reason) = match status {
            Status::Completed if refused => (Some(StopReason::Refusal), None),
            Status::Completed => (
                if has_tool_calls {
                    Some(StopReason::ToolCalls)
                } else {
                    Some(StopReason::Stop)
                },
                None,
            ),
            Status::Incomplete => match incomplete_classification {
                Some((stop, raw)) => {
                    if stop.is_refusal() {
                        for item in &mut items {
                            if let ConversationItem::Assistant(assistant) = item {
                                assistant.tool_calls.clear();
                            }
                        }
                    } else if stop.is_truncation() && has_tool_calls {
                        tracing::warn!(
                            request_id = %request_id,
                            "tool calls accompany a truncated response; arguments may be truncated"
                        );
                    }
                    (Some(stop), raw.map(|reason| reason.wire_str()))
                }
                None => (Some(StopReason::Length), None),
            },
            _ => (None, None),
        };

        // A refused call must never execute (mirrors the Messages refusal path).
        if refused {
            for item in &mut items {
                if let ConversationItem::Assistant(assistant) = item {
                    assistant.tool_calls.clear();
                }
            }
        }

        let stream_end = Instant::now();
        let metrics =
            InferenceLatencyStats::from_timestamps(stream_start, &chunk_timestamps, stream_end);

        decode_region
            .span()
            .record("ttlb_ms", metrics.time_to_last_byte_ms as i64);
        decode_region
            .span()
            .record("chunk_count", metrics.chunk_count as i64);
        if let Some(ttft) = metrics.time_to_first_token_ms {
            decode_region.span().record("ttft_ms", ttft as i64);
        }
        if let Some(u) = usage.as_ref() {
            decode_region
                .span()
                .record("output_tokens", u.completion_tokens as i64);
        }
        drop(decode_region);

        // Warn-only for now: log the server-reported triggers once per request (raw labels only, ZDR-safe) and attach them for callers
        let doom_loop_signals = doom_loop
            .as_ref()
            .map(|collector| collector.take())
            .unwrap_or_default();
        if !doom_loop_signals.is_empty() {
            tracing::warn!(
                request_id = %request_id,
                triggers = ?doom_loop_signals.iter().map(|s| s.raw.as_str()).collect::<Vec<_>>(),
                "server reported doom-loop triggers for this response"
            );
        }

        let conversation_response = ConversationResponse {
            items,
            stop_reason,
            usage,
            cost_usd_ticks,
            message_chunks_emitted: message_chunk_count,
            doom_loop_signals,
            stop_message: refusal_text, // the refusal text, the Responses analogue of Messages `stop_details.explanation`
            message_id: None,           // no provider message id on the Responses API
            raw_stop_reason,
            stop_sequence: None,
        };

        yield SamplingEvent::Completed {
            request_id: request_id.clone(),
            response: Box::new(conversation_response),
            metrics,
        };
    }
}

/// Provider indexes of items left in `response.output` after unknown items were split out.
///
/// `split_output_items` records each unknown item's original index and compacts the typed
/// array, so position in `response.output` is not the provider index. The holes are exactly
/// the retained opaque indexes.
fn reconstruct_kept_output_indices(
    kept_len: usize,
    opaque_items: &[(Option<u32>, serde_json::Value)],
) -> Vec<u32> {
    let mut occupied = std::collections::BTreeSet::new();
    for (index, _) in opaque_items {
        if let Some(index) = index {
            occupied.insert(*index);
        }
    }
    let mut indices = Vec::with_capacity(kept_len);
    let mut cursor = 0u32;
    for _ in 0..kept_len {
        while occupied.contains(&cursor) {
            cursor = cursor.saturating_add(1);
        }
        indices.push(cursor);
        cursor = cursor.saturating_add(1);
    }
    indices
}

/// Stable-merge unknown output items into the kept conversation by provider index.
///
/// An opaque item whose index is below a kept item is emitted first. Items with no index
/// (or an index at or after every kept item) stay at the end, in the order they arrived.
fn merge_opaque_items_by_output_index(
    indexed_items: Vec<(u32, ConversationItem)>,
    opaque_items: Vec<(Option<u32>, serde_json::Value)>,
) -> Vec<ConversationItem> {
    let mut merged = Vec::with_capacity(indexed_items.len() + opaque_items.len());
    let mut opaques = opaque_items.into_iter().peekable();
    for (kept_index, item) in indexed_items {
        while opaques
            .peek()
            .is_some_and(|(index, _)| index.is_some_and(|index| index < kept_index))
        {
            if let Some((_, raw)) = opaques.next() {
                merged.push(ConversationItem::OpaqueOutputItem {
                    backend: xai_grok_sampling_types::ApiBackend::Responses,
                    item: raw,
                });
            }
        }
        merged.push(item);
    }
    merged.extend(opaques.map(|(_, raw)| ConversationItem::OpaqueOutputItem {
        backend: xai_grok_sampling_types::ApiBackend::Responses,
        item: raw,
    }));
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_openai::types::responses as rs_types;
    use std::pin::pin;

    /// The transform consumes `ResponsesStreamItem`s now; wrap typed events in tests.
    mod stream {
        use crate::stream::decode::ResponsesStreamItem;
        use std::result::Result;
        use xai_grok_sampling_types::{SamplingError, rs};

        pub fn iter(
            events: Vec<Result<rs::ResponseStreamEvent, SamplingError>>,
        ) -> impl futures_util::Stream<Item = Result<ResponsesStreamItem, SamplingError>> + Send
        {
            futures_util::stream::iter(
                events
                    .into_iter()
                    .map(|result| result.map(ResponsesStreamItem::Event)),
            )
        }

        pub fn pending()
        -> impl futures_util::Stream<Item = Result<ResponsesStreamItem, SamplingError>> + Send
        {
            futures_util::stream::pending()
        }
    }

    fn rid() -> RequestId {
        RequestId::from("resp-test")
    }

    fn build_response(status: rs_types::Status) -> rs_types::Response {
        rs_types::Response {
            background: None,
            billing: None,
            conversation: None,
            created_at: 0,
            completed_at: None,
            error: None,
            id: "resp_1".into(),
            incomplete_details: None,
            instructions: None,
            max_output_tokens: None,
            metadata: None,
            model: "test-model".into(),
            object: "response".into(),
            output: vec![],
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

    fn empty_completed_response() -> rs_types::Response {
        build_response(rs_types::Status::Completed)
    }

    fn failed_response_with_error(message: &str) -> rs_types::Response {
        let mut r = build_response(rs_types::Status::Failed);
        r.error = Some(rs_types::ErrorObject {
            code: "server_error".into(),
            message: message.into(),
        });
        r
    }

    fn text_delta_event(delta: &str) -> rs::ResponseStreamEvent {
        rs::ResponseStreamEvent::ResponseOutputTextDelta(rs_types::ResponseTextDeltaEvent {
            sequence_number: 0,
            item_id: "item-1".into(),
            output_index: 0,
            content_index: 0,
            delta: delta.into(),
            logprobs: None,
        })
    }

    fn completed_event() -> rs::ResponseStreamEvent {
        rs::ResponseStreamEvent::ResponseCompleted(rs_types::ResponseCompletedEvent {
            response: empty_completed_response(),
            sequence_number: 0,
        })
    }

    async fn collect(s: impl Stream<Item = SamplingEvent>) -> Vec<SamplingEvent> {
        let mut out = Vec::new();
        let mut s = pin!(s);
        while let Some(ev) = s.next().await {
            out.push(ev);
        }
        out
    }

    fn decoded_stream(
        frames: Vec<Result<ResponsesStreamItem, SamplingError>>,
    ) -> BoxStream<'static, Result<ResponsesStreamItem, SamplingError>> {
        futures_util::stream::iter(frames).boxed()
    }

    /// A terminal frame with one output item the pinned enum cannot model must not
    /// abort the turn: the known shape completes and the raw item is retained.
    #[tokio::test]
    async fn unknown_output_item_is_retained_raw() {
        use crate::stream::decode::{DecodedResponsesEvent, decode_responses_event};

        let raw_item = serde_json::json!({
            "type": "future_output_item",
            "id": "foi_123",
            "payload": { "nested": [1, 2, 3] }
        });
        let frame = serde_json::json!({
            "type": "response.completed",
            "sequence_number": 1,
            "response": {
                "id": "resp_1",
                "model": "test-model",
                "status": "completed",
                "output": [raw_item.clone()]
            }
        })
        .to_string();

        let mut frames: Vec<Result<ResponsesStreamItem, SamplingError>> = Vec::new();
        for decoded in decode_responses_event(&frame).expect("terminal frame decodes") {
            match decoded {
                DecodedResponsesEvent::Event(event) => {
                    frames.push(Ok(ResponsesStreamItem::Event(event)));
                }
                DecodedResponsesEvent::UnknownOutputItem {
                    item_id,
                    output_index,
                    item,
                } => {
                    frames.push(Ok(ResponsesStreamItem::UnknownOutputItem {
                        item_id,
                        output_index,
                        item,
                    }));
                }
                DecodedResponsesEvent::Skip { .. } => panic!("terminal frame must not be skipped"),
            }
        }

        let events = collect(stream_responses(
            decoded_stream(frames),
            None,
            rid(),
            Duration::from_secs(5),
            None,
        ))
        .await;
        let response = match events.last() {
            Some(SamplingEvent::Completed { response, .. }) => response.as_ref(),
            other => panic!("expected Completed, got {other:?}"),
        };
        let opaque: Vec<&ConversationItem> = response
            .items
            .iter()
            .filter(|item| matches!(item, ConversationItem::OpaqueOutputItem { .. }))
            .collect();
        assert_eq!(opaque.len(), 1, "exactly one opaque item: {response:?}");
        let ConversationItem::OpaqueOutputItem { backend, item } = opaque[0] else {
            unreachable!("filtered to opaque items above");
        };
        assert_eq!(*backend, xai_grok_sampling_types::ApiBackend::Responses);
        assert_eq!(
            item, &raw_item,
            "the raw payload must be retained byte-for-byte"
        );
    }

    /// An unknown item the provider emitted before a reasoning sibling must replay before
    /// that sibling. Clustering every opaque item in front of the trailing assistant
    /// would put it after the reasoning item and break prefix-cache identity.
    #[tokio::test]
    async fn unknown_output_item_keeps_provider_output_order() {
        use crate::stream::decode::{DecodedResponsesEvent, decode_responses_event};

        let early = serde_json::json!({
            "type": "future_output_item",
            "id": "foi_early",
            "payload": { "when": "before-reasoning" }
        });
        let late = serde_json::json!({
            "type": "future_output_item",
            "id": "foi_late",
            "payload": { "when": "after-reasoning" }
        });
        let reasoning = serde_json::json!({
            "id": "rs_1",
            "type": "reasoning",
            "summary": [],
            "encrypted_content": "encrypted-reasoning-blob"
        });
        let message = serde_json::json!({
            "type": "message",
            "id": "msg_1",
            "role": "assistant",
            "status": "completed",
            "content": [{"type": "output_text", "text": "Done", "annotations": []}]
        });
        let frame = serde_json::json!({
            "type": "response.completed",
            "sequence_number": 1,
            "response": {
                "id": "resp_1",
                "model": "test-model",
                "status": "completed",
                "output": [early.clone(), reasoning, late.clone(), message]
            }
        })
        .to_string();

        let mut frames: Vec<Result<ResponsesStreamItem, SamplingError>> = Vec::new();
        for decoded in decode_responses_event(&frame).expect("terminal frame decodes") {
            match decoded {
                DecodedResponsesEvent::Event(event) => {
                    frames.push(Ok(ResponsesStreamItem::Event(event)));
                }
                DecodedResponsesEvent::UnknownOutputItem {
                    item_id,
                    output_index,
                    item,
                } => {
                    frames.push(Ok(ResponsesStreamItem::UnknownOutputItem {
                        item_id,
                        output_index,
                        item,
                    }));
                }
                DecodedResponsesEvent::Skip { .. } => panic!("terminal frame must not be skipped"),
            }
        }

        let events = collect(stream_responses(
            decoded_stream(frames),
            None,
            rid(),
            Duration::from_secs(5),
            None,
        ))
        .await;
        let response = match events.last() {
            Some(SamplingEvent::Completed { response, .. }) => response.as_ref(),
            other => panic!("expected Completed, got {other:?}"),
        };
        let kinds: Vec<&str> = response
            .items
            .iter()
            .map(|item| match item {
                ConversationItem::OpaqueOutputItem { .. } => "opaque",
                ConversationItem::Reasoning(_) => "reasoning",
                ConversationItem::Assistant(_) => "assistant",
                _ => "other",
            })
            .collect();
        assert_eq!(
            kinds,
            ["opaque", "reasoning", "opaque", "assistant"],
            "unknown items must keep provider output order, got {response:?}"
        );
        let payloads: Vec<&serde_json::Value> = response
            .items
            .iter()
            .filter_map(|item| match item {
                ConversationItem::OpaqueOutputItem { item, .. } => Some(item),
                _ => None,
            })
            .collect();
        assert_eq!(payloads.first().copied(), Some(&early));
        assert_eq!(payloads.get(1).copied(), Some(&late));
    }

    /// A terminal `response.completed` whose message item is empty must fall back to the
    /// text already streamed, never silently drop it.
    #[tokio::test]
    async fn terminal_completed_preserves_streamed_text() {
        let raw = stream::iter(vec![
            Ok(text_delta_event("streamed text")),
            Ok(completed_event()),
        ])
        .boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(5),
            None,
        ))
        .await;
        let response = match events.last() {
            Some(SamplingEvent::Completed { response, .. }) => response.as_ref(),
            other => panic!("expected Completed, got {other:?}"),
        };
        assert_eq!(
            response.assistant_text(),
            "streamed text",
            "the empty terminal message must not discard streamed text"
        );
    }

    /// A confident signal that aborts on a custom-tool input frame still vetoes the replay.
    /// The frame is the only notice that a call was in flight, and reasoning must never be retried without it.
    /// The same holds for the code-interpreter code frames.
    #[tokio::test]
    async fn an_abort_on_a_tool_input_frame_vetoes_the_replay() {
        for tool_frame in [
            rs::ResponseStreamEvent::ResponseCustomToolCallInputDelta(
                rs_types::ResponseCustomToolCallInputDeltaEvent {
                    sequence_number: 1,
                    output_index: 1,
                    item_id: "custom-1".into(),
                    delta: "{\"q\":".into(),
                },
            ),
            rs::ResponseStreamEvent::ResponseCodeInterpreterCallCodeDelta(
                rs_types::ResponseCodeInterpreterCallCodeDeltaEvent {
                    sequence_number: 1,
                    output_index: 1,
                    item_id: "ci-1".into(),
                    delta: "print(".into(),
                },
            ),
        ] {
            let capture = FailedResponseCapture::armed();
            // A collector that has already seen a confident trigger: the next non-terminal frame aborts the attempt
            let collector = crate::doom_loop::DoomLoopSignalCollector::new(
                xai_grok_sampling_types::DoomLoopRecoveryPolicy::default(),
            );
            collector.absorb(
                xai_grok_sampling_types::doom_loop::DOOM_LOOP_CHECK_EVENT_TYPE,
                r#"{"type":"response.doom_loop_check","doom_loop_check":{"triggers":["tail_repetition:8@thinking"]}}"#,
            );

            // Reasoning is already captured, so an intact replay would carry it: only the veto can empty the capture
            // The collector is armed before the stream runs, so the abort lands on the tool frame
            capture.record_reasoning_delta(0, 0, "reasoning-1".into(), "looping thought");
            let raw = stream::iter(vec![Ok(tool_frame), Ok(completed_event())]).boxed();
            let events = collect(stream_responses_tracked(
                raw,
                None,
                rid(),
                Duration::from_secs(60),
                Some(collector),
                Arc::new(AtomicBool::new(false)),
                capture.clone(),
            ))
            .await;

            assert!(
                matches!(events.last(), Some(SamplingEvent::Failed { .. })),
                "the confident signal aborts the attempt"
            );
            assert!(
                capture.take_items().is_empty(),
                "a turn with a call in flight replays nothing"
            );
        }
    }

    #[tokio::test]
    async fn missing_completed_event_yields_failed() {
        let raw =
            stream::iter(Vec::<Result<rs::ResponseStreamEvent, SamplingError>>::new()).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        match events.last().unwrap() {
            SamplingEvent::Failed { error, .. } => {
                assert_eq!(error.kind, crate::events::SamplingErrorKind::Api);
                assert_eq!(error.status_code, Some(500));
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    fn incomplete_event(reason: &str) -> rs::ResponseStreamEvent {
        let mut response = build_response(rs_types::Status::Incomplete);
        response.incomplete_details = Some(rs_types::IncompleteDetails {
            reason: reason.into(),
        });
        rs::ResponseStreamEvent::ResponseIncomplete(rs_types::ResponseIncompleteEvent {
            response,
            sequence_number: 0,
        })
    }

    /// Returns the (collapsed stop reason, raw wire stop reason) for an Incomplete response ending with the given `incomplete_details.reason`.
    async fn stop_reasons_for_incomplete(reason: &str) -> (Option<StopReason>, Option<String>) {
        let raw = stream::iter(vec![
            Ok(text_delta_event("cut")),
            Ok(incomplete_event(reason)),
        ])
        .boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                (response.stop_reason, response.raw_stop_reason.clone())
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    async fn stop_reason_for_incomplete(reason: &str) -> Option<StopReason> {
        stop_reasons_for_incomplete(reason).await.0
    }

    /// A token-budget cut maps to Length (the salvageable class).
    #[tokio::test]
    async fn incomplete_max_output_tokens_maps_to_length() {
        assert_eq!(
            stop_reasons_for_incomplete("max_output_tokens").await,
            (Some(StopReason::Length), Some("max_tokens".to_string()))
        );
    }

    /// Context-window exhaustion ("max_prompt_tokens", the xAI extension) is its own
    /// truncation variant, not the output-length class.
    /// It keeps its wire distinction in `raw_stop_reason`, in the Messages vocabulary.
    #[tokio::test]
    async fn incomplete_max_prompt_tokens_maps_to_context_window_exceeded() {
        assert_eq!(
            stop_reasons_for_incomplete("max_prompt_tokens").await,
            (
                Some(StopReason::ContextWindowExceeded),
                Some("model_context_window_exceeded".to_string())
            )
        );
    }

    /// A server time-limit cut ("max_time_limit", the xAI extension) maps to the
    /// `Incomplete` variant; it carries no raw reason (the Messages vocabulary has no
    /// word for it).
    #[tokio::test]
    async fn incomplete_max_time_limit_maps_to_incomplete() {
        assert_eq!(
            stop_reasons_for_incomplete("max_time_limit").await,
            (Some(StopReason::Incomplete), None)
        );
    }

    /// A moderation cut maps to ContentFilter, never Length: a filter-cut response must not be salvaged and continued by `LengthPolicy`.
    #[tokio::test]
    async fn incomplete_content_filter_maps_to_content_filter() {
        assert_eq!(
            stop_reason_for_incomplete("content_filter").await,
            Some(StopReason::ContentFilter)
        );
    }

    /// A missing `incomplete_details` still maps to Length: an Incomplete response must never look like a clean Stop.
    #[tokio::test]
    async fn incomplete_without_details_maps_to_length() {
        let event =
            rs::ResponseStreamEvent::ResponseIncomplete(rs_types::ResponseIncompleteEvent {
                response: build_response(rs_types::Status::Incomplete),
                sequence_number: 0,
            });
        let raw = stream::iter(vec![Ok(text_delta_event("cut")), Ok(event)]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert_eq!(response.stop_reason, Some(StopReason::Length));
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    /// Pins the inverted precedence: an Incomplete status beats tool intent.
    /// A truncated response that still carries a function call reports the truncation
    /// variant and keeps the call so `LengthPolicy` may salvage it.
    #[tokio::test]
    async fn incomplete_beats_tool_intent_on_responses() {
        let mut response = build_response(rs_types::Status::Incomplete);
        response.incomplete_details = Some(rs_types::IncompleteDetails {
            reason: "max_output_tokens".into(),
        });
        response.output = vec![rs_types::OutputItem::FunctionCall(
            rs_types::FunctionToolCall {
                arguments: "{\"x\":1}".into(),
                call_id: "call_1".into(),
                name: "do_thing".into(),
                id: None,
                status: None,
            },
        )];
        let event =
            rs::ResponseStreamEvent::ResponseIncomplete(rs_types::ResponseIncompleteEvent {
                response,
                sequence_number: 0,
            });
        let raw = stream::iter(vec![Ok(event)]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert_eq!(response.stop_reason, Some(StopReason::Length));
                assert_eq!(response.raw_stop_reason.as_deref(), Some("max_tokens"));
                assert_eq!(
                    response.tool_calls().len(),
                    1,
                    "a truncation-class stop keeps the call for LengthPolicy"
                );
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    /// A moderation cut drops completed function calls: a filtered response must never
    /// execute a tool call.
    #[tokio::test]
    async fn content_filter_drops_completed_tool_calls_on_responses() {
        let mut response = build_response(rs_types::Status::Incomplete);
        response.incomplete_details = Some(rs_types::IncompleteDetails {
            reason: "content_filter".into(),
        });
        response.output = vec![rs_types::OutputItem::FunctionCall(
            rs_types::FunctionToolCall {
                arguments: "{\"x\":1}".into(),
                call_id: "call_filtered".into(),
                name: "do_thing".into(),
                id: None,
                status: None,
            },
        )];
        let event =
            rs::ResponseStreamEvent::ResponseIncomplete(rs_types::ResponseIncompleteEvent {
                response,
                sequence_number: 0,
            });
        let raw = stream::iter(vec![Ok(event)]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert_eq!(response.stop_reason, Some(StopReason::ContentFilter));
                assert!(
                    response.tool_calls().is_empty(),
                    "a content-filtered response must drop the calls"
                );
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    /// The unknown-reason arm is the forward-compatibility story.
    /// A wire value this client has never seen collapses to Length (salvageable, never a parse failure) and carries no raw reason.
    #[tokio::test]
    async fn incomplete_unknown_reason_maps_to_length() {
        assert_eq!(
            stop_reasons_for_incomplete("some_future_reason").await,
            (Some(StopReason::Length), None)
        );
    }

    #[tokio::test]
    async fn text_delta_then_completed_yields_completed_with_stop() {
        let raw = stream::iter(vec![Ok(text_delta_event("hello")), Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        let text_tokens: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                SamplingEvent::ChannelToken {
                    channel: SamplingChannel::Text,
                    text,
                    ..
                } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text_tokens, vec!["hello"]);

        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert_eq!(response.stop_reason, Some(StopReason::Stop));
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    #[test]
    fn empty_failed_response_is_not_treated_as_output() {
        let event = rs::ResponseStreamEvent::ResponseFailed(rs_types::ResponseFailedEvent {
            response: failed_response_with_error("boom"),
            sequence_number: 0,
        });
        assert!(!responses_event_may_have_output(&event));
    }

    #[tokio::test]
    async fn response_failed_yields_failed_500() {
        let failed = rs::ResponseStreamEvent::ResponseFailed(rs_types::ResponseFailedEvent {
            response: failed_response_with_error("boom"),
            sequence_number: 0,
        });
        let raw = stream::iter(vec![Ok(failed)]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        match events.last().unwrap() {
            SamplingEvent::Failed { error, .. } => {
                assert_eq!(error.kind, crate::events::SamplingErrorKind::Api);
                assert_eq!(error.status_code, Some(500));
                assert!(error.message.contains("boom"));
                // The wire code passes through verbatim; dropping it here would disable strip recovery for coded Responses failures
                assert_eq!(
                    error.error_code,
                    Some(xai_grok_sampling_types::ApiErrorCode::Other(
                        "server_error".into()
                    ))
                );
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    /// A coded `error` event must carry its code into the Failed info.
    /// This is the whole mid-stream strip-recovery chain for the Responses backend (the synthesized 500 with its code classifies as an image error).
    #[tokio::test]
    async fn response_error_event_carries_code_into_failed() {
        let error_event = rs::ResponseStreamEvent::ResponseError(rs_types::ResponseErrorEvent {
            sequence_number: 0,
            code: Some(xai_grok_sampling_types::INVALID_IMAGE_ERROR_CODE.into()),
            message: "could not decode image".into(),
            param: None,
        });
        let raw = stream::iter(vec![Ok(error_event)]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        match events.last().unwrap() {
            SamplingEvent::Failed { error, .. } => {
                assert_eq!(
                    error.error_code,
                    Some(xai_grok_sampling_types::ApiErrorCode::InvalidImage)
                );
            }
            other => panic!("expected Failed, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn mid_stream_transport_error_yields_failed() {
        let raw = stream::iter(vec![
            Ok(text_delta_event("hi")),
            Err(SamplingError::EventStreamError("conn reset".into())),
        ])
        .boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        assert!(
            events
                .iter()
                .any(|e| matches!(e, SamplingEvent::Failed { .. }))
        );
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, SamplingEvent::Completed { .. }))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn idle_timeout_when_stream_stalls() {
        let raw = stream::iter(vec![Ok(text_delta_event("hi"))])
            .chain(stream::pending())
            .boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_millis(100),
            None,
        ))
        .await;

        match events.last().unwrap() {
            SamplingEvent::Failed { error, .. } => {
                assert_eq!(error.kind, crate::events::SamplingErrorKind::IdleTimeout);
            }
            other => panic!("expected Failed(IdleTimeout), got {other:?}"),
        }
    }

    #[tokio::test]
    async fn model_metadata_yielded_after_stream_started() {
        let raw = stream::iter(vec![Ok(completed_event())]).boxed();
        let metadata = ResponseModelMetadata {
            context_window: Some(8192),
            ..Default::default()
        };
        let events = collect(stream_responses(
            raw,
            Some(metadata),
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        assert!(matches!(
            events.first(),
            Some(SamplingEvent::StreamStarted { .. })
        ));
        assert!(matches!(
            events.get(1),
            Some(SamplingEvent::ModelMetadata { .. })
        ));
    }

    #[test]
    fn meaningful_content_classifier_basics() {
        let event = text_delta_event("foo");
        assert!(responses_event_has_meaningful_content(&event));
        let empty = text_delta_event("");
        assert!(!responses_event_has_meaningful_content(&empty));
        assert!(responses_event_has_meaningful_content(&completed_event()));
    }

    #[test]
    fn output_classifier_covers_non_forwarded_backend_events() {
        let queued = rs::ResponseStreamEvent::ResponseQueued(rs_types::ResponseQueuedEvent {
            sequence_number: 0,
            response: empty_completed_response(),
        });
        assert!(!responses_event_may_have_output(&queued));

        let response_error = rs::ResponseStreamEvent::ResponseError(rs_types::ResponseErrorEvent {
            sequence_number: 1,
            code: Some("server_error".into()),
            message: "failed before output".into(),
            param: None,
        });
        assert!(!responses_event_may_have_output(&response_error));

        let refusal =
            rs::ResponseStreamEvent::ResponseRefusalDelta(rs_types::ResponseRefusalDeltaEvent {
                sequence_number: 1,
                item_id: "item-1".into(),
                output_index: 0,
                content_index: 0,
                delta: "no".into(),
            });
        assert!(responses_event_may_have_output(&refusal));

        let backend_progress = rs::ResponseStreamEvent::ResponseWebSearchCallSearching(
            rs_types::ResponseWebSearchCallSearchingEvent {
                sequence_number: 2,
                output_index: 0,
                item_id: "search-1".into(),
            },
        );
        assert!(responses_event_may_have_output(&backend_progress));
    }

    fn refusal_delta_event(delta: &str) -> rs::ResponseStreamEvent {
        rs::ResponseStreamEvent::ResponseRefusalDelta(rs_types::ResponseRefusalDeltaEvent {
            sequence_number: 0,
            item_id: "item-refusal".into(),
            output_index: 0,
            content_index: 0,
            delta: delta.into(),
        })
    }

    fn refusal_done_event(refusal: &str) -> rs::ResponseStreamEvent {
        rs::ResponseStreamEvent::ResponseRefusalDone(rs_types::ResponseRefusalDoneEvent {
            sequence_number: 0,
            item_id: "item-refusal".into(),
            output_index: 0,
            content_index: 0,
            refusal: refusal.into(),
        })
    }

    fn completed_refusal_response(refusal: &str, with_call: bool) -> rs_types::Response {
        let mut response = build_response(rs_types::Status::Completed);
        response.output = vec![rs_types::OutputItem::Message(rs_types::OutputMessage {
            content: vec![rs_types::OutputMessageContent::Refusal(
                rs_types::RefusalContent {
                    refusal: refusal.into(),
                },
            )],
            id: "msg-refusal".into(),
            role: rs_types::AssistantRole::Assistant,
            status: rs_types::OutputStatus::Completed,
        })];
        if with_call {
            response.output.push(rs_types::OutputItem::FunctionCall(
                rs_types::FunctionToolCall {
                    arguments: "{}".into(),
                    call_id: "call_refused".into(),
                    name: "do_thing".into(),
                    id: None,
                    status: None,
                },
            ));
        }
        response
    }

    /// A refusal streams as visible text and completes as a `Refusal` stop carrying the
    /// refusal text, so it is never mistaken for an empty response and resampled.
    #[tokio::test]
    async fn completed_refusal_streams_text_and_reports_refusal_stop() {
        let refusal = "I can't help with that.";
        let raw = stream::iter(vec![
            Ok(refusal_delta_event("I can't help")),
            Ok(refusal_done_event(refusal)),
            Ok(rs::ResponseStreamEvent::ResponseCompleted(
                rs_types::ResponseCompletedEvent {
                    response: completed_refusal_response(refusal, false),
                    sequence_number: 3,
                },
            )),
        ])
        .boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        let text: String = events
            .iter()
            .filter_map(|event| match event {
                SamplingEvent::ChannelToken {
                    channel: SamplingChannel::Text,
                    text,
                    ..
                } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            text, refusal,
            "refusal deltas plus the done suffix stream the complete refusal"
        );

        match events.last() {
            Some(SamplingEvent::Completed { response, .. }) => {
                assert_eq!(response.stop_reason, Some(StopReason::Refusal));
                assert_eq!(response.stop_message.as_deref(), Some(refusal));
                assert_eq!(response.assistant_text(), refusal);
                assert!(
                    response.empty_reason().is_none(),
                    "a refusal is output, never an empty turn"
                );
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    /// A partial refusal delta stream followed by the full refusal in the done
    /// event keeps the complete refusal, even when the completed event carries
    /// no message text.
    #[tokio::test]
    async fn refusal_done_replaces_a_partial_delta_stream() {
        let refusal = "I can't help with that.";
        let raw = stream::iter(vec![
            Ok(refusal_delta_event("I can't help")),
            Ok(refusal_done_event(refusal)),
            Ok(completed_event()),
        ])
        .boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        let text: String = events
            .iter()
            .filter_map(|event| match event {
                SamplingEvent::ChannelToken {
                    channel: SamplingChannel::Text,
                    text,
                    ..
                } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            text, refusal,
            "the done suffix must stream so the live text matches the final content"
        );

        match events.last() {
            Some(SamplingEvent::Completed { response, .. }) => {
                assert_eq!(response.stop_reason, Some(StopReason::Refusal));
                assert_eq!(response.stop_message.as_deref(), Some(refusal));
                assert_eq!(response.assistant_text(), refusal);
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    /// A provider that sends only `refusal.done` still gets the refusal into the
    /// assistant text and the stop message.
    #[tokio::test]
    async fn refusal_done_without_deltas_reaches_assistant_text() {
        let refusal = "I can't help with that.";
        let raw =
            stream::iter(vec![Ok(refusal_done_event(refusal)), Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        match events.last() {
            Some(SamplingEvent::Completed { response, .. }) => {
                assert_eq!(response.stop_reason, Some(StopReason::Refusal));
                assert_eq!(response.stop_message.as_deref(), Some(refusal));
                assert_eq!(response.assistant_text(), refusal);
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    /// A refusal stop drops any accompanying tool call: a refused call must never run.
    #[tokio::test]
    async fn completed_refusal_drops_tool_calls() {
        let refusal = "I can't help with that.";
        let raw = stream::iter(vec![Ok(rs::ResponseStreamEvent::ResponseCompleted(
            rs_types::ResponseCompletedEvent {
                response: completed_refusal_response(refusal, true),
                sequence_number: 0,
            },
        ))])
        .boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        match events.last() {
            Some(SamplingEvent::Completed { response, .. }) => {
                assert_eq!(response.stop_reason, Some(StopReason::Refusal));
                assert!(
                    response.tool_calls().is_empty(),
                    "a refused call must be dropped: {response:?}"
                );
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn tracked_stream_marks_non_forwarded_refusal_as_output() {
        let output_observed = Arc::new(AtomicBool::new(false));
        let refusal =
            rs::ResponseStreamEvent::ResponseRefusalDelta(rs_types::ResponseRefusalDeltaEvent {
                sequence_number: 0,
                item_id: "item-1".into(),
                output_index: 0,
                content_index: 0,
                delta: "no".into(),
            });
        let raw = stream::iter(vec![Ok(refusal), Ok(completed_event())]).boxed();
        let _ = collect(stream_responses_tracked(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
            Arc::clone(&output_observed),
            FailedResponseCapture::default(),
        ))
        .await;

        assert!(output_observed.load(Ordering::Relaxed));
    }

    /// A server-side code-interpreter run is emitted as a generic backend tool call named "code_interpreter", the same shape as x_search.
    /// It starts on InProgress and completes on OutputItemDone.
    #[tokio::test]
    async fn code_interpreter_forwards_backend_tool_call() {
        let in_progress = rs::ResponseStreamEvent::ResponseCodeInterpreterCallInProgress(
            rs_types::ResponseCodeInterpreterCallInProgressEvent {
                sequence_number: 0,
                output_index: 0,
                item_id: "ci-1".into(),
            },
        );
        let done = rs::ResponseStreamEvent::ResponseOutputItemDone(
            rs_types::ResponseOutputItemDoneEvent {
                sequence_number: 1,
                output_index: 0,
                item: rs_types::OutputItem::CodeInterpreterCall(
                    rs_types::CodeInterpreterToolCall {
                        code: Some("print(1)".into()),
                        container_id: "cont-1".into(),
                        id: "ci-1".into(),
                        outputs: None,
                        status: rs_types::CodeInterpreterToolCallStatus::Completed,
                    },
                ),
            },
        );
        let raw = stream::iter(vec![Ok(in_progress), Ok(done), Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;

        assert!(
            events.iter().any(|e| matches!(
                e,
                SamplingEvent::BackendToolCallStarted { call_id, name, .. }
                    if call_id == "ci-1" && name == "code_interpreter"
            )),
            "expected a code_interpreter BackendToolCallStarted, got {events:?}"
        );
        let completed = events.iter().find_map(|e| match e {
            SamplingEvent::BackendToolCallCompleted {
                call_id,
                name,
                result,
                ..
            } if name == "code_interpreter" => Some((call_id.clone(), result.clone())),
            _ => None,
        });
        let (call_id, result) = completed.expect("a code_interpreter BackendToolCallCompleted");
        assert_eq!(call_id, "ci-1");
        let result = result.expect("serialized code-interpreter payload");
        assert_eq!(result.get("code"), Some(&serde_json::json!("print(1)")));
    }

    fn function_call_added_event(
        output_index: u32,
        call_id: &str,
        name: &str,
    ) -> rs::ResponseStreamEvent {
        rs::ResponseStreamEvent::ResponseOutputItemAdded(rs_types::ResponseOutputItemAddedEvent {
            sequence_number: 0,
            output_index,
            item: rs_types::OutputItem::FunctionCall(rs_types::FunctionToolCall {
                arguments: String::new(),
                call_id: call_id.into(),
                name: name.into(),
                id: None,
                status: None,
            }),
        })
    }

    fn function_call_args_delta_event(output_index: u32, delta: &str) -> rs::ResponseStreamEvent {
        rs::ResponseStreamEvent::ResponseFunctionCallArgumentsDelta(
            rs_types::ResponseFunctionCallArgumentsDeltaEvent {
                sequence_number: 0,
                item_id: format!("item-{output_index}"),
                output_index,
                delta: delta.into(),
            },
        )
    }

    type Delta = (u32, Option<String>, Option<String>, Option<String>);

    /// Extract all ToolCallDelta events as (tool_index, id, name, arguments_delta).
    fn tool_call_deltas(evs: &[SamplingEvent]) -> Vec<Delta> {
        evs.iter()
            .filter_map(|e| match e {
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

    #[tokio::test]
    async fn function_call_emits_initial_id_name_then_arg_deltas() {
        let events: Vec<Result<rs::ResponseStreamEvent, SamplingError>> = vec![
            Ok(function_call_added_event(0, "call_xyz", "do_thing")),
            Ok(function_call_args_delta_event(0, "{\"x\":")),
            Ok(function_call_args_delta_event(0, "1}")),
            Ok(completed_event()),
        ];
        let raw = stream::iter(events).boxed();
        let evs = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        let deltas = tool_call_deltas(&evs);

        let [d0, d1, d2] = deltas.as_slice() else {
            panic!("expected three deltas: {deltas:?}");
        };
        assert_eq!(d0.0, 0);
        assert_eq!(d0.1.as_deref(), Some("call_xyz"));
        assert_eq!(d0.2.as_deref(), Some("do_thing"));
        assert_eq!(d0.3, None);
        assert_eq!(d1.0, 0);
        assert_eq!(d1.1, None);
        assert_eq!(d1.2, None);
        assert_eq!(d1.3.as_deref(), Some("{\"x\":"));
        assert_eq!(d2.3.as_deref(), Some("1}"));
    }

    #[tokio::test]
    async fn function_call_args_delta_without_added_event_is_dropped() {
        // ArgumentsDelta with no preceding OutputItemAdded has no output_index to tool_index mapping, so it is dropped silently
        let events: Vec<Result<rs::ResponseStreamEvent, SamplingError>> = vec![
            Ok(function_call_args_delta_event(7, "{\"oops\":1}")),
            Ok(completed_event()),
        ];
        let raw = stream::iter(events).boxed();
        let evs = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        assert_eq!(tool_call_deltas(&evs).len(), 0);
    }

    #[tokio::test]
    async fn multiple_function_calls_get_distinct_tool_indices() {
        let events: Vec<Result<rs::ResponseStreamEvent, SamplingError>> = vec![
            Ok(function_call_added_event(0, "call_a", "tool_a")),
            Ok(function_call_added_event(1, "call_b", "tool_b")),
            Ok(function_call_args_delta_event(0, "a-args")),
            Ok(function_call_args_delta_event(1, "b-args")),
            Ok(completed_event()),
        ];
        let raw = stream::iter(events).boxed();
        let evs = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        let deltas = tool_call_deltas(&evs);

        let [d0, d1, d2, d3] = deltas.as_slice() else {
            panic!("expected four deltas: {deltas:?}");
        };
        assert_eq!(d0.0, 0);
        assert_eq!(d0.1.as_deref(), Some("call_a"));
        assert_eq!(d1.0, 1);
        assert_eq!(d1.1.as_deref(), Some("call_b"));
        assert_eq!(d2.0, 0);
        assert_eq!(d2.3.as_deref(), Some("a-args"));
        assert_eq!(d3.0, 1);
        assert_eq!(d3.3.as_deref(), Some("b-args"));
    }

    #[tokio::test]
    async fn doom_loop_collector_signals_land_on_completed_response() {
        use xai_grok_sampling_types::doom_loop::{
            DOOM_LOOP_CHECK_EVENT_TYPE, SAMPLE_CHECK_EVENT_DATA,
        };
        let collector = crate::doom_loop::DoomLoopSignalCollector::default();
        assert!(collector.absorb(DOOM_LOOP_CHECK_EVENT_TYPE, SAMPLE_CHECK_EVENT_DATA));
        let raw = stream::iter(vec![Ok(text_delta_event("hello")), Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            Some(collector),
        ))
        .await;

        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert_eq!(response.doom_loop_signals.len(), 1);
                let Some(signal) = response.doom_loop_signals.first() else {
                    panic!("expected doom loop signal: {response:?}");
                };
                assert_eq!(signal.raw, "tail_repetition:4@response");
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }

    /// An armed collector holding a confident signal aborts the attempt with a retryable doom-loop failure; all detector labels are emitted first.
    /// After `disarm_abort`, the same stream completes and the signals ride the response.
    #[tokio::test]
    async fn confident_signal_aborts_stream_unless_disarmed() {
        let confident = r#"{"type":"response.doom_loop_check","doom_loop_check":{"triggers":["tail_repetition:8@thinking","exact_repetition:42x3@thinking"]}}"#;

        let collector = crate::doom_loop::DoomLoopSignalCollector::default();
        assert!(collector.absorb("response.doom_loop_check", confident));
        let raw = stream::iter(vec![Ok(text_delta_event("hi")), Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            Some(collector),
        ))
        .await;
        assert!(matches!(
            events.get(events.len().saturating_sub(2)),
            Some(SamplingEvent::DoomLoopSignals { triggers, .. })
                if triggers == &[
                    "tail_repetition:8@thinking".to_string(),
                    "exact_repetition:42x3@thinking".to_string(),
                ]
        ));
        match events.last().unwrap() {
            SamplingEvent::Failed { error, .. } => {
                assert_eq!(
                    error.kind,
                    crate::events::SamplingErrorKind::DoomLoopDetected
                );
                assert!(error.is_retryable);
                assert_eq!(
                    error.doom_loop_triggers.as_deref(),
                    Some(["tail_repetition:8@thinking".to_string()].as_slice())
                );
            }
            other => panic!("expected Failed(DoomLoopDetected), got {other:?}"),
        }
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, SamplingEvent::Completed { .. }))
        );

        let collector = crate::doom_loop::DoomLoopSignalCollector::default();
        assert!(collector.absorb("response.doom_loop_check", confident));
        collector.disarm_abort();
        let raw = stream::iter(vec![Ok(text_delta_event("hi")), Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            Some(collector),
        ))
        .await;
        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert_eq!(response.doom_loop_signals.len(), 2);
            }
            other => panic!("expected Completed after disarm, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn doom_loop_signals_empty_without_collector_or_triggers() {
        let raw = stream::iter(vec![Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            None,
        ))
        .await;
        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert!(response.doom_loop_signals.is_empty());
            }
            other => panic!("expected Completed, got {other:?}"),
        }

        // A collector that never saw a trigger also leaves the field empty.
        let raw = stream::iter(vec![Ok(completed_event())]).boxed();
        let events = collect(stream_responses(
            raw,
            None,
            rid(),
            Duration::from_secs(60),
            Some(crate::doom_loop::DoomLoopSignalCollector::default()),
        ))
        .await;
        match events.last().unwrap() {
            SamplingEvent::Completed { response, .. } => {
                assert!(response.doom_loop_signals.is_empty());
            }
            other => panic!("expected Completed, got {other:?}"),
        }
    }
}
