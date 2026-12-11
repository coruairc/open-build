---
phase: 07-backend-restoration-messages-responses
plan: 02
subsystem: api
tags: [sampler, anthropic-messages, responses-api, sse, wiremock, actor-dispatch, restore]

# Dependency graph
requires:
  - phase: 07-backend-restoration-messages-responses
    provides: Messages wire types and wrappers, both neutral converters, twelve-variant StopReason (07-01)
provides:
  - Messages client path (`create_message`, `create_message_stream`, `conversation_stream_messages`, `conversation_messages`) with `anthropic-version` default, 8192 max_tokens fallback, and pre-send validation
  - Responses client path (`create_response`, `create_response_stream`, `conversation_stream_responses`, `conversation_responses`) with strict decoder, `store:false`, encrypted-reasoning include, flat tools
  - Restored Messages and Responses layer-2 transforms and their unit suites
  - Three-backend dispatch in `run_one_attempt` and `conversation_collect_with_idle_timeout`
  - Four new `SamplingConsumer` attribution variants
  - Restored actor backend tests (refusal no-retry-storm, fatal unparseable event, doom-loop replay, invalid-image strip)
affects: [07-03 tolerant decode, 07-04 stop precedence and request conformance, 07-05 shell side calls, Phase 9 header policy]

# Actuals (#2632) — same estimateTokens scale (chars/4 over the realized diff), never a harness token count.
actuals:
  tokens: 61265
  tasks: 3
  commits: 4
  plan_head_before: e20bee66c113ae2723867efac45290888abfb07b
  plan_head_after: add44d16b60934d36e0d0c97f94d37ca5dca6ea6

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Restore-from-parent (`git show 1eeb322d^:<path>`) with explicit divergence seams; never revert the deletion commit"
    - "Raw-SSE wire tests: provider bytes as inline literals, loopback wiremock only, request-byte assertions"
    - "Three-backend dispatch confined to the two documented sites (actor attempt and client collect)"

key-files:
  created:
    - crates/codegen/xai-grok-sampler/src/stream/messages.rs
    - crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs
    - crates/codegen/xai-grok-sampler/src/stream/responses.rs
    - crates/codegen/xai-grok-sampler/tests/messages_wire.rs
    - crates/codegen/xai-grok-sampler/tests/responses_wire.rs
  modified:
    - crates/codegen/xai-grok-sampler/src/client.rs
    - crates/codegen/xai-grok-sampler/src/stream/mod.rs
    - crates/codegen/xai-grok-sampler/src/stream_classify.rs
    - crates/codegen/xai-grok-sampler/src/attribution.rs
    - crates/codegen/xai-grok-sampler/src/actor/request_task.rs
    - crates/codegen/xai-grok-sampler/src/lib.rs
    - crates/codegen/xai-grok-sampler/tests/test_actor.rs

key-decisions:
  - "Kept the current Chat arm byte-identical, including its `doom_check` argument; the parent Chat arm passed `None`"
  - "The Messages `anthropic-version` default is inserted before the `extra_headers` loop so a configured header wins; no new `SamplerConfig` field"
  - "`ANTHROPIC_DEFAULT_MAX_TOKENS` is 8192 (not the parent's 128,000) and `MessagesRequest::validate` runs before every send"
  - "`stream_responses_tracked` stays crate-private; the module re-exports only `stream_responses` and the actor imports the tracked variant by path, as the parent did (a `pub use` of a `pub(crate)` item does not compile)"
  - "Kept the parent `[DONE]` defensive skip in both new SSE scans; terminal typed events stay authoritative and the wire tests terminate without `[DONE]`"
  - "This wave stays parent-faithful: refusal still collapses to ContentFilter and Responses tool calls still beat Incomplete; 07-04 changes both"

patterns-established:
  - "Each backend's wire suite proves the header split by request capture: x-api-key present and Authorization absent for Messages, the reverse for Responses"
  - "Wire tests assert the credential never appears in the serialized request body (threat T-7-04)"

requirements-completed: [BACKEND-02, BACKEND-03, BACKEND-05, BACKEND-06, REASON-06]

coverage:
  - id: D1
    description: "Messages backend completes a raw-SSE text-plus-tool exchange end-to-end through SamplingClient"
    requirement: BACKEND-03
    verification:
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/messages_wire.rs#messages_backend_streams_text_and_tool_call_end_to_end"
        status: pass
      - kind: unit
        ref: "cargo test -p xai-grok-sampler --lib stream::messages (24 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Messages request carries x-api-key, anthropic-version, a positive max_tokens, and top-level system"
    requirement: BACKEND-02
    verification:
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/messages_wire.rs#messages_request_carries_required_fields"
        status: pass
    human_judgment: false
  - id: D3
    description: "Responses backend completes a raw-SSE text-plus-function-call exchange end-to-end through SamplingClient"
    requirement: BACKEND-03
    verification:
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/responses_wire.rs#responses_backend_streams_text_and_tool_call_end_to_end"
        status: pass
      - kind: unit
        ref: "cargo test -p xai-grok-sampler --lib stream::responses (26 passed)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Responses request carries Bearer auth, store:false, encrypted-reasoning include, and flat function tools"
    requirement: BACKEND-06
    verification:
      - kind: integration
        ref: "crates/codegen/xai-grok-sampler/tests/responses_wire.rs#responses_request_carries_store_false_and_bearer"
        status: pass
    human_judgment: false
  - id: D5
    description: "Actor and collect paths dispatch all three backends; the Chat arm and its wire suite are unchanged"
    requirement: BACKEND-05
    verification:
      - kind: integration
        ref: "cargo test -p xai-grok-sampler --test test_actor (27 passed)"
        status: pass
      - kind: integration
        ref: "cargo test -p xai-grok-sampler --test chat_completions_wire (5 passed)"
        status: pass
      - kind: other
        ref: "cargo check -p xai-grok-pager-bin (finished)"
        status: pass
    human_judgment: false
  - id: D6
    description: "Attribution covers the four new consumers with credential-suffix-only fragments"
    requirement: BACKEND-05
    verification:
      - kind: unit
        ref: "cargo test -p xai-grok-sampler --lib (238 passed, including post_captures_bearer_tail_for_openai_compat)"
        status: pass
    human_judgment: false

# Metrics
duration: 8 min
completed: 2026-12-11
status: complete
---

# Phase 7 Plan 2: Sampler client, Messages/Responses stream transforms, three-backend dispatch

**Both new wire protocols now complete a raw-SSE text-plus-tool exchange end-to-end through `SamplingClient`, the actor and collect paths dispatch all three backends, and the DeepSeek Chat Completions suite is untouched and green.**

## Performance

- **Duration:** 8 min
- **Started:** 2026-12-11T21:28:12Z
- **Completed:** 2026-12-11T21:36:19Z
- **Tasks:** 3
- **Files modified:** 12 (5 created, 7 modified)

## Accomplishments

- Restored the 619-line Messages layer-2 transform with its 24-test suite, the 1,670-line Responses transform with its 26 inline tests, and the parent classifiers, all from `1eeb322d^`.
- Restored every client method for both backends: `create_message(_stream)`, `conversation_stream_messages`, `conversation_messages`, `create_response(_stream)`, `conversation_stream_responses`, `conversation_responses`, the strict Responses decoder with terminal overrides, and the request-body helpers.
- Added the `anthropic-version: 2023-06-01` default before `extra_headers` so a configured header wins, and made `apply_message_defaults` fill the model, apply the 8192 fallback, and run `MessagesRequest::validate` before send.
- Restored three-backend dispatch in `run_one_attempt` and `conversation_collect_with_idle_timeout`, replacing the 07-01 fail-closed guards while keeping the current Chat arm byte-identical.
- Restored four `SamplingConsumer` variants (`ResponsesStream`, `Responses`, `MessagesStream`, `Messages`) and the parent actor backend tests (refusal no-retry-storm, empty-refusal completion, unparseable-event fatal without retry, Responses doom-loop signal replay, invalid-image strip).
- Added two raw-SSE wire suites proving the required request bytes and the response path for each backend, including that the credential never reaches a request body.

## Task Commits

Each task was committed atomically:

1. **Task 1: Messages backend end-to-end through SamplingClient** - `613baafe` (feat)
2. **Task 2: Responses backend through SamplingClient and its stream transform** - `e64917f8` (feat)
3. **Task 3: Restore three-backend actor dispatch, attribution, re-exports, and actor tests** - `959dfcdc` (feat)
4. **Follow-up: credential-body security assertions** - `add44d16` (test)

**Plan metadata:** final metadata commit (`docs(07-02): complete ...`)

## Files Created/Modified

- `crates/codegen/xai-grok-sampler/src/stream/messages.rs` - restored Messages L2 transform (block accumulator, signature handling, narration, usage invariant, stop mapping)
- `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` - restored 24-test transform suite
- `crates/codegen/xai-grok-sampler/src/stream/responses.rs` - restored Responses L2 transform (strict typed events, doom-loop hooks, terminal mapping) with 26 inline tests
- `crates/codegen/xai-grok-sampler/src/client.rs` - Messages and Responses client sections, decoder, defaults, header default, three-arm collect dispatch
- `crates/codegen/xai-grok-sampler/src/stream/mod.rs` - `messages`/`responses` modules and re-exports
- `crates/codegen/xai-grok-sampler/src/stream_classify.rs` - restored Messages and Responses classifiers; Chat classifier unchanged
- `crates/codegen/xai-grok-sampler/src/attribution.rs` - four new consumer variants and endpoint strings
- `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` - Responses and Messages attempt arms
- `crates/codegen/xai-grok-sampler/src/lib.rs` - re-exports `stream_messages` and `stream_responses`
- `crates/codegen/xai-grok-sampler/tests/messages_wire.rs` - Messages end-to-end and request-byte tests
- `crates/codegen/xai-grok-sampler/tests/responses_wire.rs` - Responses end-to-end and request-byte tests
- `crates/codegen/xai-grok-sampler/tests/test_actor.rs` - restored backend tests and helpers; current Chat tests untouched

## Decisions Made

- The current Chat arm carries `doom_check` (post-deletion DeepSeek server-side support), so it was kept verbatim; only the two new arms follow the parent shape.
- `stream_responses_tracked` remains `pub(crate)` and is imported by path; a `pub use` of a crate-private item cannot compile.
- The parent `[DONE]` defensive skip was retained in both new scans; termination is still the typed terminal event, and the Responses wire test proves completion without `[DONE]`.
- Behavior stays parent-faithful for this wave by design: Messages `refusal` still collapses to `ContentFilter`, and Responses tool calls still beat `Incomplete`; 07-03 and 07-04 own those changes.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Added credential-body assertions to both wire suites**
- **Found during:** Post-Task-3 threat-model review (T-7-04)
- **Issue:** The threat register requires tests to assert the credential never reaches a request body; the planned wire tests only asserted the header split.
- **Fix:** Assert `!String::from_utf8_lossy(&request.body).contains("test-key")` in both request-byte tests.
- **Files modified:** `tests/messages_wire.rs`, `tests/responses_wire.rs`
- **Verification:** Both wire suites pass (2 + 2).
- **Committed in:** `add44d16`

**2. Minor plan/compiler mismatch: tracked Responses transform re-export**
- **Found during:** Task 2 (module wiring)
- **Issue:** The plan's action said `pub use responses::{stream_responses, stream_responses_tracked}`, but `stream_responses_tracked` is `pub(crate)` and a `pub use` of it does not compile.
- **Fix:** Re-export only `stream_responses`; the actor imports `crate::stream::responses::stream_responses_tracked`, exactly as the parent did. Both symbols remain exported from `responses.rs` at their parent visibilities.
- **Verification:** `cargo check -p xai-grok-pager-bin` and all four integration binaries pass.

---

**Total deviations:** 2 (1 missing critical, 1 plan wording correction)
**Impact on plan:** No scope creep; both preserve the plan's intent and tighten the security assertion.

## Issues Encountered

- None affecting execution. `cargo fmt --all` formatting was applied per crate as each task landed.

## Known Stubs

The three compile-order guards recorded in 07-01's Known Stubs table are resolved by this plan: the client collect guards and the actor attempt guards are now real dispatch. No new stubs were introduced.

## Threat Surface Scan

No new security-relevant surface beyond the plan's threat model. The wire tests now enforce the T-7-04 header split and body exclusion for both backends.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 07-03 can replace the strict decode paths with envelope-first tolerant decoders: `deserialize_response_event` is isolated in `client.rs`, and `stream/decode.rs` can be introduced without touching the request builders.
- 07-04 can change stop precedence, tool identity, and request conformance on top of the parent-faithful transforms and their suites.
- 07-05 can rely on `conversation_collect` dispatching all three backends for side calls; only the shell compaction arms and session wiring remain.

## Self-Check: PASSED

- Created files exist: `stream/messages.rs`, `stream/messages_tests.rs`, `stream/responses.rs`, `tests/messages_wire.rs`, `tests/responses_wire.rs` — verified on disk.
- Commits exist and are ancestors of HEAD: `613baafe`, `e64917f8`, `959dfcdc`, `add44d16`.
- Plan verification re-run: four integration binaries 36/36 pass; `cargo test -p xai-grok-sampler --lib` 238/238 pass; `cargo check -p xai-grok-pager-bin` finished; no `Cargo.toml`/`Cargo.lock` in the plan diff.

---
*Phase: 07-backend-restoration-messages-responses*
*Completed: 2026-12-11*
