# Architecture Research — open-build: provider registry, native backends, key-to-host binding, routing, rename

**Domain:** existing Rust terminal coding agent (95 workspace members, 81 product crates under
`crates/codegen/`)
**Researched:** 2026-12-11
**Base:** `open-build` @ `9ebea7a1` (freeze ancestor `75246e38`; `v0.1.0` is unpublished)
**Confidence:** HIGH for every placement claim grounded in a file/line read in this session.
MEDIUM where the item is a schema, UX, or policy decision the planner must lock; those are flagged
inline.

---

## 0. One-page answer

| Question | Recommendation |
|---|---|
| (a) Where the provider registry lives | **Definitions: one new leaf crate `xai-grok-providers`** (schema, parsing, validation, `HostBinding`, provider-scoped model catalog). **Runtime catalog stays in `xai-grok-shell`** (`Config.model_providers` → `ModelEntry`/`ModelsManager`). `xai-grok-models` keeps only the embedded defaults. No network model discovery. |
| (b) How the sampler hosts three backends | Restore the three-variant `ApiBackend` and the adapter seam that existed before `1eeb322d`, under the existing contract: `ConversationRequest`/`ConversationResponse`/`TokenUsage` remain the **only** types `xai-chat-state` sees; provider wire types and SSE transforms live in `xai-grok-sampling-types` wire modules and `xai-grok-sampler` backend modules. The old implementation is recoverable from `1eeb322d^` (about 10k lines across 8 files). |
| (c) Where key-to-host binding is enforced | **Single transmission choke point: `xai-grok-sampler::client::SamplingClient::build_json_request`** (`client.rs:920`), the last header/URL assembly step for both the non-stream (`:904`) and stream (`:1047`) paths. The binding is captured in `SamplingClient::new` (`:427`). Resolution sites fail closed first; the choke point catches anything that slips through. Redirects are disabled on the sampling clients. |
| (d) How routing hooks in | The **session** owns the decision. Decide once per user prompt at `SessionActor::run_turn_via_sampler` entry (`sampler_turn.rs:1692`), before `prepare_sampler_for_turn`; mutate `request.model`/`reasoning_effort`; pass a per-request `SamplerConfig` override for the routed model. Delete the sampler-side routing opinion (`SamplingClient::route_turn`, `model_routing_policy`, `SamplingConfig.model_routing`). `/route` is an ACP `SetSessionConfigOption` (`CONFIG_ID_MODEL_ROUTING`), a pager-local slash command, and a new `Route` status-line item. Pin and policy persist in the session file. |
| (e) Per-model cost | The ledger already has `UsageLedger.by_model` (`usage.rs:107`). Route-key the ledger by the model actually sent (not only the provider echo), carry per-model buckets into `StatusLineContext` and the headless result, price each bucket with `PricingTable`, and change unknown-model pricing from "fall back to DeepSeek Pro rates" to "no estimate" (amends D14). |
| (f) Rename blast radius | Flip the eight brand constants and add `ACP_NAMESPACE`; mechanical sweep of roughly 1,074 `deepseek-build/` ACP literals, 86 `x-deepseek-build` header literals, 1,609 `DEEPSEEK_BUILD_*` occurrences, 51 `.deepseek-build` literals, and the 435 internal `GROK_*` names; config-home read fallback; release/installer/docs/evidence names. Land it first so feature code is written once under the final names. |

**Build order in one line:** Rename → Provider registry + credentials + key binding → Native
backends → Routing + pins + `/route` + `Route` + per-model cost → super-harness (adjacent) → final
gate/evidence/release. Dependencies are detailed in §11.

---

## 1. Standard architecture

### 1.1 System overview after the milestone

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ Composition root  `open-build`  (package `xai-grok-pager-bin`)               │
│  TUI `xai-grok-pager`                 headless `pager/src/headless.rs`        │
└───────────────┬──────────────────────────────────────┬───────────────────────┘
                │ ACP (in-process or leader IPC)        │
                ▼                                       ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ ACP agent `xai-grok-shell`  SessionActor (turn loop, tools, compaction)      │
│                                                                              │
│  ┌──────────────────────────┐   ┌─────────────────────────────────────────┐  │
│  │ Provider registry        │   │ Routing (session-owned)                │  │
│  │ `xai-grok-providers`     │──▶│ policy + pin + catalog roles           │  │
│  │ (schema, HostBinding)    │   │ decision once per prompt               │  │
│  └────────────┬─────────────┘   └───────────────┬─────────────────────────┘  │
│               │ ModelEntry / Catalog             │ routed ModelEntry          │
│               ▼                                  ▼                            │
│  ┌───────────────────────────────────────────────────────────────────────┐  │
│  │ Chat state `xai-chat-state` — provider-neutral `ConversationRequest`  │  │
│  └───────────────────────────────┬───────────────────────────────────────┘  │
└──────────────────────────────────┼──────────────────────────────────────────┘
                                   ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│ Sampler `xai-grok-sampler`                                                   │
│  SamplingClient (binding captured at new)                                    │
│   ├─ ChatCompletions backend ── /chat/completions ── stream_chat_completions │
│   ├─ Responses backend      ── /responses        ── stream_responses        │
│   └─ Messages backend       ── /messages         ── stream_messages         │
│                                                                              │
│  build_json_request  ◀── THE single credential/URL choke point               │
│  reqwest client: redirects disabled, extra-CA roots, per-request headers     │
└──────────────────────────────────┬───────────────────────────────────────────┘
                                   ▼
              configured provider origin only (one per credential)
```

Status-line path (unchanged boundary, extended payload):

```
SessionActor::build_status_context (status_line.rs:118)
   → StatusLineContext { model, route, context_window.session_usage_by_model, cost }
   → ACP SessionStatus → pager row (Model / Route / Cost items)
```

### 1.2 Component responsibilities

| Component | Status | Responsibility | Key files |
|---|---|---|---|
| `xai-grok-brand` | **modified** | One-file rename surface; add `ACP_NAMESPACE`; legacy home/project-dir names | `crates/codegen/xai-grok-brand/src/lib.rs` |
| `xai-grok-providers` | **NEW leaf crate** | Parse/validate `[model_providers]`; `ProviderId`, `ProviderDef`, `CredentialSource`, `HostBinding`; provider-scoped model definitions | new `crates/codegen/xai-grok-providers/` |
| `xai-grok-config` / `xai-grok-config-types` | **unchanged** | Layered TOML merge, endpoints | `xai-grok-config/src/endpoints.rs` |
| `xai-grok-models` | **modified data** | Embedded default catalog gains `model_provider` + routing role tags | `default_models.json` |
| `xai-grok-login` | **modified** | Per-provider saved keys; host-bound credential helpers; session-token gate becomes real | `credentials_store.rs`, `auth_method.rs`, `backend/grok.rs` |
| `xai-grok-sampling-types` | **modified** | Three-variant `ApiBackend`; restore Messages wire module + converters; move `AuthScheme` here; neutral IR untouched | `types.rs`, `messages.rs` (restored), `conversation/*` |
| `xai-grok-sampler` | **modified** | Backend dispatch, restored L2 transforms, credential binding + redirect policy | `client.rs`, `stream/*`, `actor/request_task.rs`, `shared_http.rs`, `config.rs` |
| `xai-grok-shell` | **modified** | Registry consumption, provider id on models, credential resolution rules, routing ownership, `/route` config option, route persistence, status payload | `agent/config.rs`, `agent/model_providers.rs`, `agent/model_catalog/*`, `session/acp_session_impl/*`, `session/persistence.rs` |
| `xai-grok-status-line` | **modified** | `StatusLineRoute`, per-model usage, `StatusLineItem::Route`, pricing per model | `context.rs`, `config.rs`, `pricing.rs` |
| `xai-grok-pager` | **modified** | `/route` command, route display, per-model cost consumers, provider-aware model picker meta | `slash/commands/route.rs` (new), `views/status_line/segments.rs`, `app/status_line_policy.rs`, `headless.rs`, `headless/reducer/*` |
| `xai-grok-pager-bin` | **modified** | Binary name `open-build`, dispatch unchanged | `Cargo.toml`, `src/main.rs` |

### 1.3 Recommended module layout

```
crates/codegen/xai-grok-providers/
├── src/
│   ├── lib.rs           # re-exports
│   ├── provider.rs      # ProviderId, ProviderDef, CredentialSource, validation
│   ├── registry.rs      # ProviderRegistry: parse model_providers, merge provider models
│   ├── host.rs          # HostBinding (scheme/host/port normalisation), origin checks
│   └── model.rs         # ProviderModelDef (desugars to the shell's ModelEntryConfig)

crates/codegen/xai-grok-sampling-types/src/
├── types.rs             # ApiBackend { ChatCompletions, Responses, Messages }
├── messages.rs          # RESTORED Anthropic Messages wire types
└── conversation/
    ├── chat_completions.rs  # existing
    ├── messages.rs          # RESTORED ConversationRequest ↔ MessagesRequest
    └── responses.rs         # RESTORED ConversationRequest ↔ async-openai Responses

crates/codegen/xai-grok-sampler/src/
├── client.rs            # backend methods + credential binding
├── stream/
│   ├── chat_completions.rs  # existing
│   ├── messages.rs          # RESTORED L2 transform
│   └── responses.rs         # RESTORED L2 transform
└── stream_classify.rs   # RESTORED per-backend content/error classifiers

crates/codegen/xai-grok-shell/src/
├── agent/routing.rs     # MOVED from sampler; policy + role resolution + eligibility
└── session/acp_session_impl/routing.rs  # per-prompt decision + pin + route record
```

---

## 2. (a) Provider registry: where it lives and its schema

### 2.1 What already exists (verified)

- `[model_providers.<id>]` is already parsed (`agent/model_providers.rs:11-28`, `parse_model_providers`
  at `:72`) into `ModelProviderConfig { base_url, api_base_url, env_key, api_key, api_backend,
  extra_headers, query_params, env_http_headers, auth_provider, auth, context_window,
  context_windows, max_request_bytes }`.
- A model inherits those fields when it declares `model_provider = "<id>"`
  (`ConfigModelOverride::with_provider_defaults`, `model_providers.rs:175-231`).
- Inline `auth` registers a synthetic `auth_provider` named `model_provider:<id>`
  (`:313-353`).
- The runtime catalog is `Config.config_models + default_models.json`, resolved into
  `IndexMap<String, ModelEntry>` by `resolve_model_list` (`agent/config.rs:2454`) and owned at
  runtime by `ModelsManager` (`agent/model_catalog/mod.rs`).
- There is **no** provider-level display name, no provider-scoped model list, no provider id on
  `ModelInfo`, and no per-provider key lookup beyond the single `deepseek` entry.

### 2.2 Placement decision

**Definitions and rules: a new leaf crate `xai-grok-providers`.** Runtime catalog: keep it where it
is (shell `Config` → `ModelEntry` → `ModelsManager`).

Why not the alternatives:

| Candidate | Verdict |
|---|---|
| Extend `xai-grok-models` | It is a leaf that only embeds `default_models.json` and exposes default ids. Putting TOML schema + `AuthProviderConfig` + `ApiBackend` there would make the embedded-catalog crate depend on config and sampling types, and shell would still own the merge. Wrong shape. |
| Extend `xai-grok-config` | It is the layered-config crate, already broad (managed policy, MCP, remote settings). Adding model-provider semantics pulls `ApiBackend`/`AuthScheme` into it and grows a crate every entrypoint loads. A schema crate is cheaper to test in isolation. |
| Leave it in `xai-grok-shell` | It already works, but the host-binding rules and provider schema are security-critical and should be unit-testable without the 4,500-line shell config. A leaf crate also gives `xai-grok-login` and the sampler a place to share `ProviderId`/`HostBinding` without depending on the shell (which would be a cycle). |
| Fetch `/v1/models` from providers | **No.** Remote discovery was deleted; the egress contract allows only the configured provider origin and v0.2.0 must not add background model-catalog traffic. Provider catalogs are user-declared. |

`xai-grok-providers` dependencies: `serde`, `toml`, `indexmap`, `thiserror`,
`xai-grok-sampling-types` (`ApiBackend`, `AuthScheme` after it moves), and optionally
`xai-grok-config-types` (`AuthProviderConfig`). It must not depend on the shell, login, or the
sampler's runtime config.

The shell keeps `ConfigModelOverride::with_provider_defaults` as the place where provider defaults
are folded into a model entry, but it now consumes `ProviderDef` from the new crate instead of
defining `ModelProviderConfig` itself.

### 2.3 Schema

```toml
# Provider identity and connection.
[model_providers.anthropic]
name = "Anthropic"                       # NEW: picker / status-line display name
base_url = "https://api.anthropic.com/v1"  # path convention: {base}/messages
api_backend = "messages"                 # chat_completions | responses | messages
auth_scheme = "x_api_key"                # bearer | x_api_key (moves to the provider)

# Credential source, exactly one of (precedence in this order):
env_key = ["ANTHROPIC_API_KEY"]          # existing EnvKeys shape
# api_key = "..."                        # existing inline key (discouraged)
# auth_provider = "corp"                 # existing named helper
# [model_providers.anthropic.auth]       # existing inline command helper
# command = "printf %s \"$ANTHROPIC_API_KEY\""; token_ttl_secs = 3600
# implicit fallback: the provider id's entry in credentials.json

context_window = 200000                  # existing
max_request_bytes = 30000000             # existing; defaults per backend now
[model_providers.anthropic.extra_headers]
anthropic-version = "2023-06-01"         # user may also rely on backend defaults
[model_providers.anthropic.query_params] # optional
[model_providers.anthropic.env_http_headers] # optional

# NEW: provider-scoped model catalog. Desugars to [model.<id>] entries
# with model_provider = "anthropic"; explicit [model.<id>] wins on conflict.
[[model_providers.anthropic.models]]
id = "claude-sonnet-4-5"                 # catalog key / picker id
model = "claude-sonnet-4-5"              # wire model id (defaults to id)
name = "Claude Sonnet 4.5"
context_window = 200000
max_completion_tokens = 8192
api_backend = "messages"                 # optional per-model override
roles = ["strong"]                       # NEW: routing role tags (fast | strong)
reasoning_efforts = [{ value = "high", label = "High", default = true }]

[[model_providers.anthropic.models]]
id = "claude-haiku-4-5"
name = "Claude Haiku 4.5"
roles = ["fast"]
```

**Merge precedence (document it once, test it):**

1. embedded `default_models.json` (built-in DeepSeek entries)
2. `[[model_providers.<id>.models]]` (provider catalog)
3. `[model.<id>]` (explicit per-model table; wins)
4. CLI/env overrides (`--model`, `DEEPSEEK_BUILD_DEFAULT_MODEL`) select a key; they do not mutate
   definitions

Provider-level connection fields are inherited only where the model does not set its own; the
existing `with_provider_defaults` logic is the precedent. Credential inheritance keeps the existing
fail-closed rules and gains the host rule in §4.

**Built-in default provider.** Synthesize a `ProviderDef` for `deepseek` from
`EndpointsConfig::resolve_inference_base_url()` + `DEEPSEEK_API_KEY`/`DEEPSEEK_BUILD_API_KEY` +
the saved `deepseek` key. This makes one resolution path cover built-in and user providers and
gives the global key an explicit owner origin.

### 2.4 Runtime exposure

- Add `provider_id: Option<String>` to `ModelInfo`/`ModelEntry` (serde-defaulted). The ACP model
  meta (`acp_model_meta`, `agent/config.rs:4505+`) gains `"modelProvider": "<id>"` so `/model` can
  group/label by provider and the status line can show it.
- `resolve_model_list` stamps the provider id on every entry that came through a provider.
- `SamplingConfig`/`SamplerConfig` gain `provider_id: Option<String>` (in-memory only; never
  persisted), so the sampler can name the provider in a binding error and the resolver can assert
  the credential's owner.

### 2.5 Validation and failure modes

All lenient at parse time, explicit at use time (matching today's provider warnings):

| Condition | Behavior |
|---|---|
| provider id empty / contains whitespace or `/` | skip provider, warning |
| `base_url` missing for a provider with models | provider skipped; models warn and resolve BYOK with no credential |
| duplicate `[[models]]` id across providers | first wins; warning names both providers |
| `roles` unknown value | dropped with warning |
| model overrides `base_url` away from its provider but inherits the provider's credential | **reject the credential** (host mismatch; see §4), warning tells the user to declare its own `env_key` |
| provider declares a credential but no `base_url` | fail closed, no credential |

---

## 3. (b) The backend seam: three native wire protocols without leaking into chat state

### 3.1 Current state

- `ApiBackend` has one variant, `ChatCompletions` (`sampling-types/src/types.rs:1150`), with
  `supports_native_schema`, `forwards_prompt_cache_key`, `default_max_request_bytes`.
- `SamplingClient` has one path family: `chat_completion` / `chat_completion_stream`; the unified
  `conversation_stream` / `conversation_collect` converts `ConversationRequest` into
  `ChatCompletionRequest` (`conversation/chat_completions.rs:317`).
- `actor/request_task.rs:540` already dispatches on `client.api_backend()` with exactly one arm;
  `stream/mod.rs` says dispatch lives there.
- `conversation/chat_completions.rs` is the pattern for a backend converter module.

### 3.2 The deleted implementation is recoverable — restore, do not re-invent

Commit `1eeb322d` ("Chat Completions-only backend") deleted the native backends. The parent commit
`1eeb322d^` contains working, tested implementations:

| File at `1eeb322d^` | Lines | What it is |
|---|---:|---|
| `xai-grok-sampling-types/src/messages.rs` | 523 | Anthropic Messages wire types (`MessagesRequest`, `MessagesResponse`, stream events) |
| `xai-grok-sampling-types/src/conversation/messages.rs` | 398 | `build_messages_request(&ConversationRequest)`, response → items |
| `xai-grok-sampling-types/src/conversation/responses.rs` | 361 | `From<&ConversationRequest> for rs::CreateResponse`, response → items, hosted-tool splicing |
| `xai-grok-sampling-types/src/types.rs` (old `ApiBackend`) | ~90 | Three variants + per-variant `supports_native_schema` / `forwards_prompt_cache_key` / `default_max_request_bytes` |
| `xai-grok-sampler/src/stream/messages.rs` | 619 | Messages SSE → `SamplingEvent` transform |
| `xai-grok-sampler/src/stream/responses.rs` | 1,670 | Responses SSE → `SamplingEvent` transform (incl. doom-loop) |
| `xai-grok-sampler/src/client.rs` (old sections) | ~500 | `conversation_stream_responses`, `conversation_stream_messages`, non-stream variants |
| `xai-grok-sampler/src/stream_classify.rs` (old) | ~150 | `responses_event_class`, `message_event_class` |
| `xai-grok-shell/src/session/helpers/session_compact.rs` (old) | ~300 | Per-backend compaction side-call arms |
| `xai-grok-shell/src/agent/config.rs` (old `response_include_extensions`) | ~12 | Responses-only `include` values |

**Recommendation:** the backends phase starts with
`git checkout 1eeb322d^ -- <those paths>`, then adapts to the current tree. This is a restoration
under a new provider registry, not a greenfield implementation. Budget for adaptation, not for
reimplementing SSE state machines.

### 3.3 Boundary rule that keeps wire types out of `xai-chat-state`

`xai-chat-state` depends only on `xai-grok-sampling-types` and imports:
`ConversationRequest`, `ConversationResponse`, `ConversationItem`, `ContentPart`, `TokenUsage`,
`ApiBackend` (for `default_max_request_bytes` in `image_budget.rs`). That is the entire contract.

The rule:

1. **Neutral IR stays in `conversation.rs`**: `ConversationRequest`, `ConversationItem`,
   `ConversationResponse`, `TokenUsage`, `StopReason`, `LengthPolicy`, `HostedTool`,
   `ConversationToolChoice`. These must not gain provider-specific fields.
2. **Wire types live outside the IR**: `ChatCompletion*` in `types.rs` today; `messages.rs` for
   Messages; `async_openai::types::responses` (`rs`) for Responses. Converters live in
   `conversation/<backend>.rs` and are the only place both sides meet.
3. **`xai-chat-state` never imports a wire type.** Enforce with a tiny test or CI grep over
   `crates/codegen/xai-chat-state/src` rejecting `ChatCompletion`, `messages::`, and
   `types::responses`. This is cheap and catches the leak at review time.
4. **Capability questions go through `ApiBackend`**, not `match` in chat state:
   `supports_native_schema()`, `forwards_prompt_cache_key()`, `default_max_request_bytes()`.
   `xai-chat-state` may ask; it must not encode wire shapes.

Do not create a new `xai-grok-sampling-wire` crate now. The old layout (wire module in
`sampling-types`, transforms in `sampler`) is proven, and splitting it would force
`async-openai` through a third crate and touch the shell's re-export surface
(`shell/src/sampling/types.rs` already re-exports `rs` and the old converter helpers). Revisit only
if compile-time isolation becomes necessary.

### 3.4 Backend shape (restore, with the current channel model)

`ApiBackend` (in `sampling-types`) becomes:

```rust
pub enum ApiBackend {          // serde snake_case: chat_completions | responses | messages
    #[default] ChatCompletions,
    Responses,
    Messages,
}
```

Per-variant behavior (restored values):

| Concern | ChatCompletions | Responses | Messages |
|---|---|---|---|
| Path appended to `base_url` | `chat/completions` | `responses` | `messages` |
| Auth header | `Authorization: Bearer` (default) | same | `x-api-key` (`AuthScheme::XApiKey`) |
| Backend-required headers | none | `OpenAI-Beta` when needed by provider | `anthropic-version` (default `2023-06-01`, override via `extra_headers`) |
| `max_request_bytes` default | 50 MiB | 50 MiB | 30 MB |
| `supports_native_schema` | true | true | false (schema goes through the `StructuredOutput` tool) |
| `forwards_prompt_cache_key` | false | true | false |
| Streaming raw type | `ChatCompletionChunk` | `rs::ResponseStreamEvent` | `messages::MessageStreamEvent` |
| L2 transform | `stream_chat_completions` | `stream_responses` | `stream_messages` |
| Thinking/effort mapping | `thinking` + `reasoning_effort` (DeepSeek semantics) | `reasoning.effort/summary` | `thinking` budget / `output_config.effort` |

`SamplingClient` gets one method pair per backend (`conversation_stream_responses`,
`conversation_stream_messages`, plus collect paths) exactly as at `1eeb322d^`; the public unified
API keeps dispatching on `self.api_backend()` in `conversation_collect`
(`client.rs:1237`) and `actor/request_task.rs:540`.

### 3.5 Header policy is per provider, not "DeepSeek vs everything else"

Today `restrict_deepseek_headers` (`client.rs:203`) strips everything but `Authorization`,
`Content-Type`, `User-Agent`, `Accept`, `Content-Encoding` when the host is `api.deepseek.com`, and
leaves other hosts untouched. Under open-build this inverts the privacy default: a user provider
would receive the product's tracking headers (`x-deepseek-build-*`), and an Anthropic provider would
receive them too.

Replace it with a provider/backend policy in the same final-assembly step:

- Always: content headers, `user-agent`, the auth header for the scheme, backend-required headers,
  configured `extra_headers`, resolved `env_http_headers`.
- Product tracking headers: only for the built-in first-party provider (DeepSeek), preserving
  today's behavior.
- Never: credentials or env-resolved secret headers for a host that is not the binding origin (§4).

This is also the natural place to stamp per-backend defaults (`anthropic-version`), so users do not
have to configure them.

### 3.6 Side calls and compaction

Every model call in the tree funnels through `SamplingClient`: the session sampler actor, title
refresh, recap, turn summary, prompt build, compaction, and the auxiliary web-search/summary
configs. The old `session_compact.rs` had explicit `ApiBackend::{ChatCompletions, Responses,
Messages}` arms; restore them so compaction works on a non-Chat-Completions model. Any side call
that builds its own `SamplingClient` inherits the credential binding automatically because the check
is inside the client.

---

## 4. (c) Key-to-host binding

### 4.1 What can leak today (code-grounded)

1. **Global key to any model base URL.** `resolve_credentials` falls back to
   `read_xai_api_key_env()` and uses `info.base_url`
   (`agent/config.rs:3959-3964`). A user-defined model with `base_url = "https://third-party"`
   and no `env_key` therefore sends `DEEPSEEK_API_KEY` to that third party.
2. **Provider key to an overridden model host.** `with_provider_defaults`
   (`model_providers.rs:216-229`) inherits the provider's `api_key`/`env_key` when the model has
   none, while the model's own `base_url` overrides the provider's (`:198-200`). The provider key
   follows the model URL.
3. **Session-token gate is a no-op.** `AuthBackend::may_receive_session` returns `true` for every
   URL (`login/src/backend/grok.rs:33-35`), so the call site
   (`config.rs:3949`) decides nothing.
4. **Redirects.** The shared sampling client uses reqwest's default redirect policy
   (`shared_http.rs:103-141`); only the mTLS clients disable redirects
   (`shared_http/mtls.rs:64,71`). Reqwest 0.12.24 strips `Authorization`/`Cookie` on cross-host
   redirects (`reqwest/src/redirect.rs:239`), but **not** `x-api-key` or arbitrary
   `env_http_headers` values; a 302 from a provider could carry those to another host.
5. **Per-provider storage exists but is single-key.** `credentials.json` is already
   `api_keys: BTreeMap<String, String>` (`credentials_store.rs:84+`) but only the `"deepseek"` id
   is read/written (`:22,164,202`).

### 4.2 Normative rules

1. **Bind to an origin** (scheme + host + port, default ports normalized), not a bare hostname.
2. **Every credential has exactly one owner provider.** Its origin is the only origin that
   credential may reach for a model request.
3. **Precedence inside a provider:** inline `api_key` > `env_key` (first set) > `auth_provider`
   token > saved key for `provider_id`. No other fallback.
4. **The global `DEEPSEEK_API_KEY` / `DEEPSEEK_BUILD_API_KEY` / saved `deepseek` key belongs to the
   built-in `deepseek` provider only.** A model whose provider is not `deepseek` and that has no
   own credential resolves to **no key** (fail closed), not the global key.
5. **A model may not inherit a provider's credential while overriding the origin.** If
   `model.base_url`'s origin differs from the provider's origin and the model declares no own
   credential, the credential is dropped and a warning names both origins.
6. **HTTPS only for non-loopback origins.** Allow `http` for `localhost`, `127.0.0.0/8`, and
   `::1` so local OpenAI-compatible servers work; require `https` for everything else. The mTLS
   path already enforces `https_only(true)`.
7. **No redirects on credential-bearing sampling requests.** Configure `redirect(Policy::none())`
   on the shared sampling clients (`shared_http.rs` both builders); mTLS already does. A provider
   that redirects must be configured at its final URL.
8. **Errors never carry the key or the full credential header.** Report provider id and origins
   only.

### 4.3 The single named choke point

**`xai_grok_sampler::client::SamplingClient::build_json_request`**
(`crates/codegen/xai-grok-sampler/src/client.rs:920`) is the one place where a fully assembled
model request exists, right before `http.execute`:

- `chat_completion` calls it at `:904`; `chat_completion_stream_inner` calls it at `:1047`.
- The restored Responses/Messages methods call the same helper (as they did at `1eeb322d^`), so
  the choke point generalizes without new call sites.
- It runs **after** `SamplingClient::post` (`:689`, where static and resolver credentials are
  stamped) and **after** `GrokRequestHeaders::apply` (which adds tracking headers), so it sees
  every header that could carry a secret.
- It sees the final URL, including query parameters folded by `EndpointTemplate`.

Implementation shape:

```rust
// client.rs, SamplingClient
pub struct SamplingClient {
    http: reqwest::Client,
    default_headers: HeaderMap,
    base_url: String,
    binding: CredentialBinding,   // NEW: capture in new()
    ...
}

// new(), after the auth header is chosen and before the client is built:
let binding = CredentialBinding::from_base_url(&config.base_url, has_credential);

// build_json_request(), after serialization and header assembly:
let url = request.url().clone();
self.binding
    .authorize(&url)                       // Err(InvalidConfiguration) on origin mismatch
    .map_err(SamplingError::InvalidConfiguration)?;
apply_provider_header_policy(self.binding.provider_id(), &url, request.headers_mut());
```

`CredentialBinding` lives in `xai-grok-providers` (or in the sampler as a small private type that
wraps `HostBinding`), holds `Option<HostBinding>` and `has_credential: bool`, and has no access to
the secret. `has_credential` is `config.api_key.is_some() || config.bearer_resolver.is_some() ||
!config.env_http_headers.is_empty()`; when false, no origin check is needed beyond the provider
policy.

Do not put the check in `post` alone: `post` runs before the tracking headers are applied and
before query folding. Do not put it only in the shell: side calls build their own clients, and the
transmission gate is the invariant that must hold even if a resolution site is missed.

### 4.4 All call sites that must cooperate

| Site | File:line | Change |
|---|---|---|
| Shell credential resolution | `agent/config.rs:3930` `resolve_credentials` | return `provider_id` + `bound_host`; enforce rules 4/5; no global fallback for custom providers |
| Aux/component resolution | `agent/config.rs:4026,4046,4156`; `agent/model_catalog/mod.rs:539`; `agent/subagent/mod.rs:910`; `mvp_agent/agent_ops.rs:1604` | all consume the same `resolve_credentials`; assert `provider_id` matches the sampling config |
| Saved keys | `login/src/credentials_store.rs` | add `load_api_key_for(provider_id)` / `save_api_key_for(provider_id, key)`; keep `deepseek` id |
| Env-key precedence | `login/src/auth_method.rs` | global key stays bound to the built-in provider; per-provider env keys resolve from the provider def |
| Session-token gate | `login/src/backend/grok.rs:33` | make `may_receive_session` compare origins against the login authority, or delete the session path if no longer shipped |
| Turn reconstruction | `session/acp_session_impl/sampler_turn.rs:631` `reconstruct_full_config` | seed only a key whose `provider_id` matches the session model; do not seed a bare api_key without a binding |
| Sampler construction | `client.rs:427` `SamplingClient::new` | capture binding |
| Request assembly | `client.rs:920` `build_json_request` | **enforce** |
| Redirect policy | `shared_http.rs:103-141` | `redirect(Policy::none())` |
| Provider header policy | `client.rs:203` | generalize `restrict_deepseek_headers` to `apply_provider_header_policy` |
| Key prompt | `pager/src/app/dispatch/auth.rs:221` | optionally carry `provider_id` into `save_api_key_for`; default provider unchanged |

### 4.5 Tests

- Wiremock/two-origin test: provider A key on base URL B is rejected before any request; server B
  records zero requests.
- A model that overrides `base_url` while inheriting a provider key fails closed at resolution.
- A custom provider with no credential never receives the global key.
- A 302 to a second origin is not followed; the second server records no request.
- Per-provider saved-key round trip; file remains 0600 and never logs the key.
- Existing `key-leak-check.sh` extended to a session with two provider keys and a mismatch error.

---

## 5. (d) Automatic model routing

### 5.1 Ownership: session, not sampler

Delete the sampler-side opinion, exactly as the pre-freeze research recommended:

- `SamplingClient::route_turn` (`client.rs:611`) and `model_routing_policy` (`:601`)
- `ClientDefaults.model_routing` (`:263`, assigned `:572`)
- `SamplingConfig.model_routing` (`config.rs:52`, default `:191`) and the four
  `model_routing: Default::default()` literals (`sampler_turn.rs:729`, `agent/config.rs:4328`,
  `agent/subagent/mod.rs:779`, `tools/config.rs:212`)
- `xai-grok-sampler/src/model_routing.rs` moves to `xai-grok-shell/src/agent/routing.rs` and grows
  catalog-aware role resolution.

Reason: the sampler cannot see the pin, the catalog, other providers' credentials, or the agent
harness, and the status line would have to re-derive the decision. A second derivation is the
failure mode.

### 5.2 Policy configuration

```toml
[models.routing]
policy = "off"          # off | low | high | auto (default off; opt-in)
fast = "deepseek-flash" # optional explicit role; otherwise catalog role tags
strong = "deepseek-v4-pro"
fast_effort = "none"
strong_effort = "high"
# Optional per-provider role maps; unset roles fall back to tags, then skip.
[models.routing.providers.anthropic]
fast = "claude-haiku-4-5"
strong = "claude-sonnet-4-5"
```

Precedence for role selection: explicit `[models.routing]` (global, then provider-scoped) > catalog
`roles` tags > no route. The built-in `default_models.json` tags `deepseek-flash` as `fast` and
`deepseek-v4-pro` as `strong` (the two ids `model_routing.rs` already hardcodes).

### 5.3 The turn-loop hook

**Placement: `SessionActor::run_turn_via_sampler` entry (`sampler_turn.rs:1692`), before
`prepare_sampler_for_turn` (`:1011`).** It is the one funnel for every main-loop sampling request
(one production caller, `turn.rs:2951`), it takes `request` by value, and it can both mutate the
request and record the outcome.

```rust
// sampler_turn.rs, at entry
let routed = self.resolve_turn_route(&request).await; // pin + policy + catalog + eligibility
let (request, sampler_config_override) = match routed {
    Some(route) => {
        let mut request = request;
        request.model = Some(route.model.clone());
        request.reasoning_effort = route.reasoning_effort;
        self.record_turn_route(&route);             // status/telemetry, one write
        (request, Some(self.sampler_config_for_route(&route).await?))
    }
    None => (request, None),
};
self.prepare_sampler_for_turn().await;               // default config for side calls/next steps
```

Then submit with the override:

- Add `SamplerHandle::submit_and_collect_with_metadata_and_config(request_id, request, config)`.
  `SamplerCommand::Submit` already carries `config: Option<Box<SamplerConfig>>`; only the collect
  wrapper is missing. `submit_with_config` (`handle.rs:76`) proves the actor honors a per-request
  config.
- Using a per-request override avoids mutating the actor's default config while compaction/title
  side calls may be using it, and avoids racing a later `/model` switch.

**Route once per user prompt, not per sampling request.** A tool loop resubmits the same prompt
many times; `classify_turn` sees tool activity and would classify every resubmission as complex.
Compute the decision on the first sampling request of a prompt and store it in session state keyed
by `prompt_id`; reuse it for the rest of the prompt. Reset on the next user prompt.

### 5.4 Eligibility guards (before a route is taken)

A route is only valid if:

1. **Not pinned.** A pin suppresses routing entirely (the pin is passed as `manual_override`).
2. **Same `agent_type`** as the active session harness. `set_model_gated` rejects a model switch
   that requires a different agent after turn 0 (`handlers/model_switch.rs:98-124`); the router
   must apply the same rule or it can route into an incompatible harness.
3. **Model family allowed.** Default: stay within the session model's `model_family`; cross-family
   routing is opt-in per role. Cross-family prompt/tool differences are the super-harness's
   concern; silently switching families per prompt would also invalidate provider prefix caches.
4. **Credential resolves and is host-bound** for the routed model/provider.
5. **Context window is not smaller** than the current estimated prompt + compaction threshold.
6. **Not user-hidden / not disabled / not allowlist-excluded** (`user_selectable`,
   `visible_for_auth`).

If any guard fails, routing is skipped (not an error), with a debug log and the route reason
recorded as "skipped". The turn proceeds on the configured model.

### 5.5 Pins

- `/model` (`SetSessionModelRequest` → `handlers/model_switch::apply`) and `/effort`
  (`apply_reasoning_effort`) set `SessionActor.pin = Some(ModelRoute { model, reasoning_effort,
  reason: Pinned })` in the same call that writes chat state.
- The router returns `None` whenever the pin is `Some`; `manual_override` wins inside
  `resolve_route` already.
- Clearing: a `_meta` flag on `SetSessionModelRequest` (recommended) or `/route unpin`. Clearing
  drops the pin and keeps the last explicit model as the session model; document that
  `policy = off` means the pinned model stays visible.
- One field, one writer pair. Do not store a second copy of the model in a `pinned_model` field.

### 5.6 `/route` and session state

- **ACP surface:** add `CONFIG_ID_MODEL_ROUTING = "model_routing"` to
  `agent/session_config.rs` (`:15`) with select values `off|low|high|auto`; handle it in
  `agent/handlers/config_option.rs:7` beside `model` and `reasoning_effort`. The response already
  returns the full config-option list, so the TUI gets the selected value back.
- **Pager:** new `slash/commands/route.rs` registered in `builtin_commands()`; argument picker
  offers the four policies plus `status`/`pin`/`unpin`; dispatch sends
  `SetSessionConfigOption` (the existing model/effort config-option path is the model).
- **Persistence:** extend `PersistenceMsg::CurrentModel`
  (`session/persistence.rs:260-267`) and `Summary` (`:1135`) with
  `routing_policy: Option<ModelRoutingPolicy>` and `pinned: Option<bool>` (both serde-defaulted).
  Restore in the session load path beside the persisted effort
  (`session_setup.rs:1723` handles the restore failure). A session file without the fields
  deserializes to `Off`/unpinned.
- **Subagents:** explicit policy. Recommended: routing applies to the root session's main loop;
  subagent sessions keep their configured model unless `[models.routing] subagents = true`. Do not
  leave it implicit.

### 5.7 Visibility

- Add to `StatusLineContext` (additive; the type's own comment says adding a field does not bump
  the schema version, `status-line/src/context.rs:12-14`):

```rust
pub struct StatusLineRoute {
    pub model: String,          // the model this turn actually asks for
    pub provider: Option<String>,
    pub reason: RouteReason,    // pinned | policy_low | policy_high | auto_trivial | auto_complex
    pub pinned: bool,
}
// StatusLineContext.route: Option<StatusLineRoute>
```

- `build_status_context` (`session/acp_session_impl/status_line.rs:118`) reads the recorded route;
  it must **never** call `classify_turn` itself.
- Add `StatusLineItem::Route` to the strum enum (`status-line/src/config.rs:345`), with
  `varies_mid_turn() == true`; render the reason (`auto · trivial`, `pinned`, `policy high`).
  Recommended row semantics: `Model` keeps rendering the session/pinned display name; `Route`
  renders the routed model + reason only when `ctx.route` is present, so a personal user can still
  tell what answered. Keep `Route` out of the default `items` list to avoid layout shift.
- Update `25-status-line.md` and the wire fixture; the guide-sync test
  (`pager/src/app/status_line_tests.rs:356`) fails otherwise.

### 5.8 Cache and economics caveat

Per-prompt routing across models invalidates provider prefix caches on every switch, so the
Flash-vs-Pro savings measured in `docs/TUNING.md` are an upper bound. Keep `policy = off` by
default; when on, route per prompt, not per tool round; document the cache effect. `auto` is a
heuristic (`classify_turn`, `model_routing.rs:159`), not a guarantee.

---

## 6. (e) Per-model cost accounting

### 6.1 What exists

- `UsageLedger { totals, by_model: IndexMap<String, UsageTotals>, ... }`
  (`xai-chat-state/src/usage.rs:107-114`); the writer is `record_model_call_usage`
  (`actor/mutations.rs:449`), fed by `record_response_token_usage`
  (`sampler_turn.rs:2195-2205`) keyed by `response.assistant().model_id`.
- `/usage` already renders per-model rows and prices each with `PricingTable::cost_usd`
  (`pager/src/app/status_blocks.rs:233-258`), summing per-model cells for the total.
- Headless already projects `modelUsage` rows (`extensions/notification.rs:391-424`).
- Three consumers price the **whole session at one model**: TUI `fill_estimated_cost`
  (`status_line_policy.rs:275`), headless `attach_cost_estimate` (`headless.rs:335`), and the
  Messages streaming reducer (`headless/reducer/messages/usage.rs`).
- `PricingTable::for_model` falls back to DeepSeek v4 Pro rates for any unknown id
  (`pricing.rs:97-102`). That was a DeepSeek-only decision (D14); under multi-provider it would
  price a Claude or GPT turn at DeepSeek Pro rates.

### 6.2 Fixes

1. **Key the ledger by the model actually sent.** Pass the routed/requested model as the primary
   key; use the provider echo only as a fallback (or when it names a catalog pricing id). Add
   `pricing_model: Option<String>` to `ModelInfo`/`ModelEntry` for aliases; the ledger key is
   `pricing_model.unwrap_or(catalog key)`. Do not price from the route alone: money follows the
   ledger, but the ledger must be keyed honestly.
2. **Carry per-model buckets to the status line.** Add
   `StatusLineContextWindow.session_usage_by_model: Option<Vec<StatusLineModelUsage>>`
   (`{ model, usage }`, a `Vec` because `xai-grok-status-line` has no `indexmap` dependency). Fill
   it in `build_status_context` from `PromptUsage.model_usage`.
3. **Price per bucket in every consumer.**
   - TUI: `fill_estimated_cost` sums `PricingTable::cost_usd(model, usage)` over the buckets; falls
     back to the current single-model path when the payload is old.
   - Headless JSON: `attach_cost_estimate` prices the `modelUsage` rows already in the result;
     falls back to `session_model`.
   - Messages reducer: same, from its `modelUsage` map.
   - Add `PricingTable::cost_usd_by_model(&[(String, StatusLineSessionUsage)]) -> Option<f64>` as
     composition over `cost_usd` (one formula, one place).
4. **Unknown-model pricing: no estimate, not DeepSeek rates.** Change `for_model` to return `None`
   for an unknown id (amend D14), or seed explicit per-provider defaults only where the project can
   honestly know the price. Recommended: unknown → `None`; the shipped table names the built-in
   DeepSeek ids; users add `[ui.status_line.pricing.<model>]` for BYO models. Omit the cost segment
   rather than showing a wrong number.
5. **What must not change:** tokens/cache segments stay session-wide and model-agnostic; a
   provider-reported `cost_usd_ticks` always wins over a local estimate; no runtime price fetch
   (egress).

---

## 7. (f) Rename blast radius

### 7.1 Constants (one file)

`crates/codegen/xai-grok-brand/src/lib.rs`:

| Constant | Now | Target | Notes |
|---|---|---|---|
| `NAME` | `deepseek-build` | `open-build` | binary, `--version`, UA, error text |
| `CONFIG_DIR_NAME` | `.deepseek-build` | `.open-build` | add `LEGACY_CONFIG_DIR_NAME = ".deepseek-build"` for read fallback |
| `PROJECT_DIR_NAME` | `.deepseek` | `.ob` | `LEGACY_PROJECT_DIR_NAMES` becomes `[".deepseek", ".grok"]` |
| `SYSTEM_CONFIG_DIR` | `/etc/deepseek-build` | `/etc/open-build` | |
| `ENV_PREFIX` | `DEEPSEEK_BUILD` | `OPEN_BUILD` | all `DEEPSEEK_BUILD_*` become `OPEN_BUILD_*` |
| `HOME_ENV_VAR` | `DEEPSEEK_BUILD_HOME` | `OPEN_BUILD_HOME` | |
| `HEADER_PREFIX` | `x-deepseek-build` | `x-open-build` | |
| `ACP_NAMESPACE` | — (literals) | `open-build` | **new**; namespace suffix helper for new code |

### 7.2 Literal inventory at `9ebea7a1` (grep over `crates/`, tests included)

| Pattern | Occurrences | Files |
|---|---:|---:|
| `"deepseek-build/` (ACP namespace) | 1,074 | 169 |
| `x-deepseek-build` (header names) | 86 | — |
| `DEEPSEEK_BUILD_` | 1,609 | 327 |
| `.deepseek-build` | 51 | 20 |
| `"deepseek-build"` (exact string) | 66 | — |
| `GROK_*` identifiers/literals | ~1,478 | (docs snapshot: 435 names / 1,529 occ / 284 files) |

Strategy: add `ACP_NAMESPACE` and a `header(suffix)` helper for **new** code; perform a mechanical,
reviewed prefix replacement for existing literals (`deepseek-build/` → `open-build/`,
`x-deepseek-build` → `x-open-build`, `DEEPSEEK_BUILD_` → `OPEN_BUILD_`). Do not route 1,074
existing literals through a runtime `format!`; that is churn without safety. Keep the sweep in its
own commits so it is reviewable.

### 7.3 Config-home migration

`xai-dirs` resolves the home solely from `CONFIG_DIR_NAME`/`HOME_ENV_VAR`
(`xai-dirs/src/lib.rs:45-99`). Flipping the constant makes `~/.deepseek-build` invisible. Because
the session format, credentials, and logs live there:

- Add a read fallback: when `~/.open-build` does not exist and `~/.deepseek-build` does, resolve to
  the legacy path for that run and log one line. Do **not** silently copy or merge two homes.
- `OPEN_BUILD_HOME` wins, as today.
- Document that the two homes are not merged; a user can move the directory manually.

### 7.4 Protocol and process names

- **ACP namespace** (`deepseek-build/*` → `open-build/*`): both sides ship together, so a hard cut
  is acceptable for a personal tool; add a dual-read in the leader if an older pager against a new
  leader must keep working during the transition. Document the break.
- **Headers**: `x-deepseek-build-*` → `x-open-build-*`; the DeepSeek host policy allowlist stays a
  name-based allowlist and must be updated with the prefix.
- **Internal `GROK_*` names**: mechanical `GROK_` → `OPEN_BUILD_` for the 435 names in
  `docs/INTERNAL-GROK-ENV-NAMES.md`. They are documented as internal-only (no shipped doc, `--help`,
  or product error names them), so a hard cut is safe. Process-to-process markers
  (`GROK_BASH_STATE_*`, `GROK_BWRAP_RUNTIME_SOCKET_DENY`) rename on both sides in the same commit.
  Update the snapshot doc to record completion.
- **Project directory**: `.ob`; five call sites already go through `PROJECT_DIR_NAME`
  (`workflow/registry.rs`, `mvp_agent/agent_ops.rs`, `util/config/mcp.rs`,
  `workspace/{sandbox_mode,discovery}.rs`, `sandbox/*`, `hooks/discovery.rs`,
  `tools/.../lsp/config.rs`), plus `LEGACY_PROJECT_DIR_NAMES` for `.deepseek` and `.grok`.

### 7.5 Release, docs, evidence

- `xai-grok-pager-bin/Cargo.toml` `[[bin]] name = "open-build"`.
- `.github/workflows/release.yml`: every `deepseek-build` string (artifact staging, `--version`
  assertions, tarball names, README text, config-home line).
- `install.sh` / `install.ps1`: binary name, tarball glob (`open-build-<ver>-<target>`), shortcut
  (`dsb` → `ob`, update assertions), uninstall detection, help text. `REPO` may stay
  `coruairc/deepseek-build` if the GitHub repo is not renamed; decide explicitly.
- Homebrew formula, GHCR image tags, README, user guide, `TESTING.md`, `KNOWN-ISSUES.md`,
  `AGENTS.md`, `DECISIONS.md`, `docs/evidence/*`, `scripts/evals/*`, `scripts/check-*`.
- Keep `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`, `third_party/NOTICE`; upstream attribution and
  non-affiliation text stay.
- Gates to rerun after the sweep: `branding_surface` integration test, `scripts/check-egress.sh
  --strict` (update its SOFT pattern only if `open-build` naming trips it), `scripts/key-leak-check.sh`,
  `scripts/test-install.sh`, `actionlint`, `shellcheck`, `cargo test -p xai-grok-pager-bin --test branding_surface`.

### 7.6 Why the rename should land first

Every feature phase below touches user-visible strings, config keys, status-line docs, tests, and
evidence. Landing the rename first means those phases write the final names once. Landing it last
means a second full sweep over all new provider/backend/routing code and a rebase of a 300-file
mechanical diff onto feature work. The only argument for last is avoiding churn while other
branches are in flight; if that is true, isolate the rename on its own worktree and rebase feature
work after it lands. The dependency graph treats the rename as independent of P/B/T.

---

## 8. Data-flow changes

### 8.1 Request path (after)

```
user prompt
  → SessionActor::process_conversation_turn
  → build_request (chat state; model = pinned/config model)
  → run_turn_via_sampler
       1. resolve_turn_route(policy, pin, catalog, request)   [once per prompt]
       2. request.model / reasoning_effort := routed values
       3. sampler_config := prepare_sampling_config_for_model(routed entry)
       4. submit with per-request config
  → SamplerActor::run_request_task
  → SamplingClient::new (captures CredentialBinding)
  → backend dispatch (ApiBackend)
  → conversation_<backend>_stream (neutral request → wire request)
  → build_json_request (host binding + redirect policy + header policy)  ← choke point
  → provider origin
  → L2 <backend> transform → SamplingEvent → ConversationResponse (neutral)
  → record_model_call_usage(routed/pricing model, usage)
  → status line payload (route + per-model usage) / headless result
```

### 8.2 Credential path (after)

```
provider config / env / saved key / auth provider
  → ProviderRegistry (owner + origin)
  → resolve_credentials (binding + fail-closed rules)
  → SamplingConfig { api_key, provider_id, bound_host }
  → SamplingClient::new (binding captured; key in default headers or resolver)
  → build_json_request (authorize URL origin; error if mismatch; header policy)
```

One owner, one binding, one transmission gate. The secret never enters `ConversationRequest`,
session files, logs, or errors.

### 8.3 Cost path (after)

```
wire usage + echoed model
  → TokenUsage / assistant.model_id
  → record_model_call_usage(pricing_model, usage)
  → UsageLedger.totals + by_model[pricing_model]
  → PromptUsage { totals, model_usage }
      ├─ StatusLineContext.context_window.session_usage + session_usage_by_model
      │      → PricingTable::cost_usd_by_model → cost.total_cost_usd
      └─ headless `usage` + `modelUsage`
             → attach_cost_estimate (sum per row)
```

---

## 9. Architectural patterns to follow

### Pattern 1: provider definitions are data; credentials are capabilities

A `ProviderDef` says where a provider lives and which credential source it owns; a
`CredentialBinding` is the runtime capability that grants one secret permission to one origin.
Model entries reference a provider id; they never hold a second copy of the credential rules.

### Pattern 2: one neutral request, N wire adapters

`ConversationRequest` is the IR. Each backend module owns one conversion in each direction and one
SSE transform. Adding a fourth protocol later is a module plus an enum variant, not a change in
chat state.

### Pattern 3: decide in the session, render the decision

Routing, pins, and `/route` are session state. The status line reads the recorded decision; it
never re-runs classification. The sampler has no routing opinion.

### Pattern 4: per-request config overrides rather than mutating shared defaults

`SamplerCommand::Submit` already accepts an optional config. Use it for routing so a routed turn
cannot leak into a concurrent compaction/title side call.

### Pattern 5: host policy at the last possible moment

The final request assembly is the only place that sees every header and the final URL. Put the
binding check and header minimization there; keep resolution rules earlier as defense in depth.

---

## 10. Anti-patterns

1. **Adding provider wire fields to `ConversationRequest`/`ConversationResponse`.** They are the
   shared IR; a provider-specific field forces every backend and chat state to know it.
2. **A second routing decision in the sampler or status line.** The decision is recorded once by
   the session; anything else diverges.
3. **Putting `provider_id`/`api_key` into a persisted session structure.** Credentials and bindings
   are runtime capabilities; only non-secret routing policy/pin state persists.
4. **Falling back to the global DeepSeek key for a custom provider.** Fail closed and say which
   provider has no credential.
5. **Following redirects with credentials.** Reqwest strips only a fixed header list; `x-api-key`
   and custom env headers survive. Disable redirects.
6. **Duplicating model definitions in `[[model_providers.<id>.models]]` and `[model.<id>]`.**
   Define the precedence and warn on a conflicting duplicate, or the catalog has two truths.
7. **Pricing from the routed or configured model.** Price the ledger's per-model buckets.
8. **Routing across `agent_type` or model family by default.** The harness and prompt differ;
   `set_model_gated` already refuses the former for `/model`.
9. **Renaming the config dir without a read fallback.** The author's sessions and keys disappear.
10. **Rewriting 1,074 ACP literals through a dynamic helper.** Mechanical replacement is reviewable;
    runtime formatting hides the namespace.

---

## 11. Build order and dependencies

```
                    ┌─────────────────────────────────────────────┐
                    │ R — Rename foundation                       │
                    │ brand constants, namespaces, env, home,     │
                    │ release/docs/evidence names                 │
                    └───────────────┬─────────────────────────────┘
                                    │ (feature code now written under final names)
              ┌─────────────────────┴──────────────────────┐
              ▼                                            ▼
┌──────────────────────────────┐              ┌──────────────────────────────┐
│ P — Provider registry        │              │ B0 — Backend restore (can     │
│ + per-provider credentials   │              │ start in parallel; ships      │
│ + key-to-host binding        │              │ after P)                      │
└──────────────┬───────────────┘              └──────────────┬───────────────┘
               │                                             │
               └───────────────┬─────────────────────────────┘
                               ▼
              ┌──────────────────────────────────────────────┐
              │ B — Native Responses + Messages backends      │
              │ (adapted to registry, auth scheme, headers)   │
              └──────────────────┬───────────────────────────┘
                                 ▼
              ┌──────────────────────────────────────────────┐
              │ T — Routing, pins, /route, Route item,        │
              │ per-model cost                                │
              └──────────────────┬───────────────────────────┘
                                 ▼
              ┌──────────────────────────────────────────────┐
              │ H — Super-harness (adjacent scope)            │
              │ family profiles, prompt/tool adaptation       │
              └──────────────────┬───────────────────────────┘
                                 ▼
              ┌──────────────────────────────────────────────┐
              │ F — Final gate, evidence, release dry run     │
              └──────────────────────────────────────────────┘
```

### Phase detail and exit criteria

| Phase | Plans | Depends on | Exit criteria |
|---|---|---|---|
| **R — Rename foundation** | R1 brand constants + config-home fallback; R2 ACP/header/env literal sweep + internal `GROK_*`; R3 binary/installer/release/docs/evidence | none | `branding_surface`, `check-egress --strict`, `key-leak-check`, `test-install.sh`, workspace build green; `--version` prints `open-build` |
| **P — Provider registry + binding** | P1 `xai-grok-providers` crate (schema, parse, validation, HostBinding, provider models); P2 `ProviderId` in catalog/ACP meta + per-provider key store + resolution rules; P3 sampler binding + redirect + header policy | R (not hard); P3 after P1 | two-origin tests: no cross-host key, no redirect follow; registry inherits/overrides tested; global key only for the built-in provider |
| **B — Native backends** | B1 restore `ApiBackend` variants + Messages wire + converters; B2 restore client methods + L2 transforms + classifiers + actor dispatch; B3 per-backend headers/auth/defaults; B4 restore compaction/summary/aux arms; B5 wiremock/wire tests per backend | P (selection/auth), R (names); B1/B2 can be developed in parallel with P | each backend passes mock-server tests (stream, tools, thinking, 429/5xx); `xai-chat-state` import check green; existing Chat Completions suite unchanged |
| **T — Routing + cost** | T1 delete sampler routing + add shell routing module/config/eligibility; T2 per-prompt decision + per-request config override; T3 pin + `/route` config option + slash command + persistence; T4 route payload + `Route` item + guide/fixture; T5 per-model cost (route keying, payload, 3 consumers, unknown-model policy); T6 subagent decision | P + B | routed request bodies show the routed model; pin suppresses routing across turns; resume restores policy/pin; per-model cost equals the sum; status guide test green; `policy = off` leaves behavior unchanged |
| **H — Super-harness** | outside this question; family profiles keyed by `model_family` + backend | B + T | n/a here |
| **F — Final** | full workspace gate, egress/key-leak, evidence sweep, release dry run | all | recorded gates green; no `v0.2.0` tag unless the author publishes |

**Why this order:**

- **R first** because every later phase writes strings/tests/docs; the alternative (rename last)
  sweeps all new code a second time. R touches no logic, so it can land while P/B are being
  designed.
- **P before B** because the backend registry selects `api_backend`/auth/headers per provider, and
  the binding invariant must hold before a second protocol with a different auth header
  (`x-api-key`) is exposed. Restoring B0 in parallel is safe because it is code archaeology.
- **B before T** because routing across providers is only real when Messages/Responses can actually
  send; and the backend methods are where per-turn config overrides land.
- **T last of the core features** because it consumes the catalog, provider ids, backends, and
  cost plumbing. Per-model cost is meaningless before more than one model can be sent.
- **H after B/T** because family-specific prompting/tool behavior keys off `model_family` and the
  backend choice; designing it earlier would guess at both.

**Parallelization:** R can run in its own worktree; P1 (registry crate) and B1 (restore) are
independent; T4 (status-line item) and T5 (cost) both edit `StatusLineContext` and its fixture —
land T4's `route` field first, then T5's per-model field as a second additive change, or do them in
one phase with two plans (the previous research recommends the same ordering).

---

## 12. Integration points

| Boundary | Communication | Change |
|---|---|---|
| `xai-grok-shell` config ↔ `xai-grok-providers` | Rust types (`ProviderDef`, `ProviderRegistry`, `HostBinding`) | new dependency; shell keeps the model-entry merge |
| `xai-grok-shell` → `xai-chat-state` | `ChatStateHandle` commands; neutral `ConversationRequest` | no new provider/backend types may cross |
| `xai-grok-shell` → `xai-grok-sampler` | `SamplerConfig` + `ConversationRequest` + per-request config override | add `provider_id`/binding fields; add collect-with-config; delete routing fields |
| sampler ↔ `xai-grok-sampling-types` | wire types + converters | restore Messages/Responses modules and variants |
| `xai-grok-shell` → `xai-grok-pager` | ACP `SessionStatus(StatusLineContext)` | additive `route` + per-model usage fields; schema version stays 1 |
| `xai-grok-pager` → `xai-grok-shell` | ACP `SetSessionConfigOption` (`model_routing`), `SetSessionModelRequest` (+ pin meta) | new config id; pin clear flag |
| `xai-grok-shell` → session file | `PersistenceMsg::CurrentModel` / `Summary` | optional `routing_policy`, `pinned` (serde defaults) |
| `xai-grok-login` ↔ sampler/shell | `ResolvedCredentials` / `BearerResolver` | add `provider_id` + bound origin; per-provider saved key API |
| `xai-grok-pager-bin` ↔ release scripts | binary name, tarball name, `--version` shape | rename sweep |
| Product code ↔ egress scripts | allowlist wording and checks | plural providers; no new non-provider host |

---

## 13. Scaling and performance considerations

This is a single-user CLI; "scale" means startup cost, per-turn latency, and catalog size.

| Concern | Effect | Guidance |
|---|---|---|
| Provider registry parsing | Once per effective-config load | pure TOML parse, no I/O, no network |
| Model catalog size | Grows with user providers | `IndexMap` scan is fine; keep the picker filtered/lazy as today |
| Per-request config override | One `SamplerConfig` clone per routed turn | no actor rebuild; do not re-read config layers per turn |
| Routing decision | Pure classification + catalog lookup once per prompt | cache per `prompt_id`; never per HTTP attempt |
| Status-line per-model map | A few rows per session | `Vec`, not a map, in the status-line crate |
| Backend restore | Compile-time only | no new runtime services |

The only new outbound destinations are the user-configured provider origins. Everything else —
model lists, pricing, auth helper commands — stays local/user-declared.

---

## 14. Phase-specific research flags

| Phase topic | Why deeper research is needed |
|---|---|
| Messages/Responses wire details | The restored code is the baseline, but verify current provider API versions (`anthropic-version`, Responses schema/reasoning include), streaming event coverage, and error/retry shapes against live docs. Upstream code is pre-fork and may predate provider changes. |
| Provider config schema | The exact nesting (`[[model_providers.<id>.models]]` vs a map), the `api_base_url` semantics, and the API-version path convention (`base_url` includes `/v1`) are user-facing decisions; lock them in the phase plan and the config reference. |
| Key-to-host policy | HTTPS-only vs loopback HTTP, redirect policy, and whether MCP/web_fetch credentials share the same binding type; the transmission choke point is settled, the policy edges are not. |
| Routing economics per provider | `docs/TUNING.md` measured DeepSeek only; cache behavior differs across providers. The heuristic and default (off) are settled; the savings claims are not. |
| Rename inventory | Generate the literal list with a script at execution time; the counts here are a snapshot at `9ebea7a1`. Release/installer string assertions must be updated in the same commit or the pipeline fails on `--version`. |
| Super-harness (adjacent) | Family profiles and prompt/tool adaptation are a separate research item; this document only names the hook points (`model_family`, `system_prompt_label`, `use_concise`, backend converters). |

---

## 15. Open questions to lock before planning

1. **New crate vs `xai-grok-config-types` module** for the provider registry. Recommended: new
   crate; if a 96th member is rejected, a `providers` module in `xai-grok-config-types` is the
   fallback, but then `config-types` gains `xai-grok-sampling-types`.
2. **Move `AuthScheme` to `xai-grok-sampling-types`** (recommended) or duplicate the enum in the
   provider crate. Moving keeps one wire-auth vocabulary; the sampler re-exports it for
   compatibility.
3. **Provider model catalog shape**: nested `[[...models]]` tables (recommended) vs a
   `[model_providers.<id>.models.<id>]` map. The table form matches `[model.*]` and is easier to
   document; the map form keys duplicate the model id twice.
4. **Config-home migration**: legacy read fallback (recommended) vs one-time rename vs silent
   re-init. The first preserves existing sessions; the second is cleaner but destructive.
5. **Cross-family routing default**: same-family only (recommended) vs allow any eligible model.
   The former protects prompt/cache behavior; the latter is more aggressive cost control.
6. **Per-provider interactive key prompt**: env/auth-provider only for custom providers in v0.2.0
   (recommended) vs a provider-aware key modal. The store already supports multiple keys.
7. **D14 amendment**: unknown model → no estimate (recommended) vs keep the DeepSeek Pro fallback.
   The latter shows a wrong number for every BYO model.
8. **ACP namespace compatibility**: hard cut (recommended for a personal tool) vs dual-read in the
   leader for one release.
9. **Subagent routing**: off by default (recommended) vs inherit the root policy.
10. **Egress wording**: D10/`check-egress.sh` must say "configured model providers" (plural) and
    keep the HARD list unchanged; this is a documentation/gate edit, not a new destination.

---

## 16. Sources (read in this session)

| File | Used for |
|---|---|
| `.planning/PROJECT.md` (2026-12-11) | milestone scope, target features, constraints, D-reference context |
| `AGENTS.md` §7/§8, `DECISIONS.md`, `.planning/codebase/ARCHITECTURE.md` | existing crate map, ownership rules, adapter/egress constraints |
| `crates/codegen/xai-grok-sampling-types/src/types.rs` | `ApiBackend` (:1150), `SamplingConfig`, `ChatCompletion*` wire types |
| `crates/codegen/xai-grok-sampling-types/src/conversation.rs`, `conversation/chat_completions.rs` | neutral IR, converter pattern (`:317`) |
| `crates/codegen/xai-grok-sampler/src/client.rs` | `new` (:427), `post` (:689), `build_json_request` (:920), calls (:904, :1047), `restrict_deepseek_headers` (:203), `route_turn` (:611) |
| `crates/codegen/xai-grok-sampler/src/config.rs` | `SamplerConfig`, `AuthScheme` (:21), `model_routing` (:52) |
| `crates/codegen/xai-grok-sampler/src/{handle,shared_http,model_routing,events,stream/mod,stream_classify,actor/request_task}.rs` | dispatch, submit-with-config, redirect policy, routing heuristics, event union |
| `crates/codegen/xai-grok-shell/src/agent/config.rs` | `ModelInfo` (:3303), `ModelEntry` (:3557), `resolve_credentials` (:3930), global-key fallback (:3959), `sampling_config_for_model` (:4292), `acp_model_meta` (:4505+) |
| `crates/codegen/xai-grok-shell/src/agent/model_providers.rs` | `ModelProviderConfig` (:11), parser (:72), inheritance (:175) |
| `crates/codegen/xai-grok-shell/src/agent/model_catalog/mod.rs`, `resolution.rs` | catalog ownership, resolution, selection |
| `crates/codegen/xai-grok-shell/src/session/acp_session_impl/{sampler_turn,turn,status_line,model_switch,spawn}.rs` | turn funnel, per-turn config, status payload, model switch |
| `crates/codegen/xai-grok-shell/src/session/{persistence,commands}.rs`, `agent/session_config.rs`, `agent/handlers/config_option.rs`, `agent/handlers/model_switch.rs` | persistence, ACP config options, model switch/pin |
| `crates/codegen/xai-grok-shell/src/extensions/notification.rs` | usage projection, `modelUsage`, session updates |
| `crates/codegen/xai-chat-state/src/{usage,types,handle,actor/mutations,actor/request_builder}.rs` | ledger, credentials, request model, usage writer |
| `crates/codegen/xai-grok-status-line/src/{context,config,pricing}.rs` | payload contract, item enum, price table |
| `crates/codegen/xai-grok-pager/src/{app/status_line_policy,app/status_blocks,headless,headless/reducer/messages/usage,slash/commands/mod,app/actions,app/effects}.rs` | cost consumers, slash surface, `/model` dispatch |
| `crates/codegen/xai-grok-login/src/{credentials_store,auth_method,backend/grok}.rs` | per-provider key storage, env precedence, session gate |
| `crates/codegen/xai-grok-brand/src/lib.rs`, `crates/codegen/xai-dirs/src/lib.rs` | rename constants, home resolution |
| `crates/codegen/xai-grok-env/src/lib.rs`, `crates/codegen/xai-grok-config/src/endpoints.rs` | default endpoint, environment constants |
| `crates/codegen/xai-grok-pager/docs/user-guide/{11-custom-models,25-status-line,26-config-reference}.md` | provider/model config surface, status-line contract |
| `git show 1eeb322d^:…` for `messages.rs`, `conversation/{messages,responses}.rs`, `stream/{messages,responses}.rs`, old `client.rs`/`request_task.rs`/`stream_classify.rs` | recoverable native backend implementation |
| `scripts/check-egress.sh`, `scripts/key-leak-check.sh`, `.github/workflows/release.yml`, `install.sh`, `docs/INTERNAL-GROK-ENV-NAMES.md` | egress/rename/ release blast radius |
| `reqwest 0.12.24` `src/redirect.rs:239` | cross-host redirect strips only a fixed sensitive-header list |

---

*Architecture research for: `open-build` (v0.2.0) — provider registry, native backends,
key-to-host binding, routing, rename.*
*Researched: 2026-12-11*
