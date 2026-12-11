---
phase: 07-backend-restoration-messages-responses
plan: 01
subsystem: api
tags: [sampling-types, anthropic-messages, responses-api, stop-reason, converters, restore]

# Dependency graph
requires: []
provides:
  - Anthropic Messages wire module (`xai_grok_sampling_types::messages`) with validation and a real `none` tool choice
  - Three-variant `ApiBackend` with the ROADMAP capability values and the two header-carrying request wrappers
  - `build_messages_request` and the Responses converter (`response_to_conversation_items`, `patch_reasoning_text_types`, `extra_tool_entries`)
  - Twelve-variant neutral `StopReason` with `is_truncation`/`is_refusal` and truncation-aware `LengthPolicy::verdict`
  - Restored converter test suites and the seven deleted `test_support` helpers
affects: [07-02 sampler client and streams, 07-04 request conformance, 07-05 shell compaction arms, Phase 10 neutral reasoning]

# Actuals (#2632) — same estimateTokens scale (chars/4 over the realized diff), never a harness token count.
actuals:
  tokens: 41864
  tasks: 3
  commits: 3
  plan_head_before: 88cc2f9c2cd63c30f6ad9eb65d8e8b90de39e824
  plan_head_after: d58d93ec4c839464ea4e4458b6120d216adf8ae2

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Restore-from-parent (`git show 1eeb322d^:<path>`) with explicit divergence seams, never a revert of the deletion commit"
    - "Compile-order guard arms: fail closed with `InvalidConfiguration` rather than falling back to the Chat Completions path"

key-files:
  created:
    - crates/codegen/xai-grok-sampling-types/src/messages.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs
  modified:
    - crates/codegen/xai-grok-sampling-types/src/lib.rs
    - crates/codegen/xai-grok-sampling-types/src/types.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation.rs
    - crates/codegen/xai-grok-sampling-types/src/conversation/test_support.rs
    - crates/codegen/xai-grok-sampler/src/client.rs
    - crates/codegen/xai-grok-sampler/src/actor/request_task.rs
    - crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs

key-decisions:
  - "The two sampler match sites and the shell compaction test helper fail closed for Responses/Messages; 07-02 Task 3 and 07-05 Task 2 replace them, so no new backend can silently route to Chat Completions"
  - "`MessagesRequest::validate` returns static messages that name the field and rule, never a value (T-7-01)"
  - "`LengthPolicy::verdict` gates on `StopReason::is_truncation` so ContextWindowExceeded/Incomplete get the same fail-vs-salvage treatment as Length"

patterns-established:
  - "Backend capability honesty is test-enforced: `api_backend_serde_and_capabilities` and the cache-key wire test compare each helper against the actual serialized mapping"
  - "Restored test suites are wired in the same change as the converters they exercise (restore-order constraint S6)"

requirements-completed: [BACKEND-01, BACKEND-02, BACKEND-03, BACKEND-05, REASON-06]

coverage:
  - id: D1
    description: "Anthropic Messages wire module with max_tokens/budget validation and a real `none` tool choice"
    requirement: BACKEND-02
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/messages.rs#messages_request_validation_rejects_zero_max_tokens"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/messages.rs#messages_request_validation_rejects_budget_not_below_max_tokens"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/messages.rs#messages_request_validation_accepts_budget_below_max_tokens"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/messages.rs#tool_choice_param_none_serializes"
        status: pass
    human_judgment: false
  - id: D2
    description: "Three-variant ApiBackend with the ROADMAP capability values and the two request wrappers"
    requirement: BACKEND-01
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/types.rs#api_backend_serde_and_capabilities"
        status: pass
      - kind: other
        ref: "flock -w 900 /tmp/team-build.lock cargo check -p xai-grok-sampler -p xai-grok-shell --tests"
        status: pass
    human_judgment: false
  - id: D3
    description: "ConversationRequest converts to Messages (system/tool_use/tool_result/thinking) and Responses (flat tools, call_id pairing) requests; restored converter suites pass"
    requirement: BACKEND-03
    verification:
      - kind: unit
        ref: "cargo test -p xai-grok-sampling-types --lib (309 passed; conversation::messages_tests and conversation::responses_tests)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Twelve-variant StopReason with truncation/refusal helpers and truncation-aware LengthPolicy"
    requirement: BACKEND-05
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation.rs#neutral_stop_reason_classifies_truncation_and_refusal"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-sampling-types/src/conversation.rs#length_policy_verdict_uses_truncation_set"
        status: pass
    human_judgment: false
  - id: D5
    description: "Every target compiling the crate still builds against the extended enum, including the shell lib test target"
    requirement: REASON-06
    verification:
      - kind: other
        ref: "flock -w 900 /tmp/team-build.lock cargo check -p xai-grok-sampler -p xai-grok-shell --tests"
        status: pass
    human_judgment: false

# Metrics
duration: 9 min
completed: 2026-12-11
status: complete
---

# Phase 7 Plan 1: Messages wire types, three-variant ApiBackend, converters, extended StopReason

**Restored the Messages/Responses adapter foundation from `1eeb322d^`: the Anthropic wire module with request validation, a three-variant `ApiBackend`, both neutral-IR converters, the twelve-variant `StopReason`, and their full test suites — 309 library tests green with no dependency change.**

## Performance

- **Duration:** 9 min
- **Started:** 2026-12-11T21:18:19Z
- **Completed:** 2026-12-11T21:26:51Z
- **Tasks:** 3
- **Files modified:** 12 (5 created, 7 modified)

## Accomplishments

- Restored the 523-line Anthropic Messages wire module verbatim from the parent commit, then added `ToolChoiceParam::None` (serde tag `none`) and `MessagesRequest::validate` (positive `max_tokens`; thinking budget strictly below `max_tokens`) with static, value-free error messages.
- Restored the three-variant `ApiBackend` with the exact BACKEND-01 capability values (Messages: no native schema, no cache-key forwarding, 30,000,000-byte request cap) and both header-carrying request wrappers (`CreateResponseWrapper`, `MessagesRequestWrapper`) without serde derives.
- Restored `build_messages_request` and the Responses converter, wiring `mod messages`/`mod responses` and their re-exports while keeping every post-deletion addition (`REASONING_PLACEHOLDER`, `chat_response_message_to_conversation_items`, `ensure_reasoning_content_for_tool_calls`, `model_routing`).
- Extended the neutral `StopReason` to the twelve BACKEND-05 variants with `is_truncation`/`is_refusal`, and made `LengthPolicy::verdict` apply to the whole truncation set instead of only `Length`.
- Restored both converter suites (419 + 1,651 lines) and the seven deleted `test_support` helpers; restored seven cross-backend tests (cache-key honesty across all three backends, three-format JSON schema, Messages cache-breakpoint placement, multi-tco reasoning order, two prefix-stability tests, encrypted-less reasoning round-trip).
- Kept every dependent test target compiling by adding explicit fail-closed compile-order guards at the two sampler `ApiBackend` matches and the shell compaction test helper; no path silently routes a new backend to Chat Completions.

## Task Commits

Each task was committed atomically:

1. **Task 1: Restore Messages wire module and three-variant ApiBackend** - `258570cb` (feat)
2. **Task 2: Restore converters and extend StopReason** - `84801512` (feat)
3. **Task 3: Restore converter test suites and test_support helpers** - `d58d93ec` (test)

**Plan metadata:** final metadata commit (`docs(07-01): complete ...`)

_Note: Task 3 included a rustfmt-only follow-up on a line in `messages.rs` from Task 1, required by the `cargo fmt --all --check` gate._

## Files Created/Modified

- `crates/codegen/xai-grok-sampling-types/src/messages.rs` - restored Anthropic wire types; `None` tool choice; `MessagesRequest::validate`; inline tests
- `crates/codegen/xai-grok-sampling-types/src/lib.rs` - declares `pub mod messages;`
- `crates/codegen/xai-grok-sampling-types/src/types.rs` - three-variant `ApiBackend`, capability helpers, both request wrappers, capability test
- `crates/codegen/xai-grok-sampling-types/src/conversation.rs` - module wiring and re-exports, twelve-variant `StopReason`, truncation-aware `LengthPolicy::verdict`, restored cross-backend tests
- `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` - restored `build_messages_request`; `None` maps to `ToolChoiceParam::None`; inline test
- `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` - restored Responses request/response conversion (`instructions: None` kept for 07-04)
- `crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs` - restored 419-line Messages converter suite
- `crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs` - restored 1,651-line Responses converter suite
- `crates/codegen/xai-grok-sampling-types/src/conversation/test_support.rs` - five current helpers kept; seven parent helpers added
- `crates/codegen/xai-grok-sampler/src/client.rs` - fail-closed Responses/Messages arms in `conversation_collect_with_idle_timeout`
- `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` - fail-closed Responses/Messages arms in `run_one_attempt`
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs` - compile-order panic arms for Responses/Messages

## Decisions Made

- The sampler and shell compile-order arms fail closed (`InvalidConfiguration` / `unimplemented!`) instead of synthesizing a temporary Chat path, so a misrouted backend can never masquerade as Chat Completions. 07-02 Task 3 and 07-05 Task 2 replace them.
- `LengthVerdict` doc comments were updated to say "truncation-class" rather than "`Length`", matching the new gate; the salvage logic itself is byte-for-byte unchanged.
- Task 1's `api_backend_serde_and_capabilities` test checks serde names, round-trip, and all three capability helpers, matching BACKEND-01 exactly.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- The working tree carried unrelated pre-existing modifications outside this plan's file set (`scripts/evals/harness.py`, `report.py`, `run-baseline.sh`, `validate.py`, `.planning/state.json`, and an untracked `phases/08-*` directory). They were left untouched and are not part of Plan 07-01.
- `state.update-progress` declined: STATE.md names milestone `v0.2.0` but ROADMAP.md has no milestone headings. This is a pre-existing project-state inconsistency; the plan counter (`plan 2 of 5`, `completed_plans: 1`) advanced, but the progress bar text was left unchanged rather than restructure ROADMAP.md outside this plan's scope.

## Known Stubs

| File | Line | Reason |
|------|------|--------|
| `crates/codegen/xai-grok-sampler/src/client.rs` | 1263 | Responses/Messages arms in `conversation_collect_with_idle_timeout` return `InvalidConfiguration` until 07-02 Task 3 wires the real dispatch |
| `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` | 565 | Responses/Messages arms in `run_one_attempt` return `InitFailed(InvalidConfiguration)` until 07-02 Task 3 wires the real dispatch |
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs` | 45 | Messages/Responses `compaction_request_body` arms panic until 07-05 Task 2 restores the per-backend scripts |

These guards are intentional and named in the plan; they exist so the extended enum compiles everywhere before the dispatch lands. They prevent, rather than enable, silent fallback.

## Threat Surface Scan

No new security-relevant surface beyond the plan's threat model. `MessagesRequest::validate` returns static field/rule messages only (T-7-02/T-7-01); no credential or header values enter the restored types.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 07-02 can now restore the sampler client methods and stream transforms: `MessagesRequestWrapper`/`CreateResponseWrapper` and both converters exist, and the two fail-closed arms mark exactly where the real dispatch goes.
- 07-04 can layer request conformance (leading-System `instructions`, forced tool-choice thinking downgrade, version-gated sampling parameters) on the restored converters, whose parent assertions are intentionally kept for this wave.
- 07-05 Task 2 must replace the shell compaction test helper's panic arm; that file is the only remaining compile-order guard.

## Self-Check: PASSED

- Created files exist: `messages.rs`, `conversation/messages.rs`, `conversation/responses.rs`, `conversation/messages_tests.rs`, `conversation/responses_tests.rs` — all verified on disk.
- Commits exist and are ancestors of HEAD: `258570cb`, `84801512`, `d58d93ec`.
- Plan verification re-run: `cargo test -p xai-grok-sampling-types --lib` (309 passed / 0 failed), `cargo check -p xai-grok-sampler -p xai-grok-shell --tests` (finished), `cargo fmt --all --check` (clean), no `Cargo.toml`/`Cargo.lock` in the plan diff.

---
*Phase: 07-backend-restoration-messages-responses*
*Completed: 2026-12-11*
