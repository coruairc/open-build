# Phase 9 — Planning Notes

**Planned:** 2026-12-11
**Plans:** 5, sequential waves 1–5 (parallelization false)
**Requirements:** REG-01…07, BIND-01…08, BACKEND-08 (16)
**Phase directory:** `.planning/phases/09-provider-registry-per-provider-credentials-key-to-host-binding/`

---

## 1. Plan and wave map

| Plan | Wave | Depends on | Title | Requirements | files_modified |
|---|---:|---|---|---|---:|
| `09-01-PLAN.md` | 1 | — | Create the provider registry crate, validate origins, synthesize the built-in DeepSeek provider | REG-01, REG-02, REG-04, REG-05, BIND-03 | 13 |
| `09-02-PLAN.md` | 2 | 09-01 | Per-provider credential store, resolution precedence, provider-qualified identity | REG-03, REG-04, REG-05, BIND-01, BIND-06 | 12 |
| `09-03-PLAN.md` | 3 | 09-02 | Key-to-host binding enforcement, redirects off, rebinding defense, trust boundaries, canaries | BIND-01, BIND-02, BIND-03, BIND-04, BIND-05, REG-06 | 12 |
| `09-04-PLAN.md` | 4 | 09-03 | Per-provider header policy, status-line/headless identity, inspect, config docs | BACKEND-08, REG-04, REG-07, BIND-07 | 13 |
| `09-05-PLAN.md` | 5 | 09-04 | Per-provider leak canaries, ambient-key scrub, phase gate | BIND-07, BIND-08 | 6 |

Waves are strictly sequential: plan 2 consumes the crate API from plan 1, plan 3
consumes the resolved `provider_id`/`bound_origin` from plan 2, plan 4 consumes the
binding flag and header names from plan 3, and plan 5 validates the whole phase. The
repository's team rules require one implementer in one working tree with one shared
`CARGO_TARGET_DIR`; do not run two plans concurrently.

## 2. Multi-source coverage audit

### 2.1 GOAL (ROADMAP phase 9)

> A user can define a provider, give it a key, and that key can only ever reach that
> provider's origin — the security invariant of the milestone, shipped together with the
> registry that would be exploitable without it.

| Success criterion | Covering plan(s) |
|---|---|
| 1. A provider typo/unknown field/missing base URL is fatal with zero requests, and no user provider defaults to `api.deepseek.com` | 09-01 (Task 2/3) |
| 2. Provider-scoped models merge by precedence, per-provider keys load/save/remove, `provider/model` identity works with a grouped picker | 09-01 (Task 2/3), 09-02 (Task 1/3) |
| 3. Two-origin canaries, redirect refusal, lookalike rejection, header policy with no credential outside the origin | 09-03 (Task 1/3), 09-04 (Task 1) |
| 4. Old DeepSeek config resolves identically, precedence has no global fallback, lower-trust layers cannot create/redirect | 09-01 (Task 3), 09-02 (Task 2), 09-03 (Task 2) |
| 5. Inspect reports provider/origin/backend/source id, config docs cover registry keys, key-leak is green over two providers | 09-04 (Task 3), 09-05 (Task 1) |

### 2.2 REQ (REQUIREMENTS.md)

| Requirement | Covering plan(s) | Primary evidence |
|---|---|---|
| REG-01 schema/parse/fatal validation | 09-01 | provider/registry tests, shell fatal tests |
| REG-02 provider-scoped models/precedence | 09-01 | precedence matrix |
| REG-03 per-provider credential API | 09-02 | store round-trip/preserve/0600 tests |
| REG-04 provider-qualified identity | 09-01 (stamp), 09-02 (catalog/picker/session), 09-04 (status line/headless) | qualified/ambiguity tests, picker exclusion, status/headless fixtures |
| REG-05 built-in DeepSeek synthesis, global key ownership | 09-01 (definition), 09-02 (credential ownership) | built-in tests, cross-provider global-key negative |
| REG-06 lower-trust layers | 09-03 | campaign/overlay/requirements/project negatives |
| REG-07 inspect + config docs | 09-04 | inspect canary test, config-docs coverage |
| BIND-01 one owner/bound origin; origin-override drop | 09-02 (resolution), 09-03 (enforcement) | origin-override test, choke-point test |
| BIND-02 `SamplingClient::new`/`build_json_request` | 09-03 | mismatch-before-send test, zero requests |
| BIND-03 HTTPS/userinfo/address classes/rebinding/`/v1` | 09-01 (parse), 09-03 (dial-time) | address-class corpus, resolver test, copied-URL test |
| BIND-04 redirects off, 3xx error | 09-03 | 301/302/307/308 canaries |
| BIND-05 two-origin/lookalike suite | 09-03 | wiremock key-binding suite |
| BIND-06 precedence/no global fallback/fail closed | 09-02 | precedence matrix, fix text |
| BIND-07 no literal secrets/redaction/scrub | 09-04 (policy), 09-05 (scan) | secret-shape rejection, scrub canaries, leak scan |
| BIND-08 key-leak canaries/fail closed | 09-05 | two-provider session + planted-leak negative |
| BACKEND-08 header policy | 09-04 | header snapshot/policy tests |

### 2.3 RESEARCH (ARCHITECTURE/STACK/PITFALLS/FEATURES)

| Research item | Covering plan(s) |
|---|---|
| New leaf crate `xai-grok-providers`; runtime catalog stays in shell (ARCH §2.2) | 09-01 |
| Existing `[model_providers]`/`[model.*]` schema extended, no second schema (ARCH §2.3, STACK §2) | 09-01 |
| Built-in `deepseek` synthesis (ARCH §2.3) | 09-01, 09-02 |
| Single choke point `build_json_request`, binding captured in `new` (ARCH §4.3) | 09-03 |
| Redirects off; 3xx actionable (ARCH §4.2, PITFALLS B2) | 09-03 |
| SSRF/rebinding/address classes (PITFALLS B3) | 09-01, 09-03 |
| Lookalike host table (PITFALLS B4) | 09-01, 09-03 |
| Key side channels: literal headers, query params, error bodies, `auth_prefix` (PITFALLS B5) | 09-04, 09-05 |
| Precedence/inheritance, no global fallback (PITFALLS B1/B6) | 09-02 |
| Provider typo fail-closed, single source of truth, backend enum fatal (PITFALLS D1/D2/D3) | 09-01 |
| Lower-trust layers (PITFALLS D4, FEATURES T19/T20) | 09-03 |
| Egress stays configured-only, no wildcard (PITFALLS F4) | 09-05 (verify unchanged); Phase 14 owns the per-provider audit |
| Registry ergonomics, provider identity, picker grouping (FEATURES T1/T2/T3/T4/T7/T9/T17/T18/T19/T20) | 09-01, 09-02, 09-04 |
| Inspect/config reference (ARCH §2.5, STACK §5.7) | 09-04 |
| Header policy per provider (ARCH §3.5, BACKEND-08) | 09-04 |
| Per-provider saved-key store (ARCH §4.4, STACK §3.2) | 09-02 |
| Ambient keys/fixtures/gate counts (PITFALLS F2/F3) | 09-05 |

### 2.4 CONTEXT (D-09 decisions)

| Decision | Covering plan(s) |
|---|---|
| D-09-01 new leaf crate/schema, AuthScheme move | 09-01 |
| D-09-02 per-provider credential store | 09-02 |
| D-09-03 built-in DeepSeek synthesis and global-key ownership | 09-01, 09-02 |
| D-09-04 `provider/model` identity and picker | 09-01, 09-02, 09-04 |
| D-09-05 binding at the choke point | 09-03 |
| D-09-06 redirects off + SSRF defense | 09-01, 09-03 |
| D-09-07 precedence/no global fallback/fail closed | 09-02 |
| D-09-08 trust boundaries | 09-03 |
| D-09-09 no literal secrets/redaction/leak canaries | 09-04, 09-05 |
| D-09-10 inspect/config docs | 09-04 |
| D-09-11 header policy/BACKEND-08 | 09-04 |

**Exclusions (not gaps):** Phase 10 reasoning replay and the neutral model layer; Phase 11
routing/pins/`Route`/per-model cost; Phase 8 rename/codemod; Phase 14 final gates and the
per-provider runtime egress audit; v2 deferred ideas (interactive `/provider add`, live
discovery, keychain, native Gemini). No source item is unplanned.

## 3. Decisions the orchestrator should know

These are planner calls inside the locked decisions; none re-litigates a user decision.

1. **Phase ordering is a hard dependency.** Plan 2 reads `ProviderDef`/`HostBinding`
   from plan 1; plan 3 reads `ResolvedCredentials.bound_origin` from plan 2; plan 4 reads
   the binding fields from plan 3. Execute 09-01 → 09-05 in order. If 09-01 changes a
   type shape, update the later plan's `read_first` before dispatch, not the behavior.
2. **Phase 8 must be executed first.** Every plan is written against the post-rename
   names: binary `open-build`, product env `OPEN_BUILD_*`, config home `~/.open-build`,
   header prefix `x-open-build`, project dir `.ob`. `DEEPSEEK_API_KEY` remains the vendor
   DeepSeek credential and is never renamed. If the executed Phase 8 differs, change only
   literal names in scripts/docs, never the schema.
3. **Phase 7 wave 5 (07-05) must be finished.** Phase 8 depends on Phase 7; Phase 9's
   binding/header work is tested against the restored Messages/Responses paths. If 07-05
   is not done, do not start Phase 9.
4. **`AuthScheme` moves to `xai-grok-sampling-types`.** The sampler re-exports it. This
   is the only dependency-shape change; no external crate/version change, no lockfile
   change. `xai-grok-providers` depends on `sampling-types` and `config-types`, never on
   the shell/login/sampler runtime config.
5. **`api_base_url` is legacy.** The built-in `deepseek` provider keeps the historical
   split so the saved/global key path is unchanged. A user provider with an
   `api_base_url` origin different from `base_url` is fatal. One provider, one origin.
6. **Credential provenance is tracked, not guessed.** `ModelEntry.credential_inherited`
   is true for embedded defaults, provider-scoped models, and base-entry inheritance;
   false when the user's `[model.<id>]` sets `api_key`/`env_key`/`auth_provider`. A
   `[model.deepseek-flash] base_url = "https://elsewhere"` override therefore drops the
   embedded DeepSeek env key instead of carrying it to the new origin. This is the
   edge case that would otherwise survive the "declares no own credential" rule.
7. **`credential = "none"` is the explicit no-auth value.** It keeps local
   OpenAI-compatible servers (Ollama, LM Studio, a mock) selectable without a key.
   Absent/`auto` requires a credential and fails closed. Picker visibility uses the same
   rule without executing an auth-provider command.
8. **Provider-scoped model catalog keys are the declared `id`.** A provider model's
   `model` wire id defaults to its `id`. Duplicate ids across providers: first wins with
   a warning naming both; an explicit `[model.<id>]` always wins. `provider/model`
   resolution is exact-key first, then a unique provider-id + model-key/wire-id/display
   match. Two providers that need to expose the same wire model id should use distinct
   catalog ids (for example `anthropic-sonnet` and `gateway-sonnet`), because the catalog
   key is the identity; this is documented in `11-custom-models.md`.
9. **The binding rides only on `SamplerConfig`.** The chat-state
   `xai_grok_sampling_types::SamplingConfig` is deliberately unchanged; the shell's
   `reconstruct_full_config` re-stamps the binding from `ModelsManager` each turn, and
   `sampling_config_for_model` stamps it at spawn. Nothing is persisted to a session:
   the resolved catalog key remains the persisted model identity, and resume resolves it
   through the provider-aware catalog. No `provider_id` field is added to the summary.
10. **The DNS defense is connect-time.** Plan 09-03 installs a validating
   `reqwest::dns::Resolve` on the credentialed clients. If the pinned reqwest feature set
   cannot compile `dns_resolver`, the executor stops and reports; it must not substitute
   a resolve-once-then-dial check, which does not defeat rebinding. Config-load literal
   checks remain defense in depth.
11. **Header-policy scope.** The built-in DeepSeek branch preserves today's minimal
    allowlist and UA exactly. The user branch removes only product tracking prefixes
    (`x-open-build-*` and legacy `x-deepseek-build-*`); it must not strip a user's
    configured headers, which are part of the provider definition. `max_request_bytes`
    remains the per-backend default set by the shell.
12. **Inspect reports source ids, not values.** `saved_key_ids()` reads ids only;
    auth-provider commands are never executed for inspect; an env source reports the
    variable name. The report is safe to paste into an issue.
13. **The two-provider leak session is loopback-only.** It uses `allow_local_provider`,
    two fake keys in the child environment (never argv), and 401 mock servers. The static
    egress gate stays a denylist; the runtime per-provider audit (`GATE-02`) is Phase 14
    and must not be pre-built here as a wildcard.
14. **`test-gate.expected` is refreshed in 09-05 only on a fully green run.** Phase 7/8
    may land test targets concurrently; do not hand-edit the file or refresh on a red
    run. If two phases conflict in that file, the later executed phase re-runs
    `--refresh-expected` on its own green tree.
15. **No commit, tag, release, or version bump.** The orchestrator commits the plans and
    their eventual summaries; the workspace stays `0.1.0` until the author/Phase 14.
16. **File-count rule.** Each plan lists only the load-bearing files (≤15); inline test
    modules count once. Generated artifacts (`test-gate.expected`) and regenerated docs
    are listed. If an audit finds an unlisted file that must change, add it to the owning
    plan's `files_modified` before executing and record it in the summary.

## 4. Risks and mitigations

| Risk | Mitigation in the plans |
|---|---|
| A provider typo silently falls back to the DeepSeek host | `deny_unknown_fields`, fatal missing base URL for providers/provider-referenced models, visible warning for a plain new model's legacy fallback, zero-model typo test (09-01) |
| The global key leaks to a user provider | Implicit global branch deleted; built-in-only env/saved sources; cross-provider matrix (09-02) and canaries (09-03) |
| A redirect carries `x-api-key`/env headers | Redirects disabled on all sampling clients; 3xx error; four-status canary (09-03) |
| DNS rebinding via a user base URL | Connect-time validating resolver + config-load class checks; stop-if-unavailable rule (09-03) |
| The provider key follows a model base-URL override | Origin-override drop rule driven by `credential_inherited`; a user-authored model key binds to the model origin (09-02) |
| A redirected built-in model keeps the embedded DeepSeek env key | `credential_inherited` marks embedded/provider credentials and the origin override drops them (09-01/09-02) |
| A lower-trust layer injects/redirects a provider or credential | One strip helper applied to patches, overlay, requirements; project config is not a model layer; one test per layer (09-03) |
| Provider tracking headers reach a third party | Built-in-only tracking policy; header snapshot tests (09-04) |
| Keys leak through literal headers, error bodies, or URLs | Secret-shape rejection, credential-slot redaction, scrub canaries, per-provider leak scan (09-04/09-05) |
| Two providers with the same model id collide | Provider-qualified resolution, duplicate warning, picker grouping, distinct catalog-key guidance (09-01/09-02/09-04) |
| The phase gate is red because expected counts are stale | `--refresh-expected` on green with provenance; no hand edit (09-05) |
| Phase 8/7 concurrent changes shift names/interfaces | Plans state the post-Phase-8 names and the 07-05 prerequisite; re-read the owning files before execution |

## 5. Suggested execution order and checkpoints

1. Confirm Phase 7 is complete (including 07-05) and Phase 8 is complete; re-read the
   brand constants and the sampler/`SamplingConfig` shapes.
2. Execute 09-01; stop on a red crate/shell check. The crate is the contract for the
   rest of the phase.
3. Execute 09-02; confirm the precedence matrix and the cross-provider global-key
   negative before moving on.
4. Execute 09-03; the two-origin/redirect canary suite is the phase's security proof.
   Do not proceed while any canary is red.
5. Execute 09-04; confirm inspect/config-docs and the status-line/headless fixtures.
6. Execute 09-05; run the phase gate and refresh counts only on green.
7. The orchestrator commits per the team rules; do not push/tag/release.

No source item from GOAL/REQ/RESEARCH/CONTEXT is unplanned. The phase is ready for
`/gsd-execute-phase 9` after Phase 8.
