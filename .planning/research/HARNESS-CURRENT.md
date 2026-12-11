# Current Agent Harness — DeepSeek-Specific Inventory

**Analysis Date:** 2026-12-11
**Tree:** `open-build` working tree; source unmodified by this analysis.
**Method:** source reading only. No test suite or live model call was run for this document. Paths with a crate directory are repo-relative; `file:line` points at the production code that implements the behavior.

Path legend for abbreviated cells: bare `src/...` and `agent/src/...` = `crates/codegen/xai-grok-agent/src/...`; bare `session/...`, `agent/...`, and `acp_session_impl/...` = `crates/codegen/xai-grok-shell/src/...`; bare `shell/...` = `crates/codegen/xai-grok-shell/...`; bare `resolve/...` = `crates/codegen/xai-grok-shell/src/util/config/resolve/...`; bare `pager/...` = `crates/codegen/xai-grok-pager/src/...`; bare `pager-bin/...` = `crates/codegen/xai-grok-pager-bin/...`; `sampler/...` = `crates/codegen/xai-grok-sampler/src/...`; a bare `config.rs` in a sampler row = `crates/codegen/xai-grok-sampler/src/config.rs`.

This is a current-state inventory, not a plan. It records what the harness does, where the DeepSeek assumptions are baked in, and which harness features do not exist in the tree. Where a claim depends on a doc comment rather than executable code, the surrounding code was checked.

The short version: the harness is a general OpenAI-compatible Chat Completions agent loop with a DeepSeek-shaped default configuration. Most of the loop, tools, permissions, subagents, compaction, and persistence are provider-neutral. The DeepSeek coupling is concentrated in the model catalog, endpoint/default-key settings, the system prompt's `<deepseek_model>` section, several adapter quirks, cost estimation, and a long list of hard-coded brand/ACP strings.

---

## 1. Capability Table

`DeepSeek-specific?` values: **Yes** = behavior or content exists because the provider is DeepSeek; **No** = generic mechanism; **Partial** = generic mechanism carrying DeepSeek defaults/content.

### 1.1 Prompt and instruction layering

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Base system prompt | One base template, XOR-obfuscated at compile time, rendered through a MiniJinja-like renderer with `${{ tools.by_kind.* }}` substitution and conditionals. Decrypted on demand; stale-ciphertext test pins it to `templates/prompt.md`. | `crates/codegen/xai-grok-agent/templates/prompt.md`; `src/prompt/template.rs:1-35`; `src/prompt/context.rs:253-299` | Partial | Only one primary template plus subagent/apply-patch variants. No provider-neutral prompt selection driven by capability. |
| DeepSeek model guidance | `<deepseek_model>` block: "You run on DeepSeek V4 through the Chat Completions API", 128-token prefix-cache behavior, reasoning-trace replay, parallel tool calls, verification, "the window is large". | `templates/prompt.md:121-133` | **Yes** | Unconditional for every primary render. Not gated by model/provider. |
| Identity label | `You are ${system_prompt_label}`; default label is `deepseek-build`; catalog overrides with `DeepSeek V4 Pro` / `DeepSeek Flash`; sentence also says "a DeepSeek-powered coding agent". | `templates/prompt.md:1`; `src/prompt/context.rs:143`; `crates/codegen/xai-grok-models/default_models.json:22,67,112` | **Yes** | Label is presentation-only; it cannot remove the DeepSeek framing. |
| Subagent base prompt | Separate template: "You are a deepseek-build subagent"; includes work policy, background tasks, edit/read rules, project-instruction spec, user info, memory/role/persona slots. | `templates/subagent_prompt.md:1-90`; selection at `src/prompt/context.rs:281-285` | Partial | Same brand coupling. |
| Apply-patch prompt | Alternate codex-style base template ("running in the deepseek-build CLI"). | `templates/apply_patch_prompt.md:1`; `src/prompt/context.rs:276-279` | Partial | Brand only; not a general prompt-pack mechanism. |
| Project instruction files | Discovers `AGENTS.md`, `Agents.md`, `AGENT.md`, `Claude.md`, `CLAUDE.md`, `CLAUDE.local.md`; scans home, git-root-to-cwd chain, configured extra rule dirs; gitignore and folder-trust gating; deeper file wins on conflict; content is HTML-neutralized against reminder-tag forgery. | `src/prompt/agents_md.rs:168-230,389-411`; filenames at `crates/codegen/xai-grok-config/src/compat.rs:311-318` | No | Loaded per build; a resumed session keeps the old injected copy. No token budget on the block. |
| Project-instruction delivery | Injected as a `User` item tagged `SyntheticReason::ProjectInstructions`, inserted after the first user-message slot; idempotence guard on resume/model switch; a compact classifier body is also given to auto-mode permissions. | `crates/codegen/xai-grok-shell/src/session/acp_session_impl/spawn.rs:1348-1370`; `crates/codegen/xai-grok-shell/src/session/acp_session_impl/session_setup.rs:173-181`; `crates/codegen/xai-grok-shell/src/session/acp_session_impl/prompt_build.rs:290-305` | No | Full content, no summarization/truncation. |
| Rules section | `<rules>` block with built-in product rule (avoid contrastive negation), workspace rules and user rules; appended to the first user message. | `src/prompt/user_message.rs:43-94,180-187`; `crates/codegen/xai-grok-shell/src/session/acp_session_impl/prompt_build.rs:558-575` | No | Rules are separate from AGENTS.md; both can be present. |
| Skills discovery | Priority-ordered discovery across local/repo/user/config/injected/plugin sources; same-name higher-priority wins; disabled/ignored filters; custom `commands/` directories are parsed as skill-like entries (skills win name collisions). | `src/prompt/skills.rs:70-132,262-318`; `crates/codegen/xai-grok-tools/src/implementations/skills/discovery.rs:25-30,77-79` | No | No per-project max skill count beyond listing budget. |
| Skill listing | Baseline skill/workflow listing is delivered as a `<system-reminder>` user item at session start, not in the system prompt; refreshed on agent switch/skill change; custom-templated user messages can also render `<agent_skill>` listing XML. | `crates/codegen/xai-grok-shell/src/session/acp_session_impl/session_setup.rs:73-99`; `src/prompt/user_message.rs:306-319` | No | Listing uses a 1%-of-context character budget by default. |
| Skill invocation | `skill` tool loads `SKILL.md`, applies `$ARGUMENTS` substitutions, caps the body at the read-file token cap, and wraps it in `<skill name=... description=... path=...>`. Agent definitions can preload skill bodies into the system prompt. | `crates/codegen/xai-grok-tools/src/implementations/skills/skill.rs:38-120`; preload at `src/builder.rs:714-728` | No | Preloaded skills are only those named by the agent definition; discovered skills stay tool-driven. |
| Output styles | **Not implemented.** Headless init deliberately omits the schema's `output_style` field; docs state the TUI has no output-style feature; no registry or slash command exists. | `crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md` (init-field paragraph); `crates/codegen/xai-grok-pager/src/headless/reducer/messages/tests/init.rs:32` | n/a | Missing harness feature. |
| Slash commands | Built-in command modules under `pager/src/slash/commands/` (agent, model, effort, think, theme, plan, compact, context, tasks, etc.); ACP advertises built-ins plus user-invocable skills/workflows with `AvailableCommandsUpdate`. | `crates/codegen/xai-grok-pager/src/slash/commands/`; `crates/codegen/xai-grok-shell/src/session/slash_commands.rs:715-810` | No | Custom command files are surfaced as skills, not a separate command type. |
| First user message | Legacy prefix is `<user_info>` with OS, shell, workspace path and `Today's date`; no git status or workspace overview by design. User query is wrapped in `<user_query>`; `<skill_information>` follows it; additional context comes after. | `crates/codegen/xai-grok-shell/src/session/user_message.rs:27-55`; `crates/codegen/xai-grok-shell/src/session/prompt_parser.rs:35-78` | No | The date/reminder interaction exists, but the prefix is deliberately minimal. |
| Personas | Configured as a subagent overlay and applied through subagent resolution/role instructions. The prompt-layer persona summary injection is disabled: `format_personas_section` always returns `None`, `personas_user_reminder` therefore never emits, and the task tool no longer takes a persona argument. | `src/prompt/context.rs:217-229`; `crates/codegen/xai-grok-shell/src/session/acp_session_impl/prompt_build.rs:183-198` | No | No live persona summary injection; only resolution/role wiring. |
| System reminders | Todo nudge on by default (3 turns since `todo_write`, at most one per 5 turns); TodoGate at turn end is **off by default** and opt-in; reminders use a configurable tag. | `src/system_reminder.rs:9-73` | No | TodoGate is not active out of the box. |
| Prompt-size guard | A test enforces a soft 16 KiB ceiling on rendered base and subagent prompts. | `src/prompt/template.rs:528-551` | No | Test-only guard; no runtime enforcement. |

### 1.2 Sampler / adapter

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Provider protocol | Only OpenAI-compatible Chat Completions. `ApiBackend` is a single-variant enum (`ChatCompletions`); former Responses/Messages backends removed. | `crates/codegen/xai-grok-sampling-types/src/types.rs:1145-1180` | **Yes** (product decision) | No alternate protocol path. |
| HTTP client | `reqwest` client; endpoint `{base_url}/chat/completions`; bearer or `x-api-key` auth; per-request `x-deepseek-build-*` headers; env-var header injection; optional mTLS identity. | `crates/codegen/xai-grok-sampler/src/client.rs:222-240,430-470,790-905` | Partial | Header names are brand-derived, then scrubbed for DeepSeek (below). |
| Streaming request | Adds `stream: true` and `stream_options.include_usage: true`; accepts `text/event-stream`; strips UTF-8 BOM before the SSE parser. | `client.rs:1018-1025,1042-1057,1104-1119` | No | Usage must arrive in a final chunk; provider must support `include_usage`. |
| SSE parsing | `eventsource-stream`; `[DONE]` terminates; JSON chunks deserialize to `ChatCompletionChunk`; first transport error ends the stream; per-chunk + keepalive idle timeout. | `client.rs:1119-1165`; `stream/chat_completions.rs:102-132,245-256` | No | Non-SSE or JSON-array streams unsupported. |
| Reasoning stream | `delta.reasoning_content` is emitted on a separate `Reasoning` channel; accumulated; a synthesized sibling `Reasoning` item is prepended to the final `Assistant` item. | `stream/chat_completions.rs:189-207,282-297` | **Yes** (field name/semantics) | Assumes DeepSeek's `reasoning_content` delta shape. |
| Reasoning replay | Reasoning siblings fold into the `reasoning_content` of the following assistant message; a final-pass sanitizer backfills a placeholder on every assistant tool-call turn, and on every assistant turn when `tools` are present. | `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs:184-253`; placeholder at `:224-225` | **Yes** | Replay rule is DeepSeek thinking-mode specific. |
| Thinking switch | `ThinkingConfig { type: enabled|disabled }`; maps `reasoning_effort: none` to disabled, every other configured effort to enabled; unset leaves the provider default (thinking on). | `types.rs:810-843`; `conversation/chat_completions.rs:338-346` | **Yes** | Effort is a menu token, not a numeric thinking budget. |
| Tool-choice downgrade | When thinking is enabled (including unset, because DeepSeek defaults on), `tool_choice: required` and named-function choices are downgraded to `auto`; field omitted when no tools. | `conversation/chat_completions.rs:348-361` | **Yes** | DeepSeek rejects required/named choices in thinking mode; other providers may not. |
| Typographic repair | If tool-call argument JSON fails to parse, curly double quotes and non-breaking spaces are normalized and parsing retried; otherwise original string is kept. | `stream/chat_completions.rs:21-46,260-267` | **Yes** (comment names DeepSeek) | Only curly double quotes/NBSP; malformed JSON is otherwise passed through and later sanitized to `{}`. |
| Invalid-argument sanitizer | Before replay, an assistant tool call whose `arguments` is not valid JSON is replaced with `{}` to avoid a provider-wide 400. | `conversation.rs:35-50`; called at `conversation/chat_completions.rs:122` | No | Destroys the malformed call but keeps the tool result; deliberate recovery trade-off. |
| Usage normalization | OpenAI `Usage` shape: `prompt_tokens`, `completion_tokens`, `total_tokens`, `prompt_tokens_details.cached_tokens`, `completion_tokens_details.reasoning_tokens`, plus xAI extension `cost_in_usd_ticks`. | `types.rs:537-566`; mapping at `conversation.rs:811-828` | Partial | No parsing of DeepSeek-native `prompt_cache_hit_tokens`/`prompt_cache_miss_tokens` (see gaps). |
| Cache accounting | `cached_prompt_tokens` is the cache-hit subset; `cache_miss_prompt_tokens()` = full prompt − cached; `cache_hit_rate()` helper. | `conversation.rs:769-809` | Partial | Hit accounting depends entirely on `prompt_tokens_details.cached_tokens`. |
| Reported cost | `cost_usd_ticks` is an xAI extension; non-positive values normalize to `None` ("unreported", never free). | `conversation.rs:842-874`; `stream/chat_completions.rs:143-152` | No | DeepSeek does not report this; local pricing fills the gap. |
| Stop reasons | `finish_reason` maps to normalized `StopReason`; any tool calls override an explicit `length`, with a warning that arguments may be truncated. | `stream/chat_completions.rs:269-280`; mapping at `conversation.rs:755-767` | No | Deliberate Chat Completions precedence. |
| Retries | Up to 15 attempts by default; model-level override; env override `GROK_MAX_RETRIES`; 429/5xx retryable; `Retry-After` honored and capped at 30s; jittered exponential backoff; transport errors rebuild the client once; rate-limit attempts capped separately (threshold 2). | `crates/codegen/xai-grok-sampler/src/retry.rs:5-13,66-160`; policy default `config.rs:254-265` | No | `GROK_MAX_RETRIES` is a legacy internal env name. The field doc at `agent/config.rs:3000` says "Default: 5", but the code default is 15. |
| Idle timeout | Per-chunk 300s default; a second "no meaningful content" timer catches keepalive/empty-delta streams. | `sampler/src/actor/request_task.rs:40,87-96`; `stream/chat_completions.rs:102-132,245-256` | No | Whole-turn timeout is separate. |
| Request compression | zstd level 3 for bodies ≥64 KiB when the endpoint opted in; ≥1 MiB offloaded to blocking pool. | `sampler/src/request_compression.rs:1-40` | No | Off by default; not negotiated with `api.deepseek.com`. |
| DeepSeek header scrubbing | For host `api.deepseek.com` only, all headers except `Authorization`, `Content-Type`, `User-Agent`, `Accept`, `Content-Encoding` are removed and the UA is pinned to `deepseek-build/<version>`. | `sampler/src/client.rs:181-219,920-955` | **Yes** | Also strips `x-compactions-remaining`, `x-compaction-at`, traceparent, and all client/session ids on the default host (see notes). |
| Model routing | `Off` (default) / `Low` / `High` / `Auto` policy with `classify_turn`; hard-coded default routes to `deepseek-flash` and `deepseek-v4-pro`. | `sampler/src/model_routing.rs:22-84,184-200` | **Yes** (names/defaults) | Shell constructs `model_routing: Default::default()` (`sampler_turn.rs:729`), so routing is implemented but not wired to config/CLI. |

### 1.3 Context management

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Auto-compact trigger | Pre-sampling check against `estimated_total_tokens / context_window`; forced debug trigger; model-switch compaction; preflight overflow after tool outputs; post-error compaction when the provider reports a context window and the estimate exceeds it. | `crates/codegen/xai-grok-shell/src/session/compaction.rs:2091-2111,2147-2230`; error path `:2116-2143` | Partial | Trigger is percentage-based; no tokenizer-accurate count. |
| Threshold source | Default constant 85%; catalog sets 80% per DeepSeek model; precedence env `GROK_AUTO_COMPACT_THRESHOLD_PERCENT` > user per-model > user global > remote per-model > remote global > 85. | `crates/codegen/xai-grok-shell/src/util/config/resolve/compaction.rs:2,36-88`; `default_models.json:25,70,115` | Partial | Effective shipped default is 80% because catalog entries carry it. |
| Compaction strategy | Full-replace summary: prior history is summarized and context is rebuilt as system prompt + summary (+ optional recent tail/transcript pointer). A two-pass path is selectable by policy. | `crates/common/xai-grok-compaction/src/code_compaction/*`; `session/compaction.rs:920-1400` | No | Summary-based compaction is the main path; the segment/transcript pointer is an out-of-band recovery channel, not live context. No incremental/rolling context editor. |
| Two-pass prefire | Pass 1 summarizes ~95% of history in the background at `threshold − 10%`; pass 2 summarizes NOTE₁ + tail; prefix fingerprint invalidates stale notes; model-switch/rewind/edit clear the cache. | `session/compaction.rs:58-124,179-330`; `session/two_pass.rs:1-90` | No | Enabled by default through feature `two_pass_compaction` (`crates/codegen/xai-grok-config-types/src/registry.rs:257-263`); `CompactionPolicy::default()` itself is false (`agent/src/compaction.rs:28-36`) and the session build supplies the feature value (`agent/mvp_agent/agent_ops.rs:3274`). |
| Compaction modes | `Summary` (no pointer), `Transcript` (pointer to `updates.jsonl`), `Segments(detail)` (default: per-segment markdown + INDEX). Detail levels `none/minimal/balanced/verbose`. | `crates/codegen/xai-chat-state/src/compaction_mode.rs:12-25,95-160`; `crates/codegen/xai-compaction-transcript/src/lib.rs:19-80` | No | Segment store written only in `Segments` mode. |
| Transcript persistence | `updates.jsonl` is the durable event log; `chat_history.jsonl` is derived and rebuildable; `summary.json`, `usage.json`, `plan.json`, `plan_mode.json`, `signals.json`, `goal/state.json`. Compaction checkpoints and request artifacts are separate files. | `crates/codegen/xai-grok-shell/src/session/storage/mod.rs:30-38,254-270,1457-1490` | No | `chat_history.jsonl` is a cache; replay comes from updates. |
| Resume / rewind | Session resume restores conversation from updates; every prompt is a rewind checkpoint; file snapshots may exist per checkpoint; rewinding rebuilds conversation and re-derives title checkpoints. | `session/acp_session_impl/rewind.rs:24-26,121-430` | No | File snapshots are optional per checkpoint. |
| Request-time tool-result pruning | When total tokens > 50% of context window, tool results older than the last 3 turns are soft-trimmed (keep 1.5k head + 1.5k tail if >4k chars) and results older than 10 turns are hard-cleared to `[Tool result omitted — too old]`. This is a request-time transform, not persisted. | `crates/codegen/xai-chat-state/src/actor/request_builder.rs:107-177`; config `crates/codegen/xai-chat-state/src/types.rs:68-91` | No | Closest thing to micro-compaction, but age/threshold based, not token-budget based. |
| Image eviction | Inline images are evicted when the serialized body nears the 50 MiB request cap (trigger 47 MiB, reclaim to 25 MiB) with a visible placeholder; batch eviction preserves cache stability. | `crates/codegen/xai-chat-state/src/image_budget.rs:1-40,90-120` | Partial (50 MiB is the DeepSeek/gateway cap) | Binary gate; no image downscaling. |
| Token estimation | Bytes/4 heuristic; image estimate 765 tokens each; shared by `/context`, auto-compact, preflight, client renderers. | `crates/codegen/xai-token-estimation/src/lib.rs:9-100` | No | No tokenizer; code/JSON/Unicode can drift significantly. |
| File-read cap | `read_file` returns at most 25,000 tokens / `MAX_LINES_READ = 1,000` lines per call; windowed reads also honor a byte budget when configured. | `crates/codegen/xai-grok-tools/src/implementations/grok_build/read_file/mod.rs:69-72,416,645` | No | Model must paginate with offsets. |
| Tool-output caps | Bash in-memory output default 30,000 bytes (`DEFAULT_OUTPUT_BYTE_LIMIT`); full output goes to the terminal output file. Per-tool byte caps are configurable through `TruncationConfig`. | `crates/codegen/xai-grok-shell-terminal/src/lib.rs:41`; `xai-grok-tools/src/types/context.rs:8-62`; `bash/mod.rs:1925-1938` | No | Background task output is a truncated in-memory view plus file. |
| Summary prompt | DeepSeek shell sets `use_short_prompt = false`, so every compaction uses the detailed grok-build RL prompt (even though a short self-summary variant exists). | `session/compaction.rs:1109`; `session/helpers/session_compact.rs:232-262`; prompt at `crates/common/xai-grok-compaction/src/code_compaction/templates/full_replace_summary_prompt.txt` | **Yes** (DeepSeek never uses the short variant) | Prompt is inherited grok-build text, not DeepSeek-tuned. |
| Stale compaction model | Shared crate default `DEFAULT_COMPACTION_MODEL_NAME = "deepseek-4.20"`, a model not in the shipped catalog. Intra-compaction is not wired into this shell, so it is inert. | `crates/common/xai-grok-compaction/src/intra_compaction/config.rs:208` | **Yes** (stale) | If intra-compaction is ever wired, this default routes nowhere. |
| Micro-compaction / context editing | **Not implemented.** No token-level elision, no per-message edit/delete tool, no "context editing" API. The request-time prune above is the only mid-history reduction. | `request_builder.rs:107-177` is the whole mechanism | n/a | Missing harness feature. |
| Hard context enforcement | Sampler does not enforce the window; `SamplerConfig::context_window` is consumed by the session for compaction decisions. Overflow is caught by preflight or a provider error. | `crates/codegen/xai-grok-sampler/src/config.rs:68-70`; `session/compaction.rs:2204-2230` | No | No client-side rejection before a request that is already too large. |

### 1.4 Tools and agent loop

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Turn loop | `process_conversation_turn`: sample → stream events → execute tool calls → append results → repeat; max-turns check after each tool batch; preflight overflow compaction before continuing. | `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs:3697-3775` | No | One assistant/tool loop; no planner-executor split. |
| Turn/retry budgets | Per-sampling-step transient retries 3, cumulative per prompt 10, output-token salvage 5; transient retry window ≥10 minutes or 2× idle timeout. | `session/acp_session_impl/sampler_turn.rs:11-33` | No | Counts are constants, not user-configurable in the loop. |
| Max turns | `--max-turns` / session `max_turns`; default `None` (unbounded); subagent can inherit parent's limit; headless exposes it as a flag. | `pager/src/app/cli.rs:585-590`; `shell/src/session/acp_session.rs:856`; `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs:3752-3763` | No | No default limit. |
| Tool-call concurrency | Approved calls are dispatched through `FuturesUnordered`; results are consumed as they finish, with per-call telemetry and hooks. | `session/acp_session_impl/tool_calls.rs:960-1010` | No | Concurrency is bounded by the runtime, not a per-turn semaphore here. |
| Default toolset | `grok_build_core_toolset`: bash (`run_terminal_command`), read_file, search_replace, list_dir, grep, kill/wait/task-output, todo_write, spawn_subagent, scheduler create/delete/list, monitor, search_tool, use_tool, update_goal, workflow. Builder injects plan-mode tools, ask_user, web_fetch, LSP, memory, write tool when enabled. | `crates/codegen/xai-grok-agent/src/config.rs:231-272,1391-1429`; `src/builder.rs:759-793` | No | Toolset names are internal `grok-build`; no capability filtering by model (only by agent/tool config). |
| Tool-name remaps | Model-facing names: `run_terminal_command`, `spawn_subagent` (`background` param), `get_command_or_subagent_output`, `wait_commands_or_subagents`, `kill_command_or_subagent`. | `src/config.rs:118-140` | No | Names are presentation overrides. |
| Background shell | Bash supports foreground, `run_in_background`, and `block_until_ms`; auto-background on timeout; background tasks are unbounded by the foreground timeout; output truncated in memory and stored in a file. | `crates/codegen/xai-grok-tools/src/implementations/grok_build/bash/mod.rs:129-182,228-280,425-446` | No | Background task lifecycle is owned by the model via task tooling. |
| Subagent tool | `spawn_subagent` with description, prompt, optional type/model/background; child has own context/toolset; built-in types `general-purpose`, `explore`, `plan` are host types not listed in the schema; an omitted type is `general-purpose`. | `src/config.rs:123-128`; `crates/common/xai-tool-types/src/task.rs:1127-1251`; `src/discovery.rs:283-300` | No | Built-in names are not model-selectable; user/plugin types can be. |
| Subagent toolsets | `general-purpose` = core toolset minus workflow; `explore` = read/list/grep only, Plan permission mode; `plan` = read/list/grep/todo, Plan permission mode. | `src/config.rs:239-241,342-367,1494-1526` | No | `explore`/`plan` are read-only at the toolset level, not just prompt. |
| Subagent model | Default `ModelOverride::Inherit`; per-agent `model` override; `[subagents.models]` map; no Flash-for-research default in code. | `src/config.rs:735,1421`; `shell/src/agent/config.rs:830`; `shell/src/agent/subagent/mod.rs:282,606-639` | No | Model choice is manual/config, not automatic. |
| Todo | `todo_write` with replace/merge semantics, duplicate-id validation, status/priority; TodoNudge reminder; TodoGate (opt-in) nudges when a content-only turn ends with pending/in-progress todos. | `crates/codegen/xai-grok-tools/src/implementations/grok_build/todo/mod.rs:1-80`; `src/system_reminder.rs:9-73`; `turn.rs:3527-3541` | No | Gate is disabled by default. |
| Plan mode | State machine `Inactive/Pending/Active/ExitPending`; plan file stored under the session dir; write tools blocked while active except the plan file; `exit_plan_mode` is an ACP reverse approval request; plan mode persists across resume. | `shell/src/session/plan_mode.rs:11-80`; gate at `acp_session_impl/tool_calls.rs:1655-1670`; approval at `:2094-2110` | No | `--no-plan` disables; agent toolset must include enter/exit tools. |
| Read-before-write | Per-session tracker of canonical paths actually read; mutating edits to existing files are denied until read; new files, plan file, and memory-v2 files exempt; tracker carried across toolset rebuilds. | `crates/codegen/xai-grok-tools/src/implementations/editor_infra/read_before_write.rs:1-130`; enforcement `grok_build/search_replace/mod.rs:210-221` | No | Only edit/write paths that call the guard; `skip_read_before_edit` can disable it by config. |
| Permissions | Modes `default`, `acceptEdits`, `auto`, `dontAsk`, `bypassPermissions`, `plan`; native and `.claude` rules with allow/deny/ask; managed policy pin; parser supports tool patterns and `WebFetch(domain:...)`. | `crates/codegen/xai-grok-permission-rules/src/rules.rs:8-19`; resolution `crates/codegen/xai-grok-permission-rules/src/resolution.rs:1-120`; agent enum `agent/src/config.rs:898-917` | No | Rule semantics are compatible with Claude settings. |
| Dangerous-command detection | Bash request-level execution-risk analysis: argv flag floors that spawn programs, ambient git config checks, wrapper/prefix peeling, fail-closed on ambiguous parsing. | `crates/codegen/xai-grok-permission-rules/src/exec_risk.rs:1-90`; shell access `bash_command_splitting.rs` | No | Analysis is best-effort; fail-closed on ambiguous wrappers. |
| Auto-mode classifier | Optional LLM side-query classifies tool calls when auto mode is active; config model/effort/timeout; default auto mode is off. | `session/acp_session_impl/sampler_turn.rs:779-925`; config `agent/config.rs:3757-3780` | No | Requires a second model call per decision; gated off by default. |
| Hooks | Pre/post tool-use and lifecycle hooks with trust and command/HTTP runners. | `crates/codegen/xai-grok-hooks/`; call sites `tool_calls.rs` | No | Out of scope for this inventory but present. |
| MCP | Client over stdio/HTTP, tool search/use, server instructions and descriptor folders, OAuth. | `crates/codegen/xai-grok-mcp/`; `shell/src/session/mcp_servers.rs` | No | User-configured destinations are the only non-model egress. |
| Doom-loop detection | Client-side repeated-tool-call detection with nudge/abort thresholds by tool kind; server-side doom-loop header exists but is stripped on `api.deepseek.com`. | `turn.rs:3779-3799`; `sampler/client.rs:181-219` | Partial | Server-side signal unavailable on the default host. |

### 1.5 Model metadata and capability handling

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Catalog source | Static `default_models.json` embedded at compile time; runtime catalog = bundled defaults + user `[model.<id>]` config. Remote `/v1/models` discovery removed. | `crates/codegen/xai-grok-models/src/lib.rs:1-70`; `shell/src/agent/model_catalog/mod.rs:1-5` | **Yes** (catalog values) | No live capability discovery; the `/models` URL remains only for an error message. |
| Shipped entries | `deepseek-v4-pro`, `deepseek-flash`, hidden alias `deepseek-v4-flash`; default model is `deepseek-flash`; all three: `model_family: deepseek`, base URL `https://api.deepseek.com`, env keys `DEEPSEEK_API_KEY`/`DEEPSEEK_BUILD_API_KEY`, 1,000,000 context, `chat_completions`, no backend search, `supports_reasoning_effort: true`, auto-compact 80, compaction headers enabled. | `default_models.json:1-144` | **Yes** | No non-DeepSeek entry. |
| Output limits | Pro 65,536 max completion tokens; Flash and alias 32,768. | `default_models.json:19,64,109` | **Yes** | Fixed per model; no runtime negotiation. |
| Effort menus | Pro: none/low/high/max, default high. Flash/alias: none/low/high/max, default low. | `default_models.json:28-50,73-95,118-140` | **Yes** | Menu is presentation; wire behavior is boolean thinking plus `reasoning_effort`. |
| Model schema | `ModelEntryConfig` / `ModelInfo` carry base_url, api_base_url, env_key, backend, auth scheme, context window(s), max request bytes, threshold, system prompt label, agent_type, idle timeout, retries, hidden/selectable, effort menu, variants, backend search, compaction headers, stream tool calls, reasoning summary, laziness detector. | `shell/src/agent/config.rs:2907-3038,3303-3393` | No (schema) | No declared capability for parallel tool calls, tool_choice support, structured-output support, or cache-key support. |
| Capability consumption | `supports_reasoning_effort` gates UI and wire; `auto_compact_threshold_percent` feeds the session; `context_window` feeds compaction; `compactions_remaining`/`compaction_at_tokens` become `x-compactions-remaining`/`x-compaction-at`; `system_prompt_label` relabels the prompt on model switch. | `model_switch.rs:29-83,213-250`; `sampler_turn.rs:689-710`; `resolve/compaction.rs:36-88` | Partial | Compaction headers are stripped by the DeepSeek host filter. |
| Agent type | Model entries default to `grok-build-plan`, i.e. the plan-capable internal agent, unless configured. | `shell/src/agent/config.rs:44-48,2796,2993` | No | Internal `grok-build` name is a branding leftover. |
| Auxiliary model defaults | Session recap and turn summary default to `deepseek-4.5`; prompt suggestion non-reasoning alias is `deepseek-4-1-fast-non-reasoning`; all are guarded by a catalog/route check and fall back to the session model. | `resolve/session_recap.rs:4`; `resolve/turn_summary.rs:4`; `resolve/prompt_suggest.rs:211,59-87` | **Yes** (stale) | None of these IDs exist in the shipped catalog, so the defaults silently degrade to the session model. |
| Recap window cap | Recap budget caps the window at 500,000 tokens (`min(window, CAP)`), even though the catalog window is 1,000,000. | `shell/src/session/helpers/session_recap.rs:157-163` | **Yes** (tied to "current backends") | Conservative cap is hard-coded. |
| Model routing names | Fast route `deepseek-flash` with thinking off; pro route `deepseek-v4-pro` at high effort. | `sampler/src/model_routing.rs:66-84` | **Yes** | Policy is Off by default and not wired. |

### 1.6 Cost and status

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Pricing table | Three rates per model: cache-hit input, cache-miss input, output; defaults are DeepSeek peak list prices; `deepseek-v4-pro` default ($0.044/$1.32/$3.96 per 1M), `deepseek-flash` and alias ($0.006/$0.30/$1.20). Unknown models fall back to v4 Pro rates. | `crates/codegen/xai-grok-status-line/src/pricing.rs:1-136` | **Yes** | No off-peak clock; code always prices at peak, so it over-estimates off-peak by ~2×. |
| User overrides | `[ui.status_line.pricing.<model>]` replaces an entry outright; missing keys inherit v4 Pro. | `pricing.rs:38-112`; `status-line/src/config.rs:32-51,199-205` | Partial | An override for one alias does not apply to the other because aliases are separate entries. |
| Reported vs estimated cost | Provider-reported `cost_usd_ticks` wins; the local table fills only when unreported. | `pager/src/app/status_line_policy.rs:270-290`; `pricing.rs:119-135` | No | DeepSeek never reports cost, so the estimate is always used. |
| Headless estimate | `estimated_cost_usd` + `estimate: true` attached to JSON result/error when tokens were recorded; derived from the resolved pricing table and session model; omitted rather than `$0` when no usage. | `pager/src/headless.rs:329-361`; `headless/reducer/messages/usage.rs:104-118` | Partial | Estimate only; no provider confirmation. |
| TUI status line | Cost segment uses reported cost first, then the pricing table. | `pager/src/app/status_blocks.rs:243-250`; `views/status_line/segments.rs:107` | Partial | Same estimate caveat. |
| Budget cap | **No USD budget feature.** Headless docs state `error_max_budget_usd` is never emitted because there is no budget feature. | `pager/docs/user-guide/14-headless-mode.md` (error-subtypes paragraph) | n/a | Missing harness feature. |

### 1.7 Evals and tuning

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Harness | Python harness runs the built binary over fresh scratch repos with a fresh `$HOME`; one JSONL line per run; automatic pass/fail checks (`command`, `file_contains`, `file_not_contains`, `file_absent`, `file_exists`). | `scripts/evals/harness.py`; `scripts/evals/README.md:1-132` | No | Launches a binary; does not exercise the library directly. |
| Task set | 21 small Python/shell fix tasks, 3 runs each by default; each task's pristine fixture must fail and a reference fix must pass (`validate.py`). | `scripts/evals/tasks/*.json`; `scripts/evals/validate.py` | No | Small, single-file, bounded tasks. |
| Metrics | Pass/fail, wall time, input/output/reasoning tokens, cache-read tokens, cache hit rate, estimated USD per task, turns. | `scripts/evals/report.py`; `docs/TUNING.md` baseline table | Partial (DeepSeek models) | Cost at fixed correctness; no latency distribution beyond mean/wall. |
| Known ceiling | Both models pass 63/63 (100%) on the 21-task set; the set cannot measure correctness improvements or locate a Flash→Pro escalation boundary. Results only discriminate cost. | `docs/TUNING.md` "Baseline" and "Decisions" | **Yes** (DeepSeek models) | Harder/longer tasks are needed for pass-rate tuning. |
| Experiments | E3a shorter DeepSeek prompt: +6% cost, rejected. E3b codex apply_patch: +5%, rejected. E3c `--effort low`: −9% cost, measured win but not a new default; `none`: −12% floor. E3d extra verification rules: +7%, rejected. | `docs/TUNING.md` "Experiment log" | **Yes** | Single-variable runs, 63 runs each; no pass-rate signal. |
| Routing experiment | No automatic Flash→Pro escalation was adopted; `model_routing` defaults to Off and the shell does not wire a policy. | `docs/TUNING.md` E3c experiment 3; `sampler_turn.rs:729`; `model_routing.rs:73-75` | **Yes** | Routing implementation exists but is unreachable through config/CLI. |

### 1.8 Branding and config surface relevant to a rename

| Area | What exists | Where (file:line) | DeepSeek-specific? | Gap |
|---|---|---|---|---|
| Brand constants | `NAME = "deepseek-build"`, `CONFIG_DIR_NAME = ".deepseek-build"`, `PROJECT_DIR_NAME = ".deepseek"`, legacy `.grok`, `SYSTEM_CONFIG_DIR = "/etc/deepseek-build"`, `ENV_PREFIX = "DEEPSEEK_BUILD"`, `HOME_ENV_VAR = "DEEPSEEK_BUILD_HOME"`, `HEADER_PREFIX = "x-deepseek-build"`. Intended as the single source. | `crates/codegen/xai-grok-brand/src/lib.rs:1-64` | **Yes** | Constants are used for the binary name, config dir, project dir, sampler UA/headers, and client identity, but not for ACP method names or many literal strings. |
| Config directory | Home resolution uses `CONFIG_DIR_NAME` and `HOME_ENV_VAR`. | `crates/codegen/xai-dirs/src/lib.rs:45-99`; `xai-grok-config/src/paths.rs:1-20` | **Yes** | Legacy `~/.grok` is still read in several discovery paths. |
| Project directory | `.deepseek` wins; `.grok` is a read-compat fallback; project config, skills, plugins, agents, hooks, workflows, LSP. | `brand/src/lib.rs:18-28`; `config/src/compat.rs:403-430`; `pager/docs/user-guide/12-project-rules.md:202-218` | **Yes** | Writes go to `.deepseek`; legacy reads remain. |
| Env prefix | User-facing vars resolve through `DEEPSEEK_BUILD_*`; `xai-grok-env` builds `DEEPSEEK_BUILD_PRODUCTION_*` overrides. | `xai-grok-brand/src/lib.rs:30-40`; `xai-grok-env/src/lib.rs:54-91` | **Yes** | Many internal/primary env names remain `GROK_*` (see below). |
| Legacy internal env names | Production code still reads `GROK_MAX_RETRIES`, `GROK_AUTO_COMPACT_THRESHOLD_PERCENT`, `GROK_PREFIRE_LEAD_PERCENT`, `GROK_COMPACTION_TOOL_CHOICE`, `GROK_MANAGED_CONFIG_URL`, `GROK_CURSOR_SESSIONS_ENABLED`, `GROK_CLAUDE_SESSIONS_ENABLED`, `GROK_SUBAGENT_WATERFALL`, `GROK_GOAL_*`, `GROK_*_ENABLED` compat cells, and others. | `sampler/src/retry.rs:26`; `resolve/compaction.rs:36`; `session/compaction.rs:64`; `crates/codegen/xai-grok-config/src/endpoints.rs:126`; `crates/codegen/xai-grok-config/src/compat.rs:138,174-210`; `crates/codegen/xai-grok-shell/src/waterfall.rs:16`; `agent/config.rs:1918-2053,2174-2265` | **Yes** (legacy) | User docs contain zero `GROK_` references, so these are internal APIs rather than documented surface; still a rename hazard. |
| ACP method namespace | Method/notification names are hard-coded `"deepseek-build/..."` literals throughout shell and pager: 621 production occurrences across 116 files (62 are in `pager/src/app/effects/mod.rs`, 60 in `shell/src/agent/mvp_agent/acp_agent.rs`). There is no namespace constant. | Representative: `shell/src/session/commands.rs:532-568`; `shell/src/agent/mvp_agent/acp_agent.rs`; `pager/src/app/effects/mod.rs` | **Yes** | Rename requires a mass string change or a new namespace constant plus migration; not a one-file change. |
| Hard-coded product strings | 941 production occurrences of a `"deepseek-build...` literal (binary name, messages, identities, headers, doc paths) across the tree, vs 132 production uses of `xai_grok_brand::NAME`. | Representative: `sampler/client.rs:40-44`; `pager/src/client_identity.rs:1-2`; `xai-grok-mcp/src/oauth.rs:13`; `pager-bin/Cargo.toml:7-15` | **Yes** | Brand centralization is incomplete. |
| Prompt doc path | `<user_guide>` points the model at `~/.deepseek-build/docs/user-guide/`. | `templates/prompt.md:104` | **Yes** | Hard-coded, not derived from `CONFIG_DIR_NAME`. |
| User docs | 988 `deepseek` mentions across the 26 user-guide files; config reference documents `$DEEPSEEK_BUILD_HOME` and `.deepseek/`. | `crates/codegen/xai-grok-pager/docs/user-guide/*.md` | **Yes** | Docs are part of the rename surface. |
| Client identities | `PAGER_CLIENT_TYPE = "deepseek-build-pager"`, `HEADLESS_CLIENT_TYPE = "deepseek-build"`; MCP OAuth client name `"deepseek-build"`; sampler UA `deepseek-build/<version>`. | `pager/src/client_identity.rs:1-20`; `xai-grok-mcp/src/oauth.rs:13`; `sampler/client.rs:195-198` | **Yes** | Some are tested as brand-derived; MCP OAuth name is literal. |
| Binary/package names | Artifact and `default-run` are `deepseek-build`; package remains `xai-grok-pager-bin` (decision D2 keeps internal names). | `pager-bin/Cargo.toml:7-15`; `pager-bin/src/main.rs` usage | Partial | Internal crate names remain `xai-grok-*`. |

---

## 2. DeepSeek Assumptions to Generalize

Each item is a place where the current tree assumes DeepSeek specifically. The mapping is to the code that would need a provider abstraction or capability check.

1. **One inference endpoint and API-key scheme.** `https://api.deepseek.com`, `DEEPSEEK_API_KEY` / `DEEPSEEK_BUILD_API_KEY`, bearer auth, and loopback placeholders for every other service.
   - `crates/codegen/xai-grok-env/src/lib.rs:21-35`
   - `crates/codegen/xai-grok-config/src/endpoints.rs:112-130`
   - `crates/codegen/xai-grok-models/default_models.json:13-17,58-62,103-107`

2. **One wire protocol.** Chat Completions is the only backend; `ApiBackend` is a marker enum.
   - `crates/codegen/xai-grok-sampling-types/src/types.rs:1145-1180`
   - `crates/codegen/xai-grok-sampler/src/client.rs:1-5,790-905`

3. **DeepSeek-shaped model catalog.** Three DeepSeek entries, 1M context, fixed 65k/32k output, DeepSeek effort menus, 80% auto-compact, and compaction-header flags.
   - `crates/codegen/xai-grok-models/default_models.json:1-144`
   - `crates/codegen/xai-grok-shell/src/agent/config.rs:2824-2904`

4. **DeepSeek prompt framing.** "DeepSeek-powered", "You run on DeepSeek V4", 128-token prefix-cache advice, reasoning-trace replay advice, "the window is large".
   - `crates/codegen/xai-grok-agent/templates/prompt.md:1,121-133`
   - default label at `crates/codegen/xai-grok-agent/src/prompt/context.rs:143`

5. **DeepSeek thinking semantics.** `reasoning_content` streaming and replay/backfill, `thinking: enabled|disabled`, `reasoning_effort: none` meaning no thinking, and thinking-on-by-default.
   - `crates/codegen/xai-grok-sampler/src/stream/chat_completions.rs:189-207,282-297`
   - `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs:184-253,338-346`
   - `crates/codegen/xai-grok-sampling-types/src/types.rs:810-843`

6. **DeepSeek tool-choice restriction.** Required/named tool choices are silently downgraded to `auto` whenever thinking is enabled.
   - `crates/codegen/xai-grok-sampling-types/src/conversation/chat_completions.rs:348-361`

7. **DeepSeek malformed-JSON behavior.** Curly-quote/NBSP repair is applied specifically because DeepSeek emits them in tool-call JSON.
   - `crates/codegen/xai-grok-sampler/src/stream/chat_completions.rs:21-46`

8. **OpenAI-shaped cache accounting with a DeepSeek comment.** The code parses only `prompt_tokens_details.cached_tokens`; it does not parse DeepSeek's documented `prompt_cache_hit_tokens` / `prompt_cache_miss_tokens`. Unless the endpoint also returns the OpenAI-shaped details, cache reads show as zero.
   - `crates/codegen/xai-grok-sampling-types/src/types.rs:537-556` (parser)
   - `crates/codegen/xai-grok-sampling-types/src/conversation.rs:769-809` (accounting comment says DeepSeek reports `prompt_cache_miss_tokens`, but no field maps it)

9. **DeepSeek-specific header scrubbing.** Requests to `api.deepseek.com` lose every non-allowlisted header, including `x-compactions-remaining` and `x-compaction-at`; other hosts keep them.
   - `crates/codegen/xai-grok-sampler/src/client.rs:181-219,920-955`
   - header injection at `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:689-710`

10. **DeepSeek peak-price table and model-name fallback.** Unknown models inherit v4 Pro rates; off-peak is never priced.
    - `crates/codegen/xai-grok-status-line/src/pricing.rs:1-136`

11. **DeepSeek model names in routing.** Fast = `deepseek-flash`, pro = `deepseek-v4-pro`; policy is default-Off and not wired to config.
    - `crates/codegen/xai-grok-sampler/src/model_routing.rs:22-84,184-200`
    - `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:729`

12. **Stale DeepSeek auxiliary model IDs.** Recap/turn-summary default to `deepseek-4.5`; prompt suggestion's non-reasoning alias is `deepseek-4-1-fast-non-reasoning`; compaction's unused default is `deepseek-4.20`. None are in the catalog; they fall back only because call sites check catalog/route membership.
    - `crates/codegen/xai-grok-shell/src/util/config/resolve/session_recap.rs:4`
    - `.../resolve/turn_summary.rs:4`
    - `.../resolve/prompt_suggest.rs:211`
    - `crates/common/xai-grok-compaction/src/intra_compaction/config.rs:208`

13. **DeepSeek-tuned recap window.** Recap caps the window at 500k because "current grok-build / deepseek-4.5 product backends" verified that limit, despite the catalog's 1M.
    - `crates/codegen/xai-grok-shell/src/session/helpers/session_recap.rs:157-163`

14. **grok-build compaction prompt on a DeepSeek model.** The shell always uses the detailed grok-build RL summary prompt (`use_short_prompt = false`); the short self-summary variant is never selected.
    - `crates/codegen/xai-grok-shell/src/session/compaction.rs:1109`
    - `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs:232-262`

15. **DeepSeek-branded surface.** Config dir, project dir, binary, env prefix, headers, prompt doc path, client identities, user-guide docs, and ACP method namespace.
    - `crates/codegen/xai-grok-brand/src/lib.rs:1-64`
    - `crates/codegen/xai-grok-agent/templates/prompt.md:104`
    - ACP literals: `crates/codegen/xai-grok-shell/src/agent/mvp_agent/acp_agent.rs` and `crates/codegen/xai-grok-pager/src/app/effects/mod.rs` (621 production occurrences across 116 files)
    - `crates/codegen/xai-grok-pager/src/client_identity.rs:1-2`
    - `crates/codegen/xai-grok-mcp/src/oauth.rs:13`

16. **DeepSeek-only eval baselines.** The harness is generic, but every measured baseline, default model choice, and prompt experiment is DeepSeek-specific.
    - `docs/TUNING.md` baseline and decisions
    - `scripts/evals/run-baseline.sh`
    - `scripts/evals/prompts/short-deepseek.md`

---

## 3. Missing Harness Features (Not in the Code)

These are absent features, not "configured off." A feature that exists but defaults off is listed in the capability table instead.

1. **Output styles.** No registry, no slash command, no prompt variant selected by a named style, and the headless `init` deliberately omits `output_style`.
   - `crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md`
   - `crates/codegen/xai-grok-pager/src/headless/reducer/messages/tests/init.rs:32`

2. **Micro-compaction / context editing.** There is no token-budget-driven mid-history compaction, no edit/delete tool for prior messages, and no "context editing" API. The request-time tool-result prune (50% window, 3-turn keep, 10-turn hard clear) is the only mechanism.
   - `crates/codegen/xai-chat-state/src/actor/request_builder.rs:107-177`

3. **DeepSeek-native cache usage parsing.** No mapping from `prompt_cache_hit_tokens` / `prompt_cache_miss_tokens`; only OpenAI `prompt_tokens_details.cached_tokens` is read.
   - `crates/codegen/xai-grok-sampling-types/src/types.rs:537-556`
   - `crates/codegen/xai-grok-sampling-types/src/conversation.rs:796-799`

4. **Provider prompt-cache key forwarding.** `ConversationRequest::prompt_cache_key` is set to `None` by the request builder and `ApiBackend::forwards_prompt_cache_key()` is always false for Chat Completions. DeepSeek's automatic prefix cache needs no key, but an explicit-cache provider cannot use this path.
   - `crates/codegen/xai-chat-state/src/actor/request_builder.rs:98`
   - `crates/codegen/xai-grok-sampling-types/src/types.rs:1165-1171`

5. **Automatic model routing, wired.** The policy and classifier exist, but every shell construction uses `Default::default()` (Off) and no config key or CLI flag selects another policy.
   - `crates/codegen/xai-grok-sampler/src/model_routing.rs`
   - `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs:729`

6. **Hard client-side context-window enforcement.** The sampler does not reject a request whose estimated size exceeds the window; overflow is handled after the fact by preflight/compaction or a provider error.
   - `crates/codegen/xai-grok-sampler/src/config.rs:68-70`
   - `crates/codegen/xai-grok-shell/src/session/compaction.rs:2204-2230`

7. **Tokenizer-accurate token accounting.** Everything is bytes/4 plus 765 tokens per image.
   - `crates/codegen/xai-token-estimation/src/lib.rs:9-40`

8. **Per-run USD budget cap.** No USD budget feature; the Messages-compatible headless schema's `error_max_budget_usd` is never emitted.
   - `crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md`
   - no budget flag in `crates/codegen/xai-grok-pager/src/app/cli.rs`

9. **Live provider capability discovery.** Remote `/models` discovery was removed; the catalog is static bundled data plus user config. The `/models` URL survives only in an error message.
   - `crates/codegen/xai-grok-shell/src/agent/model_catalog/mod.rs:1-5`
   - `crates/codegen/xai-grok-shell/src/agent/model_catalog/resolution.rs:374-382`

10. **Per-model capability flags for tool_choice / parallel tool calls / structured output.** The model schema has no such flags; the adapter unconditionally sends tool definitions, tool_choice, and `response_format` when the caller asks. Backend-level `supports_native_schema` is not a model-level check.
    - `crates/codegen/xai-grok-sampling-types/src/types.rs:1160-1172`
    - `crates/codegen/xai-grok-shell/src/agent/config.rs:2907-3038`

11. **Numeric thinking-token budget.** Only a four-value effort menu and the boolean `thinking` switch exist; there is no per-turn thinking budget field.
    - `crates/codegen/xai-grok-sampling-types/src/types.rs:810-843`
    - `crates/codegen/xai-grok-models/default_models.json:28-50`

12. **A separate command type for user command files.** `commands/` files are discovered as skill-like entries and advertised through the skill path; there is no distinct custom-command construct.
    - `crates/codegen/xai-grok-agent/src/prompt/skills.rs:262-318`
    - `crates/codegen/xai-grok-tools/src/implementations/skills/discovery.rs:25-30,77-79`

---

## 4. Verification Notes

- All claims above come from source reading at the `open-build` working tree on 2026-12-11. No test suite, build, or live model call was run for this inventory.
- The shipped default model is `deepseek-flash` (`default_models.json:2`). Older handoff text that says `deepseek-v4-pro` is the default is stale relative to the code; `docs/TUNING.md` records the change.
- The cache-accounting observation is a code-level dependency, not a reproduced measurement. The eval records show nonzero `cache_read_input_tokens` in previous runs, so the endpoint evidently emitted the OpenAI-shaped `prompt_tokens_details.cached_tokens` in those runs. The code has no DeepSeek-native fallback if it does not.
- The `x-compactions-remaining` / `x-compaction-at` catalog flags are real config fields, but the DeepSeek host header filter removes them before the request leaves the sampler. They have no effect against `api.deepseek.com`; they remain effective for a custom proxy host.
- The `DEFAULT_COMPACTION_MODEL_NAME = "deepseek-4.20"` and the auxiliary `deepseek-4.5` / `deepseek-4-1-fast-non-reasoning` defaults are not present in `default_models.json`. Treat them as latent dead defaults, not as working model pins.

---

*Harness analysis: 2026-12-11*
