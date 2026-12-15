# Phase 11: Routing, Pins, `/route`, `Route`, Per-Model Cost — Research

**Researched:** 2026-12-15
**Domain:** Rust workspace (open-build) — session turn loop, model selection, status line, usage/cost accounting, ACP surface
**Confidence:** HIGH (all code claims read from the working tree this session; branch `open-build`, HEAD `f06e6bb0`)

## Summary

Phase 11 adds opt-in, visible, reversible model routing: one routing decision per user prompt held across all sampler rounds, session pins created by `/model`/`/effort` that always beat routing, a `/route` command plus an ACP `model_routing` option, an opt-in `Route` status-line item, and honest per-model cost from `UsageLedger.by_model` with "unpriced" for unknown models.

The codebase is unusually ready for this. A **dormant sampler-side routing prototype already exists** (`xai-grok-sampler/src/model_routing.rs`, 357 lines, zero production callers) and is exactly what ROUTE-02 says to DELETE and rebuild session-side. The usage ledger is already per-model (`by_model: IndexMap<String, UsageTotals>`), the `/usage` block already renders per-model rows with provider-reported-cost-wins semantics, headless JSON already projects a `modelUsage` map, and the status line already has an extension seam (`StatusLineItem` enum + `compose_builtin` + a literal `TODO(auto-routing)` comment showing where the `Route` segment goes). The per-turn config choke point (`SessionActor::reconstruct_full_config` → `sampler_handle.update_config`, re-run every round via `prepare_sampler_for_turn`) is the natural place to apply a held routing decision.

The hard parts are: (1) **cross-provider routes carry a whole `SamplerConfig`** (base_url, credentials, backend, headers, context window), not a model string — the existing `sampling_config_for_model` / `resolve_aux_model_sampling_config` machinery shows the re-resolution pattern; (2) **the ledger is keyed by the provider-reported wire id today**, not the served catalog id ROUTE-06 requires; (3) **the pricing table deliberately falls back to DeepSeek v4-pro rates for unknown models**, which directly contradicts the D14-amended "unpriced, no estimate" rule and must change; (4) headless `estimated_cost_usd` prices the whole session with one model (pitfall C4 is live in code today). Phase 11 also consumes Phase 9 (`provider_id`, credential resolution, key-to-host binding — **planned, 5 plans, not executed**) and Phase 10 (capability table — **not even planned yet**; no `.planning/phases/10-*` directory exists).

**Primary recommendation:** Build the router as a new session-side module in `xai-grok-shell` (`src/session/routing/`), delete the sampler's `model_routing.rs` outright, hold the decision on `SessionActor` at `handle_prompt` entry, apply it inside `reconstruct_full_config` (same-provider override) with full `ModelEntry` re-resolution for cross-provider targets, persist a pin (not the route) in `Summary`, and make pricing lookups strict with an explicit "unpriced" render. Sequence the plans so the router core lands before UI surfaces, and gate cross-provider routing on Phase 9/10 outputs (or restrict v0.2.0 routing to same-provider targets if those slip).

<user_constraints>
## User Constraints (from STATE.md / PROJECT.md locked decisions — no Phase 11 CONTEXT.md exists)

### Locked Decisions (verbatim from .planning/STATE.md lines 71–73)
- "Routing is `off` by default; one decision per user prompt, held across all rounds; a pin always wins; the sampler-side routing opinion is deleted."
- "Unknown/unpriced model shows \"unpriced\" with no estimate (D14 amended); cost is priced from `UsageLedger.by_model` keyed by the served catalog id."
- "Cross-provider reasoning drops with a visible note; refuse only when the provider requires preservation; never fabricate signatures or encrypted content." (Phase 10 owns the mechanism; Phase 11 routes must not violate it.)
- Build order is locked: "registry + binding → neutral model layer → routing" — Phase 11 executes after Phases 9 and 10.
- "No new outbound destination: `check-egress.sh --strict` and `key-leak-check.sh` stay green."

### Agent's Discretion
- Router module placement and classifier heuristics (must be pure/local per ROUTE-02).
- `/route` display channel (ACP ext method vs session command vs pager-local state).
- Exact shape of the persisted pin field in `Summary`.

### Deferred / Out of Scope
- Native Gemini backend, vector index, live capability discovery (DISCOVERY-01), publishing v0.2.0 (author action).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (abridged; full text in .planning/REQUIREMENTS.md:87-101) | Research Support |
|----|-------------|------------------|
| ROUTE-01 | `[models.routing]` supports `off\|low\|high\|auto` (default off); `cheap`/`strong` are catalog ids resolved to full `RouteTarget {catalog_id, provider_id, model, origin, credential, context_window, pricing_model, effort, thinking}`; no hardcoded vendor model ids | Config lands in the existing `[models.*]` table (shell `agent/config.rs` `Config`; docs page `26-config-reference.md` §`models`). The dormant `ModelRoutingPolicy` enum already serializes snake_case `off/low/high/auto` — its serde shape can be reused, but its hardcoded `"deepseek-flash"`/`"deepseek-v4-pro"` defaults (model_routing.rs:76-77) violate "no hardcoded vendor model ids" and must NOT be copied. `provider_id`/`origin`/`credential` fields come from Phase 9 (`ModelInfo.provider_id`, `ResolvedCredentials.bound_origin`) [CITED: 09-01/09-02 PLAN]. `pricing_model` has no catalog field today — add to `ModelInfo` or derive from catalog id. |
| ROUTE-02 | Session owns one decision per user prompt at turn entry, held across all rounds and tool calls; classifier pure/local; sampler routing opinion deleted; per-request `SamplerConfig` override carries the routed target | Turn entry = `SessionActor::handle_prompt` (turn.rs:475); rounds loop at turn.rs:~1318 calling `process_conversation_turn_with_recovery`. Config is re-stamped every round via `prepare_sampler_for_turn` (sampler_turn.rs:1017) → `reconstruct_full_config` (sampler_turn.rs:637) → `sampler_handle.update_config` — the held decision applies there. Deletion targets: `model_routing.rs`, `SamplerConfig.model_routing` (sampler config.rs:52), `route_turn`/`model_routing_policy` (client.rs:879-901), lib.rs re-exports (52-54), and 4 `model_routing: Default::default()` literal sites in shell + sampler_turn.rs:735. |
| ROUTE-03 | `/model` and `/effort` create a session pin; pin suppresses routing and always wins; pin persists in session file; resume restores pin (not last route); clearing is one command/flag | `/model <name>` → `Action::SetDefaultModel` (switch + persist global default); `/model <name> [window] <effort>` and `/effort` → `Action::SwitchModel(ModelChoice)` (session-scoped) — model.rs:76-107, effort.rs:66. Both end in `Effect::SwitchModel` → ACP `SetSessionModelRequest` (pager effects/mod.rs:1885) → shell `model_switch::apply` (handlers/model_switch.rs:29). Persistence today: `Summary.current_model_id` (persistence.rs:1159) + `Summary.reasoning_effort` (persistence.rs:1242) via `PersistenceMsg::CurrentModel`; resume restores through `resolve_restored_model` (session_setup.rs:1729) + `model_switch::apply` (session_setup.rs:~1712). The pin is a NEW additive `Summary` field; resume must restore pin state, and routing must never write `current_model_id` (routes are not persisted). |
| ROUTE-04 | `/route` shows policy, targets, last/next decision, reason; `/route off\|auto\|low\|high\|cheap\|strong\|unpin` reversible in one step; ACP exposes `model_routing` as a `SetSessionConfigOption` | Slash registry: pager `slash/commands/mod.rs` (~line 114 builtin list) + shell `PAGER_COMMAND_KEYS` (slash_commands.rs:419, no "route" entry yet — name is free). ACP option pattern: `CONFIG_ID_MODEL = "model"` / `CONFIG_ID_REASONING_EFFORT = "reasoning_effort"` (session_config.rs:15-16), built in `build_acp_config_options` (session_config.rs:111) as `acp::SessionConfigOption::select(...)`, applied in `handlers/config_option.rs::apply` match arms. Add `CONFIG_ID_MODEL_ROUTING = "model_routing"` the same way. Rich `/route` display (targets, last decision, reason) needs a data channel: either an `open-build/` ext method (pattern: `open-build/session/usage` in extensions/usage.rs:30) or a session command returning text. |
| ROUTE-05 | Opt-in `Route` status-line item renders served model, provider, reason; payload additive, no schema bump; turn-log breadcrumb for users without the item | `StatusLineItem` enum (status-line config.rs:345-358) — add `Route` variant (kebab-case serde/strum derive handles "route"). Payload: add `route: Option<StatusLineRoute>` to `StatusLineContext` (context.rs:18-46); `STATUS_LINE_SCHEMA_VERSION = 1` stays (context.rs:12-14: "Adding a field never bumps it"). Render: `compose_builtin` arm in pager segments.rs (the `TODO(auto-routing)` comment at segments.rs:68-71 pre-specifies this exact work). Fill: shell `build_status_context` (acp_session_impl/status_line.rs:118); Phase 9's 09-04 already plans `StatusLineModel.provider` there [CITED: 09-04-PLAN.md:201,215]. Breadcrumb: `xai_grok_telemetry::unified_log::info` (used pervasively, e.g. sampler_turn.rs auth-gate breadcrumbs) and/or `XaiSessionUpdate::model_changed`-style notification (notification.rs:1196). |
| ROUTE-06 | Cost from `UsageLedger.by_model` keyed by actually served/pricing catalog id; TUI+headless share one pricing function; mixed-model total = sum of rows; provider-reported cost wins; unknown model shows "unpriced", no estimate (D14 amended) | Ledger already per-model (usage.rs:107-114). Keying today: `record_model_call_usage(response.assistant().model_id, ...)` with fallback `sampling_config.model` (mutations.rs:453-476, sampler_turn.rs:2206-2211) — that is the provider-reported WIRE id/slug, not the catalog id; fix by mapping through `models_manager.catalog_key()` (pattern at sampler_turn.rs:1657-1660). Shared pricing fn: `PricingTable::cost_usd` (pricing.rs:119) is already used by BOTH TUI (`status_line_policy.rs::fill_estimated_cost`:275, `/usage` `model_cost_cell` in status_blocks.rs:~247) and headless (`attach_cost_estimate` headless.rs:329-360). Provider-reported-wins already implemented (`model_cost_cell` checks `cost_usd_ticks` first). CONTRADICTION: `PricingTable::for_model` falls back to `DEFAULT_PRICING_MODEL` rates for unknown models (pricing.rs:104-112) — D14-amended requires strict lookup + "unpriced" render instead. |
| ROUTE-07 | Headless JSON includes served model/provider and per-model usage rows; TUI and headless agree exactly on a routed turn; `estimate: true` retained | `modelUsage` per-model rows already projected (notification.rs `project_result_usage`, verified verbatim below). `estimated_cost_usd` + `estimate: true` attached in headless.rs:353-358 but priced with ONE `session_model` latched at `begin_session` (headless.rs:205) — this is pitfall C4 live in code; must become a sum over per-model rows. Served model/provider fields: Phase 9's 09-04 adds `"model"`/`"provider"` to headless results [CITED: 09-04-PLAN.md:215]; Phase 11 must make them reflect the ROUTED model when routing fired. |
| ROUTE-08 | Eligibility guards: no pin, same `agent_type`/`model_family` by default (cross-family opt-in), credential resolves and is bound, context window fits prompt+reserve, model visible/selectable; failed guard skips routing with recorded reason, never errors; subagents route only if configured | Guard inputs all exist: `ModelInfo.model_family: Option<String>` and `agent_type: String` and `context_window: NonZeroU64` (config.rs:3341-3395), `user_selectable`/`hidden` (config.rs:3395-3400), credential resolvability via Phase 9 `ModelEntry::credentials_resolvable()` [CITED: 09-02-PLAN.md:208]. Token-estimate + reserve pattern exists: `xai_chat_state::estimate_conversation_tokens` + `CLASSIFIER_REQUEST_TOKEN_RESERVE: u64 = 16_384` (sampler_turn.rs:10-14). Subagent model chain already layered: runtime override > `[subagents.models]` config pin > `AgentDefinition.model` > inherit parent (subagent/mod.rs:~596-648) — subagent routing slots in as an opt-in layer here. |
</phase_requirements>

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Routing decision (classify + select target) | API/Backend — `xai-grok-shell` SessionActor | — | ROUTE-02 locks session ownership; decision needs session state (pin, agent_type, context tokens) |
| Classifier heuristics | Pure library fn (shell-side module or small leaf crate) | — | "pure/local" per ROUTE-02; testable without an actor |
| Route application (SamplerConfig override) | `xai-grok-shell` (`reconstruct_full_config`) | `xai-grok-sampler` (consumes config unchanged) | Sampler stays routing-agnostic; its `model_routing.rs` is deleted |
| RouteTarget resolution (catalog id → provider/credential/origin) | `xai-grok-shell` ModelsManager + Phase 9 `xai-grok-providers` | — | Catalog + credential resolution already live here |
| Pin persistence + resume | `xai-grok-shell` (`session/persistence.rs` Summary, `mvp_agent/session_setup.rs`) | — | Session file is shell-owned |
| `/route` command UI | Browser/Client — `xai-grok-pager` slash command | `xai-grok-shell` (state via ACP) | Pager owns slash UX; shell owns truth |
| ACP `model_routing` option | `xai-grok-shell` (`agent/session_config.rs`, `handlers/config_option.rs`) | pager (mirrors as command) | Existing config-option pattern |
| `Route` status-line item | `xai-grok-status-line` (enum + payload type) | shell fills (`build_status_context`), pager renders (`compose_builtin`) | Three-crate split is the established pattern |
| Per-model cost | `xai-chat-state` (ledger) + `xai-grok-status-line` (PricingTable) | pager `/usage` + headless emitter | One shared pricing fn already used by all surfaces |
| Turn-log breadcrumb | `xai-grok-telemetry` unified_log | shell emits at turn entry | Existing breadcrumb mechanism |

## Current-State Map (exact paths + symbols)

### 1. Model selection today

**Entry points (all verified this session):**
- `/model` — `crates/codegen/xai-grok-pager/src/slash/commands/model.rs`. Header: "`/model` (alias `/m`) switches the model and optionally its context window and reasoning effort." Bare `/model <name>` → `Action::SetDefaultModel(id)` (line 76) which the dispatcher routes through BOTH `Effect::SwitchModel` (session) and `Effect::PersistSetting` (next-session default) (comment at model.rs:916-917). `/model <name> [window] [effort]` → `Action::SwitchModel(ModelChoice { model_id, effort, context_window_selection })` (lines 95-107).
- `/effort` — `slash/commands/effort.rs`: "Thin wrapper over `Action::SwitchModel` with the session's current model id and the chosen effort (same wire path as `/model <name> <effort>`)" (line 3).
- `--model` / `-m` CLI — `crates/codegen/xai-grok-pager/src/app/cli.rs:229` and `:432`: `#[arg(short = 'm', long = "model", value_name = "MODEL")]`. Config key `models.default` also feeds it (26-config-reference.md:362). Headless applies via `apply_headless_model_and_effort` (headless.rs:~1289).
- Settings modal model row → `Action::SetDefaultModel` (settings_modal/state.rs:1039).

**Wire path (pager → shell):**
`Effect::SwitchModel { agent_id, session_id, choice, prev_model_id }` (pager `app/effects/mod.rs:1885`) builds `acp::SetSessionModelRequest` with optional `_meta` (`REASONING_EFFORT_META_KEY`, `CONTEXT_WINDOW_META_KEY`) → shell `agent/handlers/model_switch.rs::apply` (line 29; ungated) via `set_model_gated` (`mvp_agent/acp_agent.rs:35`). `apply` does: `resolve_model_id` (catalog resolution, `agent_ops.rs:1560`), agent-type compatibility check (`harnesses_are_compatible`, rejects mid-session switches that change agent type after turn 0), family-switch detection (`model_family` comparison, model_switch.rs:~66-73), then `SessionCommand::SessionModelSwitch` into the session actor and `PersistenceMsg::CurrentModel` to storage. ACP alternative: `session/set_config_option` with `config_id: "model"` → `handlers/config_option.rs::apply` → `set_model_gated` (config_option.rs:19-28).

**Model identity flow into the sampler:**
1. `ModelsManager` holds the catalog: `HashMap<catalog_key, ModelEntry>`; `ModelEntry { info: ModelInfo, mtls_cert_dir, api_key, env_key, auth_provider, api_base_url }`. `ModelInfo.model` is the **wire slug** ("The routing slug sent in API requests", config.rs:3346-3347); the map key is the **catalog id**. For built-in DeepSeek entries, catalog id == wire id (`default_models.json`: ids `deepseek-v4-pro`, `deepseek-flash`, `deepseek-v4-flash` (hidden alias), all with `"model"` equal to `"id"`).
2. Chat-state holds `xai_grok_sampling_types::SamplingConfig` (model slug, base_url, context_window, reasoning_effort, api_backend…) — set on session spawn/switch. NOTE the name collision: shell aliases `use xai_grok_sampler::SamplerConfig as SamplingConfig` (acp_session.rs:69); the chat-state type is `xai_grok_sampling_types::SamplingConfig` — two different structs.
3. Per round: `prepare_sampler_for_turn` (sampler_turn.rs:1017) → `reconstruct_full_config` (sampler_turn.rs:637) merges chat-state `SamplingConfig` + `Credentials` + URL-derived headers into a full `xai_grok_sampler::SamplerConfig` → `sampler_handle.update_config(...)`. `SamplingClient` then defaults `request.model` from config when None (sampler client.rs:1073-1074: `if request.model.is_none() { request.model = Some(self.defaults.model.clone()); }`) — **per-request model override already works on the wire path**, but only the model string; base_url/credential/backend cannot be overridden per request.
4. Full-config builders for arbitrary catalog entries: `sampling_config_for_model(model: &ModelEntry, credentials: ResolvedCredentials, ...)` (agent/config.rs:4332) and `resolve_aux_sampler_config(slug)` (sampler_turn.rs:~947; used by image-describe and the auto-mode classifier). These are the templates for cross-provider route application.

**Session persistence of model choice:** `Summary.current_model_id: acp::ModelId` (persistence.rs:1159, verified verbatim: `pub current_model_id: acp::ModelId,`) and `Summary.reasoning_effort: Option<ReasoningEffort>` (persistence.rs:1242). Written via `PersistenceMsg::CurrentModel { model_id, agent, reasoning_effort, context_window }` (example use at sampler_turn.rs:1662-1668) and `summary_write::ModelPatch` (storage/jsonl/mod.rs:1371).

**Resume path:** `mvp_agent/session_setup.rs` load_session → "Model-restore phase: point the actor at the persisted model without writing the global `current_model_id`" (line 1674) → `resolve_restored_model(session_id, summary.current_model_id)` (line 1729): resolves via `resolve_catalog_key` / `selectable_catalog_key_for_persisted`; a persisted wire slug is mapped to its catalog key ("load_session: mapped persisted routing slug to catalog key", line 1767); vanished model falls back within family (`grok-build*` prefix check) or blocks prompts. Then `model_switch::apply(..., SwitchEffort::Set(restore_effort), restore_window, ConfigNotice::Skip)` (lines ~1712-1719) restores model+effort without a client notice.

### 2. Routing remnants (STATE says "deleted" — CODE DISAGREES)

**The sampler-side routing opinion still exists and must be deleted by this phase** [VERIFIED: crates/codegen/xai-grok-sampler/src/model_routing.rs:1-357, read in full this session]:
- `pub enum ModelRoutingPolicy { #[default] Off, Low, High, Auto }` with `#[serde(rename_all = "snake_case")]` (lines 22-34) — serde wire values `"off"|"low"|"high"|"auto"` (test at lines 334-345 asserts exactly these).
- `pub struct ModelRoutingConfig { policy, flash_model: String, pro_model: String, pro_effort, flash_effort, manual_override }` with hardcoded defaults `flash_model: "deepseek-flash"`, `pro_model: "deepseek-v4-pro"` (lines 72-84) — violates ROUTE-01's "no hardcoded vendor model ids"; do not carry over.
- `pub fn classify_turn(request: &ConversationRequest) -> TurnComplexity` (line 159): tool activity in history ⇒ Complex; else last-user-text heuristics — `COMPLEX_LEN_THRESHOLD: usize = 400`, code fences / `fn ` / `panic`, and `COMPLEX_MARKERS` list (`"debug"`, `"refactor"`, `"architect"`, `"implement"`, `"analyze"`, `"analyse"`, `"explain"`, `"why "`, `"design"`, `"migrat"`, `"optimi"`, `"stack trace"`, `"investigate"`, `"review"`, `"root cause"`, `"step by step"`) (lines 110-130, verbatim). Pure and local — a legitimate starting point for the new session-side classifier.
- `pub fn resolve_route(config, request) -> Option<ModelRoute>` (line 186); `ModelRoute { model: String, reasoning_effort: Option<ReasoningEffort>, thinking: bool }` (lines 46-54).
- Sampler wiring: `SamplerConfig.model_routing: ModelRoutingPolicy` (sampler config.rs:52, `#[serde(default)]`); `SamplingClient::model_routing_policy()` and `route_turn()` (client.rs:879-901); re-exports `pub use model_routing::{ModelRoute, ModelRoutingConfig, ModelRoutingPolicy, TurnComplexity, classify_turn, resolve_route}` (lib.rs:52-54); `pub mod model_routing` (lib.rs:24).
- **All dormant**: `route_turn` has zero callers anywhere in the workspace (grep verified); every `SamplerConfig` construction site sets `model_routing: Default::default()` (= Off): shell `tools/config.rs:212`, `agent/subagent/mod.rs:779`, `agent/config.rs:4368` (inside `sampling_config_for_model`), `session/acp_session_impl/sampler_turn.rs:735` (inside `reconstruct_full_config`).
- Pager remnant: `views/status_line/segments.rs:68-71` — `// TODO(auto-routing): Phase 3 asks the row to show the auto-routing decision (selected route/model) and any manual override. ... When that field lands: add a `route` segment here that renders the route only when the payload names one, and mark the manual override (a pinned model/effort) distinctly from the routed choice.` (verbatim).
- Terminology caution: the codebase already uses "routing slug" to mean the **wire model id** (`ModelInfo.model`, config.rs:3346; resolution.rs:1 "Model-id resolution: catalog keys, routing slugs, and selection"). Phase 11's "routing" is a different concept — name new symbols distinctly (`RouteTarget`, `RoutingPolicy`, `RouteDecision`) to avoid collision.

**Deletion checklist for ROUTE-02** (all verified present): `model_routing.rs` (whole file), lib.rs:24 + 52-54, sampler config.rs:16/52/143/191 (`model_routing` field, Debug, Default), client.rs:532/850/879-901, and the four shell-side `model_routing: Default::default()` literals (which become compile errors forcing the cleanup — the 09-03 plan already anticipates converting one to `..SamplerConfig::default()` [CITED: 09-03-PLAN.md:174]).

**Where the new router lives:** `xai-grok-shell/src/session/routing/` (new). Rationale: the decision needs `SessionActor` state (pin, agent, context tokens, models_manager) and must be held per prompt; chat-state stays provider-agnostic (BACKEND-09 forbids wire types there); the sampler must stay opinion-free. The classifier function itself should be a pure fn (portable to a leaf crate later if Phase 12's harness wants it).

### 3. Status line

**Correction to the phase brief:** `xai-grok-workspace/src/status_config.rs` is NOT the status-line config — it is the workspace daemon's timing/threshold config read from `OPEN_BUILD_WORKSPACE_*` env vars (verified lines 1-4 of that file). The real stack:

- **Types/config crate** `xai-grok-status-line`:
  - `StatusLineItem` enum [VERIFIED: src/config.rs:345-358, verbatim]: variants `Cwd, Model, Context, Cost, TurnTimer, SessionName, Effort, Tokens, Cache`; `#[serde(rename_all = "kebab-case")]` + strum `EnumString/IntoStaticStr/VariantArray`, `ascii_case_insensitive`. Adding `Route` automatically accepts `"route"` in `items = [...]`. Also update `varies_mid_turn()` (config.rs:363-374) — a Route item does NOT vary mid-turn (decision is held), so it joins the `false` arm.
  - `StatusLineConfig.pricing()` → `PricingTable` (config.rs:200-203), fed by `[ui.status_line.pricing.<model>]` overrides.
  - `StatusLineContext` payload (context.rs:18-46) with `STATUS_LINE_SCHEMA_VERSION: u32 = 1` and the rule "Adding a field never bumps it; removing or retyping one does" (context.rs:12-14, verbatim). New field: `route: Option<StatusLineRoute>` with `#[serde(default, skip_serializing_if = "Option::is_none")]` — additive, no version bump (ROUTE-05).
- **Shell fills** `build_status_context` (`session/acp_session_impl/status_line.rs:118-224`): reads chat-state sampling config for model id/effort, `models_manager.display_name`, session usage ledger → `PromptUsage`, builds `StatusLineModel { id, display_name }`, `StatusLineCost { total_cost_usd: totals.cost_usd_ticks.map(ticks_to_usd), ... }`. Phase 9's 09-04 adds `provider` here from `ModelEntry.info.provider_id` [CITED: 09-04-PLAN.md:201]. Phase 11 adds the route decision (served model, provider, reason) — read from the actor's held `RouteDecision`. Emitted via `emit_status_snapshot_detached`/`run_status_emitter` (status_line.rs:259-276).
- **Pager renders**: `app/status_line_policy.rs` — `apply_status_line` → `compose_builtin(&ctx, elapsed, &items)` with `fill_estimated_cost` (line 275: fills `cost.total_cost_usd` from `PricingTable` only when the provider reported none, "A reported cost (the ledger's `cost_usd_ticks`) always wins"). `views/status_line/segments.rs::compose_builtin` — one match arm per item; add the `Route` arm where the TODO sits (line 68). The TODO also specifies: render only when the payload names a route, and mark a pin distinctly from a routed choice.
- **Config surface**: `[ui.status_line]` in `xai-grok-shared/src/ui_config.rs:172-178` (`status_line: StatusLineConfig`, not saved when default). User guide `25-status-line.md` documents `items` (default `["cwd", "model", "context"]`, line 50) and is held in sync with the payload type by a test (context.rs:2: "a test holds that guide to this type") — adding `Route` requires a same-edit guide update.

**Turn-log breadcrumb mechanism:** the established per-turn breadcrumb is `xai_grok_telemetry::unified_log::{info,warn}` (unified_log.rs:403-407) with `(msg, session_id, Option<serde_json::Value> ctx)` — used at turn-relevant points already (e.g. "model changed" in model_switch.rs:37-41, "prompt received" in acp_agent.rs:1028, auth-gate breadcrumbs in sampler_turn.rs). A `turn.routed` breadcrumb with `{policy, served_model, catalog_id, reason}` fits this exactly. For in-TUI visibility without the status item, the existing client-visible channel is `XaiSessionUpdate` notifications (`model_changed`, notification.rs:1196; handled in pager `app/acp_handler/session_notification.rs`) and transcript annotations (`send_hook_annotation` pattern, turn.rs:~1305). Recommendation: unified_log breadcrumb (always) + optional transcript annotation only on route CHANGE (avoid per-turn spam; C1/M3 tension).

### 4. Usage ledger + cost

- **Ledger** [VERIFIED: xai-chat-state/src/usage.rs:31-153, read in full]: `UsageTotals { input_tokens, output_tokens, cached_read_tokens, cache_creation_tokens, reasoning_tokens, model_calls, api_duration_ms, cost_usd_ticks: Option<i64> /* "USD ticks (1e10 per USD). Absent when no call reported cost." */, cost_missing_calls }`; `UsageLedger { totals, by_model: IndexMap<String, UsageTotals>, main_loop_model_calls, incomplete }`. Writers: `record_main_loop_call(model_id, usage, api_duration_ms, cost_usd_ticks)` and `record_subagent(by_model, incomplete)`. Ledgers are per-prompt (`prompt_usage`) and per-session (`session_usage`) on actor state (actor/state.rs:168-170); "Totals reset when a session is resumed in a new agent process" (extensions/usage.rs:5).
- **Keying today** (the ROUTE-06 gap): `record_model_call_usage` (chat-state actor/mutations.rs:453-462, verbatim): `let model_key = match model_id.as_deref() { Some(id) if !id.is_empty() => id, _ => self.state.sampling_config.model.as_str() }.to_owned();` — fed from `record_response_token_usage` with `response.assistant().and_then(|a| a.model_id.clone())` (sampler_turn.rs:2206-2208), i.e. the **provider-reported wire id**, falling back to the sampling config's **wire slug**. Test evidence that key ≠ catalog id is possible: record_response_token_usage_tests.rs:328 "The catalog KEY (\"custom-catalog-id\") differs from the session's routing SLUG (\"test\"...)". Fix: map through `models_manager.catalog_key(slug)` (existing helper, used at sampler_turn.rs:1657-1660) or pass the held RouteDecision's `catalog_id` down at record time. For built-in DeepSeek models key == catalog id today, so this is invisible until user/provider-scoped models (Phase 9) or routes exist.
- **Wire projection**: `PromptUsage { #[serde(flatten)] totals, model_usage (rename "modelUsage"), num_turns, usage_is_incomplete }` (notification.rs:105-124); `From<&UsageLedger>` copies `by_model` into `model_usage` (notification.rs:305-320); `scrub_untrustworthy_costs` nulls cost when partial/incomplete. ACP ext `open-build/session/usage` returns it (extensions/usage.rs). Headless `project_result_usage` (notification.rs) emits `usage` (disjoint buckets), `num_turns`, `total_cost_usd` + `total_cost_usd_ticks` (only when complete; reported ticks only), and per-model `modelUsage` rows `{inputTokens, outputTokens, cacheReadInputTokens, cacheCreationInputTokens, modelCalls, costUSD?}` — per-model rows for ROUTE-07 already exist; `costUSD` is reported-ticks-only (no estimate).
- **Estimates**: one shared `PricingTable` (status-line crate). TUI: `fill_estimated_cost` (status line Cost item) and `/usage` `model_cost_cell`/`session_cost_cell` (status_blocks.rs:~230-290 — reported wins, else estimate, else `CostCell::Unavailable`; session total = **sum of per-model cells**, "so the two lines cannot disagree" — this is exactly ROUTE-06's mixed-model sum, already implemented for `/usage`). Headless: `attach_cost_estimate` (headless.rs:329-360) prices the **whole projected usage with the single latched `session_model`** — this is C4 and must become a per-row sum (reusing the `/usage` cell logic or a shared fn; note pager and headless live in the same crate `xai-grok-pager`, so sharing is easy).
- **"Unpriced" gap (D14 amended)** [VERIFIED: pricing.rs:102-112, verbatim]: `pub fn for_model(&self, model_id: &str) -> Option<ModelPricing> { self.models.get(model_id).copied().or_else(|| self.models.get(DEFAULT_PRICING_MODEL).copied()) }` — an unknown model currently **inherits DeepSeek v4-pro peak rates** ("showing an estimate under a clearly-labelled default beats showing nothing", pricing.rs:104-106). ROUTE-06/D14-amended requires the opposite: unknown ⇒ "unpriced", no estimate. Phase 11 must make the lookup strict (drop the `or_else` fallback or add a `strict_for_model`), render "unpriced" in `/usage` rows and the `Route`/cost surfaces, omit per-row estimates in headless, and update `25-status-line.md` + `14-headless-mode.md` (which documents the current fallback behavior at lines 207-215) plus the pricing tests (`unknown_model_falls_back_to_the_labelled_default`, pricing.rs:179-186 — will invert).
- Shipped table covers exactly the three catalog ids: `DEFAULT_PRICING_MODEL = "deepseek-v4-pro"`, `FLASH_PRICING_MODEL = "deepseek-flash"`, `FLASH_ALIAS_PRICING_MODEL = "deepseek-v4-flash"` (pricing.rs:24-36) at peak rates (pro: 0.044/1.32/3.96; flash: 0.006/0.30/1.20 per 1M).

### 5. Pins + resume + side paths (C2/C5)

- **Session file**: JSONL session dir; `Summary` (persistence.rs:1133+) carries `current_model_id`, `reasoning_effort`, `session_kind`, `hidden`, etc. All optional fields use `#[serde(default, skip_serializing_if = ...)]` — an additive pin field follows the same pattern and old session files load unchanged. The pin is NEW state: e.g. `model_pin: Option<PersistedModelPin>` or a `routing: Option<PersistedRouting { policy, pinned: bool }>`; the route itself is NEVER persisted (resume restores the pin, not the last route — ROUTE-03).
- **Resume**: load_session model-restore phase (session_setup.rs:1674-1728) + `resolve_restored_model` (1729+). Pin restore hooks in here: set the actor's pin state before the first prompt. Precedent for "pin" naming exists: `models.prompt_suggestion` is documented as "Model pin for next-prompt ghost text" (26-config-reference.md:371).
- **Compaction**: side calls use `reconstruct_full_config` (compaction.rs:146, 1072; recap.rs:525, 750; turn_summary.rs:68; helpers/session_compact.rs:592/733 sets `model: Some(sampling_config.model...)`). If routing mutates what `reconstruct_full_config` returns, compaction/recap/title inherit the routed model — a decision the planner must make explicitly. Recommendation: side calls use the **base (pinned or default) model**, not the route; implement by having the route applied only in `prepare_sampler_for_turn` (main-loop path) rather than inside `reconstruct_full_config`, or by a `for_side_call` flag. Note `models.session_summary` default is `deepseek-flash` (default_models.json) — titles already run on a cheap model by design.
- **Subagents**: `resolve_effective_model_config` precedence (subagent/mod.rs:~648-660 doc, verified): runtime override (goal role/persona) > `[subagents.models]` per-agent pin (`ctx.subagent_model_overrides`, config.rs:825) > `AgentDefinition.model` (`ModelOverride::Override`) > inherit parent (`read_parent_sampling_config`, mod.rs:~744 — returns parent's live SamplerConfig + parent catalog id). Subagent usage folds into the session ledger by model via `record_subagent` (usage.rs:133-140; chat-state actor/mod.rs:208-213). ROUTE-08 "subagents route only if configured" ⇒ default NO routing in the subagent spawn path; an opt-in would be another layer in this precedence chain.
- **Headless**: model/effort applied once via `apply_headless_model_and_effort` (headless.rs:~1290) = ACP set_session_model/set_config_option — under ROUTE-03 this creates a pin (CLI `--model` = explicit user choice). `session_model` latched at `begin_session` (headless.rs:205) for cost — with routing, the served model can differ per turn; ROUTE-07 needs the served model/provider in the result JSON.
- **Goal loop / auto-mode classifier**: separate aux-model plumbing (`resolve_aux_sampler_config`, `[auto_mode].classifier_model` slug, sampler_turn.rs:~790-870) — routing must not touch these side channels.

### 6. ACP surface

- Config options: `session/new` + `session/load` responses carry typed `configOptions` ("standard ACP, not an `open-build/` extension. Change a live option with `session/set_config_option`" — 15-agent-mode.md:165). Built by `build_acp_config_options` (session_config.rs:111-180): a `select` option per config id, `CONFIG_ID_MODEL` with `SessionConfigOptionCategory::Model`, `CONFIG_ID_REASONING_EFFORT` with `ThoughtLevel`. `model_routing` becomes a third select (`off|low|high|auto` — matching the policy enum; `cheap|strong|unpin` are `/route`-command verbs, decide whether the ACP select mirrors them or only the four policies).
- Handler: `handlers/config_option.rs::apply` matches `config_id.0.as_ref()` — add a `CONFIG_ID_MODEL_ROUTING` arm calling into the session actor; unknown ids already error ("unknown config option: {other}").
- Leader/follower: `leader/server.rs:810 extract_model_id_from_set_config_option` intercepts `model` config-option envelopes for leader bookkeeping — check whether a `model_routing` envelope needs analogous treatment (probably not; it does not change the served-model identity used there).
- Ext-method pattern for richer data: `open-build/session/usage` (extensions/usage.rs:28-31 dispatch on `args.method`); namespace renamed from `grok-build/` in Phase 8 (08-04). A `/route` detail view could use `open-build/session/routing` the same way.
- ACP crate: external `agent-client-protocol = "0.10.4"` (workspace Cargo.toml:112) — `SessionConfigOption::select`, `SessionConfigOptionCategory` come from it; no fork needed.

### 7. Phase 9 / Phase 10 assumptions (what the router consumes)

Phase 9 (planned, NOT executed — 5 sequential plans in `.planning/phases/09-.../`) [all CITED from those plans]:
- `ModelInfo.provider_id: Option<String>` stamped on every entry (09-01); built-in provider id is `"deepseek"`.
- New leaf crate `xai-grok-providers`: `ProviderDef`, `HostBinding`, `Origin`, `parse_registry`, `validate_provider_id` (`[A-Za-z0-9._-]{1,64}`).
- Credentials: `load_api_key_for(provider_id)` / `resolve_provider_api_key(provider_id, declared_env_keys)`; `ResolvedCredentials { provider_id, credential_source, bound_origin, credential_required, ... }`; `ModelEntry::credentials_resolvable()` — bool check without executing auth commands (09-02) — this is ROUTE-08's "credential resolves and is bound" guard.
- Binding rides ONLY on `SamplerConfig` (`provider_id`, `bound_origin`, `credential_required`, `provider_is_builtin`, `allow_local_provider`); `reconstruct_full_config` re-stamps it from `ModelsManager` each turn (09-03 decision #9) — a cross-provider route therefore MUST re-resolve the target `ModelEntry` and re-stamp, never reuse the session's credential/origin (C3).
- Qualified identity: `provider/model` resolution via `resolve_qualified_catalog_key`; session persistence stays the resolved catalog key; NO `provider_id` in `Summary` (09-02 decision) — the pin field Phase 11 adds should follow the same rule (catalog key only; provider re-resolved from the catalog at load).
- Status/headless identity: `StatusLineModel.provider` + headless `"model"`/`"provider"` fields (09-04) — Route item and ROUTE-07 build on these.
- `RouteTarget.origin`/`credential` fields (ROUTE-01) map to `HostBinding`/`ResolvedCredentials` from this crate.

Phase 10 (NOT planned — no phase dir; requirements only):
- Capability table per ADAPT-01 (family, limits, reasoning support/efforts, tool policies, cache mechanics, sampling policies, request caps) with `Generic` defaults [CITED: REQUIREMENTS.md:131]. The router's eligibility (context window fit, effort/thinking applicability, reasoning-drop policy for cross-provider) should consume it, but today only `ModelInfo` fields exist (`context_window`, `model_family`, `agent_type`, `reasoning_efforts`, `supports_reasoning_effort`). Plan 11-01 should define a thin `RouteEligibility` input struct fed from `ModelInfo` now, swappable to the capability table when Phase 10 lands.
- Cross-provider reasoning drop with a visible note is a Phase 10 behavior (STATE locked decision) — Phase 11 cross-provider routes depend on it; if Phase 10 slips, restrict routing targets to same-`model_family` (which is also the ROUTE-08 default guard).

## Integration Points (where new code attaches)

| # | File (exact) | Symbol | Change |
|---|--------------|--------|--------|
| 1 | `xai-grok-shell/src/agent/config.rs` | `Config` (models table parse) | `[models.routing]` section: `policy` (off/low/high/auto), `cheap`/`strong` catalog ids, cross-family opt-in flag, subagent opt-in; fail-closed on unknown values (D1-class pitfall from Phase 9: unknown field = fatal) |
| 2 | NEW `xai-grok-shell/src/session/routing/` | `RoutingPolicy`, `RouteTarget`, `RouteDecision { catalog_id, reason, ... }`, `classify_turn` (pure), `eligibility` guards | The router core |
| 3 | `xai-grok-shell/src/session/acp_session_impl/turn.rs:475` | `handle_prompt` | One decision per user prompt at entry; store on actor; clear/replace at next prompt; emit breadcrumb |
| 4 | `xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:1017/637` | `prepare_sampler_for_turn` / `reconstruct_full_config` | Apply held `RouteDecision`: same-provider → override model slug/effort/thinking on the reconstructed config; cross-provider → rebuild from target `ModelEntry` via `sampling_config_for_model`-style resolution (+ Phase 9 binding stamp) |
| 5 | `xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:2192` | `record_response_token_usage` | Key the ledger by served catalog id (route decision's `catalog_id`, else `models_manager.catalog_key(...)`) |
| 6 | `xai-grok-shell/src/session/persistence.rs:1133+` | `Summary` | Additive pin/routing field(s), `serde(default)` |
| 7 | `xai-grok-shell/src/agent/mvp_agent/session_setup.rs:1674-1790` | load_session model-restore | Restore pin; never restore a route |
| 8 | `xai-grok-shell/src/agent/handlers/model_switch.rs:29` + pager `SetDefaultModel`/`SwitchModel` dispatch | `apply` | `/model` + `/effort` set the session pin (both pager paths already funnel through `SetSessionModelRequest` / effort meta) |
| 9 | `xai-grok-shell/src/agent/session_config.rs:15-16,111` + `handlers/config_option.rs:18` | `CONFIG_ID_*`, `build_acp_config_options`, `apply` | `model_routing` select option + handler arm |
| 10 | NEW `xai-grok-pager/src/slash/commands/route.rs` + `commands/mod.rs:~114` registry + shell `PAGER_COMMAND_KEYS` (slash_commands.rs:419) | `RouteCommand` | `/route [off|auto|low|high|cheap|strong|unpin]`; add "route" to PAGER_COMMAND_KEYS |
| 11 | `xai-grok-status-line/src/config.rs:345` + `context.rs:18` | `StatusLineItem::Route`, `StatusLineContext.route` | Additive enum variant + payload field; schema stays 1 |
| 12 | `xai-grok-shell/src/session/acp_session_impl/status_line.rs:118` | `build_status_context` | Fill `route` (served model, provider, reason) |
| 13 | `xai-grok-pager/src/views/status_line/segments.rs:68` | `compose_builtin` | `Route` arm at the TODO; pin rendered distinctly |
| 14 | `xai-grok-status-line/src/pricing.rs:107` | `for_model` | Strict lookup (drop default fallback) → "unpriced" semantics |
| 15 | `xai-grok-pager/src/app/status_blocks.rs:~230-290` + `headless.rs:329-360` | `model_cost_cell`/`session_cost_cell`, `attach_cost_estimate` | "unpriced" cell render; headless estimate = sum of per-model cells; served model/provider in result JSON |
| 16 | `xai-grok-sampler` | `model_routing.rs`, `SamplerConfig.model_routing`, `route_turn`, `model_routing_policy`, lib re-exports | DELETE (ROUTE-02) + fix the 4 `Default::default()` literals in shell |
| 17 | Docs | `26-config-reference.md` (`models.routing.*` rows, hand-edited + config_docs tests), `25-status-line.md` (Route item + guide-sync test), `14-headless-mode.md` (pricing/unpriced), `04-slash-commands.md` (`/route`) | Required by repo rules (AGENTS.md §8) |

## Recommended Approach per Success Criterion

**SC1 (off by default; one decision per prompt held across rounds):** `RoutingPolicy` default `Off` at every layer (config default, `SamplerConfig` field deleted so nothing can smuggle a policy). Decision made once in `handle_prompt` BEFORE the rounds loop (turn.rs:~1288, beside the existing `let turn_model_id = self.current_model_id().await;`), stored in an actor field (e.g. `active_route: RefCell<Option<RouteDecision>>` — synchronous snapshot pattern used elsewhere; `RefCell` borrows "never held across `.await`" per compaction.rs:148-149 comment). `prepare_sampler_for_turn` applies it every round, so retries/resubmits (rate-limit wait loop re-calls `prepare_sampler_for_turn`, sampler_turn.rs:1755-1758) automatically keep the same target — this is what makes C1 (cache thrash) structurally impossible within a turn. Default-off proof: a pty/unit test that a stock session sends byte-identical requests with routing absent (doom_check-style fixture discipline exists for the Chat arm per STATE Phase 7 notes).

**SC2 (pins):** Treat ANY explicit user selection (`/model`, `/effort`, `--model`, ACP `set_config_option model|reasoning_effort`, settings modal) as pin-setting — they all funnel through `model_switch::apply`, so set the pin there (one choke point) with a "source" enum to distinguish user-explicit from internal restore/auto-switch (`resolve_restored_model` family fallbacks and `context_window_after_overflow` persistence must NOT create pins). Pin check is the first eligibility guard (ROUTE-08) and short-circuits the classifier. Persist as an additive `Summary` field; restore in load_session before first prompt; `/route unpin` (and a flag, e.g. `--no-model-pin` or `/route auto` after unpin — planner's call; requirement says "one command/flag") clears it.

**SC3 (/route + ACP):** Pager-local slash command for display (it already has model state + can query the shell); mutations go through ACP `session/set_config_option` `model_routing` so TUI and external ACP clients share one path (mirrors how `/model` uses `SetSessionModelRequest`). The "last/next decision and reason" display needs read access to the actor's `RouteDecision`: an `open-build/session/routing` ext method following `open-build/session/usage` (extensions/usage.rs) is the cleanest precedent. `/route off` is one keystroke-reversible because policy lives in one actor field + config.

**SC4 (Route item + breadcrumb):** Follow the TODO in segments.rs exactly. Payload: `StatusLineRoute { served_model: Option<String>, provider: Option<String>, reason: Option<String>, pinned: bool }` (additive, snake_case like its siblings per context.rs:7). Segment renders only when `ctx.route` is present; pin shown distinctly (e.g. `model•pin` vs `model·routed(reason)`). Breadcrumb: `unified_log::info("turn.routed", sid, {policy, catalog_id, reason})` at decision time — fires regardless of the item.

**SC5 (per-model cost + guards):** Ledger keyed by served catalog id (Integration #5). One pricing function shared: keep `PricingTable::cost_usd` as the single estimator, make lookup strict, and add an `Unpriced` variant to the pager's existing `CostCell` enum rendering "unpriced" (status_blocks.rs:~227 already has the cell abstraction: `Reported | Estimated | Unavailable` — extend or rename). Headless `attach_cost_estimate` sums per-model cells (reported wins per row; a row with neither reported nor table price contributes nothing and marks the total unpriced/partial — planner decides exact JSON; `estimate: true` stays whenever any row is estimated). Mixed-model total = sum of rows is already the `/usage` invariant (`session_cost_cell`) — reuse it for headless so TUI/headless "agree exactly" (ROUTE-07) by construction. Guards: pure fn `check_eligibility(target, session_facts) -> Result<(), SkipReason>`; every `SkipReason` recorded via unified_log + surfaced in `/route` "last decision reason"; routing NEVER returns an error to the turn (fall through to base model).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Turn classification | New heuristic engine | Port/extend `classify_turn` from the deleted sampler module (pure fn, 16 tested heuristics) | Already pure, local, tested; ROUTE-02 mandates pure/local |
| Cross-provider config assembly | Manual SamplerConfig field copying | `sampling_config_for_model` (agent/config.rs:4332) + `resolve_credentials` + Phase 9 binding stamp | 30+ fields (headers, compression, backend, mtls, caps); the aux-model path already proves the pattern |
| Model id resolution | String matching | `ModelsManager::resolve_catalog_key` / `catalog_key` / Phase 9 `resolve_qualified_catalog_key` | Wire slug vs catalog key vs `provider/model` ambiguity is already solved and tested |
| Per-model cost math | New estimator | `PricingTable::cost_usd` + `model_cost_cell`/`session_cost_cell` | One function keeps TUI/headless/`/usage` from disagreeing (ROUTE-06/07 explicitly require agreement) |
| Context-fit check | New token counter | `xai_chat_state::estimate_conversation_tokens` + reserve constant pattern (`CLASSIFIER_REQUEST_TOKEN_RESERVE`) | Same estimator the permission classifier uses |
| Config option plumbing | Custom RPC | `acp::SessionConfigOption::select` + `session/set_config_option` | Standard ACP; clients (Zed etc.) already render selects |

## Common Pitfalls (mapped to ROADMAP Phase 11 pitfall IDs)

- **C1 cache-destroying route thrash:** Decision must be per-PROMPT, never per-round. Structural risks found in code: (a) the rate-limit retry loop re-calls `prepare_sampler_for_turn` (sampler_turn.rs:1755) — a naive "classify inside prepare" would re-route mid-turn; (b) Length-salvage continuation and stop-hook continuations re-enter `process_conversation_turn` within one prompt (see `MAX_TRANSIENT_RETRIES_PER_PROMPT` comment, sampler_turn.rs:22-25) — the held decision must survive these; (c) mid-turn model switches (`model_switch::apply`) invalidate the decision — a pin created mid-turn must cancel the active route immediately. DeepSeek prefix-cache discipline is prompt-template guidance (`<deepseek_model>` section per AGENTS.md §2) — a model switch mid-conversation already costs the cache; one switch per prompt is the floor.
- **C2 pin/resume:** Pin must survive resume but the route must NOT (ROUTE-03). Traps: `resolve_restored_model`'s family fallback and `context_window_after_overflow` (sampler_turn.rs:1636-1676) both persist `CurrentModel` WITHOUT being user choices — if "persisted model == pin" is the encoding, these create phantom pins. Use an explicit pin field with a source distinction. Old session files must load (serde default) — `Summary` field discipline is `#[serde(default, skip_serializing_if = "Option::is_none")]`.
- **C3 cross-provider route ≠ model string:** A `ConversationRequest.model` override exists (sampler client.rs:1073) and is a TRAP here: it changes only the wire slug while keeping the session's base_url/credential/headers/backend. For a same-provider route it is insufficient too (effort menu, context window, headers differ per `ModelEntry`). Always apply routes at the `SamplerConfig` level via full re-resolution; Phase 9's binding (credential↔origin) makes a mismatched combination fail closed at `SamplingClient::new`/`build_json_request` [CITED: 09-03-PLAN.md:157-158] — routing must re-resolve credentials per target, never carry the session key across origins (also an egress/key-leak gate concern: `key-leak-check.sh`).
- **C4 whole-session single-model pricing:** Live in code at headless.rs:329-360 (`attach_cost_estimate` prices all buckets with one `session_model`) and in the status line's `fill_estimated_cost` (single `ctx.model.id`). `/usage` already does it right (per-row sum). Fix both consumers to per-row pricing; keep provider-reported `cost_usd_ticks` authoritative per row.
- **C5 headless/resume/compaction/subagent paths:** Enumerated side-call sites that would silently inherit a route if it is applied inside `reconstruct_full_config`: compaction.rs:146/1072, recap.rs:525/750, turn_summary.rs:68, session_compact.rs:592/733, goal_* helpers, batch_memory_dream.rs:80, permission classifier + image-describe aux path. Recommendation: apply the route in `prepare_sampler_for_turn` only (main-loop), leaving `reconstruct_full_config` route-free; subagents inherit the parent's BASE model (their override chain already exists; routing opt-in per ROUTE-08).
- **M3 route visibility:** A silent route is a trust failure. Three surfaces minimum: status item (opt-in), turn-log breadcrumb (always), `/route` last-decision (on demand). The pager's `model_changed` notification path exists but fires on session model changes — do NOT reuse it for per-turn routes (it would churn the model state UI); a dedicated notification or transcript annotation on route CHANGE is safer.
- **D14 unknown pricing:** The current `for_model` default-fallback (pricing.rs:104-112) is the anti-pattern the amended decision reverses. Inverting it touches: `/usage` cells, status-line estimate, headless estimate, `unknown_model_falls_back_to_the_labelled_default` test, and BOTH user-guide pages (25-status-line.md#pricing, 14-headless-mode.md:207-215). Guide-sync tests exist for the status-line payload type — update guides in the same edit.
- **Naming collision:** "routing slug" already means wire model id throughout shell code/comments. Name new types `RouteTarget`/`RoutingPolicy`/`RouteDecision` and never reuse "slug" for catalog ids.
- **Config fail-closed:** Phase 9's D1 pitfall (typo silently falling back) applies equally to `[models.routing]`: unknown policy value or unresolvable `cheap`/`strong` catalog id must be fatal-at-load or a visible warning with routing disabled — never a silent guess (mirror 09-01's `deny_unknown_fields` discipline).

## Runtime State Inventory (refactor-adjacent phase)

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| Stored data | Session files (`Summary` JSONL) carry `current_model_id` + `reasoning_effort`; no routing/pin fields exist | Code edit only: additive serde-default pin field; old files load; NO data migration |
| Live service config | None — no external service holds model/route state (verified: no n8n/DB analog; sessions are local JSONL) | None |
| OS-registered state | None — verified: routing touches no scheduler/launchd/systemd surface | None |
| Secrets/env vars | Route targets resolve credentials through existing `resolve_credentials`/Phase 9 store; NO new env var or secret key introduced; `DEEPSEEK_API_KEY`/`OPEN_BUILD_API_KEY` unchanged (default_models.json env_key list) | None; ensure route reasons/logs never contain keys (BIND-07 discipline) |
| Build artifacts | Deletion of `model_routing.rs` changes `xai-grok-sampler` public API — downstream crates recompile; no stale artifact risk with shared `CARGO_TARGET_DIR` | Normal rebuild; run full gate once at phase end |

## Code Examples (verified patterns to follow)

### Per-round config re-stamp (the route application seam)
```rust
// Source: crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:1017-1028 (verbatim)
pub(crate) async fn prepare_sampler_for_turn(&self) {
    self.refresh_token_if_expired().await;
    let mut sampler_config = self.reconstruct_full_config().await;
    if self.tool_context.task_output_token_budget.is_some()
        || self.tool_context.sampler_retry_only_before_output
    {
        sampler_config.doom_loop_recovery = None;
    }
    // Carry over the session's per-chunk idle timeout via `SamplerConfig.idle_timeout_secs`
    sampler_config.idle_timeout_secs = Some(self.inference_idle_timeout.as_secs());
    self.sampler_handle.update_config(sampler_config);
}
```

### Catalog-key (not slug) identity at a persistence boundary
```rust
// Source: crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:1657-1660 (verbatim)
// The summary and clients key models by catalog id, not by the routing slug `cfg.model` may hold
let model_id = self
    .models_manager
    .catalog_key(&cfg.model)
    .unwrap_or_else(|| acp::ModelId::new(cfg.model.clone()));
```

### Reported-cost-wins per-model cell (the ROUTE-06 pricing spine, already exists)
```rust
// Source: crates/codegen/xai-grok-pager/src/app/status_blocks.rs (model_cost_cell, verbatim)
fn model_cost_cell(model_id: &str, m: &PromptUsageModel, pricing: &PricingTable) -> CostCell {
    if let Some(ticks) = m.cost_usd_ticks {
        return CostCell::Reported(ticks_to_usd(ticks));
    }
    match pricing.cost_usd(model_id, &status_line_usage(m)) {
        Some(estimate) => CostCell::Estimated(estimate),
        None => CostCell::Unavailable { partial: m.cost_is_partial },
    }
}
```

### ACP config-option registration (the `model_routing` mirror pattern)
```rust
// Source: crates/codegen/xai-grok-shell/src/agent/session_config.rs:15-16,131-134 (verbatim)
pub(crate) const CONFIG_ID_MODEL: &str = "model";
pub(crate) const CONFIG_ID_REASONING_EFFORT: &str = "reasoning_effort";
// ...
options.push(
    acp::SessionConfigOption::select(CONFIG_ID_MODEL, "Model", current_value, values)
        .category(acp::SessionConfigOptionCategory::Model),
);
```

### Unified-log turn breadcrumb (the M3 fallback surface)
```rust
// Source: crates/codegen/xai-grok-shell/src/agent/handlers/model_switch.rs:37-41 (verbatim)
xai_grok_telemetry::unified_log::info(
    "model changed",
    Some(args.session_id.0.as_ref()),
    Some(serde_json::json!({"model": args.model_id.0.as_ref()})),
);
```

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[cfg(test)]` unit + `tests/` integration (no external test runner); pty e2e via `xai-grok-pager-pty-harness` |
| Config file | workspace `Cargo.toml`; gate script `scripts/test-gate.sh` (+ `test-gate.expected` counts) |
| Quick run command | `flock -w 900 /tmp/team-build.lock cargo test -p <crate> --lib <filter>` (team-rule build lock) |
| Full suite command | `flock -w 900 /tmp/team-build.lock cargo test --workspace --no-fail-fast` (phase end only; ~32k tests; disk-guard first) |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| ROUTE-01 | `[models.routing]` parse, defaults off, fatal on junk, no hardcoded ids | unit | `cargo test -p xai-grok-shell --lib routing` (+ `config_tests.rs`) | ❌ Wave 0 |
| ROUTE-02 | one decision per prompt held across rounds; sampler opinion gone | unit + actor integration | `cargo test -p xai-grok-shell --lib session::routing` / `acp_session_tests` | ❌ Wave 0 (delete sampler's 12 routing tests with the module) |
| ROUTE-03 | pin wins; persists; resume restores pin not route | unit + persistence round-trip | `cargo test -p xai-grok-shell --lib persistence` / `session_setup` tests | ❌ Wave 0 |
| ROUTE-04 | `/route` verbs + ACP option round-trip | pager unit + shell handler unit | `cargo test -p xai-grok-pager --lib slash` ; `cargo test -p xai-grok-shell --lib config_option` | ❌ Wave 0 |
| ROUTE-05 | Route item renders; schema stays 1; breadcrumb emitted | unit + guide-sync | `cargo test -p xai-grok-status-line` ; `cargo test -p xai-grok-pager --lib status_line` | ❌ Wave 0 (guide-sync test exists and must be updated same-edit) |
| ROUTE-06 | ledger keyed by catalog id; unpriced strict; total = sum rows | unit | `cargo test -p xai-chat-state --lib usage` ; `cargo test -p xai-grok-status-line --lib pricing` ; `cargo test -p xai-grok-pager --lib status_blocks` | ✅ files exist (semantics change; `unknown_model_falls_back...` inverts) |
| ROUTE-07 | headless JSON served model/provider + rows; `estimate: true` | integration | `cargo test -p xai-grok-pager-bin --test headless_loop_items` ; `cargo test -p xai-grok-pager --lib headless` | ✅ exist (extend fixtures) |
| ROUTE-08 | guards skip with reason, never error; subagents opt-in | unit | `cargo test -p xai-grok-shell --lib routing::eligibility` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** targeted `cargo test -p <crate> --lib <filter>` + `cargo check -p xai-grok-pager-bin --message-format=short` (all under the flock).
- **Per wave merge:** crate-level `cargo test -p xai-grok-shell -p xai-grok-pager -p xai-grok-status-line -p xai-chat-state -p xai-grok-sampler`.
- **Phase gate:** `scripts/test-gate.sh` (refresh `test-gate.expected` ONLY on a fully green run, per Phase 9 notes decision #14) + `scripts/check-egress.sh --strict` + `scripts/key-leak-check.sh` + branding test if user-facing output changed (`cargo test -p xai-grok-pager-bin --test branding_surface`).

### Wave 0 Gaps
- [ ] `xai-grok-shell/src/session/routing/` test module — classifier + eligibility + decision-hold tests
- [ ] Persistence round-trip test for the pin field (old-file-loads-without-pin fixture)
- [ ] Headless fixture with a mixed-model ledger (two `modelUsage` rows, one unpriced)
- None require new frameworks; all cargo-native.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| cargo/rustc | everything | ✓ | 1.94.0 (pinned rust-toolchain.toml — do not bump) | — |
| protoc | workspace build | ✓ | libprotoc 36.2 (`/usr/bin/protoc`) | — |
| flock (`/tmp/team-build.lock`) | heavy builds (team rule) | ✓ (util-linux) | — | serialize manually |
| Live DeepSeek key | end-to-end routed-turn smoke | not verified this session | — | wiremock/mock-inference (`xai-grok-test-support`) covers all automated tests; live smoke is a human checkpoint |
| Phase 9 execution | `provider_id`, credentials API, binding | ✗ (planned only) | — | Plan 11-01 codes against `ModelInfo` as-is; router consumes an internal `RouteEligibility` seam swappable when Phase 9 lands |
| Phase 10 execution | capability table, reasoning-drop | ✗ (not planned) | — | Restrict v0.2.0 routing to same-`model_family` (already the ROUTE-08 default) |

**Missing dependencies with no fallback:** none blocking (Phase 9/10 gaps have documented fallbacks above).

## Security Domain (security_enforcement: true, ASVS L1, block-on: high)

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | yes (indirect) | Route targets resolve credentials ONLY through existing `resolve_credentials`/Phase 9 per-provider store; routing adds no credential path |
| V4 Access Control | yes | Key-to-host binding: a route must never pair provider A's credential with provider B's origin; Phase 9's `SamplingClient::new`/`build_json_request` enforcement fails closed [CITED: 09-03-PLAN.md:157-158] |
| V5 Input Validation | yes | `[models.routing]` values and `/route` args validated fail-closed (unknown policy ⇒ fatal/off+warning, never silent default); strict charset via Phase 9 `validate_provider_id` for any provider-qualified target |
| V6 Cryptography | no | None touched |
| V7 Error/Logging | yes | Route reasons/breadcrumbs must never contain keys or full URLs with query strings (BIND-07 discipline; `key-leak-check.sh` gate) |
| V14 Config | yes | Additive `Summary` field with serde default; old session files load; no schema_version bump on the status payload |

### Known Threat Patterns for this stack
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Cross-provider credential leak via route | Information Disclosure | Per-target `resolve_credentials`; Phase 9 binding fails closed; no credential field on `RouteTarget` beyond a source id |
| Route reason/log leaks key material | Information Disclosure | unified_log context carries catalog ids and enum reasons only; canary test |
| Config injection of a routing target pointing at an attacker origin | Tampering | Targets are catalog ids only — resolution goes through the validated registry; no URL accepted in `[models.routing]`; egress gate unchanged |
| Silent downgrade to a cheaper model (integrity of service) | Repudiation/Tampering | M3 visibility: breadcrumb always, `/route` last-decision, pin always wins |

## Package Legitimacy Audit

No external packages are added by this phase (pure in-tree Rust; `agent-client-protocol 0.10.4` already a workspace dependency). Audit: **none required** — planner must not introduce new crates.io dependencies; if one is proposed (e.g. a classifier library), gate it behind `checkpoint:human-verify` per protocol.

## Contradictions: ROADMAP/STATE vs Code (trust the code)

1. **STATE.md line 71 "the sampler-side routing opinion is deleted"** — FALSE as of HEAD `f06e6bb0`: `xai-grok-sampler/src/model_routing.rs` exists in full (read this session), wired via `SamplerConfig.model_routing` and `route_turn` (dormant: zero callers, all sites `Default::default()`). This is a *goal-state* decision (ROUTE-02 verbs it as a Phase 11 action); the deletion is Phase 11 work, not a precondition.
2. **Phase brief's "status-line items (xai-grok-workspace/src/status_config.rs)"** — WRONG file: that module is workspace-daemon timing config (`OPEN_BUILD_WORKSPACE_*`). Real stack documented above (`xai-grok-status-line` + pager segments/policy + shell build_status_context).
3. **Pricing fallback vs D14-amended** — pricing.rs today deliberately prices unknown models at DeepSeek v4-pro defaults; D14-amended/ROUTE-06 require "unpriced" with no estimate. The inversion touches 2 user-guide pages, 1 existing test, and 3 consumers; treat as an explicit behavior-change task, not a bugfix.
4. **"Depends on Phase 9, Phase 10"** — Phase 9 is planned (5 plans, unexecuted); Phase 10 has NO plans (`.planning/phases/` contains only 07, 08, 09, 12). Phase 11 planning must either hard-gate on their execution or adopt the fallbacks in Environment Availability. STATE shows Phase 8 itself only finishing (08-05 Task 3 gate in progress).
5. **Ledger keying** — ROADMAP says cost is "priced from UsageLedger.by_model keyed by served catalog id"; code keys by provider-reported wire id with slug fallback (mutations.rs:453-462). Invisible today (built-in ids coincide), wrong as soon as routes or provider-scoped models exist.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Phase 9 ships `ModelInfo.provider_id`, `ResolvedCredentials.bound_origin`, `credentials_resolvable()` exactly as its plans state (plans unexecuted; shapes may shift during execution) | §7, ROUTE-01/08 | Router's eligibility seam needs rework; mitigated by the thin `RouteEligibility` input struct |
| A2 | Phase 10's capability table will expose context-window/reasoning facts the router can consume; until then `ModelInfo` fields suffice | §7 | Cross-family routing stays opt-in/disabled longer |
| A3 | `[ASSUMED]` `acp::SessionConfigOptionCategory` in agent-client-protocol 0.10.4 has a suitable category for `model_routing` (Model/ThoughtLevel observed; others not enumerated this session) | §6 | Use an existing category or omit `.category(...)`; low impact |
| A4 | DeepSeek responses echo the requested wire model id in `assistant.model_id` (sampler takes `payload.model` from the response, client.rs:1150/1294); not re-verified against live API this session | ROUTE-06 | Ledger keying fix must not rely solely on the echoed id — prefer the held RouteDecision's catalog_id |
| A5 | `/route` as a pager builtin + ACP config option is acceptable UX for "shows policy, targets, last/next decision, and reason" without a dedicated modal | SC3 | Planner may need a small pager view; requirement text permits a text reply |
| A6 | Pin field name/shape in `Summary` is planner discretion (no locked name exists anywhere read this session) | SC2 | None — additive serde field |

## Open Questions for the Planner

1. **Side-call policy:** do compaction/recap/title/goal-classifier calls keep the BASE model (recommended) or follow the route? Determines whether the route is applied in `prepare_sampler_for_turn` (main-loop only) vs `reconstruct_full_config` (everything). C5.
2. **Cross-provider in v0.2.0:** gate cross-family routes on Phase 10's reasoning-drop landing, or ship routing same-family-only first (a one-flag expansion later)? STATE's locked decision on reasoning drop is Phase 10 scope.
3. **`RouteTarget.pricing_model`:** add a `pricing_model` field to `ModelInfo`/`default_models.json`, or define pricing id = catalog id (current de-facto behavior)? ROUTE-01 lists it explicitly.
4. **`/route` read channel:** `open-build/session/routing` ext method vs piggybacking on `open-build/session/usage`-style response vs pager-local derivation from status payload. Ext method recommended (precedent exists).
5. **Unpriced rendering specifics:** exact strings/JSON — `/usage` row suffix `· unpriced`, headless omission of `estimated_cost_usd` when any row is unpriced vs `unpriced_models: [...]` array. D14 says "shows 'unpriced' with no estimate"; the wire shape is open.
6. **Mid-turn pin creation:** when `/model` lands mid-turn (queued/steer input), does the active route abort-and-reswitch (existing `SwitchModelCompact`/queued-switch machinery) or take effect next prompt? Existing switch semantics suggest next-safe-boundary; document either way.
7. **`cheap`/`strong` defaults:** when `[models.routing] policy` is set but targets are not, fall back to... error? first/last visible catalog entry? REQUIREMENTS says targets are config-resolved catalog ids with no hardcoded vendor ids — recommend fatal-at-load with a clear fix message (mirrors Phase 9 D1 discipline).
8. **Classifier provenance:** port the deleted module's heuristics verbatim (fastest, tested) vs rewrite around catalog capability facts? Recommend port + rename, with a test asserting no `deepseek-*` literal remains in the router.

## Suggested Plan / Wave Breakdown (parallelization is false — strictly sequential)

| Plan | Wave | Scope | Requirements | Depends on |
|------|-----:|-------|--------------|-----------|
| 11-01 | 1 | Config `[models.routing]` + router core (policy enum, RouteTarget resolution from catalog, pure classifier ported, eligibility guards with recorded skip reasons) + DELETE sampler `model_routing.rs` & field & fix 4 literals; unit suites | ROUTE-01, 02(core), 08 | Phase 9 executed (or fallback seam) |
| 11-02 | 2 | Session integration: decision held per prompt in `handle_prompt`, applied in `prepare_sampler_for_turn` (same-provider first, cross-provider re-resolution), ledger keyed by served catalog id, pins set at `model_switch::apply` choke point, `Summary` pin field + resume restore, side-call exclusion | ROUTE-02, 03, 06(keying), C1/C2/C3/C5 | 11-01 |
| 11-03 | 3 | `/route` pager command + registry + PAGER_COMMAND_KEYS + ACP `model_routing` config option & handler + `open-build/session/routing` read ext + unified_log breadcrumb | ROUTE-04, M3 | 11-02 |
| 11-04 | 4 | `StatusLineItem::Route` + `StatusLineContext.route` (additive) + shell fill + pager segment at the TODO + guide sync (25-status-line.md) | ROUTE-05, M3 | 11-02 |
| 11-05 | 5 | Strict pricing ("unpriced"), shared per-model cost fn, `/usage` + headless per-row estimates, headless served model/provider fields, mixed-model agreement tests, docs (14-headless-mode.md, 26-config-reference.md, 04-slash-commands.md), phase gate + `test-gate.expected` refresh on green | ROUTE-06, 07, C4, D14 | 11-02 (and 11-04 for surfaces) |

Each plan ≤15 load-bearing files (Phase 9 file-count rule); team rules apply: one implementer, flock-guarded builds, no commits before reviewer PASS, dependency-manifest edits are ask-gated (none expected).

## Sources

### Primary (HIGH confidence — read from the working tree this session)
- `crates/codegen/xai-grok-sampler/src/{model_routing.rs,config.rs,client.rs,lib.rs}` — dormant routing prototype (read in full / targeted)
- `crates/codegen/xai-chat-state/src/{usage.rs,actor/mutations.rs,actor/state.rs}` — ledger (usage.rs read in full)
- `crates/codegen/xai-grok-status-line/src/{config.rs,context.rs,pricing.rs}` — items enum, payload, pricing (pricing.rs read in full)
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/{sampler_turn.rs,status_line.rs,turn.rs}` — turn pipeline, config re-stamp, usage recording, status fill
- `crates/codegen/xai-grok-shell/src/{session/persistence.rs,agent/session_config.rs,agent/handlers/config_option.rs,agent/handlers/model_switch.rs,agent/config.rs,agent/mvp_agent/{session_setup.rs,acp_agent.rs,subagent_spawn.rs},agent/subagent/mod.rs,extensions/{usage.rs,notification.rs},session/slash_commands.rs}`
- `crates/codegen/xai-grok-pager/src/{slash/commands/{model.rs,effort.rs,usage.rs},slash/registry.rs,app/{status_blocks.rs,status_line_policy.rs,actions.rs,effects/mod.rs,cli.rs,dispatch/...},views/status_line/segments.rs,headless.rs}`
- `crates/codegen/xai-grok-models/default_models.json` (read in full), `xai-grok-shared/src/ui_config.rs`
- `.planning/{ROADMAP.md,REQUIREMENTS.md,STATE.md,config.json}`; docs `user-guide/{25-status-line.md,26-config-reference.md,14-headless-mode.md,15-agent-mode.md}`

### Secondary (MEDIUM confidence — cited planning docs, unexecuted)
- `.planning/phases/09-*/09-01..09-05-PLAN.md`, `09-PLANNING-NOTES.md` — Phase 9 contracts the router assumes (provider_id, binding, credentials_resolvable, qualified resolution, status/headless identity)

### Tertiary (LOW confidence)
- None relied upon; no web sources used (all research is in-repo; no external search providers configured per `.planning/config.json`).

## Metadata

**Confidence breakdown:**
- Current-state map: HIGH — every path/symbol read this session at HEAD `f06e6bb0`
- Phase 9 assumptions: MEDIUM — plans read but unexecuted; shapes may shift
- Phase 10 assumptions: LOW-MEDIUM — requirements text only; no plans exist
- Recommended approach: HIGH for same-provider routing; MEDIUM for cross-provider (gated on Phase 9/10)

**Research date:** 2026-12-15
**Valid until:** 2027-01-14 (stable in-repo research; invalidate immediately if Phase 9/10 execution changes `SamplerConfig`, `ModelInfo`, or `Summary` shapes)
