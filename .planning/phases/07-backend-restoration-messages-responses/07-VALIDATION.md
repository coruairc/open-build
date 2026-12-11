---
phase: "7"
slug: "backend-restoration-messages-responses"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-11"
---

# Phase 7 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in test harness + `wiremock 0.6.5` + `axum` mock + `xai-grok-test-support` |
| **Config file** | none — standard `cargo test`; integration files under `crates/codegen/xai-grok-sampler/tests/` and `crates/codegen/xai-grok-shell/tests/` |
| **Quick run command** | `cargo test -p xai-grok-sampling-types --lib && cargo test -p xai-grok-sampler --lib` |
| **Full suite command** | `flock -w 900 /tmp/team-build.lock scripts/test-gate.sh` (then `--refresh-expected` on green) |
| **Estimated runtime** | ~15–30 min for the full gate; unit runs under 2 min per crate |

---

## Sampling Rate

- **After every task commit:** the touched crate's `cargo test -p <crate> --lib`
- **After every plan wave:** `cargo test -p xai-grok-sampler --tests && cargo test -p xai-grok-sampling-types --lib && cargo check -p xai-grok-pager-bin`
- **Before `/gsd-verify-work`:** full `scripts/test-gate.sh` green, then `--refresh-expected`
- **Max feedback latency:** ~120 s per quick run

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 7-01-01 | 07-01 | 1 | BACKEND-01 | T-7-01 / — | Unknown backend values stay fatal | unit | `cargo test -p xai-grok-sampling-types --lib api_backend` | ❌ W0 | ⬜ pending |
| 7-01-02 | 07-01 | 1 | BACKEND-05 | T-7-02 / — | Truncation/refusal beats tool intent | unit | `cargo test -p xai-grok-sampling-types --lib stop_reason` | ❌ W0 | ⬜ pending |
| 7-01-03 | 07-01 | 1 | BACKEND-02 | T-7-03 / — | `max_tokens` validated; no unbounded request | unit | `cargo test -p xai-grok-sampling-types --lib messages_request_validation` | ❌ W0 | ⬜ pending |
| 7-02-01 | 07-02 | 2 | BACKEND-02, REASON-06 | T-7-04 / — | Anthropic key only in `x-api-key`; no key in logs | wiremock + unit | `cargo test -p xai-grok-sampler --lib stream::messages` | ❌ restore | ⬜ pending |
| 7-02-02 | 07-02 | 2 | BACKEND-03, REASON-06 | T-7-04 / — | Responses key only in auth header; no `[DONE]` assumption | wiremock + unit | `cargo test -p xai-grok-sampler --lib stream::responses` | ❌ restore | ⬜ pending |
| 7-02-03 | 07-02 | 2 | BACKEND-06 | T-7-05 / — | Chat Completions suite unchanged | regression | `cargo test -p xai-grok-sampler --test chat_completions_wire` | ✅ | ⬜ pending |
| 7-03-01 | 07-03 | 3 | BACKEND-04 | T-7-06 / — | Unknown events/items never abort a turn | unit + fixture | `cargo test -p xai-grok-sampler --test sse_decode` | ❌ W0 | ⬜ pending |
| 7-03-02 | 07-03 | 3 | BACKEND-05 | T-7-02 / — | Incomplete tool call never executed | unit + shell | `cargo test -p xai-grok-sampler --lib stop && cargo test -p xai-grok-shell --lib turn` | ❌ W0 | ⬜ pending |
| 7-03-03 | 07-03 | 3 | BACKEND-06, REASON-06 | T-7-07 / — | N parallel calls produce N validated results | wiremock + property | `cargo test -p xai-grok-sampler --test messages_wire --test responses_wire --test sse_decode` | ❌ W0 | ⬜ pending |
| 7-04-01 | 07-04 | 4 | BACKEND-07 | T-7-08 / — | Side calls dispatch per backend; no cross-provider key | shell unit + session | `cargo test -p xai-grok-shell --lib session::helpers::session_compact` | ❌ W0 | ⬜ pending |
| 7-04-02 | 07-04 | 4 | BACKEND-07 | T-7-08 / — | Session completes on Messages/Responses | integration | `cargo test -p xai-grok-shell --test test_non_chat_backends` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/codegen/xai-grok-sampler/tests/messages_wire.rs` — request-byte and raw-SSE conformance
- [ ] `crates/codegen/xai-grok-sampler/tests/responses_wire.rs` — request-byte and raw-SSE conformance
- [ ] `crates/codegen/xai-grok-sampler/tests/sse_decode.rs` — tolerant decode, stop table, parallel identity, byte-boundary property
- [ ] `crates/codegen/xai-grok-sampler/tests/fixtures/{messages,responses}/*.sse` — raw provider bytes (text, thinking+signature, tool_use, parallel calls, refusal, max_tokens, incomplete, unknown event, unknown item, ping, in-band error)
- [ ] `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs` — session-level three-turn loop and side-call dispatch
- [ ] Restore `stream/messages_tests.rs` and inline tests in `stream/responses.rs`
- [ ] Restore `conversation/{messages,responses}_tests.rs` and `test_support.rs`
- [ ] Refresh `scripts/test-gate.expected` after the first fully green workspace run (F3)
- [ ] No framework install; all harnesses exist

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Live provider smoke (optional) | BACKEND-02/03 | Needs real provider keys and network; the default gate is wiremock only | With a throwaway key, run a 3-turn tool session against the real Messages/Responses endpoint and record a normalized transcript |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
