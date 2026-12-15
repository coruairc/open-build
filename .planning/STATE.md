---
gsd_state_version: "1.0"
milestone: v0.2.0
milestone_name: Open Build
current_phase: 9
current_phase_name: Provider Registry + Per-Provider Credentials + Key-to-Host Binding
status: in progress
stopped_at: "Phase 8 verified passed (13/13) and closed 2026-12-15; Phase 9 execution starting at 09-01"
last_updated: "2026-12-15T16:33:22Z"
last_activity: 2026-12-15
last_activity_desc: Phase 8 complete — gate green, cleanup wave committed, verified 13/13; Phase 9 next
state_head: 2be9e12d
progress:
  total_phases: 8
  completed_phases: 2
  total_plans: 15
  completed_plans: 10
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-11)

**Core value:** One key in, a trustworthy daily coding agent out: the right model on every turn, zero traffic to any host you did not configure, and a release you can install with confidence.
**Current focus:** Phase 9 — Provider Registry + Per-Provider Credentials + Key-to-Host Binding

## Current Position

Phase: 9 (Provider Registry + Per-Provider Credentials + Key-to-Host Binding) — STARTING
Plan: 09-01 (registry crate + origin validation + synthesized deepseek provider) next; 09-01..09-05 strictly sequential
Status: Phase 8 closed 2026-12-15 (verified passed 13/13, RENAME-01..11 satisfied, full gate green at ebabcd4a, cleanup wave 28728a7d..ebabcd4a)
Last activity: 2026-12-15 — Phase 8 verification + closeout

Progress: [████░░░░░░] 2/8 phases; 10/15 planned plans

## Performance Metrics

**Velocity:** reset for v0.2.0. v0.1.0 shipped 33/34 plans in 20 days; see MILESTONES.md.

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| - | - | - | - |

**Recent Trend:**
- Last 5 plans: —
- Trend: —

*Updated after each plan completion*
**Per-Plan Metrics:**

| Plan | Duration | Tasks | Files |
|------|----------|-------|-------|
| Phase 7 P01 | 9 min | 3 tasks | 12 files |
| Phase 7 P2 | 8 min | 3 tasks | 12 files |
| Phase 07 P03 | 14 min | 3 tasks | 19 files |
| Phase 07 P04 | 13 min | 3 tasks | 33 files |
| Phase 07 P05 | 79 min | 3 tasks | 12 files |

## Accumulated Context

### Decisions

Full log in PROJECT.md Key Decisions. Locked for v0.2.0:

- Build order: restore backends → rename → registry + binding → neutral model layer → routing → super-harness → harness quality → gates.
- Registry and key-to-host binding ship in one phase; binding never lags the registry.
- Routing is `off` by default; one decision per user prompt, held across all rounds; a pin always wins; the sampler-side routing opinion is deleted.
- Unknown/unpriced model shows "unpriced" with no estimate (D14 amended); cost is priced from `UsageLedger.by_model` keyed by the served catalog id.
- Cross-provider reasoning drops with a visible note; refuse only when the provider requires preservation; never fabricate signatures or encrypted content.
- No native Gemini backend in v0.2.0 (Gemini works through an OpenAI-compatible gateway); no vector index; no parallel writers without disjoint scopes.
- Canonical repo is `coruairc/open-build`; `DEEPSEEK_API_KEY` stays the DeepSeek provider key; `xai-grok-*` crate names stay (D2).
- The milestone does not publish `v0.2.0`; the author publishes. No new outbound destination: `check-egress.sh --strict` and `key-leak-check.sh` stay green.
- Restored backends come from `1eeb322d^` as-is; reasoning is neutralized in Phase 10, not during restoration.
- [Phase 7]: Sampler and shell compile-order arms fail closed for Responses/Messages until 07-02 Task 3 and 07-05 Task 2 wire the real dispatch
- [Phase 7]: Kept the current Chat arm byte-identical (doom_check); the restored Responses and Messages arms follow the parent shape
- [Phase 7]: Messages default: anthropic-version 2023-06-01 inserted before extra_headers (config wins), 8192 max_tokens fallback, MessagesRequest::validate before send
- [Phase 7]: stream_responses_tracked stays crate-private; the actor imports it by path because a pub use of a pub(crate) item cannot compile
- [Phase 7]: 07-02 is parent-faithful: Messages refusal maps to ContentFilter and Responses tool calls beat Incomplete; 07-03 and 07-04 own tolerance and precedence changes
- [Phase 7]: Wire suites assert the auth header split and that the credential never appears in a request body (T-7-04)
- [Phase 7]: The 07-01 sampler compile-order guards are now replaced by real three-backend dispatch; only the shell compaction test guard remains for 07-05 Task 2
- [Phase 07]: Tolerant terminal decode splits unknown Responses output items into raw notices before the terminal event and preserves usage, status, incomplete details, and error
- [Phase 07]: Opaque output items replay only on the Responses wire and are inserted ahead of the trailing assistant to preserve output_index order
- [Phase 07]: CreateResponseWrapper.ordered_input rebuilds both serialized Responses bodies from build_responses_input_json; the strict decoder was removed
- [Phase 07]: Argument validation fails the turn before a Completed response can carry the call; streaming ToolCallDelta frames still flow because the finished payload is unknowable until the done/stop frame
- [Phase 07]: Responses argument validation runs at function_call_arguments.done, output_item.done, and the terminal output array so no provider frame ordering can skip it
- [Phase 07]: Refusal-class stops are deterministic content-less turns in the actor, so a Messages refusal never triggers an empty-response retry storm
- [Phase 07]: The effective anthropic-version is read from default_headers (compiled default or case-insensitive extra_headers override); unparseable values keep the default behavior
- [Phase 07]: Responses max_prompt_tokens maps to ContextWindowExceeded and max_time_limit to Incomplete; max_output_tokens stays Length with raw max_tokens
- [Phase 07]: JSON-schema continuation gates stay on literal Length; LengthPolicy is the single salvage authority, so only CompletedStop was widened to is_truncation
- [Phase 07]: The Messages auth default applies on both model-construction paths (catalog from_config and user [model.*] apply) so a user-defined Messages model sends x-api-key
- [Phase 07]: A Responses incomplete content_filter is CompactFailure::Deterministic; max_output_tokens stays truncation-class
- [Phase 07]: The session tool-loop proof scripts two tool-call rounds plus a text round and asserts both tool results reach the next request
- [Phase 07]: scripts/test-gate.sh and the expected-count refresh are deferred to the Phase 14 final gate per the orchestrator's time-budget instruction; targeted suites are green
- [Phase 08]: Stale outbound `_deepseek-build/...` assertions were updated to the producer's `_open-build/...` spelling only after verifying the producer; inbound dual-read fixtures stay legacy
- [Phase 08]: check-egress SOFT allowlist is per-token with an offline --self-test (14 cases); whole-line exemption is only the reasoned egress-allow marker; incidental migration/deprecated words are not exemptions
- [Phase 08]: GROK_AGENT_DASHBOARD joined PROTECT_TOKEN_RE (negative-test category); the dashboard negative test keeps the exact retired name
- [Phase 08]: install.sh shortcut ownership is exact-target (no suffix globs); refresh uses ln -sfn; harness 80/80
- [Phase 08]: DECISIONS.md D1/D14 carry dated v0.2.0 amendments (open-build rename; unpriced-no-estimate keyed by served catalog id)
- [Phase 08]: Host gotcha — a daemonized wl-copy can inherit the /tmp/team-build.lock fd and hold it after builds end; diagnose with fuser, kill only the wl-copy holder (KNOWN-ISSUES.md)

### Pending Todos

None yet.

### Blockers/Concerns

- The author still publishes `v0.1.0` (tree, pipeline and refs are proven; unpublished).
- WIN-03/05/06 need a Windows host; REL-05 stays partial (the image ships no bwrap).
- The workspace gate needs `SHELL=/bin/bash` (recorded zsh portability gap).

## Deferred Items

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| Release | Publish `v0.1.0` | Author action | 2026-12-11 | after v0.1.0 |
| Platform | WIN-03/05/06 Windows acceptance | Needs a Windows host | 2026-12-11 | v0.1.x |
| Platform | REL-05 in-image sandbox | Recorded partial | 2026-12-11 | v0.1.x |
| Naming | `xai-grok-*` crate names (CRATE-01) | D2 keeps them | 2026-12-11 | v2 |
| Release | Homebrew tap publish (TAP-01) | In-tree formula proven | 2026-12-11 | v2 |
| Review | IN-07 key-leak default-mode rc>=2 | In KNOWN-ISSUES.md | 2026-12-11 | v0.1.x |

## Session Continuity

Last session: 2026-12-15T16:33:22Z
Stopped at: Phase 8 closed (verification passed 13/13); dispatching Phase 9 09-01 executor
Resume file: None (all pause artifacts consumed/removed)

## Operator Next Steps

- Phase 9 execution: 09-01 → 09-05 strictly sequential (single writer; executor implements, reviewer gates, orchestrator commits by name).
- Research staged for Phases 10-13 in /tmp/opencode/research-staging/ (move into each phase dir at its plan time; Phase 10/11 gray-area decisions recorded alongside).
- Phase 14 will need: an equipped host for actionlint/shellcheck/dash/cargo-deny, a live-key egress session, a Windows host for install.ps1, and author approval for any tag/release/push.
