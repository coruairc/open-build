---
phase: 08-rename-foundation-internal-grok-codemod
plan: 02
subsystem: release-identity
tags: [rename, codemod, version-stamp, release-workflow, binary-name, key-isolation]

requires: [08-01]
provides:
  - "Mechanical codemod run once from the clean 08-01 tree (1058 candidate files processed, 2 file renames)"
  - "OPEN_BUILD_VERSION release stamp with one-release GROK_VERSION fallback and pure stamped_version helper"
  - "open-build binary target and open-build release workflow artifacts"
  - "branding_surface ACP namespace gate and legacy-token allowlist"
  - "Both-prefix API-key/home test isolation in test-support and test-gate.sh"

actuals:
  tokens: 0
  tasks: 3
  commits: 2

tech-stack:
  added: []
  patterns:
    - "New-then-legacy release stamp: stamped_version(option_env!(\"OPEN_BUILD_VERSION\"), LEGACY_VERSION)"
    - "One-release legacy literals sit on marker-bearing lines (egress-allow: legacy-branding one-release release-stamp fallback)"
    - "Branding allowlist is line-based: LEGACY_ALLOWLIST substrings exempt compatibility notices"

key-files:
  created:
    - .planning/phases/08-rename-foundation-internal-grok-codemod/08-02-SUMMARY.md
  modified:
    - .github/workflows/release.yml
    - crates/codegen/xai-grok-pager-bin/Cargo.toml
    - crates/codegen/xai-grok-pager-bin/build.rs
    - crates/codegen/xai-grok-version/src/lib.rs
    - crates/codegen/xai-grok-version/build.rs
    - crates/codegen/xai-grok-pager-bin/tests/version_paths.rs
    - crates/codegen/xai-grok-permission-rules/src/folder_trust.rs
    - crates/codegen/xai-grok-shell/src/agent/folder_trust.rs
    - crates/codegen/xai-grok-workspace/src/folder_trust.rs
    - scripts/check-release-workflow.py
    - crates/codegen/xai-grok-pager-bin/tests/branding_surface.rs
    - crates/codegen/xai-grok-test-support/src/env.rs
    - scripts/test-gate.sh

key-decisions:
  - "Codemod write ran exactly once from base 4d36d66f; the index was reset immediately after the script's two git-mv renames so each rename stays with its later category."
  - "The four runtime folder-trust predicates delegate to xai_grok_version::IS_DEV_BUILD instead of repeating option_env! pairs, so the single new-then-legacy precedence lives in xai-grok-version."
  - "xai-grok-version/build.rs emits rerun-if-env-changed for both names but has no rustc-env output to read; pager-bin/build.rs does the OPEN_BUILD_VERSION -> GROK_VERSION -> CARGO_PKG_VERSION read."
  - "test-support keeps feedback disabled in isolated children by adding OPEN_BUILD_FEEDBACK_ENABLED to SCRUBBED_ENV_VARS and setting the feedback flags to false after the removal loop."
  - "actionlint is not installed on this host; check-release-workflow.py (21/21 assertions) and bash -n covered the workflow script, actionlint is NOT RUN."

requirements-completed: [RENAME-02, RENAME-07, RENAME-11]

metrics:
  duration: ~45min
  completed: 2026-12-14
  status: complete
---

# Phase 08 Plan 02: Codemod Run and Release Identity Summary

**The rename codemod ran once from the clean 08-01 tree, and the release identity is now `open-build`: the binary target, workflow artifacts, stamp variable and branding gate all use the new name, with the one-release `GROK_VERSION` fallback preserved.**

## Baseline and codemod run

- Base HEAD: `4d36d66f`; tracked dirty entries before the run: 0.
- `scripts/disk-guard.sh`: 809 GB free on the target filesystem.
- `sh scripts/rename-open-build.sh --self-test`: 25/25, `SELF-TEST OK`.
- Pre-write `--check`: exit 1, 7475 output lines (`7463 old-name line(s) outside the allowlist; 2 pending file rename(s)`).
- Pre-write `--dry-run` planned counts:
  - product name `deepseek-build -> open-build`: 4163 lines / 682 files
  - title case: 2 lines / 2 files; camel case: 3 / 2; snake case: 1 / 1
  - env prefix `DEEPSEEK_BUILD[_] -> OPEN_BUILD[_]`: 1743 / 365
  - project dir `.deepseek -> .ob`: 145 / 36
  - `GROK_` names: 1406 / 305
  - 2 file renames: Homebrew formula and user-guide 27-clone page
- `scripts/rename-open-build.sh --write`: exit 0; processed 1058 candidate files; renamed
  `packaging/homebrew/deepseek-build.rb -> packaging/homebrew/open-build.rb` and
  `crates/codegen/xai-grok-pager/docs/user-guide/27-deepseek-build-clone.md -> 27-open-build-clone.md`.
- `git reset` (mixed) cleared the staged renames; every other scripted change stayed in the working tree.
- Post-write `--check` before hand edits: exit 0 (0 unprotected lines; protected: product 102, env 106, project dir 24, GROK 95).
- Final `--check` after hand edits and formatting: exit 0 (0 unprotected lines; protected: product 106, env 107, project dir 24, GROK 77).

## Task 1: release stamp and workflow

- `.github/workflows/release.yml`: all three build-job env blocks and the four comments now use `OPEN_BUILD_VERSION`; no `GROK_VERSION` remains in the workflow. The codemod already renamed the smoke greps, tarball/zip names, README.txt, and canonical source URL to `open-build` / `coruairc/open-build`.
- `crates/codegen/xai-grok-version/src/lib.rs`: added `pub const fn stamped_version(new, legacy)`, `LEGACY_VERSION` (marked option_env line), `VERSION` and `IS_DEV_BUILD` via the helper, and the four-case unit test.
- `xai-grok-version/build.rs`: `rerun-if-env-changed` for both names (no rustc-env output exists in this crate).
- `xai-grok-pager-bin/build.rs`: rerun directives for both names; version read is `OPEN_BUILD_VERSION` then `GROK_VERSION` (marked line) then `CARGO_PKG_VERSION`.
- Folder-trust predicates: `xai-grok-permission-rules/src/folder_trust.rs` (production + test), `xai-grok-shell/src/agent/folder_trust.rs` (two tests), `xai-grok-workspace/src/folder_trust.rs` (test) now use `xai_grok_version::IS_DEV_BUILD`, which carries the new-then-legacy precedence.
- `crates/codegen/xai-grok-pager-bin/tests/version_paths.rs`: docs and commands use `OPEN_BUILD_VERSION`; runtime expectation prefers `OPEN_BUILD_VERSION` then marked legacy `GROK_VERSION`; `OPEN_BUILD_API_KEY` added to the keyless env removals; 0.1.0 assertion kept.
- `scripts/check-release-workflow.py`: requires `OPEN_BUILD_VERSION` in each build env; checked names are the open-build ones.

## Task 2: binary consumers, branding gate, key isolation

- `xai-grok-pager-bin/Cargo.toml`: `default-run = "open-build"`, single `[[bin]] name = "open-build"`, comments note the internal package name (D2) vs artifact name.
- `branding_surface.rs`: `LEGACY_TOKENS` includes `deepseek-build`; `LEGACY_ALLOWLIST` permits the legacy config-dir warning and legacy key alias; `legacy_hits` is line-based and allowlist-aware; added `acp_namespace_is_new_with_documented_legacy`; keyless test removes all four API-key names and sets `OPEN_BUILD_HOME`.
- `xai-grok-test-support/src/env.rs`: added `OPEN_BUILD_FEEDBACK_ENABLED` to `SCRUBBED_ENV_VARS` and the scrub test; `isolate_grok_env` removes inherited names first, then keeps feedback disabled for the child.
- `scripts/test-gate.sh`: all three `env -u` invocations unset `OPEN_BUILD_API_KEY`, `DEEPSEEK_BUILD_API_KEY`, `DEEPSEEK_API_KEY`, `XAI_API_KEY`, `GROK_API_KEY`; header comment updated; marker comments sit above the scrub lines (shell continuation lines cannot take trailing comments).

## Verification

All cargo commands ran under `flock -w 900 /tmp/team-build.lock` on the shared target dir.

| Command | Result |
|---|---|
| `cargo test -p xai-grok-version` | 3 passed, 0 failed (incl. `stamped_version_prefers_new_then_legacy_then_none`) |
| `cargo test -p xai-grok-test-support` | 213 passed, 0 failed |
| `cargo test -p xai-grok-pager-bin --test version_paths` | 2 passed, 0 failed |
| `cargo test -p xai-grok-pager-bin --test branding_surface` | 4 passed, 0 failed (ACP, artifact name, help/version/completions, keyless headless) |
| `cargo test -p xai-grok-permission-rules --lib folder_trust` | 7 passed, 0 failed |
| `cargo check -p xai-grok-pager-bin -p xai-grok-permission-rules -p xai-grok-workspace -p xai-grok-shell --tests` | exit 0 (pre-existing warnings only) |
| `cargo fmt --all --check` | exit 0 |
| `python3 scripts/check-release-workflow.py` | 21/21 assertions PASS |
| `bash -n scripts/test-gate.sh` | exit 0 |
| `sh scripts/rename-open-build.sh --check` | exit 0, `CHECK OK: no old-name occurrences outside the documented allowlist` |
| `actionlint .github/workflows/release.yml` | NOT RUN — `actionlint` is not installed on this host |
| `shellcheck --shell=sh scripts/test-gate.sh` | NOT RUN — `shellcheck` is not installed on this host (`bash -n` passed) |
| `git diff --name-only HEAD -- Cargo.lock` | empty (no lockfile change) |

## Commits

- `c83bd33b` `feat(08-02): stamp OPEN_BUILD_VERSION and rename release artifacts` (9 files)
- `0b9036eb` `test(08-02): gate the open-build binary and isolate both key prefixes` (4 files)

## Deviations from plan

1. Folder-trust readers delegate to `xai_grok_version::IS_DEV_BUILD` rather than inlining new-then-legacy `option_env!` pairs; behavior matches the plan and keeps one precedence implementation.
2. `xai-grok-version/build.rs` has only `cargo:rerun-if-env-changed` lines because the lib crate reads `option_env!` directly; the new-then-legacy read lives in `pager-bin/build.rs` and the lib.
3. `scripts/test-gate.sh` has three `env -u` lines (plan said both); all three were updated. Markers are comment lines above because trailing comments break shell line continuations.
4. `cargo fmt --all` was run after the codemod; formatting changes in the uncommitted remainder belong to the later category commits.

## Remaining uncommitted output (for 08-03 / 08-04 / 08-05)

`git status --short`: 1028 paths remain uncommitted (the mechanical codemod output plus docs/installers). Breakdown by top directory: 955 `crates/codegen`, 34 `crates/common`, 5 `scripts/evals`, 4 `prod/mc`, 3 `packaging/homebrew` (including the untracked `open-build.rb` and deleted old formula), 1 each for `README.md`, `SECURITY.md`, `TESTING.md`, `install.sh`, `install.ps1`, `docker/*`, `docs/*`, and the remaining `scripts/*` files. The two renames are currently `D` + `??` in `git status` until staged with their categories (`packaging/homebrew`, user-guide docs).
