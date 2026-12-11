---
gsd_state_version: "1.0"
milestone: v0.2.0
milestone_name: Open Build
current_phase: 7
current_phase_name: Backend Restoration (Messages + Responses)
status: executing
stopped_at: v0.2.0 roadmap created (Phases 7–14); next is Phase 7 planning.
last_updated: "2026-12-11T21:17:37.869Z"
last_activity: 2026-12-11
last_activity_desc: "v0.2.0 roadmap created: Phases 7–14, 75/75 v1 requirements mapped."
state_head: 1605ac058c726b5b8ce0fbcf10e7431cd679dffc
progress:
  total_phases: 8
  completed_phases: 0
  total_plans: 5
  completed_plans: 0
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-11)

**Core value:** One key in, a trustworthy daily coding agent out: the right model on every turn, zero traffic to any host you did not configure, and a release you can install with confidence.
**Current focus:** v0.2.0 Open Build — Phase 7, Backend Restoration (Messages + Responses).

## Current Position

Phase: 7 (Backend Restoration (Messages + Responses)) — READY TO EXECUTE
Plan: 0 of TBD in current phase
Status: Ready to execute
Last activity: 2026-12-11 — v0.2.0 roadmap created: Phases 7–14, 75/75 v1 requirements mapped.

Progress: [░░░░░░░░░░] 0%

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

Last session: 2026-12-11
Stopped at: v0.2.0 roadmap created (Phases 7–14); next is Phase 7 planning.
Resume file: None

## Operator Next Steps

- `/gsd-plan-phase 7` — Backend Restoration (Messages + Responses).
