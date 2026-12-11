# Stack Research — v0.2.0 Open Build (multi-provider additions)

**Domain:** provider-agnostic, bring-your-own-key terminal coding agent (Rust 1.94.0, edition 2024)
**Researched:** 2026-12-11
**Confidence:** HIGH on repository integration points and dependency decisions (source-verified);
MEDIUM on live external API fields/dates (official docs read 2026-12-11 and cross-checked against the
deleted in-tree implementation); HIGH on crate versions (Cargo.lock + crates.io).
**Scope:** only what the five new capabilities need. The existing Chat Completions adapter, tool
runtime, permissions/sandbox, TUI/headless, MCP, compaction, config layering, egress gate and release
pipeline are validated and are **not** re-researched.

Labels used below:

- **[SETTLED]** — already implemented; do not redesign.
- **[RESTORE]** — code that exists in git history at `1eeb322d^` and should be recovered, then adapted.
- **[OPEN]** — a decision this milestone must take.
- **[DO NOT ADD]** — a dependency or approach to reject.

The single most important finding: **this milestone is mostly restoration and wiring, not new client
development.** Commit `1eeb322d` ("Chat Completions-only backend") deleted complete, working Messages and
Responses implementations. Every transport, wire type, stream transform, cache-breakpoint rule and
thinking-signature round-trip described below already exists in the parent commit and compiles against
today's dependency pins. No provider SDK crate is needed.

---

## Executive decision summary

| Decision | Recommendation | Why |
|---|---|---|
| HTTP/SSE transport for both new backends | Keep the existing hand-rolled `reqwest 0.12` + `eventsource-stream 0.2.3` stack in `xai-grok-sampler` | Already proven by the Chat Completions adapter; single place to enforce auth, host binding, retries, idle timeout, observability and the egress invariant |
| Anthropic Messages client | **No SDK.** Restore `xai-grok-sampling-types/src/messages.rs` + `conversation/messages.rs` + `sampler/src/stream/messages.rs` from `1eeb322d^` and adapt | The deleted code already models blocks, streaming deltas, thinking signatures and prompt-cache breakpoints; no official stable Rust SDK exists |
| OpenAI Responses client | **Keep the pinned `async-openai` 0.33.1 patched fork for types only.** Restore `conversation/responses.rs` + `stream/responses.rs`; add a tolerant event decoder | The deleted code compiles against this exact fork; upgrading to upstream 0.43.0 is a separate, breaking change |
| Provider registry | Extend the already-parsed `[model_providers.<id>]` and `[model.<id>]` TOML tables; no new config crate or schema engine | 90% of the registry exists in `xai-grok-shell/src/agent/model_providers.rs` and is documented in the user guide |
| Credentials | Extend the existing `<config-home>/credentials.json` `api_keys` map (already keyed by id, already 0600-atomic) with a per-provider API; add an explicit `bound_host` | The file format and security posture were designed to grow to other providers |
| Key-to-host binding | Enforce in two layers: resolve a `CredentialBinding { provider_id, host }` in the shell; refuse pre-send in `SamplingClient` when the destination host differs; disable/refuse cross-host redirects | The current first-party env-key fallback can send `DEEPSEEK_API_KEY` to any model `base_url`; that is the leak the milestone must close |
| Routing | Extend the existing `model_routing.rs` policy from two hard-coded DeepSeek slugs to provider-qualified route targets; wire the existing `route_turn` call; add `[models.routing]`, `/route`, and a `Route` status-line item | The classifier and policy already exist and are tested; only provider-awareness and surfaces are missing |
| Rename | One brand-constant change plus an env/namespace compatibility layer; `OPEN_BUILD_*` primary with `DEEPSEEK_BUILD_*`/`DEEPSEEK_API_KEY` fallbacks; `.open-build` home with `.deepseek-build` fallback; `.ob` project dir with `.deepseek`/`.grok` fallbacks | Mirrors the already-proven project-dir fallback pattern; avoids orphaning users' keys and sessions |
| New crates | **None required** | Every needed primitive (HTTP, SSE, TOML, JSON, URL parsing, tests) is already a workspace dependency |

---

## 1. Backend transports

### 1.1 Shared foundation — [SETTLED]

Use what the Chat Completions adapter already uses. Do not introduce a second HTTP stack.

| Component | Version (Cargo.lock) | Role | Notes |
|---|---|---|---|
| `reqwest` | 0.12.24 (workspace `0.12`) | HTTPS + streaming bodies | Built only through `xai_grok_extra_ca::build_reqwest_client`; rustls, native + extra roots. MCP separately uses `reqwest` 0.13.4 — do not unify the majors |
| `eventsource-stream` | 0.2.3 | SSE framing | Latest release (2022). The client strips a UTF-8 BOM before parsing because 0.2.3 slices it at byte 1 (`client.rs:1104` in history; current code retains the workaround) |
| `futures-util` | 0.3 | `StreamExt`, `BoxStream` | Already used by all three transforms |
| `tokio` | 1 | timers, cancellation, channels | Idle timeout is per-chunk, not whole-request |
| `serde` / `serde_json` | 1 / 1 (`preserve_order`) | Wire types and replay order | `preserve_order` matters for prefix-cache stability |
| `indexmap` | 2 | header/query maps preserved in config order | Already in `SamplerConfig` |
| `url` | 2.5.8 | host parsing for key-to-host binding | Add `use url::Url` at the binding seam; do not hand-parse hosts |
| `http` | 1 | `HeaderName`/`HeaderValue` | Already used for `x-api-key` |

The sampler's request path is the correct seam for all three backends:

- Headers are assembled once in `SamplingClient::new` (`crates/codegen/xai-grok-sampler/src/client.rs`)
  and re-applied per request in `post()`.
- `AuthScheme::{Bearer, XApiKey}` already exists (`src/config.rs`) and `XApiKey` inserts `x-api-key`
  (`client.rs:515-527` in the deleted version; current code retains the scheme).
- The endpoint template appends a path to the base URL after the last path segment
  (`EndpointTemplate::url_for_path`). **Therefore provider `base_url` values for native APIs must include
  `/v1`**: `https://api.openai.com/v1` + `responses`, `https://api.anthropic.com/v1` + `messages`,
  `https://api.deepseek.com` + `chat/completions`.
- `SamplerConfig` already carries `api_backend`, `auth_scheme`, `extra_response_includes`,
  `reasoning_summary`, `query_params`, `env_http_headers` and `max_request_bytes` — leftovers from the
  removed backends. Keep them and populate them; do not add a parallel config type.

### 1.2 Anthropic Messages API — [RESTORE] + [OPEN] adaptations

#### Protocol facts (official docs, fetched 2026-12-11)

| Item | Value |
|---|---|
| Endpoint | `POST https://api.anthropic.com/v1/messages` |
| Required headers | `x-api-key: <key>`, `anthropic-version: <dated version>`, `content-type: application/json` |
| Version header | Required. Docs examples currently use `2026-10-21`; `2023-06-01` is the long-standing baseline. It is a dated, selectable contract — not optional |
| Auth scheme | `x-api-key` for API keys (the repo already has `AuthScheme::XApiKey`); `Authorization: Bearer` only for OAuth-style gateways |
| Required body field | `max_tokens` |
| Body fields | `model`, `messages`, `max_tokens`, `system`, `tools`, `tool_choice`, `thinking`, `stream`, `metadata`, optional `temperature`/`top_p`/`top_k`/`stop_sequences`/`output_config` |
| Content blocks | `text`, `image`, `tool_use`, `tool_result`, `thinking`, `redacted_thinking`; server blocks also exist (`web_search_tool_result`, `server_tool_use`, `fallback`) |
| Tool schema | `{name, description?, input_schema}`; `tool_choice` is `auto`, `any`, `tool{name}` or `none` |
| Usage | `input_tokens`, `output_tokens`, `cache_creation_input_tokens`, `cache_read_input_tokens`; current docs also expose `output_tokens_details.thinking_tokens` on the terminal `message_delta` |
| Streaming events | `message_start`, `content_block_start`, `content_block_delta`, `content_block_stop`, `message_delta`, `message_stop`, `ping`, `error` |
| Delta types | `text_delta`, `input_json_delta`, `thinking_delta`, `signature_delta` |
| Caching | `cache_control: {type:"ephemeral"}` breakpoints; at most 4; a 20-block lookback applies |

#### Restore these files unchanged first

| Path at `1eeb322d^` | Lines | What it provides |
|---|---:|---|
| `crates/codegen/xai-grok-sampling-types/src/messages.rs` | 523 | Request/response/SSE wire types; `StopReason` with a preserving unknown catch-all; `ThinkingConfig::{Enabled{budget_tokens},Adaptive{display},Disabled}`; `OutputConfig{effort,format}`; `CacheControl::ephemeral()` |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` | 398 | `ConversationRequest -> MessagesRequest`; system-block extraction; tool/result pairing; sanitized tool ids; prompt-cache breakpoint placement (3 of 4 breakpoints: last system block, conversation tip, previous user block before the previous assistant) |
| `crates/codegen/xai-grok-sampler/src/stream/messages.rs` | 619 | Full SSE transform: per-index block accumulators, text/tool/thinking assembly, `signature_delta` replacement-then-append, cumulative `message_delta` usage, `stop_sequence`, refusal details, idle timeout |
| Deleted portion of `crates/codegen/xai-grok-sampler/src/client.rs` | 2,136-line change in the deletion commit | `conversation_stream_messages`, endpoint path, `x-api-key` selection, body serialization |

The thinking round-trip is already correct in the deleted code and is the hardest part: each thinking
block's opaque signature is stored in `rs::ReasoningItem.encrypted_content` and reconstructed into a
`content_block` of type `thinking` on the next request (`stream/messages.rs:366-390`,
`conversation/messages.rs:257-270`). Preserve that mapping verbatim; Anthropic requires thinking blocks
to be echoed back **complete and unmodified**, in original order, alongside the `tool_use` block.

#### Adaptations required on restore

1. **Add the `anthropic-version` header.** The deleted client did not send it (grep for
   `anthropic-version` at `1eeb322d^` returns nothing). Add a provider field
   `anthropic_version: Option<String>` with a compiled default constant; set the header in
   `SamplingClient::new` when `api_backend == Messages`. Make it overridable for gateways and future
   API dates. Do not silently pin a stale date.
2. **Make `max_tokens` explicit.** The deleted client defaulted to `ANTHROPIC_DEFAULT_MAX_TOKENS =
   128_000` (`client.rs:52` at `1eeb322d^`). Many models reject a `max_tokens` above their output
   ceiling. Require `max_completion_tokens` in `[model.<id>]` for a Messages model, or default to a
   conservative documented value; validate `budget_tokens < max_tokens` when manual thinking is used.
3. **Prefer adaptive thinking.** Manual `thinking:{type:"enabled", budget_tokens}` is deprecated and is
   rejected by Claude 4.7+ models. The restored `ThinkingConfig` already has `Adaptive`. Add a per-model
   capability `thinking_mode = "adaptive" | "budget" | "none"` (with `thinking_budget_tokens` for
   `budget`) and map:
   - `ReasoningEffort::None` → `thinking: {type:"disabled"}` or omit, per capability;
   - low/medium/high/max → `thinking:{type:"adaptive"}` + `output_config:{effort:<level>}` on adaptive
     models, or `enabled + budget_tokens` on older models.
4. **Downgrade forced tool choice while thinking is on.** Official docs: manual thinking rejects
   `tool_choice` values that force tool use; adaptive thinking returns 400 on the newest models and
   skips thinking on older ones. Mirror the existing DeepSeek adapter rule: when thinking is active and
   `ConversationToolChoice` is `Required` or `Function(name)`, send `auto` and log the downgrade once
   per turn. Keep the user's choice for non-thinking turns.
5. **Tolerate unknown events and blocks.** `MessageStreamEvent` is internally tagged with no catch-all,
   and `ContentBlock`/`StreamDelta` enumerate today's variants only. A new server block or delta must
   not kill the stream. Decode the SSE `data` envelope first (`type` string), ignore unknown event
   types with a debug log, and add an opaque content-block fallback that is skipped (or preserved
   verbatim if it is a thinking block). Do not make the terminal `message_delta` parse lose an
   already-streamed response.
6. **Map Messages usage into the shared `TokenUsage`.** `input_tokens` is the *uncached* portion; the
   full prompt is `input_tokens + cache_read_input_tokens + cache_creation_input_tokens` (the restored
   transform already comments this). `cached_prompt_tokens = cache_read_input_tokens`,
   `cache_creation_prompt_tokens = cache_creation_input_tokens`, `reasoning_tokens = 0` (the current
   Messages usage payload does not expose a reasoning bucket in the restored type; add
   `output_tokens_details.thinking_tokens` as an optional field if the field is needed for cost display).
7. **Use `AuthScheme::XApiKey` as the default for `api_backend = "messages"`** when the user did not set
   `auth_scheme`. Gateways that expect Bearer can override.

### 1.3 OpenAI Responses API — [RESTORE] + [OPEN] adaptations

#### Protocol facts (official docs + OpenAI OpenAPI spec, fetched 2026-12-11)

| Item | Value |
|---|---|
| Endpoint | `POST /responses` (native host base must be `https://api.openai.com/v1`) |
| Headers | `Authorization: Bearer <key>`, `content-type: application/json`; optional org/project headers via `extra_headers` |
| Body | `model`, `input` (string or item array), `instructions`, `tools`, `tool_choice`, `stream`, `store`, `include`, `reasoning{effort}`, `max_output_tokens`, `temperature`, `top_p`, `prompt_cache_key` |
| Function tools | Flat `{type:"function", name, description, parameters, strict}` — **not** the nested Chat Completions `{type:"function", function:{...}}` shape |
| Tool-call output items | `function_call` with `call_id`, `name`, `arguments`; results are `function_call_output` items |
| Usage | `input_tokens`, `input_tokens_details.cached_tokens`, `output_tokens`, `output_tokens_details.reasoning_tokens`, `total_tokens`; the current spec adds `input_tokens_details.cache_write_tokens` (additive; the pinned type ignores it) |
| Storage default | `store` defaults to **true** (30-day retention). Set `store:false` for a personal coding agent |
| Stateless continuity | With `store:false`, replay the **complete** `response.output` array in order (including reasoning items) on the next request; preserve the original history prefix |

#### Streaming event types (current official union; the pinned crate covers a broad subset)

Lifecycle: `response.created`, `response.in_progress`, `response.queued`, `response.completed`,
`response.failed`, `response.incomplete`, `response.error`, `error`.

Output structure: `response.output_item.added`, `response.output_item.done`,
`response.content_part.added`, `response.content_part.done`, `response.output_text.delta`,
`response.output_text.done`, `response.refusal.delta`, `response.refusal.done`,
`response.output_text.annotation.added`.

Function calls: `response.function_call_arguments.delta`,
`response.function_call_arguments.done`.

Reasoning: `response.reasoning_summary_part.added/.done`,
`response.reasoning_summary_text.delta/.done`, `response.reasoning_text.delta/.done`.

Server tools / newer additions still absent from the pinned 0.33 enum:
`response.compaction.compacting`, `response.shell_call_command.added/.delta/.done`,
`response.shell_call_output_content.delta/.done`, plus MCP/file/web/code-interpreter call events the
crate already knows. **This is the forward-compatibility risk.**

#### Restore these files

| Path at `1eeb322d^` | Lines | What it provides |
|---|---:|---|
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` | 361 | `ConversationRequest -> rs::CreateResponse`; flat function tools; ordered input-items replay (system, user, reasoning, assistant text, function calls, tool results, backend tool calls); `patch_reasoning_text_types` workaround for the pinned crate; `response_to_conversation_items` preserving emission order for prefix-cache stability |
| `crates/codegen/xai-grok-sampler/src/stream/responses.rs` | 1,670 | Full SSE transform over `rs::ResponseStreamEvent`; text/reasoning/tool assembly; doom-loop recovery hooks; usage mapping; incomplete/failed handling |
| Deleted portion of `client.rs` | — | `conversation_stream_responses`, `/responses` endpoint, `Authorization` header, doom-loop event interception, `deserialize_response_event` |

The pinned crate is `async-openai` **0.33.1** from the patched fork
(`[patch.crates-io] async-openai = { git = ..., rev = 95b52eb... }`). It already has
`async_openai::types::responses` re-exported as `xai_grok_sampling_types::rs`, and its `OutputItem`
enum covers `Message`, `FunctionCall`, `Reasoning`, `Compaction`, `ShellCall`, `ApplyPatchCall`, MCP and
more. The deleted implementation was written against exactly this surface.

#### Adaptations required on restore

1. **Set `store: false`** in `CreateResponse` for the native OpenAI backend. The restored builder sets
   `store: None`, which means "server default" (true on OpenAI). Prefer a provider/model option
   `store = false` defaulting to false for Responses; document that `previous_response_id` is not used.
2. **Replay the full output array.** `response_to_conversation_items` keeps order and reasoning items;
   keep every item the adapter understands. Do not drop `Compaction`, `ShellCall` or `ApplyPatchCall`
   items if they appear — the pinned `OutputItem` knows them, and dropping them breaks stateless
   continuity. For items the pinned crate does not know, preserve the raw JSON (see next point).
3. **Decode SSE tolerantly.** `ResponseStreamEvent` is `#[serde(tag = "type")]` with no catch-all.
   Unknown event strings, and unknown `OutputItem` variants inside `response.completed` /
   `output_item.added`, currently fail deserialization and terminate the turn. Recommended decoder:
   - parse `{"type": "...", ...}` as `serde_json::Value` first;
   - for known types, `serde_json::from_value::<rs::ResponseStreamEvent>(value)`; on failure, log and
     skip if the event is non-terminal;
   - for terminal events (`completed`/`failed`/`incomplete`), parse a local tolerant shadow of
     `Response` that keeps `output: Vec<Value>` and `usage`, then convert each known item with
     `from_value::<rs::OutputItem>` and retain unknown items as opaque JSON for replay.
   - The deleted code already has this pattern for the non-standard doom-loop event
     (`collector.absorb` before typed decoding); generalize it.
4. **Keep `patch_reasoning_text_types`.** The pinned `ReasoningTextContent` lacks the required
   `type:"reasoning_text"` discriminator; without the JSON patch the API returns 400. This is also a
   reason not to upgrade the crate casually.
5. **Set `prompt_cache_key`** from the conversation/cache key. `ApiBackend::forwards_prompt_cache_key`
   is true only for Responses in the deleted code; keep that.
6. **Default auth to Bearer** for Responses; `AuthScheme::XApiKey` remains available for gateways.
7. **Reasoning effort is model-dependent.** Current docs list `none`, `minimal`, `low`, `medium`,
   `high`, `xhigh`, `max`, with support varying by model. The existing per-model `reasoning_efforts`
   menu already handles this; do not hard-code a global set.

### 1.4 Restore `ApiBackend` — [OPEN]

Replace the single-variant marker in `crates/codegen/xai-grok-sampling-types/src/types.rs:1145` with the
deleted three-variant enum. Restore the deleted method bodies exactly:

| Method | ChatCompletions | Responses | Messages |
|---|---|---|---|
| `supports_native_schema` | true | true | **false** (schema blocks tool use; structured output goes through the StructuredOutput tool) |
| `forwards_prompt_cache_key` | false | true | false |
| `default_max_request_bytes` | 50 MiB | 50 MiB | **30,000,000 bytes** (Anthropic host body cap) |

Serde `rename_all = "snake_case"` already yields `chat_completions`, `responses`, `messages`, which is
exactly what the user guide and config parser expect. The current docs already advertise those values
(`crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md:301`), so this is a code/doc
reconciliation, not a schema change.

### 1.5 Backend integration points

| File | Change |
|---|---|
| `crates/codegen/xai-grok-sampling-types/src/lib.rs` | Re-add `pub mod messages;` / `pub use`; keep `pub use async_openai::types::responses as rs` |
| `crates/codegen/xai-grok-sampling-types/src/conversation.rs` | Re-add `mod messages; mod responses;` and their `From` wiring |
| `crates/codegen/xai-grok-sampler/src/stream/mod.rs` | Re-add `messages` and `responses` modules and re-exports |
| `crates/codegen/xai-grok-sampler/src/actor/request_task.rs:539` | Add `ApiBackend::Responses` / `Messages` arms selecting the right L2 transform and stream constructor |
| `crates/codegen/xai-grok-sampler/src/client.rs:1251` | Add the same arms to `conversation_collect_with_idle_timeout` |
| `crates/codegen/xai-grok-sampler/src/client.rs` | Add endpoint paths `responses` / `messages`, per-backend default headers (`anthropic-version`, content type), auth scheme defaults |
| `crates/codegen/xai-grok-sampler/src/config.rs` | Add non-secret fields: `provider_id: Option<String>`, `credential_host: Option<String>`, `anthropic_version: Option<String>`, `store: Option<bool>`; keep redacting `api_key` in `Debug` |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:729` | Populate `model_routing` (currently `Default::default()`), provider id and credential host instead of defaults |

---

## 2. Provider registry (TOML) — [SETTLED] schema, [OPEN] additions

### 2.1 What already exists

`crates/codegen/xai-grok-shell/src/agent/model_providers.rs:1-240` already parses and merges:

```toml
[model_providers.<id>]
base_url        = "https://api.example.com/v1"
api_base_url    = "https://auth.example.com/v1"   # alternate URL used with the first-party key path
env_key         = "PROVIDER_API_KEY"               # string or array; first set, non-empty wins
api_key         = "..."                            # inline; discouraged
api_backend     = "chat_completions" | "responses" | "messages"
auth_provider   = "<name>"                         # external command that mints a token
auth            = { command = "...", ... }         # inline external auth provider
extra_headers   = { ... }
query_params    = { ... }
env_http_headers= { "X-Tenant" = "TENANT_TOKEN" }
context_window  = 200000
context_windows = [200000, 1000000]
max_request_bytes = 30000000
```

Per-model entries live separately and already carry the capability surface:

```toml
[model.<catalog-id>]
model            = "wire-model-id"
model_provider   = "<provider-id>"     # inherits provider defaults
base_url         = "https://api.example.com/v1"
api_base_url     = "https://auth.example.com/v1"
api_backend      = "responses"
api_key / env_key / auth_provider
auth_scheme      = "bearer" | "x_api_key"
context_window   = 200000
context_windows  = [...]
max_completion_tokens = 8192
temperature / top_p
reasoning_effort / reasoning_efforts / supports_reasoning_effort / reasoning_summary
model_family, agent_type, hidden, name, description, notice
supports_backend_search, stream_tool_calls
```

The merge rules already handle provider→model inheritance for URL, backend, headers, query params,
env headers, context window and body cap, with the model overriding per key. Keep those rules.

Trust rules are already correct and should not be weakened:

- `config_override.rs` strips `model_providers`, `auth_provider`, `auth_provider` command tables from
  untrusted patches and remote/campaign layers.
- The `DEEPSEEK_BUILD_CONFIG` overlay allowlist (`OVERLAY_ALLOW_PATHS`) does not include
  `model_providers`; unknown tables are dropped fail-closed.
- `model_providers` is documented as a `user`-tier key only.

### 2.2 Additions

| Field | Table | Type | Why |
|---|---|---|---|
| `credential` | `[model_providers.<id>]` and `[model.<id>]` | `"saved" \| "env" \| "inline" \| "auth_provider" \| "auto"` (default `auto`) | Makes the credential source explicit and lets the resolver fail closed instead of guessing; `auto` keeps today's precedence |
| `auth_scheme` | provider and model | `"bearer" \| "x_api_key"` | Messages needs `x_api_key` by default; gateways may need Bearer. Model value wins |
| `anthropic_version` | provider and model | string | Required Anthropic header; overridable for gateways and future dates |
| `thinking_mode` | `[model.<id>]` | `"adaptive" \| "budget" \| "none"` | Selects Anthropic adaptive vs `budget_tokens` vs disabled; avoids deprecated/rejected shapes |
| `thinking_budget_tokens` | `[model.<id>]` | integer | Only for `thinking_mode = "budget"`; must be < `max_completion_tokens` |
| `store` | provider and model | boolean (default false for Responses) | OpenAI retention opt-out; `false` is the privacy-preserving default |
| `tier` | `[model.<id>]` | `"cheap" \| "standard" \| "premium"` (optional) | Routing class, independent of wire model id; avoids hard-coding vendor names |
| `pricing` | `[model.<id>]` | `{ cache_hit, cache_miss, output }` USD/1M (optional) | Per-provider cost accounting; falls back to the existing `[ui.status_line.pricing.<model>]` table |
| `credential_host` | derived, not user-authored | string | Filled by the resolver from the URL that will actually carry the key; stored in session config and checked pre-send. Do not expose as a normal knob |

Do **not** add a separate `[providers]` table or a new config format. The existing
`[model_providers]` + `[model]` split is implemented, documented, trusted-layer aware and inherited by
the sampler. A second schema would duplicate merge logic and split the docs.

### 2.3 Example registry (all hosts user-authored; no vendor host is compiled in)

```toml
# DeepSeek (existing default, kept)
[model_providers.deepseek]
base_url    = "https://api.deepseek.com"
api_backend = "chat_completions"
env_key     = ["DEEPSEEK_API_KEY", "DEEPSEEK_BUILD_API_KEY", "OPEN_BUILD_API_KEY"]
context_window = 1000000

[model.deepseek-flash]
model          = "deepseek-flash"
model_provider = "deepseek"
api_backend    = "chat_completions"
tier           = "cheap"
context_window = 1000000

# Native Anthropic Messages
[model_providers.anthropic]
base_url         = "https://api.anthropic.com/v1"
api_backend      = "messages"
auth_scheme      = "x_api_key"
credential       = "saved"
context_window   = 200000
anthropic_version = "2026-10-21"

[model.claude-sonnet]
model            = "claude-sonnet-4-6"     # user's chosen model id
model_provider   = "anthropic"
api_backend      = "messages"
max_completion_tokens = 16000
thinking_mode    = "adaptive"
tier             = "premium"

# Native OpenAI Responses
[model_providers.openai]
base_url    = "https://api.openai.com/v1"
api_backend = "responses"
credential  = "saved"
store       = false

[model.gpt-codex]
model          = "gpt-6.3-astra"           # user's chosen model id
model_provider = "openai"
api_backend    = "responses"
context_window = 400000
tier           = "premium"

# A gateway that speaks Messages but authenticates with Bearer
[model_providers.msg-gateway]
base_url         = "https://gateway.example/v1"
api_backend      = "messages"
auth_scheme      = "bearer"
env_key          = "GATEWAY_API_KEY"
anthropic_version = "2026-10-21"
```

### 2.4 Validation rules

- Reject or warn on a non-`http(s)` scheme; keep the existing loopback allowance for tests.
- Require `base_url` to parse with `url::Url`; derive the host once and reuse it for binding.
- If both `base_url` and `api_base_url` are set and point at different hosts, treat the credential as
  bound to the **auth URL host** and require an explicit `credentials_for = ["host-a","host-b"]` before
  allowing both. Default should be one host.
- `api_backend = "messages"` without `max_completion_tokens`: fail config validation with a clear
  message (Anthropic requires `max_tokens` and a high default is unsafe).
- `thinking_mode = "budget"` with `budget_tokens >= max_completion_tokens`: fail validation.
- `credential = "saved"` on a provider with no entry in `credentials.json`: warn at session start, do
  not fall back to a different provider's key.
- No built-in provider entries for Anthropic/OpenAI. Vendor hosts appear only in user config and tests.
  This keeps the egress invariant honest and avoids shipping new default destinations.

---

## 3. Credentials and key-to-host binding

### 3.1 Existing store — [SETTLED]

`crates/codegen/xai-grok-login/src/credentials_store.rs`:

- Path `<home>/credentials.json`, `version: 1`, `api_keys: BTreeMap<String, String>`, current id
  `"deepseek"`.
- Atomic write via `xai_grok_config::fs_atomic::write_user_file_atomically(path, json, Some(0o600))`,
  followed by `ensure_owner_only_permissions`.
- Load refuses any file with group/other bits, treats an empty file as "no key", preserves other
  provider entries on save, validates no empty/whitespace/control characters.
- `Credentials` has no `Display` and a redacting `Debug`; only `expose_secret()` returns the key.
- Precedence: `DEEPSEEK_API_KEY` → `DEEPSEEK_BUILD_API_KEY` → saved file
  (`xai-grok-login/src/auth_method.rs:51-79`).

The file was explicitly designed to grow to other providers ("Key id inside `api_keys`, so the shape can
grow to other providers"). Reuse it; do not add a keychain, a second file, or a new serialization format.

### 3.2 Per-provider API — [OPEN]

Add to `credentials_store.rs` (keeping the existing functions as thin wrappers):

```rust
pub fn load_api_key(provider_id: &str) -> Result<Option<String>, CredentialsError>;
pub fn save_api_key_for(provider_id: &str, key: &str) -> Result<PathBuf, CredentialsError>;
pub fn remove_api_key(provider_id: &str) -> Result<bool, CredentialsError>;
```

- `load_credentials()` keeps returning the `"deepseek"` entry for compatibility; new callers use
  `load_api_key(provider_id)`.
- `save_api_key_for` preserves every other entry (the current implementation already does this).
- Validate `provider_id` as a non-empty, `[A-Za-z0-9._-]+` key; never accept `/`, whitespace or a value
  that could collide with a TOML path.
- Do not store the host in the credentials file. The host is configuration, and the threat is runtime
  cross-provider leakage, not a local user editing their own config. Binding is computed from the
  provider registry at resolve time and checked pre-send.
- Keep the file at version 1. Unknown ids are inert, so an older binary ignores new provider entries
  instead of failing.

### 3.3 Key-to-host binding — [OPEN], correctness-critical

#### The leak to close

`xai-grok-shell/src/agent/config.rs::resolve_credentials` (around lines 3930-3995) resolves:

1. model `api_key`/`env_key`;
2. cached auth-provider token;
3. session token, only when `may_receive_session(&base_url)`;
4. **`read_xai_api_key_env()` for any model whose `base_url` is not otherwise authenticated.**

Step 4 sends the first-party `DEEPSEEK_API_KEY` (or saved `"deepseek"` key) to an arbitrary user-defined
`base_url`. A user who adds an Anthropic provider without its own key would ship the DeepSeek key to
`api.anthropic.com`. That is exactly the behavior the milestone forbids.

#### Design

Introduce a small binding type in `xai-grok-shell` (or `xai-grok-shell-base` if the sampler needs it
without a cycle):

```rust
pub struct CredentialBinding {
    pub provider_id: String,
    /// Lowercase host[:port] of the URL that may receive the key.
    pub host: String,
    pub source: CredentialSource, // Saved | Env | Inline | AuthProvider
}
```

Resolution rules:

| Credential source | Bound host | Presentation |
|---|---|---|
| Model/provider `api_key` (inline) | Host of the model's effective URL | Only to that host |
| Model/provider `env_key` | Host of the model's effective URL | Only to that host |
| Saved key `credentials.json[provider_id]` | Host of the provider's effective URL | Only to that host |
| Auth-provider command token | Host of the provider's effective URL | Only to that host |
| First-party `DEEPSEEK_API_KEY` / saved `"deepseek"` | **Only** the default DeepSeek provider's host (`api.deepseek.com` or the configured `[model_providers.deepseek].base_url` host) | Never to another provider |

Enforcement (two layers, both):

1. **Shell (`resolve_credentials`)**: compute the URL that will actually be used (`api_base_url` when
   the first-party key path is selected, else `base_url`), derive the host with `url::Url`, and return
   `ResolvedCredentials { api_key, base_url, auth_type, auth_scheme, binding: Option<CredentialBinding> }`.
   The first-party fallback is allowed only when the destination host equals the DeepSeek provider's
   registered host; otherwise return no key with a clear "no credential configured for provider X" error.
2. **Sampler (`SamplingClient::post` / `new`)**: add `SamplerConfig.credential_host: Option<String>` and
   refuse to build/send if `Url::parse(base_url).host_str()` does not match (case-insensitive, default
   port normalized). Return a dedicated `SamplingError::CredentialHostMismatch { provider, host }` whose
   message never contains the key. This is the last line of defense and is unit-testable without the
   shell.

Additional requirements:

- **Redirects.** `xai-grok-extra-ca::build_reqwest_client` does not set a redirect policy, so reqwest
  follows up to 10 redirects. Reqwest strips `Authorization` on cross-host redirects but does **not**
  know the custom `x-api-key` header. Set `redirect(reqwest::redirect::Policy::none())` for credential-
  bearing sampling clients, or validate every redirect hop. The existing mTLS path already forbids
  redirects for its model entries; make the rule universal for keyed requests.
- **Live bearer resolver.** `SamplerConfig.bearer_resolver` can replace the seed key per request
  (`client.rs:646-670`). Bind the resolver to the same provider/host; a resolver must not return a key
  for a different provider. Extend `SharedBearerResolver` metadata or resolve it from the same binding.
- **`env_http_headers` and `extra_headers`.** They are per-model/provider and are only sent to that
  model's URL by construction. Still, include the final header map in the host-mismatch assertion so a
  future global-header feature cannot silently bypass binding.
- **Error and log hygiene.** `SentCredential` already records whether a credential was sent; set
  `Missing` on a mismatch. Keep `scripts/key-leak-check.sh` green and add a wiremock test proving:
  - provider A key never appears on provider B's request (including after a 307 redirect to B);
  - `DEEPSEEK_API_KEY` is not sent to `https://api.anthropic.com/v1/messages`;
  - a saved provider key is sent only to that provider's host;
  - `Debug` of every config/credential struct prints `[REDACTED]`.
- **No key in URLs.** Reuse the existing rule that query params are persisted in sessions, so secrets
  must use `env_http_headers`, never `query_params`.

### 3.4 Credential stack — [DO NOT ADD]

| Avoid | Why | Use instead |
|---|---|---|
| OS keychain (`keyring`, `secret-service`, macOS Keychain) | Adds platform-native dependencies, breaks headless/container use, and contradicts the locked 0600 file decision (D13) | `credentials.json` 0600 with per-provider ids |
| `secrecy` / repo-wide `zeroize` | The key already lives in a process env var and in multiple `String`s; partial zeroization is security theater. `zeroize` remains a per-crate dependency of `xai-grok-agent` only | Existing redacting `Debug`, `SentCredential`, sanitizer and key-leak script |
| Storing keys in `config.toml` by default | Config is often copied/shared; docs already say prefer `env_key` over inline `api_key` | `env_key`, saved 0600 store, auth-provider command |

---

## 4. Automatic model routing

### 4.1 What already exists — [SETTLED]

`crates/codegen/xai-grok-sampler/src/model_routing.rs` is a complete, tested policy:

- `ModelRoutingPolicy::{Off,Low,High,Auto}` (serde snake_case).
- `ModelRoutingConfig { policy, flash_model, pro_model, pro_effort, flash_effort, manual_override }`,
  currently defaulting to `deepseek-flash` / `deepseek-v4-pro`.
- `classify_turn`: complex if the conversation already contains assistant tool calls or tool results;
  else complex if the last user message is ≥400 chars, contains a code fence / `fn ` / `panic`, or a
  marker from a fixed list (`debug`, `refactor`, `architect`, `implement`, `analyze`, `explain`, `why `,
  `design`, `migrat`, `optimi`, `stack trace`, `investigate`, `review`, `root cause`, `step by step`).
- `resolve_route`: manual override wins; `Off` returns `None`; `Low`/`High` force a route; `Auto` uses
  the classifier.
- `SamplingClient::route_turn` exists (`client.rs:611`) but has **no caller**.
- Every session construction site sets `model_routing: Default::default()`
  (`sampler_turn.rs:729`, `agent/config.rs:4328`, `agent/subagent/mod.rs:779`, `tools/config.rs:212`).

### 4.2 Make it provider-aware — [OPEN]

Replace the two DeepSeek slug fields with provider-qualified targets while keeping the same pure policy:

```rust
pub struct RouteTarget {
    /// Catalog key (`[model.<id>]`), used for pricing and display.
    pub catalog_id: String,
    /// Wire model id sent in the request.
    pub model: String,
    /// Provider id (`[model_providers.<id>]`), for credentials and host binding.
    pub provider_id: String,
    pub reasoning_effort: Option<ReasoningEffort>,
    pub thinking: bool,
}

pub struct ModelRoutingConfig {
    pub policy: ModelRoutingPolicy,
    pub cheap: RouteTarget,
    pub strong: RouteTarget,
    pub manual_override: Option<RouteTarget>,
}
```

A route is resolved before `SamplingConfig` is assembled. `sampler_turn.rs` then swaps the whole target
(model, provider, API backend, credentials, host binding, effort, thinking) — not just the model string.
This matters: a route may cross providers, so `api_backend`, `base_url`, `auth_scheme`, credential and
pricing all change together.

Config (user-tier):

```toml
[models.routing]
policy = "auto"          # off | low | high | auto
cheap  = "deepseek-flash"
strong = "claude-sonnet" # catalog ids, each resolved through its [model.<id>] entry
strong_effort = "high"
cheap_effort  = "none"   # thinking disabled

# Optional per-target override if the catalog entry's provider is not the one to use:
[models.routing.targets.deepseek-flash]
provider = "deepseek"
model    = "deepseek-flash"
effort   = "none"

[models.routing.targets.claude-sonnet]
provider = "anthropic"
model    = "claude-sonnet-4-6"
effort   = "high"
```

Keep the config small: `cheap`/`strong` are catalog ids; the catalog entry already names the provider,
wire model, backend and capabilities. A separate targets table is optional. If the user sets no
routing table, `policy = "off"` preserves today's behavior.

### 4.3 Classification — [SETTLED] heuristics, [OPEN] optional token estimate

Do not add an ML classifier, an extra model call, or vendor tokenizers. The classifier runs on every
turn and must be free and local. The existing heuristics are the right first version. If token-aware
length is desired, the workspace already has `xai-token-estimation`; use its estimate, not
`tiktoken-rs` (provider-specific vocabularies, large data files, and wrong for Claude/GPT alike).

### 4.4 Visible, reversible cost control — [OPEN]

- **Pin handling.** `/model` and `/effort` set `manual_override` (or a session pin) and routing must
  never override it. Persist the pin in session state with the existing model/effort persistence path
  (`PersistenceMsg::CurrentModel` / `reasoning_effort`); resume restores it.
- **`/route`** shows the policy, cheap/strong targets, and the effective decision for the next turn;
  `/route off` clears routing, `/route auto` enables it, `/route cheap|strong` pins a target. The command
  must be reversible in one step.
- **`Route` status-line item.** Add `StatusLineItem::Route`. `StatusLineItem` is a `strum` enum
  (`xai-grok-status-line/src/config.rs:345`); add the variant with `varies_mid_turn() == false` (the
  route is decided before the turn, like `Model`/`Effort`), and document it in `25-status-line.md`. Recommended payload under a new optional field in
  `StatusLineContext`:
  ```json
  "route": { "policy": "auto", "decision": "cheap", "model": "deepseek-flash",
             "provider": "deepseek", "pinned": false }
  ```
  Additive fields do not bump `STATUS_LINE_SCHEMA_VERSION`.
- **Per-model cost accounting.** `PricingTable` (`xai-grok-status-line/src/pricing.rs`) is keyed by model
  id and defaults to two DeepSeek models. Extend the key to the catalog id (globally unique) and allow
  `[model.<id>.pricing]` overrides so two providers can both expose a model called `sonnet` without
  colliding. The session usage ledger must accumulate per catalog id; `StatusLineCost.total_cost_usd`
  stays the sum, and an optional per-model breakdown can be added without breaking the schema. The
  existing "estimate" labeling (`~$… est.`) stays.
- **No silent routing.** Every routed turn emits the existing sampling log breadcrumb plus the status
  line; an `Off` policy is indistinguishable from today.

### 4.5 Routing — [DO NOT ADD]

| Avoid | Why |
|---|---|
| An LLM call to classify each turn | Doubles cost/latency and adds a destination; the classifier must be free |
| `tiktoken-rs` / provider tokenizers | Wrong across providers, large static tables, no value over char/turn heuristics |
| Hard-coded vendor model ids in defaults | Breaks the registry model; route targets are user config |
| Removing `/model`/`/effort` in favor of routing | The pin is the reversibility guarantee; manual switch stays |

---

## 5. Product rename mechanics

### 5.1 Brand constants — [OPEN], one file

`crates/codegen/xai-grok-brand/src/lib.rs` is the single source of truth. Change it to:

| Constant | New value | Legacy handling |
|---|---|---|
| `NAME` | `"open-build"` | Binary, `--version`, window title, User-Agent product |
| `CONFIG_DIR_NAME` | `".open-build"` | Read `~/.deepseek-build` as a fallback (see 5.3) |
| `PROJECT_DIR_NAME` | `".ob"` | `LEGACY_PROJECT_DIR_NAMES = [".deepseek", ".grok"]` |
| `SYSTEM_CONFIG_DIR` | `"/etc/open-build"` | Read `/etc/deepseek-build` only if the new dir is absent |
| `ENV_PREFIX` | `"OPEN_BUILD"` | `LEGACY_ENV_PREFIXES = ["DEEPSEEK_BUILD"]` |
| `HOME_ENV_VAR` | `"OPEN_BUILD_HOME"` | `LEGACY_HOME_ENV_VARS = ["DEEPSEEK_BUILD_HOME"]` |
| `HEADER_PREFIX` | `"x-open-build"` | Old `x-deepseek-build` headers are outbound-only; no inbound dependency |
| New: `ACP_NAMESPACE` | `"open-build"` | `LEGACY_ACP_NAMESPACE = "deepseek-build"` for inbound parsing |
| New: `API_KEY_ENV_VAR` | `"OPEN_BUILD_API_KEY"` | Fall back to `DEEPSEEK_BUILD_API_KEY`, then `DEEPSEEK_API_KEY` |

Add an environment lookup helper next to `env_var`:

```rust
/// New name first, then each legacy prefix, first set wins. Never logs the value.
pub fn env_var_os(suffix: &str) -> Option<std::ffi::OsString>;
pub fn env_var_string(suffix: &str) -> Option<String>; // trims, blank = unset
```

Update `xai-grok-env::registry` (`FIRST_PARTY_CREDENTIAL_ENV_VARS`) and every static env-name call site to
use the helper where the suffix is literal. Keep `env_var(suffix)` for user-facing error text; it must
print the new name first and mention the legacy fallback only where a user needs it.

### 5.2 Environment-variable precedence — [OPEN]

Document and test one order; do not let each call site improvise:

1. `OPEN_BUILD_<SUFFIX>` (new primary; `OPEN_BUILD_API_KEY` for auth)
2. `DEEPSEEK_BUILD_<SUFFIX>` (legacy branded fallback; `DEEPSEEK_BUILD_API_KEY`)
3. `DEEPSEEK_API_KEY` (original legacy fallback for auth only)
4. Provider-specific `env_key` / saved `credentials.json[provider_id]`
5. No key → one clear error naming `OPEN_BUILD_API_KEY` and the saved-file path

Important: for **non-default providers**, the first-party fallbacks (2 and 3) must not apply; only the
provider's own `env_key`/saved key may be used. That is the key-to-host rule from §3.

The current constants are misleadingly named: `XAI_API_KEY_ENV_VAR = "DEEPSEEK_API_KEY"` and
`LEGACY_XAI_API_KEY_ENV_VAR = "DEEPSEEK_BUILD_API_KEY"` with comments that still say `XAI_API_KEY` /
`GROK_CODE_XAI_API_KEY` (`xai-grok-login/src/auth_method.rs:14-19`). Rename the Rust identifiers and fix
the comments in the same change; the runtime override (`RUNTIME_API_KEY`) must key off the new primary
name.

### 5.3 Config home and project directory — [OPEN]

`xai-dirs/src/lib.rs` resolves `<home>/<CONFIG_DIR_NAME>` and exposes `GrokHomeSource`. Add a
`LegacyHomeDefault` source and this precedence:

1. `OPEN_BUILD_HOME` (verbatim)
2. `DEEPSEEK_BUILD_HOME` (legacy env, warn once)
3. `~/.open-build` if it exists
4. `~/.deepseek-build` if it exists (use in place; warn "using legacy config dir; move it to ~/.open-build")
5. `~/.open-build` (create)

This keeps `config.toml`, `credentials.json`, `auth.json`, sessions, MCP tokens and logs together. A
one-shot `open-build migrate` command can copy the legacy dir later; do not auto-move files during a
release upgrade. `grok_home()`'s `OnceLock` is process-wide and test-sensitive; add tests for all five
branches using the existing temp-home pattern.

Project-local config: `brand::project_dir_names()` must become `[".ob", ".deepseek", ".grok"]`. Five
crates already resolve through `xai-grok-brand` (BRAND-01…03); verify each with a test, including the
precedence when both `.ob` and `.deepseek` exist (`.ob` wins).

### 5.4 ACP namespace — [OPEN]

The namespace is currently hard-coded as quoted `"deepseek-build/..."` in **1,093 occurrences** across
Rust sources (3,177 occurrences of the bare string `deepseek-build` overall). Replace literals with one
of:

- `brand::acp_method("queue/remove")` (runtime format), or
- `concat!(brand::ACP_NAMESPACE, "/queue/remove")` where a `&'static str` is required.

Rules:

- Outbound methods, `_meta` keys and capability names advertise `open-build/*`.
- Inbound parsing accepts both `open-build/*` and `deepseek-build/*` for one release, so an older
  pager/editor client does not break mid-upgrade. In-tree pager and shell ship together, so this is
  cheap insurance, not a long-term compatibility promise.
- Rename the fake schema URL `https://deepseek-build/grok/plugin-index.schema.json` to the new namespace.
- `branding_surface` (`crates/codegen/xai-grok-pager-bin/tests/branding_surface.rs`) and the egress
  `--strict` gate must assert the new namespace and the absence of the old one outside explicit legacy
  fallback code.

### 5.5 Binary, installer, release, container — [OPEN]

| Surface | Change |
|---|---|
| `xai-grok-pager-bin/Cargo.toml` | `default-run = "open-build"`; `[[bin]] name = "open-build"` |
| `install.sh` | `TARGET_FILE="$INSTALL_DIR/open-build"`; shortcut `ob` (mirror the existing `dsb` logic: never clobber a real file); uninstall removes only the `ob` symlink it owns. Consider leaving existing `deepseek-build`/`dsb` files untouched and printing a one-line note |
| `.github/workflows/release.yml` | Artifact names `open-build-<ver>-<target>.tar.gz`; every `--version` assertion; tarball contents; `SHA256SUMS`; release title/notes; container image name |
| `docker/Dockerfile` | title label, doc dirs, `/usr/local/bin/open-build`, `ob` symlink, `ENTRYPOINT` |
| `packaging/homebrew/deepseek-build.rb` | Rename formula/file to `open-build.rb`; binary and test assertions |
| `install.ps1` | Binary name, zip name, shortcut |
| README / user guide | Product name, config path, env names, uninstall, non-affiliation text; keep upstream attribution and NOTICE files |
| Version | Workspace `version = "0.2.0"` (release workflow already accepts `v*`; prerelease `-rc` suffixes stay prereleases) |

Do not rename internal `xai-grok-*` crates/packages (D2). Do not rename upstream attribution text.

### 5.6 Internal `GROK_*` environment names — [OPEN], mechanical, last

The milestone requirement includes the 435 internal names / 1,529 occurrences / 284 files listed in
`docs/INTERNAL-GROK-ENV-NAMES.md`. Plan it as a codemod, not hand edits:

1. Generate a rename map from the existing doc/script (the doc already classifies literal vs
   identifier vs test-only). Target prefix: `OPEN_BUILD_` (or `OB_` only if a name exceeds practical
   length; prefer one prefix for consistency). Keep `GROK_*` names that are external protocol fields or
   upstream identifiers only if they are genuinely not env vars; the doc's classification says which.
2. Apply per area in separate commits: config/env crates → sampler/shell → pager → tests/fixtures →
   scripts/evals → CI (`GROK_VERSION` → `OPEN_BUILD_VERSION`) → docs.
3. No legacy fallback: these names are internal and the doc says no shipped doc/`--help`/error message
   names them. Update `scripts/evals`, `TESTING.md`, `scripts/*.sh` in the same change.
4. Gate: `cargo check` per area, `cargo test --workspace` at the end, `branding_surface`, and
   `scripts/check-egress.sh --strict` (which should now also flag leftover `GROK_` branding where
   appropriate — be careful not to flag upstream attribution or proto field names).

This is the largest diff in the milestone and the least coupled to features. Do it after the backend
restore (so restored files are renamed once) and after the surface rename (so new code is born with
`OPEN_BUILD_*` names), then leave it behind.

### 5.7 Gates and docs that must move with the rename

- `scripts/check-egress.sh` SOFT pattern currently covers `x.ai/|Grok Build|SuperGrok|grok-[0-9]`.
  After the rename it must also treat `deepseek-build` / `DEEPSEEK_BUILD` / `DEEPSEEK_API_KEY` as
  legacy branding, with auditable `egress-allow:` markers on the intentional fallback lines and tests.
  HARD patterns stay as-is (no xAI/telemetry hosts).
- `branding_surface` integration test: binary name, version string, config dir, help text, env names.
- `keys: scripts/key-leak-check.sh` with a fake key after every credential-touching phase.
- `26-config-reference.md` is hand-edited; update the model/provider/routing/status-line rows and the env
  names. `config_docs` (`--features config-docs`, `xai-grok-shell`) enforces registered keys; arbitrary
  provider sub-keys still need manual rows.
- `25-status-line.md` for the `Route` item; `11-custom-models.md` for the new provider fields;
  `docs/INTERNAL-GROK-ENV-NAMES.md` regenerated or deleted at the end.
- `AGENTS.md` §0 snapshot and `DECISIONS.md` D1/D2/O4 need a new dated entry: `open-build` is the
  product, internal crates stay `xai-grok-*`, legacy env/config fallbacks are temporary.

### 5.8 Rename blast radius (measured 2026-12-11)

| Item | Count |
|---|---:|
| Rust occurrences of `deepseek-build` (all contexts) | 3,177 |
| Quoted `"deepseek-build/...` ACP method strings | 1,093 |
| `DEEPSEEK_BUILD_` occurrences in Rust | 1,669 |
| Distinct `DEEPSEEK_BUILD_*` names | 149 |
| Internal `GROK_*` names / occurrences / files | 435 / 1,529 / 284 |
| Release/install/container/doc files naming `deepseek-build` | ~15 + docs |

Budget this as one dedicated phase with a mechanical script and per-area commits; do not mix it with
feature diffs.

---

## 6. Dependencies

### 6.1 Recommended stack for the new capabilities (all already in the tree)

| Technology | Locked version | Purpose in this milestone | Why this one |
|---|---|---|---|
| `reqwest` | 0.12.24 | HTTPS/SSE for all three backends | Existing, TLS policy centralized, retry/idle-timeout integration already proven |
| `eventsource-stream` | 0.2.3 | SSE framing | Existing; only maintained release; BOM workaround already in place |
| `async-openai` (patched fork) | 0.33.1 @ `95b52eb` | Responses wire types only | The restored code compiles against it; `responses` feature already enabled; no runtime HTTP use |
| `serde` / `serde_json` | 1 / 1 | Wire types, TOML/JSON, replay ordering | Existing |
| `toml` / `toml_edit` | 0.9.12 / 0.22 | Provider registry + docs edits | Existing |
| `url` | 2.5.8 | Host derivation/normalization for key binding | Existing; do not hand-parse |
| `http` | 1 | Header names/values | Existing |
| `futures-util` / `async-stream` | 0.3 | Stream transforms | Existing |
| `wiremock` / `mockito` / `axum` | 0.6.5 / 1 / 0.8 | Wire tests for three backends and host binding | Existing test infrastructure |
| `zeroize` | 1 (only `xai-grok-agent`) | Not expanded | Existing per-crate use; no repo-wide change |

### 6.2 What NOT to add — [DO NOT ADD]

| Avoid | Why | Use instead |
|---|---|---|
| `async-openai` upgrade to upstream 0.43.0 (latest, 2026-11-01) | Major type-surface change; the patched fork is what the restored code targets; `ReasoningTextContent`/event enums move; would turn a restore into a migration | Keep 0.33.1 for this milestone; schedule an upgrade as its own change with the tolerant decoder in place |
| Anthropic SDK crates (`anthropic-sdk-rust`, `anthropic-ai-sdk`, `threatflux-anthropic-sdk`, the deprecated `anthropic` name) | No stable official Rust SDK; community clients bring their own HTTP/retry/auth models and may add telemetry/egress assumptions; we already have exact wire types | Restore `sampling-types/src/messages.rs` and the hand-rolled client |
| `reqwest-eventsource`, `reqwest-sse`, or a second SSE parser | Duplicates `eventsource-stream`, splits the BOM/error handling | Existing `eventsource-stream` |
| `reqwest` 0.13 unification with MCP | Breaks the sampler's TLS/CA/pooling assumptions; MCP is intentionally quarantined on 0.13 | Keep both majors |
| OS keychain / `keyring` | Platform deps, headless/container breakage, contradicts D13 | 0600 `credentials.json` |
| `secrecy`, repo-wide `zeroize` | False sense of security; keys already in env/strings; existing redaction is the real control | Existing redacting `Debug`, sanitizer, key-leak script |
| `tiktoken-rs` / tokenizer crates | Wrong vocabulary across providers; large data files | `xai-token-estimation` or char/turn heuristics |
| An ML routing classifier or an extra model call | Cost/latency per turn, new egress, non-deterministic | Existing heuristics in `model_routing.rs` |
| Any telemetry/APM/metrics crate (OpenTelemetry, Sentry, Mixpanel, `prometheus` remote push) | Violates the egress invariant; local `tracing`/in-process counters are enough | Existing local logging |
| A model-catalog fetch on startup | New outbound destination; D10 forbids it | Embedded `default_models.json` + user `[model.*]` |
| Shipping built-in Anthropic/OpenAI provider entries | Makes new hosts compiled-in defaults and weakens the "only configured providers" claim | User-authored `[model_providers]` examples in docs/tests only |
| A second provider config table (`[providers]`) | Duplicates merge/trust/inheritance logic and docs | Extend `[model_providers]` + `[model]` |
| `windows`/`security-framework` credential APIs | Platform-specific; not needed | File store |

### 6.3 Version compatibility

| Package A | Compatible with | Notes |
|---|---|---|
| `async-openai` 0.33.1 @ `95b52eb` | Rust 1.94.0, edition 2024, `serde` 1 | Keep the `[patch.crates-io]` entry; `responses` feature already on. `ResponseStreamEvent` has no unknown-variant catch-all — decoder must be tolerant |
| `eventsource-stream` 0.2.3 | `futures-util` 0.3, `reqwest` 0.12 | BOM bug workaround required |
| `reqwest` 0.12.24 | rustls 0.23 via `xai-grok-extra-ca` | Do not use `reqwest::Client::builder()` directly; go through `build_reqwest_client` |
| `reqwest` 0.13.4 (MCP only) | `rmcp` 3.4 | Do not unify with the sampler's 0.12 |
| `toml` 0.9.12 | `toml_edit` 0.22 | Config parsing and doc edits |
| `url` 2.5.8 | all | Host comparison must lowercase and strip default ports |
| Rust 1.94.0 | pinned `rust-toolchain.toml` | Do not bump |

### Cargo manifest changes

**No new workspace dependencies are required.** Changes are limited to:

- restoring `pub mod messages;` in `xai-grok-sampling-types` and the corresponding feature/visibility;
- no change to the `[patch.crates-io] async-openai` entry;
- optionally adding `xai-token-estimation` as a dependency of the sampler/shell only if routing uses a
  token estimate (it is already a workspace member, so no version change).

---

## 7. Integration points by crate

| Crate / file | Responsibility in this milestone |
|---|---|
| `xai-grok-sampling-types` (`types.rs`, `lib.rs`, `messages.rs`, `conversation/messages.rs`, `conversation/responses.rs`) | Restore `ApiBackend` variants, Anthropic wire types, request builders, `rs` re-export |
| `xai-grok-sampler` (`client.rs`, `config.rs`, `stream/*`, `actor/request_task.rs`, `model_routing.rs`) | Restore two stream transforms and client paths; tolerant decoders; `credential_host`; provider-aware route targets |
| `xai-grok-shell` (`agent/model_providers.rs`, `agent/config.rs`, `session/acp_session_impl/sampler_turn.rs`, `agent/model_catalog.rs`) | Provider schema additions; `resolve_credentials` binding; assemble provider-aware `SamplingConfig`; wire `route_turn`; `/route` command handler |
| `xai-grok-login` (`credentials_store.rs`, `auth_method.rs`) | Per-provider key load/save/remove; new env precedence with legacy fallbacks |
| `xai-grok-status-line` (`config.rs`, `context.rs`, `pricing.rs`) | `Route` item; optional `route` payload; pricing keyed by catalog id; per-model breakdown |
| `xai-grok-pager` / `xai-grok-pager-bin` | `/route` UI, pin persistence, status line rendering, `branding_surface` updates |
| `xai-grok-brand` | All new constants, env/ACP helpers |
| `xai-dirs` / `xai-grok-env` | Legacy home resolution; env-name helper; `FIRST_PARTY_CREDENTIAL_ENV_VARS` |
| `xai-grok-shell-base` (`util/mod.rs`) | Generalize `is_xai_api_url` host matching to provider host binding (or add a sibling helper) |
| `scripts/check-egress.sh`, `scripts/key-leak-check.sh`, `branding_surface` | New branding/namespace assertions; host-binding leak tests |
| `.github/workflows/release.yml`, `install.sh`, `install.ps1`, `docker/Dockerfile`, `packaging/homebrew/*` | Binary/artifact/container/formula rename |
| `crates/codegen/xai-grok-pager/docs/user-guide/` | `11-custom-models.md`, `25-status-line.md`, `26-config-reference.md` updates |

---

## 8. Recommended build order

The ordering is dependency-driven, not preference-driven. Each phase ends with the named gate.

### Phase A — Restore the two backends (no behavior change to the default)

1. `git show 1eeb322d^:<path>` for the five deleted modules and the deleted `client.rs` sections.
2. Restore `ApiBackend::{Responses,Messages}` and the three method bodies.
3. Restore `stream/mod.rs` exports and both dispatch sites.
4. Add the tolerant SSE decoders (do this while the code is fresh; it is the main forward-compat risk).
5. Add `anthropic-version`, `max_tokens` validation and `store:false`; keep Chat Completions as the
   default for every existing model.

**Gate:** `cargo test -p xai-grok-sampling-types --lib`, `cargo test -p xai-grok-sampler --lib`,
wiremock tests for all three backends, `cargo check -p xai-grok-pager-bin`.

**Why first:** it is a revert against a known commit, touch-minimal, and every later phase builds on the
backend type. Doing it after a rename would reintroduce old names into restored files.

### Phase B — Product surface rename

Brand constants, env helper + legacy fallbacks, config-home fallback, project-dir fallback, ACP
namespace constants/helpers, binary/installer/release/container/formula, user-guide and gate updates.

**Gate:** `branding_surface`, `scripts/check-egress.sh --strict`, `scripts/test-install.sh`,
`actionlint`, an install-from-fake-release run, and a manual check that `OPEN_BUILD_API_KEY` still finds
a `DEEPSEEK_API_KEY`-only environment.

**Why second:** every later line of new code should use `open-build`/`OPEN_BUILD_*`; renaming afterwards
would mean writing dead names and editing the new code twice.

### Phase C — Internal `GROK_*` env codemod

Mechanical per-area commits, no behavior change, no fallback.

**Gate:** workspace compile + targeted tests after each area; full `cargo test --workspace` at the end.

**Why third:** restored files are now present, and the surface rename is done. This is the largest diff;
isolate it before feature work so review diffs stay comprehensible.

### Phase D — Provider registry + per-provider credentials

Schema additions (`credential`, `auth_scheme`, `anthropic_version`, `thinking_mode`,
`thinking_budget_tokens`, `store`, `tier`, `pricing`), the per-provider credentials API, inherited
defaults, validation, and the user-guide/config-reference rows.

**Gate:** config parse/merge tests, credentials-store tests (0600, preservation of other entries,
insecure-permission refusal), a config-docs pass with `--features config-docs`.

**Why fourth:** key-to-host binding and routing both need a provider id and a resolved URL.

### Phase E — Key-to-host binding

`CredentialBinding` in the resolver, `credential_host` in `SamplingConfig`, pre-send assertion,
redirect policy, live-bearer-resolver binding, leak tests.

**Gate:** the wiremock host-leak suite, `scripts/key-leak-check.sh`, and a live smoke with two fake
providers proving no cross-host key.

**Why fifth:** it is the security invariant of the milestone; it must land before routing can move a
turn across providers.

### Phase F — Routing, `/route`, `Route`, per-model cost

Provider-aware `RouteTarget`, `[models.routing]`, pin handling, status-line item, pricing keyed by
catalog id, cost accounting.

**Gate:** `model_routing` unit tests, status-line payload tests, a pty/UAT turn showing the routed model
and cost, and a revert test (`/route off` / `/model` pin restores the configured model).

**Why last:** it depends on backends, registry and credentials all being correct.

### Phase G — Final gate

`cargo fmt --all --check`, clippy 0 errors, full workspace test, `config-docs`, `check-egress.sh
--strict`, `key-leak-check.sh`, `test-install.sh`, a release dry run on a throwaway tag, and a live smoke
on each of the three backends with throwaway keys.

---

## 9. Open questions / gaps

1. **Anthropic API version to pin.** The docs show `2026-10-21` in current examples and
   `2023-06-01` as the baseline. Pick a tested date when implementing, expose
   `anthropic_version`, and record the choice. Do not let it float silently.
2. **Anthropic thinking capability matrix.** Adaptive vs manual support varies by model and changes
   between generations. The per-model `thinking_mode` field is the escape hatch; a future
   `/v1/models`-style capability fetch is out of scope (no new egress).
3. **OpenAI Responses forward compatibility.** The pinned 0.33.1 enum is broad but not current. The
   tolerant decoder is mandatory; decide whether to preserve unknown output items as raw JSON for replay
   or drop them with a warning. Preserving is safer for stateless continuity.
4. **`phase` on OpenAI assistant messages.** The current API documentation mentions replaying assistant
   `phase` values. The pinned 0.33.1 message type may not carry the field. Verify during implementation;
   if it is required, extend the local shadow type or upgrade async-openai as a separate change.
5. **`cache_write_tokens`.** Current OpenAI usage includes it; the pinned struct ignores it. If cost
   accounting needs cache writes, add an optional raw usage shadow; not required for the first version.
6. **Migration UX for `~/.deepseek-build`.** Using the legacy dir in place is safe but leaves the old
   name visible. Decide whether to ship a `migrate` command now or document a manual move.
7. **ACP external clients.** In-tree clients are renamed together; an out-of-tree ACP client that keys
   on `deepseek-build/*` will break unless the legacy inbound parse is kept. It is cheap to keep for one
   release; decide the removal date.
8. **Theme names.** `deepseek_day` / `deepseek_monokai` modules are internal, but the theme labels are
   user-visible. Renaming them is cosmetic; include or defer explicitly.

---

## Sources and confidence

| Source | What was verified | Confidence |
|---|---|---|
| Repository source at `open-build` (freeze `75246e38`) | All integration points, existing types, config parser, credentials store, routing module, status line, rename blast radius | HIGH (read directly) |
| `git show 1eeb322d^:<path>` | Deleted Messages/Responses implementations, line counts, thinking-signature mapping, cache breakpoints, usage mapping | HIGH (git object) |
| `Cargo.lock` and `~/.cargo/git/checkouts/async-openai-.../95b52eb` | Locked versions; `ResponseStreamEvent`/`ResponseUsage`/`OutputItem` shapes; no unknown-variant catch-all | HIGH (compiled dependency) |
| Anthropic official docs: `platform.claude.com/docs/en/api/messages`, `/api/messages-streaming`, `/build-with-claude/extended-thinking`, `/build-with-claude/thinking-tool-workflows`, `/build-with-claude/tool-use/overview` (fetched 2026-12-11) | Endpoint, required headers, body fields, content blocks, SSE events/deltas, usage buckets, thinking/tool_choice constraints, cache breakpoints | MEDIUM (web source; cross-checked against deleted code, which agrees on shape) |
| OpenAI official docs: `developers.openai.com/api/docs/guides/streaming-responses`, `/api/docs/guides/conversation-state`, `/api/docs/guides/reasoning`; OpenAI OpenAPI spec at `github.com/openai/openai-openapi` (fetched 2026-12-11) | `/responses`, streaming event union, usage fields, `store` default, stateless replay, encrypted reasoning, flat function tools, reasoning effort values | MEDIUM (web source; event names cross-checked against pinned crate and spec) |
| `crates.io` API for `async-openai` (latest 0.43.0, 2026-11-01) and `eventsource-stream` (latest 0.2.3, 2022-02-17) | Current crate versions vs pinned versions | HIGH (registry metadata) |
| GSD research seam (`research-plan`, `research-store`, `classify-confidence`) | Cached digests for the four research questions; web/curated sources classified MEDIUM | — |

---

*Stack research for: v0.2.0 Open Build multi-provider additions*
*Researched: 2026-12-11*
