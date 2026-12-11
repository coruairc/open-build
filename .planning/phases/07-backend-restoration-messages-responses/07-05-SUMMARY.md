---
phase: 07-backend-restoration-messages-responses
plan: 05
subsystem: api
tags: [shell, messages, responses, compaction, side-calls, refusal, truncation, session-proof, auth-default]
# Dependency graph
requires:
  - phase: 07-backend-restoration-messages-responses
    provides: Messages/Responses transforms, tolerant decoders, stop precedence, tool identity, request conformance (07-01..07-04)
provides:
  - Shell stop classification via is_refusal/is_truncation with a refusal-first CompletedStop
  - Messages auth default (AuthScheme::XApiKey) and reasoning-effort auto-enable at model resolution
  - Restored Messages side-call reasoning strip, compaction strip flags, and MCP file-form hiding
  - Per-backend compaction dispatch (Chat unchanged; Responses consumes ResponsesStreamItem; Messages reads raw wire events)
  - End-to-end session proof of the three-turn tool loop and side-call endpoints on both new backends
affects: [Phase 9 provider registry, Phase 10 neutral reasoning, Phase 12 tool policy, Phase 14 final gate]

# Actuals (#2632) — same estimateTokens scale (chars/4 over the realized diff), never a harness token count.
actuals:
  tokens: 19527
  tasks: 3
  # Measured `git rev-list --count <ledger>..HEAD`; the range also contains one unrelated concurrent
  # commit from another workstream (c9c7f951 phase 08/09 plans). This plan's own commits are 4.
  commits: 5
  plan_head_before: 1168777c72115efcd7d874caa6b70ca41d70335f
  plan_head_after: c9c7f951baa48e4ca227d5e68a9c8737d0563171

tech-stack:
  added: []
  patterns:
    - "Refusal-first CompletedStop: is_refusal wins, then is_truncation or an exhausted salvage budget, else EndTurn"
    - "Model-resolution auth default: an unset auth scheme on a Messages model becomes x-api-key on both construction paths"
    - "Backend-scoped predicates with one pure helper per rule, tested for all three backends"
    - "Compaction dispatch reads raw wire terminals per backend; LengthPolicy stays the single salvage authority"
    - "Session proof selects the wire from the sandbox config.toml, never from the mock catalog"

key-files:
  created:
    - crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs
  modified:
    - crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs
    - crates/codegen/xai-grok-shell/src/agent/config.rs
    - crates/codegen/xai-grok-shell/src/agent/config_tests.rs
    - crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs
    - crates/codegen/xai-grok-shell/src/session/compaction.rs
    - crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs
    - crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs
    - crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs
    - crates/codegen/xai-grok-shell/src/session/storage/jsonl/tests.rs
    - crates/codegen/xai-grok-shell/tests/acp_harness/mod.rs
    - crates/codegen/xai-grok-shell/Cargo.toml

key-decisions:
  - "The JSON-schema continuation gates stay on literal Length; LengthPolicy remains the single salvage authority, so only CompletedStop was widened to is_truncation"
  - "The Messages auth default is applied at both model-construction paths: ModelInfo::from_config (catalog entries) and ConfigModelOverride::apply (user [model.*] entries), because only the former reaches the unwrap_or_default collapse"
  - "A Responses incomplete content_filter is CompactFailure::Deterministic (non-retryable); max_output_tokens stays a truncated result"
  - "The session tool-loop proof scripts two tool-call rounds plus a text round (initial turn + two tool follow-ups), which is what makes three model requests and replays both tool results"
  - "Baseline behavior preserved: session_summary title routing stays on Chat Completions and response_include_extensions stays empty"
  - "The full workspace gate is deferred to the Phase 14 final gate per the orchestrator's time-budget instruction; only targeted suites were run"

patterns-established:
  - "One pure predicate per backend rule (strip reasoning, strip compaction, hide MCP file forms), each tested for Chat, Responses, and Messages"
  - "Sandbox config.toml is the authoritative backend selector in the ACP harness; the fallback test-model seed applies only when the disk config does not define it"

requirements-completed: [BACKEND-02, BACKEND-03, BACKEND-05, BACKEND-07]

coverage:
  - id: D1
    description: "Shell refusal/truncation stop classification, Messages x-api-key default, and Messages effort auto-enable"
    requirement: BACKEND-02, BACKEND-05
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-shell/src/agent/config_tests.rs#messages_backend_defaults_auth_to_x_api_key"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-shell/src/agent/config_tests.rs#messages_backend_auto_enables_reasoning_effort"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs#stop_classification_tests::{refusal_class_stops_are_reported_as_refusals,truncation_class_stops_are_reported_as_max_tokens,ordinary_stops_end_the_turn}"
        status: pass
      - kind: integration
        ref: "cargo test -p xai-grok-sampler --test test_actor (28 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Restored Messages side-call reasoning strip, both compaction strip flags, MCP file-form hiding, and per-backend compaction with truncation/content-filter semantics"
    requirement: BACKEND-02, BACKEND-03, BACKEND-07
    verification:
      - kind: unit
        ref: "crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs#messages_side_call_strips_reasoning_without_effort"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-shell/src/session/compaction.rs#messages_compaction_flags_strip_reasoning"
        status: pass
      - kind: unit
        ref: "crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs#messages_model_hides_mcp_file_forms"
        status: pass
      - kind: integration
        ref: "crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs#compaction_dispatches_per_backend / compaction_content_filter_is_not_retryable"
        status: pass
      - kind: integration
        ref: "cargo test -p xai-grok-shell --lib session::helpers::session_compact (50 passed, 1 ignored)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Session-level proof: a three-turn tool loop and side-call dispatch on Messages and Responses, with backend selection from the sandbox config.toml"
    requirement: BACKEND-07
    verification:
      - kind: e2e
        ref: "cargo test -p xai-grok-shell --features test-support --test test_non_chat_backends (4 passed)"
        status: pass
      - kind: unit
        ref: "cargo test -p xai-grok-shell --lib session:: (3536 passed, 4 ignored)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Full workspace gate green and scripts/test-gate.expected refreshed from that run"
    verification: []
    human_judgment: true
    rationale: "NOT RUN: the orchestrator terminated scripts/test-gate.sh for the time budget and directed that it be deferred to the Phase 14 final gate; the expected-count artifact is therefore intentionally not refreshed in this plan."

# Metrics
duration: 79 min
completed: 2026-12-12
status: complete
---

# Phase 7 Plan 5: Shell side-call dispatch, restored Messages predicates, and session proof

**The shell now classifies refusals and truncations correctly, resolves Messages models to x-api-key with effort enabled, dispatches compaction and every side call on the session's own backend, and proves full three-turn tool loops and side-call routing on both new wires against the mock.**

## Performance

- **Duration:** 1h 19m
- **Started:** 2026-12-11T22:08:56Z
- **Completed:** 2026-12-12T00:27:38+01:00 (2026-12-11T23:27:38Z)
- **Tasks:** 3
- **Files modified:** 12 (1 created, 11 modified)

## Accomplishments

- Classified stops with one vocabulary: `turn_refused` uses `StopReason::is_refusal` (Refusal + ContentFilter), and `completed_stop` reports `Refusal` first, then `MaxTokens` for any truncation-class stop or exhausted salvage budget, otherwise `EndTurn`. The JSON-schema continuation gates stay on literal `Length` with a comment naming `LengthPolicy` as the single salvage authority.
- Resolved the Messages auth default to `AuthScheme::XApiKey` on both model-construction paths (catalog `ModelInfo::from_config` and user `ConfigModelOverride::apply`), and auto-enabled `supports_reasoning_effort` in the Messages override merge while letting an explicit `false` win.
- Restored `should_strip_side_call_reasoning`, both compaction strip flags (via one pure helper), and `mcp_file_forms_hidden`, each scoped to Messages and tested against all three backends.
- Restored per-backend `generate_session_compact`: the Chat arm is unchanged; Responses consumes the 07-03 `ResponsesStreamItem` stream (typed `Event` vs skipped `UnknownOutputItem`), maps completed/incomplete/failed terminals, and classifies `content_filter` as deterministic; Messages accumulates `TextDelta` and treats `MaxTokens`/`ModelContextWindowExceeded` as truncated.
- Verified all six reasoning-effort compaction tests across the three backends, the per-backend dispatch (endpoint + summary + truncated), and the content-filter classification.
- Proved full sessions end-to-end: `test_non_chat_backends` selects the wire from `$DEEPSEEK_BUILD_HOME/config.toml` (never the mock catalog), completes a three-turn tool loop on Messages and Responses (two `read_file` calls plus a text turn, with each tool result observed in the next request), and keeps compaction plus title/turn-summary side calls on the session endpoint with zero Chat Completions traffic.

## Task Commits

Each task was committed atomically:

1. **Task 1: stop classification, Messages auth default, effort auto-enable** - `29305537` (feat)
2. **Task 1 follow-up: rustfmt the new tests** - `20bd2192` (style)
3. **Task 2: Messages side-call predicates and per-backend compaction** - `0b352e9e` (feat)
4. **Task 3: full-session proof on Messages and Responses** - `1a7b5481` (test)

**Plan metadata:** recorded by the final metadata commit (docs: complete plan).

_Note: `workflow.tdd_mode` is false for this project, so the machine RED/GREEN gate was not enforced and tasks were committed as one implementation+test commit each. A concurrent, unrelated workstream commit (`c9c7f951`, phase 08/09 plans) landed inside the measured commit range._

## Files Created/Modified

- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs` - `stop_is_refusal`/`completed_stop` helpers, the refusal-class gate, the truncation-class `CompletedStop`, continuation-gate comments, and the stop-classification tests
- `crates/codegen/xai-grok-shell/src/agent/config.rs` - `default_auth_scheme_for`, both auth-default sites, and the Messages reasoning-effort auto-enable
- `crates/codegen/xai-grok-shell/src/agent/config_tests.rs` - Messages auth and effort-default tests
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs` - restored reasoning-strip predicate and its test
- `crates/codegen/xai-grok-shell/src/session/compaction.rs` - `compaction_strips_reasoning` helper used by both strip flags, plus its test
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs` - `mcp_file_forms_hidden_for` helper, restored method, and its test
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs` - per-backend compaction match with Responses and Messages arms and the content-filter classification
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs` - restored all-backend reasoning-effort tests plus `compaction_dispatches_per_backend` and `compaction_content_filter_is_not_retryable`
- `crates/codegen/xai-grok-shell/src/session/storage/jsonl/tests.rs` - added the missing `OpaqueOutputItem` match arm so the shell test targets compile
- `crates/codegen/xai-grok-shell/tests/acp_harness/mod.rs` - `sandbox_agent_config` loads the sandbox-home `config.toml`; the fallback `test-model` seed applies only when absent
- `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs` - NEW: four session tests (two tool loops, two side-call proofs)
- `crates/codegen/xai-grok-shell/Cargo.toml` - the `test_non_chat_backends` test target with `required-features = ["test-support"]`

## Decisions Made

- **Continuation gates stay on `Length`:** `LengthPolicy` already applies to every truncation-class stop; widening the schema/length continuation gates would double-handle the stop. Only the reported `CompletedStop` was widened.
- **Auth default at two sites:** the plan anticipated one collapse site, but a `[model.*]` override never calls `ModelInfo::from_config`; applying the same rule in `ConfigModelOverride::apply` is required for user-defined Messages models to send `x-api-key`.
- **Responses `content_filter` is deterministic:** the same payload will be filtered again, so it is `CompactFailure::Deterministic`, while `max_output_tokens`/`max_prompt_tokens` stay truncation-class.
- **Tool-loop script shape:** the action text ("the initial user turn and the two tool-follow-up turns") requires two tool-call rounds plus a final text round; that is what yields three requests and replays both tool results.
- **Full gate deferred:** per the orchestrator's time-budget instruction, `scripts/test-gate.sh` was not completed and its expected-count artifact was not refreshed.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Missing `OpaqueOutputItem` match arm in JSONL tests**
- **Found during:** Task 1 (first `cargo test -p xai-grok-shell --lib` compile)
- **Issue:** `session/storage/jsonl/tests.rs` had three non-exhaustive `ConversationItem` matches after 07-03 added `OpaqueOutputItem`, so no shell library test could compile — and both this plan's Task 1/2 verifies depend on it.
- **Fix:** Added `ConversationItem::OpaqueOutputItem { .. } => "opaque_output_item"` at the three kind-mapping sites.
- **Files modified:** `crates/codegen/xai-grok-shell/src/session/storage/jsonl/tests.rs`
- **Verification:** all shell library suites below compile and pass
- **Committed in:** `29305537` (Task 1 commit)

**2. [Rule 2 - Missing Critical] Messages auth default on the user-override construction path**
- **Found during:** Task 1 (auth-default implementation)
- **Issue:** `[model.*]` overrides are built by `ConfigModelOverride::apply` from `ModelEntry::fallback`; they never pass through `ModelInfo::from_config`, so a user-defined Messages model would still send `Authorization: Bearer`.
- **Fix:** Applied the same Messages default at the end of `ConfigModelOverride::apply` when the resolved scheme is still the default.
- **Files modified:** `crates/codegen/xai-grok-shell/src/agent/config.rs`
- **Verification:** `messages_backend_defaults_auth_to_x_api_key` covers both construction paths
- **Committed in:** `29305537` (Task 1 commit)

**3. [Rule 1 - Bug] The plan's turn/side-call test filters match zero tests**
- **Found during:** Task 1/2 verification
- **Issue:** the canonical module paths are `session::acp_session::turn` and `session::acp_session::side_call`; `session::acp_session_impl::*` matches nothing.
- **Fix:** ran the canonical filters; both suites pass.
- **Files modified:** none (verification only)

**4. [Rule 1 - Bug] Tool-loop script shape produced two requests, not three**
- **Found during:** Task 3 first run
- **Issue:** scripting one tool call then text ends the turn after two model requests; the acceptance requires `>= 3` requests and the action text names two tool-follow-up turns.
- **Fix:** scripted two tool-call rounds plus a text round and asserted both tool results reach the next request.
- **Files modified:** `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs`
- **Verification:** `test_non_chat_backends` 4/4 pass
- **Committed in:** `1a7b5481` (Task 3 commit)

### Skipped Optional Restores

- Parent versions of `session_compact_large_body_tests.rs` and `session_compact_reasoning_compaction_regression_tests.rs` were not restored: the current files compile and pass against the restored helpers, while the parent extras targeted pre-07-03 event shapes. The existing large-body test remains `#[ignore]`d by design.

---

**Total deviations:** 4 auto-fixed (1 blocking, 1 missing critical, 2 bugs). **Impact:** Two files outside the declared list changed (`jsonl/tests.rs`, one added arm; and the second auth site inside a declared file). No dependency change, no new outbound destination, no architectural change.

## Issues Encountered

- **Full gate terminated:** `scripts/test-gate.sh` was stopped by the orchestrator for the time budget after reaching 111 green target blocks with no failures. The pty-harness targets each rebuilt `xai-grok-pager-bin` through `pager_binary()`, making the run pathologically slow. Per instruction it is recorded as NOT RUN and deferred to the Phase 14 final gate; `scripts/test-gate.expected` was intentionally not refreshed.
- **Concurrent workstream:** another workstream committed phase 08/09 plans (`c9c7f951`) inside this plan's commit range; no conflicts with the 07-05 files.

## Verification

| Command | Result |
|---|---|
| `cargo test -p xai-grok-sampler --tests` | **PASS** (exit 0) |
| `cargo test -p xai-grok-sampling-types --lib` | **PASS** (315 passed) |
| `cargo test -p xai-grok-shell --lib session::` | **PASS** (3536 passed, 4 ignored) |
| `cargo test -p xai-grok-shell --lib session::helpers::session_compact` | **PASS** (50 passed, 1 ignored) |
| `cargo test -p xai-grok-shell --lib session::acp_session::turn` | **PASS** (87 passed) |
| `cargo test -p xai-grok-shell --lib session::acp_session::side_call` | **PASS** (3 passed) |
| `cargo test -p xai-grok-shell --lib mcp_file_forms_hidden` | **PASS** (1 passed) |
| `cargo test -p xai-grok-shell --lib compaction_strip_reasoning` | **PASS** (1 passed) |
| `cargo test -p xai-grok-shell --features test-support --test test_non_chat_backends` | **PASS** (4 passed) |
| `cargo check -p xai-grok-shell --tests` | **PASS** |
| `cargo check -p xai-grok-pager-bin` | **PASS** |
| `cargo fmt --all --check` | **PASS** |
| `scripts/check-egress.sh --strict` | **PASS** (exit 0) |
| `scripts/test-gate.sh` (full workspace gate) | **NOT RUN** — terminated by the orchestrator for the time budget; deferred to the Phase 14 final gate |
| `scripts/test-gate.sh --refresh-expected` | **NOT RUN** — depends on the full gate |

## Known Stubs

None. No placeholder values, unwired paths, or skipped tests were introduced. The one ignored large-body test predates this plan.

## Threat Surface Scan

No new security-relevant surface beyond the plan's threat model; the mitigations are test-enforced:

- **T-7-10 (side-call credential/origin):** every side call uses the session's `SamplingClient`; the session proof asserts compaction and title/turn-summary requests stay on `/v1/messages` or `/v1/responses` with no Chat Completions fallback.
- **T-7-11 (stop handling / tool execution):** refusal and truncation classification is unit-tested; a refusal reports `Refusal`, a truncation-class stop reports `MaxTokens`, and the actor's refusal path is covered by `test_actor`.
- **T-7-12 (reasoning/MCP rejection loops):** the three backend-scoped predicates are tested for all three backends.
- **T-7-SC:** no dependency change and no `Cargo.lock` change; the only manifest edit is one `[[test]]` target. `scripts/check-egress.sh --strict` exits 0.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 7's shell-side integration is complete: the sampler and shell now agree on stop variants, tool identity, auth, and per-backend dispatch, and the session proof covers both new backends end to end.
- **Phase-gate debt:** the full workspace gate and `scripts/test-gate.expected` refresh are deferred to the Phase 14 final gate; targeted suites above are green.
- Phase 10 can build the neutral reasoning model on the restored predicates; Phase 9's provider registry should keep the session-client side-call rule.

## Self-Check

- Created file exists: `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs` — **FOUND**
- Commits exist and are ancestors of HEAD: `29305537`, `20bd2192`, `0b352e9e`, `1a7b5481` — verified with `git log`.
- Verification re-run before this summary: sampler `--tests` exit 0; sampling-types 315 passed; shell `session::` 3536 passed / 4 ignored; pager-bin check PASS; fmt clean; egress strict exit 0.
- Full gate NOT RUN, recorded above; no green claim made.

## Self-Check: PASSED

---
*Phase: 07-backend-restoration-messages-responses*
*Completed: 2026-12-12*
