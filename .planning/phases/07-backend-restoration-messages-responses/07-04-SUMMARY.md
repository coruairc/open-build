---
phase: 07-backend-restoration-messages-responses
plan: 04
subsystem: api
tags: [sampler, sse, stop-precedence, tool-identity, argument-validation, request-conformance, fixtures, anthropic-messages, openai-responses]

# Dependency graph
requires:
  - phase: 07-backend-restoration-messages-responses
    provides: Messages/Responses transforms, tolerant decoders, opaque item replay (07-01, 07-02, 07-03)
provides:
  - Messages stop mapping (Refusal/Pause/ContextWindowExceeded/StopSequence) and truncation/refusal precedence
  - Responses item-id tool accumulator, inverted terminal precedence, and authoritative argument validation
  - Messages content_block_stop argument validation and Responses done/terminal argument validation
  - Responses `instructions` from the leading System run, excluded from both input builders
  - Messages forced tool-choice downgrade under active thinking
  - anthropic-version >= 2026-10-21 sampling-parameter gate
  - 19 raw provider fixtures and the byte-boundary conformance property
affects: [07-05 shell side calls, Phase 10 neutral model, Phase 12 adaptive tool policy]

# Actuals (#2632) — same estimateTokens scale (chars/4 over the realized diff), never a harness token count.
actuals:
  tokens: 32416
  tasks: 3
  commits: 5
  plan_head_before: e5062e346f229496b41477303e1a07aca66e4304
  plan_head_after: 519d70628deddd0d76a6942d7472df4ee8e0986e

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Authoritative-point validation: finished tool arguments are parsed as JSON at the backend's done/stop frame; invalid payloads fail the turn non-retryably before a call can execute"
    - "Per-backend identity: Chat index, Messages block index, Responses item_id; output_index orders display indices only"
    - "Stop precedence: truncation-class keeps its variant (calls retained for LengthPolicy), refusal/filter drops calls, otherwise tool intent wins"
    - "Raw-byte fixture conformance: provider SSE bytes served whole and 1-byte chunked over loopback must decode identically"

key-files:
  created:
    - crates/codegen/xai-grok-sampler/tests/fixtures/messages/ (8 raw provider SSE files)
    - crates/codegen/xai-grok-sampler/tests/fixtures/responses/ (11 raw provider SSE files)
    - crates/codegen/xai-grok-sampler/tests/sse_decode.rs
  modified:
    - crates/codegen/xai-grok-sampler/src/stream/messages.rs
    - crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs
    - crates/codegen/xai-grok-sampler/src/stream/responses.rs
    - crates/codegen/xai-grok-sampler/src/client.rs
    - crates/codegen/xai-grok-sampler/src/actor/request_task.rs
    - crates/codegen/xai-grok-sampler/tests/messages_wire.rs
    - crates/codegen/xai-grok-sampler/tests/responses_wire.rs
    - crates/codegen/xai-grok-sampler/tests/test_actor.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation.rs (test-only assertion update)

key-decisions:
  - "Argument validation fails the turn before a Completed response can carry the call; streaming ToolCallDelta frames still flow because the finished payload is unknowable until the done/stop frame"
  - "Responses argument validation runs at function_call_arguments.done, output_item.done, and the terminal output array so no provider frame ordering can skip it"
  - "Refusal-class stops are treated as deterministic content-less turns in the actor, so a Messages refusal never triggers an empty-response retry storm"
  - "The effective anthropic-version is read from default_headers (compiled default or case-insensitive extra_headers override); unparseable values keep the default behavior"
  - "Responses max_prompt_tokens maps to ContextWindowExceeded and max_time_limit to Incomplete; max_output_tokens stays Length with raw 'max_tokens'"

patterns-established:
  - "Fixtures are raw provider bytes with event: lines; [DONE] is retained where a mock emits it and proven skippable"
  - "Every fixture is exercised whole and one byte at a time through a loopback server; the two projections must be equal"

requirements-completed: [BACKEND-02, BACKEND-03, BACKEND-05, BACKEND-06, REASON-06]

coverage:
  - id: D1
    description: "Stop precedence and the wire-producible stop table on both backends: truncation/incomplete beats tool intent; refusal/content_filter drops completed calls; raw wire reasons retained"
    requirement: BACKEND-05
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#stop_table_maps_wire_producible_variants"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#truncation_beats_tool_intent_on_messages"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#incomplete_beats_tool_intent_on_responses"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#refusal_drops_completed_tool_calls_on_messages"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#content_filter_drops_completed_tool_calls_on_responses"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/test_actor.rs#messages_refusal_stream_completes_with_single_request"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/test_actor.rs#messages_empty_refusal_completes_without_retry"
        status: pass
    human_judgment: false
  - id: D2
    description: "Per-backend parallel tool-call identity: Chat index, Messages block index, Responses item_id with output_index used only for display order"
    requirement: REASON-06
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#parallel_calls_keyed_by_block_index"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#parallel_calls_keyed_by_item_id"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#chat_parallel_calls_keyed_by_index"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/messages_wire.rs#messages_parallel_tool_use_yields_two_calls"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/responses_wire.rs#responses_parallel_function_calls_yield_two_calls"
        status: pass
    human_judgment: false
  - id: D3
    description: "Authoritative finished-argument validation on both wires: invalid JSON fails the turn non-retryably before a call executes; empty arguments stay the zero-arg convention"
    requirement: REASON-06
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#unparseable_tool_arguments_fail_the_turn"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#unparseable_responses_tool_arguments_fail_the_turn (fixtures/responses/unparseable_arguments.sse)"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#empty_tool_arguments_remain_the_zero_arg_convention"
        status: pass
    human_judgment: false
  - id: D4
    description: "Request conformance: Responses instructions from the leading System run only; Messages forced tool-choice downgrade under thinking; sampling parameters omitted at anthropic-version >= 2026-10-21"
    requirement: BACKEND-02, BACKEND-03
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs#instructions_carry_leading_system_only"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs#mid_history_system_item_stays_in_input"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs#forced_tool_choice_downgrades_when_thinking_active"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampler/src/client.rs#version_gate_omits_sampling_parameters"
        status: pass
    human_judgment: false
  - id: D5
    description: "Raw-SSE conformance over a 19-file provider-byte corpus: three-turn loops, retry classification, system placement, flat tools, call_id pairing, thinking/reasoning round-trips, non-streaming create bytes, byte boundary, and an unchanged Chat suite"
    requirement: BACKEND-06
    verification:
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/messages_wire.rs#messages_three_turn_tool_loop_replays_paired_calls"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/responses_wire.rs#responses_three_turn_tool_loop_replays_paired_calls"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/messages_wire.rs#messages_create_request_bytes"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/responses_wire.rs#responses_create_request_bytes"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/messages_wire.rs#messages_thinking_signature_round_trips"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/responses_wire.rs#responses_encrypted_reasoning_round_trips"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/messages_wire.rs#messages_retries_429_then_completes / messages_retries_5xx_then_completes / messages_400_is_not_retried"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/responses_wire.rs#responses_retries_429_then_completes / responses_retries_5xx_then_completes / responses_400_is_not_retried"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/sse_decode.rs#byte_boundary_matches_whole_body_for_every_fixture"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/chat_completions_wire.rs (5 passed, unchanged)"
        status: pass
    human_judgment: false

# Metrics
duration: 13 min
completed: 2026-12-11
status: complete
---

# Phase 7 Plan 4: Stop precedence, tool identity, request conformance, and raw-SSE conformance

**Both new backends now refuse to execute partial or invalid tool calls: truncation/filter/incomplete stops beat tool intent, per-backend identities yield exactly N validated calls, and a raw 19-file provider-byte corpus proves the request and SSE contracts byte-for-byte, including a one-byte-at-a-time decode property.**

## Performance

- **Duration:** 13 min
- **Started:** 2026-12-11T21:54:30Z
- **Completed:** 2026-12-11T22:07:39Z
- **Tasks:** 3
- **Files modified:** 33 (20 created: 19 fixtures + `sse_decode.rs`; 13 source/test files modified)

## Accomplishments

- Changed the Messages stop mapping to the dedicated neutral variants (`refusal` → `Refusal`, `pause_turn` → `Pause`, `model_context_window_exceeded` → `ContextWindowExceeded`, `stop_sequence` → `StopSequence`) and applied the required precedence: truncation-class stops keep their variant and calls (for `LengthPolicy` salvage), refusal-class stops drop the calls, otherwise tool intent wins.
- Made the Responses transform key its tool accumulator by the function-call `item_id`, with `output_index` used only to order display indices; `function_call_arguments.done`, `output_item.done`, and the terminal output array are all authoritative.
- Inverted Responses terminal precedence: incomplete/filter/truncation beats tool intent, `max_prompt_tokens` → `ContextWindowExceeded`, `max_time_limit` → `Incomplete`, `content_filter` → `ContentFilter` with calls dropped.
- Added authoritative finished-argument validation on both wires (`content_block_stop`; `function_call_arguments.done` / `output_item.done` / terminal output). Invalid JSON fails the turn with a non-retryable `Serialization` error before a call can complete; empty arguments remain the zero-arg convention.
- Folded the leading consecutive Responses System run into `instructions` (blank-line joined) and excluded exactly those items from both `build_responses_input` and `build_responses_input_json`; later System items stay input messages in order.
- Downgraded Messages `Required`/`Function` tool choices to `Auto` while thinking is active, and added the anthropic-version gate that omits `temperature`/`top_p`/`top_k` for 2026-10-21+ (default or case-insensitive `extra_headers` override).
- Added 8 raw Messages fixtures and 11 raw Responses fixtures plus expanded wire suites: three-turn tool loops with paired `tool_use`/`tool_result` and `function_call`/`function_call_output` replay, parallel calls, 429/5xx-vs-400 retry classification through the actor, top-level system placement, flat tool shapes, thinking-signature and encrypted-reasoning round-trips, non-streaming create request bytes, and `reasoning_content` absence.
- Added the byte-boundary property: every fixture is served whole and one byte at a time over loopback, and the normalized decoded outcome (stop, text, calls, reasoning, usage, opaque items, or non-retryable failure) must be identical.

## Task Commits

Each task was committed atomically (TDD tasks carry a RED and a GREEN commit):

1. **Task 1 RED: failing tests for stop precedence, tool identity, and argument validation** - `c7f1706e` (test)
2. **Task 1 GREEN: stop precedence, per-backend identity, argument validation** - `ae0d0118` (feat)
3. **Task 2 RED: failing request-conformance tests** - `7185ea9c` (test)
4. **Task 2 GREEN: instructions folding, tool-choice downgrade, version gate** - `4ccb7b38` (feat)
5. **Task 3: raw-SSE conformance suites, fixture corpus, byte boundary** - `519d7062` (test)

**Plan metadata:** final metadata commit (`docs(07-04): complete ...`)

### TDD Notes

`workflow.tdd_mode` is `false` for this project, so the machine RED/GREEN gate is not enforced; the cycle was still run and its evidence recorded here.

- **Task 1 RED (`c7f1706e`):** the target tests failed on their planned assertions — `refusal_*` returned `ContentFilter` where `Refusal` was asserted, `pause_turn_and_unknown...`/`model_context_window_exceeded...` mapped to the old variants, both `incomplete_beats_tool_intent_on_responses` and `content_filter_drops...` returned `ToolCalls`, `parallel_calls_keyed_by_item_id` routed args by display order (`tool_index 1` instead of `0`), the stop table saw the old mappings, and both unparseable-argument tests observed a `Completed` carrying invalid JSON. Semantic assessment: each target compiled, executed, and failed on the behavior under test (not setup or discovery). GREEN made the full `--lib stream::`, `--test sse_decode`, and `--test test_actor` suites pass.
- **Task 2 RED (`7185ea9c`):** `instructions_carry_leading_system_only`, `mid_history_system_item_stays_in_input`, `test_conversation_request_to_responses_api`, and `build_responses_input_preserves_multi_turn_ordering` saw the pre-folding input shape (`instructions: None`, leading `Sys` item), `forced_tool_choice_downgrades_when_thinking_active` saw `Any`/`Tool`, and `version_gate_omits_sampling_parameters` saw `temperature`/`top_p` on the body. Semantic assessment: all six failed on the planned assertions. GREEN made `xai-grok-sampling-types --lib` (315) and the sampler client filter (29) pass.

## Files Created/Modified

- `crates/codegen/xai-grok-sampler/src/stream/messages.rs` - neutral stop mapping; truncation/refusal precedence; block-stop argument validation helper
- `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` - updated refusal/pause/context-window expectations; inverted refusal precedence; JSON-complete truncation fixture
- `crates/codegen/xai-grok-sampler/src/stream/responses.rs` - item-id accumulator with output-index ordering fallback; arguments.done/output_item.done/terminal validation; inverted terminal precedence and mapping
- `crates/codegen/xai-grok-sampler/src/client.rs` - anthropic-version parser/gate clearing temperature/top_p/top_k; version-gate test
- `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` - refusal-class empty-response gate (`is_refusal`)
- `crates/codegen/xai-grok-sampler/tests/sse_decode.rs` - NEW: stop table, twelve-variant serde, parallel identity (all three backends), argument validation, fixture corpus, byte-boundary property
- `crates/codegen/xai-grok-sampler/tests/messages_wire.rs` - fixtures, three-turn loop, parallel, retry classification, thinking round-trip, create bytes, reasoning_content absence
- `crates/codegen/xai-grok-sampler/tests/responses_wire.rs` - fixtures, three-turn loop, parallel, retry classification, encrypted reasoning, create bytes, reasoning_content absence
- `crates/codegen/xai-grok-sampler/tests/test_actor.rs` - refusal assertions expect `StopReason::Refusal`
- `crates/codegen/xai-grok-sampler/tests/fixtures/messages/*.sse` - NEW: 8 raw Anthropic provider streams
- `crates/codegen/xai-grok-sampler/tests/fixtures/responses/*.sse` - NEW: 11 raw OpenAI Responses provider streams
- `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` - forced tool-choice downgrade under thinking
- `crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs` - downgrade test
- `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` - leading-System `instructions` folding; exclusion from both input builders
- `crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs` - instructions/ordering tests; restored assertions updated
- `crates/codegen/xai-grok-sampling-types/src/conversation.rs` - inline reasoning test assertion updated for the folded System item (test-only)

## Decisions Made

- **Interpreting "before any tool event":** streaming `ToolCallDelta` frames (id/name, argument fragments) still flow as they arrive; the finished payload is unknowable before the authoritative done/stop frame. The failure guard therefore fires before any `Completed` response can carry an executable call, and the tests assert that no completion carrying the invalid call exists. Buffering all deltas would break the streaming UI contract the transforms promise.
- **Responses argument validation runs at three points** (arguments.done, output_item.done, terminal output) instead of trusting a single frame ordering, so a provider that omits or reorders done frames still cannot slip invalid JSON through.
- **Refusal-class stops in the actor:** `content_filtered` now uses `StopReason::is_refusal()`, keeping the refusal no-retry-storm behavior after the mapping change (called out by 07-PATTERNS §22).
- **Version parsing is strict:** a value that does not parse as `YYYY-MM-DD` leaves the default behavior (sampling parameters kept) rather than guessing.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Actor empty-response gate did not recognize `Refusal`**
- **Found during:** Task 1 (stop precedence and tool identity)
- **Issue:** `messages_empty_refusal_completes_without_retry` began retrying after the mapping change because `request_task.rs` only exempted `ContentFilter` from the retryable empty-response class.
- **Fix:** Use `response.stop_reason.is_some_and(StopReason::is_refusal)` (covers `Refusal` and `ContentFilter`), exactly as 07-PATTERNS §22 requires for this phase.
- **Files modified:** `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` (outside the plan's declared file list)
- **Verification:** `cargo test -p xai-grok-sampler --test test_actor` (28 passed, including both refusal no-retry tests)
- **Commit:** `ae0d0118`

**2. [Rule 3 - Blocking] Restored inline test asserted the pre-folding input shape**
- **Found during:** Task 2 (request conformance)
- **Issue:** `conversation.rs::tests::reasoning_without_encrypted_content_round_trips_inline` expected the leading System item in `input` (4 items, reasoning at index 2); the instructions folding makes it 3 items at index 1.
- **Fix:** Updated the test's expected length and indices. Test-only change forced by the required behavior.
- **Files modified:** `crates/codegen/xai-grok-sampling-types/src/conversation.rs` (outside the plan's declared file list)
- **Verification:** `cargo test -p xai-grok-sampling-types --lib` (315 passed)
- **Commit:** `4ccb7b38`

**3. [Rule 1 - Bug] Existing truncation test relied on unparseable arguments**
- **Found during:** Task 1
- **Issue:** `max_tokens_with_tool_use_keeps_length_stop` used a silently truncated argument fragment (`{"x": "trunc`) and expected a completed turn. The new authoritative-argument rule fails such a turn, so the old test asserted behavior the requirements forbid.
- **Fix:** The truncation-precedence test now uses JSON-complete arguments (the case `LengthPolicy` can actually salvage); the unparseable case is covered by `unparseable_tool_arguments_fail_the_turn`.
- **Files modified:** `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` (declared file)
- **Verification:** `cargo test -p xai-grok-sampler --lib stream::` (76 passed)
- **Commit:** `ae0d0118`

**Total deviations:** 3 auto-fixed (2 Rule 1, 1 Rule 3). **Impact:** Two files outside the declared list changed (one production line, one test assertion); both are required by the plan's own acceptance criteria and recorded in 07-PATTERNS §22. No architectural change, no dependency change.

## Issues Encountered

- Wiremock 0.6.5 gives equal-priority mocks first-mounted precedence (not last-mounted), so the retry tests mount the one-shot error response before the success response. Noted in the test helpers.
- None affecting execution. Untracked `.planning/phases/08-*` and research cache files from another workstream were left untouched.

## Known Stubs

None. The plan introduces no placeholders, unwired paths, or skipped tests.

## Threat Surface Scan

No new security-relevant surface beyond the plan's threat model; the mitigations are test-enforced:

- **T-7-08 (tampering, tool arguments):** validated at the authoritative done point on both wires; refusal/filter drop calls; a truncation-class stop keeps the variant so `LengthPolicy` decides salvage; invalid JSON is a non-retryable `Serialization` failure before completion (`unparseable_*` tests).
- **T-7-09 (information disclosure, fixtures/tests):** fixtures carry provider payloads only; `fixture_corpus_is_complete_and_credential_free` asserts no `test-key`/`Bearer ` value, request-body assertions never print an authorization value, and `scripts/key-leak-check.sh --scan crates/codegen/xai-grok-sampler/tests/fixtures` passes. `reasoning_content` absence is asserted on both new wires.
- **T-7-SC (dependency installs):** no `Cargo.toml`/`Cargo.lock` change in the plan diff; the pinned `async-openai` fork stays at 0.33.1.
- `scripts/check-egress.sh --strict` exits 0.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 07-05 can build shell side-call dispatch on the hardened transforms: stop variants are stable, tool identities are correct, and invalid calls can no longer reach execution.
- The shell's refusal/truncation mapping should consume `StopReason::is_refusal()`/`is_truncation()` (already present from 07-01) for `turn_refused` and `CompletedStop`, as planned in 07-05.
- The fixture corpus and byte-boundary harness are reusable for later adapter work; later plans should extend the corpus rather than add inline SSE literals.

## Self-Check: PASSED

- Created files exist: `tests/sse_decode.rs`, 8 files under `tests/fixtures/messages/`, 11 under `tests/fixtures/responses/` — verified on disk and committed.
- Commits exist and are ancestors of HEAD: `c7f1706e`, `ae0d0118`, `7185ea9c`, `4ccb7b38`, `519d7062`.
- Plan verification re-run: `cargo test -p xai-grok-sampler --tests` (249 lib + 82 across 10 integration targets, all passed), `cargo test -p xai-grok-sampling-types --lib` (315 passed), `cargo test -p xai-grok-sampler --test chat_completions_wire` (5 passed), `cargo fmt --all --check` clean, `cargo clippy -p xai-grok-sampler -p xai-grok-sampling-types --all-targets` exit 0 with no errors (5 warnings, all pre-existing), `scripts/check-egress.sh --strict` exit 0, fixture key-leak scan PASS, no `Cargo.toml`/`Cargo.lock` in the plan diff.

---
*Phase: 07-backend-restoration-messages-responses*
*Completed: 2026-12-11*
