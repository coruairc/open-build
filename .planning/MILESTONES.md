# Milestones

## v0.1.0 The Freeze (Shipped: 2026-12-11)

**Delivered:** Made the finished DeepSeek-only agent honest and provable — a green count-asserted suite, a verified daily loop and egress boundary, proven distribution artifacts, and an author-accepted TUI — then froze it on `deepseek-build` at `75246e38` without publishing `v0.1.0`.

**Phases completed:** 1–4, 5.1, 5.2 and 6 (Phase 5 deferred to a Windows host) — 33 of 34 plans, 53 tasks

**Key accomplishments:**
- Sandbox deny materialization fixed: a deny candidate under a non-traversable parent is skipped while every other resolution error stays fatal; `deny_paths_e2e` green unmodified.
- Honest, count-asserted test gate (`results == binaries + doctests == expected`, 310 = 221 + 89) with the `restore_fetch` flake closed by a bounded 5 s/20 ms process-death poll and a committed 35/35 repetition.
- Daily loop proven on a real model-driven session with a throwaway key: live smoke, measured egress (provider + `web_fetch` host + AF_UNIX only, zero violations), key-leak scans, permission prompt/denial, plan mode and resume.
- Release pipeline split and distribution proven from real prereleases: Linux x86_64/aarch64 and both macOS tarballs inside the budget, the GHCR image pulled by digest and run, `install.sh`/`install.ps1` and the Homebrew formula proven; no `:latest`, `v0.1.0` unpublished.
- Docs reconciled and the author's signed 20–30 minute TUI acceptance committed; the freeze cut at `75246e38` — branch `deepseek-build`, non-triggering marker `deepseek-build-freeze-2026-11-27`, and `open-build` at the same commit.
- Windows at a named tier: zip published and checksum-verified on `v0.1.0-proof2`; the sandbox refuses every profile but `off`.

**Stats:**
- 531 files changed (365 added, 165 modified, 1 deleted); +61,850 / −1,159 lines
- +7,792 / −459 Rust lines
- 8 phases (7 archived phase directories), 33 of 34 plans, 53 tasks
- 20 days (2026-11-21 → 2026-12-11), 194 commits

**Git range:** `88ffb4c7` (project init) → `1946391d` (post-freeze transition)

**Closeout type:** `override_closeout` — no phase carried a current passed verification at close:
Phases 1/2/6 had passed reports that went stale when Phase 6 and the transition edited covered
docs/state; Phases 3/4/5/5.1/5.2 have no `VERIFICATION.md`; Phase 5 is deferred to a Windows host.
Audit items resolved at close: 4 (3 egress fixtures, 1 unrelated gate failure); 0 carried forward.

**Known Gaps:**
- `REL-05` (Partial) — the container image ships no bwrap, so the in-image sandbox clause is unmet; the in-image turn itself is proven.
- `WIN-03` (Pending) — the ConPTY TUI session needs a Windows host.
- `WIN-05` (Partial) — `install.ps1` is authored and published, not executed.
- `WIN-06` (Pending) — the Windows acceptance record needs a Windows host and a tag run.
- Phase 5 is 4/5 plans; 05-05 (Windows acceptance) is blocked.
- Verification overrides: 8 phases (see Closeout type).

**Retained by deviation:** `v0.1.0-proof1` and its GHCR tags (the milestone's only macOS artifacts);
no cleanup was performed. `v0.1.0` remains unpublished — the author publishes it.

**What's next:** the author publishes `v0.1.0`; a Windows tester closes WIN-03/05/06; `open-build`
(provider registry, bring-your-own-provider) is the next milestone.

---
