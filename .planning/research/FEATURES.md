# Feature Research

**Domain:** Multi-provider AI coding agents (full-screen TUI plus headless), for the v0.2.0
Open Build milestone
**Researched:** 2026-12-11
**Confidence:** HIGH for documented behavior of Claude Code, OpenAI Codex CLI, aider, opencode,
Cline and Gemini CLI; MEDIUM for Charm Crush and for version-sensitive CLI details. Every external
claim is sourced at the bottom; cells that rest on third-party or version-sensitive material are
marked `(M)`.

## Scope and method

This is not a greenfield feature survey. The product already ships the fullscreen TUI, headless
`plain`/`json`/streaming output, tool use, permission modes, sandbox, MCP, plan mode, session
resume, compaction, `/model`, `/effort`, `/theme`, the status line and the eval harness
(`.planning/PROJECT.md` Validated). Re-researching those would be wrong.

The milestone question is narrower: **for the five new surfaces — a provider registry,
bring-your-own keys, native Anthropic Messages and OpenAI Responses backends, key-to-host binding,
and automatic model routing with per-model cost — what does "good" look like, what do the seven
closest products do, and what must be built versus deliberately refused?**

The rename to `open-build` is treated as a user-facing feature too, because a rename that loses
the saved key, the sessions or the install path is a defect, not branding.

Method: official product documentation and current configuration references where they exist
(Claude Code, Codex, Gemini CLI, opencode, aider, Cline), README/release material for Crush, and
grounding in this repository's actual config- and sampler-layer code. Registry name availability
was checked directly against npm and crates.io on 2026-12-11. No year was injected into search
queries; version-sensitive details were checked against the most current source available and are
flagged when sources disagree.

Deliberately out of scope here: re-litigating the existing features; proposing telemetry, upload,
price scraping or any new outbound destination; renaming `xai-grok-*` crate/package names (D2); a
hosted proxy or account system.

---

## What the market does (behavior matrices)

### Matrix 1 — Defining a provider and bringing a key

| Dimension | Claude Code | OpenAI Codex CLI | aider | opencode | Cline | Charm Crush | Gemini CLI |
|---|---|---|---|---|---|---|---|
| Custom provider definition | No registry. Base URL via `ANTHROPIC_BASE_URL` (plus Bedrock/Vertex/Foundry variants) and key via env/`apiKeyHelper`; one provider per process. | `[model_providers.<id>]`: `name`, `base_url`, `env_key`, `wire_api`, headers, query params, retries, command-backed `auth`. Built-ins: `openai`, `ollama`, `lmstudio`, `amazon-bedrock`, `gcp`. | LiteLLM model namespace (`provider/model`), `--openai-api-base` + `--openai-api-key`, `.aider.conf.yml`, `.env`; metadata files for unknown models. | `providers` JSON: provider id, runtime package (`@ai-sdk/...` or custom), `settings.baseURL`, `env` credential names, `models` map with `cost` and `limit`; `/connect` or `opencode auth login`. | Provider dropdown with 20+ providers plus an "OpenAI Compatible" entry (base URL, key, model ID, local context/cost metadata). Plan and Act can use different provider/model pairs. | `providers` JSON: provider `type` is the wire protocol (`responses`, `completions`, `messages`, plus local/auto types), `base_url`, `api_key` with `$VAR`/`$(command)` expansion, `models` array with prices. Interactive key paste in the model picker. | No arbitrary provider support. Gemini API key, Google OAuth, or Vertex AI only; `GOOGLE_GEMINI_BASE_URL`/`GOOGLE_VERTEX_BASE_URL` must still speak the native Gemini/Vertex protocol. An OpenAI-compatible endpoint is an open feature request. |
| Protocol selection | Anthropic Messages only (or vendor-native Bedrock/Vertex/Foundry formats). | `wire_api` is now Responses-only in the current reference; older builds accepted `chat`. | Delegated to LiteLLM per provider. | Chosen by the provider runtime package (`@ai-sdk/openai-compatible` vs `@ai-sdk/openai` etc.). | Chosen by the provider integration. | Explicit per provider: `responses`, `completions`, `messages` (legacy `openai`/`openai-compat`/`anthropic` migrated). | Native Gemini/Vertex protocol only. |
| Per-provider model list | Fixed aliases (`opus`, `sonnet`, `haiku`, `opusplan`, `default`, `best`, `fable`) plus full model names; `ANTHROPIC_CUSTOM_MODEL_OPTION` can add one gateway model to the picker. | `model` + `model_provider`; `model_catalog_url`/`model_catalog_json` for a Codex-native catalog; `--oss` selects Ollama/LM Studio. | LiteLLM registry plus `.aider.model.metadata.json` (context + per-token prices) and `.aider.model.settings.yml` (edit format, params). | `models` map under each provider; IDs and display names; `limit.context`/`limit.output`; `cost` per million tokens. | Model picker per provider; context window, max output and pricing entered locally for custom models. | `models` array: `id`, `name`, context window, max tokens, reasoning/attachment flags, per-million prices (including cache rates). | Fixed set plus aliases (`auto`, `pro`, `flash`, `flash-lite`); availability varies by auth tier. |
| Where keys are stored | macOS Keychain; Linux/Windows `~/.claude/.credentials.json` (0600/ACL), env vars, or `apiKeyHelper`; `ANTHROPIC_API_KEY` vs `ANTHROPIC_AUTH_TOKEN` choose `X-Api-Key` vs Bearer. | `~/.codex/auth.json`, plaintext by default with 0600; `cli_auth_credentials_store = file/keyring/auto/ephemeral`; `env_key` names an env var per provider. | Env or `.env`; `.aider.conf.yml` can hold OpenAI/Anthropic keys, other providers' keys belong in `.env`; no OS keyring. | `~/.local/share/opencode/auth.json` (0600, plaintext), or provider `env` names; `/connect` and `opencode auth login/list/logout`. | VS Code `SecretStorage`/credential store; non-secret provider settings in global/workspace state; CLI `cline auth -p ... -k ...`. | Env vars, `$VAR`/`$(command)` expansion in config, or a key pasted into the TUI; no documented OS keyring. | `GEMINI_API_KEY`/`GOOGLE_API_KEY`, `.env` files, or OAuth cached in the OS keychain (keytar) with an encrypted-file fallback; ADC for Vertex. |
| Key scoped to a host | No explicit binding. The key is attached to whatever `ANTHROPIC_BASE_URL`/provider endpoint is configured. | Mostly implicit: the key and `base_url` live in the same provider entry. A partial explicit check exists for gateway OAuth reuse only when scheme/host/port match `base_url`. | Implicit: provider env var plus a configurable base URL; no enforcement. | Implicit: provider `settings.baseURL` and credential are one entry; no enforcement. | Documented as "sent only to the selected provider"; no explicit host-binding check. | Implicit: `base_url` and `api_key` are one provider entry; no enforcement. | Implicit: the key only works against Gemini/Vertex; no general custom-host binding check. |
| Keys in project-local config | No (user-level settings/env). | Project `.codex/config.toml` is loaded only for a trusted project, and project-local values are ignored for provider/auth keys. | No (user/repo config holds no vault). | Project `opencode.json` can hold `settings.apiKey`, but docs prefer env references; no enforcement. | Workspace settings hold non-secrets; secrets live in SecretStorage. | Project `crush.json` can hold `$VAR` references; a literal key would be in the repo. | No project-local key store. |

**Read of matrix 1.** A config-defined provider registry is now table stakes in the open-agent
category: Codex, aider, opencode, Cline and Crush all have one; Claude Code and Gemini CLI do not,
and both are the most vendor-coupled members of the set. Two patterns recur: a provider entry owns
its protocol, endpoint, key source and model list; and model identity is `provider/model` at every
surface. Key storage is inconsistent across the market, and host binding is effectively absent
except for narrow vendor checks.

### Matrix 2 — Switching models and providers

| Dimension | Claude Code | OpenAI Codex CLI | aider | opencode | Cline | Charm Crush | Gemini CLI |
|---|---|---|---|---|---|---|---|
| Mid-session model switch | `/model` picker or `/model <alias-or-name>`; Enter persists as the new-session default, `s` switches the session only; in `-p` it applies to the current session only. | `/model` picker switches model within the current provider without restart. | `/model`, `/weak-model`, `/editor-model`; each rebuilds the Coder. | `/models` or `/model`; per-agent models; session model stored separately from the agent choice. | Model picker can change provider/model mid-task; Plan and Act models are separate. | `ctrl+m` model picker (docs also show `ctrl+l` in older versions), context preserved; v0.103 can change model and effort mid-run. | `/model`; `-m`/`--model` at startup. Default is `auto`. |
| Cross-provider switch mid-session | Not supported: the provider is fixed by env at launch; `/model` only selects models under it. | Not native: provider is selected by config/profile at launch; cross-provider work needs a restart or a third-party config rewriter, and can break stored `encrypted_content` reasoning. | Yes in practice: `/model` with a different LiteLLM provider prefix, provided the key is configured. | Yes when the provider is configured and authenticated; model IDs are `provider/model`. | Yes via the provider/model picker. | Yes: the picker lists all configured providers; context is preserved. | No: only Gemini/Vertex models. |
| Default vs pin semantics | Explicit and well designed: Enter = new-session default, `s` = session only. Precedence is documented (session `/model` > `--model` > env > settings > default). | Profile = startup default; `/model` = session-scoped. | `--model`/config = default; `/model` = session switch; no pin terminology. | Config `model` = default; session choice stored per session. | Global setting vs per-task choice. | Picker choice is session-scoped; config is the default. | `--model` > `GEMINI_MODEL` > settings `model.name` > default `auto`. |
| Headless model selection | `claude -p --model <alias-or-name>`; `/model` inside a print session applies to that session only. | `codex exec --model <name>`, `--profile <name>` / `-c key=value`; provider from config. | `--model` (and role models) at launch; `--message` for non-interactive runs. | `opencode run -m provider/model "prompt"`. | `cline -y -m <model>` and provider flags; exact flag names drift between CLI 2.x and 3.x `(M)`. | `crush run -m provider/model "prompt"`. | `-m <alias-or-model>` or `GEMINI_MODEL`. |
| Headless structured output | `--output-format json` result carries `total_cost_usd`, `usage`, and a `modelUsage` map with per-model `costUSD`; `stream-json` restates cumulative totals. | `codex exec --json` emits a JSONL event stream (thread/turn/item events); `-o` writes the final message. No cost field. | Message/session cost is printed in the human output; no first-class JSON contract. | `opencode run --json` is attested in community docs; official docs are thinner; `opencode serve`/ACP provide structured access `(M)`. | `--json` NDJSON output; usage/cost events in the SDK. | `crush run` is non-interactive; structured output is not a documented first-class surface `(M)`. | `-p` plus JSON output with a `stats` block of token details; no dollar cost. |

**Read of matrix 2.** Mid-session switching within one provider is universal. Seamless
cross-provider switching is not: aider/opencode/Cline/Crush can do it in their pickers, Claude Code
cannot, and Codex requires a restart or external rewriting. The market also shows the two
failure modes the milestone must avoid: losing the distinction between "switch this session" and
"change my default", and carrying provider-specific reasoning state across a provider change.

### Matrix 3 — Automatic routing and cost

| Dimension | Claude Code | OpenAI Codex CLI | aider | opencode | Cline | Charm Crush | Gemini CLI |
|---|---|---|---|---|---|---|---|
| Automatic model routing | No complexity router. `opusplan` switches Opus→Sonnet by mode (plan vs execute); `--fallback-model`/`fallbackModel` is availability fallback, one turn at a time; safety classifiers can move a session to a fallback model; subagents can pin their own model. | None. Profiles and manual `/model`; reasoning effort is per model. | Task-role routing: main model, weak model (commit messages/summaries), editor model in architect mode. Not complexity-based. | Task-role routing: per-agent models (plan/build/subagents); subagents inherit unless configured. Not complexity-based. | Plan/Act modes can use different models; no complexity router. | None. Manual picker only. | Yes, on by default: `auto` routes between Pro and Flash using a per-turn classifier, with sequence stickiness and fallback chains `(M)`. |
| Routing signals | Mode (plan vs execute), overload/server errors, safety classification, subagent role. | None. | Task role (chat/edit/commit/summarize), architect mode. | Agent role. | Mode (Plan/Act). | None. | Classifier judgment of the prompt, approval mode, explicit override, fallback/default; utility calls use a silent cheap-model chain `(M)`. |
| What the user sees | The session model in the status line; an `opusplan` switch is visible as the model changes. The fallback chain is not shown at startup and `/status` does not display it. | The selected model. | Per-message token/cost lines and the active model in the prompt. | Selected model and per-message cost; per-agent model visible in agent config. | Selected model/provider; per-task tokens and cost. | Model and session cost in the status bar/sidebar, estimated figures prefixed `~`. | Footer shows only `auto`, not the actual routed model; `/stats model` aggregates requests/tokens per model after the fact. |
| How routing is disabled or pinned | `/model` pins the session; `--model` pins startup; `opusplan` is itself a choice; fallback runs only on error. | N/A. | `/model` changes the main model; role models pinned separately. | Per-agent model; session model choice. | Mode-specific model choice. | Picker choice. | `--model`/`-m` or `GEMINI_MODEL` pins a model and bypasses the classifier (a fixed bug: the classifier used to run anyway and burn quota). |
| Dollar cost display | Yes: `/usage` (aliases `/cost`, `/stats`) shows a locally estimated session cost and per-model token breakdown; headless JSON carries `total_cost_usd` and `modelUsage.costUSD` with a `costBasis` of `list`, `managed` or `unknown`. | No general dollar cost. `/status` shows token/context usage; Business/Enterprise may show estimated thread credits/optional USD `(M)`. | Yes: `Cost: $x message, $y session` in the output; warns when a model's pricing is unknown; per-model metadata can supply prices. | Yes: per-message/session cost from model metadata (models.dev), `opencode stats` with per-model totals. | Yes: per-task token/cost accounting from local price metadata; SDK usage events. | Yes: session-cumulative cost in the status bar/sidebar, based on configured per-model prices; `~` marks an estimate while streaming. | No dollar cost. `/stats` and `/stats model` show tokens, cache savings, latency and quota; no price computation in core. |
| Per-model breakdown | Yes: `modelUsage` map in headless JSON; `/usage` has a "Usage by model" block. | Token counts only. | Per-message cost, not a per-model table. | `opencode stats --models`. | Per-task total, not a per-model table. | One session total; prices come from the per-model config. | `/stats model` request/token bars, quota shared across model families; not per-request. |

**Read of matrix 3.** Automatic routing exists in one mainstream CLI (Gemini CLI) and it is the
cautionary tale: the actual model is hidden behind `auto`, the classifier consumes quota, and an
explicit pin has to suppress it. Task-role routing (aider, opencode, Cline, Claude Code subagents)
is accepted and cheap because the role is known before the call. Complexity routing is rare and
must be visible and explainable to be trusted. Dollar cost is not universal (Codex and Gemini CLI
have none), and per-model cost is even rarer (Claude Code's headless `modelUsage` is the best
public contract). This is where open-build can lead.

---

## Feature Landscape

### Table Stakes (users of an "open" multi-provider agent expect these)

| # | Feature | Why expected | Complexity | Notes / current state / dependencies |
|---|---|---|---|---|
| T1 | **Provider registry entry**: id, display name, wire protocol, base URL, credential source, model list | This is the category's defining capability. Codex, aider, opencode, Cline and Crush all have it; Claude Code and Gemini CLI do not. | MEDIUM | The config scaffolding already exists: `[model_providers.<id>]` (`ModelProviderConfig`) with `base_url`, `api_base_url`, `env_key`, `api_key`, `api_backend`, headers, query params, `auth_provider`/`auth`, context windows and request cap; `[model.<id>]` entries reference it via `model_provider` and inherit defaults (`model_providers.rs:11-28`, `config.rs:3100-3140`, `:2454-2563`). Missing: a provider-level `models` list so adding five models is not five `[model.*]` tables, and provider-qualified identity everywhere. |
| T2 | **Provider-qualified model identity** (`provider/model`) in config, `/model`, `--model`, sessions, status line and JSON | Once there are two providers, a bare model name is ambiguous. Codex pairs `model`/`model_provider`; opencode/aider/Crush use `provider/model`; Cline's picker is provider-scoped. | MEDIUM-HIGH | Existing model keys can be arbitrary strings, but `/model` resolves exact display names/ids and treats the rest as window/effort tokens (`model.rs:65-115`). Names containing `/` and display names containing spaces must keep working. Decide the canonical form and echo it in every surface. |
| T3 | **Per-provider credential resolution and secure storage** | Users bring one key per provider and expect them to coexist; a single global key cannot express BYOK. Codex uses `env_key` per provider; opencode has provider `env` lists and `/connect`; Crush uses `$VAR`; aider maps provider env vars. | MEDIUM | `credentials.json` already stores an `api_keys` map keyed by provider id (`"deepseek"` today) and refuses group/other-readable files (`credentials_store.rs:17-25`, `:60-80`). Extend to provider ids and host metadata; keep env > saved-file precedence; add a keychain option or document file-only honestly. Never expose values in logs, sessions, JSON or panic text. |
| T4 | **Key-to-host binding**: a credential is only presented to the host it belongs to | The product's core value is zero traffic to unconfigured hosts. The current fallback is unsafe: `resolve_credentials` sends the global `DEEPSEEK_API_KEY` to *any* model's `base_url` (`config.rs:3959-3964`). Market reality: no mainstream tool enforces this; that makes it a differentiator *and* a non-negotiable for this product. | MEDIUM-HIGH | Bind at provider creation: key id → exact scheme/host/port. Enforce at credential resolution and again in the sampler client (defense in depth). Reuse the existing exact-host helper pattern (`is_xai_api_bearer_url`, `shell-base/src/util/mod.rs:97-124`) and `may_receive_session`; reject lookalike suffixes, path tricks, IP literals and non-HTTPS for remote hosts. On a base-URL host change, refuse to send and require explicit rebinding. |
| T5 | **Native Anthropic Messages backend** with tools, streaming, thinking and cache usage | Users choosing Anthropic expect Anthropic semantics, not an OpenAI-compatible shim: `tool_use`/`tool_result` blocks, top-level `system`, required `max_tokens`, `thinking` blocks and signatures, cache-read/cache-write usage. | HIGH | `ApiBackend` has exactly one variant (`sampling-types/src/types.rs:1142-1182`); the sampler matches it in two places (`request_task.rs:540`, `client.rs:1252`). Requires request mapping, SSE event decoding, tool-call mapping, stop-reason mapping, usage/cache mapping, error mapping and wiremock coverage. Reverses D5 for this milestone; update `DECISIONS.md`. |
| T6 | **Native OpenAI Responses backend** with tools, streaming, reasoning round-trip and usage | Codex itself is Responses-only; a provider-agnostic agent that cannot speak it cannot serve OpenAI or Responses-compatible gateways natively. | HIGH | Responses uses an `input` item array, `function_call`/`function_call_output`, reasoning items, `instructions`, `max_output_tokens`, SSE event types and `response.completed` usage. Reasoning items may carry provider-specific encrypted content that must round-trip to the same provider; do not replay it to another provider. `store: false` plus `include: reasoning.encrypted_content` is the privacy-preserving shape to evaluate. |
| T7 | **Protocol selection per provider with a clear mismatch error** | A base URL and a protocol are two different facts; Crush makes `type` explicit and Codex has `wire_api`. Pointing Messages at a Chat Completions host must fail with an actionable error, not a 404/400 soup. | LOW-MEDIUM | `api_backend` already exists per model/provider; add variants and validate against the provider type at config load. The UI should say "provider X speaks Chat Completions; model Y is configured as Messages". |
| T8 | **Mid-session model switch within the current provider** | Universal: `/model` in Claude Code, Codex, aider, opencode, Cline, Crush and Gemini CLI. | LOW (exists) | Existing `/model` works. Preserve it while adding provider-qualified IDs; test that a switch keeps the session, tools and system prompt coherent. |
| T9 | **Headless provider/model selection** | Scripts must choose any configured provider without a TUI. Codex `exec --model`, aider `--model`, opencode `run -m provider/model`, Crush `run -m`, Cline `-m`, Claude `-p --model`, Gemini `-m`. | LOW-MEDIUM | `HeadlessOptions.model: Option<String>` already exists (`headless.rs:62-66`). Accept `provider/model`, and add an explicit `--provider` only if ambiguity remains. Echo provider and model in the JSON result. |
| T10 | **Routing off by default; explicit `/route` plus a session pin** | A router the user did not ask for is a trust failure. Gemini CLI's default-on `auto` is the counterexample; Claude Code's session-vs-default distinction is the good UX. | MEDIUM-HIGH | `ModelRoutingPolicy` defaults `Off` (`model_routing.rs:22-34`); `resolve_route` honors `manual_override` first (`:186-202`); but `sampling_config_for_model` still passes `model_routing: Default::default()` (`config.rs:4328`) and no `/route` command exists. Decide: bare `/model <x>` = session pin or new-session default? Today bare `/model` calls `SetDefaultModel` while the window/effort form calls `SwitchModel` (`model.rs`), which is exactly the ambiguity to remove. |
| T11 | **Routed model visible per turn** | Cost control must be visible; a silent router is rejected by `PROJECT.md` Key Decisions. Gemini CLI shows only `auto`; that is the anti-pattern. | MEDIUM | Add a `Route` status-line item carrying provider + model + effort + why. The status-line context is additive and does not bump `schema_version`; the segment exists only as a TODO in the prior tree. Also surface the route in the turn log so a non-status-line user still sees it. |
| T12 | **One routing decision per turn, stable across sampler rounds** | A turn is several sampler calls. Re-routing mid-turn thrashes the prefix cache, changes tool schemas and mis-attributes cost. OpenRouter's own auto router restrains switching because it invalidates prompt cache. | LOW-MEDIUM | `classify_turn` already exists and is pure (`model_routing.rs:159-180`); resolve once at turn start and hold the route for all sampler rounds. Cache this decision with the turn, not the request. |
| T13 | **Per-model pricing configuration and honest estimates** | Multi-provider cost is meaningless without per-model rates. Crush and Cline require local prices; aider uses model metadata; opencode uses models.dev metadata; Claude Code uses a local table plus `costBasis`. | MEDIUM | Today the table is keyed by model id and *falls back to DeepSeek v4 Pro for any unknown model* (`pricing.rs:105-117`). That must not survive: an Anthropic/OpenAI model would be silently mispriced. New behaviour: exact `provider/model` lookup; `unknown`/`unpriced` state instead of a fabricated number; `estimate: true` in JSON; provider-reported cost wins when present. |
| T14 | **Headless cost contract includes provider and model** | Scripts aggregate by model and provider; Claude Code's `modelUsage` map keyed by model is the strongest precedent. | LOW-MEDIUM | `estimated_cost_usd` + `estimate: true` exist (`headless.rs:329-357`). Extend the shape (or add a sibling map) to `{provider, model, tokens, cost}` so mixed-provider sessions are attributable. Keep the existing keys stable. |
| T15 | **Rename surface: `open-build` + `ob` alias, `~/.open-build`, `OPEN_BUILD_*`, ACP `open-build/*`, project `.ob`, release assets** | A rename is only credible if every user-visible surface agrees. The prior rebrand established the pattern: all surface strings resolve through `xai-grok-brand` (`brand.rs:11-31`). | MEDIUM | `NAME`, `CONFIG_DIR_NAME`, `PROJECT_DIR_NAME`, `SYSTEM_CONFIG_DIR`, `ENV_PREFIX`, `HOME_ENV_VAR`, `HEADER_PREFIX` are one-file flips, but 787 files contain the literal `deepseek-build` and the installer/release/GHCR/Homebrew/ACP surfaces are separate. Sequence and sweep explicitly; do not rename `xai-grok-*` crates (D2). |
| T16 | **Migration/backward compatibility for the rename** | The author already has `~/.deepseek-build` config, a saved key, sessions, a project `.deepseek/` and a `dsb` alias. A rename that drops them is a data-loss defect. | MEDIUM | Read old config home, project dirs and `DEEPSEEK_BUILD_*` env vars at lower priority for at least one release; migrate `credentials.json` and sessions; create the `ob` symlink without clobbering a real file (the installer already has that rule for `dsb`); keep `dsb` as a deprecated alias for one release. |
| T17 | **Model list and picker show provider grouping, context and price** | Once multiple providers exist, a flat model list is unusable. opencode/Cline/Crush group by provider; Claude Code's picker is provider-scoped. | LOW-MEDIUM | `/model` argument items already come from the catalog; add provider grouping and the resolved price/context window. The picker must not display a model as selectable if its provider has no usable credential. |
| T18 | **Actionable provider errors** | Users will misconfigure base URLs, protocols and keys. The market's common failure is a raw 401/404. | LOW-MEDIUM | Distinguish: no credential (name the env var/provider), host-bound credential mismatch, protocol mismatch, TLS/URL error, model not in provider catalog, provider returned 401/403/429. Never echo the key. |
| T19 | **Provider keys never live in project-local config** | A repo-controlled `.ob/config.toml` must not be able to read or exfiltrate a key. Codex explicitly ignores project-local provider/auth keys; the others are weaker. | LOW-MEDIUM | Enforce at config load: project layers may select providers/models/routes but may not set `api_key`, inline tokens or credential-bearing headers. Document it. The existing config-override strip list already names `model_providers`/`auth_provider`; extend the rule to the new registry. |
| T20 | **Egress remains configured-only** | Adding providers must not add hidden destinations: no catalog discovery, price fetch, telemetry or provider-side routing by default. | MEDIUM | `check-egress.sh` must understand configured provider hosts; runtime egress must be only configured providers + MCP + opt-in `web_fetch`. Provider presets (`api.anthropic.com`, `api.openai.com`) are allowed only when selected; no background fetch. This gate is a release blocker. |

### Differentiators (where open-build can be meaningfully better)

| # | Feature | Value proposition | Complexity | Notes |
|---|---|---|---|---|
| D1 | **Enforced key-to-host binding with a visible rebind flow** | Removes the confused-deputy class of leak (a base URL changed under a key) that has produced real CVEs in other LLM clients. No mainstream coding agent enforces it today. | MEDIUM-HIGH | T4 is the mechanism; the differentiator is the UX: show key provenance (env var vs saved, host bound) without the value, refuse on mismatch with a one-command rebind, and test lookalike/path/IP/redirect cases. Market prior art exists only in security-hardened SDKs and egress-proxy designs. |
| D2 | **"Why this route?" and a route history** | Trust: the router explains itself with local evidence (tool activity, prompt length, markers, configured pair), no second inference call. Gemini CLI users have to infer routing from `/stats`; open-build can answer directly. | LOW-MEDIUM | `classify_turn` is already pure; return the matched reason alongside the route, put it in `/route status` and the turn log. This is the cheapest trust multiplier. |
| D3 | **Per-model/per-provider cost breakdown in both TUI and headless JSON** | Mixed-provider sessions are the new normal; a single session total hides which provider spent the money. Claude Code is the only compared tool with a clean per-model JSON contract; TUI parity is rare. | MEDIUM | The ledger already keeps `by_model` totals; the status-line payload does not. Extend `/usage` and the headless result; keep `estimated_cost_usd` stable and add a `modelUsage`-style map. |
| D4 | **Capability-aware routing pairs** | Routing should not send a 1M-token turn to an 8K model or a vision turn to a text-only model. The user configures a pair per provider with capability floors. | MEDIUM | Provider registry model metadata (context, tools, vision, price) is the input. Resolve the pair at turn start; if no capability-eligible route exists, keep the pinned model and say so. |
| D5 | **Interactive provider setup** (`/provider add`, masked key, test connection) | Codex and Gemini CLI are config-file-only; Crush/opencode/Cline have interactive setup. A TUI-first agent should let the user add a provider without editing TOML. | MEDIUM | Reuse the existing masked key prompt and `credentials.json` store. Test with a harmless `GET /models` or a 1-token request only after explicit confirmation, and only to the configured host. |
| D6 | **Native Responses reasoning round-trip with a cross-provider guard** | Correct OpenAI reasoning continuity without leaking provider-specific encrypted state to another provider. Codex users resort to external tools to sanitize `encrypted_content` when switching providers. | HIGH | Belongs with T6. The session must record which provider produced each reasoning item and drop (with a visible note) what cannot cross. |
| D7 | **Cost basis label** (`list`, `provider_reported`, `estimate`, `unknown`) | Claude Code's `costBasis` shows the right instinct; most tools present estimates as if they were bills. open-build can make "what this number means" explicit. | LOW | Extend the existing `estimate: true` marker with a basis enum; show it in `/usage` and JSON. |
| D8 | **Per-project provider/routing defaults in `.ob/config.toml` (selection only, no keys)** | A monorepo may want Anthropic for one package and DeepSeek for another. Project-local routing is useful; project-local secrets are not. | MEDIUM | Depends on T19 and the existing layered config. Project layer may set `default_provider`, model pair, `/route` policy and pricing overrides, never credentials. |
| D9 | **Session budget guard** (`--max-budget-usd` / per-session cap) | Claude Code's budget cap is a real cost-control feature; multi-provider spend makes it more valuable. It turns routing from a forecast into a guardrail. | MEDIUM | Local accounting from the ledger; stop before a request that would exceed the cap, not after. Count subagent/auxiliary calls. |
| D10 | **Provider health/test command** (`open-build providers test`) | Users need to distinguish "key wrong" from "model retired" from "protocol wrong" before a long task. | LOW-MEDIUM | Reuses T7/T18. Must never print the key and must only contact the configured host. |

### Anti-Features (attractive but wrong for this milestone)

| # | Anti-feature | Why it looks appealing | Why problematic | Alternative |
|---|---|---|---|---|
| A1 | **Provider-side opaque auto router as the default** (e.g. `openrouter/auto`) | One model name, "best" model per request, no user configuration. | The model changes per request, the route is hidden unless you opt into metadata, and cost/quality are unpredictable; it also hands routing to a third party, adding an outbound destination and a trust boundary. | Local, explainable routing over user-configured models (T10-T12, D2). A provider-side router can be selected as an ordinary model, never as the product's default routing mechanism. |
| A2 | **LLM-based per-turn complexity classifier** | "Smarter" routing than keyword/length heuristics. | Adds an inference call and latency to every turn, doubles the failure surface, often burns quota on the classifier itself (Gemini CLI had to fix exactly this), and makes routing unexplainable offline. | Keep the local heuristic; expose its reason (D2). Revisit only with measured evidence that it beats the heuristic. |
| A3 | **Silent cross-provider routing or fallback** | "If Anthropic is down, use OpenAI automatically." | Sends the turn (and potentially credentials) to a provider the user did not select for that turn; violates key-to-host binding and the egress premise; the prompt cache and tool schema change underneath the conversation. | Same-provider fallback only, only when explicitly configured, visibly reported (T11/T18). Cross-provider fallback is a user action. |
| A4 | **Re-routing every sampler round or mid-turn escalation** | Reacts to tool activity or failures immediately. | One turn straddles two models, thrashes the prefix cache (DeepSeek's cache hit share dominates spend), mis-attributes cost, and can split a tool-call chain across incompatible tool schemas. | One decision per turn (T12). Escalation, if ever, happens at the next turn boundary and is shown. |
| A5 | **Runtime price fetch or model-catalog scrape** | Always-fresh prices and model lists. | New outbound destination, untrusted metadata, and a new failure mode in offline/air-gapped use; forbidden by the egress invariants. | Shipped/configured price table with an explicit `unknown` state (T13); user override per provider/model. |
| A6 | **Automatic model discovery at startup as the default** | "Just ask `/models`." | Adds a network request per provider before the user does anything, trusts unauthenticated metadata, and can mislabel protocol/model IDs. Crush and opencode make discovery optional/local; Codex uses an explicit catalog URL. | Config-defined model lists by default; an explicit `providers refresh` that contacts only the configured host. |
| A7 | **Keys in project-local config or a global plaintext config** | One file, easy to copy and share. | A repository can read/exfiltrate the key; dotfile sync and backups leak it. Codex at least blocks project-local provider/auth keys. | User-level credential store with 0600 or OS keychain; project config selects providers but never stores keys (T19). |
| A8 | **Global env key attached to any base URL** | Least surprise for a single-provider tool; this is the current code path. | This is the confused deputy: set a new base URL and the DeepSeek key is sent there. Real CVEs exist for exactly this pattern. | Host-bound credentials (T4); explicit key per provider. |
| A9 | **Renaming provider credential env vars into `OPEN_BUILD_*`** | "Consistent prefix." | Breaks the ecosystem convention users already rely on (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `DEEPSEEK_API_KEY`) and makes every provider key a product-specific secret. | Product settings use `OPEN_BUILD_*`; provider credentials keep vendor names (Matrix 1). |
| A10 | **Renaming `xai-grok-*` crates or the 435 internal `GROK_*` names in this milestone** | "Finish the rename." | D2 keeps crate names; the env-name rename is 1,529 occurrences across 284 files and would churn every adapter/config crate the milestone depends on. | User-facing surface rename in this milestone (T15/T16); internal names in a separate, mechanical change. |
| A11 | **Native Gemini/Vertex, Bedrock SigV4, Azure and every other protocol now** | "Provider-agnostic means all providers." | Each protocol is a backend-sized project with its own auth, streaming, tool and usage semantics; the milestone already adds two. | Ship Chat Completions + Messages + Responses; everything else can be reached through an OpenAI-compatible gateway or added later. |
| A12 | **Showing a dollar figure as exact billing** | A precise number looks trustworthy. | Local tables are estimates and provider prices change; a wrong exact number is worse than "unknown". Codex/Gemini CLI avoid the problem by not showing dollars at all. | Label the estimate and its basis (T13, D7); provider-reported cost wins when present. |
| A13 | **A hosted proxy/gateway or account system** | Central key management, server-side routing. | Contradicts the product premise (key in an env var, no service, no account) and adds a destination and a trust boundary. | Local provider registry and local credential store. |

---

## Naming and branding expectations for `open-build`

Naming is a user-facing feature here because the binary, config home, env prefix, project directory
and ACP namespace are all moving at once.

### Name collisions and registry status

| Check | Finding | Implication |
|---|---|---|
| "Open Build Service" (OBS) | A long-standing SUSE/openSUSE project (renamed from openSUSE Build Service in 2011) that builds and distributes binary packages; official site `openbuildservice.org`, source `github.com/openSUSE/open-build-service`. | The strongest collision. The README and docs must explicitly disclaim affiliation and distinguish "a terminal coding agent" from OBS. Do not use OBS's marks or imply endorsement. |
| "OpenBuild" (Web3) | A community/education platform for Web3 developers at `openbuild.xyz`, GitHub org `openbuildxyz`. | Secondary collision in a different domain. A non-affiliation sentence and consistent `open-build` spelling (hyphen) reduce confusion. |
| npm `open-build`, `openbuild` | Both returned `404 Not found` from the npm registry on 2026-12-11. | The npm names appear available; not needed for a Rust binary, but useful if an SDK/wrapper is ever published. |
| crates.io `open-build`, `openbuild` | Both returned HTTP 404 ("does not exist") on 2026-12-11. | The crate names appear available if the project ever publishes. The binary package name and the crate name need not match. |
| `ob` short command | No documented collision found with a bare `ob` binary. Open Babel replaced `babel` with `obabel` and uses `ob*` utility names, not `ob`. | `ob` is a reasonable one-letter alias, but the installer must never clobber an existing file named `ob` (the current `dsb` symlink logic is the model). |

### Surface checklist

| Surface | Current | Target | Notes |
|---|---|---|---|
| Binary | `deepseek-build` | `open-build` | Release artifacts `open-build-<ver>-<target>.tar.gz`; `open-build --version` prints the tag. |
| Short alias | `dsb` | `ob` | Create only if no real `ob` file exists; keep `dsb` as a deprecated alias for one release. |
| Config home | `~/.deepseek-build` | `~/.open-build` | Read the old home as a fallback for one release; migrate `credentials.json` and sessions. |
| System config | `/etc/deepseek-build` | `/etc/open-build` | Lowest priority; read old path as fallback. |
| Project dir | `.deepseek` (with `.grok` fallback) | `.ob` | Read `.deepseek`/`.grok` at lower priority; never auto-write keys there. |
| Product env prefix | `DEEPSEEK_BUILD_*` | `OPEN_BUILD_*` | Accept old names for one release with a deprecation warning; `OPEN_BUILD_HOME` replaces `DEEPSEEK_BUILD_HOME`. |
| Provider credential env | `DEEPSEEK_API_KEY` / `DEEPSEEK_BUILD_API_KEY` | Keep vendor names: `DEEPSEEK_API_KEY`, `ANTHROPIC_API_KEY`, `OPENAI_API_KEY` | Do not put provider keys under the product prefix. `DEEPSEEK_BUILD_API_KEY` can be a legacy alias for the DeepSeek provider. |
| ACP namespace | `deepseek-build/*` | `open-build/*` | Update protocol metadata and clients; keep a read alias if an external client exists. |
| HTTP header prefix | `x-deepseek-build` | `x-open-build` | Update the brand constant and any recorded tests. |
| Release/install | `install.sh`, `install.ps1`, GHCR `ghcr.io/.../deepseek-build`, Homebrew tap `coruairc/deepseek-build` | Rename repositories/artifacts consistently; pin-by-digest docs updated | A rename of the GitHub repo and GHCR path breaks old install URLs; publish redirects/aliases or document the new URLs. |
| Docs/tests | README, user guide, `docs/`, `branding_surface` test, `key-leak-check.sh`, `check-egress.sh` | Sweep; keep Apache-2.0/NOTICE/THIRD-PARTY-NOTICES and upstream attribution | The `branding_surface` test should assert the new surface and the absence of the old product name in user-visible output. |

### Branding expectations of an "open build" product

- **Open means no account and no service.** The name promises bring-your-own provider and key, no
  hosted proxy, no telemetry and no hidden destination. Documentation should lead with the provider
  matrix and the key/host model, not with a vendor.
- **Provider-neutral, not vendor-neutral in the fine print.** "Open" must not imply endorsement by
  DeepSeek, Anthropic, OpenAI or openSUSE. Keep the non-affiliation line and the trademark caveat.
- **Migration is part of the brand.** A user who loses a saved key, sessions or install path because
  the name changed will not trust the new name. T16 is a branding requirement, not cleanup.
- **Do not rename the ecosystem.** Provider API keys and standard env var names stay vendor-named;
  `xai-grok-*` crate names and internal `GROK_*` env names stay out of this rename (D2; the 435-name
  internal rename is a separate requirement in this milestone).

---

## Feature Dependencies

```
T1 provider registry
    ├──requires──> T2 provider-qualified model identity
    │                  ├──requires──> T8 mid-session switch (safe with qualified IDs)
    │                  ├──requires──> T9 headless selection
    │                  └──requires──> T17 provider-grouped picker
    ├──requires──> T3 per-provider credentials
    │                  ├──requires──> T4 key-to-host binding
    │                  └──requires──> T19 no keys in project config
    ├──requires──> T7 protocol selection
    │                  ├──requires──> T5 Messages backend
    │                  └──requires──> T6 Responses backend
    └──requires──> T13 per-model pricing
                       └──requires──> T14 headless cost contract

T10 routing policy + pin
    ├──requires──> T1 (routing pairs are provider+model)
    ├──requires──> T11 routed model visible
    ├──requires──> T12 one decision per turn
    ├──requires──> T13 (price the actual routed model)
    └──conflicts──> current `/model` semantics (bare switch persists the default; a pin must not)

T15 rename
    ├──requires──> T16 migration
    └──requires──> brand constants (single-file flip) + release/installer/GHCR/Homebrew sweep

T20 egress gate ──gates──> T5/T6 (new provider hosts) and A5/A6 (no discovery/price fetch)

D1 host binding ──enhances──> T3/T4
D2 why-route ──enhances──> T10/T11
D3 per-model cost ──enhances──> T13/T14
D4 capability routing ──enhances──> T10/T12
D6 Responses reasoning guard ──requires──> T6 and a provider-aware session record
```

### Dependency notes

- **T1 → T2 is the vertical slice.** A registry that cannot be referenced as
  `provider/model` in `/model`, `--model`, sessions and JSON is not usable. Ship the identity
  scheme with the registry.
- **T3 + T4 must land before any cross-provider routing.** Routing a turn to a provider whose key
  is not host-bound turns a cost feature into a credential-exfiltration surface.
- **T5/T6 are backend-sized.** They depend on T7 but not on routing; they can proceed in parallel
  with the registry UI once `ApiBackend` is extended.
- **T10 conflicts with today's `/model`.** Bare `/model <id>` persists `default_model`; the
  window/effort form performs a session switch (`model.rs`). Routing needs a session-scoped pin
  that can be cleared without changing the new-session default. Resolve the semantics before
  writing `/route`.
- **T13 is wrong today under multi-provider.** `PricingTable::for_model` falls back to DeepSeek v4
  Pro for any unknown model. Under a registry that fallback would price Anthropic and OpenAI usage
  at DeepSeek rates. Unknown must become an explicit state.
- **T15/T16 are coupled.** A rename without migration is a data-loss defect; a migration without a
  rename is just extra code. Land them together and keep old paths readable for one release.
- **T20 gates the definition of done.** Adding provider presets or a catalog refresh adds outbound
  destinations. The gate must stay green and the docs must say that selecting a provider is the
  user action that authorizes that host.

---

## MVP Definition

### Launch with (v0.2.0)

- [ ] **T1 + T2 + T17** — a config-defined provider registry, provider-qualified IDs, and a picker
      that groups by provider. This is the category-defining slice.
- [ ] **T3 + T4 + T19** — per-provider credentials, host binding, no project-local keys. The
      current global-env fallback is replaced, not wrapped.
- [ ] **T7 + T5 + T6** — protocol selection and both native backends with tool calling, streaming,
      reasoning and usage/cache mapping. Wiremock + live smoke per backend.
- [ ] **T8 + T9 + T14** — switching inside the provider, headless selection, and provider/model in
      the headless result.
- [ ] **T10 + T11 + T12 + T13** — routing is off by default, `/route` plus a session pin, the routed
      model is visible per turn, one decision per turn, and the routed model is priced from a
      provider-scoped table with an `unknown` state.
- [ ] **T15 + T16** — the rename and the migration path, including the installer, release assets,
      ACP namespace and docs.

### Add after validation (v0.2.x)

- [ ] **D2** "why this route" and route history — cheap, high trust, depends only on the heuristic.
- [ ] **D3** per-model/per-provider cost breakdown in `/usage` and headless JSON.
- [ ] **D5** interactive `/provider add` with masked key and test connection.
- [ ] **D7** cost-basis label beyond `estimate: true`.
- [ ] **D9** session budget guard.
- [ ] **D10** `providers test`.
- [ ] **D8** project-local selection/routing defaults.

### Future consideration (v0.3+)

- [ ] **D4 + D6** capability-aware routing and cross-provider reasoning-state guard, once the two
      native backends have measured behavior.
- [ ] Native Gemini/Vertex, Bedrock SigV4, Azure protocols (A11) — only with real user demand and a
      per-protocol test plan.
- [ ] Learned escalation or classifier routing (A2/A4) — only after a harder eval set locates the
      boundary; the current 21-task set is at ceiling.

---

## Feature Prioritization Matrix

| # | Feature | User value | Implementation cost | Priority |
|---|---|---|---|---|
| T1 | Provider registry entry | HIGH | MEDIUM | P1 |
| T2 | Provider-qualified model identity | HIGH | MEDIUM-HIGH | P1 |
| T3 | Per-provider credentials | HIGH | MEDIUM | P1 |
| T4 | Key-to-host binding | HIGH (security) | MEDIUM-HIGH | P1 |
| T5 | Anthropic Messages backend | HIGH | HIGH | P1 |
| T6 | OpenAI Responses backend | HIGH | HIGH | P1 |
| T7 | Protocol selection + mismatch error | HIGH | LOW-MEDIUM | P1 |
| T8 | Mid-session model switch | HIGH | LOW (exists) | P1 |
| T9 | Headless provider/model selection | HIGH | LOW-MEDIUM | P1 |
| T10 | `/route` + session pin, off by default | HIGH | MEDIUM-HIGH | P1 |
| T11 | Routed model visible per turn | HIGH | MEDIUM | P1 |
| T12 | One decision per turn | HIGH (correctness) | LOW-MEDIUM | P1 |
| T13 | Per-model pricing with unknown state | HIGH | MEDIUM | P1 |
| T14 | Headless provider/model cost contract | MEDIUM | LOW-MEDIUM | P1 |
| T15 | Rename surface | HIGH (product) | MEDIUM | P1 |
| T16 | Rename migration | HIGH (trust) | MEDIUM | P1 |
| T17 | Provider-grouped picker | MEDIUM | LOW-MEDIUM | P1 |
| T18 | Actionable provider errors | HIGH | LOW-MEDIUM | P1 |
| T19 | No keys in project config | HIGH (security) | LOW-MEDIUM | P1 |
| T20 | Egress stays configured-only | HIGH (invariant) | MEDIUM | P1 |
| D1 | Visible host-binding/rebind UX | HIGH | MEDIUM-HIGH | P1 (part of T4) |
| D2 | Why-this-route | MEDIUM | LOW-MEDIUM | P2 |
| D3 | Per-model cost breakdown | MEDIUM | MEDIUM | P2 |
| D7 | Cost-basis label | MEDIUM | LOW | P2 |
| D5 | Interactive provider setup | MEDIUM | MEDIUM | P2 |
| D9 | Session budget guard | MEDIUM | MEDIUM | P2 |
| D10 | Provider health test | MEDIUM | LOW-MEDIUM | P2 |
| D8 | Project-local routing defaults | LOW-MEDIUM | MEDIUM | P3 |
| D4 | Capability-aware routing | MEDIUM | MEDIUM | P3 |
| D6 | Responses reasoning guard | MEDIUM | HIGH | P3 |

**Priority key:** P1 = must ship in v0.2.0; P2 = should ship if the milestone allows; P3 = later.

---

## Competitor Feature Analysis (what to copy, what to avoid)

| Capability | Best precedent | What to copy | What to avoid |
|---|---|---|---|
| Custom provider config | Codex `[model_providers.<id>]`; Crush `providers` with explicit protocol types; opencode `providers` with credential env names and model cost/limits | A provider entry owns protocol + endpoint + key source + model list; protocol is explicit; model list carries cost/limits; unknown fields warn but do not kill startup | A single global base URL; a global env key applied to every model; provider config that silently accepts a protocol mismatch |
| Model identity and switching | Claude Code's `/model` (Enter = default, `s` = session); opencode/aider `provider/model` | Qualified IDs everywhere; separate "this session" from "my default"; warn when a switch cannot carry provider-specific state | A bare model name that becomes ambiguous; a switch that silently changes the default; a picker that offers models with no credential |
| Key storage | Claude Code (Keychain with 0600 file fallback); Codex (`file/keyring/auto/ephemeral`); Cline (SecretStorage) | Per-provider keys; 0600 or OS keyring; env > saved precedence; show provenance, never the value | Plaintext keys in config; `$(command)` expansion in untrusted project config; project-local keys |
| Key-to-host binding | Codex's narrow host/port check for gateway OAuth reuse; security-hardened SDKs (flyto-core CVE fix, hermes-agent allowlist, DigitalOcean scoped secrets) | Bind a credential to an exact scheme/host/port; refuse on mismatch; defense in depth at request time; test lookalike/path/IP cases | Attaching a global env key to any caller-supplied base URL; path-based "host" checks; trusting a redirect |
| Automatic routing | Claude Code `opusplan` (mode-based); aider/opencode/Cline role-based models; Pi ecosystem `/router status / why / pin / off` | Route only when asked; show the actual provider+model per turn; explain; one decision per turn; pin/off; keep the prompt cache warm | Gemini CLI's hidden `auto`; a classifier that consumes quota; provider-side opaque routing; mid-turn escalation; cross-provider fallback |
| Cost | Claude Code `modelUsage` + `costBasis`; aider per-message/session cost; Crush `~` estimate; opencode `stats --models` | Per-model/per-provider attribution; `estimate` and basis labels; provider-reported cost wins; unknown is explicit | A fabricated default rate for unknown models; dollars presented as exact billing; runtime price fetch |
| Naming/branding | Prior `deepseek-build` rebrand via `xai-grok-brand` | One source of truth for names; migration fallbacks; non-affiliation and attribution; registry checks; installer no-clobber | Colliding with Open Build Service/OpenBuild without a disclaimer; renaming provider env keys; renaming internal crates in the same milestone |

---

## Complexity and dependencies on existing behavior

This section is the bridge between the feature list and the codebase. Line references are to the
current tree on `open-build`.

| Feature | Existing surface it touches | Complexity | Why / risk |
|---|---|---|---|
| T1 provider registry | `ModelProviderConfig` (`xai-grok-shell/src/agent/model_providers.rs:11-28`), `ConfigModelOverride` (`config.rs:3100-3140`), `resolve_model_list` (`:2454-2563`), `resolve_model_catalog` (`model_catalog/resolution.rs:297-339`) | MEDIUM | Much of the config shape already exists, including provider inheritance, conflict warnings, auth helpers and fail-closed undefined providers. The missing piece is ergonomics (a provider-level model list) and the fact that the model catalog still assumes one global endpoint: `resolve_model_list` skips built-in defaults when `endpoints.has_custom_endpoint()` and `resolve_models_list_url()` is global (`endpoints.rs:100-131`). Multi-provider catalogs need per-provider resolution or config-defined lists. |
| T2 provider-qualified IDs | `/model` parser (`pager/src/slash/commands/model.rs:65-115`), model catalog keys, `ModelState`, session persistence | MEDIUM-HIGH | Bare `/model <id>` currently calls `SetDefaultModel`; the window/effort form calls `SwitchModel`. Display names with spaces and IDs with `/` must both resolve. Every surface that prints a model must print the provider too, or the next switch is ambiguous. |
| T3 per-provider credentials | `credentials.json` store (`xai-grok-login/src/credentials_store.rs:17-25`), `resolve_credentials` (`config.rs:3930-3994`), `EnvKeys` (`config.rs:60-115`) | MEDIUM | The store already has an `api_keys` map keyed by provider id and a 0600 permission refusal; schema version is 1. Extend the schema and migrate. Keep env > saved precedence. Add a keychain backend or state file-only. Never echo values. |
| T4 key-to-host binding | `resolve_credentials` global env branch (`config.rs:3959-3964`), `is_xai_api_bearer_url` (`xai-grok-shell-base/src/util/mod.rs:97-124`), `may_receive_session` (`xai-grok-login/src/backend/mod.rs:36`), sampler client request build | MEDIUM-HIGH | Today `read_xai_api_key_env()` returns a global key and the model's `base_url` decides where it goes. That is the confused-deputy pattern seen in CVE-2026-67425 and GHSA-vhpg-cq3w-v8p9. Binding must happen when the credential is created and again when the request is sent; a host change must fail closed. This is a behavioral change for users who currently point `endpoints.xai_api_base_url` at a custom proxy. |
| T5 Messages backend | `ApiBackend` (`sampling-types/src/types.rs:1142-1182`), `request_task.rs:540`, `client.rs:1252`, `xai-chat-state` request builder, stream transforms, tool schema mapping | HIGH | Each backend is a full request/stream/tool/usage/error translation layer. Anthropic specifics: top-level `system`, `max_tokens` required, `tool_use`/`tool_result` blocks, `thinking` blocks and signatures, cache-read/cache-write usage, distinct stop reasons. Wiremock tests and a live smoke are mandatory. |
| T6 Responses backend | Same seams, plus reasoning-item round-trip in chat state and session persistence | HIGH | Responses uses an `input` array, `function_call`/`function_call_output`, `instructions`, `max_output_tokens`, SSE event types and a terminal `response.completed` with usage. Provider-specific reasoning items (encrypted content) must round-trip to the same provider and must not leak to another. This is the most likely place to get a subtle 400 in production. |
| T7 protocol selection | `api_backend` in provider/model config; config validation; error surface | LOW-MEDIUM | Add variants, validate at config load, and give a precise error. Do not guess a protocol from the URL. |
| T10-T12 routing | `model_routing.rs` (policy, `classify_turn`, `resolve_route`), `sampling_config_for_model` `model_routing: Default::default()` (`config.rs:4328`), status line, session persistence, headless | MEDIUM-HIGH | The policy engine exists but is DeepSeek-specific: hardcoded `flash_model`/`pro_model` defaults and `ReasoningEffort` mapping. It needs provider-qualified routes, a session pin, an off switch, a one-decision-per-turn call site, and a status-line field. `/model`'s dual semantics must be resolved first. Resume must persist the pin, not re-route silently. |
| T13-T14 cost | `PricingTable` (`status-line/src/pricing.rs:60-140`), status-line policy, headless emitter (`headless.rs:106-146`, `:329-357`), ledger `by_model` | MEDIUM | The table is model-id keyed and falls back to DeepSeek v4 Pro for unknown models; that is wrong under a registry. The ledger already keeps per-model totals. Headless and TUI must resolve the same provider-scoped table, and routing must price the actual routed model. |
| T15-T16 rename | `xai-grok-brand` (`brand.rs:11-31`), 787 files containing `deepseek-build`, installer/release/GHCR/Homebrew, ACP namespace, config/session paths, docs and tests | MEDIUM | The brand constants make the code change mostly mechanical, but the release/install surface is not. The installer already has no-clobber logic for `dsb`; reuse it for `ob`. The internal `GROK_*` env names (AGENTS.md records 435 names / 1,529 occurrences / 284 files; a raw grep counts about 1,986 occurrences) are a separate, high-churn change and should not ride this rename. |
| T20 egress gate | `scripts/check-egress.sh`, `scripts/key-leak-check.sh`, key/host checks, docs | MEDIUM | A dynamic provider registry changes the allowlist from a fixed host set to "configured provider hosts". Presets are allowed only when selected. No discovery, price fetch or provider-side routing by default. Re-run the strict gate after any network-touching change. |

### Existing seeds worth reusing (do not rebuild)

- `[model_providers.<id>]` parsing already supports `base_url`, `api_base_url`, `env_key`,
  `api_key`, `api_backend`, headers, query params, `auth_provider`, command-backed `auth`, context
  windows and request caps, with unknown-field warnings and fail-closed handling for undefined
  providers.
- `[model.<id>]` already adds new models, inherits provider defaults, and can set per-model keys,
  backend, context window and token caps.
- `credentials.json` already has a provider-keyed `api_keys` map, atomic writes and a 0600 refusal.
- The model catalog already carries per-model `base_url`, `env_key` and `api_backend`
  (`default_models.json`), which is a de facto provider definition for the built-in models.
- `is_xai_api_bearer_url` and `may_receive_session` are exact-host checks that can be generalized.
- `ModelRoutingPolicy`, `classify_turn` and `resolve_route` are a working, pure policy engine; only
  the model pair, call site, pin and surfaces are missing.
- The brand module centralizes every user-visible name, directory and env prefix.

---

## Gaps and open questions

- **Crush version drift.** Model-picker shortcut is `ctrl+m` in current release notes but `ctrl+l`
  in older docs; config file names (`crushrc` vs `crush.json`) and provider type names
  (`openai`/`openai-compat`/`anthropic` vs `responses`/`completions`/`messages`) have changed. The
  feature conclusions hold; the exact shortcut is not load-bearing.
- **opencode schema drift.** Current official docs describe a `providers` object with `package`,
  `settings`, `env`, `models` and `cost`; older docs/repos describe `provider` with `npm`, `options`
  and `models`. Confirm the version the milestone targets before writing a compatibility layer; the
  user-facing capabilities are the same.
- **Codex `wire_api` history.** Current reference says Responses-only; older builds accepted
  `chat`. This is consistent with the milestone's decision to add a native Responses backend, but
  the compatibility matrix should name the Codex version it mirrors.
- **Cline CLI flags.** 2.x and 3.x disagree on `-m`/`-p`/`-P` meanings. Do not copy Cline's CLI
  surface literally; the stable lesson is provider + model selection in headless mode.
- **No mainstream host-binding implementation to copy.** The design must be threat-modeled:
  exact scheme/host/port, lookalike suffixes, userinfo in URLs, path confusion, IP literals,
  non-HTTPS, redirects to another host, DNS rebinding at request time. Codex's gateway-OAuth
  host/port check and the security advisories are the closest prior art.
- **Whether cross-provider routing should ever be allowed by default.** Recommendation: no. A
  route pair is provider-scoped; cross-provider fallback is an explicit user action and visibly
  reported, because it changes credentials, protocol, cache and tool schema at once.
- **Model discovery.** Prefer config-defined model lists. If an explicit refresh is added, it must
  contact only the configured host and must not run at startup.
- **Naming clearance.** npm and crates.io names are free; the "Open Build Service" and
  "OpenBuild" collisions are real but disclaimable. A trademark/domain check and a README
  non-affiliation sentence are still recommended before a stable release.
- **Internal `GROK_*` rename sequencing.** The milestone requirement stands, but it should be a
  separate mechanical change after the user-facing rename so it cannot mask provider/backend
  regressions.

---

## Sources

### Claude Code (HIGH)

- Model configuration, aliases, `/model`, `opusplan`, fallback chains, subagent models:
  <https://code.claude.com/docs/en/model-config>
- Authentication, Keychain/0600 credential storage, `apiKeyHelper`, env precedence:
  <https://code.claude.com/docs/en/authentication>
- LLM gateway/`ANTHROPIC_BASE_URL`, Bedrock/Vertex variants, gateway model discovery:
  <https://code.claude.com/docs/en/llm-gateway-rollout>
- Cost tracking (`total_cost_usd`, `modelUsage`, `costBasis`):
  <https://code.claude.com/docs/en/agent-sdk/cost-tracking>
- `total_cost_usd` per-call vs cumulative semantics:
  <https://github.com/anthropics/claude-code/issues/83239>
- Plaintext credential-store request:
  <https://github.com/anthropics/claude-code/issues/73582>
- `apiKeyHelper` command-injection CVE (security context):
  <https://vuldb.com/cve/CVE-2026-35022>

### OpenAI Codex CLI (HIGH for config/auth; MEDIUM for cost/exec details)

- Config reference, `model_providers`, `env_key`, `wire_api`, built-ins, profiles, credential
  stores: <https://learn.chatgpt.com/docs/config-file/config-reference>
  (redirected from <https://developers.openai.com/codex/config-reference>)
- Advanced configuration and profile layering: <https://developers.openai.com/codex/config-advanced>
- Authentication and `codex login --with-api-key`: <https://learn.chatgpt.com/docs/auth?surface=cli>
- Provider/profile discussion and the cross-provider restart/`encrypted_content` caveat:
  <https://github.com/openai/codex/discussions/6241>
- `/status` estimated thread usage: <https://github.com/openai/codex/pull/38281>
- Cost not reported in JSONL:
  <https://github.com/jkudish/conduit/commit/27e66c904a9e021f811015a2a54b8572dc82c911>
- No general dollar-cost command:
  <https://agenticcontrolplane.com/blog/codex-cli-cost-tracking>

### aider (HIGH for config/roles; MEDIUM for cost wording)

- YAML config and key handling: <https://aider.chat/docs/config/aider_conf.html>
- Options reference (`--model`, `--weak-model`, `--editor-model`, `--openai-api-base`, `/cost`):
  <https://aider.chat/docs/config/options.html>
- Three-tier model system: <https://deepwiki.com/Aider-AI/aider/7.4-three-tier-model-system>
- LiteLLM provider and cost display: <https://github.com/Aider-AI/aider/pull/4514>
- Model metadata for unknown models:
  <https://github.com/johnxie/awesome-code-docs/blob/main/tutorials/aider-tutorial/06-models.md>

### opencode (HIGH for official config/agents; MEDIUM for auth-file mechanics)

- Providers, custom provider schema, `env`, `models`, `cost`, `limit`:
  <https://opencode.ai/docs/providers/>
- Agents and per-agent models, plan/build: <https://opencode.ai/docs/agents/>
- CLI (`run`, model syntax): <https://opencode.ai/docs/cli/>
- Credential mechanics (`~/.local/share/opencode/auth.json`, 0600, plaintext):
  <https://github.com/pjlsergeant/byre/blob/main/docs/AGENT-CREDENTIAL-MECHANICS.md>
- Explicit 0600 write fix:
  <https://github.com/lidge-jun/opencodex/commit/579ac0faa393b59d64e874b89bc79311e375ad40>

### Cline (MEDIUM-HIGH)

- Cline CLI 2.0 and headless flags: <https://cline.bot/blog/introducing-cline-cli-2-0>
- Cline CLI flows (JSON, `-y`, `--acp`):
  <https://raw.githubusercontent.com/cline/cline/65e9727c65ab610d88920530ea171fe892e18360/docs/cline-cli/three-core-flows.mdx>
- API integration, provider list, SecretStorage, cost calculation:
  <https://deepwiki.com/hyhfish/cline/4-api-integration>
- Settings precedence and remote config: <https://deepwiki.com/cline/cline/5.3-settings-precedence-and-remote-config>

### Charm Crush (MEDIUM; version-sensitive)

- README, custom providers, model picker, mid-session switch: <https://github.com/charmbracelet/crush>
- Provider type values and config example:
  <https://raw.githubusercontent.com/charmbracelet/crush/70a46fbd8f77fac9b2a5f910f88a685766481d2a/README.md>
- Quick start and `ctrl+m` picker: <https://mintlify.wiki/charmbracelet/crush/quickstart>
- v0.103 mid-run model/effort change: <https://newreleases.io/project/github/charmbracelet/crush/release/v0.103.0>
- Session cost display and per-model prices: <https://wallabytoken.com/blog/p/kimi-k3-in-crush>
- Provider/model schema and cost fields (npm README): <https://www.npmjs.com/package/@charmland/crush>

### Gemini CLI (HIGH for auth/routing; MEDIUM for exact routing internals)

- Configuration, auth methods, model precedence:
  <https://google-gemini.github.io/gemini-cli/docs/get-started/configuration.html>
- Intelligent Model Routing launch: <https://github.com/google-gemini/gemini-cli/discussions/12375>
- Explicit model bypasses the classifier: <https://github.com/google-gemini/gemini-cli/pull/16387>
- OpenAI-compatible endpoint is still a feature request:
  <https://github.com/google-gemini/gemini-cli/issues/23385>
- Model routing internals doc:
  <https://app.unpkg.com/@google/gemini-cli-core@0.36.0/files/dist/docs/cli/model-routing.md>
- Footer shows only `auto`; `/stats model` aggregate:
  <https://medium.com/google-cloud/practical-gemini-cli-intelligent-model-router-e01e543ec438>
- `/stats` quota/model display ambiguity:
  <https://github.com/google-gemini/gemini-cli/issues/24363>
- Credential storage (keytar, `oauth_creds.json`, encrypted fallback):
  <https://inventivehq.com/knowledge-base/gemini/where-configuration-files-are-stored>
- `.env` precedence: <https://github.com/google-gemini/gemini-cli/pull/25160>

### Security and host binding (HIGH for the vulnerability class; design prior art)

- OpenClaw advisory, credentials sent to the wrong endpoint:
  <https://github.com/openclaw/openclaw/security/advisories/GHSA-vhpg-cq3w-v8p9>
- flyto-core CVE, caller-controlled `base_url` exfiltration:
  <https://securelayer7.net/lab/cve-2026-67425-flyto-core-llm-api-key-exfiltration-base-url>
- hermes-agent key-to-host allowlist:
  <https://github.com/NousResearch/hermes-agent/pull/28884>
- DigitalOcean scoped secrets (credential bound to one hostname, egress redemption):
  <https://docs.digitalocean.com/products/managed-agents/agent-harness-runtime/concepts/secrets/>
- NVIDIA NemoClaw custom-endpoint security (credential injection at egress):
  <https://raw.githubusercontent.com/NVIDIA/NemoClaw/a31ab1ea2242ecdd31d6c0b131fe5eb02256546e/docs/inference/custom-endpoint-security.mdx>

### Routing prior art and anti-pattern reference (MEDIUM)

- OpenRouter Auto Router (per-request model+effort selection, cache-stickiness, metadata opt-in):
  <https://openrouter.ai/docs/guides/routing/routers/auto-router>
- Pi model router with `/router status / why / pin / off`:
  <https://www.npmjs.com/package/@yeliu84/pi-model-router>
- `pi-auto-model` with explainable routing and pins: <https://www.npmjs.com/package/pi-auto-model>

### Naming and registries (checked 2026-12-11)

- Open Build Service (SUSE/openSUSE): <https://en.wikipedia.org/wiki/Open_Build_Service>
  and <https://openbuildservice.org>
- OpenBuild (Web3 community): <https://www.producthunt.com/products/openbuild>
- npm registry: `GET https://registry.npmjs.org/open-build` and `/openbuild` both returned
  `404 Not found`.
- crates.io API: `GET https://crates.io/api/v1/crates/open-build` and `/openbuild` both returned
  HTTP 404 ("does not exist").
- Open Babel binary naming (`obabel`, `ob*` utilities, no bare `ob`):
  <https://open-babel.readthedocs.io/en/latest/UseTheLibrary/migration.html>

### This repository (all read for this document)

- `.planning/PROJECT.md`, `DECISIONS.md`, `README.md`, `AGENTS.md`
- `crates/codegen/xai-grok-sampling-types/src/types.rs` (`ApiBackend`)
- `crates/codegen/xai-grok-sampler/src/{config.rs,model_routing.rs,client.rs,actor/request_task.rs}`
- `crates/codegen/xai-grok-shell/src/agent/{config.rs,model_providers.rs}`
- `crates/codegen/xai-grok-shell/src/agent/model_catalog/resolution.rs`
- `crates/codegen/xai-grok-shell-base/src/util/mod.rs`
- `crates/codegen/xai-grok-login/src/{credentials_store.rs,auth_method.rs,backend/mod.rs}`
- `crates/codegen/xai-grok-models/default_models.json`
- `crates/codegen/xai-grok-config/src/endpoints.rs`
- `crates/codegen/xai-grok-status-line/src/pricing.rs`
- `crates/codegen/xai-grok-pager/src/slash/commands/model.rs`
- `crates/codegen/xai-grok-pager/src/headless.rs`
- `crates/codegen/xai-grok-brand/src/lib.rs`
- Counts on 2026-12-11: 787 files contain the literal `deepseek-build`; roughly 2,008
  `DEEPSEEK_BUILD_*` occurrences and 1,986 `GROK_*` occurrences (raw grep; AGENTS.md records 435
  distinct internal `GROK_*` names across 284 files, which is the authoritative figure for the
  rename requirement).

---

*Feature research for: multi-provider, bring-your-own-key terminal coding agent; v0.2.0 Open Build*
*Researched: 2026-12-11*
