# Roadmap: open-build

## Milestones

- ✅ **v0.1.0 The Freeze** — Phases 1–6 (plus 5.1, 5.2) — shipped 2026-12-11 (override closeout: Phase 5 deferred, REL-05 partial)
- 🚧 **v0.2.0 Open Build** — Phases 7–14 (in progress)

## Overview

v0.2.0 makes the agent provider-agnostic and renames it `open-build`: a provider registry with
per-provider credentials and key-to-host binding, native Anthropic Messages and OpenAI Responses
backends, a provider-neutral reasoning and capability layer, opt-in automatic routing with honest
per-model cost, and a model-adaptive harness proven on a harder eval suite.

The order is deliberate. The two deleted backends are restored first, as a revert against
`1eeb322d^`, so the restored files are renamed exactly once. The rename and the internal `GROK_*`
codemod land next, so every net-new provider, routing and harness file is born with final names.
Registry and key-to-host binding ship in one phase: a registry that accepts user base URLs without
binding credentials is a key-exfiltration feature. The neutral reasoning and capability layer
follows, because a cross-provider route changes host, credential, backend, cache and replay rules
together. Routing comes after binding and the reasoning policy; the super-harness comes after the
capability schema and a measurement upgrade; harness quality comes after the model matrix; the
combined gates, evidence and release dry run come last. The milestone does not publish `v0.2.0`;
the author does.

## Phases

**Phase Numbering:**
- Integer phases (7, 8, 9): Planned milestone work
- Decimal phases (7.1, 7.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

<details>
<summary>✅ v0.1.0 The Freeze (Phases 1–6, 5.1, 5.2) — SHIPPED 2026-12-11</summary>

- [x] Phase 1: Truth Baseline (6/6 plans) — completed 2026-11-23
- [x] Phase 2: Loop-Item Verification (6/6 plans) — completed 2026-11-25
- [x] Phase 3: Pipeline Decoupling & Version (4/4 plans) — completed 2026-11-25
- [x] Phase 4: Distribution Proof (5/5 plans executed; REL-05 partial — the image ships no bwrap)
- [ ] Phase 5: Windows Support (4/5 plans; 05-05 blocked — WIN-03/WIN-05/WIN-06 need a Windows host)
- [x] Phase 5.1: Project Directory Rebrand (INSERTED) (2/2 plans) — completed 2026-11-26
- [x] Phase 5.2: API Key Entry (INSERTED) (1/1 plan) — completed 2026-11-26
- [x] Phase 6: Documentation Truth & Freeze (5/5 plans; verified 7/7) — completed 2026-12-11; freeze at `75246e38`

</details>

- [x] **Phase 7: Backend Restoration (Messages + Responses)** - Restore native Anthropic Messages and OpenAI Responses behind the adapter seam with zero behavior change for existing DeepSeek users. (verified 2026-12-14: 5/5 success criteria, 8/8 requirements; full gate deferred to Phase 14)
- [x] **Phase 8: Rename Foundation + Internal GROK_* Codemod** - Rename the product to `open-build` with readable old state and retire the internal `GROK_*` environment names. (verified 2026-12-15: 13/13 must-haves, RENAME-01..11; full gate green 314==225+89 at ebabcd4a; actionlint/shellcheck/dash/cargo-deny NOT RUN — absent on host, deferred to Phase 14)
- [ ] **Phase 9: Provider Registry + Per-Provider Credentials + Key-to-Host Binding** - Users define providers and per-provider keys; a key can only ever reach its own origin.
- [ ] **Phase 10: Provider-Neutral Model Layer + Reasoning Replay** - One neutral conversation model with per-provider opaque reasoning payloads and a per-model capability table.
- [ ] **Phase 11: Routing, Pins, `/route`, `Route`, Per-Model Cost** - Opt-in routing that is visible, reversible and honestly priced per model.
- [ ] **Phase 12: Evaluation Foundation + Model-Adaptive Super-Harness** - A hard-task eval suite, then per-family prompt, cache and tool defaults proven on it.
- [ ] **Phase 13: Harness Quality and Coding Effectiveness** - Verification, context economy, edit discipline, subagents and planning, all evidence-backed.
- [ ] **Phase 14: Final Gates, Evidence, Release Dry Run** - Prove every invariant together with committed artifacts; the author publishes.

## Phase Details

### Phase 7: Backend Restoration (Messages + Responses)
**Goal**: Restore native Anthropic Messages and OpenAI Responses behind the adapter seam so a configured provider can run a full tool loop on either wire, with the existing DeepSeek Chat Completions path unchanged.
**Depends on**: Nothing (first phase of v0.2.0)
**Requirements**: BACKEND-01, BACKEND-02, BACKEND-03, BACKEND-04, BACKEND-05, BACKEND-06, BACKEND-07, REASON-06
**Success Criteria** (what must be TRUE):
  1. A provider configured with `api_backend = "messages"` completes a 3+ turn tool loop against a mock server, sending `{base}/messages` with `x-api-key`, a required `anthropic-version`, and validated `max_tokens` (with `budget_tokens < max_tokens`).
  2. A provider configured with `api_backend = "responses"` completes the same loop with `store:false`, flat function tools, `instructions`, and `call_id`-paired function calls and outputs, reading usage from `response.completed`.
  3. Against raw-SSE fixtures, unknown non-terminal events and unknown output items never abort a turn, and a truncation, filter or incomplete stop beats tool intent — an incomplete tool call is never executed.
  4. Parallel tool calls on each of the three backends produce exactly N validated results keyed by that protocol's own identity (Chat `index`, Messages block `index`, Responses `item_id`).
  5. Compaction, title, recap, turn-summary and prompt-suggestion side calls complete a session on a Messages or Responses model, and the existing Chat Completions suite is unchanged.
**Pitfalls to embed**: A1 thinking-signature mapping preserved; A2 tool-call identity; A3 stop/truncation precedence; A4 SSE framing (no `[DONE]` assumption outside Chat Completions); A5 usage full-prompt invariant; A6 request conformance; D3 unknown backend values stay fatal; F1 raw-byte fixtures.
**Plans**: 5/5 plans executed (sequential waves 1-5)
**Wave 1**
- [x] 07-01-PLAN.md — Restore Messages wire types, three-variant ApiBackend, converters, and extended StopReason

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 07-02-PLAN.md — Restore sampler client, Messages and Responses stream transforms, and three-backend dispatch

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 07-03-PLAN.md — Envelope-first tolerant decoding and opaque output-item retention

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 07-04-PLAN.md — Stop precedence, tool identity, request conformance, and raw-SSE conformance

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 07-05-PLAN.md — Shell side-call dispatch, restored Messages predicates, and session proof

### Phase 8: Rename Foundation + Internal GROK_* Codemod
**Goal**: The user-visible product is `open-build` everywhere — binary, config home, project dir, env prefix, ACP namespace and docs — existing state stays readable, and the ~435 internal `GROK_*` names are retired in categorized, build-verified commits.
**Depends on**: Phase 7
**Requirements**: RENAME-01, RENAME-02, RENAME-03, RENAME-04, RENAME-05, RENAME-06, RENAME-07, RENAME-08, RENAME-09, RENAME-10, RENAME-11
**Success Criteria** (what must be TRUE):
  1. `open-build --version` and the release artifacts carry the new name (binary, tarballs, `SHA256SUMS`, installers, container, formula), while the old installer still installs old releases.
  2. A user with `~/.deepseek-build`, project `.deepseek/`, `DEEPSEEK_BUILD_*` variables, saved sessions and a `dsb` alias keeps all of it: read fallbacks apply with one warning, no auto-move or merge, and `OPEN_BUILD_*` wins over `DEEPSEEK_BUILD_*`.
  3. ACP outbound methods are `open-build/*`, old `deepseek-build/*` sessions replay, and `branding_surface` rejects old tokens outside an explicit allowlist.
  4. Old `GROK_*` names are absent from product code outside an allowlist, each codemod area builds, the negative egress tests are intact, and `GROK_VERSION` release stamping still works.
  5. README, user guide, config reference and examples use the new names, `check-egress.sh --strict`, `test-install.sh`, `actionlint` and `shellcheck` are green, and installer/README/Homebrew use the canonical `coruairc/open-build` URLs.
**Pitfalls to embed**: E1 branding gate learns the new legacy tokens; E2 `DEEPSEEK_API_KEY` stays a provider key; E3 config-home/project/session migration; E4 release-pipeline coupling; E5 build-time vs runtime vs test `GROK_*`; E6 evidence/repo URL; F3 expected counts.
**Plans**: 5/5 plans executed (sequential waves 1-5)

### Phase 9: Provider Registry + Per-Provider Credentials + Key-to-Host Binding
**Goal**: A user can define a provider, give it a key, and that key can only ever reach that provider's origin — the security invariant of the milestone, shipped together with the registry that would be exploitable without it.
**Depends on**: Phase 8
**Requirements**: REG-01, REG-02, REG-03, REG-04, REG-05, REG-06, REG-07, BIND-01, BIND-02, BIND-03, BIND-04, BIND-05, BIND-06, BIND-07, BIND-08, BACKEND-08
**Success Criteria** (what must be TRUE):
  1. A `[model_providers.<id>]` typo, an unknown security field, or a provider with models and no valid `base_url` is a fatal config error with zero requests sent, and no user provider ever defaults to `api.deepseek.com`.
  2. Provider-scoped models merge by precedence (embedded defaults < provider models < explicit `[model.<id>]`, explicit wins, duplicate ids warn naming both providers), per-provider keys load/save/remove in `credentials.json` (atomic 0600, other entries preserved), and `provider/model` identity works in `/model`, `--model`, session persistence, the status line and headless JSON, with the picker grouped by provider.
  3. Two-origin canaries prove provider A's key never appears on provider B's request, `DEEPSEEK_API_KEY` never reaches an Anthropic mock, every 3xx redirect becomes an actionable error with zero second-hop requests, the lookalike-host table is rejected, and final request assembly applies the per-backend/provider header policy with no credential header outside the binding origin.
  4. Old DeepSeek config resolves identically through the synthesized built-in `deepseek` provider; key precedence (model inline > provider `env_key` > auth-provider token > saved key) has no global fallback outside that provider and fails closed naming the provider and the fix; lower-trust layers (campaign patches, overlay, project config, requirements) cannot create or redirect a provider or credential.
  5. `open-build inspect` reports resolved provider, origin, backend and credential source id (never the value), `config_docs` covers registry keys and the backend enum, and `key-leak-check.sh` is green over a two-provider session with per-provider canaries.
**Pitfalls to embed**: B1 global key fallback; B2 redirects; B3 SSRF/rebinding; B4 lookalike hosts; B5 key side channels; B6 credential precedence/inheritance; D1 typo fail-closed; D2 single source of truth/migration; D3 backend validation; D4 lower-trust layers; F4 no egress wildcard; T19/T20 (no keys in project config, egress configured-only).
**Plans**: TBD

### Phase 10: Provider-Neutral Model Layer + Reasoning Replay
**Goal**: One neutral conversation model carrying per-provider opaque reasoning payloads, plus a per-model capability table, so reasoning survives replay and provider switches by explicit policy.
**Depends on**: Phase 7, Phase 9
**Requirements**: REASON-01, REASON-02, REASON-03, REASON-04, REASON-05, REASON-07, BACKEND-09, ADAPT-01, ADAPT-07
**Success Criteria** (what must be TRUE):
  1. A neutral `ReasoningItem` round-trips each provider's reasoning bytes verbatim, old sessions with legacy `ReasoningContent` still load, and the bridge to `rs::ReasoningItem` keeps existing paths working.
  2. Anthropic signed thinking blocks replay complete and byte-identical in original order alongside `tool_use`; OpenAI reasoning items replay in order with `encrypted_content` in stateless mode; the DeepSeek backfill and typographic-quote repair run only on DeepSeek-family turns.
  3. A provider/model switch drops reasoning with a visible note while keeping assistant text (and refuses only when the provider requires preservation); resume never replays another provider's reasoning; no signature or encrypted content is ever fabricated.
  4. Golden trajectories sent through all three backends produce equivalent neutral responses, and `xai-chat-state` imports no provider wire type.
  5. The capability schema resolves family, limits, reasoning, tool, cache, sampling, prompt and request fields with conservative `Generic` defaults, rejects contradictions at load, and every family's usage adapter keeps `prompt_tokens` as the full prompt.
**Pitfalls to embed**: A1 reasoning stored as a string; A5 usage normalization; M1 model-id ambiguity; the model-adaptation critical list (tool result placement, sampling-parameter policies, forced tool choice, cache invalidation, pricing fallback).
**Plans**: TBD

### Phase 11: Routing, Pins, `/route`, `Route`, Per-Model Cost
**Goal**: Opt-in automatic routing that is visible, reversible and honestly priced, with one decision per user prompt and per-model cost taken from the usage ledger.
**Depends on**: Phase 9, Phase 10
**Requirements**: ROUTE-01, ROUTE-02, ROUTE-03, ROUTE-04, ROUTE-05, ROUTE-06, ROUTE-07, ROUTE-08
**Success Criteria** (what must be TRUE):
  1. Routing is `off` by default and a default session behaves exactly as today; an enabled policy makes one decision per user prompt, held across every sampler round and tool call of that turn.
  2. `/model` and `/effort` pin the session and routing never overrides a pin; the pin persists in the session file and resume restores the pin (not the last route); clearing it is one command or flag.
  3. `/route` shows policy, targets, last/next decision and reason and is reversible in one step (`off|auto|low|high|cheap|strong|unpin`), and the ACP `model_routing` option mirrors it.
  4. The opt-in `Route` status-line item renders the served model, provider and reason, with a turn-log breadcrumb when the item is off.
  5. A mixed-model session total equals the sum of per-model ledger rows in both TUI and headless JSON (provider-reported cost wins, an unpriced model shows "unpriced" with no estimate), and eligibility-guard failures skip routing with a recorded reason and never error.
**Pitfalls to embed**: C1 cache-destroying route thrash; C2 pin/resume; C3 a cross-provider route carries more than a model string; C4 whole-session single-model pricing; C5 headless/resume/compaction/subagent paths; M3 route visibility; D14 unknown pricing ("unpriced").
**Plans**: TBD

### Phase 12: Evaluation Foundation + Model-Adaptive Super-Harness
**Goal**: An eval suite that can measure hard work, then per-family prompt, caching and tool defaults proven on it — measurement before any adaptation claim.
**Depends on**: Phase 7, Phase 9, Phase 10, Phase 11
**Requirements**: QUAL-01, ADAPT-02, ADAPT-03, ADAPT-04, ADAPT-05, ADAPT-06, ADAPT-08
**Success Criteria** (what must be TRUE):
  1. The upgraded suite runs L2 repo-scale, L3 long-horizon and L4 adversarial tasks with process metrics, trajectory capture, paired confidence intervals, a five-run re-baseline and a held-out set, and both-ways fixture validation passes.
  2. The prompt is a shared core plus a per-family block: volatile date/cwd facts are delivered late, the DeepSeek block drops the unverified 128-token claim, no family block names another provider, and the re-encrypted templates are not stale.
  3. Per-family request lowering emits golden requests: Anthropic omits unsupported sampling parameters and uses adaptive thinking/effort where supported, OpenAI uses `reasoning.effort`/`max_output_tokens`, DeepSeek keeps `thinking`/`reasoning_content`, and forced tool choice downgrades with one warning per model.
  4. Cache layout keeps a stable tool array and system instruction with append-only messages; Anthropic places at most four `cache_control` breakpoints at stable boundaries; `prompt_cache_key` is sent only where the backend forwards it; the tool manifest never swaps mid-session.
  5. The per-family harness matrix (edit format, thinking policy, descriptions, compaction) is measured one variable per arm, timeouts and retries are classified per family, and `docs/TUNING.md` records every arm including failures.
**Pitfalls to embed**: the at-ceiling caveat (E3 results are cost-only, never evidence of sufficiency); prompt anti-patterns (128-token claim, timestamps in the system prefix, reordered tools); cache invalidation; sampling-parameter 400s; a version-sensitive model matrix; no native Gemini backend in this milestone.
**Plans**: TBD

### Phase 13: Harness Quality and Coding Effectiveness
**Goal**: Verification, context economy, edit discipline, subagents and planning land as harness mechanisms with measured evidence, not prompt rules.
**Depends on**: Phase 12
**Requirements**: QUAL-02, QUAL-03, QUAL-04, QUAL-05, QUAL-06, QUAL-07, QUAL-08, QUAL-09
**Success Criteria** (what must be TRUE):
  1. A "done" claim requires a verification event: the narrowest project check runs at turn end after edits when none ran since the last edit, failures feed back within the continuation cap, a green run checkpoints, and seeded-bug tasks show the false-done rate drops.
  2. Observation masking before summarization replaces old tool outputs with one-line placeholders, keeps the last K results plus errors, current reads and verification, never masks the system prompt, request or plan, and reduces cost per solved task without losing post-compaction recovery.
  3. Content-anchored edit tiers (exact LF, typographic normalization, trailing-whitespace normalization) pass the 30-case corpus with CRLF offset mapping, unique-match default, already-applied and miss hints, per-path locks and atomic writes, and first-try edit success is instrumented.
  4. Subagent roles `explore`, `plan`, `general` and `review` run with fresh review context, a ~2K-token evidence summary, background completion and depth/concurrency caps, with no parallel writers; main-context token share is recorded.
  5. Plan policy and the clean-context reviewer are measured on the hard suite, and E3a/E3b/E3d are re-run per family with a paired experiment log in `docs/TUNING.md`.
**Pitfalls to embed**: prompt-only verification (must be a runnable gate); line-number edit ranges (silent corruption); summarize-before-mask; parallel writers without disjoint scopes; same-context self-review; flaky eval.
**Plans**: TBD

### Phase 14: Final Gates, Evidence, Release Dry Run
**Goal**: Prove every invariant together on the final tree with committed artifacts, and leave publishing `v0.2.0` to the author.
**Depends on**: Phase 7, Phase 8, Phase 9, Phase 10, Phase 11, Phase 12, Phase 13
**Requirements**: GATE-01, GATE-02, GATE-03, GATE-04, GATE-05, GATE-06, GATE-07, GATE-08
**Success Criteria** (what must be TRUE):
  1. `cargo fmt --all --check`, clippy 0 errors and the full workspace suite are green on the final tree, with the count-asserted `test-gate.expected` refreshed from a green run (provenance recorded, never hand-edited) and the `config-docs` step included.
  2. `check-egress.sh --strict` exits 0 with a per-provider runtime audit allowing exactly one API host per run, a negative test refuses an unconfigured provider host, and `key-leak-check.sh --scan` is green with per-provider canaries and no key in argv or logs.
  3. `branding_surface`, `test-install.sh`, `actionlint` and `shellcheck` pass, installing from a fake new-name release works, and the config reference, custom-models and status-line pages describe the shipped surface.
  4. Opt-in live smoke per backend (3+ turns with tools, parallel calls, reasoning replay, usage and cost) is recorded with normalized, leak-scanned transcripts, while the default gate stays wiremock-only.
  5. The release dry run produces tarballs carrying `LICENSE`, `NOTICE` and `THIRD-PARTY-NOTICES` with SHA-256 verified before extraction, `DECISIONS.md`, `KNOWN-ISSUES.md`, `TESTING.md` and `AGENTS.md` are refreshed, and no `v0.2.0` tag exists unless the author publishes.
**Pitfalls to embed**: F2 ambient keys; F3 expected counts; F4 egress widening; F5 live-smoke cost/leak; E4 release coupling; the "looks done but isn't" checklist.
**Plans**: TBD

## Progress

**Execution Order:**
Phases execute in numeric order: 7 → 8 → 9 → 10 → 11 → 12 → 13 → 14

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 7. Backend Restoration (Messages + Responses) | 5/5 | Complete | 2026-12-14 |
| 8. Rename Foundation + Internal GROK_* Codemod | 5/5 | Complete (verified 13/13) | 2026-12-15 |
| 9. Provider Registry + Per-Provider Credentials + Key-to-Host Binding | 0/TBD | Not started | - |
| 10. Provider-Neutral Model Layer + Reasoning Replay | 0/TBD | Not started | - |
| 11. Routing, Pins, /route, Route, Per-Model Cost | 0/TBD | Not started | - |
| 12. Evaluation Foundation + Model-Adaptive Super-Harness | 0/TBD | Not started | - |
| 13. Harness Quality and Coding Effectiveness | 0/TBD | Not started | - |
| 14. Final Gates, Evidence, Release Dry Run | 0/TBD | Not started | - |
