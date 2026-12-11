---
phase: 01-truth-baseline
verified: 2026-12-11T16:17:05Z
status: passed
score: 24/24 must-haves verified
covered_files:
  - ".planning/phases/01-truth-baseline/01-01-PLAN.md"
  - ".planning/phases/01-truth-baseline/01-01-SUMMARY.md"
  - ".planning/phases/01-truth-baseline/01-02-PLAN.md"
  - ".planning/phases/01-truth-baseline/01-02-SUMMARY.md"
  - ".planning/phases/01-truth-baseline/01-03-PLAN.md"
  - ".planning/phases/01-truth-baseline/01-03-SUMMARY.md"
  - ".planning/phases/01-truth-baseline/01-04-PLAN.md"
  - ".planning/phases/01-truth-baseline/01-04-SUMMARY.md"
  - ".planning/phases/01-truth-baseline/01-05-PLAN.md"
  - ".planning/phases/01-truth-baseline/01-05-SUMMARY.md"
  - ".planning/phases/01-truth-baseline/01-06-PLAN.md"
  - ".planning/phases/01-truth-baseline/01-06-SUMMARY.md"
  - "KNOWN-ISSUES.md"
  - "README.md"
  - "TESTING.md"
  - "crates/codegen/xai-grok-models/default_models.json"
  - "crates/codegen/xai-grok-pager/docs/user-guide/05-configuration.md"
  - "crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md"
  - "crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md"
  - "crates/codegen/xai-grok-pager/docs/user-guide/25-status-line.md"
  - "crates/codegen/xai-grok-pager/src/app/status_line_tests.rs"
  - "crates/codegen/xai-grok-pager/src/headless.rs"
  - "crates/codegen/xai-grok-pager/src/headless/reducer/messages/mod.rs"
  - "crates/codegen/xai-grok-pager/src/headless/reducer/messages/tests/result_usage.rs"
  - "crates/codegen/xai-grok-pager/src/headless/reducer/messages/usage.rs"
  - "crates/codegen/xai-grok-pager/src/headless/reducer/messages/wire.rs"
  - "crates/codegen/xai-grok-pager/src/headless/reducer/mod.rs"
  - "crates/codegen/xai-grok-pager/src/headless_tests.rs"
  - "crates/codegen/xai-grok-pager/src/views/status_line/mod.rs"
  - "crates/codegen/xai-grok-pager/src/views/status_line/segments.rs"
  - "crates/codegen/xai-grok-pager/src/views/status_line/segments_tests.rs"
  - "crates/codegen/xai-grok-sandbox/src/lib.rs"
  - "crates/codegen/xai-grok-sandbox/src/runtime_sockets.rs"
  - "crates/codegen/xai-grok-sandbox/src/runtime_sockets_tests.rs"
  - "crates/codegen/xai-grok-sandbox/tests/deny_paths_e2e.rs"
  - "crates/codegen/xai-grok-shell/src/agent/config_tests.rs"
  - "crates/codegen/xai-grok-shell/src/agent/folder_trust.rs"
  - "crates/codegen/xai-grok-shell/src/agent/model_catalog/resolution.rs"
  - "crates/codegen/xai-grok-shell/src/session/acp_session_impl/context_snapshot.rs"
  - "crates/codegen/xai-grok-shell/src/util/config/consent_tests.rs"
  - "crates/codegen/xai-grok-status-line/src/pricing.rs"
  - "crates/codegen/xai-grok-workspace/src/restore_fetch.rs"
  - "crates/codegen/xai-grok-workspace/src/restore_fetch_tests.rs"
  - "crates/codegen/xai-grok-workspace/src/session/git_gate_tests.rs"
  - "docs/TUNING.md"
  - "docs/evidence/01-truth-baseline/cost-estimate/both-suites-report-test-result-ok.log"
  - "docs/evidence/01-truth-baseline/cost-estimate/cost-estimate.cast"
  - "docs/evidence/01-truth-baseline/cost-estimate/notes.md"
  - "docs/evidence/01-truth-baseline/cost-estimate/report.json"
  - "docs/evidence/01-truth-baseline/cost-estimate/script-t-capture-status-line-headless-suites.log"
  - "docs/evidence/01-truth-baseline/cost-estimate/source-pins-the-four-rendered-strings.log"
  - "docs/evidence/01-truth-baseline/cost-estimate/typescript-ran-the-pinned-cost-tests.log"
  - "docs/evidence/01-truth-baseline/determinism/all-35-runs-exited-zero.log"
  - "docs/evidence/01-truth-baseline/determinism/all-runs-report-one-passed-count.log"
  - "docs/evidence/01-truth-baseline/determinism/determinism.cast"
  - "docs/evidence/01-truth-baseline/determinism/every-run-exercised-the-named-test.log"
  - "docs/evidence/01-truth-baseline/determinism/every-run-s-summary-is-ok-with-zero-failed.log"
  - "docs/evidence/01-truth-baseline/determinism/leak-scan-over-docs-evidence.log"
  - "docs/evidence/01-truth-baseline/determinism/notes.md"
  - "docs/evidence/01-truth-baseline/determinism/post-fix-repetition-35-full-crate-runs.log"
  - "docs/evidence/01-truth-baseline/determinism/repetition-35-runs.log"
  - "docs/evidence/01-truth-baseline/determinism/report.json"
  - "docs/evidence/01-truth-baseline/determinism/targeted-repetition-20-named-test-runs.log"
  - "docs/evidence/01-truth-baseline/ipv6-report/ipv4-refused-blocked-line-names-203-0-113-9.log"
  - "docs/evidence/01-truth-baseline/ipv6-report/ipv6-allowlist-resolves-ipv6-permits-it-and-matches-the-v4-mapped-spelling.log"
  - "docs/evidence/01-truth-baseline/ipv6-report/ipv6-loopback-1-and-ffff-127-0-0-1-permitted.log"
  - "docs/evidence/01-truth-baseline/ipv6-report/ipv6-refused-blocked-line-names-2001-db8-1.log"
  - "docs/evidence/01-truth-baseline/ipv6-report/ipv6-refused-no-non-ip-placeholder.log"
  - "docs/evidence/01-truth-baseline/ipv6-report/ipv6-report.cast"
  - "docs/evidence/01-truth-baseline/ipv6-report/notes.md"
  - "docs/evidence/01-truth-baseline/ipv6-report/report.json"
  - "docs/evidence/01-truth-baseline/ipv6-report/script-sandbox-run-sh-runs-end-to-end-bin-bin-echo.log"
  - "docs/evidence/01-truth-baseline/test-gate/expected-count-provenance-run-2-refresh-expected.log"
  - "docs/evidence/01-truth-baseline/test-gate/full-gate-confirmation-run-3.log"
  - "docs/evidence/01-truth-baseline/test-gate/notes.md"
  - "docs/evidence/01-truth-baseline/test-gate/report.json"
  - "docs/evidence/01-truth-baseline/test-gate/step2-config-docs-result-line.log"
  - "docs/evidence/01-truth-baseline/test-gate/subset-mode-mechanism-run-cast-source.log"
  - "docs/evidence/01-truth-baseline/test-gate/test-gate.cast"
  - "docs/evidence/01-truth-baseline/test-gate/test-gate.log"
  - "docs/evidence/01-truth-baseline/test-gate/toolchain-provenance-rustc-version-cargo-path.log"
  - "docs/evidence/README.md"
  - "scripts/README.md"
  - "scripts/egress-check.sh"
  - "scripts/egress_guard.c"
  - "scripts/evidence.py"
  - "scripts/key-leak-check.sh"
  - "scripts/sandbox-run.sh"
  - "scripts/test-gate.expected"
  - "scripts/test-gate.sh"
  - "scripts/test-sandbox-run.sh"
covered_digest: "v4:sha256:c51870feba74e2ae987d3386354a9a262b873833a41eb9f272f22b76ecdc4cde"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 24/24
  gaps_closed: []
  gaps_remaining: []
  regressions: []
deferred:
  - truth: "The full workspace suite exits 0 with zero failures on the author's host at HEAD"
    addressed_in: "Phase 6 plan 06-05 Task 2 (pre-freeze checklist)"
    evidence: "The refresh's full gate run was started at HEAD 3b746b7d and stopped by orchestrator direction after ~36 minutes: SIGTERM, gate step 1 rc=143, 172 of ~310 test targets recorded with 0 `test result: FAILED`, step 2 did not complete. The last recorded full green run is 2026-11-26 at e79aef5b (`results=310`, `binaries=221`, `doctests=89`, per scripts/test-gate.expected and KNOWN-ISSUES.md). Plan 06-05 Task 2 runs the authoritative pre-freeze gate on the final tree; this report does not claim it passed."
  - truth: "README.md states the Flash default, the 63/63 at-ceiling caveat and both revert spellings"
    addressed_in: "Phase 6 DOCS-04 (complete)"
    evidence: "The 2026-11-27 README condensation (31f27ad5) removed the model/caveat prose; the shipped user guide carries it at 11-custom-models.md:9-13 and 05-configuration.md:117-121, docs/TUNING.md:39-50, and README links the guide. DEF-01's requirement is met."
advisory:
  - finding: "TESTING.md status banner still calls scripts/test-gate.expected (308/219) stale and check-egress.sh --strict red"
    category: other
    reason: "At HEAD the expected file is 310/221/89 (refreshed 2026-11-26 from a green run at e79aef5b) and --strict exits 0; the banner predates both. Phase 6 DOCS-02/freeze checklist owns the reconciliation."
    evidence_status: "grep-observed; no failing test"
  - finding: "KNOWN-ISSUES.md header says the test state is last recorded 2026-11-23 and the expected count is stale, while its body records the 2026-11-26 refresh"
    category: other
    reason: "Internal header/body inconsistency; the body (lines 52-55) is correct and cites be923015."
    evidence_status: "grep-observed; no failing test"
  - finding: "docs/evidence/01-truth-baseline/test-gate/notes.md re-run recipe says to expect results=308"
    category: other
    reason: "The item is a dated historical record; the checked-in expected count is now 310 and scripts/test-gate.sh still passes. KNOWN-ISSUES.md records the refresh."
    evidence_status: "grep-observed; no failing test"
  - finding: "README.md no longer restates the Flash default/caveat/revert path after the 2026-11-27 condensation"
    category: other
    reason: "DEF-01 remains met through the shipped user guide and docs/TUNING.md; README links the guide. Recorded as deferred above."
    evidence_status: "grep-observed; no failing test"
---

# Phase 1: Truth Baseline Verification Report

**Phase Goal:** As the author, I want the sandbox to stop aborting on this host, the cost figure and the default model to stop lying, and every claim to carry a committed artifact, so that a green suite actually means something.
**Verified:** 2026-12-11T16:17:05Z
**Status:** passed
**Re-verification:** Yes — refresh of the stale 2026-11-23 report against HEAD `3b746b7d` on `main`; source changed after it ran, so every must-have was re-checked (the phase's implementation files are unchanged since the prior report; the changed files — README, TESTING, KNOWN-ISSUES, `headless.rs`, `test-gate.expected`, later pager/shell tests — were re-verified).

## User Flow Coverage

User story: «As the author, I want the sandbox to stop aborting on this host, the cost figure and the default model to stop lying, and every claim to carry a committed artifact, so that a green suite actually means something.»

| Step | Expected | Evidence | Status |
|------|----------|----------|--------|
| Run the sandbox e2e on this host | `deny_paths_e2e` passes unmodified; a mode-000 parent does not abort bwrap; the unsearchable-socket-parent scenario passes | `cargo test -p xai-grok-sandbox --test deny_paths_e2e -j 1` → 14 passed / 0 failed / 1 ignored (the pre-existing `subprocess_entry` harness entry); both key scenarios pass under `SANDBOX_E2E_REQUIRE_ENFORCEMENT=1` | ✓ |
| Attempt an IPv6 destination through `sandbox-run.sh` | The blocked line names the destination in its own family; allowlisted IPv6 and `::1` are permitted; never `non-ip` | `sh scripts/test-sandbox-run.sh` → `ALL PASS (6 assertions)`, exit 0 | ✓ |
| Read the cost of a Flash turn | Flash rates price the worked example at 0.001206 USD; the TUI paints `~$… est.`; headless JSON agrees | `cargo test -p xai-grok-status-line --lib pricing` 8/8; `status_line` 106/106; `headless` 195/195 incl. the three override/equality tests | ✓ |
| Start a session with no model preference | `deepseek-flash` resolves from `default_models.json`; hidden/disabled falls back to the first visible; an explicit default wins | `catalog_default` filter 4/4; `default_models.json:2`; `resolution.rs:92-150`; `context_snapshot.rs:376` | ✓ |
| Check a claim | `docs/evidence/` holds a cast + fixed-schema `report.json` per item, normalized and leak-scanned, with a re-run recipe | 4 Phase-1 items: exact 8 keys, `result: ok`, all steps ok, 8/8 artifact sha256 match, casts v2 (774/3/8/12 events), no `/home` in reports/casts; README recipes; `key-leak-check.sh --scan` PASS | ✓ |
| Trust a green suite | The gate asserts `results == binaries + doctests == expected` and never reads the tail; `config-docs` is a named step; the flake is deterministic with a committed repetition | Gate subset at HEAD: 9 == 7 + 2, step 2 config-docs PASS, leak scan PASS, exit 0; `restore_fetch` 31/31; 5/5 fresh exact runs; committed 35/35 projection. **The full workspace gate at HEAD is deferred to plan 06-05 Task 2 — see Deferred Items; it is not claimed as passed.** | ✓ (mechanism) / deferred (final-tree run) |

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | 01-01: A runtime-socket candidate whose parent is not traversable is skipped in both shapes (unsearchable ancestor; unsearchable last component) | ✓ VERIFIED | `classify_endpoint_error` + `parent_is_traversable` (`runtime_sockets.rs:116-138`) consulted at `:192-203`; `unsearchable_parent_directory_is_skipped` (`runtime_sockets_tests.rs:521`) and `unsearchable_ancestor_is_skipped` (`:552`); `cargo test -p xai-grok-sandbox --lib` this refresh: **389 passed / 0 failed** |
| 2 | 01-01: Every other resolution error stays fatal (symlink, missing parent with live endpoint, LSM denial under a traversable parent, no file name) | ✓ VERIFIED | Pure table pins `PermissionDenied + traversable → Fatal`; `symlink_endpoint_is_fatal` (`:614`), `materialized_socket_paths_propagate_parent_resolution_errors` (`:271`), `unreadable_endpoint_under_traversable_parent_is_materialized` (`:592`); 389/0 lib run |
| 3 | 01-01: A candidate inside a mode-000 parent no longer aborts bwrap startup, and `deny_paths_e2e` passes unmodified — no `#[ignore]`, no new skip predicate | ✓ VERIFIED | This refresh: `deny_paths_e2e` → **14 passed / 0 failed / 1 ignored**, exit 0; the only `#[ignore]` is the pre-existing `subprocess_entry` harness entry (`deny_paths_e2e.rs:220`); `skip_if_enforcement_unavailable` unchanged; `/run/containerd` is absent on this host |
| 4 | 01-01: `devbox_genuine_reexec_applies_enforcement` gives re-exec a real obligation on every host | ✓ VERIFIED | Profile `[profiles.genuine] extends = "devbox" deny = ["secret.pem"]` (`deny_paths_e2e.rs:1181-1188`); exact test passes with `SANDBOX_E2E_REQUIRE_ENFORCEMENT=1` this refresh |
| 5 | 01-02: `sandbox-run.sh` resolves the allow host over both families and refuses an IPv6 destination by naming it, never `non-ip` | ✓ VERIFIED | `scripts/egress_guard.c` `getaddrinfo(AF_UNSPEC)` (`:108`), family-tagged allowlist, `inet_ntop` destination formatting (`:84-94,148-153`); harness assertions 1–2 PASS this refresh |
| 6 | 01-02: An allowlisted IPv6 address and IPv6 loopback are permitted | ✓ VERIFIED | `sh scripts/test-sandbox-run.sh` assertions 3–4 PASS (`::1`, `::ffff:127.0.0.1`, IPv6 allowlist + v4-mapped spelling) |
| 7 | 01-02: `::ffff:1.2.3.4` and `1.2.3.4` are one allowlist entry; IPv4 behaviour unchanged | ✓ VERIFIED | v4-mapped normalized to 4-byte form on store and match (`egress_guard.c:64-75,120-141`); harness assertions 4–5 PASS |
| 8 | 01-02: `sh scripts/test-sandbox-run.sh` proves the above offline and exits non-zero on any failure | ✓ VERIFIED | Ran this refresh: `ALL PASS (6 assertions)`, exit 0; the script tracks `FAIL` and exits 1 (`test-sandbox-run.sh:223-229`) |
| 9 | 01-02: `scripts/egress-check.sh` prose no longer describes the fixed `non-ip` bug | ✓ VERIFIED | `scripts/egress-check.sh:548` states the refused address is named in its own family's notation and `non-ip` only covers a non-IP family |
| 10 | 01-03: A `deepseek-v4-flash` turn prices at Flash rates — worked example totals 0.001206 USD | ✓ VERIFIED | `FLASH_ALIAS_PRICING_MODEL` + `ModelPricing::flash()` (`pricing.rs:36,69-79`); defaults name both `deepseek-flash` and `deepseek-v4-flash` (`:91-93`); `cargo test -p xai-grok-status-line --lib pricing` this refresh: **8 passed** incl. `flash_alias_worked_example_is_exact` |
| 11 | 01-03: The TUI cost item renders `~$0.0042 est.`, `~$0.37 est.`, `~$0.01 est.` and omits below $0.0001 | ✓ VERIFIED | `MIN_DISPLAYED_COST_USD = 0.0001` and `format_cost` (`segments.rs:20,141-156`); `cost_renders_the_estimate_at_fixed_width_per_branch` passes in this refresh's **106-test** status_line run |
| 12 | 01-03: The cost segment stays `Dim`, adds no second segment, and `Cost` stays out of `varies_mid_turn` | ✓ VERIFIED | `StatusLineItem::varies_mid_turn` maps `Cost => false` (`xai-grok-status-line/src/config.rs:363-374`); `cost_segment_stays_dim_at_every_value` asserts exactly one `Dim` segment; 106/106 status_line run |
| 13 | 01-03: Headless `json` and `streaming-messages-json` price from the resolved `[ui.status_line.pricing]` and agree with the TUI float | ✓ VERIFIED | `status_line_pricing()` → `HeadlessEmitter::new_with_pricing` (`headless.rs:925-960`), `attach_cost_estimate` (`:335-360`), `reducer_for_with_pricing` → `MessagesReducer`; `headless` this refresh: **195 passed** incl. `json_result_honours_status_line_pricing_override`, `messages_result_honours_status_line_pricing_override`, `tui_and_headless_report_the_same_cost_for_one_override` |
| 14 | 01-04: With no preference a session resolves `deepseek-flash` via `default_models.json` in `first_or_fallback` | ✓ VERIFIED | `"default": "deepseek-flash"` (`default_models.json:2`); `resolution.rs:92-119`; `catalog_default` this refresh: **4 passed** incl. `catalog_default_is_the_resolved_default` (`config_tests.rs:2527`) |
| 15 | 01-04: A hidden or disabled default falls back to the first visible entry (never an unselectable id) | ✓ VERIFIED | `resolution.rs:**92-119** visible lookup then `visible.first()`; `hidden_catalog_default_falls_back_to_first_visible` (`:2543`) and `absent_catalog_default_falls_back_to_first_visible` (`:2567`) pass in the 4-test run |
| 16 | 01-04: An explicit `[models] default` still wins and picker order is unchanged | ✓ VERIFIED | `model_pref` (CLI > env > config) is matched before `first_or_fallback` (`resolution.rs:121-150`); no sort is applied to the catalog/picker projection |
| 17 | 01-04: Shipped docs state the Flash default, the 63/63 at-ceiling caveat and both revert spellings | ✓ VERIFIED | `11-custom-models.md:9-13` and `05-configuration.md:51,117-121` name `deepseek-flash`, 63/63 and both `/model deepseek-v4-pro` and `-m deepseek-v4-pro`; `docs/TUNING.md:39-50`; README now links the guide (see Deferred) |
| 18 | 01-05: `test-gate.sh` refuses below 150 GB, serialises on the build lock, and runs both cargo steps with the three key vars unset | ✓ VERIFIED | `test-gate.sh:55-58` (disk-guard 150), `:63-65` (flock re-exec on `/tmp/team-build.lock`), `:148-166` (`env -u` ×3); the refresh's subset run printed the disk-guard line and ran under the lock |
| 19 | 01-05: Completeness is asserted arithmetically — `results == binaries + doctests == expected` — and never read from the tail | ✓ VERIFIED | `test-gate.sh:175-263`; subset run at HEAD: `results=9 (raw 9) binaries=7 doctests=2`, `9 == 9` PASS; `scripts/test-gate.expected` carries `results=310, binaries=221, doctests=89` from the 2026-11-26 green run at `e79aef5b` (clean tree, `2026-11-26T17:14:55Z`) |
| 20 | 01-05: The expected count only moves via `--refresh-expected`, which writes only after a green run with commit/date/three numbers | ✓ VERIFIED | `test-gate.sh:265-293`; the checked-in header names `scripts/test-gate.sh --refresh-expected`, commit `e79aef5b0d41433ab7f7a2e812b363d4e5c7f00e`, `# tree: clean`, date, and the three numbers |
| 21 | 01-05: `cargo test -p xai-grok-shell --lib --features config-docs` is a named gate step, and the two env-global shell tests share one serial key | ✓ VERIFIED | `test-gate.sh:160-173`; the refresh's subset gate ran step 2 to **PASS** at HEAD; bare `#[serial_test::serial]` on `record_and_lookup_round_trip` (`folder_trust.rs:451-452`) and `set_consent_answer_is_monotonic_per_account` (`consent_tests.rs:41-43`) |
| 22 | 01-05/01-06: The `git_gate`/`restore_fetch` timing flake is made deterministic — every process-death assertion observes death through a deadline-bounded poll, the poll's bound is unit-pinned, and a committed 35/35 post-fix repetition shows zero rotation (TEST-03) | ✓ VERIFIED | `wait_until_dead` (`restore_fetch_tests.rs:635-643`, 5 s / 20 ms) at all five sites (`:589,593,756,793,802`); `wait_until_dead_is_bounded_and_deadline_respecting` (`:654`) passes; no `#[ignore]`; `restore_fetch.rs` sha256 `7bc753de…` unchanged; this refresh: `restore_fetch` filter **31 passed**, `fetch_timeout_sigkills_term_immune_grandchild` **5/5** exact runs green; committed item: 8-key report `result: ok`, 7/7 steps, hashes match, 35/35 lines `rc=0 named=ok` with one distinct passed count (1695 at the evidence tree) and the cast carries all 35 lines |
| 23 | 01-05/01-06: `docs/evidence/` holds a cast + fixed-schema `report.json` per Phase-1 item with absolute paths normalized out, and the convention is documented | ✓ VERIFIED | 4 items (test-gate, ipv6-report, cost-estimate, determinism); 4 reports with exactly the 8 keys, `result: ok`, all steps ok (4/7/6/4); 8/8 artifact sha256 match; casts valid v2 (12/8/774/3 events); no `/home`, `/tmp` or username in `report.json`/casts; `docs/evidence/README.md` documents layout, keys, normalization and re-run recipes incl. determinism |
| 24 | 01-05: `scripts/key-leak-check.sh` can scan `docs/evidence` without a release binary and passes | ✓ VERIFIED | `--scan` mode fails closed on grep rc≥2; this refresh: `scripts/key-leak-check.sh --scan docs/evidence` → `PASS`, exit 0; also gate step 3 PASS in the subset run |

**Score:** 24/24 truths verified (0 present, behavior-unverified)

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | The full `cargo test --workspace` green run at HEAD (ROADMAP success criterion 2's runtime clause) | Phase 6 plan 06-05 Task 2 (pre-freeze checklist) | The refresh's full gate was started under flock at HEAD and stopped by orchestrator direction after ~36 minutes: SIGTERM, step 1 rc=143, **172 test-result lines with 0 `test result: FAILED`**, step 2 not completed. Last recorded full green run: 2026-11-26 at `e79aef5b` (310/221/89, per `scripts/test-gate.expected` and KNOWN-ISSUES). **Not claimed as passed**; Task 2 runs the authoritative final-tree gate. |
| 2 | `README.md` restating the Flash default, 63/63 caveat and revert path (01-04 plan artifact) | Phase 6 DOCS-04 (complete) | The 2026-11-27 README condensation (`31f27ad5`) removed the model prose; the requirement is met by the shipped user guide (`11-custom-models.md:9-13`, `05-configuration.md:117-121`) and `docs/TUNING.md:39-50`; README links the guide. |

### Advisory (New Scope, Unevidenced)

New-scope findings from this re-verification with no deterministic evidence — reported, not blocking.

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | `TESTING.md:12-24` still says `scripts/test-gate.expected` (308/219) is stale and `check-egress.sh --strict` is red | other | At HEAD the expected file is 310/221/89 and `--strict` exits 0; the banner predates both. Phase 6 DOCS-02/freeze checklist owns it; no failing test |
| 2 | `KNOWN-ISSUES.md:5-7` says the test state/expected count is stale while its body (lines 52-55) records the 2026-11-26 refresh | other | Internal header/body inconsistency; the body is correct; no failing test |
| 3 | `docs/evidence/01-truth-baseline/test-gate/notes.md:111` says the re-run should expect `results=308` | other | Dated historical item; the checked-in expected count is 310 and the gate still passes; KNOWN-ISSUES records the refresh |
| 4 | `README.md` no longer restates the Flash default/caveat/revert path | other | Covered by the user guide and TUNING; recorded as deferred item 2; DEF-01 remains met |

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/codegen/xai-grok-sandbox/src/runtime_sockets.rs` | pure classifier + traversability probe | ✓ VERIFIED | `EndpointError`, `classify_endpoint_error` (116), `parent_is_traversable` (136); consumed by `materialize_runtime_socket_deny_paths_from` (142) |
| `crates/codegen/xai-grok-sandbox/src/runtime_sockets_tests.rs` | fixture matrix | ✓ VERIFIED | skip/fatal fixtures incl. `:521`, `:552`, `:592`, `:614`; runs in the 389-test lib suite |
| `crates/codegen/xai-grok-sandbox/tests/deny_paths_e2e.rs` | retargeted genuine scenario, unsearchable-parent scenario | ✓ VERIFIED | 14/0/1 executed; both key scenarios pass under required enforcement |
| `scripts/egress_guard.c` | checked-in shim, AF_UNSPEC family-tagged allowlist | ✓ VERIFIED | Exercised by the harness over the real shim |
| `scripts/test-sandbox-run.sh` | offline six-assertion harness | ✓ VERIFIED | exit 0, `ALL PASS (6 assertions)` |
| `crates/codegen/xai-grok-status-line/src/pricing.rs` | Flash ids + `ModelPricing::flash()` | ✓ VERIFIED | rates 0.006/0.30/1.20; both `deepseek-flash` and `deepseek-v4-flash` entries; 8/8 pricing tests |
| `crates/codegen/xai-grok-pager/src/views/status_line/segments.rs` | `MIN_DISPLAYED_COST_USD`, estimate formatter | ✓ VERIFIED | `format_cost` (147), stable width, `~$… est.`; 106/106 status_line tests |
| `crates/codegen/xai-grok-pager/src/headless.rs` | resolved pricing table on `HeadlessEmitter` | ✓ VERIFIED | `new_with_pricing` (132), `status_line_pricing` (925), `attach_cost_estimate` (335); both output paths |
| `crates/codegen/xai-grok-models/default_models.json` | `"default": "deepseek-flash"` | ✓ VERIFIED | line 2; `deepseek-flash` entry at `:53`, hidden alias at `:98` |
| `crates/codegen/xai-grok-shell/src/agent/model_catalog/resolution.rs` | catalog default preferred in `first_or_fallback` | ✓ VERIFIED | visible `default_model()` lookup before `visible.first()`; explicit preference matched first |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/context_snapshot.rs` | pins `deepseek-flash` | ✓ VERIFIED | assertion at line 376 |
| `README.md`, `05-configuration.md`, `11-custom-models.md`, `docs/TUNING.md` | default + caveat + revert path | ✓ VERIFIED | user guide and TUNING carry all three; README condensed (deferred item 2) |
| `scripts/test-gate.sh`, `scripts/test-gate.expected` | counted gate + checked-in count | ✓ VERIFIED | subset 9 = 7 + 2 at HEAD; expected 310/221/89 with `e79aef5b` provenance |
| `scripts/evidence.py`, `docs/evidence/README.md` | evidence helper + convention | ✓ VERIFIED | stdlib-only; 8-key schema and fail-closed finish; recipes exercised |
| `docs/evidence/01-truth-baseline/{test-gate,ipv6-report,cost-estimate,determinism}/` | cast + report + notes | ✓ VERIFIED | 4/4 schema-exact, hashes match, casts v2; 36 files |
| `crates/codegen/xai-grok-workspace/src/restore_fetch_tests.rs` | bounded death poll, five sites, bounds test | ✓ VERIFIED | `wait_until_dead` + constants + bounds test; no `#[ignore]` |
| `crates/codegen/xai-grok-workspace/src/restore_fetch.rs` | production teardown untouched | ✓ VERIFIED | sha256 `7bc753de81e646fbe76e7c1052113998b9a0551c49d1d0f660b1f7e7acd3c8aa` |
| `KNOWN-ISSUES.md`, `TESTING.md`, `01-05-SUMMARY.md` | 2-in-35 falsification + fix + evidence path | ✓ VERIFIED | all three cite the determinism item; the five-run claim is marked superseded |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `materialize_runtime_socket_deny_paths_from` | bwrap deny handoff | `append_socket_denies` → `resolve_profile_with_runtime_sockets` → `bwrap_deny_plan` | WIRED | e2e subprocess asserts the skipped `/.docker/` candidate is absent from args and `__GROK_BWRAP_RUNTIME_SOCKET_DENY` |
| `getaddrinfo(AF_UNSPEC)` | blocked report | family-tagged allowlist → `connect` match → `format_destination` | WIRED | harness assertions 1–5 over the real shim this refresh |
| `scripts/sandbox-run.sh` | the binary | `cc scripts/egress_guard.c` → `LD_PRELOAD` → `exec` | WIRED | harness assertion 6 runs the real script end to end with `BIN=/bin/echo` |
| `[ui.status_line.pricing]` | TUI cost row | `StatusLineConfig::pricing()` → `AppView::fill_estimated_cost` | WIRED | `config.rs:200`; `status_line_policy.rs:275-290`; 106-test status_line run |
| `[ui.status_line.pricing]` | headless estimate | `status_line_pricing(raw_config)` → `HeadlessEmitter::new_with_pricing` → `attach_cost_estimate` | WIRED | `headless.rs:925-960,335-360`; override tests pass |
| `HeadlessEmitter::new_with_pricing` | streaming-messages reducer | `reducer_for_with_pricing` → `MessagesReducer::estimated_cost_usd` | WIRED | `reducer/mod.rs:436-455`, `messages/usage.rs:97-117`; test passes |
| `default_models.json` `default` | session model id | `default_model()` → `resolve_default_model` first_or_fallback → `ModelsManager` | WIRED | 4 resolver tests pass; `include_str!` compile-time source |
| build graph executables | gate count equality | `cargo test --no-run --message-format=json` → `jq` → unique executables | WIRED | subset 7 binaries + 2 doctests = 9 results |
| `docs/evidence` | leak assertion | `key-leak-check.sh --scan docs/evidence` as gate step 3 | WIRED | PASS this refresh and in the subset gate |
| `wait_until_dead` | `pid_alive` | loop: sleep 20 ms while alive, `false` at the 5 s deadline | WIRED | five call sites; `pid_alive` unchanged |
| repetition driver | committed projection log | per-run raw log → `run NN/35: rc= named=ok <test result>` → `repetition-35-runs.log` | WIRED | 35/35 lines, 1695 passed, one distinct count |
| projection log | `report.json` | four fail-closed `awk` count steps + artifact sha256 | WIRED | 7/7 steps ok; 4 artifact hashes match |
| `script -T` typescript | `determinism.cast` | `scripts/evidence.py cast` | WIRED | valid v2 header; 3 events; all 35 lines present |
| corrected documents | determinism item | `KNOWN-ISSUES.md`, `TESTING.md`, `01-05-SUMMARY.md` cite the path | WIRED | grep confirms all three; numbers match the committed log |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
|----------|---------------|--------|--------------------|--------|
| TUI status row | `ctx.cost.total_cost_usd` | live session usage + model id → resolved pricing table | Yes (provider-reported cost wins; else local estimate) | ✓ FLOWING |
| Headless `json` result | `estimated_cost_usd` | `_meta.usage` buckets + resolved table | Yes | ✓ FLOWING |
| `streaming-messages-json` result | `estimated_cost_usd` | reducer usage projection + injected table | Yes | ✓ FLOWING |
| Session default model | initial model id | `default_models.json` → `default_model()` → resolver | Yes | ✓ FLOWING |
| Gate verdict | `results`, `binaries`, `doctests` | real cargo log + build graph | Yes (no static fallback) | ✓ FLOWING |
| Evidence report | `steps[].ok`, `result` | `evidence.py step` real exit codes | Yes (refuses `ok` over a failed step) | ✓ FLOWING |
| Determinism projection | `rc`, `named`, `test result:` per line | each run's real cargo log via the driver | Yes (35 distinct raw logs cross-checked by the prior verifier; raw logs not committed, disclosed) | ✓ FLOWING |
| Determinism report steps | four counts + leak scan | fail-closed `awk` over the committed log; real scan exit | Yes | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| IPv6 refusal names the destination | `sh scripts/test-sandbox-run.sh` | `ALL PASS (6 assertions)`, exit 0 | ✓ PASS |
| Sandbox lib fixture matrix | `cargo test -p xai-grok-sandbox --lib -j 1` | 389 passed / 0 failed | ✓ PASS |
| Sandbox e2e unmodified | `cargo test -p xai-grok-sandbox --test deny_paths_e2e -j 1` | 14 passed / 0 failed / 1 ignored (pre-existing harness entry) | ✓ PASS |
| Key e2e under required enforcement | same binary, `SANDBOX_E2E_REQUIRE_ENFORCEMENT=1`, `--exact` per scenario | `devbox_genuine_reexec_applies_enforcement` ok; `unsearchable_socket_parent_does_not_abort_reexec` ok | ✓ PASS |
| Flash pricing | `cargo test -p xai-grok-status-line --lib pricing` | 8 passed / 0 failed | ✓ PASS |
| TUI cost rendering | `cargo test -p xai-grok-pager --lib -- status_line` | 106 passed / 0 failed incl. the three cost tests | ✓ PASS |
| Headless/TUI cost equality | `cargo test -p xai-grok-pager --lib -- headless` | 195 passed / 0 failed incl. all three override/equality tests | ✓ PASS |
| Default model resolver | `cargo test -p xai-grok-shell --lib -- catalog_default` | 4 passed / 0 failed | ✓ PASS |
| Determinism unit suite | `cargo test -p xai-grok-workspace --lib -- restore_fetch` | 31 passed / 0 failed | ✓ PASS |
| Previously flaky exact test (fresh repetition) | 5 × `cargo test -p xai-grok-workspace --lib -- --exact restore_fetch::tests::fetch_timeout_sigkills_term_immune_grandchild` | 5/5 rc=0, each `1 passed; 0 failed` | ✓ PASS |
| Gate mechanism at HEAD | `scripts/test-gate.sh --package xai-grok-status-line --package xai-grok-sandbox` | exit 0; `results=9 (raw 9) binaries=7 doctests=2`; `9 == 9` PASS; step 2 config-docs PASS; leak scan PASS; `GATE PASS (SUBSET)` | ✓ PASS |
| Full workspace gate at HEAD | `scripts/test-gate.sh --log-dir /tmp/gate-01-refresh` (clean env) | **Stopped by orchestrator direction** after ~36 min: step 1 SIGTERM (rc=143), 172 test-result lines, **0 FAILED**; step 2 did not complete | ⚠️ STOPPED — deferred to plan 06-05 Task 2 (not a test failure; not claimed as passed) |
| Full workspace-crate lib suite (verifier environment) | `cargo test -p xai-grok-workspace --lib -- --test-threads=4` | 1696 passed / 1 failed: `sandbox::real_wiring_tests::off_starts_no_proxy_and_the_real_child_sees_no_sandbox` (the agent shell snapshot leaks into the child argv); the exact test passes under `env -i` (1 passed) | ⚠️ ENVIRONMENT — not a Phase-1 failure; the clean-env gate exercises it |
| Key-leak scan over evidence | `scripts/key-leak-check.sh --scan docs/evidence` | `PASS`, exit 0 | ✓ PASS |
| Egress gate | `scripts/check-egress.sh --strict` | `HARD egress gate: OK`, exit 0 (prior deferred item resolved at HEAD) | ✓ PASS |
| Script syntax/lint | `bash -n`, `sh -n` (4 scripts), `shellcheck --shell=sh`, `py_compile` | all exit 0 | ✓ PASS |
| Evidence schema/hashes/casts | Python check over `docs/evidence/01-truth-baseline/*` | 4/4 exact 8 keys; 4/4 `result: ok`; all steps ok; 8/8 artifact sha256 match; casts v2 (12/8/774/3); no `/home` in reports/casts | ✓ PASS |
| Tree state | `git status --short` | only the pre-existing `.planning/STATE.md` and `.planning/state.json` edits | ✓ PASS |

### Probe Execution

No `probe-*.sh` is declared by any Phase-1 plan and none exists under `scripts/*/tests/`; the phase is not a migration/tooling probe phase. Its script harnesses (`test-sandbox-run.sh`, `test-gate.sh`) were executed directly. **N/A**.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| SBOX-01 | 01-01 | Non-traversable deny parents skipped; fail-closed elsewhere | ✓ MET | Truths 1–2; classifier table; 389/0 lib suite |
| SBOX-02 | 01-01, 01-02 | Root-only deny parent no longer aborts bwrap; `sandbox-run.sh` reports IPv6 | ✓ MET | Truths 3–9; e2e 14/0/1; harness 6/6 |
| TEST-01 | 01-05 | Workspace suite exits 0 with zero failures, completeness-asserted | ✓ MET (mechanism at HEAD; final-tree run deferred) | Truth 19; subset 9 = 7 + 2; expected 310/221/89 provenance; full tree run deferred to 06-05 Task 2 |
| TEST-02 | 01-05 | `config-docs` feature tests run as a named gate step | ✓ MET | Truth 21; step 2 PASS in the HEAD subset run |
| TEST-03 | 01-05, 01-06 | `git_gate`/`restore_fetch` flake deterministic or explicitly quarantined | ✓ MET | Truth 22; bounded poll at all five sites + unit-pinned bound; committed 35/35; 5/5 fresh exact runs |
| EVID-01 | 01-05, 01-06 | Committed cast + `report.json` per item, absolute artifact paths normalized | ✓ MET | Truth 23; 4 items, schema-exact, hashes match, no absolute paths |
| EVID-02 | 01-05 | Convention documented and re-runnable | ✓ MET | `docs/evidence/README.md` layout/keys/normalization/re-run recipes incl. determinism; each item's `notes.md` has a recipe |
| COST-01 | 01-03 | `deepseek-v4-flash` priced at Flash rates | ✓ MET | Truth 10; both Flash ids in `pricing.rs`; 8/8 pricing tests |
| COST-02 | 01-03 | TUI cost labelled as an estimate | ✓ MET | Truths 11–12; 106/106 status_line tests; evidence item |
| COST-03 | 01-03 | Headless honours `[ui.status_line.pricing]` | ✓ MET | Truth 13; both output paths; equality test |
| DEF-01 | 01-04 | `deepseek-flash` catalog default with caveat and revert path | ✓ MET | Truths 14–17; JSON default; resolver tests; user guide + TUNING |

**Coverage:** 11/11 Phase-1 requirement IDs accounted for (the six plans declare all 11; no orphaned Phase-1 ID in REQUIREMENTS.md). 11 met, 0 not met.

### Decision Coverage

Skipped — `gsd_run query check.decision-coverage-verify` returned `{"skipped": true, "reason": "no trackable decisions", "blocking": false}` for `01-CONTEXT.md`.

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| `runtime_sockets_tests.rs`, `deny_paths_e2e.rs` | SBOX-01, SBOX-02 | yes | 0 (1 pre-existing harness entry) | no | Behavioral | PASS |
| `pricing.rs` tests | COST-01 | 8 | 0 | no | Value | PASS |
| `segments_tests.rs` (status_line) | COST-02 | yes | 0 | no | Value | PASS |
| `headless_tests.rs`, `result_usage.rs` | COST-03 | yes | 0 | no | Behavioral | PASS |
| `config_tests.rs` (`catalog_default` group) | DEF-01 | 4 | 0 | no | Value | PASS |
| `restore_fetch_tests.rs` | TEST-03 | 31 in filter | 0 | no | Behavioral | PASS |
| Evidence projection/leak counts | TEST-01, EVID-01 | 35/35 | 0 | no (raw logs sourced from real runs; disclosed) | Behavioral | PASS |

**Disabled tests on requirements:** 0 → no blocker.
**Circular patterns detected:** 0 → no blocker.
**Insufficient assertions:** 0.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `README.md` | — | Flash default/caveat/revert text removed by the 2026-11-27 condensation; the user guide and TUNING carry it and README links the guide | ℹ️ Info | DEF-01 met; recorded as deferred item 2 |
| `TESTING.md` | 12-24, 82 | Status banner calls the expected file stale (308/219) and `--strict` red; at HEAD both are resolved | ℹ️ Info | Documentation drift owned by Phase 6 DOCS-02/freeze checklist |
| `KNOWN-ISSUES.md` | 5-7 | Header says the test state/expected count is stale; the body records the 2026-11-26 refresh | ℹ️ Info | Internal inconsistency; body correct |
| `docs/evidence/01-truth-baseline/test-gate/notes.md` | 111 | Re-run recipe says expect `results=308`; the checked-in expected count is 310 | ℹ️ Info | Historical item; gate still passes |
| `docs/evidence/01-truth-baseline/determinism/` | — | Raw per-run logs are not committed; the cast buffers 3 events | ℹ️ Info | Disclosed in `notes.md`; the 35-line projection and cast are the durable proof |
| `crates/codegen/xai-grok-pager/src/views/status_line/segments.rs` | — | No `TODO`/`TBD`/`FIXME`/`XXX` remains in files changed by this phase | ℹ️ Info | Debt-marker gate clean |

### Human Verification Required

None status-gating. Every user-facing output this phase claims is pinned by exact-string tests or committed artifacts: the cost strings (`~$0.0042 est.`, `~$0.37 est.`, `~$0.01 est.`, hidden below $0.0001), the default-model prose (user guide + TUNING), and the evidence recipes (exercised). No success criterion requires a visual or prose judgement, so no `human_needed` item is raised.

Non-gating observations (no status impact): live TUI legibility at the terminal's width, prose quality of the guide, and a clean-clone walk-through of the evidence re-run recipes remain useful reviewer checks but are not required to establish any must-have.

### Gaps Summary

No gaps. All 24 must-haves are verified at HEAD, every artifact is substantive and wired, and every key link holds. The only open item is the full workspace green run at HEAD, which this refresh started and the orchestrator deliberately stopped after ~36 minutes (SIGTERM; 172 of ~310 test targets recorded, 0 failures; step 2 not completed); the authoritative final-tree run is plan 06-05 Task 2's pre-freeze checklist, and this report does not claim it passed. The previously deferred `scripts/check-egress.sh --strict` item is now green at HEAD (exit 0). Documentation drift (TESTING/KNOWN-ISSUES banners, the evidence item's 308 expectation, the condensed README) is recorded as advisory and does not affect any must-have.

---

_Verified: 2026-12-11T16:17:05Z_
_Verifier: Claude (gsd-verifier)_
