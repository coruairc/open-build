# Phase 14: Final Gates, Evidence, Release Dry Run — Research

**Researched:** 2026-12-15
**Domain:** Verification/gate orchestration, evidence sealing, release dry run (no new product features)
**Confidence:** HIGH for current-tree state (read + executed this session); MEDIUM for post-Phase-9..13 state (tree will move)
**Researched at HEAD:** `83594600` (branch `open-build`, working tree clean at research time; a Phase 9 executor is starting `xai-grok-providers` work)

> **GLOBAL CAVEAT — every path, line number, count, and script-content claim below is
> anchored to HEAD `83594600` and MUST be re-verified at plan time.** Phases 9–13 will
> rewrite several of the exact files inventoried here (`scripts/key-leak-check.sh`,
> `scripts/test-gate.sh`, `scripts/test-gate.expected`, `scripts/egress-check.sh` consumers,
> model/catalog surfaces, docs pages). Where a claim is especially volatile it is additionally
> marked *(re-verify at plan time)*.

## Summary

Phase 14 is a **prove-everything-together** phase, not a build phase. The gate surface it must
orchestrate already largely exists and is in good shape: a count-asserted workspace gate
(`scripts/test-gate.sh` + `test-gate.expected`), a static egress denylist
(`scripts/check-egress.sh --strict`/`--self-test`), a runtime egress audit
(`scripts/egress-check.sh`), a leak scanner (`scripts/key-leak-check.sh`), a branding gate
(`branding_surface.rs`), a loopback installer harness (`scripts/test-install.sh`), a static
release-pipeline aggregator (`scripts/check-release-pipeline.sh`), five Python distribution
checkers, the rename codemod's `--check`/`--self-test`, and a mature evidence convention
(`docs/evidence/` + `scripts/evidence.py`). The phase's real work falls into six buckets:

1. **Fix two concrete broken pins discovered this session.** `scripts/check-release-pipeline.sh`
   is **red at HEAD**: it pins `"release-workflow: 21/21 assertions PASS"` (line 65) while the
   checker now emits `22/22` (executed this session), and it pins `"ALL PASS (72/72 assertions)"`
   (line 81) while `test-install.sh` now emits `80/80` (executed this session). Both pins went
   stale in the Phase 8 cleanup wave (A22 added in `67b5d6be`; harness grew 72→80). This is the
   F3 "pinned count" pitfall materialized in a *different* count-asserted script than
   `test-gate.expected` — and it is exactly the kind of "looks done but isn't" item the roadmap
   warns about.
2. **Extend, then run, the per-provider runtime audit (GATE-02/SC2).** Today
   `scripts/egress-check.sh` is single-provider by design: one `API_HOST` (default
   `api.deepseek.com`) and a hard-coded `deepseek-v4-pro` model in the generated config and in
   four invocations. Phase 9 **explicitly defers** the per-provider audit to Phase 14
   (09-PLANNING-NOTES decision 13: "the runtime per-provider audit (`GATE-02`) is Phase 14 and
   must not be pre-built here as a wildcard"). Phase 14 must parameterize the script per
   provider/backend, run it once per configured provider with exactly one allowed API host per
   run, and add a negative test proving an unconfigured provider host is refused/flagged
   (`sandbox-run.sh` with its single `OPEN_BUILD_EGRESS_HOST` is the natural blocking vehicle).
   These runs need real keys and spend money → **user-gated**.
3. **Re-run and re-seal every gate on the final tree with committed evidence** (GATE-01/03/04/06,
   SC1/SC3): fmt, clippy, the count-asserted full gate with `--refresh-expected` on the final
   green tree (Phases 9–13 will move the counts again), `check-egress.sh --strict` +
   `--self-test`, key-leak scan + planted-key negative, `branding_surface`, `test-install.sh`,
   the Python distribution checkers, `rename-open-build.sh --check`/`--self-test`, and the
   config-docs step. Evidence goes in a new appended `docs/evidence/NN-…` tree per the frozen
   eight-key `report.json` contract, normalized and leak-scanned before commit.
4. **Per-backend opt-in live smoke (GATE-05/SC4).** `scripts/smoke-test.sh` is DeepSeek-only
   (8 checks) and does not exercise parallel tool calls; no Messages/Responses live smoke exists.
   Phase 14 needs a per-backend live-smoke vehicle (extend or sibling script), throwaway keys
   per provider (author-supplied), recorded usage+cost, and normalized leak-scanned transcripts.
   The default gate must stay wiremock-only.
5. **Release dry run on a throwaway tag (GATE-07/SC5)** — everything tag/push/publish-related is
   **author-gated**. The procedure in AGENTS.md §6 is stale (predates the rename, the 5th
   Windows target, the zip, `install.ps1`, and the `open-build` GHCR image name). New wrinkle
   discovered: the container job now pushes `ghcr.io/${{ github.repository_owner }}/open-build`
   — a **new GHCR package name**, whose visibility defaults are an author-side concern before
   the README's anonymous-pull instructions can work.
6. **Docs truth refresh (GATE-08/SC5) + the deferred-items ledger.** Detected staleness:
   `DECISIONS.md` D5 still says "ChatCompletions only" with **no reversal amendment** (GATE-08
   explicitly requires recording the D5 reversal); AGENTS.md §0/§6 predate Phases 7–8;
   KNOWN-ISSUES.md is titled "deepseek-build" and frozen at the Phase 6 tree; TESTING.md quotes
   stale counts (310/221/89 and 72/72). The ledger of deferred/NOT-RUN items (Phase 8
   VERIFICATION deferred #1–4, STATE.md Deferred Items, KNOWN-ISSUES.md, WINDOWS.md broken
   windows) is consolidated below — each item must be closed or honestly re-recorded.

**Primary recommendation:** Plan Phase 14 as 5 sequential plans: (1) repair + extend gate
infrastructure (broken pins, per-provider egress parameterization, per-backend live-smoke
vehicle, evidence-validator allowlist) — all agent-executable offline; (2) offline gate sweep +
evidence sealing — agent-executable; (3) host-tool resolution (user decision) + linters leg;
(4) live legs (per-provider egress audits, per-backend smokes) — user keys/approval, one
checkpoint; (5) release dry run + docs refresh + ledger closeout — author-gated checkpoint,
then docs commits. Do **not** plan the live or dry-run legs as autonomous tasks.

## Project Constraints (from AGENTS.md + team rules + locked decisions)

Actionable directives that bind Phase 14 (from `AGENTS.md` §8 and `~/Opencode/rules/team-rules.md`;
re-verify at plan time):

- **Rust 1.94.0 pinned; do not bump.** `cargo fmt --all --check` clean; clippy 0 errors (16
  pre-existing warnings tolerated).
- **Egress invariants (D6/D10/D13):** the only outbound destinations are the configured model
  provider(s) and user-configured MCP servers; `scripts/check-egress.sh --strict` and
  `scripts/key-leak-check.sh` must stay green; API keys never reach logs, saved sessions, panic
  text, or commits. **A change that adds an outbound destination is stop-and-ask.**
- **Stop-and-ask conditions (AGENTS.md §4):** a gate fails twice; a decision is not in
  DECISIONS.md; a change would add an outbound destination; the live smoke needs a key not
  provided.
- **Disk/build discipline:** `scripts/disk-guard.sh` before workspace builds (test-gate enforces
  a 150 GB floor); one shared `CARGO_TARGET_DIR`; heavy builds under
  `flock -w 900 /tmp/team-build.lock`; `test-gate.sh` re-execs under the lock **itself** — never
  wrap it in a second flock (deadlock; called out in 09-05-PLAN Task 3).
- **Workspace gate needs `SHELL=/bin/bash`** — two tests fail under the ambient
  `/usr/bin/zsh` (recorded in KNOWN-ISSUES.md and TESTING.md; host `SHELL` confirmed `/usr/bin/zsh`
  this session).
- **Team rules:** never push/tag/publish without explicit user approval; no commits until
  reviewer PASS; small logical commits; deletions are real deletions; NOT RUN is reported as
  NOT RUN, never as passing; stop after two failed fix attempts.
- **Locked milestone decisions (STATE.md):** "The milestone does not publish `v0.2.0`; the
  author publishes." Workspace version stays `0.1.0` until author/Phase 14 (09-PLANNING-NOTES
  decision 15). No new outbound destinations. Historical evidence is never rewritten (E6).
- **Evidence convention:** text-only artifacts; `report.json` eight-key contract; normalization
  of `<REPO>`/`<HOME>`/`<TMP>`; `key-leak-check.sh --scan docs/evidence` green before commit;
  `asciinema` itself is not installed and must not be (casts via `script -T` +
  `evidence.py cast`).

<phase_requirements>
## Phase Requirements

| ID | Description (verbatim from .planning/REQUIREMENTS.md:171-186) | Research Support |
|----|-------------|------------------|
| GATE-01 | (P0) `cargo fmt --all --check`, clippy 0 errors, and the workspace test suite are green; the count-asserted `test-gate.expected` is refreshed on a green run with provenance, never hand-edited; the `config-docs` step is included. | §Gate Inventory G1: `scripts/test-gate.sh` already runs workspace + config-docs + leak scan with the arithmetic completeness proof; current expected `results=314 binaries=225 doctests=89` at `ebabcd4a`; Phases 9–13 will move counts; final refresh is a named task (F3). |
| GATE-02 | (P0) `check-egress.sh --strict` exits 0; runtime egress is audited per provider with one allowed API host per run (no wildcard); a negative test proves an unconfigured provider host is refused. | §Gate Inventory G2: static gate green at HEAD (14/14 self-test); runtime audit needs per-provider parameterization (hard-coded `deepseek-v4-pro`, single `API_HOST`) + negative test design (sandbox-run.sh blocking guard vs audit-flagged violation). Live legs need keys. |
| GATE-03 | (P0) `key-leak-check.sh --scan` is green over `docs/evidence/` and new transcripts with per-provider canaries; default mode is fail-closed; no key appears in argv or logs. | §Gate Inventory G3: today's scan pattern misses `sk-ant-`/`sk-proj-` shapes; Phase 9 09-05 owns the per-provider extension + fail-closed default + planted-leak self-test (BIND-08); Phase 14 re-runs on the final tree and over all new evidence, and closes ledger item IN-07. |
| GATE-04 | (P0) `branding_surface`, `test-install.sh`, `actionlint`, and `shellcheck` are green after the rename; installing from a fake new-name release works; old-release install is documented. | §Gate Inventory G4: branding + 80/80 harness green at HEAD; **actionlint/shellcheck ABSENT on host** (re-probed this session) → §Host-Tool Gap options; old-release install documented in README (historical-tag pinning note). Aggregator pins stale (§Pitfall P1). |
| GATE-05 | (P0) Opt-in live smoke per backend with throwaway keys: 3+ turns with tools, parallel calls, reasoning replay, and usage/cost; transcripts are normalized and scanned; the default gate uses wiremock only. | §Gate Inventory G5: `smoke-test.sh` covers DeepSeek 3-turn thinking chain + usage but NOT parallel calls; no Messages/Responses live vehicle exists; design + cost/key gating in §Live Smoke and §Author-Gated table. |
| GATE-06 | (P0) `config_docs` plus worked-example parse tests pass; `26-config-reference.md`, `11-custom-models.md`, and `25-status-line.md` are updated in the same phase as the code. | §Gate Inventory G1 step 2 + §Docs Refresh: Phases 9–11 own the same-phase updates (09-04 covers registry keys); Phase 14 verifies the three pages describe the *shipped* surface (SC3) and the hand-edit rule for 26-config-reference.md holds. |
| GATE-07 | (P1) Release dry run on a throwaway tag; tarballs contain `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`; the installer verifies SHA-256 before extraction; no `v0.2.0` tag unless the author publishes. | §Release Dry Run: updated procedure (5 native targets, 4 tarballs + 1 zip, install.sh + install.ps1, GHCR `open-build` package); no `v0.2.0*` tag on origin (verified via `git ls-remote` this session); every push/tag/delete step author-gated. |
| GATE-08 | (P1) `DECISIONS.md` records the D5 reversal, the D14 unknown-price amendment, and the D1/D2/O4 rename entry; `AGENTS.md` §0, `KNOWN-ISSUES.md`, and `TESTING.md` are refreshed with the new gates/evidence. | §Docs Refresh: D14/D1 amendments already landed (Phase 8, `07cd5150`); **D5 reversal NOT yet recorded** (verified: D5 row unchanged); per-doc staleness hot-spot table with detected instances. |
</phase_requirements>

## Gate Surface Responsibility Map

Who owns proving what (adapted "Architectural Responsibility Map" for a verification phase):

| Capability | Primary vehicle | Secondary/cross-check | Phase 14 role |
|------------|----------------|----------------------|---------------|
| Workspace correctness + completeness | `scripts/test-gate.sh` (count-asserted, flock'd) | per-crate runs during 9–13 | Re-run + `--refresh-expected` on final green tree; seal evidence |
| Static egress/branding denylist | `scripts/check-egress.sh --strict` | `--self-test` (14 SOFT-filter cases) | Re-run unchanged (F4: no widening, no allowlist) |
| Runtime egress, per provider | `scripts/egress-check.sh` (LD_PRELOAD audit) | `scripts/sandbox-run.sh` (blocking guard) + `scripts/test-sandbox-run.sh` (offline) | **Extend** (parameterize provider/model), run per provider, add negative test |
| Key leak (runtime + artifacts) | `scripts/key-leak-check.sh` (default + `--scan`) | `scripts/test-key-leak-check.sh` (Phase 9 adds) | Re-run over final tree + all new evidence; verify fail-closed default landed |
| User-visible branding | `cargo test -p xai-grok-pager-bin --test branding_surface` | `rename-open-build.sh --check` | Re-run both; `--self-test` 26/26 |
| Installer logic | `sh scripts/test-install.sh` (loopback fake release) | `scripts/prove-install.sh --version TAG` (real release) | Fake leg agent-runnable; real leg only after author's dry-run tag |
| Release workflow structure | `scripts/check-release-pipeline.sh` aggregator | `check-release-workflow.py` (22/22), `check-release-tag-shape.py` (17/17), `test-guard-image-tags.sh` (20/20) | **Fix stale aggregator pins first**, then run |
| Distribution surface truth | `check-readme-distribution.py --stage install|container`, `check-homebrew-formula.py`, `distribution-proof.py fixtures` | `check-distribution-evidence.py <phase_dir>` | Run; **extend evidence validator's requirements allowlist** for GATE-* ids |
| Live behavior per backend | `scripts/smoke-test.sh` (DeepSeek only today) | wiremock suites (default gate) | **Build per-backend vehicle**, run opt-in with throwaway keys |
| Docs truth | `config_docs` feature tests + the three user-guide pages | README/TESTING/KNOWN-ISSUES/AGENTS/DECISIONS | Refresh per GATE-08 hot-spot table |
| Evidence integrity | `scripts/evidence.py` + `docs/evidence/README.md` contract | gate step 3 leak scan | Seal a new `NN-` tree; never rewrite historical items |

## Gate Inventory — exact commands, status at HEAD `83594600`, Phase 14 delta

Statuses marked **(executed)** were run this session on the clean tree; the rest are read from
committed files or from Phase 8's recorded runs (labelled *reported*).

### G1. Workspace gate (GATE-01, GATE-06, SC1)

| Item | Command | Status at HEAD | Phase 14 delta |
|------|---------|----------------|----------------|
| Format | `cargo fmt --all --check` | green *reported* (08-05 Task 3 sequence) | re-run on final tree |
| Lint | `cargo clippy --workspace --all-targets` | 0 errors, 16 pre-existing warnings *reported* | re-run; 0 errors required |
| Full gate | `SHELL=/bin/bash scripts/test-gate.sh` | **GATE PASS** at `ebabcd4a` *reported* (314 == 225 + 89); expected file re-stamped at `d5bb2744` | re-run on final tree; refresh counts |
| Count refresh | `SHELL=/bin/bash scripts/test-gate.sh --refresh-expected` | last refresh: see below | Phases 9–13 add targets → counts WILL move; refresh only on a fully green final run (F3) |
| Config-docs step | inside test-gate step 2: `cargo test -p xai-grok-shell --lib --features config-docs -j 1` | included automatically | none — already a named step |
| Leak scan step | inside test-gate step 3: `scripts/key-leak-check.sh --scan docs/evidence` | included automatically | will also cover Phase 14's new evidence dirs |

`scripts/test-gate.expected` verbatim (read this session; re-verify at plan time):

```
# refreshed by: scripts/test-gate.sh --refresh-expected
# commit: ebabcd4a6cae606d0836c8833c47f5d207ffb98d
# tree: clean
# date: 2026-12-15T16:17:31Z
# a green full run: results == binaries + doctests
results=314
binaries=225
doctests=89
```
[VERIFIED: scripts/test-gate.expected:1-8]

Mechanics the planner must preserve (all [VERIFIED: scripts/test-gate.sh:1-338], read this session):
- disk-guard floor 150 GB before start (line 57); flock re-exec with `TEST_GATE_LOCKED=1` (lines 65–67) — never double-wrap;
- env scrub string (line 150) unsets first-party + legacy + endpoint-override vars; **Phase 9 09-05
  Task 2 replaces this with a `PROVIDER_KEY_UNSETS` array mirroring
  `xai_grok_env::registry::PROVIDER_CREDENTIAL_ENV_VARS`** (11 provider key names) — Phase 14
  re-verifies the scrub covers every registry provider's env var, since Phases 9–13 may add names;
- completeness arithmetic `results == binaries + doctests` where `binaries` comes from the
  `--no-run --message-format=json` build graph (lines 194–252) — a silently-skipped target fails the gate;
- `--refresh-expected` writes only on a green run and stamps commit/tree-clean/date provenance (lines 280–306);
- a red run keeps its log dir and prints the path (line 139).

**Pitfall embed (F3):** the refresh must happen *after the last test-target-adding plan of
Phase 13*, on the final tree, in the same commit as any doc claim quoting the counts. Never
hand-edit. If the gate is red for a host-only reason (zsh, bwrap/namespace, fake-IP DNS — see
KNOWN-ISSUES "Test-suite failures on the build box"), record NOT RUN/PARTIAL with the log path;
do not refresh (09-05-PLAN Task 3 acceptance criteria set the precedent).

### G2. Egress (GATE-02, SC2)

**Static half — exists, green:**

| Item | Command | Status at HEAD |
|------|---------|----------------|
| Static denylist, strict | `scripts/check-egress.sh --strict` | exit 0, HARD OK, SOFT zero *reported* (08-05-SUMMARY; re-run by 08 verifier) |
| SOFT-filter regression | `scripts/check-egress.sh --self-test` | 14/14 *reported* (08-05-SUMMARY; self-test cases read this session [VERIFIED: scripts/check-egress.sh:105-120]) |

HARD/SOFT patterns verbatim [VERIFIED: scripts/check-egress.sh:50-52]:

```
HARD='api\.mixpanel\.com|sentry\.io|sentry\.dev|SENTRY_DSN|sentry::|auth\.x\.ai|accounts\.x\.ai|x\.ai/cli|code\.grok\.com|cli-chat-proxy|api\.x\.ai|grok\.com|gs://|s3://|/v1/storage'
SOFT='x\.ai/|Grok Build|SpaceXAI|SuperGrok|grok-[0-9]|deepseek-build|DEEPSEEK_BUILD'
```

F4 constraint: the static gate **stays a denylist** — Phase 14 adds no provider-host allowlist
to it (09-05-PLAN locked constraint; PITFALLS F4 "How to avoid"). Expect SOFT-token pressure:
Phases 9–13 add provider names (`anthropic`, `openai`) — these are *not* SOFT tokens today, but
new `DEEPSEEK_BUILD` legacy-compat literals or `deepseek-build` mentions in tests will need the
existing per-token filter or reasoned `egress-allow:` markers, never pattern widening.

**Runtime half — the real Phase 14 work.** Current `scripts/egress-check.sh`
[VERIFIED: scripts/egress-check.sh:1-569, read this session]:

- Allowlist = one `API_HOST` (line 54: `API_HOST="${API_HOST:-api.deepseek.com}"`) + the
  `web_fetch` host + loopback/unspecified + AF_UNIX; public destinations must be port 443
  (parser `classify()`, lines 420–446); violations → `EGRESS_VIOLATIONS=n` + exit 1.
- Key handling: reads `OPEN_BUILD_API_KEY` → legacy `DEEPSEEK_BUILD_API_KEY` → vendor
  `DEEPSEEK_API_KEY` (line 65), scrubs all + proxies from the environment, re-exports only
  `OPEN_BUILD_API_KEY` (lines 70–72); key never in argv (F5-compliant).
- Session coverage: shell, edit, web_fetch, local stdio MCP, forced compaction (threshold 1%),
  resume, headless JSON; then a `sandbox-run.sh` comparison leg (lines 517–557).
- **Hard-coded DeepSeek:** the generated config sets `default = "deepseek-v4-pro"` (line 219) and
  four invocations pass `-m deepseek-v4-pro` (lines 277, 304, 526); the prompt script is generic
  but the model is not. *(re-verify at plan time — Phase 9 changes model identity to
  `provider/model`.)*

What GATE-02/SC2 needs beyond that ("exactly one API host per run + negative test refusing an
unconfigured provider host"):

1. **Parameterization:** env-driven `MODEL` (or `PROVIDER_ID`/`MODEL` pair using the Phase 9
   `provider/model` identity) and provider config generation (a `[model_providers.<id>]` block
   pointing at that provider's real base URL, with its key from that provider's env var only).
   Keep one host per run: the script's contract already allows exactly one `API_HOST`; do not
   add a comma-list or wildcard (F4).
2. **Per-provider runs:** one invocation per shipped backend/provider with a real key:
   - ChatCompletions/DeepSeek: `API_HOST=api.deepseek.com`, vendor key (today's path).
   - Messages/Anthropic: `API_HOST=api.anthropic.com`, throwaway `ANTHROPIC_API_KEY`.
   - Responses/OpenAI: `API_HOST=api.openai.com`, throwaway `OPENAI_API_KEY`.
   Each run's evidence records provider, model, date, cost estimate (F5).
3. **Negative test (unconfigured provider host refused).** Design options for the planner:
   - **(a) Blocking proof via `sandbox-run.sh`** [VERIFIED: scripts/sandbox-run.sh:29
     `HOST="${OPEN_BUILD_EGRESS_HOST:-api.deepseek.com}"`]: set the guard's single host to
     provider A, drive a session whose config points a model at provider B's host (or asks a
     `web_fetch` to B), and assert `sandbox-run: BLOCKED connect` lines name B and the request
     never completes. This proves *refusal*, the stronger verb in GATE-02. Offline precedent:
     `scripts/test-sandbox-run.sh` (ipv6-report evidence item).
   - **(b) Audit-flagged proof via `egress-check.sh`:** run the audit with `API_HOST=A` while the
     session contacts B; assert exit 1 with B in the VIOLATIONS table. Proves *detection*, not
     refusal; PITFALLS F4 accepts "blocked by the audit/sandbox (or at least flagged)".
   - **(c) Loopback wiremock canaries** already land in Phase 9 09-03 (BIND-05 two-origin suite,
     "a third mock receives zero requests") — Phase 14 cites them but they are not the runtime leg.
   Recommend (a)+(b): (a) for refusal, (b) fall out naturally from the per-provider runs.
   Note: loopback is always allowed in both scripts, so a *loopback-only* negative test proves
   nothing at the runtime layer — the negative target must be a public host (a 404-only endpoint
   or the other provider's real API host with no key configured; no spend occurs on a refused
   connect).
4. **Runs are live** (real key, real provider, money) → user-gated; see F5 controls below.

Known LD_PRELOAD limits to re-state in evidence notes (not fix): raw `syscall()`, io_uring,
static/setuid children, LD_PRELOAD-scrubbing children not covered; allowlisting by resolved IP
[VERIFIED: scripts/egress-check.sh:25-33]; `strace` ABSENT on this host (re-probed).

### G3. Key-leak (GATE-03, SC2)

Current `scripts/key-leak-check.sh` [VERIFIED: scripts/key-leak-check.sh:1-116, read this session]:

- `--scan` mode (the gate's step 3 and evidence scanner): pattern verbatim (line 67):
  `grep -RIlE -- "sk-FAKE-LEAKCANARY-[A-Za-z0-9-]+|sk-[A-Za-z0-9]{20,}" "$@"` — file names only,
  fail-closed on grep rc≥2 (lines 75–79). **Gap: the shape `sk-[A-Za-z0-9]{20,}` does not match
  `sk-ant-…`/`sk-proj-…` keys** (the hyphen after `ant` breaks the 20-char alphanumeric run) —
  per-provider canaries are required by GATE-03.
- Default mode: fake key `sk-FAKE-LEAKCANARY-…` (line 29), isolated HOME, one headless run
  against the real DeepSeek endpoint expecting 401, scans HOME + stdout + stderr. **Gap: fails
  open on grep error** (line 103 `if grep …; then` — ledger item IN-07, recorded in
  KNOWN-ISSUES.md "Default (no-arg) key-leak-check.sh still fails open on grep exit ≥ 2").

**Phase 9 09-05 Task 1 owns the extension** (read this session; re-verify at plan time — by
Phase 14 these should already exist): per-provider shapes `sk-(ant-|proj-)?[A-Za-z0-9_-]{16,}`
and `key=[A-Za-z0-9_-]{16,}`; a two-provider loopback session with two distinct fake keys
(`LEAKCANARY_PROVIDER_A_KEY`/`LEAKCANARY_PROVIDER_B_KEY`, 401 mock servers, keys only in the
child environment); fail-closed default mode; new `scripts/test-key-leak-check.sh` planted-leak
negative. [CITED: .planning/phases/09-…/09-05-PLAN.md:120-156]

Phase 14's job: (1) verify the 09-05 artifacts actually shipped (do not assume); (2) re-run
default + scan modes on the final tree, including `--scan` over **every new Phase 14 evidence
path** (live-smoke transcripts are the highest-risk artifacts — F5); (3) close IN-07 in
KNOWN-ISSUES/ledger if fail-closed landed; (4) keep "no key in argv" true in any new live-smoke
vehicle (env-only, per the egress-check precedent lines 66–72).

### G4. Branding / install / static release pipeline (GATE-04, SC3)

| Item | Command | Status at HEAD | Phase 14 delta |
|------|---------|----------------|----------------|
| Branding gate | `cargo test -p xai-grok-pager-bin --test branding_surface` | green in gate at `ebabcd4a` *reported*; `LEGACY_TOKENS = ["grok", "xai", "x.ai", "deepseek-build"]`, allowlist `[".deepseek-build", "DEEPSEEK_BUILD_API_KEY"]` [VERIFIED: crates/codegen/xai-grok-pager-bin/tests/branding_surface.rs:47-56] | re-run; if Phases 9–13 add deliberate legacy mentions, they extend `LEGACY_ALLOWLIST` with markers — verify the gate still fails on a reintroduced token (negative direction, per the "Looks Done" checklist) |
| Rename codemod check | `sh scripts/rename-open-build.sh --check` | exit 0, 0 unprotected lines *reported* (08-VERIF truth 4) | re-run on final tree |
| Rename codemod self-test | `sh scripts/rename-open-build.sh --self-test` | 26/26 *reported* (08-05-SUMMARY) | re-run |
| Installer harness | `sh scripts/test-install.sh` | **ALL PASS (80/80 assertions)** (executed this session; loopback-only, fake binary — safe) | re-run; covers `ob` + deprecated `dsb`, checksum-mismatch, foreign-symlink, uninstall |
| Static release aggregator | `sh scripts/check-release-pipeline.sh` | **RED at HEAD** — pins stale (see Pitfall P1); also needs actionlint+shellcheck (absent) | fix pins (21/21→22/22, 72/72→80/80, re-verify actuals at plan time), then run on an equipped host |
| Workflow structure | `python3 scripts/check-release-workflow.py` | **22/22 + fixture 5/5 PASS** (executed this session) | re-run |
| Tag shape | `python3 scripts/check-release-tag-shape.py` | **17/17 PASS** (executed this session) | re-run; note its fixtures cover `v0.1.0`/`-rc1`/`-proof1` shapes — the derive logic is generic semver, so `v0.2.0-rc1` classifies as prerelease without checker changes (re-verify) |
| Image tag guard | `sh scripts/test-guard-image-tags.sh` | 20/20 *reported* (pinned in aggregator line 71) | re-run via aggregator |
| README distribution | `python3 scripts/check-readme-distribution.py --stage install` (12/12) and `--stage container --digest <d> --visibility public` (7/7) | *reported* green in 08-05-SUMMARY | re-run; the container digest/visibility args must describe the **new** `open-build` package after the dry run |
| Homebrew formula | `python3 scripts/check-homebrew-formula.py --formula … --sums … --release-json …` | structural in-tree proof; formula carries "do not publish yet" caveat *reported* (08-VERIF truth 13) | re-run against dry-run release JSON; TAP-01 (tap publish) stays deferred to v2 |
| Distribution proof fixtures | `python3 scripts/distribution-proof.py fixtures` | 47/47 *reported* (08-VERIF deferred evidence line) | re-run offline; live subcommands (`probe/baseline/run/release/registry`) belong to the dry run |
| Evidence validator | `python3 scripts/check-distribution-evidence.py <phase_dir>` | validates 04-distribution-proof | **`ALLOWED_REQUIREMENTS = {"REL-04", "REL-05", "REL-06", "PKG-04"}` hard-coded** [VERIFIED: scripts/check-distribution-evidence.py:67] — extend/parameterize so Phase 14's GATE-* evidence items validate under the same eight-key contract |

### G5. Live smoke per backend (GATE-05, SC4)

What exists [VERIFIED: scripts/smoke-test.sh:1-50, read this session]:
- DeepSeek-only, 8 checks: key present; `GET /models`; plain + streamed headless chat; **3+ turn
  thinking tool-call chain**; usage carries `reasoning_tokens` + cache fields; flash + hidden
  alias accepted; raw `cached_tokens == prompt_cache_hit_tokens`. Key from env only, never printed.
- Live-smoke evidence precedent: `docs/evidence/02-loop-item-verification/live-smoke/` (cast +
  transcript + report.json; 8/8 and loop PASS steps) — the v0.2.0 per-backend set should mirror
  this item shape per backend.

What GATE-05 adds — per backend (ChatCompletions/DeepSeek, Messages/Anthropic,
Responses/OpenAI), each opt-in and key-gated:
- **3+ turns with tools** — smoke-test.sh check 5 covers DeepSeek; equivalent prompts needed per backend.
- **Parallel calls** — not covered anywhere live today; the "Looks Done" checklist demands a
  parallel tool-call response replayed live (wire fixtures exist from Phase 7; F1 warns fixtures
  can't catch shape drift — the live leg is the point). Provider nuance: DeepSeek rejects
  `tool_choice=required` in thinking mode (KNOWN-ISSUES Step 1; DECISIONS O3) — a parallel-call
  prompt must not force tool_choice there.
- **Reasoning replay** — per backend: DeepSeek `reasoning_content` backfill; Anthropic signed
  thinking blocks replayed on turn 2+; OpenAI `encrypted_content` replay in stateless Responses.
  Phase 10 builds the neutral replay; the live smoke proves it against the real providers
  (canary: reasoning present on a multi-turn tool session's second request — observable via
  `--debug-file` request dumps, which must be normalized + leak-scanned before commit).
- **Usage + cost** — usage fields per family (Phase 10 A5 invariant: `prompt_tokens` = full
  prompt incl. cache creation/read); cost: `estimated_cost_usd` per model (D14 amended:
  unpriced → `unpriced_models`, no estimate). Anthropic/OpenAI pricing rows must exist by
  Phase 11 or the evidence records "unpriced" honestly.
- **Default gate stays wiremock-only** — the live vehicle must be a separate opt-in script/flag
  (`LIVE_PROVIDER=anthropic`-style per PITFALLS F5), never wired into `test-gate.sh`.

Cost/leak controls (F5, mandatory in the plan): throwaway/canary keys, rotated after the run;
keys exported in the parent shell, never in the captured command or argv; transcripts normalized
(`evidence.py normalize`) and scanned (`key-leak-check.sh --scan`) **before** commit; provider,
model, date, cost estimate recorded in each item's notes.md; historical evidence never rewritten.

### G6. Docs/config truth (GATE-06, SC3)

- `config_docs` tests run inside gate step 2 (`--features config-docs`, hand-edited
  `26-config-reference.md` kept in sync; keys for removed flows go in
  `UNDOCUMENTED_REMOVED_FLOW_KEYS` — AGENTS.md §8 rule).
- Pages that must "describe the shipped surface" (SC3): `26-config-reference.md`,
  `11-custom-models.md`, `25-status-line.md` (all exist under
  `crates/codegen/xai-grok-pager/docs/user-guide/` [VERIFIED: directory listing this session]).
  Updates land with Phases 9 (registry keys, provider/model identity), 11 (`Route` status item),
  10/12 (model/capability surfaces). Phase 14 verifies; it does not author feature docs.
- Known stale doc-key issue to re-check: KNOWN-ISSUES records `[cli] grove/grove_worktree/
  nfs_worktree` rows + `DEEPSEEK_BUILD_CLONE/GROVE` names documented but inert — after the
  Phase 8 codemod these read `OPEN_BUILD_*`; decide in the docs refresh whether they move to
  `UNDOCUMENTED_REMOVED_FLOW_KEYS`.

## Evidence Conventions and the v0.2.0 Evidence Set

Contract (frozen; [VERIFIED: docs/evidence/README.md:1-176], read this session):

- Layout `docs/evidence/NN-<phase-slug>/<item-slug>/` with `<item>.cast` (asciinema v2 via
  `script -T` + `evidence.py cast`; asciinema itself never installed), `report.json`
  (eight keys, exact order: item, requirements, date, host, command, steps, artifacts, result),
  optional `notes.md`, per-step `.log` files.
- `evidence.py` subcommands: `begin/step/artifact/finish/cast/normalize` [VERIFIED:
  scripts/evidence.py:447-476]. `step` records the real exit status; `finish --result ok`
  refuses on any failed step, zero steps, or a missing artifact — "a report cannot overstate a run".
- Normalization: `<REPO>`/`<HOME>`/`<TMP>` substitution everywhere including cast data records.
  **Known defect (WINDOWS.md ledger item 1):** `/tmp/tmp.*` renders as `<TMP><TMP>.*` — display
  overlap, not a leak; Phase 14 can fix `evidence.py` (longest-prefix-once) or re-record the
  deviation; either way the ledger item gets closed or re-stated.
- Append-only: later phases add new `NN-` trees; corrections are new directories, never re-runs
  of `finish` over old ones; historical items (which say `deepseek-build`) are never rewritten (E6).
- Text-only artifacts (scan uses `grep -I`); a binary artifact would need a separate non-`-I` scan.
- After recording: `scripts/key-leak-check.sh --scan docs/evidence` must exit 0 (also gate step 3).

Prior sealing precedents to copy:
- `docs/evidence/01-truth-baseline/test-gate/` — gate cast + provenance logs + report.json.
- `docs/evidence/02-loop-item-verification/live-smoke/` — the live-key item shape: key exported
  in the parent shell, `BIN=<private copy> script -qec 'scripts/egress-check.sh' …` capture,
  steps derived by grepping the typescript; `runtime-egress/destination-check.py` re-derives the
  measurement offline from the committed transcript (no key, no network) — replicate this
  offline-recheck pattern per provider in v0.2.0.
- `docs/evidence/04-distribution-proof/` — 11 items (homebrew-formula, ghcr-baseline, tag-run,
  image-registry, image-run-blocked, tag-push, installer-proof, seal, installer-latest,
  image-run) validated by `check-distribution-evidence.py`; the `seal` item indexes the set.

**Suggested v0.2.0 tree** (planner to finalize; NN = 14 to match the phase, re-verify the
numbering choice — existing dirs are 01/02/04 from the v0.1.0 milestone):

```
docs/evidence/14-final-gates/
├── workspace-gate/          # cast of subset-mode mechanism + full-run logs + refreshed expected provenance
├── static-egress/           # --strict output + --self-test 14/14 (re-verify count)
├── runtime-egress-<provider>/   # one item per provider: cast, destination table, VIOLATIONS=0, cost note
├── egress-negative/         # unconfigured-host refusal: sandbox BLOCKED lines + audit violation exit 1
├── key-leak/                # default two-provider run + --scan over the whole evidence tree + planted-key negative
├── branding-rename/         # branding_surface + rename --check/--self-test outputs
├── install-static/          # test-install.sh 80/80 (re-verify count) + check-release-pipeline all-green
├── live-smoke-<backend>/    # per backend: cast, transcript (normalized, scanned), usage+cost, checks passed
├── release-dry-run/         # tag-run poll, asset list, SHA256SUMS verify, prove-install output, GHCR registry proof
└── seal/                    # index item (04-distribution-proof precedent)
```

## Release Dry Run (GATE-07, SC5)

**Baseline verified this session:** origin remote is still `git@github.com:coruairc/deepseek-build.git`
(works via GitHub's rename redirect; canonical is `coruairc/open-build` per STATE.md decision and
README URLs); `git ls-remote --tags origin` shows latest tags `v0.0.1-rc4`, `v0.0.1-rc5`,
`v0.1.0-proof1`, `v0.1.0-proof2` — **no `v0.2.0*` tag exists** (SC5 baseline holds).
`gh` CLI is authenticated as `coruairc` with `repo` scope, so all gh operations are *technically*
possible from this machine — they remain **author-approved actions** per team rules and the
locked "the author publishes" decision.

**What changed since AGENTS.md §6's procedure was written** (the §6 text is stale — see Docs
Refresh; all from `.github/workflows/release.yml` read this session, re-verify at plan time):

| AGENTS.md §6 says | release.yml at HEAD says |
|---|---|
| 4 native targets (2 Linux, 2 macOS) | **5**: build-linux (x86_64+aarch64 gnu), build-macos (aarch64+x86_64 darwin, macos-15 / macos-15-intel, 240-min budget), **build-windows (windows-latest, x86_64-pc-windows-msvc, zip)** |
| tarballs named `deepseek-build-<ver>-<target>.tar.gz` | `open-build-${RELEASE_VERSION}-<target>.tar.gz` + `open-build-<ver>-x86_64-pc-windows-msvc.zip` |
| version stamped via `GROK_VERSION` | `OPEN_BUILD_VERSION` (derive job → build steps); `xai-grok-version` keeps a one-release `GROK_VERSION` legacy fallback (08-VERIF truth 4); checker A22 asserts **no** step env sets `GROK_VERSION` (executed: "PASS: A22 no workflow step env sets GROK_VERSION") |
| assets: tarballs + SHA256SUMS + install.sh | + the **zip** and **install.ps1** (publish verifies all four tarballs and the zip arrived, and that both installers exist at the repo root) |
| container skipped when macOS cancels | `container` needs only `[version, build-linux]`; `publish` needs `[version, build-linux, build-macos, build-windows]`; container pushes **`ghcr.io/${{ github.repository_owner }}/open-build`** with semver+ref tags behind `scripts/guard-image-tags.sh` (prerelease never moves `:latest`) |
| example tag `v0.0.1-rc1` | dry-run tag should be `v0.2.0-rc1`-shaped (hyphen ⇒ `is_prerelease=true`, no `latest` move) |

**Updated throwaway-tag procedure (all steps after "prepare" are author-approved):**

1. *Prepare (agent):* `sh scripts/check-release-pipeline.sh` green (after pin fixes + tools);
   `python3 scripts/distribution-proof.py fixtures` green; tree committed and pushed **by the
   author** (CI builds the pushed ref — the tag must point at a commit that exists on origin);
   decide the version-bump question (below).
2. *Author:* `git tag v0.2.0-rc1 && git push origin v0.2.0-rc1`.
3. *Watch (agent with gh, read-only):* `gh run watch …`; expect 5 build legs + publish +
   container; macOS arm64 runner acquisition is flaky (KNOWN-ISSUES "Release CI capacity" —
   `v0.1.0-proof2` needed a retry); a failed leg is retried, not patched mid-run.
4. *Assert (agent):* `python3 scripts/distribution-proof.py run|release|registry` — asset names,
   `SHA256SUMS` covering 4 tarballs + zip, both installers attached, prerelease flag, GHCR digest/
   platforms/tags; then `sh scripts/prove-install.sh --version v0.2.0-rc1` (downloads the real
   asset installer, proves byte-identity with the tree installer, three-way checksum agreement,
   real install into scratch HOME, `open-build --version` prints the tag version) and
   `--latest-behaviour` if the latest-resolution contract is in scope.
5. *SHA-256-before-extraction proof (GATE-07):* `test-install.sh` already proves the
   checksum-mismatch path installs nothing (loopback); `prove-install.sh` proves the three-way
   agreement on the real asset; tarball top-level contents (binary + LICENSE + NOTICE +
   THIRD-PARTY-NOTICES + README.txt) asserted by the publish job's verify step and re-checked by
   `distribution-proof.py release`.
6. *GHCR visibility check (author):* the `open-build` image is a **new GHCR package name** (old
   one was `deepseek-build`). New packages do not inherit the old package's public visibility
   automatically [ASSUMED — GHCR behavior not verified this session]; the README's anonymous
   `docker run ghcr.io/coruairc/open-build@sha256:…` instruction only works once the author sets
   the package public (or the legacy URL redirect covers pulls — verify during the dry run with
   `distribution-proof.py registry` and an anonymous `docker pull`).
7. *Cleanup (author):* `gh release delete v0.2.0-rc1 --yes`;
   `git push origin :refs/tags/v0.2.0-rc1`; `git tag -d v0.2.0-rc1`. Published tags are never
   moved (E4 recovery rule). The GHCR package retains the rc tag unless deleted — decide whether
   the dry-run image tag is deleted or kept as proof (04-distribution-proof kept its evidence).
8. *Never:* create `v0.2.0` — SC5: "no `v0.2.0` tag exists unless the author publishes."

**Open decision — workspace version bump:** `[workspace.package] version = "0.1.0"`
[VERIFIED: Cargo.toml:106-107]. CI stamps the tag version regardless, but a source build prints
`open-build 0.1.0 (<commit>)`, and 09-PLANNING-NOTES decision 15 says the workspace stays 0.1.0
"until the author/Phase 14". A one-line bump to `0.2.0` before the dry-run tag makes source
builds, TESTING.md §1 step 4, and the release honest — recommend it, but it is a user/author
decision (it changes what `--version` prints everywhere and interacts with the leader-relaunch
version comparison noted in v0.1.0 milestone history).

## Docs Refresh Duty (GATE-08, SC5) — detected staleness hot spots

All detections are at HEAD `83594600`; re-verify at plan time (Phases 9–13 will also edit docs).

| Doc | Required update | Detected staleness (examples, not exhaustive) |
|-----|----------------|-----------------------------------------------|
| `DECISIONS.md` | **D5 reversal entry** (GATE-08, missing today); D14 amendment ✓ (landed `07cd5150`); D1/D2/O4 rename entries ✓ | D5 row verbatim: "**Provider backend = `ChatCompletions` only.** Remove `Responses` and `Messages` backends and wiring." [VERIFIED: DECISIONS.md:19] — no amendment note despite Phase 7 restoring both backends. Needs a dated v0.2.0 reversal amendment (pattern: the D1/D14 amendments). O3/O5/O6/O7 rows also predate v0.2.0 (e.g. O5 still describes four targets + "five target builds" mixed text). |
| `AGENTS.md` | §0 snapshot refresh (GATE-08 names §0 explicitly); §6 dry-run procedure; §2/§3/§7 name sweep | Title "AGENTS.md — deepseek-build handoff" (line 1); §0 "HEAD (refreshed 2026-11-25…): Phase 01 is complete. Phase 02: 02-01 and 02-04 are committed" — predates even the v0.1.0 milestone close, let alone Phases 7–8; binary described as `target/release/deepseek-build`; config dir `~/.deepseek-build`; §6 procedure is the 4-target/`deepseek-build` version (table above); §3 "What is LEFT" lists Phase 4 verify-then-fix items long since superseded; scattered `DEEPSEEK_BUILD_*` primaries (now `OPEN_BUILD_*` with legacy fallback). [VERIFIED: AGENTS.md grep, 25 hits, this session] |
| `KNOWN-ISSUES.md` | refresh with the new gates/evidence (GATE-08) | Title "KNOWN ISSUES — deepseek-build" (line 1); "Claims are against `main` at the Phase 6 freeze (2026-12-11)" — predates the rename + Phase 7/8; quotes `results=310`/`221`/`89` (now 314/225/89); "Binary … `target/release/deepseek-build`, 147 MiB"; API-key section still describes the 3-source DeepSeek-only auth (Phase 9 adds per-provider credentials); IN-07 fail-open entry must be closed once 09-05 lands; two-bash-tests + wl-copy + zsh entries stay (still true). [VERIFIED: KNOWN-ISSUES.md:1-551 read this session] |
| `TESTING.md` | refresh counts, harness tallies, per-backend live section (GATE-08 "new gates/evidence") | Status block quotes `results=310, binaries=221, doctests=89` (lines 12–20) — stale vs the expected file's 314/225/89; §5 step 29 expects "ALL PASS (72/72 assertions)" — actual is 80/80 (executed); step 30 cites `ghcr.io/coruairc/open-build … from v0.1.0-proof1` with the proof1 digest — that image was pushed under the old package name; the new-name package arrives with the first v0.2.0-era tag (verify wording); §3 needs per-backend live-smoke steps once the GATE-05 vehicle exists. [VERIFIED: TESTING.md:1-191 read this session] |
| `README.md` | mostly current (canonical URLs verified in Phase 8) | re-run `check-readme-distribution.py` both stages after the dry run; container digest line 101 points at the proof1 digest under the new name (see above). |
| User guide (`26-config-reference.md`, `11-custom-models.md`, `25-status-line.md`) | SC3: "describe the shipped surface" | updated by Phases 9/10/11 in-phase (GATE-06); Phase 14 audits final consistency + the `grove`/`clone` inert-keys question; hand-edit rule (never regenerate). |
| `docs/INTERNAL-GROK-ENV-NAMES.md` | retirement note (exists) | re-verify it reflects the final `GROK_*` allowlist state after 9–13. |

Refresh discipline: these are live docs (update), while `docs/evidence/` is historical (never
rewrite) — the E6 classification. The AGENTS.md §0 rewrite should end with the Phase-14 gate
state so the next handoff starts from truth.

## Host-Tool Gap (actionlint / shellcheck / dash / cargo-deny)

Probed this session (re-verify at plan time): **ABSENT** — actionlint, shellcheck, dash,
cargo-deny, strace, asciinema (by design), pwsh. **PRESENT** — docker, gh (authed as coruairc),
jq, perl, python3, cc, flock, script, make, protoc, rg, brew (linuxbrew at
`/home/linuxbrew/.linuxbrew`), rustc/cargo 1.94.0, 800 GB free disk.

These four have been NOT RUN since Phase 4/8 and are required by SC3/GATE-04
("actionlint and shellcheck pass") and the Phase 8 closeout obligation ("the Phase 14 final gate
must run them on an equipped host or record them again"). Options:

| Option | Mechanism | Outbound? | Verdict |
|--------|-----------|-----------|---------|
| A. Install via package manager | `brew install actionlint shellcheck` (both are homebrew-core formulae [ASSUMED — formula availability not verified this session]); `dash` via apt or brew; `cargo-deny` via `brew install cargo-deny` or `cargo install --locked cargo-deny` (compiles; ~minutes) | Downloads from Homebrew/apt/crates.io — **dev tooling, not product egress**; the D6/D13 invariant governs the *product's* runtime destinations, and `check-egress.sh` scans `crates/prod/third_party`, not the host. Still: **user decision** per team rules (dependency manifests are ask-gated; installs should be approved) | **Recommended** — one-time, makes SC3 fully green locally, evidence-recordable |
| B. CI-based check | No lint workflow exists (`release.yml` is the only workflow; verified). Adding a `ci.yml` with actionlint/shellcheck/deny jobs = new workflow (scope growth; also an outbound destination question for badges/etc. — none needed) | CI runs on GitHub infra | Fallback if installs are refused; needs author push anyway, and evidence becomes a CI run link, weaker than local sealed evidence |
| C. Record NOT RUN again | Honest per verification-honesty rules | none | Last resort — third consecutive milestone gate recorded NOT RUN; SC3 would stay partially unmet and must be re-recorded in KNOWN-ISSUES + the Phase 14 verification |
| D. Vendored static binaries | Download release binaries (actionlint/shellcheck publish them) into a scratch dir, run, delete | same download question as A | Only if brew/apt are blocked; keep out of the repo tree |

`dash -n` note: `dash` is only needed for the POSIX syntax check of `install.sh`/the `sh`
scripts; `bash -n`/`sh -n` with the system sh is a weaker substitute — record which was used.
`cargo-deny check licenses bans sources` re-validates the license posture before release
(deny.toml exists at repo root per AGENTS.md §2); it fetches the crates.io index (network) —
bundle its approval with option A.

## Deferred-Items Ledger (close-or-re-record candidates for Phase 14)

Collected from `.planning` + repo docs at HEAD; Phase 14 must either close each or honestly
re-record it (in the refreshed KNOWN-ISSUES/AGENTS + the phase VERIFICATION deferred table).

| # | Item | Source | Phase 14 disposition |
|---|------|--------|----------------------|
| 1 | Published new-name release artifacts (tarballs, container, tap) | 08-VERIF deferred #1 | Close via dry run (rc artifacts) — full publish stays author's |
| 2 | actionlint/shellcheck/dash/cargo-deny live runs | 08-VERIF deferred #2; 08-05-SUMMARY NOT RUN table | Close via Host-Tool Gap option A/B, or re-record NOT RUN (3rd time) |
| 3 | Live runtime egress session with a real key | 08-VERIF deferred #3 | Close: per-provider audits (GATE-02) — user keys required |
| 4 | `install.ps1` live run on Windows (WIN-05); WIN-03 ConPTY; WIN-06 acceptance | 08-VERIF deferred #4; STATE.md Deferred Items; DECISIONS O6 | **Cannot close on this host** (no Windows, no pwsh — re-probed). Author accepted deferral to a Windows user (2026-11-27); re-record honestly; the dry run proves the zip + SHA256SUMS structurally |
| 5 | Publish `v0.1.0` (and now `v0.2.0`) | STATE.md Deferred Items; STATE decisions | Author action — never in scope; SC5 guard: no `v0.2.0` tag from this milestone |
| 6 | REL-05 in-image sandbox (no bwrap in image) | STATE.md Deferred Items; DECISIONS O7 | Re-record as accepted-partial (container boundary is the isolation; documented) |
| 7 | CRATE-01 internal `xai-grok-*` rename | STATE.md Deferred Items; DECISIONS O4 | Stays v2; re-record |
| 8 | TAP-01 Homebrew tap publish | STATE.md Deferred Items | Stays v2 (formula caveat header already says "do not publish yet"); re-record |
| 9 | IN-07 key-leak default-mode fail-open (grep rc≥2) | STATE.md Deferred Items; KNOWN-ISSUES "API key handling" | Should be closed **by Phase 9 09-05** (fail-closed default mode); Phase 14 verifies + strikes it, or re-records if 09-05 descopeed it |
| 10 | `process_key_from_model_env_key` prints exported key in assertion failure | KNOWN-ISSUES "Build & tests" (pre-existing 2026-11-21) | Phase 9 09-05 Task 2 adds `ambient_key_never_prints_in_a_failure`; Phase 14 verifies the redaction follow-up landed or re-records |
| 11 | evidence.py `/tmp/tmp.*` double-substitution | WINDOWS.md ledger #1; KNOWN-ISSUES "Network / egress" | Fix (longest-prefix-once) in plan 1, or waive with reason via `gsd-tools windows waive` |
| 12 | Phase 7 stub arms (client.rs:1263, request_task.rs:565, session_compact_reasoning_effort_tests.rs:45) | WINDOWS.md ledger #2–4 | Superseded by real three-backend dispatch (STATE decision "[Phase 07]: the 07-01 sampler compile-order guards are now replaced"); spot-checked client.rs this session — no stub marker at the recorded line *(re-verify)*; mark fixed via `gsd-tools windows fixed <id>` after confirming each site |
| 13 | Two tests assume a bash login shell (`SHELL=/bin/bash` required for the gate) | KNOWN-ISSUES; STATE Blockers | Re-record (fix is out of Phase 14 scope); gate commands carry `SHELL=/bin/bash` |
| 14 | Sandbox bwrap failure on namespace-less hosts; hooks fake-IP DNS failure; xai-proto-build dotslash tests | KNOWN-ISSUES "Test-suite failures on the build box" | Host-environment; if they redden the final gate, record per the 09-05 precedent (host-only failure → NOT RUN/PARTIAL with log path, no refresh). This host: `/run/containerd` absent → sandbox tests expected green (re-verify) |
| 15 | Full green workspace run on a clean host never recorded post-`cc6e6948` lineage; last full-run claims are per-phase | AGENTS.md §0/§4 (old text); KNOWN-ISSUES | Closed by SC1's final-tree gate run itself |
| 16 | Legal sign-off before stable public release (O1) | DECISIONS O1 | Author action; re-record in the refreshed docs |
| 17 | Leftover `login`/`logout`/`/login` surface describing OAuth | KNOWN-ISSUES "Rebrand / config" | Not a GATE item; re-record (candidate v0.2.x cleanup) |
| 18 | Eval numbers "scripts and gates are ready but no numbers exist yet" | 12-EVAL-UPGRADE-NOTES.md:134 | Owned by Phases 12/13 (QUAL-09, TUNING.md); Phase 14 only re-records if 12/13 deferred anything |

## Agent-Executable vs Author/User-Gated

| Action | Who | Why |
|--------|-----|-----|
| Fix `check-release-pipeline.sh` stale pins; extend `check-distribution-evidence.py` allowlist; fix/waive evidence.py normalization; close WINDOWS.md #1–4 | Agent (reviewer-gated, committed by orchestrator) | Offline code/script edits; no push |
| Parameterize `egress-check.sh` per provider/model; build per-backend live-smoke vehicle; negative-test scripts | Agent | Offline script work; tested against mocks/loopback where possible |
| `cargo fmt`/`clippy`/full `test-gate.sh` (+`--refresh-expected`), `check-egress.sh --strict`/`--self-test`, `branding_surface`, `rename --check`/`--self-test`, `test-install.sh`, all Python checkers (offline subcommands), `key-leak-check.sh` (fake key; touches api.deepseek.com for a 401 — the product's own configured provider, no new destination) | Agent | Local, no approval needed; heavy runs under flock with `SHELL=/bin/bash`, disk-guard first |
| Sealing evidence items (`evidence.py begin/step/cast/artifact/finish`, normalization, leak scan) | Agent | Local file work in `docs/evidence/14-…` |
| Installing actionlint/shellcheck/dash/cargo-deny (brew/apt/cargo install) | **User decision** | Dev-tool downloads; team rules gate dependency changes; not product egress but flag explicitly |
| Supplying throwaway keys (DeepSeek/Anthropic/OpenAI), approving spend, rotating keys after | **User** | Real money; F5; keys never in argv/prompts/tracked files |
| Running the live legs (per-provider egress audits, per-backend smokes) once keys are provided | Agent executes, **user-gated checkpoint** (`human_verify_mode: end-of-phase` is configured; use an explicit checkpoint before the live wave) | Spend + key custody; transcripts must be scanned before commit |
| `git push` of commits/branch; any `git tag` + `git push origin <tag>`; `gh run watch` is read-only (agent OK); `gh release delete`; tag deletion on origin; making the new GHCR package public; publishing `v0.2.0`; workspace version bump to 0.2.0 (decision) | **Author** (gh is authed on this machine — technically possible, procedurally forbidden without explicit approval) | Team rules: never push/tag/publish without explicit user approval; STATE: "the author publishes" |
| Windows host legs (install.ps1 live, WIN-03/05/06) | **External** (Windows tester) | No Windows host; author already accepted deferral |

## Per-Success-Criterion Approach

- **SC1 (final-tree gate + refreshed counts + config-docs):** sequence: disk-guard → `cargo fmt
  --all --check` → clippy → `SHELL=/bin/bash scripts/test-gate.sh --refresh-expected` (single
  flock'd run; refresh lands in the same commit series as the final tree) → a confirming plain
  `test-gate.sh` run (the 01-truth-baseline precedent records both a refresh run and a
  confirmation run). Evidence item `workspace-gate/`. Must run **after** the last Phase 13
  target-adding commit; any later fix invalidates the stamp (re-run, never hand-edit).
- **SC2 (egress + leak):** static `--strict` + `--self-test` (offline item); per-provider
  runtime audits (one host per run, live item per provider with cost note); negative test item
  (sandbox refusal + audit flag); key-leak default two-provider run + `--scan docs/evidence`
  over everything including the new live transcripts. No wildcard, no allowlist widening, no
  self-certifying host lists derived from the config under test (F4 warning sign).
- **SC3 (branding/install/linters/docs):** branding_surface + rename checks + test-install.sh +
  fixed check-release-pipeline.sh (needs the host-tool decision) + a docs audit pass over the
  three user-guide pages against the shipped surface (`open-build inspect`, config keys, status
  items) — cite Phase 9–11 summaries as the source of what shipped, then spot-check pages.
- **SC4 (live smoke per backend):** §G5 design; opt-in scripts; throwaway keys; per-backend
  evidence items with normalized, leak-scanned transcripts; usage+cost recorded; default gate
  untouched (assert `test-gate.sh` contains no live-provider invocation).
- **SC5 (dry run + docs refresh + no v0.2.0):** §Release Dry Run procedure; docs refresh per
  §Docs Refresh hot-spot table; final assertion `git ls-remote --tags origin | grep v0.2.0` is
  empty at phase close (unless the author publishes afterwards, outside the milestone).

## Risks Mapped to the Embedded Pitfalls

| Pitfall | Phase 14 exposure | Mitigation to embed in plans |
|---------|-------------------|------------------------------|
| **F2 ambient keys** | Live waves run on a host where the developer/agent environment may export real keys; gate re-runs could resolve ambient credentials; a failing test can print one (KNOWN-ISSUES entries) | Gate + all evidence captures unset/export only inside the script's own env handling; verify 09-05's `PROVIDER_KEY_UNSETS` covers every registry name *at Phase 14 tree*; never export a real key in a captured command (02-live-smoke precedent: key exported in the parent shell before `script` starts); leak-scan every artifact before commit |
| **F3 expected counts** | `test-gate.expected` (314/225/89) will be stale after 9–13; **two other pinned-tally scripts already broke this way** (check-release-pipeline.sh) | Single refresh point in the final plan on a green tree; grep the repo for pinned-tally strings (`grep -rn "PASS (" scripts/*.sh scripts/*.py`) and reconcile each with its producer in the same commit; never hand-edit |
| **F4 egress widening** | Temptation to make the per-provider audit accept a host list, or to soften the negative test into loopback-only | One `API_HOST` per run (script contract unchanged); negative test targets a public host via the blocking sandbox guard; static denylist untouched; reviewer checklist item: diff shows no new allowlist/wildcard in any egress script |
| **F5 live-smoke cost/leak** | 3 providers × (egress audit + smoke) ≈ 6 live sessions; transcripts contain request dumps with auth headers if debug logging is careless | Throwaway keys with spend caps, rotated after; cost estimate recorded per item; `--debug-file` outputs normalized + scanned, never committed raw; key in env only; opt-in flags so nothing live enters the default gate; stop-and-ask if a needed key isn't provided (AGENTS.md §4) |
| **E4 release coupling** | Dry run on a tree whose workflow/installer/checker tallies drifted (already true at HEAD: aggregator red); new GHCR package name; install.ps1 never executed anywhere | Fix the aggregator before the dry run; run `distribution-proof.py fixtures` + `check-release-tag-shape.py` pre-tag; expect macOS runner flakiness (retry, per KNOWN-ISSUES capacity note); GHCR visibility checkpoint with the author; `prove-install.sh` three-way checksum proof on the real rc asset; never move/delete published tags other than the throwaway rc |
| **"Looks done but isn't" checklist** | Items most relevant at Phase 14: *Gates* ("verify by running them, never by inference"), *Release* (old installer still installs old releases — README documents historical-tag pinning), *Rename* (branding gate fails on a reintroduced token — negative direction) | The plan's verification steps run the actual commands and quote exit codes/tallies; the seal evidence item indexes every other item; the verifier re-runs the offline subset independently (08-VERIFICATION precedent) |

## Common Pitfalls (phase-execution specific)

1. **P1 — Stale pinned tallies (already true at HEAD).** `check-release-pipeline.sh` dies at
   step 3 (`21/21` pinned vs `22/22` actual) and would die again at step 6 (`72/72` vs `80/80`).
   [VERIFIED: executed both producers this session; pins read at scripts/check-release-pipeline.sh:65,81]
   The script's own header rule: "Update a tally in the same change as the checker it counts."
   Phase 8's cleanup wave violated it. Fix early (plan 1), and audit every other pinned tally.
2. **P2 — Double-flock deadlock.** `test-gate.sh` re-execs under `flock -w 900
   /tmp/team-build.lock` itself; wrapping it in another flock on the same file deadlocks
   (09-05-PLAN Task 3 calls this out). Related: the **wl-copy lock-inheritance gotcha**
   (KNOWN-ISSUES 2026-12-15): a daemonized `wl-copy` can hold the lock fd after builds end —
   diagnose with `fuser -v /tmp/team-build.lock`, kill only that holder. Long gate runs should
   be backgrounded with polling, not blocked on.
3. **P3 — zsh gate failures.** Ambient `SHELL=/usr/bin/zsh` fails exactly two shell-dependent
   tests; every full-gate invocation needs `SHELL=/bin/bash`.
4. **P4 — Refreshing counts on a dirty/red tree.** `--refresh-expected` refuses on red, but a
   *dirty* tree refresh stamps is non-reproducible (the file records `tree: dirty`); commit all
   Phase 9–13 work before the final refresh.
5. **P5 — Evidence overstatement.** `finish --result ok` refuses failed/zero steps and missing
   artifacts, but only if you use it: don't hand-write `report.json`; don't record a cast and a
   report from different runs; corrections are new items, never edits (frozen-artifact rule).
6. **P6 — Leaking through evidence.** Debug logs from live runs can contain request headers;
   normalize + scan before `git add`; `grep -I` skips binaries — keep artifacts text-only.
7. **P7 — Dry-run coupling to an unpushed tree.** CI builds the pushed tag's commit; a local-only
   commit under the tag is impossible — the author must push the branch state before tagging.
8. **P8 — Treating Phase 9's planned artifacts as present.** 09-05 *plans* the per-provider
   canaries/scrub array; Phase 14 plans must read the actual scripts at plan time, not this
   research or the 09 plans (the executor may deviate; deviations get recorded in summaries).
9. **P9 — Rewriting history.** Old evidence and old released installers keep the old name on
   purpose (E6); docs-wide greps for `deepseek-build` must allowlist `docs/evidence/**`,
   LICENSE/NOTICE family, and the documented legacy-fallback literals.

## Environment Availability

Probed this session (re-verify at plan time):

| Dependency | Required By | Available | Version/Notes | Fallback |
|------------|------------|-----------|---------------|----------|
| rustc/cargo | GATE-01 | ✓ | 1.94.0 (pinned) | — |
| bash | gate shell | ✓ | `SHELL=/bin/bash` prefix required | — |
| flock | test-gate serialization | ✓ | /usr/bin/flock | — |
| disk ≥150 GB | test-gate floor | ✓ | 800 GB free | — |
| python3, perl, jq, cc, make, protoc, rg, script | gates/evidence/checkers | ✓ | — | — |
| actionlint | GATE-04/SC3 | ✗ | absent | install (user decision) / CI / NOT RUN |
| shellcheck | GATE-04/SC3 + 09-05 verify steps | ✗ | absent | same |
| dash | POSIX `sh -n` checks | ✗ | absent | `sh -n` with system sh (weaker; record) |
| cargo-deny | license/bans/sources pre-release | ✗ | absent | install / NOT RUN (license posture unchanged since the 2026-11 audit otherwise) |
| docker | container legs (optional locally) | ✓ | /usr/local/bin/docker | CI container job is the real proof |
| gh (authed) | dry-run watch/assert | ✓ | account coruairc, repo scope | read-only uses only without author approval |
| brew (linuxbrew) | host-tool install channel | ✓ | /home/linuxbrew/.linuxbrew | apt / vendored binaries |
| strace | kernel-level egress ground truth | ✗ | absent | LD_PRELOAD audit (documented limits) |
| pwsh / Windows host | install.ps1 live (WIN-05) | ✗ | absent | structural proof only; deferred to Windows tester (author accepted) |
| asciinema | casts | ✗ (by design) | evidence.py cast from `script -T` | — |
| Live provider keys (DeepSeek/Anthropic/OpenAI) | GATE-02 runtime, GATE-05 | ✗ (not provided) | — | user checkpoint; without them those legs are recorded NOT RUN with reason |

**Missing with no fallback (blocking SC2/SC3/SC4 legs):** provider keys (user), Windows host
(deferred by author), the four lint tools (user decision). Everything else is available.

## Validation Architecture

(nyquist_validation = true in .planning/config.json [VERIFIED: .planning/config.json read this session])

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo test (workspace, Rust 1.94.0) + POSIX shell/Python gate scripts |
| Config file | `rust-toolchain.toml`, `.cargo/config.toml`, `clippy.toml`; scripts under `scripts/` |
| Quick run command | `scripts/test-gate.sh --package <crate>` (SUBSET mode — explicitly "not the phase gate") |
| Full suite command | `SHELL=/bin/bash scripts/test-gate.sh` (~tens of minutes; flock'd; disk-guard 150 GB) |

### Phase Requirements → Test Map
| Req | Behavior | Test type | Automated command | Exists at HEAD? |
|-----|----------|-----------|-------------------|-----------------|
| GATE-01 | full green + counts | integration | `SHELL=/bin/bash scripts/test-gate.sh [--refresh-expected]` | ✅ (counts will need refresh) |
| GATE-02 static | denylist zero | static scan | `scripts/check-egress.sh --strict && scripts/check-egress.sh --self-test` | ✅ |
| GATE-02 runtime | one host/provider; refusal | live audit + negative | `API_HOST=<h> MODEL=<m> scripts/egress-check.sh` (parameterization **to build**); `OPEN_BUILD_EGRESS_HOST=<A> scripts/sandbox-run.sh …` negative | ❌ Wave/plan 1 builds the vehicle |
| GATE-03 | canaries + fail-closed | live(fake-key) + scan | `scripts/key-leak-check.sh` (two-provider after 09-05) + `--scan docs/evidence` + `scripts/test-key-leak-check.sh` | ⚠️ partial until 09-05 lands |
| GATE-04 | branding/install/lint | unit + harness | `cargo test -p xai-grok-pager-bin --test branding_surface`; `sh scripts/test-install.sh`; `sh scripts/check-release-pipeline.sh` (after pin fix + tools) | ⚠️ aggregator red at HEAD |
| GATE-05 | per-backend live smoke | live, opt-in | new per-backend vehicle (extend `smoke-test.sh` pattern) | ❌ plan 1 builds; live run user-gated |
| GATE-06 | config docs truth | feature tests | gate step 2 (`--features config-docs`) + page audit | ✅ mechanism; pages land with 9–11 |
| GATE-07 | dry run | external CI | throwaway tag + `distribution-proof.py run/release/registry` + `prove-install.sh --version TAG` | ✅ scripts exist (fixtures 47/47 *reported*) |
| GATE-08 | docs truth | review | hot-spot table audit + `check-readme-distribution.py` | ✅ checkers exist; edits are the work |

### Sampling Rate
- Per plan commit: the narrowest relevant subset (`test-gate.sh --package …`, targeted script self-tests).
- Per wave: offline checker battery (`check-egress --self-test`, `rename --self-test`, Python checkers, `test-install.sh`).
- Phase gate: full sequence in plan "offline sweep", live legs in their checkpointed plan, final
  `--refresh-expected` + confirmation run + seal item before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `scripts/egress-check.sh` per-provider parameterization (+ negative-test script)
- [ ] per-backend live-smoke vehicle (opt-in, key-gated, cost-recording)
- [ ] `scripts/check-release-pipeline.sh` pin repair (21/21→22/22, 72/72→80/80 — re-verify actuals)
- [ ] `scripts/check-distribution-evidence.py` requirements allowlist extension for GATE-*
- [ ] evidence.py `/tmp/tmp.*` normalization fix (or ledger waiver)
- [ ] host-tool installs (user decision gate before the lint leg)

## Security Domain

(security_enforcement = true, ASVS L1 [VERIFIED: .planning/config.json])

| ASVS Category | Applies | Standard Control in this phase |
|---------------|---------|-------------------------------|
| V2 Authentication | yes (indirect) | per-provider credential proofs re-run; no auth code authored in 14 |
| V5 Input Validation | yes | negative tests (planted leak, unconfigured host, checksum mismatch, reintroduced brand token) are the phase's product |
| V6 Cryptography | no new | SHA-256 verification-before-extraction re-proven (installer + prove-install three-way) |
| V7 Error/Logging | yes | leak scan over every artifact; redaction spot-checks (`debug_redacts_api_key` precedent); no key in argv/logs/panic text |
| V14 Config | yes | `config_docs` sync; fail-closed defaults re-verified via gates |

Threat patterns (STRIDE) the phase itself must not introduce: key exposure through evidence
artifacts (Information Disclosure — scan-before-commit); false-green gates through stale pins or
hand-edited counts (Tampering/Repudiation — provenance-stamped refresh only); egress widening
(Elevation of Privilege — denylist untouched, one host per audit); unapproved publication
(Repudiation — author-only tag/push).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | New GHCR package `open-build` does not inherit the old package's public visibility; author must set it (or the redirect covers pulls) | Release Dry Run step 6 | README container instructions 404/pull-denied after dry run; caught by the registry proof + anonymous pull during the dry run |
| A2 | actionlint/shellcheck/dash/cargo-deny are installable via the host's brew/apt channels | Host-Tool Gap option A | Fall back to option B/C/D; SC3 leg re-recorded NOT RUN |
| A3 | `check-release-tag-shape.py`'s v0.1.0-named fixtures are version-generic enough for a `v0.2.0-rc1` dry-run tag without checker edits | Gate Inventory G4 | Small checker update joins plan 1's repair list |
| A4 | Phase 9 09-05 delivers the per-provider canaries/scrub as planned, so Phase 14 re-runs rather than builds them | G3 | Plan 1 absorbs the key-leak extension work (scope shift; the plan must read the actual scripts first) |
| A5 | The 16 pre-existing clippy warnings do not grow into errors via Phases 9–13 | SC1 | Clippy leg needs a fix wave before the final gate |
| A6 | The `v0.2.0` milestone wants a workspace version bump to 0.2.0 at/before the dry run | Release Dry Run | Dry-run assets still stamp from the tag; only source-build `--version` honesty and TESTING §1 wording are affected; author decides |
| A7 | Parallel tool calls are elicitable on all three live providers without forced `tool_choice` (DeepSeek forbids `required` in thinking mode) | G5 | Prompt engineering per backend; worst case a backend's parallel-call check is recorded partial with reason |

## Open Questions for the Planner

1. **Host-tool route:** install (option A, user decision) vs CI workflow vs third NOT RUN record?
   Ask the user at discuss/plan time — SC3 wording ("actionlint and shellcheck pass") is
   unsatisfiable without one of the first two.
2. **Live-leg key custody:** which providers will the author actually fund for GATE-02/GATE-05?
   If Anthropic/OpenAI keys are not provided, SC2/SC4 shrink to the DeepSeek leg + wiremock
   proofs, and the verification must record the others NOT RUN with the stop-and-ask rule
   ("the live smoke test needs a key not provided", AGENTS.md §4). Get this answered **before**
   the live wave, not during.
3. **Version bump:** does Phase 14 bump `[workspace.package] version` to `0.2.0` (and who
   commits it)? Interacts with the dry-run tag and TESTING/README wording.
4. **Evidence numbering:** `14-final-gates` vs continuing the v0.1.0 `NN` convention — pick one
   and state it in the item `notes.md` (README says phase items live under `NN-<phase-slug>`).
5. **Negative-test target host:** which public host plays "unconfigured provider B" in the
   refusal test (the other provider's real API host with no key configured is the most honest;
   confirm no spend/auth-attempt concerns)?
6. **Dry-run cleanup policy:** delete the rc GHCR image tag/package after the dry run, or keep
   as sealed proof (04-distribution-proof kept its registry evidence)?
7. **WINDOWS.md ledger mechanics:** confirm `gsd-tools windows fixed/waive` is the right closure
   channel for items #1–4 and who runs it (orchestrator).

## Suggested Plan / Wave Breakdown (sequential; parallelization=false in config)

| Plan | Title | Content | Gating |
|------|-------|---------|--------|
| 14-01 | Gate-infrastructure repair + extension | Fix check-release-pipeline pins (re-derive actuals first); extend check-distribution-evidence allowlist; parameterize egress-check.sh per provider + negative-test script; per-backend live-smoke vehicle (offline-tested against wiremock/mocks); evidence.py normalization fix or waiver; close WINDOWS.md #1–4 | fully agent-executable, offline |
| 14-02 | Host-tool resolution + static lint leg | user decision on installs; run actionlint/shellcheck/dash/cargo-deny; fixed `check-release-pipeline.sh` end-to-end green | checkpoint for the install decision |
| 14-03 | Offline final-tree sweep + evidence | fmt/clippy/full gate + `--refresh-expected` on the final green tree + confirmation run; static egress + self-tests; rename checks; branding; test-install; Python checkers; key-leak scan; seal items `workspace-gate/`, `static-egress/`, `branding-rename/`, `install-static/` | agent-executable; must be the LAST offline step after any tree change (else re-run) |
| 14-04 | Live legs (user-gated) | per-provider runtime audits (one host per run) + negative refusal test + per-backend live smokes; normalize + leak-scan + seal `runtime-egress-*/`, `egress-negative/`, `live-smoke-*/`, `key-leak/`; record provider/model/date/cost; rotate keys after | checkpoint: user provides throwaway keys + spend approval; stop-and-ask if absent |
| 14-05 | Release dry run + docs truth + ledger closeout | author pushes branch + throwaway tag `v0.2.0-rc1`; agent watches/asserts (distribution-proof run/release/registry, prove-install); GHCR visibility checkpoint; cleanup (author); docs refresh (DECISIONS D5 reversal + O-row sweep, AGENTS §0/§6, KNOWN-ISSUES, TESTING counts/tallies/per-backend §3); final `git ls-remote` no-`v0.2.0` assertion; seal `release-dry-run/` + `seal/`; re-run leak scan over all new evidence; final test-gate confirmation if any file changed after 14-03 | author-gated checkpoint for every push/tag/delete; docs edits agent-executable |

Dependency note: 14-03's expected-count stamp is invalidated by any later tree change — if 14-04/14-05
modify tracked files (they add evidence; docs edits change docs), re-run the confirming plain
gate (not necessarily a re-refresh, since evidence/docs don't add test targets — but verify the
count is unchanged; if a live-leg fix adds a test, refresh again on green).

## Runtime State Inventory (release/registry state touching the rename)

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| Stored data | none — Phase 14 writes only docs/evidence + docs; no datastore migrations | none |
| Live service config | GitHub repo renamed (`coruairc/open-build`; local remote still old URL, redirect works — verified via `git ls-remote` this session); GHCR old package `deepseek-build` (proof1 image public); **new package `open-build` created at first dry-run push, visibility default unknown (A1)**; no `v0.2.0*` tags on origin (verified) | author: verify/set package visibility after first push; optionally repoint local remote URL (cosmetic) |
| OS-registered state | none (no cron/services) | none |
| Secrets/env vars | live legs need throwaway `DEEPSEEK_API_KEY`/`ANTHROPIC_API_KEY`/`OPENAI_API_KEY` (or Phase 9's provider-scoped names — re-verify the registry's env_key config at plan time); nothing persisted | user provides + rotates; scripts keep keys env-only |
| Build artifacts | `target/release/open-build` absent at research time — key-leak default mode and live legs need `cargo build --release -p xai-grok-pager-bin` first (under flock, disk-guard) | build in 14-03/14-04 |

## Sources

### Primary (HIGH confidence — read or executed this session)
- Repo files read in full: `scripts/test-gate.sh`, `scripts/test-gate.expected`,
  `scripts/check-egress.sh`, `scripts/key-leak-check.sh`, `scripts/egress-check.sh`,
  `scripts/check-release-pipeline.sh`, `TESTING.md`, `KNOWN-ISSUES.md`,
  `docs/evidence/README.md`, `.planning/STATE.md`, `.planning/ROADMAP.md` (Phase 9–14 sections),
  `.planning/REQUIREMENTS.md` (GATE block), `.planning/research/PITFALLS.md` (E4–E6, F1–F5,
  checklists), `09-PLANNING-NOTES.md`, `09-05-PLAN.md`, `08-VERIFICATION.md` (excerpt),
  `08-05-SUMMARY.md` (excerpt), `.github/workflows/release.yml` (structure + container job),
  `scripts/test-install.sh`/`smoke-test.sh`/`prove-install.sh`/`check-release-tag-shape.py`/
  `check-distribution-evidence.py` (headers), `branding_surface.rs` (header), `DECISIONS.md`
  (D-rows/O-rows), `AGENTS.md` (grep), `.planning/WINDOWS.md`, `.planning/config.json`
- Executed this session (read-only/offline): `check-release-workflow.py` (22/22),
  `check-release-tag-shape.py` (17/17), `sh scripts/test-install.sh` (80/80), host-tool probes,
  `git ls-remote --tags origin`, `git status`/`git log`, disk/df
- Evidence trees inspected: `docs/evidence/01-truth-baseline/`, `02-loop-item-verification/`,
  `04-distribution-proof/` (listings + one report.json)

### Secondary (MEDIUM)
- Phase 8 *reported* run results (08-05-SUMMARY tables, 08-VERIFICATION truth table) — used only
  where labelled *reported*; Phase 14 re-runs everything anyway
- Staged research for Phases 10–13 (`/tmp/opencode/research-staging/`) for ownership boundaries
  (live smoke → Phase 14; wiremock default)

### Tertiary (LOW)
- `[ASSUMED]` items in the Assumptions Log (GHCR visibility behavior, brew formula availability,
  parallel-call elicitation)

## Metadata

**Confidence breakdown:**
- Current gate inventory/status: HIGH — files read and offline checkers executed this session
- Post-Phase-9..13 deltas: MEDIUM — based on committed plans (09-05) and staged research; plans can deviate
- Release/GHCR external behavior: MEDIUM/LOW — workflow read, but the new-package visibility and redirect behaviors are only provable during the dry run (A1, A3)

**Research date:** 2026-12-15
**Valid until:** plan time for Phase 14 (every anchor re-verified then); structurally valid ~30 days, but Phases 9–13 invalidate all counts/tallies/line anchors as they land.
