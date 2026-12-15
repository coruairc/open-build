---
phase: 08-rename-foundation-internal-grok-codemod
verified: 2026-12-15T16:29:51Z
status: passed
score: 13/13 must-haves verified
covered_files: [".github/workflows/release.yml", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-01-PLAN.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-01-SUMMARY.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-02-PLAN.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-02-SUMMARY.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-03-PLAN.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-03-SUMMARY.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-04-PLAN.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-04-SUMMARY.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-05-PLAN.md", ".planning/phases/08-rename-foundation-internal-grok-codemod/08-05-SUMMARY.md", "README.md", "crates/codegen/xai-dirs/src/lib.rs", "crates/codegen/xai-grok-brand/src/lib.rs", "crates/codegen/xai-grok-config/src/env_overlay.rs", "crates/codegen/xai-grok-config/src/paths.rs", "crates/codegen/xai-grok-env/src/lib.rs", "crates/codegen/xai-grok-login/src/auth_method.rs", "crates/codegen/xai-grok-pager-bin/Cargo.toml", "crates/codegen/xai-grok-pager-bin/src/main.rs", "crates/codegen/xai-grok-pager-bin/tests/branding_surface.rs", "crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md", "crates/codegen/xai-grok-pager/src/acp/mod.rs", "crates/codegen/xai-grok-shell/src/agent/handlers/session.rs", "crates/codegen/xai-grok-shell/src/agent/mvp_agent/acp_agent.rs", "crates/codegen/xai-grok-shell/src/leader/server.rs", "crates/codegen/xai-grok-shell/src/session/storage/mod.rs", "crates/codegen/xai-grok-version/src/lib.rs", "docker/Dockerfile", "install.ps1", "install.sh", "packaging/homebrew/open-build.rb", "scripts/check-egress.sh", "scripts/rename-open-build.sh", "scripts/test-gate.expected", "scripts/test-install.sh"]
covered_digest: "v4:sha256:4a185c6c98fe140b6ea5ee18aab7383fbbe3d6214012af8a46002540547d818f"
behavior_unverified: 0
overrides_applied: 0
deferred:  # Items explicitly owned by later phases / the author — not actionable Phase 8 gaps
  - truth: "Published release artifacts (tarballs, SHA256SUMS, container image, tap formula) carry the new name"
    addressed_in: "Phase 14"
    evidence: "Phase 14 SC5: 'The release dry run produces tarballs carrying LICENSE, NOTICE and THIRD-PARTY-NOTICES with SHA-256 verified before extraction … no v0.2.0 tag exists unless the author publishes'; in-tree structural proofs (check-release-workflow 22/22, distribution-proof 47/47) are green now"
  - truth: "actionlint / shellcheck / dash / cargo-deny green"
    addressed_in: "Phase 14"
    evidence: "Phase 14 SC3: 'branding_surface, test-install.sh, actionlint and shellcheck pass'; all four tools are ABSENT on this host (verified via command -v) and 08-05-SUMMARY records them NOT RUN, never claimed passing"
  - truth: "Live runtime egress audit with a real key (scripts/egress-check.sh session)"
    addressed_in: "Phase 14"
    evidence: "Phase 14 SC2: 'per-provider runtime audit allowing exactly one API host per run … key-leak-check.sh --scan is green with per-provider canaries'; needs a user key and network"
  - truth: "install.ps1 executed live on a Windows host"
    addressed_in: "Phase 14 / author"
    evidence: "08-05-SUMMARY deferred table: 'live/release items need a user key, a Windows host, or push approval and belong to Phase 14 / the author'; structural proof green via distribution-proof fixtures (Windows zip + install.ps1 asset assertions, 47/47)"
---

# Phase 8: Rename Foundation + Internal GROK_* Codemod — Verification Report

**Phase Goal:** The user-visible product is `open-build` everywhere — binary, config home (`~/.open-build`), project dir (`.ob`), env prefix (`OPEN_BUILD_*` with one-release `DEEPSEEK_BUILD_*` read fallback), ACP namespace (`open-build/*` with one-release dual-read) and docs — existing state stays readable, and the ~435 internal `GROK_*` names are retired in categorized, build-verified commits.
**Verified:** 2026-12-15T16:29:51Z (HEAD `2be9e12d`, branch `open-build`, tree clean)
**Status:** passed
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

Roadmap SCs 1–5 plus the eight load-bearing plan truths (merged, deduplicated). Behavior-dependent invariants (precedence, warn-once, dual-read replay) are marked with the test evidence that exercises them — all of those tests ran green in the full workspace gate at `ebabcd4a` (see Behavioral Spot-Checks); `git diff ebabcd4a..HEAD` touches only `08-05-SUMMARY.md` and the `scripts/test-gate.expected` provenance stamp, so the gate result covers the HEAD tree.

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: `open-build --version` and release-identity surfaces carry the new name; old installer still installs old releases | ✓ VERIFIED | `xai-grok-pager-bin/Cargo.toml` `[[bin]] name = "open-build"` (package keeps `xai-grok-pager-bin`, D2); `./target/debug/open-build --version` → `open-build 0.1.0 (ebabcd4a6cae)` (ran it); `install.sh`/`install.ps1`/`docker/Dockerfile`/`packaging/homebrew/open-build.rb` all open-build-named; old-asset path proven live: `https://github.com/coruairc/deepseek-build/releases/download/v0.0.1-rc5/install.sh` → HTTP 301 to `coruairc/open-build` (old release assets untouched, repo redirect works). Published artifacts themselves → Phase 14 (deferred #1) |
| 2 | SC2: old state readable — `~/.deepseek-build`, `.deepseek`, `DEEPSEEK_BUILD_*`, saved sessions, `dsb` alias all keep working; `OPEN_BUILD_*` wins; one warning; no auto-move/merge | ✓ VERIFIED | See truths 5–9 below (constants, home precedence, env precedence, session dual-read, dsb alias), each with named tests that ran in the gate |
| 3 | SC3: ACP outbound is `open-build/*`, legacy `deepseek-build/*` replays, `branding_surface` rejects old tokens outside an explicit allowlist | ✓ VERIFIED | Outbound: `hooks.rs` (`open-build/hooks/*`), `acp_mcp.rs`, `persistence.rs`, `user_echo.rs`, `notify.rs` emit `open-build/*` literals; `acp_method()` builds only the new namespace. Inbound dual-read: `pager/src/acp/mod.rs:30` `is_session_update_ext_method` (current + legacy, ± underscore), `leader/server.rs:373` `method_of` legacy-prefix normalization, `pager-bin/src/main.rs:845-849` close alias accepts all five spellings (test `close_aliases_accept_new_and_legacy_spellings`), `storage/mod.rs` `is_xai_session_update_method` + replay tests with `_deepseek-build/session/update` fixtures. Gate: `branding_surface` ran in the gate log (4 tests, ok) with `LEGACY_TOKENS` incl. `deepseek-build` and a 2-entry `LEGACY_ALLOWLIST` |
| 4 | SC4: `GROK_*` absent from product code outside the audited allowlist; codemod areas build; negative egress tests intact; `GROK_VERSION` stamping works | ✓ VERIFIED | Authority re-run: `sh scripts/rename-open-build.sh --check` → exit 0, **0 unprotected lines** in all six categories (protected: 117 env-prefix, 24 project-dir, 97 GROK_ — the audited `PROTECT_TOKEN_RE` allowlist incl. negative-test names and the `GROK_VERSION` fallback). Builds: full workspace gate green at `ebabcd4a` (314 targets, 0 failed). Negative egress tests: `check-egress.sh --self-test` → 14/14. `xai-grok-version/src/lib.rs:23` `LEGACY_VERSION = option_env!("GROK_VERSION")` one-release fallback behind `OPEN_BUILD_VERSION`; `release.yml` injects `OPEN_BUILD_VERSION`; `build.rs` rerun-if-env-changed wired |
| 5 | SC5: README/user guide/config reference/examples use new names; fast gates green; canonical `coruairc/open-build` URLs | ✓ VERIFIED | All fast checks re-run by this verifier (table below) — every one green. README: 23 `open-build` mentions, only legacy token is the documented `DEEPSEEK_BUILD_API_KEY` migration note; config reference: 99 new-name mentions; 17 canonical-URL hits across install.sh/ps1/formula/README/release.yml, 0 old-repo URLs in those files. `actionlint`/`shellcheck` legs → Phase 14 (deferred #2, tools absent on host — confirmed) |
| 6 | Brand constants equal the locked values and every old literal lives in a `LEGACY_*` constant with an `egress-allow: legacy-branding` marker | ✓ VERIFIED | `xai-grok-brand/src/lib.rs:17-60`: NAME/CONFIG_DIR_NAME/PROJECT_DIR_NAME/SYSTEM_CONFIG_DIR/ENV_PREFIX/HOME_ENV_VAR/HEADER_PREFIX/ACP_NAMESPACE all at locked values; LEGACY_* counterparts each marker-bearing; test `surface_strings_are_consistent` pins them (ran in gate) |
| 7 | `project_dir_names()` = `[".ob", ".deepseek", ".grok"]`, `.ob` is the only write target | ✓ VERIFIED | `brand/src/lib.rs:125` chains PROJECT_DIR_NAME first + LEGACY names; test `project_dir_names_puts_the_current_name_first`; reads via `project_dir_names()` (`compat.rs`, `folder_trust.rs`, `discovery.rs`), writes via `PROJECT_DIR_NAME` only (`sandbox_mode.rs:279 write_dir_name`) |
| 8 | Config-home five-branch precedence `OPEN_BUILD_HOME` > `DEEPSEEK_BUILD_HOME` (warn) > `~/.open-build` > `~/.deepseek-build` in place (warn-once) > create `~/.open-build`; `GROK_HOME` ignored; resolve never moves/merges | ✓ VERIFIED | `xai-dirs/src/lib.rs` (branch docs lines 6-10, `warn_legacy_home_env_once`, `warn_legacy_config_dir_once`); behavior tests `legacy_env_is_used_with_a_warning` etc. ran in the gate; `GROK_HOME` appears only in the protected negative-test allowlist |
| 9 | Env + credential precedence: `env_string`/`env_bool` prefer `OPEN_BUILD_*`, warn once on legacy, never log values; API key tiers `OPEN_BUILD_API_KEY` > `DEEPSEEK_BUILD_API_KEY` > `DEEPSEEK_API_KEY` > saved file; overlay prefers `OPEN_BUILD_CONFIG(_PATH)`; `/etc/open-build` with `/etc/deepseek-build` fallback only when absent | ✓ VERIFIED | `xai-grok-env/src/lib.rs` (`product_env_suffix`, `resolve_env_value` returns source for warn-without-value); `auth_method.rs:13-27,88-91` three tiers + review-gate fix #3 (blank values don't mask fallbacks, tested); `env_overlay.rs` OPEN_BUILD_CONFIG(_PATH); `paths.rs:51` `system_config_dir` with warn-once legacy fallback + test `system_config_dir_prefers_new_and_falls_back_only_when_absent`; `DEEPSEEK_API_KEY` kept as vendor name (E2) |
| 10 | Persisted sessions dual-read: new writes `_open-build/session/update`, old `_deepseek-build/session/update` lines still classified/replayed for one release | ✓ VERIFIED | `xai_session_update_method()`/`is_xai_session_update_method()` wired at 8 call sites in `storage/mod.rs`, `search_content.rs`, `helpers/replay.rs`, `acp_agent.rs:1951`, `mvp_agent/replay.rs`; replay fixtures with the legacy spelling in `replay_tests.rs`/`jsonl/tests.rs` — all ran in the gate |
| 11 | Installer aliases: `ob` primary shortcut, `dsb` deprecated one-release alias, no-clobber of foreign files, uninstall removes only owned links | ✓ VERIFIED | `install.sh:191-231` (ob + dsb symlinks, ownership-checked removal), `install.ps1:23,104-130` (ob.cmd + deprecated dsb.cmd, no-clobber); `test-install.sh` 80/80 re-run by this verifier (covers foreign-`dsb`, uninstall ownership, checksum-mismatch, rerun-update cases) |
| 12 | Strict egress gate treats legacy branding tokens via audited `egress-allow:` markers; HARD patterns unchanged; gate exits 0 | ✓ VERIFIED | `check-egress.sh --strict` re-run → exit 0 (HARD OK, SOFT: 0 unmarked legacy branding hits); `--self-test` 14/14; every legacy literal seen in code carries a same-line marker or sits in `PROTECT_TOKEN_RE` |
| 13 | Docs honesty: non-affiliation covers Open Build Service/OpenBuild; historical evidence not rewritten; container README cites the proof digest with provenance; Homebrew formula is a labeled in-tree structural proof | ✓ VERIFIED | README lines 6-7 disclaim OBS/OpenBuild; `key-leak-check.sh --scan docs/evidence` PASS; `check-readme-distribution.py --stage container --digest sha256:8f5c484e…` 7/7; formula header carries the explicit "IN-TREE STRUCTURAL PROOF ONLY — do not publish yet" caveat with repoint instructions (accepted deviation per brief) |

**Score:** 13/13 truths verified (0 present, behavior-unverified)

### Deferred Items

Items not met on this host but explicitly owned by Phase 14 / the author — informational, not gaps (see `deferred:` frontmatter for full evidence):

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | Published new-name release artifacts (tarballs, container, tap) | Phase 14 | SC5 release dry run; author publishes |
| 2 | `actionlint` / `shellcheck` / `dash -n` / `cargo-deny` live runs | Phase 14 | SC3; all four tools confirmed ABSENT on this host; recorded NOT RUN in 08-05-SUMMARY |
| 3 | Live runtime egress session with a real key | Phase 14 | SC2/SC4; needs `DEEPSEEK_API_KEY` + network |
| 4 | `install.ps1` live run on Windows | Phase 14 / author | 08-05-SUMMARY deferred table; structural proof green (distribution-proof 47/47) |

### Required Artifacts

All exist, substantive, wired (Levels 1–3). Level 4 traced where dynamic data is involved.

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/codegen/xai-grok-brand/src/lib.rs` | Identity + LEGACY_* constants, env/ACP helpers | ✓ VERIFIED | 8 primary + 6 legacy constants, `acp_method`/`is_acp_method`/`*_session_update_method` helpers; consumed by xai-dirs, env, config, login, shell, pager, pager-bin |
| `crates/codegen/xai-dirs/src/lib.rs` | Five-branch home precedence | ✓ VERIFIED | `GrokHomeSource` + `resolve_grok_home_with_source`; behavior tests in gate |
| `crates/codegen/xai-grok-env/src/{lib,registry}.rs` | Prefix-aware env lookup + credential redaction list | ✓ VERIFIED | `resolve_env_value` (source, never value); `FIRST_PARTY_CREDENTIAL_ENV_VARS` mirrored by `scripts/evals/harness.py` (review-gate fix #5) |
| `crates/codegen/xai-grok-login/src/auth_method.rs` | Three-tier API key precedence | ✓ VERIFIED | OPEN_BUILD → DEEPSEEK_BUILD → DEEPSEEK_API_KEY → saved file; blank-value masking fixed + tested |
| `crates/codegen/xai-grok-config/src/{paths,env_overlay}.rs` | System dir + overlay fallbacks | ✓ VERIFIED | Note: plan listed exports `GROK_CONFIG_ENV`/`GROK_CONFIG_PATH_ENV`; delivered as `OPEN_BUILD_CONFIG_ENV`/`OPEN_BUILD_CONFIG_PATH_ENV` — the 08-04 codemod retired the GROK_* names as the phase goal requires (intent-preserving, not a gap) |
| `crates/codegen/xai-grok-version/src/lib.rs` + `build.rs` | `OPEN_BUILD_VERSION` with `GROK_VERSION` fallback | ✓ VERIFIED | `option_env!` both names; release.yml injects the new name |
| `crates/codegen/xai-grok-pager-bin/Cargo.toml` | `[[bin]] name = "open-build"` | ✓ VERIFIED | Package name unchanged (D2) |
| `crates/codegen/xai-grok-pager-bin/tests/branding_surface.rs` | Legacy-token gate + ACP namespace assertions | ✓ VERIFIED | Ran in the full gate (4 tests ok); pins binary name and `open-build/` outbound |
| `install.sh` / `install.ps1` / `docker/Dockerfile` / `packaging/homebrew/open-build.rb` / `.github/workflows/release.yml` | New-name distribution surface | ✓ VERIFIED | File reads + structural checkers green (80/80, 47/47, 22/22, 12/12, 7/7) |
| `scripts/rename-open-build.sh` | Codemod + check authority | ✓ VERIFIED | `--check` exit 0 (0 unprotected); `--self-test` 27/27 |

### Key Link Verification

No `must_haves.key_links` declared in the five PLANs; fallback wiring patterns verified manually:

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| brand constants | xai-dirs / env / config / login / shell / pager | `use xai_grok_brand::{…}` | ✓ WIRED | Imports + real use at every consumer checked (grep per crate) |
| `xai_session_update_method()` | storage/search_content/replay/acp_agent | `is_xai_session_update_method` classification | ✓ WIRED | 8 non-test call sites |
| `OPEN_BUILD_VERSION` | binary `--version` | release.yml → build.rs → `option_env!` | ✓ FLOWING | Observed: `open-build 0.1.0 (ebabcd4a6cae)` from the gate-built binary |
| install.sh | release assets | `open-build-<ver>-<target>.tar.gz` + `SHA256SUMS` grep patterns | ✓ WIRED | Patterns match release.yml artifact names; test-install harness 80/80 against fake releases |
| old releases | new repo | GitHub 301 redirect | ✓ FLOWING | Live-observed 301 `coruairc/deepseek-build` → `coruairc/open-build` |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
|----------|---------------|--------|--------------------|--------|
| xai-grok-version | `VERSION` | `option_env!("OPEN_BUILD_VERSION")` → `GROK_VERSION` → cargo manifest | Yes (stamp observed in `--version`) | ✓ FLOWING |
| xai-dirs | resolved home | env vars → directory existence probes | Yes (branch tests exercise each source) | ✓ FLOWING |
| release identity | binary/artifact names | Cargo `[[bin]]` → workflow packaging → installer greps | Yes (fake-release harness end-to-end) | ✓ FLOWING |

### Behavioral Spot-Checks

Full workspace gate NOT re-run (per orchestrator instruction; heavy). Gate provenance verified instead: logs exist at `/tmp/opencode/gate-08-phase-final/` (step1 3 MB, step2 601 KB, step3), step1 contains 315 `test result: ok` blocks and zero `test result: FAILED`; `branding_surface` present at log line 15948; `scripts/test-gate.expected` stamped `commit: ebabcd4a…, tree: clean, results=314 == binaries 225 + doctests 89`; `git diff ebabcd4a..HEAD` is docs/stamp-only.

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Binary carries new name + stamp | `./target/debug/open-build --version` | `open-build 0.1.0 (ebabcd4a6cae)` | ✓ PASS |
| Help header new-named | `./target/debug/open-build --help` | `open-build TUI` / `Usage: open-build …` | ✓ PASS |
| Codemod authority | `sh scripts/rename-open-build.sh --check` | exit 0; 0 unprotected (all 6 categories) | ✓ PASS |
| Codemod self-test | `sh scripts/rename-open-build.sh --self-test` | 27/27, SELF-TEST OK | ✓ PASS |
| Egress HARD+SOFT | `scripts/check-egress.sh --strict` | exit 0; HARD OK; SOFT 0 legacy hits | ✓ PASS |
| Egress negative tests | `scripts/check-egress.sh --self-test` | 14/14 SOFT-SELFTEST OK | ✓ PASS |
| Key leak scan | `scripts/key-leak-check.sh --scan docs/evidence` | PASS | ✓ PASS |
| Installer harness | `sh scripts/test-install.sh` | ALL PASS (80/80) | ✓ PASS |
| README distribution (install) | `python3 scripts/check-readme-distribution.py --stage install` | 12/12 PASS | ✓ PASS |
| README distribution (container) | `… --stage container --digest sha256:8f5c484e… --visibility public` | 7/7 PASS | ✓ PASS |
| Distribution proof | `python3 scripts/distribution-proof.py fixtures` | 47/47 PASS | ✓ PASS |
| Release workflow | `python3 scripts/check-release-workflow.py` | 22/22 PASS | ✓ PASS |
| Old-release asset reachability | `curl -sI …/coruairc/deepseek-build/releases/download/v0.0.1-rc5/install.sh` | 301 → coruairc/open-build | ✓ PASS |

### Probe Execution

No `scripts/*/tests/probe-*.sh` convention exists in this repo (find returned nothing); no probes declared in PLANs/SUMMARYs. Step 7c: not applicable.

### Requirements Coverage

All 11 IDs declared in the five plans; all claimed complete in the five SUMMARYs; none orphaned (REQUIREMENTS.md maps exactly RENAME-01..11 to Phase 8).

| Requirement | Source Plan | Status | Evidence |
|-------------|------------|--------|----------|
| RENAME-01 | 08-01 | ✓ SATISFIED | Truth 6 (brand constants + LEGACY_*) |
| RENAME-02 | 08-02, 08-03 | ✓ SATISFIED | Truth 1; release.yml/installers/test-install 80/80; check-release-workflow 22/22 |
| RENAME-03 | 08-01 | ✓ SATISFIED | Truth 8 (xai-dirs five-branch, warn-once, no move/merge) |
| RENAME-04 | 08-01 | ✓ SATISFIED | Truth 7 (`.ob` > `.deepseek` > `.grok`; writes `.ob` only); project config key prohibition untouched (key-leak PASS) |
| RENAME-05 | 08-01, 08-04 | ✓ SATISFIED | Truth 9 (env precedence, vendor key kept, values never logged) |
| RENAME-06 | 08-04 | ✓ SATISFIED | Truths 3, 10 (outbound new, inbound/persisted dual-read, branding_surface) |
| RENAME-07 | 08-02, 08-04 | ✓ SATISFIED | Truth 4 (rename --check authority, categorized commits `758e9deb..2be9e12d`, gate green, GROK_VERSION fallback, negative egress tests 14/14) |
| RENAME-08 | 08-05 | ✓ SATISFIED | Truths 5, 13 (docs renamed, disclaimer, evidence not rewritten, NOTICE files ship) |
| RENAME-09 | 08-03 | ✓ SATISFIED | Truth 11 (ob no-clobber, dsb deprecated alias, owned-links-only uninstall) |
| RENAME-10 | 08-05 | ✓ SATISFIED | Truth 12 (strict gate, audited egress-allow markers, HARD unchanged) |
| RENAME-11 | 08-02, 08-03, 08-05 | ✓ SATISFIED | Canonical `coruairc/open-build` in installer/workflow/README/formula (17 hits, 0 old URLs); live 301 redirect observed; no GHCR package rename forced |

### Anti-Patterns Found

Diff-scanned the full phase range (`6745753f..2be9e12d`, 1093 files, +13,509/−9,650):

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `xai-grok-shell/src/util/config/resolve/mcp.rs` | 5, 47, 68 | `TBD` in doc comments ("remote settings plumbing TBD") | ℹ️ Info | Pre-existing at base `6745753f` (3 occurrences verified in the parent tree); phase only renamed `GROK_MCP_*` → `OPEN_BUILD_MCP_*` inside the same sentences. Not introduced by Phase 8; no issue reference. Sweep in a later docs pass |
| `xai-grok-shell-terminal/src/output_recorder.rs` | 4 | `TODO` in module doc | ℹ️ Info | Pre-existing at base (verified); only the ACP namespace in the sentence was renamed |
| `xai-grok-shell/src/util/config/resolve/mcp.rs` | same lines | Doc comments say `~/.grok/config.toml` | ℹ️ Info | Stale path text predating the phase (config home is `~/.open-build`); `.grok` is a protected legacy token so the codemod correctly did not rewrite it. Cosmetic doc drift, worth a follow-up |

No new debt markers, no stubs, no placeholder returns, no hardcoded-empty data paths introduced. 08-05-SUMMARY's own claim "None introduced. All new literals are real behavior (dual-read seams)" matches the diff scan.

### Human Verification Required

None for Phase 8 itself — every phase-owned truth is verifiable in-tree and was verified. The four external items (published artifacts, static linters absent on host, live-key egress session, Windows install.ps1 run) are recorded in the Deferred Items table and `deferred:` frontmatter with Phase 14 evidence; they must be executed there (08-05-SUMMARY already obligates Phase 14 to run the four static tools or record them again).

### Gaps Summary

No gaps. The one naming deviation found (plan-frontmatter export names `GROK_CONFIG_ENV`/`GROK_CONFIG_PATH_ENV` delivered as `OPEN_BUILD_CONFIG_ENV`/`OPEN_BUILD_CONFIG_PATH_ENV`) is the phase's own intent (retire GROK_* names) and needs no override. The `deepseek-build/session/close` ext-router arm in `agent/handlers/session.rs:32` is the documented legacy inbound close alias (RENAME-INVENTORY M10 + allowlist line 578; standard ACP `session/close` flows through `close_session_inner`; pager-bin accepts all five spellings) — an accepted deviation, not a gap.

---

_Verified: 2026-12-15T16:29:51Z_
_Verifier: the agent (gsd-verifier)_
