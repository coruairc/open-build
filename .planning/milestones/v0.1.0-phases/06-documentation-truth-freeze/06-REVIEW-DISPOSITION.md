---
phase: 06
review: 06-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: Critical
    disposition: fixed
    title: "Auth is documented as env-only with no interactive key entry; the frozen tree prompts for and stores a key"
  - id: CR-02
    severity: Critical
    disposition: fixed
    title: "The installer checklist expects 39 assertions; the harness now prints 58/58"
  - id: CR-03
    severity: Critical
    disposition: fixed
    title: "TESTING says Windows has no artifact; the Windows zip is published on v0.1.0-proof2"
  - id: CR-04
    severity: Critical
    disposition: fixed
    title: "TESTING claims v0.0.1-rc1 … rc5 are published prereleases; only rc4 and rc5 are"
  - id: WR-01
    severity: Warning
    disposition: fixed
    title: "KNOWN-ISSUES anchors its claims to a tree that predates the frozen tree and contradicts its own 2026-12-11 sections"
  - id: WR-02
    severity: Warning
    disposition: fixed
    title: "The \"non-test build is green\" evidence reports a 1.0.45 binary, contradicting the 0.1.0 version section"
  - id: WR-03
    severity: Warning
    disposition: fixed
    title: "The SSRF ticket describes a gap that is already fixed"
  - id: WR-04
    severity: Warning
    disposition: fixed
    title: "TESTING's `/think` and `Ctrl+E` description is stale against the frozen code"
  - id: WR-05
    severity: Warning
    disposition: fixed
    title: "The claimed user-guide `.grok/` documentation gap is not present in the cited pages"
  - id: WR-06
    severity: Warning
    disposition: fixed
    title: "The config reference has no `[clone]` keys"
  - id: WR-07
    severity: Warning
    disposition: fixed
    title: "The README does not state the Windows sandbox tier and still says no Windows artifact exists"
  - id: WR-08
    severity: Warning
    disposition: fixed
    title: "`publish` does not wait for \"all four builds\" on the proof2 workflow, which includes Windows"
  - id: WR-09
    severity: Warning
    disposition: fixed
    title: "The disk-budget guidance's \"lower threshold\" example is the default, and the gate's 150 GB floor is undocumented"
  - id: WR-10
    severity: Warning
    disposition: fixed
    title: "TESTING says §6 records the frozen-tree gate; §6 records neither the result nor the declared shell"
  - id: WR-11
    severity: Warning
    disposition: fixed
    title: "The \"xai-fast-worktree case below\" does not exist"
open: 0
total: 15
recorded: 2026-12-11T21:30:00.000Z
---

# Phase 06: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | Critical | fixed | orchestrator fix pass 2026-12-11 — TESTING step 7, KNOWN-ISSUES API key/first-run/sign-in entries, DECISIONS D13 now document the masked TUI prompt and the 0600 saved credential |
| CR-02 | Critical | fixed | orchestrator fix pass 2026-12-11 — TESTING step 29 and KNOWN-ISSUES now say 58/58 (re-ran `sh scripts/test-install.sh`: ALL PASS (58/58)) |
| CR-03 | Critical | fixed | orchestrator fix pass 2026-12-11 — TESTING "Not exercised yet" now names the Windows host checks; README Windows install/uninstall lines corrected |
| CR-04 | Critical | fixed | orchestrator fix pass 2026-12-11 — TESTING step 32 now says rc4/rc5 releases, rc2/rc3 tags, rc1 the deleted dry-run |
| WR-01 | Warning | fixed | orchestrator fix pass 2026-12-11 — KNOWN-ISSUES header re-anchored to the Phase 6 freeze (2026-12-11) and the 2026-12-11 gate |
| WR-02 | Warning | fixed | orchestrator fix pass 2026-12-11 — KNOWN-ISSUES non-test-build entry now reports `deepseek-build 0.1.0` |
| WR-03 | Warning | fixed | orchestrator fix pass 2026-12-11 — SSRF ticket marked closed; `is_blocked_ip` blocks 198.18.0.0/15 and the range test asserts it |
| WR-04 | Warning | fixed | orchestrator fix pass 2026-12-11 — `/think` described as the visibility switch; Ctrl+E toggles the selected thinking block |
| WR-05 | Warning | fixed | orchestrator fix pass 2026-12-11 — bullet replaced with the real `.grok/` fallback and `.grok-plugin/` residual |
| WR-06 | Warning | fixed | orchestrator fix pass 2026-12-11 — bullet now names the `[cli]` grove rows and `DEEPSEEK_BUILD_*` env names, no `[clone]` section |
| WR-07 | Warning | fixed | orchestrator fix pass 2026-12-11 — README states the Windows zip on v0.1.0-proof2 and the `off`-only sandbox; KNOWN-ISSUES sentence now true |
| WR-08 | Warning | fixed | orchestrator fix pass 2026-12-11 — KNOWN-ISSUES says publish waits for three build jobs (five target builds) |
| WR-09 | Warning | fixed | orchestrator fix pass 2026-12-11 — TESTING disk-guard bullet gives the 60 GB default and the gate's 150 GB floor |
| WR-10 | Warning | fixed | orchestrator fix pass 2026-12-11 — TESTING status block and §6 record the frozen-tree result and the `SHELL=/bin/bash` requirement |
| WR-11 | Warning | fixed | orchestrator fix pass 2026-12-11 — dangling "case below" replaced with the crate example |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
