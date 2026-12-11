# Phase 7: Backend Restoration (Messages + Responses) - Context

**Gathered:** 2026-12-11
**Status:** Ready for planning

<domain>
## Phase Boundary

Restore native Anthropic Messages and OpenAI Responses behind the adapter seam so a configured provider can run a full tool loop on either wire, with the existing DeepSeek Chat Completions path unchanged. This is a restoration against `1eeb322d^` (~10k lines across eight files), not new client development.

</domain>

<decisions>
## Implementation Decisions

### Claude's Discretion
All implementation choices are at Claude's discretion — pure infrastructure phase. Use the ROADMAP phase goal and success criteria, `.planning/research/SUMMARY.md` (Phase 7 section), and codebase conventions to guide decisions.

</decisions>

<code_context>
## Existing Code Insights

### Reusable Assets
- The complete Messages and Responses implementations were deleted in `1eeb322d` and are recoverable from `1eeb322d^`: `messages.rs`, `conversation/{messages,responses}.rs`, `stream/{messages,responses}.rs`, client/actor/classifier wiring.
- The adapter seam is `ApiBackend` in `xai-grok-sampling-types`; the sampler dispatches on it in `xai-grok-sampler`.
- `ConversationRequest`/`ConversationResponse`/`TokenUsage` are the neutral IR; wire types stay in sampler/sampling-types modules.

### Established Patterns
- Per-backend request/SSE tests live beside the sampler; wiremock is the established mock-server harness.
- Stop reasons, usage normalization and tool-call accumulation are protocol-specific and must stay per-backend.

### Integration Points
- `ApiBackend` enum + serde names; sampler request builders and stream transforms; side-call dispatch (compaction/title/recap/turn-summary/prompt-suggestion).

</code_context>

<specifics>
## Specific Ideas

Embed the research pitfalls: A1 thinking-signature mapping preserved; A2 tool-call identity; A3 stop/truncation precedence; A4 SSE framing (no `[DONE]` assumption outside Chat Completions); A5 usage full-prompt invariant; A6 request conformance; D3 unknown backend values stay fatal; F1 raw-byte fixtures.

</specifics>

<deferred>
## Deferred Ideas

None — restoration stays within the phase boundary.

</deferred>
