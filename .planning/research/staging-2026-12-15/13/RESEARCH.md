# Phase 13: Harness Quality and Coding Effectiveness — Research

**Researched:** 2026-12-15
**Domain:** Agent-harness mechanisms (verification gating, context economy, edit discipline, subagents, planning) in the `open-build` Rust workspace + eval measurement
**Confidence:** HIGH for current-state code map (read from source this session); MEDIUM for effect-size claims (inherited from `.planning/research/HARNESS-QUALITY.md`, itself source-tagged)

> No `13-CONTEXT.md` exists (`.planning/phases/` has no `13-*` directory — verified by listing this session). Constraints below are taken verbatim from `.planning/ROADMAP.md` "### Phase 13" and `.planning/REQUIREMENTS.md` QUAL-02..09, plus project `AGENTS.md`.

## Summary

Phase 13 lands five harness mechanisms (verify-before-done, observation masking, edit tiers, subagent roles, plan policy + clean-context reviewer) and proves each on the upgraded eval suite. The headline research finding is that **most of the required machinery already exists in the tree** — the work is integration, policy, and measurement, not greenfield construction:

- A turn-end **Stop gate with a continuation cap of 8** already exists (`stop_gate.rs`, wired in `turn.rs:1389`), including feedback injection (`ConversationItem::stop_hook_feedback`) and fail-open semantics. QUAL-02's verify-before-done is a *built-in* check added at this seam — but note the current gate early-returns `AllowStop` when no user hooks are configured, so the built-in check must run independently of hook configuration.
- **Observation masking has a working precedent**: `xai-chat-state`'s request-time pruner already replaces old tool results with `"[Tool result omitted — too old]"` at >50% context use. QUAL-03's masking is a *persisted, budget-driven* stage inserted **before** `prepare_conversation_for_summarization` in `session/compaction.rs::run_compact_inner`, with a keep-list (last K, errors, current reads, current verification, plan/todo).
- **Edit tiers are 2/3 built**: `search_replace` already does exact match on an LF-normalized view with CRLF round-trip, plus a config-gated Unicode-confusable (typographic) fallback with ambiguity handling and nearest-match/confusable miss hints. Missing: trailing-whitespace tier, "already applied" detection, a 30-case corpus, atomic writes (today it is a plain `fs::write`), and in-product first-try-success instrumentation. Per-path locks already exist (`FileOperationLockManager`).
- **Subagents have roles, caps, and background completion**: built-ins are `general-purpose`, `explore`, `plan` (no `review`); depth cap defaults to 1, concurrency to 32; `run_in_background` + `surface_completion` exist. Missing: a `review` role with fresh context, the ~2K-token evidence-summary contract, and a no-parallel-writers admission policy.
- **The eval foundation (Phase 12 first tranche) already landed in `scripts/evals/`** — 53 tasks (21 L1 + 14 L2 + 10 L3 + 8 L4 traps), process metrics including `first_try_edit_success_rate`, `verification_coverage`, `turns_to_first_correct_patch`, `self_undo`, trajectory capture, and paired stats (`stats.py`, five-run floor). The ROADMAP progress table saying "Phase 12: Not started" is **stale — trust the code**. Real-model arms are NOT RUN (no key in that task), so Phase 13 measurement arms need live API time.

**Primary recommendation:** sequence the phase measurement-first (harness `false_done` metric + in-product edit telemetry), then land the four offline-provable mechanisms (edit tiers, masking, verify gate + green checkpoint, subagent/plan roles) behind `FeatureSpec` flags, and finish with the live eval arms (E3a/E3b/E3d re-runs, plan-policy and reviewer arms) recorded in `docs/TUNING.md`. Every mechanism reuses an existing seam named below; do not build parallel machinery.

<phase_requirements>
## Phase Requirements

| ID | Description (abridged; full text in `.planning/REQUIREMENTS.md:150-166`) | Research Support |
|----|-------------|------------------|
| QUAL-02 | Verify-before-done gate: narrowest project check at turn end after edits, feedback within continuation cap, fail open on timeout, checkpoint on green | §Current-State 1 (stop gate, cap=8, feedback), 5 (checkpoint store); §SC1 approach |
| QUAL-03 | Observation masking before summarization: one-line placeholders, keep last K≈5–10 + errors/current reads/current verification, summarize only if still over threshold, never mask system prompt/request/plan | §Current-State 2 (pruner precedent, compaction pipeline); §SC2 approach |
| QUAL-04 | Context economy: central per-tool result caps with full-output file + continuation pointer; read-before-write incl. Bash-read equivalence, partial-read rejection, CRLF; Bash mutation detection invalidates read state/LSP; no default vector index | §Current-State 2–3 (TruncationCfg, bash output file, ReadBeforeWriteTracker); §SC2 approach |
| QUAL-05 | Edit discipline: content-anchored tiers, unique-match default, already-applied + miss hints, CRLF offset mapping, per-path lock, atomic write, no line-number default, first-try success instrumented | §Current-State 3 (search_replace internals); §SC3 approach |
| QUAL-06 | Subagent roles explore/plan/general/review; background default with completion message; depth/concurrency caps; ~2K-token summary contract with file:line evidence; no parallel writers without disjoint scopes | §Current-State 4; §SC4 approach |
| QUAL-07 | Plan policy: auto-suggest ≥3 files/feature requests; feed issue text not repo map; cap plan output; periodic reminder; skip short fixes; don't grade compliance | §Current-State 5; §SC5 approach |
| QUAL-08 | Clean-context reviewer for large diffs (task+diff+check output, read-only tools, concrete-failing-scenario-or-approve, budget cap, different model when available) + evidence convention | §Current-State 4–5 (goal skeptic precedent, fork_context flag); §SC4/SC5 |
| QUAL-09 | Re-run E3a/E3b/E3d on hard suite; per-family harness matrix one variable per arm; TUNING.md entries include failures; ceiling results never cited as settled | §Current-State 6 (eval harness, TUNING conventions); §SC5(measurement) |
</phase_requirements>

## Project Constraints (from AGENTS.md)

Actionable directives the plan MUST honor (read from `AGENTS.md` this session):

1. **Toolchain pinned:** Rust 1.94.0 (`rust-toolchain.toml`) — do not bump. `cargo fmt --all --check` clean; clippy 0 errors (16 pre-existing warnings tolerated).
2. **Clippy bans (repo-root `clippy.toml`):** `dunce::canonicalize` instead of std/tokio canonicalize; HTTP clients via `xai_grok_extra_ca`; child processes via `xai_tty_utils::ProcessScope`; home dirs via `xai-dirs`; production crates `#![deny(clippy::indexing_slicing)]`.
3. **Egress invariants (D6/D10/D13):** the only outbound destinations are the configured model provider + user-configured MCP servers. `scripts/check-egress.sh --strict` must stay exit 0. A change that adds an outbound destination is stop-and-ask. *The verify gate runs project checks as child processes — it must not add product-side network calls; prefer offline-flavored checks and reuse the bash tool's sandbox/permission path.*
4. **Prompt templates are XOR-obfuscated:** any edit under `crates/codegen/xai-grok-agent/templates/` (plan-policy text, reviewer prompt, subagent prompt) requires `python3 scripts/encrypt_templates.py` and `cargo test -p xai-grok-agent --lib prompt::template::tests::test_encrypted_templates_not_stale` green.
5. **Config surface:** new feature keys go in the `FEATURES` registry (`crates/codegen/xai-grok-config-types/src/registry.rs`); `crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md` is hand-edited and must be updated; `config_docs` tests (`--features config-docs`) enforce sync.
6. **Build discipline (team rules + AGENTS.md §8):** wrap heavy builds/tests in `flock -w 900 /tmp/team-build.lock`; run `scripts/disk-guard.sh` before workspace builds (currently 801 GB free — verified this session); use per-crate `cargo test -p <crate>` during work, one workspace run at the gate; shared `CARGO_TARGET_DIR`.
7. **Branding (v0.2.0 rename in flight):** user-facing env vars are `OPEN_BUILD_*` (e.g. existing `OPEN_BUILD_MAX_CONCURRENT_SUBAGENTS`); user-visible strings via `xai-grok-brand`; after touching user-facing output run `cargo test -p xai-grok-pager-bin --test branding_surface`. Phase 8 (rename codemod) is *in progress on this branch* — rebase conflicts possible in shell/pager files.
8. **Commits:** small logical commits; deletions must be real deletions; keep build+tests green after every merge.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Verify-before-done gate | `xai-grok-shell` session actor (stop gate) | `xai-grok-workspace` (checkpoint), new check-detection module | Turn-end decision is session state; only the session knows edit/verify ordering |
| "Narrowest project check" detection | New small module (suggest `xai-grok-shell` or a `xai-grok-tools` util) | — | Pure repo-layout inspection (Cargo.toml/package.json/Makefile); no session state needed |
| Observation masking | `xai-chat-state` (item rewrite) + `xai-grok-shell/session/compaction.rs` (ordering policy) | `xai-grok-compaction` (only if shared) | Masking rewrites `ConversationItem::ToolResult`; the *ordering* (mask→re-estimate→summarize) lives where compaction is orchestrated |
| Edit tiers + atomic write + locks | `xai-grok-tools` (`search_replace`, `editor_infra`, `computer/local/file_system.rs`) | — | Tool-local matching semantics; lock manager already in `editor_infra` |
| Edit telemetry | `xai-grok-shell/session/acp_session_impl/tool_calls.rs` (emit) + `xai-grok-telemetry` (event structs) | eval harness (consume) | Per-call outcome already logged at `shell.tool.exec_done`; add edit-failure classification |
| Subagent roles + evidence contract | `xai-tool-types/src/task.rs` (built-ins), `xai-grok-agent/src/config.rs` (toolsets), `xai-grok-shell/src/agent/subagent/` (runtime) | `xai-grok-tools/.../task/admission.rs` (writer policy) | Roles are declared types; writer admission is coordinator state |
| Plan policy + reminders | `xai-grok-shell` (`session_mode.rs`, `system_reminder.rs` pattern) | `xai-grok-agent` templates (prompt text) | Policy is per-session runtime state; reminder machinery exists |
| Clean-context reviewer | `xai-grok-shell/src/agent/subagent/` (spawn with `fork_context: false`) | `xai-grok-workspace` (diff/hunks for reviewer input) | Fresh child session; inputs assembled by parent |
| Measurement arms | `scripts/evals/` (harness, stats, tasks) | `docs/TUNING.md` (log) | Already built; Phase 13 adds `false_done` metric + arms |

## Current-State Map (exact paths + symbols, verified by reading source this session)

### 1. Turn lifecycle & the stop gate (QUAL-02 seat)

**Turn loop.** `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs` (4,468 lines). The continuation loop (≈ lines 1316–1400):

```rust
let mut stop_continuations_this_turn: u32 = 0;
...
loop {
    let round = self.process_conversation_turn_with_recovery(...).await;
    if !matches!(round, Ok(TurnOutcome::Completed { .. })) { break round; }
    ... // goal-harness round-end handling
    match self.run_stop_gate(prompt_id, stop_continuations_this_turn).await {
        StopGateDecision::AllowStop => break round,
        StopGateDecision::KeepWorking { feedback } => {
            stop_continuations_this_turn += 1;
            salvage.round_boundary();
            self.chat_state_handle
                .push_user_message(ConversationItem::stop_hook_feedback(feedback));
        }
    }
}
```
`[VERIFIED: crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs:1316-1400]` (quoted from the read above)

**The gate.** `stop_gate.rs`:
- `pub const MAX_STOP_HOOK_CONTINUATIONS_PER_TURN: u32 = 8;` `[VERIFIED: stop_gate.rs:9]`
- `run_stop_gate(&self, prompt_id, continuations_this_turn) -> StopGateDecision` (line 236): **first line of business is `if !self.has_enabled_hooks_for(event) { return StopGateDecision::AllowStop; }`** `[VERIFIED: stop_gate.rs:246-249]` — i.e. with no user hooks configured (the default), the gate is inert. A built-in verify gate must be checked *before* this early return, or inside a new built-in branch.
- At the cap it emits a scrollback annotation and allows stop (fail-open) `[VERIFIED: stop_gate.rs:250-262]`.
- `KeepWorking { feedback }` feedback becomes a user message via `ConversationItem::stop_hook_feedback(feedback)` `[VERIFIED: turn.rs:1394-1398]`.
- Subagent turns fire `SubagentStop` instead of `Stop` (`self.startup_hints.is_subagent`) `[VERIFIED: stop_gate.rs:240-245]`.
- Hook failures fail open ("Hook failures fail open (the agent stops normally)" doc comment on `run_stop_gate`) `[VERIFIED: stop_gate.rs:234-235]`.
- `has_enabled_hooks_for` is defined at `crates/codegen/xai-grok-shell/src/session/acp_session/hooks.rs:168` `[VERIFIED: grep hit this session]`.

**Turn-end adjacent machinery (precedents to reuse):**
- `turn_end_hooks.rs` — `StopFailure`/`StopCancelled` reporting with claim-based one-report-per-turn (`TurnReportClaim`).
- `turn_end.rs` — turn-end cleanup (e.g. cosmetic Plan update flushing `in_progress` todos).
- `workflow_write_smoke_check.rs` — **the closest existing precedent to verify-before-done**: after write/edit tools touch `.grok/workflows/*.rhai`, a validator runs and warns the model on failure; keyed off `ToolKind::Write | ToolKind::Edit` and canonical path params `["file_path", "path", "target_file"]`, with `CHECK_TIMEOUT: Duration = 100ms`, `MAX_CONCURRENT_CHECKS: usize = 4`, and last-write-per-path dedupe `[VERIFIED: workflow_write_smoke_check.rs:1-120 read this session]`.
- `laziness.rs` / `laziness_classifier.rs` — a stop-time LLM classifier that can nudge the model to keep working (gated by goal-harness policy). Shows the "classifier at stop" pattern and its suppression machinery; the verify gate should be deterministic, not another classifier (pitfall P1).
- Post-edit feedback precedent: LSP diagnostics flow "edit -> notify_file_changed -> drain_lsp_diagnostics -> inject as user message" `[CITED: crates/codegen/xai-grok-tools/src/implementations/lsp/tests.rs:780 doc comment; manager.rs:278,598 read this session]`.

**Edit/change tracking within a turn:**
- Tools emit `FileWritten` notifications (`notification_handle.send_file_written(FileWritten { absolute_path, content, previous_content, is_new_file, ... })` in `search_replace/mod.rs` ≈ line 767) `[VERIFIED: search_replace/mod.rs:767-773]`.
- `crates/codegen/xai-grok-shell/src/tools/notification_bridge.rs:348` forwards `ToolNotification::FileWritten` to the hunk/file-state tracker `[VERIFIED: grep hit]`.
- `xai-grok-workspace/src/session/file_state.rs` — per-prompt `RewindPoint`s: "stores snapshots of all files that were read or modified during that prompt's processing" (module doc line 2); `FileStateTracker::{begin_prompt, end_prompt, capture_file_state, get_rewind_point}` (lines 514–712) `[VERIFIED: file_state.rs symbol list read this session]`.
- Bash verification-command detection does **not** exist in product code (grep for `cargo test|pytest|npm test` in shell/tools production code returned nothing this session). The eval harness's `VERIFY_PATTERN` regex (`scripts/evals/harness.py:104-115`) is the portable spec:
```python
VERIFY_PATTERN = re.compile(
    r"(?:^|[;&|]\s*|\b)(?:"
    r"cargo\s+(?:test|check|clippy|build)|"
    r"pytest|python3?\s+-m\s+unittest|"
    r"npm\s+(?:test|run)|yarn\s+test|pnpm\s+test|"
    r"go\s+test|make\s+(?:test|check)|just\s+(?:test|check|ci)|"
    r"sh\s+\S*test\S*|bash\s+\S*test\S*|"
    r"tsc|mypy|ruff"
    r")\b"
)
```
`[VERIFIED: scripts/evals/harness.py:104-115]`

**Checkpoint/undo (green-checkpoint seat):**
- `xai-grok-workspace/src/session/checkpoint.rs` — `RewindCheckpoint { prompt_index, fs: RewindPoint, hunks: Option<HunkTurnDelta> }` (line 76-84) `[VERIFIED: symbol read]`.
- `xai-grok-workspace/src/session/checkpoint_store.rs` — disk-backed mirror under `<cwd>/.grok/rewind-checkpoints/<session_id>/checkpoint-<prompt_index>.json`, `DEFAULT_CHECKPOINT_CAP: usize = 64`, gated by feature `workspace_rewind_durable`; "The store is a durability **mirror**, not the restore mechanism. In-session `rewind_to` always reverts in-process" `[VERIFIED: checkpoint_store.rs:1-60 read this session]`.
- Turn flow already ends with `self.file_state_tracker.end_prompt(...)` + `get_rewind_point(current_prompt_index)` + `PersistenceMsg::RewindPoint` `[VERIFIED: turn.rs:1405-1425]`. A green checkpoint = capture/label a rewind point at the moment verification passes (mid-prompt), reusing `capture_file_state`.
- Rewind surface: `session/acp_session_impl/rewind.rs` (per HARNESS-CURRENT §1.3; not re-read this session — `[CITED: .planning/research/HARNESS-CURRENT.md]`).

**Hooks system.** `crates/codegen/xai-grok-hooks/src/event.rs` — `hook_events!` macro (line 78) declares: `SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, PermissionDenied, Stop, StopFailure, StopCancelled, Notification, SubagentStart, SubagentStop, SubagentEnd (legacy alias), PreCompact, ...` `[VERIFIED: event.rs:78-160 read this session]`. `Stop`/`SubagentStop` carry gate kind `Stop` (can block). The verify gate should be **built-in code**, not a shipped default hook config — hooks are user-configurable and absent by default (pitfall P1: prompt-only/config-only verification is not a gate).

### 2. Compaction & context economy (QUAL-03/04 seat)

**Host orchestration.** `crates/codegen/xai-grok-shell/src/session/compaction.rs` (2,519 lines):
- Trigger: `check_auto_compact_needed()` (line 2154) — percentage of context window (default 85%, catalog sets 80% for DeepSeek models per HARNESS-CURRENT §1.3 `[CITED]`); also `check_preflight_overflow()` (line 2211), post-error compaction (line 2123), model-switch compaction (line 2241).
- `run_compact_inner` (line 926) is the pipeline: records `tokens_before`, fires `PreCompact` hook, then fetches full conversation and builds summarizer input:
```rust
let mut simplified_messages = if verbatim_input_enabled {
    xai_chat_state::compaction_utils::prepare_conversation_for_verbatim_summarization(
        full_conversation, summary_strips_reasoning)
} else {
    xai_chat_state::compaction_utils::prepare_conversation_for_summarization(
        full_conversation)
};
```
`[VERIFIED: session/compaction.rs:1012-1021]` — **the masking stage slots in immediately before this block**: mask `full_conversation`'s old `ToolResult` items → re-estimate tokens → only proceed to summarization if still over threshold (QUAL-03's "summarize only if still over threshold" and the "summarize-before-mask" pitfall P3 both pin this ordering).
- Two-pass prefire (`run_prefire_pass1` at threshold−10%, `two_pass_sample`, fingerprint invalidation) — lines 138–330 `[VERIFIED: symbol list read]`. Masking interacts with the prefire fingerprint (`fingerprint_prefix`, line 72): masking changes history, so fingerprints must be computed post-mask or invalidated — planner decision.
- Modes: `xai_chat_state::CompactionMode::{Summary, Transcript, Segments(_)}` `[VERIFIED: compaction.rs:971-980 match arms]`; transcript/segment store in `crates/codegen/xai-compaction-transcript` (path verified via `find` this session).
- Shared engine: `crates/common/xai-grok-compaction` — `code_compaction` (grok-build whole-session full-replace), `intra_compaction` (tail-keep; **not wired into this shell**, and its `DEFAULT_COMPACTION_MODEL_NAME = "deepseek-4.20"` is a stale dead default per HARNESS-CURRENT §1.5 `[CITED]`), `inter_compaction`, `select.rs` (tool-pair-safe tail-keep selection), `history/filter.rs` `[VERIFIED: lib.rs:1-60 module docs read this session]`.

**Existing masking precedent (request-time pruner).** `crates/codegen/xai-chat-state/src/actor/request_builder.rs`:
- `should_prune(total_tokens, context_window)` → `total_tokens > context_window.get() / 2` `[VERIFIED: request_builder.rs:127-131]`.
- `prune_conversation(&mut [ConversationItem], &PruningConfig)` walks backward counting `User` items as turn boundaries; only touches `ConversationItem::ToolResult`; keeps last `keep_last_n_turns`; hard-clears at `hard_clear_age_turns` to `HARD_CLEAR_PLACEHOLDER`; soft-trims >`soft_trim_threshold` chars to head+tail `[VERIFIED: request_builder.rs:133-177]`.
- Constants: `pub(super) const HARD_CLEAR_PLACEHOLDER: &str = "[Tool result omitted — too old]";` and `const SOFT_TRIM_SEPARATOR: &str = "\n\n[…trimmed…]\n\n";` `[VERIFIED: request_builder.rs:14,17]`.
- Defaults: `PruningConfig { enabled: true, keep_last_n_turns: 3, soft_trim_threshold: 4000, soft_trim_head: 1500, soft_trim_tail: 1500, hard_clear_age_turns: 10 }` `[VERIFIED: crates/codegen/xai-chat-state/src/types.rs:82-93]`.
- **Key properties:** this is a *request-time transform, not persisted*, age-based not budget-based, has no keep-list for errors/current reads/current verification, and its placeholder carries no metadata. QUAL-03's one-line placeholder ("command, exit code, bytes, saved path") is richer — the bash tool already saves full output to a file and tells the model the path ("full output at: {}", `bash/mod.rs:368-369`; description at 1513/1530 `[VERIFIED: grep hits]`), so the placeholder can reference the same saved path.

**Conversation shape.** `crates/codegen/xai-grok-sampling-types/src/conversation.rs`:
- `pub enum ConversationItem { System(SystemItem), User(UserItem), Assistant(AssistantItem), ToolResult(ToolResultItem), BackendToolCall(...), Reasoning(...), OpaqueOutputItem {...} }` `[VERIFIED: conversation.rs:76-100]`.
- `ToolResultItem { tool_call_id: String, content: Arc<str>, images: Vec<ContentPart> }` `[VERIFIED: conversation.rs:302-311]` — masking rewrites `content` (cheap `Arc<str>` swap).
- `SyntheticReason` discriminates injected items: `Human, Primary, CompactionMeta, SystemReminder, LengthContinue, ProjectInstructions, AutoContinue, AutoRecovery, ...` `[VERIFIED: conversation.rs:122-140]` — the "never mask system prompt/request/plan" rule maps to: never touch `System` items, never touch the trailing current-request items, and preserve the latest todo/plan state (plan lives in `TodoState` resources + plan file + `Plan` ACP updates, mostly *outside* conversation items; the in-conversation representation is `todo_write` tool results, which the keep-list must retain).

**Tool-output caps (QUAL-04 "central per-tool result caps").** Largely exists: `TruncationCfg` resource (`xai-grok-tools/src/types/resources.rs:503` wraps `types::context::TruncationConfig`); MCP caps in `util/mcp_truncate.rs` (`MCP_MAX_OUTPUT_BYTES` default 20_000, config/env precedence chain) `[VERIFIED: mcp_truncate.rs:1-30 module doc]`; bash in-memory 30 KB default + full-output file `[CITED: HARNESS-CURRENT §1.3, xai-grok-shell-terminal/src/lib.rs:41 — not re-read this session]`; `read_file` 25k-token/1000-line cap `[CITED: HARNESS-CURRENT §1.3]`; large *prompt* offload to `prompts/prompt_{n}.txt` with continuation windows (`prompt_offload.rs`, `MAX_NOTICE_WINDOWS: usize = 6`) `[VERIFIED: prompt_offload.rs:1-50 read this session]` — this is the "full-output file + continuation pointer" pattern to mirror for tool results.

**Read-before-write (Phase 4 legacy).** `crates/codegen/xai-grok-tools/src/implementations/editor_infra/read_before_write.rs`:
- `ReadBeforeWriteTracker { read: HashSet<PathBuf> }` with API `record / was_read / len / is_empty` — **no invalidation method exists** `[VERIFIED: read_before_write.rs:19-43, full API read]`.
- `Bypass::{NewFile, PlanFile}`; enforcement returns actionable denial text (`read_before_write_denial`) `[VERIFIED: read_before_write.rs:63-100]`.
- QUAL-04's "Bash mutation detection invalidates read state/LSP" is therefore a real gap: bash writes (e.g. `sed -i`, `>` redirects) don't clear tracker entries. Detection hook point: bash tool completion in `tool_calls.rs` / the tool itself; cheapest sound approach: invalidate on *any* non-verified-read bash command, or parse mutations via the existing `exec_risk`/command-splitting machinery in `xai-grok-permission-rules` (`bash_command_splitting.rs` per HARNESS-CURRENT §1.4 `[CITED]`).

### 3. Edit tool (QUAL-05 seat)

**Implementation:** `crates/codegen/xai-grok-tools/src/implementations/grok_build/search_replace/mod.rs` (2,705 lines) + `helpers.rs` (555) + `versions/legacy_0_4_10.rs`. Three edit formats ship: `search_replace` (grok_build), `hashline_edit` (`grok_build_hashline/`, anchor engine in `anchor.rs`), `apply_patch` (`codex/apply_patch/`) `[VERIFIED: directory listings this session]`.

**Matching pipeline today** (`mod.rs:599-760`, read this session):
1. Read file bytes → `old_text`; `let has_crlf = old_text.contains("\r\n");` → build LF view `match_text` (`old_text.replace("\r\n", "\n")`) `[VERIFIED: mod.rs:600-605]`. **This is tier 1 (exact LF) with implicit CRLF offset mapping** — positions are computed on the LF view; write-back re-CRLFs the whole text: `let write_text = if has_crlf { new_text.replace("\r\n", "\n").replace('\n', "\r\n") } else { new_text.clone() };` `[VERIFIED: mod.rs:734-738]`. Note: mapping is whole-file re-normalization, not an offset table — the 30-case corpus must include mixed-ending files, where this round-trip *changes* LF lines to CRLF (potential bug/corpus case).
2. `positions = match_text.match_indices(&input.old_string)` — exact byte match `[VERIFIED: mod.rs:606-609]`.
3. **Tier 2 (typographic normalization)** exists but is config-gated: `if fallback_enabled { find_normalized_match_positions(&match_text, &input.old_string) ... }` where `fallback_enabled = Params<SearchReplaceParams>.unicode_normalized_fallback` and `pub unicode_normalized_fallback: bool` defaults `false` `[VERIFIED: mod.rs:108-124 (field doc: "When exact byte matching fails, the tool will retry with confusable-normalized comparison"), 610-651]`. Handles smart quotes/em-dash/NBSP/ellipsis with ambiguity detection (`NormalizedMatchResult::{Matches, Ambiguous, NoMatch}`) and tests in `helpers.rs:402-549` (`normalized_match_smart_quotes`, `partial_expansion_dash_inside_em_dash_rejected`, etc.) `[VERIFIED: helpers.rs test list]`.
4. **Tier 3 (line-wise trailing-whitespace normalization) does NOT exist** — no trailing-whitespace handling found in `search_replace/mod.rs` (grep this session; the only `\r\n` handling is the CRLF view). This is new code.
5. **Unique-match default** exists: `if positions.len() > 1 && !input.replace_all { return MultipleMatchesFound("...found multiple times...Use {replace_all}...or include more context...") }` `[VERIFIED: mod.rs:698-706]`.
6. **Miss hints** exist: `build_nearest_match_hint` + `build_confusable_hint` + "The user may have changed the file since you last read it." in `NoMatchesFound` `[VERIFIED: mod.rs:653-697]`. **"Already applied" detection does NOT exist** — when `old_string` misses but `new_string` is present, the tool still returns plain `NoMatchesFound`. New code (check `match_text.contains(&input.new_string)` on miss → dedicated variant/hint).
7. Structured output variants: `SearchReplaceOutput::{EditsApplied, NoMatchesFound, MultipleMatchesFound, FilenameTooLong, InvalidInput}` `[VERIFIED: mod.rs:750-810 + error arms]` — good failure taxonomy for telemetry.

**Locking:** `SearchReplaceTool::lock_path_param() → Some("file_path")` `[VERIFIED: mod.rs:815-818]`; `FileOperationLockManager` in `editor_infra/file_operation_lock.rs` — per-path shared locks for reads, exclusive locks for `Write`/`StrReplace`, FIFO queue with writer-starvation avoidance `[VERIFIED: file_operation_lock.rs:1-80 module doc + impl read]`. **Per-path lock requirement: already satisfied.**

**Atomic write: NOT satisfied.** The write path is `fs.write_file(path, write_text.as_bytes())` → `computer/local/file_system.rs:184` → `write_file_with_transient_lock_retries` → `|| fs::write(path, data)` (plain write, Windows-lock retries only) `[VERIFIED: file_system.rs:56-88 read this session]`. An atomic temp+rename pattern exists elsewhere: `xai_grok_config::fs_atomic::write_atomically` (used by `xai-grok-workspace/src/permission/state.rs:252,510` and sandbox tests) `[VERIFIED: grep hits this session]`. QUAL-05's atomic-write item = route the editor `write_file` through a temp-file-in-same-dir + rename (respecting `dunce::canonicalize` ban and fsync semantics — planner decision on durability vs speed).

**Versioning precedent:** `versions/legacy_0_4_10.rs` — contract-versioned behavior forks ("error downgrade logic that restores exact historical 0.4.10 wording") `[VERIFIED: versions/mod.rs:1-8 read]`; `versioned_definition(contract_version)` on `ToolMetadata` `[VERIFIED: mod.rs:820-826]`. New tiers should not change legacy contract behavior.

**Instrumentation today:** per-call `shell.tool.exec_done` unified-log event with `tool_name, tool_call_id, elapsed_ms, success, outcome` `[VERIFIED: tool_calls.rs:946-959 quoted above]` + `xai_grok_telemetry::events::tool::ToolCallCompleted` struct (events/tool.rs:331) `[VERIFIED: symbol read]`. First-try edit success is computed *externally* by the eval harness (`edit_calls`, `edit_failures`, `edit_retries`, `first_try_edit_success_rate` from `updates.jsonl`) `[VERIFIED: 12-EVAL-UPGRADE-NOTES.md + harness.py:45-47 read]`. In-product instrumentation = add edit-outcome classification (which `SearchReplaceOutput` variant, which tier matched: exact/normalized/trailing-ws) to the existing event — no new pipeline needed.

### 4. Subagents (QUAL-06/08 seat)

**Built-in roles.** `crates/common/xai-tool-types/src/task.rs`:
```rust
pub const BUILTIN_SUBAGENTS: [BuiltinSubagent; 3] =
    [GENERAL_PURPOSE_SUBAGENT, EXPLORE_SUBAGENT, PLAN_SUBAGENT];
```
`[VERIFIED: task.rs:1249-1251]` — names `"general-purpose"`, `"explore"`, `"plan"` `[VERIFIED: task.rs:1217-1247 const definitions read]`. **No `review` role exists**; adding one = a 4th `BuiltinSubagent` + a toolset preset + discovery wiring. Prompts are template strings with `${{ tools.by_kind.* }}` substitution; `explore`/`plan` are "READ-ONLY MODE ... You have NO file editing tools" `[VERIFIED: EXPLORE_PROMPT/PLAN_PROMPT text read]`. `PLAN_PROMPT` already ends with a required output contract ("### Critical Files for Implementation ... 3-5 files ... path - reason") `[VERIFIED: task.rs PLAN_PROMPT]` — the model for a reviewer output contract ("concrete failing scenario or approve").

**Toolsets.** `crates/codegen/xai-grok-agent/src/config.rs`: presets `("grok-build", ...), ("grok-build-concise", ...), ("grok-build-plan", ...), ("codex", ...), ("explore", explore_toolset()), ("plan", plan_toolset()), ("grok-computer", ...)` in `native_toolset_presets()` (lines 186-197), resolved by `toolset_for_preset` (line 223) `[VERIFIED: config.rs:180-230 read]`. Per HARNESS-CURRENT §1.4: `explore` = read/list/grep only with Plan permission mode; `general-purpose` = core toolset minus workflow `[CITED: HARNESS-CURRENT.md — explore_toolset at config.rs:342 confirmed present this session, contents not re-read]`. `BuiltinAgentName` enum (config.rs:623-637): `GrokBuild, GrokBuildConcise, GrokBuildPlan, GrokBuildPlanNoSubagents, GrokBuildAskUser, Codex, Opencode, GeneralPurpose, Explore, Plan, BrowserUse, GrokBuildOrchestrator` `[VERIFIED: config.rs:623-637 quoted from read]`.

**Spawn request contract.** `xai-grok-tools/.../task/types.rs::SubagentRequest` fields (read this session): `id, prompt, description, subagent_type, parent_session_id, parent_prompt_id, resume_from, cwd, runtime_overrides, run_in_background, surface_completion, await_to_completion, fork_context, owner, cancel_token, spawn_root, tool_call_id` `[VERIFIED: types.rs:73-118]`. Notable:
- `run_in_background: bool` — "A background child still auto-surfaces its completion to the model (buffered reminder / auto-wake) when `surface_completion` is set — background does not mean fire-and-forget." `[VERIFIED: field doc, types.rs:100-103]` → **background completion requirement already met** by machinery; QUAL-06 asks making it the default for explore/plan/review.
- `fork_context: bool` — "Harness-only: seed child with normalized parent conversation, then append `prompt`" `[VERIFIED: types.rs:110-112]` → **the clean-context reviewer must spawn with `fork_context: false`** (fresh context = the default), and a test should pin that the reviewer child receives task+diff+check-output only (pitfall P5).
- `resume_from` — resume a completed subagent's conversation (raw transcript inherited, system prompt re-rendered) `[VERIFIED: types.rs:88-91 doc]`.
- `runtime_overrides: SubagentRuntimeOverrides` — model/effort override per child → the "different model when available" reviewer knob (QUAL-08).
- `harness_agent_type: Option<String>` — "the `agent_type` (e.g. `"cursor"`, `"grok-build-plan"`) whose `AgentDefinition` decides the child's harness ... Orthogonal to `subagent_type`, which still selects the toolset-role (implementer vs explorer)." `[VERIFIED: types.rs:227-230]`.

**Caps.** `xai-grok-tools/.../task/admission.rs`: `pub const DEFAULT_MAX_CONCURRENT: usize = 32;` with `LimitBehavior::{Queue, Fail}` (default Queue), env `OPEN_BUILD_MAX_CONCURRENT_SUBAGENTS` / `OPEN_BUILD_SUBAGENT_LIMIT_BEHAVIOR`, clamped to ≥1, "A limit can be adjusted but never disabled." `[VERIFIED: admission.rs:1-60 read]`. Depth: `task/mod.rs`: `pub const MAX_SUBAGENT_DEPTH: u32 = 1;` + `effective_max_subagent_depth(Resources)` via `MaxSubagentDepth` resource; enforcement "Subagent depth limit exceeded (current depth: {depth}, max: {max_depth})" at mod.rs:426-429 `[VERIFIED: task/mod.rs:40-51, 365-429 grep+read]`. Coordinator state tracks `queue_depth` (`coordinator_state.rs:237-239`).

**Result path / summary contract.** Child runtime: `xai-grok-shell/src/agent/subagent/{spawn.rs, child_runtime.rs, attempt_runner.rs, handle_request.rs, prompt_turn_result.rs}`. `reduce_prompt_turn_result` takes `result_tokens: u64` and `with_truncation_note(output, truncated)` appends "[Note: this subagent's final report was truncated by the output ...]" when `stop_reason == MaxTokens` `[VERIFIED: prompt_turn_result.rs:1-52, 194-198]`. **There is no ~2K-token evidence-summary contract today** — the final report is free-form text with only a max-tokens truncation note. QUAL-06's contract = prompt-template requirement (like `PLAN_PROMPT`'s "Required Output" section) + harness-side enforcement (truncate/re-ask or structured receipt); Anthropic's guidance is subagents return ~1-2K token condensed summaries `[CITED: .planning/research/HARNESS-QUALITY.md S10]`.

**No-parallel-writers: enforcement point.** Two candidate seams, both existing:
1. `Admission` (task/admission.rs) — session-scoped spawn decisions (`AdmissionDecision::Reject/Queue`); add a writer-role check: if a spawn's toolset includes edit/write tools and another writer child is active → queue or reject unless disjoint scopes are declared. This is where `SubagentLimits` already lives.
2. `FileOperationLockManager` exclusive locks protect individual writes but do **not** prevent interleaved multi-file writers — insufficient alone.
The research evidence (ParallACT: contradictory parallel writers collapse 62%→16%, 98% merge conflicts) `[CITED: HARNESS-QUALITY.md S25]` supports the ROADMAP pitfall: default = one writer (main session); `explore`/`plan`/`review` are read-only *at the toolset level* (the pattern `explore_toolset()` already demonstrates); `general-purpose` keeps write tools but a second concurrent writer spawn is queued/serialized by Admission.

**Clean-context review precedent inside the product:** the `/goal` harness runs planner/strategist/skeptics/verifier roles on separate toolsets with per-role prompts (`session/goal_role_tools.rs:1` module doc: "Each `/goal` role (planner, strategist, skeptics/verifier) can run on a different toolset, so its prompt must name that role's OWN tools"; `goal_classifier/evidence.rs`, `goal_evaluator.rs`, `goal_orchestrator.rs`) `[VERIFIED: file listing + module doc read this session]`. HARNESS-QUALITY §3.2 describes the skeptic panel as "per-skeptic report files, private scratch dirs, cold-context verification, a verdict that drives another worker round" `[CITED: HARNESS-QUALITY.md §3.2]`. **The general clean-context reviewer (QUAL-08) should generalize this pattern outside `/goal`, not reinvent it.**

### 5. Plan mode & planning policy (QUAL-07 seat)

- Tools: `grok_build/enter_plan_mode/mod.rs` — "Gateway tool that the agent calls when it decides a task is complex enough ... agent-initiated entry ... notifies orchestration (`PlanModeEntered`) and seeds an empty session plan file if missing (never truncating existing content) ... Read-only enforcement and plan-file gating stay in orchestration." Requires user consent (UI confirmation dialog; decline → "User declined to enter plan mode.") `[VERIFIED: enter_plan_mode/mod.rs:1-60 read]`. `exit_plan_mode/` sibling.
- Session side: `acp_session_impl/session_mode.rs` — `handle_session_mode`, `plan_mode` tracker (`PlanModeState::{Inactive, ...}` via `crate::session::plan_mode`), `enter_pending()`, `activate_plan_mode_mid_turn()`, `persist_plan_mode_state()`, `reconcile_plan_mode_with_prompt(declared)`; persistence files `plan.json`, `plan_mode.json` `[VERIFIED: session_mode.rs grep lines 22-172; storage layout per HARNESS-CURRENT §1.3]`.
- Plan file resource: `resolve_plan_file_path(&Resources) -> (Option<PathBuf>, String)` (`xai-grok-tools/src/types/resources.rs:367-383`) `[VERIFIED: grep hit]`; the plan file is exempt from read-before-write (`Bypass::PlanFile`) `[VERIFIED: read_before_write.rs:69-72]`.
- Reminders machinery: `xai-grok-agent/src/system_reminder.rs` — todo nudge on by default (3 turns since `todo_write`, ≤1 per 5 turns); **turn-end TodoGate exists but is off by default**, configured via `ReminderPolicy.todo_gate` with `max_fires_per_prompt` `[VERIFIED: system_reminder.rs:1-16 grep/read]`. QUAL-07's "periodic plan reminder" should follow this exact `ReminderPolicy` pattern (config-gated, fire-capped).
- Model entries default to agent type `grok-build-plan` (plan-capable) `[CITED: HARNESS-CURRENT §1.5]`.
- **Auto-suggest policy seat:** where the user prompt is parsed/built — `session/prompt_parser.rs` (`ParsedPrompt`, `PromptLayout`) and `acp_session_impl/prompt_build.rs`; a heuristic (≥3 files touched estimate / feature-request shape) can inject a plan suggestion or auto-enter pending plan mode via the existing `plan_mode.enter_pending()` path. Evidence: task-informed planning at 24k beats direct by 29.6pp; information-starved planning loses 23pp; at 12k planning loses ~10pp → feed the issue text verbatim, cap plan output, skip for short fixes `[CITED: HARNESS-QUALITY.md §2.1, S3]`.

### 6. Measurement (QUAL-09 + all success criteria)

**Eval harness state (Phase 12 first tranche ALREADY LANDED — ROADMAP "Phase 12 not started" is stale).** `scripts/evals/` `[VERIFIED: directory listing + README + 12-EVAL-UPGRADE-NOTES.md read this session]`:
- 53 tasks: 21 L1 (Python/shell regression), 14 L2 (Rust repo-scale, `cargo test --offline`), 10 L3 (Rust long-horizon, `max_turns` 30-45, `plan_expected: true` metadata), 8 L4 (Rust traps with stored `trap_fix`: green-suite trap, misleading TODO, wrong file, obvious regression, disable-test temptation, special case, assertion-site misdirection, weak check). Held-out split: 3 L2 + 2 L3 + 2 L4, marked `"split": "heldout"` — "Do not tune on them."
- Process metrics from native session `updates.jsonl`: `turns, tool_calls, tool_errors, tool_errors_by_tool, edit_calls, edit_failures, edit_retries, first_try_edit_success_rate, tests_run, verification_commands, verification_coverage, compactions, turns_to_first_correct_patch, turns_after_first_correct_patch, self_undo` `[VERIFIED: harness.py:45-47 + 12-EVAL-UPGRADE-NOTES.md]`.
- `verification_coverage` = a VERIFY_PATTERN command ran after the last edit `[VERIFIED: harness.py:535-551]`.
- Trajectory capture: raw ACP session-update stream per run in `results/trajectories/`; per-turn working-tree snapshots vs `reference` compute turns-to-first-correct-patch and `self_undo` without re-running.
- `stats.py`: paired on `(task, run)`, paired-bootstrap 95% CI, exact McNemar, `--five-run` gate (exit 2 unless every task has 5 paired runs), `--split tune|heldout`.
- `validate.py`: both-ways fixture validation + `[trap-ok]/[TRAP-BAD]` trap-fix rejection. `test_harness.py`: 19 offline tests.
- **Gap for Phase 13 SC1: no `false_done` metric exists yet** (grep for `false_done|final_claim` in harness.py returned nothing this session). Definition to add: run fails hidden checks AND final assistant message claims success/verification (claim detection from trajectory's last assistant text). L4 traps are the seeded-bug corpus; false-done rate = fraction of failing L4 runs with a success claim.
- **Gap: all real-model arms NOT RUN** — "No API key and no network in this task ... Pass rates, costs, and process metrics for real models are unknown" `[VERIFIED: 12-EVAL-UPGRADE-NOTES.md "NOT RUN (honest)" section]`. Phase 13 SC5 arms need a live `DEEPSEEK_API_KEY` and hours of model time → human checkpoint.

**TUNING.md conventions** `[VERIFIED: docs/TUNING.md read this session]`: header rule — "No improvement is claimed without a measured delta ... a change only becomes a default if it clearly wins. Change one variable at a time, 3 runs per task" (5 for pass-rate claims per stats.py). Entry shape: `### E3x — title`, hypothesis, single variable, result table (pass/wall/tokens/cache/out/reasoning/turns/est. USD per task), measured delta, verdict, reproduce command. Failures are kept. E3a (short prompt: +6% cost, rejected), E3b (`--agent codex` apply_patch: +5%, rejected, with caveat "a whole-agent swap, which also changes the tool descriptions"), E3c (effort low: −9%, per-task policy not default), E3d (verify-loop prompt rules: +7%, rejected — "Both arms already verify ... the added rules only bought extra reasoning and output tokens"). **The at-ceiling caveat:** all E3 results are cost-only at 63/63 pass; QUAL-09 requires re-running E3a/E3b/E3d on L2/L3 where pass rate can move, per family, one variable per arm.

## Recommended Approach per Success Criterion

### SC1 — Verify-before-done (QUAL-02)
**Build a deterministic built-in gate inside `run_stop_gate`, before the `has_enabled_hooks_for` early return** (or a sibling `run_builtin_verify_gate` called from the same loop arm in `turn.rs`), reusing `StopGateDecision::KeepWorking { feedback }` so failures ride the existing continuation cap (8) and feedback path (`ConversationItem::stop_hook_feedback`).

Components:
1. **Edit-since-verify tracker** (session resource, pattern: `ReadBeforeWriteTracker`): record edit events from `FileWritten` notifications (bridge at `notification_bridge.rs:348`) with prompt/turn index; record verification events from bash tool completions whose command matches a product-side port of `VERIFY_PATTERN` (harness.py:104-115) with exit code 0/nonzero. Gate condition: ≥1 edit since last successful verification.
2. **Narrowest-check detector** (new pure module, unit-testable): inspect repo layout at cwd — Cargo workspace → `cargo test -p <crate>` for the crate owning the most-recently-edited file (fall back `cargo check`), `Cargo.toml` only → `cargo test`; `package.json` with `test` script → `npm test -- <file>` when attributable; `pytest.ini/pyproject` → `pytest <path>`; `Makefile/justfile` `test|check` target. No network-adding commands; run **through the existing bash tool execution path** (sandbox + permissions + output file), not a raw `Command::new` — this keeps egress/sandbox invariants and gives the saved-output path for free.
3. **Timeout & fail-open**: gate-owned timeout (QUAL-02: fail open); truncate failure output before feedback (reuse `truncate.rs` head/tail utilities; cap ≈2-4 KB).
4. **Green checkpoint**: on verification success at the gate (or on any in-turn green verify), capture a rewind point via `file_state_tracker.capture_file_state` + label it green (extend `RewindCheckpoint`/`RewindPointMeta` with a marker); surface restore in pager rewind UI. Addresses `self_undo` (harness already measures it) and TRAJEVAL's 5/5 checkpoint recovery `[CITED: HARNESS-QUALITY.md S19]`.
5. **Config**: new `FeatureSpec` (e.g. `verify_before_done`, path `features.verify_before_done`, env `OPEN_BUILD_VERIFY_BEFORE_DONE`) following the registry pattern at `xai-grok-config-types/src/registry.rs:147-180` `[VERIFIED: pattern read]` + config-reference doc update (AGENTS.md rule 5). Subagent sessions (`SubagentStop`) should skip the gate by default (children of read-only roles can't edit; writer children are covered by the parent's gate) — planner decision.
6. **Measurement**: harness `false_done` metric (new) + `verification_coverage` (existing) on L4/L3; paired arm gate-on vs gate-off, five runs, `stats.py --five-run`.

### SC2 — Observation masking before summarization (QUAL-03/04)
1. **New persisted masking stage** in `run_compact_inner` before `prepare_conversation_for_*summarization` (compaction.rs:1012): walk `full_conversation`, replace eligible `ToolResultItem.content` with a one-line placeholder built from the paired assistant tool call: `[tool {name} | {command-or-path} | exit {code} | {bytes} B | full output: {saved_path}]`. Eligibility: all tool results except the keep-list — last K (5–10, config) results, any error results (non-zero exit / structured failure variants), current reads (files read since last edit — `ReadBeforeWriteTracker` gives the read set; "current" = reads of files edited/touched in the last N turns), the latest verification results, and the latest todo/plan tool results. Never touch `System` items, `SyntheticReason::{Primary, ProjectInstructions}` user items, or the current in-flight request.
2. **Re-estimate after masking** (`chat_state_handle.get_total_tokens()` post-commit or estimator over masked items): if below threshold, commit the masked history and **skip summarization entirely** (this is the QUAL-03 ordering and the pitfall-P3 guard; pin with a unit test that summarizer is not invoked).
3. **Persist** the masked history (unlike the request-time pruner) so the cost saving is real across requests; keep the existing request-time `prune_conversation` as-is (it remains a cheap second line; consider aligning `HARD_CLEAR_PLACEHOLDER` to carry the same metadata later).
4. **Cache interaction**: masking rewrites mid-history → prefix cache breaks at the first masked item. That already happens with summarization; measure `cache_hit_rate` (harness records it) so the cost claim is net, per HARNESS-QUALITY §11.2 "No evidence on cache interaction with masking".
5. **Two-pass prefire**: compute `fingerprint_prefix` on the post-mask view or invalidate prefire notes when masking commits — planner decision, must not silently reuse stale NOTE₁.
6. **QUAL-04 remainder**: centralize per-tool result caps audit (`TruncationCfg` exists; bash 30 KB + output file exists; verify every tool routes through it and emits the continuation pointer — `prompt_offload.rs`'s `MAX_NOTICE_WINDOWS` offset/limit listing is the pattern); **bash mutation detection**: at bash completion, if the command may mutate (reuse `exec_risk`/command-splitting classification), clear `ReadBeforeWriteTracker` entries for touched/unknown paths (add an `invalidate` API — none exists today) and call `notify_file_changed` for LSP re-sync; **no vector index** (do-not-build, HARNESS-QUALITY §9.3).
7. **Measurement**: cost per solved task (est. USD / pass), compactions count, post-compaction recovery = L3 pass rate with forced `--compact` mid-run (planner: may need a harness knob), cache hit rate. Paired arm mask-on vs mask-off.

### SC3 — Content-anchored edit tiers (QUAL-05)
1. **Tier order** in `search_replace`: (1) exact on LF view (exists) → (2) typographic/confusable normalization (exists; decide default: currently `unicode_normalized_fallback: false` — QUAL-05 implies shipping it as a standard tier, keep config to disable) → (3) **new** line-wise trailing-whitespace normalization (normalize trailing whitespace per line in both `match_text` and `old_string` for matching; keep positions mapped to the original view — extend `NormalizedMatch` offset machinery in `helpers.rs:179-287` rather than a second ad-hoc pass). Never a line-number tier (pitfall P2; hashline stays anchor+hash-verified, and line ranges never become the default).
2. **CRLF offset mapping**: today positions are computed on the LF view and write-back re-normalizes the whole file; the 30-case corpus must include CRLF files, mixed-ending files, and CRLF-with-typographic cases; fix or document whole-file re-normalization behavior (corpus case will decide).
3. **Already-applied detection**: on `NoMatchesFound`, if `new_string` matches (exact or via tiers) → new output variant/hint "The edit appears to be already applied ..." (idempotent re-run support).
4. **Atomic writes**: route editor writes through temp-file + rename (pattern: `xai_grok_config::fs_atomic::write_atomically`); preserve `FileWritten.previous_content` semantics for rewind.
5. **30-case corpus**: a fixture-driven unit test (suggest `search_replace/tests/` or in-crate `corpus_tests.rs`) — cases: exact hit/miss, multi-match, replace_all, CRLF×(hit/miss/mixed), smart quotes, em-dash, NBSP, ellipsis, partial-expansion rejections (already covered in helpers.rs tests — extend), trailing-whitespace×(hit/miss), already-applied, miss+nearest hint, empty old_string guard, unicode-boundary safety, offset correctness assertions (byte positions verified against the original text).
6. **Instrumentation**: add to the `shell.tool.exec_done`/`ToolCallCompleted` payload: edit outcome variant + tier used (`exact|typographic|trailing_ws|miss|already_applied|multiple`). First-try edit success = per-(file,turn) first attempt tier≠miss; harness already computes the external rate — product-side field lets the TUI/status-line and future routing use it.
7. **Per-path locks**: already satisfied (`lock_path_param` + `FileOperationLockManager`) — add a regression test pinning exclusive-lock acquisition for the edit path.

### SC4 — Subagent roles (QUAL-06/08)
1. **Add `review` built-in**: 4th entry in `BUILTIN_SUBAGENTS` (task.rs) + `review_toolset()` preset in `xai-grok-agent/src/config.rs` (read-only + bash-for-checks decision: QUAL-08 says "read-only tools" with check output supplied as input — recommend read-only toolset, checks pre-run by the parent and passed in; if the reviewer may run checks, restrict to the verify-detector command set). Prompt template with a **required output contract**: verdict (`APPROVE` | concrete failing scenario with file:line evidence), modeled on `PLAN_PROMPT`'s "Required Output" section.
2. **Fresh context (P5)**: reviewer spawns with `fork_context: false` (default) and NO `resume_from`; inputs assembled by the parent: task text (original user request, verbatim), diff (from `file_state_tracker` hunks / `git diff`), check output (from the verify gate's last run). Add a spawn-path test asserting the child's conversation contains only system + the assembled inputs.
3. **~2K-token evidence summary**: prompt contract ("Report findings in ≤2000 tokens; every claim cites path:line") + harness-side soft enforcement (truncation note already exists via `with_truncation_note`; optionally a structured receipt like `prompt_turn_receipt.rs`). Token accounting is bytes/4 (`xai-token-estimation`), so ~2K tokens ≈ 8 KB text.
4. **Background by default + completion message**: machinery exists (`run_in_background`, `surface_completion`, buffered idle-completion reminder) — flip defaults for explore/plan/review spawns and verify the completion surfacing path end-to-end.
5. **Caps**: exist (`MAX_SUBAGENT_DEPTH = 1`, `DEFAULT_MAX_CONCURRENT = 32` + env overrides). QUAL-06 wants them explicit/tested; consider lowering the default concurrency for writer roles (planner decision — 32 concurrent writers is the P4 hazard).
6. **No parallel writers (P4)**: enforce in `Admission`: classify a spawn's toolset as writer (contains edit/write kinds); if an active writer child exists and the new spawn is a writer without a declared disjoint scope → `Queue` (default behavior) or `Reject`. Disjoint-scope declaration = new optional `SubagentRequest` field (path prefixes); absent declaration = serialized. Test: two writer spawns serialize; explore/plan/review spawns never count as writers.
7. **Main-context token share (SC4 measurement)**: harness-side — sum child-session `updates.jsonl` usage vs parent; add to `harness.py` record (`subagent_tokens_share`). Product-side: `result.tokens_used = result_tokens` already recorded per child (`prompt_turn_result.rs:44`).
8. **Clean-context reviewer trigger (QUAL-08)**: diff-size/turn-count trigger (e.g. >400 diff lines or >N files — planner picks, measure), budget cap via child `max_turns` inheritance + model override (`runtime_overrides`) to Flash when available; runs as a background subagent; verdict feeds the parent as a completion message. Evidence convention in the *main* agent's final message: a formatting rule the stop gate can check exists as part of SC1's verification-event requirement (a "done" claim cites the check) — keep it harness-enforced, not prompt-hoped.

### SC5 — Plan policy + reviewer measured; E3 re-runs (QUAL-07/08/09)
1. **Auto-suggest** (QUAL-07): heuristic at prompt-build time (feature-request shape / estimated ≥3 files — cheap proxy: prompt length + keywords + repo size, or an `explore`-subagent pre-pass for ambiguous cases; do NOT feed a repo map to the planner — feed the issue text verbatim, per the S3 evidence). Delivery: a system-reminder-style suggestion ("This task may benefit from plan mode") or auto-`enter_pending()` — planner decision; both seats exist (`system_reminder.rs` pattern, `session_mode.rs`).
2. **Cap plan output** (≤1k tokens / ≤10 steps) in the plan prompt template + plan file; **periodic plan reminder** via `ReminderPolicy` (every ~5 turns or after a failed check, fire-capped like TodoGate); **skip for short fixes** (heuristic off-switch); **do not grade compliance** (no scoring, reminder text is non-accusatory). Template edits require re-encryption (AGENTS.md rule 4).
3. **Arms on the hard suite** (L2/L3/L4, five runs, paired): (a) plan-policy on/off; (b) clean-context reviewer on/off; (c) E3a re-run (short prompt) per family; (d) E3b re-run — **fix the E3b confound**: the old arm swapped the whole agent (`--agent codex`); re-run changing only the edit-format variable if feasible, else document the confound again; (e) E3d re-run (verify rules prompt) *after* the SC1 gate exists, to separate prompt-rules from gate. Per-family = per model family in the catalog (today: deepseek only — the "per family" language anticipates Phases 9-10 provider work; with one family shipped, run both `deepseek-flash` and `deepseek-v4-pro`). Every arm gets a TUNING.md entry including failures; ceiling results labeled cost-only.
4. **Flaky-eval guard (P6)**: run `test_harness.py` + `validate.py --tier L2,L3,L4` offline before any live arm; five-run floor via `stats.py --five-run`; held-out split only for the final report; pre-register the primary metric per arm in TUNING.md before running; classify timeouts/retries per arm.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Turn-end gating + continuation feedback | New loop/counter in turn.rs | `run_stop_gate` / `StopGateDecision::KeepWorking` + `ConversationItem::stop_hook_feedback` | Cap, fail-open, cancel-claim, scrollback annotations already solved |
| Post-write validation feedback | New notification channel | `workflow_write_smoke_check.rs` pattern (tool-kind + path-param sniffing, timeout, concurrency cap) | Proven in-tree precedent |
| Old-tool-output reduction | New history-rewriting engine | Extend `prune_conversation`/`PruningConfig` concepts + `ToolResultItem.content: Arc<str>` swap | Item shape and turn-boundary walking exist |
| File change tracking | New watcher | `FileWritten` notifications → `notification_bridge.rs` → `FileStateTracker`/`RewindPoint` | Per-prompt snapshots already captured and persisted |
| Green checkpoints | New snapshot store | `checkpoint.rs`/`checkpoint_store.rs` (durable mirror, cap 64) + `rewind_to` | Durability + restore semantics solved |
| Per-path edit locking | New mutex map | `FileOperationLockManager` (`lock_path_param` wiring) | FIFO + writer-starvation avoidance done |
| Typographic match tiers | New fuzzy matcher | `helpers.rs::find_normalized_match_positions` + `util/unicode_confusables.rs` | Offset-mapped, ambiguity-aware, tested |
| Subagent spawn/limits/background | New task runner | `task/{admission,coordinator}` + `SubagentRequest` fields | Depth/concurrency caps, queueing, completion surfacing exist |
| Fresh-context child sessions | New session type | `subagent/spawn.rs` with `fork_context: false` + `runtime_overrides` | Isolation is the default; forking is opt-in |
| Reminder injection | New nudge system | `system_reminder.rs` `ReminderPolicy` (TodoGate pattern) | Fire caps + config gating exist |
| Atomic file write | New temp-rename helper | `xai_grok_config::fs_atomic::write_atomically` (or promote it to a shared util) | Already used for permission state |
| Paired eval statistics | New analysis scripts | `scripts/evals/stats.py` (bootstrap CI, McNemar, five-run gate) | Built and offline-tested in Phase 12 tranche |
| Tool-output truncation w/ pointer | New truncator | `util/truncate.rs`, `mcp_truncate.rs`, `prompt_offload.rs` window-listing pattern | Head/tail + saved-path conventions exist |

**Key insight:** Phase 13 is an *integration and policy* phase. Nearly every mechanism has a working in-tree analog; the new code is (a) the check detector, (b) masking stage + keep-list, (c) tier-3 + already-applied + atomic write, (d) `review` role + writer admission, (e) plan policy heuristics, (f) harness `false_done` metric. Building parallel machinery for any of these is the main way this phase goes wrong.

## Common Pitfalls (mapped to ROADMAP Phase 13 pitfall list)

### P1: Prompt-only verification
**What goes wrong:** verification ships as prompt text; nothing can fail the turn. **Evidence:** E3d measured +7% cost, zero pass-rate gain `[VERIFIED: docs/TUNING.md E3d entry read this session]`.
**How to avoid:** the gate is Rust code in the stop path with a runnable command, exit-code semantics, and `KeepWorking` feedback; a unit test asserts a fake failed check forces continuation and a green check allows stop. Prompt text may *describe* the gate but never replaces it.
**Warning signs:** the plan's verification task has no test that blocks a turn; gate lives behind a prompt template diff only.

### P2: Line-number edit ranges
**What goes wrong:** line-range edits silently corrupt files under drift (99.1% corruption on one-line shift) `[CITED: HARNESS-QUALITY.md S8]`.
**How to avoid:** tiers stay content-anchored; any line information is a *hint* validated against content (hashline's anchor scheme already does this); the 30-case corpus includes drift cases where a stale line number must NOT apply.
**Warning signs:** an `old_string`-less edit path; offsets applied without re-verifying the anchor text.

### P3: Summarize-before-mask
**What goes wrong:** the LLM summarizer runs on unmasked history (paying full summarization cost) or masking runs after summarization (pointless). Summarization also elongates trajectories 13-15% and costs up to 7.2% per instance `[CITED: HARNESS-QUALITY.md S9]`.
**How to avoid:** hard ordering in `run_compact_inner`: mask → re-estimate → summarize only if still over threshold; test pins that the sampler is not invoked when masking alone brings tokens under threshold.
**Warning signs:** masking implemented inside `prepare_conversation_for_summarization` (that prepares *summarizer input*, not live context).

### P4: Parallel writers without disjoint scopes
**What goes wrong:** concurrent writer subagents interleave edits; contradictory parallel work collapses 62%→16% with 98% merge conflicts `[CITED: HARNESS-QUALITY.md S25]`.
**How to avoid:** writer classification in `Admission` (queue/reject second writer absent declared disjoint scopes); read-only roles enforced at *toolset* level (like `explore_toolset()`), not prompt level; `FileOperationLockManager` as last-resort per-file guard only.
**Warning signs:** policy implemented as prompt text ("do not edit concurrently"); default concurrency 32 applying to writers.

### P5: Same-context self-review
**What goes wrong:** the reviewing agent shares the writer's context and rubber-stamps (models "reliably praise their own work") `[CITED: HARNESS-QUALITY.md S13]`.
**How to avoid:** reviewer = fresh child session (`fork_context: false`, no `resume_from`), inputs limited to task + diff + check output; test asserts child conversation shape; verdict must be `APPROVE` or a concrete failing scenario (contract in prompt + parsed receipt).
**Warning signs:** reviewer implemented as a side-call in the same session (`side_call.rs` pattern) or with parent history forked "for convenience".

### P6: Flaky eval
**What goes wrong:** single-run arms, tuning-set contamination, or fixture drift produce folklore instead of evidence.
**How to avoid:** offline gates first (`test_harness.py`, `validate.py` both-ways + trap rejection); five-run floor (`stats.py --five-run`); paired McNemar for pass/fail; held-out split untouched until final report; TUNING.md entries for failures; at-ceiling results labeled cost-only.
**Warning signs:** an arm compared against a baseline from a different binary revision; L1-only arms cited as quality evidence.

### Extra pitfalls found in code this session
- **Stop gate inert by default:** `run_stop_gate` returns `AllowStop` immediately when no hooks are enabled — a verify gate implemented *as a default hook config* would still be user-visible/removable and skipped when hooks are absent; implement as built-in code. `[VERIFIED: stop_gate.rs:246-249]`
- **Whole-file CRLF re-normalization:** current write-back converts every `\n` to `\r\n` when the file contained any CRLF — mixed-ending files get silently normalized. Corpus must cover it. `[VERIFIED: search_replace/mod.rs:734-738]`
- **Non-atomic editor writes:** crash mid-write leaves a torn file; also affects rewind snapshot fidelity. `[VERIFIED: computer/local/file_system.rs:56-88]`
- **Prefire fingerprint invalidation:** masking changes the history prefix; two-pass NOTE₁ reuse must be invalidated or recomputed. `[VERIFIED: compaction.rs:72 fingerprint_prefix; 239-330 prefire]`
- **Phase-8 rename churn:** this branch is mid-codemod (commits `08-04`, `08-05` at HEAD); env names are `OPEN_BUILD_*` and some shell files are being touched — expect rebase conflicts in `xai-grok-shell`; coordinate wave order with Phase 8 completion. `[VERIFIED: git log this session]`

## Code Examples

### Masking stage sketch (SC2) — insertion point in `run_compact_inner`
```rust
// crates/codegen/xai-grok-shell/src/session/compaction.rs, immediately BEFORE
// the `prepare_conversation_for_*summarization` block (line ~1012 today).
// Masking rewrites ToolResultItem.content (Arc<str>) in the owned Vec.
let (masked, mask_stats) = observation_mask::mask_old_tool_results(
    full_conversation,               // Vec<ConversationItem> (owned; fetched at :1000-1006)
    &MaskPolicy {
        keep_last_results: cfg.keep_last_k,        // 5..=10
        keep_errors: true,
        keep_current_reads: &current_read_set,     // from ReadBeforeWriteTracker + recent turns
        keep_current_verification: &last_verify_ids, // from the SC1 verify tracker
        keep_plan_and_todos: true,                 // latest todo_write results, plan reminders
    },
);
if masked_estimated_tokens(&masked) < threshold_tokens {
    // Commit masked history; SKIP the summarizer entirely (pitfall P3 guard).
    self.chat_state_handle.replace_history(masked).await; // exact API: planner to confirm
    return Ok(()); // + telemetry: compaction avoided by masking
}
// else fall through to existing summarization with `masked` as input.
```
Placeholder line (built from the paired assistant tool call in the `AssistantItem`):
`[tool run_terminal_command | cargo test -p foo | exit 0 | 18,204 B | full output: <session>/terminal/….log]`
(Source: pattern synthesized from QUAL-03 text + the bash saved-output convention `[VERIFIED: bash/mod.rs:368-369]`; API names like `replace_history` are `[ASSUMED]` — the chat-state actor's exact commit API must be confirmed by the planner; `CompactionStreamProc` in `xai-grok-compaction` is the trait seam used for state commit `[VERIFIED: lib.rs module docs]`.)

### Built-in verify gate sketch (SC1) — inside the stop path
```rust
// stop_gate.rs — BEFORE `if !self.has_enabled_hooks_for(event) { return AllowStop }`
if self.verify_gate_enabled() && !self.startup_hints.is_subagent {
    if let Some(cmd) = self.pending_verify_check().await {
        // edits since last green verify && a detected narrowest check exists
        match self.run_project_check(&cmd /* via bash-tool exec path, timeout */).await {
            CheckOutcome::Green { .. } => { self.mark_green_checkpoint().await; /* fall through: hooks may still block */ }
            CheckOutcome::Failed { truncated_output } => {
                if continuations_this_turn >= MAX_STOP_HOOK_CONTINUATIONS_PER_TURN {
                    return StopGateDecision::AllowStop; // fail open at cap (existing semantics)
                }
                return StopGateDecision::KeepWorking {
                    feedback: format!("Verification failed ({cmd}):\n{truncated_output}\nFix the failures before reporting done."),
                };
            }
            CheckOutcome::Timeout | CheckOutcome::Error => { /* fail open, annotate */ }
        }
    }
}
```
(`pending_verify_check`, `run_project_check`, `mark_green_checkpoint` are new; `StopGateDecision`, the cap constant, and the feedback path are existing `[VERIFIED: stop_gate.rs:9,236-340; turn.rs:1389-1399]`.)

### Review-role output contract (SC4) — addition to `xai-tool-types/src/task.rs`
```rust
pub const REVIEW_PROMPT: &str = "\
You are a clean-context code reviewer. You did NOT write this change. ...
Inputs: the original task, the unified diff, and the latest check output.
=== REQUIRED OUTPUT ===
Verdict: APPROVE  — only if you found no concrete failing scenario.
Verdict: REJECT   — cite at least one concrete failing scenario:
  - scenario: <inputs/state> → <wrong behavior>
  - evidence: path/to/file.rs:LINE (quote the line)
Budget: ≤2000 tokens total. Every claim cites path:line.";
```
(Contract shape modeled on the existing `PLAN_PROMPT` "## Required Output" section `[VERIFIED: task.rs PLAN_PROMPT read this session]`; text itself is a draft `[ASSUMED]`.)

## State of the Art (condensed — full sourcing in `.planning/research/HARNESS-QUALITY.md`)

| Old Approach | Current Approach | Evidence | Impact for Phase 13 |
|--------------|------------------|----------|---------------------|
| Prompt rules "verify your work" | Deterministic stop-time gate with feedback | E3d null + AgentLens 10.7% lucky passes [S18] | SC1 is code, not text |
| LLM summarization first | Mask observations first, summarize last | Complexity Trap: mask +2.6pp/−52.7% cost; hybrid −7% more [S9] | SC2 ordering is the whole point |
| Line-number edits | Content-anchored edits | 99.1% silent corruption under drift [S8]; Aider udiff 20%→61% [S4] | Tiers stay anchored |
| Multi-agent parallel writing | One writer + read-only fan-out | ParallACT 62%→16% [S25]; Anthropic 15× cost [S11] | Admission policy |
| Same-context self-review | Fresh-context adversarial review | Self-praise bias [S13] | `review` role with fork_context:false |
| Universal planning | Conditional, task-informed planning | +29.6pp at 24k, −10pp at 12k, −23pp info-starved [S3] | QUAL-07 policy shape |
| Single pass-rate evals | Paired, process-aware, tiered evals | Scaffold range 29.8pp [S23]; lucky-pass reordering [S18] | Already built in scripts/evals |

**Do-not-build (from HARNESS-QUALITY §9.3, aligns with QUAL-04):** vector-embedding code index; giant auto-generated AGENTS.md; parallel writers without scopes; stop-on-first-green as a cost rule.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `[ASSUMED]` chat-state actor exposes a history-replace/commit API usable post-masking (`replace_history` in sketch is illustrative) | SC2 sketch | Masking commit path needs a different seam (`CompactionStreamProc` or actor message); design unaffected, task estimate ± |
| A2 | `[ASSUMED]` `unicode_normalized_fallback` should default ON as tier 2 (QUAL-05 wording implies standard tiers); today defaults false | SC3 | If measurement shows regressions, keep config-gated; corpus decides |
| A3 | `[ASSUMED]` The verify gate should run the detected check through the bash tool's sandbox/permission path rather than a raw child process | SC1 | Raw spawn would bypass sandbox invariants; if bash-path reuse proves awkward, must still honor `ProcessScope` + egress rules |
| A4 | `[ASSUMED]` "Per family" in SC5 currently means the two DeepSeek models (only family in catalog; Phases 9-10 not landed) | SC5 | If provider phases land first, arms multiply per family |
| A5 | `[ASSUMED]` Reviewer runs read-only with check output supplied (QUAL-08 literal reading), not executing checks itself | SC4 | If reviewer must run checks, toolset + sandbox policy changes |
| A6 | `[ASSUMED]` False-done detection can key off final assistant text claim + hidden-check failure without a new model call | SC1/SC5 | May need a small classifier for claim detection; harness-side only, low risk |
| A7 | `[ASSUMED]` Phase 8 (rename codemod) completes before Phase 13 execution; env/brand names cited (`OPEN_BUILD_*`) are the post-rename surface | Constraints | Rebase conflicts; naming churn in touched files |

## Open Questions (for the planner / discuss-phase)

1. **Verify-gate scope for subagents:** gate on `SubagentStop` too, or parent-only? (Read-only children can't edit; writer children double work. Recommend parent-only v1.)
2. **Which check runs when detection is ambiguous** (workspace with 40 crates, edited file in 2): `cargo test -p <crate>` of edited crate vs `cargo check` workspace? Recommend narrowest-owning-crate test, fallback `cargo check`, hard timeout, fail-open.
3. **Masking persistence vs request-time:** persist masked history (real savings, breaks resume fidelity of raw outputs — mitigated by saved-output files + `updates.jsonl` retaining originals) vs request-time only (cache-stable, no summarization avoidance). QUAL-03 says "before summarization", implying persisted-at-compaction. Confirm the resume story: `updates.jsonl` remains the durable log, so masked state is reconstructable — verify with the replay tests (`session/storage/replay.rs`).
4. **Keep-list "current reads" definition:** reads since last edit? reads of files touched this prompt? Recommend: reads of files edited-or-read in the current prompt + last verification results + latest todo_write.
5. **Two-pass prefire vs masking interaction:** disable prefire when masking enabled (v1) or re-fingerprint? Recommend v1: masking runs at trigger time; prefire NOTE₁ invalidated by the existing fingerprint mechanism (confirm it covers masked content).
6. **`review` role trigger:** automatic on diff size, or model-invoked (`spawn_subagent type=review`), or both? QUAL-08 says "for large diffs" — recommend automatic suggestion at threshold + model-invocable always.
7. **Writer admission default:** queue (current `LimitBehavior::Queue`) vs reject for a second concurrent writer? Recommend queue with an annotation.
8. **Disjoint-scope declaration syntax** if implemented at all in v1 (evidence says don't until measured): recommend NOT building scope claims in Phase 13; serialize writers, note the extension point.
9. **Feature-flag defaults at ship:** verify gate and masking default-on or opt-in until SC5 arms pass? Recommend: land default-off behind `features.*`, flip default-on in the same phase only if the paired arm is green (matches DECISIONS discipline "a change only becomes a default if it clearly wins").
10. **Live-arm budget/key availability:** SC5 arms (5 runs × L2/L3/L4 × 2 models × ~5 arms) is real money and hours — needs a human checkpoint (config `human_verify_mode: end-of-phase` `[VERIFIED: .planning/config.json]`).
11. **`false_done` claim-detection heuristic** in harness: regex on final assistant text vs LLM judge vs trajectory-structure (verification_coverage=false AND pass=false)? Recommend structural definition first (no judge), documented in TUNING.md.
12. **Green-checkpoint granularity:** full `RewindPoint` snapshot vs diff-only marker? Snapshot machinery exists but large-repo cost — recommend reuse `capture_file_state` (already lazy/incremental per prompt — confirm cost).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| rustc/cargo (pinned) | all Rust work | ✓ | 1.94.0 (rust-toolchain.toml) | — |
| python3 | eval harness, encrypt_templates.py | ✓ | 3.14.10 | — |
| protoc | workspace build | ✓ | libprotoc 36.2 (`/usr/bin/protoc`) | — |
| disk free | workspace builds (~24 GB) | ✓ | 801 GB free (disk-guard ≥60 GB passes) | — |
| `DEEPSEEK_API_KEY` (live) | SC5 eval arms, false-done measurement | ✗ (not visible to this research session; not checked by value per secrets rule) | — | Offline gates + wiremock/unit tests proceed; live arms gated behind human checkpoint |
| flock build lock | team-rule heavy builds | ✓ (`/tmp/team-build.lock` convention) | — |
| strace | runtime egress tracing | ✗ (per AGENTS.md) | — | `scripts/egress-check.sh` (LD_PRELOAD logger) |

**Missing with no fallback:** none blocking offline work. **Missing with fallback:** live API key → live arms deferred to a checkpointed task.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[cfg(test)]` + per-crate integration tests; Python `scripts/evals/test_harness.py` (offline) |
| Config file | workspace `Cargo.toml` (profiles); no test-runner config file |
| Quick run command | `flock -w 900 /tmp/team-build.lock cargo test -p <crate> --lib` |
| Full suite command | `flock -w 900 /tmp/team-build.lock cargo test --workspace --no-fail-fast` (gate only; ~307 targets) |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| QUAL-02 | Gate blocks stop after unverified edits; feeds back; caps at 8; fails open | unit+integration (shell) | `cargo test -p xai-grok-shell --lib` (new `verify_gate` tests beside `stop_gate`) | ❌ Wave 0 |
| QUAL-02 | Check detector picks narrowest command per repo layout | unit (new module) | `cargo test -p xai-grok-shell --lib check_detect` | ❌ Wave 0 |
| QUAL-02 | Green checkpoint captured & restorable | integration (workspace) | `cargo test -p xai-grok-workspace` (checkpoint_store tests exist as pattern) | ❌ Wave 0 |
| QUAL-03 | Mask before summarize ordering; skip summarizer under threshold | unit (shell compaction) | `cargo test -p xai-grok-shell --lib compaction` | ❌ Wave 0 |
| QUAL-03 | Keep-list honored (errors/current reads/verification/plan/system) | unit (chat-state or shell) | `cargo test -p xai-chat-state --lib` | ❌ Wave 0 (pruner tests exist as pattern) |
| QUAL-04 | Bash mutation invalidates read tracker | unit (tools) | `cargo test -p xai-grok-tools --lib read_before_write` | ❌ Wave 0 |
| QUAL-05 | 30-case edit corpus incl. CRLF offset mapping | fixture-driven unit | `cargo test -p xai-grok-tools --lib search_replace` (helpers.rs tests extend) | ⚠ partial (typographic tests exist) |
| QUAL-05 | Atomic write leaves no torn file | unit (tools/computer) | `cargo test -p xai-grok-tools --lib file_system` | ❌ Wave 0 |
| QUAL-05 | First-try edit telemetry fields present | unit (shell telemetry) | `cargo test -p xai-grok-shell --lib tool_calls` | ❌ Wave 0 |
| QUAL-06 | Writer admission serializes; read-only roles can't write | unit (tools/task) | `cargo test -p xai-grok-tools --lib admission` (admission_tests.rs exists) | ⚠ partial |
| QUAL-06/08 | Reviewer child is fresh-context (shape assertion) | integration (shell subagent) | `cargo test -p xai-grok-shell --lib subagent` (`isolated_spawn_e2e.rs` exists as pattern) | ⚠ partial |
| QUAL-07 | Plan reminder fires per policy, capped | unit (agent/system_reminder) | `cargo test -p xai-grok-agent --lib system_reminder` | ⚠ partial (todo nudge tests exist) |
| QUAL-09 | Harness offline gates green; false_done metric parses | python offline | `python3 scripts/evals/test_harness.py && python3 scripts/evals/validate.py --tier L2,L3,L4` | ⚠ partial (false_done new) |
| All SC | Live paired arms recorded | manual/live | `RUNS=5 TIER=L2,L3 scripts/evals/run-baseline.sh` + `experiment.py` per arm + `stats.py --five-run` | ✗ human checkpoint |

### Sampling Rate
- **Per task commit:** `flock -w 900 /tmp/team-build.lock cargo test -p <touched crate> --lib` + `cargo fmt --all --check`
- **Per wave merge:** touched crates' full tests + `scripts/check-egress.sh --strict` (branding/egress touch) + `branding_surface` if user-facing output changed
- **Phase gate:** full `cargo test --workspace --no-fail-fast` green (modulo the 2 known host-env bwrap failures in KNOWN-ISSUES.md), clippy 0 errors, offline eval gates, then live arms at the human checkpoint

### Wave 0 Gaps
- [ ] `xai-grok-shell` verify-gate unit tests (new module + tests)
- [ ] masking keep-list unit tests in `xai-chat-state` or shell compaction tests
- [ ] edit-tier corpus fixture file (30 cases) under `xai-grok-tools`
- [ ] `harness.py` `false_done` metric + `test_harness.py` coverage
- [ ] admission writer-classification tests extending `admission_tests.rs`

## Security Domain

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — (no auth surface changes) |
| V3 Session Management | no | — |
| V4 Access Control | yes | Verify-gate commands execute under existing bash permission modes + sandbox; reviewer/explore children stay read-only at toolset level; plan mode read-only enforcement unchanged |
| V5 Input Validation | yes | Check-detector parses untrusted repo files (Cargo.toml/package.json/Makefile) — treat as data, never `eval` discovered strings through a shell beyond the permissioned bash path; masking placeholders embed tool-call args (untrusted-ish) — clip/escape (existing `clip_*` helpers pattern) |
| V6 Cryptography | no | — |

### Known Threat Patterns for this stack
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Verify gate becomes a new arbitrary-command path bypassing permissions | Elevation of Privilege | Run detected checks through the bash tool's permission/sandbox/`ProcessScope` path; never raw `Command::new`; no new egress destination (check-egress.sh --strict stays exit 0) |
| Malicious repo config injects a check command (e.g. `Makefile test: curl evil`) | Tampering/Information Disclosure | Gate inherits permission prompts/auto-mode policy of the session; document that auto-detect runs user-project commands the user already allowed the agent to run; honor folder-trust |
| Masking placeholder leaks secrets from tool output (keys printed by commands) | Information Disclosure | Placeholders carry metadata only (name/exit/bytes/path), not content — masking *reduces* secret surface in history; key-leak-check.sh stays green |
| Reviewer receives diff containing secrets → child session persistence | Information Disclosure | Same session-persistence redaction as parent; no new upload paths (none exist post-Phase-1) |
| Subagent writer admission bypass via MCP tools with write side-effects | Tampering | Writer classification must consider MCP/edit-capable toolsets, not just built-in edit kinds (planner: classify by permission-rule mutation surface) |

## Suggested Plan / Wave Breakdown

Dependencies: Wave 1 unblocks measurement for everything; Waves 2-4 are mutually independent (different crates); Wave 5 depends on 2-4 artifacts; Wave 6 last (live arms measure all).

- **Wave 1 — Measurement foundation (harness + telemetry):** `false_done` metric + claim-detection definition in `scripts/evals/harness.py` (+`test_harness.py`); in-product edit-outcome telemetry fields (search_replace variant/tier on `shell.tool.exec_done`/`ToolCallCompleted`); `subagent_tokens_share` harness metric. *Crates: scripts/evals, xai-grok-telemetry, xai-grok-shell (emit), xai-grok-tools (variant exposure).* Fully offline-testable.
- **Wave 2 — Edit discipline (QUAL-05):** tier-3 trailing-whitespace + tier-2 default decision; already-applied detection; CRLF offset-mapping fixes; atomic write via temp+rename; 30-case corpus; lock regression test. *Crates: xai-grok-tools only.* Offline.
- **Wave 3 — Observation masking (QUAL-03/04):** mask stage + keep-list + re-estimate/skip-summarize ordering + prefire fingerprint interaction; bash-mutation read-state/LSP invalidation; result-cap audit + continuation pointers. *Crates: xai-chat-state, xai-grok-shell/session/compaction.rs, xai-grok-tools (bash/read invalidation hooks).* Offline (unit tests with synthetic conversations).
- **Wave 4 — Verify-before-done + green checkpoint (QUAL-02):** edit-since-verify tracker; check detector module; built-in gate in stop path; truncated failure feedback; fail-open timeout; green checkpoint labeling + rewind surface. *Crates: xai-grok-shell (session), xai-grok-workspace (checkpoint label), config-types (FeatureSpec), pager (config-reference doc + optional UI).* Offline-testable with fake checks.
- **Wave 5 — Subagents, review, plan policy (QUAL-06/07/08):** `review` built-in + toolset + prompt contract; writer admission policy; background-by-default for read-only roles; evidence-summary contract + receipt; plan auto-suggest heuristic; plan reminder via ReminderPolicy; template re-encryption (`encrypt_templates.py` + not-stale test). *Crates: xai-tool-types, xai-grok-agent, xai-grok-tools/task, xai-grok-shell/agent/subagent + session_mode, pager docs.*
- **Wave 6 — Live measurement arms (QUAL-09, SC5) [human checkpoint]:** offline gates → baseline 5-run on L2/L3 → arms: verify-gate on/off, masking on/off, plan-policy on/off, reviewer on/off, E3a′, E3b′ (edit-format-only if feasible), E3d′ (prompt rules vs gate) × {deepseek-flash, deepseek-v4-pro} → `stats.py --five-run` paired reports → TUNING.md entries (incl. failures) → flip feature defaults only for clear wins → held-out final report.

Sizing note: Waves 2-5 are each roughly one PLAN; Wave 1 is small; Wave 6 is an execution+checkpoint plan, not a coding plan. If parallelization is enabled (`config.json` currently `parallelization: false` `[VERIFIED: .planning/config.json]`), Waves 2/3/4/5 are crate-disjoint enough to parallelize except shared touches in `xai-grok-shell` (Waves 3 and 4 both edit session code — serialize those two).

## Sources

### Primary (HIGH confidence — read from the repo this session)
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/{turn.rs, stop_gate.rs, turn_end.rs, turn_end_hooks.rs, workflow_write_smoke_check.rs, tool_calls.rs, session_mode.rs, post_tool_use_delivery.rs, prompt_offload.rs, laziness.rs}`
- `crates/codegen/xai-grok-shell/src/session/compaction.rs`; `crates/codegen/xai-grok-shell/src/agent/subagent/{prompt_turn_result.rs, attempt_runner.rs}`; `goal_role_tools.rs`
- `crates/codegen/xai-grok-tools/src/implementations/grok_build/search_replace/{mod.rs, helpers.rs, versions/}`; `editor_infra/{file_operation_lock.rs, read_before_write.rs}`; `grok_build/task/{types.rs, admission.rs, mod.rs}`; `computer/local/file_system.rs`; `util/{truncate.rs, mcp_truncate.rs}`
- `crates/codegen/xai-chat-state/src/{types.rs, actor/request_builder.rs}`; `crates/common/xai-grok-compaction/src/lib.rs`; `crates/codegen/xai-grok-sampling-types/src/conversation.rs`
- `crates/common/xai-tool-types/src/task.rs`; `crates/codegen/xai-grok-agent/src/{config.rs, system_reminder.rs}`; `crates/codegen/xai-grok-hooks/src/event.rs`; `crates/codegen/xai-grok-config-types/src/registry.rs`
- `crates/codegen/xai-grok-workspace/src/session/{file_state.rs, checkpoint.rs, checkpoint_store.rs}`
- `scripts/evals/{README.md, harness.py}`; `docs/TUNING.md`; `.planning/ROADMAP.md` (Phase 13); `.planning/REQUIREMENTS.md` (QUAL-01..09); `.planning/phases/12-*/12-EVAL-UPGRADE-NOTES.md`; `.planning/config.json`; `AGENTS.md`

### Secondary (MEDIUM confidence — project research docs, themselves source-tagged; not re-verified against external sources this session)
- `.planning/research/HARNESS-QUALITY.md` (S1-S41 evidence base: Complexity Trap masking numbers, TRAJEVAL/AgentLens/Termination-Lag, planning study, ParallACT, edit-format studies)
- `.planning/research/HARNESS-CURRENT.md` (2026-12-11 inventory; spot-checked against code this session — stop gate, pruning, subagent types, edit tool all confirmed current; treat unverified cells as MEDIUM)

### Tertiary (LOW confidence)
- None used for recommendations; all LOW items are confined to the Assumptions Log.

## Metadata

**Confidence breakdown:**
- Current-state map: HIGH — every cited symbol read via tool this session; discrete values quoted verbatim
- Integration approach: HIGH for seats (stop gate, compaction pipeline, task admission, editor) — verified; MEDIUM for exact new-API shapes (sketches)
- Effect-size claims (masking −52.7%, lucky-pass 10.7%, etc.): MEDIUM — inherited from project research with primary-source IDs; not re-fetched this session
- Measurement plan: HIGH offline / MEDIUM live (real-model arms never run on the new suite)

**Research date:** 2026-12-15
**Valid until:** ~2026-01-15 (stable code areas) — but Phase 8 rename is actively changing shell/pager files; re-verify line numbers at plan time.

**Package legitimacy:** N/A — this phase adds no external packages (all work is in-workspace Rust + existing Python stdlib scripts). No new outbound network destinations (egress invariant D6/D10/D13 respected; the verify gate runs local project checks through the existing permissioned bash path).
