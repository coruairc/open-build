# Pitfalls Research

**Domain:** multi-provider terminal coding agent — native Anthropic Messages and OpenAI Responses backends, a user-defined provider registry, key-to-host credential binding, automatic model routing, and a product rename in an existing security-sensitive Rust codebase
**Researched:** 2026-12-11
**Confidence:** HIGH for codebase-specific findings (read from the tree); MEDIUM for official API-shape claims (primary provider docs fetched 2026-12-11; seam tier `websearch --verified`); LOW–MEDIUM for the frequency/severity of community-reported adapter bugs (several independent implementations agree, but none is reproducible here)
**Supersedes:** the v0.1.0 "freeze" pitfall file at this path; that content remains in git history and is not relevant to v0.2.0

## How to read this file

Each pitfall names the phase that should prevent it. The recommended phase set for v0.2.0 is:

| Phase | Name | Why this order |
|-------|------|----------------|
| **P1** | Provider Registry & Credential Binding | A registry that accepts user base URLs without binding credentials is a key-exfiltration feature. Binding must ship in the same phase as the registry, not after it. |
| **P2** | Native Backends: Messages + Responses | Protocol work needs the registry's provider/model identity, and routing (P3) needs more than one backend to route across. |
| **P3** | Automatic Routing & Per-Model Cost | Routing generalizes across providers, so it is designed once the provider/backend matrix exists. |
| **P4** | Product Rename: `open-build` | Rename last so it does not churn code that is still being reshaped; keep compatibility shims for persisted data. |
| **P5** | Verification & Freeze | Cross-backend contract suite, per-provider egress audits, key-leak scans, count-asserted gate. |

The existing invariants this milestone must not weaken: DECISIONS D6/D10/D13 (delete exfiltration code; only the configured provider and user MCP servers egress; keys never reach logs, sessions, panic text, artifacts, or commits). `scripts/check-egress.sh --strict` and `scripts/key-leak-check.sh` are the enforcement points.

---

## Critical Pitfalls

### A. API-shape differences that silently break multi-turn tool loops

#### Pitfall A1: Reasoning replay is provider-specific, and the DeepSeek sanitizer will corrupt other backends

**What goes wrong:** The conversation history is replayed through whichever backend is active. Each backend has a different, mandatory reasoning-replay contract:

- **Chat Completions / DeepSeek:** `reasoning_content` on prior assistant tool-call turns is required. The code backfills a placeholder via `ensure_reasoning_content_for_tool_calls` (`crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs:217-250`).
- **Anthropic Messages:** `thinking` blocks (with their `signature`) must be passed back **unmodified** on subsequent turns. A fabricated or truncated block returns a 400 ("thinking block cannot be modified" / "invalid signature"). The signature is bound to the model and conversation.
- **OpenAI Responses:** reasoning items are opaque and must be replayed with `encrypted_content` (request `include: ["reasoning.encrypted_content"]` when `store: false`). Replaying a reasoning item by `id` in stateless mode returns `404 Item with id 'rs_…' not found`. Encrypted reasoning is provider-specific and cannot be translated to another dialect.

A single generic "normalize reasoning for replay" pass — or reuse of the Chat Completions item-by-item converter, which explicitly drops `Reasoning` siblings (`conversation/chat_completions.rs:66-70`) — silently deletes or fabricates the exact bytes the provider requires. The tool loop then dies on turn 2, not turn 1, which makes it look like a session bug.

**Why it happens:** The internal `ConversationItem` enum already models a hybrid: `AssistantItem.tool_calls` is Chat-Completions-shaped, `ToolResultItem` is generic, but `ConversationItem::Reasoning` wraps the Responses API `rs::ReasoningItem` directly (`crates/codegen/xai-grok-sampling-types/src/conversation.rs:69-85`). It is easy to treat all history as one shape and let one sanitizer run over everything.

**How to avoid:**
- Make replay **producer-aware**: store the backend (and model id) that produced each `Reasoning` item; the `AssistantItem.model_id` field already exists for assistant turns.
- Write one converter per backend that operates on the **whole sequence**, never the single-item helper, and never invents reasoning for Messages or Responses.
- On a model/provider switch mid-session, define an explicit policy: replay exact (same provider+model), drop with a recorded note (different provider), or refuse the switch (if the provider requires preserved reasoning). Never fabricate a signature or encrypted blob.
- Golden-trajectory tests: the same internal transcript through all three backends must produce internally equivalent `ConversationResponse` values, and a second-turn replay must byte-match what the provider requires.

**Warning signs:** HTTP 400 "invalid signature"/"cannot be modified" on turn 2 of a tool loop; `404 Item with id 'rs_…' not found`; placeholder text ("reasoning omitted") appearing in a thinking block; DeepSeek 400s only after a provider switch; encrypted reasoning length changing between capture and replay.

**Phase to address:** P2 (with the provider tag added in P1).

---

#### Pitfall A2: Tool-call identity is three different schemes, and parallel calls merge or collide

**What goes wrong:** The three protocols identify a tool call differently and stream it differently:

| Protocol | Call identity | Result identity | Streaming assembly |
|---|---|---|---|
| Chat Completions | `tool_calls[i].id` | `tool` message `tool_call_id` | `tool_calls[].index` is the tool slot; `id`/`name` arrive on the first delta, arguments fragment across deltas |
| Anthropic Messages | `tool_use` block `id` | `tool_result.tool_use_id` | `content_block_start` carries id+name; `input_json_delta.partial_json` fragments by **content-block index**; parse at `content_block_stop` |
| OpenAI Responses | `function_call` item has **both** `id` (item) and `call_id` (call) | `function_call_output.call_id` | `response.output_item.added` carries the item; `response.function_call_arguments.delta` carries `item_id` + `output_index`; final arguments in `response.output_item.done` |

The classic bugs: using Responses `output_index` as a tool index (it counts reasoning and message items too, so parallel calls can be attributed to the wrong slot or merged); gluing two calls' arguments into `{"a":1}{"b":2}`; replaying a Responses `function_call` by item `id` instead of `call_id`; and emitting only one result when the model made N parallel calls. A replay corpus of 21 OpenAI-compatible parsers found 16 lost data on a parallel-tool-call response, including merged calls and wrong tool-call ids.

**How to avoid:**
- One accumulator per backend keyed by the correct identity (Chat `index`; Messages block `index`; Responses `item_id`, with `output_index` only for ordering).
- Treat the **done/stop event as authoritative** for arguments (`content_block_stop`, `response.output_item.done`, `response.function_call_arguments.done`), not the deltas.
- Validate at assembly: every started call has a non-empty id, a name, and parseable JSON; otherwise fail the turn rather than execute a partial call.
- Assert the count: for N tool calls, the conversation must contain N matching results before the next request.

**Warning signs:** One tool executes when the model asked for two; arguments are not valid JSON; tool-result ids that do not match any call; a 400 naming an unanswered `tool_use_id`; `function_call_output` 400s after a stateless Responses request.

**Phase to address:** P2.

---

#### Pitfall A3: Stop-reason and truncation mapping lets a cut-off tool call execute, or a refusal look like success

**What goes wrong:** The three APIs report termination differently:

- Chat Completions: `finish_reason` ∈ `stop`, `length`, `tool_calls`, `content_filter`.
- Anthropic Messages: `stop_reason` ∈ `end_turn`, `max_tokens`, `stop_sequence`, `tool_use`, `pause_turn`, `refusal` (and, on some models, `model_context_window_exceeded`). `refusal` is an **HTTP 200** with `stop_details.category`; `pause_turn` means a server-side tool continuation, not completion.
- OpenAI Responses: `response.status` / `incomplete_details.reason` (`max_output_tokens`, `content_filter`, `max_messages`, `steered`) or `response.failed`. A `function_call` item can be emitted **and then** the response marked incomplete by `max_output_tokens` — the arguments are truncated.

The internal `StopReason` is only `Stop | Length | ToolCalls | ContentFilter` (`conversation.rs:748-766`). Mapping Anthropic `refusal` to `Stop`, or letting `tool_calls`/`tool_use` outrank a truncation, causes the client to execute a tool with partial JSON or to report a refused turn as a normal success. This has already bitten an SDK adapter publicly (`strands-agents/harness-sdk` issues #5740/#5749).

**How to avoid:**
- Extend the internal stop model with `Refusal` and `Paused` (or an explicit non-success status) before adding the backends; map unknown provider values to a non-success variant, never to `Stop`.
- Precedence rule: truncation/filter/incomplete **beats** tool intent. If the response is incomplete and carries a `function_call`/`tool_use`, discard the call (or repair it) — never execute it.
- For `pause_turn`, either continue per the provider's documented contract or surface a clear "provider paused; continue" state. Do not silently stop.
- Table-driven tests covering every provider stop value, including the incomplete-with-tool-call combination.

**Warning signs:** A tool runs with `{"path": "/`-style broken JSON; `stop_reason: refusal` shown as a normal answer; `num_turns` ends after a `pause_turn`; a "success" result with no assistant text.

**Phase to address:** P2.

---

#### Pitfall A4: The stream parser assumes Chat Completions framing; Anthropic and Responses break it

**What goes wrong:** The existing parser is written for one dialect:

- Chat Completions: SSE frames are `data:` only, with `data: [DONE]` as the terminator.
- Anthropic: **named events** (`event: message_start`, `content_block_start`, `content_block_delta`, `content_block_stop`, `message_delta`, `message_stop`), **no `[DONE]`**, plus `ping` events and occasional in-band `event: error` frames **after HTTP 200** (for example `overloaded_error`).
- OpenAI Responses: typed `data:` events with `type` and `sequence_number`, ending in `response.completed` / `response.incomplete` / `response.failed`, not `[DONE]`; usage appears only on `response.completed`.

Reusing `stream/chat_completions.rs` (920 lines, `data:`/`[DONE]`-shaped) will drop Anthropic thinking signatures (they arrive in `signature_delta` just before `content_block_stop`), treat a mid-stream `overloaded_error` as a successful empty stream, and may hang waiting for `[DONE]` that never comes. Anthropic's events also expose usage at `message_start` (input tokens) and cumulatively at `message_delta`; a parser that only reads a final Chat-Completions usage chunk records zero input tokens.

**Why it happens:** SSE looks like one protocol, so the temptation is to parameterize one parser instead of writing one per dialect. The failure is at the state-machine level: different event names, different termination, different usage placement, different error placement.

**How to avoid:**
- Three parsers behind one `SamplingEvent` interface (the enum already anticipates Messages-only events: `ResponseStarted` and `ReasoningCompleted` in `crates/codegen/xai-grok-sampler/src/events.rs:68-86`).
- Parse on blank-line event boundaries, join multi-line `data:`, ignore `:` comments, handle CRLF and arbitrary chunk splits; dispatch on `event:` for Anthropic with `data.type` fallback; never send `[DONE]` to an Anthropic client path.
- Classify an in-band `event: error` frame as the corresponding retryable status **before** any content is surfaced; do not retry after content has been delivered (the existing retry layer already models this).
- Reset the idle timeout per chunk, including `ping`; a `ping` is liveness, not content.

**Warning signs:** A turn prints all the text and then hangs; usage is zero; an `overloaded_error` appears as a successful empty response; thinking blocks have no signature; a stream error surfaces as `EventStreamError` with no retry.

**Phase to address:** P2.

---

#### Pitfall A5: Token accounting is not portable — Anthropic's `input_tokens` is not the prompt total

**What goes wrong:** The code's canonical invariant is already documented (`conversation.rs:769-786`): `prompt_tokens` is the **full** prompt (uncached + cache reads + cache writes), and `cached_prompt_tokens` is only the hit subset. The adapters must preserve it:

- **Chat Completions / DeepSeek:** `prompt_tokens` already includes cached tokens; `prompt_tokens_details.cached_tokens` (DeepSeek: `prompt_cache_hit_tokens`) is the hit subset; `prompt_cache_miss_tokens` is the remainder.
- **Anthropic Messages:** `input_tokens` is **only the tokens after the last cache breakpoint**. The full prompt is `input_tokens + cache_creation_input_tokens + cache_read_input_tokens`. Copying `input_tokens` into `prompt_tokens` undercounts by the entire cached prefix — a 200k-token conversation can look like 50 tokens.
- **OpenAI Responses:** usage is on `response.completed`; `usage.input_tokens` includes cached tokens and `usage.input_tokens_details.cached_tokens` is the subset (verify with a fixture; do not assume).

The second-order failure is cost and compaction. `TokenUsage::cache_miss_prompt_tokens()` subtracts only `cached_prompt_tokens`; `StatusLineSessionUsage` has a separate `cache_creation_input_tokens` bucket; `PricingTable::cost_usd` charges cache creation at the **miss** rate, with no cache-write premium. Anthropic bills cache writes at roughly 1.25× and cache reads at a discount, so the three-rate (`cache_hit`, `cache_miss`, `output`) model understates a cache-heavy Claude session.

**How to avoid:**
- One canonical mapping table in code, with invariant tests per backend: `prompt_tokens == input + cache_read + cache_creation` for Anthropic; `prompt_tokens == prompt_tokens` and `cached <= prompt` for OpenAI-compatible.
- Assert the bucket relationships in wiremock tests using fixtures captured from the official docs.
- Add a `cache_write` rate to `ModelPricing` (or document that `cache_miss` must be set to the write rate for such providers) before claiming per-model cost.
- Never derive `total_tokens` from `prompt_tokens + completion_tokens` when the provider reports its own `total_tokens`.

**Warning signs:** Cache hit rate flips to 0% after switching to Messages; a 200k-context session triggers no compaction; estimated cost is 100–1000× low; `total_prompt_tokens()` small despite a huge conversation; TUI and headless disagree.

**Phase to address:** P2 for the mapping; P3 for the cost-rate extension.

---

#### Pitfall A6: Request-shape conformance — the first request fails, or the tenth does

**What goes wrong:** The three request bodies differ in ways that are not tool-call plumbing:

- **Anthropic:** `max_tokens` is **required**; `system` is a top-level field, not a message; `tool_result` blocks must be in the user message **immediately following** the assistant `tool_use` blocks, with results first and all calls answered (`is_error` marks failures); `tool_choice: any|tool` is rejected on newer models (only `auto`/`none`); newer models reject `thinking: {type:"enabled", budget_tokens}` (400) and require adaptive thinking; temperature/top_p ranges differ.
- **OpenAI Responses:** the endpoint is `/v1/responses`; input is a discriminated union of `message`, `function_call`, `function_call_output`, `reasoning`; `max_output_tokens` includes reasoning tokens; `parallel_tool_calls` defaults true; `function_call_output.output` is a string or content array.
- **Chat Completions:** `max_completion_tokens` vs `max_tokens`; `response_format`; per-model temperature support.

A converter that emits an OpenAI-shaped system message to Anthropic gets a 400 on turn 1. A converter that batches tool results into a later user message gets "tool_use ids were found without tool_result blocks immediately after" — often only when the runtime injects a system reminder or an interjection between the tool calls and the results.

**How to avoid:**
- Per-backend request builders, each with a conformance test built from the official docs.
- Capability flags on the model entry (`supports_strict_tools`, `supports_forced_tool_choice`, `thinking_mode`, `max_output_field`) rather than provider-name checks.
- Strip-and-warn only for soft parameters (temperature); hard requirements (`max_tokens`, tool-result pairing) must fail before the request is sent with an actionable error.
- Test the interleaving cases: tool calls + permission denial, tool calls + user interjection, tool calls + compaction metadata.

**Warning signs:** `max_tokens: missing`; `tool_use ids were found without tool_result blocks`; `tool_choice: type "tool" and "any" are not supported for this model`; `thinking.type enabled` 400 on a 4.7+ model.

**Phase to address:** P2.

---

### B. Key-to-host binding failure modes

#### Pitfall B1: The global env/saved key fallback reaches any base URL (a real code path, not a hypothetical)

**What goes wrong:** `resolve_credentials` (`crates/codegen/xai-grok-shell/src/agent/config.rs:3930-3990`) resolves in this order: model `api_key`/`env_key` → auth-provider token → session token → **global `read_xai_api_key_env()`**, with `url = model.api_base_url.unwrap_or(model.base_url)`. The saved `credentials.json` key is injected into the same runtime key slot (`xai-grok-login/src/auth_method.rs`), so it has the same reach.

Now add a user-defined provider model with `base_url = "https://api.anthropic.com"`, no `env_key`, and no `api_key`. `first_own_credential` returns `None`; the auth provider is absent; the session key is absent; the final branch returns **the user's DeepSeek key**, sent to `https://api.anthropic.com`. There is no host check on the API-key branch. The session branch is nominally guarded, but `GrokAuthBackend::may_receive_session(_url)` returns `true` for **every** URL (`crates/codegen/xai-grok-login/src/backend/grok.rs:33-35`). The `session_bearer_unsafe` check (`config.rs:2539-2552`) only substitutes a fail-closed auth provider for `model_provider` models, not for a plain `[model."x"]` override.

**Why it happens:** The pre-milestone product had exactly one credential and one provider, so "fall back to the only key" was correct. A registry makes that fallback a cross-provider leak. The legacy `api_base_url` split (session URL vs API-key URL) makes the destination depend on which credential branch fired.

**How to avoid:**
- Make the credential carry its **bound origin**: `Credential { key: SecretString, origin: Origin, provider_id }`. Resolution returns a credential only if the request origin matches the bound origin; otherwise it is a hard error naming the provider and the fix.
- No global key fallback for anything except the built-in DeepSeek provider (and only when its base URL is the configured DeepSeek origin). A user-defined provider with no resolvable key fails closed with "provider X has no credential; set OPEN_BUILD_… or its env_key".
- Remove or quarantine `may_receive_session` and the two-URL (`base_url`/`api_base_url`) split for registry providers. A provider entry has exactly one origin.
- Test with distinct canary keys per provider and a mock that records headers: the DeepSeek canary must never appear in a request to the Anthropic mock.

**Warning signs:** `has_api_key = true` in the debug line for a third-party model; a user-defined provider "works" without configuring a key; a 401 from provider B after configuring only provider A; the key-leak canary is observed at the wrong mock.

**Phase to address:** P1 (before any user-defined provider can be selected).

---

#### Pitfall B2: The sampler follows redirects; custom key headers survive cross-host hops

**What goes wrong:** The shared sampling client sets no redirect policy (`crates/codegen/xai-grok-sampler/src/shared_http.rs` via `xai_grok_extra_ca::build_reqwest_client`); only the mTLS client sets `Policy::none()` (`shared_http/mtls.rs:64,71`). Reqwest 0.12.24 defaults to 10 redirects. Its `remove_sensitive_headers` (`reqwest-0.12.24/src/redirect.rs:239-252`) strips `Authorization`, `Cookie`, `Proxy-Authorization`, and `WWW-Authenticate` on a **cross-host/port** hop — but **not** custom headers such as Anthropic's `x-api-key` or a provider's `api-key`. It also compares only host and port, so an `https://host` → `http://host` downgrade keeps `Authorization` on the wire. A gateway 301/307 therefore moves the request to a host the user never configured (an egress violation by D10) and may carry the key with it.

**How to avoid:**
- `redirect(reqwest::redirect::Policy::none())` on every credentialed provider client. A 3xx becomes a clear configuration error ("provider base URL redirected to X; update base_url"), not a silent follow.
- If a redirect must be supported, allow only same-origin (scheme+host+port) and re-run the full credential-origin check per hop.
- Keep ambient proxy behavior explicit: either disable `HTTP(S)_PROXY` for provider requests or document that proxies are outside the binding guarantee. `GROK_EXTRA_CA_BUNDLE` plus a MITM proxy sees provider headers.
- Test with a loopback server returning 301/302/307/308 to a second canary server, asserting zero requests to the second server and zero key headers.

**Warning signs:** A 301 in the debug log; the egress audit sees a host other than the configured provider; an `x-api-key` header at a redirect target; a provider that "works" only through a redirecting gateway.

**Phase to address:** P1.

---

#### Pitfall B3: SSRF and DNS rebinding via a user-supplied base URL

**What goes wrong:** A provider base URL is user input (and, if project config ever defines providers, potentially repository input). A naive implementation resolves the host, checks it once, then lets the HTTP client resolve again — the DNS-rebinding TOCTOU. Existing code documents this exact residual for hooks (`crates/codegen/xai-grok-hooks/src/runner/http.rs:121`: "resolution-time check only; DNS rebinding can still swap in a blocked IP at send time"), but the sampler has no equivalent check at all. Real CVEs show the pattern: a URL validated before fetch, then a redirect or re-resolution reaches a metadata service; a caller-supplied base URL forwarded the caller's bearer to an attacker host (CVE-2026-149996, CVE-2026-77775).

Dangerous inputs include `http://` (keys in cleartext), `https://169.254.169.254/`, IPv4-mapped IPv6 (`::ffff:169.254.169.254`), CGNAT (`100.64.0.0/10`), the RFC 2544 fake-IP range (`198.18.0.0/15`, already used by sandbox resolvers), `localhost`/loopback, `user:pass@host` userinfo, and hostnames resolving to any of these.

**Why it happens:** The threat model for a "local personal tool" says the user chooses their provider, so self-SSRF is harmless. That is true only for the user's own config. It is false if a lower-trust layer (repo config, campaign, env overlay, plugin) can add a provider, and it is false for redirects and DNS rebinding even in user config.

**How to avoid:**
- At config load: require `https`; reject userinfo and fragments; reject a non-empty path unless it follows the documented base-URL convention; reject loopback/private/link-local/CGNAT/benchmark addresses unless an explicit `allow_local_provider = true` is set for local mocks.
- At connect time: a custom resolver/connector that pins the validated IP for the request (resolve once, dial the literal IP, set the Host header/SNI), or re-check the connected peer address. Do this in the shared `xai_grok_extra_ca` client path so every provider client inherits it.
- Deny redirects (B2) so a same-origin check at parse time is the only check.
- Add a negative test corpus for every address class and a rebinding test with a resolver that returns a public IP first and a private IP on the second lookup.

**Warning signs:** `base_url` contains `@`, `#`, a non-443 port, or `http://`; a provider resolves to `127.0.0.1`/`10.x`/`169.254.x`/`198.18.x`; the same hostname resolves differently between `inspect` and the request; a redirect or a proxy is the only way the endpoint works.

**Phase to address:** P1.

---

#### Pitfall B4: Hostname comparison bugs — exact host is not a string prefix, and the current session check always says yes

**What goes wrong:** "Is this host allowed to receive this key?" is a security decision, and string comparisons get it wrong:

- `api.anthropic.com.evil.test` passes a `starts_with("api.anthropic.com")` or suffix check.
- `api.anthropic.com.` (trailing dot) may not equal `api.anthropic.com` after parsing, depending on normalization.
- `api.anthropic.com:444` has the right host and the wrong service.
- `https://api.anthropic.com@evil.test` has host `evil.test`; a check on the raw string sees the trusted name.
- `http://api.anthropic.com` has the right host and no transport security.
- Internationalized hostnames may normalize to punycode; a Unicode string comparison fails or surprises.

The codebase already contains both a good pattern and a bad one. `is_first_party_api_origin` compares `scheme`, `host_str`, and `port_or_known_default` on a parsed `reqwest::Url` (`xai-grok-shell-base/src/util/mod.rs:122-150`) — correct in shape, but hardcoded to exactly `api.deepseek.com`. `may_receive_session(_url) -> true` (`backend/grok.rs:33-35`) is a check that always passes. A registry must replace the hardcoded first-party host with a per-credential origin, and every call site must use it.

**How to avoid:**
- One `Origin` type (scheme, lowercase ASCII host, explicit port) parsed once at config load; compare `Origin == Origin`, never strings.
- Reject non-HTTPS origins for credentials; treat `:443` and no port as equal; reject userinfo; normalize a trailing dot (or reject it).
- A single chokepoint that attaches a credential (`SamplingClient::new`/`post`) and receives the bound `Origin`; no other code path may set an auth header.
- A table-driven lookalike test: subdomain, suffix, userinfo, port, scheme downgrade, trailing dot, punycode, uppercase, IPv4/IPv6 literal.

**Warning signs:** A test that only tries the exact host; a helper named `is_*_url` that does not parse the URL; a credential attached in two places; a model that works with a lookalike host in a mock.

**Phase to address:** P1.

---

#### Pitfall B5: Keys reach logs, error text, sessions, or artifacts through side channels

**What goes wrong:** The existing protections cover the main path — `SamplerConfig`'s `Debug` redacts `api_key`; `SamplingClient` logs headers with a name heuristic that redacts `authorization`, `api-key`, `apikey`, `token`, `secret` (`client.rs:759-790`); `key-leak-check.sh` runs a fake key and scans. A provider registry adds new side channels:

- **Inline keys in `extra_headers`** are supported today (`ModelEntryConfig.extra_headers`; the doc example is literally `{"x-anthropic-api-key": "sk-ant-…"}`). They are copied into `SamplerConfig`, and the header-name heuristic does not know which header is a credential.
- **Secrets in `query_params`** are appended to the request URL; `reqwest::Error` Display and tracing can include the URL, and API gateways commonly accept `?key=`.
- **Provider error bodies** are previewed (`body_preview`, 500 chars) and may echo a rejected key or a URL with the key.
- **`auth_prefix`** logs the last `BEARER_SUFFIX_LEN` characters of the credential in `sampling.jsonl` as a 401-attribution aid. That is a deliberate partial-key log; with multiple providers it also becomes a cross-provider correlation token.
- **Test diagnostics** can print ambient keys: `KNOWN-ISSUES.md` records `process_key_from_model_env_key` printing an exported `DEEPSEEK_API_KEY` in its assertion failure.
- **`--scan` mode is the only fail-closed mode** of `key-leak-check.sh`; default mode still fails open on a grep error (recorded, deferred).

**How to avoid:**
- A `Secret` type that cannot be `Display`/`Debug`/`Serialize`; credentials only as `Secret`, resolved at send time, never deserialized into a config value that is logged.
- Forbid literal secrets in `extra_headers` and `query_params` for registry providers (allow only header-name → env-var references, like `env_http_headers`); reject at config load with a clear message.
- Derive header sensitivity from the credential slot, not the name. Any header declared as a provider's auth header is redacted unconditionally.
- Scrub provider error bodies for the exact key value (and its suffix) before logging; cap and redact URLs in `reqwest::Error` formatting.
- Extend `key-leak-check.sh` to per-provider canaries and all key shapes (`sk-`, `sk-ant-`, `sk-proj-`, Azure/GCP `key=`), make the default mode fail closed, and run `--scan` over `docs/evidence/` and new docs.
- Never log the full key or an authorization URL; the MCP OAuth URL precedent (`KNOWN-ISSUES.md`) shows query-string secrets are easy to log.

**Warning signs:** `sk-` in a debug log; a key in `chat_history.jsonl` or `summary.json`; an error message containing `?key=`; a new provider's header not redacted; a test panic printing an env value; `key-leak-check` PASS with an unreadable file.

**Phase to address:** P1, with the test-gate extension in P5.

---

#### Pitfall B6: Cross-provider credential reuse through inheritance and precedence

**What goes wrong:** Even with a binding check, the config model can still hand the wrong key to a provider:

- `env_key` is inherited from the provider block to models; a model that overrides `base_url` but not `env_key` keeps the inherited key name.
- The saved `credentials.json` is a `BTreeMap` keyed by `"deepseek"`. Per-provider keys add entries; a renamed provider orphans its key, and a provider id collision overwrites another.
- Env wins over the saved key; a global `DEEPSEEK_API_KEY` in the environment silently shadows a saved per-provider key with a similar name.
- A provider can be referenced by `model_provider` or defined inline `[model.*]`; the two inheritance paths have different defaults (the existing `model_providers` parser warns on `api_key` vs `auth`/`env_key` conflicts but still resolves one).
- Project-local config currently feeds only MCP servers, but if the registry is wired into `find_project_configs`, a cloned repo can define a provider. The env overlay is fail-closed by allowlist, but campaigns/patches are deny-listed by `CAMPAIGN_STRIP_KEYS` — a new `[providers]` table not added there could be injected by a remote campaign.

**How to avoid:**
- Per-provider key ids derived from the provider id, with a reserved-id namespace; migration maps the legacy `"deepseek"` entry to the built-in provider only.
- One documented precedence: explicit model key > provider key (env or saved, with env over saved) > built-in provider global key; no inheritance of a key across providers. A model that overrides `base_url` without a credential source fails closed.
- Add the new registry table to `CAMPAIGN_STRIP_KEYS` (`xai-grok-config/src/config_override.rs:91-98`) and keep it out of `OVERLAY_ALLOW_PATHS`; add tests that a campaign/env overlay cannot add or redirect a provider.
- Do not let project config define providers or override a provider's base URL; if project-scoped provider hints are wanted, they may only name an already-configured provider, never a host.
- Keep the existing "env wins over saved key" rule per provider, not globally.

**Warning signs:** A provider works after renaming because it still reads the old key; two providers with the same `env_key`; a saved key file with an orphaned entry; a campaign or `DEEPSEEK_BUILD_CONFIG` that changes a base URL; a repo-local `.open-build/` that changes the provider.

**Phase to address:** P1.

---

### C. Automatic routing failure modes

#### Pitfall C1: Silent cost regression — routing flips per turn, destroys prompt-cache prefixes, and picks the expensive model for trivial work

**What goes wrong:** The router is a heuristic (`classify_turn` in `crates/codegen/xai-grok-sampler/src/model_routing.rs`): markers like "debug"/"refactor", a 400-character length threshold, and any tool activity. It is cheap, explainable, and easy to fool. Two failure modes dominate:

1. **Misfire:** a short "fix this test" turn contains an error log, trips "stack trace"/"why " and routes to the Pro model at high effort; a long pasted config routes to Pro.
2. **Thrash:** the heuristic flips between Flash and Pro turn to turn. That invalidates the provider-side prefix cache (and, on Anthropic, the thinking-signature/cache affinity), so the cache-hit rate the cost model depends on collapses. The measured Flash-vs-Pro result in `docs/TUNING.md` (Pro $0.00702/task vs Flash $0.00154/task at ~97% cache hit) is a steady-state number; a router that switches mid-conversation never reaches it.

**How to avoid:**
- Default `Off` (already the default) and make enabling an explicit, visible action. Keep `/model` as the manual override.
- Add hysteresis/stickiness: route at **turn boundaries** only, prefer the current model unless the classification is confidently different, and never switch within a tool loop.
- Measure with the existing eval harness (`scripts/evals/`) before and after; publish cost and pass-rate per route in `docs/TUNING.md`; a cost regression blocks the default.
- Make cache awareness part of the policy: a switch forces a cache write; count that cost in the decision, not just per-token rates.

**Warning signs:** Cache hit rate drops after enabling auto; cost per task rises while pass rate is flat; the route changes on every turn; Pro is selected for a one-line greeting; eval results are not re-run.

**Phase to address:** P3.

---

#### Pitfall C2: Routing overrides a user pin, or a resumed session resurrects the router's last choice

**What goes wrong:** The existing code has a persisted `summary.current_model_id` (`crates/codegen/xai-grok-shell/src/session/persistence.rs`), a `user_selected_model` flag in the model catalog, and `ModelRoutingConfig.manual_override` which wins in `resolve_route`. There is no single decision point: `route_turn` has no production caller; model switching goes through `SessionCommand::SetSessionModel`, `OverrideModelName`, and the sampler's default config. If routing is wired by writing the routed model into the same `current_model_id`/`SamplingConfig.model` that resume reads, a resumed session treats the router's last pick as the user's pin. Conversely, if routing ignores `manual_override`, `/model X` is silently overridden on the next turn.

**How to avoid:**
- One decision point per turn (the prior milestone's Pitfall 11 remains correct): the turn loop resolves a route once, before request assembly, and passes the result to the sampler.
- Store two distinct values: the **session pin** (user selection; persisted in `summary.json`) and the **last route** (per-turn, ephemeral or logged). Resume restores the pin, never the last route.
- `manual_override` is constructed from the pin and always wins; `/effort` alone is also a pin of the effort dimension.
- Headless `-m`/`--model` is a pin; JSON output records which model actually served the turn.
- Test: pin X, run a turn that routes to Y, resume, assert the next turn starts from X (and reports routing to Y if the policy is still on).

**Warning signs:** `/model X` followed by a turn on Y; a resumed session's first turn uses the last routed model; `models_used` gains a new entry every turn; the status line shows a model the user never chose without a route indicator.

**Phase to address:** P3.

---

#### Pitfall C3: A cross-provider route carries only a model string — wrong host, wrong key, or a key that does not exist

**What goes wrong:** `ModelRoute` is `{ model, reasoning_effort, thinking }` (`model_routing.rs`). `route_turn` builds it from the `SamplingClient`'s current defaults and returns it; the sampler still has one fixed `base_url`, one fixed credential, one context window. If routing selects a model that lives on another provider:

- The request goes to the **current** base URL with the routed model id, which is at best a 404 and at worst a valid model name on the wrong provider.
- The credential is the current provider's key, violating the binding.
- `model_id` alone is ambiguous: the same id can exist on two providers (for example a gateway and a direct API). Resolving credentials by model id (`try_resolve_model_credentials`) picks one, not necessarily the routed one.
- A switch in the middle of a tool loop invalidates Anthropic thinking signatures and Responses encrypted reasoning (A1), so the next request 400s.
- The routed model's context window differs; compaction thresholds derived from the old model silently over- or under-compact.

**How to avoid:**
- Route to a **catalog entry**, not a string: `RouteTarget { catalog_key, provider_id, model, origin, credential_ref, context_window, price }`. The turn loop swaps the full `SamplerConfig` atomically (base URL, key, headers, context window), not just `cfg.model`.
- Only route at turn boundaries; a tool-call loop stays on the model that started it. Record that invariant in code and tests.
- Filter the candidate set to models with a resolvable credential for their bound origin; if none, keep the pinned model and surface a warning, never route into a 401.
- Key per-model state by catalog key (`provider/model`), not bare model id.

**Warning signs:** 404/401 only when routing is on; requests to the wrong host in the egress log; reasoning/signature 400 after a switch; compaction firing at the wrong token count; `modelUsage` showing a model the request never targeted.

**Phase to address:** P3 (depends on P1/P2).

---

#### Pitfall C4: Per-model cost accounting misprices the whole session at one model

**What goes wrong:** The per-model ledger exists (`UsageLedger { totals, by_model }` in `crates/codegen/xai-chat-state/src/usage.rs`), but the user-facing cost paths do not use it:

- `PricingTable::for_model` falls back to the DeepSeek v4 Pro default for **any** unknown model (`crates/codegen/xai-grok-status-line/src/pricing.rs:110-120`). A Claude or GPT session is then priced at DeepSeek rates — a 10–20× understatement.
- `PricingTable::cost_usd(model_id, usage)` prices one usage snapshot with one model's rates. The status-line `cost` item and the headless `estimated_cost_usd` pass the **session/current model**, so after a route switch every prior turn is repriced at the new model.
- The headless `streaming-messages-json` reducer does exactly this (`headless/reducer/messages/usage.rs:95-120`: "price one completed turn's tokens … keyed by the session model") even though it has per-model rows in `modelUsage`.
- Anthropic's cache-write premium has no rate in `ModelPricing` (A5), so cache-heavy sessions are understated even with the right model.

**How to avoid:**
- Price from `UsageLedger.by_model` row by row; add a per-model `cache_write` rate (or an explicit `cache_miss` convention per provider); never apply one model's rates to another's tokens.
- For an unpriced model, show "unpriced" or a provider-specific built-in table — do not silently inherit DeepSeek Pro. The current D14 fallback was correct for a DeepSeek-only catalog and becomes a lie in a multi-provider product.
- Make TUI and headless use the same function; keep the existing TUI/JSON equality test and extend it with a mixed-model session.
- Label estimates (`~$… est.` / `estimate: true`) and keep provider-reported cost authoritative.

**Warning signs:** A Claude session shows DeepSeek-sized costs; cost jumps when `/model` changes without any new tokens; cache-heavy turns cost less than expected; TUI and headless disagree; an unknown model is priced exactly like v4 Pro.

**Phase to address:** P3.

---

#### Pitfall C5: Routing is missing or inconsistent in headless, resume, compaction, and subagent paths

**What goes wrong:** There are several model-call paths: the interactive turn loop, headless single turn, resume, compaction/summary side calls, memory embedding, and subagents (the documented Flash-for-research use case). If routing is wired only into the interactive sampler turn:

- Headless `--output-format json` reports the pinned model and cost while the interactive TUI routes (or vice versa), breaking the TUI/JSON equality invariant.
- A resumed session re-derives the sampler config from `summary.current_model_id` and ignores the route policy.
- Compaction and session summaries use the routed or pinned model inconsistently; a summary call on an expensive model is invisible in per-model cost.
- Subagents route independently but the parent's `modelUsage` misses their tokens, or the subagent inherits a model whose context window is wrong for its task.

**How to avoid:**
- Put routing in the one request-assembly path used by every caller (the sampler turn helper), and pass the resolved route through compaction/subagent configs explicitly.
- Persist enough to reconstruct: pin, policy, and (for audit) the last route. Resume applies the policy afresh.
- Include side calls in the ledger (the code already has `record_subagent` and explicit notes that side calls must not increment `num_turns`).
- Tests per path: interactive pty scenario, headless JSON, resume, forced auto-compaction, subagent.

**Warning signs:** Headless and TUI disagree on model/cost; resume "forgets" `/route`; compaction cost is missing from `modelUsage`; subagent tokens vanish from the total; `num_turns` inflated by side calls.

**Phase to address:** P3.

---

### D. Provider-registry config mistakes

#### Pitfall D1: A typo or incomplete provider silently falls back to the DeepSeek host — with the DeepSeek key

**What goes wrong:** The current config parser is deliberately lenient:

- `parse_model_overrides` warns on unknown fields (`serde_ignored`) and, for an invalid field, `prune_invalid_fields` **removes the field and keeps the model** (`xai-grok-shell/src/agent/config_model_override_parse.rs:272-307`).
- `parse_model_providers` warns on unknown fields and **skips** a provider that fails to parse; inheriting models then "resolve with defaults" (`xai-grok-shell/src/agent/model_providers.rs:120-170`).
- A model entry without `base_url` inherits `endpoints.resolve_inference_base_url()` — which defaults to `https://api.deepseek.com` (`xai-grok-shell/src/agent/config.rs:2860-2864`).

So `base_ur = "https://api.anthropic.com"` (typo) or a provider block with an unknown key can leave the model pointing at the default DeepSeek origin. Combined with B1's global key fallback, the request goes to DeepSeek, not the intended provider — a silent billing and behavior change, not a safe failure. The warning is one `tracing::warn!` buried among startup logs.

**Why it happens:** Leniency is the right default for soft UI settings, but a provider definition is a security and billing boundary. The existing parser treats it like a preference.

**How to avoid:**
- Fail closed for the provider table: `deny_unknown_fields` on provider blocks, or a hard config error naming the field and the provider. A provider with no explicit `base_url` is invalid; **no default base URL for user-defined providers**.
- A model that references a provider must resolve to a complete provider; if not, the model is excluded from the catalog with an error, never silently pointed at the default origin.
- Surface config warnings in `open-build inspect` and at startup at `warn` once; add a test that a typo produces a fatal/visible error, not a working DeepSeek request.
- Keep leniency only for non-security fields (display, suggestions).

**Warning signs:** A provider "works" but the egress log shows `api.deepseek.com`; `inspect` shows a provider entry with empty base_url; a warning appears only in the firehose log; the key canary is seen at the default host.

**Phase to address:** P1.

---

#### Pitfall D2: Two sources of truth and an undefined migration from the DeepSeek-only config

**What goes wrong:** The tree already carries several overlapping configuration surfaces:

- `[endpoints] xai_api_base_url` (default `https://api.deepseek.com`, env `DEEPSEEK_BUILD_XAI_API_BASE_URL`) applied to **every** default model as `api_base_url`.
- `[endpoints] models_base_url` / `models_list_url` for a custom model list.
- `[model_providers.<id>]` (base_url, api_base_url, env_key, api_key, api_backend, auth, extra_headers, query_params, context_window, max_request_bytes) with `[model.<id>].model_provider` inheritance.
- `[model.<id>]` overrides with their own base_url/api_key/env_key.
- `default_models.json` hardcodes `https://api.deepseek.com` and `env_key: [DEEPSEEK_API_KEY, DEEPSEEK_BUILD_API_KEY]` per entry.
- `credentials.json` keyed by `"deepseek"`.
- `config.toml` layering: system managed < user managed < user config < requirements tiers; the env overlay merges above user but below requirements; direct env vars for endpoints are read in `Default` and then overridden by the file table.

A new `[providers]` (or reworked `model_providers`) table must define which of these wins. If `xai_api_base_url` continues to apply globally, it can redirect a provider that has its own key. If `default_models.json` keeps its own DeepSeek URL, the built-in provider is duplicated. If the old `"deepseek"` credential id is not migrated, users lose auth. If the new table wins over the old `[model.*]`, users' existing model overrides stop working without a diagnostic.

**How to avoid:**
- One resolved provider table as the single source of truth. The built-in DeepSeek provider is synthesized from the legacy `[endpoints]` values and `default_models.json`; old keys remain accepted as aliases for that provider only.
- Document the precedence explicitly (model > provider > built-in; file > endpoint env for URLs; env > saved for keys) and test it with a matrix of old/new configs.
- Migration tests: a v0.1.0 `config.toml` (with `[model.*]`, `xai_api_base_url`, `env_key`) must produce the same resolved endpoints and credentials after upgrade. A user with only `DEEPSEEK_API_KEY` must keep working.
- `deepseek-build inspect` (later `open-build inspect`) must show the resolved provider, origin, credential source (not the key), and model catalog.

**Warning signs:** `inspect` and the request disagree on base URL; setting `DEEPSEEK_BUILD_XAI_API_BASE_URL` changes all providers; a user upgrades and gets "no key"; two model entries for the same DeepSeek model with different origins.

**Phase to address:** P1.

---

#### Pitfall D3: An invalid `api_backend` value is silently downgraded to Chat Completions

**What goes wrong:** `ApiBackend` currently has one variant, `ChatCompletions` (`sampling-types/src/types.rs:1142-1154`). `ModelEntryConfig.api_backend` is required in the catalog, but a config override with `api_backend = "messages"` (which the shipped user guide still documents as valid — `docs/user-guide/11-custom-models.md:62-70`, `26-config-reference.md:301`) fails to deserialize as a single-variant enum; `prune_invalid_fields` drops the field with a warning and the model keeps the default `ChatCompletions`. The user followed the shipped docs and gets OpenAI-shaped requests sent to an Anthropic endpoint with an Anthropic key. That is exactly the "silently break" failure this milestone is meant to fix, inverted: the docs promise a backend the code removed (D5), and the parser's leniency hides it.

**How to avoid:**
- When the variants return, a backend value that is unknown or unsupported **for the resolved provider** is a hard error, never a default. A model with `api_backend = "messages"` and a provider whose catalog says `chat_completions` must fail at load.
- Validate the shipped worked examples as tests: every `api_backend` in `11-custom-models.md` parses and resolves to the intended variant. Add enum values to the `config_docs` coverage, not just keys.
- Keep `ApiBackend` serde names stable (`chat_completions`, `responses`, `messages`) and reject unknown strings loudly.

**Warning signs:** A user reports "Anthropic endpoint returns 400/404"; a model entry whose `api_backend` was pruned; the config reference lists three backends while the enum has one; `inspect` shows `api_backend = chat_completions` for an Anthropic model.

**Phase to address:** P1 for validation; P2 for the variants.

---

#### Pitfall D4: A lower-trust config layer can add a provider or redirect a bound credential

**What goes wrong:** The registry is an egress-authorizing table. The existing trust boundaries are:

- `DEEPSEEK_BUILD_CONFIG` / `DEEPSEEK_BUILD_CONFIG_PATH` is **allowlist-based** (`xai-grok-config/src/config_override.rs:100-125`): a new table is dropped unless explicitly allowlisted — good, keep it that way.
- Campaign/remote patches are **deny-list-based** via `CAMPAIGN_STRIP_KEYS` (`config_override.rs:91-98`), which currently strips `auth_provider`, `model_providers`, `auth`, `grok_com_config`. A new provider table under a different name (`[providers]`, `[model.providers]`, `[open_build.providers]`) is **not** stripped by that list.
- Project-local config (`find_project_configs`) currently feeds MCP servers, permission rules, sandbox mode, plugins, hooks — not `[model]`/`[model_providers]`. If the registry is wired into that discovery path, a cloned repository can define a provider; if the key binding is not strict, the first request exfiltrates the user's key to a repo-controlled host.
- Folder trust (`xai-grok-workspace/src/folder_trust.rs`) gates project features; it must gate any project provider contribution too.

**How to avoid:**
- Add the new table name to `CAMPAIGN_STRIP_KEYS` and keep every registry/credential table out of `OVERLAY_ALLOW_PATHS`; add explicit tests that a campaign, env overlay, and requirements layer cannot create or redirect a provider.
- Decide explicitly whether project config may name a provider at all. Recommended: no. A project may select among already-configured providers by id, but never supply a base URL or credential source.
- If project contribution is allowed, run it through folder trust and the same origin-binding check; never let it borrow a global key.
- Keep `inspect` showing the provenance of every provider/credential so a surprising host is visible.

**Warning signs:** A cloned repo's config changes the egress host; a campaign adds `[providers]`; `DEEPSEEK_BUILD_CONFIG` sets a base URL; a provider appears in `inspect` with an origin the user did not write.

**Phase to address:** P1.

---

### E. Product-rename churn

#### Pitfall E1: A partial rename leaves old branding in user-visible output, and the branding gate cannot see it

**What goes wrong:** The rename is large: 583 Rust files contain `deepseek-build`/`DEEPSEEK_BUILD`; the pager alone has ~2,592 occurrences, the shell ~1,666, scripts ~604, docs ~423, workflows ~61. The central `xai-grok-brand` constants cover only part of it: 143 uses of `xai_grok_brand::NAME`, but 1,261 literal `deepseek-build/…` ACP-method occurrences and many hardcoded strings/tests. The existing branding gate (`crates/codegen/xai-grok-pager-bin/tests/branding_surface.rs:46`) only forbids `["grok", "xai", "x.ai"]`. After renaming to `open-build`, the gate still passes while `open-build --version` prints `deepseek-build` — a false green exactly where the product most needs truth.

**Why it happens:** The previous rebrand's "old branding" was the upstream xAI name. The new rename has a different "old" name, and a gate that was correct for one rename is silent for the next.

**How to avoid:**
- Rename constant-first (`NAME`, `CONFIG_DIR_NAME`, `PROJECT_DIR_NAME`, `SYSTEM_CONFIG_DIR`, `ENV_PREFIX`, `HOME_ENV_VAR`, `HEADER_PREFIX`), then mechanically replace the remaining literals, then update tests.
- Update the branding gate's `LEGACY_TOKENS` to include `deepseek`, `deepseek-build`, and `DEEPSEEK_BUILD`, with a small allowlist for deliberate migration messages (for example "imported from ~/.deepseek-build"). Add checks for `--help`, `--version`, completions, error text, and a keyless headless run.
- Decide and record the scope: binary, config home, project dir, env prefix, ACP namespace, docs; **not** crate names (D2), **not** the provider key `DEEPSEEK_API_KEY` (see E2), and separately whether the GitHub repo URL changes.

**Warning signs:** `open-build --version` prints `deepseek-build`; `--help` shows old paths; the branding test still passes; a grep for `deepseek-build` finds user-facing strings after the "rename" phase.

**Phase to address:** P4.

---

#### Pitfall E2: `DEEPSEEK_API_KEY` is a provider key, not a product key — renaming it breaks the built-in provider

**What goes wrong:** The code currently conflates two meanings: `XAI_API_KEY_ENV_VAR = "DEEPSEEK_API_KEY"` and `LEGACY_XAI_API_KEY_ENV_VAR = "DEEPSEEK_BUILD_API_KEY"` (`xai-grok-login/src/auth_method.rs:13-17`). The first is the **DeepSeek provider's** credential name (it belongs to the provider, like `ANTHROPIC_API_KEY` or `OPENAI_API_KEY`); the second is the **product's** fallback name. A blanket rename of `DEEPSEEK_BUILD_*` → `OPEN_BUILD_*` is correct; renaming `DEEPSEEK_API_KEY` to `OPEN_BUILD_API_KEY` is not — it breaks every existing DeepSeek user and contradicts the provider registry's own model of per-provider key names. Conversely, if the registry treats `DEEPSEEK_API_KEY` as the product key, the built-in provider entry and the global fallback collide again.

Related traps: the saved `credentials.json` key id `"deepseek"`; `DEEPSEEK_BUILD_HOME`, `DEEPSEEK_BUILD_SANDBOX`, `DEEPSEEK_BUILD_THEME`, `DEEPSEEK_BUILD_APPEARANCE` (product-owned); `GROK_VERSION` (build/release); and 435 internal `GROK_*` names (product-owned by the milestone's definition, but some are build-time and provider/protocol names must stay).

**How to avoid:**
- Classify every env var before renaming: **provider-owned** (keep the provider's name, e.g. `DEEPSEEK_API_KEY`), **product-owned** (rename with a dual-read fallback), **protocol/build-owned** (`GROK_VERSION` → update the release workflow or keep), **hidden internal** (rename in the dedicated pass).
- One release of dual-read for product vars: read `OPEN_BUILD_*` first, then `DEEPSEEK_BUILD_*`, and emit a one-time deprecation note (no value). Never silently ignore the old name.
- Keep legacy tests that pin the ignored/fallback behavior (`DEEPSEEK_API_KEY` still authenticates the DeepSeek provider).
- Do not log values while resolving any of them.

**Warning signs:** Existing users cannot authenticate after upgrade; the DeepSeek provider is the only one that stops working; `DEEPSEEK_API_KEY` is read as a product fallback by the registry; the release workflow loses `GROK_VERSION`; tests pass because the var is unset.

**Phase to address:** P4 (with the classification recorded in P1's registry design).

---

#### Pitfall E3: Config home, project directory, and persisted session formats are not migrated

**What goes wrong:** The rename touches state that outlives a binary:

- Config home `~/.deepseek-build` → `~/.open-build`; system dir `/etc/deepseek-build`; `DEEPSEEK_BUILD_HOME`.
- Project directory `.deepseek` with legacy `.grok` (`xai-grok-brand::PROJECT_DIR_NAME`, `LEGACY_PROJECT_DIR_NAMES`). The new name `.ob` must append, not replace, the fallback chain: `.ob` → `.deepseek` → `.grok`.
- **Persisted session JSONL embeds the ACP namespace**: `XAI_SESSION_UPDATE_METHOD = "_deepseek-build/session/update"` (`crates/codegen/xai-grok-shell/src/session/storage/mod.rs:672`), and replay/search tests assert the literal. `CONVERSATION_GROUP_NAMESPACE = "xai:grok-build:conversation-group:"` is also persisted/used for cache affinity.
- `credentials.json` at the old home; saved sessions and logs under it; the `~/.deepseek-build/credentials.json` path is documented in user-facing text.
- Old sessions may carry a `reasoning` field that serde silently ignores (`AssistantItem` doc); a rename must not also change persisted item tags.

A rename that writes only the new home while reading neither old home nor old session method strings makes users' sessions "disappear" and silently drops control events from replayed history.

**How to avoid:**
- Resolve state read-only from the new location, then fall back to the old location **when the new one is absent**; never merge both; never write to the old location after the new one exists.
- Keep the old ACP method/namespace strings as **read aliases** for persisted sessions (the storage layer already has an "old_xai" replay test pattern); write the new name only.
- Move or copy sessions/credentials with the documented permissions (0600) and a clear one-time notice, or keep reading them in place. Do not silently orphan keys.
- Do not rename `CONVERSATION_GROUP_NAMESPACE` unless you accept losing cache affinity for existing conversations; if renamed, version it.
- Add fixture-based tests: a session written by v0.1.0 loads and replays under `open-build`; a config in `~/.deepseek-build` resolves; a `.deepseek/` project works when `.ob/` is absent; `.ob` wins when both exist.

**Warning signs:** `open-build` starts with no config/keys; old sessions fail to load; session search misses control events; `~/.deepseek-build` and `~/.open-build` both exist with divergent config; `.deepseek` and `.ob` both define the same agent and the wrong one wins.

**Phase to address:** P4.

---

#### Pitfall E4: The release pipeline and installer are coupled to the old name in a dozen places

**What goes wrong:** The name is load-bearing well beyond `xai-grok-brand::NAME`:

- `crates/codegen/xai-grok-pager-bin/Cargo.toml` has `[[bin]] name = "deepseek-build"`, so `CARGO_BIN_EXE_deepseek-build` is the test/build contract.
- `.github/workflows/release.yml` greps `--version` for `deepseek-build ${RELEASE_VERSION} (` and `^deepseek-build [^ ]+ \([0-9a-f]{7,40}\)$`, copies `target/release-dist/deepseek-build`, names tarballs `deepseek-build-<ver>-<target>.tar.gz`, and stamps the version via `GROK_VERSION`.
- `install.sh` resolves assets with `grep -E "^[0-9a-f]{64}  deepseek-build-…"`, seds the version out of the name, installs `$INSTALL_DIR/deepseek-build`, and creates a `dsb` symlink with uninstall handling. `install.ps1` mirrors this for `deepseek-build.exe` and the `.zip`.
- The Homebrew formula, container entrypoint, README examples, evidence scripts, and `scripts/test-install.sh` expectations all use the old name.
- The GitHub repository URL (`coruairc/deepseek-build`) is a separate decision: changing the product name does not require changing the repo, but the installer and release URLs point at it.

A rename that updates the binary but not the workflow makes the release fail on the `--version` grep; one that updates the installer but not the asset names installs nothing; one that updates both but not the repo name publishes under the old URL.

**How to avoid:**
- One atomic change set for the rename across `Cargo.toml`, `main.rs`/brand constants, workflow, both installers, formula, container, tests, and docs; run `scripts/test-install.sh` (and the PowerShell harness where available) against a fake release with the new names.
- Keep the old installer published for old releases; do not expect an `open-build` installer to install `deepseek-build` assets. Document the transition.
- Decide the `dsb`/`ob` shortcut migration: keep `dsb` pointing at the new binary if the old name must keep working, or install `ob` and leave `dsb` untouched; never clobber a user's file.
- Treat `GROK_VERSION` as a release-pipeline contract: update workflow + build.rs together, or keep the name and document why.

**Warning signs:** Release workflow fails at the version assertion; tarball 404; `SHA256SUMS` grep finds nothing; `test-install.sh` assertions drop; the container entrypoint is missing; `brew` formula points at an old asset; `--version` still prints the old name.

**Phase to address:** P4.

---

#### Pitfall E5: The internal `GROK_*` rename is a mechanical change across build-time, test, and persisted surfaces

**What goes wrong:** The milestone explicitly includes renaming ~435 internal `GROK_*` names (1,529 occurrences, 284 files). They are not all equivalent:

- Build-time/release: `GROK_VERSION` (release workflow), `GROK_SHELL_BUNDLE_RG_PATH`, `GROK_SHELL_RG_DOWNLOAD_BASE` (build.rs downloads ripgrep on release), `GROK_EXTRA_CA_BUNDLE` (TLS trust).
- Runtime product knobs: `GROK_DEBUG_LOG`, `GROK_OPEN_DASHBOARD_AT_STARTUP`, `GROK_POOL_*`, `GROK_CONNECT_TIMEOUT_SECS`, etc.
- Test-only and negative-assertion strings (the egress gate has reasoned `egress-allow:` exceptions for `api.x.ai`/`grok.com` test fixtures).
- Names embedded in docs, scripts, and evidence.

A blind `sed` can rename a var that CI sets and nothing reads (a silent fail-open: an unset env knob usually means a default, not an error), break the release version stamp, or change a negative security test so it no longer tests anything. The `docs/INTERNAL-GROK-ENV-NAMES.md` list is the inventory; use it, don't re-derive by grep.

**How to avoid:**
- Stage by category: build/CI vars first with the workflow in the same commit; runtime knobs per crate; tests last. Run the release workflow's dry-run path (or at least `actionlint` + a local build with the vars set) after the build-time group.
- Add a static check that the old names are gone from product code (with an allowlist for provider/protocol names and history), and keep the negative egress assertions intact.
- For any env var that is a security or egress control, a rename must fail closed if the new name is absent and the old name is set — not silently use a default.
- Do not rename provider-owned names (`DEEPSEEK_API_KEY`) or upstream protocol terms as part of this pass.

**Warning signs:** Release build has no version stamp; ripgrep bundling silently skips; a test that expects an error passes because the env var it set no longer exists; `docs/INTERNAL-GROK-ENV-NAMES.md` still lists live names; `check-egress.sh` needs a new exception because a renamed test string lost its marker.

**Phase to address:** P4 (or a dedicated rename sub-phase), with P5 re-running the gates.

---

#### Pitfall E6: Docs, evidence, and the repository URL are treated as if they must be rewritten

**What goes wrong:** Two opposite mistakes:

1. **Rewriting history:** `docs/evidence/` contains an asciinema cast and `report.json` for past runs that say `deepseek-build`. Editing them to say `open-build` falsifies the evidence. The leak scan and path normalizer expect them unchanged.
2. **Not updating live docs:** the shipped user guide, README, `--help`, config reference, install instructions, and examples must use the new name and the new paths. A rename that stops at the binary leaves users following stale instructions.

Separately, the GitHub repository URL is an external identity. Renaming the product does not automatically rename the repo; the installer, release assets, Homebrew formula, and docs all depend on the repo path. Changing it mid-milestone breaks existing installs.

**How to avoid:**
- Classify documents: **historical evidence** (do not rewrite; add a note/mapping if needed), **live user docs** (update), **internal handoff docs** (update with a dated transition note). Add an allowlist for historical evidence to any docs-wide grep gate.
- Keep the repository URL stable for this milestone unless the author explicitly decides to rename it; make the installer's repo constant one place so a later change is one line.
- Update the user guide and worked examples in the same phase as the binary; add a docs test that examples use the new binary name and the new backend names.

**Warning signs:** Evidence casts differ from the recorded commit; `README` curl one-liners point at the old repo path; the user guide still says `deepseek-build`; a docs-wide grep gate fails forever on historical evidence; a half-renamed repo URL 404s.

**Phase to address:** P4.

---

### F. Testing pitfalls specific to these features

#### Pitfall F1: Wiremock fixtures are shaped by the parser's own types, so they cannot catch shape drift

**What goes wrong:** If the fixture is built from the same typed structs the parser deserializes into, it proves only that the structs round-trip. It cannot catch: a wrong event name, a missing `signature_delta`, a Responses `output_index` that includes reasoning items, usage only on the completion event, an in-band error after HTTP 200, a parallel-tool-call response where two calls share an index, or no `[DONE]`. The existing `chat_completions_wire.rs` suite is good for Chat Completions, but a multi-provider suite needs raw bytes from each provider's documented examples, not a re-encoding.

**How to avoid:**
- Store raw SSE fixtures (`.sse`/`.jsonl`) per provider, captured from official docs or recorded, and feed them through the parser byte-for-byte; also split them at every byte boundary in a property test to prove frame reassembly.
- Build an adversarial corpus: overloaded event mid-stream, `ping` interleaved, usage only at the end, parallel calls, truncated arguments, refusal, pause_turn, empty content, thinking signature, encrypted reasoning.
- Assert raw request bytes too: exact endpoint path, required fields (`max_tokens`), system placement, tool schema, auth header name. Do not assert only the typed request object.

**Warning signs:** A parser test passes while a live smoke fails on turn 2; the fixture has no `event:` lines; no test sends a mid-stream error; no test asserts `max_tokens`; the mock accepts any header.

**Phase to address:** P2.

---

#### Pitfall F2: Ambient provider keys change test outcomes and leak through test diagnostics

**What goes wrong:** The suite is environment-sensitive today: `KNOWN-ISSUES.md` records three `xai-grok-shell` tests that fail when `DEEPSEEK_API_KEY` is exported, and `process_key_from_model_env_key` printing the real key in its assertion failure. `scripts/test-gate.sh` unsets only `DEEPSEEK_API_KEY`, `DEEPSEEK_BUILD_API_KEY`, and `XAI_API_KEY` for every cargo step. A registry multiplies the ambient variables (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `OPENROUTER_API_KEY`, `GEMINI_API_KEY`, …). A developer with one exported key can make a "no credentials" test resolve credentials, make a key-precedence test pick the wrong source, or print the key in a panic. The default `key-leak-check.sh` mode also fails open on a grep error (recorded, deferred).

**How to avoid:**
- Resolve env through an injected `Env` abstraction in tests, or unset every known provider key var in the gate (not three). Keep the ambient-key regression tests and extend them to all providers.
- Assert on redacted values and key ids, never on raw keys; a test that prints a resolved credential is a bug.
- Extend `key-leak-check.sh`: per-provider canaries (`sk-`, `sk-ant-`, `sk-proj-`), all key-shaped patterns, fail closed on grep errors, and `--scan` over new evidence/docs.
- Keep live tests opt-in and key-gated; the default gate never needs a real provider key.

**Warning signs:** The suite passes locally and fails in the gate (or vice versa); a panic message contains a key; a "missing key" test passes only because the key is absent; `key-leak-check` PASS with an unreadable path.

**Phase to address:** P2 for tests, P5 for the gate.

---

#### Pitfall F3: The count-asserted gate goes red because expected counts were not refreshed

**What goes wrong:** `scripts/test-gate.expected` pins `results=310`, `binaries=221`, `doctests=89` (refreshed 2026-11-26). Adding test targets or doc tests for backends, registry, binding, and routing changes these counts. The gate compares full-mode results to the checked-in file and fails even when every test passes. The prior milestone already learned this: `--refresh-expected` only writes on a fully green run, and concurrent branches adding tests conflict in the expected file.

**How to avoid:**
- Treat `test-gate.expected` as a generated artifact: refresh it in the same plan that adds test targets, on a green run, and record the commit/tree/date provenance the script writes. Do not hand-edit counts.
- Keep the "results == binaries + doctests" arithmetic assertion; it catches a target that silently did not run.
- Sequence test-target additions within a phase, or accept the expected-file merge churn; do not let two parallel plans both refresh it.
- Run the full gate at the end of each phase that adds tests, not only at the freeze.

**Warning signs:** Gate red with "expected 310, got 340" while every test passed; a plan adds a test binary without touching the expected file; the expected file's commit provenance is stale.

**Phase to address:** P2/P3 per phase, P5 final.

---

#### Pitfall F4: The egress gate is widened to make multi-provider tests pass

**What goes wrong:** `scripts/check-egress.sh` is a static denylist for forbidden xAI/telemetry/upload hosts (it does not need to allow provider hosts, because it does not scan for them); `scripts/egress-check.sh` is a runtime audit with a **single** `API_HOST` (default `api.deepseek.com`) plus the `web_fetch` host and loopback; `scripts/sandbox-run.sh` restricts to a single `DEEPSEEK_BUILD_EGRESS_HOST`. Multi-provider work tempts a "allow all configured providers" wildcard or a general "any https" rule. That would hide the exact violation the gate exists to catch: traffic to a host the user did not configure.

**How to avoid:**
- Keep the static gate a denylist; add no provider-host allowlist to it.
- Run the runtime audit **once per provider**, passing that provider's host explicitly; a multi-provider session is audited by running the session with each configured provider as the sole allowed API host. Never pass a wildcard or a comma-joined list unless the script is redesigned and tested to fail on an unconfigured host.
- Keep `sandbox-run.sh` single-host and test that an unconfigured provider host is refused.
- Add a negative test: with provider A configured and provider B reachable, a request to B is blocked by the audit/sandbox (or at least flagged).

**Warning signs:** `EGRESS_ALLOW_HOST=*`; a check that passes with `API_HOST` unset; a "multi-provider egress" run that never names the hosts; the allowlist derived from the config under test (self-certifying).

**Phase to address:** P1 for the mechanism, P5 for the audit.

---

#### Pitfall F5: Live smoke and recorded evidence for multiple providers cost money and leak keys

**What goes wrong:** The existing live smoke is one provider, one key, 8/8 checks, on the author's machine. Extending it to Anthropic and OpenAI means real spend, real keys, provider-specific rate limits, and evidence artifacts that may capture request/response bodies. A wrong header dump, a transcript that includes an auth header, or an evidence file with a key can violate D13 permanently. Running all live providers in the default gate also makes the gate slow, flaky, and dependent on external services.

**How to avoid:**
- Keep live tests opt-in and per-provider (`LIVE_PROVIDER=anthropic …`), gated on the corresponding key; the default gate uses wiremock only.
- Use throwaway/canary keys, rotate after the run, and never place a key in argv (`ps` visibility) — the existing egress script keeps the key in the process environment for this reason.
- Normalize and scan every transcript before committing: no headers, no URLs with query params, no key shapes; run `key-leak-check.sh --scan docs/evidence`.
- Record the provider, model, date, and cost estimate in the evidence; do not rewrite historical evidence after a rename.

**Warning signs:** The default gate needs a real key; CI traffic to a provider; an evidence transcript contains an `Authorization`/`x-api-key` line; cost is unbounded; a live test is skipped silently because the key is missing (fail-open).

**Phase to address:** P5.

---

## Moderate Pitfalls

### Pitfall M1: Provider/model id ambiguity and catalog duplication

**What goes wrong:** A bare model id is not unique across providers (`gpt-4o` on a gateway and on OpenAI; a custom gateway aliasing `claude-*`). `resolve_catalog_key` maps an id to a catalog key; `try_resolve_model_credentials(model_id)` resolves by model id alone; `modelUsage` is keyed by model id. Two providers with the same id collide in cost rows, credential resolution, and the model picker.

**Prevention:** Key the catalog, ledger, and credential lookup by `(provider_id, model_id)` or a stable catalog key; display the provider in the picker when ids collide. Add a test with two providers exposing the same model id.
**Warning sign:** Switching provider keeps the other provider's key; `modelUsage` has one row for two models; the picker shows duplicates with no distinction.
**Phase:** P1 (identity), P3 (cost rows).

### Pitfall M2: Credential-store growth and lifecycle

**What goes wrong:** `credentials.json` is a flat `api_keys` map with a single `"deepseek"` id, written atomically with 0600 and refused if group/other-accessible. Per-provider keys add entries but also: provider rename orphans a key; deleting a provider leaves a secret on disk; non-Unix permission enforcement is a no-op (KNOWN-ISSUES); a key id collision overwrites another provider's key; a key saved for a provider whose base URL later changes remains bound to the old host or becomes unusable.

**Prevention:** Key entries by stable provider id; refuse a save when the provider's bound origin changed (reconfirm); provide a `key remove`/`keys list` (names and origins only, never values); document the 0600 requirement and the Windows ACL gap; migrate the legacy `"deepseek"` entry explicitly.
**Warning sign:** `credentials.json` contains an id with no provider; a renamed provider silently loses auth; a deleted provider's key remains; a key works for the wrong host.
**Phase:** P1.

### Pitfall M3: Route visibility is missing, so users cannot tell what happened

**What goes wrong:** The status line currently has no `Route` item; the router's decision is only in debug logs. A user sees the answer but not which model served it, why, or what it cost. `/route` and the docs are absent. That makes every cost surprise look like a bug and undermines the "visible and reversible" requirement.

**Prevention:** Add the `Route` status item and a `/route` command that shows policy, pin, last decision, and reason; include the served model in headless JSON (alongside `modelUsage`); keep the decision persisted for the session audit.
**Warning sign:** Cost changes with no visible model change; `/model` shows X but turns are served by Y; headless JSON lacks a route field.
**Phase:** P3.

### Pitfall M4: `config_docs` and the hand-edited config reference drift

**What goes wrong:** `crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md` is hand-edited; `config_docs` tests check keys in `FEATURES`/`UNMIRRORED_BOOLEAN_FEATURES`/`KNOWN_MCP_SERVER_FIELDS`, but not enum values or prose examples. A new `[providers]` table, precedence rules, or `api_backend` values that are not mirrored in the page leave users configuring a dead key; a removed key left on the page documents a dead flow. The shipped guide already promises `responses`/`messages` backends the code does not have (D3).

**Prevention:** Update the page in the same commit as the registry/backends; extend `config_docs` to cover the registry's known keys and the backend enum; add a test that the worked examples in `11-custom-models.md` parse and resolve.
**Warning sign:** `--help`/docs mention a key the parser ignores; a user follows the guide and gets a silent default; the config reference lists a backend the enum rejects.
**Phase:** P1/P2, checked in P5.

---

## Minor Pitfalls

### Pitfall m1: Base-URL/path joining and provider-version headers

**What goes wrong:** `EndpointTemplate::url_for_path` appends `base_url.trim_end_matches('/') + "/" + path`. Users commonly copy `https://api.anthropic.com/v1` or `https://api.openai.com/v1`; an endpoint path of `v1/messages` then produces `/v1/v1/messages`. Anthropic also requires `anthropic-version`; some gateways require extra version headers; Azure-style base URLs carry `?api-version=` which the current template preserves after the path (good) but a path prefix can break.
**Prevention:** Document and enforce one convention: `base_url` is the origin (optionally a path prefix) and the backend appends a path **relative** to it; detect and reject a duplicated version segment with an actionable error; test common copied forms. Put required version headers in the provider defaults, not user config.
**Warning sign:** 404 on `/v1/v1/messages`; a gateway rejects a missing version header; the URL in the debug log has `//` or a duplicated segment.
**Phase:** P2.

### Pitfall m2: Test determinism for streaming and routing

**What goes wrong:** Streaming tests with wall-clock idle timeouts, retry/backoff sleeps, and env-global key races become flaky under whole-suite load; the prior milestone had to bound a process-death poll and record a 35/35 repetition. Routing adds another source of nondeterminism (classifier heuristics) and model-switch state.
**Prevention:** Inject clocks/timeouts where possible; use `#[serial]` for env-global tests or an injected env; assert classifier outputs on fixed inputs; keep live/network tests out of the default suite; when a determinism claim is made, back it with a committed repetition artifact (the prior milestone's standard).
**Warning sign:** A test passes alone and fails in the suite; a routing test depends on marker substring ordering; a key test depends on ambient env.
**Phase:** P2/P5.

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Reuse the Chat Completions request/response converter for Messages/Responses | No new converter code | Silent reasoning loss, tool-loop 400s, usage undercount; the exact failure class this milestone exists to fix | Never |
| One generic SSE parser with per-provider event names | One state machine | Wrong termination, lost signatures, in-band errors treated as success | Never |
| Provider key lookup by bare model id | Reuses `try_resolve_model_credentials` | Wrong key to the wrong host when ids collide | Never for registry providers |
| Global env key as the last-resort credential | Keeps old behavior | Cross-provider key exfiltration (B1) | Only for the single built-in DeepSeek provider, origin-checked |
| Lenient provider config (warn-and-continue) | Configs rarely fail to load | A typo sends the key to the default host (D1) | Never for the provider table |
| Price unknown models at DeepSeek Pro rates | A cost number is always shown | 10–20× wrong estimates for other providers (C4) | Never in a multi-provider build; show "unpriced" instead |
| Keep old env/config names readable forever | No migration friction | Two sources of truth, security ambiguity | One release with a deprecation notice, then remove |
| Add a "all configured providers" wildcard to the egress script | One multi-provider run | Hides traffic to unconfigured hosts | Never |

---

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| Anthropic Messages | Treating `input_tokens` as the prompt total | Sum `input_tokens + cache_creation_input_tokens + cache_read_input_tokens` |
| Anthropic Messages | Replaying thinking text without the signature, or after editing it | Preserve the exact thinking block with `signature`; never fabricate; handle `redacted_thinking` |
| Anthropic Messages | Sending tool results in a later user message or omitting one | One result per `tool_use` id, in the immediately following user message |
| Anthropic Messages | Emitting `data: [DONE]` / expecting it | End on `message_stop`; named events; no `[DONE]` |
| Anthropic Messages | Forced `tool_choice` on newer models | Use `auto` (or `none`) and verify a `tool_use` block came back |
| Anthropic Messages | `thinking: {type:"enabled",budget_tokens}` on 4.7+ | Detect the model generation; use adaptive thinking where supported |
| OpenAI Responses | Replaying a reasoning item by `id` with `store:false` | Inline the reasoning item with `encrypted_content`; send `include: ["reasoning.encrypted_content"]` |
| OpenAI Responses | Treating `output_index` as a tool index | Key by `item_id`; `output_index` counts reasoning/message items |
| OpenAI Responses | Treating a `function_call` item as completed | Use `output_item.done` / `response.completed`; check `incomplete_details` before executing |
| OpenAI Responses | Reading usage from deltas | Usage is on `response.completed` |
| OpenAI Chat Completions | Assuming `finish_reason: tool_calls` means a complete call | `length`/incomplete can truncate arguments; validate JSON |
| OpenAI Chat Completions | Forgetting `stream_options.include_usage` | No usage chunk without it; cache counts are then invisible |
| DeepSeek | Dropping `reasoning_content` on prior assistant tool-call turns | Backfill per the existing sanitizer (and only for this dialect) |
| All providers | Following redirects with an auth header | Refuse redirects for credentialed requests |
| All providers | Base URL with a path/version suffix | Define the join convention; reject duplicated version segments |

---

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Router flip-flop | Cache hit rate collapses; cost per task rises | Hysteresis + turn-boundary routing + eval measurement | As soon as auto routing is enabled on a multi-turn session |
| Cache-unaware model switch | Every switch pays a cache write; Anthropic thinking blocks churn | Prefer stickiness; count cache writes in the decision | Within a few turns of Auto |
| One global HTTP client for all providers without per-origin limits | One slow provider saturates the shared pool | Per-provider pool/idle limits or a dedicated client per origin | With 2+ providers under load |
| Compaction threshold from the pinned model | Over-compaction (small window) or overflow (large window) | Use the routed model's `context_window` for that turn | Immediately after a route to a different window |
| Re-pricing the whole session on model switch | Cost display jumps without new tokens | Per-model ledger rows + per-model rates | First model switch after tokens exist |
| Live provider tests in the default gate | Slow, flaky, costly suite | Opt-in, wiremock by default | As soon as the second provider lands |

---

## Security Mistakes

| Mistake | Risk | Prevention |
|---------|------|------------|
| Global key fallback for any base URL (B1) | The DeepSeek key is sent to a user/third-party host | Credential carries its bound origin; fail closed otherwise |
| Following redirects with a custom auth header (B2) | Key leaks to a redirect target; egress leaves the configured host | `Policy::none()`; 3xx is an error |
| Resolution-time-only SSRF checks (B3) | DNS rebinding reaches metadata/internal services | Connect-time IP pinning; block private ranges; no redirects |
| String hostname comparison (B4) | Lookalike host receives the key | Parsed `Origin` equality; lookalike test corpus |
| Inline secrets in `extra_headers`/`query_params` (B5) | Keys in logs, URLs, error text, artifacts | `Secret` type; env-var references only; scrub errors |
| Provider table writable by a lower-trust layer (D4) | A cloned repo/campaign redirects the key | Allowlist/deny-list both; project config cannot define providers |
| Renaming provider-owned key vars (E2) | Existing users lose auth; provider identity confusion | Classify env vars; keep `DEEPSEEK_API_KEY` as the provider key |
| Wildcard runtime egress allowlist (F4) | Unconfigured-host traffic passes the audit | One host per audit run; negative test |
| Key suffix in 401 attribution logs (B5) | Partial credential in `sampling.jsonl` | Keep the existing redaction; do not widen; scan evidence |

---

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Silent config fallback | User thinks they configured Anthropic; requests go to DeepSeek (and bill there) | Fatal/visible config error; `inspect` shows the resolved origin |
| Silent backend downgrade | Follows the shipped guide, gets 400s or wrong-host requests | Validate enum values; docs examples are tests |
| Router has no visible route | Cost surprises look like bugs | `Route` status item + `/route` + headless route field |
| Rename loses sessions/keys | User "upgrades" and starts from zero | Read-fallback for old home/dirs/session namespaces; one-time notice |
| `/route` overrides `/model` | The user's explicit switch does not stick | Pin wins; routing is opt-in and reversible |
| Cost estimate mispriced per provider | Trust in the cost figure collapses | Per-model rates; label estimates; "unpriced" instead of a wrong number |
| Key prompt/save for the wrong provider | Key stored under the wrong id or sent to the wrong host | Provider-first key entry; show the bound origin before saving |

---

## "Looks Done But Isn't" Checklist

- [ ] **Native backends:** The binary can talk to a mock Messages and a mock Responses endpoint, but has it replayed a **second turn with a tool result** and a **parallel tool-call** response? Verify both raw SSE fixtures and a loop of 3+ turns.
- [ ] **Reasoning replay:** A Messages thinking block with a signature is replayed byte-identically; a Responses reasoning item with `encrypted_content` is replayed in a stateless request; a DeepSeek `reasoning_content` backfill still happens. Verify each with a canary field.
- [ ] **Token accounting:** For a cache-heavy Anthropic response, `prompt_tokens` equals input + cache creation + cache read; the TUI cache rate and headless usage agree. Verify with a fixture whose numbers are known by hand.
- [ ] **Key binding:** A two-provider config with distinct canary keys sends each key only to its own mock; a third mock receives zero requests. Verify headers, not just statuses.
- [ ] **Redirect/SSRF:** A provider that returns 301 to a canary host produces an error, not a second request; a base URL resolving to `127.0.0.1`/`169.254.169.254`/`198.18.0.1` is refused. Verify the canary log is empty.
- [ ] **Registry fail-closed:** A provider with a misspelled `base_url` or no `base_url` does not resolve to `api.deepseek.com`; `inspect` names the error. Verify no request is made.
- [ ] **Routing:** A session pin survives a routed turn and a resume; a tool loop never switches models mid-loop; cost is priced per model from `UsageLedger.by_model`. Verify with a mixed Flash/Pro session.
- [ ] **Headless parity:** `--output-format json` and the TUI report the same served model, usage, and estimate for the same routed turn. Verify equality, not approximate.
- [ ] **Rename:** `open-build --version`, `--help`, completions, error text, and a keyless headless run contain no `deepseek-build`/`DEEPSEEK_BUILD` (except deliberate migration notices); the branding gate's legacy-token list was updated. Verify the gate fails if you reintroduce an old token.
- [ ] **State compatibility:** A v0.1.0 session under `~/.deepseek-build` loads and replays; a `.deepseek/` project works with no `.ob/`; `.ob` wins when both exist; a `DEEPSEEK_API_KEY` still authenticates DeepSeek. Verify with fixtures, not a live key.
- [ ] **Release:** The workflow's `--version` grep, tarball names, `SHA256SUMS` patterns, `install.sh`/`install.ps1`, Homebrew formula, and container entrypoint all use the new name consistently; `scripts/test-install.sh` passes against a fake new-name release. Verify the old installer still installs old releases.
- [ ] **Gates:** `check-egress.sh --strict` exits 0; `key-leak-check.sh --scan` is green over new evidence; the full count-asserted gate is green with refreshed expected counts. Verify by running them, never by inference.

---

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| Key sent to the wrong host (B1/B2/B4) | HIGH | Rotate the key immediately; audit provider logs; add the missing binding test; scan local artifacts; treat the key as compromised by policy |
| Reasoning replay breaks loops (A1) | MEDIUM | Disable the new backend/route; restore the last-working session path; add a sequence-converter test from the failing transcript; do not patch by fabricating signatures |
| Token accounting wrong (A5) | MEDIUM | Re-price from raw provider usage; fix the mapping invariant test; re-run compaction thresholds on affected sessions; mark prior estimates as understated |
| Router cost regression (C1/C4) | MEDIUM | Set policy to `Off`; restore the pin; re-run the eval baseline; keep the router off by default until measured |
| Bad registry config (D1/D2) | LOW–MEDIUM | `inspect` the resolved provider; fix the typo; add a migration test; no data loss if the request failed fast |
| Partial rename (E1) | MEDIUM | Re-run the branding gate with updated legacy tokens; grep user-visible surfaces; do not rewrite historical evidence; ship a corrective release |
| Session/home migration loss (E3) | MEDIUM–HIGH | Restore from the old home (read-only), copy credentials with 0600, add read aliases for the old namespace; never delete the old home until verified |
| Release pipeline name mismatch (E4) | MEDIUM | Re-tag after fixing workflow/installer in lockstep; test with a throwaway tag; do not move published tags |
| Test-gate count mismatch (F3) | LOW | Refresh expected counts on a green run with `--refresh-expected`; do not hand-edit |
| Fixture shape drift (F1) | MEDIUM | Replace typed fixtures with raw provider bytes; add the failing case to the corpus; re-run the live smoke only when needed |

---

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| A1 reasoning replay | P2 | Golden trajectory test + second-turn replay per backend |
| A2 tool-call identity | P2 | Parallel-call raw fixtures; N calls → N results |
| A3 stop/truncation | P2 | Table-driven stop values incl. incomplete-with-tool-call |
| A4 SSE framing | P2 | Raw byte fixtures + byte-boundary split property test |
| A5 token accounting | P2/P3 | Invariant test on known numbers; TUI/JSON equality |
| A6 request conformance | P2 | Docs-derived request-byte tests |
| B1 global key fallback | P1 | Two-provider canary headers test |
| B2 redirects | P1 | 301/302/307/308 canary test |
| B3 SSRF/rebinding | P1 | Address-class corpus + rebinding resolver test |
| B4 hostname comparison | P1 | Lookalike host table test |
| B5 key side channels | P1/P5 | Extended key-leak scan (fail closed) |
| B6 credential reuse/precedence | P1 | Env/saved/model precedence matrix |
| C1 cost regression | P3 | Eval harness before/after; cache-rate assertion |
| C2 pin/resume | P3 | Pin → route → resume test |
| C3 cross-provider route | P3 | Route target carries origin/key/window; tool-loop pin test |
| C4 per-model cost | P3 | Mixed-model ledger cost test vs hand math |
| C5 routing paths | P3 | Headless/resume/compaction/subagent tests |
| D1 typo fail-closed | P1 | Misspelled provider produces no request |
| D2 migration/precedence | P1 | Old config fixtures resolve identically |
| D3 invalid backend | P1/P2 | Docs examples parse; invalid value is fatal |
| D4 trust boundary | P1 | Campaign/env/project cannot add/redirect a provider |
| E1 partial rename | P4 | Branding gate with new legacy tokens |
| E2 env classification | P4 | `DEEPSEEK_API_KEY` still authenticates; old product vars read |
| E3 state migration | P4 | Old session/home/project fixtures load |
| E4 release coupling | P4 | Fake-release install test + workflow dry run |
| E5 GROK_* rename | P4 | Old names gone from product code; release still builds |
| E6 docs/evidence/repo | P4 | Docs examples test; evidence allowlist |
| F1 fixture shape | P2 | Raw-byte fixtures, adversarial corpus |
| F2 ambient keys/leak | P2/P5 | Gate unsets all provider keys; leak scan green |
| F3 count gate | P2/P3/P5 | `--refresh-expected` on green; arithmetic assertion |
| F4 egress widening | P1/P5 | Per-provider audit; unconfigured-host negative test |
| F5 live smoke cost/keys | P5 | Opt-in, canary, normalized evidence scan |
| M1 id ambiguity | P1/P3 | Same-id-two-provider test |
| M2 credential lifecycle | P1 | Rename/delete/reconfirm tests |
| M3 route visibility | P3 | `Route` item + `/route` + headless field |
| M4 config docs | P1/P2/P5 | `config_docs` + example-parse test |
| m1 base URL/path | P2 | Copied-URL forms test |
| m2 determinism | P2/P5 | Committed repetition for any determinism claim |

---

## Sources

**Official provider documentation (MEDIUM confidence per the seam's verified-web tier; primary docs fetched 2026-12-11):**
- Anthropic, "Streaming messages" — event flow, `content_block_delta` types, `input_json_delta`, `signature_delta`, cumulative `message_delta` usage: <https://platform.claude.com/docs/en/build-with-claude/streaming>
- Anthropic, "Prompt caching" — `cache_control` breakpoints, `cache_creation_input_tokens` vs `cache_read_input_tokens`, the total-input formula, invalidation rules: <https://platform.claude.com/docs/en/build-with-claude/prompt-caching>
- Anthropic, "Extended thinking" — thinking blocks, signatures, model-generation differences, cache invalidation on thinking changes: <https://platform.claude.com/docs/en/build-with-claude/extended-thinking>
- Anthropic, "Handle tool calls" — `tool_use`/`tool_result` ordering, `tool_use_id`, `is_error`: <https://platform.claude.com/docs/en/agents-and-tools/tool-use/handle-tool-calls>
- Anthropic, API errors — 529 `overloaded_error`, error envelope shape: <https://platform.claude.com/docs/en/api/errors>
- OpenAI, "Responses streaming events" — `response.output_item.added/done`, `encrypted_content` completeness, `response.completed`: <https://developers.openai.com/api/reference/resources/responses/streaming-events>
- OpenAI, "Create a model response" — `function_call`/`function_call_output`, `call_id`, `incomplete_details`, `parallel_tool_calls`, `max_output_tokens`: <https://developers.openai.com/api/reference/cli/resources/responses/methods/create>
- OpenAI, Chat Completions reference — `finish_reason`, `stream_options.include_usage`, usage details: <https://developers.openai.com/api/reference/resources/chat.md>
- Microsoft Foundry, "Using the Azure OpenAI Responses API" — stateless `store:false` + `reasoning.encrypted_content` replay rules: <https://learn.microsoft.com/azure/foundry/openai/how-to/responses>

**Community failure reports (LOW–MEDIUM confidence; independently corroborated but not reproducible here):**
- AutoGPT issue #13437 / PR #13438 — `404 Item with id 'rs_…' not found` when `store=false` without `include: ["reasoning.encrypted_content"]`; fix inlines encrypted reasoning: <https://github.com/Significant-Gravitas/AutoGPT/issues/13437>
- `llm-stream-check` (PyPI) — 16 of 21 OpenAI-compatible parsers lost data on a parallel-tool-call response; merged calls, wrong tool-call ids, lost usage: <https://pypi.org/project/llm-stream-check/>
- Kiln "Reasoning replay by provider" — `reasoning_details` nesting/drops through LiteLLM/OpenRouter; per-host replay requirements (DeepSeek `reasoning_content`, OpenRouter `reasoning_details`, Anthropic `thinking_blocks`, Gemini thought signatures): <https://github.com/kiln-ai/kiln/blob/efd5722b816172c1dfa4fac20deb9b92caab0269/specs/research/openai-responses-api/reasoning-replay-by-provider.md>
- LiteLLM release notes / PR #51133 — replay/tool-call/usage fixes across providers: <https://docs.litellm.ai/release_notes/v1.114.0rc1/v1-114-0-rc-1>
- FailureAtlas (arXiv 2607.17525) — taxonomy of multi-provider serving failures, including silent streaming index collisions and history loss: <https://export.arxiv.org/pdf/2607.17525>
- Strands Agents harness issues #5740 / PR #5749 — Responses API can emit a `function_call` then mark the response incomplete by `max_output_tokens`; adapters executed truncated calls: <https://github.com/strands-agents/harness-sdk/issues/5740>

**SSRF / credential-binding guidance (MEDIUM confidence; multiple independent sources agree):**
- `safeguard.sh`, "SSRF Prevention in Go" — connect-time IP validation, IP pinning, redirect caps, IPv4-mapped IPv6: <https://safeguard.sh/resources/blog/ssrf-prevention-in-go>
- `httpguard` — refuses redirects, drops auth on downgrade, pins validated IPs: <https://pkg.go.dev/github.com/deepnoodle-ai/wonton@v0.14.2/httpguard>
- `safehttp` — HTTPS-only, exact origin policy, per-redirect revalidation: <https://pkg.go.dev/github.com/ayuhito/safehttp>
- `urlps`/`urlpolice` — parse-time vs connect-time checks, DNS rebinding, credential leakage detection: <https://pypi.org/project/urlps/>, <https://pypi.org/project/urlpolice/>
- CVE-2026-149996 (Postiz) — URL checked before fetch, redirects re-resolved DNS, metadata service reached: <https://vuldb.com/cve/CVE-2026-149996>
- CVE-2026-77775 (Headroom review) — caller-supplied base URL forwarded the caller's bearer to an attacker host: <https://app.devin.ai/review/headroomlabs-ai/headroom/pull/3895>

**Codebase evidence (HIGH confidence; read from the tree at `open-build`):**
- `crates/codegen/xai-grok-sampling-types/src/types.rs` — single-variant `ApiBackend`, `SamplingConfig` fields.
- `crates/codegen/xai-grok-sampling-types/src/conversation.rs` — `ConversationItem`, `TokenUsage` invariants, `StopReason`, `repair_dangling_tool_calls`.
- `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs` — DeepSeek `reasoning_content` backfill and item-by-item conversion.
- `crates/codegen/xai-grok-sampler/src/` — `SamplerConfig`, `SamplingClient`, `EndpointTemplate`, `model_routing.rs`, `stream/chat_completions.rs`, `events.rs` (leftover Messages events).
- `crates/codegen/xai-grok-shell/src/agent/config.rs` — `resolve_credentials`, `session_bearer_unsafe`, `ModelEntryConfig`, `ModelProviderConfig` use.
- `crates/codegen/xai-grok-shell/src/agent/model_providers.rs` and `config_model_override_parse.rs` — lenient provider/model parsing.
- `crates/codegen/xai-grok-shell-base/src/util/mod.rs` — `is_xai_api_url`, `is_xai_api_bearer_url`, hardcoded `api.deepseek.com`.
- `crates/codegen/xai-grok-login/src/` — `auth_method.rs` key precedence; `backend/grok.rs` `may_receive_session`; `credentials_store.rs`.
- `crates/codegen/xai-grok-sampler/src/shared_http.rs` and `shared_http/mtls.rs` — shared client vs mTLS redirect policy.
- `reqwest-0.12.24/src/redirect.rs` (local registry source) — `remove_sensitive_headers` strips only Authorization/Cookie/Proxy-Authorization/WWW-Authenticate, host+port comparison only.
- `crates/codegen/xai-grok-status-line/src/pricing.rs` — DeepSeek-only table and unknown-model fallback.
- `crates/codegen/xai-chat-state/src/usage.rs` — `UsageLedger.by_model` exists.
- `crates/codegen/xai-grok-pager/src/headless/reducer/messages/usage.rs` — per-session-model cost projection.
- `crates/codegen/xai-grok-config/src/config_override.rs` and `env_overlay.rs` — campaign strip keys and overlay allowlist.
- `crates/codegen/xai-grok-brand/src/lib.rs` — brand constants.
- `crates/codegen/xai-grok-pager-bin/tests/branding_surface.rs` — `LEGACY_TOKENS = ["grok", "xai", "x.ai"]`.
- `crates/codegen/xai-grok-shell/src/session/storage/mod.rs` — persisted `XAI_SESSION_UPDATE_METHOD`.
- `.github/workflows/release.yml`, `install.sh`, `install.ps1`, `scripts/test-install.sh` — name coupling.
- `scripts/check-egress.sh`, `scripts/egress-check.sh`, `scripts/sandbox-run.sh`, `scripts/test-gate.sh`, `scripts/test-gate.expected`, `scripts/key-leak-check.sh`.
- `KNOWN-ISSUES.md` — ambient-key test failures, key printed in an assertion, key-leak-check fail-open default mode, LD_PRELOAD limits, MCP OAuth URL logging.
- `.planning/PROJECT.md`, `DECISIONS.md`, `AGENTS.md` §8, `.planning/codebase/CONCERNS.md` — invariants and known gaps.

---

*Pitfalls research for: v0.2.0 Open Build — multi-provider backends, provider registry, key-to-host binding, automatic routing, product rename*
*Researched: 2026-12-11*
