---
phase: 07-backend-restoration-messages-responses
fixed_at: 2026-12-17T00:33:30Z
review_path: /home/cein_orourke/Projects/open-build/.planning/phases/07-backend-restoration-messages-responses/07-REVIEW.md
iteration: 1
findings_in_scope: 7
fixed: 7
skipped: 0
status: all_fixed
---

# Phase 07: Code Review Fix Report

**Fixed at:** 2026-12-17T00:33:30Z
**Source review:** `/home/cein_orourke/Projects/open-build/.planning/phases/07-backend-restoration-messages-responses/07-REVIEW.md`
**Iteration:** 1

**Summary:**
- Findings in scope: 7
- Fixed: 7
- Skipped: 0

## Fixed Issues

### CR-01: Unknown Responses items are replayed in the wrong output order

**Status:** fixed: requires human verification
**Files modified:** `crates/codegen/xai-grok-sampling-types/src/conversation.rs`, `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs`, `crates/codegen/xai-grok-sampler/src/stream/responses.rs`
**Commit:** 588df58b
**Applied fix:** `response_to_conversation_items_indexed` pairs each kept sibling with its provider output index (the collapsed assistant owns the first message or function-call index). Unknown items stripped by `split_output_items` are merged by that index instead of being inserted immediately before the trailing assistant. A stream test covers an unknown item before a reasoning sibling and another after it.

### CR-02: Redacted thinking is parsed and then dropped, so the next Messages turn cannot echo it

**Status:** fixed: requires human verification
**Files modified:** `crates/codegen/xai-grok-sampling-types/src/conversation.rs`, `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs`, `crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs`, `crates/codegen/xai-grok-sampling-types/src/messages.rs`, `crates/codegen/xai-grok-sampler/src/stream/messages.rs`, `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs`
**Commit:** 6362fdb9
**Applied fix:** A `redacted_thinking` block is retained as a `Reasoning` sibling whose id is `msg_redacted_thinking` and whose `encrypted_content` is the opaque blob. `build_messages_request` emits `ContentBlock::RedactedThinking` for that sentinel without requiring a signature. Signed thinking and foreign Responses reasoning are unchanged.

### CR-03: An opaque item aborts subagent turn scanning and drops every later turn

**Status:** fixed: requires human verification
**Files modified:** `crates/codegen/xai-grok-subagent-resolution/src/context.rs`
**Commit:** dd2637d9
**Applied fix:** `count_complete_turns` skips `OpaqueOutputItem` in both the pre-assistant and post-assistant sibling loops, matching `render_item_to_background`.

### CR-04: Messages compaction accepts a refusal as the new summary

**Status:** fixed: requires human verification
**Files modified:** `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs`, `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs`
**Commit:** 7b947ca7
**Applied fix:** A Messages `refusal` stop returns `CompactFailure::Deterministic` before `CompactOutput` is built, including when the refusal streamed text. A mock-server test covers the non-empty refusal path.

### WR-01: `conversation_item_to_chat_message` panics on a persisted variant

**Status:** fixed
**Files modified:** `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs`, `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions_tests.rs`, `crates/codegen/xai-grok-shell/src/bin/chat-history-downgrade.rs`
**Commit:** f1605f11
**Applied fix:** `OpaqueOutputItem` maps to an empty assistant message instead of `unreachable!`. The downgrade bin skips `opaque_output_item` rows, matching `conversation_to_chat_messages`.

### WR-02: Hosted Responses calls other than web/x/code-interpreter are dropped on replay

**Status:** fixed: requires human verification
**Files modified:** `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs`, `crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs`
**Commit:** d9530557
**Applied fix:** MCP, file-search, computer, shell, compaction, and the other previously dropped output items are persisted as `OpaqueOutputItem { backend: Responses }` by re-serializing the typed item. `build_responses_input_json` then replays them. Original unknown JSON fields are already gone at deserialize time; this keeps the fields the pinned enum models.

### WR-03: Prefire fingerprint ignores opaque payload bytes

**Status:** fixed: requires human verification
**Files modified:** `crates/codegen/xai-grok-shell/src/session/compaction.rs`, `crates/codegen/xai-grok-shell/src/session/compaction_two_pass_prefire_helper_tests.rs`
**Commit:** ca7442de
**Applied fix:** `fingerprint_prefix` hashes the opaque item's backend discriminant and serialized JSON in addition to the variant tag.

## Verification

Gates ran in the main checkout (`workflow.use_worktrees` is false; no isolated worktree). Commands, after `scripts/disk-guard.sh` (796 GB free):

- `cargo test -p xai-grok-sampler --lib stream::responses::tests` — 34 passed
- `cargo test -p xai-grok-sampling-types --lib conversation::responses` — 45 passed
- `cargo test -p xai-grok-sampling-types --lib redacted_thinking` — 2 passed
- `cargo test -p xai-grok-sampler --lib redacted_thinking` — 1 passed
- `cargo test -p xai-grok-subagent-resolution --lib count_complete_turns` — 5 passed
- `cargo test -p xai-grok-shell --lib messages_compaction_refusal_is_not_a_summary` — 1 passed
- `cargo test -p xai-grok-sampling-types --lib conversation_item_to_chat_message_does_not_panic_on_opaque_item` — 1 passed
- `cargo test -p xai-grok-shell --bin chat-history-downgrade opaque_output_item_is_skipped` — 1 passed
- `cargo test -p xai-grok-sampling-types --lib hosted_calls_replay_as_opaque_output_items` — 1 passed
- `cargo test -p xai-grok-shell --lib fingerprint_` — 15 passed (includes the new opaque-payload case)

Heavy `cargo` runs were wrapped in `flock -w 900 /tmp/team-build.lock`. Logic fixes are marked for human verification because syntax and these unit tests do not prove every replay order.

---

_Fixed: 2026-12-17T00:33:30Z_
_Fixer: the agent (gsd-code-fixer)_
_Iteration: 1_
