# Phase 12: Evaluation Foundation + Model-Adaptive Super-Harness — Research

**Researched:** 2026-12-15
**Domain:** Rust workspace (sampler/prompt/cache/tool-policy) + Python eval harness (`scripts/evals/`)
**Confidence:** HIGH for current-state codebase facts (all read this session); MEDIUM for forward-looking integration with Phases 9–11 (not yet built)

> No `12-CONTEXT.md` exists in `.planning/phases/12-evaluation-foundation-model-adaptive-super-harness/` — no locked user decisions to copy. The only pre-phase artifact is `12-EVAL-UPGRADE-NOTES.md`, which is folded in below.

<phase_requirements>
## Phase Requirements

| ID | Description (abridged from `.planning/REQUIREMENTS.md:131-150`) | Research Support |
|----|-------------|------------------|
| QUAL-01 | L2 (12–20) / L3 (8–12) / L4 (6–10) tasks; process metrics; trajectory capture; paired CIs; five-run re-baseline; held-out set | **Largely DELIVERED offline** — see Current-State §1. Counts: L2=14, L3=10, L4=8, held-out=7. What remains: real-model arms, five-run baselines, held-out report |
| ADAPT-02 | Shared core + per-family prompt block; drop 128-token claim; volatile facts late; no cross-provider naming; re-encrypt | Current-State §2; the split mechanism does not exist yet — `model_family` is not a template placeholder |
| ADAPT-03 | Per-family request lowering; Anthropic omits unsupported sampling params, adaptive thinking + `output_config.effort`; OpenAI `reasoning.effort`/`max_output_tokens`; DeepSeek `thinking`/`reasoning_content`; forced tool choice downgraded with **one warning per model** | Current-State §3; Messages lowering exists but **always forwards `temperature`/`top_p`**; downgrade is **silent** (no warning anywhere) |
| ADAPT-04 | Stable tool array + system instruction, append-only messages; ≤4 Anthropic `cache_control` breakpoints at stable boundaries; byte-stable prefix for DeepSeek/OpenAI; `prompt_cache_key` only where forwarded | Current-State §4; Messages breakpoints **already implemented** (3 used, 4th deliberately free); `prompt_cache_key` honesty test exists; **tool manifest can swap mid-session** |
| ADAPT-05 | Cache-warmth oracle; never mutate a warm prefix middle; clearing/pruning only cold or at compaction boundary; cache hit ratio visible | Current-State §4; **the pruner in `xai-chat-state` violates this today** — it mutates mid-prefix at >50% utilization regardless of warmth |
| ADAPT-06 | Per-family tool policy: edit format, parallel-call guidance, description verbosity, lean descriptions for small-context; manifest never swaps mid-session | Current-State §5; three edit-format toolsets already ship (`grok-build`/hashline/`codex`); selection is per-agent, not per-family |
| ADAPT-08 | Per-family timeouts/retry classification: long chunk timeout for DeepSeek, `retry-after` capped, cert failures never retried, separate unreachable-host budget, ≤1 capability-correction retry | Current-State §6; classification exists but is family-blind; idle timeout is **fatal, not retried**; no capability-correction retry exists |
</phase_requirements>

## Summary

Phase 12 has two halves with very different maturity. **The eval-suite half (QUAL-01) is ~90% built and offline-validated**: `12-EVAL-UPGRADE-NOTES.md` records a delivered first tranche — 32 new tiered tasks (53 total), process metrics, trajectory capture, paired bootstrap/McNemar stats with a five-run gate, held-out splits, and both-ways fixture validation — all passing offline (`19 tests OK`, `32/32 valid`, `21/21 valid`). What has **never run** is any real-model arm on the new tiers: no L2/L3/L4 baseline numbers exist. The remaining QUAL-01 work is execution, not construction (plus a live-binary end-to-end confirmation, since the metrics path was only exercised against a fake binary).

**The model-adaptive half (ADAPT-02..06, ADAPT-08) is real code work in the product crates**, and it lands on top of Phases 9–11 (provider registry, capability table, routing), none of which are built yet. The good news: Phase 7 already restored all three backends with per-backend lowering in `xai-grok-sampling-types/src/conversation/{chat_completions,messages,responses}.rs`, and several ADAPT-04 behaviors already exist (Anthropic cache breakpoints with a deliberately-free 4th slot; `prompt_cache_key` forwarded only on Responses, pinned by a wire-honesty test). The gaps are: per-family prompt blocks (no mechanism exists), sampling-parameter omission on Messages, a tool-choice-downgrade warning, cache-warmth-aware pruning, per-family tool policy, and per-family retry/timeout classification.

**Primary recommendation:** plan Phase 12 as (A) a small "run the suite" plan that produces the five-run L2/L3 baselines and the held-out report **first** — measurement before adaptation, per the phase goal; (B) code plans for ADAPT-02/03/04+05/06+08 that consume the Phase 10 capability table; (C) a final matrix-measurement plan that re-runs arms one variable at a time and records every arm (including failures) in `docs/TUNING.md`. Do not start (B) before Phase 10's capability schema exists — the requirement text says "unless the capability accepts them" / "per capability", which presumes ADAPT-01.

## Current-State Map (exact paths + symbols)

### 1. Eval harness — `scripts/evals/` (Python 3, no deps beyond stdlib)

| File | Lines | Role |
|------|-------|------|
| `harness.py` | 1149 | Runner. Task JSON → fresh scratch repo + fresh `HOME`/`OPEN_BUILD_HOME` → headless binary → checks → one JSONL record per run |
| `stats.py` | 340 | Paired arm comparison on `(task, run)`: paired-bootstrap 95% CI, win/loss/tie, exact two-sided McNemar; `--five-run` exits 2 unless every task has N paired runs; `--split tune|heldout|all` |
| `validate.py` | 186 | Both-ways fixture validation: pristine fails, embedded `reference` passes, stored `trap_fix` still fails (`[trap-ok]`/`[TRAP-BAD]`) |
| `test_harness.py` | 362 | 19 offline self-tests (tier counts, L3 shape, L4 traps, held-out markers, metric parsing, bootstrap/McNemar math, additive schema compat) |
| `report.py` | 224 | Aggregate/comparison tables; `--process` adds the process-metric table |
| `experiment.py` | 102 | One-arm wrapper; **warns when >1 dimension varies** (model/extra_args/config_file/system_prompt_file/rules_file) — the one-variable-per-arm discipline is already coded |
| `run-baseline.sh` | 71 | `RUNS=5 TIER=L2,L3 SPLIT=tune|heldout`; `BIN` default `target/release/open-build`; loops models `deepseek-v4-pro deepseek-flash`; `TIER` defaults to `L1` so the original E2 command is unchanged |
| `tasks/` | 53 JSON | 21 L1 (`py-*`, `sh-*`), 14 L2 (`rs-l2-*`), 10 L3 (`rs-l3-*`), 8 L4 (`rs-l4-trap-*`); 7 held-out |

**Task definition format** [VERIFIED: scripts/evals/harness.py:7-27 docstring, read this session]:
```
id, tier (L1|L2|L3|L4), split (tune|heldout), kind (feature|bugfix|refactor),
summary, prompt, files {path: content}, reference {path: fixed content},
trap_fix (L4 only), init_git, timeout_s, max_turns, fails_before,
checks [ {type: command|file_contains|file_not_contains|file_matches|file_absent|file_exists, ...} ]
```

**Binary invocation** [VERIFIED: scripts/evals/harness.py:807-819]:
```python
cmd = [bin, "--always-approve", "--no-plan", "--no-subagents", "--disable-web-search",
       "--max-turns", str(task.get("max_turns", 15)), "-m", model,
       "--output-format", "json", *extra_args, "-p", task["prompt"]]
```
Env: `HOME` and `OPEN_BUILD_HOME` point at the per-run scratch home; `OPEN_BUILD_CONFIG*` and legacy `DEEPSEEK_BUILD_*` overlays are scrubbed [VERIFIED: harness.py:790-805]. `--config-file` TOML is copied into the scratch home; `--base-url` appends `[model.<model>] base_url = "..."` [VERIFIED: harness.py:783-788] — this is the hook a mock/gateway arm would use.

**Process metrics** [VERIFIED: harness.py:42-49, 96-113]: derived from `$OPEN_BUILD_HOME/sessions/**/updates.jsonl` plus per-turn working-tree snapshots (watcher thread, excludes `target/`+`.git/`): `turns, tool_calls, tool_errors, tool_errors_by_tool, edit_calls, edit_failures, edit_retries, first_try_edit_success_rate, tests_run, verification_commands, verification_coverage, compactions, turns_to_first_correct_patch, turns_after_first_correct_patch, self_undo, diff_lines_added/removed, files_touched, gold_files_touched, trajectory_path, trajectory_lines`. Edit-tool classification is a frozenset `EDIT_TOOLS = {"search_replace","edit","hashline_edit","apply_patch","write","write_file","edit_file","replace","str_replace"}`; verification detection is `VERIFY_PATTERN` (cargo test/check/clippy/build, pytest, npm test, go test, make test, tsc, mypy, ruff) — both already cover the alternate edit formats the matrix will swap in.

**Trajectory capture**: raw ACP session-update stream, one JSON object per line, to `results/trajectories/` unless `--no-trajectory` [VERIFIED: harness.py:51-54].

**NOT RUN (honest, from `12-EVAL-UPGRADE-NOTES.md:123-136`)**: real-model arms on any tier; live-binary end-to-end (metrics path was exercised with a fake binary writing the real session-update shape); five-run baseline and held-out report; L4 false-done rate on a real model.

### 2. `docs/TUNING.md` — E2/E3 results and the at-ceiling caveat

- E2 baseline (2026-10-08, 21 tasks × 3 runs, both models 63/63): Pro `$0.00702`/task, Flash `$0.00154`/task, ~97% cache hit [VERIFIED: docs/TUNING.md:19-25].
- E3a short prompt **+6% cost rejected**; E3b `apply_patch` **+5% rejected**; E3c `--effort low` **−9% kept as a lever, not default**; `--effort none` −12% floor; E3d verify-loop rules **+7% rejected** [VERIFIED: docs/TUNING.md:177-183].
- **At-ceiling caveat, verbatim** [VERIFIED: docs/TUNING.md:189-190]: "The task set is at ceiling (100% for every arm), so these results measure cost at fixed correctness; a harder task set is needed to tune for pass rate." Also `docs/TUNING.md:43-45`: the 21-task set "cannot prove Flash is sufficient for hard work... Read the default as a cost decision, not a correctness claim."
- E3c Experiment 3 explicitly names the Phase 12 dependency [VERIFIED: docs/TUNING.md:143-150]: escalation "needs a task class where Flash fails and Pro succeeds... A follow-up needs harder tasks (multi-file, long-horizon) to locate the boundary."
- Convention the phase must keep: "Each entry: date, hypothesis, the single variable changed, command, results, and the measured delta vs baseline. **Keep failures.**" [VERIFIED: docs/TUNING.md:58-60].

### 3. Prompt templates + XOR pipeline

- Templates: `crates/codegen/xai-grok-agent/templates/{prompt.md (133 ln), apply_patch_prompt.md (283 ln), subagent_prompt.md (90 ln)}`.
- Pipeline: `scripts/encrypt_templates.py` (SEEDS `[0x5A, 0x7B, 0x3D]`, one const per file: `BASE_PROMPT_ENC`, `CODEX_PROMPT_ENC`, `SUBAGENT_PROMPT_ENC`) → `crates/codegen/xai-grok-agent/src/prompt/prompt_encrypted.rs`; staleness pinned by `test_encrypted_templates_not_stale` [VERIFIED: src/prompt/template.rs:71-98]. **Adding a per-family block file means touching the `TEMPLATE_FILES`/`CONSTS`/`SEEDS` lists in the encrypt script and the test.**
- Rendering: MiniJinja with `${{ var }}` / `${%- if %}` delimiters via `TemplateRenderer::render_with_extra` (in `xai-grok-tools`); placeholders come from `PromptContext::placeholders()` [VERIFIED: src/prompt/context.rs:233-250]. **`model_family` is NOT among the placeholders today** (`memory_*`, `role_instructions`, `persona_instructions`, `os_name`, `shell_path`, `working_directory`, `current_date`, `is_non_interactive`, `system_prompt_label`, `include_browser_verification`, `scratch_dir`). Template override is `TemplateOverride::{None, Codex, Custom(String)}` [VERIFIED: context.rs:16-24]; there is no per-family override variant.
- `<deepseek_model>` block: `templates/prompt.md:121-133`. **The unverified 128-token claim, verbatim** [VERIFIED: prompt.md:124]: "DeepSeek caches shared prompt prefixes at 128-token granularity for a large discount." ADAPT-02 says drop it (DeepSeek's public docs do not state a fixed granularity; keep the behavioral guidance — stable prefix, append-only, no tool reordering — without the number).
- The block also hardcodes provider identity into the shared core: "You run on DeepSeek V4 through the Chat Completions API" [VERIFIED: prompt.md:122] and the opening line "You are ${{ system_prompt_label }}, a DeepSeek-powered coding agent" [VERIFIED: prompt.md:1]. For "no family block names another provider" + a true shared core, the identity line must become family-conditional or generic.
- **Volatile facts placement today:**
  - Main session: `<user_info>` (OS/shell/workspace/`Today's date:`) is a **user-role preamble**, not system — `construct_user_message_minimal` [VERIFIED: xai-grok-shell/src/session/user_message.rs:27-55, `USER_INFO_DATE_MARKER: &str = "Today's date:"`]. Date-rollover is handled by a `<system-reminder>` and "The cached `<user_info>` prefix keeps its startup date to preserve the prompt cache" [VERIFIED: acp_session_impl/reminders.rs:508]. This is already the cache-friendly pattern.
  - **Subagent template violates it**: `<user_info>` with `Current Date: ${{ current_date }}` sits in the *system* prompt [VERIFIED: templates/subagent_prompt.md:68-73]. ADAPT-02's "volatile date/cwd facts are delivered late, not in the cached system prefix" targets this (and any family-block temptation to embed dates).
- Guard rails that constrain any prompt edit: every `${{ tools.by_kind.X }}` must be inside a matching `${%- if tools.by_kind.X %}` (`test_template_vars_are_always_guarded`, static scanner) [VERIFIED: template.rs:553-649]; rendered base prompt must stay under `PROMPT_SIZE_SOFT_CEILING_BYTES: usize = 16384` [VERIFIED: template.rs:530]; deterministic-render and combination-sweep tests; templates must never contain the literal `memory-context` tag [VERIFIED: template.rs:100-114]. A per-family block mechanism must keep all of these green (the scanner runs on decrypted template text, so a new conditional family block is automatically covered **if** it lives inside `prompt.md`; a new separate template file needs adding to the test list).

### 4. Per-family request lowering (all three backends, post-Phase-7)

Single neutral request type: `ConversationRequest` [VERIFIED: xai-grok-sampling-types/src/conversation.rs:635-677] with `reasoning_effort`, `tool_choice`, `temperature`, `top_p`, `max_output_tokens`, `json_schema`, `prompt_cache_key`, `length_policy`, etc. Lowering lives in `xai-grok-sampling-types/src/conversation/`:

| Backend | File / entry point | Thinking & effort | Sampling params | tool_choice | Cache key |
|---|---|---|---|---|---|
| Chat (DeepSeek) | `chat_completions.rs:326` `impl From<ConversationRequest> for ChatCompletionRequest` | `thinking = req.reasoning_effort.map(None→disabled, _→enabled)`; unset = server default (enabled) [349-355]; `reasoning_content` backfill via `ensure_reasoning_content_for_tool_calls(.., true)` when tools present, placeholder `"(reasoning content omitted)"` [233-262] | `temperature`/`top_p` forwarded | Required/Function **silently downgraded to auto when thinking enabled** [360-370] | none on wire |
| Messages (Anthropic) | `messages.rs:75` `build_messages_request` | `effort.to_messages_api()` — `None|Minimal → None` (no thinking) [types.rs:802-807]; when effort maps: `ThinkingConfig::Adaptive { display: Some(Summarized) }` + `OutputConfig { effort, format }` [messages.rs:346-356]; thinking-block replay gated on `thinking_enabled`, foreign/unsigned reasoning dropped [272-292] | **`temperature: req.temperature, top_p: req.top_p` always forwarded; `top_k: None`** [365-367] — ADAPT-03 gap | Required/Function → Auto when thinking active [328-335], silent | n/a (breakpoints instead) |
| Responses (OpenAI) | `responses.rs:104` `impl From<&ConversationRequest> for rs::CreateResponse` | `reasoning: Some(rs::Reasoning { effort: e.to_responses_api(), summary })` [154-157]; `max_output_tokens` [142]; opaque reasoning items replayed verbatim, cross-provider opaque items skipped [217-237] | temperature/top_p forwarded | passed through (no downgrade) | `prompt_cache_key: req.prompt_cache_key.or_else(x_grok_conv_id)` [149-152] |

- `ApiBackend` enum, verbatim: `ChatCompletions` (default), `Responses`, `Messages` [VERIFIED: sampling-types/src/types.rs:1146-1156]. **No Gemini variant — confirmed; Gemini must ride an OpenAI-compatible gateway as ChatCompletions or Responses with a custom `base_url`.**
- `forwards_prompt_cache_key()`: `matches!(self, Self::Responses)` [VERIFIED: types.rs:1168-1170], pinned by test `prompt_cache_key_reaches_the_wire_only_where_the_backend_claims` [VERIFIED: conversation.rs:2350-2391].
- Main-path request assembly sets `prompt_cache_key: None` [VERIFIED: xai-chat-state/src/actor/request_builder.rs:98]; Responses still gets a sticky key via the `x_grok_conv_id` fallback. Side calls set `prompt_cache_key: Some(session_id)` only when `backend.forwards_prompt_cache_key()` [VERIFIED: xai-grok-shell/src/session/acp_session_impl/side_call.rs:61,111,129].
- **Golden-request test locations (where new goldens go):**
  - Conversion-level: `xai-grok-sampling-types/src/conversation/{chat_completions_tests.rs, messages_tests.rs, responses_tests.rs}` — e.g. `required_tool_choice_downgraded_to_auto_in_thinking_mode` (chat_completions_tests.rs:334), `forced_tool_choice_downgrades_when_thinking_active` (messages_tests.rs:549), `test_responses_request_carries_reasoning_effort_nested` (responses_tests.rs:951), cross-API regression suites `test_btw_cross_api_*_no_regressions` in all three.
  - Wire-level (wiremock + raw SSE fixtures, "bytes as the provider documents them, never serialized from Rust structs"): `xai-grok-sampler/tests/{chat_completions_wire.rs, messages_wire.rs, responses_wire.rs}` with fixtures under `tests/fixtures/{messages,responses}/` [VERIFIED: messages_wire.rs:1-33 header].
- **The one-warning-per-model requirement has no current implementation.** The downgrades are pure functions in `sampling-types` with no logging; grep for a downgrade warning finds nothing. The warning must be emitted by a caller that knows the model (sampler actor or session layer) and deduped per model id — a `OncePerModel`-style latch. `[ASSUMED]` placement: the sampler actor sees both the request's `tool_choice` and the served model, making it the natural emission point; the planner should confirm against where Phase 10 puts capability resolution.
- **Sampling-parameter 400s**: Anthropic rejects `temperature` when extended thinking is enabled — Messages lowering forwards it unconditionally today [VERIFIED: messages.rs:365-366]. This is both an ADAPT-03 gap and the concrete "sampling-parameter 400" pitfall. Precedent for schema-driven 400 avoidance already exists: `mcp_file_forms_hidden_for()` hides `oneOf`-rooted tool schemas from Messages because "the Anthropic Messages API rejects the schema's root-level union (oneOf) with HTTP 400" [VERIFIED: xai-grok-sampler/src/.../sampler_turn.rs:306-310].

### 5. Cache layout (ADAPT-04/05 current state)

- **Anthropic breakpoints: DONE.** `apply_cache_breakpoints` marks (1) last system block, (2) the tip (last markable block, scanning back past `Thinking` which "the API rejects a breakpoint on"), (3) the user message before the previous assistant turn; verbatim design comment [VERIFIED: sampling-types/src/conversation/messages.rs:36-38]: "The fourth slot stays free: a gateway that turns on automatic caching takes it, and five is rejected outright." Tests: `test_messages_request_previous_tip_skips_a_trailing_user_run`, `..._cache_breakpoint_marks_an_image_tip`, `..._cache_breakpoint_skips_thinking` [messages_tests.rs:138-261].
- **Prefix stability: instrumented.** `xai-chat-state/src/actor/tests.rs:4708+` — "KV-cache prefix stability through `build_conversation_request` (prune, memory, images, restore)... Prefix stability within a compaction epoch is what keeps the inference prefix cache hitting"; helper `assert_prefix_stable_pair` asserts request N's serialized messages are a byte-stable prefix of N+1's.
- **Warm-prefix mutation today (ADAPT-05 gap):** `prune_items_for_turn_request` runs whenever `total_tokens > context_window/2` (`should_prune`) and hard-clears tool results older than `hard_clear_age_turns` / soft-trims large ones [VERIFIED: xai-chat-state/src/actor/request_builder.rs:107-177, `HARD_CLEAR_PLACEHOLDER = "[Tool result omitted — too old]"`]. This mutates the middle of the prefix with no warmth consultation — exactly what ADAPT-05 forbids ("runs only when cold or at a compaction boundary"). No warmth oracle exists anywhere (`grep warmth|cache_warm` → nothing).
- **Tool-manifest mid-session swap (ADAPT-04/06 gap):** `prepare_tool_definitions_timed` runs **every turn**: waits for MCP init (bounded), rebuilds defs from the bridge, then `filter_cursor_tools_by_plan_mode` [VERIFIED: xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:312-446]. A late-ready MCP server, a plan-mode toggle, or a backend-search toggle (`turn_base_tool_specs` filters `web_search` when backend search is active [351-358]) changes the tool array mid-session → full prefix invalidation on every provider. Model switch also rewrites the prompt (`model_switch.rs`; "The two models declare differing `model_family`s, so a lossy compaction runs at switch end" [VERIFIED: session/commands.rs:357]).
- Cache-hit visibility (ADAPT-05 tail): `TokenUsage.cached_tokens` exists [VERIFIED: sampling-types/src/types.rs:554]; status-line pricing already models cache-hit vs cache-miss rates [VERIFIED: xai-grok-status-line/src/pricing.rs:69]; the eval harness records `cache_read_input_tokens` per run [VERIFIED: stats.py:47-52]. `/usage` modal: `xai-grok-pager/src/views/usage_modal.rs`.

### 6. Harness matrix variables — where each lives in product code

| Variable | Implementation today | Arm mechanism |
|---|---|---|
| **Edit format** | Three shipped toolsets: `grok-build` (search_replace), hashline swap (`GrokBuild:read_file→GrokBuildHashline:hashline_read`, `edit→hashline_edit`, `grep→hashline_grep` [VERIFIED: xai-grok-agent/src/config.rs:1357-1369]), `codex` (apply_patch, prompt template `apply_patch_prompt.md`). Presets: `("grok-build", "grok-build-concise", "grok-build-plan", "codex", "explore", "plan", "grok-computer")` [VERIFIED: config.rs:189-197] | `--extra-args "--agent codex"` (E3b precedent). Caveat from E3b: `--agent` is a **whole-agent swap** that also changes tool descriptions — for one-variable-per-arm the planner should prefer a config that swaps only the edit tool, or accept and document the coupling |
| **Thinking policy** | `ReasoningEffort` (None/…/Max) → per-backend lowering (§4); per-model menu `reasoning_efforts` in `ModelInfo` + `default_models.json` (deepseek-v4-pro default `high`, flash default `low`) | `--extra-args "--effort low|none"` (E3c precedent) |
| **Tool descriptions** | `grok-build-concise` toolset; `ModelInfo.use_concise` (compact prompt + concise output + reduced toolset) [VERIFIED: shell/src/agent/config.rs:3382-3383] | `--extra-args "--agent grok-build-concise"` (E3a secondary probe; was worse — fresh input 8859 vs 1596) |
| **Compaction** | `xai-grok-compaction` crate (`code_compaction`, `inter_compaction`, `intra_compaction`, `select.rs::select_turns_to_compact`); per-model `auto_compact_threshold_percent`, `compaction_at_tokens`, `compactions_remaining` [VERIFIED: config.rs:3376-3419] | `--config-file` TOML into scratch home |
| **Prompt** | `--system-prompt-file` → `--system-prompt-override`; `--rules-file` → `--rules` [VERIFIED: harness.py:845-856, 1002-1005] | E3a/E3d precedent |

Timeouts/retries per family (ADAPT-08): `classify_error` in `xai-grok-sampler/src/retry.rs:95-163` (auth/encrypted-content → session; payload-too-large/image → strip+retry; rate-limit → capped by `min(max_retries, rate_limit_threshold)` with `retry_after` honored; retryable → first attempt rebuilds client); `retry_after_or_backoff` caps at `MAX_RETRY_BACKOFF` [retry.rs:66-71]; per-chunk idle timeout `SamplerConfig.idle_timeout_secs` default `DEFAULT_IDLE_TIMEOUT_SECS: u64 = 300` [VERIFIED: actor/request_task.rs:41,88-92], configurable per model via `ModelInfo.inference_idle_timeout_secs` [config.rs:3387-3388]; **idle timeout is classified fatal, not retryable** (tests `classify_idle_timeout_is_fatal`, `idle_timeout_classified_as_idle_timeout_and_not_retryable`). No family dimension, no certificate-failure rule, no capability-correction retry exist yet.

### 7. Phase 10/11 assumptions (dependency reality check)

- ROADMAP: Phase 12 "Depends on: Phase 7, Phase 9, Phase 10, Phase 11" [VERIFIED: ROADMAP.md:140]. Status: Phase 7 **Complete 2026-12-14**; Phase 8 in progress (STATE.md: plans 9/15, 08-05 Task 3 gate running); Phases 9–11 **not started** (Phase 9 has plans 09-01..05 written; 10/11 have no phase dirs).
- The capability table (ADAPT-01, Phase 10) is what ADAPT-03/06 key off ("unless the capability accepts them", "downgraded per capability", "preferred edit format for content-anchored families"). **Nothing named capability/family exists in `xai-grok-models`** — grep confirms zero hits. Today's nearest surface is `ModelInfo.model_family: Option<String>` ("deepseek" for all three catalog entries) [VERIFIED: shell/src/agent/config.rs:3348-3350; crates/codegen/xai-grok-models/default_models.json:10,56,106] plus the per-backend facts scattered in §4.
- Routing off by default: `ModelRoutingPolicy::Off` is `#[default]` [VERIFIED: xai-grok-sampler/src/model_routing.rs:22-34]; the harness never sets `model_routing`, and E3c confirms "`model_routing` defaults to `off`" [TUNING.md:123-124]. **Evals therefore measure the pinned model automatically**; Phase 11 must keep `off` the default (its SC1 says so) for this to stay true. `[ASSUMED]` Phase 11 lands before 12 per execution order 7→…→11→12 [ROADMAP.md:180].
- Phase 9 gives per-provider `base_url`/credentials; the harness's `--base-url` config injection (`[model.<model>] base_url`) must keep working through the Phase 9 precedence merge (explicit `[model.<id>]` wins) — that is the eval path for gateway-fronted non-DeepSeek families (e.g. Gemini via an OpenAI-compatible gateway, per the pitfall list; **no native Gemini backend this milestone** — confirmed by the 3-variant `ApiBackend`).

## Integration Points (where Phase 12 code plugs in)

1. **`PromptContext` → placeholders → template** (`xai-grok-agent/src/prompt/context.rs:233-299`): add family selection (new placeholder e.g. `model_family`, sourced from `ModelInfo.model_family` through the session's model config) and a conditional `<model_family>` block structure inside `prompt.md`, or a new per-family template file registered in `encrypt_templates.py`. Re-encrypt + `test_encrypted_templates_not_stale`.
2. **Lowering functions** (`xai-grok-sampling-types/src/conversation/{chat_completions,messages,responses}.rs`): capability-gated sampling-param omission (Messages), any DeepSeek/OpenAI parameter policies from the Phase 10 table. Golden tests extend the existing `*_tests.rs` + `xai-grok-sampler/tests/*_wire.rs` pattern.
3. **Downgrade warning**: emission point with model identity — sampler actor (`xai-grok-sampler/src/actor/`) or session layer; dedupe latch per model id.
4. **Pruning/warmth** (`xai-chat-state/src/actor/request_builder.rs:107-177` + `queries.rs` token accounting): warmth oracle input; gate `prune_conversation` on cold-or-compaction-boundary. Prefix-stability tests in `actor/tests.rs:4708+` are the regression net.
5. **Tool manifest stability** (`xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:312-446`): freeze-or-defer policy for MCP-late/plan-mode/backend-search manifest changes; per-family tool policy (ADAPT-06) selects toolset by capability family instead of by agent name alone.
6. **Retry/timeout classification** (`xai-grok-sampler/src/retry.rs`, `actor/request_task.rs:88-92`, `ModelInfo.inference_idle_timeout_secs`): family-keyed parameters from the capability table; new capability-correction retry class (≤1).
7. **Harness** (`scripts/evals/`): matrix runner over (family × variable-arm); `stats.py` already enforces pairing/five-run/held-out; `docs/TUNING.md` is the arm ledger.
8. **Config docs rule** (from `crates/codegen/xai-grok-shell/AGENTS.md`, binding): any new config key in `FEATURES`/registries requires a hand-edit to `crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md`; `config_docs` tests (`--features config-docs`) verify sync. Removed-flow keys go to `UNDOCUMENTED_REMOVED_FLOW_KEYS`.

## Recommended Approach per Success Criterion

**SC1 (suite runs L2/L3/L4 with metrics, trajectories, paired CIs, five-run re-baseline, held-out; both-ways validation passes).**
Construction is done; treat this as an *execution + gap-closure* plan:
1. Build the release binary (`cargo build --release -p xai-grok-pager-bin` → `target/release/open-build`; disk guard first — `scripts/disk-guard.sh`, shared `CARGO_TARGET_DIR`).
2. Live-binary smoke of the metrics/trajectory path on 1–2 L2 tasks (the fake-binary caveat in the notes: "a live session's persistence timing may differ").
3. `RUNS=5 TIER=L2,L3 scripts/evals/run-baseline.sh` per model → five-run re-baseline; then arms; held-out (`SPLIT=heldout`) only after tuning freezes.
4. Offline gates in CI-able form: `test_harness.py`, `validate.py --tier L1` and `--tier L2,L3,L4`, `harness.py --dry-run --split all` (53 tasks, 0 unexpected).
Budget reality: E2+E3 cost $2.74 for 442 L1 runs; L3 tasks carry 600–900 s budgets and 30–45 turns — a five-run L2+L3 baseline for two models is hours of wall time and a multiple of the L1 spend. `[ASSUMED]` exact cost unknown; planner should gate real-model runs behind a human checkpoint (spend approval), consistent with the live-smoke key rules in AGENTS.md §4.

**SC2 (shared core + per-family block; volatile facts late; no 128-token claim; no cross-provider naming; not stale).**
Split `prompt.md` into: shared core (identity via `${{ system_prompt_label }}`, dangerous_actions, work_policy, communication, formatting…) + `${%- if model_family == "deepseek" %}<deepseek_model>…${%- endif %}`-style blocks (plumbing `model_family` into `PromptContext::placeholders()`; today the *shared* first line says "a DeepSeek-powered coding agent" — that must move into the family block or become generic). Rewrite the prefix-cache paragraph without "128-token granularity". Move `Current Date:`/cwd out of `subagent_prompt.md`'s system `<user_info>` into a late (user-role) delivery, mirroring the main session's `Today's date:` preamble pattern. Add a lint-style test: no family block contains another provider's name (string scan over decrypted templates — cheap, deterministic, matches the existing "pin the deletion" test culture, e.g. `task_completion_discipline_block_is_not_rendered`). Re-run `python3 scripts/encrypt_templates.py`; `test_encrypted_templates_not_stale` + size-budget + guard tests green.

**SC3 (golden requests per family; downgrade with one warning per model).**
Add goldens as serialized-body assertions in the existing conversion-test files (pattern: `serde_json::to_value(&request)` + `json.pointer(...)` — see `none_tool_choice_maps_to_tool_choice_param_none`, messages_tests.rs:424-446) and wiremock body matchers in `xai-grok-sampler/tests/*_wire.rs`. Concretely: Messages omits `temperature`/`top_p`/`top_k` when the capability says so (fixes a real 400 class); Messages adaptive thinking + `output_config.effort` (already built — pin with goldens); Responses `reasoning.effort` + `max_output_tokens` (already built — pin); Chat `thinking` + `reasoning_content` backfill (already built — pin). Warning: emit at the layer that knows the served model, dedupe per model id (one warning per model per session/process — planner to fix the exact scope), message names the model, the requested choice, and the downgrade to auto.

**SC4 (cache layout discipline).**
Messages breakpoints: already ≤4 at stable boundaries — add the "never mid-session tool swap" invariant instead: (a) freeze the tool array for the session (or re-freeze only at compaction/model-switch boundaries, which already rewrite the prefix), (b) make late-MCP-ready either wait before turn 1 (the `Blocking` strategy path exists) or accept one documented invalidation, (c) keep plan-mode/backend-search filters from toggling the array mid-session without a visible note. `prompt_cache_key`: keep the Responses-only forwarding (pinned by the honesty test); if the capability table adds OpenAI-family gateways that forward it on Chat wire, extend `forwards_prompt_cache_key()` and its test together. Append-only + byte-stable prefix: keep the `xai-chat-state` prefix-stability suite green and **extend `serialize_via_public_api` beyond Chat-only** (its comment "The product is Chat Completions-only now" predates Phase 7 — stale; parameterize by backend).

**SC5 (matrix measured one variable per arm; timeouts/retries classified per family; TUNING.md records every arm).**
Use `experiment.py` (already warns on multi-dimension arms) with the arm mechanisms table in §6. Per family: DeepSeek (native), one Anthropic-compatible and one OpenAI-compatible target via gateway/config `[model.<id>]` + `api_backend`, no Gemini native. ADAPT-08 classification work lands in `retry.rs`/`request_task.rs` keyed by the capability table (long DeepSeek chunk timeout via `inference_idle_timeout_secs`; `retry-after` cap exists; add never-retry certificate failures; separate unreachable-host budget; ≤1 capability-correction retry — e.g. on a sampling-param 400, strip the offending param once and retry, then surface). Every arm — wins, losses, failures — gets a `docs/TUNING.md` entry with date, hypothesis, single variable, command, delta, verdict.

## Risks mapped to ROADMAP Phase-12 pitfalls

| Pitfall (ROADMAP.md:148) | Risk in this codebase | Mitigation |
|---|---|---|
| **At-ceiling caveat** | L1 arms re-run on new defaults would again prove nothing about sufficiency; temptation to cite E3 as evidence | All pass-rate claims only from L2–L4 five-run paired stats (`stats.py --five-run`); TUNING.md entries must state tier+split; keep the E2/E3 "cost-only" annotations intact |
| **128-token claim** | Lives at `prompt.md:124` today | Drop the number, keep the behavior (stable prefix / append-only / no reorder); pin with a template-lint test so it can't return |
| **Timestamps in the system prefix** | `subagent_prompt.md:68-73` has `Current Date:` in system; main session is already correct | Move subagent `<user_info>` volatile fields to late delivery; test that rendered system prompts contain no date/cwd |
| **Reordered tools** | Per-turn manifest rebuild (MCP readiness, plan-mode filter, backend-search filter) reorders/changes the array mid-session | Manifest-freeze policy (SC4); prefix-stability tests extended to tool array, not just messages |
| **Cache invalidation** | `prune_conversation` mutates mid-prefix at >50% utilization regardless of warmth; compaction/model-switch rewrite prefixes | Warmth oracle (ADAPT-05) gates pruning to cold/compaction boundaries; measure cache-hit delta per arm via `cache_read_input_tokens` |
| **Sampling-parameter 400s** | Messages forwards `temperature`/`top_p` even with thinking enabled; Anthropic 400s on that combination | Capability-gated omission (ADAPT-03) + wiremock golden that asserts absence, + ≤1 capability-correction retry as the safety net |
| **Version-sensitive model matrix** | Catalog ids `deepseek-v4-pro`/`deepseek-flash` and effort menus are embedded (`default_models.json`); provider-side model updates silently shift baselines | Record binary hash + config/prompt hashes per run (harness already does); date-stamp every TUNING.md arm; re-baseline (five runs) whenever the served model version changes |
| **No native Gemini backend** | `ApiBackend` has exactly 3 variants; anyone "adding Gemini" would widen egress and the wire matrix | Gemini only via OpenAI-compatible gateway config in evals; egress gate `scripts/check-egress.sh --strict` must stay exit 0; a new outbound destination is stop-and-ask (AGENTS.md §4) |

Additional risks:
- **Dependency slip**: ADAPT-03/06 text presumes the Phase 10 capability schema; if Phase 10's shape changes, the lowering/policy plans must be re-cut. Plan 12 code waves *after* Phase 10/11 verification, not in parallel.
- **Live-run cost/time**: five-run L2+L3 × models × arms is hours and non-trivial spend; needs a human spend checkpoint and the egress/key rules (`DEEPSEEK_API_KEY` from env only, never printed — harness already scrubs).
- **Flaky eval**: L3 tasks run full cargo suites inside 600–900 s budgets on a shared build lock (team rule: `flock -w 900 /tmp/team-build.lock`); harness runs tasks serially — keep it that way on 16 GB-class hosts.

## Contradictions between docs and code (trust the code)

1. `12-EVAL-UPGRADE-NOTES.md:47` says metrics derive from `$DEEPSEEK_BUILD_HOME/sessions/**/updates.jsonl`; the harness now reads `$OPEN_BUILD_HOME` and actively scrubs `DEEPSEEK_BUILD_*` env [VERIFIED: harness.py:52, 779-805]. The v0.2.0 rename codemod (2026-12-14) postdates the note.
2. Root `AGENTS.md` §0 still names the binary `deepseek-build`; the harness and `run-baseline.sh` default to `target/release/open-build` [VERIFIED: harness.py:85-86; run-baseline.sh:29]. Trust the code (`open-build`).
3. `xai-chat-state/src/actor/tests.rs` (prefix-stability helper) comments "The product is Chat Completions-only now" — stale since Phase 7 restored Messages/Responses [VERIFIED: ROADMAP.md:184 "7. Backend Restoration … Complete 2026-12-14"].
4. ROADMAP progress table says Phase 8 "Not started" while STATE.md/git log show 08-01..08-04 complete and 08-05 in progress — ROADMAP table is stale; STATE.md + git history win.
5. `12-EVAL-UPGRADE-NOTES.md:141` gives commands under `/home/cein_orourke/Projects/deepseek-build`; the repo root is `/home/cein_orourke/Projects/open-build`.

## Don't Hand-Roll

| Problem | Use instead |
|---|---|
| Paired statistics / CIs | `scripts/evals/stats.py` (bootstrap + McNemar already implemented and self-tested) |
| Fixture correctness | `validate.py` both-ways + `trap_fix` rejection (already covers all 53 tasks) |
| One-variable discipline | `experiment.py` multi-dimension warning |
| Wire-level goldens | wiremock + raw SSE fixture pattern in `xai-grok-sampler/tests/*_wire.rs` |
| Prompt staleness | `encrypt_templates.py` + `test_encrypted_templates_not_stale` (never hand-edit `prompt_encrypted.rs`) |
| Template rendering | MiniJinja `TemplateRenderer` with the `${{ }}`/`${%- %}` delimiters and the guard-scanner test — don't add a second templating mechanism for family blocks |

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|---|---|---|---|---|
| python3 | harness/stats/validate | ✓ | 3.14.10 | — |
| cargo/rustc | product-code plans, release binary | ✓ | 1.94.0 (pinned) | — |
| `target/release/open-build` | real-model arms | ✗ (not built in this checkout) | — | `cargo build --release -p xai-grok-pager-bin` after `scripts/disk-guard.sh` |
| `DEEPSEEK_API_KEY` (or `OPEN_BUILD_API_KEY`) | real-model arms | ✓ present in env (value not read) | — | offline gates only |
| Disk | workspace builds | ✓ 801 GB free | — | shared `CARGO_TARGET_DIR`; disk-guard ≥60 GB rule |
| Anthropic/OpenAI-compatible gateway + keys | per-family matrix arms | ✗ not configured | — | DeepSeek-only arms; gateway arms become a human checkpoint |

## Validation Architecture

### Test Framework
| Property | Value |
|---|---|
| Framework | Rust `cargo test` (workspace) + Python stdlib `unittest` (`scripts/evals/test_harness.py`) |
| Quick run (harness) | `python3 scripts/evals/test_harness.py` (13.7 s full; `EVAL_SELFTEST_FAST=1` skips the slow fixture build) |
| Quick run (lowering) | `cargo test -p xai-grok-sampling-types --lib` (298 tests at last record) |
| Quick run (prompt) | `cargo test -p xai-grok-agent --lib prompt::template` |
| Wire goldens | `cargo test -p xai-grok-sampler --test messages_wire --test responses_wire --test chat_completions_wire` |
| Full suite | `flock -w 900 /tmp/team-build.lock cargo test --workspace --no-fail-fast` (last full run: 31,939 pass / 2 host-env fails / 388 ignored) |

### Phase Requirements → Test Map
| Req | Behavior | Test Type | Automated Command | Exists? |
|---|---|---|---|---|
| QUAL-01 | fixtures valid both ways; tiers/holds | offline python | `python3 scripts/evals/validate.py --tier L1,L2,L3,L4` + `test_harness.py` | ✅ |
| QUAL-01 | five-run paired stats gate | offline python | `python3 scripts/evals/stats.py --five-run …` (synthetic arms in test_harness) | ✅ |
| QUAL-01 | real-model baselines | live run | `RUNS=5 TIER=L2,L3 scripts/evals/run-baseline.sh` | ❌ needs keys/spend checkpoint |
| ADAPT-02 | family split, no 128-claim, no cross-naming, not stale | rust unit | `cargo test -p xai-grok-agent --lib prompt::template` (extend: `test_encrypted_templates_not_stale`, new lint tests) | partial — new tests needed |
| ADAPT-03 | golden requests per backend; param omission | rust unit+wire | `cargo test -p xai-grok-sampling-types --lib conversation` + sampler wire tests | partial — extend |
| ADAPT-03 | one warning per model on downgrade | rust unit | new (emission point + dedupe latch) | ❌ |
| ADAPT-04 | ≤4 breakpoints, stable boundaries | rust unit | `messages_tests.rs` breakpoint tests | ✅ |
| ADAPT-04 | manifest never swaps mid-session | rust integration | new (session-level test over turns with late MCP/plan toggle) | ❌ |
| ADAPT-05 | pruning only cold/at boundary; hit-ratio visible | rust unit | extend `xai-chat-state` prefix-stability suite | ❌ |
| ADAPT-06 | per-family edit format/descriptions | rust unit + eval arm | toolset-selection tests + `experiment.py` arms | partial |
| ADAPT-08 | per-family retry/timeout classes | rust unit | extend `retry.rs` tests (`classify_error` table) | partial |

### Wave 0 Gaps
- None for framework/install (both ecosystems ready). Gaps are the ❌ rows above — they are plan tasks, not infrastructure.

## Security Domain

Security enforcement is config-gated; this phase touches keys and egress indirectly:
- **Key handling**: harness reads the API key from env only, never prints it, scrubs it from recorded output [VERIFIED: harness.py:56-57]; `scripts/key-leak-check.sh` must stay green; team rule — never echo secrets, redact tokens in reports.
- **Egress**: real-model arms contact `api.deepseek.com` only; gateway arms add an outbound destination → **stop-and-ask** per AGENTS.md §4 and re-run `scripts/check-egress.sh --strict` (must stay exit 0). Phase 9's key-to-host binding will constrain which key can reach which host — eval config injection must respect it.
- **Prompt-injection surface**: L4 adversarial tasks embed trap content in fixtures; trajectories land in `scripts/evals/results/` (gitignored) — treat as untrusted data, never as instructions, and leak-scan before pasting into docs.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|---|---|---|
| A1 | Phases 9/10/11 land before Phase 12 execution, in roadmap order, with the capability table shaped per ADAPT-01 | §7, SC3/SC5 | ADAPT-03/06 plans must be re-cut; lowering would need an interim family-key source (`ModelInfo.model_family`) |
| A2 | The tool-choice-downgrade warning belongs in the sampler actor / session layer (conversion functions stay pure) | §4 | Emission point moves; dedupe scope (per model per process vs per session) changes |
| A3 | Real-model five-run L2/L3 baselines cost a modest multiple of the $2.74 L1 total (L3 tasks are far longer) | SC1 | Spend checkpoint sizing wrong; may need tier-staged baselining |
| A4 | Gateway-fronted Anthropic/OpenAI-compatible targets are acceptable stand-ins for per-family matrix arms (no direct provider keys assumed) | SC5, Environment | Matrix arms reduce to DeepSeek-only + wiremock goldens; ADAPT-03 proof leans on goldens rather than live 400-avoidance |
| A5 | `--agent codex` whole-agent swap remains the practical apply_patch arm despite coupling descriptions (E3b caveat) | §6 | A config-level edit-tool-only swap must be built first to keep one-variable-per-arm honest |

## Open Questions (for the planner / discuss-phase)

1. **Warmth oracle scope**: is "cold" derived purely from last-request time + provider TTL (ADAPT-05 text), or also from observed `cached_tokens == 0` on the previous response? The former needs a per-provider TTL field in the capability table (Phase 10).
2. **Manifest-freeze policy**: freeze tools at session start and defer late MCP tools to the next compaction boundary, or allow exactly one documented mid-session invalidation? Affects UX (MCP tools unavailable until boundary) vs cache economics.
3. **Family-block delivery for subagents**: does the subagent template get the same per-family block, and does its `<user_info>` date move to the task prompt (it is already per-spawn, so cache impact is smaller)?
4. **Which gateway targets** for Anthropic/OpenAI-family arms, and who supplies keys? (Human checkpoint; egress stop-and-ask.)
5. **Held-out discipline**: who runs `SPLIT=heldout`, and when is "tuning frozen" declared? Suggest: held-out runs only in the final measurement plan, results appended to TUNING.md without further arm iteration.
6. **`serialize_via_public_api` extension**: parameterize the chat-state prefix-stability suite over all three backends now (cheap, catches Phase-7 regressions) or leave to Phase 13?

## Suggested Plan / Wave Breakdown

(`parallelization: false` in `.planning/config.json` → sequential waves.)

| Plan | Wave | Scope | Requirements | Depends on |
|---|---|---|---|---|
| 12-01 | 1 | **Measurement foundation live**: build release binary; live-binary smoke of metrics/trajectory on L2 sample; fix any persistence-timing gaps in `harness.py`; five-run L2/L3 baselines both DeepSeek models (human spend checkpoint); record in TUNING.md with the at-ceiling annotation for L1 | QUAL-01 | binary build; API key |
| 12-02 | 2 | **Prompt family split**: `model_family` placeholder plumbing; shared core + `<deepseek_model>` block; drop 128-token claim; subagent volatile-facts move; cross-provider-naming lint test; re-encrypt + staleness/size/guard tests green; branding_surface unaffected | ADAPT-02 | 12-01 (baseline prompt frozen before the edit, so the prompt arm is measurable) |
| 12-03 | 3 | **Per-family lowering + goldens**: capability-gated sampling-param omission (Messages), golden-request tests per backend (conversion + wiremock), forced-tool-choice downgrade warning with per-model dedupe | ADAPT-03 | Phase 10 capability table |
| 12-04 | 4 | **Cache discipline**: warmth oracle; prune gating (cold/compaction-boundary only); tool-manifest freeze policy + mid-session-swap regression test; prefix-stability suite parameterized over backends; `prompt_cache_key` policy check; cache-hit visibility in `/usage`/status | ADAPT-04, ADAPT-05 | 12-03 (capability fields: TTL, cache mechanism) |
| 12-05 | 5 | **Per-family tool policy + retry/timeout classification**: edit-format/description selection by family; parallel-call guidance; cert-failure never-retry; unreachable-host budget; ≤1 capability-correction retry; DeepSeek long chunk timeout | ADAPT-06, ADAPT-08 | 12-03/12-04 |
| 12-06 | 6 | **Matrix measurement + ledger**: one-variable-per-arm runs per family (edit format, thinking policy, descriptions, compaction) via `experiment.py`; timeouts/retries classification validated per family; every arm (incl. failures) in `docs/TUNING.md`; final held-out report (`SPLIT=heldout`, five-run gate); offline gates + `check-egress.sh --strict` + full workspace test re-green | SC5, QUAL-01 closure | 12-01..12-05; gateway/key checkpoints |

## Sources

### Primary (HIGH confidence — read this session)
- `scripts/evals/{harness,stats,validate,report,experiment,test_harness}.py`, `run-baseline.sh`, `tasks/` (53 files), `results/`
- `.planning/phases/12-…/12-EVAL-UPGRADE-NOTES.md`; `.planning/{ROADMAP,REQUIREMENTS,STATE}.md`; `docs/TUNING.md`
- `crates/codegen/xai-grok-agent/templates/{prompt,subagent_prompt,apply_patch_prompt}.md`; `scripts/encrypt_templates.py`; `xai-grok-agent/src/prompt/{template,context}.rs`
- `xai-grok-sampling-types/src/{types.rs, messages.rs, conversation.rs, conversation/{chat_completions,messages,responses}.rs + *_tests.rs}`
- `xai-grok-sampler/src/{retry.rs, model_routing.rs, actor/request_task.rs}`, `tests/messages_wire.rs`; `xai-grok-shell/src/session/{user_message.rs, acp_session_impl/{prompt_build,sampler_turn,side_call,reminders}.rs}`, `src/agent/config.rs`; `xai-chat-state/src/actor/{request_builder,mod,tests}.rs`; `xai-grok-models/default_models.json`; `xai-grok-agent/src/config.rs`

### Secondary / Tertiary
- None — no web sources used; all forward-looking statements about Phases 9–11 derive from in-repo planning docs and are tagged `[ASSUMED]` where not yet code.

## Metadata

**Confidence breakdown:**
- Current-state map: HIGH — every path/symbol opened this session
- Eval-suite completeness claim: HIGH for offline state, explicit NOT-RUN list for live state
- Integration approach: MEDIUM — depends on Phase 10/11 shapes that don't exist yet
- Cost/time estimates for live arms: LOW — no L2–L4 real-model run has ever happened

**Research date:** 2026-12-15
**Valid until:** ~2027-01-15 for codebase facts (fast-moving branch; re-verify sampler/chat-state paths if Phases 9–11 land first)
