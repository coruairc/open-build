---
phase: "06"
slug: "documentation-truth-freeze"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-11"
---

# Phase 6 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| Documentation record → frozen git refs | The freeze commit, branch and marker tag are published; what they state about the tree is a trust claim | Release/acceptance/version claims; no secrets |
| Local test environment → gate logs | A failing test can print a child process environment into a local gate log | Ambient environment variables (potential credentials) — local only, never committed |
| Planning config → commit guard | `.planning/config.json` carries `git.allow_default_branch_commits: true` so the sequential dispatch can commit on `main` | Planning-only flag; no product effect |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| SPOOF-06-01 | Spoofing (release trigger) | Marker tag `deepseek-build-freeze-2026-11-27` | high | mitigate | Annotated tag, non-`v*` name; `release.yml` triggers only on `on.push.tags: ['v*']` and `workflow_dispatch`; `gh run list --workflow=release.yml` unchanged after the tag push; `v0.1.0` remains unreleased and untagged | closed |
| TAMPER-06-01 | Tampering (ref integrity) | `deepseek-build`, marker tag, `open-build`, untouched `deepseek`/`deepseek-v0.1-snapshot` | high | mitigate | Branch = tag peel = `75246e38…` (the audit observed the second re-cut `573805d4`; the refs were re-cut a third time after the verifier's record-consistency gap — see `06-FREEZE.md`); `deepseek` and `deepseek-v0.1-snapshot` still `4b305bd0…`; reflogs show creation after the 2026-11-26 acceptance; re-cuts pushed with `--force-with-lease` and the tag's old object pinned | closed |
| TAMPER-06-02 | Tampering (source / supply chain) | Phase commits | high | mitigate | Phase commits change only `*.md` and `.planning/*.json`; no `.rs/.toml/.sh/.ps1/.yml/.yaml/.lock` outside `.planning`; `release.yml`, `check-egress.sh`, `test-gate.sh` and the expected file are untouched by phase commits | closed |
| TAMPER-06-03 | Tampering (egress gate) | `scripts/check-egress.sh --strict` | high | mitigate | Exit 0 with `HARD egress gate: OK`; exactly three reasoned, line-scoped `egress-allow:` markers, all test-only; mechanism verified non-vacuous; the script is unchanged by phase commits | closed |
| REPUD-06-01 | Repudiation (acceptance / verification records) | Acceptance note and verification refresh | high | mitigate | `a88fc788` (signed acceptance) is an ancestor of the frozen commit; verification reports committed (`105685ca`) with `verified` stamps preceding the commit and no later edits; both reports disclose deferred checks | closed |
| INFO-06-01 | Information disclosure (committed artifacts) | Committed docs and planning records | high | mitigate | `scripts/key-leak-check.sh --scan docs .planning` and scoped root-doc/phase scans PASS; no `sk-` shapes or credential assignments in phase commit patches; the local gate log is redacted and never committed | closed |
| INFO-06-02 | Information disclosure (residual test diagnostic) | Failing sandbox test in a local gate log | medium | accept | The test prints the child environment on failure; local-only artifact, no commit, no `ci.yml`. Documented at `KNOWN-ISSUES.md` (2026-12-11 entries) with the "scrub known credential variables" follow-up | open — below high threshold (non-blocking) |
| ELEV-06-01 | Elevation of privilege (workflow guard) | `git.allow_default_branch_commits: true` | low | accept | Documented in `06-05-SUMMARY` as the guard's documented override for the sequential main-tree dispatch; planning-only, no product effect | open — below high threshold (non-blocking) |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-06-01 | INFO-06-02 | A failing test can print its child environment into a local gate log. The artifact is local, never committed, and the exposure path is documented with a scrub follow-up; future runs must scrub known credential variables before sharing a log. | Recorded from the gsd-security-auditor's `accept` disposition — below the high block threshold, no author gate required | 2026-12-11 |
| R-06-02 | ELEV-06-01 | Enabling commits on the protected default branch is required for the sequential main-tree dispatch and is the commit guard's documented override; it changes no product behavior. | Recorded from the gsd-security-auditor's `accept` disposition — below the high block threshold, no author gate required | 2026-12-11 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-11 | 8 | 6 | 2 (both accepted, below high threshold) | gsd-security-auditor (retroactive-STRIDE, ASVS L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-11
