# Phase 6 Freeze Record

**Frozen commit:** `75246e38fca6733e7fa91b9a87f90d95af244f4f` (the third re-cut; supersedes the second re-cut `cb55da64`, the first re-cut `573805d4`, and the first cut `479e0248`, none of which is the frozen tree)
**Marker tag:** `deepseek-build-freeze-2026-11-27` (annotated, message "DeepSeek entity freeze")
**Cut and pushed:** 2026-12-11, plan 06-05 (the tag name carries the author's 2026-11-27 decision date)

This file and `06-05-SUMMARY.md` were written after the first cut and are updated by every re-cut.
From the first re-cut onward they are **part of the frozen tree** — at the final freeze commit they
are reachable from `deepseek-build`, the marker tag and `open-build`. (The original design, where
they were committed after the refs and sat outside the frozen tree, applied only to the first cut
at `479e0248`.)

## Re-cut (2026-12-11)

The first cut (`479e0248`) was moved after the phase's security audit found four stale
current-state statements **inside** it, each contradicting the tree it was meant to describe:

1. `DECISIONS.md` O6 said Windows was "Open (Phase 5, 0/5) … no tagged run has produced a
   Windows `.zip`", while `REQUIREMENTS.md` marked WIN-01/02/04 complete and the `.zip` had
   shipped on `v0.1.0-proof2` (2026-11-27, before the freeze).
2. `DECISIONS.md` O8 said ACC-01 was "Open and blocking", while the signed acceptance note was
   already in the same tree.
3. `KNOWN-ISSUES.md`'s Windows-tier section repeated the no-zip / WIN-01…06-pending claims.
4. `06-SUMMARY.md` still said 06-05 was pending.

The author chose a re-cut over fixing forward: the corrections were committed on `main`, and
`deepseek-build`, `deepseek-build-freeze-2026-11-27` and `open-build` were all moved to the
corrected commit (branches force-pushed with lease; the annotated tag recreated). The product
tree is byte-identical across the re-cut — every correction is documentation or planning data —
so the pre-freeze checklist below remains valid for the frozen product tree. The new frozen
commit is `573805d4f54d4d587047230225d0038209153ca6`; the refs were pushed `479e0248..573805d4`
for the two branches (`--force-with-lease`) and the tag was recreated (old object `accdaaa5` →
`c335d50c`) with the old object pinned in the push lease.

## Assertions — re-cut (2026-12-11)

```
$ git rev-parse deepseek-build-freeze-2026-11-27^{}
573805d4f54d4d587047230225d0038209153ca6
$ git rev-parse deepseek-build
573805d4f54d4d587047230225d0038209153ca6
$ git rev-parse open-build
573805d4f54d4d587047230225d0038209153ca6

$ git ls-remote origin refs/heads/deepseek-build refs/heads/open-build 'refs/tags/deepseek-build-freeze-2026-11-27*'
573805d4f54d4d587047230225d0038209153ca6  refs/heads/deepseek-build
573805d4f54d4d587047230225d0038209153ca6  refs/heads/open-build
c335d50c0f8b997e21d8d0b02c908899b2d8cc57  refs/tags/deepseek-build-freeze-2026-11-27
573805d4f54d4d587047230225d0038209153ca6  refs/tags/deepseek-build-freeze-2026-11-27^{}

$ git tag -l 'v*'                     # the marker is not among them
v0.0.1-rc2 v0.0.1-rc3 v0.0.1-rc4 v0.0.1-rc5 v0.1.0-proof1 v0.1.0-proof2

$ gh run list --workflow=release.yml --limit 3   # unchanged; no run from the re-cut pushes
completed  success    release  release  v0.1.0-proof2  push  45846745156  56m30s  2026-11-27T08:11:25Z
completed  success    release  release  v0.1.0-proof1  push  45724842211  1h2m6s  2026-11-25T23:54:21Z
completed  cancelled  rc5: ...  release  v0.0.1-rc5    push  40148719903  1h32m36s  2026-10-25T00:57:37Z

$ gh release view v0.1.0
release not found            (exit 1)
$ git ls-remote --tags origin refs/tags/v0.1.0
                             (empty: absent)

$ git ls-remote origin refs/heads/deepseek 'refs/tags/deepseek-v0.1-snapshot*'
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/heads/deepseek
68d8590f3c7b0551284786b8166db536e91eb358  refs/tags/deepseek-v0.1-snapshot
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/tags/deepseek-v0.1-snapshot^{}
```

**Repository identity note.** GitHub's canonical name for `origin` is now
`coruairc/open-build` (public); `github.com/coruairc/deepseek-build` redirects to it. The refs
above live in that repository, so the DeepSeek entity is the `deepseek-build` branch and its
marker tag inside the renamed repository. Older URLs still resolve through GitHub's rename
redirect; the rename itself was an external change, not performed by this plan.

## Second re-cut (2026-12-11, after code review)

The code-review gate found four Critical and eleven Warning documentation contradictions still
present at the first re-cut (`573805d4`): auth documented as env-only with no interactive key
entry (the TUI prompts for a masked key and saves it), an installer count of 39 instead of 58,
"no Windows artifact" while the `.zip` shipped on `v0.1.0-proof2`, and a false `rc1…rc5` release
history — plus eleven stale statements (an old header anchor, a `1.0.45` binary, a fixed SSRF
ticket, the `/think` description, the `.grok/` guide pages, `[clone]` keys, the README Windows
tier, "all four builds", the disk-guard example, §6's missing gate result, and a dangling
cross-reference). All were corrected on `main` (`d148a12c`) with `06-REVIEW.md` and
`06-REVIEW-DISPOSITION.md` recording the findings and their fixes. Because the frozen tree is
this phase's documentation deliverable, the freeze refs were moved again to the corrected
commit; the product tree is still byte-identical. The new frozen commit is
`cb55da640d1820a4c1bffb5eb5c94f0d93abcde1`; the refs were pushed `573805d4..cb55da64` for the two
branches (`--force-with-lease`) and the tag was recreated (old object `c335d50c` → `b319e6ef`)
with the old object pinned in the push lease.

## Assertions — second re-cut (2026-12-11)

```
$ git rev-parse deepseek-build-freeze-2026-11-27^{}
cb55da640d1820a4c1bffb5eb5c94f0d93abcde1
$ git rev-parse deepseek-build
cb55da640d1820a4c1bffb5eb5c94f0d93abcde1
$ git rev-parse open-build
cb55da640d1820a4c1bffb5eb5c94f0d93abcde1

$ git ls-remote origin refs/heads/deepseek-build refs/heads/open-build 'refs/tags/deepseek-build-freeze-2026-11-27*'
cb55da640d1820a4c1bffb5eb5c94f0d93abcde1  refs/heads/deepseek-build
cb55da640d1820a4c1bffb5eb5c94f0d93abcde1  refs/heads/open-build
b319e6ef1c4eb8697ae79efef2084276f8cb0256  refs/tags/deepseek-build-freeze-2026-11-27
cb55da640d1820a4c1bffb5eb5c94f0d93abcde1  refs/tags/deepseek-build-freeze-2026-11-27^{}

$ git tag -l 'v*'                     # the marker is not among them
v0.0.1-rc2 v0.0.1-rc3 v0.0.1-rc4 v0.0.1-rc5 v0.1.0-proof1 v0.1.0-proof2

$ gh run list --workflow=release.yml --limit 3   # unchanged; no run from the re-cut pushes
completed  success    release  release  v0.1.0-proof2  push  45846745156  56m30s  2026-11-27T08:11:25Z
completed  success    release  release  v0.1.0-proof1  push  45724842211  1h2m6s  2026-11-25T23:54:21Z
completed  cancelled  rc5: ...  release  v0.0.1-rc5    push  40148719903  1h32m36s  2026-10-25T00:57:37Z

$ gh release view v0.1.0
release not found            (exit 1)
$ git ls-remote --tags origin refs/tags/v0.1.0
                             (empty: absent)

$ git ls-remote origin refs/heads/deepseek 'refs/tags/deepseek-v0.1-snapshot*'
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/heads/deepseek
68d8590f3c7b0551284786b8166db536e91eb358  refs/tags/deepseek-v0.1-snapshot
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/tags/deepseek-v0.1-snapshot^{}
```

## Third re-cut (2026-12-11, after the phase verifier)

The phase verifier found one documentation gap in the second re-cut (`cb55da64`): this record
claimed that it and `06-05-SUMMARY.md` were "not part of the frozen tree", but both were already
reachable from all three refs (the claim had been true only for the first cut at `479e0248`). The
same check surfaced small wording defects: `06-05-SUMMARY.md` still named `479e0248` as the
resolved ref, `06-SECURITY.md` recorded `573805d4` as the ref value, `TESTING.md` step 29 expected
`(58 assertions)` while the harness prints `(58/58 assertions)`, `DECISIONS.md`'s Phase-1 row
quoted the 308/219 counts without a historical label, and the `REQUIREMENTS.md` per-phase table
omitted FREEZE-04. All were corrected on `main`; the freeze refs were moved a final time to the
corrected commit. The product tree is still byte-identical. The final frozen commit is
`75246e38fca6733e7fa91b9a87f90d95af244f4f`; the refs were pushed `cb55da64..75246e38` for the
two branches (`--force-with-lease`) and the tag was recreated (old object `b319e6ef` → `26e1f8c3`)
with the old object pinned in the push lease.

## Assertions — third re-cut (2026-12-11)

```
$ git rev-parse deepseek-build-freeze-2026-11-27^{}
75246e38fca6733e7fa91b9a87f90d95af244f4f
$ git rev-parse deepseek-build
75246e38fca6733e7fa91b9a87f90d95af244f4f
$ git rev-parse open-build
75246e38fca6733e7fa91b9a87f90d95af244f4f
$ git rev-parse deepseek-build-freeze-2026-11-27
26e1f8c311df4a6f9b90bb0420dc91a2e41cbfca

$ git ls-remote origin refs/heads/deepseek-build refs/heads/open-build 'refs/tags/deepseek-build-freeze-2026-11-27*'
75246e38fca6733e7fa91b9a87f90d95af244f4f  refs/heads/deepseek-build
75246e38fca6733e7fa91b9a87f90d95af244f4f  refs/heads/open-build
26e1f8c311df4a6f9b90bb0420dc91a2e41cbfca  refs/tags/deepseek-build-freeze-2026-11-27
75246e38fca6733e7fa91b9a87f90d95af244f4f  refs/tags/deepseek-build-freeze-2026-11-27^{}

$ git tag -l 'v*'                     # the marker is not among them
v0.0.1-rc2 v0.0.1-rc3 v0.0.1-rc4 v0.0.1-rc5 v0.1.0-proof1 v0.1.0-proof2

$ gh run list --workflow=release.yml --limit 3   # unchanged; no run from the re-cut pushes
completed  success    release  release  v0.1.0-proof2  push  45846745156  56m30s  2026-11-27T08:11:25Z
completed  success    release  release  v0.1.0-proof1  push  45724842211  1h2m6s  2026-11-25T23:54:21Z
completed  cancelled  rc5: ...  release  v0.0.1-rc5    push  40148719903  1h32m36s  2026-10-25T00:57:37Z

$ gh release view v0.1.0
release not found            (exit 1)
$ git ls-remote --tags origin refs/tags/v0.1.0
                             (empty: absent)

$ git ls-remote origin refs/heads/deepseek 'refs/tags/deepseek-v0.1-snapshot*'
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/heads/deepseek
68d8590f3c7b0551284786b8166db536e91eb358  refs/tags/deepseek-v0.1-snapshot
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/tags/deepseek-v0.1-snapshot^{}
```

## Refs

| Ref | Object | Peeled commit |
|---|---|---|
| branch `deepseek-build` | — | `75246e38fca6733e7fa91b9a87f90d95af244f4f` |
| tag `deepseek-build-freeze-2026-11-27` (annotated) | `26e1f8c311df4a6f9b90bb0420dc91a2e41cbfca` (earlier objects `b319e6ef`, `c335d50c`, `accdaaa5` superseded) | `75246e38fca6733e7fa91b9a87f90d95af244f4f` |
| branch `open-build` | — | `75246e38fca6733e7fa91b9a87f90d95af244f4f` |
| branch `deepseek` (untouched) | — | `4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b` |
| tag `deepseek-v0.1-snapshot` (untouched) | `68d8590f3c7b0551284786b8166db536e91eb358` | `4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b` |

`open-build`'s charter is the deferred work: the provider abstraction / bring-your-own provider
and key, OpenCode's harness layer folded into grok-build, routing, `ci.yml`, and the Windows
tester's findings.

## Assertions — first cut (superseded 2026-12-11 by the re-cut)

```
$ git rev-parse deepseek-build-freeze-2026-11-27^{}
479e024814a1787f4c228dc7f1e587f50f2d86ae
$ git rev-parse deepseek-build
479e024814a1787f4c228dc7f1e587f50f2d86ae

$ git tag -l 'deepseek-build-freeze-*'
deepseek-build-freeze-2026-11-27
$ git tag -l 'v*'
v0.0.1-rc2
v0.0.1-rc3
v0.0.1-rc4
v0.0.1-rc5
v0.1.0-proof1
v0.1.0-proof2

$ gh run list --workflow=release.yml --limit 5   # identical before the tag push and after
completed  success    release  release  v0.1.0-proof2  push  45846745156  56m30s  2026-11-27T08:11:25Z
completed  success    release  release  v0.1.0-proof1  push  45724842211  1h2m6s  2026-11-25T23:54:21Z
completed  cancelled  rc5: ...  release  v0.0.1-rc5    push  40148719903  1h32m36s  2026-10-25T00:57:37Z
completed  cancelled  xai-proto-build: ...  release  v0.0.1-rc4  push  40111152104  1h32m24s  2026-10-24T16:21:05Z
completed  failure    fix(proto-build): ...  release  v0.0.1-rc3  push  40107003473  1h35m9s  2026-10-24T15:26:49Z

$ gh release view v0.1.0
release not found            (exit 1)
$ git ls-remote --tags origin refs/tags/v0.1.0
                             (empty: absent)

$ git ls-remote origin 'refs/tags/deepseek-v0.1-snapshot*'
68d8590f3c7b0551284786b8166db536e91eb358  refs/tags/deepseek-v0.1-snapshot
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/tags/deepseek-v0.1-snapshot^{}
$ git ls-remote origin 'refs/tags/deepseek-build-freeze-2026-11-27*'
accdaaa547c251c8cee889228e46e4c75db34705  refs/tags/deepseek-build-freeze-2026-11-27
479e024814a1787f4c228dc7f1e587f50f2d86ae  refs/tags/deepseek-build-freeze-2026-11-27^{}
$ git ls-remote --heads origin refs/heads/deepseek-build refs/heads/open-build
479e024814a1787f4c228dc7f1e587f50f2d86ae  refs/heads/deepseek-build
479e024814a1787f4c228dc7f1e587f50f2d86ae  refs/heads/open-build
$ git ls-remote origin refs/heads/deepseek
4b305bd0c1ab2fbb55468df14ab6a7e94d7c8d0b  refs/heads/deepseek
```

The marker does not match `v*`; no release workflow run was created by the tag push; `v0.1.0`
remains unpublished; both superseded refs are unchanged.

## Pre-freeze checklist (run at `479e0248`; product tree identical in the re-cut)

| # | Command | Result |
|---|---|---|
| 1 | `scripts/disk-guard.sh 150` | exit 0 — `disk-guard: 845 GB free on the target filesystem (minimum 150 GB)` |
| 2 | `scripts/test-gate.sh --log-dir /tmp/gate-06-freeze` (run 1, inherited `SHELL=/usr/bin/zsh`) | **GATE FAIL** — see the gate note below; step 2 PASS, counts and leak scan PASS |
| 3 | `env SHELL=/bin/bash scripts/test-gate.sh --log-dir /tmp/gate-06-freeze-bash` (run 2) | **GATE PASS**, exit 0 — `results=310`, `binaries=221`, `doctests=89`; `results == binaries + doctests == expected`; step 1 PASS, step 2 (`config-docs`) PASS, leak scan PASS |
| 4 | `scripts/check-egress.sh --strict` | exit 0 — `HARD egress gate: OK`; no SOFT hits (the three test-only strings carry the reasoned, line-scoped `egress-allow:` marker) |
| 5 | `cargo test -p xai-grok-pager-bin --test branding_surface` | exit 0 — `3 passed; 0 failed` |
| 6 | `scripts/key-leak-check.sh` | exit 0 — `PASS  fake key absent from 52 saved file(s) and captured output` |
| 7 | `scripts/key-leak-check.sh --scan docs/evidence` | exit 0 — `PASS  no key-shaped string in: docs/evidence` |
| 8 | `cargo-deny check licenses bans sources` | exit 0 — `bans ok, licenses ok, sources ok` |
| 9 | `python3 scripts/check-readme-distribution.py --stage install` | exit 0 — `12/12 PASS` |
| 10 | `python3 scripts/check-readme-distribution.py --stage container --digest sha256:8f5c484ed067143aab93aa90b1441101fd643a37924f1868eeaaa103d1f199be` | exit 0 — `7/7 PASS` |
| 11 | `sh scripts/check-release-pipeline.sh` | exit 0 — workflow 21/21, artifact fixture 5/5, image-guard 20/20, tag-shape 17/17, installer 58/58, `release-pipeline: all gates PASS` |
| 12 | evidence index links (`docs/evidence/README.md`, `docs/evidence/04-distribution-proof/README.md`) | all relative targets resolve; the GitHub Actions run link is external and was not checked offline |
| 13 | Phase-2 runtime-egress re-derivation (`destination-check.py` over the committed transcript) | exit 0 — `parsed 4 rows; API_CONNECTS=7; WEB_FETCH_CONNECTS=1` |
| 14 | `python3 scripts/check-distribution-evidence.py docs/evidence/04-distribution-proof --self-test` | **9/10 reports validate** — see the Phase-4 evidence note below |

Run 2 totals: step 1 `32019 passed; 0 failed; 389 ignored` summed across result lines
(`310` counted targets; one raw result line is a nested re-run); step 2 `6214 passed; 0 failed;
4 ignored`.

### Gate note: two runs, one declared environment

Run 1 failed with exactly two tests, both shell-environment dependent:

- `xai-grok-tools`: `computer::local::terminal::tests::draining_foreground_command_survives_a_kill`
  — `signal=Some("cancelled")`; the zsh static-shell init can exceed the test's 500 ms window.
- `xai-grok-workspace`:
  `sandbox::real_wiring_tests::off_starts_no_proxy_and_the_real_child_sees_no_sandbox` — the test
  asserts the bash `-O extglob -c` argv, while the zsh path invokes `/usr/bin/zsh -c …`.

Each passes under `SHELL=/bin/bash` in isolation (3/3 and 1/1 repetitions), which is the
environment the recorded 2026-11-23/11-26 green runs used — the tests are unchanged in the
`xai-grok-tools` crate since that refresh. The product itself executed the zsh command and
produced its output. Run 2 is the frozen-tree gate result; the portability gap and the failing
test's child-environment dump are recorded in `KNOWN-ISSUES.md` (2026-12-11 entries).

### Phase-4 evidence note (recorded, not rewritten)

The live validator passes every item report and artifact hash except one: the `seal` item's
recorded sha256 for the shared index `docs/evidence/04-distribution-proof/README.md`
(`78828b22…`) no longer matches the file (`d3d04000…`). The recorded hash was correct at seal
commit `13002b2f` (verified with `git show 13002b2f:… | sha256sum`); commit `530f8728`
(the REL-05 pull-and-run reconcile, 2026-11-26) later updated that index. The evidence
convention freezes a finished item's report, so the seal report was not rewritten and no
evidence file was modified. The seal's substantive claims were re-observed during this
checklist: `v0.1.0` absent, `deepseek` and `deepseek-v0.1-snapshot` still at `4b305bd0`, no
`:latest` claim contradicted by the registry item.

## What is proven

- The frozen commit's full suite is green under the declared environment: 310 targets
  (`results == binaries + doctests == expected`), step 2 `config-docs` green, leak scan green.
- Closed egress: `check-egress.sh --strict` exit 0, the three test-only strings suppressed by
  reasoned line-scoped markers; the runtime egress audit and its committed transcript are
  unchanged.
- Branding surface green; key-leak check and evidence scan green; `cargo-deny` clean.
- Distribution docs and pipeline: README assertions 12/12 and 7/7; static release pipeline green
  (workflow 21/21, guard 20/20, tag shape 17/17, installer 58/58).
- The Phase-1 and Phase-2 verification records were refreshed and committed
  (`105685ca`): Phase 1 passed 24/24, Phase 2 passed 11/11 with the stale `test-gate.expected`
  gap closed.

## Deliberately partial / open

- **REL-05 stays partial.** The published image was pulled by index digest and ran a real
  headless tool turn (evidence: `docs/evidence/04-distribution-proof/image-run/`), but the image
  ships no `bwrap`, so `--sandbox` cannot be enforced inside the container. This is recorded in
  README, `KNOWN-ISSUES.md` and the evidence index.
- **Windows stays open for a Windows tester.** WIN-03 (ConPTY), WIN-05 (installer executed) and
  WIN-06 (acceptance record) are open; WIN-01/02/04 are closed and the `.zip` is published on
  `v0.1.0-proof2`. Nothing claims a Windows acceptance.
- **Router-level test gap (issue #1).** `deepseek-build/session/switch_agent` is tested at the
  handler level only; there is still no test at the top-level ext-method router. Recorded in
  `KNOWN-ISSUES.md`.
- **Shell-dependent tests.** Two tests assume a bash login shell and fail under zsh; recorded in
  `KNOWN-ISSUES.md` with the isolated reproduction. This is a test-portability gap, not a product
  regression (the zsh path executed the command).
- **Phase-4 seal index hash drift.** Recorded above; the seal report is frozen by convention.

## Evidence

- Phase 1: `docs/evidence/01-truth-baseline/` (`test-gate`, `ipv6-report`, `cost-estimate`,
  `determinism`).
- Phase 2: `docs/evidence/02-loop-item-verification/` (`live-smoke`, `runtime-egress`,
  `key-leak`, `permission-prompt`, `permission-mode`, `resume-fidelity`, `plan-read-only`).
- Phase 4: `docs/evidence/04-distribution-proof/` (nine items + `seal`; index at
  `docs/evidence/04-distribution-proof/README.md`).
- Phase 6 docs truth: `d47d93c8` (TESTING.md, KNOWN-ISSUES.md) and `b95e401f` (expected output
  of the egress step).
- Acceptance: `docs/acceptance-2026-11-26.md` (ACC-01, signed before any freeze ref existed).
