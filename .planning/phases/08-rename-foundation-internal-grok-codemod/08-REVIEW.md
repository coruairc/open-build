---
phase: 08-rename-foundation-internal-grok-codemod
plan: 01
reviewed: 2026-12-14T17:01:23Z
depth: standard
files_reviewed: 52
files_reviewed_list:
  - Cargo.lock
  - crates/codegen/xai-dirs/src/lib.rs
  - crates/codegen/xai-grok-brand/src/lib.rs
  - crates/codegen/xai-grok-config/src/compat.rs
  - crates/codegen/xai-grok-config/src/compat_tests.rs
  - crates/codegen/xai-grok-config/src/env_overlay.rs
  - crates/codegen/xai-grok-config/src/env_overlay_tests.rs
  - crates/codegen/xai-grok-config/src/paths.rs
  - crates/codegen/xai-grok-env/src/lib.rs
  - crates/codegen/xai-grok-env/src/registry.rs
  - crates/codegen/xai-grok-login/src/auth_method.rs
  - crates/codegen/xai-grok-login/src/auth_provider_tests.rs
  - crates/codegen/xai-grok-login/src/credentials_store.rs
  - crates/codegen/xai-grok-login/src/manager_tests.rs
  - crates/codegen/xai-grok-login/src/side_call_bearer_tests.rs
  - crates/codegen/xai-grok-models/default_models.json
  - crates/codegen/xai-grok-models/src/lib.rs
  - crates/codegen/xai-grok-pager-render/Cargo.toml
  - crates/codegen/xai-grok-pager-render/src/location_path.rs
  - crates/codegen/xai-grok-pager-render/src/location_path_tests.rs
  - crates/codegen/xai-grok-pager-render/src/util.rs
  - crates/codegen/xai-grok-sampler/src/client.rs
  - crates/codegen/xai-grok-sampler/src/stream/responses.rs
  - crates/codegen/xai-grok-sampler/tests/sse_decode.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs
  - crates/codegen/xai-grok-shell/src/agent/auth_method.rs
  - crates/codegen/xai-grok-shell/src/agent/config.rs
  - crates/codegen/xai-grok-shell/src/agent/config_tests.rs
  - crates/codegen/xai-grok-shell/src/agent/mvp_agent/tests.rs
  - crates/codegen/xai-grok-shell/src/cli_models.rs
  - crates/codegen/xai-grok-shell/src/config/watcher.rs
  - crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs
  - crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs
  - crates/codegen/xai-grok-shell/src/session/workflow/registry.rs
  - crates/codegen/xai-grok-shell/src/util/config/mcp.rs
  - crates/codegen/xai-grok-test-support/Cargo.toml
  - crates/codegen/xai-grok-test-support/src/conversation_replay_tests.rs
  - crates/codegen/xai-grok-test-support/src/env.rs
  - crates/codegen/xai-grok-test-support/src/inference_request.rs
  - crates/codegen/xai-grok-test-support/src/inference_request_tests.rs
  - crates/codegen/xai-grok-test-support/src/inference_route.rs
  - crates/codegen/xai-grok-test-support/src/inference_route_tests.rs
  - crates/codegen/xai-grok-test-support/src/mock_server.rs
  - crates/codegen/xai-grok-test-support/src/mock_server_tests.rs
  - crates/codegen/xai-grok-tools/src/types/agents_md_tracker.rs
  - scripts/evals/README.md
  - scripts/evals/harness.py
  - scripts/rename-open-build.sh
findings:
  critical: 1
  warning: 2
  info: 6
  total: 9
  necessity: 1
status: issues_found
verdict: FAIL
---

# Phase 08 Plan 01: Code Review Report

**Reviewed:** 2026-12-14T17:01:23Z
**Base:** `6745753f` (uncommitted working tree)
**Depth:** standard
**Files Reviewed:** 52
**Status:** issues_found
**Verdict:** FAIL — 1 Critical, 2 Warnings, 6 Info

## Summary

Independent pass-4 merge-gate review of the working tree against HEAD `6745753f`. All 52 tracked changed files were read in context, the plan acceptance criteria and `DECISIONS.md` were checked, and the `08-REVIEW-GATE.md` claims (including the red-test inventory) were verified against source and test execution rather than taken on trust. `necessity-review.md` was read: one Info-level necessity finding (`necessity: 1`).

The core 08-01 helpers look correct: brand constants and legacy constants have the locked values; `project_dir_names()` is `[".ob", ".deepseek", ".grok"]`; the five-branch home resolver, env prefix precedence/warn-once, three-tier API-key precedence, overlay/system-dir fallbacks, ACP dual-read helpers, the sampler BOM streaming and refusal-done handling, the sampling-types conversion/validation fixes, and the codemod engine all behave as described. The pass-3 fixes were verified (refusal suffix streaming, watcher/mcp/compat/location-path markers, README:199, self-test 25/25 pass).

The blocking issue is a cross-file consequence of flipping `PROJECT_DIR_NAME` to `.ob`: the sandbox workspace-protected-subpath table still lists only `PROJECT_DIR_NAME` plus a hardcoded `.grok`, so the legacy `.deepseek` project tree — which remains a read-compatibility input for hooks, MCP/config, LSP, rules, sandbox config and trust gates — is no longer carve-out-protected from sandboxed writes. The pinned sandbox test demonstrates the regression (`protected_table_is_pinned` fails). A second concern is that the 08-01 plan's "no manifest/lockfile change" gate is not met (internal `xai-grok-brand` dependency added to two crates) without a recorded deviation, and two newly added lines carry unmarked old literals that `--check` flags and the 08-02 `--write` will rewrite.

### Verification run in this pass

All cargo commands were run under `flock -w 900 /tmp/team-build.lock` with the ambient `DEEPSEEK_API_KEY` set (existence checked only):

| Command | Result |
|---|---|
| `cargo test -p xai-grok-brand -p xai-dirs -p xai-grok-env --lib` | 6 / 12 / 11 passed, 0 failed |
| `cargo test -p xai-grok-config --lib -p xai-grok-models` | 462 / 1 passed, 0 failed |
| `cargo test -p xai-grok-sampling-types --lib` | 323 passed, 0 failed |
| `cargo test -p xai-grok-login --lib` | 410 passed, 1 ignored, 0 failed |
| `cargo test -p xai-grok-pager-render --lib` | 1212 passed, 0 failed |
| `cargo test -p xai-grok-test-support --lib` | 213 passed, 0 failed |
| `cargo test -p xai-grok-sampler --lib` | 258 passed, 2 failed — the two inventoried brand-literal tests (`outbound_identity_carries_the_brand_prefix`, `deepseek_requests_carry_only_auth_content_type_and_user_agent`) |
| `cargo test -p xai-grok-sampler --test sse_decode` | 15 passed, 0 failed |
| `cargo test -p xai-grok-sandbox --lib` | **388 passed, 1 failed** — `command::protected::tests::protected_table_is_pinned` (see CR-01) |
| `cargo test -p xai-grok-shell --lib` filtered suites (`agent::config::tests`, `watcher::tests`, `auth_method::tests`, `cli_models`, `cached_token_fallthrough`, `slug_`, `messages_compaction_forwards_tool_choice`, `project_config_path_prefers_ob`) | all passed (321 / 26 / 23 / 12 / 3 / 18 / 1 / 1) |
| `cargo fmt --all --check` | exit 0 |
| `scripts/check-egress.sh --strict` | exit 0, HARD egress gate OK |
| `sh scripts/rename-open-build.sh --self-test` | 25/25, `SELF-TEST OK`, exit 0 |
| `sh scripts/rename-open-build.sh --check` | exit 1, 7481 output lines (rename debt expected); see WR-02 for the newly added flagged sites |
| `python3 -B -c "ast.parse(harness.py)"` | OK |

The full workspace gate / `scripts/test-gate.sh` was not run, per the review brief. `shellcheck` is not installed on this host (noted by the prior pass; script is `sh -n`/self-test clean).

## Narrative Findings (AI reviewer)

All findings below are the AI reviewer's direct code-review findings. No structural (fallow) findings were provided for this pass.

## Critical Issues

### CR-01: Sandbox workspace-protected subpaths lost `.deepseek` after `PROJECT_DIR_NAME` flipped to `.ob` — sandboxed commands can now modify a legacy config tree that is still read

**File:** `crates/codegen/xai-grok-sandbox/src/command/protected.rs:164-171` (root cause: `crates/codegen/xai-grok-brand/src/lib.rs:28`; pinning test: `crates/codegen/xai-grok-sandbox/src/command/protected_tests.rs:54-208`)
**Issue:** `WORKSPACE_PROTECTED_SUBPATHS` is `[PROJECT_DIR_NAME, ".grok", ".cursor", ".claude", ".vscode", ".idea"]`. It used to protect `.deepseek` through `PROJECT_DIR_NAME` and kept `.grok` explicitly as a legacy compat tree. After 08-01 sets `PROJECT_DIR_NAME = ".ob"`, the floor protects `.ob`, `.grok`, etc., but **`.deepseek` is no longer protected at all**, even though 08-01 deliberately keeps `.deepseek` as a readable project configuration directory in precedence order `.ob > .deepseek > .grok`. Concrete readers of the unprotected `.deepseek` tree:
- hooks discovery: `crates/codegen/xai-grok-hooks/src/discovery.rs:398-401` reads `.deepseek/hooks` via `LEGACY_PROJECT_DIR_NAMES`;
- workspace config discovery: `crates/codegen/xai-grok-workspace/src/discovery.rs:140-147` reads `.deepseek/config.toml`;
- sandbox layer: `crates/codegen/xai-grok-sandbox/src/profiles.rs:195-202` reads `.deepseek/sandbox.toml`; `crates/codegen/xai-grok-workspace/src/sandbox_mode.rs:122-135` reads `.deepseek/workspaced.toml`;
- LSP/MCP/rules/skills/agents/permission/trust readers all probe `project_dir_names()` (`xai-grok-tools/src/implementations/lsp/config.rs:11-17`, `xai-grok-tools/src/implementations/skills/discovery.rs:837`, `xai-grok-config/src/compat.rs:405-439`, `xai-grok-workspace/src/folder_trust.rs:489-535`, `xai-grok-permission-rules/src/project_config.rs:85`, etc.).

The floor comment describes these entries as "`Subpaths of the workspace root that stay read-only even though the root is writable: the editors' and agents' own config trees`". With `.deepseek` dropped, a sandboxed shell command inside a writable workspace can write `.deepseek/hooks/*`, `.deepseek/config.toml`, `.deepseek/lsp.json` or `.deepseek/sandbox.toml`; a later session reads those as configuration (hooks run in the agent process, config can add MCP servers/profiles/rules, etc.), which is the exact sandbox-escape/config-tampering class the floor exists to block. Legacy `.grok` is protected for the same reason.

Evidence: running the crate's pinned security test fails on this tree:
`cargo test -p xai-grok-sandbox --lib protected_table_is_pinned` → `FAILED`; the actual `floor()` output contains `/opt/ws-fixture/ws/.ob` and is missing `/opt/ws-fixture/ws/.deepseek` (expected has `.deepseek`, no `.ob`). Note that 08-02 `--write` would rewrite the expected literal at `protected_tests.rs:62` from `.deepseek` to `.ob`, making this test pass while leaving `.deepseek` unprotected — the regression must be fixed before the codemod runs and the test expectation must be marked/preserved.

**Fix:** Protect every read-compatible project directory in `WORKSPACE_PROTECTED_SUBPATHS` (and keep the list derived from the brand rather than duplicating one name). For example:

```rust
// crates/codegen/xai-grok-sandbox/src/command/protected.rs
pub const WORKSPACE_PROTECTED_SUBPATHS: &[&str] = &[
    xai_grok_brand::PROJECT_DIR_NAME,
    ".deepseek", // egress-allow: legacy-branding read-only project config tree
    ".grok",
    ".cursor",
    ".claude",
    ".vscode",
    ".idea",
];
```

Then update `protected_tests.rs` expected list to contain both `/opt/ws-fixture/ws/.deepseek` (with a same-line `// egress-allow: legacy-branding ...` marker so 08-02 keeps it) and `/opt/ws-fixture/ws/.ob`, and consider adding `.deepseek/config.toml` to the `protected_subpaths_are_carved_out_of_the_workspace_root` write-denial assertions in `crates/codegen/xai-grok-sandbox/src/command/policy_tests.rs:582-628`. Review any other static list built from a single brand constant for the same legacy loss.

## Warnings

### WR-01: Plan's no-dependency-change verification gate and threat `T-8-SC` are violated without a recorded deviation

**File:** `crates/codegen/xai-grok-pager-render/Cargo.toml:69`, `crates/codegen/xai-grok-test-support/Cargo.toml:36`, `Cargo.lock` (two `xai-grok-brand` dependency lines)
**Issue:** `08-01-PLAN.md` verification requires `git diff --name-only | grep -E 'Cargo.toml|Cargo.lock'` to be empty and `<fails_when>` says any manifest or lockfile path appears; the plan's threat register (`T-8-SC`) records "No package installs: no `Cargo.toml` or `Cargo.lock` change in this plan". The working tree changes two manifests and `Cargo.lock` (adding the internal workspace crate `xai-grok-brand` to `xai-grok-pager-render` and `xai-grok-test-support`; no external packages or network fetch). The changes are technically benign and needed by the reviewed `util.rs` / `inference_request.rs` fixes, but neither the plan gate nor the summary/REVIEW-GATE records a deviation/approval for a dependency-manifest change, which team rules treat as edit-ask. Leaving a claimed verification gate failed can mislead later gates.
**Fix:** Either obtain/record explicit approval for the two internal-dependency additions as a deviation in the plan/summary/task file (stating why each crate needs `xai-grok-brand` and that no external package was added), or avoid the manifest edit (e.g., re-export the needed brand constants through an existing dependency). Update the plan verification result accordingly.

### WR-02: Newly added lines carry unmarked old-name literals that `--check` flags and the 08-02 `--write` will rewrite; one changes meaning

**File:** `crates/codegen/xai-grok-config/src/compat_tests.rs:505-506`, `crates/codegen/xai-grok-sampler/src/client.rs:3140,3189,3209,3210`
**Issue:** Plan must-have truth 7 requires every intentional old literal added by this plan to carry the same-line `egress-allow: legacy-branding <reason>` marker, and `08-REVIEW-GATE.md`'s pass-3 verification claims "none of the edited literals flagged" by `--check`. Running `sh scripts/rename-open-build.sh --check` in this tree reports:
- `compat_tests.rs:506` — the new doc comment `/// legacy entry cannot silently inherit the \`.deepseek\` path from the catch-all.` has no marker; the 08-02 `--write` `s/\.deepseek(?![A-Za-z0-9_.-])/.ob/g` will rewrite it to `.ob`, reversing its meaning (the catch-all mapping in `compat.rs` is `.deepseek/rules`).
- `client.rs:3140`, `3189`, `3209`, `3210` — the new Messages header tests use unmarked `x-deepseek-build-session-id` / `x-deepseek-build-client-identifier` literals, reported by `--check`; rewriting them to `x-open-build-*` is harmless for the stripping assertions, but it is still an edited literal flagged by `--check` and contradicts the marker rule/verification claim.
**Fix:** Add an `egress-allow: legacy-branding ...` marker to the `compat_tests.rs` comment (or reword it without the `.deepseek` trigger), and either derive the sampler test header names from `xai_grok_brand::HEADER_PREFIX` or add markers if the old spelling is deliberately being exercised. Re-run `--check` and confirm no changed-file line remains flagged.

## Info

### IN-01: Red-test inventory is still incomplete (outside the CR-01 pinned test)

**File:** `crates/codegen/xai-grok-shell/tests/subagent_sweep_support/mod.rs:82`, `crates/codegen/xai-grok-shell/src/session/acp_session_tests/turn/auth_retry_budget_tests.rs:574`, `crates/codegen/xai-grok-shell/tests/test_image_strip_recovery.rs:69`
**Issue:** `08-REVIEW-GATE.md`'s red-test inventory was updated by pass 3 but still omits brand-derived header-name mismatches beyond the listed pty-harness/test-support items: `subagent_sweep_support::is_foreground` filters on literal `x-deepseek-build-turn-idx` while the client now sends `x-open-build-turn-idx` (via `xai_grok_brand::HEADER_PREFIX`); `auth_retry_budget_tests.rs:574` and `test_image_strip_recovery.rs:69` likewise match `x-deepseek-build-*` literal header names that no longer match the brand-derived request headers. The summary also notes that broader `.deepseek`-fixture suites (shell/tools/workspace/agent) were not run. These are plan-deliberate rename debt that the 08-02 codemod (or later waves) will fix by rewriting the literals, not code defects, but the inventory should record them so post-merge red tests are not mistaken for new failures. Also note `protected_table_is_pinned` (CR-01) is a real failure, not mere rename debt.

### IN-02: `project_config_path` writes in place to legacy `.deepseek`/`.grok` config, contradicting the plan's "`.ob` is the only write target" wording

**File:** `crates/codegen/xai-grok-shell/src/util/config/mcp.rs:900-914`
**Issue:** `project_config_path` now probes `project_dir_names()` (`.ob`, `.deepseek`, `.grok`) and returns an existing legacy `config.toml` for `mcp add/remove --scope project`, so a legacy file remains a write target. This is a reasonable anti-shadowing compatibility choice and is pinned by the test, and the summary records a pre-existing `.grok` exception — but the summary paragraph still says "`.deepseek/config.toml` is not consulted there", which is stale after this diff, and the plan truth "`.ob` is the only write target" / Task 2 acceptance "no write path joins a legacy name" are now inaccurate. Update the plan acceptance/summary wording to document the deliberate legacy write-in-place exception (or restrict writes to `.ob` if that is truly required).

### IN-03: `scripts/evals/README.md:149` still documents the old config-home path

**File:** `scripts/evals/README.md:149`
**Issue:** The pass-3 fix updated line 199 to describe the per-run `home/` directory exported as `OPEN_BUILD_HOME`, but line 149 still says the session stream is under `$DEEPSEEK_BUILD_HOME/sessions/`, while `harness.py` now writes sessions under `home/sessions/` with `OPEN_BUILD_HOME=home` (lines 776-793). The 08-02 codemod will rewrite the env name, but the doc is inconsistent in this tree (and line 149 should refer to the per-run home/OPEN_BUILD_HOME).
**Fix:** Change line 149 to `$OPEN_BUILD_HOME/sessions/` (and consider mentioning the per-run `home/` directory), matching lines 52/454/779-793.

### IN-04: The new env-mutating pager-render test uses the default serial key while other tests in the same binary read env / initialize `grok_home()`

**File:** `crates/codegen/xai-grok-pager-render/src/util.rs:470-491` (also `:452-468`)
**Issue:** `display_grok_home_prefix_labels_the_env_override` mutates process-global `OPEN_BUILD_HOME` / `DEEPSEEK_BUILD_HOME` under `#[serial_test::serial]` and `xai_grok_env::EnvVarGuard` (`ENV_LOCK`). Other tests in the same test binary do not share that lock/key and call `grok_home()`/`user_grok_home()` or read those env vars concurrently (e.g., `util.rs:520-528` `abbreviate_path_uses_home_when_under_resolved_grok_home`, `clipboard/mod.rs:2400-2410` with serial key `grok_copy_file`, `clipboard/mod.rs:2415-2425`). `xai_dirs::grok_home()` caches its result in a process-wide `OnceLock`; if initialized within the override window it permanently caches a temp directory that is deleted when the test's `TempDir` drops. The current suite is green (1212/1212 in this pass), and the currently observed assertions tolerate the interleaving, but it is a latent flake/coverage-skip vector and the `display_grok_home_prefix_for_default_path_uses_home_label` test at 452 can also fail if a developer's `OPEN_BUILD_HOME` happens to equal the default path (resolved as `EnvOverride`). Use a shared serial key/guard (or inject the home/env instead of mutating the process env) for every test that reads these values or resolves `grok_home()`.

### IN-05: Necessity — `home_env_suffix()` has an unreachable fallback branch

**File:** `crates/codegen/xai-dirs/src/lib.rs:55-60`
**Category:** necessity
**Issue:** Impossible-state guard. `ENV_PREFIX = "OPEN_BUILD"` and `HOME_ENV_VAR = "OPEN_BUILD_HOME"` are fixed `&str` constants pinned by `xai-grok-brand`'s `surface_strings_are_consistent`, so `strip_prefix(ENV_PREFIX).and_then(|s| s.strip_prefix('_'))` always yields `"HOME"`; `.unwrap_or("HOME")` cannot be reached in this stack and, if constants ever drifted, would silently read the unrelated `HOME` key instead of failing. (Low severity; removal is a scope/quality decision, not a defect fix.)
**Fix:** Compute the suffix with a const/invariant test (or `expect` with a clear invariant message) and drop the unreachable silent fallback, or document why `"HOME"` is a deliberate fallback.

### IN-06: `env_overlay::warn_non_utf8_overlay_env` re-implements prefix stripping already owned by `xai-grok-env`

**File:** `crates/codegen/xai-grok-config/src/env_overlay.rs:43-59`
**Issue:** The helper strips `ENV_PREFIX` + `_` itself and builds `legacy_env_var(suffix)` to probe non-UTF-8 values; `xai-grok-env` already owns `product_env_suffix` / `resolve_env_value` (the code path `env_string` uses). If the prefix-normalization rules change, the warning can disagree with the value resolution (e.g., for non-prefixed names). It also reads `std::env` twice per overlay knob (once in the warning helper, once in `env_string`). Maintainability/consistency nit; consider exposing the shared suffix/resolve helper for the warning instead of duplicating it.

---

_Reviewed: 2026-12-14T17:01:23Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
