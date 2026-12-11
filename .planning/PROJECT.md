# deepseek-build

## What This Is

A personal, DeepSeek-first terminal coding agent forked from
[xai-org/grok-build](https://github.com/xai-org/grok-build): a fullscreen TUI plus a headless
mode that reads and edits code, runs shell commands under a permission and sandbox system, and
talks to DeepSeek through the OpenAI-compatible Chat Completions API. One `DEEPSEEK_API_KEY`,
one binary, no account and no service behind it. Internal crate names keep the upstream
`xai-grok-*` prefix; only the user-facing surface is `deepseek-build`.

The current released lineage remains `v0.0.1-rc5` (Linux x86_64 + aarch64, `SHA256SUMS`,
`install.sh`). Milestone `v0.1.0` (the freeze) completed on 2026-12-11 without publishing a
release: the frozen tree is `75246e38`, carried by branch `deepseek-build` and the
non-triggering marker `deepseek-build-freeze-2026-11-27`, with `open-build` cut from the same
commit. Publishing `v0.1.0` is the author's next action.

## Core Value

One key in, a trustworthy daily coding agent out: the right model on every turn, zero
traffic to any host you did not configure, and a release you can install with confidence.

## Current Milestone: v0.2.0 Open Build

**Goal:** Make the agent provider-agnostic and open — bring-your-own provider and key, native
Anthropic and Responses backends, key-to-host binding, automatic model routing — and rename the
product to `open-build`.

**Target features:**
- A provider registry with user-defined providers (name, base URL, credential source, model catalog) and per-provider keys
- Native Anthropic Messages and OpenAI Responses backends behind the adapter seam (reverses D5 for this milestone)
- Key-to-host binding: a credential is only ever presented to the host it belongs to
- Automatic model routing with `/route`, session pins, the `Route` status-line item, and per-model cost accounting
- Product rename to `open-build`: binary, config home, env prefix, ACP namespace, project-local `.ob`, and the internal `GROK_*` environment names
- A super-harness upgrade: model-adaptive prompting, caching and tool behavior per model family (the DeepSeek tuning generalized), plus coding-effectiveness features informed by Claude Code and opencode

## Requirements

### Validated

Shipped and confirmed valuable (from the codebase map, `.planning/codebase/`):

- ✓ Chat Completions adapter with DeepSeek semantics — `reasoning_content` round-trip,
  thinking/effort → `tool_choice` downgrade, typographic-quote tool-call repair, cache hit/miss
  accounting — `xai-grok-sampler`, `xai-grok-sampling-types`
- ✓ Single wire protocol — `ApiBackend` has exactly one variant, `ChatCompletions`
- ✓ Endpoints resolved to `https://api.deepseek.com` with config/env overrides —
  `xai-grok-config/src/endpoints.rs`
- ✓ Closed egress — `scripts/check-egress.sh --strict` exits 0 (HARD OK, SOFT zero); runtime
  traffic observed only to the provider, the `web_fetch` host, and AF_UNIX sockets
- ✓ Rebrand — config dir `~/.deepseek-build`, ACP namespace, binary `deepseek-build`, Monokai
  theme, brand constants in `xai-grok-brand`; legacy `GROK_*` fallbacks removed
- ✓ Deletion of exfil/telemetry/auto-update/voice/upload/computer-hub code — real deletions, no
  disabled stubs
- ✓ Release pipeline — 5-target native build workflow (Linux x86_64/aarch64, macOS arm64/x86_64, Windows x86_64), `SHA256SUMS`, `install.sh`/`install.ps1` with 58/58
  harness assertions, `cargo-deny` clean
- ✓ TUI reasoning folding, `/model`, `/effort`, `/theme`, configurable status line with `cost`
- ✓ Headless single turn with `plain`/`json`/streaming emitters and
  `estimated_cost_usd` + `estimate: true`
- ✓ Eval harness — `scripts/evals/`, 21 auto-checked tasks; E2/E3 results in `docs/TUNING.md`
- ✓ Adapter proof — wiremock suite plus live smoke 8/8 PASS
- ✓ Sandbox deny materialization — a non-traversable deny-parent is skipped while every other resolution
  error stays fatal; `deny_paths_e2e` green unmodified, zero bwrap aborts — Phase 1 (`0bf46c84`)
- ✓ Honest full-suite gate — count-asserted `results == binaries + doctests == expected`
  (310 = 221 + 89), `config-docs` as a named step, and the restore_fetch flake closed by a bounded
  process-death poll with a committed 35/35 repetition — Phase 1 (`1308903a`, `ad4d5e8a`; refreshed
  at `e79aef5b`); the final-tree gate passed under `SHELL=/bin/bash` in Phase 6
- ✓ Cost honesty — `deepseek-v4-flash` priced at Flash rates, the TUI figure labelled `~$… est.`, and
  headless honouring `[ui.status_line.pricing]` with TUI/JSON equality — Phase 1 (`e834f647`)
- ✓ `deepseek-flash` is the catalog default, with the 63/63 at-ceiling caveat and both revert spellings
  documented — Phase 1 (`6d3cfcb9`)
- ✓ Evidence convention — asciinema-v2 cast + 8-key `report.json` + notes under `docs/evidence/`, paths
  normalized, leak-scanned; four Phase-1 items committed — Phase 1 (`1308903a`, `ad4d5e8a`)
- ✓ Daily loop verified with a throwaway key — live smoke, measured egress (provider + `web_fetch` host +
  AF_UNIX only), key-leak scans, permission prompt/denial, plan mode, resume — Phase 2; evidence sealed
- ✓ Release pipeline green — tarballs for Linux x86_64/aarch64 and both macOS arches, installer and
  container image proven from the real prereleases; no `:latest`, no `v0.1.0` release/tag — Phases 3/4
- ✓ Windows packaging — `build-windows` zip published on `v0.1.0-proof2` and checksum-verified; sandbox
  refuses every profile but `off`; WIN-01/02/04 closed — Phase 5 (WIN-03/05/06 deferred)
- ✓ Docs describe the tree — DECISIONS/TESTING/KNOWN-ISSUES reconciled, user guide swept, and the
  code-review findings fixed and dispositioned — Phase 6
- ✓ Author acceptance — a 20–30 minute TUI session signed in `docs/acceptance-2026-11-26.md` before any
  freeze ref existed — Phase 6
- ✓ Freeze — branch `deepseek-build`, the non-triggering marker `deepseek-build-freeze-2026-11-27` and
  `open-build` at the frozen commit `75246e38`; `deepseek`/`deepseek-v0.1-snapshot` untouched at
  `4b305bd0`; no workflow run, `v0.1.0` unpublished — Phase 6

### Active

Carried from v0.1.0:

- [ ] The author publishes `v0.1.0` (the tag/release is the author's action; the tree and pipeline are proven)
- [ ] A Windows tester runs WIN-03 (ConPTY TUI), WIN-05 (installer executed) and WIN-06 (acceptance record)
- [ ] REL-05's in-image sandbox clause — either proven with a bwrap-equipped image or accepted as the
  recorded partial (the image ships no `bwrap`)

Milestone v0.2.0 — Open Build:

- [ ] A provider registry accepts user-defined providers and per-provider keys
- [ ] Native Anthropic Messages and OpenAI Responses backends work through the adapter
- [ ] A credential is bound to its provider host and never presented to another host
- [ ] Automatic model routing is configurable, visible and reversible (`/route`, pins, `Route`, per-model cost)
- [ ] The product is renamed to `open-build` across binary, config home, env prefix, ACP namespace and project directory
- [ ] The internal `GROK_*` environment names are renamed (435 names, 1,529 occurrences, 284 files)
- [ ] The harness adapts prompts, caching and tool behavior per model family (DeepSeek, Anthropic, OpenAI, Gemini)
- [ ] Coding-effectiveness features land with evidence (context management, planning/verification loops, subagent orchestration, tool discipline)

### Out of Scope

- **`open-build`** — provider registry, bring-your-own-provider and key, native Anthropic and
  Responses backends, key-to-host binding, product rename. Explicitly deferred to the branch of
  that name, cut from `main` at the freeze commit.
- **Automatic model routing of any kind** — `route_turn`/`ModelRoutingPolicy`, the `[models] routing`
  key, session pins, the `Route` status-line item, `/route`, and per-model cost accounting. Cut from
  this milestone by decision: routing is the first item after the freeze and is designed in the
  open-build phase, where it generalizes across providers. `/model` is the manual switch until then.
- **Renaming the ~435 internal `GROK_*` env names** (1,529 occurrences, 284 files,
  `docs/INTERNAL-GROK-ENV-NAMES.md`) — **explicitly out of scope for this milestone.** Not a
  requirement, not a phase, not a "while we're here" cleanup. Renaming them would churn every
  adapter and config crate the freeze depends on.
- **Renaming `xai-grok-*` crate and package names** — decision D2 keeps them; only the
  user-facing surface is `deepseek-build`.
- **Restoring any deleted exfil, telemetry, upload, voice, or computer-hub path** — those
  deletions are the egress guarantee. Comments that still say "computer hub" are leftover
  naming, not a license to restore crates.
- **Publishing `v0.1.0`** — the author publishes it. This milestone produced the tree, the
  pipeline proof, and the freeze refs; it does not cut the public release.
- **New outbound destinations of any kind** — no model-catalog fetch, no telemetry endpoint, no
  pricing scrape.
- **OAuth, accounts, or a hosted service** — the product is a key in an environment variable.

## Context

- **Origin:** fork of grok-build (Apache-2.0). All xAI-owned server surfaces (OAuth/OIDC,
  telemetry, auto-update, announcements, voice, Imagine, `web_search`, plugin marketplace source,
  file upload) were deleted rather than disabled. `NOTICE` and `THIRD-PARTY-NOTICES` are shipped
  and must stay.
- **Phase-1 history is done:** the adapter core, rebrand, backend removal, release pipeline, and
  eval harness are complete on `main` at `221a1a59`. Do not re-litigate them.
- **Docs now describe the tree:** the Phase-6 sweep reconciled `DECISIONS.md` §E/§F,
  `TESTING.md` §2/§6 and `KNOWN-ISSUES.md`, swept the user guide, and fixed and dispositioned
  the code-review findings. Trust the code, then these docs.
- **Latent routing is the biggest correctness gap:** `ModelRoutingPolicy` defaults to `Off`,
  `SamplingClient::route_turn` has no caller outside its own module, and every shell construction
  site passes `model_routing: Default::default()`. `/model` and `/effort` are the only working
  routing today, so the Flash-vs-Pro cost control measured in `docs/TUNING.md` cannot be turned
  on and is not documented as a user setting.
- **Distribution is proven but `v0.1.0` is unpublished:** `rc5` remains the released lineage
  (Linux only). The `v0.1.0-proof1`/`proof2` prereleases carry Linux x86_64/aarch64 and both
  macOS tarballs, a GHCR image pulled by digest and run, `install.sh`, `install.ps1` and the
  Homebrew formula; no `:latest` and no `v0.1.0` release. `v0.1.0-proof1` is retained by
  recorded deviation as the only macOS artifact (`docs/evidence/04-distribution-proof/`).
- **Test reality:** the frozen-tree gate is green and count-asserted — `results=310 ==
  binaries=221 + doctests=89`, plus the `config-docs` step — recorded by the pre-freeze gate in
  Phase 6. The earlier 31,939-test run and its two host-only bwrap failures are superseded.
- **Toolchain:** Rust 1.94.0 pinned in `rust-toolchain.toml`. `protoc` on PATH. `strace` absent,
  so runtime egress is measured with the `LD_PRELOAD` logger in `scripts/egress-check.sh`.
- **Unexercised surfaces:** the interactive TUI has had one human acceptance session
  (`docs/acceptance-2026-11-26.md`); Windows remains unexercised on real hardware (WIN-03/05/06
  need a Windows tester); `brew install` was not run on this Linux host; the image's sandbox
  clause is unmet because it ships no bwrap (REL-05 partial).
- **Author's environment:** Linux x86_64, one shared `CARGO_TARGET_DIR`, 150 GB disk floor
  enforced by `scripts/disk-guard.sh`.

## Constraints

- **Toolchain:** Rust 1.94.0, do not bump. `cargo fmt --all --check` clean; clippy at 0 errors
  (16 pre-existing warnings are tolerated).
- **Egress invariants (D6/D10/D13):** the only outbound destinations are the configured model
  provider and user-configured MCP servers. `scripts/check-egress.sh --strict` must stay exit 0
  and `scripts/key-leak-check.sh` green. A change that adds a destination is stop-and-ask.
- **Secrets:** API keys never reach logs, saved sessions, panic text, artifacts, or commits.
- **Branding (D1/D2):** user-visible strings resolve through `xai-grok-brand` constants;
  `branding_surface` integration test gates the surface.
- **Prompt templates:** XOR-obfuscated into `src/prompt/prompt_encrypted.rs`; after any template
  edit run `python3 scripts/encrypt_templates.py` or the process aborts on invalid UTF-8.
- **Disk:** `.cargo/config.toml` keeps `incremental = false`; dev/test debug is
  `line-tables-only` with `debug = false` for dependencies. One shared cargo target dir.
- **Deliberate deletions stay deleted:** Phase-1 stub paths are absent from the tree. Comments
  and log-filter names are leftovers, not live network.
- **Copyright:** `LICENSE`, `NOTICE`, `THIRD-PARTY-NOTICES`, `third_party/NOTICE` must ship in
  every tarball. Upstream attribution and non-affiliation statements stay in the README.

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Phase 1 commits land on `main`; freeze cuts branch `deepseek` + tag `deepseek-v0.1-snapshot` from its tip | One linear history to prove; no divergence between what is tested and what is frozen | Superseded — the author chose branch `deepseek-build` + the new non-triggering marker `deepseek-build-freeze-2026-11-27`; `deepseek-v0.1-snapshot` was left untouched and recorded superseded |
| Routing override = status line shows the routed model per turn; `/model` or `/effort` pins the session and routing never overrides a pin | Cost control must be visible and reversible; a silent router would undermine trust | — Pending |
| `route_turn` is wired from the session sampler path rather than deleted | Measured Flash-vs-Pro savings in `docs/TUNING.md` are only realizable if the turn loop calls it | Superseded — routing was cut from this milestone and belongs to open-build |
| Sandbox stays on by default; runtime-socket denies are materialized only where the parent is traversable | Keeps the stronger default and the fail-closed invariant while removing a host-dependent startup failure | ✓ Phase 1 — `0bf46c84`, `deny_paths_e2e` 14/0/1 unmodified |
| "Clean" full workspace run means zero failures on the author's host | A documented-but-red suite cannot support a trustworthy freeze | ✓ Phase 1 — counted gate green (31,913/0/386 + 6,201/0/4); any determinism claim now needs an artifact-backed repetition (35 runs), not a lucky sample |
| macOS ships both arches in v0.1.0 | The timeout is a pipeline defect to fix, not a platform to abandon | ✓ Phases 3/4 — both macOS tarballs built inside the budget and are on the `v0.1.0-proof1`/`proof2` prereleases |
| Manifests bump to `0.1.0` and `release.yml` learns the DeepSeek tag shape in Phase 1 | The author's publish becomes a rerun, not a code change | ✓ Phase 3 — workspace version `0.1.0`, both version paths asserted, tag shape proven |
| Evidence per loop item = automated test where feasible + committed scripted session transcript | A freeze is only defensible if each claim has an artifact | ✓ Phases 1/2/4 — `docs/evidence/` items sealed and re-validated |
| Phase 2 (open-build) branches from the freeze tag and is not planned in this roadmap | Keeps Phase 1 shippable; provider abstraction is a different product decision | Superseded — `open-build` is a branch cut from `main` at the freeze commit, not a later phase in this milestone |
| Publish tag is `v0.1.0`; no `deepseek-*` trigger support is added | Today's `v*` trigger already handles it, so the release workflow needs no tag-shape surgery and a snapshot can never be classified stable | — Pending |
| The pre-existing `deepseek-v0.1-snapshot` tag at `4b305bd0` is superseded in docs, not moved or deleted | Moving a published ref is destructive and rewrites history other clones may hold; the marker's job can be done by a new non-triggering name | ✓ Phase 6 — recorded superseded; both refs still at `4b305bd0` |
| Routing is cut from this milestone entirely | Routing generalizes across providers, so designing it now would mean designing it twice; it is the first item after the freeze, inside open-build | — Pending |
| `deepseek-flash` becomes the default model | 4.6× cheaper and 25% faster at equal measured pass rate; the author accepted that the 21-task set is at ceiling and therefore cannot prove sufficiency, so the caveat and the revert path are documented | ✓ Phase 1 — `6d3cfcb9`; resolver + docs verified |
| Evidence is an asciinema cast plus `report.json` under `docs/evidence/`, paths normalized | The pty harness already produces both; a cast alone has no machine-checkable assertions | ✓ Phase 1 — four items (ipv6, test-gate, cost-estimate, determinism); convention documented and re-runnable |
| Determinism claims require an artifact-backed repetition, never a single green sample | The Phase-1 verifier falsified a reported 5-run "no rotation" with 2 failures in 35 runs; a flake claim is only honest with a committed projection log and a real repetition | ✓ Phase 1 — bounded 5 s/20 ms death poll + 35/35 repetition item `ad4d5e8a` |
| No `ci.yml` in this milestone | The gate is a green run on the author's host, which needs no CI; a test workflow is new scope | — Pending |
| The container keeps the sandbox on, with documented run flags | The image is the artifact most likely to be tried first; shipping it sandbox-off would weaken the default where it is hardest to verify | ✓ Phase 4 — image proven with the sandbox flags; the image ships no bwrap (REL-05 partial, recorded) |
| The Phase-2 live proof uses the author's existing `DEEPSEEK_API_KEY`, treated as compromised-by-policy | No new credential surface; the key is rotated after the run and no key material reaches any committed artifact | ✓ Phase 2 — PROOF-01/02/03 sealed; dated revocation attestation |
| Keep the `v0.1.0-proof1` prerelease and its GHCR tags instead of executing the roadmap's cleanup step | It is the milestone's only macOS artifact; deleting it would make the claimed macOS proof unverifiable | ✓ Phase 4 — named deviation `DEVIATION-keep-prerelease.md`; `:latest` absent, `v0.1.0` unpublished |
| Windows is a named supported tier: builds, installs and runs, with the sandbox refusing every profile but `off` | A supported platform must mean something on all three; a silent sandbox no-op would be a false claim | ✓ Phase 5 — zip on `v0.1.0-proof2`, `install.ps1` authored; WIN-03/05/06 deferred to a Windows tester |
| A human acceptance session gates the freeze | Automated checks cannot tell whether the TUI is pleasant or whether a real repo round-trips cleanly; the author's 20–30 minute session on a repo clone is the only evidence for that | ✓ Phase 6 — signed in `docs/acceptance-2026-11-26.md` before any freeze ref existed |
| The ~435 internal `GROK_*` names are explicitly out of scope | Recorded as a decision so no phase treats them as leftover work; the rename belongs to open-build | — Pending |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check — still the right priority?
3. Audit Out of Scope — reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-12-11 after starting v0.2.0 Open Build*
