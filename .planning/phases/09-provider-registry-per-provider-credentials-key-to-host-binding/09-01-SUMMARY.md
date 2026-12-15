---
phase: 09-provider-registry-per-provider-credentials-key-to-host-binding
plan: 01
subsystem: provider-registry
tags: [providers, ssrf, origin-validation, config, fail-closed, authscheme]

requires: [08-05]
provides:
  - "Leaf crate xai-grok-providers: ProviderId, ProviderDef (deny_unknown_fields), CredentialSource, EnvKeyList, Origin/HostBinding with SSRF address-class policy, parse_registry with fail-closed ProviderError and RegistryWarning"
  - "Built-in deepseek provider synthesized from the legacy endpoint + default catalog + saved key id; user tables override field-wise; every default model entry carries provider_id"
  - "AuthScheme lives in xai-grok-sampling-types; both xai_grok_sampler::AuthScheme and xai_grok_sampling_types::AuthScheme resolve"
  - "Shell config: fatal provider errors naming provider+field, provider-scoped model precedence layer, ModelInfo.provider_id, ModelEntry.credential_inherited provenance flag, ACP modelProvider meta"
  - "Lower-trust patch layers cannot inject model_provider references (apply_patches strip)"
affects: [09-02, 09-03, 09-04, 10, 11]

key-files:
  created:
    - crates/codegen/xai-grok-providers/{Cargo.toml,src/lib.rs,src/provider.rs,src/host.rs,src/model.rs,src/registry.rs}
    - .planning/phases/09-provider-registry-per-provider-credentials-key-to-host-binding/09-01-SUMMARY.md
  modified:
    - Cargo.toml
    - Cargo.lock
    - crates/codegen/xai-grok-sampling-types/src/types.rs
    - crates/codegen/xai-grok-sampler/src/config.rs
    - crates/codegen/xai-grok-config/src/config_override.rs
    - crates/codegen/xai-grok-shell/Cargo.toml
    - crates/codegen/xai-grok-shell/src/agent/config.rs
    - crates/codegen/xai-grok-shell/src/agent/model_providers.rs
    - crates/codegen/xai-grok-shell/src/session/acp_session_impl/spawn.rs
    - crates/codegen/xai-grok-shell/src/session/acp_session_impl/context_snapshot.rs

key-decisions:
  - "M1 route: strip model_provider from [model.<id>] in apply_patches (the single seam both PATCH and CAMPAIGN flows share) rather than layer-attributed fatality — new_from_toml_cfg only sees the merged config and cannot attribute provenance."
  - "Credential-echo invariant: no OriginError Display may contain raw input, its path, or its scheme token; only field names, the url crate's static ParseError text, and normalized hosts render. Query and the four round-2 variants carry { field } only."
  - "Address-class policy is a strict superset of the plan: adds 0.0.0.0/8, ::, ULA fc00::/7, NAT64 well-known 64:ff9b::/96 and RFC 8215 64:ff9b:1::/48 (any middle segments), SIIT ::ffff:0:0:0/96, 6to4 2002::/16, IPv4-compatible ::/96 — embedded IPv4 runs through the v4 class check."
  - "Built-in endpoint leniency (allow_local=true, non-fatal parse fallback) is confined to the synthesized provider from the legacy env endpoint; user tables validate strictly and are pinned at crate and shell level."
  - "RegistryWarning Display is hand-written (within-provider vs cross-provider duplicate wording); the shell renders the crate Display as the single source."
  - "pricing stays an authored toml::Value (Phase 11 owns the schema); roles/store parse but are inert."

requirements-completed: [REG-01, REG-02, REG-04, REG-05, BIND-03]

coverage:
  - id: D1
    description: "Fail-closed registry: unknown field, provider with models and no valid base_url, or [model.<id>] referencing an unknown/base_url-less provider is fatal naming provider+field; no user provider defaults to api.deepseek.com"
    requirement: "REG-01"
    verification:
      - kind: unit
        ref: "cargo test -p xai-grok-providers (34 tests incl. registry fail-closed set)"
        status: pass
      - kind: unit
        ref: "cargo test -p xai-grok-shell --lib model_providers (35) + agent::config (337)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Origin/SSRF validation: id charset, HTTPS-for-non-loopback, userinfo/fragment/query rejection, full IPv4 + IPv6 transition address-class policy, duplicate version segment fatal"
    requirement: "BIND-03"
    verification:
      - kind: unit
        ref: "host.rs tests: address-class table, ipv6_transition_and_ula_classes_require_allow_local, unspecified_and_wildcard_addresses_require_allow_local, rejects_query_in_base_url, error_display_never_echoes_the_raw_input"
        status: pass
    human_judgment: false
  - id: D3
    description: "Built-in deepseek synthesis + user override + provider_id stamping + precedence merge (embedded < provider < explicit) + duplicate warnings + ACP modelProvider"
    requirement: "REG-02"
    verification:
      - kind: unit
        ref: "registry.rs synthesis/override/dedup tests; shell precedence tests; acp_meta_carries_model_provider; built_in_scoped_model_without_base_url_resolves_to_built_in_endpoint"
        status: pass
    human_judgment: false
  - id: D4
    description: "Lower-trust layers cannot inject model_provider references; dangling campaign reference keeps the effective config loadable"
    requirement: "REG-04"
    verification:
      - kind: unit
        ref: "patches_cannot_inject_a_model_provider_reference (both strip lists); campaign_patch_with_dangling_model_provider_keeps_config_loadable (real ConfigLayers path)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Full-workspace proof of the wiring (all targets incl. shell integration binaries, config-docs step)"
    requirement: "REG-05"
    verification: []
    human_judgment: true
    rationale: "Per-plan scoping ran cargo check --workspace --tests + targeted suites; the full workspace gate runs at the 09-05 phase gate where test-gate.expected is refreshed for the new crate's test targets."

actuals:
  tokens: 47319  # chars/4 over 83594600..f2aeffd8 (189275 diff chars, 23 files, +3686/-360)
  tasks: 3
  commits: 4  # 3 code groups + this summary

duration: ~4h (executor run + three review rounds)
completed: 2026-12-15
status: complete
---

# Phase 09 Plan 01: Provider registry crate, origin validation, built-in DeepSeek synthesis Summary

**A fail-closed provider registry leaf crate with SSRF-grade origin validation, credential-echo-free errors, the synthesized built-in deepseek provider, and shell config wiring that makes provider typos fatal and stamps provider identity on every model — with lower-trust patch layers stripped of provider references.**

## Task commits

| Commit | Message |
|---|---|
| `2f997df2` | feat(09-01): provider registry crate with origin validation and built-in deepseek synthesis |
| `73cc0d7a` | fix(config): strip model_provider references from lower-trust patch layers |
| `f2aeffd8` | feat(09-01): fail-closed provider config, precedence merge, and provider identity in shell |

Review history: FAIL (M1 campaign-injectable fatal path, M2 IPv6 gaps) → fix round 1 → FAIL (credential echo in OriginError UserInfo/Fragment/Parse/EmptyHost) → fix round 2 → PASS_WITH_NOTES (two residual echoes: DuplicateVersionSegment path, UnsupportedScheme scheme) → fix round 3 (conditions closed). Final reviewer verdict governs the committed state.

## Verification (final, at the committed tree)

| Command | Result |
|---|---|
| `cargo test -p xai-grok-providers` | 34 passed, 0 failed |
| `cargo test -p xai-grok-shell --lib model_providers` | 35 passed, 0 failed |
| `cargo test -p xai-grok-shell --lib agent::config` | 337 passed, 0 failed |
| `cargo test -p xai-grok-shell --lib` (full, round-1 sweep) | 6242 passed, 0 failed, 4 ignored |
| `cargo test -p xai-grok-config` (full) | 463 passed, 0 failed |
| `cargo test -p xai-grok-shell --lib --features config-docs` | 6250 passed, 0 failed (no config-reference key update needed) |
| `cargo check --workspace --tests` | exit 0 |
| `cargo clippy -p xai-grok-providers [-p xai-grok-config] --all-targets` | 0 warnings from touched crates (pre-existing config dead-code warning untouched) |
| `cargo fmt --all --check` | clean |
| `cargo-deny check licenses bans sources` (post-commit) | bans ok, licenses ok, sources ok |
| `sh scripts/rename-open-build.sh --check` / `--self-test` | exit 0 / 27/27 |
| `scripts/check-egress.sh --strict` | exit 0, HARD OK, SOFT zero |
| `git diff Cargo.lock` | path-package only; zero external additions (T-09-SC) |

### NOT RUN

| Check | Reason |
|---|---|
| full `cargo test --workspace` | per-plan scoping; runs at the 09-05 phase gate (expected counts refresh there for the new test targets) |
| shell integration test binaries execution | compiled via `--workspace --tests`, not executed |
| `scripts/key-leak-check.sh` live run | needs a live key; no new credential read/transmit path in this plan |

## Deviations from plan (executor-recorded, reviewer-accepted)

1. Cargo.lock modified (new member necessarily rewrites it); intent — no external deps — verified.
2. Files beyond files_modified: 8 test-fixture files + config_model_override_parse.rs assertion adapted (new mandatory default-origin warning); all test-side except the M1 strip in config_override.rs (reviewer-directed).
3. Built-in env keys `["OPEN_BUILD_API_KEY","DEEPSEEK_BUILD_API_KEY","DEEPSEEK_API_KEY"]` (plan text predates the executed rename; sourced from xai_grok_login::auth_method constants).
4. Task 3 RED evidence is compile-level (E0432/E0599) + the todo!() RED runs of Tasks 1-2; no runtime RED snapshot for the wiring pass.
5. Built-in endpoint leniency for loopback relay setups (confined to synthesis; pinned).
6. Address-class superset (see key-decisions).
7. Naming discretion per 09-CONTEXT (extra exports; RegistryWarning carries provider id; pricing as toml::Value).
8. Tracer human-checkpoint skipped per orchestrator override (independent review is the gate).
9. `[model_providers."deepseek"]` quoted-key spelling keeps rename --check green.

## Issues encountered

- Three review rounds: the campaign-injection path (M1) existed because an old test PINNED the vulnerable behavior ("a model may still reference a local provider by name") — inverted with evidence. The credential-echo class took two rounds to fully close (round 2 fixed four variants; round 3 the DuplicateVersionSegment path + UnsupportedScheme leaks the reviewer's probe found).

## Open items carried forward (reviewer-mandated)

- **09-02**: a provider-scoped model or `[model.<id>]` override that redirects base_url keeps the base entry's credential — `credential_inherited` is the hook; must close before any release.
- **09-03**: campaign patches can still write `[model.<id>] base_url`; `[endpoints]` is not in the strip lists and feeds the built-in api_base_url; connect-time DNS enforcement (rebinding), IPv4 multicast/reserved/broadcast + Teredo + operator-assigned NAT64 prefixes.
- **09-04**: `extra_headers` Debug redaction; serde type-mismatch messages inside ProviderError::Invalid can echo a wrong-typed value (T-09-03 residual) — key-leak canary must include a secret mistyped into a non-string field and into api_backend.

## Next plan readiness

09-02 (per-provider credential store, resolution precedence, provider-qualified identity) builds on ProviderDef/CredentialSource/EnvKeyList and the credential_inherited flag; the registry API is frozen by 34 crate tests.

---
*Phase: 09-provider-registry-per-provider-credentials-key-to-host-binding*
*Completed: 2026-12-15*
