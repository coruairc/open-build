---
phase: "06"
slug: "documentation-truth-freeze"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: false
wave_0_complete: true
created: "2026-12-11"
---

# Phase 6 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (Rust workspace; `scripts/test-gate.sh` completeness assertion) |
| **Config file** | `Cargo.toml`, `scripts/test-gate.expected`, `.cargo/config.toml` |
| **Quick run command** | `cargo test -p <crate> --lib` |
| **Full suite command** | `env SHELL=/bin/bash scripts/test-gate.sh` (disk guard → flock → workspace + `config-docs` steps + leak scan) |
| **Estimated runtime** | ~50–60 minutes on the author's host (310 targets; measured 2026-12-11) |

---

## Sampling Rate

- **After every task commit:** targeted `cargo test -p <crate>` for the touched crate; the plan's own `<verify>` command.
- **After every plan wave:** the phase's checklist commands (see Per-Task Map).
- **Before `/gsd-verify-work`:** the full suite must be green; the frozen tree's run is recorded in `06-FREEZE.md`.
- **Max feedback latency:** ~60 minutes for the full gate; seconds-to-minutes for targeted tests.

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 06-01-01 | 01 | 1 | DOCS-01, DOCS-02 | — | N/A — documentation | manual_procedural | inspection of `DECISIONS.md` §E/§F + `TESTING.md` §2/§6 against the tree | ✅ | ✅ green (06-01-SUMMARY, `3f60decf`,`f05a5aa5`) |
| 06-02-01 | 02 | 1 | DOCS-03 | — | N/A — documentation | manual_procedural | inspection of `KNOWN-ISSUES.md` entries vs files/commands they name | ✅ | ✅ green (`9e6d21ce`) |
| 06-03-01 | 03 | 1 | DOCS-04 | — | N/A — documentation | integration | `cargo test -p xai-grok-shell --lib --features config-docs` (config reference) + guide inspection | ✅ | ✅ green (`265949d0`; config reference untouched) |
| 06-04-01 | 04 | 2 | ACC-01 | — | N/A — human acceptance | manual_procedural | author's 20–30 min TUI session; signed note `docs/acceptance-2026-11-26.md` | ✅ | ✅ green (signed; follow-up verified 2026-11-27) |
| 06-05-01 | 05 | 3 | FREEZE-01 | — | N/A — release checklist | other | `disk-guard.sh`, `SHELL=/bin/bash scripts/test-gate.sh`, `check-egress.sh --strict`, `cargo test -p xai-grok-pager-bin --test branding_surface`, `key-leak-check.sh`, `cargo-deny`, readme stages, `check-release-pipeline.sh` — all recorded in `06-FREEZE.md` | ✅ | ✅ green on the frozen product tree (identical across the 2026-12-11 re-cut; see `06-FREEZE.md`) |
| 06-05-02 | 05 | 3 | FREEZE-02 | — | N/A — git refs | other | `git rev-parse deepseek-build-freeze-2026-11-27^{}` == `git rev-parse deepseek-build`; `gh run list --workflow=release.yml` unchanged; `v0.1.0` absent; `deepseek`/`deepseek-v0.1-snapshot` at `4b305bd0` | ✅ | ✅ green (assertions in `06-FREEZE.md`) |
| 06-05-03 | 05 | 3 | FREEZE-03 | — | N/A — egress gate | other | `scripts/check-egress.sh --strict` → exit 0 (line-scoped `egress-allow:` markers) | ✅ | ✅ green |
| 06-05-04 | 05 | 3 | FREEZE-04 | — | N/A — git refs | other | `git ls-remote origin refs/heads/open-build` == frozen commit; charter recorded in `06-FREEZE.md` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

Existing infrastructure covers all phase requirements.

*The phase delivers documentation truth and git refs, not new runtime behavior; no new test infrastructure was required.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| `DECISIONS.md` §E/§F describes the tree, not the pre-milestone plan | DOCS-01 | Prose correctness cannot be asserted by a test without encoding the entire document | Read §E/§F against `DECISIONS.md`, `ROADMAP.md` and the tree; the Phase-1 verifier re-verified DEF-01 on 2026-12-11 |
| `TESTING.md` §2/§6 contains no OIDC counts and no stale sign-in line | DOCS-02 | Prose correctness; the stale top-of-file status block was caught by the Phase-1 verifier and corrected in `d47d93c8` | Read §2/§6 and the status block; the current counts are 310/221/89 and `check-egress.sh --strict` exits 0 |
| `KNOWN-ISSUES.md` records the superseded snapshot, plan-mode correction, sandbox findings and Windows tier, and no stale current claims | DOCS-03 | Prose correctness; the header and egress entry were corrected in `d47d93c8`/`b95e401f` | Read each entry and check the file/command it names; `KNOWN-ISSUES.md` is the honest ledger, not a test artifact |
| User guide covers the Flash default, estimate label, headless denial, container flags, cost levers and Windows tier | DOCS-04 | Guide prose; only the config reference has a test (`config_docs`) | Read the named guide pages; `26-config-reference.md` untouched so `config_docs` stays green |
| The author has used the TUI for 20–30 minutes on a real repo clone and signed the note | ACC-01 | Human acceptance is the point of the requirement | `docs/acceptance-2026-11-26.md` is committed; no branch or marker preceded it |
| The freeze marker is non-triggering and moves no published ref | FREEZE-02 | The assertions are one-shot git/`gh` commands recorded in `06-FREEZE.md`, not a resident test suite | Re-run the recorded assertions in `06-FREEZE.md` |

*If none: "All phase behaviors have automated verification."*

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies (or an explicit manual-only classification above)
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references (none — existing infrastructure)
- [x] No watch-mode flags
- [x] Feedback latency measured (~50–60 min full gate; targeted tests seconds)
- [ ] `nyquist_compliant: true` set in frontmatter — **not set**: DOCS-01…04 and ACC-01 are inherently prose/human

**Approval:** validated 2026-12-11 by `gsd-validate-phase 6` (State B reconstruct; no gaps fixed — prose/human requirements classified manual-only by design)
