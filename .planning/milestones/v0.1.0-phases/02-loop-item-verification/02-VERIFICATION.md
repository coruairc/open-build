---
phase: 02-loop-item-verification
verified: 2026-12-11T16:38:16Z
status: passed
score: "11/11"
covered_files:
  - ".planning/phases/02-loop-item-verification/02-01-PLAN.md"
  - ".planning/phases/02-loop-item-verification/02-01-SUMMARY.md"
  - ".planning/phases/02-loop-item-verification/02-02-PLAN.md"
  - ".planning/phases/02-loop-item-verification/02-02-SUMMARY.md"
  - ".planning/phases/02-loop-item-verification/02-03-PLAN.md"
  - ".planning/phases/02-loop-item-verification/02-03-SUMMARY.md"
  - ".planning/phases/02-loop-item-verification/02-04-PLAN.md"
  - ".planning/phases/02-loop-item-verification/02-04-SUMMARY.md"
  - ".planning/phases/02-loop-item-verification/02-05-PLAN.md"
  - ".planning/phases/02-loop-item-verification/02-05-SUMMARY.md"
  - ".planning/phases/02-loop-item-verification/02-06-PLAN.md"
  - ".planning/phases/02-loop-item-verification/02-06-SUMMARY.md"
  - ".planning/phases/02-loop-item-verification/02-VALIDATION.md"
  - "KNOWN-ISSUES.md"
  - "crates/codegen/xai-grok-pager-bin/tests/headless_loop_items.rs"
  - "crates/codegen/xai-grok-pager-pty-harness/src/scenarios/plan_approval_resume.rs"
  - "crates/codegen/xai-grok-pager-pty-harness/tests/pty_e2e/permission_mode_resume.rs"
  - "crates/codegen/xai-grok-pager-pty-harness/tests/pty_e2e/permission_prompt_outcomes.rs"
  - "crates/codegen/xai-grok-pager-pty-harness/tests/pty_e2e/plan_mode_read_only.rs"
  - "crates/codegen/xai-grok-pager-pty-harness/tests/pty_e2e_shell_tools.rs"
  - "crates/codegen/xai-grok-pager/docs/user-guide/22-permissions-and-safety.md"
  - "crates/codegen/xai-grok-pager/src/app/acp_handler/permissions.rs"
  - "crates/codegen/xai-grok-pager/src/headless.rs"
  - "crates/codegen/xai-grok-pager/src/views/permission_view.rs"
  - "crates/codegen/xai-grok-shell/src/session/acp_session_tests/plan_mode_edit_gate_tests.rs"
  - "docs/evidence/02-loop-item-verification/key-leak/attestation-dated-revocation-sentence-present.log"
  - "docs/evidence/02-loop-item-verification/key-leak/baseline-whole-tree-key-shape-grep-measured.log"
  - "docs/evidence/02-loop-item-verification/key-leak/canary-product-wrote-no-key-material.log"
  - "docs/evidence/02-loop-item-verification/key-leak/canary-the-provider-path-really-ran.log"
  - "docs/evidence/02-loop-item-verification/key-leak/key-leak.cast"
  - "docs/evidence/02-loop-item-verification/key-leak/notes.md"
  - "docs/evidence/02-loop-item-verification/key-leak/report.json"
  - "docs/evidence/02-loop-item-verification/key-leak/scan-committed-evidence-tree-is-clean.log"
  - "docs/evidence/02-loop-item-verification/key-leak/scan-every-path-this-phase-committed-is-clean.log"
  - "docs/evidence/02-loop-item-verification/key-leak/scan-item-directory-clean-after-the-note.log"
  - "docs/evidence/02-loop-item-verification/live-smoke/adapter-smoke-transcript.txt"
  - "docs/evidence/02-loop-item-verification/live-smoke/adapter-smoke.cast"
  - "docs/evidence/02-loop-item-verification/live-smoke/live-smoke-transcript.txt"
  - "docs/evidence/02-loop-item-verification/live-smoke/live-smoke.cast"
  - "docs/evidence/02-loop-item-verification/live-smoke/loop-edit-tool-ran.log"
  - "docs/evidence/02-loop-item-verification/live-smoke/loop-resumed-the-same-session.log"
  - "docs/evidence/02-loop-item-verification/live-smoke/loop-shell-tool-ran.log"
  - "docs/evidence/02-loop-item-verification/live-smoke/loop-web-fetch-made-a-real-connection.log"
  - "docs/evidence/02-loop-item-verification/live-smoke/notes.md"
  - "docs/evidence/02-loop-item-verification/live-smoke/report.json"
  - "docs/evidence/02-loop-item-verification/live-smoke/smoke-adapter-checks-all-passed.log"
  - "docs/evidence/02-loop-item-verification/permission-mode/notes.md"
  - "docs/evidence/02-loop-item-verification/permission-mode/perm-03-permission-chip-matches-after-resume-by-session-id.log"
  - "docs/evidence/02-loop-item-verification/permission-mode/perm-04-headless-permission-mode-plan-arms-plan-mode.log"
  - "docs/evidence/02-loop-item-verification/permission-mode/permission-mode-before-quit.cast"
  - "docs/evidence/02-loop-item-verification/permission-mode/permission-mode.cast"
  - "docs/evidence/02-loop-item-verification/permission-mode/report.json"
  - "docs/evidence/02-loop-item-verification/permission-prompt/notes.md"
  - "docs/evidence/02-loop-item-verification/permission-prompt/perm-01-three-outcomes-and-the-warning-row-on-a-real-screen.log"
  - "docs/evidence/02-loop-item-verification/permission-prompt/perm-02-auto-mode-probe-line-recorded.log"
  - "docs/evidence/02-loop-item-verification/permission-prompt/perm-02-both-denial-paths-name-both-flags.log"
  - "docs/evidence/02-loop-item-verification/permission-prompt/permission-prompt.cast"
  - "docs/evidence/02-loop-item-verification/permission-prompt/report.json"
  - "docs/evidence/02-loop-item-verification/plan-read-only/notes.md"
  - "docs/evidence/02-loop-item-verification/plan-read-only/plan-read-only-always-approve.cast"
  - "docs/evidence/02-loop-item-verification/plan-read-only/plan-read-only-auto.cast"
  - "docs/evidence/02-loop-item-verification/plan-read-only/plan-read-only-default.cast"
  - "docs/evidence/02-loop-item-verification/plan-read-only/report.json"
  - "docs/evidence/02-loop-item-verification/plan-read-only/sess-02-plan-mode-refuses-out-of-plan-edits-in-every-permission-mode.log"
  - "docs/evidence/02-loop-item-verification/plan-read-only/sess-02-the-gate-takes-no-permission-policy.log"
  - "docs/evidence/02-loop-item-verification/resume-fidelity/notes.md"
  - "docs/evidence/02-loop-item-verification/resume-fidelity/report.json"
  - "docs/evidence/02-loop-item-verification/resume-fidelity/resume-fidelity.cast"
  - "docs/evidence/02-loop-item-verification/resume-fidelity/sess-01-resumed-model-effort-and-plan-state.log"
  - "docs/evidence/02-loop-item-verification/resume-fidelity/sess-03-drafted-plan-survives-quit-and-resume.log"
  - "docs/evidence/02-loop-item-verification/runtime-egress/destination-check.py"
  - "docs/evidence/02-loop-item-verification/runtime-egress/destinations.txt"
  - "docs/evidence/02-loop-item-verification/runtime-egress/egress-allowlist-verdict-passed.log"
  - "docs/evidence/02-loop-item-verification/runtime-egress/egress-destination-table-parsed-and-permitted.log"
  - "docs/evidence/02-loop-item-verification/runtime-egress/egress-provider-and-web-fetch-both-contacted.log"
  - "docs/evidence/02-loop-item-verification/runtime-egress/egress-zero-violations.log"
  - "docs/evidence/02-loop-item-verification/runtime-egress/notes.md"
  - "docs/evidence/02-loop-item-verification/runtime-egress/report.json"
  - "docs/evidence/README.md"
  - "scripts/test-gate.expected"
covered_digest: "v4:sha256:956f82b2f672637ff36bc48c76fbb3ed8d3e9fe4093b5c33aee6567369cf823c"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: "11/11"
  gaps_closed:
    - "scripts/test-gate.expected reflects the new headless_loop_items integration target, so scripts/test-gate.sh can run its completeness assertion green"
  gaps_remaining: []
  regressions: []
deferred:
  - truth: "A full scripts/test-gate.sh run at the current HEAD exits 0 with the refreshed expected counts"
    addressed_in: "Phase 6, plan 06-05 Task 2 (pre-freeze checklist)"
    evidence: "ROADMAP.md Phase 6 Success Criterion 4 requires the pre-freeze checklist to run the completeness-asserted clean suite; the refresh brief defers the authoritative full-tree gate to plan 06-05 Task 2."
---

# Phase 2: Loop-Item Verification — Verification Report

**Phase Goal:** As the author, I want the daily loop — permissions, resume, plan mode — and the runtime egress boundary verified against a real model-driven session with a throwaway key, so that "it works" rests on committed artifacts rather than on a pty scenario I wrote myself.

**Verified:** 2026-12-11T16:38:16Z against HEAD `3b746b7d` on `main`.
**Status:** `passed` — every requirement and every roadmap success criterion is verified from committed artifacts, and the prior report's single gap (the stale `scripts/test-gate.expected`) is closed.
**Re-verification:** Yes — refresh requested by plan 06-05 Task 1. The prior report (`status: gaps_found`, verified 2026-11-25T23:25:03Z) recorded one gap; this report replaces it in place. It is not a hand-edited status: the verdict below is derived from the evidence re-gathered now.

**Score:** 11/11 requirement truths verified. The 02-04 plan-level gate-refresh truth (the prior gap) is also verified, so the phase has no open gaps.

## Gap Closure (Re-verification)

| Prior gap | Status now | Evidence gathered this refresh |
|---|---|---|
| `scripts/test-gate.expected` was stale at `results=308 / binaries=219 / doctests=89` after 02-04 added the `headless_loop_items` target. 02-04's acceptance required `binaries>=220`, `results>=309`, `doctests==89`; `scripts/test-gate.sh` full mode would have failed its expected-count comparison. | **CLOSED** | `scripts/test-gate.expected` now records `results=310`, `binaries=221`, `doctests=89`; `310 == 221 + 89`; header: `# refreshed by: scripts/test-gate.sh --refresh-expected`, `# commit: e79aef5b0d41433ab7f7a2e812b363d4e5c7f00e`, `# tree: clean`, `# date: 2026-11-26T17:14:55Z`. The refresh commit is `be923015` (`test(gate): refresh the expected counts from a green full run`), an ancestor of HEAD; the file is tracked and the working tree carries no diff for it. Plan 02-04's static assertion (`results == binaries + doctests`, `binaries>=220`, `results>=309`, `doctests==89`) passes. |

**What this refresh does not claim.** The full `scripts/test-gate.sh` execution at HEAD was **not run** here (the orchestrator's scope constraint: the authoritative full-tree gate runs once in plan 06-05 Task 2). The stale-file condition the prior gap named is removed and the checked-in counts are statically consistent; the gate's actual green execution at HEAD is recorded under **Deferred Items**, not as passed.

## User Flow Coverage (MVP mode)

Phase 2 is `mode: mvp` in `ROADMAP.md`. The user story's outcome clause is "it works rests on committed artifacts rather than on a pty scenario I wrote myself." The flow below is the author's daily loop as the committed evidence records it.

| # | User-flow step | Expected | Evidence in the codebase (re-checked now) | Verdict |
|---|---|---|---|---|
| 1 | Export a real key and run one model-driven session | Shell, file edit and `web_fetch` all execute against `api.deepseek.com` / `example.com` | `docs/evidence/02-loop-item-verification/live-smoke/live-smoke-transcript.txt` lines 22/24/43: `PASS  shell tool ran …`, `PASS  edit tool ran …`, `PASS  web_fetch made a real connection to example.com`; lines 40/39: `API_CONNECTS=7`, `WEB_FETCH_CONNECTS=1`; `report.json` 5/5 steps ok, 4/4 artifact hashes match | ✓ VERIFIED |
| 2 | Measure egress on the same session | Only provider, `web_fetch` host and AF_UNIX; zero violations | `runtime-egress/report.json` 4/4 steps; the committed `destination-check.py` re-run now exits 0 and reproduces `destinations.txt` byte-for-byte (`parsed 4 rows; API_CONNECTS=7; WEB_FETCH_CONNECTS=1`); table: 7×`api.deepseek.com`, 1×`example.com`, 12×AF_UNIX; `EGRESS_VIOLATIONS=0` | ✓ VERIFIED |
| 3 | Scan for key material and revoke the key | Tree/artifacts clean; revocation recorded, not faked | `key-leak/report.json` 7/7 steps; canary `PASS  fake key absent from 52 saved file(s) and captured output`; provider probe 401; `--scan docs/evidence` and `--scan docs .planning/phases/02-loop-item-verification` both exit 0 now; exactly one dated `Revoked:` line, explicitly "recorded rather than verified" | ✓ VERIFIED (scope caveat below) |
| 4 | Use the interactive permission prompt | Allow-once, allow-for-session, reject; warning on a high-signal command | `permission-prompt/report.json` 3/3 steps; pty test asserts warning + three labels + outcomes; `permission-prompt.cast` contains `Yes, proceed` (5), `Always allow:` (5), `No, reject (type to add feedback)` (4), `Security warning:` (3) | ✓ VERIFIED |
| 5 | Hit headless denial | Fail closed; hint names `--always-approve` and `--permission-mode auto` on stderr and JSON | `perm-02-both-denial-paths-name-both-flags.log` lines 292/325/358 carry both flags on the plain, JSON and auto paths; the test asserts exit 1, both flags, `stopReason: "cancelled"`, no new result key; re-ran the test at HEAD: `headless_permission_denial_names_both_flags` passes | ✓ VERIFIED |
| 6 | Resume a session | Model, effort, plan state restored; permission chip matches | `resume-fidelity/report.json` 2/2 steps; `sess-01` log: `started_model=deepseek-v4-pro … resumed_model=deepseek-v4-pro … resumed_effort=high … override_effort=low`; `sess-03` log: model deepseek-flash before/after and plan body after resume; `permission-mode/report.json` 2/2 steps; re-ran the headless resume test at HEAD: passes (PERM-03 pty caveat below) | ✓ VERIFIED |
| 7 | Enter plan mode | Read-only except the plan file in default, auto, always-approve | `plan-read-only/report.json` 2/2 steps; pty log shows the refusal and the executed plan-file edit in all three modes; unit gate log `11 passed; 0 failed`; re-ran the gate tests at HEAD: 11/11 pass | ✓ VERIFIED |
| 8 | Read the result later | A reviewer can re-run every claim from committed files | `docs/evidence/README.md` `## Re-running the Phase-2 items` names all seven items with commands and expected verdict tokens; every item has `report.json` + `notes.md` (+ casts where a pty was used); 53 committed evidence files present | ✓ VERIFIED |

## Roadmap Success Criteria

| # | Success criterion | Status | Evidence |
|---|---|---|---|
| 1 | Live smoke on a real model-driven session with a throwaway key — shell, edit, `web_fetch` — transcript committed | ✓ VERIFIED | `docs/evidence/02-loop-item-verification/live-smoke/`; `report.json` `result: ok`, `requirements: ["PROOF-01"]`, 5/5 steps, 4/4 artifact hashes; transcript lines quoted above; `adapter-smoke-transcript.txt` `8 passed, 0 failed` with real usage; both casts are the same capture as their transcripts (cast output streams contain all content lines; only script(1)'s `Script started`/`Script done` header/trailer are absent) |
| 2 | Egress on that same session: provider, `web_fetch` host, AF_UNIX only; zero violations; committed | ✓ VERIFIED | `runtime-egress/`; `report.json` 4/4 steps, 3/3 hashes; checker re-run exit 0 reproduces the committed table; negative controls still fail closed; both reports pin the same transcript sha256 `e31161c4…`; explicitly a read-back, not a second run |
| 3 | `key-leak-check.sh` green over tree and artifacts; no key material in logs/sessions/evidence; key revoked | ✓ VERIFIED (with scan-scope caveat) | `key-leak/`; default canary `PASS  fake key absent from 52 saved file(s) and captured output`; `--scan docs/evidence` exit 0; `--scan docs .planning/phases/02-loop-item-verification` exit 0; whole-tree baseline re-measured at HEAD: 2 files / 4 lines across 4,586 tracked files, all in the two redaction crates' `#[cfg(test)]` modules; revocation is a dated author attestation, explicitly not tool-verified. `--scan .` still exits 1 on the scanner's own canary and the two `#[cfg(test)]` redaction strings — see weaknesses. |
| 4 | Prompt three outcomes + warning; headless denial both paths; mode visible/matches after resume; `--permission-mode plan` arms plan mode; `KNOWN-ISSUES.md` corrected, code unchanged | ✓ VERIFIED (PERM-03 caveat) | `permission-prompt/` (PERM-01/02) and `permission-mode/` (PERM-03/04); pty/headless test code and step logs; the `apply_headless_permission_mode` body is byte-identical across the phase (`sha256 29eb9c1c…` at both ends; path-filtered `git log -S` empty); `KNOWN-ISSUES.md:233` is the corrected plan-mode entry and the superseded `does not send session/set_mode` wording is absent; `TESTING.md` was untouched in the phase range |
| 5 | Resume restores model/effort/plan; plan mode read-only except the plan file in every permission mode; drafted plan survives quit/resume as evidence; provenance documented | ✓ VERIFIED | `resume-fidelity/` (SESS-01/03/04) and `plan-read-only/` (SESS-02); logs/casts quoted below; `resume-fidelity/notes.md` provenance table; `crates/codegen/xai-grok-pager/docs/user-guide/22-permissions-and-safety.md:69` provenance paragraph; re-ran the headless resume test and the gate tests at HEAD: pass |

## Requirement Verdicts

Every requirement ID from the six plans is accounted for; no phase-2 requirement is orphaned. REQUIREMENTS.md maps exactly these 11 IDs to Phase 2 and marks them Complete.

| Requirement | Verdict | Exact artifact + step that proves it (re-checked now) |
|---|---|---|
| **PROOF-01** | ✓ VERIFIED | `docs/evidence/02-loop-item-verification/live-smoke/report.json` — `result: "ok"`, `requirements: ["PROOF-01"]`, 5/5 steps ok, 4/4 artifact hashes match: `smoke: adapter checks all passed` (`8 passed, 0 failed`), `loop: shell tool ran`, `loop: edit tool ran`, `loop: web_fetch made a real connection`, `loop: resumed the same session`. Backing transcript lines are in `live-smoke-transcript.txt`; the cast streams carry the same content. |
| **PROOF-02** | ✓ VERIFIED | `runtime-egress/report.json` — 4/4 steps ok, 3/3 hashes. The committed checker re-run now exits 0 and reproduces `destinations.txt` exactly (`parsed 4 rows; API_CONNECTS=7; WEB_FETCH_CONNECTS=1`). The transcript's table has 4 rows, every one `PASS` with reason `unix`/`allowlisted`, and `EGRESS_VIOLATIONS=0`. The report pins the live-smoke transcript sha256 `e31161c4…`. |
| **PROOF-03** | ✓ VERIFIED (scope caveat) | `key-leak/report.json` — 7/7 steps ok, 2/2 hashes: canary PASS (52 saved files), provider 401, `--scan docs/evidence` exit 0, scoped scan exit 0, baseline 2/4 (4,379 tracked at item time; 4,586 at HEAD), dated revocation sentence present, final item scan exit 0. `notes.md` carries exactly one `Revoked:` line and says "recorded rather than verified"; the evidence tree has no `sk-` shape. |
| **PERM-01** | ✓ VERIFIED | `permission-prompt/report.json` step `perm-01: three outcomes and the warning row on a real screen` ok (1 passed). The pty test asserts allow-once runs and removes `build/`, always-allow runs and the identical repeat settles without a prompt, and reject prints `permission was denied` and never reaches the model reply. `permission-prompt.cast` contains all three labels and `Security warning:` (counts 5/5/4/3). At HEAD, `permission_view` 66/66, `acp_handler` 573/573 (includes the splitter and frame tests). |
| **PERM-02** | ✓ VERIFIED | `permission-prompt/report.json` step `perm-02: both denial paths name both flags` ok. The log shows the plain stderr block and the JSON stderr block each carrying the hint and the `Error: permission-gated tool cancelled; …` line with **both** flags; the test asserts exit 1, both flags, `stopReason: "cancelled"`, no new result key. The auto-mode probe line is recorded (observed, not asserted). At HEAD, `headless_loop_items` 3/3 passes, including `headless_permission_denial_names_both_flags`. |
| **PERM-03** | ✓ VERIFIED (evidence-strength warning) | `permission-mode/report.json` step `perm-03: permission chip matches after resume by session id` ok. The pty test launches with `[ui] permission_mode = "always-approve"` and **no** `--permission-mode` on either launch, resolves the one session id from the session directory, resumes `-r <sessionId>`, and asserts the chip on the welcome, agent, last pre-quit and resumed frames plus `transcript_restored=true`. Caveat: the log's chip line prints the `CHIP` constant rather than a measured string, and the cast's reconstructed final frame shows `unknown · plan`; see weaknesses. |
| **PERM-04** | ✓ VERIFIED | `permission-mode/report.json` step `perm-04: headless --permission-mode plan arms plan mode` ok; `perm-04-…log` line 317 matches `Plan mode is active. Do not make any edits or writes to the system.` in the captured request body and line 319 shows the same session's `plan_mode.json state=Active`. `apply_headless_permission_mode` was not changed (body sha256 identical across the phase; path-filtered `git log -S` empty). `KNOWN-ISSUES.md` is corrected and cites the item. At HEAD, `headless_permission_mode_plan_arms_plan_mode` passes. |
| **SESS-01** | ✓ VERIFIED | `resume-fidelity/report.json` step `sess-01: resumed model, effort and plan state` ok; `sess-01-…log`: `started_model=deepseek-v4-pro started_effort=high resumed_model=deepseek-v4-pro resumed_effort=high override_model=deepseek-v4-pro override_effort=low plan_reminder_full=false plan_reminder_sparse=true`. The test asserts equality of model/effort and a plan reminder in the resumed request tail, and that `--effort low` wins on the third resume; one `TestSandbox` serves all three borrowed runs. At HEAD the test passes. Note: the resumed turn carries the **sparse** reminder variant, which contains the stable clause; the full activation variant is in retained history (documented in the item's notes). |
| **SESS-02** | ✓ VERIFIED | `plan-read-only/report.json` steps `sess-02: plan mode refuses out-of-plan edits in every permission mode` and `sess-02: the gate takes no permission policy`, both ok. The pty log shows the refusal naming the plan file and `plan-file edit ran` for `default`, `auto` and `always-approve`; the plan file on disk changed (`SESS02MARKER edited`). The unit test calls `plan_mode_edit_gate` directly with no permission policy in scope and asserts `RejectNonPlanFile` for `SearchReplace`/`ApplyPatch`, `Allow` for the plan file. At HEAD, `plan_mode_edit_gate` 11/11 passes. |
| **SESS-03** | ✓ VERIFIED | `resume-fidelity/report.json` step `sess-03: drafted plan survives quit and resume` ok; `sess-03-…log`: `SESS-03: model deepseek-flash before and after the quit (summary and request body); plan body shown after resume` and `wrote cast: …/resume-fidelity.cast`; the cast contains `GBT3703Repro`, `request changes`, `quit plan` and `GBT3703IMPLEMENTED`. The cast and the recorded exit status came from the same invocation. |
| **SESS-04** | ✓ VERIFIED | `resume-fidelity/notes.md` "Provenance of each resumed setting" names model/effort (session record; explicit flag wins), plan state/plan file (session directory), permission mode (config/CLI, **not** in the session record), and the pager `plan_mode` toggle (per-session). The user guide paragraph at `crates/codegen/xai-grok-pager/docs/user-guide/22-permissions-and-safety.md:69` states the same distinction. Code references were spot-checked in the item and are unchanged. |

## Evidence Item Audit

| Item | Requirements | `result` | Steps | Artifacts (sha256 vs disk) |
|---|---|---|---|---|
| `live-smoke` | PROOF-01 | `ok` | 5/5 ok | 4/4 match |
| `runtime-egress` | PROOF-02 | `ok` | 4/4 ok | 3/3 match (incl. the live-smoke transcript) |
| `key-leak` | PROOF-03 | `ok` | 7/7 ok | 2/2 match (`key-leak.cast`, `notes.md`) |
| `permission-prompt` | PERM-01, PERM-02 | `ok` | 3/3 ok | 4/4 match |
| `permission-mode` | PERM-03, PERM-04 | `ok` | 2/2 ok | 4/4 match |
| `resume-fidelity` | SESS-01, SESS-03, SESS-04 | `ok` | 2/2 ok | 3/3 match |
| `plan-read-only` | SESS-02 | `ok` | 2/2 ok | 5/5 match |

- **Total artifact check:** 25 artifact entries across the seven `report.json` files; every sha256 recomputed from disk matched (0 mismatches, 0 missing).
- **Schema check:** every `report.json` has exactly the fixed key order `item, requirements, date, host, command, steps, artifacts, result`; every `host` is `Linux/x86_64`; every `date` is UTC `…Z`; every `result` is `ok`; every step is `ok` (25/25).
- **Step-log provenance:** every step's log exists and is normalized; no `.evidence-pending.json`, `*.typescript` or `*.timing` intermediates remain in any item.
- **Cast/transcript agreement:** the `live-smoke.cast` output stream contains 51 of the 53 nonempty `live-smoke-transcript.txt` lines, and `adapter-smoke.cast` contains 9 of 11; the two absent lines in each are `script(1)`'s `Script started`/`Script done` header/trailer, which the cast converter omits. Same capture, not a re-run.
- **Cast files:** all ten `.cast` files are non-empty asciinema v2 recordings.
- **Key-leak item honesty:** `notes.md` has exactly one `Revoked:` line, dated `2026-11-25` with the confirmation time `2026-11-25T23:11:13Z`, and says the sentence is present but the revocation cannot be verified; no tool claim is made.
- **README convention:** `docs/evidence/README.md` has `## Re-running the Phase-2 items` naming all seven items with commands and expected verdicts.
- **Path normalization:** no real `/home/<user>/` or `/Users/<user>/` path appears in any report, log, cast or note. Sandbox temp paths in hand-written `notes.md` re-run commands (`/tmp/.tmp…`, `/tmp/opencode/…`) are documented sandbox/build-host paths, not home paths; captured logs and `report.json` are normalized.

## Negative Control (runtime-egress `destination-check.py`)

Command: `python3 docs/evidence/02-loop-item-verification/runtime-egress/destination-check.py <input> /tmp/out`

| Control | Expected | Actual (this refresh) | Result |
|---|---|---|---|
| Committed transcript (positive) | exit 0, 4 rows | `parsed 4 rows; API_CONNECTS=7; WEB_FETCH_CONNECTS=1`, exit 0; output identical to committed `destinations.txt` | PASS |
| Synthetic `FAIL` row | non-zero | exit 1, `row status is not PASS: FAIL` | PASS |
| Reason changed to `frobnicated` | non-zero | exit 1, `row reason outside permitted set: frobnicated` | PASS |
| No table | non-zero | exit 1, `no observed-destinations table found` | PASS |
| `EGRESS_VIOLATIONS=1` | non-zero | exit 1, `EGRESS_VIOLATIONS= is absent or not 0` | PASS |
| `API_CONNECTS=0` | non-zero | exit 1, `API_CONNECTS= is absent or not greater than zero` | PASS |
| `WEB_FETCH_CONNECTS=0` | non-zero | exit 1, `WEB_FETCH_CONNECTS= is absent or not greater than zero` | PASS |
| Dashed separator deleted | still 4 rows | exit 0, `parsed 4 rows; API_CONNECTS=7; WEB_FETCH_CONNECTS=1` | PASS |
| Extra fabricated row labelled `PASS allowlisted` | ideally non-zero | exit 0, `parsed 5 rows; …` (accepted) | **LIMITATION** — the checker validates status/reason, not the destination's identity; it trusts `egress-check.sh`'s classification. The committed transcript is the source and is pinned by sha256, so this does not change the committed verdict. |

## Leak Scans (real exit codes, this refresh)

| Command | Exit | Output |
|---|---|---|
| `scripts/key-leak-check.sh --scan docs/evidence` | **0** | `PASS  no key-shaped string in: docs/evidence` |
| `scripts/key-leak-check.sh --scan docs .planning/phases/02-loop-item-verification` | **0** | `PASS  no key-shaped string in: docs .planning/phases/02-loop-item-verification` |
| `scripts/key-leak-check.sh --scan .` | **1** | `FAIL  key-shaped string found in 3 file(s)`: `./scripts/key-leak-check.sh` (the scanner's own fake canary), `crates/codegen/xai-grok-secrets/src/sanitizer.rs`, `crates/codegen/xai-grok-telemetry/src/redact_common.rs` (deliberate `#[cfg(test)]` redaction strings). No real key material. |
| `grep -c 'Revoked: ' docs/evidence/02-loop-item-verification/key-leak/notes.md` | 0 | `1` |
| `grep -RInE 'sk-[A-Za-z0-9]{20,}' docs/evidence/02-loop-item-verification` | no match | no key-shaped string in the evidence tree |
| Whole-tree baseline: `git ls-files -z \| xargs -0 grep -lIE 'sk-[A-Za-z0-9]{20,}'` etc. | measurement | 2 matching files / 4 matching lines / 4,586 tracked files at HEAD (item recorded 4,379 on 2026-11-25); the same two redaction crates; all four hits inside `#[cfg(test)]` |

## Plan Artifact & Test Audit

| Plan | Required files exist? | Declared test status (re-checked where possible) |
|---|---|---|
| 02-01 | Yes — `live-smoke/{report.json,live-smoke.cast,adapter-smoke.cast,live-smoke-transcript.txt,adapter-smoke-transcript.txt,notes.md}` + five step logs | Live scripts ran; report 5/5 ok; artifacts 4/4 match. No Rust test by design. |
| 02-02 | Yes — `runtime-egress/{report.json,destination-check.py,destinations.txt,notes.md}` + four step logs | Checker re-run exit 0 and byte-identical table; six negative controls exit 1; separator control 4 rows; fabricated-row limitation recorded. |
| 02-03 | Yes — `key-leak/{report.json,key-leak.cast,notes.md}` + seven step logs; `docs/evidence/README.md` section | Canary + two scoped scans exit 0 now; baseline re-measured; attestation present. |
| 02-04 | Yes — pty test, `headless_loop_items.rs`, `permission-prompt/` item; **`scripts/test-gate.expected` is now refreshed** | At HEAD: `headless_loop_items` 3/3 pass; `permission_view` 66/66; `acp_handler` 573/573; `headless` 195/195. The pty test is `#[ignore = "PTY e2e; requires PAGER_BINARY"]` — recorded reason; the item ran it with `--ignored`. Gate counts: 310/221/89, static assertion passes. |
| 02-05 | Yes — `resume-fidelity/` item; `headless_resume_restores_model_effort_and_plan_state`; extended `plan_approval_resume`; user-guide paragraph | At HEAD: the resume test passes (part of the 3/3 `headless_loop_items`). The pty scenario is not `#[ignore]`; not re-executed here (needs a release binary). |
| 02-06 | Yes — `permission-mode/` and `plan-read-only/` items; three test files; `plan_mode_edit_gate_tests.rs`; `KNOWN-ISSUES.md` correction | At HEAD: `plan_mode_edit_gate` 11/11 passes; `headless_permission_mode_plan_arms_plan_mode` passes; the three pty tests are `#[ignore]` (recorded reason) and were not re-executed here. |

- **Prior plan-level gap:** 02-04's `must_haves.artifacts` and acceptance criterion required a refreshed `scripts/test-gate.expected` (`binaries>=220`, `results>=309`). The file now records `binaries=221`, `results=310`, `doctests=89` with `results == binaries + doctests`; the plan assertion passes. `02-VALIDATION.md` still reads `status: draft`, `wave_0_complete: false` and its boxes are unticked; this is bookkeeping (the substance of its Wave-0 test-gate item is satisfied) and is recorded as Info, not a gap.
- **Protected files:** `TESTING.md`, `permission_cursor.rs`, `prompter.rs`, `19-plan-mode.md`, `26-config-reference.md` were untouched across the phase range `6e9d8d88..ac23a569` (`git log` over those paths is empty). `scripts/test-gate.expected` was not touched during the phase; the later refresh commit `be923015` is outside the phase range.
- **No product code change for PERM-04:** the path-filtered `git log -S "apply_headless_permission_mode" -- crates/codegen/xai-grok-pager/src/headless.rs` over the phase range is empty; the function body hashes identically at `6e9d8d88` and `5e1e66cc` (`29eb9c1c…`). The only `headless.rs` changes are the PERM-02 denial copy additions.
- **No debt markers:** `TBD`/`FIXME`/`XXX`/`TODO`/`HACK`/`PLACEHOLDER` scans over every phase-modified source/test/doc file return no hits.

## Behavioral Spot-Checks at HEAD (this refresh)

All cargo runs used `env -u DEEPSEEK_API_KEY -u DEEPSEEK_BUILD_API_KEY` and `flock -w 900 /tmp/team-build.lock`; `scripts/disk-guard.sh 150` passed (850 GB free).

| Behavior | Command | Result | Status |
|---|---|---|---|
| Plan-mode gate rejects outside the plan file with no policy in scope | `cargo test -p xai-grok-shell --lib plan_mode_edit_gate` | `11 passed; 0 failed` (includes `plan_mode_edit_gate_rejects_without_consulting_a_permission_policy`) | ✓ PASS |
| Headless denial, plan arming, resume restore | `cargo test -p xai-grok-pager-bin --test headless_loop_items` | `3 passed; 0 failed` (`headless_permission_denial_names_both_flags`, `headless_resume_restores_model_effort_and_plan_state`, `headless_permission_mode_plan_arms_plan_mode`) | ✓ PASS |
| Warning row paints and chrome grows by one | `cargo test -p xai-grok-pager --lib permission_view` | `66 passed; 0 failed` (module includes `security_warning_paints_above_the_question_and_grows_chrome_by_one`) | ✓ PASS |
| Splitter first-line rule and denial copy text | `cargo test -p xai-grok-pager --lib acp_handler` | `573 passed; 0 failed` (module includes `security_warning_line_keeps_only_the_prefixed_first_line`) | ✓ PASS |
| Denial hint/error composers | `cargo test -p xai-grok-pager --lib headless` | `195 passed; 0 failed` (module includes `permission_cancel_hint_only_fires_for_unapproved_gated_cancel`, which asserts both strings) | ✓ PASS |
| Egress checker positive | `python3 …/destination-check.py …/live-smoke-transcript.txt /tmp/destinations-recheck.txt` | exit 0, `parsed 4 rows; API_CONNECTS=7; WEB_FETCH_CONNECTS=1`; `diff` vs committed `destinations.txt` empty | ✓ PASS |
| Egress checker negative controls | six synthetic mutations | each exit 1 with the named reason; separator-deleted copy still 4 rows | ✓ PASS |
| Pty prompt outcomes (PERM-01) | would need a `PAGER_BINARY` release build | not re-executed; committed step log and cast record the run | ? SKIP (committed evidence) |
| Pty permission chip after resume (PERM-03) | would need a `PAGER_BINARY` release build | not re-executed; committed step log and cast record the run | ? SKIP (committed evidence) |
| Pty plan read-only (SESS-02) | would need a `PAGER_BINARY` release build | not re-executed; committed step log and three casts record the run | ? SKIP (committed evidence) |
| Pty drafted-plan resume (SESS-03) | would need a `PAGER_BINARY` release build | not re-executed; committed step log and cast record the run | ? SKIP (committed evidence) |

## Anti-Patterns / Overclaiming

| Item | Finding | Severity | Impact |
|---|---|---|---|
| `permission-mode/notes.md` + test | The eprintln prints the constant `CHIP` (`"chip before quit = 'always-approve', after -r … = 'always-approve'"`), not a measured value; `contains(CHIP)` can match the resumed process's welcome frame; the committed cast's reconstructed final frame is `unknown · plan`, and only an earlier frame carries `always-approve`; the log's `plan · always-approve` pair is not visible in the cast's final frame. | ⚠️ Warning | PERM-03's claim is still test-asserted on the live emulated screen (welcome, agent, pre-quit, resumed) and the resume is proven by session id + transcript replay, but the artifact is weaker than the notes' wording. The notes do state the chip is a config fact, not session memory. |
| `headless_loop_items.rs` PERM-04 | The `plan_mode.json` half is conditional: if `plan_state_files` is empty the test prints and passes; the reminder assertion is the non-vacuous one. The recorded run did write `state=Active` (log line 319). | ⚠️ Warning | The regression test would not fail a future run that arms the reminder but not the edit gate, despite the summary's "two independent facts". The recorded evidence and the targeted HEAD run have both. |
| `key-leak` whole-tree scope | `--scan .` exits 1 on the scanner's own fake key and two `#[cfg(test)]` redaction strings; the item's gate is the default canary + `--scan docs/evidence` + `--scan docs .planning/…`, with the whole-tree count recorded as a measurement, not an equality gate. The item does not claim `--scan .` is green. | ⚠️ Warning | The roadmap's phrase "green over the tree" is satisfied by the default canary, not by a literal whole-tree `--scan`; no real key is present. The actual live session's saved-session store was not committed/scanned; the canary uses a fake key in an isolated HOME. |
| `02-VALIDATION.md` | Still `status: draft`, `nyquist_compliant: false`, `wave_0_complete: false`, all per-task boxes `⬜ pending`, even though its Wave-0 test-gate requirement is now substantively satisfied. | ℹ️ Info | Planning bookkeeping only; it is not a roadmap success criterion or a requirement. The file was not edited by this read-only refresh. |
| `permission-prompt/notes.md` | Its "Gate count" section records the 02-04 `--refresh-expected` refusal and the then-stale file. The file was refreshed on 2026-11-26, after the item was sealed. | ℹ️ Info | The frozen evidence item remains historically accurate for its time; the evidence convention forbids rewriting a sealed item. The current file is verified directly above. |
| `02-06-SUMMARY.md` | `actuals.commits: 0` and "Working tree intentionally left uncommitted" contradict the committed `5e1e66cc` and the summary's own "Commit policy" section. | ℹ️ Info | Documentation inconsistency in the SUMMARY, not in the artifact; the commit exists and the evidence is committed. |
| `runtime-egress` checker | A fabricated `PASS allowlisted` row is accepted (re-confirmed synthetically: 5 rows, exit 0); the checker cannot distinguish a fabricated table row from a real one. | ℹ️ Info / limitation | The committed table is `egress-check.sh`'s output and the transcript is pinned by sha256; a reviewer re-parses, not re-measures. |
| `live-smoke` item | The key's live/throwaway status is attested by the notes and the provider traffic (`API_CONNECTS=7`, real `cache_read=44544`), not independently reproducible without the key/host; no key material is in the item. | ℹ️ Info / inherent | PROOF-01's live nature rests on the committed transcript; the revocation is PROOF-03's attestation. |

## Advisory (New Scope, Unevidenced)

None — this refresh raised no new-scope blockers.

## Could Not Verify (and why)

- **The live run's key authenticity and the revocation.** No key and no build host are available here, and platform.deepseek.com exposes no revocation API. The transcript's real provider traffic and the notes' parent-shell statement are the evidence; `key-leak/notes.md` correctly records the revocation as the author's dated attestation, not a tool-verified fact.
- **The private pty binaries' provenance.** The pty steps used `/tmp/opencode/02-04/deepseek-build`, `/tmp/opencode/02-05/deepseek-build` and `/tmp/opencode/02-06/deepseek-build`; those copies are not committed and their build commit is asserted by the summaries, not derivable from the cast (the cast shows `0.0.1-rc5`/`0.1.0` headers). The pty test logs and casts are the committed record.
- **The pty tests re-executed at HEAD.** They need a `PAGER_BINARY` release build and a pty; no release binary was built in this refresh. The committed `report.json` step details and step logs record `test result: ok. 1 passed; 0 failed` for each pty step, and the casts were written by the same invocation whose exit status is recorded. The pty test sources are present and their assertions are unchanged apart from rustfmt.
- **The exact screen state at PERM-03's assertion.** The test calls `screen_contents()` and `contains(CHIP)` at a moment the cast does not snapshot; the cast is a raw output stream. The committed cast's reconstructed final frame shows `unknown · plan`, and an earlier frame carries `always-approve`. Reconstructing the exact assertion frame would require replaying the pty harness with the private binary, which is outside this read-only verification.
- **The full `scripts/test-gate.sh` run at HEAD.** It would run the whole workspace suite (forbidden by this refresh's scope and ~20–30 min), so the `results=310 / binaries=221 / doctests=89` figure is the checked-in value refreshed by the script on 2026-11-26, not re-derived here. The static count assertion passes; the execution is deferred to plan 06-05 Task 2.
- **The actual live session's saved files.** They live in the build host's HOME and were not committed; the key-leak canary proves the product's write path with a fake key in an isolated HOME, and the committed evidence tree is clean. The real key is not present in any committed file.
- **The pty casts' input keys.** Asciinema records output, not the injected input; the outcomes and chip selections are proven by the pty tests' assertions and tool results, not by reading the cast's absent input records.

## Deferred Items

Items intentionally addressed in a later milestone phase; they do not affect the verdict.

| # | Item | Addressed In | Evidence |
|---|---|---|---|
| 1 | A full `scripts/test-gate.sh` run at HEAD exits 0 with the refreshed expected counts | Phase 6, plan 06-05 Task 2 (pre-freeze checklist) | `ROADMAP.md` Phase 6 Success Criterion 4: the pre-freeze checklist runs the completeness-asserted clean suite; the refresh brief defers the authoritative full-tree gate to 06-05 Task 2. |

## Weaknesses (Top Three)

1. **PERM-03's chip evidence is weaker than the summary's wording.** The log's "chip before/after = 'always-approve'" is the `CHIP` constant, not a measured string; `contains(CHIP)` can match the resumed process's welcome frame; the committed cast's reconstructed final frame is `unknown · plan`, and only an earlier frame carries `always-approve`. The pty test's `transcript_restored=true` does prove the resumed session; the chip-on-the-restored-frame claim is not cleanly visible in the cast. The notes do admit the chip is a config fact.
2. **PERM-04's persisted-state assertion is conditional.** The reminder sentence is non-vacuously asserted from the captured request body, but the `plan_mode.json` half prints and passes when the file is absent. The recorded run has `state: "Active"`, so the evidence is complete; the regression guard is not.
3. **The whole-tree key-leak claim is scoped, not literal.** `--scan .` exits 1 (the scanner's own canary + two `#[cfg(test)]` redaction strings); the item's green claims are the default canary and the two scoped `--scan` runs, with the whole-tree count as a measurement. That is defensible and well documented, but the roadmap's "green over the tree" is not a literal `--scan .` green, and the actual live session's saved-session store was not committed/scanned. The revocation is an attestation by design, correctly not presented as verified.

## Gaps Summary

No open gaps. The prior report's single gap — `scripts/test-gate.expected` stale at `results=308 / binaries=219 / doctests=89` — is closed: the file now records `results=310 / binaries=221 / doctests=89`, `results == binaries + doctests`, refreshed by `scripts/test-gate.sh --refresh-expected` on a clean tree at `e79aef5b` and committed in `be923015` (an ancestor of HEAD). 02-04's declared assertion (`binaries>=220`, `results>=309`, `doctests==89`) passes. All 11 requirement IDs (PROOF-01/02/03, PERM-01…04, SESS-01…04) are proven by committed artifacts; all five roadmap success criteria are met; the 25 artifact hashes recomputed from disk all match; the scoped leak scans are green; and the targeted behavioral tests re-run at HEAD all pass (11 gate tests, 3 headless loop-item tests, 66 permission-view tests, 573 acp-handler tests, 195 headless pager tests). The warnings above are evidence-strength caveats, not failures; the full test-gate execution is deferred to plan 06-05 Task 2.

---

_Verified: 2026-12-11T16:38:16Z_
_Verifier: Claude (gsd-verifier)_
