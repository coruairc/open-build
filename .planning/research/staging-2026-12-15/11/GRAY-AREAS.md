# Phase 11 Gray-Area Decisions (Q1 Side Calls, Q2 Ship Ordering, Q3 Pricing Identity + D14 Inversion)

**Researched:** 2026-12-15 · branch `open-build` · all code claims verified against committed HEAD (`git show HEAD:<path>`); working-tree edits by the cleanup implementer ignored.
**Inputs:** RESEARCH.md (this dir), ROADMAP.md Phase 11, REQUIREMENTS.md ROUTE-01..08, STATE.md locked decisions, root DECISIONS.md (D14 original), Phase 9 plan citations via RESEARCH.md.

---

## Q1 — Side-call policy: do compaction/recap/title/prompt-suggestion calls follow the route?

### Verified current state (who picks which model today)

| Class | Calls | Model source today | Cache relationship to main loop |
|-------|-------|--------------------|--------------------------------|
| A. Cache-aligned recap-style | recap (`recap.rs:525` client build; `side_call.rs:140 prepare_side_call`), title refresh (`title_refresh.rs:117`) | chat-state sampling config = **session base model** (`prepare_side_call` reads `get_sampling_config()` for model/effort/window); recap may swap to `settings.model` **only if** `model_shares_route` (same base_url+backend, no own creds — `model_catalog/mod.rs:334`) | **Deliberately shares the main turn's prefix cache**: `SideCallSetup`/`AuxCall` doc comments — model AND effort "must match the main turn's, or the prompt differs before the conversation history even starts"; replays parent history under parent `prompt_cache_key` + session conv id (`side_call.rs:110-135`) |
| B. Compaction | two-pass (`compaction.rs:146,1072` → `reconstruct_full_config`), request build (`helpers/session_compact.rs:592,733` stamps `sampling_config.model`, comment "Prefix-cache alignment") | session base model via `reconstruct_full_config` (`sampler_turn.rs:637`) | Also cache-aligned, but fires **at the context threshold** (near-full window by design) |
| C. Aux-pinned | session title generation (`models.session_summary`, default `deepseek-flash`, `agent_ops.rs:99`), image describe (`prompt_build.rs:849`), auto-mode classifier, turn-summary when its configured model is in catalog (`turn_summary.rs:68-86`) | `resolve_aux_model_sampling_config` (`config.rs:4163`) — own catalog entry, own credentials/endpoint | Independent prefix (own system prompt); no main-loop cache sharing |
| D. Hybrid | prompt suggestion (`recap.rs:750`: `reconstruct_full_config` then hard-overrides `sampling_config.model = pin-or-session-model`), turn-summary fallback | configured pin wins; fallback = session base | Own system prompt; cache sharing negligible |

Routing application point if chosen: `prepare_sampler_for_turn` (`sampler_turn.rs:1017-1028`) wraps `reconstruct_full_config` for the **main loop only**; `reconstruct_full_config` itself is also called by classes A/B/D.

### Comparison

| Option | Pros | Cons | Complexity | Recommendation |
|--------|------|------|------------|----------------|
| **A. Base model for ALL side calls** (route applied only in `prepare_sampler_for_turn`; `reconstruct_full_config` stays route-free) | Single application point; C5 side-path risk structurally zero; compaction can never hit a smaller routed window; cost-predictable | Breaks the class-A documented invariant: after a routed turn, recap/title-refresh replays the full prefix on a model whose cache is cold → cache_miss pricing (30× cache_hit at DeepSeek peak) on every recap of a routed session — routing to save money then paying 30× on the recap is self-defeating | 1 file (application point); side calls untouched — Risk: recap/title cache-miss cost on routed sessions | Rec if planner wants absolute minimal surface and accepts recap cache-miss cost |
| **B. Split by class: main loop + class A follow the held route; classes B/C/D stay base/pinned** | Preserves the exact invariant `side_call.rs` documents (model+effort match the main turn ⇒ warm prefix); same-provider route needs only `AuxCall.model`/`reasoning_effort` override (request-level override already exists, `parent_cached_request` sets `model: Some(call.model)`); compaction protected from window hazard; aux pins (`models.session_summary` cheap-by-design) untouched; ledger keys by served catalog id so per-model cost stays honest either way | Two application points (turn loop + `prepare_side_call`); route decision must be readable at side-call setup; a mid-turn route change must not race an in-flight recap (existing `recap_epoch` invalidation already covers prompt boundaries) | ~3 files (`prepare_sampler_for_turn`, `prepare_side_call`/`AuxCall` fill, actor route field) — Risk: recap runs on routed model (intended); misclassification of a side call into the wrong class | **Rec default** — rec if cache warmth on routed sessions matters (it does: recap is per-turn-ish and replays the full prefix) |
| **C. Route inside `reconstruct_full_config` (everything inherits)** | Zero extra call sites; class A + B align automatically | Compaction inherits the route **at the moment context is fullest** — a routed target with a smaller `context_window` (a `RouteTarget` field) can overflow the compaction request exactly when it must not fail; class-D fallbacks silently inherit; violates C5 discipline (side paths must be explicitly reasoned, not incidentally swept) | 1 file but widest blast radius — Risk: compaction failure near window limit, silent aux-path inheritance | Never — fails the compaction-window hazard and C5 |

### DECISION (auto-decided; reversible)

**Option B.** Routing applies to (1) the main turn loop via `prepare_sampler_for_turn`, and (2) the cache-aligned recap-style family (recap + title refresh, i.e. everything built through `prepare_side_call`/`AuxCall`), which adopts the **held route decision's model + effort + thinking** for the prompt it belongs to. All other side calls keep their current model source: compaction stays on the **base** model (window-fit hazard at threshold + one-shot amortized cost vs recap's recurring cost); aux-pinned calls (title generation, image describe, auto-mode classifier, turn-summary pin) keep their configured pins; prompt suggestion keeps its pin/fallback. Subagents do not route (ROUTE-08 default).

**Rationale:** The codebase already documents the deciding fact — recap-style side calls exist to share the main turn's prompt cache (`side_call.rs:81-98`: model and effort "must match the main turn's"). Under an active route the warm prefix lives on the **routed** model, so pinning recap to base destroys the cache C1 exists to protect, at cache_miss rates (DeepSeek peak: $1.32 vs $0.044 per 1M input) on a full-history replay, recurringly. Option B honors the invariant with a request-level override that already exists (`AuxCall.model`), stays inside same-provider semantics (Q2), and leaves compaction — the one side call that fires precisely when context is near-full — on the base model whose window the session's overflow tracking already manages. Cost accounting is unaffected either way: ledger rows key by served catalog id (ROUTE-06 fix), so recap-on-routed-model bills to that model's row honestly.

### Planner must encode
1. Route application points: `prepare_sampler_for_turn` (main loop) and `prepare_side_call` (class A) read the same actor-held `RouteDecision`; `reconstruct_full_config` stays route-free.
2. Class A override is model+effort+thinking only (same-provider ⇒ base_url/credential/backend/client unchanged; the `SamplingClient` from `prepare_chat_completion` remains valid). A comment must state that this request-level override is legal **only because** the Q2 eligibility guard restricts routes to same-provider/same-backend.
3. Explicit non-goals in the plan: compaction, aux-pinned calls, prompt suggestion, subagents never read the route; a test asserts compaction's request model == base while a route is held.
4. Side-call usage recording keys by served catalog id like the main loop (same `record_model_call_usage` path).
5. Test: routed turn → recap request carries routed model+effort (fixture asserts `model` and `reasoning_effort` in the recap request body); routed turn → compaction request carries base model.

---

## Q2 — Ship ordering: same-family/same-provider-only routing if Phase 10's reasoning-drop slips?

### Requirement-text check (does any ROUTE-0x require cross-provider routing in v0.2.0?)

- **ROUTE-08**: "same `agent_type`/`model_family` **by default** (cross-family **opt-in**)" — the default guard is same-family; cross-family is explicitly an opt-in, not a shipped default. No ROUTE requirement makes cross-provider routes fire by default.
- **ROUTE-01**: `RouteTarget {catalog_id, provider_id, model, origin, credential, context_window, pricing_model, effort, thinking}` — requires cross-provider targets to be **representable and resolvable** in config, not selectable by the guard.
- **ROUTE-02..07**: silent on provider crossing; SC5 only requires guard failures to "skip routing with a recorded reason and never error".
- **STATE locked**: build order registry → neutral model layer → routing; cross-provider reasoning drop is **Phase 10 scope** ("Phase 11 routes must not violate it"). Phase 10 has **no plans yet** (RESEARCH.md contradiction #4).
- **C3**: a cross-provider route carries host/credential/backend/cache/replay together — all Phase 9/10 machinery.
- Built-in catalog reality: all three shipped models are `model_family: "deepseek"`, same origin, same backend (`default_models.json`) — same-family-only still delivers the full cheap↔strong (`deepseek-flash`↔`deepseek-v4-pro`) use case in v0.2.0.

### Comparison

| Option | Pros | Cons | Complexity | Recommendation |
|--------|------|------|------------|----------------|
| **A. Hard-gate Phase 11 on Phase 10 execution** | Cross-family opt-in provable the day it ships | Phase 10 unplanned ⇒ Phase 11 blocks on an unplanned phase; violates nothing but stalls the milestone; routing itself (pins, /route, cost) has zero dependency on reasoning-drop for same-provider targets | 0 code, schedule risk — Risk: milestone stall | Rec only if Phase 10 plans land before 11-01 starts |
| **B. Ship same-provider+same-family-only; cross-family opt-in flag parses but the guard rejects with recorded reason until Phase 10's mechanism is in the tree** | Phase 11 fully shippable on the Phase 9 floor; default guard = ROUTE-08's default verbatim (no requirement weakened); expansion later = relax guard + wire cross-provider re-resolution, config surface unchanged; C3's whole-bundle risk never exercised by default; skip-with-reason is exactly SC5's semantics | Cross-provider route *application* (full `ModelEntry` re-resolution via `sampling_config_for_model` + Phase 9 binding re-stamp) is deferred work, not just a flag flip — honest scoping must say so | Guard rule in eligibility module + one config flag (`cross_family`, default false, inert-until-10) — Risk: users set the flag early and see recorded skips (visible, never an error) | **Rec default** — rec if Phase 10 is unplanned at 11-01 start (it is) |
| **C. Build cross-provider application now, gated only by config** | One-flag expansion truly is one flag later | Implements C3's hardest bundle (host/credential/backend/cache/replay re-resolution) against a reasoning-drop policy that doesn't exist yet — untestable replay semantics; dead-code risk; violates "Phase 11 routes must not violate" a mechanism that isn't shipped | Largest surface in 11-02 — Risk: cross-provider reasoning replay bugs, rework when Phase 10 lands | Never before Phase 10 executes |

### DECISION (auto-decided; reversible)

**Option B.** v0.2.0 Phase 11 ships routing whose eligibility guard admits only **same-provider, same-backend, same-family** targets; the cross-family opt-in flag exists in `[models.routing]` from day one but evaluates through a single capability probe (Phase 10's reasoning-drop policy present) and, until then, every cross-family/cross-provider candidate is skipped with a recorded reason. This is a shipping-strategy decision, not a requirement amendment: ROUTE-08 already makes same-family the default, so nothing user-visible is taken away; if Phase 10 lands before 11-02 executes, the probe passes and the opt-in becomes live without replanning.

**Eligibility-guard rule (exact, evaluated in order; first failure ⇒ skip with recorded reason, base model serves, never an error):**
1. No session pin held (ROUTE-03; pin always wins, checked first, classifier not even run).
2. `target.provider_id == session.provider_id` **and** `target.api_backend == session.api_backend` **and** same bound origin (Phase 9 fields). Pre-Phase-9 fallback predicate while 11-01 codes against `ModelInfo` as-is: `model_shares_route`-style check (same normalized base_url + backend + no own credentials — `model_catalog/mod.rs:334` is the tested precedent).
3. `target.model_family == session.model_family` **and** `target.agent_type == session.agent_type` (ROUTE-08 default). Lifted only when `[models.routing] cross_family = true` **and** the Phase 10 reasoning-drop probe passes; rule 2 (same-provider) is **not** lifted by the flag in Phase 11 — cross-provider routing is a post-Phase-10 increment with its own re-resolution work.
4. Credential resolves and is bound (Phase 9 `ModelEntry::credentials_resolvable()`; never execute auth commands in the guard).
5. Context window fits: `estimate_conversation_tokens` + reserve (pattern: `CLASSIFIER_REQUEST_TOKEN_RESERVE`, `sampler_turn.rs:10-14`) ≤ `target.context_window`.
6. Target is visible/selectable (`user_selectable`, not `hidden`).
Every skip reason is an enum recorded via `unified_log` and surfaced in `/route` last-decision (M3/SC5).

**Rationale:** The requirement text itself sets the default to same-family, the shipped catalog is single-family, and the only Phase-11 consumer of cross-provider machinery (reasoning replay on a provider switch) is Phase 10's locked scope. Option B decouples Phase 11's ship date from an unplanned phase without weakening a single ROUTE verify-line, keeps C3's host/credential/backend/cache/replay bundle out of the default path entirely, and makes the eventual expansion a guard relaxation plus a scoped re-resolution task rather than a router rewrite. `RouteTarget` still carries `provider_id`/`origin`/`credential` (ROUTE-01) — representable, resolved at config load, rejected at the guard — so the config surface never changes shape later.

### Planner must encode
1. The 6-rule guard above as a pure fn (`check_eligibility(target, session_facts) -> Result<(), SkipReason>`) with a guard-matrix test (ROUTE-08 verify line), including: pinned session, same-family pass, cross-family-without-flag skip, cross-family-with-flag-but-no-Phase-10 skip (recorded reason `reasoning-policy-unavailable`), credential-unresolvable skip, window-too-small skip, hidden-model skip.
2. `cross_family` flag in `[models.routing]`, fail-closed parsing (unknown value = fatal-at-load, mirroring Phase 9 D1 discipline), documented as inert until the reasoning-drop mechanism ships.
3. A thin `RouteEligibility` input struct fed from `ModelInfo` today, swappable to Phase 10's capability table (RESEARCH A2) — no direct dependency on unexecuted Phase 9/10 type shapes beyond what their plans cite.
4. Plan text must state honestly: enabling cross-provider routes later = flag relaxation **+** full `ModelEntry` re-resolution (`sampling_config_for_model` + binding re-stamp) in the application path — not a one-line change.
5. No route may pair provider A's credential with provider B's origin at any point (key-leak gate; `key-leak-check.sh` canary with a two-provider catalog fixture).

---

## Q3 — Pricing identity (`RouteTarget.pricing_model`) + D14 inversion mechanics

### Q3a. Pricing identity

| Option | Pros | Cons | Complexity | Recommendation |
|--------|------|------|------------|----------------|
| **A. pricing-id = served catalog id** (`RouteTarget.pricing_model` is a derived value equal to `catalog_id`; `PricingTable` and ledger `by_model` share one key space) | Matches STATE locked decision verbatim ("cost priced from `UsageLedger.by_model` keyed by the served catalog id") and ROUTE-06's "actually served/pricing catalog id" (one phrase, one key); ledger key == pricing key == override key (`[ui.status_line.pricing.<catalog_id>]`) ⇒ TUI/headless agreement by construction; shipped table already keys exactly the three catalog ids incl. the hidden-alias-as-separate-entry precedent (`FLASH_ALIAS_PRICING_MODEL`, "Price both if you override either") | N catalog ids that share rates need N table entries (duplication, not aliasing) | 0 new fields; `RouteTarget.pricing_model` documented as `= catalog_id` — Risk: none structural | **Rec** — rec always for v0.2.0 |
| **B. New `ModelInfo.pricing_model: Option<String>`** | Aliases can share one rate card | Second identity axis: ledger keys (catalog id) ≠ pricing keys (pricing_model) ⇒ every consumer must map, which is exactly the disagreement class ROUTE-06 exists to kill; `[ui.status_line.pricing.*]` keying becomes ambiguous (catalog id or pricing id?); new config surface + config_docs rows + migration questions for zero v0.2.0 need | ModelInfo field + default_models.json + resolution + docs — Risk: key-space divergence bugs | Rec only if a real multi-alias catalog ever needs shared rates — and then it is additive/reversible later |

**DECISION (auto-decided): Option A.** Pricing identity is the served catalog id, full stop. `RouteTarget.pricing_model` stays in the struct (ROUTE-01 names it) but is *resolved to the target's catalog id* — a derived field, documented as such, with a unit test asserting `pricing_model == catalog_id`. No `ModelInfo` field, no `default_models.json` change. If canonical-rate-sharing is ever needed, `PricingTable::with_overrides` duplication covers it and a `ModelInfo` field remains additively introducible.

### Q3b. D14 inversion: `for_model` fallback → strict "unpriced"

Current behavior (verified): `PricingTable::for_model` (`xai-grok-status-line/src/pricing.rs:104-112`) does `.or_else(|| self.models.get(DEFAULT_PRICING_MODEL))` — unknown models inherit DeepSeek v4-pro **peak** rates. The amended D14 (STATE.md locked) requires the opposite: unknown ⇒ "unpriced", **no estimate**.

**Exact consumer/test/doc inventory (all verified at HEAD):**

| # | Site | Current behavior | After inversion |
|---|------|------------------|-----------------|
| 1 | `pricing.rs:104-112 for_model` + module doc lines 4-7 + fn doc | Falls back to v4-pro | Drop `or_else` ⇒ `None`; rewrite both doc comments (they sell the fallback as a feature) |
| 2 | `pricing.rs:179-186` test `unknown_model_falls_back_to_the_labelled_default` | Asserts `Some(default)` | Inverts to `unknown_model_is_unpriced` asserting `None`; keep `DEFAULT_PRICING_MODEL` const (still labels the shipped entry) |
| 3 | `pricing.rs` `ModelPricing` `#[serde(default)]` + doc "A missing key … inherits the DeepSeek v4 Pro default" | Per-**field** default inside an explicitly named override entry | **KEEP** — orthogonal to D14 (a model the user *named* is not unknown); doc stays, planner adds a line distinguishing the two fallbacks |
| 4 | Pager `status_line_policy.rs fill_estimated_cost` (~275) + `segments.rs` Cost arm (106-108) + `format_cost` (147-157, the `~$… est.` label) | Unknown model ⇒ estimate filled anyway ⇒ `~$X est.` | `cost_usd` returns `None` ⇒ `total_cost_usd` stays `None`. **Decision:** Cost segment renders dim `unpriced` when `total_cost_usd` is `None` **and** `ctx.context_window.session_usage` shows recorded tokens; hides (today's behavior) when no usage at all. No payload/schema change needed (pager-side render rule; `STATUS_LINE_SCHEMA_VERSION` stays 1). The `~$… est.` label is **unchanged** for priced models |
| 5 | Pager `status_blocks.rs` `/usage`: `model_cost_cell` (244), `CostCell` enum (`Reported/Estimated/Unavailable{partial}`), `format_by_model_row` (233 — omits cost cell when Unavailable), `session_cost_cell` (261 — sums priced rows, ignores Unavailable), `format_cost_cell` (297) | Unknown model priced at pro defaults | Rename/repurpose `Unavailable` ⇒ **`Unpriced`**; per-model row renders `model: N Tokens · unpriced` (no silent omission); **session total: when any contributing row is unpriced ⇒ total renders `unpriced`, no number** — precedent already in the codebase: incomplete usage omits *all* cost floats "so consumers cannot sum model rows into a fake complete bill" (14-headless-mode.md:196-200). All-priced sessions keep `Reported`/`Estimated(reported+estimated)` sums exactly as today |
| 6 | Headless `headless.rs:329-360 attach_cost_estimate` (+ `session_model` latch at `begin_session:205`) | Prices **whole-session buckets with one latched model** (pitfall C4 live) | Rewrite to **sum per-model `modelUsage` rows** through the same shared cell logic as `/usage` (same crate): per row reported ticks win, else table by row's catalog id, else unpriced. Any unpriced row ⇒ **omit `estimated_cost_usd` and `estimate`**; add additive `"unpriced_models": ["<catalog_id>",…]` to the result object so "no tokens" stays distinguishable from "unpriced". `estimate: true` retained whenever a numeric estimate is emitted (ROUTE-07). The `session_model` latch stops being a pricing input |
| 7 | Messages reducer `headless/reducer/messages/usage.rs:97-104 estimated_cost_usd` + doc ("an unknown one falls back to the labelled v4 Pro default") + `mod.rs:765-766,801-802` (`estimate: …map(|_| true)`) + tests `messages/tests/result_usage.rs:163,220` | Same single-model fallback | Same per-row rule as #6; doc rewritten; tests gain an unpriced-model variant |
| 8 | `xai-grok-pager-bin/tests/headless_loop_items.rs:30` (asserts `estimated_cost_usd` key) | Key always present with tokens | Stays green for priced fixtures; add a mixed-model fixture (two `modelUsage` rows, one unpriced) asserting omission + `unpriced_models` (RESEARCH wave-0 gap) |
| 9 | Guide `25-status-line.md` Pricing § (lines 56-79, esp. "a model you do not name also inherits that default") | Documents the fallback | Rewrite: unnamed model ⇒ segment shows `unpriced`; name it under `[ui.status_line.pricing.<catalog_id>]` to price it; keep peak/off-peak text; guide-sync test discipline (same edit) |
| 10 | Guide `14-headless-mode.md:207-215` (`estimated_cost_usd` "appears whenever tokens were recorded … upper bound") | Documents always-present estimate | Rewrite: omitted when any served model is unpriced; `unpriced_models` listed; keep "never a false $0" and reported-cost-untouched text |
| 11 | Guide `11-custom-models.md` | Silent on pricing | **Add** a short note: custom/provider-scoped models are `unpriced` until given a `[ui.status_line.pricing.<catalog_id>]` entry — this is the user-visible consequence of Phase 9 custom models meeting strict pricing |
| 12 | Guide `26-config-reference.md` | Lists only `ui.status_line.command`/`.type` (pricing keys not itemized — verified) | No pricing-row change unless the config registry gains keys; `config_docs` tests decide |
| 13 | Ledger keying (`chat-state actor/mutations.rs:453-462` + `sampler_turn.rs:2206-2211`) | Keyed by provider-reported **wire id** w/ slug fallback | Not part of the inversion but its precondition: key by **served catalog id** (held `RouteDecision.catalog_id`, else `models_manager.catalog_key(slug)` — pattern at `sampler_turn.rs:1657-1660`), else strict lookup misses for user models whose wire slug ≠ catalog id |

### Comparison (migration strategy)

| Option | Pros | Cons | Complexity | Recommendation |
|--------|------|------|------------|----------------|
| **A. One-shot strict inversion** (all 13 sites in one plan — RESEARCH's 11-05) | Single behavior-change commit class; docs/tests/code move together (repo rule: guides updated in the same edit); no intermediate state where TUI says unpriced and headless still estimates | Big plan; must land after ledger re-keying or strict lookup misfires on user models | ~8 code files + 3 guides + 3 test files — Risk: users with custom models lose estimates until they add overrides (intended by amended D14) | **Rec** — rec as scoped in RESEARCH plan 11-05, sequenced after the 11-02 ledger re-key |
| **B. Add `strict_for_model` alongside the fallback, migrate consumers one by one** | Smaller diffs per step | Two pricing semantics coexist ⇒ TUI/headless can disagree mid-migration, violating ROUTE-06/07's agreement requirement *during* the phase; the fallback lingers as dead temptation | Same total surface, spread out — Risk: agreement-violating intermediate states | Never — ROUTE-06 requires one pricing function |

**DECISION (auto-decided): Option A**, with the rendering rules fixed as in the table: TUI Cost segment shows `unpriced` (tokens exist, no price) or hides (no tokens); `/usage` rows show `· unpriced`, session total shows `unpriced` when any row is unpriced; headless omits `estimated_cost_usd`/`estimate` and emits `unpriced_models: [...]`; `~$… est.` and `[ui.status_line.pricing]` override mechanics (including per-field defaults inside named entries) are otherwise unchanged.

**Rationale:** The amended D14 is a locked STATE decision, so the *what* is not mine to re-decide; the design work is the honest-minimum *how*. Strict lookup is only honest once the ledger keys by served catalog id (site 13) — otherwise a user model whose wire slug differs from its catalog id would read "unpriced" while a perfectly good override exists, which is its own dishonesty. The total-omission rule copies the codebase's own established precedent for incomplete usage ("consumers cannot sum model rows into a fake complete bill"), keeping TUI and headless in exact agreement by construction because both consume the same per-row cell function — which is literally ROUTE-06's verify line ("Mixed-model hand-math test; TUI/JSON equality").

### Planner must encode
1. Sequencing: ledger re-key (11-02, integration #5) strictly before the pricing inversion (11-05).
2. One shared per-row cost function consumed by `/usage` cells, headless `attach_cost_estimate`, and the messages reducer (all in `xai-grok-pager` ⇒ no crate-boundary excuse); delete the whole-session single-model pricing paths in both headless emitters.
3. `CostCell::Unpriced` (rename of `Unavailable`) + the total rule "any unpriced row ⇒ total unpriced"; hand-math test: two-model ledger, one priced one unpriced ⇒ TUI total `unpriced`, headless `estimated_cost_usd` absent, `unpriced_models == ["<id>"]`; all-priced mixed ledger ⇒ TUI total == headless estimate == sum of rows.
4. Inverted pricing test (`unknown_model_is_unpriced`), Cost-segment render tests (`unpriced` vs hidden vs `~$… est.`), reducer test variant, mixed-model headless fixture.
5. Same-edit guide updates: `25-status-line.md`, `14-headless-mode.md`, `11-custom-models.md` note; `branding_surface` unaffected (no brand tokens).
6. `RouteTarget.pricing_model == catalog_id` derivation + unit test (Q3a).

---

## Contradictions / flags for the orchestrator

1. **DECISIONS.md vs STATE.md on D14 (must resolve).** Root `DECISIONS.md` D14 (line 28) still says "an unnamed model falls back to the v4 Pro default rather than zero", while STATE.md locks "Unknown/unpriced model shows 'unpriced' with no estimate (D14 amended)". AGENTS.md's conflict rule is "**DECISIONS.md wins on conflict**" — as written, that rule would resurrect the fallback. The D14 amendment must be recorded in DECISIONS.md (the durable decisions log) before or during 11-05, or the inversion plan carries a documented decisions-log conflict. *This is a process contradiction, not a technical one; flagged, not auto-fixed (repo is read-only for this task).*
2. **STATE.md "sampler-side routing opinion is deleted" is a goal-state, not current state** — `xai-grok-sampler/src/model_routing.rs` exists at HEAD (dormant, zero callers). Deletion is Phase 11 work (ROUTE-02), already in RESEARCH's deletion checklist; no action beyond not treating STATE as describing the tree.
3. **No user-preference questions were required.** All three decisions are reversible technical choices inside locked policy: routing stays off by default (no spend-affecting default changes), the Q2 guard *narrows* nothing relative to ROUTE-08's own default, and the Q3 behavior change is mandated by the amended D14. The one user-visible behavior change worth a release note: **custom models stop getting v4-pro-defaulted cost estimates and show `unpriced` until priced via `[ui.status_line.pricing.<catalog_id>]`** — that is the amended decision's intent, but the planner should surface it in KNOWN-ISSUES/release notes rather than let users discover it in a missing number.
