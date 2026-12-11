# Phase 6 — Summary (docs reconciled; acceptance signed; freeze cut)

| Plan | State |
|---|---|
| 06-01 DECISIONS/TESTING | complete |
| 06-02 KNOWN-ISSUES | complete |
| 06-03 user guide | complete |
| 06-04 author acceptance (ACC-01) | complete — `docs/acceptance-2026-11-26.md` signed; follow-up verified 2026-11-27 |
| 06-05 verification refresh + checklist + branch/marker (FREEZE-01/02/03) + `open-build` (FREEZE-04) | **complete** — 01/02 verification records refreshed (passed, 24/24 and 11/11), pre-freeze checklist green on the frozen tree, `deepseek-build` + the non-triggering marker + `open-build` cut and pushed |

Docs now describe the tree that exists: the prerelease, the image that runs and cannot sandbox,
the Windows tier (packaging released on `v0.1.0-proof2`; WIN-03/05/06 still need a Windows
tester), and the `.deepseek` project dir. Nothing is claimed that the tree does not show.

The acceptance gate is satisfied: the author's 20–30 minute TUI session is signed in
`docs/acceptance-2026-11-26.md`, and no branch or marker tag existed before it. The egress-gate
strings that once blocked FREEZE-03 are resolved — the three test-only lines carry the
line-scoped, reasoned `egress-allow:` marker and `scripts/check-egress.sh --strict` exits 0
(2026-11-27).

The freeze is cut: `deepseek-build` and the annotated non-triggering tag
`deepseek-build-freeze-2026-11-27` point at the frozen commit, and `open-build` is cut from
`main` at the same commit. The pre-freeze checklist ran on the frozen tree — the workspace gate
passed under `SHELL=/bin/bash` (`results=310 == binaries=221 + doctests=89`), with the zsh
portability failures and the Phase-4 seal-hash drift recorded rather than papered over. Full
detail: `06-FREEZE.md`.

What remains is outside this phase: the author publishes `v0.1.0`; a Windows tester runs WIN-03/
WIN-05/WIN-06; REL-05 stays partial (the image ships no `bwrap`); and `open-build` carries the
deferred work (provider abstraction, the OpenCode harness layer, routing, `ci.yml`).
