---
phase: 08-rename-foundation-internal-grok-codemod
reviewed: 2026-12-14T18:14:55Z
depth: standard
files_reviewed: 53
files_reviewed_list:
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
  - crates/codegen/xai-grok-pager-render/src/location_path.rs
  - crates/codegen/xai-grok-pager-render/src/location_path_tests.rs
  - crates/codegen/xai-grok-pager-render/src/util.rs
  - crates/codegen/xai-grok-permission-rules/src/shell_access.rs
  - crates/codegen/xai-grok-sampler/src/client.rs
  - crates/codegen/xai-grok-sampler/src/stream/responses.rs
  - crates/codegen/xai-grok-sampler/tests/sse_decode.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs
  - crates/codegen/xai-grok-sampling-types/src/conversation.rs
  - crates/codegen/xai-grok-sandbox/src/command/policy_tests.rs
  - crates/codegen/xai-grok-sandbox/src/command/protected.rs
  - crates/codegen/xai-grok-sandbox/src/command/protected_tests.rs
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
  critical: 0
  warning: 0
  info: 2
  total: 2
  necessity: 0
status: issues_found
verdict: PASS_WITH_NOTES
---

# Phase 08 Plan 01: Code Review Report (Pass 5)

**Reviewed:** 2026-12-14T18:14:55Z
**Base:** `6745753f` (uncommitted working tree)
**Depth:** standard
**Files Reviewed:** 53
**Status:** issues_found (2 Info notes, 0 Critical, 0 Warning)
**Verdict:** PASS_WITH_NOTES — no critical or blocking findings

## Summary

Independent pass-5 merge-gate review of the 53 product files in the working tree against HEAD
`6745753f` (the planning documents are out of code-review scope). Every file was read in
context and the diff was traced across module boundaries; the pass-4 findings and the
`08-REVIEW-GATE.md` dispositions were re-verified from source and by targeted execution rather
than taken on trust. `necessity-review.md` was read before classification; no necessity findings
were identified (`necessity: 0`).

**Pass-4 findings confirmed resolved:**

- **CR-01 (sandbox `.deepseek` protection) — resolved.** `WORKSPACE_PROTECTED_SUBPATHS`
  (`crates/codegen/xai-grok-sandbox/src/command/protected.rs:164-172`) keeps
  `xai_grok_brand::PROJECT_DIR_NAME` (`.ob`) and adds a marked `".deepseek"` entry beside
  `".grok"`. The pinned table test
  (`crates/codegen/xai-grok-sandbox/src/command/protected_tests.rs:62-64`) expects both
  `.ob` and `.deepseek`, and `policy_tests.rs:595-615` asserts the carve-outs and denies writes
  to `.deepseek/config.toml` and `.deepseek/hooks/pre-commit`. `cargo test -p xai-grok-sandbox
  --lib` → 389 passed, 0 failed (`protected_table_is_pinned` passes).
- **WR-01 (no manifest/lockfile changes) — resolved.** `git diff HEAD --name-only` contains
  no `Cargo.toml` or `Cargo.lock` path (the two prior `xai-grok-brand` additions are gone).
  `xai-grok-pager-render` consumes the constants re-exported by its existing `xai-dirs`
  dependency (`crates/codegen/xai-dirs/src/lib.rs:32-34`); `xai-grok-test-support` builds
  without a new dependency. All 53 scoped files compile and their suites pass.
- **WR-02 (unmarked literals) — resolved.** The `compat_tests.rs` doc comment no longer
  contains the `.deepseek` literal, and the sampler Messages tests derive header names from
  `xai_grok_brand::HEADER_PREFIX` (`crates/codegen/xai-grok-sampler/src/client.rs:3147,3192,3207-3208`).
  A new-line audit of `sh scripts/rename-open-build.sh --check` output against `git diff -U0`
  finds no newly added old-name literal value left unprotected; the only flagged added lines
  are the pre-existing reformatted `deepseek-build-tui` test fixture
  (`xai-grok-shell/src/agent/mvp_agent/tests.rs:1571,1602`), pre-existing `GROK_*` identifiers
  (`GROK_CONFIG_ENV`/`GROK_CONFIG_PATH_ENV`/`GROK_COM_METHOD_ID`), and the allowlisted exact
  `DEEPSEEK_BUILD_*` tokens.
- **`xai-grok-permission-rules` protected-edit gate — verified.** `is_agent_config_dir`
  (`crates/codegen/xai-grok-permission-rules/src/shell_access.rs:542-548`) matches
  `CONFIG_DIR_NAME` (`.open-build`), `LEGACY_CONFIG_DIR_NAME` (`.deepseek-build`) and
  `project_dir_names()` (`.ob`, `.deepseek`, `.grok`). It is used by the config-file,
  session-grant and hook-root predicates, which now cover `.ob`/`.open-build` and legacy
  `.deepseek`/`.deepseek-build`/`.grok`; the negative cases (e.g.
  `.grok/config.toml/backup`, `hooks-disabled`) still return `None`. This also closes a
  pre-existing gap where a `.deepseek/config.toml` component was not protected at HEAD.
  `cargo test -p xai-grok-permission-rules --lib` → 370 passed, 0 failed.
- **Test-support header-constant/accessor approach — verified.** The three
  `pub(crate)` accessors in `crates/codegen/xai-grok-test-support/src/inference_request.rs:12-24`
  return the crate's pre-existing literal constants (unchanged lines from HEAD), while changed
  test fixtures use the accessors instead of adding new literal lines. `cargo test -p
  xai-grok-test-support --lib` → 213 passed, 0 failed. As recorded in the review gate, the
  constants still carry `x-deepseek-build-*` until the 08-02 codemod rewrites them; that is the
  acknowledged rename debt, not a new defect.

The remaining reviewed changes also checked out: brand constants/legacy constants and ACP
helpers have the locked values; the five-branch home precedence, prefix-aware env lookups,
three-tier API-key precedence, overlay/system-dir fallbacks, project-dir read order and
consumers, shell config/watcher/MCP/compaction fixes, sampler BOM/header/refusal handling,
sampling-types reasoning/refusal/empty-response fixes, pager-render labels/paths, eval harness
paths/redaction, and the codemod rewrite/scan engine all behave as described. The two known
failing sampler tests (`outbound_identity_carries_the_brand_prefix`,
`deepseek_requests_carry_only_auth_content_type_and_user_agent`) are the inventoried
brand-literal rename debt; both assertions are rewritten by the 08-02 codemod
(`deepseek-build` → `open-build`, `x-deepseek-build-*` → `x-open-build-*`) and no other sampler
test fails.

### Verification run in this pass

Cargo builds/tests were run under `flock -w 900 /tmp/team-build.lock`; an ambient
`DEEPSEEK_API_KEY` was present (existence checked only, value never read). Shell unit tests were
run directly from the compiled test binary after one lock-held build.

| Command | Result |
|---|---|
| `git diff HEAD --name-only -- Cargo.toml Cargo.lock '*Cargo.toml' '*Cargo.lock'` | empty (no manifest/lock change) |
| `cargo fmt --all --check` | exit 0 |
| `git diff HEAD --check` | no output (whitespace clean) |
| `sh -n scripts/rename-open-build.sh` | exit 0 |
| `sh scripts/rename-open-build.sh --self-test` | 25/25, `SELF-TEST OK`, exit 0 |
| `sh scripts/rename-open-build.sh --check` | exit 1, 7475 output lines (baseline rename debt); added-line audit shows no new old-value literal at WR-02 sites |
| `scripts/check-egress.sh --strict` | exit 0, HARD OK |
| `python3 -I -B -c "import ast; ast.parse(open('scripts/evals/harness.py').read())"` | OK |
| `cargo test -p xai-grok-brand -p xai-dirs -p xai-grok-env --lib --no-fail-fast` | 6 / 12 / 11 passed, 0 failed |
| `cargo test -p xai-grok-models --lib --no-fail-fast` | 1 passed, 0 failed |
| `cargo test -p xai-grok-login --lib --no-fail-fast` | 410 passed, 1 ignored, 0 failed |
| `cargo test -p xai-grok-config --lib --no-fail-fast` | 462 passed, 0 failed |
| `cargo test -p xai-grok-permission-rules --lib --no-fail-fast` | 370 passed, 0 failed |
| `cargo test -p xai-grok-sandbox --lib --no-fail-fast` | 389 passed, 0 failed |
| `cargo test -p xai-grok-sampling-types --lib --no-fail-fast` | 323 passed, 0 failed |
| `cargo test -p xai-grok-pager-render --lib --no-fail-fast` | 1212 passed, 0 failed |
| `cargo test -p xai-grok-test-support --lib --no-fail-fast` | 213 passed, 0 failed |
| `cargo test -p xai-grok-sampler --lib --no-fail-fast` | 258 passed, 2 failed — the two inventoried brand-literal tests |
| `cargo test -p xai-grok-sampler --test sse_decode --no-fail-fast` | 15 passed, 0 failed |
| `cargo test -p xai-grok-tools --lib agents_md --no-run` | build OK; `types::agents_md_tracker::tests::compat_default_matches_legacy_constants` passed |
| Shell targeted tests (compiled lib test binary) | `plan_skills_watch_targets` (6), `config::watcher::tests` (26), `agent::auth_method::tests` (23), `cli_models::tests` (12), `cached_token_fallthrough` (3), plus the new/changed tests `slug_propagation_rederives_messages_defaults_after_backend_inheritance`, `slug_inherited_messages_backend_keeps_explicit_supports_reasoning_effort_false`, `project_config_path_prefers_ob_and_keeps_existing_legacy_files`, `messages_compaction_forwards_tool_choice`, `project_grok_refresh_dirs_matches_vendor_layout`, `resolve_credentials_empty_env_key_falls_through_to_global_key`, `enterprise_byok_config_does_not_require_login` — all passed |
| Full workspace `cargo test --workspace`, `scripts/test-gate.sh` | NOT RUN — excluded by the review brief |
| `shellcheck --shell=sh scripts/rename-open-build.sh` | NOT RUN — `shellcheck` unavailable on this host (prior passes) |
| `branding_surface` / `version_paths` binary tests | NOT RUN — binary rename is 08-02's slice; known dependency recorded in the summary |

## Narrative Findings (AI reviewer)

All findings below are the AI reviewer's direct code-review findings. No structural (fallow)
findings were provided for this pass. No Critical or Warning findings were found.

## Info

### IN-01: Legacy `DEEPSEEK_BUILD_API_KEY` rows were added without the plan's marker convention; the summary undercounts the list change

**File:** `crates/codegen/xai-grok-env/src/registry.rs:26` (also `crates/codegen/xai-grok-login/src/auth_provider_tests.rs:756`, `crates/codegen/xai-grok-models/src/lib.rs:97`; JSON rows `crates/codegen/xai-grok-models/default_models.json:16,62,108` cannot carry comments)
**Issue:** Plan must-have truth 7 asks every intentional old literal added by this plan to carry a
same-line `egress-allow: legacy-branding <reason>` marker. The credential list change added the
four `OPEN_BUILD_*` names plus the vendor `DEEPSEEK_API_KEY` and the legacy
`DEEPSEEK_BUILD_API_KEY`; the legacy row at `registry.rs:26` lacks the marker used on the other
legacy rows, and the summary/plan describe four added entries rather than six. There is no
functional impact: `registry.rs` is excluded from the codemod, `scripts/rename-open-build.sh`
allows the exact `DEEPSEEK_BUILD_API_KEY` token without a marker (`PROTECT_TOKEN_RE`),
`--check` does not flag these rows, `scripts/check-egress.sh --strict` exits 0, and
`auth_provider_tests` pins the exact 14-entry list.
**Fix:** Add `// egress-allow: legacy-branding credential-redaction-list` to the legacy row
(and the analogous unmarked test literal), and update the summary/plan wording to list all six
added entries (or state why the exact API-key token is covered by the token allowlist instead).

### IN-02: New env-mutating overlay test uses a module-local lock instead of the crate's shared test-env serialization

**File:** `crates/codegen/xai-grok-config/src/env_overlay_tests.rs:227-313` (test at `:272`)
**Issue:** `TestEnv` holds a module-local `static Mutex<()>` while it mutates `OPEN_BUILD_CONFIG`,
`OPEN_BUILD_CONFIG_PATH` and the legacy fallbacks. Other env-mutating tests in the same
`xai-grok-config` lib test binary are not serialized against that lock (for example
`config_layers.rs:367`, `macos_managed.rs:146`, `validation.rs:320`), and
`ConfigLayers::load()` (`config_layers.rs:62`) reads `load_env_overlay()`. Parallel scheduling
could let another config test observe the overlay env while this test holds it — a latent flake
vector, not a production defect. The suite is green today (462 passed).
**Fix:** Serialize all env-mutating tests in the crate behind one shared lock (e.g.
`serial_test::serial` on the env-mutating tests or a shared crate-level guard), or test a pure
`resolve_env_overlay_detailed`-style helper with injected inputs instead of mutating process env.

---

_Reviewed: 2026-12-14T18:14:55Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
