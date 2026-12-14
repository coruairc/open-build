---
phase: 07-backend-restoration-messages-responses
verified: 2026-12-14T10:23:00Z
status: passed
score: 5/5 success criteria verified
covered_files:
  - .planning/phases/07-backend-restoration-messages-responses/07-01-PLAN.md
  - .planning/phases/07-backend-restoration-messages-responses/07-01-SUMMARY.md
  - .planning/phases/07-backend-restoration-messages-responses/07-02-PLAN.md
  - .planning/phases/07-backend-restoration-messages-responses/07-02-SUMMARY.md
  - .planning/phases/07-backend-restoration-messages-responses/07-03-PLAN.md
  - .planning/phases/07-backend-restoration-messages-responses/07-03-SUMMARY.md
  - .planning/phases/07-backend-restoration-messages-responses/07-04-PLAN.md
  - .planning/phases/07-backend-restoration-messages-responses/07-04-SUMMARY.md
  - .planning/phases/07-backend-restoration-messages-responses/07-05-PLAN.md
  - .planning/phases/07-backend-restoration-messages-responses/07-05-SUMMARY.md
  - crates/codegen/xai-chat-state/src/actor/mutations.rs
  - crates/codegen/xai-chat-state/src/actor/queries.rs
  - crates/codegen/xai-chat-state/src/actor/state.rs
  - crates/codegen/xai-chat-state/src/image_budget.rs
  - crates/codegen/xai-compaction-transcript/src/lib.rs
  - crates/codegen/xai-grok-sampler/src/actor/request_task.rs
  - crates/codegen/xai-grok-sampler/src/attribution.rs
  - crates/codegen/xai-grok-sampler/src/client.rs
  - crates/codegen/xai-grok-sampler/src/lib.rs
  - crates/codegen/xai-grok-sampler/src/stream/decode.rs
  - crates/codegen/xai-grok-sampler/src/stream/messages.rs
  - crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs
  - crates/codegen/xai-grok-sampler/src/stream/mod.rs
  - crates/codegen/xai-grok-sampler/src/stream/responses.rs
  - crates/codegen/xai-grok-sampler/src/stream_classify.rs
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
  - crates/codegen/xai-grok-sampling-types/src/conversation.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs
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
  - crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs
  - crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs
  - crates/codegen/xai-grok-shell/src/session/storage/jsonl/tests.rs
  - crates/codegen/xai-grok-shell/tests/acp_harness/mod.rs
  - crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs
  - crates/codegen/xai-grok-subagent-resolution/src/context.rs
covered_digest: "v4:sha256:971680210344b960624a4edfe4ec1a93c16ce8bffc79249ac44b12fd5006aad3"
behavior_unverified: 0
overrides_applied: 0
deferred:
  - truth: "Full workspace gate (`scripts/test-gate.sh`) green and `scripts/test-gate.expected` refreshed"
    addressed_in: "Phase 14"
    evidence: "ROADMAP Phase 14: 'Final Gates, Evidence, Release Dry Run - Prove every invariant together with committed artifacts'; 07-05-SUMMARY.md D4 records the deferral per the orchestrator's time-budget decision. Targeted suites only were run for this verification."
---

# Phase 7: Backend Restoration (Messages + Responses) Verification Report

**Phase Goal:** Restore native Anthropic Messages and OpenAI Responses behind the adapter seam so a configured provider can run a full tool loop on either wire, with the existing DeepSeek Chat Completions path unchanged.
**Verified:** 2026-12-14T10:23:00Z
**Status:** passed
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | A provider configured with `api_backend = "messages"` completes a 3+ turn tool loop against a mock server, sending `{base}/messages` with `x-api-key`, a required `anthropic-version`, and validated `max_tokens` (`budget_tokens < max_tokens`) | ✓ VERIFIED | `ApiBackend::Messages` exists with serde name `messages` (`xai-grok-sampling-types/src/types.rs:1148-1156`); client posts to `endpoint("messages")`, inserts `x-api-key` for `AuthScheme::XApiKey` (`client.rs:618-630`), inserts default `anthropic-version: 2023-06-01` before `extra_headers` so it is overridable (`client.rs:637-642`), defaults `max_tokens` to 8192 and calls `MessagesRequest::validate` on both send paths (`client.rs:1762-1811`, `1935-1944`); validate enforces positive max_tokens and `budget_tokens < max_tokens` (`messages.rs:43-53`). `messages_wire` 9/9 passed, including `messages_request_carries_required_fields` (path, header split, 8192 fallback, top-level system) and `messages_three_turn_tool_loop_replays_paired_calls`. Session-level `messages_session_completes_three_turn_tool_loop` passed with backend selected from `config.toml`. Shell auth-default test `messages_backend_defaults_auth_to_x_api_key` passed in the 6,220-test lib run. |
| 2 | A provider configured with `api_backend = "responses"` completes the same loop with `store:false`, flat function tools, `instructions`, and `call_id`-paired function calls/outputs, reading usage from `response.completed` | ✓ VERIFIED | Responses path posts to `endpoint("responses")`; `apply_response_defaults` forces `store = Some(false)` when unset (`client.rs:1382-1385`); converter folds the leading System run into `instructions` and excludes it from input, emits flat `rs::Tool` function entries (`conversation/responses.rs:94-155`, `162-186`, `368-395`); function calls carry `call_id` and tool results pair on `call_id` (`responses.rs:31-43`, `282-330`); usage is mapped from the terminal response (`stream/responses.rs:711-719`). `responses_wire` 9/9 passed, including `responses_request_carries_store_false_and_bearer`, `responses_three_turn_tool_loop_replays_paired_calls` (instructions, no duplicate system input, paired call/output ids, flat tools on all 3 turns), and `responses_parallel_function_calls_yield_two_calls`. Session-level `responses_session_completes_three_turn_tool_loop` passed. |
| 3 | Against raw-SSE fixtures, unknown non-terminal events and unknown output items never abort a turn, and a truncation, filter or incomplete stop beats tool intent — an incomplete tool call is never executed | ✓ VERIFIED | Envelope-first decoders skip unknown non-terminal frames and `[DONE]`, keep malformed JSON fatal, and split unknown terminal output items into raw notices in `output_index` order (`stream/decode.rs:1-164`, `203-235`); unit tests `unknown_non_terminal_event_is_skipped`, `unknown_message_block_and_delta_are_skipped`, `terminal_unknown_item_notice_precedes_the_event` pass, plus `unknown_output_item_is_retained_raw` (`stream/responses.rs:1021-1049`). Actor test `messages_unknown_event_is_skipped` completes with one attempt and no retry; `test_actor` 28/28 passed. Stop precedence: truncation-class keeps its variant over tool intent, refusal/filter clears accumulated calls (`stream/messages.rs:538-547`, `stream/responses.rs:779-846`); finished arguments are validated at the authoritative done/stop frame and unparseable payloads fail the turn non-retryably (`messages.rs:393-410`, `607-619`; `responses.rs:482`, `589`, `701`). `sse_decode` 14/14 passed, including `truncation_beats_tool_intent_on_messages`, `incomplete_beats_tool_intent_on_responses`, `refusal_drops_completed_tool_calls_on_messages`, `content_filter_drops_completed_tool_calls_on_responses`, and `unparseable_tool_arguments_fail_the_turn`. All 19 raw fixtures (8 Messages + 11 Responses) decode identically whole and one byte at a time (`byte_boundary_matches_whole_body_for_every_fixture`). |
| 4 | Parallel tool calls on each of the three backends produce exactly N validated results keyed by that protocol's own identity (Chat `index`, Messages block `index`, Responses `item_id`) | ✓ VERIFIED | Messages keys accumulators by content-block index (`stream/messages.rs:118-125`, `230-232`, `319-322`); Responses keys by `item_id` with `output_index` only as a display/order fallback (`stream/responses.rs:271-275`, `434-438`); Chat's positional `index` path is unchanged (`stream/chat_completions.rs` has no diff since `main`). `sse_decode` tests `parallel_calls_keyed_by_block_index` (2 started calls -> 2 results with exact ids/names/args), `parallel_calls_keyed_by_item_id` (a delta deliberately carrying the other call's `output_index` still routes by item id), and `chat_parallel_calls_keyed_by_index` all passed; `messages_wire`/`responses_wire` parallel tests also passed. |
| 5 | Compaction, title, recap, turn-summary and prompt-suggestion side calls complete a session on a Messages or Responses model, and the existing Chat Completions suite is unchanged | ✓ VERIFIED | Session proof `messages_side_calls_use_the_messages_endpoint` / `responses_side_calls_use_the_responses_endpoint` passed: real ACP sessions saw compaction (`xai-compact-*`), title/turn-summary (`xai-title-refresh-*` / `xai-turn-summary-*`) requests on `/v1/messages` or `/v1/responses` and zero Chat Completions requests. Per-backend compaction dispatch exists for all three arms (`session/helpers/session_compact.rs:477`, `585`, `724`) and passed in the 6,220-test shell lib run (incl. `session_compact_reasoning_effort_tests`). Recap and prompt suggestion use the same per-backend `conversation_collect` dispatch with the session/config backend (`recap.rs:513-547`, `690-850`; `client.rs:2324-2333`), and the Messages side-call reasoning-strip predicate is unit-tested (`side_call.rs:91-97`, `182-202`); they do not have a dedicated non-Chat session-level test (see Residual Risks). Chat unchanged: `chat_completions_wire` 5/5 and the Chat actor tests in `test_actor` 28/28 passed; the Chat stream transform has no diff since `main`, and the Chat converter's only change is an exhaustive arm that drops the Responses-only opaque item (`conversation/chat_completions.rs:178-186`, `213-217`). |

**Score:** 5/5 success criteria verified (0 present, behavior-unverified)

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | Full workspace gate `scripts/test-gate.sh` green; `scripts/test-gate.expected` refresh | Phase 14 | ROADMAP Phase 14 "Final Gates, Evidence, Release Dry Run"; 07-05-SUMMARY.md D4 records the orchestrator's deferral. Not run here by instruction. |

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/codegen/xai-grok-sampling-types/src/messages.rs` | Anthropic wire types, `ToolChoiceParam::None`, request validation | ✓ EXISTS + SUBSTANTIVE | 523+ lines; `MessagesRequest::validate` rejects zero `max_tokens` and `budget_tokens >= max_tokens`; inline tests pass. |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` | Conversation -> Messages request/response conversion | ✓ EXISTS + SUBSTANTIVE | Top-level `system`, flat `input_schema` tools, `tool_use`/`tool_result` blocks, thinking/signature; 419-line restored suite in `messages_tests.rs`. |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` | Conversation -> Responses conversion | ✓ EXISTS + SUBSTANTIVE | `instructions` folding, flat function tools, `call_id` pairing, `patch_reasoning_text_types`; 1,651-line restored suite in `responses_tests.rs`. |
| `crates/codegen/xai-grok-sampler/src/client.rs` | Messages/Responses client paths and per-backend defaults | ✓ EXISTS + SUBSTANTIVE | `create_message*`, `create_response*`, `conversation_*` methods; auth/version headers; `store:false`; anchors. |
| `crates/codegen/xai-grok-sampler/src/stream/messages.rs` | Messages SSE transform, stop mapping, argument validation | ✓ EXISTS + SUBSTANTIVE | block-index accumulators, signature handling, truncation/refusal precedence, authoritative JSON validation. |
| `crates/codegen/xai-grok-sampler/src/stream/responses.rs` | Responses SSE transform, item-id identity, terminal precedence | ✓ EXISTS + SUBSTANTIVE | item-id tool map, unknown item retention, incomplete classification, argument validation at done/output_item/done/terminal. |
| `crates/codegen/xai-grok-sampler/src/stream/decode.rs` | Envelope-first tolerant decoders | ✓ EXISTS + SUBSTANTIVE | Unknown non-terminal skip, malformed-JSON fatal, `[DONE]` skip, terminal shadow with ordered notices. |
| `crates/codegen/xai-grok-sampler/tests/{messages_wire,responses_wire,sse_decode}.rs` | Raw-SSE and request-byte conformance | ✓ EXISTS + SUBSTANTIVE | 9 + 9 + 14 tests passed; 19 raw provider fixtures exercised. |
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs` | Per-backend compaction dispatch | ✓ EXISTS + SUBSTANTIVE | Chat/Responses/Messages arms; Responses consumes `ResponsesStreamItem`, Messages reads raw wire events. |
| `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs` | Session-level 3-turn loop and side-call proof | ✓ EXISTS + SUBSTANTIVE | 4 tests passed (Messages/Responses loops and side calls). |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|----|--------|---------|
| `ApiBackend::Messages` config | `/v1/messages` request | `SamplingClient::endpoint("messages")` + `apply_message_defaults` | ✓ WIRED | Wire tests assert path `/v1/messages`; session test proves a disk `api_backend = "messages"` selects the wire. |
| `ApiBackend::Responses` config | `/v1/responses` request | `SamplingClient::endpoint("responses")` + `apply_response_defaults` | ✓ WIRED | Wire tests assert path and `store:false`; session test proves disk selection. |
| Messages/Responses SSE bytes | Neutral `ConversationResponse` | `decode_message_event` / `decode_responses_event` -> stream transforms | ✓ WIRED | Raw fixtures decode whole and 1-byte chunked identically; actor and wire suites pass. |
| Neutral `ConversationResponse` | Tool execution / next request | shell turn loop + `ConversationItem` replay | ✓ WIRED | Session tests assert second/third requests carry the prior call ids and results. |
| Side-call settings | Per-backend sampling client | `prepare_side_call`, `resolve_aux_sampler_config`, `recap_sampling_client`, reconstructed session config | ✓ WIRED | Title/turn-summary/compaction observed on the non-Chat endpoint; recap/prompt-suggestion call the same `conversation_collect` dispatch. |
| Existing Chat Completions path | Unchanged behavior | `stream/chat_completions.rs` (no diff), converter opaque-arm only | ✓ WIRED | `chat_completions_wire` 5/5, `test_actor` 28/28, shell lib 6,220 passed. |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Sampling types (ApiBackend, Messages validation, StopReason, converters, test_support) | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampling-types --lib` | 315 passed; 0 failed; 0 ignored | ✓ PASS |
| Sampler unit suites (stream messages/responses, decode, actor internals) | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampler --lib` | 249 passed; 0 failed; 0 ignored | ✓ PASS |
| Messages wire conformance | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampler --test messages_wire` | 9 passed; 0 failed | ✓ PASS |
| Responses wire conformance | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampler --test responses_wire` | 9 passed; 0 failed | ✓ PASS |
| Tolerant decode, stop table, parallel identity, byte boundary | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampler --test sse_decode` | 14 passed; 0 failed | ✓ PASS |
| Actor dispatch, refusal no-retry, three-backend attempts | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampler --test test_actor` | 28 passed; 0 failed | ✓ PASS |
| Chat Completions regression | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampler --test chat_completions_wire` | 5 passed; 0 failed | ✓ PASS |
| Shell unit suites (session::, config, helpers::session_compact, stop classification) | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-shell --lib` | 6,220 passed; 0 failed; 4 ignored | ✓ PASS |
| Session-level 3-turn loops and side calls on both new wires | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-shell --features test-support --test test_non_chat_backends` | 4 passed; 0 failed | ✓ PASS |
| Binary composition root compiles | `flock -w 900 /tmp/team-build.lock cargo check -p xai-grok-pager-bin` | Finished `dev` profile in 1m 13s; exit 0 | ✓ PASS |
| Workspace formatting | `cargo fmt --all --check` | exit 0 | ✓ PASS |
| Disk guard before builds | `scripts/disk-guard.sh` | 823 GB free (minimum 60 GB) | ✓ PASS |
| Full workspace gate | `scripts/test-gate.sh` | NOT RUN — explicitly deferred to Phase 14 by decision; do not run | DEFERRED |

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| BACKEND-01 | 07-01 | `ApiBackend` has ChatCompletions/Responses/Messages with serde names and per-variant capabilities | ✓ SATISFIED | `types.rs:1148-1185`; `api_backend_serde_and_capabilities` in 315 passing lib tests. |
| BACKEND-02 | 07-01/02/04/05 | Messages path, `x-api-key`, `anthropic-version`, validated `max_tokens`, top-level system, tool blocks, thinking/signature, full-prompt usage | ✓ SATISFIED | `messages_wire` 9/9; `messages_backend_defaults_auth_to_x_api_key`; `messages_backend_auto_enables_reasoning_effort`; usage sums input + cache read + cache creation (`stream/messages.rs:520-535`). |
| BACKEND-03 | 07-01/02/04/05 | Responses path, `store:false`, input items, flat tools, `instructions`, `reasoning.effort`, call_id pairing, usage from `response.completed`, incomplete/failed mapping | ✓ SATISFIED | `responses_wire` 9/9; converter and stream inspections; session test. |
| BACKEND-04 | 07-03/04 | Tolerant SSE decode, unknown events skipped, unknown items retained, terminal frames cannot discard streamed content, no `[DONE]` assumption | ✓ SATISFIED | `decode.rs` tests, `unknown_output_item_is_retained_raw`, `terminal_completed_preserves_streamed_text`, fixture `[DONE]` corpus. |
| BACKEND-05 | 07-01/04/05 | Twelve-variant `StopReason` with raw reason; truncation/filter/incomplete beats tool intent; incomplete call never executed | ✓ SATISFIED | `conversation.rs:763-804`; precedence and argument-validation tests in the 14 passing `sse_decode` tests; shell refusal/truncation classification tests in 6,220 lib tests. |
| BACKEND-06 | 07-02/04 | Each backend passes raw-SSE and request-byte conformance: create, stream, parallel, thinking, usage, 429/5xx, 3+ turn loop, path/auth/required fields/system/tool schema | ✓ SATISFIED | 9 + 9 wire tests incl. create-byte, 429 retry, 3-turn loop, parallel, thinking/signature or encrypted reasoning; 19-fixture corpus. |
| BACKEND-07 | 07-05 | Compaction, title, recap, turn-summary, prompt-suggestion side calls dispatch per backend and complete a non-Chat session | ✓ SATISFIED | Session proof for compaction/title/turn-summary; per-backend compaction dispatch tests; recap/prompt-suggestion wired through the same tested `conversation_collect` dispatch. |
| REASON-06 | 07-01/02/04/05 | Per-backend tool identity (Chat index, Messages block index, Responses item_id; output_index ordering only); done/stop authoritative; N calls -> N validated results | ✓ SATISFIED | Three identity tests in `sse_decode`; wire parallel tests; authoritative argument validation and non-retryable failure tests. |

**Coverage:** 8/8 Phase 7 requirements satisfied. (BACKEND-08 is mapped to Phase 9 and is not part of Phase 7.)

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| — | — | No new TBD/FIXME/XXX markers in Phase 7 changes | — | None |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs` | 2222 | Pre-existing `TODO` about usage None understating spend | ℹ️ Info | Predates Phase 7 (commit `bb7f39d58`, 2026-08-31); line unchanged by this phase. |

No phase-introduced stubs: the three temporary fail-closed arms recorded in 07-01 were replaced by 07-02/07-05 as planned.

### Human Verification Required

None required for the Phase 7 success criteria — all five are exercised by automated wire, stream, actor, and session-level tests.

Optional manual item (not a gate, listed in `07-VALIDATION.md` as manual-only): a live-provider smoke against real Messages/Responses endpoints with throwaway keys. Status: NOT RUN (needs real provider keys and network). The mock-server contract is the phase gate.

### Gaps Summary

**No gaps found.** All five roadmap success criteria and all eight Phase 7 requirements are supported by passing targeted tests and code inspection.

Residual risks / coverage notes (non-blocking, no functional gap found):
1. Recap and prompt-suggestion do not have a dedicated non-Chat session-level integration test. They call the same `SamplingClient::conversation_collect` dispatch that is proven per backend by `test_actor`, `messages_wire`, and `responses_wire`, and the Messages side-call reasoning-strip predicate is unit-tested; a future harness could add a `/recap` + prompt-suggestion case to `test_non_chat_backends.rs` for symmetry.
2. `MessagesRequest::validate` treats empty tool arguments as the zero-arg convention; truncation-before-first-argument-delta cases are salvaged by `LengthPolicy` as `{}` and rejected by shell tool-argument validation before execution. This matches the documented design (`conversation.rs:607-623`, `stream/messages.rs:393-410`) and is covered by `empty_tool_arguments_remain_the_zero_arg_convention` and `max_tokens_tool_use_without_arg_deltas_collects_empty_arguments`.
3. D3 ("unknown backend values stay fatal") is satisfied by the derived serde enum (no `#[serde(other)]`, unknown variant is a deserialization error) but has no dedicated regression test; this is a pitfall-embedding item, not a success criterion.
4. The full workspace gate and `scripts/test-gate.expected` refresh are intentionally deferred to Phase 14 (see Deferred Items).

## Verification Metadata

**Verification approach:** Goal-backward from ROADMAP Phase 7 success criteria and REQUIREMENTS.md BACKEND-01..07 / REASON-06, with targeted crate-level verification only.
**Must-haves source:** ROADMAP.md Phase 7 success criteria (5) + Phase 7 requirements (8).
**Automated checks:** 11 command groups run, 11 passed, 0 failed. Exact counts: 315 + 249 + 9 + 9 + 14 + 28 + 5 + 6,220 + 4 tests passed; `cargo check` and `cargo fmt --check` exit 0. `scripts/test-gate.sh`: NOT RUN by explicit deferral.
**Human checks required:** 0. Optional live-provider smoke: NOT RUN.
**Environment:** branch `open-build`, HEAD `2d7cd9e3`, Rust 1.94.0, shared target dir, all heavy runs wrapped in `flock -w 900 /tmp/team-build.lock`; disk guard showed 823 GB free.
**Baseline:** only two pre-existing untracked `.planning/research/.cache/*.json` files; no source files modified during verification.
**Total verification time:** ~25 min.

---
*Verified: 2026-12-14T10:23:00Z*
*Verifier: Claude (subagent)*
