# Phase 10: Provider-Neutral Model Layer + Reasoning Replay — Research

**Researched:** 2026-12-15
**Domain:** Rust workspace — neutral conversation model, per-provider reasoning payloads, model capability schema
**Confidence:** HIGH (codebase state verified by direct file reads this session; provider-behavior claims cited from `.planning/research/MODEL-ADAPTATION.md`, fetched 2026-12-11 from provider docs)
**Tree state at research:** branch `open-build`, HEAD `f06e6bb0` (Phase 8 / 08-05 Task 3 gate fix in progress; a full-workspace test gate was running — this research was strictly read-only, output staged outside the repo)

## Summary

Phase 10 replaces the last provider-shaped hole in the neutral conversation model and adds a per-model capability table. Today `ConversationItem::Reasoning` wraps **the OpenAI Responses wire type directly** — `pub use async_openai::types::responses as rs;` [VERIFIED: crates/codegen/xai-grok-sampling-types/src/lib.rs:36] — so the "neutral" item is OpenAI-shaped, and the other two backends smuggle their reasoning through it: the Anthropic Messages stream transform stuffs the thinking `signature` into `rs::ReasoningItem.encrypted_content` with an empty `id` [VERIFIED: crates/codegen/xai-grok-sampler/src/stream/messages.rs:379-390], and the Chat Completions path synthesizes a summary-only item from accumulated `reasoning_content` text [VERIFIED: crates/codegen/xai-grok-sampler/src/stream/chat_completions.rs:285-288]. Producer identity is then *guessed at replay time* by a field-shape heuristic in the Messages converter [VERIFIED: crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs:276-285], the Responses converter replays **any** reasoning item with no producer check at all [VERIFIED: crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs:279-284], and the Chat converter folds **any** producer's reasoning text into `reasoning_content` [VERIFIED: crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs:198-203]. That is pitfall A1 live in the tree.

The good news: Phase 7 already built the three-backend seam (per-backend stream transforms, tolerant decoding, `OpaqueOutputItem` retention, raw-SSE fixtures, wiremock suites), the Messages usage adapter already implements the A5 full-prompt invariant [VERIFIED: crates/codegen/xai-grok-sampler/src/stream/messages.rs:521-533], and the milestone research file `.planning/research/MODEL-ADAPTATION.md` §8/§10 contains a complete capability-schema and neutral-`ReasoningItem` blueprint that maps 1:1 onto ADAPT-01/REASON-01. Phase 10 is mostly *migration plus policy*, not invention. The three concrete gaps versus the requirements: (1) `redacted_thinking` blocks are received and **dropped** — never stored, never replayed [VERIFIED: crates/codegen/xai-grok-sampler/src/stream/messages.rs:259-262] — violating REASON-02; (2) the DeepSeek backfill sanitizer and (at the stream layer) nothing else is family-gated — `ensure_reasoning_content_for_tool_calls` runs for *every* Chat Completions provider [VERIFIED: crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs:226-231, 330-335] — violating REASON-04; (3) there is no explicit provider-switch reasoning policy — today a cross-`model_family` switch triggers *lossy compaction* [VERIFIED: crates/codegen/xai-grok-shell/src/session/acp_session_impl/model_switch.rs:186-209] and switches between models that don't declare a family leak reasoning across providers silently.

**Primary recommendation:** Follow MODEL-ADAPTATION.md §10.1: introduce a neutral `ReasoningItem { display_text, provider, model, provider_payload, credential_id? }` in `xai-grok-sampling-types` with `From/Into<rs::ReasoningItem>` bridges, stamp the producer at capture time in the three stream transforms, make every converter's replay decision a pure function of `(item.provider, target_family)`, capture `redacted_thinking` as its own payload shape, gate the DeepSeek sanitizers on `ModelFamily::DeepSeek`, and put the `ModelCapabilities` schema (§8.2) in `xai-grok-sampling-types` with family presets + `Generic` defaults + load-time contradiction rejection wired into `Config::new_from_toml_cfg`. Persisted-session compatibility is the highest-risk workstream: existing `chat_history.jsonl` rows serialize the `rs::ReasoningItem` shape and must keep loading (REASON-01), so the serde bridge — not the type change — is where the plan should spend its care.

<user_constraints>
## User Constraints

**No `10-CONTEXT.md` exists** — `/gsd-discuss-phase` has not run for Phase 10; there are no locked user decisions, discretion markers, or deferred ideas beyond the roadmap. The binding constraints are therefore the roadmap phase brief, the requirement texts, and AGENTS.md:

### Project Constraints (from AGENTS.md — repo root and crates/codegen/xai-grok-shell/AGENTS.md)

- **Toolchain pinned:** Rust 1.94.0 (`rust-toolchain.toml`) — do not bump. `cargo fmt --all --check` clean; clippy 0 errors (16 pre-existing warnings tolerated).
- **Clippy bans** (repo-root `clippy.toml`): `dunce::canonicalize`; HTTP clients via `xai_grok_extra_ca`; child processes via `xai_tty_utils::ProcessScope`; home dirs via `xai-dirs`; production crates deny `clippy::indexing_slicing`.
- **Egress invariants (D6/D10/D13):** the only outbound destinations are the configured model provider and user-configured MCP servers; a change that adds an outbound destination is stop-and-ask. `scripts/check-egress.sh --strict` must stay exit 0. API keys never reach logs, saved sessions, panic text, or commits; `scripts/key-leak-check.sh` green. **Phase 10 relevance:** reasoning `provider_payload` bytes and any `credential_id` get persisted to `chat_history.jsonl` — the credential *identifier* may persist, the credential *value* never may; provider error text containing reasoning/signature fragments must be redacted before logging (MODEL-ADAPTATION.md §13.3).
- **Prompt templates** under `crates/codegen/xai-grok-agent/templates/` are XOR-obfuscated; after editing any template run `python3 scripts/encrypt_templates.py` and keep `test_encrypted_templates_not_stale` green. (Phase 10 should NOT need to touch templates — family prompt blocks are Phase 12/ADAPT-02.)
- **Config reference is hand-edited:** `crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md`; when a key is added/removed in the live registries, update the page by hand; `config_docs` tests (feature `config-docs`) verify sync. **Phase 10 relevance:** any new `[model.<id>]` capability-override keys must land in that page in the same phase [CITED: crates/codegen/xai-grok-shell/AGENTS.md].
- **Disk/build discipline:** `flock -w 900 /tmp/team-build.lock` around every heavy build/test; `scripts/disk-guard.sh` before workspace builds; per-crate `cargo test -p <crate>` during work; one shared `CARGO_TARGET_DIR`; full `cargo test --workspace` only at the final gate; `scripts/test-gate.sh` + refreshed `test-gate.expected` (counts asserted; refresh only from a green run, never hand-edit).
- **Commits:** small logical commits, one change each (C1); build+tests green after every merge (C3); deletions must be real deletions (C4). `DECISIONS.md` wins on conflict.
- **Do not edit in a generic scrub:** `xai-grok-env`, `xai-grok-config/src/endpoints.rs`, `xai-grok-models`, `xai-grok-sampling-types`, `xai-grok-sampler` are adapter/endpoint-owned — Phase 10 edits there must be deliberate, scoped changes.
- **Team rules:** never invent API contracts; bounded change only; dependency manifests are edit-ask; no new outbound network destinations without approval; verification honesty (NOT RUN with reason, never claimed green).
</user_constraints>

<phase_requirements>
## Phase Requirements

Full texts verified in `.planning/REQUIREMENTS.md` (lines 65-143) [VERIFIED: .planning/REQUIREMENTS.md:65,70,72,74,76,78,82,131,143]:

| ID | Description (abridged; full text in REQUIREMENTS.md) | Research Support |
|----|-------------|------------------|
| REASON-01 (P0) | Neutral `ReasoningItem { display_text, provider, model, provider_payload, credential_id? }` preserves provider bytes verbatim; bridges to/from `rs::ReasoningItem`; legacy `ReasoningContent` read-only for old sessions | §Current-State 1-3; §Approach SC1; blueprint MODEL-ADAPTATION.md §10.1 |
| REASON-02 (P0) | Anthropic `thinking` + `redacted_thinking` replayed complete, unmodified, original order alongside `tool_use`; never synthesized; signature round-trip byte-identical | §Current-State 2, 4 (redacted currently DROPPED); §Approach SC2 |
| REASON-03 (P0) | OpenAI reasoning items replayed in order with function calls; stateless requests include `reasoning.encrypted_content`; never replayed by id in stateless mode; unknown output items preserved | §Current-State 2, 4 (already largely true post-Phase 7); §Approach SC2 |
| REASON-04 (P0) | DeepSeek `reasoning_content` backfill + typographic-quote repair remain DeepSeek-family only; no generic sanitizer on Messages/Responses turns | §Current-State 6 (exact call sites); §Approach SC2/SC5 |
| REASON-05 (P0) | Switch policy: same provider+model+credential → byte-exact replay; different → drop reasoning with visible note keeping assistant text; preservation-required provider → refuse switch; resume never replays another provider's reasoning; no fabricated signature/encrypted data | §Current-State 5 (family-switch compaction today); §Approach SC3 |
| REASON-07 (P1) | Golden-trajectory tests: same internal transcript through all three backends → equivalent neutral responses; second-turn replay byte-matches provider requirements; signature/encrypted lengths unchanged | §Validation Architecture; existing fixture/wiremock infra §Current-State 8 |
| BACKEND-09 (P1) | `xai-chat-state` imports no provider wire type (`ChatCompletion*`, `messages::`, `types::responses`); neutral `ConversationRequest/Response/Item/TokenUsage/ApiBackend` is the whole contract | §Current-State 1 (today: production imports clean; `rs::` leaks through the `Reasoning`/`BackendToolCall` variant payloads and test construction); §Approach SC4 |
| ADAPT-01 (P0) | Per-model capability schema: family, wire, limits, reasoning (support/surface/round-trip/preserve/effort/default/display/disable), tool (parallel/disable/choice/strict/result placement), cache (mechanism/max breakpoints/min tokens/TTL/usage fields/invalidators), sampling parameter policies, max-output field/range/stop count, prompt (system role/formatting/reasoning instruction/cache layout/family block), request (max bytes/timeout/stream usage); conservative `Generic` defaults; explicit overrides win; invalid combinations fail at load | §Current-State 7; blueprint MODEL-ADAPTATION.md §8.2-§8.7 (complete Rust sketch + family defaults table + contradiction checks) |
| ADAPT-07 (P1) | Per-family usage/stop adapters keep `prompt_tokens` = full prompt (Anthropic sums input + cache read + cache creation), expose cached subset, cache creation, reasoning tokens; retain raw stop reason; provider `total_tokens` wins | §Current-State 5 (Messages/Responses done; Chat/DeepSeek cache-hit fields NOT captured); §Approach SC5 |
</phase_requirements>

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Neutral `ReasoningItem` type + bridges | `xai-grok-sampling-types` (shared vocabulary crate) | — | Already owns `ConversationItem` and is the only crate shared by chat-state, sampler, and shell without wire leakage [VERIFIED: crates/codegen/xai-grok-sampling-types/src/lib.rs:1-5 doc: "It contains no I/O … Downstream crates like `xai-chat-state` can depend on it"] |
| Producer stamping at capture | `xai-grok-sampler` stream transforms (`stream/{chat_completions,messages,responses}.rs`) | — | The transform is the only place that *knows* the producing backend/model; must stamp before the item enters chat state |
| Producer-aware replay lowering | `xai-grok-sampling-types/src/conversation/{chat_completions,messages,responses}.rs` converters | `xai-grok-sampler` client (Responses stateless includes) | Converters already own per-backend wire mapping; replay policy is a pure function of (item.provider, target backend/family) |
| Switch/resume reasoning policy + visible note | `xai-grok-shell` session actor (`session/acp_session_impl/model_switch.rs`, `agent/handlers/model_switch.rs`) | pager (notification rendering) | The shell owns model-switch orchestration and already runs the family-switch compaction + banner machinery |
| Capability schema + family presets + validation | `xai-grok-sampling-types` (schema) — open question vs `xai-grok-providers` (Phase 9 crate) | `xai-grok-shell` `agent/config.rs` (resolution into `ModelInfo`/`sampling_config_for_model`), `Config::new_from_toml_cfg` (load-time rejection) | See §Open Questions Q1 — dependency direction argument favors sampling-types; Phase 9 D-09-01 placed registry schema in providers |
| Usage normalization per family | `xai-grok-sampler` stream transforms + `xai-grok-sampling-types` `TokenUsage` constructors | status-line/headless consumers (read-only) | A5 invariant lives at the adapter, never at call sites (MODEL-ADAPTATION.md §10.5) |
| DeepSeek-family gating of sanitizers | `xai-grok-sampling-types` chat converter (backfill), `xai-grok-sampler` stream (quote repair) | — | Both sites are pure functions; gate on a family value carried by the request/config, not on base_url or model-id string matching |
| Legacy session read bridge | `xai-grok-sampling-types` (`upgrade_legacy_reasoning`) + `xai-grok-shell` `session/storage/jsonl/mod.rs` load path | — | Existing read-time upgrader is the established bridge point [VERIFIED: crates/codegen/xai-grok-shell/src/session/storage/jsonl/mod.rs:1042] |

## Standard Stack

No new external packages. Everything is internal crates or already-pinned dependencies:

### Core
| Library/Crate | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `xai-grok-sampling-types` | workspace path | Neutral conversation + wire types; home of new `ReasoningItem`, `ModelFamily`, `ModelCapabilities` | Already the shared no-I/O vocabulary crate [VERIFIED: src/lib.rs:1-16] |
| `xai-grok-sampler` | workspace path | Stream transforms (producer stamping), client (Responses stateless includes, dispatch) | Phase 7 restored three-backend seam here |
| `async-openai` (fork) | git `our-forks/async-openai` rev `95b52ebd`, patched over 0.33.0 | Source of `rs::ReasoningItem` (bridge target) | Pinned in root `Cargo.toml` `[patch.crates-io]` [VERIFIED: Cargo.toml:3-4,126] — do not change |
| `xai-grok-shell` | workspace path | Config/catalog resolution, session actor, switch policy, persistence load bridge | Owns `ModelInfo`/`ModelEntry`/`resolve_model_list`/`sampling_config_for_model` |
| `xai-chat-state` | workspace path | Conversation actor; must stay wire-free (BACKEND-09) | Imports only neutral types in production code today |
| `xai-grok-providers` | **does not exist yet** — Phase 9 artifact | Registry: `ProviderId`, `ProviderDef`, `Registry`, `HostBinding`, `CredentialSource`, `ProviderModelDef` | Phase 10 keys capabilities by `(provider_id, model)` per Phase 9 D-09-04 identity |
| `wiremock` + raw-SSE fixtures | existing dev-dep | Golden-trajectory + replay conformance tests | `crates/codegen/xai-grok-sampler/tests/{messages_wire,responses_wire,chat_completions_wire}.rs` + `tests/fixtures/{messages,responses}/*.sse` already exist |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Neutral `ReasoningItem` with `serde_json::Value` payload | Per-provider typed payload enum (`Anthropic(ThinkingBlock) \| Openai(rs::ReasoningItem) \| Deepseek(String)`) | Typed enum re-imports wire types into the neutral contract (breaks BACKEND-09 spirit) and cannot carry unknown future fields; MODEL-ADAPTATION.md §10.1/§10.2 explicitly recommends opaque JSON + the existing `OpaqueOutputItem` escape-hatch pattern. Opaque payload also matches REASON-01's "preserves provider bytes verbatim" |
| `provider_payload: serde_json::Value` | `provider_payload: Arc<str>` raw JSON text | Value is fine; but if byte-exactness of key order matters for Anthropic signatures, store the *signature string* verbatim inside the payload (signatures are strings, not re-serialized objects) — round-trip test must assert byte equality |
| Capability schema in `xai-grok-providers` | in `xai-grok-sampling-types` | See Q1. sampling-types is visible to converters without new edges; providers is the registry-schema owner per D-09-01 |

**Installation:** none. Lockfile must not change (`Cargo.lock` diff empty is a Phase 9 plan gate and should be a Phase 10 gate too).

## Package Legitimacy Audit

Not applicable — Phase 10 installs **zero** external packages. All crates are workspace path members; `async-openai` stays at the pinned fork rev. Planner should keep the `git diff | grep Cargo.lock` empty-check from the Phase 9 plan template.

## Current-State Map (code-grounded, all paths read this session)

### 1. The neutral conversation model — and the `rs::` leak

`crates/codegen/xai-grok-sampling-types/src/conversation.rs` (5,203 lines) is the neutral contract. The reasoning-relevant shape [VERIFIED: conversation.rs:74-99]:

```rust
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConversationItem {
    System(SystemItem),
    User(UserItem),
    Assistant(AssistantItem),
    ToolResult(ToolResultItem),
    BackendToolCall(BackendToolCallItem),
    Reasoning(rs::ReasoningItem),          // ← OpenAI Responses wire type
    OpaqueOutputItem { backend: ApiBackend, item: serde_json::Value },
}
```

with `pub use async_openai::types::responses as rs;` [VERIFIED: lib.rs:36]. So the on-disk serde tag for reasoning rows is `"type":"reasoning"` carrying the async-openai `ReasoningItem` fields (`id: String`, `summary: Vec<SummaryPart>`, `content: Option<Vec<ReasoningTextContent>>`, `encrypted_content: Option<String>`, `status`) — fields verified from construction/use sites [VERIFIED: stream/messages.rs:384-390; conversation.rs:1515-1525]. The `Reasoning` variant docstring already states the design intent: sibling items keep interleaved order byte-stable for prefix KV-cache hits [VERIFIED: conversation.rs:89-91].

`OpaqueOutputItem` (added Phase 7, plan 07-03) is the precedent pattern for Phase 10: backend-tagged opaque JSON that "the Responses request path replays in wire order, while the Messages and Chat converters drop it so a payload never crosses providers" [VERIFIED: conversation.rs:92-98]. **The neutral `ReasoningItem` is exactly this pattern applied to reasoning.**

Other relevant neutrals in the same file:
- `AssistantItem { content, tool_calls, model_id: Option<String>, model_fingerprint, reasoning_effort }` — `model_id` already exists per assistant turn [VERIFIED: conversation.rs:276-298]. Its docstring: "Old sessions on disk may still carry a `reasoning` field; serde silently ignores it on read" [VERIFIED: conversation.rs:273-275].
- `ConversationResponse { items, stop_reason, usage, cost_usd_ticks, message_chunks_emitted, doom_loop_signals, stop_message, message_id, raw_stop_reason, stop_sequence }` [VERIFIED: conversation.rs:881-916] — `raw_stop_reason` already satisfies ADAPT-07's "retain the raw stop reason".
- Helpers that must keep working through the bridge: `reasoning_item_text(&rs::ReasoningItem)` (:1497), `synthesized_reasoning_item(text)` (:1515), `inject_streaming_reasoning_fallback` (:1529), `ConversationResponse::reasoning_items()` (:954-959), `empty_reason()`'s `ReasoningOnly` classification (:998-1005), token estimation `estimate_item_tokens` for `Reasoning` (max of text vs base64-scaled encrypted, not sum) [VERIFIED: crates/codegen/xai-chat-state/src/actor/state.rs:287-301 tests].
- `xai_grok_compaction::CompactionItem for ConversationItem` bridge — `Self::Reasoning(r) => reasoning_item_text(r)` via `text_content()` [VERIFIED: conversation.rs:1430, 1440-1475].

### 2. How each backend represents reasoning today (capture)

| Backend | Capture site | Shape stored in `rs::ReasoningItem` | Producer identifiable? |
|---|---|---|---|
| Chat Completions (DeepSeek) | `stream/chat_completions.rs` — `reasoning_acc` from `delta.reasoning_content` (:189-200), emitted at end via `synthesized_reasoning_item(reasoning_acc)` (:285-288); non-stream via `chat_response_message_to_conversation_items` (conversation/chat_completions.rs:273-291) | `id: ""`, `summary: [SummaryText(text)]`, `content: None`, `encrypted_content: None` | Only by field-shape heuristic |
| Anthropic Messages | `stream/messages.rs` — per thinking block: `thinking_acc` + `signature` (first `SignatureDelta` replaces start-seeded value, later ones append — :288-296); at `content_block_stop` builds `rs::ReasoningItem { id: String::new(), summary: [text], content: None, encrypted_content: Some(signature) }` (:366-391); each block becomes its own item (:111-115); emits `SamplingEvent::ReasoningCompleted { signature }` (:347-352); narration detection base64-decodes the signature prefix looking for `b"narration"` (`signature_marks_narration`, :630-644) | signature in `encrypted_content`, empty `id`, text in `summary` | Only by heuristic ("Messages producer leaves `id` empty and `content` unset" — conversation/messages.rs:276-281) |
| Anthropic `redacted_thinking` | `stream/messages.rs:259-262`: `ContentBlock::RedactedThinking { .. } => {}` — comment: "Its opaque `data` blob is not forwarded as a `SamplingEvent`; no consumer claims redacted_thinking support". The wire type exists only so streams deserialize: "request-building and the sampler never construct one" [VERIFIED: crates/codegen/xai-grok-sampling-types/src/messages.rs:152-156] | **DROPPED — REASON-02 gap** | n/a |
| OpenAI Responses | `response_to_conversation_items` keeps `rs::OutputItem::Reasoning(r)` verbatim as `ConversationItem::Reasoning(r)` (conversation/responses.rs:56-58); streaming deltas splice in via `inject_streaming_reasoning_fallback` (stream/responses.rs:823-825); unknown terminal items become `OpaqueOutputItem { backend: Responses, item }` inserted before the trailing assistant (stream/responses.rs:837-852) | full wire item: `id: "rs_*"/"tco_*"`, `encrypted_content`, `summary`, `content`, `status` | By id prefix + `content` presence (heuristic) |

Request-side Responses stateless mode is already correct for REASON-03: `client.rs:1459-1461` forces `store = Some(false)` ("The API defaults `store` to true, which breaks ZDR compliance") and `client.rs:1478-1481` always appends `rs::IncludeEnum::ReasoningEncryptedContent` to `include` [VERIFIED: crates/codegen/xai-grok-sampler/src/client.rs:1459-1481]. Replay sends the full item (never id-only) with output-only `status` stripped [VERIFIED: conversation/responses.rs:279-284]. `patch_reasoning_text_types` injects the `type:"reasoning_text"` discriminator async-openai omits (conversation/responses.rs:239-260) — a fork-upstream wart the bridge must preserve.

### 3. Legacy persisted-session shapes and bridge points

Three on-disk generations, all read through one loader:

1. **v0**: raw `ChatRequestMessage` rows with top-level `reasoning_content` string.
2. **v1 with singular `reasoning: ReasoningContent`** on the assistant row — the legacy struct [VERIFIED: conversation.rs:404-417]:
   ```rust
   pub struct ReasoningContent {
       pub text: Option<Arc<str>>,       // "Plain text reasoning (always text for display)"
       pub encrypted: Option<Arc<str>>,  // "Encrypted reasoning content (Responses API only)"
       pub id: Option<Arc<str>>,         // "Original reasoning item ID from the Responses API"
   }
   ```
3. **v1 with `raw_output: Vec<rs::OutputItem>`** (backend-search era) and **current v1 sibling `Reasoning` rows** (`"type":"reasoning"` + rs fields).

The read bridge is `upgrade_legacy_reasoning(raw, sibling_btc_ids_seen)` [VERIFIED: conversation.rs:1562-1647], called per line by the chat-history loader [VERIFIED: crates/codegen/xai-grok-shell/src/session/storage/jsonl/mod.rs:1042]. It lifts legacy shapes into sibling `ConversationItem::Reasoning` items via `build_synthetic_reasoning(id, text, encrypted)` (conversation.rs:1651-1674). Loader dispatch on `CHAT_FORMAT_VERSION = 1` [VERIFIED: crates/codegen/xai-grok-shell/src/session/persistence.rs:47]: new versions parse `ConversationItem` first with `ChatRequestMessage` fallback; old versions the reverse (storage/jsonl/mod.rs:1021-1033). `CHAT_HISTORY_FILE = "chat_history.jsonl"` [VERIFIED: crates/codegen/xai-grok-shell/src/session/storage/mod.rs:37]; `chat_history.jsonl` is itself a derived cache rebuildable from `updates.jsonl` (storage/mod.rs:254-270).

**Phase 10 consequence:** the *current* sibling format (`rs::ReasoningItem` JSON) becomes a fourth legacy shape the moment the neutral item lands. The bridge must (a) keep deserializing rows without a `provider` field, (b) infer producer for old rows with the same heuristic now in conversation/messages.rs:276-285 (empty `id` + `encrypted_content` → Anthropic signature; `rs_*`/`tco_*` id or `content` present → OpenAI; summary-only → DeepSeek/chat), and (c) optionally use the following `AssistantItem.model_id` as corroboration. New writes stamp `provider`/`model` explicitly so inference never runs again. REASON-01: "legacy `ReasoningContent` is read-only for old sessions" — i.e., no new writes in that shape; same should hold for the rs-shape.

### 4. Replay paths (where reasoning is sent back, dropped, or leaked)

- **Request assembly (neutral):** `xai-chat-state` `build_conversation_request` clones the conversation, applies image budget/pruning, runs `ModelRequestHistory::from_raw(...).into_items()` (agent-message labeling; passthrough otherwise — compaction_utils.rs:16-41), and passes items through untouched [VERIFIED: crates/codegen/xai-chat-state/src/actor/request_builder.rs:23-105]. No reasoning logic in chat-state — good for BACKEND-09.
- **Chat converter:** `conversation_to_chat_messages` folds every `Reasoning` sibling run into the next assistant's `reasoning_content` via `reasoning_item_text` (producer-blind — an Anthropic thinking text or OpenAI summary gets replayed as DeepSeek reasoning) [VERIFIED: conversation/chat_completions.rs:190-231]; then `ensure_reasoning_content_for_tool_calls(&mut out, false)` backfills `REASONING_PLACEHOLDER = "(reasoning content omitted)"` (:234) on tool-call assistants, and again with `include_plain_assistants = true` when the request carries `tools` (:330-335) — the DeepSeek doc-driven behavior [CITED: MODEL-ADAPTATION.md §14 [DS-THINK], verified 2026-12-11]. **Runs for every ChatCompletions provider today — REASON-04 requires family gating.**
- **Messages converter:** `build_messages_request` replays a `Reasoning` item as `ContentBlock::Thinking { thinking: reasoning_item_text(r), signature: r.encrypted_content }` only when (a) `thinking_enabled` (effort maps via `ReasoningEffort::to_messages_api`, which returns `None` for `None|Minimal` [VERIFIED: crates/codegen/xai-grok-sampling-types/src/types.rs:802-807]) and (b) the item passes the foreign-producer heuristic (`!r.id.is_empty() || r.content.is_some() || signature.is_empty()` → drop) [VERIFIED: conversation/messages.rs:167-292]. **`redacted_thinking` is never reconstructed — REASON-02 gap #2.** Thinking blocks land in `pending_assistant` ahead of text/tool_use blocks of the same turn, preserving order; tool_choice `Required`/`Function` downgrade to `Auto` while thinking (:326-335); `ThinkingConfig::Adaptive { display: Some(Summarized) }` is the only mode sent (:345-350) even though the wire enum models `Enabled { budget_tokens }` / `Disabled` too [VERIFIED: messages.rs:203-216].
- **Responses converter:** typed path replays any `Reasoning` item verbatim minus `status` [VERIFIED: conversation/responses.rs:279-284]; raw path `build_responses_input_json` splices `OpaqueOutputItem { backend: Responses }` at original position and skips other backends' opaques (:213-237). **No producer check on Reasoning — an Anthropic signature in `encrypted_content` would be replayed to OpenAI as its own encrypted blob.** Today this is masked (not fixed) by family-switch compaction.
- **Side calls (title/recap/turn-summary/suggestions):** `should_strip_side_call_reasoning(backend, effort)` strips reasoning only for Messages without a thinking-mapping effort [VERIFIED: crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs:91-101]; recap applies it (acp_session_impl/recap.rs:119-123); over-budget recap always strips (helpers/session_recap.rs:195).
- **Compaction:** `strip_reasoning_blocks` drops every `Reasoning` sibling [VERIFIED: crates/codegen/xai-chat-state/src/compaction_utils.rs:75-81]; `prepare_conversation_for_summarization` strips tools+reasoning+images ("Reasoning must go because text mutation invalidates signed `thinking` blocks, which strict providers reject with a 400" :104-111); verbatim summarization takes a `strip_reasoning: bool` computed by `compaction_strips_reasoning(api_backend) = matches!(backend, ApiBackend::Messages)` [VERIFIED: crates/codegen/xai-grok-shell/src/session/compaction.rs:133-134, 261, 369, 960-961]. **This backend-hardcoded predicate is a capability-table candidate (`reasoning.round_trip`/cache invalidators) in ADAPT-01.**
- **Model switch:** `agent/handlers/model_switch.rs:63-71` computes `is_family_switch` by comparing `ModelInfo.model_family` strings (both must be `Some` and differ); `acp_session_impl/model_switch.rs:186-209` then runs a lossy `run_compact_only` with banner `MODEL_FAMILY_SWITCH_COMPACT_BANNER = "Switching model. Compacting…"` [VERIFIED: crates/codegen/xai-grok-shell/src/extensions/notification.rs:508-511] if `history_has_model_minted_items()` (any Assistant/Reasoning/BackendToolCall — :596-609). Models without a declared family switch with **no** reasoning handling at all. There is no "drop reasoning, keep text, show note" path and no refusal path today.
- **Persistence/resume:** every response item (reasoning siblings included) is pushed to chat-state and persisted (`record_response_items` — acp_session_impl/sampler_turn.rs:2226-2240); sessions store `current_model_id: acp::ModelId` (session/persistence.rs:1159, 1270-1271); resume applies it through the same `model_switch::apply`. Phase 9 will store "the resolved catalog key plus the provider id" (D-09-04). Fork/copy paths already carry a `strip_reasoning` option [VERIFIED: crates/codegen/xai-grok-shell/src/session/storage/mod.rs:923, 950; storage/jsonl/copy.rs:322-323].

### 5. Usage normalization (A5 / ADAPT-07)

`TokenUsage` invariant is documented in-tree: "`prompt_tokens` is always the FULL prompt size (uncached + cache reads + cache writes) and `cached_prompt_tokens` is only the cache-hit subset; do not subtract" [VERIFIED: conversation.rs:817-834] plus `cache_creation_prompt_tokens`, `cache_miss_prompt_tokens()`, `cache_hit_rate()` (:844-856), `From<Usage>` (:859-877).

| Backend | Adapter | A5 status |
|---|---|---|
| Messages | `stream/messages.rs:521-533`: `total_prompt_tokens = final_input_tokens + cache_read + cache_creation`; comment "Match the OAI Responses convention: prompt_tokens holds the full prompt" | **Done** (Phase 7) |
| Responses | `stream/responses.rs:774-782`: `prompt_tokens = u.input_tokens`, `cached = u.input_tokens_details.cached_tokens`, `reasoning_tokens` from output details; `cache_creation = 0`; decoder rewrites `total_tokens` to `context_details.input + output` | **Done** (Phase 7); `total_tokens` provider-reported |
| Chat/DeepSeek | `From<Usage>`: `prompt_tokens` as-is (wire already full), `cached` from `prompt_tokens_details.cached_tokens` only | **Gap:** DeepSeek's documented `prompt_cache_hit_tokens`/`prompt_cache_miss_tokens` top-level fields are NOT in `Usage` [VERIFIED: types.rs:536-557 — no such fields] and are silently dropped. MODEL-ADAPTATION.md A5/§3.4 records DeepSeek reporting `prompt_cache_hit_tokens` [CITED: MODEL-ADAPTATION.md, from api-docs.deepseek.com 2026-12-11]. ADAPT-07's DeepSeek adapter should map hit→`cached_prompt_tokens` (accepting either wire spelling) |
| Ledger | `xai-chat-state/src/usage.rs` `UsageLedger`/`UsageTotals` consume `TokenUsage` (cached_read, cache_creation, reasoning buckets present; cost ticks normalized via `reported_cost_ticks`) [VERIFIED: usage.rs:29-60] | Session-keyed, **not** per-model rows (Phase 11 work) |

Pricing fallback (model-adaptation critical list): `PricingTable::for_model` falls back to `DEFAULT_PRICING_MODEL = "deepseek-v4-pro"` rates for any unknown model [VERIFIED: crates/codegen/xai-grok-status-line/src/pricing.rs:24, 102-112], and `cost_usd` bills cache creation at the **miss** rate with no write premium (:119-135). ROADMAP D14 assigns "unpriced" behavior to Phase 11; Phase 10's capability schema should carry `read_multiplier`/`write_multiplier` (CacheCaps, MODEL-ADAPTATION.md §8.2) so Phase 11 can consume them — **do not re-price in Phase 10** (boundary; see Q4).

### 6. DeepSeek-specific behaviors needing family gates (REASON-04)

| Behavior | Site | Today's gate | Required gate |
|---|---|---|---|
| `reasoning_content` backfill (`REASONING_PLACEHOLDER`) on tool-call assistants, and on all prior assistants when `tools` present | `conversation/chat_completions.rs:226-231` (final pass) and `:330-335` (tools mode, inside `From<ConversationRequest> for ChatCompletionRequest`) | none — every ChatCompletions provider | `family == DeepSeek` (or caps `reasoning.round_trip == WithTools`) |
| Typographic-quote / NBSP repair of tool-call JSON (`normalize_typographic_punctuation`, `repair_tool_call_arguments`) | `stream/chat_completions.rs:21-46`, applied at `:265`; wire test `tests/chat_completions_wire.rs:270-296` | none — every ChatCompletions stream | DeepSeek-family only; MODEL-ADAPTATION.md §2: "Keep as a DeepSeek-family quirk; applying it to all providers can hide malformed output" (status: [COMMUNITY/OBSERVED], undocumented by DeepSeek) |
| `thinking: {"type":"enabled|disabled"}` request field derived from effort (`None` → disabled) | `conversation/chat_completions.rs:347-355`; `ThinkingConfig` serde [VERIFIED: types.rs:810-833; chat_completions_tests.rs:528-538] | none | DeepSeek-family (non-DeepSeek OpenAI-compatible gateways may reject unknown field). Note: full per-family request lowering is Phase 12/ADAPT-03 — Phase 10 only needs the gate plumbing where REASON-04 names it (backfill, quote repair); flag `thinking` as the first consumer of caps `reasoning.support == Toggle` (see Q3) |
| Forced-tool-choice downgrade while thinking | chat: `:357-370`; messages: `conversation/messages.rs:326-335` | backend-local `thinking_enabled` | Becomes caps `tools.tool_choice.forced_with_reasoning` — Phase 12 consumes; keep behavior identical in Phase 10 |
| `reasoning_effort`→thinking on/off collapse | `conversation/chat_completions.rs:349-352` | DeepSeek semantics assumed | caps `reasoning.support` (Toggle vs Effort vs Adaptive) — schema in Phase 10, behavior change in Phase 12 |

No generic sanitizer runs on Messages/Responses turns today (verified: neither converter has a backfill; the only cross-cutting sanitizer is `sanitize_tool_arguments` for invalid-JSON arguments, conversation.rs:42-57, which is provider-agnostic protocol hygiene — keep).

### 7. Catalog / capability surface today (ADAPT-01 baseline)

- `xai-grok-models/default_models.json`: 3 embedded entries — `"deepseek-v4-pro"`, `"deepseek-flash"`, hidden `"deepseek-v4-flash"` — each with `model_family: "deepseek"`, `api_backend: "chat_completions"`, `context_window: 1000000`, `max_completion_tokens`, `supports_reasoning_effort`, `reasoning_effort(s)` menu (none/low/high/max), `auto_compact_threshold_percent`, `compaction_at_tokens`, `compactions_remaining`, `env_key` list, `system_prompt_label` [VERIFIED: crates/codegen/xai-grok-models/default_models.json, read in full]. `src/lib.rs` (105 lines) only resolves default/web_search/image_description/session_summary ids from `DEFAULT_MODELS_JSON = include_str!("../default_models.json")` [VERIFIED: crates/codegen/xai-grok-models/src/lib.rs:13] — the runtime catalog lives in the shell (`ModelsManager`, `agent/model_catalog/mod.rs:71`, effort routing `model_for_effort`/`apply_supported_effort` :352-377).
- `ModelInfo` (shell `agent/config.rs:3341`) is the flat capability-ish struct today: `model_family: Option<String>` (:3350, free-form string, doc: "Provider family that mints this model's conversation items … `None` means unknown"), `api_backend`, `context_window`/`context_windows`, `max_completion_tokens`, `max_request_bytes` (with `ApiBackend::default_max_request_bytes()` fallback [VERIFIED: types.rs:1172-1179]), `reasoning_effort`/`supports_reasoning_effort`/`reasoning_efforts`/`reasoning_effort_server_default`/`variants`, `stream_tool_calls`, `reasoning_summary`, `temperature`/`top_p`, `use_concise`, `agent_type`, `system_prompt_label`, `supports_backend_search`, `auto_compact_threshold_percent`, `laziness_detector`, etc. `ModelEntry` (:3597) wraps `ModelInfo` + credentials. Resolution: `resolve_model_list` (:2449) merges embedded defaults < config models; `sampling_config_for_model` (:4332) builds the sampler config; `Config::new_from_toml_cfg` (:1291, returns `Result<Self, String>`) is the fatal-config choke point Phase 9 extends.
- `ApiBackend` three variants + capability helpers (`supports_native_schema`, `forwards_prompt_cache_key`, `default_max_request_bytes`) [VERIFIED: types.rs:1148-1180].
- **Missing vs ADAPT-01:** no structured `family` enum (free-form string), no reasoning surface/round-trip/preserve fields, no tool caps (result placement, strict, forced-with-reasoning), no cache caps (mechanism/breakpoints/TTL/usage fields/invalidators), no sampling param policies, no max-output field/range/stop-count, no prompt caps, no request stream-usage/timeout, no contradiction validation. MODEL-ADAPTATION.md §8.2 provides the full Rust sketch; §8.4 maps every existing `ModelInfo` field to its capability destination; §8.5 gives the family-defaults matrix incl. `Generic`; §8.6 gives `resolve_family`/`resolve_wire`/`resolve_capabilities` pseudocode and contradiction checks ("`wire == Messages` with `reasoning.surface == MessageField` is invalid"); §8.7 the bounded error-driven adaptation table (Phase 12 consumer, but the schema must carry the fields).

### 8. Phase 9 registry assumptions (planned, NOT executed)

`crates/codegen/xai-grok-providers` does not exist yet (verified: absent from `crates/codegen/` and root `Cargo.toml`). Phase 10 plans must be written against the Phase 9 plan artifacts [CITED: .planning/phases/09-…/09-01..09-05-PLAN.md]:
- **Identity:** `ProviderId` (`[A-Za-z0-9._-]{1,64}`), qualified `provider/model` resolution, `ModelInfo.provider_id: Option<String>`, persisted sessions store resolved catalog key + provider id, resume restores that identity (D-09-04). Built-in provider id `deepseek`, kind `BuiltInDeepSeek`, synthesized from `EndpointsConfig::resolve_inference_base_url()` + embedded catalog + saved `"deepseek"` key (D-09-03).
- **Credentials:** per-provider `credentials.json` entries (`load_api_key_for`/`save_api_key_for`/`remove_api_key`); enriched `ResolvedCredentials { provider_id, credential_source, bound_origin, credential_required }`; precedence model inline > provider `env_key` > auth-provider token > saved key; credential-source labels `env:DEEPSEEK_API_KEY`, `saved:anthropic`, `inline`, `auth_provider:<name>`, `none` (09-02). **REASON-01's `credential_id?` should carry the `CredentialSourceId`-style label (identifier, never value).**
- **Sampler binding:** `SamplerConfig` gains `provider_id`, `bound_origin`, `credential_required`, `provider_is_builtin`, `allow_local_provider`; `SamplingClient::build_json_request` authorizes origin (09-03). `AuthScheme` moves to `xai-grok-sampling-types`.
- **Registry schema:** `ProviderDef` carries `api_backend`, `context_window(s)`, `max_request_bytes`, `anthropic_version`, `store`, headers; `ProviderModelDef` parses `model_family`, `api_backend`, `reasoning_effort(s)`, `supports_reasoning_effort`, `roles`, `pricing` (parsed but inert until Phase 11) (09-01 Task 2).
- **Capability keying:** key by `(provider_id, catalog_key)` — M1 pitfall: bare model ids are not unique across providers; catalog/ledger/credential lookups must use the qualified identity. The neutral `ReasoningItem.provider` field should store the **provider id string** (registry identity), and `model` the resolved catalog key, so REASON-05's "same provider+model+credential" comparison is exact.
- Note: Phase 9 plans cite pre-Phase-8 line numbers that have already drifted (e.g. `resolve_model_list` cited at 2454, actual 2449; `acp_model_meta` cited 4513, actual 4553) — Phase 10 plans must re-anchor against the post-Phase-9 tree.

### Contradictions found between docs and tree (trust the code)

1. MODEL-ADAPTATION.md §2 says "`ApiBackend` has exactly one variant" — stale; three variants since Phase 7 [VERIFIED: types.rs:1148-1156].
2. Phase 9 plan 09-01 read_first says default_models.json has "the two embedded entries" — there are **three** (third is hidden `deepseek-v4-flash`) [VERIFIED: default_models.json].
3. PITFALLS.md A1 cites `conversation/chat_completions.rs:217-250` and `conversation.rs:69-85` — line numbers drifted (actual: 243-262 and 76-99); symbols unchanged.
4. ROADMAP Phase 10 "Depends on: Phase 7, Phase 9" — Phase 8 is mid-execution (08-05 Task 3) and the tree already carries `open-build` naming (`OPEN_BUILD_API_KEY` first in catalog env_key order, `x-open-build-*` headers, `open-build/session_notification` ACP method) — Phase 10 plans should be written against post-rename names, same rule as the Phase 9 plans.
5. `REASON-06` is marked complete (Phase 7) in REQUIREMENTS.md:232 — consistent with the accumulator code seen in all three stream transforms.

## Integration Points

| Boundary | Communication | Phase 10 change |
|---|---|---|
| `xai-grok-sampling-types` ↔ everything | `ConversationItem::Reasoning(payload)` serde + constructors | New neutral `ReasoningItem`; `From/Into<rs::ReasoningItem>` bridge; keep `reasoning_item_text`/`synthesized_reasoning_item`/`inject_streaming_reasoning_fallback` working (re-pointed at neutral type); `ModelFamily` enum; `ModelCapabilities` schema + presets + validate |
| sampler stream transforms → chat-state | `ConversationResponse.items` | Stamp `provider`/`model`/`credential_id` at capture; capture `redacted_thinking` as a payload variant; DeepSeek usage fields |
| converters (sampling-types) | `ConversationRequest.items` → wire | Producer-aware replay: Chat folds only DeepSeek-family items; Messages rebuilds `thinking` + `redacted_thinking` from payload; Responses replays only OpenAI-family items; foreign items drop (policy already applied upstream, converters are defense-in-depth) |
| sampler client | Responses `include`/`store`; Messages `thinking` config | unchanged (already REASON-03-correct); family-gate the DeepSeek `thinking` field if Q3 resolves to Phase 10 |
| shell session actor | `SessionModelSwitch`, `handle_set_session_model`, resume (`load_session` → `model_switch::apply`) | REASON-05 policy engine: same identity → keep; different → drop reasoning items + visible note (reuse notification machinery); preservation-required → refuse with actionable error; persist pin/identity per Phase 9 |
| shell config | `ModelInfo`, `resolve_model_list`, `sampling_config_for_model`, `Config::new_from_toml_cfg` | Resolve `ModelCapabilities` (family presets → provider defaults → explicit `[model.*]` overrides), reject contradictions at load; thread family into `SamplerConfig`/`ConversationRequest` |
| storage (jsonl) | chat_history read/write | Read bridge for 4 legacy shapes; `upgrade_legacy_reasoning` extended; format version decision (Q2) |
| compaction / side calls | `strip_reasoning_blocks`, `compaction_strips_reasoning`, `should_strip_side_call_reasoning` | Replace backend-hardcoded predicates with caps lookups (`reasoning.round_trip`, cache invalidators) — behavior-identical |
| status-line / headless | `TokenUsage` buckets, pricing | ADAPT-07 fields only; per-model cost rows stay Phase 11 |
| pager (TUI) | reasoning rendering (`SamplingChannel::Reasoning/Narration`), model-switch note | Render `display_text` only, never `provider_payload`; show the REASON-05 drop note |
| docs/gates | `26-config-reference.md`, `config_docs`, `scripts/test-gate.sh` + `test-gate.expected`, `check-egress.sh --strict`, `key-leak-check.sh` | New capability keys documented; counts refreshed from a green run; no new egress |

## Recommended Approach per Success Criterion

### SC1 — Neutral `ReasoningItem`, legacy load, `rs::` bridge (REASON-01, BACKEND-09)

1. Define in `xai-grok-sampling-types` (new `conversation` submodule or top-level):
   ```rust
   pub struct ReasoningItem {
       pub display_text: Option<Arc<str>>,   // UI-only; never replayed as a signature
       pub provider: Option<Arc<str>>,       // Phase 9 provider id; None = legacy/unstamped
       pub model: Option<Arc<str>>,          // resolved catalog key that produced it
       pub provider_payload: serde_json::Value, // opaque; verbatim round-trip; never parsed by neutral code
       pub credential_id: Option<Arc<str>>,  // CredentialSourceId-style label from Phase 9; NEVER a value
   }
   ```
   Match REASON-01's field list exactly (requirement names these five). `provider_payload` shapes per MODEL-ADAPTATION.md §10.1: DeepSeek `{"reasoning_content": "..."}`; Anthropic `{"type":"thinking","thinking":"...","signature":"..."}` or `{"type":"redacted_thinking","data":"..."}`; OpenAI the full reasoning item `{"id","summary","encrypted_content",...}`.
2. Change `ConversationItem::Reasoning(ReasoningItem)`. Keep the serde tag `"reasoning"`. Deserialization must accept BOTH the new shape (has `provider_payload` or `provider`) and the legacy rs-shape (has `summary`/`encrypted_content`/`content`/`id` at top level) — implement via a private `#[serde(untagged)]` legacy shim enum or a custom `Deserialize` that routes on field presence, converting legacy rows through the producer heuristic (§Current-State 3). Serialization always writes the new shape. This keeps `CHAT_FORMAT_VERSION = 1` viable (readers tolerate both; see Q2 for the bump alternative).
3. Bridges (REASON-01 "bridges to/from `rs::ReasoningItem` keep existing paths working"): `From<rs::ReasoningItem> for ReasoningItem` (provider=OpenAI/Responses context supplied by caller — the bare `From` cannot know the provider, so prefer explicit constructors `ReasoningItem::from_responses_item(item, provider_id, model)`, `::from_anthropic_thinking(text, signature, ...)`, `::from_anthropic_redacted(data, ...)`, `::from_chat_reasoning(text, ...)` plus `fn to_rs_reasoning_item(&self) -> Option<rs::ReasoningItem>` for the Responses replay path). Re-point `reasoning_item_text`, `synthesized_reasoning_item`, `inject_streaming_reasoning_fallback`, `upgrade_legacy_reasoning`/`build_synthetic_reasoning`, `ConversationResponse::reasoning_items()`, `empty_reason()`, and chat-state `estimate_item_tokens` at the neutral type. Keep `ReasoningContent` (conversation.rs:405) as a read-only legacy shim — it is referenced only by `upgrade_legacy_reasoning` Path B and tests.
4. BACKEND-09 verification: add a compile-fail-style gate (simplest: a `#[test]` that greps `xai-chat-state/src/**` non-test files for `rs::`, `ChatCompletion`, `sampling_types::messages`, `types::responses` imports — or an `cargo publicdep`-style lint script under `scripts/`); migrate chat-state test constructors (`actor/tests.rs:4774+`, `compaction_utils_tests.rs:2758+`) to neutral constructors so tests stop importing `rs::` for reasoning. `BackendToolKind` still embeds `rs::WebSearchToolCall` etc. — decide whether BACKEND-09 covers it (see Q5; recommendation: out of scope, it's Responses-only by design and already backend-tagged at the `OpaqueOutputItem` sibling level).

### SC2 — Per-provider replay correctness (REASON-02, REASON-03, REASON-04)

1. **Stamp at capture** (the only place backend+model are known): `stream/chat_completions.rs` (provider = built-in deepseek or config provider id, payload `{"reasoning_content": text}`), `stream/messages.rs` (payload thinking/redacted), `stream/responses.rs` (payload = full wire item). The transforms receive `model_metadata`/request context — thread provider id + model from `SamplerConfig` (Phase 9 fields) or `ResponseModelMetadata`.
2. **Anthropic capture fix (REASON-02):** stop dropping `ContentBlock::RedactedThinking` — accumulate a `BlockState` variant, and at `content_block_stop` emit a `ReasoningItem` with payload `{"type":"redacted_thinking","data":...}` (no display text). Preserve block order: each thinking/redacted block becomes its own sibling item in emission order (the per-block item design at stream/messages.rs:111-115 already does this).
3. **Anthropic replay fix (REASON-02):** Messages converter rebuilds `ContentBlock::Thinking { thinking, signature }` **and** `ContentBlock::RedactedThinking { data }` from payloads of Anthropic-family items only, byte-identical, in original order, into `pending_assistant` alongside `tool_use` (current placement logic already correct). Remove the id/content heuristic — the `provider` tag replaces it. Keep the `thinking_enabled` gate (API rejects thinking blocks without a top-level thinking config) and the side-call strip predicate, both re-expressed via caps. Never construct a signature: `build_synthetic_reasoning`-style synthesis is for legacy text only and must set provider=DeepSeek-family (unsigned) so Messages replay skips it.
4. **OpenAI (REASON-03):** Responses converter replays only OpenAI-family items (full item minus `status`); stateless `include: reasoning.encrypted_content` + `store:false` already enforced at client.rs:1459-1481 — add a regression test asserting a reasoning item is never sent as id-only (input item must carry `encrypted_content` when the stored item had one). `OpaqueOutputItem` retention already satisfies "unknown output items are preserved".
5. **DeepSeek gating (REASON-04):** thread a `family: ModelFamily` (neutral enum — BACKEND-09-safe) onto `ConversationRequest` (new field, default `Generic`) or into the converter signature. `ensure_reasoning_content_for_tool_calls` runs only when family == DeepSeek (both call sites: conversation_to_chat_messages final pass and the tools-mode pass). Quote repair: `repair_tool_call_arguments` is in the sampler stream layer — gate on the client's resolved family (SamplerConfig field), default off for Generic per MODEL-ADAPTATION.md §2 ("applying it to all providers can hide malformed output"). Generic ChatCompletions providers get raw arguments (still sanitized by `sanitize_tool_arguments` invalid-JSON→`{}` replacement, which stays generic — it prevents provider 400s on *our* replay, verify planner agrees; see Q6).

### SC3 — Switch/resume policy (REASON-05)

Policy function (pure, unit-testable), keyed on Phase 9 identity:
```
can_replay(item, target) ->
  Replay (byte-exact)        if item.{provider,model,credential_id} == target.{...}
  DropWithNote               if provider or model differs AND target caps don't require preservation
  Refuse(actionable error)   if target caps require preserved prior reasoning AND history contains
                             foreign reasoning that cannot be replayed (e.g. mid-tool-loop Anthropic switch)
```
- **Enforcement point 1 — model switch:** `agent/handlers/model_switch.rs` / `acp_session_impl/model_switch.rs::handle_set_session_model`. Replace/augment the `is_family_switch` compaction heuristic: run the policy over the live conversation; on `DropWithNote`, strip foreign `Reasoning` items (keep assistant text — they are separate items already), persist the stripped history, and emit a visible note (reuse `SessionUpdate` notification machinery; banner pattern precedent: `MODEL_FAMILY_SWITCH_COMPACT_BANNER`). Keep the existing family-switch compaction as-is (it's a cache/context concern, orthogonal) — or fold it, planner's call; REASON-05 does not require removing it.
- **Enforcement point 2 — resume:** `load_session` applies `current_model_id` through the same `apply`; run the policy against the loaded history before the first request. Legacy unstamped items (`provider: None`): treat as the session's persisted model's provider when inferable, else apply the conservative rule (drop with note on any provider/model change; replay when unchanged).
- **Enforcement point 3 — converters (defense in depth):** foreign-family items drop at every converter (Messages heuristic replaced by tag check; Responses gains the check; Chat folds only same-family). A dropped item must never produce a placeholder that *looks* like real reasoning on a non-DeepSeek wire.
- **Refusal case:** Anthropic requires thinking blocks preserved *within an in-flight tool-use turn* [CITED: MODEL-ADAPTATION.md §14 [AN-THINK] verified]. If a switch is requested mid-tool-loop and the pending assistant turn carries Anthropic reasoning the new target can't replay, refuse with an actionable error (finish/cancel the turn first — precedent: `AGENT_SWITCH_TURN_BUSY_REFUSAL`, acp_session_impl/model_switch.rs:5-7). Between turns, drop-with-note is safe.
- **Never fabricate:** assert in tests that no code path constructs a non-empty `signature`/`encrypted_content` that didn't come from a stored payload (grep-level: only stream transforms and the legacy bridge write payloads).

### SC4 — Golden trajectories + chat-state purity (REASON-07, BACKEND-09)

- Golden-trajectory test: one neutral transcript (system, user, assistant+tool_calls, tool_result, reasoning per family) → each converter → assert (a) request JSON byte-matches per-backend golden files (fixtures dir precedent: `xai-grok-sampler/tests/fixtures/`), (b) each backend's canned SSE response (reuse `thinking_signature.sse`, `reasoning_encrypted.sse`, chat fixture) maps to an equivalent neutral `ConversationResponse` (same assistant text, same tool calls, same stop, same usage invariants, reasoning items present with correct provider tags), (c) second-turn replay: feeding the responses back through the converters reproduces exactly what each provider requires (signature bytes identical, `encrypted_content` length unchanged — REASON-07's explicit assertion). Converters are pure → most of this can live in `xai-grok-sampling-types` unit tests; the end-to-end variant (through `SamplingClient` + wiremock) belongs in `xai-grok-sampler/tests/` next to `messages_wire.rs`/`responses_wire.rs`.
- `xai-chat-state` purity: SC1 item 4 gate + keep production imports neutral (already true).

### SC5 — Capability schema + usage invariant (ADAPT-01, ADAPT-07)

- Adopt MODEL-ADAPTATION.md §8.2 sketch (`ModelFamily`, `WireProtocol`, `ModelCapabilities { family, wire, context_window, max_output_tokens, default_output_tokens, reasoning: ReasoningCaps, tools: ToolCaps, caching: CacheCaps, sampling: SamplingCaps, prompt: PromptCaps, request: RequestCaps }`) — ADAPT-01's field list matches it nearly 1:1. Home crate: see Q1 (recommendation: `xai-grok-sampling-types`).
- Family presets (§8.5 table) fill a complete struct; `Generic` defaults are the conservative column (wire ChatCompletions, reasoning surface None, round-trip None, cache AutomaticPrefix/0 breakpoints, sampling Supported, system role SystemMessage). Resolution order (§8.6): `family_defaults(family)` → provider defaults → explicit `[model.<id>].capabilities` overrides → `validate()`.
- Family resolution: explicit `model_family` (make the existing free-form string authoritative, parse into the enum; unknown string → fatal or Generic+warning — planner decision, recommend fatal for provider-scoped models per Phase 9's fail-closed posture, warning+Generic for legacy bare entries) → provider registry family → model-id prefix inference (`^deepseek-`, `^claude-`, `^(gpt-|o[0-9]|chatgpt-)`, `^gemini-`) as last resort only.
- Load-time contradiction rejection (§8.6): `wire == Messages && reasoning.surface == MessageField` invalid; `max_output_range` vs `max_output_tokens` consistency; `reasoning.default_effort ∈ effort_levels`; `cache.max_breakpoints == 0 && mechanism == ExplicitBreakpoints` → warn "caching off". Wire into `Config::new_from_toml_cfg` (already `Result`) and the Phase 9 `parse_registry` error channel (`ProviderError::Invalid` precedent).
- Map existing `ModelInfo` fields per §8.4 (keep `auto_compact_threshold_percent` etc. as session policy, NOT capabilities).
- Behavior changes from caps in Phase 10 are limited to what REASON-04/05 and ADAPT-07 need (family gates, strip predicates, switch policy). Sampling-param dropping, request lowering, prompt family blocks = Phase 12 (ADAPT-03/04/05) — schema fields exist but stay inert, like Phase 9's `roles`/`pricing`.
- Usage adapters (ADAPT-07): add named constructors (`TokenUsage::from_messages_usage` — refactor of stream/messages.rs:521-533; `from_responses_usage` — stream/responses.rs:774-782; `from_chat_usage`/DeepSeek variant mapping `prompt_cache_hit_tokens`→`cached_prompt_tokens` when `prompt_tokens_details.cached_tokens` absent — requires adding the DeepSeek fields to `Usage` with `#[serde(default, alias…)]`). Invariant tests per backend with known numbers (A5): Anthropic `prompt == input + read + creation`; DeepSeek `prompt` full, cached subset exposed; Responses `total_tokens` provider-reported. `raw_stop_reason` already retained (conversation.rs:908-911).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Reasoning payload round-trip | A typed per-provider payload enum in the neutral crate | Opaque `serde_json::Value` + provider tag (the `OpaqueOutputItem` pattern already in tree) | Unknown/future provider fields must survive; typed enum re-leaks wire types (BACKEND-09) |
| Producer identity at replay | Field-shape heuristics (today's Messages converter) | Stamp `provider`/`model` at capture; heuristic only in the legacy read bridge | Heuristics are the A1 bug class; they misfire on gateway-produced items |
| Capability defaults | Per-call-site `match model_id` / string prefix checks scattered in shell | Family preset structs merged once at config load (§8.6) | "Limits and prices are data … not match statements" (MODEL-ADAPTATION.md §8.1 rule 3) |
| Signature/encrypted handling | Any normalization, truncation, re-encoding | Verbatim string storage inside payload; byte-equality tests | "A fabricated or truncated block returns a 400" (PITFALLS A1) |
| Usage math at call sites | Subtracting cached from prompt anywhere | `cache_miss_prompt_tokens()` + adapter constructors | Double-subtraction is a documented moderate pitfall (§13.2) |
| Session-format migration | A one-shot rewrite of `chat_history.jsonl` on disk | Read-time bridge (the `upgrade_legacy_reasoning` pattern) | Phase 9 deferred-ideas explicitly forbid rewriting persisted sessions; read bridges are the established pattern (v0→v1 already works this way) |
| SSE/wiremock test harness | New fixture infrastructure | Existing `tests/fixtures/{messages,responses}/*.sse` + `tests/support/mod.rs` wiremock harness | Phase 7 built it; `thinking_signature.sse` and `reasoning_encrypted.sse` already exist |

## Runtime State Inventory (migration-affecting state outside the code)

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| Stored data | `~/.deepseek-build`→(post-Phase 8) `~/.open-build` session dirs: `chat_history.jsonl` rows with legacy reasoning shapes — v0 `reasoning_content` strings, v1 singular `reasoning: ReasoningContent {text,encrypted,id}`, v1 `raw_output` arrays, current v1 `"type":"reasoning"` rs-shape rows (4 generations) | **Read bridge only, no data migration** — extend `upgrade_legacy_reasoning` + new-shape deserializer; old rows replay under legacy semantics (unstamped → conservative policy). Verified pattern: loader already dispatches on `chat_format_version` (storage/jsonl/mod.rs:1021-1033) |
| Stored data | `updates.jsonl` (durable ACP event log; `chat_history.jsonl` is a derived cache rebuilt from it — storage/mod.rs:254-270) | Reasoning-bearing ACP updates replay to the TUI only; ensure the rebuild path re-derives identical items (rebuild test exists as a pattern) |
| Stored data | Session summary `current_model_id` (session/persistence.rs:1159) + Phase 9's provider id addition | Resume policy consumes it; no schema change beyond Phase 9's |
| Live service config | None — no external services hold reasoning/capability state | None |
| OS-registered state | None | None |
| Secrets/env vars | `credential_id` labels reference credential *sources* (`env:NAME`, `saved:<provider>`) — the new `ReasoningItem.credential_id` persists into chat_history | Must be the label/id only; `key-leak-check.sh` per-provider canaries (Phase 9 09-05) already scan session artifacts — extend fixtures to cover a reasoning row |
| Build artifacts | `scripts/test-gate.expected` count assertions; `target/` shared dir | Refresh expected from a green full run at phase gate (never hand-edit); flock/disk-guard discipline |
| Encrypted templates | `prompt_encrypted.rs` XOR blob | **Untouched** unless templates change (they should not in Phase 10); if any template edit sneaks in, `encrypt_templates.py` + staleness test mandatory |

## Common Pitfalls (mapped to ROADMAP Phase 10 pitfall IDs)

### A1 — Reasoning-as-string [CITED: .planning/research/PITFALLS.md:28-56]
**What goes wrong:** a generic "normalize reasoning for replay" pass, or the single-item converter (which drops `Reasoning`), deletes/fabricates the exact bytes a provider requires; tool loop dies on turn 2 with 400 "thinking block cannot be modified" / "invalid signature" / 404 `rs_*` not found.
**How it shows up here today:** Chat converter folds *any* producer's text into `reasoning_content`; Messages converter guesses producer by field shape; Responses converter doesn't check at all.
**Avoid:** producer stamp at capture; per-backend whole-sequence converters; explicit switch policy; golden second-turn byte-match tests. **Warning signs:** the listed 400/404 texts; placeholder string appearing inside a thinking block; encrypted length changing between capture and replay.

### A5 — Usage normalization [CITED: PITFALLS.md:122-146]
**What goes wrong:** Anthropic `input_tokens` is only the post-breakpoint tail; copying it into `prompt_tokens` undercounts a 200k conversation as ~50 tokens → no compaction trigger, 100-1000× low cost.
**Status:** Messages adapter already sums the three fields (Phase 7). Remaining: DeepSeek chat path drops `prompt_cache_hit_tokens`/`prompt_cache_miss_tokens` (not in `Usage`); Responses `total_tokens` rewrite lives in the SSE decoder — cover both with invariant tests. **Warning signs:** cache hit rate flips to 0% after a backend switch; TUI vs headless disagree.

### M1 — Model-id ambiguity [CITED: PITFALLS.md:699-705]
**What goes wrong:** bare ids collide across providers (`gpt-4o` on a gateway vs OpenAI); ledger/credential/picker rows merge.
**Avoid:** capability table and `ReasoningItem` key on `(provider_id, catalog_key)` from Phase 9, never bare model strings; `ReasoningItem.model` stores the resolved catalog key. Test: two providers exposing the same model id (PITFALLS suggests this exact test; Phase 9 09-02 has a qualified/ambiguous resolution suite to extend).

### Model-adaptation critical list [CITED: MODEL-ADAPTATION.md §13.1]
- **Tool result placement:** adapter-owned (Chat one `tool` message per call; Messages user-message blocks first; Responses `function_call_output` items) — already correct per converter since Phase 7; caps field `tools.result_placement` records it; golden tests lock it.
- **Sampling-parameter policies:** Anthropic rejects non-default temperature/top_p/top_k (400; API version 2026-10-21 rejects any value) — schema field `sampling.temperature: RejectedAlways` etc.; **dropping behavior is Phase 12**, Phase 10 only lands the field + one-warning-per-model logging contract.
- **Forced tool choice:** `tools.tool_choice.forced_with_reasoning` — both converters already downgrade while thinking; keep behavior, record capability.
- **Cache invalidation:** `caching.invalidators` (tools/system/messages/thinking_config/effort/images/tool_choice) — consumed by Phase 12 cache layout; Phase 10 records; the in-tree invariant "once placed, never replaced" for project instructions (conversation.rs:132-134) and the stable-prefix test (chat_completions_tests.rs:481-526) already encode the discipline.
- **Pricing fallback:** `for_model` → DeepSeek default is wrong for other providers; Phase 10 adds `read_multiplier`/`write_multiplier` to CacheCaps; the "unpriced" switch is Phase 11/D14 (boundary — Q4).

### Phase-10-specific migration pitfalls (this research)
- **Serde shape collision:** the new `ReasoningItem` and legacy rs-shape both live under tag `"reasoning"`; an untagged shim that tries the wrong variant first can silently null fields. Route on a discriminator field (`provider_payload` presence) and test all 4 legacy generations + new shape round-trip.
- **Byte-stability of the cache prefix:** rewriting reasoning items in place (e.g., adding `provider` on load, re-persisting) changes `chat_history.jsonl` bytes but must NOT change the *request* bytes for a same-model session — the request converter output is what the provider cache keys on. Assert second-turn request JSON is unchanged pre/post migration for a DeepSeek-only session (zero-behavior-change gate, mirroring Phase 7's approach).
- **Narration detection:** `signature_marks_narration` base64-scans the signature (stream/messages.rs:630-644). Once signatures live inside opaque payloads, keep this read-only scan at the sampler layer (it may parse the payload — sampler is provider-aware); never move payload parsing into neutral code.
- **`reasoning_effort` echo:** `AssistantItem.reasoning_effort` survives mid-session effort switches (conversation.rs:293-297); the neutral item must not duplicate/conflict with it.
- **Token estimation drift:** `estimate_item_tokens` special-cases reasoning (max of text vs base64-scaled encrypted). New payload nesting changes the estimate inputs — keep the estimator behavior stable enough that auto-compact thresholds don't shift for existing sessions (test with the same fixtures as state.rs:287-301).

## Code Examples

### Neutral item + capture stamp (sketch, per MODEL-ADAPTATION.md §10.1 adapted to in-repo names)

```rust
// xai-grok-sampling-types — neutral, no wire imports
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_text: Option<Arc<str>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<Arc<str>>,          // Phase 9 ProviderId string
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<Arc<str>>,             // resolved catalog key
    pub provider_payload: serde_json::Value, // opaque, verbatim
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential_id: Option<Arc<str>>,     // label only — never a value
}
```

Anthropic capture (replaces the drop at `stream/messages.rs:259-262` and the build at `:384-390`):

```rust
// thinking block stop:
ReasoningItem {
    display_text: Some(Arc::from(state.thinking_acc.clone())),
    provider: Some(provider_id.clone()), model: Some(model.clone()),
    provider_payload: serde_json::json!({
        "type": "thinking",
        "thinking": state.thinking_acc,     // verbatim strings —
        "signature": state.signature,       // never re-encoded
    }),
    credential_id: credential_label.clone(),
}
// redacted_thinking block stop (NEW):
//   payload: {"type":"redacted_thinking","data": <verbatim>} , display_text: None
```

Messages replay (replaces the heuristic at `conversation/messages.rs:272-292`):

```rust
ConversationItem::Reasoning(r) => {
    if !thinking_enabled || r.provider.as_deref() != Some(target_provider) { continue; } // policy applied upstream too
    match payload_shape(&r.provider_payload) {
        Thinking { thinking, signature } => pending_assistant.push(
            ContentBlock::Thinking { thinking, signature }),          // byte-identical
        Redacted { data } => pending_assistant.push(
            ContentBlock::RedactedThinking { data }),                 // NEW: replay, order preserved
        _ => {} // foreign/unsigned items never become thinking blocks
    }
}
```

DeepSeek family gate (REASON-04), inside `From<ConversationRequest> for ChatCompletionRequest`:

```rust
if req.family == ModelFamily::DeepSeek {           // new neutral field on ConversationRequest
    ensure_reasoning_content_for_tool_calls(&mut messages, !tools_is_empty);
}
```

### Capability resolution (per MODEL-ADAPTATION.md §8.6)

```rust
fn resolve_capabilities(entry: &ModelInfo, provider: Option<&ProviderDef>) -> ModelCapabilities {
    let family = resolve_family(entry, provider);          // explicit > provider > id-prefix > Generic
    let mut caps = family_defaults(family);                // §8.5 table, complete struct
    if let Some(p) = provider { caps.merge_provider(p); }
    caps.merge(entry.capabilities.as_ref());               // explicit overrides win
    caps.validate()?;                                      // contradictions fatal at load (§8.6)
    Ok(caps)
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `ConversationItem::Reasoning(rs::ReasoningItem)` (OpenAI-shaped) | Neutral `ReasoningItem` + opaque payload + producer stamp | Phase 10 (this phase) | Removes the last wire type from the neutral contract; makes cross-provider policy decidable |
| Backend-keyed reasoning predicates (`compaction_strips_reasoning`, `should_strip_side_call_reasoning`) | Capability-keyed (`reasoning.round_trip`, cache invalidators) | Phase 10 | New families need data, not code |
| Free-form `model_family: Option<String>` | `ModelFamily` enum, authoritative, with `Generic` | Phase 10 | Switch policy + family gates become exhaustive matches |
| Family-switch → lossy compaction only | Explicit drop-with-note / refuse policy (compaction remains for cache/context) | Phase 10 | REASON-05 visibility; no silent cross-provider replay |
| Single-backend `ApiBackend` | three variants + per-backend converters/fixtures | Phase 7 (done) | Phase 10 builds entirely on this seam |
| `deepseek-build` naming | `open-build` / `OPEN_BUILD_*` | Phase 8 (in progress, tree already renamed) | Phase 10 written against post-rename names |

**Deprecated/outdated in this phase:** `ReasoningContent` becomes read-only legacy; the Messages converter's producer heuristic and `From<MessagesResponse> for ConversationItem`'s thinking-drop comment get superseded; `synthesized_reasoning_item`/`reasoning_item_text` keep names but re-point to the neutral type (callers: pager rendering, compaction bridge, fallback injection).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `[ASSUMED]` Phase 9 executes substantially as planned (09-01..05 artifacts: `xai-grok-providers`, `ModelInfo.provider_id`, `ResolvedCredentials.credential_source`, `SamplerConfig` binding fields, qualified identity) | §Current-State 8, §Approach SC3 | If Phase 9 changes shape, `ReasoningItem.provider/credential_id` sourcing and the switch-policy key change; the neutral item degrades gracefully (fields Optional) but REASON-05's "same provider+credential" comparison weakens |
| A2 | `[ASSUMED]` (training knowledge, not re-verified live this session) DeepSeek API reports `prompt_cache_hit_tokens`/`prompt_cache_miss_tokens` in usage; OpenAI `input_tokens_details.cached_tokens` semantics | §Current-State 5, ADAPT-07 | Wrong field names → cached subset stays 0 on DeepSeek; mitigation: accept both spellings, fixture-test with recorded wire samples; MODEL-ADAPTATION.md marks these [Verified] from api-docs.deepseek.com 2026-12-11, so risk is low but the doc is 4 days + provider-drift exposed |
| A3 | `[ASSUMED]` async-openai fork's `rs::ReasoningItem` field set (`id`, `summary`, `content`, `encrypted_content`, `status`) is exactly as inferred from construction sites — the fork checkout was not on disk to read | §Current-State 1 | If the fork adds fields, the bridge must be field-complete; mitigation: `From` bridge + serde round-trip test catches drift at build time |
| A4 | `[ASSUMED]` Anthropic requires thinking-block preservation only within an in-flight tool-use turn (so between-turn switches can drop-with-note rather than refuse) | §Approach SC3 | Over-refusal (annoying) or under-refusal (400 mid-loop); cited [AN-THINK] in MODEL-ADAPTATION.md (verified 2026-12-11); planner may add a discuss-phase confirmation |
| A5 | `[ASSUMED]` `CHAT_FORMAT_VERSION` can stay at 1 with a dual-shape deserializer (Q2 alternative: bump to 2) | §Approach SC1 | If dual-shape routing proves fragile, a version bump + ensure_chat_history rebuild path (storage/mod.rs:217-218, 254-270) is the fallback; both are viable |
| A6 | `[ASSUMED]` Phase 8 completes before Phase 10 starts (per ROADMAP order 7→8→9→10) so `open-build` naming is final | throughout | Name churn in new code only — cosmetic |

## Open Questions (for the planner / discuss-phase)

1. **Q1 — Capability schema home crate:** `xai-grok-sampling-types` (recommended: converters and sampler need it; chat-state-safe neutral enums; no new dep edges; sampling-types is explicitly the "no I/O shared vocabulary" crate) vs `xai-grok-providers` (Phase 9 D-09-01 made it the registry-schema owner; but then sampling-types converters can't see caps without a dep inversion, since providers depends on sampling-types, not vice versa). A middle path: schema types in sampling-types, TOML parsing/registry merge in providers, resolution in shell config. **Recommend the middle path; confirm in discuss.**
2. **Q2 — Session format version:** dual-shape deserializer under `CHAT_FORMAT_VERSION = 1` (recommended: zero migration, mirrors how v0/v1 already coexist) vs bump to 2 with `ensure_chat_history` rebuild (cleaner reads, but rebuild-from-updates.jsonl must reproduce new-shape items and old clients lose forward-read). REASON-01 only demands old sessions load.
3. **Q3 — Scope of family gating in the chat converter:** REASON-04 names backfill + quote repair. Does the DeepSeek `thinking` request field (chat_completions.rs:347-355) also get gated in Phase 10 (it's a request-lowering concern that Phase 12/ADAPT-03 owns)? Recommendation: gate it in Phase 10 only if trivially safe (Generic → omit field; DeepSeek → current behavior), because sending `thinking` to a non-DeepSeek gateway is exactly the "sampling-parameter 400s" pitfall class; otherwise leave for 12 and record.
4. **Q4 — Pricing boundary:** confirm Phase 10 does NOT change `PricingTable::for_model` fallback (Phase 11/D14 "unpriced"), and only adds `read_multiplier`/`write_multiplier` data fields. ROADMAP lists "pricing fallback" under Phase 10 pitfalls-to-embed but C4/D14 place the behavior in Phase 11.
5. **Q5 — BACKEND-09 breadth:** does "imports no provider wire type" extend to `BackendToolKind(rs::WebSearchToolCall …)` inside `ConversationItem`? Production chat-state code doesn't import `rs::` (only tests constructing those variants do). Recommendation: enforce for reasoning (REASON-01 bridge) and add the import-gate test for production files; leave `BackendToolKind` (Responses-only by design, Phase 7 decision) — but the requirement text says "types::responses" which `rs` *is*, so a strict reading would also neutralize `BackendToolKind` (wrap as backend-tagged opaque JSON like `OpaqueOutputItem`). **This is a real scope fork — resolve in discuss-phase.**
6. **Q6 — `sanitize_tool_arguments`** (invalid-JSON → `{}`, conversation.rs:42-57): generic protocol hygiene or DeepSeek-family behavior? Recommendation: keep generic (it protects *our* replay from provider 400s on every backend), but REASON-04's "no generic sanitizer runs on Messages/Responses turns" refers to reasoning sanitizers — confirm the requirement's intent doesn't cover argument sanitization.
7. **Q7 — Mid-tool-loop switch semantics:** refuse (recommended, precedent `AGENT_SWITCH_TURN_BUSY_REFUSAL`) vs queue-until-turn-end. REASON-05 says "refuses only when the provider requires preservation" — the mid-loop Anthropic case is exactly that.
8. **Q8 — Legacy unstamped items on resume with an unchanged model:** replay as-is (recommended: same identity ⇒ byte-exact requirement dominates) — but an unstamped item's payload could be an Anthropic signature persisted by a *previous* model in the same session's history (mid-session switch before Phase 10). Conservative option: apply the drop-with-note policy to unstamped items whose shape-heuristic says foreign-to-target. Planner decision; test both.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| rustup/Rust toolchain | everything | ✓ | 1.94.0 pinned (`rust-toolchain.toml`) | — |
| Shared build lock | heavy builds | ✓ | `/tmp/team-build.lock` via `flock -w 900` | report NOT RUN on timeout |
| wiremock + fixtures | golden-trajectory tests | ✓ | existing dev-dep; `tests/fixtures/{messages,responses}/*.sse` | raw-SSE decoder unit tests |
| Live provider APIs | none (default gate is wiremock-only) | n/a | — | opt-in live smoke is Phase 14/GATE-04 |
| `scripts/test-gate.sh` + expected | phase gate | ✓ | counts asserted; refresh from green run only | — |
| Full-workspace test gate | **currently RUNNING in the tree** | ⚠ | — | This research was read-only; planning may proceed, execution must wait for the gate + Phase 8/9 completion |

**Missing dependencies with no fallback:** none.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | `cargo test` (Rust 1.94.0), wiremock for HTTP, raw-SSE fixture files |
| Config file | workspace `Cargo.toml`; `.cargo/config.toml` (`incremental = false` — do not touch) |
| Quick run command | `flock -w 900 /tmp/team-build.lock cargo test -p xai-grok-sampling-types --lib` |
| Full suite command | `flock -w 900 /tmp/team-build.lock cargo test --workspace --no-fail-fast` (+ `scripts/test-gate.sh`) |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| REASON-01 | Neutral item round-trips provider bytes verbatim; legacy shapes load; bridge works | unit | `cargo test -p xai-grok-sampling-types --lib conversation` | ❌ Wave 0 (extend conversation.rs test module + jsonl loader tests in shell) |
| REASON-02 | Signed thinking + redacted replay byte-identical, in order, alongside tool_use | unit + wiremock | `cargo test -p xai-grok-sampler --test messages_wire` | ⚠ partial (`messages_thinking_signature_round_trips` exists; redacted capture/replay tests ❌) |
| REASON-03 | Responses stateless replay with encrypted_content, never by id; unknown items preserved | unit + wiremock | `cargo test -p xai-grok-sampler --test responses_wire` | ⚠ partial (encrypted fixture + opaque-item tests exist; id-only negative ❌) |
| REASON-04 | Backfill + quote repair run only on DeepSeek family | unit | `cargo test -p xai-grok-sampling-types --lib` + `cargo test -p xai-grok-sampler --test chat_completions_wire` | ⚠ existing tests assert current ungated behavior — must be rewritten as family-gated |
| REASON-05 | Switch/resume policy: replay/drop-with-note/refuse; no fabrication | unit + session integration | `cargo test -p xai-grok-shell --lib model_switch` (+ acp_session_tests) | ❌ Wave 0 |
| REASON-07 | Golden trajectories through 3 backends; second-turn byte-match; signature lengths unchanged | integration | `cargo test -p xai-grok-sampler` (new `golden_trajectory.rs`) | ❌ Wave 0 |
| BACKEND-09 | chat-state imports no wire type | gate/lint test | `cargo test -p xai-chat-state` + new import-scan test | ❌ Wave 0 |
| ADAPT-01 | Caps resolve with Generic defaults; contradictions fatal at load | unit | `cargo test -p xai-grok-sampling-types --lib capabilities` + `cargo test -p xai-grok-shell --lib model_providers` | ❌ Wave 0 |
| ADAPT-07 | prompt_tokens full-prompt invariant per family; cached subset; raw stop | unit with known numbers | `cargo test -p xai-grok-sampler` (stream modules) | ⚠ Messages/Responses covered by Phase 7 tests; DeepSeek cache-hit mapping ❌ |

### Sampling Rate
- **Per task commit:** the touched crate's `-p` test + `cargo check -p xai-grok-pager-bin` (composition root) + `cargo fmt --all --check`.
- **Per wave merge:** `cargo test -p xai-grok-sampling-types -p xai-grok-sampler -p xai-chat-state` and the shell lib subset.
- **Phase gate:** full workspace suite green (one run, flock'd, disk-guarded), `scripts/test-gate.sh` with `test-gate.expected` refreshed from that green run, `scripts/check-egress.sh --strict` exit 0, `scripts/key-leak-check.sh` green, `Cargo.lock` diff empty.

### Wave 0 Gaps
- [ ] Legacy-shape deserialization fixtures: one jsonl corpus with all 4 reasoning generations (extend `storage/jsonl/tests.rs` / `durable_tests.rs` patterns)
- [ ] Golden neutral transcript fixture shared by the three converter tests
- [ ] `redacted_thinking` SSE fixture (extend `thinking_signature.sse` or new file)
- [ ] Import-purity gate test for `xai-chat-state`
- [ ] DeepSeek usage fixture with `prompt_cache_hit_tokens`/`prompt_cache_miss_tokens`

## Security Domain

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | yes (indirect) | `credential_id` stores the Phase 9 `CredentialSourceId` **label** only; credential resolution stays in Phase 9's choke points |
| V3 Session Management | yes | Persisted reasoning payloads are session state; resume policy must not replay across providers (REASON-05) |
| V4 Access Control | yes | Key-to-host binding (Phase 9) unchanged; Phase 10 adds no new transmission paths |
| V5 Input Validation | yes | `provider_payload` is untrusted provider-origin data: never parsed by neutral code, never rendered (display via `display_text` only), never executed; serde round-trip must not reinterpret |
| V6 Cryptography | yes (negative) | Signatures/encrypted_content are opaque provider artifacts: **never fabricate, re-sign, truncate, re-encode, or normalize** (REASON-02/05); no crypto added |
| V7 Error/Logging | yes | Provider error text containing reasoning/signature fragments must be redacted before logging [CITED: MODEL-ADAPTATION.md §13.3]; existing redacting `Debug` patterns (SamplerConfig) are the precedent |

### Known Threat Patterns for this stack
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Credential value leaking into persisted `ReasoningItem.credential_id` or payload | Information disclosure | Store label only; extend `key-leak-check.sh` fixtures with a reasoning row (Phase 9 09-05 canaries) |
| Signature/encrypted bytes in logs or panic text | Information disclosure | `tracing` fields carry lengths/hashes, never payloads; `truncate_bytes` precedent for previews excludes reasoning payloads entirely |
| Cross-provider payload replay (Anthropic signature sent to OpenAI as encrypted_content) | Tampering / spoofing to a second provider | Producer-tagged replay policy at converters + upstream switch policy; golden tests assert foreign items drop |
| Fabricated reasoning placeholder accepted as signed content | Tampering | `REASONING_PLACEHOLDER` exists only on the DeepSeek chat wire; Messages/Responses paths can never synthesize a payload (test: no constructor writes non-empty signature except capture/legacy-bridge) |
| Malformed opaque JSON in payload crashing replay | DoS | Payloads are `serde_json::Value` (already parsed at capture); replay re-serializes without validation; corrupt-line quarantine path already exists in the loader (`.jsonl.corrupt`) |
| Egress widening | — | Zero new hosts; `check-egress.sh --strict` gate stays |

## Suggested Plan / Wave Breakdown (sequential, Phase 7/9 style)

Dependency spine: type+bridge → capture/replay per backend → family gates → capability schema+usage → policy+proof. Each plan is independently build-verified (`cargo check -p xai-grok-pager-bin` as the composition-root gate, per the 09-01 template).

- **Wave 1 — 10-01: Neutral `ReasoningItem` + `ModelFamily` + bridges + persisted-format compat.** sampling-types only: new type, serde dual-shape read, `From/Into` bridges, re-point helpers (`reasoning_item_text`, `synthesized_reasoning_item`, `inject_streaming_reasoning_fallback`, `upgrade_legacy_reasoning`), `ModelFamily` enum, chat-state import-purity gate test. Zero behavior change; golden byte-stability test for DeepSeek-only request JSON. (REASON-01, BACKEND-09)
- **Wave 2 — 10-02: Producer stamping + per-backend replay correctness.** Sampler stream transforms stamp provider/model/credential_id; redacted_thinking capture; Messages converter rebuilds thinking+redacted from tagged payloads (heuristic deleted); Responses converter gains producer check + id-only-replay negative test; chat converter folds same-family only. Wiremock/SSE fixtures extended. (REASON-02, REASON-03)
- **Wave 3 — 10-03: DeepSeek family gates.** Backfill + quote-repair (+ optionally `thinking` field, Q3) gated on family carried by `ConversationRequest`/`SamplerConfig`; existing ungated tests rewritten; Generic-family chat provider gets no sanitizer. (REASON-04)
- **Wave 4 — 10-04: Capability schema + usage adapters.** `ModelCapabilities` per §8.2 (home crate per Q1), family presets §8.5, resolution §8.6 into `ModelInfo`/`sampling_config_for_model`, contradiction rejection in `Config::new_from_toml_cfg`/registry path, `compaction_strips_reasoning`/`should_strip_side_call_reasoning` re-expressed via caps (behavior-identical), `TokenUsage` per-family constructors + DeepSeek cache-field mapping + A5 invariant tests, `26-config-reference.md` + `config_docs` updated for any new keys. (ADAPT-01, ADAPT-07)
- **Wave 5 — 10-05: Switch/resume policy + golden trajectories + phase gate.** Policy engine (replay/drop-with-note/refuse) at model-switch and resume, visible note notification, persistence interaction per Phase 9 identity; golden-trajectory suite through all three backends with second-turn byte-match; leak/egress/test-gate runs; `test-gate.expected` refresh. (REASON-05, REASON-07, phase success criteria 1-5)

Waves 2 and 3 can be merged if the planner prefers fewer plans (both touch the chat converter); Wave 4 is the largest and can split schema-vs-usage if token estimates demand. Every wave: `cargo fmt --all --check`, clippy 0 errors, flock'd per-crate tests, no `Cargo.lock` change, small logical commits.

## Sources

### Primary (HIGH confidence — read this session)
- `crates/codegen/xai-grok-sampling-types/src/{lib.rs, conversation.rs, conversation/{chat_completions,messages,responses}.rs, types.rs, messages.rs}` — neutral model, converters, wire types
- `crates/codegen/xai-grok-sampler/src/{client.rs, stream/{chat_completions,messages,responses}.rs}`, `tests/{messages_wire,responses_wire,chat_completions_wire}.rs`, `tests/fixtures/**` — capture, stateless includes, fixtures
- `crates/codegen/xai-chat-state/src/{actor/request_builder.rs, compaction_utils.rs, usage.rs, commands.rs, persistence.rs}` — assembly, strip helpers, ledger
- `crates/codegen/xai-grok-shell/src/{agent/config.rs, agent/handlers/model_switch.rs, agent/model_catalog/mod.rs, session/acp_session_impl/{model_switch,side_call,recap,sampler_turn}.rs, session/compaction.rs, session/storage/{mod.rs, jsonl/mod.rs, jsonl/copy.rs}, session/persistence.rs, extensions/notification.rs}` — catalog, switch, persistence, compaction
- `crates/codegen/xai-grok-models/{default_models.json, src/lib.rs}`; `crates/codegen/xai-grok-status-line/src/pricing.rs`
- `.planning/{ROADMAP.md, REQUIREMENTS.md, STATE.md}`; `.planning/phases/09-*/{09-CONTEXT.md, 09-01..05-PLAN.md}`; root + shell `AGENTS.md`

### Secondary (MEDIUM confidence — cited project research, provider docs fetched 2026-12-11)
- `.planning/research/MODEL-ADAPTATION.md` (§2 current-assumption table, §8 capability schema, §10 adapter architecture, §13 pitfalls, §14 verified-claims table with [DS-*]/[AN-*]/[OA-*] provider-doc sources)
- `.planning/research/PITFALLS.md` (A1-A6, M1-M4)

### Tertiary (LOW confidence — flagged in Assumptions Log)
- DeepSeek usage field names (A2), async-openai fork `ReasoningItem` field completeness (A3), Anthropic mid-loop preservation semantics (A4)

## Metadata

**Confidence breakdown:**
- Current-state map: HIGH — every cited file opened and quoted this session; line anchors verified at HEAD `f06e6bb0`
- Phase 9 assumptions: MEDIUM — plans read in full, but unexecuted; drift expected (observed already from Phase 8)
- Provider wire behaviors: MEDIUM — cited from 2026-12-11 doc fetches in MODEL-ADAPTATION.md, not re-fetched this session (read-only constraint; no live keys)
- Recommended approach: HIGH for type/bridge/policy design (blueprint + in-tree precedents); MEDIUM for Q1/Q2/Q5 forks (genuine design decisions needing discuss-phase)

**Research date:** 2026-12-15
**Valid until:** ~2027-01-14 for codebase claims **only while the tree is static** — Phase 8 completion and Phase 9 execution will drift every line number cited here; re-anchor symbols by name at plan time. Provider-behavior claims: re-check against provider docs before implementing Wave 2 (docs change; the source file records fetch dates).

