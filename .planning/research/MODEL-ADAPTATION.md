# Model Adaptation Reference

**Project:** `open-build` (v0.2.0 milestone, branch `open-build`)
**Researched:** 2026-12-11
**Scope:** model-adaptive prompting, reasoning round-trip, tool calling, prompt caching, context/output limits, sampling, stop reasons, and a capability schema for the provider registry.
**Families covered:** DeepSeek (V3/V4 reasoning variants), Anthropic Claude, OpenAI GPT-5/6 (Responses and Chat Completions), Google Gemini (generateContent and the newer Interactions API).

## 0. How to read this document

| Tag | Meaning | Confidence |
|-----|---------|------------|
| **[DS-*] [AN-*] [OA-*] [GE-*]** | A direct statement or example from the provider's official documentation, quoted or closely paraphrased. Source URL in §15. | HIGH |
| **[CODE]** | Verified in this repository at the cited path. | HIGH (for this tree) |
| **[AZURE]** | Official Microsoft/Azure documentation describing the same model family on Azure; not the provider's own first-party endpoint. | MEDIUM |
| **[COMMUNITY]** | Practitioner reports, mirrored docs, or SDK behavior not stated in first-party documentation. | LOW to MEDIUM |
| **[DESIGN]** | A recommendation synthesized from the verified facts; not a provider claim. | n/a |

Two cautions before using the limits:

1. Provider lineups move faster than this tree. The live docs at research time name Claude 5.5, GPT-6, Gemini 4, and DeepSeek V4.1. The tree's catalog names `deepseek-v4-pro` / `deepseek-flash` and a single `ChatCompletions` backend. Treat every model ID, context size, and price below as **data to put in the registry**, never as a compile-time constant.
2. "Official documentation" is not uniform across families. DeepSeek documents only a small subset of tool-calling behavior (parallel calls and `tool_choice` interactions are thin). Anthropic documents its thinking and cache rules in exceptional detail. OpenAI and Gemini document the most, but their docs now describe newer model generations than the tree targets.

---

## 1. Executive conclusions

1. **Reasoning is a provider object, not a string.** DeepSeek is the outlier: a plain `reasoning_content` string on the assistant message. Anthropic returns signed `thinking` blocks plus `redacted_thinking`; OpenAI returns opaque `reasoning` items with optional `encrypted_content`; Gemini returns thought parts with `thoughtSignature`. The current internal `ConversationItem::Reasoning` wraps the OpenAI Responses type `rs::ReasoningItem` [CODE], so the model is OpenAI-shaped today. Generalize it before adding Anthropic or Gemini, or every adapter will special-case it.
2. **Cache control is adapter-owned.** DeepSeek has automatic disk prefix caching with no request markers [DS-CACHE]. Anthropic uses explicit `cache_control` breakpoints, maximum four [AN-CACHE]. OpenAI has automatic caching plus optional explicit breakpoints on GPT-5.6+ [OA-CACHE]. Gemini has implicit caching by default and explicit `cachedContents` resources only on Gemini 3/2.5 `generateContent` [GE-CACHE]. A single `prompt_cache_key` or a single `cache_control` field cannot express all four.
3. **Sampling controls must be capability-gated, not best-effort.** Anthropic's current API rejects non-default `temperature`/`top_p`/`top_k` with 400, and API version `2026-10-21` rejects any value on every model [AN-THINK]. OpenAI GPT-5.2+ accepts temperature/top_p only when reasoning effort is `none` [OA-5.2]. DeepSeek ignores temperature and penalties in thinking mode [DS-API]. Gemini silently ignores temperature/topP/topK on Gemini 3.6 Flash and newer [GE-API].
4. **The prompt must become shared core plus family block.** The current `<deepseek_model>` section mixes DeepSeek cache, thinking, parallel-tool, verification, and context guidance into one global prompt [CODE: `crates/codegen/xai-grok-agent/templates/prompt.md`]. Cache and thinking paragraphs are false or misleading for other families; verification and communication guidance are portable.
5. **Stop reasons and usage need new normalized variants.** Anthropic adds `pause_turn`, `refusal`, and `model_context_window_exceeded` [AN-STOP]; OpenAI adds `incomplete_details.reason` [OA-REASON]; Gemini adds `MISSING_THOUGHT_SIGNATURE` and `MALFORMED_FUNCTION_CALL` [GE-API]; DeepSeek adds `insufficient_system_resource` and `aborted` [DS-API]. Collapsing all of these into `Length` loses the distinction between retry, compact, and surface.
6. **Pricing and routing are still DeepSeek-hardcoded.** `PricingTable::for_model` falls back to DeepSeek V4 Pro rates for any unknown model [CODE: `crates/codegen/xai-grok-status-line/src/pricing.rs`], and `ModelRoutingConfig` defaults to `deepseek-flash` / `deepseek-v4-pro` [CODE: `crates/codegen/xai-grok-sampler/src/model_routing.rs`]. Multi-provider makes both silently wrong; fix them in the same phase as the registry.
7. **Limits are per-model data, not family constants.** Current first-party figures: DeepSeek 1M context / 384K output [DS-PRICE]; Anthropic 1M context / 128K output on current models, 200K/64K on older ones [AN-MODELS]; OpenAI GPT-6 flagships 1.05M / 128K [OA-MODELS]; Gemini 4 1M / 64K-1M, Gemini 3.8 Flash 1,048,576 / 65,536 [GE-MODELS]. A family default is only a fallback for unknown model IDs.
8. **Tool-result placement is the highest-risk wire difference.** Anthropic requires `tool_result` blocks in a user message, before any text, one per `tool_use`, immediately after the assistant turn [AN-HANDLE]. OpenAI Responses requires `function_call_output` items with matching `call_id` [OA-TOOLS]. Gemini requires all parallel `functionResponse` parts together in one turn [GE-FC]. DeepSeek requires one `tool` message per call, immediately after the assistant message [DS-TOOLS].
9. **Reasoning replay rules differ; default to byte-exact preservation.** DeepSeek requires all prior `reasoning_content` when `tools` is present, including turns with no tool call [DS-THINK]. Anthropic requires thinking blocks within a tool-use turn, complete and unmodified, including `redacted_thinking` [AN-THINK]. OpenAI requires reasoning items to accompany tool outputs when state is not stored server-side [OA-REASON]. Gemini requires thought signatures with function results [GE-FC]. The safe default for every adapter is "store and replay the provider's opaque payload verbatim."
10. **Cache layout discipline is universal even though the mechanism is not:** stable tools, then stable system/instructions, then append-only messages. Every provider's cache is prefix-based and breaks on reordering, editing earlier turns, or changing reasoning configuration [DS-CACHE][AN-CACHE][OA-CACHE][GE-CACHE].

---

## 2. Current harness assumptions and where they break

| Current behavior | Location | Assumption it encodes | Multi-provider consequence |
|---|---|---|---|
| `ChatCompletionRequest.thinking: Option<ThinkingConfig>` sends `{"thinking":{"type":"enabled|disabled"}}` | `xai-grok-sampling-types/src/types.rs`, `conversation/chat_completions.rs` | Every model speaks DeepSeek's thinking switch | Anthropic uses `thinking` objects with different shapes; OpenAI uses `reasoning`; Gemini uses `thinkingConfig` |
| `reasoning_effort` maps `None` to thinking-off and every other level to thinking-on | `conversation/chat_completions.rs` | Effort and thinking are one axis | Anthropic separates mode (adaptive/enabled/disabled) from `output_config.effort`; OpenAI effort is a depth level, not an on/off switch; Gemini uses `thinkingLevel` or `thinkingBudget` |
| `conversation_to_chat_messages` folds `Reasoning` siblings into the next assistant's `reasoning_content` and backfills `REASONING_PLACEHOLDER` | `conversation/chat_completions.rs` | Reasoning is a plain string that can be synthesized | Anthropic signature and `redacted_thinking` data cannot be synthesized; OpenAI `reasoning` items have IDs and encrypted payloads; Gemini thought parts carry signatures |
| `ConversationItem::Reasoning(rs::ReasoningItem)` | `xai-grok-sampling-types/src/conversation.rs` | The internal reasoning representation is an OpenAI Responses type | Anthropic thinking blocks and Gemini thought parts do not fit; a provider-neutral type plus an opaque payload is needed |
| `ConversationToolChoice::Required` / `Function` are downgraded to `auto` whenever thinking is enabled | `conversation/chat_completions.rs` | Forced tool choice never works with thinking | True for DeepSeek manual thinking; Anthropic adaptive thinking allows forced choice on some models but rejects it on Claude Opus 5.5/Sonnet 5.5 and Fable/Mythos 5.1/5.2; Gemini supports `ANY` |
| Typographic-quote repair for tool-call JSON | `xai-grok-sampler/src/stream/chat_completions.rs` | DeepSeek occasionally emits curly quotes inside tool-call JSON | Keep as a DeepSeek-family quirk; applying it to all providers can hide malformed output. It is undocumented by DeepSeek [COMMUNITY/OBSERVED] |
| `TokenUsage` with `prompt_tokens`, `cached_prompt_tokens`, `cache_creation_prompt_tokens` | `xai-grok-sampling-types/src/conversation.rs` | A cache read/write split covers all providers | Good foundation. Add OpenAI `cache_write_tokens` mapping and Gemini `thoughtsTokenCount`; keep the "prompt_tokens is the full prompt" invariant |
| `PromptTokensDetails.cached_tokens` | `xai-grok-sampling-types/src/types.rs` | OpenAI/DeepSeek usage shape | Anthropic reports `cache_read_input_tokens` / `cache_creation_input_tokens`; Gemini reports `cachedContentTokenCount`; adapters must normalize |
| Catalog fields `model_family`, `api_backend`, `context_window`, `max_completion_tokens`, `reasoning_efforts`, `auto_compact_threshold_percent` | `xai-grok-shell/src/agent/config.rs`, `xai-grok-models/default_models.json` | A model entry can describe a DeepSeek model | Good base. Missing cache, tool, stop-reason, sampling, and prompt-layout capabilities |
| `PricingTable::for_model` falls back to DeepSeek V4 Pro rates for an unknown model | `xai-grok-status-line/src/pricing.rs` | Every model is priced like DeepSeek | Any Anthropic/OpenAI/Gemini model without an override shows a wrong cost estimate. Return `None` and label "unpriced" instead |
| `ModelRoutingConfig` defaults `flash_model` / `pro_model` to DeepSeek IDs and maps `ReasoningEffort::None` to DeepSeek thinking-off | `xai-grok-sampler/src/model_routing.rs` | Routing targets are DeepSeek models | After a provider switch, routing either fails or sends a DeepSeek model ID to another host. Routing targets must be registry entries |
| `<deepseek_model>` block in the global prompt | `xai-grok-agent/templates/prompt.md` | One model family is the product | Must become a family-conditional block; the cache claim ("128-token granularity") is not a DeepSeek-documented fact (see §3.4) |
| `ApiBackend` has exactly one variant, `ChatCompletions` | `xai-grok-sampling-types/src/types.rs` | One wire protocol | Milestone adds Messages and Responses; Gemini needs `generateContent`; the enum and the request conversion path both need variants |

---

## 3. DeepSeek (V3 / V4, reasoning variants)

### 3.1 Models and surfaces

The live docs name two models; older names still route to them [DS-PRICE]. Both support non-thinking and thinking mode; thinking is the default [DS-PRICE].

| Model | Underlying snapshot named in docs | Context | Max output | Thinking | Notes |
|---|---|---|---|---|---|
| `deepseek-flash` (catalog default) | DeepSeek-V4.1-Flash-1017 | 1,000,000 | 384,000 | On by default, effort default `high` | Non-thinking mode available; FIM completion non-thinking only |
| `deepseek-v4-pro` | DeepSeek-V4-Pro-0813 | 1,000,000 | 384,000 | On by default, effort default `high` | Non-thinking mode available; FIM non-thinking only |
| `deepseek-v4-flash` | alias | same | same | same | Hidden legacy alias in the tree's catalog [CODE] |
| Older Flash / Flash-Vision names | route to V4.1 Flash | same | same | same | Billed at Flash rates [DS-PRICE] |

DeepSeek-V3.2 introduced tool use in thinking mode; the V4 models continue it [DS-TOOLS]. The wire surface is OpenAI-compatible Chat Completions. DeepSeek also documents Responses and Messages-compatible APIs, but the current product path is Chat Completions [CODE: `ApiBackend::ChatCompletions`].

### 3.2 Reasoning / thinking

| Question | Verified behavior | Source |
|---|---|---|
| Where does reasoning surface? | `choices[0].message.reasoning_content`, at the same level as `content`. Streaming: `choices[0].delta.reasoning_content`. | [DS-THINK] |
| Is it visible? | Yes. DeepSeek returns the reasoning text; it is not a summary or an opaque token. | [DS-THINK] |
| Must it be round-tripped? | **With `tools`:** yes, all prior turns' `reasoning_content` must be fully passed back, including turns where no tool call was made. Omission causes a 400. **Without `tools`:** no; if sent it is ignored and not concatenated. | [DS-THINK] |
| How is thinking enabled/disabled? | `thinking: {"type":"enabled"|"disabled"}`. Supplied `thinking` takes precedence over `reasoning_effort`. If both omitted, thinking is enabled. | [DS-API] |
| How is effort controlled? | `reasoning_effort: none|low|high|max`. `none` disables thinking; other values enable it; default `high`. Aliases: `minimal`→`low`, `medium`/`xhigh`→`high`. | [DS-API][DS-THINK] |
| Does reasoning count toward output? | Yes; `completion_tokens` includes reasoning, and `completion_tokens_details.reasoning_tokens` reports the reasoning subset. | [DS-API] |
| Default `max_tokens` | 8K non-thinking, 64K thinking, 128K when `reasoning_effort: max`. Range 1..384K (393,216). | [DS-API] |
| Sampling in thinking mode | `temperature` has no effect; penalties have no effect. `top_p` behavior is model- and mode-specific (see §3.5). | [DS-API] |

**Adapter rule.** DeepSeek is the only family where a *string* is the complete reasoning payload. Keep the existing fold and placeholder behavior, but make it a DeepSeek adapter method, not a global conversion. The placeholder (`"(reasoning content omitted)"`) exists because older sessions and non-thinking turns may lack a trace; it is a DeepSeek-wire requirement, not a universal one [CODE].

### 3.3 Tool calling

| Question | Verified behavior | Source |
|---|---|---|
| Tool schema | OpenAI-compatible: `tools[] = {type:"function", function:{name, description, parameters}}`. | [DS-TOOLS] |
| Response shape | `choices[0].message.tool_calls[]` with `id`, `type`, `function.name`, `function.arguments` (JSON string). | [DS-TOOLS] |
| Result shape | One `role:"tool"` message per call, with matching `tool_call_id`, immediately after the assistant message. The API validates pairing and rejects duplicate IDs. | [DS-TOOLS] |
| Parallel calls | Not documented as a switch. The required history shape implies multiple calls may appear: one tool message per call, matching IDs. No `disable_parallel_tool_use` parameter is documented. | [DS-TOOLS] |
| `tool_choice` | `none` (default when no tools), `auto` (default with tools), `required`, or a named function. In thinking mode, `required` and named choices are **not supported** and return 400; disable thinking first. `none` disables tool calling even when `tools` is present. With web tools declared, `required` is treated as `auto`. | [DS-API] |
| Strict mode | Beta, on `https://api.deepseek.com/beta`. Every function must set `strict: true`; the server validates the schema. All object properties must be `required`; `additionalProperties` must be `false`. Supported types: object, string, number, integer, boolean, array, enum, `anyOf`. `minLength`, `maxLength`, `minItems`, `maxItems` are unsupported. Works in thinking and non-thinking modes. | [DS-TOOLS] |
| Deferred tool loading | Chat Completions has no deferred loading; Responses does. Deferred loading supports `deepseek-flash` but not `deepseek-v4-pro`. | [DS-TOOLS] |
| System messages between calls | A system message cannot split a tool call from its results. | [DS-TOOLS] |

**Known quirks.** The tree already repairs typographic Unicode double quotes and non-breaking spaces inside tool-call JSON [CODE: `xai-grok-sampler/src/stream/chat_completions.rs`]. This is an observed DeepSeek behavior, not a documented one; label it `[COMMUNITY/OBSERVED]`. The tree also downgrades `required`/named tool choice to `auto` whenever thinking is enabled [CODE: `conversation/chat_completions.rs`], which matches the documented 400 rule.

### 3.4 Prompt caching

| Question | Verified behavior | Source |
|---|---|---|
| Mechanism | Automatic "context caching on disk", enabled by default. No request-side marker. | [DS-CACHE][DS-NEWS] |
| Match rule | Only an exact prefix starting at token 0 hits. Mid-input partial matches do not. Request `A+B` then `A+B+C` hits; `A+B` then `A+C` does not. | [DS-CACHE][DS-NEWS] |
| Cache units | Persisted at the end of user input, the end of model output, detected common prefixes, and fixed token intervals. The 2024 announcement states "64 tokens as a storage unit; content less than 64 tokens will not be cached." The current guide does not state a granularity. | [DS-CACHE][DS-NEWS] |
| TTL / invalidation | No fixed TTL and no manual invalidation. Entries are cleared automatically when unused, "usually within a few hours to a few days." Best-effort; no 100% hit guarantee. Cache construction takes seconds. | [DS-CACHE][DS-NEWS] |
| Pricing | Cached input is dramatically cheaper: Flash $0.003/$0.006 per 1M cached vs $0.15/$0.30 uncached (off-peak/peak); V4 Pro $0.022/$0.044 cached vs $0.66/$1.32 uncached. Off-peak is half of peak. | [DS-PRICE] |
| Usage fields | `prompt_tokens = prompt_cache_hit_tokens + prompt_cache_miss_tokens`; `prompt_tokens_details.cached_tokens` equals `prompt_cache_hit_tokens`. | [DS-API] |

**The tree's "128-token granularity" claim is not first-party.** The DeepSeek announcement says 64-token storage units [DS-NEWS]. The 128-token figure appears in Azure's DeepSeek prompt-caching documentation (1,024-token minimum, then 128-token blocks) [AZURE/COMMUNITY]. The current guide deliberately says "fixed token intervals" without a size [DS-CACHE]. Rewrite the prompt to avoid a numeric claim: "the provider manages prefix-cache units; keep the prefix byte-stable and do not rely on a specific granularity or TTL."

**Concrete layout discipline for DeepSeek** [DESIGN, derived from DS-CACHE/DS-NEWS]:
1. Freeze the tool array order, names, descriptions, and JSON key order. Never reorder tools mid-session.
2. Freeze the system prompt bytes. Do not inject timestamps, counters, UUIDs, or per-turn context there.
3. Append conversation items; never rewrite, reorder, or re-serialize earlier turns. A new user message or tool result is a new suffix.
4. Put volatile content (current date, cwd, status) in a late message, not the system prompt.
5. Keep the thinking configuration stable. Changing `thinking` or `reasoning_effort` between turns changes the rendered prefix and can prevent a hit, even though DeepSeek does not document this explicitly.
6. Prefer extending evidence in place (append) over replacing an earlier tool result.

### 3.5 Sampling and stop behavior

| Control | Verified behavior | Source |
|---|---|---|
| `temperature` | 0..2, default 1. "Has no effect in thinking mode." | [DS-API] |
| `top_p` | >0 and <=1. `deepseek-flash` thinking: values below 0.95 are treated as 0.95; non-thinking: fixed at 1.0 and the value is ignored. `deepseek-v4-pro` thinking: fixed at 0.95 when tool calling is enabled, otherwise 1.0; non-thinking: the supplied value applies (default 1.0). | [DS-API] |
| Penalties | `presence_penalty` / `frequency_penalty` exist in the Chat Completions schema but have no effect in thinking mode. | [DS-THINK][DS-API] |
| `max_tokens` | 1..384K. Defaults: 8K non-thinking, 64K thinking, 128K at max effort. | [DS-API] |
| `stop` | Up to 16 sequences; each non-empty and at most 512 UTF-8 bytes. | [DS-API] |
| `stream_options.include_usage` | Must accompany `stream:true`. With `include_usage:true`, every chunk carries `usage` but it is `null` except the last; there is **no separate usage-only chunk**; usage rides on the last content chunk. | [DS-API] |
| Finish reasons | `stop`, `length`, `content_filter`, `tool_calls`, `insufficient_system_resource`, `aborted`. | [DS-API] |

`insufficient_system_resource` and `aborted` deserve their own normalized status. Treat the first as a retryable provider-capacity error and the second as an interrupted generation, not as a natural stop.

### 3.6 System-prompt deltas

| Must vary for DeepSeek | Can stay shared |
|---|---|
| Prefix-cache discipline: byte-stable prefix, append-only history, no numeric granularity claim | Verification: confirm tool output before relying on it |
| Thinking: default on, replayed on later tool-call turns, use it for debugging/refactors/architecture; skip for simple lookups | Parallelism: independent tool calls should be issued together (DeepSeek accepts multiple `tool_calls`; the agent may also run them concurrently) |
| Context: 1M window, 384K output ceiling; do not compact merely because the transcript is long | Communication, formatting, dangerous-action policy, scratch files, memory, browser verification |
| Tool-call JSON may contain typographic quotes; the adapter repairs them (do not instruct the model about this) | Tool names resolve through `${{ tools.by_kind.* }}` |

The current `<deepseek_model>` block is close to correct. Move the cache and thinking paragraphs out of the global prompt into a DeepSeek family block, and remove the unsupported 128-token claim.

### 3.7 Adapter mapping (internal representation to DeepSeek wire)

| Internal item | DeepSeek Chat Completions |
|---|---|
| `SystemItem` | `role:"system"` message |
| `UserItem` (text + images) | `role:"user"` message; image parts become content blocks |
| `AssistantItem` (text + `tool_calls`) | `role:"assistant"` message with `content` and `tool_calls`; `reasoning_content` folded from preceding `Reasoning` siblings |
| `ReasoningItem` (text) | Folded into the following assistant's `reasoning_content`; with tools, backfill a placeholder if missing |
| `ToolResultItem` | One `role:"tool"` message per call, matching `tool_call_id`, immediately after the assistant |
| `ConversationRequest.reasoning_effort` | `reasoning_effort` plus `thinking:{type}` (`None` → disabled, otherwise enabled) |
| `ConversationRequest.max_output_tokens` | `max_tokens` |
| `ConversationToolChoice::Required/Function` while thinking | Downgrade to `auto` |
| `TokenUsage` | Map `prompt_cache_hit_tokens` → `cached_prompt_tokens`; miss → `cache_miss_prompt_tokens()`; reasoning tokens from `completion_tokens_details.reasoning_tokens` |
| `StopReason` | `stop`→Stop; `length`→Length; `tool_calls`→ToolCalls; `content_filter`→ContentFilter; `insufficient_system_resource`/`aborted`→new provider-unavailable/interrupted variants |

---

## 4. Anthropic Claude (Messages API)

### 4.1 Models and surfaces

The live docs use adaptive thinking for current models and deprecate manual extended thinking for 4.7+ [AN-THINK][AN-EXT]. The tree's target description says "extended thinking"; the adapter should support both modes and select by model capability.

| Model family | Context | Max output | Thinking mode | Default effort | Source |
|---|---|---|---|---|---|
| Claude Fable 5.2 / Mythos 5.2 | 1M | 128K | Adaptive, always on | `high` (Fable 5.2), `high` (Mythos 5.2) | [AN-MODELS] |
| Claude Opus 5.5 | 1M | 128K | Adaptive, always on | `medium` | [AN-MODELS] |
| Claude Sonnet 5.5 | 1M | 128K | Adaptive | `high` | [AN-MODELS] |
| Claude Haiku 5.5 | 1M | 128K | Adaptive | `medium` | [AN-MODELS] |
| Claude Opus 4.8 / 4.7 / 4.6 | 1M | 128K | Adaptive (off until `thinking:{type:"adaptive"}` on 4.6-4.8) | `high` | [AN-MODELS][AN-THINK] |
| Claude Sonnet 5 / 4.6 | 1M | 128K | Adaptive | `high` | [AN-MODELS] |
| Claude Opus 4.5 / Sonnet 4.5 / Haiku 4.5 | 200K | 64K | Extended thinking with `budget_tokens` | `high` (Opus 4.5 supports effort) | [AN-MODELS][AN-EXT] |
| Claude 4.7 and later | — | — | `thinking:{type:"enabled"}` returns 400; use adaptive + effort | — | [AN-EXT] |

### 4.2 Reasoning / thinking

| Question | Verified behavior | Source |
|---|---|---|
| Where does reasoning surface? | Content blocks of type `thinking`, with `thinking` (a summary or empty string) and `signature` (an encrypted copy of the full reasoning). Safety-redacted reasoning arrives as `redacted_thinking` with an opaque `data` field. | [AN-THINK] |
| Is the text raw chain of thought? | No. "The text in a thinking block is a summary of Claude's reasoning"; no `display` setting returns raw CoT. `display:"omitted"` (the default on many current models) returns an empty `thinking` field but keeps the signature. | [AN-THINK] |
| Must thinking be round-tripped? | Within a tool-use turn, yes: pass every thinking block back complete and unmodified, alongside the `tool_use` block it accompanied. Across turns, recommended; outside tool use, prior turns' thinking may be omitted, but not a block between two that you keep. Modified blocks are rejected with 400. | [AN-THINK] |
| What about `redacted_thinking`? | Pass it back unchanged too. Filtering only on `type == "thinking"` silently drops `redacted_thinking` and breaks the multi-turn tool protocol. | [AN-THINK] |
| How is thinking enabled? | `thinking:{type:"adaptive"}` (current), `thinking:{type:"enabled", budget_tokens:N}` (legacy), `thinking:{type:"disabled"}` (model-dependent), or `thinking:{type:"between_tools"}` (Claude Sonnet 5.5 only, up-front thinking off). | [AN-THINK][AN-EXT] |
| Budget rules (legacy) | `budget_tokens` minimum 1,024; must be less than `max_tokens` (except interleaved manual thinking); thinking tokens count toward `max_tokens`; the budget is a target, not a hard cap. | [AN-EXT] |
| How is depth controlled now? | `output_config.effort`: `low`, `medium`, `high`, `xhigh`, `max`. Effort affects all output tokens, including thinking and tool arguments. Defaults: `high` on most models, `medium` on Opus 5.5/Haiku 5.5. `adaptive` is a thinking mode, not an effort value. | [AN-EFFORT][AN-THINK] |
| Interleaved thinking | Automatic with adaptive thinking. Legacy manual mode needs the `interleaved-thinking-2025-05-14` beta header and has model-specific behavior. | [AN-THINK][AN-EXT] |
| Prior thinking in context | Per model. Opus 4.5 and later Opus, Sonnet 4.6 and later Sonnet, Haiku 5.5, Fable/Mythos keep prior thinking blocks and bill them as input. Earlier models strip them. | [AN-CONTEXT][AN-THINK] |
| Do thinking tokens count toward `max_tokens`? | Yes, for the current turn; thinking is billed as output. Previous-turn thinking that is kept is billed as input. | [AN-CONTEXT] |

**Adapter rule.** Store `signature` and `redacted_thinking.data` byte-exact. Never parse, normalize, or synthesize them. Never reorder thinking blocks within the latest assistant message. The internal reasoning type must carry at least `{text, signature, redacted_data, provider_id}`; the current `ReasoningContent` carries `{text, encrypted, id}` and is insufficient [CODE].

### 4.3 Tool calling

| Question | Verified behavior | Source |
|---|---|---|
| Tool schema | `tools[] = {name, description, input_schema, strict?}`. `input_schema` is JSON Schema. `strict: true` guarantees schema conformance. | [AN-TOOLS] |
| Response shape | `stop_reason:"tool_use"` with one or more `tool_use` content blocks: `{type:"tool_use", id, name, input}`. | [AN-TOOLS][AN-HANDLE] |
| Result shape | A **user** message containing `tool_result` blocks: `{type:"tool_result", tool_use_id, content?, is_error?}`. `content` may be a string or blocks (text, image, document, `search_result`). | [AN-HANDLE] |
| Placement rules | `tool_result` blocks must immediately follow their `tool_use` blocks; no messages between. In the user message, all `tool_result` blocks come before any text. One result per `tool_use`, even on failure. | [AN-HANDLE] |
| Parallel calls | On by default; an assistant turn may contain several `tool_use` blocks. Run them concurrently or sequentially at your discretion. Return all results together in the next user message. | [AN-PARALLEL] |
| Disable parallel | `tool_choice: {type:"auto", disable_parallel_tool_use:true}`. With `any`/`tool`, it means exactly one call. It is nested in `tool_choice`, not a top-level parameter. | [AN-PARALLEL] |
| `tool_choice` | `auto`, `any`, `tool`, `none`. Forced tool use (`any`/`tool`) is incompatible with manual extended thinking but works with adaptive thinking, except Claude Opus 5.5, Claude Sonnet 5.5, Claude Fable 5.2/5.1, and Claude Mythos 5.2/5.1, which reject forced tool use on every request. | [AN-THINK][AN-PARALLEL] |
| Tool system-prompt overhead | Adding tools adds a special system prompt: roughly 286-675 tokens depending on model and `tool_choice`. | [AN-TOOLS] |
| Strict tool use | Available and recommended for schema conformance; it does not replace the adapter's own argument validation. | [AN-TOOLS] |

**Quirks.** Text before a `tool_result` block returns 400. Multiple separate user messages after a tool-use turn reduce future parallel tool use; use one user message with all results [AN-PARALLEL]. On some current models, forced tool use returns 400 even though adaptive thinking is enabled [AN-THINK].

### 4.4 Prompt caching

| Question | Verified behavior | Source |
|---|---|---|
| Mechanism | Explicit `cache_control:{type:"ephemeral", ttl?:"5m"|"1h"}` on content blocks. A top-level `cache_control` enables automatic caching of the last cacheable block on supported platforms. | [AN-CACHE] |
| Breakpoints | Up to 4. Automatic caching consumes one slot. Four explicit breakpoints plus automatic caching returns 400. | [AN-CACHE] |
| Order and invalidation | Cache prefixes are built in the order `tools` → `system` → `messages`. Changing a level invalidates that level and all later levels. Changing tool definitions invalidates the entire cache; changing `system` invalidates system + messages; changing messages invalidates only messages. | [AN-CACHE] |
| Match rule | 100% identical prompt segments up to and including the breakpoint. The API looks backward up to 20 blocks for an entry written by a prior request; writes occur only at breakpoints. Consecutive `tool_use` or `tool_result` runs count as one position. | [AN-CACHE] |
| Minimum cacheable length | 512 tokens (Fable/Mythos 5.x, Opus 5/5.5, Sonnet 5.5, Haiku 5.5), 1,024 (Opus 4.8, Sonnet 5/4.6, Opus 4/4.1), 2,048 (Opus 4.7, Mythos Preview), 4,096 (Opus 4.6/4.5, Haiku 4.5). Shorter prompts are processed without caching and without error. | [AN-CACHE] |
| TTL | 5 minutes by default, refreshed for free on each use. 1-hour TTL at 2x base input price. Longer-TTL entries must appear before shorter-TTL entries. Time spent generating counts against the lifetime. | [AN-CACHE] |
| Pricing | 5-minute cache writes 1.25x base input; 1-hour writes 2x; cache reads 0.1x base (0.025x Fable/Mythos 5.1/5.2; 0.05x Opus 5.5/Sonnet 5.5). Breakpoints themselves cost nothing. | [AN-CACHE] |
| Usage fields | `cache_creation_input_tokens` (written), `cache_read_input_tokens` (read), `input_tokens` (after the last breakpoint). `prompt_tokens = read + creation + input`. `cache_creation` splits 5m/1h tokens. | [AN-CACHE] |
| What cannot be cached | Thinking blocks cannot carry `cache_control` directly, but they are cached alongside other content in prior assistant turns. Empty text blocks cannot be cached. | [AN-CACHE] |
| Thinking interaction | The thinking configuration and effort are rendered into the prompt, so changing mode, `budget_tokens`, or top-level effort invalidates message breakpoints (and sometimes tool/system caches). Thinking blocks are cached with tool results automatically. | [AN-THINK][AN-CACHE] |
| Other invalidators | Tool definitions; web search/citations/speed toggles (system prompt changes); `tool_choice` changes (messages only); adding/removing images (messages); dropping an unpreserved thinking block (from that block onward); unstable JSON key ordering in `tool_use`. | [AN-CACHE] |

**Concrete layout discipline for Anthropic** [DESIGN, derived from AN-CACHE]:
1. Put the tool array first and freeze it. If tools must change mid-conversation, use the documented `tool_addition` mid-conversation system message on supported models rather than editing `tools`.
2. Put a breakpoint on the last tool definition, or rely on automatic caching if the system prompt is the larger stable block.
3. Put a breakpoint at the end of the system prompt.
4. Put a breakpoint on the last block of the previous turn, or on the last block whose prefix is identical across the requests you want to share. Do not put it on a per-request timestamp or the incoming user message.
5. For long conversations, add a second rolling breakpoint before the 20-block lookback can miss the prior write. Tool batches count as one position, so normal agent turns are usually fine.
6. Keep thinking mode, budget/effort, and the tool set stable for the life of a cached conversation. Change effort across workloads, not within a conversation, unless using per-message effort on a supported model.

### 4.5 Context window, output, and stop reasons

Anthropic's 1M-token context is the default on current models, with no beta header; older models are 200K [AN-CONTEXT]. A single Messages request can generate up to 128K output tokens on 1M-context models (64K on 200K models) [AN-CONTEXT][AN-MODELS]. `max_tokens` is required and includes all thinking in the current turn [AN-CONTEXT].

| Stop reason | Meaning | Correct harness action | Source |
|---|---|---|---|
| `end_turn` | Completed naturally | Use the response; account for async tools that may still be running | [AN-STOP] |
| `max_tokens` | Hit `max_tokens` | Raise the limit or continue; if the last block is an incomplete `tool_use`, retry with higher `max_tokens` | [AN-STOP] |
| `stop_sequence` | Hit a custom stop sequence | Read `stop_sequence` and decide | [AN-STOP] |
| `tool_use` | Calling a client tool | Run it, return one `tool_result` per call | [AN-STOP] |
| `pause_turn` | Server-tool loop hit its iteration limit | Append the assistant content unchanged, resend with the same tools | [AN-STOP] |
| `refusal` | Declined (HTTP 200, not an error) | Read `stop_details`; often retry on another model; a `reasoning_extraction` refusal needs a prompt change | [AN-STOP] |
| `model_context_window_exceeded` | Filled the context window | Treat as truncated; compact or continue | [AN-STOP] |

If the input alone exceeds the context window, the API returns 400 `invalid_request_error` ("prompt is too long") [AN-CONTEXT]. On Claude 4.5 and later, if input + `max_tokens` exceeds the window, the request is accepted and may stop with `model_context_window_exceeded` [AN-CONTEXT].

### 4.6 Sampling controls

| Control | Verified behavior | Source |
|---|---|---|
| `temperature`, `top_p`, `top_k` | Current models return 400 for non-default values on every request, with or without thinking. On them, `top_p` default is 0.99, so `top_p:1` returns 400, and sending both temperature and top_p returns 400. API version `2026-10-21` rejects any value on every model. | [AN-THINK] |
| `max_tokens` | Required; hard cap on total output including thinking; up to 128K on 1M-context models. | [AN-CONTEXT] |
| `stop_sequences` | Supported; `stop_reason:"stop_sequence"` reports which one fired. | [AN-STOP] |
| Prefill | Claude 4.6+ rejects a prefilled final assistant turn; earlier models cannot prefill with thinking on. | [AN-THINK] |
| Penalties | Not part of the documented Messages request; do not send OpenAI-style penalties. | [AN-TOOLS][AN-CACHE] |

**Adapter rule:** omit `temperature`, `top_p`, and `top_k` entirely for Anthropic unless the model capability explicitly says they are accepted. Never send `temperature` and `top_p` together.

### 4.7 System-prompt deltas

| Must vary for Anthropic | Can stay shared |
|---|---|
| Thinking is automatic/adaptive on current models; do not instruct chain-of-thought. Use `output_config.effort` for depth. | Verification and tool discipline |
| XML tags structure complex prompts and reduce misinterpretation; wrap instructions/context/examples/inputs in their own tags | Parallel tool use guidance (Anthropic supports it and needs one user message with all results) |
| Explicit formatting preferences; XML format indicators; long documents first, then the question | Communication, dangerous actions, scratch files, memory |
| Prior thinking may stay in context (model-dependent) and is billed; do not re-derive it | Formatting baseline (markdown is acceptable; explicit instructions win) |
| Cache layout is adapter-owned; the prompt should keep stable tools/system and append-only messages | Tool names resolve through `${{ tools.by_kind.* }}` |

Anthropic's own guidance: "XML tags help Claude parse complex prompts unambiguously"; for long documents, "place the long content first"; use explicit output-format instructions [AN-PROMPT]. Do not ask for raw chain-of-thought; use thinking blocks and effort [AN-THINK][AN-PROMPT].

### 4.8 Adapter mapping (internal representation to Messages wire)

| Internal item | Anthropic Messages |
|---|---|
| `SystemItem` | Top-level `system` (string or content blocks). Keep it byte-stable for caching. |
| `UserItem` (text + images) | `messages[] {role:"user", content:[{type:"text"}, {type:"image"}]}` |
| `AssistantItem` (text + `tool_calls`) | One assistant message with `text` blocks plus `tool_use` blocks. Preserve block order. |
| `ReasoningItem` (signed thinking) | `{type:"thinking", thinking, signature}` or `{type:"redacted_thinking", data}`; place before the text/tool_use blocks in the same assistant turn. |
| `ToolResultItem` | A single user message containing all `tool_result` blocks first, one per `tool_use`, with `is_error` on failure. Never put text before them. |
| Cache hint | `cache_control:{type:"ephemeral", ttl?}` on the last stable block; max four breakpoints. |
| `ConversationRequest.reasoning_effort` | `output_config.effort`; thinking mode separately (`adaptive`/`enabled`/`disabled`) |
| `ConversationRequest.max_output_tokens` | `max_tokens` (required) |
| `ConversationToolChoice` | `auto`/`any`/`tool`/`none`; `disable_parallel_tool_use` nested in `tool_choice` |
| `TokenUsage` | `prompt_tokens = input_tokens + cache_read_input_tokens + cache_creation_input_tokens`; `cached_prompt_tokens = cache_read`; `cache_creation_prompt_tokens = cache_creation` |
| `StopReason` | `end_turn`→Stop; `max_tokens`→Length; `stop_sequence`→StopSequence; `tool_use`→ToolCalls; `pause_turn`→Pause; `refusal`→Refusal; `model_context_window_exceeded`→ContextWindowExceeded |

Streaming: thinking blocks open with `content_block_start` type `thinking`, stream `thinking_delta` (text, possibly empty), then a single `signature_delta`, then `content_block_stop`; text follows as `text_delta`; tool arguments stream as `input_json_delta`. `message_start` carries initial usage; `message_delta` carries the stop reason and final usage [AN-THINK][AN-STOP].

---

## 5. OpenAI GPT-5 / GPT-6 (Responses API and Chat Completions)

### 5.1 Models and surfaces

The live docs prioritize the Responses API. Chat Completions remains available but is missing reasoning continuity and, on newer reasoning models, some tool-calling combinations [OA-REASON][OA-5.2].

| Model | Context | Max output | Reasoning default | Notes | Source |
|---|---|---|---|---|---|
| GPT-6.3 Astra | 1.05M | 128K | Model-dependent; `none` is not supported | No Pro or Ultrafast mode; Responses/Agents API | [OA-MODELS][OA-REASON] |
| GPT-6.1 Sol | Per model page | Per model page | Model-dependent | Rejects `none`/`minimal`; defaults medium | [OA-REASON] |
| GPT-6.2 Sol | 1.05M | 128K | Model-dependent | — | [OA-MODELS] |
| GPT-6.1 Terra | 1.05M | 128K | Model-dependent | — | [OA-MODELS] |
| GPT-6 Luna | 1.05M | 128K | Model-dependent | — | [OA-MODELS] |
| GPT-5.6 | Per model page | Per model page | `medium` | GPT-5.6+ supports implicit and explicit prompt caching | [OA-REASON][OA-CACHE] |
| GPT-5.5 | Per model page | Per model page | `medium` | Supports `24h` cache retention only | [OA-REASON][OA-CACHE] |
| GPT-5.2 / 5.1 | Per model page | Per model page | `none` on 5.1/5.2; `medium` on GPT-5 | Temperature/top_p accepted only at effort `none` | [OA-5.2] |

### 5.2 Reasoning / thinking

| Question | Verified behavior | Source |
|---|---|---|
| Where does reasoning surface? | An output item `{type:"reasoning", id:"rs_...", summary:[...], encrypted_content?}`. Raw reasoning is hidden: "The reasoning items remain opaque, and the API does not return their reasoning text." | [OA-REASON] |
| What is `encrypted_content`? | In stateless mode (`store:false` or ZDR), reasoning items include `encrypted_content` by default, containing encrypted reasoning tokens you can pass to future calls. | [OA-REASON] |
| What is `summary`? | An opt-in human-readable summary of the reasoning, not raw CoT. Request it explicitly; `auto` is roughly `detailed` for most reasoning models. | [OA-REASON] |
| Must it be round-tripped? | Yes for continuity. With stored responses, use `previous_response_id` (the shortest stateful integration). If managing history yourself, "include the original input and all output items from each response" in original order. For tool use, "pass back the reasoning items returned with the function calls along with the tool outputs." | [OA-REASON] |
| `reasoning.context` | `auto`, `current_turn`, or `all_turns`. GPT-5.6 models default to `all_turns`; older models generally default to `current_turn`. `all_turns` only works when prior items are available. | [OA-REASON] |
| Effort values | Model-dependent subset of `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`. GPT-6.3 Astra supports low..max but not `none`; GPT-6.1 Sol rejects `none` and `minimal`, defaulting to medium. | [OA-REASON] |
| Modes | `standard` default; supported GPT-5.6/6 models can use `pro`. Mode and effort are independent. | [OA-REASON] |
| Does reasoning count toward output? | Yes. `max_output_tokens` caps reasoning tokens, visible output, and non-visible formatting tokens. Hitting the cap yields `incomplete_details.reason:"max_output_tokens"`, potentially before any visible output. Reserve at least 25,000 tokens for reasoning + output as a starting point. | [OA-REASON] |
| Does reasoning count toward context? | Yes: "they still occupy space in the model's context window and are billed as output tokens." | [OA-REASON] |
| History changes | Changes to history preceding a reasoning item can cause the API to drop that reasoning. Persisted reasoning is reusable only within the same model family; switching families/downgrading removes it. From GPT-6.2, prefix changes and `safety_identifier` changes can also remove it. | [OA-REASON] |
| Chat Completions | "Passing CoT exists only in the Responses API." Chat Completions does not support function calling with GPT-6 Astra or GPT-6.1 Sol. | [OA-5.2][OA-REASON] |

**Adapter rule.** Responses is not a "messages array" protocol. It is an ordered item stream: reasoning items, message items, and `function_call` items are peers. The internal conversation model must preserve their order and IDs. The current `ConversationItem::Reasoning(rs::ReasoningItem)` is already this shape [CODE], which is why the DeepSeek fold looks like an adaptation layer rather than the native model.

### 5.3 Tool calling

| Question | Verified behavior | Source |
|---|---|---|
| Tool schema | `tools[] = {type:"function", name, description, parameters, strict?}`. With `strict:true`, every object needs `additionalProperties:false`, all properties must be listed as `required`, and optional values use `"null"` in the type. | [OA-TOOLS] |
| Response shape | Output item `{type:"function_call", call_id, name, arguments}`. `arguments` is a JSON-encoded string. | [OA-TOOLS] |
| Result shape | Input item `{type:"function_call_output", call_id, output}`. Return a result for each call if you continue the conversation. Output is typically a string; images/files may be passed as an array. | [OA-TOOLS] |
| Parallel calls | The model may call multiple functions in one turn. `parallel_tool_calls` defaults to `true`; set `false` to ensure zero or one. Built-in tools cannot be included in a parallel function-call batch. | [OA-TOOLS][OA-CHAT] |
| `tool_choice` | `auto` (zero, one, or many), `required` (one or more), `{type:"function", name}` (exactly one), `{type:"allowed_tools", mode:"auto"|"required", tools:[...]}` (restrict the subset), or `none`. | [OA-TOOLS] |
| Reasoning interaction | "Any reasoning items returned in model responses with tool calls must also be passed back with tool call outputs." | [OA-TOOLS] |
| Chat Completions differences | Function names max 64 chars; `strict` defaults false; `tool_choice` supports auto/none/required/named/allowed tools; `parallel_tool_calls` default true; `stop` supports up to 4 sequences and is not supported on `o3`/`o4-mini`. | [OA-CHAT] |
| Built-in vs custom tools | Responses supports custom tools with name/description directly on the tool; Chat Completions nests them inside a `custom` object. | [OA-5.2] |

### 5.4 Prompt caching

| Question | Verified behavior | Source |
|---|---|---|
| Mechanism | Enabled by default for supported models. GPT-5.6+ supports implicit and explicit modes: implicit places a breakpoint at the latest eligible user message, final tool result in a consecutive group, or last developer message in the initial developer block; explicit-only caches only where a breakpoint is present. Earlier models are implicit-only with model-dependent intervals. | [OA-CACHE] |
| Cache writes | Up to 4 per request; an implicit breakpoint consumes one. | [OA-CACHE] |
| Minimum length | 1,024 tokens for GPT-5.6 and later; tokens in OpenAI-provided hidden system content do not count. Earlier models vary by request settings, including tools, images, schemas, reasoning effort, and verbosity. | [OA-CACHE] |
| `prompt_cache_key` | Before GPT-5.6, use a stable key for requests sharing a reusable prefix; aim for roughly 15 requests/minute per key. GPT-5.6+ does not need it for caching but still uses it for accounting and cross-user probing limits. Keys influence routing; they do not pin or guarantee a hit. | [OA-CACHE] |
| TTL | GPT-5.6+: `prompt_cache_options.ttl` `"30m"` default or `"12h"` (Responses API). A 30-minute read refreshes to at least 30 minutes; it does not restart a 12-hour clock. Earlier: `in_memory` ~5-10 minutes up to 1 hour, or `24h` available around 30 minutes and up to 24 hours. ZDR defaults to `in_memory`. | [OA-CACHE] |
| Pricing | Cached input discounted up to 95%. GPT-5.6+: reads 0.1x ordinary input (0.05x on GPT-6.3 Astra, GPT-6.2 Astra/Sol, GPT-6.1 Sol/Terra); writes 1.25x for 30m and 2.5x for 12h. Earlier models have no extra write charge; read pricing is model-dependent. | [OA-CACHE] |
| Usage fields | Responses: `usage.input_tokens_details.cached_tokens`; `cache_write_tokens` and `cache_write_tokens_details` split TTLs. Chat Completions: `usage.prompt_tokens_details.cached_tokens`. Ordinary input = `input_tokens - cached_tokens - cache_write_tokens`. | [OA-CACHE] |
| What prevents reuse | Any change to the rendered prefix before a breakpoint: `model`, `tools`, `parallel_tool_calls`, `text.format`, `reasoning.effort`, `text.verbosity`, `image.context_compression`, `context_management`/compaction. Compaction can replace earlier context; switching implicit→explicit can miss; extending a message can move the prior endpoint inside it. | [OA-CACHE] |
| Layout | Put stable developer instructions and shared reference material first; keep timestamps/user-specific data later; preserve conversation history and append; keep tool definitions/order/schemas stable; use `tool_choice:"none"` rather than removing tools; place explicit breakpoints after stable blocks. On GPT-6.2+, top-level `instructions` are appended after `input` and billed uncached; put reusable instructions in an early `developer` message inside `input`. | [OA-CACHE] |

**Concrete layout discipline for OpenAI** [DESIGN, derived from OA-CACHE]:
1. Put the stable developer/system instructions at the start of `input`, not only in top-level `instructions`.
2. Freeze the tool array: names, descriptions, schemas, order. Disable tools with `tool_choice:"none"` rather than deleting definitions.
3. Append items; do not rewrite earlier messages. If the harness must compact, expect a cache break.
4. Keep `reasoning.effort`, `text.verbosity`, `text.format`, and `parallel_tool_calls` stable within a cached conversation. On supported models, change effort with a `configuration_update` item instead of a top-level change.
5. Use `prompt_cache_key` for routing affinity before GPT-5.6; use explicit breakpoints after stable blocks when you need to avoid paying to write a changing trailing suffix.
6. Expect cache locality: entries live on individual machines; sustained traffic above ~15 requests/minute can overflow routing; caches are not shared across organizations or regional processing boundaries.

### 5.5 Context, output, and incomplete responses

| Question | Verified behavior | Source |
|---|---|---|
| Context window | Per model. GPT-6 flagships: 1.05M. | [OA-MODELS] |
| Max output | Per model. GPT-6 flagships: 128K. | [OA-MODELS] |
| `max_output_tokens` | Caps all generated tokens, including reasoning. Hitting it or the context limit yields an incomplete response with `incomplete_details.reason:"max_output_tokens"` (or the relevant reason). | [OA-REASON] |
| Reserve | OpenAI recommends reserving at least 25,000 tokens for reasoning and outputs initially. | [OA-REASON] |
| Reasoning in context | Reasoning tokens occupy context and are billed as output. | [OA-REASON] |
| Compaction | Responses offers `/responses/compact`; compaction can replace earlier context and break cache reuse. | [OA-5.2][OA-CACHE] |

### 5.6 Sampling and stop controls

| Control | Verified behavior | Source |
|---|---|---|
| `temperature`, `top_p` | Chat Completions schema: temperature 0..2 default 1; top_p 0..1 default 1; "alter this or top_p but not both." For GPT-5.2/5.1 and older GPT-5 models, they are accepted only when reasoning effort is `none`; otherwise the request errors. | [OA-CHAT][OA-5.2] |
| Reasoning effort field | Chat Completions: top-level `reasoning_effort`; Responses: nested `reasoning:{effort}`. `reasoning_effort` default `medium` in the generic Chat reference; model defaults override (GPT-5.1/5.2 default `none`). | [OA-CHAT][OA-5.2] |
| `max_tokens` vs `max_completion_tokens` | Chat Completions: `max_completion_tokens` caps visible output plus reasoning; `max_tokens` is deprecated and not compatible with o-series. | [OA-CHAT] |
| `stop` | Up to 4 sequences; not supported on `o3`/`o4-mini`. | [OA-CHAT] |
| Penalties | The generic Chat schema includes frequency/presence penalties, but reasoning models reject or ignore them; Azure documents them as unsupported for reasoning models [AZURE]. Verify per model at runtime. | [OA-CHAT][AZURE] |
| Verbosity | Responses `text.verbosity` `low|medium|high`, default `medium` on GPT-5.2; affects final-answer length, not thinking. | [OA-5.2] |

### 5.7 System-prompt deltas

| Must vary for OpenAI | Can stay shared |
|---|---|
| Use the Responses API by default for reasoning + tools; Chat Completions loses CoT continuity and some GPT-6 tool combinations | Verification and tool discipline |
| Structured, scoped, XML-like sections; explicit stop conditions; remove contradictory instructions | Communication, dangerous actions, scratch files, memory |
| Do not ask for chain-of-thought; use `reasoning.effort`. At `minimal` effort, ask for a brief explanation or plan | Parallelism (OpenAI supports it; `parallel_tool_calls` defaults true) |
| Request markdown explicitly if the UI needs it; GPT-5 does not format final answers in markdown by default in the API | Formatting baseline can be adapted |
| Use `text.verbosity` for answer length, separate from effort | Tool names resolve through `${{ tools.by_kind.* }}` |
| Keep the developer prefix stable for caching; put reusable instructions in an early `developer` message | Context guidance parameterized by `context_window` |

OpenAI's GPT-5 guidance is explicit: direct, tightly scoped instructions; XML-like sections for policies; "clearly state the stop conditions"; reduce eagerness with lower effort and explicit tool budgets; use Responses for persisted reasoning and tool calls [OA-GPT5].

### 5.8 Adapter mapping (internal representation to Responses wire)

| Internal item | Responses API |
|---|---|
| `SystemItem` | Early `developer` message inside `input` (preferred for caching); top-level `instructions` only for short, stable text |
| `UserItem` | `{type:"message", role:"user", content:[{type:"input_text"}]}` |
| `AssistantItem` text | `{type:"message", role:"assistant", content:[{type:"output_text", text}]}` |
| `AssistantItem.tool_calls` | One `{type:"function_call", call_id, name, arguments}` item per call |
| `ReasoningItem` | `{type:"reasoning", id, summary, encrypted_content}`; preserve order relative to function calls and messages |
| `ToolResultItem` | `{type:"function_call_output", call_id, output}`; one per call |
| Cache hint | Explicit breakpoints or `prompt_cache_key`; stable developer prefix |
| `ConversationRequest.reasoning_effort` | `reasoning:{effort}` (Responses) or `reasoning_effort` (Chat) |
| `ConversationRequest.max_output_tokens` | `max_output_tokens` (Responses) or `max_completion_tokens` (Chat) |
| `ConversationToolChoice` | `auto`/`required`/`{type:"function",name}`/`allowed_tools`/`none`; `parallel_tool_calls` separately |
| `TokenUsage` | `prompt_tokens = input_tokens`; `cached_prompt_tokens = input_tokens_details.cached_tokens`; `cache_write_prompt_tokens = cache_write_tokens`; reasoning from `output_tokens_details.reasoning_tokens` |
| `StopReason` | `status:"completed"`→Stop; `incomplete_details.reason:"max_output_tokens"`→Length; `content_filter`→ContentFilter; failed→provider error |

---

## 6. Google Gemini (generateContent and Interactions API)

### 6.1 Two surfaces, one family

Gemini currently exposes two request surfaces:

- **`generateContent`** (classic): `contents`, `tools[].functionDeclarations`, `toolConfig`, `generationConfig`, `systemInstruction`. Explicit `cachedContents` objects work here on Gemini 3/2.5. This is the compatible choice for a first native backend.
- **Interactions API** (newer; what the live function-calling and thinking docs emphasize): `tools` as a flat array, `generation_config.tool_choice`, `thinking_level`, `thought` steps, `previous_interaction_id`. Explicit caching is not available on Gemini 4 or the Interactions API [GE-CACHE].

The adapter should pick `generateContent` unless the product specifically targets Gemini 4 / Interactions-only features. The capability schema must record which surface each model entry uses.

### 6.2 Models and limits

| Model | Input/context | Output | Thinking | Source |
|---|---|---|---|---|
| Gemini 4 Carbon (`gemini-4-carbon`) | 1M | 64K / 1M | Not stated on the models page | [GE-MODELS] |
| Gemini 4 Neon (`gemini-4-neon`) | 1M | 64K / 1M | Not stated | [GE-MODELS] |
| Gemini 4 Hydrogen (`gemini-4-hydrogen`) | 1M | 64K / 1M | Not stated | [GE-MODELS] |
| Gemini 4 Live | 128K | 64K | Optional configurable levels | [GE-MODELS] |
| Gemini 3.8 Flash | 1,048,576 | 65,536 | low, medium, high; `minimal` errors | [GE-MODELS-FLASH] |
| Gemini 3.6 Flash | Not stated on models page | Not stated | minimal, low, medium, high; default medium | [GE-THINK] |
| Gemini 3.1 Pro Preview | Not stated on models page | Not stated | low, medium, high; default high | [GE-THINK] |
| Gemini 2.5 Flash Lite | Not stated | Not stated | Off by default; low, medium, high | [GE-THINK] |

Thinking defaults are model-dependent: many current models default to `medium` or `high`; Gemini 2.5 Flash Lite defaults to off [GE-THINK]. Do not assume "thinking on" or a specific level; read the model entry.

### 6.3 Reasoning / thinking

#### generateContent

| Question | Verified behavior | Source |
|---|---|---|
| Control | `thinkingConfig.includeThoughts` (boolean), `thinkingBudget` (integer token budget), `thinkingLevel` (`MINIMAL|LOW|MEDIUM|HIGH|XHIGH`). `thinkingLevel` is recommended for Gemini 3 or later; using it on earlier models returns an error. | [GE-API] |
| Thought output | With `includeThoughts`, the model returns thought parts. In `generateContent` there are no dedicated thought blocks; signatures are metadata attached to parts, such as inside `functionCall` parts. | [GE-THINK] |
| Thought signatures | Required to maintain reasoning continuity across multi-turn interactions. For function calls, obtain `thoughtSignature` from the response and return it when sending the function result back. | [GE-FC][GE-THINK] |
| Preserving the response | "Return the entire response with all parts back to the model in subsequent turns." Do not merge a part with one signature with another signature-bearing part; signatures cannot be concatenated. | [GE-FC] |
| Token accounting | `usageMetadata.thoughtsTokenCount` reports thoughts separately; `totalTokenCount` includes prompt + tool-use prompt + thoughts + candidates. Pricing includes thought tokens. | [GE-API][GE-THINK] |
| Output cap | `maxOutputTokens` includes thought tokens. Hitting it during reasoning stops with an incomplete status and may return truncated or empty output while still billing thoughts. Reduce `thinkingLevel` rather than setting a small output cap. | [GE-THINK] |

#### Interactions API

| Question | Verified behavior | Source |
|---|---|---|
| Control | `generation_config.thinking_level` and `generation_config.thinking_summaries:"auto"`. Thinking is on by default and dynamic. | [GE-THINK] |
| Thought output | A dedicated `thought` step with a required `signature` ("an encrypted representation of the model's internal reasoning state") and an optional `summary` array. Summaries are opt-in; a thought may contain only a signature. | [GE-THINK] |
| Round-trip | Stateful interactions manage state server-side. Stateless interactions must resend all `thought` blocks exactly as received; do not remove or modify them. Built-in tool results also carry signatures that must be resent. | [GE-THINK] |
| Streaming | `thought_summary` deltas carry incremental summaries; `thought_signature` is the last delta before `step.stop`. | [GE-THINK] |

### 6.4 Tool calling

#### generateContent

| Question | Verified behavior | Source |
|---|---|---|
| Tool schema | `tools[].functionDeclarations[] = {name, description, parameters}`. Parameters use OpenAPI/JSON-Schema style (`type:"object"`, `properties`, `required`). Names may contain a-z, A-Z, 0-9, underscores, colons, dots, and dashes, max 128 chars. | [GE-API][GE-FC] |
| Response shape | `functionCall` parts with `name`, optional `id`, `args` (JSON object). If `id` is populated, the client should return the matching id. | [GE-API][GE-FC] |
| Result shape | `functionResponse` parts with `name`, `response` (JSON object), optional `id`. | [GE-API][GE-FC] |
| Parallel calls | When the model returns multiple `functionCall` parts in one response, return all corresponding `functionResponse` parts together in a single `Content` object in the next turn. Do not interleave calls and responses across turns. | [GE-FC] |
| Matching | Gemini 3+ (v1beta1): match by `id` when supplied; `functionResponse.name` must still match. Otherwise match by name and sequential order. | [GE-FC] |
| `toolConfig.functionCallingConfig.mode` | `AUTO` (default; model decides), `VALIDATED` (constrain to calls or natural language and enforce schema adherence; from Gemini 3 required parameters are enforced), `ANY` (force one or more calls), `NONE` (prohibit calls). | [GE-FC-VERTEX] |
| `allowedFunctionNames` | Restricts the set the model may choose from; used with `ANY` and `VALIDATED`. | [GE-FC-VERTEX] |
| Thought signatures | Preserve and return them with the function result; return the entire response with all parts. | [GE-FC] |

#### Interactions API

| Question | Verified behavior | Source |
|---|---|---|
| Tool schema | Tools are a flat array: `{type:"function", name, description, parameters}`. Built-in tools such as `{type:"google_search"}` may appear in the same array. | [GE-FC] |
| Response | A `function_call` step with `type`, `name`, `arguments`, and `id`. | [GE-FC] |
| Result | A `function_result` step with `name`, `call_id` (must match the call id), and `result` blocks (text/image/document/audio/video). | [GE-FC] |
| `tool_choice` | Under `generation_config`: `auto`, `any`, `none`, `validated`; restrict tools with `allowed_tools:{mode, tools:[...]}`. | [GE-FC] |
| State | Tool declarations are not stored with the interaction; send the same `tools` array on every request. Changing tools mid-conversation invalidates the prompt cache. | [GE-FC] |
| Deferred tools | `defer_loading:true` plus a `tool_search` tool; preserve `tool_search_call`/`tool_search_result` steps and signatures in stateless mode or the next request fails 400. | [GE-FC] |

### 6.5 Prompt caching

| Question | Verified behavior | Source |
|---|---|---|
| Implicit caching | Enabled by default on Gemini 2.5 and newer. No cache object, no storage fee. A request that matches a cached prefix above the token floor is billed at the cached input rate; a mismatch breaks the cache for everything after it. | [GE-CACHE] |
| Minimum tokens | 4,096 input tokens on Gemini 4 and Gemini 3; 2,048 on Gemini 2.5. | [GE-CACHE] |
| Discount | Cached input costs 95% less on Gemini 4 and up to 90% less on Gemini 3/2.5. | [GE-CACHE] |
| Retention | Opportunistic, no guaranteed retention window or savings. Best-effort TTL up to 24 hours in RAM; Gemini 4 may use encrypted SSD for up to 12 hours. | [GE-CACHE] |
| Pricing change | Cache writes have no surcharge today; from 2027-01-12, cache writes on Gemini 4 cost 1.25x the base input rate. | [GE-CACHE] |
| Explicit caching | `cachedContents` resources with custom TTL, referenced via `cached_content`/`cachedContent`. Supported on Gemini 3/2.5 `generateContent`; **not** on Gemini 4 or the Interactions API. | [GE-CACHE] |
| Usage fields | `generateContent`: `usageMetadata.cachedContentTokenCount`. Interactions: `usage.total_cached_tokens` / `usage.total_input_tokens`. | [GE-CACHE][GE-API] |
| What invalidates | Changing `thinking_level`: 100% of the prompt prefix. Changing/reordering non-deferred tools: tools, system instruction, and all turns. Timestamps/UUIDs/session IDs in the system prompt: system instruction and all turns. Reordering JSON keys/files: from the first difference onward. Omitting tools/system/generation config on `previous_interaction_id` turns: the prefix changes every turn. Stripping thought/tool signatures in stateless mode: breaks replay and prefix matching. Toggling JSON mode: invalidates from step 1. | [GE-CACHE] |
| Short follow-ups | Every request recomputes at least a trailing 2,050-token window at standard input rates. If fewer than 2,050 tokens are added, Gemini reprocesses the last 2,050 tokens of the prior turn. | [GE-CACHE] |

**Concrete layout discipline for Gemini** [DESIGN, derived from GE-CACHE]:
1. Put the stable system instruction and tool declarations first. Because `tools` serialize before `system_instruction`, changing or reordering tools invalidates everything below them.
2. Keep the `thinkingLevel`/`thinkingBudget` stable. Changing it invalidates the entire prefix.
3. Remove timestamps, UUIDs, session IDs, and counters from the system instruction and from cached content.
4. Keep tool order and JSON key order stable; keep file order stable when using cached files.
5. Append turns. Do not omit tools, system instruction, or generation config on follow-up turns.
6. Preserve thought signatures and function-call IDs byte-exact in stateless mode.
7. Expect a short-follow-up penalty: if the new suffix is under ~2,050 tokens, the tail of the prior turn is recomputed at standard rates.

### 6.6 Sampling, stop reasons, usage

| Control | Verified behavior | Source |
|---|---|---|
| `temperature` | Range [0.0,2.0]. On the current API reference: "This field is no longer supported and is silently ignored on Gemini 3.6 Flash and newer models." | [GE-API] |
| `topP`, `topK` | Same silent-ignore statement for Gemini 3.6 Flash and newer. | [GE-API] |
| `maxOutputTokens` | Maximum tokens in a response candidate; default varies by model. Includes thought tokens. | [GE-API][GE-THINK] |
| `stopSequences` | Up to 5; the stop sequence is not included in the response. | [GE-API] |
| `candidateCount` | Default 1. | [GE-API] |
| `finishReason` | `STOP`, `MAX_TOKENS`, `SAFETY`, `RECITATION`, `LANGUAGE`, `OTHER`, `BLOCKLIST`, `PROHIBITED_CONTENT`, `SPII`, `MALFORMED_FUNCTION_CALL`, `IMAGE_*`, `UNEXPECTED_TOOL_CALL`, `TOO_MANY_TOOL_CALLS`, `MISSING_THOUGHT_SIGNATURE`, `MALFORMED_RESPONSE`, `ESCALATION`, `PUP_LIMITED_DISABLED`, `CONTINUATION`. | [GE-API] |
| `usageMetadata` | `promptTokenCount`, `candidatesTokenCount`, `thoughtsTokenCount`, `cachedContentTokenCount`, `toolUsePromptTokenCount`, `totalTokenCount`. | [GE-API] |

`MALFORMED_FUNCTION_CALL`, `UNEXPECTED_TOOL_CALL`, `TOO_MANY_TOOL_CALLS`, and `MISSING_THOUGHT_SIGNATURE` are adapter-quality signals, not ordinary content filtering. `CONTINUATION` carries an opaque continuation token for long generations [GE-API].

### 6.7 System-prompt deltas

| Must vary for Gemini | Can stay shared |
|---|---|
| Thinking is controlled by `thinkingLevel`/`thinkingBudget`, not by prompt chain-of-thought instructions | Verification and tool discipline |
| Structured instructions and clear tool descriptions; tool declarations are explicit and names are constrained | Communication, dangerous actions, scratch files, memory |
| Keep the system instruction stable and free of timestamps/IDs for implicit caching | Parallelism (Gemini supports parallel function calls; return all results together) |
| For Gemini 4 / Interactions: `thinking_summaries` is opt-in; thought signatures must be preserved | Tool names resolve through `${{ tools.by_kind.* }}` |
| Tool order is part of the cache prefix; do not reorder | Formatting baseline can be adapted |

### 6.8 Adapter mapping (internal representation to Gemini wire)

| Internal item | `generateContent` |
|---|---|
| `SystemItem` | `systemInstruction` (stable; first in cache order after tools) |
| `UserItem` | `contents[] {role:"user", parts:[{text}]}` |
| `AssistantItem` text | `contents[] {role:"model", parts:[{text}]}` |
| `AssistantItem.tool_calls` | `parts:[{functionCall:{name, id, args}}]` |
| `ReasoningItem` | Thought parts with `thought:true` and `thoughtSignature`; for function calls, attach the signature to the functionCall part and preserve the whole response |
| `ToolResultItem` | `parts:[{functionResponse:{name, id, response}}]`; all parallel results in one `Content` object |
| Cache hint | Implicit caching needs no marker. Explicit caching requires creating/reusing a `cachedContents` resource and passing its name as `cachedContent`; this is a separate lifecycle, not a per-message field |
| `ConversationRequest.reasoning_effort` | `thinkingConfig.thinkingLevel` or `thinkingBudget`; map our effort levels to the model's supported set |
| `ConversationRequest.max_output_tokens` | `generationConfig.maxOutputTokens` |
| `ConversationToolChoice` | `toolConfig.functionCallingConfig.mode` (`AUTO`/`ANY`/`NONE`/`VALIDATED`) plus `allowedFunctionNames` |
| `TokenUsage` | `prompt_tokens = promptTokenCount`; `cached_prompt_tokens = cachedContentTokenCount`; `reasoning_tokens = thoughtsTokenCount`; `completion_tokens = candidatesTokenCount` |
| `StopReason` | `STOP`→Stop; `MAX_TOKENS`→Length; `SAFETY`/`RECITATION`/`BLOCKLIST`/`PROHIBITED_CONTENT`/`SPII`→ContentFilter; `MALFORMED_FUNCTION_CALL`/`MISSING_THOUGHT_SIGNATURE`→provider protocol error; `UNEXPECTED_TOOL_CALL`/`TOO_MANY_TOOL_CALLS`→tool policy error; `CONTINUATION`→continue |

---

## 7. Cross-family comparison matrices

### 7.1 Reasoning

| Dimension | DeepSeek | Anthropic | OpenAI | Gemini |
|---|---|---|---|---|
| Surface | `reasoning_content` string | Signed `thinking` blocks + `redacted_thinking` | Opaque `reasoning` items + optional `encrypted_content` and `summary` | Thought parts + `thoughtSignature` (generateContent) or `thought` steps (Interactions) |
| Visible text | Full reasoning text | Summary or empty depending on `display` | Summary only, opt-in; raw is hidden | Summary only, opt-in |
| Round-trip requirement | Required with tools, including no-tool turns | Required within a tool-use turn; recommended across turns | Required for continuity; `previous_response_id` or replay all items | Required; signatures must accompany function results |
| Control | `thinking.type` + `reasoning_effort` (`none/low/high/max`) | Mode (`adaptive`/`enabled`+budget/`disabled`/`between_tools`) + `output_config.effort` | `reasoning.effort` + mode (`standard`/`pro`) | `thinkingLevel`/`thinkingBudget` (generateContent) or `thinking_level` (Interactions) |
| Default | On, effort high | Adaptive/on for current models; model-dependent | Model-dependent (medium or none) | On, dynamic; level model-dependent |
| Counts toward output | Yes | Yes | Yes | Yes |
| Prior thinking in context | Replayed with tools | Per model: keep-all or last-turn-only | Passed as reasoning items; model-family-bound | Stateless must resend thought blocks/signatures |
| Raw CoT available? | Yes | No (summary only) | No (summary only) | No (summary only) |

### 7.2 Tool calling

| Dimension | DeepSeek | Anthropic | OpenAI Responses | Gemini generateContent |
|---|---|---|---|---|
| Tool declaration | OpenAI nested `function` | `{name, description, input_schema, strict?}` | Flat `{type:"function", name, description, parameters, strict?}` | `tools[].functionDeclarations[]` (OpenAPI schema) |
| Call item | `assistant.tool_calls[]` | `tool_use` content block | `function_call` output item | `functionCall` part |
| Result item | `role:"tool"` message | `tool_result` block in a user message | `function_call_output` input item | `functionResponse` part |
| Result placement | One per call, immediately after assistant | All results in one user message, first in content, immediately after assistant | One per call, before any other message item | All results together in one `Content` object |
| Parallel default | Multiple calls possible; no disable documented | On by default; `disable_parallel_tool_use` nested in `tool_choice` | On by default; `parallel_tool_calls:false` disables | Multiple `functionCall` parts; return all results together |
| Forced choice | `required`/named 400 in thinking | `any`/`tool`; incompatible with manual thinking; some 5.x models reject | `required`/named/allowed_tools | `ANY` + `allowedFunctionNames` |
| Strict mode | Beta endpoint; all tools strict; all props required | `strict:true` per tool | `strict:true`; all props required, `additionalProperties:false` | `VALIDATED` mode; schema adherence |
| ID matching | `tool_call_id` | `tool_use_id` | `call_id` | `id` when present, else name+order |

### 7.3 Prompt caching

| Dimension | DeepSeek | Anthropic | OpenAI | Gemini |
|---|---|---|---|---|
| Mechanism | Automatic disk prefix cache | Explicit `cache_control` breakpoints (max 4); automatic top-level mode | Implicit (default) + explicit on GPT-5.6+; up to 4 writes | Implicit by default; explicit `cachedContents` on Gemini 3/2.5 generateContent |
| Minimum | 64-token storage unit in the 2024 announcement; current guide does not state a granularity | 512-4,096 tokens depending on model | 1,024 tokens on GPT-5.6+; model-dependent earlier | 4,096 (Gemini 4/3) or 2,048 (2.5) |
| TTL | No fixed TTL; clears in hours to days when unused | 5 minutes refreshed on use; 1 hour at 2x write cost | 30m default / 12h (GPT-5.6+); in_memory or 24h earlier | Best-effort up to 24h; explicit TTL on cachedContents |
| Read discount | ~50x cheaper cached input | 0.1x base (0.025x/0.05x exceptions) | Up to 95% off; 0.1x/0.05x | 95% off Gemini 4; up to 90% Gemini 3/2.5 |
| Write cost | None separate | 1.25x (5m) / 2x (1h) | 1.25x (30m) / 2.5x (12h) on GPT-5.6+ | None today; 1.25x Gemini 4 from 2027-01-12 |
| Usage field | `prompt_cache_hit_tokens` / `prompt_cache_miss_tokens` | `cache_read_input_tokens` / `cache_creation_input_tokens` | `input_tokens_details.cached_tokens` (Responses) / `prompt_tokens_details.cached_tokens` (Chat) | `cachedContentTokenCount` / `total_cached_tokens` |
| Main invalidation | Prefix change, tool reorder, earlier-turn rewrite | Tool change (all), system change (system+messages), message change (messages) | Model/tools/effort/verbosity/format/compaction change | Thinking level (all), tools reorder (all), timestamp in system, signature stripping |
| Guarantee | Best-effort | Best-effort; lookback limited to 20 blocks | Best-effort; cache locality and routing matter | Opportunistic; no guaranteed retention |

### 7.4 Limits

| Family | Representative context | Representative max output | Notes |
|---|---|---|---|
| DeepSeek | 1,000,000 | 384,000 | Default `max_tokens` 8K/64K/128K depending on mode/effort |
| Anthropic | 1M current, 200K older | 128K current, 64K older | `max_tokens` required; thinking counts toward it; input+max_tokens may be accepted and stop at the window |
| OpenAI | 1.05M GPT-6 flagships | 128K | `max_output_tokens` includes reasoning; incomplete status on cap |
| Gemini | 1M Gemini 4 / 1,048,576 Gemini 3.8 Flash | 64K-1M Gemini 4 / 65,536 Gemini 3.8 Flash | `maxOutputTokens` includes thoughts; per-model data |

### 7.5 Sampling and max-output field

| Family | Temperature | top_p | top_k | Penalties | Max output field | Stop sequences |
|---|---|---|---|---|---|---|
| DeepSeek | No effect in thinking; 0..2 otherwise | Model/mode-specific; often fixed | Not documented | No effect in thinking | `max_tokens` | Up to 16 |
| Anthropic | Rejected (non-default/any on current API version) | Rejected; default 0.99 on current models | Rejected | Not sent | `max_tokens` (required) | `stop_sequences` |
| OpenAI | Only at effort `none` on GPT-5.2+ | Only at effort `none` on GPT-5.2+ | Not a standard param | Unsupported/ignored on reasoning models [AZURE] | `max_completion_tokens` (Chat) / `max_output_tokens` (Responses) | Up to 4 (Chat); unsupported o3/o4-mini |
| Gemini | Silently ignored on Gemini 3.6 Flash+ | Same | Same | Not documented in the fetched schema | `maxOutputTokens` | Up to 5 |

### 7.6 Stop reasons and terminal states

| Family | Values / states | Harness meaning |
|---|---|---|
| DeepSeek | `stop`, `length`, `content_filter`, `tool_calls`, `insufficient_system_resource`, `aborted` | Natural, truncation, filter, tools, capacity retry, interrupted |
| Anthropic | `end_turn`, `max_tokens`, `stop_sequence`, `tool_use`, `pause_turn`, `refusal`, `model_context_window_exceeded` | Natural, truncation, stop sequence, tools, continue server loop, refusal/fallback, compact/continue |
| OpenAI Responses | `status:"completed"`, `status:"incomplete"` + `incomplete_details.reason`, `status:"failed"` | Natural, truncation/filter, provider error |
| Gemini | `STOP`, `MAX_TOKENS`, `SAFETY`, `RECITATION`, `MALFORMED_FUNCTION_CALL`, `UNEXPECTED_TOOL_CALL`, `TOO_MANY_TOOL_CALLS`, `MISSING_THOUGHT_SIGNATURE`, `CONTINUATION`, and others | Natural, truncation, filter, adapter/protocol error, policy error, continue |

### 7.7 Usage-field normalization

| Family | Full prompt | Cache read | Cache write | Output | Reasoning |
|---|---|---|---|---|---|
| DeepSeek | `prompt_tokens` | `prompt_cache_hit_tokens` | none separate | `completion_tokens` | `completion_tokens_details.reasoning_tokens` |
| Anthropic | `input_tokens + cache_read_input_tokens + cache_creation_input_tokens` | `cache_read_input_tokens` | `cache_creation_input_tokens` (split 5m/1h) | `output_tokens` | `output_tokens_details.thinking_tokens` |
| OpenAI | `input_tokens` | `input_tokens_details.cached_tokens` | `cache_write_tokens` | `output_tokens` | `output_tokens_details.reasoning_tokens` |
| Gemini | `promptTokenCount` | `cachedContentTokenCount` | none separate | `candidatesTokenCount` | `thoughtsTokenCount` |

Keep the existing `TokenUsage` invariant: `prompt_tokens` is the **full** prompt, `cached_prompt_tokens` is the cache-read subset, and `cache_creation_prompt_tokens` is the write subset. Never subtract cached tokens from `prompt_tokens` a second time [CODE].

---

## 8. Proposed capability schema

### 8.1 Design rules

1. **Family and wire protocol are separate.** `family` controls prompt, reasoning semantics, and cache layout; `wire` controls serialization. A DeepSeek model reached through an OpenAI-compatible gateway is family DeepSeek, wire ChatCompletions. An OpenAI model reached through a third-party gateway is family OpenAI, wire ChatCompletions or Responses.
2. **Every capability has a conservative default and an explicit override.** Family presets fill a complete struct; a model entry overrides only what it knows. Unknown models get `Generic`, never a guessed family-specific behavior.
3. **Limits and prices are data.** They belong in the registry entry, not in match statements.
4. **Opaque provider payloads are preserved.** The schema has no field for "the reasoning text" alone; it also carries the provider's `signature`/`encrypted_content`/`raw` item.
5. **Prompt layout is derived, not hand-written per call.** The adapter reads `cache.layout` and `prompt.system_role` rather than each call site deciding where to put the system prompt.

### 8.2 Rust sketch

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelFamily { DeepSeek, Anthropic, OpenAi, Google, Generic }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireProtocol { ChatCompletions, Messages, Responses, GenerateContent, Interactions }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelCapabilities {
    pub family: ModelFamily,
    pub wire: WireProtocol,
    pub context_window: NonZeroU64,
    pub max_output_tokens: NonZeroU32,
    pub default_output_tokens: Option<NonZeroU32>,
    pub reasoning: ReasoningCaps,
    pub tools: ToolCaps,
    pub caching: CacheCaps,
    pub sampling: SamplingCaps,
    pub prompt: PromptCaps,
    pub request: RequestCaps,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReasoningCaps {
    pub support: ReasoningSupport,        // None | Toggle | Effort | Budget | Adaptive | Levels
    pub surface: ReasoningSurface,        // MessageField | SignedBlocks | OpaqueItems | ThoughtParts
    pub round_trip: RoundTripPolicy,      // None | WithTools | WithinToolTurn | Always
    pub preserve_prior: PriorThinking,    // AllTurns | LastTurn | ProviderManaged
    pub effort_levels: Vec<EffortLevel>,  // low, medium, high, xhigh, max, plus model-specific names
    pub default_effort: Option<EffortLevel>,
    pub thinking_counts_toward_output: bool,
    pub display: ThinkingDisplay,         // Full | Summary | Omitted
    pub can_disable: bool,
    pub interleaved: InterleavedPolicy,   // Automatic | BetaHeader | Unsupported
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolCaps {
    pub parallel_default: bool,
    pub can_disable_parallel: bool,
    pub tool_choice: ToolChoiceCaps,
    pub strict: StrictMode,               // None | BetaEndpoint | PerTool | ValidatedMode
    pub max_tools: Option<u32>,
    pub result_placement: ResultPlacement, // ToolRole | UserBlocks | InputItems | Parts
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ToolChoiceCaps {
    pub auto: bool,
    pub none: bool,
    pub required: bool,
    pub named: bool,
    pub forced_with_reasoning: bool,
    pub allowed_tools: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CacheCaps {
    pub mechanism: CacheMechanism,        // AutomaticPrefix | ExplicitBreakpoints | ImplicitAndExplicit | CachedContentResource
    pub max_breakpoints: Option<u8>,
    pub min_cacheable_tokens: Option<u32>,
    pub ttl: CacheTtl,                    // ProviderManaged | Refreshed5m | Ttl5mOr1h | Ttl30mOr12h | BestEffort24h | HoursToDays
    pub read_multiplier: Option<f32>,
    pub write_multiplier: Option<f32>,
    pub usage: CacheUsage,                // HitMissFields | ReadWriteFields | CachedTokensField | CachedContentField
    pub invalidators: Vec<CacheInvalidator>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SamplingCaps {
    pub temperature: ParamPolicy,         // Supported | IgnoredInThinking | IgnoredAlways | RejectedNonDefault | RejectedAlways
    pub top_p: ParamPolicy,
    pub top_k: ParamPolicy,
    pub penalties: ParamPolicy,
    pub max_output_field: MaxOutputField, // MaxTokens | MaxCompletionTokens | MaxOutputTokens | MaxOutputTokensCamel
    pub max_output_range: Option<(u32, u32)>,
    pub stop_sequences: Option<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PromptCaps {
    pub system_role: SystemRole,          // SystemMessage | TopLevelSystem | DeveloperMessage | SystemInstruction
    pub formatting: FormattingStyle,      // MarkdownNative | MarkdownOnRequest | XmlSections | Plain
    pub reasoning_instruction: ReasoningInstruction, // EffortOnly | BudgetOnly | LevelsOnly | Promptable
    pub cache_layout: CacheLayout,        // ToolsSystemMessages | DeveloperInput | SystemInstructionContents | AutomaticPrefix
    pub prompt_block: PromptBlock,        // DeepSeek | Anthropic | OpenAi | Google | Generic
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RequestCaps {
    pub max_request_bytes: Option<NonZeroU64>,
    pub stream_usage: StreamUsage,        // LastContentChunk | SeparateUsageChunk | StartAndDelta | FinalMetadata
    pub default_timeout_secs: Option<u64>,
}
```

### 8.3 Registry JSON example

```json
{
  "id": "claude-opus-5-5",
  "model": "claude-opus-5-5",
  "model_family": "anthropic",
  "api_backend": "messages",
  "base_url": "https://api.anthropic.com",
  "context_window": 1000000,
  "max_completion_tokens": 128000,
  "capabilities": {
    "reasoning": {
      "support": "adaptive",
      "surface": "signed_blocks",
      "round_trip": "within_tool_turn",
      "preserve_prior": "all_turns",
      "effort_levels": ["low", "medium", "high", "xhigh", "max"],
      "default_effort": "medium",
      "thinking_counts_toward_output": true,
      "display": "summary",
      "can_disable": false,
      "interleaved": "automatic"
    },
    "tools": {
      "parallel_default": true,
      "can_disable_parallel": true,
      "tool_choice": { "auto": true, "none": true, "required": false, "named": false, "forced_with_reasoning": false, "allowed_tools": false },
      "strict": "per_tool",
      "max_tools": null,
      "result_placement": "user_blocks"
    },
    "caching": {
      "mechanism": "explicit_breakpoints",
      "max_breakpoints": 4,
      "min_cacheable_tokens": 512,
      "ttl": "ttl_5m_or_1h",
      "read_multiplier": 0.1,
      "write_multiplier": 1.25,
      "usage": "read_write_fields",
      "invalidators": ["tools", "system", "messages", "thinking_config", "effort", "images", "tool_choice"]
    },
    "sampling": {
      "temperature": "rejected_always",
      "top_p": "rejected_always",
      "top_k": "rejected_always",
      "penalties": "rejected_always",
      "max_output_field": "max_tokens",
      "max_output_range": [1, 128000],
      "stop_sequences": 8
    },
    "prompt": {
      "system_role": "top_level_system",
      "formatting": "xml_sections",
      "reasoning_instruction": "effort_only",
      "cache_layout": "tools_system_messages",
      "prompt_block": "anthropic"
    },
    "request": { "max_request_bytes": 31457280, "stream_usage": "start_and_delta", "default_timeout_secs": 600 }
  }
}
```

### 8.4 Mapping to the current `ModelInfo` fields

| Current field | Keep / extend | Capability destination |
|---|---|---|
| `model_family` | Keep; make it authoritative when present | `family` |
| `api_backend` | Keep; add `Messages`, `Responses`, `GenerateContent`, `Interactions` | `wire` |
| `context_window`, `context_windows` | Keep | `context_window` |
| `max_completion_tokens` | Keep; rename in UI to "max output" | `max_output_tokens`, `default_output_tokens` |
| `temperature`, `top_p` | Keep as user overrides | `sampling` policies decide whether they are sent |
| `reasoning_effort`, `supports_reasoning_effort`, `reasoning_efforts`, `reasoning_effort_server_default`, `variants` | Keep; derive defaults from `reasoning` | `reasoning.effort_levels`, `default_effort` |
| `max_request_bytes` | Keep | `request.max_request_bytes` |
| `auto_compact_threshold_percent`, `compaction_at_tokens`, `compactions_remaining` | Keep | Not capability; session policy |
| `system_prompt_label`, `agent_type`, `use_concise` | Keep | `prompt.prompt_block` selects the family block |
| `supports_backend_search` | Keep; separate from client tools | `tools` (hosted tools) |
| `stream_tool_calls`, `reasoning_summary` | Keep as provider-specific overrides | `request` / `reasoning` |
| `extra_headers`, `env_key`, `auth_scheme` | Keep | Provider registry concern, not capability |

### 8.5 Family defaults

| Capability | DeepSeek default | Anthropic default | OpenAI default | Gemini default | Generic default |
|---|---|---|---|---|---|
| Wire | ChatCompletions | Messages | Responses | GenerateContent | ChatCompletions |
| Reasoning surface | MessageField | SignedBlocks | OpaqueItems | ThoughtParts | None |
| Round-trip | WithTools | WithinToolTurn | Always | Always | None |
| Preserve prior | ProviderManaged | Per-model | ProviderManaged | ProviderManaged | ProviderManaged |
| Effort levels | none/low/high/max | low/medium/high/xhigh/max | model-dependent | model-dependent levels | none |
| Parallel default | true (assume) | true | true | true | true |
| Can disable parallel | false | true | true | false | false |
| Strict mode | BetaEndpoint | PerTool | PerTool | ValidatedMode | None |
| Cache mechanism | AutomaticPrefix | ExplicitBreakpoints | ImplicitAndExplicit | Implicit (explicit optional) | AutomaticPrefix |
| Max breakpoints | 0 | 4 | 4 | 0 (implicit) | 0 |
| Cache usage | HitMissFields | ReadWriteFields | CachedTokensField | CachedContentField | CachedTokensField |
| Temperature policy | IgnoredInThinking | RejectedAlways | RejectedNonDefault (reasoning models) | IgnoredAlways (3.6 Flash+) | Supported |
| Max output field | MaxTokens | MaxTokens | MaxOutputTokens | MaxOutputTokens | MaxTokens |
| System role | SystemMessage | TopLevelSystem | DeveloperMessage | SystemInstruction | SystemMessage |

### 8.6 Detection and mapping logic

```
resolve_family(entry):
  1. explicit entry.model_family
  2. provider registry family (user-defined provider)
  3. model-id inference (fallback only):
       ^deepseek-                         -> DeepSeek
       ^claude-                           -> Anthropic
       ^(gpt-|o[0-9]|chatgpt-)            -> OpenAi
       ^gemini-                           -> Google
       otherwise                          -> Generic

resolve_wire(entry):
  1. explicit entry.api_backend
  2. family default (table 8.5)
  3. provider registry default

resolve_capabilities(entry):
  caps = family_defaults(family)
  caps.merge(provider_defaults)
  caps.merge(entry.capabilities)   // explicit overrides win
  caps.validate()                   // reject contradictions, clamp ranges
```

**Contradiction checks.** `wire == Messages` with `reasoning.surface == MessageField` is invalid. `sampling.temperature == RejectedAlways` with a non-null user temperature is not an error, but the adapter must drop the parameter and log one warning per model (not per request). `cache.mechanism == ExplicitBreakpoints` with zero breakpoints is valid (no caching), but the UI should say "caching off".

### 8.7 Error-driven adaptation (bounded, one correction per request)

| Error signature | Likely cause | One-time correction | Record |
|---|---|---|---|
| 400 "temperature ... does not support" / "`temperature` is not supported" | Anthropic current models, OpenAI reasoning model | Drop `temperature`/`top_p`/`top_k` for this model | `sampling.* = RejectedAlways` for the session |
| 400 "`max_tokens` ... not compatible" | OpenAI o-series / GPT-5+ | Switch to `max_completion_tokens` | `max_output_field = MaxCompletionTokens` |
| 400 "thinking blocks cannot be modified" | Anthropic block reordering or synthesis | Replay the stored signature and original block order; never synthesize | Disable any reasoning normalization for this model |
| 400 "tool_use ids were found without tool_result blocks" | Anthropic result placement | Move all `tool_result` blocks first in one user message | Assert in conformance test |
| 400 "reasoning_content ... must be passed back" | DeepSeek tools + missing trace | Replay all prior `reasoning_content`; backfill only if absent | Keep placeholder behavior |
| 400 "`required`/named tool choice not supported in thinking" | DeepSeek thinking | Downgrade to `auto` | `tool_choice.required = false` while thinking |
| 400 "`thinking.type` enabled not supported" | Anthropic 4.7+ | Switch to `adaptive` + effort | `reasoning.support = Adaptive` |
| 400 "thinkingLevel ... not supported" | Gemini older model | Fall back to `thinkingBudget` | `reasoning.support = Budget` |
| 400 `MISSING_THOUGHT_SIGNATURE` | Gemini stateless replay dropped signature | Preserve and resend all thought parts/signatures | Fail the request; this is an adapter bug |
| 400 "prompt is too long" | Input alone exceeds context | Compact or reject before sending | Compare estimated input tokens to `context_window` |

Never retry the same request more than once for a capability correction. If the correction does not fix the error, treat it as a real provider error and surface it.

### 8.8 Validation tests to write

- Every family adapter passes a golden request fixture (tools + system + one tool turn) and produces the exact provider JSON.
- Anthropic: signature is byte-identical after a round-trip; `redacted_thinking` is preserved; `tool_result` blocks precede text.
- OpenAI: reasoning item order is preserved relative to `function_call` items; `encrypted_content` is preserved; `call_id` matches.
- Gemini: all parallel `functionResponse` parts are in one `Content`; thought signatures are preserved; `toolConfig.mode` maps correctly.
- DeepSeek: `reasoning_content` is present on every assistant message when tools are present; `required` is downgraded in thinking; usage hit+miss equals prompt tokens.
- Capability resolution: unknown model → Generic; explicit override wins; invalid combinations are rejected at load time.
- Usage normalization: table 7.7 for each family; `prompt_tokens` never loses the cached subset.

---

## 9. Prompt architecture: shared core plus family block

### 9.1 What moves where

The current `prompt.md` is a single MiniJinja template with conditionals for non-interactive mode, memory, tools, browser verification, and a fixed `<deepseek_model>` tail [CODE]. Split it into:

| Layer | Contents | Variability |
|---|---|---|
| Shared core | Identity sentence (parameterized by `system_prompt_label`), `<dangerous_actions>`, `<work_policy>`, `<communication>`, `<formatting>`, background tasks, scratch files, memory, user guide, browser verification | Same bytes for every family |
| Tool discipline | Parallelism, verification, read-before-write, result-confirmation, claiming-done rules | Shared wording; capability notes appended per family |
| Family block | Reasoning/thinking instructions, cache layout discipline, provider-specific tool-call rules, context/compaction guidance | One block per `ModelFamily` |
| Runtime facts | Tool names (`tools.by_kind.*`), scratch dir, memory paths, today's date, cwd | Injected variables, outside cached prefix where possible |

The `<deepseek_model>` block currently contains five paragraphs. The mapping:

| Current paragraph | New home | Change |
|---|---|---|
| Prefix cache (128-token granularity, large discount) | DeepSeek family block | Remove the numeric claim; say "provider-managed prefix cache; keep the prefix byte-stable; no TTL or hit guarantee" |
| Thinking (reasoning trace replayed, use deliberately) | DeepSeek family block | Keep; add "thinking is on by default, effort default high" |
| Parallelism (independent tool calls run concurrently) | Shared tool discipline | Keep; add "issue independent calls in one turn" (all four families support multiple calls) |
| Verification (confirm tool output) | Shared tool discipline | Keep unchanged |
| Context (large window, do not compact prematurely) | Shared runtime guidance parameterized by `context_window` | Replace "the window is large" with the model's actual window; add provider-specific thinking-in-context note |

### 9.2 What must vary per family

| Family | Reasoning instruction | Cache instruction | Tool instruction | Formatting |
|---|---|---|---|---|
| DeepSeek | Thinking is on by default; `reasoning_content` is replayed on later tool-call turns; use it for debugging/refactors/architecture and skip it for simple lookups. Carry conclusions forward in concise notes. | Keep the system prompt and tool definitions byte-stable; append to the conversation; never reorder tools or restate prior messages; prefer extending evidence over re-fetching. | Independent calls can be issued together; the provider may return multiple `tool_calls`; no disable switch. | Markdown is fine; the renderer expects GFM. |
| Anthropic | Thinking is automatic/adaptive on current models; do not ask for chain-of-thought. Use `output_config.effort` for depth. Prior thinking may stay in context and is billed on keep-all models. | Static tools/system first; adapter places up to four breakpoints. Keep tools, system, thinking mode, and effort stable; append messages. | Multiple `tool_use` blocks may arrive; the adapter returns all results in one user message. Do not put text before `tool_result`. | XML tags structure complex prompts; explicit formatting instructions work; markdown is acceptable. |
| OpenAI | Do not ask for chain-of-thought; use `reasoning.effort`. At `minimal`, ask for a brief plan or summary. Reasoning items are replayed by the adapter; keep the history stable. | Put reusable instructions in an early `developer` message; keep the tool array and effort/verbosity stable; append items; expect cache breaks on compaction. | Explicit stop conditions; tool budgets; reduce eagerness with lower effort; `parallel_tool_calls` defaults true. | GPT-5 does not format final answers in markdown by default in the API; request it explicitly if the UI needs it. |
| Gemini | Thinking is controlled by `thinkingLevel`/`thinkingBudget`, not by prompt chain-of-thought. Thought summaries are opt-in. | Keep system instruction and tools stable and first; no timestamps/IDs in them; keep thinking level stable; preserve signatures. | Function declarations are explicit; `toolConfig.mode` controls auto/any/none/validated; all parallel results in one turn. | Structured, clear instructions; tool names constrained. |

### 9.3 Template mechanics

Add a `model_family` (and optionally `capabilities`) variable to the prompt context and render one family block:

```jinja
${%- if model_family == "deepseek" %}
<deepseek_model>
...
</deepseek_model>
${%- elif model_family == "anthropic" %}
<anthropic_model>
...
</anthropic_model>
${%- elif model_family == "openai" %}
<openai_model>
...
</openai_model>
${%- elif model_family == "google" %}
<google_model>
...
</google_model>
${%- else %}
<generic_model>
...
</generic_model>
${%- endif %}
```

Implementation notes:

- The templates are XOR-obfuscated into `src/prompt/prompt_encrypted.rs`; after editing, run `python3 scripts/encrypt_templates.py` and keep `test_encrypted_templates_not_stale` green [CODE: AGENTS.md §8].
- Do not duplicate the shared core four times. Use includes or a single conditional tail. The cache suffix must remain byte-stable for a given family/model; changing families naturally changes the prefix.
- Put volatile runtime facts (date, cwd, status) **after** the family block and, where the provider permits, in a late user/system-reminder message rather than the cached system prefix. Anthropic and Gemini explicitly treat system-prompt changes as invalidating the system and message caches; DeepSeek and OpenAI treat them as prefix changes.
- The family block must not mention another provider's product name. Generic fallbacks should avoid claiming cache or reasoning behavior.

### 9.4 Prompt anti-patterns

| Anti-pattern | Why it hurts | Fix |
|---|---|---|
| "Ask the model to think step by step" for Anthropic/OpenAI/Gemini reasoning models | Wastes output tokens; current models reason internally; Anthropic exposes summaries only | Use the provider's effort/level control; ask for a brief plan only at `minimal` |
| "The context window is large" | False for 200K Anthropic/Gemini models and misleading for 1M models with thinking in context | Inject the actual `context_window` and compaction threshold |
| "Cache hits at 128-token granularity" | Not first-party for DeepSeek; granularity is provider-internal and may change | Say "provider-managed prefix cache; do not rely on granularity or TTL" |
| Putting a timestamp or cwd in the system prompt | Invalidates Anthropic system+messages, Gemini system+turns, DeepSeek/OpenAI prefix | Put it in a late message or a volatile suffix outside the cached prefix |
| Reordering tools per turn | Invalidates Anthropic's entire cache and Gemini's tools+system+turns | Keep a stable tool order; change availability with `tool_choice` |
| Editing earlier assistant text to "clean it up" | Invalidates message caches and can break OpenAI reasoning-item history | Append corrections; never rewrite history |
| Treating a reasoning summary as raw CoT | Anthropic/OpenAI/Gemini do not return raw CoT; displaying it as such is misleading | Label it "thinking summary" and never replay it as a signature substitute |

---

## 10. Adapter architecture implications

### 10.1 Provider-neutral reasoning item

Replace `ConversationItem::Reasoning(rs::ReasoningItem)` with a neutral struct that preserves the provider's payload:

```rust
pub struct ReasoningItem {
    /// Human-readable text for the UI: full (DeepSeek), summary (Anthropic/OpenAI/Gemini), or empty.
    pub display_text: Option<Arc<str>>,
    /// Provider that produced this item.
    pub provider: ModelFamily,
    /// Opaque, provider-specific replay payload. Never parsed, normalized, or rendered.
    /// DeepSeek: {"reasoning_content": "..."}
    /// Anthropic: {"type":"thinking","thinking":"...","signature":"..."} or {"type":"redacted_thinking","data":"..."}
    /// OpenAI: the full reasoning item {"id","summary","encrypted_content",...}
    /// Gemini: {"thought":true,"thoughtSignature":"...","parts":[...]}
    pub provider_payload: serde_json::Value,
}
```

Migration strategy:

1. Add the neutral type and a `From<rs::ReasoningItem>` / `Into<rs::ReasoningItem>` bridge so the existing OpenAI-shaped paths keep working.
2. Migrate DeepSeek's Chat Completions conversion to populate the neutral type with `{"reasoning_content": text}` and to read it back.
3. Migrate the OpenAI Responses paths to store the full item.
4. Add Anthropic and Gemini constructors.
5. Keep `ReasoningContent { text, encrypted, id }` only as a legacy deserialization shim for old sessions; do not use it for new writes.

### 10.2 Opaque payloads beyond reasoning

OpenAI Responses items and Gemini thought parts may carry fields the harness does not model. Add a generic escape hatch on items that must round-trip:

```rust
pub struct ProviderTrace {
    pub provider: ModelFamily,
    pub item_type: String,
    pub raw: serde_json::Value,
}
```

Attach it to `AssistantItem`, `ReasoningItem`, and `ToolCall` where needed. The rule: the opaque payload is persisted in `chat_history.jsonl`, never shown in the TUI, and replayed verbatim. If a provider changes a field, the harness still round-trips it.

### 10.3 Tool call and result conversion

| Internal | DeepSeek | Anthropic | OpenAI Responses | Gemini |
|---|---|---|---|---|
| `ToolCall { id, name, arguments }` | `tool_calls[{id,type:"function",function:{name,arguments}}]` | `tool_use {id,name,input}` | `function_call {call_id,name,arguments}` | `functionCall {id,name,args}` |
| `ToolResultItem { tool_call_id, content, images }` | `{role:"tool", tool_call_id, content}` | `{type:"tool_result", tool_use_id, content, is_error}` in a user message | `{type:"function_call_output", call_id, output}` | `{functionResponse:{name,id,response}}` |
| Multiple results | One message per call | One user message, blocks first | One output item per call | One `Content` with all parts |
| Failure | Content describes the error | `is_error:true` | Output describes the error | `response` contains error text |

### 10.4 Cache hint API

Do not expose provider-specific `cache_control` to call sites. Add a small, provider-neutral hint:

```rust
pub enum CacheHint {
    /// Cache the longest stable prefix; the adapter chooses the breakpoint.
    StablePrefix,
    /// Cache through this item; the adapter maps it to the provider's mechanism.
    ThroughItem(usize),
    /// Explicit breakpoint at this item (Anthropic/OpenAI only).
    Breakpoint(usize),
}
```

Adapters interpret:

- DeepSeek: ignore hints; caching is automatic.
- Anthropic: translate `StablePrefix` to a breakpoint at the end of the system prompt and a rolling breakpoint at the last stable message block; enforce max four.
- OpenAI: translate to explicit breakpoints or rely on implicit caching; use `prompt_cache_key` for affinity where configured.
- Gemini: ignore per-item hints for implicit caching; explicit caching is a separate `cachedContents` lifecycle.

### 10.5 Usage normalization

Add adapter functions, not call-site arithmetic:

```rust
impl TokenUsage {
    pub fn from_anthropic(u: AnthropicUsage) -> Self;
    pub fn from_openai_responses(u: ResponsesUsage) -> Self;
    pub fn from_openai_chat(u: ChatUsage) -> Self;
    pub fn from_gemini(u: GeminiUsage) -> Self;
    pub fn from_deepseek(u: ChatUsage) -> Self;
}
```

Keep the invariant and add tests for each. Do not let a provider's `input_tokens` (Anthropic's post-breakpoint tail) become `prompt_tokens`; sum the three Anthropic fields.

### 10.6 Stop reason extension

```rust
#[non_exhaustive]
pub enum StopReason {
    Stop,
    Length,
    ToolCalls,
    ContentFilter,
    StopSequence,
    Pause,                    // Anthropic pause_turn / Gemini CONTINUATION
    Refusal,                  // Anthropic refusal
    ContextWindowExceeded,    // Anthropic model_context_window_exceeded
    Incomplete,               // OpenAI incomplete_details
    ProviderUnavailable,      // DeepSeek insufficient_system_resource
    Interrupted,              // DeepSeek aborted
    ProtocolError,            // Gemini MALFORMED_FUNCTION_CALL / MISSING_THOUGHT_SIGNATURE
}
```

Map provider values in the adapter; keep the raw reason in a `raw_stop_reason: Option<String>` beside the normalized value, as the current code already does for some Messages/Responses fields [CODE: `ConversationResponse` fields].

### 10.7 Retry and error classification

| Provider signal | Class | Retry? |
|---|---|---|
| DeepSeek `insufficient_system_resource` | Provider capacity | Yes, bounded backoff |
| DeepSeek `aborted` | Interrupted | Retry only if the turn is incomplete and idempotent |
| Anthropic `pause_turn` | Not an error | Continue with assistant content + same tools |
| Anthropic `refusal` | Safety | No automatic retry; optional fallback model |
| Anthropic 400 "prompt is too long" | Input too large | No; compact first |
| OpenAI `status:"incomplete"` | Truncation/filter | Retry only with a larger cap or after compaction |
| Gemini `MISSING_THOUGHT_SIGNATURE` | Adapter bug | No; fix replay and fail loudly |
| Gemini `MALFORMED_FUNCTION_CALL` | Model/tool schema issue | Retry once with a stricter schema or `VALIDATED` |

---

## 11. Context window, truncation, and compaction

### 11.1 Per-family policy

| Family | What counts toward context | Truncation signal | Compaction implication |
|---|---|---|---|
| DeepSeek | Prompt + generated tokens, including reasoning | `finish_reason:"length"` | Large 1M window; compact at a high threshold. Prefix cache breaks on history rewrite. |
| Anthropic | System + tools + messages + images + output, including thinking; cached tokens still occupy the window | `max_tokens`, `model_context_window_exceeded`, or 400 "prompt is too long" | Keep-all models accumulate prior thinking; use thinking-block clearing or compaction. Compaction rewrites messages and breaks cache. |
| OpenAI | Input + output, including reasoning tokens | `incomplete_details.reason` | Reasoning tokens occupy context and are billed. `/responses/compact` can replace context and break cache. |
| Gemini | Prompt + tool-use prompt + thoughts + candidates | `MAX_TOKENS`, `MALFORMED_*`, `CONTINUATION` | Thinking level changes invalidate 100% of the prefix. Short suffixes reprocess ~2,050 tokens. Compaction rewrites prefix. |

### 11.2 Recommended normalized policy fields

Add to the session/compaction config:

```rust
pub struct ContextPolicy {
    pub context_window: NonZeroU64,
    pub max_output_tokens: NonZeroU32,
    pub reserve_for_output: NonZeroU32,     // provider-specific default; >= 25k for OpenAI reasoning
    pub compact_at_percent: u8,             // existing auto_compact_threshold_percent
    pub thinking_counts_toward_context: bool,
    pub cache_breaks_on_compaction: bool,   // true for all four today
    pub truncation_action: TruncationAction,// RetryHigher | Compact | Surface | Continue
}
```

### 11.3 Truncation handling per provider

| Provider | Incomplete tool call? | Action |
|---|---|---|
| DeepSeek | `finish_reason:"length"` with `tool_calls` | Use existing `LengthPolicy` salvage (`SalvageToolCalls` / `Salvage`); continue with a larger cap if needed |
| Anthropic | `stop_reason:"max_tokens"` and last block is `tool_use` | Retry with higher `max_tokens`; do not execute the partial call |
| OpenAI | `incomplete_details.reason:"max_output_tokens"` | Surface as truncated; retry with a larger cap or compact; reasoning may have consumed the budget before visible output |
| Gemini | `MAX_TOKENS` | Retry with a larger `maxOutputTokens` or lower thinking level; if a thought signature is missing, treat as a protocol error |

---

## 12. Roadmap implications

### 12.1 Recommended phase order

1. **Capability schema, registry defaults, and de-hardcoding.** Add `ModelCapabilities` with family presets and conservative `Generic` defaults. Split the prompt into shared core + family block. Fix `PricingTable::for_model` to return `None` (unpriced) instead of DeepSeek rates for unknown models, and make `ModelRoutingConfig` targets registry entries rather than hardcoded IDs. No wire changes.
   - Why first: every backend depends on the schema; the pricing/routing bugs are silent today and become dangerous the moment a non-DeepSeek model is configured.
   - Avoids: wrong cost display, misrouting a DeepSeek model ID to another host.

2. **Provider-neutral reasoning and opaque payload storage.** Introduce `ReasoningItem { display_text, provider, provider_payload }` and a `ProviderTrace` escape hatch; bridge the existing `rs::ReasoningItem` paths; migrate DeepSeek's Chat Completions conversion. Keep the DeepSeek placeholder and typographic-quote repair as family-scoped behaviors.
   - Why second: Anthropic signatures, OpenAI encrypted items, and Gemini thought signatures all need a place to live. Building them on `rs::ReasoningItem` would force three hacks.
   - Avoids: dropping signatures, synthesizing invalid thinking blocks, losing OpenAI item IDs.

3. **Anthropic Messages backend.** Implement the request/response conversion, signed thinking blocks and `redacted_thinking`, `tool_result` placement, cache breakpoints, effort, usage mapping, stop reasons, and streaming signature deltas.
   - Why third: Anthropic is the strictest test of the neutral reasoning model and the cache-breakpoint API. If the abstraction survives Anthropic, it will survive the others.
   - Avoids: text-before-tool_result 400s, modified-thinking 400s, sampling-parameter 400s.

4. **OpenAI Responses backend.** Implement item-stream conversion, reasoning items with `encrypted_content`, `function_call`/`function_call_output`, `previous_response_id`, `reasoning.effort`/`summary`, cache usage, incomplete statuses, and the Chat Completions compatibility path.
   - Why fourth: the internal model is already Responses-shaped, so this is the lowest-risk new backend once the neutral type exists.
   - Avoids: using Chat Completions for reasoning + tools on models that require Responses; losing reasoning items between tool calls.

5. **Gemini `generateContent` backend.** Implement function declarations, `functionCall`/`functionResponse` with IDs, `toolConfig`, thought signatures, `thinkingLevel`/`thinkingBudget`, usage metadata, and finish reasons. Add explicit `cachedContents` management only if the product needs cache control beyond implicit caching.
   - Why fifth: the wire model (parts, signatures, cache resources) is the most different; doing it last lets the schema absorb the lessons from the other three.
   - Avoids: stripping thought signatures, splitting parallel results across turns, assuming explicit caching exists on Gemini 4.

6. **Conformance, live smoke, and documentation.** Wiremock fixtures per family, golden request tests, a live smoke per provider with a throwaway key, and a user-guide page that explains model capabilities and limitations. Re-run `scripts/check-egress.sh --strict`; a new provider host is a configured destination, not an exfil path, but the invariant must remain explicit.
   - Why last: the evidence convention in this repo requires an artifact-backed run, not a code-complete claim.

### 12.2 What not to do

- Do not add a per-provider `temperature`/`top_p` default to the shared prompt or config; drop the parameters when the capability says they are rejected.
- Do not add a model-catalog fetch at startup. The project's egress invariant forbids new destinations; capabilities are embedded registry data and user overrides.
- Do not store reasoning signatures in logs, error text, or the TUI. They are opaque and may be sensitive.
- Do not normalize provider tool-call JSON (quote repair, key reordering) before replaying it; normalization can break signatures and caches. Repair only when the provider's wire requires it, and only for that provider.
- Do not use `prompt_tokens` as "uncached input" in cost math. It is the full prompt; subtract the cached subset only through `cache_miss_prompt_tokens()`.

### 12.3 Research flags for phase planning

| Phase | Needs deeper research | Reason |
|---|---|---|
| Anthropic backend | Current model lineup and adaptive-vs-extended mode per model; per-message effort availability; exact streaming event sequence | The docs distinguish 4.5, 4.6, 4.7+, and 5.x models; a single "Claude" assumption will produce 400s |
| OpenAI backend | Responses streaming event names and item schemas; `include` vs default `encrypted_content`; Chat Completions compatibility matrix | The reasoning and function-calling guides describe items, but the streaming reference and per-model compatibility must be pinned at implementation time |
| Gemini backend | `generateContent` vs Interactions API choice; explicit cache lifecycle; thought-signature rules per model | The live docs are mid-migration; Gemini 4 drops explicit caching and uses a different thinking surface |
| Provider registry | Key-to-host binding and credential presentation | Out of scope for this file; covered by the milestone's security requirement |

---

## 13. Pitfalls

### 13.1 Critical

| Pitfall | What goes wrong | Why it happens | Prevention / detection |
|---|---|---|---|
| Treating reasoning as a string | Anthropic 400 ("thinking blocks cannot be modified"), lost OpenAI continuity, Gemini `MISSING_THOUGHT_SIGNATURE` | The DeepSeek adapter folds text; the internal type is OpenAI-shaped but the conversion flattens it | Neutral `ReasoningItem` with opaque payload; conformance test asserts byte-exact signature round-trip |
| Wrong tool-result placement | Anthropic 400; OpenAI unmatched `call_id`; Gemini 400; DeepSeek pairing error | Each provider has a different result container and ordering rule | Adapter-owned conversion; golden tests per family |
| Sending sampling parameters to Anthropic | 400 on current models; 400 for any value on API version `2026-10-21` | OpenAI habits leak into the shared request builder | `ParamPolicy::RejectedAlways` drops the fields; log once per model |
| Assuming forced tool choice works | DeepSeek 400 in thinking; Anthropic 400 on manual thinking or 5.x models; OpenAI needs `required` or allowed tools | `tool_choice:"required"` is not portable | Capability flag `forced_with_reasoning`; downgrade per family |
| Cache invalidation by dynamic system prompt | Cost blowup; hit rate near zero | Timestamps/cwd/status injected into the stable prefix | Keep volatile facts late; cache-layout discipline; monitor hit rate |
| Pricing fallback to DeepSeek rates | Wrong cost display for every non-DeepSeek model | `PricingTable::for_model` falls back to the default entry | Return `None` for unknown models; show "unpriced" |
| DeepSeek reasoning replay omission with tools | 400 | The model requires every prior turn's `reasoning_content`, including no-tool turns | Backfill placeholder; test every assistant message when `tools` is present |
| Using Chat Completions for OpenAI reasoning + tools | Unsupported for GPT-6 Astra/Sol; no CoT continuity | The existing backend is Chat Completions-only | Default OpenAI family to Responses; capability-gate the Chat path |
| Context/output unit confusion | Premature truncation or 400s | Reasoning tokens count toward output and context; `max_output_tokens` is not the context window | Per-model `context_window` and `reserve_for_output`; estimate before sending |
| Stripping Gemini thought signatures in stateless replay | 400 `MISSING_THOUGHT_SIGNATURE` | The adapter drops parts it does not understand | Store and replay the entire response parts; fail loudly if a signature is missing |

### 13.2 Moderate

| Pitfall | What goes wrong | Prevention |
|---|---|---|
| Treating a reasoning summary as raw CoT | Misleading TUI and prompt decisions; Anthropic/OpenAI/Gemini never return raw CoT | Label it "thinking summary"; never feed it back as a signature |
| Assuming a cache hit is guaranteed | DeepSeek, OpenAI, and Gemini all call caching best-effort; Anthropic has a 20-block lookback | Treat hit rate as an optimization metric; never depend on it for correctness |
| Double-subtracting cached tokens | Understated prompt size and wrong cost | Keep `prompt_tokens` full; use `cache_miss_prompt_tokens()` once |
| Changing thinking config mid-conversation | Anthropic and Gemini invalidate caches; DeepSeek may too | Hold mode/level stable; use per-message effort where supported |
| Assuming explicit caching exists everywhere | Gemini 4/Interactions have no explicit caches; DeepSeek has no manual invalidation | Gate explicit caching by capability |
| Model ID aliases and snapshots | A provider silently routes an alias to a new snapshot with different limits | Store family + explicit limits; log the resolved model/fingerprint |
| Streaming usage assumptions | DeepSeek puts usage on the last content chunk; OpenAI emits extra usage chunks; Anthropic splits start/delta; Gemini uses final metadata | Adapter-specific stream accumulation; test with recorded SSE |

### 13.3 Minor

| Pitfall | Prevention |
|---|---|
| Stop-sequence count differences (DeepSeek 16, OpenAI 4, Gemini 5) | Clamp per capability; surface a warning when truncating the user's list |
| JSON key ordering in tool calls | Serialize tool arguments deterministically; do not reorder `tool_use` inputs |
| Empty text blocks in Anthropic system/messages | Do not emit empty text blocks; they cannot be cached |
| Gemini short follow-ups | Expect the trailing ~2,050 tokens to be reprocessed |
| OpenAI markdown default | Request markdown explicitly if the TUI renders it |
| Provider error text containing reasoning/signature fragments | Redact before logging; never echo the raw payload |

---

## 14. Verified vs community observations

| Claim | Status | Source |
|---|---|---|
| DeepSeek `reasoning_content` must be replayed with tools, including no-tool turns; 400 otherwise | Verified | [DS-THINK] |
| DeepSeek `required`/named tool choice returns 400 in thinking mode | Verified | [DS-API] |
| DeepSeek cache is automatic, exact-prefix, best-effort, no fixed TTL | Verified | [DS-CACHE] |
| DeepSeek cache storage unit is 64 tokens | Verified for the 2024 announcement; current guide does not restate it | [DS-NEWS][DS-CACHE] |
| DeepSeek cache granularity is 128 tokens | **Not first-party**; reported in Azure DeepSeek docs and community material | [AZURE/COMMUNITY] |
| DeepSeek emits typographic quotes in tool-call JSON and the harness repairs them | Observed in this tree; not documented by DeepSeek | [CODE][COMMUNITY/OBSERVED] |
| Anthropic thinking blocks must be passed back complete and unmodified within a tool-use turn; modified blocks 400 | Verified | [AN-THINK] |
| Anthropic `redacted_thinking` must be preserved alongside `thinking` | Verified | [AN-THINK] |
| Anthropic current models reject non-default temperature/top_p/top_k; API version 2026-10-21 rejects any value | Verified | [AN-THINK] |
| Anthropic cache supports 4 breakpoints; tools→system→messages hierarchy; 20-block lookback | Verified | [AN-CACHE] |
| Anthropic minimum cacheable length varies from 512 to 4,096 tokens | Verified | [AN-CACHE] |
| OpenAI reasoning items are opaque; `encrypted_content` is included by default in stateless mode | Verified | [OA-REASON] |
| OpenAI requires reasoning items to accompany tool outputs | Verified | [OA-TOOLS][OA-REASON] |
| OpenAI GPT-5.2+ accepts temperature/top_p only at effort `none` | Verified | [OA-5.2] |
| OpenAI prompt caching is automatic; GPT-5.6+ adds explicit breakpoints and 1,024-token minimum | Verified | [OA-CACHE] |
| OpenAI Chat Completions does not pass CoT; Responses does | Verified | [OA-5.2][OA-REASON] |
| Gemini `generateContent` uses `functionDeclarations`, `functionCall`/`functionResponse`, `toolConfig` | Verified | [GE-API][GE-FC][GE-FC-VERTEX] |
| Gemini thought signatures must be returned with function results; do not merge/concat | Verified | [GE-FC] |
| Gemini temperature/topP/topK are silently ignored on 3.6 Flash+ | Verified | [GE-API] |
| Gemini implicit caching is on by default; explicit `cachedContents` is not available on Gemini 4/Interactions | Verified | [GE-CACHE] |
| Gemini short follow-ups recompute ~2,050 tokens | Verified | [GE-CACHE] |
| OpenAI reasoning models reject penalties | Azure documentation and community reports; the OpenAI Chat reference lists the fields generically | [AZURE/COMMUNITY] |
| OpenAI Chat Completions function calling with reasoning is unsupported for GPT-6 Astra/Sol | Verified | [OA-REASON] |

---

## 15. Sources

All URLs were fetched on 2026-12-11 unless noted. Provider docs change; re-check before implementation.

### DeepSeek

- [DS-THINK] Thinking Mode — https://api-docs.deepseek.com/guides/thinking_mode/
- [DS-API] Create Chat Completion — https://api-docs.deepseek.com/api/create-chat-completion
- [DS-CACHE] Context Caching — https://api-docs.deepseek.com/guides/kv_cache
- [DS-NEWS] Context Caching on Disk announcement — https://api-docs.deepseek.com/news/news0802/
- [DS-PRICE] Models and Pricing — https://api-docs.deepseek.com/quick_start/pricing
- [DS-TOOLS] Tool Calls — https://api-docs.deepseek.com/guides/tool_calls/

### Anthropic

- [AN-THINK] Thinking — https://platform.claude.com/docs/en/build-with-claude/thinking
- [AN-EXT] Extended thinking — https://platform.claude.com/docs/en/build-with-claude/extended-thinking
- [AN-EFFORT] Effort — https://platform.claude.com/docs/en/build-with-claude/effort
- [AN-CACHE] Prompt caching — https://platform.claude.com/docs/en/build-with-claude/prompt-caching
- [AN-TOOLS] Tool use with Claude — https://platform.claude.com/docs/en/agents-and-tools/tool-use/overview
- [AN-HANDLE] Handle tool calls — https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls
- [AN-PARALLEL] Parallel tool use — https://platform.claude.com/docs/en/agents-and-tools/tool-use/parallel-tool-use
- [AN-STOP] Stop reasons and fallback — https://platform.claude.com/docs/en/build-with-claude/handling-stop-reasons
- [AN-CONTEXT] Context windows — https://platform.claude.com/docs/en/build-with-claude/context-windows
- [AN-MODELS] Models overview — https://platform.claude.com/docs/en/models/overview
- [AN-PROMPT] Prompting best practices — https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices

### OpenAI

- [OA-REASON] Reasoning models — https://developers.openai.com/api/docs/guides/reasoning
- [OA-CACHE] Prompt caching — https://developers.openai.com/api/docs/guides/prompt-caching
- [OA-TOOLS] Function calling — https://developers.openai.com/api/docs/guides/function-calling
- [OA-CHAT] Create chat completion reference — https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create
- [OA-GPT5] GPT-5 prompting guide — https://developers.openai.com/api/docs/guides/gpt-5
- [OA-5.2] GPT-5.2 guide — https://developers.openai.com/api/docs/guides/latest-model?model=gpt-5.2
- [OA-MODELS] Models — https://developers.openai.com/api/docs/models

### Google Gemini

- [GE-API] Generate content API reference — https://aistudio.google.com/api-reference/generate-content
- [GE-FC] Function calling (Interactions API) — https://aistudio.google.com/docs/function-calling
- [GE-FC-VERTEX] Function calling for generateContent (Vertex AI) — https://docs.cloud.google.com/vertex-ai/generative-ai/docs/multimodal/function-calling
- [GE-CACHE] Context caching — https://aistudio.google.com/docs/caching
- [GE-THINK] Thinking — https://aistudio.google.com/docs/thinking
- [GE-MODELS] Models — https://aistudio.google.com/docs/models
- [GE-MODELS-FLASH] Gemini 3.8 Flash — https://aistudio.google.com/docs/models/gemini-3.8-flash

### Secondary and community

- [AZURE] Azure OpenAI reasoning models — https://learn.microsoft.com/en-us/azure/ai-foundry/openai/how-to/reasoning
- [AZURE/COMMUNITY] Azure AI Foundry DeepSeek prompt-caching behavior (1,024-token minimum, 128-token blocks) — reported in Azure DeepSeek deployment documentation and community threads; not stated on api-docs.deepseek.com. Used only to explain the 64-vs-128 discrepancy; do not encode either number as a contract.
- [COMMUNITY/OBSERVED] Typographic-quote repair and `REASONING_PLACEHOLDER` behavior — this repository's adapter code and its tests.

---

## 16. Bottom line

The harness does not need four forks. It needs one provider-neutral conversation model with four thin wire adapters, one capability table per model, and one prompt with a shared core and four family tails. The hard parts are not the HTTP shapes; they are (a) preserving opaque reasoning payloads byte-exact, (b) placing tool results where each provider demands them, (c) not sending sampling parameters a provider rejects, and (d) keeping the stable prefix stable so caching survives. Build the schema and the neutral reasoning item first; the backends then become mechanical.
