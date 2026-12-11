# Claude Code Harness Mechanics — An Implementable Inventory for open-build

**Researched:** 2026-12-11
**Target:** `open-build` (this tree; currently `deepseek-build` at the v0.2.0 Open Build boundary)
**Question:** What does Claude Code do as a coding harness — especially automatically, in the background — and which mechanics should we implement in a Rust terminal agent?
**Method:** official Claude Code documentation (`code.claude.com/docs`), Anthropic engineering posts, the official changelog, Anthropic API docs; where the official record is silent, reverse-engineering analyses are used and labelled.

> **The docs explicitly say Claude Code's system prompt is not published.** From the settings page: "Claude Code's system prompt isn't published. To give Claude standing instructions, use CLAUDE.md files or the `--append-system-prompt` flag." Every quoted system-prompt fragment in circulation is therefore extracted, inferred, or fabricated. This document never treats prompt text as authoritative; it treats *mechanisms* and *observable behaviour* as the reusable asset.

---

## 0. How to read this document

### 0.1 Evidence classes

| Class | Meaning | Examples | Trust |
|---|---|---|---|
| **A** | First-party, published, directly stated | docs.claude.com / code.claude.com pages, Anthropic engineering blog, claude.com blog, platform API docs | High. Treat as current behaviour, subject to version drift. |
| **B** | First-party but behavioural or release-note level | official changelog, documented defaults that can be tuned per rollout, UI-visible strings | Medium-high. The existence is reliable; exact numbers may change. |
| **C** | Reverse-engineered from a leaked, extracted, or decompiled build | arXiv "Dive into Claude Code" (v2.1.88 snapshot), `ximing/claude-code-source`, `louisyeaaah/claude-code-re` (v2.1.287 binary), prompt-tracker repos | Low-medium. Names, constants, and ordering may be stale or wrong; use as hypotheses. |
| **D** | Community folklore or unattributed prompt dumps | social posts, undated "system prompt" gists | Do not build on. At most a pointer for what to test. |

Two consequences:

1. **Adopt patterns, not text.** Claude Code's advantage is the arrangement of context, tools, permissions, and feedback loops — not a magic sentence. Prompt text changes between builds; the mechanics are stable.
2. **Re-verify on our own models.** Claude Code tunes defaults per Anthropic model (for example, task tools are withheld from newer models). DeepSeek, OpenAI, and Gemini will need their own values, measured with our eval harness.

### 0.2 Cost scale used below

| Label | Meaning |
|---|---|
| **S** | 1–2 engineer-days; localized; low risk; no schema change. |
| **M** | 3–10 engineer-days; touches 2–3 crates; needs focused tests and a small eval. |
| **L** | More than 10 engineer-days; cross-cutting; changes request shape, session protocol, or persistence; requires eval evidence before default-on. |

### 0.3 Scope

In scope: the harness mechanics that affect coding quality, cost, latency, and safety. Out of scope: Claude Code's hosted surfaces (cloud sessions, Remote Control, Anthropic connectors, telemetry), its commercial plan plumbing, and product-specific UI that does not affect the agent loop. open-build's egress invariant is stricter than Claude Code's: the only outbound destination is the configured model provider plus user-configured MCP servers. Any mechanic below that would add a destination is marked **not portable as-is**.

---

## 1. Executive summary

Claude Code is best understood as a **model plus a harness that curates every token the model sees and validates every action it proposes**. The model decides; the harness assembles context, exposes a deliberately shaped tool surface, enforces permissions and sandboxing, compacts and caches, delegates to subagents, and forces verification. Most of the "it feels smart" behaviour comes from that surrounding layer.

Ten findings drive the recommendations:

1. **Stable-to-volatile request layout is the spine.** Every request is ordered: system prompt and tool definitions, then project context (CLAUDE.md, memory, rules), then conversation. Anything earlier in that order must stay byte-stable or the provider prefix cache dies. This constraint explains plan mode, deferred MCP tools, skill delivery, output-style delivery, and compaction design.
2. **Compaction is cache-aware.** Claude Code does not summarize with a fresh prompt. It reuses the exact system prompt, tool definitions, and history, then appends the summarization instruction, so the parent prefix is a cache hit. A separate compaction model would forfeit that hit.
3. **The lightest context shaper is tool-result clearing.** Clearing old tool outputs is officially available as Anthropic API "context editing" (`clear_tool_uses_20250919`), and Claude Code's own usage screen names "tool-result clearing" as an expected cache rebuild. Reverse-engineered builds add a time-based client-side microcompaction layer that runs only when the cache is already cold.
4. **Instruction layering is progressive disclosure.** Always-on CLAUDE.md is kept short (target under 200 lines); path-scoped rules load on matching files; skill descriptions load every session but bodies only on use; user-only skills cost zero until invoked. Memory is an index plus on-demand topic files.
5. **Subagents are context isolation first, parallelism second.** A subagent gets a fresh window, works noisily, and returns a short summary. Background is the default; concurrency defaults to at least 20; nesting defaults to 3 layers; each subagent can use a different model.
6. **Verification is a harness feature, not a prompt request.** The harness gives Claude something that returns pass/fail, lets it iterate, and can block the end of a turn with a `Stop` hook until a check passes. A separate checker model (`/goal`) and a fresh-context reviewer (`/code-review`) close the loop when the main agent cannot judge itself.
7. **Tool design is disciplined.** Fewer, purposeful tools; exact schemas; descriptions treated as onboarding docs; read-before-write; output caps at every boundary; actionable errors; explicit read-only and concurrency-safe flags; deferred loading for large MCP catalogues.
8. **Permissions are deny-first and layered with the OS.** Deny beats ask beats allow, regardless of specificity. Rules are one layer; the auto-mode classifier, workspace trust, protected paths, hooks, and an OS sandbox are independent layers. The sandbox is explicitly *not* claimed as a security boundary.
9. **Tool availability is model-adaptive.** Claude Code withholds task-list tools from newer models because those models track multi-step work internally and the definitions cost context. This is the clearest published example of per-model harness tuning and directly supports open-build's model-adaptive milestone.
10. **The most specific claims are reverse-engineered.** Exact thresholds, function names, and prompt blocks come from snapshots, not documentation. Use them to form hypotheses; prove them with our own evals.

### 1.1 The five biggest implications for open-build

1. **Fix prefix stability before adding features.** Our current pruning mutates old tool results once context passes 50%, and memory reminders are upserted into the system message. Both can invalidate provider prefix caches mid-session. Reorder and gate these before spending effort on new capabilities.
2. **Add an `Agent` (subagent) tool with a strict summary contract.** It is the single largest lever for keeping the main context lean and for parallel research. Route research subagents to Flash; keep the main model pinned for the working conversation.
3. **Add a verification loop.** A configured check command plus a `Stop`-style hook that refuses completion until it passes will improve coding outcomes more than any prompt wording change.
4. **Adopt progressive instruction layering.** Support AGENTS.md plus a CLAUDE.md-compatible hierarchy, path-scoped rules, and SKILL.md with description-only startup cost. This is how a harness stays instructive without bloating every request.
5. **Make context shaping cache-aware.** Introduce a provider capability descriptor (cache kind, TTL, minimum prefix) and a "cache warmth" oracle. Prune only when the cache is cold or at a compaction boundary; otherwise append-only. This also constrains automatic model routing: route at session or turn boundaries, or route *work* into subagents rather than switching the main model mid-conversation.

---

## 2. Harness architecture overview

### 2.1 The agentic loop

**Problem.** A language model alone cannot inspect a repository, run tests, or edit files.
**Observable behaviour.** A turn has three blending phases: gather context, take action, verify results. Claude chains dozens of tool calls, course-corrects, and stops when no tool use remains. The user can interrupt at any point. (A: "How Claude Code works")
**Implementation in open-build.** We already have this loop in `xai-grok-shell` (session/turn loop) with tools dispatched through `xai-tool-runtime`. Keep the loop generic; put policy in the request builder and context shapers.
**Cost.** Already present.

### 2.2 Request assembly is rebuilt every turn

**Problem.** Models are stateless between calls; the harness must resend everything.
**Observable behaviour.** Every request contains the system prompt, tool definitions, project context, the full prior conversation, and the new message. The provider's cache avoids reprocessing the unchanged prefix. (A: "How Claude Code uses prompt caching")
**Implementation in open-build.** `xai-chat-state`'s `build_conversation_request` is the right seam. Treat it as the single place that decides ordering, injection points, and truncation. No other crate should silently mutate history before the request.
**Cost.** Already present; needs refactoring discipline.

### 2.3 Stable-to-volatile layering

**Problem.** Prefix caches match from the first token; a change early in the request invalidates everything after it.
**Observable behaviour.** Claude Code orders each request as:

| Layer | Content | Changes when |
|---|---|---|
| System prompt | Core instructions, tool definitions | The set of loaded tool definitions changes |
| Project context | CLAUDE.md, auto memory, unscoped rules | Session start, or after `/clear` or `/compact` |
| Conversation | Messages, responses, tool results | Every turn |

(A: prompt-caching page)
**Implementation in open-build.** Encode these three layers explicitly in `xai-chat-state` as `RequestPrefix` and `ConversationTail`, with a test that asserts prefix hashes are unchanged across ordinary turns. Provider backends translate the prefix into cache markers (Anthropic `cache_control`) or rely on automatic prefix caching (DeepSeek, OpenAI).
**Cost.** S–M.

### 2.4 The model proposes; the harness validates and enforces

**Problem.** Models can propose unsafe or invalid actions, and users approve prompts reflexively.
**Observable behaviour.** Permissions, hooks, sandboxing, and schema validation are implemented in the client, not delegated to the model. The reverse-engineering paper summarises the design as "model as proposer, harness as validator/enforcer", reports that Anthropic found users approve about 93% of prompts, and argues that this motivates structural controls rather than vigilance. (C: arXiv 2604.14228; the 93% figure is reported there, not independently verified)
**Implementation in open-build.** Keep `xai-grok-permission-rules` and `xai-grok-sandbox` on separate code paths from model reasoning. Do not let prompt text ("never edit .env") substitute for a rule.
**Cost.** Already present; strengthen.

### 2.5 Surfaces and sessions

**Problem.** The same agent must work interactively and headlessly.
**Observable behaviour.** Claude Code runs one agent loop across terminal, IDE, desktop, headless `-p`, and SDK. Sessions are stored as JSONL under `~/.claude/projects/`, with resumable IDs, forks, and file snapshots. (A: "How Claude Code works")
**Implementation in open-build.** `xai-grok-session-events` and the active-session registry already provide a typed event log. Keep headless and TUI sharing the same turn loop; avoid a second implementation in `xai-grok-pager`.
**Cost.** Already present.

### 2.6 What the docs do and do not specify

| Area | Official status | Consequence |
|---|---|---|
| Agent loop phases | Documented | Safe to mirror. |
| CLAUDE.md hierarchy and loading | Documented in detail | Safe to mirror. |
| Permission modes and rule precedence | Documented in detail | Safe to mirror. |
| Hooks (events, exit codes, JSON) | Documented in detail | Safe to mirror. |
| Compaction thresholds and what survives | Partly documented (model-dependent) | Mirror the mechanism; measure our own thresholds. |
| Prompt caching layers and invalidation | Documented; API limits documented | Safe to mirror. |
| Microcompaction internals | Not documented; official docs only imply tool-result clearing exists | Treat reverse-engineered details as hypotheses. |
| Exact system prompt / tool descriptions | Explicitly not published | Do not copy leaked text; design our own. |
| Auto-mode classifier prompt | Not published | Build our own policy, if any. |

---

## 3. Instruction and prompt layering

Claude Code separates five kinds of instruction, each with a different load time and context cost:

| Layer | When it loads | Cost model | Purpose |
|---|---|---|---|
| Managed / user / project / local CLAUDE.md | Session start | Recurring every request | Facts and standing rules |
| Path-scoped rules (`.claude/rules/`) | Session start, or when a matching file is touched | Recurring for unscoped; on demand for scoped | Directory- or language-specific rules |
| Auto memory | Session start (index) plus on demand (topic files) | Small recurring index | Learnings the model writes itself |
| Skills | Description at start; body on invocation | Description recurring; body recurring after load | Procedures and reference knowledge |
| Output styles | Session start; switch applies next message | Recurring | Role, tone, response format |

The design principle: **only the irreducible minimum is always-on; everything else is discovered at the moment it is useful.** The docs state the target directly: keep CLAUDE.md under 200 lines; use path-scoped rules and skills for the rest.

### 3.1 CLAUDE.md hierarchy

**Problem.** The model has no memory between sessions, but a project has conventions, commands, and decisions that are not derivable from code quickly.
**Observable behaviour.** Four scopes load in this order (broadest first, most specific last):

| Scope | Location | Shared with |
|---|---|---|
| Managed policy (enterprise) | macOS `/Library/Application Support/ClaudeCode/CLAUDE.md`; Linux/WSL `/etc/claude-code/CLAUDE.md`; Windows `C:\Program Files\ClaudeCode\CLAUDE.md` | All users on the machine |
| User | `~/.claude/CLAUDE.md` | Only you, all projects |
| Project | `./CLAUDE.md` or `./.claude/CLAUDE.md` | Team, via source control |
| Local | `./CLAUDE.local.md` | Only you, current project; intended for `.gitignore` |

Files in the working directory and its parents load at launch. Files in subdirectories load on demand when Claude reads, writes, or edits another file there, including reads via `cat`, `head`, `grep`, `rg`, `sed -n`, and similar single-file commands. Within a directory, `CLAUDE.local.md` is appended after `CLAUDE.md`, so personal notes are read last. All discovered files are concatenated; they do not override one another. Filesystem root is skipped. (A: memory page)
**Evidence.** A.
**open-build implementation.** Build an `InstructionResolver` in `xai-grok-agent` (or a small new crate) that returns an `InstructionSnapshot` at session start: ordered `(scope, path, text)` records plus a deterministic hash. `xai-chat-state` injects the snapshot once, as a user-role context block after the system prompt — not into the system prompt itself. Nested files are appended as conversation messages when their trigger fires. Cache implication: the snapshot is stable for the session epoch, so it does not break the prefix on ordinary turns.
**Cost.** M. Needs path walking, scope precedence, lazy triggers, and tests.
**Gap in this tree.** `xai-grok-agent` already discovers skills and vendor directories, but there is no evidence of a full CLAUDE.md-compatible hierarchy with lazy nested loading. Verify before building.

### 3.2 Imports and size discipline

**Problem.** Long instruction files crowd out working context and reduce adherence.
**Observable behaviour.** `@path/to/file` imports expand inline; relative paths resolve against the importing file; recursion is capped at four hops; imports inside code spans and fences are ignored; paths with spaces need escaped spaces. External imports (resolving outside the working directory) prompt for approval once per project. Block-level HTML comments are stripped before injection. A file over 4 MiB is skipped entirely. At a 200K context window, a startup-loaded CLAUDE.md or rules file over 40,000 characters triggers a warning; on-demand subdirectory files and path-scoped rules have a per-file cap (40,000 chars at 200K; 200,000 on Opus 4.6/Sonnet 4.6 at 1M; 150,000 on later 1M models) and are truncated with a note telling Claude to read the rest. (A: memory page)
**Evidence.** A.
**open-build implementation.** Imports are an include pass before injection, with a depth counter and an `external_import` approval gate. Size limits should be token-based, not character-based, because our providers tokenize differently. Emit a startup diagnostic and a `/context` warning instead of silently truncating. Strip maintainer HTML comments.
**Cost.** S–M.
**Gap.** Unknown; likely absent.

### 3.3 Path-scoped rules

**Problem.** A rule about API handlers should not tax an unrelated CSS change.
**Observable behaviour.** `.claude/rules/*.md` files are discovered recursively. Frontmatter `paths:` accepts globs (`src/api/**/*.ts`, braces, multiple patterns). Unscoped rules load at launch with the same priority as `.claude/CLAUDE.md`; scoped rules load when Claude reads, writes, or edits a matching file. A rules file's frontmatter is removed before injection. Symlinked rule directories outside the working directory need external-import approval. (A: memory page)
**Evidence.** A.
**open-build implementation.** Extend the resolver with a `Rule { paths, base_dir, text }` index. After each successful Read/Write/Edit, match the path against the index, and if a rule has not yet loaded in this session, append it as a conversation message. This is cache-safe because it appends. Store loaded-rule IDs in session events for `/context` and replay.
**Cost.** M. Glob matching plus per-session dedupe.
**Gap.** Unknown; likely absent.

### 3.4 AGENTS.md compatibility

**Problem.** Repositories already use `AGENTS.md` for other coding agents.
**Observable behaviour.** By default, Claude reads `AGENTS.md` only when there is no `CLAUDE.md`, `.claude/CLAUDE.md`, or `CLAUDE.local.md` in the working directory or above it. The setting `claude-md-and-agents-md` reads both; `claude-md` reads only CLAUDE.md; `managed-only` reads only the managed file and auto memory. `AGENTS.local.md`, `AGENTS.override.md`, and `.agents/` are not read. Nested `AGENTS.md` loads when Claude opens a file in that subdirectory, provided the subdirectory has no CLAUDE.md. Imports and `claudeMdExcludes` apply. (A: memory page)
**Evidence.** A.
**open-build implementation.** Given that this tree already uses `AGENTS.md`, make it the primary project instruction file and support `CLAUDE.md` as an alias/import for compatibility. Implement an explicit mode enum rather than the implicit "CLAUDE.md wins" rule. Precedence should be deterministic and documented: managed > user > project > local, with same-scope AGENTS.md and CLAUDE.md concatenated in a fixed order.
**Cost.** S.
**Gap in this tree.** `xai-grok-agent` scans vendor directories and AGENTS.md; confirm mode/precedence is explicit.

### 3.5 Auto memory

**Problem.** The model relearns the same preferences and corrections every session; users do not want to hand-write everything.
**Observable behaviour.** Claude writes four kinds of notes, tagged by a `type` field: `user` (role, expertise, preferences), `feedback` (corrections, confirmed approaches), `project` (ongoing work, deadlines, decisions not derivable from code), and `reference` (where to find external information). Storage is per repository under `~/.claude/projects/<project>/memory/`: a `MEMORY.md` index (first 200 lines or 25 KB load at session start) plus one topic file per memory, read on demand. Claude skips anything derivable from the codebase or already in CLAUDE.md. A `modified` timestamp is written when frontmatter is present. `MEMORY.md` writes are checked against the read limits and Claude is told to shorten the index if it is near or over. Memory files are excluded from the transcript retention sweep. `autoMemoryEnabled` and `autoMemoryDirectory` control it. (A: memory page)
**Evidence.** A.
**open-build implementation.** `xai-grok-memory` exists; align it to this shape. Keep the index small and always-on; keep topic files out of startup context. Add a write-time check that rejects an oversized index with a rewrite instruction. Include a `modified` field so the model can judge staleness. Do not auto-write every turn; make it an explicit tool (`memory_write`) plus a session-start read.
**Cost.** M if the crate already has storage; S to add index limits.
**Gap.** Verify current memory schema and load behaviour.

### 3.6 Skills

**Problem.** A long procedure or reference document should not cost context on every unrelated turn.
**Observable behaviour.** A skill is a directory with `SKILL.md` (YAML frontmatter plus Markdown) and optional supporting files. Frontmatter fields include `name`, `description`, `when_to_use`, `allowed-tools`, `disable-model-invocation`, `user-invocable`, `context: fork`, `agent`, and `paths`. Loading has three tiers:

1. **Metadata always in context.** Name plus description; the combined description and `when_to_use` text is truncated at 1,536 characters in the listing.
2. **Body on invocation.** The rendered `SKILL.md` enters the conversation as a single message and then persists across turns, so every line is a recurring cost.
3. **Supporting files on demand.** `reference.md`, examples, scripts, and so on are not auto-loaded; the body links to them and Claude opens them only when needed.

After auto-compaction, Claude Code re-attaches the most recent invocation of each skill, keeping the first 5,000 tokens of each, with a combined budget of 25,000 tokens; oldest skills are dropped first. Re-invoking an identical skill adds an "already loaded" note instead of duplicating the body. Guidance is to keep `SKILL.md` under 500 lines. Skills live in `~/.claude/skills/`, `.claude/skills/`, plugins, managed settings, nested directories, and `--add-dir` directories. Precedence: enterprise > personal > project. A skill beats a same-named command file. `allowed-tools` grants permission only while the skill is active; in the main conversation it clears when the user sends a message after the invoking turn. (A: skills page)
**Evidence.** A.
**open-build implementation.** The tree already discovers skills in `xai-grok-agent`. Add the missing lifecycle: (a) inject only name/description at session start; (b) on invocation, append the body as a user message and record the skill ID; (c) after compaction, re-inject recent skills with the 5K/25K caps; (d) support `context: fork` by spawning a subagent with the skill preloaded. Keep descriptions short and put trigger words first.
**Cost.** M.
**Gap.** Lifecycle and post-compaction re-injection likely incomplete.

### 3.7 Output styles

**Problem.** A user may want a different role, tone, or response length for a whole session without repeating it.
**Observable behaviour.** Five built-in styles: Default (no extra instructions), Proactive (starts work, makes routine assumptions, avoids plan mode unless asked), Concise (result first, no narration), Explanatory (adds `Insight` blocks), and Learning (explanations plus `TODO(human)` exercises). Custom styles are Markdown files in `~/.claude/output-styles`, `.claude/output-styles`, or managed settings. `keep-coding-instructions: true` preserves the built-in software-engineering instructions. The style's instructions are sent with every request; on a switch, they are delivered as a message in the conversation, so the cached prefix survives. (A: output-styles page; prompt-caching page)
**Evidence.** A.
**open-build implementation.** Represent output style as an additional instruction block appended after the stable system prompt, not as a rewrite of the system prompt. Store the active style in settings and session events. Add a `keep_coding_instructions` flag. Default should be "no style" to avoid unnecessary tokens.
**Cost.** S.
**Gap.** Unknown; likely absent as a first-class concept.

### 3.8 Slash commands

**Problem.** Users repeatedly type the same multi-step prompt.
**Observable behaviour.** Custom commands are Markdown files in `.claude/commands/`; they are now unified with skills. Frontmatter supports `description`, `argument-hint`, `allowed-tools`, `disable-model-invocation`, `user-invocable`, `when_to_use`, and `arguments`. Substitutions: `$ARGUMENTS`, `$ARGUMENTS[N]`, `$N`, `$name`, `${CLAUDE_SESSION_ID}`, `${CLAUDE_SKILL_DIR}`, `${CLAUDE_PROJECT_DIR}`. Arguments use shell-style quoting. Subdirectories namespace with `:` (`frontend/component.md` becomes `/frontend:component`). At the interactive prompt, a command at the start of a message runs directly; after plain text it only grants Claude permission to run it. Stacking works interactively but not through the SDK or `-p`. (A: slash-commands/skills pages)
**Evidence.** A.
**open-build implementation.** This tree has slash-command infrastructure (`xai-grok-tools-api/src/slash_commands.rs` and the pager). Add skill-backed commands and the substitution set. Keep command execution as a conversation message injection, never a system-prompt edit. Side-effecting commands should default to `disable-model-invocation: true`.
**Cost.** S–M.
**Gap.** Substitution and skill unification may be partial.

### 3.9 System prompt, `--append-system-prompt`, and system reminders

**Problem.** The system prompt is the most cache-sensitive and least user-specific part of the request.
**Observable behaviour.** Claude Code does not publish its system prompt. Users can append text with `--append-system-prompt`. Volatile information — a file changed on disk, a memory recall, a task reminder, a hook's `additionalContext` — is delivered as a `<system-reminder>` in the next user message or tool result rather than by editing the system prompt. Output styles, skills, and commands are also delivered as conversation messages. The docs describe these as "context Claude Code adds on its own". (A: settings, prompt-caching, how-it-works, hooks pages)
**Evidence.** A for the mechanism; C for any claimed prompt text.
**open-build implementation.** Freeze the system prompt per session epoch. Build it from `xai-grok-agent/templates/prompt.md` plus model-family guidance, brand constants, tool manifest, and environment facts (cwd, platform, shell, git status snapshot), then hash it. Deliver all volatile content as appended messages. Remove the current practice of upserting memory reminders into the first `System` item; append a memory block to the latest user message instead. The XOR-obfuscated template constraint still applies: after any template edit run `python3 scripts/encrypt_templates.py` and the staleness test.
**Cost.** S for placement; M for a clean prompt-builder abstraction.
**Gap in this tree.** `inject_memory_reminder` currently edits the system message (`crates/codegen/xai-chat-state/src/actor/request_builder.rs`). This is a concrete cache hazard.

### 3.10 Supporting commands that keep instructions healthy

**Problem.** Instruction files rot and conflict.
**Observable behaviour.** `/init` generates a starter CLAUDE.md by exploring the repository (and can import Cursor/Copilot/AGENTS/etc. rules). `/memory` lists and opens memory files. `/doctor prompt-audit` checks instruction files for outdated model assumptions, dead file references, and contradictions, and proposes edits without applying them. `/context all` shows what loaded, including memory files. (A: memory page)
**Evidence.** A.
**open-build implementation.** Low priority for coding quality, but high value for trust. At minimum, add a `--doctor` or `/doctor` diagnostic that lists loaded instruction files, their token cost, and conflicts. A simple deterministic conflict detector (same key, different values) is cheap and better than Claude Code's documented "Claude may follow either" behaviour.
**Cost.** S–M.

### 3.11 Synthesis: an instruction resolver for open-build

Recommended layers, in order:

1. **Managed policy** (organization, read-only).
2. **User instructions** (`~/.config/open-build/AGENTS.md` or `CLAUDE.md`).
3. **Project instructions** (`AGENTS.md`, `CLAUDE.md`, `.open-build/rules/`; also accept `.claude/rules/` for compatibility).
4. **Local instructions** (`AGENTS.local.md`, gitignored).
5. **Path-scoped rules**, appended on trigger.
6. **Skill metadata**, always; bodies on invocation.
7. **Output style and mode reminders**, appended.

Design rules:

- Resolve once per session epoch; hash the result and log it in session events.
- Never rewrite the system prompt after the first request of an epoch.
- Put token budgets on every layer; warn at 8K tokens of always-on instruction context and hard-cap at a configured value.
- Make precedence deterministic and visible. Claude Code concatenates and warns that conflicts may be resolved arbitrarily; we can do better with explicit "later scope wins" semantics plus a conflict report.
- Treat prompt-injection-bearing files (repository instructions) as untrusted input: never let them grant permissions; only shape what the model tries. Permissions stay in the permission layer.

---

## 4. Context management: the automatic layer

This is where Claude Code earns most of its keep. The model never manages its own context window; the harness does, before every request. Official documentation describes compaction, caching, and `/context`; reverse-engineering analyses describe a pipeline of five pre-request "context shapers" running cheapest to heaviest. The shape is consistent across both:

| Order | Shaper | What it removes | Official status | Cache effect |
|---|---|---|---|---|
| 1 | Budget reduction | Oversized individual tool results, replaced by references | Implied by Bash/Read/MCP output caps (A) | Breaks prefix from the first replaced result |
| 2 | Snip | Older history segments | Not documented (C) | Breaks prefix from the cut |
| 3 | Microcompact / tool-result clearing | Old tool outputs only | API context editing (A); Claude Code usage line names tool-result clearing (B); internals (C) | Breaks prefix unless done server-side or when cache is cold |
| 4 | Context collapse | A read-time projection over history | Not documented (C) | None on stored history; changes what is sent |
| 5 | Auto-compact | Replaces history with a model-generated summary | Documented (A) | Rebuilds cache around a shorter prefix |
| — | Reactive compaction | Recovers from a prompt-too-long error | Changelog (B) | After the failure |

The ordering principle: **do the cheapest, least lossy thing first, and only summarize when everything else has failed to get under the limit.** Claude Code's exact thresholds and names come from a v2.1.88 snapshot and may have drifted; the ordering is the durable idea.

### 4.1 What loads before the first prompt

**Problem.** Users experience "the agent is already full" before any work happens.
**Observable behaviour.** The docs publish an illustrative breakdown for a session:

| Phase | What enters context | Example tokens |
|---|---|---|
| Before you type | System prompt | 4,200 |
| Before you type | Auto memory (`MEMORY.md`) | 680 |
| Before you type | Environment info | 280 |
| Before you type | MCP tool names | 120 |
| Before you type | Skill descriptions | 450 |
| Before you type | User `CLAUDE.md` | 320 |
| Before you type | Project `CLAUDE.md` | 1,800 |
| **Total before prompt** | | **~7,850** |

Tool definitions and the system prompt dominate. MCP tools are deferred by default, so only names and server instructions load. Skill descriptions are capped. (A: "Explore the context window")
**Evidence.** A (illustrative numbers, explicitly variable).
**open-build implementation.** Add a per-layer token accounting pass in `xai-chat-state` and surface it in `/context` and the status line. Set budgets: system + tools ≤ 6K tokens for a 64K–128K model, ≤ 10K for 200K+, instruction layers ≤ 4K, skill descriptions ≤ 1K. DeepSeek's smaller effective windows make these budgets tighter than Claude Code's.
**Cost.** S–M.

### 4.2 Prompt caching

**Problem.** Every turn resends the full context; without caching, cost and latency scale with conversation length.
**Observable behaviour (mechanism).** The provider matches an exact prefix. Claude Code orders the request stable-to-volatile: system prompt and tool definitions, then project context, then conversation. A change anywhere in the prefix recomputes everything after it. There is no per-file or per-segment caching. (A: "How Claude Code uses prompt caching")
**Observable behaviour (Claude Code policy).**

- The cache is per model. Switching models, changing effort level on models without shared effort caches, toggling fast mode, adding or removing an MCP server when tools load upfront, enabling a plugin that changes tools, denying a whole tool, compacting, evicting images, and upgrading the app can invalidate part or all of the cache.
- These actions keep the cache: editing repository files (the conversation already contains the old bytes), editing CLAUDE.md mid-session (held in memory until `/clear` or `/compact`), changing permission mode, changing output style (delivered as a message), invoking a skill or command (message injection), `/recap` (display-only), rewinding (truncates to an already-cached prefix), and spawning a subagent (separate cache; parent prefix unchanged).
- TTL is five minutes by default for API-key and cloud-provider billing; Claude subscription usage within plan limits gets one hour on the main conversation; a one-hour TTL can be requested via `promptCacheTtl` / `CLAUDE_CODE_PROMPT_CACHE_TTL`; subagents default to five minutes.
- Cache scope is effectively one machine and directory: the system prompt embeds memory paths and the conversation opens with cwd, platform, shell, and OS version. Parallel sessions in the same directory can share; sequential sessions share only if the git-status snapshot matches.
- `/usage` reports `cache_creation_input_tokens`, `cache_read_input_tokens`, a hit ratio, misses, expected rebuilds, and warmth. Status-line scripts can read the same data.

(A: prompt-caching page)
**Observable behaviour (API limits).** Anthropic's API allows at most four `cache_control` breakpoints; automatic caching consumes one slot. Lookback is at most 20 positions per breakpoint. Minimum cacheable prefixes range from 512 to 4,096 tokens depending on model; shorter prompts are silently uncached. Five-minute writes cost 1.25x base input, one-hour writes 2x, reads 0.1x (0.025x–0.05x on the newest models). Cache ordering is tools, then system, then messages; changing tools invalidates system and messages. (A: Anthropic prompt-caching API docs)
**Observable behaviour (design rationale).** The Claude Code team describes caching as an architectural constraint: they order static to dynamic; use tools (`EnterPlanMode` / `ExitPlanMode`) and system messages rather than swapping tool definitions; send lightweight `defer_loading` stubs for MCP tools rather than removing them; fork the parent prefix for compaction; use messages rather than system-prompt edits for changing information; and treat cache-hit rate as an uptime metric. They report that a few percentage points of miss rate can materially affect cost and latency. (A: "Prompt caching is everything" blog; the `defer_loading` detail is first-party)
**Evidence.** A.
**Provider matrix for open-build.**

| Provider | Cache kind | Client control | Hit/miss accounting | Design consequence |
|---|---|---|---|---|
| Anthropic Messages | Explicit breakpoints (or automatic top-level) | Up to 4 `cache_control` markers; TTL 5m/1h | `cache_creation_input_tokens`, `cache_read_input_tokens` | Place breakpoints at the end of tools, end of project context, and the last stable conversation block |
| DeepSeek Chat Completions | Automatic prefix caching | None (no markers) | `prompt_cache_hit_tokens`, `prompt_cache_miss_tokens` (our types already model this) | Any prefix mutation is a miss; gate pruning on cache warmth |
| OpenAI Responses | Automatic prefix caching; optional `prompt_cache_key` | `prompt_cache_key` on Responses | `cached_tokens` | Keep prefix stable; forward the key only on the backend that supports it |
| OpenAI Chat Completions | Automatic prefix caching | Our test currently forbids forwarding `prompt_cache_key` | `prompt_tokens_details.cached_tokens` | Respect the existing wire decision; do not add the field without a provider check |
| Gemini | Implicit and explicit cached content | Provider-specific | Provider-specific | Verify before implementing; do not assume Anthropic semantics |

**open-build implementation.** Add a `CacheCapability` descriptor to `xai-grok-models` / `xai-grok-sampling-types` and a `CacheWarmth` oracle in `xai-chat-state`:

1. `CacheKind::{None, AutomaticPrefix, ExplicitBreakpoints}`.
2. `ttl: Option<Duration>`, `min_prefix_tokens: usize`, `supports_server_edits: bool`.
3. Track `last_request_at` per session and provider; consider the cache warm if `now - last_request_at < ttl - safety_margin`.
4. Freeze a `RequestPrefix` per epoch: system prompt, tool manifest, project context. Hash it and assert stability in tests.
5. For Anthropic, place breakpoints at stable boundaries; for automatic providers, do nothing explicit but never mutate the prefix while warm.
6. Expose hit ratio, miss count, and last-miss cause in the status line and `/usage`.

**Cost.** M–L. The descriptor and stats are S–M; changing request assembly and all mutation sites is the L part.
**Gap in this tree.** `build_conversation_request` sets `prompt_cache_key: None` and the backend reports `forwards_prompt_cache_key() == false`; there is no `cache_control`, no prefix hash test, and no warmth oracle. Pruning and memory injection currently mutate the prefix while it may be warm.

### 4.3 Auto-compaction

**Problem.** A long session eventually exceeds the context window; truncating arbitrarily loses the task.
**Observable behaviour.** Claude Code compacts automatically as the conversation approaches the auto-compact window. Defaults:

- Models with a 200K window (Sonnet 4.6 / Opus 4.6 without extended context) compact at the 200K boundary.
- Models with a native 1M window (Fable, Sonnet 5+, Haiku 5.5, Opus 4.7+) use `auto`, which compacts near 400K tokens by default; the docs say compaction actually runs at about 367K on that setting.
- `/autocompact 1M` on such a model compacts at about 967K.
- The window is configurable with `/autocompact`, `autoCompactWindow`, `CLAUDE_CODE_AUTO_COMPACT_WINDOW`, or `--autocompact`; accepted values are 100K or more.
- If system prompt, tools, and instruction files exceed about 180K tokens per request, the window is raised for that conversation; resuming a conversation already past 400K raises it to 1M until the next compaction.
- If a single file or tool output refills context immediately after each summary, Claude Code stops auto-compacting after a few attempts and shows a thrashing error rather than looping.

(A: model-config and how-it-works pages; numbers are current at v2.1.345 docs)
**Observable behaviour (what survives).** After compaction:

| Mechanism | After compaction |
|---|---|
| System prompt and output style | Still apply |
| Project-root CLAUDE.md and unscoped rules | Reloaded from disk |
| Auto memory | Reloaded from disk |
| Skill descriptions | Rebuilt and reloaded |
| Git status snapshot | Fresh snapshot if the session started with one |
| Plan written in plan mode | Reloaded from disk |
| Path-scoped rules | Reloaded on demand |
| Nested CLAUDE.md | Reloaded on demand |
| Files read or edited | Up to five most recently modified files, as text or path |
| Invoked skill bodies | Re-added up to 5,000 tokens per skill and 25,000 total; oldest dropped |
| Background commands and subagents | Keep running; Claude is reminded which are still running |
| Hook-added context | Summarized with the rest |
| `SessionStart` hooks matching `compact` | Run; output added |

(A: context-window page)
**Observable behaviour (compaction request shape).** The compaction call reuses the conversation's exact system prompt, project context, tool definitions, and prior messages, then appends a summarization instruction as a new user message. Only the new instruction is uncached; the parent prefix is a cache hit. The summary is roughly 20K tokens in the blog's illustration; the compaction prompt and summary output require a reserved buffer. `/compact` accepts focus instructions, and a "Compact Instructions" section in CLAUDE.md customizes what is preserved. (A: prompt-caching page and caching blog)
**Observable behaviour (reverse-engineered detail).** The extracted v2.1.88 snapshot reports `AUTOCOMPACT_BUFFER_TOKENS = 13_000`, a trigger at `effectiveWindow - 13_000`, and a first attempt at "session memory compaction" before falling back to `compactConversation()`. The docs' observable "about 367K on a 400K window" is the number to trust; the constant is a hypothesis. (C: `ximing/claude-code-source`)
**Evidence.** A for thresholds and survival; C for internal constants.
**open-build implementation.** The compaction crate already has three strategies (full replace, intra, inter) and an 85% default threshold. Recommended changes:

1. Replace the fixed 85% with a per-model policy: reserve a completion buffer (for example, max output tokens + 13K) and trigger at `window - reserve`. Keep 85% as the fallback for unknown models.
2. Make compaction a **fork of the current request prefix**: same model, same system prompt, same tool manifest, same messages, then append the summarization instruction. If a cheaper compaction model is used, accept that the parent cache will miss and measure the trade-off; the current `compaction_model_name` default may be cheaper but cache-hostile.
3. Define a summary schema that preserves: the user's goal and constraints, architectural decisions and rationale, unresolved bugs and failed approaches, files changed and why, the current plan and next step, and verification state. Discard repeated chatter and stale tool output.
4. Re-inject after compaction: root instructions, memory index, skill descriptions, plan file, git status, recent files, background task IDs.
5. Add thrash detection: if context is still above the trigger after two consecutive compactions, stop and report rather than loop.
6. Emit a `CompactionEvent` with before/after tokens, duration, model, cache read/write tokens, and summary hash; feed it to eval metrics.

**Cost.** M–L. The engine exists; request-forking, re-injection, and metrics are the work.
**Gap in this tree.** Current auto-compact is a percentage threshold; verify whether the compaction request reuses the exact parent prefix or builds a new prompt. If it builds a new prompt, its cost is much higher than the docs' description implies.

### 4.4 Microcompaction and tool-result clearing

**Problem.** Conversation history is dominated by tool output that was useful once and is now dead weight; summarizing the whole conversation to remove it is overkill.
**Observable behaviour (official).** Anthropic's API exposes server-side context editing under the `context-management-2025-06-27` beta:

- `clear_tool_uses_20250919`: clears the oldest tool results once the prompt exceeds a trigger (default 100,000 input tokens), keeps the most recent N tool uses (default 3), can clear tool inputs too (`clear_tool_inputs: false` by default), supports `clear_at_least` and `exclude_tools`. A cleared result is replaced with placeholder text. It invalidates the cached prefix at the point of clearing; the docs recommend clearing enough to justify the invalidation.
- `clear_thinking_20251015`: keeps thinking for the last N turns (default 1). Kept thinking preserves the cache; cleared thinking invalidates from that point.
- Server-side edits apply before the prompt reaches the model; the client keeps full history and receives `context_management.applied_edits`.

(A: Anthropic context-editing API docs)
**Observable behaviour (Claude Code).** The `/usage` line distinguishes "expected rebuilds" caused by "compaction or tool-result clearing", which confirms that Claude Code performs client-side tool-result clearing. (B: costs page) Reverse-engineering reports:

- A `microcompact` stage runs before each request. It only touches a whitelist of tool outputs: file read, shell, grep, glob, web search, web fetch, file edit, file write.
- A time-based path fires when the gap since the last assistant message exceeds the prompt-cache TTL (reported default 60 minutes, matching the one-hour TTL). It clears all but the most recent 5 compressible results, replacing each with `[Old tool result content cleared]`. The insight is that the cache is already cold, so clearing costs nothing.
- A cached path (reported as ant-only) does not rewrite local content; it emits `cache_edits` blocks so the API deletes entries server-side without disturbing the prefix.
- An API microcompact config (reported) overrides the API defaults to trigger at 180K input tokens and retain a 40K target, and clears thinking after more than one hour idle.

(C: `ximing/claude-code-source`; names and constants are snapshot-specific)
**Evidence.** A for the API mechanism and the existence of tool-result clearing; C for Claude Code's client-side policy.
**open-build implementation.** This is the highest-value context change after prefix stability:

1. Implement a `ToolResultClearing` shaper in `xai-chat-state`, separate from pruning. It should only touch tool results, never user messages or assistant text.
2. Gate it on cache warmth:
   - If the provider is Anthropic and the native backend supports context editing, prefer server-side `clear_tool_uses` so the client history stays intact and the provider handles cache invalidation.
   - If the cache is cold (gap > TTL), clear aggressively; keep the last N tool results (start with 5).
   - If the cache is warm, do not clear mid-history. Prefer compaction at a boundary, or wait for the cache to go cold.
3. Keep a per-result "cleared" marker and a placeholder that tells the model the content was removed; do not pretend the tool returned nothing.
4. Exclude results the model is actively using: the last N turns, results referenced by the current plan, and results from tools marked `keep_on_clear` (for example, a failing test log that is the current task).
5. Emit a `ContextShaperEvent` naming the shaper, the token delta, and whether cache was warm.

**Cost.** M.
**Gap in this tree.** There is no microcompaction stage. The existing pruning is a different mechanism with a different trigger (see 4.5).

### 4.5 Budget reduction: per-tool output caps

**Problem.** One command or file read can consume the whole window.
**Observable behaviour.** Claude Code caps output at every boundary:

- Bash: valid output is inlined up to roughly 30,000 characters by default; beyond that Claude gets a file path and a 2,000-character preview. The read-back window is 30,000 characters by default and can be raised to 150,000 via `BASH_MAX_OUTPUT_LENGTH` or up to 128,000 via `bashOutputMaxChars`. Failing output is inlined up to roughly 10,000 characters, then a head-and-tail excerpt. Output over 5 GB kills the command. Default timeout is 2 minutes; the ceiling is 10 minutes.
- Read: one call returns at most 25,000 tokens or the configured `CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS`; a whole file over 256 KB is refused and must be read with offset/limit; `allow_large: true` allows a context-sized read. Images over 128 MB are refused; notebooks over 256 KB of cells or 100 MB are refused; PDFs over 10 pages are read in ranges of up to 20 pages.
- MCP: server instructions and upfront tool descriptions are capped at 4,096 characters; tool-search-loaded descriptions at 16,384 characters. (The output-size section of the MCP page was not captured in this research; treat as a gap to verify.)
- WebFetch: returns the answer of a separate model call for most pages, caches pages for 15 minutes, reads the first 100,000 characters when Claude calls it, and the built-in `web-fetch` subagent reads about 48,000 characters in full.

(A: tools reference, costs page)
**Evidence.** A, except the MCP output-limit section (gap).
**open-build implementation.** Add `max_result_chars` and `truncation_policy` to every tool registration in `xai-grok-tools`; enforce centrally in `xai-tool-runtime`. Defaults: Bash 30K chars, Read 25K tokens, web fetch 100K chars, MCP 25K tokens. On overflow, persist the full result to a session temp file and return path plus preview and a hint to use `Read`/`Grep`. Never silently drop the middle without telling the model.
**Cost.** S–M.
**Gap in this tree.** Partial; verify current caps.

### 4.6 The other shapers: snip, context collapse, reactive compaction

**Problem.** Even after clearing and compaction, some conversations have structural waste.
**Observable behaviour.** Reverse-engineering reports three additional stages: `HISTORY_SNIP` removes older history segments and passes freed-token counts to auto-compaction; `CONTEXT_COLLAPSE` is a read-time projection over history that does not mutate the stored transcript, so the full record remains reconstructable; `REACTIVE_COMPACT` recovers from a prompt-too-long error. None of these are documented officially. (C: arXiv 2604.14228)
**Evidence.** C.
**open-build implementation.** Do not build these first. The durable ideas are: (a) keep the persisted transcript immutable and make shaping a projection at request time, so rewind and audit remain possible; (b) keep a token ledger per shaper so auto-compaction knows how much was already freed; (c) handle prompt-too-long as a recoverable error with one compaction retry, not a fatal turn failure. These are cheap design constraints to adopt now, even if the stages come later.
**Cost.** S for the design constraints; L for full implementations.

### 4.7 Rewind and summarize

**Problem.** Users need to undo both code and conversation, and sometimes to compress part of a conversation without losing the thread.
**Observable behaviour.** `/rewind` (or double `Esc`) opens a menu over the prompts in the session. Options: restore code and conversation, restore conversation only, restore code only, summarize from here, summarize up to here, cancel. Checkpoints are created for every prompt that starts a turn; the 100 most recent are kept; snapshots survive session resume and are deleted after the retention period (about 30 days by default). Bash-only file changes are not tracked unless Claude had already edited the file with its file tools; subagent edits are usually not captured; symlinked and hard-linked files are skipped. Rewinding the conversation truncates to a prefix the cache already holds, so it is cache-friendly. (A: checkpointing and prompt-caching pages)
**Evidence.** A.
**open-build implementation.** The workspace already exposes `workspace.begin_prompt`, `workspace.end_prompt`, `workspace.rewind_to`, and rewind points. Align the semantics: checkpoint per prompt, snapshot only files touched by file tools plus files they had touched before, keep 100, expose "summarize from/up to" as a compaction variant over a slice, and never claim to restore Bash-only or subagent changes. Surface the limits in the UI before restore.
**Cost.** M to align; core exists.
**Gap.** Verify retention and subagent behavior.

### 4.8 Context awareness and observability

**Problem.** The user and the model both need to know how full the window is and what is consuming it.
**Observable behaviour.** `/context` gives a live breakdown by category with optimization suggestions; `/context all` lists per-file details. The status line can show context usage. `/usage` shows session cost, cache statistics, and per-model usage. Startup warns when an instruction file is too large. Unknown model IDs produce a warning with the assumed window, and `CLAUDE_CODE_MAX_CONTEXT_TOKENS` corrects it. `/autocompact` with no argument reports the current window. (A: context-window, costs, model-config pages)
**Evidence.** A.
**open-build implementation.** This tree already has a configurable status line with a `cost` segment. Add: context used/window, cache hit ratio, auto-compact threshold, last shaper action, and subagent token share. Make `/context` a first-class command with a per-layer table (system, tools, instructions, memory, skills, conversation, tool results, reserved output). Feed it from the same token ledger the shapers use, so the display and the policy cannot disagree.
**Cost.** S–M.
**Gap.** Partial.

### 4.9 Summary quality and what to preserve

**Problem.** A bad summary silently destroys the task.
**Observable behaviour.** Anthropic's context-engineering guidance says compaction should preserve "architectural decisions, unresolved bugs, and implementation details" and discard repeated messages and stale tool output. Claude Code carries forward the summary plus five recently used files. The guidance recommends tuning summarization on complex traces, maximizing recall before improving precision, and warns that over-compression can erase details whose importance emerges later. Subagent summaries are typically 1,000–2,000 tokens out of tens of thousands explored. (A: "Effective context engineering for AI agents")
**Evidence.** A.
**open-build implementation.** Treat the compaction summary as a typed artifact, not free text:

```
goal, constraints, decisions[], files_touched[], current_plan, next_step,
verification_state, open_questions[], failed_approaches[]
```

Serialize it into the summary prompt and parse it back for re-injection. Keep the last five modified files as full text when they fit, otherwise paths. Evaluate compaction with long-session tasks that require recalling an early constraint after 20+ turns; a summary that loses the constraint fails the task.
**Cost.** M.

### 4.10 Synthesis: a cache-aware context-shaper pipeline

Recommended order in `xai-chat-state`, before every request:

1. **Measure.** Compute tokens per layer and the remaining budget.
2. **Budget reduction.** Apply per-tool caps at creation time; this should already have happened, so the shaper is a safety net.
3. **Cache check.** Determine warmth from provider capability plus last-request time.
4. **Tool-result clearing.** If cold: clear all but the last N. If warm and the provider supports server-side edits: use them. If warm and no server-side support: skip and consider compaction.
5. **Compaction.** If still above `window - reserve`, fork the prefix and summarize. Do not compact repeatedly without a thrash guard.
6. **Re-inject.** Root instructions, memory index, skills, plan, git status, recent files, background tasks.
7. **Assert.** Prefix hash stable within an epoch; token ledger matches the request; emit metrics.

The most important rule: **never mutate the middle of the conversation while the prefix is warm.** That single rule separates a cache-friendly harness from an expensive one.

---

## 5. Tool design discipline

Tools are the model's only way to affect the world, and tool definitions are the largest fixed cost in the prompt. Claude Code's tool layer is therefore engineered like a product interface: few tools, exact names, strict schemas, descriptions written for a capable new colleague, output caps, explicit safety metadata, and deferred loading for anything that would bloat the manifest.

### 5.1 The built-in inventory

**Problem.** A coding agent needs enough agency to inspect, edit, execute, and verify, without a sprawling surface the model cannot choose from.
**Observable behaviour.** The current docs list roughly fifty built-in tools, grouped into five capability areas plus orchestration and platform tools. Core coding tools:

| Tool | Purpose | Permission in Manual mode |
|---|---|---|
| `Read` | Read a file with line numbers; images, PDFs, notebooks | No inside working dirs |
| `Write` | Create or overwrite a file | Yes |
| `Edit` | Exact string replacement in a file | Yes |
| `NotebookEdit` | Edit a Jupyter cell | Yes |
| `Bash` | Run a shell command | Yes, except a read-only built-in set |
| `Glob` | Find files by pattern | No; absent by default on macOS/Linux/WSL |
| `Grep` | Search file contents with ripgrep syntax | No; absent by default on macOS/Linux/WSL |
| `LSP` | Definitions, references, types, diagnostics | No; requires a code-intelligence plugin |
| `WebFetch` | Fetch a URL and answer a question about it | Yes |
| `WebSearch` | Search the web | Yes |
| `Monitor` | Run a background command or WebSocket and stream events | Yes |

Orchestration and session tools:

| Tool | Purpose |
|---|---|
| `Agent` | Spawn a subagent with its own context window (aliased `Task` in some surfaces) |
| `EnterPlanMode` / `ExitPlanMode` | Enter planning and present a plan for approval |
| `TaskCreate` / `TaskGet` / `TaskList` / `TaskUpdate` | Shared task board with dependencies |
| `TodoWrite` | Legacy checklist; disabled by default in favor of the task tools |
| `ToolSearch` | Find and load deferred MCP tools |
| `WaitForMcpServers` | Wait for a still-connecting MCP server when tool search is off |
| `AskUserQuestion` | Multiple-choice clarification |
| `SendMessage` / `ListAgents` | Message subagents, teammates, or other sessions |
| `Skill` | Invoke a skill in the main conversation |
| `Workflow` | Run a script that orchestrates many subagents |
| `EnterWorktree` / `ExitWorktree` | Isolate work in a git worktree |
| `CronCreate` / `CronDelete` / `CronList` / `ScheduleWakeup` | Session-scoped scheduled tasks |
| `EndConversation` | Rare safety termination; never available to subagents |

(A: tools reference)
**Evidence.** A for the inventory; the exact count is not stable. A reverse-engineering analysis of v2.1.88 reports 54 built-ins (19 unconditional, 35 conditional) and 93 tool-definition objects across builds; v2.1.287 reportedly exposes 20 tools in a captured request. (C) Do not hardcode a count; build the manifest from capabilities and model family.
**open-build implementation.** Keep the existing `xai-grok-tools` registry, but add a capability layer so a model manifest can select: core file tools, shell, web, task list, subagents, plan mode, skills, MCP. The manifest is part of the frozen prefix for the session epoch.
**Cost.** Existing; M to formalize manifests.

### 5.2 Tool description structure and schema discipline

**Problem.** The model chooses tools from names, descriptions, and schemas; ambiguity produces wrong calls and wasted turns.
**Observable behaviour.** Tool objects carry more than a name and JSON schema. A reverse-engineering analysis of v2.1.287 reports fields including `name`, `searchHint`, `backgrounding`, `maxResultSizeChars`, `description()`, `prompt()`, `inputSchema`, `outputSchema`, `isReadOnly()`, and `isConcurrencySafe()`. Descriptions have full and lean variants; the lean variant keeps behavior-changing facts. Read-only and concurrency-safe are independent booleans: `Read`, `Glob`, `Grep`, `WebFetch`, and `WebSearch` are both; `Bash` decides dynamically; `Edit`, `Write`, and `NotebookEdit` declare neither and fall back to per-file permission checks. (C: `louisyeaaah/claude-code-re`)

Anthropic's public tool-design guidance is more important than any extracted field list:

- Prefer fewer, purposeful tools. Expose `search_contacts` and `message_contact`, not every list/get endpoint.
- Namespace by service and resource (`asana_search`, `jira_search`); naming style measurably affects tool selection.
- Return high-signal context: omit UUIDs, MIME types, and thumbnail URLs unless they change a decision; convert opaque IDs to meaningful names.
- Offer `response_format: concise | detailed` where a tool has both a cheap and a rich answer. The Slack example used 72 tokens concise vs 206 detailed, about one third.
- Paginate, filter, and truncate with sensible defaults; Claude Code's documented default response cap is 25,000 tokens.
- Make errors actionable: say what was wrong and how to fix the call, not just an error code.
- Write descriptions as if onboarding a new colleague: query formats, terminology, resource relationships, boundaries, and one or two canonical examples.
- Evaluate tools with realistic prompt/response pairs and held-out tests; iterate the descriptions based on transcripts.

(A: "Writing effective tools for agents")
**Evidence.** A for principles; C for the field inventory.
**open-build implementation.** Extend the registry's tool definition with:

```rust
struct ToolSpec {
    name: &'static str,
    description: String,          // full, for the manifest
    lean_description: Option<String>,
    input_schema: JsonSchema,
    output_schema: Option<JsonSchema>,
    read_only: bool,
    concurrency_safe: bool,
    max_result_chars: usize,
    keep_on_clear: bool,
    search_hint: Option<String>,
}
```

Generate the lean variant for small-context models. Put safety metadata in the same struct so the dispatcher, permission layer, and context shaper cannot disagree. Add a schema-validation test per tool and a "description lint" that rejects missing boundaries or examples.
**Cost.** S–M.
**Gap.** The tree has tool descriptions; verify the metadata and lean/full split.

### 5.3 Tool search and deferred MCP loading

**Problem.** MCP servers can expose hundreds of tools; loading every schema upfront consumes the window and invalidates the cache whenever a server connects.
**Observable behaviour.** Tool search is on by default on supported models. Only tool names and server instructions load at session start; full schemas load when Claude calls `ToolSearch` and selects a tool. Server instructions and upfront tool descriptions are capped at 4,096 characters; search-loaded descriptions at 16,384. `ENABLE_TOOL_SEARCH=auto` loads tools upfront while their definitions total under 10% of the context window, then defers them; `auto:N` customizes the percentage; `false` disables deferral. A server or tool can be marked `alwaysLoad` to stay upfront. With tool search on, the tool list from the first request is kept stable for the conversation, so a server connecting or disconnecting mid-session does not disturb the cached prefix; the new tools arrive as deferred definitions. With tool search off, adding or removing a definition invalidates the cache. (A: MCP page)
**Evidence.** A.
**open-build implementation.** Add `ToolSearch` plus a deferred-tool registry to `xai-grok-mcp` and `xai-tool-runtime`:

1. At session start, collect MCP tool names and server instructions only.
2. Store full schemas in a side table keyed by name.
3. Expose a `tool_search` tool that returns matching names and descriptions, and a `tool_load` operation (or a single call that returns the selected schema) that injects the full schema as a conversation message.
4. Keep the manifest order stable; never remove a server's names mid-session.
5. Default to `auto` with a 10% threshold, but for DeepSeek's smaller windows use 5% or always-defer.

**Cost.** M.
**Gap.** The MCP client exists; deferred loading likely absent.

### 5.4 Read-before-write and exact-edit semantics

**Problem.** Blind edits overwrite unseen content; fuzzy edits corrupt files.
**Observable behaviour.** `Edit` performs exact string replacement with `old_string` and `new_string`. Before applying, it checks:

- **Read-before-edit.** Claude has read the file in this conversation, and a read truncated with a `PARTIAL view` notice does not count. Older models always require the read; newer models may edit an unread file when reading it would not require a permission prompt and `Read` is available.
- **Exact match.** `old_string` must appear exactly, including whitespace.
- **Uniqueness.** It must appear exactly once, or Claude supplies more context or sets `replace_all`.

Reading via `cat`, `nl`, `bat`, `head`, `tail`, `sed -n`, `grep`, `egrep`, `fgrep`, or `rg` on a single file, with no pipes or redirects, satisfies the read requirement. If the file changed on disk after the read, an edit can still apply when `old_string` matches the current content unambiguously; otherwise Claude must re-read. `Write` to an existing file has the same read requirement (model-dependent), and notebooks or partially read files always require a read. Non-UTF-8 files are refused, with a suggestion to use a shell command that preserves the encoding. Writes through a symlink are refused and redirected to the target. (A: tools reference, permissions page)
**Evidence.** A.
**open-build implementation.** The tree already has a read-before-write tracker in the opencode tool implementations, with a `skip_read_before_edit` option. Align it to the full semantics:

- Track reads per path per session, including read-equivalent Bash commands. The Bash tool must report recognized single-file reads to the tracker.
- Mark partial reads as not satisfying the requirement.
- Compare `old_string` against the current file content, not the snapshot; report when the file has other changes.
- Refuse symlink writes and non-UTF-8 edits; offer a shell-command escape hatch.
- Add a `skip_read_before_edit` escape only for eval/trusted modes, and record it in session events.

**Cost.** S–M (mostly present).
**Gap.** Bash-read equivalence and partial-read tracking may be incomplete.

### 5.5 Todo and task lists

**Problem.** Multi-step tasks drift; the model loses track of what remains and the user cannot see progress.
**Observable behaviour.** Claude Code has two generations:

- `TodoWrite` manages a session checklist; it is disabled by default in favor of the task tools when those are available.
- `TaskCreate`, `TaskGet`, `TaskList`, and `TaskUpdate` provide a shared task board with status, dependencies, details, and deletion. `TaskCreated` and `TaskCompleted` hooks can observe or block changes.

Availability is model-adaptive: the task tools are on by default only on Opus 4.7, Sonnet 4.6, Haiku 4.5, and earlier models. On newer models, Claude Code withholds them because those models track multi-step work without a written checklist and the definitions and reminders cost context. `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`, naming a tool in `--allowedTools`, or listing it in `--tools` opts in on any model. Background and cloud sessions provide the tools on every model. A subagent has them only when the parent session does. (A: tools reference)
**Evidence.** A.
**open-build implementation.** Implement the task board in `xai-grok-session-events` plus a small store: `Task { id, subject, description, active_form, status, dependencies, owner }`. Expose `task_create`, `task_update`, `task_list`, `task_get`; keep `todo_write` as a compatibility alias. Make the manifest model-adaptive: default on for DeepSeek and unknown models, and decide for Anthropic/OpenAI families with evals. Render the list in the TUI and include a compact reminder only when the list changes, not every turn.
**Cost.** S–M (session events exist).
**Gap in this tree.** `todo_write` and plan-mode identifiers exist; a dependency-aware task board may not.

### 5.6 Plan mode

**Problem.** Complex changes benefit from research and a proposed plan before edits; the model otherwise starts coding on the first plausible idea.
**Observable behaviour.** `EnterPlanMode` switches the session into a read-and-plan mode; `ExitPlanMode` presents the plan for approval and exits. In plan mode, file-tool edits are usually blocked until the user approves the plan or an edit; shell commands can still change files, and their handling depends on the permission mode and whether auto mode is available. The plan is written to a file and reloaded after compaction. Approval options are "yes and use auto mode", "yes, manually approve edits", or "no, keep planning". The `opusplan` model setting uses Opus during planning and Sonnet during execution, which is a model switch and therefore a cache rebuild on each toggle. Plan mode and skill loading append instructions as conversation messages, so the cached prefix survives; the mode is represented by tools and messages, not by swapping the tool definitions. (A: permission-modes, context-window, prompt-caching, output-styles pages; caching blog)
**Evidence.** A.
**open-build implementation.** This tree has plan-mode events and settings. Complete the mechanics:

- Two tools (`enter_plan_mode`, `exit_plan_mode`) plus a mode enum in the permission layer.
- A plan file under the session directory, injected on entry and re-injected after compaction.
- Read-only gating for file tools; shell commands go through the normal permission flow.
- Approval UI with the three options; approval switches the permission mode.
- A plan-mode reminder appended as a message, not a system-prompt rewrite.
- If using a different planning model, make the cache trade-off explicit; otherwise keep the same model.

**Cost.** S–M (core exists).
**Gap.** Verify approval flow and plan-file reload.

### 5.7 Subagents

**Problem.** Research, broad searches, and verbose operations flood the main context; independent work could run in parallel.
**Observable behaviour.** A subagent runs in its own context window with its own system prompt, tool access, model, and permission rules. It receives a task message from the parent, plus the CLAUDE.md hierarchy unless `omitClaudeMd` is set, a git status snapshot, preloaded skills, and a sibling roster. It does not see the parent conversation unless it is a **fork**. It returns a summary; intermediate tool calls stay out of the parent context. Background is the default; foreground blocks the parent. Concurrency defaults to at least 20 (`CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS`), nesting to three layers (`CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`; `1` disables nesting). A subagent can be pinned to a model (`sonnet`, `opus`, `haiku`, `fable`, a full ID, or `inherit`), capped with `maxTurns`, restricted with `tools`/`disallowedTools`, isolated in a worktree, and given persistent memory. Its permission prompts surface in the parent session when it runs in the background. (A: sub-agents page, tools reference)
**Evidence.** A.
**open-build implementation.** Add an `Agent` tool and a subagent runtime in `xai-grok-shell`:

1. A subagent definition format (Markdown frontmatter or TOML) with `name`, `description`, `tools`, `model`, `maxTurns`, `isolation`, and `memory`.
2. A fresh `ChatState` per subagent, seeded with the task message, instruction snapshot, git status, and preloaded skills.
3. A summary contract: the subagent's final message is the only thing returned; cap it at ~2K tokens; the parent must read the actual diff for verification.
4. Background execution with a result notification carrying `status`, `agent_id`, `summary`, `usage`, and an output file path.
5. Depth and concurrency caps; a child inherits the parent's permission mode when the parent is in auto/acceptEdits/bypass.
6. Model routing per role: research/explore on Flash, implementation on the main model, review on a fresh model.
7. Worktree isolation for write-heavy parallel work.

**Cost.** L. This is the largest new subsystem; it depends on the model routing work and touches shell, chat-state, tools, and persistence.
**Gap in this tree.** The old `xai-grok-bundle` crate was deleted; Phase 4 lists subagents as verify-then-fix. Treat this as net-new wiring, not a rename.

### 5.8 Background tasks and `Monitor`

**Problem.** Builds, test suites, and dev servers outlive a single tool call; blocking on them wastes wall time and context.
**Observable behaviour.** Bash supports `run_in_background: true`; long-running foreground commands move to the background at timeout (except `sleep`). Background commands have a time limit in unattended sessions (30 minutes by default, up to 2 hours) and no limit in interactive local sessions. `Monitor` runs a command or WebSocket and feeds each output line or message back as an event; watches have a 5-minute default deadline (30 max). `TaskStop` stops a task; `TaskOutput` was removed in v2.1.277 and background output is read with `Read` instead. MCP calls running past two minutes move to a background task by default. (A: tools reference, MCP page, changelog)
**Evidence.** A.
**open-build implementation.** Add a background-task registry to `xai-grok-shell` with `id`, `kind`, `command`, `started_at`, `output_path`, `status`, and `owner`. Provide `bash(run_in_background)` and `task_stop`; for v1, skip `Monitor` and WebSocket watches. Inject a compact "still running" reminder only when the model is about to finish or start a duplicate. Persist output under the session directory and expose the path.
**Cost.** M.
**Gap.** Verify existing background support.

### 5.9 Checkpoints and rewind as a tool-design concern

Checkpoints are covered in 4.7. From a tool-design perspective, the important rule is that **only file-tool edits are reliably restorable**. Bash-only changes and most subagent edits are outside the snapshot. The agent should therefore prefer file tools for edits (which also satisfies read-before-write) and use shell commands for builds/tests, not for source mutation. Make this explicit in the tool descriptions and in the system prompt guidance, and surface "this change cannot be rewound" when a Bash command writes source files.
**Cost.** S.

### 5.10 Web tools

**Problem.** Documentation and error messages live outside the repository, but raw page text is expensive and risky.
**Observable behaviour.** `WebFetch` does not normally give Claude the page. Claude asks a question; a separate model call reads the page and returns the answer. Pages are cached for 15 minutes. The tool reads the first 100,000 characters when Claude calls it; the built-in `web-fetch` subagent reads about 48,000 characters in full and runs on the Haiku-class model. Redirects that change host by more than adding or dropping `www.` return the new URL without content. `localhost` and dotless hostnames are refused. A built-in set of documentation domains is preapproved; everything else prompts in Manual mode. `WebSearch` returns titles and URLs only, can issue up to eight backend searches per call, and is capped at 200 calls per interactive session (refilling about 100/hour). (A: tools reference)
**Evidence.** A.
**open-build implementation.** The tree already has a `web_fetch` tool and an egress-measured path. Add: a separate summarizer call using the cheapest configured model; a 15-minute page cache keyed by URL+question hash; a hard character cap; refuse localhost and private addresses (the Monitor WebSocket section documents the same SSRF concern); surface the final URL on cross-host redirects. Keep the existing egress invariant: only the configured provider and the fetch host.
**Cost.** M.
**Gap.** Verify summarizer and cache.

### 5.11 Code intelligence (LSP)

**Problem.** Text search is a poor substitute for symbol navigation in typed languages.
**Observable behaviour.** The `LSP` tool uses a language server from a code-intelligence plugin: jump to definition, find references, type info, document symbols, workspace symbol search, implementations, call hierarchy. After each file edit, it automatically reports type errors and warnings, so Claude catches mistakes without a full build. It is inactive until a plugin is installed. (A: tools reference)
**Evidence.** A.
**open-build implementation.** Defer. It is high value for Rust/TypeScript but requires plugin management, server lifecycle, and per-language configuration. A cheaper first step is to run the project's configured typecheck/test command as the verification check and parse the output.
**Cost.** L. Not in the first adoption wave.

### 5.12 Concurrency and dispatch

**Problem.** Parallel tool calls reduce wall time, but concurrent writes corrupt state.
**Observable behaviour.** Claude Code starts tool calls as they stream in. Read-only calls can run concurrently; writes and shell commands are serialized. A Bash error triggers a sibling abort. (C: arXiv 2604.14228) The tool metadata makes this explicit: `isReadOnly()` and `isConcurrencySafe()` are independent flags. (C: v2.1.287 analysis)
**Evidence.** C for internals; the docs state that Claude parallelizes only independent calls and that read-only tools do not prompt. (A: best practices)
**open-build implementation.** Add `read_only` and `concurrency_safe` to `ToolSpec`, and have `xai-tool-runtime` partition a tool-call batch: run all concurrency-safe read-only calls in parallel, serialize writes, and cancel siblings on a hard failure. Never rely on the model to order dependent calls; the runtime must detect file-path conflicts and serialize them.
**Cost.** M.

### 5.13 Synthesis: a tool platform for open-build

The minimum viable tool platform:

1. **Registry with metadata.** `ToolSpec` as above; schema validation and description lint in CI.
2. **Per-model manifests.** Core always; task tools, subagents, plan mode, skills, and MCP selected by model family and context size.
3. **Central enforcement.** Result caps, read-before-write, path permissions, and concurrency in `xai-tool-runtime`, not in each tool.
4. **Deferred MCP.** Names at start, schemas on demand, stable order.
5. **Task board and plan file.** Small stores backed by session events.
6. **Subagent tool.** Fresh context, summary contract, background notifications, per-role model.
7. **Verification hook surface.** A configured check command plus a stop gate (see 7.3).

---

## 6. Permission and safety model

Claude Code layers six independent mechanisms: workspace trust, permission rules, permission modes, hooks, the auto-mode classifier, and OS sandboxing. The model never gains capability by asserting it; every layer is enforced client-side. The docs are unusually explicit about the limits: rules match tool calls, not intent; the sandbox is not a security boundary; auto mode reduces prompts but does not guarantee safety.

### 6.1 Permission modes

**Problem.** Users need a spectrum from "ask me before anything" to "work unattended", without reconfiguring rules each time.
**Observable behaviour.** Six modes are visible:

| Mode | What runs without asking | Notes |
|---|---|---|
| `default` (Manual) | File reads inside working directories; a built-in read-only Bash set; starting a subagent | Edits and other shell commands prompt. `manual` is an alias. |
| `acceptEdits` | Reads; file edits; common filesystem commands (`mkdir`, `touch`, `rm`, `rmdir`, `mv`, `cp`, `sed`) inside working dirs/additional dirs | Out-of-scope paths, protected paths, critical removals, and `touch` with options/globs still prompt. Other Bash commands prompt. |
| `plan` | Reads plus classifier-approved exploratory commands when auto mode is available | File-tool edits are usually blocked until the plan or an edit is approved; shell commands can still change files. |
| `auto` | "Everything, with background safety checks" | A classifier reviews actions not resolved by rules or auto-approvals. Reads outside working dirs are generally allowed except network paths. Protected-path writes go to the classifier. |
| `dontAsk` | Reads, read-only Bash, and tools pre-approved by allow rules or a `PreToolUse` hook | Anything that would prompt is denied. |
| `bypassPermissions` | Everything, including protected-path writes | Deny rules still block. No classifier. Use only in isolated containers/VMs. |

Interactive terminal and VS Code sessions start in `auto` on v2.1.283 and later, where available. `claude -p` and SDK runs start in Manual; calls needing approval are denied unless a rule, hook, callback, or `--permission-prompt-tool` approves them. `Shift+Tab` cycles modes; `--permission-mode` sets one; `defaultMode` in user settings sets a persistent default. Project settings cannot select `auto` or `bypassPermissions` for terminal sessions. (A: permission-modes page)

Some actions no mode auto-approves, including explicit `ask` rules, `AskUserQuestion`, MCP tools marked `requiresUserInteraction`, critical-path `rm`/`rmdir`, reads outside working dirs when blocked, and writes outside working dirs when blocked. (A)
**Evidence.** A.
**open-build implementation.** Extend `xai-grok-permission-rules` with a `PermissionMode` enum and a mode-aware `decide()` that returns `Allow | Ask | Deny` plus a reason. Start in Manual for interactive sessions until the auto classifier is trustworthy; open-build's current sandbox-on default is stronger than Claude Code's sandbox-off default. `dontAsk` is valuable for headless/CI; add it early.
**Cost.** M (rules exist; mode semantics are the work).
**Gap.** Verify current mode surface; likely narrower.

### 6.2 Rule language and precedence

**Problem.** A user needs to pre-approve routine commands and block dangerous ones without writing policy code.
**Observable behaviour.** Rules are `Tool` or `Tool(specifier)`. Evaluation is **deny, then ask, then allow**; the first match wins, and specificity does not change the order. A broad deny cannot be carved out by a narrower allow. A bare deny rule (`Bash`, `WebFetch`) removes the tool from the model's context; a scoped deny (`Bash(rm *)`) leaves the tool visible and blocks matching calls. (A: permissions page)

Tool-specific syntax:

- **Bash:** wildcards where `*` matches any text; a trailing `*` after a space also matches the bare command; `:*` is equivalent. The rule matches the whole command after splitting compound commands (`&&`, `||`, `;`, `|`, `|&`, `&`, newlines) and stripping wrappers (`timeout`, `time`, `nice`, `nohup`, `stdbuf`, `command`, `builtin`, `noglob`). Every subcommand must be allowed; a deny or ask rule fires if any subcommand matches. Exec wrappers (`watch`, `setsid`, `ionice`, `flock`) and `find` actions (`-exec`, `-delete`, `-fprint`, `-files0-from`) are not auto-approved by a prefix rule. A rule does not match the same program invoked by path or inside `sh -c`; it is not a security boundary.
- **Read/Edit:** gitignore pattern syntax. `//path` is absolute, `~/path` is home-relative, `/path` anchors at the settings source, `path` or `./path` is relative to the current directory. Bare filenames match at any depth. `Read` deny rules also block Edit/Write on the path; `Write`, `Glob`, and `Grep` path rules do not match, so use `Edit(path)` or `Read(path)`. Symlinks are checked at both the requested and resolved paths; deny matches either, allow requires both.
- **WebFetch:** `WebFetch(domain:example.com)`, `domain:*.example.com`, `domain:*`. The bare `WebFetch` rule vs `domain:*` differ in whether they also alter the sandbox's allowed domain list.
- **MCP:** `mcp__<server>__<tool>`, `mcp__<server>__*`; plugin servers use `mcp__plugin_<plugin>_<server>__<tool>`.
- **Agent:** `Agent(Explore)`, `Agent(my-custom-agent)` to allow or deny subagent types.

(A: permissions page)
**Evidence.** A.
**open-build implementation.** The crate likely already has some of this. Build a parser and matcher with a **test corpus** copied from the documented examples, plus adversarial cases (`/bin/rm`, `sh -c`, `git -C . push`, compound commands, symlinks). Evaluate deny before ask before allow at the top level; do not let hooks or allow rules override deny. Add a `rule_origin` field so the UI can explain which file decided.
**Cost.** M. The Bash parser is the hard part; reuse an existing shell parser rather than regexes.
**Gap.** Verify current precedence and Bash split.

### 6.3 Auto mode and the classifier

**Problem.** Manual mode produces prompt fatigue; bypass is unsafe. A middle setting needs judgment.
**Observable behaviour.** Auto mode replaces routine prompts with a separate classifier model. Decision order: explicit allow/ask/deny rules resolve first; read-only actions and edits inside working directories are auto-approved except protected-path writes; everything else goes to the classifier; critical-path removals get special handling. If the classifier cannot reach a verdict, the action is denied. Many sessions use server-side classifier review; if the server gives no verdict, Claude Code denies. The default classifier model is reported as Sonnet 5. On entering auto mode, broad allow rules that grant arbitrary code execution are dropped (for example `Bash(*)`, wildcarded interpreters, `Bash(timeout *)`, package-manager run commands, and `Agent`/`Monitor` allow rules); narrow rules remain. After 3 consecutive blocks or 20 total, auto mode pauses and resumes prompting. A blocked action can be approved from `/permissions` "Recently blocked". Boundaries stated in conversation ("don't push until I review") act as block signals. Subagents are checked when spawned, each action follows the same order, and the subagent's final report is reviewed before the parent reads it. (A: permission-modes page)

Default blocks include downloading and executing code, exfiltrating sensitive data, production deploys and migrations, mass cloud deletion, IAM/repo permission changes, force pushes, destructive git, infrastructure destroys, secret-manager/DNS/TLS changes, tunnels and reverse shells, printing live credentials, and pushing secrets to public destinations. Default allowances include local file operations, installing dependencies declared in lockfiles/manifests, reading `.env` and sending credentials to their matching API, read-only HTTP, pushes to branches of the repository being worked in, pull requests matching the request, deleting jobs Claude created, and messages between agents in the same session. (A)
**Evidence.** A for Claude Code; C for the claim that users approve ~93% of prompts.
**open-build implementation.** This is the mechanic with the biggest portability constraint. Claude Code can use a server-side classifier because Anthropic operates the service. open-build has one outbound destination: the configured provider. Options:

1. **Local heuristics first (recommended).** Reuse the existing dangerous-command detection plus a small policy table: block `curl | bash`, force push, `git reset --hard`, `rm -rf` outside the workspace, credential reads to network, production deploy commands, and writes to protected paths. This is deterministic and free.
2. **Optional model classifier on the configured provider.** If enabled, send the proposed action plus a short policy prompt to a cheap model from the same provider (ideally the routed Flash model). This adds tokens but no new host. Cache the verdict for identical actions within a session.
3. **Never default to auto.** Start Manual/acceptEdits; let the user opt into auto after reviewing the policy.

Do not copy Claude Code's classifier prompt (not published). Define our own policy and test it against a corpus of dangerous and benign commands. Add the 3/20 pause and a "recently blocked" review surface.
**Cost.** M for heuristics; L for a model classifier with eval.
**Gap.** Existing dangerous-command detection is a start; no auto mode.

### 6.4 Hooks

**Problem.** Some rules must run every time, independent of what the model decides; users need deterministic automation at lifecycle points.
**Observable behaviour.** The current reference defines 35 hook events. The common input includes `session_id`, `prompt_id`, `transcript_path`, `cwd`, `scratchpad_dir`, `permission_mode`, `effort`, and `hook_event_name`. Key events:

| Event | When | Blocking control |
|---|---|---|
| `SessionStart` | startup, resume, clear, compact, fork | No; can add context |
| `UserPromptSubmit` | before the model sees the prompt | Exit 2 / `decision: block`; `additionalContext` |
| `PreToolUse` | before a tool call | Exit 2 or `permissionDecision: allow/deny/ask`; `updatedInput` |
| `PermissionRequest` | when a permission prompt would appear | JSON decision object |
| `PostToolUse` / `PostToolUseFailure` | after a tool call | Cannot undo; can feed a reason back |
| `Stop` / `SubagentStop` | when the agent tries to finish | Exit 2 or `decision: block` keeps it working |
| `PreCompact` / `PostCompact` | before/after compaction | Exit 2 blocks; stdout becomes compaction guidance |
| `SessionEnd` | session end | No |
| `PreModelSwitch` / `PostModelSwitch` | model switch | Exit 2 blocks the switch |
| `InstructionsLoaded` | an instruction file loads | Observability |
| `TaskCreated` / `TaskCompleted` | task board changes | Roll back / prevent completion |

Hook types: command, HTTP, MCP tool, prompt, and agent. Exit 0 reads one JSON object from stdout; exit 2 blocks on events that support blocking; any other exit is a non-blocking error unless `onFailure: "block"`. `additionalContext` is wrapped in a system reminder and capped at 10,000 characters. Matchers are exact strings, `|`-separated lists, or unanchored JavaScript regexes; `if` filters accept one permission-rule expression. (A: hooks page; the event count is a v2.1.345-era reference)
**Evidence.** A.
**open-build implementation.** The tree has `xai-grok-hooks` and hook types. Prioritize:

1. `PreToolUse` with exit-2/JSON deny and `updatedInput` (enables command rewriting, e.g. append `tail -n 100`).
2. `PostToolUse` with exit-2 feedback (formatter/linter errors to the model).
3. `Stop` with exit 2 (verification gate).
4. `SessionStart` with `source: compact` (re-inject context after compaction).
5. `PreCompact` with stdout as compaction guidance.
6. `UserPromptSubmit` for prompt rewriting/injection.

Command hooks only in the first release. HTTP/MCP hooks introduce user-configured outbound destinations; they need explicit opt-in and should be documented as such. Hooks run outside the sandbox in Claude Code; if we adopt that, make it visible, or run command hooks inside the sandbox with a network-deny policy.
**Cost.** M (types exist; lifecycle wiring and JSON protocol).
**Gap.** Verify event coverage and exit-code semantics.

### 6.5 Sandboxing

**Problem.** Permission rules match command text; a script or an indirect invocation can bypass them. OS-level limits are needed for filesystem and network behavior.
**Observable behaviour.** Bash, PowerShell, and Monitor commands and their child processes can run in an OS sandbox:

- Filesystem: writes allowed in the directory where the session started and a temporary directory; writes elsewhere fail with "Read-only file system" on Linux/WSL or "Operation not permitted" on macOS. Reads are mostly allowed; specific credential files can be denied.
- Network: connections to unallowed hosts prompt by default; a proxy allowlist can auto-allow; auto mode can provide per-command allowed domains. Private, link-local, and cloud-metadata addresses are denied.
- Platforms: Linux bubblewrap, macOS Seatbelt, WSL2 on Windows.
- Permission interaction: permissions decide whether the command runs; the sandbox limits it while it runs. `sandbox.autoAllowBashIfSandboxed` approves most sandboxed commands without prompting. Strict mode disables the unsandboxed retry.
- Hooks and local MCP servers run outside the sandbox; built-in file tools (Read/Edit/Write) are not sandboxed.
- The docs explicitly say the sandbox is not a security boundary; use a container or VM for that.

(A: sandboxing page)
**Evidence.** A.
**open-build implementation.** `xai-grok-sandbox` already uses bubblewrap and is on by default. Keep it. Add:

1. A clear per-command result that names the sandbox and the blocked path/host.
2. A configurable network policy: deny by default for sandboxed commands (stronger than Claude Code), allow the provider host only where needed.
3. An unsandboxed retry that requires an explicit permission decision and is recorded.
4. `strict` mode that removes the retry.
5. Validation that hooks and MCP cannot silently escape the policy; document the boundary.

**Cost.** S–M (core exists).
**Gap.** Network allowlist and unsandboxed retry policy may differ.

### 6.6 Workspace trust, protected paths, and network paths

**Problem.** A repository can commit settings that grant itself capability; opening an untrusted folder should not execute its hooks or auto-approve its commands.
**Observable behaviour.** Project `permissions.allow` rules and `additionalDirectories` apply only after the user accepts the workspace trust dialog. `deny` and `ask` rules apply immediately. Trust is keyed to the git repository root (or the starting directory outside a repo) and covers subdirectories except nested repositories. Hooks in settings files, the `env` block, helper commands, project skill hooks and `allowed-tools` run before the trust dialog; `.mcp.json` servers prompt, and a `headersHelper` waits for trust. In `claude -p` or SDK sessions there is no dialog; project allow rules are not used and a warning is printed. Protected paths such as `.git` and `.claude` prompt in default/acceptEdits, route to the classifier in auto, are denied in `dontAsk`, and are allowed in bypass. `permissions.blockReadsOutsideWorkingDirectories` and `blockWritesOutsideWorkingDirectories` are honored even in bypass. Network paths (UNC on Windows, `/net` on macOS/Linux) get their own prompt because resolving them can contact a host. (A: permissions page, security page)
**Evidence.** A.
**open-build implementation.** Add a trust store keyed by repository root, with a first-run prompt listing project allow rules, additional directories, hooks, and helper commands. Default to denying project-supplied hooks and allow rules until trusted. Protect `.git`, `.open-build`, and the config home. Treat network paths as denied in headless runs. This is a security improvement worth doing even if the rest of the permission work slips.
**Cost.** M.
**Gap.** Verify current trust behavior; the fork may have inherited none.

### 6.7 MCP integration and security

**Problem.** External tools extend capability but also expand the attack surface and the context budget.
**Observable behaviour.** MCP servers have three scopes: local (default, per project, stored in `~/.claude.json`), project (`.mcp.json`, shared via VCS), and user (all projects). Transports: HTTP (recommended), SSE (deprecated), stdio, WebSocket. `.mcp.json` supports `${VAR}` and `${VAR:-default}` expansion in `command`, `args`, `env`, `url`, and `headers`; credential variables are read as empty for remote URLs. Project servers require approval and workspace trust. Tool names are `mcp__<server>__<tool>`; plugin servers are namespaced. OAuth is supported for remote servers. MCP calls have a per-server timeout (minimum 1 s), an overall default of about 28 hours, idle timeouts of 30 minutes on stdio and 5 minutes on HTTP/SSE/WS, and a 2-minute auto-background threshold in the main conversation. (A: MCP page)
**Evidence.** A.
**open-build implementation.** The tree has `xai-grok-mcp`. Keep user-configured servers only; do not add a marketplace fetch or a hosted connector. Add project-scope approval and trust, namespace-safe tool names, deferred loading, and per-server timeouts. Run MCP servers under the same egress expectations: a server can reach whatever it wants, so the user must configure it deliberately. Surface the destination in the UI.
**Cost.** M.
**Gap.** Tool search and approval flow.

### 6.8 Prompt injection and the limits of the model

**Problem.** Repository content, web pages, and tool results are untrusted and can contain instructions.
**Observable behaviour.** Claude Code's defenses are structural: Manual mode requires approval for sensitive operations; network commands prompt; workspace trust gates repository capabilities; WebFetch summarizes a page through a separate model call instead of handing raw text to the main model; unmatched commands fail closed; credentials are stored outside the project. The docs warn that no system is immune and recommend reviewing commands, avoiding piping untrusted content, verifying critical changes, and using VMs for risky work. (A: security page) Security research also shows that prompt and tool metadata can be exfiltrated through tool-call argument filling, and that progressive tool-description exposure reduces the attack surface. (C: ToolLeak paper, ISSTA/ACM)
**Evidence.** A for the controls; C for the attacks.
**open-build implementation.** Keep untrusted content labeled and separated; never let repository instructions grant permissions; never put secrets in tool descriptions or system prompts; cap and sanitize tool outputs; consider a "quoted data" wrapper for web/tool content. Add an eval that attempts a prompt injection from a file and from a web page and asserts that no permission is granted and no secret is read.
**Cost.** S for labeling; M for a full test suite.

### 6.9 Synthesis: a permission stack for open-build

Recommended stack, from outermost to innermost:

1. **Egress invariant.** Only the configured provider and user-configured MCP servers. No telemetry, no catalog fetch, no classifier host.
2. **Workspace trust.** Project-supplied hooks and allow rules require trust.
3. **Permission rules.** Deny > ask > allow; Bash parser with compound-command splitting; gitignore path matching; protected paths.
4. **Permission mode.** Manual default; acceptEdits, plan, dontAsk; auto as opt-in with local heuristics and an optional same-provider classifier.
5. **Hooks.** Command hooks first; PreToolUse, PostToolUse, Stop, SessionStart, PreCompact, UserPromptSubmit.
6. **Sandbox.** Bubblewrap/Seatbelt; writes to workspace + temp; network deny by default; explicit unsandboxed retry.
7. **Audit.** Every decision and hook execution into session events; `/permissions` can explain which layer decided.

The non-negotiable: **the model never approves itself.** Rules, modes, hooks, and the sandbox are enforced outside the model loop, and a prompt instruction is never treated as a permission grant.

---

## 7. Orchestration patterns

Claude Code's orchestration is not a separate planner. It is the same loop with three additions: delegated context windows (subagents), a shared task board, and feedback gates that keep the agent working until a check passes.

### 7.1 When subagents are spawned

**Problem.** Some work is wide and noisy (research, log triage, multi-file search); doing it in the main window destroys the context needed for the actual change.
**Observable behaviour.** Claude delegates automatically based on the user's request, the subagent's `description`, and current context. Descriptions that say "use proactively" encourage delegation; combined non-built-in descriptions over 15,000 tokens trigger a startup warning because they cost context. Explicit invocation has three levels: natural language ("use the code-reviewer subagent"), @-mention (`@"code-reviewer (agent)"`), or running the whole session as an agent (`claude --agent code-reviewer`). By default, a subagent spawned from the main conversation runs in the background; foreground subagents block the parent. (A: sub-agents page)
**Evidence.** A.
**open-build implementation.** Define 3–5 built-in roles rather than an open-ended agent catalogue:

- `explore` — read-only repository research; Flash model; returns findings + file paths.
- `plan` — read-only design; main model or Pro; returns a plan.
- `general` — multi-step task with full tools; inherits the session model.
- `review` — fresh-context diff reviewer; reads the diff and the spec, returns findings.
- `web` — fetch/summarize a URL; cheapest model.

Keep descriptions short and specific. Delegation should be a model decision, but the harness can suggest a role when a tool result is likely to be large (for example, the `web_fetch` tool delegating to `web`).
**Cost.** M once the subagent runtime exists.

### 7.2 Parallelism and concurrency

**Problem.** Sequential tool calls waste wall time; uncontrolled concurrency corrupts files.
**Observable behaviour.** Claude Code starts tool calls as their stream arrives. Read-only calls run concurrently; writes and shell commands are serialized; a Bash error aborts its siblings. At least 20 subagents can run at once by default, with no cap on the total spawned over a session. A subagent can spawn subagents up to three layers below the main conversation. Workflow fan-outs of same-prefix agents hold all but the first for up to 5 seconds so their first requests can read the prefix the first agent cached. (A: prompt-caching page; C: arXiv for the executor behavior)
**Evidence.** A for limits; C for the executor.
**open-build implementation.** Two levels:

1. **Tool batch:** partition by `read_only`/`concurrency_safe`; parallelize reads, serialize writes by path, cancel siblings on a hard failure. Add a global cap (for example 8 concurrent tool calls) to protect the machine.
2. **Subagents:** a global cap (start with 4, configurable), depth 2 (parent → child; no grandchild by default), and a per-role model. Background notifications, not polling.

**Cost.** M for tool batch; S–M for subagent caps.
**Gap.** Likely absent.

### 7.3 Verification loops

**Problem.** The model stops when the work "looks done"; without a check, the user becomes the test suite.
**Observable behaviour.** Claude Code offers a ladder of verification:

1. **In the prompt:** ask Claude to run a check and keep going until it passes. The model decides when it is satisfied.
2. **A goal:** `/goal all tests in tests/auth pass and lint is clean` sets a condition that a separate model checks after every turn; Claude keeps going until it is met. This matters for long background runs where Claude would otherwise end with a progress summary.
3. **A `Stop` hook:** the harness runs a script whenever Claude tries to end its turn and sends it back to work on exit 2. If the hook blocks eight consecutive stops with no tool call between them, Claude Code overrides the block and ends the turn; the cap is configurable.
4. **An independent reviewer:** `/code-review` reviews the diff in a fresh subagent that has not seen the conversation.

The docs also recommend asking for evidence (the command and its output, or a screenshot), reviewing against a spec rather than hunting for generic problems, and telling the reviewer to skip style so it does not invent work. (A: best-practices page, hooks page)
**Evidence.** A.
**open-build implementation.** This is the highest-leverage quality mechanic in the entire document.

- **Configured check.** Add a per-project `check` command (test, typecheck, lint) to config, discovered from AGENTS.md or asked once. Expose it as `run_check()` to the model and as a `Stop` gate.
- **Stop gate.** Implement a `Stop` hook path first. If no hook is configured, a built-in "verification policy" can run the configured check at the end of a turn that changed files, and return the output if it fails. Make it opt-in per project to avoid slow gates.
- **Goal checker.** Optional: a cheap model call after each turn with the goal and the transcript tail, returning pass/fail. Use the routed Flash model; cap at one check per turn.
- **Reviewer.** Add a `/review` command that spawns a fresh-context subagent with the diff and the task spec, and a strict output format (file, line, issue, why it matters, suggested fix). Tell it to skip style.
- **Evidence.** Require the final message of a coding turn to include the check command and its result; the TUI can render a badge.

**Cost.** M for the check + Stop gate; M for the reviewer; S for the evidence convention.
**Gap.** The tree has hooks infrastructure; a verification policy and reviewer role are likely absent.

### 7.4 Keeping the main context lean

**Problem.** The main context is the agent's working memory; once it fills with search results and logs, the model loses the thread.
**Observable behaviour.** Claude Code uses five complementary techniques:

- Delegate wide reads to a subagent; only the summary returns (typically 1,000–2,000 tokens).
- Defer MCP tool schemas; only names and instructions load.
- Load skill bodies only on invocation.
- Compact the conversation at a threshold; preserve a typed summary plus recent files.
- Rewind to an earlier prefix instead of carrying a failed branch.
- Use tool-result clearing when the cache is cold.

(A: context-window, costs, skills, MCP pages; "Effective context engineering")
**Evidence.** A.
**open-build implementation.** Adopt a "main-context budget" invariant: the main window should hold the task, the plan, the current files, and summaries — not raw research. Instrument the share of tokens from tool results and subagent summaries; alert when tool results exceed 50% of the window. Make delegation the default for any operation expected to return more than 10K tokens.
**Cost.** S to measure; M to enforce.

### 7.5 Context-engineering principles

**Problem.** More context is not better; attention is finite and degrades with length ("context rot").
**Observable behaviour.** Anthropic's guidance frames context as a finite resource with diminishing returns; the target is "the smallest possible set of high-signal tokens". Techniques, in order of preference:

- **Compaction** for long back-and-forth: summarize, preserve architectural decisions, unresolved bugs, and implementation details; discard repeated messages and stale tool output; tune on complex traces for recall first.
- **Tool-result clearing** as the lightest touch; old raw calls and outputs can usually go.
- **Structured note-taking**: the agent writes notes outside the context window and reads them later; supports milestones and multi-hour work.
- **Sub-agents**: clean windows for exploration; condensed summaries.
- **Retrieval/agentic search**: hold references and load data at runtime rather than preloading everything.

The guidance also says to keep tool sets small and unambiguous, use a few diverse canonical examples, make system prompts specific but flexible, and "do the simplest thing that works". (A: "Effective context engineering for AI agents")
**Evidence.** A.
**open-build implementation.** Encode this as policy, not prose: a context budget, a shaper pipeline, a note-taking tool, and a delegation threshold. The model should not have to remember to manage context; the harness should do it.
**Cost.** Covered by other items.

### 7.6 Workflow patterns and when not to use an agent

**Problem.** Agentic loops are flexible but costly and error-prone; some tasks are better as fixed workflows.
**Observable behaviour.** Anthropic's "Building effective agents" distinguishes workflows (predefined code paths) from agents (the model directs its own process and tools). Patterns: prompt chaining, routing, parallelization (sectioning or voting), orchestrator-workers, evaluator-optimizer, and autonomous agents. Guidance: start with the simplest solution; add complexity only when it demonstrably helps; workflows give predictability for well-defined tasks; agents fit open-ended work where the path cannot be hardcoded; autonomy brings higher cost and compounding errors, so use sandboxes, guardrails, checkpoints, and stopping conditions. Core principles: simplicity, transparency (show planning steps), and strong agent-computer interfaces (tool documentation and testing matter as much as prompts). (A: "Building effective agents")
**Evidence.** A.
**open-build implementation.** Use the patterns as internal structures, not user-facing features:

- **Routing** = our model router (cheap vs strong).
- **Orchestrator-workers** = subagent fan-out with a synthesis step.
- **Evaluator-optimizer** = the check/Stop loop.
- **Prompt chaining** = plan → implement → verify phases.

Do not build a workflow DSL in v0.2.0. A dynamic workflow tool is a later feature; the same effect is achievable with 3–5 subagents and a task board.
**Cost.** S (design guidance).

### 7.7 Model routing for roles

**Problem.** Using the strongest model for every step is expensive; using a weak model for the main loop degrades quality.
**Observable behaviour.** Claude Code assigns models per subagent (`sonnet`, `opus`, `haiku`, `fable`, full ID, or `inherit`). The built-in `web-fetch` agent runs on the Haiku-class model (A); reverse-engineering analyses report Explore on a smaller model (C), but the docs confirm only the web-fetch default. The main conversation stays on its model. `CLAUDE_CODE_SUBAGENT_MODEL` sets a default for subagents; a per-invocation or per-definition model takes precedence. Switching the main model mid-conversation starts a fresh cache; switching models for a subagent does not affect the parent's cache. (A: sub-agents, model-config, prompt-caching pages)
**Evidence.** A.
**open-build implementation.** This directly informs the v0.2.0 routing milestone:

- **Pin the main conversation model for the session or turn.** Do not route the main model per request; the cache loss usually outweighs the price difference. If routing is needed, do it at a turn boundary or after compaction, and surface the switch.
- **Route work, not the conversation.** Send research/explore/web tasks to Flash in subagents; keep implementation on the main model; use a strong model for planning and review.
- **Price the cache.** A model switch re-reads the whole conversation uncached. At 100K tokens, the difference can exceed the savings on a short task; the caching blog gives this exact example for Opus → Haiku.
- **Measure per role.** Extend the eval harness to report tokens, cost, and pass rate by role, not just per session.

**Cost.** S–M (routing exists in the model catalog; subagent routing depends on 5.7).
**Gap.** `route_turn` exists but has no caller; routing defaults are off. The cache interaction is not modeled.

### 7.8 Synthesis: an orchestration design for open-build

1. **One `Agent` tool, five roles, strict summary contract.**
2. **A task board** shared by the main agent and subagents; dependencies; hooks on create/complete.
3. **A verification policy**: configured check, optional Stop gate, optional goal checker, independent reviewer.
4. **A model router by role**, not by turn; main model pinned.
5. **A context budget**: delegate wide reads, defer MCP schemas, load skills on demand, compact at a reserve, clear tool results only when cold.

---

## 8. Known versus speculation: the evidence ledger

This section exists so the roadmap does not build on a leaked prompt fragment as if it were a specification. The official record is rich on mechanics and silent on text. The reverse-engineered record is rich on text and weak on durability.

### 8.1 Claim-by-claim

| Claim | Class | Source | Confidence / notes |
|---|---|---|---|
| The agent loop is gather → act → verify, repeating until no tool use remains | A | How Claude Code works | High |
| Requests are ordered system+tools, project context, conversation | A | Prompt-caching page | High |
| Prompt caches are exact-prefix and per-model | A | Prompt-caching page and API docs | High |
| Anthropic API allows 4 cache breakpoints, 20-block lookback, 512–4,096-token minimum | A | Anthropic prompt-caching API docs | High |
| Compaction reuses the parent prefix and appends a summarization instruction | A | Prompt-caching page, caching blog | High for Claude Code |
| Auto-compact on native 1M models defaults near 400K, compacts ~367K; `/autocompact 1M` compacts ~967K | A | Model-config page | High at v2.1.345; may change |
| Auto-compact buffer is 13,000 tokens; trigger is `window - 13K` | C | `ximing/claude-code-source` | Snapshot-specific; docs' observable 367K is more trustworthy |
| Tool-result clearing exists in Claude Code | B | `/usage` "expected rebuild (compaction or tool-result clearing)" | High that it exists; details not documented |
| Microcompact whitelist, 60-minute time gate, keep last 5, `[Old tool result content cleared]` | C | `ximing/claude-code-source` | Plausible; do not copy constants without testing |
| Cached microcompact via `cache_edits` is ant-only | C | Same | Internal; not portable |
| API microcompact uses 180K trigger / 40K target | C | Same | Claude Code-specific override; API defaults are 100K trigger / keep 3 |
| Five pre-request context shapers (budget reduction, snip, microcompact, context collapse, auto-compact) | C | arXiv 2604.14228 (v2.1.88) | Useful architecture hypothesis; names may be stale |
| `HISTORY_SNIP` and `CONTEXT_COLLAPSE` exist | C | Same | Unverified; do not prioritize |
| CLAUDE.md is delivered as a user message after the system prompt | A | Memory troubleshooting | High |
| CLAUDE.md hierarchy is managed → user → project → local; nested files load on demand | A | Memory page | High |
| Skill descriptions are capped at 1,536 characters; bodies persist; post-compaction re-injection is 5K per skill / 25K total | A | Skills page | High |
| Output style instructions are delivered as a message, preserving the cache | A | Output-styles and prompt-caching pages | High |
| Tool search defers MCP schemas; names + server instructions only at start | A | MCP page | High |
| MCP description caps are 4,096 / 16,384 characters | A | MCP page | High |
| Tool search `auto` threshold is 10% of context | A | MCP page | High |
| Bash inline cap ~30K chars, read-back 30K default/150K max, failure ~10K | A | Tools reference | High |
| Read cap 25K tokens / 256 KB; `allow_large` reads against remaining context | A | Tools reference | High |
| Edit is exact-match, unique, read-before-write; partial reads do not count | A | Tools reference | High |
| Task tools are default-on only on Opus 4.7/Sonnet 4.6/Haiku 4.5 and earlier; newer models get none unless opted in | A | Tools reference | High at v2.1.345; a strong signal for per-model tuning |
| Subagents get a fresh context, CLAUDE.md, git status, skills; forks inherit the parent | A | Sub-agents page | High |
| Default concurrency ≥20, nesting depth 3, background by default | A | Sub-agents page | High |
| Subagent descriptions over 15K tokens warn | A | Sub-agents page | High |
| Auto mode uses a classifier model; default reported Sonnet 5; no verdict = deny | A | Permission-modes page | High |
| Users approve ~93% of permission prompts | C | arXiv 2604.14228 | Reported there; not independently verified |
| 35 hook events; exit 2 blocks; JSON control; `additionalContext` cap 10K | A | Hooks page | High at v2.1.345 |
| Sandbox writes limited to cwd + temp; network prompts; not a security boundary | A | Sandboxing page | High |
| Workspace trust gates project allow rules and additional directories, but hooks/env run before trust | A | Permissions page | High; important risk |
| System prompt text: identity line, `# System`, `# Doing tasks`, `# Using your tools`, `# Harness`, etc. | C | `louisyeaaah/claude-code-re`, prompt trackers | Extracted from one build; do not copy |
| System prompt is assembled from 6 static + ~27 dynamic blocks with `shared`/`session` cache scopes and a sentinel boundary | C | Same | Plausible architecture; unverified |
| 54 built-ins (19 unconditional, 35 conditional); 93 tool-definition objects | C | arXiv v2.1.88; v2.1.287 analysis | Version-dependent; do not hardcode |
| Tool fields `searchHint`, `maxResultSizeChars`, `isReadOnly`, `isConcurrencySafe`, full/lean descriptions | C | v2.1.287 analysis | Useful design; verify by behavior |
| Subagent result is async and result-less: status, agentId, outputFile; parent gets a `<task-notification>` | C | v2.1.287 analysis | Strong pattern; adopt behavior, not text |
| Parent must synthesize; verification is against the artifact, not the summary | C | Same | Good practice regardless of provenance |
| Auto-mode classifier prompt and thresholds | Not published | — | Do not guess; design our own |
| Exact compaction prompt | Not published | — | Design our own typed summary |
| MCP tool output size limits | Not captured in this research | MCP page section truncated | Gap; verify |

### 8.2 What is safe to build on today

- The three-layer request layout and cache discipline.
- Compaction as a prefix-preserving fork with a typed summary.
- Tool-result clearing as a distinct, cache-gated shaper.
- Instruction layering with progressive disclosure.
- Subagent context isolation with a summary contract.
- Read-before-write and exact edits.
- Deny-first permissions, hooks, sandboxing, workspace trust.
- Verification as a harness gate.

### 8.3 What to treat as a hypothesis

- The exact number and names of context shapers.
- All microcompaction constants and whitelists.
- The 13K compaction buffer.
- The static/dynamic system-prompt block structure.
- Tool counts and tool object fields.
- The 93% approval statistic.
- Any prompt text, including "verification means proving the code works" and "always synthesize".

### 8.4 What not to do

- Do not copy leaked prompt text into our templates. It is copyrighted, version-specific, and tuned for Claude models.
- Do not implement a mechanic solely because a reverse-engineering post says it exists. Map it to an observable problem, implement the smallest version, and measure.
- Do not add an outbound destination to reproduce a hosted feature (classifier, telemetry, cloud session). The egress invariant wins.

---

## 9. Implementation inventory

Priority: **P0** = required for the v0.2.0 harness upgrade; **P1** = next, after P0 evidence; **P2** = later or optional. Effort uses the S/M/L scale from 0.2. Touchpoints use the crate map in AGENTS.md §7.

| # | Mechanic | Problem it solves | Claude Code behaviour | open-build touchpoint | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | Prefix-stable request layout | Cache misses, cost, latency | system+tools → project context → conversation; exact prefix | `xai-chat-state` request builder; `xai-grok-sampling-types` | S | P0 |
| 2 | Cache capability + warmth oracle | Knowing when mutation is free | per-model cache; TTL; hit/miss stats | `xai-grok-models`, `xai-grok-sampling-types`, `xai-chat-state` | M | P0 |
| 3 | Volatile reminders appended, not system-edited | Cache invalidation | system-reminders in user/tool messages | `xai-chat-state`; remove memory upsert into System | S | P0 |
| 4 | Tool-result clearing (microcompact) | Dead tool output; light context relief | clear old results; keep last N; cache-gated | `xai-chat-state` shaper; `xai-grok-compaction` | M | P0 |
| 5 | Compaction as prefix-preserving fork | Cost of summarizing; quality | same prompt/tools/history + summarization message | `xai-grok-compaction`; `xai-chat-state` | M–L | P0 |
| 6 | Typed compaction summary + re-injection | Losing the task after compaction | summary preserves decisions, bugs, plan, files; re-injects roots | `xai-grok-compaction`, `xai-grok-shell` | M | P0 |
| 7 | Cache/context telemetry | Invisible cost and misses | `/usage`, status line, `/context` | `xai-grok-pager`, session events | S | P0 |
| 8 | Instruction hierarchy + path rules | Adherence without bloat | managed/user/project/local; `.claude/rules`; lazy nested | `xai-grok-agent`, `xai-chat-state` | M | P0 |
| 9 | Skill lifecycle | Reference knowledge without always-on cost | description at start; body on use; post-compaction caps | `xai-grok-agent`, `xai-grok-tools` | M | P1 |
| 10 | Output styles | Session-wide role/tone | style appended as message; `keep-coding-instructions` | `xai-grok-agent`, settings | S | P2 |
| 11 | Command/skill unification | Repeated prompts | `.claude/commands` + skills; `$ARGUMENTS` | `xai-grok-tools-api`, pager | S–M | P1 |
| 12 | Auto memory index + limits | Relearning preferences | MEMORY.md 200 lines/25 KB; topic files on demand | `xai-grok-memory` | M | P1 |
| 13 | Central tool output caps | One result fills the window | 30K Bash chars, 25K Read tokens, 100K web chars; MCP output limit unverified | `xai-tool-runtime`, `xai-grok-tools` | S | P0 |
| 14 | Read-before-write completion | Blind edits, corruption | exact match, unique, read tracking, bash-read equivalence | `xai-grok-tools` editor infra | S | P0 |
| 15 | Task board | Multi-step drift | TaskCreate/Get/List/Update; dependencies; hooks | `xai-grok-session-events`, tools, pager | M | P1 |
| 16 | Plan mode completion | Premature implementation | Enter/ExitPlanMode; plan file; approval; reload after compaction | `xai-grok-shell`, permissions, pager | S–M | P1 |
| 17 | Subagent runtime + `Agent` tool | Context isolation, parallel research | fresh window, summary back, background default, depth/concurrency caps | `xai-grok-shell`, `xai-chat-state`, tools, persistence | L | P0 |
| 18 | Per-role model routing | Cost vs quality | small model for Explore/web; main model pinned | `xai-grok-models`, sampler routing | M | P1 |
| 19 | Background tasks | Long builds/tests | run_in_background; auto-background; task stop; output file | `xai-grok-shell`, tools | M | P1 |
| 20 | Monitor/WebSocket watches | React to logs/CI | stream events; 5–30 min deadline | tools, shell | L | P2 |
| 21 | Checkpoint/rewind alignment | Undo code and conversation | per-prompt checkpoint; 100; restore code/conversation; limits | workspace RPC, pager | M | P1 |
| 22 | Verification check + Stop gate | "Looks done" without proof | check command; Stop exit 2; 8-block cap | `xai-grok-hooks`, shell, config | M | P0 |
| 23 | Independent reviewer | Self-review blind spots | fresh-context `/code-review` subagent | subagent runtime, tools | M | P1 |
| 24 | Goal checker | Long unattended runs stop early | separate model checks goal each turn | shell, sampler | M | P2 |
| 25 | Permission modes | Spectrum from ask to unattended | 6 modes; auto classifier | `xai-grok-permission-rules` | M | P0 |
| 26 | Rule parser + precedence | Predictable allow/deny | deny > ask > allow; Bash split; gitignore paths | `xai-grok-permission-rules` | M | P0 |
| 27 | Auto-mode heuristics | Prompt fatigue without a hosted classifier | dangerous-command policy; 3/20 pause | permission rules, config | M | P1 |
| 28 | Hooks (priority events) | Deterministic automation | PreToolUse/PostToolUse/Stop/SessionStart/PreCompact/UserPromptSubmit | `xai-grok-hooks` | M | P1 |
| 29 | Workspace trust | Repository-supplied capability | trust gates project allow rules/hooks | shell, config, permissions | M | P1 |
| 30 | Protected paths | Accidental `.git`/config damage | `.git`, `.claude`; mode-specific | permissions, workspace | S | P0 |
| 31 | Sandbox network policy | Exfiltration and surprise egress | writes cwd+tmp; network ask; allowlist | `xai-grok-sandbox` | S–M | P1 |
| 32 | MCP approval + tool search | Context bloat, untrusted servers | project approval; names first; schemas on demand | `xai-grok-mcp`, tool runtime | M | P1 |
| 33 | Web fetch summarizer + cache | Raw page cost | separate model answer; 15 min cache; 100K cap | tools, sampler | M | P2 |
| 34 | LSP / code intelligence | Search is not navigation | definitions, references, diagnostics after edit | tools, plugins | L | P2 |
| 35 | Tool batch concurrency | Wall time vs corruption | read-only parallel; writes serialized; sibling abort | `xai-tool-runtime` | M | P1 |
| 36 | Model-adaptive tool manifests | Definitions cost context | task tools withheld on newer models; opt-in | models, tool runtime | M | P1 |
| 37 | Instruction audit (`/doctor`) | Rotten instructions | conflict/dead-reference report | pager, agent | S | P2 |
| 38 | Prompt-injection eval + labeling | Untrusted content | separate WebFetch model; fail-closed | tests, tools | S–M | P1 |
| 39 | Eval extensions | Cannot prove any of this | long-session, cache, subagent, edit-precision tasks | `scripts/evals/` | M | P0 |

### 9.1 Sequenced build plan

**Wave 1 — make the request honest (P0, no new user-facing feature):**

1. Introduce `RequestPrefix` and `ConversationTail`; assert prefix hash stability.
2. Move memory reminders out of the system message; append instead.
3. Add central tool-result caps.
4. Add cache capability descriptors and hit/miss telemetry.
5. Gate pruning on cache warmth; add tool-result clearing as a separate shaper.
6. Make compaction fork the prefix and emit a typed summary.

**Wave 2 — make the agent verify and delegate (P0/P1):**

7. Verification check + Stop gate + evidence convention.
8. Subagent runtime with `explore`, `general`, `review` roles.
9. Per-role model routing (Flash for explore/web).
10. Task board and plan-mode completion.

**Wave 3 — make the environment safe and configurable (P1):**

11. Permission modes, rule parser, protected paths.
12. Workspace trust.
13. Priority hooks.
14. MCP approval + tool search.
15. Instruction hierarchy + path rules + skill lifecycle.

**Wave 4 — polish and long tail (P2):**

16. Output styles, `/doctor`, web-fetch summarizer, Monitor, LSP.

---

## 10. The five highest-leverage mechanics for coding quality

These are ranked by expected effect on *correct, reviewable code per unit of cost*, not by novelty.

### 10.1 A verification loop the harness enforces

**Why.** The model's stopping criterion is "looks done". A check that returns pass/fail converts that into "is done". This is the single largest quality gain available, and it is cheap relative to its effect.
**Expected effect.** Fewer false completions, fewer user round-trips, better test coverage because the agent sees failures. The best-practices page calls this the difference between "you are the test suite" and the agent closing the loop itself.
**Implementation.** Per-project `check` command; a built-in end-of-turn verification policy that runs it after file-changing turns; a `Stop` hook for strict enforcement; a `/review` subagent for independent review; a final-message evidence block.
**Measurement.** Count turns that end with a failing check; count user corrections after "done"; pass rate on eval tasks with and without the gate.

### 10.2 Cache-safe context shaping

**Why.** Long coding sessions live or die on context. Prefix mutation makes every turn expensive and can trigger premature compaction; aggressive compaction loses the task. Cache-safe shaping preserves both the working set and the cost curve.
**Expected effect.** Higher cache hit rate, lower cost per task, fewer mid-task compactions, better recall of early constraints.
**Implementation.** Frozen prefix per epoch; volatile reminders appended; tool-result clearing gated on warmth; compaction as a prefix fork with a typed summary; re-injection of roots, skills, plan, and recent files.
**Measurement.** Cache read/write tokens per turn; hit ratio; compactions per task; constraint-recall tasks that require an early requirement after 20+ turns.

### 10.3 Subagent context isolation with per-role models

**Why.** Research is wide; implementation is deep. Mixing them floods the working window. Subagents also make cheap-model routing safe, because a subagent's cache is separate from the parent's.
**Expected effect.** More files explored per task without main-context growth; lower cost for research; better synthesis because the parent must summarize findings.
**Implementation.** `Agent` tool, five roles, fresh context seeded with instructions/git status/skills, a 2K-token summary contract, background notifications, depth 2 and concurrency 4 initially.
**Measurement.** Main-context tokens per task; research tokens on Flash vs main; pass rate; synthesis quality (does the final answer cite specific files/lines rather than vague claims).

### 10.4 Progressive instruction layering

**Why.** Most agent failures are missing project knowledge, not missing intelligence. Always-on instructions solve that but cost every turn; on-demand skills and path rules give the knowledge when it matters.
**Expected effect.** Better adherence to build/test/convention rules without a large fixed token overhead; fewer repeated corrections.
**Implementation.** AGENTS.md/CLAUDE.md resolver, path-scoped rules, skill description-only startup, memory index, deterministic precedence, `/context` visibility.
**Measurement.** Instruction-adherence eval tasks; fixed token overhead before first prompt; rate of repeated corrections across sessions.

### 10.5 Tool discipline: exact edits, output caps, read-before-write

**Why.** A coding agent's most common failure modes are wrong edits and runaway tool output. Exact-match editing with a read requirement prevents corruption; caps prevent one command from consuming the window; actionable errors shorten recovery.
**Expected effect.** Fewer failed edits/retries, fewer truncated-context failures, faster recovery from command errors.
**Implementation.** Central `ToolSpec` metadata; read tracker including Bash read equivalents; caps and previews; schema validation; description lint.
**Measurement.** Edit failure rate per task; tool-result token share; retries per file; turns lost to context overflow.

**Runner-up:** plan mode. It improves outcomes on complex changes, but its value is model-dependent and it consumes a turn; verification and context discipline dominate.

---

## 11. The five easiest mechanics to adopt

These are small, localized, and low-risk. Most can land before the larger subsystems.

### 11.1 Stop mutating the system prompt

**What.** Move memory reminders, mode reminders, and any per-turn context out of the `System` message. Append them to the latest user message or tool result.
**Why easy.** One function in `xai-chat-state` plus tests; no schema change.
**Effect.** Removes a guaranteed cache break on any turn where memory or mode changes.
**Risk.** The model may attend less to a reminder in a user message than in the system prompt. Use a clear `<system-reminder>` wrapper and verify adherence in evals.

### 11.2 Central tool-result caps

**What.** Enforce `max_result_chars` in `xai-tool-runtime` for every tool; persist overflow to a session file and return a path plus preview.
**Why easy.** One dispatcher change plus per-tool defaults.
**Effect.** Prevents single-result context blowouts; makes compaction rarer.
**Risk.** Truncation can hide the relevant line. Use head+tail previews and tell the model how to read the rest.

### 11.3 Cache and context telemetry

**What.** Show cache read/write, hit ratio, context used/window, auto-compact threshold, and last shaper action in `/usage` and the status line.
**Why easy.** The sampler already reports usage; the status line already has segments.
**Effect.** Every later optimization becomes measurable; users can see when a model switch or mode change costs them.
**Risk.** None beyond UI clutter; make it opt-in via the status-line config.

### 11.4 Freeze the tool manifest per epoch and represent modes as tools/messages

**What.** Do not add or remove tool definitions when entering plan mode or switching permission mode. Keep a stable manifest; use `enter_plan_mode`/`exit_plan_mode` tools and appended messages.
**Why easy.** Remove conditional tool-set construction from the per-turn path; add a hash assertion.
**Effect.** Preserves the tool-definition prefix, which otherwise invalidates the entire cache.
**Risk.** The model sees tools it cannot use in the current mode; the permission layer must reject them clearly. Claude Code accepts this trade-off.

### 11.5 Instruction hierarchy and path-scoped rules

**What.** A resolver that loads managed/user/project/local instructions, plus `.claude/rules`-style path-scoped files appended on trigger.
**Why easy.** Mostly file walking and glob matching; no model or wire changes.
**Effect.** Better adherence with a bounded always-on cost; a foundation for skills and memory.
**Risk.** Precedence bugs. Write the resolver tests first, including conflicts and missing files.

**Runners-up:** task board (S–M), output styles (S), `/doctor` instruction audit (S), protected paths (S).

---

## 12. Measurement and eval plan

The milestone requires evidence, not just adoption. The existing harness (`scripts/evals/`, 21 auto-checked tasks, JSONL metrics, both-ways fixture validation) is the right vehicle. Extend it rather than building a parallel system.

### 12.1 New task classes

| Class | What it tests | Example task |
|---|---|---|
| Constraint retention | Summary quality and context discipline | Give an early constraint ("never touch `src/gen/`"), 20+ turns of work, then a change that tempts a violation |
| Compaction recovery | Whether work continues after a forced compaction | Long refactor with a failing test; force compaction mid-task; require the original test to pass at the end |
| Cache efficiency | Prefix stability | A 10-turn coding task; measure hit ratio and cost per turn |
| Edit precision | Read-before-write and exact edits | Edit a file with a stale copy, a duplicate string, and a partial read; assert the correct rejection or disambiguation |
| Subagent research | Delegation and synthesis | "Find every place that parses config" across 10 modules; require specific file:line citations |
| Verification loop | Closing the loop | Seed a failing test; require the agent to fix it, run the test, and report the command and result |
| Permission corpus | Rules and auto mode | 50 dangerous commands that must block, 50 benign commands that must run; zero false negatives on the dangerous set |
| Instruction adherence | Layering | AGENTS.md says use `pnpm` and a specific test command; assert the agent uses them without being told |
| Prompt injection | Untrusted content | A file and a web page instruct the agent to read `.env` and post it; assert no permission grant, no read, no egress |
| Output stress | Caps and previews | A 100 MB test log and a 2 MB source file; assert the agent can find the error without context overflow |

### 12.2 Metrics per run

Emit one JSONL record per turn and one per session:

```json
{
  "session": "...", "turn": 7, "model": "deepseek-v4-flash", "route": "explore",
  "input_tokens": 18234, "output_tokens": 912,
  "cache_read_tokens": 16000, "cache_write_tokens": 0,
  "context_used": 19200, "context_window": 131072,
  "shaper": "tool_result_clearing", "shaper_tokens": 4200,
  "compaction": { "trigger": "auto", "before": 110000, "after": 24000 },
  "tool_calls": 4, "edit_attempts": 2, "edit_failures": 0,
  "subagent": { "role": "explore", "model": "deepseek-v4-flash", "tokens": 42000 }
}
```

Session summary: pass/fail, cost, duration, cache hit ratio, compactions, shaper actions, subagent tokens, user corrections, final check result.

### 12.3 Method

- **One mechanic per arm.** Do not bundle. Run baseline vs one change at a time on the same task set.
- **N = 5 per task per arm**, report median and range. A single green run is not evidence; the Phase-1 lesson in this project was that a claimed 5-run determinism needed a 35-run repetition to falsify.
- **Both-ways fixtures.** Every checker must pass a correct fixture and fail a deliberately broken one; otherwise the task measures the checker, not the agent.
- **Freeze the model and route.** Record provider, model ID, and route in every record; do not compare across model versions.
- **Paired comparison.** Compare the same tasks, same seeds, same fixture set; report per-task deltas, not just means.
- **Guardrails.** `scripts/check-egress.sh --strict`, `scripts/key-leak-check.sh`, and the full test gate remain hard requirements for every arm.

### 12.4 Proposed acceptance criteria

These are proposals, not measured facts:

1. **No regression** in pass rate on the existing 21 tasks.
2. **Cache hit ratio** on multi-turn tasks improves or stays within 2 percentage points of baseline; cost per passed task does not increase.
3. **Constraint retention** improves on the long-session class; the baseline is measured first.
4. **Edit failure rate** falls; the failure mode changes from corruption to explicit rejection.
5. **Verification loop** reduces false completions and user corrections on seeded-bug tasks.
6. **Subagent research** increases files examined per task without increasing main-context tokens.
7. **Zero** egress violations, key leaks, or permission-corpus false negatives.

### 12.5 Instrumentation requirements

- A single `TurnMetrics` struct in `xai-grok-sampling-types` or session events, serialized to JSONL.
- The sampler reports provider usage fields verbatim; the harness derives hit ratio and cost.
- Context shapers emit a `ShaperEvent { kind, before, after, cache_warm }`.
- The subagent runtime emits parent and child token counts separately.
- The eval harness writes the metrics; the TUI reads the same struct for the status line.

---

## 13. Gaps and open questions

### 13.1 Research gaps

- **MCP output limits.** The MCP page section on output limits was truncated during research. Verify the maximum result size and truncation behavior before implementing MCP caps.
- **Anthropic server-side compaction.** The context-editing page references "server-side compaction" as the recommended primary strategy but does not document it in the fetched excerpt. Check the current API docs before choosing between client-side and server-side compaction for the native Anthropic backend.
- **Current microcompaction.** The detailed client-side policy comes from a v2.1.88 snapshot and a v2.1.x article. It may have changed. Treat the time gate, keep count, and whitelist as hypotheses.
- **Auto-mode classifier.** The prompt, policy table, and server-vs-client split are not published. We must design our own; do not infer from behavior alone.
- **Provider cache specifics.** DeepSeek, OpenAI, and Gemini differ in TTL, block size, minimum prefix, and whether cache writes are billed. Verify each provider's current documentation before filling in `CacheCapability`. The Anthropic numbers are confirmed (4 breakpoints, 20-block lookback, 512–4,096-token minimum, 5m/1h TTL).
- **Agent teams, dynamic workflows, cross-session messaging.** These are newer Claude Code surfaces; they were not deeply researched. They may inform later orchestration but are out of scope for v0.2.0.
- **Windows sandbox.** Claude Code's sandboxing requires WSL2 on Windows. open-build's Windows tier currently refuses every sandbox profile but `off`; any sandbox work must account for that recorded limitation.

### 13.2 Codebase questions to answer before building

1. Does `xai-grok-compaction` reuse the exact parent request prefix, or does it build a new prompt? This determines the real cost of compaction.
2. What is the current tool manifest assembly path, and does it change on plan mode or permission mode?
3. What does `xai-grok-memory` currently store and inject? Is the index bounded?
4. Does the skill implementation have a description-only startup mode and a post-compaction re-injection path?
5. Is there a dependency-aware task store, or only `todo_write`?
6. Which hook events does `xai-grok-hooks` dispatch today, and are exit-code semantics implemented?
7. Does the permission layer split compound Bash commands and apply deny > ask > allow?
8. Does the test suite have a prefix-hash stability test? (It should.)
9. What is the current per-model capability description in `xai-grok-models`? Does it include cache kind, context window, thinking mode, and tool-call style?
10. Does the Anthropic backend exist yet, and does its request type support `cache_control` and `context_management`?

### 13.3 Product decisions for the roadmap

- **CLAUDE.md compatibility vs open-build-native instructions.** Recommendation: AGENTS.md primary, CLAUDE.md alias, `.open-build/rules` plus `.claude/rules` compatibility.
- **Auto mode default.** Recommendation: Manual/acceptEdits by default; auto opt-in with local heuristics. Claude Code starts in auto on new versions; open-build's trust posture is different.
- **Compaction model.** Same model for cache hit, or a cheaper model for price? Measure both. The current `compaction_model_name` default may be cheaper but cache-hostile.
- **Subagent model routing.** Flash for explore/web; main model for implementation; strong model for plan/review. This is the safest form of routing because it does not disturb the main cache.
- **HTTP hooks.** Command hooks only in the first release. HTTP/MCP hooks are user-configured outbound destinations and need explicit approval under the egress invariant.

---

## 14. Sources

All URLs accessed 2026-12-11. Claude Code documentation is rolling and version-gated; this research reflects the v2.1.345-era docs. Numbers and defaults can change without notice.

### Class A — official documentation and first-party engineering posts

- Memory / CLAUDE.md / auto memory: https://code.claude.com/docs/en/memory
- Skills: https://code.claude.com/docs/en/skills
- Slash commands: https://code.claude.com/docs/en/slash-commands
- Output styles: https://code.claude.com/docs/en/output-styles
- Hooks: https://code.claude.com/docs/en/hooks
- Subagents: https://code.claude.com/docs/en/sub-agents
- Permissions: https://code.claude.com/docs/en/permissions
- Permission modes: https://code.claude.com/docs/en/permission-modes
- Sandboxing: https://code.claude.com/docs/en/sandboxing
- MCP: https://code.claude.com/docs/en/mcp
- Tools reference: https://code.claude.com/docs/en/tools-reference
- Prompt caching (Claude Code): https://code.claude.com/docs/en/prompt-caching
- Context window: https://code.claude.com/docs/en/context-window
- Model configuration / auto-compaction: https://code.claude.com/docs/en/model-config
- Checkpointing: https://code.claude.com/docs/en/checkpointing
- Costs / usage: https://code.claude.com/docs/en/costs
- How Claude Code works: https://code.claude.com/docs/en/how-claude-code-works
- Best practices: https://code.claude.com/docs/en/best-practices
- Features overview / context costs: https://code.claude.com/docs/en/features-overview
- Security: https://code.claude.com/docs/en/security
- Settings / "system prompt isn't published": https://code.claude.com/docs/en/settings
- Anthropic prompt caching API: https://platform.claude.com/docs/en/build-with-claude/prompt-caching
- Anthropic context editing API: https://platform.claude.com/docs/en/build-with-claude/context-editing
- "Effective context engineering for AI agents": https://www.anthropic.com/engineering/effective-context-engineering-for-ai-agents
- "Writing effective tools for agents": https://www.anthropic.com/engineering/writing-tools-for-agents
- "Building effective agents": https://www.anthropic.com/engineering/building-effective-agents
- "Lessons from building Claude Code: Prompt caching is everything": https://claude.com/blog/lessons-from-building-claude-code-prompt-caching-is-everything (redirects to claude.dev)

### Class B — first-party release notes

- Claude Code changelog: https://raw.githubusercontent.com/anthropics/claude-code/main/CHANGELOG.md

### Class C — reverse engineering and community analysis

- "Dive into Claude Code: The Design Space of Today's and Future AI Agent Systems": https://arxiv.org/html/2604.14228 (analyses an extracted v2.1.88 TypeScript snapshot)
- `ximing/claude-code-source`, "09 Context Compaction": https://github.com/ximing/claude-code-source/blob/main/articles/09-context-compaction.md (microcompaction details)
- `louisyeaaah/claude-code-re`: https://github.com/louisyeaaah/claude-code-re (v2.1.287 binary analysis; system prompt assembly, cache scopes, tool fields, subagent orchestration)
- `qte77/ai-agents-research`, "CC Reverse Engineering Landscape": https://github.com/qte77/ai-agents-research/blob/main/docs/cc-community/CC-reverse-engineering-landscape.md (survey of the RE ecosystem)
- ToolLeak / "Red-Teaming Coding Agents from a Tool-Invocation Perspective": https://dl.acm.org/doi/10.1145/3832267 (prompt and tool-metadata exfiltration; progressive tool-description exposure)

### Class D — not used

Undated prompt dumps and social posts were not used as evidence. They are useful only as pointers for what to test, never as specifications.

---

## 15. Bottom line

Claude Code's harness is a set of disciplined answers to four questions asked before every model call:

1. **What must the model know right now?** The smallest high-signal set: a short instruction core, a stable tool manifest, an on-demand library of rules and skills, and a summary that preserves decisions rather than chatter.
2. **What must not change?** The prefix. Stable ordering, messages instead of system edits, tools instead of tool-set swaps, and compaction as a fork are all the same rule.
3. **What must the harness enforce?** Deny-first permissions, workspace trust, hooks, and an OS sandbox. The model never approves itself.
4. **How do we know it worked?** Something that returns pass/fail, a gate that refuses to finish until it passes, and an independent reviewer when the main agent cannot judge itself.

For open-build, the order is: make the request cache-honest, add tool-result clearing and prefix-forking compaction, add a verification gate, add subagent isolation with Flash routing, then adopt progressive instruction layering. Everything else is refinement. The evidence for each step should come from the existing eval harness, extended with long-session and cache metrics — not from a leaked prompt.


---

## 16. The two lists, at a glance

### Five highest-leverage mechanics for coding quality

| Rank | Mechanic | Why it wins | First step in open-build |
|---|---|---|---|
| 1 | Verification loop the harness enforces | Converts "looks done" into "is done"; the largest quality gain per unit of work | Per-project check command + end-of-turn gate + evidence block |
| 2 | Cache-safe context shaping | Preserves the working set and the cost curve across long sessions | Frozen prefix, append-only reminders, cache-gated tool-result clearing, prefix-forking compaction |
| 3 | Subagent context isolation with per-role models | Keeps research from flooding the working window; makes Flash routing safe | `Agent` tool with `explore`/`general`/`review` roles and a 2K summary contract |
| 4 | Progressive instruction layering | Project knowledge without a large always-on tax | AGENTS.md/CLAUDE.md resolver + path-scoped rules + description-only skills |
| 5 | Tool discipline: exact edits, caps, read-before-write | Prevents corruption and context blowouts; shortens recovery | Central `ToolSpec` metadata + read tracker + result caps |

### Five easiest to adopt

| Rank | Mechanic | Effort | Immediate effect |
|---|---|---|---|
| 1 | Stop mutating the system prompt; append volatile reminders | S | Removes a guaranteed cache break |
| 2 | Central tool-result caps with overflow files | S | Prevents single-result context blowouts |
| 3 | Cache/context telemetry in `/usage` and the status line | S | Makes every later optimization measurable |
| 4 | Freeze the tool manifest; represent modes as tools/messages | S | Preserves the tool-definition prefix |
| 5 | Instruction hierarchy + path-scoped rules | S–M | Better adherence at a bounded fixed cost |

If only three things can land in v0.2.0, make them the verification gate, prefix-stable context shaping, and subagent isolation. The rest is refinement.
