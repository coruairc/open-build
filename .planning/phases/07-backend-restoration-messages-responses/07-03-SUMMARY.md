---
phase: 07-backend-restoration-messages-responses
plan: 03
subsystem: api
tags: [sampler, sse, tolerant-decode, responses-api, messages-api, opaque-items, neutral-ir, restore]

# Dependency graph
requires:
  - phase: 07-backend-restoration-messages-responses
    provides: Messages/Responses client paths and stream transforms, strict decoder, neutral converters (07-01, 07-02)
provides:
  - Envelope-first tolerant decoders for Messages and Responses SSE frames (`stream/decode.rs`)
  - `ResponsesStreamItem` stream type consumed by both the client and the Responses transform
  - `ConversationItem::OpaqueOutputItem { backend, item }` with the persisted `opaque_output_item` tag
  - `build_responses_input_json` ordered raw replay, carried on `CreateResponseWrapper.ordered_input`
  - Exhaustive-match arms across every `ConversationItem` consumer in the workspace
affects: [07-04 stop precedence and request conformance, 07-05 shell side calls and compaction, Phase 10 neutral model]

# Actuals (#2632) — same estimateTokens scale (chars/4 over the realized diff), never a harness token count.
actuals:
  tokens: 12169
  tasks: 3
  commits: 5
  plan_head_before: 713480f75749c63a7c03a418c5f62fde45d2b2bf
  plan_head_after: 69dd0908

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Envelope-first decode: JSON envelope -> type dispatch -> typed parse; unknown non-terminal frames skip, malformed JSON stays fatal"
    - "Tolerant terminal shadow: split `response.output`, retain unknown items as raw notices in output_index order, keep known items typed"
    - "Backend-tagged opaque replay: raw item is data on the Responses wire only, inserted at its conversation position"

key-files:
  created:
    - crates/codegen/xai-grok-sampler/src/stream/decode.rs
  modified:
    - crates/codegen/xai-grok-sampler/src/client.rs
    - crates/codegen/xai-grok-sampler/src/stream/mod.rs
    - crates/codegen/xai-grok-sampler/src/stream/responses.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs
    - crates/codegen/xai-grok-sampling-types/src/types.rs
    - crates/codegen/xai-chat-state/src/image_budget.rs
    - crates/codegen/xai-chat-state/src/actor/mutations.rs
    - crates/codegen/xai-chat-state/src/actor/state.rs
    - crates/codegen/xai-chat-state/src/actor/queries.rs
    - crates/codegen/xai-grok-shell/src/session/goal_evaluator.rs
    - crates/codegen/xai-grok-shell/src/session/compaction.rs
    - crates/codegen/xai-grok-shell/src/session/acp_session_impl/laziness_classifier.rs
    - crates/codegen/xai-grok-subagent-resolution/src/context.rs
    - crates/codegen/xai-compaction-transcript/src/lib.rs
    - crates/codegen/xai-grok-sampler/tests/test_actor.rs

key-decisions:
  - "Terminal Responses frames are decoded through a raw-JSON shadow: known output items stay typed, unknown items become notices returned immediately before the terminal event in output_index order"
  - "Structural defaults (sequence_number, created_at, id, model, object, output, status) are filled only when absent so usage, status, incomplete details, and error are never lost to a missing optional wrapper field"
  - "Opaque items are inserted immediately ahead of the trailing Assistant because response_to_conversation_items folds message text and tool calls into that trailing item; their relative output_index order is preserved"
  - "The strict deserialize_response_event was deleted; apply_terminal_event_overrides now takes the parsed JSON Value and is shared with the decoder"
  - "The ordered input travels on CreateResponseWrapper because create_response/create_response_stream_inner receive only the wrapper; both serialized bodies replace body.input from it"
  - "Test-only wrapping of typed events in ResponsesStreamItem (a local mod stream) keeps the existing transform tests focused on behavior"

patterns-established:
  - "Unknown provider surface is inert data: it never becomes a tool call, never aborts a turn, and is replayed only on the producing backend"
  - "Decoded stream items carry the union of typed events and raw unknown notices rather than extending the pinned closed enum"

requirements-completed: [BACKEND-02, BACKEND-03, BACKEND-04]

coverage:
  - id: D1
    description: "Envelope-first tolerant decoders: unknown non-terminal events, Messages blocks/deltas, and literal [DONE] are skipped; malformed JSON stays fatal"
    requirement: BACKEND-04
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/decode.rs#unknown_non_terminal_event_is_skipped"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/decode.rs#malformed_json_is_fatal"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/decode.rs#done_marker_is_skipped_outside_chat"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/decode.rs#unknown_message_block_and_delta_are_skipped"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/decode.rs#known_event_with_unparseable_payload_is_skipped"
        status: pass
    human_judgment: false
  - id: D2
    description: "Terminal Responses shadow retains unknown output items raw in output_index order and preserves usage, status, incomplete details, and error"
    requirement: BACKEND-04
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/decode.rs#terminal_unknown_item_notice_precedes_the_event"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/responses.rs#unknown_output_item_is_retained_raw"
        status: pass
    human_judgment: false
  - id: D3
    description: "Opaque neutral variant tagged with the producing backend; replays only on Responses in wire order and is dropped by the Messages and Chat converters"
    requirement: BACKEND-04
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs#opaque_output_item_serde_tag_round_trips"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs#opaque_replays_only_on_responses"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs#messages_and_chat_converters_drop_opaque_items"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/client.rs#opaque_item_replays_in_serialized_request_body"
        status: pass
    human_judgment: false
  - id: D4
    description: "Every exhaustive ConversationItem match in the workspace has an explicit arm and all dependent crates compile"
    requirement: BACKEND-04
    verification:
      - kind: other
        ref: "flock -w 900 /tmp/team-build.lock cargo check -p xai-chat-state -p xai-grok-shell -p xai-grok-subagent-resolution -p xai-compaction-transcript -p xai-grok-pager-bin"
        status: pass
      - kind: other
        ref: "flock -w 900 /tmp/team-build.lock cargo check -p xai-grok-tools"
        status: pass
    human_judgment: false
  - id: D5
    description: "Actor semantics: malformed JSON is fatal without retry, while an unknown Messages event is skipped and the turn completes without retry"
    requirement: BACKEND-04
    verification:
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/test_actor.rs#messages_unparseable_event_is_fatal_without_retry"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/test_actor.rs#messages_unknown_event_is_skipped"
        status: pass
    human_judgment: false
  - id: D6
    description: "A terminal response.completed with an empty message item preserves already-streamed text"
    requirement: BACKEND-04
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/stream/responses.rs#terminal_completed_preserves_streamed_text"
        status: pass
    human_judgment: false

# Metrics
duration: 14 min
completed: 2026-12-11
status: complete
---

# Phase 7 Plan 3: Envelope-first tolerant decoding and opaque output-item retention

**Both new backends now survive provider protocol drift: unknown non-terminal SSE frames and unknown terminal output items no longer abort a turn, malformed JSON stays a fatal typed error, and unknown Responses items are retained raw, tagged with their backend, and replayed only on the Responses wire in order.**

## Performance

- **Duration:** 14 min
- **Started:** 2026-12-11T21:38:23Z
- **Completed:** 2026-12-11T21:52:53Z
- **Tasks:** 3
- **Files modified:** 19 (1 created, 18 modified)

## Accomplishments

- Created `stream/decode.rs` with envelope-first decoders: unknown non-terminal Responses events, unknown Messages events/blocks/deltas, and a literal `[DONE]` frame all decode to `Skip`; malformed JSON remains a fatal non-retryable `SamplingError::Serialization`.
- Added a tolerant terminal shadow for `response.completed` / `response.incomplete` / `response.failed`: known output items stay typed, unknown items become raw notices in `output_index` order immediately before the terminal event, and usage, status, incomplete details, and error are always recovered (structural defaults fill only absent wrapper fields).
- Wired both SSE scans through the tolerant decoders. The Responses stream now yields `ResponsesStreamItem` (typed event or unknown raw item); the Messages stream yields typed events and consumes skips with a debug log. Chat Completions is untouched.
- Added `ConversationItem::OpaqueOutputItem { backend, item }` with the persisted `opaque_output_item` tag; `build_responses_input_json` replays Responses-tagged items verbatim at their conversation position, while the Messages and Chat converters drop them.
- Carried the ordered input on `CreateResponseWrapper.ordered_input` and rebuilt `body.input` in both serialized Responses paths, so opaque items reappear in wire order without touching the Chat or Messages bodies.
- Gave every exhaustive `ConversationItem` match in the workspace an explicit arm (token estimation counts the raw payload, byte accounting measures it, compaction assigns fingerprint tag 6, transcript role maps to Assistant, image/goal/laziness/fork paths skip it).
- Preserved streamed text when a terminal `response.completed` carries an empty message body, and added the actor-level malformed-versus-unknown distinction.

## Task Commits

Each task was committed atomically (TDD tasks carry a RED and a GREEN commit):

1. **Task 1 RED: failing tests for opaque output item retention** - `9b8d4070` (test)
2. **Task 1 GREEN: ordered Responses replay of opaque items** - `a3399a45` (feat)
3. **Task 2: exhaustive-match arms across the workspace** - `92306f1d` (feat)
4. **Task 3 RED: failing tests for envelope-first tolerant decoding** - `99461dc6` (test)
5. **Task 3 GREEN: tolerant decoders, wiring, transform, ordered input, actor tests** - `69dd0908` (feat)

**Plan metadata:** final metadata commit (`docs(07-03): complete ...`)

### TDD Notes

`workflow.tdd_mode` is `false` for this project, so the machine RED/GREEN gate is not enforced; the cycle was still run and recorded.

- **Task 1 RED (`9b8d4070`):** `opaque_replays_only_on_responses` failed on its assertion against the stub builder (`left: 0, right: 3`). Semantic assessment: the target test compiled, executed, and failed exactly on the planned replay assertion. GREEN `a3399a45` made the full 312-test `xai-grok-sampling-types --lib` suite pass.
- **Task 3 RED (`99461dc6`):** `unknown_non_terminal_event_is_skipped`, `malformed_json_is_fatal`, and `done_marker_is_skipped_outside_chat` failed on their planned assertions against stub decoders. Semantic assessment: each target failed on the expected behavior, not on discovery or setup. GREEN `69dd0908` made the full `xai-grok-sampler` suite pass.
- **Task 2** was a standard compile-driven sweep with no behavior tests of its own; its verification is the clean `cargo check` and the transcript suite.

## Files Created/Modified

- `crates/codegen/xai-grok-sampler/src/stream/decode.rs` - NEW: `DecodedResponsesEvent`, `ResponsesStreamItem`, `decode_responses_event`, `decode_terminal_responses_event`, `DecodedMessageEvent`, `decode_message_event`, terminal shadow and structural defaults
- `crates/codegen/xai-grok-sampler/src/client.rs` - tolerant scans in both SSE paths, `ResponsesStreamItem` return types, item classifier, ordered-input rebuild, body-replay test; removed the strict `deserialize_response_event`
- `crates/codegen/xai-grok-sampler/src/stream/responses.rs` - consumes `ResponsesStreamItem`, retains opaque items, streamed-text fallback, merges opaque siblings in wire order, wrapped inline tests plus two new behavior tests
- `crates/codegen/xai-grok-sampler/src/stream/mod.rs` - declares `decode` and re-exports `ResponsesStreamItem`
- `crates/codegen/xai-grok-sampler/tests/test_actor.rs` - malformed-JSON-heavy fatal test and the new unknown-event-skip test
- `crates/codegen/xai-grok-sampling-types/src/conversation.rs` - `OpaqueOutputItem` variant; `role`, `synthetic_reason`, `text_content`, image-strip, and cwd-rewrite arms; re-export of `build_responses_input_json`
- `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` - `build_responses_input_json`, typed-path skip arm, serde/replay/drop tests
- `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs` - canonical-caller drop and unreachable-arm documentation
- `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` - skip arm
- `crates/codegen/xai-grok-sampling-types/src/types.rs` - `CreateResponseWrapper.ordered_input` and its `None` seed
- `crates/codegen/xai-chat-state/src/{image_budget.rs,actor/mutations.rs,actor/state.rs,actor/queries.rs}` - zero/byte-count/label/no-op arms
- `crates/codegen/xai-grok-shell/src/session/{goal_evaluator.rs,compaction.rs,acp_session_impl/laziness_classifier.rs}` - skip, fingerprint tag 6, transcript skip
- `crates/codegen/xai-grok-subagent-resolution/src/context.rs` - background render skip
- `crates/codegen/xai-compaction-transcript/src/lib.rs` - role label `Assistant`

## Decisions Made

- The terminal shadow keeps known output items as their original raw JSON inside the typed event, so a known item's wire bytes are not round-tripped through Rust structs; only unknown items are split out.
- Opaque items are inserted immediately ahead of the trailing assistant. `response_to_conversation_items` folds message text and function calls into that trailing item, so exact per-`output_index` interleaving with folded content is not representable; preserving the opaque items' relative order is the stable, replayable choice.
- `apply_terminal_event_overrides` now takes the already-parsed JSON `Value` and is shared by the decoder; the strict `deserialize_response_event` had no remaining callers and was removed.
- No new dependency or manifest change; the Chat Completions scan and its wire suite are byte-for-byte unchanged.

## Deviations from Plan

None - plan executed exactly as written. The compiler forced two additional in-crate arms (`role()` and `synthetic_reason()`) that the plan's acceptance criterion "every exhaustive match in `xai-grok-sampling-types` has an arm" already covers.

## Issues Encountered

- None affecting execution. Unrelated untracked planning artifacts for phase 08 and two research cache files were left untouched, as required.

## Known Stubs

None introduced by this plan. The plan does not create placeholder values or unwired paths.

## Threat Surface Scan

No new security-relevant surface beyond the plan's threat model. The implemented mitigations are test-enforced:

- **T-7-07:** malformed JSON is a typed non-retryable error, never a panic (`malformed_json_is_fatal`); unknown events and items are inert and never become tool calls.
- **T-7-13:** the opaque variant carries the producing backend; only Responses-tagged items replay, and the Messages/Chat converters drop them (`opaque_replays_only_on_responses`, `messages_and_chat_converters_drop_opaque_items`). The raw value is inserted as data.
- **T-7-SC:** no package installs and no `Cargo.toml`/`Cargo.lock` change.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 07-04 can change stop precedence, tool identity, and request conformance on top of the tolerant stream: the decoder no longer rejects drift, and the terminal shadow guarantees a completed frame reaches the transform.
- 07-05 can consume `xai_grok_sampler::stream::ResponsesStreamItem` in the shell compaction path; both `conversation_stream_responses` and `create_response_stream` expose the same type.
- `build_responses_input_json` and `CreateResponseWrapper.ordered_input` are the single ordered-replay path; later request-conformance work should extend that builder rather than the typed converter.

## Self-Check: PASSED

- Created file exists: `crates/codegen/xai-grok-sampler/src/stream/decode.rs` — verified on disk.
- Commits exist and are ancestors of HEAD: `9b8d4070`, `a3399a45`, `92306f1d`, `99461dc6`, `69dd0908`.
- Plan verification re-run: `cargo test -p xai-grok-sampling-types --lib` (312 passed), `cargo test -p xai-grok-sampler --lib stream::` (75 passed), `cargo test -p xai-grok-sampler --test test_actor` (28 passed), full sampler suite 301 passed across 10 targets, dependent-crate `cargo check` finished, `cargo fmt --all --check` clean, no `Cargo.toml`/`Cargo.lock` in the plan diff.

---
*Phase: 07-backend-restoration-messages-responses*
*Completed: 2026-12-11*
