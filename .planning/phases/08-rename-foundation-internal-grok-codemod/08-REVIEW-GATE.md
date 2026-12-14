# Phase 08 review gate — pass 2 dispositions

Date: 2026-12-14
Base: HEAD `d488c519` (branch `open-build`), 08-01 + the first review-fix pass uncommitted.
Scope: the second `/code-review` run on the 08-01 working tree (16 findings: 7 important, 9 nits), plus the read-only audits run in parallel.

The review is the merge gate (team rules): no commit until it returns PASS or PASS_WITH_NOTES. This file records how every finding was resolved so the re-review and the commit can be judged against it.

## Important findings

| # | Finding | Disposition | Evidence |
|---|---------|-------------|----------|
| 1 | `messages.rs`: a dropped Reasoning item skips `flush_tool_results`, so tool results could attach later | **False positive** — a dropped item emits nothing; the next Assistant/User/System/BackendToolCall arm flushes pending tool results before emitting anything, so grouping is order-preserving. Added regression test `dropped_reasoning_does_not_change_message_grouping` comparing the converted messages with and without the dropped item. | `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs:270-292`; test passes |
| 2 | Sampler UA test asserts `deepseek-build/<version>` while `deepseek_user_agent()` uses `xai_grok_brand::NAME` = `open-build` | **Deferred to 08-02 codemod** — one of the two known red sampler tests recorded by the pause checkpoint; the codemod rewrites the literal. Do not mask by editing only the assertion. | `xai-grok-sampler/src/client.rs:3118`; test run: 258 passed, this one failed deterministically |
| 3 | Blank/whitespace API-key env values are treated as present, masking legacy/vendor/saved keys | **Fixed** — `non_blank` filter in `read_env_var` (including a blank runtime override) and `read_xai_api_key_env` reads all three tiers through it. Test `blank_api_key_env_values_do_not_mask_fallbacks` covers empty/whitespace at every tier and a blank runtime override. | `xai-grok-login/src/auth_method.rs`; test passes |
| 4 | `default_models.json` `env_key` lists put the vendor `DEEPSEEK_API_KEY` before the legacy branded key, contradicting the documented precedence | **Fixed** — all three entries reordered to `OPEN_BUILD_API_KEY`, `DEEPSEEK_BUILD_API_KEY`, `DEEPSEEK_API_KEY`. Test `catalog_env_keys_prefer_the_documented_credential_order` pins the order. | `xai-grok-models/default_models.json`; `xai-grok-models/src/lib.rs`; test passes |
| 5 | Eval-harness redaction list omits first-party credential names and legacy spellings | **Fixed** — list now mirrors `FIRST_PARTY_CREDENTIAL_ENV_VARS` (14 names), legacy rows carry `egress-allow: legacy-branding credential-redaction-list`. | `scripts/evals/harness.py`; `python3 -m py_compile` OK |
| 6 | `empty_reason` does not treat `BackendToolCall` as output, so a backend-tool-only turn is resampled and the result discarded | **Fixed** — early `None` when `backend_tool_items()` is non-empty, mirroring the opaque-item guard. Test `empty_reason_treats_backend_tool_call_as_output`. | `xai-grok-sampling-types/src/conversation.rs`; test passes |
| 7 (follow-up) | Hardcoded `x-deepseek-build-*` identity headers remain while `HEADER_PREFIX` is `x-open-build` (`client.rs`, `doom_loop.rs`, `managed_mcp.rs`, `mcp_descriptors.rs`, `consent.rs`, tests) | **Deferred to 08-02 codemod** — same rename debt as #2; the codemod rewrites the literals. | `xai-grok-sampler/src/client.rs` and the listed modules |

## Nits

| # | Finding | Disposition | Evidence |
|---|---------|-------------|----------|
| 8 | `strip_utf8_bom`: a chunk error while buffering a partial BOM drops the buffered bytes | **False positive** — the buffer only ever holds a partial UTF-8 BOM, which must not be forwarded; dropping it on error is correct. | `xai-grok-sampler/src/client.rs:468` |
| 9 | `display_grok_home_prefix_for` labels a caller-supplied legacy home as `$OPEN_BUILD_HOME` | **Fixed** — the syntactic fallback now recognizes the legacy default directory too. Test `display_grok_home_prefix_for_legacy_default_path_uses_legacy_label`. | `xai-grok-pager-render/src/util.rs`; test passes |
| 10 | `display_grok_home_prefix_for` derives the source from global resolution | **Dispositioned** — a path alone cannot distinguish an env override from a default; #9 fixes the visible mislabel, and the resolved-home branch still uses the true source. | same file |
| 11 | `rules_dirs` maps every unknown legacy name to `.deepseek/rules` | **Fixed** — explicit `.deepseek` arm plus `rules_dirs_maps_every_project_dir_name_to_its_own_rules_dir`, which fails if a new project dir gains no mapping. | `xai-grok-config/src/compat.rs`, `compat_tests.rs`; test passes |
| 12 | `credentials_store` module doc states the old key precedence and old home name | **Fixed** — doc now states `OPEN_BUILD_API_KEY` > legacy branded > vendor > saved file, `<open-build home>`. | `xai-grok-login/src/credentials_store.rs` |
| 13 | Responses `response.refusal.done` is ignored when a partial refusal delta already streamed | **Fixed** — the final refusal replaces accumulated deltas when it is non-empty and at least as long; `text_acc` is replaced only when it consists solely of the refusal. Test `refusal_done_replaces_a_partial_delta_stream`. | `xai-grok-sampler/src/stream/responses.rs`; test passes |
| 14 | Codemod rewrite pipeline can invoke perl with no file arguments when the candidate list is empty | **Fixed** — the NUL-separated candidate list is buffered with `mktemp` and perl runs only when the list is non-empty (portable; no `xargs -r`). | `scripts/rename-open-build.sh`; `sh -n` OK |
| 15 | `env_overlay` silently drops non-UTF-8 overlay env values (the old code warned) | **Fixed** — `warn_non_utf8_overlay_env` warns for the winning primary/legacy value; whitespace-only stays present-but-blank by the recorded 08-01 decision. | `xai-grok-config/src/env_overlay.rs` |
| 16 | `resolve_env_value` treats whitespace-only as present | **Dispositioned** — deliberate 08-01 decision: whitespace-only is present-but-blank and `env_string` returns `None` rather than falling back (08-01-SUMMARY key-decisions). | `xai-grok-brand/src/lib.rs`; `08-01-SUMMARY.md` |

## Review pass 3 (independent Opus reviewer; `/code-review` skill hit 429 twice)

Verdict: **FAIL** — 2 important, 5 nits. All were verified against the source and fixed:

| # | Severity | Finding | Disposition |
|---|---|---|---|
| P3-1 | important | `.deepseek` fixtures in `watcher.rs` test loops (1060/1184/1218) and the doc comment at 351 lacked the `egress-allow: legacy-branding` marker; 08-02 `--write` would rewrite them to `.ob` and break three shell tests | Fixed — markers on the three loop lines; the doc comment now points at `project_dir_names()` |
| P3-2 | important | `ResponseRefusalDone` replaced the accumulated text without streaming the missing suffix, so the live stream stayed shorter than the final refusal | Fixed — the handler emits the suffix as a Text `ChannelToken` (first-token + chunk counters updated) when the final refusal extends the streamed prefix; both refusal tests assert the full streamed text |
| P3-3 | nit | `.deepseek` fixture and comments in `mcp.rs` (973, 902, 984) unmarked | Fixed — marker on the fixture; comments reworded without the literal |
| P3-4 | nit | `compat.rs:429` `.deepseek` condition lacked the marker on its own line | Fixed — marker added to the condition line |
| P3-5 | nit | `location_path_tests.rs` legacy `$DEEPSEEK_BUILD_HOME` assertions unmarked; the `$DEEPSEEK_BUILD_HOME_BACKUP` lookalike is not in the marker-line token allowlist | Fixed — markers on the `$DEEPSEEK_BUILD_HOME` lines; the lookalike builds from `LEGACY_HOME_ENV_VAR` |
| P3-6 | nit | Red-test inventory omitted `xai-grok-http`, shell `test_non_chat_backends`, pty-harness headers | Fixed — added to the inventory table above |
| P3-7 | nit | `scripts/evals/README.md:199` described the old config path | Fixed — now describes the per-run `home/config.toml` with `OPEN_BUILD_HOME` |

A fourth review pass is required after these fixes (the pass-3 verdict was FAIL).

## Red-test inventory (post-fix)

The handoff's "3 pre-existing failures" list was incomplete. The read-only inventory found these brand-derived failures:

| Test | File | Owner |
|------|------|-------|
| `outbound_identity_carries_the_brand_prefix` | `xai-grok-sampler/src/client.rs` | 08-02 codemod mechanics (file not in 08-02 `files_modified`) |
| `deepseek_requests_carry_only_auth_content_type_and_user_agent` | `xai-grok-sampler/src/client.rs` | same |
| `draining_foreground_command_survives_a_kill` | `xai-grok-tools/src/computer/local/terminal.rs` | none — host/env failure (zsh path; KNOWN-ISSUES); deterministic in 3/3 runs |
| `client_user_agent_has_expected_shape`, `client_type_constants_are_brand_derived` | `xai-grok-pager/src/client_identity.rs` | **planning gap** — no 08-02..08-05 wave lists it |
| `cli_command_name_is_deepseek_build`, `cli_help_output_header` | `xai-grok-pager/src/app/mod.rs` | **planning gap** — no wave lists it |
| `binary_artifact_is_brand_named` | `xai-grok-pager-bin/tests/branding_surface.rs` | 08-02 |
| `version_flag_reports_the_stamp_or_the_manifest` | `xai-grok-pager-bin/tests/version_paths.rs` | 08-02 |
| `version_output_writer_preserves_channel_aware_contract` | `xai-grok-pager-bin/src/main.rs` | 08-04 |
| `client_mode_header_carries_the_brand_prefix` (hardcoded `CLIENT_MODE_HEADER`) | `xai-grok-http/src/lib.rs:785` | 08-02 codemod (file not in a wave's `files_modified`) |
| shell integration `test_non_chat_backends` (`REQ_ID_HEADER = "x-deepseek-build-req-id"`; requires `--features test-support`) | `xai-grok-shell/tests/test_non_chat_backends.rs:19` | 08-02 codemod |
| pty-harness direct-request headers (`x-deepseek-build-req-id`/`turn-idx` vs brand-derived `x-open-build-*` reads) | `xai-grok-pager-pty-harness/src/content.rs:357` | 08-02 codemod |
| `subagent_sweep_support::is_foreground` filters on literal `x-deepseek-build-turn-idx` | `xai-grok-shell/tests/subagent_sweep_support/mod.rs:82` | 08-02 codemod |
| auth retry budget tests match literal `x-deepseek-build-*` headers | `xai-grok-shell/src/session/acp_session_tests/turn/auth_retry_budget_tests.rs:574` | 08-02 codemod |
| image strip recovery test matches literal `x-deepseek-build-*` headers | `xai-grok-shell/tests/test_image_strip_recovery.rs:69` | 08-02 codemod |

These last three were added by the pass-3 review; the three shell header tests in the rows above were added by the pass-4 review (IN-01). The test-support header/env tests and the `xai-grok-http` lib test are not in the earlier 11-test list, so the "3 pre-existing failures" count was understated again. The pass-4 `protected_table_is_pinned` failure was a real regression (CR-01), fixed below, not rename debt.

The two planning-gap modules (`client_identity.rs`, `app/mod.rs`) must be added to a wave's `files_modified` before Phase 8 closes; the two sampler tests resolve when the 08-02 codemod writes `client.rs` (the file itself remains uncommitted until its owning wave).

## Read-only audits (same session)

- **Egress / secrets:** `scripts/disk-guard.sh` 810-811 GB free; `scripts/check-egress.sh --strict` exit 0 (HARD OK, SOFT zero); `scripts/key-leak-check.sh` PASS. No new outbound hosts in the diff (only `api.deepseek.com`, loopback, and a test fixture); no restored telemetry/upload paths; no secret material.
- **Commit plan:** 9 logical commits, stage-by-name; no manifest or lockfile changes (the pass-4 WR-01 fix reverted them); no unrelated paths or generated artifacts.
- **08-02 preflight:** `H1` the tree is dirty, so `rename-open-build.sh --write` refuses without `--allow-dirty` and the plan's "clean tree" precondition is unmet; `H2` 08-01 is uncommitted, so 08-02 cannot start until this gate passes and the fixes are committed. `M1` `test-support/src/env.rs` is already migrated; `M3` `scripts/test-gate.sh` legacy rows need their markers during 08-02's hand edit; `M4` the binary rename is still pending.
- **Coverage gaps found and closed:** `isolate_grok_env` scrub list (`scrub_list_covers_credentials_and_both_prefixes`), `default_models.json` `env_key` order. Remaining gaps recorded: eval-harness path changes have no Python test; the messages converter has no empty-thinking-text case; `rename-open-build.sh --self-test` is not run in CI.

## Verification run in this pass

| Command | Result |
|---|---|
| `cargo check -p xai-grok-login -p xai-grok-models -p xai-grok-sampling-types -p xai-grok-config -p xai-grok-pager-render -p xai-grok-sampler --tests` (under `flock`) | exit 0, pre-existing warnings only |
| `cargo test -p xai-grok-login` | exit 0 (411 lib tests incl. new blank-key test) |
| `cargo test -p xai-grok-models` | exit 0 (new catalog order test) |
| `cargo test -p xai-grok-config --lib` | 462 passed, 0 failed (461 before; +mapping test) |
| `cargo test -p xai-grok-pager-render` | exit 0 (new legacy-label test) |
| `cargo test -p xai-grok-test-support` | exit 0 (new scrub-list test) |
| `cargo test -p xai-grok-sampling-types --lib` | 323 passed, 0 failed (321 before; +2 tests) |
| `cargo test -p xai-grok-sampler --lib` | 258 passed, 2 failed — the two known brand-literal tests (#2), expected until 08-02 |
| `cargo test -p xai-grok-sampler --lib` (after the pass-3 refusal-suffix fix) | 258 passed, 2 known failures; all refusal tests pass (`completed_refusal_streams_text_and_reports_refusal_stop`, `refusal_done_replaces_a_partial_delta_stream`, `refusal_done_without_deltas_reaches_assistant_text`) |
| `cargo test -p xai-grok-config --lib` (after pass 3) | 462 passed, 0 failed |
| `cargo test -p xai-grok-pager-render shorten_location_path` | 11 passed, 0 failed |
| `cargo test -p xai-grok-shell plan_skills_watch_targets` | 6 passed, 0 failed |
| `cargo test -p xai-grok-shell project_config_path_prefers_ob` | 1 passed, 0 failed |
| `scripts/rename-open-build.sh --check` | exit 1, 7469 old-name lines (was 7483 before pass-3 markers; none of the edited literals flagged) |
| `cargo test -p xai-grok-shell env_key` / `default_model` / `catalog` | NOT RUN — the filters matched no tests (0 passed, 17 filtered out); the catalog order is covered by the `xai-grok-models` test above |
| focused reruns of all 8 new tests | all pass |
| `cargo fmt --all --check` | clean |
| `scripts/check-egress.sh --strict` | exit 0, HARD OK, SOFT zero |
| `scripts/key-leak-check.sh` | PASS |
| `python3 -m py_compile scripts/evals/harness.py` | OK |
| `sh -n scripts/rename-open-build.sh` | OK |
| `shellcheck --shell=sh scripts/rename-open-build.sh` | NOT RUN — `shellcheck` is not installed on this host |

## Review pass 4 (independent Opus `gsd-code-reviewer`, standard depth)

Report: `08-REVIEW.md`. Verdict: **FAIL** — 1 critical, 2 warning, 6 info (1 necessity). All actionable findings were verified against the source and fixed; the tree was retested and will be re-reviewed (pass 5).

| # | Severity | Finding | Disposition |
|---|---|---|---|
| CR-01 | critical | `xai-grok-sandbox/src/command/protected.rs` `WORKSPACE_PROTECTED_SUBPATHS` lost `.deepseek` after `PROJECT_DIR_NAME` flipped to `.ob`; sandboxed commands could write `.deepseek/config.toml`/`hooks` despite those trees still being read as config. `protected_table_is_pinned` failed. | **Fixed** — added a marked `".deepseek"` entry beside `PROJECT_DIR_NAME` and `".grok"`; pinned test now expects `.ob` and marked `.deepseek`; `policy_tests.rs` asserts `.ob`/`.deepseek` carve-outs and denies writes to `.deepseek/config.toml` and `.deepseek/hooks/pre-commit`. |
| WR-01 | warning | Two manifests + `Cargo.lock` added internal `xai-grok-brand` deps, violating the plan's no-manifest-change gate / `T-8-SC` without a recorded deviation. | **Fixed** — removed both manifest additions and restored `Cargo.lock` to HEAD (no manifest/lock diff). `xai-dirs` re-exports the four home constants pager-render needs (it already depends on `xai-dirs`); test-support's header accessors return its pre-existing literal consts (08-02 codemod rewrites them). |
| WR-02 | warning | Newly added lines carried unmarked old-name literals flagged by `--check` (`compat_tests.rs:506`, `client.rs:3140/3189/3209/3210`); the comment would be rewritten to the wrong path. | **Fixed** — reworded the compat doc comment without the literal; sampler Messages tests derive header names from `xai_grok_brand::HEADER_PREFIX`. No newly added line at those sites is flagged by `--check`. |
| IN-01 | info | Red-test inventory still omitted three shell header-name tests. | **Fixed** — added to the inventory table above. |
| IN-02 | info | `mcp::project_config_path` legacy write-in-place contradicts "`.ob` is the only write target", and summary wording was stale. | **Fixed (docs)** — `08-01-SUMMARY.md` records the deliberate legacy write-in-place exception and that `project_dir_names()` now consults `.deepseek`. |
| IN-03 | info | `scripts/evals/README.md:149` still showed `$DEEPSEEK_BUILD_HOME/sessions/`. | **Fixed** — now `$OPEN_BUILD_HOME/sessions/`. |
| IN-04 | info | Pager-render env-mutating label test uses the default serial key while other tests read env/`grok_home()`. | **Accepted, non-blocking** — suite is green (1212/1212); the `OnceLock` interleaving is a latent flake/follow-up, not a defect in this plan. |
| IN-05 | info (necessity) | `xai-dirs::home_env_suffix` has an unreachable silent fallback. | **Fixed** — `.expect("HOME_ENV_VAR must be ENV_PREFIX + '_' + suffix")` replaces `.unwrap_or("HOME")`; constants are pinned by brand tests. |
| IN-06 | info | `env_overlay::warn_non_utf8_overlay_env` duplicates prefix stripping owned by `xai-grok-env`. | **Accepted, non-blocking** — the shared helpers are crate-private; exposing new API only for a warning is out of scope. |

### Verification after the pass-4 fixes

All cargo commands under `flock -w 900 /tmp/team-build.lock`; `scripts/disk-guard.sh` reported 810 GB free.

| Command | Result |
|---|---|
| `cargo metadata --format-version 1` (after removing the two manifest deps) | refreshed `Cargo.lock`; `git diff HEAD -- '*Cargo.toml' 'Cargo.lock'` empty |
| `cargo fmt --all --check` | clean |
| `cargo test -p xai-dirs -p xai-grok-sandbox -p xai-grok-pager-render -p xai-grok-test-support -p xai-grok-config --lib --no-fail-fast` | exit 0, all five crates pass (`xai-grok-test-support` 213 passed, 0 failed; `protected_table_is_pinned` now passes) |
| `cargo test -p xai-grok-sampler --lib` | 258 passed, 2 failed — the two known brand-literal tests; `deepseek_messages_requests_keep_auth_and_version_headers` and `deepseek_messages_request_keeps_configured_auth_headers` pass |
| `sh scripts/rename-open-build.sh --check` | exit 1, 7477 output lines; no newly added old-brand literal at the WR-02 sites (changed-line audit shows only the rustfmt-reformatted pre-existing `deepseek-build-tui` literal and `GROK_*` identifiers) |
| `sh scripts/rename-open-build.sh --self-test` | 25/25, `SELF-TEST OK` (verified by the fix-check subagent) |
| `scripts/check-egress.sh --strict` | exit 0, HARD OK |
| `scripts/key-leak-check.sh` | PASS |
| `shellcheck --shell=sh scripts/rename-open-build.sh` | NOT RUN — `shellcheck` is not installed on this host |

## Pass-4 sweep follow-ups (not introduced by 08-01, not changed here)

A read-only regression sweep after pass 4 found one more security-gate regression of the `.ob` flip and tracked the remaining legacy-read gaps:

- **Fixed in commit 8:** `xai-grok-permission-rules/src/shell_access.rs` `protected_grok_config_file*` / `protected_grok_hook_root` matched only a literal `.grok` component, so `<repo>/.ob/config.toml`, `<repo>/.deepseek/config.toml`, `<repo>/.ob/hooks/*` and the user `.open-build`/`.deepseek-build` equivalents were not classified as protected edit targets. Fixed with `is_agent_config_dir` derived from `xai_grok_brand::CONFIG_DIR_NAME`, `LEGACY_CONFIG_DIR_NAME` and `project_dir_names()`; tests cover `.ob`, `.open-build`, and marked `.deepseek`/`.deepseek-build` cases. `cargo test -p xai-grok-permission-rules --lib` → 370 passed.
- **Follow-up for 08-04:** direct `std::env::var` reads of `DEEPSEEK_BUILD_*` names bypass `xai-grok-env::{env_string,env_bool}`, so `OPEN_BUILD_*` is ignored there today and the 08-02 codemod would remove the legacy fallback. Sites include `xai-grok-config/src/{sandbox_mode.rs,endpoints.rs,shell.rs,effective_config.rs}`, `xai-grok-workspace/src/{sandbox_mode.rs,sandbox/mod.rs,workspace_ops.rs,session/tool_config.rs}`, `xai-grok-login/src/manager.rs` (`DEEPSEEK_BUILD_AUTH`), `xai-grok-shell-base/src/util/changelog.rs`, `xai-grok-shell/src/agent/mvp_agent/agent_ops.rs`. The 08-04 Task 2 audit (`git grep DEEPSEEK_BUILD_*`) must route these through the shared helpers or record a deliberate allowlist before `--check` reaches zero.
- **Out of codemod scope (pre-existing lowercase `.grok` sites):** `xai-grok-external-agent-migration/src/rewrite.rs:51`, `xai-grok-pager/src/views/{agents_modal.rs,extensions_modal.rs}`, `xai-grok-agent/src/config.rs:1065,1070`, `xai-grok-workspace/src/session/checkpoint_store.rs:73,100`, `xai-grok-sandbox/src/profiles.rs:327`; these are not rewritten by 08-02 and should be triaged in 08-04/after Phase 8.
- **Already scheduled:** `scripts/test-gate.sh:148,163,204` still unset only the old API-key names and not `OPEN_BUILD_API_KEY`; 08-02 Task 2 owns it.

## Review pass 5 (independent Opus `gsd-code-reviewer`, standard depth)

Report: `08-REVIEW-PASS5.md`. Verdict: **PASS_WITH_NOTES** — 0 critical, 0 warning, 2 info. The review independently verified CR-01, WR-01, WR-02, the shell_access protected-edit gate, and the test-support header accessors; all targeted suites it ran were green (`brand` 6, `dirs` 12, `env` 11, `models` 1, `login` 410/1 ignored, `config` 462, `permission-rules` 370, `sandbox` 389, `sampling-types` 323, `pager-render` 1212, `test-support` 213, `sse_decode` 15, sampler lib 258 + the 2 known brand-literal reds).

| # | Severity | Note | Disposition |
|---|---|---|---|
| IN-01 | info | Newly added credential rows (`DEEPSEEK_BUILD_API_KEY` in `xai-grok-env/src/registry.rs:26`, other test/catalog rows) lack the same-line marker convention; JSON rows cannot carry comments, and the summary's "four new ones" undercounts the six added rows. | **Accepted, non-blocking** — the file is excluded from the codemod, `DEEPSEEK_BUILD_API_KEY` is an allowlisted `PROTECT_TOKEN_RE` token, and egress stays exit 0. Summary wording corrected. |
| IN-02 | info | `xai-grok-config/src/env_overlay_tests.rs:227-313` uses a module-local env lock while other config tests mutate env without shared serialization; latent flake only, suite green (462). | **Accepted, non-blocking** — follow-up test-isolation cleanup; no failure observed. |

## Commit manifest — 9 stage-by-name commits (after the review gate passes)

Total after the pass-4 fixes and the legacy-dir security sweep: 53 tracked product paths + `.planning/STATE.md` modified + 4 untracked planning files (`08-01-SUMMARY.md`, `08-REVIEW-GATE.md`, `08-REVIEW.md`, `08-REVIEW-PASS5.md`) = 58 paths; every path appears in exactly one commit. Stage by name only; never `git add -A`. No `Cargo.toml` or `Cargo.lock` path is modified (WR-01 fix). `.planning/STATE.md` must be committed (H1 clean tracked tree for 08-02 `--write`).

1. `feat(08-01): flip brand identity + read-compatible home/project-dir/env/api-key/acp helpers`
   - `crates/codegen/xai-grok-brand/src/lib.rs`
   - `crates/codegen/xai-dirs/src/lib.rs`
   - `crates/codegen/xai-grok-env/src/lib.rs`, `crates/codegen/xai-grok-env/src/registry.rs`
   - `crates/codegen/xai-grok-login/src/auth_method.rs`, `auth_provider_tests.rs`, `manager_tests.rs`, `side_call_bearer_tests.rs`, `credentials_store.rs`
   - `crates/codegen/xai-grok-config/src/env_overlay.rs`, `env_overlay_tests.rs`, `paths.rs`, `compat.rs`, `compat_tests.rs`
2. `fix(sampler): Messages auth headers + BOM strip; refusal-done; empty_reason opaque`
   - `crates/codegen/xai-grok-sampler/src/client.rs`, `src/stream/responses.rs`, `tests/sse_decode.rs`
3. `fix(sampling-types): gate Messages thinking replay; backend-tool output; grouping test`
   - `crates/codegen/xai-grok-sampling-types/src/conversation.rs`, `conversation/messages.rs`, `conversation/messages_tests.rs`, `conversation/responses.rs`, `conversation/responses_tests.rs`
4. `fix(shell): vendor env scrub, model inheritance defaults, .ob consumers, session_compact tool_choice`
   - `crates/codegen/xai-grok-shell/src/agent/auth_method.rs`, `agent/config.rs`, `agent/config_tests.rs`, `agent/mvp_agent/tests.rs`, `cli_models.rs`, `config/watcher.rs`, `session/helpers/session_compact.rs`, `session/helpers/session_compact_reasoning_effort_tests.rs`, `session/workflow/registry.rs`, `util/config/mcp.rs`
5. `fix(pager-render,test-support): brand constants, home labels, scrub-list test`
   - `crates/codegen/xai-grok-pager-render/src/location_path.rs`, `src/location_path_tests.rs`, `src/util.rs`
   - `crates/codegen/xai-grok-test-support/src/conversation_replay_tests.rs`, `src/env.rs`, `src/inference_request.rs`, `src/inference_request_tests.rs`, `src/inference_route.rs`, `src/inference_route_tests.rs`, `src/mock_server.rs`, `src/mock_server_tests.rs`
6. `fix(tools): derive agents_md rules dirs from brand project-dir precedence`
   - `crates/codegen/xai-grok-tools/src/types/agents_md_tracker.rs`
7. `chore(models,eval,codemod): env_key order + test, harness redaction list, codemod empty-list guard`
   - `crates/codegen/xai-grok-models/default_models.json`, `crates/codegen/xai-grok-models/src/lib.rs`
   - `scripts/evals/harness.py`, `scripts/evals/README.md`
   - `scripts/rename-open-build.sh`
8. `fix(security): keep legacy project dirs protected in the sandbox floor and edit gate`
   - `crates/codegen/xai-grok-sandbox/src/command/protected.rs`, `protected_tests.rs`, `policy_tests.rs`
   - `crates/codegen/xai-grok-permission-rules/src/shell_access.rs`
9. `docs(08-01): record summary, review gate, and review reports`
   - `.planning/phases/08-rename-foundation-internal-grok-codemod/08-01-SUMMARY.md` (untracked)
   - `.planning/phases/08-rename-foundation-internal-grok-codemod/08-REVIEW-GATE.md` (untracked)
   - `.planning/phases/08-rename-foundation-internal-grok-codemod/08-REVIEW.md` (untracked)
   - `.planning/phases/08-rename-foundation-internal-grok-codemod/08-REVIEW-PASS5.md` (untracked)
   - `.planning/STATE.md`

Before the first commit, make sure the review gate verdict is PASS or PASS_WITH_NOTES. Commit each group by explicit path (never `git add -A`); commit 9 must land before 08-02 so the tracked tree is clean for `--write`.
