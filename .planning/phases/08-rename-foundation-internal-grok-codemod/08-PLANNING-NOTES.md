# Phase 8 — Planning Notes

**Planned:** 2026-12-11
**Plans:** 5, sequential waves 1–5 (parallelization false)
**Inventory source:** `08-RENAME-INVENTORY.md` (pinned to `631ea3ca`; refresh before executing)
**Codemod:** `scripts/rename-open-build.sh` (dry-run default, `--check` gate, `--write` once)

---

## 1. Plan and wave map

| Plan | Wave | Depends on | Title | Requirements | Hand-edited files |
|---|---:|---|---|---|---:|
| `08-01-PLAN.md` | 1 | — | Flip brand identity and add read-compatible home, project-dir, env and ACP helpers | RENAME-01, 03, 04, 05 | 7 |
| `08-02-PLAN.md` | 2 | 08-01 | Run the codemod once and atomically rename the binary, release stamp and release workflow | RENAME-02, 07, 11 | 13 |
| `08-03-PLAN.md` | 3 | 08-02 | Rename installers, container and Homebrew to open-build with ob/dsb alias behavior | RENAME-02, 09, 11 | 15 |
| `08-04-PLAN.md` | 4 | 08-03 | Dual-read persisted sessions and retire the internal GROK_* runtime names | RENAME-05, 06, 07 | 15 |
| `08-05-PLAN.md` | 5 | 08-04 | Sweep docs, arm the legacy-token egress gate, and run the final phase gate | RENAME-08, 10, 11 | 15 |

Every RENAME-01…11 requirement appears in at least one plan. Waves are strictly
sequential because the single codemod diff is carried across waves and Team rules require
one implementer in one working tree.

## 2. Execution model (the most important thing to know)

`scripts/rename-open-build.sh` is all-or-nothing: `--write` rewrites the whole tree in one
pass and refuses a dirty tree. The plan therefore runs it **exactly once**, in 08-02 Task
1, from the clean 08-01 commit. After it runs:

- Its `git mv` stages the two file renames. Run a plain `git reset` (mixed, working tree
  untouched) once after the write so the index is clean and each rename lands with its
  owning category (Homebrew in 08-03, the user-guide page in 08-05).
- 08-02 stages only the release-identity files and commits them.
- 08-03 stages only the installer/container/Homebrew files and commits them.
- 08-04 stages the runtime/test categories per crate and commits them.
- 08-05 stages the docs/scripts categories and commits them, then runs the final gate.
- The working tree is intentionally dirty across waves 2–5. Do not "clean it up", do not
  re-run `--write`, and never `git add -A`. Stage by explicit path.

If `--write` is accidentally re-run on the dirty tree it will refuse (exit 3); with
`--allow-dirty` it should process zero files because all unprotected old names are gone.

## 3. Mechanical-scope exemption (recorded honestly)

The user's plan-size rule is ≤15 `files_modified` per plan and ≤10 files per task. The
codemod's own diff touches roughly 680 candidate files (inventory §15: 4,185 product-name
lines, 1,634 env lines, 1,392 GROK lines before the hand edits). The plans list only the
files whose hand edit, review or gate behavior is load-bearing; the remaining scripted
diff is committed as categories. This is the requested "prefer scripted/category commits
over long file lists" exception. No hand-authored behavior lives outside the listed
files; if an audit finds an unmarked line in another file, the plan adds only a marker or
a mechanical fix in the owning category and records the path in the summary.

## 4. Decisions the orchestrator should know

These were planner calls inside the locked decisions; none re-litigates a user decision.

1. **No workspace version bump.** The tree stays `0.1.0`; `version_paths` keeps its 0.1.0
   assertion. `v0.2.0` versioning and the release are author/Phase-14 actions.
2. **`docs/INTERNAL-GROK-ENV-NAMES.md` is regenerated in place** as a short retirement
   note (not moved to an archive directory), because that keeps the docs index,
   `KNOWN-ISSUES.md` and `AGENTS.md` pointers valid with one edit. The 2026-10-12 snapshot
   remains in git history.
3. **`npm/grok/**` is left untouched** (Appendix B4 default) and
   **`THIRD_PARTY_NOTICES.md` stays verbatim** (B5 default; license text untouched).
4. **`xai:grok-build:conversation-group:` stays unchanged** (B8 default) — internal
   cache-affinity namespace, not user-visible; changing it only loses warm cache.
5. **Env precedence is centralized, not per-knob.** `OPEN_BUILD_*` > `DEEPSEEK_BUILD_*`
   is implemented in the brand env helper, `xai-grok-env::{env_string,env_bool}`
   (27 files), `xai-dirs`, `xai-grok-login` and the config overlay/system-dir. The
   renamed internal `GROK_*` knobs (now `OPEN_BUILD_*`) have **no** legacy fallback, per
   locked decision 7 and STACK §5.6; they were never shipped user-facing. The documented
   compatibility set is HOME, API key, config overlay, system dir, ACP/persisted
   sessions and `GROK_VERSION`.
6. **`GROK_VERSION` fallback is one release.** `OPEN_BUILD_VERSION` is primary; the
   workflow exports only the new name; the version crate and both build scripts have a
   tested new-then-legacy fallback. The fallback line carries an audited marker and is
   removed in the next release phase.
7. **ACP dual-read is small and central.** The codemod rewrites outbound
   `deepseek-build/*` literals to `open-build/*`. The legacy read forms are added at the
   persisted-session constants/replay sites, the pager's one
   `is_session_update_ext_method` predicate, and the pager-bin close alias. Stored JSONL
   is never rewritten.
8. **Egress SOFT allowlist mirrors the codemod's line allowlist.** RENAME-10 adds
   `deepseek-build|DEEPSEEK_BUILD` to SOFT, but accepts a hit only when the line matches
   the same audited patterns the codemod skips (`egress-allow:`, `legacy-branding`,
   `legacy-rename`, `_deepseek-build`, `DEEPSEEK_BUILD_API_KEY`,
   `DEEPSEEK_BUILD_AUTH`, the env-scrub forms, migration/deprecated). HARD keeps only
   `egress-allow:` and is byte-for-byte unchanged. `DEEPSEEK_API_KEY` is deliberately
   not a SOFT token — it is the vendor credential, not an old product name.
9. **The Homebrew evidence cross-check is deferred.** The in-tree evidence fixtures
   describe the old `deepseek-build` release; no open-build release assets exist yet.
   Phase 8 validates the formula structurally and keeps the checker updated; the
   evidence-backed `--sums/--release-json` run belongs to the Phase 14 release dry run.
10. **No tag, release, push or GHCR package rename.** The throwaway-tag dry run needs a
    push and user approval, so it is deferred. RENAME-02 is verified with
    `actionlint`, `check-release-workflow.py` and the fake-release installer harness.
    The old repo-URL redirect is a GitHub setting (external); the old installer asset on
    old releases is untouched.
11. **`ob` is primary, `dsb` is the deprecated alias.** The installer creates `ob` with
    the proven no-clobber logic and keeps `dsb` for one release; uninstall removes only
    owned links.
12. **Baseline drift is expected.** The inventory is pinned to `631ea3ca`; Phase 7 is
    landing restored files concurrently. 08-02 re-runs `--check`/`--dry-run` against the
    phase's own base and records refreshed counts before `--write`. Do not reuse the
    inventory's counts as the execution baseline without that refresh.
13. **Count discrepancy is intentional.** RENAME-07 and PROJECT.md quote the 2026-10-12
    snapshot (435 names / 1,529 occurrences / 284 files). The refreshed actionable
    inventory at `631ea3ca` is 460 names / 1,589 occurrences / 334 files; the phase
    executes the refreshed audit and satisfies the requirement by retiring every
    actionable name, not by hitting the older number. The tests and gates use the
    refreshed counts.

## 5. Risks and mitigations

| Risk | Mitigation in the plans |
|---|---|
| Codemod run on a dirty tree or re-run per category | 08-02 Task 1 refuses a dirty tree; one `--write`; category staging by explicit path; `--check` gates each wave. |
| Legacy constants rewritten by the codemod | 08-01 lands every legacy literal with a same-line `egress-allow: legacy-branding` marker before 08-02 runs. |
| Old session replay breaks | 08-04 dual-reads the persisted method and close alias with tests for both forms. |
| A key or home fallback logs a value | 08-01 helpers warn only on names; 08-02 tests scrub both prefixes; 08-05 runs the key-leak scan. |
| Build-time env names diverge | 08-04 changes producers and `env!()` consumers in one commit and audits the pairs. |
| Egress gate hides a real legacy token | HARD unchanged; SOFT allowlist is the codemod's audited set; `--strict` must report zero. |
| Test-gate counts hand-edited | Only `--refresh-expected` writes the file on a green run; provenance header verified. |
| Homebrew/release checker assumes published assets | Structural checks now; evidence-backed checks deferred to Phase 14 with NOT RUN reported. |
| Phase 7 concurrency shifts counts | Baseline refresh in 08-02 is mandatory; inventory counts are advisory. |

## 6. Verification matrix

| Requirement | Primary proof |
|---|---|
| RENAME-01 | `cargo test -p xai-grok-brand` (constants, ACP helpers) + `branding_surface` |
| RENAME-02 | `version_paths`, `branding_surface`, `actionlint`, `check-release-workflow.py`, `sh scripts/test-install.sh` |
| RENAME-03 | Five-branch `cargo test -p xai-dirs`, no auto-move |
| RENAME-04 | `project_dir_names` test + `.ob` write-target test |
| RENAME-05 | `xai-grok-env`/`xai-grok-login` precedence tests; sandbox legacy fallback; legacy key works |
| RENAME-06 | ACP predicate/replay tests + `branding_surface` namespace assertion |
| RENAME-07 | GROK_* audit greps, per-crate checks, `cargo check --workspace --tests`, release stamp tests |
| RENAME-08 | `check-readme-distribution.py --stage install`, docs review, non-affiliation |
| RENAME-09 | `scripts/test-install.sh` ob/dsb no-clobber and ownership matrix |
| RENAME-10 | `scripts/check-egress.sh --strict` exit 0 with audited markers |
| RENAME-11 | Canonical URLs in workflow/installer/README/Homebrew; no GHCR rename; old installer untouched |
| Final gate | `scripts/test-gate.sh --refresh-expected`, `cargo fmt`, `shellcheck`, `actionlint`, `cargo-deny`, `key-leak-check --scan`, clean tree |

## 7. NOT RUN / external by design

- Live `scripts/egress-check.sh` session — needs a user API key and real network.
- Windows `scripts/test-install.ps1` — needs a Windows host.
- Homebrew evidence-backed checker and `brew` sessions — need the first open-build release.
- Throwaway-tag release dry run and any push/tag/release — user approval + Phase 14.
- GHCR package rename/delete — explicitly not forced.
- Old repo URL redirect — GitHub repository setting, external.
- Interactive TUI acceptance — unchanged by this phase; Phase 6 already recorded it.

## 8. Files delivered in this planning run

- `08-CONTEXT.md` — phase boundary, locked decisions with reversibility, code context,
  specifics, deferred.
- `08-01-PLAN.md` — brand/dirs/env/auth/config foundation (wave 1).
- `08-02-PLAN.md` — codemod run + binary/release identity (wave 2).
- `08-03-PLAN.md` — installers/container/Homebrew (wave 3).
- `08-04-PLAN.md` — persisted dual-read + internal GROK_* codemod (wave 4).
- `08-05-PLAN.md` — docs + egress gate + final verification (wave 5).
- `08-PLANNING-NOTES.md` — this file.
