# Project Retrospective

*A living document updated after each milestone. Lessons feed forward into future planning.*

## Milestone: v0.1.0 — The Freeze

**Shipped:** 2026-12-11
**Phases:** 8 (1–4, 5.1, 5.2 and 6 complete; Phase 5 deferred) | **Plans:** 33 of 34 | **Sessions:** 1 recorded

### What Was Built
- Sandbox honesty: deny materialization fixed, `deny_paths_e2e` green unmodified, and the IPv6 destination report corrected.
- A count-asserted test gate (310 = 221 + 89), the evidence convention under `docs/evidence/`, cost honesty and the Flash default.
- A daily loop verified on a real session — live smoke, measured egress, key-leak scans, permissions, plan mode, resume.
- Distribution proof — split pipeline, version/tag contract, Linux + macOS tarballs, GHCR image, installers, Homebrew formula.
- Windows at a named tier, docs reconciled, the author's acceptance signed, and the freeze refs cut at `75246e38`.

### What Worked
- The evidence convention (asciinema cast + 8-key `report.json` + notes) made every claim re-runnable rather than asserted.
- The count-asserted gate (`results == binaries + doctests == expected`) caught silent shrinkage and ended tail-line verdicts.
- Parallel lanes with disjoint `files_modified`, one shared `CARGO_TARGET_DIR` and one `flock` build lock avoided OOM and target churn.
- Re-cutting the freeze refs after each verifier finding kept the frozen tree identical to the gated tree.

### What Was Inefficient
- Verification records went stale mechanically whenever Phase 6 or the transition edited covered docs, requiring refreshes and re-cuts (three times).
- The archive/extract step produced long, uneven accomplishment one-liners, including a bare `2026-11-26 · Plans: 2/2` line; the entry had to be rewritten by hand.
- Phase 5.2 was executed as direct commits with no phase directory, so the archive count and the roadmap's plan count disagreed (29 vs 34) and `milestone.complete` needed `--force`.
- Phase 5 (Windows) remains 4/5 because no Windows host was available; WIN-03/05/06 stayed open through the freeze.

### Patterns Established
- Every determinism claim needs a committed repetition (35/35), never a single green sample.
- Evidence items state what did NOT run (`result: skipped`, `NOT RUN`) rather than omitting it.
- A deviation names the exact roadmap line it contradicts (`DEVIATION-keep-prerelease.md`).
- A deferred item is resolved in place with `status: resolved`; the audit scanner treats it as fixed, not acknowledged.
- A non-triggering marker tag freezes a tree without moving a published ref or firing a workflow.

### Key Lessons
1. A verification report can be true and still be stale — re-run the verifier after doc/state edits instead of hand-editing its status.
2. Never accept a flake claim without an artifact-backed repetition; the Phase-1 verifier falsified a 5-run claim with 2 failures in 35 runs.
3. When a gate and a plan disagree, diagnose before re-running — the red gate was an ambient-shell issue, and both runs plus the diagnosis were recorded.
4. Plan directories are the accounting unit: a phase executed outside them disappears from counts and needs a `--force` at close.

### Cost Observations
- Model mix: not recorded for this milestone
- Sessions: 1 recorded session artifact
- Notable: the count-asserted gate replaced a tail-line verdict, and the evidence convention kept re-runs cheap and honest.

---

## Cross-Milestone Trends

### Process Evolution

| Milestone | Sessions | Phases | Key Change |
|-----------|----------|--------|------------|
| v0.1.0 | 1 recorded | 8 (Phase 5 deferred) | Evidence-first verification, count-asserted gate, freeze refs with re-cut discipline |

### Cumulative Quality

| Milestone | Tests | Coverage | Zero-Dep Additions |
|-----------|-------|----------|-------------------|
| v0.1.0 | 310 targets = 221 binaries + 89 doctests, green | not measured | — |

### Top Lessons (Verified Across Milestones)

1. A claim without a committed artifact is a hypothesis.
2. What did not run is part of the record.
