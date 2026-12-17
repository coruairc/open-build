---
phase: 07-backend-restoration-messages-responses
reviewed: 2026-12-17T00:12:30Z
depth: standard
files_reviewed: 63
files_reviewed_list:
  - crates/codegen/xai-chat-state/src/actor/mutations.rs
  - crates/codegen/xai-chat-state/src/actor/queries.rs
  - crates/codegen/xai-chat-state/src/actor/state.rs
  - crates/codegen/xai-chat-state/src/image_budget.rs
  - crates/codegen/xai-compaction-transcript/src/lib.rs
  - crates/codegen/xai-grok-sampler/src/actor/request_task.rs
  - crates/codegen/xai-grok-sampler/src/attribution.rs
  - crates/codegen/xai-grok-sampler/src/client.rs
  - crates/codegen/xai-grok-sampler/src/lib.rs
  - crates/codegen/xai-grok-sampler/src/stream_classify.rs
  - crates/codegen/xai-grok-sampler/src/stream/decode.rs
  - crates/codegen/xai-grok-sampler/src/stream/messages.rs
  - crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs
  - crates/codegen/xai-grok-sampler/src/stream/mod.rs
  - crates/codegen/xai-grok-sampler/src/stream/responses.rs
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/context_window.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/in_band_error.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/max_tokens.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/parallel_tool_use.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/ping_and_unknown_event.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/refusal.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/text_and_tool.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/messages/thinking_signature.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/failed.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/incomplete_content_filter.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/incomplete_max_output_tokens.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/parallel_function_calls.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/ping.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/reasoning_encrypted.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/refusal.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/text_and_tool.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/unknown_event.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/unknown_output_item.sse
  - crates/codegen/xai-grok-sampler/tests/fixtures/responses/unparseable_arguments.sse
  - crates/codegen/xai-grok-sampler/tests/messages_wire.rs
  - crates/codegen/xai-grok-sampler/tests/responses_wire.rs
  - crates/codegen/xai-grok-sampler/tests/sse_decode.rs
  - crates/codegen/xai-grok-sampler/tests/test_actor.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/test_support.rs
  - crates/codegen/xai-grok-sampling-types/src/lib.rs
  - crates/codegen/xai-grok-sampling-types/src/messages.rs
  - crates/codegen/xai-grok-sampling-types/src/types.rs
  - crates/codegen/xai-grok-shell/Cargo.toml
  - crates/codegen/xai-grok-shell/src/agent/config.rs
  - crates/codegen/xai-grok-shell/src/agent/config_tests.rs
  - crates/codegen/xai-grok-shell/src/session/acp_session_impl/laziness_classifier.rs
  - crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs
  - crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs
  - crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs
  - crates/codegen/xai-grok-shell/src/session/compaction.rs
  - crates/codegen/xai-grok-shell/src/session/goal_evaluator.rs
  - crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs
  - crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs
  - crates/codegen/xai-grok-shell/src/session/storage/jsonl/tests.rs
  - crates/codegen/xai-grok-shell/tests/acp_harness/mod.rs
  - crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs
  - crates/codegen/xai-grok-subagent-resolution/src/context.rs
findings:
  critical: 4
  warning: 3
  info: 0
  total: 7
  necessity: 0
status: issues_found
---

# Phase 07: Code Review Report

**Reviewed:** 2026-12-17T00:12:30Z
**Depth:** standard
**Files Reviewed:** 63
**Status:** issues_found

## Summary

Reviewed the Messages and Responses restoration against diff base `35cbda9e38fbd298959f703af0f72924b61dc6c5`: wire converters, tolerant SSE decode, both stream transforms, compaction, and the new `OpaqueOutputItem` / `RedactedThinking` state. Auth headers redact `x-api-key`, and in-band HTTP errors stay typed. The restored replay path still drops or reorders provider state the next request is required to echo, and one turn scanner aborts the rest of a transcript when it sees an opaque item.

No necessity findings. The new match arms are reachable: opaque items are persisted and inserted on the live Responses path.

## Critical Issues

### CR-01: Unknown Responses items are replayed in the wrong output order

**File:** `crates/codegen/xai-grok-sampler/src/stream/responses.rs:839-853`
**Issue:** `split_output_items` records each unknown item's original `output_index`, and the comment here says replay preserves that order. The insert loop discards the index (`for (_, item)`) and always splices immediately before the trailing assistant. `response_to_conversation_items` has already placed `Reasoning` and `BackendToolCall` siblings ahead of that assistant, so an unknown item that the provider emitted before those siblings is replayed after them. The next Responses request therefore does not echo `output` order. Prefix-cache identity breaks, and a provider that binds an unknown item to the preceding reasoning item sees a different transcript than it produced. The retained-raw test only covers a lone unknown item, so this interleaving is untested.
**Fix:** Keep the original index and merge, instead of clustering every opaque item in front of the assistant.

```rust
// Pair each kept conversation item with the output index it came from
// (response_to_conversation_items must return those indices; the collapsed
// Assistant owns the index of its message / function_call items).
// Then stable-merge opaque notices by output_index:
let mut merged = Vec::with_capacity(items.len() + opaque_items.len());
let mut opaques = opaque_items.into_iter().peekable();
for (kept_index, item) in indexed_items {
    while opaques.peek().is_some_and(|(idx, _)| idx.is_some_and(|i| i < kept_index)) {
        let (_, raw) = opaques.next().expect("peeked");
        merged.push(ConversationItem::OpaqueOutputItem {
            backend: ApiBackend::Responses,
            item: raw,
        });
    }
    merged.push(item);
}
merged.extend(opaques.map(|(_, raw)| ConversationItem::OpaqueOutputItem {
    backend: ApiBackend::Responses,
    item: raw,
}));
```

### CR-02: Redacted thinking is parsed and then dropped, so the next Messages turn cannot echo it

**File:** `crates/codegen/xai-grok-sampler/src/stream/messages.rs:259-262`
**Issue:** `ContentBlock::RedactedThinking` exists so a stream containing one still deserializes (`messages.rs:151-155`). The transform then discards the opaque `data` blob and never emits a conversation item. `build_messages_request` only replays a `ConversationItem::Reasoning` whose `encrypted_content` is a thinking signature and whose `id` and `content` are empty (`conversation/messages.rs:282-291`). It has no `redacted_thinking` arm. With thinking enabled, Anthropic requires every prior thinking block — including `redacted_thinking` — to be sent back unchanged. A safety redaction therefore succeeds this turn and fails the next request (or, if the provider is lenient, silently continues without the block it asked to be echoed). Signed thinking is replayed; redacted thinking is not.
**Fix:** Carry the blob on the reasoning item (or a dedicated field) and emit it as `redacted_thinking` when building the next Messages request. Do not require a non-empty signature for that variant.

```rust
ContentBlock::RedactedThinking { data } => {
    blocks.insert(index, BlockState { /* mark redacted, store data */ });
}
// On ContentBlockStop, push a ReasoningItem whose encrypted_content is the
// redacted blob and whose id is a sentinel the converter recognizes, then:
ContentBlock::RedactedThinking { data: signature.to_owned() }
```

### CR-03: An opaque item aborts subagent turn scanning and drops every later turn

**File:** `crates/codegen/xai-grok-subagent-resolution/src/context.rs:116-130`
**Issue:** `stream_responses` inserts `OpaqueOutputItem` immediately before the assistant (CR-01). `count_complete_turns` skips only `Reasoning` and `BackendToolCall` before expecting an assistant. An opaque sibling fails that check and `break`s the scan. The comment at line 94 says the two turn-boundary scanners must move together; `render_item_to_background` was updated to ignore opaque items (line 327) but this scanner was not. Every complete turn after the first opaque item is omitted from the forked subagent background, with no error. Histories that never contain an opaque item still count correctly, which is why existing tests pass.
**Fix:** Treat opaque items like the other non-user siblings in both skip loops.

```rust
while items.get(i).is_some_and(|item| {
    matches!(
        item,
        ConversationItem::Reasoning(_)
            | ConversationItem::BackendToolCall(_)
            | ConversationItem::OpaqueOutputItem { .. }
    )
}) {
    i += 1;
}
```

Apply the same arm to the post-assistant loop at lines 134-141.

### CR-04: Messages compaction accepts a refusal as the new summary

**File:** `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs:794-833`
**Issue:** The Responses arm returns `CompactFailure::Deterministic` for `incomplete_details.reason == "content_filter"` (lines 697-702) so a filtered payload cannot replace history. The Messages arm records `stop_reason` from `message_delta` and never inspects it. A `refusal` stop that streamed text (the `refusal.sse` fixture text is `I can't help with that.`) falls through to `Ok(output)` whenever `content` is non-empty (line 823). Callers of `generate_session_compact` then install that text as the compacted history. A provider refusal during compaction deletes the conversation and substitutes the refusal. Empty refusals only retry as a transient empty response; the non-empty case is the data-loss path.
**Fix:** Classify refusal the same way Responses classifies `content_filter`, before building `CompactOutput`.

```rust
xai_grok_sampling_types::messages::MessageStreamEvent::MessageDelta { delta, .. } => {
    if let Some(sr) = delta.stop_reason {
        if matches!(sr, xai_grok_sampling_types::messages::StopReason::Refusal) {
            return Err(CompactFailure::Deterministic(
                acp::Error::internal_error().data(format!(
                    "{COMPACT_FAILED_PREFIX}refusal: the provider refused the compaction response"
                )),
            ));
        }
        truncated = matches!(
            sr,
            xai_grok_sampling_types::messages::StopReason::MaxTokens
                | xai_grok_sampling_types::messages::StopReason::ModelContextWindowExceeded
        );
        stop_reason = Some(sr.wire_str());
    }
}
```

## Warnings

### WR-01: `conversation_item_to_chat_message` panics on a persisted variant

**File:** `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs:183-186`
**Issue:** `OpaqueOutputItem` is a real, serialized `ConversationItem` (replay and JSONL). `conversation_to_chat_messages` filters it before calling this function, but the function is public and `unreachable!`s on the variant. `crates/codegen/xai-grok-shell/src/bin/chat-history-downgrade.rs:78-79` deserializes each history row and calls `conversation_item_to_chat_message` directly. A session that retained an unknown Responses item crashes that tool instead of downgrading. The same panic exists for `Reasoning`, which the bin already has to special-case; the new variant was given the same panic without a caller update.
**Fix:** Return a synthetic assistant text (or skip) instead of panicking, and filter the variant in the downgrade bin the way `conversation_to_chat_messages` does.

```rust
ConversationItem::OpaqueOutputItem { .. } => ChatRequestMessage {
    role: Role::Assistant,
    content: MessageContent::Text(String::new()),
    name: None,
    tool_calls: Vec::new(),
    tool_call_id: None,
    model_id: None,
    reasoning_content: None,
},
```

### WR-02: Hosted Responses calls other than web/x/code-interpreter are dropped on replay

**File:** `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs:78-81`
**Issue:** `McpCall` increments `backend_tool_count` and is then discarded. The `_ => {}` arm does the same for `ComputerCall`, `ShellCall`, `LocalShellCall`, `ApplyPatchCall`, `FileSearchCall`, and compaction items. This client sets `previous_response_id: None` and replays `input` (`conversation/responses.rs:147`, `build_responses_input`). A hosted call that is not echoed is absent from the next request, so the provider either rejects the transcript or the model repeats the call without its result. Web, x-search, and code-interpreter calls are preserved; MCP is not, despite a live MCP client in this tree.
**Fix:** Persist those output items as `OpaqueOutputItem { backend: Responses, item }` (raw JSON of the original item) so `build_responses_input_json` replays them verbatim, instead of counting and dropping them.

### WR-03: Prefire fingerprint ignores opaque payload bytes

**File:** `crates/codegen/xai-grok-shell/src/session/compaction.rs:77-88`
**Issue:** `fingerprint_prefix` hashes a tag and `text_content()`. `ConversationItem::text_content` for `OpaqueOutputItem` is always empty (`conversation.rs:1432`). Two prefixes that differ only in the retained raw item produce the same fingerprint, so a cached two-pass NOTE₁ can be reused after the unknown output item changes. The tag arm was added so the new variant compiles; it does not cover the bytes that actually ride the wire.
**Fix:** Hash the serialized opaque JSON (and its backend) in addition to the tag.

```rust
ConversationItem::OpaqueOutputItem { backend, item } => {
    tag.hash(&mut h);
    backend.hash(&mut h);
    item.to_string().hash(&mut h);
}
```

---

_Reviewed: 2026-12-17T00:12:30Z_
_Reviewer: the agent (gsd-code-reviewer)_
_Depth: standard_
