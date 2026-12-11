# Phase 8: Rename Foundation + Internal GROK_* Codemod - Context

**Gathered:** 2026-12-11
**Status:** Ready for planning

<domain>
## Phase Boundary

Make `open-build` the user-visible product identity everywhere — binary, config home,
project directory, environment prefix, ACP namespace, release artifacts, installers,
container, Homebrew and documentation — while every existing user keeps their
`~/.deepseek-build` config, saved key, sessions, project `.deepseek/` directory and
`DEEPSEEK_BUILD_*` variables. Retire the internal `GROK_*` environment names in the same
phase, mechanically, with an explicit legacy/security allowlist, so every later
provider, routing and harness file is born with its final names.

In scope: the measured inventory's actionable surfaces (S1–S16, 460 actionable `GROK_*`
names), the two file renames, the compatibility read paths, the gates and the docs.
Out of scope: renaming internal `xai-grok-*` crates/packages (D2), renaming the
unshipped `npm/grok` package, rewriting historical evidence/changelogs, changing
`DEEPSEEK_API_KEY` or any vendor provider key, publishing a release or tag, and the
workspace version bump (the author/Phase 14 owns release versioning).

</domain>

<decisions>
## Implementation Decisions

These are the phase brief's locked decisions. They are applied, not re-litigated. The
reversibility rating is the planner's read of how hard the decision is to undo after this
phase ships.

### D-08-01 — Brand constants flip in one file (reversible)
`NAME=open-build`, `CONFIG_DIR_NAME=.open-build`, `PROJECT_DIR_NAME=.ob`,
`SYSTEM_CONFIG_DIR=/etc/open-build`, `ENV_PREFIX=OPEN_BUILD`,
`HOME_ENV_VAR=OPEN_BUILD_HOME`, `HEADER_PREFIX=x-open-build`,
`ACP_NAMESPACE=open-build`; legacy constants (`LEGACY_CONFIG_DIR_NAME`,
`LEGACY_PROJECT_DIR_NAMES`, `LEGACY_SYSTEM_CONFIG_DIR`, `LEGACY_ENV_PREFIX`,
`LEGACY_HOME_ENV_VAR`, `LEGACY_ACP_NAMESPACE`) are added alongside for read fallbacks.
All legacy literal lines carry a same-line `legacy-branding` marker so the codemod and
the egress gate can audit them.

### D-08-02 — Config-home precedence (reversible)
`OPEN_BUILD_HOME` > `DEEPSEEK_BUILD_HOME` (warn) > `~/.open-build` if it exists >
`~/.deepseek-build` read in place (warn once) > create `~/.open-build`. No auto-move and
no merge: `config.toml`, `credentials.json`, `auth.json`, sessions, MCP tokens and logs
stay together in the directory the user already has.

### D-08-03 — Project-dir precedence (reversible)
`.ob` > `.deepseek` > `.grok`; `.ob` wins when both exist; all writes go to `.ob`;
project config still cannot store keys.

### D-08-04 — Product env precedence (reversible)
`OPEN_BUILD_*` > `DEEPSEEK_BUILD_*` with a one-time warning. `DEEPSEEK_API_KEY` remains
the DeepSeek provider credential and is not renamed; vendor provider keys keep vendor
names. The shared lookup helpers never log a value. Precedence is implemented at the
central surfaces: `xai-grok-brand` env helpers, `xai-grok-env::{env_string,env_bool}`,
`xai-dirs` home resolution, the API-key path in `xai-grok-login`, the config overlay and
the system config directory. The renamed internal `GROK_*` knobs have **no** legacy
fallback (the roadmap states these names were never shipped in docs, `--help` or error
text), so they are renamed once and left behind.

### D-08-05 — ACP namespace (costly)
Outbound methods and capability/`_meta` keys advertise `open-build/*`. Inbound parsing
accepts `deepseek-build/*` for one release. Persisted session method strings are
dual-read: new writes use `_open-build/session/update`, replay accepts
`_deepseek-build/session/update`. `branding_surface` asserts the new namespace and keeps
an explicit legacy allowlist. This is costly to change later because persisted session
files and mixed-version clients carry the old strings.

### D-08-06 — Binary and distribution identity atomic (costly)
`[[bin]] open-build`, `default-run = "open-build"`, tarball/zip names, `SHA256SUMS`
filename patterns, `--version` greps, release workflow, `install.sh`/`install.ps1`,
container entrypoint and Homebrew formula rename together. `ob` is created only when no
real file exists; `dsb` remains a deprecated alias for one release; uninstall removes
only links it owns. The old installer keeps installing old releases because old release
assets are not touched.

### D-08-07 — Internal `GROK_*` codemod (reversible)
`GROK_` → `OPEN_BUILD_` for the 460 actionable names. Exceptions: `GROK_VERSION` →
`OPEN_BUILD_VERSION` with a one-release read fallback; `XAI_GROK_*` test probes are
renamed; `xai-grok-*` crate/package names stay (D2); license/attribution text is
untouched; `docs/evidence/` and historical handoffs/changelogs are not rewritten.
Build-time producer names and their `env!()` consumers change in the same commit.

### D-08-08 — Canonical repository identity (costly)
Repo URLs move to `coruairc/open-build`; the old URL redirects (a GitHub setting, not a
code change). GHCR tag naming moves to `open-build` without forcing a package rename. No
tag or release is published by this phase.

### D-08-09 — Documentation surface (reversible)
README, user guide, config reference and examples use `open-build`, `~/.open-build`,
`.ob` and `OPEN_BUILD_*`. The non-affiliation statement covers Open Build Service and
OpenBuild. Historical evidence and changelogs are excluded. The hand-edited
`26-config-reference.md` is reviewed, not regenerated. `docs/INTERNAL-GROK-ENV-NAMES.md`
is regenerated as a retirement/allowlist note (the old 435-name snapshot is not left as
the live inventory) and its index references are updated.

### D-08-10 — Gates stay green (reversible)
`branding_surface`, `check-egress.sh --strict` (legacy product tokens allowed only on
the codemod's audited line markers — `egress-allow:`, `legacy-branding`, the persisted
`_deepseek-build` seam, the credential aliases and the env-scrub forms),
`key-leak-check.sh`, `test-install.sh`, `actionlint`, `shellcheck`, `test-gate.sh` and
the `config_docs` step stay green. `scripts/test-gate.expected` is refreshed only on a
fully green run (F3).

### D-08-11 — Codemod execution model (reversible)
Use `scripts/rename-open-build.sh` with `--check`/`--dry-run` first. The script is
all-or-nothing, so it runs **once** from a clean tree and its output is committed by
category; it is never re-run to fake category independence. Never `git add -A`. Re-run
`--check` against this phase's own base and refresh counts: the inventory is pinned to
`631ea3ca`, and Phase 7 lands files concurrently.

### Claude's Discretion
- Exact helper names and signatures in `xai-grok-brand` (plans propose
  `env_var_os_with_source`, `acp_method`, `is_xai_session_update_method`).
- The warn-once mechanism (process-wide set keyed by variable name or source).
- Which test file hosts each precedence matrix (plans keep them in the owning crate).
- Whether the Homebrew `dsb` alias is a second `install_symlink` line or a post-install
  hook; the behavioral requirement is one-release deprecation and no clobber.

</decisions>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/codegen/xai-grok-brand/src/lib.rs` is already the single source of truth for
  `NAME`, `CONFIG_DIR_NAME`, `PROJECT_DIR_NAME`, `SYSTEM_CONFIG_DIR`, `ENV_PREFIX`,
  `HOME_ENV_VAR`, `HEADER_PREFIX`, `env_var()` and `project_dir_names()`. It has no
  dependencies, so it can host the new constants and a dependency-free env helper.
- `crates/codegen/xai-dirs/src/lib.rs` already resolves the home directory with a
  `GrokHomeSource` enum and a `legacy_home_env_is_ignored` test. Its pure
  `resolve_grok_home_from` helper is the test seam for the five-branch precedence.
- `crates/codegen/xai-grok-env/src/registry.rs` owns `env_bool`, `env_string` and
  `FIRST_PARTY_CREDENTIAL_ENV_VARS`. The registry is excluded from the codemod, so old
  names are preserved and new names are added by hand.
- `crates/codegen/xai-grok-login/src/auth_method.rs` owns the API-key constants and the
  env > saved-file precedence. It is the single auth choke point.
- `crates/codegen/xai-grok-config/src/{env_overlay.rs,paths.rs}` own the overlay env
  names and the system config directory.
- `crates/codegen/xai-grok-pager/src/acp/mod.rs` has one central
  `is_session_update_ext_method` predicate shared by TUI, headless and the session-load
  barrier — the natural dual-read choke point for inbound ACP updates.
- `crates/codegen/xai-grok-shell/src/session/storage/mod.rs` and `session/export.rs` hold
  the persisted `_deepseek-build/session/update` constants; `agent/mvp_agent/replay.rs`,
  `acp_agent.rs` and `session/helpers/replay.rs` are the persist/replay comparison sites.
- `scripts/rename-open-build.sh` implements the full mapping M1–M8, the path exclusions
  and the line allowlist. It is dry-run by default, `--check` is the gate, and `--write`
  refuses a dirty tree.
- `scripts/test-install.sh` is a local fake-release harness (58 assertions) with
  no-clobber, uninstall-ownership and rerun-update cases already modeled for `dsb`.
- `scripts/check-egress.sh` already supports an auditable `egress-allow: <reason>`
  marker on a scanned line; `scripts/test-gate.sh` and `branding_surface` are the other
  gates the rename must keep green.

### Established Patterns
- Branding is resolved through constants, never re-typed literals; `branding_surface`
  pins the binary artifact name to `xai_grok_brand::NAME`.
- Legacy compatibility is a read-only fallback plus a warn-once, never an automatic
  move or merge (the `.grok` project-dir fallback and `GROK_HOME`-ignored test are the
  precedent).
- Feature/config env reads go through `xai_grok_env::{env_string,env_bool}` (27 files),
  so one helper change gives precedence to the whole config surface.
- Every category needs its own buildable commit: build/CI first, then foundation, then
  runtime per crate, then tests/scripts, then docs, then gates.

### Integration Points
- `xai-grok-brand` constants feed `xai-dirs`, `xai-grok-config`, `xai-grok-sampler`
  headers, `xai-grok-pager-bin` identity and every user-visible string.
- `xai-grok-pager-bin/Cargo.toml` `[[bin]] name` controls `CARGO_BIN_EXE_*`, the
  branding/version tests and the release workflow artifact path.
- `OPEN_BUILD_VERSION` (was `GROK_VERSION`) is the release stamp read by
  `xai-grok-version`, `xai-grok-pager-bin/build.rs` and the two folder-trust readers.
- The ACP namespace is spread across ~324 Rust files as quoted literals; the codemod
  rewrites outbound literals, while dual-read is implemented at the small set of
  comparison sites listed above.
- Release/installer/container/Homebrew names are consumed by `actionlint`,
  `shellcheck`, `scripts/check-release-workflow.py`,
  `scripts/check-homebrew-formula.py`, `scripts/test-install.sh` and
  `scripts/test-gate.sh`.

</code_context>

<specifics>
## Specific Ideas

- **Run the codemod once.** `scripts/rename-open-build.sh --write` runs in 08-02 from a
  clean tree after the 08-01 foundation commit. Its output covers the whole tree; each
  later plan stages only its category with explicit `git add -- <paths>` and leaves the
  rest in the working tree. Re-running `--write` is unnecessary; if it happens with a
  dirty tree it must use `--allow-dirty` and should still process zero files.
- **Marker convention.** Every Rust/TOML line that intentionally keeps
  `deepseek-build` or `DEEPSEEK_BUILD_*` after the codemod carries a trailing
  `// egress-allow: legacy-branding <specific reason>` (TOML uses `#`). The marker both
  protects the line from the script's `PROTECT_RE` and satisfies the RENAME-10 egress
  allowlist. Legacy `.deepseek` project-dir lines use `legacy-branding` for the script
  even though the egress scan does not flag them.
- **Baseline refresh is mandatory.** The inventory is pinned to `631ea3ca`; Phase 7
  lands restored files while this plan is written. 08-02 Task 1 re-runs `--check` and
  `--dry-run` against the phase's own base and records the refreshed counts before
  `--write`.
- **Historical surfaces are measurement-only.** `.planning/**`, `docs/evidence/**`,
  changelogs, handoffs, license/attribution files, `npm/grok/**` and the old
  `INTERNAL-GROK-ENV-NAMES.md` snapshot are not rewritten. The last one is regenerated
  as a retirement note; the npm package and `THIRD_PARTY_NOTICES.md` are left untouched
  (Appendix B4/B5 defaults).
- **No release action in this phase.** The throwaway-tag release dry run needs a push
  and user approval; Phase 8 verifies the workflow statically (`actionlint`,
  `check-release-workflow.py`) and behaviorally through the fake-release installer
  harness. Phase 14 owns the live dry run.
- **No version bump.** The workspace stays at `0.1.0`; the `v0.2.0` version is a release
  decision for the author/Phase 14. `version_paths.rs` keeps its 0.1.0 assertion.
- **Sequential waves, one working tree.** Parallelization is false for the phase. Every
  wave depends on the previous one because the codemod's dirty tree is carried forward
  intentionally.

</specifics>

<deferred>
## Deferred Ideas

- Renaming `xai-grok-*` crates/packages (D2/O4) — later milestone.
- Renaming the unshipped `npm/grok` (`@xai-official/grok`) package — product decision,
  not a codemod; left untouched.
- Updating `crates/codegen/xai-grok-tools/THIRD_PARTY_NOTICES.md` prose — attribution
  remains verbatim; the build-override names in the notice are historical.
- Renaming `xai:grok-build:conversation-group:` — internal cache-affinity namespace;
  changing it only loses warm-cache affinity, so it stays (Appendix B8 default).
- A live throwaway-tag release dry run and any tag/release publication — Phase 14 and
  the author.
- A `open-build migrate` copy command for the legacy config home — explicitly not
  required; no auto-move.
- A full per-knob legacy fallback for every renamed internal env var — the 460
  actionable `GROK_*` names were never shipped user-facing; precedence applies to the
  documented/product surfaces named in D-08-04.

</deferred>
