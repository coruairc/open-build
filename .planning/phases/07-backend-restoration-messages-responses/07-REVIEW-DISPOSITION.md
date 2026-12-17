---
phase: 07
review: 07-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "Unknown Responses items are replayed in the wrong output order"
  - id: CR-02
    severity: critical
    disposition: fixed
    title: "Redacted thinking is parsed and then dropped, so the next Messages turn cannot echo it"
  - id: CR-03
    severity: critical
    disposition: fixed
    title: "An opaque item aborts subagent turn scanning and drops every later turn"
  - id: CR-04
    severity: critical
    disposition: fixed
    title: "Messages compaction accepts a refusal as the new summary"
  - id: WR-01
    severity: warning
    disposition: fixed
    title: "`conversation_item_to_chat_message` panics on a persisted variant"
  - id: WR-02
    severity: warning
    disposition: fixed
    title: "Hosted Responses calls other than web/x/code-interpreter are dropped on replay"
  - id: WR-03
    severity: warning
    disposition: fixed
    title: "Prefire fingerprint ignores opaque payload bytes"
open: 0
total: 7
recorded: 2026-12-17T00:33:53.810Z
---

# Phase 07: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | fixed | 07-REVIEW-FIX.md |
| CR-02 | critical | fixed | 07-REVIEW-FIX.md |
| CR-03 | critical | fixed | 07-REVIEW-FIX.md |
| CR-04 | critical | fixed | 07-REVIEW-FIX.md |
| WR-01 | warning | fixed | 07-REVIEW-FIX.md |
| WR-02 | warning | fixed | 07-REVIEW-FIX.md |
| WR-03 | warning | fixed | 07-REVIEW-FIX.md |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
