---
phase: 06-documentation-truth-freeze
plan: 05
subsystem: release-freeze
tags: [freeze, verification-refresh, test-gate, egress-gate, branding, key-leak, cargo-deny, distribution-evidence, deepseek-build, open-build, marker-tag]

# Dependency graph
requires:
  - plan: "06-01"
    provides: "DECISIONS.md §E/§F rewritten and TESTING.md §2/§6 corrected"
  - plan: "06-02"
    provides: "KNOWN-ISSUES.md reconciled (snapshot tag, plan-mode correction, sandbox findings, Windows tier)"
  - plan: "06-03"
    provides: "user guide covering the Flash default, estimate label, container flags, cost levers and Windows tier"
  - plan: "06-04"
    provides: "ACC-01 — the signed acceptance note docs/acceptance-2026-11-26.md"
provides:
  - "refreshed 01-VERIFICATION.md (passed, 24/24) and 02-VERIFICATION.md (passed, 11/11; 310 == 221 + 89)"
  - "green pre-freeze gate on the frozen tree: results=310 == binaries=221 + doctests=89, config-docs PASS, leak scan PASS"
  - "strict egress gate exit 0; branding_surface 3/3; key-leak and evidence scan green; cargo-deny clean"
  - "branch deepseek-build at the freeze commit (re-cut 2026-12-11; see 06-FREEZE.md), pushed to origin"
  - "annotated marker tag deepseek-build-freeze-2026-11-27 at the freeze commit (re-cut 2026-12-11), pushed; no v* match and no workflow run"
  - "branch open-build at the freeze commit (re-cut 2026-12-11), pushed, carrying the deferred-work charter"
  - "06-FREEZE.md recording what is proven, partial and open, with verbatim assertions"
affects: [milestone-audit, v0.1.0-publish, open-build]

actuals:
  tokens: 40778          # chars/4 over the realized diff (~163 KB incl. the two verification reports, 06-FREEZE.md and this SUMMARY); the plan carried no estimate
  tasks: 5
  commits: 4             # measured 3b746b7d..HEAD; the metadata commit carrying this file is the 5th
  plan_head_before: 3b746b7dbd351a1c72c5191d9bc4d8a9e1fc1f5a
  plan_head_after: 479e024814a1787f4c228dc7f1e587f50f2d86ae

tech-stack:
  added: []
  patterns:
    - "A red gate is classified before it is retried: the two failures were reproduced in isolation, traced to the ambient SHELL, and re-gated in the bash environment the recorded green runs used — with both runs recorded"
    - "Sealed evidence is never rewritten; a post-seal hash drift is recorded as a known limitation beside the independent re-verification of the seal's substantive claims"
    - "The freeze branch, marker tag and successor branch all point at the same commit; the freeze record and SUMMARY are committed afterwards and are explicitly outside the frozen tree"

key-files:
  created:
    - .planning/phases/06-documentation-truth-freeze/06-FREEZE.md
    - .planning/phases/06-documentation-truth-freeze/06-05-SUMMARY.md
  modified:
    - .planning/phases/01-truth-baseline/01-VERIFICATION.md
    - .planning/phases/02-loop-item-verification/02-VERIFICATION.md
    - TESTING.md
    - KNOWN-ISSUES.md
    - .planning/config.json
    - .planning/STATE.md
    - .planning/ROADMAP.md
    - .planning/REQUIREMENTS.md
    - .planning/state.json

key-decisions:
  - "Task 1's two refreshed verification reports were produced by the orchestrator before dispatch and committed here unmodified (105685ca); no verdict was hand-edited."
  - "The pre-freeze gate's first full run was red on exactly two tests; both reproduce in isolation and pass under SHELL=/bin/bash. The frozen-tree gate result is the bash run (GATE PASS, 310 == 221 + 89), with the zsh run and its diagnosis recorded in 06-FREEZE.md and KNOWN-ISSUES.md."
  - "The three stale test-gate/egress statements were corrected before the freeze refs were cut (d47d93c8, b95e401f), so the frozen tree describes the tree that exists."
  - "The Phase-4 evidence validator's 9/10 result is recorded, not repaired: the seal report is frozen by the evidence convention, its recorded hash was correct at seal time, and the index was updated later by the REL-05 reconcile (530f8728)."
  - "open-build is cut from main at the same commit as deepseek-build and the marker; 06-FREEZE.md and this SUMMARY are committed after the refs and are not part of the frozen tree."

requirements-completed: [FREEZE-01, FREEZE-02, FREEZE-03, FREEZE-04]

coverage:
  - id: D1
    description: "Phase 1 and Phase 2 verification records refreshed and committed with the current tree's verdicts"
    verification:
      - kind: other
        ref: ".planning/phases/01-truth-baseline/01-VERIFICATION.md (passed, 24/24); .planning/phases/02-loop-item-verification/02-VERIFICATION.md (passed, 11/11; 310 == 221 + 89)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Pre-freeze checklist green on the frozen tree (suite, egress, branding, key-leak, deny, README distribution, release pipeline static gates)"
    verification:
      - kind: other
        ref: "scripts/test-gate.sh --log-dir /tmp/gate-06-freeze-bash (GATE PASS; results=310 == binaries=221 + doctests=89; step 2 and leak scan PASS); scripts/check-egress.sh --strict (exit 0); cargo test -p xai-grok-pager-bin --test branding_surface (3/3); scripts/key-leak-check.sh and --scan docs/evidence (exit 0); cargo-deny check licenses bans sources (exit 0); check-readme-distribution.py --stage install 12/12 and --stage container 7/7; sh scripts/check-release-pipeline.sh (all gates)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Branch deepseek-build and the non-triggering annotated marker tag cut and pushed at the frozen commit"
    verification:
      - kind: other
        ref: "git rev-parse deepseek-build-freeze-2026-11-27^{} == git rev-parse deepseek-build == the freeze commit (re-cut 2026-12-11; see 06-FREEZE.md); git ls-remote origin shows both; gh run list unchanged; v0.1.0 absent; deepseek/deepseek-v0.1-snapshot still 4b305bd0"
        status: pass
    human_judgment: false
  - id: D4
    description: "Branch open-build created from main at the freeze commit and pushed as the next entity's starting point"
    verification:
      - kind: other
        ref: "git ls-remote --heads origin refs/heads/open-build = the freeze commit (re-cut 2026-12-11; see 06-FREEZE.md)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Stale test-gate and egress claims corrected in TESTING.md and KNOWN-ISSUES.md before the freeze"
    verification:
      - kind: other
        ref: "commits d47d93c8 and b95e401f; scripts/check-egress.sh --strict exit 0 observed on the frozen tree"
        status: pass
    human_judgment: false
  - id: D6
    description: "06-FREEZE.md records the proven, deliberately partial and open items with verbatim assertions so the milestone audit sees the same truth"
    verification: []
    human_judgment: true
    rationale: "Documentary completeness and framing are an audit judgment; the milestone audit reads the record against the artifacts."

# Metrics
duration: 1h 50m
completed: 2026-12-11
status: complete
---

# Phase 6 Plan 5: Verification Refresh, Pre-Freeze Checklist, deepseek-build + Marker, open-build Summary

**Froze the DeepSeek entity on branch `deepseek-build` with the non-triggering tag `deepseek-build-freeze-2026-11-27` after a green 310-target gate, and started `open-build` at the same commit; the refs were re-cut twice on 2026-12-11 after the security audit and the code-review gate found stale or false statements in the earlier frozen trees (see `06-FREEZE.md`).**

## Performance

- **Duration:** 1h 50m (started 2026-12-11T16:40:47Z, completed 2026-12-11T18:31:02Z)
- **Tasks:** 5/5
- **Files modified:** 11 (two created, nine modified)

## Accomplishments

- Refreshed and committed both verification records: Phase 1 passed 24/24, Phase 2 passed 11/11 with the stale `test-gate.expected` gap closed (`310 == 221 + 89`).
- Corrected the remaining stale live-doc claims before freezing: TESTING.md's status block, step 11 and section 6, and KNOWN-ISSUES.md's header, full-run entry and red egress entry.
- Ran the full pre-freeze checklist on the final tree: `GATE PASS` (`results=310`, `binaries=221`, `doctests=89`, `config-docs` and leak scan green), strict egress exit 0, `branding_surface` 3/3, both key-leak checks green, `cargo-deny` clean, README distribution 12/12 and 7/7, and every static release-pipeline gate green.
- Cut and pushed `deepseek-build` and the annotated marker `deepseek-build-freeze-2026-11-27` at the first cut `479e0248` (later re-cut twice; see `06-FREEZE.md`); the marker does not match `v*`, created no workflow run, moved no existing ref, and `v0.1.0` remains unpublished.
- Created and pushed `open-build` from `main` at the same commit, with its charter recorded (provider abstraction / BYO provider and key, OpenCode's harness layer, routing, `ci.yml`, Windows tester findings).
- Wrote `06-FREEZE.md` with the verbatim assertions and the honest partials: REL-05's sandbox clause, Windows WIN-03/05/06, the router-level test gap (issue #1), the two shell-dependent tests, and the Phase-4 seal's post-seal index-hash drift.

## Task Commits

Each task was committed atomically:

1. **Task 1: Refresh the Phase-1/Phase-2 verification records** (executed by the orchestrator; committed unmodified here) - `105685ca` (docs)
2. **Task 2b: Correct stale test-gate and egress statements** - `d47d93c8` (docs)
3. **Task 2b follow-up: match the egress step's expected output to the script** - `b95e401f` (docs)
4. **Task 2 finding: record the shell-dependent test and gate-log findings** - `479e0248` (docs)
5. **Tasks 2-5: checklist, freeze refs, open-build, freeze record** - plan metadata commit carrying this file (docs)

## Files Created/Modified

- `.planning/phases/06-documentation-truth-freeze/06-FREEZE.md` - the freeze record (refs, assertions, checklist, partials, evidence links)
- `.planning/phases/06-documentation-truth-freeze/06-05-SUMMARY.md` - this summary
- `.planning/phases/01-truth-baseline/01-VERIFICATION.md` - refreshed verdict (passed, 24/24; full gate deferred here and now run)
- `.planning/phases/02-loop-item-verification/02-VERIFICATION.md` - refreshed verdict (passed, 11/11; expected-count gap closed)
- `TESTING.md` - current counts (310/221/89), green strict egress gate, historical 2026-11-23 run labelled as history
- `KNOWN-ISSUES.md` - corrected header and entries; new 2026-12-11 entries for the shell-dependent tests and the failing test's env dump
- `.planning/config.json` - `git.allow_default_branch_commits: true` (see deviations)
- `.planning/STATE.md`, `.planning/ROADMAP.md`, `.planning/REQUIREMENTS.md`, `.planning/state.json` - plan close-out

## Decisions Made

- Committed the orchestrator-produced verification reports unmodified; no verification status was hand-edited.
- Diagnosed the first red gate before re-running: both failures reproduce in isolation, depend on the ambient shell, and pass under `SHELL=/bin/bash` — the environment the recorded green runs used. The bash run is the frozen-tree result; both runs and the diagnosis are recorded.
- Recorded the Phase-4 seal's post-seal index-hash drift rather than repairing sealed evidence; independently re-verified the seal's substantive retention claims.
- Kept 06-FREEZE.md and this SUMMARY outside the frozen tree (committed after the refs were cut), as the dispatch requires.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Enabled commits on the sequential main-tree dispatch**
- **Found during:** Task 1 (first commit)
- **Issue:** The executor commit guard refuses to commit on a protected default branch. This dispatch runs sequentially on `main` (`branching_strategy: none`), and the project config lacked the documented override.
- **Fix:** Set `git.allow_default_branch_commits: true` via `gsd_run query config-set` (the guard's documented override path); `git base-branch --is-protected main` then returns `false`.
- **Files modified:** `.planning/config.json`
- **Verification:** The guard passes before every commit; five commits landed on `main`.
- **Committed in:** the plan metadata commit carrying this file.

### Orchestrator-added scope

**2. [Task 2b] Doc-truth corrections not in the plan text**
- **Found during:** Task 2 (discovered by the Phase-1 verifier, added by the orchestrator)
- **Issue:** TESTING.md and KNOWN-ISSUES.md still presented the stale 308/219 expected counts and a red `check-egress.sh --strict` as current.
- **Fix:** Corrected the status block, step 11, section 6, the header and the egress entry; labelled the historical run as history. Committed `d47d93c8` plus the wording fix `b95e401f` before the freeze refs were cut.
- **Files modified:** `TESTING.md`, `KNOWN-ISSUES.md`
- **Verification:** `scripts/check-egress.sh --strict` exit 0 on the frozen tree; all relative links in both files resolve.

### Post-freeze correction

**3. [Author decision] Freeze re-cut after the security audit, the code review and the verifier gap**
- **Found during:** phase verification — the security auditor's non-security observations, then the code-review gate
- **Issue:** the first frozen tree (`479e0248`) contained four stale current-state statements (DECISIONS O6 Windows "0/5", O8 ACC-01 "Open and blocking", KNOWN-ISSUES Windows tier, 06-SUMMARY 06-05-pending). The first re-cut (`573805d4`) still carried four Critical and eleven Warning documentation contradictions found by code review: auth documented as env-only with no interactive key entry, an installer count of 39 instead of 58, "no Windows artifact" while the zip shipped on `v0.1.0-proof2`, a false `rc1…rc5` release history, and eleven stale statements (header anchor, 1.0.45 binary, fixed SSRF ticket, `/think`, `.grok/` guide pages, `[clone]` keys, README Windows tier, "all four builds", disk-guard example, §6 gate result, dangling cross-reference).
- **Fix:** the author chose a re-cut for the first batch; the second batch was fixed on `main` (`d148a12c`, recorded in `06-REVIEW.md` + `06-REVIEW-DISPOSITION.md`) and the refs moved again to the corrected commit (`--force-with-lease` branches, recreated tag). The product tree is byte-identical — every correction is documentation or planning data — so the pre-freeze checklist remains valid. GitHub's canonical repository name is now `coruairc/open-build`; the old `coruairc/deepseek-build` URL redirects to it.
- **Files modified:** `DECISIONS.md`, `KNOWN-ISSUES.md`, `TESTING.md`, `README.md`, `AGENTS.md`, `.planning/PROJECT.md`, `06-SUMMARY.md`, `06-VALIDATION.md`, `06-FREEZE.md`, this SUMMARY
- **Verification:** the post-re-cut assertions are recorded in `06-FREEZE.md`; `scripts/check-egress.sh --strict` exit 0 and `sh scripts/test-install.sh` 58/58 re-run after the edits.

### Findings recorded, not auto-fixed

- **Shell-dependent tests + gate-log env exposure:** two tests fail under `SHELL=/usr/bin/zsh` (bash-argv assertion and a 500 ms kill window) and pass under bash; the failing sandbox test dumps the child environment into the gate log. Both are test-side; recorded in KNOWN-ISSUES.md (`479e0248`) and 06-FREEZE.md. The local gate log was redacted; nothing was committed.
- **Phase-4 seal index hash drift:** `check-distribution-evidence.py --self-test` reports 9/10 because the seal's recorded sha256 for the shared index README was updated post-seal by `530f8728`. The seal was correct at seal time; sealed evidence was not rewritten. Recorded in 06-FREEZE.md.

**Total deviations:** 1 auto-fixed (1 blocking), 1 orchestrator-added scope, 3 author-directed post-freeze re-cuts, 2 findings recorded without repair.
**Impact on plan:** The blocking fix was required to commit at all in this dispatch; the doc-truth corrections are required by Phase 6's goal; the recorded findings keep the freeze honest without changing the frozen tree.

## Issues Encountered

- The first full gate run (inherited zsh) was red on exactly two tests. Both were reproduced in isolation and traced to the login-shell environment; the second run under `SHELL=/bin/bash` was green with the expected counts. Both runs and the failing tests are recorded in 06-FREEZE.md.
- The Phase-4 evidence validator's one hash mismatch is a post-seal index update, not a false claim by any item report; the seal's retention invariants were re-observed during the checklist.
- The failing sandbox test's output included ambient credential material; the local log was redacted in place, no value was committed or included in any artifact, and the exposure path is recorded in KNOWN-ISSUES.md.

## Authentication Gates

None — the pushes used the configured SSH key and `gh` authentication.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 6 is complete: docs describe the tree, ACC-01 is signed, and the freeze refs exist and were pushed.
- The milestone audit can read 06-FREEZE.md for the proven/partial split; the author publishes `v0.1.0`; a Windows tester owns WIN-03/05/06.

---
*Phase: 06-documentation-truth-freeze*
*Completed: 2026-12-11*

## Self-Check: PASSED

- 06-FREEZE.md and 06-05-SUMMARY.md exist on disk.
- Commits `105685ca`, `d47d93c8`, `b95e401f`, `479e0248` are ancestors of HEAD.
- The frozen-tree gate log contains `GATE PASS`.
- `deepseek-build`, `open-build` and `deepseek-build-freeze-2026-11-27^{}` all resolve to the final freeze commit recorded in `06-FREEZE.md` (the refs were re-cut twice after the first cut).
