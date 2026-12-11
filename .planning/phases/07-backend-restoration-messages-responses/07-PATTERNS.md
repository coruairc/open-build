# Phase 7: Backend Restoration (Messages + Responses) - Pattern Map

**Mapped:** 2026-12-11
**Files analyzed:** 44 (8 restore, 29 modify, 7 create)
**Analogs found:** 42 / 44 (the two raw `.sse` fixture directories have no in-tree analog; the byte-boundary split property has no harness analog)

All analog paths below were verified git-tracked with `git ls-files`; deleted-version analogs were read from the git object `1eeb322d^` (never from a working-tree mirror). The deletion commit is `1eeb322d6d173acf425257e1781cc426e5eb507d` ("feat(adapter): Chat Completions-only backend, reasoning capture, wire tests, model routing", 2026-10-05).

## Restore Inventory and Protocol

Every "restore" file is recovered verbatim from the parent commit, then adapted at exactly five seams (see [Divergence Register](#divergence-register)). Never revert the deletion commit as a whole: the current tree carries post-deletion additions that must survive (`chat_response_message_to_conversation_items`, `model_routing`, `restrict_deepseek_headers`, `doom_loop_recovery`, the current Chat arm in `request_task.rs`, and the existing 5 helpers in `conversation/test_support.rs`).

```bash
# Read-only inspection (what this map used)
git show 1eeb322d^:<path>

# Restore into the working tree without staging
git show 1eeb322d^:<path> > <path>
```

| Path | Parent lines | Action |
|---|---:|---|
| `crates/codegen/xai-grok-sampling-types/src/messages.rs` | 523 | restore (deleted) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` | 398 | restore (deleted) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` | 361 | restore (deleted) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs` | 419 | restore (deleted) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs` | 1651 | restore (deleted) |
| `crates/codegen/xai-grok-sampler/src/stream/messages.rs` | 619 | restore (deleted) |
| `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` | 948 | restore (deleted) |
| `crates/codegen/xai-grok-sampler/src/stream/responses.rs` | 1670 | restore (deleted) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/test_support.rs` | 233 (118 deleted) | **modify** — file still exists at HEAD (115 lines, 5 helpers); add the 7 deleted helpers |
| `crates/codegen/xai-grok-sampler/src/client.rs` | 2136 changed | **modify** — restore deleted sections, do not overwrite the current file |
| `crates/codegen/xai-grok-sampler/src/stream_classify.rs` | 152 changed | **modify** — restore classifiers |
| `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` | 65 changed | **modify** — restore two match arms |
| `crates/codegen/xai-grok-sampler/src/attribution.rs` | 12 deleted | **modify** — restore 4 enum variants + `as_endpoint` arms |
| `crates/codegen/xai-grok-sampler/src/stream/mod.rs` | 9 changed | **modify** — restore two modules + re-exports |
| `crates/codegen/xai-grok-sampler/src/lib.rs` | 7 changed | **modify** — restore two re-exports |
| `crates/codegen/xai-grok-sampler/tests/test_actor.rs` | 556 changed | **modify** — restore deleted backend tests |
| `crates/codegen/xai-grok-sampling-types/src/types.rs` | 170 changed | **modify** — restore enum variants + wrappers |
| `crates/codegen/xai-grok-sampling-types/src/lib.rs` | 1 deleted | **modify** — add `pub mod messages;` |
| `crates/codegen/xai-grok-sampling-types/src/conversation.rs` | 412 changed | **modify** — module wiring, `StopReason`, restored tests |
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs` | 316 deleted | **modify** — restore Responses/Messages arms |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs` | small | **modify** — restore Messages strip predicate |
| `crates/codegen/xai-grok-shell/src/session/compaction.rs` | small | **modify** — restore two strip flags |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs` | small | **modify** — restore `mcp_file_forms_hidden` |
| `crates/codegen/xai-grok-shell/src/agent/config.rs` | small | **modify** — Messages auth default + reasoning-effort auto-enable |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs` | small | **modify** — `Refusal` + truncation-class stop checks |

## File Classification

### Wave 1 — sampling-types foundation (Plan 07-01)

| New/Modified File | Action | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|---|
| `crates/codegen/xai-grok-sampling-types/src/messages.rs` | restore | wire types / schema | request-response + streaming | `1eeb322d^:.../messages.rs` (itself); style from `types.rs` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/lib.rs` | modify | module root | — | current `lib.rs` + parent `lib.rs` | exact |
| `crates/codegen/xai-grok-sampling-types/src/types.rs` | modify | enum / config | request-response | current `types.rs:1142-1182` + parent `types.rs:1142-1176,1282-1418` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation.rs` | modify | model / module root | — | current `conversation.rs:1-12,742-868,2256-2261` + parent `conversation.rs:1-17,2256-2270` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` | restore | converter / transform | transform | `1eeb322d^:.../conversation/messages.rs`; current `conversation/chat_completions.rs` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` | restore | converter / transform | transform | `1eeb322d^:.../conversation/responses.rs`; current `conversation/chat_completions.rs` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs` | restore | test | transform | `1eeb322d^:.../messages_tests.rs`; current `conversation/chat_completions.rs` tests | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs` | restore | test | transform | `1eeb322d^:.../responses_tests.rs` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/test_support.rs` | modify | test utility | — | current file (5 helpers) + parent file (7 deleted helpers) | exact (self) |

### Wave 2 — sampler client, streams, dispatch (Plan 07-02)

| New/Modified File | Action | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|---|
| `crates/codegen/xai-grok-sampler/src/client.rs` | modify | HTTP client / transport | request-response + streaming | current `client.rs` + parent `client.rs:93-274,1231-1274,1390-1615,1621-1940,2001-2191` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/stream/mod.rs` | modify | module root | — | current `stream/mod.rs` + parent `stream/mod.rs:1-15` | exact |
| `crates/codegen/xai-grok-sampler/src/stream/messages.rs` | restore | stream transform | streaming | `1eeb322d^:.../stream/messages.rs`; current `stream/chat_completions.rs` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` | restore | test | streaming | `1eeb322d^:.../stream/messages_tests.rs`; current `stream/chat_completions.rs#tests` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/stream/responses.rs` | restore | stream transform | streaming | `1eeb322d^:.../stream/responses.rs`; current `stream/chat_completions.rs` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/stream_classify.rs` | modify | classifier utility | streaming | parent `stream_classify.rs:1-192`; current 42-line file | exact (self) |
| `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` | modify | actor dispatch | event-driven | current `request_task.rs:526-561` + parent `:538-600` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/attribution.rs` | modify | enum | — | parent `attribution.rs:15-43`; current 44-line file | exact (self) |
| `crates/codegen/xai-grok-sampler/src/lib.rs` | modify | module root | — | current `lib.rs` + parent `lib.rs:58` | exact |
| `crates/codegen/xai-grok-sampler/tests/test_actor.rs` | modify | test harness | request-response / streaming | current file harness `:1-140` + parent deleted tests `:534-1510` | exact (self) |

### Wave 3 — tolerant decode and opaque item retention (Plan 07-03)

| New/Modified File | Action | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|---|
| `crates/codegen/xai-grok-sampler/src/stream/decode.rs` | create | decoder utility | streaming | parent `client.rs:93-166` (strict decoder) + RESEARCH envelope-first sketch | role-match |
| `crates/codegen/xai-grok-sampler/src/stream/mod.rs` | modify | module root | — | same as Wave 2 | exact |
| `crates/codegen/xai-grok-sampler/src/client.rs` | modify | HTTP client / decoder host | streaming | same as Wave 2 | exact (self) |
| `crates/codegen/xai-grok-sampler/src/stream/responses.rs` | modify | opaque-item emission | streaming | same as Wave 2 | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation.rs` | modify | neutral IR | transform | `ConversationItem` tagged enum `:67-85` | role-match (new variant) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs` | modify | drop arm | transform | current converter | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` | modify | drop arm | transform | Wave 1 restore | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` | modify | ordered raw replay | transform | Wave 1 restore | exact (self) |
| `crates/codegen/xai-chat-state/src/image_budget.rs` | modify | exhaustiveness consumer | — | current `ConversationItem` matches `:72-85,204-213,248-271` | role-match |
| `crates/codegen/xai-chat-state/src/actor/mutations.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-chat-state/src/actor/state.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-chat-state/src/actor/queries.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-grok-shell/src/session/goal_evaluator.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-grok-shell/src/session/compaction.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/laziness_classifier.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-grok-subagent-resolution/src/context.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-compaction-transcript/src/lib.rs` | modify | exhaustiveness consumer | — | same | role-match |
| `crates/codegen/xai-grok-sampler/tests/test_actor.rs` | modify | test (malformed vs unknown) | request-response | Wave 2 restore | exact (self) |

The exhaustive-match consumer list is the compiler-forced sweep; if `cargo check` reports an additional site, the plan adds its arm in Task 2 and the summary records it.

### Wave 4 — stop precedence, tool identity, request conformance, raw-SSE suites (Plan 07-04)

| New/Modified File | Action | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|---|
| `crates/codegen/xai-grok-sampler/src/stream/messages.rs` | modify | stop mapping / argument validation | streaming | Wave 2 restore; parent `:393-536` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` | modify | test | streaming | parent `:1-948` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/stream/responses.rs` | modify | `item_id` accumulator / terminal precedence | streaming | Wave 2 restore; parent `:654-713` | exact (self) |
| `crates/codegen/xai-grok-sampler/src/client.rs` | modify | version-gated sampling params | request-response | parent `:1621-1642` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` | modify | forced tool-choice downgrade | transform | Chat converter `:350-361` | exact (self) |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` | modify | leading-System `instructions` | transform | parent converter | exact (self) |
| `crates/codegen/xai-grok-sampler/tests/messages_wire.rs` / `responses_wire.rs` | modify | create + conformance suites | request-response | Wave 2 tracer tests | role-match |
| `crates/codegen/xai-grok-sampler/tests/sse_decode.rs` | create | stop table / byte-boundary | streaming | Wave 3 decoder suite | role-match |
| `crates/codegen/xai-grok-sampler/tests/test_actor.rs` | modify | refusal assertion follows mapping | request-response | Wave 2 restore | exact (self) |
| `crates/codegen/xai-grok-sampler/tests/fixtures/{messages,responses}/*.sse` | create | fixtures | streaming | none in-tree | **no analog** |

### Wave 5 — shell side calls and session proof (Plan 07-05)

| New/Modified File | Action | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|---|
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs` | modify | side-call dispatch | request-response | current Chat-only body `:432-587` + parent match `:433-800` | exact (self) |
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs` | modify | test | request-response | current file + parent version | exact (self) |
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_large_body_tests.rs` | modify (optional) | test | request-response | current file + parent version | exact (self) |
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_compaction_regression_tests.rs` | modify (optional) | test | request-response | current file + parent version | exact (self) |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs` | modify | utility predicate | — | current `:91-97` + parent `:91-99` | exact (self) |
| `crates/codegen/xai-grok-shell/src/session/compaction.rs` | modify | utility predicate | — | current `:253-255,953-954` + parent `:254-256,955-957` | exact (self) |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs` | modify | utility predicate | — | current `:446-450` + parent `:446-453` | exact (self) |
| `crates/codegen/xai-grok-shell/src/agent/config.rs` | modify | config resolution | — | current `:3449-3492,4285-4361` + parent `:3373-3379,3570-3610` | exact (self) |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs` | modify | session stop handling | event-driven | current `:3381-3391,3616-3626` | exact (self) |
| `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs` | create | session integration test | request-response | `tests/test_image_strip_recovery.rs:1-90` + `tests/acp_harness/mod.rs:368-417` | role-match |

---

## Pattern Assignments

### 1. `crates/codegen/xai-grok-sampling-types/src/messages.rs` (wire types, restore)

**Analog:** `1eeb322d^:crates/codegen/xai-grok-sampling-types/src/messages.rs` (523 lines; self-restore).

**Import/module style** (lines 1-3):

```rust
//! Anthropic Messages API (`/v1/messages`) wire types.

use serde::{Deserialize, Serialize};
```

**Request struct** (lines 10-37) — this exact shape is what the converter writes into and what `apply_message_defaults` mutates:

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessagesRequest {
    pub model: String,
    pub messages: Vec<Message>,
    pub max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system: Option<SystemParam>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolParam>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<ToolChoiceParam>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_sequences: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking: Option<ThinkingConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_config: Option<OutputConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Metadata>,
}
```

**Tool choice** (lines 164-171) — **diverge:** add a real `None` variant (BACKEND-02; old code folded `ConversationToolChoice::None` onto `Auto` in the converter):

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolChoiceParam {
    Auto,
    Any,
    Tool { name: String },
    // ADD: None,
}
```

**Block/thinking types** (lines 104-139, 182-195):

```rust
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text { text: String, #[serde(skip_serializing_if = "Option::is_none")] cache_control: Option<CacheControl> },
    Image { source: ImageSource, #[serde(skip_serializing_if = "Option::is_none")] cache_control: Option<CacheControl> },
    ToolUse { id: String, name: String, input: serde_json::Value, #[serde(skip_serializing_if = "Option::is_none")] cache_control: Option<CacheControl> },
    ToolResult { tool_use_id: String, content: ToolResultContent, #[serde(skip_serializing_if = "Option::is_none")] cache_control: Option<CacheControl> },
    Thinking { thinking: String, signature: String },
    RedactedThinking { data: String },
}

#[serde(tag = "type", rename_all = "snake_case")]
pub enum ThinkingConfig {
    Enabled { budget_tokens: u32 },
    Adaptive { #[serde(skip_serializing_if = "Option::is_none")] display: Option<ThinkingDisplay> },
    Disabled,
}
```

**Terminal stop reason with catch-all** (lines 220-252) — load-bearing for BACKEND-04 (a new server stop value must not discard an already-streamed response). The untagged `Unknown` variant **must stay last**:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    ToolUse,
    StopSequence,
    Refusal,
    PauseTurn,
    ModelContextWindowExceeded,
    /// Must stay the LAST variant: serde tries the tagged variants above first.
    #[serde(untagged)]
    Unknown(String),
}

impl StopReason {
    pub fn wire_str(&self) -> String {
        match serde_json::to_value(self) {
            Ok(serde_json::Value::String(s)) => s,
            other => { debug_assert!(false, "StopReason must serialize to a string, got {other:?}"); "end_turn".to_string() }
        }
    }
}
```

**Usage** (lines 254-262) — `input_tokens` is the **uncached portion**; sum with cache buckets in the stream transform:

```rust
pub struct MessagesUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    #[serde(default)] pub cache_creation_input_tokens: u32,
    #[serde(default)] pub cache_read_input_tokens: u32,
}
```

**Streaming events** (lines 268-295, 297-342): `MessageStreamEvent` is `#[serde(tag = "type", rename_all = "snake_case")]`; `MessageDeltaBody` carries optional `stop_sequence` + `stop_details`; `MessageDeltaUsage` makes input/cache fields `Option<u32>` (defaulted) so a delta may omit them; `StreamDelta` has `TextDelta`, `InputJsonDelta`, `ThinkingDelta`, `SignatureDelta`.

**Divergences from parent** (planner must add):
- `ToolChoiceParam::None` variant (serde tag `"none"`).
- `MessagesRequest::validate() -> Result<()>`: `max_tokens > 0`; when `ThinkingConfig::Enabled { budget_tokens }`, `budget_tokens < max_tokens` (BACKEND-02).
- Tests for both in this module's inline `mod tests` (parent tests at `:351-523` show the style; keep `stop_reason_deserializes_all_known_values_and_catches_unknown` verbatim).
- Do **not** add `cache_control` to `Thinking` (the API rejects a breakpoint there; converter already skips it).

---

### 2. `crates/codegen/xai-grok-sampling-types/src/types.rs` (modify: enum + wrappers)

**Analog:** itself. Current single-variant marker plus parent's three-variant version.

**Current (HEAD) to replace** (`types.rs:1142-1182`):

```rust
/// DeepSeek Build speaks only the OpenAI-compatible Chat Completions API ...
pub enum ApiBackend {
    #[default]
    ChatCompletions,
}
impl ApiBackend {
    pub fn supports_native_schema(&self) -> bool { match *self { Self::ChatCompletions => true } }
    pub fn forwards_prompt_cache_key(&self) -> bool { match *self { Self::ChatCompletions => false } }
    pub const fn default_max_request_bytes(&self) -> NonZeroU64 {
        match *self { Self::ChatCompletions => NonZeroU64::new(50 * 1024 * 1024).unwrap() }
    }
}
```

**Parent version to restore** (`1eeb322d^:.../types.rs:1142-1176`):

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiBackend {
    /// Use the Chat Completions API (/v1/chat/completions)
    #[default]
    ChatCompletions,
    /// Use the Responses API (/v1/responses)
    Responses,
    /// Use the Anthropic Messages API (/v1/messages)
    Messages,
}

impl ApiBackend {
    pub fn supports_native_schema(&self) -> bool {
        matches!(self, Self::ChatCompletions | Self::Responses)
    }
    pub fn forwards_prompt_cache_key(&self) -> bool {
        matches!(self, Self::Responses)
    }
    pub const fn default_max_request_bytes(&self) -> NonZeroU64 {
        match self {
            Self::ChatCompletions | Self::Responses => NonZeroU64::new(50 * 1024 * 1024).unwrap(),
            Self::Messages => NonZeroU64::new(30_000_000).unwrap(),
        }
    }
}
```

**Wrappers to restore after `SamplingConfig`** (`1eeb322d^:.../types.rs:1282-1418`). They are header-carrying wrappers around the wire request; `#[serde]` is *not* derived (they never serialize as a whole; the client serializes `.inner` and applies the `x_grok_*` fields as headers):

```rust
#[derive(Debug, Clone, Default)]
pub struct CreateResponseWrapper {
    pub inner: crate::rs::CreateResponse,
    pub x_grok_conv_id: Option<String>,
    pub x_grok_req_id: Option<String>,
    pub x_grok_session_id: Option<String>,
    pub x_grok_turn_idx: Option<String>,
    pub x_grok_transient_retry: Option<String>,
    pub x_grok_agent_id: Option<String>,
    pub x_grok_deployment_id: Option<String>,
    pub x_grok_user_id: Option<String>,
    pub trace: Option<Box<dyn TraceContext>>,
    pub traceparent: Option<String>,
    pub extra_tool_entries: Vec<serde_json::Value>,
}
impl CreateResponseWrapper {
    pub fn new(inner: crate::rs::CreateResponse) -> Self { /* all None / vec![] */ }
    pub fn with_conv_id(mut self, conv_id: impl Into<String>) -> Self { ... }
    pub fn with_req_id(mut self, req_id: impl Into<String>) -> Self { ... }
    pub fn with_trace(mut self, trace: impl TraceContext + 'static) -> Self { ... }
}

#[derive(Debug, Clone, Default)]
pub struct MessagesRequestWrapper {
    pub inner: crate::messages::MessagesRequest,
    // same header fields as above, minus extra_tool_entries
}
```

**Divergences:**
- Keep current `SamplingConfig.model_routing` and every current field; wrappers are additive.
- `crates/codegen/xai-grok-shell/src/sampling/types.rs:3-5` already claims these wrappers live in `xai-grok-sampling-types::types` and are re-exported by the wildcard — restoring them makes that comment true again; no shell change needed for the re-export.
- Add `#[test]` for serde names: `"chat_completions"`, `"responses"`, `"messages"` and the three method values (BACKEND-01). Parent had no such test; add it in this file's `mod tests` (starts at HEAD `:1288`).

---

### 3. `crates/codegen/xai-grok-sampling-types/src/lib.rs` (modify)

**Analog:** parent `lib.rs:9-16`; one line was deleted.

```rust
pub mod conversation;
pub mod doom_loop;
pub mod error;
pub mod messages;      // ADD
pub mod provider_error;
pub mod serde_helpers;
pub mod tool_overrides;
pub mod types;
```

No other change; `pub use self::types::*;` already re-exports the wrappers.

---

### 4. `crates/codegen/xai-grok-sampling-types/src/conversation.rs` (modify: wiring + StopReason + tests)

**Analog:** itself + parent.

**Current module wiring** (`conversation.rs:1-12`):

```rust
mod chat_completions;
pub use chat_completions::{
    REASONING_PLACEHOLDER, chat_response_message_to_conversation_items,
    conversation_item_to_chat_message, conversation_to_chat_messages,
    ensure_reasoning_content_for_tool_calls,
};
```

**Parent wiring to restore** (`1eeb322d^:.../conversation.rs:1-17`):

```rust
mod chat_completions;
mod messages;
mod responses;

pub use chat_completions::{conversation_item_to_chat_message, conversation_to_chat_messages};
pub use messages::build_messages_request;
pub use responses::{
    extra_tool_entries, patch_reasoning_text_types, response_to_conversation_items,
};
```

Keep the current `REASONING_PLACEHOLDER`, `chat_response_message_to_conversation_items`, and `ensure_reasoning_content_for_tool_calls` re-exports — they were added after the parent and must survive.

**Current `StopReason`** (`conversation.rs:742-767`) — extend in place, keeping the derives (`strum::AsRefStr`, `IntoStaticStr`) and `From<FinishReason>`:

```rust
pub enum StopReason {
    Stop,
    Length,
    ToolCalls,
    ContentFilter,
}
impl From<FinishReason> for StopReason { /* unchanged */ }
```

**Required extension (BACKEND-05)** — 12 variants:

```rust
pub enum StopReason {
    Stop,
    Length,
    ToolCalls,
    ContentFilter,
    StopSequence,
    Pause,
    Refusal,
    ContextWindowExceeded,
    Incomplete,
    ProviderUnavailable,
    Interrupted,
    ProtocolError,
}
impl StopReason {
    pub fn is_truncation(self) -> bool {
        matches!(self, Self::Length | Self::ContextWindowExceeded | Self::Incomplete)
    }
    pub fn is_refusal(self) -> bool {
        matches!(self, Self::ContentFilter | Self::Refusal)
    }
}
```

Add both helpers as `pub` so sampler and shell share one vocabulary. `raw_stop_reason` already exists on `ConversationResponse` (`:860-863`) — no shape change.

**Current `LengthPolicy::verdict`** (`conversation.rs:584-616`) gates only on `response.stop_reason != Some(StopReason::Length)` (line 589). **Diverge:** use `stop_reason.is_some_and(StopReason::is_truncation)` so `ContextWindowExceeded`/`Incomplete` get the same fail-vs-salvage treatment. Keep the "empty arguments are the zero-arg convention" branch verbatim.

**Test module wiring** — current tail (`conversation.rs:2256-2261`) has `test_support` + `chat_completions_tests`; restore parent declarations (`1eeb322d^:conversation.rs:2256-2270`):

```rust
#[cfg(test)]
#[path = "conversation/test_support.rs"]
mod test_support;

#[cfg(test)]
#[path = "conversation/chat_completions_tests.rs"]
mod chat_completions_tests;

#[cfg(test)]
#[path = "conversation/responses_tests.rs"]
mod responses_tests;

#[cfg(test)]
#[path = "conversation/messages_tests.rs"]
mod messages_tests;
```

**Key restored cross-backend tests in `mod tests`** (parent anchors):
- `prompt_cache_key_reaches_the_wire_only_where_the_backend_claims` at `:2281` — loops all three `ApiBackend` values and compares `forwards_prompt_cache_key()` against the serialized mapping (BACKEND-01/BACKEND-06).
- `json_schema_converts_to_all_three_api_wire_formats` at `:2501` — Chat `response_format`, Responses `text.format`, Messages `output_config.format`; asserts Messages `thinking` is `None` when no effort.
- `test_messages_request_cache_breakpoint_placement` at `:2548` — uses `agent_request`/`marker_on_last_block` from `test_support`.
- Multi-`tco` reasoning round-trip tests live in this `mod tests`; they are part of the 333 deleted lines and must be restored with it.

**Opaque output item (Wave 3, only if the planner locks this design):** add a tagged variant next to `Reasoning` in `ConversationItem` (`conversation.rs:67-85`):

```rust
/// Unknown Responses output item retained verbatim; replayed only on the producing backend.
OpaqueOutputItem { backend: ApiBackend, item: serde_json::Value },
```

Tag via the existing enum's `#[serde(tag = "type", rename_all = "snake_case")]`; the persisted tag is `opaque_output_item`. The variant is additive but all exhaustive matches must grow an arm (list in Wave 3 above; concrete example in §20).

---

### 5. `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` (converter, restore 398)

**Analog:** parent file (self).

**Cache-breakpoint pattern** (lines 3-73): mark the **last cacheable** block, skipping `Thinking`/`RedactedThinking`; promote plain `Text` to block form to carry `cache_control`; mark system last block + conversation tip + previous request boundary (3 breakpoints, a 4th slot free for a gateway):

```rust
fn mark_message_cache_breakpoint(msg: &mut crate::messages::Message) -> bool {
    match &mut msg.content {
        MessageContent::Blocks(blocks) => {
            for block in blocks.iter_mut().rev() {
                let cache_control = match block {
                    ContentBlock::Text { cache_control, .. }
                    | ContentBlock::ToolResult { cache_control, .. }
                    | ContentBlock::Image { cache_control, .. }
                    | ContentBlock::ToolUse { cache_control, .. } => cache_control,
                    ContentBlock::Thinking { .. } | ContentBlock::RedactedThinking { .. } => continue,
                };
                *cache_control = Some(CacheControl::ephemeral());
                return true;
            }
            false
        }
        MessageContent::Text(text) => { /* promote to Blocks with cache_control */ }
    }
}
```

**Request builder signature** (line 75):

```rust
pub fn build_messages_request(req: &ConversationRequest) -> crate::messages::MessagesRequest
```

**Core assembly** (lines 167-277): System items accumulate into top-level `system_blocks` (never a message); Assistant text + `ToolUse` blocks accumulate in `pending_assistant`; `ToolResult` items accumulate in a single following user message; `Reasoning` maps into `ContentBlock::Thinking { thinking, signature }` where `signature = ReasoningItem.encrypted_content`; `BackendToolCall` becomes assistant text; tool ids sanitized to `[A-Za-z0-9_-]`:

```rust
ConversationItem::Reasoning(r) => {
    flush_tool_results(&mut pending_tool_results, &mut messages);
    let thinking = reasoning_item_text(r);
    let signature = r.encrypted_content.as_deref().map(str::to_owned).unwrap_or_default();
    if !thinking.is_empty() || !signature.is_empty() {
        pending_assistant.push(ContentBlock::Thinking { thinking, signature });
    }
}
```

**Tool mapping and request tail** (lines 291-354):

```rust
let tools: Option<Vec<ToolParam>> = req.tools.iter().map(|t| ToolParam { name, description, input_schema }).collect();
let tool_choice = req.tool_choice.as_ref().map(|tc| match tc {
    ConversationToolChoice::Auto => ToolChoiceParam::Auto,
    ConversationToolChoice::Required => ToolChoiceParam::Any,
    ConversationToolChoice::Function(name) => ToolChoiceParam::Tool { name: name.clone() },
    ConversationToolChoice::None => ToolChoiceParam::Auto, // DIVERGE: -> ToolChoiceParam::None
});
let thinking = effort.as_ref().map(|_| ThinkingConfig::Adaptive { display: Some(ThinkingDisplay::Summarized) });
let output_config = (effort.is_some() || format.is_some()).then(|| OutputConfig { effort, format });

MessagesRequest {
    model: req.model.clone().unwrap_or_default(),
    messages,
    max_tokens: req.max_output_tokens.unwrap_or(0),   // client fills/validates
    system,
    tools,
    tool_choice,
    temperature: req.temperature,
    top_p: req.top_p,
    top_k: None,
    stream: None, // caller sets
    stop_sequences: None,
    thinking,
    output_config,
    metadata: None,
}
```

**Response mapping** (lines 357-398): `From<MessagesResponse> for ConversationItem` keeps text blocks joined by `\n`, `ToolUse` -> `ToolCall` (args re-serialized from `input`), drops `Thinking` (stream emits the sibling `Reasoning` item).

**Divergences:**
- `None` tool choice -> `ToolChoiceParam::None` (new variant).
- When thinking is active, forced `tool_choice` (`Required`/`Function`) must downgrade to `Auto` (A6; mirror the Chat behavior at `conversation/chat_completions.rs:351-361`).
- Do not set `temperature`/`top_p` when the resolved `anthropic-version` is `>= 2026-10-21` (client-level version gate; see client divergence).

---

### 6. `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` (converter, restore 361)

**Analog:** parent file (self).

**Response flattening** (lines 5-90) — order-preserving; reasoning siblings stay separate; `FunctionCall.id` is `call_id`; backend tool calls retained:

```rust
pub fn response_to_conversation_items(response: rs::Response) -> Vec<ConversationItem> {
    for item in response.output {
        match item {
            rs::OutputItem::Message(msg) => { /* concat OutputText with '\n' */ }
            rs::OutputItem::FunctionCall(fc) => tool_calls.push(ToolCall {
                id: Arc::<str>::from(fc.call_id), name: fc.name, arguments: Arc::<str>::from(fc.arguments),
            }),
            rs::OutputItem::Reasoning(r) => items.push(ConversationItem::Reasoning(r)),
            rs::OutputItem::WebSearchCall(ws) => items.push(ConversationItem::BackendToolCall(...)),
            rs::OutputItem::CustomToolCall(ct) => items.push(ConversationItem::BackendToolCall(...)),
            rs::OutputItem::CodeInterpreterCall(ci) => items.push(ConversationItem::BackendToolCall(...)),
            rs::OutputItem::McpCall(_) => { backend_tool_count += 1; }
            _ => {}
        }
    }
    items.push(ConversationItem::Assistant(AssistantItem { content, tool_calls, model_id, model_fingerprint, reasoning_effort }));
    items
}
```

**Request conversion** (lines 92-158) — `rs::CreateResponse` literal; `store: None` (client sets `Some(false)`); `prompt_cache_key` from `req.prompt_cache_key.or(req.x_grok_conv_id)`; `reasoning: Some(rs::Reasoning { effort, summary })`; `instructions: None` (parent; **diverge**, see below); flat tools via `build_responses_tools`.

**Input items** (lines 161-285): `InputParam::Items`; System/User become `EasyInputMessage`; `Reasoning` cloned with `status = None` and replayed inline; Assistant splits into message + `FunctionCall` items (`call_id` = `ToolCall.id`, `id: None`); `ToolResult` -> `FunctionCallOutput` paired by `call_id`; backend tool calls replay as their native items.

**Patch** (lines 171-192) — keep verbatim; called on the serialized body in the client:

```rust
/// async-openai's `ReasoningTextContent` has no `type` field, so it serializes to `{"text": ...}` and the API answers 400.
pub fn patch_reasoning_text_types(body: &mut serde_json::Value) {
    let Some(input) = body.get_mut("input").and_then(|v| v.as_array_mut()) else { return; };
    for item in input.iter_mut() {
        if item.get("type").and_then(|t| t.as_str()) != Some("reasoning") { continue; }
        let Some(content) = item.get_mut("content").and_then(|c| c.as_array_mut()) else { continue; };
        for c in content.iter_mut() {
            if let Some(obj) = c.as_object_mut() {
                obj.entry("type").or_insert_with(|| serde_json::Value::String("reasoning_text".into()));
            }
        }
    }
}
```

**Flat function tools** (lines 309-337) — drop a function tool whose name collides with a hosted tool; emit `rs::Tool::Function(rs::FunctionTool { name, description, parameters, strict: None })`.

**Divergence (BACKEND-03, Pitfall P1):** populate `instructions` from the **leading consecutive `System` run only** (join with `\n\n`), and exclude exactly those items from `build_responses_input`; later `System` items stay `EasyInputMessage`s. Add tests for (a) leading system run -> `instructions` + no duplicate input item, (b) mid-history system item stays in `input` and order is preserved. Do **not** restore `no_inline_citations`; `response_include_extensions` stays empty.

---

### 7. Converter tests and `test_support.rs`

**`conversation/test_support.rs` is a modify, not a restore.** Current HEAD has 115 lines: `btw_prepare_items`, `btw_mid_turn_conversation`, `assistant_with_calls`, `make_response`, `reasoning_sibling` (`test_support.rs:3,22,69,86,101`). Parent has 233 lines: those five plus seven deleted helpers. Add exactly:

```rust
// 1eeb322d^:.../conversation/test_support.rs
pub(super) fn count_cache_control(value: &serde_json::Value) -> usize;                       // :3
pub(super) fn marker_on_last_block(message: &serde_json::Value) -> Option<&str>;             // :14
pub(super) fn agent_turn(n: usize) -> Vec<ConversationItem>;                                 // :23
pub(super) fn agent_request(turns: usize) -> serde_json::Value;                              // :35
pub(super) fn input_items_json(req: &ConversationRequest) -> Vec<serde_json::Value>;         // :167
pub(super) fn summarise_input(items: &[serde_json::Value]) -> Vec<String>;                   // :177
pub(super) fn assert_prefix_stable(base: &ConversationRequest, extended: &ConversationRequest); // :201
```

`agent_request` calls `build_messages_request`, so the file will only compile once the Messages converter is restored (same file order as parent). `assert_prefix_stable` is the prefix-cache regression helper used by both converter suites.

**`messages_tests.rs` harness** (parent `:1-130`): `use super::test_support::*; use super::*;`, a `messages_test_request(reasoning_effort)` factory, then tests for `output_config` orthogonality, effort wire values, thinking display, cache breakpoint placement (trailing-user run, image tip, thinking skip), btw cross-API, tool-result images, legacy reasoning upgrade.

**`responses_tests.rs` harness** (parent `:1-5`): `use super::test_support::*; use super::*; use crate::tool_overrides::*; use assert_matches::assert_matches;` — 37 tests covering request shape, flat tools, hosted-tool collision, encrypted reasoning, `call_id` pairing, prefix stability, ordering, `patch_reasoning_text_types`. `assert_matches` is already a dev-dependency (`xai-grok-sampling-types/Cargo.toml:24`), so no manifest change.

---

### 8. `crates/codegen/xai-grok-sampler/src/stream/messages.rs` (restore 619) + `messages_tests.rs`

**Analog:** parent file (self); current `stream/chat_completions.rs` shows the L2 contract (pure, yields exactly one terminal event, idle-timeout handling, `SamplingEvent` vocabulary).

**Block accumulator** (lines 36-55):

```rust
struct BlockState {
    block_type: BlockType,
    text_acc: String,
    tool_name: String,
    tool_id: String,
    args_acc: String,
    thinking_acc: String,
    signature: String,
    /// The first `SignatureDelta` replaces a start-seeded signature (no doubling); later deltas append.
    signature_delta_seen: bool,
}
enum BlockType { Text, ToolUse, Thinking }
```

**Signature handling** (lines 288-296) — replace-then-append; and at `ContentBlockStop` the `Thinking` block becomes an `rs::ReasoningItem` with `encrypted_content = signature` (lines 366-390). `signature_marks_narration` (lines 593-615) base64-decodes the first 48 chars and looks for `narration`; it is only used to route narration text to `SamplingChannel::Narration`.

**Usage invariant** (lines 507-524) — copy verbatim:

```rust
let total_prompt_tokens = final_input_tokens
    .saturating_add(final_cache_read_input_tokens)
    .saturating_add(final_cache_creation_input_tokens);
let usage = if total_prompt_tokens > 0 || final_output_tokens > 0 {
    Some(TokenUsage {
        prompt_tokens: total_prompt_tokens,
        completion_tokens: final_output_tokens,
        total_tokens: total_prompt_tokens.saturating_add(final_output_tokens),
        reasoning_tokens: 0,
        cached_prompt_tokens: final_cache_read_input_tokens,
        cache_creation_prompt_tokens: final_cache_creation_input_tokens,
    })
} else { None };
```

**Stop precedence to change (BACKEND-05).** Parent mapping (`:418-449`) and precedence (`:526-536`):

```rust
messages::StopReason::EndTurn => StopReason::Stop,
messages::StopReason::MaxTokens => StopReason::Length,
messages::StopReason::StopSequence => StopReason::Stop,
messages::StopReason::ToolUse => StopReason::ToolCalls,
messages::StopReason::Refusal => StopReason::ContentFilter,      // CHANGE -> StopReason::Refusal
messages::StopReason::PauseTurn => StopReason::Stop,             // CHANGE -> StopReason::Pause
messages::StopReason::ModelContextWindowExceeded => StopReason::Length, // CHANGE -> ContextWindowExceeded
messages::StopReason::Unknown(_) => StopReason::Stop,

let stop_reason = if final_stop_reason == Some(StopReason::Length) {
    final_stop_reason                                   // truncation wins
} else if !assistant_tool_calls.is_empty() {
    Some(StopReason::ToolCalls)                         // CHANGE: must NOT beat refusal
} else { final_stop_reason };
```

Required rule: truncation-class (`Length | ContextWindowExceeded | Incomplete`) beats tool intent; filter/refusal class drops tool calls. Preserve `raw_stop_reason` (`wire_str`) and `stop_message` from `stop_details.explanation`.

**Tool finalization** (lines 393-399): parent pushes `ToolCall` with raw `args_acc`; **diverge:** validate at block stop with `serde_json::from_str::<serde::de::IgnoredAny>(&state.args_acc)` and fail the turn with a non-retryable `Serialization`/`ProtocolError` (A2/REASON-06) rather than emitting an unparseable call. Empty args remain the zero-arg convention.

**`messages_tests.rs`** (948 lines, 25 tests; harness head `:1-130`) — restore verbatim, then update the divergence tests:
- `refusal_stop_reason_completes_stream`, `refusal_stop_message_flows_to_response` -> assert `StopReason::Refusal`.
- `pause_turn_and_unknown_stop_reasons_complete_as_stop` -> split: `pause_turn` -> `Pause`; unknown -> `Stop`.
- `max_tokens_with_tool_use_keeps_length_stop` stays (truncation wins).
- `refusal_after_tool_use_blocks_keeps_tool_calls_stop_reason` -> invert: refusal drops calls, stop is `Refusal`.
- `model_context_window_exceeded_completes_with_length_stop` -> `ContextWindowExceeded`.
- Add: unparseable tool arguments fail the turn; `budget_tokens >= max_tokens` rejection.

---

### 9. `crates/codegen/xai-grok-sampler/src/stream/responses.rs` (restore 1670)

**Analog:** parent file (self).

**Incomplete-reason constants** (lines 26-33): `content_filter`, `max_output_tokens`, `max_prompt_tokens`, `max_time_limit`.

**Signatures** (lines 190-218) — both must be restored; `stream_responses` is the public wrapper over the tracked variant:

```rust
pub fn stream_responses<'a>(
    raw_stream: BoxStream<'a, Result<rs::ResponseStreamEvent, SamplingError>>,
    model_metadata: Option<ResponseModelMetadata>,
    request_id: RequestId,
    idle_timeout: Duration,
    doom_loop: Option<crate::doom_loop::DoomLoopSignalCollector>,
) -> impl Stream<Item = SamplingEvent> + Send + 'a { stream_responses_tracked(..., Arc::new(AtomicBool::new(false)), FailedResponseCapture::default()) }

pub(crate) fn stream_responses_tracked<'a>(
    raw_stream: BoxStream<'a, Result<rs::ResponseStreamEvent, SamplingError>>,
    model_metadata: Option<ResponseModelMetadata>,
    request_id: RequestId,
    idle_timeout: Duration,
    doom_loop: Option<crate::doom_loop::DoomLoopSignalCollector>,
    output_observed: Arc<AtomicBool>,
    failed_response: FailedResponseCapture,
) -> impl Stream<Item = SamplingEvent> + Send + 'a
```

`FailedResponseCapture` exists at HEAD (`doom_loop_recovery.rs:124`); `observe_for_recovery` (parent `:180-188`) and the abort gate are part of the deleted file and restore with it.

**Tool identity (REASON-06).** Parent keys deltas by `output_index` (`:251-255`):

```rust
// Maps Responses API `output_index` to our tool-only `tool_index`.
let mut output_to_tool_index: BTreeMap<u32, u32> = BTreeMap::new();
let mut next_tool_index: u32 = 0;
```

**Diverge:** key the accumulator by the tool-call `item_id` (`ResponseOutputItemAdded` carries it; `ResponseFunctionCallArgumentsDelta` carries `item_id`; `response.output_item.done` / `function_call_arguments.done` / terminal `response.completed.output` are authoritative). `output_index` may order display indices only. Parallel calls must produce N distinct `ToolCallDelta`s and N tool calls.

**Usage mapping** (lines 615-630) — copy verbatim:

```rust
let usage = response.usage.as_ref().map(|u| TokenUsage {
    prompt_tokens: u.input_tokens,                 // includes cached
    completion_tokens: u.output_tokens,
    total_tokens: u.total_tokens,                  // decoder rewrote to context_details sum
    reasoning_tokens: u.output_tokens_details.reasoning_tokens,
    cached_prompt_tokens: u.input_tokens_details.cached_tokens,
    cache_creation_prompt_tokens: 0,
});
```

**Terminal mapping to change (BACKEND-05).** Parent `:654-713`:

```rust
Some(INCOMPLETE_REASON_CONTENT_FILTER) => (StopReason::ContentFilter, None), // keep, and drop tool calls
Some(INCOMPLETE_REASON_MAX_OUTPUT_TOKENS) => (StopReason::Length, Some(messages::StopReason::MaxTokens)),
Some(INCOMPLETE_REASON_MAX_PROMPT_TOKENS) => (StopReason::Length, Some(messages::StopReason::ModelContextWindowExceeded)),
// CHANGE: these should classify as ContextWindowExceeded / Incomplete respectively per BACKEND-05,
// keeping the raw wire reason in `raw_stop_reason`.
```

Parent precedence (lines 691-713) — **invert**:

```rust
// OLD: tool calls win even over an Incomplete status.
let (stop_reason, raw_stop_reason) = if has_tool_calls {
    if matches!(incomplete_classification, Some((StopReason::Length, _))) {
        tracing::warn!(... "tool calls mask a length-truncated response; arguments may be truncated");
    }
    (Some(StopReason::ToolCalls), None)
} else { match status { ... } };
```

Required: a truncation/filter/incomplete status beats `ToolCalls`. For truncation-class stops, keep the truncation variant and let `LengthPolicy` salvage JSON-complete calls; for filter/refusal, drop tool calls. `response.failed` continues to yield `Failed` with the provider error code (parent `:652-677` in the compaction consumer shows the error shape; the stream transform has its own `ResponseFailed` handling in the deleted file).

**Terminal content fallback (Pitfall P2):** keep parent `inject_streaming_reasoning_fallback` (exists at HEAD `conversation.rs:1456-1458`) and add a text fallback: when the terminal `response.completed` carries an empty message item, use the accumulated `ResponseOutputTextDelta` text instead of losing streamed content.

**Inline tests:** parent `mod tests` starts at `:769` with 25 `#[tokio::test]`s. Update the precedence tests (`incomplete_with_tool_calls_maps_to_tool_calls` -> truncation wins), and add: unknown output item retained (Wave 3), terminal parse preserves streamed text, `item_id` parallel-call identity.

---

### 10. `crates/codegen/xai-grok-sampler/src/client.rs` (modify — restore sections + adapt)

**Analog:** current client plus parent deleted sections. Do not overwrite: current additions (`model_routing`, `restrict_deepseek_headers`, BOM strip, `apply_length_policy`) must stay.

**Current constructor auth header** (`client.rs:427-456`) — reuse unchanged; Messages auth is just `AuthScheme::XApiKey` from config:

```rust
pub fn new(config: SamplerConfig) -> Result<Self> {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    if let Some(ref api_key) = config.api_key {
        match config.auth_scheme {
            AuthScheme::XApiKey => { headers.insert(HeaderName::from_static("x-api-key"), header_value); }
            AuthScheme::Bearer => { headers.insert(AUTHORIZATION, header_value); }
        }
    }
    ...
```

**Divergence — `anthropic-version` (BACKEND-02):** after the auth block and **before** the `extra_headers` loop (`client.rs:458-466`) so configured headers win, insert for Messages:

```rust
if config.api_backend == ApiBackend::Messages {
    headers.insert(
        HeaderName::from_static("anthropic-version"),
        HeaderValue::from_static(DEFAULT_ANTHROPIC_VERSION), // "2023-06-01"
    );
}
```

Config override path is the documented `extra_headers` example (`crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md:245-252`); no `SamplerConfig` field is added in this phase.

**Current `post()`** (`client.rs:635-692`) and `build_json_request` (`:920-955`) are the header/compression choke points; restored create methods call them exactly like the parent (`1eeb322d^:client.rs:1473-1488,1805-1815`).

**Restore the strict decoder as the pre-Wave-3 baseline** (`1eeb322d^:client.rs:93-166`):

```rust
pub(crate) fn deserialize_response_event(data: &str) -> Result<rs::ResponseStreamEvent> {
    let mut event = match serde_json::from_str::<rs::ResponseStreamEvent>(data) {
        Ok(event) => event,
        Err(first_err) => {
            if let Ok(mut value) = serde_json::from_str::<serde_json::Value>(data) {
                if let Some(tools) = value.pointer_mut("/response/tools").and_then(|v| v.as_array_mut()) {
                    tools.retain(|t| serde_json::from_value::<rs::Tool>(t.clone()).is_ok());
                }
                if let Ok(mut event) = serde_json::from_value::<rs::ResponseStreamEvent>(value) {
                    apply_terminal_event_overrides(&mut event, data);
                    return Ok(event);
                }
            }
            return Err(SamplingError::Serialization(first_err));
        }
    };
    apply_terminal_event_overrides(&mut event, data);
    Ok(event)
}

fn apply_terminal_event_overrides(event: &mut rs::ResponseStreamEvent, data: &str) { /* context_details total + cost metadata */ }
pub(crate) const COST_USD_TICKS_METADATA_KEY: &str = "xai.cost_usd_ticks";
```

Wave 3 replaces this with the tolerant decoder in `stream/decode.rs`; keep `apply_terminal_event_overrides` and `COST_USD_TICKS_METADATA_KEY` semantics (cost ticks flow into `ConversationResponse.cost_usd_ticks`).

**Request-body helpers to restore** (parent `:171-274`): `splice_extra_tool_entries` (raw JSON hosted-tool passthrough), `append_response_includes` (extra includes), BOM workaround is already at HEAD (`client.rs:1104-1117`).

**`apply_response_defaults`** (parent `:1231-1274`):

```rust
if request.inner.store.is_none() { request.inner.store = Some(false); }        // ZDR
if let Some(summary) = self.defaults.reasoning_summary { /* set reasoning.summary */ }
let includes = request.inner.include.get_or_insert_with(Vec::new);
if !includes.contains(&rs::IncludeEnum::ReasoningEncryptedContent) {
    includes.push(rs::IncludeEnum::ReasoningEncryptedContent);
}
```

**`apply_message_defaults`** (parent `:1621-1642`) — **diverge**:

```rust
if request.inner.model.is_empty() { request.inner.model = self.defaults.model.clone(); }
if request.inner.max_tokens == 0 {
    request.inner.max_tokens = self.defaults.max_completion_tokens.unwrap_or(ANTHROPIC_DEFAULT_MAX_TOKENS);
}
```

Replace `ANTHROPIC_DEFAULT_MAX_TOKENS = 128_000` (parent `:52`) with a conservative `8192`, then call `request.inner.validate()?` so `max_tokens > 0` and `budget_tokens < max_tokens` are enforced before send (A2/A6).

**Restore the create/stream methods** (parent anchors):
- `create_response` `:1276-1390`; `create_response_stream`/`_inner` `:1390-1615` (typed SSE scan at `:1564-1608`: doom-loop absorb -> `try_parse_stream_error` -> decode; `patch_reasoning_text_types` at `:1466`; splice at `:1464`; includes at `:1465`).
- `create_message` `:1645-1742`; `create_message_stream`/`_inner` `:1745-1940` (SSE scan `:1889-1934`).
- Unified methods `conversation_stream_responses` `:2001-2043`, `conversation_responses` `:2046-2079`, `conversation_stream_messages` `:2081-2115`, `conversation_messages` `:2118-2147`.
- Dispatch `conversation_collect_with_idle_timeout` `:2161-2191` (three-arm match shown below).

**Diverge on SSE termination (A4):** the parent scan special-cases `data == "[DONE]"` in all three backends. Keep it only as a defensive skip for Chat; for Messages/Responses, termination is the typed terminal event (`message_stop`; `response.completed/incomplete/failed`). The test-support Responses script does append `[DONE]` (`xai-grok-test-support/src/sse.rs:463`), so the tolerant decoder must skip it as an unknown non-terminal frame rather than require or reject it. Messages scripts do **not** append `[DONE]` (`sse.rs:74-125`).

**Response/body type:** the restored `MessagesRequestWrapper`/`CreateResponseWrapper` are what the `conversation_*` methods build (parent `:2101-2114, 2028-2042`), matching the shell comment at `crates/codegen/xai-grok-shell/src/sampling/types.rs:3-5`.

---

### 11. `crates/codegen/xai-grok-sampler/src/stream/decode.rs` (NEW) + `sse_decode.rs`

**Analog:** parent strict decoder (`client.rs:93-166`) plus the envelope-first sketch in `07-RESEARCH.md` (Pattern 2). No exact in-tree analog (new module).

**Required shape** (from RESEARCH; adapt names to repo style):

```rust
//! Pure, per-event tolerant decoders for Messages and Responses SSE data frames.
pub(crate) enum DecodedResponsesEvent {
    Event(rs::ResponseStreamEvent),
    UnknownOutputItem { item_id: Option<String>, output_index: Option<u32>, item: serde_json::Value },
    Skip { event_type: String, why: &'static str },
}

pub(crate) fn decode_responses_event(data: &str) -> Result<DecodedResponsesEvent> {
    let value: serde_json::Value = serde_json::from_str(data)?;          // malformed JSON stays fatal
    let event_type = value.get("type").and_then(serde_json::Value::as_str).unwrap_or_default();
    match event_type {
        "response.completed" | "response.incomplete" | "response.failed" => decode_terminal_responses_event(value),
        _ => match serde_json::from_value::<rs::ResponseStreamEvent>(value) {
            Ok(event) => Ok(DecodedResponsesEvent::Event(event)),
            Err(_) => Ok(DecodedResponsesEvent::Skip { event_type: event_type.to_owned(), why: "unknown or unmodelled non-terminal event" }),
        },
    }
}
```

Messages sibling: decode the envelope `type` first; known events go through `serde_json::from_value::<MessageStreamEvent>`; unknown non-terminal type -> `Skip`; unknown `content_block`/`delta` type -> `Skip` (the transform ignores deltas for an index with no `BlockState`).

Terminal Responses shadow: parse `response.output` as `Vec<Value>`, convert each item with `serde_json::from_value::<rs::OutputItem>` when possible, retain failures as raw JSON (`DecodedResponsesEvent::UnknownOutputItem` / the opaque `ConversationItem` variant), and always recover `usage`, `status`, `incomplete_details`, `error`. **Never fail the whole turn because one output item is unknown** (BACKEND-04 / P2).

**`tests/sse_decode.rs`** (new binary): table-driven stop mapping (all 12 `StopReason`s), unknown event skip, unknown item retention, terminal fallback preserves streamed text, parallel `item_id` identity, `[DONE]` skip, and the byte-boundary split property. Harness style: restored `stream/messages_tests.rs:1-150` (`nth`, `collect`, per-event constructors) for unit cases; `test_actor.rs` `MockServer` for end-to-end raw-body cases.

**Byte-boundary property (no analog):** serve a raw fixture from a loopback axum route as a `Body::from_stream` of 1-byte chunks (the harness pattern is `test_actor.rs:37-64`, which already spawns a `TcpListener` + `axum::serve`), and assert the decoded terminal response is identical for every chunking. The existing `request_query_and_headers.rs:13-36` shows the captured-request variant of the same pattern.

---

### 12. `crates/codegen/xai-grok-sampler/src/stream_classify.rs` (modify)

**Analog:** parent file (192 lines) vs current 42-line file. Restore these functions verbatim:
- `responses_event_has_content`, `output_item_is_tool_call` (exhaustive over `rs::OutputItem`), `responses_event_is_error`, `responses_event_is_end`, `responses_event_class`.
- `message_event_has_content`, `message_event_is_error`, `message_event_is_end`, `message_event_class`.
- Keep current `chat_chunk_has_content`/`chat_chunk_class` unchanged.

They feed `StreamSpanTiming::hold_until_first_content`; the parent signatures are `fn ...(event: &rs::ResponseStreamEvent) -> bool` and `pub(crate) fn responses_event_class(...) -> ItemClass`. Because decode only yields typed events, the classifier needs no tolerance of its own.

---

### 13. `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` (modify)

**Current single arm** (`request_task.rs:536-560`):

```rust
match client.api_backend() {
    ApiBackend::ChatCompletions => {
        let (raw, metadata) = match client.conversation_stream(request).await { Ok(p) => p, Err(e) => return AttemptOutcome::InitFailed { error: e } };
        let (teed, captured) = tee_errors(raw);
        let l2 = stream_chat_completions(teed, metadata, request_id.clone(), idle_timeout);
        drive_l2(l2, request_id, event_tx, cancel_token, captured, doom_check,
                 FailedResponseCapture::default(), output_observed, length_policy).await
    }
}
```

**Parent arms to restore** (`1eeb322d^:.../request_task.rs:559-600`): `Responses` calls `client.conversation_stream_responses` (3-tuple with doom-loop collector; `disarm_abort()` when `doom_check.is_none()`; `FailedResponseCapture::armed()` only when armed; `stream_responses_tracked`), `Messages` calls `client.conversation_stream_messages` and `stream_messages`.

**Divergence:** the parent Chat arm passed `None` for `doom_check`; the current arm passes `doom_check` (DeepSeek server-side doom-loop support added after the deletion). Keep the current Chat arm exactly and add the two new arms. Also restore the parent imports (`stream_messages`, `stream_responses_tracked`, `ApiBackend` usage).

---

### 14. `crates/codegen/xai-grok-sampler/src/attribution.rs` (modify)

Restore parent variants and `as_endpoint` arms (parent `:15-43`):

```rust
pub enum SamplingConsumer {
    ChatCompletionsStream,
    ChatCompletions,
    ResponsesStream,
    Responses,
    MessagesStream,
    Messages,
}
// as_endpoint: "responses_stream" | "responses" | "messages_stream" | "messages"
```

All 401 arms in the restored client methods call `record_401_attribution(SamplingConsumer::{Responses,ResponsesStream,Messages,MessagesStream}, sent_bearer.as_deref())` (parent `:1506-1511,1832-1838,1700-1704`). Keep the credential-tail contract (never the full key).

---

### 15. `stream/mod.rs` and sampler `lib.rs` (modify)

Parent `stream/mod.rs:1-15`:

```rust
//! Each backend has its own transform because the raw chunk types differ.
pub mod chat_completions;
pub mod collect;
pub mod messages;
pub mod responses;

pub use chat_completions::stream_chat_completions;
pub use collect::collect_response;
pub use messages::stream_messages;
pub use responses::stream_responses;
```

Parent `lib.rs:58`:

```rust
pub use stream::{collect_response, stream_chat_completions, stream_messages, stream_responses};
```

Keep the current doc comment edit ("dispatch lives in actor::request_task") if desired; only the module/re-export lines are required.

---

### 16. `crates/codegen/xai-grok-sampler/tests/test_actor.rs` (modify)

**Current harness (reuse, do not replace)** (`:1-140`): `MockServer::spawn(Router)` on a real `TcpListener`, `test_config(base_url, model)` (`:69-81`), `user_request` (`:83`), `sse_events_to_axum`, `text_chunk_event`, and `use xai_grok_test_support::{SseEvent, sse}`.

**Parent helpers to add** (parent `:1130-1134, 1348-1353`):

```rust
fn messages_config(base_url: String) -> SamplerConfig {
    let mut cfg = test_config(base_url, "messages-compatible-model");
    cfg.api_backend = ApiBackend::Messages;
    cfg
}
fn responses_config(base_url: String, doom_loop: Option<DoomLoopRecoveryPolicy>) -> SamplerConfig {
    let mut cfg = test_config(base_url, "test-model");
    cfg.api_backend = ApiBackend::Responses;
    cfg.doom_loop_recovery = doom_loop;
    cfg
}
```

**Parent tests to restore** (name -> parent line):
- `responses_invalid_image_strips_as_server_rejected` `:534`
- `messages_refusal_stream_completes_with_single_request` `:1139` (the refusal no-retry-storm regression; must be updated to expect `StopReason::Refusal`)
- `messages_empty_refusal_completes_without_retry` `:1185`
- `messages_unparseable_event_is_fatal_without_retry` `:1237` (note: under BACKEND-04, an **unknown event** is skipped, but **malformed JSON** stays fatal; keep the test and distinguish the two)
- `responses_doom_loop_signals_reach_completed_response` `:1358`
- `responses_confident_doom_loop_signal_resamples_once` `:1405`
- `responses_doom_loop_does_not_resample_after_output_when_retry_only_before_output` `:1506`
- Shared helpers `drain_until_terminal` `:1563`, `await_event_matching` `:1601`.

The current file's Chat tests stay untouched (BACKEND-06 success criterion 5: `chat_completions_wire` unchanged and green).

---

### 17. `crates/codegen/xai-grok-sampler/tests/messages_wire.rs` / `responses_wire.rs` (NEW)

**Analog:** `crates/codegen/xai-grok-sampler/tests/chat_completions_wire.rs` — same wiremock shape, raw-body asserts.

**Wiremock setup** (`chat_completions_wire.rs:32-67`, adapt path/headers):

```rust
use wiremock::matchers::{method, path, header};
use wiremock::{Mock, MockServer, ResponseTemplate};

let server = MockServer::start().await;
Mock::given(method("POST"))
    .and(path("/v1/messages"))
    .and(header("x-api-key", "test-key"))
    .and(header("anthropic-version", "2023-06-01"))
    .respond_with(
        ResponseTemplate::new(200)
            .insert_header("content-type", "text/event-stream")
            .set_body_raw(include_str!("fixtures/messages/text_and_tool.sse"), "text/event-stream"),
    )
    .mount(&server)
    .await;

let client = SamplingClient::new(SamplerConfig {
    api_key: Some("test-key".into()),
    base_url: format!("{}/v1", server.uri()),
    model: "claude-test".into(),
    max_completion_tokens: Some(8192),
    api_backend: ApiBackend::Messages,
    auth_scheme: AuthScheme::XApiKey,
    context_window: 200_000,
    ..Default::default()
}).expect("client constructs");
```

Collector pattern (`chat_completions_wire.rs:98-106`): `conversation_stream` -> `stream_messages`/`stream_responses` -> `collect_response`; then `server.received_requests().await` and assert JSON body bytes.

**Request-byte assertions required (BACKEND-06):**
- Messages: path `/v1/messages`; `x-api-key` present, `Authorization` absent; `anthropic-version` present; `max_tokens > 0`; top-level `system` (no system role message); `tool_use`/`tool_result` pairing, one result per id in the immediately following user message; flat `input_schema`; no `[DONE]` needed to terminate.
- Responses: path `/v1/responses`; `Authorization: Bearer`; `store: false`; `include` contains `reasoning.encrypted_content`; `instructions` carries the leading system run and is not duplicated in `input`; flat `{type:"function", name, description, parameters, strict}` tools; `function_call_output.call_id` matches the call; `reasoning.effort`.
- 429/5xx retry classification and a 3+ turn tool loop per backend, modeled on `chat_completions_wire.rs:151-200` (three requests, one per turn, replayed history asserted each turn).
- `reasoning_content` must **not** appear on Messages/Responses bodies (the DeepSeek backfill is Chat-only).

---

### 18. `crates/codegen/xai-grok-sampler/tests/fixtures/{messages,responses}/*.sse` (NEW)

No in-tree fixture directory exists (`tests/` currently holds only `.rs` files and `support/`). Required corpus (BACKEND-04/06, F1):
- messages: `text_and_tool.sse`, `thinking_signature.sse`, `parallel_tool_use.sse`, `refusal.sse`, `max_tokens.sse`, `context_window.sse`, `ping_and_unknown_event.sse`, `in_band_error.sse`.
- responses: `text_and_tool.sse`, `reasoning_encrypted.sse`, `parallel_function_calls.sse`, `refusal.sse`, `incomplete_max_output_tokens.sse`, `incomplete_content_filter.sse`, `unknown_output_item.sse`, `unknown_event.sse`, `ping.sse`, `failed.sse`.

Rules: store raw provider bytes copied from the docs (not serialized from Rust structs); include `event:` lines where the provider sends them; keep `[DONE]` in fixtures where the mock server emits it to prove it is skipped, not required.

---

### 19. Shell `session/helpers/session_compact.rs` (modify)

**Current Chat-only body** (`:470-587`) is the exact Chat arm of the parent match. **Parent structure to restore** (`1eeb322d^:...:471-800`):

```rust
let conversation_tool_choice = match tool_choice {
    CompactionToolChoice::Auto => ConversationToolChoice::Auto,
    CompactionToolChoice::None => ConversationToolChoice::None,
};

let output = match sampling_config.api_backend {
    ApiBackend::ChatCompletions => { /* current body, lines 470-587, unchanged */ }
    ApiBackend::Responses => {
        let request = ConversationRequest {
            items: chat_history,
            tool_choice: (!tools.is_empty()).then_some(conversation_tool_choice),
            tools,
            hosted_tools,
            model: Some(sampling_config.model.to_owned()),
            temperature: Some(1.0),
            reasoning_effort: sampling_config.reasoning_effort,
            x_grok_conv_id: Some(session_id.to_string()),
            x_grok_req_id: Some(format!("xai-compact-{}", uuid::Uuid::new_v4())),
            x_grok_session_id: Some(session_id.to_string()),
            x_grok_agent_id: Some(xai_grok_telemetry::id::agent_id()),
            ..Default::default()
        };
        let stream_result = await_unless_cancelled(cancel, client.conversation_stream_responses(request)).await?;
        let mut stream = match stream_result { Ok((s, _metadata, _doom_loop)) => s, Err(e) => return Err(classify_sampling_error(e)) };
        // accumulate TextDelta; ResponseIncomplete(reason) -> stop_reason + truncated = true;
        // ResponseFailed/ResponseError -> classify_response_event_error(code, message) (retryable vs fatal)
    }
    ApiBackend::Messages => {
        // same request shape; conversation_stream_messages(request); accumulate ContentBlockDelta::TextDelta;
        // MessageDelta.stop_reason -> sr.wire_str(); truncated = MaxTokens | ModelContextWindowExceeded
    }
};
```

**Divergences:**
- The parent Responses arm treats *any* incomplete reason as truncated with `stop_reason = reason`; keep behavior but classify `content_filter` as non-retryable (it is a deterministic refusal, not a transient truncation) — mirror `classify_response_event_error` semantics.
- Messages `truncated` set must use the Messages wire enum (`MaxTokens | ModelContextWindowExceeded`), as parent `:780-784`; do not use the neutral enum here.
- `hosted_tools` is moved in the Chat arm today; the match must move it only where used or clone it, or the other arms won't compile.
- Keep `apply_length_policy`/stream collection out of this function; compaction reads raw wire events by design.

**Test files:** `session_compact_reasoning_effort_tests.rs` (parent version exercises all three backends), `session_compact_large_body_tests.rs`, `session_compact_reasoning_compaction_regression_tests.rs` (optional Responses restore). Use the current test module wiring at `:603-615`; the restored tests compile against the same helpers.

---

### 20. Shell neutralized leftovers (modify)

**`side_call.rs`** — current (`:91-97`) returns false unconditionally; parent (`:91-99`):

```rust
pub(super) fn should_strip_side_call_reasoning(
    backend: crate::sampling::ApiBackend,
    reasoning_effort: Option<xai_grok_sampling_types::ReasoningEffort>,
) -> bool {
    matches!(backend, crate::sampling::ApiBackend::Messages)
        && reasoning_effort.and_then(|effort| effort.to_messages_api()).is_none()
}
```

The call site at `prepare_side_call` (parent `:148`) already passes the client backend and effort; restore the predicate only.

**`compaction.rs`** — two flags:
- `:253-255` current `let strips = false;` -> parent `:254-256`:
  ```rust
  let strips = sampling_cfg.as_ref().is_some_and(|c| c.api_backend == ApiBackend::Messages);
  ```
- `:953-954` current `let summary_strips_reasoning = false;` -> parent `:955-957`:
  ```rust
  let summary_strips_reasoning = sampling_config.as_ref().is_some_and(|c| c.api_backend == ApiBackend::Messages);
  ```
  Restore the `use xai_grok_sampling_types::ApiBackend` import (parent `:32`).

**`sampler_turn.rs`** — current (`:446-450`) discards the config and returns false; parent (`:446-453`):

```rust
pub(crate) async fn mcp_file_forms_hidden(&self) -> bool {
    self.chat_state_handle
        .get_sampling_config()
        .await
        .is_some_and(|config| config.api_backend == xai_grok_sampling_types::ApiBackend::Messages)
}
```

---

### 21. Shell `agent/config.rs` (modify)

**Messages default auth (BACKEND-02).** Current `ModelInfo::from_config` collapses `entry.auth_scheme.unwrap_or_default()` at `:3463` (and `ModelEntryConfig::from_config_entry` at `:3588` exists for another path). Resolve **before** the collapse:

```rust
auth_scheme: entry.auth_scheme.unwrap_or_else(|| match entry.api_backend {
    ApiBackend::Messages => AuthScheme::XApiKey,
    _ => AuthScheme::default(),
}),
```

Mirror the same rule at the other collapse sites if a model can be built through `ModelEntryConfig::from_config_entry` / `sampling_config_for_model` (`:4292-4360` builds from `credentials.auth_scheme`; if credentials are resolved from `ModelInfo`, one fix at `from_config` covers it — verify with the config test below). Add a test in `agent/config_tests.rs` (or the nearest `#[cfg(test)] mod tests`) asserting a `[model.*]` entry with `api_backend = "messages"` and no `auth_scheme` yields `AuthScheme::XApiKey`.

**Messages reasoning-effort auto-enable.** Parent's per-model override merge had (`1eeb322d^:...:3373-3379`):

```rust
if let Some(v) = self.supports_reasoning_effort {
    entry.info.supports_reasoning_effort = v;
} else if !entry.info.supports_reasoning_effort
    && matches!(entry.info.api_backend, ApiBackend::Messages)
{
    entry.info.supports_reasoning_effort = true;
}
```

Current `ModelEntryConfig` merge lacks the `else if`; restore it so Messages models expose effort in the UI (BACKEND-02 sends `output_config.effort`).

**Do not restore** `response_include_extensions`' xAI body (`1eeb322d^:...:4406-4418`). Keep HEAD's empty implementation (`:4285-4291`); `is_trusted_cli_chat_proxy_url` no longer exists.

**Keep** `session_summary::direct_session_title_sampling_config` hardcoded to `ApiBackend::ChatCompletions` (`session/helpers/session_summary.rs:74`) — first-party direct route, not a session provider.

---

### 22. Shell `session/acp_session_impl/turn.rs` (modify)

**Analog:** current stop handling. Current `turn_refused` (`:3384-3385`):

```rust
let turn_refused =
    stop_reason == Some(xai_grok_sampling_types::StopReason::ContentFilter);
```

**Diverge:**
- `turn_refused` -> `stop_reason.is_some_and(xai_grok_sampling_types::StopReason::is_refusal)` (covers `ContentFilter` and `Refusal`).
- `CompletedStop` selection (`:3619-3625`) -> `if turn_refused { Refusal(...) } else if stop_reason.is_some_and(StopReason::is_truncation) || salvage.is_truncated() { MaxTokens } else { EndTurn }` so `ContextWindowExceeded`/`Incomplete` report truncation.
- `Length`-specific gates (`:3388-3390, 3452-3454, 3474-3476`) either stay `Length` (salvage semantics remain `LengthPolicy`-driven) or widen to `is_truncation()` consistently; the planner must pick one and keep `salvage.is_truncated()` as the single source for `CompletedStop::MaxTokens`. Recommendation: widen the `CompletedStop` gate only; leave the schema-continuation gate on `Length`, matching `LengthPolicy`.
- `request_task.rs:654-658` `content_filtered` must become `response.stop_reason.is_some_and(StopReason::is_refusal)` so a Messages `refusal` is not treated as an empty retryable response.

`CompletedStop` (`session/acp_session_impl/types.rs:84-91`) and its ACP mapping (`turn.rs:1653-1657`) need no new variants; `Pause`/`Incomplete` map to `EndTurn` unless the planner chooses otherwise (document the choice).

---

### 23. Shell `tests/test_non_chat_backends.rs` (NEW)

**Analog:** `tests/test_image_strip_recovery.rs` (ACP end-to-end) and `tests/acp_harness/mod.rs`.

**Harness entry point** (`acp_harness/mod.rs:368-417`):

```rust
pub fn run_agent_test<F, Fut>(body: F) { run_agent_test_with_models(vec![MockModelEntry::new("test-model")], body) }

pub fn run_agent_test_with_models<F, Fut>(models: Vec<MockModelEntry>, body: F)
where F: FnOnce(PathBuf, Rc<MockInferenceServer>) -> Fut, Fut: Future<Output = ()> {
    let _env_guard = hold_global_env();
    xai_grok_extra_ca::ensure_default_crypto_provider();
    let mock_rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build()...;
    let server = Rc::new(mock_rt.block_on(MockInferenceServer::start_with_models(models))...);
    let grok_home = tempfile::TempDir::new()...; let workdir = tempfile::TempDir::new()...;
    set_test_env(grok_home.path(), &server.url());
    ...
}
```

**Backend catalog entry** (`xai-grok-test-support/src/mock_server.rs:84-87`):

```rust
pub fn with_api_backend(mut self, api_backend: impl Into<String>) -> Self {
    self.api_backend = Some(api_backend.into());
    self
}
```

Use `run_agent_test_with_models(vec![MockModelEntry::new("test-model").with_api_backend("messages")], ...)` (and `"responses"`), `connect_and_auth`, `prompt_turn` (`acp_harness/mod.rs:304`), and `ScriptedResponse`/`server.enqueue_response` as in `test_image_strip_recovery.rs:76-90`. The mock serves all three endpoints (`inference_route.rs:221-233`) with `messages_stop_reason` configurable in fallback settings.

**Coverage (BACKEND-07):** a 3+ turn tool loop on Messages and on Responses; compaction on each; title refresh, recap, turn-summary, prompt-suggestion side calls. Enable the side-call gates in the test env (`turn_summary` and `[ui].prompt_suggestions`); the harness sets `DEEPSEEK_BUILD_TURN_SUMMARY=false` by default. Assert the mock server saw requests on `/v1/messages` or `/v1/responses` (not `/v1/chat/completions`) for both the main turn and the side call.

---

### 24. Exhaustive `ConversationItem` match consumers (only if the opaque variant is added)

**Analog:** current arms, e.g. `xai-chat-state/src/image_budget.rs:82-85` and `xai-grok-shell/src/sampling/conversation.rs:25-42`:

```rust
ConversationItem::System(_)
| ConversationItem::Assistant(_)
| ConversationItem::BackendToolCall(_)
| ConversationItem::Reasoning(_) => 0,   // add | ConversationItem::OpaqueOutputItem { .. } => 0
```

Add the no-op/ignore arm at every match listed in Wave 3. Persistence (`xai-grok-shell/src/session/storage/jsonl` and `xai-chat-state/src/persistence.rs`) serializes the enum, so the opaque item persists with its tag; the session replay path must send it back only to the producing backend (the converter for the other backend must drop it; add both behaviors in the same plan that introduces the variant).

---

## Shared Patterns

### S1. Backend dispatch lives in exactly two places

`crates/codegen/xai-grok-sampler/src/actor/request_task.rs:539-560` (L2 transform selection) and `crates/codegen/xai-grok-sampler/src/client.rs:1251-1258` (`conversation_collect_with_idle_timeout`). Parent dispatch to restore (client `:2168-2186`):

```rust
let result = match self.api_backend() {
    ApiBackend::ChatCompletions => {
        let (raw, meta) = self.conversation_stream(request).await?;
        crate::stream::collect_response(crate::stream::stream_chat_completions(raw, meta, request_id, idle_timeout)).await
    }
    ApiBackend::Responses => {
        let (raw, meta, doom_loop) = self.conversation_stream_responses(request).await?;
        crate::stream::collect_response(crate::stream::stream_responses(raw, meta, request_id, idle_timeout, doom_loop)).await
    }
    ApiBackend::Messages => {
        let (raw, meta) = self.conversation_stream_messages(request).await?;
        crate::stream::collect_response(crate::stream::stream_messages(raw, meta, request_id, idle_timeout)).await
    }
};
```

Adding these arms makes every side call that goes through `conversation_collect` dispatch correctly (title/recap/turn-summary/prompt-suggestion). Do not add backend logic to `xai-chat-state` or the converters' callers.

### S2. Auth and credential handling

Source: `client.rs:427-466` (header construction), `:635-692` (`post`), `:704-717` (credential fragment), `attribution.rs`.

- `AuthScheme::XApiKey` -> `x-api-key`; `AuthScheme::Bearer` -> `Authorization: Bearer`. Messages defaults to `XApiKey` at model resolution; Responses defaults to Bearer.
- Never log a header value: `log_request_headers` redacts through `is_sensitive_header` (parent `:815-822`); reuse it for the new endpoints.
- Every 401 arm calls `record_401_attribution` with a `SamplingConsumer`; the returned error is `auth_rejected(...)` with the sent fragment only.
- Tests assert `x-api-key` present and `Authorization` absent for Messages, and the reverse for Responses (`chat_completions_wire.rs`-style request capture).

### S3. Token usage invariants

Source: `conversation.rs:769-786` (`TokenUsage`), Messages parent `stream/messages.rs:507-524`, Responses parent `stream/responses.rs:615-630`.

- `prompt_tokens` is always the FULL prompt: Messages `input + cache_read + cache_creation`; Responses `input_tokens` (already includes cached).
- `cached_prompt_tokens` is the cache-hit subset only; never subtract.
- `cache_creation_prompt_tokens` is Messages-only (0 elsewhere).
- A `message_start` value is preserved when a later `message_delta` omits the field (Messages parent `:450-460`).
- Test: pure cache hit with zero uncached still emits usage (parent `messages_tests.rs:935`).

### S4. SSE termination and error placement

- Chat: `data: [DONE]` terminates; `try_parse_stream_error` before typed parse (`client.rs:1124-1164`).
- Messages: named events, terminal `message_stop`; `error` may arrive after HTTP 200 (parent `stream/messages.rs:471-487`); `ping` is liveness only; no `[DONE]` requirement.
- Responses: terminal `response.completed | response.incomplete | response.failed`; `response.error` and transport errors become `SamplingEvent::Failed`; the test-support script appends `[DONE]`, which must be skipped.
- Every L2 stream yields exactly one terminal event; idle timeout emits `Failed(IdleTimeout)` (Chat `stream/chat_completions.rs:107-131` is the in-tree template).

### S5. Wire tests use raw bytes, not typed round-trips

Source: `tests/chat_completions_wire.rs:32-106`.

- `wiremock` for per-request behavior (path/header/body asserts + scripted raw SSE body via `set_body_raw`).
- axum `MockServer` (`tests/test_actor.rs:37-64`) for stateful multi-turn retry/streaming behavior.
- `xai-grok-test-support::{sse, tool_call_turn, MockInferenceServer}` for happy-path SSE and parallel tool-call generators; `MockModelEntry::with_api_backend` for the shell catalog.
- Test env: explicit `SamplerConfig.api_key`; never read ambient `ANTHROPIC_API_KEY`/`OPENAI_API_KEY` (Pitfall P6). Wire tests own a dedicated binary and call `support::pin_env()` where pool env matters (`tests/support/mod.rs:13-21`).

### S6. Restore-order constraints

- `conversation/test_support.rs` compiles only after `build_messages_request` exists (it calls it).
- `conversation/messages_tests.rs` and `responses_tests.rs` require the converters and `test_support`; wire them in the same change.
- `stream/messages_tests.rs` and the inline `responses.rs` tests require the neutral `StopReason` extension if the tests are updated for the new mapping; land `StopReason` first (Wave 1).
- `client.rs` and `stream/*` are one lane: no parallel writers (`parallelization: false`).
- `scripts/test-gate.expected` is a generated artifact; refresh only on a fully green run (`--refresh-expected`).

### S7. Egress and branding invariants

- No new outbound host: all tests use loopback (`wiremock`/axum); production still contacts only the configured provider base URL.
- `scripts/check-egress.sh --strict` and `scripts/key-leak-check.sh` must stay green.
- New user-visible error text should go through existing helpers (`user_facing_api_error_message`, `status_user_message`); internal `xai-grok-*` crate names stay (D2).
- No dependency changes: every crate used is already in `Cargo.lock` (`wiremock 0.6.5`, `axum 0.8.6`, `async-openai 0.33.1 @ 95b52eb`, `eventsource-stream 0.2.3`, `base64`); `assert_matches` is already a dev-dependency of sampling-types.

---

## Divergence Register

The five adaptation seams; each restored file must be diffed against its parent for these.

| # | Seam | Parent behavior | Required Phase 7 behavior | Files |
|---|---|---|---|---|
| 1 | `ApiBackend` variants/wrappers | three variants; wrappers present | same (restore); keep current `model_routing` field | `types.rs`, `lib.rs`, `client.rs` |
| 2 | `StopReason` + precedence | 4 variants; Messages: Length > ToolCalls > Refusal; Responses: ToolCalls > Incomplete | 12 variants + `is_truncation`/`is_refusal`; truncation/filter/incomplete beats tool intent; refusal/filter drops calls; `raw_stop_reason` retained | `conversation.rs`, `stream/messages.rs`, `stream/responses.rs`, `client.rs`, `turn.rs`, `request_task.rs` |
| 3 | Tolerant decoding | strict typed parse; unknown event kills the turn; Responses terminal parse fails on unknown item | envelope-first; skip unknown non-terminal; retain unknown output items raw; terminal parse preserves streamed content; `[DONE]` optional outside Chat | `stream/decode.rs` (new), `client.rs`, `stream/{messages,responses}.rs` |
| 4 | `anthropic-version` + default Messages auth | no version header; auth scheme explicit | compiled default `2023-06-01` before `extra_headers` (config wins); Messages auth defaults to `XApiKey` when unset; omit `temperature`/`top_p`/`top_k` for `>= 2026-10-21`; conservative `max_tokens` fallback (8192) + validation | `client.rs`, shell `agent/config.rs` |
| 5 | Shell neutralized flags + compaction arms | per-backend arms and Messages checks active | restore all (side_call, two compaction flags, `mcp_file_forms_hidden`, compaction arms, Messages reasoning-effort auto-enable); keep `response_include_extensions` empty and `session_summary` on Chat | shell files in Wave 5 |

Additional pinned divergences discovered in this map, not in the five seams:
- `request_task.rs` current Chat arm passes `doom_check` (parent passed `None`) — keep current.
- `client.rs` `ClientDefaults` has `model_routing` (parent literal lacks it) — carry it in restored struct/method literals.
- `restrict_deepseek_headers` (current `client.rs:203-219`) only rewrites `api.deepseek.com`; restored third-party paths are unaffected — keep.
- `conversation/test_support.rs` is 5-helpers-at-HEAD, not fully deleted — add 7, keep 5.
- `stream_classify.rs` current 42-line version is Chat-only — restore the backend classifiers, keep `chat_chunk_class`.
- `xai-grok-shell/src/sampling/types.rs:3-5` comment expects the wrappers in `sampling-types::types` — restoring them is required for that comment to remain true.

---

## No Analog Found

| File | Role | Data Flow | Reason |
|---|---|---|---|
| `crates/codegen/xai-grok-sampler/tests/fixtures/messages/*.sse` | test fixture | streaming | No fixture directory exists under `crates/codegen/xai-grok-sampler/tests/`; the corpus must be copied from official provider docs (RAW bytes). Use `chat_completions_wire.rs:32-44` for how `set_body_raw`/`include_str!` plug a fixture into wiremock. |
| `crates/codegen/xai-grok-sampler/tests/fixtures/responses/*.sse` | test fixture | streaming | Same; parent tests built events from Rust structs (the F1 pitfall). |
| Byte-boundary split property (inside `tests/sse_decode.rs`) | property test | streaming | No property/fuzz harness exists. Implement with a loopback axum route streaming 1-byte chunks (`test_actor.rs:37-64` skeleton) over each fixture. |

New test binaries `messages_wire.rs`, `responses_wire.rs`, `sse_decode.rs`, and `test_non_chat_backends.rs` are marked role-match above: their *content* is new, but their harness structure is directly copyable from `chat_completions_wire.rs`, `test_actor.rs`, restored `messages_tests.rs`, and `acp_harness/mod.rs` respectively.

## Metadata

**Analog search scope:** `crates/codegen/xai-grok-sampling-types/src`, `crates/codegen/xai-grok-sampler/{src,tests}`, `crates/codegen/xai-grok-shell/{src,tests}`, `crates/codegen/xai-grok-test-support/src`, `crates/codegen/xai-chat-state/src`, plus git objects at `1eeb322d^`.
**Files scanned:** 60+ (18 current files read in full/targeted; 14 parent blobs read at targeted ranges; all analog paths git-tracked).
**Pattern extraction date:** 2026-12-11.
**Planner notes:** the open decisions that must be locked before Plan 07-03 are recorded in `07-RESEARCH.md` "Open Questions" (anthropic-version default, Messages `max_tokens` fallback, opaque-item retention, `instructions` folding, tool-JSON failure semantics, `pause_turn` semantics). This map assumes the research recommendations: `2023-06-01`, 8192 fallback, opaque `ConversationItem` variant, leading-System-only `instructions`, fail the turn on unparseable tool JSON, and no auto-continue on `Pause`.
