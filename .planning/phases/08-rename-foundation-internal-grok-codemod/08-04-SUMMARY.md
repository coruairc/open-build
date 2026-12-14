---
phase: 08-rename-foundation-internal-grok-codemod
plan: 04
subsystem: rename-foundation
tags: [rename, persisted-session-dual-read, acp-alias, codemod-categories, build-time-env, sandbox-precedence]

requires: [08-01, 08-02, 08-03]
provides:
  - "Persisted session updates are written as `_open-build/session/update` and both spellings replay; live replay forwards `open-build/session/update`"
  - "Shared inbound predicate accepts new/legacy carriers; pager-bin close cache accepts all four close spellings; leader normalizes legacy namespaces for classification only"
  - "Internal GROK_* names retired outside the documented allowlist; build-time OPEN_BUILD_* producers match env!() consumers"
  - "Sandbox env three-case precedence proven: GROK_SANDBOX ignored, legacy branded fallback, new name wins"
  - "Runtime/test codemod categories committed per crate; docs/installers remain for 08-05"
affects: [08-05]

key-files:
  created:
    - .planning/phases/08-rename-foundation-internal-grok-codemod/08-04-SUMMARY.md
  modified:
    - crates/codegen/xai-grok-shell/src/session/storage/mod.rs
    - crates/codegen/xai-grok-shell/src/session/export.rs
    - crates/codegen/xai-grok-shell/src/agent/mvp_agent/replay.rs
    - crates/codegen/xai-grok-shell/src/leader/server.rs
    - crates/codegen/xai-grok-pager/src/acp/mod.rs
    - crates/codegen/xai-grok-pager-bin/src/main.rs
    - crates/codegen/xai-grok-shell/src/agent/config_tests.rs
    - crates/codegen/xai-grok-shell/build.rs
    - crates/codegen/xai-grok-tools/build.rs
    - crates/codegen/xai-grok-workspace/src/status_config.rs
    - crates/codegen/xai-grok-agent/src/prompt/prompt_encrypted.rs

key-decisions:
  - "Dual-read is confined to method strings: payload parsers are unchanged, new writes emit only the open-build namespace, and the legacy acceptance is marker-bearing for one release."
  - "`method_of` returns `Cow<'_, str>` so a legacy namespace prefix can be normalized for classification without mutating the payload; the sole external caller (`roster_merge.rs`) was updated in the same commit."
  - "Legacy names in newly added test fixtures are derived from `xai_grok_brand::{LEGACY_ACP_NAMESPACE, legacy_env_var}` rather than written as literals, so `rename-open-build.sh --check` stays allowlist-clean without weakening the dual-read proof."
  - "The codemod was NOT re-run (`--write`); only its already-dirty output was staged per category. `scripts/__pycache__` is an artifact and was never staged."
  - "Prompt templates were modified by the codemod, so `python3 scripts/encrypt_templates.py` was run and the regenerated `prompt_encrypted.rs` committed with the long-tail runtime crates."

requirements-completed: [RENAME-05, RENAME-06, RENAME-07]

actuals:
  tokens: 186750
  tasks: 3
  commits: 10
commits: 10
plan_head_before: ef4d0ae6281cdaeebe21549b478d83fd88dc44de
plan_head_after: 8489439c8ccc7c34db23c618ee027709ebe13184

metrics:
  duration: ~1h28min
  completed: 2026-12-14
  status: complete
---

# Phase 08 Plan 04: Dual-read persisted sessions and retire the internal GROK_* runtime names Summary

**Persisted and live ACP session updates are dual-read for one release while every new write uses `open-build`; the 08-02 codemod output is staged per crate with the `GROK_*` audit reduced to the documented allowlist.**

## Task commits

All commits on branch `open-build`, base `ef4d0ae6`. Each commit staged by explicit path (never `git add -A` / `git add .` / `git commit -a`); no deletions.

| Commit | Message | Files |
|---|---|---:|
| `92b146f3` | `feat(08-04): dual-read persisted session updates and the ACP close alias` | 13 |
| `770c3bd5` | `fix(08-04): prove sandbox env precedence and prefix build-time env names` | 3 |
| `c84aad1e` | `feat(08-04): rename workspace runtime env table and fixtures` | 52 |
| `0d10c9cf` | `feat(08-04): rename shell runtime env names, ACP carriers and fixtures` | 238 |
| `eec107eb` | `feat(08-04): rename tools build-time inputs and bundled-search consumers` | 37 |
| `c4a06cad` | `feat(08-04): rename pager runtime ACP namespace and UI strings` | 215 |
| `a8a87f93` | `feat(08-04): codemod the remaining runtime crates to open-build names` | 289 |
| `0b0ba89e` | `fix(08-04): derive legacy names from brand constants for the codemod gate` | 4 |
| `e09eb667` | `test(08-04): rename test support, pty harness and ACP test fixtures` | 110 |
| `8489439c` | `chore(08-04): rename shared API types and build config to open-build` | 6 |

Total: 963 files changed, 6,256 insertions, 6,113 deletions. No `Cargo.toml` or `Cargo.lock` was modified in this plan.

## What changed

- **Persisted sessions:** `XAI_SESSION_UPDATE_METHOD` is `_open-build/session/update` in both `storage/mod.rs` and `export.rs`; a marker-bearing `LEGACY_XAI_SESSION_UPDATE_METHOD` is read-only. Every classification site (`into_update`, `from_str`, rewind peeking, prompt extraction, search indexing, helper replay, `acp_agent.rs`) now uses `xai_grok_brand::is_xai_session_update_method`. Stored JSONL fixtures are untouched inputs.
- **Live replay:** `mvp_agent/replay.rs` forwards `xai_grok_brand::acp_method("session/update")`; legacy persisted lines still classify as xAI.
- **Inbound predicates:** the pager's `is_session_update_ext_method` strips one underscore and matches current/legacy namespaces for both suffixes; the pager-bin replay cache accepts `session/close`, `open-build/session/close`, `_open-build/session/close` and both legacy spellings; `leader::server::method_of` normalizes a legacy prefix through brand constants for classification only.
- **Build-time seams:** `OPEN_BUILD_SHELL_RG_*` and `OPEN_BUILD_TOOLS_*` producers/consumers agree; `embedded_search_tools.rs` and `ripgrep.rs` were audited and required no hand edit. The release workflow is now named as the producer of bundle-path inputs.
- **Sandbox:** three-case precedence test proves `GROK_SANDBOX` ignored, legacy branded fallback accepted, and `OPEN_BUILD_SANDBOX` winning.
- **Categories:** workspace → shell → tools → pager → long tail → test support/pty harness → build config, with `cargo check` / targeted filters before and after.

## TDD RED → GREEN evidence (Task 1)

RED commands (each target failed on the planned assertion, then GREEN passed):

| Target | RED result | GREEN result |
|---|---|---|
| `cargo test -p xai-grok-shell --lib session::storage::jsonl::tests::new_session_updates_are_written_with_the_open_build_method -- --exact` | `left: "_deepseek-build/session/update", right: "_open-build/session/update"`; 0 passed / 1 failed | 286 passed / 0 failed (`session::storage`) |
| `cargo test -p xai-grok-pager --lib acp::tests::is_session_update_ext_method_covers_new_and_legacy_carriers -- --exact` | `assertion failed: is_session_update_ext_method("_open-build/session_notification")` | 282 passed / 0 failed (`acp::`) |
| `cargo test -p xai-grok-pager-bin --bin open-build tests::close_aliases_accept_new_and_legacy_spellings -- --exact` | `close spelling open-build/session/close must evict the cached session` | 1 passed / 0 failed (corrected filter: the first filter matched 0 tests) |
| `cargo test -p xai-grok-shell --lib leader::server::tests::method_of_normalizes_the_legacy_namespace -- --exact` | `left: Some("deepseek-build/session_notification"), right: Some("open-build/session_notification")` | 150 passed / 0 failed (`leader::server::tests`) |

Note: the plan's suggested pager-bin filter `close_aliases` matched zero tests; the real target is `tests::close_aliases_accept_new_and_legacy_spellings`. Machine RED-evidence classification (`gsd_run check tdd-red-evidence`) is not applicable to Rust text output; the observed RED/GREEN commands, exits and assertion text above are the durable record.

## Verification

All cargo commands ran under `flock -w 900 /tmp/team-build.lock`; `scripts/disk-guard.sh` reported 809 GB free. Exact results:

| Command | Result |
|---|---|
| `cargo check --workspace --tests` (run twice: after categories and after final fixes) | exit 0 both times |
| `cargo test -p xai-grok-shell --lib session::storage` | 286 passed, 0 failed |
| `cargo test -p xai-grok-shell --lib session::` | **exit 101**: 3538 passed, 1 failed, 4 ignored — see Pre-existing failure below |
| `cargo test -p xai-grok-shell --lib leader::server::tests` | 150 passed, 0 failed |
| `cargo test -p xai-grok-shell --lib agent::config::tests::sandbox_profile_env_is_branded_only_and_legacy_ignored -- --exact` | 1 passed, 0 failed |
| `cargo test -p xai-grok-pager --lib acp::` | 282 passed, 0 failed |
| `cargo test -p xai-grok-pager-bin --bin open-build close_aliases` | 1 passed, 0 failed |
| `cargo test -p xai-grok-pager-bin --test branding_surface --test version_paths` | 4 + 2 passed, 0 failed |
| `cargo test -p xai-grok-workspace --lib status_config` | 45 passed, 0 failed |
| `cargo check -p xai-grok-tools -p xai-grok-workspace --tests` | exit 0 |
| `cargo test -p xai-grok-sampling-types --lib` | 323 passed, 0 failed |
| `cargo test -p xai-grok-sampler --lib stream::chat_completions` | 13 passed, 0 failed |
| `cargo test -p xai-grok-test-support --lib` | 213 passed, 0 failed |
| `cargo test -p xai-grok-agent --lib prompt::template::tests::test_encrypted_templates_not_stale -- --exact` | 1 passed, 0 failed (after regenerating the encrypted blob) |
| `git grep GROK_` audit (crates/prod, excluding npm, `*.md`, historical changelogs) | 73 lines, 0 unallowlisted |
| `git grep DEEPSEEK_BUILD_` audit (content-line allowlist) | 0 unallowlisted |
| `sh scripts/rename-open-build.sh --check` | exit 0, `CHECK OK: no old-name occurrences outside the documented allowlist` (0 unprotected in all six categories) |
| `sh scripts/rename-open-build.sh --self-test` | 25/25, `SELF-TEST OK` |
| `scripts/check-egress.sh --strict` | exit 0, `HARD egress gate: OK` |
| `cargo fmt --all --check` | exit 0 |
| `git diff --name-only -- Cargo.toml Cargo.lock` | empty |

### Pre-existing failure (not introduced by this plan)

`cargo test -p xai-grok-shell --lib session::` failed only at `session::tool_index::tests::fmt_case_insensitive_qualified_snake_snake` (asserted 1 result, got 2). Both the search string (`OPEN_BUILD_COM_SLACK__SLACK_SEND_MESSAGE`) and the fixture (`grok_com_slack__slack_send_message`) already have those values at base `ef4d0ae6`, so the mismatch predates 08-04 and is outside this plan's scope (team rule: auto-fix only issues caused by the current task). It was not masked or skipped.

### NOT RUN

| Check | Reason |
|---|---|
| `scripts/key-leak-check.sh` | exit 1: `binary not found at .../target/release/open-build`; the release binary was not built in this plan. No secret material was read or emitted. |
| `actionlint`, `shellcheck`, `dash` | Not installed on this host (carried forward from 08-02/08-03). No workflow/shell scripts were edited in this plan. |
| Full `cargo test --workspace` | Only `cargo check --workspace --tests` plus the targeted suites above were run in this plan. |

## Deviations from plan

1. **Ten commits instead of the plan's implicit per-task commits.** Each runtime/test category was committed separately with explicit paths, as Task 3 requires.
2. **`roster_merge.rs` added to Task 1.** `method_of` had to return `Cow<'_, str>` to normalize a legacy prefix without mutating the payload, so its one external caller needed `as_deref()`; this was a compile-blocking consequence, not scope expansion.
3. **Two stale assertions fixed in Task 1.** `leader/server_tests.rs` and `leader/roster_merge_tests.rs` still asserted `_deepseek-build/sessions/changed` while the producer emits `_open-build/sessions/changed`; they were updated to the new outbound spelling.
4. **Legacy literals derived from brand helpers.** The coordinator's `--check` preflight found 8 unprotected lines in my first pass (markers on the wrong line, a nested literal, a backticked comment, and `DEEPSEEK_BUILD_SANDBOX`). All were rewritten to use `xai_grok_brand::LEGACY_ACP_NAMESPACE` / `legacy_env_var("SANDBOX")` or reworded; `--check` is now exit 0.
5. **Prompt templates regenerated.** The codemod edited three plaintext templates; `python3 scripts/encrypt_templates.py` was run and `prompt_encrypted.rs` committed with the long-tail runtime category, per AGENTS.md §8.
6. **`xai-grok-shell/build.rs` has no `env!()` consumers** for `OPEN_BUILD_SHELL_RG_*` — this was already true at HEAD for `GROK_SHELL_RG_*`, so the producers are inert but not rename-broken. Recorded rather than inventing a consumer.
7. **Plan verify-command gap.** The Task 2 `DEEPSEEK_BUILD_*` verify expression omitted the inventory's env-scrub-row allowlist; applying the documented allowlist to content lines leaves 0 unallowlisted lines. The GROK verify expression needed the historical-changelog exclusion from inventory §12.1 (11 such lines).
8. **Repository path changed mid-execution.** The project directory was renamed externally from `/home/cein_orourke/Projects/deepseek-build` to `/home/cein_orourke/Projects/open-build`; the same git repo, branch, HEAD and working tree were used from the new path. One transient link failure was caused by the rename during a compile; the rerun succeeded.
9. **`scripts/__pycache__/` remains untracked** (untracked artifact, deliberately never staged).

## Remaining uncommitted (owned by 08-05)

57 paths remain: 38 under `crates/codegen/xai-grok-pager/docs/**` (including the pending rename `27-deepseek-build-clone.md` → `27-open-build-clone.md`, currently `D` + `??`), 5 `scripts/evals/**`, `README.md`, `SECURITY.md`, `TESTING.md`, `docs/{README,configuration,container,development,install}.md`, `scripts/{key-leak-check.sh,line_loop.py,sandbox-run.sh,smoke-test.sh,test-sandbox-run.sh}`, plus the untracked `scripts/__pycache__/`. These were deliberately not staged by this plan.

## Known stubs

None introduced. All new literals are real behavior (dual-read seams); no placeholder, TODO, or empty-data path was added.

## Threat flags

None. No new network endpoint, auth path, file-access pattern or schema change was introduced; the only trust-boundary change is the intentional one-release method-string dual-read already registered as T-8-10…T-8-12 in the plan.

## Self-Check: PASSED

- All 12 listed artifacts/files exist on disk.
- All 10 task commits are ancestors of `HEAD` (`8489439c`).
- `cargo check --workspace --tests` exit 0, `cargo fmt --all --check` exit 0, `rename-open-build.sh --check` exit 0, and all targeted suites passed except the documented pre-existing `fmt_case_insensitive_qualified_snake_snake` failure.
