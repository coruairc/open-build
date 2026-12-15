---
phase: 08-rename-foundation-internal-grok-codemod
plan: 05
subsystem: rename-foundation
tags: [rename, docs, egress-gate, test-gate, branding-allowlist, key-leak]

requires: [08-01, 08-02, 08-03, 08-04]
provides:
  - "User-facing docs, config reference and retirement note read open-build with truthful non-affiliation and release-history statements"
  - "Strict egress gate accepts legacy branding only through the audited codemod allowlist; audit scripts use the new identity"
  - "Full workspace gate green on the rename tree; test-gate.expected refreshed from a green run with provenance"
affects: [09-provider-registry, 14-final-gate]

key-files:
  created:
    - .planning/phases/08-rename-foundation-internal-grok-codemod/08-05-SUMMARY.md
  modified:
    - README.md
    - docs/README.md
    - docs/install.md
    - docs/INTERNAL-GROK-ENV-NAMES.md
    - crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md
    - AGENTS.md
    - KNOWN-ISSUES.md
    - TESTING.md
    - scripts/check-egress.sh
    - scripts/egress-check.sh
    - scripts/key-leak-check.sh
    - scripts/test-gate.expected
    - scripts/rename-open-build.sh
    - crates/codegen/xai-grok-shell/src/agent/app.rs
    - crates/codegen/xai-grok-shell/src/leader/roster_merge_tests.rs
    - crates/codegen/xai-grok-shell/tests/test_leader_stdio_integration.rs
    - crates/codegen/xai-grok-mcp/src/servers_tests.rs
    - crates/codegen/xai-grok-pager/src/views/dashboard/mod.rs

key-decisions:
  - "Stale outbound assertions were updated to the producer's new `_open-build/…` spelling after verifying the producer (wire_name/SESSIONS_CHANGED_METHOD); inbound dual-read fixtures were left untouched."
  - "The figma managed-name fixture follows the 42e45c87 mixed-case precedent (Grok_Com_Figma): the `grok_com_` matcher is intentionally unchanged (D2), and mixed case proves case-insensitivity without an uppercase GROK_ token."
  - "The dashboard negative test keeps the exact retired env name (env names are case-sensitive); GROK_AGENT_DASHBOARD was added to PROTECT_TOKEN_RE under the script's documented negative/security-test category, pinned by a new self-test case (26/26)."
  - "Only --refresh-expected on a fully green, clean tree wrote scripts/test-gate.expected; no hand edits."

requirements-completed: [RENAME-08, RENAME-10, RENAME-11]

coverage:
  - id: D1
    description: "User-facing docs (README, docs/, user guide, config reference, AGENTS/KNOWN-ISSUES/TESTING) read open-build with truthful non-affiliation and release history; INTERNAL-GROK-ENV-NAMES.md is a retirement note"
    requirement: "RENAME-08"
    verification:
      - kind: automated_ui
        ref: "python3 scripts/check-readme-distribution.py --stage install"
        status: pass
      - kind: automated_ui
        ref: "python3 scripts/check-readme-distribution.py --stage container --digest sha256:8f5c484e… --visibility public"
        status: pass
      - kind: unit
        ref: "cargo test -p xai-grok-pager-bin --test branding_surface"
        status: pass
    human_judgment: false
  - id: D2
    description: "Strict egress gate armed: legacy branding accepted only via the audited codemod allowlist; audit scripts (egress-check, key-leak-check, evals, smoke, sandbox) use the new identity"
    requirement: "RENAME-10"
    verification:
      - kind: automated_ui
        ref: "scripts/check-egress.sh --strict"
        status: pass
      - kind: automated_ui
        ref: "scripts/key-leak-check.sh --scan docs/evidence"
        status: pass
      - kind: automated_ui
        ref: "sh scripts/rename-open-build.sh --check && --self-test 26/26"
        status: pass
    human_judgment: false
  - id: D3
    description: "Full phase gate green on the rename tree; test-gate.expected refreshed from the green run with provenance (314 == 225 + 89); installer harness 72/72"
    requirement: "RENAME-11"
    verification:
      - kind: integration
        ref: "SHELL=/bin/bash scripts/test-gate.sh --refresh-expected (log /tmp/opencode/gate-0805-final)"
        status: pass
      - kind: integration
        ref: "sh scripts/test-install.sh"
        status: pass
    human_judgment: false
  - id: D4
    description: "Static release checks (actionlint, shellcheck, dash, cargo-deny) and live runs (egress-check session, Windows harness, release dry run, GHCR rename)"
    verification: []
    human_judgment: true
    rationale: "Host lacks the four static tools (NOT RUN, never claimed passing); live/release items need a user key, a Windows host, or push approval and belong to Phase 14 / the author."

actuals:
  tokens: 163295  # chars/4 over 295546b2..02680c95 (653179 diff chars, 71 files)
  tasks: 3
  commits: 7  # incl. this summary; plus 2 docs(resume) bookkeeping commits

duration: two sessions (2026-12-14 21:37 -> 2026-12-15 15:29, incl. overnight pause at the gate)
completed: 2026-12-15
status: complete
---

# Phase 08 Plan 05: Docs sweep, legacy-branding gate, and the final phase gate Summary

**The user-facing surface reads open-build with truthful release history, the strict egress gate accepts legacy tokens only through the audited codemod allowlist, and the full workspace gate is green on the rename tree with refreshed count provenance.**

## Performance

- **Duration:** two sessions (2026-12-14 21:37 → 2026-12-15 15:29, incl. overnight pause at the gate)
- **Started:** 2026-12-14T20:30Z (approx., first task-1 edits)
- **Completed:** 2026-12-15T15:29Z (expected-counts commit 02680c95)
- **Tasks:** 3
- **Files modified:** 71 across the plan (docs category ~45 files, gate scripts, 6 test/script files in the resume session)

## Accomplishments

- The user-facing documentation surface (README, docs/, 27-page user guide, config reference, AGENTS/KNOWN-ISSUES/TESTING/SECURITY) reads open-build with truthful non-affiliation (DeepSeek, xAI/grok-build, OBS, OpenBuild) and honest release history (`v0.1.0-proof1` is the last old-name artifact; open-build assets begin with the next release)
- `docs/INTERNAL-GROK-ENV-NAMES.md` replaced the 435-name snapshot with a retirement note; pointers updated
- The strict egress gate is armed: SOFT covers `deepseek-build`/`DEEPSEEK_BUILD`, the allowlist mirrors the codemod's audited set, HARD is byte-identical; audit scripts (egress-check, key-leak-check, evals harness, smoke, sandbox-run) use the new identity
- The full workspace gate is green on the rename tree (314 targets = 225 binaries + 89 doctests) and `scripts/test-gate.expected` carries commit/tree/date provenance from that green run
- The six paused-gate failures were fixed with production-intent evidence; zero assertions masked

## Task commits

| Commit | Message | Task |
|---|---|---|
| `0ba57efb` | docs(08-05): rename the user-facing documentation to open-build | 1 |
| `f71c58bb` | docs(08-05): correct the installer assertion count in AGENTS.md | 1 |
| `d43a4673` | chore(08-05): gate legacy branding and update the audit scripts | 2 |
| `42e45c87` | test(08-05): restore the tool-index case-insensitive query to the fixture namespace | 2 fix |
| `f06e6bb0` | test(08-05): fix the six stale rename expectations from the paused gate | 3 |
| `02680c95` | test(08-05): refresh the gate counts on the green rename tree | 3 |

## Gate-failure fix (Task 3, resumed 2026-12-15)

The 2026-12-14 pause left step 1 red (rc=101) with its log lost. The resumed enumeration
(`/tmp/opencode/gate-0805-enum/step1-tests.log`) found exactly 6 failures in 4 targets:

| Test | Disposition |
|---|---|
| shell `agent::app::tests::internal_reload_request_line_carries_id_params_and_newline` | stale outbound literal → `_open-build/internal/reload_models`; second assertion in the same test (`auth_cleared`) fixed proactively |
| shell `leader::roster_merge::tests::changed_notification_is_machine_wide_broadcast_shape` | stale outbound literal → `_open-build/sessions/changed` (producer: SESSIONS_CHANGED_METHOD) |
| shell `test_leader_stdio_integration::test_session_ownership_cleanup_on_disconnect` | stale outbound literal → `_open-build/internal/evict_sessions` |
| shell `test_leader_stdio_integration::test_sever_mid_rpc_orphans_response_and_replay_recovers` | same |
| mcp `servers::tests::is_figma_mcp_matches_name_and_host` | codemod over-rename of the case-variant input; restored as mixed-case `Grok_Com_Figma` per the 42e45c87 precedent (matcher keeps `grok_com_`, D2) |
| pager `views::dashboard::tests::legacy_agent_dashboard_env_is_ignored` | codemod collapsed the retired input into the active name; restored exact retired name + audited PROTECT_TOKEN_RE extension + self-test case |

No assertion was removed or weakened; every change matches verified production intent.
The `_deepseek-build` literals survived the codemod because that token is allowlisted for
the persisted-session dual-read seam; the outbound assertions were the missed class.

## Verification (resumed session)

| Command | Result |
|---|---|
| `SHELL=/bin/bash scripts/test-gate.sh --refresh-expected --log-dir /tmp/opencode/gate-0805-enum` (enumeration, pre-fix) | step 1 FAIL rc=101 (6 failures), step 2 FAIL rc=101 (same 2 shell-lib tests); counts results=314 == binaries 225 + doctests 89 |
| targeted: mcp figma test / pager views::dashboard / shell app+roster tests / stdio integration | 1 / 565 / 1+1 / 47 passed (+1 ignored); 0 failed |
| `cargo fmt --all --check` | clean |
| `sh scripts/rename-open-build.sh --check` | exit 0, CHECK OK (0 unprotected, all categories) |
| `sh scripts/rename-open-build.sh --self-test` | 26/26 SELF-TEST OK |
| `scripts/check-egress.sh --strict` | exit 0, HARD OK, SOFT zero |
| `scripts/key-leak-check.sh --scan docs/evidence` | PASS |
| `sh scripts/test-install.sh` | ALL PASS (72/72 assertions) |
| `python3 scripts/check-readme-distribution.py --stage install` | 12/12 PASS |
| `python3 scripts/check-readme-distribution.py --stage container --digest sha256:8f5c484e… --visibility public` | 7/7 PASS |
| `SHELL=/bin/bash scripts/test-gate.sh --refresh-expected --log-dir /tmp/opencode/gate-0805-final` (final, clean tree at f06e6bb0) | **GATE PASS** — step 1 workspace PASS rc=0, step 2 config-docs PASS rc=0, step 3 key-leak PASS rc=0; counts results=314 == binaries 225 + doctests 89; `scripts/test-gate.expected` written by the green run (header: commit f06e6bb0, tree clean, 2026-12-15T14:28:17Z); logs retained at /tmp/opencode/gate-0805-final/ |

### NOT RUN

| Check | Reason |
|---|---|
| `actionlint .github/workflows/*.yml` | actionlint not installed on this host |
| `shellcheck --shell=sh install.sh scripts/*.sh` | shellcheck not installed on this host |
| `dash -n` script syntax checks | dash not installed on this host |
| `cargo-deny check licenses bans sources` | cargo-deny not installed on this host |
| live `scripts/egress-check.sh` session | needs a user key and real network |
| Windows installer harness (`scripts/test-install.ps1`) | needs a Windows host |
| release dry run / tag push / GHCR rename / old-URL redirect | external; Phase 14 + user approval; no push/tag/publish in this phase |

## Files Created/Modified

Created: this summary. Modified (resume session): `scripts/test-gate.expected` (green-run counts), `scripts/rename-open-build.sh` (PROTECT_TOKEN_RE + self-test case), `crates/codegen/xai-grok-shell/src/agent/app.rs`, `src/leader/roster_merge_tests.rs`, `tests/test_leader_stdio_integration.rs`, `crates/codegen/xai-grok-mcp/src/servers_tests.rs`, `crates/codegen/xai-grok-pager/src/views/dashboard/mod.rs` (stale/over-renamed test expectations). The docs/gate-script category (64 files) landed in commits 0ba57efb/d43a4673/f71c58bb/42e45c87.

## Decisions Made

See frontmatter key-decisions.

## User Setup Required

None - no external service configuration required.

## Issues encountered

- The paused gate's temp log did not survive; the resumed run re-enumerated all failures from scratch (log retained at /tmp/opencode/gate-0805-enum).
- A daemonized `wl-copy` (Wayland clipboard) inherited the flock fd twice and held /tmp/team-build.lock after background jobs ended; two verification jobs timed out on `flock -w 900` with no output before the holder was identified (fuser) and killed. Host-environment gotcha, not code; candidate KNOWN-ISSUES entry.
- `--exact` filters need full module paths: two bare-name filters matched 0 tests and were re-run with full paths (same trap recorded in 08-04).
- rustfmt collapsed the shortened evict assertions; `cargo fmt --all` applied before verification.

## Deviations from plan

1. Pause/resume: Task 3 spanned two sessions (2026-12-14 pause at the gate, 2026-12-15 resume). Handoff consumed at resume (472e2bc7).
2. Seventh stale assertion (`auth_cleared`, same test) fixed proactively — it was masked by the first assertion's panic.
3. `PROTECT_TOKEN_RE` gained `GROK_AGENT_DASHBOARD` (negative-test category) + one self-test case; the plan did not anticipate the codemod over-renaming a retired-name negative test.
4. Cleanup warnings from the 08-02/08-03 independent reviews land as separate commits after the gate commits (recorded checkpoint decision). Delivered post-summary in `28728a7d..ebabcd4a` (8 commits): exact symlink ownership + harness 80/80; shared child-env scrub + gate credential isolation; per-token SOFT allowlist + self-test (R1/R4 review rounds included); truthful Homebrew/README caveats; prove-install grep order + distribution-proof Windows assets + A22 GROK_VERSION negative; wl-copy KNOWN-ISSUES note + stale handoff removal; DECISIONS.md D1/D14 v0.2.0 amendments. Re-reviewed PASS_WITH_NOTES → R4 fixed; final full gate GATE PASS at ebabcd4a (314 == 225 + 89, tree clean).

## Next phase readiness

- Phase 8 closes after the cleanup wave; Phase 9 (provider registry + key-to-host binding) builds on the renamed identity.
- Missing host tools (actionlint/shellcheck/dash/cargo-deny) remain NOT RUN; the Phase 14 final gate must run them on a equipped host or record them again.
