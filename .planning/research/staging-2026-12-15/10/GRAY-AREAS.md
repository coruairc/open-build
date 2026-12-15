# Phase 10 Gray Areas — Resolved (Q1, Q5, Q2/Q8)

**Researched:** 2026-12-15 · **Basis:** committed tree at HEAD `609a163b` (branch `open-build`, Phase 8 complete). All code reads via `git show HEAD:<path>`; the in-flight cleanup edits (`install.sh`, `scripts/test-install.sh`) are not relied on anywhere.
**Inputs:** RESEARCH.md (staged, read in full), ROADMAP Phase 10 brief, REQUIREMENTS.md (REASON-01..07, BACKEND-09, ADAPT-01, ADAPT-07), MODEL-ADAPTATION.md §8/§10.1, root DECISIONS.md, 09-CONTEXT.md (D-09-01..11), 09-01-PLAN.md, PROJECT.md.

All three are reversible technical decisions — auto-decided per project discipline. Two interpretive flags for the user are listed at the end; neither blocks planning.

---

## Q1 — Capability-schema home crate

### Evidence (dependency graph at HEAD + frozen Phase 9 plan)

| Crate | Depends on (relevant edges) | Source |
|---|---|---|
| `xai-grok-sampling-types` | async-openai, serde_json, xai-circuit-breaker, xai-grok-compaction, xai-tool-types — **no registry/provider dep** | `crates/codegen/xai-grok-sampling-types/Cargo.toml` |
| `xai-grok-sampler` | sampling-types (+ brand, auth, extra-ca, version) | `crates/codegen/xai-grok-sampler/Cargo.toml` |
| `xai-chat-state` | sampling-types (+ compaction crates, token-estimation) | `crates/codegen/xai-chat-state/Cargo.toml` |
| `xai-grok-shell` | chat-state, sampler, sampling-types, config, config-types, … | `crates/codegen/xai-grok-shell/Cargo.toml` |
| `xai-grok-providers` (Phase 9, not yet created) | **thiserror, url, `xai-grok-sampling-types`, `xai-grok-config-types`; must not depend on sampler/shell** | 09-01-PLAN.md Task 1 (line 116) |

- Phase 9 already set the precedent: `AuthScheme` **moves into sampling-types** "so the leaf crate does not depend on the sampler" (D-09-01; 09-01-PLAN Task 1). Shared vocabulary sinks down; providers consumes it.
- Phase 10 consumers below shell: sampling-types converters (REASON-04 family gates in `conversation/chat_completions.rs`, producer-aware replay in all three converters), sampler stream transforms (quote-repair gate, capture stamps), and `ConversationRequest` itself (new neutral `family` field). All of these can only see types that live in sampling-types or below.
- `ApiBackend` (the wire enum, with capability helpers `supports_native_schema`/`default_max_request_bytes`) already lives in sampling-types `types.rs:1148-1180`.
- Native Gemini protocols are **deferred out of the milestone** (09-CONTEXT `<deferred>`: "Native Gemini/Vertex/Bedrock/Azure protocols — v2"), so §8.2's `WireProtocol::GenerateContent/Interactions` variants would be dead schema in v0.2.0.

### Comparison

| Option | Pros | Cons | Risks |
|---|---|---|---|
| **A. Middle path: schema types + family presets + `validate()` in `xai-grok-sampling-types`; TOML parsing/registry merge in `xai-grok-providers`; resolution + load-time rejection in shell config** | Zero new dep edges (every consumer already depends on sampling-types); matches the crate's charter ("no I/O shared vocabulary", lib.rs:1-5); follows the Phase 9 `AuthScheme` precedent; D-09-01 untouched (providers still owns *registry* parsing/validation); converters/sampler see `ModelFamily`+caps natively; BACKEND-09-safe (all types neutral, no wire imports) | sampling-types grows (already 5.2k-line conversation.rs — put caps in a new `capabilities.rs` module); schema evolution touches an adapter-owned crate (AGENTS.md: edits there must be deliberate/scoped — this is exactly that) | Low. Contradiction: none found with any locked decision |
| B. Whole schema in `xai-grok-providers` | Single "schema owner" crate; D-09-01 read maximally literally | **Cycle**: providers → sampling-types is a fixed Phase 9 edge; sampling-types converters need `ModelFamily`/caps for REASON-04 gating → sampling-types → providers closes a cycle. Workarounds (bool-flags down the stack, moving converters) gut the "replay = pure function of (provider, family)" design | Fatal as specified; any workaround is worse than A |
| C. New leaf crate `xai-grok-model-caps` below both | Clean separation; providers and sampling-types both consume | Needs the wire enum: either duplicates `ApiBackend` (two sources of truth for dispatch vs caps) or forces an `ApiBackend` move out of sampling-types (huge blast radius: sampler dispatch, chat-state image_budget, config_docs, persisted `api_backend` strings) | High churn for zero capability gain; violates bounded-change |

### DECISION — Option A (the middle path RESEARCH.md recommends; confirmed against the real graph)

`ModelFamily`, `ModelCapabilities` (+ `ReasoningCaps`, `ToolCaps`, `CacheCaps`, `SamplingCaps`, `PromptCaps`, `RequestCaps`), `family_defaults()` (§8.5 table incl. conservative `Generic` column), and `ModelCapabilities::validate()` (§8.6 contradictions) all land in `xai-grok-sampling-types` (new module). `xai-grok-providers` gains optional capability-override **parsing** in its raw model/provider tables (it already depends on sampling-types, so it names the types directly). Shell owns **resolution**: `resolve_capabilities(entry, provider)` = family_defaults → provider fields → explicit `[model.<id>].capabilities` overrides → `validate()`, wired fatal through `Config::new_from_toml_cfg` (already `Result<Self, String>`). This is not a contradiction of D-09-01: providers remains the registry-schema owner; capabilities are behavior vocabulary, the same category Phase 9 itself pushed *down* into sampling-types (`AuthScheme`).

**Simplification to encode:** the §8.2 `wire` field reuses the existing `ApiBackend` enum — do **not** introduce a parallel `WireProtocol` enum while Gemini is out of milestone scope (add variants later if/when GEMINI-01 lands).

### Planner must encode (Q1)

- **Types:** `xai-grok-sampling-types/src/capabilities.rs` — `ModelFamily { DeepSeek, Anthropic, OpenAi, Google, Generic }` (keep `Google` even though inert — §8.5 defaults cost one table column; or drop to milestone scope, planner call), `ModelCapabilities { family, wire: ApiBackend, context_window, max_output_tokens, default_output_tokens, reasoning, tools, caching, sampling, prompt, request }` per §8.2 field-for-field (ADAPT-01's list matches), incl. `caching.read_multiplier`/`write_multiplier` (data only — **no repricing in Phase 10**, Phase 11/D14 boundary).
- **Threading:** neutral `family: ModelFamily` (default `Generic`) on `ConversationRequest`; `SamplerConfig` gains family (sampler-side gates); shell `ModelInfo.model_family: Option<String>` parses into the enum (unknown string: fatal for provider-scoped models per Phase 9 fail-closed posture; warn+`Generic` for legacy bare entries).
- **Resolution/merge:** shell `resolve_capabilities` + fatal path in `Config::new_from_toml_cfg`; providers raw-table `capabilities` override field (`#[serde(deny_unknown_fields)]` posture consistent with 09-01).
- **Inertness pin:** schema fields beyond what REASON-04/05 + ADAPT-07 consume stay inert (like Phase 9's `roles`/`pricing`) — a test asserts Phase 10 request bytes are unchanged by caps presence except the family gates.
- **Tests:** preset completeness (every family fills every field); contradiction rejection (`wire == Messages && reasoning.surface == MessageField`; `default_effort ∉ effort_levels`; breakpoints/explicit-mechanism warning); override precedence (family < provider < explicit); two providers exposing the same model id resolve caps independently (M1); `config_docs` feature test + hand-edit `26-config-reference.md` for every new key in the same phase.
- **Gates:** `Cargo.lock` diff empty; no new dep edge out of sampling-types (Cargo.toml diff review); `cargo check -p xai-grok-pager-bin` composition-root gate per plan.

---

## Q5 — BACKEND-09 breadth: does the ban reach `BackendToolKind(rs::WebSearchToolCall…)`?

### Evidence

- **Requirement text (literal):** "`xai-chat-state` **imports** no provider wire type (`ChatCompletion*`, `messages::`, `types::responses`); the neutral `ConversationRequest`/`ConversationResponse`/`ConversationItem`/`TokenUsage`/`ApiBackend` **remains the whole contract**. Verify: **CI grep/test over `xai-chat-state/src`**." The ban is on imports by chat-state; the named verify scans `src` with no test exclusion; `ApiBackend` is explicitly *part of* the allowed contract.
- **Production code today is already clean.** The only non-test match for the forbidden patterns is `image_budget.rs:18,441-450` — `ApiBackend::ChatCompletions`, the neutral enum variant the requirement allows. A naive `ChatCompletion*` grep false-positives on it; the gate must be token-exact.
- **All `rs::` usage in chat-state is in two test files:** `actor/tests.rs` (`reasoning_sibling()` helper building `rs::ReasoningItem` at :4774; `BackendToolKind::WebSearch(rs::WebSearchToolCall…)` at :5351) and `compaction_utils_tests.rs` (:13 BTC construction; ~8 `rs::ReasoningItem` constructors), via `use xai_grok_sampling_types::{BackendToolCallItem, BackendToolKind, rs};` (compaction_utils_tests.rs:3).
- **`BackendToolKind`** (sampling-types `conversation.rs:375`) wraps `rs::WebSearchToolCall`/`rs::CustomToolCall`/`rs::CodeInterpreterToolCall`. Chat-state production code touches `ConversationItem::BackendToolCall(_)` only opaquely (`b.text_summary()`, variant matches — never destructures the kind or names a wire type).
- Backend tools are Responses-only by design; Messages/Chat converters never reconstruct them. Persisted `backend_tool_call` rows serialize the rs shapes — neutralizing them would create a **fifth** legacy on-disk generation (collides with the Q2 decision below).

### Comparison

| Option | Pros | Cons | Risks |
|---|---|---|---|
| **A. Import-boundary scope: gate test bans wire-type imports over ALL of `xai-chat-state/src` (production + tests); reasoning test constructors migrate to the neutral type (forced by REASON-01 anyway); sampling-types adds neutral constructors for `BackendToolKind` variants so the 2 BTC test sites stop naming `rs::`; `BackendToolKind` internals stay rs-wrapped** | Satisfies the literal verify (grep over src, tests included) with zero allowlist holes; production already compliant — the work is ~2 test files + 1 gate test; no on-disk shape change; bounded; leaves a clean ratchet (any future `rs::` import fails CI) | The neutral contract still *embeds* wire types inside `BackendToolCallItem` (reachable via the type, not via imports) — the strictest reading of "remains the whole contract" is not met at the representation level | Low. If a later phase wants full BTC neutralization, A is a strict subset of that work |
| B. Full neutralization: `BackendToolKind` payloads become backend-tagged opaque JSON (the `OpaqueOutputItem` pattern) | Strictest-reading compliance; contract 100% wire-free | Rewrites persisted `backend_tool_call` rows → 5th legacy generation + dual-shape deserializer for BTC too; touches the Responses zero-copy round-trip path; no Phase 10 requirement asks for it (REASON-* is about reasoning; backend tools have no cross-provider replay policy — they're dropped by the other two converters by design) | Medium-high migration risk for zero reasoning-replay benefit; scope creep against bounded-change discipline |
| C. Production-only gate (tests exempted) | Smallest diff | Fails the requirement's own verify text ("over `xai-chat-state/src`" — test modules live in src); leaves `use …::rs` permanently in the crate; exemption list rots | Requirement-truthfulness risk: BACKEND-09 could not be marked done honestly |

### DECISION — Option A: BACKEND-09 is an **import boundary over all of `xai-chat-state/src`**, not a representation mandate

The requirement bans *imports* and names its own verification (grep/test over src). After Phase 10's neutral `ReasoningItem` lands, the ~10 `rs::ReasoningItem` test constructors must migrate anyway to compile; the only remaining `rs::` names are the two `BackendToolKind::WebSearch` test constructions, removed via a neutral constructor in sampling-types (e.g. `BackendToolCallItem::web_search(id, query)` filling default rs status/action — a legitimate product-side constructor, not test-only scaffolding). `BackendToolKind`'s rs-wrapped payload stays: it is Responses-only by design, never reconstructed by other converters, item-level backend-tagged, and neutralizing it would add a fifth persisted shape directly against the Q2 migration-minimization decision. **Backlog flag:** record "neutralize `BackendToolKind` payloads (opaque JSON)" as a Phase 12+/v2 candidate if the strictest contract reading is ever wanted.

### Planner must encode (Q5)

- **Gate test:** `#[test] fn backend09_chat_state_src_imports_no_provider_wire_types()` **inside xai-chat-state** (walks `env!("CARGO_MANIFEST_DIR")/src` recursively, `*.rs`, tests included). In-crate so it runs under `cargo test -p xai-chat-state` and counts into `test-gate.expected`; **no new file under `scripts/`** (that directory is being edited by another implementer — keep the gate in-tree).
- **Banned patterns (token-exact, per file):** `async_openai`; `\brs::` and `::rs;`/`as rs` (the sampling-types re-export alias); `types::responses`; `types::chat`; `sampling_types::messages` / `messages::ContentBlock`; `\bChatCompletion[A-Z]\w+` (wire names: `ChatCompletionMessage/Request/Response…`) with an exact-token allowlist for `ChatCompletions` (the neutral `ApiBackend` variant used in image_budget.rs); `WebSearchToolCall|CustomToolCall|CodeInterpreterToolCall`. Failure message names BACKEND-09 and points at the neutral constructors.
- **Migrations:** chat-state `actor/tests.rs` + `compaction_utils_tests.rs` reasoning constructors → neutral `ReasoningItem` constructors (they double as REASON-01 round-trip coverage); the 2 BTC sites → the new neutral `BackendToolCallItem` constructor; delete both `use …rs` imports (real deletion, C4).
- **Pin:** gate test must fail if any banned token is reintroduced (self-check: the test asserts it *finds* a planted violation string in a fixture snippet, so the regex itself is tested).

---

## Q2/Q8 — Session format strategy + legacy unstamped reasoning on resume

### Evidence

- **Loader dispatch** (`xai-grok-shell/src/session/storage/jsonl/mod.rs` ~1021-1033 at HEAD): `chat_format_version >= CHAT_FORMAT_VERSION` → try `ConversationItem` first, `ChatRequestMessage` fallback; else reversed order. **Both shapes are already attempted at every version** — the stamp only flips precedence. Unparseable lines are skipped, counted, and the file quarantined as `.jsonl.corrupt`; the session still loads.
- `CHAT_FORMAT_VERSION: u8 = 1` (`session/persistence.rs:47`); stamped at `persistence.rs:1324`, `copy.rs:569`; asserted at the dashboard boundary `extensions/session_state.rs:124,265`. A bump ripples through all of these plus tests.
- **`ensure_chat_history`** (`jsonl/mod.rs:217-226`) rebuilds `chat_history.jsonl` from `updates.jsonl` **only when the file is empty/missing AND the summary's version == the current constant**. A bump to 2 therefore never triggers rebuild for existing v1 sessions (`1 != 2` → early return).
- **Rebuild is lossy for reasoning** (`storage/mod.rs` `chat_rebuild::ChatReducer`): it reconstructs user/assistant/tool items only; `AgentThoughtChunk` is explicitly skipped ("not needed"). A rebuilt history contains **zero reasoning items** — so "bump + rebuild" is not a migration mechanism, it is a reasoning-deletion mechanism. `chat_history.jsonl` is the *only* durable store of reasoning payloads.
- **`upgrade_legacy_reasoning`** (sampling-types `conversation.rs` ~1565, called per raw line at `jsonl/mod.rs:1042`) already bridges three generations at read time via raw-JSON routing: Path A `raw_output: Vec<rs::OutputItem>` (backend-search era), Path B singular `reasoning: ReasoningContent {text, encrypted, id}` (its `encrypted` is documented Responses-only), Path C v0 top-level `reasoning_content` string. The **fourth** generation — current sibling `{"type":"reasoning", id, summary, content, encrypted_content, status}` rows — parses directly as `ConversationItem::Reasoning`, so `upgrade_legacy_reasoning` (assistant-rows only) never sees it: the dual-shape routing must live **inside the `ReasoningItem` deserializer**.
- Shape discriminators are disjoint: new shape always carries `provider_payload` (non-Optional per REASON-01); legacy rs shape carries `summary`/`content`/`encrypted_content`/`id`/`status`. No key overlaps → routing on one key is deterministic (no untagged-enum order hazard).
- **Old-binary downgrade behavior is identical with or without a bump:** an old binary reading new-shape rows fails `ConversationItem`, fails `ChatRequestMessage`, skips the line, quarantines. The bump buys no downgrade safety.
- `bin/chat-history-downgrade.rs` (data-pipeline tool) deserializes sibling `Reasoning` rows and folds their text into v0 `reasoning_content` — it must compile against the neutral type and read `display_text`.
- Corroboration exists on disk: `AssistantItem.model_id: Option<String>` per assistant turn (`conversation.rs:276-298`), and legacy reasoning siblings immediately precede their turn's assistant row. Phase 9 (D-09-04) persists resolved catalog key + provider id per session.
- Pre-Phase-10 switch behavior bounding the legacy-item population: cross-`model_family` switches ran **lossy compaction** (reasoning stripped — `model_switch.rs:186-209`, `compaction.rs` strips reasoning), so surviving unstamped foreign-family items are rare; the realistic leak case is models with *undeclared* families and Anthropic/OpenAI payloads persisted by user-configured non-DeepSeek providers.

### Comparison (Q2 — format version)

| Option | Pros | Cons | Risks |
|---|---|---|---|
| **A. Keep `CHAT_FORMAT_VERSION = 1`; dual-shape deserializer inside neutral `ReasoningItem` (route on `provider_payload` key); serialize always new shape; extend the legacy bridge to emit neutral items** | Zero migration; mirrors the proven v0/v1 coexistence; loader tolerance + quarantine already handles edge failures; no ripple to session_state/copy/persistence stamps; REASON-01 ("old sessions still load") satisfied exactly; byte-stability gate for DeepSeek-only sessions stays achievable | v1 files now contain two reasoning encodings — the shim lives forever (same as `ReasoningContent` today); readers must be shape-aware | Low, contained in one custom `Deserialize` + fixture corpus |
| B. Bump to 2; rely on dispatch + `ensure_chat_history` rebuild | Conceptually "clean version = clean shape" | **Rebuild never fires for existing sessions** (version mismatch early-return) and is **lossy** (drops all reasoning) — the bump provides no migration, only a false sense of one; v1 files still need the identical dual-shape reader, so the shim is not avoided, just double-layered; ripple to 4+ stamp/assert sites + dashboard boundary tests | Medium-high: mixed-version estate, more code, same shim |
| C. Bump to 2 + one-shot write migration of existing files | Single shape after migration | Violates the project's explicit no-session-rewrite discipline (Phase 9 deferred-ideas: "must not touch persisted state"; RESEARCH Don't-Hand-Roll: read-time bridge is the established pattern); rewrites bytes of every session for zero behavior gain; any bug is durable data loss of signatures | Unacceptable |

### DECISION (Q2) — Option A: stay at version 1, dual-shape deserializer

The version stamp in this codebase controls *parse precedence*, not *shape capability* — the loader already tries both formats at every version. Bumping adds dispatch churn and a misleading rebuild story (rebuild deletes reasoning) while still requiring the exact same legacy shim for the four existing generations. The single-key discriminator (`provider_payload` presence) makes dual-shape routing deterministic. Serialization always writes the new neutral shape, so the legacy population only shrinks; `ReasoningContent` and the rs-shape become read-only (REASON-01's own wording).

### DECISION (Q8) — resume/switch policy for legacy unstamped items

Pure function in shell (unit-testable), applied at both enforcement points (model switch, resume-before-first-request), with converters as defense in depth:

1. **Stamped items** (`provider.is_some()`): exact REASON-05 comparison of `(provider, model, credential_id)` vs the target identity (Phase 9 persisted provider id + resolved catalog key + credential source label). Same → byte-exact replay; different → DropWithNote; preservation-required target mid-tool-turn with non-replayable foreign items → Refuse with actionable error.
2. **Unstamped items** (`provider: None` — all four legacy generations; the bridge never fabricates a provider id, inference is recorded only in the payload shape):
   - `payload_family(payload) != target.family` → **DropWithNote** (never cross families — this is the silent-leak fix).
   - Same family, **unsigned text payload** (DeepSeek `{"reasoning_content":…}`; caps `reasoning.surface == MessageField`) → **Replay** (byte-exact; nothing cryptographic to invalidate; preserves today's behavior and keeps the DeepSeek-only byte-stability gate green).
   - Same family, **signed/opaque payload** (Anthropic `signature`, OpenAI `encrypted_content`) → **Replay only if identity is corroborated**: the session's persisted model identity equals the target (unchanged-model resume — the overwhelmingly common case), or the following `AssistantItem.model_id` equals the target catalog key. Otherwise → **DropWithNote** (signatures can be model-scoped; unprovenance ⇒ conservative).
3. **Never fabricate:** no path constructs a non-empty `signature`/`encrypted_content` that did not come from a stored payload; `build_synthetic_reasoning`-style legacy synthesis produces unsigned DeepSeek-family text payloads only, so Messages/Responses replay skips them structurally.
4. The existing family-switch **compaction stays as-is** (cache/context concern, orthogonal; REASON-05 does not require removing it).

### Planner must encode (Q2/Q8)

- **Types:** neutral `ReasoningItem` with custom `Deserialize`: peek map keys → `provider_payload` present ⇒ new shape; else ⇒ legacy rs shape, converted through the **single** legacy inference site (the heuristic now in `conversation/messages.rs:276-285` moves here and is then **deleted** from the converter): non-empty `id` or `content` present ⇒ OpenAI-shaped payload (full rs item JSON preserved verbatim, incl. `encrypted_content`); empty `id` + `content: None` + non-empty `encrypted_content` ⇒ Anthropic payload `{"type":"thinking","thinking":<summary text>,"signature":<encrypted_content>}`; else ⇒ DeepSeek payload `{"reasoning_content":<text>}`. `Serialize` writes only the new shape. `provider`/`model`/`credential_id` stay `None` for inferred items.
- **Bridge updates:** `upgrade_legacy_reasoning` Paths A/B/C emit neutral items (Path A: `rs::OutputItem::Reasoning` → OpenAI payload; Path B: `encrypted` present → OpenAI payload (its doc says Responses-only), text-only → DeepSeek payload; Path C → DeepSeek payload). `reasoning_item_text`, `synthesized_reasoning_item`, `inject_streaming_reasoning_fallback`, `ConversationResponse::reasoning_items()`, `empty_reason()` re-pointed. `ReasoningItem::payload_family() -> ModelFamily` is the one shape-reader used by converters and policy.
- **Converter rule (defense in depth):** replay iff `payload_family == target family` AND upstream policy allowed it (stamped-match or the unstamped rules above); Messages rebuilds `thinking` **and** `redacted_thinking` blocks byte-identically in original order; Responses replays OpenAI-family items minus `status`; Chat folds DeepSeek-family text only. Foreign items drop without emitting anything that looks like reasoning on the target wire.
- **Estimator pin:** `estimate_item_tokens` for `Reasoning` keeps current semantics (max of display text vs base64-scaled signature/encrypted length, **not** sum) so auto-compact thresholds don't shift for existing sessions — test against the existing fixtures (`chat-state/src/actor/state.rs:287-301`).
- **Fixture corpus (Wave 0):** one jsonl corpus with all four legacy generations + the new shape: load → assert item count, inferred payload families, no quarantine; round-trip (load → re-persist → load) stable; corrupt-line quarantine still fires on garbage.
- **Byte-stability gate:** for a DeepSeek-only session on an unchanged model, second-turn request JSON is byte-identical pre/post migration (mirrors Phase 7's zero-behavior-change gate).
- **Policy matrix tests (REASON-05 verify):** stamped same/different provider, model, credential; unstamped × {family match, family mismatch} × {unsigned, signed corroborated, signed uncorroborated}; mid-tool-turn refuse case; drop-with-note keeps assistant text and emits the visible notification; resume with unchanged persisted identity replays byte-exact.
- **Blast radius:** `bin/chat-history-downgrade.rs` updated to fold neutral `display_text` (its two-shapes doc comment gains the third); `capture_transcript.rs`, `session_recap.rs` re-pointed; **no edits** to `CHAT_FORMAT_VERSION`, `session_state.rs`, `copy.rs` version stamps.
- **Known-issue note (out of scope, record it):** `chat_rebuild` drops reasoning by design/accident — after Phase 10 it still produces reasoning-free histories; document in KNOWN-ISSUES so nobody later mistakes rebuild for a safe migration.
- **Security pins:** `credential_id` persists the Phase 9 label only (`env:NAME`, `saved:<provider>`, …); extend `key-leak-check.sh` fixtures with a new-shape reasoning row (Phase 9 09-05 canaries); payloads never rendered (pager shows `display_text` only) and never logged (lengths/hashes only, MODEL-ADAPTATION §13.3).

---

## Contradiction / preference flags

1. **No contradiction with locked decisions.** Root `DECISIONS.md` is the v0.1.0 log; its D5 ("ChatCompletions only") is explicitly reversed for v0.2.0 (PROJECT.md: "reverses D5 for this milestone"). D13 (keys never in saved sessions) is *upheld* by the label-only `credential_id` pin. D11 ("DeepSeek adapter + reasoning_content round-trip + cache-stable prefix authored by ONE agent, never parallelized") still binds: plans 10-01..10-03 (type/bridge, capture/replay, family gates) must be serialized under one implementer, not waved in parallel.
2. **User-preference flag (Q5):** Option A leaves `BackendToolKind`'s rs-wrapped payload inside the neutral contract (chat-state never *imports* wire types, but the contract embeds them). The strictest reading of BACKEND-09's "whole contract" clause would neutralize it too; that is deferred as backlog because it adds a fifth persisted shape for zero reasoning-replay benefit. Surface to the user if they want the strict reading scheduled.
3. **User-preference flag (Q8):** for *unsigned* (DeepSeek) legacy payloads within the same family, the decision replays even when the producing model can't be proven identical — a stricter REASON-05 reading would drop-with-note. Chosen for behavior preservation and the byte-stability gate; the difference is visible only in legacy sessions with a within-family model change. Trivially tightenable in the policy function if the user prefers strict.
