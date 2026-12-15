# Phase 12 Gray-Area Decisions — Q1 Warmth Oracle, Q2 Manifest Freeze, Q3 USER-DECISION

**Researched:** 2026-12-15 · **Tree:** `83594600` (working tree clean at read time; every path below verified in the committed source, not from RESEARCH.md alone)
**Inputs:** RESEARCH.md, ROADMAP.md Phase 12, REQUIREMENTS.md (ADAPT-02..06/08, QUAL-01), 12-EVAL-UPGRADE-NOTES.md, DECISIONS.md @HEAD, STATE.md locked v0.2.0 decisions, docs/TUNING.md, `xai-chat-state` (request_builder.rs, mutations.rs, state.rs, commands.rs, types.rs), `xai-grok-shell` (sampler_turn.rs, turn.rs, session_mode.rs, model_switch.rs, run_loop.rs), `xai-grok-tools` (registry/types.rs, bridge.rs, implementations/use_tool), `xai-grok-sampling-types` (conversation.rs TokenUsage).

> **Correction to RESEARCH.md §5 (trust the code):** the claim "a late-ready MCP server, a plan-mode toggle, or a backend-search toggle changes the tool array mid-session" is **wrong against the committed tree**. Evidence in Q2 below. This materially changes the Q2 decision.

---

## Q1 — Warmth oracle for the prefix pruner

### What the code actually does today

Two pruner call sites, both in `xai-chat-state`:

1. **API-copy pruner** — `prune_items_for_turn_request` (`actor/request_builder.rs:107-118`), called from `build_conversation_request` on **every request build** (every round of the tool loop). Gated only by `should_prune(total_tokens, context_window)` = `total_tokens > window/2` (`:128-130`). It mutates the **request clone** (not the retained conversation): soft-trims tool results >4000 chars in turns ≥3 from the end, hard-clears (`HARD_CLEAR_PLACEHOLDER`) at ≥10 turns (`PruningConfig::default()`, `types.rs:83-94`). Because turn age advances with each user turn, items progressively cross thresholds → the middle of the request prefix changes between consecutive requests → **incremental prefix-cache busting every time an item ages across a threshold**, with zero warmth consultation. This is the ADAPT-05 violation.
2. **Retained-conversation pruner** — `prune_retained_conversation` (`actor/mutations.rs:339-400`), called from `push_user_message` (`:333`) after **every user turn**. Hard-clears only, on the retained history itself (`HistoryRewrite::RetainedPrune`). Also mutates the mid-prefix source the next request is cloned from. (Positive: it never touches `updates.jsonl`, so replay stays intact.)

**Usage data already retained per round — the key finding:** the chat-state actor already stores the previous response's full usage: `state.last_turn_usage: Option<TokenUsage>` (`actor/state.rs:166`), fed every round by `ChatStateCommand::RecordLastTurnUsage` (`commands.rs:108`, `actor/mod.rs:196-197`) from the shell's `record_response_token_usage` (`sampler_turn.rs:2195-2211` → `handle.record_last_turn_usage(u.clone())`). `TokenUsage` (`sampling-types/src/conversation.rs:821-857`) carries `cached_prompt_tokens`, `cache_creation_prompt_tokens`, and helpers `cache_miss_prompt_tokens()` / `cache_hit_rate()`, **normalized across all three backends** (OpenAI `prompt_tokens_details.cached_tokens`, Messages `cache_read_input_tokens`, DeepSeek `prompt_cache_hit_tokens` — the DeepSeek mapping is live-verified, DECISIONS.md O3). **No timestamp is recorded anywhere today**, and `last_turn_usage` is **in-memory only** (not in the persisted `ChatStateSnapshot`, `types.rs`).

**TTL reality:** Anthropic documents 5 min (1 h extended); OpenAI ~5-10 min; **DeepSeek documents no cache TTL at all** — only hit/miss pricing and the observed hit/miss usage fields. So a time+TTL-only oracle is *undecidable* for the default provider without an assumed constant, while DeepSeek's observed `cached_tokens` is the strongest available evidence. Economics (D14 rate table): a cache-hit input token is 10-50× cheaper than a miss (flash 0.006 vs 0.30; pro 0.044 vs 1.32 per M, peak) — deferring pruning while warm costs the hit rate until the compaction boundary, which is the correct trade.

### Comparison

| Option | Pros | Cons | Complexity | Recommendation |
|--------|------|------|------------|----------------|
| (a) Time+TTL only: `last_request_at` per session + provider TTL from capability table | Matches ADAPT-05 literal text exactly; one new field + one capability field; deterministic | Undocumented TTL for DeepSeek (the default provider) → must assume a constant; lies when the provider never cached (sub-minimum prefix, provider eviction, our own earlier mutation) → defers pruning pointlessly; cannot detect self-inflicted invalidation | 1 new actor field (`last_request_at: Option<Instant>`), clock seam, TTL constant table until Phase 10 — Risk: false-warm deferral grows context toward auto-compact | Rec only if Phase 10's capability table ships a per-provider TTL before 12-04 lands |
| (b) Hybrid: time+TTL **and** observed `last_turn_usage.cached_prompt_tokens` as eviction/confirmation signal | Satisfies ADAPT-05 text (warmth still *derived from* time+TTL) and corrects it with ground truth; `cached==0` on the previous round proves nothing warm exists → prune freely, honestly; `cached>0` + within TTL → defer; **zero new plumbing for the usage half** (`last_turn_usage` already in the actor); works per-backend via the normalized `TokenUsage` | Two signals to combine (small policy table); needs the clock seam anyway; TTL constant still needed for the time half until Phase 10 | 1 new actor field + 1 derived `warmth()` fn + gate changes at 2 call sites — Risk: deferral-until-compaction grows token count (bounded by auto-compact threshold + emergency-overflow override) | **Rec — this is the minimal honest oracle** |
| (c) Leave pruner dumb; change only WHEN it runs (never mid-tool-loop) | Smallest diff; no new state | **Fails ADAPT-05/SC text** — "derives warmth from the last request time and provider TTL" and "runs only when cold or at a compaction boundary"; a user-turn-boundary prune still busts a 10-second-old warm prefix; keeps the incremental age-threshold busting | Gate move only — Risk: requirement non-compliance, cache busting remains | Rec only as the emergency-override sub-rule inside (b), never alone |

### DECISION (Q1): **(b) hybrid oracle, in-memory per session, living in the chat-state actor**

Warmth policy at both prune sites:

```
prune_allowed =
     emergency_overflow                        // preflight-overflow guard: prune regardless, documented
  OR at_compaction_boundary                    // compaction/model-switch already rewrite the prefix
  OR observed_cold                             // last_turn_usage.cached_prompt_tokens == 0 (nothing to bust)
  OR time_cold                                 // now - last_request_at >= provider TTL (or no request yet, or resumed session)
```

- **State lives in-memory in `ChatStateActor`**: the existing `last_turn_usage` + one new `last_request_at: Option<Instant>` stamped in `build_conversation_request`. **Not persisted** — an `Instant` is meaningless across restarts, provider TTLs (≤5 min…1 h) virtually always elapse across a resume, and the oracle self-corrects: a resumed session is *assumed cold* until the first response's `cached_prompt_tokens` proves otherwise. Persisting warmth would be dishonest state.
- **TTL source:** per-provider `cache_ttl_secs` from the Phase 10 capability table; until it lands, an interim per-`ApiBackend` constant (conservative default; DeepSeek gets an assumed short TTL — flagged `[ASSUMED]`, overridable by the capability table later). This keeps 12-04's dependency on Phase 10 soft, not blocking.
- **Reset on model switch**: switch end already runs lossy compaction when families differ (`session/commands.rs` per RESEARCH §5) — a documented boundary; clear `last_request_at`/treat as cold there.
- The observed-cold signal (`cached==0`) is an **eviction/never-warm signal only in the prune-permitting direction**; it never *forces* pruning. `cached>0` never *forces* deferral against emergency overflow.

**Rationale:** ADAPT-05's prohibition is "never mutate the middle of a *warm* prefix." Time+TTL alone can only guess at warmth, and for DeepSeek — the only provider with a documented live smoke (O3) and the default catalog — the TTL is undocumented while the hit/miss usage fields are explicit and already flow into the exact actor that runs the pruner every round. The hybrid is strictly more honest in both directions (prune when provably nothing is cached; defer when provably something is), costs one new field, and its economics match D14's rate table (deferral bills at hit rates 10-50× cheaper than the miss a mid-prefix mutation causes). Keeping state in-memory matches where `last_turn_usage` already lives and avoids persisting a lie across resumes.

### Planner must encode (Q1)

- **Types:** `CacheWarmth` (or a `prune_allowed()` predicate) in `xai-chat-state/src/actor/`; `last_request_at: Option<Instant>` on actor state (NOT on `ChatStateSnapshot`); clock-injection seam (`fn now() -> Instant` or a `Clock` param) for deterministic tests; interim TTL constants keyed by `ApiBackend` with a TODO pointing at the Phase 10 capability field.
- **Gate changes:** `prune_items_for_turn_request` (request_builder.rs:107) AND `prune_retained_conversation` (mutations.rs:339) both consult the oracle; emergency-overflow override documented at both sites; retained pruner additionally restricted to compaction/user-turn boundaries it already has.
- **Tests:** extend the prefix-stability suite (`actor/tests.rs:4708+`, `assert_prefix_stable_pair`): (1) warm (injected clock within TTL, `last_turn_usage.cached>0`) + >50% utilization → requests N→N+1 byte-prefix-stable, pruning deferred; (2) TTL elapsed → pruning applies; (3) `cached==0` observed within TTL → pruning applies; (4) emergency overflow while warm → prunes; (5) resumed/rebuilt actor → cold assumption. Parameterize `serialize_via_public_api` over all three backends now (RESEARCH open question 6 — cheap, catches Phase-7 regressions; the stale "Chat Completions-only now" comment dies with it).
- **Pins:** `should_prune_gating` test stays; new test that the >50% gate alone no longer triggers mutation without the oracle; ADAPT-05 tail (hit ratio visible) — surface `cache_hit_rate()` from the usage ledger in `/usage`/status line (`xai-grok-status-line/src/pricing.rs:69` already models hit/miss rates; the eval harness already records `cache_read_input_tokens`).
- **Config:** if a user TTL override key is added, the config-reference doc rule applies (hand-edit `26-config-reference.md`, `config_docs` tests). Recommend: no new config key in Phase 12 — capability table only.

### Contradiction checks (Q1)

- **ADAPT-05 literal text** ("derives warmth from the last request time and provider TTL"): satisfied — time+TTL is the primary gate; the observed-usage signal only refines it and is permitted (the requirement's prohibition is about *warm* prefixes; `cached==0` is proof of not-warm).
- **DECISIONS.md D11 (locked):** "cache-stable prefix … authored by ONE agent, never parallelized" → plan 12-04 must be single-executor, no worktree split.
- **DECISIONS.md D5 is stale at HEAD** ("ChatCompletions only") — superseded by Phase 7 (Complete 2026-12-14) and STATE.md's locked build order "restore backends". The oracle is backend-agnostic via normalized `TokenUsage`; no conflict once D5's supersession is noted.
- **STATE.md locked:** "Routing is `off` by default; one decision per user prompt, held across all rounds" → no mid-turn model swaps to confuse the oracle; model switch remains user-manual and boundary-documented.
- **ROADMAP pitfall "cache invalidation":** directly addressed; the age-threshold incremental busting identified above is the concrete mechanism the pitfall names.
- No new outbound destination, no key handling change → D10/D13 unaffected.

---

## Q2 — Tool-manifest freeze policy

### What the per-turn rebuild actually does today (verified in committed source)

`prepare_tool_definitions_timed` (`sampler_turn.rs:312-346`) runs every turn: bounded MCP-init wait (full wait only when delivery tools are configured or `McpInitStrategy::Blocking`, `mcp.rs:1061`), then `prepare_tool_definitions_inner` → `bridge.tool_definitions_builtins_only()` (or the `..._inline_mcp()` variant when `mcp_file_forms_hidden()`, keyed on `api_backend`), then `filter_cursor_tools_by_plan_mode`. Called per turn from `turn.rs:2614`; specs assembled at `turn.rs:2866` via `turn_base_tool_specs`.

**Ground truths that reframe the question:**

1. **MCP tools never enter the request array.** `tool_definitions_builtins_only` filters `client_name.contains("__")` (`registry/types.rs:1472-1480`); dynamically registered MCP tools are pushed as `server__tool` (`register_tool`, `types.rs:1954-2005`, namespace MCP). The model reaches MCP tools through the **static `search_tool`/`use_tool` meta-tools** (`implementations/use_tool/mod.rs`: "dispatch to a discovered MCP tool … discovered via `search_tool`"). So a late-ready MCP server changes *dispatch registry + search results (message-level)*, **not the manifest**. (The filter is a self-declared fragile heuristic — TODO at `types.rs:1470`: "breaks if … an MCP server omits the delimiter" — a latent leak path.)
2. **Plan-mode filtering is a NO-OP in this build.** `filter_cursor_tools_by_plan_mode` (`session_mode.rs:23-28`) ignores `_plan_active` and returns `defs` unchanged; the cursor twins are "not compiled into this build" (`:34-43`). Plan mode changes **permissions and prompt mode only**, not the tool ARRAY.
3. **Backend-search filter is stable per model.** `turn_base_tool_specs` drops `web_search` when `backend_search_active()` (`sampler_turn.rs:350-400`); `supports_backend_search` is set only at spawn (`spawn.rs:1716`) and model switch (`model_switch.rs:78-79`); DeepSeek catalog models: `false` (`agent/config.rs:3095`). Flips only at model switch — which already runs lossy compaction when families differ (documented boundary).
4. **`use_tool` inline-vs-file-forms variant** flips only on `api_backend` change = model switch (comment at `sampler_turn.rs:436-440`: "a model switch mid-session keeps the finalized toolset").
5. **Structured-output tool append** (`turn.rs:2878-2887`) fires only when `json_schema` is set — side calls/recap, not main-loop turns.
6. **Remaining genuine mid-session swappers:** agent hot-reload/config change (`agent_rebuild.rs`, user-initiated), the delimiter-heuristic leak (1), and any future code routing the full `tool_definitions()` into a request.
7. **Ordering** is insertion order of a `Vec` behind `RwLock`; dynamic registrations append (and are filtered) → order is stable across turns today, but **nothing tests or enforces any of this**.

**ADAPT-05/ADAPT-06 literal text:** ADAPT-06 ends "the tool manifest does not swap mid-session"; ROADMAP SC4: "the tool manifest never swaps mid-session." Read literally this is a **behavioral invariant**, not a measurement task — option (c) alone does not satisfy it. Today the invariant *happens to hold* on the happy path but is unenforced, unpinned, and re-derived from mutable state every turn.

### Comparison

| Option | Pros | Cons | Complexity | Recommendation |
|--------|------|------|------------|----------------|
| (a) Freeze manifest per model epoch: compute once (after turn-1 MCP wait), memoize, reuse; re-freeze only at documented boundaries | Makes SC4/ADAPT-06 structurally true, not accidentally true; kills the delimiter-heuristic leak class (a mid-epoch registration cannot reach the frozen Vec); removes per-turn rebuild cost; **zero UX cost in this build** — MCP tools were never in the manifest, and late-registered MCP tools stay immediately dispatchable via `use_tool`/`search_tool` (live registry) while the manifest stays frozen | "Defer to next compaction boundary" framing from RESEARCH is moot (nothing to defer) — the policy must instead name the real boundaries (model switch, agent rebuild); memoized state can go stale vs registry if a boundary is missed → needs the boundary list exhaustive + tested | 1 memo slot on SessionActor (`frozen_manifest: Option<(ModelEpoch, Vec<ToolSpec>, Vec<HostedTool>)>`) + boundary invalidation at 2-3 call sites — Risk: missed invalidation boundary silently denies a rebuild | **Rec** |
| (b) Allow exactly one documented mid-session invalidation with a user-visible note | Honest UX when a swap is unavoidable | Budgets an event that **does not exist in this build** (late MCP never touches the array); adds a counter + note plumbing for nothing; weaker than the requirement's literal "never swaps" | Counter + notification path — Risk: requirement non-compliance read | Rec only if a future build routes MCP defs into the array (then pair with (a)) |
| (c) Status quo + measurement only in Phase 12 arms | Zero code risk; arms measure cache-hit delta as-is | Fails SC4/ADAPT-06 literal text; leaves the invariant unprotected against the fragile `__` heuristic, cursor-twin re-enablement, and agent-rebuild churn; measurement without enforcement is Phase-13-shaped, not Phase-12-shaped | none — Risk: requirement gap carried to audit | Rec only as the *measurement companion* to (a): record `cache_read_input_tokens` per arm to prove the freeze's value |

### DECISION (Q2): **(a) freeze per model epoch + pinned golden tests, with (c)'s measurement as the arm-side companion**

- **Freeze:** compute the effective tool specs (`turn_base_tool_specs(&prepare_tool_definitions...)`) once per (session, model epoch) — after the turn-1 MCP wait — memoize on the session actor; subsequent rounds/turns reuse the frozen `Vec<ToolSpec>` byte-for-byte (order included). The per-turn rebuild path remains but runs **only at re-freeze boundaries**.
- **Documented re-freeze boundaries (exhaustive):** (1) model switch — already paired with lossy compaction + precedent for a visible note (STATE.md: "Cross-provider reasoning drops with a visible note"); (2) agent hot-reload/config change — user-initiated, emit a visible note, count as boundary; (3) session start / session-load. **Compaction is NOT a tool boundary** (manifest is orthogonal; do not re-freeze there — RESEARCH's "defer late MCP to compaction" is unnecessary because late MCP never enters the manifest).
- **Plan mode:** keep enforcement permission-only; the no-op filter stays a no-op **and gets a pin test** so a future re-enablement (cursor twin) cannot silently swap the array without going through the boundary machinery.
- **Late MCP:** no deferral mechanism needed. MCP tools remain live-dispatchable mid-epoch (registry + `search_tool`); only the advertised manifest is frozen — which for this build changes nothing the model ever saw.
- **Harness arms:** keep `cache_read_input_tokens` / hit-rate per arm in the 12-06 matrix (already recorded by `stats.py:47-52`) so the freeze's cache benefit is measured, satisfying the (c) instinct inside SC5.

**Rationale:** The committed tree already routes MCP dynamism through meta-tools and keeps the manifest builtins-only, so the freeze costs no UX and no functionality — it converts an accidentally-true, untested invariant into a structural one, exactly what ADAPT-06/SC4's literal "never swaps mid-session" demands, and it simultaneously closes the fragile `__`-delimiter leak path and the ROADMAP "reordered tools" pitfall (memoized Vec = frozen order). Option (b) budgets an invalidation event that provably cannot occur in this build; option (c) alone fails the requirement text.

### What a golden-request test would pin (Q2)

1. **Tools-array byte stability:** extend the `xai-chat-state` prefix-stability pattern (`assert_prefix_stable_pair`, `actor/tests.rs:4708+`) to compare the **serialized `tools` array**, not just messages: request N and N+1 within an epoch carry byte-identical `tools`.
2. **Session-level integration (late MCP):** multi-turn session; register a `server__tool` (and a hostile no-delimiter dynamic tool) after turn 1; assert turn 2's serialized `tools` is byte-identical and contains neither.
3. **Plan-mode toggle:** activate/deactivate plan mode mid-session; assert `tools` byte-identical (pins the no-op seam) and that permission enforcement still differs (behavior lives outside the array).
4. **Model switch pairing:** switch models mid-session; assert the array MAY change **and** that the change co-occurs with the compaction/visible-note path (pin the pairing, not just the swap).
5. **Wire-level golden:** wiremock body matcher in `xai-grok-sampler/tests/*_wire.rs` asserting the `tools` JSON blob of round 2 is a byte-prefix-identical blob of round 1 for a two-round tool loop (per backend where fixtures exist).
6. **Structured-output append:** main-loop turn with `json_schema: None` never appends `STRUCTURED_OUTPUT_TOOL`; a side call does (isolated request).
7. **Messages variant lock:** for a Messages-backend model, the `use_tool` inline-forms variant is chosen at freeze and cannot flip mid-epoch.

### Contradiction checks (Q2)

- **ADAPT-06 literal text / ROADMAP SC4:** satisfied structurally by freeze; (c) alone would fail audit.
- **DECISIONS.md D11:** manifest freeze is cache-stable-prefix work → same single-agent, never-parallelized constraint as Q1; 12-04 should be one executor for both.
- **STATE.md Phase-7 notes:** "model switch mid-session keeps the finalized toolset" (sampler_turn comment) and Messages-default decisions are consistent with per-epoch re-freeze; "cross-provider reasoning drops with a visible note" is the precedent for the agent-rebuild note.
- **RESEARCH.md §5 contradiction:** resolved in favor of the code (MCP/plan-mode do not swap the array today). The planner should correct this in 12-CONTEXT/plan prose so the freeze isn't justified by a false premise — justify it as enforcement + leak-class closure instead.
- **No new config keys, no egress change, no key handling** → D10/D13, config-doc rule unaffected.
- **QUAL-01 interaction:** the harness passes `--no-plan --no-subagents --disable-web-search` (`harness.py:807-819`), so eval arms never exercise plan-mode/backend-search swaps — the freeze's value shows up as cache-hit-rate stability across rounds, measurable via the existing `cache_read_input_tokens` field.

---

## Q3 — Gateway targets/keys for Anthropic- and OpenAI-family matrix arms

## ⚠ USER-DECISION REQUIRED — NOT DECIDED HERE

Two locked rules put this out of subagent scope: **egress stop-and-ask** (AGENTS.md §4: "a change would add an outbound destination"; DECISIONS.md D10 allowlist = configured model provider + user MCP servers only; STATE.md locked: "No new outbound destination: `check-egress.sh --strict` … stay green") and **real spend** (no live L2-L4 arm has ever run on any model; RESEARCH A3 flags spend-checkpoint sizing as unknown).

### What each gateway arm would need (enumeration for the user's later decision)

| Need | Detail |
|------|--------|
| Endpoint config | Harness hook exists: `--base-url` → `[model.<model>] base_url = "..."` TOML copied into the scratch home (`harness.py:783-788`); must also set `api_backend = "messages"` (Anthropic family) or `"responses"`/`"chat_completions"` (OpenAI family). Phase 9's precedence merge must keep explicit `[model.<id>]` winning. No native Gemini (3-variant `ApiBackend`); Gemini rides an OpenAI-compatible gateway. |
| Credentials | A per-provider key env var (name fixed by Phase 9's registry/key-to-host binding). Harness reads env only, never prints, scrubs `OPEN_BUILD_CONFIG*`/legacy overlays (`harness.py:790-805`); `key-leak-check.sh` must stay green. |
| Egress approval | New host = stop-and-ask; `scripts/check-egress.sh --strict` allowlist update with rationale; re-run after the change (must exit 0). |
| Catalog entries | Arm model ids + effort menus + idle timeouts (`ModelInfo.inference_idle_timeout_secs`) in a `--config-file` TOML; unpriced models show "unpriced" with no estimate (D14 amended) — arms should add price rows or accept unpriced cost reporting. |
| Wire-compat caveats | Messages lowering today always forwards `temperature`/`top_p` (`messages.rs:365-367`) → live Anthropic-family 400s with thinking enabled **until 12-03 lands**; gateway arms before 12-03 would measure a broken lowering. Sequence: goldens (12-03) before live gateway arms. |

### Approximate token spend per arm (from recorded baselines; LOW confidence for L2-L4)

Recorded facts (`docs/TUNING.md`): E2 L1 baseline — 21 tasks × 3 runs, Pro **$0.00702**/task, Flash **$0.00154**/task, ~53k cache-read + ~1.7k fresh input tokens per task, ~97% hit; whole E2+E3 batch = **$2.74 / 442 L1 runs**. **No L2/L3/L4 real-model number exists.**

Planning-grade estimates (label `[ASSUMED]` in any doc):
- **DeepSeek five-run L2+L3 baseline per model:** 5 × 24 tasks = 120 runs; L3 tasks run 30-45 turns / 600-900 s → token volume plausibly 10-30× an L1 task → order **$5-$50 per model arm** (Flash at the low end, Pro at ~4.6× Flash).
- **Anthropic-family arm (direct or gateway, Sonnet-class rates ≈ $3/M cache-miss input, $0.30/M cache-read, $15/M output):** at DeepSeek-Pro-like token volumes, roughly 5-10× the Pro cost → order **$25-$500 per five-run L2+L3 arm**; one-variable matrix arms multiply this per arm.
- **OpenAI-family arm:** similar order of magnitude, rate-dependent.
- **Mandatory de-risking step:** a **calibration run** (1 L2 + 1 L3 task × 1 run per family) before committing any five-run spend — this is the only honest way to size the checkpoint, and its result belongs in `docs/TUNING.md` (keep-failures convention).

Decision the user owns: which gateway/provider hosts are approved (egress), who supplies keys, the spend ceiling per arm and total, and whether gateway-fronted stand-ins are acceptable vs direct provider keys (RESEARCH A4).
