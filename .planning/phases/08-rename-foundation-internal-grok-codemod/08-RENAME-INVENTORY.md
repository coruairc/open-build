# Phase 8 — Rename Foundation + Internal GROK_* Codemod: Rename Inventory

**Prepared:** 2026-12-11
**Status:** prepared, not executed. No `--write` run has been performed.
**Pinned baseline:** `631ea3ca68a020c169072d107d5ce382030e9e1f` (branch `open-build`,
`docs(phase-7): add validation strategy`, committed 2026-12-11 21:24 +0100).
**Companion script:** [`scripts/rename-open-build.sh`](../../../scripts/rename-open-build.sh)

> **Baseline drift.** Phase 7 work was landing concurrently while this inventory
> was prepared. At task start `HEAD` was the pinned commit above; during
> preparation `258570cb` (restore Messages wire module) and `84801512`
> (restore Messages/Responses converters) landed, plus their planning commits.
> Every count in this file is measured with `git grep` against the pinned
> commit, never against the moving working tree. The only measured drift in
> rename surfaces between the pin and `84801512` was
> `DEEPSEEK_BUILD` 2188 → 2198 occurrences and 432 → 435 files (restored
> Messages code and plan text); every other headline count is unchanged.
> **Phase 8 must re-run `scripts/rename-open-build.sh --check` against its own
> base and refresh these counts before executing the codemod.**

This inventory covers RENAME-01 … RENAME-11. It is the requirement source for
the codemod's mapping, exclusions and commit categories; the mapping in §11 is
the executable contract. If this file and the task/plan disagree later, the
task file wins and this inventory is amended, not silently stretched.

---

## 1. How the counts were produced

All counts are **occurrences** (one per regex match) and **files** (distinct
paths), not matching lines, unless a table says "lines". The repository was
never modified to produce them.

```sh
BASE=631ea3ca68a020c169072d107d5ce382030e9e1f

# Product literal (also covers .deepseek-build, deepseek-build/ ACP methods,
# tarball names, URLs, Homebrew formula text and file names in text)
git grep -o 'deepseek-build' "$BASE" | wc -l
git grep -l 'deepseek-build' "$BASE" | wc -l

# Title / Camel / snake variants
git grep -o 'DeepSeek Build'   "$BASE" | wc -l
git grep -o 'DeepseekBuild'    "$BASE" | wc -l
git grep -o 'deepseek_build'   "$BASE" | wc -l

# Product env prefix; 2186 of 2188 have the trailing underscore
git grep -o -E 'DEEPSEEK_BUILD'  "$BASE" | wc -l
git grep -o -E 'DEEPSEEK_BUILD_' "$BASE" | wc -l

# Config home (leading dot kept by the product-literal rewrite)
git grep -o '\.deepseek-build' "$BASE" | wc -l

# Project-scoped dir, boundary-safe: excludes .deepseek-build, .deepseek.com,
# deepseek-v4-pro and any other longer token
git grep -o -E '\.deepseek([^A-Za-z0-9_.-]|$)' "$BASE" | wc -l

# ACP namespace, quoted (the literal form used in code/comments), and the
# persisted-session underscore form
git grep -o -E '["'"'"'`]deepseek-build/[a-z_]' "$BASE" | wc -l
git grep -o -E '["'"'"'`]_deepseek-build/[a-z_]' "$BASE" | wc -l
git grep -o '_deepseek-build' "$BASE" | wc -l

# Internal GROK_* names (the snapshot's methodology: uppercase run after GROK_)
git grep -o -E 'GROK_[A-Z0-9_]+' "$BASE" > /tmp/grok.txt
wc -l < /tmp/grok.txt
sed 's/^[^:]*://' /tmp/grok.txt | sort -u | wc -l
cut -d: -f1 /tmp/grok.txt | sort -u | wc -l

# GROK_VERSION, the release-stamp exception
git grep -o 'GROK_VERSION' "$BASE" | wc -l
git grep -l 'GROK_VERSION' "$BASE" | wc -l

# Repo / GHCR / Homebrew names
git grep -o 'coruairc/deepseek-build' "$BASE" | wc -l
git grep -o -E 'ghcr\.io/[A-Za-z0-9_./${}-]*deepseek-build' "$BASE" | wc -l
git grep -o 'homebrew-deepseek-build' "$BASE" | wc -l

# Short alias, word-bounded (branch names dsb/* are historical and stay)
git grep -o -E '(^|[^A-Za-z0-9_-])dsb([^A-Za-z0-9_-]|$)' "$BASE" | wc -l

# Guard tokens that must NOT be renamed
git grep -o 'DEEPSEEK_API_KEY' "$BASE" | wc -l
git grep -o 'api\.deepseek\.com' "$BASE" | wc -l
```

Per-area and per-crate breakdowns were produced with a read-only classifier
that maps every matching path to exactly one bucket before counting:

| Bucket | Path rule |
|---|---|
| `build-ci-workflows` | `.github/`, `.cargo/`, `.config/`, `docker/`, `packaging/`, root `Cargo.toml`/`Cargo.lock`/`rust-toolchain.toml`/`deny.toml`/`clippy.toml`, `Dockerfile*`, `install.sh`, `install.ps1` |
| `scripts-evals` | `scripts/**` |
| `docs-user-guide` | `README.md`, `TESTING.md`, `SECURITY.md`, `docs/**` except evidence/historical, `crates/codegen/xai-grok-pager/docs/**` |
| `runtime:<crate>` | `crates/{codegen,common}/<crate>/**` and `prod/**`, excluding test paths |
| `tests:<crate>` | path contains `/tests/`, `/fixtures/`, `/snapshots/`, `/testdata/`; basename starts `test_` or ends `_test.rs`/`_tests.rs`/`tests.rs`, contains `test_support`; or crate is `xai-grok-test-support` / `xai-grok-pager-pty-harness` |
| `evidence` | `docs/evidence/**` |
| `planning-history` | `.planning/**`, `AGENTS.md`, `DECISIONS.md`, `PLAN.md`, `KNOWN-ISSUES.md`, `CHANGELOG.md`, `HANDOFF-*.md`, `docs/DROPPED-TESTS.md`, `docs/TUNING.md`, `docs/acceptance-2026-11-26.md`, `docs/INTERNAL-GROK-ENV-NAMES.md` |
| `excluded-license` | `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`, `crates/codegen/xai-grok-tools/THIRD_PARTY_NOTICES.md`, `docs/LICENSE-AUDIT.md`, `docs/license-deny-report.txt` |
| `excluded-npm` | `crates/codegen/xai-grok-pager/npm/**` |

Crate `Cargo.toml` descriptions are counted with their crate (they are changed
in the per-crate commit), not with `build-ci-workflows`.

---

## 2. Surface summary (pinned baseline)

| # | Surface | Occurrences | Files | Rewrite |
|---|---|---:|---:|---|
| S1 | Product literal `deepseek-build` | **5,634** | **861** | `open-build` |
| S1a | Title case `DeepSeek Build` | 4 | 4 | `Open Build` |
| S1b | Camel case `DeepseekBuild` | 9 | 8 | `OpenBuild` |
| S1c | Snake case `deepseek_build` | 2 | 2 | `open_build` |
| S2 | Product env prefix `DEEPSEEK_BUILD` | **2,188** | **432** | `OPEN_BUILD` |
| S2a | …with trailing underscore `DEEPSEEK_BUILD_` | 2,186 | 432 | `OPEN_BUILD_` |
| S3 | Config home `.deepseek-build` | **344** | **93** | `.open-build` (via S1) |
| S4 | Project dir `.deepseek` (boundary) | **260** | **62** | `.ob` |
| S5 | ACP outbound namespace, quoted `deepseek-build/<method>` | **1,725** | **288** | `open-build/<method>` (via S1) |
| S5a | Distinct quoted ACP method/key strings | 280 | — | — |
| S6 | Persisted-session namespace `_deepseek-build/` | **91** | **32** | dual-read; see §12 |
| S6a | …quoted `_deepseek-build/<method>` | 81 | 25 | dual-read; see §12 |
| S7 | Internal `GROK_*` names | **2,250** | **381** | `OPEN_BUILD_*`, with allowlist |
| S7a | …distinct names | **475** | — | — |
| S7b | …actionable (excl. evidence/planning/notices/npm) | 1,589 | 334 | 460 distinct names |
| S8 | `GROK_VERSION` | **93** | **27** | atomic exception; see §11 M9 |
| S8a | …actionable | 33 | 10 | atomic exception |
| S9 | `dsb` alias, word-bounded | 210 | 46 | **not a global rename**; installer work |
| S10 | Repo URL `coruairc/deepseek-build` | 211 | 82 | `coruairc/open-build` (via S1) |
| S11 | GHCR `ghcr.io/<owner>/deepseek-build` | 47 | 28 | `.../open-build` (via S1) |
| S12 | Homebrew tap `homebrew-deepseek-build` | 22 | 6 | `homebrew-open-build` (via S1) |
| S13 | Homebrew formula file | 1 path | 1 | `git mv` to `open-build.rb` |
| S14 | Product-named user-guide file | 1 path | 1 | `git mv` to `27-open-build-clone.md` |
| S15 | Binary manifest `[[bin]] name` / `default-run` | 2 values | 1 file | `open-build` |
| S16 | `CARGO_BIN_EXE_deepseek-build` (Cargo-generated) | 8 | 7 | follows S15; update test fallbacks |
| G1 | `DEEPSEEK_API_KEY` — **MUST STAY** | 293 | 120 | none |
| G2 | `api.deepseek.com` — **MUST STAY** | 387 | 137 | none |
| G3 | `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, other vendor keys | — | — | none (not matched by any mapping) |

The full distinct-name count for `DEEPSEEK_BUILD_*` is **154** names; the top
names are `DEEPSEEK_BUILD_HOME` (560), `DEEPSEEK_BUILD_AGENT_DASHBOARD` (188),
`DEEPSEEK_BUILD_API_KEY` (136), `DEEPSEEK_BUILD_FOLDER_TRUST` (58),
`DEEPSEEK_BUILD_APPEARANCE` (54), `DEEPSEEK_BUILD_AGENT` (53),
`DEEPSEEK_BUILD_MEMORY` (44), `DEEPSEEK_BUILD_CONFIG` (42),
`DEEPSEEK_BUILD_SESSION_ID` (35). The codemod is prefix-based; the per-name
list is not an input.

---

## 3. Category matrix

Occurrences / files. `runtime` and `tests` are subtotals; the per-crate split is
in §4. "Actionable" means everything except `evidence`, `planning-history`,
`excluded-license`, `excluded-npm`.

| Surface | build/CI | scripts/evals | docs/user-guide | runtime | tests | evidence | planning | license | npm | Total |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `deepseek-build` | 167 / 8 | 139 / 19 | 1,026 / 45 | 2,250 / 476 | 989 / 143 | 353 / 80 | 705 / 87 | 5 / 3 | 0 | 5,634 / 861 |
| `DEEPSEEK_BUILD` | 3 / 1 | 24 / 7 | 260 / 30 | 943 / 205 | 744 / 127 | 18 / 13 | 196 / 49 | 0 | 0 | 2,188 / 432 |
| `GROK_*` | 9 / 2 | 5 / 2 | 3 / 1 | 1,115 / 213 | 457 / 116 | 13 / 5 | 616 / 37 | 3 / 1 | 29 / 4 | 2,250 / 381 |
| `.deepseek-build` | 3 / 1 | 6 / 4 | 198 / 30 | 51 / 21 | 5 / 2 | 10 / 4 | 71 / 31 | 0 | 0 | 344 / 93 |
| `.deepseek` (project) | 0 | 0 | 73 / 11 | 65 / 19 | 45 / 4 | 0 | 77 / 28 | 0 | 0 | 260 / 62 |
| `_deepseek-build` | 0 | 0 | 0 | 25 / 15 | 60 / 13 | 0 | 6 / 4 | 0 | 0 | 91 / 32 |
| `GROK_VERSION` | 7 / 1 | 2 / 1 | 3 / 1 | 13 / 6 | 8 / 1 | 0 | 60 / 17 | 0 | 0 | 93 / 27 |
| `DeepSeek Build` | 0 | 0 | 0 | 4 / 4 | 0 | 0 | 0 | 0 | 0 | 4 / 4 |
| `DeepseekBuild` | 1 / 1 | 2 / 1 | 0 | 0 | 0 | 4 / 4 | 2 / 2 | 0 | 0 | 9 / 8 |
| `deepseek_build` | 0 | 0 | 0 | 1 / 1 | 0 | 1 / 1 | 0 | 0 | 0 | 2 / 2 |
| `dsb` word | 20 / 5 | 59 / 3 | 21 / 4 | 1 / 1 | 0 | 14 / 8 | 93 / 24 | 2 / 1 | 0 | 210 / 46 |
| `coruairc/deepseek-build` | 11 / 5 | 7 / 5 | 33 / 7 | 1 / 1 | 0 | 86 / 38 | 73 / 26 | 0 | 0 | 211 / 82 |
| quoted ACP `deepseek-build/` | 0 | 0 | 20 / 5 | 1,150 / 212 | 552 / 68 | 0 | 3 / 3 | 0 | 0 | 1,725 / 288 |
| quoted ACP `_deepseek-build/` | 0 | 0 | 0 | 24 / 14 | 56 / 10 | 0 | 1 / 1 | 0 | 0 | 81 / 25 |

**Actionable totals** (subtract evidence + planning + license + npm):

| Surface | Actionable occurrences | Actionable files |
|---|---:|---:|
| `deepseek-build` | 4,571 | 691 |
| `DEEPSEEK_BUILD` | 1,974 | 370 |
| `GROK_*` | 1,589 | 334 |
| `.deepseek-build` | 263 | 58 |
| `.deepseek` (project) | 183 | 34 |
| `_deepseek-build` | 85 | 28 |
| `GROK_VERSION` | 33 | 10 |
| quoted ACP `deepseek-build/` | 1,722 | 285 |

`planning-history` includes `docs/INTERNAL-GROK-ENV-NAMES.md`: the 435-name
snapshot itself accounts for 435 of the 616 `GROK_*` occurrences (the other
181 are spread over `.planning/**`, handoffs and historical audit docs in the
37 planning files). That document is excluded from the codemod and must be
regenerated or archived by Phase 8 (§12).

---

## 4. Runtime and tests, per crate (commit units)

`rt / test` = occurrences in runtime files / test files; `(Nf)` = distinct
files. "dirs" combines `.deepseek-build` and `.deepseek` (project dir).
"persisted" is `_deepseek-build`.

| Crate | `deepseek-build` rt / test | `DEEPSEEK_BUILD` rt / test | `GROK_*` rt / test | dirs rt / test | persisted rt / test |
|---|---:|---:|---:|---:|---:|
| model-api-types | 7 (4f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-acp-lib | 3 (3f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-agent-lifecycle | 3 (3f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-chat-state | 1 (1f) / 1 (1f) | 1 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-crash-handler | 1 (1f) / 0 | 1 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-dirs | 11 (2f) / 0 | 9 (2f) / 0 | 5 (1f) / 0 | 10 (2f) / 0 | 0 / 0 |
| xai-fast-worktree | 5 (4f) / 0 | 19 (3f) / 5 (2f) | 7 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-fsnotify | 0 / 0 | 0 / 0 | 13 (6f) / 4 (1f) | 0 / 0 | 0 / 0 |
| xai-gix-status | 0 / 0 | 0 / 0 | 2 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-agent | 24 (12f) / 0 | 24 (8f) / 0 | 4 (3f) / 0 | 14 (4f) / 0 | 0 / 0 |
| xai-grok-auth | 1 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-brand | 8 (1f) / 0 | 7 (1f) / 0 | 0 / 0 | 7 (1f) / 0 | 0 / 0 |
| xai-grok-compaction | 53 (23f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-config | 16 (6f) / 4 (2f) | 111 (18f) / 2 (2f) | 49 (11f) / 9 (3f) | 5 (1f) / 7 (1f) | 0 / 0 |
| xai-grok-config-types | 0 / 0 | 28 (4f) / 22 (1f) | 4 (3f) / 0 | 2 (1f) / 0 | 0 / 0 |
| xai-grok-dashboard-store | 0 / 0 | 1 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-env | 0 / 0 | 5 (2f) / 0 | 10 (2f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-external-agent-migration | 1 (1f) / 0 | 0 / 0 | 0 / 0 | 1 (1f) / 0 | 0 / 0 |
| xai-grok-extra-ca | 0 / 0 | 0 / 0 | 8 (2f) / 8 (5f) | 0 / 0 | 0 / 0 |
| xai-grok-file-lock | 0 / 0 | 0 / 0 | 3 (2f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-hooks | 8 (4f) / 0 | 33 (5f) / 18 (1f) | 42 (4f) / 4 (1f) | 3 (1f) / 0 | 0 / 0 |
| xai-grok-http | 15 (1f) / 0 | 3 (1f) / 0 | 1 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-lifecycle | 0 / 0 | 0 / 0 | 5 (1f) / 5 (1f) | 0 / 0 | 0 / 0 |
| xai-grok-login | 13 (6f) / 0 | 26 (6f) / 3 (1f) | 55 (12f) / 22 (4f) | 0 / 0 | 0 / 0 |
| xai-grok-markdown-core | 8 (2f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-mcp | 34 (6f) / 0 | 14 (3f) / 2 (1f) | 8 (3f) / 2 (1f) | 0 / 0 | 0 / 0 |
| xai-grok-memory | 5 (5f) / 2 (1f) | 3 (2f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-models | 0 / 0 | 3 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| **xai-grok-pager** | **866 (136f) / 456 (53f)** | **157 (34f) / 236 (18f)** | **164 (30f) / 10 (5f)** | 17 (5f) / 3 (1f) | 1 (1f) / 2 (1f) |
| xai-grok-pager-bin | 40 (2f) / 20 (3f) | 15 (1f) / 6 (2f) | 26 (2f) / 13 (3f) | 2 (1f) / 0 | 3 (1f) / 2 (2f) |
| xai-grok-pager-diff | 2 (2f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-pager-minimal | 5 (3f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-pager-pty-harness | 0 / 14 (12f) | 0 / 98 (42f) | 0 / 105 (50f) | 0 / 0 | 0 / 2 (1f) |
| xai-grok-pager-render | 15 (6f) / 0 | 86 (12f) / 7 (1f) | 26 (6f) / 1 (1f) | 7 (1f) / 0 | 0 / 0 |
| xai-grok-permission-rules | 9 (5f) / 0 | 13 (4f) / 16 (4f) | 4 (2f) / 2 (1f) | 3 (1f) / 0 | 0 / 0 |
| xai-grok-plugin-marketplace | 1 (1f) / 0 | 8 (1f) / 0 | 2 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-sampler | 33 (3f) / 0 | 3 (1f) / 2 (2f) | 6 (2f) / 3 (2f) | 0 / 0 | 0 / 0 |
| xai-grok-sampling-types | 12 (3f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-sandbox | 10 (8f) / 0 | 8 (4f) / 16 (5f) | 3 (3f) / 17 (2f) | 5 (2f) / 1 (1f) | 0 / 0 |
| xai-grok-secrets | 3 (2f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-session-search | 0 / 0 | 2 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-shared | 1 (1f) / 0 | 7 (2f) / 0 | 4 (2f) / 0 | 0 / 0 | 0 / 0 |
| **xai-grok-shell** | **855 (143f) / 406 (37f)** | **241 (49f) / 250 (34f)** | **230 (67f) / 174 (18f)** | 25 (9f) / 2 (1f) | 21 (13f) / 53 (8f) |
| xai-grok-shell-base | 1 (1f) / 0 | 9 (2f) / 0 | 14 (2f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-shell-session-support | 4 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-shell-terminal | 5 (5f) / 0 | 1 (1f) / 0 | 1 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-status-line | 2 (2f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-telemetry | 26 (8f) / 0 | 13 (4f) / 2 (2f) | 38 (10f) / 2 (2f) | 0 / 0 | 0 / 0 |
| xai-grok-test-support | 0 / 64 (21f) | 0 / 45 (4f) | 0 / 58 (10f) | 0 / 0 | 0 / 1 (1f) |
| xai-grok-tools | 43 (20f) / 0 | 33 (11f) / 1 (1f) | 139 (12f) / 14 (4f) | 9 (5f) / 0 | 0 / 0 |
| xai-grok-tools-api | 2 (2f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-grok-version | 0 / 0 | 0 / 0 | 5 (2f) / 0 | 0 / 0 | 0 / 0 |
| **xai-grok-workspace** | **59 (20f) / 22 (13f)** | **45 (13f) / 13 (4f)** | **227 (12f) / 4 (2f)** | 6 (3f) / 37 (2f) | 0 / 0 |
| xai-grok-workspace-daemon | 0 / 0 | 1 (1f) / 0 | 2 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-grok-workspace-types | 9 (5f) / 0 | 1 (1f) / 0 | 4 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-hooks-plugins-types | 13 (1f) / 0 | 1 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-prompt-queue | 1 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-sqlite-journal | 0 / 0 | 7 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-test-utils | 0 / 0 | 0 / 0 | 1 (1f) / 0 | 0 / 0 | 0 / 0 |
| xai-tool-protocol | 10 (5f) / 0 | 1 (1f) / 0 | 2 (2f) / 0 | 0 / 0 | 0 / 0 |
| xai-tool-runtime | 4 (2f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-tool-types | 1 (1f) / 0 | 3 (1f) / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| xai-tty-utils | 1 (1f) / 0 | 0 / 0 | 1 (1f) / 0 | 0 / 0 | 0 / 0 |

Largest single files (pinned):

- `crates/codegen/xai-grok-workspace/src/status_config.rs` — 161 `GROK_*`
  occurrences (runtime-tunable `GROK_WORKSPACE_*` table). One file, one
  mechanical pass, but review it: it is the densest env surface in the tree.
- `crates/codegen/xai-grok-shell/src/agent/config_tests.rs` — 86 `GROK_*`
  and 250 `DEEPSEEK_BUILD` occurrences; test-only.
- `crates/codegen/xai-grok-shell/src/agent/config.rs` — 24 `GROK_*` live
  readers.
- `crates/codegen/xai-grok-pager/npm/grok/**` — 29 `GROK_*` occurrences,
  excluded (unshipped upstream `@xai-official/grok` package).
- `crates/codegen/xai-grok-tools/build.rs` — 28 build-time overrides plus the
  `cargo:rustc-env` handshake consumed by `embedded_search_tools.rs` and
  `ripgrep.rs`; commit those files together.

---

## 5. Build / CI / workflows

Product literal occurrences by file (occurrences; `-c` was matching lines):

| File | `deepseek-build` occ | Notes |
|---|---:|---|
| `.github/workflows/release.yml` | 64 | binary smoke greps, tarball names, README.txt, source URL, artifact names, GHCR image name `ghcr.io/${{ github.repository_owner }}/deepseek-build` (3 refs) |
| `install.sh` | 30 | `REPO`, asset grep, binary install/uninstall, `dsb` symlink, help |
| `packaging/homebrew/README.md` | 23 | tap repo `homebrew-deepseek-build`, formula path, install commands |
| `install.ps1` | 15 | Windows zip/binary name, `dsb.cmd` shim |
| `docker/Dockerfile.localtest` | 12 | image tag, doc dir, binary copy, `dsb` link, ENTRYPOINT |
| `packaging/homebrew/deepseek-build.rb` | 11 | class, URLs, `bin.install`, `dsb` symlink, test |
| `docker/Dockerfile` | 11 | image/entrypoint semantics |
| `deny.toml` | 1 | comment |

Build-time `GROK_*` rows:

| File | Surface | Count |
|---|---|---:|
| `.github/workflows/release.yml` | `GROK_VERSION` stamp (3 build jobs) | 7 |
| `clippy.toml` | `GROK_EXTRA_CA_BUNDLE` in lint reasons | 2 |
| `crates/codegen/xai-grok-shell/build.rs` | `GROK_SHELL_BUNDLE_RG_PATH`, `GROK_SHELL_RG_DOWNLOAD_BASE` inputs; `GROK_SHELL_RG_VER/GEN_DIR/TARGET` `rustc-env` outputs | 16 |
| `crates/codegen/xai-grok-tools/build.rs` | `GROK_TOOLS_BUNDLE_*` inputs; `GROK_TOOLS_*_VER/TARGET/SHA256` `rustc-env` outputs | 28 |
| `crates/codegen/xai-grok-version/{build.rs,src/lib.rs}` | `GROK_VERSION` compile-time read | 4 |
| `crates/codegen/xai-grok-pager-bin/build.rs` | `GROK_VERSION` compile-time read + commit stamp | 2 |
| `crates/codegen/xai-grok-{extra-ca,mcp}/Cargo.toml` | descriptions/comments naming `GROK_*` | 1 each |

Binary / release / installer / container / Homebrew name surfaces (exact
tokens, pinned baseline):

| Surface | Token | Occurrences | Files |
|---|---|---:|---:|
| Built artifact path | `target/release-dist/deepseek-build` | 9 | 1 |
| Windows binary | `deepseek-build.exe` | 22 | 4 |
| Unix tarball | `deepseek-build-${RELEASE_VERSION}-${RT}.tar.gz` | 8 | 1 |
| Tarball glob | `deepseek-build-*.tar.gz` | 6 | 2 |
| Windows zip glob | `deepseek-build-*.zip` | 7 | 2 |
| Binary manifest | `[[bin]] name` + `default-run` | 2 | 1 |
| Cargo-generated test env | `CARGO_BIN_EXE_deepseek-build` | 8 | 7 |
| Homebrew install/symlink/test | `bin.install "deepseek-build"`, `install_symlink ... "dsb"` | 2 | 1 |
| Homebrew checker | regexes for the same two lines | 4 | 1 |
| Homebrew pinned URLs | `.../deepseek-build-0.1.0-proof1-<target>.tar.gz` | 2 | 1 |
| GHCR image | `ghcr.io/${{ github.repository_owner }}/deepseek-build` | 3 refs in release.yml; 47 total incl. docs/evidence | 28 |
| Repo owner/name | `coruairc/deepseek-build` | 211 | 82 |
| Tap repo | `coruairc/homebrew-deepseek-build` | 22 | 6 |

`SHA256SUMS` itself is repo-neutral; the installer and workflow match its
entries by the `deepseek-build-*` filename prefix, so M1 updates the prefix
without changing the checksum algorithm.

Release coupling that must change in one commit (`GROK_VERSION`):
`.github/workflows/release.yml` (7), `xai-grok-version/src/lib.rs` (3),
`xai-grok-version/build.rs` (1), `xai-grok-pager-bin/build.rs` (2),
`xai-grok-pager-bin/tests/version_paths.rs` (8), four runtime `option_env!`
readers (`xai-grok-permission-rules`, `xai-grok-shell`, `xai-grok-workspace`)
and `scripts/check-release-workflow.py` (2).

---

## 6. Scripts / evals

Product literal occurrences by file:

| File | `deepseek-build` occ |
|---|---:|
| `scripts/test-install.sh` | 33 |
| `scripts/distribution-proof.py` | 26 |
| `scripts/test-install.ps1` | 15 |
| `scripts/prove-install.sh` | 13 |
| `scripts/check-release-workflow.py` | 13 |
| `scripts/check-homebrew-formula.py` | 10 |
| `scripts/evals/harness.py` | 5 |
| `scripts/egress-check.sh` | 4 (excluded; manual) |
| `scripts/smoke-test.sh` | 3 |
| `scripts/sandbox-run.sh` | 3 |
| `scripts/evals/README.md` | 3 |
| `scripts/test-guard-image-tags.sh` | 2 |
| `scripts/key-leak-check.sh` | 2 |
| `scripts/evals/run-baseline.sh` | 2 |
| `scripts/line_loop.py` | 1 |
| `scripts/guard-image-tags.sh` | 1 |
| `scripts/evals/experiment.py` | 1 |
| `scripts/check-readme-distribution.py` | 1 |
| `scripts/check-egress.sh` | 1 (excluded; RENAME-10 manual) |

`scripts/` also carries 5 `GROK_*` occurrences and 24 `DEEPSEEK_BUILD`
occurrences (`distribution-proof.py` uses `DEEPSEEK_BUILD_HOME` in probe
commands; `test-gate.sh` unsets `DEEPSEEK_BUILD_API_KEY`; `egress-check.sh`
resolves the key from `DEEPSEEK_API_KEY`/`DEEPSEEK_BUILD_API_KEY`).

---

## 7. Docs / user guide

Totals: 1,026 `deepseek-build`, 260 `DEEPSEEK_BUILD`, 3 `GROK_*`, 198
`.deepseek-build`, 73 `.deepseek` occurrences in 45 files. This is the batch
that RENAME-08 requires to read as `open-build`, `~/.open-build`, `.ob`,
`OPEN_BUILD_*`.

Largest docs files (`deepseek-build` occurrences):

| File | Occ |
|---|---:|
| `crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md` | 67 |
| `crates/codegen/xai-grok-pager/docs/user-guide/07-mcp-servers.md` | 67 |
| `crates/codegen/xai-grok-pager/docs/user-guide/17-sessions.md` | 64 |
| `docs/install.md` | 58 |
| `crates/codegen/xai-grok-pager/docs/user-guide/08-skills.md` | 53 |
| `crates/codegen/xai-grok-pager/docs/user-guide/05-configuration.md` | 52 |
| `crates/codegen/xai-grok-pager/docs/user-guide/13-memory.md` | 50 |
| `crates/codegen/xai-grok-pager/docs/user-guide/10-hooks.md` | 48 |
| `crates/codegen/xai-grok-pager/docs/user-guide/09-plugins.md` | 47 |
| `crates/codegen/xai-grok-pager/docs/user-guide/18-sandbox.md` | 45 |
| `crates/codegen/xai-grok-pager/docs/user-guide/21-terminal-support.md` | 44 |
| `crates/codegen/xai-grok-pager/docs/user-guide/01-getting-started.md` | 42 |
| `crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md` | 36 |
| `crates/codegen/xai-grok-pager/docs/user-guide/22-permissions-and-safety.md` | 33 |
| `crates/codegen/xai-grok-pager/docs/user-guide/15-agent-mode.md` | 31 |
| `crates/codegen/xai-grok-pager/docs/user-guide/{12-project-rules,25-status-line}.md` | 30 each |
| `TESTING.md` | 25 |
| `crates/codegen/xai-grok-pager/docs/user-guide/06-theming.md` | 20 |
| `crates/codegen/xai-grok-pager/docs/custom-hooks.md` | 19 |
| `README.md` | 17 |
| `crates/codegen/xai-grok-pager/docs/user-guide/16-subagents.md` | 17 |
| `crates/codegen/xai-grok-pager/docs/user-guide/03-keyboard-shortcuts.md` | 15 |
| `crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md` | 14 |
| `docs/configuration.md` | 13 |
| `crates/codegen/xai-grok-pager/docs/user-guide/04-slash-commands.md` | 13 |
| `docs/container.md` | 12 |
| remaining user-guide/tutorial pages | 1–7 each |
| `SECURITY.md`, `docs/development.md`, `docs/README.md` | 5, 5, 2 |

The config reference (`26-config-reference.md`) is hand-edited and must not be
regenerated (AGENTS.md §8). `docs/DROPPED-TESTS.md`, `docs/TUNING.md`,
`docs/acceptance-2026-11-26.md` are historical audit artifacts and are excluded
from the codemod.

---

## 8. Evidence

`docs/evidence/**` is historical and is not rewritten (RENAME-08): 353
`deepseek-build`, 18 `DEEPSEEK_BUILD`, 13 `GROK_*`, 10 `.deepseek-build`, 86
`coruairc/deepseek-build`, 14 `dsb`, 17 GHCR occurrences, plus the four
`DeepseekBuild` mentions in old distribution logs. The egress/branding gates
already exclude `*.md` attribution text, and this tree remains untouched.

---

## 9. Planning docs

`.planning/**`, `AGENTS.md`, `DECISIONS.md`, `PLAN.md`, `KNOWN-ISSUES.md`,
`CHANGELOG.md`, `HANDOFF-*.md` and the historical audit docs are
**measurement-only**: 705 `deepseek-build`, 196 `DEEPSEEK_BUILD`, 616
`GROK_*`, 71 `.deepseek-build`, 77 `.deepseek` occurrences. They describe the
rename, the old names and the migration; a blind rewrite would corrupt the
requirements and the historical record. `docs/INTERNAL-GROK-ENV-NAMES.md`
(inside `.planning`'s count via the historical bucket) is the old 435-name
snapshot; Phase 8 must regenerate it (or archive/delete it) after the codemod
and update `docs/README.md`/`KNOWN-ISSUES.md`/`AGENTS.md` by hand.

`CHANGELOG.md` (root) and `crates/codegen/xai-grok-shell/{CHANGELOG.md,changelogs/**}`
are historical release notes. They keep the names they shipped under; the
per-crate changelog files contain 30+ product/ACP mentions. They are excluded
from the codemod; if Phase 8 wants a rename note, it adds a new entry rather
than rewriting old ones.

---

## 10. File renames (`git mv`)

Tracked paths at the pinned baseline that contain the old product name and are
in scope:

| Old path | New path |
|---|---|
| `packaging/homebrew/deepseek-build.rb` | `packaging/homebrew/open-build.rb` |
| `crates/codegen/xai-grok-pager/docs/user-guide/27-deepseek-build-clone.md` | `crates/codegen/xai-grok-pager/docs/user-guide/27-open-build-clone.md` |

Not renamed (explicitly):

- `crates/codegen/xai-grok-pager-render/src/theme/deepseek_day.rs` and
  `deepseek_monokai.rs` — DeepSeek model/brand themes, not the product name.
- `scripts/evals/prompts/short-deepseek.md` — model prompt.
- `docs/evidence/**` filenames with `deepseek` — historical evidence.
- `third_party/**` and license/attribution filenames — provenance.

The binary itself is renamed through `[[bin]] name = "open-build"` and
`default-run = "open-build"` in
`crates/codegen/xai-grok-pager-bin/Cargo.toml`; `CARGO_BIN_EXE_deepseek-build`
follows automatically, but the three test-side fallbacks that look up a
sibling binary (`tests/branding_surface.rs`, `tests/version_paths.rs`,
`xai-grok-test-support/src/env.rs`) must be checked in the same commit.

---

## 11. Deterministic rename mapping

The mapping is ordered; every exception is explicit. `--write` applies exactly
this list, line by line, skipping the allowlist in §12.

| ID | Pattern | Replacement | Scope / exceptions |
|---|---|---|---|
| M1 | `deepseek-build` | `open-build` | All in-scope text. Covers `.deepseek-build` → `.open-build`, `x-deepseek-build` → `x-open-build`, `deepseek-build/<method>` → `open-build/<method>`, tarball names, GHCR/repo/Homebrew names, `homebrew-deepseek-build` → `homebrew-open-build`, `/etc/deepseek-build` → `/etc/open-build`. Does not match `deepseek` alone. |
| M2 | `DeepSeek Build` | `Open Build` | Prose title case (4 occurrences). |
| M3 | `DeepseekBuild` | `OpenBuild` | Homebrew formula class and checker/test references. |
| M4 | `deepseek_build` | `open_build` | Snake case (2 occurrences; one Rust test name, one evidence log which is excluded). |
| M5 | `DEEPSEEK_BUILD_` | `OPEN_BUILD_` | Product env prefix (2,186 occurrences). Exception: `DEEPSEEK_BUILD_API_KEY` and `DEEPSEEK_BUILD_AUTH` are line-protected (legacy credential aliases, §12). |
| M6 | `DEEPSEEK_BUILD` (not followed by `_`) | `OPEN_BUILD` | Bare prefix constant (2 occurrences in scope: brand constant + its test). |
| M7 | `.deepseek` not followed by `[A-Za-z0-9_.-]` | `.ob` | Project-scoped directory only. `.deepseek-build`, `api.deepseek.com`, `deepseek-v4-pro`, `deepseek_day.rs` are untouched. |
| M8 | `GROK_` | `OPEN_BUILD_` | Internal env names, constants, build-time env, test markers. Exceptions: `GROK_VERSION` lines (atomic manual change, M9); the legacy/security names in §12 (`GROK_HOME`, `GROK_SANDBOX`, `GROK_API_KEY`, `GROK_CODE_XAI_API_KEY`, `GROK_AUTH_PATH`, `GROK_EXTRA_AUTH_KEY`, `GROK_MANAGED_CONFIG`, `GROK_TRACE_UPLOAD`); persisted `_deepseek-build` lines; credential registry; npm/grok; attribution/notice files. `XAI_GROK_*` test probes become `XAI_OPEN_BUILD_*` (no live interface); if the planner prefers, keep them by extending the allowlist — they are test-only. |
| M9 | `GROK_VERSION` | `OPEN_BUILD_VERSION` (manual, atomic) | **Not applied by the script** (lines protected). One commit must include: release workflow stamp → `OPEN_BUILD_VERSION`, both build.rs `rerun-if-env-changed`/`option_env!` reads, `xai-grok-version`, the four `option_env!` readers, `version_paths.rs` (+ `TEST_VERSION_ENV` → `OPEN_BUILD_TEST_VERSION`), and `check-release-workflow.py`. Keep `GROK_VERSION` as a one-release read fallback so an old local/CI invocation still stamps; add a negative/positive test for both. |
| M10 | `_deepseek-build` | `_open-build` (manual, dual-read) | **Not applied by the script** (lines protected). New writes use `_open-build/session/update`; inbound parsing and replay keep accepting `_deepseek-build/...` for one release. Same for `deepseek-build/session/close` in `pager-bin/src/main.rs`. Persisted session JSONL is data, not text to sweep. |

### Explicit non-renames (must survive the codemod and the gates)

- `DEEPSEEK_API_KEY` (293 / 120) — the DeepSeek provider credential. It is not
  matched by M5/M6; do not add a rule that matches `DEEPSEEK_` generally.
- `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `OPENROUTER_API_KEY`,
  `GEMINI_API_KEY`, `XAI_API_KEY` and every other vendor key — provider keys
  keep vendor names (RENAME-05, Phase 9).
- `deepseek` as a provider/model token: `api.deepseek.com` (387 / 137),
  `deepseek-v4-pro`, `deepseek-flash`, `deepseek-v4-flash`,
  `deepseek_day.rs`, `deepseek_monokai.rs`, `short-deepseek.md`, the
  `model_family: deepseek` catalog values.
- Internal `xai-grok-*` crate/package names, the `xai-grok-*` npm scope, and
  lowercase `grok_build` / `grok-build` toolset and agent identifiers
  (`grok_build_core_toolset`, `grok-build-plan`, `grok-build-ask-user`, …) —
  decision D2. Note `grok-build` also names the upstream project
  (`xai-org/grok-build`) in NOTICE/README/release notes; keep it.
- `xai:grok-build:conversation-group:` — one product occurrence
  (`xai-grok-shell/src/sampling/mod.rs`), persisted cache-affinity namespace.
  Not a user-visible name and changing it loses cache affinity. **Decision
  needed** (Appendix B); default is leave unchanged.
- `dsb` as a short command and `dsb/*` branch names in AGENTS.md — historical.
  The installer/Homebrew/Docker alias work is a manual behavioral change
  (create `ob` without clobbering; keep `dsb` deprecated for one release).
- `GROK_HOME` and the other removed legacy names in negative tests — they are
  proof that the old names are ignored.

### Legacy read fallbacks (do not delete the old constants)

RENAME-03/04/05/06 require the old names to remain readable while the new names
become primary:

- `~/.deepseek-build` — read in place, warn once, no auto-move; create
  `~/.open-build` only when needed. Keep the old literal in a legacy constant
  (`LEGACY_CONFIG_DIR_NAME = ".deepseek-build"` or equivalent).
- Project dir precedence `.ob` > `.deepseek` > `.grok`; writes only to `.ob`.
  `LEGACY_PROJECT_DIR_NAMES` becomes `[".deepseek", ".grok"]`; `.grok` is
  already there.
- `OPEN_BUILD_*` > `DEEPSEEK_BUILD_*` with one warning; the lookup helper must
  never log values. `DEEPSEEK_BUILD_API_KEY` remains a legacy alias for the
  DeepSeek provider; `DEEPSEEK_API_KEY` remains the vendor name.
- ACP outbound is `open-build/*`; inbound parsing accepts `deepseek-build/*`
  for one release; persisted `_deepseek-build/session/update` replays.
- `GROK_VERSION` remains a one-release fallback for release stamping.

---

## 12. Script exclusions and allowlist

The script implements these lists. They are the reviewable answer to "old names
absent from product code outside an allowlist" (RENAME-07/10).

### 12.1 Path exclusions (never read or written)

- Hard: `target/`, `.git/`, `third_party/`, `LICENSE`, `NOTICE`,
  `THIRD-PARTY-NOTICES`.
- Provenance/attribution: `crates/codegen/xai-grok-tools/THIRD_PARTY_NOTICES.md`,
  `docs/LICENSE-AUDIT.md`, `docs/license-deny-report.txt`.
- Historical/measurement-only: `.planning/**`, `docs/evidence/**`,
  `docs/INTERNAL-GROK-ENV-NAMES.md`, `docs/DROPPED-TESTS.md`,
  `docs/TUNING.md`, `docs/acceptance-2026-11-26.md`, `AGENTS.md`,
  `DECISIONS.md`, `PLAN.md`, `KNOWN-ISSUES.md`, `CHANGELOG.md`,
  `HANDOFF-*.md`, `crates/codegen/xai-grok-shell/CHANGELOG.md`,
  `crates/codegen/xai-grok-shell/changelogs/**`.
- Unshipped upstream npm package: `crates/codegen/xai-grok-pager/npm/**`
  (`@xai-official/grok`, not referenced by the release workflow; renaming it is
  a product decision, not a codemod).
- Security/credential seam: `crates/codegen/xai-grok-env/src/registry.rs`
  (`FIRST_PARTY_CREDENTIAL_ENV_VARS` contains `DEEPSEEK_BUILD_AUTH`,
  `GROK_AUTH_PATH`, `GROK_CODE_XAI_API_KEY`, `GROK_EXTRA_AUTH_KEY`; the old
  names must stay redacted, new names added by hand).
- Gate scripts updated deliberately by RENAME-10:
  `scripts/check-egress.sh`, `scripts/egress-check.sh`.
- The codemod itself: `scripts/rename-open-build.sh`.

### 12.2 Line-level allowlist (regex, skipped by `--write` and `--check`)

```
GROK_HOME | GROK_SANDBOX | GROK_API_KEY | GROK_CODE_XAI_API_KEY
GROK_AUTH_PATH | GROK_EXTRA_AUTH_KEY | GROK_MANAGED_CONFIG | GROK_TRACE_UPLOAD
GROK_VERSION
_deepseek-build              # persisted-session dual-read seams
deepseek-build/session/close # legacy inbound close alias
DEEPSEEK_BUILD_API_KEY | DEEPSEEK_BUILD_AUTH   # legacy provider credential names
remove_var.*DEEPSEEK_BUILD | EnvGuard::unset.*DEEPSEEK_BUILD
env_remove.*DEEPSEEK_BUILD | unset .*DEEPSEEK_BUILD
^[[:space:]]*"DEEPSEEK_BUILD_[A-Z0-9_]+",?[[:space:]]*$   # env-scrub array rows
egress-allow: | LEGACY_TOKENS | legacy-branding | legacy-rename
migration | Migration | MIGRATION | deprecated | Deprecated | DEPRECATED
```

Rationale for the env-scrub rows: every test that unsets the old prefix is a
guard against ambient environment leakage. Renaming the scrub list without
adding the old names back would let a developer's exported
`DEEPSEEK_BUILD_*` leak into tests once the legacy fallback lands. Phase 8
must update those sites to scrub **both** prefixes (the script leaves the old
rows for review rather than silently weakening them).

### 12.3 Compatibility seams that need a human edit after the mechanical pass

| Area | Sites | What remains / what to add |
|---|---|---|
| First-party credentials | `xai-grok-env/src/registry.rs` | Keep old names; add `OPEN_BUILD_AUTH`, `OPEN_BUILD_DEPLOYMENT_KEY`, … |
| Legacy home | `xai-dirs/src/lib.rs` (`legacy_home_env_is_ignored`) | `GROK_HOME` stays ignored; add `DEEPSEEK_BUILD_HOME` fallback test |
| Legacy sandbox | `xai-grok-shell/src/agent/config_tests.rs` | `GROK_SANDBOX` stays ignored; `DEEPSEEK_BUILD_SANDBOX` becomes legacy fallback |
| Test isolation | `xai-grok-test-support/src/env.rs`, `scripts/test-gate.sh`, `scripts/egress-check.sh`, per-crate `EnvGuard`/`remove_var` sites | scrub old and new prefixes |
| Credential names | `DEEPSEEK_BUILD_API_KEY` (136 / 74) | new primary `OPEN_BUILD_API_KEY`; old stays a legacy alias; `DEEPSEEK_API_KEY` unchanged |
| ACP close alias | `xai-grok-pager-bin/src/main.rs` (3) | accept `_deepseek-build/session/close` and `deepseek-build/session/close`; advertise only `open-build/*` |
| Persisted session update | `xai-grok-shell/src/session/storage/mod.rs` (outbound), `agent/mvp_agent/{replay.rs,replay_tests.rs,tests.rs,acp_agent.rs}`, `session/storage/{replay_tests.rs,jsonl/tests.rs,search_content*}.rs`, `session/{export.rs,helpers/replay.rs,acp_session_impl/*}`, `leader/{server.rs,server_tests.rs,roster_merge_tests.rs}`, `extensions/{session_updates.rs,notification.rs}`, `pager/src/app/acp_handler/tests/subagents.rs`, `pager-pty-harness/src/leader.rs`, `tests/test_leader_stdio_integration.rs`, test-support `env.rs` | write `_open-build/session/update`; replay both literals; do not rewrite stored JSONL |
| Release stamp | §5 list | `OPEN_BUILD_VERSION` primary, `GROK_VERSION` one-release fallback |
| Attribution | `crates/codegen/xai-grok-tools/THIRD_PARTY_NOTICES.md` (3) | documents build override names; decide whether to update the prose or leave the notice untouched |
| Npm package | `crates/codegen/xai-grok-pager/npm/grok/**` (29 `GROK_*`) | decide delete/deprecate; not part of the release pipeline |
| Egress gates | `scripts/check-egress.sh`, `scripts/egress-check.sh` | add `deepseek-build`/`DEEPSEEK_BUILD` to the legacy-branding SOFT set with `egress-allow:` markers (RENAME-10); keep HARD patterns |

### 12.4 `dsb` → `ob` (not a text codemod)

`dsb` appears 210 times but is not an old product-name token to eliminate:
`dsb/*` are historical branch names in `AGENTS.md` (excluded), and the command
alias must remain for one release. The actual work is behavioral and belongs to
the installer/Homebrew/Docker commits:

- `install.sh` (14 `dsb` mentions), `install.ps1` (15 product mentions),
  `scripts/test-install.sh` (42), `scripts/test-install.ps1`,
  `scripts/prove-install.sh` (3), `packaging/homebrew/deepseek-build.rb` (2),
  `packaging/homebrew/README.md` (1), `docker/Dockerfile{,.localtest}` (1 each),
  `docs/{install.md,container.md}`, `README.md`, `TESTING.md`.
- Create `ob` only when no real file exists (mirror the existing `dsb`
  no-clobber logic). Keep `dsb` as a deprecated alias. Uninstall removes only
  links it owns. Update `scripts/test-install.sh` assertions for both names.

---

## 13. Suggested commit sequence

The script can apply everything at once; the commits below make each step
buildable and reviewable. Stage by path after `--write`, or run the script on
a branch and split the diff.

1. **Build/CI + release stamp (atomic):** `.github/workflows/release.yml`,
   `install.sh`, `install.ps1`, `docker/**`, `packaging/**`, `clippy.toml`,
   `deny.toml`, `crates/codegen/xai-grok-pager-bin/Cargo.toml` (`[[bin]]`,
   `default-run`), `scripts/check-release-workflow.py`, plus the `GROK_VERSION`
   set in §5. `actionlint`, `shellcheck`, `cargo check -p xai-grok-pager-bin`,
   and the release-workflow checker must pass.
2. **Brand + path helpers:** `xai-grok-brand` (new constants, legacy
   constants added alongside), `xai-dirs` (home precedence), and the
   project-dir call sites that consume `PROJECT_DIR_NAME` (shell, workspace,
   sandbox, hooks, tools, agent, config). Four/five-branch temp-home tests.
3. **Runtime per crate:** one commit per crate from §4, largest first:
   `xai-grok-workspace` (status_config), `xai-grok-shell` (config),
   `xai-grok-tools` (build.rs + embedded_search_tools + ripgrep),
   `xai-grok-pager` (ACP namespace + UI), then the long tail. Run
   `cargo check -p <crate>` (or `cargo test -p <crate> --lib`) after each.
4. **Tests:** `xai-grok-test-support`, `xai-grok-pager-pty-harness`, and the
   per-crate test batches; update scrub lists to both prefixes. Run the
   affected crate tests.
5. **Scripts/evals:** installer harness (`sh scripts/test-install.sh`,
   58/58), evals scripts, smoke/egress helpers. `shellcheck --shell=sh`.
6. **Docs:** README, `docs/`, user guide, tutorials, `TESTING.md`,
   `SECURITY.md`, `docs/development.md`; non-affiliation note covering Open
   Build Service/OpenBuild; historical evidence untouched.
7. **File renames + gates:** `git mv` the formula and user-guide page; update
   `branding_surface` allowlist with the old tokens; regenerate/archive
   `docs/INTERNAL-GROK-ENV-NAMES.md`; run the gates in §14.
8. **Final verification:** per-area builds plus one workspace test-gate run,
   release dry run, and the egress/branding/key-leak checks.

---

## 14. Verification plan

After the full codemod (all commands re-run in the Phase 8 task):

```sh
scripts/rename-open-build.sh --check          # expect exit 0, allowlisted lines only
cargo fmt --all --check
cargo check -p xai-grok-pager-bin
cargo test -p xai-grok-brand
cargo test -p xai-dirs
cargo test -p xai-grok-sampling-types --lib
cargo test -p xai-grok-sampler --lib stream::chat_completions
cargo test -p xai-grok-pager-bin --test branding_surface
cargo test -p xai-grok-pager-bin --test version_paths
cargo test -p xai-grok-version
cargo test -p xai-grok-test-support
cargo test -p xai-grok-pager-pty-harness
scripts/check-egress.sh --strict              # exit 0; legacy tokens allowed with markers
scripts/key-leak-check.sh --scan              # if available for the default gate
sh scripts/test-install.sh                    # 58/58 + new ob/dsb assertions
actionlint .github/workflows/*.yml
shellcheck --shell=sh install.sh scripts/*.sh
cargo-deny check licenses bans sources
# release dry run per AGENTS.md §6, including a v0.0.x-rc tag in a throwaway run
```

RENAME-07's per-area builds mean: build/CI first, then each crate after its own
commit; do not land the full sweep in one unverified commit. The negative
egress tests and the legacy-ignored tests (`legacy_home_env_is_ignored`,
`sandbox_profile_env_is_branded_only_and_legacy_ignored`, the egress
`egress-allow:` fixtures) must still pass.

---

## 15. Script verification (performed 2026-12-11)

`scripts/rename-open-build.sh` was created and verified without writing to the
product tree. Phase 7 kept committing while this was prepared, so the script's
own run-time base moved (`84801512`, `d58d93ec`, then `e20bee66`); the counts
were identical in every run. The inventory counts above remain pinned at
`631ea3ca`.

```sh
sh -n scripts/rename-open-build.sh          # OK
shellcheck --shell=sh scripts/rename-open-build.sh   # OK (0 warnings)
scripts/rename-open-build.sh --help         # prints usage, exit 0
scripts/rename-open-build.sh --dry-run      # exit 0; planned changes only
scripts/rename-open-build.sh --check        # exit 1 (expected on the un-renamed tree)
```

`--dry-run` output (`base=84801512`):

```
product name  deepseek-build -> open-build: 4185 unprotected line(s) in 686 candidate file(s); 93 protected line(s)
title case    DeepSeek Build -> Open Build: 3 unprotected line(s) in 3 candidate file(s); 0 protected line(s)
camel case    DeepseekBuild -> OpenBuild: 3 unprotected line(s) in 2 candidate file(s); 0 protected line(s)
snake case    deepseek_build -> open_build: 1 unprotected line(s) in 1 candidate file(s); 0 protected line(s)
env prefix    DEEPSEEK_BUILD[_] -> OPEN_BUILD[_]: 1634 unprotected line(s) in 368 candidate file(s); 238 protected line(s)
project dir   .deepseek -> .ob (boundary only): 173 unprotected line(s) in 34 candidate file(s); 0 protected line(s)
GROK_ names   GROK_ -> OPEN_BUILD_ (allowlisted lines skipped): 1392 unprotected line(s) in 305 candidate file(s); 98 protected line(s)
would rename: packaging/homebrew/deepseek-build.rb -> packaging/homebrew/open-build.rb
would rename: crates/codegen/xai-grok-pager/docs/user-guide/27-deepseek-build-clone.md -> .../27-open-build-clone.md
```

`--check` output (final run, `base=e20bee66`):

```
product name: 4185 unprotected line(s), 93 protected line(s)
title case: 3, 0
camel case: 3, 0
snake case: 1, 0
env prefix: 1634, 238
project dir: 173, 0
GROK_ names: 1392, 98
FAIL rename pending: packaging/homebrew/deepseek-build.rb -> packaging/homebrew/open-build.rb
FAIL rename pending: crates/codegen/xai-grok-pager/docs/user-guide/27-deepseek-build-clone.md -> .../27-open-build-clone.md
CHECK FAILED: 7391 old-name line(s) outside the allowlist; 2 pending file rename(s)
exit 1
```

The `--check` count is **matching lines**, not occurrences (one line can hold
several occurrences); the occurrence baseline is §2. The expected end state is
`--check` exit 0 with only the allowlisted legacy/security lines remaining.

---

## Appendix A — `GROK_*` snapshot re-measurement

The 2026-10-12 snapshot (`docs/INTERNAL-GROK-ENV-NAMES.md`) recorded **435
names / 1,529 occurrences / 284 files** (395 names in string literals, 58 only
in tests). Re-measured at the pinned baseline with the same token shape
(`GROK_[A-Z0-9_]+`):

| Set | Names | Occurrences | Files |
|---|---:|---:|---:|
| All tracked files | **475** | **2,250** | **381** |
| Actionable (excl. evidence, planning/handoff, notices, npm) | **460** | **1,589** | **334** |
| Build/CI + scripts | — | 14 | 4 |
| Runtime + tests | — | 1,572 | 329 |

Against the 2026-10-12 snapshot (435 names / 1,529 occurrences / 284 files):
the actionable set is **+25 names, +60 occurrences, +50 files**. The
all-tracked row is larger because it counts the snapshot document itself (435
names listed in one file) and the npm/grok package — do not use it as the
code-growth figure. The snapshot's original scan scope is not recorded, so
treat these deltas as best-effort; the actionable set above is the number the
codemod must handle.

Top actionable names (occurrences):

`GROK_VERSION` 35, `GROK_EXTRA_CA_BUNDLE` 30, `GROK_COM_METHOD_ID` 27,
`GROK_CONTEXTUAL_HINTS` 26, `GROK_HOME` 25, `GROK_SCROLL_LOG` 22,
`GROK_OSC52_SINK` 21, `GROK_AUTH_PATH` 21, `GROK_GOAL` 17, `GROK_FPS` 17,
`GROK_DEBUG_LOG` 17, `GROK_BUILD_TOOLS` 17,
`GROK_CHAT_LOCAL_WORKSPACE_ADVERTISED_TOOLS` 16, `GROK_MAX_MCP_OUTPUT_BYTES` 15,
`GROK_CHAT_LOCAL_WORKSPACE_ACK_ENV` 15, `GROK_AUTO_PERMISSION_MODE` 15,
`GROK_AUTH_EXPIRED` 15, `GROK_SCROLL_DEBUG` 14, `GROK_MCP_RECURSIVE_CONFIG_WATCH` 14,
`GROK_MCP_LIVENESS_WATCHERS` 14, `GROK_CODE_XAI_API_KEY` 14,
`GROK_GOAL_VERIFIER_N` 13, `GROK_GOAL_CLASSIFIER_MAX` 13, `GROK_CAMPAIGNS` 13,
`GROK_SHELL_BUNDLE_RG_PATH` 12, `GROK_DISABLE_API_KEY_AUTH` 12,
`GROK_BINARY` 12, `GROK_WORKSPACE_HOME` 11, `GROK_INSIDE_BWRAP` 11,
`GROK_HOOKS_LOG` 11, `GROK_AGENT_ENV` 11, `GROK_TOOLS_BUNDLE_RG_PATH` 10,
`GROK_TEST_VERSION` 10, `GROK_OPEN_DASHBOARD_AT_STARTUP` 10,
`GROK_DOOM_LOOP_RECOVERY` 10, `GROK_CONFIG_PATH_ENV` 10, `GROK_CONFIG_ENV` 10,
`GROK_AGENT_ENV_VALUE` 10.

The name groups that matter for review:

- **Live runtime config:** `GROK_WORKSPACE_*` (`status_config.rs`),
  `GROK_CAMPAIGNS`, `GROK_CONFIG_*`, `GROK_AUTO_PERMISSION_MODE`,
  `GROK_EXTRA_CA_BUNDLE`, telemetry/debug knobs (`GROK_DEBUG_LOG`,
  `GROK_HOOKS_LOG`, `GROK_FPS`, `GROK_SCROLL_LOG`, `GROK_OSC52_SINK`, …).
- **Build-time:** `GROK_SHELL_BUNDLE_RG_PATH`, `GROK_SHELL_RG_DOWNLOAD_BASE`,
  `GROK_TOOLS_BUNDLE_*`, plus the `cargo:rustc-env` names consumed by
  `env!()` in the same crates.
- **Release:** `GROK_VERSION` (M9).
- **Test-only interfaces:** `GROK_BINARY`, `GROK_TEST_VERSION`, `GROK_TEST_*`
  probes, `XAI_GROK_*` guard probes, the `__GROK_*_STATE` markers.
- **Legacy/security allowlist:** `GROK_HOME`, `GROK_SANDBOX`, `GROK_API_KEY`,
  `GROK_CODE_XAI_API_KEY`, `GROK_AUTH_PATH`, `GROK_EXTRA_AUTH_KEY`,
  `GROK_MANAGED_CONFIG`, `GROK_TRACE_UPLOAD`.

No `GROK_` occurrence is a user-facing environment name shipped in `--help` or
docs; the user-facing prefix is `DEEPSEEK_BUILD_` (RENAME-05), so the internal
codemod can be mechanical once the allowlist is honored.

---

## Appendix B — Planner decisions required

These are the points the inventory deliberately does not decide. Record the
answers in the Phase 8 task file before executing.

1. **`GROK_VERSION` name and fallback window.** Proposed: `OPEN_BUILD_VERSION`
   primary, `GROK_VERSION` read fallback for one release, release workflow
   stamps the new name, `version_paths` asserts both. Confirm the throwaway
   release dry run uses the new name.
2. **`XAI_GROK_*` test probes.** Rename to `XAI_OPEN_BUILD_*` (default in the
   script) or keep as internal identifiers via allowlist? They are test-only,
   not an interface.
3. **`dsb` compatibility window.** Keep `dsb` for exactly one release; does
   the old installer still need to install an old release unchanged (RENAME-02
   says yes)? Confirm `scripts/test-install.sh` assertions for both aliases.
4. **Unshipped npm package.** Delete `crates/codegen/xai-grok-pager/npm/grok/`
   or leave it untouched? It is an upstream `@xai-official/grok` package and
   its `GROK_HOME`/`~/.grok` paths are not on any release path.
5. **Attribution env names.** `THIRD_PARTY_NOTICES.md` documents
   `GROK_TOOLS_BUNDLE_*`; update the prose when the build env names change, or
   leave the notice verbatim and accept stale names? The license text itself
   must not change.
6. **Credential redaction list.** Keep `DEEPSEEK_BUILD_AUTH`,
   `GROK_CODE_XAI_API_KEY`, `GROK_AUTH_PATH`, `GROK_EXTRA_AUTH_KEY` in
   `FIRST_PARTY_CREDENTIAL_ENV_VARS` and add the new names, or retire the old
   ones only after a release? Default: keep old + add new.
7. **`DEEPSEEK_BUILD_API_KEY`.** New primary `OPEN_BUILD_API_KEY`; keep
   `DEEPSEEK_BUILD_API_KEY` as a DeepSeek-provider legacy alias;
   `DEEPSEEK_API_KEY` stays the vendor name. Confirm the user-facing message
   names all applicable variables without logging values.
8. **Persisted `xai:grok-build:conversation-group:` namespace.** Leave
   unchanged (default) or rename with a cache-affinity note? It is internal and
   not user-visible; changing it does not affect on-disk session readability
   but does cold-start cache affinity.
9. **Historical docs.** Confirm the exclusion of `CHANGELOG.md`, the per-crate
   changelogs, `docs/DROPPED-TESTS.md`, `docs/TUNING.md`, and the acceptance
   file; if RENAME-08 expects the changelog to mention the rename, add a new
   entry instead of rewriting old ones.
10. **Old installer / old releases.** RENAME-02 and RENAME-11 require the old
    installer to keep installing old releases and the old repo URL to redirect.
    Decide whether any test pins the old URL (the fake-release harness uses a
    local server; the real old release is external).
11. **GHCR package rename.** The workflow will push `open-build`; do not
    delete/rename the existing `deepseek-build` package (RENAME-11: no forced
    GHCR package rename). Update docs to the new canonical image; keep old
    digest evidence untouched.
12. **`docs/INTERNAL-GROK-ENV-NAMES.md`.** Regenerate it as an
    `OPEN_BUILD_*` allowlist/status doc, or archive/delete it and update
    `docs/README.md`, `KNOWN-ISSUES.md` and `AGENTS.md`. It is the old
    snapshot; it must not remain the live inventory after the codemod.
