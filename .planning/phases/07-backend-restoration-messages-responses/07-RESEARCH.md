# Phase 7: Backend Restoration (Messages + Responses) - Research

**Researched:** 2026-12-11
**Domain:** Rust model-adapter restoration: Anthropic Messages and OpenAI Responses wire protocols behind the `ApiBackend` seam in `xai-grok-sampling-types` / `xai-grok-sampler`
**Confidence:** HIGH for the repository restore surface (git objects and current source read directly); MEDIUM for live provider wire details (official docs fetched 2026-12-11); MEDIUM for the proposed adaptations (decisions the planner must lock)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

None. `07-CONTEXT.md` records no locked implementation choices; all implementation choices are Claude's discretion for this pure-infrastructure phase.

Project-level decisions that constrain this phase (from `.planning/STATE.md` "Accumulated Context"):

- "Restored backends come from `1eeb322d^` as-is; reasoning is neutralized in Phase 10, not during restoration."
- "Build order: restore backends → rename → registry + binding → neutral model layer → routing → super-harness → harness quality → gates."
- "No new outbound destination: `check-egress.sh --strict` and `key-leak-check.sh` stay green."

### Claude's Discretion

Copy verbatim from `07-CONTEXT.md`:

> All implementation choices are at Claude's discretion — pure infrastructure phase. Use the ROADMAP phase goal and success criteria, `.planning/research/SUMMARY.md` (Phase 7 section), and codebase conventions to guide decisions.

### Deferred Ideas (OUT OF SCOPE)

Copy verbatim from `07-CONTEXT.md`:

> None — restoration stays within the phase boundary.
</user_constraints>

## Project Constraints (from AGENTS.md)

Actionable directives from the repository's `AGENTS.md` §8 and the team rules; the planner must verify compliance.

- **Toolchain:** Rust 1.94.0 is pinned in `rust-toolchain.toml` — do not bump. Keep `cargo fmt --all --check` clean; clippy must have 0 errors (the tree carries 16 pre-existing warnings).
- **Clippy bans:** use `dunce::canonicalize`, build HTTP clients through `xai_grok_extra_ca`, enroll child processes via `xai_tty_utils::ProcessScope`, resolve home directories via `xai-dirs`. Production crates may opt into `#![deny(clippy::indexing_slicing)]` (both sampler crates do); tests may index/slice freely.
- **Egress invariants (D6/D10/D13):** the only outbound destinations are the configured model provider and user-configured MCP servers; API keys never reach logs, saved sessions, panic text, or commits. `scripts/check-egress.sh --strict` must stay exit 0 and `scripts/key-leak-check.sh` green. A new outbound destination is a stop-and-ask.
- **Branding (D1/D2):** user-visible strings resolve through `xai-grok-brand` constants; internal `xai-grok-*` names stay. After touching CLI help, version, or user-facing output, run the `branding_surface` test. Env vars use `DEEPSEEK_BUILD_*` / `DEEPSEEK_API_KEY`.
- **Config reference:** `crates/codegen/xai-grok-pager/docs/user-guide/26-config-reference.md` is hand-edited; when a key is added/removed from the live registries, update that page. `config_docs` tests (`--features config-docs`) check sync.
- **Prompt templates:** XOR-obfuscated; after editing any template run `python3 scripts/encrypt_templates.py` and keep `test_encrypted_templates_not_stale` green. (Phase 7 does not touch templates.)
- **Disk/build:** `.cargo/config.toml` sets `[build] incremental = false`; do not raise debug settings without a disk plan. Use one shared `CARGO_TARGET_DIR`; run `scripts/disk-guard.sh` before workspace builds and stop if it fails (<60 GB free). On constrained machines build with one job. `scripts/test-gate.sh` itself has a 150 GB floor.
- **Team build lock:** wrap every heavy build/test run in `flock -w 900 /tmp/team-build.lock <cmd>`; a lock timeout is reported as NOT RUN, never retried in a loop.
- **Git discipline:** one working tree, no parallel implementers/worktrees; no commit until the reviewer returns PASS or PASS_WITH_NOTES; commit only named files; never force push or run destructive git.
- **Verification honesty:** a check is "passing" only if run in this task and the result was seen; a check that could not run is NOT RUN with the reason.
- **Test gate:** `scripts/test-gate.expected` is a generated artifact; refresh only on a fully green run with `--refresh-expected`, never hand-edit.

## Summary

Phase 7 is a code-archaeology restoration, not a new client. Commit `1eeb322d` deleted eight complete files and roughly 2,000 lines of `client.rs`, 150 lines of `stream_classify.rs`, and 300 lines of `session_compact.rs`. The parent commit `1eeb322d^` contains a working, tested implementation of all three backends. The current tree is unusually close to that parent: `ConversationRequest`, `ConversationItem`, `ConversationResponse`, `TokenUsage`, `SamplingEvent`, `events.rs`, `doom_loop_recovery`, and the pinned `async-openai 0.33.1` fork all match the parent's shapes. The restore is therefore mostly `git show 1eeb322d^:<path>` plus a small, well-defined adaptation set: the three-variant `ApiBackend`, the two request wrappers, the `anthropic-version` header, tolerant SSE decoding, an extended `StopReason`, and the per-backend stop/tool-call precedence the new requirements impose.

The main risks are not in restoring the happy path. They are (a) the pinned `async-openai` fork has no unknown-event or unknown-output-item catch-all, so the restored strict decoder must be replaced with an envelope-first tolerant decoder; (b) the old implementation's stop-precedence rules are the opposite of the new requirement in two places (Responses `ToolCalls` masks `Length`, and Messages `ToolCalls` masks `Refusal`); (c) several shell-side dispatch leftovers were neutralized to `false`/`ChatCompletions` and must be restored; and (d) side calls need one explicit per-backend arm in `session_compact.rs` while every other side call already funnels through `conversation_collect`, which will dispatch correctly once the sampler dispatch is restored.

**Primary recommendation:** Restore in four waves: (1) sampling-types foundation (wire types, converters, `ApiBackend`, extended `StopReason`), (2) sampler client/stream/dispatch restoration, (3) tolerant decoding, stop precedence, tool identity, and the raw-SSE/request-byte conformance suites, (4) shell side-call dispatch and session-level proof on Messages and Responses. Do not neutralize reasoning in this phase (STATE.md: reasoning is Phase 10). Do not add dependencies.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| BACKEND-01 | Three-variant `ApiBackend` with serde `chat_completions`/`responses`/`messages` and restored per-variant behavior (`supports_native_schema`, `forwards_prompt_cache_key`, `default_max_request_bytes` 50 MiB/50 MiB/30 MB). | The exact deleted enum and method bodies are in `1eeb322d^:crates/codegen/xai-grok-sampling-types/src/types.rs:1144-1181`; the current single-variant file is `types.rs:1142-1182`. The config parser already accepts any enum value once variants return. |
| BACKEND-02 | Messages backend: `{base}/messages`, `x-api-key`, configurable required `anthropic-version`, validated `max_tokens` (`budget_tokens < max_tokens`), top-level `system`, `tool_use`/`tool_result`, streaming `thinking`/`signature_delta`, usage = input + cache read + cache creation. | Full wire module `1eeb322d^:.../src/messages.rs` (523 lines); converter `.../conversation/messages.rs` (398); client paths `client.rs:1621-1960`; stream `stream/messages.rs` (619). Official docs confirm the shape (see Sources). |
| BACKEND-03 | Responses backend: `/responses`, `store:false`, input item array, flat function tools, `instructions`, `reasoning.effort`, `call_id` pairing, usage from `response.completed`, `incomplete_details`/`failed`, `patch_reasoning_text_types` retained. | Converter `1eeb322d^:.../conversation/responses.rs` (361); client `client.rs:1231-1620`; stream `stream/responses.rs` (1670). Old client already sets `store:false` and `include: reasoning.encrypted_content`. The one missing piece is `instructions` (old converter used system input messages). |
| BACKEND-04 | Tolerant SSE decoding: envelope first; unknown non-terminal events skipped; unknown output items retained as raw JSON; terminal parse cannot discard streamed content; no `[DONE]` assumption outside Chat. | Pinned fork `ResponseStreamEvent` has no catch-all (`stream.rs:5-8`); `Response.output: Vec<OutputItem>` (`response.rs:2413-2484`) fails on an unknown item; `OutputItem` is a closed tagged enum (`response.rs:2629`). Old strict decoder at `client.rs:93-122`. |
| BACKEND-05 | Extended `StopReason` (Stop, Length, ToolCalls, ContentFilter, StopSequence, Pause, Refusal, ContextWindowExceeded, Incomplete, ProviderUnavailable, Interrupted, ProtocolError), raw provider reason retained, truncation/filter/incomplete beats tool intent, incomplete tool call never executed. | Current enum is four variants (`conversation.rs:742-757`); old Messages stream has the Length-wins rule (`stream/messages.rs:500-540`); old Responses stream has the opposite ToolCalls-wins rule (`stream/responses.rs:690-730`), which must change. `ConversationResponse.raw_stop_reason` already exists (`conversation.rs:834-868`). Shell stop checks at `turn.rs:3382-3390`, `3449-3476`, `3617-3625`, `request_task.rs:655-660`. |
| BACKEND-06 | Per-backend raw-SSE and request-byte conformance: create, stream, parallel tool calls, thinking, usage, 429/5xx, 3+ turn tool loop; path/auth/required fields/system placement/tool schema assertions; byte-boundary split property. | Existing harness: `wiremock 0.6.5` in `xai-grok-sampler/Cargo.toml:40`; `tests/chat_completions_wire.rs:32-106`; `tests/test_actor.rs` axum mock; `xai-grok-test-support` mock server serves all three endpoints with default echo and scripted SSE (`inference_route.rs:221-233`). |
| BACKEND-07 | Compaction, title, recap, turn-summary, and prompt-suggestion side calls dispatch per backend and complete a session on a non-Chat model. | All but compaction go through `SamplingClient::conversation_collect` (e.g. `title_refresh.rs:147`, `turn_summary.rs:124`, `recap.rs:168/374`, `recap.rs:834`); compaction has explicit per-backend arms in the old `session_compact.rs` (`1eeb322d^:...:470-780`). Shell mock models support `apiBackend` (`MockModelEntry::with_api_backend`, `mock_server.rs:84-87`). |
| REASON-06 | One tool-call accumulator per backend keyed by Chat `index`, Messages block `index`, Responses `item_id` (`output_index` ordering only); done/stop authoritative; N started calls require N validated results with parseable JSON, else the turn fails. | Chat accumulator exists (`stream/chat_completions.rs:92-95,209-265`); Messages accumulator exists but must validate args at block stop (`stream/messages.rs:38-58,300-340,430-450`); Responses old code keys deltas by `output_index` (`stream/responses.rs:251-255,396-428`) and must switch to `item_id`. Test generators for parallel calls already exist (`tool_call_turn.rs:371-560`). |
</phase_requirements>

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Backend selection (`api_backend`) | Configuration (`xai-grok-shell` model/provider merge) | Neutral IR (`ApiBackend` in `xai-grok-sampling-types`) | The registry resolves the backend as data; the sampler consumes it. No provider-name checks in chat state. |
| Messages/Responses request serialization | Backend adapter (`xai-grok-sampling-types::conversation::{messages,responses}`) | — | Converters are the only place wire types meet the neutral IR. |
| HTTP transport, auth header, version header, retries | Transport/client (`xai-grok-sampler::client`, `shared_http`) | — | `SamplingClient` is the single credential/header choke point; `anthropic-version` and default auth belong here. |
| SSE framing and event decoding | Backend adapter (`xai-grok-sampler::client` decode path / `stream`) | — | The pinned async-openai enum is strict; the tolerant decoder must live beside the client. |
| Tool-call accumulation and identity | Backend adapter (`stream/{messages,responses}.rs`) | — | Identity differs per protocol; one accumulator per backend. |
| Stop-reason normalization | Backend adapter -> neutral IR (`StopReason`, `ConversationResponse.raw_stop_reason`) | Session runtime (`turn.rs`) | The adapter maps protocol values; the session decides salvage/refusal/end-turn. |
| Side-call dispatch (compaction/title/recap/summary/suggestion) | Session runtime (`xai-grok-shell`) delegating to `SamplingClient` | Backend adapter | `conversation_collect` dispatches on `ApiBackend`; compaction still builds a per-backend request. |
| Unknown output item retention | Neutral IR (`ConversationItem`) | Responses converter | Raw bytes must survive persistence and be replayed only on the producing backend. |
| Wire conformance tests | Test tier (`xai-grok-sampler/tests`, `xai-grok-test-support`) | — | Raw provider bytes and request-byte assertions, not typed round-trips. |

## Standard Stack

### Core

| Library / Module | Version | Purpose | Why Standard |
|------------------|---------|---------|--------------|
| Restored `xai-grok-sampling-types/src/messages.rs` | n/a (in-tree) | Anthropic Messages wire types, request/response/SSE, thinking, cache control | The deleted implementation is complete and compiled against today's pins; no Rust Anthropic SDK is stable or needed. |
| Restored `conversation/{messages,responses}.rs` | n/a (in-tree) | Neutral IR <-> wire converters | Proven layout; keeps wire types out of `xai-chat-state`. |
| Restored `xai-grok-sampler/src/stream/{messages,responses}.rs` | n/a (in-tree) | L2 SSE transforms | Already implements block accumulators, signatures, usage, doom-loop capture. |
| `reqwest` | 0.12.24 `[VERIFIED: Cargo.lock]` | HTTPS + streaming | Existing transport with `xai_grok_extra_ca` policy; do not add a second stack. |
| `eventsource-stream` | 0.2.3 `[VERIFIED: Cargo.lock]` | SSE framing | Existing and proven; BOM workaround already present (`client.rs:1105-1112` in the current tree). |
| `async-openai` patched fork | 0.33.1 @ `95b52eb` `[VERIFIED: Cargo.lock]` | Responses wire types only (as `rs`) | The restored code targets exactly this fork; upgrading is a separate breaking change. |
| `serde` / `serde_json` | 1 / 1 (workspace) | Wire types, ordering | `preserve_order` matters for prefix-cache stability. |
| `wiremock` | 0.6.5 `[VERIFIED: Cargo.lock]` | Per-backend wire tests | Established mock server; request recording and header matchers. |
| `axum` | 0.8.6 `[VERIFIED: Cargo.lock]` | Stateful multi-turn streaming mocks | Existing `test_actor.rs` harness. |
| `xai-grok-test-support` | workspace | SSE generators and mock inference server for all three endpoints | `messages_api_events`, `responses_api_events`, tool-call SSE, `MockInferenceServer`. |

### Supporting

| Library / Module | Version | Purpose | When to Use |
|------------------|---------|---------|-------------|
| `base64` | workspace `[VERIFIED: xai-grok-sampler/Cargo.toml:19]` | Decode the thinking-signature header for narration classification | Only in `stream/messages.rs` `signature_marks_narration`. |
| `indexmap` | 2 | Header/query ordering | Existing `SamplerConfig`. |
| `url` | 2.5.8 (transitive) | URL parsing if host policy is touched | Phase 7 does not add binding; Phase 9 owns it. |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Restored in-tree Anthropic wire module | An Anthropic SDK crate | No stable official Rust SDK; community clients bring their own HTTP/retry/auth and egress assumptions. Reject. |
| Pinned `async-openai` 0.33.1 fork | Upstream 0.43.0 | Major type-surface change; `ReasoningTextContent`/event enums move; would turn a restore into a migration. Keep 0.33.1 this milestone. |
| Envelope-first decoder in the sampler | A generic SSE parser rewrite | The existing `eventsource-stream` framing is correct; only the typed event decode needs tolerance. |
| New `ConversationItem` opaque variant | Skipping unknown output items | Requirement BACKEND-04 says "retained as raw JSON for replay"; skipping loses stateless continuity. |

**Installation:** none. No new workspace dependency is required; all pins are already in `Cargo.lock`.

## Package Legitimacy Audit

This phase installs **no new packages**. It restores in-tree modules and uses existing locked dependencies. The seam check for the relevant locked crates returned `OK`:

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| `reqwest` | crates.io | since 2016 | ~24.8M/wk | github.com/seanmonstar/reqwest | OK | Existing pin, unchanged |
| `eventsource-stream` | crates.io | since 2020 | ~1.57M/wk | github.com/jpopesculian/eventsource-stream | OK | Existing pin, unchanged |
| `wiremock` | crates.io | since 2020 | ~3.4M/wk | github.com/LukeMathWalker/wiremock-rs | OK | Existing dev-dep, unchanged |
| `async-openai` | crates.io + git fork | since 2022 | ~326K/wk | github.com/64bit/async-openai; fork `our-forks/async-openai@95b52eb` | OK | Existing patched pin, unchanged |

**Packages removed due to SLOP verdict:** none.
**Packages flagged suspicious:** none.

## Architecture Patterns

### System Architecture Diagram

```text
Session / side calls (shell)
  ConversationRequest (neutral IR: items, tools, tool_choice, model, max_output_tokens,
                        reasoning_effort, prompt_cache_key, length_policy)
        |
        v
SamplingClient::conversation_stream*  (dispatches on ApiBackend)
        |
        +--> ChatCompletions: conversation/chat_completions -> /chat/completions
        |        raw SSE: data: chunks + [DONE] -> stream_chat_completions
        |
        +--> Messages: conversation/messages (system top-level, tool_use/tool_result)
        |        -> POST {base}/messages (x-api-key, anthropic-version, max_tokens)
        |        raw named SSE -> tolerant event decode -> stream_messages
        |
        +--> Responses: conversation/responses (input items, flat tools, instructions)
        |        -> POST {base}/responses (Bearer, store:false, include encrypted reasoning)
        |        raw typed SSE -> tolerant event decode -> stream_responses
        |
        v
SamplingEvent stream (ChannelToken, ToolCallDelta, Completed/Failed)
        |
        v
Actor drive_l2 / collect_response
        |
        v
ConversationResponse { items, stop_reason, usage, raw_stop_reason, stop_message, ... }
        |
        v
Session turn loop (tool execution, salvage/refusal, compaction, persistence)
```

### Recommended Project Structure (restored files)

```text
crates/codegen/xai-grok-sampling-types/src/
├── messages.rs                      # RESTORED Anthropic wire types
├── types.rs                         # ApiBackend variants + request wrappers
└── conversation/
    ├── messages.rs                  # RESTORED ConversationRequest -> MessagesRequest
    ├── responses.rs                 # RESTORED ConversationRequest -> rs::CreateResponse
    ├── messages_tests.rs            # RESTORED
    ├── responses_tests.rs           # RESTORED
    └── test_support.rs              # RESTORED helpers for both suites

crates/codegen/xai-grok-sampler/src/
├── client.rs                        # restored backend methods, header/version defaults,
│                                    # envelope-first decoder, dispatch
├── stream/
│   ├── messages.rs                  # RESTORED; block-index accumulator, signatures
│   ├── messages_tests.rs            # RESTORED
│   ├── responses.rs                 # RESTORED; item_id accumulator, tolerant terminal
│   └── decode.rs                    # NEW (recommended): pure per-event decoders + fixtures
├── stream_classify.rs               # restored message/responses classifiers
└── actor/request_task.rs            # restored match arms

crates/codegen/xai-grok-shell/src/session/
├── helpers/session_compact.rs       # restored Messages/Responses compaction arms
├── acp_session_impl/side_call.rs    # restored Messages reasoning-strip rule
├── compaction.rs                    # restored Messages strip flags
└── acp_session_impl/sampler_turn.rs # restored mcp_file_forms_hidden Messages rule
```

### Pattern 1: Restore as-is, then adapt at exactly five seams

**What:** Use `git show 1eeb322d^:<path>` for the eight deleted files; then adapt only:
1. `ApiBackend` variants/wrappers in `types.rs` (missing at HEAD).
2. `StopReason` extension and precedence (requirement change).
3. Tolerant decoders (requirement change; pinned crate limitation).
4. `anthropic-version` and default Messages auth scheme (missing in old code/tree).
5. Shell-side neutralized flags and compaction arms.

**When to use:** Every restored file. Do not rewrite the SSE state machines.

**Why:** The old code matches the current tree's neutral IR, events, doom-loop capture, and pinned crate. `diff` of `ConversationRequest`, `ConversationResponse`, `TokenUsage`, `events.rs`, and `conversation.rs` top-level items against the parent shows no semantic drift apart from the two wrapper structs.

### Restore Inventory and Post-Deletion Drift

**Deleted files (restore from `1eeb322d^`):**

| Path | Lines | Provides |
|---|---:|---|
| `crates/codegen/xai-grok-sampling-types/src/messages.rs` | 523 | Anthropic wire types: `MessagesRequest`, `OutputConfig`, `ContentBlock` (text/image/tool_use/tool_result/thinking/redacted_thinking), `ToolParam`, `ToolChoiceParam` (Auto/Any/Tool — add None), `ThinkingConfig` (Enabled{ budget_tokens }/Adaptive{ display }/Disabled), `MessagesResponse`, `StopReason` with `Unknown(String)` catch-all, `MessagesUsage`, `MessageStreamEvent`, `MessageDeltaBody`/`StopDetails`/`MessageDeltaUsage`, `StreamDelta`, `StreamError`. `[VERIFIED: 1eeb322d^:.../messages.rs:10-350]` |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` | 398 | `build_messages_request` (system blocks, cache breakpoints, tool/result pairing, sanitized tool ids, images, thinking replay from `ReasoningItem.encrypted_content`), `From<MessagesResponse> for ConversationItem`. `[VERIFIED: 1eeb322d^:.../conversation/messages.rs:75-398]` |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` | 361 | `response_to_conversation_items` (order-preserving, reasoning siblings, backend tool calls), `From<&ConversationRequest> for rs::CreateResponse` (flat function tools, input items, `prompt_cache_key`), `patch_reasoning_text_types`, `build_responses_input`, `extra_tool_entries`. `[VERIFIED: 1eeb322d^:.../conversation/responses.rs:5-361]` |
| `crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs` | 419 | Converter tests: wire shape, cache breakpoint placement (3), thinking display, tool-result images, legacy reasoning upgrade. `[VERIFIED: 1eeb322d^:.../conversation/messages_tests.rs:1-419]` |
| `crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs` | 1651 | Converter tests: request shape, flat tools, hosted-tool collision, reasoning encrypted content, call_id pairing, prefix stability, ordering, `patch_reasoning_text_types`. `[VERIFIED: 1eeb322d^:.../conversation/responses_tests.rs:1-1651]` |
| `crates/codegen/xai-grok-sampler/src/stream/messages.rs` | 619 | Messages L2 transform: block accumulators, text/tool/thinking assembly, `signature_delta` replace-then-append, narration classification, cumulative `message_delta` usage, stop mapping, idle timeout. `[VERIFIED: 1eeb322d^:.../stream/messages.rs:38-619]` |
| `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` | 948 | 25 tests: empty stream, text, thinking blocks, narration, signatures, tool use, refusal, pause/unknown, max_tokens, context window, error events, idle timeout, usage invariants. `[VERIFIED: 1eeb322d^:.../stream/messages_tests.rs:151-935]` |
| `crates/codegen/xai-grok-sampler/src/stream/responses.rs` | 1670 | Responses L2 transform: text/reasoning/tool assembly, doom-loop capture/recovery hooks, backend tool lifecycle, terminal completed/incomplete/failed, usage, raw stop reasons. 25 inline tests. `[VERIFIED: 1eeb322d^:.../stream/responses.rs:192-1670]` |

**Modified files with deleted sections (restore by extracting the inverse diff, not by reverting the whole commit):**

| Path | Deleted | Provides |
|---|---:|---|
| `crates/codegen/xai-grok-sampler/src/client.rs` | 1,986 | Strict `deserialize_response_event`/`apply_terminal_event_overrides`; `splice_extra_tool_entries`/`append_response_includes`; `apply_response_defaults` (store false, encrypted-reasoning include, reasoning summary); `apply_message_defaults`; `create_response`/`create_response_stream(_inner)`; `create_message`/`create_message_stream(_inner)`; `conversation_stream_responses`/`conversation_responses`/`conversation_stream_messages`/`conversation_messages`; backend collect dispatch; `ANTHROPIC_DEFAULT_MAX_TOKENS`. `[VERIFIED: 1eeb322d^:.../client.rs:93-274,1231-1275,1621-2185]` |
| `crates/codegen/xai-grok-sampler/src/stream_classify.rs` | 151 | `responses_event_class`, `message_event_class`, content/error/end classifiers. `[VERIFIED: 1eeb322d^:.../stream_classify.rs:33-192]` |
| `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` | 62 | `Responses`/`Messages` attempt arms (doom-loop capture, `stream_responses_tracked`, `stream_messages`). `[VERIFIED: 1eeb322d^:.../actor/request_task.rs:534-575]` |
| `crates/codegen/xai-grok-sampler/src/attribution.rs` | 12 | `SamplingConsumer::{Responses,ResponsesStream,Messages,MessagesStream}`. `[VERIFIED: 1eeb322d^:.../attribution.rs:20-40]` |
| `crates/codegen/xai-grok-sampler/src/stream/mod.rs` | 7 | `pub mod messages; pub mod responses;` and re-exports. `[VERIFIED: 1eeb322d^:.../stream/mod.rs:1-12]` |
| `crates/codegen/xai-grok-sampler/src/lib.rs` | 4 | `stream_messages`/`stream_responses` re-exports. `[VERIFIED: 1eeb322d^:.../lib.rs:55-63]` |
| `crates/codegen/xai-grok-sampler/tests/test_actor.rs` | 456 | Messages refusal/empty-refusal/unparseable-event tests; Responses doom-loop signal tests; Responses invalid-image test. `[VERIFIED: 1eeb322d^:.../tests/test_actor.rs:534-1510]` |
| `crates/codegen/xai-grok-sampling-types/src/conversation.rs` | 333 | `mod messages; mod responses;` + re-exports; per-backend prompt-cache/json-schema tests; multi-`tco` reasoning round-trip; prefix-stability tests. `[VERIFIED: 1eeb322d^:.../conversation.rs:1-20,2261-2510]` |
| `crates/codegen/xai-grok-sampling-types/src/conversation/test_support.rs` | 118 | `count_cache_control`, `marker_on_last_block`, `agent_turn`, `agent_request`, `input_items_json`, `summarise_input`, `assert_prefix_stable`. `[VERIFIED: 1eeb322d^:.../conversation/test_support.rs:1-118]` |
| `crates/codegen/xai-grok-sampling-types/src/types.rs` | 151 | `ApiBackend::{Responses,Messages}` + methods; `CreateResponseWrapper`; `MessagesRequestWrapper`. `[VERIFIED: 1eeb322d^:.../types.rs:1144-1181,1287-1430]` |
| `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs` | 316 | Per-backend compaction arms (Chat/Responses/Messages). `[VERIFIED: 1eeb322d^:.../session_compact.rs:470-780]` |

**What changed since `1eeb322d^` that the restore must adapt to:**

- `ApiBackend` is a single-variant marker (`types.rs:1142-1182`); `CreateResponseWrapper`/`MessagesRequestWrapper` are gone, but `crates/codegen/xai-grok-shell/src/sampling/types.rs:1-5` still says they live in `xai-grok-sampling-types::types` and are re-exported by the wildcard. Restoring them makes that comment true again.
- `ClientDefaults` gained `model_routing` (`client.rs:257-270`); `SamplerConfig` gained `model_routing` (`config.rs:47-50`). Restored code must carry the field in literals.
- `restrict_deepseek_headers` (`client.rs:203-229`) was added after the parent; it only affects `api.deepseek.com` and does not touch third-party backends.
- `ThinkingConfig` (DeepSeek enabled/disabled, `types.rs:814-846`), `TokenUsage` cache fields (`conversation.rs:769-786`), `ReasoningEffort::to_messages_api`/`from_responses_api`/`to_responses_api`, and `ConversationResponse.{stop_message,message_id,raw_stop_reason,stop_sequence}` (`conversation.rs:834-868`) already exist in both parent and current tree. No adaptation needed; the old converters use them.
- `ConversationResponse` top-level fields are identical to the parent apart from comment branding; `events.rs` is byte-identical; `ConversationRequest` is identical. `[VERIFIED: diff of parent vs HEAD]`
- `chat_response_message_to_conversation_items` was added by the deletion-era reasoning capture (`conversation/chat_completions.rs:264-300`); keep it.
- Shell leftovers neutralized: `should_strip_side_call_reasoning` returns false (`side_call.rs:91-99`), `strips`/`summary_strips_reasoning` are false (`compaction.rs:255,954`), `mcp_file_forms_hidden` returns false (`sampler_turn.rs:446-450`). Restore the Messages checks.
- `response_include_extensions` now returns empty and `is_trusted_cli_chat_proxy_url` no longer exists (`agent/config.rs:4285-4291`; `xai-grok-shell-base/src/util/mod.rs:104-130` only has `is_trusted_xai_https_url`). Do not restore the xAI-only `no_inline_citations` include for third-party providers.
- `session_summary::direct_session_title_sampling_config` hardcodes `ApiBackend::ChatCompletions` (`session_summary.rs:74`); keep it (first-party direct route), do not restore the old xAI `Responses` value.
- `xai-grok-sampler/src/config.rs` has no `anthropic_version`/`store` field. Phase 7 can satisfy "configurable anthropic-version" through the documented `extra_headers` example (`11-custom-models.md:249`) and a compiled default; REG-01 in Phase 9 adds first-class provider fields.
- Config parser: `ModelProviderConfig` parses `api_backend: Option<ApiBackend>` (`model_providers.rs:16`); model overrides parse `auth_scheme: Option<AuthScheme>` (`config.rs:2946-2947`) and collapse it with `unwrap_or_default()` (`config.rs:3463`). Messages default auth must be resolved before that collapse (or at the collapse site).
- Prompt templates and `encrypt_templates.py` are untouched by this phase; no template edit is required.
- The pinned `async-openai` fork is unchanged (`Cargo.lock`: `0.33.1`, rev `95b52eb`), so the old Responses code compiles against the same type surface.


### Protocol Facts to Encode in Tests

**Anthropic Messages (as of the docs fetched 2026-12-11):**

| Item | Value | Source |
|---|---|---|
| Endpoint | `POST {base}/messages`; the provider `base_url` must include `/v1` because `EndpointTemplate::url_for_path` appends the path relative to the base. | `[CITED: platform.claude.com/docs/en/api/messages]`; `[VERIFIED: crates/codegen/xai-grok-sampler/src/client.rs:283-340]` |
| Required headers | `x-api-key: <key>`, `anthropic-version: <date>`, `content-type: application/json` | `[CITED: platform.claude.com/docs/en/api/messages]` |
| Version header | Required in this client. Docs examples use `2023-06-01`; current SDK releases move to `2026-10-21`. On `2026-10-21`, `temperature`, `top_p`, `top_k` are rejected on every model; `budget_tokens` is removed/rejected on 4.6+ models. | `[CITED: platform.claude.com/docs/en/api/messages]`; `[CITED: skill shared/api-version-migration.md]` |
| Auth scheme | `x-api-key` for API keys; `Authorization: Bearer` only for OAuth-style gateways. `AuthScheme::{Bearer,XApiKey}` already exists. | `[VERIFIED: crates/codegen/xai-grok-sampler/src/config.rs:19-25]` |
| `max_tokens` | Required number; must be > 0. | `[CITED: platform.claude.com/docs/en/api/messages]` |
| Thinking budget | `budget_tokens` is only for older models' `enabled` mode and must be less than `max_tokens`; current models use `{type:"adaptive"}` + `output_config.effort`. | `[CITED: skill shared/api-version-migration.md]`; `[VERIFIED: 1eeb322d^:.../messages.rs:182-196]` |
| System placement | Top-level `system`, string or array of `TextBlockParam`; never a message. | `[CITED: platform.claude.com/docs/en/api/messages]` |
| Tool blocks | `tool_use { type, id (^[a-zA-Z0-9_-]+$), name, input }`; `tool_result { type, tool_use_id, content, is_error? }` in the user message immediately following the assistant `tool_use` blocks, one per id. | `[CITED: platform.claude.com/docs/en/api/messages]` |
| Streaming events | Named events `message_start`, `content_block_start/delta/stop`, `message_delta` (one or more, cumulative usage), `message_stop`, `ping`, `error`; no `[DONE]`; `error` can arrive after HTTP 200. | `[CITED: platform.claude.com/docs/en/build-with-claude/streaming]` |
| Delta types | `text_delta`, `input_json_delta`, `thinking_delta`, `signature_delta` (sent just before `content_block_stop`). | `[CITED: platform.claude.com/docs/en/build-with-claude/streaming]` |
| Usage | `input_tokens` is the uncached portion; full prompt = `input_tokens + cache_read_input_tokens + cache_creation_input_tokens`; `output_tokens` cumulative on `message_delta`. | `[CITED: platform.claude.com/docs/en/build-with-claude/streaming]`; `[VERIFIED: 1eeb322d^:.../stream/messages.rs:520-545]` |
| Stop reasons | `end_turn`, `max_tokens`, `tool_use`, `stop_sequence`, `pause_turn`, `refusal` (+ `stop_details`), `model_context_window_exceeded`; unknown values must preserve the raw string. | `[CITED: platform.claude.com/docs/en/api/messages]`; `[VERIFIED: 1eeb322d^:.../messages.rs:220-252]` |

**OpenAI Responses (as of the docs fetched 2026-12-11):**

| Item | Value | Source |
|---|---|---|
| Endpoint | `POST {base}/responses`; the provider `base_url` must include `/v1`. | `[CITED: developers.openai.com/api/docs/guides/streaming-responses]`; `[VERIFIED: crates/codegen/xai-grok-sampler/src/client.rs:283-340]` |
| Auth | `Authorization: Bearer` by default; `AuthScheme::XApiKey` remains available for gateways. | `[VERIFIED: crates/codegen/xai-grok-sampler/src/config.rs:19-25]` |
| `store` | Defaults to true; set `store:false` for stateless/ZDR. Old client `apply_response_defaults` already sets `Some(false)` when unset. | `[CITED: developers.openai.com/api/docs/guides/conversation-state]`; `[VERIFIED: 1eeb322d^:.../client.rs:1248-1251]` |
| Continuity | Replay the complete prior `response.output` array in order, including reasoning items with `encrypted_content`; send `include: ["reasoning.encrypted_content"]`. | `[CITED: developers.openai.com/api/docs/guides/conversation-state]`; `[VERIFIED: 1eeb322d^:.../client.rs:1267-1271]` |
| `instructions` | Top-level request-scoped string. Old converter left it `None` and used system input messages; Phase 7 must populate it from the leading System run. | `[CITED: developers.openai.com/api/docs/guides/conversation-state]`; `[VERIFIED: 1eeb322d^:.../conversation/responses.rs:92-165]` |
| Function tools | Flat `{ type:"function", name, description, parameters, strict }`, not nested under `function`. Old converter emits `rs::Tool::Function`. | `[CITED: developers.openai.com/api/docs/guides/streaming-responses]`; `[VERIFIED: 1eeb322d^:.../conversation/responses.rs:312-340]` |
| Tool identity | `function_call` has both `id` (item) and `call_id` (call); results are `function_call_output` paired by `call_id`; `output_index` counts reasoning/message items and is ordering only. | `[CITED: developers.openai.com/api/docs/guides/conversation-state]`; `[VERIFIED: async-openai@95b52eb response.rs:1874-1888,217-230]` |
| Streaming | `response.created/in_progress/queued`, `output_item.added/done`, `content_part.added/done`, `output_text.delta/done`, `refusal.delta/done`, `function_call_arguments.delta/done`, reasoning summary/text events, `response.completed/incomplete/failed/error`; usage is on `response.completed`. | `[CITED: developers.openai.com/api/docs/guides/streaming-responses]`; `[VERIFIED: async-openai@95b52eb stream.rs:5-150]` |
| Incomplete | `response.status = incomplete` + `incomplete_details.reason` (`max_output_tokens`, `content_filter`, `max_messages`, `steered`; xAI extensions `max_prompt_tokens`, `max_time_limit` in the restored code). `response.failed` carries `response.error`. | `[CITED: developers.openai.com/api/docs/guides/streaming-responses]`; `[VERIFIED: 1eeb322d^:.../stream/responses.rs:655-700]` |
| Pinned-fork gaps | No unknown-variant catch-all; `OutputMessage` has no `phase`; `ResponseUsage` has no `cache_write_tokens`; `ReasoningTextContent` lacks `type:"reasoning_text"`; `OutputItem` knows `Compaction`, `ShellCall`, `ApplyPatchCall`, `McpCall`, etc. | `[VERIFIED: async-openai@95b52eb stream.rs:5-8; response.rs:1541-1615; shared/response_usage.rs:18-36]` |

### Side-call Dispatch Map

| Side call | Path | Backend dispatch today | Phase 7 action |
|---|---|---|---|
| Compaction | `session/helpers/session_compact.rs` | Builds `ChatCompletionRequest` directly and calls `chat_completion_stream` | Restore the `Responses` and `Messages` arms from `1eeb322d^`; the Messages arm sends `ConversationRequest` directly so thinking blocks replay. |
| Title refresh | `session/acp_session_impl/title_refresh.rs:147` | `setup.client.conversation_collect` | Automatic once sampler dispatch is restored; no direct change. |
| Recap | `session/acp_session_impl/recap.rs:168,374,834` | `conversation_collect` / `conversation_collect_with_idle_timeout` | Automatic; verify with a shell test. |
| Turn summary | `session/acp_session_impl/turn_summary.rs:124` | `conversation_collect` | Automatic; shell test must enable the `turn_summary` gate (harness defaults it off). |
| Prompt suggestion | `session/acp_session_impl/recap.rs:690-850` | `conversation_collect` | Automatic; enable `[ui].prompt_suggestions` for the test. |
| AI command suggestion | `session/acp_session_impl/recap.rs:640-688` | `conversation_collect_with_idle_timeout` | Automatic (not required by BACKEND-07, but affected). |
| Memory dream / laziness / goal / image describe | `session/acp_session_impl/{memory_dream,v2_memory_dream,laziness,goal}.rs`, `session/image_describe.rs` | `conversation_collect` | Automatic; not in BACKEND-07's five, but they inherit the dispatch. |
| Direct session-title route | `session/helpers/session_summary.rs:74` | Hardcoded `ApiBackend::ChatCompletions` | Keep. It is a first-party direct route, not a session provider; restoring the old xAI `Responses` value would be wrong. |

### Pattern 2: Envelope-first tolerant decode

**What:** Parse the SSE `data` JSON to `serde_json::Value` first; dispatch on the event `type` string. Known non-terminal events go through `serde_json::from_value::<rs::ResponseStreamEvent>` / `MessageStreamEvent`; on failure, log and skip. Terminal Responses events (`response.completed`, `response.incomplete`, `response.failed`) use a tolerant shadow of `Response` with `output: Vec<Value>` and usage, converting each known item and retaining unknown items raw. Messages terminal `message_delta` already has an `Unknown(String)` stop-reason catch-all.

**When to use:** Both new backends. Chat Completions keeps its strict path (`[DONE]`).

**Example sketch (Responses):**

```rust
// Source: requirement BACKEND-04 + pinned enum shape at
// async-openai@95b52eb src/types/responses/stream.rs:5-8
pub(crate) enum DecodedResponsesEvent {
    Event(rs::ResponseStreamEvent),
    UnknownOutputItem { item_id: Option<String>, output_index: Option<u32>, item: Value },
    Skip { event_type: String, why: &'static str },
}

pub(crate) fn decode_responses_event(data: &str) -> Result<DecodedResponsesEvent> {
    let value: Value = serde_json::from_str(data)?; // malformed JSON stays fatal
    let event_type = value.get("type").and_then(Value::as_str).unwrap_or_default();
    match event_type {
        "response.completed" | "response.incomplete" | "response.failed" => {
            // tolerant shadow parse; keep known items, retain unknown as raw JSON
            decode_terminal_responses_event(value)
        }
        _ => match serde_json::from_value::<rs::ResponseStreamEvent>(value) {
            Ok(event) => Ok(DecodedResponsesEvent::Event(event)),
            Err(_) => Ok(DecodedResponsesEvent::Skip { event_type: event_type.to_owned(), why: "unknown or unmodelled non-terminal event" }),
        },
    }
}
```

### Pattern 3: One accumulator per backend, done event authoritative

**What:**
- Chat: `tool_calls[index]` (existing).
- Messages: `BTreeMap<u32 /*content block index*/, BlockState>`; arguments from `input_json_delta`; finalize at `content_block_stop`; validate JSON there.
- Responses: map `item_id` -> accumulator; `output_index` only orders UI tool indices. `response.output_item.done` / `function_call_arguments.done` / terminal `response.completed.output` are authoritative.

**When to use:** Every backend transform and every parallel-call test.

### Anti-Patterns to Avoid

- **Reusing `stream/chat_completions.rs` for Messages/Responses.** Different event names, termination, usage placement, and error placement (A4).
- **Using Responses `output_index` as the tool identity.** It counts reasoning/message items; parallel calls collide (A2).
- **Masking a truncation/filter/incomplete stop with `ToolCalls`.** The new rule is the opposite of the old Responses behavior.
- **Sending `no_inline_citations` or `x_search` to a third-party OpenAI provider.** These are xAI extensions; `response_include_extensions` currently returns empty and `is_trusted_cli_chat_proxy_url` no longer exists — keep it empty.
- **Sending `temperature`/`top_p`/`top_k` with `anthropic-version: 2026-10-21`.** They are rejected on every model for that version.
- **Defaulting Messages `max_tokens` to 128,000.** Many models reject it.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Anthropic wire types | A new SDK or hand-rolled JSON | Restore `sampling-types/src/messages.rs` | Complete, tested, including signature/redacted-thinking/stop-reason catch-all. |
| Responses wire types | Hand-written `Response`/event structs | Pinned `async-openai` `rs` types + tolerant shadow only where strict parse fails | The fork is what the restored code targets. |
| SSE framing | A second parser | `eventsource-stream` + envelope-first event decode | Handles chunk splits, multi-line data, CRLF, BOM workaround already present. |
| Retry/backoff/idle timeout | Per-backend retry loops | Existing `retry.rs`, `StreamSpanTiming`, actor `drive_l2` | Single policy; `Serialization` is non-retryable, 429/5xx retry already modeled. |
| Tool argument validation | String heuristics | `serde_json::from_str::<serde::de::IgnoredAny>` + fail the turn | Matches `LengthPolicy::verdict` and provider 400 behavior. |
| Mock inference | New mock binaries | `wiremock`, axum, `xai-grok-test-support::{sse, tool_call_turn, MockInferenceServer}` | All three endpoints and parallel-call SSE already generated. |

**Key insight:** Every hard state machine in this phase already exists in git or in the pinned fork. Custom replacements would reintroduce exactly the A1-A6 bugs the research warns about.

## Runtime State Inventory

> Included because this phase restores code paths and adds serialized enum variants; the checklist proves there is no data migration.

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| Stored data | None. `ConversationItem`/`ConversationResponse` shapes are unchanged by the restore; new `StopReason` serde strings are additive and are not persisted in session files (only items are persisted). If an opaque `ConversationItem` variant is added, it is persisted inside `chat_history.jsonl`; old binaries would reject that tag, but the binary ships as one release. | None for the restore; note the opaque-item persistence choice. |
| Live service config | None. No external service config embeds a backend name. | None. |
| OS-registered state | None. | None — verified: no scheduler/service/registration code references `api_backend`. |
| Secrets/env vars | None. No new env var; `anthropic-version` travels as a request header, not an env key. | None. |
| Build artifacts | None tied to this change; crate names unchanged (D2). Test-target counts change, so `scripts/test-gate.expected` must be refreshed on a green run. | Refresh expected counts (F3). |

## Common Pitfalls

### Pitfall A1: Reasoning replay is provider-specific
**What goes wrong:** A generic sanitizer drops or edits Anthropic thinking blocks or OpenAI encrypted reasoning; turn 2 fails with 400/404.
**Why it happens:** `ConversationItem::Reasoning` wraps `rs::ReasoningItem`; Messages stores the signature in `encrypted_content`.
**How to avoid:** Restore the old mapping verbatim: Messages `ContentBlock::Thinking { thinking, signature }` -> `rs::ReasoningItem { summary, encrypted_content: signature }` and back; Responses replays the item verbatim (clearing `status`). Do not run the DeepSeek `reasoning_content` backfill on these backends. Never synthesize a signature.
**Warning signs:** "thinking block cannot be modified", missing `signature_delta`, empty thinking text in replay.

### Pitfall A2: Tool-call identity is three schemes
**What goes wrong:** Parallel calls merge or collide.
**How to avoid:** Chat `index`; Messages block `index`; Responses `item_id` (`output_index` only orders). Failed calls still count: N started -> N validated results.
**Warning signs:** one tool executes when the model asked for two; arguments concatenate two calls; `function_call_output` 400s.

### Pitfall A3: Stop/truncation precedence
**What goes wrong:** A truncated/filtered/incomplete response executes a partial tool call or reports a refusal as success.
**How to avoid:** Extend `StopReason`; make truncation/filter/incomplete beat `ToolCalls`; drop tool calls on filter/refusal; let `LengthPolicy` salvage only JSON-complete calls; map Messages `refusal` to `Refusal` (not `ContentFilter` only) and update the shell's refusal check.
**Warning signs:** tool runs with `{"path": "/`-style JSON; refusal shown as normal; `pause_turn` silently ends.

### Pitfall A4: SSE framing assumptions
**What goes wrong:** Waiting for `[DONE]` or treating a mid-stream `overloaded_error` as success.
**How to avoid:** Messages named events with no `[DONE]`; Responses typed events ending in `completed`/`incomplete`/`failed`; `try_parse_stream_error` before typed parse; per-chunk idle timeout; `ping` is liveness only.
**Warning signs:** turn prints text then hangs; zero usage; empty success on `overloaded_error`.

### Pitfall A5: Anthropic usage is not the prompt total
**What goes wrong:** Cache hit rate flips to 0% or cost is 1000x low.
**How to avoid:** `prompt_tokens = input_tokens + cache_read_input_tokens + cache_creation_input_tokens`; `cached = cache_read`; `cache_creation = cache_creation`; preserve `message_start` values when `message_delta` omits them. Responses: `input_tokens` includes cached; `cached = input_tokens_details.cached_tokens`.
**Warning signs:** huge conversation reports tiny prompt tokens; compaction never fires.

### Pitfall A6: Request conformance
**What goes wrong:** First or tenth request 400s.
**How to avoid:** `max_tokens` required (>0); top-level `system`; `tool_result` in the immediately following user message, one per `tool_use_id`; flat Responses function tools; `call_id` pairing; `instructions`; `store:false`; `reasoning.effort`; do not send sampling params on `anthropic-version: 2026-10-21`; downgrade forced `tool_choice` to auto when thinking is active and on models that reject it.
**Warning signs:** `max_tokens: missing`; "tool_use ids were found without tool_result blocks"; `tool_choice type "tool"/"any" not supported`; thinking-enabled 400.

### Pitfall D3: Unknown backend values must stay fatal (Phase 9 boundary)
**What goes wrong:** A typo silently falls back to Chat Completions.
**Current state:** `prune_invalid_fields` still drops invalid enum values with a warning. Phase 7 restores the variants and adds parse tests; the hard fail-closed validation is REG-01 in Phase 9. Do not claim D3 is fixed here.
**Warning sign:** a Messages model silently sending Chat-shaped requests.

### Pitfall F1: Typed fixtures cannot catch shape drift
**What goes wrong:** Tests built from the parser's own types only prove round-tripping.
**How to avoid:** Store raw `.sse` fixtures with `event:` lines and JSON from the docs; assert raw request bytes (path, `x-api-key`, `anthropic-version`, `max_tokens`, `store`, `instructions`, flat tools, `call_id`); split fixtures at every byte boundary; include adversarial cases (ping, in-band error, unknown event, unknown item, parallel calls, refusal, incomplete).
**Warning signs:** fixtures built by serializing structs; no test sends a mid-stream error; mock accepts any header.

### Pitfall P1: `instructions` mapping can reorder history
**What goes wrong:** Folding every `System` item into top-level `instructions` moves a mid-history system item to the front; duplicating system content sends it twice.
**Recommendation:** Fold only the leading consecutive `System` run into `instructions` (join with `\n\n`); keep later `System` items as input messages to preserve order. Test the leading-run case and a mid-history case.
**Warning sign:** prefix hash changes between turns or system text appears twice.

### Pitfall P2: Terminal parse discards streamed content
**What goes wrong:** `response.completed` output is empty or missing, so all deltas already shown are lost.
**How to avoid:** Accumulate text/reasoning deltas and fall back when the terminal item has no content; the tolerant terminal parse must never fail the whole turn for an unknown item.
**Warning sign:** a turn streams text then completes with an empty assistant item.

### Pitfall P3: xAI-only fields leaking to third-party providers
**What goes wrong:** `no_inline_citations` or `x_search` is sent to OpenAI; the request 400s.
**Current tree:** `response_include_extensions` returns `Vec::new()` and `is_trusted_cli_chat_proxy_url` no longer exists (`agent/config.rs:4285-4291`). Keep it empty; restore hosted-tool splicing only as a passthrough for tools the user configured, and note `x_search` is not an OpenAI tool.
**Warning sign:** third-party Responses request contains `no_inline_citations`.

### Pitfall P4: Side-call leftovers stay false
**What goes wrong:** Compaction on Messages replays reasoning blocks that the provider rejects, or MCP file-form tools are offered where they are invalid.
**How to avoid:** Restore `should_strip_side_call_reasoning` (`side_call.rs:91-99`), the two `false` strip flags (`compaction.rs:255,954`), and `mcp_file_forms_hidden` (`sampler_turn.rs:446-450`).
**Warning sign:** Messages compaction 400s with "thinking block cannot be modified".

### Pitfall P5: Test-gate count refresh (F3)
**What goes wrong:** The full workspace gate goes red although every test passes.
**How to avoid:** Restore tests and add new integration binaries, then run `scripts/test-gate.sh --refresh-expected` only on a fully green run; never hand-edit counts.
**Warning sign:** "expected 310, got 4xx".

### Pitfall P6: Ambient provider keys (F2)
**What goes wrong:** A developer's exported `ANTHROPIC_API_KEY`/`OPENAI_API_KEY` changes a "missing key" test.
**How to avoid:** Default tests use wiremock and explicit `SamplerConfig.api_key`; never read ambient provider keys; `scripts/test-gate.sh` unsets the DeepSeek keys only (Phase 9 extends this).

## Code Examples

Verified patterns from the deleted implementation and current tree.

### Restored `ApiBackend` (exact values)

```rust
// Source: 1eeb322d^:crates/codegen/xai-grok-sampling-types/src/types.rs:1144-1181
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiBackend {
    #[default]
    ChatCompletions,
    Responses,
    Messages,
}

impl ApiBackend {
    pub fn supports_native_schema(&self) -> bool {
        matches!(self, Self::ChatCompletions | Self::Responses)
    }
    pub fn forwards_prompt_cache_key(&self) -> bool {
        matches!(self, Self::Responses)
    }
    pub const fn default_max_request_bytes(&self) -> NonZeroU64 {
        match self {
            Self::ChatCompletions | Self::Responses => NonZeroU64::new(50 * 1024 * 1024).unwrap(),
            Self::Messages => NonZeroU64::new(30_000_000).unwrap(),
        }
    }
}
```

### Messages request construction (system, tool result, max_tokens)

```rust
// Source: 1eeb322d^:crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs:75-335
// The converter builds:
//   system: Option<SystemParam>          // top-level, Text or Vec<TextBlock>
//   messages: Vec<Message>               // assistant tool_use blocks, then a user message of tool_result blocks
//   tools: Option<Vec<ToolParam>>        // { name, description, input_schema }
//   tool_choice: mapped from ConversationToolChoice
//   thinking: Some(Adaptive { display: Summarized }) when effort is set
//   output_config: { effort, format }
//   max_tokens: req.max_output_tokens.unwrap_or(0)   // ADAPT: must be validated > 0
```

### Responses request construction (flat tools, call_id pairing)

```rust
// Source: 1eeb322d^:crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs:92-311
impl From<&ConversationRequest> for rs::CreateResponse {
    fn from(req: &ConversationRequest) -> Self {
        // input: InputParam::Items, order preserved; Reasoning items replayed inline
        // tools: rs::Tool::Function(FunctionTool { name, description, parameters, strict: None })
        // tool_choice: Auto/None/Required/Function
        // reasoning: Some(rs::Reasoning { effort, summary })
        // prompt_cache_key: req.prompt_cache_key.or(req.x_grok_conv_id)
        // store: None  // client apply_response_defaults sets Some(false)
        // instructions: None  // ADAPT: leading System run -> instructions
    }
}
```

### Responses terminal usage mapping

```rust
// Source: 1eeb322d^:crates/codegen/xai-grok-sampler/src/stream/responses.rs:617-632
let usage = response.usage.as_ref().map(|u| TokenUsage {
    prompt_tokens: u.input_tokens,
    completion_tokens: u.output_tokens,
    total_tokens: u.total_tokens,
    reasoning_tokens: u.output_tokens_details.reasoning_tokens,
    cached_prompt_tokens: u.input_tokens_details.cached_tokens,
    cache_creation_prompt_tokens: 0,
});
```

### Messages usage mapping

```rust
// Source: 1eeb322d^:crates/codegen/xai-grok-sampler/src/stream/messages.rs:520-545
let total_prompt_tokens = final_input_tokens
    .saturating_add(final_cache_read_input_tokens)
    .saturating_add(final_cache_creation_input_tokens);
let usage = if total_prompt_tokens > 0 || final_output_tokens > 0 {
    Some(TokenUsage {
        prompt_tokens: total_prompt_tokens,
        completion_tokens: final_output_tokens,
        total_tokens: total_prompt_tokens.saturating_add(final_output_tokens),
        reasoning_tokens: 0,
        cached_prompt_tokens: final_cache_read_input_tokens,
        cache_creation_prompt_tokens: final_cache_creation_input_tokens,
    })
} else { None };
```

### Raw-SSE wiremock test pattern

```rust
// Source: existing pattern in crates/codegen/xai-grok-sampler/tests/chat_completions_wire.rs:32-56
let server = MockServer::start().await;
Mock::given(method("POST"))
    .and(path("/v1/messages"))
    .and(header("x-api-key", "test-key"))
    .and(header("anthropic-version", "2023-06-01"))
    .respond_with(
        ResponseTemplate::new(200)
            .insert_header("content-type", "text/event-stream")
            .set_body_raw(include_str!("fixtures/messages/text_and_tool.sse"), "text/event-stream"),
    )
    .mount(&server)
    .await;
let client = SamplingClient::new(SamplerConfig {
    api_key: Some("test-key".into()),
    base_url: format!("{}/v1", server.uri()),
    model: "claude-test".into(),
    max_completion_tokens: Some(8192),
    api_backend: ApiBackend::Messages,
    auth_scheme: AuthScheme::XApiKey,
    context_window: 200_000,
    ..Default::default()
})?;
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `anthropic-version: 2023-06-01` baseline | Current SDKs send `2026-10-21`; on that version `temperature`/`top_p`/`top_k` are rejected on every model; `budget_tokens` is removed/rejected on 4.6+ models and adaptive thinking is the default. | API version migration documented for `2026-10-21` | Default Phase 7 to `2023-06-01` (repo guide's value); if the header is `2026-10-21` or later, omit sampling params. Phase 10's capability layer chooses adaptive vs budget per model. |
| Anthropic `thinking: {type:"enabled", budget_tokens}` | `{type:"adaptive"}` on 4.6+; `display: "summarized"` for visible reasoning | 2026 model generation | The restored converter already emits Adaptive when effort is set; keep. |
| OpenAI Responses `store` default true | `store:false` for stateless; replay the full `output` array with encrypted reasoning | Responses API GA | The old client already sets `store:false` and includes `reasoning.encrypted_content`. |
| Pinned `async-openai` 0.33.1 event enum | Current API adds `response.compaction.*`, shell-call events, `phase`, `cache_write_tokens` | After the fork | Tolerant decoder mandatory; preserve unknown items; `phase` is dropped by the pinned `OutputMessage` (defer to Phase 10). |

**Deprecated/outdated:**
- `budget_tokens` on current Anthropic models (4.6+): rejected; the restored `ThinkingConfig::Enabled` remains for older models and for tests of the validation rule.
- `ANTHROPIC_DEFAULT_MAX_TOKENS = 128_000`: unsafe; replace with a conservative default/config requirement.
- The old Responses "ToolCalls wins over Incomplete/Length" and Messages "ToolCalls wins over Refusal" precedences: superseded by BACKEND-05.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Default `anthropic-version` should be `2023-06-01` (the repo guide's and current Messages docs' example), with config override via `extra_headers`. | BACKEND-02, Standard Stack | A model/gateway that requires a newer version 400s until configured; a model that requires 2026-10-21 semantics needs the sampling-param guard. |
| A2 | A conservative Messages `max_tokens` fallback (e.g., 8192) is preferable to requiring `max_completion_tokens`, because the shipped user-guide example omits it. | BACKEND-02, Open Questions | Output truncation for users who never set a value; the per-model capability layer will replace this in Phase 10. |
| A3 | Only the leading consecutive `System` run should become Responses `instructions`; later `System` items remain input messages. | BACKEND-03, Pitfall P1 | If a mid-history system item exists, moving it changes order and cache prefix. |
| A4 | Unknown Responses output items can be retained in a new neutral `ConversationItem` variant and replayed only on the producing backend. | BACKEND-04, REASON-06 | Phase 10's neutral reasoning item may replace/absorb the variant; the extra variant adds exhaustive-match work in `xai-chat-state`/shell. |
| A5 | Truncation-class stops (`Length`, `ContextWindowExceeded`, `Incomplete`) may salvage JSON-complete tool calls under `LengthPolicy`; filter/refusal-class stops drop tool calls. | BACKEND-05 | If the intent is stricter, complete calls on an incomplete stop must also be dropped. |
| A6 | `store:false` is acceptable for all configured OpenAI Responses gateways; per-provider `store` is a Phase 9 REG-01 field. | BACKEND-03 | A gateway that requires `store:true` fails until configured; out of Phase 7 scope. |
| A7 | No new dependencies are needed; the pinned fork stays. | Standard Stack | A missing type could force a local shadow type (planned) but not a dependency. |
| A8 | The pinned `OutputMessage` dropping `phase` is acceptable in Phase 7; Phase 10/REASON-03 handles full raw payload preservation. | BACKEND-03, State of the Art | Stateless replay of assistant `phase` is incomplete until Phase 10. |
| A9 | Side-call model pins that cross backends can wait for Phase 11; Phase 7 proves side calls on the session's backend. | BACKEND-07 | A prompt-suggest/title model pinned to another backend would use the wrong backend until the registry/routing phases. |

## Open Questions (RESOLVED)

1. **Which `anthropic-version` default?**
   - What we know: Repo guide example and current Messages docs use `2023-06-01`; current SDKs send `2026-10-21`, which forbids sampling params and removes `budget_tokens`.
   - What's unclear: Whether the milestone's first users target 4.6+ models that need adaptive/2026 semantics.
   - Recommendation: default `2023-06-01`, allow `extra_headers` override, and add a version-gated omission of `temperature`/`top_p`/`top_k` for `2026-10-21` and later.
   - RESOLVED: default `2023-06-01`; a case-insensitive `extra_headers` override wins; omit `temperature`, `top_p`, and `top_k` when the effective version parses to `2026-10-21` or later (plan 07-04).

2. **Messages `max_tokens` fallback vs required?**
   - What we know: API requires `max_tokens`; old default 128,000 is rejected by many models; guide example omits `max_completion_tokens`.
   - Recommendation: conservative 8192 fallback + validation; document; Phase 10 capability schema sets per-model limits.
   - RESOLVED: conservative 8192 fallback when unset or zero, with `MessagesRequest::validate` called before send (plan 07-02); Phase 10 sets per-model limits.

3. **Unknown output item retention design?**
   - What we know: Pinned enum has no catch-all; requirement says retain as raw JSON for replay.
   - Recommendation: add a neutral `ConversationItem::OpaqueOutputItem { backend, item }` variant in Plan 07-03, with exhaustive match arms updated; Phase 10 may fold it into `provider_payload`.
   - RESOLVED: add `ConversationItem::OpaqueOutputItem { backend, item }` with persisted tag `opaque_output_item`; replay only on the producing backend; Phase 10 may fold it into `provider_payload` (plan 07-03).

4. **`instructions` vs system input messages?**
   - Recommendation: leading `System` run -> `instructions`; later `System` items remain input. Add both tests.
   - RESOLVED: fold only the leading consecutive `System` run into `instructions` joined with a blank line; later `System` items remain `input` in order (plan 07-04).

5. **Tool-call JSON validation failure semantics?**
   - Recommendation: fail the sampling turn with a non-retryable `Serialization`/`ProtocolError` before any tool executes; N calls must have N parseable results.
   - RESOLVED: fail the turn non-retryably before any tool event; Messages validates at `content_block_stop`, Responses validates the authoritative `function_call_arguments.done` and terminal-output arguments; empty arguments remain the zero-arg convention (plan 07-04).

6. **Pause semantics?**
   - What we know: Old code ended the turn with `Stop`; requirement adds `Pause`.
   - Recommendation: map to `Pause`, retain raw, surface a clear non-success state; no auto-continue in Phase 7.
   - RESOLVED: map `pause_turn` to `StopReason::Pause`, retain the raw wire reason, and do not auto-continue in Phase 7 (plan 07-04).

7. **`reasoning.id` replay in stateless Responses mode?**
   - What we know: REASON-03 (Phase 10) says never replay a reasoning item by id in stateless mode; old converter keeps `id`.
   - Recommendation: defer the id-stripping JSON patch to Phase 10 unless a three-turn OpenAI test with reasoning items fails; note the boundary.
   - RESOLVED: defer `reasoning.id` stripping to Phase 10 (REASON-03); Phase 7 keeps the restored replay shape and only asserts `reasoning_content` absence on the new wires (plan 07-04).

8. **Should `response_include_extensions` be restored?**
   - Recommendation: no. It selected an xAI-only `no_inline_citations` include and its trusted-URL helper was removed. Keep empty for third-party providers; revisit if a first-party Responses route returns.
   - RESOLVED: keep `response_include_extensions` empty; `extra_response_includes` from config is the only additive include path and no xAI-only include reaches a third-party provider (plans 07-02 and 07-05).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|-------------|-----------|---------|----------|
| Rust toolchain | All builds | ✓ | 1.94.0 (pinned) | — |
| Cargo | All builds | ✓ | 1.94.0 | — |
| `protoc` | Workspace build (build scripts) | ✓ | libprotoc 36.2 | — |
| Disk | Builds/tests | ✓ | 845 GB free on `/` | Stop via `scripts/disk-guard.sh` |
| `wiremock` | Sampler wire tests | ✓ | 0.6.5 locked | axum harness |
| `xai-grok-test-support` | Mock inference for all three endpoints | ✓ | workspace member | Hand-rolled axum router |
| `strace` | Runtime egress audit | ✗ | — | `scripts/egress-check.sh` (LD_PRELOAD); not needed in Phase 7 |
| Live provider keys | Only live smoke (Phase 14 GATE-05) | ✗ | — | Wiremock only; no live calls in this phase |

**Missing dependencies with no fallback:** none.
**Missing dependencies with fallback:** `strace` (use the existing LD_PRELOAD audit; Phase 7 does not add hosts), live keys (out of scope until GATE-05).

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust built-in test harness + `wiremock 0.6.5` + `axum` mock + `xai-grok-test-support` |
| Config file | none — standard `cargo test`; integration files under `crates/codegen/xai-grok-sampler/tests/` and `crates/codegen/xai-grok-shell/tests/` |
| Quick run command | `cargo test -p xai-grok-sampling-types --lib && cargo test -p xai-grok-sampler --lib` |
| Full suite command | `flock -w 900 /tmp/team-build.lock scripts/test-gate.sh` (then `--refresh-expected` on green) |

### Phase Requirements -> Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|--------------|
| BACKEND-01 | Enum serde names and three per-variant methods | unit | `cargo test -p xai-grok-sampling-types --lib api_backend` | ❌ Wave 0 (add to `types.rs` tests) |
| BACKEND-01 | Config `api_backend = "messages"/"responses"` parses in `[model.*]` and `[model_providers.*]` | unit | `cargo test -p xai-grok-shell --lib config_model_override` | ❌ Wave 0 (add config tests) |
| BACKEND-02 | Request bytes: path, `x-api-key`, `anthropic-version`, `max_tokens`, system top-level, tool schema, tool_result placement | wiremock | `cargo test -p xai-grok-sampler --test messages_wire` | ❌ Wave 0 |
| BACKEND-02 | Raw SSE text/thinking/tool/usage; usage invariant input+cache_read+cache_creation | unit + fixture | `cargo test -p xai-grok-sampler --lib stream::messages` | ❌ restore `messages_tests.rs` |
| BACKEND-02 | `max_tokens` > 0 and `budget_tokens < max_tokens` validation | unit | `cargo test -p xai-grok-sampling-types --lib messages_request_validation` | ❌ Wave 0 |
| BACKEND-03 | Request bytes: `/responses`, `store:false`, `instructions`, flat tools, `call_id` pairing, `reasoning.effort` | wiremock | `cargo test -p xai-grok-sampler --test responses_wire` | ❌ Wave 0 |
| BACKEND-03 | Terminal completed/incomplete/failed mapping and usage | unit + fixture | `cargo test -p xai-grok-sampler --lib stream::responses` | ❌ restore inline tests |
| BACKEND-03 | `patch_reasoning_text_types` injects `reasoning_text` | unit | `cargo test -p xai-grok-sampling-types --lib patch_reasoning_text_types` | ❌ restore `responses_tests.rs` |
| BACKEND-04 | Unknown non-terminal event skipped; unknown output item retained; terminal parse preserves streamed content | unit + raw fixture | `cargo test -p xai-grok-sampler --test sse_decode` | ❌ Wave 0 |
| BACKEND-04 | Byte-boundary split property over raw fixtures | property-style unit | `cargo test -p xai-grok-sampler --test sse_decode byte_boundary` | ❌ Wave 0 |
| BACKEND-05 | Table-driven raw stop values incl. incomplete-with-tool-call; raw reason retained | unit + fixture | `cargo test -p xai-grok-sampler --lib stop` | ❌ restore/extend |
| BACKEND-05 | Shell does not execute a tool on a filtered/truncated/incomplete stop | shell unit/integration | `cargo test -p xai-grok-shell --lib turn` | ❌ Wave 0 |
| BACKEND-06 | Three-turn tool loop per backend; parallel calls; 429/5xx; path/header assertions | wiremock + axum | `cargo test -p xai-grok-sampler --test messages_wire --test responses_wire --test test_actor` | ❌ Wave 0 |
| BACKEND-07 | Compaction on Messages/Responses; title/recap/turn-summary/prompt-suggestion dispatch | shell unit + session | `cargo test -p xai-grok-shell --lib session::helpers::session_compact` and `cargo test -p xai-grok-shell --test test_non_chat_backends` | ❌ Wave 0 |
| REASON-06 | Messages block-index accumulator; Responses item_id accumulator; N calls -> N results | unit + raw fixture | `cargo test -p xai-grok-sampler --test sse_decode parallel` | ❌ Wave 0 |

### Sampling Rate

- **Per task commit:** the touched crate's `cargo test -p <crate> --lib` (sampling-types or sampler or shell subset).
- **Per wave merge:** `cargo test -p xai-grok-sampler --tests && cargo test -p xai-grok-sampling-types --lib && cargo check -p xai-grok-pager-bin`.
- **Phase gate:** full `scripts/test-gate.sh` green, then `--refresh-expected` on the green run; `cargo fmt --all --check`; clippy 0 errors on touched crates; `scripts/check-egress.sh --strict` unchanged.

### Wave 0 Gaps

- [ ] `crates/codegen/xai-grok-sampler/tests/messages_wire.rs` — BACKEND-02/06 request-byte and raw-SSE conformance.
- [ ] `crates/codegen/xai-grok-sampler/tests/responses_wire.rs` — BACKEND-03/06 conformance.
- [ ] `crates/codegen/xai-grok-sampler/tests/sse_decode.rs` — BACKEND-04/05/REASON-06 tolerant decode, stop table, parallel identity, byte-boundary property.
- [ ] `crates/codegen/xai-grok-sampler/tests/fixtures/{messages,responses}/*.sse` — raw provider bytes (text, thinking+signature, tool_use, parallel calls, refusal, max_tokens, incomplete, unknown event, unknown item, ping, in-band error).
- [ ] `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs` — BACKEND-07 session-level three-turn loop and side-call dispatch.
- [ ] Restore `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` (948 lines) and inline tests in `stream/responses.rs`.
- [ ] Restore `crates/codegen/xai-grok-sampling-types/src/conversation/{messages,responses}_tests.rs` and `test_support.rs`.
- [ ] Refresh `scripts/test-gate.expected` after the first fully green workspace run (F3).
- [ ] No framework install; all harnesses exist.

## Recommended Plan Decomposition

`parallelization` is `false` in `.planning/config.json` and the team rule is one working tree, so these are sequential waves, not parallel writers. Waves 2-4 all touch `client.rs`/`stream/*`; keep them in one lane.

**Revision split note:** the former single Plan 07-03 is split into 07-03 (envelope-first tolerant decoding + opaque output-item retention) and 07-04 (stop precedence, tool identity, request conformance, and the raw-SSE/wire conformance suite); the former Plan 07-04 is renumbered 07-05. The PLAN files on disk are authoritative over this historical decomposition sketch.

### Plan 07-01 — Restore backend types, wire module, and converters (Wave 1)

**Goal:** `ApiBackend` is three variants again; the Anthropic wire module and both converters exist and compile; `StopReason` is extended; the restored converter tests pass.
**Requirements:** BACKEND-01, BACKEND-02 (types/converters half), BACKEND-03 (converter half), BACKEND-05 (enum half), REASON-06 (types half).
**Files modified:**
- `crates/codegen/xai-grok-sampling-types/src/lib.rs` (`pub mod messages;`)
- `crates/codegen/xai-grok-sampling-types/src/types.rs` (three variants + wrappers)
- `crates/codegen/xai-grok-sampling-types/src/messages.rs` (restore, 523 lines)
- `crates/codegen/xai-grok-sampling-types/src/conversation.rs` (module wiring, `StopReason`, restored tests)
- `crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` (restore, 398)
- `crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` (restore, 361)
- `crates/codegen/xai-grok-sampling-types/src/conversation/messages_tests.rs` (restore, 419)
- `crates/codegen/xai-grok-sampling-types/src/conversation/responses_tests.rs` (restore, 1651)
- `crates/codegen/xai-grok-sampling-types/src/conversation/test_support.rs` (restore helpers)

**Tasks:** restore `git checkout 1eeb322d^ -- <deleted paths>`; re-add `ApiBackend::{Responses,Messages}` + methods; re-add `CreateResponseWrapper`/`MessagesRequestWrapper`; add `ConversationItem` module wiring (`mod messages; mod responses; pub use ...`); extend `StopReason` to the 12 required variants and add a truncation helper (`is_truncation()` = Length | ContextWindowExceeded | Incomplete) plus a refusal helper; add `MessagesRequest::validate()` (`max_tokens > 0`, `budget_tokens < max_tokens` when `ThinkingConfig::Enabled`); add `ToolChoiceParam::None`; keep the current `chat_response_message_to_conversation_items` addition.
**Gate:** `cargo test -p xai-grok-sampling-types --lib && cargo check -p xai-grok-sampling-types`.

### Plan 07-02 — Restore sampler client, streams, and dispatch (Wave 2, depends on 07-01)

**Goal:** All three backends run through `SamplingClient` and the actor with the restored strict decode; the existing Chat Completions suite is untouched.
**Requirements:** BACKEND-02 (client/stream half), BACKEND-03 (client/stream half), BACKEND-05 (transform mapping half), BACKEND-06 (unit-test half), REASON-06 (accumulator half).
**Files modified:**
- `crates/codegen/xai-grok-sampler/src/client.rs` (restore helpers/methods/wrappers/dispatch; `anthropic-version` default in `new()`)
- `crates/codegen/xai-grok-sampler/src/stream/mod.rs`
- `crates/codegen/xai-grok-sampler/src/stream/messages.rs` (restore, 619)
- `crates/codegen/xai-grok-sampler/src/stream/messages_tests.rs` (restore, 948)
- `crates/codegen/xai-grok-sampler/src/stream/responses.rs` (restore, 1670)
- `crates/codegen/xai-grok-sampler/src/stream_classify.rs` (restore classifiers)
- `crates/codegen/xai-grok-sampler/src/actor/request_task.rs` (restore arms)
- `crates/codegen/xai-grok-sampler/src/attribution.rs` (restore `SamplingConsumer` variants)
- `crates/codegen/xai-grok-sampler/src/lib.rs` (re-exports)
- `crates/codegen/xai-grok-sampler/tests/test_actor.rs` (restore deleted backend tests)

**Tasks:** restore `deserialize_response_event`/`apply_terminal_event_overrides`/`splice_extra_tool_entries`/`append_response_includes`; restore `apply_response_defaults` (store false + encrypted-reasoning include) and `apply_message_defaults` (conservative `max_tokens` fallback + validation); restore `conversation_stream_responses`/`conversation_responses`/`conversation_stream_messages`/`conversation_messages` and both collect/dispatch arms; insert `anthropic-version: 2023-06-01` for Messages before `extra_headers` so config wins; restore `SamplingConsumer::{Responses,ResponsesStream,Messages,MessagesStream}`; restore `stream_classify` classifiers; adapt restored tests to current names (`chat_response_message_to_conversation_items`, `model_routing` field).
**Gate:** `cargo test -p xai-grok-sampler --lib && cargo test -p xai-grok-sampler --test test_actor && cargo test -p xai-grok-sampler --test chat_completions_wire && cargo check -p xai-grok-pager-bin`.

### Plan 07-03 — Tolerant decoding, stop precedence, tool identity, conformance (Wave 3, depends on 07-02)

**Goal:** Unknown protocol shapes never abort a turn; truncation/filter/incomplete beats tool intent; parallel calls key by the right identity; raw-SSE and request-byte conformance is green for all three backends.
**Requirements:** BACKEND-04, BACKEND-05 (enforcement), BACKEND-06, REASON-06.
**Files modified:**
- `crates/codegen/xai-grok-sampler/src/client.rs` (envelope-first decode; version-gated sampling-param omission)
- `crates/codegen/xai-grok-sampler/src/stream/decode.rs` (new: pure per-event decoders + tolerant terminal shadow)
- `crates/codegen/xai-grok-sampler/src/stream/mod.rs`
- `crates/codegen/xai-grok-sampler/src/stream/messages.rs`
- `crates/codegen/xai-grok-sampler/src/stream/responses.rs`
- `crates/codegen/xai-grok-sampling-types/src/conversation.rs` (opaque output item variant, if chosen)
- Exhaustive-match consumers of `ConversationItem`: `crates/codegen/xai-chat-state/src/image_budget.rs`, `.../compaction_utils.rs`, `.../actor/mutations.rs`; `crates/codegen/xai-grok-shell/src/sampling/conversation.rs`, `.../session/goal_evaluator.rs`, `.../session/compaction.rs`, `.../session/acp_session_impl/model_switch.rs`; `crates/codegen/xai-grok-subagent-resolution/src/context.rs`; `crates/codegen/xai-compaction-transcript/src/lib.rs`
- `crates/codegen/xai-grok-sampler/tests/messages_wire.rs` (new)
- `crates/codegen/xai-grok-sampler/tests/responses_wire.rs` (new)
- `crates/codegen/xai-grok-sampler/tests/sse_decode.rs` (new)
- `crates/codegen/xai-grok-sampler/tests/fixtures/messages/*.sse`, `.../responses/*.sse` (new)

**Tasks:** envelope-first decoders (skip unknown non-terminal; retain unknown output items raw and replay on the producing backend; terminal shadow parse preserves content); Messages unknown content-block/delta skip by index; stop precedence (filter/refusal drop tool calls; truncation keeps the truncation variant; `LengthPolicy::verdict` treats the truncation set); Responses accumulator keyed by `item_id`; Messages block-index validation; fail the turn on unparseable tool arguments; `instructions` from the leading `System` run; `store:false`; flat tools; `call_id`; `tool_choice` downgrade + `none`; omit sampling params when `anthropic-version >= 2026-10-21`; add the adversarial corpus and byte-boundary property test.
**Gate:** `cargo test -p xai-grok-sampler --tests && cargo test -p xai-grok-sampling-types --lib && cargo check -p xai-grok-shell -p xai-grok-chat-state -p xai-grok-pager-bin`.

### Plan 07-04 — Side-call dispatch and shell proof (Wave 4, depends on 07-03)

**Goal:** Compaction, title, recap, turn-summary, and prompt-suggestion work on a Messages or Responses session; the shell applies the restored stop/auth/mcp rules.
**Requirements:** BACKEND-07, BACKEND-02/03/05 shell-side halves.
**Files modified:**
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs`
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_effort_tests.rs`
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_large_body_tests.rs` (optional Responses restore)
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact_reasoning_compaction_regression_tests.rs` (optional Responses restore)
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs`
- `crates/codegen/xai-grok-shell/src/session/compaction.rs`
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/sampler_turn.rs`
- `crates/codegen/xai-grok-shell/src/agent/config.rs` (+ `config_tests.rs`)
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs`
- `crates/codegen/xai-grok-shell/tests/test_non_chat_backends.rs` (new)

**Tasks:** restore the Responses/Messages compaction arms from `1eeb322d^:session/helpers/session_compact.rs`; restore `should_strip_side_call_reasoning`; restore the two compaction strip flags; restore `mcp_file_forms_hidden`; default Messages auth scheme to `XApiKey` when `auth_scheme` is unset (`ModelInfo::from_config`); map `Refusal` into `turn_refused` and truncation-class variants into `CompletedStop::MaxTokens`; keep `session_summary`'s direct route on Chat Completions (first-party DeepSeek); add per-backend compaction tests and a session-level three-turn loop test using `MockModelEntry::with_api_backend`.
**Gate:** `cargo test -p xai-grok-shell --lib session::helpers::session_compact && cargo test -p xai-grok-shell --test test_non_chat_backends && cargo test -p xai-grok-shell --lib config`.

### Phase exit gate (all plans)

1. `scripts/disk-guard.sh 150` (and the team rule's 60 GB floor).
2. `flock -w 900 /tmp/team-build.lock cargo test --workspace --no-fail-fast` (or `scripts/test-gate.sh`, which also runs `config-docs`).
3. On a fully green run: `scripts/test-gate.sh --refresh-expected` (F3).
4. `cargo fmt --all --check`; clippy 0 errors on `xai-grok-sampling-types`, `xai-grok-sampler`, `xai-grok-shell`.
5. `scripts/check-egress.sh --strict` (no new hosts; tests use loopback).
6. `cargo test -p xai-grok-sampler --test chat_completions_wire` unchanged and green (success criterion 5).

### Planner attention / blockers

- Lock the `anthropic-version` default (recommendation: `2023-06-01`), the Messages `max_tokens` fallback (recommendation: 8192), and the opaque-item retention design before Plan 07-03 starts.
- Decide whether `Refusal`/`ContentFilter` with completed tool calls must drop the calls (recommendation: yes) and whether truncation-class stops may salvage JSON-complete calls (recommendation: yes, via `LengthPolicy`).
- Plan 07-04's session test must enable the side-call gates (`turn_summary`, `prompt_suggestions`, title refresh) and disable unrelated features; the shell harness sets `DEEPSEEK_BUILD_TURN_SUMMARY=false` by default.
- `parallelization: false`; do not run two plans that edit `client.rs` at once.

## Security Domain

`security_enforcement` is enabled (ASVS level 1).

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | yes | Header selection `x-api-key` vs `Authorization: Bearer`; credentials remain in `SamplerConfig` with redacting `Debug`; never log the key. Default Messages auth scheme is config-resolved. |
| V3 Session Management | no | Session token gates unchanged; Phase 9 owns credential binding. |
| V4 Access Control | no | No new authorization surface. |
| V5 Input Validation | yes | Serde wire types; bounded event sizes; `max_tokens > 0`; `budget_tokens < max_tokens`; tool arguments must parse as JSON before execution; unknown events/items skipped, not trusted. |
| V6 Cryptography | no | TLS uses the existing `xai_grok_extra_ca` client; no new crypto; thinking signatures are opaque bytes, never verified/edited. |

### Known Threat Patterns for this stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Credential in logs or error text | Information disclosure | Reuse `SentRequest`/`SentCredential`/redacting `Debug`; never log headers; `log_request_headers` redacts credential names. |
| Provider-controlled malformed payload aborts or crashes a turn | Denial of service / Tampering | Tolerant envelope-first decode; bounded parse; malformed JSON is a non-retryable `Serialization` error, not a panic. |
| Unknown output item replayed to the wrong provider | Tampering / Spoofing | Tag retained opaque items with the producing backend; replay only on that backend. |
| Redirect/key exfiltration | Information disclosure | Phase 7 does not add hosts and does not change the shared client's redirect policy; Phase 9 BIND-04 owns redirect-free credentialed clients. Do not claim this invariant as solved here. |
| Streaming error after HTTP 200 treated as success | Repudiation / Tampering | `try_parse_stream_error` before typed parse; retry classification preserves `should_retry`. |

## Sources

### Primary (HIGH confidence; read this session)

- `git show 1eeb322d^:crates/codegen/xai-grok-sampling-types/src/types.rs:1144-1181` — three-variant `ApiBackend` and method bodies; `:1287-1430` — `CreateResponseWrapper`/`MessagesRequestWrapper`.
- `git show 1eeb322d^:crates/codegen/xai-grok-sampling-types/src/messages.rs` — 523-line Anthropic wire module (request `:10-37`, blocks `:104-139`, thinking `:182-196`, response `:208-267`, stream events `:269-343`).
- `git show 1eeb322d^:crates/codegen/xai-grok-sampling-types/src/conversation/messages.rs` — converter (`:75` request, `:258` reasoning mapping, `:358` response mapping).
- `git show 1eeb322d^:crates/codegen/xai-grok-sampling-types/src/conversation/responses.rs` — converter (`:5` response items, `:92` request, `:174` patch, `:194` input items, `:312` tools).
- `git show 1eeb322d^:crates/codegen/xai-grok-sampler/src/client.rs` — strict decoder `:93-122`; terminal overrides `:126-166`; splice/include helpers `:171-274`; response defaults `:1231-1275`; message defaults `:1621-1640`; unified methods `:2005-2185`.
- `git show 1eeb322d^:crates/codegen/xai-grok-sampler/src/stream/messages.rs` — transform (block state `:38-58`, stream `:60`, signature `:300-340`, stop mapping `:430-470`, usage `:520-545`).
- `git show 1eeb322d^:crates/codegen/xai-grok-sampler/src/stream/responses.rs` — transform (`:192`, output_index accumulator `:251-255,396-428`, terminal mapping `:600-730`).
- `crates/codegen/xai-grok-sampling-types/src/types.rs:1142-1182` — current single-variant enum; `:1200-1280` — `SamplingConfig`.
- `crates/codegen/xai-grok-sampling-types/src/conversation.rs:69-85` (items), `:742-786` (`StopReason`, `TokenUsage`), `:769-786` (full-prompt invariant), `:834-868` (response metadata fields).
- `crates/codegen/xai-grok-sampler/src/config.rs:19-25` (`AuthScheme`), `:39-80` (`SamplerConfig`).
- `crates/codegen/xai-grok-sampler/src/client.rs:1243-1263` (single dispatch arm), `:203-229` (`restrict_deepseek_headers`), `:920-950` (`build_json_request`).
- `crates/codegen/xai-grok-sampler/src/actor/request_task.rs:534-560` (single backend arm).
- `crates/codegen/xai-grok-sampler/src/stream/chat_completions.rs:92-95,209-279` (Chat index accumulator and precedence).
- `crates/codegen/xai-grok-sampler/tests/chat_completions_wire.rs:32-106` (wiremock/raw-SSE pattern).
- `crates/codegen/xai-grok-test-support/src/sse.rs:74,344` (Messages/Responses SSE), `src/tool_call_turn.rs:367-560` (parallel tool-call SSE), `src/inference_route.rs:221-233` (all three endpoints), `src/mock_server.rs:84-87` (`apiBackend` remote model).
- `crates/codegen/xai-grok-shell/src/agent/config.rs:3463` (auth scheme default), `:4285-4291` (response includes), `:4292-4355` (`sampling_config_for_model`).
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/side_call.rs:91-99` (neutralized strip), `session/compaction.rs:255,954` (neutralized strip), `sampler_turn.rs:446-450` (`mcp_file_forms_hidden`), `session/helpers/session_summary.rs:74` (direct route backend).
- `crates/codegen/xai-grok-shell/src/session/acp_session_impl/turn.rs:3382-3390,3449-3476,3617-3625` (stop semantics).
- `crates/codegen/xai-grok-shell/src/session/helpers/session_compact.rs:432-570` (current Chat-only compaction).
- `crates/codegen/xai-grok-pager/docs/user-guide/11-custom-models.md:62-70,245-252` (three backends and Messages example), `26-config-reference.md:301,316` (`api_backend`, `max_request_bytes` defaults).
- `async-openai@95b52eb` (`~/.cargo/git/checkouts/async-openai-80cbf7d6f25979e0/95b52eb/async-openai/src/types/responses/`): `stream.rs:5-8` (no catch-all), `response.rs:542` (`CreateResponse`), `:1592-1615` (`ReasoningTextContent`, `ReasoningItem`), `:2413-2484` (`Response`), `:2629` (`OutputItem`); `shared/response_usage.rs:18` (`ResponseUsage`, no `cache_write_tokens`).
- `Cargo.lock` — `async-openai 0.33.1 @ 95b52eb`, `eventsource-stream 0.2.3`, `reqwest 0.12.24`, `wiremock 0.6.5`.
- `.planning/research/SUMMARY.md:253-262` (Phase 7 scope), `.planning/research/STACK.md:74-256` (backend restore details), `.planning/research/PITFALLS.md:28-164` (A1-A6), `.planning/research/ARCHITECTURE.md:267-374` (restore layout and side calls).

### Secondary (MEDIUM confidence; official documentation fetched 2026-12-11)

- Anthropic Messages create reference: `https://platform.claude.com/docs/en/api/messages` — required headers `x-api-key`, `anthropic-version` (example `2023-06-01`), `content-type`; required `max_tokens`; top-level `system`; `tool_use`/`tool_result` shapes; stop reasons.
- Anthropic streaming reference: `https://platform.claude.com/docs/en/build-with-claude/streaming` — named events, block indexes, `thinking_delta`, `signature_delta`, cumulative `message_delta` usage, `ping`.
- Anthropic API-version migration (bundled skill `shared/api-version-migration.md`): `2026-10-21` rejects `temperature`/`top_p`/`top_k` on every model; current SDKs move to it; `budget_tokens` removed/rejected on 4.6+ models; adaptive thinking is the current default.
- OpenAI conversation state: `https://developers.openai.com/api/docs/guides/conversation-state` — `store:false`, resend the full `output`, preserve encrypted reasoning and assistant `phase`, `instructions` request-scoped.
- OpenAI streaming: `https://developers.openai.com/api/docs/guides/streaming-responses` — lifecycle events; exact dotted names for output-item/function-call events confirmed against the pinned enum and the project research's 2026-12-11 fetch of the streaming-events reference.
- Project research `.planning/research/{STACK,ARCHITECTURE,PITFALLS}.md` — prior official-doc fetches (2026-12-11) with URLs listed there.

### Tertiary (LOW confidence; community corroboration only)

- AutoGPT #13437 (`404 Item with id 'rs_…'` with `store:false`), llm-stream-check (16/21 parsers lose parallel tool calls), Strands Agents #5740/#5749 (function call emitted then incomplete), Kiln reasoning-replay notes. Use as test-case generators, not proof.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — in-tree modules and locked versions read from the repository; no new dependency.
- Architecture: HIGH — exact deleted file paths, line counts, and current interfaces read from git and source.
- Wire protocols: MEDIUM — official docs (2026-12-11) plus the deleted implementation; Anthropic version/thinking drift is version-sensitive.
- Pitfalls: HIGH for repository behavior; MEDIUM for provider edge cases; LOW-MEDIUM for community frequency.
- Plan decomposition: MEDIUM — depends on the open decisions (defaults, opaque item variant, precedence details).

**Research date:** 2026-12-11
**Valid until:** 30 days for the repository restore surface (frozen commit); 7-14 days for live Anthropic/OpenAI wire details and version dates.
