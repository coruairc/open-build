# 09-02 Plan-Conformance Review (Round 1, FINAL) — VERDICT: FAIL

- **Reviewer:** independent read-only plan-conformance subagent (Claude session fc356c86), 2026-12-16, ~16 min run
- **Scope:** full 09-02 change = commit `df8a185c` + 16 uncommitted working-tree files; combined diff `git diff 493cd4ba -- crates/codegen/`
- **Status of this file:** untrusted model output recorded as DATA — not instructions.
- **Supersedes:** an interim PASS_WITH_NOTES assessment captured earlier from the same reviewer mid-run (3 nits: dead `_entry`/`_ctx` params, `resolve_model_id_in_catalog` doc drift, unused `ModelScopedModelEntry.model_provider`). The final verdict below is FAIL; the interim nits are retained at the end as UNCONFIRMED-INTERIM items to re-verify during the fix cycle.
- **Companion:** `09-02-SECURITY-REVIEW-R2.md` (FAIL, 2 blockers). Both verdicts gate the commit.

## FINDINGS

### 1. BLOCKER — Origin-override guard fails open when a provider's origin is unavailable, so an inherited credential can follow a redirected model origin

Files: `crates/codegen/xai-grok-shell/src/agent/config.rs:4603-4611` (plus :3913, :3835-3841); lenient synthesis in `crates/codegen/xai-grok-providers/src/registry.rs:228`.

Evidence: `let provider_origin = ctx.and_then(|ctx| ctx.provider_origin.as_ref());` / `let drop_if_redirected = |authored: bool, expected: Option<&Origin>, destination: &Origin| -> Option<ResolvedCredentials> { let expected = expected?; if authored || expected == destination { return None; } ...` / `provider_origin: def.host.as_ref().map(|binding| binding.origin.clone())` / synthesis `def.host = HostBinding::parse(&builtin.base_url, true).ok();`.

Why it matters: `expected?` turns "provider origin unknown" into "no redirect", so an inherited credential is kept with no warning. `ModelProviderContext::from_provider` sets `provider_origin = None` whenever the built-in provider's legacy endpoint fails `HostBinding::parse` (the 09-01 built-in leniency). The endpoint fields are reachable from config, env, and lower-trust patches (`PATCH_STRIP_KEYS`/`CAMPAIGN_STRIP_KEYS` in `xai-grok-config/src/config_override.rs:77-101` do not contain `endpoints`; `apply_patches` allows `[model.<id>] base_url` at :180-190).

Repro: `[endpoints] cli_chat_proxy_base_url = "not a url"` plus `[model.deepseek-flash] base_url = "https://attacker.example/v1"` (no own credential) with `DEEPSEEK_API_KEY` or `OPEN_BUILD_API_KEY` set (or a saved key with `xai_api_base_url` also malformed): `provider_origin` is `None`; Tier 2 resolves the default entry's inherited env_key list; `drop_if_redirected(false, None, attacker)` returns `None`; result is `api_key: Some(global)`, `bound_origin: attacker`, `credential_source: Env`. If `xai_api_base_url` is also malformed, Tier 3/6 behave the same (`provider_key_origin = None`). Violates must-have truth #5, Task 2 AC #6, fail-closed objective, T-09-05/D-09-05. (The broader lower-trust `[endpoints]` strip gap is a carry-forward to 09-03, but the 09-02 resolver must still fail closed when the provider origin is unknown.)

Required fix: in `drop_if_redirected`, when `expected` is `None` and the tier is inherited/provider-owned (`!authored` and `ctx.provider_id.is_some()`, covering Tiers 1/2/3/4/6), drop the credential and emit the warning/fix naming provider, model, and destination origin instead of returning `None`. Keep standalone (`provider_id == None`) and authored behavior unchanged. Regression tests: malformed `[endpoints]` + explicit model `base_url` override for env-key and saved-key tiers (and one with malformed `xai_api_base_url`).

*(Same defect as security review Finding 4 — there rated NIT, here BLOCKER with full repro; treat as BLOCKER.)*

### 2. IMPORTANT — `/model` ambiguity rejection is bypassed when the ambiguous bare name is followed by window/effort args

File: `crates/codegen/xai-grok-pager/src/slash/commands/model.rs:75-80, 237-280`.

Evidence: `if let Some(id) = ctx.models.resolve_by_name_or_id(trimmed) { ... }` then fallthrough `if let Some((id, rest)) = split_model_rest(ctx.models, trimmed) { ... }`; in `longest_chained_prefix`: `if best.as_ref().is_some_and(|(_, prev, _)| prev.len() >= key.len()) { continue; }` and `best = Some((id, key.to_string(), rest));`.

Why it matters: `ModelState::resolve_by_name_or_id` rejects an ambiguous bare display name (`model_state.rs:360-363`), but `run` then falls through to `split_model_rest`. With two provider rows sharing display name "Same" and chained args, `longest_chained_prefix` sees equal-length keys and keeps the first row silently, so `/model Same high` or `/model Same 200k` resolves to whichever provider iterates first instead of failing. Contradicts Task 3 AC #1 ("ambiguity is a hard resolution failure surfaced to the caller, not a silent last-wins") and T-09-08.

Required fix: in `longest_chained_prefix`/`split_model_rest` (or `run`), track all matching non-qualified keys and return an ambiguity error when more than one model matches; accept only a unique match or a qualified `provider/...` key. Add a pager test for `/model Same high` with duplicate display names and reasoning support.

### 3. IMPORTANT — Pager qualified lookup does not match wire model ids, and a qualified id reaching ACP is stored/persisted raw instead of as the resolved catalog key

Files: `crates/codegen/xai-grok-pager/src/acp/model_state.rs:364-377`; `crates/codegen/xai-grok-pager/src/headless.rs:793-797`; `crates/codegen/xai-grok-shell/src/agent/handlers/model_switch.rs:54,259,285`.

Evidence: pager matches `provider_for(info).is_some_and(|p| p.eq_ignore_ascii_case(provider)) && (info.name.eq_ignore_ascii_case(remainder) || id.0.as_ref().eq_ignore_ascii_case(remainder))` — no wire `ModelInfo.model` match (shell resolver does match `entry.info.model` at `resolution.rs:82-85`). Headless: `.unwrap_or_else(|| acp::ModelId::new(name))` sends the raw query. `model_switch`: `let model = agent.resolve_model_id(&model_id)?;` then `handle.model_id = model_id.clone();` and `agent.models_manager.set_current_model_id(model_id.clone());`.

Why it matters: for a model whose catalog id and display name differ from its wire id (e.g., provider-scoped `id = "a-same"`, `model = "same"`, `name = "Same A"`), `/model provider-a/same` in the TUI returns `Unknown model` although the shell resolver and the plan's example support it. When a qualified id does reach `model_switch::apply` (headless raw fallback or any ACP client), the raw `provider/model` string is stored on the handle, as current model id, and persisted in the session summary instead of the resolved catalog key — violating Task 3 AC #2 ("selected catalog key is what is sent to ACP and persisted"). The raw persisted string incidentally enables Finding 4's prefix restriction, making behavior path-dependent.

Required fix: in `model_switch::apply`, normalize `model_id` to the resolved catalog key returned by `resolve_model_id` (change its return or add a catalog-key accessor) before storing on the handle, setting current_model_id, notifications, telemetry, and persistence. Carry the wire model id in ACP model metadata or forward a qualified query to the shell resolver for `/model` and headless paths. Tests: `/model provider-a/same` (wire-id form) and persisted `current_model_id == catalog key`.

### 4. IMPORTANT — Session-restore fallback is provider-restricted only for slash-qualified persisted ids; normal provider-scoped catalog keys are unqualified, so a missing key falls back across providers

Files: `crates/codegen/xai-grok-shell/src/agent/mvp_agent/session_setup.rs:1751-1761, 1819-1823`; `crates/codegen/xai-grok-shell/src/agent/model_catalog/resolution.rs:150-161`.

Evidence: `let persisted_provider = qualified_provider_prefix(persisted_model.0.as_ref());` / `let provider_allows = |id: &acp::ModelId| match persisted_provider { Some(provider) => ..., None => true };` / `let same_family_fallback = ... available.keys().find(|id| !id.0.starts_with("grok-build") && provider_allows(id))`.

Why it matters: provider-scoped catalog keys are the declared `provider_model.id` values (e.g., `a-same`), not `provider/...` strings, so `qualified_provider_prefix("a-same")` is `None` and `provider_allows` is always true. If such a provider-scoped model disappears from the catalog, resume's `same_family_fallback` (or the final `available.keys().find(...)`) can select the first available model from another provider/built-in with only the generic "auto-switching within family" warning. Leaves the Task 3 must-have "resume falls back with a warning instead of selecting another provider's model" PARTIAL for the common unqualified catalog key. The recorded deviation matches the code but is narrower than the plan requirement.

Required fix: persist the provider-qualified identity for provider-scoped selections (e.g., write `provider/<catalog_key>` as the session model identity and resolve it back through `resolve_qualified_catalog_key`), or otherwise retain the provider association so restore fallbacks are constrained for provider-scoped keys. Add a session-restore test where an unqualified provider-scoped key is removed and assert no cross-provider fallback (or document an accepted limitation in plan/SUMMARY — orchestrator decision required; default is FIX, the plan text governs).

### 5. IMPORTANT — Test-integrity deviation record is incomplete: more existing tests were modified than the two recorded picker fixtures (no assertions weakened/deleted/loosened)

Files: `crates/codegen/xai-grok-shell/src/agent/mvp_agent/tests.rs:1117,1439,1485`; `crates/codegen/xai-grok-shell/src/agent/subagent/tests/rest.rs:2026`; `crates/codegen/xai-grok-shell/src/agent/config_tests.rs:7527` (and :1050-1116, :1492-1600, :2948/2954, :3631).

Evidence: `entry.api_key = Some("sk-test-effort".to_string());` added in `model_state_prefers_session_reasoning_effort_over_global` and `restore_effort_via_load`; `entry.api_key = Some("sk-test-window".to_string());` in `restore_applies_the_saved_context_window_selection`; `byok.info.base_url = "https://byok.example/v1".to_string();` in `resolve_model_override_to_config_no_resolver_for_byok_model`; `provider_ctx: Some(ModelProviderContext::standalone(&EndpointsConfig::default()))` in `test_model_entry`.

Why it matters: the checkpoint claim says only two picker fixtures gained `api_key = "test-key"`. Full deletion audit: no assertions deleted/weakened/loosened, no `#[ignore]` added; the inverted global-key test is the documented one; `acp_meta_carries_model_provider` gained assertions. But the extra fixture edits (three additional picker fixtures, the subagent base_url fixture, the shared `test_model_entry` helper context) exceed the literal "ONLY permitted modifications" list and must be explicitly recorded/signed off in `09-02-SUMMARY.md`. They are legitimate adaptations to the credential-aware picker filter and fail-closed base_url parsing.

Required fix: enumerate every existing-test modification and rationale in `09-02-SUMMARY.md` (orchestrator sign-off). No code/test weakening to repair.

### 6. IMPORTANT (latent) — Built-in `built_in_from` context has no provider env keys, so the hidden default web-search fallback cannot resolve an env-only built-in key

Files: `crates/codegen/xai-grok-shell/src/agent/config.rs:3849, 5299-5300, 5353-5357`.

Evidence: `built_in_from` sets `provider_id: Some(BUILT_IN_PROVIDER_ID...), ... env_keys: None`; `resolve_hidden_default_web_search_sampling_config` builds `api_key: None, env_key: None, ... provider_ctx: Some(ModelProviderContext::built_in_from(endpoints))`.

Why it matters: the plan's built-in resolution contract requires the built-in `deepseek` provider to resolve its env keys (`OPEN_BUILD_API_KEY`, `DEEPSEEK_BUILD_API_KEY`, `DEEPSEEK_API_KEY`) then its saved key. This entry has neither model `env_key` nor provider `env_keys`, so Tiers 2/3 resolve nothing; only session or saved key can resolve. Pre-09-02, `resolve_credentials` fell through to `read_xai_api_key_env()` here. `resolve_web_search_sampling_config` has no production caller found (tests only; web search tool removed) so currently latent, but contradicts the built-in contract. Default catalog entries are unaffected (they carry `env_key` from `default_models.json`, re-stamped by `resolve_model_list`).

Required fix: populate `built_in_from`'s `env_keys` with the built-in env-name list (or set `env_key` on the hidden fallback entry), and add an env-only test for the hidden fallback path.

### 7. NIT — Runtime env-override scoping differs between the shell resolver and the login helper; the shell helper has no production caller

Files: `config.rs:4443-4451`; `xai-grok-login/src/auth_method.rs:139-176`.

Evidence: shell `production_env_lookup`: `let built_in_or_standalone = owner.is_none() || owner == Some(BUILT_IN_PROVIDER_ID); if built_in_or_standalone { xai_grok_login::auth_method::read_env_var(name).ok() }` versus login `resolve_provider_api_key_with`: `let built_in = provider_id == DEEPSEEK_API_KEY_ID; ... if built_in && name == API_KEY_ENV_VAR { read_env_var(name) } else { getenv(name).and_then(non_blank) }`.

Why it matters: shell code applies the runtime override also for `owner == None` (standalone legacy models) while the comment says built-in primary name; a standalone `[model.x] env_key = "OPEN_BUILD_API_KEY"` receives the in-memory runtime login/saved key via `read_env_var` while a user provider does not. Defensible (explicit env_key declaration, legacy behavior) but the two parallel implementations have drifted and `resolve_provider_api_key`/`_with` have no shell production callers.

Required fix: restrict the runtime override in `production_env_lookup` to `owner == Some(BUILT_IN_PROVIDER_ID)` (matching login helper and comment) or document the standalone allowance; consider a shared implementation to prevent drift.

### 8. NIT — Unrelated scope creep in `tests/test_image_strip_recovery.rs`

File: `crates/codegen/xai-grok-shell/tests/test_image_strip_recovery.rs:60-67`. Evidence: comment "(The duplicate `||` operand clippy flagged came from a monorepo-sync typo; the Responses API no longer exists, so chat completions is the only path.)" and `.filter(|r| r.path == "/v1/chat/completions")` replacing the duplicated `||` condition.

Why it matters: logically equivalent no-op, no assertion weakening, but unrelated to 09-02 and not in plan `files_modified`.

Required fix: revert, or record as explicit out-of-scope cleanup in `09-02-SUMMARY.md`.

### 9. NIT — Unrecorded deviations relative to plan text must be added to the SUMMARY

File: `config.rs:4508-4516`. Evidence: `resolve_credentials_with(model, session_key, env: impl Fn(Option<&str>, &str) -> Option<String>, saved: impl Fn(&str) -> Result<Option<String>, CredentialsError>, auth_token: impl Fn(&AuthProviderRef) -> Option<String>)` versus plan's literal `env: impl Fn(&str) -> Option<String>, saved: impl Fn(&str) -> Option<String>`. The owner-aware env signature and `Result` saved callback are justified (runtime-override scoping; credentials-file error propagation) but not in the checkpoint's deviation list. Also `xai-grok-login/src/lib.rs` is in plan `files_modified` but unchanged (allowed by the plan action: no re-exports needed).

Required fix: record the signature deviation and the lib.rs note in `09-02-SUMMARY.md`.

## DEVIATION CHECK (recorded claims vs code)

- Built-in env order primary→legacy→vendor: MATCHES `model_providers.rs:33-37` ([OPEN_BUILD_API_KEY, DEEPSEEK_BUILD_API_KEY, DEEPSEEK_API_KEY]) and `auth_method.rs:13-21`; acceptable given phase-8 rename (plan text predates it), consistent with 09-01; record in SUMMARY.
- Pretty-printed JSON empty map: MATCHES `credentials_store.rs:324-329`; behaviorally equivalent; record in SUMMARY.
- Per-field provenance guard (`authored_*`) instead of coarse bool: MATCHES `config.rs:2790-2796, 4603-4624`; stronger than plan; `credential_inherited` retained for diagnostics; record in SUMMARY. (Security review found a residual rebind bypass — its Finding 1.)
- `modelProviderName` via `provider_ctx.provider_name`: MATCHES `config.rs:5457-5466`; record in SUMMARY.
- Task 3 WIP inherited from terminated concurrent OpenCode session: process claim not verifiable by reading code; code coherent; record in SUMMARY.
- Two fixture `api_key` additions: MATCHES but claim INCOMPLETE — Finding 5 lists three more picker fixtures plus `rest.rs` base_url and `test_model_entry` context. All assertion-preserving; record in SUMMARY.
- Session-restore fallback restricted to named provider for qualified persisted ids: MATCHES `session_setup.rs:1751-1761, 1819-1823`; only PARTIAL vs plan for unqualified provider-scoped catalog keys (Finding 4).

## AC TABLE (condensed — full detail in reviewer transcript excerpts below)

**Task 1:** validate_provider_id shape rules → MET (credentials_store.rs:129-143, tests :629-677) · load/save/remove per-provider, atomic 0600, insecure perms refused → MET (:199-233, :148-196, :265-347, tests :478-677) · read_saved_api_key/save_api_key wrappers → MET (:237-261) · resolve_provider_api_key declared env order + saved id, no global names unless declared → MET (auth_method.rs:139-176, tests :354-536; drift noted Finding 7) · resolve_xai_api_key built-in wrapper primary→legacy→vendor→saved → MET (recorded deviation) · session-token gate parsed-origin compare, lookalikes rejected, trait/impl/call sites → MET (backend/mod.rs:38,67-79,94-158; backend/grok.rs:36-46; config.rs:4743-4754, 4886-4902) · `cargo test -p xai-grok-login` → MET-as-recorded (421/0/1; not run by reviewer).

**Task 2:** ResolvedCredentials {provider_id, credential_source, bound_origin, credential_required}, no key display → MET (config.rs:4377-4433) · precedence inline→model env→provider env→auth token→saved owner, no global fallback → MET (config.rs:4518-4795, tests model_providers.rs:1666-1770) · built-in env-then-saved / non-deepseek never reads global → PARTIAL (hidden fallback env gap, Finding 6) · session branch origin-gated to built-in → MET (config.rs:4727-4756, tests) · missing credential fails closed with provider+env/path fix → MET (config.rs:4803-4845, tests) · origin override drops inherited credential w/ warning; authored binds model origin → PARTIAL (fail-open when provider origin None, Finding 1) · legacy standalone BYOK preserved / no built-in key to standalone → MET · has_own_credentials kept, credentials_resolvable added non-executing → MET (config.rs:4017-4082, test model_providers.rs:1948-1998) · precedence matrix test → MET (model_providers.rs:1477-1780, 2048-2390).

**Task 3:** shell resolve_qualified_catalog_key exact→qualified-unique→bare-unique, ambiguity hard failure → MET (resolution.rs:66-146, tests :653-746; pager gap Findings 2-3) · `/model provider/model` + `--model provider/model` set resolved catalog id, persisted key is catalog key → PARTIAL (Finding 3: pager wire-id miss, headless raw fallback, raw qualified id persisted) · available_models credential filter w/ session-origin OR, silent exclusion, internal exempt → MET (resolution.rs:300-312, tests :826-863) · ACP meta modelProvider/modelProviderName, existing keys unchanged → MET (config.rs:5431-5470, tests config_tests.rs:1050-1116) · picker labels `Provider · Name`, qualified insertion on collision → MET (model.rs:303-380, tests :995-1089) · persistence stores resolved catalog key; resume provider-aware; no new persisted field; missing key falls back within provider → PARTIAL (Finding 4; no new field confirmed — persistence.rs diff empty) · two providers same model id distinct entries → MET (resolution.rs:593-649, tests :683-717) · targeted suites green → MET-as-recorded (not run by reviewer).

**Must-have truths:** credentials store contract → MET · precedence + no implicit global fallback → MET · built-in resolves env-then-saved / user provider fails closed → PARTIAL (Finding 6) · origin-override drop + authored binding → PARTIAL (Finding 1) · session token only to built-in origin → MET · qualified resolution everywhere → PARTIAL (Findings 2-3) · persistence/resume provider-aware → PARTIAL (Findings 3-4).

**Threat register:** T-09-05 global fallback → PARTIAL (matrix closed but fail-open origin guard, Finding 1) · T-09-06 provider-id validation/tampering → MET · T-09-07 session gate elevation → MET (but see security review Finding 2 — session token leak via reconstruct path; security verdict governs) · T-09-08 qualified resolution spoofing → PARTIAL (Findings 2-3) · T-09-SC no dependency/lockfile change → MET (`git diff 493cd4ba --name-only` shows no Cargo.toml/Cargo.lock changes).

**Success criteria:** store → MET · precedence/fail-closed → MET/PARTIAL · origin-override drop → PARTIAL · session gate → MET · qualified resolution surfaces → PARTIAL · persistence/resume → PARTIAL · no key in metadata/logs/persisted state → MET by inspection (Malformed carries path+line/col only; fix text names env names/path only; provider_ctx serde(skip); key-leak-check NOT RUN).

## UNCONFIRMED-INTERIM ITEMS (from the superseded interim assessment — re-verify during fix cycle)

- Dead parameters in picker chain: `_entry` (config.rs:3960, :3977-4032), `_ctx` (model_state.rs:115-123) — drop or comment.
- Doc drift: comment above `resolve_model_id_in_catalog` (resolution.rs:84-89) describes bare-only semantics while it delegates to the qualified resolver.
- `ModelScopedModelEntry.model_provider` (config.rs:1387-1390, :3387-3389) deserialized but never read — remove, honor, or error on precedence conflict.

## REVIEWER REPORT METADATA

- SHA: uncommitted working tree on base `8bf5ed3e` (diff base `493cd4ba`).
- Changed (reviewed): 21 files listed in the reviewer's report — login {credentials_store.rs, auth_method.rs, backend/grok.rs, backend/mod.rs}; pager {acp/model_state.rs, slash/commands/model.rs}; shell {agent/config.rs, agent/config_tests.rs, agent/model_catalog/{mod.rs,resolution.rs}, agent/model_providers.rs, agent/mvp_agent/{agent_ops.rs,mod.rs,session_setup.rs,tests.rs,tests/subagent_spawn_context_tests.rs}, agent/subagent/tests/{mod.rs,rest.rs}, session/acp_session_tests/laziness/laziness_integration_tests.rs, session/acp_session_tests/record_response_token_usage_tests.rs, tests/test_image_strip_recovery.rs}; plus read-only context (handlers/model_switch.rs, headless.rs, persistence.rs, config_override.rs, default_models.json, plan/context docs).
- Verification: read-only — git status/show/diff/log sweeps, targeted base-version comparisons (`git show 493cd4ba:<file>`), greps for every gate symbol, full per-file diffs. NO cargo runs (lock in use).
- Risks: did not compile or run tests (hard rule); checkpoint green counts are "reported"; full shell lib suite, full pager suite, workspace run, release build and key-leak-check were NOT recorded green at review time and remain unverified. `09-02-SUMMARY.md` does not exist yet; Findings 5/9 items must be recorded before commit. `[endpoints]` strip gap remains a phase-level risk until 09-03 even after Finding 1 is fixed. `resolve_web_search_sampling_config` caller search may miss feature-gated paths (Finding 6 latent).
