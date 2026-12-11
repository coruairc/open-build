---
phase: 06-documentation-truth-freeze
reviewed: 2026-12-11T18:52:20Z
depth: standard
files_reviewed: 2
files_reviewed_list:
  - KNOWN-ISSUES.md
  - TESTING.md
findings:
  critical: 4
  warning: 11
  info: 0
  total: 15
  necessity: 0
status: issues_found
---

# Phase 06: Code Review Report

**Reviewed:** 2026-12-11T18:52:20Z
**Depth:** standard
**Files Reviewed:** 2
**Status:** issues_found

## Summary

Reviewed the two documentation files changed by Phase 06 (Documentation Truth & Freeze) against the repository at HEAD `9be8c349` and the frozen tree `573805d4`, checking every verifiable claim: paths, links, commands, counts, versions, dates, tags and code behavior. The necessity rubric was read; it targets reachable code and yields no findings for these two documentation files (`necessity: 0`).

Many claims verify true: every relative link in both files resolves; `scripts/test-gate.expected` matches `e79aef5b`/`be923015` with `results=310`, `binaries=221`, `doctests=89`; `scripts/check-egress.sh --strict` exits 0 with `HARD egress gate: OK`; the three `egress-allow:` marker lines exist at the cited locations; the user guide has 25 `USER_GUIDE` pages plus a source README; the workspace version is `0.1.0`; the brand `PROJECT_DIR_NAME` constants are correct; the tag targets (`deepseek-v0.1-snapshot` peeled to `4b305bd0`, `v0.1.0-proof1` at `b14d28eb`) are correct; the release evidence for `v0.1.0-proof1` (7/7 jobs, six assets) and `v0.1.0-proof2` (five artifacts plus checksums and both installers) is correct; and the 35-run determinism log really contains 35 green `1695 passed` runs.

However, the files still carry four provably false current-state claims and eleven stale or unsupported ones. The most serious is that both files describe auth as env-only with no interactive key entry, while the frozen tree prompts for a masked API key in the TUI and stores it; the header's decision to anchor "claims" to `0d276f85` (2026-11-26) rather than the frozen tree appears to be the root cause. The installer count, the Windows artifact statement, and the `v0.0.1-rc1 … rc5` release history are also directly contradicted by reproducible checks.

## Critical Issues

### CR-01: Auth is documented as env-only with no interactive key entry; the frozen tree prompts for and stores a key

**File:** `TESTING.md:72`, `KNOWN-ISSUES.md:212-214` (also `KNOWN-ISSUES.md:481-482`)
**Issue:** TESTING step 7 says "auth is env-only (no OIDC/OAuth path). There is **no interactive key entry** — quit and export the key instead", and KNOWN-ISSUES says "Env-only auth: `DEEPSEEK_API_KEY` (primary) or `DEEPSEEK_BUILD_API_KEY` (fallback). No interactive key flow. Missing key prints one line". In the frozen tree (`573805d4`) the TUI opens a masked "DeepSeek API key" modal at startup when login is required and no env/saved key exists, then saves the key to `~/.deepseek-build/credentials.json` (0600); a saved key is a third credential source behind the env vars. Evidence: `crates/codegen/xai-grok-pager/src/views/api_key_modal.rs:19-35` (`should_show_prompt`), `crates/codegen/xai-grok-pager/src/app/event_loop.rs:1276-1298` (startup prompt), `crates/codegen/xai-grok-pager/src/app/dispatch/auth.rs:217-222` (`save_api_key`), `crates/codegen/xai-grok-login/src/credentials_store.rs`, and commit `f5da140e` (2026-11-26), which is an ancestor of the frozen commit. `README.md:49-50` already documents the prompt. Only the headless path prints the one-line message (`crates/codegen/xai-grok-pager/src/headless.rs:474`). TESTING step 7's command launches the TUI with a fresh `HOME`, which is exactly the prompt case, so its "stays on the welcome screen ... no interactive key entry" expectation is wrong for a keyless first run. The same stale assumption makes "No separate first-run notice. A first launch shows only the welcome card" (`KNOWN-ISSUES.md:481-482`) inaccurate for a keyless first launch.

**Fix:** Document both paths explicitly. TUI: masked startup prompt, env wins, saved key last, stored at `~/.deepseek-build/credentials.json` (0600), cancel quotes the one-line sign-in message and quits. Headless: `Not signed in: set DEEPSEEK_API_KEY (or DEEPSEEK_BUILD_API_KEY) to authenticate.`, exit 1. Replace "Env-only auth", "No interactive key flow" and "no interactive key entry" accordingly, and re-check the TUI first-run description.

### CR-02: The installer checklist expects 39 assertions; the harness now prints 58/58

**File:** `TESTING.md:112`, `KNOWN-ISSUES.md:326-327`
**Issue:** TESTING step 29 gives the exact expected output `ALL PASS (39 assertions)`, and KNOWN-ISSUES says the harness is "green locally (39/39 assertions)". Running `sh scripts/test-install.sh` on this tree prints `ALL PASS (58/58 assertions)` and exits 0. The script prints `${PASS}/${PASS} assertions` at `scripts/test-install.sh:596`, and the phase's own freeze checklist records `installer 58/58` (`.planning/phases/06-documentation-truth-freeze/06-FREEZE.md:148`). A tester following TESTING would mark this step failed on the exact-string expectation even though the harness passes.

**Fix:** Change both to `ALL PASS (58/58 assertions)` / 58/58, and either drop the exact formatting requirement or pin it to the script's emitted line.

### CR-03: TESTING says Windows has no artifact; the Windows zip is published on v0.1.0-proof2

**File:** `TESTING.md:122`
**Issue:** The "Not exercised yet" block says "the remaining unproven surfaces are Windows (no artifact)". `gh release view v0.1.0-proof2 --json assets` lists `deepseek-build-0.1.0-proof2-x86_64-pc-windows-msvc.zip` plus `SHA256SUMS` and `install.ps1`; `.planning/REQUIREMENTS.md:97` marks WIN-01 complete ("zip published on `v0.1.0-proof2` and checksum-verified"); `.github/workflows/release.yml:465-605` builds `build-windows`; and `KNOWN-ISSUES.md:390-400` states the same. The unproven part is the Windows host checks (WIN-03/05/06), not the artifact. The same stale statement appears in `README.md:30` and `README.md:38`.

**Fix:** Replace with: "Windows packaging is published on `v0.1.0-proof2`; the Windows host checks (ConPTY TUI, `install.ps1` execution, acceptance record — WIN-03/05/06) remain unexercised." Update README.md:30/38 too.

### CR-04: TESTING claims v0.0.1-rc1 … rc5 are published prereleases; only rc4 and rc5 are

**File:** `TESTING.md:115`
**Issue:** The release-proof row says "`v0.0.1-rc1` … `rc5` are published prereleases in the same workflow." `gh release list -L 50` returns exactly `v0.1.0-proof2`, `v0.1.0-proof1`, `v0.0.1-rc5`, `v0.0.1-rc4`. `git ls-remote --tags origin 'refs/tags/v0.0.1-rc*'` shows rc2…rc5 tags but no rc1; rc1 was the throwaway dry-run tag deleted by the procedure in `AGENTS.md` §6. rc2/rc3 are tags without published releases (the run history in `06-FREEZE.md:53-55,107-111` shows rc3 failed and rc4's macOS leg cancelled). `KNOWN-ISSUES.md:148` correctly lists tags rc2…rc5, not releases.

**Fix:** "`v0.0.1-rc4` and `v0.0.1-rc5` are published prereleases; `v0.0.1-rc1` was deleted after the dry run, and rc2/rc3 are tags only."

## Warnings

### WR-01: KNOWN-ISSUES anchors its claims to a tree that predates the frozen tree and contradicts its own 2026-12-11 sections

**File:** `KNOWN-ISSUES.md:5-8`
**Issue:** The header says "Claims are against `main` at the Phase 5.1 close (2026-11-26, `0d276f85`). The test state is last recorded 2026-11-26 ... the distribution, container and Windows notes were refreshed 2026-11-26." The file is frozen at `573805d4` (2026-12-11) and contains 2026-12-11 entries (for example "Windows tier (updated 2026-12-11)" and the shell-dependent tests found 2026-12-11). Product code changed after `0d276f85`: `crates/codegen/xai-grok-login/src/credentials_store.rs` and `auth_method.rs` are new in the `0d276f85..573805d4` range, and the freeze's final-tree gate ran 2026-12-11 (`06-FREEZE.md:153-155`: 32,019 passed / 389 ignored). The header's "Windows notes were refreshed 2026-11-26" is directly contradicted by the section heading dated 2026-12-11.
**Fix:** Anchor to the frozen commit `573805d4` (2026-12-11), note the final-tree gate date, and update the note-refresh dates.

### WR-02: The "non-test build is green" evidence reports a 1.0.45 binary, contradicting the 0.1.0 version section

**File:** `KNOWN-ISSUES.md:140-143`
**Issue:** The entry says the binary runs as `deepseek-build 1.0.45 (<commit>)` at build `46aef0920857` (2026-10-08). The same file says the workspace version is 0.1.0 (`KNOWN-ISSUES.md:459-463`), TESTING step 4 expects 0.1.0 (`TESTING.md:64`), and the checked-in binary prints `deepseek-build 0.1.0 (c4eb34d86b25)`. The 1.0.45 value is a historical tree's version (verified in `git show 46aef0920857:crates/codegen/xai-grok-pager-bin/Cargo.toml`) but is presented as current evidence.
**Fix:** Update the measurement to a 0.1.0 build (or drop the version token from that sentence), and label the 1.0.45/147 MiB numbers as historical if kept.

### WR-03: The SSRF ticket describes a gap that is already fixed

**File:** `KNOWN-ISSUES.md:523-528`
**Issue:** The ticket says `is_blocked_ip` in `xai-grok-hooks` "does not treat `198.18.0.0/15` ... as blocked" and asks for a follow-up. The current code blocks the range (`crates/codegen/xai-grok-hooks/src/runner/http.rs:58`), and `is_blocked_ip_classifies_ranges` (`http.rs:920-964`) asserts `198.18.0.1` and `198.19.255.255` are blocked. Keeping this as an open known issue misstates the security posture in the truth document.
**Fix:** Remove the ticket, or mark it fixed with the commit/test that closed it.

### WR-04: TESTING's `/think` and `Ctrl+E` description is stale against the frozen code

**File:** `TESTING.md:96`
**Issue:** Step 18 says `/think` "toggles every reasoning block in the transcript (same toggle as `Ctrl+E`)" and `Ctrl+E` is "all thinking blocks". In the frozen tree `/think` is a separate process-wide visibility switch (`crates/codegen/xai-grok-pager/src/slash/commands/think.rs:1-5` calls it "separate from the `Ctrl+E` fold shortcut"), and `Ctrl+E` (`Action::ExpandAllThinking`) first toggles the selected thinking block and only expands all when nothing is selected (`crates/codegen/xai-grok-pager/src/app/dispatch/router.rs:630-635`, commit `bcb11580`, in the frozen tree). KNOWN-ISSUES.md:341-349 already records the fix.
**Fix:** "`/think` shows/hides all reasoning blocks; `Ctrl+E` toggles the selected thought, or expands all when nothing is selected. `e` folds/unfolds the selected entry, `E` every entry."

### WR-05: The claimed user-guide `.grok/` documentation gap is not present in the cited pages

**File:** `KNOWN-ISSUES.md:454-458`
**Issue:** The entry says `08-skills.md`, `09-plugins.md` and `10-hooks.md` "still show `.grok/` in project-scope paths. This is a documentation gap." Those pages lead with `.deepseek/` and describe `.grok/` only as the compatibility fallback (`08-skills.md:3,31`; `09-plugins.md:3`; `10-hooks.md:3`), matching the canonical pages; `09-plugins.md:170-187` documents `.grok-plugin/`, which the same KNOWN-ISSUES section says is an intentional retained residual (`KNOWN-ISSUES.md:449-451`). There is no stale primary path to fix.
**Fix:** Remove the bullet, or name the exact stale line if one exists outside the fallback text.

### WR-06: The config reference has no `[clone]` keys

**File:** `KNOWN-ISSUES.md:470-471`
**Issue:** The entry says `26-config-reference.md` still lists "`[cli] grove` / `[clone]` keys". The page has `cli.grove` and `cli.grove_worktree` rows that mention `DEEPSEEK_BUILD_CLONE`/`DEEPSEEK_BUILD_GROVE` (`crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md:50-51`), but there is no `[clone]` table or `clone.*` key in the file.
**Fix:** Drop `[clone]` from the claim (keep the `cli.grove`/env-var part), or cite the actual clone key if one exists elsewhere.

### WR-07: The README does not state the Windows sandbox tier and still says no Windows artifact exists

**File:** `KNOWN-ISSUES.md:405-407`
**Issue:** The entry says "The user-guide page `18-sandbox.md` and the README state the tier". `18-sandbox.md:3,220-227` does state the Windows sandbox tier, but README.md never mentions the Windows sandbox tier; instead `README.md:30` says "no Windows artifact is published or executed yet" and `README.md:38` says "Windows: not applicable yet" — both contradicted by the published `v0.1.0-proof2` zip and by this file's own Windows section.
**Fix:** Update README.md to state the Windows sandbox tier and the published pre-release zip, then keep the KNOWN-ISSUES sentence only if the README actually says it.

### WR-08: `publish` does not wait for "all four builds" on the proof2 workflow, which includes Windows

**File:** `KNOWN-ISSUES.md:333`
**Issue:** The release-capacity entry says "`publish` waits for all four builds, so no release was created". At `v0.1.0-proof2` the workflow has `build-linux`, `build-macos` and `build-windows`, and `publish` needs all three jobs (`.github/workflows/release.yml:613-615`, same file at the tag), i.e. five target builds; the same entry lists five artifacts. The "four builds" phrasing is from the pre-Windows proof1 matrix.
**Fix:** "`publish` waits for every build job (Linux, macOS and Windows; five targets), so no release was created until the macOS runner was acquired."

### WR-09: The disk-budget guidance's "lower threshold" example is the default, and the gate's 150 GB floor is undocumented

**File:** `TESTING.md:31-33`, `TESTING.md:126-147`
**Issue:** TESTING says to run `scripts/disk-guard.sh` and "pass a lower one as the first argument, e.g. `scripts/disk-guard.sh 60`, on a smaller disk". `scripts/disk-guard.sh:17` defaults to 60 (`min="${1:-60}"`), so passing 60 is a no-op. More importantly, `scripts/test-gate.sh:55` hardcodes `"$root/scripts/disk-guard.sh" 150` and refuses to run below 150 GB ("the tree's floor"), while TESTING §6 tells readers to run the gate before any release claim without mentioning the 150 GB requirement. A reader with 60-149 GB free passes the documented check and then gets a gate refusal.
**Fix:** State both thresholds (60 GB default for direct builds, 150 GB required by `scripts/test-gate.sh`, or align the gate/test guidance) and make the "lower one" example actually lower than the default.

### WR-10: TESTING says §6 records the frozen-tree gate; §6 records neither the result nor the declared shell

**File:** `TESTING.md:14-16`, `TESTING.md:144-147`
**Issue:** The status banner says "The final tree is re-gated as part of the freeze (06-05 Task 2); §6 records that run." §6 only says the gate "re-runs `scripts/test-gate.sh` in full mode; that run is the record for the frozen commit" — it gives no result and no environment. The freeze record shows run 1 under the inherited `SHELL=/usr/bin/zsh` failed on exactly two tests, and run 2 under `SHELL=/bin/bash` passed with `results=310 == binaries=221 + doctests=89` (`06-FREEZE.md:139-155`); the two shell-dependent tests are recorded in `KNOWN-ISSUES.md:59-69`. Without the shell qualification, a reader on zsh following TESTING §6 gets GATE FAIL while the doc says green.
**Fix:** Record in §6 the frozen-tree run's outcome (`GATE PASS`, 310/221/89) and the declared environment (`SHELL=/bin/bash`), with the zsh caveat and a pointer to the KNOWN-ISSUES entry until the tests accept the detected shell.

### WR-11: The "xai-fast-worktree case below" does not exist

**File:** `KNOWN-ISSUES.md:138`
**Issue:** The per-crate paragraph says feature-gated tests missed by per-crate runs are "(the `xai-fast-worktree` case below)", but no such case appears below in the file; the crate is mentioned only here.
**Fix:** Link the actual case (for example a dropped-tests note) or remove the parenthetical.

---

_Reviewed: 2026-12-11T18:52:20Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
