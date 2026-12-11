# Phase 9: Provider Registry + Per-Provider Credentials + Key-to-Host Binding - Context

**Gathered:** 2026-12-11
**Status:** Ready for planning
**Source:** roadmap phase 9 brief + `.planning/research/{ARCHITECTURE,STACK,PITFALLS,FEATURES}.md` + tree reads listed below.

<domain>
## Phase Boundary

A user can define a provider in `[model_providers.<id>]`, declare its models in
`[[model_providers.<id>.models]]`, give it a key, and that key can only ever reach that
provider's origin. The phase ships the registry and the binding invariant together,
because a registry that accepts user base URLs without binding credentials is a
key-exfiltration feature.

In scope:

- A new leaf crate `xai-grok-providers` owning the registry schema, validation,
  `ProviderId`, `HostBinding`/origin rules, `CredentialSource`, and provider-scoped model
  definitions; the runtime catalog stays in `xai-grok-shell` (`Config.model_providers` →
  `ModelEntry` → `ModelsManager`).
- Extending the existing `[model_providers.<id>]` and `[model.<id>]` tables — no second
  provider schema, no network model discovery.
- Per-provider keys in the existing `credentials.json` `api_keys` map (version 1,
  atomic 0600, other entries preserved, legacy `"deepseek"` id maps to the built-in
  provider).
- The synthesized built-in `deepseek` provider and the rule that the global
  `DEEPSEEK_API_KEY` / `DEEPSEEK_BUILD_API_KEY` / saved `"deepseek"` key are usable only
  by it.
- Provider-qualified identity `provider/model` in `/model`, `--model`, session
  persistence, the status line, and headless JSON; unambiguous bare ids still resolve;
  the picker groups by provider and excludes models with no resolving credential.
- Key-to-host binding at the single transmission choke point
  (`SamplingClient::build_json_request`), captured in `SamplingClient::new`: one owner
  provider, one bound origin (scheme + lowercase host + normalized port), refusal before
  send on mismatch, error naming provider/origins but never the key.
- Redirects disabled on every credential-bearing sampling client; 3xx is an actionable
  configuration error.
- SSRF defense: HTTPS required for non-loopback; userinfo/fragments rejected; loopback,
  private, link-local, CGNAT, benchmark, and IPv4-mapped ranges rejected unless explicit
  `allow_local_provider`; connect-time DNS validation defeats rebinding; the base-URL
  `/v1` convention is documented and duplicate version segments are rejected.
- Per-provider credential precedence (model inline > provider `env_key` first set >
  auth-provider token > saved key), no global fallback outside the built-in provider,
  and a missing key fails closed naming the provider and the fix.
- Trust boundaries: campaign patches, the config overlay, requirements, and project
  config cannot create or redirect a provider or credential; project config may select
  an already-configured provider by id but never store keys.
- No literal secrets in `extra_headers`/`query_params` for registry providers
  (env-referenced headers only); redaction derived from the credential slot; provider
  error bodies/URLs scrubbed; `key-leak-check.sh` extended with per-provider canaries and
  fail-closed default.
- `open-build inspect` reports resolved provider, origin, backend, credential source id
  (never the value), and model catalog; `config_docs` covers the registry keys and the
  backend enum.
- BACKEND-08 header policy: product tracking headers only to the built-in DeepSeek
  provider; auth/version/content headers by scheme; `max_request_bytes` per backend;
  `env_http_headers` included; no credential header outside the binding origin.

Out of scope for this phase (owned elsewhere):

- Native backend protocol work (Phase 7 already restored it; Phase 9 only applies
  provider/credential/header policy on top).
- Reasoning replay and the neutral model layer (Phase 10).
- Routing, pins, `/route`, the `Route` status-line item, and per-model cost (Phase 11).
- The product rename and `GROK_*` codemod (Phase 8; Phase 9 is written against the
  post-rename names).
- Interactive provider key entry (`/provider add`) — deferred as v2 PROVIDER-UI-01.
- Live model-capability discovery or catalog fetch — explicitly forbidden; the registry
  is data-only.
- OS keychains and a second credential file — contradicted by the locked 0600 file
  decision.
- Native Gemini/Vertex/Bedrock protocols — reachable through an OpenAI-compatible
  gateway for this milestone.

</domain>

<decisions>
## Implementation Decisions

These are the phase brief's locked decisions, applied not re-litigated. The
reversibility rating is the planner's read of how hard the decision is to undo after this
phase ships.

### D-09-01 — New leaf crate owns the registry schema (costly)
`xai-grok-providers` owns `ProviderId`, `ProviderDef`, `CredentialSource`, `HostBinding`,
registry parsing/validation, and provider-scoped model definitions. The runtime catalog
stays in `xai-grok-shell` (`Config.model_providers` → `ModelEntry` → `ModelsManager`).
Extend `[model_providers.<id>]` and `[model.<id>]`; no second schema, no network
discovery. `AuthScheme` moves to `xai-grok-sampling-types` so the leaf crate does not
depend on the sampler; the sampler re-exports it for compatibility. `EnvKeys`-shaped
schema is owned by the new crate as a neutral `EnvKeyList`; the shell converts.

### D-09-02 — Per-provider credentials in the existing store (reversible)
Load/save/remove a key by provider id in `credentials.json`; the existing provider-keyed
`api_keys` map and version 1 stay. Atomic 0600 write, other entries preserved, insecure
permissions refused, empty/control-character keys refused, provider ids validated as
`[A-Za-z0-9._-]{1,64}`. Legacy `"deepseek"` maps to the built-in provider. The credentials
file never stores a host: the binding is configuration, computed at resolve time.

### D-09-03 — Built-in `deepseek` provider synthesis (costly)
A `deepseek` provider is synthesized from the legacy endpoints
(`EndpointsConfig::resolve_inference_base_url()`), the embedded default catalog, and the
saved `"deepseek"` key; a user `[model_providers.deepseek]` table may override its fields.
The global `DEEPSEEK_API_KEY` / `DEEPSEEK_BUILD_API_KEY` and the saved `"deepseek"` key
are usable only by this provider, because they are its configured env keys and saved
entry — there is no implicit global fallback in the resolver. Provider credential env
vars stay vendor-named; `OPEN_BUILD_*` replaces only the product env prefix.

### D-09-04 — Provider-qualified identity `provider/model` (costly)
`provider/model` works in `/model`, `--model`, session persistence, the status line, and
headless JSON. Resolution is exact catalog key first, then provider id plus model key,
wire id, or display name; a bare id still resolves when it is unambiguous. The picker
groups by provider (ACP `modelProvider` meta) and excludes models whose provider has no
resolving credential (unless the provider explicitly declares `credential = "none"`).
Persisted sessions store the resolved catalog key plus the provider id; resume restores
that identity, never another provider's.

### D-09-05 — Key-to-host binding at one choke point (one-way)
Every credential carries exactly one owner provider and a bound origin (scheme +
lowercase host + normalized port). `SamplingClient::new` captures the binding;
`SamplingClient::build_json_request` authorizes the final URL origin before send and
refuses mismatch with an error naming provider and origins, never the key. A model that
overrides the provider origin but declares no own credential loses the inherited
credential with a warning naming both origins. The gate must hold even if a resolution
site is missed; resolution sites fail closed first as defense in depth.

### D-09-06 — Redirects off and SSRF defense (one-way)
Redirects are disabled (`redirect(Policy::none())`) on every credential-bearing sampling
client; a 3xx becomes an actionable configuration error and no second request is made.
Config validation requires HTTPS for non-loopback origins, rejects userinfo and
fragments, rejects loopback/private/link-local/CGNAT/benchmark/IPv4-mapped address
classes unless `allow_local_provider = true`, performs connect-time DNS validation (a
custom `reqwest::dns::Resolve` that rejects denied addresses as hyper dials) to defeat
rebinding, documents the base-URL `/v1` convention, and rejects duplicate version
segments.

### D-09-07 — Per-provider credential precedence (costly)
Model inline `api_key` > model/provider `env_key` first set > auth-provider token >
saved key for the owner provider. No global fallback outside the built-in `deepseek`
provider. A missing key fails closed, naming the provider and the fix (`env_key` name or
the credentials-file path). `credential = "none"` is the explicit opt-out for local
no-auth providers; absent/`auto` requires a credential.

### D-09-08 — Trust boundaries (one-way)
Lower-trust layers — campaign/remote patches, the config overlay, requirements, and
project config — cannot create or redirect a provider or a credential. `model_providers`
stays in the strip/deny lists and out of the overlay allowlist; security-bearing fields
(`api_key`, `env_key`, `auth_provider`, `auth`, `base_url`, `api_base_url`,
`mtls_cert_dir`, and credential-bearing headers) are stripped from lower-trust
`[model.*]` patches. Project config may select an already-configured provider by id but
never supplies a base URL, key, or credential source.

### D-09-09 — No literal secrets and credential-slot redaction (reversible)
Registry providers may not put literal secrets in `extra_headers` or `query_params`;
`env_http_headers` is the only env-referenced header channel. Redaction is derived from
the credential slot (auth header for the scheme, `env_http_headers` keys), not a name
heuristic. Provider error bodies and URLs are scrubbed of the key and its tail fragment.
`auth_prefix` logging is not widened. `key-leak-check.sh` gains per-provider canaries
(`sk-`, `sk-ant-`, `sk-proj-`, `key=`) and a fail-closed default.

### D-09-10 — Inspect and config docs (reversible)
`open-build inspect` reports the resolved provider, origin, backend, credential source id
(never the value), and model catalog. `config_docs` covers the registry keys and the
`ApiBackend` enum values, and the hand-edited `26-config-reference.md` and
`11-custom-models.md` are updated in the same phase as the code.

### D-09-11 — Header policy for BACKEND-08 (costly)
Final request assembly applies per-backend/provider policy: product tracking headers only
to the built-in DeepSeek provider; auth/version/content headers by scheme;
`max_request_bytes` per backend (already exists); `env_http_headers` included; no
credential header outside the binding origin.

### Claude's Discretion
- Exact names/signatures inside `xai-grok-providers` (`ProviderDef`, `Registry`,
  `HostBinding`, `EnvKeyList`, `CredentialSource`, error enums).
- Whether the qualified-identity parser lives in the crate or is a small shell helper;
  the behavior (exact key first, then unique qualified match) is fixed.
- The credential-source label strings shown by `inspect` (`env:DEEPSEEK_API_KEY`,
  `saved:deepseek`, `inline`, `auth_provider:<name>`, `none`).
- The exact secret-shape detector for `extra_headers`/`query_params` rejection; it must
  catch the four documented shapes and must not reject ordinary constants such as
  `anthropic-version`.
- Whether the credentialed DNS resolver is one configurable client or two cached clients
  (strict / `allow_local_provider`).

</decisions>

<code_context>
## Existing Code Insights

### Reusable Assets

- `crates/codegen/xai-grok-shell/src/agent/model_providers.rs` — `ModelProviderConfig`
  (line 11), `parse_model_providers` (72), `with_provider_defaults` (175). The parser is
  lenient today: unknown fields warn, a malformed provider is skipped, and a model with
  no base URL inherits `endpoints.resolve_inference_base_url()`.
- `crates/codegen/xai-grok-shell/src/agent/config.rs` — `Config::new_from_toml_cfg`
  (1291) already returns `Result<Self, String>`, so provider errors can be fatal;
  `resolve_model_list` (2454) is the merge point; `ModelInfo` (3303) and `ModelEntry`
  (3557) carry the catalog entry; `resolve_credentials` (3930) is the leak;
  `sampling_config_for_model` (4292) builds the sampler config; `acp_model_meta` (4513)
  is the picker metadata surface.
- `crates/codegen/xai-grok-sampler/src/client.rs` — `restrict_deepseek_headers` (382),
  `SamplingClient` (403), `SamplingClient::new` (606), `post` (823),
  `build_json_request` (1108), the Messages/Responses entry points (2171/2254), and
  `conversation_collect_with_idle_timeout` (2333). The choke point is already called by
  all three backends.
- `crates/codegen/xai-grok-sampler/src/shared_http.rs` — the shared clients and their
  builders (99-141); no redirect policy today. `shared_http/mtls.rs` already sets
  `Policy::none()`.
- `crates/codegen/xai-grok-sampler/src/config.rs` — `SamplerConfig` (39), `AuthScheme`
  (21), redacting `Debug` (132), `Default` (179). Most literals use
  `..Default::default()`.
- `crates/codegen/xai-grok-login/src/credentials_store.rs` — provider-keyed `api_keys`,
  version 1, atomic 0600, insecure-permission refusal, key validation, preserving other
  entries. Only the `"deepseek"` id is read/written today.
- `crates/codegen/xai-grok-login/src/auth_method.rs` — `DEEPSEEK_API_KEY` →
  `DEEPSEEK_BUILD_API_KEY` → saved file; the runtime override. The identifiers still say
  `XAI_API_KEY` although the values are DeepSeek names.
- `crates/codegen/xai-grok-login/src/backend/grok.rs` — `may_receive_session` returns
  `true` for every URL (the third leak).
- `crates/codegen/xai-grok-config/src/config_override.rs` — `PATCH_STRIP_KEYS` and
  `CAMPAIGN_STRIP_KEYS` already strip `model_providers`; `OVERLAY_ALLOW_PATHS` keeps it
  out; `apply_patches` strips mTLS identity redirects only.
- `crates/codegen/xai-grok-env/src/registry.rs` — `FIRST_PARTY_CREDENTIAL_ENV_VARS` and
  the env helpers; `scripts/test-gate.sh` unsets only three key names.
- `crates/codegen/xai-grok-shell/src/inspect/mod.rs` — `InspectReport` and `inspect()`;
  no provider/credential section today.
- `crates/codegen/xai-grok-shell/src/config_docs/mod.rs` — the key/registry sync test;
  `26-config-reference.md` is hand-edited.
- `crates/codegen/xai-grok-status-line/src/context.rs` — `StatusLineModel` and the
  additive-field contract (`STATUS_LINE_SCHEMA_VERSION` stays 1).
- `crates/codegen/xai-grok-pager/src/acp/model_state.rs` — `resolve_by_name_or_id`
  (341), `From<Option<SessionModelState>>`; `slash/commands/model.rs` picker items;
  `headless.rs` `HeadlessOptions.model`, `apply_headless_model_and_effort`,
  `build_json_result`.
- `crates/codegen/xai-grok-sampling-types/src/error.rs` — `SamplingError` variants and
  the exhaustive classification matches (`is_retryable`, image/size predicates).
- `crates/codegen/xai-grok-extra-ca/src/lib.rs` — `build_reqwest_client`; reqwest
  0.12.24 exposes `dns_resolver` and `redirect`.

### Established Patterns

- One neutral request, N wire adapters: provider-specific bytes stay in
  `xai-grok-sampling-types`/`xai-grok-sampler`; `xai-chat-state` sees only the neutral
  contract.
- Decide/validate early, enforce at the last moment: resolution fails closed first; the
  final request assembly is the security gate.
- Data is data: provider definitions contain no network discovery and no credential
  values that get logged; credentials are capabilities passed at the send seam.
- Leniency is for soft UI fields only. Provider definitions are a security and billing
  boundary, so unknown fields and missing origins are fatal.
- Additive status-line/headless fields do not bump the schema version; keep existing keys
  stable.

### Integration Points

| Boundary | Communication | Change |
|---|---|---|
| `xai-grok-shell` config → `xai-grok-providers` | Rust types `ProviderDef`, `Registry`, `HostBinding`, `ProviderId` | New dependency; shell keeps the model-entry merge |
| `xai-grok-shell` → `xai-grok-sampler` | `SamplerConfig` fields | Add provider id, bound origin, credential required, built-in flag, allow-local flag |
| `xai-grok-login` ↔ resolver | `load_api_key_for`, `save_api_key_for`, `remove_api_key` | Per-provider store API; `"deepseek"` wrapper preserved |
| `xai-grok-sampler` ↔ final request | `build_json_request` | Authorize origin, header policy, redirect refusal, sensitive-header set |
| `xai-grok-config` ↔ lower-trust layers | `PATCH_STRIP_KEYS`, `CAMPAIGN_STRIP_KEYS`, `OVERLAY_ALLOW_PATHS`, `apply_patches` | Keep providers out; strip credential/redirect model fields |
| shell → pager (ACP) | `acp_model_meta`, `StatusLineContext` | Add `modelProvider` meta and `StatusLineModel.provider` |
| pager → shell | `/model`, `--model`, session persistence | Qualified-id resolution and provider-aware picker |
| shell → inspect/config docs | `InspectReport`, `config_docs` registries | Provider/credential report; registry-key/enum coverage |
| Product code ↔ gates | `scripts/key-leak-check.sh`, `scripts/test-gate.sh` | Per-provider canaries, fail-closed default, ambient-key scrub |

### The Three Current Leaks (code-grounded)

1. **Global key to any model base URL.** `resolve_credentials` falls back to
   `read_xai_api_key_env()` and uses `info.base_url`
   (`agent/config.rs:3959-3964`). A user-defined model with a third-party `base_url` and
   no `env_key` sends `DEEPSEEK_API_KEY` there.
2. **Provider key to an overridden model host.** `with_provider_defaults`
   (`model_providers.rs:216-229`) inherits the provider's `api_key`/`env_key` when the
   model has none, while the model's own `base_url` overrides the provider's
   (`:198-200`). The provider key follows the model URL.
3. **Session-token gate is a no-op.** `AuthBackend::may_receive_session` returns `true`
   for every URL (`login/src/backend/grok.rs:33-35`), so the call site (`config.rs:3949`)
   decides nothing.

Plus: reqwest follows redirects by default on the shared sampling clients
(`shared_http.rs`), and reqwest strips only `Authorization`/`Cookie` on a cross-host hop,
not `x-api-key` or arbitrary `env_http_headers`; `credentials.json` already has the right
shape but only one id is read.

</code_context>

<specifics>
## Specific Ideas

- The registry schema is exactly the existing tables, extended. A provider entry owns
  `name`, `base_url`, `api_backend`, `auth_scheme`, `credential`, `env_key`, `api_key`,
  `auth_provider`, `auth`, `anthropic_version`, `store`, `extra_headers`,
  `query_params`, `env_http_headers`, `context_window`, `context_windows`,
  `max_request_bytes`, `allow_local_provider`, and `[[models]]`. `credential` values:
  `auto` (default), `saved`, `env`, `inline`, `auth_provider`, `none`.
- `base_url` is an origin plus an optional path prefix. The backend appends its path
  (`chat/completions`, `responses`, `messages`) relative to it. Native APIs include
  `/v1`: `https://api.anthropic.com/v1`, `https://api.openai.com/v1`; DeepSeek is
  `https://api.deepseek.com`. A duplicated version segment (`/v1/v1/messages`) is a
  fatal config error naming the copied form.
- `api_base_url` is legacy: the built-in `deepseek` provider keeps the historical split
  for the saved/global key path; a user-defined provider whose `api_base_url` has a
  different origin is a fatal config error. One provider, one origin.
- Built-in provider id is `deepseek`; display name `DeepSeek`; backend
  `chat_completions`; env keys `["DEEPSEEK_API_KEY", "DEEPSEEK_BUILD_API_KEY"]`; saved
  id `deepseek`.
- Provider-scoped model ids are the catalog keys. Duplicate ids across providers: first
  wins with a warning naming both providers; an explicit `[model.<id>]` wins over any
  provider model. A provider model's `model` defaults to its `id`.
- Credential source labels (never values) for inspect:
  `env:DEEPSEEK_API_KEY`, `saved:anthropic`, `inline`, `auth_provider:corp`, `none`.
- Binding error text shape: "provider `<id>` refused to send its credential to
  `<scheme>://<host>:<port>`; the credential is bound to `<origin>`". Never include the
  key, the path, or the query string.
- Redirect error text shape: "provider `<id>` returned HTTP `<status>`; redirects are
  disabled for credentialed requests — configure the final base URL".
- Missing-key error text shape: "provider `<id>` has no credential; set `<env var>` or
  save a key for `<provider id>` in `<home>/credentials.json`".
- Header policy: the built-in DeepSeek provider keeps today's minimal allowlist and
  pinned UA. A user provider receives content headers, UA, its configured headers, its
  resolved `env_http_headers`, its scheme's auth header, and backend-required headers
  (e.g. `anthropic-version`); it never receives `x-open-build-*` tracking headers.
- `allow_local_provider` is per provider and must be explicit; it opens loopback and
  private ranges only for that provider's origin, not globally.
- The status-line `Model` item renders `Provider · Name` when a provider is present and
  falls back to today's name when not. Headless JSON adds `model` and `provider` keys;
  existing keys and `estimate: true` stay.
- `inspect --json` adds a `providers` array; human output gets a Providers section. It
  never prints a key, a query string, or a full URL with credentials; the origin is
  scheme/host/port only.

</specifics>

<deferred>
## Deferred Ideas

- Interactive `/provider add` with a masked key prompt and a connection test (v2
  PROVIDER-UI-01).
- Live model-capability discovery / `/models` fetch (v2 DISCOVERY-01; forbidden by the
  egress invariant in this milestone).
- Native Gemini/Vertex/Bedrock/Azure protocols (v2 GEMINI-01 and later).
- OS keychain / `keyring` backends — the locked decision is the 0600 file.
- Storing keys in project-local config or the global config file — explicitly forbidden.
- Routing across providers and per-provider route roles — Phase 11 consumes the
  `roles`/`pricing` schema fields this phase may parse but does not act on.
- Cross-provider reasoning replay — Phase 10.
- A `key remove`/`keys list` UI beyond the store API; inspect shows ids/origins only.
- Migrating the config home or rewriting sessions — Phase 8 owns compatibility read
  paths; Phase 9 must not touch persisted state beyond the existing model key.
- Renaming provider vendor env vars into `OPEN_BUILD_*` — explicitly rejected; vendor
  keys keep vendor names.

</deferred>
