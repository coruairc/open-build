# Requirements: open-build

**Defined:** 2026-12-11
**Milestone:** v0.2.0 Open Build
**Core Value:** One key in, a trustworthy daily coding agent out: the right model on every turn, zero traffic to any host you did not configure, and a release you can install with confidence.

## v1 Requirements

Requirements for this milestone. Each maps to exactly one roadmap phase. P0 = must ship; P1 = should ship; P2 = if safe.

### REG — Provider registry & per-provider credentials

- [ ] **REG-01** (P0): `[model_providers.<id>]` parses `name`, `base_url`, `api_backend`, `auth_scheme`, `credential`, `env_key`, `anthropic_version`, `store`; a provider with models and no valid `base_url`, or an unknown security field, is a fatal config error and never defaults to `api.deepseek.com`.
  - Verify: Typo fixture produces a config error and zero requests
- [ ] **REG-02** (P0): Provider-scoped models via `[[model_providers.<id>.models]]`; merge precedence is embedded defaults < provider models < explicit `[model.<id>]`; duplicate ids warn naming both providers; explicit entry wins.
  - Verify: Precedence matrix test
- [ ] **REG-03** (P0): Per-provider credential API: load/save/remove a key by provider id in `credentials.json`; atomic 0600 write; preserve other entries; refuse insecure permissions, empty/control-character keys; file stays version 1; legacy `"deepseek"` id maps to the built-in provider.
  - Verify: Store tests incl. 0600 and preservation
- [ ] **REG-04** (P0): Provider-qualified identity `provider/model` works in `/model`, `--model`, session persistence, status line, and headless JSON; unambiguous bare ids still resolve; picker groups by provider and excludes models with no resolving credential.
  - Verify: Parser tests plus two providers exposing the same model id
- [ ] **REG-05** (P0): A built-in `deepseek` provider is synthesized from the legacy endpoints/default catalog/saved `"deepseek"` key; the global `DEEPSEEK_API_KEY`/`DEEPSEEK_BUILD_API_KEY`/saved deepseek key are usable only by that provider.
  - Verify: Old/new config fixture resolves identically; cross-provider global-key test fails closed
- [ ] **REG-06** (P1): Lower-trust layers (campaign patches, `DEEPSEEK_BUILD_CONFIG` overlay, project config, requirements) cannot create or redirect a provider or credential; registry tables are in the deny/strip lists and kept out of the overlay allowlist.
  - Verify: One negative test per layer
- [ ] **REG-07** (P1): `open-build inspect` reports resolved provider, origin, backend, credential source id (never the value), and model catalog; `config_docs` covers registry keys and the backend enum.
  - Verify: `config-docs` pass plus inspect snapshot

### BIND — Key-to-host binding & SSRF defense

- [ ] **BIND-01** (P0): Every credential carries one owner provider and a bound origin (scheme + lowercase host + normalized port); a model that overrides the provider origin but declares no own credential loses the inherited credential with a warning.
  - Verify: Resolution test for origin override
- [ ] **BIND-02** (P0): `SamplingClient::new` captures the binding; `build_json_request` authorizes the final URL origin before send and refuses mismatch; the error names provider and origins, never the key.
  - Verify: Unit test at the choke point; no request emitted
- [ ] **BIND-03** (P0): Config validation: HTTPS required for non-loopback; userinfo/fragments rejected; loopback/private/link-local/CGNAT/benchmark/IPv4-mapped ranges rejected unless explicit `allow_local_provider`; connect-time IP pin or peer re-check defeats DNS rebinding; base-URL `/v1` convention documented and duplicate version segments rejected.
  - Verify: Address-class corpus, rebinding resolver test, copied-URL forms
- [ ] **BIND-04** (P0): Redirects are disabled on every credential-bearing sampling client; a 3xx becomes an actionable configuration error; no auth or env header survives a hop.
  - Verify: Loopback 301/302/307/308 canary: second server records zero requests
- [ ] **BIND-05** (P0): Two-origin canary suite proves provider A's key never appears on provider B's request, `DEEPSEEK_API_KEY` is never sent to the Anthropic mock, and a lookalike host table (subdomain, suffix, userinfo, port, scheme downgrade, trailing dot, punycode, uppercase, IP literal) is rejected.
  - Verify: Wiremock header assertions
- [ ] **BIND-06** (P1): Per-provider precedence is model inline > provider `env_key` (first set) > auth-provider token > saved key; no global fallback outside the built-in deepseek provider; a missing key fails closed naming the provider and the fix.
  - Verify: Precedence matrix
- [ ] **BIND-07** (P1): No literal secrets in `extra_headers`/`query_params` for registry providers (env-referenced headers only); auth-header redaction is derived from the credential slot; provider error bodies and URLs are scrubbed; `auth_prefix` logging is not widened.
  - Verify: Config rejection + log scan
- [ ] **BIND-08** (P1): `key-leak-check.sh` covers per-provider canaries (`sk-`, `sk-ant-`, `sk-proj-`, `key=` shapes), defaults to fail-closed, and is green over a two-provider session.
  - Verify: Script run + planted-leak negative

### BACKEND — Native Anthropic Messages + OpenAI Responses backends

- [x] **BACKEND-01** (P0): `ApiBackend` has `ChatCompletions`, `Responses`, `Messages` with serde `chat_completions`/`responses`/`messages`; restored per-variant `supports_native_schema` (Messages false), `forwards_prompt_cache_key` (Responses true), `default_max_request_bytes` (50 MiB/50 MiB/30 MB).
  - Verify: Enum/serde tests; config values from the user guide parse
- [x] **BACKEND-02** (P0): Messages backend sends `{base}/messages` with default `x-api-key`, a configurable required `anthropic-version`, and required `max_tokens` (validated, `budget_tokens < max_tokens`); top-level `system`; `tool_use`/`tool_result` blocks; streaming `thinking`/`signature_delta`; usage full prompt = input + cache read + cache creation.
  - Verify: Raw request-byte and SSE fixtures; token invariant on known numbers
- [x] **BACKEND-03** (P0): Responses backend sends `/responses` with `store:false`, input item array, flat function tools, `instructions`, `reasoning.effort`; `function_call`/`function_call_output` paired by `call_id`; usage from `response.completed`; `incomplete_details`/`failed` mapped; `patch_reasoning_text_types` retained.
  - Verify: Mock server request/response tests
- [x] **BACKEND-04** (P0): SSE decoding is tolerant: parse the event envelope first; unknown non-terminal events are skipped with a debug log; unknown output items are retained as raw JSON for replay; terminal `message_delta`/`completed` parsing cannot discard already-streamed content; no `[DONE]` assumption outside Chat Completions.
  - Verify: Adversarial event corpus + unknown-event fixture
- [x] **BACKEND-05** (P0): `StopReason` is extended (Stop, Length, ToolCalls, ContentFilter, StopSequence, Pause, Refusal, ContextWindowExceeded, Incomplete, ProviderUnavailable, Interrupted, ProtocolError) with the raw provider reason retained; truncation/filter/incomplete beats tool intent; an incomplete tool call is never executed.
  - Verify: Table-driven stop values incl. incomplete-with-tool-call
- [x] **BACKEND-06** (P0): Each backend passes a raw-SSE and request-byte conformance suite: create, stream, parallel tool calls, thinking, usage, 429/5xx, and a 3+ turn tool loop; assertions cover path, auth header, required fields, system placement, and tool schema shape.
  - Verify: `wiremock` suite; byte-boundary split property test
- [x] **BACKEND-07** (P1): Compaction, title, recap, turn-summary, and prompt-suggestion side calls dispatch per backend and complete a session on a non-Chat model.
  - Verify: Forced compaction/summary test on Messages and Responses
- [ ] **BACKEND-08** (P1): Final request assembly applies per-backend/provider policy: product tracking headers only to the built-in DeepSeek provider; auth/version/content headers by scheme; `max_request_bytes` per backend; `env_http_headers` included; no credential header outside the binding origin.
  - Verify: Header snapshot tests; header-policy unit tests
- [ ] **BACKEND-09** (P1): `xai-chat-state` imports no provider wire type (`ChatCompletion*`, `messages::`, `types::responses`); the neutral `ConversationRequest`/`ConversationResponse`/`ConversationItem`/`TokenUsage`/`ApiBackend` remains the whole contract.
  - Verify: CI grep/test over `xai-chat-state/src`

### REASON — Reasoning replay across providers

- [ ] **REASON-01** (P0): A neutral `ReasoningItem { display_text, provider, model, provider_payload, credential_id? }` preserves provider bytes verbatim; bridges to/from `rs::ReasoningItem` keep existing paths working; legacy `ReasoningContent` is read-only for old sessions.
  - Verify: Round-trip tests; old-session fixture loads
- [ ] **REASON-02** (P0): Anthropic `thinking` and `redacted_thinking` blocks are replayed complete, unmodified, in original order alongside `tool_use`; they are never synthesized or edited; signature round-trip is byte-identical.
  - Verify: Signature byte test and modified-block rejection fixture
- [ ] **REASON-03** (P0): OpenAI reasoning items are replayed in order with function calls; stateless requests include `reasoning.encrypted_content`; a reasoning item is never replayed by id in stateless mode; unknown output items are preserved.
  - Verify: Two-turn stateless replay fixture
- [ ] **REASON-04** (P0): DeepSeek `reasoning_content` backfill and typographic-quote repair remain DeepSeek-family only; no generic sanitizer runs on Messages/Responses turns.
  - Verify: Cross-backend sanitizer negative tests
- [ ] **REASON-05** (P0): Switch policy: same provider+model+credential → byte-exact replay; different provider/model → drop reasoning with a visible note while keeping assistant text; a provider that requires preservation → refuse the switch with an actionable error; resume restores the pin, never another provider's reasoning; no fabricated signature/encrypted data.
  - Verify: Switch/resume matrix per backend
- [x] **REASON-06** (P1): One tool-call accumulator per backend keyed by the correct identity (Chat `index`, Messages block `index`, Responses `item_id`; `output_index` for ordering only); the done/stop event is authoritative for arguments; N started calls require N validated results with parseable JSON, else the turn fails.
  - Verify: Parallel-call raw fixtures; N calls → N results
- [ ] **REASON-07** (P1): Golden-trajectory tests send the same internal transcript through all three backends and assert equivalent neutral responses; second-turn replay byte-matches what each provider requires; signature/encrypted-content lengths are unchanged.
  - Verify: Golden corpus per backend

### ROUTE — Routing, pins, `/route`, `Route`, per-model cost

- [ ] **ROUTE-01** (P0): `[models.routing]` supports `off|low|high|auto` (default off); `cheap`/`strong` are catalog ids resolved to full `RouteTarget {catalog_id, provider_id, model, origin, credential, context_window, pricing_model, effort, thinking}`; no hardcoded vendor model ids.
  - Verify: Config test; default-off behavior identical to today
- [ ] **ROUTE-02** (P0): The session owns one routing decision per user prompt at turn entry, held across all sampler rounds and tool calls; the classifier is pure/local; the sampler routing opinion is deleted; a per-request `SamplerConfig` override carries the routed target.
  - Verify: Request-body test: routed model per prompt; one decision in a multi-round tool loop
- [ ] **ROUTE-03** (P0): `/model` and `/effort` create a session pin; the pin suppresses routing and always wins; the pin persists in the session file and resume restores the pin (not the last route); clearing the pin is one command/flag.
  - Verify: Pin → route → resume test
- [ ] **ROUTE-04** (P0): `/route` shows policy, targets, last/next decision, and reason; `/route off|auto|low|high|cheap|strong|unpin` is reversible in one step; ACP exposes `model_routing` as a `SetSessionConfigOption`.
  - Verify: Slash/ACP tests; revert test restores configured model
- [ ] **ROUTE-05** (P0): An opt-in `Route` status-line item renders the served model, provider, and reason; the payload is additive and does not bump the schema version; a turn-log breadcrumb exists for users without the item.
  - Verify: Status-line fixture + guide-sync test
- [ ] **ROUTE-06** (P0): Cost is computed from `UsageLedger.by_model` keyed by the actually served/pricing catalog id; TUI and headless share one pricing function; a mixed-model session total equals the sum of per-model rows; provider-reported cost wins; an unknown/unpriced model shows "unpriced" with no estimate (D14 amended).
  - Verify: Mixed-model hand-math test; TUI/JSON equality
- [ ] **ROUTE-07** (P1): Headless JSON includes the served model/provider and per-model usage rows; TUI and headless agree exactly on a routed turn; `estimate: true` is retained.
  - Verify: Headless fixture + equality test
- [ ] **ROUTE-08** (P1): Eligibility guards: no pin, same `agent_type`/`model_family` by default (cross-family opt-in), credential resolves and is bound, context window fits the current prompt plus reserve, model visible/selectable; a failed guard skips routing with a recorded reason and never errors; subagents route only if configured.
  - Verify: Guard matrix; skipped-route reason visible

### RENAME — Product rename & migration

- [ ] **RENAME-01** (P0): Brand constants flip in one file: `NAME=open-build`, `CONFIG_DIR_NAME=.open-build`, `PROJECT_DIR_NAME=.ob`, `SYSTEM_CONFIG_DIR=/etc/open-build`, `ENV_PREFIX=OPEN_BUILD`, `HOME_ENV_VAR=OPEN_BUILD_HOME`, `HEADER_PREFIX=x-open-build`, new `ACP_NAMESPACE=open-build`; legacy constants are added alongside.
  - Verify: Branding unit tests
- [ ] **RENAME-02** (P0): Binary, artifacts, release workflow, installers, container, and Homebrew formula rename atomically: `[[bin]] open-build`, tarball names, `SHA256SUMS` patterns, `--version` greps, `install.sh`/`install.ps1`, `ob` no-clobber, and `scripts/test-install.sh`; the old installer still installs old releases.
  - Verify: Fake-release install harness + `actionlint`/`shellcheck`
- [ ] **RENAME-03** (P0): Config-home precedence: `OPEN_BUILD_HOME` > `DEEPSEEK_BUILD_HOME` (warn) > `~/.open-build` > `~/.deepseek-build` read in place (warn once) > create `~/.open-build`; no auto-move or merge; credentials/sessions/logs stay together.
  - Verify: Five-branch temp-home tests
- [ ] **RENAME-04** (P0): Project-dir precedence `.ob` > `.deepseek` > `.grok`; `.ob` wins when both exist; writes go only to `.ob`; project config still cannot store keys.
  - Verify: Fixture tests for precedence and key rejection
- [ ] **RENAME-05** (P0): Product env precedence `OPEN_BUILD_*` > `DEEPSEEK_BUILD_*` with a one-time warning; `DEEPSEEK_API_KEY` remains the DeepSeek provider credential and is not renamed; provider keys keep vendor names; the lookup helper never logs values.
  - Verify: Env precedence tests; legacy DeepSeek auth still works
- [ ] **RENAME-06** (P0): ACP outbound methods advertise `open-build/*`; inbound parsing accepts `deepseek-build/*` for one release; persisted session method strings are dual-read; `branding_surface` asserts the new namespace and rejects old tokens outside an explicit allowlist.
  - Verify: Branding test + old-session replay fixture
- [ ] **RENAME-07** (P0): Internal `GROK_*` codemod: 435 names / 1,529 occurrences / 284 files renamed in categorized commits (build/CI and workflow first, runtime per crate, tests, scripts/evals/docs); no silent env fail-open; `GROK_VERSION` and release stamping handled; negative egress tests intact.
  - Verify: Per-area builds; old names absent from product code with allowlist; release dry run
- [ ] **RENAME-08** (P1): README/user guide/config reference/examples use `open-build`, `~/.open-build`, `.ob`, `OPEN_BUILD_*`; non-affiliation disclaimer covers Open Build Service/OpenBuild; historical evidence is not rewritten; attribution/NOTICE files ship.
  - Verify: Docs example test; evidence allowlist
- [ ] **RENAME-09** (P1): Installer creates `ob` only when no real file exists; `dsb` remains a deprecated alias for one release; uninstall removes only links it owns.
  - Verify: Installer harness assertions
- [ ] **RENAME-10** (P1): `check-egress.sh --strict` treats `deepseek-build`/`DEEPSEEK_BUILD` as legacy-branding tokens with auditable `egress-allow:` markers; HARD patterns unchanged; gate exits 0.
- [ ] **RENAME-11** (P1): Installer, release workflow, README and Homebrew references use the canonical `coruairc/open-build` repository (the old `coruairc/deepseek-build` URL redirects); the existing installer still installs old releases; no forced GHCR package rename.
  - Verify: Installer harness against the canonical URLs; old-URL redirect check
  - Verify: Gate run

### ADAPT — Model-adaptive harness

- [ ] **ADAPT-01** (P0): A per-model capability schema covers family, wire, context/output limits, reasoning support/surface/round-trip/preserve/effort levels/default/display/disable, tool parallel/disable/choice/strict/result placement, cache mechanism/max breakpoints/min tokens/TTL/usage fields/invalidators, sampling parameter policies, max-output field/range/stop count, prompt system role/formatting/reasoning instruction/cache layout/family block, and request max bytes/timeout/stream usage; conservative `Generic` defaults; explicit overrides win; invalid combinations fail at load.
  - Verify: Capability resolution tests; contradictions rejected
- [ ] **ADAPT-02** (P0): The prompt is split into a shared core plus a per-family block; `<deepseek_model>` moves to the DeepSeek block and drops the unverified 128-token claim; volatile date/cwd facts are delivered late, not in the cached system prefix; no family block names another provider; templates are re-encrypted.
  - Verify: `encrypt_templates.py`, `test_encrypted_templates_not_stale`, prompt snapshot per family
- [ ] **ADAPT-03** (P0): Per-family request lowering: Anthropic omits `temperature`/`top_p`/`top_k` unless the capability accepts them and uses adaptive thinking + `output_config.effort` where supported (budget otherwise); OpenAI uses `reasoning.effort`/`max_output_tokens`; DeepSeek keeps `thinking` + `reasoning_content`; forced tool choice is downgraded per capability with one warning per model.
  - Verify: Golden request fixtures per family
- [ ] **ADAPT-04** (P0): Cache layout discipline per family: stable tool array first, stable system instruction, append-only messages; Anthropic places at most four `cache_control` breakpoints at stable boundaries; DeepSeek/OpenAI rely on a byte-stable prefix; `prompt_cache_key` is sent only where the backend forwards it.
  - Verify: Request-byte tests; prefix-hash stability test
- [ ] **ADAPT-05** (P1): A cache-warmth oracle derives warmth from the last request time and provider TTL; the harness never mutates the middle of a warm prefix; tool-result clearing/pruning runs only when cold or at a compaction boundary; cache hit ratio is visible in `/usage`/status.
  - Verify: Warm/cold policy tests; cache-hit telemetry
- [ ] **ADAPT-06** (P1): Per-family tool policy selects the preferred edit format (`search_replace`/`hashline` for content-anchored families, `apply_patch` for models trained on it), parallel-call guidance, manifest/description verbosity, and lean descriptions for small-context models; the tool manifest does not swap mid-session.
  - Verify: Manifest snapshot per family; tool-policy unit tests
- [ ] **ADAPT-07** (P1): Usage/stop adapters per family preserve the invariant `prompt_tokens` is the full prompt (Anthropic sums input + cache read + cache creation), expose the cached subset, cache creation/write, and reasoning tokens, and retain the raw stop reason; `total_tokens` comes from the provider when reported.
  - Verify: Invariant fixtures per family
- [ ] **ADAPT-08** (P2): Per-family timeouts/retry classification: long chunk timeout for DeepSeek, `retry-after` capped, certificate failures never retried, unreachable-host budget separate, and at most one capability-correction retry.
  - Verify: Retry classifier tests

### QUAL — Harness quality

- [ ] **QUAL-01** (P0): Eval upgrade before adaptation claims: L2 repo-scale Rust-first tasks (12–20), L3 long-horizon tasks (8–12), L4 adversarial/trap tasks (6–10); process metrics (edit failures, verification coverage, turns to first correct patch, compactions); trajectory capture; paired confidence intervals; five-run re-baseline; a held-out set.
  - Verify: Suite runs; both-ways fixture validation; paired report
- [ ] **QUAL-02** (P0): Verify-before-done gate: detect the narrowest project check, run it at turn end when files changed and no check ran since the last edit, feed truncated failures back within the existing continuation cap, fail open on timeout, and checkpoint on green; a "done" claim requires a verification event.
  - Verify: False-done and self-undo tests; seeded-bug tasks
- [ ] **QUAL-03** (P0): Observation masking before summarization: replace old tool outputs with one-line placeholders (command, exit code, bytes, saved path), keep the last K≈5–10 results plus errors/current reads/current verification, and summarize only if the context is still over threshold; never mask the system prompt, current request, or plan.
  - Verify: Cost per solved task; post-compaction recovery
- [ ] **QUAL-04** (P0): Context economy: centrally enforced per-tool result caps with a full-output file and a continuation pointer; read-before-write completed including Bash-read equivalence, partial-read rejection, and CRLF handling; Bash mutation detection invalidates read state/LSP; no default vector index.
  - Verify: Edit/diagnostic tests; truncation pointer test
- [ ] **QUAL-05** (P0): Edit discipline: content-anchored tiers (exact LF view → typographic normalization → line-wise trailing-whitespace), unique-match default, "already applied" and miss hints, CRLF offset mapping, per-path lock, atomic write; line-number ranges never default; first-try edit success is instrumented.
  - Verify: 30-case edit corpus; telemetry
- [ ] **QUAL-06** (P1): Subagent roles: `explore` (read-only, Flash), `plan`, `general`, `review` (fresh context, task + diff + checks); background by default with a completion message; depth/concurrency caps; ~2K-token summary contract with file:line evidence; no parallel writers without declared disjoint scopes.
  - Verify: Subagent tests; main-context token share
- [ ] **QUAL-07** (P1): Plan policy: auto-suggest for tasks touching ≥3 files or feature requests; feed the issue text, not a repo map; cap plan output; periodic plan reminder; skip planning for short fixes; do not grade compliance.
  - Verify: L3 pass/turn/cost comparison
- [ ] **QUAL-08** (P1): Clean-context reviewer for large diffs (task, diff, check output, read-only tools; concrete failing scenario or approve; budget cap; different model when available) and an evidence convention in the final message.
  - Verify: Reviewer fixtures; false-done delta
- [ ] **QUAL-09** (P1): Re-run E3a/E3b/E3d on the hard suite; measure the per-family harness matrix (edit format, thinking policy, descriptions, compaction) one variable per arm; TUNING.md entries include failures; ceiling results are never cited as settled.
  - Verify: Paired experiment log

### GATE — Gates & evidence

- [ ] **GATE-01** (P0): `cargo fmt --all --check`, clippy 0 errors, and the workspace test suite are green; the count-asserted `test-gate.expected` is refreshed on a green run with provenance, never hand-edited; the `config-docs` step is included.
  - Verify: Gate script output
- [ ] **GATE-02** (P0): `check-egress.sh --strict` exits 0; runtime egress is audited per provider with one allowed API host per run (no wildcard); a negative test proves an unconfigured provider host is refused.
  - Verify: Per-provider audit + negative test
- [ ] **GATE-03** (P0): `key-leak-check.sh --scan` is green over `docs/evidence/` and new transcripts with per-provider canaries; default mode is fail-closed; no key appears in argv or logs.
  - Verify: Script run + planted-key negative
- [ ] **GATE-04** (P0): `branding_surface`, `test-install.sh`, `actionlint`, and `shellcheck` are green after the rename; installing from a fake new-name release works; old-release install is documented.
  - Verify: Gate run
- [ ] **GATE-05** (P0): Opt-in live smoke per backend with throwaway keys: 3+ turns with tools, parallel calls, reasoning replay, and usage/cost; transcripts are normalized and scanned; the default gate uses wiremock only.
  - Verify: Recorded evidence per provider
- [ ] **GATE-06** (P0): `config_docs` plus worked-example parse tests pass; `26-config-reference.md`, `11-custom-models.md`, and `25-status-line.md` are updated in the same phase as the code.
  - Verify: Docs tests
- [ ] **GATE-07** (P1): Release dry run on a throwaway tag; tarballs contain `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`; the installer verifies SHA-256 before extraction; no `v0.2.0` tag unless the author publishes.
  - Verify: Dry-run artifacts
- [ ] **GATE-08** (P1): `DECISIONS.md` records the D5 reversal, the D14 unknown-price amendment, and the D1/D2/O4 rename entry; `AGENTS.md` §0, `KNOWN-ISSUES.md`, and `TESTING.md` are refreshed with the new gates/evidence.
  - Verify: Document review

## v2 Requirements

Acknowledged but deferred beyond v0.2.0.

### Providers

- **GEMINI-01**: Native Google Gemini backend (Gemini is reachable in v0.2.0 through an OpenAI-compatible gateway; the capability schema may reserve Google fields).
- **PROVIDER-UI-01**: Interactive provider-aware key-entry modal and `/provider add` flow (env/`env_key`/auth-provider/saved-file cover v0.2.0).
- **DISCOVERY-01**: Live model capability discovery or model-catalog fetch (explicitly not added; the registry is data-only).

### Internals

- **CRATE-01**: Rename the internal `xai-grok-*` crate and package names (decision D2 keeps them; O4 stays open).
- **TAP-01**: Publish the Homebrew tap repository and activate it (the in-tree formula is already proven).

## Out of Scope

Explicitly excluded from this milestone, with the reason.

| Feature | Reason |
|---------|--------|
| Native Gemini backend | A backend-sized project; Gemini works through an OpenAI-compatible gateway |
| Parallel writer subagents | Evidence shows contradictory parallel writers collapse quality and merge conflicts; read-only explorers and one writer only |
| Vector code index / embeddings | No measured coding-quality gain for this harness; adds a dependency and a context-staleness class |
| Auto-generated giant AGENTS.md | Instruction bloat; progressive disclosure with a short always-on file wins |
| Prompt-only verification rules | Verification must be a runnable gate, not an instruction |
| Renaming internal `xai-grok-*` crates | D2 keeps them; O4 remains open (tracked as CRATE-01 in v2) |
| Publishing `v0.2.0` | The author publishes the release; this milestone produces the tree, proof and freeze refs |
| New outbound destinations | No catalog discovery, no telemetry, no pricing fetch; only configured providers and MCP hosts |
| OAuth, accounts, hosted service | The product is a key you supply |

## Traceability

Finalized by the v0.2.0 roadmap. Each requirement maps to exactly one roadmap phase; phases 7–14 continue from v0.1.0's Phase 6.

| Requirement | Phase | Status |
|-------------|-------|--------|
| BACKEND-01 | Phase 7 | Complete |
| BACKEND-02 | Phase 7 | Complete |
| BACKEND-03 | Phase 7 | Complete |
| BACKEND-04 | Phase 7 | Complete |
| BACKEND-05 | Phase 7 | Complete |
| BACKEND-06 | Phase 7 | Complete |
| BACKEND-07 | Phase 7 | Complete |
| REASON-06 | Phase 7 | Complete |
| RENAME-01 | Phase 8 | Pending |
| RENAME-02 | Phase 8 | Pending |
| RENAME-03 | Phase 8 | Pending |
| RENAME-04 | Phase 8 | Pending |
| RENAME-05 | Phase 8 | Pending |
| RENAME-06 | Phase 8 | Pending |
| RENAME-07 | Phase 8 | Pending |
| RENAME-08 | Phase 8 | Pending |
| RENAME-09 | Phase 8 | Pending |
| RENAME-10 | Phase 8 | Pending |
| RENAME-11 | Phase 8 | Pending |
| REG-01 | Phase 9 | Pending |
| REG-02 | Phase 9 | Pending |
| REG-03 | Phase 9 | Pending |
| REG-04 | Phase 9 | Pending |
| REG-05 | Phase 9 | Pending |
| REG-06 | Phase 9 | Pending |
| REG-07 | Phase 9 | Pending |
| BIND-01 | Phase 9 | Pending |
| BIND-02 | Phase 9 | Pending |
| BIND-03 | Phase 9 | Pending |
| BIND-04 | Phase 9 | Pending |
| BIND-05 | Phase 9 | Pending |
| BIND-06 | Phase 9 | Pending |
| BIND-07 | Phase 9 | Pending |
| BIND-08 | Phase 9 | Pending |
| BACKEND-08 | Phase 9 | Pending |
| REASON-01 | Phase 10 | Pending |
| REASON-02 | Phase 10 | Pending |
| REASON-03 | Phase 10 | Pending |
| REASON-04 | Phase 10 | Pending |
| REASON-05 | Phase 10 | Pending |
| REASON-07 | Phase 10 | Pending |
| BACKEND-09 | Phase 10 | Pending |
| ADAPT-01 | Phase 10 | Pending |
| ADAPT-07 | Phase 10 | Pending |
| ROUTE-01 | Phase 11 | Pending |
| ROUTE-02 | Phase 11 | Pending |
| ROUTE-03 | Phase 11 | Pending |
| ROUTE-04 | Phase 11 | Pending |
| ROUTE-05 | Phase 11 | Pending |
| ROUTE-06 | Phase 11 | Pending |
| ROUTE-07 | Phase 11 | Pending |
| ROUTE-08 | Phase 11 | Pending |
| QUAL-01 | Phase 12 | Pending |
| ADAPT-02 | Phase 12 | Pending |
| ADAPT-03 | Phase 12 | Pending |
| ADAPT-04 | Phase 12 | Pending |
| ADAPT-05 | Phase 12 | Pending |
| ADAPT-06 | Phase 12 | Pending |
| ADAPT-08 | Phase 12 | Pending |
| QUAL-02 | Phase 13 | Pending |
| QUAL-03 | Phase 13 | Pending |
| QUAL-04 | Phase 13 | Pending |
| QUAL-05 | Phase 13 | Pending |
| QUAL-06 | Phase 13 | Pending |
| QUAL-07 | Phase 13 | Pending |
| QUAL-08 | Phase 13 | Pending |
| QUAL-09 | Phase 13 | Pending |
| GATE-01 | Phase 14 | Pending |
| GATE-02 | Phase 14 | Pending |
| GATE-03 | Phase 14 | Pending |
| GATE-04 | Phase 14 | Pending |
| GATE-05 | Phase 14 | Pending |
| GATE-06 | Phase 14 | Pending |
| GATE-07 | Phase 14 | Pending |
| GATE-08 | Phase 14 | Pending |

**Coverage:**
- v1 requirements: 75 total
- Mapped to phases: 75
- Unmapped: 0 ✓

---
*Requirements defined: 2026-12-11*
*Last updated: 2026-12-11 after v0.2.0 roadmap creation*
