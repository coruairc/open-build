---
phase: 08-rename-foundation-internal-grok-codemod
plan: 01
subsystem: brand-identity
tags: [rename, brand-constants, env-precedence, config-home, api-key, acp-namespace]

requires: []
provides:
  - "open-build brand constants plus LEGACY_* read-compat constants with audited markers"
  - "Five-branch config-home precedence with warn-once, no auto-move and no merge"
  - "Project-dir read order .ob > .deepseek > .grok, with .ob as the default write target"
  - "OPEN_BUILD_* > DEEPSEEK_BUILD_* lookup with value-safe warn-once"
  - "Three-tier API-key precedence: OPEN_BUILD_API_KEY > DEEPSEEK_BUILD_API_KEY > DEEPSEEK_API_KEY > saved file"
  - "Config overlay (OPEN_BUILD_CONFIG/PATH) and system config-dir fallbacks"
  - "ACP namespace dual-read helpers: emit open-build, accept deepseek-build"
affects: [08-02, 08-03, 08-04, 08-05]

actuals:
  tokens: 18672
  tasks: 3
  commits: 0

tech-stack:
  added: []
  patterns:
    - "Legacy read fallback lives in a LEGACY_* constant; every old literal line carries // egress-allow: legacy-branding <reason>"
    - "Warn-once via OnceLock; logs name the variable/directory, never a value"
    - "Pure resolvers with injected `exists`/env values for filesystem and precedence tests"

key-files:
  created: []
  modified:
    - crates/codegen/xai-grok-brand/src/lib.rs
    - crates/codegen/xai-dirs/src/lib.rs
    - crates/codegen/xai-grok-env/src/lib.rs
    - crates/codegen/xai-grok-env/src/registry.rs
    - crates/codegen/xai-grok-login/src/auth_method.rs
    - crates/codegen/xai-grok-login/src/manager_tests.rs
    - crates/codegen/xai-grok-login/src/side_call_bearer_tests.rs
    - crates/codegen/xai-grok-login/src/auth_provider_tests.rs
    - crates/codegen/xai-grok-config/src/env_overlay.rs
    - crates/codegen/xai-grok-config/src/env_overlay_tests.rs
    - crates/codegen/xai-grok-config/src/paths.rs
    - crates/codegen/xai-grok-config/src/compat.rs
    - crates/codegen/xai-grok-config/src/compat_tests.rs

key-decisions:
  - "XAI_API_KEY_ENV_VAR aliases the new primary and LEGACY_XAI_API_KEY_ENV_VAR aliases the legacy branded key, as planned; VENDOR_API_KEY_ENV_VAR names DEEPSEEK_API_KEY separately."
  - "Empty env values count as unset (fall through to the legacy name); whitespace-only values are present but blank, so env_string returns None rather than falling back."
  - "compat::rules_dirs keeps its &'static str return type; the current-dir arm emits .ob/rules and the legacy arms keep their own read-only paths."
  - "In-crate login tests pin VENDOR_API_KEY_ENV_VAR now that the vendor tier is live; an ambient DEEPSEEK_API_KEY otherwise leaks into serialized no-credential tests."

requirements-completed: [RENAME-01, RENAME-03, RENAME-04, RENAME-05]

coverage:
  - id: D1
    description: "Brand constants are the locked open-build values and every old literal lives in a LEGACY_* constant with an audited marker."
    requirement: RENAME-01
    verification:
      - kind: unit
        ref: "cargo test -p xai-grok-brand (6 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Config home resolves OPEN_BUILD_HOME > DEEPSEEK_BUILD_HOME > ~/.open-build > ~/.deepseek-build in place > new default, without creating or moving directories."
    requirement: RENAME-03
    verification:
      - kind: unit
        ref: "cargo test -p xai-dirs (12 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Project-dir order is .ob > .deepseek > .grok and the compat discovery paths read all three with .ob first."
    requirement: RENAME-04
    verification:
      - kind: unit
        ref: "cargo test -p xai-grok-brand; cargo test -p xai-grok-config --lib (461 passed)"
        status: pass
    human_judgment: false
  - id: D4
    description: "OPEN_BUILD_* beats DEEPSEEK_BUILD_* in env_string/env_bool with warn-once; API-key lookup has three env tiers plus the saved file; overlay and system dir prefer the new names."
    requirement: RENAME-05
    verification:
      - kind: unit
        ref: "cargo test -p xai-grok-env -p xai-grok-login (409 passed, 1 ignored)"
        status: pass
      - kind: unit
        ref: "cargo test -p xai-grok-config --lib (461 passed)"
        status: pass
    human_judgment: false
  - id: D5
    description: "ACP helpers emit only open-build/* and accept the legacy deepseek-build/* and _deepseek-build/session/update forms for inbound replay."
    requirement: RENAME-01
    verification:
      - kind: unit
        ref: "cargo test -p xai-grok-brand (acp_helpers_are_dual_read_but_emit_new)"
        status: pass
    human_judgment: false

metrics:
  duration: ~45min
  completed: 2026-12-14
  status: complete
---

# Phase 08 Plan 01: Rename Foundation Summary

**The product identity now flips to `open-build` in one file, and every compatibility read seam (home, project dir, env, API key, config overlay, system dir, ACP) prefers the new name while still reading the old one.**

## Performance

- **Duration:** ~45 min (single session)
- **Completed:** 2026-12-14
- **Tasks:** 3 completed
- **Files modified:** 13
- **Commits:** 0 (working tree intentionally left uncommitted for reviewer PASS per team rules)

## Accomplishments

- Flipped the brand constants: `NAME=open-build`, `CONFIG_DIR_NAME=.open-build`, `PROJECT_DIR_NAME=.ob`, `SYSTEM_CONFIG_DIR=/etc/open-build`, `ENV_PREFIX=OPEN_BUILD`, `HOME_ENV_VAR=OPEN_BUILD_HOME`, `HEADER_PREFIX=x-open-build`, `ACP_NAMESPACE=open-build`. Six `LEGACY_*` constants hold the old literals with same-line audited markers.
- Added dependency-free brand helpers: `EnvVarSource`, pure `resolve_env_value`, `env_var_os_with_source`, `env_var_string`, `acp_method`/`legacy_acp_method`/`is_acp_method`, and the `_open-build`/`_deepseek-build` session-update helpers.
- Implemented the five-branch config home with warn-once and no auto-move: env (new), env (legacy), existing new dir, existing legacy dir in place, new default. `grok_home()` is the only creator and always creates the new name.
- `project_dir_names()` is `[".ob", ".deepseek", ".grok"]`; fixed the config compat `rules_dirs()` hardcoded mapping so `.ob/rules` is actually scanned while `.deepseek/rules` and `.grok/rules` remain read fallbacks.
- Central env lookup in `xai-grok-env` now treats either product prefix as one knob, prefers `OPEN_BUILD_*`, falls back to `DEEPSEEK_BUILD_*` with one warning, and never logs a value. The credential redaction list keeps all old names and adds the four `OPEN_BUILD_*` names, the vendor `DEEPSEEK_API_KEY`, and the legacy `DEEPSEEK_BUILD_API_KEY` alias.
- API-key precedence is `OPEN_BUILD_API_KEY` > `DEEPSEEK_BUILD_API_KEY` > `DEEPSEEK_API_KEY` > saved credentials file; the runtime override is keyed on the new primary; the legacy hit warns once with names only.
- Config overlay names are `OPEN_BUILD_CONFIG`/`OPEN_BUILD_CONFIG_PATH` with legacy fallback through the shared helper; `system_config_dir()` returns `/etc/open-build` unless only the legacy directory exists.

## Task Commits

None. The caller and team rules require reviewer `PASS`/`PASS_WITH_NOTES` before any commit, so all work is uncommitted in the working tree.

## Files Created/Modified

- `crates/codegen/xai-grok-brand/src/lib.rs` — new identity + `LEGACY_*` constants, env helper with source, ACP dual-read helpers, tests.
- `crates/codegen/xai-dirs/src/lib.rs` — four-variant `GrokHomeSource`, pure five-branch resolver, warn-once, `.open-build` default, temp-home tests.
- `crates/codegen/xai-grok-env/src/lib.rs` — prefix normalization helper and shared `resolve_env_value`.
- `crates/codegen/xai-grok-env/src/registry.rs` — prefix-aware `env_string`/`env_bool`, warn-once set, old+new credential list.
- `crates/codegen/xai-grok-login/src/auth_method.rs` — three API-key constants plus deprecated aliases, three-tier env read, warn-once, four-tier precedence test.
- `crates/codegen/xai-grok-login/src/manager_tests.rs` — vendor env pinned out in the no-env credential tests.
- `crates/codegen/xai-grok-login/src/side_call_bearer_tests.rs` — `static_key_guards` now pins the vendor name too.
- `crates/codegen/xai-grok-login/src/auth_provider_tests.rs` — audited `EXPECTED` credential list extended with the four new names.
- `crates/codegen/xai-grok-config/src/env_overlay.rs` — new overlay constants, helper-based fallback, new-name log text.
- `crates/codegen/xai-grok-config/src/env_overlay_tests.rs` — added `overlay_prefers_new_env_and_reads_legacy` (inline + path).
- `crates/codegen/xai-grok-config/src/paths.rs` — pure `resolve_system_config_dir` with legacy fallback + warn-once, temp-path test.
- `crates/codegen/xai-grok-config/src/compat.rs` — project-dir rules mapping updated for `.ob`.
- `crates/codegen/xai-grok-config/src/compat_tests.rs` — four compat list expectations updated to `.ob` first.

## Verification

All run in this task on branch `open-build`, base `fe136fd9`, with the shared build lock and after the disk guard (822 GB free).

| Command | Result |
|---|---|
| `scripts/disk-guard.sh` | PASS, 822 GB free |
| `cargo check -p xai-grok-brand -p xai-dirs -p xai-grok-env -p xai-grok-login -p xai-grok-config --tests` | PASS (52.8s; only pre-existing warnings) |
| `cargo test -p xai-grok-brand` | PASS, 6 passed |
| `cargo test -p xai-dirs` | PASS, 12 passed |
| `cargo test -p xai-grok-env -p xai-grok-login` | PASS, 11 + 409 passed, 1 ignored |
| `cargo test -p xai-grok-config --lib` | PASS, 461 passed |
| `cargo fmt --all --check` | PASS (exit 0) |
| `git diff --name-only \| grep -E 'Cargo.toml\|Cargo.lock'` | empty (no dependency change) |
| `scripts/check-egress.sh --strict` | PASS, HARD OK, SOFT zero, exit 0 |

Additionally, the codemod's own `PROTECT_RE` was applied to every legacy literal in the touched files: all intentional old literals match a protected line (marker, `DEEPSEEK_BUILD_API_KEY`, credential rows, or the legacy constant patterns). The only unprotected hits are pre-existing `GROK_*` identifiers and doc text that 08-02 is meant to rename.

## Project-directory consumer audit

`git grep -n "PROJECT_DIR_NAME"` over `crates/` — every write-style join now targets `.ob`:

| Site | Use |
|---|---|
| `xai-grok-shell/src/session/workflow/registry.rs:529` | creates `.ob/workflows/...` |
| `xai-grok-workspace/src/sandbox_mode.rs:279` | `write_dir_name`; writes `.ob/workspaced.toml` |
| `xai-grok-tools/src/implementations/lsp/config.rs:16` | default `.ob/lsp.json` target when none exists |
| `xai-grok-shell/src/agent/mvp_agent/agent_ops.rs:3380` | `.ob/lsp.json` diagnostic path |
| `xai-grok-shell/src/util/config/mcp.rs:905` | preferred `.ob/config.toml` for `mcp add/remove` |
| `xai-grok-hooks/src/discovery.rs:398` | reads `.ob/hooks` |
| `xai-grok-sandbox/src/command/protected.rs:165` | lists `.ob` as protected read-only subpath |
| `xai-grok-sandbox/src/profiles.rs:201` | read/allow roots |
| `xai-grok-workspace/src/discovery.rs:146` | reads `.ob/config.toml` |
| `xai-grok-workspace/src/sandbox_mode.rs:132` | reads `.ob/workspaced.toml` |

Compatibility exception, deliberate: `mcp::project_config_path` probes `project_dir_names()` (`.ob`, `.deepseek`, `.grok`) and returns an existing legacy `config.toml` so a user's current MCP file is not shadowed; writing `.ob/config.toml` beside an existing legacy file would hide the server the user just added. That legacy file is the one deliberate legacy write target in this plan.

`git grep -n "project_dir_names()"` — all discovery/read paths and now `.ob` first:
`xai-grok-agent/src/{config.rs:1282,1288; discovery.rs:18; plugins/discovery.rs:250}`, `xai-grok-config-types/src/sandbox.rs:14`, `xai-grok-config/src/compat.rs:406,420`, `xai-grok-permission-rules/src/project_config.rs:85`, `xai-grok-sandbox/src/profiles.rs:195`, `xai-grok-shell/src/{config/mod.rs:207,246; config/watcher.rs:356,376,473,599; extensions/skills.rs:272; inspect/mod.rs:553; session/acp_session_impl/workflow_write_smoke_check.rs:37; session/workflow/registry.rs:143}`, `xai-grok-tools/src/implementations/{lsp/config.rs:12; skills/discovery.rs:837}`, `xai-grok-workspace/src/{discovery.rs:140; folder_trust.rs:489,514,534}`.

## Deviations from Plan

Auto-fixed issues found during execution; all are test/consistency consequences of the flipped constants:

1. **`auth_provider_tests.rs` audited credential list** — the test pins `FIRST_PARTY_CREDENTIAL_ENV_VARS` exactly; the four new names from Task 3 made it fail. Extended `EXPECTED` with the same four entries. (Extra file #8.)
2. **`compat.rs::rules_dirs()` hardcoded mapping** — with `PROJECT_DIR_NAME=.ob`, the `_` arm mapped the new dir to `.deepseek/rules`, so `.ob/rules` would never be scanned. Rewrote the mapping: current dir → `.ob/rules`, `.grok` → `.grok/rules`, remaining legacy → `.deepseek/rules` (marked). (Extra file #12.)
3. **`compat_tests.rs` expectations** — four vendor-compat list tests expected `.deepseek` first; updated to `.ob`, `.deepseek`, `.grok` with marker-bearing legacy rows. (Extra file #13.)
4. **`manager_tests.rs` and `side_call_bearer_tests.rs` vendor pinning** — the new vendor tier makes an ambient `DEEPSEEK_API_KEY` (set in the execution environment) visible to tests that only unset the two branded names. Added `VENDOR_API_KEY_ENV_VAR` to those guards so the no-credential/disk-key tests stay hermetic. Without this, `cargo test -p xai-grok-login` fails in this environment. (Two extra files.)
5. **`env_overlay_tests.rs`** — the plan named the test but not the path; added the test plus a drop-guard for env isolation.

Runtime project-dir consumers changed by this plan: the `compat.rs` mapping and `mcp::project_config_path` (legacy write-in-place exception above); the `xai-grok-sandbox` protected-subpath table protects `.ob`, `.deepseek` and `.grok`, and the `xai-grok-permission-rules` edit-protection gate derives its config-dir component match from the brand constants and project-dir names (pass-4 review fixes).

## Risks / Open Items

- `branding_surface::binary_artifact_is_brand_named` will fail until 08-02 renames the `[[bin]]` to `open-build`; it was **NOT RUN** here by design (out of this plan's gate).
- Test suites outside the five crates (shell, tools, workspace, agent) still hardcode `.deepseek` fixtures and were **NOT RUN**; the 08-02 codemod (M7) and later waves own them.
- Shell tests that relied on `XAI_API_KEY_ENV_VAR` meaning the vendor name may see the ambient vendor key differently; 08-02/08-04 own the wider test-isolation sweep. `xai-grok-test-support/src/env.rs` now scrubs both `OPEN_BUILD_*` and `DEEPSEEK_BUILD_*` names plus legacy xAI names (test `scrub_list_covers_credentials_and_both_prefixes`).
- `credentials_store.rs` module docs still describe the old API-key order; not a code path and outside this plan's files.
- `mcp::project_config_path` keeps legacy write-in-place compatibility: `mcp add/remove --scope project` probes `project_dir_names()` and writes an existing legacy config in place, creating `.ob/config.toml` when none exists; recorded above rather than silently changing runtime behavior.
