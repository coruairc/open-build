# opencode Harness Analysis

**Purpose:** an implementable inventory of the opencode coding-agent harness, for generalizing into
`open-build` (our Rust terminal agent, branch `open-build`, milestone v0.2.0).

**Analyzed tree:** `github.com/sst/opencode` (GitHub now points at `anomalyco/opencode`), default branch
`dev`, commit **`3a3ccc2a6059cecd098f807f2ea216869a3ef7e6`**, 2026-12-11, workspace version `2.5.1`.
Shallow clone analyzed read-only at `/tmp/oc-research/opencode`. The repository is MIT-licensed
(`LICENSE`), which matters for the Rust-port recommendation in §5.9.

**Method and confidence:** every mechanic below was read from source at that commit. Confidence is
**HIGH** for "what the code does" (direct file reads), **MEDIUM** for "why" where it is inferred from
comments or naming, and **LOW** where noted. The public docs at `opencode.ai/docs` were checked and are
intro-level and behind the source; the source is authoritative. This tree is a large v2 restructure
(Effect-based services, HTTP protocol, SQLite event log, desktop/web clients, a Rust client and a Rust
AI SDK). Do not assume older opencode write-ups still describe it.

All paths below are relative to the repository root at that commit unless stated otherwise.

---

## 0. Scorecard

| # | Mechanic | Problem it solves | Source anchor | Adopt for open-build |
|---|---|---|---|---|
| 1 | Durable session event log + projection | Crash/restart, multi-client, replayable history | `packages/core/src/bus.ts`, `session/projector.ts` | Yes, in-process (not HTTP) |
| 2 | Turn/step loop with inbox steering | Mid-turn user input, control operations, interrupts | `session/runner/llm.ts`, `session/inbox.ts` | Yes |
| 3 | Typed provider protocol layer | Native Anthropic/Responses without adapter spaghetti | `packages/ai/src/protocols/*` | Yes; consider Rust port |
| 4 | Layered edit matching + miss hints | Failed edits, retry loops, CRLF/quote drift | `tool/plugin/edit.ts` | Yes, high priority |
| 5 | Tool output truncation to files | Huge outputs blowing context | `core/src/tool-output.ts` | Yes, cheap |
| 6 | Measured-anchor compaction with threshold-only swap | Long sessions without cache thrash | `session/compaction.ts` | Yes, core of context work |
| 7 | Prompt-cache policy + prefix stability | Cost/latency, DeepSeek/Anthropic caching | `ai/src/cache-policy.ts`, `model-request.ts` | Yes |
| 8 | Instruction deltas (`initial/changed/removed`) | AGENTS.md changes without rewriting the prefix | `instructions/index.ts`, `session/instruction-state.ts` | Yes, if we support live instruction reload |
| 9 | Agent presets as permission rules (plan/explore/compaction/title) | Read-only modes without a separate mode engine | `plugin/plan.ts`, `plugin/agent.ts` | Yes, cheap |
| 10 | Background subagents with synthetic completion messages | Context isolation, parallel research | `tool/plugin/subagent.ts`, `session/subagent-completion.ts` | Yes |
| 11 | Permission policy algebra (override/fallback, deny>ask>allow) | Composable defaults/agent/session/saved rules | `permission/policy.ts`, `permission.ts` | Yes |
| 12 | Shell permission scanner | Dangerous-command approval that is not substring matching | `shell/scan.ts`, `shell/permissions.ts` | Partial; start smaller |
| 13 | Snapshot/undo via a shadow git repo | Revert a message's file changes | `snapshot.ts`, `session/revert.ts` | Yes, later |
| 14 | Code Mode (`execute` + persistent JS REPL) | Batching, programmatic tool use, fewer turns | `codemode/*`, `tool/plugin/codemode-*` | Spike later, not v0.2 |
| 15 | Full client/server + HTTP API | Desktop/web/remote, multiple clients | `packages/server`, `packages/protocol` | No, for now |
| 16 | models.dev network catalog | Fresh model metadata | `core/src/models-dev.ts` | No; vendor a static catalog |
| 17 | Remote skill pull | Shareable skill packs | `skill/discovery.ts` | No; violates egress rules |

---

## 1. Architecture

### 1.1 One server, many clients

opencode's harness runs in a **background server process**; the TUI, desktop app, web app, and the Rust
`opencode-native` CLI are clients.

- The server owns sessions, providers, tools, permissions, and the database. It exposes a typed HTTP API
  (`packages/protocol/src/api.ts`, groups under `packages/protocol/src/groups/`) plus an SSE event feed
  (`packages/server/src/event-feed.ts`).
- The TUI is a SolidJS app on OpenTUI (`packages/tui/src/app.tsx`) that keeps a client-side store fed by
  the event stream; it does no inference or file editing itself.
- The Rust CLI (`packages/cli-rs`) is explicitly **a client of the TypeScript server**, not a
  reimplementation of the harness. `packages/cli-rs/docs/architecture.md` describes finding/starting the
  server, an HTTP client generated from the protocol, an event-driven store, and parity suites against
  the TypeScript client.
- The server is discoverable and auto-started (`opencode service status`, private local credential);
  `--standalone` runs a private server whose stdin is the lease.

**Why it exists:** multiple frontends (TUI, desktop, web, mobile pairing), remote/machine workspaces,
long-lived sessions that survive a TUI restart, and a stable API for plugins/SDKs.

**Cost:** a lot of machinery (protocol codegen, auth, middleware, event fan-out, service discovery).
For a single-binary personal agent this is overkill at the transport layer.

**→ open-build:** keep the *separation* (harness core vs presentation) but do it in-process: a
`SessionRunner` service that emits a typed event enum, consumed by the TUI, headless JSON emitter, and
tests. We already have `xai-grok-session-events` and ACP stdio. Do **not** build an HTTP server in
v0.2.0. If we later add a remote client, the existing ACP surface is the seam.

### 1.2 Session and message model

The session is a **durable event log with a projection into message rows**.

- Durable events carry an aggregate ID, sequence number, and schema version (`packages/schema/src/event.ts`).
  The bus (`packages/core/src/bus.ts`) writes them to SQLite in a transaction with any local projection
  commit, then publishes ephemeral events to subscribers. Schema upgrades of stored payloads happen in
  one place at decode time (`SessionLegacy`).
- The projector (`session/projector.ts`) folds durable session events into `session` and
  `session_message`/`session_part` rows. Assistant parts are stored as separate rows by default
  (`experimental.part_rows`, default true), so streaming updates do not rewrite the whole message.
- Message types (`packages/schema/src/session-message.ts`): `user`, `assistant`, `synthetic`, `system`,
  `skill`, `shell`, `compaction`, `idle`, `agent-switched`, `model-switched`, `location-switched`.
  An `idle` marker closes a turn and records `succeeded|failed|interrupted`; it is the turn boundary.
- Assistant content is a list of typed parts: `text`, `reasoning`, `tool`, each with optional
  provider-owned `native` metadata. Tool state is a state machine:
  `streaming -> running -> completed|error`, with timestamps and optional result content/metadata.
- Sessions store `cost`, `tokens`, agent/model selection, permission rules, revert state, and parent ID
  (subagents are child sessions). History reads start at the latest completed compaction boundary
  (`session/history.ts`).

**Why it exists:** crash recovery, resumability, auditability, multi-client replay, and a clean place to
attach usage/cost.

**→ open-build:** we already have a typed session event log (`xai-grok-session-events`) and session
persistence. Adopt the *semantics*: (a) every assistant part update is an event, not a rewrite;
(b) store provider-native replay data separately from model-visible content; (c) make turn/idle a
durable marker; (d) keep an append-only message log with compaction as a boundary row, not deletion.
We do not need SQLite event sourcing; a write-ahead JSONL plus periodic snapshot is enough, but the
idle marker and part-level updates are worth copying.

### 1.3 Provider abstraction (models.dev + typed protocols)

opencode has its own multi-provider AI SDK (`packages/ai`, mirrored in Rust at `packages/ai-rs`):

- **API kinds**: `language`, `image`, `speech`, `transcription`, `video`, `decision`, `embedding`
  (`packages/ai/src/api.ts`). A provider declares which APIs it serves; each API is a typed wire
  protocol with its own options, compatibility flags, capabilities, and streaming decoder.
- **Provider** (`packages/ai/src/provider.ts`): a plain-data factory from connection settings
  (`apiKey`, `baseURL`, `headers`, `body`, `native`) plus API declarations. A provider's models come
  from a generated models.dev catalog (`providers/catalog/*.json`) or an explicit `Definition`.
- **Model** (`packages/ai/src/model.ts`): plain data carrying kind, IDs, the API (host facts), auth,
  options, capabilities, compatibility, limits, cost, modalities. There is no class; spread to modify.
- **Protocols**: `openai-chat.ts`, `openai-responses.ts`, `anthropic-messages.ts`, `gemini.ts`,
  `bedrock-converse.ts`, `cohere-chat.ts`, `mistral-chat.ts`, `zai-chat.ts`, inter alia. Each lowers
  canonical messages/tools to its wire shape and decodes SSE into canonical `StreamEvent`s.
- **models.dev** supplies the catalog (`core/src/models-dev.ts`): only fields opencode reads are decoded;
  unknown model/API entries are skipped rather than failing the catalog. A bundled snapshot
  (`models-dev/snapshot.txt`, ~10 MB JSON) is used when the network fetch is unavailable or disabled.

**Why it exists:** one agent loop over many providers, with per-model capabilities and compatibility
flags instead of scattered `if provider == ...`.

**→ open-build:** this is the correct shape for our v0.2.0 provider registry. Concretely: define
`ApiKind`, `ProviderSpec`, `ModelSpec { id, provider, api, auth, capabilities, compatibility, limits,
cost, modalities }`, and protocol implementations behind `trait LanguageApi`. Keep the provider's
`baseURL` mandatory for custom hosts (`requireBaseURL`) so a key is never sent to a default host by
accident. Vendor a static catalog; do not fetch models.dev (egress rule).

### 1.4 Streaming and event bus

- The provider stream emits canonical events: text/reasoning deltas, tool-input deltas and errors,
  tool calls, finish, usage. `session/runner/publish-stream-event.ts` folds them into durable session
  events and live deltas. Deltas are batched at 100 ms.
- The stream reader consumes to the end, not just the finish event, so the response can be reused.
  Per-source ordering is preserved (provider events vs each tool fiber), and consumers fold by
  ID/ordinal rather than global position.
- The bus persists durable events and fans out ephemeral ones; the SSE feed drops a subscriber that
  overflows its 4096-event queue and the client resynchronizes on `server.connected`
  (`packages/server/src/event-feed.ts`).
- OpenTelemetry-style spans annotate model/provider, first-output ms, finish reason, token counts,
  cache read/write, and cost (`session/runner/step.ts:323-335`); no external telemetry sink is required.

**→ open-build:** our sampler already streams. Add: (a) canonical stream event enum shared by all
protocols; (b) per-source ordering with a deterministic fold; (c) first-token latency, cache-read/write,
and cost on the step record; (d) batched UI deltas at ~50–100 ms. We have an egress constraint, so
spans stay local or are disabled by default.

### 1.5 Execution model (concurrency, steering, crash claims)

This is one of the strongest parts of the tree and easy to miss:

- One **run coordinator per session** serializes execution (`session/run-coordinator.ts`). A wake
  starts one fiber; a doorbell rung during a drain makes it drain again instead of ending. Different
  sessions run concurrently.
- A turn begins by writing a **durable claim** in the same transaction as the start event
  (`session/execution.ts`). A terminal releases it; a shutdown interruption preserves it so the next
  server resumes the turn. A claim with no terminal is the signature of a crash; recovery is a
  database property, not a shutdown hook.
- The **inbox** (`session/inbox.ts`) is a durable queue of user prompts, synthetic notices, compaction
  requests, and location moves. Delivery is `steer` (delivered before the agent's next model call) or
  `queue` (waits until the turn ends). A boundary's "reach" decides whether it may take a steer, a
  control item, or a queued prompt.
- Interruption distinguishes `user` from `shutdown`; tool calls get a cooperative `cancel` signal and
  are interrupted after 5 seconds if they do not settle (`runner/step.ts:485-517`).

**→ open-build:** adopt per-session serialization plus a durable inbox. It fixes the common failure
where a user types during a tool call and the message is lost or interleaved. Our existing session
loop can add `Delivery::{Steer, Queue}` and a "drain again" doorbell without a service framework.
Crash claims are worth it if we keep sessions on disk; otherwise at minimum mark interrupted tool
calls on startup (`settleStaleToolCalls`, §2.8).

### 1.6 TUI

The TUI is a thick client: SolidJS + OpenTUI, a client store with revision-based change tracking,
session tabs, dialogs, prompt editor with history/stash/frecency, permission and question dialogs,
diff and tool renderers, themes, keybinds, command palette. A `mini` mode renders in the scrollback.
The Rust client reproduces the TUI with parity cell fixtures.

**→ open-build:** we have a full-screen TUI and a minimal mode. Borrow the *surfaces* rather than the
stack: context-usage view, permission dialog with a diff preview, todo panel, background-job list,
session tabs, model/agent switcher, and a "retry scheduled" indicator. The Rust TUI is not a model for
our architecture.

---

## 2. Agent loop

### 2.1 Turn = drain, step = one model call

`session/runner/llm.ts:91-249`:

```
drain(session):
  if no eligible inbox item: complete
  settle stale compactions and stale tool calls from a prior process
  loop:
    boundary = inbox.reach(position)
    if control item (compaction | move): handle, continue
    if idle boundary and no new input: run idle hook, complete
    ready = prepare context + promote inbox item(s)
    if ready: runStep(context, step)
    step++
    position = continuing ? Continue(step) : BetweenTurns
```

- `prepareContext` resolves the session's agent, model, tools, instruction sources
  (`session/context.ts`), then `loadContext` reads history and the system prompt.
- A **step** is one model request plus its tool calls. `runStep` loops over attempts until a step
  completes, retries, compacts, or needs continuation (`session/runner/llm.ts:277-486`).
- The loop continues to another step if the assistant produced tool calls or `needsContinuation`;
  it ends the turn when the assistant produced no tool calls (or an `endsTurnTool` was called, or the
  step allowance is exhausted).

**→ open-build:** formalize three layers in `xai-grok-shell`: `turn` (drain), `step` (one request),
`attempt` (retry unit). Most harness bugs come from conflating them. Keep the step result a typed
enum: `Completed { needs_continuation } | Retry | Compacted | TrimMedia | RequireSignature |
OutputLimit | RecoverFull`.

### 2.2 Request assembly

`session/model-request.ts:449-675` builds each request:

1. Select agent, model, tools, instructions.
2. Run `session.context` plugin hook on system/messages/options/tools (deep-copied tool schemas).
3. Build canonical request: stable system parts, messages, tool definitions sorted by name
   (`tool.ts:693-695`), `toolChoice`, generation options, `native` provider options.
4. Add HTTP headers: session ID, parent session ID, affinity (`x-session-affinity`, `X-Session-Id`,
   `x-opencode-*`), User-Agent.
5. Set `affinity` for body-level cache keys and `cache.ttl` if the model has one.
6. Bound media (see §4.9), strip stored metadata, apply unsupported-media replacements.
7. Run `session.model.request` hook (can change base URL/headers) and optional `http.request` /
   `http.response` hooks.
8. Provide `executeTool` bound to this request's tool snapshot, so a tool call executes against the
   definitions the model actually saw.

System prompt (`session/runner/system-prompt.ts` + `runner/prompt/system.txt`) is intentionally tiny
(16 lines): harness conventions, Markdown rendering, `<system-update>` and `<background-result>`
semantics, parallel tool calls, communication, "match surrounding code", "treat unfamiliar changes as
user work". Tool-specific guidance is injected only if the tool exists (shell/edit/write lines).
Agent-specific `system` replaces it; `instructions` are appended as a separate system part.

**→ open-build:** our prompt template is much larger and DeepSeek-specific. The transferable idea is
**tool-conditional guidance and a small stable base**, with agent instructions as a separate system
part. This reduces prompt churn and makes prefix caching easier. Also adopt stable tool ordering and
"execute against the snapshot the model saw" — plugins/agents can change tools between steps.

### 2.3 Tool execution in a step

`session/runner/step.ts:83-438`:

- The provider stream is consumed; for each non-provider-executed tool call, a fiber starts
  immediately. Tool calls run **concurrently** (subject to the model's parallel-call choice and each
  tool's own locking). Local execution starts only after the `Tool.Called` event is published.
- Each tool result is truncated (`ToolOutput.truncate`) before being published and appended to history.
- A `Tool.Error` becomes a model-visible error result with the same truncation; the step continues.
- A tool may be an `endsTurnTool` (Code Mode structured output); a successful call ends the turn
  without another model step.
- On the last step of an agent's allowance, all tools except `endsTurnTool` are refused with
  "Tools are disabled on the last step." and the model is prompted to summarize.
- Parallel tool calls are an explicit model-facing instruction, not a scheduler trick.

**→ open-build:** our tool runtime should run calls concurrently where safe, but keep file mutations
serialized per path and shell commands serialized per workspace (opencode does per-file locks and a
shell pool). Add the "last step" refusal and the end-turn tool concept.

### 2.4 Inbox: steering vs queueing, control items

`session/inbox.ts` and `packages/schema/src/session-inbox.ts`:

- `delivery: "steer"` is delivered before the agent's next model call, even mid-work.
  `"queue"` waits until the current work finishes, then delivers one queued item at a time.
- Control items: `compaction` (manual `/compact`) and `move` (switch working directory).
- The boundary "reach" prevents a continued turn from consuming a queued prompt, while an idle
  boundary may take one. This avoids reordering user intent.
- A prompt is persisted in the inbox before it is admitted, so a crash does not lose it.

**→ open-build:** map to our session input queue. We likely already have interleaving via ACP; add
explicit delivery semantics and persist before admission. This is the fix for "typed while tools were
running".

### 2.5 Permissions in the loop

`core/src/permission.ts` and `permission/policy.ts`:

- Rules are `{ action, resource, effect: allow | ask | deny }` with wildcard matching.
- Evaluation is **last match wins** within a layer. Layers: agent permissions, then session permissions
  (`override`). Saved "always allow" approvals are a **fallback** that only settles `ask`, never
  overrides an explicit deny or allow.
- Across multiple resources, effects combine with `deny > ask > allow`.
- Default is `ask`. Built-in agents start from `allow *` with `.env` reads set to `ask` (and
  `.env.example` allowed).
- A permission request is published on the bus; the client answers. A plain decline is thrown as a
  **defect** so tool-level `mapError` cannot swallow it; it resurfaces at the execution boundary and
  stops the turn. A decline **with feedback** (`CorrectedError`) stays typed, is converted to a
  `ToolFailure`, and the model continues with the user's correction.
- `Permission.allows` answers without asking; tools use it to decide whether they may reveal file
  contents in an error hint (edit's miss hint).
- Managed policies (MDM/registry) are split out and load first because policy statements evaluate
  earliest-loaded first, so a managed deny outranks user/project policy; unattended rules (automations)
  turn `ask` into `deny` unless explicitly allowed. Managed settings, separately, are the highest-priority
  config layer.

**→ open-build:** our permission system already has rules and dangerous-command detection. Add the
override/fallback algebra and, importantly, the **corrected-error** path: "no, do X instead" should
reach the model as a tool failure, not abort the turn. Keep a saved-approval store keyed by
action/resource. Plan mode falls out of this (§6.5).

### 2.6 Failure taxonomy and recovery matrix

`session/to-session-error.ts`, `session/runner/step.ts:255-388`, `packages/ai/src/provider-error.ts`:

| Failure | Detection | Recovery |
|---|---|---|
| Context overflow | provider message patterns (huge list incl. DeepSeek/Z.ai/Tencent) | Compact and retry the step; only before output started |
| Payload too large | body/byte patterns, 413 | Trim media then retry; then compact; then send transcript as text |
| Media limit | "too many images/videos/pdfs" patterns | Learn tighter media bounds, trim, retry (max 4) |
| Invalid reasoning signature | "invalid signature in thinking block" | Drop unsigned thinking / require signatures, retry once |
| Network `retry-full` / `rotate-and-retry-full` | provider error recovery hint | Retry the whole request from scratch |
| Interrupted stream | network read error or incomplete SSE | Retry if no output started; otherwise fail with partial |
| Rate limit / provider overloaded | status/code | Backoff, honor `retry-after` (capped 15 min) |
| Content filter | finish reason or typed code | Surface a typed content-filter error, no retry |
| Unknown finish | finish `"unknown"` | Treat as provider error |
| Malformed tool input | tool-input error event | Return a model-visible "reissue with valid JSON" result |
| Incomplete tool input (length) | stream ended by length | Return "arguments not completed; split the call" |
| Missing tool result | provider omitted a result | Synthesize `tool.result-missing` |
| User decline | permission defect | Stop the turn (or continue if corrected feedback) |
| Crash/interrupt | process death or interrupt | Settle running tools as aborted on resume, settle stale compactions |

**→ open-build:** this table is directly portable. Our DeepSeek adapter already repairs quotes and
handles `reasoning_content`; the broader pattern list and the *recovery action per class* are the
improvement. Put classification in the adapter, policy in the turn loop.

### 2.7 Retry policy

`core/src/model-retry.ts`:

- General: exponential from 2 s, capped at 10 s per gap, 10 retries, jittered (~84 s total).
- `retry-after` (rate limit/provider) is honored, capped at 15 minutes.
- Network-unreachable codes (`ENOTFOUND`, `EAI_AGAIN`, `ENETUNREACH`, `EHOSTUNREACH`, `ENETDOWN`) get a
  separate budget: 2 s to 30 s gaps for up to 1 hour, not consuming the general allowance.
- Certificate failures never retry (trust store must change).
- Timeouts are capped to 3 retries because each already waited minutes.
- One-shot generations retry only when the provider clearly did not run the request (rate limit, 503,
  529, not-sent network error); a buffered model call retries from scratch so failed attempts never
  contribute output.

**→ open-build:** replace our fixed retry with this classifier. It is a small, high-value change and
matters for DeepSeek queue waits and Anthropic overloads. Also cap a hostile `retry-after`.

### 2.8 Interrupts, restarts, stale settlement

- On startup of a drain, `settleStaleToolCalls` marks any `streaming`/`running` tool part as failed
  with "Tool execution interrupted", including the child session ID for subagents, and settles an
  open assistant message (`runner/llm.ts:518-542`).
- `settleStaleCompactions` marks a `running` compaction as failed ("compaction.interrupted").
- A shutdown interruption preserves the execution claim so the next server resumes the turn; a user
  stop releases it.
- Tool fibers are interrupted after a cooperative 5 s window; a tool that saved work may exit by
  interrupt during a handoff without failing the step.

**→ open-build:** if we resume sessions, implement the same startup reconciliation. It prevents the
"assistant message stuck streaming forever" bug that users see after a kill.

### 2.9 Output limit and step limit

- Output limit is fitted to the room left in the context window (`model-request.ts:104-113`):
  `min(catalog_output or 32k, 256k, max(1024, window*(1-1%) - measured - estimated*1.15))`.
- If the finish reason is `length`, the harness sends a synthetic user message: "Your last response hit
  the output token limit... Break the remaining work into smaller pieces." and continues the step.
  Two consecutive length continuations are allowed; a third fails with `output-limit`.
- Agent `steps` limit: on the last step, tools are refused and the model gets "This is your last step:
  tools won't run. Reply with what you did, what's left, and what to do next." (or the Code Mode
  variant).

**→ open-build:** we have step limits partly; add output-limit continuation and the exact last-step
message. This is cheap and reduces dead-end truncations.

### 2.10 Mapping to our Rust loop

| opencode concept | open-build landing zone |
|---|---|
| `SessionRunner.drain` | `xai-grok-shell` turn loop (`session/acp_session_impl/`) |
| `SessionStep.attempt` | new typed attempt enum around the sampler call |
| `SessionInbox` | session input queue; add `Delivery::{Steer,Queue}` |
| `SessionRunCoordinator` | one running turn per session, doorbell to re-drain |
| `SessionContext.select/load` | existing context assembly in `xai-chat-state` + shell |
| `SessionModelRequest.prepare` | request builder in shell/sampler; split pure assembly from transport |
| `SessionRunnerRetry` | retry module in sampler or shell, with error classifier |
| `Tool.Snapshot.execute` | `xai-tool-runtime` dispatch, capturing definitions per request |
| durable claim | session record `in_flight` flag + startup reconciliation |

---

## 3. Tool set and tool design

### 3.1 Inventory

Built-in plugins under `packages/core/src/tool/plugin/`:

| Tool | Purpose | Notes |
|---|---|---|
| `read` | Read file/dir, images, PDFs | 2000 lines / 50 KiB page; line-numbered; paging |
| `write` | Create/overwrite a file | No read-before-write; UTF-8 only; BOM preserved |
| `edit` | Exact string replace | Unique match by default; multi-tier matching; hints |
| `patch` | Multi-file apply_patch | `*** Begin Patch` grammar; add/delete/update/move |
| `shell` | Run a shell command | 2 min default; timeout → background; full output file |
| `grep` | ripgrep content search | Literal/regex, include glob, limit |
| `glob` | ripgrep path search | Hidden files option |
| `todo` (`todowrite`) | Session todo list | Off by default (`OPENCODE_FLAGS=todo`) |
| `subagent` | Child session agent | Always background; sessionID; follow-ups |
| `question` | Ask the user structured questions | Options + free-text; recommended first |
| `skill` | Load a skill's instructions | SKILL.md body + files as virtual FS |
| `webfetch` | Fetch URL as text/markdown/HTML | Markdown default |
| `websearch` | Web search via configured integration | Hidden when unavailable |
| `cancel` | Cancel background jobs/subagents | Only caller's own work |
| `session-search` | Search past sessions | Experimental |
| `session-interrupt` | Stop another session | Experimental |
| `cd` | Change working directory | Location-scoped |
| `artifact`, `automation`, `machine`, `cross-session`, `env-secret`, `image-generate`, `video-generate`, `classify`, `opencode` (self-help), `codemode-*` | Specialized/experimental | Not core to a first port |

MCP adds one namespaced tool per discovered server tool (`<server>_<tool>`), plus resources/prompts;
MCP tools follow the same execution/permission path (`core/src/tool/mcp.ts`).

### 3.2 `edit`: the most important tool to copy

`packages/core/src/tool/plugin/edit.ts`.

Input is `{ path, oldString, newString, replaceAll? }`. Rules:

- Reject identical strings; reject empty `oldString` ("use write").
- By default `oldString` must match **exactly once**; multiple matches fail with a message telling the
  model to add context or set `replaceAll`.
- Matching tiers, in order:
  1. Exact match on an **LF view** of the file.
  2. If no exact match, retry with typographic normalization: curly quotes → ASCII, dash variants → `-`,
     non-breaking/unicode spaces → space.
  3. If still none, match **line-wise** ignoring trailing whitespace per line (and handling a trailing
     newline precisely).
- CRLF/mixed endings: match against the LF view, then map offsets back to the source; replacement
  lines take the line endings of the regions they replace (LCS alignment), so untouched bytes stay
  untouched. An edit whose old/new differ only in `\r` is treated as an explicit line-ending change and
  applied to exact bytes.
- Read output line prefixes (`1: ...`) must not appear in old/new; the description says so and the
  matcher will simply miss if they do.
- On a miss, `missHint` (only if reading the file is permitted) returns either:
  - "newString is already in the file, so this edit may already be applied." (when the replacement is
    already present), or
  - the closest 12 lines, numbered like Read output, found by whitespace-insensitive line voting; only
    the span from first to last matched line is shown, so padding the oldString cannot reveal lines
    after it.
- Permission: an `edit` action with a diff preview. The file is re-read under a per-path lock, the
  replacement is computed, the diff is shown, then committed and formatted.
- The result reports the number of replacements and a per-file diff in metadata.

**Why it matters:** this single tool determines whether coding sessions converge or loop. The tiers
cover the two most common model errors (typographic drift, trailing whitespace) without silently
changing unrelated content; the "already applied" hint stops duplicate-edit loops; the unique-match
default prevents mass unintended replacements; the miss hint avoids a full re-read.

**→ open-build:** port this behavior to `xai-grok-tools`. Our adapter already repairs typographic
quotes in *tool-call JSON*; this extends the same tolerance to *file content*. Implement a pure
`find_matches` module with tests for: exact, curly quotes, en/em dashes, NBSP, trailing whitespace,
CRLF, mixed endings, multi-match, already-applied, and line-prefix contamination. Use a per-path async
mutex around read/authorize/write.

### 3.3 `read`: line-numbered pages and instruction discovery

`packages/core/src/tool/plugin/read.ts` and `tool/read-filesystem.ts`:

- Text pages are 2000 lines and 50 KiB, whichever comes first; output is `Read file X, lines A-B`
  followed by `<line>: <content>`; truncation adds `[Output truncated. Continue reading with offset: N]`.
- A single oversized line is excerpted (first 2000 chars) with a notice; a Code Mode script gets an
  error instead because it expects exact text.
- Directories list entries one per line, paged.
- Images/PDFs are attached as file content with a "read successfully" text; unsupported media types are
  rejected with an explanation.
- After a successful read, it discovers `AGENTS.md`/`CLAUDE.md` walking up from the target and injects
  them as **durable synthetic instructions** (`SessionInstructions.discover`). Discovery failures never
  fail the read.
- Missing paths get fuzzy suggestions: case-insensitive/same-stem/typo tiers (edit distance bounded),
  a "reroot" check for paths written from the wrong project root, and the nearest existing parent folder
  when a folder is missing.
- Path aliases: a case-insensitive filename match is used when exactly one candidate exists (helps macOS).
- Skill URIs (`skill://...`) get a virtual filesystem so the model can read a skill's files.

**→ open-build:** adopt line numbering, paging, and the missing-file hints. The "read triggers
AGENTS.md discovery" behavior is unusual but valuable: it means an AGENTS.md is loaded when the model
actually enters that directory, not only at session start. If we implement it, make it idempotent and
emit an instruction-delta event.

### 3.4 `write` and read-before-write

`tool/plugin/write.ts`, `file-write.ts`, `file-mutation.ts`:

- `write` overwrites after resolving the path, requesting `external_directory` approval when outside the
  Location, then `edit` approval with a diff preview (added vs modified). Parent directories are created.
- **There is no read-before-write enforcement.** A model can overwrite a file it never read, subject
  only to permission. The exact-match requirement in `edit` is the de facto staleness guard: if the file
  changed since the model read it, the oldString usually misses.
- Files must be valid UTF-8 to be edited as text; invalid UTF-8 is refused with an explanation rather
  than replacing bytes with U+FFFD.
- An existing UTF-8 BOM is preserved; at most one BOM is written.
- Writes are direct `writeFileString` under a per-path lock (`util/src/fs-util.ts:107,127`). I found no
  temp-file-and-rename atomic write on this path. That is a gap we should close in Rust.
- After writing/editing, a configured formatter runs on the file (`formatter.ts`); formatter failure is
  logged and ignored. Formatting runs before the diff shown/recorded is finalized, so the model sees the
  formatted result.

**→ open-build:** we should enforce read-before-write more strongly than opencode if we care about
safety, or at least record `(mtime, size, hash)` at read and refuse `write` when the file changed since
then. Use atomic temp+rename with fsync for writes; preserve BOM; refuse invalid UTF-8. Keep the
permission diff preview.

### 3.5 `patch`: apply_patch for GPT-5-class models

`tool/plugin/patch.ts`:

- Input is freeform lark grammar: `*** Begin Patch`, then `*** Add File`, `*** Delete File`,
  `*** Update File` (with optional `*** Move to:`), `@@` hunks with ` `/`-`/`+` lines, `*** End Patch`.
- Parses and verifies all hunks before applying; supports per-file locks and multi-file operations;
  reports completed files on a later failure.
- The model policy hides `edit`/`write` and exposes `patch` for GPT-5+ models, and the reverse for
  everyone else (`tool/model-policy.ts`). This is explicit model-adaptive tool selection.

**→ open-build:** implement patch or at least model-conditional tool exposure. DeepSeek models do better
with exact edit in our evals; OpenAI GPT-5-class models are trained on apply_patch. Make this a
capability in the model catalog (`preferred_edit: patch | edit`) rather than a hardcoded ID check.

### 3.6 `shell`: execution, background, truncation, permissions

`tool/plugin/shell.ts`:

- Input `{ command, workdir?, timeout?, background? }`. Default 2 minutes. When a foreground command
  exceeds its timeout it is **moved to the background**; a background command that exceeds it is stopped.
- Output schema includes `exitCode`, `signal`, `killed`, `truncated`, `fullOutputPath`, `pid`,
  `wallTimeSeconds`, `output` (combined stdout+stderr). There are no separate streams.
- Full output is written to a retained file; the model gets a bounded preview and the path.
- Background calls return immediately with `shellID` and a notice: "You will be notified automatically
  when the command finishes... DO NOT poll." Completion arrives as a `<background-result>` synthetic
  message, and the `cancel` tool can cancel it.
- `OPENCODE_SESSION_ID` is set for the command.
- Code Mode commands never move to background; they have a 10-minute default and 2-hour max, and a
  timeout stops them.
- Interruption asks the command to stop; after 500 ms the call settles with output so far.
- Permission analysis (`shell/permissions.ts`) parses the command with a **2585-line portable shell
  scanner** (`shell/scan.ts`, `parse.ts`) covering bash/zsh/PowerShell quoting, substitutions,
  redirections, `cd`, and command prefixes (`git status`, `npm run`, ...). It derives:
  - the directories the command touches (for `external_directory` approval),
  - a permission resource per command, with a save pattern,
  - and refuses to analyze when it cannot (heredoc, dynamic execution, etc.).
  If a shell deny rule exists and the scanner cannot analyze the command, the call is refused with
  "rewrite it without eval or other dynamic execution"; otherwise it asks for unrestricted directory
  approval and does not save a pattern.
- The description tells the model not to chain commands with separators to keep output readable, and to
  prefer dedicated tools.

**→ open-build:** this is a lot. Phase 1: port the *behavior* (timeout → background, combined output,
full-output file, session ID env, no-poll instruction) and keep our existing dangerous-command
detection. Phase 2: add a shell parser (tree-sitter-bash or `brush-parser`) to derive command prefixes
and touched directories; refuse unparseable commands when a deny rule is configured. Do not regex-match
raw command strings for approval; it is both bypassable and noisy.

### 3.7 `grep` and `glob`

- ripgrep-backed, with a default search limit, per-line max chars, submatch counts, and a concise
  output format (`path:`, `  Line N: text`). Truncation notice suggests narrowing.
- Both ask for permission on the pattern, not the files, and record search metadata for the UI.
- Hidden files excluded by default in `glob`.

**→ open-build:** if we wrap ripgrep, match this output format and truncation behavior; it is
token-efficient and familiar to models.

### 3.8 `todo`

`tool/plugin/todo.ts` + `todowrite.txt`:

- Whole-list replacement: `{ todos: [{ content, status: pending|in_progress|completed|cancelled }] }`.
- Result summarizes counts and names in-progress items; todos are stored in metadata for the UI.
- Description: use for 3+ step tasks or when the user gives several tasks; skip for a single simple task;
  send the full list every call; mark in_progress when starting and completed as soon as done; only call
  when the list changes.
- **Off by default** at this commit (experimental flag `todo`), opt-in via `OPENCODE_FLAGS=todo`.

**→ open-build:** enable it by default. The strict usage guidance matters more than the tool; a todo
list that the model updates too often is noise.

### 3.9 `question`

- Structured multiple-choice questions with optional multi-select; a free-text option is added
  automatically; recommended option first and labeled "(Recommended)".
- Permission-gated; rendered as a form in the TUI.
- A plain dismissal stops the turn (defect tunnel). A dismissal **with a message** becomes a normal
  `ToolFailure` so the model continues with the feedback.

**→ open-build:** a good fit for permission-adjacent UX; implement with our existing permission prompt
infrastructure. The corrected-feedback path is the valuable part.

### 3.10 `subagent` / task

`tool/plugin/subagent.ts`:

- Input `{ agent, description, prompt, model?, sessionID? }`. Agents have modes `primary`, `subagent`,
  `all`; a primary agent cannot run as a subagent. A depth limit (default 1) is configurable.
- **Always background**: returns `{ sessionID, status: "running", output: "..." }` immediately. The
  parent receives a `<background-result kind="subagent">` synthetic user message each time the child
  goes idle, including after follow-up work.
- The description explicitly says: do not sleep, poll, or duplicate work; continue with non-overlapping
  tasks or end the response.
- Follow-ups pass the same `sessionID`; a follow-up to a running child joins its current run.
- `model` is discouraged unless the user asked; model IDs are `provider/model[#variant]`.
- The child is a real session with its own agent, model, permissions, and history; its cost/usage roll
  up where configured.

**→ open-build:** we already have subagents (Flash for research). Adopt: child sessions as durable
sessions; background-by-default with a completion message; follow-up by session ID; a default depth of
1; and a read-only `explore` preset. This is the single biggest improvement for long tasks after
compaction.

### 3.11 `skill`

- Skills are directories with `SKILL.md` (plus files). The skill tool loads the body and returns the
  directory plus content; files are readable through `skill://` URIs.
- Available skills are injected as an instruction list with `<id>/<name>/<description>`; changes are
  rendered as deltas ("new skills", "changed", "no longer available").
- Permission action `skill`, resource = skill ID; auto-invokable unless `autoinvoke: false`.
- Discovery: local directories (config `skills` paths, `.opencode` dirs, global config, `~/.agents`,
  `~/.claude` compatibility), plus optional remote index pull (we will not use remote).

**→ open-build:** implement local SKILL.md discovery and a skill tool. It is a cheap way to package
workflows (e.g., "run the eval suite", "release dry run") without bloating the system prompt.

### 3.12 Tool policy by model

`tool/model-policy.ts`:

- Hide `websearch` when no search integration is configured.
- In full Code Mode, hide `glob`, `grep`, `webfetch` (the program's shell/fetch globals cover them).
- GPT-5+ (not `-oss`, not GPT-4) uses `patch`; others use `edit` + `write`.
- `Tool.snapshot` captures definitions sorted by effective name; tools can opt out of Code Mode.

**→ open-build:** add a `ToolPolicy` layer keyed by model capabilities, not just provider. Our catalog
should carry `preferred_edit`, `supports_parallel_tools`, `supports_freeform`, `websearch_available`.

### 3.13 LSP and formatters (important honest finding)

- **LSP is not integrated at this commit.** The config schema exists (`config.lsp`), an `lsp.updated`
  event type exists, but the code has TODOs:
  - `tool/plugin/edit.ts:274`: "Add LSP notification and diagnostics after LSP runtime exists."
  - `tool/plugin/write.ts:31`: same.
  - `file-mutation.ts:191`: "Notify LSP and collect diagnostics after LSP runtime exists."
  So older opencode releases may have had post-edit diagnostics; this v2 tree has not restored them.
- **Formatters are integrated.** After a write/edit, `formatter.ts` runs configured formatters by file
  extension, silence on failure, and the formatted text is used for the resulting diff. Config supports
  built-in formatters and overrides.

**→ open-build:** our Phase 4 wants LSP diagnostics. We would be ahead of this tree by implementing it.
Design: after edit/write, run the language server's didChange, wait briefly for diagnostics, and
return a compact diagnostics summary in the tool result (errors/warnings with file:line). Make it
optional and time-bounded; never fail the edit because the LSP is slow. Formatters should run like
opencode's (after write, before result), with a timeout and no failure propagation.

### 3.14 Tool output bounding

`core/src/tool-output.ts`:

- Default limits 2000 lines and 50 KiB. The preview cuts at the line or byte limit, whichever comes
  first, and never ends on a line break.
- Full text is written to `global data/tool-output/tool_<id>` with 7-day retention; the result metadata
  carries `truncated` and the path; the model text tells it where the full output is.
- A tool that already set `metadata.truncated` is left alone.
- This bounding is applied **after** a tool executes and before the result is recorded, so the model and
  history see the same bounded text.

**→ open-build:** implement exactly this. It is the cheapest way to stop a single `cargo test` or
`grep` from destroying a session. Put the retention sweep on session start, not a timer.

---

## 4. Context management

This is where opencode is strongest and where the most transferable design work lives.

### 4.1 Measurement: measured anchor + estimate since

`SessionCompaction.estimatePrompt` (`session/compaction.ts:1193-1226`):

- Find the most recent assistant message whose provider-reported token usage came from the **same
  provider** and is valid. That usage covers `input + cache.read + cache.write + output + reasoning`.
- Everything after the anchor is estimated at **4 characters per token** (3.5 for code/schemas in the
  context-usage view).
- The estimate is `{ measured, estimated }`; total = sum. If there is no anchor, everything is estimated.
- The anchor must match the current model, variant, and agent for `measuredPrompt` to be trusted;
  otherwise it falls back to estimation (a model switch invalidates the measurement).

**Why:** providers do not give a token count for the current request; the last response's usage is the
only real measurement. Anchoring avoids drifting estimates over a long session.

**→ open-build:** we already record usage per response. Add the same `(measured, estimated)` pair and
require model/variant/agent equality before trusting the anchor.

### 4.2 Fitting the output limit

Already described in §2.9. The output limit is recomputed for each request from the input estimate, with
1% headroom and an estimate error allowance of 15%. It never asks for more than 256k and never less than
1024 (unless compaction is off and the window is already full).

**→ open-build:** our headless/TUI currently uses fixed catalog output limits. Fit them; it prevents
"input + requested output > window" rejections that look like random provider failures.

### 4.3 Compaction policy and trigger

`session/compaction.ts`:

- Settings: `{ auto: true, keep: 15_000, background: true, buffer? }`. `buffer` is a share ("20%") or
  tokens kept free; unset keeps 15% of the window, with a 16k floor when the window is at least 32k
  (smaller windows cannot spare 16k).
- Ceiling = `input_window - max(15% of window, 16k when the window is at least 32k)` (or the configured
  buffer). Auto compaction is **due** when `measured + estimated >= ceiling`.
- Auto compaction never runs if the estimate says it fits; manual `/compact` runs regardless.
- On overflow (provider rejected the request), the first attempt aims at 85% of the rejected request's
  estimate, then 70%, 50%, 35% on repeated rejection (because the estimate ran low).
- Compaction keeps the newest `keep` tokens (default 15k) verbatim beside the summary; the kept range
  starts at a message boundary and is referenced by `metadata.keepID` rather than duplicated.
- History reads start at the latest completed compaction; the summary is injected as a user message
  wrapped in `<conversation-checkpoint>`, with `<summary>` and an optional `<recent-context>` block.

**→ open-build:** our compaction exists but likely triggers by a simpler threshold. Adopt the ceiling
formula, the measured anchor, and the kept-tail-by-ID approach. The transcript store
(`xai-compaction-transcript`) is the natural place for kept text and the checkpoint wrapper.

### 4.4 Summary generation

- Prompt is a fixed template: Objective, Requirements, Decisions, Work State (Completed/Active/Blocked),
  Next Move, Relevant Files (max 15), Important Context. Rules: terse bullets, preserve exact paths,
  symbols, commands, errors, URLs, identifiers; carry forward only unanswered user requests; preserve
  workflow state (uncommitted/committed/pushed/review/merged); never mention that context was compacted.
- If a prior checkpoint exists, the prompt asks to **update** it, with explicit rules: newer history
  wins; preserve prior info unless contradicted/resolved; reconcile Work State and Next Move.
- If the response does not contain the required headings, one nudge is sent; a second failure is a
  compaction error. A content-filtered or length-truncated summary is unusable.
- The compaction model can differ: a hidden `compaction` agent can set a cheaper model; otherwise the
  session model is used.
- A compaction hook can supply the summary itself, skipping the model call.

**→ open-build:** copy the template and the update semantics almost verbatim. The "facts the next agent
cannot easily find" section is exactly what our session resume needs. Use a cheaper model for summaries
(our Flash) with a fallback to the session model.

### 4.5 Shrinking the summary request

`deliver` (`compaction.ts:652-947`) is the most defensive code in the tree:

1. If the request fits, send it unchanged (best cache reuse).
2. Else, if the history without the retained tail fits, send that unchanged.
3. Else, flatten the history to text, dropping oldest exchanges at progressively harsher levels:
   whole → tool outputs clipped → tool outputs omitted and inputs clipped → user text only → omitted.
   Each message is labeled `[User]`, `[Assistant]`, `[Assistant tool call]`, `[Tool result]`.
4. On "too long" rejection, retry aiming at 85%, 70%, 50%, 35% of the first rejected size.
5. On "payload too large", resend as text (no media) without counting a rejection.
6. Other provider errors are retried by the session retry policy.
7. If nothing can be reduced without losing the latest exchange or checkpoint, fail with a clear error.

**→ open-build:** implement the "send unchanged if it fits" rule first; it is where cache savings come
from. The flattening ladder is a later refinement, but the labels and the "keep latest exchange" rule
are important for summary quality.

### 4.6 Background precompute (cache-aware, delayed swap)

`compaction.ts:359-498`, constants at 160-173:

- When the context is within **`min(60k, half the room the cycle started with)`** of the ceiling,
  summarize everything before the latest response **in the background** (`compaction.ts:359-436`). The
  clamp keeps the lead from swallowing a small window. That prefix was just processed by the provider,
  so the summary request reads it from the prompt cache.
- The summary is **held, not applied**. Applying early would rewrite the prefix and throw away the cache
  for every subsequent step until compaction is actually due.
- When auto compaction becomes due, the held summary is swapped in, with the conversation tail kept
  beside it (up to 40% of the budget). If the tail is too long, a fresh compaction runs instead.
- Background summaries stop after 2 failures until the next compaction; they only start while at most
  `cache lifetime - 30 s` has elapsed since the latest response. The 60k lead is fixed because
  conversation growth is independent of window size, but it is clamped to half the cycle's room on a
  small window.

**Why this is clever:** it hides the 30–60 s summary latency and pays cache-read rates for the summary
input, while not disturbing the live prefix. This is the single best context-management idea to copy.

**→ open-build:** implement precompute after the basic compaction is correct. Our sampler already exposes
cache hit/miss; use the cache lifetime to decide when a background summary can start. Keep the result in
memory keyed by session; discard on model/credential switch.

### 4.7 Native provider compaction

- If the model's provider supports native compaction (`Provider.Compaction = "native"`), the harness asks
  the provider to compact (`/compact` endpoint or a trigger mechanism), stores the returned replacement
  window in `native.messages`, and replays that window instead of a summary.
- A native window replays **only** on the model and credential that produced it; otherwise history falls
  back to the original messages.
- The summary path remains the fallback for providers without native compaction.

**→ open-build:** not needed for v0.2.0 (DeepSeek/Anthropic/OpenAI do not expose this to us), but design
the checkpoint row so a future native window can be stored. The replay restriction (same model +
credential) is the important invariant.

### 4.8 Replaying a failed or interrupted assistant message

`runner/to-llm-message.ts:220-306`:

- Provider item IDs, encrypted reasoning, thinking signatures, and native windows belong to the model
  **and the credential/account** that produced them. They are replayed only if both match; otherwise
  text is replayed as plain text and reasoning is dropped.
- A failed stream is retried from what had already happened: keep content up to the last completed
  **local** tool call (and its result), drop hosted calls after it (they are provider-side reads and can
  be redone), drop calls that never ran, keep input errors so the model can reissue.
- A stream cut by Esc/crash/failure may end mid-block; the last block's provider state is not replayed,
  and reasoning is replayed only once the model moved on to text or a tool call.
- Empty reasoning text is dropped; reasoning with native data but empty text is kept.

**→ open-build:** this is directly applicable to our `reasoning_content` handling and to Anthropic
thinking blocks. The rule "reasoning belongs to the model+credential, text is portable" is the right
one for provider switching. Implement a `replayable(message, target_model, credential)` predicate.

### 4.9 Media bounding

`session/model-request.ts:348-427`:

- Images: trigger at 25 MiB, target 15 MiB. Audio/video: trigger 60 MiB/4 items, target 30 MiB/2 items,
  keeping the newest.
- When the trigger is crossed, the oldest media are replaced with a note: "This image was removed to
  reduce the request size... do not make claims about its contents from memory; retrieve it again or ask
  the user to attach it again."
- The cut only moves when the trigger is crossed, not on every request, so the replaced prefix (and the
  provider prompt cache) stays stable between cuts.
- Unsupported media (model cannot take images) is replaced with an error text, not sent.
- Learned bounds can tighten after a provider media-limit rejection (`MediaLimit` service).

**→ open-build:** our agent supports images in prompts. Add the same trigger/target hysteresis and the
"removed" note. The hysteresis is the cache-preserving detail.

### 4.10 Instructions as deltas

`instructions/index.ts`, `instruction-discovery.ts`, `session/instruction-state.ts`:

- Instruction sources are composable, typed, and hashed. Each source can render:
  - `initial(value)` — full text when first introduced;
  - `changed(previous, current)` — a delta when it changes;
  - `removed(previous)` — a message that the instructions no longer apply.
- The session stores only the hash/delta per source in `instruction_state`; the rendered text is frozen
  into a durable event when it is sent. History replays the events, so the model sees "instructions
  updated" messages rather than a rewritten system prompt.
- Sources include built-ins, agent instructions (selected/unselected), cwd instructions, machine
  instructions, MCP guidance, env-secret guidance, references, skills, and discovered AGENTS.md files.
- Discovery walks ancestors once at session start and again when a read enters a new directory; each
  file is added once per path.

**Why:** changing AGENTS.md or a skill list mid-session would otherwise rewrite the system prefix and
invalidate the provider cache. Deltas keep the prefix stable and make the change visible.

**→ open-build:** we reload AGENTS.md at session start. If we add live reload (file watcher or
read-triggered discovery), use deltas. If we do not add live reload, we can still use the
initial/changed/removed rendering for skills and plan-mode instructions.

### 4.11 Provider-specific prompt lowering

The canonical history allows system-role messages mid-conversation (instruction updates, skill lists,
agent switches). Each protocol lowers them according to `capabilities.systemUpdates`:

- Providers that support native mid-conversation system messages get them as-is. Anthropic Messages
  accepts them on Claude 5+ and Opus 4.8+ (detected from the model ID when the capability is unset), and
  only when the system message follows a user turn or a paused server-tool turn
  (`protocols/anthropic-messages.ts:680-710`).
- Google Interactions accepts a `system_input` only directly before a `user_input`, and rejects it right
  after a `function_result`; the protocol inserts a placeholder `model_output` plus a `"Continue."`
  `user_input` to create a valid slot, and the placement depends only on history so a replay sends the
  same bytes (`protocols/google-interactions.ts:378-400`).
- Providers without native support (OpenAI Chat, most compatible hosts) get the update lowered into
  **visible user text** wrapped as `<system-update>\n...\n</system-update>`, XML-escaped, and merged
  with an adjacent user message when possible (`protocols/shared.ts:270-300`,
  `protocols/openai-chat.ts:635-665`). The base prompt tells the model these are harness instructions,
  not user-authored content.
- Privileged updates accept text only. Media, tool output, and retrieved web content are rejected with a
  typed `UnsupportedContent` error rather than silently entering a trusted position; untrusted data
  stays in ordinary user/tool messages.
- Reasoning replay rules are provider-specific (thinking signatures, encrypted reasoning, item IDs),
  and a model/credential switch degrades them to plain text rather than dropping the assistant turn.

**Why:** one canonical conversation model, one lowering point per protocol, and a security boundary
between system guidance and untrusted content. It also keeps the provider's native system position where
it helps cache reuse.

**→ open-build:** mark synthetic/system messages with a `privilege: Harness | User` flag at creation;
lower per protocol; XML-escape updates; for DeepSeek/OpenAI Chat send them as user text; for Anthropic
use native system messages only on supported models; for Gemini follow the placement rules. Never let
tool/web content be promoted into a system-update.

### 4.12 Prompt caching

`packages/ai/src/cache-policy.ts` and `protocols/shared.ts`:

- Default policy `"auto"` places cache breakpoints at:
  - the last tool definition,
  - the first and last system parts,
  - the conversation tail (last 1 message by default).
- Manual `CacheHint`s on parts are preserved and count against the model's breakpoint budget; auto only
  fills remaining slots. Max 4 breakpoints unless the model says otherwise.
- Models with `cache.explicit` get markers; models with implicit caching (OpenAI, DeepSeek, Gemini
  implicit) get no markers, because the endpoint ignores them.
- Models with `cache.affinity` get a body-level `prompt_cache_key` (clamped to 64 chars; DeepSeek and
  Z.ai inherit the OpenAI limit). Affinity is the root session ID (`parentID ?? fork.sessionID ?? id`),
  so children and forks share the parent's cache routing.
- Session-affinity HTTP headers are always sent (`x-session-affinity`, `X-Session-Id`, `x-opencode-*`),
  even when body affinity is off.
- Request `cache.ttl` is sent where the provider supports it; cache warming can send a keep-alive prompt
  at 90% of the TTL for up to 30 minutes (`plugin/warming.ts`).
- Tool definitions are sorted by name; system parts are stable; history is append-only until compaction.

**→ open-build:** for DeepSeek (implicit prefix caching) the critical work is **prefix stability**, not
markers: stable system prompt, sorted tools, append-only history, and delayed compaction. For Anthropic,
add breakpoints at last tool, system start/end, and tail. For OpenAI, send an affinity key if supported.
We already measure cache hits; use them to verify stability (a drop after a benign change is a bug).

### 4.13 Context usage introspection

`session/context-usage.ts` and `context-usage-classify.ts`:

- The API can return a per-bucket breakdown of the current prompt: system, tools, instruction files
  (global/local), skills, MCP, subagents, files, shell, Code Mode catalog, media, baseline.
- It separates provider-reported tokens from estimates and can return the raw prompt with text.
- The TUI uses this for a context-usage panel.

**→ open-build:** this is a high-value UI/debug feature. Add a `/context` command and a status-line
segment. It also makes compaction behavior explainable ("why did it compact at 80%?").

---

## 5. Multi-provider support

### 5.1 Provider declaration

A built-in provider is a small factory (`packages/ai/src/providers/deepseek.ts`):

```ts
export const deepseek = Provider.make({
  id: "deepseek",
  baseURL: "https://api.deepseek.com/v1",
  auth: Provider.apiKey("DEEPSEEK_API_KEY"),
  apis: {
    language: OpenAIChat.api.with<OpenAINativeOptionsInput>({
      compatibility: { maxTokensField: "max_tokens" },
    }),
  },
})
```

Anthropic (`providers/anthropic.ts`) uses `x-api-key`, a bundled catalog, and an `authToken` alternative:

```ts
auth: Provider.apiKey("ANTHROPIC_API_KEY", { header: "x-api-key", authToken: true })
```

A custom OpenAI-compatible host (`providers/openai-compatible.ts`) requires `baseURL`
(`requireBaseURL: true`), takes an optional `provider` string as the model provider ID (`idFromSettings`),
and declares Chat Completions, Responses, images, embeddings, speech, transcription, and decisions.
`openaiCompatible({ baseURL })` is the generic custom-host entry point.

Config-level provider entries (`packages/schema/src/config/provider.ts`) can set:
`canonical`, `name`, `env`, `package`, `compatibility`, `settings`, `headers`, `body`, `identity`,
and `models`. Each model can set `modelID`, `type`, `family`, `name`, `compatibility`, `package`,
settings/headers/body, `capabilities`, `variants`, `cost`, `disabled`, `limit`.

**→ open-build:** our provider registry should accept exactly this shape: `id`, `name`, `baseURL`
(required for custom), credential source, headers/body, API kind, and a model map with
capabilities/limits/cost. Keep `env` fallback names and a `package`/protocol selector.

### 5.2 Model capabilities and compatibility

Capabilities exist in two layers:

- `packages/schema/src/model.ts` (core catalog): tools, freeform tool formats, input/output modalities,
  temperature; config overlays can add reasoning controls.
- `packages/ai/src/schema/options.ts` (protocol layer): cache (implicit/explicit/affinity), structured
  output, system updates, effort updates, store, stream usage, service tiers, temperature/top-p/top-k,
  reasoning controls. The provider/catalog layer merges these onto the model the request actually uses.

`Compatibility` (per model, merged with provider-level; `model-compatibility.ts`): reasoning field name
(e.g. `reasoning_content`), max tokens field (`max_tokens` vs `max_completion_tokens`), media input shape,
require signature, etc.
- `limits { context, input, output }`, `cost { input, output, cache.read, cache.write, tiers }`,
  `modalities`, `variants`, `speech`, promotion/speed metadata.
- Catalog entries are trusted as definitions; config overlays merge field-by-field over the base model.

**→ open-build:** expand our model catalog type to carry these fields. At minimum:
`reasoning_field`, `max_tokens_field`, `cache_mode (implicit|explicit|none)`, `cache_affinity`,
`supports_system_updates`, `supports_parallel_tools`, `preferred_edit`, `freeform`, `input/output`.
These flags drive both request lowering and tool policy.

### 5.3 Variants (model-adaptive settings)

`core/src/variant.ts`:

- Models expose variants such as `none`, `thinking`, `low`, `medium`, `high`, `max`, `budget`.
- Each protocol has a "dialect" that maps a variant to settings:
  - Anthropic: `thinking.budget_tokens` (manual budgets for Claude 3.7 / pre-4.6; adaptive for newer),
    max 16k or the output limit.
  - OpenAI Chat: `reasoning_effort`.
  - OpenAI Responses: `reasoning.effort`, `reasoning.summary: "auto"`, include encrypted reasoning.
  - Gemini Interactions: `thinkingLevel` (`minimal`/`high`) or budgets.
  - Vertex MaaS: chat-template toggles (`thinking` for DeepSeek, `enable_thinking` for GLM/Gemma).
  - DeepSeek: `thinking` toggle and effort where supported.
- Variants are part of the model ref (`provider/model#variant`) and are stored on the session/message.

**→ open-build:** this is a good generalization of our `/effort` feature. Define a `ReasoningDialect`
per API kind and expose variants in the model catalog; persist the chosen variant in the session and
record it on each assistant message (so replay/measurement can check it).

### 5.4 Per-provider quirks worth encoding

| Provider/API | Quirks |
|---|---|
| DeepSeek Chat | `max_tokens` field; `reasoning_content` round-trip; implicit prefix cache; long queue waits and thinking gaps → 600 s header timeout, 900 s chunk timeout; `thinking` toggle; 64-char `prompt_cache_key` limit if used |
| Anthropic Messages | `x-api-key`; thinking blocks with signatures; empty signature must be recovered by dropping unsigned thinking; cache_control breakpoints (max 4, min 512 tokens, 5m/1h TTL); interleaved thinking; 32k output cap in some variants |
| OpenAI Chat | `max_completion_tokens`; `stream_options.include_usage`; `store`; `reasoning_effort`; implicit prefix cache; GPT-5+ prefers `apply_patch` |
| OpenAI Responses | reasoning effort/summary, encrypted reasoning, `store`, hosted tools, WebSocket transport option |
| Gemini | `generateContent` / `interactions`; thinkingLevel; media/token accounting; implicit or explicit cache; different token estimates for audio/video |
| xAI | image MIME restrictions (png/jpeg/webp only); Responses API |
| OpenRouter/gateways | inline cache markers only for Anthropic/Qwen upstreams; aliases like `~anthropic/...`; cache writes cost more |
| Z.ai | OpenAI-compatible chat with its own context-overflow strings and 429 quota semantics |
| Bedrock/Vertex | signing/region, no `prompt_cache_key` on some routes, cache-capable Claude IDs only |

**→ open-build:** encode quirks as data (`Compatibility`, `Capabilities`, `RecoveryPatterns`) rather than
provider `if`s. The error-pattern list in `packages/ai/src/provider-error.ts` is a ready-made corpus for
context-overflow, payload-too-large, media-limit, auth, quota, and content-policy classification.

### 5.5 Auth storage and credential binding

- Credentials are stored per **integration** (`credential.ts`, `schema/credential.ts`): `oauth`
  (refresh/access/expiry/metadata), `key` (API key), or `external` (identity-managed).
  One active credential per integration; "Allow always" is a permission concept, not a credential one.
- Each model carries an `AuthSource`; the API decides how it is sent (`Authorization: Bearer`,
  `x-api-key`, etc.). A request's own `apiKey` wins.
- OAuth refresh is single-flight across processes/Locations with a lock; concurrent callers share the
  refresh and its failure (`Credential.refresh`).
- Assistant messages store `credentialID`; provider-owned replay data (item IDs, encrypted reasoning,
  signatures, native compaction windows) is only replayed when model **and** credential match.
- `Provider.apiKey(env, { header, authToken })`; an empty key reads the environment; `apiKey: false`
  sends none (keyless host).
- Identity providers (`identities` config) can mint bearer tokens for providers/remote MCP; this is
  how enterprise SSO binds, and is out of scope for us.

**→ open-build:** this maps directly onto v0.2.0's key-to-host binding. Model/ProviderSpec should carry
`credential_host` (the exact base URL origin) and an `AuthSource`. Refuse to construct a request if the
credential's host does not equal the request host. Store `credential_id` on assistant messages and gate
reasoning replay on `(model, credential)` equality. This is stronger than opencode in one respect: we
should bind by host at the type level, not just by provider ID.

### 5.6 Catalog

- models.dev v2 data: provider -> models -> APIs -> capabilities/compatibility/limits/cost/modes.
- Only fields opencode reads are decoded; unknown keys ignored; a bad entry is skipped.
- A bundled snapshot is used when the network is unavailable; a config `models` overlay can add or
  override entries.
- Cost supports context tiers, cache read/write prices, time/region/batch multipliers, promotions.

**→ open-build:** vendor a static catalog generated from our own model list (DeepSeek first, then
Anthropic/OpenAI/Gemini). No network fetch. Keep the schema close to models.dev so a future catalog
import is mechanical, but strip fields we do not use.

### 5.7 Timeouts

`core/src/provider.ts:82-118`:

- Default header timeout 300 s; Gemini and DeepSeek get 600 s because they can think or queue without
  sending headers.
- Default chunk timeout 900 s (15 min); DeepSeek explicitly asks clients for at least 15 minutes.
- Provider/model settings can override `timeout`, `headerTimeout`, `chunkTimeout`.
- Request body compression (`zstd`/`gzip`) and mutual TLS are provider settings.

**→ open-build:** our DeepSeek adapter needs the long chunk timeout; without it, a long reasoning turn
looks like a dead connection. Make these three timeouts per-provider/model config with sane defaults.

### 5.8 Error classification

`provider-error.ts` classifies by message patterns, typed codes, HTTP status, and provider-specific
exclusions. It distinguishes:
context overflow (dozens of patterns, with exclusions for throttling and body-size caps), payload too
large, media limits, quota vs rate limit, auth, server/overload, invalid request, content policy,
thinking signature, unknown finish. `AIError` carries `isRetryable`, `retryAfter`, and partial output.

**→ open-build:** port the classifier table. It is unglamorous and high-value: it turns opaque provider
failures into the right recovery action.

### 5.9 Rust SDK (`packages/ai-rs`)

A full Rust port of the AI layer exists and is kept in sync with TypeScript (`packages/ai/AGENTS.md`):
`opencode-ai` with providers, protocols, streaming SSE/WebSocket, partial JSON, tool loop runner,
cassette replay, and Divan benchmarks. It uses `reqwest`, `tokio`, `serde`, `thiserror`; it has
`opencode-ai-bench` and `opencode-ai-replay` crates. It is MIT-licensed.

**Recommendation:** evaluate vendoring `opencode-ai` (or porting its protocol modules) as the foundation
for our native Anthropic/Responses backends. It already implements the hard parts: SSE framing,
tool-call accumulation, Anthropic thinking blocks/signatures, Responses events, error classification,
partial JSON, and cassette replay. Our existing DeepSeek sampler would become one API implementation
behind the same `LanguageApi` trait. This is a dependency decision and needs the team's explicit
approval; it is the single largest "don't rebuild it" opportunity in this analysis.

Caveats: it is tied to its own schema types, may not be published on crates.io, and its error/serde
choices must fit our no-egress and logging rules. Vendoring with the MIT notice is compatible with our
Apache-2.0 tree if attribution is preserved.

---

## 6. Plugins, hooks, skills, commands, configuration

### 6.1 Plugin model

`core/src/plugin.ts`, `plugin/service.ts`, `plugin/host.ts`:

- A plugin is a module (local file/directory, npm package, or internal) with an id, options, an Effect
  that registers hooks and transforms, and optional GUI assets.
- Plugins are activated asynchronously; session entry points call `awaitActivation` before reading
  plugin-provided state (commands, skills, hooks, model catalog). A failed plugin is disabled and
  reported; it does not crash the server.
- Plugins can:
  - add/update/remove tools (`ctx.tool.transform`),
  - add agents, commands, skills,
  - register hooks in all hook domains,
  - contribute model catalog entries/providers,
  - provide a GUI bundle for the desktop app.
- Built-ins use the same mechanism (`plugin/plan.ts`, `plugin/agent.ts`, `plugin/skill.ts`, ...).

**→ open-build:** we have `xai-grok-hooks` and a plugin marketplace removed. A simpler in-process
plugin registry with the same transform semantics (add/update/remove tool, agent, command, skill) is
worth it, but keep it local-only and opt-in. Do not add a marketplace or network plugin loading.

### 6.2 Hook domains

`core/src/plugin/hooks.ts` imports typed hook specs from `@opencode/plugin/effect/*`. Domains:
`aisdk`, `session`, `permission`, `push`, `shell`, `tool`. Session events include:
`context`, `compaction`, `generate`, `title`, `model.request`, `http.request`, `http.response`,
`retry`, `experimental.idle`, `experimental.ws.handshake/send/receive`.
Permission has `evaluate`. Tool has `execute.before` (the only hook that may fail the call) and
`execute.after`. Shell has create-before hooks. Hooks can be scoped by provider ID.

**→ open-build:** define a hook trait/enum with `before_tool`, `after_tool`, `before_request`,
`after_response`, `on_permission`, `on_session_idle`, `on_retry`. The key design point is that
`execute.before` may rewrite tool name/input (used by input repair and aliasing) and may fail.

### 6.3 Skills

- Local SKILL.md directories; optional remote index (not for us).
- Injected as an `available_skills` list with deltas.
- `skill` tool loads content; permission per skill; `autoinvoke: false` hides it from the list but allows
  explicit use.
- Skills can be MCP-backed (`<server>:<name>`), with content loaded on demand.

**→ open-build:** add local skills and a skill tool. Use frontmatter `name`, `description`,
`autoinvoke`. Keep the list in a system part that changes rarely.

### 6.4 Commands

- Built-in `/init` (guided AGENTS.md setup) and `/review` (review changes: commit/branch/PR), plus MCP
  prompts exposed as commands.
- User commands are markdown templates with frontmatter and `$ARGUMENTS` substitution
  (`config/command`). They are not tools; they expand into a user prompt.
- Command execution goes through the same inbox as a prompt.

**→ open-build:** we have slash commands. Add markdown command files with `$ARGUMENTS`, and MCP prompts
as commands if we support MCP prompts.

### 6.5 Agents

Built-ins (`plugin/agent.ts`) and `plugin/plan.ts`:

| Agent | Mode | Key permissions/instructions |
|---|---|---|
| `build` | primary | default; `question` allowed; starts allow-all with `.env` read = ask |
| `general` | subagent | can do multi-step work; cannot use `question`, cannot spawn subagents |
| `explore` | subagent | read-only search specialist: deny all, then allow shell/grep/glob/webfetch/websearch/read and external dirs; cannot spawn subagents; own system prompt; `execute` only in full Code Mode |
| `plan` | primary | read-only: deny `edit` everywhere except `~/.opencode/plan`, allow `question`; selected/unselected instructions; model must tell the user to switch agents to implement |
| `compaction` | primary, hidden | optional separate model for summaries |
| `title` | primary, hidden | all permissions denied; generates session titles |
| `summary` | primary, hidden | all permissions denied; generates summaries |

Plan mode is **not a separate engine**: it is an agent with permission rules and instructions that are
deactivated when the agent switches. The "unselected" instruction tells the model to stop following the
plan restrictions. This is a very cheap design.

**→ open-build:** implement plan/explore/compaction/title as agent presets in our existing agent
registry. Use our permission rules; no new mode state machine. The selected/unselected instruction
pattern is worth copying exactly.

### 6.6 Configuration layering

`config/discovery.ts` and `config.ts`:

Priority for **settings**, lowest to highest, as an ordered list of documents; per-field "latest defined
wins" (`packages/core/src/config.ts:362-438`):

1. Managed **policies** (policy-only documents split out of system config; see the policy rule below)
2. Integration/well-known documents (remote or organization-supplied config; settings rank below every
   local source)
3. Global config directory (`~/.config/opencode/opencode.json[c]` plus its agents/commands/plugins/skills)
4. Explicit `--config file`
5. Direct files discovered walking up the project (`.claude`, `.agents`, `.opencode`, `opencode.json[c]`)
   with nearer directories higher priority
6. Project `.opencode/` directories, plus the per-project personal overlay
   (`~/.config/opencode/project/<project-id>`)
7. `OPENCODE_CONFIG_CONTENT` / inline config (test/embedding)
8. Managed **settings** (system directory `/etc/opencode`, `/Library/Application Support/opencode`,
   `%ProgramData%\opencode`; macOS MDM plist; Windows Group Policy registry) — the highest settings layer

Policies are a separate precedence system: policy statements evaluate earliest-loaded first, and managed
policies are split off to load first so managed policy wins over user/project policy
(`managed-policy.ts:11-19`). Policy actions include `tool.use`, `experimental.tool.auto`,
`experimental.permission.save`, and `integration.use`. A managed `tool.use` deny blocks a tool
regardless of permission rules; an `experimental.tool.auto` deny downgrades an automatic allow to
`ask`; a `save` deny prevents saved approvals.

Other details:
- Both `opencode.json` and `opencode.jsonc` are read; JSONC comments/trailing commas are preserved on
  edits.
- `.claude` and `.agents` directories are compatibility roots for instructions, agents, commands,
  skills, and plugins.
- Config is watched and reloads on change; a failed reload keeps the previous config and logs.
- Environment variable substitution happens before parsing.
- `AGENTS.md`/`CLAUDE.md` discovery is separate from JSON config and is per-directory.

**→ open-build:** our config layering is simpler. Adopt the ordered-document model and "latest defined
field wins"; it avoids deep-merge surprises. Add project `.open-build` and `AGENTS.md` roots. Do not
adopt MDM/registry.

### 6.7 AGENTS.md / CLAUDE.md

- `AGENTS.md` is the primary ambient instruction file; `CLAUDE.md` is read where no `AGENTS.md` exists in
  that directory; `~/.claude/CLAUDE.md` is read when the global AGENTS.md is missing.
- Discovery walks up from the project directory at session start and from a read target on demand.
- Files are injected as durable instructions with initial/changed/removed rendering.
- The `init` command is a guided AGENTS.md setup prompt.

**→ open-build:** we already load AGENTS.md. Add the per-directory on-read discovery and `CLAUDE.md`
fallback only if we want compatibility; keep it local and cache the set of loaded paths.

---

## 7. Testing and evaluation

### 7.1 Volume and layering

- 1838 `*.test.ts` and 138 `*.test.tsx` files in the tree (425 test files under
  `packages/core/test` alone).
- Unit tests with Effect layers and in-memory mocks; integration tests against a temp HOME/XDG
  environment, a mock model server, and a real SQLite database.
- Session tests are extensive: compaction, native compaction, transport, model-request hooks, permissions,
  declines, restart/durability, diff/snapshots, inbox planning, live text/metadata, projector, search,
  context usage. This is the best part of the test suite to study for our own session tests.
- Shell scanner has dedicated bash/zsh/PowerShell syntax tests.
- Tool input repair, tool stream, tool schema projection, partial JSON, and provider error classification
  all have focused suites.
- The test runner isolates HOME/XDG and removes credential-leaking env vars (`core/script/test.ts`).

### 7.2 Cassette record/replay

`packages/http-recorder` (and Rust `opencode-ai-replay`):

- Record real HTTP/WebSocket traffic once into deterministic JSON cassettes, keyed by test name.
- Replay on later runs without contacting the upstream; in CI a missing cassette fails instead of
  recording.
- Redaction support in the Rust replay crate.
- Used for provider integrations, retries, polling, and multi-step flows.

**→ open-build:** this is exactly what our eval harness needs for provider tests. We already have a
wiremock suite and live smoke; add a cassette mode so provider protocol changes are tested against real
recordings without network access.

### 7.3 Parity testing (Rust client vs TypeScript)

`packages/cli-rs/docs/testing.md`:

- P-ORACLE: a function's output vs the TypeScript function over a corpus.
- P-COMP: one widget's rendered cells vs the TypeScript component, committed fixtures.
- P-APP: whole TUI screens and requests, over an in-memory server, compared at checkpoints.
- P-FILE: files written by one client read by the other.
- P-CLI/P-PTY/P-TUI/P-WIRE: CLI output, terminal screens, simulated server, ACP JSON-RPC transcripts.
- Writes must match in order; reads as a sorted set.
- `--sides ts,ts` checks scenario determinism.
- Drift checks ensure generated files/fixtures still match sources.

**→ open-build:** we do not have a second implementation to compare against. But the *method* is
valuable for our own golden tests: record a scripted session (events, tool calls, screens) and compare
cell-level or event-level output. Our pty harness and `docs/evidence` convention is the right place.

### 7.4 Simulation

`packages/simulation` records/replays a full session against a simulated backend, and `packages/lab`
drives UI mocks with Playwright. The TUI has fixture-driven storybook stories for components.

**→ open-build:** add a deterministic "simulation" mode to the pty harness: scripted model responses,
scripted permission answers, and golden event/screen snapshots. This is how we can test TUI behavior
without a live model.

### 7.5 Agent-level evaluation

I found **no agent-level coding-quality eval suite** in this tree (no SWE-bench-style harness, no task
pass-rate corpus). Testing is unit/integration/protocol/parity. Quality is validated by usage and by the
Rust port's parity against the TypeScript client.

**→ open-build:** our `scripts/evals/` (21 auto-checked tasks, JSONL metrics) is ahead of opencode here.
Keep it and extend it with: long-session compaction tasks, edit-failure corpus (stale/typographic/CRLF),
tool-output flood, provider-failure matrix, and per-provider runs. Do not try to copy an eval harness
from opencode; there isn't one.

---

## 8. What not to copy

1. **HTTP client/server split for a single-user binary.** It adds auth, protocol codegen, service
   discovery, and an event fan-out for benefits we do not need. Keep an in-process event bus.
2. **models.dev network fetch and remote skill download.** These add outbound destinations and violate
   D6/D10/D13. Vendor a static catalog and local skills only.
3. **Telemetry/OTEL export, share/upload, auto-update, announcements, marketplace.** Already deleted in
   our tree; do not reintroduce.
4. **Code Mode as a v0.2 requirement.** It is powerful but experimental (flags `full_codemode`,
   `codemode_vm`), runs a JavaScript runtime with snapshots/suspend, and is a large surface. Spike it
   later; do not block v0.2 on it.
5. **Machine/workspace/remote-environment abstraction.** Out of scope for a local CLI.
6. **MDM/registry managed policy, enterprise identities, OAuth integrations.** Our product is a key in
   an environment variable.
7. **A 2500-line shell parser on day one.** Start with the behavior and a smaller parser; the full
   scanner is a multi-week project with its own test corpus.
8. **Direct non-atomic file writes.** Use temp+rename+fsync in Rust. opencode's per-file lock is good,
   but atomic replacement is better.
9. **A minimal 16-line system prompt with no per-model sections.** opencode relies on very strong tool
   descriptions and model training. Our DeepSeek tuning showed prompt guidance matters; keep our
   model-specific sections while adopting tool-conditional stability.

---

## 9. Five highest-leverage mechanics for coding quality

Ranked by expected effect on real coding sessions in our agent.

### 1. Context economy: measured-anchor compaction + media/tool-output bounding

**Why:** long coding sessions die by context overflow, and naive compaction either loses the thread or
rewrites the prefix and destroys the provider cache. opencode's combination is the best in the tree:
measure with real usage, estimate the rest, compact only when due, keep a verbatim tail by ID, summarize
with a fixed template, and precompute the summary against the hot prefix without swapping it in early.

**Evidence:** `session/compaction.ts` (ceiling, precompute, summarize, deliver), `session/model-request.ts`
(media bounds, output fit), `core/src/tool-output.ts` (50 KiB/2000 lines, full-output file).

**Rust plan:** extend `xai-grok-compaction` with `Estimate { measured, estimated }`, a ceiling function,
a checkpoint message type with `keep_id`, and a background precompute keyed by session. Add a
`ToolOutput` service that spills to a file and returns a preview. This is the core of the context
milestone.

**Effort:** medium-high (compaction is subtle), but the highest payoff. Do it before subagents/Code Mode.

### 2. Edit discipline: layered matching, unique-match default, actionable miss hints

**Why:** the edit tool is the inner loop of coding. Exact-match failure is the most common reason a
model loops: curly quotes, trailing whitespace, CRLF, stale content, or a replacement that already
applied. opencode handles all four without weakening the edit into fuzzy replacement.

**Evidence:** `tool/plugin/edit.ts` (three match tiers, CRLF region mapping, unique match, miss hints,
"already applied" detection, permission diff preview).

**Rust plan:** a pure `edit_match` module in `xai-grok-tools`: normalize a typographic view; match exact,
then normalized, then line-wise; map offsets for CRLF; implement `miss_hint` with line voting and
read-permission gating; return a typed failure with the hint. Add a 30-case fixture corpus.

**Effort:** low-medium; independent of architecture.

### 3. Tool protocol hygiene: typed failures, input repair, truncation, continuation

**Why:** a model recovers from errors only if the error is actionable and reaches it. opencode converts
every expected failure into model-visible text with a next step; repairs schema-obvious input mistakes;
truncates outputs with a pointer to the full file; and continues after output-limit truncation or an
incomplete tool-input stream.

**Evidence:** `tool-input-repair.ts` (stringified numbers/JSON, null placeholders, bash→shell alias),
`runner/step.ts` (failure classification), `publish-stream-event.ts` (malformed/length/incomplete input
messages), `tool-output.ts`, `runner/llm.ts` (output-limit continuation).

**Rust plan:** formalize `ToolError { kind, message, hint, retryable }`; add a schema-guided repair pass
before validation; add the three tool-input failure messages; add the output-limit continuation with a
two-attempt cap; truncate every tool result through one function.

**Effort:** low-medium; broad quality impact.

### 4. Cache-stable prompt architecture and prompt-cache policy

**Why:** DeepSeek, Anthropic, and OpenAI all reward a stable prefix. A harness that rebuilds its system
prompt, reorders tools, or compacts early pays full input price and higher latency on every step.
opencode's design is unusually disciplined: sorted tools, stable system parts, append-only history,
instruction deltas, media-cut hysteresis, delayed compaction, and explicit cache breakpoints where the
provider supports them.

**Evidence:** `tool.ts:693-695` (sorted definitions), `cache-policy.ts` (auto breakpoints, max 4),
`model-request.ts` (affinity, cache TTL), `instruction-state.ts` (deltas), `model-request.ts` media
bounds (cut only at trigger), `compaction.ts` precompute (hold, don't swap).

**Rust plan:** a `PrefixBuilder` that guarantees byte-stable system/tools for a session; a cache policy
per API kind (Anthropic markers, OpenAI affinity, DeepSeek none); an assertion in tests that a benign
turn (tool result append) leaves the prefix bytes unchanged; a cache-hit metric per session with an
alert when it drops.

**Effort:** medium; directly measurable via our existing cache accounting.

### 5. Background subagents with isolated context and a read-only explorer

**Why:** the best way to keep the main context clean is to not put research in it. opencode's
background-by-default subagent with a completion synthetic message, follow-up by session ID, a depth
limit, and a read-only `explore` agent is a compact design that scales from one-file edits to
multi-area investigations.

**Evidence:** `tool/plugin/subagent.ts`, `session/subagent-completion.ts`, `plugin/agent.ts` (explore
permissions), `session/background.ts`, `tool/plugin/cancel.ts`.

**Rust plan:** our subagent path already exists. Make it background-by-default with a
`<background-result>` synthetic message; add `explore` with deny-all + search/read allows; add depth
limit 1; add a cancel tool that only reaches the caller's descendants.

**Effort:** medium; mostly orchestration and UI.

**Honorable mention:** the `question` tool and corrected-permission feedback. They improve alignment
more than raw coding quality, but they prevent the "model guesses and continues" failure.

---

## 10. Five easiest to adopt

| Rank | Mechanic | Why easy | Where | Effort |
|---|---|---|---|---|
| 1 | Edit miss hints + typographic/whitespace tiers + "already applied" | Pure function over file text; no architecture change | `xai-grok-tools` edit implementation | 1–3 days |
| 2 | Tool output truncation to a retained file (2000 lines / 50 KiB) | One wrapper at the tool result boundary | `xai-tool-runtime` / shell/read/grep | 1–2 days |
| 3 | Prompt-cache breakpoints + stable tool ordering | We already record cache hits; add marker placement and sort definitions | `xai-grok-sampler` request builder | 2–4 days |
| 4 | Output-limit continuation + last-step prompt + step limits | Localized turn-loop change | `xai-grok-shell` turn loop | 2–3 days |
| 5 | Agent presets as permission rules + selected/unselected instructions | No new mode engine; reuse agent registry and permissions | `xai-grok-agent` + permission rules | 2–4 days |

**Close runners-up (also cheap):**

- Retry policy refinement (retry-after cap, no cert retry, unreachable budget, timeout cap) —
  `xai-grok-sampler`.
- Read tool line numbering, paging, and missing-file suggestions — `xai-grok-tools`.
- `todo` tool with strict usage guidance — `xai-grok-tools` + prompt.
- `question` tool — permission/form UX.
- Background shell at timeout + no-poll instruction — shell tool.
- Title generation in the background with a no-permission title agent — session loop.

---

## 11. Suggested adoption sequence for open-build

This maps the mechanics to our v0.2.0 milestone without turning it into a rewrite.

**Step A — Adapter and request foundation (v0.2.0 provider work)**
- Extend `ModelSpec` with capabilities, compatibility, limits, cost, cache mode, variants.
- Add native Anthropic Messages and OpenAI Responses protocols (evaluate `opencode-ai`).
- Add error classification and the retry policy.
- Add output-limit fitting and provider timeouts (DeepSeek 15 min chunk).
- Add cache policy and stable prefix construction.

**Step B — Tool quality (coding effectiveness)**
- Edit tiers, hints, unique match, CRLF.
- Patch tool and model-conditional tool exposure.
- Tool output truncation and read paging/hints.
- Schema-guided tool input repair.
- Per-path write lock, atomic write, UTF-8/BOM handling.

**Step C — Turn loop**
- Inbox with steer/queue and durable admission.
- Step/attempt/outcome types; output-limit continuation; last-step prompt.
- Startup stale settlement and (if resuming) a durable in-flight claim.
- Background shell results and cancel.

**Step D — Context**
- Measured anchor and token estimate.
- Compaction v2: ceiling, keep tail by ID, structured summary, update semantics.
- Media bounding with hysteresis.
- Background precompute with delayed swap.
- Context usage introspection (`/context`).

**Step E — Orchestration and UX**
- Background subagents, explore preset, depth limit, completion messages.
- Plan preset with permission rules and selected/unselected instructions.
- Skills (local) and markdown commands.
- Permission corrected-feedback path and saved approvals.
- TODO panel, session tabs, permission diff, retry indicator.

**Step F — Optional / later**
- LSP diagnostics after edits (we would be ahead of the analyzed tree).
- Snapshots/undo via a shadow git repo.
- Code Mode spike (a constrained script tool, not a full JS runtime).
- Hook/plugin surface for local extensions.

**Do not do in v0.2.0:** HTTP server, desktop/web clients, models.dev fetch, remote skills, managed
policy, OAuth integrations, a full shell parser, Code Mode.

---

## 12. Source index

Primary sources read in full or substantially (commit `3a3ccc2a`):

**Architecture and session**
- `packages/core/src/bus.ts` — durable/ephemeral events, sequence, SQLite commit.
- `packages/core/src/session/projector.ts` — event-to-row projection, part rows, session counters.
- `packages/schema/src/event.ts` — durable envelope, versioning.
- `packages/schema/src/session-message.ts` — message/part model, tool states, native metadata.
- `packages/schema/src/session.ts` — session info, parent/fork, permissions, timestamps.
- `packages/core/src/session/run-coordinator.ts`, `session/execution.ts` — per-session serialization,
  durable claim, crash recovery.
- `packages/core/src/session/inbox.ts`, `packages/schema/src/session-inbox.ts` — steer/queue, control.
- `packages/core/src/session/history.ts` — compaction boundary, kept text, native replay rules,
  credential matching.
- `packages/core/src/session/context.ts` — agent/model/tools/instructions selection.
- `packages/core/src/session/runner/index.ts`, `runner/llm.ts`, `runner/step.ts` — drain/step/attempt,
  recovery outcomes, stale settlement, cancellation.
- `packages/core/src/session/model-request.ts` — request assembly, output limit, media bounds, hooks.
- `packages/core/src/session/runner/to-llm-message.ts` — history lowering, replay rules, checkpoint.
- `packages/core/src/session/runner/publish-stream-event.ts` — stream folding, input repair messages.
- `packages/core/src/session/compaction.ts` — policy, precompute, summarize, deliver, estimates.
- `packages/core/src/session/runner/system-prompt.ts`, `runner/prompt/system.txt` — prompt assembly.
- `packages/core/src/session/instruction-state.ts`, `instructions/index.ts`,
  `instruction-discovery.ts` — instruction deltas and discovery.
- `packages/core/src/session/context-usage.ts`, `context-usage-classify.ts` — context breakdown.

**Providers**
- `packages/ai/src/provider.ts`, `api.ts`, `model.ts`, `schema/options.ts`, `schema/messages.ts`.
- `packages/ai/src/providers/deepseek.ts`, `anthropic.ts`, `openai-compatible.ts`, `zai.ts`.
- `packages/ai/src/protocols/openai-chat.ts`, `anthropic-messages.ts`, `openai-responses.ts`,
  `shared.ts`.
- `packages/ai/src/cache-policy.ts`.
- `packages/ai/src/provider-error.ts`.
- `packages/core/src/provider.ts` — timeouts, provider service, package loading.
- `packages/core/src/models-dev.ts` — catalog decoding.
- `packages/schema/src/model.ts`, `config/provider.ts`, `provider.ts`, `credential.ts`.
- `packages/core/src/credential.ts` — credential store, OAuth refresh single-flight.
- `packages/core/src/model-retry.ts`, `session/runner/retry.ts` — retry policy.
- `packages/core/src/variant.ts` — model-adaptive reasoning dialects.
- `packages/ai-rs/crates/opencode-ai/*` — Rust SDK, loop runner, protocols, partial JSON.
- `packages/ai-rs/crates/opencode-ai-replay/*` — cassettes.

**Tools and permissions**
- `packages/core/src/tool.ts`, `tool/runtime.ts`, `tool/model-policy.ts`.
- `packages/core/src/tool/plugin/edit.ts`, `read.ts`, `write.ts`, `patch.ts`, `shell.ts`, `grep.ts`,
  `glob.ts`, `todo.ts`, `question.ts`, `subagent.ts`, `skill.ts`, `cancel.ts`.
- `packages/core/src/tool/read-filesystem.ts`, `tool-output.ts`.
- `packages/core/src/file-write.ts`, `file-mutation.ts`, `file-access.ts`, `formatter.ts`.
- `packages/core/src/permission.ts`, `permission/policy.ts`, `permission/saved.ts`.
- `packages/core/src/shell/scan.ts`, `parse.ts`, `permissions.ts`, `result.ts`.
- `packages/core/src/plugin/tool-input-repair.ts`, `plugin/plan.ts`, `plugin/agent.ts`.
- `packages/core/src/snapshot.ts`, `session/revert.ts`.

**Extensibility and config**
- `packages/core/src/plugin.ts`, `plugin/service.ts`, `plugin/hooks.ts`, `plugin/host.ts`.
- `packages/core/src/skill.ts`, `skill/discovery.ts`, `skill/instructions.ts`,
  `plugin/skill.ts`, `plugin/command.ts`.
- `packages/core/src/config.ts`, `config/discovery.ts`, `config/normalize.ts`, `config/markdown.ts`.
- `packages/schema/src/config.ts`, `config/*` (provider, agent, permission, compaction, mcp, lsp, ...).

**Server/client/testing**
- `packages/protocol/src/api.ts`, `groups/session.ts`.
- `packages/server/src/routes.ts`, `event-feed.ts`.
- `packages/tui/src/app.tsx` and `packages/tui/src/component/*`.
- `packages/cli-rs/docs/architecture.md`, `docs/testing.md`.
- `packages/http-recorder/README.md`.
- `packages/core/script/test.ts`, `packages/core/test/*`, `packages/ai/test/*`.

**Public docs**
- `https://opencode.ai/docs/` — intro/installation only; checked, but behind the source.
  Confidence LOW for architecture claims; used only for context.

**Confidence summary**

| Area | Confidence | Reason |
|---|---|---|
| Architecture | HIGH | Read the core services and schemas directly |
| Agent loop | HIGH | Drain/step/attempt code read in full |
| Tools | HIGH | Each tool implementation read |
| Context management | HIGH | Compaction and request assembly read in full |
| Providers | HIGH | AI SDK and provider declarations read |
| Plugins/config | HIGH | Hook specs, discovery, and layering read |
| Testing | HIGH (volume/method), LOW (evaluation quality) | No agent-level eval found |
| Intent/rationale | MEDIUM | Inferred from comments and naming, not maintainer interviews |
