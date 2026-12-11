# Project Research Summary

**Project:** deepseek-build → `open-build`, milestone v0.2.0 "Open Build"
**Domain:** Multi-provider, bring-your-own-key terminal coding agent (Rust 1.94.0, 95 workspace members)
**Researched:** 2026-12-11
**Synthesized from:** STACK.md, FEATURES.md, ARCHITECTURE.md, PITFALLS.md, HARNESS-CLAUDE-CODE.md, HARNESS-OPENCODE.md, MODEL-ADAPTATION.md, HARNESS-QUALITY.md, HARNESS-CURRENT.md, plus PROJECT.md
**Confidence:** HIGH on build order, repository integration points, and requirement structure; MEDIUM on live provider API fields/versions and harness effect sizes

---

## Executive Summary

This milestone is mostly **restoration and wiring, not new client development**. Commit `1eeb322d` ("Chat Completions-only backend") deleted complete, working Anthropic Messages and OpenAI Responses implementations that are recoverable from `1eeb322d^` (roughly 10k lines across eight files). The provider config tables, per-provider credential file, routing policy/classifier, status-line payload, and usage ledger already exist in partial form. The product already has the TUI/headless loop, tools, permissions, sandbox, MCP, compaction, release pipeline, and eval harness. What is missing is: two backend variants and their dispatch, a provider-scoped registry and credentials API, the key-to-host security invariant, provider-aware routing and cost, the rename, and the model-adaptive/harness-quality work.

The central risk is **credential leakage and reasoning corruption**, not feature completeness. Today `resolve_credentials` can send the global `DEEPSEEK_API_KEY` to any model `base_url`; the session-token gate returns true for every URL; the sampler follows redirects and reqwest strips only a fixed header list (not `x-api-key`); and provider config parsing is deliberately lenient, so a typo silently falls back to `api.deepseek.com`. The second risk is cross-provider conversation state: DeepSeek wants a `reasoning_content` string, Anthropic requires signed thinking blocks replayed byte-exact, and OpenAI Responses requires opaque reasoning items with `encrypted_content`. A single generic sanitizer corrupts at least two of the three, and the failure appears on turn 2 of a tool loop.

The research converges on one build order: **restore the two backends first** (a git revert against a known commit, so restored files are renamed once), **then land the product rename and internal `GROK_*` codemod** (so all new provider/backend/routing code is born with final names), **then one combined provider-registry + credentials + key-to-host-binding phase** (binding must not lag the registry by even one release), **then the provider-neutral reasoning/capability layer**, **then routing/pins/`/route`/`Route`/per-model cost**, **then the evaluation foundation + model-adaptive super-harness**, **then harness quality/effectiveness**, and **finally gates, evidence, and release dry run**. This resolves the explicit disagreement between STACK/ARCHITECTURE (rename early) and PITFALLS (rename late); the rationale is in "One Build Order" below. The recommendation is 8 phases, with every requirement mapped to exactly one phase.

---

## Key Findings

### Recommended Stack

Keep the existing stack. No new workspace dependencies are required. The hand-rolled `reqwest 0.12.24` + `eventsource-stream 0.2.3` transport in `xai-grok-sampler` is the correct seam for all three backends; it already centralizes auth, host handling, retries, idle timeouts, and the egress invariant. Restore the deleted wire modules and stream transforms from `1eeb322d^` rather than writing an SDK client. The pinned patched `async-openai 0.33.1` fork (~`95b52eb`) stays for Responses types only; do not upgrade to upstream 0.43.0 in this milestone.

**Core technologies:**
- `reqwest` 0.12.24 + `eventsource-stream` 0.2.3 — HTTPS/SSE for Chat Completions, Messages, and Responses, through `xai_grok_extra_ca::build_reqwest_client`.
- Restored `xai-grok-sampling-types` modules (`messages.rs`, `conversation/messages.rs`, `conversation/responses.rs`) — Anthropic wire types, request builders, thinking signatures, cache breakpoints.
- Restored `xai-grok-sampler` modules (`stream/messages.rs`, `stream/responses.rs`, client dispatch arms, `stream_classify.rs`) — per-backend SSE transforms and error/content classification.
- `async-openai` 0.33.1 patched fork — Responses wire types only; `ResponseStreamEvent` has no unknown-variant catch-all, so a tolerant decoder is mandatory.
- `serde`/`serde_json` (with `preserve_order`), `url` 2.5.8 (origin parsing, never hand-parsed hosts), `http` 1, `indexmap` 2 — already in the tree.
- Existing `wiremock`/`mockito`/`axum` test infrastructure — per-backend raw-SSE and two-origin canary tests.

**Do not add:** an Anthropic SDK crate, a second SSE parser, `reqwest` 0.13 unification with MCP, an OS keychain/`keyring`, repo-wide `secrecy`/`zeroize`, `tiktoken-rs`, an ML routing classifier, any telemetry/APM crate, a startup model-catalog fetch, built-in Anthropic/OpenAI provider entries (vendor hosts only in user config/tests), a second provider config table, or a dependency on `opencode-ai` (see Conflicts; restore first).

### Expected Features

Market research across Claude Code, Codex CLI, aider, opencode, Cline, Crush, and Gemini CLI puts the whole milestone in the table-stakes band. The defining capability is a config-defined provider registry where a provider entry owns protocol, endpoint, credential source, and model list; provider-qualified identity (`provider/model`) everywhere; and per-provider credentials. Enforced key-to-host binding is effectively absent in the market and is open-build's differentiator and non-negotiable. Routing is rare; Gemini CLI's hidden default-on `auto` is the cautionary anti-pattern, while Claude Code's session-vs-default semantics and explicit pins are the good UX. Per-model cost is rare (Claude Code's headless `modelUsage` is the best public contract); open-build can lead by making estimates and unknown states explicit.

**Must have (P0 table stakes):** T1 registry, T2 qualified identity, T3 per-provider credentials, T4 host binding, T5 Messages backend, T6 Responses backend, T7 protocol selection with actionable mismatch errors, T8 mid-session switch, T9 headless selection, T10 routing off by default + `/route` + pin, T11 routed model visible per turn, T12 one decision per turn, T13 per-model pricing with an `unknown` state, T14 provider/model in the headless cost contract, T15 full rename surface, T16 migration/backward compatibility, T17 provider-grouped picker, T18 actionable provider errors, T19 no keys in project config, T20 egress remains configured-only.

**Should have (P1 differentiators):** D1 visible rebind UX (part of T4), D2 "why this route" and route history, D3 per-model/per-provider cost breakdown, D7 cost-basis label, D5 interactive `/provider add`, D9 session budget guard, D10 `providers test`.

**Defer to v0.2.x/v0.3+:** D8 project-local routing defaults; D4 capability-aware routing; D6 a full cross-provider reasoning-state guard beyond the P0 switch policy; native Gemini/Vertex, Bedrock SigV4, Azure; learned/Best-of-N routing; vector code index; parallel write agents without declared scopes; a hosted proxy or account system.

**Rename is a feature, not cosmetics.** The user already has `~/.deepseek-build` config, a saved key, sessions, project `.deepseek/`, and a `dsb` alias; a rename that loses them is a data-loss defect. Keep `DEEPSEEK_API_KEY` as the DeepSeek provider key (do not rename vendor credentials), keep `xai-grok-*` crate names (D2), but the ~435 internal `GROK_*` names are explicitly in this milestone per PROJECT.md and must land as an isolated mechanical phase.

### Architecture Approach

The shape is one neutral conversation IR with N wire adapters, a provider registry as data, and credentials as runtime capabilities bound to origins. A new leaf crate `xai-grok-providers` owns provider schema/validation/`HostBinding`/provider-scoped models; the runtime catalog stays in `xai-grok-shell`. Backends live where they did before: wire types in `xai-grok-sampling-types`, SSE transforms in `xai-grok-sampler`; `xai-chat-state` never imports a wire type. Routing is **session-owned**: resolve once per user prompt at `SessionActor::run_turn_via_sampler` entry, pass a per-request `SamplerConfig` override, delete the sampler-side routing opinion. The single credential transmission choke point is `SamplingClient::build_json_request`, after header/URL assembly and before `http.execute`; resolution sites fail closed first, and the choke point catches anything that slips through. Cost is priced per `UsageLedger.by_model` bucket keyed by the actually-served/pricing catalog id, not the current session model.

**Major components:**
1. `xai-grok-providers` (new leaf crate) — provider definitions, validation, `ProviderId`, `CredentialSource`, `HostBinding`, provider-scoped model defs; no shell/login dependency.
2. `xai-grok-sampling-types` — three-variant `ApiBackend`, restored Anthropic Messages wire module, Responses converters, neutral reasoning item, `AuthScheme`.
3. `xai-grok-sampler` — backend dispatch, restored Messages/Responses stream transforms, tolerant decoders, binding capture/enforcement, redirect-free HTTP, per-backend header policy.
4. `xai-grok-shell` — registry consumption, provider id on models, fail-closed credential resolution, session-owned routing/pins/persistence, `/route` ACP config option, status payload.
5. `xai-grok-login` — per-provider saved keys, env precedence, host-bound credential helpers; session-token gate made real or deleted.
6. `xai-grok-status-line` — `StatusLineRoute`, per-model usage buckets, `Route` item, pricing keyed by catalog id.
7. `xai-grok-pager` / `xai-grok-pager-bin` — `/route`, pickers, cost consumers, binary/rename surface.
8. `xai-grok-brand` / `xai-dirs` / `xai-grok-env` — one-file rename surface, legacy fallbacks, env helper, registry env constants.

**Patterns to follow:** provider definitions are data, credentials are capabilities; one neutral request + N adapters; decide in the session and render the decision; per-request config overrides instead of mutating shared defaults; host policy at the last possible moment; no routing or pricing re-derivation outside the single owner.

### Critical Pitfalls

1. **Global key fallback reaches any base URL (B1).** `resolve_credentials` falls back to the global key with the model's `base_url`; a user-defined Anthropic model with no key ships the DeepSeek key to `api.anthropic.com`. Prevention: credentials carry a bound origin and owner provider; non-DeepSeek providers fail closed with "provider X has no credential"; two-origin canary tests.
2. **Reasoning replay is provider-specific and a generic sanitizer corrupts it (A1).** Anthropic thinking blocks must be echoed complete and unmodified with signatures; OpenAI reasoning items need `encrypted_content` in stateless mode; DeepSeek needs every prior `reasoning_content` when tools are present, including no-tool turns. Prevention: producer-aware opaque payloads, per-backend converters on the whole sequence, explicit cross-provider drop-with-note policy, never synthesize signature/encrypted data, golden trajectory tests.
3. **Tool-call identity and SSE framing differ per protocol (A2, A4).** Responses `output_index` counts reasoning/message items; Anthropic streams named events with no `[DONE]` and in-band errors after HTTP 200; parallel calls merge or collide. Prevention: one accumulator per backend keyed by the right identity; done/stop event authoritative; raw-byte fixtures with byte-boundary splits; N calls require N results.
4. **Lenient provider config silently sends the key to the default host (D1, D3).** A typo or pruned `api_backend` leaves the model on `api.deepseek.com` with the DeepSeek key. Prevention: fail closed for provider/security fields, no default base URL for user providers, docs examples are parse tests, unknown backend values fatal.
5. **Per-model cost and rename state are silently wrong (C4, E3).** `PricingTable::for_model` falls back to DeepSeek Pro rates for any unknown model; the rename can orphan sessions/keys if the old home/project dir/namespace are not read. Prevention: unknown → "unpriced" (amend D14), price ledger buckets, dual-read migration shims for home/project/session namespaces, fixture tests.

---

## One Build Order (Reconciling the Rename Timing Conflict)

### The conflict

- **STACK.md** recommends: Phase A restore the two backends, **Phase B surface rename**, Phase C internal `GROK_*` codemod, Phase D registry, Phase E binding, Phase F routing, Phase G final gate.
- **ARCHITECTURE.md** recommends: **Rename first**, then registry + binding, then backends, then routing, then super-harness, then final. Its stated reason: every later phase writes strings/tests/docs; a rename last sweeps all new code a second time and rebases a 300-file mechanical diff onto feature work.
- **PITFALLS.md** recommends: registry/binding → backends → routing → **rename last (P4)** → verification/freeze. Its stated reasons: do not churn code still being reshaped, and keep compatibility shims for persisted data.

### Resolution: restore → rename → registry + binding → model layer → routing → super-harness → quality → gates

This adopts the STACK sequence with ARCHITECTURE's rename-early rationale, and answers PITFALLS' two objections directly:

1. **Restore first is non-negotiable.** The backends are code archaeology against a known commit (`1eeb322d^`), not a redesign. Restoring them after a rename would reintroduce old names into restored files and force a second sweep. This is the one point where STACK's ordering beats ARCHITECTURE's "rename first": ARCHITECTURE assumed no restoration debt.
2. **Rename before new feature code.** The registry, binding, routing, and super-harness code is net-new; writing it under `deepseek-build`/`DEEPSEEK_BUILD_*`/`GROK_*` names guarantees a second full sweep and a large rebase. The rename is textual and mechanical (brand constants + literal sweep + codemod), and it touches no provider/backend logic, so it can land as one reviewed change set. PITFALLS' "churn while code is being reshaped" concern applies to refactoring, not to a pre-feature textual sweep.
3. **PITFALLS' state-compatibility concern is a migration requirement, not a reason to reorder.** The rename phase ships read fallbacks for the config home, project dir, env vars, and persisted ACP method strings, plus fixture tests. Those shims are required whether the rename lands early or late; landing early means the shims and their tests exist before any new state is written.
4. **Registry and binding are one phase.** A registry that accepts user base URLs without binding credentials is a key-exfiltration feature. PITFALLS is explicit: binding must ship in the same phase as the registry, not after it. The phase may run as two plans (registry/credentials, then binding/SSRF) but both gates must pass before routing.
5. **Routing after binding and the reasoning layer.** A cross-provider route changes host, credential, backend, auth scheme, context window, pricing, and reasoning-replay rules together. Routing before binding turns a cost feature into a credential-exfiltration surface; routing before the reasoning switch policy corrupts tool loops.
6. **Super-harness after routing and the capability schema.** Family-specific prompting/caching/tooling keys off `model_family`, the backend choice, and the registry's capability table. Designing it earlier would guess at both.
7. **Evaluation foundation first inside the super-harness phase.** HARNESS-QUALITY's rank-1 finding: the current 21-task suite is at ceiling (63/63 for both models), so adaptation and quality claims cannot be measured. The eval upgrade is the first plan of Phase 6, before any per-family default is claimed.
8. **Final gates last.** Evidence must be artifact-backed: count-asserted test gate, per-provider egress audit, key-leak scan, branding/install/release dry run, and opt-in live smoke per backend.

### Resulting phase order

| # | Phase | Why it sits here |
|---|-------|------------------|
| 1 | Backend Restoration (Messages + Responses) | Revert against a known commit; every later phase builds on `ApiBackend`; restored files are renamed once |
| 2 | Rename Foundation + Internal `GROK_*` Codemod | New feature code is born with final names; one mechanical sweep; migration shims land with it |
| 3 | Provider Registry + Per-Provider Credentials + Key-to-Host Binding | The security invariant; registry without binding is a leak; both gates precede routing |
| 4 | Provider-Neutral Model Layer + Reasoning Replay | Backends exist and providers are identified; opaque payloads and capability schema must exist before routing across providers |
| 5 | Routing, Pins, `/route`, `Route`, Per-Model Cost | Consumes registry, binding, backends, capability schema, and ledger |
| 6 | Evaluation Foundation + Model-Adaptive Super-Harness | Measurement first, then per-family prompt/cache/tool defaults; capability schema already exists |
| 7 | Harness Quality / Coding Effectiveness | Verification gate, masking, edit discipline, context economy, subagents, plan policy — measured on the Phase 6 suite |
| 8 | Final Gates, Evidence, Release Dry Run | All invariants re-run together; author publishes `v0.2.0` |

---

## Requirement-Category Proposal

| Prefix | Category | Scope | Phase(s) |
|--------|----------|-------|----------|
| REG | Provider registry & per-provider credentials | `[model_providers]` schema, provider-scoped models, credential store, identity, trust boundaries, inspect | 3 |
| BIND | Key-to-host binding & SSRF defense | Origin-bound credentials, transmission choke point, redirects, SSRF/rebinding, secret hygiene, leak tests | 3 |
| BACKEND | Native Anthropic Messages + OpenAI Responses backends | `ApiBackend` variants, wire requests, SSE transforms, tolerant decoding, stop reasons, conformance, side calls, header policy, IR purity | 1, 3, 4 |
| REASON | Reasoning replay across providers | Neutral reasoning item, opaque payload preservation, per-provider replay, cross-provider switch policy, tool-call identity, golden trajectories | 1, 4 |
| ROUTE | Routing, pins, `/route`, `Route`, per-model cost | Policy/targets, one decision per prompt, pins/resume, command and status item, per-model ledger pricing, headless parity, guards | 5 |
| RENAME | Product rename & migration | Brand constants, binary/installer/release, config home, project dir, env precedence, ACP namespace, internal `GROK_*`, docs, aliases, egress gate | 2 |
| ADAPT | Model-adaptive harness | Capability schema, prompt family blocks, per-family request lowering, cache layout/warmth, tool policy, usage/stop adapters, timeouts/retries | 4, 6 |
| QUAL | Harness quality | Eval upgrade, verification gate, observation masking, context economy, edit discipline, subagent roles, plan policy, reviewer/evidence, per-family matrix | 6, 7 |
| GATE | Gates & evidence | Test/format/clippy, egress, key leak, branding/install, live smoke, docs/config, release dry run, decision log | 8 |

**Priority key:** P0 = must ship in v0.2.0; P1 = should ship if the milestone allows; P2 = if safe, not a blocker. Every requirement below is assigned to exactly one phase.

---

## Atomic Requirements

### REG — Provider registry & per-provider credentials

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| REG-01 | P0 | `[model_providers.<id>]` parses `name`, `base_url`, `api_backend`, `auth_scheme`, `credential`, `env_key`, `anthropic_version`, `store`; a provider with models and no valid `base_url`, or an unknown security field, is a fatal config error and never defaults to `api.deepseek.com`. | Typo fixture produces a config error and zero requests |
| REG-02 | P0 | Provider-scoped models via `[[model_providers.<id>.models]]`; merge precedence is embedded defaults < provider models < explicit `[model.<id>]`; duplicate ids warn naming both providers; explicit entry wins. | Precedence matrix test |
| REG-03 | P0 | Per-provider credential API: load/save/remove a key by provider id in `credentials.json`; atomic 0600 write; preserve other entries; refuse insecure permissions, empty/control-character keys; file stays version 1; legacy `"deepseek"` id maps to the built-in provider. | Store tests incl. 0600 and preservation |
| REG-04 | P0 | Provider-qualified identity `provider/model` works in `/model`, `--model`, session persistence, status line, and headless JSON; unambiguous bare ids still resolve; picker groups by provider and excludes models with no resolving credential. | Parser tests plus two providers exposing the same model id |
| REG-05 | P0 | A built-in `deepseek` provider is synthesized from the legacy endpoints/default catalog/saved `"deepseek"` key; the global `DEEPSEEK_API_KEY`/`DEEPSEEK_BUILD_API_KEY`/saved deepseek key are usable only by that provider. | Old/new config fixture resolves identically; cross-provider global-key test fails closed |
| REG-06 | P1 | Lower-trust layers (campaign patches, `DEEPSEEK_BUILD_CONFIG` overlay, project config, requirements) cannot create or redirect a provider or credential; registry tables are in the deny/strip lists and kept out of the overlay allowlist. | One negative test per layer |
| REG-07 | P1 | `open-build inspect` reports resolved provider, origin, backend, credential source id (never the value), and model catalog; `config_docs` covers registry keys and the backend enum. | `config-docs` pass plus inspect snapshot |

### BIND — Key-to-host binding & SSRF defense

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| BIND-01 | P0 | Every credential carries one owner provider and a bound origin (scheme + lowercase host + normalized port); a model that overrides the provider origin but declares no own credential loses the inherited credential with a warning. | Resolution test for origin override |
| BIND-02 | P0 | `SamplingClient::new` captures the binding; `build_json_request` authorizes the final URL origin before send and refuses mismatch; the error names provider and origins, never the key. | Unit test at the choke point; no request emitted |
| BIND-03 | P0 | Config validation: HTTPS required for non-loopback; userinfo/fragments rejected; loopback/private/link-local/CGNAT/benchmark/IPv4-mapped ranges rejected unless explicit `allow_local_provider`; connect-time IP pin or peer re-check defeats DNS rebinding; base-URL `/v1` convention documented and duplicate version segments rejected. | Address-class corpus, rebinding resolver test, copied-URL forms |
| BIND-04 | P0 | Redirects are disabled on every credential-bearing sampling client; a 3xx becomes an actionable configuration error; no auth or env header survives a hop. | Loopback 301/302/307/308 canary: second server records zero requests |
| BIND-05 | P0 | Two-origin canary suite proves provider A's key never appears on provider B's request, `DEEPSEEK_API_KEY` is never sent to the Anthropic mock, and a lookalike host table (subdomain, suffix, userinfo, port, scheme downgrade, trailing dot, punycode, uppercase, IP literal) is rejected. | Wiremock header assertions |
| BIND-06 | P1 | Per-provider precedence is model inline > provider `env_key` (first set) > auth-provider token > saved key; no global fallback outside the built-in deepseek provider; a missing key fails closed naming the provider and the fix. | Precedence matrix |
| BIND-07 | P1 | No literal secrets in `extra_headers`/`query_params` for registry providers (env-referenced headers only); auth-header redaction is derived from the credential slot; provider error bodies and URLs are scrubbed; `auth_prefix` logging is not widened. | Config rejection + log scan |
| BIND-08 | P1 | `key-leak-check.sh` covers per-provider canaries (`sk-`, `sk-ant-`, `sk-proj-`, `key=` shapes), defaults to fail-closed, and is green over a two-provider session. | Script run + planted-leak negative |

### BACKEND — Native Anthropic Messages + OpenAI Responses backends

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| BACKEND-01 | P0 | `ApiBackend` has `ChatCompletions`, `Responses`, `Messages` with serde `chat_completions`/`responses`/`messages`; restored per-variant `supports_native_schema` (Messages false), `forwards_prompt_cache_key` (Responses true), `default_max_request_bytes` (50 MiB/50 MiB/30 MB). | Enum/serde tests; config values from the user guide parse |
| BACKEND-02 | P0 | Messages backend sends `{base}/messages` with default `x-api-key`, a configurable required `anthropic-version`, and required `max_tokens` (validated, `budget_tokens < max_tokens`); top-level `system`; `tool_use`/`tool_result` blocks; streaming `thinking`/`signature_delta`; usage full prompt = input + cache read + cache creation. | Raw request-byte and SSE fixtures; token invariant on known numbers |
| BACKEND-03 | P0 | Responses backend sends `/responses` with `store:false`, input item array, flat function tools, `instructions`, `reasoning.effort`; `function_call`/`function_call_output` paired by `call_id`; usage from `response.completed`; `incomplete_details`/`failed` mapped; `patch_reasoning_text_types` retained. | Mock server request/response tests |
| BACKEND-04 | P0 | SSE decoding is tolerant: parse the event envelope first; unknown non-terminal events are skipped with a debug log; unknown output items are retained as raw JSON for replay; terminal `message_delta`/`completed` parsing cannot discard already-streamed content; no `[DONE]` assumption outside Chat Completions. | Adversarial event corpus + unknown-event fixture |
| BACKEND-05 | P0 | `StopReason` is extended (Stop, Length, ToolCalls, ContentFilter, StopSequence, Pause, Refusal, ContextWindowExceeded, Incomplete, ProviderUnavailable, Interrupted, ProtocolError) with the raw provider reason retained; truncation/filter/incomplete beats tool intent; an incomplete tool call is never executed. | Table-driven stop values incl. incomplete-with-tool-call |
| BACKEND-06 | P0 | Each backend passes a raw-SSE and request-byte conformance suite: create, stream, parallel tool calls, thinking, usage, 429/5xx, and a 3+ turn tool loop; assertions cover path, auth header, required fields, system placement, and tool schema shape. | `wiremock` suite; byte-boundary split property test |
| BACKEND-07 | P1 | Compaction, title, recap, turn-summary, and prompt-suggestion side calls dispatch per backend and complete a session on a non-Chat model. | Forced compaction/summary test on Messages and Responses |
| BACKEND-08 | P1 | Final request assembly applies per-backend/provider policy: product tracking headers only to the built-in DeepSeek provider; auth/version/content headers by scheme; `max_request_bytes` per backend; `env_http_headers` included; no credential header outside the binding origin. | Header snapshot tests; header-policy unit tests |
| BACKEND-09 | P1 | `xai-chat-state` imports no provider wire type (`ChatCompletion*`, `messages::`, `types::responses`); the neutral `ConversationRequest`/`ConversationResponse`/`ConversationItem`/`TokenUsage`/`ApiBackend` remains the whole contract. | CI grep/test over `xai-chat-state/src` |

### REASON — Reasoning replay across providers

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| REASON-01 | P0 | A neutral `ReasoningItem { display_text, provider, model, provider_payload, credential_id? }` preserves provider bytes verbatim; bridges to/from `rs::ReasoningItem` keep existing paths working; legacy `ReasoningContent` is read-only for old sessions. | Round-trip tests; old-session fixture loads |
| REASON-02 | P0 | Anthropic `thinking` and `redacted_thinking` blocks are replayed complete, unmodified, in original order alongside `tool_use`; they are never synthesized or edited; signature round-trip is byte-identical. | Signature byte test and modified-block rejection fixture |
| REASON-03 | P0 | OpenAI reasoning items are replayed in order with function calls; stateless requests include `reasoning.encrypted_content`; a reasoning item is never replayed by id in stateless mode; unknown output items are preserved. | Two-turn stateless replay fixture |
| REASON-04 | P0 | DeepSeek `reasoning_content` backfill and typographic-quote repair remain DeepSeek-family only; no generic sanitizer runs on Messages/Responses turns. | Cross-backend sanitizer negative tests |
| REASON-05 | P0 | Switch policy: same provider+model+credential → byte-exact replay; different provider/model → drop reasoning with a visible note while keeping assistant text; a provider that requires preservation → refuse the switch with an actionable error; resume restores the pin, never another provider's reasoning; no fabricated signature/encrypted data. | Switch/resume matrix per backend |
| REASON-06 | P1 | One tool-call accumulator per backend keyed by the correct identity (Chat `index`, Messages block `index`, Responses `item_id`; `output_index` for ordering only); the done/stop event is authoritative for arguments; N started calls require N validated results with parseable JSON, else the turn fails. | Parallel-call raw fixtures; N calls → N results |
| REASON-07 | P1 | Golden-trajectory tests send the same internal transcript through all three backends and assert equivalent neutral responses; second-turn replay byte-matches what each provider requires; signature/encrypted-content lengths are unchanged. | Golden corpus per backend |

### ROUTE — Routing, pins, `/route`, `Route`, per-model cost

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| ROUTE-01 | P0 | `[models.routing]` supports `off|low|high|auto` (default off); `cheap`/`strong` are catalog ids resolved to full `RouteTarget {catalog_id, provider_id, model, origin, credential, context_window, pricing_model, effort, thinking}`; no hardcoded vendor model ids. | Config test; default-off behavior identical to today |
| ROUTE-02 | P0 | The session owns one routing decision per user prompt at turn entry, held across all sampler rounds and tool calls; the classifier is pure/local; the sampler routing opinion is deleted; a per-request `SamplerConfig` override carries the routed target. | Request-body test: routed model per prompt; one decision in a multi-round tool loop |
| ROUTE-03 | P0 | `/model` and `/effort` create a session pin; the pin suppresses routing and always wins; the pin persists in the session file and resume restores the pin (not the last route); clearing the pin is one command/flag. | Pin → route → resume test |
| ROUTE-04 | P0 | `/route` shows policy, targets, last/next decision, and reason; `/route off|auto|low|high|cheap|strong|unpin` is reversible in one step; ACP exposes `model_routing` as a `SetSessionConfigOption`. | Slash/ACP tests; revert test restores configured model |
| ROUTE-05 | P0 | An opt-in `Route` status-line item renders the served model, provider, and reason; the payload is additive and does not bump the schema version; a turn-log breadcrumb exists for users without the item. | Status-line fixture + guide-sync test |
| ROUTE-06 | P0 | Cost is computed from `UsageLedger.by_model` keyed by the actually served/pricing catalog id; TUI and headless share one pricing function; a mixed-model session total equals the sum of per-model rows; provider-reported cost wins; an unknown/unpriced model shows "unpriced" with no estimate (D14 amended). | Mixed-model hand-math test; TUI/JSON equality |
| ROUTE-07 | P1 | Headless JSON includes the served model/provider and per-model usage rows; TUI and headless agree exactly on a routed turn; `estimate: true` is retained. | Headless fixture + equality test |
| ROUTE-08 | P1 | Eligibility guards: no pin, same `agent_type`/`model_family` by default (cross-family opt-in), credential resolves and is bound, context window fits the current prompt plus reserve, model visible/selectable; a failed guard skips routing with a recorded reason and never errors; subagents route only if configured. | Guard matrix; skipped-route reason visible |

### RENAME — Product rename & migration

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| RENAME-01 | P0 | Brand constants flip in one file: `NAME=open-build`, `CONFIG_DIR_NAME=.open-build`, `PROJECT_DIR_NAME=.ob`, `SYSTEM_CONFIG_DIR=/etc/open-build`, `ENV_PREFIX=OPEN_BUILD`, `HOME_ENV_VAR=OPEN_BUILD_HOME`, `HEADER_PREFIX=x-open-build`, new `ACP_NAMESPACE=open-build`; legacy constants are added alongside. | Branding unit tests |
| RENAME-02 | P0 | Binary, artifacts, release workflow, installers, container, and Homebrew formula rename atomically: `[[bin]] open-build`, tarball names, `SHA256SUMS` patterns, `--version` greps, `install.sh`/`install.ps1`, `ob` no-clobber, and `scripts/test-install.sh`; the old installer still installs old releases. | Fake-release install harness + `actionlint`/`shellcheck` |
| RENAME-03 | P0 | Config-home precedence: `OPEN_BUILD_HOME` > `DEEPSEEK_BUILD_HOME` (warn) > `~/.open-build` > `~/.deepseek-build` read in place (warn once) > create `~/.open-build`; no auto-move or merge; credentials/sessions/logs stay together. | Five-branch temp-home tests |
| RENAME-04 | P0 | Project-dir precedence `.ob` > `.deepseek` > `.grok`; `.ob` wins when both exist; writes go only to `.ob`; project config still cannot store keys. | Fixture tests for precedence and key rejection |
| RENAME-05 | P0 | Product env precedence `OPEN_BUILD_*` > `DEEPSEEK_BUILD_*` with a one-time warning; `DEEPSEEK_API_KEY` remains the DeepSeek provider credential and is not renamed; provider keys keep vendor names; the lookup helper never logs values. | Env precedence tests; legacy DeepSeek auth still works |
| RENAME-06 | P0 | ACP outbound methods advertise `open-build/*`; inbound parsing accepts `deepseek-build/*` for one release; persisted session method strings are dual-read; `branding_surface` asserts the new namespace and rejects old tokens outside an explicit allowlist. | Branding test + old-session replay fixture |
| RENAME-07 | P0 | Internal `GROK_*` codemod: 435 names / 1,529 occurrences / 284 files renamed in categorized commits (build/CI and workflow first, runtime per crate, tests, scripts/evals/docs); no silent env fail-open; `GROK_VERSION` and release stamping handled; negative egress tests intact. | Per-area builds; old names absent from product code with allowlist; release dry run |
| RENAME-08 | P1 | README/user guide/config reference/examples use `open-build`, `~/.open-build`, `.ob`, `OPEN_BUILD_*`; non-affiliation disclaimer covers Open Build Service/OpenBuild; historical evidence is not rewritten; attribution/NOTICE files ship. | Docs example test; evidence allowlist |
| RENAME-09 | P1 | Installer creates `ob` only when no real file exists; `dsb` remains a deprecated alias for one release; uninstall removes only links it owns. | Installer harness assertions |
| RENAME-10 | P1 | `check-egress.sh --strict` treats `deepseek-build`/`DEEPSEEK_BUILD` as legacy-branding tokens with auditable `egress-allow:` markers; HARD patterns unchanged; gate exits 0. | Gate run |

### ADAPT — Model-adaptive harness

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| ADAPT-01 | P0 | A per-model capability schema covers family, wire, context/output limits, reasoning support/surface/round-trip/preserve/effort levels/default/display/disable, tool parallel/disable/choice/strict/result placement, cache mechanism/max breakpoints/min tokens/TTL/usage fields/invalidators, sampling parameter policies, max-output field/range/stop count, prompt system role/formatting/reasoning instruction/cache layout/family block, and request max bytes/timeout/stream usage; conservative `Generic` defaults; explicit overrides win; invalid combinations fail at load. | Capability resolution tests; contradictions rejected |
| ADAPT-02 | P0 | The prompt is split into a shared core plus a per-family block; `<deepseek_model>` moves to the DeepSeek block and drops the unverified 128-token claim; volatile date/cwd facts are delivered late, not in the cached system prefix; no family block names another provider; templates are re-encrypted. | `encrypt_templates.py`, `test_encrypted_templates_not_stale`, prompt snapshot per family |
| ADAPT-03 | P0 | Per-family request lowering: Anthropic omits `temperature`/`top_p`/`top_k` unless the capability accepts them and uses adaptive thinking + `output_config.effort` where supported (budget otherwise); OpenAI uses `reasoning.effort`/`max_output_tokens`; DeepSeek keeps `thinking` + `reasoning_content`; forced tool choice is downgraded per capability with one warning per model. | Golden request fixtures per family |
| ADAPT-04 | P0 | Cache layout discipline per family: stable tool array first, stable system instruction, append-only messages; Anthropic places at most four `cache_control` breakpoints at stable boundaries; DeepSeek/OpenAI rely on a byte-stable prefix; `prompt_cache_key` is sent only where the backend forwards it. | Request-byte tests; prefix-hash stability test |
| ADAPT-05 | P1 | A cache-warmth oracle derives warmth from the last request time and provider TTL; the harness never mutates the middle of a warm prefix; tool-result clearing/pruning runs only when cold or at a compaction boundary; cache hit ratio is visible in `/usage`/status. | Warm/cold policy tests; cache-hit telemetry |
| ADAPT-06 | P1 | Per-family tool policy selects the preferred edit format (`search_replace`/`hashline` for content-anchored families, `apply_patch` for models trained on it), parallel-call guidance, manifest/description verbosity, and lean descriptions for small-context models; the tool manifest does not swap mid-session. | Manifest snapshot per family; tool-policy unit tests |
| ADAPT-07 | P1 | Usage/stop adapters per family preserve the invariant `prompt_tokens` is the full prompt (Anthropic sums input + cache read + cache creation), expose the cached subset, cache creation/write, and reasoning tokens, and retain the raw stop reason; `total_tokens` comes from the provider when reported. | Invariant fixtures per family |
| ADAPT-08 | P2 | Per-family timeouts/retry classification: long chunk timeout for DeepSeek, `retry-after` capped, certificate failures never retried, unreachable-host budget separate, and at most one capability-correction retry. | Retry classifier tests |

### QUAL — Harness quality

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| QUAL-01 | P0 | Eval upgrade before adaptation claims: L2 repo-scale Rust-first tasks (12–20), L3 long-horizon tasks (8–12), L4 adversarial/trap tasks (6–10); process metrics (edit failures, verification coverage, turns to first correct patch, compactions); trajectory capture; paired confidence intervals; five-run re-baseline; a held-out set. | Suite runs; both-ways fixture validation; paired report |
| QUAL-02 | P0 | Verify-before-done gate: detect the narrowest project check, run it at turn end when files changed and no check ran since the last edit, feed truncated failures back within the existing continuation cap, fail open on timeout, and checkpoint on green; a "done" claim requires a verification event. | False-done and self-undo tests; seeded-bug tasks |
| QUAL-03 | P0 | Observation masking before summarization: replace old tool outputs with one-line placeholders (command, exit code, bytes, saved path), keep the last K≈5–10 results plus errors/current reads/current verification, and summarize only if the context is still over threshold; never mask the system prompt, current request, or plan. | Cost per solved task; post-compaction recovery |
| QUAL-04 | P0 | Context economy: centrally enforced per-tool result caps with a full-output file and a continuation pointer; read-before-write completed including Bash-read equivalence, partial-read rejection, and CRLF handling; Bash mutation detection invalidates read state/LSP; no default vector index. | Edit/diagnostic tests; truncation pointer test |
| QUAL-05 | P0 | Edit discipline: content-anchored tiers (exact LF view → typographic normalization → line-wise trailing-whitespace), unique-match default, "already applied" and miss hints, CRLF offset mapping, per-path lock, atomic write; line-number ranges never default; first-try edit success is instrumented. | 30-case edit corpus; telemetry |
| QUAL-06 | P1 | Subagent roles: `explore` (read-only, Flash), `plan`, `general`, `review` (fresh context, task + diff + checks); background by default with a completion message; depth/concurrency caps; ~2K-token summary contract with file:line evidence; no parallel writers without declared disjoint scopes. | Subagent tests; main-context token share |
| QUAL-07 | P1 | Plan policy: auto-suggest for tasks touching ≥3 files or feature requests; feed the issue text, not a repo map; cap plan output; periodic plan reminder; skip planning for short fixes; do not grade compliance. | L3 pass/turn/cost comparison |
| QUAL-08 | P1 | Clean-context reviewer for large diffs (task, diff, check output, read-only tools; concrete failing scenario or approve; budget cap; different model when available) and an evidence convention in the final message. | Reviewer fixtures; false-done delta |
| QUAL-09 | P1 | Re-run E3a/E3b/E3d on the hard suite; measure the per-family harness matrix (edit format, thinking policy, descriptions, compaction) one variable per arm; TUNING.md entries include failures; ceiling results are never cited as settled. | Paired experiment log |

### GATE — Gates & evidence

| ID | P | Requirement (testable) | Verify |
|----|---|------------------------|--------|
| GATE-01 | P0 | `cargo fmt --all --check`, clippy 0 errors, and the workspace test suite are green; the count-asserted `test-gate.expected` is refreshed on a green run with provenance, never hand-edited; the `config-docs` step is included. | Gate script output |
| GATE-02 | P0 | `check-egress.sh --strict` exits 0; runtime egress is audited per provider with one allowed API host per run (no wildcard); a negative test proves an unconfigured provider host is refused. | Per-provider audit + negative test |
| GATE-03 | P0 | `key-leak-check.sh --scan` is green over `docs/evidence/` and new transcripts with per-provider canaries; default mode is fail-closed; no key appears in argv or logs. | Script run + planted-key negative |
| GATE-04 | P0 | `branding_surface`, `test-install.sh`, `actionlint`, and `shellcheck` are green after the rename; installing from a fake new-name release works; old-release install is documented. | Gate run |
| GATE-05 | P0 | Opt-in live smoke per backend with throwaway keys: 3+ turns with tools, parallel calls, reasoning replay, and usage/cost; transcripts are normalized and scanned; the default gate uses wiremock only. | Recorded evidence per provider |
| GATE-06 | P0 | `config_docs` plus worked-example parse tests pass; `26-config-reference.md`, `11-custom-models.md`, and `25-status-line.md` are updated in the same phase as the code. | Docs tests |
| GATE-07 | P1 | Release dry run on a throwaway tag; tarballs contain `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`; the installer verifies SHA-256 before extraction; no `v0.2.0` tag unless the author publishes. | Dry-run artifacts |
| GATE-08 | P1 | `DECISIONS.md` records the D5 reversal, the D14 unknown-price amendment, and the D1/D2/O4 rename entry; `AGENTS.md` §0, `KNOWN-ISSUES.md`, and `TESTING.md` are refreshed with the new gates/evidence. | Document review |

---

## Implications for Roadmap

### Phase 1 — Backend Restoration (Messages + Responses)

**Goal:** Restore native Anthropic Messages and OpenAI Responses behind the adapter seam with zero behavior change for existing DeepSeek users.
**Requirements covered:** BACKEND-01..07, REASON-06.
**Rationale:** This is a revert against `1eeb322d^`, not new development. Every later phase builds on `ApiBackend`; doing it before the rename means the restored files are swept exactly once.
**Delivers:** three-variant `ApiBackend`; restored wire modules, client methods, stream transforms, classifiers; tolerant decoders; `anthropic-version`, `max_tokens` validation, `store:false`; per-backend side-call dispatch; per-backend tool-call accumulators.
**Pitfalls to embed:** A1 (thinking-signature mapping preserved), A2 (tool-call identity), A3 (stop/truncation), A4 (SSE framing), A5 (usage full-prompt invariant), A6 (request conformance), D3 (backend values are now real; unknown values still must fail), F1 (raw-byte fixtures).
**Depends on:** none (cut from the frozen tree).
**Exit evidence:** sampling-types and sampler unit tests; wiremock matrix for all three backends; existing Chat Completions suite unchanged; a 3+ turn tool loop per backend.

### Phase 2 — Rename Foundation + Internal `GROK_*` Codemod

**Goal:** The user-visible product is `open-build` everywhere; existing state remains readable; internal `GROK_*` env names are gone.
**Requirements covered:** RENAME-01..10.
**Rationale:** All later phases write new code and new docs; writing them under old names guarantees a second sweep and a large rebase. The migration shims answer PITFALLS' state-compatibility concern.
**Delivers:** brand constants; env/ACP/home/project helpers; binary/installer/release/container/formula rename; config-home and project-dir read fallbacks; legacy env precedence; ACP dual-read; internal codemod; docs and gate updates; `ob`/`dsb` aliases.
**Pitfalls to embed:** E1 (branding gate must learn the new legacy tokens), E2 (`DEEPSEEK_API_KEY` is a provider key), E3 (config home/project/session migration), E4 (release pipeline coupling), E5 (build-time vs runtime vs test `GROK_*`), E6 (evidence/repo URL), F3 (expected counts).
**Depends on:** Phase 1 (restored files present so one sweep covers them).
**Exit evidence:** `branding_surface`, `check-egress.sh --strict`, `key-leak-check.sh`, `test-install.sh`, `actionlint`, `shellcheck`, workspace build; old-env/old-home/old-session fixtures; `open-build --version`.

### Phase 3 — Provider Registry + Per-Provider Credentials + Key-to-Host Binding

**Goal:** A user can define a provider, give it a key, and that key can only ever reach that provider's origin.
**Requirements covered:** REG-01..07, BIND-01..08, BACKEND-08.
**Rationale:** This is the security invariant of the milestone. A registry without binding is a key-exfiltration feature; PITFALLS requires them in the same phase. Binding must land before routing can move a turn across providers.
**Delivers:** `xai-grok-providers` schema/validation/`HostBinding`; provider-scoped models; per-provider credentials API; provider-qualified identity; built-in deepseek provider; fail-closed trust boundaries; `CredentialBinding` at resolution and at `build_json_request`; redirect-free clients; SSRF address-class rejection/rebinding defense; header policy; inspect; leak tests.
**Pitfalls to embed:** B1 (global fallback), B2 (redirects), B3 (SSRF/rebinding), B4 (lookalike hosts), B5 (key side channels), B6 (credential precedence/inheritance), D1 (typo fail-closed), D2 (single source of truth/migration), D3 (backend validation), D4 (lower-trust layers), F4 (no egress wildcard), T19/T20.
**Depends on:** Phase 2 (final names; new crate born as open-build code).
**Exit evidence:** registry parse/merge tests; credentials-store tests; two-origin canary suite; key-leak scan; `config-docs`; `inspect` snapshot; all old-config fixtures resolve identically.

### Phase 4 — Provider-Neutral Model Layer + Reasoning Replay

**Goal:** One neutral conversation model with per-provider opaque payloads and a capability table; reasoning survives replay and provider switches by explicit policy.
**Requirements covered:** REASON-01..05, REASON-07, BACKEND-09, ADAPT-01, ADAPT-07.
**Rationale:** Anthropic signatures, OpenAI encrypted items, and DeepSeek strings all need a place to live; building them on `rs::ReasoningItem` would force three hacks. Routing across providers cannot be safe until the switch policy exists.
**Delivers:** neutral `ReasoningItem` + `ProviderTrace`; byte-exact per-provider replay; cross-provider drop-with-note/refuse policy; golden trajectories; `xai-chat-state` wire-import ban; capability schema with family presets; usage/stop adapters.
**Pitfalls to embed:** A1 (reasoning as a string), A5 (usage normalization), M1 (id ambiguity), MODEL-ADAPTATION's critical list (tool placement, sampling parameters, forced choice, cache invalidation, pricing fallback).
**Depends on:** Phase 1 (backends) and Phase 3 (provider identity/credentials).
**Exit evidence:** golden trajectory per backend; signature/encrypted-content byte tests; capability resolution tests; usage invariants; chat-state import check.

### Phase 5 — Routing, Pins, `/route`, `Route`, Per-Model Cost

**Goal:** Opt-in routing that is visible and reversible, with honest multi-provider cost accounting.
**Requirements covered:** ROUTE-01..08.
**Rationale:** Routing consumes the catalog, provider ids, backends, binding, and cost plumbing; all must be correct first. Per-model cost is meaningless before more than one model can actually be sent.
**Delivers:** provider-aware `RouteTarget` and `[models.routing]`; one decision per prompt in the shell; per-request config override; pins and resume; `model_routing` ACP option; `/route`; `Route` status item; ledger-keyed per-model pricing with unknown state; headless parity; eligibility guards.
**Pitfalls to embed:** C1 (cache-destroying route thrash), C2 (pin/resume), C3 (cross-provider route carries only a model string), C4 (whole session priced at one model), C5 (headless/resume/compaction/subagent paths), M3 (route visibility), D14 (unknown pricing).
**Depends on:** Phases 3 and 4.
**Exit evidence:** routing unit tests; mixed-model cost equals hand math; pin → route → resume; `/route off` restores the configured model; TUI/JSON equality; `policy=off` behavior unchanged.

### Phase 6 — Evaluation Foundation + Model-Adaptive Super-Harness

**Goal:** A suite that can measure hard work, then per-family prompt/caching/tool defaults proven on it.
**Requirements covered:** QUAL-01 (first plan), ADAPT-02..06, ADAPT-08.
**Rationale:** HARNESS-QUALITY's rank-1 finding is the measurement problem; every adaptation claim is folklore until L2/L3/L4 exist. The capability schema from Phase 4 gives the knobs; this phase sets and measures them per family.
**Delivers:** L2/L3/L4 tasks + process metrics + trajectories + paired CIs; prompt shared core + family blocks; per-family request lowering; cache layout and warmth oracle; per-family tool policy; timeouts/retries.
**Pitfalls to embed:** the ceiling caveat (E3 results are cost-only), prompt anti-patterns (128-token claim, timestamps in system, reordering tools), cache invalidation, sampling-parameter 400s, version-sensitive model matrix, no native Gemini backend in this milestone.
**Depends on:** Phases 1, 3, 4; Phase 5 for per-role routing in the harness matrix.
**Exit evidence:** L2/L3/L4 baseline; per-family prompt/param/cache tests; family matrix measured one variable per arm; TUNING.md entries including failures.

### Phase 7 — Harness Quality and Coding Effectiveness

**Goal:** Verification, context economy, edit discipline, subagents, and planning, all evidence-backed.
**Requirements covered:** QUAL-02..09.
**Rationale:** The public evidence is strongest for a deterministic verification gate, observation masking before summarization, and content-anchored edits. These are also the cheapest quality wins. The eval foundation from Phase 6 makes them measurable.
**Delivers:** verify-before-done gate + green checkpoint + evidence line; masking shaper; central result caps + read-before-write completion + Bash invalidation; edit tiers/hints/CRLF; subagent roles and caps; plan policy; clean-context reviewer; re-run E3 on hard tasks.
**Pitfalls to embed:** prompt-only verification (use a gate), line-number edits (99.1% silent corruption), summary-before-mask (mask first), parallel writers without disjoint scopes (do not build), same-context self-review (fresh context), flaky eval.
**Depends on:** Phase 6 (measurement) and the existing harness.
**Exit evidence:** false-done/self-undo reduction; cost per solved task with masking; first-try edit success; main-context token share with subagents; per-path tests (pty, headless, resume, compaction, subagent).

### Phase 8 — Final Gates, Evidence, Release Dry Run

**Goal:** Prove the milestone with artifacts; leave publishing to the author.
**Requirements covered:** GATE-01..08.
**Rationale:** Every invariant must hold together on the final tree, not only per phase.
**Delivers:** format/clippy/workspace gate; per-provider egress audit; key-leak scan; branding/install/release dry run; live smoke per backend; docs/config checks; decision log and handoff updates.
**Pitfalls to embed:** F2 (ambient keys), F3 (expected counts), F4 (egress widening), F5 (live smoke cost/leak), E4 (release coupling), the "looks done but isn't" checklist.
**Depends on:** all prior phases.
**Exit evidence:** all gates green with recorded commands/results; evidence committed and normalized; release dry run green; no `v0.2.0` tag unless the author publishes.

### Requirement-to-phase matrix

| Category | Requirement IDs | Phase |
|----------|-----------------|-------|
| BACKEND | BACKEND-01..07 | 1 |
| REASON | REASON-06 | 1 |
| RENAME | RENAME-01..10 | 2 |
| REG | REG-01..07 | 3 |
| BIND | BIND-01..08 | 3 |
| BACKEND | BACKEND-08 | 3 |
| REASON | REASON-01..05, REASON-07 | 4 |
| BACKEND | BACKEND-09 | 4 |
| ADAPT | ADAPT-01, ADAPT-07 | 4 |
| ROUTE | ROUTE-01..08 | 5 |
| QUAL | QUAL-01 | 6 |
| ADAPT | ADAPT-02..06, ADAPT-08 | 6 |
| QUAL | QUAL-02..09 | 7 |
| GATE | GATE-01..08 | 8 |

Every requirement appears exactly once. No phase requires a later phase.

### Phase Ordering Rationale

- **Restoration before rename** because the backends are a revert against a known commit; renaming first would re-introduce old names into restored files.
- **Rename before feature code** because the registry, binding, routing, and super-harness are net-new; writing them under final names avoids a second 300+ file sweep and a rebase of a mechanical diff onto feature work. PITFALLS' rename-late concern is state compatibility, answered by dual-read shims, not by ordering.
- **Registry + binding as one phase** because a registry without binding is the exact confused-deputy leak the milestone exists to close.
- **Reasoning layer before routing** because a cross-provider route changes credential, host, backend, cache, and replay rules together; routing into an incompatible reasoning contract corrupts tool loops.
- **Super-harness after the capability schema and after measurement** because family-specific prompt/cache/tool defaults are guesses until the hard suite can discriminate.
- **Harness quality after the model matrix** because verification/masking/edit/subagent effects must be measured per family, not assumed from DeepSeek-only results.
- **Gates last** because each phase's gate must also appear in the final evidence set; a phase that passes alone but fails the combined gate is not done.

### Research Flags

Phases likely needing deeper research during planning:
- **Phase 1:** Current Messages/Responses wire details, `anthropic-version` date, streaming event coverage, and the pinned `async-openai` 0.33.1 gaps (`phase` field, `cache_write_tokens`, newer event variants). The restored code is the baseline; live docs must confirm it.
- **Phase 3:** Key-to-host policy edges (connect-time IP pinning vs re-check, redirect handling, whether MCP/web_fetch credentials share the binding type) and the exact registry nesting/schema decisions.
- **Phase 4:** Per-provider reasoning replay rules and the neutral-type migration; behavior differs by model generation and must be pinned at implementation time.
- **Phase 6:** Current per-family model matrix, prompt/cache/tool defaults, and eval task design/difficulty calibration.

Phases with standard patterns (skip research-phase):
- **Phase 2:** Mechanical brand/literal sweep with a generated inventory; the pattern is established.
- **Phase 5:** The routing policy, classifier, status-line payload, and ledger already exist; the work is wiring and semantics, not research.
- **Phase 7:** The mechanisms and evidence are documented in HARNESS-QUALITY/HARNESS-CLAUDE-CODE/HARNESS-OPENCODE; the work is fixtures and implementation.
- **Phase 8:** Standard release/gate execution.

---

## Top 10 Decisions to Lock

| # | Decision | Recommendation | Why | Binds |
|---|----------|----------------|-----|-------|
| 1 | Provider registry: new leaf crate vs module | New crate `xai-grok-providers` (fallback: `providers` module in `xai-grok-config-types`) | Security-critical schema/host rules must be unit-testable without the 4,500-line shell config; login/sampler need `ProviderId`/`HostBinding` without a shell cycle | Phase 3 |
| 2 | Rename timing | Restore → rename → new feature code (the order above) | Restored files swept once; new code born with final names; PITFALLS' state concern handled by shims | Phase 2 |
| 3 | Cross-provider resume/switch policy | Same provider+model+credential → byte-exact; different provider → drop reasoning with a visible note; refuse only when the provider requires preservation | Never fabricate signatures; keep text portable; a silent drop or a hard failure both lose trust | Phase 4 |
| 4 | Routing default and cross-family policy | `off` by default; one decision per prompt; same-family only unless explicitly opted in; no cross-provider fallback | A router nobody asked for is a trust failure; per-round routing destroys prefix caches; cross-family changes prompt/tool/cache behavior | Phase 5 |
| 5 | Cost unknown-state | Unknown/unpriced model → no estimate ("unpriced"); provider-reported cost wins; D14 amended | The DeepSeek Pro fallback prices Claude/GPT at 10–20× wrong; a wrong exact number is worse than "unknown" | Phase 5 |
| 6 | ACP legacy parse | Outbound `open-build/*`; inbound accepts `deepseek-build/*` for one release; persisted session method strings dual-read | Cheap insurance for older pager/editor clients and existing sessions; removal date recorded | Phase 2 |
| 7 | Config-home migration | Read `~/.deepseek-build` in place when `~/.open-build` is absent; no auto-move/merge; optional `migrate` command deferred | Preserves keys/sessions/logs without destructive moves; a silent copy creates two sources of truth | Phase 2 |
| 8 | Provider-key entry | Env/`env_key`/auth-provider/saved-file only in v0.2.0; interactive `/provider add` is P2/v0.2.x | The store already supports multiple keys; a provider-aware key modal is UX scope, not a security requirement | Phase 3 |
| 9 | Repo URL rename | Keep `coruairc/deepseek-build` for this milestone; hold the URL in one constant so a later rename is one line | Changing the GitHub/GHCR/Homebrew identity mid-milestone breaks existing installs; the product name can change independently | Phase 2 / Phase 8 |
| 10 | D14 amendment and pricing key | Key by catalog id (globally unique), allow `[model.<id>.pricing]`, price ledger buckets, keep `estimate: true`, add a cost-basis label when cheap | Two providers can expose the same model name; session-model pricing is wrong after a route switch | Phase 5 |

**Also confirm at phase planning:** restore the deleted backends as-is first and neutralize reasoning in Phase 4 (not before); no native Gemini backend in v0.2.0 even though the capability schema may carry Google fields for future use.

---

## Conflicts and Weak Claims

| # | Conflict / weak claim | Sources | Issue | Handling |
|---|-----------------------|---------|-------|----------|
| 1 | Rename timing | STACK/ARCHITECTURE early vs PITFALLS late | Directly contradictory orders | Resolved above: restore → rename → features; state compatibility is a shim requirement, not an ordering argument |
| 2 | Routing ownership | STACK extends `sampler/model_routing.rs`; ARCH moves routing to the shell and deletes the sampler opinion | Two owners would re-derive the decision | Follow ARCHITECTURE: session owns policy/pin/decision; sampler only executes; flag for Phase 5 planning |
| 3 | Restore-as-is vs neutral reasoning first | STACK says restore the deleted code nearly unchanged; MODEL-ADAPTATION says replace `ReasoningItem` before Anthropic | Restoring first preserves `rs::ReasoningItem`; neutralizing first delays the wire proof | Staged: restore in Phase 1, neutralize in Phase 4; the restored code is the behavioral baseline |
| 4 | Registry placement | STACK says "no new crate"; ARCHITECTURE recommends `xai-grok-providers` | Not a schema conflict, a code-placement conflict | New leaf crate; the TOML schema stays `[model_providers]` + `[model]` |
| 5 | Internal `GROK_*` rename scope | FEATURES anti-feature A10 says do not rename in this milestone; PROJECT.md explicitly requires it | FEATURES' concern is churn, PROJECT.md is the requirement source | PROJECT.md wins; keep crate names (D2); isolate the codemod in Phase 2 with categorized commits |
| 6 | Rename inventory counts disagree | STACK: ~3,177 `deepseek-build` occurrences, 1,093 quoted ACP strings, 1,669 `DEEPSEEK_BUILD_`, 149 names; ARCH: 1,074 ACP strings, 86 headers, 1,609 env, 51 `.deepseek-build`; PITFALLS: 583 Rust files vs FEATURES 787 files; HARNESS-CURRENT: 621 production ACP occurrences across 116 files; GROK: 435/1,529/284 vs raw ~1,478 | Counts were taken at different scope definitions and times | Generate the inventory with a script at execution time; never trust a snapshot count; refresh `test-gate.expected` on a green run |
| 7 | `StatusLineItem::Route` `varies_mid_turn` | STACK says `false` (route decided before the turn); ARCH says `true` | Affects rendering/caching semantics | Decide at Phase 5 planning; recommendation: `true` because the route can change each turn, but it is stable within a turn |
| 8 | Anthropic API version date | STACK: docs use `2026-10-21`, `2023-06-01` is the baseline; ARCH/PITFALLS: default `2023-06-01`, override via header | A stale or floating date causes 400s or silent drift | Make `anthropic_version` a provider/model field with one tested default; record the choice; never let it float |
| 9 | Reverse-engineered Claude Code internals | HARNESS-CLAUDE-CODE Class C: microcompaction constants, 13K buffer, shaper names, tool fields, 93% approval | Not first-party; may be stale | Treat as hypotheses; build mechanisms, not constants; measure on our suite |
| 10 | OpenAI Responses event union and pinned crate | STACK: current docs add `response.compaction.*`, shell-call events absent from 0.33.1; `phase` field and `cache_write_tokens` may be missing | Forward-compatibility risk; a new event can kill a turn | Tolerant decoder mandatory; preserve unknown items as raw JSON; verify `phase`/`cache_write_tokens` at implementation; do not casually upgrade `async-openai` |
| 11 | Model names, limits, and prices | All provider docs name newer generations (Claude 5.5, GPT-6, Gemini 4, DeepSeek V4.1) than the tree's catalog | Version-sensitive; a compile-time constant becomes wrong | Put every id/limit/price in the registry as data; validate at implementation; no model-catalog fetch |
| 12 | DeepSeek 128-token cache granularity | MODEL-ADAPTATION: 128 is not first-party (64 in the 2024 announcement; 128 in Azure/community) | Prompt currently states 128 | Remove the numeric claim; say "provider-managed prefix cache; do not rely on granularity or TTL" |
| 13 | Community failure reports | llm-stream-check (16/21 parsers), strand issues, LiteLLM/Kiln reports, FailureAtlas | Corroborated but not reproducible here | Use as test-case generators (parallel calls, truncated calls, reasoning replay), not as proof of prevalence |
| 14 | Vendoring `opencode-ai` | HARNESS-OPENCODE recommends evaluating the MIT Rust SDK; STACK says restore the in-tree code and add no dependency | A new dependency decision with license/egress implications | Restore first; evaluate vendoring only if the restore stalls; any vendoring needs approval, attribution, and an egress/logging review |
| 15 | Gemini in scope | MODEL-ADAPTATION describes Gemini capability/backend guidance; FEATURES A11 and PROJECT.md target only Chat Completions + Messages + Responses | Building Gemini would add a backend-sized project | No native Gemini backend in v0.2.0; the capability schema may reserve Google fields; a Gemini model reached through an OpenAI-compatible gateway is just Chat Completions |
| 16 | E3 "rejected" results | HARNESS-QUALITY: E3a/E3b/E3d ran on tasks both arms passed; results are cost-only | Citing them as evidence against a feature is misleading | Treat as cost results; re-run on L2/L3 after QUAL-01; do not generalize to Anthropic/OpenAI models |
| 17 | Provider config examples/model ids drift | STACK examples use `claude-sonnet-4-6`, `gpt-6.3-astra`, `deepseek-flash`; FEATURES/market docs use different current names | Examples can age into 404s | Examples are tests; use placeholder ids where the user must choose; validate at config load |

---

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH (repository); MEDIUM (live APIs) | Integration points and dependency decisions are source-verified; live provider fields/dates are web-sourced and cross-checked against the deleted implementation |
| Features | HIGH (documented market behavior); MEDIUM (version-sensitive details) | Seven-product behavior matrices sourced; Crush/opencode/Codex/Cline details drift |
| Architecture | HIGH (file/line placement); MEDIUM (policy/UX decisions) | Every placement claim grounded in a read; routing ownership, host policy edges, and schema nesting are decisions |
| Pitfalls | HIGH (codebase); MEDIUM (API shape); LOW–MEDIUM (community prevalence) | The leak paths and gate weaknesses are read from the tree; adapter-bug frequency is not reproduced |
| Claude Code harness | HIGH (documented mechanics); LOW–MEDIUM (reverse-engineered internals) | Official docs cover loop, caching, compaction, permissions, hooks, subagents; exact constants/shaper names are Class C |
| opencode harness | HIGH (source at a commit); MEDIUM (intent); LOW (evaluation quality) | Read directly at `3a3ccc2a`; no agent-level eval found in that tree |
| Model adaptation | HIGH (quoted provider docs); MEDIUM (Azure/community) | Provider docs fetched 2026-12-11; model lineups and limits are version-sensitive |
| Harness quality | HIGH (verification, masking); MEDIUM (planning, edits, multi-agent); LOW (single-paper 2026 results) | Multiple independent sources for the top mechanisms; effect sizes are benchmark- and model-dependent |
| Current harness inventory | HIGH | Direct source reading; no test or live run was performed for that document |

**Overall confidence:** HIGH for the build order, phase structure, and requirement mapping; MEDIUM for exact provider API fields/versions, rename counts, and harness effect sizes.

---

## Gaps to Address

- **Live provider wire details and versions:** re-verify `anthropic-version`, the Anthropic thinking-mode matrix (adaptive vs manual per model), the OpenAI Responses event union and pinned-crate gaps, and the actual model ids/limits/prices at Phase 1/4/6 planning.
- **Rename inventory:** generate the literal/name list with a script at execution; the research counts use different scopes and dates.
- **DNS-rebinding defense:** decide and implement the connect-time IP pin/re-check in the shared `xai_grok_extra_ca` client path; verify with a resolver that changes answers between lookups.
- **Cross-provider cache economics:** `docs/TUNING.md` measured DeepSeek only; Anthropic/OpenAI cache TTLs, minimums, write premiums, and switch costs are not measured for this harness.
- **Eval fixture quality:** L2/L3/L4 tasks must fail pristine and pass with a reference fix; audit for solution leakage; the current 21-task suite is at ceiling.
- **Route status-item semantics:** `varies_mid_turn` and the default item list membership need a Phase 5 decision; `Model` vs `Route` row behavior must stay coherent.
- **Super-harness per-family defaults:** edit format, thinking policy, tool-description verbosity, and compaction thresholds must be measured per family; DeepSeek-only results do not generalize.
- **Provider registry schema nesting:** `[[model_providers.<id>.models]]` vs a map, `api_base_url` semantics, and the `/v1` base-URL convention need to be locked in Phase 3 and documented.
- **MCP/web_fetch credential sharing:** whether those credentials use the same `CredentialBinding` type is a Phase 3 policy decision; MCP output limits were not captured in the harness research.
- **Windows sandbox:** the Windows tier refuses every sandbox profile but `off`; any sandbox work must account for that recorded limitation.

---

## Sources

### Primary repository sources (HIGH)
- `.planning/PROJECT.md` — milestone scope, validated features, constraints, key decisions.
- `AGENTS.md`, `DECISIONS.md`, `.planning/codebase/ARCHITECTURE.md` — crate map, ownership rules, invariants.
- `open-build` tree at `9ebea7a1` / frozen ancestor `75246e38` — all file/line integration claims.
- `git show 1eeb322d^:<path>` — deleted Messages/Responses implementations, line counts, thinking-signature mapping, cache breakpoints, usage mapping.
- `Cargo.lock`, patched `async-openai` checkout — locked versions and type surfaces.
- `crates/codegen/xai-grok-sampling-types/src/{types,conversation}.rs` — `ApiBackend`, neutral IR, `TokenUsage` invariants, `StopReason`.
- `crates/codegen/xai-grok-sampler/src/{client,config,model_routing,shared_http}.rs`, `stream/*` — request assembly, routing policy, redirect policy, stream parsing.
- `crates/codegen/xai-grok-shell/src/agent/{config,model_providers}.rs` and `session/acp_session_impl/*` — credential resolution, provider merge, turn loop, status payload, persistence.
- `crates/codegen/xai-grok-login/src/{credentials_store,auth_method,backend/grok}.rs` — key store, env precedence, session gate.
- `crates/codegen/xai-grok-status-line/src/{pricing,context,config}.rs` — cost table, payload, item enum.
- `crates/codegen/xai-grok-brand/src/lib.rs`, `xai-dirs/src/lib.rs`, `xai-grok-env/src/lib.rs` — rename surface and resolution.
- `scripts/{check-egress.sh,egress-check.sh,key-leak-check.sh,test-gate.sh,test-gate.expected}`, `.github/workflows/release.yml`, `install.sh`, `install.ps1` — gates and release coupling.
- `.planning/research/*.md` — the nine research inputs synthesized here.

### Official provider documentation (MEDIUM; fetched 2026-12-11)
- Anthropic Messages, streaming, thinking/extended thinking, effort, prompt caching, tool use, handle tool calls, parallel tool use, stop reasons, context windows, models, error envelope.
- OpenAI Responses streaming events and create-reference, reasoning models, prompt caching, function calling, Chat Completions reference, GPT-5/5.2 guides, models.
- Google Gemini `generateContent` reference, function calling (Interactions and Vertex), context caching, thinking, models.
- DeepSeek thinking mode, create chat completion, context caching, tool calls, models/pricing.

### Market and harness sources (HIGH for docs; MEDIUM for version-sensitive details)
- Claude Code docs: model config, authentication, LLM gateway, cost tracking, memory, skills, slash commands, output styles, hooks, subagents, permissions, permission modes, sandboxing, MCP, tools reference, prompt caching, context window, checkpointing, costs, how-it-works, best practices, security, settings.
- OpenAI Codex CLI config/auth/exec references and provider discussion; aider config/options/edit-format/SWE-bench posts; opencode providers/agents/CLI/auth mechanics; Cline CLI/provider/SecretStorage docs; Crush README/config/model-picker release notes; Gemini CLI configuration/routing/stats docs.
- `github.com/sst/opencode` (now `anomalyco/opencode`) at commit `3a3ccc2a` — harness source analysis.
- Registry checks: npm `open-build`/`openbuild` 404; crates.io `open-build`/`openbuild` 404; Open Build Service and OpenBuild collisions.
- Security prior art: OpenClaw GHSA-vhpg-cq3w-v8p9, flyto-core CVE-2026-67425, hermes-agent key-to-host allowlist, DigitalOcean scoped secrets, NemoClaw custom-endpoint security.

### Harness-quality literature (confidence as noted in HARNESS-QUALITY)
- SWE-agent, Agentless, SWE-Bench Pro, Terminal-Bench, SWE-rebench, SWE-Bench Illusion, SWE-Bench+ audit.
- Organization of Inference (planning), Aider unified diffs, The Harness Problem, Look Before You Leap (edit formats).
- The Complexity Trap (observation masking), Context Rot, same-simulation evidence, Is Grep All You Need.
- AgentLens (lucky passes), TRAJEVAL/Coherence Collapse, Termination Lag, Done But Still Working (stopping).
- Anthropic effective context engineering, multi-agent research system, building effective agents, harness design for long-running apps; Cognition "Don't Build Multi-Agents".
- ParallACT, Claim Plane, NP-Bench, STALE (parallel-write evidence); OpenAI harness engineering; Claude Code reverse-engineering analyses (Class C).

---

*Research synthesized: 2026-12-11*
*Ready for roadmap: yes — 8 phases, 9 requirement categories, 74 atomic requirements, every requirement mapped to exactly one phase.*